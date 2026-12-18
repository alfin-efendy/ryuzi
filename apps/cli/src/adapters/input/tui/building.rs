//! Session building: the shell's Actions and permissions, the launch dialogs before the
//! composer opens, and the conversation, hooks and tool servers of the Session.

use std::io;
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::sync::{Arc, Mutex};

use super::composer::{Composer, Paths};
use super::conversation::{self, Conversation, Pin, Save, SaveRule, SharedActions};
use super::dialogs::{ask, fix_prompt, Answer, Dialog};
use super::shell::Shell;
use super::skills::Skills;
use super::terminal::Console;
use super::tool_hooks::ToolHooks;
use super::view::{self, Entry};
use super::{
    memory, permissions, quit, resume, terminal, Boot, Ending, EnvironmentKey, Launched, Models,
};
use crate::adapters::input::session::{self as sessions, Opener};
use crate::adapters::input::{cli, selection};
use crate::adapters::output::{
    agents, commands, credentials, files, git_ignore, hooks, instructions, mcp, peers, plugins,
    profile, settings, tools,
};
use crate::application::chat::Chat;
use crate::application::model::{ModelSources, Origin};
use crate::application::policy::{self, NotSaved};
use crate::application::tools::bash::Timeouts;
use crate::application::tools::web_search::Service;
use crate::application::tools::{Actions, Effects};
use crate::application::workspace::{Opening, Profile};
use crate::domain::agent;
use crate::domain::context::SystemOptions;
use crate::domain::journal::SavedMode;
use crate::domain::mention;
use crate::domain::permission::{self, Kind, Mode, Places, Policy, Rule, Source};
use crate::domain::renderer::Renderer;
use crate::domain::workspace::Decision;

/// The shell's Actions in `workspace`: the rules of the user, project and local settings files of
/// the open (trusted) Workspace, judged against it, the folders the settings files and the
/// accepted `--add-dir` folders add, and the home directory, with Git Bash and the local files.
/// The shell uses print mode's precedence for `--permission-mode` and the settings'
/// `defaultMode` (fixtures/settings/permission-default-mode-and-bypass-120x40.json).
pub(super) fn shell_permissions(
    workspace: &Path,
    launch: &permission::Launch,
    approved: &[PathBuf],
    saved: Option<SavedMode>,
    opening: ModeOpening<'_>,
) -> (Policy, Places, Service) {
    let (settings, _) =
        settings::tool_settings(workspace, settings::user_settings_file().as_deref());
    let sources: Vec<_> = settings
        .sources
        .iter()
        .map(|(source, settings)| (*source, settings))
        .collect();
    let mut places = Places::of_launch(
        workspace.to_path_buf(),
        profile::home_dir(),
        launch,
        &sources,
        true,
        Path::is_dir,
    );
    // The launch already checked these paths before asking about them.
    for folder in approved {
        places.add(folder.clone());
    }
    let policy = shell_policy(launch, &sources, saved, opening);
    (policy, places, settings.web_search)
}

pub(super) fn shell_policy(
    launch: &permission::Launch,
    sources: &[(Source, &permission::SourceSettings)],
    saved: Option<SavedMode>,
    opening: ModeOpening<'_>,
) -> Policy {
    let mut policy = Policy::new(launch, sources, true);
    policy.mode = resumed_mode(policy.mode, saved, launch, opening);
    // A picker re-reads settings. It cannot grant consent or override a new disable.
    policy.bypass_available = launch.bypass_confirmed
        && (launch.skip || launch.allow_skip || policy.mode == Mode::BypassPermissions)
        && !launch.bypass_disabled(sources);
    if policy.mode == Mode::BypassPermissions && !policy.bypass_available {
        policy.mode = Mode::Default;
    }
    policy
}

#[derive(Clone, Copy)]
pub(super) enum ModeOpening<'a> {
    Launch(Opener, &'a cli::Reopen),
    Picker,
}

pub(super) fn resumed_mode(
    start: Mode,
    saved: Option<SavedMode>,
    launch: &permission::Launch,
    opening: ModeOpening<'_>,
) -> Mode {
    use cli::Reopen::{Continue, Fork, Resume};
    use Mode::{AcceptEdits, BypassPermissions, Default, DontAsk, Plan};
    use ModeOpening::{Launch, Picker};
    if launch.skip || start == BypassPermissions {
        return start;
    }
    // MEASURED-5 and MEASURED-6. Only a direct resume also overrides dontAsk.
    if saved == Some(SavedMode::QuestionSwitch) {
        return match opening {
            _ if launch.mode.is_some() => start,
            Launch(Opener::Shell, Resume(id))
                if sessions::is_uuid(id) && matches!(start, Default | DontAsk) =>
            {
                AcceptEdits
            }
            Launch(Opener::Shell, Continue) if start == Default => AcceptEdits,
            Launch(Opener::Shell, Fork { source, id: None }) if start == Default => {
                match source.as_ref() {
                    Resume(id) if sessions::is_uuid(id) => AcceptEdits,
                    Continue => AcceptEdits,
                    _ => start,
                }
            }
            _ => start,
        };
    }
    let Some(SavedMode::PromptOrKey(mode @ (Plan | AcceptEdits))) = saved else {
        return start;
    };
    // MEASURED-1 through MEASURED-4. The in-shell picker can override an option.
    match opening {
        Picker if mode == Plan => Plan,
        _ if launch.mode.is_some() => start,
        Launch(Opener::Shell, Resume(id)) if sessions::is_uuid(id) => {
            if start == DontAsk && mode == Plan {
                start
            } else {
                mode
            }
        }
        Launch(Opener::Shell, Continue) if start != DontAsk => mode,
        Launch(Opener::Shell, Fork { source, id: None }) if mode == AcceptEdits => {
            match source.as_ref() {
                Resume(id) if sessions::is_uuid(id) && matches!(start, Default | Plan) => {
                    AcceptEdits
                }
                Continue if start == Default => AcceptEdits,
                _ => start,
            }
        }
        _ => start,
    }
}

pub(super) fn shell_actions(
    workspace: &Path,
    launch: &permission::Launch,
    approved: &[PathBuf],
    reopen: &cli::Reopen,
    saved: Option<SavedMode>,
    skills: Option<&Skills>,
) -> SharedActions {
    let (policy, places, web_search) = shell_permissions(
        workspace,
        launch,
        approved,
        saved,
        ModeOpening::Launch(Opener::Shell, reopen),
    );
    let effects: Box<dyn Effects + Send> =
        Box::new(tools::Local::new(|name| std::env::var(name).ok(), false));
    let timeouts = Timeouts::from_env(|name| std::env::var(name).ok());
    let mut actions = Actions::new(policy, places, effects)
        .with_tool_search(|name| std::env::var(name).ok())
        .with_web_search(web_search)
        .with_timeouts(timeouts);
    if let Some(skills) = skills {
        actions = actions.with_skills(
            skills.catalog.clone(),
            commands::expand_skill,
            commands::beside,
        );
    }
    Arc::new(Mutex::new(actions.interactive()))
}

/// Only the user's own file records consent. Even a disabled --allow launch asks,
/// but the disable still takes precedence when building the Session policy.
pub(super) fn confirm_bypass(
    launch: &mut permission::Launch,
    sources: &[(Source, &permission::SourceSettings)],
    consent: settings::BypassConsent<'_>,
    ask: impl FnOnce() -> io::Result<Answer>,
) -> io::Result<Result<bool, Ending>> {
    let requested = launch.requests_bypass(sources);
    let blocked = requested && launch.bypass_disabled(sources);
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

/// Saves a prompt's lasting rule in `workspace`'s local settings file and lists that file in the
/// global git ignore file, as the comparator does for its own
/// (fixtures/authorization/bash-repeat-approval-120x40.json).
pub(super) fn rule_saver(workspace: &Path) -> SaveRule {
    let workspace = workspace.to_path_buf();
    Box::new(move |rule: &Rule| {
        if settings::add_local_allow_rule(&workspace, rule).is_ok() {
            let _ = git_ignore::ignore_local_settings();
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
    let home = profile::home_dir();
    let mut initial_prompt = None;
    let mut mcp_notices = Vec::new();
    let mut project_servers: Vec<(String, mcp::StdioConfig)> = Vec::new();
    let mut mcp_checked = false;
    loop {
        let decision = opening.next_decision();
        // The environment's key is asked about once the Workspace is trusted and before the
        // settings dialog, as the comparator asks (evidence e589b20d-e9ad-4c97-970f-7129ef15f93b).
        if !matches!(decision, Some(Decision::Trust { .. })) {
            if let Err(reason) = &launch.opened {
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
                            for (name, config) in mcp::project_stdio_servers(entries) {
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
    for folder in requested_folders(&workspace, home.as_deref(), &launch.permissions) {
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
        terminal::write(&format!("{}\r\n", view::starting_without(&left_out)))?;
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
    // A launch logs in to every Provider with a credential, sending no request (ADR 0021).
    let failures = chat.login_all();
    let opened = launch.opened.expect("refusal handled after trust");
    let picked = opened.is_none();
    let opened = match opened {
        Some(opened) => opened,
        None => {
            let store = sessions::shell_store(&workspace);
            let saved = resume::pick(console, &workspace, &launch.models, &chat, store.as_ref())?;
            let (Some(store), Some(saved)) = (store, saved) else {
                return Ok(quit(1));
            };
            match sessions::open_selected(&store, saved) {
                Ok(opened) => opened,
                Err(refusal) => {
                    cli::report(refusal);
                    return Ok(quit(1));
                }
            }
        }
    };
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
    // The user's, the project's and the plugins' agents are read once too, for the @ list.
    let mut user_agents = agents::user();
    user_agents.extend(loaded.agents());
    let agents = agent::merged(user_agents, agents::project(&workspace));
    let paths = WorkspaceFiles(workspace.clone());
    let shown = view::shown_workspace(&workspace, home.as_deref());
    let save: Save = Box::new(move |edit| {
        let file = settings::user_settings_file().ok_or("No user settings folder.")?;
        edit.save(&file)
            .map_err(|error| unsaved(&error, Some(&file), home.as_deref()))
    });
    // The instruction files and the rest of the context are read once the Workspace is open and
    // trusted, and go with every prompt's request (ADR 0026, ADR 0044). The environment names the
    // working directories the Actions judge against: the settings' and the accepted `--add-dir`
    // folders (read-outside-prompt-120x40.json, cases[1]).
    // Drop the shell's Actions first for an orderly EOF. A detached Turn may still
    // hold the client on an error return or while blocked in a server call.
    let _shutdown;
    let actions = shell_actions(
        &workspace,
        &permissions,
        &added,
        &launch.reopen,
        opened.reopened.saved_mode,
        skills.as_ref(),
    );
    let (additional, offers_bash) = actions
        .lock()
        .map(|shared| {
            let offers_bash = shared.offered().iter().any(|tool| tool.name == "Bash");
            (shared.places().additional().to_vec(), offers_bash)
        })
        .unwrap_or_default();
    let (context, attachments, sources) = instructions::session(
        "interactive",
        &workspace,
        &SystemOptions::default(),
        &[],
        &additional,
        offers_bash,
    );
    chat.set_session_id(&opened.id);
    if let Ok(mut shared) = actions.lock() {
        shared.enable_agents(&context, agents.clone(), None);
        if let Some(attachments) = attachments {
            shared.attach_with(Box::new(attachments));
        }
    }
    chat.set_context(context);
    let mentioned = workspace.clone();
    let mut conversation = conversation(
        chat,
        launch.models,
        &workspace,
        opened.reopened.route.as_deref(),
        save,
    )
    .with_actions(actions, rule_saver(&workspace))
    .with_attach(Box::new(move |prompt| {
        files::attachments(prompt, &mentioned)
    }))
    .with_files(Box::new(SettingsFiles(workspace.clone())));
    conversation
        .background_agents(|| Box::new(tools::Local::new(|name| std::env::var(name).ok(), false)));
    // The hooks are read here, after the trust dialog's answer: the project's and the
    // local settings' hooks belong to a trusted Workspace only (ADR 0052).
    if let Some(data) = profile::data_dir() {
        let commands = hooks::Commands::for_shell(&workspace, true, &loaded);
        conversation.hooks = Some(ToolHooks::new(
            commands,
            data,
            workspace.clone(),
            &opened.id,
        ));
    }
    conversation.memory = memory::Memory::new(&workspace, sources);
    if let Some(provider) = conversation.transfer_target(&opened.reopened) {
        match ask(console, &Dialog::Transfer(provider))? {
            Answer::Proceed => {}
            Answer::Erase(ending) | Answer::End(ending) => return Ok(ending),
            Answer::Approve(_) | Answer::Mcp(_) => {
                unreachable!("transfer requires an explicit choice")
            }
        }
    }
    let mut transcript = conversation.open_launch(opened.recorder, &opened.reopened);
    transcript.extend(mcp_notices.into_iter().map(Entry::Notice));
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
    let servers = mcp::Startup::servers(saved.user, project_servers, saved.local, launch.servers);
    let has_mcp = !servers.is_empty();
    if has_mcp {
        let (startup, shutdown) = mcp::Startup::begin(servers, &workspace);
        _shutdown = shutdown;
        conversation.mcp_state = profile::state_file();
        conversation.mcp_startup = Some((startup, opened.reopened.records));
    }
    transcript.extend(
        failures
            .into_iter()
            .map(|failure| Entry::Notice(conversation::login_failed(failure))),
    );
    let mut composer = Composer::new(catalog, Some(Box::new(paths))).with_agents(agents);
    if bypass_blocked {
        composer.bypass_disabled();
    }
    composer.set_mcp_configured(has_mcp);
    composer.set_renderer(renderer);
    let mut shell = Shell {
        first_composer: true,
        session_data: profile::data_dir(),
        plugin_hooks: plugins::hooks(&loaded),
        plugin_failures: loaded.failures.into(),
        shown,
        composer,
        skills,
        conversation,
        export: None,
        housekeeping: Some(housekeeping(&workspace)),
        queue: Default::default(),
        workspace,
        session: opened.id,
        permissions,
        approved: added,
        resume_flags: launch.resume_flags,
        transcript,
        info: (!left_out.is_empty()).then(|| view::started_without(&left_out)),
        scroll: 0,
        panel_scroll: 0,
        list_start: None,
        boot,
    };
    shell.run(console, renderer, picked, initial_prompt)
}

/// The conversation at launch, with the Model from `--model`, `ANTHROPIC_MODEL`, the
/// last recorded prompt's available route or the settings files of `workspace`.
fn conversation(
    chat: Chat,
    models: Models,
    workspace: &Path,
    route: Option<&str>,
    save: Save,
) -> Conversation {
    let settings = settings::model_settings(workspace);
    let pin = pin(&settings);
    let sources = ModelSources {
        option: models.option,
        environment: models.environment,
        settings,
    };
    launched(chat, sources, pin, route, save).with_effort(models.effort)
}

/// The conversation at launch: the Model `sources` name, selected in the empty Session by the one
/// resolver (ADR 0036). When the project settings file named it, the notice under the header says
/// so (fixtures/terminal/model-origin-display.json); the comparator shows none for `--model` or
/// `ANTHROPIC_MODEL` (fixtures/selection/env-model-120x40.json). A source that names no Model
/// leaves it unset, and the shell still opens: a prompt is refused with why (ADR 0036).
pub(super) fn launched(
    mut chat: Chat,
    sources: ModelSources,
    pin: Option<Pin>,
    route: Option<&str>,
    save: Save,
) -> Conversation {
    let mut sources = sources;
    Conversation::resolve_saved_alias(&chat, &mut sources);
    let mut picked = sources.pick_for(route);
    while let Some((id, origin)) = &picked {
        if id.starts_with("opencode-free::") {
            chat.register_public(std::sync::Arc::new(
                crate::adapters::output::opencode::OpenCode,
            ));
        }
        if *origin != Origin::Session || chat.recorded_available(id) {
            break;
        }
        picked = sources.pick();
    }
    let (origin, error) = match picked {
        None => (None, None),
        Some((selected, origin)) if selected.starts_with("combo::") => {
            let route = crate::adapters::input::combos::resolve(&selected[7..]).and_then(
                |(combo, keys)| {
                    if combo
                        .targets
                        .iter()
                        .any(|target| target.provider == "opencode-free")
                    {
                        chat.register_public(std::sync::Arc::new(
                            crate::adapters::output::opencode::OpenCode,
                        ));
                    }
                    chat.select_combo(combo, keys)
                },
            );
            match route {
                Ok(_) => (Some(origin), None),
                Err(message) => (None, Some(message)),
            }
        }
        Some((selected, origin)) => match chat.choose_headless(&selected) {
            Ok(_) => (Some(origin), None),
            Err(refused) => (None, Some(selection::refused(&refused))),
        },
    };
    let conversation = Conversation::new(chat, pin, save)
        .with_launch_error(error)
        .with_model_sources(sources);
    match origin {
        Some(Origin::ProjectSettings) => conversation.with_origin(&project_file("settings.json")),
        _ => conversation,
    }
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
