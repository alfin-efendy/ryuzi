mod adapters;

use std::{env, process::ExitCode};

use adapters::input::cli::{self, Invocation};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match cli::parse(&args) {
        Ok(Invocation::Version) => cli::answer(&format!("{} (Ryuzi)\n", env!("CARGO_PKG_VERSION"))),
        Ok(Invocation::Help) => cli::answer(&cli::help()),
        Ok(Invocation::Unsupported) => {
            eprintln!("ryuzi: unsupported invocation");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
