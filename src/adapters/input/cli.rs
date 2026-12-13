//! The root command line: what an argument list asks for, the diagnostics it can earn, and how a
//! query's answer reaches stdout.

mod help;
mod hidden;
pub mod plugin;
mod suggest;
mod terminal;

use std::ffi::OsString;
use std::fmt;
use std::io::{self, IsTerminal, Write};
use std::path::Path;
use std::process::ExitCode;

use serde_json::{json, Map, Value};

use super::{print, selection};
use crate::adapters::output::temporary;
use crate::application::chat::{Access, Source};
use crate::domain::permission::{Launch, Mode, Rule};
use crate::domain::plugin::Scope;

/// The commit `build.rs` found in the package's git metadata; empty for a build without it.
const BUILD_COMMIT: &str = env!("RYUZI_BUILD_COMMIT");

/// A root request.
pub enum Invocation {
    Accounts(Vec<String>),
    Combo(Vec<String>),
    /// The version line, followed with `verbose` by the build commit line.
    Version {
        verbose: bool,
    },
    Help,
    /// No arguments, only `--disable-slash-commands`, only `--model` and its value, only
    /// `--continue` or `--resume <id>`, or only `--plugin-dir` options: the interactive shell,
    /// with or without its commands, the Model the option names, the Session it opens and the
    /// plugin folders it loads.
    Interactive {
        slash_commands: bool,
        model: Option<String>,
        /// `--permission-mode`.
        permissions: Launch,
        reopen: Reopen,
        plugin_dirs: Vec<String>,
    },
    /// One prompt, answered on stdout in a Session.
    Print(PrintOptions),
    /// A start-up check of an option failed, of one hidden from help or of print mode's input
    /// format: `message` on stderr, nothing on stdout, and `status`. With `set_up`, the comparator
    /// checks after start-up has set up its temporary directory.
    Refused {
        message: String,
        status: u8,
        set_up: bool,
    },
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
    /// `plugin marketplace add <source>`: a directory marketplace.
    MarketplaceAdd {
        source: String,
    },
    /// `plugin install <plugin>@<market>`, at the scope `--scope` names.
    PluginInstall {
        plugin: String,
        scope: Scope,
    },
    /// Not implemented yet; it must not report success.
    Unsupported,
}

/// `--remote` alone with stdout not on a terminal.
pub const CLOUD_NEEDS_TERMINAL: &str = hidden::CLOUD_NEEDS_TERMINAL;
/// `--rc` alone with stdout not on a terminal, in a Workspace no trust record trusts.
pub const REMOTE_CONTROL_UNTRUSTED: &str = hidden::REMOTE_CONTROL_UNTRUSTED;

#[derive(Default)]
pub struct TurnOptions {
    pub max_turns: Option<usize>,
    pub max_budget: Option<print::Usd>,
    pub combo_targets: Vec<crate::application::combo::Target>,
    pub fallback: Option<String>,
    pub effort: Option<String>,
    pub betas: Option<String>,
}

/// What `-p` was given besides stdin.
pub struct PrintOptions {
    pub limits: Box<TurnOptions>,
    pub account: Option<String>,
    /// The prompt argument, if there is one.
    pub prompt: Option<String>,
    /// The `--model` value, if there is one.
    pub model: Option<String>,
    pub output: OutputFormat,
    /// Whether the prompts are user records on stdin (`--input-format stream-json`).
    pub records: bool,
    pub verbose: bool,
    /// `--dangerously-skip-permissions`, `--permission-mode`, `--allowedTools` and
    /// `--disallowedTools`, and the `--add-dir` directories, as given.
    pub permissions: Launch,
    /// The system prompt options, their files not read yet.
    pub system: SystemPrompt,
    /// `-c` or `--resume <value>`.
    pub reopen: Reopen,
    /// The `--plugin-dir` folders, as given.
    pub plugin_dirs: Vec<String>,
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

/// The Session a launch opens.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Reopen {
    /// A new Session.
    #[default]
    New,
    /// `-c`, `--continue`: the working directory's newest Session.
    Continue,
    /// `-r <value>`, `--resume <value>`: the Session the value names.
    Resume(String),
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
    let args: Option<Vec<&str>> = args.iter().map(|arg| arg.to_str()).collect();
    let version = |verbose| Ok(Invocation::Version { verbose });
    let shell = |reopen| {
        Ok(Invocation::Interactive {
            slash_commands: true,
            model: None,
            permissions: Launch::default(),
            reopen,
            plugin_dirs: Vec::new(),
        })
    };
    match args.as_deref() {
        Some([]) => shell(Reopen::New),
        Some(["--disable-slash-commands"]) => Ok(Invocation::Interactive {
            slash_commands: false,
            model: None,
            permissions: Launch::default(),
            reopen: Reopen::New,
            plugin_dirs: Vec::new(),
        }),
        Some(args) if let Some(plugin_dirs) = plugin::dirs_only(args) => {
            Ok(Invocation::Interactive {
                slash_commands: true,
                model: None,
                permissions: Launch::default(),
                reopen: Reopen::New,
                plugin_dirs,
            })
        }
        Some(["--continue" | "-c"]) => shell(Reopen::Continue),
        Some(["--resume" | "-r", id]) if !id.is_empty() && !id.starts_with('-') => {
            shell(Reopen::Resume(id.to_string()))
        }
        // On the shell's command line only the default mode is accepted. The shell does start
        // in its settings' defaultMode (acceptEdits, plan or dontAsk; tui.rs), but a start mode
        // given by this flag (flag-over-user in
        // fixtures/settings/permission-default-mode-and-bypass-120x40.json) is not delivered and
        // is refused as an unsupported invocation (P20-default-mode-and-cycle.json,
        // narrowed.flagStart).
        Some(["--permission-mode", mode]) => match permission_mode(mode)? {
            Mode::Default => Ok(Invocation::Interactive {
                slash_commands: true,
                model: None,
                permissions: Launch {
                    mode: Some(Mode::Default),
                    ..Launch::default()
                },
                reopen: Reopen::New,
                plugin_dirs: Vec::new(),
            }),
            _ => Ok(Invocation::Unsupported),
        },
        Some(args) if interactive_launch(args).is_some() => {
            interactive_launch(args).expect("an interactive launch")
        }
        Some(["--model", model]) if !model.is_empty() && !model.starts_with('-') => {
            Ok(Invocation::Interactive {
                slash_commands: true,
                model: Some(model.to_string()),
                permissions: Launch::default(),
                reopen: Reopen::New,
                plugin_dirs: Vec::new(),
            })
        }
        Some(["--version" | "-v" | "-V"]) => version(false),
        // Only a version flag followed by --verbose adds the commit; the reverse order does not.
        Some(["--version" | "-v" | "-V", "--verbose"]) => version(true),
        Some(["--verbose", "--version"]) => version(false),
        // The version query wins over help in either order, and over one trailing operand.
        Some(["--version", "--help"] | ["--help", "--version"]) => version(false),
        Some(["--version", operand]) if !operand.starts_with('-') => version(false),
        Some(["--help" | "-h"]) => Ok(Invocation::Help),
        Some(["combo", rest @ ..]) => Ok(Invocation::Combo(
            rest.iter().map(|arg| arg.to_string()).collect(),
        )),
        Some(["auth", "status"] | ["auth", "status", "--json"]) => {
            Ok(Invocation::AuthStatus { text: false })
        }
        Some(["auth", "status", "--text"]) => Ok(Invocation::AuthStatus { text: true }),
        Some(
            ["auth", words @ ("login" | "use" | "rename" | "move" | "accounts" | "setup" | "quota"
            | "reset-credit" | "models" | "test"), rest @ ..],
        ) => Ok(Invocation::Accounts(
            std::iter::once(*words)
                .chain(rest.iter().copied())
                .map(str::to_owned)
                .collect(),
        )),
        Some(["auth", "logout", "openai", "--account", label, "--revoke"]) => {
            Ok(Invocation::Accounts(vec![
                "logout".into(),
                "openai".into(),
                "--account".into(),
                label.to_string(),
                "--revoke".into(),
            ]))
        }
        Some(["auth", "logout", p, "--account", label]) => Ok(Invocation::Accounts(vec![
            "logout".into(),
            p.to_string(),
            "--account".into(),
            label.to_string(),
        ])),
        Some(["auth", "logout", rest @ ..]) => Ok(auth_logout(rest)),
        Some(["plugin" | "plugins", rest @ ..]) => Ok(plugin::parse(rest)),
        // An unknown option does not stop the parser: a version option after it still answers,
        // and help is looked for among the unknown arguments before any of them is reported.
        Some([option, "--version"]) if is_unknown_option(option) => version(false),
        Some([option, "--help"]) if is_unknown_option(option) => Ok(Invocation::Help),
        Some(["--model"]) => Err(UsageError::MissingValue(help::MODEL)),
        Some(["--output-format"]) => Err(UsageError::MissingValue(help::OUTPUT_FORMAT)),
        Some([format]) if format.starts_with(OUTPUT_FORMAT_EQUALS) => invalid_choice(
            help::OUTPUT_FORMAT,
            OUTPUT_FORMATS,
            &format[OUTPUT_FORMAT_EQUALS.len()..],
        ),
        Some(args) if args.iter().any(|arg| matches!(*arg, "-p" | "--print")) => print(args),
        // An unknown option before operands, which the diagnostic does not mention.
        Some([option, operands @ ..])
            if is_unknown_option(option)
                && !operands.iter().any(|operand| operand.starts_with('-')) =>
        {
            Err(unknown_option(option))
        }
        // An operand that names no command, then an unknown option.
        Some([operand, option])
            if !operand.starts_with('-')
                && !hidden::may_name_command(operand)
                && is_unknown_option(option) =>
        {
            Err(unknown_option(option))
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

/// A print argument list, read as the comparator's parser reads it: `-p` once or more, or
/// `--print` once, at most one prompt argument, `--model` with a value, `-c` or `--resume` with a
/// value once (fixtures/sessions/print-continue.json, print-resume.json), and `--output-format`
/// and `--input-format` with a value each, in any order. Each format value is checked against its
/// choices as it is read, so the first invalid one is reported before the rest of the list is
/// looked at.
///
/// The stream-json lists are those the fixtures measure: `-p`, an optional prompt argument,
/// `--output-format stream-json` and `--verbose`; `-p --input-format stream-json --output-format
/// stream-json --verbose`; and the two without `--verbose` that are refused for it.
///
/// The forms the print fixtures leave out are not implemented yet: `--print` repeated, with `-p`
/// or with an output format other than text; two different output formats; a repeated input
/// format; stream-json or `--verbose` in any other list; `--model` repeated or with an empty
/// value; any other option, a value that looks like an option, more than one prompt argument,
/// and a prompt spelled like a command name, which the comparator's parser may hand to that
/// command.
fn print(args: &[&str]) -> Result<Invocation, UsageError> {
    let mut limits = TurnOptions::default();
    let refuse_option = |message: String| Invocation::Refused {
        message,
        status: 1,
        set_up: false,
    };
    let (mut flags, mut prompts, mut outputs, mut inputs) = (vec![], vec![], vec![], vec![]);
    let mut models = vec![];
    let mut account = None;
    let mut verbose = false;
    let mut permissions = Launch::default();
    let mut system = SystemPrompt::default();
    let mut reopens = vec![];
    let mut plugin_dirs = vec![];
    let mut words = args.iter().copied().peekable();
    while let Some(word) = words.next() {
        let (values, option, choices) = match word {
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
                let Some(limit) = print::Usd::budget(value) else {
                    return Ok(refuse_option(format!(
                        "error: option '{OPTION}' argument '{value}' is invalid. --max-budget-usd must be a number greater than 0"
                    )));
                };
                limits.max_budget = Some(limit);
                continue;
            }
            "--fallback-model" if limits.fallback.is_none() => {
                let value = words
                    .next()
                    .ok_or(UsageError::MissingValue("--fallback-model <model>"))?;
                // ADR 0034 covers a single selector. Never send a list as a literal Model ID.
                if value.trim().is_empty()
                    || value.starts_with('-')
                    || value.contains(',')
                    || value.chars().any(char::is_control)
                {
                    return Ok(refuse_option(
                        "Error: --fallback-model requires one model.".into(),
                    ));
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
                            _ => report(format!("Warning: Unknown --effort value '{value}' — ignoring it and using the default effort. Valid values: low, medium, high, xhigh, max, ultra.")),
                        }
                    }
                    "--betas"
                        if limits.betas.is_none()
                            && value
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"-_,.".contains(&b)) =>
                    {
                        limits.betas = Some(value.into())
                    }
                    _ => return Ok(Invocation::Unsupported),
                }
                continue;
            }
            "-p" | "--print" => {
                flags.push(word);
                continue;
            }
            "-c" | "--continue" => {
                reopens.push(Reopen::Continue);
                continue;
            }
            // `--resume` without a value, which the comparator answers with its own refusal, is
            // P14's (fixtures/sessions/print-resume-by-title.json).
            "-r" | "--resume" => match words.next() {
                Some(value) if !value.is_empty() && !value.starts_with('-') => {
                    reopens.push(Reopen::Resume(value.to_owned()));
                    continue;
                }
                _ => return Ok(Invocation::Unsupported),
            },
            "--verbose" => {
                verbose = true;
                continue;
            }
            "--dangerously-skip-permissions" => {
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
            // The system prompt options: each takes one value; the last one given counts.
            "--system-prompt"
            | "--system-prompt-file"
            | "--append-system-prompt"
            | "--append-system-prompt-file" => {
                let (slot, signature) = match word {
                    "--system-prompt" => (&mut system.replace, SYSTEM_PROMPT),
                    "--system-prompt-file" => (&mut system.replace_file, SYSTEM_PROMPT_FILE),
                    "--append-system-prompt" => (&mut system.append, APPEND_SYSTEM_PROMPT),
                    _ => (&mut system.append_file, APPEND_SYSTEM_PROMPT_FILE),
                };
                let value = words.next().ok_or(UsageError::MissingValue(signature))?;
                *slot = Some(value.to_owned());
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
            "--output-format" => (&mut outputs, help::OUTPUT_FORMAT, OUTPUT_FORMATS),
            "--input-format" => (&mut inputs, help::INPUT_FORMAT, INPUT_FORMATS),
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
    // Both, or one twice, are not measured.
    let reopen = match reopens.as_slice() {
        [] => Reopen::New,
        [one] => one.clone(),
        _ => return Ok(Invocation::Unsupported),
    };
    let long = match flags.as_slice() {
        ["--print"] => true,
        _ if flags.iter().all(|flag| *flag == "-p") => false,
        _ => return Ok(Invocation::Unsupported),
    };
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
    let stream_json = OutputFormat::StreamJson;
    // The stream-json lists are matched without the permission, system prompt and directory
    // options.
    let listed = without_launch_options(args);
    let (output, records) = match (listed.as_slice(), output, input, long) {
        (["-p", "--output-format", "stream-json"], ..) => (stream_json, false),
        (["-p", "--output-format", "stream-json", "--verbose"], ..) => (stream_json, false),
        (["-p", _, "--output-format", "stream-json", "--verbose"], ..) if prompt.is_some() => {
            (stream_json, false)
        }
        (
            ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose"],
            ..,
        ) => (stream_json, true),
        (["-p", "--input-format", "stream-json"], ..) => {
            return Ok(Invocation::Refused {
                message: STREAM_JSON_INPUT.to_owned(),
                status: 1,
                set_up: false,
            })
        }
        _ if verbose => return Ok(Invocation::Unsupported),
        (_, "text", "text", _) => (OutputFormat::Text, false),
        (_, "json", "text", false) => (OutputFormat::Json, false),
        _ => return Ok(Invocation::Unsupported),
    };
    Ok(Invocation::Print(PrintOptions {
        limits: Box::new(limits),
        account,
        prompt,
        model,
        output,
        records,
        verbose,
        permissions,
        system,
        reopen,
        plugin_dirs,
    }))
}

/// `args` without the permission, system prompt, `--add-dir` and `--plugin-dir` options and their
/// values, which do not change which output a list asks for.
fn without_launch_options<'a>(args: &[&'a str]) -> Vec<&'a str> {
    let mut kept = vec![];
    let mut words = args.iter().copied().peekable();
    while let Some(word) = words.next() {
        match word {
            "--dangerously-skip-permissions" => {}
            "--permission-mode"
            | "--account"
            | "--model"
            | "--effort"
            | "--betas"
            | "--max-turns"
            | "--max-budget-usd"
            | "--fallback-model"
            | "--system-prompt"
            | "--system-prompt-file"
            | "--append-system-prompt"
            | "--append-system-prompt-file"
            | "--plugin-dir" => {
                words.next();
            }
            "--allowedTools" | "--allowed-tools" | "--disallowedTools" | "--disallowed-tools"
            | "--add-dir" => while words.next_if(|value| !value.starts_with('-')).is_some() {},
            word => kept.push(word),
        }
    }
    kept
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
const LAUNCH_OPTIONS: [&str; 6] = [
    "--add-dir",
    "--permission-mode",
    "--allowedTools",
    "--allowed-tools",
    "--disallowedTools",
    "--disallowed-tools",
];

/// An interactive launch with `--permission-mode`, `--add-dir`, `--allowedTools`,
/// `--disallowedTools` and `--model` once, in any order and with at least one of the first four:
/// the shell, in the default mode only (as a launch with `--permission-mode` alone), with the
/// directories to ask about (fixtures/authorization/read-outside-prompt-120x40.json, cases[1] and
/// cases[2]), the command-line rules (fixtures/settings/permissions-panel-120x40.json, its argv;
/// fixtures/authorization/bash-failures-120x40.json and bash-process-control-120x40.json:
/// `--permission-mode default --allowedTools Bash`) and the Model (add-dir-120x40-and-print.json,
/// session-default-mode; evidence aee0dd99-94c1-454d-9b45-46b9230430c2, ad-default). Each option
/// takes its values as print mode's parser takes them. Arguments with any other word, such as
/// `-p` after them, are not this launch, whatever its options say: its refusals (a missing
/// value, another mode, a second Model) stand only once every word is read.
fn interactive_launch(args: &[&str]) -> Option<Result<Invocation, UsageError>> {
    if !args.iter().any(|arg| LAUNCH_OPTIONS.contains(arg)) {
        return None;
    }
    let mut permissions = Launch::default();
    let mut model = None;
    let mut refusal = None;
    let mut refuse = |outcome: Result<Invocation, UsageError>| {
        refusal.get_or_insert(outcome);
    };
    let mut words = args.iter().copied().peekable();
    while let Some(word) = words.next() {
        match word {
            "--add-dir" => match directories(&mut words) {
                Ok(values) => permissions.directories.extend(values),
                Err(error) => refuse(Err(error)),
            },
            "--allowedTools" | "--allowed-tools" | "--disallowedTools" | "--disallowed-tools" => {
                if let Err(error) = tool_rules(word, &mut words, &mut permissions) {
                    refuse(Err(error));
                }
            }
            "--permission-mode" => match words.next().map(permission_mode) {
                Some(Ok(Mode::Default)) => permissions.mode = Some(Mode::Default),
                Some(Ok(_)) => refuse(Ok(Invocation::Unsupported)),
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
            _ => return None,
        }
    }
    Some(refusal.unwrap_or(Ok(Invocation::Interactive {
        slash_commands: true,
        model,
        permissions,
        reopen: Reopen::New,
        plugin_dirs: Vec::new(),
    })))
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
    let store = crate::adapters::output::credentials::Protected::open();
    let accounts = |id: &str| store.accounts(id).unwrap_or_default();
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
        for access in access {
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
                    lines.push_str(&format!(
                        "  {selected} {} {} ({})\n",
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
                entry.insert("accounts".into(),Value::Array(rows.into_iter().map(|row|json!({
                    "id":row.id,"label":row.label,"default":row.default,"authMethod":row.method,
                    "source":"saved"
                })).collect()));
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
/// print mode reads its input, after which start-up sets up the temporary directory. Without a
/// prompt the use is refused; with one it would start a session in a hosted environment, which
/// Ryuzi does not have (ADR 0022). With no prompt argument and stdin on a terminal it is not
/// implemented yet.
pub fn environment(prompt: Option<String>) -> ExitCode {
    if prompt.is_none() && io::stdin().is_terminal() {
        return unsupported();
    }
    let prompt = print::read_input(prompt.as_deref());
    temporary::create_directory();
    match print::is_blank(&prompt) {
        true => refuse(hidden::ENVIRONMENT_NEEDS_PROMPT, 1),
        false => refuse(&hidden::unavailable("--environment"), 1),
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
    let mut text = format!("{} (Ryuzi)\n", env!("CARGO_PKG_VERSION"));
    if verbose && !BUILD_COMMIT.is_empty() {
        text.push_str(&format!("Commit: {BUILD_COMMIT}\n"));
    }
    text
}

/// Root help, laid out for the terminal stdout is attached to, or 80 columns wide otherwise.
pub fn help() -> String {
    help::render(terminal::stdout_columns().unwrap_or(help::PIPED_WIDTH))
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
/// `--name` no option has; or a short word no option has whose first letter starts no combined
/// word, such as `-x`, `-1` or `-hv`. Options hidden from help are known.
fn is_unknown_option(arg: &str) -> bool {
    if let Some(long) = arg.strip_prefix("--") {
        let name = long.split('=').next().unwrap_or_default();
        return !name.is_empty() && !is_option(&arg[..2 + name.len()]);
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

#[cfg(test)]
mod tests {
    use super::*;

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
            parsed(&["--add-dir", "x", "--permission-mode", "plan"]),
            Ok(Invocation::Unsupported)
        ));
    }

    /// fixtures/authorization/bash-failures-120x40.json and bash-process-control-120x40.json launch
    /// the shell with `--permission-mode default --allowedTools Bash`: an interactive launch in
    /// the default mode whose rules allow Bash, in either order, with either spelling, beside
    /// `--add-dir`. Without a value it is the parser's missing-value error; another mode is not
    /// implemented yet.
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
            parsed(&["--permission-mode", "plan", "--allowedTools", "Bash"]),
            Ok(Invocation::Unsupported)
        ));
        assert!(matches!(
            parsed(&["--allowedTools", "Bash", "-p", "x"]),
            Ok(Invocation::Print(_))
        ));
        // A print option after them makes it a print launch, whatever mode comes first (the P24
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
    /// error, and another mode or a second Model is not supported.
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
            parsed(&["--allowedTools", "Read", "--permission-mode", "plan"]),
            Ok(Invocation::Unsupported)
        ));
    }

    fn reopen_of(args: &[&str]) -> Option<Reopen> {
        match parsed(args).unwrap_or_else(|error| panic!("{args:?}: {error}")) {
            Invocation::Print(options) => Some(options.reopen),
            Invocation::Interactive { reopen, .. } => Some(reopen),
            _ => None,
        }
    }

    /// fixtures/sessions/print-continue.json and print-resume.json: `-c` and `--resume <value>`
    /// join the print lists in any position, once; interactive `--continue` and `--resume <id>`
    /// stand alone. A bare `--resume` (P14's picker and refusal), both options, or either twice,
    /// are not implemented yet.
    #[test]
    fn print_session_options_parse_in_the_print_lists() {
        let resume = |id: &str| Some(Reopen::Resume(id.to_owned()));
        let cases: [(&[&str], Option<Reopen>); 12] = [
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
            (&["--resume", "-p", "x"], None),
            (&["-c", "--resume", "S1", "-p", "x"], None),
            (&["-c", "-c", "-p", "x"], None),
            (&["--continue"], Some(Reopen::Continue)),
            (&["-c"], Some(Reopen::Continue)),
            (&["--resume", "S1"], resume("S1")),
            (&["--resume"], None),
        ];
        for (args, expected) in cases {
            assert_eq!(reopen_of(args), expected, "{args:?}");
        }
    }
}
