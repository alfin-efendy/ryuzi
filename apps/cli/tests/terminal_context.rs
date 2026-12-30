//! The shell on a pseudo console at 120x40 (seam S2): the shell's requests carry the same
//! context as print mode's, and a read in a child folder attaches its `AGENTS.md` after the
//! tool_result and draws a `Loaded` row under the read's row (fixtures/context/
//! interactive-instruction-layouts-120x40.json, with ADR 0026's names and its 2026-12-09
//! confirmation).
#![cfg(windows)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthChar;

use common::json::{quote, Json};
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    assert_screen, composer_header, exit_by_ctrl_c_twice, fixture_rows, forward, keys, row, sleep,
    text, wait_exit, wait_for, Probe, PRODUCT, VERSION,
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

/// Ticket 50 replays the main request of the shell recording. The auxiliary request in the
/// recording is outside the system prompt options' contract.
fn system_prompt_case(fixture: &Json, name: &str) -> Vec<Json> {
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap();
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let prompts = probe.dir("prompts");
    for (path, content) in [
        ("sp.txt", &fixture["layout"][r"<run>\prompts\sp.txt"]),
        ("asp.txt", &fixture["layout"][r"<run>\prompts\asp.txt"]),
    ] {
        fs::write(prompts.join(path), content.str()).unwrap();
    }
    probe.seed_profile(&[&workspace]);
    let reply = fixture["expected"]["allSuccessfulCases"]["replyRow"]
        .str()
        .strip_prefix("● ")
        .unwrap();
    let mock = MockProvider::start(&probe.dir("mock"), reply);
    let model = fixture["systemField"]["firstMainRequest"]["model"].str();
    let mut args = vec!["--model", model, "--permission-mode", "default"];
    args.extend(case["argv"].array().iter().map(Json::str));
    let starts = case.get("shellStarts").is_none_or(Json::bool);
    let steps = if starts {
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("prompt", "Reply with one line."),
            keys("send", &["Enter"]),
            wait_for("reply", reply),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        steps
    } else {
        vec![wait_exit("exit")]
    };
    let capture = probe.launch_with(
        &args,
        &workspace,
        SIZE,
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), case["exitCode"].integer(), "{name}");
    let requests = mock.finish();
    probe.assert_no_provider_request();
    if !starts {
        let expected = case["screen"].str().replace(
            "<run>",
            &workspace
                .parent()
                .unwrap()
                .display()
                .to_string()
                .replace('/', "\\"),
        );
        assert_eq!(capture.transcript().concat(), expected, "{name}");
        assert_eq!(requests.len() as i64, case["providerRequests"].integer());
        return Vec::new();
    }
    let body = Json::parse(requests.first().expect("first request")["bodyUtf8"].str());
    assert_eq!(body["model"].str(), model);
    let blocks = body["system"].array();
    let recorded = fixture["systemField"]["firstMainRequest"]["blocks"].array();
    assert_eq!(blocks.len(), recorded.len(), "{name}");
    for (actual, expected) in blocks.iter().zip(recorded) {
        assert_eq!(&actual["type"], &expected["type"], "{name}");
        assert_eq!(
            actual.get("cache_control"),
            (expected["cache_control"] != Json::Null).then_some(&expected["cache_control"]),
            "{name}"
        );
        assert!(!actual["text"].str().is_empty(), "{name}");
    }
    blocks.to_vec()
}

fn shell_system_baseline(fixture: &Json) -> &'static [Json] {
    static BASELINE: OnceLock<Vec<Json>> = OnceLock::new();
    BASELINE.get_or_init(|| system_prompt_case(fixture, "no option (baseline)"))
}

fn assert_shell_system_option(name: &str) {
    let fixture = common::fixture("context/system-prompt-options-shell.json");
    let baseline = shell_system_baseline(&fixture);
    let actual = system_prompt_case(&fixture, name);
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap();
    let main = case["system[2]"]["text"]
        .str()
        .replace("{bundledPromptShell}", baseline[2]["text"].str());
    assert_eq!(actual[2]["text"].str(), main, "{name}");
    assert_eq!(actual[1], baseline[1], "{name}: shell identity");
}

/// The shell sends the Provider's identity line, print mode's without an append option, and an
/// append option does not switch it (ADR 0081; owner, 2026-12-19).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_system_prompt_identity_is_the_providers_identity() {
    use ryuzi_engine::domain::context::{system_blocks, SystemOptions};

    let fixture = common::fixture("context/system-prompt-options-shell.json");
    let baseline = shell_system_baseline(&fixture);
    let identity = baseline[1]["text"].str();
    assert_eq!(identity.lines().count(), 1);
    let default = SystemOptions::default();
    let appended = SystemOptions {
        append: Some("User instruction".into()),
        ..default.clone()
    };
    assert_eq!(identity, system_blocks("print", &default)[1].text);
    assert_ne!(identity, system_blocks("print", &appended)[1].text);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_system_prompt_text_replaces_main_block() {
    assert_shell_system_option("--system-prompt");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_system_prompt_file_replaces_main_block() {
    assert_shell_system_option("--system-prompt-file");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_system_prompt_text_appends_to_main_block() {
    assert_shell_system_option("--append-system-prompt");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_system_prompt_file_appends_to_main_block() {
    assert_shell_system_option("--append-system-prompt-file");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_system_prompt_missing_replacement_file_refuses_launch() {
    let fixture = common::fixture("context/system-prompt-options-shell.json");
    system_prompt_case(&fixture, "missing --system-prompt-file");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_system_prompt_missing_append_file_refuses_launch() {
    let fixture = common::fixture("context/system-prompt-options-shell.json");
    system_prompt_case(&fixture, "missing --append-system-prompt-file");
}

/// The shell's main agent, named by `--agent` or by the `agent` setting, has its own instructions
/// for the main prompt also where an option replaces that, and what the append options give
/// follows them (chunk-apeq4vjx.js, `dKs`, read from source; the background Session of
/// background/bg-launch-values-piped.json, agent-append, has both).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_appended_text_follows_the_instructions_of_the_shells_main_agent() {
    let agents = r#"{"reviewer": {"description": "D", "prompt": "REVIEWER_PROMPT"}}"#;
    let option = [
        "--agent",
        "reviewer",
        "--system-prompt",
        "REPLACED",
        "--append-system-prompt-file",
        "append.txt",
    ];
    for (named, setting, expected) in [
        (
            &option[..],
            "",
            "REVIEWER_PROMPT\n\nAPPENDED_FILE\n\nAPPENDED_TEXT",
        ),
        (
            &[],
            "{\"agent\": \"reviewer\"}\n",
            "REVIEWER_PROMPT\n\nAPPENDED_TEXT",
        ),
    ] {
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        fs::write(workspace.join("append.txt"), "APPENDED_FILE\n").unwrap();
        probe.seed_profile(&[&workspace]);
        if !setting.is_empty() {
            probe.write_settings(setting);
        }
        let mock = MockProvider::start(&probe.dir("mock"), "REPLIED");
        let given = ["--model", "claude-opus-5-5", "--agents", agents];
        let append = ["--append-system-prompt", "APPENDED_TEXT"];
        let args = [&given[..], named, &append].concat();
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("prompt", "Reply with one line."),
            keys("send", &["Enter"]),
            wait_for("reply", "REPLIED"),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let env = [("ANTHROPIC_BASE_URL", mock.base_url())];
        probe.launch_with(&args, &workspace, SIZE, &steps, &env);
        let body = Json::parse(mock.finish()[0]["bodyUtf8"].str());
        assert_eq!(body["system"].array()[2]["text"].str(), expected);
    }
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
/// lane TIP-tools, evidence a75c6c38-89e8-4545-ad7d-9918c8819caf, e13-adddir). After /clear the
/// new Session's message names them all again. This test expected the `--add-dir` folder to be
/// gone then, which no fixture held: the pinned 2.1.337, measured on 2026-12-14, keeps it
/// (ticket 34's comment of that day).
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
    assert_eq!(roles(&bodies[0]), ["user", "system"]);
    let environment = bodies[0]["messages"].array()[1]["content"].array()[0]["text"]
        .str()
        .to_owned();
    let reset = bodies[1]["messages"].array()[1]["content"].array()[0]["text"].str();
    assert_eq!(reset, environment);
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

/// Replay the first main request of added-folder-instructions-shell.json after approval of the
/// added directory. ADR 0026 maps the instruction file and the environment variable to Ryuzi's
/// names. A folder the user leaves out ('No, start without it') gives no instructions.
fn added_folder_instruction_case(read: bool, approve: bool) {
    let fixture = common::fixture("context/added-folder-instructions-shell.json");
    let case = &fixture["cases"][0];
    let recorded = &case["firstMainRequest"];
    let recorded_blocks = recorded["messages"][0]["blocks"].array();
    let source = &recorded_blocks[0]["instructionSources"][0];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let added = probe.dir("added");
    let file = added.join("AGENTS.md");
    fs::write(&file, fixture["layout"][source["path"].str()].str()).unwrap();
    probe.seed_profile(&[&workspace]);
    let reply = case["replyRow"].str().strip_prefix("● ").unwrap();
    let mock = MockProvider::start(&probe.dir("mock"), reply);
    let mut env = vec![("ANTHROPIC_BASE_URL", mock.base_url())];
    if read {
        env.push(("RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD", "1".to_owned()));
    }
    let args = case["argv"].strings();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let mut steps = vec![wait_for("trust dialog", "Yes, add it")];
    if approve {
        steps.push(keys("down", &["Down"]));
        steps.push(keys("approve", &["Enter"]));
    } else {
        steps.push(keys("decline", &["Enter"]));
        steps.push(wait_for("notice", "Started without --add-dir"));
    }
    steps.extend([
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", recorded_blocks[2]["text"].str()),
        keys("send", &["Enter"]),
        wait_for("reply", reply),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&args, &workspace, SIZE, &steps, &env);
    assert_eq!(capture.exit_code(), case["exitCode"].integer());
    let requests = mock.finish();
    probe.assert_no_provider_request();
    assert_eq!(requests.len(), 1);
    let body = Json::parse(requests[0]["bodyUtf8"].str());
    assert_eq!(body["model"], recorded["model"]);
    assert_eq!(roles(&body), recorded["messageRoles"].strings());
    let blocks = body["messages"][0]["content"].array();
    let read = read && approve;
    let expected_sources = if read {
        vec![(
            file.display().to_string(),
            source["label"].str().to_owned(),
            source["content"].str().trim().to_owned(),
        )]
    } else {
        Vec::new()
    };
    assert_eq!(sources(&body), expected_sources);
    let blocks = if read {
        assert!(blocks[0]["text"].str().starts_with(INSTRUCTIONS));
        assert_eq!(blocks[0]["type"], recorded_blocks[0]["type"]);
        assert!(blocks[0].get("cache_control").is_none());
        &blocks[1..]
    } else {
        blocks
    };
    assert_eq!(blocks.len(), 2);
    assert!(blocks[0]["text"].str().starts_with(ATTRIBUTION));
    assert_eq!(blocks[1]["text"], recorded_blocks[2]["text"]);
    if !approve {
        return;
    }
    let environment = body["messages"][1]["content"][0]["text"].str();
    let root = workspace.parent().unwrap().display().to_string();
    let lines: Vec<_> = environment
        .lines()
        .filter(|line| line.contains("working director") || line.starts_with("  - "))
        .collect();
    let expected: Vec<_> = recorded["messages"][1]["blocks"][0]["observedLinesInOrder"]
        .strings()
        .iter()
        .map(|line| line.replace("<run>", &root))
        .collect();
    assert_eq!(lines, expected);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_added_folder_instructions_read_with_variable() {
    added_folder_instruction_case(true, true);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_added_folder_instructions_omitted_without_variable() {
    added_folder_instruction_case(false, true);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_added_folder_instructions_omitted_when_the_folder_is_left_out() {
    added_folder_instruction_case(true, false);
}

/// The title of the external imports dialog, with Ryuzi's file name (ADR 0043).
const IMPORTS_TITLE: &str = "Allow external AGENTS.md file imports?";

/// One case of fixtures/context/external-imports-dialog-120x40.json (evidence
/// 5aa7fd02-34a6-476a-92d1-d81800d27dc4): its layout, whether the workspace is trusted and its
/// project entry already says the warning was shown, the keys, the fixture's screen when the
/// dialog shows, the approval written (none when no dialog shows) and the main request's sources,
/// each a path with the placeholders `{home}`, `{ws}` and `{profile}` and its kind.
struct ImportsCase {
    name: &'static str,
    layout: &'static str,
    trusted: bool,
    warning_shown: bool,
    keys: &'static [&'static str],
    screen: Option<&'static str>,
    approved: Option<bool>,
    sources: Vec<(String, &'static str)>,
}

impl ImportsCase {
    fn shown(
        name: &'static str,
        layout: &'static str,
        keys: &'static [&'static str],
        screen: &'static str,
        approved: bool,
        sources: &[&str],
    ) -> ImportsCase {
        ImportsCase {
            name,
            layout,
            trusted: true,
            warning_shown: false,
            keys,
            screen: Some(screen),
            approved: Some(approved),
            sources: sources
                .iter()
                .map(|path| (path.to_string(), "project"))
                .collect(),
        }
    }

    fn not_shown(
        name: &'static str,
        layout: &'static str,
        sources: &[(&str, &'static str)],
    ) -> ImportsCase {
        ImportsCase {
            name,
            layout,
            trusted: true,
            warning_shown: false,
            keys: &[],
            screen: None,
            approved: None,
            sources: sources
                .iter()
                .map(|(path, kind)| (path.to_string(), *kind))
                .collect(),
        }
    }
}

/// The fixture's layouts with Ryuzi's names (ADR 0026): each file's path, with the placeholders,
/// and its text. `home` is the home directory with forward slashes, for the absolute import.
fn imports_layout(name: &str, home: &str) -> Vec<(String, String)> {
    let ws = |text: &str| ("{ws}\\AGENTS.md".to_owned(), marker("ws-AGENTS.md") + text);
    let file = |path: &str, tag: &str| (path.to_owned(), marker(tag));
    match name {
        "three" => vec![
            ws(&format!(
                "Parent-relative import: @../outside-rel.md\nAbsolute import outside: \
                 @{home}/proj/outside-abs.md\nTilde import: @~/tilde.md\n"
            )),
            file("{home}\\proj\\outside-rel.md", "outside-rel.md"),
            file("{home}\\proj\\outside-abs.md", "outside-abs.md"),
            file("{home}\\tilde.md", "tilde.md"),
        ],
        "nine" => {
            let imports: String = (1..=9)
                .map(|n| format!("Import {n}: @../ext{n}.md\n"))
                .collect();
            let mut files = vec![ws(&imports)];
            files.extend(
                (1..=9).map(|n| file(&format!("{{home}}\\proj\\ext{n}.md"), &format!("ext{n}.md"))),
            );
            files
        }
        "rule" => vec![
            ws(""),
            (
                "{ws}\\.ryuzi\\rules\\style.md".to_owned(),
                marker("rule-style.md") + "Rule import outside: @../../../rule-outside.md\n",
            ),
            file("{home}\\proj\\rule-outside.md", "rule-outside.md"),
        ],
        "user" => vec![
            (
                "{profile}\\AGENTS.md".to_owned(),
                marker("user-AGENTS.md") + "User tilde import: @~/tilde-user.md\n",
            ),
            file("{home}\\tilde-user.md", "tilde-user.md"),
            ws(""),
        ],
        "inside" => vec![
            ws("Inside import: @docs/inside.md\n"),
            file("{ws}\\docs\\inside.md", "docs-inside.md"),
        ],
        other => panic!("no layout {other}"),
    }
}

/// The cells `path` takes as the dialog counts them (the TUI's `wrap::cells`): one for a space,
/// two for a grapheme with a joiner or a skin tone, otherwise the width of its characters.
fn import_path_cells(path: &str) -> usize {
    path.graphemes(true)
        .map(|grapheme| {
            if grapheme.starts_with(' ') {
                1
            } else if grapheme
                .chars()
                .any(|c| c == '\u{200d}' || ('\u{1f3fb}'..='\u{1f3ff}').contains(&c))
            {
                2
            } else {
                grapheme.chars().filter_map(UnicodeWidthChar::width).sum()
            }
        })
        .sum()
}

/// Compares the fixture's dialog rows, whose keys count rows from 1, as indices from 0,
/// with Ryuzi's names: AGENTS.md and .ryuzi/rules (ADR 0026) and Ryuzi for the comparator (ADR
/// 0003). The security link row is left blank: what Ryuzi shows there is not decided (the
/// fixture's ryuziDifference.open).
fn assert_imports_screen(capture: &Json, screen: &str, home: &str, name: &str) {
    let fixture = common::fixture("context/external-imports-dialog-120x40.json");
    let dialog = &fixture["dialog"];
    let path_prefix = format!("    {}", home.chars().take(3).collect::<String>());
    let mut rows: Vec<(usize, String)> = Vec::new();
    let mut add = |rows_of: &Json, last: usize| {
        let Json::Object(members) = rows_of else {
            panic!("not an object")
        };
        for (key, text) in members {
            let Some(number) = key.parse::<usize>().ok().filter(|row| *row <= last) else {
                continue;
            };
            let template = text
                .str()
                .replace("{120 × '─'}", &"─".repeat(SIZE.0))
                .replace("CLAUDE.md", "AGENTS.md")
                .replace(".claude/rules", ".ryuzi/rules")
                .replace("Claude Code", PRODUCT);
            let full = template.replace("{home}", home);
            let text = match template.strip_prefix("    {home}") {
                // The dialog cuts a path wider than its room (the screen less the indent and
                // the margin, six cells) in the middle, a cut the fixture did not measure. Such
                // a row is compared by its start and its file's name, so the outcome does not
                // depend on the length of the test root.
                Some(suffix) if import_path_cells(full.trim_start()) > SIZE.0 - 6 => {
                    let actual = row(capture, number - 1);
                    let (_, filename) = suffix.rsplit_once('\\').unwrap();
                    assert!(
                        actual.starts_with(&path_prefix) && actual.ends_with(filename),
                        "{name}: row {number} should start with {path_prefix:?} and end with \
                         {filename:?}, got {actual:?}"
                    );
                    actual
                }
                _ if full.trim() == "https://code.claude.com/docs/en/security" => String::new(),
                _ => full,
            };
            rows.retain(|(row, _)| *row != number - 1);
            rows.push((number - 1, text));
        }
    };
    if screen != "screen.three" {
        // Its rows 2 to 6 are as screen.three's.
        add(&dialog["screen.three"], 6);
    }
    add(&dialog[screen], usize::MAX);
    assert_screen(capture, &rows, name);
}

/// The pointer's two rows, the No row and the Yes row below it.
fn pointer(screen: &Json, name: &str) -> (String, String) {
    let rows: Vec<String> = (0..SIZE.1).map(|index| row(screen, index)).collect();
    let no = rows
        .iter()
        .position(|text| text.ends_with("No, disable external imports"))
        .unwrap_or_else(|| panic!("{name}: no No row: {rows:#?}"));
    (rows[no].clone(), rows[no + 1].clone())
}

/// Runs `case` in a fresh probe: the layout's files, the profile seeded as the case says, a
/// launch at 120x40 that answers the dialog with the case's keys and sends one prompt; then
/// checks the dialog's rows, the project entry's members and the main request's sources.
fn run_imports_case(case: &ImportsCase) {
    let name = case.name;
    let probe = Probe::new();
    let ws = probe.dir(r"home\proj\ws");
    let home = probe.home.display().to_string();
    let profile = probe.profile.display().to_string();
    let ws_text = ws.display().to_string();
    let place = |path: &str| {
        path.replace("{ws}", &ws_text)
            .replace("{home}", &home)
            .replace("{profile}", &profile)
    };
    for (path, text) in imports_layout(case.layout, &forward(&probe.home)) {
        let path = PathBuf::from(place(&path));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let trusted: &[&Path] = if case.trusted { &[&ws] } else { &[] };
    probe.seed_profile(trusted);
    if case.warning_shown {
        let key = forward(&ws);
        probe.edit_global_state(|members| {
            let projects = members
                .iter_mut()
                .find(|(name, _)| name == "projects")
                .map(|(_, projects)| projects);
            let Some(Json::Object(projects)) = projects else {
                panic!("no projects object")
            };
            let entry = projects
                .iter_mut()
                .find(|(name, _)| *name == key)
                .map(|(_, entry)| entry);
            let Some(Json::Object(entry)) = entry else {
                panic!("no project entry")
            };
            entry.push((
                "hasAgentsMdExternalIncludesWarningShown".into(),
                Json::Bool(true),
            ));
        });
    }
    probe.write_settings("{\"model\": \"claude-opus-5-5\"}\n");
    let mock = MockProvider::start_with(&probe.dir("mock"), &[]);
    let mut steps = Vec::new();
    if !case.trusted {
        steps.extend([
            wait_for("trust-up", "Accessing workspace:"),
            sleep("trust", 1200),
            keys("trust-down", &["Down"]),
            sleep("trust-down-shown", 1200),
            keys("trust-yes", &["Enter"]),
        ]);
    }
    if case.screen.is_some() {
        steps.push(wait_for("dialog-up", IMPORTS_TITLE));
        steps.push(sleep("dialog", 1200));
    }
    for (index, key) in case.keys.iter().enumerate() {
        steps.push(keys(&format!("key-{index}"), &[key]));
        steps.push(sleep(&format!("after-key-{index}"), 1200));
    }
    steps.extend([
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 1500),
        text("prompt", "Reply with one line."),
        keys("send", &["Enter"]),
        wait_for("reply", "Mock reply."),
        sleep("after reply", 1500),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let extra = [("ANTHROPIC_BASE_URL", mock.base_url())];
    let capture = probe.launch_with(&[], &ws, SIZE, &steps, &extra);
    assert_eq!(capture.exit_code(), 0, "{name}");

    match case.screen {
        Some(screen) => {
            let dialog = capture.screen("dialog");
            assert_imports_screen(dialog, screen, &home, name);
            let no = (
                "  ❯ No, disable external imports".to_owned(),
                "    Yes, allow external imports".to_owned(),
            );
            let yes = (
                "    No, disable external imports".to_owned(),
                "  ❯ Yes, allow external imports".to_owned(),
            );
            assert_eq!(pointer(dialog, name), no, "{name}");
            // Down moves the pointer to Yes, and Up back to No.
            for (index, key) in case.keys.iter().enumerate() {
                let wanted = match *key {
                    "Down" => &yes,
                    "Up" => &no,
                    _ => break,
                };
                let after = capture.screen(&format!("after-key-{index}"));
                assert_eq!(&pointer(after, name), wanted, "{name}: after {key}");
            }
        }
        None => assert!(
            capture.screens().all(|screen| !screen["rows"]
                .strings()
                .iter()
                .any(|text| text.contains(IMPORTS_TITLE))),
            "{name}: the dialog was shown"
        ),
    }
    // The dialog is erased once answered.
    assert!(
        !capture
            .transcript()
            .iter()
            .any(|text| text.contains(IMPORTS_TITLE)),
        "{name}: the dialog was left on the main screen"
    );

    let state = probe.global_state();
    let entry = &state["projects"][forward(&ws).as_str()];
    assert_eq!(
        entry.get("hasTrustDialogAccepted"),
        Some(&Json::Bool(true)),
        "{name}"
    );
    let warning = case.approved.is_some() || case.warning_shown;
    assert_eq!(
        entry.get("hasAgentsMdExternalIncludesWarningShown"),
        warning.then_some(&Json::Bool(true)),
        "{name}"
    );
    assert_eq!(
        entry.get("hasAgentsMdExternalIncludesApproved"),
        case.approved.map(Json::Bool).as_ref(),
        "{name}"
    );

    let bodies: Vec<Json> = mock
        .log()
        .iter()
        .filter(|record| record["type"].str() == "request")
        .map(|record| Json::parse(record["bodyUtf8"].str()))
        .collect();
    assert_eq!(bodies.len(), 1, "{name}");
    let found: Vec<(String, String)> = sources(&bodies[0])
        .into_iter()
        .map(|(path, kind, _)| (path, kind))
        .collect();
    let wanted: Vec<(String, String)> = case
        .sources
        .iter()
        .map(|(path, kind)| (place(path), kind.to_string()))
        .collect();
    assert_eq!(found, wanted, "{name}");
    probe.assert_no_provider_request();
}

/// The dialog of the 'three' layout and each way of answering it: Enter on the default No, Down
/// and Enter for Yes, Esc, and Down, Up and Enter; and after the trust dialog's Yes in an
/// untrusted workspace. No writes approval false and sends only the importing file; Yes writes
/// true and sends the imports after it, in import order; each choice marks the warning shown.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_imports_dialog_asks_once_and_keeps_the_answer() {
    let only = ["{ws}\\AGENTS.md"];
    let all = [
        "{ws}\\AGENTS.md",
        "{home}\\proj\\outside-rel.md",
        "{home}\\proj\\outside-abs.md",
        "{home}\\tilde.md",
    ];
    let mut untrusted = ImportsCase::shown(
        "untrusted workspace, trust Yes, then Enter",
        "three",
        &["Enter"],
        "screen.three",
        false,
        &only,
    );
    untrusted.trusted = false;
    let cases = [
        ImportsCase::shown("Enter", "three", &["Enter"], "screen.three", false, &only),
        ImportsCase::shown(
            "Down, Enter",
            "three",
            &["Down", "Enter"],
            "screen.three",
            true,
            &all,
        ),
        ImportsCase::shown("Esc", "three", &["Esc"], "screen.three", false, &only),
        ImportsCase::shown(
            "Down, Up, Enter",
            "three",
            &["Down", "Up", "Enter"],
            "screen.three",
            false,
            &only,
        ),
        untrusted,
    ];
    for case in &cases {
        run_imports_case(case);
    }
}

/// Nine imports list the first six and two summary rows, and Yes sends all nine; a rules file's
/// import is resolved from the rules file's folder and listed the same way.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_imports_dialog_lists_many_imports_and_a_rules_files() {
    let mut nine = vec!["{ws}\\AGENTS.md".to_owned()];
    nine.extend((1..=9).map(|n| format!("{{home}}\\proj\\ext{n}.md")));
    let nine: Vec<&str> = nine.iter().map(String::as_str).collect();
    let rule = [
        "{ws}\\AGENTS.md",
        "{ws}\\.ryuzi\\rules\\style.md",
        "{home}\\proj\\rule-outside.md",
    ];
    let cases = [
        ImportsCase::shown(
            "nine imports",
            "nine",
            &["Down", "Enter"],
            "screen.nine",
            true,
            &nine,
        ),
        ImportsCase::shown(
            "rules file import",
            "rule",
            &["Down", "Enter"],
            "screen.rule",
            true,
            &rule,
        ),
    ];
    for case in &cases {
        run_imports_case(case);
    }
}

/// No dialog shows when the warning was shown before, when only the user's file imports from
/// outside, or when the imports stay inside the workspace; the project entry gains no member.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_imports_dialog_is_not_shown_without_a_project_import_to_approve() {
    let mut warned = ImportsCase::not_shown(
        "warning already shown",
        "three",
        &[("{ws}\\AGENTS.md", "project")],
    );
    warned.warning_shown = true;
    let cases = [
        warned,
        ImportsCase::not_shown(
            "only the user file imports outside",
            "user",
            &[
                ("{profile}\\AGENTS.md", "user"),
                ("{home}\\tilde-user.md", "user"),
                ("{ws}\\AGENTS.md", "project"),
            ],
        ),
        ImportsCase::not_shown(
            "an import inside the workspace",
            "inside",
            &[
                ("{ws}\\AGENTS.md", "project"),
                ("{ws}\\docs\\inside.md", "project"),
            ],
        ),
    ];
    for case in &cases {
        run_imports_case(case);
    }
}

/// fixtures/settings/additional-directories-settings-120x40.json: settings files add
/// `additionalDirectories` without a dialog, `--add-dir` opens the start-up trust question, Yes
/// adds the folder for the session, and No starts without it with the notice while a settings
/// entry still lets the Read run. The 48-character probe root's wrapping is left out because the
/// probe helper cannot make a path shorter than its own test root.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn additional_directories_settings() {
    let fixture = common::fixture("settings/additional-directories-settings-120x40.json");
    let screens_fixture = &fixture["screens"];
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        if name == "adddir-no-48" {
            // The 48-character root's wrapping is left out because the probe helper cannot make a path shorter than its own test root.
            continue;
        }
        let source = match case.get("source") {
            Some(Json::String(source)) => Some(source.as_str()),
            _ => None,
        };
        let add_dir = case["addDir"].bool();
        let answer = case.get("answer").map(Json::str).unwrap_or("");
        let screens = if let Some(list) = case.get("screens") {
            list.strings()
        } else {
            let target = case["sameAs"].str();
            fixture["cases"]
                .array()
                .iter()
                .find(|other| other["name"].str() == target)
                .unwrap()["screens"]
                .strings()
        };
        let root_length = case
            .get("rootLength")
            .map(|length| length.integer() as usize)
            .unwrap_or(61);
        let mut probe = Probe::new();
        probe.home = probe.dir_of_length(root_length);
        probe.profile = probe.home.join("profile");
        probe.temp = probe.home.join("temp");
        fs::create_dir(&probe.profile).unwrap();
        fs::create_dir(&probe.temp).unwrap();
        let ws = probe.home.join("ws");
        fs::create_dir(&ws).unwrap();
        let extra = probe.home.join("extraA");
        fs::create_dir(&extra).unwrap();
        fs::write(extra.join("a.txt"), "extra line 1\n").unwrap();
        probe.seed_profile(&[&ws]);
        let extra_text = quote(&extra.display().to_string());
        let user_settings = if source == Some("user") {
            format!(
                "{{\"theme\": \"auto\", \"permissions\": {{\"additionalDirectories\": [{extra_text}]}}}}"
            )
        } else {
            "{\"theme\": \"auto\"}".to_owned()
        };
        probe.write_settings(&user_settings);
        let project = ws.join(r".ryuzi\settings.json");
        let local = ws.join(r".ryuzi\settings.local.json");
        let permission_settings =
            format!("{{\"permissions\": {{\"additionalDirectories\": [{extra_text}]}}}}");
        if source == Some("project") {
            fs::create_dir(ws.join(".ryuzi")).unwrap();
            fs::write(&project, &permission_settings).unwrap();
        }
        if source == Some("local") {
            fs::create_dir(ws.join(".ryuzi")).unwrap();
            fs::write(&local, &permission_settings).unwrap();
        }
        let settings_files = [
            probe.profile.join("settings.json"),
            project.clone(),
            local.clone(),
        ];
        let before: Vec<Option<Vec<u8>>> = settings_files
            .iter()
            .map(|path| fs::read(path).ok())
            .collect();

        let root = probe.dir("mock");
        let read_input = serde_json::json!({"file_path": extra.join("a.txt")}).to_string();
        let first = root.join("read.sse");
        let second = root.join("done.sse");
        fs::write(
            &first,
            tool_use_script("msg_adddir_read", "toolu_adddir_read", "Read", &read_input),
        )
        .unwrap();
        fs::write(&second, text_script("msg_adddir_done", "Done.")).unwrap();
        let mock_args = [
            "--reply".to_owned(),
            "ok".to_owned(),
            "--target-model".to_owned(),
            "claude-opus-5-5".to_owned(),
            "--queue-events".to_owned(),
            first.display().to_string(),
            "--queue-events".to_owned(),
            second.display().to_string(),
        ];
        let mock_args_ref: Vec<&str> = mock_args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&root, &mock_args_ref);
        let settings_add = source.is_some();
        let accepted = add_dir && answer == "Yes, add it";
        let read_runs = settings_add || accepted;
        let mut steps: Vec<common::shell::Step> = Vec::new();
        if add_dir {
            steps.push(wait_for("startupQuestion", "Adding a new directory:"));
            steps.push(sleep("startup-settled", 300));
            if accepted {
                steps.push(keys("dialogDown", &["Down"]));
                steps.push(sleep("down-settled", 300));
                steps.push(keys("dialog-yes", &["Enter"]));
            } else {
                steps.push(keys("dialog-no", &["Enter"]));
                steps.push(wait_for("notice", "Started without --add-dir"));
            }
            steps.push(wait_for(
                "composer-visible",
                &format!("{PRODUCT} v{VERSION}"),
            ));
            steps.push(sleep("composer-settled", 1000));
        } else {
            steps.push(wait_for(
                "composer-visible",
                &format!("{PRODUCT} v{VERSION}"),
            ));
            steps.push(sleep("composer-settled", 1500));
        }
        steps.push(text("prompt", "Read the note."));
        steps.push(sleep("typed", 500));
        steps.push(keys("prompt-enter", &["Enter"]));
        if read_runs {
            steps.push(wait_for("outcome", "Done."));
            steps.push(sleep("outcome-settled", 1000));
        } else {
            steps.push(wait_for("outcome", "Do you want to proceed?"));
            steps.push(sleep("outcome-settled", 1000));
            steps.push(keys("esc", &["Escape"]));
            steps.push(wait_for(
                "esc",
                "Interrupted · What should Ryuzi do instead?",
            ));
            steps.push(sleep("esc-settled", 1500));
        }
        steps.extend(exit_by_ctrl_c_twice());
        let mut argv = fixture["argv"].strings();
        if add_dir {
            argv.push("--add-dir".into());
            argv.push(extra.display().to_string());
        }
        let capture = probe.launch_with(
            &argv.iter().map(String::as_str).collect::<Vec<_>>(),
            &ws,
            SIZE,
            &steps,
            &[
                ("ANTHROPIC_BASE_URL", mock.base_url()),
                ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ],
        );
        assert_eq!(capture.exit_code(), 0, "{name}");
        let home_text = probe.home.display().to_string();
        let forward_home = forward(&probe.home);
        let posix = format!(
            "/{}{}",
            forward_home[..1].to_lowercase(),
            &forward_home[2..]
        );
        let mut banner = composer_header(1, SIZE.0, r"~\ws");
        banner[1].1 = format!(
            "{} claude-opus-5-5 · API Usage Billing",
            common::shell::LOGO[1]
        );
        let check_screen = |screen_name: &str, label: &str| {
            let screen = capture.screen(label);
            let rows = fixture_rows(&screens_fixture[screen_name]["rows"], SIZE.0, "");
            for (at, raw) in rows {
                if raw == "{effortNotice}" || raw.contains("{spinner}") {
                    continue;
                }
                if (1..=3).contains(&at)
                    && (raw.contains("Claude Code")
                        || raw.contains("API Usage Billing")
                        || raw.contains("~\\ws"))
                {
                    assert_eq!(
                        row(screen, at),
                        banner[at - 1].1.as_str(),
                        "{name} {screen_name} row {at}"
                    );
                    continue;
                }
                let suffix = raw.contains("{agentsSuffix}");
                let mut want = raw
                    .replace("{boxRule}", &"─".repeat(SIZE.0))
                    .replace("{dashedRule}", &"╌".repeat(SIZE.0))
                    .replace("{home}", &home_text)
                    .replace("{homePosix}", &posix)
                    .replace("{agentsSuffix}", "")
                    .replace("Claude Code", PRODUCT)
                    .replace("Claude", PRODUCT);
                let actual = row(screen, at);
                if let Some(tail) = want.strip_prefix("{blinkDot}") {
                    let tail = tail.to_owned();
                    assert!(
                        actual == format!("●{tail}") || actual == format!(" {tail}"),
                        "{name} {screen_name} row {at}: {actual:?}"
                    );
                } else if suffix {
                    want = want.trim_end().to_owned();
                    assert_eq!(
                        actual.trim_end_matches(" · ← for agents"),
                        want,
                        "{name} {screen_name} row {at}"
                    );
                } else {
                    assert_eq!(actual, want, "{name} {screen_name} row {at}");
                }
            }
        };
        for screen in &screens {
            let label = match screen.as_str() {
                "startupQuestion" => "startupQuestion",
                "startupQuestionYesFocused" => "dialogDown",
                "addedComposer"
                | "declinedNoticeAtRoot61"
                | "declinedNoticeAtRoot48"
                | "declinedNoticeAtRoot70"
                | "settingsOnlyComposer" => "composer-settled",
                "addedRead"
                | "settingsOnlyRead"
                | "settingsAndDeclinedRead"
                | "declinedReadPromptAtRoot61"
                | "declinedReadPromptAtRoot48"
                | "declinedReadPromptAtRoot70"
                | "noDirsReadPrompt" => "outcome-settled",
                "declinedEsc" => "esc-settled",
                other => panic!("{name}: screen {other}"),
            };
            check_screen(screen, label);
        }
        let after: Vec<Option<Vec<u8>>> = settings_files
            .iter()
            .map(|path| fs::read(path).ok())
            .collect();
        assert_eq!(after, before, "{name}: settings files changed");
        let excludes = probe.home.join(r".config\git\ignore");
        if source == Some("local") {
            assert_eq!(
                fs::read_to_string(&excludes).unwrap(),
                "**/.ryuzi/settings.local.json\n",
                "{name}: excludes file"
            );
        } else {
            assert!(!excludes.exists(), "{name}: excludes file written");
        }
        assert!(
            !probe.global_state().to_text().contains("extraA"),
            "{name}: global state names the added folder"
        );
        let bodies: Vec<Json> = mock
            .finish()
            .iter()
            .map(|record| Json::parse(record["bodyUtf8"].str()))
            .filter(|body| body["model"].str() == "claude-opus-5-5")
            .collect();
        assert_eq!(bodies.len(), if read_runs { 2 } else { 1 }, "{name}");
        if read_runs {
            let messages = bodies[1]["messages"].array();
            let last = messages.last().unwrap();
            let content = last["content"].array();
            assert_eq!(content.len(), 1, "{name}");
            let block = &content[0];
            let Json::Object(members) = block else {
                panic!("{name}: read result is not an object")
            };
            let names: Vec<&str> = members.iter().map(|(key, _)| key.as_str()).collect();
            assert_eq!(
                names,
                vec!["tool_use_id", "type", "content", "cache_control"],
                "{name}: read result member order"
            );
            assert_eq!(block["tool_use_id"].str(), "toolu_adddir_read", "{name}");
            assert_eq!(block["type"].str(), "tool_result", "{name}");
            assert_eq!(block["content"].str(), "1\textra line 1\n2\t", "{name}");
            assert_eq!(block["cache_control"]["type"].str(), "ephemeral", "{name}");
            assert!(block.get("is_error").is_none(), "{name}");
        }
    }
}
