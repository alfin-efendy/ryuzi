//! The agent view turned off (ticket f12-background-and-delegated-work/21), at seam AS4 against
//! tests/fixtures/background/bg-disabled-piped.json and at AS2 against bg-disabled-120x40.json:
//! every entry point refuses with the recorded words under Ryuzi's names (ADR 0001, ADR 0003) and
//! leaves the profile as it was, and a shell has no `/background`. `--bg --settings` is not built.

use super::attach::{utf8, Bench};
use super::slash::exit_rows;
use super::*;
use common::shell::{self, keys, row, text, wait_exit, wait_for, wait_gone};

const DISABLED: &str = include_str!("../../../../tests/fixtures/background/bg-disabled-piped.json");
const TERMINAL: &str =
    include_str!("../../../../tests/fixtures/background/bg-disabled-120x40.json");
const LISTING: &str = include_str!("../../../../tests/fixtures/background/agents-list-piped.json");
/// The variable as Ryuzi names it (ADR 0001).
const VARIABLE: &str = "RYUZI_DISABLE_AGENT_VIEW";
const SETTING: &str = r#"{"disableAgentView": true}"#;
/// The Session id the recorded `--resume` and the recorded shell's `--session-id` name.
const SESSION: &str = "0c12c12c-1111-4222-8333-c12c12c00021";
const SIZE: (usize, usize) = (120, 40);

fn screen_rows(screen: &common::json::Json) -> String {
    (0..SIZE.1)
        .map(|index| row(screen, index))
        .collect::<Vec<_>>()
        .join("\n")
}

/// AC2 at AS2, `expected.agents` and `shell`: under the variable and under the setting `agents`
/// on a terminal says why and exits 1, and a shell lists no `/background`, takes `/background`,
/// `/bg` and `/stop` as unknown commands and starts no service; then a piped `agents` still asks
/// for a terminal and `agents --json` refuses. With the view on, the menu lists `/background`.
#[test]
fn a_disabled_view_refuses_agents_and_withdraws_background_from_the_shell() {
    let recorded_case = recorded(TERMINAL)["expected"].take();
    let piped = recorded(DISABLED)["expected"].take();
    for case in ["variable", "setting", "on"] {
        let bench = Bench::new(&["--reply", "HELLO-DONE"]);
        let _owned = Owned {
            profile: bench.term.profile.clone(),
            recorded: Vec::new(),
            readers: Vec::new(),
        };
        let mut extra = bench.extra();
        match case {
            "variable" => extra.push((VARIABLE, "1".to_owned())),
            "setting" => bench.term.write_settings(SETTING),
            _ => {}
        }
        let mut steps = vec![
            wait_for("composer", "? for shortcuts"),
            text("prompt-type", "Say hello."),
            keys("prompt-enter", &["Enter"]),
            wait_for("answered", "HELLO-DONE"),
            text("menu-type", "/b"),
            wait_for("menu", "/branch"),
            keys("menu-clear", &["Backspace", "Backspace"]),
        ];
        // The lines the recording enters that name a command of Ryuzi.
        let lines = [
            ("background", "/background", "Unknown command: /background"),
            ("bg", "/bg", "Unknown command: /bg"),
            (
                "prompted",
                "/bg Follow up.",
                "Args from unknown skill: Follow up.",
            ),
            ("stop", "/stop", "Unknown command: /stop"),
        ];
        if case != "on" {
            for (label, line, notice) in lines {
                steps.push(text(&format!("{label}-type"), line));
                steps.push(keys(&format!("{label}-enter"), &["Enter"]));
                steps.push(wait_for(label, notice));
            }
        }
        // exit-dialog-kinds-120x40.json: the question at exit offers the move with the view on.
        steps.extend([
            text("bang", "!"),
            text("command", "sleep 300"),
            keys("command-enter", &["Enter"]),
            wait_for("running", "Running… ("),
            keys("move", &["Ctrl+B"]),
            wait_for("moved", "1 shell · "),
            shell::keys_apart("ask", &["Ctrl+C", "Ctrl+C"], 100),
            wait_for("asked", "Stay"),
            keys("stay", &[if case == "on" { "3" } else { "2" }]),
            wait_gone("stayed", "Background work is running"),
            shell::keys_apart("again", &["Ctrl+C", "Ctrl+C"], 100),
            wait_for("asked-again", "Stay"),
            keys("exit", &["1"]),
            wait_exit("gone"),
        ]);
        let argv = ["--session-id", SESSION];
        let capture = bench
            .term
            .launch_with(&argv, &bench.workspace, SIZE, &steps, &extra);
        let menu = screen_rows(capture.screen("menu"));
        assert_eq!(menu.contains("/background"), case == "on", "{case}\n{menu}");
        let recorded = exit_rows(
            match case {
                "variable" => "view-off",
                "setting" => "view-off-setting",
                _ => "no-prompt",
            },
            "asked",
        );
        for (at, want) in recorded.iter().filter(|(at, _)| *at >= 29) {
            let want = match want.split_once(" · ") {
                Some(("  shell", _)) => "  shell · sleep 300",
                _ => want,
            };
            assert_eq!(row(capture.screen("asked"), *at), want, "{case}");
        }
        if case == "on" {
            continue;
        }
        let notices = recorded_case["shell"][case]["noticesAfterThem"].to_string();
        for (label, line, notice) in lines {
            assert!(notices.contains(notice), "{line}: {notices}");
            let screen = screen_rows(capture.screen(label));
            assert!(screen.contains(notice), "{case} {line}\n{screen}");
        }
        assert!(!bench.term.profile.join("daemon.lock").exists(), "{case}");
        assert!(!bench.term.profile.join("jobs").exists(), "{case}");
        assert_eq!(main_requests(&bench.mock).len(), 1, "{case}");

        let steps = [wait_exit("gone")];
        let capture = bench
            .term
            .launch_with(&["agents"], &bench.workspace, SIZE, &steps, &extra);
        let expected = &recorded_case["agents"][case];
        assert_eq!(capture.exit_code(), expected["exitCode"].as_i64().unwrap());
        let refusal = stream(&expected["rows"][0]);
        let screen = screen_rows(capture.screen("gone"));
        assert!(screen.lines().any(|row| row == refusal), "{case}\n{screen}");

        for recorded in piped[case]["runs"].as_array().unwrap() {
            let argv = words(&recorded["argv"]);
            if !matches!(argv[..], ["agents"] | ["agents", "--json"]) {
                continue;
            }
            let run = (bench.term).run_piped_with(&argv, &bench.workspace, &extra);
            assert_eq!(utf8(&run.stderr), stream(&recorded["stderrUtf8"]), "{case}");
            assert_eq!(run.status.code(), Some(1), "{case}");
            assert!(run.stdout.is_empty(), "{case}");
        }
        assert!(!bench.term.profile.join("daemon.lock").exists(), "{case}");
    }
}

/// Ticket 91's AC6: with the view off the footer offers no way to it, and Left on an empty
/// composer leaves nothing: the shell takes the next prompt and no service was started.
#[test]
fn left_does_nothing_with_the_view_off() {
    for case in ["variable", "setting"] {
        let bench = Bench::new(&["--reply", "HELLO-DONE"]);
        let _owned = Owned {
            profile: bench.term.profile.clone(),
            recorded: Vec::new(),
            readers: Vec::new(),
        };
        let mut extra = bench.extra();
        match case {
            "variable" => extra.push((VARIABLE, "1".to_owned())),
            _ => bench.term.write_settings(SETTING),
        }
        let mut steps = vec![
            wait_for("composer", "? for shortcuts"),
            keys("left-1", &["Left"]),
            text("prompt-type", "Say hello."),
            keys("prompt-enter", &["Enter"]),
            wait_for("answered", "HELLO-DONE"),
            keys("left-2", &["Left"]),
            text("draft", "Still here."),
            wait_for("drafted", "Still here."),
            keys("clear", &["Esc", "Esc"]),
        ];
        steps.extend(shell::exit_by_ctrl_c_twice());
        let capture = bench
            .term
            .launch_with(&[], &bench.workspace, SIZE, &steps, &extra);
        assert_eq!(capture.exit_code(), 0, "{case}");
        for screen in capture.screens() {
            let rows = screen_rows(screen);
            for offered in ["for agents", "enter to return", "to the background"] {
                assert!(!rows.contains(offered), "{case}: {offered}\n{rows}");
            }
        }
        assert!(!bench.term.profile.join("daemon.lock").exists(), "{case}");
        assert!(!bench.term.profile.join("jobs").exists(), "{case}");
        assert_eq!(main_requests(&bench.mock).len(), 1, "{case}");
    }
}

fn disabled() -> Value {
    recorded(DISABLED)["expected"].take()
}

/// A recorded stream with Ryuzi's names.
fn stream(text: &Value) -> String {
    ryuzi(text).replace("CLAUDE_CODE_", "RYUZI_")
}

/// Runs `args` with `variables`: the run.
fn client(probe: &Probe, mock: &MockProvider, variables: &[(&str, &str)], args: &[&str]) -> Run {
    let mut command = probe.command(&probe.workspace, args, mock);
    command.envs(variables.iter().copied());
    run(command)
}

/// Replays the recorded `runs` Ryuzi has, with `variables` set: each gives the recorded status and
/// streams, and none of them writes to the profile.
fn replay(probe: &Probe, mock: &MockProvider, variables: &[(&str, &str)], runs: &Value) {
    let before = probe.entries();
    let mut replayed = 0;
    for recorded in runs.as_array().unwrap() {
        let argv: Vec<&str> = (words(&recorded["argv"]).into_iter())
            .map(|word| if word == "{sid}" { SESSION } else { word })
            .collect();
        let missing = argv.starts_with(&["--bg", "--settings"]);
        if missing {
            continue;
        }
        let run = client(probe, mock, variables, &argv);
        let expected = (
            recorded["exitCode"].as_i64().unwrap(),
            stream(&recorded["stdoutUtf8"]),
            stream(&recorded["stderrUtf8"]),
        );
        let given = (
            i64::from(run.status.code().unwrap()),
            run.stdout,
            run.stderr,
        );
        assert_eq!(given, expected, "{argv:?} with {variables:?}");
        replayed += 1;
    }
    assert!(replayed > 0, "nothing was replayed");
    assert_eq!(probe.entries(), before, "a refusal left something behind");
}

fn settings(folder: &Path, name: &str, text: &str) {
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join(name), text).unwrap();
}

/// AC1, `expected.variable`, `setting` and `both`: the variable and the profile's setting each
/// refuse every entry point, the variable named before the setting, and no request is sent.
#[test]
fn the_variable_or_the_setting_refuses_every_entry_point() {
    let cases = disabled();
    for (case, variables, setting) in [
        ("variable", &[(VARIABLE, "1")][..], None),
        ("setting", &[], Some(SETTING)),
        ("both", &[(VARIABLE, "1")], Some(SETTING)),
    ] {
        let probe = Probe::seeded();
        let owned = Owned::new(&probe);
        let mock = probe.mock();
        if let Some(setting) = setting {
            settings(&probe.profile, "settings.json", setting);
        }
        replay(&probe, &mock, variables, &cases[case]["runs"]);
        assert!(mock.finish().is_empty(), "{case}");
        owned.end();
    }
}

/// `expected.localSettings`, `projectSettings` and `untrustedWorkspace`: a Workspace's local and
/// project settings turn the view off too, also before the Workspace is trusted, and the refusal
/// comes before the one for an untrusted Workspace.
#[test]
fn a_workspaces_settings_turn_the_view_off_without_trust() {
    let cases = disabled();
    let untrusted = &cases["untrustedWorkspace"];
    for (file, runs, trusted) in [
        ("settings.local.json", &cases["localSettings"]["runs"], true),
        ("settings.json", &cases["projectSettings"]["runs"], true),
        ("settings.json", &untrusted["projectSettings"], false),
        ("", &untrusted["variable"], false),
    ] {
        let probe = Probe::seeded();
        let owned = Owned::new(&probe);
        let mock = probe.mock();
        if !trusted {
            fs::write(probe.profile.join(".ryuzi.json"), "{}").unwrap();
        }
        let variables: &[(&str, &str)] = if file.is_empty() {
            &[(VARIABLE, "1")]
        } else {
            settings(&probe.workspace.join(".ryuzi"), file, SETTING);
            &[]
        };
        replay(&probe, &mock, variables, runs);
        assert!(mock.finish().is_empty(), "{file}");
        owned.end();
    }
}

/// agents-list-piped.json `negativePaths[0]`: the listing's own recording of the variable's
/// refusal.
#[test]
fn the_listing_refuses_under_the_variable() {
    let case = &recorded(LISTING)["negativePaths"][0];
    let probe = Probe::seeded();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let run = client(&probe, &mock, &[(VARIABLE, "1")], &words(&case["argv"]));
    assert_eq!(run.stderr, stream(&case["stderrUtf8"]));
    assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
    owned.end();
}

/// `negativePaths[0]`: a usage error of the command line comes before the refusal.
#[test]
fn a_usage_error_comes_before_the_refusal() {
    let case = &recorded(DISABLED)["negativePaths"][0];
    let probe = Probe::seeded();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let run = client(&probe, &mock, &[(VARIABLE, "1")], &words(&case["argv"]));
    assert_eq!(run.stderr, case["stderrUtf8"].as_str().unwrap());
    assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
    owned.end();
}

/// `expected.settingsFlag`: `--settings` turns the view off for `agents --json`.
#[test]
fn the_settings_option_turns_off_the_listing() {
    let cases = disabled();
    let probe = Probe::seeded();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    replay(&probe, &mock, &[], &cases["settingsFlag"]["runs"]);
    let file = probe.workspace.join("flag.json");
    fs::write(&file, SETTING).unwrap();
    let run = client(
        &probe,
        &mock,
        &[],
        &["agents", "--json", "--settings", file.to_str().unwrap()],
    );
    assert_eq!(
        run.stderr,
        "'ryuzi agents --json' is disabled by the 'disableAgentView' setting.\n"
    );
    assert_eq!((run.status.code(), run.stdout.as_str()), (Some(1), ""));
    owned.end();
}

/// `expected.variableValues` and `settingFalse`: the variable's true words turn the view off and no
/// other value does, neither does the setting when false, and Ryuzi reads no `CLAUDE_CODE_`
/// name (ADR 0001).
#[test]
fn only_a_true_variable_or_setting_turns_the_view_off() {
    let cases = disabled();
    let probe = Probe::seeded();
    let owned = Owned::new(&probe);
    let mock = probe.mock();
    let listed = |variables: &[(&str, &str)]| {
        let run = client(&probe, &mock, variables, &["agents", "--json"]);
        match run.status.code() {
            Some(0) => {
                assert_eq!((run.stdout.as_str(), run.stderr.as_str()), ("[]\n", ""));
                true
            }
            code => {
                assert_eq!((code, run.stdout.as_str()), (Some(1), ""));
                false
            }
        }
    };
    for case in cases["variableValues"].as_array().unwrap() {
        let value = case["value"].as_str().unwrap();
        let off = case["off"].as_bool().unwrap();
        assert_eq!(!listed(&[(VARIABLE, value)]), off, "{value:?}");
    }
    assert!(listed(&[("CLAUDE_CODE_DISABLE_AGENT_VIEW", "1")]));
    settings(
        &probe.profile,
        "settings.json",
        r#"{"disableAgentView": false}"#,
    );
    assert!(listed(&[]));
    owned.end();
}

/// The control of AC1: with the view on, the same profile takes the launch, and `stop` with the
/// printed id ends it; turned off afterwards, `stop` refuses and the service still ends.
#[test]
fn a_session_launched_with_the_view_on_stops_by_its_id() {
    let probe = Probe::seeded();
    let mut owned = Owned::new(&probe);
    let mock = probe.mock();
    let launch = probe.bg(&["--bg", "Say hello."], &mock);
    owned.record();
    assert!(launch.status.success(), "{}", launch.stderr);
    let short = short_of(&launch.stdout);
    let service = service_of(&probe);
    registered(&probe, &short);
    owned.record();
    let refused = client(&probe, &mock, &[(VARIABLE, "1")], &["stop", &short]);
    assert_eq!(
        refused.stderr,
        "'stop' is disabled by RYUZI_DISABLE_AGENT_VIEW.\n"
    );
    assert_eq!(probe.job(&short)["state"], "working");
    probe.answers(&["stop", &short], &mock, &format!("stopped {short}\n"));
    service_gone(&probe, service);
    owned.end();
}
