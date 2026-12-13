//! P16 in the shell on a pseudo console at 120x40 (seam S2): the shell's requests carry the same
//! context as print mode's, and a read in a child folder attaches its `AGENTS.md` after the
//! tool_result and draws a `Loaded` row under the read's row (fixtures/context/
//! interactive-instruction-layouts-120x40.json, with ADR 0026's names and its 2026-12-09
//! confirmation).

mod common;

use std::fs;

use common::json::{quote, Json};
use common::mock::{tool_use_script, MockProvider};
use common::shell::{
    forward, keys, row, sleep, text, wait_exit, wait_for, Probe, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
/// How Ryuzi's instructions reminder starts.
const INSTRUCTIONS: &str = "<system-reminder>\nInstructions from the user and from this project \
                            follow.";
/// How Ryuzi's attribution reminder starts.
const ATTRIBUTION: &str = "<system-reminder>\nCommit and pull request attribution:";
/// Ryuzi's labels for the source kinds.
const LABELS: [(&str, &str); 3] = [
    ("user", "the user's own instructions for every project"),
    ("project", "project instructions, shared with the project"),
    ("local", "the user's private instructions for this project"),
];

fn marker(tag: &str) -> String {
    format!("P16 probe marker {tag}: this line is probe-owned instruction text.\n")
}

/// The instruction sources of a request's first message: each one's path, kind and text.
fn sources(body: &Json) -> Vec<(String, String, String)> {
    let first = &body["messages"].array()[0]["content"];
    let Some(block) = first
        .array()
        .iter()
        .find(|block| block["text"].str().starts_with(INSTRUCTIONS))
    else {
        return Vec::new();
    };
    let inner = block["text"]
        .str()
        .strip_suffix("\n</system-reminder>")
        .expect("the reminder's end");
    inner
        .split("\n\nContents of ")
        .skip(1)
        .map(|entry| {
            let (head, text) = entry.split_once(":\n\n").expect("a source's head");
            let (path, label) = head.rsplit_once(" (").expect("a source's label");
            let label = label.strip_suffix(')').unwrap();
            let kind = LABELS
                .iter()
                .find(|(_, text)| *text == label)
                .unwrap_or_else(|| panic!("unknown label {label:?}"))
                .0;
            (path.to_owned(), kind.to_owned(), text.to_owned())
        })
        .collect()
}

fn roles(body: &Json) -> Vec<&str> {
    body["messages"]
        .array()
        .iter()
        .map(|message| message["role"].str())
        .collect()
}

/// The 'claude' layout of the fixture with Ryuzi's names (ADR 0026): the profile's, the parent's
/// and the workspace's AGENTS.md, an import, a rule and AGENTS.local.md load at start in that
/// order with their kinds; the Read of child\notes.txt attaches child\AGENTS.md after its
/// tool_result in the next request, and the transcript draws 'Loaded child\AGENTS.md' under
/// 'Read 1 file'.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_shell_sends_the_context_and_draws_a_loaded_row_after_a_read() {
    let probe = Probe::new();
    let workspace = probe.dir(r"home\proj\ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings("{\"model\": \"claude-opus-5-5\"}\n");
    let parent = workspace.parent().unwrap().to_path_buf();
    let ws_text = marker("ws-AGENTS.md") + "Relative import: @docs/extra.md\n";
    let files = [
        (probe.profile.join("AGENTS.md"), marker("user-AGENTS.md")),
        (parent.join("AGENTS.md"), marker("parent-AGENTS.md")),
        (workspace.join("AGENTS.md"), ws_text.clone()),
        (workspace.join(r"docs\extra.md"), marker("docs-extra.md")),
        (
            workspace.join(r".ryuzi\rules\style.md"),
            marker("rule-style.md"),
        ),
        (
            workspace.join("AGENTS.local.md"),
            marker("ws-AGENTS.local.md"),
        ),
        (
            workspace.join(r"child\AGENTS.md"),
            marker("child-AGENTS.md"),
        ),
        (
            workspace.join(r"child\notes.txt"),
            "child note line 1\nchild note line 2\n".to_owned(),
        ),
    ];
    for (path, text) in &files {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let harness = probe.dir("harness");
    let queued = harness.join("queue-1.sse");
    let notes = workspace.join(r"child\notes.txt");
    let input = format!("{{\"file_path\": {}}}", quote(&notes.display().to_string()));
    fs::write(
        &queued,
        tool_use_script("msg_p16_000001", "toolu_p16read1", "Read", &input),
    )
    .unwrap();
    let queued = queued.to_string_lossy().into_owned();
    let mock = MockProvider::start_with(&probe.dir("mock"), &["--queue-events", &queued]);
    let stub = harness.join("ssh-stub.sh");
    let log = harness.join("ssh.log");
    let line = format!("printf '%s\\n' \"$*\" >> '{}'", forward(&log));
    fs::write(&stub, format!("#!/bin/sh\n{line}\nexit 255\n")).unwrap();
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("GIT_ALLOW_PROTOCOL", "file".to_owned()),
        ("GIT_TERMINAL_PROMPT", "0".to_owned()),
        ("GIT_SSH_COMMAND", format!("sh '{}'", forward(&stub))),
    ];
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 1000),
        text("prompt", "Reply with one line."),
        keys("send", &["Enter"]),
        wait_for("reply", "Mock reply."),
        sleep("after reply", 2500),
        keys("ctrl-c-1", &["Ctrl+C"]),
        keys("ctrl-c-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &extra);
    assert_eq!(capture.exit_code(), 0);

    let screen = capture.screen("after reply");
    let rows: Vec<String> = (0..SIZE.1).map(|index| row(screen, index)).collect();
    let read = rows
        .iter()
        .position(|text| text == "  Read 1 file")
        .unwrap_or_else(|| panic!("no read row: {rows:#?}"));
    assert_eq!(rows[read - 2], "❯ Reply with one line.", "{rows:#?}");
    assert_eq!(
        rows[read + 1],
        "  ⎿ \u{a0}Loaded child\\AGENTS.md",
        "{rows:#?}"
    );
    assert_eq!(rows[read + 3], "● Mock reply.", "{rows:#?}");

    let bodies: Vec<Json> = mock
        .log()
        .iter()
        .filter(|record| record["type"].str() == "request")
        .map(|record| Json::parse(record["bodyUtf8"].str()))
        .collect();
    assert_eq!(bodies.len(), 2);
    let (first, second) = (&bodies[0], &bodies[1]);
    assert_eq!(roles(first), ["user", "system"]);
    let system = first["system"].array();
    assert_eq!(system.len(), 3);
    assert!(system[0]["text"].str().contains("interactive mode"));
    let blocks: Vec<&str> = first["messages"].array()[0]["content"]
        .array()
        .iter()
        .map(|block| block["text"].str())
        .collect();
    assert_eq!(blocks.len(), 3, "{blocks:?}");
    assert!(blocks[0].starts_with(INSTRUCTIONS));
    assert!(blocks[1].starts_with(ATTRIBUTION));
    assert_eq!(blocks[2], "Reply with one line.");
    let wanted = [
        (
            probe.profile.join("AGENTS.md"),
            "user",
            marker("user-AGENTS.md"),
        ),
        (
            parent.join("AGENTS.md"),
            "project",
            marker("parent-AGENTS.md"),
        ),
        (workspace.join("AGENTS.md"), "project", ws_text),
        (
            workspace.join(r"docs\extra.md"),
            "project",
            marker("docs-extra.md"),
        ),
        (
            workspace.join(r".ryuzi\rules\style.md"),
            "project",
            marker("rule-style.md"),
        ),
        (
            workspace.join("AGENTS.local.md"),
            "local",
            marker("ws-AGENTS.local.md"),
        ),
    ];
    let wanted: Vec<(String, String, String)> = wanted
        .iter()
        .map(|(path, kind, text)| {
            (
                path.display().to_string(),
                kind.to_string(),
                text.trim().to_owned(),
            )
        })
        .collect();
    assert_eq!(sources(first), wanted);
    assert!(!format!("{first:?}").contains("child-AGENTS.md"));

    assert_eq!(roles(second), ["user", "system", "assistant", "user"]);
    assert_eq!(second["messages"].array()[0], first["messages"].array()[0]);
    let last = second["messages"].array()[3]["content"].array();
    assert_eq!(last.len(), 2, "{last:?}");
    assert_eq!(last[0]["tool_use_id"].str(), "toolu_p16read1");
    assert_eq!(
        last[0]["content"].str(),
        "1\tchild note line 1\n2\tchild note line 2\n3\t"
    );
    assert_eq!(
        last[1]["text"].str(),
        format!(
            "<system-reminder>\nContents of {}:\n\n{}\n</system-reminder>",
            workspace.join(r"child\AGENTS.md").display(),
            marker("child-AGENTS.md")
        )
    );
    assert_eq!(last[1]["cache_control"]["type"].str(), "ephemeral");
    assert_eq!(
        fs::read_to_string(&log).unwrap_or_default(),
        "",
        "git tried ssh"
    );
    probe.assert_no_provider_request();
}

/// The shell's environment message names its additional working directories as print mode's
/// does: the settings' `permissions.additionalDirectories`, then each `--add-dir` folder the
/// add-directory dialog accepts (fixtures/authorization/read-outside-prompt-120x40.json, cases[1];
/// lane TIP-tools, evidence a75c6c38-89e8-4545-ad7d-9918c8819caf, e13-adddir).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_shell_environment_names_the_settings_and_accepted_add_dir_folders() {
    let probe = Probe::new();
    let workspace = probe.dir(r"home\ws");
    let (extra, outside) = (probe.dir(r"home\extraA"), probe.dir(r"home\outside"));
    probe.seed_profile(&[&workspace]);
    probe.write_settings(&format!(
        "{{\"model\": \"claude-opus-5-5\", \"permissions\": {{\"additionalDirectories\": [{}]}}}}\n",
        quote(&extra.display().to_string())
    ));
    let mock = MockProvider::start_with(&probe.dir("mock"), &[]);
    let harness = probe.dir("harness");
    let stub = harness.join("ssh-stub.sh");
    let log = harness.join("ssh.log");
    let line = format!("printf '%s\\n' \"$*\" >> '{}'", forward(&log));
    fs::write(&stub, format!("#!/bin/sh\n{line}\nexit 255\n")).unwrap();
    let extra_env = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("GIT_ALLOW_PROTOCOL", "file".to_owned()),
        ("GIT_TERMINAL_PROMPT", "0".to_owned()),
        ("GIT_SSH_COMMAND", format!("sh '{}'", forward(&stub))),
    ];
    let steps = [
        wait_for("dialog", "Adding a new directory:"),
        sleep("dialog shown", 1000),
        keys("down", &["Down"]),
        sleep("down shown", 500),
        keys("yes", &["Enter"]),
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 1000),
        text("prompt", "Reply with one line."),
        keys("send", &["Enter"]),
        wait_for("reply", "Mock reply."),
        text("new session", "/clear"),
        keys("clear", &["Enter"]),
        wait_for("cleared", "❯ /clear"),
        text("prompt again", "Check again."),
        keys("send again", &["Enter"]),
        wait_for("new reply", "Mock reply."),
        keys("ctrl-c-1", &["Ctrl+C"]),
        keys("ctrl-c-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let outside_arg = outside.display().to_string();
    let capture = probe.launch_with(
        &["--add-dir", &outside_arg],
        &workspace,
        SIZE,
        &steps,
        &extra_env,
    );
    assert_eq!(capture.exit_code(), 0);

    let bodies: Vec<Json> = mock
        .log()
        .iter()
        .filter(|record| record["type"].str() == "request")
        .map(|record| Json::parse(record["bodyUtf8"].str()))
        .collect();
    assert_eq!(bodies.len(), 2);
    let reset = bodies[1]["messages"].array()[1]["content"].array()[0]["text"].str();
    assert!(reset.contains(&extra.display().to_string()), "{reset}");
    assert!(!reset.contains(&outside_arg), "{reset}");
    assert_eq!(roles(&bodies[0]), ["user", "system"]);
    let environment = bodies[0]["messages"].array()[1]["content"].array()[0]["text"]
        .str()
        .to_owned();
    let lines: Vec<&str> = environment
        .lines()
        .filter(|line| line.contains("working director") || line.starts_with("  - "))
        .collect();
    assert_eq!(
        lines,
        [
            format!(" - Primary working directory: {}", workspace.display()),
            " - Additional working directories:".to_owned(),
            format!("  - {}", extra.display()),
            format!("  - {}", outside.display()),
        ],
        "{environment}"
    );
    assert_eq!(
        fs::read_to_string(&log).unwrap_or_default(),
        "",
        "git tried ssh"
    );
    probe.assert_no_provider_request();
}
