//! Mouse selection in the fullscreen renderer on a Windows pseudo console (AS2), against
//! fixtures/terminal/mouse-selection-120x40.json. Each recorded case is one launch at 120x40 that
//! sends the recorded SGR reports and keys after the same reply, and compares after each input the
//! cells drawn in inverse video above the notice row, the copy notice, the footer's copy hint and
//! the mouse modes; the clipboard writes are compared in order, text and number, through the
//! synthetic clipboard of the test build (`CLIPBOARD_STAND_IN_LOG`), so no clipboard is written.
//! Where the recording's notice went away between two inputs, the launch waits for it to go, and
//! the time it showed is compared with the recorded 2 s and 4 s.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::path::PathBuf;

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    exit_by_ctrl_c_twice, inverse_runs, keys, quick, raw, row, text, wait_for, wait_gone, Capture,
    Probe, Step, PRODUCT, VERSION,
};

const FIXTURE: &str = "terminal/mouse-selection-120x40.json";
/// The rows above the notice row: the transcript's at 120x40.
const NOTICE_ROW: usize = 35;
const FOOTER_ROW: usize = 39;

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mouse_selection_copy_on_select_absent() {
    replay("absent");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mouse_selection_copy_on_select_true() {
    replay("true");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mouse_selection_copy_on_select_false() {
    replay("false");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mouse_selection_clicks_and_clearing() {
    replay("clicks");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mouse_selection_auto_copy_hint_limit() {
    replay("limit");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mouse_variables_unset() {
    replay("vars-none");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mouse_variable_disable_mouse() {
    replay("vars-off");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mouse_variable_disable_clicks() {
    replay("vars-clicks");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mouse_variables_false_disable_mouse_wins_over_clicks() {
    replay("vars-false-clicks");
}

/// The comparator's variable under Ryuzi's name (ADR 0004).
fn ryuzi_name(name: &str) -> &'static str {
    match name {
        "CLAUDE_CODE_DISABLE_MOUSE" => "RYUZI_DISABLE_MOUSE",
        "CLAUDE_CODE_DISABLE_MOUSE_CLICKS" => "RYUZI_DISABLE_MOUSE_CLICKS",
        other => panic!("no Ryuzi name for {other}"),
    }
}

fn tall_reply(fixture: &Json) -> String {
    let tall = &fixture["tallReply"];
    let (first, last) = (tall["lines"][0].integer(), tall["lines"][1].integer());
    (first..=last)
        .map(|n| tall["format"].str().replace("{nn}", &format!("{n:02}")))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The notice a step's screen shows on the notice row, when it is a copy notice.
fn notice(screen: &Json) -> Option<String> {
    let text = row(screen, NOTICE_ROW).trim().to_owned();
    text.starts_with("copied ").then_some(text)
}

/// The inverse runs above the notice row.
fn selection(screen: &Json) -> Vec<(usize, usize, usize)> {
    inverse_runs(screen)
        .into_iter()
        .filter(|run| run.0 < NOTICE_ROW)
        .collect()
}

fn recorded_selection(step: &Json) -> Vec<(usize, usize, usize)> {
    step["inverse"]
        .array()
        .iter()
        .map(|run| {
            (
                run[0].integer() as usize,
                run[1].integer() as usize,
                run[2].integer() as usize,
            )
        })
        .filter(|run| run.0 < NOTICE_ROW)
        .collect()
}

fn recorded_notice(step: &Json) -> Option<String> {
    match &step["notice"] {
        Json::String(text) => Some(text.clone()),
        _ => None,
    }
}

/// The mouse modes a screen has set.
fn modes(screen: &Json) -> Vec<i64> {
    screen["modes"]["mouse"]
        .array()
        .iter()
        .map(Json::integer)
        .collect()
}

/// The modes the recording set: its `h` entries before the first reset, each once (the comparator
/// sets them again after an idle pause).
fn recorded_modes(case: &Json) -> Vec<i64> {
    let mut modes: Vec<i64> = Vec::new();
    for mode in case["modes"]
        .strings()
        .iter()
        .take_while(|mode| mode.starts_with('h'))
    {
        let mode = mode[1..].parse().unwrap();
        if !modes.contains(&mode) {
            modes.push(mode);
        }
    }
    modes
}

/// What the launch checks at one recorded input step.
struct Checked<'a> {
    step: &'a Json,
    /// The recorded notice of the snapshot before it.
    before: Option<String>,
}

/// A wait for a notice to go, the input step that last posted it and the time it lasts there.
struct Gone {
    label: String,
    posted: String,
    lasts: i64,
}

fn replay(name: &str) {
    let fixture = common::fixture(FIXTURE);
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let notices = &fixture["notices"];
    let probe = Probe::new();
    let workspace = probe.dir("home/workspace");
    probe.seed_profile(&[&workspace]);
    if let Json::Bool(copy) = case["copyOnSelect"] {
        probe.edit_global_state(|members| members.push(("copyOnSelect".into(), Json::Bool(copy))));
    }
    let tall = name.starts_with("vars");
    let reply = if tall {
        tall_reply(&fixture)
    } else {
        fixture["reply"].str().to_owned()
    };
    let last_line = reply.lines().last().unwrap().to_owned();
    let mock = MockProvider::start(&probe.dir("mock"), &reply);
    let log: PathBuf = probe.dir("clipboard").join("writes.jsonl");
    let mut extra = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ("CLIPBOARD_STAND_IN_LOG", log.to_string_lossy().into_owned()),
    ];
    if let Json::Object(env) = &case["env"] {
        for (key, value) in env {
            extra.push((ryuzi_name(key), value.str().to_owned()));
        }
    }

    let mut steps: Vec<Step> = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", fixture["prompt"].str()),
        quick(keys("submit", &["Enter"])),
        wait_for("reply", &last_line),
        wait_for("done", " · done "),
    ];
    let mut checked: Vec<Checked> = Vec::new();
    let mut gone: Vec<Gone> = Vec::new();
    let mut shown: Option<String> = None;
    let mut posted: Option<(String, i64)> = None;
    let mut selected = false;
    for step in case["steps"].array() {
        let label = step["label"].str();
        let now = recorded_notice(step);
        let input = step.get("input");
        // An exit press is replayed only while a selection is shown: it copies then.
        if input.is_some() && label.starts_with("exit-") && (!selected || label != "exit-1") {
            continue;
        }
        if shown.is_some() && now.is_none() {
            // The recorded notice went during the pause before this snapshot: wait for it to go
            // here too.
            let (from, lasts) = posted.clone().expect("a notice was posted");
            let wait = format!("gone-before-{label}");
            steps.push(wait_gone(&wait, "copied "));
            gone.push(Gone {
                label: wait,
                posted: from,
                lasts,
            });
            shown = None;
        }
        let Some(input) = input else {
            shown = now;
            continue;
        };
        steps.push(match input.get("raw") {
            Some(bytes) => raw(label, bytes.str()),
            None => {
                let names = input["keys"].strings();
                keys(label, &names.iter().map(String::as_str).collect::<Vec<_>>())
            }
        });
        checked.push(Checked {
            step,
            before: shown.clone(),
        });
        if let Some(text) = &now {
            let hinted = text.ends_with(notices["autoCopyHint"].str());
            let lasts = notices[if hinted { "hintedMs" } else { "plainMs" }].integer();
            posted = Some((label.to_owned(), lasts));
        }
        shown = now;
        selected = !recorded_selection(step).is_empty();
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &extra);
    assert_eq!(capture.exit_code(), 0, "{name}: the launch did not exit");

    assert_reply_rows(&capture, case, tall);
    assert_eq!(
        modes(capture.screen("reply")),
        recorded_modes(case),
        "{name}: the mouse modes set at start"
    );
    assert!(
        modes(capture.screen("exit")).is_empty(),
        "{name}: mouse modes left set at exit"
    );
    for Checked { step, before } in &checked {
        assert_step(&capture, name, step, before.as_ref(), tall, &fixture);
    }
    for Gone {
        label,
        posted,
        lasts,
    } in &gone
    {
        let shown = capture.snapshot_time(label) - capture.input_times(posted)[0];
        assert!(
            (lasts - 150..=lasts + 900).contains(&shown),
            "{name}: the notice posted at {posted} showed {shown} ms, recorded {lasts} ms"
        );
    }
    let writes: Vec<String> = fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(|line| Json::parse(line)["stdin"].str().to_owned())
        .collect();
    let recorded: Vec<String> = case["steps"]
        .array()
        .iter()
        .filter(|step| step.get("writes").is_some())
        .flat_map(|step| step["writes"].strings())
        .collect();
    assert_eq!(
        writes,
        recorded,
        "{name}: the clipboard writes, in order (recorded {})",
        case["writeCount"].integer()
    );
    mock.finish();
}

/// The reply's rows as the recording drew them, with a completion row's verb and time left open.
fn assert_reply_rows(capture: &Capture, case: &Json, tall: bool) {
    let reply = case["steps"]
        .array()
        .iter()
        .find(|step| step["label"].str() == "reply")
        .unwrap();
    let screen = capture.screen("done");
    let Json::Object(rows) = &reply["rows"] else {
        panic!("no reply rows");
    };
    for (at, text) in rows {
        let at: usize = at.parse().unwrap();
        if tall && at < 6 {
            continue;
        }
        let drawn = row(screen, at);
        if text.str() == "{completion}" {
            assert!(drawn.starts_with("✻ "), "row {at}: {drawn:?}");
        } else {
            assert_eq!(drawn.trim_end(), text.str(), "reply row {at}");
        }
    }
}

fn assert_step(
    capture: &Capture,
    name: &str,
    step: &Json,
    before: Option<&String>,
    tall: bool,
    fixture: &Json,
) {
    let label = step["label"].str();
    let screen = capture.screen(label);
    let context = format!("{name}, step {label}");
    // The selection stays on its text when the wheel scrolls; how many rows a notch scrolls is
    // ticket 50's (fixtures/terminal/mouse-selection-120x40.json, coverage), so the recorded rows
    // move by the difference between the two scrolls.
    let moved = if tall {
        let line = |text: &str| -> i64 {
            text.trim_start()
                .strip_prefix("Row")
                .and_then(|rest| rest.get(..2))
                .map_or(0, |number| number.parse().unwrap())
        };
        let shown = line(&row(capture.screen("done"), 30)) - line(&row(screen, 30));
        let recorded = 58 - line(step["rows"]["30"].str());
        shown - recorded
    } else {
        0
    };
    let expected: Vec<_> = recorded_selection(step)
        .into_iter()
        .map(|(row, from, to)| ((row as i64 + moved) as usize, from, to))
        .collect();
    assert_eq!(selection(screen), expected, "{context}: the selected cells");
    let recorded = recorded_notice(step);
    // A notice recorded both before and after this input may be the earlier one still showing.
    if recorded.is_some() || before.is_none() {
        assert_eq!(notice(screen), recorded, "{context}: the copy notice");
    }
    if let Some(text) = &recorded {
        assert_eq!(
            row(screen, NOTICE_ROW).trim_end().chars().count(),
            118,
            "{context}: the notice ends two cells before the right edge: {text}"
        );
    }
    let hint = fixture["copyHint"].str();
    assert_eq!(
        row(screen, FOOTER_ROW).trim_end().ends_with(hint),
        step["footer"].str().ends_with(hint),
        "{context}: the copy hint on the footer row"
    );
    if tall && matches!(label, "wheel" | "wheel-down") {
        let start = row(capture.screen("done"), 30);
        let scrolled = row(screen, 30) != start;
        let recorded = step["rows"]["30"].str() != "  Row58 sierra tango";
        assert_eq!(scrolled, recorded, "{context}: whether the wheel scrolled");
        let pill = "Jump to bottom";
        assert_eq!(
            row(screen, 34).contains(pill),
            step["rows"]["34"].str().contains(pill),
            "{context}: the scrolled hint, which a selection hides"
        );
    }
}
