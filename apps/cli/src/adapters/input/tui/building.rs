//! Session building: the launch dialogs before the composer opens, the shell's launch inputs to
//! the engine's Session assembly, and the conversation, hooks and tool servers of the Session.

use std::io;
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::sync::{Arc, PoisonError};
use std::time::Instant;

use super::composer::{Composer, Paths};
use super::conversation::{self, Conversation, Pin, Save, SaveRule};
use super::dialogs::{ask, fix_prompt, Answer, Dialog};
use super::diff_panel;
use super::javascript;
use super::shell::{Reader, Shell};
use super::skills::Skills;
use super::terminal::Console;
use super::theme::{self, Theme};
use super::tool_hooks::ToolHooks;
use super::view::{self, Entry};
use super::{
    memory, onboarding, permissions, powerup, printable, quit, reader, resume, terminal,
    terminal_setup, Boot, Ending, EnvironmentKey, Launched,
};
use crate::adapters::input::debug::{self, Level};
use crate::adapters::input::session as sessions;
use crate::adapters::input::{cli, combos, print, selection};
use crate::adapters::output::assembly as assembly_files;
use crate::adapters::output::git::worktree::cleanup;
use crate::adapters::output::opencode::OpenCode;
use crate::adapters::output::{
    agents, clipboard, commands, credentials, daemon, files, git_ignore, instructions, mcp, peers,
    plugins, profile, settings, tools,
};
use crate::application::assembly::{self, PermissionSettings, Refusal, Selection};
use crate::application::chat::{Chat, Provider};
use crate::application::client::ClientCapabilities;
use crate::application::model::{ModelSources, Origin};
use crate::application::policy::{self, NotSaved};
use crate::application::tools::{judged, left_behind, workflow, Effects, SharedJudgement};
use crate::application::workspace::{Opening, Profile};
use crate::domain::mention;
use crate::domain::permission::{self, Kind, Places, Rule, Source};
use crate::domain::renderer::Renderer;
use crate::domain::session::{Entrypoint, Message};
use crate::domain::workspace::{Decision, ProjectValues};

/// Only the user's own file records consent. Even a disabled --allow launch asks,
/// but the disable still takes precedence when building the Session policy.
pub(super) fn confirm_bypass(
    launch: &mut permission::Launch,
    sources: &[(Source, &permission::SourceSettings)],
    consent: settings::BypassConsent<'_>,
    ask: impl FnOnce() -> io::Result<Answer>,
) -> io::Result<Result<bool, Ending>> {
    let requested = launch.requests_bypass(sources);
    // The settings' own request, also where the mode of `--proactivity` stands over it: the notice
    // is told all the same (chunk-7n4mfxe1.js `Kbo`).
    let without_level = permission::Launch {
        proactivity: None,
        ..launch.clone()
    };
    let blocked = without_level.requests_bypass(sources) && launch.bypass_disabled(sources);
    if launch.allow_skip || (requested && !blocked) {
        let file = match consent {
            settings::BypassConsent::File(file) => Some(file),
            settings::BypassConsent::SessionOnly => None,
            settings::BypassConsent::Missing => {
                return Err(io::Error::other("No user settings folder."))
            }
        };
        if !file.is_some_and(settings::bypass_consent) {
            match ask()? {
                Answer::Proceed => {
                    if let Some(file) = file {
                        settings::record_bypass_consent(file)?;
                    }
                }
                Answer::End(ending) | Answer::Erase(ending) => return Ok(Err(ending)),
                _ => unreachable!("the bypass warning requires explicit acceptance"),
            }
        }
        launch.bypass_confirmed = true;
    }
    Ok(Ok(blocked))
}

/// The folders `--add-dir` names that the launch asks about: each existing folder outside the
/// workspace, once. A missing folder is left out without a message, as print mode leaves it out
/// (fixtures/settings/additional-directories-print.json; interactively not measured).
pub(super) fn requested_folders(
    workspace: &Path,
    home: Option<&Path>,
    launch: &permission::Launch,
) -> Vec<PathBuf> {
    let places = Places {
        working: vec![workspace.to_path_buf()],
        home: home.map(Path::to_path_buf),
    };
    let mut folders: Vec<PathBuf> = Vec::new();
    for entry in &launch.directories {
        let folder = places.directory(entry);
        let known = folders
            .iter()
            .any(|known| permission::same_path(known, &folder));
        if folder.is_dir() && places.holding(&folder).is_none() && !known {
            folders.push(folder);
        }
    }
    folders
}

/// Saves a prompt's lasting rule in `folder`'s local settings file and lists that file in the
/// global git ignore file, as the comparator does for its own
/// (fixtures/authorization/bash-repeat-approval-120x40.json).
pub(super) fn save_rule(folder: &Path, rule: &Rule) {
    if settings::add_local_allow_rule(folder, rule).is_ok() {
        let _ = git_ignore::ignore_local_settings();
    }
}

/// Saves each rule in the folder the Session works in then: one given in a worktree is the
/// worktree's (fixtures/background/worktree-shell-120x40.json, rule).
fn rule_saver(session: SharedJudgement) -> SaveRule {
    Box::new(move |rule| {
        let folder = judged(&session).places.root().map(PathBuf::from);
        if let Some(folder) = folder {
            save_rule(&folder, rule);
        }
    })
}

/// The /permissions panel's settings files: the user file and `workspace`'s project and local
/// files (ADR 0004, ADR 0005), and the disk a typed folder is looked up on. A change to the local
/// file lists it in the global git ignore file, as a prompt's lasting rule does.
pub(super) struct SettingsFiles(pub(super) PathBuf);

impl SettingsFiles {
    /// Saves a change of `source` with `change`, or says why it was not saved.
    fn save(
        &self,
        source: Source,
        change: impl FnOnce(&Path) -> io::Result<()>,
    ) -> Result<(), NotSaved> {
        let Some(file) = settings::source_file(&self.0, source) else {
            return Err(NotSaved {
                source,
                file: None,
                reason: "no settings file".to_owned(),
            });
        };
        change(&file).map_err(|error| NotSaved {
            source,
            reason: error.to_string(),
            file: Some(file),
        })?;
        if source == Source::Local {
            let _ = git_ignore::ignore_local_settings();
        }
        Ok(())
    }
}

impl policy::Files for SettingsFiles {
    fn add_rule(&mut self, source: Source, kind: Kind, rule: &Rule) -> Result<(), NotSaved> {
        self.save(source, |file| settings::add_rule(file, kind, rule))
    }

    fn delete_rule(&mut self, source: Source, kind: Kind, rule: &Rule) -> Result<(), NotSaved> {
        self.save(source, |file| settings::delete_rule(file, kind, rule))
    }

    fn remember_directory(&mut self, folder: &Path) -> Result<(), NotSaved> {
        self.save(Source::Local, |file| settings::add_directory(file, folder))
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn directories(&self, path: &Path) -> Box<dyn Iterator<Item = String>> {
        let entries = std::fs::read_dir(path).into_iter().flatten();
        Box::new(entries.flatten().filter_map(|entry| {
            if !entry.file_type().ok()?.is_dir() {
                return None;
            }
            entry.file_name().into_string().ok()
        }))
    }
}

/// What the shell does once, when the first prompt is submitted.
pub(super) type Housekeeping = Box<dyn FnOnce()>;

/// The comparator's housekeeping at the first prompt: when `workspace`'s local settings file
/// loads, that file is listed in the global git ignore file, as print mode lists it before its
/// request (fixtures/settings/local-settings-git-ignore-write.json, interactive: never while the
/// composer waits; permission-ask-rules-prompt-120x40.json, expected.files). The shell opens only
/// a trusted Workspace.
fn housekeeping(workspace: &Path) -> Housekeeping {
    let workspace = workspace.to_path_buf();
    Box::new(move || {
        if settings::local_settings_load(&workspace) {
            let _ = git_ignore::ignore_local_settings();
        }
    })
}

#[expect(
    clippy::cognitive_complexity,
    reason = "The shell's launch in the order a person meets it, from the first-run screens to the running shell: the dialogs that can end it, the picker and the assembly of the Session, its conversation, composer and shell."
)]
pub(super) fn session<P: Profile>(
    console: &mut Console,
    mut opening: Opening<P>,
    renderer: Renderer,
    launch: Launched,
    boot: &mut Boot,
) -> io::Result<Ending> {
    let workspace = opening.workspace().to_path_buf();
    let mut chat = launch.chat;
    let mut key = launch.key;
    let hosted = launch.hosted;
    let inbox = launch.inbox;
    let home = profile::home_dir();
    // A background Session submits its prompt as soon as its shell opens.
    let mut initial_prompt = hosted.as_ref().and_then(|hosted| hosted.prompt.clone());
    let mut mcp_notices = Vec::new();
    let mut project_servers: Vec<(String, mcp::Config)> = Vec::new();
    let mut mcp_checked = false;
    // A profile that has not completed onboarding goes through the first-run screens first, which
    // also ask about the environment's keys (fixtures/terminal/first-run-120x40.json). An offer of
    // the lessons repeats them (fixtures/terminal/powerup-120x40.json).
    let offer = powerup::Offer::from_environment();
    if opening.needs_onboarding() || offer.is_some() {
        if let Some(ending) = onboarding::run(console, &mut opening, &key)? {
            return Ok(ending);
        }
    }
    // The step comes once the Workspace is trusted, before the environment's key is asked about
    // (chunk-tjy9h1te.js: PowerupDiscoveryStep before ApproveApiKey).
    let mut step = offer == Some(powerup::Offer::Step);
    loop {
        let decision = opening.next_decision();
        // The environment's key is asked about once the Workspace is trusted and before the
        // settings dialog, as the comparator asks (evidence e589b20d-e9ad-4c97-970f-7129ef15f93b).
        if !matches!(decision, Some(Decision::Trust { .. })) {
            if let Err(reason) = &launch.opened {
                let reason = printable::line(reason.to_string());
                terminal::write(&format!("\x1b[H\x1b[J{reason}\r\n"))?;
                return Ok(quit(1));
            }
            if !mcp_checked {
                mcp_checked = true;
                if launch.strict_mcp_config {
                    // Ryuzi's own bound: with --strict-mcp-config no server of .mcp.json starts
                    // and no dialog is shown, as print mode treats the flag.
                } else {
                    match mcp::project_servers(&workspace) {
                        Ok(entries) => {
                            let entries = mcp::without_dynamic(entries, &launch.servers);
                            let mut approvals = settings::project_mcp_settings(&workspace);
                            // Ryuzi's own choice when several servers wait: the dialog is shown
                            // once per waiting server, in the order of .mcp.json. The approvals
                            // are read again after every written answer, so "Use all" covers
                            // the servers still waiting in this launch while a disabled name
                            // still does not start.
                            for (name, config) in mcp::project_configs(entries) {
                                match approvals.state(&name) {
                                    settings::ProjectMcpState::Disabled => {}
                                    settings::ProjectMcpState::Enabled => {
                                        project_servers.push((name, config));
                                    }
                                    settings::ProjectMcpState::Ask => {
                                        match ask(console, &Dialog::ProjectMcp(&name))? {
                                            Answer::Mcp(choice) => {
                                                let local = settings::source_file(
                                                    &workspace,
                                                    Source::Local,
                                                );
                                                let written = local.as_deref().map_or_else(
                                                    || {
                                                        Err(io::Error::new(
                                                            io::ErrorKind::NotFound,
                                                            "no local settings file",
                                                        ))
                                                    },
                                                    |file| {
                                                        settings::record_mcp_choice(
                                                            file, &name, choice,
                                                        )
                                                    },
                                                );
                                                match written {
                                                    Ok(()) => {
                                                        let _ = git_ignore::ignore_local_settings();
                                                        approvals = settings::project_mcp_settings(
                                                            &workspace,
                                                        );
                                                        if matches!(
                                                            choice,
                                                            settings::McpChoice::Use
                                                                | settings::McpChoice::UseAll
                                                        ) {
                                                            project_servers.push((name, config));
                                                        }
                                                    }
                                                    Err(error) => {
                                                        mcp_notices.push(permissions::not_saved(
                                                            &NotSaved {
                                                                source: Source::Local,
                                                                file: local,
                                                                reason: error.to_string(),
                                                            },
                                                            home.as_deref(),
                                                        ));
                                                    }
                                                }
                                            }
                                            Answer::End(ending) | Answer::Erase(ending) => {
                                                return Ok(ending)
                                            }
                                            Answer::Proceed | Answer::Approve(_) => {
                                                unreachable!("the project MCP dialog has choices")
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        Err(message) => mcp_notices.push(message),
                    }
                }
            }
            if std::mem::take(&mut step) {
                if let Some(ending) = onboarding::offer_step(console)? {
                    return Ok(ending);
                }
            }
            for offered in key.drain(..) {
                if let Some(ending) = use_key(console, &mut chat, Some(offered))? {
                    return Ok(ending);
                }
            }
        }
        let Some(decision) = decision else {
            break;
        };
        let dialog = match &decision {
            Decision::Trust {
                sets_environment,
                root,
            } => Dialog::Trust {
                workspace: &workspace,
                root,
                sets_environment: *sets_environment,
            },
            Decision::InvalidSettings(error) => Dialog::Settings(std::slice::from_ref(error)),
        };
        match ask(console, &dialog)? {
            Answer::Proceed if matches!(decision, Decision::Trust { .. }) => opening.trust()?,
            Answer::Approve(true) => {
                if let Dialog::Settings(errors) = dialog {
                    initial_prompt = Some(fix_prompt(errors));
                }
            }
            Answer::Proceed | Answer::Approve(false) => {}
            Answer::Mcp(_) => unreachable!("the project MCP dialog is asked apart"),
            Answer::End(ending) | Answer::Erase(ending) => return Ok(ending),
        }
    }
    // Each folder `--add-dir` names is asked about before the composer opens; only 'Yes, add it'
    // makes it a working directory, for this Session only
    // (fixtures/authorization/read-outside-prompt-120x40.json, cases[1] and cases[2]).
    let mut added = Vec::new();
    let mut left_out = Vec::new();
    let kept = hosted.as_ref().and_then(|hosted| hosted.carried());
    let handed = hosted.as_ref().is_some_and(|hosted| hosted.handed_over());
    // The account goes along with any background Session, the rest with one a shell handed over.
    let accounts = kept
        .as_ref()
        .map_or(Vec::new(), |kept| kept.accounts.clone());
    let carried = kept.filter(|_| handed);
    let requested = match &carried {
        // The person was asked in the shell that handed the Session over.
        Some(carried) => {
            let folders = carried.folders.iter().map(PathBuf::from);
            added.extend(folders.filter(|folder| folder.is_dir()));
            Vec::new()
        }
        None => requested_folders(&workspace, home.as_deref(), &launch.permissions),
    };
    for folder in requested {
        // The `--add-dir` of the agent view (agent-view-options-120x40.json, `add-dir`) or of a
        // `--bg` launch, which checked its trust, is the answer.
        if hosted.as_ref().is_some_and(|hosted| hosted.folders_agreed) {
            added.push(folder);
            continue;
        }
        match ask(console, &Dialog::AddDirectory(&folder))? {
            Answer::Approve(true) => added.push(folder),
            Answer::Approve(false) | Answer::Proceed => left_out.push(folder.display().to_string()),
            Answer::Mcp(_) => unreachable!("the project MCP dialog is asked apart"),
            Answer::End(ending) | Answer::Erase(ending) => return Ok(ending),
        }
    }
    // The main screen keeps a line naming the folders left out where the dialog was, which stays
    // there after the shell ends (differential, read-outside-prompt-120x40's cases[2]).
    if !left_out.is_empty() {
        let line = printable::line(view::starting_without(&left_out));
        terminal::write(&format!("{line}\r\n"))?;
    }
    // A project file that imports from outside the workspace is asked about once, after the
    // trust and add-directory dialogs; the answer is kept in the project's entry, which the
    // context below reads (ADR 0043, fixtures/context/external-imports-dialog-120x40.json). An
    // answer that cannot be kept leaves the imports out and is asked again at the next launch.
    let imports = instructions::imports_to_approve(&workspace);
    if !imports.is_empty() {
        match ask(console, &Dialog::ExternalImports(&imports))? {
            Answer::Approve(approved) => {
                let _ = instructions::record_imports_answer(&workspace, approved);
            }
            Answer::Proceed => {}
            Answer::Mcp(_) => unreachable!("the project MCP dialog is asked apart"),
            Answer::End(ending) | Answer::Erase(ending) => return Ok(ending),
        }
    }
    let mut permissions = permission::Launch {
        directories: Vec::new(),
        ..launch.permissions
    };
    let ask_is_off = permissions.settle_proactivity(|name| std::env::var(name).ok());
    view::set_max_prose_width(settings::max_prose_width(&workspace));
    super::hidden::set_shown(super::hidden::from_env());
    let user_file = settings::user_settings_file();
    let (settings, consent) = settings::tool_settings(&workspace, user_file.as_deref());
    let sources: Vec<_> = settings
        .sources
        .iter()
        .map(|(source, s)| (*source, s))
        .collect();
    let bypass_blocked = match confirm_bypass(&mut permissions, &sources, consent, || {
        ask(console, &Dialog::Bypass)
    })? {
        Ok(blocked) => blocked,
        Err(ending) => return Ok(ending),
    };
    // The account comes before the sign-in: nobody is at a background Session to be asked later
    // about another one.
    chat.go_on_with(&accounts);
    // A launch logs in to every Provider with a credential, sending no request (ADR 0021).
    let failures = chat.login_all();
    let opened = launch.opened.expect("refusal handled after trust");
    let picked = opened.is_none();
    // A background copy's picker copies what it picks into the copy's id.
    let copy = match &launch.reopen {
        cli::Reopen::Fork {
            source,
            id: Some(id),
        } => match source.as_ref() {
            cli::Reopen::Resume(value) => Some((value.trim(), id.as_str())),
            _ => None,
        },
        _ => None,
    };
    // A background Session that waits for a person before its shell opens is listed meanwhile.
    let mut waiting = None;
    let opened = match opened {
        Some(opened) => opened,
        None => {
            if let (Some(hosted), Some((_, id))) = (&hosted, copy) {
                waiting = hosted.waiting(id, &workspace, false);
            }
            let store = sessions::shell_store(&workspace);
            let query = copy.map(|(value, _)| value);
            let saved = resume::pick(
                console,
                &workspace,
                &launch.models,
                &chat,
                store.as_ref(),
                query,
            )?;
            let (Some(store), Some(saved)) = (store, saved) else {
                return Ok(quit(1));
            };
            let selected = match copy {
                Some((_, id)) => sessions::fork_selected(&store, &saved, id),
                None => sessions::open_selected(&store, saved),
            };
            match selected {
                Ok(opened) => opened,
                Err(refusal) => {
                    cli::report(refusal);
                    return Ok(quit(1));
                }
            }
        }
    };
    plugins::seeds::register(&workspace);
    let loaded = plugins::load(&workspace, &launch.plugin_dirs, true);
    let skills = launch.slash_commands.then(|| {
        Skills::start(
            workspace.clone(),
            profile::data_dir(),
            launch.plugin_dirs,
            loaded.commands(),
            console.waker(),
        )
    });
    let catalog = skills
        .as_ref()
        .map(|skills| skills.catalog.clone())
        .unwrap_or_default();
    let save: Save = Box::new(move |edit| {
        let file = settings::user_settings_file().ok_or("No user settings folder.")?;
        edit.save(&file)
            .map_err(|error| unsaved(&error, Some(&file), home.as_deref()))
    });
    // The engine assembles the Session once the Workspace is open and trusted: its Policy and
    // Places, Actions, hooks and agents, and the instruction files and the rest of the context,
    // which go with every prompt's request (ADR 0026, ADR 0044). The environment names the
    // working directories the Actions judge against: the settings' and the accepted `--add-dir`
    // folders (read-outside-prompt-120x40.json, cases[1]). The hooks of the project's and the
    // local settings belong to a trusted Workspace only (ADR 0052). The settings are read as
    // they are now. Its tool servers start later, once the screen is open. It holds the Chat the
    // launch signed in on, with the Model or Combo it selects there from `--model`,
    // `ANTHROPIC_MODEL`, the last recorded prompt's available route or the settings files.
    // Drop the shell's Actions first for an orderly EOF. A detached Turn may still
    // hold the client on an error return or while blocked in a server call.
    let _shutdown;
    let (mut models, pin) =
        model_options(launch.models.option, launch.models.environment, &workspace);
    Conversation::resolve_saved_alias(&chat, &mut models);
    let (sources, web_search) = assembly_files::Disk.read(&workspace);
    let environment = |name: &str| std::env::var(name).ok();
    let launch_agents = launch.agents;
    // The same files as the assembly reads, from the folders of the Workspace trusted above alone.
    let agent_files: conversation::AgentFiles = {
        let (workspace, plugins) = (workspace.clone(), loaded.agents());
        let definitions = launch_agents.definitions.clone();
        let files = assembly_files::TrustedAgents::of(&workspace);
        Box::new(move || {
            let (plugins, definitions) = (plugins.clone(), definitions.clone());
            assembly::agents(&files, &workspace, plugins, definitions)
        })
    };
    let inputs = assembly::Inputs {
        turns: conversation::TURNS,
        entrypoint: Entrypoint::Shell,
        workspace: workspace.clone(),
        added: added.clone(),
        approved: added.clone(),
        sources,
        workflows: settings::workflow_settings(&workspace),
        command_diffs: settings::command_diffs(&workspace),
        trusted: true,
        project_values: ProjectValues::default(),
        web_search,
        permissions: permissions.clone(),
        reopen: &launch.reopen,
        saved_mode: opened.reopened.saved_mode,
        system: launch.system,
        plugins: &loaded,
        agent_turns: None,
        agents: launch_agents,
        subagent_defaults: settings::subagent_defaults(&workspace),
        discard_outputs: false,
        skills: skills.as_ref().map(|skills| assembly::Skills {
            catalog: skills.catalog.clone(),
            expand: commands::expand_skill,
            find: commands::beside,
        }),
        environment: &environment,
        tool_servers: assembly::ServerInputs {
            start: assembly::Start::Background,
            strict: launch.strict_mcp_config,
            disabled: Vec::new(),
        },
        provider_access: assembly::Selecting {
            chat,
            sources: models,
            family: launch.models.family.clone(),
            route: opened.reopened.route.clone(),
            combos: &combos::resolve,
            public: public(),
        },
        journal: None,
    };
    let effects: Box<dyn Effects + Send> = Box::new(tools::Local::new(environment, false));
    let mut server_files = assembly_files::Servers::new(Vec::new(), &loaded);
    // A trusted Workspace withholds nothing; reading a plugin's servers can give notices, and so
    // can the agent types' observers.
    let (assembled, notices) = assembly::open(
        inputs,
        ClientCapabilities::all(),
        effects,
        &mut assembly_files::Disk.ports(&mut server_files),
    )
    .map_err(|failure| io::Error::other(super::boot::NotOpened(failure.message)))?;
    mcp_notices.extend(notices.into_iter().filter_map(|notice| match notice {
        assembly::Notice::ToolServer(message) | assembly::Notice::Observer(message) => {
            Some(message)
        }
        _ => None,
    }));
    let mut chat = assembled.chat;
    // The @ list and the Agent tool use the same files, read at launch and again for each prompt.
    let agents = assembled
        .actions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .agents
        .file_agents()
        .to_vec();
    chat.set_session_id(&opened.id);
    chat.set_context(assembled.context);
    let selected = assembled.selection.expect("the shell's access selects");
    let fallback = if launch.fallback.is_some()
        && (chat.is_combo()
            || chat
                .active()
                .is_some_and(|model| model.provider == OpenCode::ID))
    {
        Err(selection::FALLBACK_ROUTE.to_owned())
    } else if chat.active().is_none() {
        // The shell opens without a Model (ADR 0020); each Turn uses the fallback only on its own
        // Provider, so none needs consent.
        (launch.fallback.as_deref())
            .map(|selector| chat.resolve(selector))
            .transpose()
            .map_err(|why| selection::unresolved(&why))
    } else {
        print::fallback(&chat, launch.fallback.as_deref())
    };
    let fallback = match fallback {
        Ok(fallback) => fallback,
        Err(message) => {
            let message = printable::line(message);
            terminal::write(&format!("\x1b[H\x1b[J{message}\r\n"))?;
            return Ok(quit(1));
        }
    };
    // The level the agent view's `--effort` names, or a shell handed over, for the Model the
    // Session starts with (agent-view-options-120x40.json, `effort`;
    // slash-background-state-120x40.json, `effort`); a Model without it keeps its own.
    if let Some(level) = hosted.as_ref().and_then(|hosted| hosted.effort.as_deref()) {
        if let Some(model) = chat.active() {
            let _ = launch
                .models
                .effort
                .select(&model.provider, &model.id, level);
        }
    }
    let tool_servers = assembled.tool_servers;
    let startup_actions = assembled.actions.clone();
    let judgement = startup_actions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .judgement();
    let mut conversation = conversation(
        Conversation::with_turns(chat, pin, save, assembled.turns),
        selected,
    )
    .with_fallback(fallback)
    .with_effort(launch.models.effort)
    .with_reduced_motion(settings::reduced_motion(&workspace))
    .with_announcement(&settings::company_announcements(&workspace))
    .with_powerup_banner(offer == Some(powerup::Offer::Banner))
    .with_tmux(|name| std::env::var(name).ok())
    .with_actions(assembled.actions, rule_saver(judgement.clone()))
    .with_attach(Box::new(files::attachments))
    .with_agent_files(agent_files)
    .with_files(Box::new(SettingsFiles(workspace.clone())));
    conversation.hosted = hosted.is_some();
    if conversation.hosted {
        conversation.draw_as_background_session();
    }
    conversation.job = hosted.as_ref().map(|hosted| hosted.job.clone());
    conversation.relaunch = launch.relaunch;
    {
        let mut judged = judged(&judgement);
        let folders = judged.places.additional().iter();
        conversation.settings_folders = (folders.filter(|folder| !added.contains(folder)))
            .cloned()
            .collect();
        conversation.launch_rules = judged.policy.given_by(Source::CliArg);
        if let Some(carried) = &carried {
            for (kind, rule) in &carried.rules {
                judged.policy.add(*kind, rule.clone(), Source::Session);
            }
            for (kind, rule) in &carried.dropped {
                judged.policy.remove(*kind, rule, Source::CliArg);
            }
        }
    }
    // A Session a shell handed over answers the Turn that shell left unanswered.
    let mut opened = opened;
    let mut unanswered = None;
    let record = hosted.as_ref().and_then(|hosted| {
        let profile = daemon::Profile::current()?;
        daemon::job(&profile, &hosted.job)
    });
    if let Some(record) = &record {
        conversation.found_job(&opened.id, record);
    }
    let launched_into = launch.worktree.clone();
    if let Some(worktree) = launch.worktree {
        startup_actions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .started_in_worktree(worktree);
    }
    // A background Session's file tools leave the shared checkout alone until it works in a
    // worktree, unless a shell handed it over (F12 R54).
    if let Some(hosted) = &hosted {
        let mut actions = startup_actions
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let required = !handed && settings::bg_isolation(&workspace);
        let named = (record.as_ref())
            .and_then(|record| record["worktreePath"].as_str())
            .map(std::path::Path::new);
        let session = conversation.job_session().to_owned();
        actions.run_in_background((hosted.job.clone(), session), required, named);
    }
    if handed && hosted.as_ref().is_some_and(|hosted| hosted.reply) {
        unanswered = opened.reopened.take_unanswered_turn();
        if unanswered.is_some() {
            opened.recorder.resume_unanswered();
        }
    }
    if let Some(mut carried) = carried {
        // Used once: the Session keeps its own tasks and conversation from now on.
        let tasks = std::mem::take(&mut carried.tasks);
        if !tasks.is_empty() {
            // One that cannot be saved is the Session's while it runs.
            let _ = opened.recorder.keep_tasks(&tasks);
            opened.reopened.tasks = tasks;
        }
        let words = carried.words.take();
        if let (Some((_, context)), Some(words)) = (&mut unanswered, words) {
            context.push(Message::System(left_behind::go_on(&words)));
        }
        // A first start copies the shell's conversation, which holds none of these notices.
        let history: &[Message] = match &launch.reopen {
            cli::Reopen::Fork { .. } => &[],
            _ => &opened.reopened.history,
        };
        conversation.take_along(carried, history);
    }
    conversation.preferences = settings::transcript::load(&workspace);
    conversation
        .background_agents(|| Box::new(tools::Local::new(|name| std::env::var(name).ok(), false)));
    // Their progress summaries take their descriptions' place in the footer (F12 R22).
    conversation.summarize_agents(crate::application::tools::agent::Summaries::in_shell(
        |name| std::env::var(name).ok(),
    ));
    // A workflow's agents, at most a limit of a run's at once, those of the same prompt prefix
    // waiting for the first one's reply (F12 R66), as print mode runs them.
    let processors = std::thread::available_parallelism().map_or(1, usize::from);
    let limit = workflow::agents::limit(
        processors,
        std::env::var("RYUZI_WORKFLOW_MAX_CONCURRENT_AGENTS")
            .ok()
            .as_deref(),
    );
    let hold = workflow::stagger::hold(
        std::env::var("RYUZI_WORKFLOW_PREFIX_STAGGER_MS")
            .ok()
            .as_deref(),
    );
    conversation.workflow_agents(
        || Box::new(tools::Local::new(|name| std::env::var(name).ok(), false)),
        limit,
        hold,
    );
    if let Some(data) = profile::data_dir() {
        let hooks = ToolHooks::new(assembled.hooks, data, workspace.clone(), &opened.id);
        conversation.hooks = Some(hooks.following(judgement.clone()));
    }
    conversation.memory = memory::Memory::new(&workspace, assembled.instructions);
    let goes_on = conversation.goes_on_with(&accounts, &opened.reopened);
    let transfer = conversation.transfer_target(&opened.reopened);
    if let Some(provider) = transfer.filter(|_| !goes_on) {
        if let Some(hosted) = &hosted {
            // One registration per process: the earlier one goes before this one is written.
            drop(waiting.take());
            waiting = hosted.waiting(&opened.id, &workspace, true);
        }
        match ask(console, &Dialog::Transfer(provider))? {
            Answer::Proceed => {}
            Answer::Erase(ending) | Answer::End(ending) => return Ok(ending),
            Answer::Approve(_) | Answer::Mcp(_) => {
                unreachable!("transfer requires an explicit choice")
            }
        }
    }
    // -w names the worktree before the one the Session was in.
    let notice = match launched_into {
        Some(_) => None,
        None => conversation.back_to_worktree(&mut opened, &workspace),
    };
    let shown = conversation.place(shown_folder(
        &conversation
            .moved_folder()
            .unwrap_or_else(|| workspace.clone()),
    ));
    conversation.set_classic(renderer == Renderer::Classic);
    let mut transcript = conversation.open_launch(opened.recorder, &opened.reopened);
    transcript.extend(notice);
    conversation.take_over_wake_up(&opened.reopened.history, &mut transcript);
    transcript.extend(mcp_notices.into_iter().map(Entry::Notice));
    if handed {
        conversation.keep_copy(&mut transcript);
    }
    // The servers saved in the user scope and the local scope start with no dialog once the
    // Workspace is trusted (fixtures/protocols/ms-user-120x40.json, ms-local-120x40.json and
    // ms-untrusted-user-yes-120x40.json); with --strict-mcp-config only the command line's do.
    // The scopes stand before the command line's servers, one declaration per name, as in
    // Client::start.
    let saved = if launch.strict_mcp_config {
        peers::Saved::default()
    } else {
        peers::saved(&workspace)
    };
    // Beside the shell, which shows nothing of it.
    cleanup::start(&workspace, |line| debug::log(Level::Debug, line));
    // They start in the background through the Session, which gives the startup to poll.
    let servers =
        mcp::Startup::shell_servers(saved.user, project_servers, saved.local, launch.servers);
    let servers = server_files.background(servers);
    let has_mcp = !servers.is_empty();
    if let Some((startup, shutdown)) = tool_servers.begin(servers) {
        _shutdown = shutdown;
        assembly::servers_starting(
            &mut startup_actions
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
            startup.remote_names(),
        );
        conversation.mcp_state = profile::state_file();
        conversation.mcp_startup = Some((startup, opened.reopened.records));
    }
    transcript.extend(
        failures
            .into_iter()
            .map(|failure| Entry::Notice(conversation::login_failed(failure))),
    );
    let paths = SessionFiles(judgement);
    let mut composer = Composer::new(catalog, Some(Box::new(paths))).with_agents(agents);
    if bypass_blocked {
        composer.bypass_disabled();
    }
    if ask_is_off {
        composer.ask_unavailable();
    }
    composer.set_mcp_configured(has_mcp);
    if cli::background::view_off(&workspace, None).is_some() {
        composer.withdraw_background();
        conversation.turn_off_agent_view();
    } else if conversation.hosted {
        composer.offer_stop();
    }
    let workflows = startup_actions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .orchestration()
        .on;
    if !workflows {
        composer.withdraw_workflows();
    }
    composer.set_renderer(renderer);
    composer.set_terminal_setup(terminal_setup::description_here());
    let editor = settings::editor_settings(&workspace);
    composer.emoji_disabled = editor.emoji_disabled;
    if editor.vim {
        composer.set_vim(&editor.insert_remaps);
    }
    if let Some(text) = &launch.prefill {
        composer.prefill(text, Instant::now());
    }
    let busy = initial_prompt.is_some() || unanswered.is_some();
    drop(waiting);
    let registration = match hosted {
        Some(hosted) => {
            let name = hosted.name();
            daemon::Registration::start(&hosted.job, &opened.id, &workspace, &name, busy, inbox)
        }
        None => daemon::Registration::interactive(&opened.id, &workspace, busy, inbox),
    };
    let mut shell = Shell {
        first_composer: true,
        announcement_layout: None,
        held_layout: None,
        detailed_rows: 0,
        session_data: profile::data_dir(),
        plugin_hooks: plugins::hooks(&loaded),
        plugin_failures: loaded.failures.into(),
        shown,
        composer,
        skills,
        conversation,
        export: None,
        cancellation: Default::default(),
        housekeeping: Some(housekeeping(&workspace)),
        queue: Default::default(),
        workspace,
        trusted: true,
        launched_into,
        session: opened.id,
        permissions,
        approved: added,
        resume_flags: launch.resume_flags,
        transcript,
        info: (!left_out.is_empty()).then(|| view::started_without(&left_out)),
        scroll: 0,
        anchor: None,
        panel_scroll: 0,
        read_size: None,
        list_start: None,
        pointer: Default::default(),
        boot,
        status: None,
        status_line: None,
        status_files: None,
        reader: reader::Settings::read(launch.screen_reader, |name| std::env::var(name).ok())
            .map(Reader::new),
        caret: reader::Caret::read(|name| std::env::var(name).ok()),
        subagent_line: None,
        images: Default::default(),
        spelling: super::spelling::Spelling::new(&Default::default()),
        registration,
        selection: Default::default(),
        links: super::reply_links::Links::default(),
        expanded: Default::default(),
        drawn_message: None,
        draft_press: None,
        right_press: None,
        clipboard_text: clipboard::text,
        see_worktree: crate::adapters::output::git::worktree::leaving::see,
        workflow_warnings: Vec::new(),
        diff: None,
        side: diff_panel::side::Side::new(None),
    };
    shell.side.reopened(shell.conversation.journal_path());
    if shell.reader.is_some() {
        shell.conversation.read_flat();
    }
    // The other Sessions of this machine, and what this Session's inbox brings from them.
    let (peers, inbox) = match &shell.registration {
        Some(registration) => (
            registration.peers(),
            registration.inbox().map(|inbox| (**inbox).clone()),
        ),
        None => Default::default(),
    };
    shell
        .conversation
        .join_peers(peers, inbox, console.waker(), &shell.workspace);
    if let Some(pending) = unanswered {
        shell
            .conversation
            .answer_unanswered(pending, Instant::now(), &mut shell.transcript);
    }
    shell.run(console, renderer, picked, initial_prompt)
}

/// The Model options of a launch in `workspace`: `--model` and `ANTHROPIC_MODEL`, the `model`
/// setting of its settings files, and the project settings file whose `model` setting decides.
fn model_options(
    option: Option<String>,
    environment: Option<String>,
    workspace: &Path,
) -> (ModelSources, Option<Pin>) {
    let settings = settings::model_settings(workspace);
    let pin = pin(&settings);
    let sources = ModelSources {
        option,
        environment,
        settings,
    };
    (sources, pin)
}

/// The public Provider a launch's Model or Combo target may name: OpenCode Free.
fn public() -> Arc<dyn Provider> {
    Arc::new(OpenCode)
}

/// The conversation at launch over `chat`, in which the engine's selection (`assembly::select`)
/// `selected` the Model or Combo the launch's options name, by the one resolver (ADR 0036). When
/// the project settings file named it, the notice under the header says so
/// (fixtures/terminal/model-origin-display.json); the comparator shows none for `--model` or
/// `ANTHROPIC_MODEL` (fixtures/selection/env-model-120x40.json). A source that names no Model
/// leaves it unset, and the shell still opens: a prompt is refused with why (ADR 0036).
fn conversation(mut conversation: Conversation, selected: Selection) -> Conversation {
    conversation.footer = super::footer::Footer::load();
    let error = selected.refusal.map(|refusal| match refusal {
        Refusal::Combo(message) => message,
        Refusal::Model(refused) => selection::refused(&refused),
    });
    // The level decides which colours are drawn: the terminal writer must not drop them all
    // under NO_COLOR, which FORCE_COLOR overrides and the diff rows ignore.
    crossterm::style::force_color_output(true);
    let conversation = conversation
        .with_launch_error(error)
        .with_model_sources(selected.sources)
        .with_theme(
            Theme::from_environment(settings::user_theme())
                .with_syntax_setting(settings::user_syntax_highlighting_disabled())
                .with_customs(theme::read_customs()),
        );
    match selected.origin {
        Some(Origin::ProjectSettings) => conversation.with_origin(&project_file("settings.json")),
        _ => conversation,
    }
}

/// The conversation at launch over `chat`, with the Model `sources` name selected in the empty
/// Session as the shell's Session assembly selects it, `route` the last recorded prompt's.
#[cfg(test)]
pub(super) fn launched(
    mut chat: Chat,
    sources: ModelSources,
    pin: Option<Pin>,
    route: Option<&str>,
    save: Save,
) -> Conversation {
    let mut sources = sources;
    Conversation::resolve_saved_alias(&chat, &mut sources);
    let selected = assembly::select(&mut chat, sources, None, route, &combos::resolve, &public());
    conversation(Conversation::new(chat, pin, save), selected)
}

/// Why the `model` user setting was not saved to `file`: the file as the shell shows it, and that
/// it is not a JSON object or cannot be written, in the words of the comparator's message (static
/// reading of its bundle, not compared).
pub(super) fn unsaved(error: &io::Error, file: Option<&Path>, home: Option<&Path>) -> String {
    let file = file
        .map(|file| view::shown_workspace(file, home))
        .unwrap_or_else(|| "settings.json".into());
    match error.kind() {
        io::ErrorKind::InvalidData => format!("{file} isn't valid JSON"),
        _ => format!("{file} can't be written ({error})"),
    }
}

/// The local or project settings file whose `model` setting decides over the lower files, and
/// that setting.
fn pin(settings: &[Option<String>; 3]) -> Option<Pin> {
    let names = ["settings.local.json", "settings.json"];
    let (name, model) = names
        .into_iter()
        .zip(settings)
        .find_map(|(name, model)| Some((name, model.clone()?)))?;
    Some(Pin {
        file: project_file(name),
        model,
    })
}

/// A file of the project settings directory as the shell names it, with the platform's separator.
fn project_file(name: &str) -> String {
    format!(".ryuzi{MAIN_SEPARATOR}{name}")
}

/// The files of the folder the Session works in, which EnterWorktree and ExitWorktree move
/// (fixtures/background/worktree-shell-120x40.json, mention-list).
#[derive(Debug)]
struct SessionFiles(SharedJudgement);

impl Paths for SessionFiles {
    fn folder(&self) -> PathBuf {
        let judged = judged(&self.0);
        judged.places.root().map(PathBuf::from).unwrap_or_default()
    }

    fn top_level(&self) -> Vec<String> {
        WorkspaceFiles(self.folder()).top_level()
    }

    fn index(&self) -> mention::Index {
        WorkspaceFiles(self.folder()).index()
    }
}

/// The Workspace's files, as the @ list offers them, with the files Ryuzi reads its commands
/// and agents from.
#[derive(Debug)]
pub(super) struct WorkspaceFiles(pub(super) PathBuf);

impl Paths for WorkspaceFiles {
    fn top_level(&self) -> Vec<String> {
        files::top_level(&self.0)
    }

    fn index(&self) -> mention::Index {
        let mut config = commands::files(&self.0);
        config.extend(agents::files(&self.0));
        files::index(&self.0, &config)
    }
}

/// Uses the environment's `key`, if any, in `chat` when the user approves it. `Some` ends the
/// shell.
fn use_key(
    console: &mut Console,
    chat: &mut Chat,
    key: Option<EnvironmentKey>,
) -> io::Result<Option<Ending>> {
    let Some(key) = key else {
        return Ok(None);
    };
    match approved(console, &key)? {
        Ok(true) => chat.use_environment(key.provider, key.variable, key.credential),
        Ok(false) => {}
        Err(ending) => return Ok(Some(ending)),
    }
    Ok(None)
}

/// Whether the environment's `key` is used: the answer given before for the same key, or else the
/// user's answer to the dialog that asks, kept by the key's fingerprint and never the key
/// (fixtures/access/api-key-approval-relaunch-120x40.json, ADR 0010). Where no fingerprint can
/// be made, the dialog asks at every launch. `Err` ends the shell.
fn approved(console: &mut Console, key: &EnvironmentKey) -> io::Result<Result<bool, Ending>> {
    approved_with(console, key, ask)
}

/// As `approved`, with the dialog drawn by `ask`, as the first-run screens draw it below their
/// welcome rows.
pub(super) fn approved_with(
    console: &mut Console,
    key: &EnvironmentKey,
    ask: impl FnOnce(&mut Console, &Dialog) -> io::Result<Answer>,
) -> io::Result<Result<bool, Ending>> {
    let print = if key.provider == "openai" {
        credentials::fingerprint(&format!("openai\0{}", key.credential.secret().trim()))
    } else {
        credentials::fingerprint(key.credential.secret())
    };
    if let Some(answer) = print.as_deref().and_then(profile::key_response) {
        return Ok(Ok(answer));
    }
    let trimmed = key.credential.secret().trim();
    let count = trimmed.chars().count();
    let visible = if key.provider == "openai" { 4 } else { 20 };
    let tail: String = if count <= visible {
        "…".into()
    } else {
        trimmed.chars().skip(count - visible).collect()
    };
    let dialog = Dialog::ApiKey {
        variable: key.variable,
        tail: &tail,
    };
    let approved = match ask(console, &dialog)? {
        Answer::Approve(approved) => approved,
        Answer::Proceed => false,
        Answer::Mcp(_) => unreachable!("the project MCP dialog is asked apart"),
        Answer::End(ending) | Answer::Erase(ending) => return Ok(Err(ending)),
    };
    if let Some(print) = print {
        // An answer that cannot be kept is asked again at the next launch.
        let _ = profile::record_key_response(&print, approved);
    }
    Ok(Ok(approved))
}

/// The folder the header shows.
pub(super) fn shown_folder(folder: &Path) -> String {
    if hides_path(&std::env::var("RYUZI_HIDE_CWD").unwrap_or_default()) {
        return String::new();
    }
    view::shown_workspace(folder, profile::home_dir().as_deref())
}

/// Whether `RYUZI_HIDE_CWD` hides the header's path. The reference reads CLAUDE_CODE_HIDE_CWD as
/// a boolean after JavaScript's trim, which removes U+FEFF and keeps U+0085 (ADR 0004,
/// header-hidden-path-120x40.json).
fn hides_path(value: &str) -> bool {
    crate::adapters::input::variable::spelled(javascript::trim(value)) == Some(true)
}

#[test]
fn the_header_path_reads_the_shared_table_after_javascripts_trim() {
    for &(value, expected) in crate::adapters::input::variable::CASES {
        let Some(value) = value else { continue };
        // JavaScript's trim keeps U+0085 and removes U+FEFF; Rust's does the opposite.
        let expected = match value {
            "\u{85}1" => false,
            "1\u{feff}" => true,
            _ => expected == Some(true),
        };
        assert_eq!(hides_path(value), expected, "{value:?}");
    }
}
