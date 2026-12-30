//! Waiting prompts in a running Turn, on a 120x40 pseudo console.
#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    checkpoint, exit_by_ctrl_c_twice, fixture_rows, keys, observe_text, post, quick, row, sleep,
    text, tree, wait_for, wait_for_inverse, wait_for_single_click, wait_gone, Probe, PRODUCT,
    VERSION,
};
use std::fs;
use std::thread;
use std::time::{Duration, Instant};

macro_rules! replays {
    ($($name:ident => $case:literal,)+) => {$(
        #[test]
        #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
        fn $name() {
            replay($case);
        }
    )+};
}

replays! {
    waiting_q_tool_one => "q-tool-one",
    waiting_q_tool_two => "q-tool-two",
    waiting_s_three_and_reopen => "s-three",
    waiting_s_question => "s-question",
    waiting_q_text_only => "q-text-only",
    waiting_q_after_result => "q-after-result",
    waiting_keys_q_escape => "q-escape",
    waiting_keys_s_esc_two => "s-esc-two",
    waiting_keys_s_question_esc => "s-question-esc",
    waiting_keys_q_up => "q-up",
    waiting_keys_s_up_two => "s-up-two",
    waiting_keys_s_send_now_idle => "s-send-now-idle",
    waiting_keys_q_slash => "q-slash",
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn waiting_keys_s_send_now() {
    // Keep the measured pre-reply rows. Repeat the chord with the tool itself
    // held so the replacement must answer a recorded call.
    replay("s-send-now");
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let path = root.join("held.sse");
    let script = tool_use_script(
        "msg_held",
        "held_wait",
        "Bash",
        r#"{"command":"sleep 15","description":"Wait for the chord"}"#,
    );
    fs::write(&path, script).unwrap();
    let mock = MockProvider::start_with(
        &root,
        &["--queue-events", path.to_str().unwrap(), "--reply", "DONE"],
    );
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Wait."),
        quick(keys("send", &["Enter"])),
        quick(wait_for("running", "$ sleep 15")),
        quick(text("waiting", "second prompt")),
        quick(keys("queue", &["Enter"])),
        quick(wait_for("held", "Queued")),
        quick(keys("chord", &["Ctrl+X", "Ctrl+S"])),
        wait_for("done", "● DONE"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default", "--allowedTools", "Bash"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    let requests: Vec<_> = mock
        .finish_log()
        .iter()
        .filter(|r| r["type"].str() == "request")
        .map(|r| Json::parse(r["bodyUtf8"].str()))
        .collect();
    assert_eq!(requests.len(), 2);
    let messages = &requests[1]["messages"];
    check_pairs(messages);
    let blocks = messages.array().last().unwrap()["content"].array();
    assert_eq!(blocks[0]["tool_use_id"].str(), "held_wait");
    assert!(blocks[0]["is_error"].bool());
    assert_eq!(blocks[1]["text"].str(), "second prompt");
}

/// A question that comes while a word is typed waits in a row above the composer, takes none of
/// its characters, and shows once the typing stops
/// (fixtures/authorization/question-while-typing-120x40.json, typing-3s).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn waiting_for_the_draft() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let path = root.join("write.sse");
    let input = r#"{"file_path":"race.txt","content":"RACE_FILE\n"}"#;
    fs::write(&path, tool_use_script("msg_w", "w", "Write", input)).unwrap();
    let mock = MockProvider::start_with(&root, &["--queue-events", path.to_str().unwrap()]);
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Write."),
        quick(keys("send", &["Enter"])),
    ];
    // Digits that answer a question: 3 s of them.
    for i in 0..15 {
        steps.push(quick(text(&format!("digit-{i}"), "1")));
        steps.push(quick(sleep(&format!("gap-{i}"), 200)));
    }
    steps.extend([
        quick(wait_for("waiting", "Waiting for permission…")),
        wait_for("question", "Do you want to create race.txt?"),
        keys("refuse", &["Escape"]),
        wait_for("refused", "Rejected write to race.txt"),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    let draft = format!("❯\u{a0}{}", "1".repeat(15));
    let waiting = capture.screen("waiting");
    assert_eq!(row(waiting, 35), "  Waiting for permission…");
    assert_eq!(row(waiting, 37), draft);
    assert_eq!(row(capture.screen("refused"), 37), draft);
    assert_eq!(capture.exit_code(), 0);
    assert!(!ws.join("race.txt").exists());
}

fn replay(id: &str) {
    let fixture = common::fixture("sessions/waiting-prompts-120x40.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|c| c["id"].str() == id)
        .unwrap();
    let expected = case["requests"].array();
    let mut probe = Probe::new();
    probe.home = probe.dir_of_length(60);
    let ws = probe.home.join("ws");
    fs::create_dir(&ws).unwrap();
    const SENTINEL: &str = "held-read-must-not-run";
    let notes = if id == "s-send-now" {
        SENTINEL
    } else {
        "alpha\nbeta\n"
    };
    fs::write(ws.join("notes.txt"), notes).unwrap();
    probe.seed_profile(&[&ws]);
    let home = probe.home.display().to_string();
    let root = probe.dir("mock");
    let model = "claude-opus-5-5";
    let mut args = vec![
        "--target-model".to_owned(),
        model.into(),
        "--manual-ticks".into(),
        "--reply".into(),
        "DONE".into(),
    ];
    let mut scripts = Vec::new();
    for call in case["calls"].array() {
        let input = call["input"]
            .to_text()
            .replace("{home}", &home.replace('\\', "\\\\"));
        scripts.push(tool_use_script(
            "msg_read",
            call["id"].str(),
            call["tool"].str(),
            &input,
        ));
    }
    if id == "q-text-only" {
        scripts.push(text_script("msg_first", "FIRST"));
    }
    if id == "q-after-result" {
        scripts.push(text_script("msg_done", "DONE"));
    }
    if matches!(id, "q-escape" | "s-esc-two") {
        scripts.push(text_script("msg_held", "HELD"));
    }
    let later = matches!(id, "q-text-only" | "q-after-result" | "s-esc-two");
    if later {
        scripts.push(text_script("msg_later", "LATER"));
    }
    for (i, script) in scripts.iter().enumerate() {
        let path = root.join(format!("reply{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", model.into()),
    ];
    let tick = |label, n| {
        quick(post(
            label,
            &format!("{}/__mock/tick?n={n}", mock.base_url()),
        ))
    };
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", expected[0][0]["text"].str()),
        quick(keys("send", &["Enter"])),
        wait_for("started", "esc to interrupt"),
    ];
    if id == "q-after-result" {
        steps.push(tick("read", 7));
        steps.push(wait_for("reading", "Reading notes.txt"));
    }
    for (i, prompt) in case["beforeReply"].array().iter().enumerate() {
        steps.push(quick(text(&format!("type{i}"), prompt.str())));
        if case.get("typed").is_some() {
            steps.push(quick(sleep("typed", 400)));
        }
        steps.push(quick(keys(&format!("submit{i}"), &["Enter"])));
    }
    // A previous prompt can already show the placeholder. Wait for the last
    // draft to appear first, then for its submission to restore the placeholder.
    if let Some(last) = case["beforeReply"]
        .array()
        .last()
        .filter(|_| id != "q-slash")
    {
        steps.push(quick(wait_for("last-prompt", last.str())));
    }
    steps.push(wait_for(
        "held",
        match id {
            "q-slash" => "Estimated cost:",
            "s-send-now-idle" => "esc to interrupt",
            _ => "Press up to edit queued messages",
        },
    ));
    let actions = case.get("actions").map(Json::array).unwrap_or_default();
    for (i, action) in actions.iter().enumerate() {
        if let Some(value) = action.get("text") {
            steps.push(quick(text(&format!("edit{i}"), value.str())));
        }
        let names: Vec<_> = action["keys"].array().iter().map(Json::str).collect();
        steps.push(quick(keys(&format!("keys{i}"), &names)));
        steps.push(quick(sleep(&format!("action{i}"), 500)));
    }
    // What the person did, or the end of the read, starts a second request before the first
    // reply is released.
    let early = match id {
        "q-after-result" | "q-escape" | "s-esc-two" | "s-send-now" => 2,
        _ => 1,
    };
    steps.push(checkpoint(quick(sleep("asked", 0))));
    steps.push(tick("release", 100));
    for step in case["steps"].array() {
        let label = step["label"].str();
        if let Some(key) = step.get("key") {
            steps.push(quick(keys(&format!("{label}-key"), &[key.str()])));
        }
        let snapshot = match label {
            "question" => observe_text(label, "Do you want to proceed?", 4000),
            "modal" => observe_text(label, " · done ", 4000),
            _ => {
                // The reply block can be visible before the Turn ends.
                steps.push(quick(wait_for(
                    "answer",
                    if later { "● LATER" } else { "● DONE" },
                )));
                wait_for(label, "? for shortcuts")
            }
        };
        steps.push(snapshot);
    }
    steps.extend(exit_by_ctrl_c_twice());
    let asked = |log: &[Json]| {
        let requests = log.iter().filter(|r| r["type"].str() == "request");
        let models = requests.map(|r| Json::parse(r["bodyUtf8"].str())["model"].str().to_owned());
        models.filter(|asked| asked == model).count()
    };
    let capture = probe.launch_observed(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &env,
        |record| {
            let until = Instant::now() + Duration::from_secs(60);
            while record["label"].str() == "asked" && asked(&mock.log()) < early {
                assert!(Instant::now() < until, "{id}: no request {early}");
                thread::sleep(Duration::from_millis(20));
            }
        },
    );
    let ran = ws.join("key-marker").is_dir();
    if id == "s-send-now" {
        let projects = probe.profile.join("projects");
        let journals: Vec<_> = tree(&projects)
            .into_iter()
            .filter(|path| path.ends_with(".jsonl"))
            .map(|path| fs::read_to_string(projects.join(path)).unwrap())
            .collect();
        assert!(journals.iter().any(|j| j.contains("second prompt")));
        assert!(!journals
            .iter()
            .any(|j| j.contains(SENTINEL) || j.contains("held_read")));
        assert!(!mock.log().iter().any(|r| r.to_text().contains(SENTINEL)));
    }
    let check = |screen: &Json, rows: &Json| {
        for (at, expected) in fixture_rows(rows, 120, "") {
            let mut expected = expected
                .replace("{home}", &home)
                .replace("{upperRuleFullWidth}", &"▔".repeat(120))
                .replace("{dashedRuleFullWidth}", &"╌".repeat(120))
                .replace(" · ← for agents", "");
            if ran {
                expected = expected.replace(" · 1 failed", "");
            }
            let actual = row(screen, at).replace('\u{a0}', " ");
            match expected.as_str() {
                "{spinner}" => assert!(actual.contains("Working…"), "{actual}"),
                "{completion}" => assert!(actual.contains(" · done "), "{actual}"),
                "  Making key-marker folder" | "  Reading notes.txt" => {
                    assert_eq!(actual.replacen('●', " ", 1).trim_end(), expected)
                }
                "  Total duration (wall):  {wall}" => {
                    let seconds = actual
                        .split_whitespace()
                        .last()
                        .unwrap()
                        .strip_suffix('s')
                        .unwrap()
                        .parse::<u64>()
                        .unwrap();
                    assert_eq!(
                        actual.trim_end(),
                        expected.replace("{wall}", &format!("{seconds}s"))
                    );
                }
                _ if id == "q-slash" && at == 11 => {
                    // q-slash row 11 measures an auxiliary Haiku request Ryuzi
                    // never makes. Its counts and price are unavailable here.
                    assert!(expected.contains("claude-haiku-5-5:"));
                    assert_eq!(
                        actual.trim_end(),
                        "  claude-haiku-5-5:       usage and cost unavailable"
                    );
                }
                _ => assert_eq!(actual.trim_end(), expected, "{id} row {at}"),
            }
        }
    };
    if let Some(rows) = case.get("typed") {
        check(capture.screen("typed"), rows);
    }
    if let Some(rows) = case.get("held") {
        check(capture.screen("held"), rows);
    }
    for (i, action) in actions.iter().enumerate() {
        if let Some(rows) = action.get("rows") {
            check(capture.screen(&format!("action{i}")), rows);
        }
    }
    if id == "s-question-esc" {
        assert!(!ran);
    }
    for step in case["steps"].array() {
        check(capture.screen(step["label"].str()), &step["rows"]);
    }
    if id == "q-slash" {
        assert_eq!(
            row(capture.screen("held"), 8),
            row(capture.screen("modal"), 8)
        );
    }
    assert_eq!(capture.exit_code(), 0);
    let reopen = matches!(id, "s-three" | "q-escape" | "s-question-esc" | "s-esc-two");
    if reopen {
        let mut steps = vec![
            wait_for("history", if later { "LATER" } else { "DONE" }),
            text("again", "Continue."),
            keys("send", &["Enter"]),
            wait_for("reply", "Continue."),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let resumed = probe.launch_with(&["--continue"], &ws, (120, 40), &steps, &env);
        check(
            resumed.screen("history"),
            &case["steps"].array().last().unwrap()["rows"],
        );
        assert_eq!(resumed.exit_code(), 0);
    }
    let log = mock.finish_log();
    // Escape and the chord must dispatch before the held stream is released.
    let released = |r: &Json| r["type"].str() == "tick" && r["n"].integer() == 100;
    let release = log.iter().position(released).unwrap();
    assert_eq!(asked(&log[..release]), early);
    let requests: Vec<_> = log
        .iter()
        .filter(|r| r["type"].str() == "request")
        .map(|r| Json::parse(r["bodyUtf8"].str()))
        .filter(|r| r["model"].str() == model)
        .collect();
    assert_eq!(requests.len(), expected.len() + usize::from(reopen));
    for (request, want) in requests.iter().zip(expected) {
        let user = request["messages"]
            .array()
            .iter()
            .rev()
            .find(|m| m["role"].str() == "user")
            .unwrap();
        check_blocks(&user["content"], want, ran);
    }
    if reopen {
        let history = requests.last().unwrap()["messages"].array();
        // The environment system message follows the first user message,
        // even when that message includes the whole replacement.
        let roles: Vec<_> = history.iter().map(|m| m["role"].str()).collect();
        let result = if matches!(id, "s-three" | "s-question-esc") {
            assert_eq!(
                roles,
                ["user", "system", "assistant", "user", "assistant", "user"]
            );
            check_blocks(&history[0]["content"], &expected[0], false);
            assert_eq!(history[2]["content"][0]["id"], case["calls"][0]["id"]);
            3
        } else {
            assert_eq!(roles, ["user", "system", "assistant", "user"]);
            0
        };
        let mut saved = expected[1].clone();
        if id == "s-question-esc" {
            // The live request above includes the LF. A reopened Session sends
            // the saved marker (fixtures/sessions/esc-interrupt-resume-120x40.json).
            let Json::Array(blocks) = &mut saved else {
                unreachable!()
            };
            blocks[1] = Json::parse(
                r#"{"type":"text","text":"[Request interrupted by user for tool use]"}"#,
            );
        }
        check_blocks(&history[result]["content"], &saved, false);
        let reply = &history[history.len() - 2]["content"][0];
        assert_eq!(reply["text"].str(), if later { "LATER" } else { "DONE" });
        assert!(history.last().unwrap()["content"]
            .to_text()
            .contains("Continue."));
    }
}

fn check_pairs(messages: &Json) {
    let mut calls = Vec::new();
    let mut results = Vec::new();
    for (i, message) in messages.array().iter().enumerate() {
        if let Json::Array(blocks) = &message["content"] {
            for block in blocks {
                match block["type"].str() {
                    "tool_use" => {
                        assert_eq!(message["role"].str(), "assistant");
                        calls.push((i + 1, block["id"].str()));
                    }
                    "tool_result" => {
                        assert_eq!(message["role"].str(), "user");
                        results.push((i, block["tool_use_id"].str()));
                    }
                    _ => {}
                }
            }
        }
    }
    assert!(
        !calls.is_empty(),
        "the chord must interrupt a recorded call"
    );
    assert_eq!(results, calls);
}

fn check_blocks(content: &Json, expected: &Json, ran: bool) {
    if let Json::String(line) = content {
        assert_eq!(expected.array().len(), 1);
        assert_eq!(line, expected[0]["text"].str());
        return;
    }
    let blocks: Vec<_> = content
        .array()
        .iter()
        .filter(|b| {
            !b.get("text")
                .is_some_and(|s| s.str().starts_with("<system-reminder>"))
        })
        .collect();
    assert_eq!(blocks.len(), expected.array().len(), "{content:?}");
    for (block, want) in blocks.iter().zip(expected.array()) {
        assert_eq!(block["type"], want["type"]);
        if let Some(text) = want.get("text") {
            assert_eq!(
                block["text"].str(),
                text.str().replace("{productName}", PRODUCT)
            );
        } else {
            assert_eq!(block["tool_use_id"], want["tool_use_id"]);
            if ran {
                assert_eq!(block["content"].str(), "(Bash completed with no output)");
            } else {
                assert_eq!(block["content"], want["content"]);
                assert_eq!(
                    block.get("is_error").is_some_and(Json::bool),
                    want.get("is_error").is_some_and(Json::bool)
                );
            }
        }
    }
}

const MODEL: &str = "claude-opus-5-5";

/// Rows 6 to 39, below the header: the listed rows, and every other row blank. Row 35 is left
/// out, as the recordings leave out the reference's transient effort notice there.
fn queue_frame(screen: &Json, rows: &[(usize, String)], cursor: &Json, port: u16) {
    use common::shell::{assert_drawn_cursor, DEFAULT_FOOTER, DRAFT_FOOTER};

    assert_drawn_cursor(
        screen,
        cursor["row"].integer() as usize,
        cursor["column"].integer() as usize,
        "queue",
    );
    for at in (6..40).filter(|&at| at != 35) {
        let actual = row(screen, at).trim_end().replace('\u{a0}', " ");
        let Some((_, want)) = rows.iter().find(|(listed, _)| *listed == at) else {
            assert_eq!(actual, "", "queue row {at} is blank");
            continue;
        };
        // ADR 0025: manual mode and no timed agents suffix (as in terminal_renderer).
        let want = want
            .replace("Claude", PRODUCT)
            .replace("{mockPort}", &port.to_string())
            .replace(" · ← for agents", "");
        match want.as_str() {
            "  ⏵⏵ auto mode on (shift+tab to cycle) · esc to interrupt" => {
                assert_eq!(actual, format!("{DRAFT_FOOTER} · esc to interrupt"));
            }
            "  ⏵⏵ auto mode on (shift+tab to cycle)" => {
                let editing = cursor["column"].integer() > 2;
                assert_eq!(
                    actual,
                    if editing {
                        DRAFT_FOOTER
                    } else {
                        DEFAULT_FOOTER
                    }
                );
            }
            "{spinner} {verb}…" => assert!(actual.contains(" Working…"), "{at}: {actual}"),
            "{spinner} {verb}… ({seconds}s · ↓ {tokens} tokens)" => {
                assert!(
                    actual.contains(" Working… (") && actual.ends_with("s · ↓ 2 tokens)"),
                    "{actual}"
                );
            }
            retry if retry.contains("{n}") => {
                let (prefix, suffix) = retry.split_once("{n}").unwrap();
                actual
                    .strip_prefix(prefix)
                    .unwrap()
                    .strip_suffix(suffix)
                    .unwrap()
                    .parse::<u64>()
                    .unwrap();
            }
            "  ⎿  {tip}" => assert_eq!(actual, "  ⎿  Tip: Queue test"),
            "✻ {pastVerb} for {seconds}s · done {clock}" => {
                assert!(
                    actual.starts_with("✻ ") && actual.contains(" · done "),
                    "{at}: {actual}"
                );
            }
            _ => assert_eq!(actual, want, "queue row {at}"),
        }
    }
}

fn queue_requests(mock: MockProvider, case: &Json, before_release: Option<usize>) {
    let log = mock.finish_log();
    if let Some(count) = before_release {
        let sent = log
            .iter()
            .take_while(|r| r["type"].str() != "tick" || r["n"].integer() != 100)
            .filter(|r| r["type"].str() == "request")
            .count();
        assert_eq!(sent, count, "requests before releasing the stream");
    }
    // The reference also asks Haiku for titles. Ryuzi sends only the main conversation.
    let expected: Vec<_> = case["expected"]["requests"]
        .array()
        .iter()
        .filter(|r| r["model"].str() == MODEL)
        .collect();
    let requests: Vec<_> = log
        .iter()
        .filter(|r| r["type"].str() == "request")
        .map(|r| Json::parse(r["bodyUtf8"].str()))
        .collect();
    assert_eq!(requests.len(), expected.len());
    for (request, recording) in requests.iter().zip(expected) {
        assert_eq!(request["model"], recording["model"]);
        let messages = request["messages"].array();
        let history = recording["history"].array();
        assert_eq!(messages.len(), history.len());
        for (message, recorded) in messages.iter().zip(history) {
            assert_eq!(message["role"], recorded["role"]);
            if recorded["role"].str() == "system" {
                continue;
            }
            let actual = match &message["content"] {
                Json::String(s) => vec![s.as_str()],
                blocks => blocks
                    .array()
                    .iter()
                    .map(|b| b["text"].str())
                    .filter(|s| !s.starts_with("<system-reminder>"))
                    .collect(),
            };
            let expected: Vec<_> = recorded["text"]
                .array()
                .iter()
                .map(Json::str)
                .filter(|s| *s != "{systemReminder}")
                .collect();
            assert_eq!(actual, expected);
        }
    }
}

fn release(mock: &MockProvider, n: usize) -> common::shell::Step {
    quick(post(
        &format!("tick-{n}"),
        &format!("{}/__mock/tick?n={n}", mock.base_url()),
    ))
}

fn queue_variant(path: &str, id: &str) -> Json {
    common::fixture(path)["variants"]
        .array()
        .iter()
        .find(|case| case["variant"].str() == id)
        .unwrap()
        .clone()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn queue_chord_running() {
    replay_chord(&queue_variant("terminal/queue-chords-120x40.json", "one"));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn queue_chord_second() {
    replay_chord(&queue_variant("terminal/queue-chords-120x40.json", "two"));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn queue_chord_empty() {
    replay_chord(&queue_variant("terminal/queue-chords-120x40.json", "empty"));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn queue_chord_send_now() {
    replay_chord(&queue_variant("terminal/queue-chords-120x40.json", "now"));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn queue_chord_idle() {
    replay_chord(&queue_variant("terminal/queue-chords-120x40.json", "idle"));
}

fn replay_chord(case: &Json) {
    let id = case["variant"].str();
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let first = root.join("first.sse");
    fs::write(&first, text_script("msg_first", "First reply.")).unwrap();
    let mut args = vec!["--reply", "Second reply.", "--target-model", MODEL];
    if id != "idle" {
        args.extend(["--manual-ticks", "--queue-events", first.to_str().unwrap()]);
    }
    let mock = MockProvider::start_with(&root, &args);
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    if id != "idle" {
        steps.extend([
            text("first", "Say hello."),
            quick(keys("send", &["Enter"])),
            wait_for("running", "esc to interrupt"),
        ]);
    }
    if id == "two" {
        steps.extend([
            text("previous", "Queued text"),
            quick(keys("queue", &["Enter"])),
            wait_for("queued", "Queued ·"),
        ]);
    }
    if id != "empty" {
        steps.extend([
            quick(text("draft", "Draft text")),
            wait_for("typed", "Draft text"),
        ]);
    }
    let suffix = if id == "now" { "Ctrl+S" } else { "Enter" };
    steps.push(keys("chord", &["Ctrl+X", suffix]));
    match id {
        "now" => steps.extend([
            wait_for("replaced", "esc to interrupt"),
            release(&mock, 100),
            wait_for("after", " · done "),
        ]),
        "idle" => steps.push(wait_for("after", " · done ")),
        "empty" => steps.extend([wait_for("after", "esc to interrupt"), release(&mock, 100)]),
        _ => steps.extend([
            wait_for("after", "Press up to edit queued messages"),
            release(&mock, 100),
        ]),
    }
    steps.push(wait_for(
        "answer",
        if id == "empty" {
            "● First reply."
        } else {
            "● Second reply."
        },
    ));
    steps.push(wait_gone("done", "esc to interrupt"));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ],
    );
    assert_eq!(capture.exit_code(), 0, "{id}");
    for step in case["steps"].array() {
        queue_frame(
            capture.screen(step["label"].str()),
            &fixture_rows(&step["rows"], 120, ""),
            &step["drawnCursor"],
            mock.port(),
        );
    }
    queue_requests(
        mock,
        case,
        match id {
            "idle" => None,
            "now" => Some(2),
            _ => Some(1),
        },
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn queued_prompt_esc() {
    replay_queued_prompt(&queue_variant(
        "terminal/queued-prompt-120x40.json",
        "esc-with-queued-prompt",
    ));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn queued_prompt_up() {
    replay_queued_prompt(&queue_variant(
        "terminal/queued-prompt-120x40.json",
        "up-with-queued-prompt",
    ));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn queued_prompt_send_now() {
    replay_queued_prompt(&queue_variant(
        "terminal/queued-prompt-120x40.json",
        "send-now",
    ));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn queued_prompt_turn_fails() {
    replay_queued_prompt(&queue_variant(
        "terminal/queued-prompt-120x40.json",
        "turn-fails-with-queued-prompt",
    ));
}

fn replay_queued_prompt(case: &Json) {
    let id = case["variant"].str();
    let failed = id == "turn-fails-with-queued-prompt";
    let up = id == "up-with-queued-prompt";
    let probe = Probe::new();
    if up {
        // Pin the recording's {tip} on the second Turn (spinner-settings-120x40).
        probe.write_settings(
            r#"{"spinnerTipsOverride":{"tips":["Queue test"],"excludeDefault":true}}"#,
        );
    }
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let first = root.join("abc.sse");
    let mut args = vec!["--reply", "Queued answer.", "--target-model", MODEL];
    if failed {
        for _ in 0..4 {
            args.extend(["--respond", "status:500"]);
        }
        args.extend([
            "--respond",
            "status:500;x-should-retry=false",
            "--respond",
            "reply:Queued answer.",
        ]);
    } else {
        // Three ticks expose only Alpha to the interruption.
        let script = text_script("msg_abc", "Alpha\n");
        let delta = script.split("\n\n").nth(2).unwrap();
        let abc = format!(
            "{delta}\n\n{}\n\n{}",
            delta.replace("Alpha", "Bravo"),
            delta.replace(&common::json::quote("Alpha\n"), "\"Charlie.\"")
        );
        fs::write(&first, script.replace(delta, &abc)).unwrap();
        args.extend(["--manual-ticks", "--queue-events", first.to_str().unwrap()]);
    }
    let mock = MockProvider::start_with(&root, &args);
    let frames = case["steps"].array();
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("first", frames[1]["input"]["text"].str()),
        quick(keys("send", &["Enter"])),
    ];
    if failed {
        steps.push(quick(wait_for("retry", "attempt 4/10")));
    } else {
        steps.extend([
            quick(wait_for("running", "esc to interrupt")),
            release(&mock, 3),
            quick(wait_for("alpha", "↓ 2 tokens")),
        ]);
    }
    steps.extend([
        quick(text("draft", "Queued text")),
        quick(wait_for("typed", "Queued text")),
        quick(keys("queue", &["Enter"])),
        quick(wait_for("queued", "Press up to edit queued messages")),
    ]);
    if up {
        steps.extend([
            quick(keys("edit", &["Up"])),
            wait_gone("editing", "Queued ·"),
            release(&mock, 5),
            wait_for("first-done", "Charlie."),
            quick(keys("resubmit", &["Enter"])),
            wait_for("resubmitted", "Queue test"),
            release(&mock, 100),
        ]);
    } else if !failed {
        let keys_to_send: Vec<_> = frames[4]["input"]["keys"]
            .array()
            .iter()
            .map(Json::str)
            .collect();
        steps.extend([
            quick(keys("replace", &keys_to_send)),
            wait_for("replaced", "● Alpha"),
            release(&mock, 100),
        ]);
    }
    steps.push(wait_for("answer", "● Queued answer."));
    steps.push(wait_gone("done", "esc to interrupt"));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &[],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ],
    );
    assert_eq!(capture.exit_code(), 0, "{id}");
    // A step lists the rows that changed since the step before it: compare the state it leaves
    // below the header.
    let check = |label, index: usize| {
        let mut rows: Vec<(usize, String)> = Vec::new();
        for frame in &frames[..=index] {
            for (at, text) in fixture_rows(&frame["rows"], 120, "") {
                rows.retain(|(listed, _)| *listed != at);
                if at >= 6 && !text.is_empty() {
                    rows.push((at, text));
                }
            }
        }
        queue_frame(
            capture.screen(label),
            &rows,
            &frames[index]["drawnCursor"],
            mock.port(),
        );
    };
    check(if failed { "retry" } else { "alpha" }, 1);
    check("typed", 2);
    check("queued", 3);
    if up {
        check("editing", 4);
        check("first-done", 5);
        check("resubmitted", 6);
    } else if !failed {
        // Send-now's step 4 is the frame right after the chord; the state of step 5 keeps its rows.
        check("replaced", if id == "send-now" { 5 } else { 4 });
    }
    check("done", frames.len() - 3);
    queue_requests(mock, case, (!failed).then_some(2));
}

/// fixtures/terminal/vim-turn-keys-120x40.json: with editorMode vim, `Alpha` is sent and its
/// reply held at the mock Provider while each recorded key is pressed, then released. INSERT,
/// VISUAL and VISUAL LINE take Esc (a waiting visual command first) and the Turn keeps running;
/// NORMAL's Esc interrupts it, with a waiting `d` left waiting, and sends a queued prompt at once.
/// Each step compares the rows from the rule above the draft to the footer, the inverse cells
/// among them and the transcript rows (spinner and done rows masked), and the requests their
/// user texts.
fn replay_vim_turn(name: &str) {
    use common::shell::{inverse_runs, rows_text};

    let fixture = common::fixture("terminal/vim-turn-keys-120x40.json");
    let case = &fixture["expected"]["cases"][name];
    let recorded = case["steps"].array();
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(&case["settings"].to_text());
    let root = probe.dir("mock");
    let first = root.join("first.sse");
    fs::write(&first, text_script("msg_first", "FIRST-DONE")).unwrap();
    let mock = MockProvider::start_with(
        &root,
        &[
            "--reply",
            "SECOND-DONE",
            "--target-model",
            MODEL,
            "--manual-ticks",
            "--queue-events",
            first.to_str().unwrap(),
        ],
    );
    let footer = |text: &str| text.replace(" · ← for agents", "").trim_end().to_owned();
    let composer_rows = |step: &Json| -> Vec<(usize, String)> {
        fixture_rows(&step["rows"], 120, "")
            .into_iter()
            .map(|(at, text)| (at, footer(&text.replace('\u{a0}', " "))))
            .collect()
    };
    let transcript = |step: &Json| -> Vec<(usize, String)> {
        fixture_rows(&step["transcript"], 120, "")
            .into_iter()
            .map(|(at, text)| (at, text.replace("Claude", PRODUCT)))
            .collect()
    };
    // The rows from the draft to the footer as the screen's text has them: an empty prompt row
    // keeps the no-break space after its mark, which the recording's trimmed row lost.
    let drawn_text = |step: &Json| {
        let rows: Vec<(usize, String)> = fixture_rows(&step["rows"], 120, "")
            .into_iter()
            .skip(1)
            .map(|(at, text)| match text.as_str() {
                "❯" => (at, "❯\u{a0}".to_owned()),
                _ => (at, footer(&text)),
            })
            .collect();
        rows_text(&rows, 40)
    };
    let mut steps = vec![wait_for("composer", "manual mode on")];
    // The composer rows and the transcript rows of the step before.
    type Drawn = (Vec<(usize, String)>, Vec<(usize, String)>);
    let mut before: Option<Drawn> = None;
    let mut released = false;
    for step in recorded {
        let label = step["after"].str();
        if let Some(pressed) = step.get("keys") {
            for (index, part) in pressed.str().split(" | ").enumerate() {
                let part_label = format!("keys-{label}-{index}");
                match part.strip_prefix("text ") {
                    Some(typed) => steps.push(quick(text(&part_label, Json::parse(typed).str()))),
                    None => {
                        let names: Vec<&str> = part.split(", ").collect();
                        steps.push(quick(keys(&part_label, &names)));
                    }
                }
            }
        }
        let rows = composer_rows(step);
        let shown = transcript(step);
        // The held reply is released after the keys of the first step that shows a reply, and
        // after the interruption they draw.
        if !released && shown.iter().any(|(_, row)| row.starts_with("● ")) {
            let interrupted = |rows: &[(usize, String)]| {
                rows.iter().any(|(_, row)| row.starts_with("∷ Interrupted"))
            };
            if interrupted(&shown) && !before.as_ref().is_some_and(|(_, old)| interrupted(old)) {
                steps.push(quick(wait_for(
                    &format!("{label}-stopped"),
                    "∷ Interrupted",
                )));
            }
            steps.push(release(&mock, 100));
            released = true;
        }
        let reply = ["● SECOND-DONE", "● FIRST-DONE", "∷ Interrupted"]
            .into_iter()
            .find(|text| shown.iter().any(|(_, row)| row.starts_with(text)));
        let wait = match reply {
            Some(text) if before.as_ref().is_none_or(|(_, old)| *old != shown) => {
                wait_for(label, text)
            }
            // The rows from the draft to the footer; a miss is reported with the rows drawn.
            _ => observe_text(label, &drawn_text(step), 8000),
        };
        // A step that changes no drawn text settles, and so does a reply, whose Turn ends after
        // its text is drawn; another step is taken when it is drawn.
        let changed = before.as_ref() != Some(&(rows.clone(), shown.clone()));
        steps.push(if changed && reply.is_none() {
            quick(wait)
        } else {
            wait
        });
        before = Some((rows, shown));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &[],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ],
    );
    for step in recorded {
        let label = step["after"].str();
        let context = format!("{name}: {label}");
        let screen = capture.screen(label);
        let rows = composer_rows(step);
        let (first, last) = (rows[0].0, rows.last().unwrap().0);
        assert!(
            capture.waited(label),
            "{context}: never drew {:?}; drawn: {:?}",
            drawn_text(step),
            (first..40).map(|at| row(screen, at)).collect::<Vec<_>>()
        );
        for (at, want) in &rows {
            let shown = row(screen, *at).replace('\u{a0}', " ");
            assert_eq!(footer(&shown), *want, "{context}: row {at}");
        }
        let want: Vec<(usize, usize, usize)> = step["inverse"]
            .array()
            .iter()
            .map(|run| {
                let at = |i: usize| run.array()[i].integer() as usize;
                (at(0), at(1), at(2))
            })
            .collect();
        let drawn: Vec<_> = inverse_runs(screen)
            .into_iter()
            .filter(|(at, ..)| (first + 1..last).contains(at))
            .collect();
        assert_eq!(drawn, want, "{context}: inverse cells");
        let shown: Vec<(usize, String)> = (5..first)
            .map(|at| (at, row(screen, at).trim_end().to_owned()))
            .filter(|(_, text)| !text.trim().is_empty() && !text.trim_start().starts_with('◐'))
            .map(|(at, text)| {
                let masked = if text.starts_with("✻ ") && text.contains(" · done ") {
                    "{done}".to_owned()
                } else if text.chars().nth(1) == Some(' ') && text.contains('…') {
                    "{spinner}".to_owned()
                } else {
                    text
                };
                (at, masked)
            })
            .collect();
        assert_eq!(shown, transcript(step), "{context}: transcript");
    }
    assert_eq!(capture.exit_code(), 0, "{name}");
    let log = mock.finish_log();
    let sent: Vec<Vec<String>> = log
        .iter()
        .filter(|r| r["type"].str() == "request")
        .map(|r| {
            let body = Json::parse(r["bodyUtf8"].str());
            let last = body["messages"]
                .array()
                .iter()
                .rfind(|m| m["role"].str() == "user")
                .cloned()
                .unwrap();
            match &last["content"] {
                Json::String(s) => vec![s.clone()],
                blocks => blocks
                    .array()
                    .iter()
                    .map(|b| b["text"].str().to_owned())
                    .filter(|s| !s.starts_with("<system-reminder>"))
                    .collect(),
            }
        })
        .collect();
    let want: Vec<Vec<String>> = case["requests"]
        .array()
        .iter()
        .map(|texts| texts.strings())
        .collect();
    assert_eq!(sent, want, "{name}: requests");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_esc_in_insert() {
    replay_vim_turn("esc-insert");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_esc_in_normal() {
    replay_vim_turn("esc-normal");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_esc_in_visual() {
    replay_vim_turn("esc-visual");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_esc_in_visual_line() {
    replay_vim_turn("esc-vline");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_esc_ends_a_waiting_visual_command() {
    replay_vim_turn("esc-vpending");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_esc_in_normal_leaves_d_waiting() {
    replay_vim_turn("esc-npending");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_esc_in_insert_with_a_queue() {
    replay_vim_turn("esc-insert-q");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_esc_in_normal_with_a_queue() {
    replay_vim_turn("esc-normal-q");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_esc_in_visual_with_a_queue() {
    replay_vim_turn("esc-visual-q");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_esc_in_visual_line_with_a_queue() {
    replay_vim_turn("esc-vline-q");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_insert_then_normal_esc_with_a_queue() {
    replay_vim_turn("esc-insert-q-empty");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_normal_esc_sends_the_queue() {
    replay_vim_turn("esc-normal-q-empty");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_mode_survives_a_submit() {
    replay_vim_turn("submit-in-normal-q");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_ctrl_y_in_insert() {
    replay_vim_turn("turn-yank-insert");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_ctrl_y_in_normal() {
    replay_vim_turn("turn-yank-normal");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_ctrl_y_in_visual() {
    replay_vim_turn("turn-yank-visual");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_turn_ctrl_y_in_visual_line() {
    replay_vim_turn("turn-yank-vline");
}

/// fixtures/terminal/suggestion-queue-keys-120x40.json, queue-empty-ctrl: with a Turn held, Ctrl+P
/// on the empty draft recalls the history until a prompt is queued, then takes the queued prompt
/// back; Ctrl+N leaves the queue; two queued prompts come back as one draft and are sent as one.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn suggestion_queue_empty_ctrl() {
    replay_suggestion_queue("queue-empty-ctrl");
}

/// suggestion-queue-keys-120x40.json, queue-empty-arrow: the same with Up and Down.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn suggestion_queue_empty_arrow() {
    replay_suggestion_queue("queue-empty-arrow");
}

/// suggestion-queue-keys-120x40.json, queue-multiline-ctrl: Ctrl+P moves up a three-line draft
/// to its first row, then takes the queued prompt back before the draft, whose cursor stays.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn suggestion_queue_multiline_ctrl() {
    replay_suggestion_queue("queue-multiline-ctrl");
}

/// suggestion-queue-keys-120x40.json, queue-multiline-arrow: the same with Up and Down.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn suggestion_queue_multiline_arrow() {
    replay_suggestion_queue("queue-multiline-arrow");
}

/// suggestion-queue-keys-120x40.json, queue-list-ctrl: over a queued prompt, Ctrl+P and Ctrl+N
/// move the open command menu and @ list and leave the queue, which is sent after the Turn.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn suggestion_queue_list_ctrl() {
    replay_suggestion_queue("queue-list-ctrl");
}

/// suggestion-queue-keys-120x40.json, queue-list-arrow: the same with Up and Down.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn suggestion_queue_list_arrow() {
    replay_suggestion_queue("queue-list-arrow");
}

/// A recorded row with its layout placeholders filled in; the placeholders of a timed row stay.
fn suggestion_row(text: &str) -> String {
    let mut out = text.replace("{ruleFullWidth}", &"─".repeat(120));
    while let Some(at) = out.find("{padTo") {
        let end = out[at..].find('}').unwrap() + at;
        let n: usize = out[at + 6..end].parse().unwrap();
        let pad = " ".repeat(n - out[..at].chars().count());
        out.replace_range(at..=end, &pad);
    }
    out
}

/// The rows of `screen`, or the recorded rows of a step (blank where none is recorded), 40 of them.
fn suggestion_rows(screen: Option<&Json>, step: &Json) -> Vec<(usize, String)> {
    let mut rows: Vec<(usize, String)> = (0..40).map(|at| (at, String::new())).collect();
    match screen {
        Some(screen) => {
            for (at, text) in rows.iter_mut() {
                *text = row(screen, *at)
                    .replace('\u{a0}', " ")
                    .trim_end()
                    .to_owned();
            }
        }
        None => {
            let Json::Object(recorded) = &step["rows"] else {
                panic!("rows")
            };
            for (at, text) in recorded {
                rows[at.parse::<usize>().unwrap()].1 = suggestion_row(text.str());
            }
        }
    }
    rows
}

/// The rows from the rule above the draft to the rule under it.
fn suggestion_draft(rows: &[(usize, String)]) -> Vec<(usize, String)> {
    let rules: Vec<usize> = (0..rows.len())
        .filter(|&at| rows[at].1.starts_with('─'))
        .collect();
    rows[rules[rules.len() - 2]..=rules[rules.len() - 1]].to_vec()
}

/// The queued prompts and their row under the held prompt, up to the spinner, without blanks.
fn suggestion_queued(rows: &[(usize, String)]) -> Vec<String> {
    let held = rows.iter().position(|(_, text)| text == "❯ held prompt");
    rows[held.expect("the held prompt") + 1..]
        .iter()
        .map(|(_, text)| text.clone())
        .filter(|text| !text.is_empty())
        .take_while(|text| {
            text.starts_with("❯ ") || (text.starts_with("  ") && !text.contains("Tip"))
        })
        .collect()
}

/// The list window right above the rule over the draft.
fn suggestion_list(rows: &[(usize, String)]) -> Vec<String> {
    let upper = suggestion_draft(rows)[0].0;
    let mut list: Vec<String> = rows[..upper]
        .iter()
        .rev()
        .take_while(|(_, text)| {
            ["  ❯ ", "    /", "    +", "    *"]
                .iter()
                .any(|start| text.starts_with(start))
        })
        .map(|(_, text)| text.clone())
        .collect();
    list.reverse();
    list
}

/// The names in the window of Ryuzi's command list at its first and at its last command, from a
/// launch of its own: they are Ryuzi's, not the recording's, and more come.
fn suggestion_commands() -> [Vec<String>; 2] {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("slash", "/"),
        wait_for("first", "\n  ❯ /add-dir "),
        quick(keys("up", &["Up"])),
        wait_gone("last", "\n  ❯ /add-dir "),
        quick(keys("clear", &["Ctrl+U"])),
        wait_gone("cleared", "\n  ❯ /"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &[],
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_MODEL", MODEL.into())],
    );
    ["first", "last"].map(|label| {
        let screen = capture.screen(label);
        let names = (0..40).map(|at| row(screen, at)).filter_map(|text| {
            let entry = text
                .strip_prefix("  ❯ ")
                .or_else(|| text.strip_prefix("    "))?;
            Some(entry.split(' ').next()?.to_owned()).filter(|name| name.starts_with('/'))
        });
        names.collect()
    })
}

/// The marked entry of a recorded list as Ryuzi's list names it: a file, or the command in the
/// same place of `commands` ([`suggestion_commands`]). Ryuzi's list has no agents here, so it ends
/// with the last file.
fn suggestion_marked(list: &[String], commands: &[Vec<String>; 2]) -> Option<String> {
    let marked = list.iter().find_map(|text| text.strip_prefix("  ❯ "))?;
    let entry = marked.split("  ").next().unwrap();
    if !entry.starts_with('/') {
        return match entry {
            "* statusline-setup (agent)" => Some("+ charlie.txt".to_owned()),
            _ => entry.starts_with('+').then(|| entry.to_owned()),
        };
    }
    let place = suggestion_place(list, "/add-dir", None)?;
    let [first, last] = commands;
    let name = match usize::try_from(place) {
        Ok(place) => &first[place],
        Err(_) => &last[last.len() - place.unsigned_abs() as usize],
    };
    Some(format!("{name} "))
}

/// The marker's place in a list window, from its start when the window starts with `first`,
/// else (as a negative count) from its end; a window shorter than five rows is the whole list.
fn suggestion_place(list: &[String], first: &str, recorded: Option<i64>) -> Option<i64> {
    let marker = list.iter().position(|text| text.starts_with("  ❯ "))? as i64;
    let top = list[0][list[0].char_indices().nth(4).unwrap().0..].starts_with(first);
    let end = marker - list.len() as i64;
    Some(match (top, recorded) {
        (true, Some(at)) if at < 0 && list.len() < 5 => end,
        (true, _) => marker,
        (false, _) => end,
    })
}

/// The prompt texts of the Main Model's requests: the last text block of each request's user
/// messages that is neither a reminder nor the environment.
fn suggestion_prompts(log: &[Json]) -> Vec<String> {
    log.iter()
        .filter(|r| r["type"].str() == "request")
        .map(|r| Json::parse(r["bodyUtf8"].str()))
        .filter(|body| body.get("tools").is_some())
        .map(|body| {
            let texts: Vec<String> = body["messages"]
                .array()
                .iter()
                .filter(|message| message["role"].str() == "user")
                .flat_map(|message| match &message["content"] {
                    Json::String(text) => vec![text.clone()],
                    blocks => blocks
                        .array()
                        .iter()
                        .filter(|block| block["type"].str() == "text")
                        .map(|block| block["text"].str().to_owned())
                        .collect(),
                })
                .filter(|text| !text.starts_with(['<', '#']))
                .collect();
            texts.last().expect("a prompt").clone()
        })
        .collect()
}

/// Replays `name` of fixtures/terminal/suggestion-queue-keys-120x40.json: two prompts seed the
/// history, a third is held running, then each recorded step's input and a wait for its draft
/// rows. Each step's rows from the rule above the draft to the rule under it, its drawn cursor,
/// the queued prompts under the held one while it runs and an open list's selection are
/// compared as recorded (Ryuzi's commands and agents differ from the reference's, so a list by
/// where its selection is); after the release, the prompts each request sent.
fn replay_suggestion_queue(name: &str) {
    let fixture = common::fixture("terminal/suggestion-queue-keys-120x40.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .expect("the case");
    let replies = case["replies"].strings();
    let probe = Probe::new();
    let ws = probe.dir("ws");
    for file in ["alpha.txt", "bravo.txt", "charlie.txt"] {
        fs::write(ws.join(file), format!("{file}\n")).unwrap();
    }
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let mut args = vec!["--reply", "ok", "--target-model", MODEL, "--manual-ticks"]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
    for (index, reply) in replies.iter().enumerate() {
        let path = root.join(format!("reply{index}.sse"));
        fs::write(&path, text_script(&format!("msg_{index}"), reply)).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&root, &args);
    // A text reply is six events, each released by one tick.
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    for (index, prompt) in ["alpha one", "bravo two"].iter().enumerate() {
        steps.push(release(&mock, 6));
        steps.push(text(&format!("seed-{index}"), prompt));
        steps.push(quick(keys(&format!("seed-{index}-enter"), &["Enter"])));
        steps.push(wait_for(
            &format!("seed-{index}-reply"),
            &format!("● {}", replies[index]),
        ));
        steps.push(wait_gone(&format!("seed-{index}-done"), "esc to interrupt"));
    }
    let sent = case["expected"]["requestTexts"].strings();
    let recorded = case["steps"].array();
    let has_lists = recorded
        .iter()
        .any(|step| step["input"].to_text().contains("\"/\""));
    let commands = has_lists.then(suggestion_commands).unwrap_or_default();
    let mut marked: Option<String> = None;
    for (index, step) in recorded.iter().enumerate() {
        let label = format!("step-{index}");
        let inputs = step["input"].array();
        for (at, input) in inputs.iter().enumerate() {
            let action = match input.get("text") {
                Some(typed) => text(&format!("{label}-{at}"), typed.str()),
                None => {
                    let names = input["keys"].strings();
                    let names: Vec<&str> = names.iter().map(String::as_str).collect();
                    keys(&format!("{label}-{at}"), &names)
                }
            };
            steps.push(quick(action));
        }
        let wait = match step["after"].str() {
            "held" => wait_for(&label, "esc to interrupt"),
            "released" => {
                steps.push(release(&mock, 6 * (replies.len() - 2)));
                wait_for(&label, &format!("● {}", replies[2]))
            }
            "queued-done" if sent.len() > 3 => wait_for(&label, &format!("● {}", replies[3])),
            "queued-done" => wait_gone(&label, "esc to interrupt"),
            _ => {
                // The draft's marker is followed by a no-break space on the screen.
                let rows: Vec<(usize, String)> = suggestion_draft(&suggestion_rows(None, step))
                    .into_iter()
                    .map(|(at, text)| match text.as_str() {
                        "❯" => (at, "❯\u{a0}".to_owned()),
                        _ => (at, text.replacen("❯ ", "❯\u{a0}", 1)),
                    })
                    .collect();
                let draft = common::shell::rows_text(&rows, 40);
                steps.push(quick(wait_for(&format!("{label}-draft"), &draft)));
                // That text may stand from the step before: the key moved the cursor alone, closed
                // the list, or moved only its mark.
                let cursor = &step["drawnCursor"];
                let (row, column) = (
                    cursor["row"].integer() as usize,
                    cursor["column"].integer() as usize,
                );
                let list = suggestion_list(&suggestion_rows(None, step));
                let before = std::mem::replace(
                    &mut marked,
                    suggestion_marked(&list, &commands).map(|entry| format!("\n  ❯ {entry}")),
                );
                match (&marked, before) {
                    (Some(marked), _) => {
                        steps.push(quick(wait_for(&format!("{label}-marked"), marked)));
                    }
                    (None, Some(before)) => {
                        steps.push(quick(wait_gone(&format!("{label}-moved"), &before)));
                    }
                    (None, None) => {}
                }
                match list.is_empty() {
                    true => {
                        steps.push(quick(wait_gone(&format!("{label}-closed"), "\n  ❯ ")));
                        wait_for_inverse(&label, row, column)
                    }
                    false => wait_for_single_click(&label, row, column),
                }
            }
        };
        steps.push(wait);
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &[],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ],
    );
    let mut first = String::new();
    for (index, step) in recorded.iter().enumerate() {
        let context = format!("{name}: {}", step["after"].str());
        let screen = capture.screen(&format!("step-{index}"));
        let (want, shown) = (
            suggestion_rows(None, step),
            suggestion_rows(Some(screen), step),
        );
        assert_eq!(
            suggestion_draft(&shown),
            suggestion_draft(&want),
            "{context}: draft rows"
        );
        let cursor = &step["drawnCursor"];
        common::shell::assert_drawn_cursor(
            screen,
            cursor["row"].integer() as usize,
            cursor["column"].integer() as usize,
            &context,
        );
        let running = want.iter().any(|(_, text)| text.starts_with("{spinner}"));
        if running {
            assert_eq!(
                suggestion_queued(&shown),
                suggestion_queued(&want),
                "{context}: queued"
            );
        }
        let (want_list, list) = (suggestion_list(&want), suggestion_list(&shown));
        if want_list.is_empty() {
            assert!(list.is_empty(), "{context}: no list in {list:#?}");
            continue;
        }
        let opened = step["input"]
            .array()
            .iter()
            .any(|input| input.get("text").is_some());
        if opened {
            first = want_list[0][want_list[0].char_indices().nth(4).unwrap().0..]
                .split("  ")
                .next()
                .unwrap()
                .to_owned();
        }
        let recorded = suggestion_place(&want_list, &first, None);
        assert_eq!(
            suggestion_place(&list, &first, recorded),
            recorded,
            "{context}: selection in {list:#?}"
        );
    }
    assert_eq!(capture.exit_code(), 0, "{name}");
    assert_eq!(
        suggestion_prompts(&mock.finish_log()),
        sent,
        "{name}: prompts"
    );
}
