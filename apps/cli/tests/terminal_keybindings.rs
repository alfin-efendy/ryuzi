//! Keys read through the key action table on a 120x40 pseudo console (seam AS2):
//! fixtures/terminal/key-chords-120x40.json (a chord waits 3 s for its next key, and what ends
//! it), composer-model-key-120x40.json (Meta+P opens the Model picker) and
//! ctrlc-during-turn-120x40.json (Ctrl+C stops a running Turn and does not arm the exit).
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.
#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    exit_by_ctrl_c_twice, fixture_rows, keys, quick, raw, row, sleep, text, wait_for, Capture,
    Probe, Step, PRODUCT, VERSION,
};

const MODEL: &str = "claude-opus-5-5";
/// The settings every recording of this file seeds.
const SETTINGS: &str = r#"{"theme":"auto","disableAutoMode":"disable"}"#;
/// The timed suffix of the footer, which these recordings do not time (ADR 0025).
const AGENTS: &str = " · ← for agents";

/// A recorded row with its `{padToN}` written out and the identity substituted.
fn padded(text: &str) -> String {
    let text = text.replace("{assistantName}", PRODUCT);
    match text.strip_prefix("{padTo") {
        Some(rest) => {
            let (width, text) = rest.split_once('}').unwrap();
            format!("{}{text}", " ".repeat(width.parse().unwrap()))
        }
        None => text,
    }
}

/// The rows a fixture step lists, as Ryuzi draws them.
fn expected(rows: &Json) -> Vec<(usize, String)> {
    fixture_rows(rows, 120, "")
        .into_iter()
        .map(|(at, text)| {
            let text = padded(&text).replace('\u{a0}', " ");
            (at, text.trim_end().replace(AGENTS, ""))
        })
        .collect()
}

/// A screen row as the recordings write it: U+00A0 as a space, no trailing spaces and no timed
/// agents suffix.
fn shown(screen: &Json, at: usize) -> String {
    row(screen, at)
        .replace('\u{a0}', " ")
        .trim_end()
        .replace(AGENTS, "")
}

fn assert_step(capture: &Capture, label: &str, rows: &Json, context: &str) {
    let screen = capture.screen(label);
    for (at, want) in expected(rows) {
        assert_eq!(shown(screen, at), want, "{context}: {label} row {at}");
    }
}

/// The step of a recorded case whose `after` is `label`.
fn recorded<'a>(case: &'a Json, label: &str) -> &'a Json {
    case["steps"]
        .array()
        .iter()
        .find(|step| step["after"].str() == label)
        .unwrap_or_else(|| panic!("no recorded step {label}"))
}

fn probe() -> (Probe, std::path::PathBuf, MockProvider) {
    let probe = Probe::new();
    let ws = probe.dir(r"home\ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(SETTINGS);
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--target-model",
            MODEL,
            "--manual-ticks",
            "--reply",
            "HELD-REPLY",
        ],
    );
    (probe, ws, mock)
}

fn launch(probe: &Probe, ws: &std::path::Path, mock: &MockProvider, steps: &[Step]) -> Capture {
    probe.launch_with(
        &["--model", MODEL],
        ws,
        (120, 40),
        steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    )
}

/// Snapshots `count` steps `every` ms apart, labelled `<prefix>-<n>`.
fn polls(prefix: &str, every: u64, count: usize) -> Vec<Step> {
    (1..=count)
        .map(|n| quick(sleep(&format!("{prefix}-{n}"), every)))
        .collect()
}

/// For each snapshot of `prefix`, its time after the write of step `key`, and whether row 35
/// shows `notice`.
fn seen(
    capture: &Capture,
    key: &str,
    prefix: &str,
    count: usize,
    notice: &str,
) -> Vec<(i64, bool)> {
    let written = capture.input_times(key)[0];
    (1..=count)
        .map(|n| {
            let label = format!("{prefix}-{n}");
            (
                capture.snapshot_time(&label) - written,
                row(capture.screen(&label), 35).contains(notice),
            )
        })
        .collect()
}

/// The notice shows from `from` ms after the key for `period` ms, as the recording measured it
/// (between its last snapshot before and its first with the notice, and its last with it and the
/// first after), within 150 ms each way for the snapshots' own timing.
fn assert_shown(times: &[(i64, bool)], from: i64, period: i64, context: &str) {
    const SLACK: i64 = 150;
    let mut before = false;
    let mut during = false;
    let mut after = false;
    for &(at, shown) in times {
        if at <= from - SLACK {
            assert!(!shown, "{context}: shown {at} ms after the key; {times:?}");
            before = true;
        } else if at >= from + SLACK && at <= from + period - SLACK {
            assert!(
                shown,
                "{context}: not shown {at} ms after the key; {times:?}"
            );
            during = true;
        } else if at >= from + period + SLACK {
            assert!(
                !shown,
                "{context}: still shown {at} ms after the key; {times:?}"
            );
            after = true;
        }
    }
    assert!(
        (before || from == 0) && during && after,
        "{context}: too few snapshots in time; {times:?}"
    );
}

/// fixtures/terminal/key-chords-120x40.json: Ctrl+X waits for its next key without drawing
/// anything; 3 s later the chord is cancelled, and a notice that names it shows for 3 s on the
/// notice row. Ctrl+X Ctrl+K with nothing in the background posts its notice for 2 s. A key that
/// no chord uses, Esc, Ctrl+C or a second Ctrl+X ends the chord and does nothing else; a Ctrl+K
/// after the 3 s completes nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_chord_waits_three_seconds_for_its_next_key() {
    let fixture = common::fixture("terminal/key-chords-120x40.json");
    let notices = &fixture["expected"]["notices"];
    let chord = &fixture["expected"]["cases"]["chord"];
    let timed = &fixture["expected"]["cases"]["chord-timing"];
    let cancel = &fixture["expected"]["cases"]["chord-cancel-keys"];
    let timeout = notices["chordTimeout"]["text"].str();
    let none = notices["killAgentsNone"]["text"].str();
    let (probe, ws, mock) = probe();
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        // As chord-timing does: the effort notice and the agents suffix are over first.
        sleep("hints-go", 12_000),
        quick(keys("x", &["Ctrl+X"])),
        quick(sleep("x-wait", 2500)),
    ];
    steps.extend(polls("x-in", 100, 10));
    steps.push(quick(sleep("x-mid", 2000)));
    steps.extend(polls("x-out", 100, 8));
    steps.extend([
        quick(keys("xk-x", &["Ctrl+X"])),
        quick(sleep("xk-gap", 300)),
        quick(keys("xk-k", &["Ctrl+K"])),
    ]);
    steps.extend(polls("k-in", 100, 4));
    steps.push(quick(sleep("k-mid", 1300)));
    steps.extend(polls("k-out", 100, 6));
    steps.extend([
        quick(keys("xz-x", &["Ctrl+X"])),
        quick(sleep("xz-gap", 300)),
        quick(keys("xz-z", &["z"])),
        sleep("xz", 500),
        quick(keys("xx-1", &["Ctrl+X"])),
        quick(sleep("xx-gap-1", 300)),
        quick(keys("xx-2", &["Ctrl+X"])),
        quick(sleep("xx-gap-2", 600)),
        quick(keys("xx-k", &["Ctrl+K"])),
        sleep("xx", 500),
        text("draft", "abc"),
        quick(keys("ce-x", &["Ctrl+X"])),
        quick(sleep("ce-gap", 300)),
        quick(keys("ce-esc", &["Escape"])),
        sleep("ce", 900),
        quick(keys("cc-x", &["Ctrl+X"])),
        quick(sleep("cc-gap", 300)),
        quick(keys("cc-c", &["Ctrl+C"])),
        sleep("cc", 900),
        quick(keys("cc2-x", &["Ctrl+X"])),
        quick(sleep("cc2-gap", 300)),
        quick(keys("cc2-c1", &["Ctrl+C"])),
        quick(sleep("cc2-gap-2", 250)),
        quick(keys("cc2-c2", &["Ctrl+C"])),
        sleep("after", 1500),
        text("late-text", "late kill"),
        keys("late-home", &["Home"]),
        quick(keys("late-x", &["Ctrl+X"])),
        quick(sleep("late-wait", 3500)),
        quick(keys("late-k", &["Ctrl+K"])),
        sleep("late", 300),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(&probe, &ws, &mock, &steps);
    assert_eq!(capture.exit_code(), 0);

    // Nothing is drawn while the chord waits; then the notice, as recorded, for 3 s.
    assert_step(
        &capture,
        "hints-go",
        &recorded(timed, "let-hints-go")["rows"],
        "start",
    );
    assert_step(
        &capture,
        "x-wait",
        &recorded(timed, "t-x-pre")["rows"],
        "waiting",
    );
    let times = seen(&capture, "x", "x-in", 10, timeout)
        .into_iter()
        .chain(seen(&capture, "x", "x-out", 8, timeout))
        .collect::<Vec<_>>();
    assert_shown(&times, 3000, 3000, "chord timeout");
    let first = (1..=10)
        .map(|n| format!("x-in-{n}"))
        .find(|label| row(capture.screen(label), 35).contains(timeout))
        .expect("the timeout notice");
    assert_step(
        &capture,
        &first,
        &recorded(timed, "t-x-04")["rows"],
        "chord timeout",
    );
    assert_step(
        &capture,
        "x-out-8",
        &recorded(timed, "t-x-31")["rows"],
        "chord timeout over",
    );

    // Ctrl+X Ctrl+K with nothing in the background: its notice for 2 s.
    let times = seen(&capture, "xk-k", "k-in", 4, none)
        .into_iter()
        .chain(seen(&capture, "xk-k", "k-out", 6, none))
        .collect::<Vec<_>>();
    assert_shown(&times, 0, 2000, "kill agents");
    assert_step(
        &capture,
        "k-in-2",
        &recorded(timed, "t-xk-k-01")["rows"],
        "kill agents",
    );
    assert_step(
        &capture,
        "k-out-6",
        &recorded(timed, "t-xk-k-18")["rows"],
        "kill agents over",
    );

    // z ends the chord untyped; a second Ctrl+X ends it and starts none. Row 35 shows no notice.
    assert_step(
        &capture,
        "xz",
        &recorded(chord, "xz-z-08")["rows"],
        "ctrl+x z",
    );
    assert_step(
        &capture,
        "xx",
        &recorded(chord, "xx-k-08")["rows"],
        "ctrl+x ctrl+x",
    );
    for label in ["xz", "xx"] {
        assert_eq!(shown(capture.screen(label), 35), "", "{label}");
    }

    // Esc and Ctrl+C end a waiting chord and do nothing else; the next Ctrl+C is a first press.
    assert_step(
        &capture,
        "draft",
        &recorded(cancel, "draft")["rows"],
        "draft",
    );
    assert_step(
        &capture,
        "ce",
        &recorded(cancel, "ce-esc-06")["rows"],
        "ctrl+x esc",
    );
    assert!(!row(capture.screen("ce"), 35).contains("esc again"));
    assert_step(
        &capture,
        "cc",
        &recorded(cancel, "cc-c-04")["rows"],
        "ctrl+x ctrl+c",
    );
    assert_step(
        &capture,
        "cc2-c2",
        &recorded(cancel, "key-cc2-c2")["rows"],
        "ctrl+x ctrl+c ctrl+c",
    );
    assert_step(
        &capture,
        "after",
        &recorded(cancel, "after")["rows"],
        "no exit",
    );

    // A Ctrl+K 3.5 s after Ctrl+X completes no chord: the notice is the timeout's.
    let late = recorded(chord, "late-wait");
    assert_step(&capture, "late-wait", &late["rows"], "late");
    assert_eq!(
        shown(capture.screen("late"), 35),
        padded(late["rows"]["35"].str())
    );
    assert!(!row(capture.screen("late"), 35).contains(none));
    assert!(mock.finish().is_empty(), "no request");
}

/// fixtures/terminal/composer-model-key-120x40.json: ESC p in one write is Meta+P and opens the
/// Model picker with nothing typed; Alt+Shift+P, the named key Alt+P with character code 80,
/// opens nothing. Down and Esc then leave the draft empty, no command result and the settings
/// unchanged. The picker's own rows are Ryuzi's and are not compared.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn meta_p_opens_the_model_picker() {
    let fixture = common::fixture("terminal/composer-model-key-120x40.json");
    let cases = &fixture["expected"]["cases"];
    // Alt down, P down and up with character code 80 and the Alt state, Alt up: the
    // win32-input-mode records the recording's run-1 sent.
    let alt_shift_p =
        "\x1b[18;56;0;1;2;1_\x1b[80;25;80;1;2;1_\x1b[80;25;80;0;2;1_\x1b[18;56;0;0;0;1_";
    for (run, key) in [("run-1", alt_shift_p), ("run-2", "\x1bp")] {
        let (probe, ws, mock) = probe();
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            sleep("start", 1500),
            raw("alt-p", key),
            sleep("alt-p-idle", 1500),
            keys("down", &["Down"]),
            sleep("down-idle", 1500),
            keys("escape", &["Escape"]),
            sleep("escape-idle", 1500),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let capture = launch(&probe, &ws, &mock, &steps);
        assert_eq!(capture.exit_code(), 0, "{run}");
        let recorded = cases[run]["steps"].array();
        let picker = |label: &str| {
            capture.screen(label)["rows"]
                .strings()
                .iter()
                .any(|row| row.contains("Select model"))
        };
        assert_eq!(picker("alt-p-idle"), run == "run-2", "{run}: the picker");
        assert_eq!(picker("down-idle"), run == "run-2", "{run}: the picker");
        assert!(!picker("escape-idle"), "{run}: the picker closed");
        for (label, step) in [("alt-p-idle", 0), ("down-idle", 1), ("escape-idle", 2)] {
            let rows = &recorded[step]["rows"];
            for (at, want) in expected(rows) {
                // Row 35's effort notice is timed (ten seconds from the first frame), the header
                // (row 2) names the comparator's labels, and the picker's rows are Ryuzi's.
                if at == 35 || at == 2 || (run == "run-2" && label != "escape-idle") {
                    continue;
                }
                assert_eq!(
                    shown(capture.screen(label), at),
                    want,
                    "{run} {label} row {at}"
                );
            }
        }
        // Nothing was typed, and no command result was added.
        let screen = capture.screen("escape-idle");
        assert_eq!(shown(screen, 37), "❯", "{run}");
        assert!(
            !screen["rows"]
                .strings()
                .iter()
                .any(|r| r.contains("/model") || r.contains("Kept model")),
            "{run}"
        );
        assert_eq!(
            probe.settings().to_text(),
            Json::parse(SETTINGS).to_text(),
            "{run}"
        );
        assert!(mock.finish().is_empty(), "{run}: no request");
    }
}

/// fixtures/terminal/ctrlc-during-turn-120x40.json: Ctrl+C while a Turn runs with no reply
/// content stops it as Esc does (the prompt back in an empty draft; with a draft, the
/// interruption row and the draft kept), and does not arm the exit: a second Ctrl+C, apart or
/// within 800 ms, clears the draft and arms it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_c_stops_a_running_turn_without_arming_the_exit() {
    let fixture = common::fixture("terminal/ctrlc-during-turn-120x40.json");
    let cases = &fixture["expected"]["cases"];
    for (case, gap, draft) in [
        ("ctrlc-turn-apart", 1500, None),
        ("ctrlc-turn-quick", 300, None),
        ("ctrlc-turn-draft", 1500, Some("keep me")),
    ] {
        let (probe, ws, mock) = probe();
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("type-q", "Say hi."),
            keys("submit-q", &["Enter"]),
            wait_for("running", "esc to interrupt"),
        ];
        if let Some(draft) = draft {
            steps.push(text("draft", draft));
        }
        steps.extend([
            keys("key-cc1", &["Ctrl+C"]),
            quick(sleep("cc-gap", gap)),
            quick(keys("key-cc2", &["Ctrl+C"])),
            sleep("cc2", 300),
            // Still running well after the exit window.
            sleep("after", 2500),
        ]);
        steps.extend(exit_by_ctrl_c_twice());
        let capture = launch(&probe, &ws, &mock, &steps);
        assert_eq!(capture.exit_code(), 0, "{case}");
        let recording = &cases[case];
        let check = |label: &str, recorded_label: &str, skip: &[usize]| {
            let rows = &recorded(recording, recorded_label)["rows"];
            for (at, want) in expected(rows) {
                if skip.contains(&at) {
                    continue;
                }
                assert_eq!(
                    shown(capture.screen(label), at),
                    want,
                    "{case} {label} row {at}"
                );
            }
        };
        // The spinner's word is drawn at random (row 34).
        check("running", "running", &[34]);
        if draft.is_some() {
            check("draft", "draft", &[34]);
        }
        check("key-cc1", "key-cc1", &[]);
        let second = capture.input_times("key-cc2")[0] - capture.input_times("key-cc1")[0];
        if case == "ctrlc-turn-quick" {
            assert!(second < 800, "{case}: the second press {second} ms later");
        }
        check("cc2", "key-cc2", &[]);
        check("after", "after", &[]);
        mock.finish();
    }
}
