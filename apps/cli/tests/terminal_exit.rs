//! Leaving the shell on a Windows pseudo console, driven through `tools/conpty-capture` and
//! checked against the terminal fixtures after Ryuzi's identity substitutions (seams S2 and
//! S4): the exit paths under cmd.exe, a forced termination and what the next launches make of it
//! (Ryuzi's boot record in `.ryuzi.json`, compared under ADR 0015 as clearance settles), and
//! the console modes around an interactive launch; and the 120x40 recordings of the Ctrl+C exit
//! window, Esc then Ctrl+C in the classic renderer, a kill on the reply frame before and after
//! the boot check, and the boot check under classic settings; and leaving a Session in a
//! worktree.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;
#[path = "terminal_exit/worktree.rs"]
mod worktree;

use std::env;
use std::fs::{self, OpenOptions};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    acting, assert_drawn_cursor, assert_restored, assert_rows, assert_shell_modes, busy_failure,
    composer_header, drawn_rows, exit_after_first_ctrl_c, exit_by_ctrl_c_twice, exit_failure,
    exit_pair_failure, hint_ran_out, keys, keys_apart, post, quick, row, sleep, substitute,
    terminate, terminate_when_raw, text, wait_exit, wait_for, wait_for_inverse, wait_gone, Capture,
    Probe, Step, EXIT_FIRST, PRODUCT, VERSION,
};

const SIZE: (usize, usize) = (120, 40);
const CTRL_C_HINT: &str = "  Press Ctrl-C again to exit";
const CTRL_D_HINT: &str = "  Press Ctrl-D again to exit";
/// The configured Model's effort indicator on the classic footer's right.
const EFFORT: &str = "◐ medium · /effort";
/// The modes the fullscreen renderer writes again before a key read more than 5 s after the
/// previous one (fixtures/terminal/exit-paths.json timedEffects.modeRewrite).
const REWRITE: &str =
    "\x1b[?2004h\x1b[<u\x1b[>5u\x1b[>4;2m\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h";
/// The classic renderer's rewrite: the same without the mouse modes, which it never sets
/// (timedEffects.classicRenderer.modeRewrite).
const CLASSIC_REWRITE: &str = "\x1b[?2004h\x1b[<u\x1b[>5u\x1b[>4;2m";
const BOOT_KEYS: [&str; 3] = [
    "fullscreenBootPending",
    "fullscreenBootStrikes",
    "fullscreenAutoDisabled",
];

fn composer() -> Step {
    wait_for("composer", &format!("{PRODUCT} v{VERSION}"))
}

fn shell_lines() -> Vec<String> {
    (1..=45).map(|n| format!("shell-line-{n}")).collect()
}

fn rule() -> String {
    "─".repeat(SIZE.0)
}

/// The last rows of the fullscreen composer: the draft, the rule below it and the footer.
fn composer_end(draft: &str, footer: &str) -> [(usize, String); 3] {
    [
        (37, format!("❯\u{a0}{draft}")),
        (38, rule()),
        (39, footer.to_owned()),
    ]
}

fn contains(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
}

/// The main screen's rows after the 45 shell lines, without trailing spaces.
fn after_shell(capture: &Capture) -> Vec<String> {
    let transcript = capture.transcript();
    assert_eq!(transcript[..45], shell_lines()[..], "the shell lines");
    transcript[45..]
        .iter()
        .map(|line| line.trim_end_matches(' ').to_owned())
        .collect()
}

/// The classic frame that /tui fullscreen leaves on the main screen, still there after the
/// fullscreen renderer exits: the header and two blank rows, the command echoed after '❯' and an
/// ordinary space as the fixture's `afterExit` text writes it, a blank row, the comparator's
/// spinner row, a blank row and the busy composer, its drawn cursor in column 2. The cursor is in
/// column 0 of the row below the footer, with a blank row below it, as the comparator's relaunch
/// leaves it (evidence 325ce115 exit/e1 and e2 launch 6, and 2d8c94ed). Returns the screen row of
/// the emptied prompt.
fn assert_switched_from_classic(
    capture: &Capture,
    command: &str,
    after_exit: &str,
    shown: &str,
    context: &str,
) -> usize {
    let echo = format!("❯ {command}");
    assert!(
        after_exit.contains(&format!("'{echo}'")),
        "{context}: the fixture's echo row"
    );
    let mut expected: Vec<String> = composer_header(0, SIZE.0, shown)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    expected.extend([String::new(), String::new(), echo, String::new()]);
    expected.extend([
        "· Working…".into(),
        String::new(),
        rule(),
        "❯\u{a0}".into(),
        rule(),
    ]);
    expected.push("  ⏸ manual mode on · esc to interrupt".into());
    let rows = after_shell(capture);
    assert_eq!(rows.len(), expected.len(), "{context}: {rows:?}");
    for (index, (got, want)) in rows.iter().zip(&expected).enumerate() {
        assert_eq!(got, want, "{context}: row {index} after the shell lines");
    }
    let after = capture.screen("exit");
    let prompt = (0..SIZE.1)
        .rfind(|index| row(after, *index) == "❯\u{a0}")
        .expect("the emptied prompt");
    assert_drawn_cursor(after, prompt, 2, context);
    let cursor = after["cursor"]["row"].integer() as usize;
    assert_eq!(cursor, prompt + 3, "{context}: the cursor below the footer");
    assert_eq!(after["cursor"]["col"].integer(), 0, "{context}");
    assert!(cursor + 1 < SIZE.1, "{context}: no row below the cursor");
    assert_eq!(
        row(after, cursor + 1),
        "",
        "{context}: the row below the cursor"
    );
    prompt
}

/// A clean exit from the fullscreen renderer under cmd: status 0, the modes restored and the 45
/// shell lines exactly once, with the cursor in column 0 of the row after them.
fn assert_clean_fullscreen_exit(capture: &Capture, context: &str) {
    assert_eq!(capture.exit_code(), 0, "{context}");
    let after = capture.screen("exit");
    assert_restored(after, context);
    assert_eq!(
        capture.transcript(),
        shell_lines(),
        "{context}: main screen"
    );
    let last = (0..SIZE.1)
        .find(|index| row(after, *index) == "shell-line-45")
        .expect("shell-line-45 on screen");
    assert_eq!(
        after["cursor"]["row"].integer() as usize,
        last + 1,
        "{context}"
    );
    assert_eq!(after["cursor"]["col"].integer(), 0, "{context}");
}

/// The fullscreen* keys of the global state file.
fn boot_keys(probe: &Probe) -> Vec<(String, Json)> {
    let Json::Object(members) = probe.global_state() else {
        panic!("not an object")
    };
    members
        .into_iter()
        .filter(|(name, _)| BOOT_KEYS.contains(&name.as_str()))
        .collect()
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn exit_paths_under_cmd() {
    let fixture = common::fixture("terminal/exit-paths.json");
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings("{\n  \"theme\": \"auto\"\n}\n");
    let shown = workspace.to_string_lossy().into_owned();

    // Ctrl+C once, the hint's window, then Ctrl+D twice after more than 5 s.
    let mut steps = vec![composer()];
    steps.extend(drawn_rows(
        keys("ctrl-c", &["Ctrl+C"]),
        &composer_end("", CTRL_C_HINT),
        SIZE.1,
    ));
    steps.push(quick(wait_gone("ctrl-c-expired", CTRL_C_HINT)));
    steps.push(sleep("idle", 5300));
    steps.extend(drawn_rows(
        keys("ctrl-d-1", &["Ctrl+D"]),
        &composer_end("", CTRL_D_HINT),
        SIZE.1,
    ));
    steps.extend([keys("ctrl-d-2", &["Ctrl+D"]), wait_exit("exit")]);
    let capture = probe.launch_under_cmd(&workspace, SIZE, &steps);
    let context = "Ctrl+C, then Ctrl+D twice";
    assert_rows(
        capture.screen("ctrl-c"),
        &[(37, "❯\u{a0}".into()), (39, CTRL_C_HINT.into())],
        context,
    );
    let ctrl_c = capture.input_times("ctrl-c input")[0];
    // The last output of the frame that ends the hint.
    let gone = capture.snapshot_time("ctrl-c-expired");
    let expiry = capture
        .output_times()
        .into_iter()
        .take_while(|at| *at <= gone)
        .last()
        .expect("the hint's expiry");
    assert!(
        (700..=900).contains(&(expiry - ctrl_c)),
        "{context}: the Ctrl-C hint lasted {} ms",
        expiry - ctrl_c
    );
    assert_eq!(
        row(capture.screen("idle"), 39),
        common::shell::DEFAULT_FOOTER,
        "{context}"
    );
    let ctrl_d = capture.input_times("ctrl-d-1 input")[0];
    assert!(ctrl_d - ctrl_c > 5000, "the test's own pacing");
    // A key's output: what arrived by its write and by the wait for its frame.
    let written = |label: &str| {
        let input = capture.raw_of(&format!("{label} input"));
        [input, capture.raw_of(label)].concat()
    };
    assert!(
        contains(&written("ctrl-d-1"), REWRITE),
        "{context}: no mode rewrite before the late Ctrl+D"
    );
    assert!(
        !contains(&written("ctrl-c"), "\x1b[?2004h"),
        "{context}: a mode rewrite before the early Ctrl+C"
    );
    assert_eq!(
        row(capture.screen("ctrl-d-1"), 39),
        CTRL_D_HINT,
        "{context}"
    );
    assert_clean_fullscreen_exit(&capture, context);

    // Ctrl+D deletes forward in a draft without arming exit; Ctrl+C clears and arms.
    let mut steps = vec![composer()];
    steps.extend(drawn_rows(
        text("draft", "draft text"),
        &[(37, "❯\u{a0}draft text".into())],
        SIZE.1,
    ));
    steps.push(acting(keys("home", &["Home"])));
    steps.push(wait_for_inverse("home", 37, 2));
    steps.extend(drawn_rows(
        keys("ctrl-d", &["Ctrl+D"]),
        &composer_end("raft text", common::shell::DRAFT_FOOTER),
        SIZE.1,
    ));
    steps.extend(drawn_rows(
        keys("ctrl-c-1", &["Ctrl+C"]),
        &composer_end("", CTRL_C_HINT),
        SIZE.1,
    ));
    steps.extend([keys("ctrl-c-2", &["Ctrl+C"]), wait_exit("exit")]);
    let capture = probe.launch_under_cmd(&workspace, SIZE, &steps);
    let context = "Ctrl+D and Ctrl+C with a draft";
    assert_drawn_cursor(capture.screen("draft"), 37, 12, context);
    assert_drawn_cursor(capture.screen("home"), 37, 2, context);
    assert_rows(
        capture.screen("ctrl-d"),
        &[
            (37, "❯\u{a0}raft text".into()),
            (39, common::shell::DRAFT_FOOTER.into()),
        ],
        context,
    );
    assert_rows(
        capture.screen("ctrl-c-1"),
        &[(37, "❯\u{a0}".into()), (39, CTRL_C_HINT.into())],
        context,
    );
    assert_clean_fullscreen_exit(&capture, context);

    // /exit.
    let steps = [
        composer(),
        text("command", "/exit"),
        keys("enter", &["Enter"]),
        wait_exit("exit"),
    ];
    let capture = probe.launch_under_cmd(&workspace, SIZE, &steps);
    assert_clean_fullscreen_exit(&capture, "/exit");
    let history = probe.history();
    assert_eq!(history.len(), 1, "/exit: history");
    assert_eq!(history[0]["display"].str(), "/exit");
    assert_eq!(history[0]["pastedContents"], Json::Object(Vec::new()));
    assert_eq!(history[0]["project"].str(), shown);
    assert!(history[0]["timestamp"].integer() > 1_700_000_000_000);
    assert!(!history[0]["sessionId"].str().is_empty());

    // /tui classic from the fullscreen renderer.
    let launch = &fixture["launches"].array()[3]["steps"][2]["expect"]["mainScreenFromShellOutput"];
    let steps = [
        composer(),
        text("command", "/tui classic"),
        quick(keys("switch", &["Enter"])),
        wait_for("classic", launch[4].str()),
        keys("ctrl-c-1", &["Ctrl+C"]),
        keys("ctrl-c-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let capture = probe.launch_under_cmd(&workspace, SIZE, &steps);
    let context = "/tui classic";
    let switched = capture.screen("classic");
    assert_eq!(switched["buffer"].str(), "main", "{context}");
    assert_shell_modes(switched, false, context);
    let rows = after_shell(&capture);
    let header: Vec<String> = composer_header(0, SIZE.0, &shown)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    assert_eq!(rows[..3], header[..], "{context}: header");
    assert_eq!(rows[3], "", "{context}");
    assert_eq!(rows[4], launch[4].str(), "{context}: the switch notice");
    let prompt = rows
        .iter()
        .rposition(|text| text == "❯\u{a0}")
        .expect("the prompt");
    assert_eq!(rows[prompt - 1], rule(), "{context}");
    assert_eq!(rows[prompt + 1], rule(), "{context}");
    assert_eq!(capture.exit_code(), 0, "{context}");
    assert_restored(capture.screen("exit"), context);
    assert_eq!(
        probe.settings(),
        Json::parse(r#"{"theme": "auto", "tui": "default"}"#),
        "{context}: settings.json"
    );

    // The classic renderer, then /tui fullscreen after more than 5 s without input.
    let launch = &fixture["launches"].array()[4];
    let command = launch["steps"][1]["text"].str();
    let expect = &launch["steps"][1]["expect"]["rows"];
    let notice = substitute(expect["5"].str(), SIZE.0, &shown);
    let steps = [
        composer(),
        sleep("idle", 5300),
        text("command", command),
        quick(keys("switch", &["Enter"])),
        wait_for("fullscreen", &notice),
        keys("ctrl-c-1", &["Ctrl+C"]),
        keys("ctrl-c-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let capture = probe.launch_under_cmd(&workspace, SIZE, &steps);
    let context = "/tui fullscreen";
    let first = capture.screen("composer");
    assert_eq!(first["buffer"].str(), "main", "{context}");
    assert_shell_modes(first, false, context);
    assert!(
        contains(capture.raw_of("command"), CLASSIC_REWRITE),
        "{context}: no mode rewrite before the late key"
    );
    assert!(
        !contains(capture.raw_of("command"), "\x1b[?1000h"),
        "{context}: the classic renderer's rewrite set the mouse modes"
    );
    let switched = capture.screen("fullscreen");
    assert_eq!(switched["buffer"].str(), "alternate", "{context}");
    assert_shell_modes(switched, true, context);
    let mut expected = composer_header(1, SIZE.0, &shown);
    expected.push((5, notice));
    expected.push((37, "❯\u{a0}".into()));
    expected.push((39, common::shell::DEFAULT_FOOTER.into()));
    assert_rows(switched, &expected, context);
    assert_eq!(capture.exit_code(), 0, "{context}");
    let after = capture.screen("exit");
    assert_restored(after, context);
    let after_exit = launch["steps"][2]["expect"]["afterExit"].str();
    let prompt = assert_switched_from_classic(&capture, command, after_exit, &shown, context);
    // No resume hint follows, so the blank row below the cursor is the screen's last.
    assert_eq!(
        prompt + 3,
        SIZE.1 - 2,
        "{context}: the row below the cursor"
    );
    assert_eq!(
        probe.settings(),
        Json::parse(r#"{"theme": "auto", "tui": "fullscreen"}"#),
        "{context}: settings.json"
    );
    let displays: Vec<String> = probe
        .history()
        .iter()
        .map(|record| record["display"].str().to_owned())
        .collect();
    assert_eq!(displays, ["/exit", "/tui classic", "/tui fullscreen"]);
    assert!(
        boot_keys(&probe).is_empty(),
        "boot keys left: {:?}",
        boot_keys(&probe)
    );
    probe.assert_no_provider_request();
}

/// The host name a boot record names: the machine's DNS host name.
fn host_name() -> String {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetComputerNameExW(format: i32, buffer: *mut u16, size: *mut u32) -> i32;
    }
    let mut buffer = [0u16; 256];
    let mut size = buffer.len() as u32;
    // SAFETY: the buffer and its size are valid; 1 is ComputerNameDnsHostname.
    let ok = unsafe { GetComputerNameExW(1, buffer.as_mut_ptr(), &mut size) };
    assert_ne!(ok, 0, "GetComputerNameExW");
    String::from_utf16_lossy(&buffer[..size as usize])
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// A notice as the comparator wrote it, one line wrapped by the terminal at 120 columns, rebuilt
/// from the fixture's two rows and written with Ryuzi's name, wrapped again at 120 columns.
fn notice_rows(rows: &Json) -> Vec<String> {
    let rows = rows.strings();
    let original = format!(
        "{:<120}{}",
        rows[0].replace("{productName}", "Claude Code"),
        rows[1].replace("{productName}", "Claude Code")
    );
    let ours: Vec<char> = original.replace("Claude Code", PRODUCT).chars().collect();
    ours.chunks(120)
        .map(|chunk| chunk.iter().collect::<String>().trim_end().to_owned())
        .collect()
}

/// The classic frame's rows from its header to its prompt row and rule.
fn classic_top(shown: &str) -> Vec<String> {
    let mut rows: Vec<String> = composer_header(0, SIZE.0, shown)
        .into_iter()
        .map(|(_, text)| text)
        .collect();
    rows.extend([
        String::new(),
        String::new(),
        rule(),
        "❯\u{a0}".into(),
        rule(),
    ]);
    rows
}

fn pending(probe: &Probe) -> Vec<(String, Json)> {
    match probe.global_state().get("fullscreenBootPending") {
        Some(Json::Object(entries)) => entries.clone(),
        None => Vec::new(),
        Some(other) => panic!("fullscreenBootPending: {other:?}"),
    }
}

fn strikes(probe: &Probe) -> Option<Json> {
    probe.global_state().get("fullscreenBootStrikes").cloned()
}

/// The harness's records and inputs of a launch that `steps` end, whose n-th pair was written
/// `pairs[n].0` ms apart and whose wait after it saw the exit, or not, as `pairs[n].1` says. The
/// run stops with the last of `pairs`.
fn exit_records(steps: &[Step], pairs: &[(i64, bool)]) -> (Vec<Json>, Vec<Json>) {
    let (mut records, mut inputs) = (Vec::new(), Vec::new());
    let mut at = 1_000;
    for (index, step) in steps.iter().take(2 * pairs.len()).enumerate() {
        let action = step.json();
        let (gap, exited) = pairs[index / 2];
        let outcome = match action.get("keys") {
            Some(keys) => {
                for press in 0..keys.array().len() {
                    let at = at + gap * press as i64;
                    inputs.push(Json::parse(&format!(
                        r#"{{"atMs": {at}, "step": {index}, "origin": "key:Ctrl+C"}}"#
                    )));
                }
                "{}".to_owned()
            }
            None => format!(r#"{{"matched": {exited}}}"#),
        };
        at += 15_000;
        records.push(Json::parse(&format!(
            r#"{{"index": {index}, "label": {}, "action": {}, "outcome": {outcome}}}"#,
            action["label"].to_text(),
            action.to_text(),
        )));
    }
    (records, inputs)
}

/// A pair the harness wrote too far apart is written again, at most five in all, and does not
/// count against the program.
#[test]
fn pairs_written_late_are_written_again() {
    let steps = exit_by_ctrl_c_twice();
    let kinds = |kind: &str| {
        let steps = steps.iter().map(Step::json);
        steps.filter(|step| step.get(kind).is_some()).count()
    };
    assert_eq!((kinds("keys"), kinds("waitExit")), (5, 5));
    let required: Vec<usize> = (0..steps.len())
        .filter(|&at| steps[at].json().get("required").is_some())
        .collect();
    assert_eq!(
        required,
        [9],
        "only the wait after the last pair has to pass"
    );

    for late in 0..=4 {
        let mut pairs = vec![(801, false); late];
        pairs.push((300, true));
        let (records, inputs) = exit_records(&steps, &pairs);
        assert_eq!(
            exit_failure(&records, &inputs, &[]),
            None,
            "{late} late pairs"
        );
    }
}

/// A pair written within the window that did not end the program fails the launch, whichever pair
/// it is and whatever came after it.
#[test]
fn a_pair_in_the_window_without_an_exit_fails_whatever_follows() {
    let steps = exit_by_ctrl_c_twice();
    for late in 0..=4 {
        for after in [&[][..], &[(300, true)], &[(900, false), (300, true)]] {
            let mut pairs = vec![(801, false); late];
            pairs.push((800, false));
            pairs.extend(after);
            pairs.truncate(5);
            let (records, inputs) = exit_records(&steps, &pairs);
            let failure =
                exit_failure(&records, &inputs, &[]).unwrap_or_else(|| panic!("{pairs:?}"));
            assert!(failure.contains("written 800 ms apart"), "{failure}");
        }
    }
}

/// The same when the first pair's presses are two steps.
#[test]
fn a_pair_of_two_steps_is_measured_between_them() {
    let steps: Vec<Step> = [keys("ctrl-c-1", &["Ctrl+C"])]
        .into_iter()
        .chain(exit_after_first_ctrl_c("ctrl-c-1"))
        .collect();
    let launch = |second: i64| {
        let record = |index: usize, outcome: &str| {
            let action = steps[index].json();
            Json::parse(&format!(
                r#"{{"index": {index}, "label": {}, "action": {}, "outcome": {outcome}}}"#,
                action["label"].to_text(),
                action.to_text(),
            ))
        };
        let press = |step: usize, at: i64| {
            Json::parse(&format!(
                r#"{{"atMs": {at}, "step": {step}, "origin": "key:Ctrl+C"}}"#
            ))
        };
        let records = [
            record(0, "{}"),
            record(1, "{}"),
            record(2, r#"{"matched": false}"#),
        ];
        exit_failure(&records, &[press(0, 100), press(1, second)], &[])
    };
    assert!(launch(900).is_some());
    assert_eq!(launch(901), None);
}

/// Two presses the harness wrote in time, but that reached the shell further apart than the window,
/// are no failure of the program.
#[test]
fn a_pair_the_console_held_back_does_not_count() {
    let steps = exit_by_ctrl_c_twice();
    let (records, inputs) = exit_records(&steps, &[(500, false), (300, true)]);
    let first = inputs[0]["atMs"].integer();
    let failure = |reads: &[i64]| exit_failure(&records, &inputs, reads);
    assert_eq!(failure(&[first, first + 801]), None);
    assert!(failure(&[first, first + 800]).is_some());
    // Both presses in one read, and none that was read, as by a shell that hangs.
    assert!(failure(&[first + 900]).is_some());
    assert!(failure(&[]).is_some());
    // The presses of the pair after it are not this one's.
    let next = inputs[2]["atMs"].integer();
    assert!(failure(&[first, first + 500, next, next + 900]).is_some());
}

/// A shell that is busy with an input for seconds fails its launch, unless the machine had no
/// processor for it.
#[test]
fn a_shell_busy_by_its_own_work_fails() {
    let handled = |took: u64, idle: u64| {
        busy_failure(&format!(
            "7 read 0 1\n7 done 0 12 80\n7 read 9 6000\n7 done 9 {took} {idle}\n"
        ))
    };
    assert!(handled(5_001, 30).unwrap().contains("busy for 5001 ms"));
    assert_eq!(handled(5_000, 100), None);
    assert_eq!(handled(17_000, 29), None);
    assert_eq!(busy_failure("7 read 0 1\n7 do"), None);
}

/// So does one that takes over a second for most of its keys. A slow input among fast ones, as a
/// long prompt is, or two keys alone do not tell that.
#[test]
fn a_shell_slow_with_most_of_its_input_fails() {
    let handled = |inputs: &[(u64, u64)]| {
        let done = |(took, idle): &(u64, u64)| format!("7 read 9 1\n7 done 9 {took} {idle}\n");
        busy_failure(&inputs.iter().map(done).collect::<String>())
    };
    let (slow, fast) = ((1_001, 30), (1_000, 90));
    let failure = handled(&[slow, fast, slow, fast, slow]).unwrap();
    assert!(failure.contains("3 of the 5 inputs"), "{failure}");
    assert_eq!(handled(&[slow, fast, slow, fast, slow, fast]), None);
    assert_eq!(handled(&[slow, slow]), None);
    assert_eq!(handled(&[(1_900, 29); 9]), None);
}

/// A second press that arrived within the window but was taken up after it can end a frame without
/// the first one's hint. One taken up in time cannot.
#[test]
fn a_hint_runs_out_before_a_late_second_press() {
    assert!(hint_ran_out(&[(0, 5), (790, 830)]));
    assert!(hint_ran_out(&[(0, 5), (2_000, 2_005), (2_300, 2_900)]));
    assert!(!hint_ran_out(&[(0, 5), (300, 305)]));
    assert!(!hint_ran_out(&[(0, 5), (2_000, 2_005), (2_300, 2_305)]));
    assert!(!hint_ran_out(&[(0, 900)]));
}

/// A shell that takes each key a second late still has drawn it on the screen of the key's step,
/// and two presses with a step's wait between them, further apart than the window, are followed
/// by a pair in time.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_steps_screen_shows_what_a_late_shell_did() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let steps = [
        composer(),
        text("typed", "abc"),
        keys("back", &["Backspace"]),
        keys("empty", &["Ctrl+U"]),
        keys("ctrl-c-1", &["Ctrl+C"]),
        keys("ctrl-c-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let late = [("INPUT_TAKEN_LATE_MS", "1000".to_owned())];
    let capture = probe.launch_with(&[], &workspace, SIZE, &steps, &late);
    let row = |label: &str| row(capture.screen(label), 37).trim_end().to_owned();
    assert_eq!(row("typed"), "❯\u{a0}abc");
    assert_eq!(row("back"), "❯\u{a0}ab");
    assert_eq!(row("empty"), "❯");
    assert_eq!(capture.exit_code(), 0);
}

/// The exit pair split over two steps, its presses read by the harness's input times: a pair
/// written within the 800 ms window ends the program at the first wait, and a launch whose pair
/// did not would fail whatever the pair written again did; a pair written further apart, delayed
/// here at the test seam, does not end it, is written again, and the launch passes. The window at
/// the reader is checked by `exit_window_uses_reads` (terminal/mode/tests/pair_reads.rs).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn late_ctrl_c_writes_are_told_from_a_broken_exit() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    for delay in [None, Some(1000)] {
        let context = format!("Ctrl+C pair delayed by {delay:?} ms");
        let mut steps = vec![
            composer(),
            wait_for("frame", common::shell::DEFAULT_FOOTER),
            keys("ctrl-c-1", &["Ctrl+C"]),
        ];
        steps.extend(delay.map(|ms| sleep("late", ms)));
        steps.extend(exit_after_first_ctrl_c("ctrl-c-1"));
        let capture = probe.launch(&workspace, SIZE, &steps);
        assert_eq!(capture.exit_code(), 0, "{context}");
        let times = capture.exit_pair_times();
        let gap = times[1] - times[0];
        let exited = capture.waited(EXIT_FIRST);
        println!("{context}: presses at {times:?} ms, exited at the first wait: {exited}");
        assert_eq!(exited, gap <= 800, "{context}: written {gap} ms apart");
        if delay.is_some() {
            assert!(gap > 800, "{context}: written {gap} ms apart");
            assert_eq!(capture.input_times("ctrl-c-twice-again").len(), 2);
            assert_eq!(exit_pair_failure(exited, &times), None, "{context}");
        } else {
            // Had this pair not ended the program, the pair written again would not hide it.
            assert!(exit_pair_failure(false, &times).is_some(), "{context}");
        }
    }
    // The steps the tests had before: one required wait after the split pair, which fails on a
    // pair written late as it would on an exit that is broken.
    let before = [
        composer(),
        wait_for("frame", common::shell::DEFAULT_FOOTER),
        keys("ctrl-c-1", &["Ctrl+C"]),
        sleep("late", 1000),
        keys("ctrl-c-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        probe.launch(&workspace, SIZE, &before)
    }));
    let payload = failed.err().expect("a late pair fails the steps of before");
    let message = payload
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_default();
    assert!(message.contains("required wait did not match"), "{message}");
    // It says which presses the shell read, and when: both, as far apart as they were written.
    let (_, reads) = message
        .split_once("Ctrl+C read by the shell: ")
        .expect("the presses the shell read");
    let arrivals: Vec<i64> = reads
        .split("; last output")
        .next()
        .unwrap()
        .split("at ")
        .filter_map(|read| read.split_once(" ms (held back")?.0.parse().ok())
        .collect();
    assert_eq!(arrivals.len(), 2, "{message}");
    assert!(arrivals[1] - arrivals[0] > 800, "{message}");
    // The rule on the harness's times: within the window means at most 800 ms apart.
    assert!(exit_pair_failure(false, &[100, 900]).is_some());
    assert_eq!(exit_pair_failure(false, &[100, 901]), None);
    assert_eq!(exit_pair_failure(true, &[100, 400]), None);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn forced_termination_strikes_and_fallback() {
    let fixture = common::fixture("terminal/forced-kill-second-strike.json");
    let launches = fixture["launches"].array();
    let notice_1 = notice_rows(&launches[1]["expect"]["notice"]["rows"]);
    let notice_2 = notice_rows(&launches[3]["expect"]["notice"]["rows"]);
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let shown = workspace.to_string_lossy().into_owned();
    let host = host_name();
    let one_strike = Json::parse(&format!(r#"{{"count": 1, "version": "{VERSION}"}}"#));
    // The harness ends the job at once; the wait sees the exit before the cleanup can, which
    // would take a program still running then for one it had to end itself.
    let killed = || {
        [
            composer(),
            sleep("running", 1500),
            terminate("kill"),
            wait_exit("killed"),
        ]
    };
    // The Ctrl+C pair after the frame's footer; a strike notice is drawn before the frame.
    let ctrl_c_twice = || {
        let mut steps = vec![
            composer(),
            wait_for("frame", common::shell::DEFAULT_FOOTER),
            keys("ctrl-c-1", &["Ctrl+C"]),
        ];
        steps.extend(exit_after_first_ctrl_c("ctrl-c-1"));
        steps
    };

    // A fullscreen launch killed before its boot check is healthy.
    let capture = probe.launch_under_cmd(&workspace, SIZE, &killed());
    let context = "the first kill";
    assert_eq!(capture.exit_code(), 1, "{context}");
    let kill = capture.screen("kill");
    assert_eq!(kill["buffer"].str(), "alternate", "{context}");
    assert_shell_modes(kill, true, context);
    assert_eq!(
        capture.transcript(),
        shell_lines(),
        "{context}: main screen"
    );
    let entries = pending(&probe);
    assert_eq!(entries.len(), 1, "{context}: pending entries");
    let (pid, entry) = &entries[0];
    assert!(pid.parse::<u32>().is_ok(), "{context}: {pid}");
    assert!(
        entry["startedAt"].integer() > now_ms() - 60_000,
        "{context}"
    );
    assert_eq!(entry["version"].str(), VERSION, "{context}");
    assert_eq!(entry["host"].str(), host, "{context}");
    assert_eq!(entry["platform"].str(), "windows", "{context}");
    assert_eq!(strikes(&probe), None, "{context}");

    // The relaunch: notice 1, the classic renderer and one strike; killing it adds none.
    let capture = probe.launch_under_cmd(&workspace, SIZE, &killed());
    let context = "the first strike";
    assert_eq!(capture.exit_code(), 1, "{context}");
    let kill = capture.screen("kill");
    assert_eq!(kill["buffer"].str(), "main", "{context}");
    assert_shell_modes(kill, false, context);
    let mut expected = notice_1.clone();
    expected.extend(classic_top(&shown));
    // forced-kill-second-strike.json, launch 3, with mode-cycle-no-auto-120x40.json row 39.
    expected.push(common::shell::DEFAULT_FOOTER.into());
    assert_eq!(after_shell(&capture), expected, "{context}");
    assert!(pending(&probe).is_empty(), "{context}: pending");
    assert_eq!(strikes(&probe), Some(one_strike.clone()), "{context}");

    // Fullscreen again, killed.
    let capture = probe.launch_under_cmd(&workspace, SIZE, &killed());
    let context = "the second kill";
    assert_eq!(
        capture.screen("kill")["buffer"].str(),
        "alternate",
        "{context}"
    );
    assert_eq!(capture.transcript(), shell_lines(), "{context}: no notice");
    assert_eq!(pending(&probe).len(), 1, "{context}");
    assert_eq!(strikes(&probe), Some(one_strike.clone()), "{context}");

    // The second strike turns fullscreen off, with notice 2.
    let capture = probe.launch_under_cmd(&workspace, SIZE, &ctrl_c_twice());
    let context = "the second strike";
    assert_eq!(capture.exit_code(), 0, "{context}");
    let mut expected = notice_2.clone();
    expected.extend(classic_top(&shown));
    let after = capture.screen("exit");
    let hint = capture.last_hint(after, CTRL_C_HINT, common::shell::DEFAULT_FOOTER);
    expected.push(hint.into());
    assert_eq!(after_shell(&capture), expected, "{context}");
    assert_restored(after, context);
    let footer = (0..SIZE.1)
        .rfind(|index| row(after, *index) == hint)
        .expect("the footer");
    assert_eq!(
        after["cursor"]["row"].integer() as usize,
        footer + 1,
        "{context}"
    );
    assert_eq!(after["cursor"]["col"].integer(), 0, "{context}");
    let state = probe.global_state();
    assert_eq!(state.get("fullscreenBootPending"), None, "{context}");
    assert_eq!(state.get("fullscreenBootStrikes"), None, "{context}");
    let disabled = state["fullscreenAutoDisabled"].clone();
    assert_eq!(disabled["version"].str(), VERSION, "{context}");
    assert_eq!(disabled["strikes"].integer(), 2, "{context}");
    assert!(disabled["at"].integer() > now_ms() - 120_000, "{context}");

    // Fullscreen stays off, silently.
    let capture = probe.launch_under_cmd(&workspace, SIZE, &ctrl_c_twice());
    let context = "turned off";
    let mut expected = classic_top(&shown);
    let after = capture.screen("exit");
    let hint = capture.last_hint(after, CTRL_C_HINT, common::shell::DEFAULT_FOOTER);
    expected.push(hint.into());
    assert_eq!(after_shell(&capture), expected, "{context}");
    assert_eq!(
        boot_keys(&probe),
        [("fullscreenAutoDisabled".into(), disabled)]
    );

    // /tui fullscreen clears the state and leaves the classic frame as exit-paths.json's
    // launch does; the comparator's resume hint below it waits for M3. A later launch is
    // fullscreen and leaves no boot key.
    let launch = &launches[5];
    let command = launch["keys"][0]["text"].str();
    // The relaunched process's fullscreen frame shows the switch notice of launch 7.
    let mut steps = vec![
        composer(),
        text("command", command),
        quick(keys("switch-key", &["Enter"])),
        wait_for("switch", "  ✔ Using flicker-free rendering"),
        keys("ctrl-c-1", &["Ctrl+C"]),
    ];
    steps.extend(exit_after_first_ctrl_c("ctrl-c-1"));
    let capture = probe.launch_under_cmd(&workspace, SIZE, &steps);
    assert_eq!(capture.screen("switch")["buffer"].str(), "alternate");
    assert_eq!(capture.exit_code(), 0);
    let exit = launch["expect"]["exit"].str();
    assert_switched_from_classic(&capture, command, exit, &shown, "/tui fullscreen when off");
    assert!(boot_keys(&probe).is_empty(), "after /tui fullscreen");
    let capture = probe.launch_under_cmd(&workspace, SIZE, &ctrl_c_twice());
    assert_eq!(capture.screen("composer")["buffer"].str(), "alternate");
    assert_clean_fullscreen_exit(&capture, "fullscreen again");
    assert!(boot_keys(&probe).is_empty(), "after a clean exit");
    probe.assert_no_provider_request();
}

/// A process id that no process holds any more: a child that has already exited.
fn dead_pid() -> u32 {
    let system_root = env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let mut child = Command::new(format!(r"{system_root}\System32\cmd.exe"))
        .args(["/d", "/c", "exit"])
        .spawn()
        .unwrap();
    let pid = child.id();
    child.wait().unwrap();
    // Windows gives the ID to another process once every handle of this one is closed.
    std::mem::forget(child);
    pid
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn seeded_pending_entries_by_age_host_and_process() {
    let expiry = common::fixture("terminal/fullscreen-pending-expiry.json");
    let notice = notice_rows(&expiry["cases"][0]["expect"]["notice"]["rows"]);
    let host = host_name();
    let live = std::process::id();
    let dead = dead_pid();
    let minutes = |n: i64| now_ms() - n * 60_000;
    let days = |n: i64| now_ms() - n * 86_400_000;
    let entry = |started: i64, host: &str| {
        Json::parse(&format!(
            r#"{{"startedAt": {started}, "version": "{VERSION}", "host": "{host}", "platform": "windows"}}"#
        ))
    };
    struct Case {
        name: &'static str,
        seed: Vec<(String, Json)>,
        classic: bool,
        notice: bool,
        /// The pending entries left after the launch's clean exit.
        left: Vec<String>,
        strikes: bool,
    }
    let pending = |entries: Vec<(u32, Json)>| {
        vec![(
            "fullscreenBootPending".to_string(),
            Json::Object(
                entries
                    .into_iter()
                    .map(|(pid, entry)| (pid.to_string(), entry))
                    .collect(),
            ),
        )]
    };
    let cases = [
        Case {
            name: "dead, 11 minutes",
            seed: pending(vec![(dead, entry(minutes(11), &host))]),
            classic: true,
            notice: true,
            left: vec![],
            strikes: true,
        },
        Case {
            name: "dead, 31 days",
            seed: pending(vec![(dead, entry(days(31), &host))]),
            classic: true,
            notice: true,
            left: vec![],
            strikes: true,
        },
        Case {
            name: "live, 11 minutes",
            seed: pending(vec![(live, entry(minutes(11), &host))]),
            classic: false,
            notice: false,
            left: vec![],
            strikes: false,
        },
        Case {
            name: "live reused id, 2 minutes",
            seed: pending(vec![(live, entry(minutes(2), &host))]),
            classic: false,
            notice: false,
            left: vec![live.to_string()],
            strikes: false,
        },
        Case {
            name: "mixed",
            seed: pending(vec![
                (live, entry(minutes(9), &host)),
                (dead, entry(days(31), "other-host")),
                (dead + 4, entry(days(29), "other-host")),
            ]),
            classic: false,
            notice: false,
            left: vec![live.to_string(), (dead + 4).to_string()],
            strikes: false,
        },
        Case {
            name: "turned off 31 days ago",
            seed: vec![(
                "fullscreenAutoDisabled".to_string(),
                Json::parse(&format!(
                    r#"{{"version": "{VERSION}", "at": {}, "strikes": 2}}"#,
                    days(31)
                )),
            )],
            classic: true,
            notice: false,
            left: vec![],
            strikes: false,
        },
    ];
    for case in cases {
        let context = case.name;
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let shown = workspace.to_string_lossy().into_owned();
        let seed = case.seed.clone();
        probe.edit_global_state(|members| members.extend(seed));
        let steps = [
            composer(),
            keys("ctrl-c-1", &["Ctrl+C"]),
            keys("ctrl-c-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ];
        let capture = probe.launch(&workspace, SIZE, &steps);
        assert_eq!(capture.exit_code(), 0, "{context}");
        let first = capture.screen("composer");
        let buffer = if case.classic { "main" } else { "alternate" };
        assert_eq!(first["buffer"].str(), buffer, "{context}");
        if case.classic {
            let mut expected = match case.notice {
                true => notice.clone(),
                false => Vec::new(),
            };
            expected.extend(classic_top(&shown));
            let rows: Vec<String> = (0..expected.len()).map(|index| row(first, index)).collect();
            assert_eq!(rows, expected, "{context}");
        }
        // The order of the entries is not compared (ADR 0015).
        let mut left: Vec<String> = self::pending(&probe)
            .into_iter()
            .map(|(pid, _)| pid)
            .collect();
        left.sort();
        let mut kept = case.left.clone();
        kept.sort();
        assert_eq!(left, kept, "{context}: pending entries");
        let one = Json::parse(&format!(r#"{{"count": 1, "version": "{VERSION}"}}"#));
        assert_eq!(strikes(&probe), case.strikes.then_some(one), "{context}");
        if let Some((_, disabled)) = case
            .seed
            .iter()
            .find(|(name, _)| name == "fullscreenAutoDisabled")
        {
            assert_eq!(
                probe.global_state().get("fullscreenAutoDisabled"),
                Some(disabled),
                "{context}: unchanged"
            );
        }
    }
}

/// The console-mode test's wrapper: this test, alone and printing as it runs.
const WRAPPER_TEST: &str = "interactive_console_mode_wrapper";
const WRAPPER_FLAGS: [&str; 5] = [
    "--exact",
    "--ignored",
    "--nocapture",
    "--test-threads=1",
    "--color=never",
];
/// Environment names the wrapper reads: where it writes the modes, the program it runs and the
/// label of its printed lines.
const REPORT: &str = "CONSOLE_MODE_REPORT";
const TARGET: &str = "CONSOLE_MODE_TARGET";
const LABEL: &str = "CONSOLE_MODE_LABEL";
/// The milliseconds after which the wrapper kills the program, when set.
const KILL: &str = "CONSOLE_MODE_KILL_MS";
/// Stop after the wrapper's own output so the test harness cannot move the cursor.
const KEEP_SCREEN: &str = "CONSOLE_MODE_KEEP_SCREEN";

/// The wrapper's report: the modes before and after, each sampled change and the exit code.
struct Report {
    before: (u32, u32),
    samples: Vec<(u32, u32)>,
    after: (u32, u32),
    code: i32,
}

fn read_report(path: &std::path::Path) -> Report {
    let text = fs::read_to_string(path).expect("the wrapper's report");
    let mut report = Report {
        before: (0, 0),
        samples: Vec::new(),
        after: (0, 0),
        code: -1,
    };
    for line in text.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        let modes = || {
            (
                fields[1].parse::<u32>().unwrap(),
                fields[2].parse::<u32>().unwrap(),
            )
        };
        match fields[0] {
            "before" => report.before = modes(),
            "sample" => report.samples.push(modes()),
            "after" => report.after = modes(),
            "exit" => report.code = fields[1].parse().unwrap(),
            other => panic!("report line {other:?}"),
        }
    }
    report
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn console_modes_after_ctrl_d_twice_and_a_forced_kill() {
    let fixture = common::fixture("terminal/console-mode-ctrld-and-kill-80x24.json");
    let hex = |text: &str| u32::from_str_radix(text.trim_start_matches("0x"), 16).unwrap();
    let wrappers = fixture["wrappers"].array();
    // Wrappers 0-3 cover both renderers by Ctrl+D twice and by a forced kill: fullscreen
    // Ctrl+D, classic Ctrl+D, fullscreen kill and classic kill. The recording names a fifth
    // wrapper, "control of the kill mode" (console-mode-ctrld-and-kill-80x24.json), which runs
    // the wrapper itself and holds no inputDuring or inputOnExit entry for a Ryuzi launch; it is
    // left out rather than guessing those values.
    for (index, label, classic) in [
        (0, "ctrld", false),
        (1, "ctrld", true),
        (2, "kill", false),
        (3, "kill", true),
    ] {
        let name = wrappers[index]["name"].str();
        let observed = &wrappers[index]["observed"];
        let input_before = hex(observed["inputBefore"].str());
        let during = hex(observed["inputDuring"].str());
        let input_after = hex(observed["inputAfter"].str());
        let output_before = hex(observed["outputBefore"].str());
        let output_during = hex(observed["outputDuring"].str());
        let output_after = hex(observed["outputAfter"].str());
        let code = observed["exitCode"].integer() as i32;
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        if classic {
            probe.write_settings(r#"{"tui":"default"}"#);
        } else {
            probe.write_settings("{\"theme\":\"auto\"}");
        }
        let report = probe.dir("report").join("modes.txt");
        let mut steps = vec![composer()];
        let mut extra = vec![
            (REPORT, report.to_string_lossy().into_owned()),
            (TARGET, env!("CARGO_BIN_EXE_ryuzi").to_owned()),
            (LABEL, label.to_owned()),
        ];
        match label {
            "ctrld" => steps.extend([
                sleep("idle", 2500),
                keys_apart("ctrl-d", &["Ctrl+D", "Ctrl+D"], 320),
            ]),
            _ => {
                extra.push((KILL, "3500".to_owned()));
                steps.push(wait_for("killed", &format!("[conmode {label}] child exit")));
            }
        }
        steps.push(wait_exit("exit"));
        let wrapper = env::current_exe().unwrap();
        let mut args = vec![WRAPPER_TEST];
        args.extend(WRAPPER_FLAGS);
        let capture = probe.launch_program(
            &wrapper.to_string_lossy(),
            &args,
            &workspace,
            (80, 24),
            &steps,
            &extra,
        );
        let context = format!("console modes, {name}");
        assert_eq!(capture.exit_code(), 0, "{context}: the wrapper");
        let report = read_report(&report);
        assert_eq!(
            report.before,
            (input_before, output_before),
            "{context}: before"
        );
        assert_eq!(
            report.after,
            (input_after, output_after),
            "{context}: after"
        );
        assert_eq!(report.code, code, "{context}: ryuzi's exit code");
        assert!(
            report.samples.iter().all(|(_, out)| *out == output_during),
            "{context}: output mode changed: {:?}",
            report.samples
        );
        let inputs: Vec<u32> = report.samples.iter().map(|(input, _)| *input).collect();
        let on_exit: Vec<u32> = observed["inputOnExit"]
            .strings()
            .iter()
            .map(|v| hex(v))
            .collect();
        let mut expected = vec![input_before];
        expected.extend(on_exit.iter().copied());
        let without_step = vec![input_before, during, input_before];
        assert!(
            inputs == expected || (label == "ctrld" && inputs == without_step),
            "{context}: input modes {inputs:x?}, expected {expected:x?}"
        );
        let transcript = capture.transcript();
        let before_line =
            format!("[conmode {label}-before] in={input_before:#06X} out={output_before:#06X}");
        match label {
            "ctrld" => {
                // The fullscreen composer drew only on the alternate screen; the classic one
                // leaves its last frame between the wrapper's lines.
                let at = transcript
                    .iter()
                    .position(|line| line.trim_end() == before_line)
                    .unwrap_or_else(|| panic!("{context}: {transcript:?}"));
                let after_line = format!(
                    "[conmode {label}-after] in={input_after:#06X} out={output_after:#06X}"
                );
                let after_at = transcript[at + 1..]
                    .iter()
                    .position(|line| line.trim_end() == after_line)
                    .map(|offset| at + 1 + offset)
                    .unwrap_or_else(|| panic!("{context}: {transcript:?}"));
                if !classic {
                    assert_eq!(after_at, at + 1, "{context}: the fullscreen main screen");
                }
                assert_eq!(
                    transcript[after_at + 1].trim_end(),
                    format!("[conmode {label}] child exit Some(0)"),
                    "{context}"
                );
                assert_restored(capture.screen("exit"), &context);
            }
            _ => {
                // The kill leaves every mode the renderer set: fullscreen leaves the alternate
                // screen and mouse modes too, the classic renderer neither.
                let screen = capture.screen("killed");
                let buffer = if classic { "main" } else { "alternate" };
                assert_eq!(screen["buffer"].str(), buffer, "{context}");
                assert_shell_modes(screen, !classic, &context);
            }
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn console_modes_around_an_interactive_launch() {
    let fixture = common::fixture("terminal/console-mode-interactive-80x24.json");
    let hex = |text: &str| u32::from_str_radix(text.trim_start_matches("0x"), 16).unwrap();
    let direct = &fixture["wrappers"][0]["observed"];
    let input_before = hex(direct["inputBefore"].str());
    let during = hex(direct["inputDuring"].str());
    let on_exit: Vec<u32> = direct["inputOnExit"]
        .strings()
        .iter()
        .map(|v| hex(v))
        .collect();
    let output = hex(direct["outputBefore"].str());
    for exit in ["ctrlc", "exit"] {
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let report = probe.dir("report").join("modes.txt");
        let mut steps = vec![composer(), sleep("idle", 2500)];
        match exit {
            "ctrlc" => steps.push(keys_apart("ctrl-c", &["Ctrl+C", "Ctrl+C"], 320)),
            _ => steps.extend([
                text("command", "/exit"),
                sleep("pause", 300),
                keys("enter", &["Enter"]),
            ]),
        }
        steps.push(wait_exit("exit"));
        let wrapper = env::current_exe().unwrap();
        let mut args = vec![WRAPPER_TEST];
        args.extend(WRAPPER_FLAGS);
        let capture = probe.launch_program(
            &wrapper.to_string_lossy(),
            &args,
            &workspace,
            (80, 24),
            &steps,
            &[
                (REPORT, report.to_string_lossy().into_owned()),
                (TARGET, env!("CARGO_BIN_EXE_ryuzi").to_owned()),
                (LABEL, exit.to_owned()),
            ],
        );
        let context = format!("exit by {exit}");
        assert_eq!(capture.exit_code(), 0, "{context}: the wrapper");
        let text = fs::read_to_string(&report).expect("the wrapper's report");
        let mut samples = Vec::new();
        let (mut before, mut after, mut code) = (None, None, None);
        for line in text.lines() {
            let fields: Vec<&str> = line.split(' ').collect();
            let modes = || {
                (
                    fields[1].parse::<u32>().unwrap(),
                    fields[2].parse::<u32>().unwrap(),
                )
            };
            match fields[0] {
                "before" => before = Some(modes()),
                "sample" => samples.push(modes()),
                "after" => after = Some(modes()),
                "exit" => code = Some(fields[1].parse::<i32>().unwrap()),
                other => panic!("report line {other:?}"),
            }
        }
        assert_eq!(before, Some((input_before, output)), "{context}: before");
        assert_eq!(after, Some((input_before, output)), "{context}: after");
        assert_eq!(code, Some(0), "{context}: ryuzi's exit code");
        assert!(
            samples.iter().all(|(_, out)| *out == output),
            "{context}: output mode changed: {samples:?}"
        );
        let inputs: Vec<u32> = samples.iter().map(|(input, _)| *input).collect();
        let mut expected = vec![input_before, during];
        expected.extend(on_exit[1..].iter().copied());
        let without_step: Vec<u32> = vec![input_before, during, input_before];
        assert!(
            inputs == expected || inputs == without_step,
            "{context}: input modes {inputs:x?}, expected {expected:x?}"
        );
        if inputs == without_step {
            eprintln!("{context}: the sampler did not see the 0x0007 step");
        }
        let transcript = capture.transcript();
        let before_line = format!(
            "[conmode {exit}-before] in={} out={}",
            direct["inputBefore"].str(),
            direct["outputBefore"].str()
        );
        let at = transcript
            .iter()
            .position(|line| line.trim_end() == before_line)
            .unwrap_or_else(|| panic!("{context}: {transcript:?}"));
        assert_eq!(
            transcript[at + 1].trim_end(),
            format!(
                "[conmode {exit}-after] in={} out={}",
                direct["inputAfter"].str(),
                direct["outputAfter"].str()
            ),
            "{context}: ryuzi left nothing on the main screen"
        );
        assert_eq!(
            transcript[at + 2].trim_end(),
            format!("[conmode {exit}] child exit Some(0)"),
            "{context}"
        );
    }
}

/// console-mode-classic-80x24.json: the classic renderer's console modes and exit status under
/// the wrapper, and the screen each exit leaves. Ryuzi does not draw the comparator's auto-mode
/// notice, which takes rows 5-9 at 80 columns, nor the
/// effort indicator, which waits for a Model.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn console_modes_in_the_classic_renderer() {
    let fixture = common::fixture("terminal/console-mode-classic-80x24.json");
    let hex = |text: &str| u32::from_str_radix(text.trim_start_matches("0x"), 16).unwrap();
    let columns = 80;
    for (index, exit) in [(0, "ctrlc"), (1, "exit")] {
        let observed = &fixture["wrappers"][index]["observed"];
        let input_before = hex(observed["inputBefore"].str());
        let during = hex(observed["inputDuring"].str());
        let output = hex(observed["outputDuring"].str());
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        probe.write_settings(r#"{"theme":"auto","tui":"default"}"#);
        let shown = workspace.to_string_lossy().into_owned();
        let report = probe.dir("report").join("modes.txt");
        let mut steps = vec![composer(), sleep("idle", 2500)];
        match exit {
            "ctrlc" => steps.push(keys_apart("ctrl-c", &["Ctrl+C", "Ctrl+C"], 310)),
            _ => steps.extend([
                text("command", "/exit"),
                sleep("pause", 700),
                keys("enter", &["Enter"]),
            ]),
        }
        steps.push(wait_exit("exit"));
        let wrapper = env::current_exe().unwrap();
        let mut args = vec![WRAPPER_TEST];
        args.extend(WRAPPER_FLAGS);
        let capture = probe.launch_program(
            &wrapper.to_string_lossy(),
            &args,
            &workspace,
            (columns, 24),
            &steps,
            &[
                (REPORT, report.to_string_lossy().into_owned()),
                (TARGET, env!("CARGO_BIN_EXE_ryuzi").to_owned()),
                (LABEL, exit.to_owned()),
                (KEEP_SCREEN, "1".into()),
            ],
        );
        let context = format!("classic, exit by {exit}");
        assert_eq!(capture.exit_code(), 0, "{context}: the wrapper");
        let report = read_report(&report);
        let before = (input_before, hex(observed["outputBefore"].str()));
        assert_eq!(report.before, before, "{context}: before");
        let after = (
            hex(observed["inputAfter"].str()),
            hex(observed["outputAfter"].str()),
        );
        assert_eq!(report.after, after, "{context}: after");
        assert_eq!(
            report.code,
            observed["exitCode"].integer() as i32,
            "{context}: ryuzi's exit code"
        );
        assert!(
            report.samples.iter().all(|(_, out)| *out == output),
            "{context}: output mode changed: {:?}",
            report.samples
        );
        let inputs: Vec<u32> = report.samples.iter().map(|(input, _)| *input).collect();
        let mut expected = vec![input_before];
        expected.extend(observed["inputOnExit"].strings().iter().map(|v| hex(v)));
        let without_step = vec![input_before, during, input_before];
        assert!(
            inputs == expected || inputs == without_step,
            "{context}: input modes {inputs:x?}, expected {expected:x?}"
        );
        if inputs == without_step {
            eprintln!("{context}: the sampler did not see the 0x0007 step");
        }

        // The missing auto-mode notice moves the Ctrl+C cursor up five rows. The /exit menu
        // fills the available rows, so the wrapper still ends at the bottom of the screen.
        let screen = capture.screen("exit");
        let member =
            &fixture["expected"]["screenAfterExit"][if exit == "ctrlc" { "ctrlC" } else { "exit" }];
        assert_eq!(screen["buffer"].str(), member["buffer"].str(), "{context}");
        assert_restored(screen, &context);
        let cursor = &member["cursor"];
        let row = cursor["row"].integer() - if exit == "ctrlc" { 5 } else { 0 };
        let written = capture.output_after(if exit == "ctrlc" { "ctrl-c" } else { "enter" });
        assert!(
            contains(written, "\x1b[?1016l"),
            "{context}: mode 1016 reset"
        );
        assert_eq!(
            (
                screen["cursor"]["row"].integer(),
                screen["cursor"]["col"].integer()
            ),
            (row, cursor["column"].integer()),
            "{context}: final cursor"
        );
        let rows = &member["rows"];
        // A fixture row with Ryuzi's identity, without the effort indicator, with the prompt's
        // U+00A0 written as a space, as the transcript below is.
        let theirs = |index: usize| {
            let text = substitute(rows[index.to_string().as_str()].str(), columns, &shown);
            match text.find("{padTo") {
                Some(at) => text[..at].to_owned(),
                None => text,
            }
            .trim_end()
            .to_owned()
        };
        let transcript: Vec<String> = capture
            .transcript()
            .iter()
            .map(|line| line.replace('\u{a0}', " ").trim_end().to_owned())
            .collect();
        let after_line = format!(
            "[conmode {exit}-after] in={} out={}",
            observed["inputAfter"].str(),
            observed["outputAfter"].str()
        );
        let after_at = transcript
            .iter()
            .position(|line| *line == after_line)
            .unwrap_or_else(|| panic!("{context}: {transcript:?}"));
        assert_eq!(
            transcript[after_at + 1],
            format!("[conmode {exit}] child exit Some(0)"),
            "{context}"
        );
        match exit {
            "ctrlc" => {
                let before_at = transcript
                    .iter()
                    .position(|line| *line == theirs(0))
                    .unwrap_or_else(|| panic!("{context}: {transcript:?}"));
                let mut expected: Vec<String> = composer_header(0, columns, &shown)
                    .into_iter()
                    .map(|(_, text)| text)
                    .collect();
                expected.extend([String::new(), String::new()]);
                expected.extend((11..=15).map(theirs));
                assert_eq!(
                    transcript[before_at + 1..after_at + 1],
                    expected[..],
                    "{context}: the frame between the wrapper's lines"
                );
            }
            _ => {
                // The frame and the menu rows below it, then blank rows down to the wrapper's
                // lines.
                let echo = transcript
                    .iter()
                    .position(|line| *line == theirs(7))
                    .unwrap_or_else(|| panic!("{context}: {transcript:?}"));
                // The menu's description column follows the longest name of the command
                // catalog, which is F03's: the menu rows are compared by their words.
                let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
                let want: Vec<String> = [6, 7, 8, 9, 10]
                    .into_iter()
                    .map(|index| words(&theirs(index)))
                    .collect();
                let got: Vec<String> = transcript[echo - 1..echo + 4]
                    .iter()
                    .map(|line| words(line))
                    .collect();
                assert_eq!(got, want, "{context}: the frame and the menu");
                assert!(
                    transcript[echo + 4..after_at].iter().all(String::is_empty),
                    "{context}: {:?}",
                    &transcript[echo + 4..after_at]
                );
            }
        }
    }
}

/// The wrapper side of the console-mode test. It does nothing unless that test starts it on the
/// pseudo console with the report path, the program and a label in the environment. While the
/// program runs, a sampler reads both modes on its own handles as often as it can and records
/// each change.
#[test]
#[ignore = "started on the pseudo console by the console-mode test"]
fn interactive_console_mode_wrapper() {
    let Some(report) = env::var_os(REPORT) else {
        return;
    };
    let target = env::var_os(TARGET).expect("the program to wrap");
    let label = env::var(LABEL).expect("a label");
    let read = || (console_mode("CONIN$"), console_mode("CONOUT$"));
    let (input_before, output_before) = read();
    // The test harness has printed its progress on the console; clear it so that the wrapper's
    // before line is whole in the transcript, as the extension's line lookup requires (and where
    // the recording's standalone wrapper put it).
    print!("\x1b[2J\x1b[H");
    println!("[conmode {label}-before] in={input_before:#06X} out={output_before:#06X}");
    let stop = Arc::new(AtomicBool::new(false));
    let sampler = {
        let stop = Arc::clone(&stop);
        thread::spawn(move || {
            let input = OpenOptions::new()
                .read(true)
                .write(true)
                .open("CONIN$")
                .unwrap();
            let output = OpenOptions::new()
                .read(true)
                .write(true)
                .open("CONOUT$")
                .unwrap();
            let started = Instant::now();
            let mut changes: Vec<(u128, u32, u32)> = Vec::new();
            let mut last = None;
            while !stop.load(Ordering::Relaxed) {
                let now = (mode_of(&input), mode_of(&output));
                if last != Some(now) {
                    changes.push((started.elapsed().as_micros(), now.0, now.1));
                    last = Some(now);
                }
                thread::yield_now();
            }
            changes
        })
    };
    let mut child = Command::new(target)
        .env_remove(REPORT)
        .env_remove(TARGET)
        .env_remove(LABEL)
        .env_remove(KILL)
        .env_remove(KEEP_SCREEN)
        .spawn()
        .expect("run the wrapped program on the console");
    // A forced kill: TerminateProcess with exit code 1, as console-mode-ctrld-and-kill-80x24.json
    // ended the comparator's job.
    if let Some(after) = env::var(KILL).ok().and_then(|ms| ms.parse().ok()) {
        thread::sleep(Duration::from_millis(after));
        child.kill().expect("end the wrapped program");
    }
    let status = child.wait().expect("wait for the wrapped program");
    stop.store(true, Ordering::Relaxed);
    let changes = sampler.join().unwrap();
    let (input_after, output_after) = read();
    println!("[conmode {label}-after] in={input_after:#06X} out={output_after:#06X}");
    println!("[conmode {label}] child exit {:?}", status.code());
    let mut text = format!("before {input_before} {output_before}\n");
    for (_, input, output) in &changes {
        text.push_str(&format!("sample {input} {output}\n"));
    }
    text.push_str(&format!("after {input_after} {output_after}\n"));
    text.push_str(&format!("exit {}\n", status.code().unwrap_or(-1)));
    fs::write(report, text).unwrap();
    if env::var_os(KEEP_SCREEN).is_some() {
        // Only the isolated wrapper runs here. Its two final println! calls end in newlines.
        std::process::exit(0);
    }
}

fn mode_of(console: &fs::File) -> u32 {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleMode(console: *mut c_void, mode: *mut u32) -> i32;
    }
    let mut mode = 0;
    // SAFETY: the handle is open for the duration of the call, and `mode` is valid for writes.
    unsafe { GetConsoleMode(console.as_raw_handle(), &mut mode) };
    mode
}

/// The mode of the console input or screen buffer `name` (`CONIN$`, `CONOUT$`) opens.
fn console_mode(name: &str) -> u32 {
    let console = OpenOptions::new()
        .read(true)
        .write(true)
        .open(name)
        .unwrap_or_else(|error| panic!("open {name}: {error}"));
    mode_of(&console)
}

/// The rows 35 to 39 and the cursors of the fullscreen composer idle with an empty draft:
/// ctrlc-window-120x40.json `liveComposer`, its rows from `before.rows` (mode-cycle-no-auto's
/// first step). Row 35's effort notice and row 39's agents suffix are timed rows Ryuzi omits
/// (ADR 0025), so the terminal cursor ends the footer 15 cells before the recording's column 51.
fn assert_live_composer(capture: &Capture, label: &str, live: &Json, context: &str) {
    let screen = common::shell::without_effort_notice(capture.screen(label), "◐ medium · /effort");
    assert_eq!(screen["buffer"].str(), live["buffer"].str(), "{context}");
    assert_rows(
        &screen,
        &[
            (35, String::new()),
            (36, rule()),
            (37, "❯\u{a0}".into()),
            (38, rule()),
            (39, common::shell::DEFAULT_FOOTER.into()),
        ],
        context,
    );
    // The empty draft's drawn cursor, as fixtures/terminal/first-run-120x40.json draws it.
    assert_drawn_cursor(&screen, 37, 2, context);
    let cursor = &live["cursor"];
    let suffix = " · ← for agents".chars().count() as i64;
    assert_eq!(
        screen["cursor"]["row"].integer(),
        cursor["row"].integer(),
        "{context}: cursor row"
    );
    assert_eq!(
        screen["cursor"]["col"].integer(),
        cursor["column"].integer() - suffix,
        "{context}: cursor column"
    );
    assert_eq!(
        screen["cursor"]["visible"].bool(),
        cursor["visible"].bool(),
        "{context}: cursor visibility"
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_c_twice_inside_and_outside_the_exit_window() {
    let fixture = common::fixture("terminal/ctrlc-window-120x40.json");
    let expected = &fixture["expected"];
    let live = &expected["liveComposer"];
    assert!(expected["hint"]
        .str()
        .starts_with("Row 39 as in fixtures/terminal/exit-paths.json timedEffects.ctrlCHint.text"));
    let hint = common::fixture("terminal/exit-paths.json")["timedEffects"]["ctrlCHint"]["text"]
        .str()
        .to_owned();
    assert_eq!(hint, CTRL_C_HINT);
    // The console host writes a cell the footer and the hint share (column 20, a space) as a
    // cursor move, so a draw is found by the text on either side of it: the hint's first words,
    // and the normal footer's last ones, which a clear writes again.
    let hint = "Press Ctrl-C again";
    let cleared = "? for shortcuts";
    // The gaps from 780 to 820 ms differ between the fixture's own runs under load and are not
    // asserted (ctrlc-window-load). Of the two idle runs at 700 ms, the fixture schedules run 2's
    // pair in one step as here; run 1 is in earlierRuns.
    for case in expected["cases"]["ctrlc-window-idle"]["byGap"].array() {
        let gap = case["requested"].integer() as u64;
        if (780..=820).contains(&gap) {
            continue;
        }
        let outcome = case["outcome"].str();
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        probe.write_settings("{\n  \"theme\": \"auto\"\n}\n");
        let mut steps = vec![
            composer(),
            sleep("start", 1500),
            keys_apart("post-pair", &["Ctrl+C", "Ctrl+C"], gap),
            sleep("after-timeout", 1000),
        ];
        match outcome {
            "exited" => steps.push(wait_exit("exit")),
            _ => steps.extend(common::shell::exit_by_ctrl_c_twice()),
        }
        let capture = probe.launch(&workspace, SIZE, &steps);
        let writes = capture.input_times("post-pair");
        let (first, second) = (writes[0], writes[writes.len() - 1]);
        let context = format!(
            "Ctrl+C twice {gap} ms apart (written {} ms apart)",
            second - first
        );
        let exit_at = capture.result["exit"]["atMs"].integer();
        let shown = capture
            .output_time_of(hint, first)
            .unwrap_or_else(|| panic!("{context}: no hint after the first press"));
        assert!(shown < second, "{context}: the hint after the first press");
        match outcome {
            "exited" => {
                assert!(
                    second <= exit_at && exit_at <= capture.snapshot_time("post-pair"),
                    "{context}: exited at {exit_at} ms"
                );
                assert_eq!(capture.exit_code(), 0, "{context}");
                for label in ["post-pair", "after-timeout"] {
                    let after = capture.screen(label);
                    assert_restored(after, &context);
                    common::shell::assert_screen(after, &[], &context);
                    assert_eq!(after["cursor"]["row"].integer(), 0, "{context}");
                    assert_eq!(after["cursor"]["col"].integer(), 0, "{context}");
                }
            }
            "twoHints" => {
                let clear = capture
                    .output_time_of(cleared, shown + 1)
                    .unwrap_or_else(|| panic!("{context}: the first hint never cleared"));
                let again = capture
                    .output_time_of(hint, clear + 1)
                    .unwrap_or_else(|| panic!("{context}: no second hint"));
                assert!(again >= second, "{context}: the second hint at {again} ms");
                let clear_again = capture
                    .output_time_of(cleared, again + 1)
                    .unwrap_or_else(|| panic!("{context}: the second hint never cleared"));
                assert!(
                    clear_again < capture.snapshot_time("after-timeout"),
                    "{context}: the second hint cleared at {clear_again} ms"
                );
                for label in ["post-pair", "after-timeout"] {
                    assert!(
                        exit_at > capture.snapshot_time(label),
                        "{context}: not running at {label}"
                    );
                    assert_live_composer(&capture, label, live, &format!("{context}, {label}"));
                }
                assert_eq!(capture.exit_code(), 0, "{context}");
            }
            other => panic!("unexpected outcome {other}"),
        }
        probe.assert_no_provider_request();
    }
}

/// The settings of esc-window-ctrlc-classic-120x40.json: the classic renderer.
const CLASSIC_SETTINGS: &str =
    "{\n  \"theme\": \"auto\",\n  \"disableAutoMode\": \"disable\",\n  \"tui\": \"default\"\n}\n";

/// The classic footer row: `left`, then `right` ending at cell 118.
fn classic_footer(left: &str, right: &str) -> String {
    let right = common::shell::ending_at(right, 118);
    format!("{left}{}", &right[left.chars().count()..])
}

/// A recorded classic step's rows, with `{padTo100}` filled and the agents suffix, a timed row
/// Ryuzi omits (ADR 0025), removed.
fn classic_step_rows(rows: &Json) -> Vec<(usize, String)> {
    let Json::Object(members) = rows else {
        panic!("rows is not an object: {rows:?}")
    };
    members
        .iter()
        .map(|(index, text)| {
            let text = text.str().replace(" · ← for agents", "");
            let text = match text.split_once("{padTo100}") {
                Some((left, right)) => classic_footer(left, right),
                None => text,
            };
            (index.parse().unwrap(), text)
        })
        .collect()
}

/// Compares a recorded step's rows and drawn cursor with the screen of the same label.
fn assert_classic_step(capture: &Capture, step: &Json, context: &str) {
    let label = step["label"].str();
    let context = format!("{context}: {label}");
    let screen = capture.screen(label);
    assert_eq!(screen["buffer"].str(), "main", "{context}");
    let mut rows = classic_step_rows(&step["rows"]);
    if let Some(left) = step.get("footerLeft") {
        // lone-esc-hold-classic-120x40.json's first Esc puts the Esc hint at [100,118).
        assert!(step["footerRight"]
            .str()
            .contains("composerWithDraft.firstEsc at [100,118)"));
        let footer = classic_footer(left.str(), "esc again to clear");
        rows.push((step["footerRow"].integer() as usize, footer));
    }
    assert_rows(screen, &rows, &context);
    let drawn = &step["drawnCursor"];
    assert_drawn_cursor(
        screen,
        drawn["row"].integer() as usize,
        drawn["column"].integer() as usize,
        &context,
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn esc_then_ctrl_c_in_the_classic_renderer() {
    let fixture = common::fixture("terminal/esc-window-ctrlc-classic-120x40.json");
    let expected = &fixture["expected"];
    let argv = fixture["argv"].strings();
    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
    let extra = [("ANTHROPIC_MODEL", argv[1].clone())];
    let pause = |from: i64, to: i64| (to - from) as u64;

    // Launch 1: Esc on the draft, Ctrl+C about 720 ms later, and the snapshots at run 1's times.
    let case = &expected["escThenCtrlC"];
    let draft = case["input"]["text"].str();
    assert_eq!(case["input"]["keys"].strings(), ["Escape", "Ctrl+C"]);
    let observed = &case["observed"][0];
    let recorded = case["rows"].array();
    let at = |index: usize| recorded[index]["atMs"][0].integer();
    let (typed, esc, ctrl_c) = (
        observed["typeFirstMs"].integer(),
        observed["firstEscMs"].integer(),
        observed["ctrlCMs"].integer(),
    );
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(CLASSIC_SETTINGS);
    let mut steps = vec![
        composer(),
        sleep("start", 1500),
        quick(text("type", draft)),
        sleep("typed", pause(typed, esc)),
        quick(keys("esc", &["Esc"])),
        sleep(recorded[0]["label"].str(), pause(esc, at(0))),
        sleep("before-ctrl-c", pause(at(0), ctrl_c)),
        quick(keys("ctrl-c", &["Ctrl+C"])),
        sleep(recorded[1]["label"].str(), pause(ctrl_c, at(1))),
        sleep(recorded[2]["label"].str(), pause(at(1), at(2))),
    ];
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = probe.launch_with(&args, &workspace, SIZE, &steps, &extra);
    let gap = capture.input_times("ctrl-c")[0] - capture.input_times("esc")[0];
    let context = format!("Esc, then Ctrl+C written {gap} ms later");
    for step in recorded {
        assert_classic_step(&capture, step, &context);
    }
    assert_eq!(
        capture.exit_code(),
        expected["exit"]["exitCode"].integer(),
        "{context}"
    );

    // Launch 2: a new draft and one Esc on it, at the gaps of the observed run whose draft
    // before that Esc is the new draft alone (run 1; in run 2 ESC_FIRST came back after the
    // Ctrl+C, so its Esc acted on ESC_FIRSTESC_NEW).
    let case = &expected["newDraft"];
    let observed = &case["observed"][0];
    assert_eq!(observed["run"].integer(), 1);
    assert_eq!(case["input"][0]["text"].str(), draft);
    let new = case["input"][1]["text"].str();
    let (typed, esc, ctrl_c, type_new, second_esc) = (
        observed["typeFirstMs"].integer(),
        observed["firstEscMs"].integer(),
        observed["ctrlCMs"].integer(),
        observed["typeNewMs"].integer(),
        observed["secondEscMs"].integer(),
    );
    let recorded = observed["steps"].array();
    let mut steps = vec![
        composer(),
        sleep("start", 1500),
        quick(text("type", draft)),
        sleep("typed", pause(typed, esc)),
        quick(keys("esc", &["Esc"])),
        sleep("before-ctrl-c", pause(esc, ctrl_c)),
        quick(keys("ctrl-c", &["Ctrl+C"])),
        sleep("before-new", pause(ctrl_c, type_new)),
        quick(text("type-new", new)),
        sleep("before-esc", pause(type_new, second_esc)),
        quick(keys("second-esc", &["Esc"])),
    ];
    let mut last = second_esc;
    for step in recorded {
        let at = step["atMs"].integer();
        steps.push(sleep(step["label"].str(), pause(last, at)));
        last = at;
    }
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(CLASSIC_SETTINGS);
    let capture = probe.launch_with(&args, &workspace, SIZE, &steps, &extra);
    let gap = capture.input_times("second-esc")[0] - capture.input_times("esc")[0];
    let context = format!("a new draft, its Esc written {gap} ms after the first");
    for step in recorded {
        assert_classic_step(&capture, step, &context);
    }
    assert_eq!(capture.exit_code(), 0, "{context}");
}

/// The reply of forced-kill-mid-frame.json: 30 lines, line N being 'kill-line-NN ' followed by
/// 'lorem ipsum dolor sit amet ' three times.
fn kill_reply() -> String {
    (1..=30)
        .map(|n| {
            format!(
                "kill-line-{n:02} {}",
                "lorem ipsum dolor sit amet ".repeat(3)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

const KILL_PROMPT: &str = "Write the lines.";

/// What a forced kill leaves on the terminal: the members `exitCode`, `buffer`, `modesLeftSet`,
/// `title` and `mainScreen` of forced-kill-mid-frame.json's early kill, at the kill, and its
/// `consoleClose` once the harness closes the pseudo console.
fn assert_killed_mid_frame(capture: &Capture, expect: &Json, context: &str) {
    assert!(expect["exitCode"].str().contains("(1 here)"));
    assert_eq!(capture.exit_code(), 1, "{context}: exit code");
    let kill = capture.screen("kill");
    assert_eq!(kill["buffer"].str(), expect["buffer"].str(), "{context}");
    // modesLeftSet: the alternate screen, the mouse modes, bracketed paste, focus reporting,
    // 2031, the kitty flags 5, modifyOtherKeys 2 and the hidden cursor.
    assert_eq!(expect["modesLeftSet"].array().len(), 8);
    assert_shell_modes(kill, true, context);
    assert!(kill["modes"]["win32InputMode"].bool(), "{context}: 9001");
    // title: the Turn's title frame drawn last, {titleSpinner} being ◐ or ◑, stays uncleared.
    let (recorded, drawn_last) = expect["title"].str().split_once(", ").unwrap();
    assert_eq!(drawn_last, "the title animation frame drawn last");
    let frames = ['◐', '◑'].map(|frame| {
        recorded
            .replace("{titleSpinner}", &frame.to_string())
            .replace("{productName}", PRODUCT)
    });
    let title = kill["title"].str();
    assert!(
        frames.iter().any(|frame| frame == title),
        "{context}: title {title}"
    );
    let last = capture.titles().last().map(|(_, title)| title.clone());
    assert_eq!(
        last.as_deref(),
        Some(title),
        "{context}: the frame drawn last"
    );
    // mainScreen: the 45 shell lines once each under the alternate screen, no prompt after them.
    assert_eq!(
        capture.transcript(),
        shell_lines(),
        "{context}: main screen"
    );
    // consoleClose: the console host resets 9001 and 1004; every other mode stays set.
    let closed = capture.screen("after-console-close");
    assert!(expect["consoleClose"]
        .str()
        .contains("resets 9001 and 1004"));
    let modes = &closed["modes"];
    assert!(
        !modes["win32InputMode"].bool(),
        "{context}: 9001 after close"
    );
    assert!(
        !modes["focusReporting"].bool(),
        "{context}: 1004 after close"
    );
    assert_eq!(
        closed["buffer"].str(),
        "alternate",
        "{context}: after close"
    );
    assert!(modes["alternateScreen"].bool(), "{context}: after close");
    assert!(modes["bracketedPaste"].bool(), "{context}: after close");
    assert_eq!(modes["kittyKeyboardStack"], Json::parse("[5]"), "{context}");
    assert_eq!(modes["modifyOtherKeys"], Json::parse("[4, 2]"), "{context}");
    assert_eq!(
        modes["otherDecModes"]["2031"],
        Json::Bool(true),
        "{context}"
    );
    assert_eq!(
        modes["mouse"],
        Json::parse("[1000, 1002, 1003, 1006]"),
        "{context}: mouse after close"
    );
    assert!(
        !modes["cursorVisible"].bool(),
        "{context}: cursor after close"
    );
}

/// The members `files` of a kill: the prompt in the history and in a session transcript without
/// an assistant message, and an unchanged (empty) workspace.
fn assert_kill_files(probe: &Probe, workspace: &std::path::Path, prompts: usize, context: &str) {
    let displays: Vec<String> = probe
        .history()
        .iter()
        .map(|record| record["display"].str().to_owned())
        .collect();
    assert_eq!(displays, vec![KILL_PROMPT; prompts], "{context}: history");
    let projects = probe.profile.join("projects");
    let journals: Vec<String> = common::shell::tree(&projects)
        .into_iter()
        .filter(|file| file.ends_with(".jsonl"))
        .collect();
    assert_eq!(
        journals.len(),
        prompts,
        "{context}: transcripts {journals:?}"
    );
    for journal in journals {
        let records: Vec<Json> = fs::read_to_string(projects.join(&journal))
            .unwrap()
            .lines()
            .map(Json::parse)
            .collect();
        assert!(
            records
                .iter()
                .any(|record| record["type"].str() == "user"
                    && record.to_text().contains(KILL_PROMPT)),
            "{context}: no prompt in {journal}"
        );
        assert!(
            records
                .iter()
                .all(|record| record.get("type").map(Json::str) != Some("assistant")),
            "{context}: an assistant message in {journal}"
        );
    }
    assert!(
        common::shell::tree(workspace).is_empty(),
        "{context}: workspace"
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_kill_on_the_reply_frame_before_and_after_the_boot_check() {
    let fixture = common::fixture("terminal/forced-kill-mid-frame.json");
    let launches = fixture["launches"].array();
    let early = &launches[0]["expect"];
    assert_eq!(
        launches[2]["expect"]["terminal"].str(),
        "the same modes, title, main screen and exit code as the early kill"
    );
    let trigger = &fixture["triggers"][0];
    assert_eq!(trigger["whenRaw"].str(), "kill-line-01");
    let model = "claude-opus-5-5";
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let reply = format!("reply:{}", kill_reply());
    let mock = MockProvider::start_with(
        &probe.dir("mock"),
        &[
            "--reply",
            "ok",
            "--manual-ticks",
            "--target-model",
            model,
            "--respond",
            &reply,
            "--respond",
            &reply,
        ],
    );
    let extra = [
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", model.to_owned()),
    ];
    let tick =
        |label: &str, n: usize| post(label, &format!("{}/__mock/tick?n={n}", mock.base_url()));
    // The prompt, the spinner and the four ticks of the fixture's provider member, then the kill
    // on the reply frame's content. The steps do not wait for quiet output, which the spinner
    // never gives: the early kill must come inside the 10 s boot check, as the recording's came
    // about 3 s after the first frame (`observed`).
    let killed = |idle: Option<u64>| {
        let mut steps = vec![composer()];
        if let Some(ms) = idle {
            steps.push(sleep("idle", ms));
        }
        steps.extend([
            quick(text("prompt", KILL_PROMPT)),
            quick(keys("send", &["Enter"])),
            wait_for("spinner", "esc to interrupt"),
            quick(tick("message-start", 1)),
            quick(tick("block-start", 1)),
            quick(tick("deltas", 480)),
            quick(tick("block-stop", 1)),
            terminate_when_raw("kill", trigger["whenRaw"].str(), 10_000),
        ]);
        steps
    };

    // Killed before the boot check turns healthy.
    let capture = probe.launch_under_cmd_with(&workspace, SIZE, &killed(None), &extra);
    let context = "the kill before the boot check";
    assert_killed_mid_frame(&capture, early, context);
    assert_kill_files(&probe, &workspace, 1, context);
    // leftoversObserved: the killed launch's pending entry stays in the global state file.
    assert!(early["leftoversObserved"]
        .str()
        .contains("fullscreenBootPending[{pid}] = {startedAt, version, host, platform}"));
    let after = capture.snapshot_time("kill") - capture.snapshot_time("composer");
    assert!(
        after < 10_000,
        "{context}: the kill {after} ms after the composer"
    );
    let entries = pending(&probe);
    assert_eq!(
        entries.len(),
        1,
        "{context}: pending entries in {}",
        probe.global_state().to_text()
    );
    let (pid, entry) = &entries[0];
    assert!(pid.parse::<u32>().is_ok(), "{context}: {pid}");
    assert!(
        entry["startedAt"].integer() > now_ms() - 120_000,
        "{context}"
    );
    assert_eq!(entry["version"].str(), VERSION, "{context}");
    assert_eq!(entry["host"].str(), host_name(), "{context}");
    assert_eq!(entry["platform"].str(), "windows", "{context}");
    assert_eq!(strikes(&probe), None, "{context}");

    // The relaunch takes the strike: the notice, then the classic frame on the main screen.
    let relaunch = [
        composer(),
        keys("ctrl-c-1", &["Ctrl+C"]),
        keys("ctrl-c-2", &["Ctrl+C"]),
        wait_exit("exit"),
    ];
    let capture = probe.launch_under_cmd_with(&workspace, SIZE, &relaunch, &extra);
    let context = "the relaunch after the early kill";
    let expect = &launches[1]["expect"];
    assert_eq!(capture.exit_code(), 0, "{context}");
    let first = capture.screen("composer");
    assert_eq!(first["buffer"].str(), expect["buffer"].str(), "{context}");
    assert_shell_modes(first, false, context);
    assert_classic_relaunch(&capture, expect, &workspace, model, context);
    assert!(expect["files"]["profile"][0]
        .str()
        .contains("fullscreenBootPending removed, fullscreenBootStrikes {count: 1, version}"));
    assert!(pending(&probe).is_empty(), "{context}: pending");
    let one = Json::parse(&format!(r#"{{"count": 1, "version": "{VERSION}"}}"#));
    assert_eq!(strikes(&probe), Some(one), "{context}");

    // Fullscreen again, idle past the boot check (healthy 10 s after the first frame), killed.
    let capture = probe.launch_under_cmd_with(&workspace, SIZE, &killed(Some(12_000)), &extra);
    let context = "the kill after the boot check";
    assert_killed_mid_frame(&capture, early, context);
    assert_kill_files(&probe, &workspace, 2, context);
    // leftoversObserved: no pending entry for the killed process, and the strikes cleared.
    assert!(launches[2]["leftoversObserved"]
        .str()
        .contains("no fullscreenBootPending entry for the killed process"));
    assert!(
        boot_keys(&probe).is_empty(),
        "{context}: {:?}",
        boot_keys(&probe)
    );

    // The next launch is fullscreen with no notice, and leaves the main screen at its exit.
    let capture = probe.launch_under_cmd_with(&workspace, SIZE, &relaunch, &extra);
    let context = "the relaunch after the late kill";
    let expect = &launches[3]["expect"];
    let first = capture.screen("composer");
    assert_eq!(first["buffer"].str(), expect["buffer"].str(), "{context}");
    assert_eq!(expect["notice"].str(), "none");
    let shown = workspace.to_string_lossy().into_owned();
    let mut rows = composer_header(1, SIZE.0, &shown);
    rows[1].1 = format!("{} {model} · API Usage Billing", common::shell::LOGO[1]);
    rows.extend([
        (37, "❯\u{a0}".to_owned()),
        (39, common::shell::DEFAULT_FOOTER.to_owned()),
    ]);
    assert_rows(first, &rows, context);
    assert_clean_fullscreen_exit(&capture, context);
    assert!(boot_keys(&probe).is_empty(), "{context}");
    let main = mock
        .finish()
        .into_iter()
        .filter(|request| Json::parse(request["bodyUtf8"].str())["model"].str() == model)
        .count();
    assert_eq!(main, 2, "one main request for each kill");
}

/// forced-kill-mid-frame.json's relaunch after the early kill, `rowsAfterShellOutput`: the strike
/// notice wrapped at 120 columns with Ryuzi's name (ADR 0003), the classic header with the
/// configured Model `model` and the billing label in its second row, two blank rows, the composer between its rules and the footer, whose left text names Ryuzi's default
/// permission mode in place of the comparator's auto mode (ADR 0018), and whose right part is the
/// configured Model's effort indicator ending at cell 118; at the exit the footer's left text is
/// the exit hint (`exit`).
fn assert_classic_relaunch(
    capture: &Capture,
    expect: &Json,
    workspace: &std::path::Path,
    model: &str,
    context: &str,
) {
    let recorded = expect["rowsAfterShellOutput"].strings();
    assert_eq!(recorded.len(), 11, "{context}");
    assert!(recorded[0].starts_with("{productName}'s fullscreen renderer didn't finish starting"));
    assert!(recorded[2].starts_with("{logo} {productName} v{version}"));
    assert_eq!(recorded[3], "{logo} {activeModelLabel} · {billingLabel}");
    assert_eq!(
        recorded[5..10],
        ["", "", "{ruleFullWidth}", "❯\u{a0}", "{ruleFullWidth}"]
    );
    assert!(recorded[10].starts_with("  ⏵⏵ auto mode on (shift+tab to cycle) · ← for agents"));
    assert!(recorded[10].ends_with("{pad}◐ medium · /effort"));
    assert!(expect["renderer"]
        .str()
        .contains("The notice is written to stderr before the first frame"));
    let notice = notice_rows(&Json::Array(
        recorded[..2].iter().cloned().map(Json::String).collect(),
    ));
    let mut expected = notice;
    let mut top = classic_top(&workspace.to_string_lossy());
    top[1] = format!("{} {model} · API Usage Billing", common::shell::LOGO[1]);
    expected.extend(top);
    let first = capture.screen("composer");
    let prompt = (0..SIZE.1)
        .rfind(|index| row(first, *index) == "❯\u{a0}")
        .expect("the prompt");
    assert_eq!(
        row(first, prompt + 2),
        classic_footer(common::shell::DEFAULT_FOOTER, EFFORT),
        "{context}: the footer"
    );
    assert_drawn_cursor(first, prompt, 2, context);
    assert!(expect["exit"].str().contains(
        "the classic frame stays with the footer '  Press Ctrl-C again to exit{pad}◐ medium · /effort'"
    ));
    let hint = classic_footer(CTRL_C_HINT, EFFORT);
    let footer = classic_footer(common::shell::DEFAULT_FOOTER, EFFORT);
    expected.push(
        capture
            .last_hint(capture.screen("exit"), &hint, &footer)
            .into(),
    );
    assert_eq!(after_shell(capture), expected, "{context}");
}

/// A process of this test's that stays alive until it is killed: cmd.exe reading a pipe.
fn live_process() -> std::process::Child {
    let system_root = env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    Command::new(format!(r"{system_root}\System32\cmd.exe"))
        .args(["/d", "/q", "/k"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap()
}

/// reused-pid-old-pending.json: a pending entry 11 minutes old whose process id a live process of
/// this test's now holds is removed without a strike by the next launch, which is fullscreen with
/// no notice and holds only its own entry by its first frame; after the process ends the next
/// launch is fullscreen too, and neither leaves a fullscreen* key at its exit (seam S4).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_live_reused_process_id_with_an_old_pending_entry() {
    let fixture = common::fixture("terminal/reused-pid-old-pending.json");
    let expected = &fixture["expected"];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let shown = workspace.to_string_lossy().into_owned();
    let steps = || {
        [
            composer(),
            sleep("idle", 1500),
            keys("ctrl-c-1", &["Ctrl+C"]),
            keys("ctrl-c-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ]
    };
    // Launch 1 of reused-session-pid.json: a fullscreen launch that exits cleanly.
    let capture = probe.launch(&workspace, SIZE, &steps());
    assert_eq!(capture.exit_code(), 0, "launch 1");
    assert!(boot_keys(&probe).is_empty(), "launch 1");

    let mut live = live_process();
    let reused = live.id().to_string();
    let entry = Json::parse(&format!(
        r#"{{"startedAt": {}, "version": "{VERSION}", "host": "{}", "platform": "windows"}}"#,
        now_ms() - 11 * 60_000,
        host_name()
    ));
    let seeded = reused.clone();
    probe.edit_global_state(|members| {
        members.push((
            "fullscreenBootPending".into(),
            Json::Object(vec![(seeded, entry)]),
        ))
    });
    let mut frame = composer_header(1, SIZE.0, &shown);
    frame.extend([
        (37, "❯\u{a0}".to_owned()),
        (39, common::shell::DEFAULT_FOOTER.to_owned()),
    ]);
    let compare = |context: &str, launch: &Json| {
        let mut at_first = None;
        let mut idle = None;
        let capture = probe.launch_observed(&[], &workspace, SIZE, &steps(), &[], |record| {
            let snapshot = || (pending(&probe), strikes(&probe));
            match record["label"].str() {
                "composer" => at_first = Some(snapshot()),
                "idle" => idle = Some(snapshot()),
                _ => {}
            }
        });
        assert!(
            launch["renderer"].str().starts_with("fullscreen"),
            "{context}"
        );
        let first = capture.screen("composer");
        assert_eq!(first["buffer"].str(), "alternate", "{context}");
        assert_rows(first, &frame, context);
        // No notice: nothing is written to the main screen.
        assert_eq!(capture.transcript(), Vec::<String>::new(), "{context}");
        assert_eq!(capture.exit_code(), launch["exit"].integer(), "{context}");
        // fullscreenBootPending: only this launch's own entry by the first frame, none after.
        let (own, strike) = at_first.expect("the first frame's record");
        assert_eq!(strike, None, "{context}: a strike at the first frame");
        assert_eq!(idle, Some((own.clone(), None)), "{context}: after 1.5 s");
        assert_eq!(own.len(), 1, "{context}: {own:?}");
        assert_ne!(own[0].0, reused, "{context}: the seeded entry was kept");
        assert!(launch["files"]["fullscreenBootStrikes"]
            .str()
            .starts_with("absent"));
        assert!(
            boot_keys(&probe).is_empty(),
            "{context}: {:?}",
            boot_keys(&probe)
        );
    };
    compare("launch2", &expected["launch2"]);
    let alive = live.try_wait().unwrap().is_none();
    live.kill().unwrap();
    live.wait().unwrap();
    assert!(alive, "the reused process ended during launch 2");
    compare("launch3", &expected["launch3"]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_boot_check_under_classic_settings_prints_no_notice() {
    let fixture = common::fixture("terminal/boot-check-classic-settings.json");
    let launches = fixture["expected"]["launches"].array();
    assert_eq!(launches.len(), 6);
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let shown = workspace.to_string_lossy().into_owned();
    let default = "{\n  \"theme\": \"auto\"\n}\n";
    let classic = "{\n  \"theme\": \"auto\",\n  \"tui\": \"default\"\n}\n";
    // Launches 1 and 3 are killed 2 s after their first frame; the others exit by Ctrl+C twice.
    for (index, launch) in launches.iter().enumerate() {
        let expect = &launch["expect"];
        let context = launch["name"].str();
        probe.write_settings(match index {
            1 | 3 | 4 => classic,
            _ => default,
        });
        let killed = index == 0 || index == 2;
        let steps: Vec<Step> = match killed {
            true => vec![composer(), sleep("idle", 2000), terminate("kill")],
            false => vec![
                composer(),
                sleep("idle", 1500),
                keys("ctrl-c-1", &["Ctrl+C"]),
                keys("ctrl-c-2", &["Ctrl+C"]),
                wait_exit("exit"),
            ],
        };
        let capture = probe.launch(&workspace, SIZE, &steps);
        assert_eq!(capture.exit_code(), expect["exit"].integer(), "{context}");
        let first = capture.screen("composer");
        let renderer = expect["renderer"].str();
        if renderer.starts_with("fullscreen") {
            assert!(renderer.contains("no notice"), "{context}");
            assert_eq!(first["buffer"].str(), "alternate", "{context}");
            // A notice is written to the main screen before the first frame.
            assert_eq!(capture.transcript(), Vec::<String>::new(), "{context}");
        } else {
            assert!(renderer.starts_with("classic"), "{context}");
            if let Some(notice) = expect.get("notice") {
                assert!(notice.str().starts_with("none"), "{context}");
            }
            assert_eq!(first["buffer"].str(), "main", "{context}");
            // The header in rows 0-2, two blank rows, a rule, the prompt, a rule and the footer.
            let mut rows = classic_top(&shown);
            rows.push(common::shell::DEFAULT_FOOTER.into());
            let rows: Vec<(usize, String)> = rows.into_iter().enumerate().collect();
            common::shell::assert_screen(first, &rows, context);
        }
    }
    probe.assert_no_provider_request();
}
