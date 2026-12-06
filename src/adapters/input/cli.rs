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
}

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingValue(option) => write!(f, "error: option '{option}' argument missing"),
        }
    }
}

/// Classifies the arguments that follow the executable name.
pub fn parse(args: &[OsString]) -> Result<Invocation, UsageError> {
    let args: Option<Vec<&str>> = args.iter().map(|arg| arg.to_str()).collect();
    match args.as_deref() {
        Some(["--version" | "-v"]) => Ok(Invocation::Version),
        Some(["--help" | "-h"]) => Ok(Invocation::Help),
        Some(["--model"]) => Err(UsageError::MissingValue(help::MODEL)),
        _ => Ok(Invocation::Unsupported),
    }
}
