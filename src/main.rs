mod adapters;
mod application;
mod comparator;
mod domain;
mod identity;

use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{env, process::ExitCode};

use adapters::input::cli::{self, Invocation, Reopen};
use adapters::input::session::{self, Opener};
use adapters::input::{print, selection, tui};
use adapters::output::anthropic::Anthropic;
use adapters::output::antigravity::Antigravity;
use adapters::output::credentials::{Memory, Protected};
use adapters::output::openai::OpenAi;
use adapters::output::opencode::OpenCode;
use adapters::output::plugins::{Added, Installed};
use adapters::output::profile::{self, GlobalState};
use adapters::output::tools::Local;
use adapters::output::{
    agents, commands, enrollment, files, git, git_ignore, instructions, mcp, peers, plugins,
    process, repository, settings, temporary,
};
use application::chat::{BareLogout, Chat, Credential, CredentialStore, LogoutError, Provider};
use application::model::{ModelSources, Origin};
use application::retry::Interrupt;
use application::tools::bash::Timeouts;
use application::tools::Actions;
use application::workspace::{Opening, Profile};
use domain::context::SystemOptions;
use domain::model::ModelRef;
use domain::permission::{Launch, Places, Policy, Source, SourceSettings};
use domain::workspace::{ProjectValues, TrustRoot};

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let invocation = cli::parse(&args);
    match invocation {
        Ok(Invocation::Mcp(command)) => match command.run() {
            Ok(message) => cli::answer(&message),
            Err(message) => cli::refuse(&message, 1),
        },
        Ok(Invocation::Combo(words)) => match adapters::input::combos::run(&words) {
            Ok(message) => cli::answer(&message),
            Err(message) => cli::refuse(&message, 1),
        },
        Ok(Invocation::Usage(words)) => match adapters::input::accounts::usage(&words) {
            Ok((message, status)) => cli::answer_with(&message, status),
            Err(message) => cli::refuse(&message, 1),
        },
        Ok(Invocation::Accounts(words)) => match adapters::input::accounts::run(&words) {
            Ok(message) => cli::answer(&message),
            Err(message) => cli::refuse(&message, 1),
        },
        Ok(Invocation::Version { verbose }) => cli::answer(&cli::version(verbose)),
        Ok(Invocation::Help) => cli::answer(&cli::help()),
        Ok(Invocation::Interactive {
            slash_commands,
            model,
            permissions,
            reopen,
            plugin_dirs,
            mcp_config,
            strict_mcp_config,
        }) => match open_workspace() {
            Some(opening) => {
                let servers = match mcp::config(mcp_config.as_deref()) {
                    Ok(servers) => servers,
                    Err(message) => {
                        return cli::refuse(&format!("Error: --mcp-config: {message}"), 1)
                    }
                };
                // A `--resume` value that is not a UUID is a picker's search term in the shell,
                // which is not measured.
                if matches!(reopen.source(), Reopen::Resume(value) if !session::is_uuid(value)) {
                    return cli::unsupported();
                }
                // Except for the picker, take the journal's lock before the console opens:
                // `--continue` with no shell Session in the project, a
                // `--session-id` the project holds and a Session another process writes end the
                // launch with one line, the console named
                // (fixtures/sessions/resume-picker-and-continue-120x40.json, launch 8;
                // interactive-forks-and-ids-120x40.json, launch 5).
                let workspace = opening.workspace();
                let opened = if reopen == Reopen::Pick {
                    Ok(None)
                } else {
                    match session::try_open_in(
                        profile::data_dir(),
                        &reopen,
                        Opener::Shell,
                        true,
                        workspace,
                        None,
                    ) {
                        Ok(opened) => Ok(Some(opened)),
                        Err(reason @ session::Refusal::NoSuchId(_))
                            if matches!(reopen, Reopen::Resume(_)) =>
                        {
                            Err(session::refused(&reason))
                        }
                        Err(refusal) => {
                            tui::name_console();
                            return cli::refuse(&session::refused(&refusal), 1);
                        }
                    }
                };
                // The shell has the build's Providers even without a key, as the comparator
                // shows a configured model before any login. Saved credentials are read at
                // launch; the environment's Anthropic key only once the user approves it.
                let effort = adapters::output::catalog::Effort::user();
                let mut anthropic = Anthropic::new(|name| env::var(name).ok());
                anthropic.effort = effort.clone();
                let anthropic = Arc::new(anthropic);
                let mut openai = OpenAi::new(|name| env::var(name).ok());
                openai.effort = effort.clone();
                let openai = Arc::new(openai);
                let key = [
                    environment_key(
                        Anthropic::PROVIDER,
                        "ANTHROPIC_API_KEY",
                        anthropic.credential(),
                    ),
                    environment_key(OpenAi::PROVIDER, "OPENAI_API_KEY", openai.credential()),
                ]
                .into_iter()
                .flatten()
                .collect();
                let mut antigravity = Antigravity::new();
                antigravity.effort = effort.clone();
                let providers: Vec<Arc<dyn Provider>> =
                    vec![anthropic, openai, Arc::new(antigravity)];
                let store = enrollment::Revoking::new(Protected::open());
                let chat = Chat::new(providers, Box::new(store))
                    .with_anthropic_fetch_model(Anthropic::fetch_model(|name| env::var(name).ok()));
                let models = tui::Models {
                    effort,
                    option: model,
                    environment: env::var("ANTHROPIC_MODEL").ok(),
                };
                let launched = tui::Launched {
                    slash_commands,
                    chat,
                    models,
                    key,
                    permissions,
                    reopen,
                    opened,
                    plugin_dirs,
                    servers,
                    strict_mcp_config,
                    resume_flags: cli::resume_flags(&args),
                };
                tui::run(opening, launched)
            }
            None => cli::unsupported(),
        },
        Ok(Invocation::Print(mut options)) => {
            let servers = match mcp::config(options.limits.mcp_config.as_deref()) {
                Ok(servers) => servers,
                Err(message) => return cli::refuse(&format!("Error: --mcp-config: {message}"), 1),
            };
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
            let settings::ToolSettings {
                web_search,
                sources: tool_sources,
                disabled_mcp_servers,
            } = settings::read_tool_settings(
                &workspace,
                trusted && !options.limits.strict_mcp_config,
            );
            let local = tool_sources
                .iter()
                .find(|(source, _)| *source == Source::Local)
                .map(|(_, settings)| settings)
                .filter(|settings| !settings.allow.is_empty() || !settings.directories.is_empty());
            options.permissions.local_tracked =
                !trusted && local.is_some() && git::local_settings_tracked(&workspace);
            let ignored_local =
                local.filter(|_| !options.permissions.accepts_grants(Source::Local, trusted));
            let (project_env, mut notices) =
                print_settings(&workspace, &key, trusted, ignored_local);
            // The plugins are read without running anything; an untrusted Workspace's own
            // settings do not start the hooks and servers of a plugin only they enable (ADR 0052).
            let plugins = plugins::load(&workspace, &options.plugin_dirs, trusted);
            let (hooks, withheld) =
                adapters::output::hooks::Commands::for_print(&workspace, trusted, &plugins);
            for (file, count) in withheld {
                notices.push(print::withheld_hooks(
                    file,
                    count,
                    &profile::project_key(&key),
                    &state_file().display().to_string(),
                ));
            }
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
            // Print mode uses the shell resolver without granting history consent.
            let sources = ModelSources {
                option: options.model.take(),
                environment: var("ANTHROPIC_MODEL"),
                settings: env::current_dir()
                    .map(|workspace| settings::model_settings(&workspace))
                    .unwrap_or_default(),
            };
            let mut anthropic = Anthropic::new(var);
            let effort = adapters::output::catalog::Effort::user();
            anthropic.effort = effort.clone();
            anthropic.betas = options.limits.betas.clone();
            let anthropic = Arc::new(anthropic);
            let mut openai = OpenAi::new(var);
            openai.effort = effort.clone();
            let openai = Arc::new(openai);
            // An invalid configured endpoint cannot receive a request.
            let unsupported = {
                let anthropic = anthropic.credential().is_some() && !anthropic.reachable();
                let openai = openai.credential().is_some() && !openai.reachable();
                move |provider: &str| match provider {
                    Anthropic::PROVIDER => anthropic,
                    OpenAi::PROVIDER => openai,
                    _ => false,
                }
            };
            // Both adapters receive the Session context and the permitted tools.
            let mut actions = print_actions(
                &workspace,
                &options.permissions,
                trusted,
                &tool_sources,
                options.persist,
            )
            .with_web_search(web_search);
            let mut project = serde_json::Map::new();
            let mut saved = peers::Saved::default();
            let mut plugin_servers = Vec::new();
            if !options.limits.strict_mcp_config {
                plugin_servers = plugins::mcp_servers(&plugins, &mut notices);
                // The servers the user saved outside the Workspace's files start in an untrusted
                // Workspace too (ADR 0052), and the settings that name `.mcp.json` servers do
                // not concern them.
                saved = peers::saved(&workspace);
                match mcp::project_servers(&workspace) {
                    Ok(mut entries) if trusted => {
                        entries.retain(|name, _| !disabled_mcp_servers.contains(name));
                        project = entries;
                    }
                    Ok(entries) if !entries.is_empty() => {
                        notices.push(print::withheld_project_servers(
                            entries.len(),
                            &profile::project_key(&key),
                            &state_file().display().to_string(),
                        ));
                    }
                    Ok(_) => {}
                    Err(message) => notices.push(message),
                }
            }
            let scopes = mcp::Scopes {
                user: saved.user,
                project,
                local: saved.local,
            };
            if !scopes.is_empty() || !servers.is_empty() || !plugin_servers.is_empty() {
                let entrypoint = adapters::output::journal::Entrypoint::Print.name();
                actions = actions.with_mcp(mcp::Client::start(
                    scopes,
                    servers,
                    plugin_servers,
                    &workspace,
                    entrypoint,
                    &mut notices,
                ));
            }
            if options.slash_commands {
                let (user, project) =
                    commands::contributions(&workspace, profile::data_dir().as_deref(), |_| true);
                let catalog = domain::command::Catalog::new(user, project, false)
                    .with_plugins(plugins.commands());
                actions = actions.with_skills(catalog, commands::expand_skill, commands::beside);
            }
            let offered = actions.offered();
            let offers_bash = offered.iter().any(|tool| tool.name == "Bash");
            let (context, attachments, _) = instructions::session(
                "print",
                &workspace,
                &system,
                &added,
                actions.places().additional(),
                offers_bash,
            );
            if let Some(attachments) = attachments {
                actions.attach_with(Box::new(attachments));
            }
            let file_agents =
                domain::agent::merged(agents::user(), agents::project(&workspace));
            let mut launch = match print::Launch::new(options, file_agents, &workspace) {
                Ok(launch) => launch,
                Err(code) => return code,
            };
            let mut picked = sources.pick_for(launch.route());
            let options = &mut launch.options;
            let mut antigravity = Antigravity::new();
            antigravity.effort = effort.clone();
            let antigravity = Arc::new(antigravity);
            // Headless access is loaded for the requested Provider. If the recorded
            // route is stale, configure the ordinary launch default instead.
            let (mut chat, requested) = loop {
                let requested = picked.as_ref().map(|(selector, _)| {
                    selector
                        .split_once("::")
                        .map_or(Anthropic::PROVIDER, |(provider, _)| provider)
                });
                let chat = match headless_chat(
                    anthropic.clone(),
                    openai.clone(),
                    antigravity.clone(),
                    requested,
                    options.account.as_deref(),
                ) {
                    Ok(chat) => chat,
                    Err(message) => return cli::refuse(&message, 1),
                };
                if let Some((route, Origin::Session)) = &picked {
                    if !chat.recorded_available(route) {
                        picked = sources.pick();
                        continue;
                    }
                }
                break (chat, requested);
            };
            let key_source = match requested {
                Some("combo") => "combo",
                Some(OpenCode::ID) => "none",
                Some("openai") if options.account.is_none() && openai.credential().is_some() => {
                    "OPENAI_API_KEY"
                }
                Some("anthropic")
                    if options.account.is_none() && anthropic.credential().is_some() =>
                {
                    "ANTHROPIC_API_KEY"
                }
                _ => "saved",
            };
            if options.limits.betas.is_some() && requested != Some("anthropic") {
                return cli::refuse("--betas requires an Anthropic model.", 1);
            }
            if matches!(requested, Some("combo" | "opencode-free"))
                && (options.limits.fallback.is_some() || options.limits.effort.is_some())
            {
                return cli::refuse(
                    "Cannot apply --fallback-model or --effort to this route.",
                    1,
                );
            }
            chat.offer(&actions);
            let picked = match picked {
                Some((selector, origin)) if selector.starts_with("combo::") => {
                    if options.account.is_some() {
                        return cli::refuse("--account cannot override a Combo.", 1);
                    }
                    let (combo, keys) = match adapters::input::combos::resolve(&selector[7..]) {
                        Ok(route) => route,
                        Err(e) => return cli::refuse(&e, 1),
                    };
                    cli::report(format!("Using {selector}."));
                    options.limits.combo_targets.clone_from(&combo.targets);
                    match chat.select_combo(combo, keys) {
                        Ok(model) => Some((format!("{}::{}", model.provider, model.id), origin)),
                        Err(e) => return cli::refuse(&e, 1),
                    }
                }
                other => other,
            };
            let configured = match picked {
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
                        for warning in adapters::input::accounts::billing_warnings(
                            &chat.billing_kinds(),
                            chat.is_combo(),
                        ) {
                            cli::report(warning);
                        }
                        if let Some(level) = &options.limits.effort {
                            // An Anthropic Model without effort gets no effort member and the run
                            // goes on, as the comparator does (fixtures/print/
                            // effort-and-budget.json, c6-effort-budget).
                            let without_effort = provider == "anthropic"
                                && effort.levels(&provider, &id).choices.is_empty();
                            let refused = effort
                                .select(&provider, &id, level)
                                .err()
                                .filter(|_| !without_effort);
                            if let Some(message) = refused {
                                return cli::refuse(&message, 1);
                            }
                        }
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
                                    hooks: Box::new(hooks),
                                    tool_context: None,
                                    recipient: session::recipient(&chat, &provider, var, false),
                                    key_source,
                                    max_turns: options.limits.max_turns.filter(|&n| n > 0),
                                    fallback: match print::fallback(
                                        &chat,
                                        options.limits.fallback.as_deref(),
                                    ) {
                                        Ok(model) => model,
                                        Err(message) => return cli::refuse(&message, 1),
                                    },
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
            let seen = files::Seen::default();
            let attach = |prompt: &str| seen.attachments(prompt, &workspace);
            print::run(
                launch, &notices, configured, actions, context, &plugins, &attach,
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
        Ok(Invocation::Install) => cli::refuse(
            "ryuzi: this build has no installer. Fetch the executable by hand and put it where you run it from.",
            1,
        ),
        Ok(Invocation::Update) => cli::refuse(
            "ryuzi: this build has no updater. Fetch the new executable by hand and put it in place of this one.",
            1,
        ),
        Ok(Invocation::Doctor) => {
            let (report, status) = cli::doctor::report();
            cli::answer_with(&report, status)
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
                        if selected.starts_with("combo::")
                            || selected.starts_with("opencode-free::")
                        {
                            return cli::refuse("No single saved account is active. Specify a provider and account to log out.",1);
                        }
                        let _ = chat.choose_headless(&selected);
                    }
                    chat.logout_active()
                }
            };
            for warning in enrollment::revoke_notices() {
                eprintln!("{warning}");
            }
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
        Ok(Invocation::ShellRefused { message }) => {
            if !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
                return cli::unsupported();
            }
            tui::name_console();
            cli::refuse(&message, 1)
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
pub(crate) fn access_chat() -> Chat {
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
    let providers: Vec<Arc<dyn Provider>> = vec![anthropic, openai, Arc::new(Antigravity::new())];
    // Logging out of a Claude or ChatGPT subscription account revokes it first.
    let store = enrollment::Revoking::new(Protected::open());
    let mut chat = Chat::new(providers, Box::new(store));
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

/// Resolve the selected account once, keeping credentials stable across a print Turn.
fn headless_chat(
    anthropic: Arc<Anthropic>,
    openai: Arc<OpenAi>,
    antigravity: Arc<Antigravity>,
    requested: Option<&str>,
    account: Option<&str>,
) -> Result<Chat, String> {
    let saved = Protected::open();
    let environment = [
        (
            Anthropic::PROVIDER,
            "ANTHROPIC_API_KEY",
            anthropic.credential(),
        ),
        (OpenAi::PROVIDER, "OPENAI_API_KEY", openai.credential()),
    ];
    let environment: Vec<_> = environment
        .into_iter()
        .filter(|(provider, _, _)| requested != Some(*provider) || account.is_none())
        .filter_map(|(provider, variable, key)| Some((provider, variable, key?)))
        .collect();
    let has_environment = |provider| environment.iter().any(|(id, _, _)| *id == provider);
    let key = |provider| {
        if requested != Some(provider) || has_environment(provider) {
            return Ok(None);
        }
        match account {
            Some(label) => saved.named(provider, label).map(Some).map_err(|e| e.0),
            None => saved.load(provider).map_err(|e| e.0),
        }
    };
    let mut store = Memory::default();
    if let Some(credential) = key(Anthropic::PROVIDER)? {
        store = store.with(Anthropic::PROVIDER, credential);
    }
    let mut providers: Vec<Arc<dyn Provider>> = vec![anthropic];
    if let Some(credential) = key(OpenAi::PROVIDER)? {
        store = store.with(OpenAi::PROVIDER, credential);
        providers.push(openai);
    } else if requested == Some("combo") || has_environment(OpenAi::PROVIDER) {
        providers.push(openai);
    }
    if let Some(credential) = key(Antigravity::ID)? {
        store = store.with(Antigravity::ID, credential);
        providers.push(antigravity);
    } else if requested == Some("combo") {
        providers.push(antigravity);
    }
    if matches!(requested, Some(OpenCode::ID | "combo")) {
        if account.is_some() {
            return Err("Public or Combo access does not accept --account.".into());
        }
        providers.push(Arc::new(OpenCode));
        if requested == Some(OpenCode::ID) {
            store = store.with(OpenCode::ID, Credential::api_key("public"));
        }
    }
    // Combo keys are pinned by select_combo. Use the profile for quota and
    // deadlines without connecting unrelated default accounts. A logout from
    // this store revokes a subscription sign-in first, as every chat's does.
    let store: Box<dyn CredentialStore> = if requested == Some("combo") {
        Box::new(enrollment::Revoking::new(saved))
    } else {
        Box::new(store)
    };
    let mut chat = Chat::new(providers, store)
        .with_anthropic_fetch_model(Anthropic::fetch_model(|name| env::var(name).ok()));
    for (provider, variable, key) in environment {
        chat.use_environment(provider, variable, key);
    }
    if requested != Some("combo") {
        let _ = chat.login_all();
    }
    Ok(chat)
}

/// Print mode's Actions in the current directory: the command line's permissions over the user,
/// project and local settings files, judged against the workspace, the directories `--add-dir` and the
/// settings add, and the home directory, with Git Bash and the local files and the timeouts the
/// environment sets. A console interrupt stops a running command
/// (fixtures/print/interrupt-during-tool-call.json).
fn print_actions(
    workspace: &Path,
    launch: &Launch,
    trusted: bool,
    sources: &[(Source, SourceSettings)],
    persist: bool,
) -> Actions<Local> {
    let sources: Vec<(Source, &SourceSettings)> = sources
        .iter()
        .map(|(source, settings)| (*source, settings))
        .collect();
    let places = Places::of_launch(
        workspace.to_path_buf(),
        profile::home_dir(),
        launch,
        &sources,
        trusted,
        Path::is_dir,
    );
    let mut effects = Local::new(|name| env::var(name).ok(), true);
    if !persist {
        effects.discard_outputs_on_exit();
    }
    Actions::new(Policy::new(launch, &sources, trusted), places, effects)
        .with_tool_search(|name| env::var(name).ok())
        .with_timeouts(Timeouts::from_env(|name| env::var(name).ok()))
}

/// Whether a trust record trusts the current directory, as a launch decides it.
pub(crate) fn workspace_trusted() -> bool {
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
    ignored_local: Option<&SourceSettings>,
) -> (Vec<(String, String)>, Vec<String>) {
    let values = settings::project_values(workspace);
    if values == ProjectValues::default() && ignored_local.is_none() {
        return Default::default();
    }
    let values = values.in_print_mode(trusted);
    let notices = print::untrusted_notices(
        &values,
        ignored_local,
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
