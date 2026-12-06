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
use application::workspace::{Opening, Profile};
use domain::workspace::{ProjectValues, TrustRoot};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match cli::parse(&args) {
        Ok(Invocation::Version { verbose }) => cli::answer(&cli::version(verbose)),
        Ok(Invocation::Help) => cli::answer(&cli::help()),
        Ok(Invocation::Interactive) => match open_workspace() {
            Some(opening) => tui::run(opening),
            None => cli::unsupported(),
        },
        Ok(Invocation::Print(options)) => {
            let (project_env, notices) = print_settings();
            let var = |name: &str| {
                let same = |other: &String| match cfg!(windows) {
                    true => other.eq_ignore_ascii_case(name),
                    false => other == name,
                };
                project_env
                    .iter()
                    .find(|(other, _)| same(other))
                    .map(|(_, value)| value.clone())
                    .or_else(|| env::var(name).ok())
            };
            print::run(
                options,
                &notices,
                Anthropic::from_vars(var)
                    .map(|provider| move |prompt: &str| provider.reply(prompt)),
            )
        }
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

/// The env values print mode applies from the current directory's project settings file, over
/// the process environment, and the notices about what an untrusted Workspace's file sets but
/// print mode ignores. Print mode reads one trust record: the repository root's, or the
/// Workspace's own.
fn print_settings() -> (Vec<(String, String)>, Vec<String>) {
    let Ok(workspace) = env::current_dir() else {
        return Default::default();
    };
    let values = settings::project_values(&workspace);
    if values == ProjectValues::default() {
        return Default::default();
    }
    let home = profile::home_dir();
    let root = TrustRoot::of(&workspace, repository::root(&workspace), home.as_deref());
    let key = root.print_key(&workspace);
    let trusted = GlobalState::load().is_some_and(|state| state.accepted(key));
    let values = values.in_print_mode(trusted);
    let state_file = profile::state_file().unwrap_or_else(|| ".ryuzi.json".into());
    let notices = print::untrusted_notices(
        &values,
        &profile::project_key(key),
        &state_file.display().to_string(),
    );
    (values.env, notices)
}
