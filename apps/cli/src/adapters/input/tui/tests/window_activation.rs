//! The click that brings the window to the front (f02-terminal-interaction R22 and R65;
//! tests/fixtures/terminal/window-activation-clicks-120x40.json). Each case replays its recorded
//! writes at their recorded times over one parser, as the reader takes them, and compares what
//! follows each gesture with the recorded screen.
use serde_json::Value;

use super::super::conversation::PromptFrame;
use super::option_clicks::{publish, row_of};
use super::*;

const RECORDING: &str = include_str!(
    "../../../../../../../tests/fixtures/terminal/window-activation-clicks-120x40.json"
);

/// What the replies case `reply` prints and says.
const COMMAND: &str = r"printf 'one\ntwo\nthree\nfour\n'";
const REPLY: &str = "Alpha bravo charlie delta see https://example.invalid/docs now.\n\nREPLY-END";

/// The URLs the stand-in browser was given.
type Opened = Arc<Mutex<Vec<String>>>;

/// A shell at the screen `case` recorded before its gestures, and the time its frame was
/// published.
fn set_up<'a>(boot: &'a mut Boot, case: &Value) -> (Shell<'a>, Option<ToolRecord>, Instant) {
    let shown = Instant::now();
    let replies = case["replies"].as_str().unwrap();
    let (turns, prompt) = match replies {
        "permission" => {
            let call = bash_call("c1", "mkdir m1", "Create directory m1");
            (vec![vec![call], text("Done.")], "Go.")
        }
        "question" => {
            let question = serde_json::json!({"question": "Which color?", "header": "Color",
                "multiSelect": false,
                "options": [{"label": "Red", "description": "The warm one"},
                            {"label": "Blue", "description": "The cold one"}]});
            let input = serde_json::json!({ "questions": [question] });
            let call = tool_call("q", "AskUserQuestion", input);
            (vec![vec![call], text("Noted.")], "Go.")
        }
        "reply" => {
            let call = bash_call("c1", COMMAND, "Print four lines");
            (vec![vec![call], text(REPLY)], "Go.")
        }
        "theme" => {
            let (conversation, _) = talk(chat(&[anthropic().shared()]));
            let mut shell = shell(boot, conversation);
            shell.enter("/theme");
            shell.screen();
            shell.conversation.prompt_frame(PromptFrame::Visible);
            shell.conversation.drawn_at(1, shown);
            return (shell, None, shown);
        }
        other => panic!("{other}"),
    };
    let launch = permission::Launch {
        allow: if replies == "reply" {
            vec![Rule::parse("Bash").unwrap()]
        } else {
            Vec::new()
        },
        ..permission::Launch::default()
    };
    let provider = anthropic().turns(turns).shared();
    let policy = Policy::new(&launch, &[], true);
    // A question is asked of an interactive shell, a permission as print mode's tools ask it.
    let interactive = replies != "permission";
    let (mut shell, record) = tool_shell_with(
        boot,
        provider,
        policy,
        None,
        read_places(),
        Vec::new(),
        interactive,
    );
    if replies == "reply" {
        put_file(
            &record.files,
            Path::new(COMMAND),
            b"one\ntwo\nthree\nfour\n",
        );
        shell.prompt(prompt);
    } else {
        shell.enter(prompt);
        publish(&mut shell, shown);
    }
    (shell, Some(record), shown)
}

/// The row of `screen` that holds what the recorded screen `recorded` has at `row`: Ryuzi's
/// dialogs are not as tall as the comparator's.
fn row_here(screen: &[String], recorded: &Value, row: usize) -> usize {
    let text = recorded["rows"][row.to_string()].as_str().unwrap().trim();
    (0..screen.len())
        .filter(|&y| screen[y].trim() == text)
        .min_by_key(|&y| y.abs_diff(row))
        .unwrap_or_else(|| panic!("no row {text:?} in {screen:#?}"))
}

/// The write `data` with each mouse report's row moved to where this screen holds its row's text,
/// and the recorded key records of `x` as the character the console host reads from them.
fn on_screen(shell: &Shell, recorded: &Value, data: &str) -> String {
    let data = data.replace("\x1b[88;45;120;1;0;1_\x1b[88;45;120;0;0;1_", "x");
    let report = regex::Regex::new(r"\x1b\[<(\d+);(\d+);(\d+)([Mm])").unwrap();
    let screen = shell.screen();
    let moved = report.replace_all(&data, |found: &regex::Captures| {
        let row = found[3].parse::<usize>().unwrap() - 1;
        let row = row_here(&screen, recorded, row) + 1;
        format!("\x1b[<{};{};{row}{}", &found[1], &found[2], &found[4])
    });
    moved.into_owned()
}

/// Whether the shell shows what the recorded screen `after` shows: the prompt or dialog still
/// open or answered, a result opened or not, and the cells drawn in inverse video.
fn check(shell: &Shell, replies: &str, before: &[String], after: &Value, at: &str) {
    let recorded = |part: &str| {
        let rows = after["rows"].as_object().unwrap();
        rows.values()
            .any(|row| row.as_str().unwrap().contains(part))
    };
    let screen = shell.screen();
    match replies {
        "permission" | "question" => {
            let open = recorded("Esc to cancel");
            assert_eq!(shell.conversation.modal(), open, "{at}: {screen:#?}");
        }
        "theme" => assert_eq!(screen, before, "{at}"),
        _ => {
            let opened = screen.iter().any(|row| row.starts_with("● Bash("));
            assert_eq!(opened, recorded("● Bash("), "{at}: {screen:#?}");
            let mut inverse = Vec::new();
            for cells in after["inverse"].as_array().unwrap() {
                let number = |index: usize| cells[index].as_u64().unwrap() as usize;
                let row = row_here(&screen, after, number(0));
                inverse.extend((number(1)..number(2)).map(|column| (row, column)));
            }
            assert_eq!(shell.inverse(), inverse, "{at}: {screen:#?}");
        }
    }
}

fn replay(name: &str) {
    let recording: Value = serde_json::from_str(RECORDING).unwrap();
    let screens = &recording["screens"];
    let case = &recording["cases"][name];
    let replies = case["replies"].as_str().unwrap();
    let mut boot = Boot::default();
    let (mut shell, record, shown) = set_up(&mut boot, case);
    let opened = Opened::default();
    let log = opened.clone();
    shell.links.open = Box::new(move |url| log.lock().unwrap().push(url.to_owned()));
    // The test may itself run in VS Code's terminal.
    shell.links.vscode = false;
    // The stray cases click as soon as the prompt shows; the others once the screen is still.
    let (before, mut now) = match case["before"].as_str() {
        Some(before) => (before, shown + Duration::from_secs(1)),
        None => ("s0", shown),
    };
    let before = &screens[before];
    // A draft typed before the gestures, as the recorded screen holds it.
    let draft = before["rows"]["37"]
        .as_str()
        .and_then(|row| row.strip_prefix("❯\u{a0}"));
    if let Some(draft) = draft.filter(|_| replies == "reply") {
        for c in draft.chars() {
            shell.key(Key::Char(c));
        }
    }
    let drawn = shell.screen();
    let mut parser = keys::Parser::default();
    let mut copied = Vec::new();
    for gesture in case["gestures"].as_array().unwrap() {
        for write in gesture["writes"].as_array().unwrap() {
            now += Duration::from_millis(write["afterMs"].as_u64().unwrap());
            let data = on_screen(&shell, before, write["data"].as_str().unwrap());
            for input in parser.push_at(&data, now) {
                // A release after a selection would write this machine's clipboard.
                shell.selection.copy_on_select = Some(false);
                shell.input(input, now, WIDTH, HEIGHT);
            }
        }
        shell.tick(now + Duration::from_secs(2));
        shell.expire_results(now + Duration::from_secs(2));
        let label = gesture["label"].as_str().unwrap();
        let after = &screens[gesture["after"].as_str().unwrap()];
        check(&shell, replies, &drawn, after, &format!("{name}: {label}"));
        if shell.selection.shown() {
            copied.push(shell.selected_text());
        }
    }
    let recorded = |key: &str| {
        let items = case[key].as_array().unwrap();
        items
            .iter()
            .map(|item| item.as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(*opened.lock().unwrap(), recorded("opened"), "{name}");
    assert_eq!(copied, recorded("copied"), "{name}");
    let Some(record) = record else {
        return;
    };
    let answered = !case["toolResults"].as_array().unwrap().is_empty();
    if answered {
        finish_turn(&mut shell);
    }
    let requests = record.provider.requests();
    let expected = case["mainRequests"].as_u64().unwrap() as usize;
    assert_eq!(requests.len(), expected, "{name}");
    if replies == "permission" {
        let ran: &[&str] = if answered { &["mkdir m1"] } else { &[] };
        assert_eq!(record.ran(), ran, "{name}");
    }
    if replies == "question" {
        let answer = requests[1].messages.last();
        assert!(
            matches!(answer, Some(Message::UserBlocks(blocks)) if matches!(
                &blocks[0],
                Content::ToolResult(result) if result.content.contains(r#""Which color?"="Red""#)
            )),
            "{name}: {answer:?}"
        );
    }
}

/// The cases perm_early, perm_second, blurred_press, focus_only, question_early and theme_early.
#[test]
fn a_click_that_brought_the_window_forward_chooses_no_option() {
    for name in [
        "perm_early",
        "perm_second",
        "blurred_press",
        "focus_only",
        "question_early",
        "theme_early",
    ] {
        replay(name);
    }
}

#[test]
fn a_click_after_the_activation_chooses_the_option() {
    for name in ["perm_late", "key_between", "focus_after_key"] {
        replay(name);
    }
}

#[test]
fn a_click_that_a_prompt_ignored_counts_for_no_double_click() {
    replay("stray_once");
    replay("stray_twice");
}

/// A click read before the prompt's frame answers nothing either, and it too counts for no double
/// click (chunk-jejvrp4j.js `dispatchMouseClick`, "stray").
#[test]
fn a_click_read_before_the_prompts_frame_counts_for_no_double_click() {
    let mut boot = Boot::default();
    let case = serde_json::json!({ "replies": "permission" });
    let (mut shell, record, shown) = set_up(&mut boot, &case);
    let row = row_of(&shell, "1. Yes") + 1;
    let click = format!("\x1b[<0;8;{row}M\x1b[<0;8;{row}m");
    for (before_prompt, after) in [(Some(0), 0), (None, 400)] {
        let now = shown + Duration::from_millis(after);
        for input in keys::Parser::default().push_at(&click, now) {
            assert!(shell.conversation.modal(), "answered by the first click");
            // A release after a selection would write this machine's clipboard.
            shell.selection.copy_on_select = Some(false);
            shell.read_input(before_prompt, input, now, WIDTH, HEIGHT);
        }
        assert!(!shell.selection.shown(), "{after} ms: a word is selected");
    }
    assert!(!shell.conversation.modal());
    finish_turn(&mut shell);
    assert_eq!(record.unwrap().ran(), ["mkdir m1"]);
}

#[test]
fn a_click_that_brought_the_window_forward_opens_no_link_and_counts_for_no_double_click() {
    for name in ["url_early", "url_control", "double_early"] {
        replay(name);
    }
}

#[test]
fn a_press_that_brought_the_window_forward_still_opens_a_result_moves_the_cursor_and_drags() {
    for name in ["result_early", "draft_early", "drag_early"] {
        replay(name);
    }
}
