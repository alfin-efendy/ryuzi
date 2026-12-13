mod adapters;
mod application;
mod domain;

use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{env, process::ExitCode};

use adapters::input::cli::{self, Invocation, OutputFormat, Reopen};
use adapters::input::session::{self, Opener};
use adapters::input::{print, selection, tui};
use adapters::output::anthropic::Anthropic;
use adapters::output::credentials::{Memory, Protected};
use adapters::output::openai::OpenAi;
use adapters::output::plugins::{Added, Installed};
use adapters::output::profile::{self, GlobalState};
use adapters::output::tools::Local;
use adapters::output::{
    files, git_ignore, instructions, plugins, process, repository, settings, temporary,
};
use application::chat::{BareLogout, Chat, Credential, LogoutError, Provider};
use application::model::ModelSources;
use application::retry::Interrupt;
use application::tools::Actions;
use application::workspace::{Opening, Profile};
use domain::context::SystemOptions;
use domain::model::ModelRef;
use domain::permission::{Launch, Places, Policy, Source, SourceSettings};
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
            reopen,
            plugin_dirs,
        }) => match open_workspace() {
            Some(opening) => {
                // A `--resume` value that is not a UUID is a title or a picker's search term,
                // P14's.
                if matches!(&reopen, Reopen::Resume(value) if !session::is_uuid(value)) {
                    return cli::unsupported();
                }
                // The Session is found, and its journal's lock taken, before the console opens:
                // `--continue` with no shell Session in the project, an unknown ID and a Session
                // another process writes end the launch with one line
                // (fixtures/sessions/resume-picker-and-continue-120x40.json, launch 8).
                let opened = match session::open(&reopen, Opener::Shell, opening.workspace()) {
                    Ok(opened) => opened,
                    Err(refusal) => return cli::refuse(&refusal, 1),
                };
                // The shell has the build's Providers even without a key, as the comparator
                // shows a configured model before any login. Saved credentials are read at
                // launch; the environment's Anthropic key only once the user approves it.
                let anthropic = Arc::new(Anthropic::new(|name| env::var(name).ok()));
                let openai = Arc::new(OpenAi::new(|name| env::var(name).ok()));
                let key = environment_key(
                    Anthropic::PROVIDER,
                    "ANTHROPIC_API_KEY",
                    anthropic.credential(),
                );
                let providers: Vec<Arc<dyn Provider>> = vec![anthropic, openai];
                let chat = Chat::new(providers, Box::new(Protected::open()));
                let models = tui::Models {
                    option: model,
                    environment: env::var("ANTHROPIC_MODEL").ok(),
                };
                let launched = tui::Launched {
                    slash_commands,
                    chat,
                    models,
                    key,
                    permissions,
                    opened,
                    plugin_dirs,
                };
                tui::run(opening, launched)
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
                .permissions
                .directories
                .iter()
                .map(|dir| instructions::normalize(&workspace.join(dir)))
                .collect();
            let (key, trusted) = print_trust(&workspace);
            let (project_env, mut notices) = print_settings(&workspace, &key, trusted);
            // The plugins are read without running anything; an untrusted Workspace's own
            // settings do not start the hooks and servers of a plugin only they enable (ADR 0052).
            let plugins = plugins::load(&workspace, &options.plugin_dirs);
            if !trusted {
                notices.extend(print::withheld_plugin_notices(
                    &plugins.plugins,
                    &profile::project_key(&key),
                    &state_file().display().to_string(),
                ));
            }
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
            // ADR 0020: no built-in default. Print mode has the Anthropic adapter (ADR 0008) and
            // the OpenAI adapter, each configured from the environment, and selects with the
            // shell's resolver (ADR 0036), without consent (ADR 0010). A Model of the OpenAI
            // Provider answers in text or JSON; the stream-json formats with it are not
            // supported yet.
            let sources = ModelSources {
                option: options.model.take(),
                environment: var("ANTHROPIC_MODEL"),
                settings: env::current_dir()
                    .map(|workspace| settings::model_settings(&workspace))
                    .unwrap_or_default(),
            };
            let anthropic = Arc::new(Anthropic::new(var));
            let openai = Arc::new(OpenAi::new(var));
            // With a key, a base URL this build cannot reach yet is not supported in print mode,
            // nor are the stream-json formats with a Model of the OpenAI Provider.
            let stream_json = options.records || options.output == OutputFormat::StreamJson;
            let unsupported = {
                let anthropic = anthropic.credential().is_some() && !anthropic.reachable();
                let openai = openai.credential().is_some() && !openai.reachable();
                move |provider: &str| match provider {
                    Anthropic::PROVIDER => anthropic,
                    OpenAi::PROVIDER => openai || stream_json,
                    _ => false,
                }
            };
            // The Actions every prompt's request offers the tools of, and the Session's context,
            // whose environment names the working directories the Actions judge against; the
            // OpenAI adapter sends neither yet.
            let mut actions = print_actions(&options.permissions, trusted);
            let additional = actions.places().working[1..].to_vec();
            let offered = actions.offered();
            let shell = offered.iter().any(|tool| tool.name == "Bash");
            let (context, attachments) =
                instructions::session("print", &workspace, &system, &added, &additional, shell);
            if let Some(attachments) = attachments {
                actions.attach_with(Box::new(attachments));
            }
            let mut chat = headless_chat(anthropic, openai);
            chat.offer(offered);
            let configured = match sources.pick() {
                None => Err(print::Unconfigured::NoModel),
                Some((selected, _)) => match chat.choose_headless(&selected) {
                    Err(refused) => Err(print::Unconfigured::Refused(selection::refused(&refused))),
                    Ok(id) => {
                        // The Provider its requests go to; none while only Providers without
                        // access list the Model, and the dispatch check then refuses each prompt.
                        let provider = chat
                            .active()
                            .map(|model| model.provider.clone())
                            .unwrap_or_default();
                        match unsupported(&provider) {
                            true => Err(print::Unconfigured::Unsupported),
                            false => {
                                // The comparator lists its local settings file in the global git
                                // ignore file when the Workspace is trusted and the file loads
                                // (ADR 0004).
                                let ignore_local_settings =
                                    trusted && settings::local_settings_load(&workspace);
                                let interrupt = Interrupt::default();
                                let console = interrupt.clone();
                                // Housekeeping, as on the comparator, once before the run's
                                // first request: a failure does not stop the turn. From then on
                                // Ctrl+C on the console interrupts the Turn (ADR 0040); before
                                // it, the input is still being read and Ctrl+C ends the process
                                // as before.
                                let prepare = move || {
                                    if ignore_local_settings {
                                        let _ = git_ignore::ignore_local_settings();
                                    }
                                    process::interrupt_on_console_events(console);
                                };
                                Ok(print::Configured {
                                    chat,
                                    model: ModelRef { provider, id },
                                    prepare: Some(prepare),
                                    interrupt,
                                })
                            }
                        }
                    }
                },
            };
            let attach = |prompt: &str| files::attachments(prompt, &workspace);
            print::run(
                options, &notices, configured, actions, context, &plugins, &attach,
            )
        }
        Ok(Invocation::MarketplaceAdd { source }) => {
            let workspace = env::current_dir().unwrap_or_default();
            let figures = figures();
            match plugins::add_marketplace(&workspace, &source) {
                Ok(Added::New {
                    name,
                    path,
                    moved,
                    ignored,
                }) => {
                    let mut text = cli::plugin::marketplace_added(&name, figures.tick);
                    if let Some(before) = moved {
                        text += &cli::plugin::marketplace_moved(&name, &before, &path);
                    }
                    if let Some((file, why)) = ignored {
                        text += &cli::plugin::settings_ignored(&file, &why, figures.warning);
                    }
                    cli::answer(&text)
                }
                Ok(Added::Again(name)) => {
                    cli::answer(&cli::plugin::marketplace_known(&name, figures.tick))
                }
                Err(refusal) => {
                    let (progress, reason) = cli::plugin::add_refused(&refusal, figures.cross);
                    let _ = cli::answer(&progress);
                    cli::refuse(&reason, 1)
                }
            }
        }
        Ok(Invocation::PluginInstall { plugin, scope }) => {
            let workspace = env::current_dir().unwrap_or_default();
            let figures = figures();
            match plugins::install(&workspace, &plugin, scope) {
                Ok(Installed::New { key, ignored }) => {
                    let mut text = cli::plugin::installed(&plugin, &key, scope, figures.tick);
                    if let Some((file, why)) = ignored {
                        text += &cli::plugin::settings_ignored(&file, &why, figures.warning);
                    }
                    cli::answer(&text)
                }
                Ok(Installed::Again {
                    key,
                    root,
                    recorded,
                    available,
                }) => cli::answer(&cli::plugin::already_installed(
                    &plugin,
                    &key,
                    scope,
                    &root,
                    (recorded.as_deref(), available.as_deref()),
                    figures.tick,
                )),
                Err(refusal) => {
                    let (progress, reason) =
                        cli::plugin::install_refused(&plugin, &refusal, figures.cross);
                    let _ = cli::answer(&progress);
                    cli::refuse(&reason, 1)
                }
            }
        }
        Ok(Invocation::AuthStatus { text }) => {
            let chat = access_chat();
            let config = profile::data_dir();
            let (answer, status) = cli::auth_status(&chat.access(), config.as_deref(), text);
            cli::answer_with(&answer, status)
        }
        Ok(Invocation::AuthLogout { provider, json }) => {
            let mut chat = access_chat();
            let outcome = match provider {
                Some(provider) => chat.logout(&provider).map(|()| {
                    BareLogout::LoggedOut(chat.name(&provider).unwrap_or_default().to_owned())
                }),
                // ADR 0035: the active Provider is the one of the Model a launch here would
                // select (ADR 0036), so the chat logs in and selects as a launch does; the
                // adapters connect without a request (ADR 0021).
                None => {
                    chat.login_all();
                    if let Some(selected) = configured_model() {
                        let _ = chat.choose_headless(&selected);
                    }
                    chat.logout_active()
                }
            };
            match outcome {
                Ok(BareLogout::LoggedOut(name)) => {
                    cli::answer(&cli::logged_out(&selection::logged_out(&name), json))
                }
                Ok(BareLogout::Unnamed(providers)) => {
                    cli::refuse(&cli::unnamed_logout(&providers), 1)
                }
                Err(LogoutError::UnknownProvider(id)) => {
                    cli::refuse(&format!("Unknown provider: {id}"), 1)
                }
                Err(LogoutError::NotRemoved { reason, .. }) => {
                    cli::refuse(&format!("Couldn't log out: {reason}"), 1)
                }
            }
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

/// The key `credential` the environment variable `variable` gives `provider`, when it is set and
/// not blank.
fn environment_key(
    provider: &'static str,
    variable: &'static str,
    credential: Option<Credential>,
) -> Option<tui::EnvironmentKey> {
    let credential = credential?;
    (!credential.secret().trim().is_empty()).then_some(tui::EnvironmentKey {
        provider,
        variable,
        credential,
    })
}

/// The chat `auth status` and `auth logout` read: the build's Providers, Anthropic then OpenAI,
/// over the saved credentials, each with its environment key used without asking, as the
/// comparator's `auth status` reports its key (fixtures/access/auth-status-env-key.json) and as
/// print mode uses the OpenAI key. Nothing is sent.
fn access_chat() -> Chat {
    let anthropic = Arc::new(Anthropic::new(|name| env::var(name).ok()));
    let openai = Arc::new(OpenAi::new(|name| env::var(name).ok()));
    let keys = [
        environment_key(
            Anthropic::PROVIDER,
            "ANTHROPIC_API_KEY",
            anthropic.credential(),
        ),
        environment_key(OpenAi::PROVIDER, "OPENAI_API_KEY", openai.credential()),
    ];
    let providers: Vec<Arc<dyn Provider>> = vec![anthropic, openai];
    let mut chat = Chat::new(providers, Box::new(Protected::open()));
    for key in keys.into_iter().flatten() {
        chat.use_environment(key.provider, key.variable, key.credential);
    }
    chat
}

/// The Model an interactive launch in the current directory would select: `ANTHROPIC_MODEL` from
/// the process environment, then the `model` setting of the local, project and user settings
/// files (ADR 0020), as the shell reads them.
fn configured_model() -> Option<String> {
    let sources = ModelSources {
        option: None,
        environment: env::var("ANTHROPIC_MODEL").ok(),
        settings: env::current_dir()
            .map(|workspace| settings::model_settings(&workspace))
            .unwrap_or_default(),
    };
    sources.pick().map(|(selected, _)| selected)
}

/// Print mode's chat with the Anthropic adapter (ADR 0008) and the OpenAI adapter as the
/// environment configures them, each with the environment's key, if any, kept in memory only
/// (ADR 0010) and access added without a request (ADR 0021) when there is a key. The OpenAI
/// Provider is there only with OPENAI_API_KEY (P09-openai-adapter.json), so without it a Model
/// named openai::<id> is a Provider print mode does not have (P06-single-resolver.json). A saved
/// key is not read in print mode yet.
fn headless_chat(anthropic: Arc<Anthropic>, openai: Arc<OpenAi>) -> Chat {
    let mut store = Memory::default();
    if let Some(credential) = anthropic.credential() {
        store = store.with(Anthropic::PROVIDER, credential);
    }
    let mut providers: Vec<Arc<dyn Provider>> = vec![anthropic];
    if let Some(credential) = openai.credential() {
        store = store.with(OpenAi::PROVIDER, credential);
        providers.push(openai);
    }
    let mut chat = Chat::new(providers, Box::new(store));
    let _ = chat.login_all();
    chat
}

/// Print mode's Actions in the current directory: the command line's permissions over the user,
/// project and local settings files, an untrusted workspace's project allow rules and additional
/// directories dropped, judged against the workspace, the directories `--add-dir` and the
/// settings add, and the home directory, with Git Bash and the local files. A console interrupt
/// stops a running command (fixtures/print/interrupt-during-tool-call.json).
fn print_actions(launch: &Launch, trusted: bool) -> Actions<Local> {
    let workspace = env::current_dir().unwrap_or_default();
    let sources = settings::permission_settings(&workspace);
    let sources: Vec<(Source, &SourceSettings)> = sources
        .iter()
        .map(|(source, settings)| (*source, settings))
        .collect();
    let places = Places::of_launch(
        workspace,
        profile::home_dir(),
        launch,
        &sources,
        trusted,
        Path::is_dir,
    );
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

/// The env values print mode applies from the project settings file of `workspace`, over the
/// process environment, and the notices about what an untrusted Workspace's file sets but print
/// mode ignores. `key` is the folder whose trust record decides, and `trusted` its answer.
fn print_settings(
    workspace: &Path,
    key: &Path,
    trusted: bool,
) -> (Vec<(String, String)>, Vec<String>) {
    let values = settings::project_values(workspace);
    if values == ProjectValues::default() {
        return Default::default();
    }
    let values = values.in_print_mode(trusted);
    let notices = print::untrusted_notices(
        &values,
        &profile::project_key(key),
        &state_file().display().to_string(),
    );
    (values.env, notices)
}

/// The global state file, as print mode's notices name it.
fn state_file() -> PathBuf {
    profile::state_file().unwrap_or_else(|| ".ryuzi.json".into())
}

/// The figures a `plugin` form prints, for the terminal the environment names.
fn figures() -> cli::plugin::Figures {
    cli::plugin::figures(|name| env::var(name).ok())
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
