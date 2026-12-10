mod adapters;
mod application;
mod domain;

use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{env, process::ExitCode};

use adapters::input::cli::{self, Invocation};
use adapters::input::{print, selection, tui};
use adapters::output::anthropic::{Anthropic, Event};
use adapters::output::credentials::{Memory, Protected};
use adapters::output::profile::{self, GlobalState};
use adapters::output::tools::Local;
use adapters::output::{files, git_ignore, instructions, repository, settings, temporary};
use application::chat::{Chat, LogoutError, Provider};
use application::model::ModelSources;
use application::tools::Actions;
use application::workspace::{Opening, Profile};
use domain::context::{Context, SystemOptions};
use domain::permission::{Launch, Places, Policy, Source, SourceSettings};
use domain::session::Message;
use domain::workspace::{ProjectValues, TrustRoot};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match cli::parse(&args) {
        Ok(Invocation::Version { verbose }) => cli::answer(&cli::version(verbose)),
        Ok(Invocation::Help) => cli::answer(&cli::help()),
        Ok(Invocation::Interactive {
            slash_commands,
            model,
            permissions,
        }) => match open_workspace() {
            Some(opening) => {
                // The shell has the environment's Provider even without a key, as the
                // comparator shows a configured model before any login. Saved credentials are
                // read at launch; the environment's key only once the user approves it.
                let anthropic = Arc::new(Anthropic::new(|name| env::var(name).ok()));
                let key = environment_key(&anthropic);
                let chat = Chat::new(vec![anthropic], Box::new(Protected::open()));
                // A `--model` that names no Model ends the launch before the shell opens.
                if let Some(Err(unresolved)) =
                    model.as_deref().map(|model| chat.resolve_configured(model))
                {
                    return cli::refuse(
                        &format!("error: {}", selection::unresolved(&unresolved)),
                        1,
                    );
                }
                let models = tui::Models {
                    option: model,
                    environment: env::var("ANTHROPIC_MODEL").ok(),
                };
                tui::run(opening, slash_commands, chat, models, key, permissions)
            }
            None => cli::unsupported(),
        },
        Ok(Invocation::Print(mut options)) => {
            // The system prompt options' files are read before anything else (fixtures/context/
            // system-prompt-options-print.json: a missing one ends the run with nothing left).
            let system = match system_options(&options.system) {
                Ok(system) => system,
                Err(message) => return cli::refuse(&message, 1),
            };
            let workspace = env::current_dir().unwrap_or_default();
            let added: Vec<PathBuf> = options
                .add_dirs
                .iter()
                .map(|dir| instructions::normalize(&workspace.join(dir)))
                .collect();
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
            // (ADR 0008), so a Model on another Provider is not supported yet. It selects as the
            // shell does, without consent (ADR 0010).
            let sources = ModelSources {
                option: options.model.take(),
                environment: var("ANTHROPIC_MODEL"),
                settings: env::current_dir()
                    .map(|workspace| settings::model_settings(&workspace))
                    .unwrap_or_default(),
            };
            let anthropic = Anthropic::from_vars(var).map(Arc::new);
            let mut actions = print_actions(&options.permissions, &added);
            let (context, attachments) =
                instructions::session("print", &workspace, &system, &added);
            if let Some(attachments) = attachments {
                actions.attach_with(Box::new(attachments));
            }
            let tools = actions.offered();
            let mut chat = chat_with(anthropic.clone());
            let provider = match sources.pick() {
                None => Err(print::Unconfigured::NoModel),
                Some((selected, _)) => chat
                    .choose_headless(&selected)
                    .ok()
                    .zip(anthropic)
                    .map(|(model, provider)| (provider, model.id))
                    .ok_or(print::Unconfigured::Unsupported),
            };
            let mut ignore_local_settings = print_ignores_local_settings();
            print::run(
                options,
                &notices,
                provider.map(|(provider, model)| {
                    let send = {
                        let model = model.clone();
                        move |messages: &[Message],
                              context: &Context,
                              event: &mut dyn FnMut(Event)| {
                            // Housekeeping, as on the comparator, once before the run's first
                            // request: a failure does not stop the turn.
                            if std::mem::take(&mut ignore_local_settings) {
                                let _ = git_ignore::ignore_local_settings();
                            }
                            provider.converse(&model, messages, &tools, context, event)
                        }
                    };
                    (model, send)
                }),
                actions,
                context,
                &|prompt| files::attachments(prompt, &workspace),
            )
        }
        Ok(Invocation::AuthStatus { text }) => {
            let chat = access_chat();
            let config = profile::data_dir();
            let (answer, status) = cli::auth_status(&chat.access(), config.as_deref(), text);
            cli::answer_with(&answer, status)
        }
        Ok(Invocation::AuthLogout { provider, json }) => {
            let mut chat = access_chat();
            let providers = match provider {
                Some(provider) => vec![provider],
                None => chat.providers().into_iter().map(|(id, _)| id).collect(),
            };
            let mut names = Vec::new();
            for provider in providers {
                match chat.logout(&provider) {
                    Ok(()) => names.push(chat.name(&provider).unwrap_or_default().to_owned()),
                    Err(LogoutError::UnknownProvider(id)) => {
                        return cli::refuse(&format!("Unknown provider: {id}"), 1)
                    }
                    Err(LogoutError::NotRemoved { reason, .. }) => {
                        return cli::refuse(&format!("Couldn't log out: {reason}"), 1)
                    }
                }
            }
            cli::answer(&cli::logged_out(&names, json))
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
            cli::environment(prompt)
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

/// The system prompt options with their files read: a file's text as it is, joined to the text
/// option as the comparator joins them (fixtures/context/system-prompt-options-print.json). A
/// missing file gives the measured line, with the path as given.
fn system_options(system: &cli::SystemPrompt) -> Result<SystemOptions, String> {
    let read = |path: &Option<String>, what: &str| -> Result<Option<String>, String> {
        let Some(path) = path else {
            return Ok(None);
        };
        match std::fs::read(path) {
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Err(format!("Error: {what} file not found: {path}"))
            }
            Err(error) => Err(format!(
                "Error reading {} file: {error}",
                what.to_lowercase()
            )),
        }
    };
    Ok(SystemOptions::from_parts(
        system.replace.clone(),
        read(&system.replace_file, "System prompt")?,
        system.append.clone(),
        read(&system.append_file, "Append system prompt")?,
    ))
}
/// The environment's key for the Anthropic adapter, when it is set and not blank.
fn environment_key(anthropic: &Anthropic) -> Option<tui::EnvironmentKey> {
    let credential = anthropic.credential()?;
    (!credential.secret().trim().is_empty()).then_some(tui::EnvironmentKey {
        provider: Anthropic::PROVIDER,
        variable: "ANTHROPIC_API_KEY",
        credential,
    })
}

/// The chat `auth status` and `auth logout` read: the build's Providers over the saved
/// credentials, with the environment's key used without asking, as the comparator's
/// `auth status` reports it (fixtures/access/auth-status-env-key.json). Nothing is sent.
fn access_chat() -> Chat {
    let anthropic = Arc::new(Anthropic::new(|name| env::var(name).ok()));
    let key = environment_key(&anthropic);
    let mut chat = Chat::new(vec![anthropic], Box::new(Protected::open()));
    if let Some(key) = key {
        chat.use_environment(key.provider, key.variable, key.credential);
    }
    chat
}

/// Print mode's chat with the Anthropic adapter as the environment configures it (ADR 0008), if
/// given, with the environment's key, if any, kept in memory only (ADR 0010) and access added
/// without a request (ADR 0021) when there is a key. A saved key is not read in print mode yet.
fn chat_with(anthropic: Option<Arc<Anthropic>>) -> Chat {
    let mut providers: Vec<Arc<dyn Provider>> = Vec::new();
    let mut store = Memory::default();
    if let Some(anthropic) = anthropic {
        if let Some(credential) = anthropic.credential() {
            store = store.with(Anthropic::PROVIDER, credential);
        }
        providers.push(anthropic);
    }
    let mut chat = Chat::new(providers, Box::new(store));
    let _ = chat.login(Anthropic::PROVIDER);
    chat
}

/// Print mode's Actions in the current directory: the command line's permissions over the user,
/// project and local settings files, an untrusted workspace's project allow rules dropped, judged
/// against the workspace, the `added` directories and the home directory, with Git Bash and the
/// local files. A console
/// interrupt stops a running command (fixtures/print/interrupt-during-tool-call.json).
fn print_actions(launch: &Launch, added: &[PathBuf]) -> Actions<Local> {
    let workspace = env::current_dir().unwrap_or_default();
    let trusted = print_trust(&workspace).1;
    let sources = settings::permission_settings(&workspace);
    let sources: Vec<(Source, &SourceSettings)> = sources
        .iter()
        .map(|(source, settings)| (*source, settings))
        .collect();
    let mut working = vec![workspace];
    working.extend(added.iter().cloned());
    let places = Places {
        working,
        home: profile::home_dir(),
    };
    let effects = Local::new(|name| env::var(name).ok(), true);
    Actions::new(Policy::new(launch, &sources, trusted), places, effects)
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
