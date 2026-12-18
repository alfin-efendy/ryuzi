//! The interactive shell (seam S2). The decisions that open a Workspace are drawn inline on the
//! main screen, where the shell's first output starts. The composer then opens in the renderer the
//! user settings ask for: the fullscreen renderer in the alternate screen, or the classic one
//! inline on the main screen, which a launch also falls back to after a fullscreen start failed
//! (ADR 0015 for what that leaves in the global state file).

mod background_exit;
mod background_panel;
mod combo_builder;
mod composer;
mod connect;
mod conversation;
mod draft;
mod editor;
mod effort_panel;
mod export;
mod help;
mod hooks_panel;
mod joined;
mod keys;
mod markdown;
mod mcp_panel;
mod memory;
mod mentions;
mod menu;
mod model_picker;
mod permissions;
mod plan;
mod plugin_panel;
mod question;
mod resume;
mod rewind;
mod skill_panel;
mod skills;
mod status;
mod terminal;
mod tool_hooks;
mod view;
mod wrap;

use std::io::{self, Stdout};
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use ratatui::backend::{Backend, CrosstermBackend};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::{Terminal, TerminalOptions, Viewport};

use super::debug::command as debug_command;
use super::session::{self as sessions, Opened, Opener};
use super::{cli, selection};
use crate::adapters::output::{
    agents, commands, credentials, files, git_ignore, history, hooks, instructions, mcp, peers,
    plugins, process, profile, settings, temporary, tools,
};
use crate::application::chat::{Chat, Credential};
use crate::application::hooks::Hook;
use crate::application::model::{ModelSources, Origin};
use crate::application::policy::{self, NotSaved};
use crate::application::tools::bash::{AfterMove, Timeouts};
use crate::application::tools::web_search::Service;
use crate::application::tools::{Actions, Effects};
use crate::application::workspace::{Opening, Profile};
use crate::domain::agent;
use crate::domain::command::Catalog;
use crate::domain::context::SystemOptions;
use crate::domain::journal::SavedMode;
use crate::domain::mention;
use crate::domain::permission::{self, Kind, Mode, Places, Policy, Rule, Source};
use crate::domain::renderer::{self, Launch, Pending, Renderer, Verdict, HEALTHY_AFTER};
use crate::domain::workspace::{Decision, SettingsError, TrustRoot};
use composer::{Composer, Effect, Paths, Resume, EXIT_WINDOW};
use conversation::{Conversation, Pin, PromptFrame, Save, SaveRule, SharedActions};
use joined::Joined;
use keys::{Input, Key};
use menu::Menu;
use skills::{Invocation, Refusal as CommandRefusal, Skills, Update};
pub use terminal::name_console;
use terminal::{Console, Event};
use tool_hooks::ToolHooks;
use view::{DraftView, Entry, Frame};

/// How the shell ends: its exit status, the lines printed below what it left on screen, and
/// whether a blank row stays below the cursor after them.
struct Ending {
    code: u8,
    message: Vec<String>,
    spare_row: bool,
}

/// The Models the launch names outside the settings files.
pub struct Models {
    pub effort: crate::adapters::output::catalog::Effort,
    /// `--model`.
    pub option: Option<String>,
    /// `ANTHROPIC_MODEL` in the process environment.
    pub environment: Option<String>,
}

/// A key the environment gives a Provider. An interactive launch uses it only once the user
/// approved it (ADR 0010), ahead of a saved one, and never saves it.
pub struct EnvironmentKey {
    pub provider: &'static str,
    pub variable: &'static str,
    pub credential: Credential,
}

/// Runs the shell in the console that stdin and stdout are attached to, as the command line
/// `launch`es it.
pub fn run<P: Profile>(opening: Opening<P>, launch: Launched) -> ExitCode {
    temporary::create_directory();
    let renderer = start_renderer();
    let mut boot = Boot::default();
    let ended = Console::open().and_then(|mut console| {
        let ending = session(&mut console, opening, renderer, launch, &mut boot)?;
        console.close(&ending.message, ending.spare_row)?;
        // The last write to the global state file comes after the console input is back in
        // cooked mode and before the mode the shell started with returns.
        boot.end();
        Ok(ending.code)
    });
    match ended {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            cli::report(format_args!("{}: {error}", view::COMMAND));
            ExitCode::FAILURE
        }
    }
}

/// The renderer this launch starts in. The boot record is read and tidied at every launch; when
/// the settings ask for the fullscreen renderer and a fullscreen start failed, this launch uses
/// the classic one and says why on stderr.
fn start_renderer() -> Renderer {
    let host = process::host_name();
    let launch = Launch {
        now: process::now_ms(),
        version: view::VERSION,
        host: &host,
        platform: process::platform(),
        pid: std::process::id(),
    };
    let verdict = profile::change_boot_record(|record| {
        let (next, verdict) = renderer::check(record, &launch, process::gone);
        *record = next;
        verdict
    })
    .unwrap_or(Verdict::Clear);
    if settings::user_renderer() == Renderer::Classic {
        return Renderer::Classic;
    }
    let notice = match verdict {
        Verdict::Strike => Some(view::strike_notice()),
        Verdict::Tripped => Some(view::tripped_notice()),
        _ => None,
    };
    if let Some(notice) = notice {
        eprintln!("{notice}");
    }
    match verdict.classic() {
        true => Renderer::Classic,
        false => Renderer::Fullscreen,
    }
}

/// This launch's entry in the boot record: written before the first fullscreen frame and
/// cleared once the renderer is healthy, when it is left for the classic one, or at a clean exit.
#[derive(Default)]
struct Boot {
    armed: std::cell::Cell<bool>,
    healthy_at: Option<Instant>,
}

impl Boot {
    fn arm(&mut self) {
        let entry = Pending {
            pid: std::process::id(),
            started_at: process::now_ms(),
            version: view::VERSION.into(),
            host: process::host_name(),
            platform: process::platform().into(),
        };
        let _ = profile::change_boot_record(|record| record.arm(entry));
        self.armed.set(true);
        self.healthy_at = None;
    }

    /// The first fullscreen frame is drawn.
    fn drawn(&mut self, now: Instant) {
        if self.armed.get() && self.healthy_at.is_none() {
            self.healthy_at = Some(now + HEALTHY_AFTER);
        }
    }

    fn deadline(&self) -> Option<Instant> {
        self.healthy_at.filter(|_| self.armed.get())
    }

    /// Keep the fullscreen health check alive while a panel owns input.
    fn next(&self, console: &mut Console, deadline: Option<Instant>) -> io::Result<Option<Event>> {
        let until = deadline.into_iter().chain(self.deadline()).min();
        let event = console.next(until)?;
        let now = Instant::now();
        if self.deadline().is_some_and(|healthy| now >= healthy) {
            self.end();
        }
        Ok(event)
    }

    fn end(&self) {
        if self.armed.replace(false) {
            let pid = std::process::id();
            let _ = profile::change_boot_record(|record| record.disarm(pid));
        }
    }
}

/// What the command line gives the shell: its commands unless `slash_commands` is false, `chat`'s
/// Providers and the Model `models` or the settings files name, if any, the environment's `key`,
/// if the user approves it, the permissions, the Session `opened`, new or reopened from its
/// journal, the `--plugin-dir` folders, and the launch's options as the exit's resume command
/// repeats them.
pub struct Launched {
    pub slash_commands: bool,
    pub chat: Chat,
    pub models: Models,
    pub key: Vec<EnvironmentKey>,
    pub permissions: permission::Launch,
    pub reopen: cli::Reopen,
    /// Bare `--resume` defers opening until the picker returns a selection.
    /// An unknown ID is reported after workspace trust (tty-resume-unknown-id).
    pub opened: Result<Option<Opened>, String>,
    pub plugin_dirs: Vec<String>,
    pub servers: Vec<(String, mcp::StdioConfig)>,
    pub strict_mcp_config: bool,
    pub resume_flags: String,
}

/// The shell's Actions in `workspace`: the rules of the user, project and local settings files of
/// the open (trusted) Workspace, judged against it, the folders the settings files and the
/// accepted `--add-dir` folders add, and the home directory, with Git Bash and the local files.
/// The shell uses print mode's precedence for `--permission-mode` and the settings'
/// `defaultMode` (fixtures/settings/permission-default-mode-and-bypass-120x40.json).
fn shell_permissions(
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

fn shell_policy(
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
enum ModeOpening<'a> {
    Launch(Opener, &'a cli::Reopen),
    Picker,
}

fn resumed_mode(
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

fn shell_actions(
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
fn confirm_bypass(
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
fn requested_folders(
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
fn rule_saver(workspace: &Path) -> SaveRule {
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
struct SettingsFiles(PathBuf);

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
type Housekeeping = Box<dyn FnOnce()>;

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

fn session<P: Profile>(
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
fn launched(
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
fn unsaved(error: &io::Error, file: Option<&Path>, home: Option<&Path>) -> String {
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
struct WorkspaceFiles(PathBuf);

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

/// A decision on screen.
enum Dialog<'a> {
    Bypass,
    /// The environment's key for `variable`, shown by its last characters, `tail`.
    ApiKey {
        variable: &'a str,
        tail: &'a str,
    },
    Trust {
        workspace: &'a Path,
        root: &'a TrustRoot,
        sets_environment: bool,
    },
    Settings(&'a [SettingsError]),
    Transfer(&'a str),
    /// Whether to add a folder `--add-dir` names to this Session's working directories.
    AddDirectory(&'a Path),
    /// Whether the instruction files may load these imports from outside the workspace.
    ExternalImports(&'a [PathBuf]),
    /// Whether to use the project `.mcp.json` server `name`.
    ProjectMcp(&'a str),
}

fn fix_prompt(errors: &[SettingsError]) -> String {
    let mut text = String::from(
        "A settings file could not be read, so this session started without the settings in it. \
         Open the file, find what makes it invalid and correct that, keeping every setting it holds. \
         Then say what you changed.\n",
    );
    for error in errors {
        text.push_str(&format!(
            "\n- Settings ({}): {}",
            error.file.display(),
            view::settings_problem(error)
        ));
    }
    text
}

enum Answer {
    Proceed,
    /// Whether to perform the action offered by the dialog.
    Approve(bool),
    /// The answer to the project MCP server dialog.
    Mcp(settings::McpChoice),
    /// Ends the shell and leaves the dialog as drawn.
    End(Ending),
    /// Ends the shell after erasing the dialog.
    Erase(Ending),
}

impl Dialog<'_> {
    fn rows(&self, width: usize, focus: usize, armed: bool) -> Vec<String> {
        match self {
            Dialog::Bypass => view::bypass_dialog(width, focus, armed),
            Dialog::ApiKey { variable, tail } => {
                view::api_key_dialog(width, variable, tail, focus, armed)
            }
            Dialog::Trust {
                workspace,
                root,
                sets_environment,
            } => view::trust_dialog(width, workspace, root, *sets_environment, focus, armed),
            Dialog::Settings(error) => view::settings_dialog(width, error, focus, armed),
            Dialog::Transfer(provider) => vec![
                "─".repeat(width),
                format!(" Send conversation history to {provider}?"),
                format!(" {} Yes", if focus == 0 { "❯" } else { " " }),
                format!(" {} No", if focus == 1 { "❯" } else { " " }),
                if armed {
                    format!(" {}", view::CTRL_C_HINT)
                } else {
                    " Enter to select · Esc to cancel".into()
                },
            ],
            Dialog::AddDirectory(folder) => view::add_directory_dialog(width, folder, focus, armed),
            Dialog::ExternalImports(imports) => {
                view::external_imports_dialog(width, imports, focus, armed)
            }
            Dialog::ProjectMcp(name) => view::mcp_dialog(width, name, focus, armed),
        }
    }

    fn choices(&self) -> usize {
        match self {
            Dialog::Bypass | Dialog::ApiKey { .. } => 2,
            Dialog::Trust { .. } => 2,
            Dialog::Settings(_) => 3,
            Dialog::Transfer(_) | Dialog::AddDirectory(_) => 2,
            Dialog::ExternalImports(_) => 2,
            Dialog::ProjectMcp(_) => 3,
        }
    }

    /// The choice focused when the dialog opens: No, on the key dialog, and Continue on the
    /// project MCP dialog.
    fn first_focus(&self) -> usize {
        match self {
            Dialog::ApiKey { .. } | Dialog::Transfer(_) => 1,
            Dialog::ProjectMcp(_) => 2,
            _ => 0,
        }
    }

    /// What Enter on the focused choice does.
    fn choose(&self, focus: usize) -> Answer {
        match (self, focus) {
            (Dialog::Bypass, 1) => Answer::Proceed,
            (Dialog::Bypass, _) => Answer::End(quit(1)),
            (Dialog::ApiKey { .. }, focus) => Answer::Approve(focus == 0),
            (Dialog::Transfer(_), 0) => Answer::Proceed,
            (Dialog::Transfer(_), _) => Answer::Erase(quit(0)),
            (Dialog::Trust { .. }, 0) => declined(1),
            (Dialog::Trust { .. }, _) => Answer::Proceed,
            (Dialog::Settings(_), 0) => Answer::Approve(true),
            (Dialog::Settings(_), 1) => Answer::End(quit(1)),
            (Dialog::Settings(_), _) => Answer::Proceed,
            (Dialog::AddDirectory(_) | Dialog::ExternalImports(_), focus) => {
                Answer::Approve(focus == 1)
            }
            (Dialog::ProjectMcp(_), 0) => Answer::Mcp(settings::McpChoice::Use),
            (Dialog::ProjectMcp(_), 1) => Answer::Mcp(settings::McpChoice::UseAll),
            (Dialog::ProjectMcp(_), _) => Answer::Mcp(settings::McpChoice::Continue),
        }
    }

    /// Esc. On the key dialog it answers No, as the comparator's does (evidence
    /// 18f1a5d8-e815-4c7f-ae7a-705591405da2), and on the external imports dialog too
    /// (external-imports-dialog-120x40.json). On the project MCP dialog it rejects, as Continue
    /// does (tui-trusted). On the add-directory dialog it exits, as its hint says; what the
    /// comparator leaves then is not measured.
    fn escape(&self) -> Answer {
        match self {
            Dialog::ApiKey { .. } | Dialog::ExternalImports(_) => Answer::Approve(false),
            Dialog::Bypass => Answer::End(quit(0)),
            Dialog::Trust { .. } => declined(0),
            Dialog::Settings(_) => Answer::End(quit(1)),
            Dialog::ProjectMcp(_) => Answer::Mcp(settings::McpChoice::Continue),
            Dialog::Transfer(_) | Dialog::AddDirectory(_) => Answer::Erase(quit(0)),
        }
    }

    /// Ctrl+C twice. The comparator leaves the trust dialog on screen but erases the settings
    /// dialog and the key dialog, which then records no answer (evidence
    /// e589b20d-e9ad-4c97-970f-7129ef15f93b); the add-directory and external imports dialogs
    /// are erased too (not measured).
    fn interrupt(&self) -> Answer {
        match self {
            Dialog::Bypass => Answer::End(quit(1)),
            Dialog::ApiKey { .. } => Answer::Erase(quit(1)),
            Dialog::Trust { .. } => declined(1),
            Dialog::Settings(_) => Answer::Erase(quit(1)),
            Dialog::Transfer(_)
            | Dialog::AddDirectory(_)
            | Dialog::ExternalImports(_)
            | Dialog::ProjectMcp(_) => Answer::Erase(quit(1)),
        }
    }
}

/// Declining trust prints the not-trusted message; declining with status 1 also leaves a blank
/// row below the cursor, as the comparator does.
fn declined(code: u8) -> Answer {
    Answer::End(Ending {
        code,
        message: view::declined().into(),
        spare_row: code == 1,
    })
}

/// The rows a shell that ends with a kept Session prints below what it left on screen: how to
/// resume it, with Ryuzi's command (fixtures/terminal/exit-paths.json,
/// sessions/interactive-forks-and-ids-120x40.json). The cursor ends on the row after them. The
/// command repeats the launch's options `flags` ([`cli::resume_flags`]); options with a `/` or a
/// `.` only when the whole command fits the screen's `columns` (chunk-w5hzhzjk.js, static
/// reading; evidence 4f6d4244-58bb-4f89-8879-73d36f3bbe7c, batch r: `--plugin-dir ./pd` repeated,
/// a path that makes the command wider than 120 columns not, and options without either
/// repeated in a command of 123 columns).
fn resume_hint(session: &str, flags: &str, columns: usize) -> Vec<String> {
    let plain = format!("{} --resume {session}", view::COMMAND);
    let repeating = format!("{} {flags} --resume {session}", view::COMMAND);
    let repeats = !flags.is_empty() && (!flags.contains(['/', '.']) || repeating.len() <= columns);
    vec![
        "Resume this session with:".to_owned(),
        if repeats { repeating } else { plain },
    ]
}

fn quit(code: u8) -> Ending {
    Ending {
        code,
        message: Vec::new(),
        spare_row: false,
    }
}

/// The rule may scroll off the top in the shell. Every other row must
/// survive exactly as laid out, including the recipient and both choices.
fn history_fits(rows: &[String], width: usize, available: usize) -> bool {
    available >= rows.len().saturating_sub(1)
        && rows
            .iter()
            .skip(1)
            .all(|row| !row.chars().any(char::is_control) && wrap::cells(row) <= width)
}

/// Draws a dialog below the cursor and waits for its answer. Proceeding or erasing erases the
/// dialog and leaves the cursor where it started; ending leaves the dialog and puts the cursor on
/// the blank row below it.
fn ask(console: &mut Console, dialog: &Dialog) -> io::Result<Answer> {
    let width = usize::from(crossterm::terminal::size()?.0);
    let height = dialog.rows(width, 0, false).len() + 1;
    let viewport = Viewport::Inline(u16::try_from(height).unwrap_or(u16::MAX));
    let mut terminal = Terminal::with_options(backend(), TerminalOptions { viewport })?;
    ask_on(console, dialog, &mut terminal)
}

fn ask_on(
    console: &mut Console,
    dialog: &Dialog,
    terminal: &mut Terminal<impl Backend>,
) -> io::Result<Answer> {
    let answer = if matches!(dialog, Dialog::Transfer(_)) {
        ask_transfer(console, dialog, terminal)?
    } else {
        ask_with(console, &Boot::default(), dialog, |rows| {
            terminal.draw(|frame| {
                let lines: Vec<Line> = rows.into_iter().map(Line::raw).collect();
                frame.render_widget(Paragraph::new(lines), frame.area());
            })?;
            Ok(())
        })?
    };
    // A startup dialog's exit window belongs only to that dialog.
    console.dialog_interrupt = None;
    match answer {
        Answer::Proceed | Answer::Approve(_) | Answer::Mcp(_) | Answer::Erase(_) => {
            terminal.clear()?
        }
        Answer::End(_) => {
            let area = terminal.get_frame().area();
            terminal.set_cursor_position((0, area.bottom().saturating_sub(1)))?;
        }
    }
    Ok(answer)
}

const WAIT_FOR_OPERATION: &str = "Wait for the current operation to finish.";

fn ask_with(
    console: &mut Console,
    boot: &Boot,
    dialog: &Dialog,
    mut draw: impl FnMut(Vec<String>) -> io::Result<()>,
) -> io::Result<Answer> {
    let mut focus = dialog.first_focus();
    let mut drawn = None;
    let answer = loop {
        let armed = console.dialog_interrupt;
        let state = (focus, armed.is_some());
        if drawn != Some(state) {
            draw(dialog.rows(size()?.0, focus, armed.is_some()))?;
            if drawn.is_none() {
                console.first_frame()?;
            }
            drawn = Some(state);
        }
        let key = match boot.next(console, armed.map(|pressed| pressed + EXIT_WINDOW))? {
            None => {
                console.dialog_interrupt =
                    armed.filter(|pressed| Instant::now() < *pressed + EXIT_WINDOW);
                continue;
            }
            Some(Event::Input(Input::Key(key))) => key,
            Some(_) => continue,
        };
        // Startup transfers use ask_transfer. Here /resume is already in the shell.
        if key == Key::CtrlC && matches!(dialog, Dialog::Transfer(_)) {
            console.dialog_interrupt = Some(console.last_read);
            break dialog.escape();
        }
        if let Some(answer) = dialog_key(dialog, key, &mut focus, console) {
            break answer;
        }
    };
    Ok(answer)
}

fn ask_transfer(
    console: &mut Console,
    dialog: &Dialog,
    terminal: &mut Terminal<impl Backend>,
) -> io::Result<Answer> {
    let mut focus = dialog.first_focus();
    let mut drawn = None;
    // Earlier resizes predate this dialog's first frame.
    console.take_resize();
    let mut history_size = None;
    let mut fits = true;
    let answer = loop {
        let armed = console.dialog_interrupt;
        let state = (focus, armed.is_some());
        if drawn != Some(state) {
            let size = terminal.size()?;
            let rows = dialog.rows(usize::from(size.width), focus, armed.is_some());
            let previous = fits;
            terminal.draw(|frame| {
                let area = frame.area();
                // Inline starts at the rule. Check the actual viewport,
                // which may be shorter than the terminal.
                fits = history_fits(
                    &rows,
                    usize::from(area.width),
                    usize::from(area.height.saturating_sub(1)),
                );
                let lines: Vec<Line> = rows.into_iter().map(Line::raw).collect();
                frame.render_widget(Paragraph::new(lines), area);
            })?;
            if Some(size) != history_size || previous != fits {
                console.history_frame()?;
                history_size = Some(size);
            }
            drawn = Some(state);
        }
        // Poll a clipped dialog even without resize events from the Unix reader.
        let resize = (!fits).then(|| Instant::now() + std::time::Duration::from_millis(100));
        let deadline = armed.map(|pressed| pressed + EXIT_WINDOW);
        let event = console.next(deadline.into_iter().chain(resize).min())?;
        if event.is_none() && deadline.is_some_and(|until| Instant::now() >= until) {
            console.dialog_interrupt = None;
        }
        let size = terminal.size()?;
        if console.take_resize()
            || Some(size) != history_size
            || matches!(event, Some(Event::Resize))
        {
            terminal.clear()?;
            history_size = None;
            drawn = None;
            if !matches!(&event, Some(Event::Input(input)) if input.cancels()) {
                continue;
            }
        }
        let key = match event {
            None => continue,
            Some(Event::Input(Input::Key(key))) if fits || matches!(key, Key::Esc | Key::CtrlC) => {
                key
            }
            Some(_) => continue,
        };
        if let Some(answer) = dialog_key(dialog, key, &mut focus, console) {
            break answer;
        }
    };
    console.end_history();
    Ok(answer)
}

fn dialog_key(
    dialog: &Dialog,
    key: Key,
    focus: &mut usize,
    console: &mut Console,
) -> Option<Answer> {
    let choices = dialog.choices();
    match key {
        // Focus wraps from either end to the other.
        Key::Up => *focus = (*focus + choices - 1) % choices,
        Key::Down => *focus = (*focus + 1) % choices,
        Key::Enter => return Some(dialog.choose(*focus)),
        Key::Esc => return Some(dialog.escape()),
        Key::CtrlC => {
            let at = console.last_read;
            if console
                .dialog_interrupt
                .replace(at)
                .is_some_and(|t| at < t + EXIT_WINDOW)
            {
                return Some(dialog.interrupt());
            }
        }
        _ => {}
    }
    None
}

/// The composer, the conversation and what they need to act on their effects.
struct Shell<'a> {
    /// Only the first composer frame of the launch posts the startup notice.
    first_composer: bool,
    session_data: Option<PathBuf>,
    plugin_failures: Arc<[crate::domain::plugin::Failure]>,
    plugin_hooks: Vec<settings::hooks::Hook>,
    workspace: PathBuf,
    shown: String,
    session: String,
    permissions: permission::Launch,
    /// The --add-dir folders in approval order, separate from saved settings.
    approved: Vec<PathBuf>,
    /// The launch's options that the exit's resume command repeats.
    resume_flags: String,
    composer: Composer,
    skills: Option<Skills>,
    conversation: Conversation,
    export: Option<export::Dialog>,
    /// Run at the first submitted prompt, then gone.
    housekeeping: Option<Housekeeping>,
    queue: Queue,
    /// The notices and command results shown above the composer.
    transcript: Vec<Entry>,
    /// The information notice under the header: the folders the launch started without.
    info: Option<String>,
    /// How many rows the fullscreen transcript is scrolled up from its bottom.
    scroll: usize,
    panel_scroll: usize,
    list_start: Option<usize>,
    boot: &'a mut Boot,
}

type Queue = std::collections::VecDeque<Effect>;

/// A queued command separates batches. Never send through it.
fn waiting_prompts(queue: &Queue) -> Vec<draft::Draft> {
    queue
        .iter()
        .map_while(|effect| match effect {
            Effect::Submit(line) => Some(line.clone()),
            _ => None,
        })
        .collect()
}

/// Where the composer is drawn.
enum Screen<B: Backend> {
    Fullscreen(Box<Terminal<B>>),
    /// Inline on the main screen; the number of rows the frame took when last drawn, with the
    /// cursor on the row below it.
    Classic(usize),
}

/// A drawn screen: what the composer showed, the message under the header, and how many
/// transcript entries the classic renderer printed above its frame.
struct Drawing<B: Backend = Joined<CrosstermBackend<Stdout>>> {
    screen: Screen<B>,
    message: Option<&'static str>,
    shown: Option<Shown>,
    printed: usize,
}

impl<B: Backend> Drawing<B> {
    fn invalidate(&mut self) -> io::Result<()> {
        self.shown = None;
        // A shrink and restore can erase cells ratatui considers unchanged.
        if let Screen::Fullscreen(terminal) = &mut self.screen {
            terminal.clear()?;
        }
        Ok(())
    }

    fn size(&self) -> io::Result<(usize, usize)> {
        match &self.screen {
            Screen::Fullscreen(terminal) => {
                let size = terminal.size()?;
                Ok((usize::from(size.width), usize::from(size.height)))
            }
            Screen::Classic(_) => size(),
        }
    }
}

/// What a frame showed, to leave the screen alone when nothing changed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    size: (usize, usize),
    transcript: usize,
    draft: DraftView,
    menu: Option<Menu>,
    notice: Option<String>,
    footer: Option<String>,
    shortcuts: bool,
    model: Option<String>,
    startup: Option<String>,
    spinner: Option<String>,
    panel: Option<Vec<String>>,
    panel_cursor: Option<(usize, usize)>,
    panel_inverse: Option<(usize, usize, usize)>,
    detailed: bool,
    scroll: usize,
    group: Option<Vec<String>>,
}

impl Shell<'_> {
    fn can_resume(&self) -> bool {
        self.queue.is_empty() && !self.checking_skills() && self.conversation.can_resume()
    }

    fn refuse_busy(&mut self, line: String) {
        self.transcript.push(Entry::Submitted {
            line,
            result: vec![WAIT_FOR_OPERATION.into()],
        });
    }

    #[cfg(test)]
    fn input(&mut self, input: Input, now: Instant, width: usize, height: usize) -> Vec<Effect> {
        self.read_input(None, input, now, width, height)
    }

    /// Acts on `input` at `now` on a screen `width` columns wide and `height` rows high, and
    /// returns the effects that read or write outside the shell. A panel and the detailed
    /// transcript take keys before the composer, and a paste does not reach the draft they hide:
    /// the key panel takes it. PageUp, PageDown and Ctrl+End move the transcript.
    fn read_input(
        &mut self,
        before_prompt: Option<u64>,
        input: Input,
        now: Instant,
        width: usize,
        height: usize,
    ) -> Vec<Effect> {
        let mut input = input;
        let panel = self.export.is_some() || self.conversation.panel_open();
        if input == Input::Key(Key::CtrlC) && !self.conversation.background_exit_open() {
            let modal = panel || self.conversation.detailed();
            let switching = self.conversation.switch_interrupt(now);
            if self.composer.interrupt(now, modal && !switching) {
                if switching {
                    input = Input::Key(Key::Esc);
                } else if self.conversation.ask_background_exit() {
                    return Vec::new();
                } else {
                    return vec![Effect::Exit];
                }
            } else if switching {
                return Vec::new();
            } else if panel {
                input = Input::Key(Key::Esc);
            } else if self.conversation.stop_agents(&mut self.transcript) {
                return Vec::new();
            }
        }
        self.conversation.summary_notice = None;
        self.sync_effort_levels();
        if !input.cancels()
            && (self
                .conversation
                .dropping_page_input(before_prompt.is_some())
                || !self.conversation.route_input(&input, before_prompt)
                || (before_prompt.is_some() && input == Input::Key(Key::CtrlB)))
        {
            return Vec::new();
        }
        if input.paging() {
            let Input::Key(key) = input else {
                unreachable!()
            };
            if self.composer.classic {
                if matches!(key, Key::WheelUp | Key::WheelDown) {
                    return Vec::new();
                }
            } else if self.page(key, width, height) {
                return Vec::new();
            }
        } else {
            self.panel_scroll = 0;
            self.list_start = None;
        }
        if let Some(mut dialog) = self.export.take() {
            match dialog.input(input, &self.workspace) {
                None => self.export = Some(dialog),
                Some(export::Choice::Result(result)) => self.export_result(dialog.line, result),
                Some(export::Choice::Clipboard) => {
                    self.export_clipboard(dialog.line, process::copy_to_clipboard);
                }
                Some(export::Choice::Save { path, overwrite }) => {
                    let result = self.export_to(&path, overwrite);
                    if !overwrite
                        && matches!(&result, Err(e) if e.kind() == io::ErrorKind::AlreadyExists)
                    {
                        dialog.overwrite(path);
                        self.export = Some(dialog);
                    } else {
                        self.finish_export(dialog.line, &path, result);
                    }
                }
            }
            return Vec::new();
        }
        if let Some(skills) = &self.skills {
            skills.input(now);
        }
        let shortcut_room = view::has_footer_row(1, height);
        if !self.conversation.modal() && self.composer.shortcut_input(&input, shortcut_room) {
            return Vec::new();
        }
        if self
            .conversation
            .background_input(&input, self.composer.draft().is_empty(), now)
        {
            return Vec::new();
        }
        if input == Input::Key(Key::CtrlG) {
            if let Some(dialog) = self.conversation.plan_dialog() {
                return match dialog.editor_path() {
                    Some(_) => vec![Effect::EditPlan],
                    None => Vec::new(),
                };
            }
        }
        match input {
            Input::Key(Key::CtrlG) if self.conversation.on_other() => {
                return vec![Effect::EditDraft]
            }
            Input::Key(key)
                if self.conversation.key(
                    key,
                    (width, height),
                    &mut self.transcript,
                    &mut self.queue,
                    &mut self.composer,
                ) =>
            {
                self.conversation
                    .finish_model_pick(&mut self.transcript, &mut self.composer);
                if self.conversation.exit_confirmed() {
                    return vec![Effect::Exit];
                }
                if let Some(id) = self.conversation.resume.take() {
                    if self.checking_skills()
                        || !self.conversation.can_resume()
                        || self.queue.iter().any(|e| !matches!(e, Effect::Submit(_)))
                    {
                        self.refuse_busy("/rewind".into());
                        return Vec::new();
                    }
                    return vec![Effect::Resume(Resume::Previous(id))];
                }
                if let Some(prompt) = self.conversation.restored_prompt.take() {
                    self.composer.restore_prompt(&prompt);
                    self.scroll = 0;
                    return vec![Effect::Redraw];
                }
                if let Some(invocation) = self.conversation.take_approved_command() {
                    if let Some(skills) = &mut self.skills {
                        skills.check(invocation, true);
                    }
                }
                return Vec::new();
            }
            Input::Key(key @ (Key::PageUp | Key::PageDown | Key::CtrlEnd)) => {
                self.page(key, width, height);
                return Vec::new();
            }
            Input::Key(Key::BackTab) => {
                self.conversation.cycle_mode();
                return Vec::new();
            }
            Input::Paste(text) if self.conversation.modal() => {
                self.conversation.paste(&text);
                return Vec::new();
            }
            Input::Key(Key::Up) if self.composer.draft().is_empty() && self.has_prompts() => {
                self.recall_waiting();
                return Vec::new();
            }
            Input::Key(Key::Esc | Key::SendNow) if self.conversation.stopping() => {
                return Vec::new()
            }
            Input::Key(key @ (Key::Esc | Key::SendNow))
                if self.conversation.turn_running()
                    && matches!(self.queue.front(), Some(Effect::Submit(_))) =>
            {
                self.begin_submission();
                self.conversation.send_now(
                    &mut self.queue,
                    key == Key::Esc,
                    now,
                    &mut self.transcript,
                );
                return Vec::new();
            }
            Input::Key(Key::SendNow) => return Vec::new(),
            // Esc before any reply content withdraws the Turn and gives its prompt back to the
            // composer.
            Input::Key(Key::Esc) if self.conversation.busy() => {
                if let Some((prompt, invocation)) = self.conversation.withdraw(&mut self.transcript)
                {
                    self.composer
                        .restore(prompt, invocation.map(|invocation| invocation.command));
                }
                self.drain_queue(now);
                return Vec::new();
            }
            _ => {}
        }
        let mut effects = Vec::new();
        let ctrl_c = input == Input::Key(Key::CtrlC);
        self.composer.has_session_store = self.session_data.is_some();
        for effect in self
            .composer
            .handle(input, now, view::text_width(width), height)
        {
            // Queued commands separate batches by their position. Remember
            // that position for commands which run immediately as well.
            if matches!(
                effect,
                Effect::Usage
                    | Effect::Status
                    | Effect::Model { .. }
                    | Effect::Permissions { .. }
                    | Effect::AddDirectory { .. }
                    | Effect::Switch(..)
                    | Effect::Transcript(_)
            ) {
                self.conversation.command_at(self.queue.len());
            }
            match effect {
                Effect::Exit if ctrl_c && self.conversation.ask_background_exit() => {}
                Effect::Transcript(entry) => self.transcript.push(entry),
                Effect::Resume(Resume::Picker(line) | Resume::Argument { line, .. })
                    if !self.can_resume() =>
                {
                    self.refuse_busy(line)
                }
                Effect::Clear(line) | Effect::Export { line, .. } | Effect::Rename(line, _)
                    if self.conversation.busy()
                        || self.checking_skills()
                        || !self.queue.is_empty() =>
                {
                    self.refuse_busy(line)
                }
                Effect::Export { line, filename } => self.export(line, &filename),
                Effect::Rename(line, name) => {
                    let result = self.conversation.rename(&line, name);
                    self.transcript.push(Entry::Submitted { line, result });
                    self.scroll = 0;
                }
                Effect::Usage | Effect::Status => {
                    let snapshot = self.conversation.status_snapshot(
                        &self.workspace,
                        &self.session,
                        self.session_data.as_deref(),
                        now,
                    );
                    if matches!(effect, Effect::Usage) {
                        self.conversation
                            .show_usage(snapshot, self.composer.has_effort_notice());
                    } else {
                        self.conversation.show_status(snapshot);
                    }
                }
                Effect::Model { selector, line }
                    if self.queue.is_empty()
                        && !self.checking_skills()
                        && !self.conversation.operation_pending() =>
                {
                    self.conversation
                        .model(&selector, line, &mut self.transcript)
                }
                Effect::Submit(prompt) if self.queue.is_empty() && self.can_drain() => {
                    self.begin_submission();
                    self.conversation.submit(prompt, now, &mut self.transcript)
                }
                Effect::Submit(_)
                | Effect::SubmitCommand(_)
                | Effect::ReloadSkills(_)
                | Effect::Effort { .. }
                | Effect::Compact { .. }
                | Effect::Context { .. }
                | Effect::Memory
                | Effect::Help(..)
                | Effect::PluginPanel(_)
                | Effect::Hooks
                | Effect::Tasks
                | Effect::Mcp
                | Effect::SkillPanel(_)
                | Effect::Rewind
                | Effect::Login { .. }
                | Effect::Logout { .. }
                | Effect::Model { .. } => self.queue.push_back(effect),
                // The housekeeping runs at the first submitted line, a command's included
                // (fixtures/settings/permissions-panel-flows-120x40.json, delete-project-ask).
                Effect::Permissions { line } => {
                    self.housekeep();
                    self.conversation.permissions(line)
                }
                Effect::AddDirectory { path, line } => {
                    self.housekeep();
                    self.conversation
                        .add_directory(&path, line, &mut self.transcript)
                }
                Effect::Switch(target, command) => {
                    if self.composer.set_renderer(target) {
                        self.conversation.renderer_changed();
                    }
                    effects.push(Effect::Switch(target, command));
                }
                effect => effects.push(effect),
            }
        }
        self.drain_queue(now);
        effects
    }

    fn sync_effort_levels(&mut self) {
        let levels = self.conversation.effort_levels();
        self.composer.set_effort_levels(levels);
        if let Some(notice) = self.conversation.take_effort_notice() {
            self.composer.post_effort(Some(notice));
        }
    }

    fn checking_skills(&self) -> bool {
        self.skills.as_ref().is_some_and(|skills| skills.pending)
    }

    fn can_drain(&self) -> bool {
        self.conversation.mcp_startup.is_none()
            && !self.conversation.queue_paused
            && !self.conversation.busy()
            && !self.conversation.modal()
            && !self.checking_skills()
    }

    fn drain_queue(&mut self, now: Instant) {
        while self.can_drain() {
            if let Some(Effect::Submit(prompt)) = self.queue.front() {
                let prompt = prompt.clone();
                self.begin_submission();
                self.conversation.submit(prompt, now, &mut self.transcript);
                self.conversation
                    .accept_waiting(&mut self.queue, 1, false, &mut self.transcript);
                break;
            }
            let Some(effect) = self.queue.pop_front() else {
                break;
            };
            match effect {
                Effect::Effort { level, line } => {
                    self.conversation.effort(&level, line, &mut self.transcript)
                }
                Effect::Compact { line, args } => {
                    self.conversation.compact(line, &args, &mut self.transcript)
                }
                Effect::Context { line, all } => {
                    let count = self.skills.as_ref().map_or(0, |skills| {
                        skills.catalog.reloadable_prompts().values().sum()
                    });
                    self.conversation
                        .context(line, all, count, &mut self.transcript)
                }
                Effect::Memory => self.conversation.show_memory(),
                Effect::Help(commands, classic) => self.conversation.show_help(help::Panel::new(
                    commands,
                    view::SHORTCUTS,
                    classic,
                )),
                Effect::PluginPanel(line) => {
                    self.conversation.show_plugins(plugin_panel::Panel::open(
                        line,
                        &self.workspace,
                        self.session_data.as_deref(),
                        self.plugin_failures.clone(),
                    ))
                }
                Effect::Tasks => self.conversation.show_tasks(now),
                Effect::Hooks => {
                    let mut hooks =
                        settings::hooks::read(&self.workspace, self.session_data.as_deref());
                    hooks.extend_from_slice(&self.plugin_hooks);
                    self.conversation.show_hooks(hooks_panel::Panel::new(hooks));
                }
                Effect::Mcp => self.conversation.show_mcp(&self.workspace),
                Effect::SkillPanel(entries) => self
                    .conversation
                    .show_skills(skill_panel::Panel::new(entries)),
                Effect::Rewind => self.conversation.show_rewind(),
                Effect::SubmitCommand(invocation) if invocation.command.file.is_none() => {
                    self.debug(invocation, now);
                }
                Effect::SubmitCommand(invocation) => {
                    if let Some(skills) = &mut self.skills {
                        skills.check(invocation, false);
                    }
                }
                Effect::ReloadSkills(line) => {
                    if let Some(skills) = &mut self.skills {
                        skills.reload(line);
                    }
                }
                Effect::Login { provider, line } => {
                    self.conversation
                        .login(&provider, line, &mut self.transcript)
                }
                Effect::Logout { provider, line } => {
                    self.conversation
                        .logout(&provider, line, &mut self.transcript)
                }
                Effect::Model { selector, line } => {
                    self.conversation
                        .model(&selector, line, &mut self.transcript)
                }
                _ => unreachable!("only conversation commands enter the queue"),
            }
        }
    }

    fn resume_panel(&self, drawing: &mut Drawing, rows: Vec<String>) -> io::Result<()> {
        let (width, height) = size()?;
        let (_, mut frame) = self.frame(drawing.message, width, height);
        frame.panel = Some(rows);
        match &mut drawing.screen {
            Screen::Fullscreen(terminal) => {
                terminal.draw(|area| area.render_widget(&frame, area.area()))?;
            }
            Screen::Classic(drawn) => {
                rewrite_inline(drawn, &[], &view::classic_frame(width, height, &frame))?;
            }
        }
        Ok(())
    }

    fn pick_session(
        &mut self,
        console: &mut Console,
        drawing: &mut Drawing,
        line: &str,
    ) -> io::Result<Option<Opened>> {
        let store = sessions::shell_store(&self.workspace);
        let choice = resume::choose_masked(
            console,
            self.boot,
            &self.workspace,
            store
                .as_ref()
                .map(|store| (store, self.conversation.credential_mask())),
            Some(&self.session),
            |saved| self.conversation.preview_model(saved),
            |rows, cursor| resume::draw(self, drawing, rows, cursor),
        )?;
        let selected = choice
            .zip(store)
            .map(|(saved, store)| sessions::open_selected(&store, saved));
        let result = match selected {
            Some(Ok(opened)) => return Ok(Some(opened)),
            Some(Err(why)) => vec![why],
            None => vec!["Resume cancelled".into()],
        };
        self.conversation.command(line, &result);
        self.transcript.push(Entry::Submitted {
            line: line.into(),
            result,
        });
        self.scroll = 0;
        Ok(None)
    }

    fn resume(
        &mut self,
        source: Resume,
        console: &mut Console,
        drawing: &mut Drawing,
    ) -> io::Result<bool> {
        let picked = match &source {
            Resume::Picker(line) => self.pick_session(console, drawing, line)?,
            Resume::Previous(_) | Resume::Argument { .. } => None,
        };
        self.resume_selected(source, picked, |shell, dialog| {
            ask_with(console, shell.boot, dialog, |rows| {
                shell.resume_panel(drawing, rows)
            })
        })
    }

    fn resume_selected(
        &mut self,
        source: Resume,
        picked: Option<Opened>,
        ask: impl FnOnce(&Self, &Dialog) -> io::Result<Answer>,
    ) -> io::Result<bool> {
        let mut opened = match &source {
            Resume::Picker(_) => match picked {
                Some(opened) => opened,
                None => return Ok(false),
            },
            Resume::Previous(id) | Resume::Argument { value: id, .. } => {
                match sessions::try_open_in(
                    self.session_data.clone(),
                    &cli::Reopen::Resume(id.clone()),
                    Opener::Shell,
                    true,
                    &self.workspace,
                    None,
                ) {
                    Ok(opened) => opened,
                    Err(refusal) => {
                        let why = match refusal {
                            sessions::Refusal::NoSuchTitle(value) => {
                                format!("No conversation found with session title: {value}")
                            }
                            _ => sessions::refused(&refusal),
                        };
                        self.transcript
                            .extend(why.lines().map(|row| Entry::Notice(row.into())));
                        self.scroll = 0;
                        return Ok(matches!(source, Resume::Previous(_)));
                    }
                }
            }
        };
        // Keep the old writer until the selected journal is locked, read
        // and approved. Declining drops just the candidate's writer.
        if let Some(provider) = self.conversation.transfer_target(&opened.reopened) {
            if !matches!(ask(self, &Dialog::Transfer(provider))?, Answer::Proceed) {
                return Ok(false);
            }
        }
        match source {
            Resume::Picker(_) | Resume::Argument { .. } => {
                opened.recorder.mark_resumed();
                let (policy, places, service) = shell_permissions(
                    &self.workspace,
                    &self.permissions,
                    &self.approved,
                    opened.reopened.saved_mode,
                    ModeOpening::Picker,
                );
                self.conversation.resume_session(policy, places, service);
            }
            Resume::Previous(_) => {
                self.recall_waiting();
                self.conversation.reset_session();
            }
        }
        self.clear_discovered_skills();
        self.session = opened.id;
        self.conversation.set_session_id(&self.session);
        self.transcript = self
            .conversation
            .open_journal(opened.recorder, &opened.reopened);
        self.conversation
            .session_start(Hook::SessionResume, &mut self.transcript);
        if let Some((_, records)) = &mut self.conversation.mcp_startup {
            *records = opened.reopened.records;
        }
        self.scroll = 0;
        Ok(true)
    }

    fn clear(&mut self, line: String) -> bool {
        let opened = sessions::open_in(
            self.session_data.clone(),
            &cli::Reopen::New,
            Opener::Shell,
            true,
            &self.workspace,
            None,
        )
        .and_then(|mut opened| {
            opened.recorder.protect(self.conversation.credential_mask());
            opened
                .recorder
                .bind_recipient(self.conversation.recipient(true).as_deref());
            opened.recorder.checkpoint_command(&line)?;
            Ok(opened)
        });
        match opened {
            Ok(opened) => {
                let previous = self
                    .conversation
                    .session_kept()
                    .then(|| self.session.clone());
                self.session = opened.id;
                self.conversation.set_session_id(&self.session);
                self.conversation.clear(opened.recorder);
                self.clear_discovered_skills();
                self.conversation.previous = previous;
                self.conversation.command_point(line.clone(), 0);
                self.transcript.clear();
                self.transcript.push(Entry::Submitted {
                    line,
                    result: Vec::new(),
                });
                self.conversation
                    .session_start(Hook::SessionClear, &mut self.transcript);
                self.scroll = 0;
                true
            }
            Err(error) => {
                self.transcript.push(Entry::Submitted {
                    line,
                    result: vec![format!("Couldn't clear conversation: {error}")],
                });
                false
            }
        }
    }

    fn export(&mut self, line: String, filename: &str) {
        if filename.is_empty() {
            let mask = self.conversation.credential_mask();
            self.export = Some(export::Dialog::new(line, &self.transcript, mask));
            return;
        }
        match export::path(&self.workspace, filename) {
            Ok(path) => {
                let result = self.export_to(&path, false);
                self.finish_export(line, &path, result);
            }
            Err(error) => self.export_result(line, export::failed(&error)),
        }
    }

    fn export_content(&self) -> String {
        let model = self.conversation.model_label();
        let mask = self.conversation.credential_mask();
        view::export(&self.shown, model.as_deref(), &self.transcript, mask)
    }

    fn export_to(&self, path: &Path, overwrite: bool) -> io::Result<()> {
        export::save(path, &self.export_content(), overwrite)
    }

    fn export_clipboard(&mut self, line: String, copy: impl FnOnce(&str) -> io::Result<()>) {
        let result = match copy(&self.export_content()) {
            Ok(()) => "Conversation copied to clipboard.".to_owned(),
            Err(error) => export::failed(&error),
        };
        self.export_result(line, result);
    }

    fn finish_export(&mut self, line: String, path: &Path, result: io::Result<()>) {
        let result = match result {
            Ok(()) => format!("Conversation exported to {}", path.display()),
            Err(error) => export::failed(&error),
        };
        self.export_result(line, result);
    }

    fn export_result(&mut self, line: String, result: String) {
        let mask = self.conversation.credential_mask();
        let line = view::export_text(&line, mask);
        let result = vec![view::export_text(&result, mask)];
        self.conversation.command(&line, &result);
        self.transcript.push(Entry::Submitted { line, result });
        self.scroll = 0;
    }

    /// The bundled /debug prompt uses this Session's log, including on subsequent invocations.
    fn debug(&mut self, invocation: Invocation, now: Instant) {
        let just_enabled = self.conversation.debug_log.is_none();
        if just_enabled {
            self.conversation.debug_log = debug_command::SessionLog::start(&self.session);
        }
        let Some(log) = &self.conversation.debug_log else {
            self.transcript.extend(
                self.composer
                    .unknown_command(invocation.typed(), &invocation.args),
            );
            return;
        };
        let body = debug_command::text(&debug_command::Prompt {
            just_enabled,
            log: &log.path,
            issue: &invocation.args,
            settings: [Source::User, Source::Project, Source::Local]
                .map(|source| settings::source_file(&self.workspace, source)),
        });
        let metadata = commands::tags(&invocation.command.name, &invocation.args);
        self.begin_submission();
        self.conversation
            .submit_command(invocation, metadata, body, now, &mut self.transcript);
    }

    fn begin_submission(&mut self) {
        self.scroll = 0;
        self.housekeep();
    }

    /// Runs the housekeeping of the first submitted line, once.
    fn housekeep(&mut self) {
        if let Some(housekeeping) = self.housekeeping.take() {
            housekeeping();
        }
    }

    fn clear_discovered_skills(&mut self) {
        if let Some(skills) = &mut self.skills {
            if !skills.catalog.discovered().is_empty() {
                skills.catalog.clear_discovered();
                self.composer
                    .set_catalog(skills.catalog.clone(), Instant::now());
            }
        }
    }

    /// Replaces the catalog and reports the name changes since the previous load.
    fn refresh_skills(&mut self, fresh: Catalog, line: Option<String>, now: Instant) {
        let Some(skills) = &mut self.skills else {
            return;
        };
        let fresh = self.conversation.refresh_skills(fresh);
        let result = line.map(|line| Entry::Submitted {
            line,
            result: vec![Self::reload_result(&skills.catalog, &fresh)],
        });
        if fresh != skills.catalog {
            self.composer.set_catalog(fresh.clone(), now);
            skills.catalog = fresh;
        }
        self.transcript.extend(result);
    }

    fn reload_result(old: &Catalog, fresh: &Catalog) -> String {
        let old = old.reloadable_prompts();
        let new = fresh.reloadable_prompts();
        let count: usize = new.values().sum();
        let added: usize = new
            .iter()
            .filter(|(name, _)| !old.contains_key(*name))
            .map(|(_, count)| count)
            .sum();
        let removed: usize = old
            .iter()
            .filter(|(name, _)| !new.contains_key(*name))
            .map(|(_, count)| count)
            .sum();
        let changes = match (added, removed) {
            (0, 0) => "none added or removed".to_owned(),
            (added, 0) => format!("{added} added"),
            (0, removed) => format!("{removed} removed"),
            (added, removed) => format!("{added} added, {removed} removed"),
        };
        let noun = if count == 1 { "skill" } else { "skills" };
        format!("Reloaded skills: {count} {noun} available ({changes}).")
    }

    /// PageUp and PageDown move the fullscreen transcript by half its rows, PageUp no further
    /// than its top; Ctrl+End goes back to its bottom (fixtures/terminal/reply-rendering-120x40.json,
    /// reply-rendering-80x24.json and three-prompts-120x40.json).
    fn page(&mut self, key: Key, width: usize, height: usize) -> bool {
        let (_, frame) = self.frame(None, width, height);
        let panel = frame.panel.is_some();
        let Some((rows, limit)) = frame.scroll_bounds(width, height) else {
            let Some(full) = self.conversation.list_rows(width) else {
                return false;
            };
            let limit = full.len().saturating_sub(height);
            let visible = frame.panel.as_deref().unwrap_or_default();
            if limit == 0 || (self.list_start.is_none() && full == visible) {
                return false;
            }
            let first = self.list_start.unwrap_or_else(|| {
                let focus =
                    |rows: &[String]| rows.iter().position(|s| s.contains('❯')).unwrap_or(0);
                focus(&full).saturating_sub(focus(visible))
            });
            self.list_start = key.scroll(first, height, limit);
            return true;
        };
        let offset = if panel {
            &mut self.panel_scroll
        } else {
            &mut self.scroll
        };
        let start = limit.saturating_sub(*offset);
        *offset = limit - key.scroll(start, rows, limit).unwrap_or(limit);
        true
    }

    /// Takes the running Turn's events at `now`, reporting whether any were taken.
    fn tick(&mut self, now: Instant) -> bool {
        let took = self.poll(now, false);
        self.drain_queue(now);
        took
    }

    fn poll(&mut self, now: Instant, input_pending: bool) -> bool {
        if let Some(done) = self.conversation.poll_stop(
            now,
            &mut self.transcript,
            &mut self.queue,
            &mut self.composer,
        ) {
            return done;
        }
        let took =
            self.conversation
                .poll(now, &mut self.transcript, &mut self.queue, input_pending);
        if let Some(mut draft) = self.conversation.blocked_draft.take() {
            if !self.composer.draft().is_empty() {
                draft = draft::Draft::join(&[draft, self.composer.draft().clone()]);
            }
            self.composer.restore(draft, None);
        }
        if let Some(prompt) = self.conversation.restored_prompt.take() {
            self.composer.restore_prompt(&prompt);
            self.scroll = 0;
        }
        self.tick_skills(now);
        took
    }

    fn has_prompts(&self) -> bool {
        self.queue
            .iter()
            .any(|effect| matches!(effect, Effect::Submit(_)))
    }

    fn recall_waiting(&mut self) {
        let queue = &mut self.queue;
        let mut prompts = Vec::new();
        queue.retain_mut(|effect| match effect {
            Effect::Submit(line) => {
                prompts.push(std::mem::take(line));
                false
            }
            _ => true,
        });
        if !prompts.is_empty() {
            self.conversation.recalled_prompts();
            self.conversation.queue_paused = false;
            if !self.composer.draft().is_empty() {
                prompts.push(self.composer.draft().clone());
            }
            self.composer.restore(draft::Draft::join(&prompts), None);
        }
    }

    fn tick_skills(&mut self, now: Instant) {
        while let Some(update) = self.skills.as_mut().and_then(Skills::update) {
            match update {
                Update::Catalog(fresh, line) => self.refresh_skills(fresh, line, now),
                Update::Checked {
                    invocation,
                    transfer,
                    expanded,
                } => {
                    if transfer {
                        self.conversation.answer_command_transfer(expanded.is_ok());
                    }
                    match expanded {
                        Ok((metadata, body)) => {
                            self.begin_submission();
                            self.conversation.submit_command(
                                invocation,
                                metadata,
                                body,
                                now,
                                &mut self.transcript,
                            );
                        }
                        Err(CommandRefusal::Missing) => {
                            self.transcript.extend(
                                self.composer
                                    .unknown_command(invocation.typed(), &invocation.args),
                            );
                        }
                        Err(CommandRefusal::Replaced) => {
                            self.transcript.extend(Composer::replaced_command(
                                invocation.typed(),
                                &invocation.args,
                            ));
                        }
                    }
                }
            }
        }
    }

    /// The shell's ending when the user exits: status 0, and how to resume the Session once its
    /// journal keeps it, on a screen `columns` wide; a Session that kept nothing gets no hint
    /// (fixtures/terminal/exit-paths.json).
    fn exit(&self, columns: usize) -> Ending {
        Ending {
            message: match self.conversation.session_kept() {
                true => resume_hint(&self.session, &self.resume_flags, columns),
                false => Vec::new(),
            },
            ..quit(0)
        }
    }

    fn input_step<T>(&mut self, now: Instant, dispatch: impl FnOnce(&mut Self) -> T) -> T {
        // A key belongs to the pending screen that was drawn before next().
        if self.conversation.rewind_open() && self.conversation.busy() {
            let effects = dispatch(self);
            self.tick(now);
            effects
        } else {
            // Poll before the key, but leave waiting prompts until the whole read is handled.
            self.poll(now, true);
            dispatch(self)
        }
    }

    fn console_input(
        &mut self,
        console: &Console,
        input: Input,
        now: Instant,
        width: usize,
        height: usize,
    ) -> Vec<Effect> {
        let cancel = input.cancels();
        if !cancel
            && self.conversation.rewind_open()
            && (console.before_prompt() || self.conversation.undrawn_prompt())
        {
            return Vec::new();
        }
        if let Some(frame) = self.conversation.history_frame() {
            if !cancel
                && (console.before_prompt()
                    || frame == PromptFrame::Pending
                    || (frame == PromptFrame::Clipped && !input.paging()))
            {
                return Vec::new();
            }
        }
        let earlier = console.before_prompt().then_some(console.input_frame);
        let at = if input == Input::Key(Key::CtrlC) {
            console.last_read
        } else {
            now
        };
        let effects = self.take_console_input(earlier, console.typing(), input, at, width, height);
        if console.read_complete() {
            self.conversation.finish_move(AfterMove::Continue);
            self.tick(now);
        }
        effects
    }

    fn take_console_input(
        &mut self,
        before_prompt: Option<u64>,
        typing: bool,
        input: Input,
        now: Instant,
        width: usize,
        height: usize,
    ) -> Vec<Effect> {
        self.composer.set_typing(typing);
        self.read_input(before_prompt, input, now, width, height)
    }

    /// Ownership of prompt input transfers only after the writer has published
    /// the frame. A queued batch can postpone the transfer.
    fn publish_prompt(
        &mut self,
        publish: impl FnOnce(&mut Self) -> io::Result<Option<u64>>,
    ) -> io::Result<()> {
        if let Some(frame) = publish(self)? {
            self.conversation.drawn_at(frame);
        }
        Ok(())
    }

    fn draw_prompt(
        &mut self,
        console: &mut Console,
        drawing: &mut Drawing<impl Backend>,
    ) -> io::Result<()> {
        if let Some(previous) = self.conversation.history_frame() {
            console.cancel_prompt_wait();
            if console.take_resize() {
                drawing.invalidate()?;
            }
            let last_size = drawing.shown.as_ref().map(|shown| shown.size);
            self.draw(drawing)?;
            let shown = drawing.shown.as_ref().unwrap();
            let (width, height) = shown.size;
            // Classic leaves the cursor on a blank line below the panel.
            let spare = usize::from(matches!(drawing.screen, Screen::Classic(_)));
            let fits = shown
                .panel
                .as_ref()
                .is_some_and(|rows| history_fits(rows, width, height.saturating_sub(spare)));
            let frame = if fits {
                PromptFrame::Visible
            } else {
                PromptFrame::Clipped
            };
            if previous != frame || last_size != Some(shown.size) {
                console.history_frame()?;
                self.conversation.prompt_frame(frame);
            }
        } else {
            self.publish_prompt(|shell| {
                console
                    .draw_prompt(|| {
                        // A covering panel may have opened and closed within one batch.
                        drawing.shown = None;
                        shell.draw(drawing).map(|_| ())
                    })
                    .map(|drawn| drawn.then_some(console.frame))
            })?;
        }
        Ok(())
    }

    /// Draw and handle one event. The outer loop applies effects that need
    /// the real console or persistent state.
    fn read_effects(
        &mut self,
        console: &mut Console,
        drawing: &mut Drawing<impl Backend>,
        first: &mut bool,
    ) -> io::Result<Option<(usize, Vec<Effect>)>> {
        if let Some(at) = console.dialog_interrupt.take() {
            if self.composer.interrupt(at, true) {
                return Ok(Some((drawing.size()?.0, vec![Effect::Exit])));
            }
        }
        // Keys read in one batch, such as text typed in one write, are drawn once, after the
        // last: the menu a '/' would open is not drawn for a whole command line, and a
        // permission prompt the Turn opens during the batch takes none of its keys.
        self.conversation.show_waiting_prompt();
        if self.export.is_none()
            && (self.conversation.undrawn_prompt() || self.conversation.history_frame().is_some())
        {
            self.draw_prompt(console, drawing)?;
            if self.conversation.history_frame().is_some() {
                *first = false;
            }
        } else {
            console.cancel_prompt_wait();
            if *first || !console.queued() {
                if self.draw(drawing)? {
                    console.progress_drawn()?;
                }
                if *first {
                    console.first_frame()?;
                    *first = false;
                }
            }
        }
        let deadline = [
            self.composer.deadline(),
            self.conversation.deadline(Instant::now()),
        ]
        .into_iter()
        .flatten()
        .min();
        let event = self.boot.next(console, deadline)?;
        let now = Instant::now();
        // A lone ESC can still cancel the summary, even if a wake or an
        // earlier key in the same read reaches us before the hold expires.
        let defer_summary = self.conversation.rewind_open()
            && self.conversation.operation_pending()
            && !self.conversation.undrawn_prompt()
            && console.holding_escape();
        if !defer_summary && !matches!(event, Some(Event::Input(_))) {
            if console.read_complete() {
                self.tick(now);
            } else {
                self.poll(now, true);
            }
        }
        match event {
            None => self.composer.expire(now),
            Some(Event::Resize) => {
                if self.conversation.history_frame().is_some() {
                    drawing.invalidate()?;
                } else {
                    drawing.shown = None;
                }
                self.conversation.renderer_changed();
            }
            Some(Event::Input(input)) => {
                let escape_for_turn = self.conversation.turn_running()
                    && !self.conversation.modal()
                    && !self.composer.shortcuts
                    && self.export.is_none()
                    && input == Input::Key(Key::Esc);
                let dispatch = |shell: &mut Self| {
                    if escape_for_turn && !shell.conversation.turn_running() {
                        shell.drain_queue(now);
                        return Ok(None);
                    }
                    let (width, height) = drawing.size()?;
                    if !input.cancels()
                        && shell.conversation.history_frame().is_some()
                        && (console.take_resize()
                            || drawing.shown.as_ref().map(|s| s.size) != Some((width, height)))
                    {
                        drawing.invalidate()?;
                        return Ok(None);
                    }
                    let effects = shell.console_input(console, input, now, width, height);
                    if shell.conversation.history_frame().is_none() {
                        console.end_history();
                    }
                    Ok(Some((width, effects)))
                };
                return if defer_summary {
                    dispatch(self)
                } else {
                    self.input_step(now, dispatch)
                };
            }
        }
        Ok(None)
    }

    /// Runs the composer until it exits.
    fn run(
        &mut self,
        console: &mut Console,
        renderer: Renderer,
        picked: bool,
        mut initial_prompt: Option<String>,
    ) -> io::Result<Ending> {
        let mut drawing = self.open(console, renderer, None)?;
        // On launch the restored entries have never been printed on the classic
        // screen. Switching renderers later keeps the current transcript position.
        drawing.printed = 0;
        let mut first = picked;
        let mut title = None;
        loop {
            if title != self.conversation.session_title {
                title.clone_from(&self.conversation.session_title);
                let name = title.as_deref().unwrap_or(view::PRODUCT);
                let safe = name.replace(char::is_control, "");
                terminal::write(&format!("\x1b]0;✳ {safe}\x07"))?;
            }
            let rewinding = self.conversation.rewind_open();
            let input = if let Some(prompt) = initial_prompt.take() {
                let (width, height) = drawing.size()?;
                self.composer.restore_prompt(&prompt);
                let effects =
                    self.read_input(None, Input::Key(Key::Enter), Instant::now(), width, height);
                Some((width, effects))
            } else {
                self.read_effects(console, &mut drawing, &mut first)?
            };
            if let Some((width, effects)) = input {
                for effect in effects {
                    match effect {
                        Effect::History(text) => {
                            let _ = history::append(
                                &text.text(),
                                text.pastes(),
                                &self.workspace,
                                &self.session,
                            );
                        }
                        Effect::BackslashReturn => {
                            let _ = profile::record_backslash_return();
                        }
                        Effect::Exit => return Ok(self.exit(width)),
                        Effect::EditDraft if self.conversation.edit_other(console) => {
                            drawing.invalidate()?
                        }
                        Effect::EditDraft
                        | Effect::EditPlan
                        | Effect::Clear(_)
                        | Effect::Resume(_)
                        | Effect::Redraw => {
                            if effect == Effect::EditDraft {
                                let text = self.composer.draft().text();
                                let result = editor::edit_draft(console, &text);
                                self.composer.edited(result, Instant::now());
                                drawing.invalidate()?;
                            } else if effect == Effect::EditPlan {
                                let Some(dialog) = self.conversation.plan_dialog() else {
                                    continue;
                                };
                                let Some(path) = dialog.editor_path() else {
                                    continue;
                                };
                                let result = editor::edit(console, path);
                                dialog.edited(result, Instant::now());
                                drawing.invalidate()?;
                            } else if let Effect::Resume(source) = effect {
                                let picker = !matches!(source, Resume::Previous(_));
                                let switched = self.resume(source, console, &mut drawing)?;
                                drawing.shown = None;
                                first = picker || !switched;
                                if picker && matches!(drawing.screen, Screen::Fullscreen(_)) {
                                    self.composer.post_effort(None);
                                }
                                if !switched {
                                    continue;
                                }
                            } else if let Effect::Clear(line) = effect {
                                if !self.clear(line) {
                                    continue;
                                }
                            }
                            drawing.shown = None;
                            if matches!(drawing.screen, Screen::Classic(_)) {
                                terminal::write("\x1b[2J\x1b[H")?;
                                drawing = self.open(console, Renderer::Classic, drawing.message)?;
                                drawing.printed = 0;
                            }
                        }
                        Effect::Switch(target, command) => {
                            drawing = self.switch(console, drawing, target, &command)?;
                        }
                        // The shell's own effects were taken in `input`.
                        Effect::Transcript(_)
                        | Effect::Submit(_)
                        | Effect::Effort { .. }
                        | Effect::Compact { .. }
                        | Effect::Context { .. }
                        | Effect::Memory
                        | Effect::Help(..)
                        | Effect::Usage
                        | Effect::Status
                        | Effect::PluginPanel(_)
                        | Effect::Hooks
                        | Effect::Tasks
                        | Effect::Mcp
                        | Effect::SkillPanel(_)
                        | Effect::Rewind
                        | Effect::Rename(..)
                        | Effect::Export { .. }
                        | Effect::SubmitCommand(_)
                        | Effect::ReloadSkills(_)
                        | Effect::Login { .. }
                        | Effect::Logout { .. }
                        | Effect::Model { .. }
                        | Effect::Permissions { .. }
                        | Effect::AddDirectory { .. } => {}
                    }
                }
            }
            // A completed summary replaces rows already printed above the inline frame.
            if rewinding
                && self.conversation.summary_notice.is_some()
                && matches!(drawing.screen, Screen::Classic(_))
            {
                terminal::write("\x1b[2J\x1b[H")?;
                drawing = self.open(console, Renderer::Classic, drawing.message)?;
                drawing.printed = 0;
            }
            // Such as the @ list's notice that its index could not be read.
            self.transcript.extend(self.composer.take_notices());
        }
    }

    /// Opens `renderer`: the alternate screen for the fullscreen one, after recording this
    /// launch in the boot record; the header printed on the main screen for the classic one.
    fn open(
        &mut self,
        console: &mut Console,
        renderer: Renderer,
        message: Option<&'static str>,
    ) -> io::Result<Drawing> {
        let screen = match renderer {
            Renderer::Fullscreen => {
                self.boot.arm();
                console.enter_alternate()?;
                Screen::Fullscreen(Box::new(Terminal::new(backend())?))
            }
            Renderer::Classic => {
                console.start_inline()?;
                let (width, _) = size()?;
                let mut text = String::new();
                let model = self.conversation.model_label();
                let startup = self.conversation.startup();
                let header = view::classic_header(
                    width,
                    &self.shown,
                    message,
                    model.as_deref(),
                    self.info.as_deref(),
                    startup.as_deref(),
                );
                for row in header {
                    text.push_str(&row);
                    text.push_str("\r\n");
                }
                terminal::write(&text)?;
                Screen::Classic(0)
            }
        };
        Ok(Drawing {
            screen,
            message,
            shown: None,
            printed: self.transcript.len(),
        })
    }

    /// /tui: records the renderer in the user settings and switches to it. /tui fullscreen
    /// also clears the strikes and turns fullscreen back on.
    fn switch(
        &mut self,
        console: &mut Console,
        drawing: Drawing,
        target: Renderer,
        command: &str,
    ) -> io::Result<Drawing> {
        let _ = settings::set_user_renderer(target);
        if target == Renderer::Fullscreen {
            let _ = profile::change_boot_record(|record| record.reset());
        }
        match (drawing.screen, target) {
            (Screen::Fullscreen(terminal), Renderer::Classic) => {
                drop(terminal);
                console.leave_alternate()?;
                self.boot.end();
                self.open(console, Renderer::Classic, Some(view::CLASSIC_ON))
            }
            (Screen::Classic(mut drawn), Renderer::Fullscreen) => {
                // The comparator relaunches itself here. The main screen keeps its last classic
                // frame: the command echoed above the emptied composer, and a blank row below the
                // cursor, as its exit and the new process's start leave it.
                let (width, height) = size()?;
                let (_, frame) = self.frame(drawing.message, width, height);
                let rows = view::classic_frame(width, height, &frame);
                rewrite_inline(&mut drawn, &view::echo(command), &rows)?;
                terminal::write(terminal::SPARE_ROW)?;
                self.open(console, Renderer::Fullscreen, Some(view::FULLSCREEN_ON))
            }
            // /tui naming the renderer that is running stays in it and says so
            // (fixtures/terminal/tui-noops-120x40.json).
            (screen, _) => {
                let name = match target {
                    Renderer::Fullscreen => "fullscreen",
                    Renderer::Classic => "classic",
                };
                self.transcript.push(view::already_using(command, name));
                Ok(Drawing { screen, ..drawing })
            }
        }
    }

    /// What the composer shows on a screen `width` columns wide and `height` rows high, and its
    /// frame.
    fn frame(
        &self,
        message: Option<&'static str>,
        width: usize,
        height: usize,
    ) -> (Shown, Frame<'_>) {
        let mut plan = None;
        let (panel, panel_cursor, panel_inverse) = match &self.export {
            Some(dialog) => {
                let (rows, cursor) = dialog.rows(width);
                (Some(rows), cursor, None)
            }
            None => (
                self.conversation.panel_rows(width, height, &mut plan),
                self.conversation.panel_cursor(width, height),
                self.conversation.panel_inverse(width),
            ),
        };
        let list = self
            .list_start
            .and_then(|start| Some((start, self.conversation.list_rows(width)?)));
        let (mut panel, panel_cursor, panel_inverse) = match list {
            Some((start, rows)) => {
                let start = start.min(rows.len().saturating_sub(height));
                let rows = rows.into_iter().skip(start).take(height).collect();
                let inverse =
                    panel_inverse.and_then(|(y, x, n)| Some((y.checked_sub(start)?, x, n)));
                let cursor = panel_cursor.and_then(|(y, x)| Some((y.checked_sub(start)?, x)));
                (Some(rows), cursor, inverse)
            }
            _ => (panel, panel_cursor, panel_inverse),
        };
        if let (Some(rows), Some(hint)) = (&mut panel, self.composer.interrupt_hint()) {
            rows.push(hint.to_owned());
        }
        let mut group = self.conversation.group(Instant::now(), width);
        let mut placeholder = self.conversation.placeholder();
        let mut queued = false;
        for effect in &self.queue {
            let line = match effect {
                Effect::Submit(line) => line.echo(),
                // Show the queued menu command without exposing login arguments
                // or treating it as a prompt for the model.
                Effect::Login { line, .. } if line == "/login" => line.clone(),
                _ => continue,
            };
            queued = true;
            let rows = group.get_or_insert_default();
            if !rows.is_empty() {
                rows.push(String::new());
            }
            rows.extend(
                Entry::Submitted {
                    line,
                    result: Vec::new(),
                }
                .rows(width),
            );
        }
        if queued && self.conversation.mcp_startup.is_none() {
            placeholder = Some("Press up to edit queued messages");
            if panel.is_none() {
                group
                    .get_or_insert_default()
                    .push("  ⎿  Queued · ctrl+x ctrl+s to send now".into());
            }
        }
        let agent = self.conversation.agent_view();
        let mut agent_hint = None;
        let mut spinner = self.conversation.spinner(Instant::now());
        if let Some(task) = agent {
            if let Some(child) = &task.launched {
                let kind = conversation::web_permission_text(&child.kind, false);
                agent_hint = Some(format!("Message @{kind}…"));
                let prompt = conversation::web_permission_text(&child.prompt, true);
                let mut rows = vec!["› From main".into()];
                rows.extend(wrap::hard(&format!("❯ {prompt}"), width));
                if let Some(end) = &child.end {
                    spinner = None;
                    rows.push(String::new());
                    let text = match end {
                        Ok(report) => &report.text,
                        Err(why) => why,
                    };
                    rows.extend(
                        Entry::Reply(conversation::web_permission_text(text, true).into_owned())
                            .rows(width),
                    );
                } else {
                    let elapsed = conversation::duration(task.shell.started.elapsed());
                    spinner = Some(format!("✽ Working… ({elapsed})"));
                }
                group = Some(rows);
            }
        }
        let mut shown = Shown {
            size: (width, height),
            transcript: self.transcript.len(),
            draft: DraftView::new(self.composer.draft(), width)
                .with_hint(self.composer.hint())
                .with_history(self.composer.history_label())
                .with_name(self.conversation.session_name.clone())
                .with_placeholder(agent_hint.as_deref().or(placeholder)),
            menu: self.composer.menu(),
            notice: self
                .conversation
                .summary_notice
                .map(str::to_owned)
                .or_else(|| self.composer.notice())
                .or_else(|| self.conversation.dismissal()),
            footer: self
                .composer
                .footer()
                .map(str::to_owned)
                .or_else(|| self.mode_footer(width))
                .or_else(|| self.interrupt_hint().map(str::to_owned)),
            shortcuts: self.composer.shortcuts,
            model: self.conversation.model_label(),
            startup: self.conversation.startup(),
            spinner,
            scroll: if panel.is_some() {
                self.panel_scroll
            } else {
                self.scroll
            },
            panel,
            panel_cursor,
            panel_inverse,
            detailed: self.conversation.detailed(),
            group,
        };
        shown.draft.agent = agent.map(|task| {
            conversation::web_permission_text(&task.shell.description, false).into_owned()
        });
        let frame = Frame {
            workspace: &self.shown,
            message,
            transcript: if agent.is_some() {
                &[]
            } else {
                &self.transcript
            },
            draft: shown.draft.clone(),
            menu: shown.menu.clone(),
            notice: shown.notice.clone(),
            footer: shown.footer.clone(),
            shortcuts: shown.shortcuts.then_some(view::SHORTCUTS),
            model: shown.model.clone(),
            info: self.info.clone(),
            startup: shown.startup.clone(),
            spinner: shown.spinner.clone(),
            panel: shown.panel.clone(),
            plan,
            panel_cursor: shown.panel_cursor,
            panel_inverse: shown.panel_inverse,
            detailed: shown.detailed,
            scroll: shown.scroll,
            group: shown.group.clone(),
        };
        (shown, frame)
    }

    /// The footer's hint while a Turn runs with an empty draft: Esc interrupts it; with a draft
    /// the comparator leaves it out (fixtures/terminal/retry-before-stream-120x40.json,
    /// esc-with-draft-120x40.json and draft-during-retry-wait-120x40.json).
    fn interrupt_hint(&self) -> Option<&'static str> {
        (self.conversation.busy() && self.composer.draft().is_empty())
            .then_some("  esc to interrupt")
    }

    /// The mode label stays with a draft (fixtures/authorization/turn-keys-120x40.json,
    /// k-early-1). Only an empty draft shows hints, with Esc while a Turn runs
    /// (fixtures/authorization/mode-cycle-no-auto-120x40.json,
    /// settings/permission-default-mode-and-bypass-120x40.json,
    /// terminal/classic-stream-and-esc-120x40.json).
    fn mode_footer(&self, width: usize) -> Option<String> {
        let empty = self.composer.draft().is_empty();
        let busy = self.conversation.busy() && empty;
        let footer = match (self.conversation.mode(), busy) {
            (Mode::Default, _) => return Some(self.conversation.shell_footer(empty, width)),
            (Mode::BypassPermissions, false) => "  ⏵⏵ bypass permissions on (shift+tab to cycle)",
            (Mode::BypassPermissions, true) => {
                "  ⏵⏵ bypass permissions on (shift+tab to cycle) · esc to interrupt"
            }
            (Mode::AcceptEdits, false) => "  ⏵⏵ accept edits on (shift+tab to cycle)",
            (Mode::AcceptEdits, true) => {
                "  ⏵⏵ accept edits on (shift+tab to cycle) · esc to interrupt"
            }
            (Mode::Plan, false) => "  ⏸ plan mode on (shift+tab to cycle)",
            (Mode::Plan, true) => "  ⏸ plan mode on (shift+tab to cycle) · esc to interrupt",
            (Mode::DontAsk, false) => "  ⏵⏵ don't ask on (shift+tab to cycle)",
            (Mode::DontAsk, true) => "  ⏵⏵ don't ask on (shift+tab to cycle) · esc to interrupt",
        };
        Some(footer.to_owned())
    }

    /// Draws the composer when anything it shows changed. The screen then shows any open panel,
    /// which takes keys from then on: a permission prompt opened by the Turn's events, which the
    /// loop takes just before the key it read, never takes a key read before it was drawn.
    /// Returns true on the first frame showing the current command's Ctrl+B hint.
    fn draw(&mut self, drawing: &mut Drawing<impl Backend>) -> io::Result<bool> {
        self.draw_with(drawing, size, rewrite_inline)
    }

    fn draw_with(
        &mut self,
        drawing: &mut Drawing<impl Backend>,
        mut size: impl FnMut() -> io::Result<(usize, usize)>,
        rewrite_inline: impl FnOnce(&mut usize, &[String], &[String]) -> io::Result<()>,
    ) -> io::Result<bool> {
        self.sync_effort_levels();
        let (width, height) = match drawing.screen {
            Screen::Fullscreen(_) => drawing.size()?,
            Screen::Classic(_) => size()?,
        };
        // A panel replaces the composer. Launch dialogs don't spend its ten seconds.
        if self.export.is_some() || self.conversation.modal() {
            self.composer.post_effort(None);
        } else if self.first_composer {
            self.first_composer = false;
            self.composer.post_effort(self.conversation.effort_notice());
        }
        let (mut shown, frame) = self.frame(drawing.message, width, height);
        if drawing.shown.as_ref() == Some(&shown) {
            return Ok(false);
        }
        let mut offered = false;
        let mut painted = (width, height);
        match &mut drawing.screen {
            Screen::Fullscreen(terminal) => {
                let drawn = terminal.draw(|area| {
                    let rect = area.area();
                    painted = (usize::from(rect.width), usize::from(rect.height));
                    area.render_widget(&frame, rect);
                })?;
                // A menu, small screen or scroll position can hide the group's last row.
                let hint = conversation::MOVE_HINT;
                if shown
                    .group
                    .as_ref()
                    .and_then(|rows| rows.last())
                    .is_some_and(|row| row == hint)
                    && drawn.buffer.content.chunks(width.max(1)).any(|row| {
                        row.iter()
                            .take(hint.len())
                            .flat_map(|cell| cell.symbol().chars())
                            .eq(hint.chars())
                    })
                {
                    offered = self.conversation.move_drawn();
                }
                self.boot.drawn(Instant::now());
            }
            Screen::Classic(drawn) => {
                // New transcript entries are printed above the frame, a blank row after each.
                let printed: Vec<String> = self.transcript[drawing.printed..]
                    .iter()
                    .filter(|entry| !matches!(entry, Entry::Summary(_) | Entry::ToolError(_)))
                    .flat_map(|entry| {
                        let mut rows = entry.rows(width);
                        rows.push(String::new());
                        rows
                    })
                    .collect();
                let rows = view::classic_frame(width, height, &frame);
                rewrite_inline(drawn, &printed, &rows)?;
                // Classic has no second layout pass, but the console may
                // have resized while the inline rows were being written.
                if let Some(plan) = &frame.plan {
                    painted = size()?;
                    if painted != (width, height) {
                        plan.rendered(0, painted.0, painted.1);
                    }
                }
                drawing.printed = self.transcript.len();
            }
        }
        if self.conversation.history_frame().is_some() {
            shown.size = painted;
        }
        drawing.shown = (painted == shown.size).then_some(shown);
        Ok(offered)
    }
}

/// Rewrites a classic frame of `drawn` rows, which ends above the cursor, as `printed`, rows that
/// stay above the frame from then on, and the frame's new `rows`. The cursor ends on the row below
/// them, and `drawn` becomes the frame's new height.
fn rewrite_inline(drawn: &mut usize, printed: &[String], rows: &[String]) -> io::Result<()> {
    let mut text = String::new();
    if *drawn > 0 {
        text.push_str(&format!("\x1b[{drawn}A"));
    }
    text.push('\r');
    for row in printed.iter().chain(rows) {
        text.push_str("\x1b[2K");
        text.push_str(row);
        text.push_str("\r\n");
    }
    if printed.len() + rows.len() < *drawn {
        text.push_str("\x1b[J");
    }
    *drawn = rows.len();
    terminal::write(&text)
}

/// The screen's columns and rows.
fn size() -> io::Result<(usize, usize)> {
    // Scripted consoles also run in test processes without a terminal.
    #[cfg(test)]
    if !std::io::IsTerminal::is_terminal(&io::stdout()) {
        return Ok((120, 40));
    }
    let (width, height) = crossterm::terminal::size()?;
    Ok((usize::from(width), usize::from(height)))
}

/// The console's backend, which clears what the console draws of a joined emoji past its cells.
fn backend() -> Joined<CrosstermBackend<Stdout>> {
    Joined::new(CrosstermBackend::new(io::stdout()))
}

#[cfg(test)]
mod tests;
