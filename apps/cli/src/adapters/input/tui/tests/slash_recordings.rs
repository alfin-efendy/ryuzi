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

/// The message of a `/batch` the case sent: the recorded tags, and what print mode sends for it.
fn batch_message(message: &Message, line: &str, tags: &Value, expansion: &str) {
    assert_eq!(
        message,
        &Message::ExpandedPrompt {
            line: line.into(),
            metadata: tags.as_str().unwrap().into(),
            body: expansion.into(),
        }
    );
}

/// Submits the `/batch` of a recorded case: the line, the rows after the reply and the one
/// request, whose text is `expansion`.
fn submit_batch(name: &str, expansion: &str) {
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
    let mut line = "";
    for step in &steps[1..] {
        for input in step["input"].as_array().unwrap() {
            line = input["text"].as_str().unwrap_or(line);
            press(&mut shell, input, &mut Vec::new());
        }
        batch_rows(&shell, step);
        if step["label"] == "batch" {
            break;
        }
    }
    // Enter on the menu's row submits the name in full.
    let line = if line == "/bat" { "/batch" } else { line };
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 1);
    batch_message(
        requests[0].messages.last().unwrap(),
        line,
        &case["requests"][0]["promptBlocks"][0],
        expansion,
    );
}

/// batch-command-120x40.json, git: in a repository the shell sends the expansion of print mode.
#[test]
fn batch_in_a_repository_sends_the_expansion() {
    submit_batch("git", &batch::prompt("migrate from react to vue"));
}

/// batch-command-120x40.json, usage: without an instruction nothing is refused on the screen;
/// the Model is told to ask for one.
#[test]
fn batch_without_an_instruction_sends_the_usage() {
    submit_batch("usage", batch::USAGE);
}

/// batch-command-120x40.json, menu-enter: Enter on the menu's row submits the command.
#[test]
fn batch_chosen_in_the_menu_is_submitted() {
    submit_batch("menu-enter", batch::USAGE);
}

/// batch-command-120x40.json, nogit: outside a repository the Model is told that no worktree can
/// be made there.
#[test]
fn batch_outside_a_repository_sends_the_refusal() {
    submit_batch("nogit", batch::NO_WORKTREES);
}

/// batch-command-120x40.json, busy: during a Turn the line waits in the queue and is sent after
/// it.
#[test]
fn batch_waits_for_the_running_turn() {
    let case = batch_recording("busy");
    let folder = batch_folder("busy", &case);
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
    let line = "/batch migrate from react to vue";
    shell.enter("First.");
    shell.wait(|_| record.provider.requests().len() == 1);
    shell.enter(line);
    let steps = &case["launches"][0]["steps"];
    batch_rows(&shell, &steps[1]);
    first.send(replies[0].clone()).unwrap();
    shell.wait(|shell| record.provider.requests().len() == 2 && !shell.conversation.busy());
    let rows = steps[2]["rows"].as_object().unwrap();
    let screen = shell.screen();
    for row in ["6", "8", "12", "14"] {
        assert_eq!(screen[row.parse::<usize>().unwrap()], rows[row], "{row}");
    }
    let requests = record.provider.requests();
    batch_message(
        requests[1].messages.last().unwrap(),
        line,
        &case["requests"][1]["promptBlocks"][0],
        &batch::prompt("migrate from react to vue"),
    );
}
