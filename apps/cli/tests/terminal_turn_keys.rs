//! Keys around a permission question's first frame, on a 120x40 pseudo console.
#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{tool_use_script, MockProvider};
use common::shell::{
    exit_when_idle, fixture_rows, forward, keys, paste, post, quick, row, sleep, text, tree,
    wait_for, wait_gone, Probe, PRODUCT, VERSION,
};
use std::fs;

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
    turn_keys_k_at0_1 => "k-at0-1",
    turn_keys_k_at0_enter => "k-at0-enter",
    turn_keys_k_at300_1 => "k-at300-1",
    turn_keys_k_at300_enter => "k-at300-enter",
    turn_keys_k_at800_1 => "k-at800-1",
    turn_keys_k_at800_enter => "k-at800-enter",
    turn_keys_k_early_1 => "k-early-1",
    turn_keys_k_early_enter => "k-early-enter",
    turn_keys_k_early_esc => "k-early-esc",
    turn_keys_k_early_paste => "k-early-paste",
    turn_keys_k_panel => "k-panel",
    turn_keys_s_bash_before => "s-bash-before",
    turn_keys_s_bash_both => "s-bash-both",
    turn_keys_s_bash_during => "s-bash-during",
    turn_keys_s_grep_accept => "s-grep-accept",
    turn_keys_s_grep_plan => "s-grep-plan",
    turn_keys_s_write_accept => "s-write-accept",
    turn_keys_s_write_plan => "s-write-plan",
}

fn replay(id: &str) {
    let fixture = common::fixture("authorization/turn-keys-120x40.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|c| c["id"].str() == id)
        .unwrap();
    let mut probe = Probe::new();
    probe.home = probe.dir_of_length(60);
    let ws = probe.home.join("ws");
    fs::create_dir(&ws).unwrap();
    fs::create_dir(probe.home.join("outside")).unwrap();
    fs::write(ws.join("notes.txt"), "one\ntwo\nthree\n").unwrap();
    fs::write(probe.home.join("outside/needle.txt"), "needle\n").unwrap();
    probe.seed_profile(&[&ws]);
    let before = tree(&probe.home);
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
    for call in case["calls"].array() {
        let name = call["id"].str();
        let input = call["input"]
            .to_text()
            .replace("{home}", &home.replace('\\', "\\\\"));
        let path = root.join(format!("{name}.sse"));
        fs::write(
            &path,
            tool_use_script(&format!("msg_{name}"), name, call["tool"].str(), &input),
        )
        .unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", case["requests"].array()[0]["prompt"].str()),
        quick(keys("send", &["Enter"])),
    ];
    // Release explicitly so a slow harness cannot move an early key past the question.
    let mut elapsed = 0;
    for (i, action) in case["beforeReply"].array().iter().enumerate() {
        if let Some(gap) = action.get("gapMs") {
            let ms = gap.integer() as u64;
            steps.push(quick(sleep(&format!("gap{i}"), ms)));
            elapsed += ms;
        }
        let label = format!("early{i}");
        steps.push(quick(if let Some(value) = action.get("paste") {
            paste(&label, value.str())
        } else if let Some(value) = action.get("text") {
            text(&label, value.str())
        } else {
            keys(&label, &[action["key"].str()])
        }));
    }
    steps.push(quick(sleep("hold", 3000 - elapsed)));
    // The draft and the mode the early keys lead to: a busy shell can still have them to take.
    if let Some(rows) = case.get("held") {
        let shown = |at: &str| rows[at].str().trim().replace(" · ← for agents", "");
        let draft = shown("37").replacen(' ', "\u{a0}", 1);
        steps.push(quick(wait_for("held-draft", &draft)));
        steps.push(quick(wait_for("held", &shown("39"))));
    } else if let Some(mode) = case["steps"].array().last().unwrap()["rows"].get("39") {
        // Without those rows the last screen names the mode.
        if mode.str().contains(" on (shift+tab to cycle)") {
            steps.push(quick(wait_for("mode", mode.str().trim())));
        }
    }
    steps.push(quick(post(
        "release",
        &format!("{}/__mock/tick?n=100", mock.base_url()),
    )));
    let recorded = case["steps"].array();
    let delay = |step: &Json| step.get("delayMs").map_or(0, Json::integer);
    for (at, step) in recorded.iter().enumerate() {
        let label = step["label"].str();
        if delay(step) > 0 {
            steps.push(quick(sleep("delay", delay(step) as u64)));
        }
        if let Some(key) = step.get("key") {
            let press = keys(&format!("{label}-key"), &[key.str()]);
            // The steps below that wait for a text wait for the key's answer. The others take
            // the screen a time after the key, which counts from when the shell has handled it.
            let awaited = matches!(label, "question" | "write" | "done" | "panel");
            steps.push(if awaited { quick(press) } else { press });
        }
        // A key the recording presses after a time follows the question's first frame. One it
        // names no time for waits until the shell has drawn that frame and reads keys again.
        let asked = |text: &str| match recorded.get(at + 1).is_some_and(|next| delay(next) > 0) {
            true => quick(wait_for(label, text)),
            false => wait_for(label, text),
        };
        steps.push(match label {
            "question" => asked("Do you want to"),
            "write" => asked("Do you want to create"),
            "done" => wait_for(label, "DONE"),
            "panel" => wait_for(label, "mkdir key-marker"),
            // The frame that follows the key. 600 ms and the 150 ms settle leave the 750 ms
            // these eleven steps had with the 400 ms settle: under load the frame of
            // `amend` came after 500 ms.
            _ => sleep(label, 600),
        });
    }
    // An Escape would stop the Turn whose reply is shown.
    if recorded.last().unwrap()["label"].str() == "done" {
        steps.push(wait_gone("ended", "Working…"));
    }
    steps.push(keys("dismiss", &["Escape"]));
    steps.extend(exit_when_idle());
    let capture = probe.launch_with(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", model.into()),
        ],
    );
    let posix = format!(
        "/{}{}",
        home[..1].to_lowercase(),
        &forward(&probe.home)[2..]
    );
    let check = |label: &str, rows: &Json| {
        let screen = capture.screen(label);
        for (at, expected) in fixture_rows(rows, 120, "") {
            // Only the timed agents suffix is omitted (ADR 0025).
            let expected = expected
                .replace("{home}", &home)
                .replace("{homePosix}", &posix)
                .replace("{dashedRuleFullWidth}", &"╌".repeat(120))
                .replace("{upperRuleFullWidth}", &"▔".repeat(120))
                .replace(" · ← for agents", "");
            let actual = row(screen, at).replace('\u{a0}', " ");
            let unblink = |s: &str| s.trim_end().replacen('●', " ", 1);
            assert_eq!(
                unblink(&actual),
                unblink(&expected),
                "{id} {label} row {at}"
            );
        }
    };
    if let Some(rows) = case.get("held") {
        check("held", rows);
    }
    for step in case["steps"].array() {
        check(step["label"].str(), &step["rows"]);
    }
    assert_eq!(capture.exit_code(), 0);
    let created: Vec<_> = tree(&probe.home)
        .into_iter()
        .filter(|p| !before.contains(p))
        .collect();
    assert_eq!(created, case["created"].strings());
    if created.iter().any(|p| p == "ws/in.txt") {
        assert_eq!(fs::read_to_string(ws.join("in.txt")).unwrap(), "hello\n");
    }
    let requests: Vec<_> = mock
        .finish()
        .iter()
        .map(|r| Json::parse(r["bodyUtf8"].str()))
        .filter(|r| r["model"].str() == model)
        .collect();
    let expected = case["requests"].array();
    assert_eq!(requests.len(), expected.len());
    for (request, want) in requests.iter().zip(expected) {
        let messages = request["messages"].array();
        let plan = want.get("planInstructions").is_some_and(Json::bool);
        assert_eq!(
            request.to_text().matches("Plan mode is active").count(),
            usize::from(plan),
            "{id}"
        );
        if let Some(prompt) = want.get("prompt") {
            assert_eq!(messages[0]["role"].str(), "user");
            let content = &messages[0]["content"];
            let actual = match content {
                Json::String(_) => content,
                _ => &content.array().last().unwrap()["text"],
            };
            assert_eq!(actual, prompt, "{id}");
            continue;
        }
        let messages = if plan {
            let (reminder, prior) = messages.split_last().unwrap();
            assert_eq!(reminder["role"].str(), "system");
            assert!(reminder["content"][0]["text"]
                .str()
                .contains("Create the plan at"));
            prior
        } else {
            messages
        };
        let blocks = messages.last().unwrap()["content"].array();
        assert_eq!(blocks[0]["type"].str(), "tool_result");
        assert_eq!(blocks[0]["tool_use_id"], want["tool_use_id"]);
        assert_eq!(
            blocks[0]["content"].str(),
            want["content"].str().replace("{home}", &home)
        );
        assert_eq!(blocks.get(1).map(|b| &b["text"]), want.get("feedback"));
    }
}
