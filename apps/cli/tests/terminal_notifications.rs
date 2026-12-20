//! Notifications and company announcements on a Windows pseudo console, driven through
//! `tools/conpty-capture` and compared with fixtures/terminal/notifications-120x40.json and
//! fixtures/terminal/company-announcements-120x40.json (seam S2): the OSC strings and bells each
//! `preferredNotifChannel` writes while a permission prompt waits and after a Turn, `auto` in
//! the terminals the variables name, the presence variable under Ryuzi's name, and the
//! announcement under the header.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    keys, quick, sleep, text, wait_for, wait_for_within, Capture, Probe, Step, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const REPLY: &str = "NOTIF-DONE";
/// The recorded notification of a waiting permission prompt came 5972-6012 ms after the
/// prompt's frame; ours may also wait for the shell's next tick and the console host's paint.
const PERMISSION_MS: std::ops::RangeInclusive<i64> = 5_700..=6_600;
/// The recorded notification of the idle shell came 3902-3981 ms after the reply's frame with
/// `messageIdleNotifThresholdMs` 4000: the threshold, timed from the Turn's end.
const IDLE_EARLY_MS: i64 = 300;
const IDLE_LATE_MS: i64 = 700;

fn notifications() -> Json {
    common::fixture("terminal/notifications-120x40.json")
}

fn launch<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["launches"]
        .array()
        .iter()
        .find(|launch| launch["name"].str() == name)
        .unwrap_or_else(|| panic!("no launch {name}"))
}

/// A variable of a recorded launch under the name Ryuzi reads (ADR 0004).
fn variable(name: &str) -> &'static str {
    const NAMES: &[&str] = &[
        "WT_SESSION",
        "TERM",
        "TERM_PROGRAM",
        "CURSOR_TRACE_ID",
        "VSCODE_GIT_ASKPASS_MAIN",
        "__CFBundleIdentifier",
        "VisualStudioVersion",
        "TERMINAL_EMULATOR",
        "TMUX",
        "STY",
        "KONSOLE_VERSION",
        "GNOME_TERMINAL_SERVICE",
        "XTERM_VERSION",
        "VTE_VERSION",
        "TERMINATOR_UUID",
        "KITTY_WINDOW_ID",
        "ALACRITTY_LOG",
        "TILIX_ID",
        "SESSIONNAME",
        "MSYSTEM",
        "ConEmuANSI",
        "WSL_DISTRO_NAME",
        "SSH_CONNECTION",
    ];
    if name == "CLAUDE_CODE_DISABLE_NOTIFICATION_PRESENCE_CHECK" {
        return "RYUZI_DISABLE_NOTIFICATION_PRESENCE_CHECK";
    }
    assert!(!name.starts_with("CLAUDE_"), "no mapping for {name}");
    NAMES
        .iter()
        .find(|known| **known == name)
        .unwrap_or_else(|| panic!("no mapping for {name}"))
}

/// The recorded launch `spec` replayed: a prompt whose reply calls Bash, the permission prompt
/// left waiting 9 s, Yes, the reply, 6 s of waiting for input, then Ctrl+C twice.
fn replay(spec: &Json) -> Capture {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(&spec["userSettings"].to_text());
    if let Json::Object(state) = &spec["globalState"] {
        let state = state.clone();
        probe.edit_global_state(|members| members.extend(state));
    }
    let root = probe.dir("mock");
    let replies = [
        tool_use_script(
            "msg_notif_1",
            "toolu_notif_1",
            "Bash",
            r#"{"command":"mkdir made","description":"Make a folder"}"#,
        ),
        text_script("msg_notif_2", REPLY),
    ];
    let mut args = vec!["--reply".to_owned(), "ok".to_owned()];
    for (index, script) in replies.iter().enumerate() {
        let path = root.join(format!("{index}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let mut extra = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let Json::Object(env) = &spec["env"] else {
        panic!("env is an object")
    };
    for (name, value) in env {
        extra.push((variable(name), value.str().to_owned()));
    }
    let unset: Vec<&str> = spec["unset"].array().iter().map(Json::str).collect();
    let mut steps: Vec<Step> = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Make it."),
        keys("send", &["Enter"]),
        // Without a wait for quiet output: the step's time is the prompt's frame.
        quick(wait_for_within(
            "question",
            "Do you want to proceed?",
            30_000,
        )),
        // The recording held the prompt this long: the time itself is what it shows.
        sleep("prompt-hold", 9_000),
        keys("answer", &["Enter"]),
        quick(wait_for_within("done", REPLY, 30_000)),
        sleep("idle-hold", 6_000),
    ];
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = probe.launch_unsetting(
        &["--permission-mode", "default"],
        &workspace,
        SIZE,
        &steps,
        (&extra, &unset),
    );
    drop(mock);
    capture
}

/// One notification write: a bell, or an OSC string with its number and payload.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Write {
    Bell,
    Osc(String),
}

/// The writes of a recorded launch in `phase`, in order, in Ryuzi's words: the product name of
/// ADR 0003 in the title and the text.
fn recorded(spec: &Json, phase: &str) -> Vec<(Write, i64)> {
    spec["writes"]
        .array()
        .iter()
        .filter(|write| write["phase"].str() == phase)
        .map(|write| {
            let shown = match write.get("osc") {
                Some(osc) => Write::Osc(
                    osc.str()
                        .replace("Claude Code", PRODUCT)
                        .replace("Claude ", &format!("{PRODUCT} ")),
                ),
                None => Write::Bell,
            };
            (shown, write["afterMs"].integer())
        })
        .collect()
}

/// Our notification writes with their arrival times: the bells and the OSC 9, 99 and 777
/// strings, a kitty notification's number masked as the fixture masks it.
fn written(capture: &Capture) -> Vec<(Write, i64)> {
    // The OSC strings first, then the bells: the stable sort below keeps a bell after an OSC
    // string of the same output chunk, as iterm2_with_bell writes them.
    let mut writes: Vec<(Write, i64)> = Vec::new();
    for number in ["9", "99", "777"] {
        for (at, payload) in capture.osc(number) {
            // OSC 9;4 is the progress state, not a notification.
            if number == "9" && payload.starts_with("4;") {
                continue;
            }
            let payload = match payload.strip_prefix("i=") {
                Some(rest) => {
                    let digits = rest.chars().take_while(char::is_ascii_digit).count();
                    assert!(
                        digits > 0 && digits <= 4,
                        "a kitty number below 10000: {payload}"
                    );
                    format!("i={{id}}{}", &rest[digits..])
                }
                None => payload,
            };
            writes.push((Write::Osc(format!("{number};{payload}")), at));
        }
    }
    writes.extend(capture.bells().into_iter().map(|at| (Write::Bell, at)));
    writes.sort_by_key(|(_, at)| *at);
    writes
}

/// Our writes compared with the recording's, each in its phase and after its delay.
fn assert_writes(capture: &Capture, spec: &Json) {
    let name = spec["name"].str();
    let asked = capture.snapshot_time("question");
    let answered = capture.input_times("answer")[0];
    let replied = capture.snapshot_time("done");
    let exit = capture.snapshot_time("idle-hold");
    let writes = written(capture);
    let threshold = spec["globalState"]
        .get("messageIdleNotifThresholdMs")
        .map_or(60_000, Json::integer);
    for (phase, from, to) in [("permission", asked, answered), ("idle", replied, exit)] {
        let ours: Vec<&(Write, i64)> = writes
            .iter()
            .filter(|(_, at)| (from..to).contains(at))
            .collect();
        let expected = recorded(spec, phase);
        assert_eq!(
            ours.iter()
                .map(|(write, _)| write.clone())
                .collect::<Vec<_>>(),
            expected
                .iter()
                .map(|(write, _)| write.clone())
                .collect::<Vec<_>>(),
            "{name}: the {phase} writes"
        );
        for (write, at) in ours {
            let after = at - from;
            let window = match phase {
                "permission" => PERMISSION_MS,
                _ => threshold - IDLE_EARLY_MS..=threshold + IDLE_LATE_MS,
            };
            assert!(
                window.contains(&after),
                "{name}: {write:?} {after} ms into the {phase} phase"
            );
        }
    }
    let before: Vec<&(Write, i64)> = writes.iter().filter(|(_, at)| *at < asked).collect();
    assert!(
        before.is_empty(),
        "{name}: written before the prompt {before:?}"
    );
    assert!(recorded(spec, "launch").is_empty() && recorded(spec, "turn").is_empty());
    assert_eq!(capture.exit_code(), 0, "{name}");
}

fn check(names: &[&str]) {
    let fixture = notifications();
    for name in names {
        let spec = launch(&fixture, name);
        let capture = replay(spec);
        assert_writes(&capture, spec);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn each_channel_writes_its_recorded_notifications() {
    check(&[
        "ch-iterm2",
        "ch-iterm2_with_bell",
        "ch-kitty",
        "ch-ghostty",
        "ch-terminal_bell",
        "ch-notifications_disabled",
    ]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn auto_and_values_outside_the_list_follow_the_terminal() {
    check(&[
        "ch-auto",
        "ch-unset",
        "ch-desktop",
        "ch-unset-iterm",
        "ch-desktop-iterm-2",
    ]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_idle_wait_defaults_to_a_minute() {
    check(&["ch-terminal_bell-default-threshold"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_presence_variable_changes_nothing_written() {
    check(&[
        "ch-terminal_bell-presence",
        "ch-iterm2-presence",
        "ch-auto-iterm-presence",
    ]);
}

fn announcements() -> Json {
    common::fixture("terminal/company-announcements-120x40.json")
}

fn announcement_case<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"))
}

/// The rows above the composer's first rule, as the fixture keeps them: trailing spaces cut, the
/// fullscreen frame's effort indicator row left out and the blank rows before the composer
/// folded into one.
fn above_rule(screen: &Json) -> Vec<String> {
    let rows: Vec<String> = screen["rows"]
        .array()
        .iter()
        .map(|row| row.str().trim_end().to_owned())
        .collect();
    let end = rows
        .iter()
        .position(|row| row.starts_with(&"─".repeat(20)))
        .expect("the composer's rule");
    let mut kept: Vec<String> = rows[..end]
        .iter()
        .filter(|row| !row.ends_with("/effort"))
        .cloned()
        .collect();
    while kept.last().is_some_and(String::is_empty) {
        kept.pop();
    }
    kept.push(String::new());
    kept
}

/// The rows after the header: the fullscreen renderer's from row 4, the classic one's from row 3
/// (the header is Ryuzi's own, ADR 0003).
fn after_header(rows: &[String], classic: bool) -> Vec<String> {
    rows[if classic { 3 } else { 4 }..].to_vec()
}

/// `launches` launches of the recorded case `spec` into one profile, each with the composer, the
/// resize step when the recording has one, and Ctrl+C twice.
fn launch_announcements(spec: &Json, launches: usize) -> Vec<Capture> {
    launch_announcements_resizing(spec, launches, true)
}

fn launch_announcements_resizing(spec: &Json, launches: usize, resizing: bool) -> Vec<Capture> {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(&spec["userSettings"].to_text());
    let recorded = &spec["launches"][0]["snapshots"];
    let argv = spec["argv"].strings();
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    (0..launches)
        .map(|_| {
            let mut steps = vec![wait_for("start", &format!("{PRODUCT} v{VERSION}"))];
            if let Some(resized) = recorded.get("resized").filter(|_| resizing) {
                let rows = resized["rows"].strings();
                let last = rows.iter().rev().find(|row| !row.is_empty()).unwrap();
                steps.extend([
                    common::shell::resize("resize", 80, 24),
                    wait_for("resized", last),
                ]);
            }
            steps.extend(common::shell::exit_by_ctrl_c_twice());
            let capture = probe.launch_with(&args, &workspace, SIZE, &steps, &[]);
            assert_eq!(capture.exit_code(), 0, "{}", spec["name"].str());
            capture
        })
        .collect()
}

/// Each snapshot of the recorded case `name` compared after the header, at 120x40 and after the
/// resize step at 80x24.
fn check_announcement(name: &str) {
    check_announcement_at(name, &["start", "resized"]);
}

fn check_announcement_at(name: &str, labels: &[&str]) {
    let fixture = announcements();
    let spec = announcement_case(&fixture, name);
    let classic = spec["userSettings"].get("tui").is_some();
    let capture = &launch_announcements_resizing(spec, 1, labels.contains(&"resized"))[0];
    let recorded = &spec["launches"][0]["snapshots"];
    for label in labels.iter().copied() {
        let Some(snapshot) = recorded.get(label) else {
            continue;
        };
        let expected = after_header(&snapshot["rows"].strings(), classic);
        let ours = after_header(&above_rule(capture.screen(label)), classic);
        assert_eq!(ours, expected, "{name}: {label}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn one_announcement_shows_under_the_header_and_wraps_again_after_a_resize() {
    check_announcement("ann-one");
    check_announcement("ann-empty");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_announcement_wraps_at_the_screen_width_less_two_cells() {
    for length in 112..=118 {
        check_announcement(&format!("ann-wrap-{length}"));
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_classic_renderer_shows_the_announcement_after_its_header() {
    // The recording's resize step redraws the whole classic screen at 80 columns, which Ryuzi's
    // classic renderer does not do for any row printed above its frame: compared at 120x40 only.
    check_announcement_at("ann-one-classic", &["start"]);
}

/// The recording drew the first of two announcements in 6 launches of 8 and the second in 2.
/// Twelve launches all draw one of them, and both are drawn unless all twelve draw the same one
/// (a chance of 1 in 2048 for a fair draw).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn several_announcements_show_one_at_each_launch() {
    let fixture = announcements();
    let spec = announcement_case(&fixture, "ann-two");
    let shown: Vec<Vec<String>> = spec["launches"]
        .array()
        .iter()
        .map(|launch| after_header(&launch["snapshots"]["start"]["rows"].strings(), false))
        .collect();
    let mut kinds = shown.clone();
    kinds.sort();
    kinds.dedup();
    assert_eq!(kinds.len(), 2, "the recording drew both");
    let mut drawn = Vec::new();
    for capture in launch_announcements(spec, 12) {
        let ours = after_header(&above_rule(capture.screen("start")), false);
        assert!(kinds.contains(&ours), "one announcement: {ours:?}");
        drawn.push(ours);
    }
    drawn.sort();
    drawn.dedup();
    assert_eq!(drawn.len(), 2, "both announcements over twelve launches");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn auto_in_the_terminals_the_variables_name() {
    // ghostty by TERM, kitty by KITTY_WINDOW_ID, ghostty before WezTerm, and tmux, which writes
    // nothing; the unit test of the channel covers every recorded terminal.
    check(&["auto-25", "auto-41", "auto-57", "auto-34"]);
}
