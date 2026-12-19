//! Session building: the launch dialogs before the composer opens, the shell's launch inputs to
//! the engine's Session assembly, and the conversation, hooks and tool servers of the Session.

use std::io;
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::sync::{Arc, Mutex, PoisonError};

use super::composer::{Composer, Paths};
use super::conversation::{self, Conversation, Pin, Save, SaveRule, SharedActions};
use super::dialogs::{ask, fix_prompt, Answer, Dialog};
use super::shell::Shell;
use super::skills::Skills;
use super::terminal::Console;
use super::tool_hooks::ToolHooks;
use super::view::{self, Entry};
use super::{memory, permissions, quit, resume, terminal, Boot, Ending, EnvironmentKey, Launched};
use crate::adapters::input::session::{self as sessions, Opener};
use crate::adapters::input::{cli, combos, print, selection};
use crate::adapters::output::assembly::{self as assembly_files, Disk};
use crate::adapters::output::opencode::OpenCode;
use crate::adapters::output::{
    agents, commands, credentials, files, git_ignore, instructions, mcp, peers, plugins, profile,
    settings, tools,
};
use crate::application::assembly::{self, Grants, PermissionSettings, Refusal, Selection};
use crate::application::chat::{Chat, Provider};
use crate::application::client::ClientCapabilities;
use crate::application::driver;
use crate::application::model::{ModelSources, Origin};
use crate::application::policy::{self, NotSaved};
use crate::application::tools::web_search::Service;
use crate::application::tools::Effects;
use crate::application::workspace::{Opening, Profile};
use crate::domain::journal::SavedMode;
use crate::domain::mention;
use crate::domain::permission::{self, Kind, Mode, Places, Policy, Rule, Source};
use crate::domain::renderer::Renderer;
use crate::domain::session::Entrypoint;
use crate::domain::workspace::{Decision, ProjectValues};

/// The shell's Policy and Places in `workspace`, with the web search the settings name: the rules
/// of the user, project and local settings files of the open (trusted) Workspace, judged against
/// it, the folders the settings files and the accepted `--add-dir` folders add, and the home
/// directory. The shell uses print mode's precedence for `--permission-mode` and the settings'
/// `defaultMode` (fixtures/settings/permission-default-mode-and-bypass-120x40.json). The engine
/// builds them, by the shell's rules for a saved mode (`assembly::permissions`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn shell_permissions(
    workspace: &Path,
    launch: &permission::Launch,
    approved: &[PathBuf],
    saved: Option<SavedMode>,
    opening: ModeOpening<'_>,
) -> (Policy, Places, Service) {
    let (settings, web_search) = Disk.read(workspace);
    let sources: Vec<_> = settings
        .iter()
        .map(|(source, settings)| (*source, settings))
        .collect();
    let (policy, places) = assembly::permissions(
        &shell_grants(workspace, launch, approved),
        &sources,
        saved,
        opening,
        &Disk,
    );
    (policy, places, web_search)
}

/// What the shell's Policy and Places are built from besides the settings: a trusted Workspace.
fn shell_grants<'a>(
    workspace: &'a Path,
    launch: &'a permission::Launch,
    approved: &'a [PathBuf],
) -> Grants<'a> {
    Grants {
        entrypoint: Entrypoint::Shell,
        workspace,
        launch,
        approved,
        trusted: true,
    }
}

/// The shell's Policy, by the engine's rules for a saved mode and the bypass mode
/// (`assembly::policy`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn shell_policy(
    launch: &permission::Launch,
    sources: &[(Source, &permission::SourceSettings)],
    saved: Option<SavedMode>,
    opening: ModeOpening<'_>,
) -> Policy {
    assembly::policy(Entrypoint::Shell, launch, sources, true, saved, opening)
}

/// How the shell opens a Session, as the engine's rules take it.
pub(super) use crate::application::assembly::Opening as ModeOpening;

/// The mode a shell Session starts in, by the engine's rules (`assembly::resumed_mode`).
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn resumed_mode(
    start: Mode,
    saved: Option<SavedMode>,
    launch: &permission::Launch,
    opening: ModeOpening<'_>,
) -> Mode {
    assembly::resumed_mode(start, saved, launch, opening)
}

/// The shell's Actions, as its Session assembly builds them: with Git Bash and the local files,
/// the web search the settings name, the skills, and all four client capabilities with the shell
/// entrypoint.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn shell_actions(
    workspace: &Path,
    launch: &permission::Launch,
    approved: &[PathBuf],
    reopen: &cli::Reopen,
    saved: Option<SavedMode>,
    skills: Option<&Skills>,
) -> SharedActions {
    let (settings, web_search) = Disk.read(workspace);
    let environment = |name: &str| std::env::var(name).ok();
    let effects: Box<dyn Effects + Send> = Box::new(tools::Local::new(environment, false));
    let mut actions = assembly::actions(
        &shell_grants(workspace, launch, approved),
        &settings,
        saved,
        ModeOpening::Launch(Opener::Shell, reopen),
        false,
        effects,
        &Disk,
        &environment,
    )
    .with_web_search(web_search);
    if let Some(skills) = skills {
        actions = actions.with_skills(
            skills.catalog.clone(),
            commands::expand_skill,
            commands::beside,
        );
    }
    let actions = actions.for_client(ClientCapabilities::all(), Entrypoint::Shell);
    Arc::new(Mutex::new(actions))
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
    let paths = WorkspaceFiles(workspace.clone());
    let shown = view::shown_workspace(&workspace, home.as_deref());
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
    let (sources, web_search) = Disk.read(&workspace);
    let environment = |name: &str| std::env::var(name).ok();
    let inputs = assembly::Inputs {
        entrypoint: Entrypoint::Shell,
        workspace: workspace.clone(),
        added: added.clone(),
        approved: added.clone(),
        sources,
        trusted: true,
        project_values: ProjectValues::default(),
        web_search,
        permissions: permissions.clone(),
        reopen: &launch.reopen,
        saved_mode: opened.reopened.saved_mode,
        system: launch.system,
        plugins: &loaded,
        agent_turns: None,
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
            route: opened.reopened.route.clone(),
            combos: &combos::resolve,
            public: public(),
        },
        journal: None,
        fail_sub_agent_calls: false,
    };
    let effects: Box<dyn Effects + Send> = Box::new(tools::Local::new(environment, false));
    let mut server_files = assembly_files::Servers::new(Vec::new(), &loaded);
    // A trusted Workspace withholds nothing; reading a plugin's servers can give notices.
    let (assembled, notices) = assembly::open(
        inputs,
        ClientCapabilities::all(),
        effects,
        &mut Disk.ports(&mut server_files),
    )
    .map_err(|failure| io::Error::other(failure.message))?;
    mcp_notices.extend(notices.into_iter().filter_map(|notice| match notice {
        assembly::Notice::ToolServer(message) => Some(message),
        _ => None,
    }));
    let mut chat = assembled.chat;
    // The @ list and the Agent tool use the same files, read once at launch.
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
            terminal::write(&format!("\x1b[H\x1b[J{message}\r\n"))?;
            return Ok(quit(1));
        }
    };
    let tool_servers = assembled.tool_servers;
    let mentioned = workspace.clone();
    let inputs = driver::Inputs {
        fail_sub_agent_calls: assembled.fail_sub_agent_calls,
    };
    let startup_actions = assembled.actions.clone();
    let mut conversation = conversation(chat, selected, pin, save)
        .with_session_inputs(inputs)
        .with_fallback(fallback)
        .with_effort(launch.models.effort)
        .with_actions(assembled.actions, rule_saver(&workspace))
        .with_attach(Box::new(move |prompt| {
            files::attachments(prompt, &mentioned)
        }))
        .with_files(Box::new(SettingsFiles(workspace.clone())));
    conversation
        .background_agents(|| Box::new(tools::Local::new(|name| std::env::var(name).ok(), false)));
    if let Some(data) = profile::data_dir() {
        conversation.hooks = Some(ToolHooks::new(
            assembled.hooks,
            data,
            workspace.clone(),
            &opened.id,
        ));
    }
    conversation.memory = memory::Memory::new(&workspace, assembled.instructions);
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
fn conversation(chat: Chat, selected: Selection, pin: Option<Pin>, save: Save) -> Conversation {
    let error = selected.refusal.map(|refusal| match refusal {
        Refusal::Combo(message) => message,
        Refusal::Model(refused) => selection::refused(&refused),
    });
    let conversation = Conversation::new(chat, pin, save)
        .with_launch_error(error)
        .with_model_sources(selected.sources);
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
    let selected = assembly::select(&mut chat, sources, route, &combos::resolve, &public());
    conversation(chat, selected, pin, save)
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
