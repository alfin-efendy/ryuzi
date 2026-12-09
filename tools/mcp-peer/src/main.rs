//! A controlled stdio MCP server for characterization and offline checks.
//!
//! It reads newline-delimited JSON-RPC 2.0 on stdin, answers on stdout, and
//! appends every line it receives or sends to a JSON Lines log. Scripted
//! faults replace the answer to a chosen `tools/call`.

mod peer;

use std::env;
use std::fs::OpenOptions;
use std::io::{self, BufRead, ErrorKind, Write};
use std::process::{self, ExitCode};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use peer::{Action, Decision, Fault, Options, Peer, Received, Tool};
use serde_json::{json, Value};

const USAGE: &str = "usage: mcp-peer [--log FILE] [--name NAME] [--server-version V] \
[--protocol-version V] [--tools echo,approve] [--decision allow|deny|invalid] [--fault N=KIND]... \
[--faults-once FILE]";

struct Args {
    options: Options,
    log: Option<String>,
    /// Faults apply only in the process that creates this file.
    faults_once: Option<String>,
}

struct Log {
    out: Box<dyn Write>,
    started: Instant,
}

impl Log {
    fn record(&mut self, kind: &str, fields: Value) {
        let mut entry = json!({"type": kind, "tMs": self.started.elapsed().as_millis() as u64});
        if let (Some(entry), Value::Object(fields)) = (entry.as_object_mut(), fields) {
            entry.extend(fields);
        }
        let _ = writeln!(self.out, "{entry}");
        let _ = self.out.flush();
    }
}

fn main() -> ExitCode {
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
    let out: Box<dyn Write> = match &log_path {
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
        }),
    );

    let mut peer = Peer::new(options);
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
            }
        }
    }
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut options = Options::default();
    let mut log = None;
    let mut faults_once = None;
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
            "--tools" => {
                options.tools = value()?
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(Tool::parse)
                    .collect::<Result<_, _>>()?
            }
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
            _ => return Err(format!("unknown argument '{arg}'")),
        }
    }
    Ok(Args {
        options,
        log,
        faults_once,
    })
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
}
