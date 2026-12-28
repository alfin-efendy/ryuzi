//! Keys read through the key action table on a 120x40 pseudo console (seam AS2):
//! fixtures/terminal/key-chords-120x40.json (a chord waits 3 s for its next key, and what ends
//! it), composer-model-key-120x40.json (Meta+P opens the Model picker) and
//! ctrlc-during-turn-120x40.json (Ctrl+C stops a running Turn and does not arm the exit).
//! effort-notices-120x40.json and prompt-bar-colour-120x40.json time the effort indicator on
//! row 35 around /color, /effort and the key notices.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.
#![cfg(windows)]

mod common;

use common::json::{quote, Json};
use common::mock::MockProvider;
use common::shell::{
    again, exit_by_ctrl_c_twice, fixture_rows, inverse_cells, keys, quick, raw, row, sleep, text,
    wait_for, wait_gone, Capture, Probe, Step, PRODUCT, VERSION,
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
/// first after), within 150 ms each way for the snapshots' own timing. A slow computer shows and
/// removes it late, or reads the screen late, which is an `Err`. It never does so early: that
/// fails at once.
fn shown_for(times: &[(i64, bool)], from: i64, period: i64, context: &str) -> Result<(), String> {
    let mut before = from == 0;
    let mut during = false;
    let mut after = false;
    for &(at, shown) in times {
        if at <= from - SLACK {
            assert!(!shown, "{context}: shown {at} ms after the key; {times:?}");
            before = true;
        } else if at >= from + SLACK && at <= from + period - SLACK {
            assert!(shown || !during, "{context}: gone at {at} ms; {times:?}");
            during = shown;
        } else if at >= from + period + SLACK {
            after = !shown;
        }
    }
    match before && during && after {
        true => Ok(()),
        false => Err(format!("{context}: not shown as recorded; {times:?}")),
    }
}

/// How far the times of a notice may lie from the recorded ones.
const SLACK: i64 = 150;
/// How often the notices' times are taken before one that is late counts as the shell's.
const TIMED_LAUNCHES: usize = 5;

/// Whether the launch of [`a_chord_waits_three_seconds_for_its_next_key`] showed the notice of
/// the cancelled chord, `timeout`, from 3 s after its key for 3 s, and `none` at once for 2 s.
fn chord_times(capture: &Capture, timeout: &str, none: &str) -> Result<(), String> {
    let mut times = seen(capture, "x", "x-before", 3, timeout);
    times.extend(seen(capture, "x", "x-in", 4, timeout));
    times.extend(seen(capture, "x", "x-out", 8, timeout));
    shown_for(&times, 3000, 3000, "chord timeout")?;
    let appeared = capture.snapshot_time("x-shown") - capture.input_times("x")[0];
    assert!(appeared >= 3000 - SLACK, "timeout at {appeared} ms");
    if appeared > 3000 + SLACK {
        return Err(format!("timeout at {appeared} ms"));
    }
    let mut times = seen(capture, "xk-k", "k-in", 4, none);
    times.extend(seen(capture, "xk-k", "k-out", 6, none));
    shown_for(&times, 0, 2000, "kill agents")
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
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        // Match chord-timing's 12 s window. An expired effort indicator stays gone.
        sleep("hints-go", 12_000),
        quick(keys("x", &["Ctrl+X"])),
        quick(sleep("x-wait", 2500)),
    ];
    steps.extend(polls("x-before", 100, 3));
    steps.push(quick(wait_for("x-shown", timeout)));
    steps.extend(polls("x-in", 100, 4));
    steps.push(quick(sleep("x-mid", 2000)));
    steps.extend(polls("x-out", 100, 8));
    steps.extend([
        quick(keys("xk-x", &["Ctrl+X"])),
        quick(sleep("xk-gap", 300)),
        quick(keys("xk-k", &["Ctrl+K"])),
        quick(wait_for("k-shown", none)),
    ]);
    steps.extend(polls("k-in", 100, 4));
    steps.push(quick(sleep("k-mid", 1300)));
    steps.extend(polls("k-out", 100, 6));
    steps.extend([
        quick(keys("xz-x", &["Ctrl+X"])),
        quick(sleep("xz-gap", 300)),
        keys("xz-z", &["z"]),
        wait_for("xz", "for shortcuts"),
        quick(keys("xx-1", &["Ctrl+X"])),
        quick(sleep("xx-gap-1", 300)),
        quick(keys("xx-2", &["Ctrl+X"])),
        quick(sleep("xx-gap-2", 600)),
        keys("xx-k", &["Ctrl+K"]),
        wait_for("xx", "for shortcuts"),
        text("type-draft", "abc"),
        wait_for("draft", "abc"),
        quick(keys("ce-x", &["Ctrl+X"])),
        quick(sleep("ce-gap", 300)),
        keys("ce-esc", &["Escape"]),
        wait_for("ce", "abc"),
        quick(keys("cc-x", &["Ctrl+X"])),
        quick(sleep("cc-gap", 300)),
        keys("cc-c", &["Ctrl+C"]),
        wait_for("cc", "abc"),
        quick(keys("cc2-x", &["Ctrl+X"])),
        quick(sleep("cc2-gap", 300)),
        quick(keys("cc2-c1", &["Ctrl+C"])),
        quick(sleep("cc2-gap-2", 250)),
        quick(keys("cc2-press", &["Ctrl+C"])),
        quick(wait_for("cc2-c2", "Press Ctrl-C again to exit")),
        wait_for("after", "for shortcuts"),
        text("late-text", "late kill"),
        keys("late-home", &["Home"]),
        quick(keys("late-x", &["Ctrl+X"])),
        quick(sleep("late-gap", 3500)),
        quick(wait_for("late-wait", timeout)),
        quick(keys("late-k", &["Ctrl+K"])),
        wait_for("late", timeout),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let timed_launch = |nth| {
        let (probe, ws, mock) = probe();
        let capture = launch(&probe, &ws, &mock, &steps);
        match chord_times(&capture, timeout, none) {
            Ok(()) => Some((capture, mock)),
            Err(late) => {
                assert!(nth < TIMED_LAUNCHES, "{late}");
                None
            }
        }
    };
    let (capture, mock) = (1..=TIMED_LAUNCHES).find_map(timed_launch).unwrap();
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
    assert_step(
        &capture,
        "x-shown",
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
    assert_step(
        &capture,
        "k-shown",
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
        let view = |label| {
            if run == "run-2" {
                wait_for(label, "Select model")
            } else {
                wait_for(label, "for shortcuts")
            }
        };
        let mut steps = vec![
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            raw("alt-p", key),
            view("alt-p-idle"),
            keys("down", &["Down"]),
            view("down-idle"),
            keys("escape", &["Escape"]),
            wait_for("escape-idle", "for shortcuts"),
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
        let requests = mock.finish();
        assert_eq!(requests.len(), usize::from(run == "run-2"), "{run}");
        if run == "run-2" {
            assert_eq!(requests[0]["path"].str(), "/v1/models");
        }
    }
}

/// Send both encodings through the console and compare the rows and selection after each
/// key. The kitty arrow codes are the keypad arrows in chunk-ajg1nr7c.js.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn kitty_keys_reach_the_same_handlers_as_legacy_keys() {
    let play = |kitty: bool| {
        let (probe, ws, mock) = probe();
        let mut steps = vec![wait_for("composer", "for shortcuts")];
        let mut labels = Vec::new();
        let mut key = |steps: &mut Vec<Step>, label: &str, legacy: &str, encoded: &str| {
            labels.push(label.to_owned());
            let bytes = if kitty { encoded } else { legacy };
            let expected = match label {
                "panel-left" => "No custom commands yet",
                "panel-right" => "Shortcuts",
                // Up recalls the submitted prompt. Compare both encodings on that draft
                // through the cursor moves, after the running Turn has redrawn it.
                "turn-up" | "turn-left" | "turn-right" => "❯\u{a0}Say hi.",
                "turn-esc" => "Interrupted",
                "menu-enter" => "Esc to close",
                "composer-ctrl-c" | "menu-ctrl-c" => "Press Ctrl-C again to exit",
                "panel-ctrl-c" => "Press Ctrl-C again to close",
                // A press after the hint's end is a first one: the pair then follows.
                "panel-confirm" => {
                    steps.push(raw(&format!("{label}-key"), bytes));
                    let pair = format!(r#""raw": {}"#, quote(&bytes.repeat(2)));
                    steps.push(again(wait_gone(label, "Esc to close"), &pair, 2));
                    return;
                }
                // The stopped Turn's queued prompt becomes the next one.
                "turn-ctrl-c" => {
                    steps.push(raw(&format!("{label}-key"), bytes));
                    steps.push(wait_gone(label, "Queued"));
                    return;
                }
                _ => {
                    steps.push(raw(label, bytes));
                    return;
                }
            };
            steps.push(raw(&format!("{label}-key"), bytes));
            let wait = wait_for(label, expected);
            // The hint is gone again soon.
            steps.push(match label.ends_with("-ctrl-c") {
                true => quick(wait),
                false => wait,
            });
        };
        for context in ["composer", "menu", "panel", "turn"] {
            match context {
                "menu" => steps.extend([text("filter", "/he"), wait_for("menu-open", "/help")]),
                "panel" => steps.push(wait_for("panel-open", "Esc to close")),
                "turn" => steps.extend([
                    text("prompt", "Say hi."),
                    keys("submit", &["Enter"]),
                    wait_for("running", "esc to interrupt"),
                    text("draft", "abc"),
                ]),
                _ => steps.push(text("type", "abc")),
            }
            for (name, legacy, encoded) in [
                ("down", "\x1b[B", "\x1b[57420u"),
                ("up", "\x1b[A", "\x1b[57419u"),
                ("left", "\x1b[D", "\x1b[57417u"),
                ("right", "\x1b[C", "\x1b[57418u"),
                ("backspace", "\x7f", "\x1b[127u"),
                ("tab", "\t", "\x1b[9u"),
            ] {
                key(&mut steps, &format!("{context}-{name}"), legacy, encoded);
            }
            if context == "menu" {
                steps.extend([
                    keys("clear-tab", &["Ctrl+U"]),
                    text("filter-again", "/he"),
                    wait_for("filtered", "/help"),
                ]);
            }
            if matches!(context, "composer" | "panel") {
                if context == "composer" {
                    steps.push(keys("empty", &["Ctrl+U"]));
                }
                key(&mut steps, &format!("{context}-enter"), "\r", "\x1b[13u");
            }
            // Conhost buffers a bare ESC write. The down/up pair from lone-esc-hold-120x40
            // delivers the legacy Escape byte to the parser without a following key.
            key(
                &mut steps,
                &format!("{context}-esc"),
                "\x1b[27;1;27;1;0;1_\x1b[27;1;27;0;0;1_",
                "\x1b[27u",
            );
            match context {
                "menu" => steps.extend([text("extend", "l"), wait_for("reopened", "/help")]),
                "panel" => steps.extend([
                    text("help", "/help"),
                    keys("show", &["Enter"]),
                    wait_for("help-again", "Esc to close"),
                ]),
                _ => {}
            }
            if context == "turn" {
                // Submit the draft, then queue another prompt while the new Turn runs.
                steps.extend([
                    keys("resubmit", &["Enter"]),
                    wait_for("again", "esc to interrupt"),
                    text("queue", "Next."),
                ]);
                key(&mut steps, "turn-enter", "\r", "\x1b[13u");
                steps.push(wait_for("queued", "Queued"));
            }
            key(
                &mut steps,
                &format!("{context}-ctrl-c"),
                "\x03",
                "\x1b[99;5u",
            );
            if context == "panel" {
                key(&mut steps, "panel-confirm", "\x03", "\x1b[99;5u");
            }
            if context == "turn" {
                steps.push(wait_for("replacement", "esc to interrupt"));
                steps.push(keys("stop-replacement", &["Escape"]));
            } else {
                steps.push(wait_for(&format!("{context}-idle"), "for shortcuts"));
            }
            if context == "menu" {
                steps.extend([text("choose", "/he"), wait_for("choice", "/help")]);
                key(&mut steps, "menu-enter", "\r", "\x1b[13u");
            }
        }
        steps.extend(exit_by_ctrl_c_twice());
        let capture = launch(&probe, &ws, &mock, &steps);
        assert_eq!(capture.exit_code(), 0);
        mock.finish();
        (capture, labels)
    };
    let (legacy, labels) = play(false);
    let (kitty, _) = play(true);
    for label in labels {
        let left = legacy.screen(&label);
        let right = kitty.screen(&label);
        assert_eq!(inverse_cells(left), inverse_cells(right), "{label}");
        // Skip the header path, spinner, and timed effort indicator.
        for at in (6..40).filter(|&at| at != 34 && at != 35) {
            assert_eq!(shown(left, at), shown(right, at), "{label} row {at}");
        }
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
            steps.push(text("type-draft", draft));
            steps.push(wait_for("draft", draft));
        }
        steps.extend([
            quick(keys("press-cc1", &["Ctrl+C"])),
            quick(wait_for(
                "key-cc1",
                if draft.is_some() {
                    "Interrupted"
                } else {
                    "❯\u{a0}Say hi."
                },
            )),
            quick(sleep("cc-gap", gap)),
            quick(keys("key-cc2", &["Ctrl+C"])),
            quick(wait_for("cc2", "Press Ctrl-C again to exit")),
            wait_for("after", "for shortcuts"),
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
        let second = capture.input_times("key-cc2")[0] - capture.input_times("press-cc1")[0];
        if case == "ctrlc-turn-quick" {
            assert!(second < 800, "{case}: the second press {second} ms later");
        }
        check("cc2", "key-cc2", &[]);
        check("after", "after", &[]);
        mock.finish();
    }
}

fn notice_launch(mut steps: Vec<Step>) -> Capture {
    let (probe, ws, mock) = probe();
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_coloured(
        &["--model", MODEL],
        &ws,
        (120, 40),
        &steps,
        &[("ANTHROPIC_BASE_URL", mock.base_url())],
    );
    assert_eq!(capture.exit_code(), 0);
    assert!(mock.finish().is_empty());
    capture
}

/// Compare row 35 including its padding and the visible styles of all 120 cells.
fn assert_notice(capture: &Capture, label: &str, frame: &Json) {
    let screen = capture.screen(label);
    let expected = frame["rows"].get("35").map_or("", Json::str);
    assert_eq!(row(screen, 35), expected, "{label}");
    let mut styles = vec![""; 120];
    for run in frame["styles"].array() {
        if run[0].integer() == 35 {
            styles[run[1].integer() as usize..run[2].integer() as usize].fill(run[3].str());
        }
    }
    for (column, ch) in expected
        .chars()
        .chain(std::iter::repeat(' '))
        .take(120)
        .enumerate()
    {
        if ch == ' ' {
            styles[column] = "";
        }
    }
    assert_eq!(common::shell::cell_styles(screen, 35), styles, "{label}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn effort_notice_during_color_commands() {
    let color = common::fixture("terminal/prompt-bar-colour-120x40.json");
    let frames = &common::fixture("terminal/effort-notices-120x40.json")["frames"];
    let medium = frames["medium"]["rows"]["35"].str().trim();
    let high = frames["high"]["rows"]["35"].str().trim();
    let capture = notice_launch(vec![
        wait_for("start", medium),
        raw("set-red", "/color red\r"),
        wait_for("red", "Session color set to: red"),
        raw("set-blue", "/color blue\r"),
        wait_for("blue-answer", "Session color set to: blue"),
        common::shell::wait_gone("blue", medium),
        raw("open", "/effort\r"),
        wait_for("panel", "Effort"),
        keys("apply", &["Right", "Enter"]),
        wait_for("applied", high),
        common::shell::wait_gone("expired", high),
    ]);
    assert_notice(&capture, "start", &color["start"]);
    assert_notice(&capture, "red", &color["colors"][0]);
    assert_notice(&capture, "blue-answer", &frames["medium"]);
    assert_notice(&capture, "blue", &color["colors"][1]);
    assert_notice(&capture, "applied", &frames["panel-high"]);
    assert_notice(&capture, "expired", &frames["panel-blank"]);

    let capture = notice_launch(vec![
        wait_for("start", medium),
        raw("level", "/effort high\r"),
        wait_for("changed", high),
        raw("again", "/color red\r"),
        wait_for("after-color", "Session color set to: red"),
        common::shell::wait_gone("gone", high),
    ]);
    assert_notice(&capture, "changed", &frames["high"]);
    assert_notice(&capture, "after-color", &frames["high"]);
    assert_notice(&capture, "gone", &frames["blank"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn effort_notice_returns_without_input_after_key_feedback() {
    let frames = &common::fixture("terminal/effort-notices-120x40.json")["frames"];
    let medium = frames["medium"]["rows"]["35"].str().trim();
    let timeout = frames["timeout"]["rows"]["35"].str().trim();
    let none = frames["noneRunning"]["rows"]["35"].str().trim();
    for replace in [false, true] {
        let mut steps = vec![
            wait_for("start", medium),
            quick(keys("prefix", &["Ctrl+X"])),
            wait_for("timeout", timeout),
        ];
        if replace {
            // Overlap the last part of the timeout and cross its old deadline.
            steps.extend([
                sleep("overlap", 1350),
                keys("kill", &["Ctrl+X", "Ctrl+K"]),
                wait_for("replacement", none),
            ]);
        }
        steps.extend([
            wait_for("restored", medium),
            common::shell::wait_gone("gone", medium),
        ]);
        let capture = notice_launch(steps);
        assert_notice(&capture, "start", &frames["medium"]);
        assert_notice(&capture, "timeout", &frames["timeout"]);
        if replace {
            assert_notice(&capture, "replacement", &frames["noneRunning"]);
        }
        assert_notice(&capture, "restored", &frames["medium"]);
        assert_notice(&capture, "gone", &frames["blank"]);
        let duration = capture.snapshot_time("gone") - capture.snapshot_time("restored");
        assert!(
            (9500..=10500).contains(&duration),
            "restored for {duration} ms"
        );
    }
}

/// fixtures/settings/settings-key-order-and-detailed-view-120x40.json, detailed-ctrlc-draft.
/// With only a draft there is nothing to collapse. Both Ctrl+E presses leave the detailed
/// transcript unchanged. Esc, q and Ctrl+C each return to the composer with the draft kept.
/// Ryuzi's detailed footer is a prefix of the recorded one. The composer footer varies by mode.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_e_keeps_the_draft_only_view_and_esc_q_or_ctrl_c_restores_the_composer() {
    const FOOTER: &str = "  Showing detailed transcript · ctrl+o to toggle";
    let fixture = common::fixture("settings/settings-key-order-and-detailed-view-120x40.json");
    let screens = &fixture["screens"];
    let rows = |name: &str| -> Vec<(usize, String)> {
        expected(&screens[name]["rows"])
            .into_iter()
            .map(|(at, text)| (at, text.replace("{boxRule}", &"─".repeat(120))))
            .collect()
    };
    let (probe, ws, mock) = probe();
    let mut steps = vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        text("type", "c09 draft"),
        wait_for("typed", "c09 draft"),
    ];
    for (key, leave) in [("esc", keys("esc", &["Esc"])), ("q", text("q", "q"))] {
        steps.extend([
            keys(&format!("{key}-ctrl-o"), &["Ctrl+O"]),
            wait_for(&format!("{key}-detailed"), "Showing detailed transcript"),
        ]);
        if key == "esc" {
            steps.extend([keys("ctrl-e-1", &["Ctrl+E"]), keys("ctrl-e-2", &["Ctrl+E"])]);
        }
        steps.extend([leave, wait_for(&format!("{key}-after"), "c09 draft")]);
    }
    steps.extend([
        keys("ctrl-c-ctrl-o", &["Ctrl+O"]),
        wait_for("ctrl-c-detailed", "Showing detailed transcript"),
        keys("ctrl-c", &["Ctrl+C"]),
        wait_for("ctrl-c-after", "c09 draft"),
        // The first Ctrl+C's exit window (800 ms) passes before the session ends.
        sleep("window", 1000),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let capture = launch(&probe, &ws, &mock, &steps);
    assert_eq!(capture.exit_code(), 0);
    let composer: Vec<_> = rows("draftTyped")
        .into_iter()
        .filter(|(at, _)| *at < 39)
        .collect();
    let detailed = rows("draftDetailed");
    assert!(detailed[1].1.starts_with(FOOTER), "{detailed:?}");
    for (at, want) in &composer {
        assert_eq!(&shown(capture.screen("typed"), *at), want, "typed row {at}");
    }
    let typed_footer = shown(capture.screen("typed"), 39);
    for key in ["esc", "q", "ctrl-c"] {
        let open = capture.screen(&format!("{key}-detailed"));
        assert_eq!(shown(open, 38), detailed[0].1, "{key}: detailed row 38");
        assert_eq!(shown(open, 39), FOOTER, "{key}: detailed row 39");
        assert!(!open["rows"]
            .strings()
            .iter()
            .any(|row| row.contains("c09 draft")));
        let after = capture.screen(&format!("{key}-after"));
        for (at, want) in rows("draftAfterCtrlC") {
            if at < 39 {
                assert_eq!(&shown(after, at), &want, "{key}: after row {at}");
            }
        }
        if key != "ctrl-c" {
            assert_eq!(shown(after, 39), typed_footer, "{key}: no exit hint");
        }
    }
    for label in ["ctrl-e-1", "ctrl-e-2"] {
        assert_eq!(
            capture.screen(label)["rows"],
            capture.screen("esc-detailed")["rows"],
            "{label}"
        );
    }
    assert!(mock.finish().is_empty(), "no request");
}

#[path = "terminal_keybindings/file.rs"]
mod file;
