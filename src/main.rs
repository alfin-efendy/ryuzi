mod adapters;
mod application;
mod domain;

use std::io::{self, IsTerminal};
use std::{env, process::ExitCode};

use adapters::input::cli::{self, Invocation};
use adapters::input::tui;
use adapters::output::{profile::GlobalState, settings};
use application::workspace::Opening;

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match cli::parse(&args) {
        Ok(Invocation::Version) => cli::answer(&format!("{} (Ryuzi)\n", env!("CARGO_PKG_VERSION"))),
        Ok(Invocation::Help) => cli::answer(&cli::help()),
        Ok(Invocation::Interactive) => match open_workspace() {
            Some(opening) => tui::run(opening),
            None => unsupported(),
        },
        Ok(Invocation::Unsupported) => unsupported(),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// The current directory as a Workspace to open in the shell. `None` when stdin or stdout is not
/// a terminal, or when the profile has not completed onboarding: this build does neither yet.
fn open_workspace() -> Option<Opening<GlobalState>> {
    if !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
        return None;
    }
    let workspace = env::current_dir().ok()?;
    let settings = settings::project_settings(&workspace);
    Opening::new(GlobalState::load()?, workspace, &settings)
}

fn unsupported() -> ExitCode {
    eprintln!("ryuzi: unsupported invocation");
    ExitCode::FAILURE
}
