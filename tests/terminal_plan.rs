//! P20, interactive plan mode on the Windows pseudo console.
#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, fixture_rows, keys, row, text, tree, wait_for, Probe, PRODUCT, VERSION,
};
use std::fs;

const PLAN: &str = "  ⏸ plan mode on (shift+tab to cycle)";

fn footer(text: &str) -> &str {
    // ADR 0025 and terminal_shell: the shortcuts and agents views are not offered.
    text.trim_end_matches("{agentsSuffix}")
        .trim_end_matches("  ⏸ manual mode on · ? for shortcuts")
}

/// plan-mode-120x40.expected.planFile and plan-ctrlg-and-names-120x40, w9-e2-names.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_file_is_named_once_without_creating_the_directory() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &["--respond", "reply:Named.", "--reply", "Again."],
    );
    let mut steps = vec![
        wait_for("composer", "plan mode on"),
        text("first", "Plan the marker."),
        keys("submit", &["Enter"]),
        wait_for("answer", "Named."),
        text("second", "Second prompt."),
        keys("again", &["Enter"]),
        wait_for("next", "Again."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--permission-mode", "plan"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    assert!(row(cap.screen("answer"), 39).starts_with(PLAN));
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let plans = probe.profile.join("plans");
    assert!(!plans.exists());
    let prefix = plans.join("plan-the-marker-").display().to_string();
    let path = regex::Regex::new(&format!(
        r"{}[a-z]+-[a-z]+\.md",
        regex::escape(&prefix.replace('\\', "\\\\"))
    ))
    .unwrap();
    let first = requests[0]["bodyUtf8"].str();
    assert!(first.contains("Plan mode is active"));
    let name = path.find(first).expect("Session plan file").as_str();
    assert!(requests[1]["bodyUtf8"].str().contains(name));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plan_questions() {
    let fixture = common::fixture("authorization/plan-mode-questions-120x40.json");
    let provider = &fixture["provider"];
    let cases = fixture["cases"].array();
    // Replay choice 2 via Shift+Tab as in authorization/prompt-digits-and-mode-cycle-120x40.
    let shortcuts = cases
        .iter()
        .filter(|case| matches!(case["name"].str(), "start-edit-yes" | "start-write-yes"));
    for (case, shortcut) in cases
        .iter()
        .map(|c| (c, false))
        .chain(shortcuts.map(|c| (c, true)))
    {
        let name = case["name"].str();
        let entry = &fixture["entries"][case["entry"].str()];
        let probe = Probe::new();
        let ws = probe.dir_of_length(if name.ends_with("bash-yes") { 66 } else { 62 });
        let folder = ws.display().to_string();
        probe.seed_profile(&[&ws]);
        let notes = ws.join("notes.txt");
        let original = "one\ntwo\nthree\n";
        fs::write(&notes, original).unwrap();
        let root = probe.dir("mock");
        let mut args = vec!["--reply".to_owned(), provider["reply"].str().to_owned()];
        for call in fixture["queues"][case["queue"].str()].array() {
            let id = call["id"].str();
            let script = root.join(format!("{id}.sse"));
            let input = call["input"]
                .to_text()
                .replace("{ws}", &folder.replace('\\', "\\\\"));
            fs::write(
                &script,
                tool_use_script(&format!("msg_{id}"), id, call["tool"].str(), &input),
            )
            .unwrap();
            args.extend(["--queue-events".into(), script.display().to_string()]);
        }
        let mock =
            MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
        let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
        for (i, key) in entry["keys"].array().iter().enumerate() {
            steps.push(keys(&format!("cycle-{i}"), &[key.str()]));
        }
        steps.extend([
            wait_for("plan", "plan mode on"),
            text("prompt", provider["prompt"].str()),
            keys("submit", &["Enter"]),
        ]);
        if let Some(key) = case.get("key") {
            steps.push(wait_for("ask", "Esc to cancel"));
            steps.push(keys(
                "answer",
                &[if shortcut { "Shift+Tab" } else { key.str() }],
            ));
        }
        let done = if case.get("key").map(Json::str) == Some("Esc") {
            "plan mode on"
        } else {
            "DONE"
        };
        steps.push(wait_for("done", done));
        steps.extend(exit_by_ctrl_c_twice());
        let argv = entry["argv"].strings();
        let cap = probe.launch_with(
            &argv.iter().map(String::as_str).collect::<Vec<_>>(),
            &ws,
            (120, 40),
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", provider["model"].str().into()),
            ],
        );
        assert_eq!(cap.exit_code(), 0, "{name}");
        for (i, expected) in entry["footers"].array().iter().enumerate() {
            let label = if i == 0 {
                "composer".to_owned()
            } else {
                format!("cycle-{}", i - 1)
            };
            assert_eq!(
                row(cap.screen(&label), 39),
                footer(expected.str()),
                "{name} {label}"
            );
        }
        if let Some(q) = case.get("question") {
            for (i, expected) in fixture_rows(&fixture["questions"][q.str()], 120, &folder) {
                let expected = expected
                    .replace("{ws}", &folder)
                    .replace("{dashedRuleFullWidth}", &"╌".repeat(120));
                let actual = row(cap.screen("ask"), i).replace('\u{a0}', " ");
                // The first two cells of the live tool row blink until answered.
                if let Some(text) = expected
                    .strip_prefix("{blink}")
                    .or_else(|| expected.strip_prefix("● "))
                {
                    assert!(
                        actual == format!("● {text}") || actual == format!("  {text}"),
                        "{name} row {i}: {actual}"
                    );
                } else {
                    assert_eq!(actual, expected, "{name} row {i}");
                }
            }
        }
        let outcome = &fixture["outcomes"][case["outcome"].str()];
        for (i, expected) in fixture_rows(outcome, 120, &folder) {
            let actual = row(cap.screen("done"), i).replace('\u{a0}', " ");
            let expected = if shortcut && i == 39 {
                footer(fixture["entries"]["cycle"]["footers"][1].str())
            } else {
                footer(&expected)
            };
            assert_eq!(actual, expected, "{name} outcome row {i}");
        }
        let requests = mock.finish();
        assert_eq!(requests.len() as i64, case["requests"].integer(), "{name}");
        assert!(requests[0]["bodyUtf8"]
            .str()
            .contains("Plan mode is active"));
        for (i, (id, request)) in case["results"]
            .strings()
            .iter()
            .zip(&requests[1..])
            .enumerate()
        {
            let body = Json::parse(request["bodyUtf8"].str());
            // turn-keys-120x40.json, s-write-plan: the live plan reminder
            // follows the result until choice 2 switches to acceptEdits.
            let messages = body["messages"].array();
            let last = messages.last().unwrap();
            let planning = !shortcut || i + 2 < requests.len();
            assert_eq!(
                request["bodyUtf8"]
                    .str()
                    .matches("Plan mode is active")
                    .count(),
                usize::from(planning),
                "{name} {id}"
            );
            let result_message = if planning {
                assert_eq!(last["role"].str(), "system");
                assert!(last["content"][0]["text"]
                    .str()
                    .contains("Plan mode is active"));
                &messages[messages.len() - 2]
            } else {
                last
            };
            let result = &result_message["content"][0];
            assert_eq!(result["tool_use_id"].str(), id);
            assert_eq!(
                result["content"].str(),
                fixture["toolResults"][id.as_str()]
                    .str()
                    .replace("{ws}", &folder)
            );
        }
        assert_eq!(tree(&ws), case["files"].strings(), "{name}");
        let expected = if name.ends_with("edit-yes") {
            "one\n2\nthree\n"
        } else {
            original
        };
        assert_eq!(fs::read_to_string(notes).unwrap(), expected, "{name}");
        if name.ends_with("write-yes") {
            assert_eq!(fs::read_to_string(ws.join("new.txt")).unwrap(), "hello\n");
        }
    }
}
