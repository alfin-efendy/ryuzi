//! P17, S3/S4. Drive the shell through a pseudo console, then inspect the receiving
//! Provider, the workspace and the reopened Session (ADR 0026).
#![cfg(windows)]

mod common;

use common::mock::MockProvider;
use common::shell::{exit_by_ctrl_c_twice, keys, row, text, wait_for, Probe, PRODUCT, VERSION};
use std::fs;

const SIZE: (usize, usize) = (120, 40);

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn memory_lists_only_loaded_sources_and_closes_without_dispatch() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\repo\ws");
    probe.seed_profile(&[&ws]);
    let project = ws.join("AGENTS.md");
    fs::write(&project, "Project instructions.").unwrap();
    fs::write(probe.profile.join("AGENTS.md"), "User instructions.").unwrap();
    fs::write(
        probe.dir(r"home\repo\ws\.ryuzi\rules").join("layout.md"),
        "Keep tabs.",
    )
    .unwrap();
    fs::write(
        probe.dir(r"home\repo\ws\child").join("AGENTS.md"),
        "Child only.",
    )
    .unwrap();
    fs::write(
        probe.dir(r"home\other\.ryuzi\rules").join("outside.md"),
        "Private.",
    )
    .unwrap();
    let mock = MockProvider::start(&probe.dir("mock"), "Unused.");
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("memory", "/memory"),
        keys("open", &["Enter"]),
        wait_for("panel", "Project instructions"),
        keys("down", &["Down"]),
        wait_for("moved", "❯ Project instructions"),
        keys("close", &["Esc"]),
        wait_for("closed", "Closed memory"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let screen = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ],
    );
    assert_eq!(screen.exit_code(), 0);
    let panel = (0..SIZE.1)
        .map(|i| row(screen.screen("panel"), i))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(panel.contains("❯ User instructions"), "{panel}");
    assert!(
        panel.contains("./AGENTS.md") && panel.contains(r".ryuzi\rules\layout.md"),
        "{panel}"
    );
    assert!(
        !panel.contains("outside.md") && !panel.contains("child"),
        "{panel}"
    );
    assert!(mock.finish().is_empty());
    assert_eq!(
        fs::read_to_string(project).unwrap(),
        "Project instructions."
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn compact_changes_future_requests_and_survives_a_restart() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\repo\ws");
    probe.seed_profile(&[&ws]);
    let file = ws.join("AGENTS.md");
    fs::write(&file, "Keep this workspace instruction.").unwrap();
    fs::write(
        probe.dir(r"home\other").join("AGENTS.md"),
        "Other project only.",
    )
    .unwrap();
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:Reply one.",
            "--respond",
            "reply:Reply two.",
            "--respond",
            "reply:<analysis>Scratch data.</analysis><summary>Short version.</summary>",
            "--respond",
            "reply:Reply three.",
            "--respond",
            "reply:Reply four.",
        ],
    );
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("first", "First prompt."),
        keys("send1", &["Enter"]),
        wait_for("one", "Reply one."),
        text("second", "Second prompt."),
        keys("send2", &["Enter"]),
        wait_for("two", "Reply two."),
        text("compact", "/compact Keep the outcome."),
        keys("summarize", &["Enter"]),
        wait_for("compacted", "Compacted (ctrl+o to see full summary)"),
        text("third", "Third prompt."),
        keys("send3", &["Enter"]),
        wait_for("three", "Reply three."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    assert_eq!(
        probe.launch_with(&[], &ws, SIZE, &steps, &env).exit_code(),
        0
    );
    let mut steps = vec![
        wait_for("restored", "Reply three."),
        text("fourth", "Fourth prompt."),
        keys("send4", &["Enter"]),
        wait_for("four", "Reply four."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    assert_eq!(
        probe
            .launch_with(&["--continue"], &ws, SIZE, &steps, &env)
            .exit_code(),
        0
    );
    let bodies = mock
        .finish()
        .into_iter()
        .map(|r| serde_json::from_str::<serde_json::Value>(r["bodyUtf8"].str()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(bodies.len(), 5);
    let compact = &bodies[2];
    assert_eq!(compact["model"], bodies[1]["model"]);
    assert_eq!(compact["tools"], bodies[1]["tools"]);
    let messages = compact["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 6);
    assert_eq!(messages[0], bodies[1]["messages"][0]);
    assert_eq!(messages[3]["content"], "Second prompt.");
    assert_eq!(
        messages[4]["content"][0]["cache_control"]["type"],
        "ephemeral"
    );
    assert!(messages[5]["content"]
        .as_str()
        .unwrap()
        .contains("\nKeep the outcome.\n"));
    assert_eq!(compact.to_string().matches("Keep the outcome.").count(), 1);
    for body in &bodies[3..] {
        let messages = &body["messages"];
        assert!(messages[0]["content"]
            .as_str()
            .unwrap()
            .contains("Summary:\nShort version."));
        assert_eq!(messages[1]["role"], "system");
        assert_eq!(messages[1]["content"], serde_json::json!([]));
        assert_eq!(messages[2]["content"][0]["text"], "Reply two.");
        let prompts = messages[3]["content"].to_string();
        assert!(
            prompts.contains("Keep this workspace instruction.")
                && prompts.contains("Third prompt.")
        );
        for excluded in [
            "First prompt.",
            "Reply one.",
            "Second prompt.",
            "Keep the outcome.",
            "Scratch data.",
            "Other project only.",
            "/compact",
        ] {
            assert!(!body.to_string().contains(excluded), "{excluded}");
        }
    }
    assert!(bodies[4].to_string().contains("Reply three."));
    let root = probe.profile.join("projects");
    let journal = common::shell::tree(&root)
        .into_iter()
        .find(|s| s.ends_with(".jsonl"))
        .unwrap();
    let kept = fs::read_to_string(root.join(journal)).unwrap();
    assert!(
        kept.contains("First prompt.")
            && kept.contains("Short version.")
            && kept.contains("/compact Keep the outcome.")
    );
    assert!(!kept.contains("Scratch data."));
    assert_eq!(
        fs::read_to_string(file).unwrap(),
        "Keep this workspace instruction."
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn context_counts_only_loaded_files_without_entering_a_turn() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\ctx");
    probe.seed_profile(&[&ws]);
    fs::write(ws.join("AGENTS.md"), "Count this file.").unwrap();
    fs::write(
        probe.dir(r"home\ctx\child").join("AGENTS.md"),
        "Child only.",
    )
    .unwrap();
    let mock = MockProvider::start(&probe.dir("mock"), "Unused.");
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("memory", "/memory"),
        keys("open", &["Enter"]),
        wait_for("panel", "Project instructions"),
        keys("esc", &["Esc"]),
        wait_for("closed", "Closed memory"),
        text("context", "/context"),
        keys("count-total", &["Enter"]),
        wait_for("collapsed", "/context all to expand"),
        text("context-all", "/context all"),
        keys("count", &["Enter"]),
        wait_for("counts", "AGENTS.md: 12 tokens"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    let requests = mock.finish();
    assert!(requests
        .iter()
        .all(|r| r["path"].str() == "/v1/messages/count_tokens"));
    let bodies = requests
        .iter()
        .map(|r| r["bodyUtf8"].str())
        .collect::<Vec<_>>();
    assert_eq!(
        bodies
            .iter()
            .filter(|b| b.contains("Count this file."))
            .count(),
        1
    );
    let counted = bodies
        .iter()
        .filter_map(|body| {
            let request: serde_json::Value = serde_json::from_str(body).unwrap();
            let tools = request["tools"].as_array()?;
            (tools.len() == 1).then(|| tools[0]["name"].as_str().unwrap().to_owned())
        })
        .collect::<Vec<_>>();
    assert!(bodies.iter().any(|body| body.contains("\"Read\"")));
    for tool in ["WebFetch", "WebSearch"] {
        assert_eq!(
            counted.iter().filter(|name| *name == tool).count(),
            1,
            "{counted:?}"
        );
    }
    for excluded in ["Child only.", "Closed memory", "/memory", "/context all"] {
        assert!(!bodies.iter().any(|b| b.contains(excluded)), "{excluded}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_incomplete_summary_leaves_the_original_history_intact() {
    let probe = Probe::new();
    let ws = probe.dir("home/work");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:Original reply.",
            "--respond",
            "reply:<analysis>Internal fragment.</analysis><summary>unfinished",
            "--respond",
            "reply:Next reply.",
        ],
    );
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("first", "Original prompt."),
        keys("submit", &["Enter"]),
        wait_for("first reply", "Original reply."),
        text("compact", "/compact"),
        keys("send", &["Enter"]),
        wait_for("failed", "No usable summary returned."),
        text("next", "Next prompt."),
        keys("again", &["Enter"]),
        wait_for("next reply", "Next reply."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    let requests = mock.finish();
    assert_eq!(requests.len(), 3);
    let next = requests[2]["bodyUtf8"].str();
    assert!(next.contains("Original prompt.") && next.contains("Original reply."));
    assert!(!next.contains("Internal fragment.") && !next.contains("unfinished"));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn empty_compaction_is_local_and_does_not_create_a_summary() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\empty");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Only reply.");
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("empty", "/compact"),
        keys("send", &["Enter"]),
        wait_for("empty-notice", "No messages to compact"),
        text("first", "First prompt."),
        keys("submit", &["Enter"]),
        wait_for("done", "Only reply."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    let requests = mock.finish();
    assert_eq!(requests.len(), 1);
    let body = requests[0]["bodyUtf8"].str();
    assert!(body.contains("First prompt."));
    assert!(!body.contains("/compact"));
    let root = probe.profile.join("projects");
    let saved = common::shell::tree(&root)
        .into_iter()
        .filter(|file| file.ends_with(".jsonl"))
        .map(|file| fs::read_to_string(root.join(file)).unwrap())
        .collect::<String>();
    assert!(saved.contains("/compact") && saved.contains("No messages to compact"));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn context_preserves_conversation_roles_without_local_commands() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\conversation");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Visible answer.");
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("first", "A distinct question."),
        keys("submit", &["Enter"]),
        wait_for("answer", "Visible answer."),
        text("count", "/context"),
        keys("send-count", &["Enter"]),
        wait_for("report", "/context all to expand"),
        text("expand", "/context all"),
        keys("send-expand", &["Enter"]),
        wait_for("expanded", "Memory files · /memory"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ],
    );
    assert_eq!(cap.exit_code(), 0);
    let requests = mock.finish();
    let history = requests
        .iter()
        .filter(|r| {
            r["path"].str() == "/v1/messages/count_tokens"
                && r["bodyUtf8"].str().contains("A distinct question.")
        })
        .collect::<Vec<_>>();
    assert_eq!(history.len(), 2);
    for r in history {
        let body = r["bodyUtf8"].str();
        assert!(!body.contains("/context"));
        let request: serde_json::Value = serde_json::from_str(body).unwrap();
        let messages = request["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0]["role"], "user");
        assert_eq!(messages[1]["role"], "assistant");
        assert!(messages[1]["content"]
            .to_string()
            .contains("Visible answer."));
    }
}
