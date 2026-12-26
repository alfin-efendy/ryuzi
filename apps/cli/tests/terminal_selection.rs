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
#[path = "common/dialog_clicks.rs"]
mod dialog_clicks;
#[path = "common/mouse.rs"]
mod mouse;
#[path = "common/prompt_clicks.rs"]
mod prompt_clicks;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    acting, clipboard_stand_in, ending_at, exit_by_ctrl_c_twice, inverse_runs, keys, post, quick,
    raw, row, sleep, substitute, text, wait_for, wait_for_inverse, wait_for_not_inverse,
    wait_for_rows, wait_gone, Capture, Probe, Step, CONSENT_QUIET_MS, PRODUCT, VERSION,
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
    run(&probe, mock, steps, case, None)
}

/// [`launch`] against a mock already started in `probe`'s folder.
fn run(
    probe: &Probe,
    mock: MockProvider,
    steps: &[Step],
    case: Option<&Json>,
    proxy: Option<&MockProvider>,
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
    if let Some(proxy) = proxy {
        extra.push(("HTTPS_PROXY", proxy.base_url()));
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
    select_clearing(reply, actions, Vec::new(), case)
}

/// [`select`] with the waits for what the clearing click changes.
fn select_clearing(
    reply: &str,
    actions: Vec<Step>,
    cleared: Vec<Wait>,
    case: Option<&Json>,
) -> (Capture, Vec<String>) {
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Say the words."),
        quick(keys("submit", &["Enter"])),
        wait_for("done", " · done "),
    ];
    steps.extend(actions);
    let clear = raw("clear", "\x1b[<0;35;13M\x1b[<0;35;13m");
    push_waited(&mut steps, "clear", clear, cleared);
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
        let mut before = Shown::default();
        for step in case["steps"].array() {
            let label = step["label"].str();
            if label.starts_with("sel-") {
                // The highlight before the release, and after it the copy's notice and hint.
                let after = Shown::of(step);
                let action = raw(label, step["input"]["raw"].str());
                let waits = changes(label, &before, &after, false);
                push_waited(&mut actions, label, action, waits);
                before = after;
                if label == "sel-release" {
                    expected = Some(step["writes"].strings());
                    break;
                }
            }
        }
        let cleared = cell_waits(&before.selection, &[]);
        let (capture, writes) =
            select_clearing(fixture["reply"].str(), actions, cleared, Some(case));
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
    run(&probe, mock, &steps, Some(&case), None)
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
    let mut drag: Vec<Step> = Vec::new();
    let mut selected = Vec::new();
    for step in case["steps"].array() {
        let label = step["label"].str();
        if !label.starts_with("sel-") {
            continue;
        }
        let mouse = &step["input"][0]["mouse"];
        let end = if mouse["release"].bool() { 'm' } else { 'M' };
        let report = mouse::report(
            mouse["button"].integer(),
            mouse["row"].integer(),
            mouse["column"].integer(),
            end,
        );
        let after = fixture_selection(step);
        let waits = cell_waits(&selected, &after);
        push_waited(&mut drag, label, raw(label, &report), waits);
        selected = after;
    }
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
    let mut selected = fixture_selection(recorded_step(&case, "dialog"));
    for label in ["copy", "again"].into_iter().take(presses) {
        let after = fixture_selection(recorded_step(&case, label));
        let waits = cell_waits(&selected, &after);
        push_waited(&mut steps, label, keys(label, &["Ctrl+C"]), waits);
        selected = after;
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
    let (capture, writes) = run(&probe, mock, &steps, Some(&case_json), None);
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
    /// The wait that saw the step's notice drawn. On a loaded machine the notice may already be
    /// gone from the step's own snapshot, which waits for the rest.
    drawn: Option<String>,
}

/// A wait for a notice to go, when the notice was last posted and the time it lasts from there.
struct Gone {
    label: String,
    posted: Posted,
    lasts: i64,
}

impl Gone {
    /// How long the notice showed, from the output that drew it to the output that took it away.
    /// From its input it must have shown as long as recorded: the shell posts it after that, at a
    /// time a loaded machine leaves open.
    fn shown(&self, capture: &Capture, name: &str) -> i64 {
        let Gone {
            label,
            posted,
            lasts,
        } = self;
        let end = capture.drawn_time(label);
        let input = capture.input_times(&posted.input)[0];
        assert!(
            end - input >= lasts - 150,
            "{name}: the notice gone at {label} went {} ms after its input, recorded {lasts} ms",
            end - input
        );
        let drawn = posted.drawn.as_ref().map(|wait| capture.drawn_time(wait));
        end - drawn.unwrap_or(input)
    }
}

/// The steps between which a notice was posted: a loaded machine reads the input late, and the
/// clipboard write comes before the draw.
#[derive(Clone)]
struct Posted {
    /// The input that posted it.
    input: String,
    /// The wait that saw it drawn. None for a text already shown, which draws nothing new.
    drawn: Option<String>,
}

/// A wait, still to be given its step label.
type Wait = Box<dyn Fn(&str) -> Step>;

/// What a recorded snapshot shows of what an input can change.
#[derive(Default)]
struct Shown {
    selection: Vec<(usize, usize, usize)>,
    notice: Option<String>,
    footer: String,
    /// The last transcript row of a tall case.
    row34: String,
}

impl Shown {
    fn of(step: &Json) -> Shown {
        Shown {
            selection: recorded_selection(step),
            notice: recorded_notice(step),
            footer: step["footer"].str().to_owned(),
            row34: step
                .get("rows")
                .and_then(|rows| rows.get("34"))
                .map_or_else(String::new, |text| text.str().to_owned()),
        }
    }
}

/// The cells of inverse runs given as (row, first column, column after the last).
fn cells(runs: &[(usize, usize, usize)]) -> BTreeSet<(usize, usize)> {
    runs.iter()
        .flat_map(|&(row, from, to)| (from..to).map(move |column| (row, column)))
        .collect()
}

fn inverse((row, column): (usize, usize)) -> Wait {
    Box::new(move |label| wait_for_inverse(label, row, column))
}

fn plain((row, column): (usize, usize)) -> Wait {
    Box::new(move |label| wait_for_not_inverse(label, row, column))
}

/// The waits for the far cell of what appears in inverse video and of what disappears, from the
/// recorded runs `before` an input to those `after` it.
fn cell_waits(before: &[(usize, usize, usize)], after: &[(usize, usize, usize)]) -> Vec<Wait> {
    let (was, is) = (cells(before), cells(after));
    let mut waits: Vec<Wait> = Vec::new();
    waits.extend(is.difference(&was).last().map(|&cell| inverse(cell)));
    waits.extend(was.difference(&is).last().map(|&cell| plain(cell)));
    waits
}

/// The wait for a text the recording shows after an input and not before it (`has`), or the
/// other way round (`had`).
fn text_wait(text: &str, had: bool, has: bool) -> Option<Wait> {
    let text = text.to_owned();
    match (had, has) {
        (false, true) => Some(Box::new(move |label| wait_for(label, &text))),
        (true, false) => Some(Box::new(move |label| wait_gone(label, &text))),
        _ => None,
    }
}

/// The wait for the whole row of `notice`: a shorter notice is part of the hinted one it replaces.
fn notice_wait(notice: &str) -> Wait {
    let rows = [(NOTICE_ROW, ending_at(notice, 118))];
    Box::new(move |label| wait_for_rows(label, &rows, 40))
}

/// Adds `action`, a step labelled `label`, its snapshot taken once `waits` have seen what it
/// changes; with none, once the screen is quiet. Returns the label of the input's write.
fn push_waited(steps: &mut Vec<Step>, label: &str, action: Step, waits: Vec<Wait>) -> String {
    if waits.is_empty() {
        steps.push(action);
        return label.to_owned();
    }
    steps.push(acting(action));
    push_waits(steps, label, waits);
    format!("{label} input")
}

/// Adds `waits`, the last under `label`: its snapshot is taken once every one has passed.
fn push_waits(steps: &mut Vec<Step>, label: &str, waits: Vec<Wait>) {
    let last = waits.len() - 1;
    for (n, wait) in waits.iter().enumerate() {
        steps.push(if n == last {
            wait(label)
        } else {
            quick(wait(&format!("{label} {n}")))
        });
    }
}

/// The waits for what the recording says the input of `label` changes from the snapshot before
/// it, so that the step's snapshot is not taken before the redraw: the copy notice, the
/// selection, the footer's copy and shortcuts hints, and the scrolled hint. Empty when the
/// recording says none of them changes.
fn changes(label: &str, before: &Shown, after: &Shown, tall: bool) -> Vec<Wait> {
    let mut waits: Vec<Wait> = Vec::new();
    if let Some(notice) = after
        .notice
        .as_ref()
        .filter(|_| after.notice != before.notice)
    {
        waits.push(notice_wait(notice));
    }
    if tall && matches!(label, "wheel" | "wheel-down") {
        // How far a notch scrolls is not compared, so the rows of a scrolled selection are not
        // known. The screen cell where it starts unscrolled is: a wheel step moves the
        // selection off that cell and back to it, however far.
        let (was, is) = (cells(&before.selection), cells(&after.selection));
        if let Some(&anchor) = was.union(&is).next() {
            waits.push(if is.contains(&anchor) {
                inverse(anchor)
            } else {
                plain(anchor)
            });
        }
    } else {
        waits.extend(cell_waits(&before.selection, &after.selection));
    }
    for (text, had, has) in [
        (" · ctrl+c to copy", &before.footer, &after.footer),
        ("? for shortcuts", &before.footer, &after.footer),
        ("Jump to bottom", &before.row34, &after.row34),
    ] {
        waits.extend(text_wait(text, had.contains(text), has.contains(text)));
    }
    waits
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
    let mut before = Shown::default();
    let mut posted: Option<(Posted, i64)> = None;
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
            steps.push(quick(wait_gone(&wait, "copied ")));
            steps.push(wait_gone(&format!("{wait} settled"), "copied "));
            gone.push(Gone {
                label: wait,
                posted: from,
                lasts,
            });
            shown = None;
        }
        let after = Shown::of(step);
        let Some(input) = input else {
            shown = now;
            before = after;
            continue;
        };
        let action = match input.get("raw") {
            Some(bytes) => raw(label, bytes.str()),
            None => {
                let names = input["keys"].strings();
                keys(label, &names.iter().map(String::as_str).collect::<Vec<_>>())
            }
        };
        // Wait for what the input changes before comparing it. A notice already waited away is
        // not on the screen before this input.
        before.notice = shown.clone();
        let mut waits = changes(label, &before, &after, tall);
        // The notice's own wait, the first one, tells when it was drawn. Another wait must follow
        // it: the last one includes the quiet window.
        let drawn = now.as_ref().filter(|_| now != shown).map(|notice| {
            if waits.len() == 1 {
                waits.push(notice_wait(notice));
            }
            format!("{label} 0")
        });
        before = after;
        let sent = push_waited(&mut steps, label, action, waits);
        checked.push(Checked {
            step,
            before: shown.clone(),
            drawn: drawn.clone(),
        });
        // An input posts the notice it changes, and one that copies posts it again: it writes,
        // or it is Ctrl+C on a selection already copied. Typing under a notice posts nothing.
        let posts = now != shown
            || step.get("writes").is_some_and(|w| !w.array().is_empty())
            || input
                .get("keys")
                .is_some_and(|keys| keys.strings() == ["Ctrl+C"]);
        if let Some(text) = now.as_ref().filter(|_| posts) {
            let hinted = text.ends_with(notices["autoCopyHint"].str());
            let lasts = notices[if hinted { "hintedMs" } else { "plainMs" }].integer();
            posted = Some((Posted { input: sent, drawn }, lasts));
        }
        shown = now;
        selected = !recorded_selection(step).is_empty();
    }
    steps.extend(exit_by_ctrl_c_twice());
    // A starved shell takes a notice away late, by any time, but not every notice of every launch.
    // A notice that stays longer than recorded is late each time.
    let mut shortest: BTreeMap<i64, i64> = BTreeMap::new();
    let late = |shortest: &BTreeMap<i64, i64>| shortest.iter().any(|(lasts, ms)| *ms > lasts + 600);
    let mut launches = 0;
    let (capture, writes) = loop {
        launches += 1;
        let (capture, writes) = launch(&reply, &steps, Some(case));
        for gone in &gone {
            let shown = gone.shown(&capture, name);
            let least = shortest.entry(gone.lasts).or_insert(shown);
            *least = shown.min(*least);
        }
        if launches == 3 || !late(&shortest) {
            break (capture, writes);
        }
    };
    assert!(
        !late(&shortest),
        "{name}: the shortest time a notice showed in {launches} launches, by the recorded one, \
         in ms: {shortest:?}"
    );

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
    for checked in &checked {
        assert_step(&capture, name, checked, tall, &fixture);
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

fn assert_step(capture: &Capture, name: &str, checked: &Checked, tall: bool, fixture: &Json) {
    let Checked {
        step,
        before,
        drawn,
    } = checked;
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
    let notice_screen = drawn.as_ref().map_or(screen, |wait| capture.screen(wait));
    // A notice recorded both before and after this input may be the earlier one still showing.
    if recorded.is_some() || before.is_none() {
        assert_eq!(
            notice(notice_screen),
            recorded,
            "{context}: the copy notice"
        );
    }
    if let Some(text) = &recorded {
        assert_eq!(
            row(notice_screen, NOTICE_ROW).trim_end().chars().count(),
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

// Screen selection outside the transcript. Use a fresh launch for each
// gesture so neither the exit keys nor an earlier click can supply its write.
fn screen_case(name: &str, label: &str, open: &str, ready: &str, cell: (usize, usize)) {
    let fixture = common::fixture("terminal/screen-selection-120x40.json");
    let case = &fixture["cases"][name];
    let recorded = &case["steps"][label];
    let probe = Probe::new();
    let root = probe.dir("mock");
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    let mut args = vec!["--target-model".to_string(), "claude-opus-5-5".into()];
    let mut queue = Vec::new();
    let mut report = recorded["raw"].str().to_owned();
    let mut offset = 0;
    if open == "/model" {
        report = report
            .replace(";28M", &format!(";{}M", cell.0 + 1))
            .replace(";28m", &format!(";{}m", cell.0 + 1));
    }
    let draft = open == "Alpha bravo charlie";
    if name.starts_with("finaldialogs") {
        queue.push(text_script("msg_reply", fixture["reply"].str()));
        steps.extend([raw("first", "Say hello.\r"), wait_for("done", " · done ")]);
        let (tool, input) = if open == "Ask me." {
            ("AskUserQuestion", "question")
        } else {
            // ADR 0025 leaves out the auto mode option below the question, which puts the dialog
            // one row lower than recorded. The recorded second choice takes two rows. Ryuzi's
            // names the workspace folder, and takes two rows only when the folder is longer than
            // 63 characters at 120 columns (the_folder_choice_wraps_at_words_and_breaks_a_long_folder
            // in the shell's unit tests): with a shorter one, as in a short test root, the dialog
            // sits one row lower still.
            let folder = probe.dir("home/workspace").display().to_string();
            offset = 1 + usize::from(folder.chars().count() <= 63);
            ("Bash", "permission")
        };
        queue.push(tool_use_script(
            "msg_call",
            "toolu_test",
            tool,
            &fixture[input].to_text(),
        ));
    } else if label == "reply-soft" {
        queue.push(text_script(
            "msg_reply",
            &format!("{}lastword\nSecond line here.", "ab ".repeat(38)),
        ));
    }
    for (i, script) in queue.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    if draft {
        steps.push(text("draft", open));
    } else {
        steps.push(raw("open", &format!("{open}\r")));
    }
    steps.push(wait_for("shown", ready));
    if open == "/model" {
        steps.push(wait_gone("loaded", "Reloading catalogs"));
    }
    if label == "config-tabs" {
        // Ryuzi exposes the same strip through /status, with a placeholder body.
        steps.extend([
            keys("config", &["Right"]),
            wait_for("tab", "Not available in this build yet."),
        ]);
    }
    if offset != 0 {
        report = report.replace(
            &format!(";{}", cell.0 + 1),
            &format!(";{}", cell.0 + offset + 1),
        );
    }
    steps.extend([
        quick(raw("gesture", &report)),
        wait_for_inverse("selected", cell.0 + offset, cell.1),
    ]);
    if case["copyOnSelect"].bool() {
        steps.push(raw("clear", "\x1b[<0;102;15M\x1b[<0;102;15m"));
    } else {
        steps.push(keys("copy", &["Ctrl+C"]));
    }
    if draft {
        steps.push(keys("erase", &["Ctrl+U"]));
    } else if open == "Ask me." {
        steps.extend([
            keys("close", &["Esc"]),
            wait_for("declined", "Declined to answer"),
        ]);
    } else if label != "reply-soft" {
        steps.extend([keys("close", &["Esc"]), wait_gone("closed", ready)]);
    }
    steps.extend(exit_by_ctrl_c_twice());
    let proxy = (open == "/model").then(|| MockProvider::start(&probe.dir("proxy"), "unused"));
    let (cap, writes) = run(&probe, mock, &steps, Some(case), proxy.as_ref());
    let expected: Vec<_> = recorded["inverse"]
        .array()
        .iter()
        .filter(|r| r[0].integer() as usize == if open == "/model" { 27 } else { cell.0 })
        .map(|r| {
            (
                cell.0 + offset,
                r[1].integer() as usize,
                r[2].integer() as usize,
            )
        })
        .collect();
    let actual: Vec<_> = inverse_runs(cap.screen("selected"))
        .into_iter()
        .filter(|r| r.0 == cell.0 + offset)
        .collect();
    assert_eq!(actual, expected, "{label}");
    // Ryuzi's first Help shortcut is / for commands. The same nine cells
    // in the recording start the ! for shell mode shortcut.
    let mut expected = recorded["writes"].strings();
    if label == "help-body" {
        expected[0] = expected[0].replace("! for she", "/ for com");
    }
    assert_eq!(writes, expected, "{label}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn screen_selection_help_tabs() {
    screen_case(
        "finalpanels1",
        "help-drag",
        "/help",
        "Custom commands",
        (25, 22),
    );
    screen_case(
        "finalpanels0",
        "help-body",
        "/help",
        "Custom commands",
        (29, 117),
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn screen_selection_settings_tabs() {
    screen_case(
        "finalpanels0",
        "status-drag",
        "/status",
        "Session kind:",
        (3, 24),
    );
    screen_case("spans1", "config-tabs", "/status", "Session kind:", (3, 13));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn screen_selection_question() {
    for name in ["finaldialogs1", "finaldialogs0"] {
        for (label, cell) in [
            ("question-drag", (29, 0)),
            ("question-tabs", (27, 5)),
            ("question-above", (8, 2)),
        ] {
            screen_case(name, label, "Ask me.", "Which color?", cell);
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn screen_selection_permission() {
    screen_case(
        "finaldialogs1",
        "permission-drag",
        "Make a folder.",
        "Do you want to proceed?",
        (32, 2),
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn screen_selection_draft() {
    for name in ["finaldraft1", "finaldraft0"] {
        screen_case(
            name,
            "draft-drag",
            "Alpha bravo charlie",
            "Alpha bravo charlie",
            (37, 4),
        );
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn screen_selection_rule() {
    screen_case(
        "finaldraft1",
        "rule-drag",
        "Alpha bravo charlie",
        "Alpha bravo charlie",
        (36, 4),
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn screen_selection_footer() {
    screen_case(
        "finaldraft0",
        "footer-drag",
        "Alpha bravo charlie",
        "Alpha bravo charlie",
        (39, 4),
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn screen_selection_reply_soft_wrap() {
    screen_case("spans1", "reply-soft", "Say hello.", " · done ", (8, 110));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn screen_selection_model_title() {
    // ADR 0001 gives Ryuzi a different model catalog. Locate the same title
    // after the loopback catalogs settle, then translate only its row.
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        raw("open", "/model\r"),
        wait_for("catalog", "Catalog unavailable"),
        wait_gone("loaded", "Reloading catalogs"),
        keys("close", &["Esc"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let probe = Probe::new();
    let proxy = MockProvider::start(&probe.dir("proxy"), "unused");
    let mock = MockProvider::start(&probe.dir("mock"), "unused");
    let (cap, _) = run(&probe, mock, &steps, None, Some(&proxy));
    let y = cap.screen("loaded")["rows"]
        .strings()
        .iter()
        .position(|s| s.trim() == "Select model")
        .unwrap();
    screen_case(
        "finalpanels1",
        "model-drag",
        "/model",
        "Catalog unavailable",
        (y, 3),
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn screen_selection_draft_across_the_rule() {
    screen_case(
        "finaldraft1",
        "footer-across",
        "Alpha bravo charlie",
        "Alpha bravo charlie",
        (38, 119),
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn screen_selection_draft_up_into_the_reply() {
    let fixture = common::fixture("terminal/screen-selection-120x40.json");
    let case = &fixture["cases"]["finaldraft1"];
    let drag = &case["steps"]["draft-cross"];
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        raw("first", "Say hello.\r"),
        wait_for("done", " · done "),
        text("type", "Alpha bravo charlie"),
        wait_for("draft", "Alpha bravo charlie"),
        raw("cursor", "\x1b[<0;6;38M\x1b[<0;6;38m"),
        wait_for_inverse("cursor-drawn", 37, 5),
        quick(raw("gesture", drag["raw"].str())),
        wait_for_inverse("selected", 36, 119),
        raw("clear", "\x1b[<0;102;15M\x1b[<0;102;15m"),
        keys("erase", &["Ctrl+U"]),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let (cap, writes) = launch(fixture["reply"].str(), &steps, Some(case));
    assert_eq!(writes.len(), 1);
    let mut expected = drag["writes"][0]
        .str()
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    // The completion clock and the transient notice reflect this launch.
    for (i, from) in [(11, 2), (35, 0)] {
        expected[i - 9] = row(cap.screen("draft"), i)
            .chars()
            .skip(from)
            .collect::<String>()
            .trim_end()
            .to_owned();
    }
    assert_eq!(writes[0], expected.join("\n"));
    let inverse = drag["inverse"]
        .array()
        .iter()
        .map(|r| {
            (
                r[0].integer() as usize,
                r[1].integer() as usize,
                r[2].integer() as usize,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(inverse_runs(cap.screen("selected")), inverse);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn screen_selection_draft_double_and_triple() {
    for label in ["draft-double", "draft-triple"] {
        screen_case(
            "finaldraft0",
            label,
            "Alpha bravo charlie",
            "Alpha bravo charlie",
            (37, 2),
        );
    }
}

const SCROLLED: &str = "terminal/fixed-selection-scroll-120x40.json";
const DRAFT: &str = "Alpha bravo charlie";
/// The composer's upper rule, under the transcript's last row.
const UPPER_RULE: usize = 36;

/// The recorded reply as one message of text blocks: the message's start is one event and each
/// block three, which the mock holds until a step releases them.
fn blocks(fixture: &Json) -> String {
    let mut events = vec![r#"{"type":"message_start","message":{"id":"msg_blocks","type":"message","role":"assistant","model":"{{model}}","content":[],"stop_reason":null,"stop_sequence":null,"usage":{"input_tokens":12,"output_tokens":1}}}"#.to_owned()];
    for (index, block) in fixture["reply"]["blocks"].array().iter().enumerate() {
        let lines: Vec<_> = (block[0].integer()..=block[1].integer())
            .map(|n| format!("Line{n:03} sierra tango"))
            .collect();
        let text = Json::String(lines.join("\n")).to_text();
        events.extend([
            format!(
                r#"{{"type":"content_block_start","index":{index},"content_block":{{"type":"text","text":""}}}}"#
            ),
            format!(
                r#"{{"type":"content_block_delta","index":{index},"delta":{{"type":"text_delta","text":{text}}}}}"#
            ),
            format!(r#"{{"type":"content_block_stop","index":{index}}}"#),
        ]);
    }
    events
        .iter()
        .map(|data| {
            let kind = data.split('"').nth(3).expect("an event type");
            format!("event: {kind}\ndata: {data}\n\n")
        })
        .collect()
}

/// The text of a copy with each spinner row, whose word and time vary, masked, and without the
/// effort hint of the notice row, which goes on its own at another time than the recording's.
fn masked(write: &str) -> String {
    write
        .split('\n')
        .map(|line| {
            // The recording's are masked in the fixture already.
            if line.contains("Working…") {
                "{spinner}"
            } else if line.trim().ends_with(" · /effort") {
                ""
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The inverse runs of a recorded step.
fn scrolled_runs(step: &Json) -> Vec<(usize, usize, usize)> {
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
        .collect()
}

/// The waits for what the recording says changes from the snapshot `before` to that of `step`:
/// the cells in inverse video, the transcript's first and last row and the footer's copy hint.
fn scrolled_waits(before: &Json, step: &Json) -> Vec<Wait> {
    let mut waits = cell_waits(&scrolled_runs(before), &scrolled_runs(step));
    for end in ["first", "last"] {
        let (was, is) = (&before[end], &step[end]);
        if was[1].str() != is[1].str() {
            let rows = [(is[0].integer() as usize, is[1].str().to_owned())];
            waits.push(Box::new(move |label| wait_for_rows(label, &rows, 40)));
        }
    }
    let hint = " · ctrl+c to copy";
    let hinted = |step: &Json| step["footer"].str().ends_with(hint);
    waits.extend(text_wait(hint, hinted(before), hinted(step)));
    waits
}

/// A cell of `step` that is not inverse in `before`, which shows that the step's input is drawn.
fn newly_inverse(before: &Json, step: &Json) -> Option<(usize, usize)> {
    let before = scrolled_runs(before);
    scrolled_runs(step)
        .into_iter()
        .flat_map(|(row, from, to)| (from..to).map(move |column| (row, column)))
        .find(|&(row, column)| {
            !before
                .iter()
                .any(|&(at, from, to)| at == row && (from..to).contains(&column))
        })
}

/// The lowest row of the transcript that shows a numbered line.
fn last_line(screen: &Json) -> Option<(usize, String)> {
    (0..UPPER_RULE).rev().find_map(|at| {
        let line = row(screen, at);
        (line.starts_with("  Line") || line.starts_with("● Line")).then_some((at, line))
    })
}

/// Each recorded case of `scenario`, with `copyOnSelect` true and false: the reply's first block
/// is released, then each recorded report, key and tick goes in. After each the inverse cells, the
/// transcript's first and last row and the footer's copy hint are compared, and at the end the
/// clipboard writes. The recording's `help` case is not replayed: Ryuzi queues /help while a Turn
/// runs, so no reply scrolls under its panel (pointer.rs covers the selection there).
fn scrolled(scenario: &str) {
    let fixture = common::fixture(SCROLLED);
    let cases: Vec<_> = fixture["cases"]
        .array()
        .iter()
        .filter(|case| case["scenario"].str() == scenario)
        .collect();
    assert_eq!(cases.len(), 2, "{scenario}");
    for case in cases {
        scrolled_case(&fixture, case);
    }
}

fn scrolled_case(fixture: &Json, case: &Json) {
    let name = case["name"].str();
    let probe = Probe::new();
    probe.write_settings(r#"{"prefersReducedMotion":true,"spinnerTipsEnabled":false}"#);
    let root = probe.dir("mock");
    let script = root.join("blocks.sse");
    fs::write(&script, blocks(fixture)).unwrap();
    let script = script.display().to_string();
    let mock = MockProvider::start_with(
        &root,
        &[
            "--target-model",
            "claude-opus-5-5",
            "--manual-ticks",
            "--queue-events",
            &script,
        ],
    );
    let url = mock.base_url();
    let tick = |events: usize| format!("{url}/__mock/tick?n={events}");
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", "Say the words."),
        quick(keys("submit", &["Enter"])),
        wait_for("running", "esc to interrupt"),
        post("first", &tick(4)),
        wait_for("reply", "Line060 sierra tango"),
    ];
    steps.extend([text("type", DRAFT), wait_for("draft", DRAFT)]);
    // The recorded steps after the composer's text.
    let draft = case["steps"]
        .array()
        .iter()
        .position(|step| step["label"].str() == "draft")
        .expect("a draft step");
    let recorded = &case["steps"].array()[draft + 1..];
    let mut ticks = 0;
    for (index, step) in recorded.iter().enumerate() {
        let label = step["label"].str();
        let before = &case["steps"].array()[draft + index];
        // Each step's snapshot waits for what the recording says its input changes. Where it
        // changes nothing on the screen, there is nothing to wait for but a quiet screen.
        let mut waits = scrolled_waits(before, step);
        for input in step["inputs"].array() {
            if let Some(Json::Number(_)) = input.get("tick") {
                ticks += 1;
                let last = format!("Line{:03} sierra tango", 60 + 3 * ticks);
                waits.insert(0, Box::new(move |label| wait_for(label, &last)));
                steps.push(post("tick", &tick(3)));
                push_waits(&mut steps, label, std::mem::take(&mut waits));
                continue;
            }
            let action = match input.get("raw") {
                Some(Json::String(report)) => raw(label, report),
                _ => {
                    let names = input["keys"].strings();
                    let names: Vec<_> = names.iter().map(String::as_str).collect();
                    keys(label, &names)
                }
            };
            push_waited(&mut steps, label, action, std::mem::take(&mut waits));
        }
    }
    steps.extend([
        keys("erase", &["Ctrl+U"]),
        keys("interrupt", &["Esc"]),
        wait_gone("stopped", "esc to interrupt"),
    ]);
    steps.extend(exit_by_ctrl_c_twice());
    let settings = Json::parse(&format!(
        r#"{{"copyOnSelect":{},"env":null}}"#,
        case["copyOnSelect"].bool()
    ));
    let (capture, writes) = run(&probe, mock, &steps, Some(&settings), None);

    for step in recorded {
        let label = step["label"].str();
        let screen = capture.screen(label);
        assert_eq!(
            inverse_runs(screen),
            scrolled_runs(step),
            "{name} {label}: {:#?}",
            screen["rows"]
        );
        assert_eq!(row(screen, 0), step["first"][1].str(), "{name} {label}");
        let last = &step["last"];
        assert_eq!(
            last_line(screen),
            Some((last[0].integer() as usize, last[1].str().to_owned())),
            "{name} {label}"
        );
        assert_eq!(
            row(screen, FOOTER_ROW).ends_with(" · ctrl+c to copy"),
            step["footer"].str().ends_with(" · ctrl+c to copy"),
            "{name} {label}"
        );
    }
    let expected: Vec<_> = recorded
        .iter()
        .flat_map(|step| step["writes"].strings())
        .collect();
    let writes: Vec<_> = writes.iter().map(|write| masked(write)).collect();
    assert_eq!(writes, expected, "{name}");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_draft_selection_stays_while_the_transcript_scrolls() {
    scrolled("draft");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_footer_selection_stays_while_the_transcript_scrolls() {
    scrolled("footer");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_drag_held_in_the_draft_stays_while_the_transcript_scrolls() {
    scrolled("draft-held");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_selection_from_the_draft_up_stays_while_the_transcript_scrolls() {
    scrolled("up");
    scrolled("up-held");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_selection_into_the_draft_keeps_its_cells_once_released() {
    scrolled("down");
    scrolled("down-held");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_anchor_scrolled_out_before_a_release_in_the_draft_is_copied() {
    scrolled("down-held-out");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_transcript_selection_follows_its_text_out_of_view() {
    scrolled("inside");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_drag_held_in_the_transcript_moves_its_anchor_with_the_text() {
    scrolled("inside-held");
    scrolled("inside-held-out");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_wheel_notch_leaves_a_draft_selection_and_moves_a_transcript_one() {
    scrolled("wheel-draft");
    scrolled("wheel-inside");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_selection_from_row_zero_stays_while_the_transcript_scrolls() {
    scrolled("top-row");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn word_selections_keep_their_unit_while_the_transcript_scrolls() {
    scrolled("double-draft");
    scrolled("double-inside-held");
}

/// One recorded case of fixtures/terminal/copy-soft-wraps-120x40.json: the recorded turns, then
/// each recorded drag, comparing the rows drawn under the header, the cells in inverse video above
/// the notice row and the clipboard writes. The workspace's path is as long as the recording's, so
/// a path wraps at the recorded cells.
fn copy_soft_wraps(name: &str) {
    let fixture = common::fixture("terminal/copy-soft-wraps-120x40.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let probe = Probe::with_short_home();
    let home = probe.dir("home").display().to_string().replace('/', "\\");
    let run = case["runCells"].integer() as usize;
    let folder = (run + 2)
        .checked_sub(home.len())
        .filter(|&length| length > 0)
        .unwrap_or_else(|| panic!("{home} is too long for a workspace {} long", run + 3));
    let ws = format!("{home}\\{}", "w".repeat(folder));
    fs::create_dir_all(format!("{ws}\\.ryuzi")).unwrap();
    fs::write(
        format!("{ws}\\.ryuzi\\settings.local.json"),
        r#"{"permissions":{"allow":["Bash","Write","Edit","Read"]}}"#,
    )
    .unwrap();
    if let Some(Json::Object(files)) = case.get("files") {
        for (file, text) in files {
            fs::write(format!("{ws}\\{file}"), text.str()).unwrap();
        }
    }
    probe.seed_profile(&[std::path::Path::new(&ws)]);
    let mask = |text: &str| text.replace(&ws, "<run>\\ws");

    let root = probe.dir("mock");
    let mut args = vec!["--target-model".to_owned(), "claude-opus-5-5".to_owned()];
    let mut queued = 0;
    let mut queue = |script: String| {
        let path = root.join(format!("{queued}.sse"));
        queued += 1;
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    };
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    for (turn, script) in case["script"].array().iter().enumerate() {
        if let Some(call) = script.get("toolUse") {
            let folder = Json::String(ws.clone()).to_text();
            let input = call["input"]
                .to_text()
                .replace("{workspace}", folder.trim_matches('"'));
            queue(tool_use_script(
                &format!("msg_call{turn}"),
                &format!("toolu_{turn}"),
                call["name"].str(),
                &input,
            ));
        }
        let reply = script.get("reply").map(Json::str);
        if let Some(reply) = reply {
            queue(text_script(&format!("msg_reply{turn}"), reply));
        }
        for (i, line) in script["prompt"].strings().iter().enumerate() {
            if i > 0 {
                steps.push(keys(&format!("line-{turn}-{i}"), &["Ctrl+J"]));
            }
            steps.push(text(&format!("type-{turn}-{i}"), line));
        }
        steps.push(quick(keys(&format!("submit-{turn}"), &["Enter"])));
        // A command without a reply shows its result or its notice.
        let shown = match reply {
            Some(reply) => reply.lines().last().unwrap(),
            None if script["prompt"][0].str().starts_with("/effort") => "⎿",
            None => "Args from",
        };
        let label = format!("shown-{turn}");
        steps.push(wait_for(&label, shown));
        if reply.is_some() {
            steps.push(wait_for(&format!("done-{turn}"), " · done "));
        }
    }
    for (i, click) in case["open"].array().iter().enumerate() {
        steps.push(raw(&format!("open-{i}"), click.str()));
        steps.push(wait_for(&format!("opened-{i}"), "⎿"));
    }
    let drags = case["steps"].array();
    // A click on the blank row under the header, before each drag so that a press near the one
    // before it is not the second of a double click, and before the exit keys so that they exit.
    let clear = "\x1b[<0;101;5M\x1b[<0;101;5m";
    let mut selected = Vec::new();
    for drag in drags {
        let report =
            |button, end, at: &Json| mouse::report(button, at[0].integer(), at[1].integer(), end);
        let (from, to) = (&drag["from"], &drag["to"]);
        let sent = [
            report(0, 'M', from),
            report(32, 'M', to),
            report(0, 'm', to),
        ]
        .concat();
        assert_eq!(sent, drag["raw"].str(), "{name}");
        let label = drag["label"].str();
        let after = recorded_selection(drag);
        let waits = cell_waits(&selected, &after);
        let action = raw(label, &format!("{clear}{sent}"));
        push_waited(&mut steps, label, action, waits);
        selected = after;
    }
    steps.push(raw("cleared", clear));
    steps.extend(exit_by_ctrl_c_twice());
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let log = probe.dir("clipboard").join("writes.jsonl");
    fs::write(&log, "").unwrap();
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ("CLIPBOARD_STAND_IN_LOG", log.to_string_lossy().into_owned()),
    ];
    let capture = probe.launch_with(&[], std::path::Path::new(&ws), (120, 40), &steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    mock.finish();
    let writes: Vec<String> = fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(|line| mask(Json::parse(line)["stdin"].str()))
        .collect();

    let mut wrong = Vec::new();
    let first = capture.screen(drags[0]["label"].str());
    let Json::Object(rows) = &case["rows"] else {
        panic!("no rows");
    };
    for (at, recorded) in rows {
        let at: usize = at.parse().unwrap();
        let drawn = mask(&row(first, at));
        // The header names the workspace and the product.
        let same = match recorded.str() {
            "{completion}" => drawn.starts_with("✻ "),
            recorded => at < 4 || drawn == recorded,
        };
        if !same {
            wrong.push(format!(
                "row {at}: {drawn:?}, recorded {:?}",
                recorded.str()
            ));
        }
    }
    for (index, drag) in drags.iter().enumerate() {
        let label = drag["label"].str();
        let drawn = selection(capture.screen(label));
        let recorded = recorded_selection(drag);
        if drawn != recorded {
            wrong.push(format!("{label}: inverse {drawn:?}, recorded {recorded:?}"));
        }
        let expected = drag["writes"].strings()[0].to_owned();
        if writes.get(index) != Some(&expected) {
            let wrote = writes.get(index);
            wrong.push(format!("{label}: wrote {wrote:?}, expected {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{name}:\n{}", wrong.join("\n"));
    assert_eq!(writes.len(), drags.len(), "{name}: one write for each drag");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_prompt() {
    copy_soft_wraps("prompt");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_spaces() {
    copy_soft_wraps("spaces");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_shell() {
    copy_soft_wraps("shell");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_bash() {
    copy_soft_wraps("bash");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_read() {
    copy_soft_wraps("read");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_write() {
    copy_soft_wraps("write");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_error() {
    copy_soft_wraps("error");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_missing() {
    copy_soft_wraps("missing");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_command() {
    copy_soft_wraps("command");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_lists_and_quotes() {
    copy_soft_wraps("md");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_tables_and_code() {
    copy_soft_wraps("table");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_row_ends_and_nested_quote() {
    copy_soft_wraps("edges");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn copy_soft_wraps_second_lines() {
    copy_soft_wraps("multi");
}

/// One recorded case of fixtures/terminal/double-click-url-120x40.json: the recorded turns or draft,
/// then each recorded double click and drag after one, comparing the recorded rows under the header,
/// the cells in inverse video and the clipboard writes.
fn double_click_url(name: &str) {
    let fixture = common::fixture("terminal/double-click-url-120x40.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let probe = Probe::new();
    let settings = probe.dir("home/workspace/.ryuzi");
    fs::write(
        settings.join("settings.local.json"),
        r#"{"permissions":{"allow":["Bash"]}}"#,
    )
    .unwrap();
    let root = probe.dir("mock");
    let mut args = vec!["--target-model".to_owned(), "claude-opus-5-5".to_owned()];
    let mut queued = 0;
    let mut queue = |script: String| {
        let path = root.join(format!("{queued}.sse"));
        queued += 1;
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    };
    let draft = name == "draft";
    let mut steps = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    for (turn, script) in case["script"].array().iter().enumerate() {
        if script.get("draft").is_some() {
            let lines = script["draft"].strings();
            for (i, line) in lines.iter().enumerate() {
                if i > 0 {
                    steps.push(keys("line", &["Ctrl+J"]));
                }
                steps.push(text(&format!("type-{i}"), line));
            }
            // The last line wraps, so its end alone is on one row.
            let last = lines[lines.len() - 1].split(' ').next_back().unwrap();
            steps.push(wait_for("typed", last));
            continue;
        }
        if let Some(call) = script.get("toolUse") {
            queue(tool_use_script(
                &format!("msg_call{turn}"),
                &format!("toolu_{turn}"),
                call["name"].str(),
                &call["input"].to_text(),
            ));
        }
        let reply = script["reply"].str();
        queue(text_script(&format!("msg_reply{turn}"), reply));
        for prompt in script["prompt"].strings() {
            steps.push(text(&format!("type-{turn}"), &prompt));
        }
        steps.push(quick(keys(&format!("submit-{turn}"), &["Enter"])));
        let last = reply.lines().last().unwrap();
        steps.push(wait_for(&format!("shown-{turn}"), last));
        steps.push(wait_for(&format!("done-{turn}"), " · done "));
    }
    for (i, click) in case["open"].array().iter().enumerate() {
        steps.push(raw(&format!("open-{i}"), click.str()));
        steps.push(wait_for(&format!("opened-{i}"), "⎿"));
    }
    // A click on a blank cell beside the header, before each gesture so that its first press is
    // not one more click of the gesture before, and before the exit keys so that they exit.
    let clear = "\x1b[<0;101;5M\x1b[<0;101;5m";
    // Ryuzi draws the backticks of a submitted prompt, which the recording leaves out (the gap of
    // R22 in the family's ledger): what follows one is as many cells further right.
    let ticks = |gesture: &Json| match (name, gesture["label"].str()) {
        ("prompt", "tick") => 1,
        ("prompt", "single") => 2,
        _ => 0,
    };
    let mut before: Option<&Json> = None;
    for gesture in case["steps"].array() {
        let label = gesture["label"].str();
        let sent = format!("{clear}{}", gesture["raw"].str());
        steps.push(raw(&format!("{label} input"), &sent));
        // The snapshot waits for a cell the gesture before left alone, or else for the notice of
        // its copy: a frame of the gesture before is not compared.
        let new = match before {
            Some(before) => newly_inverse(before, gesture),
            None => scrolled_runs(gesture).first().map(|run| (run.0, run.1)),
        };
        steps.push(match new {
            Some((row, column)) => wait_for_inverse(label, row, column + ticks(gesture)),
            None => {
                let count = gesture["writes"].strings()[0].chars().count();
                wait_for(label, &format!("copied {count} char"))
            }
        });
        before = Some(gesture);
    }
    steps.push(raw("cleared", clear));
    if draft {
        steps.push(keys("erase", &["Ctrl+U"]));
        steps.push(keys("erase-first", &["Ctrl+U", "Ctrl+U"]));
    }
    steps.extend(exit_by_ctrl_c_twice());
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let (capture, writes) = run(&probe, mock, &steps, None, None);

    let steps = case["steps"].array();
    let mut wrong = Vec::new();
    {
        let first = capture.screen(steps[0]["label"].str());
        let Json::Object(rows) = &case["rows"] else {
            panic!("no rows");
        };
        for (at, recorded) in rows {
            let at: usize = at.parse().unwrap();
            // The header names the workspace and the product; the footer is the draft case's
            // ground for nothing.
            if at < 4 || at == NOTICE_ROW || at == FOOTER_ROW || (draft && at == 33) {
                continue;
            }
            let mut drawn = row(first, at);
            // The same backticks.
            if (name, at) == ("prompt", 6) {
                drawn = drawn.replace('`', "");
            }
            let same = match recorded.str() {
                "{completion}" => drawn.starts_with("✻ "),
                recorded => drawn.trim_end() == recorded,
            };
            if !same {
                wrong.push(format!(
                    "row {at}: {drawn:?}, recorded {:?}",
                    recorded.str()
                ));
            }
        }
    }
    for (index, gesture) in steps.iter().enumerate() {
        let label = gesture["label"].str();
        let screen = capture.screen(label);
        let drawn = if draft {
            inverse_runs(screen)
        } else {
            selection(screen)
        };
        let ticks = ticks(gesture);
        let recorded: Vec<_> = scrolled_runs(gesture)
            .into_iter()
            .map(|(row, from, to)| (row, from + ticks, to + ticks))
            .collect();
        if drawn != recorded {
            wrong.push(format!("{label}: inverse {drawn:?}, recorded {recorded:?}"));
        }
        let expected = gesture["writes"].strings();
        if writes.get(index) != Some(&expected[0]) {
            let wrote = writes.get(index);
            wrong.push(format!(
                "{label}: wrote {wrote:?}, recorded {:?}",
                expected[0]
            ));
        }
    }
    assert!(wrong.is_empty(), "{name}:\n{}", wrong.join("\n"));
    assert_eq!(
        writes.len(),
        steps.len(),
        "{name}: one write for each gesture"
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn double_click_url_in_a_reply() {
    double_click_url("reply");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn double_click_url_that_wraps() {
    double_click_url("wrapped");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn double_click_url_in_a_submitted_prompt() {
    double_click_url("prompt");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn double_click_url_in_the_draft() {
    double_click_url("draft");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn double_click_url_in_an_opened_tool_result() {
    double_click_url("result");
}

/// fixtures/terminal/url-clicks-120x40.json, result: clicks with Ctrl, Alt and nothing on a URL
/// of an opened result and of a folded preview leave the recorded rows as they are, and a click
/// with Ctrl beside the URL closes the result. No browser starts (RYUZI_NO_BROWSER).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn url_click_in_an_opened_result_leaves_it_open() {
    let fixture = common::fixture("terminal/url-clicks-120x40.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == "result")
        .expect("the result case");
    let script = &case["script"][0];
    let probe = Probe::new();
    let workspace = probe.dir("home/workspace");
    probe.seed_profile(&[&workspace]);
    let settings = probe.dir("home/workspace/.ryuzi");
    fs::write(
        settings.join("settings.local.json"),
        r#"{"permissions":{"allow":["Bash","Write"]}}"#,
    )
    .unwrap();
    let root = probe.dir("mock");
    let tools = script["toolUses"].array();
    // The recorded path is in the run folder; here it is in the probe's workspace.
    let path = workspace.join("note.txt");
    let note = tools[1]["input"].to_text().replace(
        "<run>\\\\ws\\\\note.txt",
        &path.to_string_lossy().replace('\\', "\\\\"),
    );
    let reply = script["reply"].str();
    let scripts = [
        tool_use_script(
            "msg_bash",
            "toolu_bash",
            "Bash",
            &tools[0]["input"].to_text(),
        ),
        tool_use_script("msg_write", "toolu_write", "Write", &note),
        text_script("msg_reply", reply),
    ];
    let mut args = vec!["--target-model".to_owned(), "claude-opus-5-5".to_owned()];
    for (index, script) in scripts.iter().enumerate() {
        let path = root.join(format!("{index}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());

    // The recorded clicks on a URL, in the folded preview, the call row and the opened result.
    let clicks: Vec<&Json> = case["steps"]
        .array()
        .iter()
        .filter(|step| !matches!(step["transcriptChanged"], Json::Bool(true)))
        .collect();
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("prompt", script["prompt"].str()),
        quick(keys("submit", &["Enter"])),
        wait_for("done", " · done "),
        raw("open", case["open"][0].str()),
        wait_for("opened", "     line4"),
    ];
    for click in &clicks {
        let label = click["label"].str();
        steps.push(raw(&format!("{label} input"), click["raw"][0].str()));
        // Longer than a click takes to close a result and to open a link.
        steps.push(sleep(label, 900));
    }
    let beside = case["steps"]
        .array()
        .iter()
        .find(|step| step["label"].str() == "folded-beside-ctrl")
        .expect("the click beside a URL");
    steps.push(raw("beside input", beside["raw"][0].str()));
    steps.push(wait_for("beside", "line 15"));
    steps.extend(exit_by_ctrl_c_twice());
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
        ("RYUZI_NO_BROWSER", "1".to_owned()),
    ];
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    mock.finish();

    // The rows from the Bash result to the notice row, the completion row's words aside. Above
    // them Ryuzi breaks the call's own row elsewhere.
    let Json::Object(rows) = &case["rows"] else {
        panic!("no rows");
    };
    for click in &clicks {
        let label = click["label"].str();
        let screen = capture.screen(label);
        for (at, recorded) in rows {
            let at: usize = at.parse().unwrap();
            if !(11..33).contains(&at) || recorded.str() == "{completion}" {
                continue;
            }
            assert_eq!(row(screen, at), recorded.str(), "{label}: row {at}");
        }
    }
}

// The right click (fixtures/terminal/right-click-120x40.json). Each recorded case is one launch
// that sends the recorded reports and keys with the clipboard stand-in first on PATH, and compares
// after each the rows the text goes into, the inverse cells, the copy notice and the footer, and at
// the end the clipboard calls in order.

const RIGHT_CLICK: &str = "terminal/right-click-120x40.json";

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_pastes_at_the_release_within_one_cell() {
    replay_right_click("draft");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_reads_only_its_own_press_and_release() {
    replay_right_click("gestures");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_clears_a_selection_with_copy_on_select_true() {
    replay_right_click("select");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_clears_a_selection_with_copy_on_select_false() {
    replay_right_click("select-false");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_pastes_several_lines() {
    replay_right_click("lines");
    replay_right_click("two-lines");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_pastes_over_the_threshold_as_a_placeholder() {
    replay_right_click("long");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_with_an_empty_clipboard_shows_nothing() {
    replay_right_click("empty");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_in_a_question_types_into_other() {
    replay_right_click("question");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_on_a_permission_prompt_types_only_into_the_amend_field() {
    replay_right_click("permission");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_pastes_while_a_turn_runs() {
    replay_right_click("turn");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_in_the_detailed_transcript_and_the_history_search() {
    replay_right_click("modes");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_in_vs_code_only_clears_a_selection() {
    replay_right_click("vscode");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_over_ssh_reads_no_clipboard() {
    replay_right_click("ssh-fullscreen");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_acts_with_the_mouse_disabled() {
    replay_right_click("mouse-off");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_acts_with_mouse_clicks_disabled() {
    replay_right_click("clicks-off");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_pastes_in_the_classic_renderer() {
    replay_right_click("classic");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn right_click_ends_a_held_drag() {
    replay_right_click("held-after");
}

/// The mock of a recorded case's `script` in `probe`, its replies held until a step releases
/// them when one is recorded as delayed.
fn scripted(probe: &Probe, case: &Json, workspace: &str) -> MockProvider {
    let dir = probe.dir("mock");
    let mut args = vec!["--target-model".to_owned(), "claude-opus-5-5".to_owned()];
    for (at, reply) in case["script"].array().iter().enumerate() {
        let message = format!("msg_right_{at}");
        let script = match reply.get("tool") {
            Some(tool) => {
                let input = reply["input"]
                    .to_text()
                    .replace("{workspace}", &workspace.replace('\\', "\\\\"));
                tool_use_script(&message, &format!("toolu_right_{at}"), tool.str(), &input)
            }
            None => text_script(&message, reply["text"].str()),
        };
        if reply.get("heldMs").is_some() {
            args.push("--manual-ticks".to_owned());
        }
        let file = dir.join(format!("queue-{at}.sse"));
        fs::write(&file, script).unwrap();
        args.extend(["--queue-events".to_owned(), file.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    MockProvider::start_with(&dir, &args)
}

/// The rows a recorded step compares, as Ryuzi writes them.
fn recorded_rows(step: &Json, workspace: &str) -> Vec<(usize, String)> {
    let Json::Object(rows) = &step["rows"] else {
        panic!("no rows");
    };
    rows.iter()
        .map(|(at, text)| (at.parse().unwrap(), substitute(text.str(), 120, workspace)))
        .collect()
}

/// The marks of a right-click step's footer row that are compared.
const FOOTER_MARKS: [&str; 2] = ["ctrl+c to copy", "paste again to expand"];

fn replay_right_click(name: &str) {
    let fixture = common::fixture(RIGHT_CLICK);
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let probe = Probe::new();
    let workspace = probe.dir("home/workspace");
    probe.seed_profile(&[&workspace]);
    if let Json::Bool(copy) = case["copyOnSelect"] {
        probe.edit_global_state(|members| members.push(("copyOnSelect".into(), Json::Bool(copy))));
    }
    if case["tui"].str() != "absent" {
        probe.write_settings(&format!(r#"{{"tui":"{}"}}"#, case["tui"].str()));
    }
    let shown = workspace.display().to_string();
    let mock = scripted(&probe, case, &shown);
    let log = probe.dir("clipboard").join("calls.jsonl");
    fs::write(&log, "").unwrap();
    let path = format!(
        r"{};C:\Windows\System32;C:\Windows",
        clipboard_stand_in().display()
    );
    let mut extra = vec![
        ("PATH", path),
        ("CLIPBOARD_STAND_IN", case["clipboard"].str().to_owned()),
        ("CLIPBOARD_STAND_IN_LOG", log.display().to_string()),
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let Json::Object(env) = &case["env"] else {
        panic!("no env");
    };
    for (key, value) in env {
        let key = match key.as_str() {
            "CLAUDE_CODE_NO_FLICKER" => "RYUZI_NO_FLICKER",
            "TERM_PROGRAM" => "TERM_PROGRAM",
            "SSH_CONNECTION" => "SSH_CONNECTION",
            other => ryuzi_name(other),
        };
        extra.push((key, value.str().to_owned()));
    }

    let release = format!("{}/__mock/tick?n=100", mock.base_url());
    let held = case["script"]
        .array()
        .iter()
        .any(|reply| reply.get("heldMs").is_some());
    let mut steps: Vec<Step> = vec![wait_for("ready", &format!("{PRODUCT} v{VERSION}"))];
    let mut before: Vec<(usize, String)> = Vec::new();
    let (mut selected, mut footer) = (Vec::new(), "");
    for step in case["steps"].array() {
        let label = step["label"].str();
        let rows = recorded_rows(step, &shown);
        let mut actions = Vec::new();
        for (at, input) in step["inputs"].array().iter().enumerate() {
            let id = format!("{label}-{at}");
            actions.push(if let Some(bytes) = input.get("raw") {
                raw(&id, bytes.str())
            } else if let Some(names) = input.get("keys") {
                let names = names.strings();
                keys(&id, &names.iter().map(String::as_str).collect::<Vec<_>>())
            } else {
                text(&id, input["text"].str())
            });
            // A held Turn's prompt is submitted before the click: wait for it to run.
            if held && input.get("keys").is_some() {
                actions.push(wait_for(&format!("{id} running"), "esc to interrupt"));
            }
        }
        let inverse_after = scrolled_runs(step);
        let footer_after = step["footer"].str();
        if let Some(waited) = step.get("waitFor") {
            steps.extend(actions);
            steps.push(wait_for(label, waited.str()));
            // A dialog takes no key for a moment after its frame.
            steps.push(sleep(&format!("{label} quiet"), CONSENT_QUIET_MS));
        } else if let Some(last) = actions.pop() {
            steps.extend(actions);
            let mut waits = cell_waits(&selected, &inverse_after);
            for mark in FOOTER_MARKS {
                let (had, has) = (footer.contains(mark), footer_after.contains(mark));
                waits.extend(text_wait(mark, had, has));
            }
            if rows != before && rows.iter().any(|(_, row)| !row.is_empty()) {
                let rows = rows.clone();
                waits.push(Box::new(move |label| wait_for_rows(label, &rows, 40)));
            }
            if waits.is_empty() {
                steps.push(last);
                steps.push(sleep(label, 0));
            } else {
                steps.push(quick(last));
                push_waits(&mut steps, label, waits);
            }
        } else if held {
            steps.push(post("release", &release));
            steps.push(wait_for(label, " · done "));
        } else {
            // The recording's own pause, after which nothing more was drawn.
            steps.push(sleep(label, 1_500));
        }
        before = rows;
        selected = inverse_after;
        footer = footer_after;
    }
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &extra);
    assert_eq!(capture.exit_code(), 0, "{name}");
    mock.finish();

    let mut copied = false;
    for step in case["steps"].array() {
        let label = step["label"].str();
        let screen = capture.screen(label);
        let context = format!("{name}, step {label}");
        // Only spaces are cut: the no-break space after an empty composer's mark stays.
        for (at, expected) in recorded_rows(step, &shown) {
            let drawn = row(screen, at);
            assert_eq!(drawn.trim_end_matches(' '), expected, "{context}: row {at}");
        }
        let inverse: Vec<_> = step["inverse"]
            .array()
            .iter()
            .map(|run| {
                (
                    run[0].integer() as usize,
                    run[1].integer() as usize,
                    run[2].integer() as usize,
                )
            })
            .collect();
        assert_eq!(
            inverse_runs(screen),
            inverse,
            "{context}: the inverse cells"
        );
        // A notice lasts seconds, so it is read on the step that writes and the next one.
        let wrote = step["calls"]
            .array()
            .iter()
            .any(|call| call.get("write").is_some());
        if let Json::String(notice) = &step["notice"] {
            if wrote || copied {
                assert!(shows(screen, notice), "{context}: the notice {notice}");
            }
        }
        copied = wrote;
        let drawn = (0..40)
            .rev()
            .map(|at| row(screen, at))
            .find(|row| !row.trim().is_empty())
            .unwrap_or_default();
        let footer = step["footer"].str();
        for mark in FOOTER_MARKS {
            assert_eq!(
                drawn.contains(mark),
                footer.contains(mark),
                "{context}: {mark:?} on the footer row {drawn:?}"
            );
        }
    }

    // Over SSH the reference sends a selection by OSC 52, where Ryuzi writes the clipboard of
    // the machine it runs on: only the reads are the right click's.
    let over_ssh = case["env"].get("SSH_CONNECTION").is_some();
    let recorded: Vec<String> = case["steps"]
        .array()
        .iter()
        .flat_map(|step| step["calls"].array())
        .map(|call| match call.get("write") {
            Some(text) => format!("write {}", text.str()),
            None => call.str().to_owned(),
        })
        .collect();
    let made: Vec<String> = fs::read_to_string(log)
        .unwrap()
        .lines()
        .filter(|line| !(over_ssh && Json::parse(line).get("stdin").is_some()))
        .map(|line| {
            let call = Json::parse(line);
            match call.get("stdin") {
                Some(text) => format!("write {}", text.str()),
                None if line.contains("Get-Clipboard") => "read".to_owned(),
                None => format!("other {line}"),
            }
        })
        .collect();
    assert_eq!(made, recorded, "{name}: the clipboard calls, in order");
}

/// prompt-option-clicks-120x40.json, the Bash prompt (f02-terminal-interaction R65).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_clicks_on_bash_choices() {
    prompt_clicks::replay(&[
        "bash-o1-num",
        "bash-o1-label",
        "bash-o1-blank",
        "bash-o4-num",
        "bash-o4-label",
        "bash-o4-blank",
        "bash-pointer",
        "bash-past-label",
        "bash-margin",
        "bash-question",
        "bash-command",
        "bash-title",
        "bash-footer",
        "bash-gap",
        "bash-at100",
        "bash-at500",
        "bash-ctrl",
        "bash-amend-yes",
        "bash-amend-no",
    ]);
}

/// prompt-option-clicks-120x40.json, the choice that grants access, double clicks, a drag and a selection.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_clicks_that_grant_drag_or_repeat() {
    prompt_clicks::replay(&["bash-o2-num"]);
    prompt_clicks::replay(&["bash-o2-wrapped"]);
    prompt_clicks::replay(&["bash-double"]);
    prompt_clicks::replay(&["bash2-double"]);
    prompt_clicks::replay(&["bash2-double-late"]);
    prompt_clicks::replay(&["bash-drag"]);
    prompt_clicks::replay(&["bash-selected-option"]);
    prompt_clicks::replay(&["bash-selected-blank"]);
}

/// prompt-option-clicks-120x40.json, the rule prompt.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_clicks_on_a_rule_that_can_be_edited() {
    prompt_clicks::replay(&[
        "rule-o2-num",
        "rule-o2-label",
        "rule-o2-blank",
        "rule-o2-focused-label",
        "rule-o2-focused-input",
        "rule-o1-from-rule",
        "rule-o4",
    ]);
}

/// prompt-option-clicks-120x40.json, the Edit prompt.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_clicks_on_edit_choices() {
    prompt_clicks::replay(&[
        "edit-o1-num",
        "edit-o1-label",
        "edit-o1-blank",
        "edit-o3-num",
        "edit-o3-label",
        "edit-o3-blank",
        "edit-diff",
        "edit-question",
        "edit-at100",
    ]);
}

/// prompt-option-clicks-120x40.json, the Edit prompt's second choice.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_clicks_that_allow_all_edits() {
    prompt_clicks::replay(&["edit-o2-label"]);
    prompt_clicks::replay(&["edit-o2-blank"]);
}

/// prompt-option-clicks-120x40.json, the plan prompt where it stays.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_clicks_that_leave_the_plan_open() {
    prompt_clicks::replay(&[
        "plan-o1-blank",
        "plan-o2-blank",
        "plan-text-num",
        "plan-text-label",
        "plan-text-blank",
        "plan-text-desc",
        "plan-text-focused",
        "plan-text-focused-blank",
        "plan-text-focused-hint",
        "plan-typed-o3",
        "plan-question",
        "plan-margin",
        "plan-col2",
        "plan-col47",
        "plan-col50",
        "plan-at100",
    ]);
}

/// prompt-option-clicks-120x40.json, the plan prompt's approvals and a drag over it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_clicks_that_approve_the_plan() {
    prompt_clicks::replay(&["plan-o1-num"]);
    prompt_clicks::replay(&["plan-o1-label"]);
    prompt_clicks::replay(&["plan-o2-num"]);
    prompt_clicks::replay(&["plan-o2-label"]);
    prompt_clicks::replay(&["plan-col31"]);
    prompt_clicks::replay(&["plan-col33"]);
    prompt_clicks::replay(&["plan-col35"]);
    prompt_clicks::replay(&["plan-col46"]);
    prompt_clicks::replay(&["plan-at500"]);
    prompt_clicks::replay(&["plan-typed-o1"]);
    prompt_clicks::replay(&["plan-drag"]);
}

/// dialog-option-clicks-120x40.json, a command's dialogs (f02-terminal-interaction R22).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn dialog_clicks_in_the_theme_picker() {
    dialog_clicks::theme();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn dialog_clicks_in_the_model_picker() {
    dialog_clicks::model();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn dialog_clicks_in_the_model_switch_confirmation() {
    dialog_clicks::switch();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn dialog_clicks_in_add_dir() {
    dialog_clicks::add_dir();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn dialog_clicks_on_a_rule_destination() {
    dialog_clicks::destination();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn dialog_clicks_on_the_exit_choices() {
    dialog_clicks::exit();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn dialog_clicks_on_rewind_choices() {
    dialog_clicks::rewind();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn dialog_clicks_on_rewind_choices_over_files() {
    dialog_clicks::rewind_files();
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn dialog_clicks_on_the_fullscreen_offer() {
    dialog_clicks::offer();
}

/// permissions-answer-clicks-120x40.json, the questions of /permissions (f02-terminal-interaction
/// R22).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn dialog_clicks_on_the_answers_of_permissions() {
    dialog_clicks::permissions_answers();
}

/// window-activation-clicks-120x40.json, perm_early (f02-terminal-interaction R65): the click
/// that comes with the window's focus leaves the Bash prompt as it was, and the next one answers
/// it. The focus report and the click are one write, so that no wait separates them.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_click_that_brings_the_window_to_the_front_answers_no_prompt() {
    let probe = Probe::with_short_home();
    // Long enough that the prompt's second choice wraps, as the recording's does. Ryuzi's prompt
    // has no auto mode choice, so "1. Yes" is drawn one row lower than recorded.
    let workspace = probe.dir_of_length(72);
    probe.seed_profile(&[&workspace]);
    let root = probe.dir("mock");
    let call = r#"{"command":"mkdir m1","description":"Create directory m1"}"#;
    let scripts = [
        tool_use_script("msg_call", "toolu_1", "Bash", call),
        text_script("msg_done", "DONE-1."),
    ];
    let mut args = vec!["--target-model".to_owned(), "claude-opus-5-5".to_owned()];
    for (index, script) in scripts.iter().enumerate() {
        let path = root.join(format!("{index}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let click = "\x1b[<0;8;35M\x1b[<0;8;35m";
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        text("go", "Go."),
        keys("enter", &["Enter"]),
        wait_for("prompt", "Do you want to proceed?"),
        // A prompt takes no click in its first 300 ms.
        sleep("settled", 400),
        raw("away", "\x1b[O"),
        raw("activate", &format!("\x1b[I{click}")),
        // Longer than an answer takes to close the prompt.
        sleep("activated", 700),
        raw("again", click),
        wait_for("done", "DONE-1."),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".to_owned()),
    ];
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &extra);
    assert_eq!(capture.exit_code(), 0);
    mock.finish();
    assert_eq!(row(capture.screen("prompt"), 34), " ❯ 1. Yes");
    assert!(shows(
        capture.screen("activated"),
        "Do you want to proceed?"
    ));
    assert!(workspace.join("m1").is_dir(), "the second click ran it");
}

/// A wrapped Workflow call row is copied as one line
/// (fixtures/terminal/background-wraps-copy-120x40.json, workflow, call-wrap).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_wrapped_workflow_call_row_is_copied_without_its_line_break() {
    let fixture = common::fixture("terminal/background-wraps-copy-120x40.json");
    let case = &fixture["cases"][0];
    let drag = &case["drags"][0];
    let script = fixture["inputs"]["script"].str();
    let input = format!(r#"{{"script":{}}}"#, fixture["inputs"]["script"].to_text());
    assert!(script.contains("name: 'wrap-one'"), "{script}");
    let probe = Probe::new();
    let root = probe.dir("mock");
    let queue = [
        tool_use_script("msg_call", "toolu_wrap", "Workflow", &input),
        text_script("msg_launched", "LAUNCHED-ONE"),
        text_script("msg_notified", "NOTIFIED-ONE"),
    ];
    let mut args = vec!["--target-model".to_owned(), "claude-opus-5-5".into()];
    for (i, script) in queue.iter().enumerate() {
        let path = root.join(format!("{i}.sse"));
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".into(), path.display().to_string()]);
    }
    let mock =
        MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
    let settings = probe.dir("home/workspace/.ryuzi");
    fs::write(
        settings.join("settings.local.json"),
        r#"{"permissions":{"allow":["Workflow"]}}"#,
    )
    .unwrap();
    let cell = |end: &str| {
        (
            drag[end][0].integer() as usize,
            drag[end][1].integer() as usize,
        )
    };
    let (from, to) = (cell("from"), cell("to"));
    let report = [(0, 'M', from), (32, 'M', to), (0, 'm', to)]
        .map(|(button, end, (row, column))| mouse::report(button, row as i64, column as i64, end))
        .concat();
    let mut steps = vec![
        wait_for("ready", &format!("{PRODUCT} v{VERSION}")),
        raw("run", "Run it.\r"),
        wait_for("notified", "NOTIFIED-ONE"),
        wait_for("done", " · done "),
        raw("drag", &report),
        wait_for_inverse("selected", from.0, from.1),
        raw("clear", "\x1b[<0;101;5M\x1b[<0;101;5m"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let (capture, writes) = run(&probe, mock, &steps, None, None);
    for at in [from.0, to.0] {
        assert_eq!(
            row(capture.screen("notified"), at).trim_end(),
            case["rows"][at.to_string().as_str()].str()
        );
    }
    assert_eq!(writes, [drag["write"].str()]);
}
