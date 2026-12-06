mod adapters;
mod application;
mod domain;

use std::io::{self, IsTerminal};
use std::{env, process::ExitCode};

use adapters::input::cli::{self, Invocation};
use adapters::input::{print, tui};
use adapters::output::anthropic::Anthropic;
use adapters::output::profile::{self, GlobalState};
use adapters::output::{repository, settings};
use application::workspace::Opening;
use domain::workspace::TrustRoot;

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match cli::parse(&args) {
        Ok(Invocation::Version { verbose }) => cli::answer(&cli::version(verbose)),
        Ok(Invocation::Help) => cli::answer(&cli::help()),
        Ok(Invocation::Interactive) => match open_workspace() {
            Some(opening) => tui::run(opening),
            None => cli::unsupported(),
        },
        Ok(Invocation::Print(options)) => print::run(
            options,
            Anthropic::from_env().map(|provider| move |prompt: &str| provider.reply(prompt)),
        ),
        Ok(Invocation::Unsupported) => cli::unsupported(),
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
    let home = profile::home_dir();
    let root = TrustRoot::of(&workspace, repository::root(&workspace), home.as_deref());
    Opening::new(GlobalState::load()?, workspace, root, &settings)
}
