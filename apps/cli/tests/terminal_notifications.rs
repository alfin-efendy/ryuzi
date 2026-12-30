//! Notifications and company announcements on a Windows pseudo console, driven through
//! `tools/conpty-capture` and compared with fixtures/terminal/notifications-120x40.json and
//! fixtures/terminal/company-announcements-120x40.json and
//! fixtures/terminal/break-nudges-120x40.json (seam S2): the OSC strings and bells each
//! `preferredNotifChannel` writes while a permission prompt waits and after a Turn, `auto` in
//! the terminals the variables name, the presence variable under Ryuzi's name, the
//! announcement under the header, and no nudge for `breakReminder` or `quietHours`.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    keys, quick, sleep, text, wait_for, wait_for_within, wait_gone, Capture, Probe, Step, PRODUCT,
    VERSION,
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
            if let Some(resized) = recorded.get("resized") {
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
    let fixture = announcements();
    let spec = announcement_case(&fixture, name);
    let classic = spec["userSettings"].get("tui").is_some();
    let capture = &launch_announcements(spec, 1)[0];
    let recorded = &spec["launches"][0]["snapshots"];
    for label in ["start", "resized"] {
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
    check_announcement("ann-one-classic");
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

fn nudges() -> Json {
    common::fixture("terminal/break-nudges-120x40.json")
}

/// The recorded case's settings with each `{clock±Nmin}` replaced by the local clock N minutes
/// from now as HH:MM, as the recording built them a few seconds before its first launch.
fn nudge_settings(spec: &Json) -> String {
    let (hour, minute) = ryuzi_engine::adapters::output::process::local_time();
    let now = i64::from(hour) * 60 + i64::from(minute);
    let mut text = spec["userSettings"].to_text();
    while let Some(start) = text.find("{clock") {
        let end = start + text[start..].find("min}").expect("a {clock±Nmin}") + 4;
        let offset: i64 = text[start + 6..end - 4]
            .trim_start_matches('+')
            .parse()
            .unwrap();
        let at = (now + offset).rem_euclid(24 * 60);
        text.replace_range(start..end, &format!("{:02}:{:02}", at / 60, at % 60));
    }
    text
}

/// `count` Turns from number `first`, each typed, its reply waited for, then `gap_ms` idle: a
/// snapshot after each reply and one after each idle gap, as the recording took them.
fn nudge_turns(tag: &str, first: usize, count: usize, gap_ms: u64) -> Vec<Step> {
    (first..first + count)
        .flat_map(|turn| {
            [
                text(&format!("type-{tag}{turn}"), &format!("Say {tag}{turn}.")),
                keys(&format!("submit-{tag}{turn}"), &["Enter"]),
                wait_for_within(
                    &format!("reply-{tag}{turn}"),
                    &format!("REPLY-{}{turn}", tag.to_uppercase()),
                    30_000,
                ),
                // The snapshot after the reply is taken once the Turn has ended.
                wait_gone(&format!("{tag}{turn}"), "Working…"),
                // The recording held the shell idle this long: the time itself is what it shows.
                sleep(&format!("gap-{tag}{turn}"), gap_ms),
                wait_for(
                    &format!("{tag}{turn}-after"),
                    &format!("REPLY-{}{turn}", tag.to_uppercase()),
                ),
            ]
        })
        .collect()
}

/// Every row of the snapshots `labels` (the composer's, one after each reply and one after each
/// idle gap) that is not the header, a prompt, a reply, a completion row, the composer, its
/// footer and effort rows, or the exit rows, once each: the fixture's `otherRows`.
fn other_rows(capture: &Capture, labels: &[String]) -> Vec<String> {
    let ordinary = regex::Regex::new(
        r"^(❯[ \u00a0]Say [ab]\d+\.|● REPLY-[AB]\d+|✻ \S+ for \d+s · done \d+:\d\d [AP]M|─+|❯|  ⏸ manual mode on.*|.*/effort|  Press Ctrl-C again to exit|Resume this session with:|ryuzi --permission-mode default --resume [0-9a-f-]+)$",
    )
    .unwrap();
    let header: Vec<&str> = common::shell::LOGO.iter().map(|logo| logo.trim()).collect();
    let mut other: Vec<String> = Vec::new();
    for label in labels {
        for row in capture.screen(label)["rows"].array() {
            let row = row.str().trim_end();
            let is_header = header.iter().any(|logo| row.trim_start().starts_with(logo));
            if !row.is_empty()
                && !is_header
                && !ordinary.is_match(row)
                && !other.iter().any(|seen| seen == row)
            {
                other.push(row.to_owned());
            }
        }
    }
    other
}

/// A part of a replayed launch: Turns as [`nudge_turns`] takes them, or an idle gap.
enum Part {
    Turns(&'static str, usize, usize, u64),
    Idle(u64),
}

/// A launch of a recorded nudge case, replayed.
struct NudgeLaunch {
    capture: Capture,
    /// The time from the case's settings being written to the launch, in ms.
    after_settings_ms: i64,
}

/// The launches of the recorded case `name` replayed into one profile with its settings, each
/// as `plans` gives it, the clock times of its settings taken from the local clock as the
/// recording took them. Each launch's other rows are compared with the recording's, which hold
/// none, and neither the reminder's message nor a quiet-hours text is written.
fn replay_nudges(name: &str, plans: &[&[Part]]) -> Vec<NudgeLaunch> {
    let fixture = nudges();
    let spec = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let recorded = spec["launches"].array();
    assert_eq!(recorded.len(), plans.len(), "{name}: the launches");
    for (plan, launch) in plans.iter().zip(recorded) {
        let turns: usize = plan
            .iter()
            .map(|part| match part {
                Part::Turns(_, _, count, _) => *count,
                Part::Idle(_) => 0,
            })
            .sum();
        assert_eq!(turns as i64, launch["turns"].integer(), "{name}: Turns");
    }
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let built = std::time::Instant::now();
    probe.write_settings(&nudge_settings(spec));
    if let Json::Object(state) = &spec["globalState"] {
        let state = state.clone();
        probe.edit_global_state(|members| members.extend(state));
    }
    let root = probe.dir("mock");
    let mut args = vec!["--reply".to_owned(), "ok".to_owned()];
    for part in plans.iter().flat_map(|plan| plan.iter()) {
        let Part::Turns(tag, first, count, _) = part else {
            continue;
        };
        for turn in *first..first + count {
            let reply = format!("REPLY-{}{turn}", tag.to_uppercase());
            let path = root.join(format!("{tag}{turn}.sse"));
            fs::write(
                &path,
                text_script(&format!("msg_nudge_{tag}{turn}"), &reply),
            )
            .unwrap();
            args.extend(["--queue-events".to_owned(), path.display().to_string()]);
        }
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let argv = spec["argv"].strings();
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    let message = spec["userSettings"]
        .get("breakReminder")
        .map(|reminder| reminder["message"].str().to_owned());
    let launches: Vec<NudgeLaunch> = plans
        .iter()
        .zip(recorded)
        .map(|(plan, recorded)| {
            let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
            let mut idle = 0;
            let mut first_turn = None;
            steps.push(sleep("start-idle", 1_500));
            steps.push(wait_for("start", &format!("{PRODUCT} v{VERSION}")));
            let mut snapshots = vec!["composer".to_owned(), "start".to_owned()];
            for part in plan.iter() {
                match part {
                    Part::Turns(tag, first, count, gap) => {
                        first_turn.get_or_insert(format!("type-{tag}{first}"));
                        for turn in *first..first + count {
                            snapshots
                                .extend([format!("{tag}{turn}"), format!("{tag}{turn}-after")]);
                        }
                        steps.extend(nudge_turns(tag, *first, *count, *gap));
                    }
                    Part::Idle(ms) => {
                        idle += 1;
                        // The recorded idle gap: the time itself is what it shows.
                        steps.push(sleep(&format!("idle-gap-{idle}"), *ms));
                        steps.push(wait_for(&format!("idle-gap-end-{idle}"), "REPLY-"));
                        snapshots.push(format!("idle-gap-end-{idle}"));
                    }
                }
            }
            steps.extend(common::shell::exit_by_ctrl_c_twice());
            let after_settings_ms = built.elapsed().as_millis() as i64;
            let capture = probe.launch_with(&argv, &workspace, SIZE, &steps, &extra);
            let expected = recorded["otherRows"].strings();
            assert_eq!(
                other_rows(&capture, &snapshots),
                expected,
                "{name}: the other rows"
            );
            assert_eq!(
                capture.exit_code(),
                recorded["exitCode"].integer(),
                "{name}: the exit"
            );
            let written =
                String::from_utf8_lossy(capture.output_after(first_turn.as_deref().unwrap()))
                    .into_owned();
            for text in message
                .iter()
                .map(String::as_str)
                .chain(["quiet hours", "Quiet hours"])
            {
                assert!(!written.contains(text), "{name}: wrote {text:?}");
            }
            NudgeLaunch {
                capture,
                after_settings_ms,
            }
        })
        .collect();
    drop(mock);
    launches
}

/// The time from the case's settings being written to the Turn `label` being sent, at least.
fn sent_after_settings(launch: &NudgeLaunch, label: &str) -> i64 {
    launch.after_settings_ms + launch.capture.input_times(label)[0]
}

/// The recorded breakReminder launches draw no nudge (fixtures/terminal/break-nudges-120x40.json):
/// Turns past the 1-minute interval, and an idle gap of 70 s across the 1-minute threshold with
/// Turns after it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_break_reminder_draws_no_nudge() {
    let interval = replay_nudges(
        "breakReminder, interval 1 minute",
        &[&[Part::Turns("a", 1, 8, 18_000)]],
    );
    let composer = interval[0].capture.snapshot_time("composer");
    assert!(
        interval[0].capture.input_times("submit-a8")[0] - composer > 60_000,
        "the last Turn after the interval"
    );
    replay_nudges(
        "breakReminder, threshold crossed by an idle gap",
        &[&[
            Part::Turns("a", 1, 2, 15_000),
            Part::Idle(70_000),
            Part::Turns("b", 1, 6, 15_000),
        ]],
    );
}

/// The recorded quiet-hours window that opens 3 minutes after the case is built, with the break
/// reminder on, draws no nudge before or after it opens.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_quiet_hours_window_opening_draws_no_nudge() {
    let launches = replay_nudges(
        "breakReminder and a quiet-hours window opening during the launch",
        &[&[Part::Turns("a", 1, 16, 28_000)]],
    );
    // The window opens at the case's clock minute plus 3, at most 180 s after it was built.
    assert!(
        sent_after_settings(&launches[0], "submit-a16") > 180_000,
        "the last Turn after the window opened"
    );
}

/// The recorded quiet-hours windows that hold the clock, over two launches, and that do not,
/// draw nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_quiet_hours_window_draws_nothing() {
    replay_nudges(
        "quietHours, a window that holds the clock",
        &[
            &[Part::Turns("a", 1, 2, 5_000)],
            &[Part::Turns("b", 1, 1, 5_000)],
        ],
    );
    replay_nudges(
        "quietHours, a window that does not hold the clock",
        &[&[Part::Turns("a", 1, 2, 5_000)]],
    );
}

/// The rows of `screen` between the composer's lower rule and the footer row, trailing spaces
/// cut: where a startup warning shows (fixtures/background/workflow-untrusted-120x40.json).
fn under_composer(screen: &Json) -> Vec<String> {
    let rows: Vec<String> = (screen["rows"].array().iter())
        .map(|row| row.str().trim_end().to_owned())
        .collect();
    let rule = rows
        .iter()
        .rposition(|row| row.starts_with(&"─".repeat(20)))
        .expect("the composer's lower rule");
    let footer = rows
        .iter()
        .rposition(|row| !row.is_empty())
        .expect("the footer row");
    rows[rule + 1..footer].to_vec()
}

/// workflow-untrusted-120x40.json, t-untrusted-folders: two folders above the trusted
/// Workspace, outside any repository, each hold a workflow and neither is trusted. A launch names
/// the nearer one and counts the other under the composer, with the recorded rows once the run
/// folder's path has the recorded length (74 characters) and `claude` reads `ryuzi` (ADR 0003);
/// the global state file counts the launches that showed it, and a launch after the third shows
/// nothing there. The recording's repository layout (t-untrusted-warning) asks Ryuzi's trust
/// question first, as Ryuzi trusts a Workspace in a repository by the root's record only.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn untrusted_workflow_folders_are_named_under_the_composer_three_times() {
    let fixture = common::fixture("background/workflow-untrusted-120x40.json");
    let spec = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["case"].str() == "t-untrusted-folders")
        .expect("the case");
    let probe = Probe::new();
    let run = probe.dir_of_length(74);
    let workspace = run.join("ws");
    let case = run.parent().unwrap().to_path_buf();
    for file in spec["files"].array() {
        let recorded = file["path"].str().replace(".claude", ".ryuzi");
        let path = match recorded.split_once('\\') {
            Some(("{ws}", rest)) => workspace.join(rest),
            Some(("{run}", rest)) => run.join(rest),
            Some(("{case}", rest)) => case.join(rest),
            _ => panic!("no folder for {recorded}"),
        };
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file["text"].str()).unwrap();
    }
    probe.seed_profile(&[&workspace]);
    // Two launches showed the warning before this one.
    probe.edit_global_state(|members| {
        let seen = Json::parse(r#"{"workflow-folders-never-trusted": 2}"#);
        members.push(("seenNotifications".to_owned(), seen));
    });
    let shown = |launch: usize| {
        let recorded = &spec["launches"][launch - 1]["snapshots"]["start"];
        let rows = under_composer(recorded);
        let folder = run.to_string_lossy().into_owned();
        (rows.iter())
            .map(|row| {
                row.replace("{run}", &folder)
                    .replace("run claude in", "run ryuzi in")
            })
            .collect::<Vec<_>>()
    };
    let expected = [shown(3), shown(4)];
    assert_eq!(expected[0].len(), 3, "the recording's third launch warned");
    assert!(
        expected[1].is_empty(),
        "the recording's fourth launch did not"
    );
    for (launch, expected) in expected.iter().enumerate() {
        let steps = [
            vec![wait_for("start", &format!("{PRODUCT} v{VERSION}"))],
            common::shell::exit_by_ctrl_c_twice().to_vec(),
        ]
        .concat();
        let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &[]);
        assert_eq!(capture.exit_code(), 0);
        let ours = under_composer(capture.screen("start"));
        assert_eq!(&ours, expected, "launch {}", launch + 3);
        let seen = &probe.global_state()["seenNotifications"]["workflow-folders-never-trusted"];
        assert_eq!(seen.to_text(), "3", "launch {}", launch + 3);
    }
}
