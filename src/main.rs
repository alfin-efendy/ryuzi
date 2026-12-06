mod adapters;

use std::{env, process::ExitCode};

use adapters::input::cli::{self, Invocation};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match cli::parse(&args) {
        Ok(Invocation::Version) => {
            println!("{} (Ryuzi)", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Invocation::Help) => {
            print!("{}", cli::help());
            ExitCode::SUCCESS
        }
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
