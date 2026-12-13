//! Reloading contributions through a Windows pseudo console (P29, seams S2 and S5).

#![cfg(windows)]

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::thread;

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    keys, post, sleep, text, wait_exit, wait_for, wait_for_within, Probe, PRODUCT, VERSION,
};

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// Each capture step can make a single local change before it reads the next frame.
fn changes(actions: Vec<Box<dyn FnOnce() + Send>>) -> String {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}/change", listener.local_addr().unwrap());
    thread::spawn(move || {
        for action in actions {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = String::new();
            BufReader::new(&stream).read_line(&mut request).unwrap();
            assert!(request.starts_with("POST /change "));
            action();
            stream
                .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .unwrap();
        }
    });
    url
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn reload_selects_the_skill_that_shadows_a_prompt_command() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(r#"{"model":"claude-opus-5-5"}"#);
    let command = probe.profile.join("commands/probe-dup.md");
    write(
        &command,
        "---\ndescription: An owned command\n---\nCommand body.\n",
    );
    let skill = probe.profile.join("skills/probe-dup/SKILL.md");
    let workspace_skill = skill.clone();
    let url = changes(vec![
        Box::new(move || {
            write(
                &workspace_skill,
                "---\ndescription: An owned skill\n---\nFirst: $0. Second: $ARGUMENTS[1]. Skill body with $ARGUMENTS.\n",
            );
        }),
        Box::new({
            let skill = skill.clone();
            move || {
                fs::remove_file(skill).unwrap();
                fs::remove_file(command).unwrap();
            }
        }),
    ]);
    let mock = MockProvider::start(&probe.dir("mock"), "Reload selected.");
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("before", "/probe-dup"),
        wait_for_within("command", "An owned command (user)", 3_000),
        keys("clear", &["Backspace"; 10]),
        post("add a skill", &url),
        text("reload", "/reload-skills"),
        keys("run reload", &["Enter"]),
        wait_for_within(
            "reload result",
            "⎿ \u{a0}Reloaded skills: 2 skills available (none added or removed).",
            3_000,
        ),
        text("filter", "/probe-du"),
        wait_for_within("skill", "An owned skill (user)", 3_000),
        keys("complete selected skill", &["Tab"]),
        text("arguments", "alpha beta"),
        keys("submit", &["Enter"]),
        wait_for_within("reply", "Reload selected.", 5_000),
        post("remove the contributions", &url),
        text("stale", "/probe-dup"),
        keys("submit stale", &["Enter"]),
        wait_for_within("unknown", "Unknown command: /probe-dup", 3_000),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    for label in ["command", "reload result", "skill", "reply", "unknown"] {
        assert!(capture.waited(label), "missing {label}");
    }
    let mut requests = mock.finish();
    assert_eq!(requests.len(), 1);

    let mock = MockProvider::start(&probe.dir("resumed-mock"), "Reopened Session answered.");
    let resumed = probe.launch_with(
        &["--continue"],
        &workspace,
        (120, 40),
        &[
            wait_for(
                "changed endpoint",
                "Send conversation history to anthropic?",
            ),
            keys("approve transfer", &["Up", "Enter"]),
            wait_for_within("previous invocation", "❯ /probe-dup alpha beta", 3_000),
            text("follow up", "Continue."),
            keys("send follow up", &["Enter"]),
            wait_for_within("new reply", "Reopened Session answered.", 5_000),
            keys("exit", &["Ctrl+C", "Ctrl+C"]),
            wait_exit("exited"),
        ],
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(resumed.exit_code(), 0);
    let reopened_requests = mock.finish();
    assert_eq!(reopened_requests.len(), 1);
    requests.extend(reopened_requests);
    let base = skill.parent().unwrap().to_string_lossy().replace('/', "\\");
    for request in requests {
        let body = Json::parse(request["bodyUtf8"].str());
        let blocks = body["messages"][0]["content"].array();
        let texts: Vec<_> = blocks.iter().map(|block| block["text"].str()).collect();
        assert!(texts.contains(
            &"<command-message>probe-dup</command-message>\n<command-name>/probe-dup</command-name>\n<command-args>alpha beta</command-args>\n"
        ));
        let expected = format!("Base directory for this skill: {base}\n\nFirst: alpha. Second: beta. Skill body with alpha beta.\n");
        assert!(texts.contains(&expected.as_str()), "{texts:?}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_completed_skill_does_not_submit_its_arguments_to_a_same_named_command() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(r#"{"model":"claude-opus-5-5"}"#);
    let skill = probe.profile.join("skills/probe-choice/SKILL.md");
    write(&skill, "An owned skill.\n");
    write(
        &probe.profile.join("commands/probe-choice.md"),
        "An owned command with $ARGUMENTS.\n",
    );
    let url = changes(vec![Box::new(move || fs::remove_file(skill).unwrap())]);
    let mock = MockProvider::start(&probe.dir("mock"), "An owned command replied.");
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("seed history", "/unused-history-probe"),
        keys("submit local input", &["Enter"]),
        wait_for_within(
            "history input",
            "Unknown command: /unused-history-probe",
            3_000,
        ),
        text("filter skill", "/probe-choic"),
        wait_for_within("skill", "An owned skill. (user)", 3_000),
        keys("complete skill", &["Tab"]),
        text("draft argument", "old markeX"),
        post("remove the skill", &url),
        sleep("watcher refreshes", 4_000),
        keys("recall history", &["Up"]),
        keys("return to draft", &["Down"]),
        keys("edit argument", &["End", "Backspace"]),
        text("edited argument", "r"),
        keys("submit stale completion", &["Enter"]),
        sleep("stale result", 1_000),
        text("filter command", "/probe-choic"),
        wait_for_within(
            "command fallback",
            "An owned command with $ARGUMENTS. (user)",
            3_000,
        ),
        keys("complete command", &["Tab"]),
        text("new argument", "approved marker"),
        keys("submit selected command", &["Enter"]),
        wait_for_within("command reply", "An owned command replied.", 5_000),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    let requests = mock.finish();
    assert_eq!(
        requests.len(),
        1,
        "the stale completion reached the Provider"
    );
    assert!(capture.screen("stale result")["rows"]
        .strings()
        .iter()
        .any(|row| row.contains("Unknown command: /probe-choice")));
    let body = Json::parse(requests[0]["bodyUtf8"].str());
    let blocks = body["messages"][0]["content"].array();
    assert_eq!(
        blocks.last().unwrap()["text"].str(),
        "An owned command with approved marker.\n"
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_open_menu_updates_for_existing_directories_and_new_ones_wait_for_input() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let existing = workspace.join(".ryuzi/commands");
    fs::create_dir_all(&existing).unwrap();
    let late = workspace.join(".ryuzi/skills/watch-absent/SKILL.md");
    let url = changes(vec![Box::new(move || {
        write(
            &existing.join("watch-existing/child/prompt.md"),
            "An existing directory contribution.\n",
        );
        write(&late, "A new directory contribution.\n");
    })]);
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("filter", "/watch"),
        wait_for_within("initial menu", "No commands match", 3_000),
        post("add both", &url),
        wait_for_within(
            "automatic update",
            "An existing directory contribution. (project)",
            5_500,
        ),
        sleep("no input after the update", 1_000),
        keys("interact", &["Backspace"]),
        wait_for_within(
            "new folder discovered",
            "A new directory contribution. (project)",
            3_000,
        ),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (120, 40), &steps);
    assert_eq!(capture.exit_code(), 0);
    for label in ["automatic update", "no input after the update"] {
        let rows = capture.screen(label)["rows"].strings();
        assert!(
            rows.iter().any(|row| row.contains("/watch-existing")),
            "{label}"
        );
        assert!(
            rows.iter().all(|row| !row.contains("/watch-absent")),
            "{label}"
        );
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_deep_command_appears_on_reload_without_an_automatic_menu_update() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let folder = workspace.join(".ryuzi/commands");
    fs::create_dir_all(&folder).unwrap();
    let url = changes(vec![Box::new(move || {
        write(
            &folder.join("watch-deep/child/grandchild/prompt.md"),
            "A deep directory command.\n",
        );
    })]);
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("filter", "/watch-deep"),
        wait_for_within("initial menu", "No commands match", 3_000),
        post("write deep command", &url),
        sleep("menu without input", 5_000),
        keys("clear filter", &["Backspace"; 11]),
        text("reload", "/reload-skills"),
        keys("run reload", &["Enter"]),
        wait_for_within(
            "reloaded",
            "Reloaded skills: 1 skill available (1 added).",
            3_000,
        ),
        text("filter after reload", "/watch-deep"),
        wait_for_within("deep command", "A deep directory command. (project)", 3_000),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (120, 40), &steps);
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.screen("menu without input")["rows"]
        .strings()
        .iter()
        .any(|row| row.contains("No commands match")));
}

#[test]
#[ignore = "pseudo-console lane: waits for the 60-second skill watcher idle threshold"]
fn returning_after_idle_discovers_a_deep_command() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let folder = workspace.join(".ryuzi/commands");
    fs::create_dir_all(&folder).unwrap();
    let url = changes(vec![Box::new(move || {
        write(
            &folder.join("idle-deep/child/grandchild/prompt.md"),
            "A deep command discovered on idle wake.\n",
        );
    })]);
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("filter", "/idle-deep"),
        wait_for_within("initial menu", "No commands match", 3_000),
        sleep("idle", 63_000),
        post("write deep command", &url),
        sleep("still idle", 900),
        keys("wake watcher", &["Backspace"]),
        wait_for_within(
            "deep command after input",
            "A deep command discovered on idle wake. (project)",
            4_000,
        ),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch(&workspace, (120, 40), &steps);
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.screen("still idle")["rows"]
        .strings()
        .iter()
        .any(|row| row.contains("No commands match")));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_selected_plugin_prompt_is_refused_after_the_plugin_is_disabled() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(r#"{"model":"claude-opus-5-5"}"#);
    write(
        &workspace.join("plugin/.ryuzi-plugin/plugin.json"),
        r#"{"name":"p29-owned","version":"1.0.0"}"#,
    );
    write(
        &workspace.join("plugin/commands/owned-prompt.md"),
        "An owned plugin command.\n",
    );
    let settings = workspace.join(".ryuzi/settings.json");
    let url = changes(vec![Box::new(move || {
        write(
            &settings,
            r#"{"enabledPlugins":{"p29-owned@inline":false}}"#,
        );
    })]);
    let mock = MockProvider::start(&probe.dir("mock"), "The disabled command ran.");
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("filter", "/p29-owned:owned-prompt"),
        wait_for_within("plugin menu", "(p29-owned) An owned plugin command.", 3_000),
        post("disable the plugin", &url),
        keys("submit stale", &["Enter"]),
        wait_for_within("unknown", "Unknown command: /p29-owned:owned-prompt", 3_000),
        text("filter after reload", "/p29-owned"),
        wait_for_within("empty menu", "No commands match", 3_000),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(
        &["--plugin-dir", "./plugin"],
        &workspace,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    assert!(mock.finish().is_empty());
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn disabling_a_directory_skill_leaves_its_same_named_prompt_command_available() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(r#"{"model":"claude-opus-5-5"}"#);
    write(
        &workspace.join(".ryuzi/skills/probe-choice/SKILL.md"),
        "A project skill.\n",
    );
    write(
        &probe.profile.join("commands/probe-choice.md"),
        "A user command with $ARGUMENTS.\n",
    );
    let settings = workspace.join(".ryuzi/settings.json");
    let url = changes(vec![Box::new(move || {
        write(
            &settings,
            r#"{"enabledPlugins":{"probe-choice@skills-dir":false}}"#,
        );
    })]);
    let mock = MockProvider::start(&probe.dir("mock"), "Command selected.");
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("filter project skill", "/probe-choice"),
        wait_for_within("project skill", "A project skill. (project)", 3_000),
        post("disable the skill", &url),
        keys("reject stale", &["Enter"]),
        wait_for_within("unknown", "Unknown command: /probe-choice", 3_000),
        text("filter user command", "/probe-choice"),
        wait_for_within(
            "user command",
            "A user command with $ARGUMENTS. (user)",
            3_000,
        ),
        keys("complete command", &["Tab"]),
        text("argument", "a marker"),
        keys("send user command", &["Enter"]),
        wait_for_within("reply", "Command selected.", 5_000),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    let requests = mock.finish();
    assert_eq!(requests.len(), 1);
    let body = Json::parse(requests[0]["bodyUtf8"].str());
    let blocks = body["messages"][0]["content"].array();
    assert_eq!(
        blocks.last().unwrap()["text"].str(),
        "A user command with a marker.\n"
    );
}
