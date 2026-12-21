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

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, inverse_runs, keys, post, quick, raw, row, text, wait_for, wait_gone,
    Capture, Probe, Step, PRODUCT, VERSION,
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

/// All launches send clipboard writes to a fresh log, including those without a write.
fn launch(reply: &str, steps: &[Step], case: Option<&Json>) -> (Capture, Vec<String>) {
    let probe = Probe::new();
    let mock = MockProvider::start(&probe.dir("mock"), reply);
    run(&probe, mock, steps, case)
}

/// [`launch`] against a mock already started in `probe`'s folder.
fn run(
    probe: &Probe,
    mock: MockProvider,
    steps: &[Step],
    case: Option<&Json>,
) -> (Capture, Vec<String>) {
    let workspace = probe.dir("home/workspace");
    probe.seed_profile(&[&workspace]);
    let log = probe.dir("clipboard").join("writes.jsonl");
    fs::write(&log, "").unwrap();
    let mut extra = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ("CLIPBOARD_STAND_IN_LOG", log.to_string_lossy().into_owned()),
    ];
    if let Some(case) = case {
        if let Json::Bool(copy) = case["copyOnSelect"] {
            probe.edit_global_state(|members| {
                members.push(("copyOnSelect".into(), Json::Bool(copy)))
            });
        }
        if let Json::Object(env) = &case["env"] {
            for (key, value) in env {
                extra.push((ryuzi_name(key), value.str().to_owned()));
            }
        }
    }
    let capture = probe.launch_with(&[], &workspace, (120, 40), steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    mock.finish();
    let writes = fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(|line| Json::parse(line)["stdin"].str().to_owned())
        .collect();
    (capture, writes)
}

/// Clear with a click after the last action so that the exit keys cannot copy.
fn select(reply: &str, actions: Vec<Step>, case: Option<&Json>) -> (Capture, Vec<String>) {
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Say the words."),
        quick(keys("submit", &["Enter"])),
        wait_for("done", " · done "),
    ];
    steps.extend(actions);
    steps.push(raw("clear", "\x1b[<0;35;13M\x1b[<0;35;13m"));
    steps.extend(exit_by_ctrl_c_twice());
    launch(reply, &steps, case)
}

/// Stop after the first release. A clearing click prevents the exit key from copying, so
/// an early or missing write cannot be masked by a later explicit copy of the same text.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn mouse_selection_writes_at_release_before_any_copy_key() {
    let fixture = common::fixture(FIXTURE);
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        if !matches!(name, "absent" | "true" | "false") {
            continue;
        }
        let mut actions = Vec::new();
        let mut expected = None;
        for step in case["steps"].array() {
            let label = step["label"].str();
            if label.starts_with("sel-") {
                actions.push(raw(label, step["input"]["raw"].str()));
                if label == "sel-release" {
                    expected = Some(step["writes"].strings());
                    break;
                }
            }
        }
        let (capture, writes) = select(fixture["reply"].str(), actions, Some(case));
        assert!(selection(capture.screen("clear")).is_empty());
        assert_eq!(writes, expected.expect("recorded release"), "{name}");
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn selection_edge_motion_in_the_pressed_cell_is_still_a_click() {
    // chunk-jejvrp4j.js dx
    let (capture, writes) = select(
        "Alpha bravo",
        vec![raw("click", "\x1b[<0;9;9M\x1b[<32;9;9M\x1b[<0;9;9m")],
        None,
    );
    assert!(selection(capture.screen("click")).is_empty());
    assert!(writes.is_empty(), "{writes:?}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn selection_edge_notice_counts_graphemes() {
    // chunk-xxmeht65.js _Ar counts with chunk-598skg2w.js Yye.
    let (capture, writes) = select(
        "Alpha be\u{301}ta",
        vec![raw("copy", "\x1b[<0;9;9M\x1b[<32;10;9M\x1b[<0;10;9m")],
        None,
    );
    assert_eq!(writes, ["be\u{301}"]);
    assert_eq!(
        notice(capture.screen("copy")).as_deref(),
        Some("copied 2 chars to clipboard · turn off auto-copy in /config")
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn selection_edge_vertical_shift_scrolls_one_row_at_the_top() {
    // chunk-7efwbsvy.js so scrolls when the anchor is still visible.
    let (capture, _) = select(
        &tall_reply(&common::fixture(FIXTURE)),
        vec![
            raw("drag", "\x1b[<0;9;5M\x1b[<32;10;1M\x1b[<0;10;1m"),
            keys("above", &["Shift+Up"]),
        ],
        None,
    );
    assert_eq!(row(capture.screen("drag"), 30).trim(), "Row58 sierra tango");
    assert_eq!(
        row(capture.screen("above"), 30).trim(),
        "Row57 sierra tango"
    );
    assert_eq!(selection(capture.screen("above")).last(), Some(&(5, 2, 9)));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn selection_edge_detailed_transcript_keeps_the_scroll_actions() {
    // The detailed transcript also has the Scroll context (chunk-7efwbsvy.js).
    let (capture, writes) = select(
        "Alpha bravo",
        vec![
            quick(keys("open", &["Ctrl+O"])),
            wait_for("detailed", "Showing detailed transcript"),
            raw("drag", "\x1b[<0;9;10M\x1b[<32;13;10M\x1b[<0;13;10m"),
            keys("extend", &["Shift+Left"]),
            raw("copy", "\x1b[99;9u"),
            quick(keys("close", &["q"])),
            wait_gone("composer", "Showing detailed transcript"),
        ],
        None,
    );
    let reply = (0..35).find(|&at| row(capture.screen("detailed"), at).contains("Alpha bravo"));
    assert_eq!(reply, Some(9));
    assert_eq!(selection(capture.screen("extend")), [(9, 8, 12)]);
    assert_eq!(writes, ["bravo", "brav"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn selection_edge_horizontal_shift_crosses_a_row_boundary() {
    // chunk-jejvrp4j.js moveSelectionFocus
    let (capture, _) = select(
        "Alpha bravo\n\nCharlie",
        vec![
            raw("drag", "\x1b[<0;9;9M\x1b[<32;10;9M\x1b[<0;10;9m"),
            keys("end", &["Shift+End"]),
            keys("next", &["Shift+Right", "Shift+Right", "Shift+Right"]),
            keys(
                "back",
                &["Shift+Left", "Shift+Left", "Shift+Left", "Shift+Left"],
            ),
        ],
        None,
    );
    assert_eq!(selection(capture.screen("next")), [(8, 8, 120), (9, 2, 3)]);
    assert_eq!(selection(capture.screen("back")), [(8, 8, 119)]);
}

/// The drag over "bravo" in the reply row "● Alpha bravo" under the prompt.
const DRAG_BRAVO: &str = "\x1b[<0;9;9M\x1b[<32;13;9M\x1b[<0;13;9m";

/// A launch whose one reply the mock holds until a step releases it (`--manual-ticks`): `steps`
/// gets the address that releases `n` more of its events, `n` appended. `copyOnSelect` is `copy`.
fn held(script: &str, copy: bool, steps: impl FnOnce(&str) -> Vec<Step>) -> (Capture, Vec<String>) {
    let probe = Probe::new();
    let root = probe.dir("mock");
    let queued = root.join("held.sse");
    fs::write(&queued, script).unwrap();
    let queued = queued.to_string_lossy().into_owned();
    let mock = MockProvider::start_with(
        &root,
        &[
            "--target-model",
            "claude-opus-5-5",
            "--manual-ticks",
            "--queue-events",
            &queued,
        ],
    );
    let tick = format!("{}/__mock/tick?n=", mock.base_url());
    let mut steps = steps(&tick);
    steps.extend(exit_by_ctrl_c_twice());
    let case = Json::parse(&format!(r#"{{"copyOnSelect":{copy},"env":null}}"#));
    run(&probe, mock, &steps, Some(&case))
}

/// The steps up to the held reply's text block, "Alpha bravo", selected while its Turn runs.
fn select_while_running(tick: &str) -> Vec<Step> {
    vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Say the words."),
        quick(keys("submit", &["Enter"])),
        wait_for("running", "esc to interrupt"),
        post("block", &format!("{tick}4")),
        wait_for("reply", "Alpha bravo"),
        raw("select", DRAG_BRAVO),
    ]
}

/// Whether a row of `screen` holds `text`.
fn shows(screen: &Json, text: &str) -> bool {
    (0..40).any(|at| row(screen, at).contains(text))
}

const ARMED_EXIT: &str = "Press Ctrl-C again to exit";

/// Ctrl+C on a selection shown while a Turn runs copies it and clears it, and neither interrupts
/// the Turn nor arms the exit; the next press, without a selection, interrupts the Turn as it does
/// without one. With `copyOnSelect` the release wrote the text and Ctrl+C writes it no second time
/// (ticket 27's order: chunk-7efwbsvy.js `IB`, chunk-b91r404j.js `$t` predispatch).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_c_copies_a_selection_before_the_running_turn() {
    for copy in [false, true] {
        let (capture, writes) = held(&text_script("msg_held", "Alpha bravo"), copy, |tick| {
            let mut steps = select_while_running(tick);
            steps.extend([
                keys("copy", &["Ctrl+C"]),
                wait_for("copied", "copied 5 chars to clipboard"),
                keys("again", &["Ctrl+C"]),
                wait_gone("stopped", "esc to interrupt"),
            ]);
            steps
        });
        assert_eq!(selection(capture.screen("select")), [(8, 8, 13)], "{copy}");
        let copied = capture.screen("copied");
        assert!(selection(copied).is_empty(), "{copy}");
        assert!(shows(copied, "esc to interrupt"), "{copy}");
        assert!(!shows(copied, "Interrupted"), "{copy}");
        assert!(!shows(copied, ARMED_EXIT), "{copy}");
        assert!(!shows(capture.screen("stopped"), ARMED_EXIT), "{copy}");
        assert_eq!(writes, ["bravo"], "{copy}");
    }
}

const BINDINGS: &str = "terminal/scroll-bindings-120x40.json";

/// A recorded case of fixtures/terminal/scroll-bindings-120x40.json whose second Turn calls
/// AskUserQuestion: its first reply is released at once and the question once the selection has
/// been made while the Turn runs, through the mock's manual ticks. The decline ends the Turn
/// without another request, as in the recording.
fn asked(name: &str, presses: usize) -> (Capture, Vec<String>, Json) {
    let fixture = common::fixture(BINDINGS);
    let case = fixture["cases"][name].clone();
    let reply = &fixture["reply"];
    let probe = Probe::new();
    let root = probe.dir("mock");
    let scripts = [
        text_script("msg_words", reply["words"].str()),
        tool_use_script(
            "msg_ask",
            "toolu_ask",
            "AskUserQuestion",
            &reply["question"].to_text(),
        ),
    ];
    let mut args = vec![
        "--target-model".to_owned(),
        "claude-opus-5-5".into(),
        "--manual-ticks".into(),
    ];
    for (i, script) in scripts.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    // Each script is six events: a tick of six releases a whole reply.
    let tick = format!("{}/__mock/tick?n=6", mock.base_url());
    let drag: Vec<Step> = case["steps"]
        .array()
        .iter()
        .filter(|step| step["label"].str().starts_with("sel-"))
        .map(|step| {
            let mouse = &step["input"][0]["mouse"];
            let end = if mouse["release"].bool() { 'm' } else { 'M' };
            let report = format!(
                "\x1b[<{};{};{}{end}",
                mouse["button"].integer(),
                mouse["column"].integer() + 1,
                mouse["row"].integer() + 1
            );
            raw(step["label"].str(), &report)
        })
        .collect();
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Say the words."),
        quick(keys("submit", &["Enter"])),
        post("words", &tick),
        wait_for("reply", "romeo"),
        text("ask-prompt", "Ask me."),
        quick(keys("ask-submit", &["Enter"])),
        wait_for("running", "esc to interrupt"),
    ];
    steps.extend(drag);
    steps.push(post("ask", &tick));
    steps.push(wait_for("dialog", "Which colour fits?"));
    for label in ["copy", "again"].into_iter().take(presses) {
        steps.push(keys(label, &["Ctrl+C"]));
    }
    steps.extend([
        keys("esc", &["Esc"]),
        wait_for("declined", "Declined to answer"),
    ]);
    if presses == 0 {
        // Clear the selection so that the exit keys cannot copy it.
        steps.push(raw("clear", "\x1b[<0;35;13M\x1b[<0;35;13m"));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let copy = case["copyOnSelect"].bool();
    let case_json = Json::parse(&format!(r#"{{"copyOnSelect":{copy},"env":null}}"#));
    let (capture, writes) = run(&probe, mock, &steps, Some(&case_json));
    (capture, writes, case)
}

/// The recorded step `label` of a case.
fn recorded_step<'a>(case: &'a Json, label: &str) -> &'a Json {
    case["steps"]
        .array()
        .iter()
        .find(|step| step["label"].str() == label)
        .unwrap_or_else(|| panic!("no recorded step {label}"))
}

/// A selection made while a Turn runs stays drawn when the question dialog opens below the
/// transcript rows it leaves. Ctrl+C copies it and clears it and leaves the dialog as it was;
/// the next press, without a selection, changes nothing either, and Esc declines. With
/// `copyOnSelect` false the press writes the selected text; with it true the release wrote it and
/// the press writes nothing more (fixtures/terminal/scroll-bindings-120x40.json, ask-false and
/// ask-true). Ctrl+C on a shown selection still comes first (ticket 27).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_c_copies_a_selection_kept_under_the_question_dialog() {
    for name in ["ask-false", "ask-true"] {
        // The stand-in reports a launch's total. Stop at each earlier checkpoint too so
        // that an early or late copy cannot satisfy the comparison after two presses.
        for (presses, label) in [(0, "dialog"), (1, "copy")] {
            let (capture, writes, case) = asked(name, presses);
            let recorded = recorded_step(&case, label);
            assert_eq!(
                selection(capture.screen(label)),
                fixture_selection(recorded)
            );
            assert_eq!(writes, recorded["writes"].strings(), "{name} {label}");
        }
        let (capture, writes, case) = asked(name, 2);
        for label in ["sel-release", "dialog", "copy", "again"] {
            let recorded = recorded_step(&case, label);
            let screen = capture.screen(label);
            assert_eq!(
                selection(screen),
                fixture_selection(recorded),
                "{name} {label}"
            );
            if recorded.get("dialog").is_some() {
                assert_eq!(
                    row(screen, FOOTER_ROW),
                    recorded["footer"].str(),
                    "{name} {label}"
                );
            }
        }
        let dialog = capture.screen("dialog");
        for label in ["copy", "again"] {
            let screen = capture.screen(label);
            for at in 0..40 {
                assert_eq!(row(screen, at), row(dialog, at), "{name} {label} row {at}");
            }
        }
        assert!(
            shows(capture.screen("declined"), "Declined to answer"),
            "{name}"
        );
        assert!(!shows(capture.screen("declined"), ARMED_EXIT), "{name}");
        assert_eq!(writes, recorded_step(&case, "again")["writes"].strings());
        assert_eq!(writes, case["clipboard"].strings(), "{name}");
    }
}

/// The recorded inverse runs of a fixtures/terminal/scroll-bindings-120x40.json step above the
/// notice row.
fn fixture_selection(step: &Json) -> Vec<(usize, usize, usize)> {
    step["selection"]
        .array()
        .iter()
        .map(|run| {
            let at = |i: usize| run[i].integer() as usize;
            (at(0), at(1), at(2))
        })
        .filter(|run| run.0 < NOTICE_ROW)
        .collect()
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
    let tall = name.starts_with("vars");
    let reply = if tall {
        tall_reply(&fixture)
    } else {
        fixture["reply"].str().to_owned()
    };
    let last_line = reply.lines().last().unwrap().to_owned();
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
        // Wait for a new copy notice before checking its row. Measure its lifetime from
        // the input that posted it, including the time it took to draw.
        let new_notice = now.as_deref().filter(|_| now != shown);
        let sent = if new_notice.is_some() {
            format!("{label} input")
        } else {
            label.to_owned()
        };
        let action = match input.get("raw") {
            Some(bytes) => raw(&sent, bytes.str()),
            None => {
                let names = input["keys"].strings();
                keys(&sent, &names.iter().map(String::as_str).collect::<Vec<_>>())
            }
        };
        if let Some(notice) = new_notice {
            steps.push(quick(action));
            steps.push(wait_for(label, notice));
        } else {
            steps.push(action);
        }
        checked.push(Checked {
            step,
            before: shown.clone(),
        });
        if let Some(text) = &now {
            let hinted = text.ends_with(notices["autoCopyHint"].str());
            let lasts = notices[if hinted { "hintedMs" } else { "plainMs" }].integer();
            posted = Some((sent, lasts));
        }
        shown = now;
        selected = !recorded_selection(step).is_empty();
    }
    steps.extend(exit_by_ctrl_c_twice());
    let (capture, writes) = launch(&reply, &steps, Some(case));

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
    let changes = capture.mouse_modes();
    let recorded_changes = case["modes"].strings();
    if tall {
        assert_eq!(changes, recorded_changes, "{name}");
    } else {
        // The short replies have different idle pauses in the recording and the replay.
        // Each rewrite must still use the complete sequence, in order.
        let initial = &recorded_changes[..recorded_modes(case).len()];
        let sets = changes.partition_point(|mode| mode.starts_with('h'));
        assert!(sets > 0, "{name}: no mouse modes set");
        for group in changes[..sets].chunks(initial.len()) {
            assert_eq!(group, initial, "{name}: mouse mode order");
        }
        let reset = recorded_changes.partition_point(|mode| mode.starts_with('h'));
        if reset < recorded_changes.len() {
            assert_eq!(changes[sets..], recorded_changes[reset..], "{name}: resets");
        }
    }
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
