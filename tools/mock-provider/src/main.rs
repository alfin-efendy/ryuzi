//! Loopback-only recording stand-in for the Anthropic Messages endpoint and
//! the OpenAI Chat Completions endpoint.
//!
//! Used to characterize print-mode behavior without credentials or network
//! access. Every request is appended to a JSON Lines log before it is
//! answered; streamed replies are released one event per tick.

use std::collections::VecDeque;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const USAGE: &str = "usage: mock-provider [--addr 127.0.0.1:0] [--log FILE] [--reply TEXT] \
[--tick-ms N] [--manual-ticks] [--events FILE] [--queue-events FILE]... \
[--target-model MODEL] [--respond PLAN]... [--no-request-id] [--header NAME=VALUE]...";

struct Config {
    addr: SocketAddr,
    log: Option<String>,
    reply: String,
    tick_ms: u64,
    manual_ticks: bool,
    events: Option<Vec<String>>,
    queued: Vec<Vec<String>>,
    target_model: Option<String>,
    target_tools: bool,
    plans: Vec<Plan>,
    /// Whether responses carry a request ID header (`request-id`, or `x-request-id` on the Chat
    /// Completions route).
    request_id: bool,
    /// Headers that every response carries after the request ID.
    headers: Vec<(String, String)>,
}

/// The API whose route a request names: they take the same plans and differ in their streams,
/// bodies and request ID header.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Api {
    /// `POST /v1/messages`.
    Messages,
    /// `POST /v1/chat/completions`.
    ChatCompletions,
}

/// How one targeted Messages or Chat Completions request is answered. Plans
/// are used in order, across both routes; requests after the last plan get
/// `Reply(None)`.
#[derive(Clone, Debug, PartialEq)]
enum Plan {
    /// A normal reply; `Some` replaces the `--reply` text for this request.
    Reply(Option<String>),
    /// An API-style error with this status before any streaming, with extra
    /// response headers such as `retry-after` and, on the Messages route, an
    /// optional `details.error_code` in the body.
    Status(u16, Vec<(String, String)>, Option<String>),
    /// Close the connection in place of the event with this index.
    Drop(usize),
    /// Close the connection after reading the request, before the status line.
    Close,
    /// Like `Close`, but abortive: the connection ends with a TCP reset.
    Reset,
    /// Like `Drop`, but the connection ends with a TCP reset in place of the
    /// event with this index; index 0 resets right after the status line.
    ResetAt(usize),
}

/// How a stream that a plan cuts short ends its connection.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ending {
    /// An orderly close (FIN).
    Close,
    /// A TCP reset (RST), sent when the last handle is dropped.
    Reset,
}

struct Shared {
    config: Config,
    started: Instant,
    seq: AtomicU64,
    log: Mutex<Box<dyn Write + Send>>,
    ticks: Mutex<u64>,
    tick_ready: Condvar,
    queued: Mutex<VecDeque<Vec<String>>>,
    next_plan: AtomicU64,
}

struct Request {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

fn main() -> ExitCode {
    let mut config = match parse_args(env::args().skip(1).collect()) {
        Ok(config) => config,
        Err(message) => {
            eprintln!("mock-provider: {message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let listener = match TcpListener::bind(config.addr) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("mock-provider: cannot bind {}: {error}", config.addr);
            return ExitCode::FAILURE;
        }
    };
    let log: Box<dyn Write + Send> = match &config.log {
        Some(path) => match OpenOptions::new().create(true).append(true).open(path) {
            Ok(file) => Box::new(file),
            Err(error) => {
                eprintln!("mock-provider: cannot open log {path}: {error}");
                return ExitCode::FAILURE;
            }
        },
        None => Box::new(io::stderr()),
    };
    let local = listener.local_addr().expect("bound socket has an address");
    println!("listening http://{local}");
    let _ = io::stdout().flush();

    let queued = Mutex::new(std::mem::take(&mut config.queued).into());
    let shared = Arc::new(Shared {
        config,
        started: Instant::now(),
        seq: AtomicU64::new(0),
        log: Mutex::new(log),
        ticks: Mutex::new(0),
        tick_ready: Condvar::new(),
        queued,
        next_plan: AtomicU64::new(0),
    });
    for stream in listener.incoming().flatten() {
        let shared = Arc::clone(&shared);
        thread::spawn(move || {
            let _ = serve(stream, &shared);
        });
    }
    ExitCode::SUCCESS
}

fn parse_args(args: Vec<String>) -> Result<Config, String> {
    let mut config = Config {
        addr: "127.0.0.1:0".parse().unwrap(),
        log: None,
        reply: "Mock reply.".to_owned(),
        tick_ms: 0,
        manual_ticks: false,
        events: None,
        queued: Vec::new(),
        target_model: None,
        target_tools: false,
        plans: Vec::new(),
        request_id: true,
        headers: Vec::new(),
    };
    let mut args = args.into_iter();
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--addr" => {
                let addr: SocketAddr = value()?.parse().map_err(|e| format!("--addr: {e}"))?;
                if !addr.ip().is_loopback() {
                    return Err("--addr must be a loopback address".to_owned());
                }
                config.addr = addr;
            }
            "--log" => config.log = Some(value()?),
            "--reply" => config.reply = value()?,
            "--tick-ms" => {
                config.tick_ms = value()?.parse().map_err(|e| format!("--tick-ms: {e}"))?
            }
            "--target-tools" => config.target_tools = true,
            "--manual-ticks" => config.manual_ticks = true,
            "--events" => {
                let path = value()?;
                let text =
                    fs::read_to_string(&path).map_err(|e| format!("--events {path}: {e}"))?;
                config.events = Some(split_events(&text));
            }
            "--queue-events" => {
                let path = value()?;
                let text =
                    fs::read_to_string(&path).map_err(|e| format!("--queue-events {path}: {e}"))?;
                config.queued.push(split_events(&text));
            }
            "--target-model" => config.target_model = Some(value()?),
            "--respond" => config.plans.push(parse_plan(&value()?)?),
            "--no-request-id" => config.request_id = false,
            "--header" => {
                let pair = value()?;
                let header = parse_header(&pair)
                    .ok_or_else(|| format!("--header {pair}: expected NAME=VALUE"))?;
                config.headers.push(header);
            }
            "-h" | "--help" => return Err("help requested".to_owned()),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(config)
}

fn parse_plan(spec: &str) -> Result<Plan, String> {
    let (kind, arg) = match spec.split_once(':') {
        Some((kind, arg)) => (kind, Some(arg)),
        None => (spec, None),
    };
    let number = |arg: Option<&str>| {
        arg.and_then(|a| a.parse().ok())
            .ok_or_else(|| format!("--respond {spec}: expected a number after ':'"))
    };
    match kind {
        "reply" => Ok(Plan::Reply(arg.map(str::to_owned))),
        "status" => {
            let mut parts = arg.unwrap_or("").split(';');
            let status = number(parts.next())? as u16;
            let mut headers = Vec::new();
            let mut error_code = None;
            for pair in parts {
                if let Some(code) = pair.strip_prefix("error_code=") {
                    if !is_error_code(code) {
                        return Err(format!(
                            "--respond {spec}: error_code must match [a-z][a-z0-9_]{{0,63}}"
                        ));
                    }
                    error_code = Some(code.to_owned());
                } else {
                    headers.push(parse_header(pair).ok_or_else(|| {
                        format!("--respond {spec}: expected NAME=VALUE after ';'")
                    })?);
                }
            }
            Ok(Plan::Status(status, headers, error_code))
        }
        "drop" => Ok(Plan::Drop(number(arg)?)),
        "close" if arg.is_none() => Ok(Plan::Close),
        "reset" if arg.is_none() => Ok(Plan::Reset),
        "reset" => Ok(Plan::ResetAt(number(arg)?)),
        _ => Err(format!(
            "--respond {spec}: expected reply[:TEXT], status:CODE[;NAME=VALUE]..., drop:N, close, reset or reset:N"
        )),
    }
}

/// An error code as the API writes it in `details.error_code`: a lowercase
/// letter, then up to 63 lowercase letters, digits or underscores.
fn is_error_code(code: &str) -> bool {
    let mut bytes = code.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && code.len() <= 64
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// A response header given as `NAME=VALUE`: a token name and a value without
/// line breaks.
fn parse_header(pair: &str) -> Option<(String, String)> {
    let (name, value) = pair.split_once('=')?;
    let token = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    (token && !value.contains(['\r', '\n'])).then(|| (name.to_owned(), value.to_owned()))
}

/// An events file holds raw SSE events separated by blank lines.
fn split_events(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .split("\n\n")
        .map(str::trim)
        .filter(|block| !block.is_empty())
        .map(str::to_owned)
        .collect()
}

fn serve(stream: TcpStream, shared: &Shared) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    while let Some(request) = read_request(&mut reader)? {
        let close = header(&request, "connection").is_some_and(|v| v.eq_ignore_ascii_case("close"));
        let path = request.target.split('?').next().unwrap_or("").to_owned();
        if path.starts_with("/__mock/") {
            control(&request, &path, &mut writer, shared)?;
        } else {
            let seq = shared.seq.fetch_add(1, Ordering::SeqCst) + 1;
            log_request(shared, seq, &request, &path);
            let (status, events, completed) = respond(&request, &path, seq, &mut writer, shared);
            log_line(
                shared,
                &format!(
                    "{{\"type\":\"response\",\"seq\":{seq},\"tMs\":{},\"status\":{status},\"eventsWritten\":{events},\"completed\":{completed}}}",
                    shared.started.elapsed().as_millis()
                ),
            );
            if !completed {
                return Ok(());
            }
        }
        if close {
            return Ok(());
        }
    }
    Ok(())
}

fn read_request(reader: &mut impl BufRead) -> io::Result<Option<Request>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let mut parts = line.trim_end().splitn(3, ' ');
    let method = parts.next().unwrap_or("").to_owned();
    let target = parts.next().unwrap_or("").to_owned();
    let mut headers = Vec::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let text = line.trim_end_matches(['\r', '\n']);
        if text.is_empty() {
            break;
        }
        if let Some((name, value)) = text.split_once(':') {
            headers.push((name.trim().to_owned(), value.trim().to_owned()));
        }
    }
    let mut request = Request {
        method,
        target,
        headers,
        body: Vec::new(),
    };
    if header(&request, "transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked")) {
        loop {
            line.clear();
            reader.read_line(&mut line)?;
            let size = usize::from_str_radix(line.trim().split(';').next().unwrap_or("0"), 16)
                .unwrap_or(0);
            let mut chunk = vec![0; size + 2];
            reader.read_exact(&mut chunk)?;
            if size == 0 {
                break;
            }
            request.body.extend_from_slice(&chunk[..size]);
        }
    } else if let Some(length) =
        header(&request, "content-length").and_then(|v| v.parse::<usize>().ok())
    {
        request.body = vec![0; length];
        reader.read_exact(&mut request.body)?;
    }
    Ok(Some(request))
}

fn header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    request
        .headers
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.as_str())
}

fn control(
    request: &Request,
    path: &str,
    writer: &mut TcpStream,
    shared: &Shared,
) -> io::Result<()> {
    match path {
        "/__mock/tick" => {
            let count = request
                .target
                .split_once("n=")
                .and_then(|(_, n)| n.split('&').next()?.parse::<u64>().ok())
                .unwrap_or(1);
            log_line(
                shared,
                &format!(
                    "{{\"type\":\"tick\",\"n\":{count},\"tMs\":{}}}",
                    shared.started.elapsed().as_millis()
                ),
            );
            *shared.ticks.lock().unwrap() += count;
            shared.tick_ready.notify_all();
            write_plain(writer, 204, "")
        }
        "/__mock/shutdown" => {
            write_plain(writer, 204, "")?;
            // Held to the end: the exit would cut the record that is being written.
            let _log = shared.log.lock().unwrap();
            std::process::exit(0);
        }
        _ => write_plain(writer, 404, ""),
    }
}

fn respond(
    request: &Request,
    path: &str,
    seq: u64,
    writer: &mut TcpStream,
    shared: &Shared,
) -> (u16, usize, bool) {
    let body = String::from_utf8_lossy(&request.body);
    let api = match (request.method.as_str(), path) {
        ("POST", "/v1/chat/completions") => Api::ChatCompletions,
        _ => Api::Messages,
    };
    let id = request_id(shared, seq, api);
    let result = match (request.method.as_str(), path) {
        ("POST", "/v1/messages" | "/v1/chat/completions") => {
            let model = json_string_field(&body, "model").unwrap_or_else(|| "unknown".to_owned());
            let targeted = shared
                .config
                .target_model
                .as_deref()
                .is_none_or(|target| target == model)
                && (!shared.config.target_tools || json_field_value(&body, "tools").is_some());
            let plan = if targeted {
                let index = shared.next_plan.fetch_add(1, Ordering::SeqCst) as usize;
                shared.config.plans.get(index).cloned()
            } else {
                None
            }
            .unwrap_or(Plan::Reply(None));
            let reply = match &plan {
                Plan::Reply(Some(text)) => text.as_str(),
                _ => shared.config.reply.as_str(),
            };
            match plan {
                Plan::Status(status, headers, code) => {
                    let body = error_body(api, status, code.as_deref());
                    write_json(writer, status, &id, &body, &headers).map(|_| status)
                }
                Plan::Close => {
                    log_dropped(shared, seq, 0);
                    let _ = writer.shutdown(Shutdown::Both);
                    return (0, 0, false);
                }
                Plan::Reset => {
                    log_dropped(shared, seq, 0);
                    end_connection(writer, Ending::Reset);
                    return (0, 0, false);
                }
                Plan::Drop(_) | Plan::ResetAt(_) | Plan::Reply(_)
                    if json_bool_field(&body, "stream") == Some(true) =>
                {
                    let cut_at = match plan {
                        Plan::Drop(index) => Some((index, Ending::Close)),
                        Plan::ResetAt(index) => Some((index, Ending::Reset)),
                        _ => None,
                    };
                    let stream = Stream {
                        api,
                        seq,
                        model: &model,
                        body: &body,
                        reply,
                        usage: json_bool_field(&body, "include_usage") == Some(true),
                    };
                    return stream_reply(writer, shared, &stream, targeted, cut_at);
                }
                Plan::Drop(_) | Plan::ResetAt(_) => {
                    let ending = match plan {
                        Plan::ResetAt(_) => Ending::Reset,
                        _ => Ending::Close,
                    };
                    log_dropped(shared, seq, 0);
                    end_connection(writer, ending);
                    return (0, 0, false);
                }
                Plan::Reply(_) => {
                    let message = match api {
                        Api::Messages => message_json(seq, &model, reply),
                        Api::ChatCompletions => completion_json(seq, &model, reply),
                    };
                    write_json(writer, 200, &id, &message, &[]).map(|_| 200)
                }
            }
        }
        ("POST", "/v1/messages/count_tokens") => {
            write_json(writer, 200, &id, "{\"input_tokens\":12}", &[]).map(|_| 200)
        }
        _ => write_json(
            writer,
            404,
            &id,
            "{\"type\":\"error\",\"error\":{\"type\":\"not_found_error\",\"message\":\"mock-provider: no route\"}}",
            &[],
        )
        .map(|_| 404),
    };
    match result {
        Ok(status) => (status, 0, true),
        Err(_) => (0, 0, false),
    }
}

/// A streamed reply to one request: its API, sequence number, the requested
/// model, the reply text and whether a Chat Completions stream ends with a
/// usage chunk (`stream_options.include_usage`).
struct Stream<'a> {
    body: &'a str,
    api: Api,
    seq: u64,
    model: &'a str,
    reply: &'a str,
    usage: bool,
}

fn stream_reply(
    writer: &mut TcpStream,
    shared: &Shared,
    stream: &Stream,
    targeted: bool,
    cut_at: Option<(usize, Ending)>,
) -> (u16, usize, bool) {
    let seq = stream.seq;
    // Only targeted requests are held or take a queued script; side requests
    // such as session titles get the plain reply at once.
    let held = shared.config.manual_ticks && targeted;
    let queued = targeted
        .then(|| take_script(&mut shared.queued.lock().unwrap(), stream.body))
        .flatten();
    let (queued, answer) = match queued {
        Some((script, answer)) => (Some(script), answer),
        None => (None, Answer::default()),
    };
    if let Some(gate) = &answer.gate {
        if !wait_gate(shared, writer, seq, gate) {
            log_closed(shared, seq, 0);
            return (200, 0, false);
        }
    }
    if let Some(ms) = answer.delay {
        thread::sleep(Duration::from_millis(ms));
    }
    if let Some((status, headers, code)) = answer.status {
        let id = request_id(shared, seq, stream.api);
        let body = error_body(stream.api, status, code.as_deref());
        return match write_json(writer, status, &id, &body, &headers) {
            Ok(_) => (status, 0, true),
            Err(_) => (0, 0, false),
        };
    }
    let events: VecDeque<String> = match queued.as_ref().or(shared.config.events.as_ref()) {
        Some(script) => script
            .iter()
            .map(|event| {
                let mut event = event.replace("{{model}}", stream.model);
                // A queued SendMessage or TaskStop names the sub-agent the last launch result
                // gave.
                if event.contains("{{agent_id}}") {
                    if let Some((_, rest)) = stream.body.rsplit_once("agentId: ") {
                        let id: String = rest
                            .chars()
                            .take_while(char::is_ascii_alphanumeric)
                            .collect();
                        event = event.replace("{{agent_id}}", &id);
                    }
                }
                // A queued Write can name the plan file the plan-mode reminder gave.
                if event.contains("{{plan_file}}") {
                    if let Some(path) = plan_file(stream.body) {
                        event = event.replace("{{plan_file}}", &escape(path));
                    }
                }
                // A queued Workflow call resumes the run a notice or a prompt named.
                if event.contains("{{workflow_run}}") {
                    if let Some((script, run)) = resumable_run(stream.body) {
                        event = event
                            .replace("{{workflow_script}}", &escape(script))
                            .replace("{{workflow_run}}", run);
                    }
                }
                // A queued Read needs the random path from Bash's preceding tool result.
                // The request already escaped it once. partial_json adds a second layer.
                if event.contains("{{task_output}}") {
                    if let Some((path, _)) = stream
                        .body
                        .rsplit_once("Output is being written to: ")
                        .and_then(|(_, rest)| rest.split_once(". You will"))
                    {
                        return event.replace("{{task_output}}", &escape(path));
                    }
                }
                // A queued shutdown approval names the request its conversation was sent.
                if event.contains("{{shutdown_id}}") {
                    if let Some((_, rest)) = stream.body.rsplit_once(r#"\"requestId\":\""#) {
                        let id = rest.split_once('\\').map_or(rest, |(id, _)| id);
                        return event.replace("{{shutdown_id}}", id);
                    }
                }
                // A queued SendMessage can name the sub-agent a ListAgents result listed by ID.
                if event.contains("{{listed_agent}}") {
                    if let Some(id) = listed_agent(stream.body) {
                        return event.replace("{{listed_agent}}", id);
                    }
                }
                event
            })
            .collect(),
        None => match stream.api {
            Api::Messages => default_events(seq, stream.model, stream.reply),
            Api::ChatCompletions => chat_events(seq, stream.model, stream.reply, stream.usage),
        },
    };
    let total = events.len();
    let head = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream; charset=utf-8\r\ncache-control: no-cache\r\n\
{}transfer-encoding: chunked\r\nconnection: keep-alive\r\n\r\n",
        request_id(shared, seq, stream.api)
    );
    if writer
        .write_all(head.as_bytes())
        .and_then(|_| writer.flush())
        .is_err()
    {
        return (200, 0, false);
    }
    let mut written = 0;
    for event in events {
        if !wait_tick(shared, writer, held) {
            log_closed(shared, seq, written);
            return (200, written, false);
        }
        if let Some((_, ending)) = cut_at.filter(|&(index, _)| index == written) {
            log_dropped(shared, seq, written);
            cut_stream(writer, ending);
            return (200, written, false);
        }
        let data = format!("{event}\n\n");
        let chunk = format!("{:x}\r\n{data}\r\n", data.len());
        if writer
            .write_all(chunk.as_bytes())
            .and_then(|_| writer.flush())
            .is_err()
        {
            return (200, written, false);
        }
        log_line(
            shared,
            &format!(
                "{{\"type\":\"event\",\"seq\":{seq},\"index\":{written},\"tMs\":{}}}",
                shared.started.elapsed().as_millis()
            ),
        );
        written += 1;
    }
    if let Some((_, ending)) = cut_at.filter(|&(index, _)| index >= total) {
        if !wait_tick(shared, writer, held) {
            log_closed(shared, seq, written);
            return (200, written, false);
        }
        log_dropped(shared, seq, written);
        cut_stream(writer, ending);
        return (200, written, false);
    }
    let done = writer
        .write_all(b"0\r\n\r\n")
        .and_then(|_| writer.flush())
        .is_ok();
    (200, written, done)
}

/// An API error to answer with: its status, response headers and error code.
type ApiError = (u16, Vec<(String, String)>, Option<String>);

/// How a queued script's directives answer: after the file `gate` exists, `delay` ms after the
/// request arrived, with the API error `status` in place of the stream: its status, response
/// headers and error code.
#[derive(Default)]
struct Answer {
    gate: Option<String>,
    delay: Option<u64>,
    status: Option<ApiError>,
}

/// The ID of the last sub-agent a ListAgents result of the request `body` lists by its ID: a row
/// of two spaces, `a` and 16 hexadecimal digits, after an escaped line end.
fn listed_agent(body: &str) -> Option<&str> {
    body.rsplit(r"\n  ").find_map(|rest| {
        let id = rest.split_once("  ")?.0;
        let hex = id.strip_prefix('a')?;
        (hex.len() == 16 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
    })
}

/// The plan file a plan-mode reminder of the request `body` names, as the body escapes it.
fn plan_file(body: &str) -> Option<&str> {
    ["Create the plan at ", "Read the existing plan at "]
        .into_iter()
        .find_map(|marker| {
            let rest = body.split_once(marker)?.1;
            Some(&rest[..rest.find(".md")? + ".md".len()])
        })
}

/// The script file and the run of the last `Workflow({scriptPath: '…', resumeFromRunId: '…'})`
/// the request `body` holds, as the body escapes them.
fn resumable_run(body: &str) -> Option<(&str, &str)> {
    let (_, call) = body.rsplit_once("Workflow({scriptPath: '")?;
    let (script, run) = call.split_once("', resumeFromRunId: '")?;
    Some((script, run.split_once('\'')?.0))
}

/// Takes the first queued script whose directives accept a request with `body`, and gives its
/// events with how it answers. A script opens with directive lines: `@match TEXT` (the body holds
/// TEXT), `@unless TEXT` (it does not), `@hold PATH` (the reply waits until the file PATH
/// exists), `@delay MS` (it waits MS milliseconds) and `@status CODE[;NAME=VALUE]...` (it is that
/// API error, as `--respond status:` takes it). A script without directives accepts every request.
fn take_script(queued: &mut VecDeque<Vec<String>>, body: &str) -> Option<(Vec<String>, Answer)> {
    let accepts = |script: &Vec<String>| {
        directives(script).all(|(name, value)| match name {
            "@match" => body.contains(value),
            "@unless" => !body.contains(value),
            _ => true,
        })
    };
    let at = queued.iter().position(accepts)?;
    let script = queued.remove(at)?;
    let value = |directive: &str| {
        directives(&script)
            .find(|(name, _)| *name == directive)
            .map(|(_, value)| value.to_owned())
    };
    let answer = Answer {
        gate: value("@hold"),
        delay: value("@delay").and_then(|ms| ms.parse().ok()),
        status: value("@status").and_then(|spec| match parse_plan(&format!("status:{spec}")) {
            Ok(Plan::Status(status, headers, code)) => Some((status, headers, code)),
            _ => None,
        }),
    };
    let mut events = script;
    if directives(&events).next().is_some() {
        events.remove(0);
    }
    Some((events, answer))
}

/// Only an opening block made entirely of known directives controls the script.
/// All other blocks pass through as raw events.
fn directives(script: &[String]) -> impl Iterator<Item = (&str, &str)> {
    let opening = script.first().filter(|block| {
        block.lines().all(|line| {
            matches!(
                line.split_once(' '),
                Some(("@match" | "@unless" | "@hold" | "@delay" | "@status", _))
            )
        })
    });
    opening
        .into_iter()
        .flat_map(|block| block.lines())
        .filter_map(|line| line.split_once(' '))
}

/// Holds a reply until the file `gate` exists, logged as `{"type":"held"}` and
/// `{"type":"released"}`; false if the client closes the connection first.
fn wait_gate(shared: &Shared, peer: &TcpStream, seq: u64, gate: &str) -> bool {
    let at = || shared.started.elapsed().as_millis();
    log_line(
        shared,
        &format!("{{\"type\":\"held\",\"seq\":{seq},\"tMs\":{}}}", at()),
    );
    while !std::path::Path::new(gate).exists() {
        if peer_closed(peer) {
            return false;
        }
        thread::sleep(Duration::from_millis(20));
    }
    log_line(
        shared,
        &format!("{{\"type\":\"released\",\"seq\":{seq},\"tMs\":{}}}", at()),
    );
    true
}

/// Waits for the next release. A held stream waits for a manual tick and
/// returns false if the client closes the connection first.
fn wait_tick(shared: &Shared, peer: &TcpStream, held: bool) -> bool {
    if held {
        let mut ticks = shared.ticks.lock().unwrap();
        while *ticks == 0 {
            if peer_closed(peer) {
                return false;
            }
            ticks = shared
                .tick_ready
                .wait_timeout(ticks, Duration::from_millis(50))
                .unwrap()
                .0;
        }
        *ticks -= 1;
    } else if shared.config.tick_ms > 0 {
        thread::sleep(Duration::from_millis(shared.config.tick_ms));
    }
    true
}

/// True once the client has closed or reset its side of the connection.
fn peer_closed(stream: &TcpStream) -> bool {
    if stream.set_nonblocking(true).is_err() {
        return true;
    }
    let mut byte = [0u8; 1];
    let closed = match stream.peek(&mut byte) {
        Ok(0) => true,
        Ok(_) => false,
        Err(error) => error.kind() != io::ErrorKind::WouldBlock,
    };
    let _ = stream.set_nonblocking(false);
    closed
}

/// Ends a stream that a plan cuts short.
fn cut_stream(writer: &TcpStream, ending: Ending) {
    #[cfg(windows)]
    if ending == Ending::Reset {
        if let Err(error) = pad_reset(writer) {
            eprintln!("mock-provider: cannot send what precedes a reset: {error}");
            return;
        }
    }
    end_connection(writer, ending);
}

/// Sends comment lines, which a client skips, before a reset. On Windows a
/// reset discards what the client has not taken yet, the status line too, so
/// the padding is more than the client's socket holds. Without a send buffer
/// the write ends once the client's side has all of it, and by then the client
/// has taken what precedes.
#[cfg(windows)]
fn pad_reset(mut writer: &TcpStream) -> io::Result<()> {
    const SO_SNDBUF: i32 = 0x1001;
    set_socket_option(writer, SO_SNDBUF, &0i32)?;
    let lines = format!(":{}\n", " ".repeat(64 * 1024 - 2)).repeat(64);
    writer.write_all(format!("{:x}\r\n{lines}\r\n", lines.len()).as_bytes())
}

/// Ends a connection that a plan cuts short. A reset is sent when the caller
/// drops the last handle to the socket.
fn end_connection(writer: &TcpStream, ending: Ending) {
    match ending {
        Ending::Close => {
            let _ = writer.shutdown(Shutdown::Both);
        }
        Ending::Reset => {
            if let Err(error) = set_linger_zero(writer) {
                eprintln!("mock-provider: cannot arm a reset: {error}");
            }
        }
    }
}

/// Turns on SO_LINGER with a zero timeout, so closing the socket sends a TCP
/// reset instead of a FIN. `TcpStream::set_linger` is not stable yet.
#[cfg(windows)]
fn set_linger_zero(stream: &TcpStream) -> io::Result<()> {
    #[repr(C)]
    struct Linger {
        l_onoff: u16,
        l_linger: u16,
    }
    const SO_LINGER: i32 = 0x0080;
    let linger = Linger {
        l_onoff: 1,
        l_linger: 0,
    };
    set_socket_option(stream, SO_LINGER, &linger)
}

/// Sets the option `name` of the socket level to `value`, a C value of the type
/// that the option takes.
#[cfg(windows)]
fn set_socket_option<T>(stream: &TcpStream, name: i32, value: &T) -> io::Result<()> {
    use std::os::windows::io::AsRawSocket;

    #[link(name = "ws2_32")]
    extern "system" {
        fn setsockopt(socket: usize, level: i32, name: i32, value: *const u8, len: i32) -> i32;
        fn WSAGetLastError() -> i32;
    }
    const SOL_SOCKET: i32 = 0xffff;
    // SAFETY: the socket handle is open for the borrow, and the option value
    // is a live `T` of the size passed.
    let result = unsafe {
        setsockopt(
            stream.as_raw_socket() as usize,
            SOL_SOCKET,
            name,
            std::ptr::from_ref(value).cast(),
            std::mem::size_of::<T>() as i32,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        // SAFETY: reads the calling thread's last Winsock error.
        Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }))
    }
}

#[cfg(unix)]
fn set_linger_zero(stream: &TcpStream) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    use std::os::raw::c_int;

    #[repr(C)]
    struct Linger {
        l_onoff: c_int,
        l_linger: c_int,
    }
    extern "C" {
        fn setsockopt(
            fd: c_int,
            level: c_int,
            name: c_int,
            value: *const Linger,
            len: u32,
        ) -> c_int;
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    const SOL_SOCKET_SO_LINGER: (c_int, c_int) = (1, 13);
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    const SOL_SOCKET_SO_LINGER: (c_int, c_int) = (0xffff, 0x0080);
    let linger = Linger {
        l_onoff: 1,
        l_linger: 0,
    };
    let (level, name) = SOL_SOCKET_SO_LINGER;
    let size = std::mem::size_of::<Linger>() as u32;
    // SAFETY: the descriptor is open for the borrow, and the option value is a
    // live `linger` struct of the size passed.
    let result = unsafe { setsockopt(stream.as_raw_fd(), level, name, &linger, size) };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn log_closed(shared: &Shared, seq: u64, written: usize) {
    log_line(
        shared,
        &format!(
            "{{\"type\":\"closed\",\"seq\":{seq},\"tMs\":{},\"eventsWritten\":{written}}}",
            shared.started.elapsed().as_millis()
        ),
    );
}

fn log_dropped(shared: &Shared, seq: u64, written: usize) {
    log_line(
        shared,
        &format!(
            "{{\"type\":\"dropped\",\"seq\":{seq},\"tMs\":{},\"eventsWritten\":{written}}}",
            shared.started.elapsed().as_millis()
        ),
    );
}

/// Error bodies in the shape the route's API uses. An error code is written
/// as `details.error_code` on the Messages route and ignored on the other.
fn error_body(api: Api, status: u16, error_code: Option<&str>) -> String {
    if api == Api::ChatCompletions {
        return chat_error_body(status);
    }
    let (kind, message) = match status {
        400 => ("invalid_request_error", "mock-provider: invalid request"),
        401 => ("authentication_error", "invalid x-api-key"),
        403 => ("permission_error", "mock-provider: permission denied"),
        404 => ("not_found_error", "mock-provider: not found"),
        429 => ("rate_limit_error", "mock-provider: rate limited"),
        529 => ("overloaded_error", "Overloaded"),
        _ => ("api_error", "Internal server error"),
    };
    let details = error_code
        .map(|code| format!(",\"details\":{{\"error_code\":\"{code}\"}}"))
        .unwrap_or_default();
    format!(
        "{{\"type\":\"error\",\"error\":{{\"type\":\"{kind}\",\"message\":\"{message}\"{details}}}}}"
    )
}

/// Error bodies in the shape the Chat Completions API uses: `error` with its message, type,
/// param and code.
fn chat_error_body(status: u16) -> String {
    let (kind, code, message) = match status {
        400 => (
            "invalid_request_error",
            None,
            "mock-provider: invalid request",
        ),
        401 => (
            "invalid_request_error",
            Some("invalid_api_key"),
            "Incorrect API key provided",
        ),
        403 => (
            "invalid_request_error",
            None,
            "mock-provider: permission denied",
        ),
        404 => (
            "invalid_request_error",
            Some("model_not_found"),
            "mock-provider: not found",
        ),
        429 => (
            "requests",
            Some("rate_limit_exceeded"),
            "mock-provider: rate limited",
        ),
        _ => (
            "server_error",
            None,
            "The server had an error while processing your request",
        ),
    };
    let code = code.map_or("null".to_owned(), |code| format!("\"{code}\""));
    format!(
        "{{\"error\":{{\"message\":\"{message}\",\"type\":\"{kind}\",\"param\":null,\"code\":{code}}}}}"
    )
}

/// The default Chat Completions stream: a chunk with the assistant role and empty content, one
/// content chunk per word of `reply`, a chunk with finish_reason `stop`, with `usage` a chunk of
/// the usage (12 prompt and 5 completion tokens) and no choices, then `[DONE]`.
fn chat_events(seq: u64, model: &str, reply: &str, usage: bool) -> VecDeque<String> {
    let model = escape(model);
    let chunk = |choices: String| {
        format!(
            "data: {{\"id\":\"chatcmpl-mock-{seq:06}\",\"object\":\"chat.completion.chunk\",\"created\":0,\"model\":\"{model}\",{choices}}}"
        )
    };
    let choice = |delta: String, finish: &str| {
        chunk(format!(
            "\"choices\":[{{\"index\":0,\"delta\":{{{delta}}},\"finish_reason\":{finish}}}]"
        ))
    };
    let mut events = VecDeque::new();
    events.push_back(choice(
        "\"role\":\"assistant\",\"content\":\"\"".to_owned(),
        "null",
    ));
    for piece in split_words(reply) {
        events.push_back(choice(format!("\"content\":\"{}\"", escape(piece)), "null"));
    }
    events.push_back(choice(String::new(), "\"stop\""));
    if usage {
        events.push_back(chunk(
            "\"choices\":[],\"usage\":{\"prompt_tokens\":12,\"completion_tokens\":5,\"total_tokens\":17}"
                .to_owned(),
        ));
    }
    events.push_back("data: [DONE]".to_owned());
    events
}

/// A complete chat completion, for a request that does not ask for a stream.
fn completion_json(seq: u64, model: &str, reply: &str) -> String {
    format!(
        "{{\"id\":\"chatcmpl-mock-{seq:06}\",\"object\":\"chat.completion\",\"created\":0,\"model\":\"{}\",\"choices\":[{{\"index\":0,\"message\":{{\"role\":\"assistant\",\"content\":\"{}\"}},\"finish_reason\":\"stop\"}}],\"usage\":{{\"prompt_tokens\":12,\"completion_tokens\":5,\"total_tokens\":17}}}}",
        escape(model),
        escape(reply)
    )
}

fn default_events(seq: u64, model: &str, reply: &str) -> VecDeque<String> {
    let model = escape(model);
    let mut events = VecDeque::new();
    events.push_back(format!(
        "event: message_start\ndata: {{\"type\":\"message_start\",\"message\":{{\"id\":\"msg_mock_{seq:06}\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"{model}\",\"content\":[],\"stop_reason\":null,\"stop_sequence\":null,\"usage\":{{\"input_tokens\":12,\"cache_creation_input_tokens\":0,\"cache_read_input_tokens\":0,\"output_tokens\":1}}}}}}"
    ));
    events.push_back(
        "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}".to_owned(),
    );
    for piece in split_words(reply) {
        events.push_back(format!(
            "event: content_block_delta\ndata: {{\"type\":\"content_block_delta\",\"index\":0,\"delta\":{{\"type\":\"text_delta\",\"text\":\"{}\"}}}}",
            escape(piece)
        ));
    }
    events.push_back(
        "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":0}".to_owned(),
    );
    events.push_back(
        "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\",\"stop_sequence\":null},\"usage\":{\"output_tokens\":5}}".to_owned(),
    );
    events.push_back("event: message_stop\ndata: {\"type\":\"message_stop\"}".to_owned());
    events
}

/// Split after each run of whitespace so the pieces concatenate to the input.
fn split_words(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut in_space = false;
    for (i, ch) in text.char_indices() {
        if ch.is_whitespace() {
            in_space = true;
        } else if in_space {
            pieces.push(&text[start..i]);
            start = i;
            in_space = false;
        }
    }
    if start < text.len() {
        pieces.push(&text[start..]);
    }
    pieces
}

fn message_json(seq: u64, model: &str, reply: &str) -> String {
    format!(
        "{{\"id\":\"msg_mock_{seq:06}\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"{}\",\"content\":[{{\"type\":\"text\",\"text\":\"{}\"}}],\"stop_reason\":\"end_turn\",\"stop_sequence\":null,\"usage\":{{\"input_tokens\":12,\"cache_creation_input_tokens\":0,\"cache_read_input_tokens\":0,\"output_tokens\":5}}}}",
        escape(model),
        escape(reply)
    )
}

/// The request ID header line of the response to request `seq`, `request-id` or, on the Chat
/// Completions route, `x-request-id`, or nothing with `--no-request-id`, followed by the
/// `--header` lines.
fn request_id(shared: &Shared, seq: u64, api: Api) -> String {
    let name = match api {
        Api::Messages => "request-id",
        Api::ChatCompletions => "x-request-id",
    };
    let id = match shared.config.request_id {
        true => format!("{name}: req_mock_{seq:06}\r\n"),
        false => String::new(),
    };
    let extra: String = shared
        .config
        .headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    id + &extra
}

fn write_json(
    writer: &mut TcpStream,
    status: u16,
    request_id: &str,
    body: &str,
    extra: &[(String, String)],
) -> io::Result<()> {
    let extra: String = extra
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    let head = format!(
        "HTTP/1.1 {status} {}\r\ncontent-type: application/json\r\n{request_id}{extra}content-length: {}\r\nconnection: keep-alive\r\n\r\n",
        reason(status),
        body.len()
    );
    writer.write_all(head.as_bytes())?;
    writer.write_all(body.as_bytes())?;
    writer.flush()
}

fn write_plain(writer: &mut TcpStream, status: u16, body: &str) -> io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status} {}\r\ncontent-length: {}\r\nconnection: keep-alive\r\n\r\n",
        reason(status),
        body.len()
    );
    writer.write_all(head.as_bytes())?;
    writer.write_all(body.as_bytes())?;
    writer.flush()
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        529 => "Overloaded",
        _ => "Status",
    }
}

fn log_request(shared: &Shared, seq: u64, request: &Request, path: &str) {
    let headers: Vec<String> = request
        .headers
        .iter()
        .map(|(n, v)| format!("[\"{}\",\"{}\"]", escape(n), escape(v)))
        .collect();
    log_line(
        shared,
        &format!(
            "{{\"type\":\"request\",\"seq\":{seq},\"tMs\":{},\"method\":\"{}\",\"target\":\"{}\",\"path\":\"{}\",\"headers\":[{}],\"bodyUtf8\":\"{}\"}}",
            shared.started.elapsed().as_millis(),
            escape(&request.method),
            escape(&request.target),
            escape(path),
            headers.join(","),
            escape(&String::from_utf8_lossy(&request.body))
        ),
    );
}

fn log_line(shared: &Shared, line: &str) {
    let mut log = shared.log.lock().unwrap();
    // One write for a record and its newline: the stand-ins that follow each other on one file
    // would otherwise take a record cut from its newline and their next one for one line.
    let _ = log.write_all(format!("{line}\n").as_bytes());
    let _ = log.flush();
}

/// Finds `"name": "<value>"` in a JSON object body without a full parser.
fn json_string_field(body: &str, name: &str) -> Option<String> {
    let rest = json_field_value(body, name)?;
    let rest = rest.strip_prefix('"')?;
    let mut value = String::new();
    let mut chars = rest.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(value),
            '\\' => value.push(chars.next()?),
            _ => value.push(ch),
        }
    }
    None
}

fn json_bool_field(body: &str, name: &str) -> Option<bool> {
    let rest = json_field_value(body, name)?;
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn json_field_value<'a>(body: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("\"{name}\"");
    let at = body.find(&key)? + key.len();
    let rest = body[at..].trim_start().strip_prefix(':')?;
    Some(rest.trim_start())
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_pieces_concatenate_to_the_reply() {
        assert_eq!(split_words("Mock reply."), ["Mock ", "reply."]);
        assert_eq!(split_words(" a  b"), [" ", "a  ", "b"]);
        assert_eq!(split_words("Mock reply.").concat(), "Mock reply.");
    }

    #[test]
    fn the_plan_file_is_the_one_a_plan_mode_reminder_names() {
        let body = r#"{"text":"Create the plan at C:\\p\\plans\\a-b.md with Write."}"#;
        assert_eq!(plan_file(body), Some(r"C:\\p\\plans\\a-b.md"));
        let body = r#"{"text":"Read the existing plan at /p/a.md and revise it with Edit."}"#;
        assert_eq!(plan_file(body), Some("/p/a.md"));
        assert_eq!(plan_file("{}"), None);
    }

    #[test]
    fn request_fields_are_found_with_or_without_spaces() {
        let body = r#"{"model": "m\"1", "stream":true}"#;
        assert_eq!(json_string_field(body, "model").as_deref(), Some("m\"1"));
        assert_eq!(json_bool_field(body, "stream"), Some(true));
        assert_eq!(
            json_bool_field(r#"{"stream": false}"#, "stream"),
            Some(false)
        );
        assert_eq!(json_bool_field("{}", "stream"), None);
    }

    #[test]
    fn header_names_keep_their_case_and_match_without_it() {
        let raw = b"POST /v1/messages HTTP/1.1\r\nContent-Type: application/json\r\nx-app: cli\r\nContent-Length: 2\r\n\r\n{}";
        let request = read_request(&mut &raw[..]).unwrap().unwrap();
        let names: Vec<&str> = request.headers.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Content-Type", "x-app", "Content-Length"]);
        assert_eq!(header(&request, "content-type"), Some("application/json"));
        assert_eq!(request.body, b"{}");
    }

    #[test]
    fn plans_parse_with_and_without_arguments() {
        assert_eq!(parse_plan("reply"), Ok(Plan::Reply(None)));
        assert_eq!(
            parse_plan("reply:Hello: world."),
            Ok(Plan::Reply(Some("Hello: world.".to_owned())))
        );
        assert_eq!(
            parse_plan("status:529"),
            Ok(Plan::Status(529, Vec::new(), None))
        );
        assert_eq!(parse_plan("drop:3"), Ok(Plan::Drop(3)));
        assert_eq!(parse_plan("close"), Ok(Plan::Close));
        assert_eq!(parse_plan("reset"), Ok(Plan::Reset));
        assert_eq!(parse_plan("reset:1"), Ok(Plan::ResetAt(1)));
        assert!(parse_plan("status").is_err());
        assert!(parse_plan("drop:x").is_err());
        assert!(parse_plan("close:1").is_err());
        assert!(parse_plan("reset:x").is_err());
        assert!(parse_plan("hang").is_err());
    }

    #[test]
    fn status_plans_carry_response_headers() {
        let header = |n: &str, v: &str| (n.to_owned(), v.to_owned());
        assert_eq!(
            parse_plan("status:429;retry-after=2;x-should-retry=false"),
            Ok(Plan::Status(
                429,
                vec![
                    header("retry-after", "2"),
                    header("x-should-retry", "false")
                ],
                None
            ))
        );
        assert_eq!(
            parse_plan("status:429;retry-after=Wed, 21 Oct 2026 07:28:00 GMT"),
            Ok(Plan::Status(
                429,
                vec![header("retry-after", "Wed, 21 Oct 2026 07:28:00 GMT")],
                None
            ))
        );
        assert!(parse_plan("status:429;retry-after").is_err());
        assert!(parse_plan("status:429;bad name=1").is_err());
        assert!(parse_plan("status:429;=1").is_err());
        assert!(parse_plan("status:x;retry-after=1").is_err());
    }

    #[test]
    fn status_plans_carry_an_error_code_for_the_body() {
        assert_eq!(
            parse_plan("status:429;error_code=enforced_spend_limit_reached;retry-after=1"),
            Ok(Plan::Status(
                429,
                vec![("retry-after".to_owned(), "1".to_owned())],
                Some("enforced_spend_limit_reached".to_owned())
            ))
        );
        assert!(parse_plan("status:429;error_code=").is_err());
        assert!(parse_plan("status:429;error_code=Spend").is_err());
        assert!(parse_plan("status:429;error_code=1x").is_err());
        assert!(parse_plan("status:429;error_code=a\"b").is_err());
        assert!(parse_plan(&format!("status:429;error_code=a{}", "b".repeat(63))).is_ok());
        assert!(parse_plan(&format!("status:429;error_code=a{}", "b".repeat(64))).is_err());
        assert_eq!(
            error_body(Api::Messages, 429, Some("contract_spend_limit_reached")),
            r#"{"type":"error","error":{"type":"rate_limit_error","message":"mock-provider: rate limited","details":{"error_code":"contract_spend_limit_reached"}}}"#
        );
        assert_eq!(
            error_body(Api::ChatCompletions, 429, Some("x")),
            error_body(Api::ChatCompletions, 429, None)
        );
    }

    #[test]
    fn error_bodies_name_the_api_error_type() {
        assert_eq!(
            error_body(Api::Messages, 401, None),
            r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#
        );
        assert!(error_body(Api::Messages, 529, None).contains(r#""type":"overloaded_error""#));
        assert!(error_body(Api::Messages, 500, None).contains(r#""type":"api_error""#));
    }

    #[test]
    fn chat_completion_error_bodies_have_the_openai_shape() {
        assert_eq!(
            error_body(Api::ChatCompletions, 401, None),
            r#"{"error":{"message":"Incorrect API key provided","type":"invalid_request_error","param":null,"code":"invalid_api_key"}}"#
        );
        assert_eq!(
            error_body(Api::ChatCompletions, 400, None),
            r#"{"error":{"message":"mock-provider: invalid request","type":"invalid_request_error","param":null,"code":null}}"#
        );
        assert!(error_body(Api::ChatCompletions, 500, None).contains(r#""type":"server_error""#));
        assert!(error_body(Api::ChatCompletions, 503, None).contains(r#""type":"server_error""#));
    }

    #[test]
    fn a_closed_client_is_seen_while_holding() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        assert!(!peer_closed(&server));
        drop(client);
        let deadline = Instant::now() + Duration::from_secs(2);
        while !peer_closed(&server) {
            assert!(Instant::now() < deadline, "closure not detected");
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn events_file_blocks_split_on_blank_lines() {
        let events = split_events("event: a\r\ndata: 1\r\n\r\n\r\nevent: b\ndata: 2\n");
        assert_eq!(events, ["event: a\ndata: 1", "event: b\ndata: 2"]);
    }

    #[test]
    fn queued_event_files_keep_their_order() {
        let dir = env::temp_dir().join(format!("mock-provider-queue-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let first = dir.join("first.sse");
        let second = dir.join("second.sse");
        fs::write(&first, "event: a\ndata: 1\n\nevent: b\ndata: 2\n").unwrap();
        fs::write(&second, "event: c\ndata: 3\n").unwrap();
        let args = [
            "--queue-events",
            first.to_str().unwrap(),
            "--queue-events",
            second.to_str().unwrap(),
        ];
        let parsed = parse_args(args.map(str::to_owned).to_vec());
        let missing = dir.join("missing.sse");
        let error = parse_args(vec![
            "--queue-events".to_owned(),
            missing.display().to_string(),
        ])
        .err();
        fs::remove_dir_all(&dir).unwrap();

        let config = parsed.unwrap();
        assert_eq!(
            config.queued,
            [
                vec!["event: a\ndata: 1", "event: b\ndata: 2"],
                vec!["event: c\ndata: 3"]
            ]
        );
        assert!(config.events.is_none());
        assert!(error.unwrap().starts_with("--queue-events "));
    }

    /// Answers one Messages request for `model` and returns the raw response.
    fn answer(shared: &Shared, seq: u64, model: &str, stream: bool) -> String {
        let body = format!(r#"{{"model":"{model}","stream":{stream}}}"#);
        answer_at(shared, seq, "/v1/messages", &body)
    }

    /// Answers one request to `path` with `body` and returns the raw response.
    fn answer_at(shared: &Shared, seq: u64, path: &str, body: &str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let request = Request {
            method: "POST".to_owned(),
            target: path.to_owned(),
            headers: Vec::new(),
            body: body.as_bytes().to_vec(),
        };
        respond(&request, path, seq, &mut server, shared);
        drop(server);
        let mut response = String::new();
        io::Read::read_to_string(&mut client, &mut response).unwrap();
        response
    }

    /// The data of each server-sent event of a chunked stream response, in order.
    fn stream_data(response: &str) -> Vec<String> {
        let (_, body) = response.split_once("\r\n\r\n").unwrap();
        let mut data = String::new();
        let mut rest = body;
        while let Some((size, after)) = rest.split_once("\r\n") {
            let size = usize::from_str_radix(size, 16).unwrap();
            if size == 0 {
                break;
            }
            data.push_str(&after[..size]);
            rest = &after[size + 2..];
        }
        data.split("\n\n")
            .filter(|event| !event.is_empty())
            .map(|event| event.strip_prefix("data: ").unwrap().to_owned())
            .collect()
    }

    const CHAT: &str = "/v1/chat/completions";

    #[test]
    fn a_chat_completion_streams_content_deltas_a_finish_reason_usage_and_done() {
        let shared = shared_with(&["--reply", "Mock reply."]);
        let body = r#"{"model":"gpt-mock","messages":[],"stream":true,"stream_options":{"include_usage":true}}"#;
        let response = answer_at(&shared, 1, CHAT, body);
        let (head, _) = response.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");
        assert!(head.contains("\r\ncontent-type: text/event-stream; charset=utf-8\r\n"));
        assert!(
            head.contains("\r\nx-request-id: req_mock_000001\r\n"),
            "{head}"
        );
        let chunk = |rest: &str| {
            format!(
                r#"{{"id":"chatcmpl-mock-000001","object":"chat.completion.chunk","created":0,"model":"gpt-mock",{rest}}}"#
            )
        };
        assert_eq!(
            stream_data(&response),
            [
                chunk(
                    r#""choices":[{"index":0,"delta":{"role":"assistant","content":""},"finish_reason":null}]"#
                ),
                chunk(
                    r#""choices":[{"index":0,"delta":{"content":"Mock "},"finish_reason":null}]"#
                ),
                chunk(
                    r#""choices":[{"index":0,"delta":{"content":"reply."},"finish_reason":null}]"#
                ),
                chunk(r#""choices":[{"index":0,"delta":{},"finish_reason":"stop"}]"#),
                chunk(
                    r#""choices":[],"usage":{"prompt_tokens":12,"completion_tokens":5,"total_tokens":17}"#
                ),
                "[DONE]".to_owned(),
            ]
        );
    }

    #[test]
    fn a_chat_completion_stream_has_no_usage_chunk_unless_asked() {
        let shared = shared_with(&["--respond", "reply:Hello world."]);
        let body = r#"{"model":"m","stream":true}"#;
        let data = stream_data(&answer_at(&shared, 2, CHAT, body));
        assert_eq!(data.len(), 5, "{data:?}");
        assert!(data[1].contains(r#""delta":{"content":"Hello "}"#));
        assert!(data[2].contains(r#""delta":{"content":"world."}"#));
        assert!(data.iter().all(|chunk| !chunk.contains("usage")));
        assert_eq!(data[4], "[DONE]");
    }

    #[test]
    fn chat_completions_take_the_plans_and_request_id_options() {
        let shared = shared_with(&[
            "--respond",
            "status:401",
            "--respond",
            "drop:2",
            "--no-request-id",
        ]);
        let body = r#"{"model":"m","stream":true}"#;
        let refused = answer_at(&shared, 1, CHAT, body);
        let (head, error) = refused.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("HTTP/1.1 401 Unauthorized\r\n"), "{head}");
        assert!(!head.to_ascii_lowercase().contains("request-id"), "{head}");
        assert_eq!(error, chat_error_body(401));
        // drop:2 closes the connection in place of the second content chunk.
        let cut = answer_at(&shared, 2, CHAT, body);
        assert!(!cut.ends_with("0\r\n\r\n"), "{cut}");
        let (_, body_text) = cut.split_once("\r\n\r\n").unwrap();
        assert!(body_text.contains(r#""content":"Mock ""#), "{cut}");
        assert!(!body_text.contains(r#""content":"reply.""#), "{cut}");
    }

    #[test]
    fn a_chat_completion_without_a_stream_is_one_object() {
        let shared = shared_with(&["--reply", "Mock reply."]);
        let response = answer_at(&shared, 3, CHAT, r#"{"model":"gpt-mock","stream":false}"#);
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        assert!(head.contains("\r\ncontent-type: application/json\r\n"));
        assert_eq!(
            body,
            r#"{"id":"chatcmpl-mock-000003","object":"chat.completion","created":0,"model":"gpt-mock","choices":[{"index":0,"message":{"role":"assistant","content":"Mock reply."},"finish_reason":"stop"}],"usage":{"prompt_tokens":12,"completion_tokens":5,"total_tokens":17}}"#
        );
    }

    fn answer_stream(shared: &Shared, seq: u64, model: &str) -> String {
        answer(shared, seq, model, true)
    }

    fn shared_with(args: &[&str]) -> Shared {
        let mut config = parse_args(args.iter().map(|a| a.to_string()).collect()).unwrap();
        let queued = Mutex::new(std::mem::take(&mut config.queued).into());
        Shared {
            config,
            started: Instant::now(),
            seq: AtomicU64::new(0),
            log: Mutex::new(Box::new(io::sink())),
            ticks: Mutex::new(0),
            tick_ready: Condvar::new(),
            queued,
            next_plan: AtomicU64::new(0),
        }
    }

    #[test]
    fn a_log_record_and_its_newline_are_one_write() {
        #[derive(Clone, Default)]
        struct Writes(Arc<Mutex<Vec<String>>>);
        impl Write for Writes {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                let written = String::from_utf8_lossy(bytes).into_owned();
                self.0.lock().unwrap().push(written);
                Ok(bytes.len())
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let writes = Writes::default();
        let shared = Shared {
            log: Mutex::new(Box::new(writes.clone())),
            ..shared_with(&["--reply", "Mock reply."])
        };
        log_line(&shared, "a record");
        assert_eq!(*writes.0.lock().unwrap(), ["a record\n"]);
    }

    #[test]
    fn status_plans_send_their_headers_before_the_body() {
        let shared = shared_with(&["--respond", "status:429;retry-after=2;x-should-retry=true"]);
        let response = answer_stream(&shared, 1, "main");
        let (head, body) = response.split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("HTTP/1.1 429 Too Many Requests\r\n"));
        assert!(head.contains("\r\nretry-after: 2\r\n"));
        assert!(head.contains("\r\nx-should-retry: true\r\n"));
        assert!(body.contains(r#""type":"rate_limit_error""#));
        let plain = answer_stream(&shared, 2, "main");
        assert!(plain.starts_with("HTTP/1.1 200 OK\r\n") && !plain.contains("retry-after"));
    }

    #[test]
    fn responses_carry_a_request_id_unless_told_not_to() {
        let shared = shared_with(&["--respond", "status:529"]);
        assert!(answer_stream(&shared, 1, "main").contains("\r\nrequest-id: req_mock_000001\r\n"));
        assert!(answer_stream(&shared, 2, "main").contains("\r\nrequest-id: req_mock_000002\r\n"));
        let shared = shared_with(&["--no-request-id", "--respond", "status:529"]);
        for (seq, stream) in [(1, true), (2, true), (3, false)] {
            let response = answer(&shared, seq, "main", stream);
            let (head, _) = response.split_once("\r\n\r\n").unwrap();
            assert!(!head.to_ascii_lowercase().contains("request-id"), "{head}");
        }
    }

    #[test]
    fn header_options_add_lines_after_the_request_id() {
        let shared = shared_with(&[
            "--no-request-id",
            "--header",
            "request-id=",
            "--header",
            "x-amzn-requestid=amzn-1",
            "--respond",
            "status:529;retry-after=1",
        ]);
        for (seq, stream) in [(1, true), (2, true), (3, false)] {
            let response = answer(&shared, seq, "main", stream);
            let (head, _) = response.split_once("\r\n\r\n").unwrap();
            assert!(
                head.contains("\r\nrequest-id: \r\nx-amzn-requestid: amzn-1\r\n"),
                "{head}"
            );
            assert_eq!(head.matches("request-id").count(), 1, "{head}");
        }
        let shared = shared_with(&["--header", "x-amzn-requestid=amzn-2"]);
        let head = answer_stream(&shared, 7, "main");
        assert!(head.contains("\r\nrequest-id: req_mock_000007\r\nx-amzn-requestid: amzn-2\r\n"));
        assert!(parse_args(vec!["--header".into(), "bad name=1".into()]).is_err());
        assert!(parse_args(vec!["--header".into(), "novalue".into()]).is_err());
    }

    #[test]
    fn a_close_plan_answers_no_byte() {
        let shared = shared_with(&["--respond", "close", "--respond", "close"]);
        assert_eq!(answer(&shared, 1, "main", true), "");
        assert_eq!(answer(&shared, 2, "main", false), "");
        assert!(answer(&shared, 3, "main", true).starts_with("HTTP/1.1 200 OK\r\n"));
    }

    #[test]
    fn a_reset_plan_resets_the_connection_without_a_byte() {
        let shared = shared_with(&["--respond", "reset"]);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let request = Request {
            method: "POST".to_owned(),
            target: "/v1/messages".to_owned(),
            headers: Vec::new(),
            body: br#"{"model":"main","stream":true}"#.to_vec(),
        };
        let outcome = respond(&request, "/v1/messages", 1, &mut server, &shared);
        drop(server);
        let mut received = Vec::new();
        let error = io::Read::read_to_end(&mut client, &mut received).unwrap_err();
        assert_eq!(outcome, (0, 0, false));
        assert!(received.is_empty());
        assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
        assert!(answer(&shared, 2, "main", true).starts_with("HTTP/1.1 200 OK\r\n"));
    }

    #[test]
    fn a_reset_at_plan_resets_the_stream_in_place_of_an_event() {
        let shared = Arc::new(shared_with(&["--tick-ms", "200", "--respond", "reset:1"]));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let server_shared = Arc::clone(&shared);
        let serving = thread::spawn(move || {
            let request = Request {
                method: "POST".to_owned(),
                target: "/v1/messages".to_owned(),
                headers: Vec::new(),
                body: br#"{"model":"main","stream":true}"#.to_vec(),
            };
            respond(&request, "/v1/messages", 1, &mut server, &server_shared)
        });
        // Read event 0 during the tick before the reset, so the reset cannot
        // discard it unread.
        let mut received = Vec::new();
        let mut buffer = [0u8; 4096];
        let error = loop {
            match io::Read::read(&mut client, &mut buffer) {
                Ok(0) => panic!("orderly end of stream instead of a reset"),
                Ok(n) => received.extend_from_slice(&buffer[..n]),
                Err(error) => break error,
            }
        };
        let outcome = serving.join().unwrap();
        let text = String::from_utf8(received).unwrap();
        assert_eq!(outcome, (200, 1, false));
        assert!(text.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(text.contains("event: message_start") && !text.contains("content_block_start"));
        assert_eq!(error.kind(), io::ErrorKind::ConnectionReset);
    }

    #[test]
    fn plain_event_blocks_are_not_queue_directives() {
        for text in [
            "@other value\n\nevent: reply",
            "event: reply\n\n@hold text",
            "@match text\ndata: reply",
        ] {
            let original = split_events(text);
            let mut queue = VecDeque::from([original.clone()]);
            let (events, _) = take_script(&mut queue, "body").expect("an ordinary reply");
            assert_eq!(events, original);
        }
    }

    #[test]
    fn directives_route_a_queued_script_and_hold_it_until_its_file_exists() {
        let gate = env::temp_dir().join(format!("mock-provider-gate-{}", std::process::id()));
        let _ = fs::remove_file(&gate);
        let child = format!(
            "@match sub-agent
@hold {}",
            gate.display()
        );
        let mut shared = shared_with(&[]);
        shared.queued = Mutex::new(
            vec![
                vec![
                    child,
                    "event: child
data: {}"
                        .to_owned(),
                ],
                vec![
                    "@unless sub-agent".to_owned(),
                    "event: main
data: {}"
                        .to_owned(),
                ],
            ]
            .into(),
        );
        let main = answer_at(&shared, 1, "/v1/messages", r#"{"model":"m","stream":true}"#);
        assert!(main.contains("event: main") && !main.contains('@'));
        let opened = Instant::now();
        let release = gate.clone();
        let releasing = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            fs::write(release, "").unwrap();
        });
        let body = r#"{"model":"m","stream":true,"system":"a sub-agent"}"#;
        let child = answer_at(&shared, 2, "/v1/messages", body);
        releasing.join().unwrap();
        let _ = fs::remove_file(&gate);
        assert!(
            opened.elapsed() >= Duration::from_millis(300),
            "held until the file exists"
        );
        assert!(child.contains("event: child") && !child.contains("@hold"));
        assert!(shared.queued.lock().unwrap().is_empty());
    }

    #[test]
    fn a_queued_workflow_call_resumes_the_run_the_request_names() {
        let body = r#"{"text":"call Workflow({scriptPath: 'C:\\old.js', resumeFromRunId: 'wf_1'}) or Workflow({scriptPath: 'C:\\a b.js', resumeFromRunId: 'wf_2'})"}"#;
        assert_eq!(resumable_run(body), Some((r"C:\\a b.js", "wf_2")));
        assert_eq!(resumable_run("{}"), None);
    }

    #[test]
    fn a_status_directive_answers_as_the_status_plan_of_the_same_text() {
        let mut shared = shared_with(&[]);
        let directive = "@status 429;x-should-retry=false".to_owned();
        shared.queued = Mutex::new(vec![vec![directive, "{}".to_owned()]].into());
        let refused = answer_stream(&shared, 1, "m");
        assert!(refused.starts_with("HTTP/1.1 429 "), "{refused}");
        assert!(refused.contains("\r\nx-should-retry: false\r\n"));
        assert!(refused.contains("rate_limit_error"));
    }

    #[test]
    fn target_tools_keeps_the_main_plan_for_the_same_model() {
        let shared = shared_with(&[
            "--target-tools",
            "--reply",
            "side",
            "--respond",
            "reply:main",
        ]);
        let path = "/v1/chat/completions";
        let title = answer_at(&shared, 1, path, r#"{"model":"m"}"#);
        assert!(title.contains("side"));
        let main = answer_at(&shared, 2, path, r#"{"model":"m","tools":[{}]}"#);
        assert!(main.contains("main"));
    }

    #[test]
    fn queued_scripts_answer_only_targeted_requests() {
        let mut shared = shared_with(&["--target-model", "main"]);
        shared.queued = Mutex::new(vec![vec!["event: queued\ndata: {}".to_owned()]].into());

        let other = answer_stream(&shared, 1, "title");
        let targeted = answer_stream(&shared, 2, "main");
        let after = answer_stream(&shared, 3, "main");

        assert!(other.contains("event: message_start") && !other.contains("event: queued"));
        assert!(targeted.contains("event: queued") && !targeted.contains("event: message_start"));
        assert!(after.contains("event: message_start") && !after.contains("event: queued"));
    }
}
