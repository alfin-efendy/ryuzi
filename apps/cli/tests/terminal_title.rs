//! The terminal title and the progress sequences on a Windows pseudo console, driven through
//! `tools/conpty-capture` and compared with fixtures/terminal/title-and-progress-120x40.json
//! (seam S2): the title at launch, on `/rename` under `terminalTitleFromRename`, its frames while
//! a Turn runs and at exit, none at all under `RYUZI_DISABLE_TERMINAL_TITLE`, and the OSC 9;4
//! strings of each terminal the recording names under `terminalProgressBarEnabled`.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    keys, post, quick, sleep, text, wait_for, Capture, Probe, Step, COMMAND, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
/// Ryuzi's title glyph in place of the reference's ✳ (ADR 0082).
const GLYPH: &str = "▜";
/// The Turn's title frames, as the reference writes them.
const FRAMES: [char; 2] = ['◐', '◑'];
/// The recording holds each Turn's reply 12000 ms after its request arrives.
const HOLD_MS: u64 = 12_000;
/// A launch whose recording shows nothing that a long Turn would add holds it this long.
const SHORT_HOLD_MS: u64 = 3_000;
/// Every gap between two Turn frames in the recording lies in 945-983 ms; ours may also wait for
/// the shell's next 120 ms spinner tick.
const FRAME_GAPS_MS: std::ops::RangeInclusive<i64> = 880..=1_100;
const REPLY: &str = "TITLE-TURN-DONE";
const RENAMED: &str = "Beta name";

fn fixture() -> Json {
    common::fixture("terminal/title-and-progress-120x40.json")
}

fn launch<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["launches"]
        .array()
        .iter()
        .find(|launch| launch["name"].str() == name)
        .unwrap_or_else(|| panic!("no launch {name}"))
}

/// A recorded title in Ryuzi's words: the product and command names of ADR 0003 and the title
/// glyph of ADR 0082.
fn ours(title: &str) -> String {
    title
        .replace('✳', GLYPH)
        .replace("{productName}", PRODUCT)
        .replace("{command}", COMMAND)
}

fn is_frame(title: &str) -> bool {
    title.starts_with(FRAMES)
}

/// The recorded launch `spec` replayed: the composer, `/rename Beta name` when the recording
/// renames, a Turn held `hold_ms` from the spinner on, and Ctrl+C twice.
fn replay(spec: &Json, hold_ms: u64) -> Capture {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(&spec["userSettings"].to_text());
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--reply",
            "ok",
            "--manual-ticks",
            "--target-model",
            "claude-opus-5-5",
            "--respond",
            &format!("reply:{REPLY}"),
        ],
    );
    let mut extra = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let Json::Object(env) = &spec["env"] else {
        panic!("env is an object")
    };
    for (name, value) in env {
        let name: &'static str = match name.as_str() {
            // ADR 0004: the comparator's variable under Ryuzi's name.
            "CLAUDE_CODE_DISABLE_TERMINAL_TITLE" => "RYUZI_DISABLE_TERMINAL_TITLE",
            "TERM_PROGRAM" => "TERM_PROGRAM",
            "TERM_PROGRAM_VERSION" => "TERM_PROGRAM_VERSION",
            "ConEmuANSI" => "ConEmuANSI",
            // The harness's own value stays.
            "WT_SESSION" if value.str() == "{wtSession}" => continue,
            "WT_SESSION" => "WT_SESSION",
            other => panic!("no mapping for {other}"),
        };
        extra.push((name, value.str().to_owned()));
    }
    let steps = spec["steps"].strings();
    let mut launch: Vec<Step> = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("start", 1500),
    ];
    if steps.iter().any(|step| step == "rename") {
        launch.extend([
            text("rename-text", &format!("/rename {RENAMED}")),
            keys("rename", &["Enter"]),
        ]);
    }
    launch.extend([
        text("prompt", "Say hi."),
        // The spinner keeps the output busy: no wait for quiet output while the Turn is held.
        quick(keys("send", &["Enter"])),
        sleep("hold", hold_ms),
        quick(post(
            "release",
            &format!("{}/__mock/tick?n=100", mock.base_url()),
        )),
        wait_for("done", REPLY),
        sleep("after", 1500),
    ]);
    launch.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &workspace, SIZE, &launch, &extra);
    let main = mock
        .finish()
        .into_iter()
        .filter(|request| {
            Json::parse(request["bodyUtf8"].str())["model"].str() == "claude-opus-5-5"
        })
        .count();
    assert_eq!(main, 1, "{}: one main request", spec["name"].str());
    capture
}

/// The title changes and the titles of `spec`'s `expect` member, in Ryuzi's words.
fn assert_titles(capture: &Capture, spec: &Json) {
    let name = spec["name"].str();
    let expect = &spec["expect"];
    let titles = capture.titles();
    let start = capture.snapshot_time("start");
    let sent = capture.input_times("send")[0];
    let after = capture.snapshot_time("after");
    let launch: Vec<String> = titles
        .iter()
        .filter(|(at, _)| *at < start)
        .map(|(_, title)| title.clone())
        .collect();
    let at_start = capture.screen("start")["title"].str();
    if expect["launchTitles"].strings() == ["{executable}"] {
        // No title is ever written: the console host's own title, the executable's path, stays.
        assert!(at_start.ends_with(".exe"), "{name}: {at_start}");
        for (_, title) in &titles {
            assert_eq!(title, at_start, "{name}: a title was written");
        }
        assert_eq!(
            capture.screen("after-console-close")["title"].str(),
            at_start,
            "{name}: exit"
        );
        assert_eq!(expect["titleAfterExit"].str(), "{executable}");
        assert!(expect["exitTitles"].array().is_empty());
        assert_eq!(expect["turns"][0]["frames"].integer(), 0);
        return;
    }
    let recorded: Vec<String> = expect["launchTitles"]
        .strings()
        .iter()
        .map(|title| ours(title))
        .collect();
    assert_eq!(launch, recorded, "{name}: launch titles");
    assert_eq!(at_start, ours(expect["titleAfterStart"].str()), "{name}");
    if let Some(renamed) = expect.get("titleAfterRename") {
        assert_eq!(
            capture.screen("rename")["title"].str(),
            ours(renamed.str()),
            "{name}: after /rename"
        );
    }

    // The Turn: a frame when it starts, the two frames in turn, the idle title when it ends.
    let turn = &expect["turns"][0];
    let changes: Vec<&(i64, String)> = titles
        .iter()
        .filter(|(at, _)| *at >= sent && *at < after)
        .collect();
    let frames: Vec<&(i64, String)> = changes
        .iter()
        .copied()
        .take_while(|(_, title)| is_frame(title))
        .collect();
    assert!(frames.len() >= 3, "{name}: frames {changes:?}");
    assert_eq!(frames[0].1, ours(turn["firstFrame"].str()), "{name}");
    let shown: Vec<String> = turn["frameTitles"]
        .strings()
        .iter()
        .map(|title| ours(title))
        .collect();
    assert!(turn["alternates"].bool());
    for (index, (_, title)) in frames.iter().enumerate() {
        assert_eq!(
            title,
            &shown[index % 2],
            "{name}: frame {index} of {frames:?}"
        );
    }
    for pair in frames.windows(2) {
        let gap = pair[1].0 - pair[0].0;
        assert!(
            FRAME_GAPS_MS.contains(&gap),
            "{name}: a frame {gap} ms after the one before"
        );
    }
    let rest: Vec<&String> = changes[frames.len()..].iter().map(|(_, t)| t).collect();
    assert_eq!(rest, [&ours(turn["end"].str())], "{name}: after the Turn");

    let exit: Vec<String> = titles
        .iter()
        .filter(|(at, _)| *at >= after)
        .map(|(_, title)| title.clone())
        .collect();
    assert_eq!(exit, expect["exitTitles"].strings(), "{name}: exit titles");
    assert_eq!(
        capture.screen("after-console-close")["title"].str(),
        expect["titleAfterExit"].str(),
        "{name}"
    );
}

/// The OSC 9 strings of `spec`'s `expect` member, each in the part of the launch it was written in.
fn assert_progress(capture: &Capture, spec: &Json) {
    let name = spec["name"].str();
    let expect = &spec["expect"];
    let start = capture.snapshot_time("start");
    let after = capture.snapshot_time("after");
    let written: Vec<(String, &str)> = capture
        .osc("9")
        .into_iter()
        .map(|(at, payload)| {
            let phase = if at < start {
                "launch"
            } else if at < after {
                "turn"
            } else {
                "exit"
            };
            (payload, phase)
        })
        .collect();
    let recorded: Vec<(String, &str)> = expect["osc9"]
        .strings()
        .into_iter()
        .zip(expect["osc9Phases"].array().iter().map(Json::str))
        .collect();
    assert_eq!(
        written,
        recorded,
        "{name}: OSC 9 at {:?}, the Turn sent at {} ms, its reply released at {} ms",
        capture.osc("9"),
        capture.input_times("send")[0],
        capture.snapshot_time("hold")
    );
}

/// The launches of the recording that write the progress sequence again during a Turn or show it
/// does not: these hold the Turn as long as the recording did.
fn hold_of(spec: &Json) -> u64 {
    let turn_strings = spec["expect"]["osc9Phases"]
        .array()
        .iter()
        .filter(|phase| phase.str() == "turn")
        .count();
    if turn_strings > 0 || spec["name"].str() == "rename, terminalTitleFromRename unset" {
        HOLD_MS
    } else {
        SHORT_HOLD_MS
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_title_follows_rename_and_the_title_variable() {
    let fixture = fixture();
    // A generated topic needs the shell's title request, which F06 owns (the fixture's coverage).
    assert!(fixture["coverage"]
        .str()
        .contains("its launch is recorded and not compared"));
    for name in [
        "rename, terminalTitleFromRename unset",
        "rename, terminalTitleFromRename true",
        "rename, terminalTitleFromRename false",
        "title variable set",
    ] {
        let spec = launch(&fixture, name);
        let capture = replay(spec, hold_of(spec));
        assert_titles(&capture, spec);
        assert_progress(&capture, spec);
        assert_eq!(capture.exit_code(), spec["exitCode"].integer(), "{name}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn progress_follows_the_terminal_and_the_setting() {
    let fixture = fixture();
    for spec in fixture["launches"].array() {
        // The progress launches name their terminal through WT_SESSION among others.
        if spec["env"].get("WT_SESSION").is_none() {
            continue;
        }
        let capture = replay(spec, hold_of(spec));
        assert_progress(&capture, spec);
        assert_titles(&capture, spec);
        assert_eq!(capture.exit_code(), 0, "{}", spec["name"].str());
    }
}
