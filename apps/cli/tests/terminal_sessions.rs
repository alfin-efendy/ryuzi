//! The shell's Session options on a Windows pseudo console, driven through `tools/conpty-capture`
//! and checked against fixtures after Ryuzi's identity substitutions (seams S2 and S4): a
//! new Session named by `--session-id`, the exit's resume hint in both renderers, and the launches
//! refused before the shell opens, which leave the console named.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::path::Path;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    acting, assert_restored, assert_rows, assert_screen, cell_width, exit_by_ctrl_c_twice,
    fixture_rows, keys, quick, resize, row, sleep, substitute, text, tree, wait_exit, wait_for,
    wait_for_rows, wait_gone, Capture, Probe, Step, COMMAND, CONSENT_QUIET_MS, LOGO, PRODUCT,
    VERSION,
};

const SIZE: (usize, usize) = (120, 40);
/// The Model the fixtures' main requests name, given through `ANTHROPIC_MODEL` (ADR 0020).
const MODEL: &str = "claude-opus-5-5";
/// The classic settings file, as /tui classic leaves it.
const CLASSIC: &str = "{\n  \"theme\": \"auto\",\n  \"tui\": \"default\"\n}\n";
/// A `--session-id` that is not a UUID, refused in every mode (chunk-8wnzpmd9.js, static
/// reading), with print mode's line (fixtures/sessions/print-session-id.json).
const INVALID_SESSION_ID: &str = "Error: Invalid session ID. Must be a valid UUID.";
const U: &str = "3b9c2f4e-8a1d-4c6b-9e7f-1a2b3c4d5e6f";
const CHILD: &str = "e9c23c58-393d-48a8-b097-0575f7314fcc";

/// The composer, `prompt` and Enter once it is drawn, the reply, then Ctrl+C twice.
fn prompt_steps(prompt: &str, reply: &str) -> Vec<Step> {
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", prompt),
        wait_for("typed", prompt),
        keys("send", &["Enter"]),
        wait_for("reply", reply),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    steps
}

fn rewind_launch(probe: &Probe, both: bool) -> (MockProvider, Capture) {
    use common::mock::{text_script, tool_use_script};
    use serde_json::json;
    let ws = probe.dir(r"home\ws-a");
    probe.seed_profile(&[&ws]);
    probe.write_settings(r#"{"permissions":{"allow":["Edit","Write","Read"]}}"#);
    let notes = ws.join("notes.txt");
    let new = ws.join("new.txt");
    fs::write(&notes, "line one\nline two\nline three\n").unwrap();
    let created = "new file line 1\nnew file line 2\n";
    let scripts = [
        text_script("msg_1", "Alpha reply."),
        tool_use_script(
            "msg_2",
            "toolu_p26_0002",
            "Edit",
            &json!({"file_path":notes,"old_string":"line two","new_string":"line 2 edited"})
                .to_string(),
        ),
        text_script("msg_3", "Bravo reply."),
        tool_use_script(
            "msg_4",
            "toolu_p26_0004",
            "Write",
            &json!({"file_path":new,"content":created}).to_string(),
        ),
        text_script("msg_5", "Charlie reply."),
        text_script("msg_6", "Echo reply."),
        text_script("msg_7", "Foxtrot reply."),
        text_script("msg_8", "Golf reply."),
    ];
    let dir = probe.dir("queue");
    let mut args = Vec::new();
    for (i, script) in scripts.iter().enumerate() {
        let file = dir.join(format!("{i}.sse"));
        fs::write(&file, script).unwrap();
        args.extend([
            "--queue-events".to_owned(),
            file.to_string_lossy().into_owned(),
        ]);
    }
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&probe.dir("mock"), &args);
    let mut steps = vec![wait_for("composer", MODEL)];
    for (prompt, reply) in [
        ("Alpha topic.", "Alpha reply."),
        ("Edit the notes.", "Bravo reply."),
        ("Write a new file.", "Charlie reply."),
    ] {
        steps.extend([
            text(prompt, prompt),
            keys("send", &["Enter"]),
            wait_for(reply, reply),
        ]);
    }
    steps.extend([
        text("command", "/rewind"),
        keys("open", &["Enter"]),
        wait_for("picker", "(current)"),
        keys("choose", if both { &["Up", "Up"] } else { &["Up"] }),
        keys("confirm", &["Enter"]),
        wait_for("confirmation", "Restore code and conversation"),
    ]);
    if !both {
        steps.push(keys("conversation", &["Down"]));
    }
    steps.extend([
        keys("restored", &["Enter"]),
        keys("edit draft", &["Backspace"]),
        keys("clear draft", &["Backspace"; 24]),
        text("replacement", "After restore."),
        keys("submit", &["Enter"]),
        wait_for("next", "Echo reply."),
        text("again", "/rewind"),
        keys("reopen", &["Enter"]),
        wait_for("new list", "(current)"),
        keys("cancel", &["Esc"]),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &ws, SIZE, &steps, &environment(&mock));
    assert_eq!(capture.exit_code(), 0);
    (mock, capture)
}

fn rewind_screen(
    capture: &Capture,
    fixture: &Json,
    launch: usize,
    label: &str,
    step: usize,
    shifted: bool,
) {
    let Json::Object(rows) = &fixture["launches"][launch]["steps"][step]["rows"] else {
        unreachable!()
    };
    let screen = capture.screen(label);
    for (key, expected) in rows {
        let Ok(mut at) = key.parse::<usize>() else {
            continue;
        };
        let expected = expected
            .str()
            .replace("{topRuleFullWidth}", &"▔".repeat(120))
            .replace("{ruleFullWidth}", &"─".repeat(120));
        if label == "history" && matches!(at, 1..=3 | 39) {
            continue;
        }
        if shifted {
            match at {
                1..=3 | 39 => continue,
                6..=35 => at -= 4,
                _ => {}
            }
        }
        if expected.contains("{age}") {
            assert!(row(screen, at).starts_with("  │ ("));
        } else if expected.contains("{verb}") {
            assert!(row(screen, at).starts_with("✻ Worked for "));
        } else {
            assert_eq!(
                row(screen, at).replace('\u{a0}', " "),
                expected.replace('\u{a0}', " "),
                "{label}, row {at}"
            );
        }
    }
}

fn rewind_requests(mock: &MockProvider) -> Vec<serde_json::Value> {
    mock.log()
        .iter()
        .filter(|r| r["type"].str() == "request")
        .map(|r| serde_json::from_str(r["bodyUtf8"].str()).unwrap())
        .collect()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn paste_history_keeps_only_surviving_placeholders() {
    use common::shell::{keys_apart, paste, raw};
    let fixture = common::fixture("terminal/paste-placeholder-keys-classic-120x40.json");
    let input = fixture["before"]["input"].array();
    for case in ["pl-bs-start", "pl-del-start", "pl-bs-end", "pl-del-end"] {
        let edge = &fixture["expected"]["edges"][case];
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        probe.write_settings(CLASSIC);
        let mock = MockProvider::start(&probe.dir("mock"), "EDGE_DONE");
        let mut steps = vec![
            wait_for("composer", MODEL),
            text("left", input[0]["text"].str()),
            paste("paste", input[1]["paste"].str()),
            text("right", input[2]["text"].str()),
        ];
        for (step, label) in edge["steps"]
            .array()
            .iter()
            .zip(["move", "edge", "edit", "send"])
        {
            let input = &step["input"];
            steps.push(if let Some(bytes) = input.get("raw") {
                raw(label, bytes.str())
            } else {
                let names = input["keys"].strings();
                keys_apart(
                    label,
                    &names.iter().map(String::as_str).collect::<Vec<_>>(),
                    25,
                )
            });
        }
        steps.push(wait_for("reply", "EDGE_DONE"));
        steps.extend(exit_by_ctrl_c_twice());
        probe.launch_with(&[], &ws, SIZE, &steps, &environment(&mock));
        let history = probe.history();
        assert_eq!(history.len(), 1);
        let expected = &edge["history"];
        assert_eq!(history[0]["display"], expected["display"], "{case}");
        let contents = match &expected["pastedContents"] {
            Json::String(_) => &fixture["expected"]["files"]["pastedContents"],
            empty => empty,
        };
        assert_eq!(&history[0]["pastedContents"], contents, "{case}");
        let requests = rewind_requests(&mock);
        assert_eq!(requests.len(), 1);
        let sent = requests[0]["messages"][0]["content"][1]["text"]
            .as_str()
            .unwrap();
        let normalized = match sent.split_once("<pasted_content id=\"") {
            Some((_, rest)) => sent.replace(rest.split('"').next().unwrap(), "{pasteId}"),
            None => sent.to_owned(),
        };
        assert_eq!(
            normalized,
            edge["requests"]["messages[0].content[1]"]["text"].str(),
            "{case}"
        );
    }
}

/// sessions/rewind-conversation-120x40.json, launch 1. ADR 0025 omits the four
/// auto-mode rows, so transcript rows above the composer move up four places.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn rewind_conversation_keeps_files_and_branches_on_the_next_prompt() {
    use common::shell::{assert_drawn_cursor, assert_rows};
    use serde_json::{json, Value};

    let probe = Probe::new();
    let (mock, capture) = rewind_launch(&probe, false);
    let ws = probe.dir(r"home\ws-a");
    let notes = ws.join("notes.txt");
    let new = ws.join("new.txt");
    let created = "new file line 1\nnew file line 2\n";
    let fixture = common::fixture("sessions/rewind-conversation-120x40.json");
    let check = |label: &str, step: usize| {
        rewind_screen(&capture, &fixture, 0, label, step, (3..=4).contains(&step))
    };
    check("confirmation", 1);
    check("conversation", 2);
    check("restored", 3);
    let restored = capture.screen("restored");
    assert!(row(restored, 1).contains(&format!("{PRODUCT} v{VERSION}")));
    assert!(row(restored, 2).contains(MODEL));
    assert!(row(restored, 3).ends_with(r"~\ws-a"));
    for at in 24..36 {
        assert_eq!(row(restored, at), "");
    }
    assert_drawn_cursor(restored, 37, 19, "restored draft");
    assert_rows(
        capture.screen("edit draft"),
        &[(37, "❯\u{a0}Write a new file".into())],
        "cursor at end",
    );
    check("next", 4);
    check("new list", 5);
    assert_eq!(
        fs::read_to_string(&notes).unwrap(),
        "line one\nline 2 edited\nline three\n"
    );
    assert_eq!(fs::read_to_string(&new).unwrap(), created);

    let requests = rewind_requests(&mock);
    assert_eq!(requests.len(), 6);
    let messages = requests[5]["messages"].as_array().unwrap();
    let prior = requests[4]["messages"].as_array().unwrap();
    // The fixture includes the environment system message following the first prompt.
    assert_eq!(messages.len(), 8);
    assert_eq!(messages[..7], prior[..7]);
    assert_eq!(
        messages
            .iter()
            .map(|m| m["role"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "user",
            "system",
            "assistant",
            "user",
            "assistant",
            "user",
            "assistant",
            "user"
        ]
    );
    for (msg, needle) in messages.iter().zip([
        "Alpha topic.",
        "system",
        "Alpha reply.",
        "Edit the notes.",
        "toolu_p26_0002",
        "toolu_p26_0002",
        "Bravo reply.",
        "After restore.",
    ]) {
        assert!(msg.to_string().contains(needle), "{msg}");
    }
    assert_eq!(messages[7]["content"][0]["text"], "After restore.");
    assert_eq!(messages[7]["content"].as_array().unwrap().len(), 1);
    for absent in ["Write a new file.", "toolu_p26_0004", "Charlie reply."] {
        assert!(!requests[5]["messages"].to_string().contains(absent));
    }

    let kept = journals(&probe);
    assert_eq!(kept.len(), 1);
    let raw = fs::read_to_string(probe.profile.join("projects").join(&kept[0])).unwrap();
    let records: Vec<Value> = raw
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let chain: Vec<_> = records.iter().filter(|r| r.get("uuid").is_some()).collect();
    let removed = chain
        .iter()
        .position(|r| r["message"]["content"] == "Write a new file.")
        .unwrap();
    let parent = chain[removed - 1];
    assert_eq!(parent["subtype"], "turn_duration");
    assert_eq!(chain[removed]["parentUuid"], parent["uuid"]);
    assert!(chain[removed + 1].to_string().contains("toolu_p26_0004"));
    assert!(chain[removed + 2].to_string().contains("toolu_p26_0004"));
    assert!(chain[removed + 3].to_string().contains("Charlie reply."));
    assert_eq!(chain[removed + 4]["subtype"], "turn_duration");
    let next = chain[removed + 5];
    assert_eq!(next["message"]["content"], "After restore.");
    assert_eq!(next["parentUuid"], parent["uuid"]);
    assert_eq!(chain[removed + 6]["parentUuid"], next["uuid"]);
    assert!(chain[removed + 6].to_string().contains("Echo reply."));
    assert_eq!(chain[removed + 7]["subtype"], "turn_duration");
    let session = next["sessionId"].as_str().unwrap();
    let pos = records.iter().position(|r| r == next).unwrap();
    let mut last = records[pos + 1].clone();
    last.as_object_mut().unwrap().remove("crc");
    assert_eq!(
        last,
        json!({"type":"last-prompt","leafUuid":"00000000-0000-0000-0000-000000000000",
        "explicit":true,"sessionId":session})
    );
    let snapshots: Vec<_> = records
        .iter()
        .filter(|r| r["type"] == "file-history-snapshot")
        .collect();
    assert_eq!(snapshots.len(), 4);
    assert_eq!(snapshots[3]["messageId"], next["uuid"]);
    let files = &snapshots[3]["snapshot"]["trackedFileBackups"];
    assert_eq!(
        files["notes.txt"],
        snapshots[2]["snapshot"]["trackedFileBackups"]["notes.txt"]
    );
    assert_eq!(files["notes.txt"]["version"], 2);
    assert_eq!(files["new.txt"]["version"], 2);
    let backups = probe.profile.join("file-history").join(session);
    assert_eq!(fs::read_dir(&backups).unwrap().count(), 3);
    assert_eq!(
        fs::read_to_string(backups.join(files["new.txt"]["backupFileName"].as_str().unwrap()))
            .unwrap(),
        created
    );
}

/// sessions/rewind-both-120x40.json, including the snapshot of the new branch.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn rewind_both_restores_the_files_and_branches() {
    use serde_json::Value;
    let probe = Probe::new();
    let (mock, capture) = rewind_launch(&probe, true);
    let fixture = common::fixture("sessions/rewind-both-120x40.json");
    for (step, label) in ["choose", "confirmation", "restored", "next", "new list"]
        .into_iter()
        .enumerate()
    {
        rewind_screen(
            &capture,
            &fixture,
            0,
            label,
            step + 1,
            matches!(step, 2 | 3),
        );
    }
    let ws = probe.dir(r"home\ws-a");
    let original = "line one\nline two\nline three\n";
    assert_eq!(fs::read_to_string(ws.join("notes.txt")).unwrap(), original);
    assert!(!ws.join("new.txt").exists());
    let requests = rewind_requests(&mock);
    assert_eq!(requests.len(), 6);
    let messages = requests[5]["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 4);
    assert_eq!(
        messages[..3],
        requests[1]["messages"].as_array().unwrap()[..3]
    );
    assert_eq!(messages[3]["content"][0]["text"], "After restore.");
    let raw =
        fs::read_to_string(probe.profile.join("projects").join(&journals(&probe)[0])).unwrap();
    let records: Vec<Value> = raw
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let user = |s: &str| {
        records
            .iter()
            .find(|r| r["message"]["content"] == s)
            .unwrap()
    };
    let next = user("After restore.");
    assert_eq!(next["parentUuid"], user("Edit the notes.")["parentUuid"]);
    let snapshot = records
        .iter()
        .find(|r| r["type"] == "file-history-snapshot" && r["messageId"] == next["uuid"])
        .unwrap();
    let files = &snapshot["snapshot"]["trackedFileBackups"];
    assert_eq!(files["notes.txt"]["version"], 3);
    assert_eq!(files["new.txt"]["version"], 2);
    assert!(files["new.txt"]["backupFileName"].is_null());
    let dir = probe
        .profile
        .join("file-history")
        .join(next["sessionId"].as_str().unwrap());
    let name = files["notes.txt"]["backupFileName"].as_str().unwrap();
    assert!(name.ends_with("@v3"));
    assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), original);
    assert_eq!(fs::read_dir(dir).unwrap().count(), 3);
}

/// sessions/rewind-reopen-120x40.json. Both branches survive --resume and --continue.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn rewind_reopen_keeps_the_branch_on_resume_and_continue() {
    let fixture = common::fixture("sessions/rewind-reopen-120x40.json");
    for first in [0, 2] {
        let probe = Probe::new();
        let (mock, _) = rewind_launch(&probe, first == 2);
        let ws = probe.dir(r"home\ws-a");
        let kept = journals(&probe);
        let id = Path::new(&kept[0]).file_stem().unwrap().to_str().unwrap();
        for (i, (args, prompt, reply)) in [
            (vec!["--resume", id], "After resume.", "Foxtrot reply."),
            (vec!["--continue"], "After continue.", "Golf reply."),
        ]
        .into_iter()
        .enumerate()
        {
            let mut steps = vec![
                wait_for(
                    "history",
                    if i == 0 {
                        "Echo reply."
                    } else {
                        "Foxtrot reply."
                    },
                ),
                text("command", "/rewind"),
                quick(keys("open-panel", &["Enter"])),
                wait_for("panel", "(current)"),
                keys("cancel", &["Esc"]),
                text("prompt", prompt),
                keys("send", &["Enter"]),
                wait_for("reply", reply),
            ];
            steps.extend(exit_by_ctrl_c_twice());
            let capture = probe.launch_with(&args, &ws, SIZE, &steps, &environment(&mock));
            assert_eq!(capture.exit_code(), 0);
            let launch = first + i;
            rewind_screen(
                &capture,
                &fixture,
                launch,
                "panel",
                usize::from(launch != 3),
                false,
            );
            let screen = capture.screen("history");
            for at in 0..40 {
                assert!(!row(screen, at).contains("Charlie reply."));
                assert!(!row(screen, at).contains("Write a new file."));
            }
            if launch != 3 {
                rewind_screen(&capture, &fixture, launch, "history", 0, false);
            }
            let requests = rewind_requests(&mock);
            assert_eq!(requests.len(), 7 + i);
            let previous = requests[5 + i]["messages"].as_array().unwrap();
            let messages = requests[6 + i]["messages"].as_array().unwrap();
            assert_eq!(messages.len(), previous.len() + 2);
            // Compare the fixture's roles and blocks across processes. Request-specific
            // environment and cache metadata can differ between launches.
            for (now, then) in messages.iter().zip(previous) {
                assert_eq!(now["role"], then["role"]);
            }
            assert!(messages[0].to_string().contains("Alpha topic."));
            assert_eq!(messages[1]["role"], "system");
            assert!(messages[2].to_string().contains("Alpha reply."));
            if first == 0 {
                assert!(messages[3].to_string().contains("Edit the notes."));
                assert_eq!(messages[4]["content"][0]["id"], "toolu_p26_0002");
                assert_eq!(messages[5]["content"][0]["tool_use_id"], "toolu_p26_0002");
                assert!(messages[6].to_string().contains("Bravo reply."));
            }
            assert!(messages[if first == 0 { 7 } else { 3 }]
                .to_string()
                .contains("After restore."));
            if i == 1 {
                assert!(messages[previous.len() - 2]
                    .to_string()
                    .contains("Echo reply."));
                assert!(messages[previous.len() - 1]
                    .to_string()
                    .contains("After resume."));
            }
            for absent in ["Write a new file.", "toolu_p26_0004", "Charlie reply."] {
                assert!(!requests[6 + i]["messages"].to_string().contains(absent));
            }
            assert!(messages[previous.len()].to_string().contains(if i == 0 {
                "Echo reply."
            } else {
                "Foxtrot reply."
            }));
            assert_eq!(messages.last().unwrap()["content"][0]["text"], prompt);
            assert_eq!(journals(&probe), kept);
        }
    }
}

/// The probe's mock and Model, for each launch's environment.
fn environment(mock: &MockProvider) -> [(&'static str, String); 2] {
    [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ]
}

/// The measured composer rows, with the box rule expanded and the timed agents hint omitted.
fn permission_mode_rows(rows: &Json) -> Vec<(usize, String)> {
    let mut rows = fixture_rows(rows, SIZE.0, "");
    for (_, text) in &mut rows {
        *text = text
            .replace("{boxRule}", &"─".repeat(SIZE.0))
            .replace("{agentsSuffix}", "");
    }
    rows
}

fn permission_mode_mock(probe: &Probe, tool: &str, input: serde_json::Value) -> MockProvider {
    let dir = probe.dir("mock");
    let queue = dir.join("call.sse");
    fs::write(
        &queue,
        tool_use_script(
            "msg_permission_mode",
            "toolu_mode",
            tool,
            &input.to_string(),
        ),
    )
    .unwrap();
    MockProvider::start_with(
        &dir,
        &[
            "--queue-events",
            queue.to_str().unwrap(),
            "--reply",
            "Done.",
        ],
    )
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn permission_mode_bypass_warning_and_cycle() {
    let fixture = common::fixture("settings/permission-default-mode-and-bypass-120x40.json");
    let screens = &fixture["screens"];
    let mut warning = permission_mode_rows(&screens["consentDialog"]["rows"]);
    for (_, text) in &mut warning {
        *text = text.replace("Claude Code", PRODUCT);
    }
    for flag in ["--dangerously-skip-permissions", "--yolo"] {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        probe.write_settings(r#"{"theme":"auto"}"#);
        let mut steps = vec![
            wait_for("warning", "Yes, I accept"),
            keys("down", &["Down"]),
            wait_for("focus", "❯ Yes, I accept"),
            keys("yes", &["Enter"]),
            wait_for("accepted", "bypass permissions on"),
            keys("next", &["Shift+Tab"]),
            wait_for("manual", "manual mode on"),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(&[flag], &ws, SIZE, &steps, &[]);
        assert_eq!(capture.exit_code(), 0);
        assert_rows(capture.screen("warning"), &warning, flag);
        for (label, screen) in [
            ("focus", "consentAcceptFocused"),
            ("accepted", "userBypassAccepted"),
        ] {
            assert_rows(
                capture.screen(label),
                &permission_mode_rows(&screens[screen]["rows"]),
                flag,
            );
        }
        assert_eq!(
            row(capture.screen("manual"), 39),
            common::shell::DEFAULT_FOOTER
        );
        assert_eq!(
            probe.settings(),
            Json::parse(r#"{"theme":"auto","skipDangerousModePermissionPrompt":true}"#)
        );
        let mut steps = vec![wait_for("saved", "bypass permissions on")];
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(&[flag], &ws, SIZE, &steps, &[]);
        assert_eq!(capture.exit_code(), 0);
        assert_rows(
            capture.screen("saved"),
            &permission_mode_rows(&screens["dspConsented"]["rows"]),
            flag,
        );
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn relative_workspace_profile_cannot_grant_bypass() {
    let mut probe = Probe::new();
    let ws = probe.dir("ws");
    probe.profile = probe.dir("ws/config");
    probe.seed_profile(&[&ws]);
    let env = [("RYUZI_CONFIG_DIR", "./config".to_owned())];
    let saved = r#"{"skipDangerousModePermissionPrompt":true,"permissions":{"defaultMode":"bypassPermissions"}}"#;
    probe.write_settings(saved);
    let mut steps = vec![wait_for("manual", "manual mode on")];
    steps.extend(exit_by_ctrl_c_twice());
    assert_eq!(
        probe.launch_with(&[], &ws, SIZE, &steps, &env).exit_code(),
        0
    );

    let mut steps = vec![
        wait_for("warning", "Yes, I accept"),
        keys("down", &["Down"]),
        wait_for("focus", "❯ Yes, I accept"),
        keys("yes", &["Enter"]),
        wait_for("accepted", "bypass permissions on"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    for settings in [saved, "{}", "{}"] {
        probe.write_settings(settings);
        let capture = probe.launch_with(&["--yolo"], &ws, SIZE, &steps, &env);
        assert_eq!(capture.exit_code(), 0);
        assert_eq!(probe.settings(), Json::parse(settings));
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn permission_mode_bypass_decline_and_disable() {
    let fixture = common::fixture("settings/permission-default-mode-and-bypass-120x40.json");
    let screens = &fixture["screens"];
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let default = r#"{"permissions":{"defaultMode":"bypassPermissions"}}"#;
    for (args, key, status) in [
        (&[][..], "Enter", 1),
        (&["--allow-dangerously-skip-permissions"][..], "Esc", 0),
    ] {
        let seed = if args.is_empty() { default } else { "{}" };
        probe.write_settings(seed);
        let steps = [
            wait_for("warning", "No, exit"),
            keys("decline", &[key]),
            wait_exit("exit"),
        ];
        let capture = probe.launch_with(args, &ws, SIZE, &steps, &[]);
        assert_eq!(capture.exit_code(), status);
        assert_eq!(probe.settings(), Json::parse(seed));
        assert_eq!(row(capture.screen("exit"), 13), "  ❯ No, exit");
    }

    let notice = screens["disableDspFirst"]["rows"]["35"].str();
    let disabled = r#"{"permissions":{"disableBypassPermissionsMode":"disable"}}"#;
    probe.write_settings(disabled);
    for flag in ["--dangerously-skip-permissions", "--yolo"] {
        let mut steps = vec![wait_for("disabled", notice.trim_start())];
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(&[flag], &ws, SIZE, &steps, &[]);
        assert_eq!(capture.exit_code(), 0);
        let screen = capture.screen("disabled");
        assert_eq!(row(screen, 35), notice);
        assert_eq!(row(screen, 39), common::shell::DEFAULT_FOOTER);
        assert_eq!(probe.settings(), Json::parse(disabled));
    }
}

/// fixtures/settings/permission-default-mode-first-prompt-120x40.json, userAcceptEditsComposer
/// and the acceptEdits Edit result: the flag starts with the same footer and an Edit runs
/// without asking. Shift+Tab next shows the plan footer measured in
/// fixtures/authorization/mode-cycle-no-auto-120x40.json.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn permission_mode_accept_edits_on_launch() {
    let fixture = common::fixture("settings/permission-default-mode-first-prompt-120x40.json");
    let start = &fixture["screens"]["userAcceptEditsComposer"]["rows"];
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let note = ws.join("notes.txt");
    fs::write(&note, "alpha\n").unwrap();
    let mock = permission_mode_mock(
        &probe,
        "Edit",
        serde_json::json!({"file_path": note, "old_string": "alpha", "new_string": "beta"}),
    );
    let cycle = common::fixture("authorization/mode-cycle-no-auto-120x40.json");
    let next = &cycle["steps"][2]["rows"];
    let mut steps = vec![
        wait_for("start", "accept edits on"),
        text("prompt", "Edit the note."),
        keys("send", &["Enter"]),
        wait_for("reply", "Done."),
        keys("shift-tab", &["Shift+Tab"]),
        wait_for("cycled", "plan mode on"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "acceptEdits"],
        &ws,
        SIZE,
        &steps,
        &environment(&mock),
    );
    assert_eq!(capture.exit_code(), 0);
    assert_rows(
        capture.screen("start"),
        &permission_mode_rows(start),
        "acceptEdits",
    );
    assert_rows(
        capture.screen("cycled"),
        &permission_mode_rows(next),
        "Shift+Tab",
    );
    assert_eq!(fs::read_to_string(note).unwrap(), "beta\n");
}

/// fixtures/settings/permission-default-mode-first-prompt-120x40.json, userDontAskComposer and
/// the dontAsk Edit result: the same footer and denial apply when the flag selects the mode.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn permission_mode_dont_ask_on_launch() {
    let fixture = common::fixture("settings/permission-default-mode-first-prompt-120x40.json");
    let start = &fixture["screens"]["userDontAskComposer"]["rows"];
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let note = ws.join("notes.txt");
    fs::write(&note, "alpha\n").unwrap();
    let mock = permission_mode_mock(
        &probe,
        "Edit",
        serde_json::json!({"file_path": note, "old_string": "alpha", "new_string": "beta"}),
    );
    let mut steps = vec![
        wait_for("start", "don't ask on"),
        text("prompt", "Edit the note."),
        keys("send", &["Enter"]),
        wait_for("reply", "Done."),
        keys("shift-tab", &["Shift+Tab"]),
        sleep("cycled", 300),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "dontAsk"],
        &ws,
        SIZE,
        &steps,
        &environment(&mock),
    );
    assert_eq!(capture.exit_code(), 0);
    assert_rows(
        capture.screen("start"),
        &permission_mode_rows(start),
        "dontAsk",
    );
    assert_eq!(
        row(capture.screen("cycled"), 39),
        common::shell::DEFAULT_FOOTER
    );
    assert_eq!(fs::read_to_string(note).unwrap(), "alpha\n");
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let body = Json::parse(requests[1]["bodyUtf8"].str());
    let result = &body["messages"].array().last().unwrap()["content"][0];
    assert_eq!(result["tool_use_id"].str(), "toolu_mode");
    assert!(result["is_error"].bool());
    assert!(result["content"].str().starts_with(
        "Permission to use Edit has been denied because Ryuzi is running in don't ask mode."
    ));
}

/// fixtures/settings/permission-default-mode-and-bypass-120x40.json, flagOverUser: compare
/// every captured composer row for `--permission-mode plan` over a user acceptEdits setting.
/// fixtures/authorization/plan-dialog-no-auto-outcomes-120x40.json, w10-e4-ask: compare the
/// Write prompt's heading and focused choice. Esc refuses the call and keeps the plan footer.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn permission_mode_plan_over_user_settings_on_launch() {
    let fixture = common::fixture("settings/permission-default-mode-and-bypass-120x40.json");
    let start = &fixture["screens"]["flagOverUser"]["rows"];
    let outcomes = common::fixture("authorization/plan-dialog-no-auto-outcomes-120x40.json");
    let prompt = &outcomes["cases"][4]["rows"]["Write prompt"];
    let heading = prompt["27"].str();
    let yes = prompt["35"].str();
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(r#"{"permissions":{"defaultMode":"acceptEdits"}}"#);
    let note = ws.join("note.txt");
    let mock = permission_mode_mock(
        &probe,
        "Write",
        serde_json::json!({"file_path": note, "content": "c08 note\n"}),
    );
    let mut steps = vec![
        wait_for("start", "plan mode on"),
        text("prompt", "Write the note."),
        keys("send", &["Enter"]),
        wait_for("asked", yes.trim_start()),
        keys("cancel", &["Esc"]),
        wait_for("returned", "plan mode on"),
        keys("shift-tab", &["Shift+Tab"]),
        sleep("cycled", 300),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "plan"],
        &ws,
        SIZE,
        &steps,
        &environment(&mock),
    );
    assert_eq!(capture.exit_code(), 0);
    let expected = permission_mode_rows(start);
    assert_rows(capture.screen("start"), &expected, "plan over acceptEdits");
    let asked = capture.screen("asked");
    for expected in [heading, yes] {
        assert!(
            (0..SIZE.1).any(|index| row(asked, index) == expected),
            "{asked:#?}"
        );
    }
    assert_eq!(row(capture.screen("returned"), 39), expected[3].1);
    assert_eq!(
        row(capture.screen("cycled"), 39),
        common::shell::DEFAULT_FOOTER
    );
    assert!(!note.exists());
    assert_eq!(mock.finish().len(), 1);
}

/// Reopen the same journal both ways. The retained reply identifies the Session, and the
/// composer footers match fixtures/settings/permission-default-mode-first-prompt-120x40.json.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn permission_mode_on_resume_and_continue() {
    let fixture = common::fixture("settings/permission-default-mode-first-prompt-120x40.json");
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Saved reply.");
    let first = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &prompt_steps("Save this turn.", "Saved reply."),
        &environment(&mock),
    );
    assert_eq!(first.exit_code(), 0);
    let saved = journals(&probe);
    assert_eq!(saved.len(), 1);
    let id = Path::new(&saved[0]).file_stem().unwrap().to_str().unwrap();
    for (args, screen, footer) in [
        (
            vec!["--resume", id, "--permission-mode", "acceptEdits"],
            "userAcceptEditsComposer",
            "accept edits on",
        ),
        (
            vec!["--permission-mode", "dontAsk", "--continue"],
            "userDontAskComposer",
            "don't ask on",
        ),
    ] {
        let mut steps = vec![wait_for("start", footer)];
        steps.extend(exit_by_ctrl_c_twice());
        let capture = probe.launch_with(&args, &ws, SIZE, &steps, &environment(&mock));
        assert_eq!(capture.exit_code(), 0);
        let start = capture.screen("start");
        let rows = permission_mode_rows(&fixture["screens"][screen]["rows"]);
        assert_eq!(row(start, 39), rows[3].1, "{args:?}");
        assert!((0..SIZE.1).any(|index| row(start, index).contains("Saved reply.")));
        assert_eq!(journals(&probe), saved);
    }
}

// MEASURED-1 through MEASURED-4. The default mode shows its own footer row.
fn check_resume_mode(case: &str, expected: &str) {
    use common::shell::raw;
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    if case == "rs-set-accept-saved-plan" {
        probe.write_settings(r#"{"permissions":{"defaultMode":"acceptEdits"}}"#);
    } else if matches!(
        case,
        "rs-set-plan-saved-accept" | "rc-set-plan-saved-accept"
    ) {
        probe.write_settings(r#"{"permissions":{"defaultMode":"plan"}}"#);
    } else if case == "rs-set-dontask-saved-accept" {
        probe.write_settings(r#"{"permissions":{"defaultMode":"dontAsk"}}"#);
    }
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:Saved reply.",
            "--respond",
            "reply:Second reply.",
            "--respond",
            "reply:Third reply.",
        ],
    );
    let env = environment(&mock);
    let mut first = vec!["--session-id", U];
    let mut steps = vec![wait_for("composer", MODEL)];
    match case {
        "rk-default-then-accept" => {}
        "rm-key-accept" | "rk-accept-then-plan" => steps.push(keys("accept", &["Shift+Tab"])),
        "rm-key-plan" => steps.push(keys("plan", &["Shift+Tab", "Shift+Tab"])),
        "rf-fork-accept"
        | "rp-accept"
        | "rc-continue-accept"
        | "rs-set-plan-saved-accept"
        | "rk-accept-then-default"
        | "rc-set-plan-saved-accept"
        | "rf-continue-fork-accept"
        | "rs-set-dontask-saved-accept" => {
            first.extend(["--permission-mode", "acceptEdits"]);
        }
        _ => first.extend(["--permission-mode", "plan"]),
    }
    steps.extend([
        raw("prompt", "Alpha one.\r"),
        wait_for("saved", "Saved reply."),
    ]);
    if case == "rk-accept-then-plan" {
        steps.push(keys("plan", &["Shift+Tab"]));
        steps.push(wait_for("changed", "plan mode on"));
    } else if case == "rk-default-then-accept" {
        steps.push(keys("accept", &["Shift+Tab"]));
        steps.push(wait_for("changed", "accept edits on"));
    } else if case == "rk-accept-then-default" {
        steps.push(keys("manual", &["Shift+Tab", "Shift+Tab"]));
    } else if case == "rm-plan-left" {
        steps.extend([
            keys("leave", &["Shift+Tab"]),
            raw("manual", "Manual now.\r"),
            wait_for("manual reply", "Second reply."),
        ]);
    }
    steps.extend(exit_by_ctrl_c_twice());
    assert_eq!(
        probe
            .launch_with(&first, &ws, SIZE, &steps, &env)
            .exit_code(),
        0
    );

    let picker = case.starts_with("rp-") || case == "rs-picker-plan";
    let second: &[&str] = match case {
        "rm-option-wins" => &["--resume", U, "--permission-mode", "default"],
        "rf-fork-accept" | "rs-fork" => &["--resume", U, "--fork-session"],
        "rc-continue-accept" | "rm-continue" | "rc-set-plan-saved-accept" => &["--continue"],
        "rf-continue-fork-accept" => &["--continue", "--fork-session"],
        "rp-dontask-saved-plan" => &["--permission-mode", "dontAsk"],
        "rp-default-saved-plan" => &["--permission-mode", "default"],
        "rp-accept-saved-plan" => &["--permission-mode", "acceptEdits"],
        _ if picker => &[],
        _ => &["--resume", U],
    };
    let mut steps = Vec::new();
    if picker {
        steps.extend([
            wait_for("composer", MODEL),
            raw("other", "Beta two.\r"),
            quick(wait_for("other reply", "Second reply.")),
            wait_gone("other end", INTERRUPT),
            raw("list", "/resume\r"),
            wait_for("picker", PICKER_END),
            keys("choose", &["Enter"]),
        ]);
    }
    let reply = if picker || case == "rm-plan-left" {
        "Third reply."
    } else {
        "Second reply."
    };
    // Each footer read waits for the restored mode: the transcript can be drawn before the mode.
    // The reply is drawn before the Turn ends, and until then the footer says more.
    let mode = expected.trim_end();
    steps.extend([
        quick(wait_for("restored", "Saved reply.")),
        wait_for("chosen", mode),
        raw("follow up", "Next.\r"),
        quick(wait_for("replied", reply)),
        quick(wait_for("mode", mode)),
        wait_gone("done", INTERRUPT),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(second, &ws, SIZE, &steps, &env);
    assert_eq!(capture.exit_code(), 0);
    for label in ["chosen", "done"] {
        let footer = row(capture.screen(label), 39);
        // The idle picker can still show the timed agents hint in manual mode.
        assert_eq!(
            footer.trim_end_matches("  ← for agents"),
            expected,
            "{case} {label}"
        );
    }
    let requests = rewind_requests(&mock);
    let messages = requests.last().unwrap()["messages"].as_array().unwrap();
    let last = messages
        .iter()
        .rposition(|m| m.to_string().contains("Next."))
        .unwrap();
    let after = &messages[last..];
    assert_eq!(
        after
            .iter()
            .any(|m| m.to_string().contains("## Exited Plan Mode")),
        matches!(case, "rm-option-wins" | "rs-fork"),
        "{case}: {after:?}"
    );
}

macro_rules! resume_mode_case {
    ($test:ident, $case:literal, $footer:expr) => {
        #[test]
        #[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
        fn $test() {
            check_resume_mode($case, $footer);
        }
    };
}

const ACCEPT: &str = "  ⏵⏵ accept edits on (shift+tab to cycle)";
const PLAN: &str = "  ⏸ plan mode on (shift+tab to cycle)";
const MANUAL: &str = common::shell::DEFAULT_FOOTER;
resume_mode_case!(resume_mode_rm_key_accept, "rm-key-accept", ACCEPT);
resume_mode_case!(resume_mode_rm_key_plan, "rm-key-plan", PLAN);
resume_mode_case!(resume_mode_rm_continue, "rm-continue", PLAN);
resume_mode_case!(resume_mode_rk_accept_then_plan, "rk-accept-then-plan", PLAN);
resume_mode_case!(
    resume_mode_rk_default_then_accept,
    "rk-default-then-accept",
    ACCEPT
);
resume_mode_case!(
    resume_mode_rk_accept_then_default,
    "rk-accept-then-default",
    MANUAL
);
resume_mode_case!(
    resume_mode_rc_set_plan_saved_accept,
    "rc-set-plan-saved-accept",
    ACCEPT
);
resume_mode_case!(
    resume_mode_rf_continue_fork_accept,
    "rf-continue-fork-accept",
    ACCEPT
);
resume_mode_case!(
    resume_mode_rs_set_dontask_saved_accept,
    "rs-set-dontask-saved-accept",
    ACCEPT
);
resume_mode_case!(
    resume_mode_rp_dontask_saved_plan,
    "rp-dontask-saved-plan",
    PLAN
);
resume_mode_case!(
    resume_mode_rs_set_plan_saved_accept,
    "rs-set-plan-saved-accept",
    ACCEPT
);
resume_mode_case!(
    resume_mode_rp_default_saved_plan,
    "rp-default-saved-plan",
    PLAN
);
resume_mode_case!(resume_mode_rm_plan_left, "rm-plan-left", MANUAL);
resume_mode_case!(resume_mode_rm_option_wins, "rm-option-wins", MANUAL);
resume_mode_case!(
    resume_mode_rs_set_accept_saved_plan,
    "rs-set-accept-saved-plan",
    PLAN
);
resume_mode_case!(resume_mode_rf_fork_accept, "rf-fork-accept", ACCEPT);
resume_mode_case!(resume_mode_rs_fork, "rs-fork", MANUAL);
resume_mode_case!(resume_mode_rc_continue_accept, "rc-continue-accept", ACCEPT);
resume_mode_case!(resume_mode_rs_picker_plan, "rs-picker-plan", PLAN);
resume_mode_case!(resume_mode_rp_accept, "rp-accept", MANUAL);
resume_mode_case!(
    resume_mode_rp_accept_saved_plan,
    "rp-accept-saved-plan",
    PLAN
);

/// The Models of the requests the mock has received, in order.
fn requested(mock: &MockProvider) -> Vec<String> {
    mock.log()
        .iter()
        .filter(|record| record["type"].str() == "request")
        .map(|record| {
            Json::parse(record["bodyUtf8"].str())["model"]
                .str()
                .to_owned()
        })
        .collect()
}

/// The journals the profile keeps, as `{projectKey}/{sessionId}.jsonl`.
fn journals(probe: &Probe) -> Vec<String> {
    let projects = probe.profile.join("projects");
    if !projects.exists() {
        return Vec::new();
    }
    tree(&projects)
        .into_iter()
        .filter(|entry| entry.ends_with(".jsonl"))
        .collect()
}

/// Every file and directory under the probe's profile, home and temporary directories and
/// `workspace`, with each file's bytes.
fn files(probe: &Probe, workspace: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    [
        probe.profile.as_path(),
        probe.home.as_path(),
        probe.temp.as_path(),
        workspace,
    ]
    .into_iter()
    .flat_map(|dir| {
        tree(dir).into_iter().map(move |entry| {
            let path = dir.join(&entry);
            let bytes = path.is_file().then(|| fs::read(&path).unwrap());
            (format!("{}/{entry}", dir.display()), bytes)
        })
    })
    .collect()
}

/// The exit's resume hint rows of resume-picker-and-continue-120x40.json launch 1, for the
/// Session `id`.
fn hint_rows(id: &str) -> Vec<(usize, String)> {
    let picker = common::fixture("sessions/resume-picker-and-continue-120x40.json");
    let Json::Object(rows) = &picker["launches"][0]["expected"]["mainScreenAfterExit"] else {
        panic!("no rows after launch 1's exit")
    };
    rows.iter()
        .map(|(index, text)| {
            let text = substitute(text.str(), SIZE.0, "").replace("{S1}", id);
            (index.parse().unwrap(), text)
        })
        .collect()
}

/// Trust precedes the refusal and closing the console clears the title.
/// fixtures/sessions/tty-resume-unknown-id-120x40.json
#[test]
#[ignore = "needs the Windows pseudo console"]
fn tty_resume_unknown_id() {
    for trusted in [true, false] {
        let probe = Probe::new();
        let ws = probe.dir(r"home\ws-a");
        if trusted {
            probe.seed_profile(&[&ws]);
        } else {
            probe.seed_profile(&[]);
        }
        let mut steps = Vec::new();
        if !trusted {
            steps.extend([
                wait_for("trust", "Accessing workspace:"),
                keys("yes", &["Down"]),
                wait_for("focused", "❯ Yes, I trust this folder"),
                keys("accept", &["Enter"]),
            ]);
        }
        steps.push(wait_exit("exit"));
        let capture = probe.launch_with(&["--resume", U], &ws, SIZE, &steps, &[]);
        assert_eq!(capture.exit_code(), 1);
        let screen = capture.screen("after-exit");
        assert_restored(screen, "unknown ID");
        assert_screen(
            screen,
            &[(0, format!("No conversation found with session ID: {U}"))],
            "unknown ID",
        );
        assert_eq!(screen["title"].str(), "");
        assert_eq!(screen["cursor"]["row"].integer(), 1);
        assert_eq!(screen["cursor"]["col"].integer(), 0);
        assert_eq!(probe.trusted_projects().len(), 1);
        assert!(!probe.profile.join("projects").exists());
        probe.assert_no_provider_request();
    }
}

/// Launches Ryuzi with `args` in `workspace`, which is refused before the shell opens: status 1,
/// `line` alone on row 0 of the main screen, the cursor shown at the start of row 1, no shell mode
/// set, the console named after Ryuzi's command
/// (fixtures/sessions/resume-picker-and-continue-120x40.json launch 8's `title`), no request
/// and no file changed.
fn assert_refused_before_the_shell(
    probe: &Probe,
    mock: &MockProvider,
    workspace: &Path,
    args: &[&str],
    line: &str,
) {
    let context = format!("{args:?}");
    let before = files(probe, workspace);
    let requests = requested(mock).len();
    let capture: Capture = probe.launch_with(
        args,
        workspace,
        SIZE,
        &[wait_exit("exit")],
        &environment(mock),
    );
    assert_eq!(capture.exit_code(), 1, "{context}");
    let after = capture.screen("after-exit");
    assert_eq!(after["buffer"].str(), "main", "{context}");
    assert_screen(after, &[(0, line.to_owned())], &context);
    assert_eq!(after["cursor"]["row"].integer(), 1, "{context}");
    assert_eq!(after["cursor"]["col"].integer(), 0, "{context}");
    assert!(
        after["cursor"]["visible"].bool(),
        "{context}: cursor hidden"
    );
    let modes = &after["modes"];
    assert!(!modes["alternateScreen"].bool(), "{context}");
    assert!(!modes["bracketedPaste"].bool(), "{context}");
    assert_eq!(modes["kittyKeyboardStack"], Json::parse("[]"), "{context}");
    assert_eq!(after["title"].str(), COMMAND, "{context}: title");
    assert_eq!(
        requested(mock).len(),
        requests,
        "{context}: a request was sent"
    );
    assert!(
        files(probe, workspace) == before,
        "{context}: a file changed"
    );
}

/// fixtures/sessions/interactive-forks-and-ids-120x40.json launches 4, 5 and 6: `--session-id`
/// names a new shell Session, whose journal and exit hint take the ID, with one request to the
/// main Model (no title request, ADR 0007); the same ID again, and `--no-session-persistence`,
/// are refused before the shell opens with the fixture's row 0 and nothing changed. A
/// `--session-id` that is not a UUID is refused the same way (static reading).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn session_id_names_a_new_shell_session_and_its_refusals_leave_the_console_named() {
    let fixture = common::fixture("sessions/interactive-forks-and-ids-120x40.json");
    let launches = fixture["launches"].array();
    assert_eq!(launches[3]["argv"].strings(), ["--session-id", "{U}"]);
    let probe = Probe::new();
    let ws_a = probe.dir("ws-a");
    probe.seed_profile(&[&ws_a]);
    let mock = MockProvider::start(&probe.dir("mock"), "Delta reply.");

    let capture = probe.launch_with(
        &["--session-id", U],
        &ws_a,
        SIZE,
        &prompt_steps("Delta topic.", "Delta reply."),
        &environment(&mock),
    );
    assert_eq!(capture.exit_code(), 0, "launch 4");
    let after = capture.screen("after-exit");
    assert_restored(after, "launch 4");
    assert_screen(after, &hint_rows(U), "launch 4");
    assert_eq!(after["cursor"]["row"].integer(), 3, "launch 4");
    assert_eq!(after["cursor"]["col"].integer(), 0, "launch 4");
    let kept = journals(&probe);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept[0].ends_with(&format!("/{U}.jsonl")), "{kept:?}");
    assert_eq!(requested(&mock), [MODEL]);

    for (n, args) in [
        (5_usize, &["--session-id", U][..]),
        (6, &["--no-session-persistence"]),
    ] {
        let launch = &launches[n - 1];
        assert_eq!(launch["n"].integer(), n as i64);
        let argv: Vec<String> = launch["argv"]
            .strings()
            .iter()
            .map(|arg| arg.replace("{U}", U))
            .collect();
        assert_eq!(argv, args, "launch {n}");
        let line = launch["expected"]["mainScreenRows"]["0"]
            .str()
            .replace("{U}", U);
        assert_refused_before_the_shell(&probe, &mock, &ws_a, args, &line);
    }
    assert_refused_before_the_shell(
        &probe,
        &mock,
        &ws_a,
        &["--session-id", "not-a-uuid"],
        INVALID_SESSION_ID,
    );
    probe.assert_no_provider_request();
}

/// Read in chunk-sk23fbq3.js (iDr) and chunk-rh5zq3bb.js (bQt, u$t), not measured.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn reopening_uses_the_launch_option_and_environment_over_the_last_prompt_model() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:First reply.",
            "--respond",
            "reply:Second reply.",
            "--respond",
            "reply:Third reply.",
            "--respond",
            "reply:Fourth reply.",
        ],
    );
    let launch = |args: &[&str], prompt, reply, model, variable: &str| {
        let capture = probe.launch_with(
            args,
            &ws,
            SIZE,
            &prompt_steps(prompt, reply),
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", variable.to_owned()),
            ],
        );
        assert_eq!(capture.exit_code(), 0);
        assert_eq!(
            row(capture.screen("composer"), 2),
            format!("{} {model} · API Usage Billing", LOGO[1])
        );
        capture
    };
    let first = launch(
        &["--model", "anthropic::original"],
        "First.",
        "First reply.",
        "original",
        "",
    );
    let hint = (0..SIZE.1)
        .map(|i| row(first.screen("after-exit"), i))
        .find(|line| line.starts_with("ryuzi --model "))
        .unwrap();
    let args: Vec<_> = hint.split_whitespace().skip(1).collect();
    launch(&["--continue"], "Second.", "Second reply.", "original", "");
    probe.write_settings(r#"{"model":"anthropic::other"}"#);
    launch(&args[2..], "Third.", "Third reply.", "saved", "saved");
    launch(&args, "Fourth.", "Fourth reply.", "original", "saved");
    assert_eq!(
        requested(&mock),
        ["original", "original", "saved", "original"]
    );
}

/// The three settings layers and restoration are read in chunk-7n4mfxe1.js (gEi, Ce)
/// and chunk-rh5zq3bb.js (X, u$t, f$t), not measured.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn reopening_prefers_the_available_session_model_to_each_settings_file() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:First reply.",
            "--respond",
            "reply:Second reply.",
            "--respond",
            "reply:Third reply.",
            "--respond",
            "reply:Fourth reply.",
        ],
    );
    let launch = |args: &[&str], prompt, reply| {
        let capture = probe.launch_with(
            args,
            &ws,
            SIZE,
            &prompt_steps(prompt, reply),
            &[("ANTHROPIC_BASE_URL", mock.base_url())],
        );
        assert_eq!(capture.exit_code(), 0);
        assert_eq!(
            row(capture.screen("composer"), 2),
            format!("{} original · API Usage Billing", LOGO[1])
        );
    };
    probe.write_settings(r#"{"model":"anthropic::original"}"#);
    launch(&["--session-id", U], "First.", "First reply.");
    probe.write_settings(r#"{"model":"anthropic::saved"}"#);
    launch(&["--resume", U], "Second.", "Second reply.");
    let project = probe.dir(r"ws\.ryuzi");
    fs::write(
        project.join("settings.json"),
        r#"{"model":"anthropic::shared"}"#,
    )
    .unwrap();
    launch(&["--continue"], "Third.", "Third reply.");
    fs::write(
        project.join("settings.local.json"),
        r#"{"model":"anthropic::local"}"#,
    )
    .unwrap();
    launch(&["--resume", U], "Fourth.", "Fourth reply.");
    assert_eq!(requested(&mock), ["original"; 4]);

    // Without access the recorded route is unavailable. Keep the configured Model.
    let mut steps = vec![wait_for("composer", "local · API Usage Billing")];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--continue"],
        &ws,
        SIZE,
        &steps,
        &[
            ("ANTHROPIC_API_KEY", String::new()),
            ("ANTHROPIC_BASE_URL", mock.base_url()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(
        row(capture.screen("composer"), 2),
        format!("{} local · API Usage Billing", LOGO[1])
    );
}

/// The probe supplies the same approved dummy API key to both launches. No keystroke
/// approves a transfer before the resumed composer accepts the next prompt.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn reopening_with_another_model_at_the_same_provider_needs_no_transfer_panel() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:First reply.",
            "--respond",
            "reply:Second reply.",
        ],
    );
    let env = [("ANTHROPIC_BASE_URL", mock.base_url())];
    let first = probe.launch_with(
        &["--session-id", U],
        &ws,
        SIZE,
        &prompt_steps("First.", "First reply."),
        &environment(&mock),
    );
    assert_eq!(first.exit_code(), 0);
    let mut steps = vec![wait_for("history", "First reply.")];
    steps.extend(prompt_steps("Second.", "Second reply."));
    let resumed = probe.launch_with(
        &["--model", "anthropic::second", "--resume", U],
        &ws,
        SIZE,
        &steps,
        &env,
    );
    assert_eq!(resumed.exit_code(), 0);
    assert!(resumed.screens().all(|screen| {
        !(0..SIZE.1).any(|i| row(screen, i).contains("Send conversation history to"))
    }));
    assert_eq!(requested(&mock), [MODEL, "second"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn previous_session_asks_before_sending_history_to_another_provider() {
    use common::shell::{post, raw};

    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let first = MockProvider::start(&probe.dir("anthropic"), "Original reply.");
    let second = MockProvider::start(&probe.dir("openai"), "Follow-up reply.");
    let mut env = environment(&first).to_vec();
    env.push(("OPENAI_BASE_URL", second.openai_base_url()));
    probe.save_key(
        &ws,
        "openai",
        "OpenAI",
        "sk-test-openai-NOT-REAL-0123456789",
        &env,
    );

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/check", listener.local_addr().unwrap());
    let mut steps = vec![
        wait_for("composer", MODEL),
        raw("first", "Original prompt.\r"),
        wait_for("answered", "Original reply."),
        raw("clear", "/clear\r"),
        wait_for("cleared", "❯ /clear"),
        raw("switch", "/model openai::gpt-mock\r"),
        wait_for("current", "Set model to gpt-mock"),
        raw("rewind", "/rewind\r"),
        wait_for("previous", "(previous session)"),
        keys("question", &["Home", "Enter"]),
        post("before no", &url),
        // Before the fix, this prompt reached OpenAI once before any question appeared.
        raw("no", "Too early.\r"),
        post("after no", &url),
        raw("again", "/rewind\r"),
        keys("question again", &["Home", "Enter"]),
        post("before yes", &url),
        keys("yes", &["Up", "Enter"]),
        post("after yes", &url),
        sleep("after ten seconds", 10600),
        raw("follow up", "Follow up.\r"),
        wait_for("finished", "Follow-up reply."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let (capture, counts) = std::thread::scope(|scope| {
        let counts = scope.spawn(|| {
            ["before No", "after No", "before Yes", "after Yes"].map(|step| {
                let socket = next_post(&listener);
                let count = rewind_requests(&second).len();
                respond(socket);
                eprintln!("{step}: {count} OpenAI requests");
                count
            })
        });
        let capture = probe.launch_with(&[], &ws, SIZE, &steps, &env);
        (capture, counts.join().unwrap())
    });
    assert_eq!(requested(&first), [MODEL]);
    let question = |label| {
        assert_rows(
            capture.screen(label),
            &[
                (35, "─".repeat(SIZE.0)),
                (36, " Send conversation history to openai?".into()),
                (37, "   Yes".into()),
                (38, " ❯ No".into()),
                (39, " Enter to select · Esc to cancel".into()),
            ],
            label,
        );
    };
    question("question");
    assert_eq!(counts[0], 0);
    // The declined transfer restores the whole composer, including the idle row from
    // authorization/mode-cycle-no-auto-120x40.json. `current` still shows the launch effort
    // notice; the rewind panel replaces the composer and clears it, so `no` is compared with
    // its row 35 as recorded (blank), not masked.
    let current =
        common::shell::without_effort_notice(capture.screen("current"), "◐ medium · /effort");
    let no = capture.screen("no");
    assert_eq!(row(&current, 39), common::shell::DEFAULT_FOOTER);
    for i in 0..SIZE.1 {
        assert_eq!(row(no, i), row(&current, i), "row {i}");
    }
    assert_eq!(counts[1], 0);
    question("question again");
    assert_eq!(counts[2], 0);
    let restored = capture.screen("yes");
    assert_eq!(row(restored, 39), common::shell::DEFAULT_FOOTER);
    assert_eq!(
        row(capture.screen("after ten seconds"), 39),
        common::shell::DEFAULT_FOOTER
    );
    for line in ["Original prompt.", "Original reply."] {
        assert!((0..36).any(|i| row(restored, i).contains(line)));
    }
    assert_eq!(counts[3], 0);
    let requests = rewind_requests(&second);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["model"], "gpt-mock");
    let messages: Vec<_> = requests[0]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] != "system")
        .map(|m| (m["role"].as_str().unwrap(), m["content"].as_str().unwrap()))
        .collect();
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[0].0, "user");
    assert!(messages[0].1.ends_with("Original prompt."));
    assert_eq!(messages[1], ("assistant", "Original reply."));
    assert_eq!(messages[2], ("user", "Follow up."));
}

/// The exit's resume command repeats the launch's options before `--resume`, as typed, and none
/// of them once a value would need quoting (evidence 4f6d4244-58bb-4f89-8879-73d36f3bbe7c,
/// batch r: the comparator after `--permission-mode default --allowedTools Bash` and after a
/// launch with `--allowedTools "Bash(git log:*)"`).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_exit_hint_repeats_the_launch_options_that_need_no_quoting() {
    let probe = Probe::new();
    let ws_a = probe.dir("ws-a");
    probe.seed_profile(&[&ws_a]);
    let mock = MockProvider::start(&probe.dir("mock"), "Delta reply.");
    let launches: [(&[&str], &str); 2] = [
        (
            &["--permission-mode", "default", "--allowedTools", "Bash"],
            "--permission-mode default --allowedTools Bash --resume",
        ),
        (
            &[
                "--permission-mode",
                "default",
                "--allowedTools",
                "Bash(git log:*)",
            ],
            "--resume",
        ),
    ];
    for (args, command) in launches {
        let context = format!("{args:?}");
        let before = journals(&probe);
        let capture = probe.launch_with(
            args,
            &ws_a,
            SIZE,
            &prompt_steps("Delta topic.", "Delta reply."),
            &environment(&mock),
        );
        assert_eq!(capture.exit_code(), 0, "{context}");
        let kept = journals(&probe);
        let new: Vec<&String> = kept.iter().filter(|kept| !before.contains(kept)).collect();
        assert_eq!(new.len(), 1, "{context}: {kept:?}");
        let id = new[0]
            .rsplit(['/', '\\'])
            .next()
            .unwrap()
            .trim_end_matches(".jsonl");
        let rows: Vec<(usize, String)> = hint_rows(id)
            .into_iter()
            .map(|(row, text)| (row, text.replace("--resume", command)))
            .collect();
        let after = capture.screen("after-exit");
        assert_restored(after, &context);
        assert_screen(after, &rows, &context);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn bare_resume_picker_batch_cannot_submit() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Reply.");
    let env = environment(&mock);
    probe.launch_with(&[], &ws, SIZE, &prompt_steps("Topic.", "Reply."), &env);
    let mut steps = vec![
        wait_for("list", "Topic."),
        common::shell::raw("batch", "\rearly\r"),
        wait_for("opened", "Reply."),
        sleep("settled", 500),
        text("late", "after frame"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&["--resume"], &ws, SIZE, &steps, &env);
    assert_eq!(probe.history().len(), 1);
    assert_eq!(requested(&mock), [MODEL]);
    assert!((0..SIZE.1).any(|i| row(capture.screen("late"), i).contains("after frame")));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn bare_resume_picker_search_edits_and_previews_the_match() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Reply.");
    let env = environment(&mock);
    for prompt in ["Alpha topic.", "Bravo topic."] {
        probe.launch_with(&[], &ws, SIZE, &prompt_steps(prompt, "Reply."), &env);
    }
    let capture = probe.launch_with(
        &["--resume"],
        &ws,
        SIZE,
        &[
            wait_for("list", "Bravo topic."),
            keys("search", &["Up"]),
            text("miss", "lPHx"),
            keys("match", &["Backspace"]),
            keys("navigate", &["Down"]),
            text("preview", " "),
            common::shell::raw("exit", "\x03\x03"),
            wait_exit("done"),
        ],
        &env,
    );
    assert_eq!(
        row(capture.screen("miss"), 6),
        "  No sessions match \"lPHx\"."
    );
    assert_eq!(row(capture.screen("match"), 4), "  ⌕ lPH");
    assert_eq!(row(capture.screen("match"), 6), "  ❯ Alpha topic.");
    assert!(!row(capture.screen("match"), 9).contains("Bravo"));
    assert_eq!(row(capture.screen("navigate"), 7), "  ❯ Alpha topic.");
    assert!(row(capture.screen("preview"), 5).contains("Alpha topic."));
}

// A saved route or a malformed block that the live shell would not write.
fn picker_preview(extra: Option<serde_json::Value>) -> Capture {
    use serde_json::json;
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(
        &json!({"combos":{"team":{"strategy":"priority","targets":[
            {"provider":"opencode-free","model":"example"}
        ]}}})
        .to_string(),
    );
    let key: String = ws
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let project = probe.profile.join("projects").join(key);
    fs::create_dir_all(&project).unwrap();
    let prompt = json!({"type":"user","uuid":"first","entrypoint":"cli","cwd":ws,
        "model":"combo::team","message":{"role":"user","content":"Topic."}});
    let mut journal = String::new();
    for object in std::iter::once(prompt).chain(extra) {
        let mut body = object.to_string();
        let mut crc = flate2::Crc::new();
        crc.update(body.as_bytes());
        body.pop();
        journal.push_str(&format!("{body},\"crc\":\"{:08x}\"}}\n", crc.sum()));
    }
    fs::write(project.join(format!("{U}.jsonl")), journal).unwrap();
    let capture = probe.launch_with(
        &["--resume"],
        &ws,
        SIZE,
        &[
            wait_for("list", "Topic."),
            text("preview", " "),
            keys("back", &["Esc"]),
            keys("close", &["Esc"]),
            wait_exit("done"),
        ],
        &[],
    );
    probe.assert_no_provider_request();
    capture
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn bare_resume_picker_combo_bills_its_targets() {
    let capture = picker_preview(None);
    assert!(row(capture.screen("preview"), 1).contains("team · Public access"));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn bare_resume_picker_counts_text_beside_invalid_result() {
    let capture = picker_preview(Some(serde_json::json!({
        "type":"user","uuid":"second","parentUuid":"first","message":{"role":"user","content":[
            {"type":"tool_result","tool_use_id":"t","outcome":"ran","content":"result","is_error":"false"},
            {"type":"text","text":"Still counts"}
        ]}
    })));
    assert!((0..SIZE.1).any(|i| row(capture.screen("preview"), i).contains(" · 2 messages · HEAD")));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn bare_resume_picker_keys_cannot_approve_transfer() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Reply.");
    let other = MockProvider::start_with(&probe.dir("other"), &[]);
    probe.launch_with(
        &[],
        &ws,
        SIZE,
        &prompt_steps("Topic.", "Reply."),
        &environment(&mock),
    );
    let journal = probe.profile.join("projects").join(&journals(&probe)[0]);
    let before = fs::read(&journal).unwrap();
    let capture = probe.launch_with(
        &["--resume"],
        &ws,
        SIZE,
        &[
            wait_for("list", "Resume session"),
            common::shell::raw("batch", "\rearly\x1b[B\r\x1b[200~before"),
            wait_for("dialog", "Send conversation history to anthropic?"),
            common::shell::raw("remainder", "\rafter\x1b[201~"),
            sleep("pending", 450),
            keys("decline", &["Enter"]),
            common::shell::wait_exit_within("exit", 2000),
        ],
        &environment(&other),
    );
    assert!((0..SIZE.1)
        .any(|i| row(capture.screen("pending"), i)
            .contains("Send conversation history to anthropic?")));
    assert_eq!(capture.exit_code(), 0);
    assert!(other.finish().is_empty());
    assert_eq!(fs::read(journal).unwrap(), before);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn bare_resume_picker_refuses_a_live_writer() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Reply.");
    let env = environment(&mock);
    probe.launch_with(
        &["--session-id", U],
        &ws,
        SIZE,
        &prompt_steps("Topic.", "Reply."),
        &env,
    );
    let journal = probe.profile.join("projects").join(&journals(&probe)[0]);
    let before = fs::read(&journal).unwrap();
    let pid = std::process::id();
    let lock = journal.with_extension("lock");
    let owner = serde_json::json!({"pid":pid,"nonce":"owner"}).to_string();
    fs::write(&lock, &owner).unwrap();
    // Keep ADR 0010's entire line on one row, including the space at column 120.
    let capture = probe.launch_with(
        &["--resume"],
        &ws,
        (160, SIZE.1),
        &[
            wait_for("list", "Topic."),
            keys("select", &["Enter"]),
            wait_exit("exit"),
        ],
        &env,
    );
    assert_eq!(capture.exit_code(), 1);
    assert_eq!(
        capture.transcript(),
        [format!("Error: Session {U} is open in another Ryuzi process ({pid}). Wait for it to finish, or continue in that process.")]
    );
    assert_eq!(fs::read(journal).unwrap(), before);
    assert_eq!(fs::read_to_string(lock).unwrap(), owner);
    assert_eq!(requested(&mock), [MODEL]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn bare_resume_picker_empty_navigation_and_exit() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    for (key, exit) in [("Down", "Ctrl+C"), ("Enter", "Ctrl+D")] {
        let capture = probe.launch_with(
            &["--resume"],
            &ws,
            SIZE,
            &[
                wait_for("list", "No sessions in this project yet"),
                keys("search", &[key]),
                keys("back", &["Esc"]),
                keys("quit", &[exit, exit]),
                common::shell::wait_exit_within("exit", 2000),
            ],
            &[],
        );
        let search = capture.screen("search");
        assert!((0..SIZE.1).any(|i| row(search, i).contains("Esc to go back")));
        assert!(!(0..SIZE.1).any(|i| row(search, i).contains("No sessions")));
        assert_eq!(
            row(capture.screen("back"), 7),
            "  No sessions in this project yet"
        );
        assert_eq!(capture.exit_code(), 1);
        assert_restored(capture.screen("after-exit"), "exit picker");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn slash_resume_refuses_a_running_turn_without_queuing_a_switch() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &["--reply", "Finished.", "--manual-ticks"],
    );
    let tick = format!("{}/__mock/tick?n=10", mock.base_url());
    let mut steps = vec![
        wait_for("composer", MODEL),
        common::shell::raw("submit", "Working.\r"),
        wait_for("held", "esc to interrupt"),
        common::shell::raw("busy", "/resume\r"),
        common::shell::post("release", &tick),
        wait_for("done", "Finished."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&["--session-id", U], &ws, SIZE, &steps, &environment(&mock));
    assert!((0..40)
        .any(|n| row(capture.screen("busy"), n)
            .contains("Wait for the current operation to finish.")));
    assert_eq!(row(capture.screen("done"), 37), "❯ ");
    assert_screen(capture.screen("after-exit"), &hint_rows(U), "busy");
    assert_eq!(requested(&mock), [MODEL]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn slash_resume_services_the_boot_deadline_inside_the_picker() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Unused.");
    let capture = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &[
            wait_for("composer", MODEL),
            common::shell::raw("list", "/resume\r"),
            wait_for("picker", "Resume session"),
            sleep("healthy", 10600),
            common::shell::terminate("kill"),
        ],
        &environment(&mock),
    );
    assert_eq!(capture.exit_code(), 1);
    assert!(probe.global_state().get("fullscreenBootPending").is_none());
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn slash_resume_restores_launch_mode_and_asks_again_for_session_reads() {
    use common::mock::text_script;
    use common::shell::raw;
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let outside = probe.dir("outside").join("private.txt");
    fs::write(&outside, "outside data").unwrap();
    let read = |id| {
        tool_use_script(
            id,
            id,
            "Read",
            &serde_json::json!({"file_path":outside}).to_string(),
        )
    };
    let dir = probe.dir("mock");
    let mut args = Vec::new();
    for (i, script) in [
        text_script("seed", "Saved."),
        read("first"),
        text_script("done", "Read once."),
        read("second"),
        text_script("last", "Finished."),
    ]
    .iter()
    .enumerate()
    {
        let file = dir.join(format!("{i}.sse"));
        fs::write(&file, script).unwrap();
        args.extend([
            "--queue-events".to_owned(),
            file.to_string_lossy().into_owned(),
        ]);
    }
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&dir, &args);
    let env = environment(&mock);
    probe.launch_with(
        &["--session-id", U],
        &ws,
        SIZE,
        &prompt_steps("Target.", "Saved."),
        &env,
    );
    let mut steps = vec![
        wait_for("composer", "accept edits on"),
        raw("first", "First read.\r"),
        wait_for("ask", "Do you want to proceed?"),
        text("grant", "2"),
        wait_for("done", "Read once."),
        keys("cycle", &["Shift+Tab", "Shift+Tab"]),
        raw("list", "/resume\r"),
        keys("choose", &["Enter"]),
        wait_for("chosen", "Saved."),
        raw("again", "Another read.\r"),
        common::shell::observe_text("question", "Do you want to proceed?", 2500),
        keys("cancel", &["Esc"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "acceptEdits"],
        &ws,
        SIZE,
        &steps,
        &env,
    );
    assert!(
        capture.waited("question"),
        "the Session read grant survived"
    );
    assert!(row(capture.screen("chosen"), 39).contains("accept edits on"));
}

/// Wait for the harness to pause at a settled frame until we answer the POST.
fn next_post(listener: &std::net::TcpListener) -> std::net::TcpStream {
    use std::io::{BufRead, BufReader};
    use std::time::{Duration, Instant};
    let start = Instant::now();
    let socket = loop {
        if let Ok((socket, _)) = listener.accept() {
            break socket;
        }
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(10));
    };
    socket.set_nonblocking(false).unwrap();
    BufReader::new(&socket)
        .read_line(&mut String::new())
        .unwrap();
    socket
}

fn respond(mut socket: std::net::TcpStream) {
    use std::io::Write;
    socket
        .write_all(b"HTTP/1.1 204 No Content\r\n\r\n")
        .unwrap();
}

/// At each settled frame, try a second writer while the first shell waits.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn slash_resume_hands_off_the_writer_and_continues_only_the_chosen_history() {
    use common::shell::{post, raw};

    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Reply.");
    let env = environment(&mock);
    for (id, prompt) in [(U, "Target."), (CHILD, "Original.")] {
        probe.launch_with(
            &["--session-id", id],
            &ws,
            SIZE,
            &prompt_steps(prompt, "Reply."),
            &env,
        );
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/check", listener.local_addr().unwrap());
    let mut steps = vec![
        wait_for("original", "Original."),
        raw("list", "/resume\r"),
        post("listing", &url),
        keys("cancel", &["Esc"]),
        post("cancelled", &url),
        raw("open", "/resume\r"),
        text("preview", " "),
        keys("select", &["Enter"]),
        post("selected", &url),
        raw("back", "/resume\r"),
        keys("try busy", &["Enter"]),
        wait_for("refused", "is open in another Ryuzi process"),
        post("still here", &url),
        raw("next", "Follow up.\r"),
        wait_for("finished", "● Reply."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = std::thread::scope(|scope| {
        scope.spawn(|| {
            let project = probe.profile.join("projects").join(&journals(&probe)[0]);
            for (locked, free) in [(CHILD, U), (CHILD, U), (U, CHILD)] {
                let socket = next_post(&listener);
                assert!(!project.with_file_name(format!("{free}.lock")).exists());
                let other =
                    probe.run_piped_with(&["--resume", locked, "-p", "Conflict."], &ws, &env);
                assert_eq!(other.status.code(), Some(1));
                assert!(String::from_utf8_lossy(&other.stderr).contains(&format!(
                    "Session {locked} is open in another Ryuzi process"
                )));
                if free == CHILD {
                    // Reopen the released journal and keep its writer through
                    // the first shell's attempt to switch back.
                    std::thread::scope(|holder| {
                        holder.spawn(|| {
                            let mut steps = vec![wait_for("old", "Original."), post("held", &url)];
                            steps.extend(exit_by_ctrl_c_twice());
                            let reopened =
                                probe.launch_with(&["--resume", CHILD], &ws, SIZE, &steps, &env);
                            assert_eq!(reopened.exit_code(), 0);
                        });
                        let held = next_post(&listener);
                        respond(socket);
                        let refused = next_post(&listener);
                        respond(held);
                        respond(refused);
                    });
                } else {
                    respond(socket);
                }
            }
        });
        probe.launch_with(&["--resume", CHILD], &ws, SIZE, &steps, &env)
    });
    assert_eq!(row(capture.screen("list"), 35), "  ❯ Target.");
    assert!((0..40).any(|n| row(capture.screen("refused"), n).contains(CHILD)));
    assert_screen(capture.screen("after-exit"), &hint_rows(U), "switched");
    let requests = rewind_requests(&mock);
    assert_eq!(requests.len(), 3);
    let messages = requests[2]["messages"].to_string();
    assert!(messages.contains("Target.") && messages.contains("Follow up."));
    assert!(!messages.contains("Original.") && !messages.contains("/resume"));
    assert_eq!(probe.history().last().unwrap()["sessionId"].str(), U);
    for journal in journals(&probe) {
        let file = probe.profile.join("projects").join(journal);
        assert!(!file.with_extension("lock").exists());
        assert_eq!(
            fs::read_to_string(&file).unwrap().contains("Follow up."),
            file.ends_with(format!("{U}.jsonl"))
        );
    }
}

/// Two background commands with distinct output and a reply to each notification.
fn background_mock(probe: &Probe) -> MockProvider {
    use common::mock::text_script;

    let dir = probe.dir("mock");
    let mut args = Vec::new();
    for name in ["first", "second"] {
        let input = serde_json::json!({
            "command": format!("echo {name}"),
            "description": "Echo",
            "run_in_background": true,
        });
        for (i, script) in [
            tool_use_script(name, name, "Bash", &input.to_string()),
            text_script(&format!("{name}-started"), "Started."),
            text_script(&format!("{name}-done"), &format!("Finished {name}.")),
        ]
        .iter()
        .enumerate()
        {
            let file = dir.join(format!("{name}-{i}.sse"));
            fs::write(&file, script).unwrap();
            args.extend(["--queue-events".into(), file.to_string_lossy().into_owned()]);
        }
    }
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    MockProvider::start_with(&dir, &args)
}

fn task_output(temp: &Path, marker: &str) -> std::path::PathBuf {
    tree(temp)
        .iter()
        .filter(|path| path.ends_with(".output"))
        .map(|path| temp.join(path))
        .find(|path| fs::read_to_string(path).unwrap().contains(marker))
        .unwrap_or_else(|| panic!("missing {marker} output in {:?}", tree(temp)))
}

/// /clear installs a new writer without releasing the first Session's output,
/// even when its command has already finished.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn slash_resume_releases_only_the_session_after_clear() {
    use common::shell::{post, raw};

    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(r#"{"permissions":{"allow":["Bash"]}}"#);
    let mock = background_mock(&probe);
    let env = environment(&mock);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/check", listener.local_addr().unwrap());
    let mut steps = vec![
        wait_for("composer", MODEL),
        raw("first", "First task.\r"),
        wait_for("first notified", "Finished first."),
        raw("clear", "/clear\r"),
        raw("second", "Second task.\r"),
        wait_for("second notified", "Finished second."),
        post("before switch", &url),
        raw("list", "/resume\r"),
        keys("choose", &["Enter"]),
        wait_for("restored", "Finished first."),
        post("after switch", &url),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let first = std::thread::scope(|scope| {
        let inspect = scope.spawn(|| {
            let socket = next_post(&listener);
            let first = task_output(&probe.temp, "first");
            let second = task_output(&probe.temp, "second");
            assert!(first.parent().unwrap().ends_with(format!("{U}/tasks")));
            assert_ne!(first.parent(), second.parent());
            let contents = fs::read(&first).unwrap();
            respond(socket);

            let socket = next_post(&listener);
            let removed = !second.exists();
            let kept = fs::read(&first);
            respond(socket);
            assert!(removed);
            assert_eq!(kept.unwrap(), contents);
            first
        });
        let capture = probe.launch_with(&["--session-id", U], &ws, SIZE, &steps, &env);
        assert_eq!(capture.exit_code(), 0);
        assert!(capture.waited("restored"));
        inspect.join().unwrap()
    });
    assert!(!first.exists());
}

/// As in sessions/interactive-forks-and-ids-120x40.json, launch the fork
/// with a chosen child ID, then use /resume to return to its parent.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn fork_background_output_uses_the_child_journal() {
    use common::shell::{post, raw};

    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(r#"{"permissions":{"allow":["Bash"]}}"#);
    let mock = background_mock(&probe);
    let env = environment(&mock);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/check", listener.local_addr().unwrap());

    // Find the actual temporary tree while the parent owns its first output.
    let mut steps = vec![
        wait_for("composer", MODEL),
        raw("first", "First task.\r"),
        wait_for("first notified", "Finished first."),
        post("parent", &url),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let parent = std::thread::scope(|scope| {
        let inspect = scope.spawn(|| {
            let socket = next_post(&listener);
            let first = task_output(&probe.temp, "first");
            let parent = first.parent().unwrap().parent().unwrap().to_owned();
            fs::write(parent.join("keep"), "parent").unwrap();
            respond(socket);
            parent
        });
        let capture = probe.launch_with(&["--session-id", U], &ws, SIZE, &steps, &env);
        assert_eq!(capture.exit_code(), 0);
        inspect.join().unwrap()
    });
    assert!(parent.ends_with(U));
    let child = parent.with_file_name(CHILD);
    fs::create_dir(&child).unwrap();
    let tasks = child.join("tasks");
    let mut steps = vec![
        wait_for("inherited", "Finished first."),
        raw("second", "Second task.\r"),
        wait_for("second notified", "Finished second."),
        post("before switch", &url),
        raw("list", "/resume\r"),
        keys("choose", &["Enter"]),
        post("after switch", &url),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = std::thread::scope(|scope| {
        scope.spawn(|| {
            let socket = next_post(&listener);
            let output = task_output(&probe.temp, "second");
            assert_eq!(output.parent().unwrap(), tasks);
            assert!(!parent.join("tasks").exists());
            respond(socket);

            let socket = next_post(&listener);
            assert!(!output.exists());
            assert!(!tasks.exists());
            assert!(child.is_dir());
            respond(socket);
        });
        probe.launch_with(
            &["--session-id", CHILD, "--resume", U, "--fork-session"],
            &ws,
            SIZE,
            &steps,
            &env,
        )
    });
    assert_eq!(capture.exit_code(), 0);
    assert_screen(capture.screen("after-exit"), &hint_rows(U), "parent");
    assert!(child.is_dir());
    assert_eq!(fs::read_to_string(parent.join("keep")).unwrap(), "parent");
    let project = probe.profile.join("projects").join(&journals(&probe)[0]);
    let journal = fs::read_to_string(project.with_file_name(format!("{CHILD}.jsonl"))).unwrap();
    assert!(journal.contains(&format!(r#""requestSessionId":"{U}""#)));
    assert!(journal.contains("Second task."));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn slash_resume_writes_background_and_long_output_in_the_selected_session() {
    use std::io::Write;

    use common::fetch::FetchReceiver;
    use common::mock::text_script;
    use common::shell::{post, raw};

    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let dir = probe.dir("mock");
    let receiver = FetchReceiver::new();
    let fetch_url = receiver.url("https", "/blob");
    let ca = dir.join("ca.pem");
    fs::write(&ca, &receiver.cert).unwrap();
    let payload = b"fetched-bytes";
    let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
    for (i, script) in [
        text_script("seed", "Saved."),
        tool_use_script(
            "first-task",
            "first-task",
            "Bash",
            r#"{"command":"sleep 1; echo departing","description":"First","run_in_background":true}"#,
        ),
        text_script("first-started", "First started."),
        text_script("first-notified", "First notified."),
        tool_use_script(
            "long",
            "long",
            "Bash",
            r#"{"command":"seq 1 40000","description":"Count"}"#,
        ),
        text_script("done", "Counted."),
        tool_use_script(
            "fetch",
            "fetch",
            "WebFetch",
            &serde_json::json!({"url": fetch_url, "prompt": "Check the payload."}).to_string(),
        ),
        text_script("fetched", "Fetched."),
        tool_use_script(
            "task",
            "task",
            "Bash",
            r#"{"command":"sleep 1; echo finished","description":"Echo","run_in_background":true}"#,
        ),
        text_script("started", "Started."),
        text_script("notified", "Notified."),
    ]
    .iter()
    .enumerate()
    {
        let file = dir.join(format!("{i}.sse"));
        fs::write(&file, script).unwrap();
        args.extend([
            "--queue-events".to_owned(),
            file.to_string_lossy().into_owned(),
        ]);
    }
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&dir, &args);
    let env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
        (
            "ANTHROPIC_SMALL_FAST_MODEL",
            "anthropic::fixture-helper".to_owned(),
        ),
        ("SSL_CERT_FILE", ca.to_string_lossy().into_owned()),
    ];
    probe.launch_with(
        &["--session-id", U],
        &ws,
        SIZE,
        &prompt_steps("Target.", "Saved."),
        &env,
    );
    let project = probe.profile.join("projects").join(&journals(&probe)[0]);
    let results = project.with_extension("").join("tool-results");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/check", listener.local_addr().unwrap());
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        raw("first-run", "Start first.\r"),
        wait_for("first-notified", "First notified."),
        post("before-switch", &url),
        raw("list", "/resume\r"),
        keys("choose", &["Enter"]),
        wait_for("chosen", "Saved."),
        post("after-switch", &url),
        raw("count", "Count.\r"),
        wait_for("counted", "Counted."),
        raw("fetch", "Fetch it.\r"),
        wait_for("fetched", "Fetched."),
        raw("run", "Start it.\r"),
        wait_for("notified", "Notified."),
        post("inspect", &url),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    // Inspect the real files before the switch, after the switch, and while the
    // selected Session still owns its output.
    let (departing_peer, output, peer, server) = std::thread::scope(|scope| {
        let temp = &probe.temp;
        let listener = &listener;
        let inspect = scope.spawn(move || {
            let socket = next_post(listener);
            let files = tree(temp);
            let task = files.iter().find(|path| path.ends_with(".output")).unwrap();
            let departing = temp.join(task);
            let departing_tasks = departing.parent().unwrap().to_path_buf();
            assert!(!departing_tasks.ends_with(format!("{U}/tasks")));
            assert!(fs::read_to_string(&departing).unwrap().contains("departing"));
            let departing_peer = departing.with_file_name("peer.output");
            fs::write(&departing_peer, "departing peer").unwrap();
            respond(socket);

            let socket = next_post(listener);
            assert!(!departing.exists());
            assert_eq!(fs::read_to_string(&departing_peer).unwrap(), "departing peer");
            assert!(departing_tasks.is_dir());
            let server = receiver.receive(
                move |_, stream| {
                    write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\r\n",
                        payload.len()
                    )
                    .unwrap();
                    stream.write_all(payload).unwrap();
                },
                1,
            );
            respond(socket);

            let socket = next_post(listener);
            let files = tree(temp);
            let output = files
                .iter()
                .filter(|path| path.ends_with(".output"))
                .map(|path| temp.join(path))
                .find(|path| path != &departing_peer)
                .unwrap();
            assert!(output.parent().unwrap().ends_with(format!("{U}/tasks")));
            assert!(fs::read_to_string(&output).unwrap().contains("finished"));
            let peer = output.with_file_name("peer.output");
            fs::write(&peer, "peer").unwrap();
            respond(socket);
            (departing_peer, output, peer, server)
        });
        let capture = probe.launch_with(
            &[
                "--permission-mode",
                "default",
                "--allowedTools",
                "Bash",
                "WebFetch(domain:127.0.0.1)",
            ],
            &ws,
            SIZE,
            &steps,
            &env,
        );
        assert_eq!(capture.exit_code(), 0);
        inspect.join().unwrap()
    });
    assert!(server.join().unwrap()[0].starts_with("GET /blob "));
    let saved_files: Vec<_> = fs::read_dir(&results)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    let bash_saved = saved_files
        .iter()
        .find(|path| path.extension().is_some_and(|ext| ext == "txt"))
        .unwrap_or_else(|| panic!("missing Bash long output in {saved_files:?}"));
    assert!(fs::read_to_string(bash_saved).unwrap().ends_with("40000\n"));
    let fetched = saved_files
        .iter()
        .find(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("webfetch-") && name.ends_with(".bin"))
        })
        .unwrap_or_else(|| panic!("missing WebFetch binary output in {saved_files:?}"));
    assert_eq!(fs::read(fetched).unwrap(), payload);
    assert_eq!(
        fs::read_to_string(departing_peer).unwrap(),
        "departing peer"
    );
    assert!(!output.exists());
    assert_eq!(fs::read_to_string(peer).unwrap(), "peer");
}

fn checked_journal_record(line: &str) -> serde_json::Value {
    const TAIL: usize = r#","crc":"00000000"}"#.len();
    let start = line
        .len()
        .checked_sub(TAIL)
        .unwrap_or_else(|| panic!("journal line missing crc: {line}"));
    let hex = line[start..]
        .strip_prefix(r#","crc":""#)
        .and_then(|rest| rest.strip_suffix(r#""}"#))
        .unwrap_or_else(|| panic!("journal line malformed crc: {line}"));
    let body = format!("{}}}", &line[..start]);
    let mut crc = flate2::Crc::new();
    crc.update(body.as_bytes());
    assert_eq!(
        u32::from_str_radix(hex, 16).unwrap(),
        crc.sum(),
        "journal checksum mismatch: {line}"
    );
    serde_json::from_str(&body).unwrap()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn slash_resume_clears_launch_effort() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Reply.");
    let env = environment(&mock);
    for prompt in ["Alpha topic.", "Bravo topic."] {
        probe.launch_with(&[], &ws, SIZE, &prompt_steps(prompt, "Reply."), &env);
    }
    let mut steps = vec![
        wait_for("list", "Bravo topic."),
        keys("launch", &["Enter"]),
        wait_for("effort", "◐ medium · /effort"),
        common::shell::raw("again", "/resume\r"),
        wait_for("picker", "Resume session"),
        keys("selected", &["Enter"]),
        wait_for("switched", "❯ Alpha topic."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&["--resume"], &ws, SIZE, &steps, &env);
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.snapshot_time("switched") - capture.input_times("launch")[0] < 10000);
    assert_eq!(row(capture.screen("switched"), 35), "");
    for label in ["effort", "selected", "switched"] {
        assert_eq!(
            row(capture.screen(label), 39),
            common::shell::DEFAULT_FOOTER
        );
    }
}

/// terminal/esc-in-pickers-120x40.json, expected.resume.withSearchText and files.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn slash_resume_search_esc_keeps_the_launch_session() {
    use common::shell::{assert_drawn_cursor, inverse_cells, post};

    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Mock reply for resume.");
    let env = environment(&mock);
    let seed = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &prompt_steps("hello there", "Mock reply for resume."),
        &env,
    );
    assert_eq!(seed.exit_code(), 0);
    let saved = probe.profile.join("projects").join(&journals(&probe)[0]);
    let before = fs::read(&saved).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/check", listener.local_addr().unwrap());
    let mut steps = vec![
        wait_for("composer", MODEL),
        text("command", "/resume"),
        keys("list", &["Enter"]),
        keys("search", &["Up"]),
        text("miss", "zz"),
        keys("clear", &["Esc"]),
        keys("back", &["Esc"]),
        // The frame compared below: the cancelled command's rows and the composer's footer.
        quick(keys("cancel-key", &["Esc"])),
        quick(wait_for("cancelled", "Resume cancelled")),
        wait_for("cancel", common::shell::DEFAULT_FOOTER),
        post("journal", &url),
        text("next", "Follow up."),
        keys("send", &["Enter"]),
        wait_for("reply", "● Mock reply for resume."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let (capture, journal) = std::thread::scope(|scope| {
        let check = scope.spawn(|| {
            let socket = next_post(&listener);
            let journal = fs::read_to_string(saved.with_file_name(format!("{U}.jsonl")));
            respond(socket);
            journal.unwrap()
        });
        let capture = probe.launch_with(&["--session-id", U], &ws, SIZE, &steps, &env);
        (capture, check.join().unwrap())
    });
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(fs::read(&saved).unwrap(), before);
    let commands: Vec<_> = journal
        .lines()
        .map(checked_journal_record)
        .filter(|record| record["subtype"] == "local_command")
        .collect();
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0]["line"], "/resume");
    assert_eq!(
        commands[0]["result"],
        serde_json::json!(["Resume cancelled"])
    );
    assert_screen(capture.screen("after-exit"), &hint_rows(U), "cancel");
    assert_eq!(probe.history().last().unwrap()["sessionId"].str(), U);
    let requests = rewind_requests(&mock);
    assert_eq!(requests.len(), 2);
    let messages = &requests[1]["messages"];
    assert!(!messages.to_string().contains("hello there"));
    assert!(!messages.to_string().contains("/resume"));
    let user = messages
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["role"] == "user")
        .unwrap();
    let content = user["content"].as_array().unwrap();
    assert_eq!(content.last().unwrap()["text"], "Follow up.");

    for label in ["list", "back"] {
        assert_eq!(row(capture.screen(label), 35), "  ❯ hello there");
        assert!(inverse_cells(capture.screen(label)).is_empty());
    }
    for label in ["search", "clear"] {
        assert_eq!(row(capture.screen(label), 34), "  ⌕ type to search");
        assert_eq!(
            row(capture.screen(label), 39),
            "  ↓ to navigate · Esc to go back"
        );
        assert_drawn_cursor(capture.screen(label), 34, 4, label);
    }
    let miss = capture.screen("miss");
    assert_eq!(row(miss, 37), "  No sessions match \"zz\".");
    assert_eq!(row(miss, 39), "  Esc to clear");
    assert_drawn_cursor(miss, 35, 6, "miss");
    let fixture = common::fixture("terminal/esc-in-pickers-120x40.json");
    let rows = &fixture["expected"]["resume"]["listFocused"]["rowsAfter"];
    let cancelled = capture.screen("cancel");
    for (n, expected) in fixture_rows(rows, SIZE.0, "") {
        // ADR 0025 substitutes the idle manual row from authorization/mode-cycle-no-auto-120x40.json
        // for the auto row in terminal/esc-in-pickers-120x40.json, without the timed agents hint.
        let expected = expected.trim_end_matches(" · ← for agents").replace(
            "  ⏵⏵ auto mode on (shift+tab to cycle)",
            common::shell::DEFAULT_FOOTER,
        );
        assert_eq!(
            row(cancelled, n).replace('\u{a0}', " ").trim_end(),
            expected.trim_end(),
            "cancel row {n}"
        );
    }
    assert_drawn_cursor(cancelled, 37, 2, "cancel");
}

/// `step`, its snapshot taken once the `rows` that hold no recorded placeholder are drawn: each
/// run of consecutive ones is waited for, as the first new row alone can stand in a half-drawn
/// frame.
fn settled(step: Step, rows: &[(usize, String)]) -> Vec<Step> {
    let label = step.label();
    let mut runs: Vec<Vec<(usize, String)>> = Vec::new();
    for (at, text) in rows.iter().filter(|(_, text)| !text.contains('{')) {
        match runs.last_mut() {
            Some(run) if run.last().unwrap().0 + 1 == *at => run.push((*at, text.clone())),
            _ => runs.push(vec![(*at, text.clone())]),
        }
    }
    let mut steps = vec![acting(step)];
    for (n, run) in runs.iter().enumerate() {
        steps.push(match n + 1 == runs.len() {
            true => wait_for_rows(&label, run, SIZE.1),
            false => quick(wait_for_rows(&format!("{label} {n}"), run, SIZE.1)),
        });
    }
    steps
}

/// The picker's last words, drawn with the rest of its frame above them. A key read before that
/// frame is whole is dropped.
const PICKER_END: &str = "rename · Esc to close";

/// What the footer says more while a Turn runs.
const INTERRUPT: &str = "esc to interrupt";

/// sessions/resume-picker-and-continue-120x40.json, launches 6 and 7.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn slash_resume_cancels_then_replaces_the_transcript_in_place() {
    let fixture = common::fixture("sessions/resume-picker-and-continue-120x40.json");
    let launch = &fixture["launches"][5];
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws-a");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:Alpha reply.",
            "--respond",
            "reply:Bravo reply.",
            "--respond",
            "reply:Charlie reply.",
            "--respond",
            "reply:Delta reply.",
        ],
    );
    let env = environment(&mock);
    for (flag, id, prompt, reply) in [
        ("--session-id", U, "Alpha topic.", "Alpha reply."),
        ("--session-id", CHILD, "Bravo topic.", "Bravo reply."),
        ("--resume", CHILD, "Charlie topic.", "Charlie reply."),
    ] {
        let capture = probe.launch_with(&[flag, id], &ws, SIZE, &prompt_steps(prompt, reply), &env);
        assert_eq!(capture.exit_code(), 0);
    }
    // Launch 6's first frame is an ordinary launch. Compare with a shell that
    // never opens the picker, including its existing missing timed notices.
    let mut control = vec![wait_for("initial", common::shell::DEFAULT_FOOTER)];
    control.extend(exit_by_ctrl_c_twice());
    let baseline = probe.launch_with(&[], &ws, SIZE, &control, &env);
    let recorded = |step: usize| -> Vec<(usize, String)> {
        let rows = fixture_rows(&launch["steps"][step]["rows"], SIZE.0, "");
        let overline = "▔".repeat(SIZE.0);
        (rows.into_iter())
            .map(|(at, text)| (at, text.replace("{overlineFullWidth}", &overline)))
            .collect()
    };
    let with_footer = |step: usize| {
        let mut rows = recorded(step);
        rows.push((39, common::shell::DEFAULT_FOOTER.to_owned()));
        rows
    };
    let mut steps = vec![wait_for("composer", common::shell::DEFAULT_FOOTER)];
    // Keys in the opening batch precede the first frame and must be dropped.
    let list = common::shell::raw("list", "/resume\r\x1b[B\r");
    steps.extend(settled(list, &recorded(0)));
    steps.extend(settled(keys("cancel", &["Esc"]), &with_footer(1)));
    steps.extend([
        acting(text("again", "/resume")),
        wait_gone("again", "? for shortcuts"),
        acting(keys("open", &["Enter"])),
        wait_for("open", PICKER_END),
    ]);
    steps.extend(settled(keys("older", &["Down"]), &recorded(2)));
    let selected = common::shell::raw("selected", "\rearly\r");
    steps.extend(settled(selected, &with_footer(3)));
    steps.push(sleep("expired", 10600));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &ws, SIZE, &steps, &env);
    assert_eq!(capture.exit_code(), 0);
    for n in [35, 39] {
        assert_eq!(
            row(capture.screen("composer"), n),
            row(baseline.screen("initial"), n)
        );
    }
    for (i, label) in ["list", "cancel", "older", "selected"].iter().enumerate() {
        let screen = capture.screen(label);
        for (n, expected) in recorded(i) {
            let actual = row(screen, n);
            if expected.contains("{age}") {
                let (age, size) = actual.split_once(" · HEAD · ").unwrap();
                assert!(age.trim() == "now" || age.ends_with(" ago"));
                assert!(size.strip_suffix("KB").unwrap().parse::<f64>().is_ok());
            } else if expected.contains("{verb}") {
                assert!(actual.contains(" · done "));
            } else {
                assert_eq!(actual, expected, "{label} row {n}");
            }
        }
    }
    assert_eq!(
        row(capture.screen("cancel"), 39),
        common::shell::DEFAULT_FOOTER
    );
    assert_eq!(
        row(capture.screen("again"), 39),
        common::shell::DRAFT_FOOTER
    );
    assert_eq!(row(capture.screen("expired"), 35), "");
    assert_eq!(
        row(capture.screen("expired"), 39),
        common::shell::DEFAULT_FOOTER
    );
    // Without the timed agents suffix, /resume has no ten-second footer change.
    assert!(capture.snapshot_time("expired") - capture.snapshot_time("selected") >= 10000);
    assert_eq!(
        row(capture.screen("selected"), 39),
        row(capture.screen("expired"), 39)
    );
    assert_screen(capture.screen("after-exit"), &hint_rows(U), "selected");
    assert_eq!(requested(&mock), [MODEL; 3]);
    let history = probe.history();
    assert_eq!(history.len(), 4);
    assert_eq!(history[3]["display"].str(), "/resume");
    let original = history[3]["sessionId"].str();
    let kept = journals(&probe);
    assert_eq!(kept.len(), 3);
    let journal = kept.iter().find(|path| path.contains(original)).unwrap();
    let raw = fs::read_to_string(probe.profile.join("projects").join(journal)).unwrap();
    assert_eq!(raw.matches("Resume cancelled").count(), 1);
    assert_eq!(raw.matches("/resume").count(), 1);
    // Launch 7 continues Alpha even though launch 6 sent no prompt.
    let prompt = fixture["launches"][6]["steps"][1]["input"]["text"].str();
    let journals_before: Vec<_> = kept
        .iter()
        .map(|path| {
            let file = probe.profile.join("projects").join(path);
            let before = fs::read_to_string(&file).unwrap();
            (file, before)
        })
        .collect();
    let mut steps = vec![
        wait_for("restored", MODEL),
        text("delta", prompt),
        keys("send", &["Enter"]),
        wait_for("reply", "Delta reply."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let continued = probe.launch_with(&["--continue"], &ws, SIZE, &steps, &env);
    assert_eq!(row(continued.screen("restored"), 8), "● Alpha reply.");
    assert_eq!(continued.exit_code(), 0);
    assert_screen(continued.screen("after-exit"), &hint_rows(U), "continue");
    let requests = rewind_requests(&mock);
    assert_eq!(requests.len(), 4, "launch 7 must send Delta");
    assert_eq!(requests[3]["model"], MODEL);
    let messages = requests[3]["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 4);
    assert_eq!(messages[0]["role"], "user");
    let first = messages[0]["content"].as_array().unwrap();
    assert!(first.len() > 1);
    assert_eq!(first.last().unwrap()["text"], "Alpha topic.");
    assert_eq!(messages[1]["role"], "system");
    assert_eq!(messages[2]["role"], "assistant");
    assert_eq!(messages[2]["content"][0]["text"], "Alpha reply.");
    assert_eq!(
        messages[3],
        serde_json::json!({
            "role": "user",
            "content": [{
                "type": "text",
                "text": prompt,
                "cache_control": {"type": "ephemeral"},
            }],
        })
    );
    assert_eq!(journals(&probe), kept);
    assert!(kept
        .iter()
        .any(|path| path.ends_with(&format!("{U}.jsonl"))));
    let mut delta_clock = None;
    for (file, before) in journals_before {
        let after = fs::read_to_string(&file).unwrap();
        if file.ends_with(format!("{U}.jsonl")) {
            let appended = after.strip_prefix(&before).unwrap();
            let leaf = before
                .lines()
                .rev()
                .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
                .find(|record| record.get("uuid").is_some())
                .unwrap();
            // ADR 0010 keeps Ryuzi's journal format. Launch 7 adds a snapshot
            // and the complete Turn, with the route on the prompt.
            let records: Vec<serde_json::Value> =
                appended.lines().map(checked_journal_record).collect();
            let [snapshot, user, reply, end] = records.as_slice() else {
                panic!("unexpected Delta records: {records:#?}");
            };
            assert_eq!(snapshot["type"], "file-history-snapshot");
            assert_eq!(snapshot["messageId"], user["uuid"]);
            assert_eq!(snapshot["snapshot"]["messageId"], user["uuid"]);
            assert_eq!(
                snapshot["snapshot"]["trackedFileBackups"],
                serde_json::json!({})
            );
            assert!(snapshot["snapshot"]["timestamp"].is_string());
            assert_eq!(snapshot["isSnapshotUpdate"], false);
            let mut parent = &leaf["uuid"];
            for record in [user, reply, end] {
                assert_eq!(record["sessionId"], U);
                assert_eq!(record["parentUuid"], *parent);
                assert!(record["uuid"].is_string());
                assert!(record["timestamp"].is_string());
                assert_eq!(record["recipient"], leaf["recipient"]);
                assert_eq!(record["entrypoint"], "cli");
                assert_eq!(record["cwd"], leaf["cwd"]);
                parent = &record["uuid"];
            }
            assert_eq!(user["type"], "user");
            assert_eq!(user["model"], format!("anthropic::{MODEL}"));
            assert_eq!(user["message"]["content"], prompt);
            assert_eq!(reply["type"], "assistant");
            assert_eq!(reply["message"]["content"][0]["text"], "Delta reply.");
            assert_eq!(end["type"], "system");
            assert_eq!(end["subtype"], "turn_duration");
            assert!(end["durationMs"].is_u64());
            delta_clock = Some(end["clock"].as_str().unwrap().to_owned());
        } else {
            assert_eq!(after, before);
        }
    }
    let delta_clock = delta_clock.unwrap();
    assert_eq!(probe.history().last().unwrap()["sessionId"].str(), U);
    let log = mock.log();
    let delta = log
        .iter()
        .filter(|r| r["type"].str() == "request")
        .nth(3)
        .unwrap();
    // ADR 0037 deliberately omits the Session header recorded in launch 7 of
    // sessions/resume-picker-and-continue-120x40.json.
    for header in delta["headers"].array() {
        let name = header[0].str();
        assert!(!name.to_ascii_lowercase().contains("session"), "{name}");
    }
    // Reopen the intact append. resume_skips_only_the_record_with_a_bad_checksum
    // covers a damaged reply with valid JSON.
    let mut steps = vec![wait_for("reopened", MODEL)];
    steps.extend(exit_by_ctrl_c_twice());
    let reopened = probe.launch_with(&["--resume", U], &ws, SIZE, &steps, &env);
    assert_eq!(reopened.exit_code(), 0);
    let screen = reopened.screen("reopened");
    let rows: Vec<_> = (0..SIZE.1).map(|n| row(screen, n)).collect();
    assert!(rows.contains(&format!("❯ {prompt}")), "{rows:#?}");
    let reply_row = rows
        .iter()
        .position(|row| row == "● Delta reply.")
        .unwrap_or_else(|| panic!("missing Delta reply row: {rows:#?}"));
    assert!(
        rows[reply_row + 2].starts_with("✻ ")
            && rows[reply_row + 2].ends_with(&format!(" · done {delta_clock}")),
        "{rows:#?}"
    );
    assert_eq!(requested(&mock), [MODEL; 4]);
}

/// sessions/resume-picker-and-continue-120x40.json, launches 1–5, 9 and printSessionsOnly.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn bare_resume_lists_previews_and_reopens_only_shell_sessions_in_this_project() {
    let fixture = common::fixture("sessions/resume-picker-and-continue-120x40.json");
    let launches = &fixture["launches"];
    let args = [fixture["argv"][0].str()];
    let probe = Probe::new();
    let a = probe.dir(r"home\ws-a");
    let b = probe.dir(r"home\ws-b");
    probe.seed_profile(&[&a, &b]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:Alpha reply.",
            "--respond",
            "reply:Bravo reply.",
            "--respond",
            "reply:Charlie reply.",
            "--respond",
            "reply:Print reply.",
        ],
    );
    let env = environment(&mock);
    for (prompt, reply) in [
        ("Alpha topic.", "Alpha reply."),
        ("Bravo topic.", "Bravo reply."),
    ] {
        let capture = probe.launch_with(&[], &a, SIZE, &prompt_steps(prompt, reply), &env);
        assert_eq!(capture.exit_code(), 0);
    }
    let saved = journals(&probe);
    assert_eq!(saved.len(), 2);
    let history = probe.history();
    let id = history[1]["sessionId"].str();
    // The cancelled picker's inbox leaves the profile's sessions/ folder, empty, as launch 1 of
    // the recording adds 'sessions/ (empty)'; the earlier shells removed it at exit. Only the
    // empty folder is ignored: a file left in it still differs.
    let sessions = format!("{}/sessions", probe.profile.display());
    let compared = |ws: &Path| {
        let mut entries = files(&probe, ws);
        entries.retain(|(path, bytes)| !(path == &sessions && bytes.is_none()));
        entries
    };
    let cancel = |ws: &Path, mut steps: Vec<Step>| {
        let before = compared(ws);
        steps.extend([keys("close", &["Esc"]), wait_exit("exit")]);
        let capture = probe.launch_with(&args, ws, SIZE, &steps, &env);
        assert_eq!(capture.exit_code(), 1);
        let start = capture.screen("list");
        common::shell::assert_shell_modes(start, true, "list");
        assert_eq!(start["title"].str(), format!("{COMMAND} · resume"));
        let after = capture.screen("after-exit");
        assert_restored(after, "cancel");
        assert_screen(after, &[], "cancel");
        assert_eq!(after["cursor"]["row"].integer(), 0);
        assert_eq!(after["cursor"]["col"].integer(), 0);
        assert!(compared(ws) == before);
        capture
    };
    let list = || wait_for("list", "Resume session");
    let nav = cancel(
        &a,
        vec![
            list(),
            keys("next", &["Down"]),
            keys("wrap", &["Down"]),
            keys("search", &["Up"]),
            keys("back", &["Esc"]),
        ],
    );
    for (index, label) in [
        (0, "list"),
        (1, "next"),
        (2, "wrap"),
        (3, "search"),
        (0, "back"),
    ] {
        let screen = nav.screen(label);
        let rows = &launches[2]["steps"][index]["rows"];
        for (n, expected) in fixture_rows(rows, SIZE.0, "") {
            let actual = row(screen, n);
            if expected.contains("{age}") {
                let (age, size) = actual.split_once(" · HEAD · ").unwrap();
                assert!(age.trim() == "now" || age.ends_with(" ago"));
                let kb = size.strip_suffix("KB").unwrap();
                assert!(kb.parse::<f64>().is_ok() && !kb.ends_with(".0"));
            } else {
                assert_eq!(actual, expected, "{label} row {n}");
            }
        }
    }
    let preview = cancel(
        &a,
        vec![list(), text("preview", " "), keys("back", &["Esc"])],
    );
    let screen = preview.screen("preview");
    let rows = &launches[3]["steps"][1]["rows"];
    assert!(row(screen, 0).ends_with(&format!("{PRODUCT} v{VERSION}")));
    assert!(row(screen, 1).contains(MODEL));
    assert!(row(screen, 2).ends_with(r"~\ws-a"));
    assert_eq!(row(screen, 5), rows["5"].str());
    assert_eq!(row(screen, 7).chars().count(), 119);
    assert!(row(screen, 7).ends_with(MODEL));
    assert_eq!(row(screen, 8), rows["8"].str());
    assert!(row(screen, 10).contains(" · done "));
    assert!(row(screen, 12).ends_with(" ago · 2 messages · HEAD"));
    assert_eq!(row(screen, 13), rows["13"].str());
    assert_eq!(row(preview.screen("back"), 7), "  ❯ Bravo topic.");
    assert_eq!(requested(&mock), [MODEL, MODEL]);

    let mut steps = vec![
        list(),
        sleep("hold picker", 6000),
        keys("select", &["Enter"]),
        sleep("before expiry", 8500),
        sleep("after expiry", 2100),
    ];
    steps.extend(prompt_steps("Charlie topic.", "Charlie reply."));
    let resumed = probe.launch_with(&args, &a, SIZE, &steps, &env);
    assert_eq!(resumed.exit_code(), 0);
    let start = resumed.screen("composer");
    // authorization/mode-cycle-no-auto-120x40.json without the timed agents suffix.
    for label in ["select", "before expiry"] {
        let screen = resumed.screen(label);
        assert_eq!(row(screen, 35), format!("{:>118}", "◐ medium · /effort"));
        assert_eq!(row(screen, 39), common::shell::DEFAULT_FOOTER);
    }
    assert_eq!(row(start, 35), "");
    assert_eq!(row(start, 39), common::shell::DEFAULT_FOOTER);
    // The terminal diff can position the cursor between words of the same line.
    let first = resumed
        .output_time_of("/effort", resumed.input_times("select")[0])
        .unwrap();
    let expired = resumed
        .output_times()
        .into_iter()
        .find(|&at| at > resumed.snapshot_time("before expiry"))
        .unwrap();
    assert!((9500..=10500).contains(&(expired - first)));
    assert_eq!(start["title"].str(), format!("▜ {PRODUCT}"));
    assert_eq!(row(start, 6), "❯ Bravo topic.");
    assert_eq!(row(start, 8), "● Bravo reply.");
    assert_eq!(row(start, 37), "❯ ");
    assert_eq!(row(resumed.screen("reply"), 12), "❯ Charlie topic.");
    assert_eq!(row(resumed.screen("reply"), 14), "● Charlie reply.");
    assert_screen(resumed.screen("after-exit"), &hint_rows(id), "selected");
    assert_eq!(journals(&probe), saved);
    assert_eq!(probe.history()[2]["sessionId"].str(), id);
    let requests = rewind_requests(&mock);
    assert_eq!(requests.len(), 3);
    let messages = requests[2]["messages"].to_string();
    for expected in ["Bravo topic.", "Bravo reply.", "Charlie topic."] {
        assert!(messages.contains(expected));
    }
    assert!(!messages.contains("Alpha topic."));
    // Launch 6's updated last prompt, viewed from the flag. Enter in preview
    // selects the focused Session (chunk-a0n7jvjg.js, Gn).
    let mut steps = vec![
        list(),
        keys("older", &["Down"]),
        text("preview", " "),
        keys("resume", &["Enter"]),
        wait_for("restored", "❯ "),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let older = probe.launch_with(&args, &a, SIZE, &steps, &env);
    assert_eq!(row(older.screen("list"), 7), "  ❯ Charlie topic.");
    assert_eq!(row(older.screen("preview"), 5), "❯ Alpha topic.");
    assert_eq!(row(older.screen("restored"), 8), "● Alpha reply.");
    assert_eq!(older.exit_code(), 0);
    for print in [false, true] {
        if print {
            assert!(probe
                .run_piped_with(&["-p", "Print."], &b, &env)
                .status
                .success());
        }
        let empty = cancel(&b, vec![list()]);
        let rows = fixture_rows(&launches[8]["steps"][0]["rows"], SIZE.0, "");
        assert_screen(empty.screen("list"), &rows, "empty");
    }
    assert_eq!(requested(&mock).len(), 4);
    probe.assert_no_provider_request();
}

/// fixtures/sessions/resume-picker-and-continue-120x40.json launch 8 and printSessionsOnly:
/// `--continue` in a project without a Session, and in one with only a print Session, is refused
/// before the shell opens with the fixture's row 0, the console named and the print Session
/// unchanged.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn continue_without_a_shell_session_is_refused_with_the_console_named() {
    let fixture = common::fixture("sessions/resume-picker-and-continue-120x40.json");
    let launch = &fixture["launches"][7];
    assert_eq!(launch["argv"].strings(), ["--continue"]);
    let expected = &launch["expected"];
    assert_eq!(expected["title"].str(), "{command}");
    assert_eq!(expected["cursor"].str(), "row 1, column 0, shown");
    let line = expected["rows"]["0"].str();

    let probe = Probe::new();
    let ws_b = probe.dir("ws-b");
    probe.seed_profile(&[&ws_b]);
    let mock = MockProvider::start(&probe.dir("mock"), "Alpha reply.");
    assert_refused_before_the_shell(&probe, &mock, &ws_b, &["--continue"], line);

    let print = probe.run_piped_with(&["-p", "Alpha topic."], &ws_b, &environment(&mock));
    assert_eq!(print.status.code(), Some(0), "the print Session");
    assert_eq!(journals(&probe).len(), 1, "the print Session's journal");
    assert_refused_before_the_shell(&probe, &mock, &ws_b, &["--continue"], line);
    probe.assert_no_provider_request();
}

/// fixtures/terminal/classic-stream-and-esc-120x40.json rows 21 to 24 and exit-paths.json's
/// classic exit: in the classic renderer the hint follows the frame's footer after one blank row,
/// and the cursor ends in column 0 of the row after it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_classic_exit_hint_follows_the_footer_after_a_blank_row() {
    let fixture = common::fixture("terminal/classic-stream-and-esc-120x40.json");
    let rows = fixture["steps"]
        .array()
        .iter()
        .filter_map(|step| step.get("mainScreen"))
        .find(|rows| rows.get("23").is_some())
        .expect("the main screen after the exit");
    let footer = rows["21"].str();
    assert!(rows.get("22").is_none(), "row 22 is blank");

    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(CLASSIC);
    let mock = MockProvider::start(&probe.dir("mock"), "Classic reply.");
    let capture = probe.launch_with(
        &[],
        &ws,
        SIZE,
        &prompt_steps("Classic topic.", "Classic reply."),
        &environment(&mock),
    );
    assert_eq!(capture.exit_code(), 0);
    let after = capture.screen("after-exit");
    assert_restored(after, "classic exit");
    let kept = journals(&probe);
    assert_eq!(kept.len(), 1, "{kept:?}");
    let id = kept[0]
        .rsplit_once('/')
        .and_then(|(_, name)| name.strip_suffix(".jsonl"))
        .unwrap();
    let first = substitute(rows["23"].str(), SIZE.0, "");
    let hint = (0..SIZE.1)
        .find(|index| row(after, *index) == first)
        .expect("the hint's first row");
    assert!(hint >= 2, "the hint is at row {hint}");
    assert_eq!(row(after, hint - 1), "", "the row above the hint");
    assert!(
        row(after, hint - 2).starts_with(footer),
        "the footer above the blank row: {:?}",
        row(after, hint - 2)
    );
    let second = substitute(rows["24"].str(), SIZE.0, "").replace("{sessionId}", id);
    assert_eq!(row(after, hint + 1), second);
    assert_eq!(after["cursor"]["row"].integer() as usize, hint + 2);
    assert_eq!(after["cursor"]["col"].integer(), 0);
    assert_eq!(requested(&mock), [MODEL]);
    probe.assert_no_provider_request();
}

/// Fixtures clear-and-export and export-dialog-and-paths: both export paths read the visible
/// transcript, an explicit path refuses a duplicate, and /clear leaves the old Session and
/// Workspace files while rerouting the next Turn to a fresh journal.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn exports_and_clear_act_on_the_selected_history() {
    let probe = Probe::new();
    let workspace = probe.dir(r"home\ws-a");
    probe.seed_profile(&[&workspace]);
    const RELAY_KEY: &str = "test-relay-credential-p15-opaque";
    let reply = format!("reply:Alpha reply. Echoed relay credential {RELAY_KEY}.");
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            &reply,
            "--respond",
            "reply:Bravo reply.",
            "--respond",
            "reply:Charlie reply.",
            "--respond",
            "reply:Delta reply.",
        ],
    );
    let dest = workspace.join("dialog.txt");
    fs::write(&dest, b"Before the confirmed overwrite.").unwrap();
    let result = |path: &Path| format!("Conversation exported to {}", path.display());
    let subfolder = workspace.join("sub").join("conv.md");
    // Leave enough room for the complete absolute receipt even under a long test root.
    let width = SIZE
        .0
        .max(5 + result(&subfolder).chars().map(cell_width).sum::<usize>());
    let token = format!("AKIA{}", "1".repeat(16));
    let prompt = format!("Alpha topic. {token}");
    let enter = |label, draft| [text(label, draft), keys("submit", &["Enter"])];
    let mut steps = vec![
        wait_for("approve relay key", "Detected a custom API key"),
        keys("use relay key", &["Up", "Enter"]),
        wait_for("composer", MODEL),
    ];
    steps.extend(enter("first prompt", &prompt));
    steps.push(wait_for("first reply", "Alpha reply."));
    steps.extend(enter("export", "/export conv"));
    let first_result = result(&workspace.join("conv.txt"));
    steps.push(wait_for("export result", &first_result));
    steps.extend(enter("repeat export", "/export conv.txt"));
    steps.push(wait_for("existing file", "the file already exists"));
    // The file export uses 80 columns, regardless of the live console width.
    steps.push(resize("file width", 80, SIZE.1));
    steps.push(resize("restore width", width, SIZE.1));
    steps.extend(enter("export subfolder", "/export sub/conv.md"));
    steps.push(wait_for("subfolder saved", &result(&subfolder)));
    steps.extend(enter("export dialog", "/export"));
    steps.extend([
        wait_for("destination", "Export conversation"),
        keys("focus file", &["Down"]),
        wait_for("file focused", "❯ Save to file"),
        keys("choose file", &["Enter"]),
        wait_for("filename", "File name"),
        keys("select filename", &["Home"]),
        keys("remove default", &["Delete"; 65]),
    ]);
    steps.extend(enter("name existing file", "dialog.txt"));
    steps.extend([
        wait_for("overwrite dialog", "Overwrite this file?"),
        keys("return to filename", &["Enter"]),
        wait_for("kept filename", "> dialog.txt"),
        keys("back to destinations", &["Esc"]),
        wait_for("destination again", "❯ Copy to clipboard"),
        keys("cancel export", &["Esc"]),
        wait_for("cancelled export", "Export cancelled"),
    ]);
    steps.extend(enter("export again", "/export"));
    steps.extend([
        wait_for("choose destination again", "Export conversation"),
        keys("choose file again", &["Down", "Enter"]),
        wait_for("filename again", "File name"),
        keys("clear name start", &["Home"]),
        keys("clear name", &["Delete"; 65]),
    ]);
    steps.extend(enter("overwrite existing file", "dialog.txt"));
    steps.extend([
        wait_for("overwrite dialog again", "Overwrite this file?"),
        keys("focus yes", &["Down"]),
        wait_for("yes focused", "❯ Yes, overwrite"),
        keys("confirm overwrite", &["Enter"]),
        wait_for("overwritten", &result(&dest)),
    ]);
    steps.extend(enter("clear", "/clear"));
    steps.push(wait_for("cleared", "❯ /clear"));
    steps.extend(enter("second prompt", "Bravo topic."));
    steps.push(wait_for("second reply", "Bravo reply."));
    steps.extend(exit_by_ctrl_c_twice());
    let mut env = environment(&mock).to_vec();
    env.push(("ANTHROPIC_API_KEY", RELAY_KEY.into()));
    let capture = probe.launch_with(&[], &workspace, (width, SIZE.1), &steps, &env);
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(row(capture.screen("destination"), 33), "▔".repeat(width));
    assert_eq!(
        row(capture.screen("destination"), 34),
        "  Export conversation"
    );
    assert_eq!(
        row(capture.screen("destination"), 36),
        "  ❯ Copy to clipboard  Copy the conversation to your system clipboard"
    );
    assert_eq!(
        row(capture.screen("destination"), 39),
        "  ↑/↓ to navigate · Enter to select · Esc to cancel"
    );
    let filename_row = row(capture.screen("filename"), 37);
    let name = filename_row
        .strip_prefix("  > ")
        .expect("default filename row");
    let stamp = name
        .strip_suffix("-alpha-topic-token.txt")
        .expect("redacted prompt slug");
    assert!(stamp.bytes().enumerate().all(|(i, b)| {
        if [4, 7, 10].contains(&i) {
            b == b'-'
        } else {
            b.is_ascii_digit()
        }
    }));
    assert_eq!(stamp.len(), 17);
    let overwrite = capture.screen("overwrite dialog");
    assert_eq!(row(overwrite, 30), "▔".repeat(width));
    assert_eq!(row(overwrite, 31), "  Overwrite this file?");
    assert_eq!(row(overwrite, 34), format!("  {}", dest.display()));
    assert_eq!(row(overwrite, 36), "  ❯ No, change the name");
    assert_eq!(row(overwrite, 37), "    Yes, overwrite");
    assert_eq!(row(overwrite, 39), "  Enter to confirm · Esc to go back");
    let screen: Vec<_> = capture.screen("export result")["rows"]
        .array()
        .iter()
        .map(|line| line.str().trim_end())
        .collect();
    let result_row = format!("  ⎿ \u{a0}{first_result}");
    assert!(screen.contains(&result_row.as_str()));
    let header_at = screen
        .iter()
        .position(|line| line.ends_with(&format!("{PRODUCT} v{VERSION}")))
        .expect("Session header");
    let worked = screen
        .iter()
        .find(|line| line.starts_with("✻ Worked for "))
        .expect("Turn completion");

    let exported = fs::read_to_string(workspace.join("conv.txt")).unwrap();
    let mut expected = screen[header_at..header_at + 3].to_vec();
    expected.extend([
        "",
        "",
        "❯ Alpha topic. <token>",
        "",
        "● Alpha reply. Echoed relay credential <token>.",
        "",
        worked,
    ]);
    assert_eq!(exported, expected.join("\n"));

    let subcopy = fs::read_to_string(subfolder).unwrap();
    let narrow = capture.screen("file width");
    let start = (0..SIZE.1)
        .find(|i| row(narrow, *i) == "❯ /export conv")
        .expect("first export at file width");
    let first_rows = (start + 1..SIZE.1)
        .map(|i| row(narrow, i))
        .take_while(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(first_rows.starts_with("  ⎿ \u{a0}Conversation exported to"));
    let expected_subcopy = format!(
        "{exported}\n\n❯ /export conv\n{first_rows}\n\n❯ /export conv.txt\n\
         {}\n     overwrite it",
        "  ⎿ \u{a0}Couldn't export conversation: the file already exists · run /export to"
    );
    assert_eq!(subcopy, expected_subcopy);
    let overwritten = fs::read_to_string(&dest).unwrap();
    assert!(overwritten.contains("Export cancelled"), "{overwritten}");
    assert!(overwritten.contains("/export sub/conv.md"), "{overwritten}");
    let kept = journals(&probe);
    assert_eq!(kept.len(), 2);
    let records: Vec<String> = kept
        .iter()
        .map(|entry| fs::read_to_string(probe.profile.join("projects").join(entry)).unwrap())
        .collect();
    assert!(records.iter().any(|journal| journal.contains(&prompt)
        && journal.contains(r#""subtype":"local_command""#)
        && journal.contains("/export conv")));
    let (cleared_path, cleared) = kept
        .iter()
        .zip(&records)
        .find(|(_, journal)| journal.contains("Bravo topic."))
        .expect("cleared Session");
    assert!(cleared
        .lines()
        .next()
        .unwrap()
        .contains(r#""line":"/clear""#));
    assert!(!cleared.contains("Alpha"));
    let cleared_id = Path::new(cleared_path)
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap();
    assert_screen(
        capture.screen("after-exit"),
        &hint_rows(cleared_id),
        "clear exit",
    );
    let mut continued = vec![wait_for("restored clear", "❯ /clear")];
    continued.extend(prompt_steps("Continue cleared history.", "Charlie reply."));
    let continued = probe.launch_with(&["--continue"], &workspace, SIZE, &continued, &env);
    assert_eq!(continued.exit_code(), 0);
    let restored = continued.screen("restored clear");
    assert_eq!(row(restored, 6), "❯ /clear");
    assert_eq!(row(restored, 8), "❯ Bravo topic.");
    assert_eq!(row(restored, 10), "● Bravo reply.");
    assert_screen(
        continued.screen("after-exit"),
        &hint_rows(cleared_id),
        "continue cleared",
    );
    let old_path = kept.iter().find(|path| *path != cleared_path).unwrap();
    let old_id = Path::new(old_path).file_stem().unwrap().to_str().unwrap();
    let mut resumed = vec![wait_for("restored export", "❯ /export sub/conv.md")];
    resumed.extend(prompt_steps("Continue original history.", "Delta reply."));
    let resumed = probe.launch_with(&["--resume", old_id], &workspace, SIZE, &resumed, &env);
    assert_eq!(resumed.exit_code(), 0);
    let sent: Vec<Json> = mock
        .log()
        .iter()
        .filter(|entry| entry["type"].str() == "request")
        .map(|entry| Json::parse(entry["bodyUtf8"].str()))
        .collect();
    assert_eq!(sent.len(), 4);
    assert_eq!(sent[1]["model"].str(), MODEL);
    let roles: Vec<&str> = sent[1]["messages"]
        .array()
        .iter()
        .map(|message| message["role"].str())
        .collect();
    assert_eq!(roles, ["user", "system"]);
    assert_eq!(
        sent[1]["messages"][0]["content"].array().last().unwrap()["text"].str(),
        "Bravo topic."
    );
    assert!(sent[2]["messages"].to_text().contains("Bravo topic."));
    assert!(sent[3]["messages"].to_text().contains("Alpha topic."));
    for request in &sent[1..] {
        let messages = request["messages"].to_text();
        assert!(
            !messages.contains("/clear") && !messages.contains("/export"),
            "{messages}"
        );
    }
    probe.assert_no_provider_request();
}

/// Fixtures interactive-forks-and-ids launches 2 and 3: continue and resume both restore the
/// chosen parent, write their own journal with inherited ancestry, and leave the parent intact.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_shell_forks_history_without_changing_the_parent() {
    let probe = Probe::new();
    let workspace = probe.dir("ws-a");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--respond",
            "reply:Alpha reply.",
            "--respond",
            "reply:Bravo reply.",
            "--respond",
            "reply:Charlie reply.",
            "--respond",
            "reply:Delta reply.",
        ],
    );
    let capture = probe.launch_with(
        &["--session-id", U],
        &workspace,
        SIZE,
        &prompt_steps("Alpha topic.", "Alpha reply."),
        &environment(&mock),
    );
    assert_eq!(capture.exit_code(), 0);
    let projects = probe.profile.join("projects");
    let original = journals(&probe);
    assert_eq!(original.len(), 1);
    let parent = projects.join(&original[0]);
    let bytes = fs::read(&parent).unwrap();
    let original_records: Vec<serde_json::Value> = std::str::from_utf8(&bytes)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();

    let ended = original_records
        .iter()
        .find(|record| record["subtype"] == "turn_duration")
        .expect("parent Turn completion");
    let completed = format!(
        "✻ Worked for {}s · done {}",
        ended["durationMs"].as_u64().unwrap() / 1000,
        ended["clock"].as_str().unwrap()
    );

    // A changed endpoint requires consent before any of the inherited content leaves.
    let other = MockProvider::start_with(&probe.dir("other"), &[]);
    let rejected = probe.launch_with(
        &["--resume", U, "--fork-session"],
        &workspace,
        SIZE,
        &[
            wait_for(
                "confirm transfer",
                "Send conversation history to anthropic?",
            ),
            sleep("consent ready", CONSENT_QUIET_MS),
            keys("decline", &["Enter"]),
            wait_exit("declined"),
        ],
        &environment(&other),
    );
    assert_eq!(rejected.exit_code(), 0);
    assert!(other.finish().is_empty());
    assert_eq!(journals(&probe), original);
    assert_eq!(fs::read(&parent).unwrap(), bytes);

    for (args, topic, reply, chosen) in [
        (
            &["--continue", "--fork-session"][..],
            "Bravo topic.",
            "Bravo reply.",
            None,
        ),
        (
            &["--resume", U, "--fork-session"][..],
            "Charlie topic.",
            "Charlie reply.",
            None,
        ),
        (
            &["--session-id", CHILD, "--resume", U, "--fork-session"][..],
            "Delta topic.",
            "Delta reply.",
            Some(CHILD),
        ),
    ] {
        let previous = journals(&probe);
        let mut steps = vec![wait_for("parent restored", "Alpha reply.")];
        steps.extend(prompt_steps(topic, reply));
        let capture = probe.launch_with(args, &workspace, SIZE, &steps, &environment(&mock));
        assert_eq!(capture.exit_code(), 0, "{args:?}");
        let restored = capture.screen("parent restored");
        assert_eq!(row(restored, 6), "❯ Alpha topic.");
        assert_eq!(row(restored, 8), "● Alpha reply.");
        assert_eq!(row(restored, 10), completed);
        let kept = journals(&probe);
        let child = kept.iter().find(|entry| !previous.contains(entry)).unwrap();
        let journal = fs::read_to_string(projects.join(child)).unwrap();
        assert!(journal.contains(&format!(r#""requestSessionId":"{U}""#)));
        assert!(journal.contains("Alpha topic.") && journal.contains(topic));
        // The copies are the parent's records that have an ID; its snapshot records, which
        // have none, stay with the parent (sessions/rewind-backups-120x40.json).
        let chained = |records: &mut dyn Iterator<Item = serde_json::Value>| {
            records
                .filter(|record| record["uuid"].is_string())
                .collect::<Vec<_>>()
        };
        let originals = chained(&mut original_records.iter().cloned());
        let copied = chained(
            &mut journal
                .lines()
                .map(|line| serde_json::from_str(line).unwrap()),
        );
        assert!(copied.len() > originals.len());
        for (child_record, parent_record) in copied.iter().zip(&originals) {
            for field in ["uuid", "parentUuid", "timestamp", "type", "message"] {
                assert_eq!(child_record[field], parent_record[field], "{field}");
            }
        }
        assert_eq!(fs::read(&parent).unwrap(), bytes);
        let id = Path::new(child).file_stem().unwrap().to_str().unwrap();
        if let Some(chosen) = chosen {
            assert_eq!(id, chosen);
        }
        assert_screen(capture.screen("after-exit"), &hint_rows(id), "fork exit");
    }
    assert_eq!(requested(&mock), [MODEL, MODEL, MODEL, MODEL]);
    let requests = mock.log();
    for (request, topic) in requests
        .iter()
        .filter(|e| e["type"].str() == "request")
        .skip(1)
        .zip(["Bravo topic.", "Charlie topic.", "Delta topic."])
    {
        let body = Json::parse(request["bodyUtf8"].str());
        let messages = body["messages"].array();
        let roles: Vec<_> = messages
            .iter()
            .map(|message| message["role"].str())
            .collect();
        assert_eq!(roles, ["user", "system", "assistant", "user"]);
        for (message, text) in [(0, "Alpha topic."), (2, "Alpha reply."), (3, topic)] {
            let content = &messages[message]["content"];
            let actual = match content {
                Json::String(text) => text,
                blocks => blocks.array().last().unwrap()["text"].str(),
            };
            assert_eq!(actual, text);
        }
    }
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_reopened_export_masks_a_key_the_new_process_no_longer_has() {
    const OLD: &str = "opaque-token-for-export-roundtrip-15";
    let probe = Probe::new();
    let workspace = probe.dir("ws-a");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start(&probe.dir("first"), &format!("Echoed credential {OLD}."));
    let mut env = environment(&mock).to_vec();
    env.push(("ANTHROPIC_API_KEY", OLD.into()));
    let mut steps = vec![
        wait_for("approval", "Detected a custom API key"),
        keys("grant", &["Up", "Enter"]),
    ];
    steps.extend(prompt_steps("A restart test.", "Echoed credential"));
    let first = probe.launch_with(&["--session-id", U], &workspace, SIZE, &steps, &env);
    assert_eq!(first.exit_code(), 0);
    assert_eq!(mock.finish().len(), 1);
    let saved =
        fs::read_to_string(probe.profile.join("projects").join(&journals(&probe)[0])).unwrap();
    assert!(!saved.contains(OLD));
    assert!(saved.contains("Echoed credential <token>."));
    let other = MockProvider::start(&probe.dir("second"), "Next reply.");
    let mut steps = vec![
        wait_for(
            "changed endpoint",
            "Send conversation history to anthropic?",
        ),
        sleep("consent ready", CONSENT_QUIET_MS),
        keys("approve transfer", &["Up", "Enter"]),
        wait_for("restored", "Echoed credential"),
        text("export", "/export reopened.txt"),
        keys("save", &["Enter"]),
        wait_for("written", "Conversation exported to"),
        text("next", "After restart."),
        keys("submit", &["Enter"]),
        wait_for("reply", "Next reply."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let reopened = probe.launch_with(
        &["--resume", U],
        &workspace,
        SIZE,
        &steps,
        &environment(&other),
    );
    assert_eq!(reopened.exit_code(), 0);
    let requests = other.finish();
    assert_eq!(requests.len(), 1);
    let body = requests[0]["bodyUtf8"].str();
    assert!(!body.contains(OLD));
    assert!(body.contains("Echoed credential <token>."));
    let exported = fs::read_to_string(workspace.join("reopened.txt")).unwrap();
    assert!(!exported.contains(OLD));
    assert!(exported.contains("Echoed credential <token>."));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_new_text_export_in_the_profile_cannot_replace_profile_state() {
    let probe = Probe::new();
    let workspace = probe.dir("workspace");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start(&probe.dir("mock"), "Profile export reply.");
    let mut idle = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    idle.extend(exit_by_ctrl_c_twice());
    assert_eq!(
        probe
            .launch_with(&[], &workspace, SIZE, &idle, &environment(&mock))
            .exit_code(),
        0
    );
    assert!(!probe.profile.join("session-binding.key").exists());
    let existing = probe.profile.join("keep.txt");
    fs::write(&existing, "Unchanged.").unwrap();
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Export this answer."),
        keys("ask", &["Enter"]),
        wait_for("reply", "Profile export reply."),
        text("new text", "/export ../profile/notes.txt"),
        keys("save", &["Enter"]),
        wait_for("saved", "Conversation exported to"),
        text("dialog", "/export"),
        keys("choose", &["Enter"]),
        wait_for("destination", "Export conversation"),
        keys("file", &["Down", "Enter"]),
        wait_for("filename", "File name"),
        keys("start", &["Home"]),
        keys("erase", &["Delete"; 65]),
        text("existing text", "../profile/keep.txt"),
        keys("submit", &["Enter"]),
        wait_for("confirm", "Overwrite this file?"),
        keys("overwrite", &["Down", "Enter"]),
        wait_for("refused", "choose a file outside Ryuzi's profile"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &environment(&mock));
    assert_eq!(capture.exit_code(), 0);
    assert_eq!(mock.finish().len(), 1);
    assert!(fs::read_to_string(probe.profile.join("notes.txt"))
        .unwrap()
        .contains("Profile export reply."));
    assert_eq!(fs::read_to_string(existing).unwrap(), "Unchanged.");
}

/// fixtures/settings/permissions-panel-session-rule-delete-120x40.json: choice 2 at the
/// outside Read prompt adds a session Allow rule, /permissions lists it with its source, and
/// Up then Enter deletes it without writing a settings file; Enter on the default choice cancels.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn permissions_panel_session_rule_delete() {
    let fixture = common::fixture("settings/permissions-panel-session-rule-delete-120x40.json");
    let panel = common::fixture("settings/permissions-panel-120x40.json");
    let flows = common::fixture("settings/permissions-panel-flows-120x40.json");
    let turn_keys = common::fixture("authorization/turn-keys-120x40.json");
    let k_panel = turn_keys["cases"]
        .array()
        .iter()
        .find(|case| case["id"].str() == "k-panel")
        .unwrap();
    // Trailing ASCII spaces are dropped by this recording's normalizations; imported turn-keys rows end in none.
    let Json::Object(seed) = &fixture["seed"] else {
        panic!("seed")
    };
    let note_text = seed
        .iter()
        .find(|(key, _)| key.ends_with("note.txt"))
        .unwrap()
        .1
        .str();
    let user_settings = fixture["seed"]["user"].str();
    let scripts = fixture["provider"]["scripts"].array();
    let model = "claude-opus-5-5";
    for run in 1..=2 {
        let mut probe = Probe::new();
        probe.home = probe.dir_of_length(69);
        probe.profile = probe.home.join("profile");
        probe.temp = probe.home.join("temp");
        fs::create_dir(&probe.profile).unwrap();
        fs::create_dir(&probe.temp).unwrap();
        let ws = probe.home.join("ws");
        fs::create_dir(&ws).unwrap();
        let outside = probe.home.join("session-only");
        fs::create_dir(&outside).unwrap();
        let note = outside.join("note.txt");
        fs::write(&note, note_text).unwrap();
        probe.seed_profile(&[&ws]);
        probe.write_settings(user_settings);
        let home_text = probe.home.display().to_string();
        let forward_home = common::shell::forward(&probe.home);
        let home_posix = format!("{}{}", forward_home[..1].to_lowercase(), &forward_home[2..]);
        let root = probe.dir("mock");
        let first = root.join("read.sse");
        let second = root.join("done.sse");
        let call = &scripts[0]["content"];
        let input = call["input"]
            .to_text()
            .replace("{home}", &home_text.replace('\\', "\\\\"));
        fs::write(
            &first,
            tool_use_script(
                scripts[0]["messageId"].str(),
                call["id"].str(),
                call["name"].str(),
                &input,
            ),
        )
        .unwrap();
        fs::write(
            &second,
            text_script(
                scripts[1]["messageId"].str(),
                scripts[1]["content"]["text"].str(),
            ),
        )
        .unwrap();
        let mock_args = [
            "--reply".to_owned(),
            "ok".to_owned(),
            "--target-model".to_owned(),
            model.to_owned(),
            "--queue-events".to_owned(),
            first.display().to_string(),
            "--queue-events".to_owned(),
            second.display().to_string(),
        ];
        let mock_args_ref: Vec<&str> = mock_args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&root, &mock_args_ref);
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            sleep("idle", 1500),
            text("prompt", "SESSION_RULE_PROMPT"),
            keys("send", &["Enter"]),
            wait_for("question shown", "Do you want to proceed?"),
            // The call's row blinks while the question waits (BLINK, 500 ms, in
            // apps/cli/src/adapters/input/tui/conversation.rs); the recording shows it in its blank
            // phase. The snapshot is taken when that phase is drawn.
            quick(wait_for(
                "question",
                fixture["screens"]["question"]["rows"]["8"].str(),
            )),
            keys("select-opt2", &["Down"]),
            keys("approve", &["Enter"]),
            wait_for("after-read", "SESSION_RULE_DONE"),
            sleep("after-read-settled", 500),
            text("command", "/permissions"),
            sleep("slash-wait", 500),
            keys("open", &["Enter"]),
            wait_for("open-perms", "Add a new rule"),
            keys("list-down", &["Down"]),
            keys("session-rule-focus", &["Down"]),
            wait_for("session-rule-entry", "❯ Read(//"),
            keys("open-delete", &["Enter"]),
            wait_for("session-rule-delete", "Delete allow rule?"),
        ];
        if run == 1 {
            steps.extend([
                keys("confirm-keys", &["Enter"]),
                sleep("confirm-delete", 500),
                keys("esc-1", &["Escape"]),
                sleep("esc1-settled", 300),
                keys("esc-2", &["Escape"]),
            ]);
        } else {
            steps.extend([
                keys("yes-focus", &["Up"]),
                keys("confirm-keys", &["Enter"]),
                sleep("confirm-delete", 500),
                keys("esc-1", &["Escape"]),
                wait_for("closed", "Deleted allow rule"),
                keys("esc-2", &["Escape"]),
            ]);
        }
        steps.extend(exit_by_ctrl_c_twice());
        let argv = fixture["argv"].strings();
        let capture = probe.launch_with(
            &argv.iter().map(String::as_str).collect::<Vec<_>>(),
            &ws,
            SIZE,
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", model.to_owned()),
            ],
        );
        assert_eq!(capture.exit_code(), 0, "run {run}");
        let check = |label: &str, screen_name: &str, rows: &[(usize, String)]| {
            let screen = capture.screen(label);
            for (at, raw) in rows {
                let want = raw
                    .replace("{homePosix}", &home_posix)
                    .replace("{home}", &home_text)
                    .replace("{upperRuleFullWidth}", &"▔".repeat(SIZE.0))
                    .replace("Claude Code", PRODUCT);
                assert_eq!(row(screen, *at), want, "run {run} {screen_name} row {at}");
            }
        };
        let own =
            |screen_name: &str| fixture_rows(&fixture["screens"][screen_name]["rows"], SIZE.0, "");
        check("question", "question", &own("question"));
        check("select-opt2", "choice2", &own("choice2"));
        check("after-read", "afterRead", &own("afterRead"));
        check("open-perms", "allow", &own("allow"));
        check("session-rule-entry", "entry", &own("entry"));
        let mut delete_dialog = own("deleteDialog");
        delete_dialog.extend(
            fixture_rows(&panel["screens"]["deleteDialog"]["rows"], SIZE.0, "")
                .into_iter()
                .filter(|(at, _)| matches!(*at, 34 | 36 | 37 | 39)),
        );
        check("session-rule-delete", "deleteDialog", &delete_dialog);
        if run == 1 {
            let mut cancel = own("cancel");
            cancel.push((36, k_panel["steps"][0]["rows"]["37"].str().to_owned()));
            cancel.push((
                39,
                panel["screens"]["addInvalid"]["afterEsc"]["rows"]["39"]
                    .str()
                    .to_owned(),
            ));
            check("confirm-delete", "cancel", &cancel);
        } else {
            let yes: Vec<_> =
                fixture_rows(&flows["screens"]["askDeleteDialogYes"]["rows"], SIZE.0, "")
                    .into_iter()
                    .filter(|(at, _)| matches!(*at, 36 | 37))
                    .collect();
            check("yes-focus", "yes", &yes);
            let deleted = fixture_rows(&k_panel["steps"][3]["rows"], SIZE.0, "");
            check("confirm-delete", "deleted", &deleted);
            check("closed", "closed", &own("closed"));
        }
        let settings = probe.profile.join("settings.json");
        assert_eq!(
            fs::read_to_string(&settings).unwrap(),
            user_settings,
            "run {run}: user settings changed"
        );
        assert!(!ws.join(r".ryuzi\settings.json").exists());
        assert!(!ws.join(r".ryuzi\settings.local.json").exists());
        assert_eq!(fs::read_to_string(&note).unwrap(), note_text);

        let bodies: Vec<Json> = mock
            .finish()
            .iter()
            .map(|record| Json::parse(record["bodyUtf8"].str()))
            .filter(|body| body["model"].str() == model)
            .collect();
        assert_eq!(bodies.len(), 2, "run {run}: main requests");
        for body in &bodies {
            let prompt = &body["messages"].array()[0]["content"][1]["text"];
            assert_eq!(prompt.str(), "SESSION_RULE_PROMPT", "run {run}");
        }
        let messages = bodies[1]["messages"].array();
        let echoed = &messages[2]["content"][0];
        assert_eq!(echoed["type"].str(), "tool_use", "run {run}");
        assert_eq!(echoed["id"], call["id"], "run {run}");
        assert_eq!(echoed["name"], call["name"], "run {run}");
        let note_text_path = note.display().to_string();
        assert_eq!(
            echoed["input"]["file_path"].str(),
            note_text_path.as_str(),
            "run {run}"
        );
        let result = &messages[3]["content"][0];
        let Json::Object(members) = result else {
            panic!("run {run}: tool result is not an object")
        };
        let names: Vec<&str> = members.iter().map(|(key, _)| key.as_str()).collect();
        assert_eq!(
            names,
            vec!["tool_use_id", "type", "content", "cache_control"],
            "run {run}: tool result member order"
        );
        assert_eq!(result["tool_use_id"], call["id"], "run {run}");
        assert_eq!(result["type"].str(), "tool_result", "run {run}");
        assert_eq!(
            result["content"].str(),
            "1\tSESSION_RULE_FILE\n2\t",
            "run {run}"
        );
        assert_eq!(
            result["cache_control"]["type"].str(),
            "ephemeral",
            "run {run}"
        );
        assert!(result.get("is_error").is_none(), "run {run}");
    }
}

/// list-bindings-120x40.json: the recorded profiles and rows of the resume lists.
fn list_bindings() -> Json {
    common::fixture("terminal/list-bindings-120x40.json")
}

/// The saved Sessions of the recording's first launch, oldest first: the picker lists
/// CHARLIE_PROMPT first.
fn seed_three(probe: &Probe, ws: &Path, env: &[(&'static str, String)]) {
    for prompt in ["ALPHA_PROMPT", "BRAVO_PROMPT", "CHARLIE_PROMPT"] {
        probe.launch_with(&[], ws, SIZE, &prompt_steps(prompt, "Reply."), env);
    }
}

/// Writes the recorded profile `name` as the profile's keybindings.json.
fn write_bindings(probe: &Probe, name: &str) {
    let text = list_bindings()["profiles"][name].to_text();
    fs::write(probe.profile.join("keybindings.json"), text).unwrap();
}

/// The recorded rows of `step` of launch `launch` (from 1) of `case` that hold `words`, in order,
/// following `sameAs`.
fn recorded_rows(case: &str, launch: usize, step: &str, words: &str) -> Vec<String> {
    let fx = list_bindings();
    let launches: Vec<&Json> = fx["launches"]
        .array()
        .iter()
        .filter(|l| l["case"].str() == case)
        .collect();
    let steps = launches[launch - 1]["steps"].array();
    let mut at = steps.iter().position(|s| s["step"].str() == step).unwrap();
    while let Some(Json::String(earlier)) = steps[at].get("sameAs") {
        at = steps
            .iter()
            .position(|s| s["step"].str() == earlier)
            .unwrap();
    }
    let Json::Object(rows) = &steps[at]["rows"] else {
        panic!("rows of {step}")
    };
    let mut rows: Vec<(usize, String)> = rows
        .iter()
        .map(|(n, text)| (n.parse().unwrap(), text.str().to_owned()))
        .collect();
    rows.sort();
    rows.into_iter()
        .map(|(_, text)| text)
        .filter(|text| text.contains(words))
        .collect()
}

/// The rows of `screen` that hold `words`, top to bottom.
fn rows_with(screen: &Json, words: &str) -> Vec<String> {
    (0..SIZE.1)
        .map(|n| row(screen, n))
        .filter(|text| text.contains(words))
        .collect()
}

/// The Session the picker's pointer is on.
fn pointed(screen: &Json) -> String {
    (0..SIZE.1)
        .filter_map(|n| row(screen, n).strip_prefix("  ❯ ").map(str::to_owned))
        .next()
        .expect("a focused Session")
}

/// list-bindings-120x40.json, resume-select: the startup picker and /resume read the Select
/// bindings: Down unbound does nothing, Ctrl+N (select:previous) on the first row opens the search
/// and the search field's own Ctrl+N leaves it, Ctrl+P (select:next) moves down, Ctrl+K Ctrl+E
/// resumes the focused Session, and the hint names the chord.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn resume_lists_read_the_select_profile() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Reply.");
    let env = environment(&mock);
    seed_three(&probe, &ws, &env);
    write_bindings(&probe, "select");
    let mut steps = vec![
        wait_for("list", "rename · Esc to close"),
        keys("down", &["Down"]),
        keys("ctrl-n", &["Ctrl+N"]),
        wait_for("search", "Esc to go back"),
        keys("search-ctrl-p", &["Ctrl+P"]),
        keys("leave", &["Ctrl+N"]),
        wait_for("left", "rename · Esc to close"),
        keys("ctrl-p", &["Ctrl+P"]),
        wait_for("next", "❯ BRAVO_PROMPT"),
        keys("ctrl-n-2", &["Ctrl+N"]),
        wait_for("previous", "❯ CHARLIE_PROMPT"),
        keys("prefix", &["Ctrl+K"]),
        keys("chord", &["Ctrl+E"]),
        wait_gone("resumed", "Resume session"),
        text("type", "/resume"),
        keys("submit", &["Enter"]),
        wait_for("picker", "rename · Esc to close"),
        keys("picker-ctrl-p", &["Ctrl+P"]),
        wait_for("picker-next", "❯ ALPHA_PROMPT"),
        keys("picker-ctrl-n", &["Ctrl+N"]),
        wait_for("picker-previous", "❯ BRAVO_PROMPT"),
        keys("picker-esc", &["Esc"]),
        wait_for("cancelled", "Resume cancelled"),
        text("type-again", "/resume"),
        keys("submit-again", &["Enter"]),
        wait_for("picker-again", "rename · Esc to close"),
        keys("again-ctrl-p", &["Ctrl+P"]),
        wait_for("again-next", "❯ ALPHA_PROMPT"),
        keys("again-prefix", &["Ctrl+K"]),
        keys("again-chord", &["Ctrl+E"]),
        wait_gone("switched", "Resume session"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&["--resume"], &ws, SIZE, &steps, &env);
    for label in ["list", "down", "left", "previous", "prefix"] {
        assert_eq!(pointed(cap.screen(label)), "CHARLIE_PROMPT", "{label}");
    }
    assert_eq!(
        rows_with(cap.screen("search-ctrl-p"), "Esc to go back"),
        recorded_rows("resume-select", 2, "sp-02-ctrln", "Esc to go back")
    );
    let mut hint = recorded_rows("resume-select", 2, "sp-05-ctrln", "to resume");
    hint.extend(recorded_rows(
        "resume-select",
        2,
        "sp-05-ctrln",
        "Esc to close",
    ));
    assert_eq!(
        hint,
        [
            "  Space to preview · ctrl+k ctrl+e to resume · ctrl+a to show all projects · ctrl+b to only show current branch ·",
            "  ctrl+r to rename · Esc to close",
        ]
    );
    for label in ["list", "left", "picker", "picker-again"] {
        let mut shown = rows_with(cap.screen(label), "to resume");
        shown.extend(rows_with(cap.screen(label), "Esc to close"));
        assert_eq!(shown, hint, "{label}");
    }
    let resumed = cap.screen("resumed")["rows"].strings().join("\n");
    assert!(resumed.contains("CHARLIE_PROMPT") && !resumed.contains("BRAVO_PROMPT"));
    let switched = cap.screen("switched")["rows"].strings().join("\n");
    assert!(switched.contains("ALPHA_PROMPT") && !switched.contains("CHARLIE_PROMPT"));
    assert_eq!(cap.exit_code(), 0);
}

/// list-bindings-120x40.json, resumekeys-default and resume-default: with the default profile
/// the list moves with j, k, Home, End, Ctrl+N and Ctrl+P, which wrap past the last row; Up and
/// Ctrl+P on the first row open the search.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn resume_list_takes_every_default_select_key() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Reply.");
    let env = environment(&mock);
    seed_three(&probe, &ws, &env);
    let mut steps = vec![wait_for("list", "rename · Esc to close")];
    for (label, key, session) in [
        ("j", "j", "BRAVO"),
        ("k", "k", "CHARLIE"),
        ("end", "End", "ALPHA"),
        ("home", "Home", "CHARLIE"),
        ("end-2", "End", "ALPHA"),
        ("page-up", "PageUp", "CHARLIE"),
        ("page-down", "PageDown", "ALPHA"),
        ("j-wrap", "j", "CHARLIE"),
        ("ctrl-n", "Ctrl+N", "BRAVO"),
        ("ctrl-p", "Ctrl+P", "CHARLIE"),
    ] {
        steps.push(if key.len() == 1 {
            text(&format!("send-{label}"), key)
        } else {
            keys(&format!("send-{label}"), &[key])
        });
        steps.push(wait_for(label, &format!("❯ {session}_PROMPT")));
    }
    steps.extend([
        keys("ctrl-p-search", &["Ctrl+P"]),
        wait_for("search", "Esc to go back"),
        keys("back", &["Esc"]),
        wait_for("list-again", "rename · Esc to close"),
        keys("close", &["Esc"]),
        wait_exit("exit"),
    ]);
    let cap = probe.launch_with(&["--resume"], &ws, SIZE, &steps, &env);
    assert_eq!(
        rows_with(cap.screen("search"), "Esc to go back"),
        recorded_rows("resumekeys-default", 2, "lk-09-up", "Esc to go back")
    );
    assert_eq!(cap.exit_code(), 1);
}

/// list-bindings-120x40.json, resume-confirm: rename takes confirm:no of Settings and the preview
/// the Confirmation keys. With Esc unbound in both, Ctrl+E on Settings' confirm:no, Ctrl+U on
/// Confirmation's and Ctrl+K Ctrl+E on confirm:yes: rename starts empty with the name as its
/// placeholder, Esc does nothing, Ctrl+U deletes the typed text, Ctrl+E cancels; the preview's
/// Esc and Ctrl+E do nothing, Ctrl+U goes back and the chord resumes. The saved name is the one
/// typed (AS4).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn resume_rename_and_preview_read_their_contexts() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Reply.");
    let env = environment(&mock);
    seed_three(&probe, &ws, &env);
    write_bindings(&probe, "confirm");
    let mut steps = vec![
        wait_for("list", "rename · Esc to close"),
        keys("ctrl-r", &["Ctrl+R"]),
        wait_for("rename", "New session name"),
        text("type", "_X"),
        wait_for("typed", "> _X"),
        keys("esc", &["Esc"]),
        keys("ctrl-u", &["Ctrl+U"]),
        wait_for("killed", "> CHARLIE_PROMPT"),
        keys("ctrl-e", &["Ctrl+E"]),
        wait_gone("cancelled", "New session name"),
        keys("space", &["Space"]),
        wait_for("preview", "to go back"),
        keys("preview-esc", &["Esc"]),
        keys("preview-ctrl-e", &["Ctrl+E"]),
        keys("preview-ctrl-u", &["Ctrl+U"]),
        wait_for("back", "rename · Esc to close"),
        keys("ctrl-r-again", &["Ctrl+R"]),
        wait_for("rename-again", "New session name"),
        text("name", "RENAMED"),
        keys("save", &["Enter"]),
        wait_for("renamed", "❯ RENAMED"),
        keys("space-again", &["Space"]),
        wait_for("preview-again", "to go back"),
        keys("prefix", &["Ctrl+K"]),
        keys("chord", &["Ctrl+E"]),
        wait_gone("resumed", "to go back"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&["--resume"], &ws, SIZE, &steps, &env);
    let field = recorded_rows("resume-confirm", 2, "sp-rename", "> ");
    assert_eq!(field, ["  > CHARLIE_PROMPT"]);
    let cancel = recorded_rows("resume-confirm", 2, "sp-rename", "Enter to save");
    assert_eq!(cancel, ["  Enter to save · ctrl+e to cancel"]);
    for label in ["rename", "killed", "rename-again"] {
        assert_eq!(rows_with(cap.screen(label), "> "), field, "{label}");
        assert_eq!(
            rows_with(cap.screen(label), "Enter to save"),
            cancel,
            "{label}"
        );
    }
    assert_eq!(rows_with(cap.screen("esc"), "> "), ["  > _X"]);
    let back = recorded_rows("resume-confirm", 2, "sp-preview", "to go back");
    assert_eq!(
        back,
        ["  ↑/↓ to scroll · Enter to resume · ctrl+u to go back"]
    );
    for label in ["preview", "preview-esc", "preview-ctrl-e", "preview-again"] {
        assert_eq!(rows_with(cap.screen(label), "to go back"), back, "{label}");
    }
    assert_eq!(pointed(cap.screen("cancelled")), "CHARLIE_PROMPT");
    let resumed = cap.screen("resumed")["rows"].strings().join("\n");
    assert!(resumed.contains("CHARLIE_PROMPT"));
    assert_eq!(cap.exit_code(), 0);
    assert!(
        journals_holding(&probe.profile, "RENAMED"),
        "the typed name is saved"
    );
}

/// In /resume an unbound Esc leaves a nonempty rename intact and briefly labels the rule.
/// The empty field and the preview have no such hint (resume-confirm, launch 2).
#[test]
#[ignore = "pseudo-console lane"]
fn slash_resume_rename_shows_the_clear_hint() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Reply.");
    let env = environment(&mock);
    probe.launch_with(
        &[],
        &ws,
        SIZE,
        &prompt_steps("BRAVO_PROMPT", "Reply."),
        &env,
    );
    write_bindings(&probe, "confirm");
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("type", "/resume"),
        keys("submit", &["Enter"]),
        wait_for("list", "rename · Esc to close"),
        keys("rename", &["Ctrl+R"]),
        wait_for("field", "New session name"),
        text("edit", "_X"),
        wait_for("typed", "> _X"),
        keys("esc", &["Esc"]),
        wait_for("hint", "esc again to clear"),
        wait_gone("expired", "esc again to clear"),
        keys("kill", &["Ctrl+U"]),
        wait_for("placeholder", "> BRAVO_PROMPT"),
        keys("empty", &["Esc"]),
        keys("cancel", &["Ctrl+E"]),
        wait_gone("back", "New session name"),
        keys("space", &["Space"]),
        wait_for("preview", "ctrl+u to go back"),
        keys("preview-esc", &["Esc"]),
        keys("leave", &["Ctrl+U"]),
        wait_for("returned", "rename · Esc to close"),
        keys("close", &["Esc"]),
        wait_for("closed", "Resume cancelled"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let cap = probe.launch_with(&[], &ws, SIZE, &steps, &env);
    let hint = recorded_rows("resume-confirm", 2, "key-rc-rn-01-escape", "esc again");
    assert_eq!(hint, [row(cap.screen("hint"), 31)]);
    for label in ["hint", "expired"] {
        assert_eq!(row(cap.screen(label), 37), "  > _X");
    }
    assert_eq!(row(cap.screen("empty"), 37), "  > BRAVO_PROMPT");
    for label in ["empty", "preview-esc"] {
        assert!(rows_with(cap.screen(label), "esc again to clear").is_empty());
    }
    assert_eq!(cap.exit_code(), 0);
}

/// Whether a Session journal under `dir` holds `text`.
fn journals_holding(dir: &Path, text: &str) -> bool {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            let path = entry.path();
            if path.is_dir() {
                journals_holding(&path, text)
            } else {
                path.extension().is_some_and(|e| e == "jsonl")
                    && fs::read_to_string(&path).is_ok_and(|body| body.contains(text))
            }
        })
}

/// list-bindings-120x40.json, resume-interrupt: Global app:interrupt on Ctrl+Q arms and confirms
/// the pickers' exit as Ctrl+C does: a pair exits the startup picker with status 1, a second press
/// after the 800 ms window arms again, and a pair closes /resume with "Resume cancelled".
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_q_interrupts_the_resume_pickers() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mock = MockProvider::start(&probe.dir("mock"), "Reply.");
    let env = environment(&mock);
    seed_three(&probe, &ws, &env);
    write_bindings(&probe, "interrupt");
    let armed = recorded_rows("resume-interrupt", 2, "ctrlq-pair-1", "again to exit");
    assert_eq!(armed, ["  Press Ctrl-C again to exit"]);

    for key in ["Ctrl+Q", "Ctrl+C"] {
        let steps = [
            wait_for("list", "rename · Esc to close"),
            keys("first", &[key]),
            wait_for("armed", "again to exit"),
            keys("second", &[key]),
            wait_exit("exit"),
        ];
        let cap = probe.launch_with(&["--resume"], &ws, SIZE, &steps, &env);
        assert_eq!(rows_with(cap.screen("armed"), "again to exit"), armed);
        assert_eq!(cap.exit_code(), 1);
    }

    // The recording's second press came 1.3 s after the first.
    let steps = [
        wait_for("list", "rename · Esc to close"),
        keys("first", &["Ctrl+Q"]),
        wait_gone("expired", "again to exit"),
        sleep("gap", 500),
        keys("second", &["Ctrl+Q"]),
        wait_for("rearmed", "again to exit"),
        keys("esc", &["Esc"]),
        wait_exit("exit"),
    ];
    let cap = probe.launch_with(&["--resume"], &ws, SIZE, &steps, &env);
    assert_eq!(rows_with(cap.screen("rearmed"), "again to exit"), armed);
    assert_eq!(cap.exit_code(), 1);

    for key in ["Ctrl+Q", "Ctrl+C"] {
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("type", "/resume"),
            keys("submit", &["Enter"]),
            wait_for("picker", "rename · Esc to close"),
            keys("first", &[key]),
            wait_for("armed", "again to close"),
            keys("second", &[key]),
            wait_for("cancelled", "Resume cancelled"),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let cap = probe.launch_with(&[], &ws, SIZE, &steps, &env);
        assert_eq!(
            rows_with(cap.screen("armed"), "again to close"),
            ["  Press Ctrl-C again to close"]
        );
        assert_eq!(cap.exit_code(), 0);
    }
}

// fixtures/terminal/replayed-results-120x40.json: the Session of a file call picked with /resume,
// also under /focus.
#[path = "common/replayed.rs"]
mod replayed;

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_picked_short_write() {
    replayed::replay("short", &["slash", "focus"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_picked_long_write() {
    replayed::replay("sixty", &["slash", "focus"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_picked_overwrite() {
    replayed::replay("over", &["slash", "focus"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_picked_short_edit() {
    replayed::replay("edit", &["slash", "focus"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_picked_large_edit() {
    replayed::replay("huge", &["slash", "focus"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_picked_failed_edit() {
    replayed::replay("error", &["slash", "focus"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_picked_wrapped_write() {
    replayed::replay("wide", &["slash", "focus"]);
}

// fixtures/background/worktree-resume-120x40.json: a Session that was in a worktree, resumed (F12
// R56 and R58).
#[path = "terminal_sessions/worktree.rs"]
mod worktree;

/// cut: the window was closed in the worktree. `--resume` shows that folder in the header, and `!`
/// commands, /status and the Bash tool work there; ExitWorktree brings the Session back. cut-w:
/// the worktree of `-w`.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_resumed_session_goes_on_in_its_worktree() {
    for case in ["cut", "cut-w"] {
        worktree::replay(case);
    }
}

/// /exit in a resumed Session: the question about the worktree, Keep, Remove, and no question for
/// a worktree with nothing to lose. After Keep, `--resume` alone starts in the launch folder.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_resumed_session_is_asked_about_its_worktree() {
    for case in ["cut-keep", "cut-exit", "cut-clean"] {
        worktree::replay(case);
    }
}

/// Ctrl+C twice at the question leaves the Session in its worktree.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_unanswered_question_leaves_the_session_in_its_worktree() {
    worktree::replay("ctrlc");
}

/// The Session after /clear is in the worktree too.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_session_after_clear_goes_back_to_the_worktree() {
    worktree::replay("cut-clear");
}

/// /resume in the shell does as `--resume`, also when the worktree is gone or replaced.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn slash_resume_goes_back_to_the_worktree() {
    for case in ["cut-slash", "cut-slash-gone", "cut-slash-plain"] {
        worktree::replay(case);
    }
}

/// /resume of a Session in no worktree, from one in a worktree: it works where the shell was
/// started, also with `-w`, and the end asks nothing about the worktree of the one before it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn slash_resume_leaves_the_worktree_of_the_session_before_it() {
    for case in ["away-enter", "away-w", "away-w-kept"] {
        worktree::replay(case);
    }
    worktree::start_hooks();
}

/// A Session picked from the list of `--resume` goes back to its worktree (not recorded: the
/// comparator's list has no such Session, cut-picker).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_picked_session_goes_back_to_its_worktree() {
    worktree::pick();
}

/// `-c` passes over a Session that is in a worktree.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn continue_takes_no_session_in_a_worktree() {
    worktree::replay("cut-continue");
}

/// The worktree removed, or only its folder deleted: the launch folder, a notice that the next
/// resume shows again, and the environment update with the next prompt.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_worktree_that_is_gone_is_told_of() {
    for case in ["cut-gone", "cut-folder-gone"] {
        worktree::replay(case);
    }
}

/// A plain folder in the worktree's place, and a link there, are not entered.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_folder_that_is_no_worktree_is_not_entered() {
    for case in ["cut-plain", "cut-link"] {
        worktree::replay(case);
    }
}

/// A worktree another running process has locked is entered, and Remove leaves it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_worktree_held_by_another_process_is_not_removed() {
    worktree::replay("cut-held");
}

/// After ExitWorktree the Session starts in the launch folder and says nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_session_that_left_its_worktree_starts_in_the_launch_folder() {
    worktree::replay("left");
}

/// The end of the shell ends the stay: after Keep, and for a worktree entered by `path`,
/// `--resume` alone starts in the launch folder.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_kept_worktree_is_left_at_the_end_of_the_shell() {
    for case in ["kept", "w", "path", "far"] {
        worktree::replay(case);
    }
}

/// The command of the last rows, `--worktree <name> --resume <id>`, goes on in the worktree and
/// owns it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_printed_command_goes_on_in_the_worktree() {
    for case in ["w-again", "w-again-leave", "w-again-clean"] {
        worktree::replay(case);
    }
}

/// `-w` with the name of a worktree that is there enters it; one that is gone is made again.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_launch_with_w_enters_the_worktree_of_that_name() {
    for case in ["w-exists", "w-again-held", "w-again-gone"] {
        worktree::replay(case);
    }
}

/// `-w` refuses a plain folder and a link of that name.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_launch_with_w_refuses_a_folder_that_is_no_worktree() {
    for case in ["w-again-plain", "w-again-link"] {
        worktree::replay(case);
    }
}
