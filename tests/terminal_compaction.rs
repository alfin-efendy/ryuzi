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
    let mut probe = Probe::new();
    // Use the home-relative profile from the fixture, independent of the test root's length.
    probe.profile = probe.dir(r"home\profile");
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
    let rows = screen.screen("panel");
    assert_eq!(row(rows, 33), "  Memory");
    assert_eq!(
        row(rows, 35),
        "  ❯ User instructions      Saved in ~/profile/AGENTS.md"
    );
    assert_eq!(
        row(rows, 36),
        "    Project instructions   Saved in ./AGENTS.md"
    );
    assert_eq!(row(rows, 37), r"    .ryuzi\rules\layout.md");
    assert_eq!(
        row(rows, 39),
        "  ↑/↓ to navigate · Enter to select · Esc to close"
    );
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
fn long_memory_files_scroll_without_changing_the_source() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\long");
    probe.seed_profile(&[&ws]);
    let file = ws.join("AGENTS.md");
    let original = (1..=200)
        .map(|n| format!("Line {n:03}.\n"))
        .collect::<String>();
    fs::write(&file, &original).unwrap();
    let mock = MockProvider::start(&probe.dir("mock"), "Unused.");
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("memory", "/memory"),
        keys("open", &["Enter"]),
        wait_for("panel", "Project instructions"),
        keys("inspect", &["Enter"]),
        wait_for("first", "Line 001."),
        keys("advance", &["PageDown"]),
        wait_for("middle", "Line 030."),
        keys("end", &["End"]),
        wait_for("last", "Line 200."),
        keys("home", &["Home"]),
        wait_for("start", "Line 001."),
        keys("back", &["Esc"]),
        wait_for("list", "Enter to select"),
        keys("dismiss", &["Esc"]),
        wait_for("closed", "Closed memory"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let screen = probe.launch_with(
        &[],
        &ws,
        (80, 24),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    assert_eq!(screen.exit_code(), 0);
    for step in ["first", "middle", "last", "start"] {
        assert!(row(screen.screen(step), 23).contains("Esc to go back"));
    }
    assert_eq!(row(screen.screen("last"), 22), "  Line 200.");
    assert!(mock.finish().is_empty());
    assert_eq!(fs::read_to_string(file).unwrap(), original);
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
            "reply:Here you go. <analysis>Scratch data.</analysis> <summary>Short version.</summary> End note.",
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
    let first = probe.launch_with(&[], &ws, SIZE, &steps, &env);
    assert_eq!(first.exit_code(), 0);
    let compacted = first.screen("compacted");
    // compact-120x40 rows 22–23. The first prompt starts on row 6 here
    // instead of row 10 because the comparator's startup notice is absent.
    assert_eq!(row(compacted, 6), "❯ First prompt.");
    let drawn = (0..SIZE.1).map(|i| row(compacted, i)).collect::<Vec<_>>();
    assert_eq!(
        row(compacted, 18),
        "❯ /compact Keep the outcome.",
        "{drawn:#?}"
    );
    assert_eq!(
        row(compacted, 19),
        "  ⎿  Compacted (ctrl+o to see full summary)"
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
    let received = mock.finish();
    let bodies = received
        .iter()
        .map(|r| serde_json::from_str::<serde_json::Value>(r["bodyUtf8"].str()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(bodies.len(), 5);
    let compact = &bodies[2];
    assert_eq!(compact["model"], bodies[1]["model"]);
    assert_eq!(compact["tools"], bodies[1]["tools"]);
    let messages = compact["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 6);
    let roles = |body: &serde_json::Value| {
        body["messages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|message| message["role"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(compact["stream"], true);
    assert_eq!(
        roles(compact),
        ["user", "system", "assistant", "user", "assistant", "user"]
    );
    assert_eq!(
        &messages[..3],
        &bodies[1]["messages"].as_array().unwrap()[..3]
    );
    let mut prefix = serde_json::to_string(&messages[..3]).unwrap();
    assert_eq!(prefix.pop(), Some(']'));
    for request in &received[1..=2] {
        assert!(request["bodyUtf8"]
            .str()
            .contains(&format!(r#""messages":{prefix},"#)));
    }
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
    assert_eq!(
        roles(&bodies[3]),
        ["user", "system", "assistant", "user", "system"]
    );
    assert_eq!(
        roles(&bodies[4]),
        [
            "user",
            "system",
            "assistant",
            "user",
            "system",
            "assistant",
            "user"
        ]
    );
    for body in &bodies[3..] {
        let messages = &body["messages"];
        assert!(messages[0]["content"]
            .as_str()
            .unwrap()
            .contains("Here you go.  Summary:\nShort version. End note."));
        assert!(messages[0]["content"]
            .as_str()
            .unwrap()
            .contains("Full transcript: "));
        // Effort is a request option in this adapter, never a message field.
        for i in [1, 4] {
            assert!(messages[i].get("output_config").is_none());
        }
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
            && kept.contains(r"Here you go.  Summary:\nShort version. End note.")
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
    let mut probe = Probe::new();
    probe.profile = probe.dir(r"home\profile");
    let ws = probe.dir(r"home\project\ctx");
    probe.seed_profile(&[&ws]);
    let sources = [
        (probe.profile.join("AGENTS.md"), "User file."),
        (probe.home.join(r"project\AGENTS.md"), "Parent file."),
        (ws.join("AGENTS.md"), "Count this file."),
        (
            probe.dir(r"home\project\ctx\.ryuzi\rules").join("style.md"),
            "Project rule.",
        ),
        (ws.join("AGENTS.local.md"), "Local file."),
    ];
    for (file, message) in &sources {
        fs::write(file, message).unwrap();
    }
    fs::write(
        probe.dir(r"home\profile\skills\example").join("SKILL.md"),
        "A local skill.",
    )
    .unwrap();
    fs::write(
        probe.dir(r"home\project\ctx\child").join("AGENTS.md"),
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
    let lines = |step| {
        (0..SIZE.1)
            .map(|i| row(cap.screen(step), i))
            .collect::<Vec<_>>()
    };
    let collapsed = lines("collapsed");
    let grid = [
        "     ⛀ ⛀ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   Opus 5.5",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   claude-opus-5-5",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   96/400k tokens (<0.1%)",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   Estimated tokens by category",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   ⛁ System prompt: 36 (<0.1%)",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   ⛁ Memory files: 60 (<0.1%)",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶   ⛶ Free space: 399.9k (100%)",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶",
        "     ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶ ⛶",
        "",
        "     Reference window: 400k tokens",
        "",
    ];
    let summary = [
        "     5 memory files · 1 skill",
        "     /context all to expand",
    ];
    let expected = [grid.as_slice(), &summary].concat();
    assert!(
        collapsed
            .windows(expected.len())
            .any(|rows| rows == expected),
        "{collapsed:#?}"
    );
    let expanded = lines("counts");
    let expected = [
        "     Reference window: 400k tokens",
        "",
        "     Deferred tools",
        "     NotebookEdit: 0 tokens",
        "     WebFetch: 0 tokens",
        "     WebSearch: 0 tokens",
        "",
        "     Memory files · /memory",
        r"     ├ ~\profile\AGENTS.md: 12 tokens",
        r"     ├ ~\project\AGENTS.md: 12 tokens",
        "     ├ AGENTS.md: 12 tokens",
        r"     ├ .ryuzi\rules\style.md: 12 tokens",
        "     └ AGENTS.local.md: 12 tokens",
        "     5 memory files · 1 skill",
    ];
    assert!(
        expanded
            .windows(expected.len())
            .any(|rows| rows == expected),
        "{expanded:#?}"
    );
    let requests = mock.finish();
    assert!(requests
        .iter()
        .all(|r| r["path"].str() == "/v1/messages/count_tokens"));
    let bodies = requests
        .iter()
        .map(|r| r["bodyUtf8"].str())
        .collect::<Vec<_>>();
    for (_, source) in &sources {
        assert_eq!(
            bodies.iter().filter(|b| b.contains(source)).count(),
            1,
            "{source}"
        );
    }
    let mut counts = [0; 4];
    for body in &bodies {
        let request: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(request["model"], "claude-opus-5-5");
        assert_eq!(request["messages"].as_array().unwrap().len(), 1);
        assert_eq!(request["messages"][0]["role"], "user");
        let tools = request["tools"].as_array().map_or(0, Vec::len);
        let category = match tools {
            0 if sources.iter().any(|(_, s)| body.contains(s)) => 0,
            0 if body.contains("foo") => 1,
            0 => 2,
            _ => 3,
        };
        counts[category] += 1;
    }
    assert_eq!(counts, [5, 1, 3, 4]);
    let counted = bodies
        .iter()
        .filter_map(|body| {
            let request: serde_json::Value = serde_json::from_str(body).unwrap();
            let tools = request["tools"].as_array()?;
            (tools.len() == 1).then(|| tools[0]["name"].as_str().unwrap().to_owned())
        })
        .collect::<Vec<_>>();
    assert!(bodies.iter().any(|body| body.contains("\"Read\"")));
    for tool in ["NotebookEdit", "WebFetch", "WebSearch"] {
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
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:Only reply.",
            "--respond",
            "reply:Next reply.",
        ],
    );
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
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let cap = probe.launch_with(&[], &ws, SIZE, &steps, &env);
    assert_eq!(cap.exit_code(), 0);
    let mut again = vec![
        wait_for("reopened", "No messages to compact"),
        text("next", "Second prompt."),
        keys("submit", &["Enter"]),
        wait_for("submitted", "Next reply."),
    ];
    again.extend(exit_by_ctrl_c_twice());
    let resumed = probe.launch_with(&["--continue"], &ws, SIZE, &again, &env);
    assert_eq!(resumed.exit_code(), 0);
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let next = requests[1]["bodyUtf8"].str();
    assert!(
        next.contains("Second prompt.")
            && !next.contains("/compact")
            && !next.contains("No messages to compact")
    );
    let body = requests[0]["bodyUtf8"].str();
    assert!(body.contains("First prompt."));
    assert!(!body.contains("/compact"));
    let root = probe.profile.join("projects");
    let saved = common::shell::tree(&root)
        .into_iter()
        .filter(|file| file.ends_with(".jsonl"))
        .map(|file| fs::read_to_string(root.join(file)).unwrap())
        .collect::<String>();
    let entries = saved
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert!(entries
        .iter()
        .all(|entry| entry["subtype"] != "compact_boundary"));
    let notices = entries
        .iter()
        .filter(|e| e["subtype"] == "local_command" && e["line"] == "/compact")
        .collect::<Vec<_>>();
    assert_eq!(notices.len(), 1);
    assert_eq!(
        notices[0]["result"],
        serde_json::json!(["Error: No messages to compact"])
    );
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

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn compact_before_the_first_reopened_prompt_closes_a_killed_action_once() {
    let probe = Probe::new();
    let ws = probe.dir(r"home\killed");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let action = root.join("action.sse");
    fs::write(
        &action,
        common::mock::tool_use_script(
            "msg_unfinished",
            "toolu_unfinished",
            "Bash",
            r#"{"command":"mkdir marker","description":"Create a marker directory"}"#,
        ),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        &root,
        &[
            "--queue-events",
            action.to_str().unwrap(),
            "--reply",
            "<summary>Nothing was executed.</summary>",
        ],
    );
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let first = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("request", "First exchange."),
        keys("ask", &["Enter"]),
        wait_for("pending", "Do you want to proceed?"),
        common::shell::terminate("kill before consent"),
    ];
    assert_eq!(
        probe.launch_with(&[], &ws, SIZE, &first, &env).exit_code(),
        1
    );

    // An early kill can trigger classic fallback. Pin the renderer so this also
    // checks the interrupted transcript when a slower host had already disarmed it.
    probe.write_settings(r#"{"tui":"default"}"#);
    let mut second = vec![
        wait_for("restored call", "No result recorded for 1 call"),
        text("compact", "/compact"),
        keys("start", &["Enter"]),
        wait_for("done", "Compacted (ctrl+o to see full summary)"),
        text("after", "After compaction."),
        keys("send", &["Enter"]),
        wait_for("reply", "Nothing was executed."),
    ];
    second.extend(exit_by_ctrl_c_twice());
    assert_eq!(
        probe
            .launch_with(&["--continue"], &ws, SIZE, &second, &env)
            .exit_code(),
        0
    );

    let mut third = vec![
        wait_for("restored answer", "Nothing was executed."),
        text("later", "After restart."),
        keys("send", &["Enter"]),
        wait_for("submitted", "After restart."),
    ];
    third.extend(exit_by_ctrl_c_twice());
    assert_eq!(
        probe
            .launch_with(&["--continue"], &ws, SIZE, &third, &env)
            .exit_code(),
        0
    );
    let received = mock.finish();
    assert_eq!(received.len(), 4);
    let messages = |n: usize| {
        serde_json::from_str::<serde_json::Value>(received[n]["bodyUtf8"].str()).unwrap()
            ["messages"]
            .clone()
    };
    let before = messages(1).to_string();
    assert_eq!(before.matches("toolu_unfinished").count(), 2);
    assert_eq!(before.matches("No response requested.").count(), 1);
    let live = messages(2);
    let resumed = messages(3);
    assert_eq!(
        &live.as_array().unwrap()[..3],
        &resumed.as_array().unwrap()[..3]
    );
    for body in [live, resumed] {
        assert!(body[0]["content"]
            .as_str()
            .unwrap()
            .contains("Summary:\nNothing was executed."));
        assert_eq!(body[2]["content"][0]["text"], "No response requested.");
        let sent = body.to_string();
        assert!(!sent.contains("toolu_unfinished") && !sent.contains("First exchange."));
        assert_eq!(sent.matches("No response requested.").count(), 1);
    }
    assert!(!ws.join("marker").exists());
}
