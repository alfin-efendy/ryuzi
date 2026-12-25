//! A `--plugin-dir` plugin's commands and skills in the command menu on a Windows pseudo console
//! (seam S2), driven through `tools/conpty-capture` and checked against
//! fixtures/extensions/plugin-dir-120x40.json after Ryuzi's identity substitutions (ADR 0046:
//! `.ryuzi-plugin/` for `.claude-plugin/`); and the questions of `plugin prune` and
//! `plugin install` at a terminal (plugin-prune-question-120x40.json,
//! plugin-install-question-120x40.json and plugin-install-question-keys-120x40.json).
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::thread;

use common::json::Json;
use common::shell::{
    assert_rows, keys, keys_apart, post, quick, sleep, text, wait_exit, wait_for, Probe, Step,
    PRODUCT, VERSION,
};

fn composer() -> Step {
    wait_for("composer", &format!("{PRODUCT} v{VERSION}"))
}

/// A menu entry's row: the marker, the label padded to `column`, the description.
fn entry(selected: bool, label: &str, description: &str, column: usize) -> String {
    let marker = if selected { "  ❯ " } else { "    " };
    let pad = column - 4 - label.chars().count();
    format!("{marker}{label}{}{description}", " ".repeat(pad))
}

/// Writes the plugin of plugin-dir-print.json's `contributions` into `dir`, under Ryuzi's names.
fn write_plugin(dir: &Path, invalid: bool) {
    let fixture = common::fixture("extensions/plugin-dir-print.json");
    let Json::Object(files) = &fixture["contributions"]["valid"] else {
        panic!("no valid contributions")
    };
    for (name, content) in files {
        let relative = name
            .strip_prefix("c10-plugin/")
            .unwrap()
            .replace(".claude-plugin", ".ryuzi-plugin");
        let content = match relative.as_str() {
            "hooks/c10-hook.sh" => "#!/bin/sh\n".to_owned(),
            ".ryuzi-plugin/plugin.json" if invalid => fixture["contributions"]["invalidManifest"]
                ["c10-plugin/.claude-plugin/plugin.json"]
                .str()
                .to_owned(),
            _ => content
                .str()
                .replace("CLAUDE_PLUGIN_ROOT", "RYUZI_PLUGIN_ROOT"),
        };
        let path = dir.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
}

/// The rows a launch's step shows, from the fixture, for the menu rows only: the composer, its
/// footer and the timed row 35 under a panel are Ryuzi's own (ADR 0025's footer).
fn menu_rows(step: &Json, rows: &[usize]) -> Vec<(usize, String)> {
    rows.iter()
        .map(|row| {
            (
                *row,
                step["rows"][row.to_string().as_str()].str().to_owned(),
            )
        })
        .collect()
}

/// fixtures/extensions/plugin-dir-120x40.json (evidence 9375433b-0a6a-4064-828c-7fec6197e08a,
/// re-measured in ed9ad429-e7b5-4c3a-80ab-1296b7811a1e), the menu steps of both launches: the
/// plugin's command and skill under '/c10', described '(c10-plugin) …', the skill's long label
/// cut from the left; Down moves to the skill; '/' still opens on the built-ins, at the column the
/// plugin's longest name sets. With an invalid manifest nothing of the plugin is listed.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn plugin_dir_commands_and_skills_in_the_menu() {
    let fixture = common::fixture("extensions/plugin-dir-120x40.json");
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    write_plugin(&workspace.join("c10-plugin"), false);
    let steps = [
        composer(),
        text("c10", "/c10"),
        keys("down", &["Down"]),
        keys("esc", &["Esc"]),
        keys("cleared", &["Backspace"; 4]),
        text("slash", "/"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let args = ["--plugin-dir", "./c10-plugin"];
    let capture = probe.launch_with(&args, &workspace, (120, 40), &steps, &[]);
    let valid = &fixture["launches"][0]["steps"];
    assert_rows(
        capture.screen("c10"),
        &menu_rows(&valid[0], &[34, 35]),
        "/c10",
    );
    assert_rows(
        capture.screen("down"),
        &menu_rows(&valid[1], &[34, 35]),
        "down",
    );
    assert_rows(
        capture.screen("slash"),
        &menu_rows(&valid[3], &[31, 32, 33, 34, 35]),
        "/",
    );
    assert_eq!(capture.exit_code(), 0);

    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    write_plugin(&workspace.join("c10-plugin"), true);
    let steps = [
        composer(),
        text("slash", "/"),
        keys("cleared", &["Backspace"]),
        text("c10", "/c10"),
        keys("exit", &["Ctrl+C", "Ctrl+C"]),
        wait_exit("exited"),
    ];
    let capture = probe.launch_with(&args, &workspace, (120, 40), &steps, &[]);
    let invalid = &fixture["launches"][1]["steps"];
    // Ryuzi's own longest built-in name sets the column (23), not the comparator's 25-cell one.
    assert_rows(
        capture.screen("slash"),
        &[(31, entry(true, "/add-dir", "Add a working directory", 23))],
        "/ after an invalid manifest",
    );
    assert_rows(
        capture.screen("c10"),
        &menu_rows(&invalid[1], &[35]),
        "/c10 after an invalid manifest",
    );
    assert_eq!(capture.exit_code(), 0);
}

/// Seeds the case `name` of the print recording `of` into the probe: the marketplace and the
/// case's files, with this run's folders and Ryuzi's names.
fn seed_removal(probe: &Probe, workspace: &Path, of: &str, name: &str) {
    let recorded = common::fixture(&format!("extensions/{of}.json"));
    let mut cases = recorded["cases"].array().iter();
    let case = cases.find(|case| case["name"].str() == name).unwrap();
    let profile = probe.global_state_path().parent().unwrap().to_path_buf();
    let folder = |path: &Path| path.to_string_lossy().replace('\\', "\\\\");
    for files in [&recorded["contributions"]["market"], &case["seed"]] {
        let Json::Object(files) = files else {
            panic!("no files in {name}")
        };
        for (path, text) in files {
            let path = path
                .replace(".claude-plugin", ".ryuzi-plugin")
                .replace(".claude/", ".ryuzi/");
            let file = match path.split_once('/').unwrap() {
                ("ws", rest) => workspace.join(rest),
                (_, rest) => profile.join(rest),
            };
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            let text = text
                .str()
                .replace("{ws}", &folder(workspace))
                .replace("{profile}", &folder(&profile))
                .replace("{/}", "\\\\");
            fs::write(file, text).unwrap();
        }
    }
}

/// fixtures/extensions/plugin-prune-question-120x40.json: at a terminal a prune without `--yes`
/// lists the unused plugins and asks; `y` and `yes`, in any case, remove them and any other answer
/// nothing. `plugin uninstall --prune` asks the same after its own line, which starts there with
/// "Uninstalled".
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_prune_asks_at_a_terminal() {
    let fixture = common::fixture("extensions/plugin-prune-question-120x40.json");
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        match name {
            "t-uninstall" => {
                seed_removal(&probe, &workspace, "plugin-uninstall-print", "u-main-prune")
            }
            _ => seed_removal(&probe, &workspace, "plugin-prune-print", "p-refused"),
        }
        let mut steps = vec![wait_for("asked", "Remove? [y/N]")];
        steps.extend(match case["answer"].str() {
            "Enter" => vec![keys("answer", &["Enter"])],
            "Ctrl+C" => vec![keys("answer", &["Ctrl+C"])],
            typed => vec![
                text("typed", typed.strip_suffix(", Enter").unwrap()),
                keys("answer", &["Enter"]),
            ],
        });
        steps.push(wait_exit("after"));
        let args = case["args"].strings();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let capture = probe.launch_with(&args, &workspace, (120, 40), &steps, &[]);
        for step in ["asked", "after"] {
            let shown = capture.screen(step)["rows"].strings();
            let shown = shown.iter().map(|row| row.trim_end());
            let shown: Vec<&str> = shown.filter(|row| !row.is_empty()).collect();
            assert_eq!(shown, case[step].strings(), "{name}: {step}");
        }
        assert_eq!(capture.exit_code(), case["exitCode"].integer(), "{name}");
        let records = probe.dir("profile").join("plugins/installed_plugins.json");
        let records = Json::parse(&fs::read_to_string(records).unwrap());
        let Json::Object(installed) = &records["plugins"] else {
            panic!("no records after {name}")
        };
        let mut installed: Vec<&str> = installed.iter().map(|(key, _)| key.as_str()).collect();
        installed.sort_unstable();
        assert_eq!(installed, case["installedAfter"].strings(), "{name}");
    }
}

const QUESTION: &str = "Run this command now? [y/N]";

/// The steps that type the recorded `keys`: a letter and Enter, Enter alone, or Ctrl+C.
fn typed(label: &str, recorded: &str) -> Vec<Step> {
    match recorded.strip_suffix(", Enter") {
        Some(letter) => vec![
            text(&format!("{label}-letter"), letter),
            keys(label, &["Enter"]),
        ],
        None => vec![keys(label, &[recorded])],
    }
}

/// Runs the recorded `plugin install` of an entry that names a command, with `steps` until it ends,
/// and compares its screens, its exit status and what is installed then with `case`.
fn assert_asked(case: &Json, mut steps: Vec<Step>) {
    let recorded = common::fixture("extensions/plugin-install-options-print.json");
    let mut cases = recorded["cases"].array().iter();
    let seeded = cases.find(|case| case["name"].str() == "command-piped");
    let Json::Object(seed) = &seeded.unwrap()["expect"]["files"] else {
        panic!("no files")
    };
    let name = case["name"].str();
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let profile = probe.global_state_path().parent().unwrap().to_path_buf();
    for (path, text) in seed {
        let path = path.replace(".claude-plugin", ".ryuzi-plugin");
        let file = match path.split_once('/').unwrap() {
            ("ws", rest) => workspace.join(rest),
            ("profile", rest) => profile.join(rest),
            _ => probe.dir("home").join(&path),
        };
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let folder = workspace.to_string_lossy().replace('\\', "\\\\");
        let text = text.str().replace("{ws}", &folder);
        fs::write(file, text.replace("{isoTime}", "2026-01-01T00:00:00.000Z")).unwrap();
    }
    steps.push(wait_exit("after"));
    let args = case["args"].strings();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let session = case.get("env").and_then(|env| env.get("CLAUDECODE"));
    let extra: Vec<_> = session
        .map(|session| ("RYUZI", session.str().to_owned()))
        .into_iter()
        .collect();
    let capture = probe.launch_with(&args, &workspace, (120, 40), &steps, &extra);
    for step in ["asked", "after"] {
        let Some(expected) = case.get(step) else {
            continue;
        };
        let shown = capture.screen(step)["rows"].strings();
        let shown = shown.iter().map(|row| row.trim());
        let shown: Vec<&str> = shown.filter(|row| !row.is_empty()).collect();
        let expected = expected.strings();
        let expected: Vec<&str> = expected.iter().map(|row| row.trim()).collect();
        assert_eq!(shown, expected, "{name}: {step}");
    }
    assert_eq!(capture.exit_code(), case["exitCode"].integer(), "{name}");
    let records = profile.join("plugins/installed_plugins.json");
    let installed: Vec<String> = match fs::read_to_string(records) {
        Ok(text) => match &Json::parse(&text)["plugins"] {
            Json::Object(installed) => installed.iter().map(|(key, _)| key.clone()).collect(),
            other => panic!("no records after {name}: {other:?}"),
        },
        Err(_) => Vec::new(),
    };
    assert_eq!(installed, case["installedAfter"].strings(), "{name}");
}

/// fixtures/extensions/plugin-install-question-120x40.json: at a terminal the command of an entry
/// is shown and asked about; only a yes runs it, `--yes` asks nothing, and a hash that names another
/// command asks all the same.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_entrys_command_is_asked_about_at_a_terminal() {
    let fixture = common::fixture("extensions/plugin-install-question-120x40.json");
    for case in fixture["cases"].array() {
        let mut steps = Vec::new();
        if let Some(answer) = case.get("answer") {
            steps.push(wait_for("asked", QUESTION));
            // An answer has to come later than a quarter of a second after the question.
            steps.push(sleep("read", 400));
            steps.extend(typed("answer", answer.str()));
        }
        assert_asked(case, steps);
    }
}

/// fixtures/extensions/plugin-install-question-keys-120x40.json: a yes that was typed before the
/// question or right after it runs nothing, and inside a session `--yes` asks all the same.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn keys_typed_ahead_do_not_accept_an_entrys_command() {
    let fixture = common::fixture("extensions/plugin-install-question-keys-120x40.json");
    for case in fixture["cases"].array() {
        let once = |label: &str, member: &str| {
            let typed = case
                .get(member)
                .map(|typed| typed.str().replace(", Enter", "\r"));
            typed.map(|typed| quick(text(label, &typed)))
        };
        let mut steps: Vec<Step> = once("ahead", "ahead").into_iter().collect();
        if case["name"].str() == "t-ahead-twice" {
            steps.push(sleep("gap", 150));
            steps.extend(once("ahead-again", "ahead"));
        }
        if let Some(step) = once("quick", "quick") {
            steps.extend([quick(wait_for("question", QUESTION)), step]);
            steps.push(wait_for("asked", "too quickly"));
        } else if case.get("quickAgainAndAgain").is_some() {
            let again: Vec<&str> = ["y", "Enter"].into_iter().cycle().take(160).collect();
            steps.push(quick(wait_for("question", QUESTION)));
            steps.push(keys_apart("again", &again, 30));
        } else {
            steps.push(wait_for("asked", QUESTION));
        }
        if let Some(answer) = case.get("answer") {
            steps.push(sleep("read", 400));
            steps.extend(typed("answer", answer.str()));
        }
        assert_asked(case, steps);
    }
}

/// Ctrl+C while `plugin marketplace add` waits for a silent server ends it and its git, and
/// leaves neither a half checkout nor a record.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_c_ends_a_clone_and_leaves_nothing() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    // The harness asks for /asked and gets its answer once git waits for one too.
    let server = thread::spawn(move || {
        let (mut harness, mut git): (Option<TcpStream>, Option<TcpStream>) = (None, None);
        while harness.is_none() || git.is_none() {
            let mut reader = BufReader::new(listener.accept().unwrap().0);
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            let which = match first.contains("/asked") {
                true => &mut harness,
                false => &mut git,
            };
            *which = Some(reader.into_inner());
        }
        let answer = b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n";
        harness.unwrap().write_all(answer).unwrap();
        // Until git's side of the connection is gone.
        let _ = git.unwrap().read_to_end(&mut Vec::new());
    });
    let probe = Probe::new();
    let workspace = probe.dir("workspace");
    probe.seed_profile(&[&workspace]);
    let path = env::var("PATH").unwrap();
    let args = [
        "plugin",
        "marketplace",
        "add",
        &format!("http://127.0.0.1:{port}/acme/tools.git"),
    ];
    let steps = [
        post("asked", &format!("http://127.0.0.1:{port}/asked")),
        keys("stop", &["Ctrl+C"]),
        wait_exit("after"),
    ];
    let extra = [("PATH", path), ("GIT_CONFIG_NOSYSTEM", "1".to_owned())];
    let capture = probe.launch_with(&args, &workspace, (120, 40), &steps, &extra);
    assert_eq!(capture.exit_code(), 130);
    server.join().unwrap();
    let plugins = probe.dir("profile").join("plugins");
    assert!(!plugins.join("known_marketplaces.json").exists());
    let markets = fs::read_dir(plugins.join("marketplaces")).unwrap();
    assert_eq!(markets.count(), 0);
}
