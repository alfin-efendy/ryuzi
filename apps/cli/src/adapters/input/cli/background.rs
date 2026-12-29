//! `--bg`: a new Session handed to the profile's background service, the service's own roles in
//! the one executable (ADR 0089), `agents`, `respawn` and `stop`, which list, restart and stop
//! the profile's Sessions, `attach`, which opens one in this terminal, and `logs`, which prints
//! its screen.
//! What they print follows the recordings (fixtures/background/bg-launch-piped.json,
//! agents-list-piped.json, agents-cwd-piped.json, respawn-piped.json, stop-and-kill.json,
//! attach-120x40.json and logs-piped.json) with Ryuzi's name (ADR 0003); the faults no recording
//! shows are reported in Ryuzi's words.

mod misread;
mod rm;

use std::env;
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

pub use misread::Misread;
pub use rm::rm;

use super::{
    answer, help, hidden, refuse, report, suggest, unsupported, view_options, Invocation,
    UsageError,
};
use crate::adapters::output::{
    agents as agent_files, daemon, history, plugins, process, profile, repository, safe_mode,
    settings,
};
use crate::application::tools::agent;
use crate::domain::background::{
    self, ColdStart, CopyReason, Launch, Lookup, Resumed, Resumption, SessionOptions, IDLE_DETAIL,
    SAFE_MODE,
};

/// `--bg` with `--print` (chunk-06334fgv.js, `Bt`).
const PRINT_CONFLICT: &str = "--bg and --print conflict: --print never starts the interactive session that `ryuzi agents` attaches to, so the job would be unattachable. The prompt is the positional — drop --print: `ryuzi --bg '<task>'`.";
/// `--session-id` with `--bg`, which makes a new id (chunk-06334fgv.js, `bn`).
const SESSION_ID_IGNORED: &str = "warning: --bg manages the session id; ignoring --session-id (use --resume <id> to continue an existing session)";
/// The first launch in a profile without a running service.
const STARTING: &str = "Starting background service…";
/// A platform without the background service.
const UNSUPPORTED: &str = "Background sessions are not available on this platform yet.";
/// `agents` without `--json` with stdout not on a terminal (chunk-6cmfpxzf.js).
const AGENTS_PIPED: &str = "'ryuzi agents' requires an interactive terminal (output is piped or redirected) — use 'ryuzi agents --json' for a machine-readable list.";
/// The options of `agents` that take a value, as their signatures (chunk-sk23fbq3.js).
static AGENTS_VALUES: [&str; 13] = [
    "--setting-sources <sources>",
    "--cwd <path>",
    "--add-dir <directory>",
    "--plugin-dir <path>",
    "--plugin-dir-no-mcp <path>",
    "--settings <file-or-json>",
    "--managed-settings <json>",
    "--mcp-config <config>",
    "--permission-mode <mode>",
    "--inherit-permission-mode <mode>",
    "--model <model>",
    "--effort <level>",
    "--agent <agent>",
];
/// The options of `agents` that take none (chunk-sk23fbq3.js).
static AGENTS_FLAGS: [&str; 6] = [
    "--strict-mcp-config",
    "--restricted",
    "--dangerously-skip-permissions",
    "--allow-dangerously-skip-permissions",
    "--json",
    "--all",
];
/// A launch that may bypass permissions before a person agreed to it in the shell
/// (bg-launch-options-piped.json, `bypass`).
const BYPASS_UNCONFIRMED: &str = "--bg with bypassPermissions requires accepting the disclaimer first. Run `ryuzi --dangerously-skip-permissions` once interactively.";
/// The options of `--bg` that take no value: those the agent view forwards, `--yolo` (ADR 0061)
/// and `--safe-mode`.
const FLAGS: [&str; 6] = [
    SAFE_MODE,
    "--strict-mcp-config",
    "--restricted",
    "--dangerously-skip-permissions",
    "--allow-dangerously-skip-permissions",
    "--yolo",
];
/// The options of `--bg` that take one value.
const VALUED: [&str; 11] = [
    "--model",
    "--effort",
    "--agent",
    "--permission-mode",
    "--inherit-permission-mode",
    "--settings",
    "--managed-settings",
    "--setting-sources",
    "--plugin-dir",
    "--plugin-dir-no-mcp",
    "--append-system-prompt",
];
/// The options of `--bg` that take every word up to the next option.
const VARIADIC: [&str; 4] = [
    "--add-dir",
    "--mcp-config",
    "--allowedTools",
    "--allowed-tools",
];

/// What `stop --help` says under its usage line (bg-launch-options-piped.json, `help`, as each of
/// these).
const STOP_HELP: &str = "Stop a background session. Its conversation is kept; resume it later with `ryuzi attach <id>`.";
const RESPAWN_HELP: &str =
    "Restart a background session (or all of them) so it picks up the current Ryuzi binary.";
const ATTACH_HELP: &str = "Open the background session in this terminal. ← returns to agent view, Ctrl+Z drops back to your shell. The session keeps running either way. Part of the session name works in place of the id. Put a name with spaces in quotes.";
const LOGS_HELP: &str = "Print the background session's recent terminal output. Part of the session name works in place of the id. Put a name with spaces in quotes.";

/// The usage line of `stop` and `kill` (chunk-06334fgv.js `Fe`).
const STOP_USAGE: &str = "Usage: ryuzi stop <id>";
/// The usage line of `respawn` after an option it does not take (chunk-06334fgv.js `lRc`).
const RESPAWN_USAGE: &str = "Usage: ryuzi respawn <id>|--all";
/// `respawn` without its operand (respawn-piped.json `expected.usage`).
const RESPAWN_MISSING: &str = "usage: ryuzi respawn <id>|--all";
/// A Session whose process could not be ended for its restart (chunk-06334fgv.js `lRc`).
const STILL_RUNNING: &str = "still running — couldn't confirm restart, retry in a moment";
/// The usage line of `attach` (chunk-06334fgv.js `aRc`).
const ATTACH_USAGE: &str = "Usage: ryuzi attach <id|name>";
/// The usage line of `logs` (chunk-06334fgv.js `iRc`).
const LOGS_USAGE: &str = "Usage: ryuzi logs <id|name>";
/// A Session the service no longer holds (chunk-1wrt1neb.js, `ENOJOB`).
const ENDED: &str = "session not found — it may have already ended";

/// A launch with the option `--bg` or `--background` before any `--`, or `None` for any other
/// launch. `--print` conflicts with it ([`refused_launch`]), `--session-id` and its value are
/// ignored, and the prompt is the one operand, or the words after `--`. `-w`, `--worktree [name]`
/// and `--permission-mode <mode>` are the Session's, which starts with them as given
/// (fixtures/background/bg-worktree-permission.json, `expected.launch.sessionProcess`): a name is
/// the next word unless it starts with `-`, as commander reads an optional value. Any other
/// option goes to the Session after a mark ([`background::LAUNCHED`]), one the parser refuses
/// too: the Session's process ends with the refusal (bg-launch-options-piped.json, `refusals`).
/// `--resume <value>` or `-r <value>` names the conversation the Session takes
/// (fixtures/background/bg-resume.json), and `--fork-session` beside it asks for a copy; with a
/// Session option it is not built. A launch that asks for help or the version is left to the
/// root.
pub(super) fn parse(args: &[&str]) -> Option<Result<Invocation, UsageError>> {
    let (head, tail) = match args.iter().position(|word| *word == "--") {
        Some(end) => (&args[..end], Some(&args[end + 1..])),
        None => (args, None),
    };
    let read = Reading::of(head);
    let spelled = read.spelled.filter(|_| !read.root)?;
    if read.print {
        return Some(Ok(Invocation::Background {
            spelled,
            print: true,
            prompt: None,
            session_id: false,
            options: Vec::new(),
            resume: None,
            fork: false,
            lacks: None,
            misread: Vec::new(),
        }));
    }
    // Ryuzi offers no auto mode (ADR 0025), so that word starts nothing.
    if matches!(&read.fault, Some(UsageError::InvalidChoice { value, .. }) if value == "auto") {
        return read.fault.map(Err);
    }
    let faulty = read.fault.is_some();
    let beside = read.worktree.first().or(read.options.first());
    let lacks = read.lacks.or(match (&read.resume, beside) {
        (Some(_), Some(option)) => Some(format!("{option} with --resume")),
        (None, _) if read.fork => Some("--fork-session without --resume".to_owned()),
        _ => None,
    });
    let mut operands = read.operands;
    if let Some(words) = tail.filter(|words| !words.is_empty()) {
        operands.push(words.join(" "));
    }
    // Which of them is the prompt does not matter to a launch that ends or fails anyway.
    if operands.len() > 1 && !faulty && lacks.is_none() {
        return Some(Ok(Invocation::Unsupported));
    }
    let misread = match operands.is_empty() {
        true => read.misread,
        false => Vec::new(),
    };
    let mut options = read.worktree;
    let mode_only = (read.options.chunks(2)).all(|words| words[0] == "--permission-mode");
    if faulty || !mode_only {
        options.push(background::LAUNCHED.to_owned());
        options.extend(read.options);
    } else {
        // The last mode counts (bg-launch-values-piped.json, `mode-twice-last-default`).
        options.extend(read.options.into_iter().rev().take(2).rev());
    }
    Some(Ok(Invocation::Background {
        spelled,
        print: false,
        prompt: operands.pop().filter(|prompt| !prompt.is_empty()),
        session_id: read.session_id,
        options,
        resume: read.resume,
        fork: read.fork,
        lacks,
        misread,
    }))
}

/// What the words of a `--bg` launch ask for.
#[derive(Default)]
struct Reading {
    /// The first `--bg` or `--background`.
    spelled: Option<&'static str>,
    /// Whether `--print` is among them, and whether the root answers them: help or the version.
    print: bool,
    root: bool,
    /// The last `-w` or `--worktree`, with its name.
    worktree: Vec<String>,
    /// The other options in the order given, each value after its option's name, and a word that
    /// is no option as it stands.
    options: Vec<String>,
    operands: Vec<String>,
    /// What reads as a prompt among the values of an option.
    misread: Vec<Misread>,
    session_id: bool,
    resume: Option<String>,
    fork: bool,
    /// The first option Ryuzi does not take with `--bg`.
    lacks: Option<String>,
    /// Why the parser refuses the first option it does.
    fault: Option<UsageError>,
}

impl Reading {
    fn of(words: &[&str]) -> Reading {
        let mut read = Reading::default();
        let mut unknown = None;
        let mut words = words.iter().copied().peekable();
        while let Some(word) = words.next() {
            let (name, joined) = match word.split_once('=') {
                Some((name, value)) if name.starts_with("--") => (name, Some(value)),
                _ => (word, None),
            };
            if let Some(option) = (VALUED.iter().chain(&VARIADIC)).find(|option| **option == name) {
                let Some(value) = joined.or_else(|| words.next()) else {
                    let signature = help::term(name).or_else(|| hidden::signature(name));
                    let missing = UsageError::MissingValue(signature.unwrap_or(option));
                    read.fault.get_or_insert(missing);
                    read.options.push(name.to_owned());
                    continue;
                };
                if name == "--permission-mode" {
                    if let Err(error) = super::permission_mode(value) {
                        read.fault.get_or_insert(error);
                    }
                }
                let mut values = vec![value];
                while joined.is_none() && VARIADIC.contains(&name) {
                    let Some(value) = words.next_if(|value| !value.starts_with('-')) else {
                        break;
                    };
                    values.push(value);
                }
                read.misread.extend(Misread::among(name, &values));
                for value in values {
                    read.options.extend([name, value].map(str::to_owned));
                }
                continue;
            }
            match word {
                "--bg" => {
                    read.spelled.get_or_insert("--bg");
                }
                "--background" => {
                    read.spelled.get_or_insert("--background");
                }
                "-p" | "--print" => read.print = true,
                "--help" | "-h" | "--version" | "-v" | "-V" => read.root = true,
                _ if name == "--session-id" && joined.or_else(|| words.next()).is_some() => {
                    read.session_id = true;
                }
                "--resume" | "-r"
                    if read.resume.is_none()
                        && (words.peek())
                            .is_some_and(|value| !value.is_empty() && !value.starts_with('-')) =>
                {
                    read.resume = words.next().map(str::to_owned);
                }
                _ if name == "--resume"
                    && read.resume.is_none()
                    && joined.is_some_and(|value| !value.is_empty()) =>
                {
                    read.resume = joined.map(str::to_owned);
                }
                "--fork-session" => read.fork = true,
                "-w" | "--worktree" => {
                    read.worktree = vec![word.to_owned()];
                    read.worktree.extend(super::worktree_name(&mut words));
                }
                _ if name == "--worktree" => {
                    read.worktree = vec![name.to_owned()];
                    let given = joined.filter(|given| !given.is_empty());
                    read.worktree.extend(given.map(str::to_owned));
                }
                flag if FLAGS.contains(&flag) => read.options.push(flag.to_owned()),
                // The reference runs a command with `--exec`, which its parser has no option for.
                option if name != "--exec" && super::is_unknown_option(option) => {
                    unknown.get_or_insert_with(|| super::unknown_option(option));
                    read.options.push(option.to_owned());
                }
                option if option.len() > 1 && option.starts_with('-') => {
                    read.lacks.get_or_insert_with(|| name.to_owned());
                }
                text => read.operands.push(text.to_owned()),
            }
        }
        // The parser reports a word that is no option once it has read them all.
        read.fault = read.fault.or(unknown);
        read
    }
}

/// The service's roles: `daemon run --origin <origin> --spawned-by <json>`, the service,
/// `--bg-pty-host <pipe> <columns> <rows> -- <command>`, the worker of one Session, and the
/// Session's own process its worker starts.
pub(super) fn role(args: &[&str]) -> Option<Invocation> {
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

/// The Session's process of the background job `job`: `--session-id <id>`, its Session options
/// and the prompt as the one operand or after `--` (domain::background::Launch::arguments), with
/// `--fork-session --resume <value>` before them for a copy of a conversation; or `--resume <id>`
/// and the prompt after `--` for a Session that goes on or is woken, or with a restart's
/// permission mode (domain::background::Launch::restart_arguments). A Session a shell handed
/// over takes that shell's launch options in place of the Session options, its prompt after `--`
/// only. So does a Session the agent view dispatched or `--bg` launched with options, whose
/// words follow their mark (view_options::taken); the parser's refusal of one of the launch's ends
/// the process. The words of an option's value can read like the marks, so these are read where
/// they stand: `--` before the last word, and `--reply-on-resume` as the last. `job` is the
/// Session's short id; a Session that went on to another conversation resumes that one.
fn hosted(args: &[&str], job: Option<&str>) -> Option<Invocation> {
    let (resume, id, rest) = match args {
        ["--resume", id, rest @ ..] => (true, *id, rest),
        ["--session-id", id, rest @ ..] => (false, *id, rest),
        _ => return None,
    };
    let job = job.filter(|job| background::is_short(job))?;
    let own = job == background::short_id(id);
    if !(own || resume) || !crate::application::session::is_uuid(id) {
        return None;
    }
    let (fork_of, rest) = match rest {
        ["--fork-session", "--resume", value, rest @ ..] if !resume => {
            (Some((*value).to_owned()), rest)
        }
        _ => (None, rest),
    };
    let (words, marked) = match rest {
        [words @ .., "--", prompt] => (words, Some(*prompt)),
        _ => (rest, None),
    };
    let (words, reply) = match words {
        [words @ .., background::REPLY_ON_RESUME] if fork_of.is_some() => (words, true),
        _ => (words, false),
    };
    // A resumed Session, and a copy, works where its worker starts it.
    let conversation = resume || fork_of.is_some();
    let (mut options, taken) = background::leading_options(words).ok()?;
    if conversation && options.worktree.is_some() {
        return None;
    }
    if let [mark, given @ ..] = &words[taken..] {
        if background::is_mark(mark) {
            let launched = *mark == background::LAUNCHED;
            // Only a launch asks for a worktree, and either's mode is among its words.
            if reply || options.mode.is_some() || (taken > 0 && !launched) {
                return None;
            }
            if let Some(error) = Reading::of(given).fault.filter(|_| launched) {
                return Some(Invocation::Refused {
                    message: error.to_string(),
                    status: 1,
                    set_up: false,
                });
            }
            let words = &words[taken..];
            view_options::shell(&view_options::taken(words)?.shell).ok()?;
            return Some(Invocation::Hosted {
                session_id: id.to_owned(),
                prompt: marked.map(str::to_owned),
                resume,
                fork_of,
                options,
                carried: words.iter().map(|word| (*word).to_owned()).collect(),
                reply,
            });
        }
    }
    let mut carried = Vec::new();
    let prompt = match &words[taken..] {
        [] => marked,
        [prompt] if !resume && !reply && marked.is_none() && !prompt.starts_with('-') => {
            Some(*prompt)
        }
        // A shell's launch options, read as that shell read them.
        _ => {
            let (_, shells) = handed_effort(words);
            shell_options(shells).filter(|_| handed_words(shells))?;
            carried = words.iter().map(|word| (*word).to_owned()).collect();
            options = Default::default();
            marked
        }
    };
    Some(Invocation::Hosted {
        session_id: id.to_owned(),
        prompt: prompt.map(str::to_owned),
        resume,
        fork_of,
        options,
        carried,
        reply,
    })
}

/// The effort level that leads the options `words` a shell hands over, where the person chose one
/// there, and the options after it.
pub fn handed_effort<'a, 'w>(words: &'w [&'a str]) -> (Option<&'a str>, &'w [&'a str]) {
    match words {
        ["--effort", level, words @ ..] => (Some(*level), words),
        words => (None, words),
    }
}

/// Whether `words` are options as a shell hands them over: those that go along, its Model if it
/// has one, and its permission mode, which ends them.
fn handed_words(words: &[&str]) -> bool {
    let [words @ .., "--permission-mode", _] = words else {
        return false;
    };
    let words = match words {
        [words @ .., "--model", _] => words,
        words => words,
    };
    let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    carried_flags(&words) == words
}

/// The interactive shell the launch options `words` ask for, when they name no Session.
fn shell_options(words: &[&str]) -> Option<Invocation> {
    match super::parse_split(words) {
        Ok(
            shell @ Invocation::Interactive {
                reopen: super::Reopen::New,
                ..
            },
        ) => Some(shell),
        _ => None,
    }
}

/// The words of a shell's launch that a Session it hands over starts with too: every option but
/// those that name a Session or a worktree, those of the Model and the permission mode, which go
/// as they are now, those of this terminal, and those of a teammate. The skipping of permission
/// prompts is part of the mode: left in, it would outrank the one the shell has now.
pub fn carried_flags(args: &[String]) -> Vec<String> {
    const ALONE: [&str; 6] = [
        "--continue",
        "-c",
        "--fork-session",
        "--ax-screen-reader",
        "--dangerously-skip-permissions",
        "--yolo",
    ];
    const VALUED: [&str; 8] = [
        "--session-id",
        "--name",
        "-n",
        "--model",
        "--permission-mode",
        "--prefill",
        "--prefill-b64",
        "--messaging-socket-path",
    ];
    const OPTIONAL: [&str; 4] = ["--resume", "-r", "--worktree", "-w"];
    let valued =
        |option| VALUED.contains(&option) || super::hidden::TEAMMATE_OPTIONS.contains(&option);
    let mut kept = Vec::new();
    // As the shell's own parser split them: `-cw` is `-c -w`.
    let args = super::split_combined(args.to_vec());
    let mut words = args.iter().peekable();
    while let Some(word) = words.next() {
        match word.as_str() {
            word if ALONE.contains(&word) => {}
            word if valued(word) => {
                words.next();
            }
            word if (word.split_once('=')).is_some_and(|(option, _)| valued(option)) => {}
            word if OPTIONAL.contains(&word) => {
                words.next_if(|value| !value.starts_with('-'));
            }
            // The parser takes the next word as the value of these whatever it reads like.
            word if super::SYSTEM_PROMPT_OPTIONS.contains(&word)
                || matches!(word, "--agents" | "--agent") =>
            {
                kept.push(word.to_owned());
                kept.extend(words.next().cloned());
            }
            _ => kept.push(word.clone()),
        }
    }
    kept
}

/// Why the agent view is off for `workspace`, when it is: `RYUZI_DISABLE_AGENT_VIEW` set to a
/// true word, named before the `disableAgentView` setting, which `flag`, the value of
/// `--settings`, can set too (fixtures/background/bg-disabled-piped.json).
pub fn view_off(workspace: &Path, flag: Option<&str>) -> Option<&'static str> {
    let variable = env::var("RYUZI_DISABLE_AGENT_VIEW").ok();
    if crate::adapters::input::debug::truthy(variable) {
        return Some("RYUZI_DISABLE_AGENT_VIEW");
    }
    settings::agent_view_disabled(workspace, flag).then_some("the 'disableAgentView' setting")
}

/// The refusal of `command` while the agent view is off.
fn refused_off(command: &str, flag: Option<&str>) -> Option<ExitCode> {
    let why = view_off(&env::current_dir().unwrap_or_default(), flag)?;
    Some(refuse(&format!("'{command}' is disabled by {why}."), 1))
}

/// The refusal of the launch `spelled` before anything else of it is checked: the agent view is
/// off, or else `print` says that it asks for `--print` too, or `lacks` names what Ryuzi does not
/// take with `--bg`.
pub fn refused_launch(spelled: &str, print: bool, lacks: Option<&str>) -> Option<ExitCode> {
    refused_off(spelled, None)
        .or_else(|| print.then(|| refuse(PRINT_CONFLICT, 1)))
        .or_else(|| {
            let message = |name| format!("Error: `ryuzi --bg` does not support {name} yet.");
            lacks.map(|name| refuse(&message(name), 1))
        })
}

/// The `options` of a launch in `workspace` as its Session starts with them: those after the mark
/// as the Session's shell reads them, or why it would not. One the parser refuses leaves them as
/// they are, for the Session's process to end with.
fn resolved(mut options: Vec<String>, workspace: &Path) -> Result<Vec<String>, String> {
    let Some(mark) = options.iter().position(|word| word == background::LAUNCHED) else {
        return Ok(options);
    };
    let given = options.split_off(mark + 1);
    let words: Vec<&str> = given.iter().map(String::as_str).collect();
    if Reading::of(&words).fault.is_some() {
        options.extend(given);
        return Ok(options);
    }
    options.pop();
    options.extend(view_options::launched(&given, workspace)?.words);
    Ok(options)
}

/// The `options` of a launch in safe mode, by the option, which its parser takes out, or by the
/// variable, which the Session's process does not get: `--safe-mode` among those after the mark,
/// so that the Session is in safe mode too, and stays in it each time it is started again. The
/// comparator keeps it for its option alone (fixtures/settings/safe-mode-print.json, background).
fn in_safe_mode(mut options: Vec<String>) -> Vec<String> {
    let mark = options.iter().position(|word| word == background::LAUNCHED);
    let mark = mark.unwrap_or_else(|| {
        // Only a worktree stands before the mark.
        let mode = options.iter().position(|word| word == "--permission-mode");
        let at = mode.unwrap_or(options.len());
        options.insert(at, background::LAUNCHED.to_owned());
        at
    });
    options.insert(mark + 1, SAFE_MODE.to_owned());
    options
}

/// The values of `option` among `words`, each option's value after its name.
fn values<'a>(words: &'a [String], option: &'a str) -> impl Iterator<Item = &'a str> {
    (words.windows(2))
        .filter(move |pair| pair[0] == option)
        .map(|pair| pair[1].as_str())
}

/// Whether a Session with the options `words` bypasses permissions or may be switched to it.
fn may_bypass(words: &[String]) -> bool {
    let bypass = |option| values(words, option).any(|mode| mode == "bypassPermissions");
    (words.iter()).any(|word| super::BYPASS_OPTIONS.contains(&word.as_str()))
        || bypass("--permission-mode")
        || bypass("--inherit-permission-mode")
}

/// Whether a person agreed in the shell that Sessions in `workspace` may bypass permissions, as
/// the shell records it.
fn bypass_confirmed(workspace: &Path) -> bool {
    let file = settings::user_settings_file();
    let (_, consent) = settings::tool_settings(workspace, file.as_deref());
    matches!(consent, settings::BypassConsent::File(file) if settings::bypass_consent(file))
}

/// The first folder that a Session in `workspace` with the options `words` adds, that exists and
/// is not trusted, with the repository it is in (chunk-06334fgv.js `In`;
/// bg-launch-values-piped.json, `home` and `repository`).
fn untrusted_folder(words: &[String], workspace: &Path) -> Option<String> {
    let folder = values(words, "--add-dir")
        .map(|value| view_options::added_folder(value, workspace))
        .find(|folder| folder.is_dir() && !profile::workspace_trusted(folder))?;
    Some(
        match repository::root(&folder).filter(|root| *root != folder) {
            Some(root) => format!(
                "{} (part of the repository at {})",
                folder.display(),
                root.display()
            ),
            None => folder.display().to_string(),
        },
    )
}

/// Whether a Session in `workspace` with the options `words` finds its agent `name`: a built-in
/// one, or one of a file or of a plugin.
fn has_agent(name: &str, words: &[String], workspace: &Path) -> bool {
    let folders: Vec<String> = values(words, "--plugin-dir").map(str::to_owned).collect();
    let mut agents = agent_files::user();
    agents.extend(plugins::load(workspace, &folders, true).agents());
    agents.extend(agent_files::project(workspace));
    let switches = agent::Switches::from_env(|name| env::var(name).ok());
    agent::is_type(name, &agents, switches)
}

/// `--bg [prompt]`: checks the launch, makes sure the profile's service runs, hands it the new
/// Session with its `options`, or the conversation `resume` names, as a copy when `fork` asks for
/// one, and prints the block once the service has acknowledged it. Nothing reaches stdout without
/// that acknowledgement. Nobody is at the Session to agree to an added folder or to bypassing
/// permissions, so both must have been agreed to in a shell before
/// (bg-launch-options-piped.json, `add-dir-untrusted` and `bypass`). A prompt that an option took
/// as a value, `misread`, ends a launch that would allow tools by it, and is noted otherwise.
pub fn launch(
    prompt: Option<String>,
    session_id: bool,
    options: Vec<String>,
    misread: &[Misread],
    resume: Option<String>,
    fork: bool,
) -> ExitCode {
    if let Some(misread) = misread.iter().find(|misread| misread.grants()) {
        return refuse(&misread.refusal(), 1);
    }
    let Ok(mut workspace) = env::current_dir() else {
        return unsupported();
    };
    let profile = daemon::Profile::current();
    // What the conversation allows is read first (chunk-06334fgv.js `sRc`); nothing decides a
    // copy that was asked for (`Cn`, `plain`).
    let taken = resume.map(|value| match &profile {
        Some(profile) if !fork => (Some(daemon::resumption(profile, &value)), value),
        _ => (None, value),
    });
    // A conversation that has a job goes on in the job's folder.
    if let Some((Some(Resumption::Continue(Some(job))), _)) = &taken {
        workspace = PathBuf::from(job["cwd"].as_str().unwrap_or_default());
    }
    let options = match safe_mode::on() {
        // The Session would go on with the options its job keeps, or with none.
        true if taken.is_some() => {
            let message = "Error: `ryuzi --bg` does not support --safe-mode with --resume yet.";
            return refuse(message, 1);
        }
        true => in_safe_mode(options),
        false => options,
    };
    let options = match resolved(options, &workspace) {
        Ok(options) => options,
        Err(message) => {
            // Ryuzi takes one file of servers yet, and a prompt after it reads as a second.
            if let Some(misread) = misread.first() {
                report(misread.problem());
            }
            return refuse(&message, 1);
        }
    };
    if let Some(folder) = untrusted_folder(&options, &workspace) {
        let message = format!(
            "Added folder not trusted: {folder}. Leave out its --add-dir or, if you trust it and everything in its repository or below it, start `ryuzi` there once and accept the trust prompt."
        );
        return refuse(&message, 1);
    }
    if let Some(misread) = misread.first() {
        report(misread.note());
    }
    if may_bypass(&options) && !bypass_confirmed(&workspace) {
        return refuse(BYPASS_UNCONFIRMED, 1);
    }
    if !profile::workspace_trusted(&workspace) {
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
    if let Some(name) = values(&options, "--agent").last() {
        if !has_agent(name, &options, &workspace) {
            report(format!(
                "warning: no agent named '{name}' — starting with the default template"
            ));
        }
    }
    let Some(profile) = profile else {
        return unsupported();
    };
    if let Err(failure) = start_service(&profile, &workspace, || report(STARTING)) {
        return refuse(&failed(failure), 1);
    }
    let mut launch = Launch {
        session_id: history::new_session_id(),
        workspace: workspace.to_string_lossy().into_owned(),
        prompt,
        options,
        created_at: process::now_ms(),
        source: background::Source::Shell,
        resumed: None,
        handed: None,
        carried: None,
    };
    // Why the Session is a copy, and the short id of the conversation it was asked to take; or
    // the name of the job it goes on in.
    let mut copy = None;
    let mut name = None;
    if let Some((resumption, from)) = taken {
        let copied = match resumption {
            Some(Resumption::Continue(job)) => {
                launch.session_id.clone_from(&from);
                name = job
                    .and_then(|job| job["name"].as_str().map(background::shown))
                    .filter(|name| !name.is_empty());
                false
            }
            Some(Resumption::Copy(reason)) => {
                copy = Some((reason, background::short_id(&from).to_owned()));
                true
            }
            None => true,
        };
        launch.resumed = Some(Resumed { from, copy: copied });
    }
    match daemon::dispatch(&profile, &launch) {
        Ok(_) => {
            if let Some((reason, original)) = copy {
                report(copy_note(reason, &original, launch.short()));
            }
            answer(&block(
                launch.short(),
                launch.prompt.is_none(),
                name.as_deref(),
            ))
        }
        Err(failure) => refuse(&failed(failure), 1),
    }
}

/// The note that `copy` was started as a copy of the conversation asked for, `original` its short
/// id, by why (chunk-06334fgv.js `Rn`, with Ryuzi's name, ADR 0003).
fn copy_note(reason: CopyReason, original: &str, copy: &str) -> String {
    match reason {
        CopyReason::Running => format!(
            "note: session {original} is already running in the background, so this started a copy as {copy}. `ryuzi attach {original}` opens the original."
        ),
        CopyReason::OpenElsewhere => format!(
            "note: session {original} is open in another Ryuzi process, so this started a copy as {copy}. The original conversation is unchanged."
        ),
        CopyReason::HandleTaken => format!(
            "note: another background session already uses the id {original}, so this started a copy as {copy}."
        ),
        CopyReason::Unresolved => format!(
            "note: started a copy of that conversation as {copy}. To continue a session under its own id, pass its full session id (lowercase, as `ryuzi agents --json` prints it) to --resume."
        ),
        CopyReason::Unreadable => format!(
            "note: could not read the saved state of background session {original}, so this started a copy as {copy}."
        ),
    }
}

/// Starts the profile's background service for `workspace` unless one runs, calling `starting`
/// first.
pub fn start_service(
    profile: &daemon::Profile,
    workspace: &Path,
    starting: impl FnOnce(),
) -> Result<(), daemon::Failure> {
    // The reference offers a persistent service for `ask` only behind a flag that is off by
    // default (chunk-1wrt1neb.js `$t`), and Ryuzi has no installer: both start a transient one.
    let setting = settings::daemon_cold_start(workspace);
    let variable = env::var("RYUZI_DAEMON_COLD_START").ok();
    let origin = match background::cold_start(variable.as_deref(), setting.as_deref()) {
        ColdStart::Transient | ColdStart::Ask => "transient",
    };
    if daemon::running(profile) {
        return Ok(());
    }
    starting();
    daemon::start(profile, workspace, origin)
}

/// The block of an acknowledged launch: the short id, with the job's `name` when it has one and
/// the idle note when the Session has no prompt, and four hints, each command padded to 26
/// columns (chunk-06334fgv.js, `pJt`).
pub fn block(short: &str, idle: bool, name: Option<&str>) -> String {
    let hint = |command: String, what: &str| format!("  {command:<26}{what}\n");
    let name = name.map(|name| format!(" · {name}")).unwrap_or_default();
    let note = if idle {
        format!(" {IDLE_DETAIL}")
    } else {
        String::new()
    };
    format!("backgrounded · {short}{name}{note}\n")
        + &hint("ryuzi agents".into(), "list sessions")
        + &hint(format!("ryuzi attach {short}"), "open in this terminal")
        + &hint(format!("ryuzi logs {short}"), "show recent output")
        + &hint(format!("ryuzi stop {short}"), "stop this session")
}

/// Why the launch was not handed over, in Ryuzi's words.
pub fn failed(failure: daemon::Failure) -> String {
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
/// the Session `options` its worker starts it with, or with `resume` the Session's conversation
/// continued. A Session a shell handed over takes that shell's launch options, `carried`, one
/// the agent view dispatched the view's, and one `--bg` launched with options the launch's.
pub fn shell(
    session_id: String,
    resume: bool,
    fork_of: Option<String>,
    options: SessionOptions,
    carried: &[String],
) -> Invocation {
    let source = match (fork_of, resume) {
        (Some(value), _) => super::Reopen::Fork {
            source: Box::new(super::Reopen::Resume(value)),
            id: Some(session_id),
        },
        (None, true) => super::Reopen::Resume(session_id),
        (None, false) => super::Reopen::Named(session_id),
    };
    let words: Vec<&str> = carried.iter().map(String::as_str).collect();
    let marked = view_options::taken(&words);
    let carried = match &marked {
        Some(taken) => view_options::shell(&taken.shell).ok(),
        None => (!words.is_empty())
            .then(|| shell_options(handed_effort(&words).1))
            .flatten(),
    };
    let mut shell = carried.unwrap_or_else(|| Invocation::Interactive {
        slash_commands: true,
        model: None,
        fallback: None,
        permissions: crate::domain::permission::Launch {
            mode: options.mode,
            ..Default::default()
        },
        system: Default::default(),
        reopen: super::Reopen::New,
        plugin_dirs: Vec::new(),
        mcp_config: None,
        strict_mcp_config: false,
        spinner_settings: None,
        prefill: None,
        worktree: None,
        agents: Default::default(),
        teammate: Default::default(),
        messaging: None,
    });
    if let Invocation::Interactive {
        reopen,
        permissions,
        worktree,
        ..
    } = &mut shell
    {
        *reopen = source;
        *worktree = options.worktree;
        permissions.inherited = marked.and_then(|taken| taken.inherited);
    }
    shell
}

/// `agents`, `respawn`, `stop` (alias `kill`), `attach`, `logs` and `rm`, or `None` for any
/// other command line.
pub(super) fn command(args: &[&str]) -> Option<Result<Invocation, UsageError>> {
    let words = |rest: &[&str]| rest.iter().map(|word| (*word).to_owned()).collect();
    match args {
        ["agents", rest @ ..] => Some(agents_options(rest)),
        ["respawn", rest @ ..] => Some(Ok(Invocation::Respawn { words: words(rest) })),
        ["stop", rest @ ..] => Some(Ok(stopping("stop", words(rest)))),
        ["kill", rest @ ..] => Some(Ok(stopping("kill", words(rest)))),
        ["attach", rest @ ..] => Some(Ok(Invocation::Attach { words: words(rest) })),
        ["logs", rest @ ..] => Some(Ok(Invocation::Logs { words: words(rest) })),
        ["rm", rest @ ..] => Some(Ok(Invocation::Rm { words: words(rest) })),
        _ => None,
    }
}

/// `stop`, or its alias `kill`, with the words that follow it.
fn stopping(command: &'static str, words: Vec<String>) -> Invocation {
    Invocation::Stop { command, words }
}

/// The options of `agents` as commander reads them (chunk-sk23fbq3.js): each value option takes
/// the next word, whatever it is, or the text after `=`; the first unknown option is refused and
/// ends the reading, and an operand is one too many. The options of the view and of the Sessions
/// it dispatches are kept for it. Help is answered here, before anything of the profile is read
/// (bg-launch-options-piped.json, `helpOff`).
fn agents_options(rest: &[&str]) -> Result<Invocation, UsageError> {
    let (mut json, mut all, mut cwd, mut operands) = (false, false, None, 0);
    let mut options: Vec<String> = Vec::new();
    let signature = |name: &str| -> Option<&'static str> {
        (AGENTS_VALUES.iter().copied()).find(|signature| signature.split(' ').next() == Some(name))
    };
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        match *word {
            "--json" => json = true,
            "--all" => all = true,
            "--help" | "-h" => return Ok(Invocation::AgentsHelp),
            "--" => {
                operands += words.len();
                break;
            }
            flag if AGENTS_FLAGS.contains(&flag) => options.push(flag.to_owned()),
            option if let Some(signature) = signature(option) => {
                let Some(value) = words.next() else {
                    return Err(UsageError::MissingValue(signature));
                };
                match option {
                    "--cwd" => cwd = Some((*value).to_owned()),
                    _ => options.extend([option, value].map(str::to_owned)),
                }
            }
            option
                if let Some((name, value)) = option
                    .split_once('=')
                    .filter(|(name, _)| signature(name).is_some()) =>
            {
                match name {
                    "--cwd" => cwd = Some(value.to_owned()),
                    _ => options.extend([name, value].map(str::to_owned)),
                }
            }
            // Help asked for after it is given all the same.
            option if option.len() > 1 && option.starts_with('-') => {
                if words.any(|word| matches!(*word, "--help" | "-h")) {
                    return Ok(Invocation::AgentsHelp);
                }
                let names = (AGENTS_VALUES.iter().copied())
                    .map(|signature| signature.split(' ').next().unwrap_or_default())
                    .chain(AGENTS_FLAGS.iter().copied())
                    .chain(["--help"]);
                return Err(UsageError::UnknownOption {
                    option: option.to_owned(),
                    suggestions: suggest::closest(option, names),
                });
            }
            _ => operands += 1,
        }
    }
    if operands > 0 {
        return Ok(Invocation::Refused {
            message: format!(
                "error: too many arguments for 'agents'. Expected 0 arguments but got {operands}."
            ),
            status: 1,
            set_up: false,
        });
    }
    Ok(Invocation::Agents {
        json,
        all,
        cwd,
        options,
    })
}

/// `agents`: with `json`, the profile's Sessions as a JSON array indented by two spaces, the
/// ended ones too with `all`, only those under `cwd` with it (chunk-2jcy6e18.js). Without
/// `json` and with stdout not on a terminal it refuses with a pointer to `--json`; on a terminal
/// it opens the agent view, which lists the Sessions under `cwd`, ignores `all` and dispatches
/// with `options`. With the view off it refuses both, after the pipe's refusal.
pub fn agents(json: bool, all: bool, cwd: Option<String>, options: Vec<String>) -> ExitCode {
    if !json && !io::stdout().is_terminal() {
        return refuse(AGENTS_PIPED, 1);
    }
    let flag = (options.windows(2).rev())
        .find(|pair| pair[0] == "--settings")
        .map(|pair| pair[1].as_str());
    let command = match json {
        true => "ryuzi agents --json",
        false => "ryuzi agents",
    };
    if let Some(refused) = refused_off(command, flag) {
        return refused;
    }
    if !json {
        let Ok(workspace) = env::current_dir() else {
            return unsupported();
        };
        let setting = settings::agent_setting(&workspace);
        return match view_options::view(&options, &workspace, setting) {
            Ok(view) => super::super::tui::agent_view(cwd, view),
            Err(message) => refuse(&message, 1),
        };
    }
    let Some(profile) = daemon::Profile::current() else {
        return unsupported();
    };
    let filter = match cwd {
        Some(cwd) => match env::current_dir() {
            Ok(here) => Some(here.join(cwd)),
            Err(_) => return unsupported(),
        },
        None => None,
    };
    let entries = daemon::agents(&profile, filter.as_deref().map(Path::new), all);
    match serde_json::to_string_pretty(&entries) {
        Ok(text) => answer(&format!("{text}\n")),
        Err(_) => unsupported(),
    }
}

/// `stop <id>` and `kill <id>`, as `command` says (chunk-06334fgv.js): the Session of the job
/// whose id starts with `<id>` is stopped and its conversation kept. Words after the id are
/// ignored with a warning, and a missing id or an option is refused with the usage line.
pub fn stop(command: &str, words: &[String]) -> ExitCode {
    if let Some(refused) = refused_off(command, None) {
        return refused;
    }
    let extra = ignored(words.get(1..).unwrap_or_default());
    if !extra.is_empty() {
        report(format!(
            "warning: extra arguments ignored: {}",
            extra.join(" ")
        ));
    }
    let id = words.first().map(String::as_str).unwrap_or_default();
    match id {
        "--help" | "-h" => return explained(STOP_USAGE, STOP_HELP),
        "" => return refuse(STOP_USAGE, 1),
        option if option.starts_with('-') => {
            return refuse(&format!("unknown option '{option}'\n{STOP_USAGE}"), 1)
        }
        _ => {}
    }
    let Some(profile) = daemon::Profile::current() else {
        return unsupported();
    };
    match daemon::stop(&profile, id) {
        daemon::Stop::Stopped(short) => {
            let job = daemon::job(&profile, &short);
            let worktree = job
                .as_ref()
                .and_then(|job| job["worktreePath"].as_str())
                .filter(|path| !path.is_empty());
            let dim = io::stdout().is_terminal() && super::super::tui::takes_colours();
            answer(&stopped(&short, worktree, dim))
        }
        daemon::Stop::NoMatch => refuse(
            &format!("No session matching '{id}'. Run 'ryuzi agents' to list running sessions."),
            1,
        ),
        daemon::Stop::Ambiguous(shorts) => refuse(
            &format!(
                "'{id}' matches more than one session: {}",
                shorts.join(", ")
            ),
            1,
        ),
        daemon::Stop::Unconfirmed(short, reason) => {
            let reason = reason.unwrap_or_else(|| {
                "the background service may be restarting. Try again in a moment.".into()
            });
            refuse(
                &format!("couldn't confirm {short} was stopped — {reason}"),
                1,
            )
        }
    }
}

/// What `stop` says once the Session of `short` is stopped: of a Session with a worktree also
/// that it stays and what removes it, those two lines `dim` in a terminal with colours
/// (bg-worktree-permission.json `expected.stopWaiting`; chunk-06334fgv.js `dRc`).
fn stopped(short: &str, worktree: Option<&str>, dim: bool) -> String {
    let mut text = format!("stopped {short}\n");
    let Some(path) = worktree else {
        return text;
    };
    for line in [
        format!("  worktree kept at {path}"),
        format!("  run 'ryuzi rm {short}' to remove the worktree and session"),
    ] {
        match dim {
            true => text.push_str(&format!("\x1b[2m{line}\x1b[22m\n")),
            false => text.push_str(&format!("{line}\n")),
        }
    }
    text
}

/// `respawn <id>` and `respawn --all` (chunk-06334fgv.js `lRc`): the Session of the job whose
/// id starts with `<id>`, or of every job that has not ended, is started again under its id by
/// the service, which is started when none runs. Words after the operand are ignored with a
/// warning, and a missing operand or another option is refused with the usage line.
pub fn respawn(words: &[String]) -> ExitCode {
    if let Some(refused) = refused_off("respawn", None) {
        return refused;
    }
    let extra = ignored(words.get(1..).unwrap_or_default());
    if !extra.is_empty() {
        report(format!(
            "warning: extra arguments ignored: {}",
            extra.join(" ")
        ));
    }
    let operand = words.first().map(String::as_str).unwrap_or_default();
    match operand {
        "--help" | "-h" => return explained(RESPAWN_USAGE, RESPAWN_HELP),
        "" => return refuse(RESPAWN_MISSING, 1),
        "--all" => {}
        option if option.starts_with('-') => {
            return refuse(&format!("unknown option '{option}'\n{RESPAWN_USAGE}"), 1)
        }
        _ => {}
    }
    let Some(profile) = daemon::Profile::current() else {
        return unsupported();
    };
    // An id that selects no one job starts no service.
    let chosen = match operand {
        "--all" => None,
        id => match daemon::matching(&profile, id).as_slice() {
            [short] => Some(short.clone()),
            [] => return refuse(&format!("No session matching '{id}'"), 1),
            found => {
                return refuse(
                    &format!("'{id}' matches more than one session: {}", found.join(", ")),
                    1,
                )
            }
        },
    };
    if !daemon::SUPPORTED {
        return refuse(UNSUPPORTED, 1);
    }
    let Ok(workspace) = env::current_dir() else {
        return unsupported();
    };
    if let Err(failure) = start_service(&profile, &workspace, || report(STARTING)) {
        return refuse(&failed(failure), 1);
    }
    if let Some(short) = chosen {
        return match restart(&profile, &short) {
            Ok(()) => answer(&format!("restarted {short}\n")),
            Err(daemon::Unrestarted::Refused(reason)) => refuse(&reason, 1),
            Err(_) => refuse(&format!("{short}: {STILL_RUNNING}"), 1),
        };
    }
    let shorts = daemon::unended(&profile);
    if shorts.is_empty() {
        return answer("no running sessions to restart\n");
    }
    let mut status = ExitCode::SUCCESS;
    for short in shorts {
        let failure = match restart(&profile, &short) {
            Ok(()) => {
                let printed = answer(&format!("restarted {short}\n"));
                if printed != ExitCode::SUCCESS {
                    status = printed;
                }
                continue;
            }
            Err(daemon::Unrestarted::Refused(reason)) => reason,
            Err(_) => STILL_RUNNING.to_owned(),
        };
        report(format!("{short}: {failure}"));
        status = ExitCode::FAILURE;
    }
    status
}

/// Has the service start the Session `short` again, asking again while it is shutting down.
fn restart(profile: &daemon::Profile, short: &str) -> Result<(), daemon::Unrestarted> {
    for _ in 0..40 {
        match daemon::respawn(profile, short) {
            Err(daemon::Unrestarted::Unavailable) => {
                thread::sleep(Duration::from_millis(250));
                serving(profile)
                    .map_err(|failure| daemon::Unrestarted::Refused(failed(failure)))?;
            }
            done => return done,
        }
    }
    let silent = "the background service didn't answer".to_owned();
    Err(daemon::Unrestarted::Refused(silent))
}

/// `attach <id|name>` (chunk-06334fgv.js `aRc`): the Session the id or a word of its name selects
/// (domain::background::lookup), drawn in this terminal until Ctrl+Z, which leaves it running. A
/// Session that no worker holds is woken first with its conversation. Words after the operand
/// are ignored with a warning, and a missing operand or an option is refused with the usage line.
pub fn attach(words: &[String]) -> ExitCode {
    if let Some(refused) = refused_off("attach", None) {
        return refused;
    }
    let (text, extra) = match operand(words, ATTACH_USAGE, ATTACH_HELP) {
        Ok(operand) => operand,
        Err(refused) => return refused,
    };
    let Some(profile) = daemon::Profile::current() else {
        return unsupported();
    };
    let (short, named) = match daemon::lookup(&profile, text, extra, "ryuzi") {
        Lookup::Found { short, named } => (short, named),
        Lookup::Refused(message) => return refuse(message.trim_end_matches('\n'), 1),
    };
    if let Some(lines) = &named {
        report(lines.trim_end_matches('\n'));
    }
    if !daemon::SUPPORTED {
        return refuse(UNSUPPORTED, 1);
    }
    if !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
        return refuse(
            &format!("Couldn't attach to {short} — attach needs an interactive terminal."),
            1,
        );
    }
    if let Err(failure) = serving(&profile) {
        return refuse(&failed(failure), 1);
    }
    let mut woken = false;
    loop {
        match daemon::attach(&profile, &short, super::super::tui::takes_colours()) {
            daemon::Attached::Detached => return ExitCode::SUCCESS,
            daemon::Attached::Left => return super::super::tui::agent_view_from(&short),
            daemon::Attached::Replaced(notice) => {
                report(notice);
                return ExitCode::SUCCESS;
            }
            daemon::Attached::Ended => {
                let why = daemon::failure(&profile, &short)
                    .filter(|why| !why.is_empty())
                    .map(|why| format!(" ({why})"))
                    .unwrap_or_default();
                report(format!("Session {short} has exited{why}."));
                return ExitCode::SUCCESS;
            }
            daemon::Attached::NoSession if !woken => {
                // One the service gave up is not woken (chunk-06334fgv.js, the failed job), unless
                // its Workspace was not trusted: the service checks that again.
                let why = daemon::failure(&profile, &short);
                if let Some(why) = why.filter(|why| why != background::UNTRUSTED) {
                    let why = match why.is_empty() {
                        true => "it crashed repeatedly",
                        false => &why,
                    };
                    return refuse(&format!("Session {short} can't start — {why}"), 1);
                }
                if named.is_some() {
                    return refuse(
                        &format!(
                            "The background service has no process for session {short}.\nA name opens only a running session. Use the id: `ryuzi attach {short}`"
                        ),
                        1,
                    );
                }
                report(format!("Waking session {short}…"));
                if let Err(reason) = wake(&profile, &short) {
                    return refuse(&format!("Couldn't wake {short} — {reason}"), 1);
                }
                woken = true;
            }
            daemon::Attached::NoSession => {
                return refuse(&format!("Couldn't attach to {short} — {ENDED}"), 1)
            }
            daemon::Attached::Failed(reason) => {
                return refuse(&format!("Couldn't attach to {short} — {reason}"), 1)
            }
        }
    }
}

/// `logs <id|name>` (chunk-06334fgv.js `iRc`): the screen of the Session the id or a word of its
/// name selects, as its service keeps it, written as what draws it on a terminal
/// (fixtures/background/logs-piped.json). It starts no service. On a terminal, line ends first
/// move what the terminal showed out of the way, the cursor ends on the last row, and a name
/// match's line, which the replay erased, is written again.
pub fn logs(words: &[String]) -> ExitCode {
    if let Some(refused) = refused_off("logs", None) {
        return refused;
    }
    let (text, extra) = match operand(words, LOGS_USAGE, LOGS_HELP) {
        Ok(operand) => operand,
        Err(refused) => return refused,
    };
    let Some(profile) = daemon::Profile::current() else {
        return unsupported();
    };
    let (short, named) = match daemon::lookup(&profile, text, extra, "ryuzi") {
        Lookup::Found { short, named } => (short, named),
        Lookup::Refused(message) => return refuse(message.trim_end_matches('\n'), 1),
    };
    let named = named.as_deref().map(|lines| lines.trim_end_matches('\n'));
    if let Some(lines) = named {
        report(lines);
    }
    if !daemon::SUPPORTED {
        return refuse(UNSUPPORTED, 1);
    }
    let replay = match daemon::screen(&profile, &short) {
        Ok(replay) => replay,
        Err(reason) => return refuse(&format!("Couldn't read logs for {short} — {reason}"), 1),
    };
    if !io::stdout().is_terminal() {
        return answer(&replay);
    }
    #[cfg(windows)]
    crossterm::ansi_support::supports_ansi();
    let rows = crossterm::terminal::size().map_or(0, |(_, rows)| rows);
    let printed = answer(&on_terminal(&replay, rows));
    if let Some(lines) = named.filter(|_| io::stderr().is_terminal()) {
        report(format!("\x1b[J{lines}"));
    }
    printed
}

/// `replay` as a terminal of `rows` takes it (chunk-06334fgv.js `iRc`): after line ends that
/// keep what it showed, and before the cursor moves to its last row. A terminal of unknown height
/// has `rows` 0.
fn on_terminal(replay: &str, rows: u16) -> String {
    let before = match rows {
        0 => String::new(),
        rows => "\n".repeat(usize::from(rows) - 1) + "\x1b[1;1H",
    };
    let last = if rows == 0 { 9999 } else { rows };
    format!("{before}{replay}\x1b[0m\x1b[{last};1H\n")
}

/// The answer to `--help` of a background command: its usage line and `what` it does
/// (bg-launch-options-piped.json, `help`).
fn explained(usage: &str, what: &str) -> ExitCode {
    answer(&format!("{usage}\n\n  {what}\n"))
}

/// The operand of `attach` or `logs` and whether words followed it, or the exit of its refusal
/// (chunk-06334fgv.js `It` and `Fe`): the words after it are ignored with a warning, a missing
/// operand or an option is refused with `usage`, and `--help` is answered with it and `what` the
/// command does.
fn operand<'a>(words: &'a [String], usage: &str, what: &str) -> Result<(&'a str, bool), ExitCode> {
    let extra = ignored(words.get(1..).unwrap_or_default());
    if !extra.is_empty() {
        report(format!(
            "warning: extra arguments ignored: {}",
            extra.join(" ")
        ));
    }
    match words.first().map(String::as_str).unwrap_or_default() {
        "--help" | "-h" => Err(explained(usage, what)),
        "" => Err(refuse(usage, 1)),
        option if option.starts_with('-') => {
            Err(refuse(&format!("unknown option '{option}'\n{usage}"), 1))
        }
        text => Ok((text, !extra.is_empty())),
    }
}

/// Makes sure the profile's service runs, starting a transient one when none does.
fn serving(profile: &daemon::Profile) -> Result<(), daemon::Failure> {
    if daemon::running(profile) {
        return Ok(());
    }
    let workspace = env::current_dir().map_err(daemon::Failure::Start)?;
    daemon::start(profile, &workspace, "transient")
}

/// Has the service run the Session `short`, which the agent view opens: one that no worker holds
/// is woken, one the service gave up too (agent-view-open-120x40.json, `crashed`). Why it cannot,
/// as the view says it.
pub fn ready(profile: &daemon::Profile, short: &str) -> Result<(), String> {
    wake(profile, short).map_err(|reason| format!("Couldn't wake {short} — {reason}"))
}

/// Wakes the stopped Session `short`, asking again while the service is starting or shutting
/// down.
fn wake(profile: &daemon::Profile, short: &str) -> Result<(), String> {
    for _ in 0..40 {
        match daemon::wake(profile, short) {
            Ok(()) => return Ok(()),
            Err(daemon::Wake::Refused(reason)) => return Err(reason),
            Err(daemon::Wake::Unavailable) => {
                thread::sleep(Duration::from_millis(250));
                serving(profile).map_err(failed)?;
            }
        }
    }
    Err("the background service didn't answer".into())
}

/// The words after a command's operand that it ignores (chunk-06334fgv.js `It`): all of them
/// but the debug options and `--setting-sources` with its value.
fn ignored(rest: &[String]) -> Vec<&str> {
    let mut ignored = Vec::new();
    let mut words = rest.iter().map(String::as_str);
    while let Some(word) = words.next() {
        match word {
            "--debug" | "-d" | "--debug-to-stderr" | "-d2e" => {}
            "--debug-file" | "--setting-sources" => {
                words.next();
            }
            word if word.starts_with("--debug=")
                || word.starts_with("--debug-file=")
                || word.starts_with("--setting-sources=") => {}
            word => ignored.push(word),
        }
    }
    ignored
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

    /// bg-launch-piped.json, `negativePaths[0]`: either order marks the conflict, under the
    /// launch's own spelling.
    #[test]
    fn bg_and_print_conflict_in_either_order() {
        for (args, spelled) in [
            (["--bg", "-p", "Say hello."], "--bg"),
            (["-p", "--bg", "Say hello."], "--bg"),
            (["--background", "--print", "x"], "--background"),
        ] {
            match parsed(&args) {
                Some(Invocation::Background {
                    spelled: taken,
                    print: true,
                    ..
                }) => assert_eq!(taken, spelled, "{args:?}"),
                _ => panic!("{args:?} is not refused"),
            }
        }
    }

    #[test]
    fn the_prompt_is_the_operand_and_a_session_id_is_dropped() {
        let launch = |args: &[&str]| match parsed(args) {
            Some(Invocation::Background {
                print: false,
                prompt,
                session_id,
                options,
                resume: None,
                fork: false,
                ..
            }) if options.is_empty() => (prompt, session_id),
            _ => panic!("{args:?} is no background launch without options"),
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
            parsed(&["--bg", "a", "b"]),
            Some(Invocation::Unsupported)
        ));
    }

    /// bg-worktree-permission.json `argv` and `expected.launch.sessionProcess`: `-w` with its
    /// name and `--permission-mode` with its mode go to the Session as given, in order; a `-w`
    /// takes the next word as its name unless it starts with `-`, as commander reads `[name]`.
    #[test]
    fn worktree_and_permission_mode_are_the_sessions_options() {
        let launch = |args: &[&str]| match parsed(args) {
            Some(Invocation::Background {
                prompt,
                options,
                resume: None,
                ..
            }) => (prompt, options),
            _ => panic!("{args:?} is no background launch"),
        };
        let prompt = Some("Create the marker directory.".to_owned());
        assert_eq!(
            launch(&[
                "--bg",
                "-w",
                "c12wt",
                "--permission-mode",
                "default",
                "Create the marker directory."
            ]),
            (
                prompt.clone(),
                ["-w", "c12wt", "--permission-mode", "default"]
                    .map(String::from)
                    .to_vec()
            )
        );
        assert_eq!(
            launch(&["--bg", "Create the marker directory.", "--worktree"]),
            (prompt.clone(), vec!["--worktree".to_owned()])
        );
        assert_eq!(
            launch(&["--bg", "-w", "--permission-mode", "plan", "x"]),
            (
                Some("x".to_owned()),
                ["-w", "--permission-mode", "plan"]
                    .map(String::from)
                    .to_vec()
            )
        );
        // The word after `-w` is its name, as commander reads an optional value.
        assert_eq!(
            launch(&["--bg", "-w", "Create the marker directory."]),
            (
                None,
                ["-w", "Create the marker directory."]
                    .map(String::from)
                    .to_vec()
            )
        );
        let refused = |args: &[&str]| match parse(args) {
            Some(Err(error)) => error.to_string(),
            _ => panic!("{args:?} is not refused"),
        };
        assert_eq!(
            refused(&["--bg", "--permission-mode", "auto", "x"]),
            "error: option '--permission-mode <mode>' argument 'auto' is invalid. Allowed choices are acceptEdits, bypassPermissions, manual, dontAsk, plan."
        );
    }

    /// bg-launch-options-piped.json: the other options follow their mark, each value after its
    /// option's name, wherever they stand and however they are written; `--add-dir` and its like
    /// take every word up to the next option. One the parser refuses goes along (`refusals`).
    #[test]
    fn the_other_options_follow_a_mark_as_they_are_given() {
        for (args, prompt, options) in [
            (
                &["--bg", "--model", "m", "x"][..],
                Some("x"),
                &["--launched", "--model", "m"][..],
            ),
            (
                &[
                    "--effort=low",
                    "--yolo",
                    "--bg",
                    "-w",
                    "tree",
                    "--permission-mode",
                    "plan",
                    "x",
                ],
                Some("x"),
                &[
                    "-w",
                    "tree",
                    "--launched",
                    "--effort",
                    "low",
                    "--yolo",
                    "--permission-mode",
                    "plan",
                ],
            ),
            (
                &["--bg", "--add-dir", "a", "b", "--allowedTools=Write", "x"],
                Some("x"),
                &[
                    "--launched",
                    "--add-dir",
                    "a",
                    "--add-dir",
                    "b",
                    "--allowedTools",
                    "Write",
                ],
            ),
            (
                &["--add-dir", "a", "--bg", "x"],
                Some("x"),
                &["--launched", "--add-dir", "a"],
            ),
            (
                &["--bg", "--add-dir", "a", "x"],
                None,
                &["--launched", "--add-dir", "a", "--add-dir", "x"],
            ),
            (
                &["--bg", "--nope", "x"],
                Some("x"),
                &["--launched", "--nope"],
            ),
            (
                &["--bg", "x", "--model"],
                Some("x"),
                &["--launched", "--model"],
            ),
            (
                &["--bg", "--permission-mode", "nope", "x"],
                Some("x"),
                &["--launched", "--permission-mode", "nope"],
            ),
            (
                &["--bg", "--permission-mode"],
                None,
                &["--launched", "--permission-mode"],
            ),
        ] {
            match parsed(args) {
                Some(Invocation::Background {
                    prompt: taken,
                    options: given,
                    ..
                }) => {
                    assert_eq!(taken.as_deref(), prompt, "{args:?}");
                    assert_eq!(given, options, "{args:?}");
                }
                _ => panic!("{args:?} is no background launch"),
            }
        }
    }

    /// bg-launch-values-piped.json, `bg-as-value`, `beside` and `values`: a word that is another
    /// option's value is no option itself, `=` joins a value to the Session's own options too, and
    /// the last permission mode counts.
    #[test]
    fn an_options_value_is_no_option_of_the_launch() {
        let launch = |args: &[&str]| match parsed(args) {
            Some(Invocation::Background {
                print: false,
                prompt: Some(prompt),
                session_id,
                options,
                resume,
                lacks: None,
                ..
            }) if prompt == "x" => Some((options.join(" "), resume, session_id)),
            Some(_) => panic!("{args:?} is another launch"),
            None => None,
        };
        for args in [
            ["--model", "--bg", "x"],
            ["--model", "--background", "x"],
            ["--append-system-prompt", "--bg", "x"],
            ["--allowedTools", "--bg", "x"],
        ] {
            assert_eq!(launch(&args), None, "{args:?}");
        }
        for (args, options) in [
            (
                &["--bg", "--model", "--bg", "x"][..],
                "--launched --model --bg",
            ),
            (
                &["--bg", "--append-system-prompt", "-p", "x"],
                "--launched --append-system-prompt -p",
            ),
            (
                &["--bg", "--append-system-prompt", "--help", "x"],
                "--launched --append-system-prompt --help",
            ),
            (&["--bg", "--worktree=tree", "x"], "--worktree tree"),
            (
                &[
                    "--bg",
                    "--permission-mode",
                    "bypassPermissions",
                    "--permission-mode",
                    "default",
                    "x",
                ],
                "--permission-mode default",
            ),
        ] {
            let taken = Some((options.to_owned(), None, false));
            assert_eq!(launch(args), taken, "{args:?}");
        }
        let id = "0c12c12c-1111-4222-8333-c12c12c00001";
        assert_eq!(
            launch(&["--bg", &format!("--session-id={id}"), "x"]),
            Some((String::new(), None, true))
        );
        assert_eq!(
            launch(&["--bg", &format!("--resume={id}"), "x"]),
            Some((String::new(), Some(id.to_owned()), false))
        );
    }

    /// The Session's process of a `--bg` launch with options: its shell takes them, in the
    /// worktree before their mark, and one the parser refuses ends it with the parser's words.
    #[test]
    fn a_launched_sessions_process_takes_the_launchs_options() {
        let id = "0c12c12c-1111-4222-8333-c12c12c00001";
        let marked = ["--launched", "--model", "m", "--append-system-prompt", "-w"];
        let new = ["--session-id", id, "-w", "tree"];
        let shell_of = |args: &[&str]| match hosted(args, Some("0c12c12c")) {
            Some(Invocation::Hosted {
                session_id,
                prompt,
                resume,
                fork_of,
                options,
                carried,
                reply: false,
            }) => match shell(session_id, resume, fork_of, options, &carried) {
                Invocation::Interactive {
                    model,
                    system,
                    worktree,
                    ..
                } => Some((prompt, model, system.append, worktree)),
                _ => panic!("no shell"),
            },
            _ => None,
        };
        let (model, text) = (Some("m".to_owned()), Some("-w".to_owned()));
        assert_eq!(
            shell_of(&[&new[..], &marked, &["--", "x"]].concat()),
            Some((
                Some("x".into()),
                model.clone(),
                text.clone(),
                Some(Some("tree".into()))
            ))
        );
        assert_eq!(
            shell_of(&[&["--resume", id], &marked[..]].concat()),
            Some((None, model, text, None))
        );
        // A conversation has its worktree, the view asks for none, and `--bg` writes no other
        // word.
        for refused in [
            &["--resume", id, "-w", "tree", "--launched", "--model", "m"][..],
            &[
                "--session-id",
                id,
                "-w",
                "tree",
                "--dispatched",
                "--model",
                "m",
            ],
            &["--session-id", id, "--launched", "--continue"],
            &[
                "--session-id",
                id,
                "--dispatched",
                "--allowedTools",
                "Write",
            ],
        ] {
            assert!(hosted(refused, Some("0c12c12c")).is_none(), "{refused:?}");
        }
        for (words, said) in [
            (
                &["--blo-unknown"][..],
                "error: unknown option '--blo-unknown'",
            ),
            (&["--model"], "error: option '--model <model>' argument missing"),
            (
                &["--nope", "--permission-mode", "bogus"],
                "error: option '--permission-mode <mode>' argument 'bogus' is invalid. Allowed choices are acceptEdits, bypassPermissions, manual, dontAsk, plan.",
            ),
        ] {
            let args = [&["--session-id", id, "--launched"], words, &["--", "x"]].concat();
            match hosted(&args, Some("0c12c12c")) {
                Some(Invocation::Refused {
                    message, status: 1, ..
                }) => assert_eq!(message, said),
                _ => panic!("{words:?} does not end the process"),
            }
        }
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
            Some(Invocation::Hosted {
                session_id,
                prompt,
                resume: false,
                fork_of: None,
                options,
                ..
            }) => {
                assert_eq!(session_id, id);
                assert_eq!(options, SessionOptions::default());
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

    /// The Session's process of a `--bg -w` launch takes the Session options before its prompt
    /// (bg-worktree-permission.json `expected.launch.sessionProcess`), and a `-w` without a name
    /// before `--` and the prompt.
    #[test]
    fn the_sessions_process_takes_its_options_before_its_prompt() {
        use crate::domain::permission::Mode;
        let id = "0c12c12c-1111-4222-8333-c12c12c00001";
        let hosted = |args: &[&str]| match hosted(args, Some("0c12c12c")) {
            Some(Invocation::Hosted {
                prompt, options, ..
            }) => Some((prompt, options)),
            _ => None,
        };
        let prompt = Some("Create the marker directory.".to_owned());
        assert_eq!(
            hosted(&[
                "--session-id",
                id,
                "-w",
                "c12wt",
                "--permission-mode",
                "default",
                "Create the marker directory."
            ]),
            Some((
                prompt.clone(),
                SessionOptions {
                    worktree: Some(Some("c12wt".into())),
                    mode: Some(Mode::Default),
                }
            ))
        );
        assert_eq!(
            hosted(&[
                "--session-id",
                id,
                "-w",
                "--",
                "Create the marker directory."
            ]),
            Some((
                prompt,
                SessionOptions {
                    worktree: Some(None),
                    mode: None,
                }
            ))
        );
        assert_eq!(
            hosted(&["--session-id", id, "--permission-mode", "auto", "x"]),
            None
        );
        assert_eq!(hosted(&["--session-id", id, "-w", "c12wt", "a", "b"]), None);
        match shell(
            id.into(),
            false,
            None,
            SessionOptions {
                worktree: Some(Some("c12wt".into())),
                mode: Some(Mode::Plan),
            },
            &[],
        ) {
            Invocation::Interactive {
                permissions,
                worktree,
                ..
            } => {
                assert_eq!(permissions.mode, Some(Mode::Plan));
                assert_eq!(worktree, Some(Some("c12wt".into())));
            }
            _ => panic!("no shell"),
        }
    }

    /// fixtures/settings/safe-mode-print.json, `background`: the Session's options say that its
    /// launch was in safe mode, behind the mark, and its process takes them.
    #[test]
    fn a_launch_in_safe_mode_gives_its_session_the_option() {
        for (given, expected) in [
            (&[][..], &["--launched", "--safe-mode"][..]),
            (
                &["--permission-mode", "plan"],
                &["--launched", "--safe-mode", "--permission-mode", "plan"],
            ),
            (
                &["-w", "tree", "--permission-mode", "plan"],
                &[
                    "-w",
                    "tree",
                    "--launched",
                    "--safe-mode",
                    "--permission-mode",
                    "plan",
                ],
            ),
            (&["-w"], &["-w", "--launched", "--safe-mode"]),
            (
                &["-w", "tree", "--launched", "--model", "m"],
                &["-w", "tree", "--launched", "--safe-mode", "--model", "m"],
            ),
        ] {
            let options = in_safe_mode(given.iter().map(|word| (*word).to_owned()).collect());
            assert_eq!(options, expected, "{given:?}");
            let id = "0c12c12c-1111-4222-8333-c12c12c00001";
            let words = [&["--session-id", id][..], expected, &["--", "Go on."]].concat();
            assert!(hosted(&words, Some("0c12c12c")).is_some(), "{words:?}");
            let words: Vec<_> = words.iter().map(std::ffi::OsString::from).collect();
            assert!(super::super::safe_mode(&words), "{words:?}");
        }
    }

    /// slash-background-120x40.json `expected.job.respawnFlags`: the process of a handed-over
    /// Session reads the shell's launch options as that shell did, and a wake takes them again.
    #[test]
    fn a_handed_over_sessions_process_takes_the_shells_launch_options() {
        let id = "0c12c12c-1111-4222-8333-c12c12c00001";
        let taken = |args: &[&str]| match hosted(args, Some("0c12c12c")) {
            Some(Invocation::Hosted {
                session_id,
                prompt,
                resume,
                fork_of,
                options,
                carried,
                reply,
            }) => match shell(session_id, resume, fork_of, options, &carried) {
                Invocation::Interactive {
                    permissions, model, ..
                } => Some((prompt, reply, model, permissions.deny.len())),
                _ => panic!("no shell"),
            },
            _ => None,
        };
        let options = [
            "--disallowedTools",
            "Bash",
            "--model",
            "anthropic::m",
            "--permission-mode",
            "plan",
        ];
        let mut fork = vec!["--session-id", id, "--fork-session", "--resume", "x"];
        fork.extend(options);
        fork.push("--reply-on-resume");
        let model = Some("anthropic::m".to_owned());
        assert_eq!(taken(&fork), Some((None, true, model.clone(), 1)));
        fork.pop();
        fork.extend(["--", "Go on."]);
        let prompt = Some("Go on.".to_owned());
        assert_eq!(taken(&fork), Some((prompt, false, model.clone(), 1)));
        let mut woken = vec!["--resume", id];
        woken.extend(options);
        assert_eq!(taken(&woken), Some((None, false, model.clone(), 1)));
        // The mode of the shell's launch goes along (safe-mode-print.json, `background`).
        let safe = [&["--resume", id, "--safe-mode"][..], &options].concat();
        assert_eq!(taken(&safe), Some((None, false, model.clone(), 1)));
        // slash-background-state-120x40.json, `effort`: a level the person chose leads them.
        let level = [&["--resume", id, "--effort", "max"][..], &options].concat();
        assert_eq!(taken(&level), Some((None, false, model.clone(), 1)));
        assert_eq!(handed_effort(&level[2..]), (Some("max"), &options[..]));
        assert_eq!(handed_effort(&options), (None, &options[..]));
        // One its shell left before any prompt has no conversation to take
        // (agent-view-actions-120x40.json, `shell-empty`).
        let unstarted = [&["--session-id", id][..], &options].concat();
        assert_eq!(taken(&unstarted), Some((None, false, model, 1)));
        // Words no shell could have been launched with are not taken, nor a worktree: a resumed
        // Session works where its worker starts it.
        for refused in [&["--nonsense"][..], &["-w", "c12wt"]] {
            let launch = [&woken[..], refused].concat();
            assert_eq!(taken(&launch), None, "{refused:?}");
        }
    }

    /// A handed-over launch is read by where its marks stand, so an option's value may read like
    /// one of them: the shell takes any word as a system prompt.
    #[test]
    fn a_handed_over_sessions_process_takes_a_value_that_reads_like_a_mark() {
        let id = "0c12c12c-1111-4222-8333-c12c12c00001";
        let taken = |args: &[&str]| match hosted(args, Some("0c12c12c")) {
            Some(Invocation::Hosted {
                prompt,
                carried,
                reply,
                ..
            }) => Some((prompt, carried, reply)),
            _ => None,
        };
        for value in ["--", "--reply-on-resume"] {
            let launch = ["--append-system-prompt", value];
            assert!(
                matches!(
                    super::super::parse(&launch.map(Into::into)),
                    Ok(Invocation::Interactive { .. })
                ),
                "{value}"
            );
            let options = [&launch[..], &["--model", "m", "--permission-mode", "plan"]].concat();
            let carried: Vec<String> = options.iter().map(|word| (*word).to_owned()).collect();
            let fork = [
                &["--session-id", id, "--fork-session", "--resume", "x"],
                &options[..],
            ]
            .concat();
            assert_eq!(
                taken(&[&fork[..], &["--reply-on-resume"]].concat()),
                Some((None, carried.clone(), true)),
                "{value}"
            );
            // A prompt that waited in the shell follows the Turn to answer.
            for reply in [false, true] {
                let asks: &[&str] = if reply { &["--reply-on-resume"] } else { &[] };
                assert_eq!(
                    taken(&[&fork[..], asks, &["--", "Go on."]].concat()),
                    Some((Some("Go on.".to_owned()), carried.clone(), reply)),
                    "{value}"
                );
            }
            assert_eq!(
                taken(&[&["--resume", id], &options[..]].concat()),
                Some((None, carried, false)),
                "{value}"
            );
        }
    }

    /// Words that neither the service nor a shell that hands its Session over writes are not
    /// taken: a worktree in any form, an option that stays behind, and a Turn to answer after a
    /// prompt or in a Session that goes on.
    #[test]
    fn the_sessions_process_refuses_words_no_launch_of_it_has() {
        let id = "0c12c12c-1111-4222-8333-c12c12c00001";
        let resume = ["--resume", id];
        let fork = ["--session-id", id, "--fork-session", "--resume", "x"];
        let mode = ["--permission-mode", "plan"];
        for launch in [&resume[..], &fork] {
            assert!(hosted(&[launch, &mode].concat(), Some("0c12c12c")).is_some());
            for refused in [
                &["-w"][..],
                &["-w", "c12wt"],
                &["-wc12wt"],
                &["--worktree"],
                &["--worktree", "c12wt"],
                &["--worktree=c12wt"],
                &["--dangerously-skip-permissions"],
                &["--yolo"],
                &["--continue"],
                &["-c"],
                &["--session-id", id],
                &["--name", "n"],
                &["--name=n"],
                &["--permission-mode=plan"],
                &["--model=m"],
            ] {
                for words in [
                    [launch, refused].concat(),
                    [launch, refused, &mode].concat(),
                    [launch, &["--strict-mcp-config"], refused, &mode].concat(),
                    [launch, &["--strict-mcp-config"], &mode, refused].concat(),
                ] {
                    let taken = hosted(&words, Some("0c12c12c"));
                    assert!(taken.is_none(), "{words:?}");
                }
            }
        }
        let new = ["--session-id", id];
        for words in [
            [&resume[..], &mode, &["--reply-on-resume"]].concat(),
            [&new[..], &mode, &["--reply-on-resume"]].concat(),
            [&fork[..], &["Go on.", "--reply-on-resume"]].concat(),
        ] {
            assert!(hosted(&words, Some("0c12c12c")).is_none(), "{words:?}");
        }
    }

    /// The options that name a Session, a worktree, the Model, the mode or this terminal stay
    /// behind, and so does the flag that would outrank the mode the shell has now
    /// (slash-background-120x40.json `expected.job.respawnFlags`); the rest go with a
    /// handed-over Session.
    #[test]
    fn a_handed_over_session_takes_the_launch_options_but_those_of_the_session() {
        let words = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        let launch = words(&[
            "--resume",
            "abc",
            "--add-dir",
            "../a",
            "--model",
            "m",
            "-w",
            "--strict-mcp-config",
            "--session-id",
            "id",
            "--fork-session",
            "--permission-mode",
            "plan",
            "--disallowedTools",
            "Bash",
            "--dangerously-skip-permissions",
            "--yolo",
            "-c",
        ]);
        let kept = [
            "--add-dir",
            "../a",
            "--strict-mcp-config",
            "--disallowedTools",
            "Bash",
        ];
        assert_eq!(carried_flags(&launch), words(&kept));
    }

    /// Every form the shell's parser takes of an option that stays behind is left out: the
    /// Session's process refuses a launch it cannot read as a shell's.
    #[test]
    fn a_handed_over_session_leaves_every_form_of_an_option_behind() {
        let words = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        for form in ["-cw", r"--messaging-socket-path=\\.\pipe\p"] {
            let launch = words(&[form, "--strict-mcp-config"]);
            let arguments: Vec<std::ffi::OsString> = launch.iter().map(Into::into).collect();
            assert!(
                matches!(
                    super::super::parse(&arguments),
                    Ok(Invocation::Interactive { .. })
                ),
                "{form}"
            );
            assert_eq!(carried_flags(&launch), ["--strict-mcp-config"], "{form}");
        }
        // Nor does the reference carry a teammate option (chunk-wj13rxdp.js, `Dxt` and `$Xo`).
        for form in [&["--teammate-mode", "tmux"][..], &["--teammate-mode=tmux"]] {
            let launch = [words(form), words(&["--strict-mcp-config"])].concat();
            assert_eq!(carried_flags(&launch), ["--strict-mcp-config"], "{form:?}");
        }
    }

    /// The value of an option that goes with the Session goes with it whatever it reads like: a
    /// system prompt can be the name of an option that stays behind.
    #[test]
    fn a_handed_over_sessions_option_keeps_its_value_whatever_it_reads_like() {
        let words = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        for value in ["--yolo", "-n=x", "--model=x", "--resume"] {
            let mut launch = words(&["--append-system-prompt", value, "--strict-mcp-config"]);
            assert_eq!(carried_flags(&launch), launch, "{value}");
            launch.extend(words(&["--model", "m"]));
            let kept = carried_flags(&launch);
            assert_eq!(kept, launch[..3], "{value}");
        }
    }

    /// A woken or restarted Session's process continues its conversation: `--resume <id>`, with
    /// the launch's permission mode on a restart, and only as the process its worker started for
    /// that Session.
    #[test]
    fn a_woken_sessions_process_resumes_its_conversation() {
        let id = "0c12c12c-1111-4222-8333-c12c12c00001";
        assert!(matches!(
            hosted(&["--resume", id], Some("0c12c12c")),
            Some(Invocation::Hosted { session_id, prompt: None, resume: true, fork_of: None, options, .. }) if session_id == id && options == SessionOptions::default()
        ));
        assert!(matches!(
            hosted(&["--resume", id, "--permission-mode", "default"], Some("0c12c12c")),
            Some(Invocation::Hosted { resume: true, prompt: None, options, .. })
                if options.mode == Some(crate::domain::permission::Mode::Default)
        ));
        assert!(hosted(&["--resume", id, "-w", "c12wt"], Some("0c12c12c")).is_none());
        // After /clear or /resume the job's Session is in another conversation.
        assert!(hosted(&["--resume", id], Some("deadbeef")).is_some());
        assert!(hosted(&["--resume", id], Some("no job")).is_none());
        assert!(hosted(&["--resume", id], None).is_none());
        assert!(hosted(&["--resume", "0c12c12c"], Some("0c12c12c")).is_none());
        assert!(hosted(&["--resume", id, "Say hello."], Some("0c12c12c")).is_none());
    }

    /// bg-resume.json `argv`: `--bg --resume <value> [prompt]`, `-r` its short name, and
    /// `--fork-session` beside it. Without a value, twice, or with a Session option, it is not
    /// built, and neither is `--fork-session` alone nor an option of a shell only: the launch
    /// names what it does not take.
    #[test]
    fn resume_takes_its_value_and_leaves_the_prompt_the_operand() {
        let resume = |args: &[&str]| match parsed(args) {
            Some(Invocation::Background {
                prompt,
                resume,
                fork,
                ..
            }) => {
                assert_eq!(fork, args.contains(&"--fork-session"), "{args:?}");
                (resume, prompt)
            }
            _ => panic!("{args:?} is no background launch"),
        };
        let taken =
            |value: &str, prompt: Option<&str>| (Some(value.to_owned()), prompt.map(str::to_owned));
        assert_eq!(
            resume(&["--bg", "--resume", "0c12c12c"]),
            taken("0c12c12c", None)
        );
        assert_eq!(
            resume(&["--bg", "-r", "Named one", "Follow-up."]),
            taken("Named one", Some("Follow-up."))
        );
        assert_eq!(
            resume(&["Follow-up.", "--resume", "x", "--bg"]),
            taken("x", Some("Follow-up."))
        );
        assert_eq!(
            resume(&["--bg", "--fork-session", "--resume", "x", "Follow-up."]),
            taken("x", Some("Follow-up."))
        );
        for (args, named) in [
            (&["--bg", "--resume"][..], "--resume"),
            (&["--bg", "--resume", "-w"], "--resume"),
            (&["--bg", "--resume", ""], "--resume"),
            (&["--bg", "--resume="], "--resume"),
            (&["--bg", "--exec", "echo blo"], "--exec"),
            (&["--bg", "--exec=echo blo"], "--exec"),
            (&["--bg", "--resume", "a", "--resume", "b"], "--resume"),
            (&["--bg", "--resume", "a", "-w"], "-w with --resume"),
            (
                &["--bg", "--permission-mode", "plan", "--resume", "a"],
                "--permission-mode with --resume",
            ),
            (
                &["--bg", "--model", "m", "--resume", "a"],
                "--model with --resume",
            ),
            (
                &["--bg", "--fork-session", "Follow-up."],
                "--fork-session without --resume",
            ),
            (&["--bg", "--name", "a b", "c"], "--name"),
            (&["--verbose", "--bg", "a"], "--verbose"),
        ] {
            match parsed(args) {
                Some(Invocation::Background { lacks, .. }) => {
                    assert_eq!(lacks.as_deref(), Some(named), "{args:?}")
                }
                _ => panic!("{args:?} is no background launch"),
            }
        }
    }

    /// bg-resume.json `sessionProcess`: the Session's process of a conversation that goes on with
    /// a prompt and of a copy, and the shell each opens.
    #[test]
    fn the_sessions_process_takes_the_conversation_it_resumes() {
        let id = "0c12c12c-1111-4222-8333-c12c12c00001";
        let taken = |args: &[&str]| match hosted(args, Some("0c12c12c")) {
            Some(Invocation::Hosted {
                session_id,
                prompt,
                resume,
                fork_of,
                ..
            }) if session_id == id => Some((prompt, resume, fork_of)),
            _ => None,
        };
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(
            taken(&["--resume", id, "--", "-x"]),
            Some((some("-x"), true, None))
        );
        let copy = [
            "--session-id",
            id,
            "--fork-session",
            "--resume",
            "Named one",
        ];
        assert_eq!(taken(&copy), Some((None, false, some("Named one"))));
        assert_eq!(
            taken(&[&copy[..], &["Follow-up."]].concat()),
            Some((some("Follow-up."), false, some("Named one")))
        );
        assert_eq!(
            taken(&[&copy[..], &["--", "-x"]].concat()),
            Some((some("-x"), false, some("Named one")))
        );
        assert_eq!(taken(&["--resume", id, "--", "a", "b"]), None);

        let reopen = |resume, fork_of: Option<&str>| match shell(
            id.into(),
            resume,
            fork_of.map(str::to_owned),
            Default::default(),
            &[],
        ) {
            Invocation::Interactive { reopen, .. } => reopen,
            _ => panic!("no shell"),
        };
        use super::super::Reopen;
        assert_eq!(reopen(true, None), Reopen::Resume(id.into()));
        assert_eq!(
            reopen(false, Some("x")),
            Reopen::Fork {
                source: Box::new(Reopen::Resume("x".into())),
                id: Some(id.into()),
            }
        );
    }

    /// `attach` hands its words to the command, which checks them itself.
    #[test]
    fn attach_keeps_its_words() {
        match command(&["attach", "greeting", "extra"]) {
            Some(Ok(Invocation::Attach { words })) => assert_eq!(words, ["greeting", "extra"]),
            _ => panic!("no attach command"),
        }
        assert!(matches!(
            command(&["attach"]),
            Some(Ok(Invocation::Attach { words })) if words.is_empty()
        ));
    }

    fn listing(args: &[&str]) -> Result<(bool, bool, Option<String>), String> {
        match command(args) {
            Some(Ok(Invocation::Agents { json, all, cwd, .. })) => Ok((json, all, cwd)),
            Some(Ok(Invocation::Refused { message, .. })) => Err(message),
            Some(Err(error)) => Err(error.to_string()),
            _ => panic!("{args:?} is no agents command"),
        }
    }

    /// chunk-sk23fbq3.js: `agents` takes its registered options, each value option with its
    /// value or after `=`, and no operand; commander's messages refuse the rest
    /// (agents-cwd-piped.json `negativePaths`, agents-list-piped.json `negativePaths[1]`).
    #[test]
    fn agents_takes_its_options_and_refuses_operands_in_commanders_words() {
        let cwd = |path: &str| Ok((true, false, Some(path.to_owned())));
        assert_eq!(listing(&["agents"]), Ok((false, false, None)));
        assert_eq!(listing(&["agents", "--json"]), Ok((true, false, None)));
        assert_eq!(
            listing(&["agents", "--all", "--json", "--cwd", r"D:\a b"]),
            Ok((true, true, Some(r"D:\a b".into())))
        );
        assert_eq!(listing(&["agents", "--json", "--cwd=.."]), cwd(".."));
        assert_eq!(
            listing(&["agents", "--cwd", "--json"]),
            Ok((false, false, Some("--json".into())))
        );
        assert_eq!(
            listing(&[
                "agents",
                "--json",
                "--model",
                "m",
                "--restricted",
                "--cwd",
                "x"
            ]),
            cwd("x")
        );
        assert_eq!(
            listing(&["agents", "--json", "--cwd"]),
            Err("error: option '--cwd <path>' argument missing".into())
        );
        assert_eq!(
            listing(&["agents", "--json", "--bogus"]),
            Err("error: unknown option '--bogus'".into())
        );
        assert_eq!(
            listing(&["agents", "--bogus", "--cwd"]),
            Err("error: unknown option '--bogus'".into())
        );
        for (args, got) in [
            (&["agents", "extra"][..], 1),
            (&["agents", "a", "--json", "b"], 2),
        ] {
            assert_eq!(
                listing(args),
                Err(format!(
                    "error: too many arguments for 'agents'. Expected 0 arguments but got {got}."
                ))
            );
        }
    }

    /// The view's options are kept in order, each value as a word of its own, and the list's are
    /// not among them.
    #[test]
    fn agents_keeps_the_views_options() {
        let args = [
            "agents",
            "--json",
            "--model=m",
            "--add-dir",
            "a",
            "--cwd",
            "x",
            "--add-dir=--b",
            "--restricted",
            "--all",
            "--cwd=y",
        ];
        match command(&args) {
            Some(Ok(Invocation::Agents { options, .. })) => assert_eq!(
                options,
                [
                    "--model",
                    "m",
                    "--add-dir",
                    "a",
                    "--add-dir",
                    "--b",
                    "--restricted"
                ]
            ),
            _ => panic!("no agents command"),
        }
    }

    /// agent-view-options-120x40.json: the Session the view dispatches, and the one it wakes,
    /// start with the view's options; its effort and inherited mode are its process's own.
    #[test]
    fn a_dispatched_sessions_process_takes_the_views_options() {
        use crate::domain::permission::Mode;
        let id = "0c12c12c-1111-4222-8333-c12c12c00001";
        let taken = |args: &[&str]| match hosted(args, Some("0c12c12c")) {
            Some(Invocation::Hosted {
                session_id,
                prompt,
                resume,
                fork_of,
                options,
                carried,
                reply: false,
            }) => match shell(session_id, resume, fork_of, options, &carried) {
                Invocation::Interactive {
                    model,
                    permissions,
                    reopen,
                    ..
                } => Some((
                    prompt,
                    model,
                    permissions.mode,
                    permissions.inherited,
                    reopen,
                )),
                _ => panic!("no shell"),
            },
            _ => None,
        };
        let prompt = Some("AVO_PROMPT".to_owned());
        let dispatched = [
            "--session-id",
            id,
            "--dispatched",
            "--model",
            "claude-sonnet-4-6",
            "--effort",
            "low",
            "--permission-mode",
            "plan",
            "--",
            "AVO_PROMPT",
        ];
        assert_eq!(
            taken(&dispatched),
            Some((
                prompt.clone(),
                Some("claude-sonnet-4-6".into()),
                Some(Mode::Plan),
                None,
                super::super::Reopen::Named(id.into()),
            ))
        );
        let woken = [
            "--resume",
            id,
            "--dispatched",
            "--inherit-permission-mode",
            "acceptEdits",
        ];
        assert_eq!(
            taken(&woken),
            Some((
                None,
                None,
                None,
                Some(Mode::AcceptEdits),
                super::super::Reopen::Resume(id.into()),
            ))
        );
        // Words the view does not write are not taken, nor an option its shell refuses.
        for refused in [
            &["--continue"][..],
            &["-w", "c12wt"],
            &["--restricted"],
            &["word"],
        ] {
            let launch = [&woken[..], refused].concat();
            assert_eq!(taken(&launch), None, "{refused:?}");
        }
    }

    /// `respawn` hands its words to the command, which checks them itself.
    #[test]
    fn respawn_keeps_its_words() {
        match command(&["respawn", "--all", "extra"]) {
            Some(Ok(Invocation::Respawn { words })) => assert_eq!(words, ["--all", "extra"]),
            _ => panic!("no respawn command"),
        }
        assert!(matches!(
            command(&["respawn"]),
            Some(Ok(Invocation::Respawn { words })) if words.is_empty()
        ));
    }

    /// `stop` and `kill` hand their words to the command, which checks them itself.
    #[test]
    fn stop_and_kill_keep_their_words() {
        for name in ["stop", "kill"] {
            match command(&[name, "0c12", "extra"]) {
                Some(Ok(Invocation::Stop { command, words })) => {
                    assert_eq!(
                        (command, words),
                        (name, vec!["0c12".into(), "extra".into()])
                    );
                }
                _ => panic!("{name} is no stop command"),
            }
            assert!(matches!(
                command(&[name]),
                Some(Ok(Invocation::Stop { words, .. })) if words.is_empty()
            ));
        }
        assert!(command(&["stopped"]).is_none());
    }

    /// chunk-06334fgv.js `It`: the words after the operand, without the debug options and
    /// `--setting-sources` with its value, are ignored with a warning.
    #[test]
    fn the_words_after_the_operand_are_ignored_but_the_debug_options() {
        let words = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        assert_eq!(ignored(&words(&["extra"])), ["extra"]);
        assert_eq!(
            ignored(&words(&[
                "a",
                "--debug",
                "-d2e",
                "--debug=api",
                "--debug-file",
                "log.txt",
                "--setting-sources",
                "user",
                "b"
            ])),
            ["a", "b"]
        );
        assert!(ignored(&[]).is_empty());
    }

    /// chunk-06334fgv.js `pJt`: `padEnd(26)` after the identity substitution.
    #[test]
    fn the_block_pads_each_hint_to_26_columns() {
        assert_eq!(
            block("0c12c12c", false, None),
            "backgrounded · 0c12c12c\n  ryuzi agents              list sessions\n  ryuzi attach 0c12c12c     open in this terminal\n  ryuzi logs 0c12c12c       show recent output\n  ryuzi stop 0c12c12c       stop this session\n"
        );
        assert!(block("0c12c12c", true, None)
            .starts_with("backgrounded · 0c12c12c (idle — send a prompt to start)\n"));
        // A job with a name shows it after its id, before the idle note.
        assert!(block("0c12c12c", true, Some("greeting"))
            .starts_with("backgrounded · 0c12c12c · greeting (idle — send a prompt to start)\n"));
    }
}
