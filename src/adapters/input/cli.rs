//! The root command line: what an argument list asks for, the diagnostics it can earn, and how a
//! query's answer reaches stdout.

mod help;
mod suggest;
mod terminal;

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Write};
use std::process::ExitCode;

/// The commit `build.rs` found in the package's git metadata; empty for a build without it.
const BUILD_COMMIT: &str = env!("RYUZI_BUILD_COMMIT");

/// A root request.
pub enum Invocation {
    /// The version line, followed with `verbose` by the build commit line.
    Version {
        verbose: bool,
    },
    Help,
    /// No arguments: the interactive shell.
    Interactive,
    /// One prompt, answered on stdout without a session.
    Print(PrintOptions),
    /// Not implemented yet; it must not report success.
    Unsupported,
}

/// What `-p` was given besides the prompt on stdin.
pub struct PrintOptions {
    /// The prompt argument, if there is one.
    pub prompt: Option<String>,
    pub output: OutputFormat,
}

/// How the reply reaches stdout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    /// The reply's text and LF.
    Text,
    /// One compact JSON result object and LF.
    Json,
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
    match args.as_deref() {
        Some([]) => Ok(Invocation::Interactive),
        Some(["--version" | "-v" | "-V"]) => version(false),
        // Only a version flag followed by --verbose adds the commit; the reverse order does not.
        Some(["--version" | "-v" | "-V", "--verbose"]) => version(true),
        Some(["--verbose", "--version"]) => version(false),
        // The version query wins over help in either order, and over one trailing operand.
        Some(["--version", "--help"] | ["--help", "--version"]) => version(false),
        Some(["--version", operand]) if !operand.starts_with('-') => version(false),
        Some(["--help" | "-h"]) => Ok(Invocation::Help),
        Some(["--model"]) => Err(UsageError::MissingValue(help::MODEL)),
        Some(["--output-format"]) => Err(UsageError::MissingValue(help::OUTPUT_FORMAT)),
        Some(args) if args.iter().any(|arg| matches!(*arg, "-p" | "--print")) => print(args),
        // An unknown option, alone or before one operand, which the diagnostic does not mention.
        Some([option, operands @ ..])
            if operands.len() <= 1
                && !operands.iter().any(|operand| operand.starts_with('-'))
                && is_unknown_option(option) =>
        {
            Err(UsageError::UnknownOption {
                option: option.to_string(),
                suggestions: suggest::closest(option, help::suggestion_candidates()),
            })
        }
        _ => Ok(Invocation::Unsupported),
    }
}

/// The cleared print argument lists, in this order only: `-p` alone, `-p` and one prompt
/// argument, and `-p`, a prompt argument and `--output-format json`; and `-p` followed by a format
/// option whose value is not one of its choices. Every other argument list with `-p` or `--print`
/// is not implemented yet: another spelling or order, a repeated option, any valid format after
/// `-p`, and a format option without its value.
fn print(args: &[&str]) -> Result<Invocation, UsageError> {
    let print = |prompt: Option<&str>, output| {
        Ok(Invocation::Print(PrintOptions {
            prompt: prompt.map(str::to_owned),
            output,
        }))
    };
    match args {
        ["-p"] => print(None, OutputFormat::Text),
        ["-p", prompt] if !prompt.starts_with('-') => print(Some(prompt), OutputFormat::Text),
        ["-p", prompt, "--output-format", "json"] if !prompt.starts_with('-') => {
            print(Some(prompt), OutputFormat::Json)
        }
        ["-p", "--output-format", value] => {
            invalid_choice(help::OUTPUT_FORMAT, OUTPUT_FORMATS, value)
        }
        ["-p", "--input-format", value] => invalid_choice(help::INPUT_FORMAT, INPUT_FORMATS, value),
        _ => Ok(Invocation::Unsupported),
    }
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

/// Ends an invocation this build does not answer yet: never a success, and nothing on stdout.
pub fn unsupported() -> ExitCode {
    eprintln!("ryuzi: unsupported invocation");
    ExitCode::FAILURE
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
            let _ = writeln!(io::stderr(), "ryuzi: {error}");
            ExitCode::FAILURE
        }
    }
}

/// A spelling that looks like an option help does not list: `--name` without `=`, or `-` and one
/// ASCII letter.
fn is_unknown_option(arg: &str) -> bool {
    let long = arg.len() > 2 && arg.starts_with("--") && !arg.contains('=');
    let short = arg.len() == 2 && arg.starts_with('-') && arg.as_bytes()[1].is_ascii_alphabetic();
    (long || short) && !help::lists_option(arg)
}
