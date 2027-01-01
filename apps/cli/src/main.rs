#[cfg(test)]
#[macro_use]
#[path = "../../../tests/paths.rs"]
mod paths;

mod adapters;

use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::{env, process::ExitCode};

use adapters::input::cli::{self, Invocation, Reopen};
use adapters::input::debug::{self, Level};
use adapters::input::session;
use adapters::input::{print, selection, tui};
use adapters::output::anthropic::Anthropic;
use adapters::output::antigravity::Antigravity;
use adapters::output::assembly as assembly_files;
use adapters::output::credentials::{Memory, Protected};
use adapters::output::git::worktree::cleanup;
use adapters::output::openai::OpenAi;
use adapters::output::opencode::{OpenCode, OpenCodeGo};
use adapters::output::plugins::marketplaces;
use adapters::output::profile::{self, print_trust, GlobalState};
use adapters::output::tools::Local;
use adapters::output::{
    commands, enrollment, files, git, git_ignore, instructions, mcp, plugins, process, repository,
    safe_mode, settings, team_files, temporary, workflows,
};
use application::assembly;
use application::chat::{
    BareLogout, Billing, Chat, Credential, CredentialStore, LogoutError, Provider,
};
use application::client::ClientCapabilities;
use application::model::{ModelSources, Origin};
use application::retry::Interrupt;
use application::workspace::Opening;
use domain::context::SystemOptions;
use domain::model::ModelRef;
use domain::permission::Source;
use domain::session::Entrypoint;
use domain::workspace::TrustRoot;
use ryuzi_engine::{application, domain, identity};

fn main() -> ExitCode {
    let status = launch();
    plugins::end_session();
    status
}

#[expect(
    clippy::cognitive_complexity,
    reason = "The program's start: the worktree, identity and hosted Session steps in the order they need, then one match over the invocation."
)]
fn launch() -> ExitCode {
    process::enter_cli();
    profile::keep_config_dir();
    let args: Vec<_> = env::args_os().skip(1).collect();
    let invocation = match cli::parse(&args) {
        Ok(Invocation::RootPrompt(options)) if !io::stdout().is_terminal() => {
            Ok(Invocation::Print(options))
        }
        invocation => invocation,
    };
    // Safe mode is decided here, once, before any customization is read (F09 R7).
    match &invocation {
        Ok(Invocation::Service { .. } | Invocation::Worker { .. }) => {
            safe_mode::leave_to_sessions()
        }
        invocation => safe_mode::decide(
            cli::safe_mode(&args),
            matches!(invocation, Ok(Invocation::Hosted { .. })),
        ),
    }
    // A background Session's own process is its shell, with its prompt and its job (ADR 0089).
    // The job's variable is for this process only, not for the processes it starts.
    let (invocation, hosted) = match invocation {
        Ok(Invocation::Hosted {
            session_id,
            prompt,
            resume,
            fork_of,
            options,
            carried,
            reply,
        }) => {
            // It names a job, or this is no background Session (cli::background).
            let job = env::var(adapters::output::daemon::JOB_VARIABLE).unwrap_or_default();
            env::remove_var(adapters::output::daemon::JOB_VARIABLE);
            let words: Vec<&str> = carried.iter().map(String::as_str).collect();
            let view = cli::view_options::taken(&words);
            let shell = cli::background::shell(session_id, resume, fork_of, options, &carried);
            let hosted = tui::Hosted {
                job,
                prompt,
                reply,
                from_view: view.as_ref().is_some_and(|view| view.dispatched),
                folders_agreed: view.is_some(),
                effort: match view {
                    Some(view) => view.effort,
                    None => (cli::background::handed_effort(&words).0).map(str::to_owned),
                },
            };
            (Ok(shell), Some(hosted))
        }
        invocation => (invocation, None),
    };
    // Both Clients must enter the worktree before opening the Workspace. A piped launch
    // without a print request cannot start the shell and must leave the repository alone.
    let worktree = match &invocation {
        Ok(Invocation::Interactive { worktree, .. }) => {
            if !(io::stdin().is_terminal() && io::stdout().is_terminal()) {
                return cli::unsupported();
            }
            worktree.as_ref()
        }
        Ok(Invocation::Print(options)) => options.worktree.as_ref(),
        _ => None,
    };
    // A launch that gives half an identity ends before it makes a worktree.
    let identity = match &invocation {
        Ok(Invocation::Interactive { teammate, .. }) => match lone_teammate(teammate) {
            Ok(None) => None,
            // A shell launched as a teammate is not measured.
            Ok(Some(_)) => return cli::unsupported(),
            Err(message) => {
                tui::name_console();
                return cli::refuse(message, 1);
            }
        },
        Ok(Invocation::Print(options)) => match lone_teammate(&options.teammate) {
            Ok(identity) => identity,
            Err(message) => return cli::refuse(message, 1),
        },
        _ => None,
    };
    let launched = match worktree
        .map(|name| enter_worktree(name.as_deref()))
        .transpose()
    {
        Ok(launched) => launched,
        Err(code) => return code,
    };
    // A background Session's job names the worktree its process made and works in
    // (fixtures/background/bg-worktree-permission.json, `expected.launch.job`).
    if let (Some(hosted), Some(launched), Ok(Invocation::Interactive { reopen, .. })) =
        (&hosted, &launched, &invocation)
    {
        if let (Some(branch), Reopen::Named(session_id)) = (&launched.branch, reopen) {
            let made = Some((launched.path.as_path(), branch.as_str()));
            let job = &hosted.job;
            if let Err(error) = adapters::output::daemon::record_worktree(job, session_id, made) {
                cli::report(format!(
                    "warning: could not record the worktree for job {job}: {error}"
                ));
            }
        }
    }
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
        // Refused before any worktree is made (fixtures/background/tmux-launch-piped.json).
        Ok(Invocation::TmuxWorktree) => cli::refuse(tmux_refusal(), 1),
        Ok(Invocation::Interactive {
            slash_commands,
            model,
            fallback,
            permissions,
            system,
            reopen,
            plugin_dirs,
            mcp_config,
            strict_mcp_config,
            spinner_settings,
            prefill,
            worktree: _,
            agents,
            messaging,
            teammate,
        }) => match open_workspace() {
            // Reopening a Session requires an onboarded profile, as before first-run setup.
            Some(opening)
                if opening.needs_onboarding()
                    && matches!(
                        reopen.source(),
                        Reopen::Continue | Reopen::Resume(_) | Reopen::Pick
                    ) =>
            {
                cli::unsupported()
            }
            Some(opening) => {
                if let Some(value) = &spinner_settings {
                    settings::set_flag_settings(value);
                }
                let system = match system_options(&system, Entrypoint::Shell) {
                    Ok(system) => system,
                    Err(message) => {
                        tui::name_console();
                        return cli::refuse(&message, 1);
                    }
                };
                let servers = match mcp::config(mcp_config.as_deref()) {
                    Ok(servers) => servers,
                    Err(message) => {
                        return cli::refuse(&format!("Error: --mcp-config: {message}"), 1)
                    }
                };
                let (mut agents, agent_model) =
                    match launch_agents(&agents, None, opening.workspace()) {
                        Ok(agents) => agents,
                        Err(message) => {
                            tui::name_console();
                            return cli::refuse(&message, 1);
                        }
                    };
                // An agent the view names and no definition has leaves the default agent
                // (agent-view-options-120x40.json, `bad-agent`).
                if hosted.as_ref().is_some_and(|hosted| hosted.from_view) {
                    agents.main = match agents.main {
                        Some(assembly::MainAgent::Option(name)) => {
                            Some(assembly::MainAgent::Setting(name))
                        }
                        main => main,
                    };
                }
                // The option goes before the setting, and both count with agent teams
                // on alone (fixtures/background/teammate-mode-120x40.json).
                if agent_teams() {
                    agents.teammate_mode = (teammate.mode)
                        .or_else(|| settings::teammate_mode(opening.workspace()))
                        .unwrap_or_default();
                }
                // A `--resume` value that is not a UUID is a picker's search term in the shell,
                // which is not measured, except for a background copy, which takes the one
                // conversation of that title or else searches the picker for the value
                // (chunk-sk23fbq3.js).
                if hosted.is_none()
                    && matches!(reopen.source(), Reopen::Resume(value) if !session::is_uuid(value))
                {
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
                        Entrypoint::Shell,
                        true,
                        workspace,
                        None,
                    ) {
                        Ok(opened) => Ok(Some(opened)),
                        Err(
                            session::Refusal::NoSuchTitle(_) | session::Refusal::Ambiguous { .. },
                        ) if hosted.is_some() => Ok(None),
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
                let mut anthropic = Anthropic::for_session(|name| env::var(name).ok(), workspace);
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
                    vec![anthropic, openai, Arc::new(antigravity), Arc::new(OpenCodeGo::new(effort.clone()))];
                // The engine builds the shell's Chat before the launch dialogs, with no key applied
                // and no sign-in run: the shell applies the keys the user approves and signs in.
                let store: Box<dyn CredentialStore> = match adapters::output::catalog::terminal_store(&effort) {
                    Some(memory) => Box::new(memory),
                    None => Box::new(enrollment::Revoking::new(Protected::open())),
                };
                let chat = assembly::chat(
                    providers,
                    store,
                    Anthropic::fetch_model(|name| env::var(name).ok()),
                );
                let (option, family) = model_option(model, agent_model);
                let models = tui::Models {
                    effort,
                    option,
                    family,
                    environment: env::var("ANTHROPIC_MODEL").ok(),
                };
                // The inbox for local peers is bound before the console opens; an explicit pipe
                // it cannot serve ends the launch (chunk-byewpw7x.js, the setup's inbox start).
                let inbox = match adapters::output::daemon::Inbox::bind(messaging.as_deref()) {
                    Ok(inbox) => inbox,
                    Err(message) => {
                        tui::name_console();
                        return cli::refuse(&message, 1);
                    }
                };
                let mut relaunch = cli::background::carried_flags(
                    &args
                        .iter()
                        .map(|word| word.to_string_lossy().into_owned())
                        .collect::<Vec<_>>(),
                );
                // A Session the shell hands over does not get its variables.
                if safe_mode::on() && !relaunch.iter().any(|word| word == cli::SAFE_MODE) {
                    relaunch.insert(0, cli::SAFE_MODE.to_owned());
                }
                let launched = tui::Launched {
                    slash_commands,
                    chat,
                    models,
                    key,
                    permissions,
                    system,
                    fallback,
                    reopen,
                    opened,
                    plugin_dirs,
                    servers,
                    strict_mcp_config,
                    resume_flags: cli::resume_flags(&args),
                    prefill,
                    screen_reader: cli::screen_reader(&args),
                    agents,
                    hosted,
                    worktree: launched,
                    inbox,
                    relaunch,
                };
                tui::run(opening, launched)
            }
            None => cli::unsupported(),
        },
        Ok(Invocation::Print(mut options)) => {
            let _debug = debug::start(&options.debug, |name| env::var(name).ok());
            debug::log(Level::Debug, "[STARTUP] Print mode started");
            let servers = match mcp::config(options.limits.mcp_config.as_deref()) {
                Ok(servers) => servers,
                Err(message) => return cli::refuse(&format!("Error: --mcp-config: {message}"), 1),
            };
            // The system prompt options' files are read before anything else (fixtures/context/
            // system-prompt-options-print.json: a missing one ends the run with nothing left).
            let system = match system_options(&options.system, Entrypoint::Print) {
                Ok(system) => system,
                Err(message) => return cli::refuse(&message, 1),
            };
            let workspace = env::current_dir().unwrap_or_default();
            // A teammate's agent type counts with its identity alone (a-type-only).
            let agent_type = (identity.as_ref()).and(options.teammate.agent_type.as_deref());
            let (mut agents, agent_model) =
                match launch_agents(&options.agents, agent_type, &workspace) {
                    Ok(agents) => agents,
                    Err(message) => return cli::refuse(&message, 1),
                };
            if let Some(identity) = identity {
                let Some(data) = profile::data_dir() else {
                    return cli::refuse("Error: there is no profile folder for team files.", 1);
                };
                agents.alone = Some(application::tools::team::Alone {
                    identity,
                    files: Arc::new(team_files::TeamFiles::new(data)),
                });
            }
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
            let project_values = settings::project_values(&workspace);
            let project_env = project_values.clone().in_print_mode(trusted).env;
            // The plugins are read without running anything; an untrusted Workspace's own
            // settings do not start the hooks and servers of a plugin only they enable (ADR 0052).
            plugins::seeds::register(&workspace);
            let plugins = plugins::load(&workspace, &options.plugin_dirs, trusted);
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
            let (option, family) = model_option(options.model.take(), agent_model);
            let family = family.as_deref();
            let sources = ModelSources {
                option,
                environment: var("ANTHROPIC_MODEL"),
                settings: env::current_dir()
                    .map(|workspace| settings::model_settings(&workspace))
                    .unwrap_or_default(),
            };
            let mut anthropic = Anthropic::for_session(var, &workspace);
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
            let skills = options.slash_commands.then(|| {
                let (user, project) =
                    commands::contributions(&workspace, profile::data_dir().as_deref(), |_| true);
                assembly::Skills {
                    catalog: domain::command::Catalog::new(user, project, false)
                        .with_workflows(workflows::commands(&workspace, true))
                        .with_plugins(plugins.commands()),
                    expand: commands::expand_skill,
                    find: commands::beside,
                }
            });
            // A launch that reopens a Session opens its journal first: the route it recorded
            // picks the Provider.
            let mut launch = match print::Launch::new(options, &workspace) {
                Ok(launch) => launch,
                Err(code) => return code,
            };
            // -w names the worktree before the one the Session was in.
            let resumed = match launched.is_none().then(|| launch.worktree(&workspace)) {
                Some(Ok(resumed)) => resumed,
                Some(Err(code)) => return code,
                None => None,
            };
            let mut picked = sources.pick_beside(family, launch.route());
            let journal = launch.take_journal();
            let saved_mode = (journal.as_ref()).and_then(|journal| journal.reopened.saved_mode);
            let options = &launch.options;
            let mut antigravity = Antigravity::new();
            antigravity.effort = effort.clone();
            let antigravity = Arc::new(antigravity);
            let requested_of = |picked: &Option<(String, Origin)>| {
                picked.as_ref().map(|(selector, _)| {
                    let provider = selector
                        .split_once("::")
                        .map_or(Anthropic::PROVIDER, |(provider, _)| provider);
                    provider.to_owned()
                })
            };
            // Headless access is loaded for the requested Provider.
            let mut requested = requested_of(&picked);
            let account = options.account.clone();
            let access = |requested: Option<&str>| {
                headless_access(
                    anthropic.clone(),
                    openai.clone(),
                    antigravity.clone(),
                    requested,
                    account.as_deref(),
                )
            };
            let provider_access = || {
                debug::log(Level::Debug, "[STARTUP] Settings, plugins and context loaded");
                launch
                    .check_resume()
                    .and_then(|()| access(requested.as_deref()))
                    .map_err(|message| assembly::Failure { message, code: 1 })
            };
            // Both adapters receive the Session context and the permitted tools.
            let inputs = assembly::Inputs {
                turns: print::TURNS,
                entrypoint: Entrypoint::Print,
                workspace: workspace.clone(),
                added,
                approved: Vec::new(),
                sources: tool_sources,
                workflows: settings::workflow_settings(&workspace),
                command_diffs: settings::command_diffs(&workspace),
                trusted,
                project_values,
                web_search,
                permissions: options.permissions.clone(),
                reopen: &options.reopen,
                saved_mode,
                system,
                plugins: &plugins,
                agent_turns: options.limits.max_turns.filter(|&n| n > 0),
                agents,
                subagent_defaults: settings::subagent_defaults(&workspace),
                discard_outputs: !options.persist,
                skills,
                environment: &|name| env::var(name).ok(),
                tool_servers: assembly::ServerInputs {
                    start: assembly::Start::Blocking,
                    strict: options.limits.strict_mcp_config,
                    disabled: disabled_mcp_servers.into_iter().collect(),
                },
                provider_access: Box::new(provider_access),
                journal,
            };
            let effects = Local::new(|name| env::var(name).ok(), true);
            let mut tool_servers = assembly_files::Servers::new(servers, &plugins);
            let (mut assembled, opened) = match assembly::open(
                inputs,
                ClientCapabilities::none(),
                effects,
                &mut assembly_files::Disk.ports(&mut tool_servers),
            ) {
                Ok(opened) => opened,
                Err(failure) => return cli::refuse(&failure.message, failure.code),
            };
            if let Some(launched) = launched {
                assembled.actions.lock().unwrap_or_else(PoisonError::into_inner)
                    .started_in_worktree(launched);
            }
            if let Some(resumed) = resumed {
                if let Err(error) = env::set_current_dir(&resumed.path) {
                    return cli::refuse(&format!("Error: {}: {error}", resumed.path.display()), 1);
                }
                let mut actions = assembled.actions.lock().unwrap_or_else(PoisonError::into_inner);
                (assembled.chat).set_environment(&instructions::environment(
                    &resumed.path,
                    &actions.advertised(),
                ));
                actions.resume_in_worktree(resumed);
            }
            let notices = print::notices(
                opened,
                &profile::project_key(&key),
                &state_file().display().to_string(),
            );
            let options = &mut launch.options;
            // If the recorded route is stale, configure the ordinary launch default instead.
            if let Some((route, Origin::Session)) = &picked {
                if !assembled.chat.recorded_available(route) {
                    picked = sources.pick_beside(family, None);
                    requested = requested_of(&picked);
                    match access(requested.as_deref()) {
                        Ok(access) => assembled.replace_chat(access),
                        Err(message) => return cli::refuse(&message, 1),
                    }
                }
            }
            let requested = requested.as_deref();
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
            if requested == Some(OpenCode::ID)
                && (options.limits.fallback.is_some() || options.limits.effort.is_some())
            {
                return cli::refuse(selection::FALLBACK_ROUTE, 1);
            }
            {
                let mut actions = assembled.actions.lock().unwrap_or_else(PoisonError::into_inner);
                actions.on_workflow_end(|| debug::log(Level::Debug, "[engine] workflow ended"));
                actions.on_ignored_workflow_model(|line| debug::log(Level::Debug, line));
                (assembled.chat).offer(&actions);
            }
            // As a Combo's lines are, that of a move to another account goes to stderr.
            assembled.chat.accounts().tell_moves(|line| cli::report(line));
            // A background sub-agent starts at its Agent call, beside the Turn, on Effects of its
            // own (ADR 0091).
            (assembled.turns).start_agents_at_launch(
                || Local::new(|name| env::var(name).ok(), true),
                || debug::log(Level::Debug, "[engine] background sub-agent ended"),
            );
            // With RYUZI_EXPERIMENTAL_OBSERVER_AGENTS, the comparator's
            // CLAUDE_CODE_EXPERIMENTAL_OBSERVER_AGENTS (ADR 0004), agent types' observers run
            // beside the conversations they watch (F12 R64).
            (assembled.turns)
                .start_observers(|| Local::new(|name| env::var(name).ok(), true), None);
            // RYUZI_AGENT_PROGRESS_SUMMARIES and RYUZI_DISABLE_AGENT_PROGRESS_SUMMARIES: the
            // comparator's CLAUDE_CODE_ variables of those names (ADR 0004). The disable switch is
            // read again at each look at a sub-agent.
            let summaries = application::tools::agent::Summaries::from_env(
                |name| env::var(name).ok(),
                |name| env::var(name).ok(),
            );
            (assembled.actions.lock().unwrap_or_else(PoisonError::into_inner))
                .set_progress_summaries(summaries);
            // A workflow's agents start on the same runner, at most a limit of a run's agents
            // at once (F12 R66).
            let processors = std::thread::available_parallelism().map_or(1, usize::from);
            let limit = application::tools::workflow::agents::limit(
                processors,
                env::var("RYUZI_WORKFLOW_MAX_CONCURRENT_AGENTS").ok().as_deref(),
            );
            // Agents of the same prompt prefix wait for the first one's reply, so that they
            // read its cache.
            let hold = application::tools::workflow::stagger::hold(
                env::var("RYUZI_WORKFLOW_PREFIX_STAGGER_MS").ok().as_deref(),
            );
            (assembled.actions.lock().unwrap_or_else(PoisonError::into_inner))
                .hold_workflow_agents_for(hold);
            // Each run's journal, its agents' transcripts and its snapshot go to the
            // Session's folder.
            (assembled.turns).start_workflow_agents(
                || Local::new(|name| env::var(name).ok(), true),
                limit,
                Arc::new(adapters::output::workflow::records::Disk),
                assembled.chat.credential_mask().clone(),
                None,
            );
            // The Session goes to the run with its configuration; without one, it ends with the
            // run all the same.
            let mut assembled = Some(assembled);
            let chat = &mut assembled.as_mut().expect("the assembled Session").chat;
            let picked = match picked {
                Some((selector, origin)) if selector.starts_with("combo::") => {
                    if options.account.is_some() {
                        return cli::refuse("--account cannot override a Combo.", 1);
                    }
                    let (combo, keys) = match adapters::input::combos::resolve_for_print(
                        &selector[7..],
                        &options.limits,
                    ) {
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
                Some((selected, origin)) => match family {
                    Some(family) => Some((chat.main_family(family, &selected), origin)),
                    None => Some((selected, origin)),
                },
                None => None,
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
                        // A print run is a Session in which the OpenCode account is active.
                        if chat.billing_kinds().contains(&Billing::OpenCodeGo)
                            && effort.show_go_warning()
                        {
                            cli::report(adapters::input::accounts::GO_WARNING);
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
                                let recipient = session::recipient(chat, &provider, var, false);
                                let fallback = match print::fallback(
                                    chat,
                                    options.limits.fallback.as_deref(),
                                ) {
                                    Ok(model) => model.map(|model| model.id),
                                    Err(message) => return cli::refuse(&message, 1),
                                };
                                Ok(print::Configured {
                                    tool_context: None,
                                    recipient,
                                    key_source,
                                    max_turns: options.limits.max_turns.filter(|&n| n > 0),
                                    fallback,
                                    session: assembled.take().expect("the assembled Session"),
                                    model: ModelRef { provider, id },
                                    prepare: Some(prepare),
                                    interrupt,
                                    preparation_usage: Default::default(),
                                    requested: false,
                                })
                            }
                        }
                    }
                },
            };
            let workspace = env::current_dir().unwrap_or(workspace);
            let seen = files::Seen::default();
            let attach = |prompt: &str| seen.attachments(prompt, &workspace);
            let updates = marketplaces::update_in_background(&workspace);
            cleanup::start(&workspace, |line| debug::log(Level::Debug, line));
            let code = print::run(launch, &notices, configured, &plugins, &attach);
            drop(updates);
            drop(assembled);
            debug::log(Level::Debug, "Print mode finished");
            code
        }
        Ok(Invocation::Marketplace(form)) => {
            form.run(&env::current_dir().unwrap_or_default(), figures())
        }
        Ok(Invocation::PluginRemoval(removal)) => {
            removal.run(&env::current_dir().unwrap_or_default(), figures())
        }
        Ok(Invocation::PluginInstall(form)) => {
            form.run(&env::current_dir().unwrap_or_default(), figures())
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
        Ok(Invocation::Background {
            spelled,
            print,
            prompt,
            session_id,
            options,
            resume,
            fork,
            lacks,
            misread,
        }) => match cli::background::refused_launch(spelled, print, lacks.as_deref()) {
            Some(refused) => refused,
            None => cli::background::launch(prompt, session_id, options, &misread, resume, fork),
        },
        Ok(Invocation::Service { origin, spawned_by }) => {
            cli::background::serve(&origin, &spawned_by)
        }
        Ok(Invocation::AgentsHelp) => cli::answer(&cli::agents_help()),
        Ok(Invocation::Agents {
            json,
            all,
            cwd,
            options,
        }) => cli::background::agents(json, all, cwd, options),
        Ok(Invocation::Respawn { words }) => cli::background::respawn(&words),
        Ok(Invocation::Stop { command, words }) => cli::background::stop(command, &words),
        Ok(Invocation::Attach { words }) => cli::background::attach(&words),
        Ok(Invocation::Logs { words }) => cli::background::logs(&words),
        Ok(Invocation::Rm { words }) => cli::background::rm(&words),
        Ok(Invocation::Worker {
            pipe,
            columns,
            rows,
            session,
        }) => cli::background::host(&pipe, columns, rows, &session),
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
        Ok(Invocation::NonInteractive) => cli::non_interactive(),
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
            | Invocation::RootPrompt(_)
            | Invocation::Hosted { .. }
            | Invocation::Unsupported,
        ) => cli::unsupported(),
        Err(error) => {
            cli::report(error);
            ExitCode::FAILURE
        }
    }
}

/// What a launch takes as `--model` and the Model family it resolves beside its other options:
/// `option`, or else the Model the main agent's definition names, a family apart
/// ([`Chat::main_family`]). `--model` sends a family's name unchanged (ADR 0001).
fn model_option(
    option: Option<String>,
    agent_model: Option<String>,
) -> (Option<String>, Option<String>) {
    match (option, agent_model) {
        (None, Some(model)) if domain::model::is_family(&model) => (None, Some(model)),
        (option, model) => (option.or(model), None),
    }
}

/// The definitions of `--agents` and the agent the main conversation runs as, `--agent`'s or
/// else the `agent` setting's, with the Model a definition of that name selects
/// (fixtures/background/agent-options-print.json, main-model); or the text the launch ends with.
fn launch_agents(
    options: &cli::AgentOptions,
    agent_type: Option<&str>,
    workspace: &Path,
) -> Result<(assembly::LaunchAgents, Option<String>), String> {
    let definitions = match &options.definitions {
        Some(value) => adapters::output::agents::from_option(value, workspace)?,
        None => Vec::new(),
    };
    // `--agent` goes before a teammate's `--agent-type`, and that before the setting: an unknown
    // type is ignored (teammate-alone-print.json, a-unknown-type and a-type-and-agent).
    let main = (options.agent.clone().map(assembly::MainAgent::Option)).or_else(|| {
        let setting = settings::agent_setting(workspace);
        match agent_type.filter(|name| !name.is_empty()) {
            Some(agent_type) => Some(assembly::MainAgent::Teammate {
                agent_type: agent_type.to_owned(),
                setting,
            }),
            None => setting.map(assembly::MainAgent::Setting),
        }
    });
    let model = main.as_ref().and_then(|main| {
        let (assembly::MainAgent::Option(name)
        | assembly::MainAgent::Setting(name)
        | assembly::MainAgent::Teammate {
            agent_type: name, ..
        }) = main;
        let definition = definitions.iter().find(|agent| agent.name == *name)?;
        definition.definition.model.clone()
    });
    let agents = assembly::LaunchAgents {
        definitions,
        main,
        ..Default::default()
    };
    Ok((agents, model))
}

/// Whether the environment turns agent teams on for this launch.
fn agent_teams() -> bool {
    application::tools::agent::Switches::from_env(|name| env::var(name).ok()).teams
}

/// The teammate a launch with agent teams on says it is, if it does, or why the launch ends;
/// with teams off the options are ignored (fixtures/background/teammate-alone-print.json,
/// a-all-off and a-name-only-off).
fn lone_teammate(
    given: &cli::TeammateOptions,
) -> Result<Option<domain::teammate::Identity>, &'static str> {
    if !agent_teams() {
        return Ok(None);
    }
    domain::teammate::Identity::given(
        given.agent_id.as_deref(),
        given.agent_name.as_deref(),
        given.team_name.as_deref(),
        given.color.as_deref(),
    )
}

/// The system prompt options with their files read: a file's text as it is, joined to the text
/// option as the comparator joins them (fixtures/context/system-prompt-options-print.json and
/// system-prompt-options-shell.json). A missing file gives the measured line, with the absolute
/// path in the shell and the path as given in print mode.
fn system_options(
    system: &cli::SystemPrompt,
    entrypoint: Entrypoint,
) -> Result<SystemOptions, String> {
    let read = |path: &Option<String>, what: &str| -> Result<Option<String>, String> {
        let Some(path) = path else {
            return Ok(None);
        };
        match std::fs::read(path) {
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let shown = match entrypoint {
                    Entrypoint::Print => PathBuf::from(path),
                    Entrypoint::Shell => std::path::absolute(path)
                        .map(|path| instructions::normalize(&path))
                        .unwrap_or_else(|_| PathBuf::from(path)),
                };
                Err(format!("Error: {what} file not found: {}", shown.display()))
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

/// The chat `auth status` and `auth logout` read: the build's Providers over the saved
/// credentials, with Anthropic and OpenAI environment keys used without asking, as the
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
    let providers: Vec<Arc<dyn Provider>> = vec![
        anthropic,
        openai,
        Arc::new(Antigravity::new()),
        Arc::new(OpenCodeGo::new(Default::default())),
    ];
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

/// Resolve the selected account once, keeping credentials stable across a print Turn: the
/// Provider objects, the credential store and the environment keys print mode's Session gets its
/// Chat from.
fn headless_access(
    anthropic: Arc<Anthropic>,
    openai: Arc<OpenAi>,
    antigravity: Arc<Antigravity>,
    requested: Option<&str>,
    account: Option<&str>,
) -> Result<assembly::ProviderAccess, String> {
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
    let effort = anthropic.effort.clone();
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
    if let Some(credential) = key(OpenCodeGo::ID)? {
        providers.push(Arc::new(OpenCodeGo::for_print(effort, &credential)?));
        store = store.with(OpenCodeGo::ID, credential);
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
        // A limit may move the run to the other accounts the profile holds (ADR 0101).
        Box::new(store.beside(saved.saved_accounts()))
    };
    Ok(assembly::ProviderAccess {
        providers,
        store,
        environment,
        anthropic_fetch_model: Anthropic::fetch_model(|name| env::var(name).ok()),
        combo: requested == Some("combo"),
    })
}

/// Whether a trust record trusts the current directory, as a launch decides it.
pub(crate) fn workspace_trusted() -> bool {
    env::current_dir().is_ok_and(|workspace| profile::workspace_trusted(&workspace))
}

/// The current directory as a Workspace to open in the shell. A profile without a global
/// state file onboards first.
fn open_workspace() -> Option<Opening<GlobalState>> {
    let workspace = env::current_dir().ok()?;
    let settings = settings::project_settings(&workspace);
    let home = profile::home_dir();
    let root = TrustRoot::of(&workspace, repository::root(&workspace), home.as_deref());
    Some(Opening::new(
        GlobalState::launch()?,
        workspace,
        root,
        &settings,
    ))
}

/// `-w, --worktree [name]`: makes the Session's git worktree with the `worktree` settings and
/// makes it the current directory, or refuses with exit status 1 in the comparator's words
/// (fixtures/background/worktree-print.json, nogit and backslash; ADR 0087).
fn enter_worktree(name: Option<&str>) -> Result<domain::worktree::Session, ExitCode> {
    let workspace = env::current_dir().unwrap_or_default();
    let settings = settings::worktree_settings(&workspace);
    match git::worktree::create(&workspace, name, &settings, std::process::id()) {
        Ok(entered) => env::set_current_dir(&entered.path)
            .map(|()| entered)
            .map_err(|error| cli::refuse(&format!("Error creating worktree: {error}"), 1)),
        Err(git::worktree::Refusal::NotARepository) => Err(cli::refuse(
            &format!(
                "Error: Can only use --worktree in a git repository, but {} is not a git \
                 repository. Configure a WorktreeCreate hook to use --worktree with other VCS \
                 systems.",
                workspace.display()
            ),
            1,
        )),
        Err(git::worktree::Refusal::Creating(detail)) => Err(cli::refuse(
            &format!("Error creating worktree: {detail}"),
            1,
        )),
    }
}

/// Why `--tmux` with `--worktree` makes nothing on Windows: the Workspace's trust comes first.
fn tmux_refusal() -> &'static str {
    match workspace_trusted() {
        true => "Error: --tmux is not supported on Windows",
        false => {
            "Workspace trust not yet accepted. Run `ryuzi` once in this directory and accept \
             the trust dialog, then retry with --worktree."
        }
    }
}

/// The global state file, as print mode's notices name it.
fn state_file() -> PathBuf {
    profile::state_file().unwrap_or_else(|| ".ryuzi.json".into())
}

/// The figures a `plugin` form prints, for the terminal the environment names.
fn figures() -> cli::plugin::Figures {
    cli::plugin::figures(|name| env::var(name).ok())
}
