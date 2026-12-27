//! Fullscreen slash submissions, including the history effects sent to the shell loop.
use super::*;
use crate::adapters::output::catalog::Effort;
use crate::domain::batch;
use serde_json::{json, Value};

pub(super) fn launch<'a>(boot: &'a mut Boot, provider: &Arc<Recording>) -> Shell<'a> {
    let mut chat = chat(std::slice::from_ref(provider));
    chat.login("anthropic").unwrap();
    let effort = Effort::from_settings(&json!({"modelSettings": {
        "anthropic::anthropic-default": {
            "effortLevels": ["low", "medium", "high", "xhigh", "max"],
            "defaultEffort": "medium"
        }
    }}));
    let mut shell = shell(boot, talk(chat).0.with_effort(effort));
    let mut drawing = Drawing {
        screen: Screen::Fullscreen(Box::new(Terminal::new(TestBackend::new(120, 40)).unwrap())),
        message: None,
        shown: None,
        printed: 0,
    };
    shell.draw(&mut drawing).unwrap();
    shell
}

pub(super) fn update(expected: &mut [String], rows: &Value) {
    let width = if expected.len() == 24 { 80 } else { WIDTH };
    for (number, line) in rows.as_object().unwrap() {
        if number == "rowRange" {
            continue;
        }
        expected[number.parse::<usize>().unwrap()] = match line.as_str().unwrap() {
            "{logo} {productName} v{version}" => {
                format!("{} Ryuzi v{}", view::LOGO[0], view::VERSION)
            }
            "{logo} {activeModelLabel} · {billingLabel}" => {
                model_row("anthropic-default · API Usage Billing")
            }
            "{logo} {workspace}" => format!("{} ~\\workspace", view::LOGO[2]),
            "{effort}" | "{effortRow}" => format!("{:>118}", "◐ medium · /effort"),
            "{ruleFullWidth}" => "─".repeat(width),
            "{emptyDraft}" | "❯" => "❯\u{a0}".into(),
            "  ⏵⏵ auto mode on (shift+tab to cycle)" | "{startFooter}" => DEFAULT_FOOTER.into(),
            "✻ {verb} for {seconds} · done {clock}" => "✻ Worked for 0s · done 1:05 PM".into(),
            "{draftFooter}" => "  ⏸ manual mode on".into(),
            "{refusal}" | "{unknownRefusal}" => "∷ Unknown command: /nosuch".into(),
            "{upgradeRefusal}" => "∷ /upgrade is not available in Ryuzi.".into(),
            text if text.starts_with("    /") || text.starts_with("  ❯ /") => {
                let label: String = text.chars().take(32).collect();
                let description: String = text.chars().skip(32).collect();
                let description = if label.trim() == "/model" {
                    "Choose a Model, its effort or a Combo".into()
                } else {
                    description.replace("{productName}", "Ryuzi")
                };
                format!("{:23}{description}", label.trim_end())
            }
            text => text.into(),
        };
    }
}

fn check(shell: &Shell, expected: &[String], cursor: &Value, label: &str) {
    for (row, actual) in shell.screen().iter().enumerate() {
        assert_eq!(actual, &expected[row], "{label} row {row}");
    }
    assert_eq!(
        shell.inverse(),
        [(
            cursor["row"].as_u64().unwrap() as usize,
            cursor["column"].as_u64().unwrap() as usize
        )],
        "{label}"
    );
}

#[test]
fn notice_exact_wrap_120x40() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/notice-exact-wrap-120x40.json"
    ))
    .unwrap();
    let mut history = Vec::new();
    for run in data["launches"].as_array().unwrap() {
        let mut boot = Boot::default();
        let provider = anthropic().shared();
        let mut shell = launch(&mut boot, &provider);
        let mut expected = vec![String::new(); HEIGHT];
        update(&mut expected, &run["startRows"]);
        expected[1..4].clone_from_slice(&shell.screen()[1..4]);
        check(&shell, &expected, &run["startDrawnCursor"], "start");
        let step = &run["steps"][0];
        let line = step["input"]["text"].as_str().unwrap();
        press(&mut shell, &step["input"], &mut history);
        update(&mut expected, &step["rowsChanged"]);
        let label = step["label"].as_str().unwrap();
        check(&shell, &expected, &step["drawnCursor"], label);
        let args = line.strip_prefix("/nosuch ").unwrap();
        assert_eq!(
            shell.transcript,
            [
                Entry::Notice("Unknown command: /nosuch".into()),
                Entry::Notice(format!("Args from unknown skill: {args}"))
            ]
        );
        assert!(shell.key(Key::CtrlC).is_empty());
        assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
        assert_eq!(
            shell.exit(WIDTH).code,
            run["exitStatus"].as_u64().unwrap() as u8
        );
        assert!(provider.requests().is_empty());
    }
    assert_eq!(json!(history), data["launches"][1]["historyAfterLaunch"]);
}

fn press(shell: &mut Shell, input: &Value, history: &mut Vec<String>) {
    for effect in mention_recordings::input(shell, input, WIDTH, HEIGHT) {
        let Effect::History(draft) = effect else {
            panic!("unexpected effect {effect:?}");
        };
        history.push(draft.text());
    }
    if shell.conversation.busy() {
        shell.conversation.freeze_turn_clock();
        shell.wait(|s| !s.conversation.busy());
    }
    shell
        .composer
        .idle_until(Instant::now() + Duration::from_secs(2));
}

// Descriptions start at 23. The two rows of /clear fit on one line and
// the /he window has room for /tasks and the bundled /debug skill.
fn menu_rows(rows: &mut [String], step: &Value) {
    let draft = step["draft"].as_str().unwrap();
    rows[39] = if draft.is_empty() {
        DEFAULT_FOOTER
    } else {
        "  ⏸ manual mode on"
    }
    .into();
    match draft {
        "/de_p" | "/-x" => {
            rows[34].clear();
            rows[35] = format!("  No commands match \"{draft}\"");
        }
        "/a:b" => rows[33..35].fill(String::new()),
        "/1" => {
            rows[35] = std::mem::take(&mut rows[34]);
        }
        "/he" if step["selected"] == "/help" => {
            rows[33] = rows[35].clone();
            rows[34] = format!(
                "    {:19}View and manage this session's background work",
                "/tasks"
            );
            rows[35] = format!(
                "    {:19}Turn on debug logging and investigate problems",
                "/debug"
            );
        }
        "/clera" if rows[34].trim_start().starts_with("/clear") => {
            rows[35] = format!("{} {}", rows[34], rows[35].trim());
            rows[34].clear();
        }
        _ => {}
    }
}

#[test]
fn slash_near_miss_and_history_120x40() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/slash-near-miss-and-history-120x40.json"
    ))
    .unwrap();
    replay_lists(&data);
}

#[test]
fn transcript_under_open_list_120x40() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/transcript-under-open-list-120x40.json"
    ))
    .unwrap();
    replay_lists(&data);
}

#[test]
fn scrolled_transcript_top_row_120x40() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/scrolled-transcript-top-row-120x40.json"
    ))
    .unwrap();
    replay_lists(&data);
}

fn replay_lists(data: &Value) {
    let mut history = Vec::new();
    for run in data["launches"].as_array().unwrap() {
        let mut boot = Boot::default();
        let provider = anthropic().replying(&["ok"]).shared();
        let mut shell = launch(&mut boot, &provider);
        shell.composer = Composer::new(
            Catalog::new(Vec::new(), Vec::new(), false),
            Some(Box::new(mention_recordings::Workspace)),
        );
        let mut expected = vec![String::new(); HEIGHT];
        update(&mut expected, &run["startRows"]);
        check(&shell, &expected, &run["startDrawnCursor"], "start");
        for step in run["steps"].as_array().unwrap() {
            let label = step["label"].as_str().unwrap();
            press(&mut shell, &step["input"], &mut history);
            update(&mut expected, &step["rowsChanged"]);
            menu_rows(&mut expected, step);
            check(&shell, &expected, &step["drawnCursor"], label);
        }
        assert_eq!(json!(history), run["historyAfterLaunch"]);
        let requests = provider.requests();
        let mock = run["mockRequests"].as_array().unwrap();
        assert_eq!(requests.len(), mock.len());
        for (actual, expected) in requests.iter().zip(mock) {
            assert_eq!(
                actual.messages,
                [user(
                    expected["messages"][0]["content"][1].as_str().unwrap()
                )]
            );
        }
        assert_eq!(
            shell.exit(WIDTH).code,
            run["exitStatus"].as_u64().unwrap() as u8
        );
    }
}

#[test]
fn slash_args_masking_and_history_120x40() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/discovery/slash-args-masking-and-history-120x40.json"
    ))
    .unwrap();
    // The fixture splits every synthetic sample into two quoted parts.
    let mut launches = data["launches"]
        .to_string()
        .replace("{bearerReplacement}", "Bearer <token>");
    for definition in data["normalizations"].as_array().unwrap() {
        let definition = definition.as_str().unwrap();
        if definition.starts_with("{fake") {
            let (name, parts) = definition.split_once(" = ").unwrap();
            let (first, last) = parts
                .strip_prefix('\'')
                .unwrap()
                .strip_suffix("'.")
                .unwrap()
                .split_once("' + '")
                .unwrap();
            launches = launches.replace(name, &format!("{first}{last}"));
        }
    }
    for run in serde_json::from_str::<Vec<Value>>(&launches).unwrap() {
        let mut boot = Boot::default();
        let provider = anthropic().shared();
        let mut shell = launch(&mut boot, &provider);
        let label = run["name"].as_str().unwrap();
        let mut expected = vec![String::new(); HEIGHT];
        update(&mut expected, &run["startRows"]);
        check(&shell, &expected, &run["startDrawnCursor"], label);
        let mut history = Vec::new();
        for step in run["steps"].as_array().unwrap() {
            press(&mut shell, &step["input"], &mut history);
            update(&mut expected, &step["rowsChanged"]);
            check(&shell, &expected, &step["drawnCursor"], label);
        }
        let notices =
            [6, 8].map(|row| Entry::Notice(expected[row].strip_prefix("∷ ").unwrap().into()));
        assert_eq!(shell.transcript, notices, "{label}");
        let saved = (!history.is_empty()).then_some(history);
        assert_eq!(json!(saved), run["historyAfterLaunch"], "{label}");
        assert!(shell.key(Key::CtrlC).is_empty());
        assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
        assert_eq!(shell.exit(WIDTH).code, 0);
        assert!(provider.requests().is_empty());
    }
}

pub(super) fn batch_recording(case: &str) -> Value {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/batch-command-120x40.json"
    ))
    .unwrap();
    let case = data["cases"][case].clone();
    assert!(case.is_object());
    case
}

/// A folder as `case` had it: a git repository, or one in none.
fn batch_folder(name: &str, case: &Value) -> Scratch {
    let folder = Scratch::new(&format!("batch-{name}"));
    if case["repository"] == true {
        std::fs::create_dir_all(folder.0.join(".git")).unwrap();
    }
    folder
}

/// The transcript and the composer of `step`, whose header and start-up rows are Ryuzi's own.
fn batch_rows(shell: &Shell, step: &Value) {
    let mut expected = vec![String::new(); HEIGHT];
    update(&mut expected, &step["rows"]);
    let screen = shell.screen();
    for row in (5..35).chain(36..39) {
        // The running Turn's row moves.
        if expected[row] != "{spinner}" {
            assert_eq!(screen[row], expected[row], "{} row {row}", step["label"]);
        }
    }
}

/// The message of a `/batch` the case sent with `tags`: them, and what print mode sends for it.
fn batch_message(message: &Message, tags: &Value, expansion: &str) {
    let tags = tags.as_str().unwrap();
    let line = match batch_args(tags) {
        "" => "/batch".to_owned(),
        args => format!("/batch {args}"),
    };
    assert_eq!(
        message,
        &Message::ExpandedPrompt {
            line,
            metadata: tags.into(),
            body: expansion.into(),
        }
    );
}

/// The arguments the command tags `tags` name.
fn batch_args(tags: &str) -> &str {
    let args = tags.split_once("<command-args>").map(|(_, args)| args);
    args.map_or("", |args| args.split_once("</command-args>").unwrap().0)
}

/// Submits the `/batch` of a recorded case: the line, the rows after the reply and the one
/// request, whose text `expansion` makes of its arguments.
fn submit_batch(name: &str, expansion: impl Fn(&str) -> String) {
    let case = batch_recording(name);
    let folder = batch_folder(name, &case);
    let places = Places {
        working: vec![folder.0.clone()],
        home: None,
    };
    let mut boot = Boot::default();
    let turns = vec![text(case["replies"][0].as_str().unwrap())];
    let (mut shell, record) =
        tool_shell_in(&mut boot, turns, Policy::default(), None, places, vec![]);
    let steps = case["launches"][0]["steps"].as_array().unwrap();
    for step in &steps[1..] {
        for input in step["input"].as_array().unwrap() {
            press(&mut shell, input, &mut Vec::new());
        }
        batch_rows(&shell, step);
        if step["label"] == "batch" {
            break;
        }
    }
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 1);
    let tags = &case["requests"][0]["promptBlocks"][0];
    let expansion = expansion(batch_args(tags.as_str().unwrap()));
    batch_message(requests[0].messages.last().unwrap(), tags, &expansion);
}

/// batch-command-120x40.json, git: in a repository the shell sends the expansion of print mode.
#[test]
fn batch_in_a_repository_sends_the_expansion() {
    submit_batch("git", batch::prompt);
}

/// batch-command-120x40.json, paste: the Model gets the pasted text, not its placeholder.
#[test]
fn batch_sends_the_pasted_instruction() {
    submit_batch("paste", batch::prompt);
}

/// batch-command-120x40.json, usage: without an instruction nothing is refused on the screen;
/// the Model is told to ask for one.
#[test]
fn batch_without_an_instruction_sends_the_usage() {
    submit_batch("usage", |_| batch::USAGE.into());
}

/// batch-command-120x40.json, menu-enter: Enter on the menu's row submits the command.
#[test]
fn batch_chosen_in_the_menu_is_submitted() {
    submit_batch("menu-enter", |_| batch::USAGE.into());
}

/// batch-command-120x40.json, nogit: outside a repository the Model is told that no worktree can
/// be made there.
#[test]
fn batch_outside_a_repository_sends_the_refusal() {
    submit_batch("nogit", |_| batch::NO_WORKTREES.into());
}

/// Types what a case typed while the reply to "First." is held, then hands `then` the shell, the
/// case, its requests and the reply's release.
fn while_first_runs(
    name: &str,
    then: impl FnOnce(&mut Shell, &Value, &Recording, Sender<Vec<Content>>),
) {
    let case = batch_recording(name);
    let folder = batch_folder(name, &case);
    let places = Places {
        working: vec![folder.0.clone()],
        home: None,
    };
    let replies = [0, 1].map(|n| text(case["replies"][n].as_str().unwrap()));
    let mut provider = anthropic().turns(replies.to_vec());
    let first = provider.hold_prompt("First.");
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        places,
        vec![],
        false,
    );
    let step = &case["launches"][0]["steps"][1];
    for input in step["input"].as_array().unwrap() {
        match input["keys"][0].as_str() {
            Some("Ctrl+X") => _ = shell.key(Key::SendNow),
            _ => _ = mention_recordings::input(&mut shell, input, WIDTH, HEIGHT),
        }
        shell.wait(|shell| !shell.conversation.busy() || !record.provider.requests().is_empty());
    }
    then(&mut shell, &case, &record.provider, first);
}

/// The rows `rows` of `step`, whose Turns took no time here.
fn batch_replies(shell: &Shell, step: &Value, rows: &[usize]) {
    let screen = shell.screen();
    for row in rows {
        let expected = step["rows"][row.to_string()].as_str().unwrap();
        assert_eq!(screen[*row], expected.replace("Claude", "Ryuzi"), "{row}");
    }
}

/// batch-command-120x40.json, busy: during a Turn the line waits in the queue and is sent after
/// it.
#[test]
fn batch_waits_for_the_running_turn() {
    while_first_runs("busy", |shell, case, provider, first| {
        let steps = &case["launches"][0]["steps"];
        batch_rows(shell, &steps[1]);
        first.send(text("FIRST-DONE")).unwrap();
        shell.wait(|shell| provider.requests().len() == 2 && !shell.conversation.busy());
        batch_replies(shell, &steps[2], &[6, 8, 12, 14]);
        batch_message(
            provider.requests()[1].messages.last().unwrap(),
            &case["requests"][1]["promptBlocks"][0],
            &batch::prompt("migrate from react to vue"),
        );
    });
}

/// batch-command-120x40.json, busy-up and busy-up-both: Up takes a waiting line back into the
/// draft, with the prompt after it, and nothing of them is sent.
#[test]
fn up_takes_a_waiting_batch_back() {
    for name in ["busy-up", "busy-up-both"] {
        while_first_runs(name, |shell, case, provider, first| {
            let mut up = case["launches"][0]["steps"][1].clone();
            // Lines taken back bring no hint of the external editor, prompts neither (F02).
            up["rows"]
                .as_object_mut()
                .unwrap()
                .retain(|_, row| !row.as_str().unwrap().contains("ctrl+g to edit"));
            batch_rows(shell, &up);
            first.send(text("FIRST-DONE")).unwrap();
            shell.wait(|shell| !shell.conversation.busy());
            shell.tick(Instant::now());
            assert!(!shell.conversation.busy());
            assert_eq!(provider.requests().len(), 1, "{name}");
        });
    }
}

/// batch-command-120x40.json, busy-send and busy-esc: the chord the waiting line's row names, and
/// Escape, end the Turn and send the line at once.
#[test]
fn a_waiting_batch_is_sent_at_once() {
    for (name, rows) in [
        ("busy-send", &[6, 8, 10][..]),
        ("busy-esc", &[6, 8, 10, 12]),
    ] {
        while_first_runs(name, |shell, case, provider, _first| {
            shell.wait(|shell| provider.requests().len() == 2 && !shell.conversation.busy());
            batch_replies(shell, &case["launches"][0]["steps"][1], rows);
            assert!(shell.composer.draft().is_empty(), "{name}");
            let messages = &provider.requests()[1].messages;
            let mut blocks = case["requests"][1]["promptBlocks"].clone();
            if name == "busy-esc" {
                // As at every Escape, no line break ends the prompt before the marker (F02).
                blocks[0] = json!("First.");
            }
            let blocks = blocks.as_array().unwrap();
            let (sent, before) = messages.split_last().unwrap();
            let before: Vec<String> = (before.iter())
                .flat_map(|message| match message {
                    Message::User(text) => vec![text.clone()],
                    Message::UserBlocks(blocks) => (blocks.iter())
                        .map(|block| match block {
                            Content::Text(text) => text.clone(),
                            block => panic!("{block:?}"),
                        })
                        .collect(),
                    message => panic!("{message:?}"),
                })
                .collect();
            assert_eq!(json!(before), json!(blocks[..blocks.len() - 2]), "{name}");
            batch_message(
                sent,
                &blocks[blocks.len() - 2],
                &batch::prompt("migrate from react to vue"),
            );
        });
    }
}
