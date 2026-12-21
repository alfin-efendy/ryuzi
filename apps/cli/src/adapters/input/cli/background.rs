//! `--bg`: a new Session handed to the profile's background service, and the service's own roles
//! in the one executable (ADR 0089). What the launch prints follows the recording
//! (fixtures/background/bg-launch-piped.json) with Ryuzi's name (ADR 0003); the faults no
//! recording shows are reported in Ryuzi's words.

use std::env;
use std::process::ExitCode;

use super::{answer, refuse, report, unsupported, Invocation, UsageError};
use crate::adapters::output::{daemon, history, process, settings};
use crate::domain::background::{self, ColdStart, Launch, IDLE_DETAIL};

/// `--bg` with `--print` (chunk-06334fgv.js, `Bt`).
const PRINT_CONFLICT: &str = "--bg and --print conflict: --print never starts the interactive session that `ryuzi agents` attaches to, so the job would be unattachable. The prompt is the positional — drop --print: `ryuzi --bg '<task>'`.";
/// `--session-id` with `--bg`, which makes a new id (chunk-06334fgv.js, `bn`).
const SESSION_ID_IGNORED: &str = "warning: --bg manages the session id; ignoring --session-id (use --resume <id> to continue an existing session)";
/// The first launch in a profile without a running service.
const STARTING: &str = "Starting background service…";
/// A platform without the background service.
const UNSUPPORTED: &str = "Background sessions are not available on this platform yet.";

/// A launch with `--bg` or `--background` before any `--`, or `None` for any other launch.
/// `--print` conflicts with it, `--session-id` and its value are ignored, and the prompt is the
/// one operand, or the words after `--`. A launch that asks for help or the version is left to
/// the root, and any other option is not built yet.
pub(super) fn parse(args: &[&str]) -> Option<Result<Invocation, UsageError>> {
    if !daemon::ENABLED {
        return None;
    }
    let (head, tail) = match args.iter().position(|word| *word == "--") {
        Some(end) => (&args[..end], Some(&args[end + 1..])),
        None => (args, None),
    };
    if !head
        .iter()
        .any(|word| matches!(*word, "--bg" | "--background"))
    {
        return None;
    }
    let root = ["--help", "-h", "--version", "-v", "-V"];
    if head.iter().any(|word| root.contains(word)) {
        return None;
    }
    if head.iter().any(|word| matches!(*word, "-p" | "--print")) {
        return Some(Ok(Invocation::Refused {
            message: PRINT_CONFLICT.into(),
            status: 1,
            set_up: false,
        }));
    }
    let mut prompt = None;
    let mut session_id = false;
    let mut words = head.iter().copied();
    while let Some(word) = words.next() {
        match word {
            "--bg" | "--background" => {}
            "--session-id" if words.next().is_some() => session_id = true,
            option if option.len() > 1 && option.starts_with('-') => {
                return Some(Ok(Invocation::Unsupported))
            }
            text if prompt.is_none() => prompt = Some(text.to_owned()),
            _ => return Some(Ok(Invocation::Unsupported)),
        }
    }
    match tail {
        Some(words) if prompt.is_some() && !words.is_empty() => {
            return Some(Ok(Invocation::Unsupported))
        }
        Some(words) if !words.is_empty() => prompt = Some(words.join(" ")),
        _ => {}
    }
    Some(Ok(Invocation::Background {
        prompt: prompt.filter(|prompt| !prompt.is_empty()),
        session_id,
    }))
}

/// The service's roles: `daemon run --origin <origin> --spawned-by <json>`, the service,
/// `--bg-pty-host <pipe> <columns> <rows> -- <command>`, the worker of one Session, and the
/// Session's own process its worker starts.
pub(super) fn role(args: &[&str]) -> Option<Invocation> {
    if !daemon::ENABLED {
        return None;
    }
    match args {
        ["daemon", "run", "--origin", origin, "--spawned-by", spawned_by] => {
            Some(Invocation::Service {
                origin: (*origin).to_owned(),
                spawned_by: (*spawned_by).to_owned(),
            })
        }
        ["--bg-pty-host", pipe, columns, rows, "--", session @ ..] if !session.is_empty() => {
            Some(Invocation::Worker {
                pipe: (*pipe).to_owned(),
                columns: columns.parse().ok()?,
                rows: rows.parse().ok()?,
                session: session.iter().map(|word| (*word).to_owned()).collect(),
            })
        }
        _ => hosted(args, env::var(daemon::JOB_VARIABLE).ok().as_deref()),
    }
}

/// The Session's process of the background job `job`: `--session-id <id>` with the prompt as
/// the one operand or after `--` (domain::background::Launch::arguments), when `job` is the
/// Session's short id.
fn hosted(args: &[&str], job: Option<&str>) -> Option<Invocation> {
    let ["--session-id", id, rest @ ..] = args else {
        return None;
    };
    if job != Some(background::short_id(id)) || !crate::application::session::is_uuid(id) {
        return None;
    }
    let prompt = match rest {
        [] => None,
        ["--", prompt] => Some(*prompt),
        [prompt] if !prompt.starts_with('-') => Some(*prompt),
        _ => return None,
    };
    Some(Invocation::Hosted {
        session_id: (*id).to_owned(),
        prompt: prompt.map(str::to_owned),
    })
}

/// `--bg [prompt]`: checks the launch, makes sure the profile's service runs, hands it the new
/// Session and prints the block once the service has acknowledged it. Nothing reaches stdout
/// without that acknowledgement.
pub fn launch(prompt: Option<String>, session_id: bool) -> ExitCode {
    let Ok(workspace) = env::current_dir() else {
        return unsupported();
    };
    if !crate::workspace_trusted() {
        let message = format!(
            "Workspace not trusted. Run `ryuzi` in {} once and accept the trust prompt, then retry.",
            workspace.display()
        );
        return refuse(&message, 1);
    }
    if !daemon::SUPPORTED {
        return refuse(UNSUPPORTED, 1);
    }
    if session_id {
        report(SESSION_ID_IGNORED);
    }
    let Some(profile) = daemon::Profile::current() else {
        return unsupported();
    };
    // The reference offers a persistent service for `ask` only behind a flag that is off by
    // default (chunk-1wrt1neb.js `$t`), and Ryuzi has no installer: both start a transient one.
    let setting = settings::daemon_cold_start(&workspace);
    let variable = env::var("RYUZI_DAEMON_COLD_START").ok();
    let origin = match background::cold_start(variable.as_deref(), setting.as_deref()) {
        ColdStart::Transient | ColdStart::Ask => "transient",
    };
    if !daemon::running(&profile) {
        report(STARTING);
        if let Err(failure) = daemon::start(&profile, &workspace, origin) {
            return refuse(&failed(failure), 1);
        }
    }
    let launch = Launch {
        session_id: history::new_session_id(),
        workspace: workspace.to_string_lossy().into_owned(),
        prompt,
        options: Vec::new(),
        created_at: process::now_ms(),
    };
    match daemon::dispatch(&profile, &launch) {
        Ok(_) => answer(&block(launch.short(), launch.prompt.is_none())),
        Err(failure) => refuse(&failed(failure), 1),
    }
}

/// The block of an acknowledged launch: the short id, with the idle note when the Session has no
/// prompt, and four hints, each command padded to 26 columns (chunk-06334fgv.js, `pJt`).
fn block(short: &str, idle: bool) -> String {
    let hint = |command: String, what: &str| format!("  {command:<26}{what}\n");
    let note = if idle {
        format!(" {IDLE_DETAIL}")
    } else {
        String::new()
    };
    format!("backgrounded · {short}{note}\n")
        + &hint("ryuzi agents".into(), "list sessions")
        + &hint(format!("ryuzi attach {short}"), "open in this terminal")
        + &hint(format!("ryuzi logs {short}"), "show recent output")
        + &hint(format!("ryuzi stop {short}"), "stop this session")
}

/// Why the launch was not handed over, in Ryuzi's words.
fn failed(failure: daemon::Failure) -> String {
    use daemon::Failure;

    const SERVICE: &str = "Couldn't start the background service";
    match failure {
        Failure::Unsupported => UNSUPPORTED.into(),
        Failure::Start(error) => format!("{SERVICE}: {error}."),
        Failure::Exited(Some(code)) => {
            format!("{SERVICE}: it exited with status {code} before it answered.")
        }
        Failure::Exited(None) => format!("{SERVICE}: it ended before it answered."),
        Failure::NoAnswer => format!(
            "{SERVICE}: it didn't answer within {} seconds.",
            daemon::COLD_WAIT.as_secs()
        ),
        Failure::Unreachable(error) => format!("Couldn't reach the background service: {error}."),
        Failure::NoAcknowledgement => format!(
            "The background service didn't acknowledge the session within {} seconds, so it was \
             not started in the background.",
            daemon::ACKNOWLEDGEMENT_WAIT.as_secs()
        ),
        Failure::Refused(reason) => format!("Couldn't start the session — {reason}"),
    }
}

/// The shell of the background Session `session_id`: a new Session of that id, launched with
/// no option, as its worker starts it.
pub fn shell(session_id: String) -> Invocation {
    Invocation::Interactive {
        slash_commands: true,
        model: None,
        fallback: None,
        permissions: Default::default(),
        system: Default::default(),
        reopen: super::Reopen::Named(session_id),
        plugin_dirs: Vec::new(),
        mcp_config: None,
        strict_mcp_config: false,
        spinner_settings: None,
        prefill: None,
        worktree: None,
        agents: Default::default(),
    }
}

/// `daemon run`: the profile's background service.
pub fn serve(origin: &str, spawned_by: &str) -> ExitCode {
    ExitCode::from(daemon::supervise(origin, spawned_by))
}

/// `--bg-pty-host`: the worker of one background Session.
pub fn host(pipe: &str, columns: u16, rows: u16, session: &[String]) -> ExitCode {
    ExitCode::from(daemon::host(pipe, columns, rows, session))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Option<Invocation> {
        parse(args).map(|parsed| parsed.ok().expect("no usage error"))
    }

    /// bg-launch-piped.json, `negativePaths[0]`: either order, before anything starts.
    #[test]
    fn bg_and_print_conflict_in_either_order() {
        for args in [["--bg", "-p", "Say hello."], ["-p", "--bg", "Say hello."]] {
            match parsed(&args) {
                Some(Invocation::Refused {
                    message, status: 1, ..
                }) => assert_eq!(message, PRINT_CONFLICT),
                _ => panic!("{args:?} is not refused"),
            }
        }
        assert!(matches!(
            parsed(&["--background", "--print", "x"]),
            Some(Invocation::Refused { .. })
        ));
    }

    #[test]
    fn the_prompt_is_the_operand_and_a_session_id_is_dropped() {
        let launch = |args: &[&str]| match parsed(args) {
            Some(Invocation::Background { prompt, session_id }) => (prompt, session_id),
            _ => panic!("{args:?} is no background launch"),
        };
        assert_eq!(
            launch(&["--bg", "Say hello."]),
            (Some("Say hello.".into()), false)
        );
        assert_eq!(
            launch(&["Say hello.", "--bg"]),
            (Some("Say hello.".into()), false)
        );
        assert_eq!(launch(&["--bg"]), (None, false));
        assert_eq!(launch(&["--bg", ""]), (None, false));
        assert_eq!(
            launch(&[
                "--bg",
                "--session-id",
                "0c12c12c-1111-4222-8333-c12c12c00001",
                "x"
            ]),
            (Some("x".into()), true)
        );
        assert_eq!(
            launch(&["--bg", "--", "-a", "b"]),
            (Some("-a b".into()), false)
        );
        assert!(parsed(&["Say hello."]).is_none());
        assert!(parsed(&["--", "--bg"]).is_none());
        assert!(parsed(&["--bg", "--help"]).is_none());
        assert!(matches!(
            parsed(&["--bg", "--model", "m", "x"]),
            Some(Invocation::Unsupported)
        ));
        assert!(matches!(
            parsed(&["--bg", "a", "b"]),
            Some(Invocation::Unsupported)
        ));
    }

    #[test]
    fn the_service_and_worker_roles_are_recognized_whole() {
        let spawned = r#"{"label":"ryuzi --bg","cwd":"D:\\a b","pid":7}"#;
        let service = [
            "daemon",
            "run",
            "--origin",
            "transient",
            "--spawned-by",
            spawned,
        ];
        assert!(matches!(
            role(&service),
            Some(Invocation::Service { origin, spawned_by }) if origin == "transient" && spawned_by == spawned
        ));
        let worker = [
            "--bg-pty-host",
            r"\\.\pipe\ryuzi-daemon-0123456789abcdef-pty-0c12c12c",
            "200",
            "50",
            "--",
            r"C:\Program Files\ryuzi.exe",
            "--session-id",
            "0c12c12c-1111-4222-8333-c12c12c00001",
            "Say \"hi\".",
        ];
        match role(&worker) {
            Some(Invocation::Worker {
                pipe,
                columns: 200,
                rows: 50,
                session,
            }) => {
                assert_eq!(pipe, worker[1]);
                assert_eq!(session, &worker[5..]);
            }
            _ => panic!("no worker role"),
        }
        assert!(role(&["daemon", "run"]).is_none());
        assert!(role(&worker[..5]).is_none());
    }

    /// The Session's process takes its prompt as the one operand, or after `--` when it starts
    /// like an option, and only as the process its worker started for that Session.
    #[test]
    fn the_sessions_process_takes_its_prompt_whole() {
        let id = "0c12c12c-1111-4222-8333-c12c12c00001";
        let hosted = |args: &[&str], job| match hosted(args, job) {
            Some(Invocation::Hosted { session_id, prompt }) => {
                assert_eq!(session_id, id);
                Some(prompt)
            }
            _ => None,
        };
        let job = Some("0c12c12c");
        assert_eq!(
            hosted(&["--session-id", id, "Say hello."], job),
            Some(Some("Say hello.".into()))
        );
        assert_eq!(
            hosted(&["--session-id", id, "--", "--model sonnet"], job),
            Some(Some("--model sonnet".into()))
        );
        assert_eq!(hosted(&["--session-id", id], job), Some(None));
        assert_eq!(hosted(&["--session-id", id, "--model", "x"], job), None);
        assert_eq!(hosted(&["--session-id", id, "a", "b"], job), None);
        assert_eq!(hosted(&["--session-id", id, "Say hello."], None), None);
        assert_eq!(
            hosted(&["--session-id", id, "Say hello."], Some("deadbeef")),
            None
        );
    }

    /// chunk-06334fgv.js `pJt`: `padEnd(26)` after the identity substitution.
    #[test]
    fn the_block_pads_each_hint_to_26_columns() {
        assert_eq!(
            block("0c12c12c", false),
            "backgrounded · 0c12c12c\n  ryuzi agents              list sessions\n  ryuzi attach 0c12c12c     open in this terminal\n  ryuzi logs 0c12c12c       show recent output\n  ryuzi stop 0c12c12c       stop this session\n"
        );
        assert!(block("0c12c12c", true)
            .starts_with("backgrounded · 0c12c12c (idle — send a prompt to start)\n"));
    }
}
