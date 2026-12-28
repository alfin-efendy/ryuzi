//! Reloading contributions through a Windows pseudo console (seams S2 and S5).

#![cfg(windows)]

mod common;

use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::TcpListener;
use std::ops::Deref;
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use common::json::Json;
use common::mock::{tool_use_script, MockProvider};
use common::shell::{
    assert_drawn_cursor, keys, observe_text, post, sleep, text, wait_exit, wait_for,
    wait_for_within, Probe, CONSENT_QUIET_MS, PRODUCT, VERSION,
};

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

struct Changes {
    url: String,
    stop: Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl Deref for Changes {
    type Target = str;

    fn deref(&self) -> &str {
        &self.url
    }
}

impl Drop for Changes {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Each capture step can make a single local change before it reads the next frame.
fn changes(actions: Vec<Box<dyn FnOnce() + Send>>) -> Changes {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/change", listener.local_addr().unwrap());
    let (stop, cancelled) = mpsc::channel();
    let worker = thread::spawn(move || {
        for action in actions {
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        if cancelled.recv_timeout(Duration::from_millis(20))
                            != Err(RecvTimeoutError::Timeout)
                        {
                            return;
                        }
                    }
                    Err(error) => panic!("change listener failed: {error}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            let mut request = String::new();
            BufReader::new(&stream).read_line(&mut request).unwrap();
            assert!(request.starts_with("POST /change "));
            action();
            stream
                .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .unwrap();
        }
    });
    Changes {
        url,
        stop,
        worker: Some(worker),
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn default_home_uses_the_data_directory_for_user_contributions() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let state = probe.seed_profile(&[&workspace]);
    fs::write(probe.home.join(".ryuzi.json"), state).unwrap();
    write(
        &probe.home.join(".ryuzi/skills/probe-home-skill/SKILL.md"),
        "Skill from the default data directory.\n",
    );
    write(
        &probe.home.join(".ryuzi/commands/probe-home-command.md"),
        "Command from the default data directory.\n",
    );
    write(
        &probe.home.join("skills/probe-home-other/SKILL.md"),
        "Skill outside the data directory.\n",
    );
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("find contributions", "/probe-home"),
            wait_for_within("default directory", "/probe-home-command", 3_000),
            keys("exit", &["Ctrl+C", "Ctrl+C"]),
            wait_exit("exited"),
        ],
        &[("RYUZI_CONFIG_DIR", String::new())],
    );
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.waited("default directory"));
    let rows = capture.screen("default directory")["rows"].strings();
    assert!(rows.iter().any(|row| row.contains("/probe-home-skill")));
    assert!(rows.iter().all(|row| !row.contains("/probe-home-other")));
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
            sleep("consent ready", CONSENT_QUIET_MS),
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
        let attribution = "<system-reminder>\nCommit and pull request attribution: do not add a line that credits Ryuzi or the model, such as a co-author trailer or a generated-with note, to a commit message or a pull request description you write, unless the user's own instructions ask for one.\n</system-reminder>";
        let metadata = "<command-message>probe-dup</command-message>\n<command-name>/probe-dup</command-name>\n<command-args>alpha beta</command-args>\n";
        let expected = format!("Base directory for this skill: {base}\n\nFirst: alpha. Second: beta. Skill body with alpha beta.\n");
        assert_eq!(texts, [attribution, metadata, &expected]);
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
    let sentinel = probe.profile.join("commands/p29-watch-sentinel.md");
    let url = changes(vec![Box::new(move || {
        fs::remove_file(skill).unwrap();
        write(&sentinel, "The watcher applied the change.\n");
    })]);
    let mock = MockProvider::start(&probe.dir("mock"), "An owned command replied.");
    let steps = [
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("seed history", "/p29-watch-sentinel"),
        keys("submit local input", &["Enter"]),
        wait_for_within(
            "history input",
            "Unknown command: /p29-watch-sentinel",
            3_000,
        ),
        text("filter skill", "/probe-choic"),
        wait_for_within("skill", "An owned skill. (user)", 3_000),
        keys("complete skill", &["Tab"]),
        text("draft argument", "old markeX"),
        post("remove the skill", &url),
        keys("recall history", &["Up"]),
        wait_for_within(
            "watcher refreshed",
            "The watcher applied the change. (user)",
            5_500,
        ),
        keys(
            "dismiss the sentinel menu and return to draft",
            &["Esc", "Down"],
        ),
        keys("edit argument", &["End", "Backspace"]),
        text("edited argument", "r"),
        keys("submit stale completion", &["Enter"]),
        wait_for_within(
            "stale result",
            "/probe-choice changed. Select it again to run it.",
            3_000,
        ),
        wait_for_within(
            "stale arguments",
            "Args from /probe-choice: old marker",
            3_000,
        ),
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
        .any(|row| row.contains("/probe-choice changed. Select it again to run it.")));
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
        // `/watch` alone is close enough to `/batch` for the menu.
        text("filter", "/watch-"),
        wait_for_within("initial menu", "No commands match", 3_000),
        post("add both", &url),
        wait_for_within(
            "automatic update",
            "An existing directory contribution. (project)",
            5_500,
        ),
        observe_text(
            "no input after the update",
            "A new directory contribution. (project)",
            16_000,
        ),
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
    assert!(!capture.waited("no input after the update"));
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
        observe_text(
            "menu without input",
            "A deep directory command. (project)",
            5_000,
        ),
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
    assert!(!capture.waited("menu without input"));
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
        observe_text(
            "still idle",
            "A deep command discovered on idle wake. (project)",
            900,
        ),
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
    assert!(!capture.waited("still idle"));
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
        wait_for_within(
            "stale result",
            "/probe-choice changed. Select it again to run it.",
            3_000,
        ),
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

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn skills_show_their_origins_descriptions_and_hints() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    write(
        &probe.profile.join("skills/probe-user-skill/SKILL.md"),
        "---\ndescription: Probe user skill for discovery checks\n---\nAnswer with the word probe.\n",
    );
    write(
        &probe.profile.join("skills/hidden-user-skill/SKILL.md"),
        "---\nuser-invocable: false\n---\nAnswer with the word hidden.\n",
    );
    write(
        &workspace.join(".ryuzi/skills/probe-project-skill/SKILL.md"),
        "---\ndescription: Probe project skill for discovery checks\nargument-hint: \"[topic]\"\n---\nAnswer with the word project.\n",
    );
    write(
        &workspace.join(".ryuzi/skills/nodesc-skill/SKILL.md"),
        "First body line of the skill without a description.\n\nMore text.\n",
    );
    let capture = probe.launch(
        &workspace,
        (120, 40),
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("find both origins", "/probe-"),
            wait_for("user row", "Probe user skill for discovery checks (user)"),
            wait_for(
                "project row",
                "Probe project skill for discovery checks (project)",
            ),
            text("filter project skill", "p"),
            keys("complete project skill", &["Tab"]),
            wait_for("argument hint", "❯ /probe-project-skill  [topic]"),
            keys("clear", &["Ctrl+C"]),
            // A Ctrl+C that clears a draft starts the exit window, EXIT_WINDOW, 800 ms
            // (apps/cli/src/adapters/input/tui/composer/types.rs): the next clear waits it out, so
            // that it does not exit.
            sleep("exit window over", 800),
            text("find nodesc", "/nodesc"),
            wait_for(
                "from body",
                "First body line of the skill without a description. (project)",
            ),
            keys("clear", &["Ctrl+C"]),
            text("find hidden", "/hidden"),
            wait_for("hidden", "No commands match \"/hidden\""),
            keys("exit", &["Ctrl+C", "Ctrl+C"]),
            wait_exit("exited"),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    assert_drawn_cursor(
        capture.screen("argument hint"),
        37,
        23,
        "Tab-completed project skill",
    );
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn reload_reports_removal_and_excludes_user_only_skills_from_the_total() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(r#"{"model":"claude-opus-5-5"}"#);
    let deep = workspace.join(".ryuzi/commands/deep/child/grandchild/probe-remove.md");
    write(&deep, "An available command.\n");
    let skill = workspace.join(".ryuzi/skills/probe-user-only/SKILL.md");
    write(
        &skill,
        "---\ndisable-model-invocation: true\n---\nUser-only skill: $1.\n",
    );
    let url = changes(vec![Box::new(move || fs::remove_file(deep).unwrap())]);
    let mock = MockProvider::start(&probe.dir("mock"), "User-only skill answered.");
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("reload", "/reload-skills"),
            keys("run reload", &["Enter"]),
            wait_for(
                "available",
                "Reloaded skills: 1 skill available (none added or removed).",
            ),
            post("remove below the watch depth", &url),
            text("reload", "/reload-skills"),
            keys("run reload", &["Enter"]),
            wait_for(
                "removed",
                "Reloaded skills: 0 skills available (1 removed).",
            ),
            text("invoke the user-only skill", "/probe-user-only alpha beta"),
            keys("send", &["Enter"]),
            wait_for("reply", "User-only skill answered."),
            keys("exit", &["Ctrl+C", "Ctrl+C"]),
            wait_exit("exited"),
        ],
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    let requests = mock.finish();
    assert_eq!(requests.len(), 1);
    let body = Json::parse(requests[0]["bodyUtf8"].str());
    let base = skill.parent().unwrap().to_string_lossy().replace('/', "\\");
    assert_eq!(
        body["messages"][0]["content"][2]["text"].str(),
        format!("Base directory for this skill: {base}\n\nUser-only skill: beta.\n")
    );

    let capture = probe.launch_with(
        &["--disable-slash-commands"],
        &workspace,
        (120, 40),
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("invoke the disabled skill", "/probe-user-only alpha beta"),
            keys("submit", &["Enter"]),
            wait_for("unknown", "Unknown command: /probe-user-only"),
            keys("exit", &["Ctrl+C", "Ctrl+C"]),
            wait_exit("exited"),
        ],
        &[],
    );
    assert_eq!(capture.exit_code(), 0);
    probe.assert_no_provider_request();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn sk_tty_call() {
    use common::shell::{row, tree};
    use serde_json::{json, Value};

    let fixture = common::fixture("extensions/skill-tool-and-slash-120x40.json");
    let fixture: Value = serde_json::from_str(&fixture.to_text()).unwrap();
    let case = &fixture["launches"][1];
    assert_eq!(case["name"], "sk-tty-call");
    let rows = &case["steps"][0]["rows"];
    let expect = &case["expect"];
    let mut pair = expect["secondRequestNewMessages"].clone();
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    for (path, body) in fixture["contributions"].as_object().unwrap() {
        write(
            &workspace.join(path.replace(".claude/", ".ryuzi/")),
            body.as_str().unwrap(),
        );
    }
    let body = &mut pair[1]["content"][1]["text"];
    *body = json!(body
        .as_str()
        .unwrap()
        .replace("{ws}", &workspace.to_string_lossy())
        .replace(".claude", ".ryuzi"));
    let call = &pair[0]["content"][0];
    let events = probe.dir("harness").join("call.sse");
    let done = probe.dir("harness").join("done.sse");
    fs::write(
        &events,
        tool_use_script(
            "msg_skill",
            call["id"].as_str().unwrap(),
            call["name"].as_str().unwrap(),
            &call["input"].to_string(),
        ),
    )
    .unwrap();
    fs::write(
        &done,
        common::mock::text_script("msg_done", "TTY-CALL-DONE"),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--queue-events",
            events.to_str().unwrap(),
            "--queue-events",
            done.to_str().unwrap(),
        ],
    );
    let args = fixture["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap())
        .collect::<Vec<_>>();
    let prompt = rows["6"].as_str().unwrap().strip_prefix("❯ ").unwrap();
    let capture = probe.launch_with(
        &args,
        &workspace,
        (120, 40),
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("prompt", prompt),
            keys("submit", &["Enter"]),
            wait_for("reply", "TTY-CALL-DONE"),
            sleep("after-call", 1500),
            keys("exit", &["Ctrl+C", "Ctrl+C"]),
            wait_exit("exited"),
        ],
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    assert!(capture.waited("reply"));
    let screen = capture.screen("after-call");
    for index in [6, 8, 9, 11] {
        assert_eq!(row(screen, index), rows[index.to_string()]);
    }
    assert!(!screen.to_text().contains("PROBE_SKILL_BODY"));

    let requests = mock.finish();
    assert_eq!(requests.len(), 2);
    let first: Value = serde_json::from_str(requests[0]["bodyUtf8"].str()).unwrap();
    assert_eq!(first["messages"][0]["content"][1]["text"], prompt);
    assert!(!first.to_string().contains("PROBE_SKILL_BODY"));
    let environment = &first["messages"][1]["content"][0]["text"];
    for marker in expect["prose"]["markers"].as_array().unwrap() {
        assert!(environment
            .as_str()
            .unwrap()
            .contains(marker.as_str().unwrap()));
    }
    let second: Value = serde_json::from_str(requests[1]["bodyUtf8"].str()).unwrap();
    assert_eq!(&second["messages"][1]["content"], environment);
    let mut sent = second["messages"].as_array().unwrap()[2..].to_vec();
    for block in sent[1]["content"].as_array_mut().unwrap() {
        block.as_object_mut().unwrap().remove("cache_control");
    }
    assert_eq!(json!(sent), pair);

    let root = probe.profile.join("projects");
    let path = tree(&root)
        .into_iter()
        .find(|p| p.ends_with(".jsonl"))
        .unwrap();
    let records: Vec<Value> = fs::read_to_string(root.join(path))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let assistant = records
        .iter()
        .position(|r| r["message"]["content"][0]["id"] == call["id"])
        .unwrap();
    let result = &records[assistant + 1];
    let companion = &records[assistant + 2];
    let expected = &expect["journalUserRecords"][0];
    for (record, keys) in [
        (result, &expected["keys"]),
        (companion, &expect["journalBodyKeys"]),
    ] {
        for key in keys.as_str().unwrap().split(", ") {
            // Same journal envelope as print. Only prompt records carry promptId.
            if matches!(
                key,
                "isSidechain" | "promptId" | "session_id" | "userType" | "gitBranch"
            ) {
                continue;
            }
            assert!(record.get(key).is_some(), "missing {key} in {record}");
        }
    }
    assert_eq!(
        result["sourceToolAssistantUUID"],
        records[assistant]["uuid"]
    );
    assert_eq!(result["toolUseResult"], expected["toolUseResult"]);
    assert_eq!(result["permissionDecision"], expected["permissionDecision"]);
    assert_eq!(result["toolResultScreened"], false);
    let mut saved = pair[1]["content"][0].clone();
    saved["outcome"] = json!("ran");
    assert_eq!(result["message"]["content"], json!([saved]));
    assert_eq!(companion["parentUuid"], result["uuid"]);
    assert_eq!(companion["sourceToolUseID"], call["id"]);
    assert_eq!(companion["isMeta"], true);
    assert_eq!(companion["turnCompanion"], true);
    assert_eq!(
        companion["message"]["content"],
        json!([pair[1]["content"][1]])
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn allowed_tools_front_matter_preserves_the_shells_permission_prompt() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(r#"{"model":"claude-opus-5-5"}"#);
    let skill = workspace.join(".ryuzi/skills/probe-no-grant/SKILL.md");
    write(
        &skill,
        "---\nallowed-tools: Bash\n---\nCreate a marker directory.\n",
    );
    let events = probe.dir("harness").join("events.sse");
    fs::write(
        &events,
        tool_use_script(
            "msg_p29",
            "toolu_p29",
            "Bash",
            r#"{"command":"mkdir marker","description":"Create a marker directory"}"#,
        ),
    )
    .unwrap();
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &["--queue-events", events.to_str().unwrap()],
    );
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &[
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("invoke the skill", "/probe-no-grant alpha beta"),
            keys("submit", &["Enter"]),
            wait_for("permission", "Do you want to proceed?"),
            keys("refuse the action", &["Esc"]),
            keys("exit", &["Ctrl+C", "Ctrl+C"]),
            wait_exit("exited"),
        ],
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    assert!(!workspace.join("marker").exists());
    let requests = mock.finish();
    assert_eq!(requests.len(), 1);
    let body = Json::parse(requests[0]["bodyUtf8"].str());
    assert_eq!(
        body["messages"][0]["content"][1]["text"].str(),
        "<command-message>probe-no-grant</command-message>\n<command-name>/probe-no-grant</command-name>\n<command-args>alpha beta</command-args>\n"
    );
    let base = skill.parent().unwrap().to_string_lossy().replace('/', "\\");
    assert_eq!(
        body["messages"][0]["content"][2]["text"].str(),
        format!("Base directory for this skill: {base}\n\nCreate a marker directory.\n\n\nARGUMENTS: alpha beta")
    );
}
