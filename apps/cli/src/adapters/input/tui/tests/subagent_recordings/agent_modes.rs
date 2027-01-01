//! A sub-agent whose `--agents` definition names a permission mode, in the shell (F12 R14,
//! ticket 76): it is asked about in the mode it runs in, while the dialog's second choice is the
//! Session's, by its mode and in what it changes. The recorded launches are those of
//! fixtures/background/agent-modes-120x40.json, whose folder beside the workspace is
//! D:\p\outside here.

use super::shell_offer::answer;
use super::*;
use crate::domain::agent::{agent, Agent, Tools as Listed};
use crate::domain::command::{Origin, PromptFile};
use crate::domain::permission::DeclaredMode;
use serde_json::json;

const PROMPT: &str = "Review CHILD_TASK.";

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../../../tests/fixtures/background/agent-modes-120x40.json"
    ))
    .unwrap()
}

/// The type `reviewer` with the tools `tools`, whose definition names the mode `mode`.
fn reviewer(mode: Option<&str>, tools: &[&str]) -> Agent {
    let mut agent = agent("reviewer", "DESC");
    agent.instructions = "REVIEWER_PROMPT".into();
    agent.tools = Listed::Only(tools.iter().map(|tool| (*tool).to_owned()).collect());
    agent.definition.permission_mode = mode.and_then(DeclaredMode::parse);
    agent
}

fn delegate() -> Vec<Content> {
    let input = json!({"description": "Review it", "prompt": PROMPT,
        "subagent_type": "reviewer", "run_in_background": false});
    vec![tool_call("toolu_agent", "Agent", input)]
}

/// A policy in the mode `mode`.
fn policy(mode: &str) -> Policy {
    let mut policy = Policy::default();
    policy.mode = Mode::parse(mode).unwrap();
    policy
}

/// Every sub-agent runs within its call, as recorded with CLAUDE_CODE_DISABLE_BACKGROUND_TASKS.
fn within() -> Switches {
    Switches {
        no_background: true,
        ..Switches::default()
    }
}

/// The recorded folder the launch `case` writes in, as this workspace has it.
fn folder(case: &Value) -> &'static str {
    match case["outside"].as_bool().unwrap() {
        true => fixture_path!("outside"),
        false => fixture_path!("ws"),
    }
}

fn path(case: &Value, file: &str) -> String {
    Path::new(folder(case)).join(file).display().to_string()
}

/// The reply that calls Write for `file`, whose name without its ending is the call's ID.
fn write(case: &Value, file: &str) -> Vec<Content> {
    let input = json!({"file_path": path(case, file), "content": "TEXT\n"});
    vec![tool_call(file.trim_end_matches(".txt"), "Write", input)]
}

/// The screen on which the recorded launch `case` showed its dialog for `file`, if there was one.
fn recorded_dialog<'a>(case: &'a Value, file: &str) -> Option<&'a Value> {
    let title = format!(" Do you want to create {file}?");
    let mut steps = case["steps"].as_array().unwrap().iter();
    steps.find(|step| {
        let mut rows = step["rows"].as_object().unwrap().values();
        rows.any(|row| *row == title)
    })
}

/// The choices of that dialog.
fn recorded_choices(case: &Value, file: &str) -> Option<Vec<String>> {
    let step = recorded_dialog(case, file)?;
    let choices = step["choices"].as_array().unwrap().iter();
    let folder = |choice: &Value| {
        let choice = choice.as_str().unwrap();
        choice.replace(r"{run}\outside", fixture_path!("outside"))
    };
    Some(choices.map(folder).collect())
}

/// The choices of the dialog on the screen, each with the rows it wraps to.
fn choices(shell: &Shell<'_>) -> Vec<String> {
    let mut choices: Vec<String> = Vec::new();
    for row in shell.screen() {
        let choice = row
            .strip_prefix(" ❯ ")
            .or_else(|| row.strip_prefix("   "))
            .filter(|row| row.get(1..3) == Some(". "));
        match (choice, choices.last_mut()) {
            (Some(choice), _) => choices.push(choice.to_owned()),
            (None, Some(last)) if row.starts_with("      ") => {
                last.push(' ');
                last.push_str(row.trim());
            }
            (None, Some(_)) => break,
            (None, None) => {}
        }
    }
    choices
}

/// Asserts that the last row of the dialog for `file` is the recorded one: the hint, which names
/// the stop chord for a sub-agent in the background alone.
fn assert_hint(shell: &Shell<'_>, case: &Value, file: &str) {
    let hint = &recorded_dialog(case, file).unwrap()["rows"]["39"];
    assert_eq!(shell.screen().last().unwrap(), hint, "{}", case["case"]);
}

/// The key the recorded launch `case` answered its sub-agent's first dialog with.
fn first_key(case: &Value) -> Key {
    match case["keys"].as_str().unwrap() {
        "2 in the first dialog" => Key::Char('2'),
        "shift+tab in the first dialog" => Key::BackTab,
        "Escape in the first dialog" => Key::Esc,
        _ => Key::Char('1'),
    }
}

/// The recorded text `name`, in the words it has here: the product's name, and a refusal's first
/// sentence alone, since the guidance behind it is Ryuzi's own (ADR 0025).
fn text_of(recording: &Value, name: &str, path: &str) -> String {
    let text = recording["texts"][name].as_str().unwrap();
    let text = text.replace("{path}", path).replace("Claude Code", "Ryuzi");
    let (first, _) = text.split_once(" IMPORTANT: ").unwrap_or((&text, ""));
    match first.split_once(" The tool use was rejected") {
        Some((first, _)) => first.to_owned(),
        None => first.to_owned(),
    }
}

/// Replays the recorded launch `case`: the dialogs its sub-agent and then its main conversation
/// open, what each Write answers and leaves, and the mode the Session is in at the end. With
/// `moves` the call of a background one waits for it first, until it goes on in the background.
fn replay(recording: &Value, case: &Value, moves: bool) {
    let name = case["case"].as_str().unwrap();
    let background = name.starts_with("bg-");
    let mut turns = vec![delegate()];
    turns.extend(background.then(|| text("MAIN_ONE")));
    turns.extend([vec![], write(case, "two.txt"), text("CHILD_DONE")]);
    turns.push(text(if background { "MAIN_NOTED" } else { "MAIN_ONE" }));
    let all = turns.len();
    turns.extend([write(case, "main.txt"), text("MAIN_WROTE")]);
    let mut provider = anthropic().turns(turns);
    let release = provider.hold_prompt(PROMPT);
    let clock = Stepped::new();
    let setup = Setup {
        policy: policy(case["session"].as_str().unwrap()),
        agents: vec![reviewer(case["definition"].as_str(), &["Read", "Write"])],
        switches: match background {
            true if moves => Switches {
                fork: Fork::Off,
                auto_background: true,
                ..Switches::default()
            },
            true => Switches::default(),
            false => within(),
        },
        pace: moves.then(|| clock.clone() as Arc<dyn Pace>),
        ..Setup::default()
    };
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
    let sent = |count: usize| {
        let provider = record.provider.clone();
        move |shell: &Shell<'_>| {
            let done = !shell.conversation.busy() && provider.requests().len() == count;
            shell.conversation.panel(WIDTH).is_some() || done
        }
    };
    shell.enter("Delegate it.");
    if moves {
        shell.wait(|_| record.provider.requests().len() == 2);
        clock.advance(Duration::from_secs(120));
    }
    shell.wait(|_| record.provider.requests().len() == all - 3);
    let cycles = match case["keys"].as_str().unwrap() {
        keys if !keys.contains("in the composer") => 0,
        keys => 1 + usize::from(keys.contains("twice")),
    };
    for _ in 0..cycles {
        shell.key(Key::BackTab);
    }
    release.send(write(case, "one.txt")).unwrap();

    let second = match case["childWrites"][1] == "refused" {
        true => Key::Esc,
        false => Key::Char('1'),
    };
    let files = ["one.txt", "two.txt"];
    for (file, key) in files.into_iter().zip([first_key(case), second]) {
        shell.wait(sent(all));
        let asked = shell.conversation.panel(WIDTH).is_some();
        // Nothing is asked about the second one where the first answer let it through.
        let Some(recorded) = recorded_choices(case, file) else {
            assert!(!asked, "{name}, {file}: {:#?}", shell.screen());
            continue;
        };
        assert!(asked, "{name}, {file}: {:#?}", shell.screen());
        let title = " Create file · from the reviewer agent".to_owned();
        assert!(shell.screen().contains(&title), "{name}, {file}");
        assert_eq!(choices(&shell), recorded, "{name}, {file}");
        assert_hint(&shell, case, file);
        shell.key(key);
    }
    shell.wait(|shell| {
        shell.conversation.panel(WIDTH).is_none()
            && !shell.conversation.busy()
            && record.provider.requests().len() == all
    });
    let titled = "● reviewer(Review it)";
    assert!(case["steps"].to_string().contains(titled), "{name}");
    let rows = shell.screen();
    assert!(rows.iter().any(|row| row == titled), "{name}: {rows:#?}");

    let wrote = |id: &str, outcome: &str| {
        let path = path(case, &format!("{id}.txt"));
        let (said, error) = answer(&record.provider.requests(), id);
        let expected = text_of(recording, outcome, &path);
        assert!(said.starts_with(&expected), "{name}, {id}: {said}");
        let written = outcome == "written";
        assert_eq!(error, !written, "{name}, {id}: {said}");
        let file = record.file(&path);
        assert_eq!(file.is_some(), written, "{name}, {id}");
    };
    for (at, id) in ["one", "two"].into_iter().enumerate() {
        wrote(id, case["childWrites"][at].as_str().unwrap());
    }
    let main = recorded_choices(case, "main.txt");
    if main.is_some() || case["mainWrite"].is_string() {
        shell.enter("Write it.");
        shell.wait(sent(all + 2));
        assert_eq!(
            shell.conversation.panel(WIDTH).is_some(),
            main.is_some(),
            "{name}: {:#?}",
            shell.screen()
        );
        match main {
            Some(main) => {
                assert_eq!(choices(&shell), main, "{name}, main.txt");
                assert_hint(&shell, case, "main.txt");
                shell.key(Key::Esc);
                shell.wait(|shell| !shell.conversation.busy());
            }
            None => wrote("main", case["mainWrite"].as_str().unwrap()),
        }
    }
    let last = case["steps"].as_array().unwrap().last().unwrap();
    let footer = last["rows"]["39"].as_str().unwrap();
    let mode = footer.split(" · ").next().unwrap();
    let screen = shell.screen();
    assert!(screen[39].starts_with(mode), "{name}: {}", screen[39]);
    assert!(record.rules().is_empty(), "{name}");
    let added = (tools::judged(&record.judgement).places.additional().iter())
        .any(|dir| dir == Path::new(fixture_path!("outside")));
    assert_eq!(added, case["outside"] == true, "{name}");
}

/// The dialogs of a sub-agent that runs within its call, for each recorded pair of a Session's
/// mode and its definition's: which choices they give, and that the answers reach the Session.
#[test]
fn a_dialog_within_the_call_gives_the_choices_of_the_session() {
    let recording = recording();
    for case in recording["launches"].as_array().unwrap() {
        let name = case["case"].as_str().unwrap();
        if name.starts_with("fg-") {
            replay(&recording, case, false);
        }
    }
}

/// The same in the background, whether the sub-agent started there or its call waited for it
/// first, and with the Session's mode changed while it works, to plan mode too: that counts from
/// its next call on.
#[test]
fn a_dialog_in_the_background_gives_the_choices_of_the_session() {
    let recording = recording();
    for case in recording["launches"].as_array().unwrap() {
        let name = case["case"].as_str().unwrap();
        if name.starts_with("bg-") {
            replay(&recording, case, false);
            replay(&recording, case, true);
        }
    }
}

/// The conversation of a Session in the default mode whose sub-agent, of a type that names
/// `mode`, works within its call and once more within a message to it: it puts a task on the list
/// and reads a file in each run, and the main conversation then lists the tasks, changes the file
/// and runs the command the sub-agent ran. The person lets the sub-agent's edit and its command
/// through with the second choice. What every request said, the last screen, and what the Session
/// then has.
fn worked(mode: Option<&str>) -> (Vec<String>, Vec<String>, String) {
    let load = |id: &str, name: &str| {
        let query = json!({"query": format!("select:{name}")});
        vec![tool_call(id, "ToolSearch", query)]
    };
    let task = |id: &str, subject: &str| {
        let task = json!({"subject": subject, "description": "Do it."});
        vec![tool_call(id, "TaskCreate", task)]
    };
    let note = fixture_path!("ws", "note.txt");
    let read = |id: &str| vec![tool_call(id, "Read", json!({"file_path": note}))];
    let edit = |id: &str, old: &str, new: &str| {
        let input = json!({"file_path": note, "old_string": old, "new_string": new});
        vec![tool_call(id, "Edit", input)]
    };
    let check = |id: &str| vec![tool_call(id, "Bash", json!({"command": "npm run check"}))];
    let mut turns = vec![delegate(), load("load-create", "TaskCreate")];
    turns.extend([task("first", "In its call"), read("read-1")]);
    turns.extend([text("CHILD_DONE"), text("MAIN_ONE"), vec![]]);
    turns.extend([task("second", "In its next run"), read("read-2")]);
    turns.extend([edit("child-edit", "ONE", "TWO"), check("child-bash")]);
    turns.push(text("REPORT_TWO"));
    turns.push(load("load-list", "TaskList"));
    turns.push(vec![tool_call("list", "TaskList", json!({}))]);
    turns.extend([edit("main-edit", "TWO", "THREE"), check("main-bash")]);
    turns.push(text("CALL_DONE"));
    let all = turns.len();
    let mut provider = anthropic().turns(turns);
    let send = provider.hold_prompt("Go on.");
    let mut agent = reviewer(mode, &[]);
    agent.tools = Listed::All;
    let setup = Setup {
        agents: vec![agent],
        switches: within(),
        ..Setup::default()
    };
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
    put_file(&record.files, Path::new(note), b"ONE\n");
    shell.prompt("Delegate it.");
    let (handed_back, _) = answer(&record.provider.requests(), "toolu_agent");
    let id = regex::Regex::new(r"agentId: (\w+)").unwrap();
    let id = id.captures(&handed_back).unwrap()[1].to_owned();
    let message = json!({"to": id, "message": "Go on with it."});
    send.send(vec![tool_call("send", "SendMessage", message)])
        .unwrap();
    shell.enter("Go on.");
    for title in ["Edit file", "Bash command"] {
        let title = format!(" {title} · from the reviewer agent");
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some() || !shell.conversation.busy());
        assert!(shell.screen().contains(&title), "{:#?}", shell.screen());
        shell.key(Key::Char('2'));
    }
    shell.wait(|shell| !shell.conversation.busy());
    let requests = record.provider.requests();
    assert_eq!(requests.len(), all, "{mode:?}");
    let changing = regex::Regex::new(r"duration_ms: \d+").unwrap();
    let said = |request: &Request| {
        // The run a message starts within itself is offered ListAgents only with a mode of its
        // own (ledger, R19).
        let tools = request.tools.iter().map(|tool| tool.name);
        let tools: Vec<&str> = tools.filter(|name| *name != "ListAgents").collect();
        let said = format!("{:?} {tools:?} {:?}", request.messages, request.context);
        changing.replace_all(&said, "").replace(&id, "AGENT")
    };
    let requests = requests.iter().map(said).collect();
    let judged = tools::judged(&record.judgement);
    let session = format!(
        "{:?} {:?} {:?} {:?} {:?} {:?} {:?}",
        judged.shell_mode(),
        judged.places,
        judged.policy,
        judged.active_agent,
        record.file(note),
        record.rules(),
        record.ran()
    );
    drop(judged);
    (requests, shell.screen(), session)
}

/// What a sub-agent with a mode of its own shares with its Session and what it keeps for itself is
/// what one without shares and keeps, in its call and in a run that a message starts: its tasks
/// are the Session's, the tools it loaded and the files it read are its own, and what the person
/// answers in its dialog changes the Session.
#[test]
fn a_definition_that_names_the_sessions_mode_changes_nothing() {
    let (requests, screen, session) = worked(None);
    let rule = r#"["Bash(npm run *)"] ["npm run check", "npm run check"]"#;
    for has in ["AcceptEdits", "THREE", rule] {
        assert!(session.contains(has), "{has}: {session}");
    }
    let listed = &requests[requests.len() - 2];
    for task in ["In its call", "In its next run"] {
        assert!(listed.contains(task), "{listed}");
    }
    let (own, own_screen, own_session) = worked(Some("default"));
    for (at, (own, plain)) in own.iter().zip(&requests).enumerate() {
        let mut both = own.char_indices().zip(plain.chars());
        let parted = both.find(|((_, own), plain)| own != plain);
        let parted = parted.map_or(own.len().min(plain.len()), |((at, _), _)| at);
        assert!(own == plain, "request {at} parts at: {}", &own[parted..]);
    }
    assert_eq!(own_screen, screen);
    assert_eq!(own_session, session);
}

/// The view of a sub-agent shows its prompt alone before what it did, in its detailed transcript
/// too, where its definition names skills as where it names none (views of the recording). Its
/// first request has the skills' bodies.
#[test]
fn a_view_shows_no_skill_the_sub_agent_started_with() {
    let recording = recording();
    let names = ["probe-skill", "second"];
    for recorded in recording["views"].as_array().unwrap() {
        let name = recorded["case"].as_str().unwrap();
        let mut reviewer = reviewer(None, &["Read", "Write"]);
        let mut skills = Vec::new();
        if name == "view-skills" {
            reviewer.definition.skills = names.map(str::to_owned).to_vec();
            skills.extend(names.map(skill));
        }
        // The main conversation's next request and the sub-agent's second are held.
        let held = || vec![];
        let one = write(&json!({"outside": false}), "one.txt");
        let turns = vec![delegate(), one, held(), held(), text("MAIN_NOTED")];
        let mut provider = anthropic().turns(turns);
        let main = provider.hold_prompt("toolu_agent");
        let ends = provider.hold_prompt("one");
        let setup = Setup {
            policy: policy("acceptEdits"),
            agents: vec![reviewer],
            skills,
            ..Setup::default()
        };
        let mut boot = Boot::default();
        let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
        shell.enter("Delegate it.");
        shell.wait(|_| record.provider.requests().len() == 4);
        main.send(text("MAIN_ONE")).unwrap();
        shell.wait(|shell| !shell.conversation.busy());
        for key in [Key::Down, Key::Down, Key::Enter] {
            shell.key(key);
        }
        ends.send(text("CHILD_DONE")).unwrap();
        shell.wait(|shell| !shell.conversation.busy() && record.provider.requests().len() == 5);

        for (label, rows) in [("view", 6..14), ("expanded", 6..12), ("back", 6..14)] {
            let screen = shell.screen();
            let steps = recorded["steps"].as_array().unwrap();
            let step = steps.iter().find(|step| step["label"] == label).unwrap();
            for row in rows {
                let expected = step["rows"][row.to_string()].as_str().unwrap_or("");
                let expected = expected
                    .replace(r"{run}\ws", fixture_path!("ws"))
                    .replace('\\', std::path::MAIN_SEPARATOR_STR);
                assert_eq!(screen[row], expected, "{name}, {label}: {screen:#?}");
            }
            shell.key(Key::CtrlO);
        }
        let requests = record.provider.requests();
        let opened = |request: &&Request| match &request.messages[0] {
            Message::User(prompt) => prompt.trim_end() == PROMPT,
            _ => false,
        };
        let first = format!("{:?}", requests.iter().find(opened).unwrap().messages);
        for skill in names {
            let body = format!("BODY of {skill}");
            assert_eq!(first.contains(&body), name == "view-skills", "{first}");
        }
    }
}

/// A skill of the user that the Model can load.
fn skill(name: &str) -> Command {
    Command {
        name: name.into(),
        description: "Described".into(),
        aliases: Vec::new(),
        hint: None,
        origin: Origin::User,
        fullscreen_only: false,
        file: Some(PromptFile {
            path: format!("{name}/SKILL.md").into(),
            skill: true,
            user_invocable: true,
            model_invocable: true,
            workflow: None,
        }),
    }
}

/// The ways the person refuses the call in the dialog that is open: Escape (recorded), No, and No
/// with words of theirs.
const REFUSALS: [(&str, &[Key]); 3] = [
    ("Escape", &[Key::Esc]),
    ("No", &[Key::Char('3')]),
    (
        "words",
        &[Key::Down, Key::Down, Key::Tab, Key::Char('W'), Key::Enter],
    ),
];

/// Presses `keys` once a sub-agent's question about a Write is on the screen: a dialog takes none
/// before. They close it, which Ctrl+C does not: that answers nothing.
fn refuse(shell: &mut Shell<'_>, keys: &[Key]) {
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let screen = shell.screen();
    assert!(screen.iter().any(|row| row == "   3. No"), "{screen:#?}");
    shell.key(Key::CtrlC);
    assert!(shell.conversation.panel(WIDTH).is_some());
    for key in keys {
        shell.key(*key);
    }
    assert!(shell.conversation.panel(WIDTH).is_none(), "{keys:?}");
}

/// Asserts that the call `id`, a Write of `{id}.txt`, was refused by `way`, and did not run.
fn assert_refused(record: &ToolRecord, id: &str, way: &str) {
    let (said, error) = answer(&record.provider.requests(), id);
    let first = "Permission for this tool use was denied. ";
    assert!(error && said.starts_with(first), "{way}, {id}: {said}");
    assert_eq!(
        said.ends_with(":\nW"),
        way == "words",
        "{way}, {id}: {said}"
    );
    let file = record.file(&format!("{}{MAIN_SEPARATOR}{id}.txt", fixture_path!("ws")));
    assert!(file.is_none(), "{way}, {id}");
}

fn write_here(id: &str) -> Vec<Content> {
    let path = format!("{}{MAIN_SEPARATOR}{id}.txt", fixture_path!("ws"));
    vec![tool_call(
        id,
        "Write",
        json!({"file_path": path, "content": "TEXT\n"}),
    )]
}

/// Two sub-agents ask and the person refuses both, in every way: each is told and goes on to its
/// final message, which the main conversation takes up. In the background, where the one's
/// question waits for the other's, with the Turn that launched them over and with it still
/// running; and within the calls that it waits for, where the second starts after the first.
#[test]
fn two_sub_agents_go_on_after_their_calls_are_refused() {
    const IDS: [&str; 2] = ["one", "two"];
    for (way, keys) in REFUSALS {
        for (background, busy) in [(true, false), (true, true), (false, true)] {
            let launch = |id: &str| {
                let input = json!({"description": "Write it", "prompt": format!("Write {id}."),
                    "subagent_type": "reviewer", "run_in_background": background});
                tool_call(&format!("agent-{id}"), "Agent", input)
            };
            let mut turns = vec![IDS.map(launch).to_vec()];
            turns.extend(vec![vec![]; if background && busy { 5 } else { 4 }]);
            turns.extend(vec![text("MAIN_DONE"); 3]);
            let mut provider = anthropic().turns(turns);
            let asks = IDS.map(|id| provider.hold_prompt(&format!("Write {id}.")));
            let ends = IDS.map(|id| provider.hold_prompt(id));
            let main = (background && busy).then(|| provider.hold_prompt("agent-one"));
            let setup = Setup {
                agents: vec![reviewer(None, &["Write"])],
                switches: match background {
                    true => Switches {
                        fork: Fork::Off,
                        ..Switches::default()
                    },
                    false => within(),
                },
                ..Setup::default()
            };
            let mut boot = Boot::default();
            let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
            shell.enter("Delegate it.");
            if background {
                shell.wait(|shell| {
                    record.provider.requests().len() == 4 && shell.conversation.busy() == busy
                });
            }
            for (ask, id) in asks.iter().zip(IDS) {
                ask.send(write_here(id)).unwrap();
            }
            if background {
                for _ in IDS {
                    refuse(&mut shell, keys);
                }
                // Both are told, and work on. A running Turn holds what counts them.
                shell.wait(|_| record.provider.requests().len() == 6);
                assert!(busy || shell.conversation.agent_count() == 2, "{way}");
            }
            for (end, id) in ends.iter().zip(IDS) {
                if !background {
                    refuse(&mut shell, keys);
                }
                end.send(text(&format!("CHILD_{id}"))).unwrap();
            }
            if let Some(main) = main {
                main.send(text("MAIN_ONE")).unwrap();
            }
            shell.wait(|shell| {
                let requests = record.provider.requests();
                let said = format!("{:?}", requests.last().unwrap().messages);
                let told = said.contains("CHILD_one") && said.contains("CHILD_two");
                told && !shell.conversation.busy()
            });
            for id in IDS {
                assert_refused(&record, id, way);
            }
            assert_eq!(shell.conversation.agent_count(), 0, "{way}");
            let screen = shell.screen().join("\n");
            assert!(!screen.contains("Interrupted"), "{way}: {screen}");
            assert!(screen.contains("MAIN_DONE"), "{way}: {screen}");
            assert!(record.rules().is_empty(), "{way}");
        }
    }
}

/// The person refuses the call of a sub-agent's own sub-agent: that one goes on, and the one that
/// waits for it hears of its end as of any other, in the background and within the call.
#[test]
fn a_nested_sub_agent_goes_on_after_a_refused_call() {
    for (way, keys) in REFUSALS {
        for background in [true, false] {
            let launch = |id: &str, prompt: &str, background: bool| {
                let input = json!({"description": "Do it", "prompt": prompt,
                    "subagent_type": "general-purpose", "run_in_background": background});
                vec![tool_call(id, "Agent", input)]
            };
            let mut turns = vec![launch("agent-outer", "OUTER_TASK", background)];
            turns.extend(vec![vec![]; 4]);
            turns.extend(vec![text("MAIN_DONE"); 2]);
            let mut provider = anthropic().turns(turns);
            let held = ["OUTER_TASK", "INNER_TASK", "one", "agent-inner"];
            let [outer, inner, refused, ended] = held.map(|held| provider.hold_prompt(held));
            let setup = Setup {
                switches: match background {
                    true => Switches {
                        fork: Fork::Off,
                        ..Switches::default()
                    },
                    false => within(),
                },
                ..Setup::default()
            };
            let mut boot = Boot::default();
            let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
            shell.enter("Delegate it.");
            let nested = launch("agent-inner", "INNER_TASK", false);
            outer.send(nested).unwrap();
            inner.send(write_here("one")).unwrap();
            refuse(&mut shell, keys);
            let carries = |id: &str| {
                let requests = record.provider.requests();
                let result = |message: &Message| {
                    matches!(message, Message::UserBlocks(blocks) if blocks.iter().any(|block|
                        matches!(block, Content::ToolResult(result) if result.tool_use_id == id)))
                };
                (requests.iter()).any(|request| request.messages.last().is_some_and(result))
            };
            shell.wait(|_| carries("one"));
            assert_refused(&record, "one", way);
            refused.send(text("INNER_DONE")).unwrap();
            ended.send(text("OUTER_DONE")).unwrap();
            let told = || {
                let requests = record.provider.requests();
                format!("{:?}", requests.last().unwrap().messages).contains("OUTER_DONE")
            };
            shell.wait(|shell| told() && !shell.conversation.busy());
            let (said, error) = answer(&record.provider.requests(), "agent-inner");
            assert!(!error, "{way}: {said}");
            assert_eq!(shell.conversation.agent_count(), 0, "{way}");
        }
    }
}

/// A shell whose main conversation has launched the background sub-agent `agent-one` and is done,
/// and what replies to its requests: the first, and the one after its Write `one` was answered.
fn asking_shell(boot: &mut Boot) -> (Shell<'_>, ToolRecord, [Sender<Vec<Content>>; 2]) {
    let input = json!({"description": "Write it", "prompt": "Write one.",
        "subagent_type": "reviewer"});
    let turns = vec![vec![tool_call("agent-one", "Agent", input)], vec![], vec![]];
    let turns = [turns, vec![text("MAIN_DONE"); 3]].concat();
    let mut provider = anthropic().turns(turns);
    let replies = ["Write one.", "one"].map(|held| provider.hold_prompt(held));
    let setup = Setup {
        agents: vec![reviewer(None, &["Write"])],
        ..Setup::default()
    };
    let (mut shell, record) = background_shell_from(boot, provider, setup);
    shell.enter("Delegate it.");
    shell.wait(|shell| record.provider.requests().len() == 3 && !shell.conversation.busy());
    (shell, record, replies)
}

/// The way out of a background sub-agent that asks again and again, which the hint of its question
/// names: the stop chord, twice. It works while the question stands, where Ctrl+C does nothing:
/// the question goes, the call does not run, and the sub-agent sends nothing more. No other key of
/// the composer works there: Alt+P would open the model picker in the question's place.
#[test]
fn the_stop_chord_ends_a_sub_agent_that_asks() {
    let mut boot = Boot::default();
    let (mut shell, record, [first, _second]) = asking_shell(&mut boot);
    let calls = [write_here("one"), write_here("two")].concat();
    first.send(calls).unwrap();
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::CtrlC);
    let now = Instant::now();
    for input in super::keys::Parser::default().push("\u{1b}p") {
        shell.take_console_input(None, false, input, now, WIDTH, HEIGHT);
    }
    let asks = " Do you want to create one.txt?".to_owned();
    assert!(shell.screen().contains(&asks), "{:#?}", shell.screen());
    // The hint wraps on a narrow screen.
    let narrow = shell.conversation.panel(40).unwrap();
    let last = "ctrl+k twice to stop background agents";
    assert_eq!(narrow.last().unwrap(), last, "{narrow:#?}");
    stop_chord(&mut shell, now);
    assert!(shell.conversation.panel(WIDTH).is_some());
    assert_eq!(shell.conversation.agent_count(), 1);
    stop_chord(&mut shell, now + Duration::from_millis(500));
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_none());
    assert_eq!(shell.conversation.agent_count(), 0);
    let screen = shell.screen().join("\n");
    assert!(screen.contains("∷ Background agents stopped"), "{screen}");
    shell.prompt("Go on.");
    assert_eq!(record.provider.requests().len(), 4, "the main one's alone");
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert!(record.file(fixture_path!("ws", "one.txt")).is_none());
}

/// Between a No and the sub-agent's next question Ctrl+C reaches the shell: it stops the sub-agent.
#[test]
fn ctrl_c_after_a_refusal_stops_the_sub_agent() {
    let mut boot = Boot::default();
    let (mut shell, record, [first, second]) = asking_shell(&mut boot);
    first.send(write_here("one")).unwrap();
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Esc);
    shell.wait(|_| record.provider.requests().len() == 4);
    shell.key(Key::CtrlC);
    assert_eq!(shell.conversation.agent_count(), 0);
    let _ = second.send(write_here("two"));
    shell.prompt("Go on.");
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert_eq!(record.provider.requests().len(), 5);
}

/// A sub-agent in the background starts one of its own there, which asks: the person sees that
/// question and answers it.
#[test]
fn a_question_from_two_levels_down_in_the_background_reaches_the_person() {
    let launch = |id: &str, prompt: &str| {
        let input = json!({"description": "Do it", "prompt": prompt,
            "subagent_type": "general-purpose", "run_in_background": true});
        vec![tool_call(id, "Agent", input)]
    };
    let turns = [
        vec![launch("agent-outer", "OUTER_TASK")],
        vec![vec![]; 5],
        vec![text("MAIN_DONE"); 2],
    ];
    let mut provider = anthropic().turns(turns.concat());
    let held = ["OUTER_TASK", "agent-inner", "INNER_TASK", "one"];
    let [outer, waits, inner, _refused] = held.map(|held| provider.hold_prompt(held));
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell(&mut boot, provider);
    shell.enter("Delegate it.");
    outer.send(launch("agent-inner", "INNER_TASK")).unwrap();
    waits.send(text("OUTER_WAITS")).unwrap();
    inner.send(write_here("one")).unwrap();
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Char('1'));
    shell.wait(|_| record.file(fixture_path!("ws", "one.txt")).is_some());
}

/// Escape at the question of a sub-agent within its call refuses that call alone: the Turn goes on
/// (fg-default-none-esc), and nothing on the screen says that it was interrupted. With the question
/// closed, Escape interrupts it, and the sub-agent sends nothing more. So it does where the call
/// could still go on in the background.
#[test]
fn a_second_escape_interrupts_the_turn_of_a_refused_sub_agent() {
    let movable = Switches {
        fork: Fork::Off,
        auto_background: true,
        ..Switches::default()
    };
    for switches in [within(), movable] {
        let input = json!({"description": "Write it", "prompt": "Write one.",
            "subagent_type": "reviewer", "run_in_background": false});
        let turns = vec![vec![tool_call("agent-one", "Agent", input)], vec![], vec![]];
        let mut provider = anthropic().turns(turns);
        let [first, _second] = ["Write one.", "one"].map(|held| provider.hold_prompt(held));
        let setup = Setup {
            agents: vec![reviewer(None, &["Write"])],
            switches,
            ..Setup::default()
        };
        let mut boot = Boot::default();
        let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
        shell.enter("Delegate it.");
        first.send(write_here("one")).unwrap();
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
        let screen = shell.screen();
        assert_eq!(screen.last().unwrap(), " Esc to cancel · Tab to amend");
        refuse(&mut shell, &[Key::Esc]);
        // The next request is out before the shell has taken what the sub-agent did before it.
        shell.wait(|shell| record.provider.requests().len() == 3 && shows(shell, "one.txt)"));
        assert_refused(&record, "one", "Escape");
        assert!(shell.conversation.busy());
        let screen = shell.screen().join("\n");
        assert!(!screen.contains("Interrupted"), "{screen}");
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
        let screen = shell.screen().join("\n");
        assert!(screen.contains("Interrupted"), "{screen}");
        assert_eq!(record.provider.requests().len(), 3);
    }
}

/// The view of a sub-agent shows the call that the person refused as one that did not run, not as
/// an interrupted one, and the calls and the reply after it.
#[test]
fn the_view_shows_a_refused_call_that_did_not_run() {
    for (way, keys) in REFUSALS {
        let mut boot = Boot::default();
        let (mut shell, record, [first, second]) = asking_shell(&mut boot);
        first.send(write_here("one")).unwrap();
        refuse(&mut shell, keys);
        shell.wait(|_| record.provider.requests().len() == 4);
        for key in [Key::Down, Key::Down, Key::Enter] {
            shell.key(key);
        }
        second.send(text("CHILD_DONE")).unwrap();
        shell.wait(|shell| shell.screen().iter().any(|row| row.contains("CHILD_DONE")));
        let screen = shell.screen().join("\n");
        assert!(screen.contains("Did not run 1 call"), "{way}: {screen}");
        assert!(!screen.contains("Interrupted"), "{way}: {screen}");
    }
}

/// A sub-agent goes on after /clear, and so do its questions: the person answers them in the new
/// conversation.
#[test]
fn a_question_after_clear_reaches_the_person() {
    let mut boot = Boot::default();
    let (mut shell, record, [first, second]) = asking_shell(&mut boot);
    shell.enter("/clear");
    first.send(write_here("one")).unwrap();
    refuse(&mut shell, &[Key::Esc]);
    shell.wait(|_| record.provider.requests().len() == 4);
    assert_refused(&record, "one", "Escape");
    second.send(write_here("two")).unwrap();
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Char('1'));
    shell.wait(|_| record.file(fixture_path!("ws", "two.txt")).is_some());
}

/// The shell goes away with the question of one sub-agent on the screen and that of another one
/// waiting: neither goes on without the person.
#[test]
fn sub_agents_that_ask_end_with_the_shell() {
    const IDS: [&str; 2] = ["one", "two"];
    let launch = |id: &str| {
        let input = json!({"description": "Write it", "prompt": format!("Write {id}."),
            "subagent_type": "reviewer"});
        tool_call(&format!("agent-{id}"), "Agent", input)
    };
    let mut provider = anthropic().turns(vec![IDS.map(launch).to_vec(), vec![], vec![], vec![]]);
    let asks = IDS.map(|id| provider.hold_prompt(&format!("Write {id}.")));
    let setup = Setup {
        agents: vec![reviewer(None, &["Write"])],
        ..Setup::default()
    };
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
    shell.enter("Delegate it.");
    for (ask, id) in asks.iter().zip(IDS) {
        ask.send(write_here(id)).unwrap();
    }
    shell.wait(|shell| record.provider.requests().len() == 4 && !shell.conversation.busy());
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    drop(shell);
    assert_eq!(record.provider.requests().len(), 4);
    for id in IDS {
        assert!(record
            .file(&format!("{}{MAIN_SEPARATOR}{id}.txt", fixture_path!("ws")))
            .is_none());
    }
}
