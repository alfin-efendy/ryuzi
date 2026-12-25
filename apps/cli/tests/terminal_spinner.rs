//! The spinner row and the tip row of a running Turn at 120x40 on a Windows pseudo console,
//! driven through `tools/conpty-capture` (seam AS2) against `tools/mock-provider`, whose stream
//! is held and released one event at a time: fixtures/terminal/turn-spinner-row-120x40.json (the
//! spinner row's states, and the tip row of a Turn older than 30 s) and
//! fixtures/terminal/spinner-settings-120x40.json (the verbs and tips that `spinnerVerbs`,
//! `spinnerTipsEnabled` and `spinnerTipsOverride` set), and
//! fixtures/terminal/spinner-token-count-120x40.json (what the row, and an agent's rows, count
//! and say while a reply streams).
//!
//! The glyph, the verb and the elapsed numbers are normalized as the fixtures say; the verb is
//! checked on its own and the numbers against the snapshot's time. The composer's rows (36 to
//! 39, ADR 0018), the effort row 35, the header and the completion row (f05-turns-and-streaming)
//! are left out. The comparator's stall row and the redraw its end brings are
//! f05-turns-and-streaming's: while Ryuzi draws none, only the spinner row is compared in the
//! states after it.
//!
//! It builds and runs `tools/conpty-capture`, so it runs only when asked for:
//! `cargo test --test terminal_spinner -- --ignored --test-threads=1`.

#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    keys, post, quick, resize, row, sleep, terminate, text, wait_exit, wait_for, Capture, Probe,
    Step, PRODUCT, VERSION,
};
use regex::Regex;
use serde_json::{json, Value};

const SIZE: (usize, usize) = (120, 40);
const MODEL: &str = "claude-opus-5-5";
/// The spinner's glyphs in their order; it plays them forward, then back.
const FRAMES: [char; 6] = ['·', '✢', '*', '✶', '✻', '✽'];
/// The rows turn-spinner-row-120x40.json records above the composer, and the rows
/// spinner-settings-120x40.json records.
const TURN_ROWS: std::ops::RangeInclusive<usize> = 5..=34;
const SETTINGS_ROWS: std::ops::RangeInclusive<usize> = 30..=34;

/// A mock that holds the main request's stream of `reply` until the test releases its events.
fn held_mock(probe: &Probe, reply: &str) -> MockProvider {
    let plan = format!("reply:{reply}");
    MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--reply",
            "ok",
            "--manual-ticks",
            "--target-model",
            MODEL,
            "--respond",
            &plan,
        ],
    )
}

/// A shell in fresh probe directories pointed at `mock`, launched with `args` and run through
/// `steps` with `extra` added to its environment.
fn launch(
    probe: &Probe,
    mock: &MockProvider,
    args: &[&str],
    steps: &[Step],
    extra: &[(&'static str, String)],
) -> Capture {
    let workspace = probe.dir("ws");
    if !probe.global_state_path().exists() {
        probe.seed_profile(&[&workspace]);
    }
    let mut environment = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    environment.extend(extra.iter().cloned());
    let capture = probe.launch_with(args, &workspace, SIZE, steps, &environment);
    assert_eq!(capture.exit_code(), 0);
    capture
}

/// The composer, then the prompt sent at the step `enter`.
fn send() -> Vec<Step> {
    vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 500),
        text("type", "Say hello."),
        sleep("typed", 300),
        quick(keys("enter", &["Enter"])),
    ]
}

fn tick(mock: &MockProvider, label: &str, n: usize) -> Step {
    quick(post(
        label,
        &format!("{}/__mock/tick?n={n}", mock.base_url()),
    ))
}

fn exit() -> [Step; 2] {
    // Waiting for quiet output between presses can outlast the 800 ms exit window.
    [
        common::shell::keys_apart("exit-pair", &["Ctrl+C", "Ctrl+C"], 300),
        wait_exit("exit"),
    ]
}

/// Milliseconds from the Enter that sent the prompt to the snapshot of step `label`.
fn after_enter(capture: &Capture, label: &str) -> i64 {
    capture.snapshot_time(label) - capture.input_times("enter").last().unwrap()
}

/// A spinner row as the fixtures write it: the glyph as `{frame}`, `verb` as `shown`, and the
/// elapsed numbers as `{s}` and `{m}`. Checks the verb, and the numbers against `ms`, the
/// snapshot's time after Enter, within a second and a half each way. Other rows are unchanged.
fn normalized(text: &str, verb: &str, shown: &str, ms: i64, context: &str) -> String {
    let spinner = Regex::new(r"^(.) (.+?)…(?: \((?:(\d+)m )?(\d+)s(.*)\))?$").unwrap();
    let Some(parts) = spinner.captures(text) else {
        return text.to_owned();
    };
    let glyph = parts[1].chars().next().unwrap();
    assert!(FRAMES.contains(&glyph), "{context}: glyph {text:?}");
    assert_eq!(&parts[2], verb, "{context}: verb in {text:?}");
    let Some(seconds) = parts.get(4) else {
        return format!("{{frame}} {shown}…");
    };
    let minutes = parts
        .get(3)
        .map_or(0, |m| m.as_str().parse::<i64>().unwrap());
    let shown_ms = (minutes * 60 + seconds.as_str().parse::<i64>().unwrap()) * 1000;
    assert!(
        (shown_ms - ms).abs() <= 1500,
        "{context}: {text:?} at {ms} ms after Enter"
    );
    let elapsed = if parts.get(3).is_some() {
        "{m}m {s}s"
    } else {
        "{s}s"
    };
    format!("{{frame}} {shown}… ({elapsed}{})", &parts[5])
}

/// The fixture's text of a row with Ryuzi's name in the tip.
fn expected_text(text: &str) -> String {
    text.replace("interrupting Claude", &format!("interrupting {PRODUCT}"))
}

/// Compares `compared` rows of the step `label`'s screen with a fixture state's `rows`: each listed
/// row as written once normalized, every other one blank. `skip` rows are not compared.
fn assert_state(
    capture: &Capture,
    label: &str,
    compared: std::ops::RangeInclusive<usize>,
    rows: &Json,
    (verb, shown): (&str, &str),
    skip: &[usize],
    context: &str,
) {
    let context = format!("{context} {label}");
    let screen = capture.screen(label);
    let ms = after_enter(capture, label);
    let Json::Object(expected) = rows else {
        panic!("{context}: rows")
    };
    for index in compared.filter(|index| !skip.contains(index)) {
        let want = expected
            .iter()
            .find(|(row, _)| row.parse::<usize>().unwrap() == index)
            .map_or(String::new(), |(_, text)| expected_text(text.str()));
        let got = normalized(&row(screen, index), verb, shown, ms, &context);
        assert_eq!(got, want, "{context}: row {index} at {ms} ms");
    }
}

/// The spinner row of a fixture state, and Ryuzi's spinner row in the step `label`'s screen: only
/// these are compared, wherever each stands, for a state the comparator reached through its stall
/// row. No tip row is drawn there.
fn assert_spinner_only(capture: &Capture, label: &str, rows: &Json, context: &str) {
    let context = format!("{context} {label}");
    let Json::Object(expected) = rows else {
        panic!("{context}: rows")
    };
    let want = expected
        .iter()
        .map(|(_, text)| text.str())
        .find(|text| text.starts_with("{frame}"))
        .unwrap_or_else(|| panic!("{context}: no spinner row"));
    let screen = capture.screen(label);
    let ms = after_enter(capture, label);
    let got = normalized(&row(screen, 34), "Working", "{verb}", ms, &context);
    assert_eq!(got, want, "{context} at {ms} ms");
    assert_eq!(row(screen, 33), "", "{context}: row 33");
}

/// The spinner and tip rows are gone once the reply ends; the completion row is f05's.
fn assert_ended(capture: &Capture, label: &str, completion: usize, context: &str) {
    let screen = capture.screen(label);
    for index in 30..=34 {
        if index != completion {
            assert_eq!(row(screen, index), "", "{context} {label}: row {index}");
        }
    }
}

fn variant<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["variants"]
        .array()
        .iter()
        .find(|variant| variant["variant"].str() == name)
        .unwrap_or_else(|| panic!("no variant {name}"))
}

/// turn-spinner-row-120x40.json, stream-order: the spinner row with no suffix until the first
/// text delta, then the received text's length in tokens, the reply drawn at content_block_stop
/// with the spinner row staying, and both gone at message_stop. The glyph moves only to a
/// neighbour in its order between snapshots closer than one of Ryuzi's frames.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn spinner_row_stream_order() {
    let fixture = common::fixture("terminal/turn-spinner-row-120x40.json");
    let variant = variant(&fixture, "stream-order");
    let states = variant["states"].array();
    let probe = Probe::new();
    let mock = held_mock(&probe, variant["replyUtf8"].str());
    let mut steps = send();
    steps.push(quick(sleep("held", 1500)));
    for n in 0..40 {
        steps.push(quick(sleep(&format!("frame-{n}"), 40)));
    }
    let events = [
        ("e0-message_start", 1),
        ("e1-block_start", 1),
        ("e2-delta1", 2),
        ("e3-delta2", 3),
        ("e4-delta3", 4),
        ("e5-block_stop", 5),
        ("e6-message_delta", 5),
        ("e7-message_stop", 6),
    ];
    for (label, _) in events {
        steps.push(tick(&mock, &format!("tick-{label}"), 1));
        steps.push(quick(sleep(label, 1000)));
    }
    steps.push(sleep("final", 1500));
    steps.extend(exit());
    let capture = launch(&probe, &mock, &[], &steps, &[]);
    let context = "stream-order";

    let glyphs: Vec<(i64, usize)> = (0..40)
        .map(|n| {
            let label = format!("frame-{n}");
            let text = row(capture.screen(&label), 34);
            let glyph = text.chars().next().unwrap_or(' ');
            let index = FRAMES
                .iter()
                .position(|frame| *frame == glyph)
                .unwrap_or_else(|| panic!("{context} {label}: {text:?}"));
            (capture.snapshot_time(&label), index)
        })
        .collect();
    for pair in glyphs.windows(2) {
        let ((before, from), (after, to)) = (pair[0], pair[1]);
        if after - before < 100 {
            assert!(from.abs_diff(to) <= 1, "{context}: {glyphs:?}");
        }
    }
    let mut seen: Vec<usize> = glyphs.iter().map(|(_, index)| *index).collect();
    seen.sort();
    seen.dedup();
    assert!(seen.len() >= 4, "{context}: {glyphs:?}");

    assert_state(
        &capture,
        "held",
        TURN_ROWS,
        &states[1]["rows"],
        ("Working", "{verb}"),
        &[],
        context,
    );
    for (label, state) in events {
        if state < 6 {
            let rows = &states[state]["rows"];
            assert_state(
                &capture,
                label,
                TURN_ROWS,
                rows,
                ("Working", "{verb}"),
                &[],
                context,
            );
        }
    }
    for label in ["e7-message_stop", "final"] {
        let rows = &states[6]["rows"];
        assert_state(
            &capture,
            label,
            TURN_ROWS,
            rows,
            ("Working", "{verb}"),
            &[10],
            context,
        );
        assert_ended(&capture, label, 10, context);
    }
}

/// turn-spinner-row-120x40.json, held-after-first-delta: with a text delta at 3 s the suffix
/// shows at once; no tip row from 30 s to 45 s with no redraw, nor after the second delta;
/// content_block_stop draws the reply, and the tip row with the spinner row one row up, until
/// message_stop.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn spinner_row_and_tip_after_a_held_delta() {
    let fixture = common::fixture("terminal/turn-spinner-row-120x40.json");
    let variant = variant(&fixture, "held-after-first-delta");
    let states = variant["states"].array();
    let probe = Probe::new();
    let mock = held_mock(&probe, variant["replyUtf8"].str());
    let mut steps = send();
    steps.extend([
        quick(sleep("waited", 3000)),
        tick(&mock, "tick-e0-e2", 3),
        quick(sleep("p-0", 500)),
        quick(sleep("q-37", 40_500)),
    ]);
    let events = [
        ("e3-delta2", 2),
        ("e4-block_stop", 3),
        ("e5-message_delta", 3),
        ("e6-message_stop", 4),
    ];
    for (label, _) in events {
        steps.push(tick(&mock, &format!("tick-{label}"), 1));
        steps.push(quick(sleep(label, 1000)));
    }
    steps.push(sleep("final", 1500));
    steps.extend(exit());
    let capture = launch(&probe, &mock, &[], &steps, &[]);
    let context = "held-after-first-delta";

    let q = after_enter(&capture, "q-37");
    assert!((30_500..45_000).contains(&q), "{context}: q-37 at {q} ms");
    for label in ["p-0", "q-37"] {
        assert_state(
            &capture,
            label,
            TURN_ROWS,
            &states[1]["rows"],
            ("Working", "{verb}"),
            &[],
            context,
        );
    }
    for (label, state) in events {
        let skip: &[usize] = if state == 4 { &[10] } else { &[] };
        let rows = &states[state]["rows"];
        assert_state(
            &capture,
            label,
            TURN_ROWS,
            rows,
            ("Working", "{verb}"),
            skip,
            context,
        );
    }
    assert_ended(&capture, "final", 10, context);
}

/// turn-spinner-row-120x40.json, held-before-first-event: no suffix up to 16 s, '({s}s)' after
/// it, no tip row before a redraw, the minute form from a minute on, the token count from the
/// first delta, and the reply with the tip row at content_block_stop. The stall row at 45 s and
/// the tip row its end brings are f05-turns-and-streaming's (stall-row-120x40.json): from there
/// to content_block_stop only the spinner row is compared.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn spinner_row_held_before_the_first_event() {
    let fixture = common::fixture("terminal/turn-spinner-row-120x40.json");
    let variant = variant(&fixture, "held-before-first-event");
    let states = variant["states"].array();
    let stall = states[3]["rows"]["34"].str();
    assert!(stall.contains("Waiting for API response"), "{stall}");
    let probe = Probe::new();
    let mock = held_mock(&probe, variant["replyUtf8"].str());
    let mut steps = send();
    steps.extend([
        quick(sleep("a-0", 500)),
        quick(sleep("a-30", 15_000)),
        quick(sleep("a-31", 1_500)),
        quick(sleep("a-86", 27_000)),
        tick(&mock, "tick-e0", 1),
        quick(sleep("b-0", 500)),
        quick(sleep("c-2", 16_800)),
        tick(&mock, "tick-e1-e2", 2),
        quick(sleep("d-0", 500)),
    ]);
    let events = [
        ("e3-delta2", 7),
        ("e4-block_stop", 8),
        ("e5-message_delta", 8),
        ("e6-message_stop", 9),
    ];
    for (label, _) in events {
        steps.push(tick(&mock, &format!("tick-{label}"), 1));
        steps.push(quick(sleep(label, 1000)));
    }
    steps.push(sleep("final", 1500));
    steps.extend(exit());
    let capture = launch(&probe, &mock, &[], &steps, &[]);
    let context = "held-before-first-event";

    for (label, window) in [
        ("a-30", 0..16_000),
        ("a-31", 16_100..30_000),
        ("a-86", 30_500..45_000),
        ("c-2", 60_700..66_000),
    ] {
        let ms = after_enter(&capture, label);
        assert!(window.contains(&ms), "{context}: {label} at {ms} ms");
    }
    for (label, state) in [("a-0", 1), ("a-30", 1), ("a-31", 2), ("a-86", 2)] {
        let rows = &states[state]["rows"];
        assert_state(
            &capture,
            label,
            TURN_ROWS,
            rows,
            ("Working", "{verb}"),
            &[],
            context,
        );
    }
    for (label, state) in [("b-0", 4), ("c-2", 5), ("d-0", 6), ("e3-delta2", 7)] {
        assert_spinner_only(&capture, label, &states[state]["rows"], context);
    }
    for (label, state) in &events[1..] {
        let skip: &[usize] = if *state == 9 { &[10] } else { &[] };
        let rows = &states[*state]["rows"];
        assert_state(
            &capture,
            label,
            TURN_ROWS,
            rows,
            ("Working", "{verb}"),
            skip,
            context,
        );
    }
    assert_ended(&capture, "final", 10, context);
}

/// The verbs Ryuzi picks from under a `spinnerVerbs` setting: a `replace` list that is not empty
/// is the whole list; otherwise the default verbs, which Ryuzi has none of, followed by the
/// setting's; and `Working` when that list is empty.
fn ryuzi_verbs(settings: &Json) -> Vec<String> {
    let verbs = settings
        .get("spinnerVerbs")
        .and_then(|setting| setting.get("verbs"))
        .map(Json::strings)
        .unwrap_or_default();
    match verbs.is_empty() {
        true => vec!["Working".to_owned()],
        false => verbs,
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn settings_verbs_replace() {
    spinner_settings("verbs-replace");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn settings_verbs_append() {
    spinner_settings("verbs-append");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn settings_verbs_empty() {
    spinner_settings("verbs-empty");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn settings_tips_disabled() {
    spinner_settings("tips-disabled");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn settings_tips_string() {
    spinner_settings("tips-string");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn settings_tips_object() {
    spinner_settings("tips-object");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn settings_tips_exclude() {
    spinner_settings("tips-exclude");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn settings_tips_label() {
    spinner_settings("tips-label");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn settings_tips_label_default() {
    spinner_settings("tips-label-default");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn settings_tips_file() {
    spinner_settings("tips-file");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn settings_tips_btw_used() {
    spinner_settings("tips-btw-used");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn settings_tips_forced() {
    spinner_settings("tips-forced");
}

/// A variant's settings in the user settings file, its seeded files under the probe's home (and
/// under the workspace for `<run>\ws\`), the profile seeded with its seeded state, and its
/// variables under Ryuzi's names (ADR 0004), which are returned.
fn prepare(probe: &Probe, variant: &Json) -> Vec<(&'static str, String)> {
    probe.write_settings(&variant["settings"].to_text());
    let workspace = probe.dir("ws");
    if let Some(Json::Object(files)) = variant.get("seededFiles") {
        for (path, content) in files {
            let file = match path.strip_prefix(r"<run>\ws\") {
                Some(file) => workspace.join(file),
                None => probe.home.join(
                    path.strip_prefix(r"<run>\")
                        .expect("a file of the run's home"),
                ),
            };
            std::fs::write(file, content.to_text()).unwrap();
        }
    }
    probe.seed_profile(&[&workspace]);
    if let Some(Json::Object(seeded)) = variant.get("seededState") {
        probe.edit_global_state(|members| members.extend(seeded.iter().cloned()));
    }
    let mut extra = Vec::new();
    if let Some(Json::Object(env)) = variant.get("env") {
        for (name, value) in env {
            let name = match name.as_str() {
                "CLAUDE_CODE_FORCE_TIP_ID" => "RYUZI_FORCE_TIP_ID",
                other => panic!("{other} has no Ryuzi name here"),
            };
            extra.push((name, value.str().to_owned()));
        }
    }
    extra
}

/// The tip members of the global state file after exit, as a variant's first run left them.
fn assert_tip_history(probe: &Probe, variant: &Json, name: &str) {
    let state = probe.global_state();
    for key in ["tipsHistory", "tipLifetimeShownCounts"] {
        assert_eq!(
            state.get(key).unwrap_or(&Json::Null),
            &variant["globalStateAfter"]["r1"][key],
            "{name}: {key} after exit"
        );
    }
}

/// spinner-settings-120x40.json, one variant: its settings in the user settings file, its
/// seeded files and state, and its variables under Ryuzi's names (ADR 0004). The spinner row
/// before 16 s and after it, then, after a resize past 30 s draws the Turn's rows again, the
/// tip row the variant records or none, and both gone after the reply.
fn spinner_settings(name: &str) {
    let fixture = common::fixture("terminal/spinner-settings-120x40.json");
    let variant = variant(&fixture, name);
    let states = variant["states"].array();
    let settings = &variant["settings"];
    let probe = Probe::new();
    let extra = prepare(&probe, variant);
    let mock = held_mock(&probe, "Hello there.");
    let mut steps = send();
    steps.extend([
        quick(sleep("early", 3_000)),
        quick(sleep("timer", 14_500)),
        quick(sleep("before-resize", 12_800)),
        quick(resize("narrower", SIZE.0, SIZE.1 - 1)),
        quick(sleep("narrower-idle", 300)),
        quick(resize("restored", SIZE.0, SIZE.1)),
        quick(sleep("redrawn", 1_000)),
        tick(&mock, "release", 20),
        wait_for("replied", "Hello there."),
        sleep("final", 1_000),
    ]);
    steps.extend(exit());
    let capture = launch(&probe, &mock, &[], &steps, &extra);

    let verbs = ryuzi_verbs(settings);
    let text = row(capture.screen("early"), 34);
    let verb = text
        .split_once(' ')
        .and_then(|(_, rest)| rest.split_once('…'))
        .map(|(verb, _)| verb)
        .unwrap_or_else(|| panic!("{name}: no spinner row: {text:?}"));
    assert!(
        verbs.iter().any(|v| v == verb),
        "{name}: {verb:?} not in {verbs:?}"
    );
    let literal = states[0]["rows"]["34"].str();
    let shown = match literal.contains("{verb}") {
        true => "{verb}",
        false => verb,
    };
    for (label, window) in [
        ("early", 1_000..15_000),
        ("timer", 16_500..30_000),
        ("redrawn", 30_700..40_000),
    ] {
        let ms = after_enter(&capture, label);
        assert!(window.contains(&ms), "{name}: {label} at {ms} ms");
    }
    let last = states.len() - 1;
    assert_eq!(states[last]["rows"], Json::Object(Vec::new()), "{name}");
    for (label, state) in [("early", 0), ("timer", 1), ("redrawn", last - 1)] {
        assert_state(
            &capture,
            label,
            SETTINGS_ROWS,
            &states[state]["rows"],
            (verb, shown),
            &[],
            name,
        );
    }
    assert_ended(&capture, "final", usize::MAX, name);
    assert_tip_history(&probe, variant, name);
}

/// A mock that answers the main requests with `replies` in order, each held until the test
/// releases its events.
fn replies_mock(probe: &Probe, replies: &[&str]) -> MockProvider {
    let plans: Vec<String> = replies
        .iter()
        .map(|reply| format!("reply:{reply}"))
        .collect();
    let mut args = vec!["--reply", "ok", "--manual-ticks", "--target-model", MODEL];
    for plan in &plans {
        args.extend(["--respond", plan.as_str()]);
    }
    MockProvider::start_with(&probe.dir("mock"), &args)
}

/// The events of a reply of two words: message_start, content_block_start, one delta a word,
/// content_block_stop, message_delta and message_stop.
const TWO_WORD_EVENTS: usize = 7;

/// The first prompt, its reply `reply` released at once and awaited, then the recording's 3 s
/// before the next prompt, whose screen is the step `between`.
fn quick_turn(mock: &MockProvider, reply: &str, between: &str) -> Vec<Step> {
    vec![
        text("type-1", "Say hello."),
        sleep("typed-1", 300),
        quick(keys("enter-1", &["Enter"])),
        tick(mock, "release-1", TWO_WORD_EVENTS),
        wait_for("replied-1", reply),
        quick(sleep(between, 3_000)),
    ]
}

/// The next prompt, sent at the step `enter` and `suffix` (`enter` alone is the time origin of
/// `after_enter`).
fn next_prompt(prompt: &str, suffix: &str) -> Vec<Step> {
    vec![
        text(&format!("type{suffix}"), prompt),
        sleep(&format!("typed{suffix}"), 300),
        quick(keys(&format!("enter{suffix}"), &["Enter"])),
    ]
}

fn start() -> Vec<Step> {
    vec![
        wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
        sleep("idle", 500),
    ]
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn next_turn_tip_string() {
    next_turn_tip("two-string");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn next_turn_tip_object() {
    next_turn_tip("two-object");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn next_turn_tip_file() {
    next_turn_tip("two-file");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn next_turn_tip_file_from_the_settings_option() {
    next_turn_tip("two-flag-file");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn next_turn_tip_priority() {
    next_turn_tip("two-priority");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn next_turn_tip_forced_id() {
    next_turn_tip("two-forced-low");
}

/// spinner-settings-120x40.json, a two-Turn variant, launched with its arguments: the first
/// reply at once, nothing of the tip between the Turns, then in the second Turn the tip picked
/// when the first ended, with its label, from its start, after 16 s and after a resize past
/// 30 s, gone with the reply; the tip history after exit as recorded.
fn next_turn_tip(name: &str) {
    let fixture = common::fixture("terminal/spinner-settings-120x40.json");
    let variant = variant(&fixture, name);
    let states = variant["states"].array();
    let probe = Probe::new();
    let extra = prepare(&probe, variant);
    let mock = replies_mock(&probe, &["Hello there.", "Goodbye now."]);
    let mut steps = start();
    steps.extend(quick_turn(&mock, "Hello there.", "between"));
    steps.extend(next_prompt("Say it again.", ""));
    steps.extend([
        quick(sleep("early", 3_000)),
        quick(sleep("timer", 14_500)),
        quick(sleep("before-resize", 12_800)),
        quick(resize("narrower", SIZE.0, SIZE.1 - 1)),
        quick(sleep("narrower-idle", 300)),
        quick(resize("restored", SIZE.0, SIZE.1)),
        quick(sleep("redrawn", 1_000)),
        tick(&mock, "release", TWO_WORD_EVENTS),
        wait_for("replied", "Goodbye now."),
        sleep("final", 1_000),
    ]);
    steps.extend(exit());
    let args: Vec<&str> = variant
        .get("argv")
        .map(|argv| argv.array().iter().map(Json::str).collect())
        .unwrap_or_default();
    let capture = launch(&probe, &mock, &args, &steps, &extra);

    let between = capture.screen("between");
    for index in SETTINGS_ROWS {
        let want = variant["betweenTurns"]["r1"]
            .get(&index.to_string())
            .map_or(String::new(), |text| text.str().to_owned());
        assert_eq!(row(between, index), want, "{name} between: row {index}");
    }
    for (label, window) in [
        ("early", 1_000..15_000),
        ("timer", 16_500..30_000),
        ("redrawn", 30_700..40_000),
    ] {
        let ms = after_enter(&capture, label);
        assert!(window.contains(&ms), "{name}: {label} at {ms} ms");
    }
    let last = states.len() - 1;
    assert_eq!(states[last]["rows"], Json::Object(Vec::new()), "{name}");
    for (label, state) in [("early", 0), ("timer", 1), ("redrawn", last - 1)] {
        assert_state(
            &capture,
            label,
            SETTINGS_ROWS,
            &states[state]["rows"],
            ("Working", "{verb}"),
            &[],
            name,
        );
    }
    assert_ended(&capture, "final", usize::MAX, name);
    assert_tip_history(&probe, variant, name);
}

/// spinner-settings-120x40.json, cooldown-launches: a tip of `cooldownSessions` 1 shows in the
/// second Turn of a launch, not in its third (shown at this startup), and again in the second
/// Turn of the next launch on the same profile; the history after the second launch as
/// recorded. Each held Turn is compared at its first state, then released.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn next_turn_tip_cooldown_across_launches() {
    let name = "cooldown-launches";
    let fixture = common::fixture("terminal/spinner-settings-120x40.json");
    let variant = variant(&fixture, name);
    let held = variant["heldTurns"].array();
    let probe = Probe::new();
    let extra = prepare(&probe, variant);
    let mock = replies_mock(
        &probe,
        &[
            "Hello there.",
            "Goodbye now.",
            "Third reply.",
            "Hello there.",
            "Fifth reply.",
        ],
    );
    let held_turn = |label: &str, suffix: &str, prompt: &str, reply: &str| {
        let mut steps = next_prompt(prompt, suffix);
        steps.extend([
            quick(sleep(label, 3_000)),
            tick(&mock, &format!("release-{label}"), TWO_WORD_EVENTS),
            wait_for(&format!("replied-{label}"), reply),
        ]);
        steps
    };
    let mut one = start();
    one.extend(quick_turn(&mock, "Hello there.", "between-1"));
    one.extend(held_turn("turn-2", "", "Say it again.", "Goodbye now."));
    one.push(quick(sleep("between-2", 3_000)));
    one.extend(held_turn("turn-3", "-3", "Once more.", "Third reply."));
    one.extend(exit());
    let mut two = start();
    two.extend(quick_turn(&mock, "Hello there.", "between-1"));
    two.extend(held_turn("turn-2", "", "Say it again.", "Fifth reply."));
    two.extend(exit());
    let captures = [one, two].map(|steps| launch(&probe, &mock, &[], &steps, &extra));
    for (capture, label, enter, turn) in [
        (&captures[0], "turn-2", "enter", &held[0]),
        (&captures[0], "turn-3", "enter-3", &held[1]),
        (&captures[1], "turn-2", "enter", &held[2]),
    ] {
        let context = format!(
            "{name} launch {} turn {}",
            turn["launch"].integer(),
            turn["turn"].integer()
        );
        let first = &turn["states"].array()[0];
        let last_seen = first["observedMsAfterEnter"]["r1"].array()[1].integer();
        let ms = capture.snapshot_time(label) - capture.input_times(enter)[0];
        assert!((1_000..=last_seen).contains(&ms), "{context}: at {ms} ms");
        let screen = capture.screen(label);
        for index in SETTINGS_ROWS {
            let want = first["rows"]
                .get(&index.to_string())
                .map_or(String::new(), |text| expected_text(text.str()));
            let got = normalized(&row(screen, index), "Working", "{verb}", ms, &context);
            assert_eq!(got, want, "{context}: row {index}");
        }
    }
    assert_tip_history(&probe, variant, name);
}

/// The replies of the variant `name` of spinner-token-count-120x40.json.
fn counted(name: &str) -> Vec<Vec<Json>> {
    let fixture = common::fixture("terminal/spinner-token-count-120x40.json");
    let replies = variant(&fixture, name)["replies"].array();
    replies.iter().map(|reply| reply.array().to_vec()).collect()
}

/// `events`, a recorded reply, as a queued script of the mock: a call reads note.txt, its input
/// as long as the recorded one.
fn reply_script(message: &str, events: &[Json]) -> String {
    let number = |event: &Json, name: &str| event.get(name).map_or(0, Json::integer);
    let pieces = events
        .iter()
        .filter(|event| event["event"].str() == "input_json_delta");
    let length: i64 = pieces.map(|event| number(event, "characters")).sum();
    let mut input = r#"{"file_path": "note.txt"}"#.to_owned();
    while input.len() < length as usize {
        input.push(' ');
    }
    let mut index = -1;
    let mut script = String::new();
    for event in events {
        let kind = event["event"].str();
        let delta = |delta: Value| json!({"type": "content_block_delta", "delta": delta});
        let mut data = match kind {
            "message_start" => json!({"type": kind, "message": {
                "id": message, "type": "message", "role": "assistant", "model": "{{model}}",
                "content": [], "stop_reason": null, "stop_sequence": null,
                "usage": {"input_tokens": number(event, "inputTokens"), "output_tokens": 1},
            }}),
            "content_block_start" => {
                index += 1;
                let block = match event["block"].str() {
                    "thinking" => json!({"type": "thinking", "thinking": "", "signature": ""}),
                    "text" => json!({"type": "text", "text": ""}),
                    tool => json!({
                        "type": tool, "id": format!("toolu_{message}"), "name": "Read", "input": {},
                    }),
                };
                json!({"type": kind, "content_block": block})
            }
            "thinking_delta" => {
                let text = event.get("text").map_or("", Json::str);
                let mut thinking = json!({"type": kind, "thinking": text});
                if let Some(estimate) = event.get("estimatedTokens") {
                    thinking["estimated_tokens"] = estimate.integer().into();
                }
                delta(thinking)
            }
            "text_delta" => delta(json!({"type": kind, "text": event["text"].str()})),
            "signature_delta" => {
                let signature = "c".repeat(number(event, "characters") as usize);
                delta(json!({"type": kind, "signature": signature}))
            }
            "input_json_delta" => {
                let rest = input.split_off(number(event, "characters") as usize);
                let part = std::mem::replace(&mut input, rest);
                delta(json!({"type": kind, "partial_json": part}))
            }
            "message_delta" => json!({
                "type": kind,
                "delta": {"stop_reason": event["stopReason"].str(), "stop_sequence": null},
                "usage": {"output_tokens": number(event, "outputTokens")},
            }),
            _ => json!({"type": kind}),
        };
        let kind = data["type"].as_str().unwrap().to_owned();
        if kind.starts_with("content_block") {
            data["index"] = index.into();
        }
        script += &format!("event: {kind}\ndata: {data}\n\n");
    }
    script
}

/// Writes `scripts` to files of the probe and starts a mock that holds each event of them.
fn paced_mock(probe: &Probe, scripts: &[String]) -> MockProvider {
    let mut args = vec!["--reply", "ok", "--manual-ticks", "--target-model", MODEL];
    let folder = probe.dir("scripts");
    let write = |(at, script): (usize, &String)| {
        let path = folder.join(format!("{at}.sse"));
        std::fs::write(&path, script).unwrap();
        path.display().to_string()
    };
    let files: Vec<String> = scripts.iter().enumerate().map(write).collect();
    for file in &files {
        args.extend(["--queue-events", file]);
    }
    MockProvider::start_with(&probe.dir("mock"), &args)
}

/// Releases the events of `replies` as the recording's mock paced them, and takes the screen just
/// before each next one, at the step `<reply>-<event>`.
fn paced(mock: &MockProvider, replies: &[Vec<Json>]) -> Vec<Step> {
    // What the two steps of an event take besides the wait.
    const STEPS: u64 = 40;
    let wait = |event: &Json| match event["event"].str() {
        // The recorded mock waited from the request on, which follows the tool's run.
        "message_start" => event["waitMs"].integer() as u64 + 300,
        _ => event["waitMs"].integer() as u64,
    };
    let waits = replies.iter().flatten().map(wait).skip(1).chain([400]);
    let labels = replies.iter().enumerate();
    let labels = labels.flat_map(|(at, reply)| (0..reply.len()).map(move |n| format!("{at}-{n}")));
    let step = |(label, wait): (String, u64)| {
        let release = tick(mock, &format!("tick-{label}"), 1);
        [release, quick(sleep(&label, wait - STEPS))]
    };
    labels.zip(waits).flat_map(step).collect()
}

/// The number a row counts, 1.3k as 1,300, and the row with `{n}` in its place.
fn number_apart(row: &str) -> (Option<i64>, String) {
    let count = Regex::new(r"([\d.]+)(k?) tokens").unwrap();
    let Some(parts) = count.captures(row) else {
        return (None, row.to_owned());
    };
    let unit = if parts[2].is_empty() { 1.0 } else { 1_000.0 };
    let number = (parts[1].parse::<f64>().unwrap() * unit).round() as i64;
    let words = count.replace(row, "{n}${2} tokens");
    (Some(number), words.into_owned())
}

/// Compares what `row` finds in the screen after each event of `replies` with the recorded rows. A
/// number that stands over two events is the recorded one, or at the first of them off by the
/// last steps of its run; one that still runs lies between those around it. The words may be
/// those of the event before or after: a boundary can fall on either side of a snapshot.
fn assert_counted(
    capture: &Capture,
    name: &str,
    replies: &[Vec<Json>],
    row: &dyn Fn(&str) -> Option<String>,
) {
    let recorded = |state: &Json| -> Option<Vec<(Option<i64>, String)>> {
        let rows = match (state.get("row"), state.get("rowsByRun")) {
            (Some(row), _) => std::slice::from_ref(row),
            (None, Some(rows)) => rows.array(),
            (None, None) => return None,
        };
        let shown = |row: &Json| (*row != Json::Null).then(|| number_apart(row.str()));
        rows.iter().map(shown).collect()
    };
    let states: Vec<_> = (replies.iter().enumerate())
        .flat_map(|(at, reply)| {
            let states = reply.iter().enumerate();
            states.map(move |(n, state)| (format!("{at}-{n}"), recorded(state)))
        })
        .collect();
    // When each event went out and each screen was taken, and the number there: whether a wrong
    // one came late or was counted wrong.
    let times = || -> Vec<_> {
        let labels = states.iter().map(|(label, _)| label);
        let time = |label: &String| {
            let released = capture.snapshot_time(&format!("tick-{label}"));
            let number = row(label).and_then(|row| number_apart(&row).0);
            (
                label.clone(),
                released,
                capture.snapshot_time(label),
                number,
            )
        };
        labels.map(time).collect()
    };
    let mut compared = 0;
    for (at, (label, rows)) in states.iter().enumerate() {
        let Some(rows) = rows else { continue };
        let context = format!("{name} {label}");
        let screen = capture.screen(label);
        let got = row(label).unwrap_or_else(|| panic!("{context}: {:#?}", screen["rows"]));
        let (number, words) = number_apart(&got);
        let around = at.saturating_sub(1)..(at + 2).min(states.len());
        let near: Vec<_> = (states[around].iter())
            .filter_map(|(_, rows)| rows.as_ref())
            .flatten()
            .collect();
        assert!(
            near.iter().any(|(_, near)| *near == words),
            "{context}: {got:?}, recorded {rows:?}; {:?}",
            times()
        );
        let next = states.get(at + 1).and_then(|(_, next)| next.as_deref());
        let stands = match (rows.as_slice(), next) {
            ([(now, _)], Some([(next, _)])) => now == next,
            _ => false,
        };
        // A row that was not there before, as of a view not open yet, says no least number.
        let before = at.checked_sub(1).and_then(|at| states[at].1.as_deref());
        let numbers = near.iter().map(|(number, _)| *number);
        let least = numbers.clone().min().filter(|_| before.is_some()).flatten();
        let between = number >= least && number <= numbers.max().flatten();
        let settled = before.is_some_and(|before| before.iter().all(|row| row.0 == rows[0].0));
        // From 1,000 on a row shows hundreds, so the last steps can be a whole one of those.
        let off = match rows[0].0 {
            _ if settled => 0,
            Some(1_000..) => 100,
            _ => 3,
        };
        let same = match (number, rows[0].0) {
            (Some(number), Some(recorded)) => number.abs_diff(recorded) <= off,
            (number, recorded) => number == recorded,
        };
        assert!(
            if stands { same } else { between },
            "{context}: {got:?}, recorded {rows:?}; {:?}",
            times()
        );
        compared += 1;
    }
    assert!(compared > 5, "{name}: {compared} rows compared");
}

/// The spinner row of a screen as spinner-token-count-120x40.json writes it.
fn spinner_row(capture: &Capture, label: &str) -> Option<String> {
    let spinner = Regex::new(r"^[·✢*✶✻✽●] Working…(?: \((?:\d+m )?\d+s(.*)\))?$").unwrap();
    let rows = capture.screen(label)["rows"].strings();
    let mut rows = rows.iter().map(|row| row.trim_end());
    let row = rows.find(|row| spinner.is_match(row))?;
    let note = spinner.captures(row).unwrap().get(1);
    let thought = Regex::new(r"thought for \d+s").unwrap();
    Some(match note {
        None => "{frame} {verb}…".to_owned(),
        Some(note) => {
            let note = thought.replace(note.as_str(), "thought for {t}s");
            format!("{{frame}} {{verb}}… ({{s}}s{note})")
        }
    })
}

/// A Turn of the main conversation: the spinner row counts and says what the recorded one does
/// after each event, and a thinking group stands where it stood, with none for thinking without
/// text.
fn spinner_counts(name: &str, settings: &str) {
    let replies = counted(name);
    let probe = Probe::new();
    std::fs::write(probe.dir("ws").join("note.txt"), "alpha\nbeta\n").unwrap();
    probe.write_settings(settings);
    let scripts = replies.iter().enumerate();
    let scripts = scripts.map(|(at, reply)| reply_script(&format!("msg_{at}"), reply));
    let mock = paced_mock(&probe, &scripts.collect::<Vec<_>>());
    let mut steps = send();
    steps.push(quick(sleep("requested", 700)));
    steps.extend(paced(&mock, &replies));
    steps.push(sleep("final", 1_000));
    steps.extend(exit());
    let capture = launch(&probe, &mock, &[], &steps, &[]);
    assert_counted(&capture, name, &replies, &|label| {
        spinner_row(&capture, label)
    });

    let time = Regex::new(r"^(?:● |  )(Thinking|Thought) for (?:\d+m )?\d+s").unwrap();
    for (at, reply) in replies.iter().enumerate() {
        for (n, state) in reply.iter().enumerate() {
            // Where the runs differ a boundary is near. Thinking that shares a tool's row is not
            // drawn as recorded.
            if state.get("groupsByRun").is_some() || name == "reported-less" {
                continue;
            }
            let label = format!("{at}-{n}");
            let group = state.get("group").and_then(|group| group.get("8"));
            let recorded = group.map_or(String::new(), |row| row.str().replace("{blink}", "  "));
            let recorded = Some(recorded).filter(|row| row.starts_with("  Th"));
            let screen = capture.screen(&label);
            let shown = (6..34).map(|index| row(screen, index));
            let mut shown = shown.filter(|row| time.is_match(row));
            let shown = shown.next();
            let shown = shown.map(|row| time.replace(&row, "  $1 for {g}s").into_owned());
            assert_eq!(shown, recorded, "{name} {label}");
        }
    }
    mock.finish();
}

/// An agent's replies: its footer row, or in a variant of a view the spinner row of its opened
/// view, after each event. `named`, it is a teammate.
fn agent_counts(name: &str, named: bool) {
    let replies = counted(name);
    let view = name.ends_with("-view");
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    std::fs::write(workspace.join("note.txt"), "alpha\nbeta\n").unwrap();
    probe.write_settings(r#"{"teammateMode": "in-process"}"#);
    let gate = probe.dir("gate").join("open");
    let mut input = json!({
        "description": "Worker Alpha", "prompt": "CHILD_ALPHA: read note.txt, then report.",
        "subagent_type": "general-purpose",
    });
    match named {
        true => input["name"] = "alpha".into(),
        false => input["run_in_background"] = true.into(),
    }
    // The main conversation's two replies, then the agent's, each held until the gate opens.
    let call = tool_use_script("msg_call", "toolu_launch", "Agent", &input.to_string());
    let launched = text_script("msg_launched", "LAUNCHED");
    let events = [&call, &launched].map(|script| script.matches("event: ").count());
    let mut scripts = vec![
        format!("@unless CHILD_ALPHA\n\n{call}"),
        format!("@match toolu_launch\n\n{launched}"),
    ];
    let held = format!(
        "@match CHILD_ALPHA\n@unless toolu_launch\n@hold {}",
        gate.display()
    );
    let agents = replies.iter().enumerate();
    scripts.extend(agents.map(|(at, reply)| {
        let script = reply_script(&format!("msg_{at}"), reply);
        format!("{held}\n\n{script}")
    }));
    let mock = paced_mock(&probe, &scripts);
    let mut steps = send();
    steps.push(tick(&mock, "call", events[0]));
    steps.push(quick(sleep("called", 1_500)));
    steps.push(tick(&mock, "launch", events[1]));
    steps.push(wait_for("launched", "LAUNCHED"));
    if view {
        steps.push(keys("down", &["Down"]));
        steps.push(keys("down-2", &["Down"]));
        steps.push(keys("opened", &["Enter"]));
    }
    steps.push(quick(sleep("ready", 500)));
    steps.push(quick(sleep("asked", 500)));
    steps.extend(paced(&mock, &replies));
    steps.push(terminate("end"));
    probe.seed_profile(&[&workspace]);
    let mut environment = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", MODEL.to_owned()),
    ];
    if named {
        environment.push(("RYUZI_EXPERIMENTAL_AGENT_TEAMS", "1".to_owned()));
    }
    let capture = probe.launch_observed(&[], &workspace, SIZE, &steps, &environment, |record| {
        if record["label"].str() == "ready" {
            std::fs::write(&gate, "").unwrap();
        }
    });
    let footer = Regex::new(r" Worker Alpha .* (?:(?:\d+m )?\d+s( · [↑↓] .*)|idle)$").unwrap();
    assert_counted(&capture, name, &replies, &|label| match view {
        true => spinner_row(&capture, label),
        false => {
            let rows = capture.screen(label)["rows"].strings();
            let found = rows
                .iter()
                .find_map(|row| footer.captures(row.trim_end()))?;
            let count = found.get(1);
            Some(count.map_or("idle".to_owned(), |count| {
                format!("{{s}}s{}", count.as_str())
            }))
        }
    });
    mock.finish();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn spinner_counts_estimates_text_and_the_reported_output() {
    spinner_counts("two-requests", "{}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn spinner_counts_a_call_right_after_the_thinking() {
    spinner_counts("tool-after-thinking", "{}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn spinner_counts_thinking_text_and_signatures() {
    spinner_counts("other-thinking", "{}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn spinner_counts_down_to_a_lower_reported_output() {
    spinner_counts("reported-less", "{}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn spinner_holds_its_words_about_a_short_thinking() {
    spinner_counts("short-thinking", "{}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn spinner_stands_while_a_reply_comes_with_reduced_motion() {
    spinner_counts("reduced-motion", r#"{"prefersReducedMotion": true}"#);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_sub_agents_row_counts_its_reply_as_it_comes() {
    agent_counts("agent-row", false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_sub_agents_row_takes_a_lower_reported_output() {
    agent_counts("agent-less", false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_teammates_row_counts_its_reply_as_it_comes() {
    agent_counts("teammate-row", true);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_sub_agents_view_counts_and_says_that_it_thinks() {
    agent_counts("agent-view", false);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_teammates_view_counts_and_says_that_it_thinks() {
    agent_counts("teammate-view", true);
}
