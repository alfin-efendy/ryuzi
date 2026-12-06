//! The root command line: what an argument list asks for, the diagnostics it can earn, and how a
//! query's answer reaches stdout.

mod help;
mod suggest;
mod terminal;

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Write};
use std::process::ExitCode;

/// A root request.
pub enum Invocation {
    Version,
    Help,
    /// No arguments: the interactive shell.
    Interactive,
    /// Not implemented yet; it must not report success.
    Unsupported,
}

/// A rejected command line. Its display is the diagnostic written to stderr, without the final
/// LF.
pub enum UsageError {
    /// A required option value is absent; holds the option signature shown in help.
    MissingValue(&'static str),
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
    match args.as_deref() {
        Some([]) => Ok(Invocation::Interactive),
        Some(["--version" | "-v" | "-V"]) => Ok(Invocation::Version),
        // The version query wins over help in either order, and over one trailing operand.
        Some(["--version", "--help"] | ["--help", "--version"]) => Ok(Invocation::Version),
        Some(["--version", operand]) if !operand.starts_with('-') => Ok(Invocation::Version),
        Some(["--help" | "-h"]) => Ok(Invocation::Help),
        Some(["--model"]) => Err(UsageError::MissingValue(help::MODEL)),
        Some(["--output-format"]) => Err(UsageError::MissingValue(help::OUTPUT_FORMAT)),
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
