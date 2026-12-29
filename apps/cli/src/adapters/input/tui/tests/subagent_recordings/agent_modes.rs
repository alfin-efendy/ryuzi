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
        true => r"D:\p\outside",
        false => r"D:\p\ws",
    }
}

fn path(case: &Value, file: &str) -> String {
    format!(r"{}\{file}", folder(case))
}

/// The reply that calls Write for `file`, whose name without its ending is the call's ID.
fn write(case: &Value, file: &str) -> Vec<Content> {
    let input = json!({"file_path": path(case, file), "content": "TEXT\n"});
    vec![tool_call(file.trim_end_matches(".txt"), "Write", input)]
}

/// The choices the recorded launch `case` showed in its dialog for `file`, if there was one.
fn recorded_choices(case: &Value, file: &str) -> Option<Vec<String>> {
    let title = format!(" Do you want to create {file}?");
    let mut steps = case["steps"].as_array().unwrap().iter();
    let step = steps.find(|step| {
        let mut rows = step["rows"].as_object().unwrap().values();
        rows.any(|row| *row == title)
    })?;
    let choices = step["choices"].as_array().unwrap().iter();
    let folder = |choice: &Value| {
        let choice = choice.as_str().unwrap();
        choice.replace(r"{run}\outside", r"D:\p\outside")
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

/// The key the recorded launch `case` answered its sub-agent's first dialog with. A No ends a
/// sub-agent here unless it plans, with or without a mode of its own (ledger, R14), so one that
/// goes on without planning gets a Yes.
fn first_key(case: &Value) -> Key {
    let refused = case["childWrites"][0] == "refused";
    let ends = refused && case["session"] == "dontAsk" && case["definition"] == "default";
    match case["keys"].as_str().unwrap() {
        _ if ends => Key::Char('1'),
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
    for (id, key) in [("one", Some(first_key(case))), ("two", None)] {
        let recorded = &case["childWrites"][usize::from(id == "two")];
        let outcome = match recorded.as_str().unwrap() {
            // The one refused in the recording that is allowed here ([`first_key`]).
            "refused" if key == Some(Key::Char('1')) => "written",
            outcome => outcome,
        };
        wrote(id, outcome);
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
        .any(|dir| dir == Path::new(r"D:\p\outside"));
    assert_eq!(added, case["outside"] == true, "{name}");
}

/// The dialogs of a sub-agent that runs within its call, for each recorded pair of a Session's
/// mode and its definition's: which choices they give, and that the answers reach the Session.
#[test]
fn a_dialog_within_the_call_gives_the_choices_of_the_session() {
    let recording = recording();
    for case in recording["launches"].as_array().unwrap() {
        let name = case["case"].as_str().unwrap();
        // A sub-agent that does not plan ends at a No here, whatever its definition names.
        if name.starts_with("fg-") && name != "fg-default-none-esc" {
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
        if name.starts_with("bg-") && name != "bg-default-none-esc" {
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
    let note = r"D:\p\ws\note.txt";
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
                let expected = expected.replace(r"{run}\ws", r"D:\p\ws");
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
