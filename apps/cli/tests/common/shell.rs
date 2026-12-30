//! Interactive launches of the packaged binary on a Windows pseudo console, driven through
//! `tools/conpty-capture` (seam S2), and the profile and workspace effects they leave (S4).
//!
//! Every launch runs in probe directories under the test root (`super::test_root`): outside the
//! account's home directory, with nothing between a probe and the drive root that holds
//! `AGENTS.md`, `.ryuzi`, `.ryuzi.json` or `.git`. `HTTPS_PROXY` and `HTTP_PROXY` point at the
//! stand-in below unless `RYUZI_TEST_PROXY` names another loopback address.
//!
//! Every launch asks the harness for a quiet window of [`QUIET_MS`] after a step, and to hurry
//! once the program has exited (`fastAfterExit`, tools/conpty-capture/README.md). When
//! `HARNESS_TIMING_DIR` names a directory, each launch appends one line to `<pid>.jsonl` in it,
//! `<pid>` being the test process's: the test's arguments (`args`), its thread (`thread`), `pid`,
//! the launch's number in the process (`run`), the milliseconds spent finding or building the
//! harness (`toolMs`) and running it (`wallMs`), the console `size`, the first record of the
//! harness's `chunks.jsonl` (`firstOutput`, or `null`) and the lines of its `timing.jsonl`
//! (`steps`). The name has no `RYUZI_` prefix, since the gate's runner removes those variables.
//!
//! The harness takes no screen while the shell is still busy with input it read, and counts no
//! limit of a wait meanwhile: the test build says so in `INPUT_PROGRESS_LOG`. With
//! `INPUT_TAKEN_LATE_MS` in the test process's environment every launch's shell takes each input
//! that many milliseconds late, as on a busy machine: a test whose waits are right passes with it
//! (`cargo test --config "env.INPUT_TAKEN_LATE_MS='1500'"`), unless it measures the shell's time.

use std::env;
use std::fs;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use super::json::{quote, Json};
use super::tools;

/// Ryuzi's eight-cell mark with a space on each side. Including the gap in
/// fixtures/terminal/first-run-120x40.json, the header text starts in column 12.
pub const LOGO: [&str; 3] = [" ▀▀▀▀▀▜█▌ ", "   ▜▄▄▛▘  ", "    ▝▜▖   "];

/// Default-mode row 39 in authorization/mode-cycle-no-auto-120x40.json (12 s later)
/// and authorization/turn-keys-120x40.json (k-early-1, with a draft).
pub const DEFAULT_FOOTER: &str = "  ⏸ manual mode on · ? for shortcuts";
pub const DRAFT_FOOTER: &str = "  ⏸ manual mode on";

/// The product identity that replaces the comparator's in fixture rows (ADR 0001).
pub const PRODUCT: &str = "Ryuzi";
pub const COMMAND: &str = "ryuzi";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What every launch that reaches the shell leaves in the temporary directory: one empty
/// directory, the comparator's `claude/` under Ryuzi's name (ADR 0004, ADR 0015).
pub const TEMPORARY: [&str; 1] = ["ryuzi"];

/// The probe's dummy key as Ryuzi names an approved environment key: the hex HMAC-SHA256 of the
/// key under the label 'ryuzi environment key approval', computed independently.
pub const KEY_FINGERPRINT: &str =
    "04a1aaf040f29e9491dca6efa62e378e5cbfc80dcdd0ced0bffc32758ec8a632";

/// The dummy key every launch finds in `ANTHROPIC_API_KEY`.
pub const DUMMY_KEY: &str = "sk-ant-api03-p02-dummy-key-0000-NOT-REAL-abcdefghijklmnop0123456789";

/// The milliseconds without output after which the harness takes a step's snapshot.
const QUIET_MS: u64 = 150;

/// The same while the program wrote nothing since the step's input: under load its answer can take
/// longer than [`QUIET_MS`] to start.
const UNANSWERED_MS: u64 = 500;

/// A launch step for the harness, as a JSON object.
#[derive(Clone)]
pub struct Step(String);

impl Step {
    /// The step as the harness reads it.
    pub fn json(&self) -> Json {
        Json::parse(&self.0)
    }
}

/// After taking the snapshot, let the driver stop further input and go to the exit steps.
pub fn checkpoint(step: Step) -> Step {
    let body = step.0.trim_end().strip_suffix('}').unwrap();
    Step(format!(r#"{body}, "onStop": {}}}"#, quote(EXIT_PAIR)))
}

pub struct Control<'a> {
    pub inherit: Option<(&'a str, &'a str)>,
    pub proceed: &'a mut dyn FnMut(&Json) -> bool,
}

/// Waits until `text` is visible, then lets the output settle. A launch waits so for the program's
/// start too, which takes longer than 20 s on a loaded machine: the limit only ends a hang.
pub fn wait_for(label: &str, text: &str) -> Step {
    wait_for_within(label, text, 60_000)
}

/// Waits until the underlined words of the last row that starts with `row` are exactly `words`.
pub fn wait_for_underlined(label: &str, row: &str, words: &[String]) -> Step {
    let words: Vec<String> = words.iter().map(|word| quote(word)).collect();
    Step(format!(
        r#"{{"label": {}, "waitForUnderlined": {{"row": {}, "words": [{}]}}, "timeoutMs": 20000, "required": true}}"#,
        quote(label),
        quote(row),
        words.join(", ")
    ))
}

/// Waits for a cell drawn in inverse video, such as the draft cursor when no text changed.
pub fn wait_for_inverse(label: &str, row: usize, column: usize) -> Step {
    inverse_with_quiet(label, row, column, QUIET_MS)
}

/// Waits until a cell is no longer drawn in inverse video, such as the end of a selection that
/// shrank.
pub fn wait_for_not_inverse(label: &str, row: usize, column: usize) -> Step {
    Step(format!(
        r#"{{"label": {}, "waitForNotInverse": [{row}, {column}], "quietMs": {QUIET_MS}, "timeoutMs": 20000, "required": true}}"#,
        quote(label)
    ))
}

/// Waits until a cell's background is `colour` as the styles write it (`#373737`), or the default
/// one when that is empty, then lets the output settle: a mark that changes no text.
pub fn wait_for_background(label: &str, row: usize, column: usize, colour: &str) -> Step {
    Step(format!(
        r#"{{"label": {}, "waitForBackground": [{row}, {column}, {}], "timeoutMs": 20000, "required": true}}"#,
        quote(label),
        quote(colour)
    ))
}

/// Waits until the terminal's title changes. While a Turn runs the shell writes the next frame of
/// its title every 960 ms, after it has drawn what is due and counted it as drawn: only then does
/// a new dialog, or a new page of one, take keys.
pub fn wait_for_title_change(label: &str) -> Step {
    quick(Step(format!(
        r#"{{"label": {}, "waitForTitleChange": true, "timeoutMs": 20000, "required": true}}"#,
        quote(label)
    )))
}

/// Waits until the terminal's title contains `text`. The shell marks the title `▜` for a permission
/// prompt, and writes that after it has drawn the prompt and counted it as drawn: only then does
/// the prompt take keys. Only a key that comes as the prompt opens, or a frame held back in the
/// screen-reader mode, lets the title come first. It does not change again while the prompt is
/// open, so a wait for a change ([`wait_for_title_change`]) after the prompt's text can start too
/// late.
pub fn wait_for_title(label: &str, text: &str) -> Step {
    quick(Step(format!(
        r#"{{"label": {}, "waitForTitle": {}, "timeoutMs": 20000, "required": true}}"#,
        quote(label),
        quote(text)
    )))
}

/// Observe the cursor through the multi-click window before sending another
/// independent click in a neighbouring cell (chunk-jejvrp4j.js GJt).
pub fn wait_for_single_click(label: &str, row: usize, column: usize) -> Step {
    inverse_with_quiet(label, row, column, 500)
}

fn inverse_with_quiet(label: &str, row: usize, column: usize, quiet: u64) -> Step {
    Step(format!(
        r#"{{"label": {}, "waitForInverse": [{row}, {column}], "quietMs": {quiet}, "timeoutMs": 20000, "required": true}}"#,
        quote(label)
    ))
}

/// Waits up to `timeout_ms` until `text` is visible, then lets the output settle.
pub fn wait_for_within(label: &str, text: &str, timeout_ms: u64) -> Step {
    Step(format!(
        r#"{{"label": {}, "waitFor": {}, "timeoutMs": {timeout_ms}, "required": true}}"#,
        quote(label),
        quote(text)
    ))
}

/// Waits until one of `texts` is visible, then lets the output settle.
pub fn wait_for_any(label: &str, texts: &[&str]) -> Step {
    let texts: Vec<String> = texts.iter().map(|text| quote(text)).collect();
    Step(format!(
        r#"{{"label": {}, "waitFor": [{}], "timeoutMs": 20000, "required": true}}"#,
        quote(label),
        texts.join(", ")
    ))
}

/// Waits until a run of consecutive `rows` (screen row, text) of a screen `height` rows tall is
/// visible as those whole rows ([`rows_text`]), then lets the output settle: the wait for the
/// frame a comparison reads when a step redraws more than one row, or a list settles after the
/// prompt.
pub fn wait_for_rows(label: &str, rows: &[(usize, String)], height: usize) -> Step {
    wait_for(label, &rows_text(rows, height))
}

/// `step` without the wait for quiet output after it, its label followed by ` input`: the action
/// of a key or text step whose snapshot the waits after it take, under the step's own label.
pub fn acting(step: Step) -> Step {
    let label = step.label();
    let input = format!("{label} input");
    quick(Step(step.0.replacen(&quote(&label), &quote(&input), 1)))
}

/// `step` as [`acting`], then the wait for `rows` ([`wait_for_rows`]) under the step's own label:
/// the snapshot of a key or text step taken when the rows its check reads are drawn.
pub fn drawn_rows(step: Step, rows: &[(usize, String)], height: usize) -> [Step; 2] {
    let label = step.label();
    [acting(step), wait_for_rows(&label, rows, height)]
}

impl Step {
    /// The step's label.
    pub fn label(&self) -> String {
        Json::parse(&self.0)["label"].str().to_owned()
    }
}

/// The text a wait matches for the run of consecutive `rows` with the most rows that are not
/// blank, then the most rows (the first of equal runs): their texts without trailing spaces, one a
/// line, between the line ends the screen has around them.
pub fn rows_text(rows: &[(usize, String)], height: usize) -> String {
    let mut sorted: Vec<&(usize, String)> = rows.iter().collect();
    sorted.sort_by_key(|(at, _)| *at);
    let mut runs: Vec<Vec<&(usize, String)>> = Vec::new();
    for entry in sorted {
        match runs.last_mut() {
            Some(run) if run.last().unwrap().0 + 1 == entry.0 => run.push(entry),
            _ => runs.push(vec![entry]),
        }
    }
    // Blank rows match anywhere on the screen, so the run with the most text is waited for.
    let filled = |run: &Vec<&(usize, String)>| {
        let texts = run.iter().filter(|(_, text)| !text.trim().is_empty());
        (texts.count(), run.len())
    };
    let most = runs.iter().map(filled).max().expect("a row to wait for");
    let run = runs.iter().find(|run| filled(run) == most).unwrap();
    let texts: Vec<&str> = run
        .iter()
        .map(|(_, text)| text.trim_end_matches(' '))
        .collect();
    let before = if run[0].0 > 0 { "\n" } else { "" };
    let after = if run.last().unwrap().0 + 1 < height {
        "\n"
    } else {
        ""
    };
    format!("{before}{}{after}", texts.join("\n"))
}

/// Waits until `text` is no longer visible, then lets the output settle.
pub fn wait_gone(label: &str, text: &str) -> Step {
    Step(format!(
        r#"{{"label": {}, "waitForGone": {}, "timeoutMs": 20000, "required": true}}"#,
        quote(label),
        quote(text)
    ))
}

/// Observes whether text appears before the timeout, including when absence is expected.
pub fn observe_text(label: &str, text: &str, timeout_ms: u64) -> Step {
    Step(format!(
        r#"{{"label": {}, "waitFor": {}, "timeoutMs": {timeout_ms}}}"#,
        quote(label),
        quote(text)
    ))
}

/// Sends keys such as `Down`, `Enter`, `Esc` or `Ctrl+C`, then lets the output settle.
pub fn keys(label: &str, names: &[&str]) -> Step {
    let names: Vec<String> = names.iter().map(|name| quote(name)).collect();
    Step(format!(
        r#"{{"label": {}, "keys": [{}]}}"#,
        quote(label),
        names.join(", ")
    ))
}

/// Sends keys `gap_ms` apart (the harness also waits that long after the last one), then lets
/// the output settle.
pub fn keys_apart(label: &str, names: &[&str], gap_ms: u64) -> Step {
    let names: Vec<String> = names.iter().map(|name| quote(name)).collect();
    Step(format!(
        r#"{{"label": {}, "keys": [{}], "gapMs": {gap_ms}}}"#,
        quote(label),
        names.join(", ")
    ))
}

/// Types `text` in one write, then lets the output settle.
pub fn text(label: &str, text: &str) -> Step {
    Step(format!(
        r#"{{"label": {}, "text": {}}}"#,
        quote(label),
        quote(text)
    ))
}

/// Pastes `text`, bracketed once the program has set bracketed paste, with CR line breaks.
pub fn paste(label: &str, text: &str) -> Step {
    Step(format!(
        r#"{{"label": {}, "paste": {}}}"#,
        quote(label),
        quote(text)
    ))
}

/// Writes `text` to the console input unchanged.
pub fn raw(label: &str, text: &str) -> Step {
    Step(format!(
        r#"{{"label": {}, "raw": {}}}"#,
        quote(label),
        quote(text)
    ))
}

/// Resizes the pseudo console, then lets the output settle.
pub fn resize(label: &str, columns: usize, rows: usize) -> Step {
    Step(format!(
        r#"{{"label": {}, "resize": {{"columns": {columns}, "rows": {rows}}}}}"#,
        quote(label)
    ))
}

/// Sends an empty POST to `url`, a loopback address, such as a mock provider's tick route that
/// releases held events, then lets the output settle.
pub fn post(label: &str, url: &str) -> Step {
    Step(format!(
        r#"{{"label": {}, "post": {}, "required": true}}"#,
        quote(label),
        quote(url)
    ))
}

/// Waits `ms` milliseconds, then takes a snapshot.
pub fn sleep(label: &str, ms: u64) -> Step {
    Step(format!(r#"{{"label": {}, "sleepMs": {ms}}}"#, quote(label)))
}

/// Waits until the next key is no longer typed in one go with a key that went past the prompt on
/// the screen: before that it approves nothing.
pub fn pause(label: &str) -> Step {
    sleep(label, 1600)
}

/// Terminates the program's job with exit code 1, as a forced kill does.
pub fn terminate(label: &str) -> Step {
    Step(format!(
        r#"{{"label": {}, "terminate": 1, "required": true}}"#,
        quote(label)
    ))
}

/// Closes the pseudo console, as closing the terminal's window does: the program gets the
/// console's close event.
pub fn close_console(label: &str) -> Step {
    Step(format!(
        r#"{{"label": {}, "closeConsole": true}}"#,
        quote(label)
    ))
}

/// Waits up to `timeout_ms` for output that arrives after the step starts and contains `raw`,
/// then terminates the program's job with exit code 1 at once, as a forced kill timed on a frame
/// does.
pub fn terminate_when_raw(label: &str, raw: &str, timeout_ms: u64) -> Step {
    Step(format!(
        r#"{{"label": {}, "terminate": 1, "whenRaw": {}, "timeoutMs": {timeout_ms}, "required": true}}"#,
        quote(label),
        quote(raw)
    ))
}

/// `step` without the wait for quiet output after it: its snapshot is taken at once, so that the
/// next step follows within the fixtures' windows.
pub fn quick(step: Step) -> Step {
    let body = step.0.trim_end().strip_suffix('}').expect("a JSON object");
    Step(format!(r#"{body}, "settle": false}}"#))
}

/// Waits for the program to exit.
pub fn wait_exit(label: &str) -> Step {
    wait_exit_within(label, 15_000)
}

/// Waits up to `timeout_ms` for the program to exit.
pub fn wait_exit_within(label: &str, timeout_ms: u64) -> Step {
    Step(format!(
        r#"{{"label": {}, "waitExit": true, "timeoutMs": {timeout_ms}, "required": true}}"#,
        quote(label)
    ))
}

/// The milliseconds a consent dialog, such as the question whether to send the conversation
/// history to another endpoint, waits after its frame before it takes a key: the shell's
/// `HISTORY_QUIET` (apps/cli/src/adapters/input/tui/terminal.rs). A key read earlier is
/// discarded and starts the wait again.
pub const CONSENT_QUIET_MS: u64 = 300;

/// The milliseconds within which a second Ctrl+C exits (fixtures/terminal/exit-paths.json).
const EXIT_WINDOW_MS: i64 = 800;
/// The label of the first pair [`exit_by_ctrl_c_twice`] writes.
const EXIT_PAIR: &str = "ctrl-c-twice";
/// The label of the second press of [`exit_after_first_ctrl_c`].
const EXIT_SECOND: &str = "ctrl-c-2";
/// The label of the wait after either pair.
pub const EXIT_FIRST: &str = "exit-first";
/// How many pairs a launch writes at most, the first included.
const EXIT_PAIRS: usize = 5;

/// The steps that end a launch: each pair and the wait for the exit after it.
pub type ExitSteps = [Step; 2 * EXIT_PAIRS];

/// A launch's last steps: Ctrl+C twice, 300 ms apart, and the wait for the program to exit,
/// whose snapshot is labelled `exit`.
pub fn exit_by_ctrl_c_twice() -> ExitSteps {
    exit_by_ctrl_c_twice_apart(300)
}

/// As [`exit_by_ctrl_c_twice`], with the pair written `gap_ms` apart. A harness that stalls
/// between the two writes for longer than the exit window gets no exit: the second press arms the
/// window again, as any press after it does. That is what wave 8's one timeout of
/// esc_on_a_typed_draft_after_an_armed_exit showed, as a harness that wrote its pair 932 ms apart
/// showed before it (evidence 23c1c301-3413-49af-9558-f92eb274c377, escarm-cc-esc2 r01). So the
/// pair is written again after each wait, until the harness has written [`EXIT_PAIRS`]. The launch
/// fails when a pair written within the window did not end the program ([`exit_failure`]), and
/// when no pair did.
pub fn exit_by_ctrl_c_twice_apart(gap_ms: u64) -> ExitSteps {
    let pair = keys_apart(EXIT_PAIR, &["Ctrl+C", "Ctrl+C"], gap_ms);
    exit_waits(pair, None)
}

/// What the spinner row shows while a Turn runs, a Turn that a sub-agent's notification started
/// included.
const WORKING: &str = "Working…";

/// As [`exit_by_ctrl_c_twice`], after a wait, labelled `idle`, until no Turn runs: for a launch
/// whose last Turn may still run, such as the one a background sub-agent's notification starts. A
/// Ctrl+C read while a Turn runs stops that Turn and does not arm the exit, so a pair written then
/// ends nothing (fixtures/terminal/ctrlc-during-turn-120x40.json, ctrlc-turn-quick). A sub-agent
/// that still runs can end between this wait and the pair, which then meets the Turn of its
/// notification: wait for that Turn's reply before these steps.
pub fn exit_when_idle() -> Vec<Step> {
    let mut steps = vec![wait_gone("idle", WORKING)];
    steps.extend(exit_by_ctrl_c_twice());
    steps
}

/// A launch's last steps after a first Ctrl+C written by the step labelled `first`, such as one
/// whose snapshot shows the hint it draws: the second press, labelled `ctrl-c-2`, then the waits
/// of [`exit_by_ctrl_c_twice`]. A pair whose two presses the harness wrote further apart than the
/// exit window, as a wait between them can under load, is written again, as there.
pub fn exit_after_first_ctrl_c(first: &str) -> ExitSteps {
    exit_waits(keys(EXIT_SECOND, &["Ctrl+C"]), Some(first))
}

/// `pair`, the wait for the exit after it, and the pair written again with a wait of its own, up to
/// [`EXIT_PAIRS`], the last wait required. The first wait names the step of the pair's first press,
/// `first`, when the pair has two steps. Once the program has exited, the pairs left reach nobody
/// and their waits end at once.
fn exit_waits(pair: Step, first: Option<&str>) -> ExitSteps {
    let first = first.map_or(String::new(), |label| {
        let second = quote(&pair.label());
        format!(
            r#", "firstPress": {}, "secondPress": {second}"#,
            quote(label)
        )
    });
    std::array::from_fn(|at| match (at / 2 + 1, at % 2) {
        (1, 0) => pair.clone(),
        (1, _) => Step(format!(
            r#"{{"label": {}, "waitExit": true, "timeoutMs": 15000{first}}}"#,
            quote(EXIT_FIRST)
        )),
        (2, 0) => quick(keys_apart("ctrl-c-twice-again", &["Ctrl+C", "Ctrl+C"], 300)),
        (n, 0) => {
            let label = format!("ctrl-c-twice-again-{n}");
            quick(keys_apart(&label, &["Ctrl+C", "Ctrl+C"], 300))
        }
        (EXIT_PAIRS, _) => wait_exit("exit"),
        (n, _) => quick(Step(format!(
            r#"{{"label": "exit-after-{n}", "waitExit": true, "timeoutMs": 15000}}"#
        ))),
    })
}

/// `step`, a wait, that writes `input` again each second until it is met: `"keys": …` or
/// `"raw": …`, for keys that mean something only when the shell takes them up in time. The wait is
/// for what the last `presses` keys before it ask together. It fails when the shell took them in
/// time and did not do it: only a late shell gets them again.
pub fn again(step: Step, input: &str, presses: usize) -> Step {
    let body = step.0.trim_end().strip_suffix('}').expect("a JSON object");
    let within = match presses {
        1 => EXIT_WINDOW_MS / 2,
        _ => EXIT_WINDOW_MS,
    };
    Step(format!(
        r#"{body}, "again": {{{input}, "gapMs": 300, "presses": {presses}, "withinMs": {within}}}}}"#
    ))
}

/// `steps` whose required waits for a hint such as 'Press Ctrl-C again to exit', or for what two
/// Ctrl+C ask, write the keys of the step before them [`again`]. The hint shows for 800 ms from
/// when its key was read, and not at all when a busy shell takes that key up later; two presses
/// it reads further apart than that ask nothing.
fn with_hint_keys(steps: Vec<Step>) -> Vec<Step> {
    let written: Vec<Json> = steps.iter().map(Step::json).collect();
    let input = |at: usize| {
        let step = &written[at];
        let before = &written[at.checked_sub(1)?];
        let asked = step.get("waitFor").is_some() && exit_presses(before) == 2;
        let hint = waits_for_hint(step);
        if !(asked || hint) || step.get("required").is_none() || step.get("again").is_some() {
            return None;
        }
        ["keys", "raw"].into_iter().find_map(|kind| {
            let input = before.get(kind)?.to_text();
            Some((format!(r#""{kind}": {input}"#), if hint { 1 } else { 2 }))
        })
    };
    let inputs: Vec<Option<(String, usize)>> = (0..steps.len()).map(input).collect();
    steps
        .into_iter()
        .zip(inputs)
        .map(|(step, input)| match input {
            Some((input, presses)) => again(step, &input, presses),
            None => step,
        })
        .collect()
}

/// Whether `step` waits for the hint a first press shows, such as 'Press Ctrl-C again to exit'.
fn waits_for_hint(step: &Json) -> bool {
    let hints = ["Ctrl-C again to ", "Ctrl-D again to ", "esc again to "];
    match step.get("waitFor") {
        Some(Json::String(text)) => hints.iter().any(|hint| text.contains(hint)),
        _ => false,
    }
}

/// How often `step` writes Ctrl+C, when it writes nothing else.
fn exit_presses(step: &Json) -> usize {
    match step.get("keys").map(Json::strings) {
        Some(keys) if keys.iter().all(|key| key == "Ctrl+C") => keys.len(),
        _ => 0,
    }
}

/// `steps` with the wait of [`exit_waits`] in place of a required wait for the exit that follows
/// two presses of Ctrl+C, in one step or in two: on a loaded machine the wait between them can
/// take longer than the exit window, and the pair is then written again.
fn with_exit_waits(steps: &[Step]) -> Vec<Step> {
    let written: Vec<Json> = steps.iter().map(Step::json).collect();
    let at = written
        .iter()
        .rposition(|step| step.get("waitExit").is_some() && step.get("required").is_some());
    let waited = |label: &str| written.iter().any(|step| step["label"].str() == label);
    let Some(at) = at.filter(|at| *at > 0 && !waited(EXIT_FIRST)) else {
        return steps.to_vec();
    };
    // The first of two single presses can have the wait for its hint after it.
    let before = (0..at - 1).rev().find(|at| !waits_for_hint(&written[*at]));
    let first = match (exit_presses(&written[at - 1]), before) {
        (2, _) => at - 1,
        (1, Some(before)) if exit_presses(&written[before]) == 1 => before,
        _ => return steps.to_vec(),
    };
    let label = written[first]["label"].str();
    let mut waits = exit_waits(steps[at - 1].clone(), Some(label)).to_vec();
    // The wait the test wrote is the last one, under its own label and with its own limit.
    waits.pop();
    let mut all = steps[..at - 1].to_vec();
    all.extend(waits);
    all.extend_from_slice(&steps[at..]);
    all
}

/// Why a launch fails whose program did or did not exit (`exited`) by the first wait after a
/// Ctrl+C pair the harness wrote at `times` (milliseconds from start): a pair written within the
/// exit window that did not end the program, whatever the pair written after it did. `None` when
/// the pair ended the program or was written further apart than the window.
pub fn exit_pair_failure(exited: bool, times: &[i64]) -> Option<String> {
    let gap = times[times.len() - 1] - times[0];
    (!exited && gap <= EXIT_WINDOW_MS).then(|| {
        format!(
            "the program did not exit on Ctrl+C twice written {gap} ms apart, within the \
             {EXIT_WINDOW_MS} ms window"
        )
    })
}

/// Why a launch whose steps end with [`ExitSteps`] fails, read from the harness's records and
/// inputs: one of its pairs, whichever, is an [`exit_pair_failure`]. A pair that reached the
/// shell further apart than the window, by the times of its Ctrl+C `reads`, is none: the console
/// of a loaded machine can hold a press back.
pub fn exit_failure(records: &[Json], inputs: &[Json], reads: &[i64]) -> Option<String> {
    let first = (records.iter()).position(|record| record["label"].str() == EXIT_FIRST)?;
    let waits = (first..records.len()).step_by(2).take(EXIT_PAIRS);
    waits
        .map_while(|at| {
            let exited = records[at]["outcome"].get("matched")?.bool();
            let times = match at == first {
                true => first_pair_times(records, inputs, &records[first]),
                false => step_input_times(inputs, &records[at - 1]),
            };
            let next = (records.get(at + 1))
                .and_then(|record| step_input_times(inputs, record).first().copied())
                .unwrap_or(i64::MAX);
            let arrived: Vec<i64> = (reads.iter().copied())
                .filter(|read| (times[0] - READ_SLACK_MS..next - READ_SLACK_MS).contains(read))
                .collect();
            let late =
                arrived.len() > 1 && arrived[arrived.len() - 1] - arrived[0] > EXIT_WINDOW_MS;
            Some(exit_pair_failure(exited, &times).filter(|_| !late))
        })
        .find_map(|failure| failure)
}

/// Whether the hint of a first Ctrl+C was over when the shell took the second up, of the presses
/// that (arrived, were taken up) at `presses`. One that arrived within the window ends the program
/// however late a busy shell takes it up, and the last frame can then lack the hint.
pub fn hint_ran_out(presses: &[(i64, i64)]) -> bool {
    matches!(presses, [.., (first, _), (_, last)] if last - first > EXIT_WINDOW_MS - READ_SLACK_MS)
}

/// Why a launch fails whose shell reported `handled` (crates/ryuzi-engine/src/adapters/output/
/// process.rs, `report_input_read`): one of its inputs waited for longer than [`BUSY_MS`] until
/// the shell had handled it, or most of them for longer than [`SLOW_MS`], while the machine had
/// processors to spare. The harness waits for a busy shell, so that no step fails by it: a shell
/// that is slow by its own work must.
pub fn busy_failure(handled: &str) -> Option<String> {
    let inputs = handled.lines().filter_map(|line| {
        let mut fields = line.split(' ').skip(1);
        let done = fields.next()? == "done";
        let mut number = fields.skip(1).map(|field| field.parse::<u64>().ok());
        let (took, idle) = (number.next()??, number.next()??);
        done.then_some((took, idle >= IDLE_PERCENT))
    });
    let inputs: Vec<(u64, bool)> = inputs.collect();
    let longer = |limit: u64| (inputs.iter()).filter(move |(took, own)| *own && *took > limit);
    if let Some((took, _)) = longer(BUSY_MS).next() {
        return Some(format!(
            "the shell was busy for {took} ms with what it read, more than {BUSY_MS} ms, while \
             the machine had processors to spare"
        ));
    }
    let slow = longer(SLOW_MS).count();
    (slow >= SLOW_INPUTS && 2 * slow > inputs.len()).then(|| {
        format!(
            "the shell was busy for more than {SLOW_MS} ms with {slow} of the {} inputs it read, \
             while the machine had processors to spare",
            inputs.len()
        )
    })
}

/// How long a shell in the debug build may take over one input: a prompt of 240 KB takes it 2 s.
const BUSY_MS: u64 = 5_000;
/// How long it may take over most of its inputs: a key takes it less than 0.1 s.
const SLOW_MS: u64 = 1_000;
/// From how many inputs on a launch tells that.
const SLOW_INPUTS: usize = 3;
/// From how many percent of idle time on a machine had a processor for the shell.
const IDLE_PERCENT: u64 = 30;

/// The shell's clock and the harness's count from the same start, which each reads for itself.
const READ_SLACK_MS: i64 = 50;

/// The harness times of the two presses of the pair before `wait`, the first wait for the exit.
fn first_pair_times(records: &[Json], inputs: &[Json], wait: &Json) -> Vec<i64> {
    let times = |label: &str| step_input_times(inputs, labelled(records, label));
    match wait["action"].get("firstPress") {
        Some(label) => vec![
            times(label.str())[0],
            *(times(wait["action"]["secondPress"].str()).last()).expect("the second press"),
        ],
        None => times(EXIT_PAIR),
    }
}

/// The harness times of the input writes of the step of `record`.
fn step_input_times(inputs: &[Json], record: &Json) -> Vec<i64> {
    let index = record["index"].integer();
    inputs
        .iter()
        .filter(|input| input["step"].integer() == index && input["origin"].str() != "reply")
        .map(|input| input["atMs"].integer())
        .collect()
}

fn labelled<'a>(records: &'a [Json], label: &str) -> &'a Json {
    records
        .iter()
        .find(|record| record["label"].str() == label)
        .unwrap_or_else(|| panic!("no step {label}"))
}

/// The tests' mock model listing: each recorded Model and the effort its recording shows.
/// Entries not in the list have no effort levels.
fn mock_model_listing() -> serde_json::Value {
    serde_json::json!({
        // fixtures/discovery/slash-menu-120x40.json: Opus 5.5 defaults to medium.
        "anthropic::claude-opus-5-5": {
            "effortLevels": ["low", "medium", "high", "xhigh", "max"],
            "defaultEffort": "medium"
        },
        // fixtures/selection/launch-model-flag-120x40.json, alias: Sonnet 5.5 defaults to medium.
        "anthropic::claude-sonnet-5-5": {
            "effortLevels": ["low", "medium", "high", "xhigh", "max"],
            "defaultEffort": "medium"
        },
        // fixtures/selection/model-picker-effort-nondefault-120x40.json: Haiku 5.5 shows Medium (default).
        "anthropic::claude-haiku-5-5": {
            "effortLevels": ["low", "medium", "high", "xhigh", "max"],
            "defaultEffort": "medium"
        },
        // fixtures/terminal/model-origin-display.json, project wins: Opus 4.6 defaults to high.
        "anthropic::claude-opus-4-6": {
            "effortLevels": ["low", "medium", "high", "max"],
            "defaultEffort": "high"
        },
        // fixtures/selection/launch-model-flag-120x40.json, full ID: Sonnet 4.6 defaults to high.
        "anthropic::claude-sonnet-4-6": {
            "effortLevels": ["low", "medium", "high", "max"],
            "defaultEffort": "high"
        }
        // fixtures/terminal/model-origin-display.json, local wins: Haiku 4.5 has no effort
        // levels and is deliberately absent.
    })
}

/// Profile settings with the mock model listing injected for one launch.
struct MockListing {
    path: PathBuf,
    original: Option<Vec<u8>>,
    written: Vec<u8>,
    injected: Vec<(String, serde_json::Value)>,
    had_model_settings: bool,
}

fn inject_mock_listing(profile: &Path) -> Option<MockListing> {
    let path = profile.join("settings.json");
    let original = fs::read(&path).ok();
    let mut settings = match &original {
        Some(bytes) => serde_json::from_slice::<serde_json::Value>(bytes).ok()?,

        None => serde_json::json!({}),
    };
    let object = settings.as_object_mut()?;
    let had_model_settings = object.contains_key("modelSettings");
    if object
        .get("modelSettings")
        .is_some_and(|value| !value.is_object())
    {
        return None;
    }
    if !had_model_settings {
        object.insert("modelSettings".into(), serde_json::json!({}));
    }
    let entries = mock_model_listing();
    let entries = entries.as_object().unwrap();
    let model_settings = object.get_mut("modelSettings")?.as_object_mut()?;
    let mut injected = Vec::new();
    for (key, value) in entries {
        if !model_settings.contains_key(key) {
            model_settings.insert(key.clone(), value.clone());
            injected.push((key.clone(), value.clone()));
        }
    }
    if injected.is_empty() {
        return None;
    }
    let mut text = serde_json::to_string_pretty(&settings).unwrap();
    text.push('\n');
    fs::write(&path, &text).unwrap();
    Some(MockListing {
        path,
        original,
        written: text.into_bytes(),
        injected,
        had_model_settings,
    })
}

fn restore_mock_listing(listing: MockListing) {
    let current = fs::read(&listing.path).ok();
    if current.as_deref() == Some(listing.written.as_slice()) {
        match listing.original {
            Some(bytes) => fs::write(&listing.path, bytes).unwrap(),
            None => {
                let _ = fs::remove_file(&listing.path);
            }
        }
        return;
    }
    let Some(mut value) =
        current.and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
    else {
        match listing.original {
            Some(bytes) => fs::write(&listing.path, bytes).unwrap(),
            None => {
                let _ = fs::remove_file(&listing.path);
            }
        }
        return;
    };
    if let Some(object) = value.as_object_mut() {
        let mut empty = false;
        if let Some(model_settings) = object
            .get_mut("modelSettings")
            .and_then(serde_json::Value::as_object_mut)
        {
            // Removed in place, so that the keys after it keep the order the shell wrote.
            for (key, value) in &listing.injected {
                if model_settings.get(key) == Some(value) {
                    model_settings.shift_remove(key);
                }
            }
            empty = model_settings.is_empty();
        }
        if empty && !listing.had_model_settings {
            object.shift_remove("modelSettings");
        }
    }
    let mut text = serde_json::to_string_pretty(&value).unwrap();
    text.push('\n');
    fs::write(&listing.path, text).unwrap();
}

/// Fresh home, profile, temporary and workspace directories for a series of launches, and a
/// loopback listener that stands in for the Provider and the proxy. Removed when dropped.
pub struct Probe {
    root: PathBuf,
    pub home: PathBuf,
    pub profile: PathBuf,
    pub temp: PathBuf,
    stand_in: TcpListener,
}

impl Probe {
    pub fn new() -> Probe {
        static PROBES: AtomicUsize = AtomicUsize::new(0);
        let base = super::test_root();
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let probe = PROBES.fetch_add(1, Ordering::Relaxed);
        let root = base.join(format!("p{}-{probe}-{nonce}", process::id()));
        fs::create_dir_all(&root).unwrap();
        Self::in_root(root)
    }

    /// For fixtures whose absolute paths must fit on one recorded row.
    pub fn with_short_home() -> Probe {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let root = super::test_root().join(format!("s{}-{id}", process::id()));
            match fs::create_dir(&root) {
                Ok(()) => return Self::in_root(root),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("cannot create probe directory: {e}"),
            }
        }
    }

    fn in_root(root: PathBuf) -> Probe {
        let stand_in = TcpListener::bind("127.0.0.1:0").unwrap();
        stand_in.set_nonblocking(true).unwrap();
        let probe = Probe {
            home: root.join("home"),
            profile: root.join("profile"),
            temp: root.join("temp"),
            root,
            stand_in,
        };
        for dir in [&probe.home, &probe.profile, &probe.temp] {
            fs::create_dir(dir).unwrap();
        }
        probe
    }

    /// Creates a directory, relative to the probe root, and returns its path.
    pub fn dir(&self, relative: &str) -> PathBuf {
        let path = self.root.join(relative);
        fs::create_dir_all(&path).unwrap();
        path
    }

    /// Creates a directory whose absolute path is exactly `length` characters long.
    pub fn dir_of_length(&self, length: usize) -> PathBuf {
        let prefix = self.root.join("w").to_string_lossy().len();
        assert!(length > prefix, "the probe root is too long for {length}");
        let name = format!("w{}", "x".repeat(length - prefix));
        let path = self.dir(&name);
        assert_eq!(path.to_string_lossy().chars().count(), length);
        path
    }

    /// Writes the global state file with completed onboarding and the given trusted
    /// workspaces, and returns its bytes.
    pub fn seed_profile(&self, trusted: &[&Path]) -> Vec<u8> {
        let projects: Vec<String> = trusted
            .iter()
            .map(|path| {
                format!(
                    "    {}: {{\n      \"hasTrustDialogAccepted\": true\n    }}",
                    quote(&forward(path))
                )
            })
            .collect();
        // Written as a serializer writes it, since a fullscreen session rewrites the file when
        // it records and clears its boot entry.
        let projects = if projects.is_empty() {
            "{}".to_owned()
        } else {
            format!("{{\n{}\n  }}", projects.join(",\n"))
        };
        // The probe's key is approved, as the comparator's fixtures seed its tail (ADR 0010).
        let text = format!(
            "{{\n  \"hasCompletedOnboarding\": true,\n  \"customApiKeyResponses\": {{\n    \"approved\": [\n      \"{KEY_FINGERPRINT}\"\n    ],\n    \"rejected\": []\n  }},\n  \"projects\": {projects}\n}}\n"
        );
        fs::write(self.global_state_path(), &text).unwrap();
        text.into_bytes()
    }

    pub fn global_state_path(&self) -> PathBuf {
        self.profile.join(".ryuzi.json")
    }

    pub fn global_state(&self) -> Json {
        Json::parse(&fs::read_to_string(self.global_state_path()).unwrap())
    }

    /// Rewrites the global state file with `change` applied to its top-level object.
    pub fn edit_global_state(&self, change: impl FnOnce(&mut Vec<(String, Json)>)) {
        let Json::Object(mut members) = self.global_state() else {
            panic!("the global state file is not an object")
        };
        change(&mut members);
        fs::write(self.global_state_path(), Json::Object(members).to_text()).unwrap();
    }

    /// Writes the profile's user settings file.
    pub fn write_settings(&self, text: &str) {
        fs::write(self.profile.join("settings.json"), text).unwrap();
    }

    /// The profile's user settings file, parsed.
    pub fn settings(&self) -> Json {
        Json::parse(&fs::read_to_string(self.profile.join("settings.json")).unwrap())
    }

    /// The records of the profile's prompt history, `history.jsonl`; none when it is missing.
    pub fn history(&self) -> Vec<Json> {
        match fs::read_to_string(self.profile.join("history.jsonl")) {
            Ok(text) => text.lines().map(Json::parse).collect(),
            Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
            Err(error) => panic!("read history.jsonl: {error}"),
        }
    }

    /// The workspace keys of the global state file's `projects` object whose entry records
    /// an accepted trust dialog.
    pub fn trusted_projects(&self) -> Vec<String> {
        let state = self.global_state();
        let Some(Json::Object(projects)) = state.get("projects") else {
            return Vec::new();
        };
        projects
            .iter()
            .filter(|(_, entry)| entry.get("hasTrustDialogAccepted") == Some(&Json::Bool(true)))
            .map(|(key, _)| key.clone())
            .collect()
    }

    /// Saves `key` for the Provider `provider`, whose name the shell shows as `name`, in the
    /// probe's profile through `/login <provider> default` in a launch of its own at 120x40, as a user
    /// does once: the shell asks for the key, saves it with DPAPI and logs in. `extra` is
    /// added to the launch's environment.
    pub fn save_key(
        &self,
        cwd: &Path,
        provider: &str,
        name: &str,
        key: &str,
        extra: &[(&'static str, String)],
    ) {
        let steps = [
            wait_for("composer", &format!("{PRODUCT} v{VERSION}")),
            text("login", &format!("/login {provider} default")),
            sleep("typed", 300),
            keys("login-enter", &["Enter"]),
            wait_for("asked", &format!("Paste your {name} (default) API key")),
            paste("key", key),
            sleep("pasted", 300),
            keys("save", &["Enter"]),
            wait_for("saved", "Select model"),
            keys("close-picker", &["Esc"]),
            keys("exit-1", &["Ctrl+C"]),
            keys("exit-2", &["Ctrl+C"]),
            wait_exit("exit"),
        ];
        let capture = self.launch_with(&[], cwd, (120, 40), &steps, extra);
        assert_eq!(capture.exit_code(), 0, "saving the {name} key");
    }

    /// Runs the packaged binary with no arguments in `cwd` on a pseudo console of `size`
    /// (columns, rows).
    pub fn launch(&self, cwd: &Path, size: (usize, usize), steps: &[Step]) -> Capture {
        self.run(env!("CARGO_BIN_EXE_ryuzi"), &[], cwd, size, steps)
    }

    /// Runs the packaged binary with `args` and `extra` variables in its environment.
    pub fn launch_with(
        &self,
        args: &[&str],
        cwd: &Path,
        size: (usize, usize),
        steps: &[Step],
        extra: &[(&'static str, String)],
    ) -> Capture {
        self.launch_program(env!("CARGO_BIN_EXE_ryuzi"), args, cwd, size, steps, extra)
    }

    /// Like launch_with, but deliver each complete harness record while the scenario runs,
    /// including a timed-out wait before the harness checks below can fail.
    pub fn launch_observed(
        &self,
        args: &[&str],
        cwd: &Path,
        size: (usize, usize),
        steps: &[Step],
        extra: &[(&'static str, String)],
        mut observe: impl FnMut(&Json),
    ) -> Capture {
        self.run_with(
            (env!("CARGO_BIN_EXE_ryuzi"), args),
            cwd,
            size,
            steps,
            (extra, &[]),
            Some(Control {
                inherit: None,
                proceed: &mut |record| {
                    observe(record);
                    true
                },
            }),
        )
    }

    /// Like launch_observed, on the profile's saved sign-ins alone: without the probe's key and
    /// its endpoint in the environment.
    pub fn launch_saved(
        &self,
        args: &[&str],
        cwd: &Path,
        size: (usize, usize),
        steps: &[Step],
        extra: &[(&'static str, String)],
        mut observe: impl FnMut(&Json),
    ) -> Capture {
        self.run_with(
            (env!("CARGO_BIN_EXE_ryuzi"), args),
            cwd,
            size,
            steps,
            (extra, &["ANTHROPIC_API_KEY", "ANTHROPIC_BASE_URL"]),
            Some(Control {
                inherit: None,
                proceed: &mut |record| {
                    observe(record);
                    true
                },
            }),
        )
    }

    pub fn launch_controlled(
        &self,
        args: &[&str],
        cwd: &Path,
        size: (usize, usize),
        steps: &[Step],
        extra: &[(&'static str, String)],
        control: Control<'_>,
    ) -> Capture {
        self.run_with(
            (env!("CARGO_BIN_EXE_ryuzi"), args),
            cwd,
            size,
            steps,
            (extra, &[]),
            Some(control),
        )
    }

    /// Like launch_with, without `NO_COLOR` in the environment, so that the shell draws its
    /// theme's colours.
    pub fn launch_coloured(
        &self,
        args: &[&str],
        cwd: &Path,
        size: (usize, usize),
        steps: &[Step],
        extra: &[(&'static str, String)],
    ) -> Capture {
        self.run_with(
            (env!("CARGO_BIN_EXE_ryuzi"), args),
            cwd,
            size,
            steps,
            (extra, &["NO_COLOR"]),
            None,
        )
    }

    /// Like launch_with, with the probe's variables named in `unset` left out of the
    /// environment, such as `NO_COLOR` or `WT_SESSION`.
    pub fn launch_unsetting(
        &self,
        args: &[&str],
        cwd: &Path,
        size: (usize, usize),
        steps: &[Step],
        (extra, unset): (&[(&'static str, String)], &[&str]),
    ) -> Capture {
        self.run_with(
            (env!("CARGO_BIN_EXE_ryuzi"), args),
            cwd,
            size,
            steps,
            (extra, unset),
            None,
        )
    }

    /// Runs the packaged binary under `cmd.exe` after 45 shell lines, as
    /// fixtures/terminal/trust-decline.json measured: cmd returns the program's status.
    pub fn launch_under_cmd(&self, cwd: &Path, size: (usize, usize), steps: &[Step]) -> Capture {
        self.launch_under_cmd_with(cwd, size, steps, &[])
    }

    /// As [`Probe::launch_under_cmd`], with `extra` variables in the environment.
    pub fn launch_under_cmd_with(
        &self,
        cwd: &Path,
        size: (usize, usize),
        steps: &[Step],
        extra: &[(&'static str, String)],
    ) -> Capture {
        let system_root = env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let cmd = format!(r"{system_root}\System32\cmd.exe");
        let line = format!(
            "(for /L %i in (1,1,45) do @echo shell-line-%i) & {}",
            env!("CARGO_BIN_EXE_ryuzi").replace('/', "\\")
        );
        self.launch_program(&cmd, &["/d", "/s", "/c", &line], cwd, size, steps, extra)
    }

    /// Runs `executable` with `args` in `cwd` on a pseudo console of `size`, with this probe's
    /// environment and `extra` added to it.
    pub fn launch_program(
        &self,
        executable: &str,
        args: &[&str],
        cwd: &Path,
        size: (usize, usize),
        steps: &[Step],
        extra: &[(&'static str, String)],
    ) -> Capture {
        self.run_with((executable, args), cwd, size, steps, (extra, &[]), None)
    }

    /// Runs the packaged binary with no arguments in `cwd`, with stdin, stdout and stderr piped
    /// and stdin at EOF.
    pub fn run_piped(&self, cwd: &Path) -> Output {
        self.run_piped_with(&[], cwd, &[])
    }

    /// Runs the packaged binary with `args` and `extra` variables in `cwd`, piped as
    /// [`Probe::run_piped`] does.
    pub fn run_piped_with(
        &self,
        args: &[&str],
        cwd: &Path,
        extra: &[(&'static str, String)],
    ) -> Output {
        let mut environment = self.environment();
        environment.retain(|(name, _)| !extra.iter().any(|(added, _)| added == name));
        environment.extend(extra.iter().cloned());
        let mut binary = Command::new(env!("CARGO_BIN_EXE_ryuzi"));
        binary
            .args(args)
            .current_dir(cwd)
            .env_clear()
            .envs(environment);
        for name in [
            "SystemRoot",
            "windir",
            "SystemDrive",
            "ComSpec",
            "PATHEXT",
            "OS",
        ] {
            if let Some(value) = env::var_os(name) {
                binary.env(name, value);
            }
        }
        binary
            .stdin(Stdio::piped())
            .output()
            .expect("launch the packaged binary with piped EOF")
    }

    /// The scrubbed environment of every launch, pointing at the probe's directories.
    fn environment(&self) -> Vec<(&'static str, String)> {
        let stand_in = format!("http://{}", self.stand_in.local_addr().unwrap());
        // A runner that guards the machine with its own refusing proxy names it here.
        let proxy = env::var("RYUZI_TEST_PROXY").unwrap_or_else(|_| stand_in.clone());
        let path = |dir: &Path| dir.to_string_lossy().into_owned();
        vec![
            ("PATH", r"C:\Windows\System32;C:\Windows".to_string()),
            ("WT_SESSION", "0c02f1c0-0000-4000-8000-0000000002f2".into()),
            ("NO_COLOR", "1".into()),
            ("DISABLE_TELEMETRY", "1".into()),
            ("DISABLE_AUTOUPDATER", "1".into()),
            ("RYUZI_DISABLE_NONESSENTIAL_TRAFFIC", "1".into()),
            ("RYUZI_CONFIG_DIR", path(&self.profile)),
            ("USERPROFILE", path(&self.home)),
            ("HOME", path(&self.home)),
            ("APPDATA", path(&self.home.join(r"AppData\Roaming"))),
            ("LOCALAPPDATA", path(&self.home.join(r"AppData\Local"))),
            ("TEMP", path(&self.temp)),
            ("TMP", path(&self.temp)),
            ("ANTHROPIC_API_KEY", DUMMY_KEY.into()),
            ("ANTHROPIC_BASE_URL", stand_in),
            ("HTTPS_PROXY", proxy.clone()),
            ("HTTP_PROXY", proxy),
            ("NO_PROXY", "127.0.0.1,localhost".into()),
        ]
    }

    fn run(
        &self,
        executable: &str,
        args: &[&str],
        cwd: &Path,
        size: (usize, usize),
        steps: &[Step],
    ) -> Capture {
        self.run_with((executable, args), cwd, size, steps, (&[], &[]), None)
    }

    fn run_with(
        &self,
        (executable, args): (&str, &[&str]),
        cwd: &Path,
        size: (usize, usize),
        steps: &[Step],
        (extra, unset): (&[(&'static str, String)], &[&str]),
        control: Option<Control<'_>>,
    ) -> Capture {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let path = |dir: &Path| dir.to_string_lossy().into_owned();
        let mut environment = self.environment();
        // A variable in `extra` replaces the probe's own, such as a PATH with git on it, and one
        // in `unset` is left out.
        environment.retain(|(name, _)| {
            !extra.iter().any(|(added, _)| added == name) && !unset.contains(name)
        });
        environment.extend(extra.iter().cloned());
        let run = RUNS.fetch_add(1, Ordering::Relaxed);
        let harness = self.root.join(format!("harness-{run}"));
        let interrupts = harness.join("interrupts.log");
        if steps.iter().any(|step| step.0.contains("\"Ctrl+C\"")) {
            environment.push(("INTERRUPT_READ_LOG", path(&interrupts)));
        }
        let progress = path(&harness.join("input.log"));
        environment.push(("INPUT_PROGRESS_LOG", progress.clone()));
        const LATE: &str = "INPUT_TAKEN_LATE_MS";
        let own = extra.iter().any(|(name, _)| *name == LATE);
        if let Some(late) = env::var(LATE).ok().filter(|_| !own) {
            environment.push((LATE, late));
        }
        let env: Vec<String> = environment
            .iter()
            .map(|(name, value)| format!("{}: {}", quote(name), quote(value)))
            .collect();
        let args: Vec<String> = args.iter().map(|arg| quote(arg)).collect();
        let steps = with_hint_keys(with_exit_waits(steps));
        let steps: Vec<&str> = steps.iter().map(|step| step.0.as_str()).collect();
        let inherit = control.as_ref().and_then(|control| control.inherit);
        let names = inherit.map_or_else(String::new, |(name, _)| format!(", {}", quote(name)));
        let scenario = format!(
            r#"{{"executable": {executable}, "args": [{args}], "cwd": {cwd},
"inheritEnv": ["SystemRoot", "windir", "SystemDrive", "ComSpec", "PATHEXT", "OS"{names}],
"env": {{{env}}}, "size": {{"columns": {columns}, "rows": {rows}}}, "scrollback": 5000,
"replies": "none", "settle": {{"quietMs": {QUIET_MS}, "unansweredMs": {UNANSWERED_MS}, "inputLog": {progress}}}, "fastAfterExit": true,
"steps": [{steps}]}}"#,
            progress = quote(&progress),
            executable = quote(executable),
            args = args.join(", "),
            cwd = quote(&path(cwd)),
            env = env.join(", "),
            columns = size.0,
            rows = size.1,
            steps = steps.join(",\n"),
        );
        fs::create_dir(&harness).unwrap();
        let scenario_path = harness.join("scenario.json");
        fs::write(&scenario_path, scenario).unwrap();
        let out = harness.join("capture");
        let listing = inject_mock_listing(&self.profile);
        let looked_up = Instant::now();
        let tool = conpty_capture();
        let tool_ms = looked_up.elapsed().as_millis();
        let launched = Instant::now();
        let mut command = Command::new(tool);
        command.env_remove("RYUZI_LIVE_OPENCODE_GO_KEY");
        if let Some((name, value)) = inherit {
            command.env(name, value);
        }
        if control.is_some() {
            command.stdin(Stdio::piped());
        }
        let mut child = command
            .arg(&scenario_path)
            .arg(&out)
            .spawn()
            .expect("run conpty-capture");
        if let Some(control) = control {
            let mut input = child.stdin.take().unwrap();
            follow_steps(&mut child, &out.join("steps.jsonl"), &mut |record| {
                use std::io::Write;
                let proceed = (control.proceed)(record);
                if record["action"].get("onStop").is_some()
                    && record["outcome"].get("matched") != Some(&Json::Bool(false))
                {
                    writeln!(input, "{}", if proceed { "continue" } else { "stop" }).unwrap();
                }
            });
        }
        let status = child.wait().expect("wait for conpty-capture");
        if let Some(dir) = env::var_os("HARNESS_TIMING_DIR") {
            let wall_ms = launched.elapsed().as_millis();
            record_timing(Path::new(&dir), &out, run, tool_ms, wall_ms, size);
        }
        if let Some(listing) = listing {
            restore_mock_listing(listing);
        }
        assert!(status.success(), "conpty-capture failed: {status}");
        let read = |name: &str| fs::read_to_string(out.join(name)).unwrap();
        let capture = Capture {
            result: Json::parse(&read("result.json")),
            records: read("steps.jsonl").lines().map(Json::parse).collect(),
            inputs: read("input.jsonl").lines().map(Json::parse).collect(),
            chunks: read("chunks.jsonl").lines().map(Json::parse).collect(),
            raw: fs::read(out.join("raw.vt")).unwrap(),
            interrupts: fs::read_to_string(&interrupts).unwrap_or_default(),
        };
        // Before the steps: an exit pair that failed also fails the required wait after it.
        if env::var_os(LATE).is_none() && !own {
            let handled = fs::read_to_string(&progress).unwrap_or_default();
            if let Some(failure) = busy_failure(&handled) {
                panic!("{failure}; {}", capture.last_writes());
            }
        }
        capture.assert_exit_pair();
        let failures = capture.result["stepFailures"].array();
        assert!(
            failures.is_empty(),
            "steps failed: {failures:?}; {}",
            capture.last_writes()
        );
        assert!(
            !capture.result["exit"]["terminatedByHarness"].bool(),
            "the program did not exit by itself; {}",
            capture.last_writes()
        );
        capture
    }

    /// Fails if the stand-in for the Provider and the proxy received a connection.
    pub fn assert_no_provider_request(&self) {
        match self.stand_in.accept() {
            Err(error) if error.kind() == ErrorKind::WouldBlock => {}
            Ok((_, peer)) => panic!("a connection reached the Provider stand-in from {peer}"),
            Err(error) => panic!("accept: {error}"),
        }
    }
}

/// Appends the launch's line to `<dir>/<pid>.jsonl`, as the module comment describes it.
fn record_timing(
    dir: &Path,
    out: &Path,
    run: usize,
    tool_ms: u128,
    wall_ms: u128,
    size: (usize, usize),
) {
    use std::io::Write;
    let steps = fs::read_to_string(out.join("timing.jsonl")).unwrap_or_default();
    let steps: Vec<&str> = steps.lines().collect();
    let first_output = fs::read_to_string(out.join("chunks.jsonl"))
        .ok()
        .and_then(|text| text.lines().next().map(str::to_owned))
        .unwrap_or_else(|| "null".into());
    let arguments: Vec<String> = env::args().skip(1).map(|arg| quote(&arg)).collect();
    let line = format!(
        r#"{{"args": [{}], "thread": {}, "pid": {}, "run": {run}, "toolMs": {tool_ms}, "wallMs": {wall_ms}, "size": [{}, {}], "firstOutput": {first_output}, "steps": [{}]}}"#,
        arguments.join(", "),
        quote(std::thread::current().name().unwrap_or("?")),
        process::id(),
        size.0,
        size.1,
        steps.join(", "),
    );
    let file = dir.join(format!("{}.jsonl", process::id()));
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(file) {
        // One write for the line and its end: a test that launches from two threads at once
        // would otherwise put both records on one line.
        let _ = file.write_all(format!("{line}\n").as_bytes());
    }
}

fn follow_steps(child: &mut process::Child, path: &Path, observe: &mut dyn FnMut(&Json)) {
    use std::io::{BufRead, BufReader};
    use std::time::Duration;

    let mut reader = None;
    let mut line = Vec::new();
    loop {
        let done = child.try_wait().unwrap().is_some();
        if reader.is_none() && path.exists() {
            reader = Some(BufReader::new(fs::File::open(path).unwrap()));
        }
        if let Some(reader) = &mut reader {
            // At the current end of the log even a UTF-8 character may be incomplete.
            while reader.read_until(b'\n', &mut line).unwrap() != 0 {
                if line.ends_with(b"\n") {
                    observe(&Json::parse(std::str::from_utf8(&line).unwrap()));
                    line.clear();
                }
            }
        }
        if done {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

/// What the harness recorded for one launch.
pub struct Capture {
    pub result: Json,
    records: Vec<Json>,
    inputs: Vec<Json>,
    chunks: Vec<Json>,
    raw: Vec<u8>,
    /// What the shell wrote to `INTERRUPT_READ_LOG`
    /// (crates/ryuzi-engine/src/adapters/output/process.rs, `report_interrupt_read`).
    interrupts: String,
}

impl Capture {
    fn record(&self, label: &str) -> &Json {
        labelled(&self.records, label)
    }

    /// Whether the wait of step `label` saw what it waited for.
    pub fn waited(&self, label: &str) -> bool {
        self.record(label)["outcome"]["matched"].bool()
    }

    /// The screen text required by a wait step.
    pub fn wait_text(&self, label: &str) -> &str {
        self.record(label)["action"]["waitFor"].str()
    }

    /// After [`exit_by_ctrl_c_twice`] or [`exit_after_first_ctrl_c`]: each pair ended the program,
    /// or the harness wrote its two presses further apart than the exit window.
    fn assert_exit_pair(&self) {
        let reads: Vec<i64> = self
            .interrupt_times()
            .map(|(arrived, ..)| arrived)
            .collect();
        if let Some(failure) = exit_failure(&self.records, &self.inputs, &reads) {
            panic!("{failure}; {}", self.last_writes());
        }
    }

    /// The harness times of the two presses of the pair before the first wait for the exit.
    pub fn exit_pair_times(&self) -> Vec<i64> {
        first_pair_times(&self.records, &self.inputs, self.record(EXIT_FIRST))
    }

    /// When each Ctrl+C arrived at the shell's console and when the shell took it up, in harness
    /// times, and for how long it was held back there.
    fn interrupt_times(&self) -> impl Iterator<Item = (i64, i64, i64)> + '_ {
        let start = self.result["startedAtUnixMs"].integer();
        self.interrupts.lines().filter_map(move |line| {
            let mut fields = line.split(' ').map(str::parse::<i64>);
            let mut next = || fields.next()?.ok();
            Some((next()? - start, next()? - start, next()?))
        })
    }

    /// What a Ctrl+C pair left in the hint's row of the last frame, which `screen` shows: `hint`, or
    /// `footer` again where a row is that and the hint's time was over ([`hint_ran_out`]).
    pub fn last_hint<'a>(&self, screen: &Json, hint: &'a str, footer: &'a str) -> &'a str {
        let presses: Vec<(i64, i64)> = (self.interrupt_times())
            .map(|(arrived, taken, _)| (arrived, taken))
            .collect();
        let shown = (0..screen["rows"].array().len()).any(|index| row(screen, index) == footer);
        match shown && hint_ran_out(&presses) {
            true => footer,
            false => hint,
        }
    }

    /// When the shell took the last Ctrl+C up, in harness times.
    pub fn last_interrupt(&self) -> i64 {
        let last = self.interrupt_times().last();
        last.expect("a Ctrl+C the shell read").1
    }

    /// The Ctrl+C presses the shell read, in harness times: when each arrived at its console, how
    /// long it was held back there and when the shell took it up. A press the harness wrote that
    /// is not among them never reached the shell, or the shell is still busy with something else.
    fn interrupt_reads(&self) -> String {
        let reads: Vec<String> = self
            .interrupt_times()
            .map(|(arrived, taken, held)| {
                format!("at {arrived} ms (held back {held} ms, taken up at {taken} ms)")
            })
            .collect();
        match reads.as_slice() {
            [] => "none".into(),
            reads => reads.join(", "),
        }
    }

    /// The last input writes with their harness times, the Ctrl+C presses the shell read, the last
    /// output's time, how the program ended and the screen before that: what tells a harness that
    /// stalled between two writes from a program that did not act on them.
    fn last_writes(&self) -> String {
        let writes: Vec<String> = self
            .inputs
            .iter()
            .filter(|input| input["origin"].str() != "reply")
            .map(|input| {
                format!(
                    "{} at {} ms (step {})",
                    input["origin"].str(),
                    input["atMs"].integer(),
                    input["step"].integer()
                )
            })
            .collect();
        let writes = &writes[writes.len().saturating_sub(4)..];
        let output = self.output_times().last().copied().unwrap_or(-1);
        // The last record is the cleanup's.
        let steps = self
            .records
            .split_last()
            .map_or(&[][..], |(_, steps)| steps);
        let screen = steps.last().map_or_else(Vec::new, |record| {
            let mut rows = record["screen"]["rows"].strings();
            rows.retain(|row| !row.trim().is_empty());
            rows
        });
        // A program that panicked has left its screen, and the message with it.
        let raw = String::from_utf8_lossy(&self.raw);
        let panic = raw.find("panicked at ").map_or("", |at| {
            let end = raw[at..]
                .find("note: run with")
                .map_or(raw.len(), |end| at + end);
            &raw[at..end]
        });
        format!(
            "last writes: {}; Ctrl+C read by the shell: {}; last output at {output} ms; exit: \
             {:?}; {panic:?}; screen:\n{}",
            writes.join(", "),
            self.interrupt_reads(),
            self.result["exit"],
            screen.join("\n")
        )
    }

    /// The harness times, in milliseconds from start, of the input writes of the step `label`.
    pub fn input_times(&self, label: &str) -> Vec<i64> {
        step_input_times(&self.inputs, self.record(label))
    }

    /// The arrival times of output chunks, in milliseconds from start.
    pub fn output_times(&self) -> Vec<i64> {
        self.chunks
            .iter()
            .map(|chunk| chunk["atMs"].integer())
            .collect()
    }

    /// The arrival time of the output chunk that completes the first occurrence of `text` in
    /// the output that arrives at or after `after` milliseconds.
    pub fn output_time_of(&self, text: &str, after: i64) -> Option<i64> {
        let first = self
            .chunks
            .iter()
            .find(|chunk| chunk["atMs"].integer() >= after)?;
        let start = first["offset"].integer() as usize;
        let found = self.raw[start..]
            .windows(text.len())
            .position(|window| window == text.as_bytes())?;
        let end = start + found + text.len();
        self.chunks
            .iter()
            .find(|chunk| {
                let offset = chunk["offset"].integer() as usize;
                offset < end && end <= offset + chunk["len"].integer() as usize
            })
            .map(|chunk| chunk["atMs"].integer())
    }

    /// The raw output the step `label` recorded.
    pub fn raw_of(&self, label: &str) -> &[u8] {
        let range = self.record(label)["rawRange"].array();
        let (start, end) = (range[0].integer(), range[1].integer());
        &self.raw[start as usize..end as usize]
    }

    /// The events of `kind` the harness parsed from the output, in order, each with the arrival
    /// time of the output chunk that carried it, in milliseconds from start.
    fn events(&self, kind: &str) -> Vec<(i64, &Json)> {
        self.records
            .iter()
            .flat_map(|record| record["events"].array())
            .filter(|event| event["kind"].str() == kind)
            .map(|event| {
                let offset = event["offset"].integer();
                let at = self
                    .chunks
                    .iter()
                    .take_while(|chunk| chunk["offset"].integer() <= offset)
                    .last()
                    .map_or(0, |chunk| chunk["atMs"].integer());
                (at, &event["detail"])
            })
            .collect()
    }

    /// DEC mouse mode changes in order, including resets of modes never enabled.
    pub fn mouse_modes(&self) -> Vec<String> {
        self.events("dec-mode")
            .into_iter()
            .filter_map(|(_, detail)| {
                let mode = detail["mode"].integer();
                let change = if detail["set"].bool() { 'h' } else { 'l' };
                matches!(mode, 1000 | 1002 | 1003 | 1005 | 1006 | 1015 | 1016)
                    .then(|| format!("{change}{mode}"))
            })
            .collect()
    }

    /// The terminal title changes (OSC 0 and 2), in order, with their arrival times.
    pub fn titles(&self) -> Vec<(i64, String)> {
        self.events("title")
            .into_iter()
            .map(|(at, title)| (at, title.str().to_owned()))
            .collect()
    }

    /// The payloads of the OSC strings numbered `number` (the text after `<number>;`), in order,
    /// with their arrival times. OSC 8 links are not among them.
    pub fn osc(&self, number: &str) -> Vec<(i64, String)> {
        self.events("osc")
            .into_iter()
            .filter(|(_, detail)| matches!(&detail["number"], Json::String(n) if n == number))
            .map(|(at, detail)| (at, detail["payload"].str().to_owned()))
            .collect()
    }

    /// The arrival times of the bells (BEL outside an OSC, DCS, APC or PM string), in order, in
    /// milliseconds from start.
    pub fn bells(&self) -> Vec<i64> {
        let raw = &self.raw;
        let mut offsets = Vec::new();
        let mut index = 0;
        while index < raw.len() {
            if raw[index] == 0x1b && matches!(raw.get(index + 1), Some(b']' | b'P' | b'_' | b'^')) {
                let mut end = index + 2;
                while end < raw.len()
                    && raw[end] != 0x07
                    && !(raw[end] == 0x1b && raw.get(end + 1) == Some(&b'\\'))
                {
                    end += 1;
                }
                index = end + if raw.get(end) == Some(&0x07) { 1 } else { 2 };
                continue;
            }
            if raw[index] == 0x07 {
                offsets.push(index as i64);
            }
            index += 1;
        }
        offsets
            .into_iter()
            .map(|offset| {
                self.chunks
                    .iter()
                    .take_while(|chunk| chunk["offset"].integer() <= offset)
                    .last()
                    .map_or(0, |chunk| chunk["atMs"].integer())
            })
            .collect()
    }

    /// The raw output from the first output chunk at or after the last input write of step
    /// `label` to the end of the capture.
    pub fn output_after(&self, label: &str) -> &[u8] {
        let written = *self.input_times(label).last().expect("an input write");
        let first = self
            .chunks
            .iter()
            .find(|chunk| chunk["atMs"].integer() >= written)
            .unwrap_or_else(|| panic!("no output after step {label}"));
        &self.raw[first["offset"].integer() as usize..]
    }

    /// How often `bytes` occur in the whole raw output, such as an escape sequence's
    /// introducer.
    pub fn raw_count(&self, bytes: &[u8]) -> usize {
        self.raw
            .windows(bytes.len())
            .filter(|window| *window == bytes)
            .count()
    }

    /// The harness time, in milliseconds from start, of the snapshot of step `label`.
    pub fn snapshot_time(&self, label: &str) -> i64 {
        self.record(label)["atMs"].integer()
    }

    /// When the output reached the harness that ended the wait of step `label`, a [`quick`] one,
    /// in milliseconds from start. Unlike [`Capture::snapshot_time`] it does not include the time
    /// a loaded machine takes until the harness looks at that output.
    pub fn drawn_time(&self, label: &str) -> i64 {
        let end = self.record(label)["rawRange"].array()[1].integer();
        self.chunks
            .iter()
            .rfind(|chunk| chunk["offset"].integer() < end)
            .unwrap_or_else(|| panic!("no output before step {label}"))["atMs"]
            .integer()
    }

    /// The screen after the step with this label settled.
    pub fn screen(&self, label: &str) -> &Json {
        &self.record(label)["screen"]
    }

    /// The rows the step with this label sent to the scrollback, without their trailing blanks.
    pub fn scrolled(&self, label: &str) -> Vec<String> {
        let rows = self.record(label)["newScrollback"].strings();
        rows.iter().map(|row| row.trim_end().to_owned()).collect()
    }

    /// Every recorded screen, in order, including the two taken after exit.
    pub fn screens(&self) -> impl Iterator<Item = &Json> {
        self.records.iter().map(|record| &record["screen"])
    }

    pub fn exit_code(&self) -> i64 {
        self.result["exit"]["code"].integer()
    }

    /// The main screen's scrollback and grid at the end, without trailing blank rows.
    pub fn transcript(&self) -> Vec<String> {
        let mut lines = self.result["mainTranscript"].strings();
        while lines.last().is_some_and(|line| line.trim_end().is_empty()) {
            lines.pop();
        }
        lines
    }
}

/// What a terminal of `columns` by `rows` shows after `bytes`, such as a command's piped output,
/// drawn by the capture tool's screen model as a step records a screen. `folder` takes the file
/// the tool reads.
pub fn rendered(bytes: &[u8], (columns, rows): (usize, usize), folder: &Path) -> Json {
    static RENDERS: AtomicUsize = AtomicUsize::new(0);
    let file = folder.join(format!(
        "render-{}.vt",
        RENDERS.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(&file, bytes).unwrap();
    let output = Command::new(conpty_capture())
        .arg("--render")
        .arg(&file)
        .args([columns.to_string(), rows.to_string()])
        .output()
        .expect("run conpty-capture");
    assert!(output.status.success(), "conpty-capture failed: {output:?}");
    Json::parse(&String::from_utf8(output.stdout).unwrap())
}

/// The text of a screen row, without trailing spaces.
pub fn row(screen: &Json, index: usize) -> String {
    screen["rows"][index].str().trim_end_matches(' ').to_owned()
}

/// Compares the listed rows and requires every other row to be blank.
pub fn assert_screen(screen: &Json, expected: &[(usize, String)], context: &str) {
    let rows = screen["rows"].array().len();
    for index in 0..rows {
        let want = expected
            .iter()
            .find(|(row, _)| *row == index)
            .map_or("", |(_, text)| text.trim_end_matches(' '));
        assert_eq!(row(screen, index), want, "{context}: row {index}");
    }
}

/// Blanks row 35 only when it is exactly `notice` right-aligned so that it ends at column
/// `columns - 2` (the `{padTo118}` form of the recordings at 120 columns), leaving every other
/// row and any other row 35 unchanged. A test whose screen was read inside the notice's ten
/// seconds uses it when the recording's row 35 is left out or marked timed.
pub fn without_effort_notice(screen: &Json, notice: &str) -> Json {
    let mut screen = screen.clone();
    let columns = screen["size"]["columns"].integer() as usize;
    let expected = ending_at(notice, columns - 2);
    let Json::Object(members) = &mut screen else {
        return screen;
    };
    let Some((_, Json::Array(rows))) = members.iter_mut().find(|(name, _)| name == "rows") else {
        return screen;
    };
    let Some(Json::String(text)) = rows.get_mut(35) else {
        return screen;
    };
    if text.trim_end_matches(' ') == expected {
        *text = String::new();
    }
    screen
}

/// Compares the listed rows only.
pub fn assert_rows(screen: &Json, expected: &[(usize, String)], context: &str) {
    for (index, text) in expected {
        assert_eq!(
            row(screen, *index),
            text.trim_end_matches(' '),
            "{context}: row {index}"
        );
    }
}

/// The two esc-key-pairs fixtures share the text of esc-in-pickers. The Provider's
/// catalogue and effort levels determine the intervening rows and the picker's height.
pub fn assert_meta_p_picker(screen: &Json, rule: &str, context: &str) {
    let fixture = super::fixture("terminal/esc-in-pickers-120x40.json");
    let expected = &fixture["expected"]["model"]["picker"]["rows"];
    let rows = screen["rows"].strings();
    let title = rows
        .iter()
        .position(|line| line.trim_end() == expected["27"].str())
        .unwrap_or_else(|| panic!("{context}: missing Select model"));
    assert_eq!(row(screen, title + 1), expected["28"].str(), "{context}");
    assert!(
        rows[title + 2..]
            .iter()
            .any(|line| line.trim_end() == expected["39"].str()),
        "{context}: missing picker controls"
    );
    assert!(
        rows.iter().all(|line| !line.contains("esc again to clear")),
        "{context}: unexpected clear hint"
    );
    assert_eq!(row(screen, title - 1), rule, "{context}: picker rule");
}

/// A fixture's `{"row": "text"}` object as row indices and texts, with the product identity
/// substituted.
pub fn fixture_rows(rows: &Json, columns: usize, workspace: &str) -> Vec<(usize, String)> {
    let Json::Object(members) = rows else {
        panic!("rows is not an object: {rows:?}")
    };
    members
        .iter()
        .map(|(row, text)| {
            (
                row.parse().unwrap(),
                substitute(text.str(), columns, workspace),
            )
        })
        .collect()
}

/// Replaces the comparator's identity placeholders with Ryuzi's (ADR 0001), the full-width
/// rule and the workspace path.
pub fn substitute(text: &str, columns: usize, workspace: &str) -> String {
    text.replace("{productName}", PRODUCT)
        .replace("{assistantName}", PRODUCT)
        .replace("{command}", COMMAND)
        .replace("{version}", VERSION)
        .replace("{ruleFullWidth}", &"─".repeat(columns))
        .replace("{workspace}", workspace)
}

/// A composer header row (1 to 3) with Ryuzi's logo in place of `{logo}`.
pub fn header_row(row: usize, text: &str, columns: usize, workspace: &str) -> String {
    substitute(text, columns, workspace).replace("{logo}", LOGO[row - 1])
}

/// The modes the shell keeps set while it runs, on top of the console host's own.
pub fn assert_shell_modes(screen: &Json, alternate: bool, context: &str) {
    let modes = &screen["modes"];
    assert_eq!(modes["alternateScreen"].bool(), alternate, "{context}");
    assert!(modes["bracketedPaste"].bool(), "{context}: bracketed paste");
    assert!(modes["focusReporting"].bool(), "{context}: focus reporting");
    assert_eq!(modes["kittyKeyboardStack"], Json::parse("[5]"), "{context}");
    assert_eq!(modes["modifyOtherKeys"], Json::parse("[4, 2]"), "{context}");
    assert_eq!(
        modes["otherDecModes"]["2031"],
        Json::Bool(true),
        "{context}"
    );
    let mouse = if alternate {
        "[1000, 1002, 1003, 1006]"
    } else {
        "[]"
    };
    assert_eq!(modes["mouse"], Json::parse(mouse), "{context}: mouse");
    assert!(!modes["cursorVisible"].bool(), "{context}: cursor shown");
}

/// The modes after a clean exit, as fixtures/terminal/first-run-120x40.json and
/// trust-decline.json record them: everything the shell set is reset except focus reporting,
/// the cursor is shown and the title is cleared.
pub fn assert_restored(screen: &Json, context: &str) {
    let modes = &screen["modes"];
    assert_eq!(screen["buffer"].str(), "main", "{context}");
    assert!(!modes["alternateScreen"].bool(), "{context}");
    assert!(
        !modes["bracketedPaste"].bool(),
        "{context}: bracketed paste"
    );
    assert!(modes["focusReporting"].bool(), "{context}: focus reporting");
    assert_eq!(modes["kittyKeyboardStack"], Json::parse("[]"), "{context}");
    assert_eq!(modes["modifyOtherKeys"], Json::parse("[4]"), "{context}");
    assert_eq!(
        modes["otherDecModes"]["2031"],
        Json::Bool(false),
        "{context}"
    );
    assert_eq!(modes["mouse"], Json::parse("[]"), "{context}: mouse");
    assert!(modes["cursorVisible"].bool(), "{context}: cursor hidden");
    assert!(
        screen["cursor"]["visible"].bool(),
        "{context}: cursor hidden"
    );
    assert_eq!(screen["title"].str(), "", "{context}: title");
}

/// The composer header from row `first`: the logo with Ryuzi's name and version, the logo alone
/// (its model and billing labels wait for M2, ADR 0018), and the logo with the workspace, cut so
/// that the row is at most `columns - 4` cells wide, with a final '…' when cut.
pub fn composer_header(first: usize, columns: usize, workspace: &str) -> Vec<(usize, String)> {
    let room = columns - 4 - LOGO[2].chars().count() - 1;
    let shown = match workspace.chars().count() <= room {
        true => workspace.to_owned(),
        false => {
            let kept: String = workspace.chars().take(room - 1).collect();
            format!("{kept}…")
        }
    };
    vec![
        (first, format!("{} {PRODUCT} v{VERSION}", LOGO[0])),
        (first + 1, LOGO[1].trim_end().to_owned()),
        (first + 2, format!("{} {shown}", LOGO[2])),
    ]
}

/// The cells drawn in inverse video, as (row, column) of each run's first cell.
pub fn inverse_cells(screen: &Json) -> Vec<(usize, usize)> {
    screen["styles"]
        .array()
        .iter()
        .filter(|run| run[3].str().split(',').any(|attr| attr == "inverse"))
        .map(|run| (run[0].integer() as usize, run[1].integer() as usize))
        .collect()
}

/// The runs of cells drawn in inverse video, as (row, first column, column after the last).
pub fn inverse_runs(screen: &Json) -> Vec<(usize, usize, usize)> {
    screen["styles"]
        .array()
        .iter()
        .filter(|run| run[3].str().split(',').any(|attr| attr == "inverse"))
        .map(|run| {
            (
                run[0].integer() as usize,
                run[1].integer() as usize,
                run[2].integer() as usize,
            )
        })
        .collect()
}

/// The screen's two-cell entries as their row, first column and text, in screen order.
pub fn wide_cells(screen: &Json) -> Vec<(usize, usize, String)> {
    screen["wideCells"]
        .array()
        .iter()
        .map(|cell| {
            (
                cell[0].integer() as usize,
                cell[1].integer() as usize,
                cell[2].str().to_owned(),
            )
        })
        .collect()
}

/// The attributes of each cell of `row`, as the harness's `styles` give them ("" for none), from
/// column 0 to the screen's width. A blank cell keeps only its background and inverse video,
/// which are all that show on it.
pub fn cell_styles(screen: &Json, row: usize) -> Vec<String> {
    let text: Vec<char> = screen["rows"][row].str().chars().collect();
    let columns = screen["size"]["columns"].integer() as usize;
    let mut cells = vec![String::new(); columns];
    for run in screen["styles"].array() {
        if run[0].integer() as usize != row {
            continue;
        }
        for cell in &mut cells[run[1].integer() as usize..run[2].integer() as usize] {
            *cell = run[3].str().to_owned();
        }
    }
    for (column, cell) in cells.iter_mut().enumerate() {
        if matches!(text.get(column), None | Some(' ' | '\u{a0}')) {
            let shown: Vec<&str> = cell
                .split(',')
                .filter(|attr| attr.starts_with("bg=") || *attr == "inverse")
                .collect();
            *cell = shown.join(",");
        }
    }
    cells
}

/// Requires the screen's only inverse cell, the composer's drawn cursor, at `row`, `column`.
pub fn assert_drawn_cursor(screen: &Json, row: usize, column: usize, context: &str) {
    assert_eq!(
        inverse_cells(screen),
        [(row, column)],
        "{context}: drawn cursor"
    );
}

/// `text` right-aligned so that it ends at cell `end` (exclusive), as the composer's indicator
/// row and the classic footer's right part are.
pub fn ending_at(text: &str, end: usize) -> String {
    let width: usize = text.chars().map(cell_width).sum();
    format!("{}{text}", " ".repeat(end - width))
}

/// The cells a character takes in the screen model: two for the wide characters these tests
/// type, one otherwise.
pub fn cell_width(c: char) -> usize {
    match c {
        '\u{1100}'..='\u{115f}'
        | '\u{2e80}'..='\u{a4cf}'
        | '\u{ac00}'..='\u{d7a3}'
        | '\u{f900}'..='\u{faff}'
        | '\u{fe30}'..='\u{fe4f}'
        | '\u{ff00}'..='\u{ff60}'
        | '\u{ffe0}'..='\u{ffe6}'
        | '\u{1f300}'..='\u{1faff}'
        | '\u{2728}' => 2,
        _ => 1,
    }
}

/// The entries of a directory tree, relative to it, with forward slashes, sorted.
pub fn tree(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            out.push(forward(path.strip_prefix(base).unwrap()));
            if path.is_dir() {
                walk(base, &path, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// A path with forward slashes, as the global state file keys workspaces.
pub fn forward(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// The folder of the program of `tools/clipboard-stand-in`, `powershell.exe`, built once per test
/// process ([`tools::build`]): first on a launch's PATH, it answers the image paste key's clipboard
/// commands as `CLIPBOARD_STAND_IN` says (its README.md).
pub fn clipboard_stand_in() -> &'static Path {
    static TOOL: OnceLock<PathBuf> = OnceLock::new();
    TOOL.get_or_init(|| {
        let program = tools::build("clipboard-stand-in", "powershell");
        program.parent().unwrap().to_owned()
    })
}

/// `tools/conpty-capture`, built once per test process ([`tools::build`]).
pub fn conpty_capture() -> &'static Path {
    static TOOL: OnceLock<PathBuf> = OnceLock::new();
    TOOL.get_or_init(|| tools::build("conpty-capture", "conpty-capture"))
}
