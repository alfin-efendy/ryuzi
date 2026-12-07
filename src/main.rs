mod adapters;
mod application;
mod domain;

use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::{env, process::ExitCode};

use adapters::input::cli::{self, Invocation};
use adapters::input::{print, tui};
use adapters::output::anthropic::Anthropic;
use adapters::output::profile::{self, GlobalState};
use adapters::output::{git_ignore, repository, settings, temporary};
use application::model::ModelSources;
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
        Ok(Invocation::Print(mut options)) => {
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
            // ADR 0020: no built-in default. Print mode reaches only the Anthropic adapter
            // (ADR 0008), so a Model on another Provider is not supported yet.
            let sources = ModelSources {
                option: options.model.take(),
                environment: var("ANTHROPIC_MODEL"),
                settings: env::current_dir()
                    .map(|workspace| settings::model_settings(&workspace))
                    .unwrap_or_default(),
            };
            let provider = match sources.select() {
                None => Err(print::Unconfigured::NoModel),
                Some(model) => model
                    .id_for(Anthropic::PROVIDER)
                    .and_then(|id| Anthropic::from_vars(id.to_owned(), var))
                    .ok_or(print::Unconfigured::Unsupported),
            };
            let ignore_local_settings = print_ignores_local_settings();
            print::run(
                options,
                &notices,
                provider.map(|provider| {
                    move |prompt: &str| {
                        if ignore_local_settings {
                            // Housekeeping, as on the comparator: a failure does not stop the turn.
                            let _ = git_ignore::ignore_local_settings();
                        }
                        provider.reply(prompt)
                    }
                }),
            )
        }
        Ok(Invocation::Refused {
            message,
            status,
            set_up,
        }) => {
            if set_up {
                temporary::create_directory();
            }
            cli::refuse(&message, status)
        }
        Ok(Invocation::Cloud) if !io::stdout().is_terminal() => {
            cli::refuse(cli::CLOUD_NEEDS_TERMINAL, 1)
        }
        Ok(Invocation::RemoteControl) if !io::stdout().is_terminal() && !workspace_trusted() => {
            cli::refuse(cli::REMOTE_CONTROL_UNTRUSTED, 1)
        }
        Ok(Invocation::Environment { prompt }) if !io::stdout().is_terminal() => {
            environment(prompt)
        }
        Ok(
            Invocation::Cloud
            | Invocation::RemoteControl
            | Invocation::Environment { .. }
            | Invocation::Unsupported,
        ) => cli::unsupported(),
        Err(error) => {
            cli::report(error);
            ExitCode::FAILURE
        }
    }
}

/// `--pool` with a self-hosted environment ID and stdout not on a terminal: after start-up sets up
/// the temporary directory, no prompt is refused, and a prompt from the argument or stdin would
/// start a session in a hosted environment, which Ryuzi does not have (ADR 0022). Stdin on a
/// terminal is not read; that use is not implemented yet.
fn environment(prompt: Option<String>) -> ExitCode {
    let prompt = match prompt {
        Some(prompt) => prompt,
        None if io::stdin().is_terminal() => return cli::unsupported(),
        None => io::read_to_string(io::stdin()).unwrap_or_default(),
    };
    temporary::create_directory();
    match prompt.trim().is_empty() {
        true => cli::refuse(cli::ENVIRONMENT_NEEDS_PROMPT, 1),
        false => cli::refuse(&cli::unavailable("--environment"), 1),
    }
}

/// Whether a trust record trusts the current directory, as a launch decides it.
fn workspace_trusted() -> bool {
    let Ok(workspace) = env::current_dir() else {
        return false;
    };
    let home = profile::home_dir();
    let root = TrustRoot::of(&workspace, repository::root(&workspace), home.as_deref());
    GlobalState::load()
        .is_some_and(|state| root.trusts(&workspace, |folder| state.accepted(folder)))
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
/// print mode ignores.
fn print_settings() -> (Vec<(String, String)>, Vec<String>) {
    let Ok(workspace) = env::current_dir() else {
        return Default::default();
    };
    let values = settings::project_values(&workspace);
    if values == ProjectValues::default() {
        return Default::default();
    }
    let (key, trusted) = print_trust(&workspace);
    let values = values.in_print_mode(trusted);
    let state_file = profile::state_file().unwrap_or_else(|| ".ryuzi.json".into());
    let notices = print::untrusted_notices(
        &values,
        &profile::project_key(&key),
        &state_file.display().to_string(),
    );
    (values.env, notices)
}

/// Whether print mode lists the local settings file in the global git ignore file before its
/// request: the comparator does so for its own when the Workspace is trusted and its local file
/// loads (ADR 0004).
fn print_ignores_local_settings() -> bool {
    let Ok(workspace) = env::current_dir() else {
        return false;
    };
    settings::local_settings_load(&workspace) && print_trust(&workspace).1
}

/// The folder whose trust record decides print mode in `workspace`, and whether that record
/// trusts it. Print mode reads one trust record: the repository root's, or the Workspace's own.
fn print_trust(workspace: &Path) -> (PathBuf, bool) {
    let home = profile::home_dir();
    let root = TrustRoot::of(workspace, repository::root(workspace), home.as_deref());
    let key = root.print_key(workspace).to_path_buf();
    let trusted = GlobalState::load().is_some_and(|state| state.accepted(&key));
    (key, trusted)
}
