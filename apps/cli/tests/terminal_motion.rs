//! Reduced motion (`prefersReducedMotion`) on a 120x40 pseudo console, compared with
//! fixtures/terminal/reduced-motion-120x40.json.
#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, keys, observe_text, post, quick, sleep, text, wait_for, Probe, PRODUCT,
    VERSION,
};
use std::collections::BTreeSet;
use std::fs;

const HELD_TICKS: usize = 12;
const TOOL_TICKS: usize = 16;

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn reduced_motion_holds_the_spinner_glyph_and_the_call_bullet() {
    let variant = recorded("true");
    let (glyphs, bullets) = motion(Some(true));
    // The recording draws one glyph and one bullet throughout: '●' and '● '.
    assert_eq!(glyphs, strings(&variant["glyphsSeen"]), "spinner glyphs");
    assert_eq!(
        bullets,
        strings(&variant["toolRowFirstCellsSeen"]),
        "the running call's first two cells"
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn motion_stays_when_reduced_motion_is_false() {
    let variant = recorded("false");
    let (glyphs, bullets) = motion(Some(false));
    // The spinner moves through the recorded frames and the call's bullet blinks.
    assert!(glyphs.len() > 1, "{glyphs:?}");
    assert!(
        glyphs.is_subset(&strings(&variant["glyphsSeen"])),
        "{glyphs:?}"
    );
    assert_eq!(bullets, strings(&variant["toolRowFirstCellsSeen"]));
}

/// The fixture's variant `name`.
fn recorded(name: &str) -> Json {
    let fixture = common::fixture("terminal/reduced-motion-120x40.json");
    assert_eq!(fixture["size"]["columns"].integer(), 120);
    assert_eq!(fixture["size"]["rows"].integer(), 40);
    fixture["variants"]
        .array()
        .iter()
        .find(|v| v["variant"].str() == name)
        .unwrap()
        .clone()
}

fn strings(list: &Json) -> BTreeSet<String> {
    list.strings().into_iter().collect()
}

/// Runs the recording's two Turns, a held reply and a running Bash call, with
/// `prefersReducedMotion` set to `setting`, snapshotting every 250 ms. Returns the spinner
/// glyphs and the running call's first two cells seen in those snapshots.
fn motion(setting: Option<bool>) -> (BTreeSet<String>, BTreeSet<String>) {
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    match setting {
        Some(value) => probe.write_settings(&format!(
            r#"{{"theme": "auto", "prefersReducedMotion": {value}}}"#
        )),
        None => probe.write_settings(r#"{"theme": "auto"}"#),
    }
    let root = probe.dir("mock");
    let scripts = [
        ("held", text_script("msg_held", "RM-HELD-DONE")),
        (
            "tool",
            tool_use_script(
                "msg_tool",
                "toolu_ping",
                "Bash",
                r#"{"command":"ping -n 8 127.0.0.1","description":"Ping the loopback"}"#,
            ),
        ),
        ("done", text_script("msg_done", "RM-TOOL-DONE")),
    ];
    let mut args = vec![
        "--target-model".to_owned(),
        "claude-opus-5-5".into(),
        "--manual-ticks".into(),
        "--reply".into(),
        "ok".into(),
    ];
    for (name, script) in scripts {
        let path = root.join(format!("{name}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("held-prompt", "Hold on."),
        quick(keys("held-send", &["Enter"])),
    ];
    steps.extend((0..HELD_TICKS).map(|i| quick(sleep(&format!("held-{i:02}"), 250))));
    steps.push(quick(post(
        "release",
        &format!("{}/__mock/tick?n=1000", mock.base_url()),
    )));
    steps.push(wait_for("held-done", "RM-HELD-DONE"));
    steps.push(text("tool-prompt", "Run it."));
    steps.push(quick(keys("tool-send", &["Enter"])));
    steps.push(quick(observe_text(
        "tool-running",
        "Pinging the loopback",
        10000,
    )));
    steps.extend((0..TOOL_TICKS).map(|i| quick(sleep(&format!("tool-{i:02}"), 250))));
    steps.push(wait_for("tool-done", "RM-TOOL-DONE"));
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--permission-mode", "default", "--allowedTools", "Bash"],
        &ws,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ],
    );
    assert_eq!(capture.exit_code(), 0);
    let mut glyphs = BTreeSet::new();
    let mut bullets = BTreeSet::new();
    let labels = (0..HELD_TICKS)
        .map(|i| format!("held-{i:02}"))
        .chain((0..TOOL_TICKS).map(|i| format!("tool-{i:02}")));
    for label in labels {
        let rows: Vec<&str> = capture.screen(&label)["rows"]
            .array()
            .iter()
            .map(Json::str)
            .collect();
        let spinner = rows
            .iter()
            .find(|r| r.contains("Working…"))
            .unwrap_or_else(|| panic!("{label}: no spinner row in {rows:?}"));
        glyphs.insert(spinner.chars().next().unwrap().to_string());
        if label.starts_with("tool") {
            if let Some(call) = rows.iter().find(|r| r.contains("Pinging the loopback")) {
                bullets.insert(call.chars().take(2).collect::<String>());
            }
        }
    }
    (glyphs, bullets)
}
