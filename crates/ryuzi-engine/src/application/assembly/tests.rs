use std::cell::RefCell;
use std::io;

use super::*;
use crate::adapters::output::credentials::Memory;
use crate::adapters::output::opencode::OpenCode;
use crate::adapters::output::recording::Recording as Listing;
use crate::application::chat::{Refused, StoreError};
use crate::application::combo::{parse_combos, Combo};
use crate::application::hooks::{self, Blocked, Input, Progress, Responses, Verdict};
use crate::application::model::{ModelSources, Origin};
use crate::application::retry::Interrupt;
use crate::application::session::{Recorder, Unsaved};
use crate::application::tools::search::{FileHits, FileQuery, Found, LineQuery, SearchResult};
use crate::application::tools::{
    judged, question, run_with_hooks, unanswered_text, Answer, Cancel, Inquiry, ShellCommand,
    ShellRun, Step,
};
use crate::domain::action::{Content, ToolUse};
use crate::domain::model::{ModelRef, Unresolved};
use crate::domain::permission::{Ask, Mode};
use crate::domain::plugin::{Enabled, Scope};
use crate::domain::turn::{Reply, Timeline, Usage};

const WORKSPACE: &str = r"D:\p\ws";

/// Effects that hold nothing: a shell that is never reached, and no file.
struct Bare;

impl Effects for Bare {
    fn has_shell(&self) -> bool {
        true
    }
    fn bash(&mut self, _: &ShellCommand<'_>, _: &Cancel) -> Result<ShellRun, String> {
        Err("no shell here".into())
    }
    fn read(&mut self, _: &Path) -> io::Result<Vec<u8>> {
        Err(io::ErrorKind::NotFound.into())
    }
    fn open_read(&mut self, _: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
        Err(io::ErrorKind::NotFound.into())
    }
    fn write(&mut self, _: &Path, _: &[u8]) -> io::Result<()> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
    fn exists(&self, _: &Path) -> bool {
        false
    }
    fn is_dir(&self, _: &Path) -> bool {
        false
    }
    fn resolved(&self, _: &Path) -> Option<PathBuf> {
        None
    }
    fn bash_path(&self, path: &Path, _: bool) -> Option<PathBuf> {
        Some(path.to_owned())
    }
    fn find_files(&mut self, _: &FileQuery) -> Result<SearchResult<Found>, String> {
        Err("no files here".into())
    }
    fn search(&mut self, _: &LineQuery) -> Result<SearchResult<FileHits>, String> {
        Err("no files here".into())
    }
}

struct NoHooks;

impl PromptHooks for NoHooks {
    fn run(
        &mut self,
        _: &Input<'_>,
        _: &Interrupt,
        _: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Responses, Blocked> {
        Ok(Responses::default())
    }
}

/// Files in memory: the withheld hooks the hook files report, and what each port was asked.
#[derive(Default)]
struct Files {
    user_agents: Vec<Agent>,
    withheld: Vec<(&'static str, usize)>,
    hooks_read: RefCell<Vec<(Entrypoint, bool)>>,
    labels: RefCell<Vec<(String, bool)>>,
}

impl Folders for Files {
    fn home(&self) -> Option<PathBuf> {
        None
    }
    fn is_dir(&self, _: &Path) -> bool {
        true
    }
    fn tool_results(&self, workspace: &Path, session: &str) -> Option<PathBuf> {
        Some(workspace.join("results").join(session))
    }
}

impl HookFiles for Files {
    fn read(
        &self,
        entrypoint: Entrypoint,
        _: &Path,
        trusted: bool,
        _: &Inventory,
    ) -> (Box<dyn PromptHooks + Send>, Vec<(&'static str, usize)>) {
        self.hooks_read.borrow_mut().push((entrypoint, trusted));
        (Box::new(NoHooks), self.withheld.clone())
    }
}

impl AgentFiles for Files {
    fn user(&self) -> Vec<Agent> {
        self.user_agents.clone()
    }
    fn project(&self, _: &Path) -> Vec<Agent> {
        Vec::new()
    }
}

impl InstructionFiles for Files {
    fn read(
        &self,
        label: &str,
        _: &Path,
        _: &SystemOptions,
        _: &[PathBuf],
        _: &[PathBuf],
        offers_bash: bool,
    ) -> (
        Context,
        Option<Box<dyn Attachments + Send>>,
        Vec<Instruction>,
    ) {
        self.labels
            .borrow_mut()
            .push((label.to_owned(), offers_bash));
        (Context::default(), None, Vec::new())
    }
}

impl Files {
    fn ports<'a>(&'a self, servers: &'a mut Servers) -> Ports<'a> {
        Ports {
            folders: self,
            hooks: self,
            agents: self,
            instructions: self,
            tool_servers: servers,
        }
    }
}

const TURNS: driver::Environment = driver::Environment {
    auto_compact: |_| Default::default(),
    stop_block_cap: || hooks::STOP_BLOCK_CAP,
    turn_start: || 1,
    turn_end: |_| {},
    request: |_| {},
};

fn no_environment(_: &str) -> Option<String> {
    None
}

/// Print mode's launch inputs in `WORKSPACE`, trusted or not, with `plugins`.
fn print_inputs(trusted: bool, plugins: &Inventory) -> Inputs<'_> {
    Inputs {
        turns: TURNS,
        entrypoint: Entrypoint::Print,
        workspace: PathBuf::from(WORKSPACE),
        added: Vec::new(),
        approved: Vec::new(),
        sources: Vec::new(),
        trusted,
        project_values: ProjectValues::default(),
        web_search: web_search::Service::default(),
        permissions: Launch::default(),
        reopen: &Reopen::New,
        saved_mode: None,
        system: SystemOptions::default(),
        plugins,
        agent_turns: None,
        agents: Default::default(),
        subagent_defaults: Default::default(),
        discard_outputs: true,
        skills: None,
        environment: &no_environment,
        tool_servers: ServerInputs {
            start: Start::Blocking,
            strict: false,
            disabled: Vec::new(),
        },
        provider_access: Box::new(|| Ok(access(Vec::new()))),
        journal: None,
        workflows: Default::default(),
        command_diffs: None,
    }
}

fn names(actions: &Actions<Bare>) -> Vec<&'static str> {
    actions.listed().into_iter().map(|tool| tool.name).collect()
}

fn reply(content: Vec<Content>, stop: &str) -> Reply {
    let now = std::time::Instant::now();
    Reply {
        model: "m".into(),
        text: String::new(),
        stop_reason: Some(stop.into()),
        refused: false,
        usage: Usage::default(),
        timeline: Timeline {
            sent: now,
            first_event: now,
            first_text: None,
            finished: now,
        },
        requests: 1,
        after: None,
        cut_call: false,
        content,
    }
}

#[test]
fn print_modes_session_offers_no_question_tool_and_refuses_an_asking_bash_call() {
    let files = Files::default();
    let plugins = Inventory::default();
    let (session, _) = open(
        print_inputs(true, &plugins),
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut Servers::default()),
    )
    .unwrap();
    let mut actions = session.actions.lock().unwrap();
    let listed = names(&actions);
    for name in [question::SPEC.name, "EnterPlanMode", "ExitPlanMode"] {
        assert!(!listed.contains(&name), "{name} in {listed:?}");
        assert!(!actions.available(name), "{name}");
    }
    let bash = ToolUse {
        id: "b".into(),
        name: "Bash".into(),
        input: serde_json::json!({"command": "touch .ryuzi/settings.json"})
            .as_object()
            .unwrap()
            .clone(),
    };
    let mut replies = [
        reply(vec![Content::ToolUse(bash)], "tool_use"),
        reply(vec![Content::Text("Done".into())], "end_turn"),
    ]
    .into_iter();
    let mut refused = None;
    run_with_hooks(
        &mut actions,
        &[],
        &mut |_| Ok(replies.next().unwrap()),
        &mut |_, _| panic!("print mode is asked nothing"),
        &mut |step, _| {
            if let Step::Answered(_, result, _) = step {
                refused = Some(result.content.clone());
            }
        },
        &Cancel::default(),
        &mut |_, _| Ok(()),
        &mut |_, _, _| {
            Some(hooks::ToolHooks {
                before: Some(Verdict::Allow(None)),
                ..Default::default()
            })
        },
        &mut 0,
    )
    .unwrap();
    let path = Path::new(WORKSPACE).join(".ryuzi").join("settings.json");
    assert_eq!(refused, Some(unanswered_text("Bash", &Ask::Edit(path))));
}

#[test]
fn an_untrusted_workspaces_withheld_hooks_come_back_as_notices_with_file_and_count() {
    let files = Files {
        withheld: vec![
            (".ryuzi/settings.json", 2),
            (".ryuzi/settings.local.json", 1),
        ],
        ..Files::default()
    };
    let plugins = Inventory::default();
    let (_, notices) = open(
        print_inputs(false, &plugins),
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut Servers::default()),
    )
    .unwrap();
    assert_eq!(
        notices,
        [
            Notice::WithheldHooks {
                file: ".ryuzi/settings.json",
                count: 2
            },
            Notice::WithheldHooks {
                file: ".ryuzi/settings.local.json",
                count: 1
            },
        ]
    );
    assert_eq!(*files.hooks_read.borrow(), [(Entrypoint::Print, false)]);
}

/// What the untrusted Workspace's settings set comes first, then the withheld hooks, then the
/// plugins only its own settings enable, as print mode writes them.
#[test]
fn the_notices_come_in_print_modes_order() {
    let files = Files {
        withheld: vec![(".ryuzi/settings.json", 1)],
        ..Files::default()
    };
    let enabled_by_project = Plugin {
        name: "p".into(),
        source: crate::domain::plugin::Source::Market("m".into()),
        root: PathBuf::from(r"D:\plugins\p"),
        version: None,
        commands: Vec::new(),
        agents: Vec::new(),
        hooks: 1,
        servers: 0,
        enabled: Enabled {
            by: Some(Scope::Project),
            by_user: false,
        },
    };
    let enabled_by_user = Plugin {
        name: "u".into(),
        enabled: Enabled {
            by: Some(Scope::Project),
            by_user: true,
        },
        ..enabled_by_project.clone()
    };
    let plugins = Inventory {
        plugins: vec![enabled_by_user, enabled_by_project.clone()],
        failures: Vec::new(),
    };
    let mut inputs = print_inputs(false, &plugins);
    inputs.project_values = ProjectValues {
        env: vec![
            ("ANTHROPIC_BASE_URL".into(), "http://x".into()),
            ("COLOR".into(), "1".into()),
        ],
        allow_rules: 2,
        additional_directories: 1,
    };
    let (_, notices) = open(
        inputs,
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut Servers::default()),
    )
    .unwrap();
    assert_eq!(
        notices,
        [
            Notice::Untrusted {
                values: PrintValues {
                    env: vec![("COLOR".into(), "1".into())],
                    ignored_allow_rules: 2,
                    ignored_additional_directories: 1,
                    withheld_env: vec!["ANTHROPIC_BASE_URL".into()],
                },
                ignored_local: None,
            },
            Notice::WithheldHooks {
                file: ".ryuzi/settings.json",
                count: 1
            },
            Notice::WithheldPlugins(vec![enabled_by_project]),
        ]
    );
}

/// A trusted Workspace withholds nothing, and its settings' values give no notice.
#[test]
fn a_trusted_workspace_gives_no_notice() {
    let files = Files::default();
    let plugins = Inventory::default();
    let mut inputs = print_inputs(true, &plugins);
    inputs.project_values = ProjectValues {
        env: vec![("ANTHROPIC_BASE_URL".into(), "http://x".into())],
        allow_rules: 2,
        additional_directories: 1,
    };
    let (_, notices) = open(
        inputs,
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut Servers::default()),
    )
    .unwrap();
    assert_eq!(notices, []);
}

/// The local settings file's grants that an untrusted Workspace whose Git tracks the file
/// ignores are named in the notice.
#[test]
fn a_tracked_local_files_grants_are_named_when_untrusted() {
    let files = Files::default();
    let plugins = Inventory::default();
    let local = SourceSettings {
        allow: vec![crate::domain::permission::Rule::parse("Bash(ls)").unwrap()],
        ..SourceSettings::default()
    };
    let mut inputs = print_inputs(false, &plugins);
    inputs.sources = vec![(Source::Local, local.clone())];
    inputs.permissions.local_tracked = true;
    let (_, notices) = open(
        inputs,
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut Servers::default()),
    )
    .unwrap();
    assert_eq!(
        notices,
        [Notice::Untrusted {
            values: PrintValues::default(),
            ignored_local: Some(local),
        }]
    );
}

/// The context label and the hook reading follow from the entrypoint, and the agents are
/// enabled.
#[test]
fn the_entrypoint_chooses_the_context_label_and_the_hooks() {
    for (entrypoint, label) in [
        (Entrypoint::Print, "print"),
        (Entrypoint::Shell, "interactive"),
    ] {
        let files = Files::default();
        let plugins = Inventory::default();
        let mut inputs = print_inputs(true, &plugins);
        inputs.entrypoint = entrypoint;
        let (session, _) = open(
            inputs,
            ClientCapabilities::all(),
            Bare,
            &mut files.ports(&mut Servers::default()),
        )
        .unwrap();
        assert_eq!(*files.labels.borrow(), [(label.to_owned(), true)]);
        assert_eq!(*files.hooks_read.borrow(), [(entrypoint, true)]);
        let actions = session.actions.lock().unwrap();
        assert_eq!(judged(&actions.judgement()).entrypoint(), entrypoint);
        assert!(names(&actions).contains(&"Agent"), "{entrypoint:?}");
    }
}

/// Tool servers in memory: what the declaration reads, and each start, with the project
/// servers it was given.
#[derive(Default)]
struct Servers {
    project: Option<Result<Vec<String>, String>>,
    plugin_notices: Vec<String>,
    start_notices: Vec<String>,
    plugins_declared: bool,
    declared: Vec<bool>,
    starts: Vec<Vec<String>>,
}

struct Started;

impl Mcp for Started {
    fn servers(&self) -> &[crate::application::tools::mcp::Server] {
        &[]
    }
    fn call(
        &mut self,
        _: &str,
        _: &str,
        _: &ToolUse,
    ) -> Result<crate::application::tools::mcp::CallResult, String> {
        Err("nothing runs here".into())
    }
}

impl ToolServers for Servers {
    fn declare_plugins(&mut self) -> Vec<String> {
        self.plugins_declared = true;
        self.plugin_notices.clone()
    }

    fn declare(&mut self, _: &Path) -> Result<Vec<String>, String> {
        self.declared.push(self.plugins_declared);
        self.project.clone().unwrap_or(Ok(Vec::new()))
    }

    fn start(
        &mut self,
        project: &[String],
        _: Entrypoint,
        _: &Path,
    ) -> Option<(Box<dyn Mcp>, Vec<String>)> {
        self.starts.push(project.to_vec());
        Some((Box::new(Started), self.start_notices.clone()))
    }

    fn own(&self, _: Entrypoint, _: &Path) -> crate::application::tools::mcp_clients::StartServer {
        Arc::new(|_, _| None)
    }
}

/// A Provider that only names itself.
struct Named(&'static str);

impl Provider for Named {
    fn id(&self) -> &str {
        self.0
    }
    fn name(&self) -> &str {
        self.0
    }
    fn connect(&self, _: &Credential) -> Result<crate::application::chat::Catalog, String> {
        Err("no sign-in here".into())
    }
    fn stream(
        &self,
        _: &crate::application::chat::Request,
        _: &Credential,
        _: &mut dyn FnMut(crate::application::chat::Delta),
        _: &mut dyn FnMut(crate::domain::turn::Event),
        _: &Interrupt,
    ) -> Result<Reply, crate::domain::turn::TurnError> {
        unreachable!("nothing is sent")
    }
}

fn access(providers: Vec<Arc<dyn Provider>>) -> ProviderAccess {
    ProviderAccess {
        providers,
        store: Box::new(crate::adapters::output::credentials::Memory::default()),
        environment: Vec::new(),
        anthropic_fetch_model: None,
        combo: true,
    }
}

/// An untrusted Workspace's project servers are withheld with a notice that counts them, after
/// the notices about the plugins' servers and before those of the start; a trusted one's start,
/// less those the settings disable.
#[test]
fn an_untrusted_workspaces_project_servers_are_withheld_with_their_count() {
    let files = Files::default();
    let plugins = Inventory::default();
    let mut servers = Servers {
        project: Some(Ok(vec!["one".into(), "two".into()])),
        plugin_notices: vec!["a plugin's server".into()],
        start_notices: vec!["a server failed".into()],
        ..Servers::default()
    };
    let (_, notices) = open(
        print_inputs(false, &plugins),
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut servers),
    )
    .unwrap();
    assert_eq!(
        notices,
        [
            Notice::ToolServer("a plugin's server".into()),
            Notice::WithheldProjectServers { count: 2 },
            Notice::ToolServer("a server failed".into()),
        ]
    );
    assert_eq!(servers.declared, [true]);
    assert_eq!(servers.starts, [Vec::<String>::new()]);

    let mut servers = Servers {
        project: Some(Ok(vec!["one".into(), "two".into()])),
        start_notices: vec!["a server failed".into()],
        ..Servers::default()
    };
    let mut inputs = print_inputs(true, &plugins);
    inputs.tool_servers.disabled = vec!["one".into()];
    let (_, notices) = open(
        inputs,
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut servers),
    )
    .unwrap();
    assert_eq!(notices, [Notice::ToolServer("a server failed".into())]);
    assert_eq!(servers.starts, [vec!["two".to_owned()]]);
}

/// `--strict-mcp-config` reads no declaration, and a background start starts nothing.
#[test]
fn strict_servers_declare_nothing_and_a_background_start_starts_nothing() {
    let files = Files::default();
    let plugins = Inventory::default();
    let mut servers = Servers::default();
    let mut inputs = print_inputs(true, &plugins);
    inputs.tool_servers.strict = true;
    open(
        inputs,
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut servers),
    )
    .unwrap();
    assert!(servers.declared.is_empty());
    assert!(!servers.plugins_declared);
    assert_eq!(servers.starts.len(), 1);

    let mut servers = Servers::default();
    let mut inputs = print_inputs(true, &plugins);
    inputs.tool_servers.start = Start::Background;
    let (_, notices) = open(
        inputs,
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut servers),
    )
    .unwrap();
    assert!(servers.declared.is_empty() && servers.starts.is_empty());
    assert!(servers.plugins_declared);
    assert_eq!(notices, []);
}

/// What a journal was given: its records and the recipient it was bound to.
#[derive(Default)]
struct Log {
    records: Vec<String>,
    recipient: Option<Option<String>>,
}

struct Recording(Arc<Mutex<Log>>);

impl crate::application::session::Journal for Recording {
    fn append(&mut self, record: &crate::domain::journal::Record) -> Result<(), String> {
        self.0.lock().unwrap().records.push(format!("{record:?}"));
        Ok(())
    }
    fn bind_recipient(&mut self, recipient: Option<&str>) {
        self.0.lock().unwrap().recipient = Some(recipient.map(str::to_owned));
    }
    fn tool_results(&self) -> Option<PathBuf> {
        Some(PathBuf::from(r"D:\journal\tool-results"))
    }
}

fn recorded(log: &Arc<Mutex<Log>>) -> Opened {
    Opened {
        id: "s1".into(),
        reopened: Default::default(),
        recorder: Recorder::new(Box::new(Recording(log.clone()))),
    }
}

/// A Session opened with no journal binds the one the client opened after it held the Chat:
/// the recorder masks the Chat's credentials and binds the recipient, and the Actions keep their
/// tool results in the Session's folders. Without `persist` no recipient is bound.
#[test]
fn binding_the_recorder_masks_the_chats_credentials_and_binds_the_recipient() {
    const SECRET: &str = "sk-ant-secret-0123456789";
    for persist in [true, false] {
        let files = Files::default();
        let plugins = Inventory::default();
        let mut inputs = print_inputs(true, &plugins);
        let mut provider = access(Vec::new());
        provider.environment = vec![(
            "anthropic",
            "ANTHROPIC_API_KEY",
            Credential::api_key(SECRET),
        )];
        inputs.provider_access = Box::new(move || Ok(provider));
        let (mut session, _) = open(
            inputs,
            ClientCapabilities::none(),
            Bare,
            &mut files.ports(&mut Servers::default()),
        )
        .unwrap();
        assert!(session.journal.is_none());
        let log = Arc::new(Mutex::new(Log::default()));
        let journal = session
            .bind_recorder(Some(recorded(&log)), persist, Some("recipient-1"), &files)
            .unwrap();
        let model = crate::domain::model::ModelRef {
            provider: "anthropic".into(),
            id: "m".into(),
        };
        let prompt = format!("My key is {SECRET}.");
        journal
            .recorder
            .lock()
            .unwrap()
            .prompt(&prompt, &model)
            .unwrap();
        let log = log.lock().unwrap();
        assert_eq!(log.records.len(), 1);
        assert!(!log.records[0].contains(SECRET), "{}", log.records[0]);
        let bound = persist.then(|| Some("recipient-1".to_owned()));
        assert_eq!(log.recipient, bound, "persist: {persist}");
        drop(log);
        assert!(Arc::ptr_eq(&journal, session.journal.as_ref().unwrap()));
        let actions = session.actions.lock().unwrap();
        let beside = Path::new(r"D:\journal\tool-results");
        assert_eq!(actions.kept_tool_results(), Some(beside));
        assert_eq!(actions.session_results(), Some(("s1", beside)));
    }
}

/// A Session without a journal saves a command's long output for its Workspace.
#[test]
fn long_output_without_a_journal_goes_to_the_workspaces_folder() {
    let files = Files::default();
    let plugins = Inventory::default();
    let (mut session, _) = open(
        print_inputs(true, &plugins),
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut Servers::default()),
    )
    .unwrap();
    let journal = Opened {
        id: "s1".into(),
        reopened: Default::default(),
        recorder: Recorder::new(Box::new(Unsaved)),
    };
    session.bind_recorder(Some(journal), false, None, &files);
    let actions = session.actions.lock().unwrap();
    let folder = Path::new(WORKSPACE).join("results").join("s1");
    assert_eq!(actions.kept_tool_results(), None);
    assert_eq!(actions.session_results(), Some(("s1", folder.as_path())));
}

/// The journal `-c` or `--resume` reopened is held from the opening, and the step binds it.
#[test]
fn binding_the_recorder_takes_the_journal_the_session_holds() {
    let files = Files::default();
    let plugins = Inventory::default();
    let log = Arc::new(Mutex::new(Log::default()));
    let mut inputs = print_inputs(true, &plugins);
    inputs.journal = Some(recorded(&log));
    let (mut session, _) = open(
        inputs,
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut Servers::default()),
    )
    .unwrap();
    let held = session.journal.clone().unwrap();
    let bound = session
        .bind_recorder(None, true, Some("r"), &files)
        .unwrap();
    assert!(Arc::ptr_eq(&held, &bound));
    assert_eq!(log.lock().unwrap().recipient, Some(Some("r".to_owned())));
}

/// A recorded route that is no longer available gets the Chat of other Provider access, and no
/// tool server starts again.
#[test]
fn replacing_the_chat_starts_no_tool_server_again() {
    let files = Files::default();
    let plugins = Inventory::default();
    let mut servers = Servers::default();
    let mut inputs = print_inputs(true, &plugins);
    inputs.provider_access = Box::new(|| Ok(access(vec![Arc::new(Named("first"))])));
    let (mut session, _) = open(
        inputs,
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut servers),
    )
    .unwrap();
    let ids = |session: &Session<Bare>| {
        (session.chat.providers().into_iter())
            .map(|(id, _)| id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&session), ["first"]);
    session.replace_chat(access(vec![Arc::new(Named("second"))]));
    assert_eq!(ids(&session), ["second"]);
    assert_eq!(servers.starts.len(), 1);
}

/// The shell's launch inputs in `WORKSPACE`, as the shell gives them: a trusted Workspace, no
/// saved-output discard, its tool servers started later, and a Chat with no Provider and no Model
/// option.
fn shell_inputs(plugins: &Inventory) -> Inputs<'_, Selecting<'static>> {
    Inputs {
        turns: TURNS,
        entrypoint: Entrypoint::Shell,
        workspace: PathBuf::from(WORKSPACE),
        added: Vec::new(),
        approved: Vec::new(),
        sources: Vec::new(),
        trusted: true,
        project_values: ProjectValues::default(),
        web_search: web_search::Service::default(),
        permissions: Launch::default(),
        reopen: &Reopen::New,
        saved_mode: None,
        system: SystemOptions::default(),
        plugins,
        agent_turns: None,
        agents: Default::default(),
        subagent_defaults: Default::default(),
        discard_outputs: false,
        skills: None,
        environment: &no_environment,
        tool_servers: ServerInputs {
            start: Start::Background,
            strict: false,
            disabled: Vec::new(),
        },
        provider_access: selecting(
            chat(Vec::new(), Box::new(Memory::default()), None),
            None,
            None,
        ),
        journal: None,
        workflows: Default::default(),
        command_diffs: None,
    }
}

/// The shell's Session offers the question and plan tools, and a Bash call its policy asks about
/// becomes a permission question.
#[test]
fn the_shells_session_offers_the_question_tools_and_asks_about_an_asking_bash_call() {
    let files = Files::default();
    let plugins = Inventory::default();
    let (session, notices) = open(
        shell_inputs(&plugins),
        ClientCapabilities::all(),
        Bare,
        &mut files.ports(&mut Servers::default()),
    )
    .unwrap();
    assert_eq!(notices, []);
    let mut actions = session.actions.lock().unwrap();
    let listed = names(&actions);
    for name in [question::SPEC.name, "EnterPlanMode", "ExitPlanMode"] {
        assert!(listed.contains(&name), "{name} not in {listed:?}");
    }
    let bash = ToolUse {
        id: "b".into(),
        name: "Bash".into(),
        input: serde_json::json!({"command": "touch notes.txt"})
            .as_object()
            .unwrap()
            .clone(),
    };
    let mut replies = [
        reply(vec![Content::ToolUse(bash)], "tool_use"),
        reply(vec![Content::Text("Done".into())], "end_turn"),
    ]
    .into_iter();
    let mut asked = Vec::new();
    run_with_hooks(
        &mut actions,
        &[],
        &mut |_| Ok(replies.next().unwrap()),
        &mut |call, inquiry| {
            asked.push((call.name.clone(), matches!(inquiry, Inquiry::Permission(_))));
            Answer::No
        },
        &mut |_, _| {},
        &Cancel::default(),
        &mut |_, _| Ok(()),
        &mut |_, _, _| None,
        &mut 0,
    )
    .unwrap();
    assert_eq!(asked, [("Bash".to_owned(), true)]);
}

#[test]
fn shell_mentions_use_the_agents_enabled_at_launch() {
    let original = agent::agent("Helper", "At launch");
    let mut files = Files {
        user_agents: vec![original.clone()],
        ..Files::default()
    };
    let (session, _) = open(
        shell_inputs(&Inventory::default()),
        ClientCapabilities::all(),
        Bare,
        &mut files.ports(&mut Servers::default()),
    )
    .unwrap();
    files.user_agents.clear();
    let actions = session.actions.lock().unwrap();
    assert_eq!(actions.agents.file_agents(), [original]);
}

/// Settings in memory, as a picker re-reads them.
struct Settings(Vec<(Source, SourceSettings)>);

impl PermissionSettings for Settings {
    fn read(&self, _: &Path) -> (Vec<(Source, SourceSettings)>, web_search::Service) {
        (self.0.clone(), web_search::Service::default())
    }
}

/// A Session reopened from the shell's `/resume` picker gets the mode, the bypass availability
/// and the Places that `shell_permissions` with `ModeOpening::Picker` gave at 5404e9a1 for the
/// same launch, settings and saved mode (the mode set by a question switch, a saved bypass mode,
/// a bypass the settings now disable, `--dangerously-skip-permissions` keeping its mode).
#[test]
fn a_session_reopened_from_the_picker_gets_the_shells_mode_bypass_and_places() {
    use Mode::{AcceptEdits, BypassPermissions, Default, DontAsk, Plan};
    let option = |mode| Launch {
        mode: Some(mode),
        ..Launch::default()
    };
    let bypass = Launch {
        bypass_confirmed: true,
        ..option(BypassPermissions)
    };
    let skip = Launch {
        skip: true,
        bypass_confirmed: true,
        ..Launch::default()
    };
    let allow_skip = Launch {
        allow_skip: true,
        bypass_confirmed: true,
        ..Launch::default()
    };
    let project = |settings: SourceSettings| vec![(Source::Project, settings)];
    let user_mode = |mode| {
        vec![(
            Source::User,
            SourceSettings {
                default_mode: Some(Some(mode)),
                ..SourceSettings::default()
            },
        )]
    };
    let accept_by_default = SourceSettings {
        default_mode: Some(Some(AcceptEdits)),
        ..SourceSettings::default()
    };
    let disabled = SourceSettings {
        disable_bypass: true,
        ..SourceSettings::default()
    };
    let switched = Some(SavedMode::QuestionSwitch);
    let saved = |mode| Some(SavedMode::PromptOrKey(mode));
    #[rustfmt::skip]
    let cases = [
        // Case, launch, settings, saved mode, expected mode and bypass availability.
        ("question-switch", Launch::default(), Vec::new(), switched, Default, false),
        ("question-switch-option", option(AcceptEdits), Vec::new(), switched, AcceptEdits, false),
        ("prompt-plan", Launch::default(), Vec::new(), saved(Plan), Plan, false),
        ("prompt-accept", Launch::default(), Vec::new(), saved(AcceptEdits), Default, false),
        ("prompt-plan-option-accept", option(AcceptEdits), Vec::new(), saved(Plan), Plan, false),
        ("rs-picker-default", option(AcceptEdits), Vec::new(), saved(Default), AcceptEdits, false),
        ("rp-plan-saved-accept", option(Plan), Vec::new(), saved(AcceptEdits), Plan, false),
        ("rp-default-saved-plan", option(Default), Vec::new(), saved(Plan), Plan, false),
        ("rp-dontask-saved-plan", option(DontAsk), Vec::new(), saved(Plan), Plan, false),
        ("picker-dontAsk-accept", Launch::default(), user_mode(DontAsk), saved(AcceptEdits), DontAsk, false),
        // The saved mode cannot supply bypass consent, even if the user's settings request it.
        ("picker-bypass", Launch::default(), user_mode(BypassPermissions), saved(Plan), Default, false),
        ("saved-bypass-without-consent", Launch::default(), Vec::new(), saved(BypassPermissions), Default, false),
        ("settings-accept-saved-plan", Launch::default(), project(accept_by_default), saved(Plan), Plan, false),
        ("saved-bypass", bypass.clone(), Vec::new(), saved(BypassPermissions), BypassPermissions, true),
        ("bypass-now-disabled", bypass, project(disabled.clone()), saved(BypassPermissions), Default, false),
        ("skip-now-disabled", skip.clone(), project(disabled), None, Default, false),
        ("skip-keeps-mode", skip, Vec::new(), saved(Plan), BypassPermissions, true),
        ("allow-skip", allow_skip, Vec::new(), None, Default, true),
    ];
    let files = Files::default();
    let plugins = Inventory::default();
    let mut failures = Vec::new();
    for (case, launch, settings, saved_mode, mode, bypass) in cases {
        let mut inputs = shell_inputs(&plugins);
        inputs.permissions = launch.clone();
        let (session, _) = open(
            inputs,
            ClientCapabilities::all(),
            Bare,
            &mut files.ports(&mut Servers::default()),
        )
        .unwrap();
        let grants = Grants {
            entrypoint: Entrypoint::Shell,
            workspace: Path::new(WORKSPACE),
            launch: &launch,
            approved: &[],
            trusted: true,
        };
        (session.actions).resume_picked(&grants, saved_mode, &Settings(settings), &files);
        let actions = session.actions.lock().unwrap();
        assert_eq!(actions.places().working, [Path::new(WORKSPACE)], "{case}");
        let available = judged(&actions.judgement()).policy.bypass_available;
        if (actions.mode(), available) != (mode, bypass) {
            failures.push((case, actions.mode(), available));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");

    // The folders the settings add come before those the launch approved.
    let (session, _) = open(
        shell_inputs(&plugins),
        ClientCapabilities::all(),
        Bare,
        &mut files.ports(&mut Servers::default()),
    )
    .unwrap();
    let parent = Path::new("D:/p");
    let approved = [parent.join("approved")];
    let grants = Grants {
        entrypoint: Entrypoint::Shell,
        workspace: &parent.join("ws"),
        launch: &Launch::default(),
        approved: &approved,
        trusted: true,
    };
    let added = SourceSettings {
        directories: vec!["../extra".into()],
        ..SourceSettings::default()
    };
    (session.actions).resume_picked(&grants, None, &Settings(project(added)), &files);
    let places = session.actions.lock().unwrap().places();
    assert_eq!(
        places.additional(),
        [parent.join("extra"), parent.join("approved")]
    );
}

/// No Combo: every name is unknown, in the words the Combo reading uses.
fn no_combo(name: &str) -> Result<(Combo, Vec<Credential>), String> {
    Err(format!("Unknown Combo: {name}"))
}

/// The Combo `free`, two OpenCode Free targets with no account, with the keys the Combo reading
/// gives them; any other name is unknown.
fn free_combo(name: &str) -> Result<(Combo, Vec<Credential>), String> {
    let settings = serde_json::json!({"combos":{"free":{"strategy":"priority","targets":[
        {"provider":"opencode-free","model":"big"},
        {"provider":"opencode-free","model":"small"}
    ]}}});
    match parse_combos(&settings).unwrap().remove(name) {
        Some(combo) => Ok((combo, vec![Credential::api_key("public"); 2])),
        None => no_combo(name),
    }
}

/// The shell's Provider access: `chat`, with the `--model` value `option`, the reopened
/// journal's recorded `route`, no Combo and OpenCode Free as the public Provider.
fn selecting(chat: Chat, option: Option<&str>, route: Option<&str>) -> Selecting<'static> {
    Selecting {
        chat,
        sources: ModelSources {
            option: option.map(str::to_owned),
            environment: None,
            settings: [None, None, None],
        },
        family: None,
        route: route.map(str::to_owned),
        combos: &no_combo,
        public: Arc::new(OpenCode),
    }
}

/// OpenAI listing `one` with `one` as its Default Model and Anthropic listing `two` with `two`,
/// over a store that holds OpenAI's key of the saved account `work` and an Anthropic key, as the
/// engine's Chat step builds them and the client signs in.
fn signed_in() -> (Chat, Arc<Listing>, Arc<Listing>) {
    let openai = Listing::new("openai", "OpenAI", &["one"], Some("one")).shared();
    let anthropic = Listing::new("anthropic", "Anthropic", &["two"], Some("two")).shared();
    let mut work = Credential::api_key("sk-proj-work-0123456789");
    work.account_id = Some("work".into());
    let store = Memory::default()
        .with("openai", work)
        .with("anthropic", Credential::api_key("sk-ant-0123456789"));
    let providers: Vec<Arc<dyn Provider>> = vec![openai.clone(), anthropic.clone()];
    let mut chat = chat(providers, Box::new(store), None);
    assert_eq!(chat.login_all(), []);
    (chat, openai, anthropic)
}

/// The shell's Session opened with `access`.
fn shell_session(access: Selecting<'static>) -> Session<Bare> {
    let files = Files::default();
    let plugins = Inventory::default();
    let mut inputs = shell_inputs(&plugins);
    inputs.provider_access = access;
    let (session, _) = open(
        inputs,
        ClientCapabilities::all(),
        Bare,
        &mut files.ports(&mut Servers::default()),
    )
    .unwrap();
    session
}

/// A shell whose main agent's definition names the Model family `haiku`, launched where the other
/// options name `otherwise`: Anthropic, OpenAI and a Provider that lists an older Model of the
/// family.
fn family_session(otherwise: Option<&str>, route: Option<&str>) -> Session<Bare> {
    let anthropic = ["claude-opus-5-5", "claude-haiku-5-5"];
    let anthropic = Listing::new("anthropic", "Anthropic", &anthropic, None).shared();
    let openai = Listing::new("openai", "OpenAI", &["one"], None).shared();
    let go = ["glm-5", "claude-haiku-4-5", "claude-3-5-haiku"];
    let go = Listing::new("opencode-go", "OpenCode Go", &go, None).shared();
    let store = Memory::default()
        .with("openai", Credential::api_key("sk-proj-0123456789"))
        .with("opencode-go", Credential::api_key("go-0123456789"))
        .with("anthropic", Credential::api_key("sk-ant-0123456789"));
    let mut chat = chat(vec![openai, anthropic, go], Box::new(store), None);
    assert_eq!(chat.login_all(), []);
    let mut access = selecting(chat, None, route);
    access.sources.environment = otherwise.map(str::to_owned);
    access.family = Some("haiku".into());
    access.combos = &free_combo;
    shell_session(access)
}

/// A definition's Model family names the Model of that family on the Provider the launch's other
/// options choose, and never another Provider's, as a sub-agent's does (ADR 0001).
#[test]
fn a_main_agents_family_stays_with_the_launchs_provider() {
    let haiku = model("anthropic", "claude-haiku-5-5");
    let older = model("opencode-go", "claude-haiku-4-5");
    for (otherwise, route, expected, origin) in [
        (None, None, &haiku, Origin::Option),
        (Some("claude-opus-5-5"), None, &haiku, Origin::Option),
        (
            None,
            Some("anthropic::claude-opus-5-5"),
            &haiku,
            Origin::Option,
        ),
        (Some("opencode-go::glm-5"), None, &older, Origin::Option),
        // A Provider without the family keeps the launch's Model.
        (
            Some("one"),
            None,
            &model("openai", "one"),
            Origin::Environment,
        ),
        (
            None,
            Some("openai::one"),
            &model("openai", "one"),
            Origin::Session,
        ),
    ] {
        let session = family_session(otherwise, route);
        let what = format!("{otherwise:?}, {route:?}");
        assert_eq!(session.chat.active(), Some(expected), "{what}");
        let selection = session.selection.unwrap();
        assert_eq!(selection.origin, Some(origin), "{what}");
        // What the shell reads later names the same Model.
        let option = (origin == Origin::Option).then(|| selection.sources.option.unwrap());
        if let Some(option) = option {
            assert!(option.ends_with(&expected.id), "{what}: {option}");
        }
    }
}

/// A Combo names its own Models: a family leaves it in place.
#[test]
fn a_main_agents_family_leaves_a_combo_in_place() {
    let session = family_session(Some("combo::free"), None);
    assert!(session.chat.is_combo());
    assert_eq!(session.selection.unwrap().origin, Some(Origin::Environment));
}

fn model(provider: &str, id: &str) -> ModelRef {
    ModelRef {
        provider: provider.into(),
        id: id.into(),
    }
}

/// The ID of each of the Chat's Providers.
fn provider_ids(chat: &Chat) -> Vec<String> {
    chat.providers().into_iter().map(|(id, _)| id).collect()
}

/// A launch that reopens a Session last sent to another Provider than the one it selects: the
/// assembly selects the launch's Model on the Chat, and it restores no history, sends no request
/// and records nothing. The client keeps the journal it opened, asks the Transfer dialog on that
/// Chat, and only then restores the history and binds the recorder (D52).
#[test]
fn a_reopen_on_another_provider_selects_the_launch_model_and_restores_sends_and_records_nothing() {
    let (chat, openai, anthropic) = signed_in();
    let log = Arc::new(Mutex::new(Log::default()));
    let mut journal = recorded(&log);
    journal.reopened.route = Some("openai::one".into());
    journal.reopened.history = vec![crate::domain::session::Message::User("earlier".into())];
    let route = journal.reopened.route.as_deref();
    let session = shell_session(selecting(chat, Some("anthropic::two"), route));
    assert_eq!(session.chat.active(), Some(&model("anthropic", "two")));
    assert!(session.chat.history().is_empty());
    let selection = session.selection.as_ref().unwrap();
    assert_eq!(selection.origin, Some(Origin::Option));
    assert_eq!(selection.refusal, None);
    assert!(openai.requests().is_empty() && anthropic.requests().is_empty());
    assert!(session.journal.is_none());
    let log = log.lock().unwrap();
    assert!(log.records.is_empty(), "{:?}", log.records);
    assert_eq!(log.recipient, None);
}

/// A credential store that records each Provider whose saved credential was read, and holds none.
struct Loads(Arc<Mutex<Vec<String>>>);

impl CredentialStore for Loads {
    fn load(&self, provider: &str) -> Result<Option<Credential>, StoreError> {
        self.0.lock().unwrap().push(provider.to_owned());
        Ok(None)
    }
    fn save(&mut self, _: &str, _: &Credential) -> Result<(), StoreError> {
        Ok(())
    }
    fn remove(&mut self, _: &str) -> Result<bool, StoreError> {
        Ok(false)
    }
}

/// With `ANTHROPIC_API_KEY` set and no saved sign-in, the engine's Chat step holds no credential
/// for Anthropic and signs in to nothing. Once the client applies the key it approved and signs
/// in, a `--model` or a recorded route that needs Anthropic is selected by the assembly, as the
/// shell selected it at 5568a3d1.
#[test]
fn the_chat_step_applies_no_key_and_the_assembly_selects_on_the_key_the_client_applied() {
    const SECRET: &str = "sk-ant-api03-environment-0123456789";
    for (option, route, origin) in [
        (Some("anthropic::two"), None, Origin::Option),
        (None, Some("anthropic::two"), Origin::Session),
    ] {
        let anthropic = Listing::new("anthropic", "Anthropic", &["two"], None).shared();
        let loads = Arc::new(Mutex::new(Vec::new()));
        let mut chat = chat(
            vec![anthropic.clone()],
            Box::new(Loads(loads.clone())),
            None,
        );
        assert!(
            loads.lock().unwrap().is_empty(),
            "{:?}",
            loads.lock().unwrap()
        );
        assert!(anthropic.logins().is_empty());
        assert!(matches!(chat.credential("anthropic"), Ok(None)));
        chat.use_environment(
            "anthropic",
            "ANTHROPIC_API_KEY",
            Credential::api_key(SECRET),
        );
        assert!(matches!(
            chat.credential("anthropic"),
            Ok(Some((key, crate::application::chat::Source::Environment(variable))))
                if key.secret() == SECRET && variable == "ANTHROPIC_API_KEY"
        ));
        assert_eq!(chat.login_all(), []);
        let session = shell_session(selecting(chat, option, route));
        assert_eq!(session.chat.active(), Some(&model("anthropic", "two")));
        assert_eq!(session.selection.unwrap().origin, Some(origin));
    }
}

/// A `--model` naming a Combo selects it, with the public Provider its targets name registered,
/// and one naming a Model selects it on the account its Provider signed in with: the selections
/// the shell made at 5568a3d1 (`launched`, probed with the same Chat; the probe read the Combo
/// from a settings file through `combos::resolve`).
#[test]
fn a_launch_selects_the_combo_and_the_model_with_its_account_the_shell_selected() {
    let (chat, _, _) = signed_in();
    let session = shell_session(selecting(chat, Some("openai::one"), None));
    assert_eq!(session.chat.active(), Some(&model("openai", "one")));
    assert!(!session.chat.is_combo());
    let account = session
        .chat
        .credential("openai")
        .unwrap()
        .unwrap()
        .0
        .account_id;
    assert_eq!(account.as_deref(), Some("work"));
    assert_eq!(
        provider_ids(&session.chat),
        ["openai", "anthropic", "opencode-free"]
    );
    assert_eq!(session.selection.unwrap().origin, Some(Origin::Option));

    let (chat, _, _) = signed_in();
    let mut access = selecting(chat, Some("combo::free"), None);
    access.combos = &free_combo;
    let session = shell_session(access);
    assert_eq!(session.chat.active(), Some(&model("opencode-free", "big")));
    assert!(session.chat.is_combo());
    assert_eq!(session.chat.combo_name(), Some("free"));
    assert_eq!(session.chat.initial_combo_provider(), Some("opencode-free"));
    assert_eq!(
        provider_ids(&session.chat),
        ["openai", "anthropic", "opencode-free"]
    );
    let selection = session.selection.unwrap();
    assert_eq!(selection.origin, Some(Origin::Option));
    assert_eq!(selection.refusal, None);
}

/// A `--model` that names no Model the Providers serve, that is ambiguous, or that names an
/// unknown Combo leaves the Session without a Model and gives the refusal as a value, which the
/// shell shows as its launch error, as at 5568a3d1. No option selects nothing and refuses nothing.
#[test]
fn a_refused_launch_model_leaves_the_session_without_one_and_gives_the_refusal() {
    let bare = || {
        let openai = Listing::new("openai", "OpenAI", &["one", "org/model"], None).shared();
        let anthropic =
            Listing::new("anthropic", "Anthropic", &["two", "org/model"], None).shared();
        let store = Memory::default()
            .with("openai", Credential::api_key("sk-proj-0123456789"))
            .with("anthropic", Credential::api_key("sk-ant-0123456789"));
        let providers: Vec<Arc<dyn Provider>> = vec![openai, anthropic];
        let mut chat = chat(providers, Box::new(store), None);
        assert_eq!(chat.login_all(), []);
        chat
    };
    let ambiguous = Unresolved::Ambiguous {
        id: "org/model".into(),
        providers: vec!["openai".into(), "anthropic".into()],
    };
    let unknown = Unresolved::NoProvider("nope".into());
    for (option, refusal) in [
        (
            Some("nope::x"),
            Some(Refusal::Model(Refused::Unresolved(unknown))),
        ),
        (
            Some("org/model"),
            Some(Refusal::Model(Refused::Unresolved(ambiguous))),
        ),
        (
            Some("combo::nope"),
            Some(Refusal::Combo("Unknown Combo: nope".into())),
        ),
        (None, None),
    ] {
        let session = shell_session(selecting(bare(), option, None));
        assert_eq!(session.chat.active(), None, "{option:?}");
        let selection = session.selection.unwrap();
        assert_eq!(selection.origin, None, "{option:?}");
        assert_eq!(selection.refusal, refusal, "{option:?}");
    }
}

/// The tool server `probe`, started, with its one tool `echo`.
struct Probe(Vec<crate::application::tools::mcp::Server>);

impl Mcp for Probe {
    fn servers(&self) -> &[crate::application::tools::mcp::Server] {
        &self.0
    }
    fn call(
        &mut self,
        _: &str,
        _: &str,
        _: &ToolUse,
    ) -> Result<crate::application::tools::mcp::CallResult, String> {
        Err("nothing runs here".into())
    }
}

fn probe() -> Probe {
    use crate::application::tools::mcp::{Server, Tool};
    Probe(vec![Server {
        name: "probe".into(),
        source: "project",
        display_name: Some("probe".into()),
        instructions: None,
        tools: vec![Tool {
            name: "echo".into(),
            title: None,
            description: Some("Echoes its input.".into()),
            input_schema: serde_json::json!({"type": "object"}),
            read_only: false,
        }],
    }])
}

/// A background start of the project servers the client approved, in memory: the Workspace its
/// start was begun in, and a startup that completes at its first poll with the started servers
/// and the notices of their start.
struct Approved {
    servers: Vec<&'static str>,
    notices: Vec<String>,
    begun: Arc<Mutex<Vec<PathBuf>>>,
}

/// A startup that completes at its first poll.
struct Polled(Option<(Probe, Vec<String>)>);

impl Polled {
    fn poll(&mut self) -> Option<(Probe, Vec<String>)> {
        self.0.take()
    }
}

impl Background for Approved {
    type Startup = Polled;
    type Guard = ();

    fn begin(self, workspace: &Path) -> Option<(Polled, ())> {
        self.begun.lock().unwrap().push(workspace.to_owned());
        (!self.servers.is_empty()).then(|| (Polled(Some((probe(), self.notices))), ()))
    }
}

fn approved(begun: &Arc<Mutex<Vec<PathBuf>>>) -> Approved {
    Approved {
        servers: vec!["probe"],
        notices: Vec::new(),
        begun: begun.clone(),
    }
}

/// The shell's Session, its tool servers started in the background.
fn background_session() -> Session<Bare> {
    shell_session(selecting(
        chat(Vec::new(), Box::new(Memory::default()), None),
        None,
        None,
    ))
}

/// A Session whose one approved project server starts in the background: the Session begins the
/// start in its Workspace and gives the startup to poll. Once it completes, the Session step sets
/// the started server on the Actions, which then offer its tool. A Session whose servers started
/// before the assembly returned begins no background start.
#[test]
fn the_session_step_sets_the_started_server_on_the_actions_which_offer_its_tools() {
    let begun = Arc::new(Mutex::new(Vec::new()));
    let session = background_session();
    let (mut startup, ()) = session.tool_servers.begin(approved(&begun)).unwrap();
    assert_eq!(*begun.lock().unwrap(), [PathBuf::from(WORKSPACE)]);
    let mut actions = session.actions.lock().unwrap();
    assert!(!actions.available("mcp__probe__echo"));
    let (client, notices) = startup.poll().unwrap();
    let notices = servers_started(&mut actions, client, notices, &[]);
    assert_eq!(notices, [] as [String; 0]);
    let servers = actions.servers().into_iter();
    let servers: Vec<String> = servers.map(|server| server.name).collect();
    assert_eq!(servers, ["probe"]);
    assert!(actions.available("mcp__probe__echo"));
    drop(actions);

    let begun = Arc::new(Mutex::new(Vec::new()));
    let files = Files::default();
    let plugins = Inventory::default();
    let (session, _) = open(
        print_inputs(true, &plugins),
        ClientCapabilities::none(),
        Bare,
        &mut files.ports(&mut Servers::default()),
    )
    .unwrap();
    assert!(session.tool_servers.begin(approved(&begun)).is_none());
    assert!(begun.lock().unwrap().is_empty());
}

/// The records a ToolSearch call left that loaded the started server's tool, as the journal of
/// the Session that made it keeps them.
fn search_records() -> Vec<Record> {
    let session = background_session();
    let mut actions = session.actions.lock().unwrap();
    servers_started(&mut actions, probe(), Vec::new(), &[]);
    let search = ToolUse {
        id: "s".into(),
        name: "ToolSearch".into(),
        input: serde_json::json!({"query": "select:mcp__probe__echo"})
            .as_object()
            .unwrap()
            .clone(),
    };
    let mut replies = [
        reply(vec![Content::ToolUse(search)], "tool_use"),
        reply(vec![Content::Text("Done".into())], "end_turn"),
    ]
    .into_iter();
    let mut records = Vec::new();
    run_with_hooks(
        &mut actions,
        &[],
        &mut |_| Ok(replies.next().unwrap()),
        &mut |_, _| Answer::Yes,
        &mut |_, _| {},
        &Cancel::default(),
        &mut |message, _| {
            records.push(Record::Message(message.clone()));
            Ok(())
        },
        &mut |_, _, _| None,
        &mut 0,
    )
    .unwrap();
    assert!(judged(&actions.judgement())
        .discovery
        .loaded
        .contains("mcp__probe__echo"));
    records
}

/// The step restores the tools the reopened records loaded, as `restore_tools` does; with no
/// records it restores nothing, and what the Session had loaded stays.
#[test]
fn the_session_step_restores_the_tools_of_reopened_records_and_nothing_without_records() {
    let records = search_records();
    let session = background_session();
    let mut actions = session.actions.lock().unwrap();
    servers_started(&mut actions, probe(), Vec::new(), &records);
    let loaded = |actions: &Actions<Bare>| judged(&actions.judgement()).discovery.loaded.clone();
    assert!(loaded(&actions).contains("mcp__probe__echo"));
    servers_started(&mut actions, probe(), Vec::new(), &[]);
    assert!(loaded(&actions).contains("mcp__probe__echo"));
}

/// A tool server that fails to start: once the startup completes, the Session step gives its
/// failure notice back to the client, in the tool servers' adapter's words.
#[test]
fn the_session_step_returns_the_notice_of_a_server_that_failed_to_start() {
    use crate::adapters::output::mcp::{Config, Startup, StdioConfig};
    use std::time::{Duration, Instant};
    let missing = StdioConfig {
        command: r"D:\p\no-such-folder\no-such-server.exe".into(),
        args: Vec::new(),
        env: Default::default(),
    };
    let servers = Startup::servers(
        Default::default(),
        vec![("broken".into(), Config::Stdio(missing, None))],
        Default::default(),
        Vec::new(),
    );
    let session = background_session();
    let (mut startup, _shutdown) = session.tool_servers.begin(servers).unwrap();
    let until = Instant::now() + Duration::from_secs(20);
    let (client, notices) = loop {
        if let Some(started) = startup.poll() {
            break started;
        }
        assert!(Instant::now() < until, "the startup did not complete");
        std::thread::sleep(Duration::from_millis(10));
    };
    let mut actions = session.actions.lock().unwrap();
    let notices = servers_started(&mut actions, client, notices, &[]);
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(
        notices[0].starts_with("MCP server \"broken\" failed"),
        "{notices:?}"
    );
}

/// `--proactivity ask` and `proactive` set the mode a Session starts in where the launch names
/// none: over the settings' default mode (proactivity-print.json, noauto-proactive-settings-*, and
/// chunk-7n4mfxe1.js `Kbo` for ask) and over a reopened journal's saved mode (chunk-rh5zq3bb.js:
/// a mode the level decided is pinned; not recorded).
#[test]
fn a_level_starts_in_its_own_mode_over_the_settings_and_a_saved_mode() {
    use crate::application::assembly::permissions::policy;
    use crate::domain::proactivity::Level;
    use Mode::{AcceptEdits, BypassPermissions, DontAsk, Plan};
    let level = |level| Launch {
        proactivity: Some(level),
        ..Launch::default()
    };
    let id = Reopen::Resume("0b2b2b2b-0000-4000-8000-b2b2b2b2b2b2".to_owned());
    let resume = Opening::Launch(Entrypoint::Shell, &id);
    let latest = Opening::Launch(Entrypoint::Shell, &Reopen::Continue);
    let mode = |launch: &Launch, setting: Option<Mode>, saved: Option<Mode>, opening| {
        let settings = SourceSettings {
            default_mode: setting.map(Some),
            ..SourceSettings::default()
        };
        let sources = [(Source::User, &settings)];
        let saved = saved.map(SavedMode::PromptOrKey);
        policy(Entrypoint::Shell, launch, &sources, true, saved, opening).mode
    };
    for (launch, started) in [
        (level(Level::Ask), Mode::Default),
        (level(Level::Proactive), AcceptEdits),
    ] {
        for setting in [AcceptEdits, Plan, DontAsk, BypassPermissions] {
            assert_eq!(mode(&launch, Some(setting), None, resume), started);
        }
        for opening in [resume, latest, Opening::Picker] {
            for saved in [Plan, AcceptEdits] {
                assert_eq!(mode(&launch, None, Some(saved), opening), started);
            }
        }
        // The bypass a level sets aside needs no consent.
        let bypass = SourceSettings {
            default_mode: Some(Some(BypassPermissions)),
            ..SourceSettings::default()
        };
        assert!(!launch.requests_bypass(&[(Source::User, &bypass)]));
        let named = Launch {
            mode: Some(DontAsk),
            ..launch
        };
        assert_eq!(mode(&named, Some(AcceptEdits), None, resume), DontAsk);
    }
    let default = level(Level::Default);
    assert_eq!(mode(&default, Some(DontAsk), None, resume), DontAsk);
    assert_eq!(mode(&default, None, Some(Plan), resume), Plan);
}

/// RYUZI_DISABLE_PROACTIVITY drops the level. `ask` then starts in the default mode as if
/// --permission-mode named it (chunk-8wnzpmd9.js `wl`), `proactive` in the settings' mode.
#[test]
fn a_level_that_is_turned_off_leaves_ask_in_the_default_mode() {
    use crate::domain::proactivity::Level;
    let off = |name: &str| (name == "RYUZI_DISABLE_PROACTIVITY").then(|| "1".to_owned());
    let accept = SourceSettings {
        default_mode: Some(Some(Mode::AcceptEdits)),
        ..SourceSettings::default()
    };
    let started = |level, mode| {
        let launch = Launch {
            proactivity: Some(level),
            mode,
            ..Launch::default()
        };
        let grants = Grants {
            entrypoint: Entrypoint::Print,
            workspace: Path::new(WORKSPACE),
            launch: &launch,
            approved: &[],
            trusted: true,
        };
        let opening = Opening::Launch(Entrypoint::Print, &Reopen::New);
        let sources = [(Source::User, accept.clone())];
        let files = Files::default();
        actions(&grants, &sources, None, opening, false, Bare, &files, &off).mode()
    };
    assert_eq!(started(Level::Ask, None), Mode::Default);
    assert_eq!(started(Level::Ask, Some(Mode::Plan)), Mode::Plan);
    assert_eq!(started(Level::Proactive, None), Mode::AcceptEdits);
}

/// A mode the user changed to is no longer the level's, also once the level's own mode is back:
/// `/resume` then restores a saved plan mode, and else keeps the mode the user changed to over the
/// settings' default mode (chunk-cw4tx8gp.js `s1`, chunk-rh5zq3bb.js `vQn`, chunk-7efwbsvy.js;
/// not recorded).
#[test]
fn a_picked_session_restores_plan_mode_once_the_user_changed_the_mode() {
    use crate::domain::proactivity::Level::{self, Ask, Proactive};
    use Mode::{AcceptEdits, Default, Plan};
    let files = Files::default();
    let plugins = Inventory::default();
    let picked = |level: Level, changes: &[Mode], saved: Option<Mode>| {
        let launch = Launch {
            proactivity: Some(level),
            ..Launch::default()
        };
        let mut inputs = shell_inputs(&plugins);
        inputs.permissions = launch.clone();
        let (session, _) = open(
            inputs,
            ClientCapabilities::all(),
            Bare,
            &mut files.ports(&mut Servers::default()),
        )
        .unwrap();
        for mode in changes {
            session.actions.lock().unwrap().set_shell_mode(*mode);
        }
        let grants = Grants {
            entrypoint: Entrypoint::Shell,
            workspace: Path::new(WORKSPACE),
            launch: &launch,
            approved: &[],
            trusted: true,
        };
        let accept = SourceSettings {
            default_mode: Some(Some(AcceptEdits)),
            ..SourceSettings::default()
        };
        let settings = Settings(vec![(Source::User, accept)]);
        let saved = saved.map(SavedMode::PromptOrKey);
        (session.actions).resume_picked(&grants, saved, &settings, &files);
        let mode = session.actions.lock().unwrap().mode();
        mode
    };
    let mut failures = Vec::new();
    for (level, changes, saved, expected) in [
        // The shell sets the mode of the launch again as it takes the Session over.
        (Proactive, &[AcceptEdits][..], Some(Plan), AcceptEdits),
        (Ask, &[Default], Some(Plan), Default),
        (Proactive, &[Default], Some(Plan), Plan),
        (Proactive, &[Plan, Default, AcceptEdits], Some(Plan), Plan),
        (Ask, &[AcceptEdits, Plan, Default], Some(Plan), Plan),
        (Ask, &[Plan], None, Plan),
        (Ask, &[AcceptEdits, Plan, Default], None, Default),
        (Proactive, &[Default], None, Default),
    ] {
        let mode = picked(level, changes, saved);
        if mode != expected {
            failures.push((level, changes, saved, mode, expected));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
