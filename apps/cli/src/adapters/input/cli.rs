//! The root command line: what an argument list asks for, the diagnostics it can earn, and how a
//! query's answer reaches stdout.

pub mod background;
pub mod doctor;
mod help;
mod hidden;
pub mod mcp;
pub mod plugin;
mod suggest;
mod terminal;
mod tmux;
pub mod view_options;

use std::ffi::OsString;
use std::fmt;
use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

use serde_json::{json, Map, Value};

use super::{debug, print, selection};
use crate::adapters::output::{settings, temporary};
use crate::application::chat::{Access, Source};
use crate::application::session;
use crate::domain::permission::{Launch, Mode, Rule};
use crate::domain::teammate;
use crate::identity::{PRODUCT, VERSION};

/// The commit `build.rs` found in the package's git metadata; empty for a build without it.
const BUILD_COMMIT: &str = env!("RYUZI_BUILD_COMMIT");

/// A root request.
pub enum Invocation {
    Mcp(mcp::Command),
    Accounts(Vec<String>),
    Usage(Vec<String>),
    Combo(Vec<String>),
    /// The version line, followed with `verbose` by the build commit line.
    Version {
        verbose: bool,
    },
    Help,
    /// The interactive shell, its commands, the Model the option names, the Session it opens
    /// and the plugin folders it loads.
    Interactive {
        slash_commands: bool,
        model: Option<String>,
        fallback: Option<String>,
        /// Permission mode, rules and bypass options.
        permissions: Launch,
        system: SystemPrompt,
        reopen: Reopen,
        plugin_dirs: Vec<String>,
        mcp_config: Option<String>,
        strict_mcp_config: bool,
        /// A `--settings` file or inline JSON object that sets only the spinner's settings,
        /// which the shell reads as the `--settings` source of those settings.
        spinner_settings: Option<String>,
        /// The text of `--prefill`, the draft at launch.
        prefill: Option<String>,
        worktree: Option<Option<String>>,
        agents: AgentOptions,
        /// The pipe `--messaging-socket-path` names for the Session's inbox.
        messaging: Option<String>,
        teammate: Box<TeammateOptions>,
    },
    /// One prompt, answered on stdout in a Session.
    Print(PrintOptions),
    /// The root's prompt operand without `-p`, which the reference runs as print mode when
    /// stdout is not on a terminal. Only `help` with an optional second word is answered yet
    /// (fixtures/cli/help-command.json).
    RootPrompt(PrintOptions),
    /// A start-up check of an option failed, of one hidden from help or of print mode's input
    /// format: `message` on stderr, nothing on stdout, and `status`. With `set_up`, the comparator
    /// checks after start-up has set up its temporary directory.
    Refused {
        message: String,
        status: u8,
        set_up: bool,
    },
    /// A check of an interactive launch's options failed: `message` on stderr and status 1, once
    /// the console is named, as the comparator names its own before its checks. Only a launch
    /// with stdin and stdout on a terminal is refused so: with stdout piped the comparator runs
    /// the launch as print mode (fixtures/cli/hidden-options.json, `nonInteractive`), which a
    /// launch without `-p` does not do yet.
    ShellRefused {
        message: String,
    },
    /// `--verbose` alone, which the reference runs as print mode when stdout is not on a
    /// terminal. Only that run's empty input is answered yet.
    NonInteractive,
    /// `--remote` alone, which needs stdout on a terminal.
    Cloud,
    /// `--rc` alone, which needs stdout on a terminal or a trusted Workspace.
    RemoteControl,
    /// `--pool` with a self-hosted environment ID and the prompt argument, if there is one: with
    /// a prompt, from the argument or stdin, a hosted-service use (ADR 0022).
    Environment {
        prompt: Option<String>,
    },
    /// `auth status`: each Provider's access, as JSON or, with `text`, as lines.
    AuthStatus {
        text: bool,
    },
    /// `auth logout`: of the Provider `provider` names, or of the active one (ADR 0035), answered
    /// as text or, with `json`, as JSON.
    AuthLogout {
        provider: Option<String>,
        json: bool,
    },
    /// `plugin marketplace add`, `list`, `update` or `remove`.
    Marketplace(plugin::marketplace::Form),
    /// `plugin uninstall`, `prune` or `restore-set-aside`.
    PluginRemoval(plugin::removal::Removal),
    /// `plugin install`.
    PluginInstall(plugin::install::Form),
    /// `install`: this build is fetched and replaced by hand, with no installer.
    Install,
    /// `update` or `upgrade`: this build is fetched and replaced by hand, with no updater.
    Update,
    /// `doctor`: a short fixed diagnosis that discloses no data.
    Doctor,
    /// `--bg [prompt]`: a new Session handed to the background service, with `session_id` when a
    /// `--session-id` was given and is ignored (ADR 0089), and the Session options it starts
    /// with, as given; or with `--resume <value>`, the conversation it takes, which `fork`
    /// (`--fork-session`) asks to copy. `lacks` names what it asks for and Ryuzi does not take,
    /// and `misread` holds the prompts its options took as values when it has none.
    Background {
        /// `--bg` or `--background`, as the launch wrote it.
        spelled: &'static str,
        /// The launch has `--print` too, which conflicts with it.
        print: bool,
        prompt: Option<String>,
        session_id: bool,
        options: Vec<String>,
        resume: Option<String>,
        fork: bool,
        lacks: Option<String>,
        misread: Vec<background::Misread>,
    },
    /// `daemon run`: the profile's background service (ADR 0089).
    Service {
        origin: String,
        spawned_by: String,
    },
    /// `--bg-pty-host`: the worker of one background Session, with its terminal pipe, the size of
    /// its pseudo-console and the Session's command.
    Worker {
        pipe: String,
        columns: u16,
        rows: u16,
        session: Vec<String>,
    },
    /// `--session-id <id> [options] [--] [prompt]` started by a background Session's worker: the
    /// shell of that Session with its Session options, which submits `prompt` at once (ADR 0089);
    /// or `--resume <id>`, the shell of a stopped Session woken with its conversation and no
    /// prompt (`resume`).
    Hosted {
        session_id: String,
        prompt: Option<String>,
        resume: bool,
        /// The conversation a background copy takes (`--fork-session --resume <value>`).
        fork_of: Option<String>,
        options: crate::domain::background::SessionOptions,
        /// The launch options of the shell that handed the Session over, when it did.
        carried: Vec<String>,
        /// Whether the Session answers the Turn that shell left unanswered.
        reply: bool,
    },
    /// `agents --help`.
    AgentsHelp,
    /// `agents`: with `json` the profile's Sessions as a JSON array, the stopped ones too with
    /// `all`, only those under `cwd` when given. `options` are those of the view and the Sessions
    /// it dispatches, each value as the word after its option.
    Agents {
        json: bool,
        all: bool,
        cwd: Option<String>,
        options: Vec<String>,
    },
    /// `respawn`, with the words that follow it.
    Respawn {
        words: Vec<String>,
    },
    /// `stop` or its alias `kill`, with the words that follow it.
    Stop {
        command: &'static str,
        words: Vec<String>,
    },
    /// `attach`, with the words that follow it.
    Attach {
        words: Vec<String>,
    },
    /// `logs`, with the words that follow it.
    Logs {
        words: Vec<String>,
    },
    /// `rm`, with the words that follow it.
    Rm {
        words: Vec<String>,
    },
    /// `--tmux` with `--worktree` on Windows, refused after the Workspace trust check.
    TmuxWorktree,
    /// Not implemented yet; it must not report success.
    Unsupported,
}

/// `--remote` alone with stdout not on a terminal.
pub const CLOUD_NEEDS_TERMINAL: &str = hidden::CLOUD_NEEDS_TERMINAL;
/// `--rc` alone with stdout not on a terminal, in a Workspace no trust record trusts.
pub const REMOTE_CONTROL_UNTRUSTED: &str = hidden::REMOTE_CONTROL_UNTRUSTED;

#[derive(Default)]
pub struct TurnOptions {
    pub mcp_config: Option<String>,
    pub strict_mcp_config: bool,
    pub max_turns: Option<usize>,
    pub max_budget: Option<crate::application::pricing::Usd>,
    pub combo_targets: Vec<crate::application::combo::Target>,
    pub fallback: Option<String>,
    pub effort: Option<String>,
    pub betas: Option<String>,
    /// The schema of `--json-schema`, which StructuredOutput's input must satisfy.
    pub json_schema: Option<Value>,
}

/// What `-p` was given besides stdin.
pub struct PrintOptions {
    pub slash_commands: bool,
    pub limits: Box<TurnOptions>,
    pub account: Option<String>,
    /// The prompt argument, if there is one.
    pub prompt: Option<String>,
    /// The `--model` value, if there is one.
    pub model: Option<String>,
    pub output: OutputFormat,
    /// Whether the prompts are user records on stdin (`--input-format stream-json`).
    pub records: bool,
    pub include_hook_events: bool,
    /// `--replay-user-messages`: each Turn begun from user records writes its user record.
    pub replay: bool,
    /// `--include-partial-messages`: a stream_event record for each event of a reply's stream.
    pub include_partial_messages: bool,
    /// `--forward-subagent-text`: stream-json writes a foreground sub-agent's text and thinking
    /// blocks as records with parent_tool_use_id.
    pub forward_subagent_text: bool,
    pub verbose: bool,
    /// `--dangerously-skip-permissions` (`--yolo`), `--permission-mode`, `--allowedTools` and
    /// `--disallowedTools`, and the `--add-dir` directories, as given.
    pub permissions: Launch,
    /// The system prompt options, their files not read yet.
    pub system: SystemPrompt,
    /// `-c`, `--resume <value>`, `--resume` without a value, or `--session-id <id>`.
    pub reopen: Reopen,
    /// Whether the Session is written to its journal: false with `--no-session-persistence`.
    pub persist: bool,
    /// `-n`, `--name`: the title the Session is given.
    pub name: Option<String>,
    /// The `--plugin-dir` folders, as given.
    pub plugin_dirs: Vec<String>,
    /// `-d`/`--debug [filter]`, `--debug-file <path>` and `-d2e`/`--debug-to-stderr`.
    pub debug: Box<debug::Options>,
    /// `-w`, `--worktree [name]`: the Session works in a new git worktree, named or not.
    pub worktree: Option<Option<String>>,
    pub agents: AgentOptions,
    pub teammate: Box<TeammateOptions>,
}

/// The teammate options the comparator hides from help, as given, the last of each counting:
/// where a teammate runs, and who a teammate launched alone is. `--lead-verify-key` is taken
/// and not kept: it serves the handshake with a lead, which is not here.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct TeammateOptions {
    pub mode: Option<teammate::Mode>,
    pub agent_id: Option<String>,
    pub agent_name: Option<String>,
    pub team_name: Option<String>,
    pub color: Option<String>,
    pub agent_type: Option<String>,
}

/// `--agents` and `--agent`, as given: the definitions' JSON or the path of a file that holds
/// them, and the agent the main conversation runs as.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgentOptions {
    pub definitions: Option<String>,
    pub agent: Option<String>,
}

/// Takes the value of `--agents` or `--agent`, the option `word`, into `agents`: false when it
/// has none.
fn agent_option<'a>(
    word: &str,
    words: &mut impl Iterator<Item = &'a str>,
    agents: &mut AgentOptions,
) -> bool {
    let Some(value) = words.next().filter(|value| !value.is_empty()) else {
        return false;
    };
    let slot = match word {
        "--agents" => &mut agents.definitions,
        _ => &mut agents.agent,
    };
    *slot = Some(value.to_owned());
    true
}

/// What the system prompt options give (fixtures/context/system-prompt-options-print.json): the
/// replacing text and file, and the appended text and file, each as given.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemPrompt {
    pub replace: Option<String>,
    pub replace_file: Option<String>,
    pub append: Option<String>,
    pub append_file: Option<String>,
}

pub use crate::application::session::Reopen;

/// A `--session-id` value that is not a UUID (fixtures/sessions/print-session-id.json).
const INVALID_SESSION_ID: &str = "Error: Invalid session ID. Must be a valid UUID.";
/// `--session-id` with `-c` or `--resume`, which needs `--fork-session`.
const SESSION_ID_NEEDS_FORK: &str =
    "Error: --session-id with --continue or --resume also needs --fork-session.";
/// `--no-session-persistence` outside print mode
/// (fixtures/sessions/interactive-forks-and-ids-120x40.json, launch 6).
const PERSISTENCE_NEEDS_PRINT: &str = "Error: --no-session-persistence only works with --print.";

/// A start-up refusal of `message` with status 1, before anything is set up.
fn refused(message: &str) -> Result<Invocation, UsageError> {
    Ok(Invocation::Refused {
        message: message.to_owned(),
        status: 1,
        set_up: false,
    })
}

/// The refusal of an interactive launch's options with `message`.
fn shell_refused(message: &str) -> Result<Invocation, UsageError> {
    Ok(Invocation::ShellRefused {
        message: message.to_owned(),
    })
}

/// The `--permission-mode` choices help and the parser error list (ADR 0025: no `auto`).
/// `default` is accepted as well, as the comparator accepts it.
const PERMISSION_MODES: &[&str] = &[
    "acceptEdits",
    "bypassPermissions",
    "manual",
    "dontAsk",
    "plan",
];
const PERMISSION_MODE: &str = "--permission-mode <mode>";
const ALLOWED_TOOLS: &str = "--allowedTools, --allowed-tools <tools...>";
const DISALLOWED_TOOLS: &str = "--disallowedTools, --disallowed-tools <tools...>";
const ADD_DIR: &str = "--add-dir <directories...>";
const SYSTEM_PROMPT: &str = "--system-prompt <prompt>";
const SYSTEM_PROMPT_FILE: &str = "--system-prompt-file <file>";
const APPEND_SYSTEM_PROMPT: &str = "--append-system-prompt <prompt>";
const APPEND_SYSTEM_PROMPT_FILE: &str = "--append-system-prompt-file <file>";

const SYSTEM_PROMPT_OPTIONS: [&str; 4] = [
    "--system-prompt",
    "--system-prompt-file",
    "--append-system-prompt",
    "--append-system-prompt-file",
];

/// Each system prompt option takes one value; the last one given counts.
fn system_prompt_option<'a>(
    option: &str,
    words: &mut impl Iterator<Item = &'a str>,
    system: &mut SystemPrompt,
) -> Result<(), UsageError> {
    let (slot, signature) = match option {
        "--system-prompt" => (&mut system.replace, SYSTEM_PROMPT),
        "--system-prompt-file" => (&mut system.replace_file, SYSTEM_PROMPT_FILE),
        "--append-system-prompt" => (&mut system.append, APPEND_SYSTEM_PROMPT),
        "--append-system-prompt-file" => (&mut system.append_file, APPEND_SYSTEM_PROMPT_FILE),
        _ => unreachable!("not a system prompt option"),
    };
    let value = words.next().ok_or(UsageError::MissingValue(signature))?;
    *slot = Some(value.to_owned());
    Ok(())
}

/// The mode a `--permission-mode` value names, or the parser error for it.
fn permission_mode(value: &str) -> Result<Mode, UsageError> {
    match value {
        "auto" => None,
        value => Mode::parse(value),
    }
    .ok_or_else(|| UsageError::InvalidChoice {
        option: PERMISSION_MODE,
        value: value.to_owned(),
        choices: PERMISSION_MODES,
    })
}

/// How the reply reaches stdout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    /// The reply's text and LF.
    Text,
    /// One compact JSON result object and LF.
    Json,
    /// Records, one compact JSON object per line, which print mode refuses without `--verbose`.
    StreamJson,
}

/// The values `--output-format` accepts.
const OUTPUT_FORMATS: &[&str] = &["text", "json", "stream-json"];
/// The values `--input-format` accepts.
const INPUT_FORMATS: &[&str] = &["text", "stream-json"];

/// A rejected command line. Its display is the diagnostic written to stderr, without the final
/// LF.
pub enum UsageError {
    /// A required option value is absent; holds the option signature shown in help.
    MissingValue(&'static str),
    /// An option value outside the option's choices.
    InvalidChoice {
        option: &'static str,
        value: String,
        choices: &'static [&'static str],
    },
    /// An option help does not list, with the listed options closest to its spelling.
    UnknownOption {
        option: String,
        suggestions: Vec<&'static str>,
    },
}

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingValue(option) => write!(f, "error: option '{option}' argument missing"),
            Self::InvalidChoice {
                option,
                value,
                choices,
            } => write!(
                f,
                "error: option '{option}' argument '{value}' is invalid. Allowed choices are {}.",
                choices.join(", ")
            ),
            Self::UnknownOption {
                option,
                suggestions,
            } => {
                write!(f, "error: unknown option '{option}'")?;
                match suggestions.as_slice() {
                    [] => Ok(()),
                    [one] => write!(f, "\n(Did you mean {one}?)"),
                    several => write!(f, "\n(Did you mean one of {}?)", several.join(", ")),
                }
            }
        }
    }
}

/// Classifies the arguments that follow the executable name.
pub fn parse(args: &[OsString]) -> Result<Invocation, UsageError> {
    // A NUL cannot occur in argv. Mark a non-Unicode operand so we can tell whether it
    // was the print prompt, even if a file path would have the same lossy spelling.
    let mut invalid = None;
    let mut words = Vec::with_capacity(args.len());
    for arg in args {
        match arg.to_str() {
            Some(word) => words.push(word),
            None if invalid.is_none() && !arg.as_encoded_bytes().starts_with(b"-") => {
                invalid = Some(arg);
                words.push("\0");
            }
            None => return Ok(Invocation::Unsupported),
        }
    }
    match (invalid, parse_words(&words)) {
        (None, result) => result,
        (Some(arg), Ok(Invocation::Print(mut options)))
            if options.prompt.as_deref() == Some("\0") =>
        {
            // Each unpaired surrogate becomes U+FFFD (fixtures/print/non-utf8-input.json).
            options.prompt = Some(arg.to_string_lossy().into_owned());
            Ok(Invocation::Print(options))
        }
        _ => Ok(Invocation::Unsupported),
    }
}

fn parse_words(args: &[&str]) -> Result<Invocation, UsageError> {
    // The service and its workers write these words whole, so they are read as they stand.
    if let Some(role) = background::role(args) {
        return Ok(role);
    }
    let words = split_combined(args.iter().map(|word| (*word).to_owned()).collect());
    let args: Vec<&str> = words.iter().map(String::as_str).collect();
    let args = without(SCREEN_READER, &args);
    if let Some(launch) = tmux::parse(&args) {
        return launch;
    }
    let Some((rest, level)) = hidden::proactivity(&args)? else {
        return parse_teammate(&args);
    };
    let mut invocation = parse_teammate(&rest)?;
    match &mut invocation {
        Invocation::Interactive { permissions, .. } => permissions.proactivity = Some(level),
        Invocation::Print(print) => print.permissions.proactivity = Some(level),
        // These answer the same with the option.
        Invocation::Version { .. }
        | Invocation::Help
        | Invocation::Refused { .. }
        | Invocation::ShellRefused { .. } => {}
        // Any other launch with it is parsed as before.
        _ => return parse_teammate(&args),
    }
    Ok(invocation)
}

/// [`parse_words`] once the screen reader and proactivity options are taken out.
fn parse_teammate(args: &[&str]) -> Result<Invocation, UsageError> {
    let Some((rest, options)) = hidden::teammate(args)? else {
        return parse_messaging(args);
    };
    let mut invocation = parse_messaging(&rest)?;
    match &mut invocation {
        Invocation::Interactive { teammate, .. } => **teammate = options,
        Invocation::Print(print) => *print.teammate = options,
        // These answer the same with the options.
        Invocation::Version { .. }
        | Invocation::Help
        | Invocation::Refused { .. }
        | Invocation::ShellRefused { .. } => {}
        // Any other launch with them is parsed as before.
        _ => return parse_messaging(args),
    }
    Ok(invocation)
}

/// [`parse_words`] once the screen reader, proactivity and teammate options are taken out.
fn parse_messaging(args: &[&str]) -> Result<Invocation, UsageError> {
    // `--messaging-socket-path <path>` names the inbox of an interactive launch; any other use
    // parses as before (chunk-ht86dyvc.js).
    if let Some((rest, path)) = hidden::messaging(args) {
        let mut invocation = parse_prefilled(&rest);
        if let Ok(Invocation::Interactive { messaging, .. }) = &mut invocation {
            *messaging = Some(path);
            return invocation;
        }
    }
    parse_prefilled(args)
}

/// [`parse_words`] once the messaging option is taken out.
fn parse_prefilled(args: &[&str]) -> Result<Invocation, UsageError> {
    let Some((rest, text)) = hidden::prefill(args) else {
        return parse_split(args);
    };
    let mut invocation = parse_split(&rest)?;
    if let Invocation::Interactive { prefill, .. } = &mut invocation {
        *prefill = text;
    }
    Ok(invocation)
}

/// [`parse_words`] once combined flags are split and the prefill options taken out. The launch
/// has read `--safe-mode` itself ([`safe_mode`]).
fn parse_split(args: &[&str]) -> Result<Invocation, UsageError> {
    let args = &without(SAFE_MODE, args)[..];
    let version = |verbose| Ok(Invocation::Version { verbose });
    let shell = |reopen, model| {
        Ok(Invocation::Interactive {
            slash_commands: true,
            model,
            fallback: None,
            permissions: Launch::default(),
            system: SystemPrompt::default(),
            reopen,
            plugin_dirs: Vec::new(),
            mcp_config: None,
            strict_mcp_config: false,
            spinner_settings: None,
            prefill: None,
            worktree: None,
            agents: AgentOptions::default(),
            messaging: None,
            teammate: Box::default(),
        })
    };
    match Some(args) {
        Some(args) if let Some(launch) = background::parse(args) => launch,
        Some(args) if let Some(command) = background::command(args) => command,
        Some(["mcp", "serve"]) => Ok(Invocation::Mcp(mcp::Command::Serve)),
        Some(["mcp", command @ ("add" | "remove"), rest @ ..]) => mcp::parse(command, rest),
        Some(["--resume" | "-r"]) => shell(Reopen::Pick, None),
        Some(args) if let Some((reopen, model)) = interactive_session(args) => shell(reopen, model),
        Some(["--disable-slash-commands"]) => Ok(Invocation::Interactive {
            slash_commands: false,
            model: None,
            fallback: None,
            permissions: Launch::default(),
            system: SystemPrompt::default(),
            reopen: Reopen::New,
            plugin_dirs: Vec::new(),
            mcp_config: None,
            strict_mcp_config: false,
            spinner_settings: None,
            prefill: None,
            worktree: None,
            agents: AgentOptions::default(),
            messaging: None,
            teammate: Box::default(),
        }),
        Some(args) if let Some(plugin_dirs) = plugin::dirs_only(args) => {
            Ok(Invocation::Interactive {
                slash_commands: true,
                model: None,
                fallback: None,
                permissions: Launch::default(),
                system: SystemPrompt::default(),
                reopen: Reopen::New,
                plugin_dirs,
                mcp_config: None,
                strict_mcp_config: false,
                spinner_settings: None,
                prefill: None,
                worktree: None,
                agents: AgentOptions::default(),
                messaging: None,
                teammate: Box::default(),
            })
        }
        Some(["--no-session-persistence"]) => shell_refused(PERSISTENCE_NEEDS_PRINT),
        Some(args) if let Some(reopen) = interactive_named_or_fork(args) => match reopen {
            Ok(reopen) => shell(reopen, None),
            Err(message) => shell_refused(message),
        },
        Some(args) if let Some(launch) = interactive_launch(args) => launch,
        Some(["--version" | "-v" | "-V"]) => version(false),
        // Only a version flag followed by --verbose adds the commit; the reverse order does not.
        Some(["--version" | "-v" | "-V", "--verbose"]) => version(true),
        // The version query wins over help in either order and over the operands around it.
        Some(args) if parses_version(args) => version(false),
        Some(["--help" | "-h"]) => Ok(Invocation::Help),
        // The root has a prompt action, so the parser adds no `help [command]`: `help` is the
        // prompt and a second word, even a command's name, is dropped (fixtures/cli/
        // help-command.json).
        Some(["help"] | ["help", _]) if !args[1..].iter().any(|word| word.starts_with('-')) => {
            help_prompt()
        }
        // The root fast paths answer before the debug log starts (fixtures/print/
        // debug-to-stderr.json, the root queries).
        Some(["--debug-to-stderr" | "-d2e", "--version"]) => version(false),
        Some(["--debug-to-stderr" | "-d2e", "--help"]) => Ok(Invocation::Help),
        Some(["install", rest @ ..]) if !matches!(rest, ["--help" | "-h"]) => {
            Ok(Invocation::Install)
        }
        Some(["update" | "upgrade", rest @ ..]) if !matches!(rest, ["--help" | "-h"]) => {
            Ok(Invocation::Update)
        }
        Some(["doctor"]) => Ok(Invocation::Doctor),
        Some(["combo", rest @ ..]) => Ok(Invocation::Combo(
            rest.iter().map(|arg| arg.to_string()).collect(),
        )),
        // Ryuzi's own command for subscription usage and reset credits.
        Some(["usage", rest @ ..]) => Ok(Invocation::Usage(
            rest.iter().map(|arg| arg.to_string()).collect(),
        )),
        Some(["auth", "status"] | ["auth", "status", "--json"]) => {
            Ok(Invocation::AuthStatus { text: false })
        }
        Some(["auth", "status", "--text"]) => Ok(Invocation::AuthStatus { text: true }),
        Some(
            ["auth", words
            @ ("login" | "use" | "rename" | "move" | "accounts" | "setup" | "models" | "test"), rest @ ..],
        ) => Ok(Invocation::Accounts(
            std::iter::once(*words)
                .chain(rest.iter().copied())
                .map(str::to_owned)
                .collect(),
        )),
        Some(["auth", "logout", p, "--account", label]) => Ok(Invocation::Accounts(vec![
            "logout".into(),
            p.to_string(),
            "--account".into(),
            label.to_string(),
        ])),
        Some(["auth", "logout", rest @ ..]) => Ok(auth_logout(rest)),
        Some(["plugin" | "plugins", rest @ ..]) => plugin::parse(rest),
        // Help is looked for among the unknown arguments before any of them is reported.
        Some([option, "--help"]) if is_unknown_option(option) => Ok(Invocation::Help),
        // `mcp` parses its own options, of which only help is listed.
        Some(["mcp", option])
            if option.len() > 1
                && option.starts_with('-')
                && !matches!(*option, "--" | "-h" | "--help") =>
        {
            Err(UsageError::UnknownOption {
                option: option.to_string(),
                suggestions: suggest::closest(option, ["--help"]),
            })
        }
        Some(["--model"]) => Err(UsageError::MissingValue(help::MODEL)),
        Some(["--output-format"]) => Err(UsageError::MissingValue(help::OUTPUT_FORMAT)),
        Some([format]) if format.starts_with(OUTPUT_FORMAT_EQUALS) => invalid_choice(
            help::OUTPUT_FORMAT,
            OUTPUT_FORMATS,
            &format[OUTPUT_FORMAT_EQUALS.len()..],
        ),
        Some([format]) if format.starts_with(INPUT_FORMAT_EQUALS) => invalid_choice(
            help::INPUT_FORMAT,
            INPUT_FORMATS,
            &format[INPUT_FORMAT_EQUALS.len()..],
        ),
        Some(args) if args.iter().any(|arg| matches!(*arg, "-p" | "--print")) => print(args),
        Some(args) if let Some(web) = interactive_with_web_grants(args) => web,
        // Only the first unknown option is reported; operands are not mentioned.
        Some(args) if let Some(option) = first_unknown(args) => Err(unknown_option(option)),
        // With stdout piped the reference runs this as print mode (fixtures/cli/
        // combined-short-and-verbose-forms.json).
        Some(["--verbose"]) => Ok(Invocation::NonInteractive),
        Some(args @ ["--sdk-url", _, "--sdk-url", ..]) if let Some(urls) = only_sdk_urls(args) => {
            Ok(hidden::sdk_urls(&urls))
        }
        Some([option, rest @ ..]) => match hidden::signature(option) {
            Some(signature) => hidden::parse(option, signature, rest),
            None => Ok(Invocation::Unsupported),
        },
        _ => Ok(Invocation::Unsupported),
    }
}

/// `--output-format` spelled with its value in the same argument.
const OUTPUT_FORMAT_EQUALS: &str = "--output-format=";
/// `--input-format` spelled with its value in the same argument.
const INPUT_FORMAT_EQUALS: &str = "--input-format=";

/// The short flags that take no value and so start a combined word, such as `-pc`.
const COMBINED_FLAGS: [&str; 3] = ["-c", "-p", "-v"];

/// `words` with each combined word split as the reference's parser splits it: a word whose
/// first letter is a flag that takes no value is that flag, then a word of the letters after it,
/// split again (`-pc` is `-p -c`, `-vx` is `-v -x`). A word that names an option stays whole,
/// and so do the value an option requires and every word after `--`.
fn split_combined(words: Vec<String>) -> Vec<String> {
    // A command parses its own arguments. Even a Combo name can look like a flag.
    if words
        .first()
        .is_some_and(|word| hidden::may_name_command(word))
    {
        return words;
    }
    let mut split = Vec::with_capacity(words.len());
    let mut words = words.into_iter();
    while let Some(mut word) = words.next() {
        if hidden::needs_value(&word) {
            split.push(word);
            split.extend(words.next());
            continue;
        }
        if word == "--" {
            split.push(word);
            split.extend(words);
            break;
        }
        while word.len() > 2
            && !is_option(&word)
            && COMBINED_FLAGS.iter().any(|flag| word.starts_with(flag))
        {
            let rest = format!("-{}", &word[2..]);
            word.truncate(2);
            split.push(std::mem::replace(&mut word, rest));
        }
        split.push(word);
    }
    split
}

/// Whether the parser reaches a version option, which prints as soon as it is parsed: only
/// operands that name no command, help, `--verbose` and unknown options come before it.
fn parses_version(args: &[&str]) -> bool {
    for arg in args {
        match *arg {
            "--version" | "-v" => return true,
            "--help" | "-h" | "--verbose" => {}
            operand if !operand.starts_with('-') && !hidden::may_name_command(operand) => {}
            option if is_unknown_option(option) => {}
            _ => return false,
        }
    }
    false
}

/// The first unknown option of a line that holds only unknown options, `--verbose` and
/// operands, where an operand before the first unknown option names no command.
fn first_unknown<'a>(args: &[&'a str]) -> Option<&'a str> {
    let mut first = None;
    for arg in args {
        match *arg {
            "--verbose" => {}
            option if is_unknown_option(option) => {
                first.get_or_insert(option);
            }
            operand
                if !operand.starts_with('-')
                    && (first.is_some() || !hidden::may_name_command(operand)) => {}
            _ => return None,
        }
    }
    first
}

/// The values of a line that is only `--sdk-url <url>` pairs.
fn only_sdk_urls<'a>(args: &[&'a str]) -> Option<Vec<&'a str>> {
    args.len()
        .is_multiple_of(2)
        .then(|| args.chunks(2))?
        .map(|pair| match pair {
            ["--sdk-url", url] => Some(*url),
            _ => None,
        })
        .collect()
}

/// The diagnostic for the unknown option `option`, with the listed options closest to its
/// spelling.
fn unknown_option(option: &str) -> UsageError {
    UsageError::UnknownOption {
        option: option.to_owned(),
        suggestions: suggest::closest(option, help::suggestion_candidates()),
    }
}

/// `--input-format stream-json` without `--output-format stream-json`, refused at start-up.
const STREAM_JSON_INPUT: &str =
    "Error: --input-format=stream-json requires output-format=stream-json.";
/// `--replay-user-messages` without both stream-json formats, refused at start-up
/// (fixtures/print/replay-user-messages.json, prompt-text).
const REPLAY_NEEDS_STREAM_JSON: &str = "Error: --replay-user-messages requires both \
                                        --input-format=stream-json and --output-format=stream-json.";
/// `--include-partial-messages` with another output format, refused at start-up after the
/// input-format check (fixtures/print/partial-messages-outside-stream-json.json).
const PARTIAL_MESSAGES_NEED_STREAM_JSON: &str =
    "Error: --include-partial-messages requires --print and --output-format=stream-json.";

/// A fresh or reopened Session, with an optional Model before or after the Session option.
fn interactive_session(args: &[&str]) -> Option<(Reopen, Option<String>)> {
    let (rest, model) = match args {
        ["--model", value, rest @ ..] | [rest @ .., "--model", value]
            if !value.is_empty() && !value.starts_with('-') =>
        {
            (rest, Some(value.to_string()))
        }
        _ => (args, None),
    };
    let reopen = match rest {
        [] => Reopen::New,
        ["--continue" | "-c"] => Reopen::Continue,
        ["--resume" | "-r", id] if !id.is_empty() && !id.starts_with('-') => {
            Reopen::Resume(id.to_string())
        }
        _ => return None,
    };
    Some((reopen, model))
}

fn fork_session(source: Reopen, id: Option<&str>) -> Reopen {
    Reopen::Fork {
        source: Box::new(source),
        id: id.map(str::to_owned),
    }
}

/// A shell launch with an explicit Session ID or `--fork-session`. A fork without a source
/// leaves the ordinary fresh launch or explicitly chosen ID in effect.
fn interactive_named_or_fork(args: &[&str]) -> Option<Result<Reopen, &'static str>> {
    if let ["--session-id", id] = args {
        if id.starts_with('-') {
            return None;
        }
        // The comparator validates the ID in every mode (chunk-8wnzpmd9.js, static reading).
        return Some(if session::is_uuid(id) {
            Ok(Reopen::Named(id.to_string()))
        } else {
            Err(INVALID_SESSION_ID)
        });
    }
    if !args.contains(&"--fork-session") {
        return None;
    }
    let mut fork = false;
    let mut source = None;
    let mut id = None;
    let mut words = args.iter().copied();
    while let Some(word) = words.next() {
        match word {
            "--fork-session" if !fork => fork = true,
            "--continue" | "-c" if source.is_none() => source = Some(Reopen::Continue),
            "--resume" | "-r" if source.is_none() => {
                let value = words
                    .next()
                    .filter(|v| !v.is_empty() && !v.starts_with('-'))?;
                source = Some(Reopen::Resume(value.into()));
            }
            "--session-id" if id.is_none() => {
                id = Some(words.next().filter(|v| !v.starts_with('-'))?)
            }
            _ => return None,
        }
    }
    if id.is_some_and(|id| !session::is_uuid(id)) {
        return Some(Err(INVALID_SESSION_ID));
    }
    Some(Ok(match (source, id) {
        (Some(source), id) => fork_session(source, id),
        (None, Some(id)) => Reopen::Named(id.into()),
        (None, None) => Reopen::New,
    }))
}

/// How many values an option of the shell's command line takes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Values {
    None,
    One,
    /// The next word unless it is an option.
    Optional,
    /// Every following word that is not an option.
    Many,
}

/// The options a shell launch accepts, for [`resume_flags`]: each option's spellings, the values
/// it takes, and whether the resume command repeats it. The Session options are left out, as
/// the comparator leaves them out (chunk-z762jbtw.js, static reading).
const SHELL_OPTIONS: &[(&[&str], Values, bool)] = &[
    (&["--disable-slash-commands"], Values::None, true),
    (&["--plugin-dir"], Values::One, true),
    (&["--permission-mode"], Values::One, true),
    (
        &["--dangerously-skip-permissions", "--yolo"],
        Values::None,
        true,
    ),
    (
        &["--allow-dangerously-skip-permissions"],
        Values::None,
        true,
    ),
    (&["--model"], Values::One, true),
    (&["--add-dir"], Values::Many, true),
    (&["--allowedTools", "--allowed-tools"], Values::Many, true),
    (
        &["--disallowedTools", "--disallowed-tools"],
        Values::Many,
        true,
    ),
    (&["-c", "--continue"], Values::None, false),
    (&["-r", "--resume"], Values::Optional, false),
    (&["--session-id"], Values::One, false),
    (&["--fork-session"], Values::None, false),
    (&[SCREEN_READER], Values::None, true),
    (&[SAFE_MODE], Values::None, true),
    (&[TEAMMATE_MODE], Values::One, true),
    (&[hidden::PROACTIVITY], Values::One, true),
];

/// The option that names where teammates run.
const TEAMMATE_MODE: &str = "--teammate-mode";

/// The screen-reader option, which the reference reads wherever it stands in its own arguments
/// (chunk-74vjqhew.js, `zk("--ax-screen-reader")`).
const SCREEN_READER: &str = "--ax-screen-reader";

/// Whether a launch with `args` asks for the screen-reader mode: `--ax-screen-reader` before any
/// `--`, in a launch that does not start with a command word.
pub fn screen_reader(args: &[OsString]) -> bool {
    let words: Vec<&str> = args.iter().filter_map(|arg| arg.to_str()).collect();
    without(SCREEN_READER, &words).len() < words.len()
}

/// The option that starts a launch without customizations, read wherever it stands before any
/// `--` (fixtures/settings/safe-mode-print.json, after-dashes).
pub use crate::domain::background::SAFE_MODE;

/// Whether a launch with `args` gives `--safe-mode`. The words a background Session's process
/// starts with are its launch's, and are read alike.
pub fn safe_mode(args: &[OsString]) -> bool {
    let words: Vec<&str> = args.iter().filter_map(|arg| arg.to_str()).collect();
    without(SAFE_MODE, &words).len() < words.len()
}

/// `args` without the option `flag`, which a launch that starts with a command word keeps for
/// the command, and which no word after `--` is.
fn without<'a>(flag: &str, args: &[&'a str]) -> Vec<&'a str> {
    if args
        .first()
        .is_some_and(|word| hidden::may_name_command(word))
    {
        return args.to_vec();
    }
    let mut rest = Vec::with_capacity(args.len());
    let mut words = args.iter().copied();
    while let Some(word) = words.next() {
        match word {
            word if word == flag => continue,
            // The draft, the pipe path and the teammate values are kept verbatim.
            word if hidden::TEAMMATE_OPTIONS.contains(&word)
                || matches!(
                    word,
                    "--prefill" | "--prefill-b64" | "--messaging-socket-path"
                ) =>
            {
                rest.push(word);
                rest.extend(words.next());
            }
            "--" => {
                rest.push(word);
                rest.extend(words);
                break;
            }
            _ => rest.push(word),
        }
    }
    rest
}

/// The options of a shell launch with `args` that the resume command printed at exit repeats, as
/// one text: every option and its values as typed and in the order typed, without the Session
/// options. Nothing is repeated once one word would need quoting: an option with a character
/// other than a letter, a digit or one of `_/:@=+-`, a value with one other than those and `.`
/// or starting with `@`, `=` or `-`, a word that names a file under `/dev/` or `/proc/`, or an
/// option that is not the shell's (chunk-z762jbtw.js, static reading; evidence
/// 4f6d4244-58bb-4f89-8879-73d36f3bbe7c, batch r: `--permission-mode acceptEdits`, three options
/// in their order, `--plugin-dir` twice, and none after `--allowedTools "Bash(git log:*)"`). Of the
/// comparator's `--option=value` spellings only those of `--teammate-mode=` and `--proactivity=`
/// start a shell of Ryuzi, and no other is read.
pub fn resume_flags(args: &[OsString]) -> String {
    let Some(args) = args
        .iter()
        .map(|arg| arg.to_str())
        .collect::<Option<Vec<&str>>>()
    else {
        return String::new();
    };
    let is_option = |word: &str| word.len() > 1 && word.starts_with('-');
    let plain = |c: char| c.is_ascii_alphanumeric() || "_/:@=+-".contains(c);
    let device = |word: &str| {
        ["/dev/", "/proc/"]
            .iter()
            .any(|path| word.starts_with(path) || word.contains(&format!("={path}")))
    };
    let mut kept: Vec<&str> = Vec::new();
    let mut words = args.iter().copied().peekable();
    while let Some(word) = words.next() {
        if word == "--" {
            break;
        }
        if !is_option(word) {
            continue;
        }
        let option = SHELL_OPTIONS
            .iter()
            .find(|(names, ..)| names.contains(&word))
            .map(|(_, values, repeated)| (*values, *repeated));
        let joined = (word.split_once('='))
            .is_some_and(|(name, _)| [TEAMMATE_MODE, hidden::PROACTIVITY].contains(&name));
        let Some((values, repeated)) = option.or(joined.then_some((Values::None, true))) else {
            return String::new();
        };
        let mut taken = Vec::new();
        match values {
            Values::None => {}
            Values::One => match words.next() {
                Some(value) => taken.push(value),
                None => return String::new(),
            },
            Values::Optional => taken.extend(words.next_if(|value| !is_option(value))),
            Values::Many => {
                while let Some(value) = words.next_if(|value| !is_option(value)) {
                    taken.push(value);
                }
            }
        }
        if !repeated {
            continue;
        }
        let value_fits = |value: &&str| {
            value.starts_with(|c: char| c.is_ascii_alphanumeric() || "_./:+".contains(c))
                && value.chars().all(|c| plain(c) || c == '.')
        };
        if !word[1..].chars().all(plain)
            || !taken.iter().all(value_fits)
            || device(word)
            || taken.iter().any(|value| device(value))
        {
            return String::new();
        }
        kept.push(word);
        kept.extend(taken);
    }
    kept.join(" ")
}

fn mcp_path<'a>(
    option: &str,
    words: &mut std::iter::Peekable<impl Iterator<Item = &'a str>>,
    path: &mut Option<String>,
) -> Result<(), &'static str> {
    const ONE: &str = "Error: --mcp-config requires exactly one JSON file path.";
    if option != "--mcp-config" {
        return Err("Error: use --mcp-config followed by one JSON file path.");
    }
    let value = words
        .next()
        .filter(|s| !s.is_empty() && !s.starts_with('-'))
        .ok_or(ONE)?;
    if path.is_some() || words.peek().is_some_and(|s| !s.starts_with('-')) {
        return Err(ONE);
    }
    if value.trim_start().starts_with(['{', '[', '"']) {
        return Err("Error: --mcp-config requires a file path, not inline JSON.");
    }
    *path = Some(value.to_owned());
    Ok(())
}

/// The root prompt `help` with print mode's defaults.
fn help_prompt() -> Result<Invocation, UsageError> {
    match print(&["-p"])? {
        Invocation::Print(mut options) => {
            options.prompt = Some("help".to_owned());
            Ok(Invocation::RootPrompt(options))
        }
        other => Ok(other),
    }
}

fn worktree_name<'a>(
    words: &mut std::iter::Peekable<impl Iterator<Item = &'a str>>,
) -> Option<String> {
    words
        .next_if(|value| !value.starts_with('-'))
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

/// Print options may come before or after the prompt. The comparator registers `-p, --print`
/// as one option (chunk-ht86dyvc.js, EAl and ekt.parseOptions). Check format values as they
/// arrive, then check their combination once all options, including `--verbose`, are known.
fn print(args: &[&str]) -> Result<Invocation, UsageError> {
    let mut limits = TurnOptions::default();
    let refuse_option = |message: String| Invocation::Refused {
        message,
        status: 1,
        set_up: false,
    };
    let mut print = false;
    let (mut prompts, mut outputs, mut inputs) = (vec![], vec![], vec![]);
    let mut models = vec![];
    let mut account = None;
    let mut verbose = false;
    let mut forward_subagent_text = false;
    let mut include_hook_events = false;
    let mut replay = false;
    let mut include_partial_messages = false;
    let mut permissions = Launch::default();
    let mut system = SystemPrompt::default();
    let mut reopens = vec![];
    let mut fork = false;
    let (mut session_ids, mut names) = (vec![], vec![]);
    let mut persist = true;
    let mut slash_commands = true;
    let mut plugin_dirs = vec![];
    let mut debug = debug::Options::default();
    let mut sdk_urls = vec![];
    let mut worktree = None;
    let mut agents = AgentOptions::default();
    let mut words = args.iter().copied().peekable();
    while let Some(word) = words.next() {
        let (values, option, choices) = match word {
            // Only `--debug=<filter>` sets a filter; a word after `-d` or `--debug` is consumed
            // and sets none (fixtures/print/debug-filter-and-file.json, filterRules.source).
            "-d" | "--debug" => {
                debug.on = true;
                let _ = words.next_if(|value| !value.starts_with('-'));
                continue;
            }
            _ if word.starts_with("--debug=") => {
                debug.on = true;
                debug.filter = Some(word["--debug=".len()..].to_owned());
                continue;
            }
            "--debug-file" => match words.next() {
                None => return Err(UsageError::MissingValue("--debug-file <path>")),
                Some(path) if !path.is_empty() && !path.starts_with('-') => {
                    debug.file = Some(path.to_owned());
                    continue;
                }
                Some(_) => return Ok(Invocation::Unsupported),
            },
            "-d2e" | "--debug-to-stderr" => {
                debug.to_stderr = true;
                continue;
            }
            "--strict-mcp-config" => {
                limits.strict_mcp_config = true;
                continue;
            }
            _ if word == "--mcp-config" || word.starts_with("--mcp-config=") => {
                if let Err(message) = mcp_path(word, &mut words, &mut limits.mcp_config) {
                    return refused(message);
                }
                continue;
            }
            "--max-turns" if limits.max_turns.is_none() => {
                const OPTION: &str = "--max-turns <turns>";
                let value = words.next().ok_or(UsageError::MissingValue(OPTION))?;
                if value.chars().any(char::is_control) {
                    return Ok(Invocation::Unsupported);
                }
                let Ok(limit) = value.parse::<usize>() else {
                    return Ok(refuse_option(format!(
                        "error: option '{OPTION}' argument '{value}' is invalid. must be a number"
                    )));
                };
                limits.max_turns = Some(limit);
                continue;
            }
            "--max-budget-usd" if limits.max_budget.is_none() => {
                const OPTION: &str = "--max-budget-usd <amount>";
                let value = words.next().ok_or(UsageError::MissingValue(OPTION))?;
                if value.chars().any(char::is_control) {
                    return Ok(Invocation::Unsupported);
                }
                let Some(limit) = crate::application::pricing::Usd::budget(value) else {
                    return Ok(refuse_option(format!(
                        "error: option '{OPTION}' argument '{value}' is invalid. --max-budget-usd must be a number greater than 0"
                    )));
                };
                limits.max_budget = Some(limit);
                continue;
            }
            // A schema that is not JSON is refused before anything is sent, in the runtime
            // parser's words (fixtures/print/json-schema-structured-output.json, bad-schema).
            "--json-schema" if limits.json_schema.is_none() => {
                let value = words
                    .next()
                    .ok_or(UsageError::MissingValue("--json-schema <schema>"))?;
                match crate::domain::plugin::json::parse(value) {
                    Ok(schema) => limits.json_schema = Some(schema),
                    Err(detail) => {
                        return refused(&format!(
                            "Error: --json-schema is not valid JSON: JSON Parse error: {detail}"
                        ))
                    }
                }
                continue;
            }
            "--fallback-model" if limits.fallback.is_none() => {
                let value = words
                    .next()
                    .ok_or(UsageError::MissingValue("--fallback-model <model>"))?;
                // ADR 0034 covers a single selector. Never send a list as a literal Model ID.
                if !single_fallback(value) {
                    return Ok(refuse_option(FALLBACK_ONE_MODEL.into()));
                }
                limits.fallback = Some(value.into());
                continue;
            }
            "--effort" | "--betas" => {
                let Some(value) = words.next().filter(|s| {
                    !s.is_empty() && !s.starts_with('-') && !s.chars().any(char::is_control)
                }) else {
                    return Ok(Invocation::Unsupported);
                };
                match word {
                    "--effort" if limits.effort.is_none() => {
                        match value.trim().to_ascii_lowercase().as_str() {
                            "med" => limits.effort = Some("medium".into()),
                            "ultra" => limits.effort = Some("max".into()),
                            level @ ("low" | "medium" | "high" | "xhigh" | "max") => limits.effort = Some(level.into()),
                            _ => report(format!("Warning: Unknown --effort value '{value}' — ignoring it and using the default effort. Valid values: low, medium, high, xhigh, max.")),
                        }
                    }
                    "--betas" if limits.betas.is_none() && valid_betas(value) => {
                        limits.betas = Some(value.into())
                    }
                    _ => return Ok(Invocation::Unsupported),
                }
                continue;
            }
            "-p" | "--print" => {
                print = true;
                continue;
            }
            "-c" | "--continue" => {
                reopens.push(Reopen::Continue);
                continue;
            }
            // Without a value, or before an option, `--resume` takes none, which the Session's
            // opening refuses (fixtures/sessions/print-resume-by-title.json, steps 10 and 11).
            "-r" | "--resume" => {
                match words.next_if(|value| !value.starts_with('-')) {
                    Some("") => return Ok(Invocation::Unsupported),
                    Some(value) => reopens.push(Reopen::Resume(value.to_owned())),
                    None => reopens.push(Reopen::Pick),
                }
                continue;
            }
            "--session-id" | "-n" | "--name" => {
                match words.next() {
                    Some(value) if !value.is_empty() && !value.starts_with('-') => match word {
                        "--session-id" => session_ids.push(value),
                        _ => names.push(value),
                    },
                    _ => return Ok(Invocation::Unsupported),
                }
                continue;
            }
            "--no-session-persistence" => {
                persist = false;
                continue;
            }
            "--agents" | "--agent" => {
                if !agent_option(word, &mut words, &mut agents) {
                    return Ok(Invocation::Unsupported);
                }
                continue;
            }
            // The name is optional: a following option, or none, leaves it out, and an empty one
            // asks for a generated name (fixtures/background/worktree-print.json, unnamed).
            "-w" | "--worktree" => {
                worktree = Some(worktree_name(&mut words));
                continue;
            }
            "--fork-session" if !fork => {
                fork = true;
                continue;
            }
            "--verbose" => {
                verbose = true;
                continue;
            }
            "--include-hook-events" => {
                include_hook_events = true;
                continue;
            }
            "--replay-user-messages" => {
                replay = true;
                continue;
            }
            "--include-partial-messages" => {
                include_partial_messages = true;
                continue;
            }
            "--forward-subagent-text" => {
                forward_subagent_text = true;
                continue;
            }
            "--disable-slash-commands" => {
                slash_commands = false;
                continue;
            }
            "--dangerously-skip-permissions" | "--yolo" => {
                permissions.skip = true;
                continue;
            }
            "--permission-mode" => {
                let value = words
                    .next()
                    .ok_or(UsageError::MissingValue(PERMISSION_MODE))?;
                permissions.mode = Some(permission_mode(value)?);
                continue;
            }
            "--add-dir" => {
                permissions.directories.extend(directories(&mut words)?);
                continue;
            }
            // One folder each, repeatable (fixtures/extensions/plugin-dir-print.json).
            "--plugin-dir" => match words.next() {
                Some(dir) if !dir.is_empty() && !dir.starts_with('-') => {
                    plugin_dirs.push(dir.to_owned());
                    continue;
                }
                _ => return Ok(Invocation::Unsupported),
            },
            "--allowedTools" | "--allowed-tools" | "--disallowedTools" | "--disallowed-tools" => {
                tool_rules(word, &mut words, &mut permissions)?;
                continue;
            }
            _ if SYSTEM_PROMPT_OPTIONS.contains(&word) => {
                system_prompt_option(word, &mut words, &mut system)?;
                continue;
            }
            "--account" if account.is_none() => {
                let Some(label) = words
                    .next()
                    .filter(|s| !s.is_empty() && !s.starts_with('-'))
                else {
                    return Ok(Invocation::Unsupported);
                };
                account = Some(label.to_owned());
                continue;
            }
            "--model" => {
                match words.next() {
                    None => return Err(UsageError::MissingValue(help::MODEL)),
                    Some(model) if model.is_empty() || model.starts_with('-') => {
                        return Ok(Invocation::Unsupported)
                    }
                    Some(model) => models.push(model),
                }
                continue;
            }
            "--sdk-url" => {
                match words.next() {
                    None => return Err(UsageError::MissingValue(SDK_URL)),
                    Some(url) => sdk_urls.push(url),
                }
                continue;
            }
            "--output-format" => (&mut outputs, help::OUTPUT_FORMAT, OUTPUT_FORMATS),
            "--input-format" => (&mut inputs, help::INPUT_FORMAT, INPUT_FORMATS),
            // Refused before stdin is read (fixtures/print/argv-refusals-with-held-stdin.json).
            _ if is_unknown_option(word) => return Err(unknown_option(word)),
            _ if word.starts_with('-') => return Ok(Invocation::Unsupported),
            prompt => {
                prompts.push(prompt);
                continue;
            }
        };
        match words.next() {
            None => return Err(UsageError::MissingValue(option)),
            Some(value) if value.starts_with('-') => return Ok(Invocation::Unsupported),
            Some(value) if choices.contains(&value) => values.push(value),
            Some(value) => {
                return Err(UsageError::InvalidChoice {
                    option,
                    value: value.to_owned(),
                    choices,
                })
            }
        }
    }
    let prompt = match prompts.as_slice() {
        [] => None,
        [prompt] if !hidden::may_name_command(prompt) => Some(prompt.to_string()),
        _ => return Ok(Invocation::Unsupported),
    };
    let model = match models.as_slice() {
        [] => None,
        [model] => Some(model.to_string()),
        _ => return Ok(Invocation::Unsupported),
    };
    // Both, or one twice, are not measured; `--session-id` with `-c` or `--resume` needs
    // `--fork-session` (fixtures/sessions/print-session-id.json).
    let reopen = match (reopens.as_slice(), session_ids.as_slice(), fork) {
        ([], [], _) => Reopen::New,
        ([one], [], false) => one.clone(),
        (_, [id], _) if !session::is_uuid(id) => return refused(INVALID_SESSION_ID),
        ([one @ (Reopen::Continue | Reopen::Resume(_))], ids, true) if ids.len() <= 1 => {
            fork_session(one.clone(), ids.first().copied())
        }
        ([], [id], _) => Reopen::Named(id.to_string()),
        ([_], [_], false) => return refused(SESSION_ID_NEEDS_FORK),
        _ => return Ok(Invocation::Unsupported),
    };
    let name = match names.as_slice() {
        [] => None,
        [name] => Some(name.to_string()),
        _ => return Ok(Invocation::Unsupported),
    };
    if !print {
        return Ok(Invocation::Unsupported);
    }
    let output = match outputs.as_slice() {
        [] => "text",
        [first, rest @ ..] if rest.iter().all(|value| value == first) => first,
        _ => return Ok(Invocation::Unsupported),
    };
    let input = match inputs.as_slice() {
        [] => "text",
        [one] => one,
        _ => return Ok(Invocation::Unsupported),
    };
    let records = input == "stream-json";
    let output = match output {
        "stream-json" => OutputFormat::StreamJson,
        _ if records => return refused(STREAM_JSON_INPUT),
        _ if include_partial_messages => return refused(PARTIAL_MESSAGES_NEED_STREAM_JSON),
        "text" if !verbose => OutputFormat::Text,
        "json" if !verbose => OutputFormat::Json,
        _ => return Ok(Invocation::Unsupported),
    };
    // The `--sdk-url` check follows the input format checks.
    if !sdk_urls.is_empty() {
        return Ok(hidden::sdk_urls(&sdk_urls));
    }
    if replay && !(records && output == OutputFormat::StreamJson) {
        return refused(REPLAY_NEEDS_STREAM_JSON);
    }
    Ok(Invocation::Print(PrintOptions {
        slash_commands,
        limits: Box::new(limits),
        account,
        prompt,
        model,
        output,
        records,
        include_hook_events,
        replay,
        include_partial_messages,
        forward_subagent_text,
        verbose,
        permissions,
        system,
        reopen,
        persist,
        name,
        plugin_dirs,
        debug: Box::new(debug),
        worktree,
        agents,
        teammate: Box::default(),
    }))
}

const FALLBACK_ONE_MODEL: &str = "Error: --fallback-model requires one model.";
const SDK_URL: &str = "--sdk-url <url>";

fn single_fallback(value: &str) -> bool {
    !value.trim().is_empty()
        && !value.starts_with('-')
        && !value.contains(',')
        && !value.chars().any(char::is_control)
}

fn valid_betas(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('-')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_,.".contains(&b))
}

/// The values of a variadic `--add-dir`: every following word that is not an option, at least
/// one.
fn directories<'a>(
    words: &mut std::iter::Peekable<impl Iterator<Item = &'a str>>,
) -> Result<Vec<String>, UsageError> {
    let mut values = vec![];
    while let Some(value) = words.next_if(|value| !value.starts_with('-')) {
        values.push(value.to_owned());
    }
    match values.is_empty() {
        true => Err(UsageError::MissingValue(ADD_DIR)),
        false => Ok(values),
    }
}

/// The rules of a variadic `--allowedTools` or `--disallowedTools` (`option`), added to
/// `permissions`: every following word that is not an option is a value, at least one.
fn tool_rules<'a>(
    option: &str,
    words: &mut std::iter::Peekable<impl Iterator<Item = &'a str>>,
    permissions: &mut Launch,
) -> Result<(), UsageError> {
    let allow = matches!(option, "--allowedTools" | "--allowed-tools");
    let mut values = vec![];
    while let Some(value) = words.next_if(|value| !value.starts_with('-')) {
        values.push(value);
    }
    if values.is_empty() {
        let signature = if allow {
            ALLOWED_TOOLS
        } else {
            DISALLOWED_TOOLS
        };
        return Err(UsageError::MissingValue(signature));
    }
    let rules = values.iter().flat_map(|value| Rule::list(value));
    match allow {
        true => permissions.allow.extend(rules),
        false => permissions.deny.extend(rules),
    }
    Ok(())
}

/// The options [`interactive_launch`] reads besides `--model`.
const BYPASS_OPTIONS: [&str; 3] = [
    "--dangerously-skip-permissions",
    "--yolo",
    "--allow-dangerously-skip-permissions",
];

const LAUNCH_OPTIONS: [&str; 8] = [
    "--settings",
    "--managed-settings",
    "--add-dir",
    "--permission-mode",
    "--allowedTools",
    "--allowed-tools",
    "--disallowedTools",
    "--disallowed-tools",
];

/// The default shell with named web grants (fixtures/authorization/web-tools-120x40.json).
fn interactive_with_web_grants(args: &[&str]) -> Option<Result<Invocation, UsageError>> {
    if !args
        .iter()
        .any(|arg| matches!(*arg, "--allowedTools" | "--allowed-tools"))
    {
        return None;
    }
    let mut permissions = Launch::default();
    let mut words = args.iter().copied().peekable();
    while let Some(word) = words.next() {
        match word {
            "--allowedTools" | "--allowed-tools" => {
                if let Err(error) = tool_rules(word, &mut words, &mut permissions) {
                    return Some(Err(error));
                }
            }
            "--permission-mode" if words.next() == Some("default") => {
                permissions.mode = Some(Mode::Default);
            }
            _ => return None,
        }
    }
    if permissions.allow.is_empty()
        || permissions
            .allow
            .iter()
            .any(|rule| match rule.tool.as_str() {
                "WebSearch" => rule.content.is_some(),
                "WebFetch" => rule
                    .content
                    .as_deref()
                    .is_some_and(|value| !value.starts_with("domain:")),
                _ => true,
            })
    {
        return None;
    }
    Some(Ok(Invocation::Interactive {
        slash_commands: true,
        model: None,
        fallback: None,
        permissions,
        system: SystemPrompt::default(),
        reopen: Reopen::New,
        plugin_dirs: Vec::new(),
        mcp_config: None,
        strict_mcp_config: false,
        spinner_settings: None,
        prefill: None,
        worktree: None,
        agents: AgentOptions::default(),
        messaging: None,
        teammate: Box::default(),
    }))
}

/// The shell's permission, Workspace and system prompt options, with an optional Model. A launch
/// with `--permission-mode`, MCP or system prompt options can include the Session, plugin and
/// slash-command options.
/// The mode takes precedence over settings (fixtures/settings/permission-default-mode-and-bypass-120x40.json,
/// flag-over-user). Refusals stand once every word is recognized, so an invocation with `-p`
/// reaches the print parser.
#[expect(
    clippy::cognitive_complexity,
    reason = "One pass over the launch's words, with an arm for each option of the shell and the refusals that wait for the last word."
)]
fn interactive_launch(args: &[&str]) -> Option<Result<Invocation, UsageError>> {
    let has_mcp = args.iter().any(|arg| {
        matches!(*arg, "--mcp-config" | "--strict-mcp-config") || arg.starts_with("--mcp-config=")
    });
    let has_settings = args.contains(&"--settings") || args.contains(&"--managed-settings");
    let has_system = args.iter().any(|arg| SYSTEM_PROMPT_OPTIONS.contains(arg));
    let has_turn_options = args
        .iter()
        .any(|arg| matches!(*arg, "--betas" | "--fallback-model"));
    let has_worktree = args.iter().any(|arg| matches!(*arg, "-w" | "--worktree"));
    let has_agents = args
        .iter()
        .any(|arg| matches!(*arg, "--agents" | "--agent"));
    if (has_mcp || has_settings || has_system || has_turn_options || has_worktree || has_agents)
        && args.iter().any(|arg| matches!(*arg, "-p" | "--print"))
    {
        return None;
    }
    let bypass = args.iter().any(|arg| BYPASS_OPTIONS.contains(arg));
    if !has_mcp
        && !has_worktree
        && !has_agents
        && !has_system
        && !has_turn_options
        && !bypass
        && !args.iter().any(|arg| LAUNCH_OPTIONS.contains(arg))
    {
        return None;
    }
    let mut mcp_config = None;
    let mut strict_mcp_config = false;
    let mut permissions = Launch::default();
    let mut system = SystemPrompt::default();
    let mut model = None;
    let mut fallback = None;
    let mut saw_betas = false;
    let mut worktree = None;
    let mut agents = AgentOptions::default();
    let extended = has_worktree
        || has_mcp
        || has_system
        || has_turn_options
        || bypass
        || args.contains(&"--permission-mode");
    let mut slash_commands = true;
    let mut plugin_dirs = Vec::new();
    let mut session_args = Vec::new();
    let mut spinner_settings = None;
    let mut refusal = None;
    let mut refuse = |outcome: Result<Invocation, UsageError>| {
        refusal.get_or_insert(outcome);
    };
    let mut words = args.iter().copied().peekable();
    while let Some(word) = words.next() {
        match word {
            "-w" | "--worktree" => worktree = Some(worktree_name(&mut words)),
            "--agents" | "--agent" if agent_option(word, &mut words, &mut agents) => {}
            "--strict-mcp-config" => strict_mcp_config = true,
            _ if SYSTEM_PROMPT_OPTIONS.contains(&word) => {
                if let Err(error) = system_prompt_option(word, &mut words, &mut system) {
                    refuse(Err(error));
                }
            }
            _ if word == "--mcp-config" || word.starts_with("--mcp-config=") => {
                if let Err(message) = mcp_path(word, &mut words, &mut mcp_config) {
                    return Some(refused(message));
                }
            }
            "--add-dir" => match directories(&mut words) {
                Ok(values) => permissions.directories.extend(values),
                Err(error) => refuse(Err(error)),
            },
            "--allowedTools" | "--allowed-tools" | "--disallowedTools" | "--disallowed-tools" => {
                if let Err(error) = tool_rules(word, &mut words, &mut permissions) {
                    refuse(Err(error));
                }
            }
            "--settings" if spinner_settings.is_none() => {
                let value = words.next_if(|value| !value.starts_with('-'))?;
                if settings::shell_only_settings(value) {
                    spinner_settings = Some(value.to_owned());
                } else if settings::explicit_bypass_disable(value) {
                    permissions.disable_bypass = true;
                } else {
                    return None;
                }
            }
            "--settings" | "--managed-settings" => {
                let value = words.next_if(|value| !value.starts_with('-'))?;
                if !settings::explicit_bypass_disable(value) {
                    return None;
                }
                permissions.disable_bypass = true;
            }
            "--dangerously-skip-permissions" | "--yolo" => permissions.skip = true,
            "--allow-dangerously-skip-permissions" => permissions.allow_skip = true,
            "--permission-mode" => match words.next().map(permission_mode) {
                Some(Ok(mode)) => permissions.mode = Some(mode),
                Some(Err(error)) => refuse(Err(error)),
                None => refuse(Err(UsageError::MissingValue(PERMISSION_MODE))),
            },
            "--model" => match words.next() {
                None => refuse(Err(UsageError::MissingValue(help::MODEL))),
                Some(value) if model.is_none() && !value.is_empty() && !value.starts_with('-') => {
                    model = Some(value.to_owned())
                }
                Some(_) => refuse(Ok(Invocation::Unsupported)),
            },
            "--fallback-model" if fallback.is_none() => match words.next() {
                Some(value) if single_fallback(value) => fallback = Some(value.to_owned()),
                Some(_) => return Some(shell_refused(FALLBACK_ONE_MODEL)),
                None => refuse(Err(UsageError::MissingValue("--fallback-model <model>"))),
            },
            // The shell accepts the option but never applies its value (R18, D51).
            "--betas" if !saw_betas => {
                if !words.next().is_some_and(valid_betas) {
                    return Some(Ok(Invocation::Unsupported));
                }
                saw_betas = true;
            }
            "--disable-slash-commands" if extended && slash_commands => slash_commands = false,
            "--plugin-dir" if extended => {
                let dir = words.next_if(|value| !value.is_empty() && !value.starts_with('-'))?;
                plugin_dirs.push(dir.to_owned());
            }
            "--continue" | "-c" | "--fork-session" if extended => session_args.push(word),
            "--resume" | "-r" | "--session-id" if extended => {
                session_args.extend([word, words.next_if(|value| !value.starts_with('-'))?]);
            }
            _ => return None,
        }
    }
    let reopen = interactive_named_or_fork(&session_args)
        .or_else(|| interactive_session(&session_args).map(|(reopen, _)| Ok(reopen)))?;
    Some(refusal.unwrap_or_else(|| match reopen {
        Ok(reopen) => Ok(Invocation::Interactive {
            slash_commands,
            model,
            fallback,
            permissions,
            system,
            reopen,
            plugin_dirs,
            mcp_config,
            strict_mcp_config,
            spinner_settings,
            prefill: None,
            worktree,
            agents,
            messaging: None,
            teammate: Box::default(),
        }),
        Err(message) => shell_refused(message),
    }))
}

/// Rejects an option value outside the option's choices. A valid one, or one that looks like an
/// option, is not implemented yet.
fn invalid_choice(
    option: &'static str,
    choices: &'static [&'static str],
    value: &str,
) -> Result<Invocation, UsageError> {
    if choices.contains(&value) || value.starts_with('-') {
        return Ok(Invocation::Unsupported);
    }
    Err(UsageError::InvalidChoice {
        option,
        value: value.to_owned(),
        choices,
    })
}

/// `auth logout` with `rest` after it: an optional Provider and `--json`, in either order.
fn auth_logout(rest: &[&str]) -> Invocation {
    let json = rest.contains(&"--json");
    let operands: Vec<&str> = rest
        .iter()
        .copied()
        .filter(|arg| *arg != "--json")
        .collect();
    match operands[..] {
        [] => Invocation::AuthLogout {
            provider: None,
            json,
        },
        [provider] if !provider.starts_with('-') => Invocation::AuthLogout {
            provider: Some(provider.to_owned()),
            json,
        },
        _ => Invocation::Unsupported,
    }
}

/// `auth status`'s answer and exit status: each Provider's `access`, with the global data
/// directory `config`. JSON in two-space indentation, after the comparator's
/// (fixtures/access/auth-status-no-key.json and auth-status-env-key.json), with one entry per
/// Provider in place of its single account (ADR 0001, ADR 0014); or, with `text`, one line per
/// Provider with access (auth-status-text.json, without the proxy line: Ryuzi's client uses no
/// proxy). Status 1 when no Provider has access. A key is never printed.
pub fn auth_status(access: &[Access], config: Option<&Path>, text: bool) -> (String, u8) {
    use crate::adapters::output::opencode::{device, OpenCodeGo};
    let store = crate::adapters::output::credentials::Protected::open();
    let accounts = |id: &str| store.accounts(id).unwrap_or_default();
    // A saved sign-in can require reconnection even when a different account is usable.
    let mut access = access.to_vec();
    let mut blocked = Vec::new();
    if let Some(go) = access.iter_mut().find(|a| a.id == OpenCodeGo::ID) {
        for row in accounts(&go.id) {
            if row.method == "plan"
                && store
                    .by_id(&go.id, &row.id)
                    .is_ok_and(|key| device::reconnect(&key))
            {
                if row.default {
                    go.source = Err(crate::application::chat::StoreError(
                        device::RECONNECT.into(),
                    ));
                }
                blocked.push(row.id);
            }
        }
    }
    let source = |access: &Access| match &access.source {
        Ok(Some(Source::Environment(variable))) => Some(variable.clone()),
        Ok(Some(Source::Saved)) => Some("/login managed key".to_owned()),
        Ok(Some(Source::OAuth(method, _))) => Some((*method).into()),
        _ => None,
    };
    let logged_in = access.iter().any(|access| source(access).is_some());
    let status = if logged_in { 0 } else { 1 };
    if text {
        let mut lines = String::new();
        for access in &access {
            match (&access.source, source(access)) {
                (Ok(Some(Source::OAuth("oauth", _))), _) if access.id == "openai" => {
                    lines.push_str("OpenAI: ChatGPT plan (OAuth)\n")
                }
                (Ok(Some(Source::OAuth(..))), _) => {
                    lines.push_str(&format!("{}: subscription (OAuth)\n", access.name))
                }
                (_, Some(source)) => {
                    lines.push_str(&format!("{} API key: {source}\n", access.name))
                }
                (Err(error), None) => lines.push_str(&format!("{}: {error}\n", access.name)),
                _ => {}
            }
            let rows = accounts(&access.id);
            if rows.len() > 1 || rows.first().is_some_and(|r| !r.default) {
                for row in rows {
                    let selected = if row.default { "*" } else { " " };
                    let notice = if access.id == OpenCodeGo::ID && blocked.contains(&row.id) {
                        format!(" · {}", device::RECONNECT)
                    } else {
                        String::new()
                    };
                    lines.push_str(&format!(
                        "  {selected} {} {} ({}){notice}\n",
                        access.name, row.label, row.method
                    ));
                }
            }
        }
        if !logged_in {
            lines.push_str("Not logged in. Run /login in ryuzi to authenticate.\n");
        }
        return (lines, status);
    }
    let providers: Vec<Value> = access
        .iter()
        .map(|access| {
            let source = source(access);
            let mut entry = Map::new();
            entry.insert("id".into(), json!(access.id));
            entry.insert("name".into(), json!(access.name));
            entry.insert("loggedIn".into(), json!(source.is_some()));
            let method = if source.is_some() { "api_key" } else { "none" };
            entry.insert("authMethod".into(), json!(method));
            entry.insert("loginExpiresAt".into(), Value::Null);
            let rows = accounts(&access.id);
            if rows.len() > 1 || rows.first().is_some_and(|r| !r.default) {
                let accounts = rows.into_iter().map(|row| {
                    let mut item = json!({
                        "id":row.id,"label":row.label,"default":row.default,"authMethod":row.method,
                        "source":"saved"
                    });
                    if access.id == OpenCodeGo::ID && blocked.contains(&row.id) {
                        item["error"] = json!(device::RECONNECT);
                    }
                    item
                }).collect();
                entry.insert("accounts".into(), Value::Array(accounts));
            }
            if let Ok(Some(Source::OAuth(method, expiry))) = &access.source {
                entry.insert("authMethod".into(), json!(method));
                entry.insert("loginExpiresAt".into(), json!(expiry));
            } else if let Some(source) = source {
                entry.insert("apiKeySource".into(), json!(source));
            }
            if let Err(error) = &access.source {
                entry.insert("error".into(), json!(error.to_string()));
            }
            Value::Object(entry)
        })
        .collect();
    let state = json!({
        "loggedIn": logged_in,
        "analyticsDisabled": true,
        "configDirectory": config.map(|dir| dir.display().to_string()),
        "providers": providers,
    });
    let mut text = serde_json::to_string_pretty(&state).unwrap_or_default();
    text.push('\n');
    (text, status)
}

/// `auth logout`'s answer on stdout: `line` and LF, or with `json` the comparator's object with
/// `line` as its message, compact, and LF (fixtures/access/auth-logout-no-credential.json).
pub fn logged_out(line: &str, json: bool) -> String {
    match json {
        true => format!("{}\n", json!({ "message": line })),
        false => format!("{line}\n"),
    }
}

/// `auth logout`'s refusal when it names no Provider while several are connected and none is
/// active (ADR 0035's owner edit), for stderr without its last LF: the lines the shell shows, with
/// each Provider's line two spaces in.
pub fn unnamed_logout(providers: &[(String, String)]) -> String {
    // The lines between the first and the last name the Providers.
    let named = 1..=providers.len();
    selection::no_active_provider(providers)
        .iter()
        .enumerate()
        .map(|(index, line)| match named.contains(&index) {
            true => format!("  {line}"),
            false => line.clone(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Writes `text` to stdout as [`answer`] does, and ends with `status`.
pub fn answer_with(text: &str, status: u8) -> ExitCode {
    let written = answer(text);
    match status {
        0 => written,
        _ => ExitCode::from(status),
    }
}

/// Ends an invocation this build does not answer yet: never a success, and nothing on stdout.
pub fn unsupported() -> ExitCode {
    report("ryuzi: unsupported invocation");
    ExitCode::FAILURE
}

/// Ends an invocation with `message` on stderr, nothing on stdout, and `status`.
pub fn refuse(message: &str, status: u8) -> ExitCode {
    report(message);
    ExitCode::from(status)
}

/// `--pool` with a self-hosted environment ID and stdout not on a terminal. Its prompt is read as
/// print mode reads its input, its stdin limit included, after which start-up sets up the
/// temporary directory. Without a prompt the use is refused; with one it would start a session
/// in a hosted environment, which Ryuzi does not have (ADR 0022). With no prompt argument and
/// stdin on a terminal it is not implemented yet.
pub fn environment(prompt: Option<String>) -> ExitCode {
    if prompt.is_none() && io::stdin().is_terminal() {
        return unsupported();
    }
    let Ok(prompt) = print::read_input(prompt.as_deref()) else {
        return refuse(print::STDIN_TOO_LARGE, 1);
    };
    temporary::create_directory();
    match print::is_blank(&prompt) {
        true => refuse(hidden::ENVIRONMENT_NEEDS_PROMPT, 1),
        false => refuse(&hidden::unavailable("--environment"), 1),
    }
}

/// `--verbose` alone: with stdout on a terminal it is not implemented yet. Otherwise the reference
/// runs it as print mode, whose input is read as print mode reads it: empty input ends in print
/// mode's input error once the temporary directory is set up, and any other input is not
/// implemented yet.
pub fn non_interactive() -> ExitCode {
    if io::stdout().is_terminal() {
        return unsupported();
    }
    match print::read_input(None) {
        Err(_) => refuse(print::STDIN_TOO_LARGE, 1),
        Ok(input) if input.is_empty() => {
            temporary::create_directory();
            refuse(print::NO_INPUT, 1)
        }
        Ok(_) => unsupported(),
    }
}

/// Writes `message` and LF to stderr in one write. A failed write is ignored, so a diagnostic can
/// neither panic nor change the status, even when nothing reads stderr
/// (`fixtures/cli/parser-error-stderr-closed.json`).
pub fn report(message: impl fmt::Display) {
    let _ = io::stderr()
        .lock()
        .write_all(format!("{message}\n").as_bytes());
}

/// The version query's answer: the package version and display name, then with `verbose` the
/// commit the build was made from, if it records one. Each line ends with LF.
pub fn version(verbose: bool) -> String {
    let mut text = format!("{VERSION} ({PRODUCT})\n");
    if verbose && !BUILD_COMMIT.is_empty() {
        text.push_str(&format!("Commit: {BUILD_COMMIT}\n"));
    }
    text
}

/// Root help, laid out for the terminal stdout is attached to, or 80 columns wide otherwise.
pub fn help() -> String {
    help::render(terminal::stdout_columns().unwrap_or(help::PIPED_WIDTH))
}

/// The help of `agents`, laid out as the root's.
pub fn agents_help() -> String {
    help::agents(terminal::stdout_columns().unwrap_or(help::PIPED_WIDTH))
}

/// Writes a query's answer to stdout. When the reader has gone (a broken pipe, which is how the
/// standard library reports `ERROR_NO_DATA` too), the query ends quietly with success; any other
/// failure is reported.
pub fn answer(text: &str) -> ExitCode {
    let mut stdout = io::stdout().lock();
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(error) => {
            report(format_args!("ryuzi: {error}"));
            ExitCode::FAILURE
        }
    }
}

/// The short options the parser reads as the first letter of a combined word such as `-pc`.
/// `-h` and `-V` are not among them: help is recognized only as a whole word, and `-V` only by
/// the version fast path.
const COMBINABLE: &[u8] = b"cdnprvw";

/// A word the parser takes for an option it does not know: `--name`, or `--name=value` whose
/// `--name` no option has or names one that takes no value; or a short word no option has whose
/// first letter starts no combined word, such as `-x`, `-1` or `-hv`. Options hidden from help
/// are known.
fn is_unknown_option(arg: &str) -> bool {
    if let Some(long) = arg.strip_prefix("--") {
        let name = long.split('=').next().unwrap_or_default();
        let spelling = &arg[..2 + name.len()];
        let attached = spelling.len() < arg.len();
        return !name.is_empty() && (!is_option(spelling) || attached && !takes_value(spelling));
    }
    let Some(short) = arg.strip_prefix('-') else {
        return false;
    };
    match short.as_bytes() {
        [] => false,
        [first, rest @ ..] => {
            first.is_ascii_graphic()
                && !is_option(arg)
                && (rest.is_empty() || !COMBINABLE.contains(first))
        }
    }
}

/// Whether `spelling` names an option, listed in help or hidden from it.
fn is_option(spelling: &str) -> bool {
    help::lists_option(spelling) || hidden::signature(spelling).is_some()
}

/// Whether the option `spelling` names, listed in help or hidden from it, takes a value.
fn takes_value(spelling: &str) -> bool {
    help::term(spelling)
        .or_else(|| hidden::signature(spelling))
        .is_some_and(|term| term.contains(['<', '[']))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Evidence 4f6d4244-58bb-4f89-8879-73d36f3bbe7c, batch r, the comparator's exit after each
    /// launch; the Session options and the refused words from static reading (chunk-z762jbtw.js).
    #[test]
    fn the_resume_command_repeats_the_launch_options_that_need_no_quoting() {
        let flags =
            |args: &[&str]| resume_flags(&args.iter().map(OsString::from).collect::<Vec<_>>());
        assert_eq!(flags(&[]), "");
        assert_eq!(
            flags(&["--permission-mode", "default"]),
            "--permission-mode default"
        );
        assert_eq!(
            flags(&[
                "--model",
                "claude-opus-5-5",
                "--permission-mode",
                "default",
                "--allowedTools",
                "Bash",
                "Read"
            ]),
            "--model claude-opus-5-5 --permission-mode default --allowedTools Bash Read"
        );
        assert_eq!(
            flags(&["--plugin-dir", "pd", "--plugin-dir", "pe"]),
            "--plugin-dir pd --plugin-dir pe"
        );
        assert_eq!(flags(&["--plugin-dir", "./pd"]), "--plugin-dir ./pd");
        assert_eq!(
            flags(&["--disable-slash-commands"]),
            "--disable-slash-commands"
        );
        // One value that needs quoting, and nothing is repeated.
        let quoted = [
            "--permission-mode",
            "default",
            "--allowedTools",
            "Bash(git log:*)",
            "--model",
            "claude-opus-5-5",
        ];
        assert_eq!(flags(&quoted), "");
        assert_eq!(flags(&["--plugin-dir", r"C:\plugins\one"]), "");
        assert_eq!(flags(&["--add-dir", "/dev/shm"]), "");
        assert_eq!(flags(&["--add-dir", "@other"]), "");
        // The teammate mode goes along, in both forms; who a teammate is ends it.
        assert_eq!(
            flags(&["--teammate-mode", "in-process", "--model", "m"]),
            "--teammate-mode in-process --model m"
        );
        assert_eq!(flags(&["--teammate-mode=tmux"]), "--teammate-mode=tmux");
        assert_eq!(flags(&["--model", "m", "--agent-name", "alpha"]), "");
        // The level goes along (fixtures/background/proactivity-120x40.json, resumeCommand).
        assert_eq!(
            flags(&["--proactivity", "ask", "--permission-mode", "acceptEdits"]),
            "--proactivity ask --permission-mode acceptEdits"
        );
        assert_eq!(flags(&["--proactivity=ask"]), "--proactivity=ask");
        // The Session options are left out with their values; any other option ends it.
        assert_eq!(
            flags(&["--resume", "3b9c2f4e", "--fork-session", "--model", "m"]),
            "--model m"
        );
        assert_eq!(flags(&["--session-id", "3b9c2f4e", "-c"]), "");
        assert_eq!(flags(&["--model", "m", "--verbose"]), "");
    }

    #[test]
    fn legacy_chatgpt_status_distinguishes_plan_accounts() {
        let mut access = Access {
            id: "openai".into(),
            name: "OpenAI".into(),
            source: Ok(Some(Source::OAuth("oauth", None))),
        };
        assert_eq!(
            auth_status(std::slice::from_ref(&access), None, true)
                .0
                .lines()
                .next(),
            Some("OpenAI: ChatGPT plan (OAuth)")
        );
        access.source = Ok(Some(Source::OAuth("plan", None)));
        assert_eq!(
            auth_status(&[access], None, true).0.lines().next(),
            Some("OpenAI: subscription (OAuth)")
        );
    }

    /// `auth logout`'s answers: the measured line and its JSON form, and the refusal that lists
    /// several connected Providers with none active (ADR 0035 and its owner edit), each
    /// Provider's line two spaces in.
    #[test]
    fn auth_logout_answers_a_bare_logout_that_disconnected_nothing() {
        let line = selection::logged_out("Anthropic");
        assert_eq!(
            logged_out(&line, false),
            "Successfully logged out from your Anthropic account.\n"
        );
        assert_eq!(
            logged_out(&line, true),
            "{\"message\":\"Successfully logged out from your Anthropic account.\"}\n"
        );
        let providers = [("anthropic", "Anthropic"), ("openai", "OpenAI")]
            .map(|(id, name)| (id.to_owned(), name.to_owned()));
        assert_eq!(
            unnamed_logout(&providers),
            "Several providers are connected and none is active, so none was logged out:\n  \
             Anthropic (anthropic)\n  OpenAI (openai)\nUse ryuzi auth logout <provider-id> or \
             /logout <provider-id> to log out of one."
        );
    }

    fn parsed(args: &[&str]) -> Result<Invocation, UsageError> {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        parse(&args)
    }

    /// The teammate options of the launch `args`, of a shell or of print mode.
    fn teammate_options(args: &[&str]) -> TeammateOptions {
        match parsed(args) {
            Ok(Invocation::Interactive { teammate, .. }) => *teammate,
            Ok(Invocation::Print(options)) => *options.teammate,
            _ => panic!("{args:?}: neither a shell nor print mode"),
        }
    }

    #[test]
    fn a_teammate_mode_is_taken_by_a_shell_and_by_print_mode_in_both_forms() {
        use teammate::Mode;
        for (args, want) in [
            (&[][..], None),
            (&["--teammate-mode", "auto"], Some(Mode::Auto)),
            (&["--teammate-mode=tmux"], Some(Mode::Tmux)),
            (&["--teammate-mode", "iterm2"], Some(Mode::Iterm2)),
            (&["--teammate-mode", "in-process"], Some(Mode::InProcess)),
            (
                &["--teammate-mode", "tmux", "--teammate-mode=auto"],
                Some(Mode::Auto),
            ),
            (
                &["--model", "m", "--teammate-mode", "tmux"],
                Some(Mode::Tmux),
            ),
            (
                &["--teammate-mode", "tmux", "--model", "m"],
                Some(Mode::Tmux),
            ),
        ] {
            assert_eq!(teammate_options(args).mode, want, "{args:?}");
            let print: Vec<&str> = ["-p", "hi"].iter().chain(args).copied().collect();
            assert_eq!(teammate_options(&print).mode, want, "{print:?}");
        }
    }

    /// fixtures/background/teammate-mode-print.json, o-bogus, o-empty, o-case, o-bogus-then-auto
    /// and o-missing: the parser's words, in the shell as in print mode.
    #[test]
    fn a_bad_teammate_mode_is_refused_in_the_comparators_words() {
        let recording: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/background/teammate-mode-print.json"
        ))
        .unwrap();
        for name in [
            "o-bogus",
            "o-empty",
            "o-case",
            "o-bogus-then-auto",
            "o-missing",
        ] {
            let cases = recording["cases"].as_array().unwrap();
            let case = cases.iter().find(|case| case["name"] == name).unwrap();
            let args: Vec<&str> = (case["args"].as_array().unwrap().iter())
                .map(|arg| arg.as_str().unwrap())
                .collect();
            let Err(error) = parsed(&args) else {
                panic!("{name}: accepted");
            };
            assert_eq!(
                format!("{error}\n"),
                case["expect"]["stderr"].as_str().unwrap(),
                "{name}"
            );
        }
    }

    #[test]
    fn teammate_identity_options_are_read_as_given() {
        let args = [
            "--agent-id",
            "alpha@probe-team",
            "--agent-name=alpha",
            "--team-name",
            "-probe team",
            "--agent-color",
            "blue",
            "--agent-type",
            "Explore",
            "--lead-verify-key",
            "not-a-key",
            "--agent-name",
            "beta",
        ];
        let want = TeammateOptions {
            mode: None,
            agent_id: Some("alpha@probe-team".into()),
            agent_name: Some("beta".into()),
            team_name: Some("-probe team".into()),
            color: Some("blue".into()),
            agent_type: Some("Explore".into()),
        };
        assert_eq!(teammate_options(&args), want);
        // After `--`, and as another option's value, the words are not teammate options.
        for args in [
            &["-p", "--", "--agent-id"][..],
            &["--prefill", "--agent-id"],
        ] {
            assert!(!matches!(
                parsed(args),
                Err(UsageError::MissingValue("--agent-id <id>"))
            ));
        }
        for option in ["--agent-id", "--agent-name", "--team-name", "--agent-type"] {
            assert!(
                matches!(
                    parsed(&["-p", "hi", option]),
                    Err(UsageError::MissingValue(_))
                ),
                "{option}"
            );
        }
    }

    /// Taken out of the line, a teammate option leaves the words around it as the reference's
    /// parser reads them (chunk-ht86dyvc.js): the word after its value is the prompt, not one
    /// more value of an option before it.
    #[test]
    fn a_teammate_option_leaves_the_words_around_it_as_they_were() {
        let mode = ["--teammate-mode", "in-process"];
        for before in [
            &["-p", "--allowedTools", "Read"][..],
            &["-p", "--add-dir", "../a"],
            &["-p", "-w"],
            &["-p", "-d"],
            &["-p", "--disallowedTools", "Bash", "--agent-name", "alpha"],
        ] {
            let args = [before, &mode, &["Say hello."]].concat();
            let Ok(Invocation::Print(options)) = parsed(&args) else {
                panic!("{args:?}: not print mode");
            };
            assert_eq!(options.prompt.as_deref(), Some("Say hello."), "{args:?}");
            assert_eq!(options.teammate.mode, Some(teammate::Mode::InProcess));
            assert!(options.permissions.allow.len() < 2, "{args:?}");
            assert!(options.permissions.directories.len() < 2, "{args:?}");
            assert!(options.worktree.is_none_or(|name| name.is_none()));
        }
    }

    /// The value of an option that takes one is that option's whatever it reads like.
    #[test]
    fn a_value_that_reads_like_a_teammate_option_is_none() {
        for value in ["--agent-id", "--teammate-mode=x", "--lead-verify-key"] {
            let shell = ["--append-system-prompt", value];
            let Ok(Invocation::Interactive {
                system, teammate, ..
            }) = parsed(&shell)
            else {
                panic!("{value}: no shell");
            };
            assert_eq!(system.append.as_deref(), Some(value));
            assert_eq!(*teammate, TeammateOptions::default(), "{value}");
        }
    }

    /// So too for every other option that needs a value (chunk-ht86dyvc.js, `parseOptions`), whose
    /// own check then tells the word that was given.
    #[test]
    fn every_option_that_needs_a_value_takes_one_that_reads_like_a_teammate_option() {
        for (args, refusal) in [
            (
                &["-p", "--max-turns", "--teammate-mode", "tmux", "Say hello."][..],
                "error: option '--max-turns <turns>' argument '--teammate-mode' is invalid. must be a number",
            ),
            (
                &["-p", "Say hello.", "--max-budget-usd", "--agent-name=alpha"],
                "error: option '--max-budget-usd <amount>' argument '--agent-name=alpha' is invalid. --max-budget-usd must be a number greater than 0",
            ),
            (
                &["-p", "--permission-mode", "--agent-name", "alpha"],
                "error: option '--permission-mode <mode>' argument '--agent-name' is invalid. Allowed choices are acceptEdits, bypassPermissions, manual, dontAsk, plan.",
            ),
        ] {
            let told = match parsed(args) {
                Ok(Invocation::Refused { message, .. }) => message,
                Err(error) => error.to_string(),
                Ok(_) => panic!("{args:?}: not refused"),
            };
            assert_eq!(told, refusal, "{args:?}");
        }
        // A Model of that name is not taken yet, and the option is not said to have no value.
        for option in ["--model", "--name", "--plugin-dir", "--debug-file"] {
            let args = ["-p", "Say hello.", option, "--agent-type", "Explore"];
            assert!(
                matches!(parsed(&args), Ok(Invocation::Unsupported)),
                "{option}"
            );
        }
    }

    /// The version is told as soon as its option is read, before a value behind it is checked, and
    /// not when the bad value comes first.
    #[test]
    fn the_version_goes_before_a_bad_teammate_mode() {
        let bad = ["--teammate-mode", "bogus"];
        for before in [
            &["--version"][..],
            &["--agent-name", "alpha", "--version"],
            &["--teammate-mode", "tmux", "-v"],
        ] {
            let args = [before, &bad].concat();
            assert!(
                matches!(parsed(&args), Ok(Invocation::Version { .. })),
                "{args:?}"
            );
        }
        let args = ["--teammate-mode", "bogus", "--version"];
        assert!(matches!(
            parsed(&args),
            Err(UsageError::InvalidChoice { .. })
        ));
    }

    #[test]
    fn a_teammate_options_value_is_no_screen_reader_option() {
        let args = ["--agent-name", "--ax-screen-reader"];
        let name = teammate_options(&args).agent_name;
        assert_eq!(name.as_deref(), Some("--ax-screen-reader"));
    }

    #[test]
    fn interactive_worktree_launch() {
        for (args, expected) in [
            (&["-w"][..], None),
            (&["--worktree", "feat/c12"], Some("feat/c12")),
            (&["-w", "c12wt", "--model", "sample"], Some("c12wt")),
        ] {
            let Ok(Invocation::Interactive {
                worktree: Some(name),
                ..
            }) = parsed(args)
            else {
                panic!("no shell worktree for {args:?}");
            };
            assert_eq!(name.as_deref(), expected);
        }
    }

    #[test]
    fn interactive_fallback_and_betas_options_parse_like_print() {
        for beta in ["context-1m-2025-08-07", "one,two_three.4", "unknown-beta"] {
            let args = ["--betas", beta, "--fallback-model", "anthropic::backup"];
            let Ok(Invocation::Interactive { fallback, .. }) = parsed(&args) else {
                panic!("launch with {beta} did not parse");
            };
            assert_eq!(fallback.as_deref(), Some("anthropic::backup"));
        }
        for selector in ["", "  ", "one,two", "--model", "one\ntwo"] {
            assert!(
                matches!(
                    parsed(&["--fallback-model", selector]),
                    Ok(Invocation::ShellRefused { message })
                        if message == "Error: --fallback-model requires one model."
                ),
                "{selector:?}"
            );
        }
        assert!(matches!(
            parsed(&["--fallback-model"]),
            Err(UsageError::MissingValue("--fallback-model <model>"))
        ));
        assert!(matches!(
            parsed(&["--betas", "invalid beta"]),
            Ok(Invocation::Unsupported)
        ));
    }

    #[test]
    fn interactive_system_prompt_options_carry_each_value() {
        let cases = [
            (
                "--system-prompt",
                "Replace text",
                SystemPrompt {
                    replace: Some("Replace text".into()),
                    ..SystemPrompt::default()
                },
            ),
            (
                "--system-prompt-file",
                "sp.txt",
                SystemPrompt {
                    replace_file: Some("sp.txt".into()),
                    ..SystemPrompt::default()
                },
            ),
            (
                "--append-system-prompt",
                "Append text",
                SystemPrompt {
                    append: Some("Append text".into()),
                    ..SystemPrompt::default()
                },
            ),
            (
                "--append-system-prompt-file",
                "asp.txt",
                SystemPrompt {
                    append_file: Some("asp.txt".into()),
                    ..SystemPrompt::default()
                },
            ),
        ];
        for (option, value, expected) in &cases {
            let Ok(Invocation::Interactive { system, .. }) = parsed(&[option, value]) else {
                panic!("{option} did not parse as an interactive launch");
            };
            assert_eq!(&system, expected, "{option}");
        }
        let mut args = vec!["--model", "claude-opus-5-5", "--permission-mode", "default"];
        for (option, value, _) in cases {
            args.extend([option, value]);
        }
        let Ok(Invocation::Interactive { system, .. }) = parsed(&args) else {
            panic!("combined launch did not parse");
        };
        assert_eq!(
            system,
            SystemPrompt {
                replace: Some("Replace text".into()),
                replace_file: Some("sp.txt".into()),
                append: Some("Append text".into()),
                append_file: Some("asp.txt".into()),
            }
        );
    }

    /// bg-launch-values-piped.json, `dash`: an option takes the next word as its value whatever it
    /// starts with, so it is not split into flags.
    #[test]
    fn a_value_that_starts_like_combined_flags_stays_whole() {
        let text = "-concise answers";
        let Ok(Invocation::Interactive { system, .. }) = parsed(&["--append-system-prompt", text])
        else {
            panic!("no interactive launch");
        };
        assert_eq!(system.append.as_deref(), Some(text));
        let Ok(Invocation::Background { options, .. }) =
            parsed(&["--bg", "--append-system-prompt", text, "x"])
        else {
            panic!("no background launch");
        };
        assert_eq!(options.last().map(String::as_str), Some(text));
    }

    #[test]
    fn interactive_mcp_config() {
        for args in [
            &["--strict-mcp-config"][..],
            &["--mcp-config", "config.json"],
            &[
                "--permission-mode",
                "default",
                "--mcp-config",
                "config.json",
                "--model",
                "opus",
                "--strict-mcp-config",
            ],
        ] {
            let Ok(Invocation::Interactive { mcp_config, .. }) = parsed(args) else {
                panic!("expected an interactive launch for {args:?}");
            };
            assert_eq!(
                mcp_config.as_deref(),
                args.contains(&"--mcp-config").then_some("config.json")
            );
        }
    }

    #[test]
    fn wiring_script_commands_keep_their_operands() {
        for args in [
            &["setup"][..],
            &["login", "openai", "--account", "work", "--method", "oauth"],
            &["accounts", "openai"],
            &["use", "openai", "work"],
            &["rename", "openai", "work", "home"],
            &["move", "openai", "work", "up"],
            &["logout", "openai", "--account", "work"],
            &["models", "openai", "--test-all"],
            &["test", "openai", "--account", "work"],
        ] {
            let mut command = vec!["auth"];
            command.extend_from_slice(args);
            assert!(matches!(parsed(&command), Ok(Invocation::Accounts(words)) if words == args));
        }
        assert!(matches!(
            parsed(&["auth", "status"]),
            Ok(Invocation::AuthStatus { text: false })
        ));
        for args in [
            &[][..],
            &["list"],
            &["set", "daily", "priority", "openai:work:sample"],
            &["delete", "daily"],
        ] {
            let mut command = vec!["combo"];
            command.extend_from_slice(args);
            assert!(matches!(parsed(&command), Ok(Invocation::Combo(words)) if words == args));
        }
        assert!(matches!(parsed(&["usage"]), Ok(Invocation::Usage(words)) if words.is_empty()));
    }

    #[test]
    fn the_screen_reader_option_opens_the_shell_wherever_it_stands() {
        // fixtures/terminal/screen-reader-120x40.json: the option starts the shell, and the exit's
        // resume command repeats it in its place.
        for args in [
            &["--ax-screen-reader"][..],
            &["--model", "claude-opus-5-5", "--ax-screen-reader"][..],
            &["--ax-screen-reader", "--permission-mode", "default"][..],
        ] {
            let Ok(Invocation::Interactive { .. }) = parsed(args) else {
                panic!("expected an interactive launch for {args:?}");
            };
            let words: Vec<OsString> = args.iter().map(OsString::from).collect();
            assert!(screen_reader(&words), "{args:?}");
        }
        let words = |args: &[&str]| args.iter().map(OsString::from).collect::<Vec<_>>();
        assert!(!screen_reader(&words(&["--model", "m"])));
        assert!(!screen_reader(&words(&["--", "--ax-screen-reader"])));
        assert_eq!(
            resume_flags(&words(&[
                "--model",
                "claude-opus-5-5",
                "--permission-mode",
                "default",
                "--ax-screen-reader"
            ])),
            "--model claude-opus-5-5 --permission-mode default --ax-screen-reader"
        );
        assert!(matches!(
            parsed(&["-p", "hi", "--ax-screen-reader"]),
            Ok(Invocation::Print(_))
        ));
    }

    /// fixtures/settings/safe-mode-print.json, `after-dashes`, and safe-mode-120x40.json, `exit`.
    #[test]
    fn the_safe_mode_option_counts_wherever_it_stands() {
        let words = |args: &[&str]| args.iter().map(OsString::from).collect::<Vec<_>>();
        for args in [
            &["--safe-mode"][..],
            &["--model", "m", "--safe-mode"],
            &["--safe-mode", "--resume", "3b9c2f4e"],
        ] {
            assert!(
                matches!(parsed(args), Ok(Invocation::Interactive { .. })),
                "{args:?}"
            );
            assert!(safe_mode(&words(args)), "{args:?}");
        }
        for args in [
            &["-p", "hi", "--safe-mode"][..],
            &["--safe-mode", "-p", "hi"],
        ] {
            assert!(matches!(parsed(args), Ok(Invocation::Print(_))), "{args:?}");
            assert!(safe_mode(&words(args)), "{args:?}");
        }
        for args in [
            &["--", "--safe-mode"][..],
            &["-p", "--", "--safe-mode"],
            &["--prefill", "--safe-mode"],
            &["mcp", "--safe-mode"],
        ] {
            assert!(!safe_mode(&words(args)), "{args:?}");
        }
        assert_eq!(
            resume_flags(&words(&["--model", "m", "--safe-mode"])),
            "--model m --safe-mode"
        );
    }

    /// chunk-ht86dyvc.js: `--messaging-socket-path <path>` names an interactive launch's inbox,
    /// in either spelling and whatever its value looks like; the last one counts, a launch
    /// without the option names none, and other uses parse as they did.
    #[test]
    fn the_messaging_socket_path_names_the_shells_inbox() {
        let pipe = r"\\.\pipe\inbox";
        for (args, want) in [
            (&["--messaging-socket-path", pipe][..], Some(pipe)),
            (&["--messaging-socket-path=-x"][..], Some("-x")),
            (&["--messaging-socket-path", ""][..], Some("")),
            (
                &[
                    "--messaging-socket-path",
                    "a",
                    "--model",
                    "m",
                    "--messaging-socket-path",
                    pipe,
                ],
                Some(pipe),
            ),
            (
                &["--prefill", "hi", "--messaging-socket-path", pipe],
                Some(pipe),
            ),
            (&[][..], None),
        ] {
            let Ok(Invocation::Interactive { messaging, .. }) = parsed(args) else {
                panic!("{args:?}: expected a shell");
            };
            assert_eq!(messaging.as_deref(), want, "{args:?}");
        }
        assert!(matches!(
            parsed(&["--messaging-socket-path"]),
            Err(UsageError::MissingValue("--messaging-socket-path <path>"))
        ));
        let print = ["-p", "hi", "--messaging-socket-path", pipe];
        assert!(!matches!(
            parsed(&print),
            Ok(Invocation::Interactive { .. })
        ));
    }

    #[test]
    fn the_messaging_path_and_draft_keep_option_like_values_verbatim() {
        for value in ["-pc", "--ax-screen-reader", "--messaging-socket-path"] {
            let args = ["--messaging-socket-path", value];
            let Ok(Invocation::Interactive { messaging, .. }) = parsed(&args) else {
                panic!("missing path {value}");
            };
            assert_eq!(messaging.as_deref(), Some(value));
        }
        let args = [
            "--prefill",
            "--messaging-socket-path",
            "--messaging-socket-path",
            r"\\.\pipe\x",
        ];
        let Ok(Invocation::Interactive {
            messaging, prefill, ..
        }) = parsed(&args)
        else {
            panic!("missing draft");
        };
        assert_eq!(prefill.as_deref(), Some("--messaging-socket-path"));
        assert_eq!(messaging.as_deref(), Some(r"\\.\pipe\x"));
    }

    #[test]
    fn the_screen_reader_flag_can_be_literal_draft_text() {
        let args = ["--prefill", "--ax-screen-reader"];
        let Ok(Invocation::Interactive { prefill, .. }) = parsed(&args) else {
            panic!("expected a shell with a draft");
        };
        assert_eq!(prefill.as_deref(), Some("--ax-screen-reader"));
        assert!(!screen_reader(&args.map(OsString::from)));
        assert!(screen_reader(
            &["--prefill", "--", "--ax-screen-reader"].map(OsString::from)
        ));
    }

    #[test]
    fn the_prefill_text_is_the_launch_draft() {
        // fixtures/terminal/prefill-at-launch-120x40.json: --prefill fills the draft;
        // --prefill-b64 alone leaves it empty.
        for (args, want) in [
            (&["--prefill", "hello"][..], Some("hello")),
            (&["--prefill", "-cp"][..], Some("-cp")),
            (&["--prefill-b64", "-cpA"][..], None),
            (
                &[
                    "--model",
                    "claude-opus-5-5",
                    "--prefill",
                    "first line\nsecond line",
                ][..],
                Some("first line\nsecond line"),
            ),
            (&["--prefill-b64", "aGVsbG8gd29ybGQ"][..], None),
            (&["--prefill", ""][..], None),
        ] {
            let Ok(Invocation::Interactive { prefill, .. }) = parsed(args) else {
                panic!("expected an interactive launch for {args:?}");
            };
            assert_eq!(prefill.as_deref(), want, "{args:?}");
        }
        let Ok(Invocation::Interactive { model, .. }) =
            parsed(&["--model", "claude-opus-5-5", "--prefill", "x"])
        else {
            panic!("expected an interactive launch");
        };
        assert_eq!(model.as_deref(), Some("claude-opus-5-5"));
        // Print mode has no draft: the option is accepted and does nothing there.
        assert!(matches!(
            parsed(&["-p", "hi", "--prefill", "x"]),
            Ok(Invocation::Print(_))
        ));
        assert!(matches!(
            parsed(&["--prefill"]),
            Err(UsageError::MissingValue("--prefill <text>"))
        ));
    }

    #[test]
    fn interactive_strict_mcp_config_comes_from_the_parser() {
        for (args, want) in [
            (&["--strict-mcp-config"][..], true),
            (&["--mcp-config", "config.json"][..], false),
            (&["--strict-mcp-config", "--model", "opus"][..], true),
        ] {
            let Ok(Invocation::Interactive {
                strict_mcp_config, ..
            }) = parsed(args)
            else {
                panic!("expected an interactive launch for {args:?}");
            };
            assert_eq!(strict_mcp_config, want, "{args:?}");
        }
    }

    #[test]
    fn interactive_mcp_refusals_match_print() {
        for args in [
            &["--mcp-config=path"][..],
            &["--mcp-config"],
            &["--mcp-config", "a", "b"],
            &["--mcp-config", " {}"],
            &["--mcp-config", "a", "--mcp-config", "b"],
        ] {
            let message = |words: &[&str]| match parsed(words) {
                Ok(Invocation::Refused {
                    message, status: 1, ..
                }) => message,
                _ => panic!("expected refusal for {words:?}"),
            };
            assert_eq!(
                message(args),
                message(&[&["-p", "Hello"][..], args].concat())
            );
        }
    }

    /// `--plugin-dir` takes one folder, in the measured print lists
    /// (fixtures/extensions/plugin-dir-print.json) and alone in an interactive launch
    /// (plugin-dir-120x40.json).
    #[test]
    fn plugin_dir_takes_a_folder_in_print_and_interactive_launches() {
        let prompt = "Reply with one line.";
        let list = [
            "-p",
            prompt,
            "--plugin-dir",
            "./c10-plugin",
            "--output-format",
            "stream-json",
            "--verbose",
        ];
        for args in [&list[..4], &list[..]] {
            let Ok(Invocation::Print(options)) = parsed(args) else {
                panic!("a print launch: {args:?}")
            };
            assert_eq!(options.plugin_dirs, ["./c10-plugin"]);
            assert_eq!(options.prompt.as_deref(), Some(prompt));
        }
        let Ok(Invocation::Interactive { plugin_dirs, .. }) =
            parsed(&["--plugin-dir", "./c10-plugin"])
        else {
            panic!("an interactive launch")
        };
        assert_eq!(plugin_dirs, ["./c10-plugin"]);
        assert!(matches!(
            parsed(&["-p", prompt, "--plugin-dir"]),
            Ok(Invocation::Unsupported)
        ));
    }

    /// `--add-dir` takes every following word that is not an option, in print mode
    /// (fixtures/authorization/read-outside-add-dir-print.json) and in an interactive launch with
    /// `--permission-mode default` (read-outside-prompt-120x40.json, cases[1]); without a value
    /// it is the parser's missing-value error.
    #[test]
    fn add_dir_takes_directories_in_print_and_interactive_launches() {
        let Ok(Invocation::Print(options)) = parsed(&[
            "-p",
            "Read the outside notes.",
            "--add-dir",
            r"D:\p\outside",
            r"D:\p\more",
            "--output-format",
            "json",
        ]) else {
            panic!("a print launch")
        };
        assert_eq!(
            options.permissions.directories,
            [r"D:\p\outside", r"D:\p\more"]
        );
        assert_eq!(options.output, OutputFormat::Json);
        assert_eq!(options.prompt.as_deref(), Some("Read the outside notes."));
        let Ok(Invocation::Interactive { permissions, .. }) =
            parsed(&["--permission-mode", "default", "--add-dir", r"D:\p\outside"])
        else {
            panic!("an interactive launch")
        };
        assert_eq!(permissions.directories, [r"D:\p\outside"]);
        assert_eq!(permissions.mode, Some(Mode::Default));
        assert!(matches!(
            parsed(&["--add-dir"]),
            Err(UsageError::MissingValue(ADD_DIR))
        ));
        assert!(matches!(
            parsed(&["--add-dir", "x", "--permission-mode", "bypassPermissions"]),
            Ok(Invocation::Interactive { permissions, .. })
                if permissions.mode == Some(Mode::BypassPermissions) && permissions.directories == ["x"]
        ));
    }

    /// fixtures/authorization/bash-failures-120x40.json and bash-process-control-120x40.json launch
    /// the shell with `--permission-mode default --allowedTools Bash`: an interactive launch in
    /// the default mode whose rules allow Bash, in either order, with either spelling, beside
    /// `--add-dir`. Without a value it is the parser's missing-value error.
    #[test]
    fn allowed_tools_start_the_shell_with_their_rules() {
        let launch = |args: &[&str]| match parsed(args) {
            Ok(Invocation::Interactive { permissions, .. }) => permissions,
            _ => panic!("{args:?}: an interactive launch"),
        };
        let fixture = launch(&["--permission-mode", "default", "--allowedTools", "Bash"]);
        assert_eq!(fixture.mode, Some(Mode::Default));
        assert_eq!(fixture.allow, [Rule::parse("Bash").unwrap()]);
        let reversed = launch(&[
            "--allowed-tools",
            "Bash(git *)",
            "Read",
            "--permission-mode",
            "default",
        ]);
        assert_eq!(
            reversed.allow,
            [
                Rule::parse("Bash(git *)").unwrap(),
                Rule::parse("Read").unwrap()
            ]
        );
        assert_eq!(reversed.mode, Some(Mode::Default));
        let alone = launch(&["--allowedTools", "Bash,Read"]);
        assert_eq!(alone.mode, None);
        assert_eq!(alone.allow.len(), 2);
        let with_dir = launch(&["--add-dir", r"D:\p\outside", "--allowedTools", "Bash"]);
        assert_eq!(with_dir.directories, [r"D:\p\outside"]);
        assert_eq!(with_dir.allow, [Rule::parse("Bash").unwrap()]);
        assert!(matches!(
            parsed(&["--permission-mode", "default", "--allowedTools"]),
            Err(UsageError::MissingValue(ALLOWED_TOOLS))
        ));
        assert!(matches!(
            parsed(&[
                "--permission-mode",
                "bypassPermissions",
                "--allowedTools",
                "Bash"
            ]),
            Ok(Invocation::Interactive { permissions, .. })
                if permissions.mode == Some(Mode::BypassPermissions) && permissions.allow.len() == 1
        ));
        assert!(matches!(
            parsed(&["--allowedTools", "Bash", "-p", "x"]),
            Ok(Invocation::Print(_))
        ));
        // A print option after them makes it a print launch, whatever mode comes first (the
        // parity check of 3dbc2f3, evidence 59e84004-62b1-43e6-8509-a3f22015d2aa, x1: the
        // comparator answers this argv).
        let print = |args: &[&str]| match parsed(args) {
            Ok(Invocation::Print(options)) => options,
            _ => panic!("{args:?}: a print launch"),
        };
        let plan = print(&[
            "--permission-mode",
            "plan",
            "--allowedTools",
            "Bash",
            "-p",
            "Say ok.",
            "--output-format",
            "json",
        ]);
        assert_eq!(plan.permissions.mode, Some(Mode::Plan));
        assert_eq!(plan.permissions.allow, [Rule::parse("Bash").unwrap()]);
        assert_eq!(plan.prompt.as_deref(), Some("Say ok."));
        assert_eq!(plan.output, OutputFormat::Json);
        let with_dir = print(&[
            "--permission-mode",
            "plan",
            "--add-dir",
            r"D:\p\outside",
            "-p",
            "x",
        ]);
        assert_eq!(with_dir.permissions.mode, Some(Mode::Plan));
        assert_eq!(with_dir.permissions.directories, [r"D:\p\outside"]);
    }

    /// The panel fixture's interactive argv (fixtures/settings/permissions-panel-120x40.json,
    /// `--allowedTools "Bash(echo cli-allow)" --disallowedTools "Bash(echo cli-deny)"`) opens the
    /// shell with the command-line rules, and `--permission-mode default` goes with `--model`
    /// (add-dir-120x40-and-print.json, session-default-mode; evidence
    /// aee0dd99-94c1-454d-9b45-46b9230430c2, cli and ad-default). A missing value is the parser's
    /// error, and a second Model is unsupported.
    #[test]
    fn an_interactive_launch_takes_the_rule_options_and_a_model() {
        let Ok(Invocation::Interactive {
            permissions, model, ..
        }) = parsed(&[
            "--allowedTools",
            "Bash(echo cli-allow)",
            "--disallowedTools",
            "Bash(echo cli-deny)",
        ])
        else {
            panic!("an interactive launch")
        };
        let rule = |text| Rule::parse(text).unwrap();
        assert_eq!(permissions.allow, [rule("Bash(echo cli-allow)")]);
        assert_eq!(permissions.deny, [rule("Bash(echo cli-deny)")]);
        assert_eq!(permissions.mode, None);
        assert_eq!(model, None);
        let Ok(Invocation::Interactive {
            permissions, model, ..
        }) = parsed(&[
            "--permission-mode",
            "default",
            "--model",
            "claude-opus-5-5",
            "--add-dir",
            r"D:\p\extraA",
        ])
        else {
            panic!("an interactive launch")
        };
        assert_eq!(permissions.mode, Some(Mode::Default));
        assert_eq!(permissions.directories, [r"D:\p\extraA"]);
        assert_eq!(model.as_deref(), Some("claude-opus-5-5"));
        assert!(matches!(
            parsed(&["--allowed-tools"]),
            Err(UsageError::MissingValue(ALLOWED_TOOLS))
        ));
        assert!(matches!(
            parsed(&["--disallowed-tools", "Read", "--model"]),
            Err(UsageError::MissingValue(help::MODEL))
        ));
        assert!(matches!(
            parsed(&["--allowedTools", "Read", "--model", "a", "--model", "b"]),
            Ok(Invocation::Unsupported)
        ));
        assert!(matches!(
            parsed(&[
                "--allowedTools",
                "Read",
                "--permission-mode",
                "bypassPermissions"
            ]),
            Ok(Invocation::Interactive { permissions, .. })
                if permissions.mode == Some(Mode::BypassPermissions) && permissions.allow.len() == 1
        ));
    }

    fn assert_interactive_permission_mode(value: &str, mode: Mode) {
        let flag = ["--permission-mode", value];
        let Ok(Invocation::Interactive { permissions, .. }) = parsed(&flag) else {
            panic!("{flag:?}: an interactive launch");
        };
        assert_eq!(permissions.mode, Some(mode));

        let options = [
            "--model",
            "claude-opus-5-5",
            "--add-dir",
            r"D:\p\outside",
            "--allowed-tools",
            "Read",
            "--disallowedTools",
            "WebSearch",
            "--disable-slash-commands",
            "--plugin-dir",
            "./local-plugin",
        ];
        for args in [
            [&flag[..], &options].concat(),
            [&options[..], &flag].concat(),
        ] {
            let Ok(Invocation::Interactive {
                model,
                permissions,
                slash_commands,
                plugin_dirs,
                ..
            }) = parsed(&args)
            else {
                panic!("{args:?}: an interactive launch");
            };
            assert_eq!(permissions.mode, Some(mode), "{args:?}");
            assert_eq!(model.as_deref(), Some("claude-opus-5-5"));
            assert_eq!(permissions.directories, [r"D:\p\outside"]);
            assert_eq!(permissions.allow, [Rule::parse("Read").unwrap()]);
            assert_eq!(permissions.deny, [Rule::parse("WebSearch").unwrap()]);
            assert!(!slash_commands);
            assert_eq!(plugin_dirs, ["./local-plugin"]);
        }
    }

    #[test]
    fn interactive_permission_mode_accept_edits() {
        assert_interactive_permission_mode("acceptEdits", Mode::AcceptEdits);
    }

    #[test]
    fn interactive_permission_mode_plan() {
        assert_interactive_permission_mode("plan", Mode::Plan);
    }

    #[test]
    fn interactive_permission_mode_dont_ask() {
        assert_interactive_permission_mode("dontAsk", Mode::DontAsk);
    }

    #[test]
    fn interactive_permission_mode_session_options() {
        let id = "3b9c2f4e-8a1d-4c6b-9e7f-1a2b3c4d5e6f";
        for (options, expected) in [
            (vec!["--resume", id], Reopen::Resume(id.into())),
            (vec!["--continue"], Reopen::Continue),
            (vec!["--session-id", id], Reopen::Named(id.into())),
            (
                vec!["-c", "--fork-session", "--session-id", id],
                Reopen::Fork {
                    source: Box::new(Reopen::Continue),
                    id: Some(id.into()),
                },
            ),
        ] {
            for (value, mode) in [
                ("acceptEdits", Mode::AcceptEdits),
                ("plan", Mode::Plan),
                ("dontAsk", Mode::DontAsk),
            ] {
                let flag = ["--permission-mode", value];
                for args in [
                    [&flag[..], &options].concat(),
                    [&options[..], &flag].concat(),
                ] {
                    let Ok(Invocation::Interactive {
                        permissions,
                        reopen,
                        ..
                    }) = parsed(&args)
                    else {
                        panic!("{args:?}: an interactive launch");
                    };
                    assert_eq!(permissions.mode, Some(mode));
                    assert_eq!(reopen, expected, "{args:?}");
                }
            }
        }
    }

    #[test]
    fn print_skip_permissions_aliases_share_precedence_and_restrictions() {
        use crate::domain::permission::{Policy, Source, SourceSettings};

        let disabled = SourceSettings {
            disable_bypass: true,
            ..SourceSettings::default()
        };
        for flags in [
            &["--dangerously-skip-permissions"][..],
            &["--yolo"],
            &["--yolo", "--dangerously-skip-permissions"],
        ] {
            for mode in [None, Some(Mode::Plan)] {
                let mut args = flags.to_vec();
                args.extend(["-p", "hello"]);
                if mode.is_some() {
                    args.extend(["--permission-mode", "plan"]);
                }
                let Ok(Invocation::Print(options)) = parsed(&args) else {
                    panic!("{args:?}: expected print mode");
                };
                let launch = &options.permissions;
                assert!(launch.skip);
                assert_eq!(launch.mode, mode);
                assert_eq!(Policy::new(launch, &[], true).mode, Mode::BypassPermissions);
                assert_eq!(
                    Policy::new(launch, &[(Source::User, &disabled)], true).mode,
                    mode.unwrap_or(Mode::Default)
                );
            }
        }
    }

    #[test]
    fn help_lists_yolo_directly_after_skip_permissions() {
        let help = help::render(help::PIPED_WIDTH);
        let mut options = help.lines().filter(|s| s.starts_with("  --"));
        assert!(options.any(|s| s.starts_with("  --dangerously-skip-permissions ")));
        let alias = options.next().unwrap();
        assert_eq!(
            alias.strip_prefix("  --yolo ").unwrap().trim(),
            "Same as --dangerously-skip-permissions."
        );
        assert!(!is_unknown_option("--yolo"));
    }

    #[test]
    fn interactive_bypass_permissions() {
        assert_interactive_permission_mode("bypassPermissions", Mode::BypassPermissions);
        assert!(matches!(
            parsed(&["--continue", "--permission-mode", "bypassPermissions"]),
            Ok(Invocation::Interactive { permissions, reopen: Reopen::Continue, .. })
                if permissions.mode == Some(Mode::BypassPermissions)
        ));
        for flag in ["--yolo", "--dangerously-skip-permissions"] {
            for args in [
                &[flag][..],
                &[flag, "--permission-mode", "plan"],
                &["--dangerously-skip-permissions", flag],
            ] {
                let Ok(Invocation::Interactive { permissions, .. }) = parsed(args) else {
                    panic!("{args:?}");
                };
                assert!(permissions.skip);
                let mode = args.contains(&"plan").then_some(Mode::Plan);
                assert_eq!(permissions.mode, mode);
            }
        }
    }

    #[test]
    fn interactive_permission_mode_errors_and_refusals() {
        for args in [
            &["--permission-mode", "unknown"][..],
            &["--model", "claude-opus-5-5", "--permission-mode", "unknown"],
        ] {
            let Err(error) = parsed(args) else {
                panic!("{args:?}: an invalid choice");
            };
            assert_eq!(
                error.to_string(),
                "error: option '--permission-mode <mode>' argument 'unknown' is invalid. Allowed choices are acceptEdits, bypassPermissions, manual, dontAsk, plan."
            );
        }
    }

    fn reopen_of(args: &[&str]) -> Option<Reopen> {
        match parsed(args).unwrap_or_else(|error| panic!("{args:?}: {error}")) {
            Invocation::Print(options) => Some(options.reopen),
            Invocation::Interactive { reopen, .. } => Some(reopen),
            _ => None,
        }
    }

    /// fixtures/sessions/print-continue.json, print-resume.json, print-resume-by-title.json and
    /// print-session-id.json: `-c`, `--resume <value>`, `--resume` without a value and
    /// `--session-id <id>` join the print lists in any position, once. Interactive `--continue`
    /// and `--resume <id>` can also take `--model`. Both of `-c` and `--resume`, or either
    /// twice, are not implemented yet. Bare interactive `--resume` opens the picker
    /// (fixtures/sessions/resume-picker-and-continue-120x40.json, launch 3).
    #[test]
    fn print_session_options_parse_in_the_print_lists() {
        let resume = |id: &str| Some(Reopen::Resume(id.to_owned()));
        let u = "3b9c2f4e-8a1d-4c6b-9e7f-1a2b3c4d5e6f";
        let named = Some(Reopen::Named(u.to_owned()));
        let cases: [(&[&str], Option<Reopen>); 16] = [
            (&["-p", "x"], Some(Reopen::New)),
            (
                &["-c", "-p", "x", "--output-format", "json"],
                Some(Reopen::Continue),
            ),
            (&["-p", "x", "--continue"], Some(Reopen::Continue)),
            (&["--resume", "S1", "-p", "x"], resume("S1")),
            (
                &["-p", "x", "-r", "not-a-session", "--output-format", "json"],
                resume("not-a-session"),
            ),
            (&["--resume", "-p", "x"], Some(Reopen::Pick)),
            (&["-p", "x", "--resume"], Some(Reopen::Pick)),
            (&["--session-id", u, "-p", "x"], named.clone()),
            (&["--session-id", u], named),
            (&["-c", "--resume", "S1", "-p", "x"], None),
            (&["-c", "-c", "-p", "x"], None),
            (&["--continue"], Some(Reopen::Continue)),
            (&["-c"], Some(Reopen::Continue)),
            (&["--resume", "S1"], resume("S1")),
            (&["--resume"], Some(Reopen::Pick)),
            (&["--no-session-persistence", "-p", "x"], Some(Reopen::New)),
        ];
        for (args, expected) in cases {
            assert_eq!(reopen_of(args), expected, "{args:?}");
        }
        let refusal = |args: &[&str]| match parsed(args) {
            Ok(Invocation::Refused {
                message,
                status: 1,
                set_up: false,
            }) => Some(message),
            _ => None,
        };
        for (args, message) in [
            (&["--session-id", "x", "-p", "y"][..], INVALID_SESSION_ID),
            (&["--session-id", u, "-c", "-p", "y"], SESSION_ID_NEEDS_FORK),
            (
                &["--resume", u, "--session-id", u, "-p", "y"],
                SESSION_ID_NEEDS_FORK,
            ),
        ] {
            assert_eq!(refusal(args).as_deref(), Some(message), "{args:?}");
        }
        // Without `-p`, the shell's refusals.
        for (args, expected) in [
            (&["--session-id", "x"][..], INVALID_SESSION_ID),
            (&["--no-session-persistence"], PERSISTENCE_NEEDS_PRINT),
        ] {
            let Ok(Invocation::ShellRefused { message }) = parsed(args) else {
                panic!("{args:?}: not a shell refusal");
            };
            assert_eq!(message, expected, "{args:?}");
        }
        let Ok(Invocation::Print(options)) = parsed(&[
            "-p",
            "x",
            "--name",
            "Alpha title",
            "--no-session-persistence",
        ]) else {
            panic!("not a print list");
        };
        assert_eq!(options.name.as_deref(), Some("Alpha title"));
        assert!(!options.persist);
    }
}
