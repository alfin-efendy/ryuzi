//! `/debug` in a Session through a Windows pseudo console (seam AS2), compared with the recording
//! of the comparator's (fixtures/terminal/debug-command-120x40.json).

#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::mock::{text_script, MockProvider};
use common::shell::{
    keys, row, text, wait_exit, wait_for, wait_for_within, Probe, PRODUCT, VERSION,
};

fn recording() -> Json {
    common::fixture("terminal/debug-command-120x40.json")
}

/// The rows of a screen, without trailing spaces.
fn rows(screen: &Json) -> Vec<String> {
    (0..screen["rows"].array().len())
        .map(|index| row(screen, index))
        .collect()
}

/// The text blocks of the last user message of a request the mock logged.
fn last_user_texts(request: &Json) -> Vec<String> {
    let body = Json::parse(request["bodyUtf8"].str());
    let message = body["messages"]
        .array()
        .iter()
        .rev()
        .find(|message| message["role"].str() == "user")
        .expect("a user message");
    message["content"]
        .array()
        .iter()
        .map(|block| block["text"].str().to_owned())
        .collect()
}

/// The row of the focused command in the menu.
fn focused(screen: &Json) -> String {
    rows(screen)
        .into_iter()
        .find(|row| row.starts_with("  ❯ /"))
        .unwrap_or_else(|| panic!("no focused command in {:#?}", rows(screen)))
}

/// `/deb` and `/debug`, typed and not submitted, focus `/debug` first with the recorded
/// description, and send nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_command_list_shows_debug_as_recorded() {
    let recording = recording();
    let list = &recording["commandList"];
    let description = list["debugRow"]["description"].str();
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let typed = list["typed"].strings();
    let capture = probe.launch(
        &workspace,
        (120, 40),
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("type deb", &typed[0]),
            wait_for_within("deb", description, 3_000),
            text("type ug", &typed[1][typed[0].len()..]),
            wait_for_within("debug", &format!("❯\u{a0}{}", typed[1]), 3_000),
            keys("close", &["Esc", "Esc"]),
            keys("exit", &["Ctrl+C", "Ctrl+C"]),
            wait_exit("exited"),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    let recorded = list["rows"]["32"].str();
    for label in ["deb", "debug"] {
        let screen = capture.screen(label);
        let row = focused(screen);
        // Ryuzi's description column is its own (fixtures/discovery/slash-menu-120x40.json):
        // the row is the name, spaces, then the recorded description.
        let (name, rest) = row["  ❯ ".len()..].split_once(' ').unwrap();
        assert_eq!(name, list["debugRow"]["name"].str(), "{label}");
        assert_eq!(rest.trim_start(), description, "{label}");
        assert!(recorded.ends_with(description));
        let menu: Vec<String> = rows(screen)
            .into_iter()
            .filter(|row| row.starts_with("  ❯ /") || row.starts_with("    /"))
            .collect();
        assert_eq!(menu.first(), Some(&row), "{label}: /debug leads the list");
    }
    assert_eq!(list["providerRequests"].integer(), 0);
    probe.assert_no_provider_request();
}

/// `/debug` turns debug logging on for the Session and starts its prompt: the notice under the
/// line, the command tags, a prompt that says logging was just turned on and names the log, and
/// a log that the Turn writes to; a second `/debug`, with an issue, finds logging on and the
/// log's size and last lines in its prompt.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn debug_turns_on_logging_and_starts_the_prompt_as_recorded() {
    let recording = recording();
    let common = &recording["commonRun"];
    let mut probe = Probe::new();
    probe.profile = probe.dir(r"home\profile");
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(r#"{"model":"claude-opus-5-5"}"#);
    let harness = probe.dir("harness");
    let first = harness.join("first.sse");
    let second = harness.join("second.sse");
    fs::write(&first, text_script("msg_debug_1", "FIRST-DONE")).unwrap();
    fs::write(&second, text_script("msg_debug_2", "SECOND-DONE")).unwrap();
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--queue-events",
            first.to_str().unwrap(),
            "--queue-events",
            second.to_str().unwrap(),
        ],
    );
    let arg_case = recording["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == "debug-run-arg")
        .unwrap();
    let issue = arg_case["expect"]["issue"].str();
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("type debug", "/debug"),
            keys("submit", &["Enter"]),
            wait_for_within("first reply", "FIRST-DONE", 10_000),
            text("type debug with an issue", &format!("/debug {issue}")),
            keys("submit again", &["Enter"]),
            wait_for_within("second reply", "SECOND-DONE", 10_000),
            keys("exit", &["Ctrl+C", "Ctrl+C"]),
            wait_exit("exited"),
        ],
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.waited("second reply"));

    // Compare both notices with the recorded home-relative path and the actual Session ID.
    let log = fs::read_link(probe.profile.join("debug/latest")).unwrap();
    let session = log.file_stem().unwrap().to_str().unwrap();
    assert_eq!(session.len(), 36, "{session}");
    assert_eq!(
        log,
        probe.profile.join("debug").join(format!("{session}.txt"))
    );
    for (label, line, reply) in [
        ("first reply", "/debug".to_owned(), "FIRST-DONE"),
        ("second reply", format!("/debug {issue}"), "SECOND-DONE"),
    ] {
        let expected: Vec<_> = common["screen"]
            .strings()
            .iter()
            .map(|row| {
                row.replace("{typed line}", &line)
                    .replace("{session}", session)
                    .replace("{reply}", reply)
            })
            .collect();
        let screen = rows(capture.screen(label));
        assert!(
            screen
                .windows(expected.len())
                .any(|window| window == expected),
            "{screen:#?}"
        );
    }

    // Debug logging is on for the Session: the log and its latest link exist and the Turns wrote to it.
    let written = fs::read_to_string(&log).unwrap();
    assert!(written.lines().count() >= 2, "{written}");
    for line in written.lines() {
        assert!(
            line.contains("Z [DEBUG] ") || line.contains("Z [INFO] "),
            "{line}"
        );
    }

    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let log_text = log.display().to_string();

    // The first /debug: the tags, then a prompt with logging just turned on and no file yet.
    let first = last_user_texts(&requests[0]);
    let n = first.len();
    assert_eq!(first[n - 2], common["commandTags"].str());
    let prompt = &first[n - 1];
    assert!(prompt.contains(&format!("`{log_text}`")), "{prompt}");
    assert!(prompt.contains(JUST_ENABLED), "{prompt}");
    let run = &recording["cases"].array()[0]["expect"];
    assert!(prompt.contains(run["log"].str()), "{prompt}");
    assert_eq!(n, run["userMessageTextBlocks"].array().len());
    let body = Json::parse(requests[0]["bodyUtf8"].str());
    for tool in common["allowedTools"].strings() {
        assert!(
            body["tools"]
                .array()
                .iter()
                .any(|entry| entry["name"].str() == tool),
            "{tool} unavailable"
        );
        assert!(prompt.contains(tool.as_str()), "missing {tool} in {prompt}");
    }
    // The shell has no `--debug` launch option, so the prompt suggests no restart with it.
    assert!(!prompt.contains("--debug"), "{prompt}");
    assert!(
        prompt.contains("[ERROR]") && prompt.contains("[WARN]"),
        "{prompt}"
    );
    assert!(prompt.contains(DEFAULT_ISSUE), "{prompt}");
    for file in [
        probe.profile.join("settings.json"),
        workspace.join(".ryuzi").join("settings.json"),
        workspace.join(".ryuzi").join("settings.local.json"),
    ] {
        assert!(prompt.contains(&file.display().to_string()), "{prompt}");
    }
    assert!(!prompt.contains("Claude"), "{prompt}");

    // The second: logging already on, the log's size and last lines, the issue as typed.
    let second = last_user_texts(&requests[1]);
    assert_eq!(second.len(), 2, "no reminders on a later prompt");
    assert_eq!(
        second[0],
        common["commandTagsWithArguments"]
            .str()
            .replace("{arguments}", issue)
    );
    let prompt = &second[1];
    assert!(!prompt.contains(JUST_ENABLED), "{prompt}");
    assert!(!prompt.contains("No log file exists yet."), "{prompt}");
    let size = prompt
        .lines()
        .find_map(|line| line.strip_prefix("Log size: "))
        .unwrap_or_else(|| panic!("no size in {prompt}"));
    assert!(size.ends_with(" bytes"), "{size}");
    assert!(prompt.contains("### Last 20 lines"), "{prompt}");
    assert!(prompt.contains("[engine] turn 1 end"), "{prompt}");
    assert!(prompt.contains(&format!("\n{issue}\n")), "{prompt}");
    assert!(!prompt.contains(DEFAULT_ISSUE), "{prompt}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn clear_starts_a_session_with_its_own_debug_log() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(r#"{"model":"claude-opus-5-5"}"#);
    let mock = MockProvider::start_with(&probe.dir("mock"), &[]);
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("first", "/debug"),
            keys("submit", &["Enter"]),
            wait_for("reply", "Mock reply."),
            text("new session", "/clear"),
            keys("clear", &["Enter"]),
            wait_for("cleared", "❯ /clear"),
            text("second", "/debug"),
            keys("submit again", &["Enter"]),
            wait_for("new reply", "Mock reply."),
            keys("exit", &["Ctrl+C", "Ctrl+C"]),
            wait_exit("exited"),
        ],
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let logs: Vec<_> = fs::read_dir(probe.profile.join("debug"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "txt"))
        .collect();
    assert_eq!(logs.len(), 2, "{logs:?}");
    for request in requests {
        let blocks = last_user_texts(&request);
        let prompt = blocks.last().unwrap();
        assert!(prompt.contains(JUST_ENABLED), "{prompt}");
        assert!(prompt.contains("No log file exists yet."), "{prompt}");
    }
}

/// Ryuzi's words for the facts the recording lists (ADR 0025).
const JUST_ENABLED: &str = "## Debug logging turned on now";
const DEFAULT_ISSUE: &str = "The user named no specific problem.";
