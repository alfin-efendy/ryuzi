//! One transcript: the entries a Session shows while it runs are those its records give when it is
//! reopened. The scripts are those of fixtures/terminal/reopened-call-kinds-120x100.json, where the
//! reference draws every kind of call the same in both.
use serde_json::{json, Value};

use super::*;
use crate::adapters::output::hooks::Commands;
use crate::adapters::output::journal::Projects;
use crate::application::session::Store as _;
use crate::application::tools::agent::{Fork, Switches};
use crate::domain::permission::Launch;

pub(super) const ID: &str = "77777777-7777-4777-8777-777777777777";

/// A Turn to run: the calls and texts of its replies, what it may do unasked, and the keys each of
/// its questions is answered with.
#[derive(Default)]
struct Script<'a> {
    allow: &'a [&'a str],
    deny: &'a [&'a str],
    hooks: Option<Value>,
    /// The files of the workspace, by name.
    files: &'a [(&'a str, &'a str)],
    turns: Vec<Vec<Content>>,
    keys: Vec<Vec<Key>>,
    /// Each folder below the workspace holds instructions, which its files' reads attach.
    nested: bool,
    /// The Agent tool is there, and each prompt of a sub-agent gets this reply, or none if it is
    /// empty.
    agents: &'a [(&'a str, &'a str)],
    /// The Session plans, and this file of the workspace is its plan.
    plan: Option<&'a str>,
    /// Escape while this command runs, or while the screen shows this.
    interrupts: Option<&'static str>,
    /// A prompt entered once the Turn is over.
    then: Option<&'a str>,
    /// What a file of the workspace holds before the Session is reopened; none, it is gone.
    left: Option<(&'a str, Option<&'a str>)>,
}

/// The instructions of the folders below the first.
pub(super) struct Nested(pub(super) PathBuf);

impl crate::application::tools::Attachments for Nested {
    fn clear_session(&mut self) {}

    fn for_sub_agent(&self) -> Box<dyn crate::application::tools::Attachments + Send> {
        Box::new(Nested(self.0.clone()))
    }

    fn after_read(&mut self, path: &Path) -> Vec<(PathBuf, String)> {
        let below = path.parent().filter(|folder| **folder != self.0);
        let file = below.map(|folder| folder.join("AGENTS.md"));
        file.map(|file| (file, "Rules.".into()))
            .into_iter()
            .collect()
    }
}

pub(super) fn store(scratch: &Scratch) -> Projects {
    Projects {
        workspace: scratch.0.clone(),
        data: scratch.0.join("data"),
        entrypoint: Entrypoint::Shell,
        recipient: None,
    }
}

fn rules(rules: &[&str]) -> Vec<Rule> {
    rules
        .iter()
        .map(|rule| Rule::parse(rule).unwrap())
        .collect()
}

/// `entries` as they are compared: a reopened Session names a reply's time by its Turn's end, and
/// keeps a thinking's time in milliseconds. What ran in the background is over in it, and so the
/// Turn's end no longer says that it runs, as it does live once the last one ended.
pub(super) fn compared(entries: &[Entry]) -> Vec<Entry> {
    let mut entries = entries.to_vec();
    for entry in &mut entries {
        match entry {
            Entry::Reply { label, .. } => *label = None,
            Entry::Agent { label, .. } => label.clear(),
            Entry::Row(row) => {
                for running in [" · 1 shell still running", " · 1 monitor still running"] {
                    if let Some(left) = row.strip_suffix(running) {
                        *row = left.to_owned();
                    }
                }
            }
            Entry::Group(members) => {
                for member in members {
                    if let grouped::Kind::Thought(Some(took)) = &mut member.kind {
                        *took = Duration::from_millis(took.as_millis() as u64);
                    }
                }
            }
            _ => {}
        }
    }
    entries
}

/// The entries `script` leaves as it runs, and those its Session reopens to.
fn both(name: &str, script: Script<'_>) -> (Vec<Entry>, Vec<Entry>) {
    let scratch = Scratch::new(&name.replace(|c: char| !c.is_alphanumeric(), "-"));
    let ws = &scratch.0;
    let places = Places {
        working: vec![ws.clone()],
        home: None,
    };
    let mut policy = Policy::new(
        &Launch {
            allow: rules(script.allow),
            deny: rules(script.deny),
            ..Default::default()
        },
        &[],
        true,
    );
    if script.plan.is_some() {
        policy.mode = Mode::Plan;
    }
    let mut files = Vec::new();
    for (name, text) in script.files {
        let path = ws.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        files.push((path, text.as_bytes().to_vec()));
    }
    let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let held = script.interrupts.map(|command| (command, release));
    let mut boot = Boot::default();
    // Each held request takes one of the empty replies.
    let mut turns = script.turns;
    turns.extend(script.agents.iter().map(|_| Vec::new()));
    let mut provider = anthropic().turns(turns);
    let mut unanswered = Vec::new();
    for (prompt, reply) in script.agents {
        let held = provider.hold_prompt(prompt);
        match reply.is_empty() {
            true => unanswered.push(held),
            false => held.send(text(reply)).unwrap(),
        }
    }
    let at = places.clone();
    let prepare = |actions: &mut Actions<Box<dyn Effects + Send>>| {
        if !script.agents.is_empty() {
            let switches = Switches {
                fork: Fork::Off,
                ..Switches::default()
            };
            actions.enable_agents_with(&Default::default(), Vec::new(), None, switches);
        }
        if let Some(plan) = script.plan {
            actions.set_plan_profile(Some(ws.join("profile")));
            let plan = ws.join(plan);
            let write = write_call("seed", plan.to_str().unwrap(), "");
            let result = ToolResult::ran("seed", "ok", None);
            let result = Message::UserBlocks(vec![Content::ToolResult(result)]);
            actions.restore_tools(&[
                Record::Message(Message::AssistantBlocks(vec![write])),
                Record::PlanWrite(result, Some((0, [1; 16]))),
            ]);
        }
    };
    let provider = provider.shared();
    let (mut shell, record) =
        tool_shell_prepared(&mut boot, provider, policy, held, at, files, true, prepare);
    let (ran, files) = (record.ran.clone(), record.files.clone());
    shell.conversation.background_agents(move || {
        Box::new(MemoryEffects {
            ran: ran.clone(),
            held: None,
            files: files.clone(),
            ended: Arc::default(),
        })
    });
    if let Some(settings) = &script.hooks {
        shell.conversation.hooks = Some(ToolHooks::new(
            Commands::shell_from_settings(settings),
            ws.clone(),
            ws.clone(),
            "session",
        ));
    }
    if script.nested {
        shell
            .conversation
            .attach_reads(Box::new(Nested(ws.clone())));
    }
    let store = store(&scratch);
    shell
        .conversation
        .open_journal(Recorder::new(store.create(ID)), &Reopened::default());
    shell.enter("Run it.");
    for keys in script.keys {
        shell.wait(|shell| shell.conversation.modal());
        for key in keys {
            shell.key(key);
            shell.screen();
            shell.conversation.drawn();
        }
    }
    if let Some(command) = script.interrupts {
        shell.wait(|shell| shell.screen().iter().any(|row| row.contains(command)));
        shell.key(Key::Esc);
    }
    shell.wait(|shell| !shell.conversation.busy());
    if let Some(prompt) = script.then {
        shell.prompt(prompt);
    }
    let live = compared(&shell.transcript);
    drop(shell);
    match script.left {
        Some((name, Some(text))) => std::fs::write(ws.join(name), text).unwrap(),
        Some((name, None)) => std::fs::remove_file(ws.join(name)).unwrap(),
        None => {}
    }

    let saved = store.find(ID).unwrap();
    let (journal, reopened) = store.open(&saved).unwrap();
    let mut boot = Boot::default();
    let provider = anthropic().turns(vec![]).shared();
    let policy = Policy::default();
    let (mut shell, _) =
        tool_shell_with(&mut boot, provider, policy, None, places, Vec::new(), true);
    let entries = shell
        .conversation
        .open_journal(Recorder::reopened(journal, &reopened), &reopened);
    // No task outlives the program (exit-dialog-kinds-120x40.json, move-mix, attached).
    let counts = |entry: &Entry| matches!(entry, Entry::Row(row) if row.ends_with("still running"));
    assert!(!entries.iter().any(counts), "{name}: {entries:?}");
    (live, compared(&entries))
}

fn words(text: &str) -> Vec<Key> {
    text.chars().map(Key::Char).collect()
}

/// A Yes, or the No `down` rows below it, with `text`.
fn worded(down: usize, text: &str) -> Vec<Key> {
    let mut keys = vec![Key::Down; down];
    keys.push(Key::Tab);
    keys.extend(words(text));
    keys.push(Key::Enter);
    keys
}

fn question() -> Vec<Content> {
    let option = |label: &str| json!({"label": label, "description": format!("The {label} one")});
    let question = json!({"question": "Which one?", "header": "Choice", "multiSelect": false,
        "options": [option("Red"), option("Blue")]});
    vec![tool_call(
        "q",
        "AskUserQuestion",
        json!({"questions": [question]}),
    )]
}

/// The scripts that differ, each with its live entries and those of its records.
fn differing(scripts: Vec<(&str, Script<'_>)>) -> Vec<String> {
    let mut found = Vec::new();
    for (name, script) in scripts {
        let (live, reopened) = both(name, script);
        if live != reopened {
            found.push(format!(
                "{name}\n  live:     {:?}\n  reopened: {:?}",
                &live[1..],
                &reopened[1..]
            ));
        }
    }
    found
}

#[track_caller]
fn assert_one(scripts: Vec<(&str, Script<'_>)>) {
    let found = differing(scripts);
    assert!(
        found.is_empty(),
        "{} differ:\n{}",
        found.len(),
        found.join("\n")
    );
}

fn bash(command: &str) -> Vec<Content> {
    vec![bash_call("b", command, "Run it")]
}

/// The calls that ran, each with rows of its own or in a group.
#[test]
fn a_call_that_ran_reopens_as_it_showed() {
    let call = |tool: &str, input: Value| vec![vec![tool_call("c", tool, input)], text("Done.")];
    assert_one(vec![
        (
            "commands and reads around thinking",
            Script {
                allow: &["Bash"],
                files: &[("a.txt", "a\n")],
                turns: vec![
                    vec![read_call("r1", "a.txt"), bash_call("b1", "echo one", "One")],
                    bash("cat missing.txt"),
                    vec![read_call("r2", "missing.txt")],
                    text("Done."),
                ],
                ..Default::default()
            },
        ),
        (
            "Cron",
            Script {
                allow: &["CronCreate", "CronList", "CronDelete"],
                turns: vec![
                    vec![tool_call(
                        "s",
                        "ToolSearch",
                        json!({"query": "select:CronCreate,CronList,CronDelete"}),
                    )],
                    vec![tool_call(
                        "c",
                        "CronCreate",
                        json!({"cron": "23 14 2 3 *", "prompt": "PING", "recurring": false}),
                    )],
                    vec![tool_call("l", "CronList", json!({}))],
                    vec![tool_call("d", "CronDelete", json!({"id": "nojob"}))],
                    text("Done."),
                ],
                ..Default::default()
            },
        ),
        (
            "Monitor",
            Script {
                allow: &["Monitor"],
                turns: vec![
                    vec![tool_call(
                        "s",
                        "ToolSearch",
                        json!({"query": "select:Monitor,TaskStop"}),
                    )],
                    vec![tool_call(
                        "m",
                        "Monitor",
                        json!({"description": "watch", "command": "tail", "timeout_ms": 90000,
                            "persistent": false}),
                    )],
                    vec![tool_call("t", "TaskStop", json!({"task_id": "nothing9"}))],
                    text("Done."),
                ],
                ..Default::default()
            },
        ),
        (
            "web search",
            Script {
                allow: &["WebSearch"],
                turns: call("WebSearch", json!({"query": "QUERY_X"})),
                ..Default::default()
            },
        ),
        (
            "web page",
            Script {
                allow: &["WebFetch"],
                turns: call(
                    "WebFetch",
                    json!({"url": "https://example.test/", "prompt": "What is it?"}),
                ),
                ..Default::default()
            },
        ),
        (
            "worktree",
            Script {
                turns: vec![
                    vec![tool_call(
                        "s",
                        "ToolSearch",
                        json!({"query": "select:EnterWorktree,ExitWorktree"}),
                    )],
                    vec![tool_call("e", "EnterWorktree", json!({"name": "tree"}))],
                    vec![tool_call("x", "ExitWorktree", json!({"action": "keep"}))],
                    vec![tool_call("y", "ExitWorktree", json!({"action": "keep"}))],
                    text("Done."),
                ],
                ..Default::default()
            },
        ),
        (
            "notebook",
            Script {
                allow: &["Edit", "NotebookEdit"],
                files: &[("nb.ipynb", NOTEBOOK)],
                turns: vec![
                    vec![read_call("r", "nb.ipynb")],
                    vec![tool_call(
                        "n",
                        "NotebookEdit",
                        json!({"notebook_path": "nb.ipynb", "cell_id": "c1",
                            "new_source": "print(2)\nprint(3)"}),
                    )],
                    vec![tool_call(
                        "d",
                        "NotebookEdit",
                        json!({"notebook_path": "nb.ipynb", "cell_id": "c1", "new_source": "",
                            "edit_mode": "delete"}),
                    )],
                    text("Done."),
                ],
                ..Default::default()
            },
        ),
        (
            "changes of one file in one Turn",
            Script {
                allow: &["Edit", "Write"],
                files: &[("note.txt", "one\ntwo\n")],
                turns: vec![
                    vec![read_call("r", "note.txt")],
                    vec![
                        edit_call("e1", "note.txt", "one", "1", None),
                        edit_call("e2", "note.txt", "1", "uno", None),
                    ],
                    vec![tool_call(
                        "w",
                        "Write",
                        json!({"file_path": "note.txt", "content": "uno\ndos\n"}),
                    )],
                    text("Done."),
                ],
                ..Default::default()
            },
        ),
        (
            "a skill",
            Script {
                turns: vec![
                    vec![tool_call("k", "Skill", json!({"skill": "nothing"}))],
                    text("Done."),
                ],
                ..Default::default()
            },
        ),
        (
            "the plan written and changed",
            Script {
                plan: Some(PLAN),
                turns: vec![
                    vec![write_call("w", PLAN, "one\n")],
                    vec![edit_call("e", PLAN, "one", "two", None)],
                    text("Done."),
                ],
                ..Default::default()
            },
        ),
        (
            "an agent its Turn waited for",
            Script {
                agents: &[("CHILD_ONE", "First report.")],
                turns: vec![
                    vec![agent("a1", "One task", "CHILD_ONE", false)],
                    text("Done."),
                ],
                ..Default::default()
            },
        ),
        (
            "agents that were not started",
            Script {
                agents: &[("CHILD_ONE", "First report.")],
                turns: vec![
                    vec![tool_call(
                        "a1",
                        "Agent",
                        json!({"description": "Side task", "prompt": "Say it.",
                            "subagent_type": "no-such-agent"}),
                    )],
                    vec![tool_call(
                        "a2",
                        "Agent",
                        json!({"description": "No prompt"}),
                    )],
                    text("Done."),
                ],
                ..Default::default()
            },
        ),
        (
            "files its reads attached",
            Script {
                allow: &["Bash", "Write"],
                files: &[
                    ("a.txt", "a\n"),
                    ("child/file.txt", "c\n"),
                    ("other/file.txt", "o\n"),
                ],
                nested: true,
                turns: vec![
                    vec![read_call("r1", "child/file.txt"), read_call("r2", "a.txt")],
                    vec![read_call("r3", "a.txt")],
                    vec![
                        Content::Text("So.".into()),
                        read_call("r4", "other/file.txt"),
                        bash_call("b", "echo four", "Four"),
                        write_call("w", "new.txt", "new\n"),
                    ],
                    text("Done."),
                ],
                ..Default::default()
            },
        ),
    ]);
}

/// An Agent call, which waits for its agent unless it runs in the background.
pub(super) fn agent(id: &str, description: &str, prompt: &str, background: bool) -> Content {
    let input = json!({"description": description, "prompt": prompt,
        "subagent_type": "general-purpose", "run_in_background": background});
    tool_call(id, "Agent", input)
}

const PLAN: &str = "profile/plans/plan-quiet-river.md";

const NOTEBOOK: &str = r##"{"cells":[{"cell_type":"code","execution_count":null,"id":"c1","metadata":{},"outputs":[],"source":["print(1)"]},{"cell_type":"markdown","id":"c2","metadata":{},"source":["# Two"]}],"metadata":{},"nbformat":4,"nbformat_minor":5}"##;

/// The recorded case `name` of sub-agents and Writes, live and reopened.
pub(super) fn recorded(name: &str) -> Value {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/reopened-agents-and-writes-120x100.json"
    ))
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    cases
        .iter()
        .find(|case| case["case"] == name)
        .unwrap()
        .clone()
}

/// A Write of what its file already holds leaves an empty result row, live and reopened
/// (reopened-agents-and-writes-120x100.json, writes).
#[test]
fn a_write_that_changes_nothing_leaves_an_empty_row() {
    let recorded = recorded("writes");
    assert_eq!(recorded["reopenedDiffers"], json!([]));
    let recorded: Vec<String> = serde_json::from_value(recorded["ended"].clone()).unwrap();
    let of_writes: Vec<&[String]> = (recorded.windows(2))
        .filter(|rows| rows[0] == "● Write(one.txt)")
        .collect();
    assert_eq!(of_writes.len(), 2);
    let script = Script {
        allow: &["Write", "Edit"],
        files: &[("one.txt", "alpha\nbeta\n")],
        turns: vec![
            vec![write_call("w1", "one.txt", "alpha\nbeta\n")],
            vec![edit_call("e", "one.txt", "alpha", "gamma", None)],
            vec![write_call("w2", "one.txt", "gamma\nbeta\n")],
            text("Done."),
        ],
        ..Default::default()
    };
    let (live, reopened) = both("a write that changes nothing", script);
    assert_eq!(live, reopened);
    for (at, expected) in [1, 3].into_iter().zip(of_writes) {
        let Entry::FileChange { rows, .. } = &live[at] else {
            panic!("{:?}", live[at]);
        };
        let rows: Vec<&str> = rows.iter().map(|row| row.trim_end()).collect();
        assert_eq!(rows, expected);
    }
}

/// A refused Edit reopens with the change of its file as that is now, or of the call's own text
/// once the file holds it no more or is gone (reopened-refused-edits-120x100.json, changed).
#[test]
fn a_refused_edit_reopens_with_the_change_of_its_file_as_it_is() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/reopened-refused-edits-120x100.json"
    ))
    .unwrap();
    let changed: Vec<String> =
        serde_json::from_value(fixture["cases"][0]["detail"].clone()).unwrap();
    // No diff of Ryuzi's names a missing line end yet.
    let recorded = |file: &str| -> Vec<String> {
        let rows = changed.iter().map(|row| row.replace(r"{ws}\", ""));
        rows.skip_while(|row| *row != format!("● Update({file})"))
            .take_while(|row| !row.is_empty())
            .filter(|row| row.trim() != r"\ No newline at end of file")
            .collect()
    };
    let lines = |word: &str| -> String {
        let line = |n| match n {
            8 => format!("{word}\n"),
            n => format!("line {n:02}\n"),
        };
        (1..=12).map(line).collect()
    };
    let (alpha, delta) = (lines("alpha"), lines("delta"));
    let moved = format!("above 1\nabove 2\n{alpha}");
    let edit = |file: &str, old: &str, new: &str, all| edit_call("e", file, old, new, all);
    for (file, held, left, call) in [
        (
            "long.txt",
            alpha.as_str(),
            Some(delta.as_str()),
            edit("long.txt", "alpha", "gamma", None),
        ),
        (
            "two.txt",
            "alpha\nbeta\n",
            None,
            edit("two.txt", "beta", "zeta\neta", None),
        ),
        (
            "moved.txt",
            &alpha,
            Some(&moved),
            edit("moved.txt", "alpha", "gamma", None),
        ),
        (
            "many.txt",
            "x one\nx two\nmid\nx three\n",
            Some("z one\nz two\nmid\nz three\n"),
            edit("many.txt", "x", "y", Some(true)),
        ),
    ] {
        let script = Script {
            files: &[(file, held)],
            turns: vec![vec![read_call("r", file)], vec![call]],
            keys: vec![vec![Key::Esc]],
            left: Some((file, left)),
            ..Default::default()
        };
        let (_, reopened) = both(file, script);
        let Some(Entry::Rows(rows)) = reopened.last() else {
            panic!("{file}: {reopened:?}");
        };
        assert_eq!(*rows, recorded(file), "{file}");
    }
}

/// What a Session shows, and offers for a restore: each prompt's line, the entries above it and its
/// number.
type Shown = (Vec<Entry>, Vec<(String, usize, usize)>);

/// What a Session that `renderer` draws shows and offers once `turns` answered its `lines`, and
/// once it is reopened. Lines given together wait in the queue of the first, `HELD`, whose reply
/// takes an empty one's place; the request with `full` fills the window.
fn session(
    renderer: Renderer,
    full: &str,
    lines: &[&[&str]],
    turns: Vec<Vec<Content>>,
) -> [Shown; 2] {
    let scratch = Scratch::new("one-session");
    let ws = &scratch.0;
    std::fs::create_dir_all(ws.join(".ryuzi")).unwrap();
    let settings = r#"{"autoCompactWindow":100000}"#;
    std::fs::write(ws.join(".ryuzi/settings.json"), settings).unwrap();
    let store = store(&scratch);
    let mut provider = anthropic().turns(turns);
    provider.input_tokens = 10;
    provider.prompt_tokens = [(full.to_owned(), 100_000)].into();
    let held = provider.hold_prompt(HELD);
    [(provider, lines), (anthropic(), &[])].map(|(provider, lines)| {
        let mut boot = Boot::default();
        let places = Places {
            working: vec![ws.clone()],
            home: None,
        };
        let files = vec![(ws.join("one.txt"), b"one\n".to_vec())];
        let provider = provider.shared();
        let (mut shell, _) =
            tool_shell_with(&mut boot, provider, allow_bash(), None, places, files, true);
        shell.composer.set_renderer(renderer);
        let classic = renderer == Renderer::Classic;
        shell.conversation.set_classic(classic);
        let (recorder, reopened) = match lines {
            [] => {
                let (journal, reopened) = store.open(&store.find(ID).unwrap()).unwrap();
                (Recorder::reopened(journal, &reopened), reopened)
            }
            _ => (Recorder::new(store.create(ID)), Reopened::default()),
        };
        shell.transcript = shell.conversation.open_journal(recorder, &reopened);
        for together in lines {
            for line in *together {
                shell.enter(line);
            }
            if together[0] == HELD {
                held.send(text("Held.")).unwrap();
            }
            shell.wait(|shell| !shell.conversation.busy());
        }
        (
            compared(&shell.transcript),
            shell.conversation.shown_points(),
        )
    })
}

const HELD: &str = "Wait.";

/// `reply` after thinking.
fn thinking(mut reply: Vec<Content>) -> Vec<Content> {
    reply.insert(0, thought("Let me see."));
    reply
}

/// The thinking `text`, whose time the engine measures.
pub(super) fn thought(text: &str) -> Content {
    Content::Thinking {
        thinking: text.into(),
        signature: "c".repeat(80),
        origin: None,
        took: None,
    }
}

/// A Session of typed and queued prompts, commands and compactions reopens with the entries it
/// showed, and offers the prompts since its last compaction at the same places.
#[test]
fn a_session_reopens_with_its_entries_and_its_points() {
    let summary = || text("<summary>Summed.</summary>");
    let read = |id: &str| vec![read_call(id, "one.txt")];
    for renderer in [Renderer::Fullscreen, Renderer::Classic] {
        let [prompts, automatic, rounds, thoughts, manual, thought] = [
            session(
                renderer,
                "",
                &[
                    &["First."],
                    &["!echo hi"],
                    &["/context"],
                    &[HELD, "Queued one.", "Queued two."],
                    &["Last."],
                ],
                vec![
                    text("One."),
                    text("Shell."),
                    vec![],
                    text("Two."),
                    text("Three."),
                ],
            ),
            session(
                renderer,
                "Second.",
                &[&["First."], &["Second."], &["Third."], &["Fourth."]],
                vec![
                    text("One."),
                    text("Two."),
                    summary(),
                    text("Three."),
                    text("Four."),
                ],
            ),
            session(
                renderer,
                "Second.",
                &[&["First."], &["Second."], &["Third."], &["Fourth."]],
                vec![
                    text("One."),
                    read("r1"),
                    summary(),
                    read("r2"),
                    text("Two."),
                    text("Three."),
                    text("Four."),
                ],
            ),
            session(
                renderer,
                "r1",
                &[&["First."], &["Second."], &["Third."], &["Fourth."]],
                vec![
                    text("One."),
                    thinking(read("r1")),
                    thinking(read("r2")),
                    summary(),
                    thinking(read("r3")),
                    thinking(text("Two.")),
                    text("Three."),
                    text("Four."),
                ],
            ),
            session(
                renderer,
                "",
                &[&["First."], &["Second."], &["/compact"], &["Third."]],
                vec![text("One."), text("Two."), summary(), text("Three.")],
            ),
            session(
                renderer,
                "",
                &[&["First."], &["Second."], &["/compact"], &["Third."]],
                vec![
                    text("One."),
                    thinking(read("r1")),
                    thinking(text("Two.")),
                    summary(),
                    text("Three."),
                ],
            ),
        ];
        let sessions = [
            (prompts, 5),
            (automatic, 2),
            (rounds, 2),
            (thoughts, 2),
            (manual, 2),
            (thought, 2),
        ];
        for ([mut live, reopened], offered) in sessions {
            assert_eq!(reopened.0, live.0, "{renderer:?}");
            live.1.drain(..live.1.len() - offered);
            assert_eq!(reopened.1, live.1, "{renderer:?}");
        }
    }
}

/// A restore to a command of shell mode takes its rows from the screen
/// (fixtures/terminal/reopened-shell-commands-120x100.json, restore).
#[test]
fn a_restore_to_a_shell_command_takes_its_rows() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/reopened-shell-commands-120x100.json"
    ))
    .unwrap();
    let recorded = |state: &str| -> Vec<String> {
        serde_json::from_value(fixture["cases"][0][state].clone()).unwrap()
    };
    // Without the rows of the finished Turns, whose word and times differ.
    let transcript = |rows: Vec<String>| -> Vec<String> {
        let rows = rows.iter().map(|row| row.replace('\u{a0}', " "));
        let rows = rows.skip_while(|row| row != "❯ First.");
        rows.take_while(|row| !row.starts_with('─'))
            .filter(|row| !row.is_empty() && !row.starts_with('✻'))
            .collect()
    };
    let scratch = Scratch::new("restore-shell-command");
    let mut boot = Boot::default();
    let replies = ["REPLY_ONE.", "BANG_REPLY.", "REPLY_TWO."].map(text);
    let (mut shell, record) = tool_shell(&mut boot, replies.to_vec(), allow_bash(), None);
    let printed = (PathBuf::from("echo hi"), b"hi\n".to_vec());
    record.files.lock().unwrap().push(printed);
    (shell.conversation).open_journal(
        Recorder::new(store(&scratch).create(ID)),
        &Reopened::default(),
    );
    for line in ["First.", "!echo hi", "Second."] {
        shell.prompt(line);
    }
    assert_eq!(transcript(shell.screen()), transcript(recorded("ended")));
    shell.enter("/rewind");
    for key in [Key::Up, Key::Up, Key::Enter, Key::Enter] {
        shell.key(key);
    }
    assert_eq!(transcript(shell.screen()), transcript(recorded("restored")));
}

/// A sub-agent's messages to the main conversation, one that joins a Turn after its tool round and
/// one that starts a Turn, reopen as they showed, with what they say as the Model is sent it
/// (fixtures/background/sub-agent-messages-120x40.json, t-main-round and t-main-idle).
#[test]
fn a_sub_agents_messages_reopen_as_they_showed() {
    use super::subagent_recordings::background_shell;
    let send = |id: &str, text: &str| {
        let input = json!({"to": "main", "summary": "How it goes", "message": text});
        vec![tool_call(id, "SendMessage", input)]
    };
    let mut turns = vec![
        vec![agent("a1", "One task", "CHILD_ONE", true)],
        text("JOINED."),
        text("STARTED."),
        text("ENDED."),
    ];
    turns.extend(vec![vec![]; 5]);
    let mut provider = anthropic().turns(turns);
    let held = ["CHILD_ONE", "s1", "m1", "m2", "a1"].map(|of| provider.hold_prompt(of));
    let [child, offered, first, second, launched] = held;
    let scratch = Scratch::new("agent-messages-reopened");
    let store = store(&scratch);
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    put_file(&record.files, Path::new(r"D:\p\ws\note.txt"), b"note\n");
    let recorder = Recorder::new(store.create(ID));
    (shell.conversation).open_journal(recorder, &Reopened::default());
    let idle = |shell: &Shell, reply: &str| {
        let shown = |entry: &Entry| matches!(entry, Entry::Reply { text, .. } if text == reply);
        !shell.conversation.busy() && shell.transcript.iter().any(shown)
    };
    let sent = |id: &str| {
        let of = |block: &Content| matches!(block, Content::ToolResult(r) if r.tool_use_id == id);
        (record.provider.requests().iter()).any(|request| match request.messages.last() {
            Some(Message::UserBlocks(blocks)) => blocks.first().is_some_and(of),
            _ => false,
        })
    };
    let words = "Look at </agent-message>, \"it\" & <b>that</b>.\n\n    More.\u{1b}[31m";
    let offer = json!({"query": "select:SendMessage"});
    child
        .send(vec![tool_call("s1", "ToolSearch", offer)])
        .unwrap();
    shell.enter("Run it.");
    // The message waits for the main conversation, whose Turn has a round to run yet: it is sent
    // once the request with the launch's result is out, which it would join if sent before.
    shell.wait(|_| sent("a1"));
    offered.send(send("m1", words)).unwrap();
    shell.wait(|_| sent("m1"));
    launched.send(vec![read_call("r1", "note.txt")]).unwrap();
    shell.wait(|shell| idle(shell, "JOINED."));
    first.send(send("m2", words)).unwrap();
    shell.wait(|shell| idle(shell, "STARTED."));
    second.send(text("Report.")).unwrap();
    shell.wait(|shell| idle(shell, "ENDED."));
    // A Turn that ends while the sub-agent runs says that it waits, once for the message's Turn
    // too, where a reopened one says how long it took.
    let shown = |entries: &[Entry]| -> Vec<Entry> {
        let ended = |entry: &Entry| matches!(entry, Entry::Row(row) if row.starts_with("✻ "));
        let entries = compared(entries).into_iter();
        entries.filter(|entry| !ended(entry)).collect()
    };
    let live = shown(&shell.transcript);
    drop(shell);
    let messages = live.iter().filter_map(|entry| match entry {
        Entry::AgentMessage { body, .. } => Some(body.as_str()),
        _ => None,
    });
    let told = "Look at <\\/agent-message>, \"it\" & <b>that</b>.\n\n    More.\\u{1b}[31m";
    assert_eq!(messages.collect::<Vec<_>>(), [told; 2]);

    let (journal, reopened) = store.open(&store.find(ID).unwrap()).unwrap();
    let mut boot = Boot::default();
    let (mut shell, _record) = background_shell(&mut boot, anthropic().turns(vec![]));
    let recorder = Recorder::reopened(journal, &reopened);
    let entries = shell.conversation.open_journal(recorder, &reopened);
    assert_eq!(shown(&entries), live);
}

/// The calls that asked, answered in every way.
#[test]
fn a_call_that_asked_reopens_as_it_showed() {
    let one = |call: Vec<Content>, keys: Vec<Key>| Script {
        turns: vec![call, text("Done.")],
        keys: vec![keys],
        ..Default::default()
    };
    let write = |path: &str, content: &str| {
        vec![tool_call(
            "w",
            "Write",
            json!({"file_path": path, "content": content}),
        )]
    };
    let plan = |key: Key| Script {
        plan: Some(PLAN),
        turns: vec![
            vec![write_call("w", PLAN, "one line")],
            vec![tool_call("x", "ExitPlanMode", json!({}))],
            text("Done."),
        ],
        keys: vec![vec![key]],
        ..Default::default()
    };
    assert_one(vec![
        (
            "a command refused",
            one(bash("mkdir refused"), vec![Key::Esc]),
        ),
        (
            "a command among reads refused",
            Script {
                files: &[("a.txt", "a\n")],
                turns: vec![vec![
                    read_call("r1", "a.txt"),
                    bash_call("b1", "mkdir refused", "One"),
                    bash_call("b2", "mkdir later", "Two"),
                ]],
                keys: vec![vec![Key::Esc]],
                ..Default::default()
            },
        ),
        (
            "a Yes with words",
            one(bash("mkdir named"), worded(0, "and tell me")),
        ),
        (
            "a Yes with words before other calls of its reply",
            Script {
                files: &[("a.txt", "a\n")],
                turns: vec![
                    vec![
                        bash_call("b1", "mkdir one", "One"),
                        bash_call("b2", "mkdir two", "Two"),
                        read_call("r", "a.txt"),
                    ],
                    text("Done."),
                ],
                keys: vec![worded(0, "and tell me"), worded(0, "this one too")],
                ..Default::default()
            },
        ),
        (
            "a No with words, then a Yes",
            Script {
                turns: vec![bash("mkdir one"), bash("mkdir two"), text("Done.")],
                keys: vec![worded(2, "use another name"), vec![Key::Enter]],
                ..Default::default()
            },
        ),
        (
            "a No with words and nothing after",
            one(bash("mkdir one"), worded(2, "use another name")),
        ),
        (
            "a No with words, then a No",
            Script {
                turns: vec![bash("mkdir one"), bash("mkdir two")],
                keys: vec![worded(2, "use another name"), vec![Key::Esc]],
                ..Default::default()
            },
        ),
        (
            "a Write refused",
            one(write("new.txt", "one\ntwo\n"), vec![Key::Esc]),
        ),
        (
            "a Write and the next refused",
            Script {
                turns: vec![vec![
                    tool_call(
                        "w1",
                        "Write",
                        json!({"file_path": "1.txt", "content": "1\n"}),
                    ),
                    tool_call(
                        "w2",
                        "Write",
                        json!({"file_path": "2.txt", "content": "2\n"}),
                    ),
                ]],
                keys: vec![vec![Key::Esc]],
                ..Default::default()
            },
        ),
        (
            "an Edit refused",
            Script {
                files: &[("note.txt", "one\ntwo\nthree\n")],
                turns: vec![
                    vec![read_call("r", "note.txt")],
                    vec![edit_call("e", "note.txt", "two", "2", None)],
                ],
                keys: vec![vec![Key::Esc]],
                ..Default::default()
            },
        ),
        (
            "a notebook's change refused",
            Script {
                files: &[("nb.ipynb", NOTEBOOK)],
                turns: vec![
                    vec![read_call("r", "nb.ipynb")],
                    vec![tool_call(
                        "n",
                        "NotebookEdit",
                        json!({"notebook_path": "nb.ipynb", "cell_id": "c1",
                            "new_source": "print(2)"}),
                    )],
                ],
                keys: vec![vec![Key::Esc]],
                ..Default::default()
            },
        ),
        (
            "a page refused",
            one(
                vec![tool_call(
                    "f",
                    "WebFetch",
                    json!({"url": "https://example.test/", "prompt": "What is it?"}),
                )],
                vec![Key::Esc],
            ),
        ),
        (
            "a search refused",
            one(
                vec![tool_call("s", "WebSearch", json!({"query": "QUERY_X"}))],
                vec![Key::Esc],
            ),
        ),
        (
            "a Read refused",
            one(
                vec![read_call("r", fixture_path!("outside", "notes.txt"))],
                vec![Key::Esc],
            ),
        ),
        (
            "a command stopped as it ran",
            Script {
                allow: &["Bash"],
                turns: vec![bash("ping -n 40 127.0.0.1")],
                interrupts: Some("ping -n 40 127.0.0.1"),
                ..Default::default()
            },
        ),
        (
            "the first of two commands stopped as it ran, then a prompt",
            Script {
                allow: &["Bash"],
                turns: vec![
                    vec![
                        bash_call("b1", "ping -n 40 127.0.0.1", "One"),
                        bash_call("b2", "echo two", "Two"),
                    ],
                    text("Done."),
                ],
                interrupts: Some("ping -n 40 127.0.0.1"),
                then: Some("Go on."),
                ..Default::default()
            },
        ),
        (
            "a sub-agent stopped as it ran, then a prompt",
            Script {
                turns: vec![
                    vec![agent("a", "Side task", "CHILD: say so.", false)],
                    text("Done."),
                ],
                agents: &[("CHILD: say so.", "")],
                interrupts: Some("Initializing"),
                then: Some("Go on."),
                ..Default::default()
            },
        ),
        (
            "a command refused, then a prompt",
            Script {
                turns: vec![bash("mkdir refused"), text("Done.")],
                keys: vec![vec![Key::Esc]],
                then: Some("Go on."),
                ..Default::default()
            },
        ),
        (
            "a Yes with words to a Write",
            one(write("new.txt", "one\n"), worded(0, "and tell me")),
        ),
        ("a question answered", one(question(), vec![Key::Enter])),
        (
            "a question after a read of its reply",
            Script {
                files: &[("a.txt", "a\n")],
                turns: vec![
                    [vec![read_call("r", "a.txt")], question()].concat(),
                    text("Done."),
                ],
                keys: vec![vec![Key::Enter]],
                ..Default::default()
            },
        ),
        (
            "a question answered in words",
            one(question(), {
                let mut keys = vec![Key::Down, Key::Down];
                keys.extend(words("Green"));
                keys.push(Key::Enter);
                keys
            }),
        ),
        ("a question declined", one(question(), vec![Key::Esc])),
        ("a plan approved", plan(Key::Enter)),
        ("a plan refused", plan(Key::Esc)),
    ]);
}

/// The calls a rule, a hook or the shell refused.
#[test]
fn a_call_that_was_refused_reopens_as_it_showed() {
    let hook = |command: &str| {
        json!({"hooks": {"PreToolUse": [{"matcher": "Bash",
            "hooks": [{"type": "command", "command": command}]}]}})
    };
    let one = |call: Vec<Content>| Script {
        turns: vec![call, text("Done.")],
        ..Default::default()
    };
    assert_one(vec![
        (
            "a hook's block",
            Script {
                allow: &["Bash"],
                hooks: Some(hook("echo NO_HOOKED >&2; exit 2")),
                ..one(bash("echo hookblocked"))
            },
        ),
        (
            "a command a rule denies",
            Script {
                deny: &["Bash(rm *)"],
                ..one(bash("rm denied.txt"))
            },
        ),
        (
            "a redirection a rule denies",
            Script {
                allow: &["Bash"],
                deny: &["Read(./secret.txt)"],
                files: &[("secret.txt", "s\n")],
                ..one(bash("cat < secret.txt"))
            },
        ),
        (
            "a file a rule denies",
            Script {
                deny: &["Edit(./secret.txt)"],
                files: &[("secret.txt", "s\n")],
                ..one(vec![edit_call("e", "secret.txt", "s", "t", None)])
            },
        ),
        ("a missing file", one(vec![read_call("r", "missing.txt")])),
        (
            "a file never read",
            Script {
                allow: &["Edit"],
                files: &[("note.txt", "one\n")],
                ..one(vec![edit_call("e", "note.txt", "absent", "t", None)])
            },
        ),
        (
            "a tool Ryuzi has not, after a change and by itself",
            Script {
                allow: &["Write"],
                turns: vec![
                    vec![tool_call(
                        "w",
                        "Write",
                        json!({"file_path": "new.txt", "content": "one\n"}),
                    )],
                    vec![tool_call("u", "NoSuchTool", json!({}))],
                    vec![
                        Content::Text("So.".into()),
                        tool_call("v", "NoSuchTool", json!({})),
                    ],
                    text("Done."),
                ],
                ..Default::default()
            },
        ),
        (
            "an input the tool refuses",
            one(vec![tool_call("m", "Monitor", json!({"command": 3}))]),
        ),
    ]);
}
