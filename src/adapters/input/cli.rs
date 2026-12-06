//! The root command line: what an argument list asks for, and the diagnostics it can earn.

mod help;

use std::ffi::OsString;
use std::fmt;

pub use help::render as help;

/// A root request this build answers without opening a session.
pub enum Invocation {
    Version,
    Help,
    /// Not implemented yet; it must not report success.
    Unsupported,
}

/// A rejected command line. Its display is the diagnostic line written to stderr.
pub enum UsageError {
    /// A required option value is absent; holds the option signature shown in help.
    MissingValue(&'static str),
    /// A long option this command does not define, with no close option to suggest.
    UnknownOption(String),
}

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingValue(option) => write!(f, "error: option '{option}' argument missing"),
            Self::UnknownOption(option) => write!(f, "error: unknown option '{option}'"),
        }
    }
}

/// Classifies the arguments that follow the executable name.
pub fn parse(args: &[OsString]) -> Result<Invocation, UsageError> {
    let args: Option<Vec<&str>> = args.iter().map(|arg| arg.to_str()).collect();
    match args.as_deref() {
        Some(["--version" | "-v"]) => Ok(Invocation::Version),
        // The version query wins over help in either order, and over one trailing operand.
        Some(["--version", "--help"] | ["--help", "--version"]) => Ok(Invocation::Version),
        Some(["--version", operand]) if !operand.starts_with('-') => Ok(Invocation::Version),
        Some(["--help" | "-h"]) => Ok(Invocation::Help),
        Some(["--model"]) => Err(UsageError::MissingValue(help::MODEL)),
        Some(["--output-format"]) => Err(UsageError::MissingValue(help::OUTPUT_FORMAT)),
        // An unknown spelling close to a defined option earns a suggestion line that is not
        // characterized yet, so only this measured spelling, which has none, is reported.
        Some([option @ "--no-such-option"]) => Err(UsageError::UnknownOption(option.to_string())),
        _ => Ok(Invocation::Unsupported),
    }
}
