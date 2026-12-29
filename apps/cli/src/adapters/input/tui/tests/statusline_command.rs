//! /statusline in the shell: what it sends, and how long the leave it gives to read the home
//! folder holds (fixtures/terminal/statusline-setup-120x40.json).
use super::*;
use crate::domain::action::Outcome;
use crate::domain::statusline;
use serde_json::{json, Value};

const RC: &str = r"D:\p\home\.bashrc";
const NOTE: &str = r"D:\p\home\note.txt";
const SETTINGS: &str = r"D:\p\home\.ryuzi\settings.json";

fn case(name: &str) -> Value {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/terminal/statusline-setup-120x40.json"
    ))
    .unwrap();
    let case = data["cases"][name].clone();
    assert!(case.is_object(), "{name}");
    case
}

/// A home folder with a shell profile, a note and settings beside the workspace.
fn places() -> Places {
    Places {
        working: vec![PathBuf::from(r"D:\p\ws")],
        home: Some(PathBuf::from(r"D:\p\home")),
    }
}

fn files() -> Vec<(PathBuf, Vec<u8>)> {
    [
        (RC, r"PS1='\u@probe \W\$ '"),
        (NOTE, "OTHER"),
        (SETTINGS, r#"{"theme": "auto"}"#),
    ]
    .map(|(path, text)| (path.into(), text.into()))
    .into()
}

fn edit(id: &str) -> Content {
    let input = json!({"file_path": SETTINGS, "old_string": "auto", "new_string": "dark"});
    tool_call(id, "Edit", input)
}

fn begin<'a>(boot: &'a mut Boot, provider: Recording, policy: Policy) -> (Shell<'a>, ToolRecord) {
    tool_shell_with(
        boot,
        provider.shared(),
        policy,
        None,
        places(),
        files(),
        false,
    )
}

fn asks(shell: &Shell) -> bool {
    shell.conversation.panel_at(WIDTH, HEIGHT).is_some()
}

/// Waits until the Turn has ended or a question is open, and says which.
fn settled(shell: &mut Shell) -> bool {
    shell.wait(|shell| asks(shell) || !shell.conversation.busy());
    asks(shell)
}

/// The result of the call `id` in the last request, and whether it is an error.
fn result(record: &ToolRecord, id: &str) -> (String, bool) {
    let requests = record.provider.requests();
    let blocks = requests.last().unwrap().messages.iter();
    let found = blocks.rev().find_map(|message| match message {
        Message::UserBlocks(blocks) => blocks.iter().find_map(|block| match block {
            Content::ToolResult(it) if it.tool_use_id == id => {
                let ran = matches!(it.outcome, Outcome::Ran(None | Some(false)));
                Some((it.content.clone(), !ran))
            }
            _ => None,
        }),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("no result of {id}"))
}

/// default and text: the tags with the trimmed argument, then the setup agent's call as the facts
/// of the recorded instruction, and the line's echo.
#[test]
fn the_command_asks_for_the_setup_agent() {
    for (name, line) in [
        ("default", "/statusline"),
        ("text", "/statusline   use my prompt  "),
    ] {
        let case = case(name);
        let sent = &case["requests"][0]["user"];
        let mut boot = Boot::default();
        let provider = anthropic().turns(vec![text("MAIN_ONE")]);
        let (mut shell, record) = begin(&mut boot, provider, Policy::default());
        shell.enter(line);
        assert!(!settled(&mut shell));
        let requests = record.provider.requests();
        assert_eq!(requests.len(), 1, "{name}");
        let task = match name {
            "default" => statusline::DEFAULT,
            _ => sent[1]["instruction"]["prompt"].as_str().unwrap(),
        };
        let echo = line.split_whitespace().collect::<Vec<_>>().join(" ");
        let Some(Message::ExpandedPrompt {
            line,
            metadata,
            body,
        }) = requests[0].messages.last()
        else {
            panic!("{:?}", requests[0].messages)
        };
        assert_eq!(
            (line, metadata.as_str()),
            (&echo, sent[0].as_str().unwrap())
        );
        assert_eq!(*body, statusline::prompt(task));
        for fact in ["tool", "subagent_type"] {
            assert!(body.contains(sent[1]["instruction"][fact].as_str().unwrap()));
        }
        assert_eq!(
            shell.screen()[6],
            case["steps"][answer(&case)]["rows"]["6"],
            "{name}"
        );
        assert!(!body.contains("Claude"), "{body}");
    }
}

/// The place of the step `setup`, taken as the question of the edit opened.
fn answer(case: &Value) -> usize {
    let steps = case["steps"].as_array().unwrap();
    (steps.iter().position(|step| step["label"] == "setup")).unwrap()
}

/// main-reads: the command's Turn reads the home folder unasked, and its change of the settings
/// asks, also in acceptEdits (accept-edits).
#[test]
fn the_turn_reads_the_home_folder_and_its_edit_of_the_settings_asks() {
    for mode in [permission::Mode::Default, permission::Mode::AcceptEdits] {
        let mut boot = Boot::default();
        let provider = anthropic().turns(vec![
            vec![read_call("r1", NOTE)],
            vec![read_call("r2", SETTINGS)],
            vec![edit("e1")],
            text("MAIN_ONE"),
        ]);
        let mut policy = Policy::default();
        policy.mode = mode;
        let (mut shell, record) = begin(&mut boot, provider, policy);
        shell.enter("/statusline");
        assert!(settled(&mut shell), "{mode:?}");
        assert!(!result(&record, "r1").1 && !result(&record, "r2").1);
        let screen = shell.screen().join("\n");
        assert!(
            screen.contains("Do you want to make this edit to settings.json?"),
            "{screen}"
        );
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
        let kept = record.files.lock().unwrap();
        assert!(kept.contains(&files()[2]), "{kept:?}");
    }
}

/// default, clear and queued-behind-text: the read of the next prompt asks, whether the prompt was
/// typed after the Turn, after /clear or while the Turn ran.
#[test]
fn the_next_prompt_reads_nothing_unasked() {
    let scratch = Scratch::new("statusline-next");
    for way in ["after", "cleared", "waiting"] {
        let mut provider = anthropic().turns(vec![
            vec![read_call("r1", RC)],
            vec![],
            vec![read_call("r2", RC)],
            text("MAIN_TWO"),
        ]);
        let release = provider.hold_prompt("r1");
        let mut boot = Boot::default();
        let (mut shell, record) = begin(&mut boot, provider, Policy::default());
        shell.enter("/statusline");
        shell.wait(|_| record.provider.requests().len() == 2);
        assert!(!result(&record, "r1").1);
        if way == "waiting" {
            shell.enter("Read it.");
        }
        release.send(text("MAIN_ONE")).unwrap();
        if way != "waiting" {
            assert!(!settled(&mut shell), "{way}");
            if way == "cleared" {
                shell.conversation.clear(cleared_journal(&scratch));
            }
            shell.enter("Read it.");
        }
        shell.wait(|shell| record.provider.requests().len() == 3 && asks(shell));
        assert_eq!(record.judgement.lock().unwrap().policy, Policy::default());
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
    }
}

/// esc and fails: a Turn that is stopped or refused leaves nothing to the prompt after it.
#[test]
fn a_stopped_or_failed_turn_leaves_no_leave_to_read() {
    for way in ["stopped", "failed"] {
        let mut provider = anthropic().turns(match way {
            "stopped" => vec![vec![read_call("r1", RC)], vec![], vec![read_call("r2", RC)]],
            _ => vec![vec![read_call("r1", RC)], vec![read_call("r2", RC)]],
        });
        let _held = (way == "stopped").then(|| provider.hold_prompt("r1"));
        if way == "failed" {
            provider.fail_prompt("r1", TurnError::Failed("refused".into()));
        }
        let mut boot = Boot::default();
        let (mut shell, record) = begin(&mut boot, provider, Policy::default());
        shell.enter("/statusline");
        shell.wait(|_| record.provider.requests().len() == 2);
        if way == "stopped" {
            shell.key(Key::Esc);
        }
        assert!(!settled(&mut shell), "{way}");
        shell.enter("Read it.");
        shell.wait(asks);
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
    }
}

/// queued-command: while a Turn runs the command waits, and that Turn gains nothing by it.
#[test]
fn a_waiting_command_gives_the_running_turn_nothing() {
    let mut provider = anthropic().turns(vec![
        vec![],
        text("MAIN_ONE"),
        vec![read_call("r2", RC)],
        text("MAIN_TWO"),
    ]);
    let release = provider.hold_prompt("Say one.");
    let mut boot = Boot::default();
    let (mut shell, record) = begin(&mut boot, provider, Policy::default());
    shell.enter("Say one.");
    shell.wait(|_| record.provider.requests().len() == 1);
    shell.enter("/statusline");
    assert!(shell.screen().iter().any(|row| row == "❯ /statusline"));
    release.send(vec![read_call("r1", RC)]).unwrap();
    shell.wait(asks);
    assert_eq!(record.provider.requests().len(), 1);
    shell.key(Key::Char('1'));
    shell.wait(|shell| record.provider.requests().len() == 4 && !shell.conversation.busy());
    assert!(!result(&record, "r2").1);
}

/// deny-files, ask-files, dontask and plan: the person's rules and the mode outrank the leave.
#[test]
fn rules_and_modes_outrank_the_leave_to_read() {
    use permission::{Kind, Mode};
    let rule = |text| Rule::parse(text).unwrap();
    let run = |policy, calls: Vec<Content>| {
        let mut turns: Vec<_> = calls.into_iter().map(|call| vec![call]).collect();
        turns.push(text("MAIN_ONE"));
        let mut boot = Boot::default();
        let (mut shell, record) = begin(&mut boot, anthropic().turns(turns), policy);
        shell.enter("/statusline");
        let asked = settled(&mut shell);
        if asked {
            shell.key(Key::Esc);
            shell.wait(|shell| !shell.conversation.busy());
        }
        (asked, record)
    };
    let mut denied = Policy::default();
    denied.add(Kind::Deny, rule("Read(~/.bashrc)"), Source::User);
    let (asked, record) = run(denied, vec![read_call("r1", RC), read_call("r2", NOTE)]);
    assert!(!asked && result(&record, "r1").1 && !result(&record, "r2").1);

    let mut asking = Policy::default();
    asking.add(Kind::Ask, rule("Read(~/.bashrc)"), Source::User);
    assert!(run(asking, vec![read_call("r1", RC)]).0);

    for mode in [Mode::DontAsk, Mode::Plan] {
        let mut policy = Policy::default();
        policy.mode = mode;
        let (asked, record) = run(policy, vec![read_call("r1", SETTINGS), edit("e1")]);
        assert!(!result(&record, "r1").1, "{mode:?}");
        // Plan mode asks, dontAsk mode refuses.
        assert_eq!(asked, mode == Mode::Plan);
        assert!(asked || result(&record, "e1").1);
    }
}

/// On another Provider the Turn is the same.
#[test]
fn another_provider_gets_the_same_turn() {
    let mut boot = Boot::default();
    let provider = openai().turns(vec![vec![read_call("r1", RC)], text("MAIN_ONE")]);
    let (mut shell, record) = begin(&mut boot, provider, Policy::default());
    shell.enter("/statusline");
    assert!(!settled(&mut shell));
    assert!(!result(&record, "r1").1);
}
