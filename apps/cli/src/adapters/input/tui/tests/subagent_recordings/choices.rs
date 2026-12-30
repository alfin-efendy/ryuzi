//! What the shell's background agents run on (F12 R12) and the agent files a prompt takes up (F12
//! R13), with the Anthropic adapter against a loopback server where the request itself is told.

use super::super::super::conversation::Held;
use super::*;
use crate::adapters::output::anthropic::Anthropic;
use crate::domain::agent::{Agent, Definition, Source, Tools};
use crate::domain::background::{Carried, Launch};
use crate::domain::context::Context;
use serde_json::json;
use std::cell::RefCell;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::rc::Rc;
use std::sync::mpsc;

const MODEL: &str = "claude-opus-5-5";
/// What the main conversation's requests hold and no agent's does.
const MAIN: &str = "Start them.";

/// A loopback Messages API: each request of the main conversation gets the next of `calls`, an
/// Agent call, and then the text `LAUNCHED`; an agent's gets `DONE` once `open` was told so. Gives
/// its base URL and the bodies it received.
fn messages_api(calls: Vec<Value>, open: Receiver<()>) -> (String, Arc<Mutex<Vec<Value>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let bodies = Arc::<Mutex<Vec<Value>>>::default();
    let (seen, open) = (bodies.clone(), Arc::new(Mutex::new(open)));
    let calls = Arc::new(Mutex::new(calls.into_iter()));
    std::thread::spawn(move || {
        for socket in listener.incoming() {
            let (seen, open, calls) = (seen.clone(), open.clone(), calls.clone());
            std::thread::spawn(move || {
                let mut socket = socket.unwrap();
                let mut reader = BufReader::new(&mut socket);
                let (mut line, mut length) = (String::new(), 0);
                while reader.read_line(&mut line).unwrap() > 2 {
                    if let Some((name, value)) = line.split_once(':') {
                        if name.eq_ignore_ascii_case("content-length") {
                            length = value.trim().parse().unwrap();
                        }
                    }
                    line.clear();
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let body: Value = serde_json::from_slice(&body).unwrap();
                let main = body.to_string().contains(MAIN);
                seen.lock().unwrap().push(body);
                let call = main.then(|| calls.lock().unwrap().next()).flatten();
                if !main {
                    let _ = open.lock().unwrap().recv();
                }
                let reply = reply(call, if main { "LAUNCHED" } else { "DONE" });
                let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream";
                let length = reply.len();
                let _ = write!(
                    socket,
                    "{head}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{reply}"
                );
            });
        }
    });
    (base, bodies)
}

/// The events of a reply that makes the Agent call with the input `call`, or says `text`.
fn reply(call: Option<Value>, text: &str) -> String {
    let (block, delta, stop) = match call {
        Some(input) => (
            json!({"type": "tool_use", "id": input["description"], "name": "Agent", "input": {}}),
            json!({"type": "input_json_delta", "partial_json": input.to_string()}),
            "tool_use",
        ),
        None => (
            json!({"type": "text", "text": ""}),
            json!({"type": "text_delta", "text": text}),
            "end_turn",
        ),
    };
    let usage = json!({"input_tokens": 12, "output_tokens": 1});
    let events = [
        json!({"type": "message_start", "message": {"id": "msg_1", "type": "message",
            "role": "assistant", "model": MODEL, "content": [], "stop_reason": null,
            "stop_sequence": null, "usage": usage}}),
        json!({"type": "content_block_start", "index": 0, "content_block": block}),
        json!({"type": "content_block_delta", "index": 0, "delta": delta}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": stop, "stop_sequence": null},
            "usage": {"output_tokens": 5}}),
        json!({"type": "message_stop"}),
    ];
    let written = events.iter().map(|event| {
        let kind = event["type"].as_str().unwrap();
        format!("event: {kind}\ndata: {event}\n\n")
    });
    written.collect()
}

fn file_agent(name: &str, definition: Definition) -> Agent {
    Agent {
        name: name.into(),
        description: format!("Described {name}"),
        instructions: format!("BODY_{name}"),
        tools: Tools::All,
        disallowed_tools: Vec::new(),
        source: Source::Project,
        definition: Box::new(definition),
    }
}

/// The Actions of a shell whose Agent tool starts `agents`, for its conversation.
fn agent_actions(agents: Vec<Agent>) -> Actions<Box<dyn Effects + Send>> {
    let mut actions = Actions::new(Policy::default(), read_places(), offline())
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    actions.enable_agents(&Default::default(), agents, None);
    actions
}

fn offline() -> Box<dyn Effects + Send> {
    Box::new(Offline {
        ran: Arc::default(),
        files: Files::default(),
        gate: None,
        making: None,
    })
}

/// The Model and the effort an agent's call names, or else its type's file, are on the request
/// that goes out, and what they name of the agent is what its requests carry: its row in /tasks,
/// what `subagentStatusLine` reads and its metadata.
#[test]
fn an_agents_model_and_effort_are_on_its_request() {
    let (open, held) = mpsc::channel();
    let calls = vec![
        json!({"description": "Named", "prompt": "Work named.", "model": "haiku",
            "effort": "low"}),
        json!({"description": "Typed", "prompt": "Work typed.", "subagent_type": "typed"}),
        json!({"description": "Plain", "prompt": "Work plain."}),
    ];
    let (base, bodies) = messages_api(calls, held);
    let adapter = Anthropic::new(|name| (name == "ANTHROPIC_BASE_URL").then(|| base.clone()));
    let store = Memory::default().with("anthropic", Credential::api_key(ANTHROPIC_KEY));
    let mut chat = Chat::new(vec![Arc::new(adapter)], Box::new(store));
    chat.login("anthropic").unwrap();
    chat.choose_headless(&format!("anthropic::{MODEL}"))
        .unwrap();
    let typed = Definition {
        model: Some("sonnet".into()),
        effort: Some("high".into()),
        ..Definition::default()
    };
    let actions = agent_actions(vec![file_agent("typed", typed)]);
    let conversation = (talk(chat).0).with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.conversation.background_agents(offline);
    let scratch = Scratch::new("agent-choices");
    let writer = Writer::create(
        scratch.0.join("session.jsonl"),
        Path::new(fixture_path!("ws")),
        Entrypoint::Shell,
    );
    let recorder = Recorder::new(Box::new(writer));
    (shell.conversation).open_journal(recorder, &Reopened::default());
    shell.enter(MAIN);
    shell.wait(|s| !s.conversation.busy() && bodies.lock().unwrap().len() == 7);

    let route = |prompt: &str| {
        let bodies = bodies.lock().unwrap();
        let agents = bodies.iter().filter(|b| !b.to_string().contains(MAIN));
        let mut found = agents.filter(|b| b["messages"].to_string().contains(prompt));
        let body = found.next().expect("the agent's request");
        [&body["model"], &body["output_config"]["effort"]].map(|v| v.as_str().unwrap().to_owned())
    };
    let sent = [
        ("Named", ["claude-haiku-5-5", "low"]),
        ("Typed", ["claude-sonnet-5-6", "high"]),
        ("Plain", [MODEL, "medium"]),
    ];
    shell.enter("/tasks");
    let screen = shell.screen();
    for (name, on) in sent {
        assert_eq!(route(&format!("Work {}.", name.to_lowercase())), on);
        let tasks = shell.conversation.agent_tasks();
        let task = tasks.iter().find(|task| task.description == name).unwrap();
        let told = [&task.model, &task.effort].map(|told| told.as_deref().unwrap());
        assert_eq!(told, on);
        let shown = on[0].replace(MODEL, "Opus 5.5");
        let shown = shown.replace("claude-sonnet-5-6", "Sonnet 5.6");
        let row = format!("◯ {name}   running · {shown} · {} effort", on[1]);
        assert!(
            screen.iter().any(|drawn| drawn.contains(&row)),
            "{row}: {screen:#?}"
        );
        let file = format!("session/subagents/agent-{}.meta.json", task.id);
        let meta = std::fs::read(scratch.0.join(file)).unwrap();
        let meta: Value = serde_json::from_slice(&meta).unwrap();
        assert_eq!(meta["effort"], on[1], "{meta}");
        assert_eq!(meta["pickedEffortModel"], MODEL, "{meta}");
        let (model, named) = match name {
            "Named" => ("haiku", true),
            _ => (on[0], false),
        };
        assert_eq!(meta["model"], model, "{meta}");
        let marked = |member: &str| meta.get(member) == Some(&json!(true));
        assert_eq!(marked("modelNotNamed"), !named, "{meta}");
        assert_eq!(marked("launchedWithDefaults"), name == "Plain", "{meta}");
        assert_eq!(meta.get("worktreePath"), None, "{meta}");
    }
    shell.key(Key::Esc);
    drop(open);
    shell.wait(|s| !s.conversation.agents_running() && !s.conversation.busy());
}

/// What the shell tells of an agent when it starts is what its requests carry, although the
/// Session takes another effort before the first one goes out: while the agent's worktree is made.
#[test]
fn an_agent_runs_at_the_effort_told_when_it_started() {
    let (open, held) = mpsc::channel();
    let call = json!({"description": "Apart", "prompt": "Work apart.", "isolation": "worktree"});
    let (base, bodies) = messages_api(vec![call], held);
    let adapter = Anthropic::new(|name| (name == "ANTHROPIC_BASE_URL").then(|| base.clone()));
    let effort = adapter.effort.clone();
    let store = Memory::default().with("anthropic", Credential::api_key(ANTHROPIC_KEY));
    let mut chat = Chat::new(vec![Arc::new(adapter)], Box::new(store));
    chat.login("anthropic").unwrap();
    chat.choose_headless(&format!("anthropic::{MODEL}"))
        .unwrap();
    let files = Files::default();
    put_file(&files, Path::new(fixture_path!("ws", ".git")), b"");
    let repository = move |making| -> Box<dyn Effects + Send> {
        Box::new(Offline {
            ran: Arc::default(),
            files: files.clone(),
            gate: None,
            making,
        })
    };
    let mut actions = Actions::new(Policy::default(), read_places(), repository(None))
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    actions.enable_agents(&Default::default(), Vec::new(), None);
    let conversation = (talk(chat).0).with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.conversation.background_agents(move || {
        let effort = effort.clone();
        repository(Some(Box::new(move || {
            effort.select("anthropic", MODEL, "high").unwrap();
        })))
    });
    let scratch = Scratch::new("agent-told-effort");
    let writer = Writer::create(
        scratch.0.join("session.jsonl"),
        Path::new(r"D:pws"),
        Entrypoint::Shell,
    );
    let recorder = Recorder::new(Box::new(writer));
    (shell.conversation).open_journal(recorder, &Reopened::default());
    shell.enter(MAIN);
    shell.wait(|s| !s.conversation.busy() && bodies.lock().unwrap().len() == 3);

    let sent = {
        let bodies = bodies.lock().unwrap();
        let mut agents = bodies.iter().filter(|b| !b.to_string().contains(MAIN));
        agents.next().expect("the agent's request")["output_config"]["effort"].clone()
    };
    let task = shell.conversation.agent_tasks()[0].clone();
    assert_eq!(
        (task.effort.as_deref(), sent),
        (Some("medium"), json!("medium"))
    );
    let file = format!("session/subagents/agent-{}.meta.json", task.id);
    let meta = std::fs::read(scratch.0.join(file)).unwrap();
    let meta: Value = serde_json::from_slice(&meta).unwrap();
    assert_eq!(meta["effort"], "medium", "{meta}");
    drop(open);
    shell.wait(|s| !s.conversation.agents_running() && !s.conversation.busy());
}

/// A Workspace without files, for the @ list.
#[derive(Debug)]
struct NoFiles;

impl Paths for NoFiles {
    fn top_level(&self) -> Vec<String> {
        Vec::new()
    }

    fn index(&self) -> mention::Index {
        mention::Index::default()
    }
}

/// Each prompt takes up the agent files as they are then: the request that carries it lists
/// them, and so does the @ list.
#[test]
fn a_prompt_takes_up_the_agent_files_as_they_are() {
    let provider = anthropic().turns(vec![text("First."), text("Second.")]);
    let provider = provider.shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    chat.set_context(Context {
        environment: Some("Workspace".into()),
        ..Context::default()
    });
    let old = vec![file_agent("old", Definition::default())];
    let actions = Arc::new(Mutex::new(agent_actions(old.clone())));
    let files = Rc::new(RefCell::new(old));
    let read = files.clone();
    let conversation = (talk(chat).0)
        .with_actions(actions, Box::new(|_| {}))
        .with_agent_files(Box::new(move || read.borrow().clone()));
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    let catalog = Catalog::new(Vec::new(), Vec::new(), false);
    shell.composer = Composer::new(catalog, Some(Box::new(NoFiles)));
    let listed = |shell: &mut Shell<'_>, prompt: &str| {
        shell.prompt(prompt);
        let request = provider.requests().pop().unwrap();
        let context = request.context.environment.clone().unwrap_or_default();
        ["old", "new"].map(|name| context.contains(&format!("- {name}: Described {name}")))
    };
    assert_eq!(listed(&mut shell, "One."), [true, false]);
    files.replace(vec![file_agent("new", Definition::default())]);
    assert_eq!(listed(&mut shell, "Two."), [false, true]);
    shell.tick(Instant::now());
    type_text(&mut shell, "@");
    let screen = shell.screen().join("\n");
    assert!(
        screen.contains("new (agent)") && !screen.contains("old (agent)"),
        "{screen}"
    );
}

/// A Provider that carries `level` on every request, whose main conversation launches the agent
/// `alpha` and sends it a message when the prompt asks for that.
struct Relay {
    id: &'static str,
    level: &'static str,
    /// The Provider and the Model of each request of the agent.
    sent: Arc<Mutex<Vec<(String, String)>>>,
}

impl crate::application::chat::Provider for Relay {
    fn id(&self) -> &str {
        self.id
    }

    fn name(&self) -> &str {
        self.id
    }

    fn connect(&self, _: &Credential) -> Result<crate::application::chat::Catalog, String> {
        Ok(Default::default())
    }

    fn effort_sent(&self, _: &str, _: &Credential, _: Option<&str>) -> Option<String> {
        Some(self.level.to_owned())
    }

    fn stream(
        &self,
        request: &Request,
        _: &Credential,
        delta: &mut dyn FnMut(Delta),
        _: &mut dyn FnMut(crate::domain::turn::Event),
        _: &crate::application::retry::Interrupt,
    ) -> Result<crate::domain::turn::Reply, TurnError> {
        let first = format!("{:?}", request.messages.first());
        let last = format!("{:?}", request.messages.last());
        let content = if first.contains("Work alpha.") {
            let route = (self.id.to_owned(), request.model.clone());
            self.sent.lock().unwrap().push(route);
            Content::Text("DONE".into())
        } else if last.contains("toolu_find") {
            let input = json!({"to": "alpha", "message": "More."});
            tool_call("toolu_send", "SendMessage", input)
        } else if last.contains("Send it on.") {
            let input = json!({"query": "select:SendMessage"});
            tool_call("toolu_find", "ToolSearch", input)
        } else if last.contains(MAIN) {
            let input = json!({"description": "Alpha", "prompt": "Work alpha.", "name": "alpha",
                "model": "haiku"});
            tool_call("toolu_alpha", "Agent", input)
        } else {
            Content::Text("OK.".into())
        };
        let mut said = String::new();
        match &content {
            Content::ToolUse(tool) => {
                delta(Delta::ToolStart(tool.name.clone()));
                delta(Delta::ToolUse(tool.clone()));
            }
            Content::Text(text) => {
                said.clone_from(text);
                delta(Delta::BlockStart { thinking: false });
                delta(Delta::Text(text.clone()));
                delta(Delta::BlockEnd);
            }
            _ => {}
        }
        let now = Instant::now();
        let stop = match said.is_empty() {
            true => "tool_use",
            false => "end_turn",
        };
        Ok(crate::domain::turn::Reply {
            model: request.model.clone(),
            stop_reason: Some(stop.into()),
            refused: false,
            usage: Default::default(),
            timeline: crate::domain::turn::Timeline {
                sent: now,
                first_event: now,
                first_text: (!said.is_empty()).then_some(now),
                finished: now,
            },
            content: vec![content],
            text: said,
            requests: 1,
            after: None,
            cut_call: false,
        })
    }
}

/// An agent a message resumes after /model moved the Session to another Provider goes back to the
/// one it ran on once a person allows that (ADR 0100), and at its end its metadata names the Model
/// and the level of that run with its Provider, as `/tasks` does.
#[test]
fn a_resumed_agents_metadata_names_what_it_went_on_with() {
    let sent = Arc::<Mutex<Vec<(String, String)>>>::default();
    let relay = |id, level| -> Arc<dyn crate::application::chat::Provider> {
        let sent = sent.clone();
        Arc::new(Relay { id, level, sent })
    };
    let store = Memory::default()
        .with("first", Credential::api_key("one"))
        .with("second", Credential::api_key("two"));
    let providers = vec![relay("first", "high"), relay("second", "low")];
    let mut chat = Chat::new(providers, Box::new(store));
    chat.login("first").unwrap();
    chat.login("second").unwrap();
    chat.choose_headless("first::small-haiku").unwrap();
    let actions = Arc::new(Mutex::new(agent_actions(Vec::new())));
    let conversation = (talk(chat).0).with_actions(actions, Box::new(|_| {}));
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.conversation.background_agents(offline);
    let scratch = Scratch::new("agent-resumed-elsewhere");
    let writer = Writer::create(
        scratch.0.join("session.jsonl"),
        Path::new(fixture_path!("ws")),
        Entrypoint::Shell,
    );
    let recorder = Recorder::new(Box::new(writer));
    (shell.conversation).open_journal(recorder, &Reopened::default());
    let ended = |shell: &mut Shell<'_>, runs: usize| {
        shell.wait(|s| {
            sent.lock().unwrap().len() == runs
                && !s.conversation.agents_running()
                && !s.conversation.busy()
        });
        let tasks = shell.conversation.agent_tasks();
        let file = format!("session/subagents/agent-{}.meta.json", tasks[0].id);
        let meta = std::fs::read(scratch.0.join(file)).unwrap();
        let meta: Value = serde_json::from_slice(&meta).unwrap();
        let row = [&tasks[0].model, &tasks[0].effort].map(|told| told.clone().unwrap());
        (row, meta)
    };
    shell.enter(MAIN);
    let (row, meta) = ended(&mut shell, 1);
    assert_eq!(row, ["small-haiku", "high"]);
    assert_eq!([&meta["model"], &meta["effort"]], ["haiku", "high"]);

    shell.enter("/model second::m2");
    if (shell.screen().iter()).any(|row| row.contains("Switch model?")) {
        shell.key(Key::Enter);
    }
    shell.enter("Send it on.");
    // Its conversation goes back to the Provider it ran on, which is another one now.
    elsewhere::asked(&mut shell);
    shell.key(Key::Up);
    shell.key(Key::Enter);
    let (row, meta) = ended(&mut shell, 2);
    let went = ("first".to_owned(), "small-haiku".to_owned());
    assert_eq!(*sent.lock().unwrap(), [went.clone(), went]);
    assert_eq!(row, ["first::small-haiku", "high"]);
    let told = [&meta["model"], &meta["effort"]];
    assert_eq!(told, ["first::small-haiku", "high"], "{meta}");
}

/// What tells the Model that an agent did not finish names the worktree the agent left: the Turn
/// that tells of the person's `x`, and what a background Session that takes the conversation over
/// is told of an agent that ended with the shell (ADR 0096). Where the agent's run goes on after the
/// time its end is waited for, both say that the worktree stays only if it holds changes. `/tasks`
/// lists the stopped one with what it ran on, also once its row went.
#[test]
fn what_tells_of_a_stop_names_the_worktree_the_agent_left() {
    static LEFT: Mutex<Option<Carried>> = Mutex::new(None);
    fn takes(_: &Path, _: &Launch) -> Result<Held, String> {
        Ok(Box::new(|carried: &Carried| {
            *LEFT.lock().unwrap() = Some(carried.clone());
        }))
    }
    for (handed_over, goes_on) in [(false, false), (true, false), (false, true), (true, true)] {
        let turns = ["LAUNCHED", "HEARD"].map(text);
        let turns = [starts_apart(false), Vec::new()].into_iter().chain(turns);
        let mut provider = anthropic().turns(turns.collect());
        let agent = provider.hold_prompt("Work apart.");
        let (open, gate) = mpsc::channel();
        let mut boot = Boot::default();
        let (mut shell, record) = isolating(&mut boot, provider, Some(gate));
        let provider = &record.provider;
        shell.conversation.service = takes;
        shell.enter(MAIN);
        shell.wait(|s| !s.conversation.busy() && provider.requests().len() == 3);
        let folder = match goes_on {
            false => keeps_its_worktree(&shell, &record),
            true => {
                let long = json!({"command": "echo long"});
                let long = tool_call("toolu_long", "Bash", long);
                agent.send(vec![long]).unwrap();
                shell.wait(|_| !record.ran.lock().unwrap().is_empty());
                worktree_folder(&shell)
            }
        };
        let told = match handed_over {
            false => {
                for key in [Key::Down, Key::Down, Key::Char('x')] {
                    shell.key(key);
                }
                if goes_on {
                    shell.tick(Instant::now() + Duration::from_secs(11));
                }
                shell.wait(|s| !s.conversation.busy() && provider.requests().len() == 4);
                if !goes_on {
                    for key in [Key::Down, Key::Down, Key::Char('x')] {
                        shell.key(key);
                    }
                    assert!(shell.conversation.agent_tasks().is_empty());
                    shell.conversation.show_tasks(Instant::now());
                    let rows = shell.screen();
                    let row = rows.iter().find(|row| row.contains("Apart   stopped · "));
                    assert!(
                        row.is_some_and(|row| row.ends_with("anthropic-default")),
                        "{rows:#?}"
                    );
                }
                format!("{:?}", provider.requests()[3].messages.last())
            }
            true => {
                let start = Instant::now();
                shell.leave_for_agents(start);
                shell.leave_for_agents(start + Duration::from_secs(1));
                let until = Instant::now() + Duration::from_secs(10);
                while shell.departed(Instant::now()).is_none() {
                    assert!(Instant::now() < until, "not left: {:#?}", shell.screen());
                    thread::sleep(Duration::from_millis(2));
                }
                format!("{:?}", LEFT.lock().unwrap().take().unwrap().ended)
            }
        };
        drop(open);
        // Debug writes each backslash twice.
        let left = format!(
            "<worktreePath>{}</worktreePath>",
            folder.replace('\\', r"\\")
        );
        let may_go = format!("<worktree>Kept only if it holds changes: {left}");
        let case = format!("handed over {handed_over}, goes on {goes_on}: {told}");
        assert!(told.contains(&left), "{case}");
        assert_eq!(told.contains(&may_go), goes_on, "{case}");
    }
}

/// The call that starts the agent `Apart` in a worktree of its own, for which it waits where
/// `awaited`.
fn starts_apart(awaited: bool) -> Vec<Content> {
    queued(&json!({"id": "toolu_apart", "name": "Agent", "input": {
        "description": "Apart", "prompt": "Work apart.", "isolation": "worktree",
        "run_in_background": !awaited}}))
}

/// A shell in a git repository, whose agents can have worktrees of their own. Their commands go on
/// until `gate` ends them, where there is one.
fn isolating(
    boot: &mut Boot,
    provider: Recording,
    gate: Option<Receiver<()>>,
) -> (Shell<'_>, ToolRecord) {
    let ran: Arc<Mutex<Vec<String>>> = Arc::default();
    let files = Files::default();
    put_file(&files, Path::new(fixture_path!("ws", ".git")), b"");
    let gate = gate.map(|gate| Arc::new(Mutex::new(gate)));
    let effects = {
        let (ran, files) = (ran.clone(), files.clone());
        move || -> Box<dyn Effects + Send> {
            Box::new(Offline {
                ran: ran.clone(),
                files: files.clone(),
                gate: gate.clone(),
                making: Some(Box::new(|| {})),
            })
        }
    };
    let mut policy = Policy::default();
    policy.mode = Mode::BypassPermissions;
    let mut actions = Actions::new(policy, read_places(), effects())
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let switches = Switches {
        fork: Fork::Off,
        ..Switches::default()
    };
    actions.enable_agents_with(&Default::default(), Vec::new(), None, switches);
    let record = ToolRecord {
        provider: provider.shared(),
        judgement: actions.judgement(),
        ran,
        rules: Default::default(),
        files,
        ended: Default::default(),
    };
    let conversation = (talk(chat(std::slice::from_ref(&record.provider))).0)
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(boot, conversation);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    shell.conversation.background_agents(effects);
    (shell, record)
}

/// The folder of the worktree that the one agent of `shell` works in.
fn worktree_folder(shell: &Shell<'_>) -> String {
    let tasks = shell.conversation.agent_tasks();
    format!(
        "{}{MAIN_SEPARATOR}agent-{}",
        fixture_path!("ws", ".ryuzi", "worktrees"),
        tasks[0].id
    )
}

/// [`worktree_folder`], where the agent wrote, so that it stays.
fn keeps_its_worktree(shell: &Shell<'_>, record: &ToolRecord) -> String {
    let folder = worktree_folder(shell);
    put_file(&record.files, Path::new(&folder), b"");
    folder
}

/// Where the first row of the transcript of `shell` with `words` stands on the screen.
fn row_of(shell: &Shell<'_>, words: &str) -> Option<usize> {
    shell.screen().iter().position(|row| row.contains(words))
}

/// Whether the person stops an agent with `x` on its row or in `/tasks`, a row names the worktree it
/// left (ADR 0096).
#[test]
fn a_row_names_the_worktree_of_an_agent_the_person_stopped() {
    for in_tasks in [false, true] {
        let turns = ["LAUNCHED", "HEARD", "MORE"].map(text);
        let turns = [starts_apart(false), Vec::new()].into_iter().chain(turns);
        let mut provider = anthropic().turns(turns.collect());
        let _agent = provider.hold_prompt("Work apart.");
        let mut boot = Boot::default();
        let (mut shell, record) = isolating(&mut boot, provider, None);
        shell.enter(MAIN);
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
        let folder = keeps_its_worktree(&shell, &record);
        match in_tasks {
            false => {
                for key in [Key::Down, Key::Down] {
                    shell.key(key);
                }
            }
            true => {
                shell.conversation.show_tasks(Instant::now());
                assert!(
                    row_of(&shell, "x to stop").is_some(),
                    "{:#?}",
                    shell.screen()
                );
            }
        }
        shell.key(Key::Char('x'));
        shell.wait(|s| row_of(s, "Apart left its worktree: ").is_some());
        let screen = shell.screen();
        assert!(screen.join("").contains(&folder), "{screen:#?}");
    }
}

/// That row stands under the row of the stop, also where the run has ended by the time the shell
/// looks: under the stopped call of an agent that the call waited for, and under what tells of the
/// stop of a background one (ADR 0096).
#[test]
fn the_row_of_a_left_worktree_stands_under_the_stop() {
    let x = [Key::Down, Key::Down, Key::Char('x')];
    let told = "Agent \"Apart\" was stopped by user";
    for (awaited, keys, stop) in [
        (true, &x[..], "Interrupted"),
        (true, &[Key::Esc], "Interrupted"),
        (false, &x, told),
    ] {
        let after = [text("MORE"), text("MORE")].into_iter();
        let turns = [starts_apart(awaited), Vec::new()].into_iter().chain(after);
        let mut provider = anthropic().turns(turns.collect());
        let _agent = provider.hold_prompt("Work apart.");
        let mut boot = Boot::default();
        let (mut shell, record) = isolating(&mut boot, provider, None);
        shell.enter(MAIN);
        shell.wait(|s| {
            let sent = record.provider.requests().len();
            let listed = !s.conversation.agent_tasks().is_empty();
            listed && s.conversation.busy() == awaited && sent == 3 - usize::from(awaited)
        });
        keeps_its_worktree(&shell, &record);
        for key in keys {
            shell.key(*key);
        }
        thread::sleep(Duration::from_millis(300));
        shell.wait(|s| row_of(s, "left its worktree").is_some() && !s.conversation.busy());
        let (left, stopped) = (row_of(&shell, "left its worktree"), row_of(&shell, stop));
        let drawn = shell.screen();
        assert!(stopped.is_some() && left > stopped, "{keys:?}: {drawn:#?}");
    }
}

/// A stop of the person takes effect at once where a call waits for an agent whose run goes on: the
/// Turn ends, or goes on after `x`, and the next prompt is answered. What answers the call says of
/// the worktree what is known then, and a row names it once the run has ended (ADR 0096).
#[test]
fn a_stop_waits_for_no_run_of_an_agent_its_call_waits_for() {
    const X: [Key; 3] = [Key::Down, Key::Down, Key::Char('x')];
    const X_ESC: [Key; 5] = [Key::Down, Key::Down, Key::Char('x'), Key::Esc, Key::Esc];
    let ctrl_c = [Key::Esc, Key::CtrlC];
    for keys in [&ctrl_c[..1], &ctrl_c[1..], &ctrl_c, &X, &X_ESC] {
        let long = tool_call("toolu_long", "Bash", json!({"command": "echo long"}));
        let after = if keys == X { "MORE" } else { "NEXT" };
        let turns = vec![starts_apart(true), vec![long], text(after), text("NEXT")];
        let (open, gate) = mpsc::channel();
        let mut boot = Boot::default();
        let (mut shell, record) = isolating(&mut boot, anthropic().turns(turns), Some(gate));
        shell.enter(MAIN);
        shell.wait(|_| !record.ran.lock().unwrap().is_empty());
        let folder = keeps_its_worktree(&shell, &record);
        let stopped = Instant::now();
        for key in keys {
            shell.key(*key);
            let next = Instant::now() + Duration::from_millis(50);
            shell.wait(|_| Instant::now() > next);
        }
        shell.wait(|s| !s.conversation.busy());
        shell.enter("Next.");
        shell.wait(|s| !s.conversation.busy() && row_of(s, "NEXT").is_some());
        let took = stopped.elapsed();
        assert!(took < Duration::from_secs(5), "{keys:?} took {took:?}");
        assert_eq!(row_of(&shell, "left its worktree"), None, "{keys:?}");
        if keys == X {
            let requests = record.provider.requests();
            let told = result(follow_up(&requests, "toolu_apart"), "toolu_apart");
            let left = format!("\nworktreePath: {folder} (kept only if it holds changes)\n");
            let interrupted = tools::INTERRUPTED;
            assert!(told.starts_with(&format!("{interrupted}{left}")), "{told}");
        }
        drop(open);
        shell.wait(|s| row_of(s, "Apart left its worktree: ").is_some());
        assert!(shell.screen().join("").contains(&folder), "{keys:?}");
    }
}
