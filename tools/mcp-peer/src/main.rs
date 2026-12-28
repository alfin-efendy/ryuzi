//! A controlled MCP server for characterization and offline checks.
//!
//! It reads newline-delimited JSON-RPC 2.0 on stdin, answers on stdout, and
//! appends every line it receives or sends to a JSON Lines log. With
//! `--listen` it serves the same answers over loopback HTTP instead. Scripted
//! faults replace the answer to a chosen `tools/call`.

mod http;
mod peer;

use std::env;
use std::fs::OpenOptions;
use std::io::{self, BufRead, ErrorKind, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::process::{self, ExitCode};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use http::{HttpOptions, PostResponse};
use peer::{Action, Decision, Fault, Options, Peer, Received, Tool};
use serde_json::{json, Value};

const USAGE: &str = "usage: mcp-peer [--log FILE] [--name NAME] [--server-version V] \
[--protocol-version V] [--tools echo,approve] [--decision allow|deny|invalid] [--fault N=KIND]... \
[--faults-once FILE] [--hold FILE] [--stall-list] [--echo-title TITLE] [--echo-description TEXT] \
[--read-only] [--instructions TEXT] [--declare-list-changed] [--declare-tasks] [--listen 127.0.0.1:0 [--path /mcp] [--post-response json|sse] \
[--no-session] [--no-get-stream] [--auth] [--list-changed-at N] [--tools-after-change LIST] \
[--method-status METHOD=CODE]... [--status-header 'NAME: VALUE']...]";

struct Args {
    options: Options,
    log: Option<String>,
    /// Faults apply only in the process that creates this file.
    faults_once: Option<String>,
    /// Serve over loopback HTTP instead of stdio.
    http: Option<HttpOptions>,
}

pub(crate) struct Log {
    out: Box<dyn Write + Send>,
    started: Instant,
}

impl Log {
    pub(crate) fn record(&mut self, kind: &str, fields: Value) {
        let mut entry = json!({"type": kind, "tMs": self.started.elapsed().as_millis() as u64});
        if let (Some(entry), Value::Object(fields)) = (entry.as_object_mut(), fields) {
            entry.extend(fields);
        }
        // One write per record, so a killed process leaves whole lines.
        let _ = self.out.write_all(format!("{entry}\n").as_bytes());
        let _ = self.out.flush();
    }
}

fn main() -> ExitCode {
    if env::args().nth(1).as_deref() == Some("--descendant") {
        thread::sleep(Duration::from_secs(90));
        return ExitCode::SUCCESS;
    }
    let started = Instant::now();
    let epoch_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default();
    let args: Vec<String> = env::args().skip(1).collect();
    let Args {
        mut options,
        log: log_path,
        faults_once,
        http,
    } = match parse_args(&args) {
        Ok(parsed) => parsed,
        Err(message) => {
            eprintln!("mcp-peer: {message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if let Some(marker) = &faults_once {
        match OpenOptions::new().write(true).create_new(true).open(marker) {
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::AlreadyExists => options.faults.clear(),
            Err(error) => {
                eprintln!("mcp-peer: cannot create {marker}: {error}");
                return ExitCode::FAILURE;
            }
        }
    }
    let out: Box<dyn Write + Send> = match &log_path {
        Some(path) => match OpenOptions::new().create(true).append(true).open(path) {
            Ok(file) => Box::new(file),
            Err(error) => {
                eprintln!("mcp-peer: cannot open log {path}: {error}");
                return ExitCode::FAILURE;
            }
        },
        None => Box::new(io::stderr()),
    };
    let mut log = Log { out, started };
    let mut env_names: Vec<String> = env::vars_os()
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .collect();
    env_names.sort();
    log.record(
        "start",
        json!({
            "epochMs": epoch_ms,
            "pid": process::id(),
            "args": args,
            "faultsActive": !options.faults.is_empty(),
            "cwd": env::current_dir().map(|d| d.display().to_string()).unwrap_or_default(),
            "envNames": env_names,
            "ryuziEntrypoint": env::var("RYUZI_ENTRYPOINT").ok().filter(|value| matches!(value.as_str(), "cli" | "sdk-cli")),
        }),
    );

    if let Ok(path) = env::var("MCP_TEST_DESCENDANT_PID") {
        let mut command = process::Command::new(env::current_exe().unwrap());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command.arg("--descendant").spawn().unwrap();
        std::fs::write(path, child.id().to_string()).unwrap();
        thread::spawn(move || child.wait());
    }
    let peer = Peer::new(options);
    match http {
        Some(http) => http::serve(http, peer, log),
        None => serve_stdio(peer, log),
    }
}

fn serve_stdio(mut peer: Peer, mut log: Log) -> ExitCode {
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match stdin.read_until(b'\n', &mut buf) {
            Ok(0) => {
                log.record("eof", json!({}));
                return ExitCode::SUCCESS;
            }
            Ok(_) => {}
            Err(error) => {
                log.record("readError", json!({"error": error.to_string()}));
                return ExitCode::FAILURE;
            }
        }
        let text = String::from_utf8_lossy(&buf);
        let crlf = text.ends_with("\r\n");
        let line = text.trim_end_matches(['\n', '\r']);
        if line.trim().is_empty() {
            log.record("in", json!({"line": line, "crlf": crlf}));
            continue;
        }
        let (received, actions) = peer.handle(line);
        match received {
            Received::Message(message) => {
                log.record("in", json!({"line": line, "crlf": crlf, "msg": message}))
            }
            Received::Unparsed(error) => log.record(
                "in",
                json!({"line": line, "crlf": crlf, "parseError": error}),
            ),
        }
        for action in actions {
            match action {
                Action::Send(reply) => {
                    if writeln!(stdout, "{reply}")
                        .and_then(|()| stdout.flush())
                        .is_err()
                    {
                        log.record("writeError", json!({"line": reply}));
                        return ExitCode::FAILURE;
                    }
                    log.record("out", json!({"line": reply}));
                }
                Action::Exit(code) => {
                    log.record("exit", json!({"code": code}));
                    process::exit(code);
                }
                Action::Delay(ms) => thread::sleep(Duration::from_millis(ms)),
                Action::Hold(file) => await_file(&file),
                // parse_args refuses the HTTP-only faults without --listen.
                Action::Status(_) | Action::Expire | Action::Drop => {}
            }
        }
    }
}

/// Waits until `file` exists.
fn await_file(file: &Path) {
    while !file.exists() {
        thread::sleep(Duration::from_millis(10));
    }
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut options = Options::default();
    let mut log = None;
    let mut faults_once = None;
    let mut listen: Option<SocketAddr> = None;
    let mut http_args: Vec<(String, Option<String>)> = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let mut value = || {
            iter.next()
                .cloned()
                .ok_or_else(|| format!("{arg} needs a value"))
        };
        match arg.as_str() {
            "--log" => log = Some(value()?),
            "--name" => options.name = value()?,
            "--server-version" => options.server_version = value()?,
            "--protocol-version" => options.protocol_version = Some(value()?),
            "--tools" => options.tools = parse_tools(&value()?)?,
            "--stall-list" => options.stall_list = true,
            "--list-names" => options.list_names = Some(value()?),
            "--delay-list" => options.delay_list = true,
            "--echo-title" => options.echo_title = Some(value()?),
            "--echo-description" => options.echo_description = Some(value()?),
            "--read-only" => options.read_only = true,
            "--instructions" => options.instructions = Some(value()?),
            "--decision" => options.decision = Decision::parse(&value()?)?,
            "--fault" => {
                let spec = value()?;
                let (n, kind) = spec
                    .split_once('=')
                    .ok_or_else(|| format!("--fault expects N=KIND, got '{spec}'"))?;
                let n: u64 =
                    n.parse().ok().filter(|n| *n > 0).ok_or_else(|| {
                        format!("--fault call number must be 1 or more, got '{n}'")
                    })?;
                options.faults.push((n, Fault::parse(kind)?));
            }
            "--faults-once" => faults_once = Some(value()?),
            "--hold" => options.hold = Some(value()?.into()),
            "--declare-list-changed" => options.list_changed = true,
            "--declare-tasks" => options.declare_tasks = true,
            "--listen" => {
                let addr = value()?;
                let addr: SocketAddr = addr
                    .parse()
                    .map_err(|_| format!("--listen expects IP:PORT, got '{addr}'"))?;
                if !addr.ip().is_loopback() {
                    return Err(format!("--listen must be a loopback address, got '{addr}'"));
                }
                listen = Some(addr);
            }
            "--path"
            | "--post-response"
            | "--list-changed-at"
            | "--tools-after-change"
            | "--method-status"
            | "--status-header" => http_args.push((arg.clone(), Some(value()?))),
            "--no-session" | "--no-get-stream" | "--auth" => http_args.push((arg.clone(), None)),
            _ => return Err(format!("unknown argument '{arg}'")),
        }
    }
    let Some(addr) = listen else {
        if let Some((arg, _)) = http_args.first() {
            return Err(format!("{arg} needs --listen"));
        }
        if let Some((_, fault)) = options.faults.iter().find(|(_, f)| f.http_only()) {
            return Err(format!("the fault {fault:?} needs --listen"));
        }
        return Ok(Args {
            options,
            log,
            faults_once,
            http: None,
        });
    };
    if options.faults.iter().any(|(_, f)| *f == Fault::After) {
        return Err("the fault after does not go with --listen".to_owned());
    }
    let mut http = HttpOptions::new(addr);
    for (arg, value) in http_args {
        let value = value.unwrap_or_default();
        match arg.as_str() {
            "--path" if value.starts_with('/') => http.path = value,
            "--path" => return Err(format!("--path must start with '/', got '{value}'")),
            "--post-response" => http.post_response = PostResponse::parse(&value)?,
            "--list-changed-at" => {
                http.list_changed_at =
                    Some(value.parse().ok().filter(|n| *n > 0).ok_or_else(|| {
                        format!("--list-changed-at needs a call number, got '{value}'")
                    })?)
            }
            "--tools-after-change" => http.tools_after_change = Some(parse_tools(&value)?),
            "--method-status" => http.method_status.push(parse_method_status(&value)?),
            "--status-header" => {
                let (name, header) = value
                    .split_once(':')
                    .map(|(n, v)| (n.trim(), v.trim()))
                    .filter(|(n, _)| !n.is_empty() && !n.contains(char::is_whitespace))
                    .ok_or_else(|| {
                        format!("--status-header expects 'NAME: VALUE', got '{value}'")
                    })?;
                http.status_headers
                    .push((name.to_owned(), header.to_owned()));
            }
            "--no-session" => http.sessions = false,
            "--no-get-stream" => http.get_stream = false,
            _ => http.auth = true,
        }
    }
    Ok(Args {
        options,
        log,
        faults_once,
        http: Some(http),
    })
}

fn parse_method_status(spec: &str) -> Result<(String, u16), String> {
    let (method, code) = spec
        .split_once('=')
        .filter(|(m, _)| !m.is_empty())
        .ok_or_else(|| format!("--method-status expects METHOD=CODE, got '{spec}'"))?;
    let code = code
        .parse()
        .ok()
        .filter(|code| (100..=599).contains(code))
        .ok_or_else(|| format!("--method-status needs an HTTP status, got '{code}'"))?;
    Ok((method.to_owned(), code))
}

fn parse_tools(list: &str) -> Result<Vec<Tool>, String> {
    list.split(',')
        .filter(|s| !s.is_empty())
        .map(Tool::parse)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn arguments_set_each_option() {
        let Args {
            options,
            log,
            faults_once,
            http,
        } = parse_args(&args(&[
            "--log",
            "peer.jsonl",
            "--faults-once",
            "marker",
            "--name",
            "probe",
            "--server-version",
            "9.9.9",
            "--protocol-version",
            "2025-06-18",
            "--tools",
            "echo,approve",
            "--decision",
            "deny",
            "--fault",
            "2=exit",
            "--fault",
            "1=malformed",
            "--declare-list-changed",
        ]))
        .unwrap();
        assert_eq!(log.as_deref(), Some("peer.jsonl"));
        assert_eq!(faults_once.as_deref(), Some("marker"));
        assert_eq!(options.name, "probe");
        assert_eq!(options.server_version, "9.9.9");
        assert_eq!(options.protocol_version.as_deref(), Some("2025-06-18"));
        assert_eq!(options.tools, [Tool::Echo, Tool::Approve]);
        assert_eq!(options.decision, Decision::Deny);
        assert_eq!(options.faults, [(2, Fault::Exit), (1, Fault::Malformed)]);
        assert!(options.list_changed);
        assert!(http.is_none());
    }

    #[test]
    fn listen_options_set_the_http_transport() {
        let Args { options, http, .. } = parse_args(&args(&[
            "--listen",
            "127.0.0.1:0",
            "--path",
            "/rpc",
            "--post-response",
            "sse",
            "--no-session",
            "--no-get-stream",
            "--auth",
            "--list-changed-at",
            "1",
            "--tools-after-change",
            "echo,approve",
            "--fault",
            "1=status:500",
            "--method-status",
            "initialize=403",
            "--method-status",
            "server/discover=403",
            "--status-header",
            "WWW-Authenticate: Bearer error=\"insufficient_scope\"",
        ]))
        .unwrap();
        let http = http.unwrap();
        assert_eq!(http.addr, "127.0.0.1:0".parse().unwrap());
        assert_eq!(http.path, "/rpc");
        assert_eq!(http.post_response, PostResponse::Sse);
        assert!(!http.sessions && !http.get_stream && http.auth);
        assert_eq!(http.list_changed_at, Some(1));
        assert_eq!(
            http.tools_after_change,
            Some(vec![Tool::Echo, Tool::Approve])
        );
        assert_eq!(options.faults, [(1, Fault::Status(500))]);
        assert_eq!(
            http.method_status,
            [
                ("initialize".to_owned(), 403),
                ("server/discover".to_owned(), 403)
            ]
        );
        assert_eq!(
            http.status_headers,
            [(
                "WWW-Authenticate".to_owned(),
                "Bearer error=\"insufficient_scope\"".to_owned()
            )]
        );
        let defaults = parse_args(&args(&["--listen", "[::1]:0"]))
            .unwrap()
            .http
            .unwrap();
        assert_eq!(defaults, HttpOptions::new("[::1]:0".parse().unwrap()));
    }

    #[test]
    fn bad_arguments_are_refused() {
        assert!(parse_args(&args(&["--log"])).is_err());
        assert!(parse_args(&args(&["--fault", "exit"])).is_err());
        assert!(parse_args(&args(&["--fault", "0=exit"])).is_err());
        assert!(parse_args(&args(&["--fault", "1=crash"])).is_err());
        assert!(parse_args(&args(&["--tools", "echo,bash"])).is_err());
        assert!(parse_args(&args(&["--verbose"])).is_err());
    }

    #[test]
    fn http_options_need_a_loopback_listener() {
        assert!(parse_args(&args(&["--auth"])).is_err());
        assert!(parse_args(&args(&["--fault", "1=status:500"])).is_err());
        assert!(parse_args(&args(&["--fault", "1=expire"])).is_err());
        assert!(parse_args(&args(&["--fault", "1=slow:10"])).is_ok());
        assert!(parse_args(&args(&["--fault", "1=after"])).is_ok());
        assert!(parse_args(&args(&["--listen", "127.0.0.1:0", "--fault", "1=after"])).is_err());
        assert!(parse_args(&args(&["--listen", "0.0.0.0:0"])).is_err());
        assert!(parse_args(&args(&["--listen", "localhost:0"])).is_err());
        assert!(parse_args(&args(&["--listen", "127.0.0.1:0", "--path", "mcp"])).is_err());
        assert!(parse_args(&args(&["--method-status", "initialize=403"])).is_err());
        assert!(parse_args(&args(&["--status-header", "X-A: b"])).is_err());
        for bad in ["initialize", "=403", "initialize=99", "initialize=abc"] {
            let list = ["--listen", "127.0.0.1:0", "--method-status", bad];
            assert!(parse_args(&args(&list)).is_err(), "{bad}");
        }
        for bad in ["no colon", ": empty name", "two words: b"] {
            let list = ["--listen", "127.0.0.1:0", "--status-header", bad];
            assert!(parse_args(&args(&list)).is_err(), "{bad}");
        }
        assert!(parse_args(&args(&[
            "--listen",
            "127.0.0.1:0",
            "--list-changed-at",
            "0"
        ]))
        .is_err());
    }
}
