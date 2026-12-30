//! Interactive Agent replays, including the foreground runner in isolation.

use super::*;
use crate::adapters::output::recording::Wallet;
use crate::application::tools::agent::{Defaults, Fork, Pace, Summaries, Switches};
use crate::application::tools::{self, search};
use crate::domain::agent::Agent;
use crate::domain::command::{Catalog, Command, SkillPrompt};
use crate::domain::worktree;
use serde_json::Value;
use std::sync::mpsc::{Receiver, RecvTimeoutError};

mod agent_modes;
mod agent_switches;
mod choices;
mod draft_interrupt;
pub(super) mod elsewhere;
mod emptied;
mod emptied_doors;
mod emptied_work;
mod limits;
mod messages;
mod names;
mod observers;
mod shell_offer;
mod teammates;
mod wraps;

/// How long the row of a sub-agent stopped with `x` stays.
const ROW_KEPT: Duration = Duration::from_secs(30);

struct Offline {
    ran: Arc<Mutex<Vec<String>>>,
    files: Files,
    /// Holds each command until the test releases it, which then prints what its last `echo`
    /// prints.
    gate: Option<Arc<Mutex<std::sync::mpsc::Receiver<()>>>>,
    /// Runs as an isolated agent's worktree is made, which these Effects refuse without it.
    making: Option<Box<dyn Fn() + Send>>,
}

impl Effects for Offline {
    fn agent_output(&mut self, id: &str, _: &Path, _: &str) -> Result<PathBuf, String> {
        Ok(PathBuf::from(format!(r"D:\t\{id}.output")))
    }

    fn has_shell(&self) -> bool {
        true
    }

    fn bash(
        &mut self,
        shell: &tools::ShellCommand<'_>,
        _: &tools::Cancel,
    ) -> Result<tools::ShellRun, String> {
        self.ran.lock().unwrap().push(shell.command.into());
        let printed = match &self.gate {
            Some(gate) => {
                // The time only ends a test that never releases it.
                let released = gate.lock().unwrap().recv_timeout(Duration::from_secs(300));
                released.map_err(|e| e.to_string())?;
                shell.command.rsplit_once("echo ").map(|(_, word)| word)
            }
            None => shell.command.strip_prefix("echo "),
        };
        Ok(tools::ShellRun {
            output: printed.unwrap_or("").into(),
            code: Some(0),
            ..Default::default()
        })
    }

    fn start_task(
        &mut self,
        shell: &tools::ShellCommand<'_>,
        _: &str,
    ) -> Result<tools::Task, String> {
        self.ran.lock().unwrap().push(shell.command.into());
        Ok(tools::Task {
            id: "own".into(),
            file: PathBuf::from(r"D:\t\own.output"),
        })
    }

    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        file(&self.files, path).ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
        let bytes = self.read(path)?;
        Ok((bytes.len() as u64, Box::new(io::Cursor::new(bytes))))
    }

    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        put_file(&self.files, path, content);
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        file(&self.files, path).is_some()
    }

    fn is_dir(&self, _: &Path) -> bool {
        false
    }

    fn resolved(&self, _: &Path) -> Option<PathBuf> {
        None
    }

    fn find_files(
        &mut self,
        _: &search::FileQuery,
    ) -> Result<search::SearchResult<search::Found>, String> {
        unreachable!()
    }

    fn search(
        &mut self,
        _: &search::LineQuery,
    ) -> Result<search::SearchResult<search::FileHits>, String> {
        unreachable!()
    }

    fn make_agent_worktree(
        &mut self,
        working: &Path,
        name: &str,
        _: &tools::Cancel,
    ) -> Result<tools::agent::Checkout, worktree::Unmade> {
        let making = self.making.as_ref();
        making.ok_or(worktree::Unmade::NotARepository)?();
        Ok(tools::agent::Checkout {
            session: worktree::Session {
                original: working.to_path_buf(),
                path: working.join(".ryuzi").join("worktrees").join(name),
                branch: None,
                repository: working.to_path_buf(),
                lock: None,
                made_from: None,
            },
            verify: Box::new(|_| false),
        })
    }
}

/// What a test sets for a shell with the Agent tool.
#[derive(Default)]
struct Setup {
    policy: Policy,
    /// The skills the Model can load.
    skills: Vec<Command>,
    switches: Switches,
    defaults: Defaults,
    /// The time by which a call waits for its sub-agent under the automatic switch.
    pace: Option<Arc<dyn Pace>>,
    /// The Providers beside the one the conversation goes to.
    others: Vec<Arc<Recording>>,
    /// The agent types of files and of `--agents`, and the one the conversation runs as.
    agents: Vec<Agent>,
    main: Option<&'static str>,
    /// The saved accounts of Anthropic, the first of which the conversation starts on.
    accounts: Option<Arc<Wallet>>,
    /// Where it works, in place of [`read_places`].
    places: Option<Places>,
}

/// A shell whose Agent calls run within their Turn: with the fork type off, a call with
/// run_in_background false waits for its sub-agent.
pub(super) fn agent_shell(
    boot: &mut Boot,
    provider: Recording,
    policy: Policy,
) -> (Shell<'_>, ToolRecord) {
    let switches = Switches {
        fork: Fork::Off,
        ..Switches::default()
    };
    let setup = Setup {
        policy,
        switches,
        ..Setup::default()
    };
    background_shell_from(boot, provider, setup)
}

/// [`agent_shell`] with agent teams on or off.
fn agent_shell_with(
    boot: &mut Boot,
    provider: Recording,
    policy: Policy,
    teams: bool,
) -> (Shell<'_>, ToolRecord) {
    let switches = Switches {
        teams,
        ..Switches::default()
    };
    let setup = Setup {
        policy,
        switches,
        ..Setup::default()
    };
    agent_shell_from(boot, provider, setup)
}

fn agent_shell_from(boot: &mut Boot, provider: Recording, setup: Setup) -> (Shell<'_>, ToolRecord) {
    let ran = Arc::default();
    let files = Files::default();
    let effects: Box<dyn Effects + Send> = Box::new(Offline {
        ran: Arc::clone(&ran),
        files: files.clone(),
        gate: None,
        making: None,
    });
    let places = setup.places.unwrap_or_else(read_places);
    let mut actions = Actions::new(setup.policy, places, effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    actions.enable_agents_with(&Default::default(), setup.agents, None, setup.switches);
    if let Some(main) = setup.main {
        actions
            .run_as(&mut Default::default(), main, &Default::default())
            .unwrap();
    }
    if !setup.skills.is_empty() {
        let expand = |skill: &Command, _: &str| {
            Ok(SkillPrompt {
                body: format!("BODY of {}", skill.name),
                declares_tools: false,
            })
        };
        let catalog = Catalog::new(setup.skills, Vec::new(), false);
        actions = actions.with_skills(catalog, expand, |_, _| Vec::new());
    }
    if let Some(pace) = setup.pace {
        actions.pace_agent_moves(pace);
    }
    actions.set_subagent_defaults(setup.defaults);
    let record = ToolRecord {
        provider: provider.shared(),
        judgement: actions.judgement(),
        ran,
        rules: Default::default(),
        files,
        ended: Default::default(),
    };
    let saved = record.rules.clone();
    let mut providers = vec![record.provider.clone()];
    providers.extend(setup.others);
    let chat = match setup.accounts {
        Some(wallet) => {
            let first = wallet.accounts.lock().unwrap()[0].clone();
            let store = Memory::default().with("anthropic", first);
            chat_over(&providers, Box::new(store.beside(Some(wallet))))
        }
        None => chat(&providers),
    };
    let conversation = talk(chat).0.with_actions(
        Arc::new(Mutex::new(actions)),
        Box::new(move |rule| saved.lock().unwrap().push(rule.text())),
    );
    let mut shell = shell(boot, conversation);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    (shell, record)
}

fn queued(tool: &Value) -> Vec<Content> {
    vec![tool_call(
        tool["id"].as_str().unwrap(),
        tool["name"].as_str().or(tool["tool"].as_str()).unwrap(),
        tool["input"].clone(),
    )]
}

fn result(request: &Request, id: &str) -> String {
    let Some(Message::UserBlocks(blocks)) = request.messages.last() else {
        panic!("{:?}", request.messages);
    };
    let Content::ToolResult(result) = &blocks[0] else {
        panic!("{blocks:?}");
    };
    assert_eq!(result.tool_use_id, id);
    result.content.clone()
}

/// The request that carries the result of the call `id`. A background sub-agent starts at its
/// call, so its first request and its launching conversation's next one go out in either order.
fn follow_up<'a>(requests: &'a [Request], id: &str) -> &'a Request {
    (requests.iter())
        .find(|request| {
            matches!(request.messages.last(), Some(Message::UserBlocks(blocks))
                if matches!(blocks.first(), Some(Content::ToolResult(result))
                    if result.tool_use_id == id))
        })
        .unwrap_or_else(|| panic!("no request carries the result of {id}: {requests:?}"))
}

/// The first request of the sub-agent launched with `prompt`.
fn opened<'a>(requests: &'a [Request], prompt: &str) -> &'a Request {
    (requests.iter())
        .find(|request| request.messages == [user(prompt)])
        .unwrap_or_else(|| panic!("no sub-agent was sent {prompt}: {requests:?}"))
}

pub(super) fn background_shell(boot: &mut Boot, provider: Recording) -> (Shell<'_>, ToolRecord) {
    background_shell_with(boot, provider, false)
}

/// [`background_shell`] with agent teams on or off.
fn background_shell_with(
    boot: &mut Boot,
    provider: Recording,
    teams: bool,
) -> (Shell<'_>, ToolRecord) {
    let switches = Switches {
        teams,
        ..Switches::default()
    };
    let setup = Setup {
        switches,
        ..Setup::default()
    };
    background_shell_from(boot, provider, setup)
}

fn background_shell_from(
    boot: &mut Boot,
    provider: Recording,
    setup: Setup,
) -> (Shell<'_>, ToolRecord) {
    let (mut shell, record) = agent_shell_from(boot, provider, setup);
    let ran = record.ran.clone();
    let files = record.files.clone();
    shell.conversation.background_agents(move || {
        Box::new(Offline {
            ran: ran.clone(),
            files: files.clone(),
            gate: None,
            making: None,
        })
    });
    (shell, record)
}

fn background_run(index: usize) {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-background-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][index];
    let queue = &run["queue"];
    let agent = &queue[0]["queuedToolUse"];
    let model = fixture["argv"][1].as_str().unwrap();
    let mut provider = Recording::new("anthropic", "Anthropic", &[model], Some(model)).turns(vec![
        queued(agent),
        text(queue[1]["text"].as_str().unwrap()),
        vec![],
    ]);
    let release = provider.hold_prompt(agent["input"]["prompt"].as_str().unwrap());
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    let steps = &run["steps"];
    shell.enter(steps[3]["input"]["text"].as_str().unwrap());
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    let requests = record.provider.requests();
    let spec = &requests[0].tools[0];
    assert_eq!(spec.name, run["requests"][1]["toolsOffered"][0]);
    let schema: Value = serde_json::from_str(spec.schema).unwrap();
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-run-120x40.json"
    ))
    .unwrap();
    let expected = &recorded["expected"]["toolDefinitions"]["Agent"]["input_schema"];
    assert_eq!(schema["required"], expected["required"]);
    let props = schema["properties"].as_object().unwrap();
    assert_eq!(
        props.len(),
        expected["properties"].as_object().unwrap().len()
    );
    for (key, value) in props {
        for field in ["type", "enum"] {
            assert_eq!(value[field], expected["properties"][key][field]);
        }
    }
    let id = agent["id"].as_str().unwrap();
    let launch = result(follow_up(&requests, id), id);
    assert!(launch.starts_with("Async agent launched successfully."));
    assert!(launch.contains(".output"));
    opened(&requests, "Say BG_ALPHA.");
    let screen = shell.screen();
    let rows = &steps[7]["rows"];
    for row in [6, 8, 9, 11, 13, 34, 36, 38] {
        assert_eq!(screen[row], rows[row.to_string()]);
    }
    assert!(screen[39].starts_with("  ◯ general-purpose  BG task"));
    release
        .send(text(queue[2]["text"].as_str().unwrap()))
        .unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
}

fn held_agent(run: &Value, model: &str) -> (Recording, std::sync::mpsc::Sender<Vec<Content>>) {
    let scripts = &run["provider"]["scripts"];
    let mut provider = Recording::new("anthropic", "Anthropic", &[model], Some(model)).turns(vec![
        queued(&scripts[0]["toolUse"]),
        text(scripts[1]["text"].as_str().unwrap()),
        vec![],
        text(scripts[3]["text"].as_str().unwrap()),
    ]);
    let release = provider.hold_prompt(scripts[0]["toolUse"]["input"]["prompt"].as_str().unwrap());
    (provider, release)
}

fn navigation(index: usize) {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-navigation-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][index.min(1)];
    let steps = &fixture["launches"][index]["steps"];
    let (provider, release) = held_agent(run, fixture["argv"][1].as_str().unwrap());
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    shell.enter(steps[0]["input"][0]["text"].as_str().unwrap());
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    let mut released = false;
    for step in steps.as_array().unwrap().iter().skip(1) {
        let label = step["label"].as_str().unwrap();
        if matches!(label, "reopen-left" | "key-up") {
            release.send(text("SUB_DOWN done")).unwrap();
            released = true;
            shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
        }
        if label == "exit" && released {
            break;
        }
        let key = match step["input"][0]["keys"][0].as_str().unwrap() {
            "Down" => Key::Down,
            "Up" => Key::Up,
            "Enter" => Key::Enter,
            "Escape" => Key::Esc,
            "Left" => Key::Left,
            "Ctrl+C" => Key::CtrlC,
            other => Key::Char(other.chars().next().unwrap()),
        };
        shell.key(key);
        let screen = shell.screen();
        if let Some(rows) = step["rows"].as_object() {
            for (row, expected) in rows {
                let actual = &screen[row.parse::<usize>().unwrap()];
                let expected = expected.as_str().unwrap();
                if expected.contains("{pad") || expected.contains("finished ·") {
                    assert!(
                        actual.starts_with(expected.split(['{', '·']).next().unwrap()),
                        "{label}: {actual}"
                    );
                    if label == "exit" {
                        assert!(actual.contains("stopped"));
                    }
                } else if expected.starts_with("{rule") {
                    assert!(actual.starts_with('─'));
                } else if !expected.contains("{clock}") && row != "31" {
                    assert_eq!(actual, expected, "{label}");
                }
            }
        }
    }
    assert_eq!(
        record.provider.requests().len(),
        if released { 4 } else { 3 }
    );
    opened(&record.provider.requests(), "Say SUB_DOWN.");
    if !released {
        assert_eq!(shell.conversation.agent_count(), 0);
        assert!(shell.key(Key::CtrlC).contains(&Effect::Exit));
    }
}

// Exercise the same held task through the main conversation's stop tool.
// The recording shows the stop control, but does not invoke TaskStop.
#[test]
fn subagent_tasks_run_1_task_stop() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-tasks-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][0];
    let (mut provider, child) = held_agent(run, fixture["argv"][1].as_str().unwrap());
    let stop = provider.hold_prompt("Stop it.");
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    shell.enter(run["steps"][0]["input"][0]["text"].as_str().unwrap());
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    let requests = record.provider.requests();
    let launch = result(follow_up(&requests, "toolu_ag_tasks_1"), "toolu_ag_tasks_1");
    let id = launch
        .lines()
        .nth(1)
        .unwrap()
        .strip_prefix("agentId: ")
        .unwrap();
    stop.send(vec![tool_call(
        "stop",
        "TaskStop",
        serde_json::json!({"task_id": id}),
    )])
    .unwrap();
    shell.prompt("Stop it.");
    assert_eq!(shell.conversation.agent_count(), 0);
    let requests = record.provider.requests();
    let stopped: Value = serde_json::from_str(&result(&requests[4], "stop")).unwrap();
    assert_eq!(stopped["task_id"], id);
    assert_eq!(stopped["task_type"], "local_agent");
    drop(child);
    shell.tick(Instant::now());
    assert_eq!(record.provider.requests().len(), 5);
}

#[test]
fn subagent_navigation_run_1() {
    navigation(0);
}

#[test]
fn subagent_navigation_run_2() {
    navigation(1);
}

#[test]
fn subagent_navigation_run_3() {
    navigation(2);
}

#[test]
fn subagent_tasks_run_1() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-tasks-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][0];
    let steps = &run["steps"];
    let (provider, release) = held_agent(run, fixture["argv"][1].as_str().unwrap());
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    let scratch = Scratch::new("agent-tasks");
    let writer = Writer::create(
        scratch.0.join("session.jsonl"),
        Path::new(fixture_path!("ws")),
        Entrypoint::Shell,
    );
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.enter(steps[0]["input"][0]["text"].as_str().unwrap());
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    for row in [8, 9, 11, 13, 36, 38] {
        assert_eq!(shell.screen()[row], steps[0]["rows"][row.to_string()]);
    }
    shell.enter("/tasks");
    let screen = shell.screen();
    for row in [33, 36, 37, 39] {
        assert_eq!(screen[row], steps[1]["rows"][row.to_string()]);
    }
    assert!(screen[34].starts_with("  general-purpose · "));
    assert!(screen[34].ends_with(" · Opus 5.5"));
    shell.key(Key::Esc);
    for row in [34, 36, 38] {
        assert_eq!(shell.screen()[row], steps[2]["rows"][row.to_string()]);
    }
    release
        .send(text(
            run["provider"]["scripts"][2]["text"].as_str().unwrap(),
        ))
        .unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    shell.enter("/tasks");
    let screen = shell.screen();
    for row in [13, 17, 32, 34, 35, 37] {
        assert_eq!(screen[row], steps[3]["rows"][row.to_string()]);
    }
    shell.key(Key::Esc);
    for row in [37, 39] {
        assert_eq!(shell.screen()[row], steps[4]["rows"][row.to_string()]);
    }
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4);
    opened(&requests, "Say SUB_TASKS.");
    assert!(
        matches!(requests[3].messages.last(), Some(Message::User(note))
        if note.contains("toolu_ag_tasks_1") && note.contains("SUB_TASKS done"))
    );
    let launch = result(follow_up(&requests, "toolu_ag_tasks_1"), "toolu_ag_tasks_1");
    let id = launch
        .lines()
        .nth(1)
        .unwrap()
        .strip_prefix("agentId: ")
        .unwrap();
    let path = scratch
        .0
        .join(format!("session/subagents/agent-{id}.meta.json"));
    let metadata: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(metadata, fixture["expected"]["files"]["metadata"][0]);
}

#[test]
fn subagent_background_run_1() {
    background_run(0);
}

#[test]
fn subagent_background_run_2() {
    background_run(1);
}

#[test]
fn subagents_parallel_run_1() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagents-parallel-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][0];
    let queue = &run["queue"];
    let agents = queue[0]["queuedToolUses"].as_array().unwrap();
    let mut provider = anthropic().turns(vec![
        agents.iter().flat_map(queued).collect(),
        text(queue[1]["text"].as_str().unwrap()),
        vec![],
        vec![],
        text(queue[4]["text"].as_str().unwrap()),
    ]);
    let gates = agents
        .iter()
        .map(|agent| provider.hold_prompt(agent["input"]["prompt"].as_str().unwrap()))
        .collect::<Vec<_>>();
    let mut boot = Boot::default();
    let scratch = Scratch::new("parallel-agents");
    let (mut shell, record) = background_shell(&mut boot, provider);
    let writer = Writer::create(
        scratch.0.join("session.jsonl"),
        Path::new(fixture_path!("ws")),
        Entrypoint::Shell,
    );
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    let steps = &run["steps"];
    shell.enter(steps[3]["input"]["text"].as_str().unwrap());
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    let screen = shell.screen();
    let rows = &steps[6]["rows"];
    for row in [6, 8, 9, 10, 12, 14, 33, 35, 37] {
        assert_eq!(screen[row], rows[row.to_string()]);
    }
    let requests = record.provider.requests();
    let prompt = |agent: &Value| agent["input"]["prompt"].as_str().unwrap().to_owned();
    assert_eq!(
        opened(&requests, &prompt(&agents[0])).tools,
        opened(&requests, &prompt(&agents[1])).tools
    );
    for (i, agent) in agents.iter().enumerate() {
        opened(&requests, &prompt(agent));
        assert!(screen[38 + i].starts_with(
            rows[(38 + i).to_string()]
                .as_str()
                .unwrap()
                .trim_end_matches("2s")
                .trim_end()
        ));
        gates[i]
            .send(text(queue[2 + i]["text"].as_str().unwrap()))
            .unwrap();
        // Both completions arrive before the next redraw, as in request 6.
        let until = Instant::now() + Duration::from_secs(10);
        while shell.conversation.agent_count() != 1 - i {
            assert!(Instant::now() < until);
            thread::yield_now();
        }
    }
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() >= 5);
    let screen = shell.screen();
    let rows = &steps[8]["rows"];
    for row in [8, 9, 10, 12, 14, 20, 39] {
        assert_eq!(screen[row], rows[row.to_string()]);
    }
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 5);
    let Some(Message::UserBlocks(notes)) = requests[4].messages.last() else {
        panic!("expected both notifications");
    };
    assert_eq!(notes.len(), 2);
    for (i, note) in notes.iter().enumerate() {
        let Content::Text(note) = note else { panic!() };
        let expected = &run["requests"][5]["messages"][5]["blocks"][i];
        for key in ["tool-use-id", "summary", "result"] {
            assert!(note.contains(expected[key].as_str().unwrap()), "{note}");
        }
        assert!(screen[16 + 2 * i].contains(expected["summary"].as_str().unwrap()));
    }
    let folder = scratch.0.join("session/subagents");
    let mut journals = Vec::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().unwrap() == "jsonl" {
            assert!(path.with_extension("meta.json").is_file());
            journals.push(std::fs::read_to_string(path).unwrap());
        }
    }
    assert_eq!(journals.len(), 2);
    for (i, prompt) in ["Say PAR_A.", "Say PAR_B."].iter().enumerate() {
        let journal = journals.iter().find(|j| j.contains(prompt)).unwrap();
        assert!(journal.contains(queue[2 + i]["text"].as_str().unwrap()));
        assert!(!journal.contains(queue[3 - i]["text"].as_str().unwrap()));
    }
}

#[test]
fn subagent_bash_prompt_background_run_1() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/subagent-bash-prompt-120x40.json"
    ))
    .unwrap();
    let queue = &fixture["queues"]["bash"];
    let steps = &fixture["steps"];
    for deny in [false, true] {
        let mut provider = anthropic().turns(vec![
            queued(&queue[0]),
            text(queue[1]["text"].as_str().unwrap()),
            vec![],
            text(queue[3]["text"].as_str().unwrap()),
            text(queue[4]["text"].as_str().unwrap()),
        ]);
        let release = provider.hold_prompt(queue[0]["input"]["prompt"].as_str().unwrap());
        let mut boot = Boot::default();
        let (mut shell, record) = background_shell(&mut boot, provider);
        shell.enter(steps[0]["input"]["text"].as_str().unwrap());
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
        let requests = record.provider.requests();
        assert!(
            result(follow_up(&requests, "toolu_pm_aa_1"), "toolu_pm_aa_1").contains("Async agent")
        );
        if deny {
            tools::judged(&record.judgement).cycle_to(Mode::DontAsk);
        }
        release.send(queued(&queue[2])).unwrap();
        if !deny {
            shell.wait(|s| s.conversation.panel(WIDTH).is_some());
            let screen = shell.screen();
            for row in [6, 8, 9, 11, 13, 27, 28, 31] {
                assert_eq!(screen[row], steps[0]["rows"][row.to_string()]);
            }
            assert!(record.ran().is_empty());
            shell.key(Key::Enter);
        }
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
        assert!(record.rules().is_empty());
        if deny {
            assert!(record.ran().is_empty());
        } else {
            assert_eq!(record.ran(), ["mkdir probe-dir-4"]);
            assert_eq!(shell.screen()[17], steps[1]["rows"]["17"]);
            assert_eq!(shell.screen()[39], steps[1]["rows"]["39"]);
        }
    }
}

#[test]
fn subagent_escape_run_2() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-escape-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][1];
    let steps = &run["steps"];
    let queue = &run["queue"];
    let mut provider = anthropic().turns(vec![
        queued(&queue[0]["queuedToolUse"]),
        text(queue[1]["text"].as_str().unwrap()),
        vec![],
        text(queue[3]["text"].as_str().unwrap()),
        text(queue[4]["text"].as_str().unwrap()),
    ]);
    let release = provider.hold_prompt("Say the word SUB_ALPHA.");
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    shell.enter(steps[3]["input"]["text"].as_str().unwrap());
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    for step in [5, 8] {
        if step == 8 {
            shell.key(Key::Esc);
        }
        let screen = shell.screen();
        for row in [6, 8, 9, 11, 13, 34, 38] {
            assert_eq!(screen[row], steps[step]["rows"][row.to_string()]);
        }
        assert!(screen[39].starts_with("  ◯ general-purpose  Say SUB_ALPHA"));
    }
    let next = steps[9]["input"]["text"].as_str().unwrap();
    shell.prompt(next);
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[3].messages.last(), Some(&user(next)));
    assert!(!format!("{:?}", requests[3].messages).contains("interrupted by user"));
    release
        .send(text(queue[2]["text"].as_str().unwrap()))
        .unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    let screen = shell.screen();
    for row in [8, 11, 13, 15, 17, 19, 23, 37, 39] {
        assert_eq!(screen[row], steps[13]["rows"][row.to_string()]);
    }
    let requests = record.provider.requests();
    assert!(
        matches!(requests[4].messages.last(), Some(Message::User(note))
        if note.contains("toolu_sa_te_1") && note.contains("SUB_ALPHA done"))
    );
}

#[test]
fn subagent_detailed_transcript_run_1() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-detailed-transcript-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][0];
    let steps = &run["steps"];
    let model = fixture["argv"][1].as_str().unwrap();
    let (provider, _release) = held_agent(run, model);
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    let scratch = Scratch::new("agent-detail");
    let writer = Writer::create(
        scratch.0.join("session.jsonl"),
        Path::new(fixture_path!("ws")),
        Entrypoint::Shell,
    );
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.enter(steps[0]["input"][0]["text"].as_str().unwrap());
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    for step in 0..=2 {
        if step > 0 {
            shell.key(Key::CtrlO);
        }
        let rows = &steps[step]["rows"];
        let screen = shell.screen();
        if step == 1 {
            for row in [8, 9, 10, 14, 16] {
                assert_eq!(screen[row], rows[row.to_string()]);
            }
            assert_eq!(screen[11].trim(), "Say SUB_EXPAND.");
            assert!(screen[13].ends_with(model));
            assert_eq!(screen[39], view::DETAILED_FOOTER);
        } else {
            for row in [8, 9, 11, 13, 36, 38] {
                assert_eq!(screen[row], rows[row.to_string()]);
            }
            assert!(screen[39].starts_with("  ◯ general-purpose  Say SUB_EXPAND"));
        }
    }
    shell.key(Key::CtrlC);
    assert_eq!(shell.screen()[15], steps[3]["rows"]["15"]);
    assert!(shell.screen()[39].contains("stopped · "));
    let requests = record.provider.requests();
    let launch = result(follow_up(&requests, "toolu_ag_exp_1"), "toolu_ag_exp_1");
    let id = launch
        .lines()
        .nth(1)
        .unwrap()
        .strip_prefix("agentId: ")
        .unwrap();
    let path = scratch
        .0
        .join(format!("session/subagents/agent-{id}.meta.json"));
    shell.wait(|_| {
        std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .is_some_and(|meta| meta == fixture["expected"]["files"]["metadata"][0])
    });
    assert_eq!(record.provider.requests().len(), 3);
    assert!(shell.key(Key::CtrlC).contains(&Effect::Exit));
}

#[test]
fn subagent_run() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-run-120x40.json"
    ))
    .unwrap();
    for run in fixture["launches"].as_array().unwrap() {
        let queue = &run["queue"];
        let agent = &queue[0]["queuedToolUse"];
        // Replay the two replies in their recorded roles, with the child first.
        let child = queue[2]["text"].as_str().unwrap();
        let main = queue[1]["text"].as_str().unwrap();
        let turns = vec![queued(agent), text(child), text(main)];
        let mut provider = anthropic().turns(turns);
        (provider.input_tokens, provider.output_tokens) = (12, 5);
        let mut boot = Boot::default();
        let setup = Setup {
            switches: Switches {
                fork: Fork::Off,
                ..Switches::default()
            },
            ..Setup::default()
        };
        let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
        let steps = &run["steps"];
        let steps_rx = shell.conversation.hold_steps();
        shell.enter(steps[3]["input"]["text"].as_str().unwrap());
        let resume = at_step(&steps_rx, ToolStep::Running);
        shell.tick(Instant::now());
        let rows = &steps[6]["rows"];
        assert_eq!(shell.screen()[6], rows["6"]);
        let title = rows["8"].as_str().unwrap().strip_prefix("● ").unwrap();
        assert_blinking(&shell.screen()[8], title);
        drop(steps_rx);
        resume.send(()).unwrap();
        shell.wait(|s| !s.conversation.busy());
        let requests = record.provider.requests();
        assert_eq!(
            requests[0].tools[0].name,
            run["requests"][1]["toolsOffered"][0]
        );
        assert_eq!(requests.len(), 3);
        assert_eq!(requests[1].messages, [user("Say the word SUB_ALPHA.")]);
        // The sub-agent is offered Agent, as recorded (requests[3]; f12-background-and-delegated-work/02).
        let recorded_tools = run["requests"][3]["toolsOffered"].as_array().unwrap();
        assert!(recorded_tools.iter().any(|tool| tool == "Agent"));
        assert!(requests[1].tools.iter().any(|tool| tool.name == "Agent"));
        assert!(result(&requests[2], "toolu_sa_tr_1").contains(child));
        let screen = shell.screen();
        assert_eq!(screen[8], rows["8"]);
        // Its totals, and its report in the detailed transcript
        // (agent-switches-120x40.json, disable-agent).
        assert_eq!(screen[9], "  ⎿ \u{a0}Done (17 tokens)");
        assert_eq!(screen[12], steps[8]["rows"]["11"]);
        shell.key(Key::CtrlO);
        let detailed = shell.screen();
        assert_eq!(detailed[8], rows["8"]);
        assert!(detailed[9].ends_with(child));
        assert_eq!(detailed[11].trim(), agent["input"]["prompt"]);
        assert!(detailed[13].ends_with(&requests[1].model));
        shell.key(Key::CtrlO);
        assert_eq!(shell.screen()[8..12], screen[8..12]);
    }
}

/// The detailed transcript stamps an Agent call as it stamps the reply after it: the configured
/// `timeFormat` and `timeZone` at the instant, then the Model, at the right edge (ticket 73's
/// clock cases: Europe/Dublin in winter and summer, the UTC override and an unknown zone).
#[test]
fn agent_and_reply_stamps_share_the_clock() {
    use crate::adapters::output::settings::transcript::Preferences;
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-run-120x40.json"
    ))
    .unwrap();
    let queue = &fixture["launches"][0]["queue"];
    let summer = 1_784_161_800_000; // 2026-07-16T00:30Z
    for (format, zone, ms, stamp) in [
        (
            "%Y-%m-%d %H:%M",
            "Europe/Dublin",
            1_768_478_400_000, // 2026-01-15T12:00Z
            "2026-01-15 12:00",
        ),
        ("", "Europe/Dublin", summer, "01:30 AM"),
        ("24-hour-utc", "Europe/Dublin", summer, "00:30Z"),
        // The system zone reads 13:05 under unit tests.
        ("24-hour", "Nowhere/Land", summer, "13:05"),
    ] {
        let turns = vec![
            queued(&queue[0]["queuedToolUse"]),
            text(queue[2]["text"].as_str().unwrap()),
            text(queue[1]["text"].as_str().unwrap()),
        ];
        let mut boot = Boot::default();
        let (mut shell, record) =
            agent_shell(&mut boot, anthropic().turns(turns), Policy::default());
        shell.conversation.preferences = Preferences::stopped(format, zone, ms);
        shell.enter("Run the agent.");
        shell.wait(|s| !s.conversation.busy());
        let model = record.provider.requests()[0].model.clone();
        let expected = format!("{stamp} {model}");
        let labels: Vec<&str> = (shell.transcript.iter())
            .filter_map(|entry| match entry {
                Entry::Agent { label, .. }
                | Entry::Reply {
                    label: Some(label), ..
                } => Some(label.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(labels, [&expected, &expected], "{format:?} {zone:?}");
        // The reply right after the Agent's rows draws no stamp of its own.
        shell.key(Key::CtrlO);
        let screen = shell.screen();
        assert_eq!(
            screen[13],
            format!("{expected:>119}"),
            "{format:?} {zone:?}"
        );
    }
}

#[test]
fn subagent_bash() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-bash-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][0];
    let queue = &run["queue"];
    let turns = vec![
        queued(&queue[0]["queuedToolUse"]),
        queued(&queue[2]["queuedToolUse"]),
        text(queue[3]["text"].as_str().unwrap()),
        text(queue[4]["text"].as_str().unwrap()),
    ];
    let mut boot = Boot::default();
    let (mut shell, record) = agent_shell(&mut boot, anthropic().turns(turns), Policy::default());
    let steps = &run["steps"];
    shell.prompt(steps[3]["input"]["text"].as_str().unwrap());
    assert_eq!(record.ran(), ["echo sub-one"]);
    for step in [7, 10] {
        let screen = shell.screen();
        let rows = &steps[step]["rows"];
        assert_eq!(screen[6], rows["6"]);
        assert_eq!(screen[8], rows["8"]);
        assert_eq!(screen[12], rows["17"]);
        if step == 7 {
            shell.key(Key::Enter);
        }
    }
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4);
    assert_eq!(
        result(&requests[2], "toolu_sa_tp_bash"),
        run["requests"][4]["messages"][3]["blocks"][0]["content"]
    );
    assert!(result(&requests[3], "toolu_sa_tp_1").contains("SUB_PERM_DONE"));
}

#[test]
fn subagent_bash_prompt() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/subagent-bash-prompt-120x40.json"
    ))
    .unwrap();
    let queue = &fixture["queues"]["bash"];
    let turns = vec![
        queued(&queue[0]),
        queued(&queue[2]),
        text(queue[3]["text"].as_str().unwrap()),
        text(queue[4]["text"].as_str().unwrap()),
    ];
    let mut boot = Boot::default();
    let (mut shell, record) = agent_shell(&mut boot, anthropic().turns(turns), Policy::default());
    let steps = &fixture["steps"];
    shell.enter(steps[0]["input"]["text"].as_str().unwrap());
    shell.wait(|s| s.conversation.panel(WIDTH).is_some() || !s.conversation.busy());
    // The prompt can open before the row says what the sub-agent calls.
    shell.wait(|s| s.screen()[9] != "  ⎿ \u{a0}Initializing…");
    let screen = shell.screen();
    let rows = &steps[0]["rows"];
    for row in [6, 8, 27, 28, 31] {
        assert_eq!(screen[row], rows[row.to_string()]);
    }
    assert_eq!(screen[9], "  ⎿ \u{a0}Bash(mkdir probe-dir-4)");
    assert!(record.ran().is_empty());
    assert_eq!(record.provider.requests().len(), 2);
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(record.ran(), ["mkdir probe-dir-4"]);
    assert!(record.rules().is_empty());
    assert_eq!(shell.screen()[12], steps[1]["rows"]["17"]);
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[1].messages, [user("Run mkdir probe-dir-4.")]);
    assert_eq!(
        result(&requests[2], "toolu_pm_aa_bash"),
        tools::bash::NO_OUTPUT
    );
    assert!(result(&requests[3], "toolu_pm_aa_1").contains("SUB_ASK_DONE"));
}

#[test]
fn subagent_write_modes() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/authorization/subagent-write-modes-120x40.json"
    ))
    .unwrap();
    let path = fixture_path!("ws", "sub-note.txt");
    for case in fixture["cases"].as_array().unwrap() {
        let mode = case["argv"][1].as_str().unwrap();
        let expect = &case["expect"];
        let mut queue = fixture["queues"][mode].clone();
        queue[2]["input"]["file_path"] = path.into();
        let turns = vec![
            queued(&queue[0]),
            queued(&queue[2]),
            text(queue[3]["text"].as_str().unwrap()),
            text(queue[4]["text"].as_str().unwrap()),
        ];
        let mut policy = Policy::default();
        policy.mode = match mode {
            "acceptEdits" => Mode::AcceptEdits,
            "plan" => Mode::Plan,
            _ => unreachable!(),
        };
        let mut boot = Boot::default();
        let (mut shell, record) = agent_shell(&mut boot, anthropic().turns(turns), policy);
        let first = &fixture["steps"][0];
        shell.enter(first["input"]["text"].as_str().unwrap());
        shell.wait(|s| s.conversation.panel(WIDTH).is_some() || !s.conversation.busy());
        let screen = shell.screen();
        assert_eq!(screen[6], first["rows"]["6"]);
        assert_eq!(screen[8], first["rows"]["8"]);
        assert_eq!(
            shell.conversation.panel(WIDTH).is_some(),
            expect["question"]
        );
        if mode == "plan" {
            for row in [27, 28, 31, 34] {
                assert_eq!(screen[row], fixture["questions"]["plan"][row.to_string()]);
            }
            assert!(record.file(path).is_none());
        }
        shell.key(Key::Esc);
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(shell.screen()[12], fixture["outcomes"][mode]["17"]);
        assert!(record.rules().is_empty());
        let requests = record.provider.requests();
        assert_eq!(requests.len(), 4);
        let expected = &expect["fifthRequestToolResult"];
        let write = result(&requests[2], expected["tool_use_id"].as_str().unwrap());
        if mode == "plan" {
            assert!(write.starts_with(expected["content"].as_str().unwrap()));
            assert!(record.files.lock().unwrap().is_empty());
        } else {
            assert!(write.contains(path));
            assert_eq!(record.file(path).unwrap(), expect["subNoteTxtBytesUtf8"]);
        }
        assert!(result(&requests[3], queue[0]["id"].as_str().unwrap()).contains("SUB_WRITE_DONE"));
    }
}

#[test]
fn subagent_escape() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-escape-120x40.json"
    ))
    .unwrap();
    // Run 1 holds the main continuation after the agent has answered. Run 2
    // needs a concurrent agent that outlives the first main Turn.
    let run = &fixture["launches"][0];
    let queue = &run["queue"];
    let turns = vec![
        queued(&queue[0]["queuedToolUse"]),
        text(queue[2]["text"].as_str().unwrap()),
    ];
    let (provider, gate) = anthropic().turns(turns).gated(&["ok"]);
    let mut boot = Boot::default();
    let (mut shell, record) = agent_shell(&mut boot, provider, Policy::default());
    let steps = &run["steps"];
    shell.enter(steps[3]["input"]["text"].as_str().unwrap());
    shell.wait(|_| record.provider.requests().len() == 3);
    assert_eq!(shell.screen()[8], steps[5]["rows"]["8"]);
    shell.key(Key::Esc);
    drop(gate);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(shell.screen()[8], steps[8]["rows"]["8"]);
    assert!(shell.screen()[12].contains("Interrupted"));
    let next = steps[9]["input"]["text"].as_str().unwrap();
    shell.prompt(next);
    let screen = shell.screen();
    assert!(screen.iter().any(|line| line == &steps[13]["rows"]["19"]));
    assert!(screen.iter().any(|line| line == &steps[13]["rows"]["21"]));
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4);
    let messages = &requests[3].messages;
    assert_eq!(messages.last(), Some(&user(next)));
    let marker = &run["requests"][4]["messages"][3]["blocks"][1]["text"];
    assert!(messages.iter().any(|message| {
        matches!(message, Message::UserBlocks(blocks)
            if blocks.contains(&Content::Text(marker.as_str().unwrap().into())))
    }));
}

#[test]
fn subagent_detailed_transcript() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-detailed-transcript-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][0];
    let scripts = &run["provider"]["scripts"];
    let model = fixture["argv"][1].as_str().unwrap();
    let mut provider = Recording::new("anthropic", "Anthropic", &[model], Some(model)).turns(vec![
        queued(&scripts[0]["toolUse"]),
        text(scripts[1]["text"].as_str().unwrap()),
        vec![],
    ]);
    let release = provider.hold_prompt(scripts[0]["toolUse"]["input"]["prompt"].as_str().unwrap());
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    let steps = &run["steps"];
    shell.enter(steps[0]["input"][0]["text"].as_str().unwrap());
    shell.wait(|_| record.provider.requests().len() == 3);
    shell.tick(Instant::now());
    let requests = record.provider.requests();
    let launch = result(follow_up(&requests, "toolu_ag_exp_1"), "toolu_ag_exp_1");
    assert!(launch.contains("Async agent launched"));
    opened(&requests, "Say SUB_EXPAND.");
    for step in [0, 1, 2] {
        if step > 0 {
            shell.key(Key::CtrlO);
        }
        let screen = shell.screen();
        let rows = &steps[step]["rows"];
        assert_eq!(screen[8], rows["8"]);
        if step == 1 {
            assert_eq!(screen[9], rows["9"]);
            assert_eq!(screen[10], rows["10"]);
            assert_eq!(
                screen[11],
                rows["11"].as_str().unwrap().replace("{pad7}", "       ")
            );
            assert_eq!(screen[13].trim(), format!("01:05 PM {model}"));
            assert_eq!(screen[14], rows["14"]);
            assert_eq!(screen[39], view::DETAILED_FOOTER);
        } else {
            assert_eq!(screen[9], rows["9"]);
            assert_eq!(screen[11], rows["11"]);
        }
    }
    release
        .send(text(scripts[2]["text"].as_str().unwrap()))
        .unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    let requests = record.provider.requests();
    assert!(
        matches!(requests[3].messages.last(), Some(Message::User(note))
        if note.contains("SUB_EXPAND done") && note.contains("toolu_ag_exp_1"))
    );
}

/// fixtures/background/failed-subagent-request.json: a failed background agent stays listed
/// until it is cleared, and a Session reset forgets it with the finished agents. The footer
/// lists no agent afterwards, and two Escapes open the rewind picker as in a Session that never
/// had one, also when its view was open.
#[test]
fn a_session_reset_forgets_a_failed_background_agent() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/failed-subagent-request.json"
    ))
    .unwrap();
    let failure = TurnError::Answered(Box::new(Answer {
        status: 400,
        message: "mock-provider: invalid request".into(),
        ..Answer::default()
    }));
    // The sub-agent's first request and the conversation's next one go out in either order, so
    // the failure is the sub-agent's by its prompt.
    let (mut provider, gate) = anthropic()
        .turns(vec![
            queued(&fixture["agent"]),
            text(fixture["mainReply"].as_str().unwrap()),
        ])
        .scripted(Vec::new(), None);
    let prompt = fixture["agent"]["input"]["prompt"].as_str().unwrap();
    provider.fail_prompt(prompt, failure);
    drop(gate);
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    shell.enter(fixture["prompt"].as_str().unwrap());
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    let replied = fixture["mainReply"].as_str().unwrap();
    let rows = shell.screen();
    assert!(rows.iter().any(|row| row.contains(replied)), "{rows:#?}");
    let listed = |shell: &Shell| {
        shell
            .screen()
            .iter()
            .any(|row| row.contains("general-purpose  Run failing agent"))
    };
    assert!(listed(&shell), "{:#?}", shell.screen());
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    shell.conversation.reset_session();
    assert!(!listed(&shell), "{:#?}", shell.screen());
    shell.key(Key::Esc);
    shell.key(Key::Esc);
    assert!(shell.conversation.rewind_open(), "{:#?}", shell.screen());
}

fn kill_agents() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/kill-agents-120x40.json"
    ))
    .unwrap()
}

/// The step of `case` in the stop chord's recording taken after `label`.
fn kill_step<'a>(fixture: &'a Value, case: &str, label: &str) -> &'a Value {
    let steps = fixture["cases"][case]["steps"].as_array().unwrap();
    steps.iter().find(|step| step["after"] == label).unwrap()
}

/// A recorded row, its leading spaces written `{padToN}`.
fn kill_row(step: &Value, row: usize) -> String {
    let row = step["rows"][row.to_string()].as_str().unwrap();
    match row.strip_prefix("{padTo") {
        Some(rest) => {
            let (pad, text) = rest.split_once('}').unwrap();
            format!("{}{text}", " ".repeat(pad.parse().unwrap()))
        }
        None => row.into(),
    }
}

/// Ctrl+X then Ctrl+K, both read at `at`.
pub(super) fn stop_chord(shell: &mut Shell, at: Instant) {
    let mut parser = keys::Parser::default();
    let mut inputs = parser.push("\x18\x0b");
    inputs.extend(parser.flush());
    for input in inputs {
        let effects = shell.take_console_input(None, false, input, at, WIDTH, HEIGHT);
        assert!(effects.is_empty(), "{effects:?}");
    }
}

/// The agent case of fixtures/terminal/kill-agents-120x40.json: its sub-agent is held at the
/// Provider until the returned sender releases it.
pub(super) fn held_kill_agent(boot: &mut Boot) -> (Shell<'_>, ToolRecord, Sender<Vec<Content>>) {
    let fixture = kill_agents();
    let case = &fixture["cases"]["agent"];
    let queue = &case["queue"];
    let model = case["argv"][1].as_str().unwrap();
    let mut provider = Recording::new("anthropic", "Anthropic", &[model], Some(model)).turns(vec![
        vec![tool_call(
            "toolu_kill_1",
            "Agent",
            queue[0]["input"].clone(),
        )],
        text(queue[1].as_str().unwrap()),
        vec![],
        text(queue[3].as_str().unwrap()),
    ]);
    let release = provider.hold_prompt(queue[0]["input"]["prompt"].as_str().unwrap());
    let (mut shell, record) = background_shell(boot, provider);
    shell.enter(case["steps"][0]["text"].as_str().unwrap());
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    (shell, record, release)
}

/// fixtures/terminal/kill-agents-120x40.json, agent: the first chord leaves the held agent
/// running and asks for another press for 3 s; a chord after the window asks again, and one
/// inside it stops the agent with the stop notice of Ctrl+C (F12 R7).
#[test]
fn kill_agents_agent() {
    let fixture = kill_agents();
    let step = |label| kill_step(&fixture, "agent", label);
    let sent = |label| step(label)["sentAtMs"].as_u64().unwrap();
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    let running = step("running");
    let screen = shell.screen();
    assert_eq!(screen[13], kill_row(running, 13));
    assert!(screen[39].starts_with("  ◯ general-purpose  BG task"));
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms - sent("first-k"));
    for label in ["first-k", "late-k"] {
        stop_chord(&mut shell, at(sent(label)));
        let screen = shell.screen();
        assert_eq!(screen[32], kill_row(step(label), 32), "{label}");
        assert_eq!(screen[13], kill_row(step(label), 13), "{label}");
        assert_eq!(shell.conversation.agent_count(), 1, "{label}");
        if label == "first-k" {
            let expired = step("expired")["atMs"].as_u64().unwrap()
                - step("first-k")["atMs"].as_u64().unwrap();
            shell.composer.expire(at(sent("first-k") + expired));
            assert!(!shell.screen()[32].contains("again to stop"));
        }
    }
    stop_chord(&mut shell, at(sent("confirm-k")));
    let confirmed = step("confirm-k");
    let screen = shell.screen();
    assert_eq!(screen[15], kill_row(confirmed, 15));
    assert!(!screen[32].contains("again to stop"), "{}", screen[32]);
    assert!(screen[39].starts_with("  ◯ general-purpose  BG task"));
    assert!(screen[39].contains("stopped · "), "{}", screen[39]);
    assert_eq!(shell.conversation.agent_count(), 0);
    assert!(shell.key(Key::CtrlC).is_empty());
    assert!(shell.key(Key::CtrlC).contains(&Effect::Exit));
}

/// The exit hint and the list's first row of fixtures/background/second-interrupt-120x40.json's
/// `agent-background-pair`, right after its second Ctrl+C.
fn second_interrupt_rows() -> [(usize, String); 2] {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/second-interrupt-120x40.json"
    ))
    .unwrap();
    let case = (fixture["cases"].as_array().unwrap().iter())
        .find(|case| case["name"] == "agent-background-pair")
        .unwrap();
    let pair = (case["steps"].as_array().unwrap().iter())
        .find(|step| step["after"] == "pair")
        .unwrap();
    [36, 38].map(|row| (row, pair["rows"][row.to_string()].as_str().unwrap().into()))
}

/// A Ctrl+C that stopped the running sub-agent: it arms the exit and says so, and a second
/// within the window exits.
fn assert_stopped_and_armed(shell: &mut Shell, at: Instant) {
    assert_eq!(shell.conversation.agent_count(), 0);
    let screen = shell.screen();
    assert!(
        screen
            .iter()
            .any(|row| row == "∷ Background agents stopped"),
        "{screen:?}"
    );
    for (row, expected) in second_interrupt_rows() {
        assert_eq!(screen[row], expected, "{screen:#?}");
    }
    assert!(screen[39].contains("stopped · "), "{}", screen[39]);
    let next = at + Duration::from_millis(300);
    let effects = shell.input(Input::Key(Key::CtrlC), next, WIDTH, HEIGHT);
    assert_eq!(effects, [Effect::Exit]);
}

/// fixtures/background/second-interrupt-120x40.json, agent-background-apart: with the Turn
/// stopped, the next Ctrl+C stops the sub-agent and arms the exit.
#[test]
fn a_ctrl_c_that_stops_the_agents_arms_the_exit() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    let at = Instant::now();
    let effects = shell.input(Input::Key(Key::CtrlC), at, WIDTH, HEIGHT);
    assert!(effects.is_empty(), "{effects:?}");
    assert_stopped_and_armed(&mut shell, at);
}

/// fixtures/background/second-interrupt-120x40.json, agent-background-pair: a second Ctrl+C that
/// comes while the stopped Turn still winds down, here on its held first record, is a first press
/// of the exit: it stops the sub-agent and arms it.
#[test]
fn a_second_ctrl_c_during_a_stopped_turns_wind_down_is_a_first_press() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = held_kill_agent(&mut boot);
    let (entered, writing) = std::sync::mpsc::channel();
    let (release, held) = std::sync::mpsc::channel();
    let journal = super::HeldJournal {
        hold_at: 0,
        entered,
        release: Some(held),
        records: Default::default(),
        gave_up: Default::default(),
    };
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(journal)), &Reopened::default());
    shell.enter("Held");
    writing.recv_timeout(Duration::from_secs(10)).unwrap();
    let at = Instant::now();
    let effects = shell.input(Input::Key(Key::CtrlC), at, WIDTH, HEIGHT);
    assert!(effects.is_empty(), "{effects:?}");
    assert!(shell.conversation.stopping());
    let second = at + Duration::from_millis(25);
    let effects = shell.input(Input::Key(Key::CtrlC), second, WIDTH, HEIGHT);
    assert!(effects.is_empty(), "{effects:?}");
    assert_stopped_and_armed(&mut shell, second);
    release.send(()).unwrap();
}

/// fixtures/background/second-interrupt-120x40.json, bash-pair: with no sub-agent, a second
/// Ctrl+C that comes while the stopped Turn still winds down arms the exit.
#[test]
fn a_second_ctrl_c_during_a_wind_down_without_agents_arms_the_exit() {
    let mut boot = Boot::default();
    let (mut shell, _record) = tool_shell(&mut boot, vec![text("Done.")], allow_bash(), None);
    let (entered, writing) = std::sync::mpsc::channel();
    let (release, held) = std::sync::mpsc::channel();
    let journal = super::HeldJournal {
        hold_at: 0,
        entered,
        release: Some(held),
        records: Default::default(),
        gave_up: Default::default(),
    };
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(journal)), &Reopened::default());
    shell.enter("Held");
    writing.recv_timeout(Duration::from_secs(10)).unwrap();
    let at = Instant::now();
    let effects = shell.input(Input::Key(Key::CtrlC), at, WIDTH, HEIGHT);
    assert!(effects.is_empty(), "{effects:?}");
    assert!(shell.conversation.stopping());
    let second = at + Duration::from_millis(25);
    let effects = shell.input(Input::Key(Key::CtrlC), second, WIDTH, HEIGHT);
    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to exit");
    let third = second + Duration::from_millis(300);
    let effects = shell.input(Input::Key(Key::CtrlC), third, WIDTH, HEIGHT);
    assert_eq!(effects, [Effect::Exit]);
    release.send(()).unwrap();
}

#[test]
fn stop_confirmation_uses_pair_reads() {
    for gap in [2999, 3000, 3001] {
        let mut boot = Boot::default();
        let (mut shell, _record, _release) = held_kill_agent(&mut boot);
        let mut console = terminal::scripted("");
        let now = Instant::now();
        let start = now - Duration::from_secs(4);
        for read in [start, start + Duration::from_millis(gap)] {
            console.last_read = read;
            let dispatch = if gap <= 3000 && read == start {
                start
            } else {
                now
            };
            let mut parser = keys::Parser::default();
            let mut inputs = parser.push("\x18\x0b");
            inputs.extend(parser.flush());
            for input in inputs {
                shell.console_input(&console, input, dispatch, WIDTH, HEIGHT);
            }
            shell.composer.expire(now);
        }
        assert_eq!(
            shell.conversation.agent_count(),
            usize::from(gap > 3000),
            "{gap}"
        );
    }
}

/// chunk-7efwbsvy.js `Prt`: a second chord 3000 ms after the first stops the agents, and one
/// 3001 ms after it asks again, from which the window starts anew.
#[test]
fn kill_agents_window_holds_the_third_second() {
    for gap in [3000, 3001] {
        let mut boot = Boot::default();
        let (mut shell, _record, _release) = held_kill_agent(&mut boot);
        let start = Instant::now();
        stop_chord(&mut shell, start);
        stop_chord(&mut shell, start + Duration::from_millis(gap));
        let stopped = gap == 3000;
        assert_eq!(
            shell.conversation.agent_count(),
            usize::from(!stopped),
            "{gap}"
        );
        let screen = shell.screen();
        assert_eq!(screen[32].contains("again to stop"), !stopped, "{gap}");
        assert_eq!(
            screen[15] == "∷ Background agents stopped",
            stopped,
            "{gap}"
        );
        if !stopped {
            stop_chord(&mut shell, start + Duration::from_millis(gap + 3000));
            assert_eq!(shell.conversation.agent_count(), 0);
        }
    }
}

/// An agent that ends between the presses leaves nothing to stop: the second chord gives the
/// no-agent notice (chunk-7efwbsvy.js checks for work before the window; the finish case of
/// fixtures/terminal/kill-agents-120x40.json records it with a shell).
#[test]
fn kill_agents_after_the_agent_ends() {
    let fixture = kill_agents();
    let mut boot = Boot::default();
    let (mut shell, record, release) = held_kill_agent(&mut boot);
    let start = Instant::now();
    stop_chord(&mut shell, start);
    assert!(shell.screen()[32].contains("again to stop"));
    release.send(text("BG_ALPHA done")).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    stop_chord(&mut shell, start + Duration::from_millis(1000));
    let screen = shell.screen();
    let none = kill_step(&fixture, "none", "empty-k");
    assert_eq!(screen[35], kill_row(none, 35));
    assert!(!screen
        .iter()
        .any(|row| row.contains("Background agents stopped")));
}

/// fixtures/terminal/kill-agents-120x40.json, shell: a running background shell is no
/// background agent. Every chord, first, late and repeated inside the window, gives the
/// no-agent notice and leaves the shell running.
#[test]
fn kill_agents_leaves_a_shell_running() {
    let fixture = kill_agents();
    let step = |label| kill_step(&fixture, "shell", label);
    let sent = |label| step(label)["sentAtMs"].as_u64().unwrap();
    let (provider, _release) = anthropic()
        .turns(vec![background_calls(1), text("Started.")])
        .gated(&["Done."]);
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        allow_bash(),
        None,
        read_places(),
        vec![],
        true,
    );
    shell.prompt("Start background work.");
    assert_eq!(record.ran().len(), 1);
    assert!(shell.screen()[39].contains(" · 1 shell · "));
    let start = Instant::now();
    for label in ["first-k", "late-k", "confirm-k"] {
        stop_chord(
            &mut shell,
            start + Duration::from_millis(sent(label) - sent("first-k")),
        );
        let screen = shell.screen();
        assert_eq!(screen[35], kill_row(step(label), 35), "{label}");
        assert!(
            screen[39].contains(" · 1 shell · "),
            "{label}: {}",
            screen[39]
        );
        assert!(!screen
            .iter()
            .any(|row| row.contains("Background agents stopped")));
    }
}

fn background_controls() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/background-controls-120x40.json"
    ))
    .unwrap()
}

/// The prompt and the draft of fixtures/terminal/background-controls-120x40.json, busy-*.
const HOLD: &str = "Hold the turn.";
const DRAFT: &str = "keep this draft";

type Release = Sender<Vec<Content>>;

/// A foreground Turn held at the Provider until the returned sender releases it, with the draft
/// typed under it: after the held agent of kill-agents-120x40.json when `agent`, else alone.
/// It returns the Turn's release and the held agent's, which stays unanswered.
fn held_turn(boot: &mut Boot, agent: bool) -> (Shell<'_>, ToolRecord, Release, Option<Release>) {
    let fixture = kill_agents();
    let case = &fixture["cases"]["agent"];
    let queue = &case["queue"];
    let model = case["argv"][1].as_str().unwrap();
    let turns = if agent {
        vec![
            vec![tool_call(
                "toolu_kill_1",
                "Agent",
                queue[0]["input"].clone(),
            )],
            text(queue[1].as_str().unwrap()),
            vec![],
            vec![],
        ]
    } else {
        vec![vec![]]
    };
    let mut provider = Recording::new("anthropic", "Anthropic", &[model], Some(model)).turns(turns);
    let release = provider.hold_prompt(HOLD);
    let held_agent =
        agent.then(|| provider.hold_prompt(queue[0]["input"]["prompt"].as_str().unwrap()));
    let (mut shell, record) = background_shell(boot, provider);
    let before = if agent {
        shell.enter(case["steps"][0]["text"].as_str().unwrap());
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
        3
    } else {
        0
    };
    shell.enter(HOLD);
    shell.wait(|s| s.conversation.turn_running() && record.provider.requests().len() == before + 1);
    for c in DRAFT.chars() {
        shell.key(Key::Char(c));
    }
    (shell, record, release, held_agent)
}

/// The step of a busy trial of fixtures/terminal/background-controls-120x40.json taken after
/// `label`.
fn busy_step<'a>(case: &'a Value, label: &str) -> &'a Value {
    case["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["after"] == label)
        .unwrap()
}

/// fixtures/terminal/background-controls-120x40.json, busy-agent-*: while a foreground Turn
/// runs, the stop chord asks, stops inside its window and asks again after it, as when idle. The
/// Turn keeps running and completes when released, and the draft stays.
#[test]
fn stop_chord_during_a_turn_with_an_agent() {
    let fixture = background_controls();
    for (trial, chords) in [
        ("once", &["first-k"][..]),
        ("twice", &["first-k", "second-k"][..]),
        ("expired", &["first-k", "late-k", "confirm-k"][..]),
    ] {
        let case = &fixture["cases"][format!("busy-agent-{trial}")];
        let sent = |label| busy_step(case, label)["sentAtMs"].as_u64().unwrap();
        let mut boot = Boot::default();
        let (mut shell, record, release, _agent) = held_turn(&mut boot, true);
        let start = Instant::now();
        for &label in chords {
            stop_chord(
                &mut shell,
                start + Duration::from_millis(sent(label) - sent("first-k")),
            );
            let recorded = busy_step(case, label);
            assert!(recorded["turnRunning"].as_bool().unwrap());
            let stopped = recorded["rows"].get("17").is_some();
            let screen = shell.screen();
            // Where the recording shows the effort indicator again, this shell has none.
            let notice = kill_row(recorded, 32).replace("◐ medium · /effort", "");
            assert_eq!(screen[32].trim_end(), notice.trim_end(), "{trial} {label}");
            assert_eq!(screen[15], "❯ Hold the turn.", "{trial} {label}");
            if stopped {
                assert_eq!(screen[17], kill_row(recorded, 17), "{trial} {label}");
            }
            assert!(
                !screen[..30]
                    .iter()
                    .any(|row| row.contains("agents stopped"))
                    || stopped,
                "{trial} {label}: {screen:#?}"
            );
            assert_eq!(
                screen[39].contains("stopped · "),
                stopped,
                "{trial} {label}"
            );
            assert_eq!(
                shell.conversation.agents_running(),
                !stopped,
                "{trial} {label}"
            );
            assert!(shell.conversation.turn_running(), "{trial} {label}");
            assert_eq!(shell.composer.draft().text(), DRAFT, "{trial} {label}");
        }
        if trial == "once" {
            let expired = busy_step(case, "first-expired");
            let after = expired["atMs"].as_u64().unwrap()
                - busy_step(case, "first-k")["atMs"].as_u64().unwrap();
            shell.composer.expire(start + Duration::from_millis(after));
            // The recording shows the effort indicator again, which this shell has none of.
            assert!(!kill_row(expired, 32).contains("again to stop"));
            assert_eq!(shell.screen()[32].trim(), "");
        }
        release.send(text("TURN_DONE")).unwrap();
        shell.wait(|s| !s.conversation.busy());
        let released = busy_step(case, "released");
        assert!(!released["turnRunning"].as_bool().unwrap());
        let screen = shell.screen();
        assert_eq!(screen[15], "❯ Hold the turn.", "{trial}");
        let stopped = trial != "once";
        let done = if stopped { 19 } else { 17 };
        assert_eq!(
            screen[done],
            kill_row(released, done),
            "{trial}: {screen:#?}"
        );
        if stopped {
            assert_eq!(screen[17], kill_row(released, 17), "{trial}");
        }
        assert_eq!(shell.composer.draft().text(), DRAFT, "{trial}");
        shell.wait(|s| s.conversation.agent_count() == usize::from(!stopped));
        assert_eq!(
            record.provider.requests()[3].messages.last(),
            Some(&Message::User(HOLD.into()))
        );
    }
}

/// The stopped row keeps the same duration through the rest of the foreground Turn.
#[test]
fn stop_chord_freezes_the_agent_duration() {
    let fixture = background_controls();
    let case = &fixture["cases"]["busy-agent-twice"];
    let stopped = busy_step(case, "second-k");
    let later = busy_step(case, "second-later");
    for step in [later, busy_step(case, "released")] {
        assert_eq!(kill_row(step, 39), kill_row(stopped, 39));
    }

    let mut boot = Boot::default();
    let (mut shell, _record, release, _agent) = held_turn(&mut boot, true);
    stop_chord(&mut shell, Instant::now());
    stop_chord(&mut shell, Instant::now());
    let row = shell.screen()[39].clone();
    assert!(row.contains("stopped · "));
    // The footer reads the clock directly. Replay the recorded interval across a second.
    let gap = later["atMs"].as_u64().unwrap() - stopped["atMs"].as_u64().unwrap();
    thread::sleep(Duration::from_millis(gap));
    assert_eq!(shell.screen()[39], row);
    release.send(text("TURN_DONE")).unwrap();
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(shell.screen()[39], row);
}

/// fixtures/terminal/background-controls-120x40.json, busy-none-*: with no background agent
/// every chord during a Turn gives the notice, and the Turn and the draft are left alone.
#[test]
fn stop_chord_during_a_turn_without_an_agent() {
    let fixture = background_controls();
    for (trial, chords) in [
        ("once", &["first-k"][..]),
        ("twice", &["first-k", "second-k"][..]),
        ("expired", &["first-k", "late-k", "confirm-k"][..]),
    ] {
        let case = &fixture["cases"][format!("busy-none-{trial}")];
        let sent = |label| busy_step(case, label)["sentAtMs"].as_u64().unwrap();
        let mut boot = Boot::default();
        let (mut shell, record, release, _) = held_turn(&mut boot, false);
        let start = Instant::now();
        for &label in chords {
            stop_chord(
                &mut shell,
                start + Duration::from_millis(sent(label) - sent("first-k")),
            );
            let screen = shell.screen();
            assert_eq!(
                screen[35],
                kill_row(busy_step(case, label), 35),
                "{trial} {label}"
            );
            assert!(shell.conversation.turn_running(), "{trial} {label}");
            assert_eq!(shell.composer.draft().text(), DRAFT, "{trial} {label}");
        }
        if trial == "once" {
            let expired = busy_step(case, "first-expired");
            let after = expired["atMs"].as_u64().unwrap()
                - busy_step(case, "first-k")["atMs"].as_u64().unwrap();
            shell.composer.expire(start + Duration::from_millis(after));
            // The recording shows the effort indicator again, which this shell has none of.
            assert!(!kill_row(expired, 35).contains("No background agents"));
            assert_eq!(shell.screen()[35].trim(), "");
        }
        release.send(text("TURN_DONE")).unwrap();
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(
            shell.screen()[8],
            kill_row(busy_step(case, "released"), 8),
            "{trial}"
        );
        assert_eq!(shell.composer.draft().text(), DRAFT, "{trial}");
        assert_eq!(record.provider.requests().len(), 1, "{trial}");
    }
}

/// chunk-7efwbsvy.js `Prt`, by read time while a Turn runs: a chord 3000 ms after the first stops
/// the agent, and one 3001 ms after it asks again.
#[test]
fn stop_chord_window_during_a_turn_holds_the_third_second() {
    for gap in [3000, 3001] {
        let mut boot = Boot::default();
        let (mut shell, _record, _release, _agent) = held_turn(&mut boot, true);
        let start = Instant::now();
        stop_chord(&mut shell, start);
        stop_chord(&mut shell, start + Duration::from_millis(gap));
        let stopped = gap == 3000;
        assert_eq!(shell.conversation.agents_running(), !stopped, "{gap}");
        assert_eq!(
            shell.screen()[32].contains("again to stop"),
            !stopped,
            "{gap}"
        );
        assert!(shell.conversation.turn_running(), "{gap}");
    }
}

/// A launch of fixtures/background/subagent-view-activity-120x40.json replayed: the replies and
/// calls of a background sub-agent behind commands the test holds. What the screens compare leaves
/// out what the recording's normalizations call observations: the time of day, the seconds a
/// call has run and the blinking bullet of a running row.
struct Viewed {
    fixture: Value,
    launch: usize,
}

impl Viewed {
    fn new(launch: usize) -> Self {
        let fixture = serde_json::from_str(include_str!(
            "../../../../../../../tests/fixtures/background/subagent-view-activity-120x40.json"
        ))
        .unwrap();
        Self { fixture, launch }
    }

    /// The content blocks of the recording's reply `index`.
    fn reply(&self, index: usize) -> Vec<Content> {
        replied(&self.fixture["launches"][self.launch]["queue"][index]["content"])
    }

    /// Asserts that `screen` shows in `rows` what the recording's step `label` shows in them.
    #[track_caller]
    fn compare(&self, screen: &[String], label: &str, rows: &[usize]) {
        let steps = self.fixture["launches"][self.launch]["steps"].as_array();
        let step = (steps.unwrap().iter())
            .find(|step| step["label"] == label)
            .unwrap();
        let running = label.starts_with("running");
        for &row in rows {
            let recorded = step["rows"][row.to_string()].as_str().unwrap_or("");
            assert_eq!(
                observed(&screen[row], running),
                observed(&expanded(recorded), running),
                "{label} row {row}: {screen:#?}"
            );
        }
    }
}

impl Viewed {
    /// Asserts that the sub-agent's footer row (row 39) of `screen` is the recording's step
    /// `label` one but for the seconds, and ends at the same column.
    #[track_caller]
    fn compare_footer(&self, screen: &[String], label: &str) {
        let steps = self.fixture["launches"][self.launch]["steps"].as_array();
        let step = (steps.unwrap().iter())
            .find(|step| step["label"] == label)
            .unwrap();
        let recorded = expanded(step["rows"]["39"].as_str().unwrap());
        assert_eq!(
            footer_row(&screen[39]),
            footer_row(&recorded),
            "{label}: {screen:#?}"
        );
        let (drawn, written) = (screen[39].chars().count(), recorded.chars().count());
        assert_eq!(drawn, written, "{label}: {screen:#?}");
    }
}

/// A sub-agent's footer row as what stands before its status and the status, with the seconds
/// of its time left out: the recording's pad is as wide as its time is short.
fn footer_row(row: &str) -> (String, String) {
    let (left, status) = row.trim_end().rsplit_once("   ").unwrap();
    let time = regex::Regex::new(r"^(\d+m )?\d+s").unwrap();
    (
        left.trim_end().to_owned(),
        time.replace(status, "Ns").into_owned(),
    )
}

/// The content blocks of a recorded reply, `{ws}` being the test's workspace.
fn replied(blocks: &Value) -> Vec<Content> {
    (blocks.as_array().unwrap().iter())
        .map(|block| match block["type"].as_str().unwrap() {
            "text" => Content::Text(block["text"].as_str().unwrap().into()),
            _ => {
                let input = recorded_input(&block["input"], "{ws}", fixture_path!("ws"));
                tool_call(
                    block["id"].as_str().unwrap(),
                    block["name"].as_str().unwrap(),
                    input,
                )
            }
        })
        .collect()
}

/// A recorded row with its `{padN}` as spaces and its `{ruleN}` as a rule.
fn expanded(row: &str) -> String {
    let run = regex::Regex::new(r"\{(pad|rule)(\d+)\}").unwrap();
    run.replace_all(row, |found: &regex::Captures<'_>| {
        let cell = if &found[1] == "pad" { " " } else { "─" };
        cell.repeat(found[2].parse().unwrap())
    })
    .into_owned()
}

/// `row` without what a replay cannot repeat. In a step taken while a call `running`, the bullet
/// of a call's own row blinks as well as a `Running …` row's (the detailed transcript's
/// `● Bash(…)` drawn as `  Bash(…)`).
fn observed(row: &str, running: bool) -> String {
    let clock = regex::Regex::new(r"(\{clock\}|\d\d:\d\d [AP]M)").unwrap();
    let seconds = regex::Regex::new(r"\d+s([)…])").unwrap();
    let call = regex::Regex::new(r"^[A-Z][A-Za-z]*\(").unwrap();
    let row = clock.replace_all(row, "{clock}");
    let row = seconds.replace_all(&row, "Ns$1");
    match row.strip_prefix("● ") {
        Some(rest) if rest.starts_with("Running ") => format!("  {rest}"),
        Some(rest) if running && call.is_match(rest) => format!("  {rest}"),
        _ => row.into_owned(),
    }
}

/// The shell with `viewed`'s Agent call submitted, its sub-agent's first request held, and its
/// view opened with Down, Down and Enter. Each command of the sub-agent waits for the last sender.
fn viewing<'a>(
    boot: &'a mut Boot,
    viewed: &Viewed,
    journal: Option<&Path>,
) -> (Shell<'a>, ToolRecord, Sender<Vec<Content>>, Sender<()>) {
    viewing_with(boot, viewed, journal, None, None)
}

/// [`viewing`] with the progress summaries `summaries`, whose first request gets `label`.
fn viewing_with<'a>(
    boot: &'a mut Boot,
    viewed: &Viewed,
    journal: Option<&Path>,
    summaries: Option<Summaries>,
    label: Option<&str>,
) -> (Shell<'a>, ToolRecord, Sender<Vec<Content>>, Sender<()>) {
    let model = viewed.fixture["argv"][1].as_str().unwrap();
    let queue = viewed.fixture["launches"][viewed.launch]["queue"].as_array();
    // The held request of the sub-agent takes the empty place.
    let mut turns = vec![viewed.reply(0), viewed.reply(1), vec![]];
    turns.extend(label.map(|label| vec![Content::Text(label.into())]));
    turns.extend((3..queue.unwrap().len()).map(|index| viewed.reply(index)));
    // The recording's summaries ask the haiku family.
    let models = [model, "claude-haiku-5-5"];
    let mut provider = Recording::new("anthropic", "Anthropic", &models, Some(model)).turns(turns);
    // What the recording's mock reports for each reply.
    (provider.input_tokens, provider.output_tokens) = (12, 5);
    let release = provider.hold_prompt("Say SUB_VIEW.");
    let launch = permission::Launch {
        allow: vec![Rule::parse("Bash(*)").unwrap()],
        ..Default::default()
    };
    let policy = Policy::new(&launch, &[], true);
    let (mut shell, record) = agent_shell_with(boot, provider, policy, false);
    shell.conversation.summarize_agents(summaries);
    let (open, gate) = std::sync::mpsc::channel();
    let gate = Arc::new(Mutex::new(gate));
    let (ran, files) = (record.ran.clone(), record.files.clone());
    put_file(
        &files,
        Path::new(fixture_path!("ws", "note.txt")),
        b"alpha\nbeta\n",
    );
    shell.conversation.background_agents(move || {
        Box::new(Offline {
            ran: ran.clone(),
            files: files.clone(),
            gate: Some(gate.clone()),
            making: None,
        })
    });
    if let Some(folder) = journal {
        let writer = Writer::create(
            folder.join("session.jsonl"),
            Path::new(fixture_path!("ws")),
            Entrypoint::Shell,
        );
        shell
            .conversation
            .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    }
    shell.enter("Run the sub-agent.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    (shell, record, release, open)
}

fn shows(shell: &Shell, text: &str) -> bool {
    shell.screen().iter().any(|row| row.contains(text))
}

/// F12 R8: the view of a background sub-agent draws its reply and its Bash call between its
/// prompt and its end, the call as running until its result came, and Ctrl+O there shows the
/// detailed transcript of that conversation.
fn view_activity(journal: Option<&Path>) {
    let viewed = Viewed::new(0);
    let mut boot = Boot::default();
    let (mut shell, record, release, open) = viewing(&mut boot, &viewed, journal);
    viewed.compare(&shell.screen(), "enter", &[6, 7]);
    release.send(viewed.reply(2)).unwrap();
    // A call's seconds show from its third.
    shell.wait(|s| shows(s, "sub-one (2s)"));
    viewed.compare(&shell.screen(), "enter", &[6, 7, 8, 9, 10, 11, 12]);
    shell.key(Key::CtrlO);
    let detailed = "running-detail-open";
    viewed.compare(&shell.screen(), detailed, &[6, 7, 9, 10, 11, 12, 13]);
    shell.key(Key::CtrlO);
    viewed.compare(&shell.screen(), "running-detail-close", &[6, 7, 9, 12, 36]);
    open.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    let screen = shell.screen();
    viewed.compare(&screen, "ended", &[6, 7, 8, 9, 10, 11, 12, 13, 34, 36, 38]);
    let reports = screen.iter().filter(|row| row.contains("SUB_VIEW done"));
    assert_eq!(reports.count(), 1, "{screen:#?}");
    shell.key(Key::CtrlO);
    let detailed = "ended-detail-open";
    viewed.compare(
        &shell.screen(),
        detailed,
        &[6, 7, 9, 10, 11, 12, 13, 14, 15, 16],
    );
    shell.key(Key::CtrlO);
    shell.key(Key::Esc);
    assert!(shows(&shell, "From main"), "{:#?}", shell.screen());
    shell.key(Key::Esc);
    assert!(!shows(&shell, "From main"), "{:#?}", shell.screen());
}

/// A Session without a transcript path.
#[test]
fn subagent_view_activity_run() {
    view_activity(None);
}

/// F12 R8, AC3: with a Session journal the agent's own journal holds its call and its output.
#[test]
fn subagent_view_activity_keeps_the_agents_journal() {
    let scratch = Scratch::new("agent-view-activity");
    view_activity(Some(&scratch.0));
    let folder = scratch.0.join("session/subagents");
    let journal = (std::fs::read_dir(folder).unwrap())
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|kind| kind == "jsonl"))
        .unwrap();
    let journal = std::fs::read_to_string(journal).unwrap();
    for kept in [
        "Say SUB_VIEW.",
        "SUB_SAYS I run it.",
        "toolu_va_bash",
        r#""content":"sub-one""#,
        "SUB_VIEW done",
    ] {
        assert!(journal.contains(kept), "{kept}: {journal}");
    }
}

/// F12 R8, R22: while the viewed sub-agent runs, the row above the composer is the spinner's,
/// with the time since the sub-agent started and the tokens of its last reply, and past 30 s the
/// /btw tip is under it; neither stays once it ended (subagent-view-activity-120x40.json, the
/// steps enter and returned).
#[test]
fn subagent_view_activity_draws_the_spinner_row() {
    let viewed = Viewed::new(0);
    let mut boot = Boot::default();
    let (mut shell, record, release, open) = viewing(&mut boot, &viewed, None);
    let screen = shell.screen();
    // Before the first reply there are no tokens to count and no time to show yet. Without a
    // tip the spinner takes its row.
    assert!(screen[31].ends_with(" Working…"), "{screen:#?}");
    release.send(viewed.reply(2)).unwrap();
    shell.wait(|s| shows(s, "sub-one (2s)"));
    let row = regex::Regex::new(r"^\S Working… \(\d+s · ↓ 17 tokens\)$").unwrap();
    let screen = shell.screen();
    assert!(row.is_match(&screen[31]), "{screen:#?}");
    shell.conversation.age_viewed_agent(Duration::from_secs(31));
    let screen = shell.screen();
    assert!(screen[30].contains("s · ↓ 17 tokens)"), "{screen:#?}");
    assert_eq!(
        screen[31], "  ⎿ \u{a0}Tip: Use /btw to ask a side question without interrupting Ryuzi",
        "{screen:#?}"
    );
    open.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    assert!(!shows(&shell, "Working…"), "{:#?}", shell.screen());
    assert!(!shows(&shell, "/btw"), "{:#?}", shell.screen());
}

/// A clock that moves only when the test says so.
struct Stepped {
    start: Instant,
    passed: Mutex<Duration>,
}

impl Stepped {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            start: Instant::now(),
            passed: Mutex::default(),
        })
    }

    fn advance(&self, by: Duration) {
        *self.passed.lock().unwrap() += by;
    }
}

impl Pace for Stepped {
    fn now(&self) -> Instant {
        self.start + *self.passed.lock().unwrap()
    }

    fn wait(&self, wait: Duration, ended: &Receiver<()>) -> bool {
        let due = *self.passed.lock().unwrap() + wait;
        while *self.passed.lock().unwrap() < due {
            let step = ended.recv_timeout(Duration::from_millis(5));
            if step != Err(RecvTimeoutError::Timeout) {
                return false;
            }
        }
        true
    }
}

/// The shell's progress summaries on `clock`, with the variables `set` names set to 1.
fn summaries(clock: &Arc<Stepped>, set: &'static [&'static str]) -> Option<Summaries> {
    let var = move |name: &str| set.contains(&name).then(|| "1".to_owned());
    Summaries::in_shell(var).map(|on| on.paced(clock.clone()))
}

/// F12 R22, AC2: 30 s after its start a running background sub-agent is looked at, and a short
/// request of notes to the haiku family gives the label its footer row then shows in place of its
/// description, on the finished row too (subagent-view-activity-120x40.json, the steps returned
/// and ended; the notes are the recording's first summary request's, ADR 0001 amendment).
#[test]
fn subagent_progress_summary_takes_the_description_in_the_footer() {
    let viewed = Viewed::new(0);
    let clock = Stepped::new();
    let mut boot = Boot::default();
    let on = summaries(&clock, &[]);
    let (mut shell, record, release, open) = viewing_with(&mut boot, &viewed, None, on, Some("ok"));
    release.send(viewed.reply(2)).unwrap();
    shell.wait(|s| shows(s, "sub-one (2s)"));
    assert!(shows(&shell, "❯ ● general-purpose  Say SUB_VIEW "));
    clock.advance(Duration::from_secs(30));
    shell.wait(|s| shows(s, "❯ ● general-purpose  ok "));

    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4, "{requests:#?}");
    let asked = &requests[3];
    assert_eq!(asked.model, "claude-haiku-5-5");
    assert!(asked.tools.is_empty());
    assert!(asked.context.reminders.is_empty() && asked.context.environment.is_none());
    assert!(asked.context.system.iter().all(|block| !block.cached));
    let system = &asked.context.system.last().unwrap().text;
    assert!(system.contains("3 to 5 words"), "{system}");
    let [Message::User(notes)] = &asked.messages[..] else {
        panic!("{:#?}", asked.messages);
    };
    let recorded = concat!(
        "<task>\nSay SUB_VIEW.\n</task>\n",
        "<recent_steps>\nsaid: SUB_SAYS I run it.\n</recent_steps>\n",
        "<started_not_finished>\n",
        "Bash - ping -n 46 127.0.0.1 &gt;/dev/null; echo sub-one ",
        "(described as: Echo sub-one after a pause)\n",
        "</started_not_finished>\n",
        "<tools-used-before-summary>Bash</tools-used-before-summary>\n",
    );
    assert!(notes.starts_with(recorded), "{notes}");

    open.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 6);
    assert!(
        shows(&shell, "❯ ● general-purpose  ok "),
        "{:#?}",
        shell.screen()
    );

    // `subagentStatusLine` reads the label too (chunk-7efwbsvy.js, `WHo`).
    let task = &shell.conversation.agent_tasks()[0];
    let label = shell.conversation.agent_label(task);
    let row = subagent_line::row(task, label, vec![0], &serde_json::json!("ws"));
    assert_eq!(
        (&row["label"], &row["description"]),
        (&serde_json::json!("ok"), &serde_json::json!("Say SUB_VIEW"))
    );

    // Once it ended nothing looks at it, and its label goes with its Session.
    clock.advance(Duration::from_secs(60));
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(record.provider.requests().len(), 6);
    shell.key(Key::Esc);
    shell.key(Key::Esc);
    shell.conversation.reset_session();
    shell.tick(Instant::now());
    assert_eq!(shell.conversation.kept_agent_views(), 0);
}

/// A sub-agent that runs on after the Session was cleared keeps its label on its row.
#[test]
fn subagent_progress_summary_outlasts_a_cleared_session() {
    let viewed = Viewed::new(0);
    let clock = Stepped::new();
    let mut boot = Boot::default();
    let on = summaries(&clock, &[]);
    let (mut shell, _record, release, open) =
        viewing_with(&mut boot, &viewed, None, on, Some("ok"));
    release.send(viewed.reply(2)).unwrap();
    shell.wait(|s| shows(s, "sub-one (2s)"));
    clock.advance(Duration::from_secs(30));
    shell.wait(|s| shows(s, "general-purpose  ok "));
    shell.conversation.reset_session();
    shell.tick(Instant::now());
    let screen = shell.screen();
    assert!(shows(&shell, "general-purpose  ok "), "{screen:#?}");
    open.send(()).unwrap();
}

/// The footer row draws a label without its control characters, the description in place of one
/// that has nothing else, and a label too long for the row cut before its time, as the source's
/// row does (chunk-7efwbsvy.js, `axe`).
#[test]
fn subagent_progress_summary_is_filtered_and_cut_to_its_row() {
    let long = "x".repeat(100);
    for (label, drawn) in [
        ("Reading \u{1b}[31mnotes.txt\u{7}", r"Reading notes\.txt +"),
        ("\u{1b}[31m", "Say SUB_VIEW +"),
        (long.as_str(), "x+… "),
    ] {
        let viewed = Viewed::new(0);
        let clock = Stepped::new();
        let mut boot = Boot::default();
        let on = summaries(&clock, &[]);
        let (mut shell, record, release, open) =
            viewing_with(&mut boot, &viewed, None, on, Some(label));
        release.send(viewed.reply(2)).unwrap();
        shell.wait(|s| shows(s, "sub-one (2s)"));
        clock.advance(Duration::from_secs(30));
        shell.wait(|s| {
            let task = &s.conversation.agent_tasks()[0];
            s.conversation.agent_label(task) == label
        });
        let screen = shell.screen();
        // The count is on the row since the first reply (subagent-view-activity-120x40.json).
        let row = format!(r"^❯ ● general-purpose  {drawn}\d+s · ↓ 17 tokens$");
        let row = regex::Regex::new(&row).unwrap();
        let found = screen.iter().find(|line| line.starts_with("❯ ●")).unwrap();
        assert!(row.is_match(found.trim_end()), "{label:?}: {screen:#?}");
        open.send(()).unwrap();
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 6);
    }
}

/// F12 R22, AC2: RYUZI_DISABLE_AGENT_PROGRESS_SUMMARIES keeps the description and sends nothing.
#[test]
fn subagent_progress_summaries_stay_off_with_the_disable_switch() {
    let viewed = Viewed::new(0);
    let clock = Stepped::new();
    let mut boot = Boot::default();
    let off = summaries(&clock, &["RYUZI_DISABLE_AGENT_PROGRESS_SUMMARIES"]);
    let (mut shell, record, release, open) = viewing_with(&mut boot, &viewed, None, off, None);
    release.send(viewed.reply(2)).unwrap();
    shell.wait(|s| shows(s, "sub-one (2s)"));
    clock.advance(Duration::from_secs(30));
    // Long enough for a look on the moved clock to have sent its request.
    std::thread::sleep(Duration::from_millis(200));
    assert!(shows(&shell, "❯ ● general-purpose  Say SUB_VIEW "));
    assert_eq!(record.provider.requests().len(), 3);
    open.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    assert!(shows(&shell, "❯ ● general-purpose  Say SUB_VIEW "));
}

/// F12 R8: once a reply came, the footer row of a running sub-agent ends with the tokens of its
/// last reply after its time, and the arrow is `↓` for a sub-agent that asked for a call
/// (subagent-view-activity-120x40.json, the step enter).
#[test]
fn subagent_footer_row_counts_the_tokens_of_the_last_reply_while_it_runs() {
    let viewed = Viewed::new(0);
    let mut boot = Boot::default();
    let (mut shell, _record, release, open) = viewing(&mut boot, &viewed, None);
    release.send(viewed.reply(2)).unwrap();
    shell.wait(|s| shows(s, "sub-one (2s)"));
    viewed.compare_footer(&shell.screen(), "enter");
    open.send(()).unwrap();
}

/// F12 R8: the finished row keeps its time and the tokens of its last reply, with `↓` for a
/// sub-agent that asked for a call, as the label that replaced its description does
/// (subagent-view-activity-120x40.json, the step ended).
#[test]
fn subagent_footer_row_ends_with_a_down_arrow_and_its_tokens_for_a_sub_agent_that_called() {
    let viewed = Viewed::new(0);
    let clock = Stepped::new();
    let mut boot = Boot::default();
    let on = summaries(&clock, &[]);
    let (mut shell, record, release, open) = viewing_with(&mut boot, &viewed, None, on, Some("ok"));
    release.send(viewed.reply(2)).unwrap();
    shell.wait(|s| shows(s, "sub-one (2s)"));
    clock.advance(Duration::from_secs(30));
    shell.wait(|s| shows(s, "❯ ● general-purpose  ok "));
    open.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 6);
    viewed.compare_footer(&shell.screen(), "ended");
}

/// F12 R8: a sub-agent that asked for no call has no count before its first reply, and its
/// finished row draws `↑` (subagent-navigation-120x40.json, the steps after-enter and
/// reopen-left; the source's arrow follows the last activity it recorded, chunk-7efwbsvy.js
/// `slt`).
#[test]
fn subagent_footer_row_draws_an_up_arrow_for_a_sub_agent_that_made_no_call() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/subagent-navigation-120x40.json"
    ))
    .unwrap();
    let run = &fixture["launches"][1];
    let status = |label: &str| {
        let step = (run["steps"].as_array().unwrap().iter())
            .find(|step| step["label"] == label)
            .unwrap();
        footer_row(&expanded(step["rows"]["39"].as_str().unwrap())).1
    };
    let (mut provider, release) = held_agent(run, fixture["argv"][1].as_str().unwrap());
    (provider.input_tokens, provider.output_tokens) = (12, 5);
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    shell.enter(run["steps"][0]["input"][0]["text"].as_str().unwrap());
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    // The row of a sub-agent that ended stays while its view is open.
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    assert_eq!(footer_row(&shell.screen()[39]).1, status("after-enter"));
    release.send(text("SUB_DOWN done")).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    shell.wait(|s| shows(s, "tokens"));
    let screen = shell.screen();
    assert_eq!(
        footer_row(&screen[39]).1,
        status("reopen-left"),
        "{screen:#?}"
    );
}

/// A launch of fixtures/background/subagent-row-ends-120x40.json, replayed. Unless a test takes
/// them from the recording ([`RowEnds::child`]), its sub-agents' calls are commands the test holds,
/// where the recording's are Reads.
struct RowEnds {
    launch: Value,
}

impl RowEnds {
    fn new(label: &str) -> Self {
        Self::of(
            include_str!(
                "../../../../../../../tests/fixtures/background/subagent-row-ends-120x40.json"
            ),
            label,
        )
    }

    /// A launch of teammate-view-tools-120x40.json, whose teammate is alpha.
    fn mate(label: &str) -> Self {
        Self::of(
            include_str!(
                "../../../../../../../tests/fixtures/background/teammate-view-tools-120x40.json"
            ),
            label,
        )
    }

    fn of(fixture: &str, label: &str) -> Self {
        let fixture: Value = serde_json::from_str(fixture).unwrap();
        let launch = (fixture["launches"].as_array().unwrap().iter())
            .find(|launch| launch["label"] == label)
            .unwrap()
            .clone();
        Self { launch }
    }

    /// The content blocks of the main conversation's reply `index`.
    fn main(&self, index: usize) -> Vec<Content> {
        self.reply("main", index)
    }

    /// The content blocks of reply `index` of the sub-agent whose prompt starts with `marker`.
    fn child(&self, marker: &str, index: usize) -> Vec<Content> {
        self.reply(marker, index)
    }

    fn reply(&self, queue: &str, index: usize) -> Vec<Content> {
        replied(&self.launch["queue"][queue][index]["content"])
    }

    /// Asserts that each of `rows` of `screen` is the recording's step `label` one, but for the
    /// comparator's name, the seconds of a time and the blanks that a time's width moves, and ends
    /// at the same column.
    #[track_caller]
    fn compare(&self, screen: &[String], label: &str, rows: &[usize]) {
        let step = (self.launch["steps"].as_array().unwrap().iter())
            .find(|step| step["label"] == label)
            .unwrap();
        let time = regex::Regex::new(r"\b\d+s\b").unwrap();
        let blanks = regex::Regex::new(r"  +").unwrap();
        let shown = |row: &str| {
            let row = row.trim_end();
            let kept = blanks.replace_all(row, "  ");
            (
                time.replace_all(&kept, "Ns").into_owned(),
                row.chars().count(),
            )
        };
        for &row in rows {
            let recorded = step["rows"][row.to_string()].as_str().unwrap_or("");
            let recorded = expanded(recorded).replace("Claude", "Ryuzi");
            assert_eq!(
                shown(&screen[row]),
                shown(&recorded),
                "{label} row {row}: {screen:#?}"
            );
        }
    }

    /// Asserts that `rows` of a view on `screen` are the recording's step `label` ones as
    /// [`Viewed::compare`] compares them, with the status of its spinner row and the footer row
    /// of its agent.
    #[track_caller]
    fn compare_view(&self, screen: &[String], label: &str, rows: impl Iterator<Item = usize>) {
        let step = (self.launch["steps"].as_array().unwrap().iter())
            .find(|step| step["label"] == label)
            .unwrap();
        let recorded: Vec<String> = (0..=39)
            .map(|row: usize| expanded(step["rows"][row.to_string()].as_str().unwrap_or("")))
            .map(|row| {
                row.replace("Claude", "Ryuzi")
                    .replace("{ws}", fixture_path!("ws"))
                    .replace('\\', std::path::MAIN_SEPARATOR_STR)
            })
            .collect();
        let running = label.starts_with("running");
        for row in rows {
            assert_eq!(
                observed(screen[row].trim_end(), running),
                observed(&recorded[row], running),
                "{label} row {row}: {screen:#?}"
            );
        }
        assert_eq!(
            spinner_status(screen),
            spinner_status(&recorded),
            "{label}: {screen:#?}"
        );
        if !label.contains("detail") || label.ends_with("close") {
            self.compare(screen, label, &[33, 34, 35, 36, 38, 39]);
        }
    }
}

/// What the spinner row on `screen`, if there is one, says after its verb, but for the seconds.
fn spinner_status(screen: &[String]) -> Option<String> {
    let row = regex::Regex::new(r"^\S \S+… \(\d+s(.*)\)$").unwrap();
    let status = screen.iter().find_map(|text| row.captures(text))?;
    Some(status[1].to_owned())
}

const ROW_ALPHA: &str = "CHILD_ALPHA: read note.txt, then report.";

/// The one call of a replayed sub-agent.
fn row_call() -> Vec<Content> {
    vec![tool_call(
        "toolu_a1",
        "Bash",
        serde_json::json!({"command": "echo note"}),
    )]
}

/// A Provider whose replies each occupy `input` tokens and 5 more, as the recording's sub-agent
/// replies do.
fn row_provider(input: u64, turns: Vec<Vec<Content>>) -> Recording {
    let mut provider = Recording::new(
        "anthropic",
        "Anthropic",
        &["claude-opus-5-5"],
        Some("claude-opus-5-5"),
    )
    .turns(turns);
    (provider.input_tokens, provider.output_tokens) = (input, 5);
    provider
}

/// A shell whose background sub-agents' commands each wait for the returned sender.
fn row_shell(boot: &mut Boot, provider: Recording) -> (Shell<'_>, ToolRecord, Sender<()>) {
    row_shell_with(boot, provider, false)
}

/// [`row_shell`] with agent teams on or off, whose teammates' commands wait too.
fn row_shell_with(
    boot: &mut Boot,
    provider: Recording,
    teams: bool,
) -> (Shell<'_>, ToolRecord, Sender<()>) {
    let launch = permission::Launch {
        allow: vec![Rule::parse("Bash(*)").unwrap()],
        ..Default::default()
    };
    let policy = Policy::new(&launch, &[], true);
    let (mut shell, record) = agent_shell_with(boot, provider, policy, teams);
    let (open, gate) = std::sync::mpsc::channel();
    let gate = Arc::new(Mutex::new(gate));
    let (ran, files) = (record.ran.clone(), record.files.clone());
    shell.conversation.background_agents(move || {
        Box::new(Offline {
            ran: ran.clone(),
            files: files.clone(),
            gate: Some(gate.clone()),
            making: None,
        })
    });
    (shell, record, open)
}

/// One sub-agent that asked for a call, its next request waiting for its command: the row's
/// count is that of its one reply.
fn row_after_a_call<'a>(
    boot: &'a mut Boot,
    run: &RowEnds,
    failure: Option<TurnError>,
) -> (Shell<'a>, ToolRecord, Sender<()>) {
    let mut provider = row_provider(1200, vec![run.main(0), run.main(1), vec![]]);
    let reply = provider.hold_prompt(ROW_ALPHA);
    if let Some(failure) = failure {
        provider.fail_prompt("toolu_a1", failure);
    }
    let (mut shell, record, open) = row_shell(boot, provider);
    shell.enter("Run the sub-agent.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    reply.send(row_call()).unwrap();
    shell.wait(|s| shows(s, "tokens"));
    run.compare(&shell.screen(), "running", &[39]);
    (shell, record, open)
}

/// F12 R8: the row of a sub-agent that failed after a reply keeps the tokens of that reply.
#[test]
fn subagent_footer_row_keeps_its_tokens_once_failed() {
    let run = RowEnds::new("failed-run-1");
    let failure = TurnError::Answered(Box::new(Answer {
        status: 403,
        message: "BOOM_ROW".into(),
        ..Answer::default()
    }));
    let mut boot = Boot::default();
    let (mut shell, record, open) = row_after_a_call(&mut boot, &run, Some(failure));
    open.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    shell.wait(|s| shows(s, "failed · "));
    run.compare(&shell.screen(), "failed", &[39]);
    shell.key(Key::Down);
    shell.key(Key::Down);
    run.compare(&shell.screen(), "selected", &[39]);
}

/// F12 R8: `x` on the row of a running sub-agent stops it: the row stays, with the tokens of its
/// last reply, and a Turn of its own tells the main conversation.
#[test]
fn subagent_footer_row_keeps_its_tokens_once_stopped() {
    let run = RowEnds::new("stopped-run-2");
    let mut boot = Boot::default();
    let (mut shell, record, _open) = row_after_a_call(&mut boot, &run, None);
    shell.key(Key::Down);
    shell.key(Key::Down);
    run.compare(&shell.screen(), "selected", &[36, 38, 39]);
    shell.key(Key::Char('x'));
    run.compare(&shell.screen(), "stopped", &[36, 38, 39]);
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    run.compare(&shell.screen(), "stopped", &[15, 16, 36, 38, 39]);
    let requests = record.provider.requests();
    let Some(Message::User(notice)) = requests[3].messages.last() else {
        panic!("{:?}", requests[3].messages.last());
    };
    for told in [
        "<tool-use-id>toolu_ag</tool-use-id>",
        "<status>killed</status>",
        "<summary>Agent \"Worker Alpha\" was stopped by user</summary>",
    ] {
        assert!(notice.contains(told), "{told}: {notice}");
    }
    shell.key(Key::Esc);
    run.compare(&shell.screen(), "escape", &[38, 39]);
}

/// The shell whose one sub-agent of `run` made the recording's Read and waits for its next
/// reply, which the returned sender gives.
fn row_after_a_read<'a>(
    boot: &'a mut Boot,
    run: &RowEnds,
    mut provider: Recording,
) -> (Shell<'a>, ToolRecord, Sender<Vec<Content>>) {
    let first = provider.hold_prompt(ROW_ALPHA);
    let next = provider.hold_prompt("toolu_a1");
    let (mut shell, record, _open) = row_shell(boot, provider);
    let note = Path::new(fixture_path!("ws", "note.txt"));
    put_file(&record.files, note, b"alpha\nbeta\n");
    shell.enter("Start the work.");
    first.send(run.child("CHILD_ALPHA", 0)).unwrap();
    shell.wait(|s| shows(s, "tokens") && record.provider.requests().len() == 4);
    (shell, record, next)
}

/// F12 R8: the row of a stopped sub-agent opens its view, which ends with the interruption, and
/// `x` on it takes it away (stopped-view-run-1).
#[test]
fn subagent_row_stopped_with_x_opens_its_view_until_x_clears_it() {
    let run = RowEnds::new("stopped-view-run-1");
    let turns = vec![run.main(0), run.main(1), vec![], vec![], run.main(2)];
    let mut boot = Boot::default();
    let (mut shell, record, _next) = row_after_a_read(&mut boot, &run, row_provider(1200, turns));
    shell.wait(|s| !s.conversation.busy());
    for key in [Key::Down, Key::Down, Key::Char('x')] {
        shell.key(key);
    }
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    run.compare(&shell.screen(), "stopped", &[15, 17, 36, 38, 39]);
    shell.key(Key::Enter);
    let view = [6, 7, 8, 9, 10, 11, 12, 34, 36, 38, 39];
    run.compare(&shell.screen(), "view", &view);
    shell.key(Key::CtrlO);
    run.compare(&shell.screen(), "detail", &[6, 7, 10, 11, 12, 13]);
    shell.key(Key::CtrlO);
    run.compare(&shell.screen(), "detail-close", &view);
    shell.key(Key::Esc);
    run.compare(&shell.screen(), "escape", &view);
    shell.key(Key::Esc);
    run.compare(&shell.screen(), "escape-2", &[15, 17, 38, 39]);
    shell.key(Key::Down);
    run.compare(&shell.screen(), "again-down", &[36, 38, 39]);
    shell.key(Key::Down);
    run.compare(&shell.screen(), "again-selected", &[15, 17, 36, 38, 39]);
    shell.key(Key::Char('x'));
    run.compare(&shell.screen(), "cleared", &[15, 17, 36, 38]);
    assert_eq!(shell.conversation.kept_agent_views(), 0);
}

/// F12 R8: Escape in the view of a running sub-agent first drops the list's pointer, then stops
/// the sub-agent as `x` on its row does, then closes the view (view-escape-run-1). With the view
/// open `x` is a letter for the composer, whose draft Escape leaves (view-stopped-run-1).
#[test]
fn subagent_view_of_a_running_sub_agent_takes_escape_in_steps() {
    for label in ["view-escape-run-1", "view-stopped-run-1"] {
        let run = RowEnds::new(label);
        let turns = vec![run.main(0), run.main(1), vec![], vec![], run.main(2)];
        let provider = row_provider(1200, turns);
        let mut boot = Boot::default();
        let (mut shell, record, _next) = row_after_a_read(&mut boot, &run, provider);
        shell.wait(|s| !s.conversation.busy());
        for key in [Key::Down, Key::Down, Key::Enter] {
            shell.key(key);
        }
        let view = [6, 7, 8, 9, 10, 11, 33, 34, 36, 38, 39];
        run.compare(&shell.screen(), "view", &view);
        let typed = label == "view-stopped-run-1";
        let (first, last) = match typed {
            true => ("typed", "escape-2"),
            false => ("escape", "escape-3"),
        };
        shell.key(if typed { Key::Char('x') } else { Key::Esc });
        run.compare(&shell.screen(), first, &view);
        assert_eq!(shell.conversation.agent_count(), 1, "{label}");
        shell.key(Key::Esc);
        assert_eq!(shell.conversation.agent_count(), 0, "{label}");
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
        let stopped = if typed { "escape" } else { "escape-2" };
        run.compare(&shell.screen(), stopped, &view);
        shell.key(Key::Esc);
        run.compare(&shell.screen(), last, &[15, 17, 34, 38, 39]);
        assert_eq!(shell.composer.draft().text(), if typed { "x" } else { "" });
    }
}

/// The shell whose two sub-agents of `run` each made the recording's Read and wait for their next
/// replies, with no Turn running.
fn two_rows_after_a_read<'a>(
    boot: &'a mut Boot,
    run: &RowEnds,
) -> (Shell<'a>, ToolRecord, [Sender<Vec<Content>>; 2]) {
    let mut turns = vec![run.main(0), run.main(1)];
    turns.extend(vec![vec![]; 4]);
    turns.extend([run.main(2), run.main(3)]);
    let mut provider = row_provider(1200, turns);
    let children = ["CHILD_ALPHA", "CHILD_BETA"];
    let first = children
        .map(|child| provider.hold_prompt(&format!("{child}: read note.txt, then report.")));
    let next = ["toolu_a1", "toolu_b1"].map(|call| provider.hold_prompt(call));
    let (mut shell, record, _open) = row_shell(boot, provider);
    let note = Path::new(fixture_path!("ws", "note.txt"));
    put_file(&record.files, note, b"alpha\nbeta\n");
    shell.enter("Start the work.");
    for (child, first) in children.into_iter().zip(first) {
        first.send(run.child(child, 0)).unwrap();
    }
    shell.wait(|s| {
        let rows = s.screen();
        let counted = rows.iter().filter(|row| row.ends_with("tokens")).count();
        !s.conversation.busy() && record.provider.requests().len() == 6 && counted == 2
    });
    (shell, record, next)
}

/// F12 R8: with a sub-agent's view open, `x` stops the other one the pointer is on and then clears
/// its row, and is a letter for the composer on the viewed one's own row and on `main`
/// (view-other-x-run-2).
#[test]
fn subagent_view_leaves_x_to_the_row_of_another_sub_agent() {
    let run = RowEnds::new("view-other-x-run-2");
    let mut boot = Boot::default();
    let (mut shell, record, _next) = two_rows_after_a_read(&mut boot, &run);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    run.compare(&shell.screen(), "view", &[33, 37, 38, 39]);
    shell.key(Key::Down);
    let screen = shell.screen();
    run.compare(&screen, "beta", &[33, 37, 38, 39]);
    // The recorded row goes on with ` · ctrl+x ctrl+k to stop all agents`.
    assert_eq!(screen[35], "  enter to view · x to stop");
    shell.key(Key::Char('x'));
    run.compare(&shell.screen(), "beta-x", &[33, 35, 37, 38, 39]);
    assert_eq!(shell.conversation.agent_count(), 1);
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 7);
    for (key, step) in [
        (Key::Char('x'), "beta-x-2"),
        (Key::Char('x'), "own-x"),
        (Key::Backspace, "erased"),
        (Key::Down, "again-main"),
        (Key::Char('x'), "main-x"),
    ] {
        shell.key(key);
        run.compare(&shell.screen(), step, &[34, 36, 38, 39]);
    }
    assert_eq!(shell.conversation.agent_count(), 1);
}

/// F12 R8: `x` on a stopped sub-agent's row takes it away and leaves the pointer on the row above,
/// `main` for the first one, and nowhere with no row left (two-clear-run-1).
#[test]
fn subagent_row_cleared_with_x_leaves_the_pointer_on_the_row_above() {
    let run = RowEnds::new("two-clear-run-1");
    let mut boot = Boot::default();
    let (mut shell, record, _next) = two_rows_after_a_read(&mut boot, &run);
    shell.key(Key::Down);
    shell.key(Key::Down);
    run.compare(&shell.screen(), "alpha", &[37, 38, 39]);
    shell.key(Key::Char('x'));
    run.compare(&shell.screen(), "alpha-x", &[35, 37, 38, 39]);
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 7);
    shell.key(Key::Char('x'));
    run.compare(&shell.screen(), "alpha-x-2", &[36, 38, 39]);
    shell.key(Key::Down);
    run.compare(&shell.screen(), "beta", &[36, 38, 39]);
    shell.key(Key::Char('x'));
    run.compare(&shell.screen(), "beta-x", &[36, 38, 39]);
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 8);
    shell.key(Key::Char('x'));
    assert!(!shows(&shell, "● main"), "{:#?}", shell.screen());
    shell.key(Key::Char('x'));
    assert_eq!(shell.composer.draft().text(), "x");
}

/// F12 R8: the row of a stopped sub-agent goes by itself 30 s after the stop (stopped-lasts-run-1).
/// Its open view holds it, and it goes 30 s after that closed (stopped-view-lasts-run-1).
#[test]
fn subagent_row_stopped_with_x_goes_after_thirty_seconds() {
    for (label, viewed) in [
        ("stopped-lasts-run-1", false),
        ("stopped-view-lasts-run-1", true),
    ] {
        let run = RowEnds::new(label);
        let turns = vec![run.main(0), run.main(1), vec![], vec![], run.main(2)];
        let provider = row_provider(1200, turns);
        let mut boot = Boot::default();
        let (mut shell, record, _next) = row_after_a_read(&mut boot, &run, provider);
        shell.wait(|s| !s.conversation.busy());
        shell.key(Key::Down);
        shell.key(Key::Down);
        // The stop's time is between these two.
        let mut since = Instant::now();
        shell.key(Key::Char('x'));
        let mut latest = Instant::now();
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
        if viewed {
            shell.key(Key::Enter);
            // The row's time begins again at each tick under its view.
            since += Duration::from_secs(40);
            latest = since;
            shell.tick(since);
            run.compare(&shell.screen(), "view-40", &[9, 11, 34, 36, 38, 39]);
            shell.key(Key::Esc);
            shell.key(Key::Esc);
            run.compare(&shell.screen(), "escape-2", &[15, 17, 38, 39]);
        }
        let (earliest, gone) = (since + ROW_KEPT, latest + ROW_KEPT);
        let wake = shell.conversation.deadline(Instant::now());
        assert!(
            wake.is_some_and(|wake| (earliest..=gone).contains(&wake)),
            "{label}"
        );
        shell.tick(earliest - Duration::from_millis(1));
        run.compare(&shell.screen(), "kept", &[15, 17, 38, 39]);
        assert!(shell.tick(gone), "{label}: nothing to draw");
        run.compare(&shell.screen(), "gone", &[15, 17, 36, 37, 38]);
        assert_eq!(shell.conversation.kept_agent_views(), 0, "{label}");
        assert!(shell.conversation.agent_tasks().is_empty(), "{label}");
    }
}

/// F12 R8: a stopped row that goes by itself under the pointer leaves it on `main` while another
/// sub-agent has a row (two-lasts-run-1).
#[test]
fn subagent_row_that_goes_by_itself_leaves_the_pointer_on_main() {
    let run = RowEnds::new("two-lasts-run-1");
    let mut boot = Boot::default();
    let (mut shell, record, _next) = two_rows_after_a_read(&mut boot, &run);
    for key in [Key::Down, Key::Down, Key::Down] {
        shell.key(key);
    }
    let earliest = Instant::now() + ROW_KEPT;
    shell.key(Key::Char('x'));
    let gone = Instant::now() + ROW_KEPT;
    run.compare(&shell.screen(), "beta-x", &[35, 37, 38, 39]);
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 7);
    shell.tick(earliest - Duration::from_millis(1));
    run.compare(&shell.screen(), "kept", &[35, 37, 39]);
    shell.tick(gone);
    run.compare(&shell.screen(), "gone", &[36, 38]);
    shell.key(Key::Down);
    run.compare(&shell.screen(), "next", &[36, 38]);
}

/// F12 R8: `x` while a Turn runs stops the sub-agent at once, and that Turn's end sends the
/// notification (stopped-busy-run-2).
#[test]
fn subagent_row_stopped_with_x_during_a_turn_is_told_after_it() {
    let run = RowEnds::new("stopped-busy-run-2");
    let turns = vec![run.main(0), vec![], vec![], vec![], run.main(2)];
    let mut provider = row_provider(1200, turns);
    let launched = provider.hold_prompt("toolu_ag");
    let mut boot = Boot::default();
    let (mut shell, record, _next) = row_after_a_read(&mut boot, &run, provider);
    run.compare(&shell.screen(), "running", &[36, 38, 39]);
    shell.key(Key::Down);
    shell.key(Key::Down);
    run.compare(&shell.screen(), "selected", &[36, 38, 39]);
    shell.key(Key::Char('x'));
    assert!(shell.conversation.busy());
    run.compare(&shell.screen(), "stopped", &[11, 13, 15, 36, 38, 39]);
    launched.send(run.main(1)).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    run.compare(&shell.screen(), "turn-ended", &[11, 15, 17, 36, 38, 39]);
}

/// How often each request so far says that the person stopped a sub-agent.
fn told_stops(record: &ToolRecord) -> Vec<usize> {
    let requests = record.provider.requests();
    let texts = requests.iter().map(|sent| format!("{:?}", sent.messages));
    texts
        .map(|text| text.matches("was stopped by user").count())
        .collect()
}

/// The row over the agents' while a Turn runs, once a key was pressed on them. With a stopped one
/// the recordings' ends with `↓ to resume subagent`.
const BUSY_ROW: &str = "  ⏸ manual mode on · esc to interrupt · ↓ to manage";

/// F12 R8: Escape in the view of a running sub-agent takes the same steps while a Turn runs, which
/// the one after them interrupts. The stop is told of once, after it (view-escape-busy-run-1,
/// where a Read that returned shows as running in the view until the stop, and the call's row
/// says how to manage the sub-agent from its launch on; Ryuzi's rows are those of the other
/// launches).
#[test]
fn subagent_view_takes_escape_in_steps_while_a_turn_runs() {
    let run = RowEnds::new("view-escape-busy-run-1");
    let turns = vec![run.main(0), vec![], vec![], vec![], run.main(2)];
    let mut provider = row_provider(1200, turns);
    let _launched = provider.hold_prompt("toolu_ag");
    let mut boot = Boot::default();
    let (mut shell, record, _next) = row_after_a_read(&mut boot, &run, provider);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    run.compare(&shell.screen(), "view", &[6, 7, 34, 36, 38]);
    shell.key(Key::Esc);
    run.compare(&shell.screen(), "escape", &[6, 7, 34, 36, 38]);
    shell.key(Key::Esc);
    run.compare(&shell.screen(), "escape-2", &[6, 7, 9, 11, 34, 36, 38]);
    shell.key(Key::Esc);
    let screen = shell.screen();
    run.compare(&screen, "escape-3", &[8, 38]);
    assert_eq!(screen[36], BUSY_ROW);
    assert!(shell.conversation.busy());
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    run.compare(&shell.screen(), "escape-4", &[8, 9, 11, 13, 15, 38]);
    assert_eq!(told_stops(&record), [0, 0, 0, 0, 1]);
}

/// F12 R8: the stop of a sub-agent with `x` is told of once, also when the Turn that ran is
/// interrupted: right after it, and not again with the next prompt (stopped-interrupt-run-2).
#[test]
fn subagent_row_stopped_with_x_is_told_once_after_an_interrupted_turn() {
    let run = RowEnds::new("stopped-interrupt-run-2");
    let turns = vec![
        run.main(0),
        vec![],
        vec![],
        vec![],
        run.main(2),
        run.main(3),
    ];
    let mut provider = row_provider(1200, turns);
    let _launched = provider.hold_prompt("toolu_ag");
    let mut boot = Boot::default();
    let (mut shell, record, _next) = row_after_a_read(&mut boot, &run, provider);
    for key in [Key::Down, Key::Down, Key::Char('x')] {
        shell.key(key);
    }
    run.compare(&shell.screen(), "stopped", &[36, 38, 39]);
    shell.key(Key::Esc);
    let screen = shell.screen();
    run.compare(&screen, "escape", &[38, 39]);
    assert_eq!(screen[36], BUSY_ROW);
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    run.compare(&shell.screen(), "escape-2", &[11, 13, 15, 38, 39]);
    shell.prompt("What now?");
    run.compare(&shell.screen(), "next", &[11, 13, 15, 19, 21]);
    assert_eq!(told_stops(&record), [0, 0, 0, 0, 1, 1]);
}

/// F12 R8: `/clear` does not come before the notice of a sub-agent stopped with `x`. While the
/// Turn runs it is refused, where the recorded one waits (stopped-clear-run-2); after it the
/// conversation left is told of the stop, and the new one of nothing.
#[test]
fn subagent_row_stopped_with_x_is_told_before_a_clear() {
    let run = RowEnds::new("stopped-clear-run-2");
    let turns = vec![
        run.main(0),
        vec![],
        vec![],
        vec![],
        run.main(2),
        run.main(3),
    ];
    let mut provider = row_provider(1200, turns);
    let launched = provider.hold_prompt("toolu_ag");
    let mut boot = Boot::default();
    let (mut shell, record, _next) = row_after_a_read(&mut boot, &run, provider);
    for key in [Key::Down, Key::Down, Key::Char('x'), Key::Esc] {
        shell.key(key);
    }
    let clears = |effects: Vec<Effect>| effects.iter().any(|e| matches!(e, Effect::Clear(_)));
    assert!(!clears(shell.enter("/clear")));
    launched.send(run.main(1)).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    assert!(clears(shell.enter("/clear")));
    shell.conversation.reset_session();
    shell.prompt("What now?");
    assert_eq!(told_stops(&record), [0, 0, 0, 0, 1, 0]);
}

/// F12 R8: `x` on the row of a sub-agent the Model's TaskStop has just stopped, which reads as
/// running until that Turn lets go, tells of no stop by the person. The row is a stopped one then,
/// as the recorded one is at once, and `x` clears it (taskstop-x-run-1).
#[test]
fn subagent_row_of_one_the_model_stopped_tells_of_no_stop_by_the_person() {
    let run = RowEnds::new("taskstop-x-run-1");
    let turns = vec![
        run.main(0),
        run.main(1),
        vec![],
        vec![],
        vec![],
        vec![],
        run.main(5),
    ];
    let mut provider = row_provider(1200, turns);
    let stop = provider.hold_prompt("Stop it.");
    let after = provider.hold_prompt("toolu_stop");
    let mut boot = Boot::default();
    let (mut shell, record, _next) = row_after_a_read(&mut boot, &run, provider);
    shell.wait(|s| !s.conversation.busy());
    let launch = result(
        follow_up(&record.provider.requests(), "toolu_ag"),
        "toolu_ag",
    );
    let id = launch
        .lines()
        .find_map(|line| line.strip_prefix("agentId: "));
    let input = serde_json::json!({"task_id": id.unwrap()});
    stop.send(vec![tool_call("toolu_stop", "TaskStop", input)])
        .unwrap();
    shell.enter("Stop it.");
    shell.wait(|_| record.provider.requests().len() == 6);
    for key in [Key::Down, Key::Down, Key::Char('x')] {
        shell.key(key);
    }
    run.compare(&shell.screen(), "alpha", &[36, 38, 39]);
    shell.key(Key::Char('x'));
    run.compare(&shell.screen(), "alpha-x", &[36, 37, 38, 39]);
    after.send(run.main(4)).unwrap();
    shell.wait(|s| !s.conversation.busy());
    // What was still untold would start a Turn of its own here.
    shell.tick(Instant::now());
    assert!(!shell.conversation.busy(), "{:#?}", shell.screen());
    shell.prompt("What now?");
    assert_eq!(told_stops(&record), [0; 7]);
}

/// F12 R8: a stopped sub-agent's row keeps its place when another sub-agent starts
/// (stopped-launch-run-1).
#[test]
fn subagent_row_stopped_with_x_stays_when_another_sub_agent_starts() {
    let run = RowEnds::new("stopped-launch-run-1");
    let turns = vec![
        run.main(0),
        run.main(1),
        vec![],
        vec![],
        run.main(2),
        run.main(3),
        vec![],
    ];
    let mut provider = row_provider(1200, turns);
    let beta = provider.hold_prompt("CHILD_BETA: read note.txt, then report.");
    let mut boot = Boot::default();
    let (mut shell, record, _next) = row_after_a_read(&mut boot, &run, provider);
    shell.wait(|s| !s.conversation.busy());
    for key in [Key::Down, Key::Down, Key::Char('x')] {
        shell.key(key);
    }
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 7);
    run.compare(&shell.screen(), "launched", &[35, 37, 38, 39]);
    drop(beta);
}

/// The seconds of the time `row` counts.
fn seconds(row: &str) -> u64 {
    let time = regex::Regex::new(r"\b(\d+)s\b").unwrap();
    time.captures(row).unwrap()[1].parse().unwrap()
}

/// What a resumed run's first request ends with.
const ROW_MESSAGE: &str = "The conversation that started you sent you a message while you \
    worked:\nMARKER_ROW: read it again.\n\nDeal with it before you finish your current task.";

/// F12 R8: until its first new reply, the row of a resumed sub-agent counts the tokens of the
/// earlier run's last reply, with that run's arrow; from then on it counts that reply's, `↓` for
/// one that called.
#[test]
fn subagent_footer_row_of_a_resumed_sub_agent_carries_the_earlier_runs_count() {
    for called in [true, false] {
        let run = RowEnds::new(if called {
            "resume-called-run-1"
        } else {
            "resume-nocall-run-1"
        });
        let mut turns = vec![run.main(0), run.main(1), run.main(2)];
        turns.extend(called.then(|| vec![Content::Text("ALPHA_REPORT_1".into())]));
        turns.extend([run.main(3), run.main(4), vec![], vec![]]);
        let mut provider = row_provider(4000, turns);
        let first = provider.hold_prompt(ROW_ALPHA);
        let resumed = provider.hold_prompt(ROW_MESSAGE);
        provider.prompt_tokens.insert(ROW_MESSAGE.into(), 2000);
        let mut boot = Boot::default();
        let (mut shell, record, open) = row_shell(&mut boot, provider);
        shell.enter("Run the sub-agent.");
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
        if called {
            first.send(row_call()).unwrap();
            shell.wait(|s| shows(s, "tokens"));
            run.compare(&shell.screen(), "first-run", &[39]);
            open.send(()).unwrap();
        } else {
            run.compare(&shell.screen(), "first-run", &[39]);
            first.send(text("ALPHA_REPORT_1")).unwrap();
        }
        let requests = if called { 8 } else { 7 };
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == requests);
        shell.wait(|s| shows(s, "  Worker Alpha  "));
        run.compare(&shell.screen(), "resumed-before", &[39]);
        resumed.send(row_call()).unwrap();
        shell.wait(|s| shows(s, "2.0k tokens"));
        run.compare(&shell.screen(), "resumed-after", &[39]);
    }
}

/// F12 R8: a resumed sub-agent whose new reply is text alone keeps the earlier run's `↓` beside
/// that reply's tokens, and its row stands still once it ended.
#[test]
fn subagent_footer_row_of_a_resumed_sub_agent_that_ended_keeps_its_arrow_and_time() {
    let run = RowEnds::new("resume-unnamed-run-1");
    // The agent ID in the recording's SendMessage is the run's own, so the test sends that call
    // once it knows the ID, as the reply to a prompt.
    let turns = vec![
        run.main(0),
        run.main(1),
        run.main(2),
        vec![Content::Text("ALPHA_REPORT_1".into())],
        run.main(5),
        vec![],
        run.main(4),
        vec![],
        vec![],
    ];
    let mut provider = row_provider(4000, turns);
    let first = provider.hold_prompt(ROW_ALPHA);
    let send = provider.hold_prompt("Go on.");
    let resumed = provider.hold_prompt(ROW_MESSAGE);
    provider.prompt_tokens.insert(ROW_MESSAGE.into(), 2000);
    let mut boot = Boot::default();
    let (mut shell, record, open) = row_shell(&mut boot, provider);
    shell.enter("Run the sub-agent.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    first.send(row_call()).unwrap();
    open.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 6);
    let mut call = run.main(3);
    let Content::ToolUse(message) = &mut call[0] else {
        panic!("{call:?}");
    };
    message.input["to"] = shell.conversation.agent_tasks()[0].id.clone().into();
    send.send(call).unwrap();
    shell.enter("Go on.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 9);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    run.compare(&shell.screen(), "resumed-before", &[39]);
    resumed.send(text("ALPHA_REPORT_2")).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 10);
    shell.wait(|s| shows(s, "2.0k tokens"));
    let ended = shell.screen();
    run.compare(&ended, "resumed-ended", &[39]);
    shell.conversation.age_viewed_agent(Duration::from_secs(31));
    assert_eq!(shell.screen()[39], ended[39]);
}

/// F12 R8: a sub-agent given a name has it on its row in place of its type, keeps its count when
/// resumed, its view's spinner row included, and reads `idle` once it ended. That spinner row
/// counts the resumed run's own time, where the footer row goes on from the launch.
#[test]
fn subagent_footer_row_of_a_named_sub_agent_shows_its_name_and_idle() {
    let run = RowEnds::new("resume-named-run-1");
    let report = vec![Content::Text("ALPHA_REPORT_1".into())];
    let turns = vec![
        run.main(0),
        run.main(1),
        run.main(2),
        report,
        run.main(3),
        run.main(4),
        vec![],
        vec![],
    ];
    let mut provider = row_provider(4000, turns);
    let first = provider.hold_prompt(ROW_ALPHA);
    let resumed = provider.hold_prompt(ROW_MESSAGE);
    let mut boot = Boot::default();
    let (mut shell, record, open) = row_shell(&mut boot, provider);
    shell.enter("Run the sub-agent.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    first.send(row_call()).unwrap();
    shell.wait(|s| shows(s, "↓ 4.0k tokens"));
    run.compare(&shell.screen(), "first-running", &[39]);
    let steps = run.launch["steps"].as_array().unwrap();
    let resumed_before = steps.iter().find(|step| step["label"] == "resumed-before");
    let recorded = &resumed_before.unwrap()["rows"];
    let recorded = [30, 39].map(|row: usize| recorded[row.to_string()].as_str().unwrap());
    let earlier = seconds(recorded[1]) - seconds(recorded[0]);
    assert_eq!(earlier, 9);
    open.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 8);
    shell.wait(|s| shows(s, "↑ 4.0k tokens)"));
    shell
        .conversation
        .age_viewed_agent(Duration::from_secs(earlier));
    let screen = shell.screen();
    run.compare(&screen, "resumed-before", &[39]);
    let spinner = (screen.iter().find(|row| row.ends_with("↑ 4.0k tokens)"))).unwrap();
    assert!(
        seconds(&screen[39]) >= seconds(spinner) + earlier,
        "{screen:#?}"
    );
    resumed.send(text("ALPHA_REPORT_2")).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 9);
    shell.wait(|s| shows(s, "idle"));
    run.compare(&shell.screen(), "resumed-ended", &[39]);
}

/// F12 R8: the view of a sub-agent given a name goes by it, in its title and in the composer's
/// hint, while the sub-agent runs and once it ended.
#[test]
fn subagent_view_of_a_named_sub_agent_goes_by_its_name() {
    for (label, step, replies) in [
        ("resume-named-run-1", "first-running", 3),
        ("named-ended-run-1", "ended", 2),
    ] {
        let run = RowEnds::new(label);
        let mut turns: Vec<_> = (0..replies).map(|index| run.main(index)).collect();
        turns.extend([vec![], run.main(replies)]);
        let mut provider = row_provider(4000, turns);
        let first = provider.hold_prompt(ROW_ALPHA);
        let mut boot = Boot::default();
        let (mut shell, record, _open) = row_shell(&mut boot, provider);
        shell.enter("Start the work.");
        let sent = replies + 1;
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == sent);
        for key in [Key::Down, Key::Down, Key::Enter] {
            shell.key(key);
        }
        run.compare(&shell.screen(), step, &[6, 7, 33, 34, 35, 36, 38]);
        if step == "ended" {
            first.send(run.child("CHILD_ALPHA", 0)).unwrap();
            shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == sent + 1);
            let rows = [6, 7, 8, 9, 10, 33, 34, 35, 36, 38, 39];
            run.compare(&shell.screen(), step, &rows);
        }
    }
}

/// F12 R8: two rows with titles too long for them: each title is cut for the widest status that
/// stands on any row, the word of a stopped row left out of that width.
#[test]
fn subagent_footer_rows_cut_their_titles_for_the_widest_status() {
    let run = RowEnds::new("two-rows-run-1");
    let mut provider = row_provider(1200, vec![run.main(0), run.main(1), vec![], vec![]]);
    let alpha = provider.hold_prompt(ROW_ALPHA);
    let bravo = provider.hold_prompt("CHILD_BETA: read note.txt, then report.");
    let mut boot = Boot::default();
    let (mut shell, record, _open) = row_shell(&mut boot, provider);
    shell.enter("Run the sub-agents.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    alpha.send(row_call()).unwrap();
    shell.wait(|s| shows(s, "tokens"));
    run.compare(&shell.screen(), "running", &[37, 38, 39]);
    for key in [Key::Down, Key::Down, Key::Char('x')] {
        shell.key(key);
    }
    run.compare(&shell.screen(), "stopped", &[35, 37, 38]);
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    run.compare(&shell.screen(), "stopped", &[16, 17, 35, 37, 38]);
    drop(bravo);
}

/// F12 R8: a row that failed without a reply is narrower than the running row's time and count,
/// its word included, so its title is cut where that row's is.
#[test]
fn subagent_footer_row_that_failed_without_a_reply_is_cut_as_the_running_one() {
    let run = RowEnds::new("two-rows-failed-run-1");
    let mut provider = row_provider(1200, vec![run.main(0), run.main(1), vec![]]);
    let alpha = provider.hold_prompt(ROW_ALPHA);
    let failure = TurnError::Answered(Box::new(Answer {
        status: 403,
        message: "BOOM_ROW".into(),
        ..Answer::default()
    }));
    provider.fail_prompt("CHILD_BETA: read note.txt, then report.", failure);
    let mut boot = Boot::default();
    let (mut shell, _record, _open) = row_shell(&mut boot, provider);
    shell.enter("Run the sub-agents.");
    shell.wait(|s| !s.conversation.busy() && shows(s, "failed · "));
    alpha.send(row_call()).unwrap();
    shell.wait(|s| shows(s, "tokens"));
    // As old as the recording's, whose time has two digits.
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    shell.conversation.age_viewed_agent(Duration::from_secs(11));
    shell.key(Key::Up);
    shell.key(Key::Enter);
    run.compare(&shell.screen(), "failed", &[37, 38, 39]);
}

/// The calls of a group that returned are counted with the one that runs, and a Read before the
/// reply keeps its own row (the recording's second launch).
#[test]
fn subagent_view_activity_counts_the_calls_of_a_group() {
    let viewed = Viewed::new(1);
    let mut boot = Boot::default();
    let (mut shell, record, release, open) = viewing(&mut boot, &viewed, None);
    release.send(viewed.reply(2)).unwrap();
    // The first command ends at once, the second stays held.
    open.send(()).unwrap();
    shell.wait(|s| shows(s, "sub-one (2s)"));
    viewed.compare(
        &shell.screen(),
        "running",
        &[6, 7, 8, 9, 10, 11, 12, 13, 14],
    );
    shell.key(Key::CtrlO);
    let detailed = "running-detail-open";
    viewed.compare(&shell.screen(), detailed, &[6, 7, 13, 15, 16, 17, 19]);
    shell.key(Key::CtrlO);
    open.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 6);
    viewed.compare(
        &shell.screen(),
        "ended",
        &[6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    );
}

/// Each reply keeps the time it came, whatever the clock says when the view is laid out again.
#[test]
fn subagent_view_activity_keeps_each_replys_time() {
    use crate::adapters::output::settings::transcript::Preferences;
    let viewed = Viewed::new(0);
    let mut boot = Boot::default();
    let (mut shell, _record, release, open) = viewing(&mut boot, &viewed, None);
    let came = shell.conversation.preferences.clock(true);
    release.send(viewed.reply(2)).unwrap();
    shell.wait(|s| shows(s, "Running 1 shell command"));
    // An hour later the next record lays the view out again.
    shell.conversation.preferences = Preferences::stopped("", "UTC", 3_600_000);
    open.send(()).unwrap();
    shell.wait(|s| shows(s, "SUB_VIEW done"));
    shell.key(Key::CtrlO);
    assert!(
        shell.screen()[9].trim_start().starts_with(&came),
        "{came}: {:#?}",
        shell.screen()
    );
}

/// What the shell keeps for the view of a sub-agent goes with its row: at once for one that
/// ended with its view closed, and with the view for one that ended in it.
#[test]
fn subagent_view_activity_is_dropped_with_the_row() {
    for watched in [false, true] {
        let viewed = Viewed::new(0);
        let mut boot = Boot::default();
        let (mut shell, record, release, open) = viewing(&mut boot, &viewed, None);
        if !watched {
            shell.key(Key::Up);
            shell.key(Key::Enter);
        }
        assert_eq!(shell.conversation.kept_agent_views(), 1);
        release.send(viewed.reply(2)).unwrap();
        open.send(()).unwrap();
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
        assert_eq!(
            shell.conversation.kept_agent_views(),
            usize::from(watched),
            "watched: {watched}"
        );
        if watched {
            shell.key(Key::Esc);
            assert!(shows(&shell, "SUB_VIEW done"), "{:#?}", shell.screen());
            shell.key(Key::Esc);
            assert_eq!(shell.conversation.kept_agent_views(), 0);
        }
    }
}

/// A view scrolled up holds its rows while the sub-agent goes on, and counts the sub-agent's new
/// replies, not the main conversation's.
#[test]
fn subagent_view_activity_scrolled_up_holds_its_rows() {
    let viewed = Viewed::new(0);
    let mut boot = Boot::default();
    let (mut shell, record, release, open) = viewing(&mut boot, &viewed, None);
    let long: Vec<String> = (1..=60).map(|n| format!("Paragraph {n}.")).collect();
    let mut reply = viewed.reply(2);
    reply[0] = Content::Text(long.join(
        "

",
    ));
    release.send(reply).unwrap();
    shell.wait(|s| shows(s, "Running 1 shell command"));
    shell.key(Key::PageUp);
    shell.key(Key::PageUp);
    let before = shell.screen();
    assert!(shows(&shell, "Jump to bottom"), "{before:#?}");
    open.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    assert_eq!(shell.screen()[1..20], before[1..20]);
    assert!(shows(&shell, "1 new message"), "{:#?}", shell.screen());
}

/// A view that closes because its sub-agent was stopped leaves the main transcript at its bottom.
#[test]
fn subagent_view_activity_leaves_no_scroll_behind() {
    let viewed = Viewed::new(0);
    let model = viewed.fixture["argv"][1].as_str().unwrap();
    let mut provider = Recording::new("anthropic", "Anthropic", &[model], Some(model)).turns(vec![
        viewed.reply(0),
        viewed.reply(1),
        vec![],
        vec![],
        text("STOPPED"),
    ]);
    let release = provider.hold_prompt("Say SUB_VIEW.");
    let stop = provider.hold_prompt("Stop it.");
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    shell.enter("Run the sub-agent.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    let requests = record.provider.requests();
    let launch = result(follow_up(&requests, "toolu_va_1"), "toolu_va_1");
    let id = (launch.lines().nth(1).unwrap()).strip_prefix("agentId: ");
    let id = serde_json::json!({"task_id": id.unwrap()});
    shell.enter("Stop it.");
    shell.wait(|_| record.provider.requests().len() == 4);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    assert!(shows(&shell, "From main"), "{:#?}", shell.screen());
    shell.scroll = 9;
    shell.expanded.click(1, Instant::now());
    stop.send(vec![tool_call("stop", "TaskStop", id)]).unwrap();
    shell.wait(|s| !s.conversation.busy() && s.conversation.agent_count() == 0);
    shell.tick(Instant::now());
    assert!(!shows(&shell, "From main"), "{:#?}", shell.screen());
    assert_eq!((shell.scroll, shell.expanded.opened()), (0, &[][..]));
    drop(release);
}

/// The view of a failed sub-agent can be opened until its row is cleared, so what it did is kept
/// until then.
#[test]
fn subagent_view_activity_of_a_failed_sub_agent_is_kept_until_it_is_cleared() {
    let viewed = Viewed::new(0);
    let (mut provider, gate) = anthropic()
        .turns(vec![viewed.reply(0), viewed.reply(1)])
        .scripted(Vec::new(), None);
    let failure = TurnError::Answered(Box::new(Answer {
        status: 400,
        message: "mock-provider: invalid request".into(),
        ..Answer::default()
    }));
    provider.fail_prompt("Say SUB_VIEW.", failure);
    drop(gate);
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    shell.enter("Run the sub-agent.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    assert!(shows(&shell, "failed · "), "{:#?}", shell.screen());
    assert_eq!(shell.conversation.kept_agent_views(), 1);
    for key in [Key::Down, Key::Down, Key::Char('x')] {
        shell.key(key);
    }
    assert!(!shows(&shell, "failed · "), "{:#?}", shell.screen());
    assert_eq!(shell.conversation.kept_agent_views(), 0);
}

/// Background agents, one of which a later Turn is told of, reopen as they showed
/// (fixtures/terminal/reopened-call-kinds-120x100.json, ran and more).
#[test]
fn background_agents_reopen_as_they_showed() {
    use super::one_transcript::{agent, compared};
    let mut boot = Boot::default();
    let calls = vec![
        agent("a1", "One task", "CHILD_ONE", true),
        agent("a2", "Another task", "CHILD_TWO", true),
    ];
    let told = text("Both told.");
    let turns = vec![calls, text("Launched."), told.clone(), told, vec![], vec![]];
    let mut provider = anthropic().turns(turns);
    let held = ["CHILD_ONE", "CHILD_TWO"].map(|prompt| provider.hold_prompt(prompt));
    let setup = Setup {
        switches: Switches {
            fork: Fork::Off,
            ..Switches::default()
        },
        ..Setup::default()
    };
    let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
    let journal = WaitingJournal::default();
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    shell.enter("Launch them.");
    shell.wait(|shell| !shell.conversation.busy() && record.provider.requests().len() == 4);
    for (child, report) in held.iter().zip(["First report.", "Second report."]) {
        let asked = record.provider.requests().len();
        child.send(text(report)).unwrap();
        shell.wait(|shell| {
            !shell.conversation.busy() && record.provider.requests().len() == asked + 1
        });
    }
    let made = conversation::preview(&journal.records.lock().unwrap());
    // A reopened Session waits for none of them: its Turns ended.
    let ended = |entries: &[Entry]| {
        let mut entries = compared(entries);
        for entry in &mut entries {
            if matches!(entry, Entry::Row(row) if row.starts_with("✻ ")) {
                *entry = Entry::Row("✻".into());
            }
        }
        entries
    };
    assert_eq!(ended(&made), ended(&shell.transcript));
}
