//! Profile keybindings at AS2 and AS4, from keybindings-file-120x40.json.
use super::*;
use common::shell::{wait_exit, wait_gone};
use std::fs;

fn fixture() -> Json {
    common::fixture("terminal/keybindings-file-120x40.json")
}

fn run(name: &str, actions: Vec<Step>) -> (Probe, Capture) {
    let (probe, ws, mock) = probe();
    let data = fixture();
    let case = &data["expected"][name];
    if let Some(Json::String(initial)) = case.get("initialFile") {
        fs::write(probe.profile.join("keybindings.json"), initial).unwrap();
    }
    let on_file = match name {
        "live" => {
            fs::write(
                probe.home.join("demo.json"),
                data["expected"]["demo"]["initialFile"].str(),
            )
            .unwrap();
            "copy /y \"%~dp0demo.json\" \"%~1\" >nul"
        }
        "deletion" => "del \"%~1\"",
        _ => ">>\"%~1\" echo  EDITED_PI",
    };
    let editor = probe.home.join("editor.cmd");
    fs::write(&editor,format!("@echo off\r\n>>\"%~dp0edit.log\" echo %~1\r\nif /i \"%~nx1\"==\"keybindings.json\" (\r\n {on_file}\r\n) else (\r\n >>\"%~1\" echo  EDITED_PI\r\n)\r\nexit /b 0\r\n")).unwrap();
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(actions);
    if name.starts_with("ctrl") || name == "reserved" {
        steps.extend([
            keys("clear", &["Ctrl+U"]),
            text("quit", "/exit"),
            keys("submit", &["Enter"]),
            wait_exit("exit"),
        ]);
    } else {
        steps.extend(exit_by_ctrl_c_twice());
    }
    let capture = probe.launch_with(
        &["--model", MODEL],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("VISUAL", editor.display().to_string()),
        ],
    );
    assert_eq!(capture.exit_code(), 0, "{name}");
    assert!(mock.finish().is_empty(), "{name}: no request");
    let log = fs::read_to_string(probe.home.join("edit.log")).unwrap_or_default();
    assert_eq!(
        log.lines().count(),
        case["editorLog"].array().len(),
        "{name}: {log}"
    );
    for path in log.lines() {
        let path = std::path::Path::new(path);
        if path.ends_with("keybindings.json") {
            assert_eq!(path, probe.profile.join("keybindings.json"));
        } else {
            assert_eq!(path.parent().unwrap(), probe.temp.join("ryuzi"));
        }
    }
    (probe, capture)
}

fn open() -> Vec<Step> {
    vec![
        text("command", "/keybindings"),
        keys("enter", &["Enter"]),
        wait_for("created", "Opened in your editor."),
    ]
}

#[test]
#[ignore = "pseudo-console lane"]
fn creates_then_reopens_the_profile_file() {
    let mut steps = open();
    steps.extend([
        text("again", "/keybindings"),
        keys("reopen", &["Enter"]),
        wait_for("opened", "keybindings.json in your editor."),
    ]);
    let (probe, cap) = run("create", steps);
    let path = probe.profile.join("keybindings.json");
    let data = fixture();
    for (label, step, rows) in [("created", 0, vec![7, 8, 9]), ("opened", 1, vec![11, 12])] {
        for at in rows {
            let want = data["expected"]["create"]["steps"][step]["rows"][at.to_string().as_str()]
                .str()
                .replace(r"<run>\profile", &probe.profile.display().to_string());
            // Interactive debug output (row 5 of the recording) awaits F01 R45.
            assert_eq!(shown(cap.screen(label), at - 1), want);
        }
    }
    let history = probe.history();
    assert_eq!(
        history
            .iter()
            .map(|entry| entry["display"].str())
            .collect::<Vec<_>>(),
        ["/keybindings"]
    );
    let contents = fs::read_to_string(path).unwrap();
    let template = contents
        .strip_suffix(" EDITED_PI\r\n EDITED_PI\r\n")
        .unwrap();
    assert!(template.starts_with("{\n  \"bindings\": [\n"));
    assert!(template.ends_with("}\n"));
    assert_eq!(Json::parse(template)["bindings"].array().len(), 27);
}

fn check_draft(name: &str, steps: Vec<Step>) {
    let (_, cap) = run(name, steps);
    let data = fixture();
    let want = data["expected"][name]["steps"].array().last().unwrap()["rows"]["37"].str();
    assert_eq!(shown(cap.screen("after"), 37), want, "{name}");
}

fn demo(name: &str, mut steps: Vec<Step>) {
    steps.extend([
        text("draft", "probe"),
        keys("rebound", &["Ctrl+E"]),
        wait_for("edited", "EDITED_PI"),
        keys("unbound", &["Ctrl+G"]),
        wait_for("after", "EDITED_PI"),
    ]);
    check_draft(name, steps);
}

#[test]
#[ignore = "pseudo-console lane"]
fn rebind_and_unbind_on_load() {
    demo("demo", vec![]);
}

#[test]
#[ignore = "pseudo-console lane"]
fn rebind_and_unbind_after_edit() {
    demo("live", open());
}

#[test]
#[ignore = "pseudo-console lane"]
fn deletion_restores_the_editor() {
    let (probe, cap) = run(
        "deletion",
        vec![
            text("command", "/keybindings"),
            keys("enter", &["Enter"]),
            wait_for("opened", "keybindings.json in your editor."),
            text("draft", "probe"),
            keys("editor", &["Ctrl+G"]),
            wait_for("after", "EDITED_PI"),
        ],
    );
    assert_eq!(shown(cap.screen("after"), 37), "❯ probe EDITED_PI");
    assert!(!probe.profile.join("keybindings.json").exists());
}

#[test]
#[ignore = "pseudo-console lane"]
fn null_disables_stash() {
    check_draft(
        "stash",
        vec![
            text("draft", "probe"),
            keys("stash", &["Ctrl+S"]),
            wait_for("after", "probe"),
        ],
    );
}

#[test]
#[ignore = "pseudo-console lane"]
fn file_chord_expires() {
    check_draft(
        "chord",
        vec![
            text("draft", "probe"),
            keys("within", &["Ctrl+K", "Ctrl+E"]),
            wait_for("edited", "EDITED_PI"),
            keys("prefix", &["Ctrl+K"]),
            sleep("expired", 3500),
            wait_for("notice", "ctrl+k cancelled"),
            keys("late", &["Ctrl+E"]),
            wait_for("after", "EDITED_PI"),
        ],
    );
}

fn twice(name: &str, key: &str) {
    let mut steps = vec![];
    if name == "reserved" {
        steps.push(text("draft", "probe"));
    }
    if name.ends_with("Pair") {
        steps.extend([
            raw(
                "pair",
                if key == "Ctrl+C" {
                    "\x03\x03"
                } else {
                    "\x04\x04"
                },
            ),
            wait_for("first", "EDITED_PI"),
            keys("erase", &["Ctrl+U"]),
            wait_gone("after", "EDITED_PI"),
        ]);
    } else {
        steps.extend([
            keys("one", &[key]),
            wait_for("first", "EDITED_PI"),
            keys("two", &[key]),
            wait_for("after", "EDITED_PI EDITED_PI"),
        ]);
    }
    let (_, cap) = run(name, steps);
    let data = fixture();
    let steps = data["expected"][name]["steps"].array();
    if name != "reserved" {
        assert_eq!(shown(cap.screen("first"), 37), steps[0]["rows"]["37"].str());
    }
    assert_eq!(
        shown(cap.screen("after"), 37),
        steps.last().unwrap()["rows"]["37"].str()
    );
}

#[test]
#[ignore = "pseudo-console lane"]
fn ctrl_c_override() {
    twice("ctrlC", "Ctrl+C");
}
#[test]
#[ignore = "pseudo-console lane"]
fn ctrl_c_pair() {
    twice("ctrlCPair", "Ctrl+C");
}
#[test]
#[ignore = "pseudo-console lane"]
fn ctrl_c_in_chat() {
    twice("reserved", "Ctrl+C");
}
#[test]
#[ignore = "pseudo-console lane"]
fn ctrl_d_override() {
    twice("ctrlD", "Ctrl+D");
}
#[test]
#[ignore = "pseudo-console lane"]
fn ctrl_d_pair() {
    twice("ctrlDPair", "Ctrl+D");
}

#[test]
#[ignore = "pseudo-console lane"]
fn unchanged_exit_keys() {
    for key in ["Ctrl+C", "Ctrl+D"] {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        fs::write(
            probe.profile.join("keybindings.json"),
            fixture()["expected"]["demo"]["initialFile"].str(),
        )
        .unwrap();
        let cap = probe.launch(
            &ws,
            (120, 40),
            &[
                wait_for("composer", PRODUCT),
                raw(
                    "exit-pair",
                    if key == "Ctrl+C" {
                        "\x03\x03"
                    } else {
                        "\x04\x04"
                    },
                ),
                wait_exit("exit"),
            ],
        );
        assert_eq!(cap.exit_code(), 0);
    }
}

#[test]
#[ignore = "pseudo-console lane"]
fn invalid_entries_do_not_print_diagnostics() {
    for name in [
        "noarray",
        "wrong",
        "nonblock",
        "noctx",
        "nokeys",
        "context",
        "type",
        "action",
        "command",
        "empty",
        "duplicate",
        "repeated",
        "marker",
        "syntax",
    ] {
        let mut steps = vec![text("draft", "probe"), wait_for("typed", "probe")];
        if matches!(name, "marker" | "syntax") {
            steps.extend([keys("edit", &["Ctrl+G"]), wait_for("after", "EDITED_PI")]);
        }
        let (_, cap) = run(name, steps);
        if matches!(name, "marker" | "syntax") {
            assert_eq!(shown(cap.screen("after"), 37), "❯ probe EDITED_PI");
        }
        for at in 5..35 {
            assert_eq!(shown(cap.screen("typed"), at), "", "{name}: row {at}");
        }
        assert_eq!(
            shown(cap.screen("typed"), 35),
            fixture()["expected"][name]["steps"][1]["rows"]["35"].str(),
            "{name}"
        );
        assert_eq!(shown(cap.screen("typed"), 37), "❯ probe");
    }
}
