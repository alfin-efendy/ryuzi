//! Editing a draft in the composer on a Windows pseudo console, driven through
//! `tools/conpty-capture` and checked against the terminal fixtures after Ryuzi's identity
//! substitutions (seams S2 and S4): editing in the fullscreen and the classic renderer at 120x40
//! and 80x24, resizing with a draft, the lone-Esc hold with its Esc-key pairs, and the keys of
//! the kitty keyboard encoding and modifyOtherKeys with AltGr text (key-decoding-120x40.json).
//!
//! Default-mode footers follow authorization/mode-cycle-no-auto-120x40.json and
//! authorization/turn-keys-120x40.json. The timed agents suffix is omitted (ADR 0025).
//! Enter submits a draft that is not a command; the probe's profile selects no Model, so the
//! prompt is echoed with the no-model row and nothing is sent (ADR 0010 part 2).
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;

use common::json::Json;
use common::mock::MockProvider;
use common::shell::{
    acting, again, assert_drawn_cursor, assert_restored, assert_rows, assert_screen,
    assert_shell_modes, composer_header, drawn_rows, ending_at, exit_after_first_ctrl_c,
    inverse_cells, inverse_runs, keys, keys_apart, paste, quick, raw, resize, row, sleep,
    substitute, text, tree, wait_exit, wait_for, wait_for_inverse, wait_for_not_inverse,
    wait_for_rows, wait_for_within, wait_gone, Capture, Probe, Step, PRODUCT, TEMPORARY, VERSION,
};
use common::shell::{DEFAULT_FOOTER, DRAFT_FOOTER};

const EDITOR_HINT: &str = "ctrl+g to edit in Notepad";
const ESC_HINT: &str = "esc again to clear";
const CTRL_C_HINT: &str = "  Press Ctrl-C again to exit";
const PASTE_HINT: &str = "  paste again to expand";
/// The result row of a prompt submitted with no Active Model.
const NO_MODEL: &str = "  ⎿ \u{a0}No model selected · Run /model to choose one";
/// The classic settings file, as /tui classic leaves it.
const CLASSIC: &str = "{\n  \"theme\": \"auto\",\n  \"tui\": \"default\"\n}\n";

/// The wait for the program's first frame. A busy machine starts it up to a minute late.
fn composer() -> Step {
    wait_for_within("composer", &format!("{PRODUCT} v{VERSION}"), 60_000)
}

/// A recorded draft row as the screen draws it: the prompt marker, `❯` or `>` where the terminal
/// has no Unicode marker such as WT_SESSION, is followed by a no-break space, also when the draft
/// is empty. A recording writes that space as a space or as the no-break space, or not at all.
fn drawn_prompt_row(text: &str) -> String {
    for prompt in ['❯', '>'] {
        if let Some(rest) = text.strip_prefix(prompt) {
            if rest.is_empty() || rest.starts_with([' ', '\u{a0}']) {
                let rest = rest.strip_prefix([' ', '\u{a0}']).unwrap_or(rest);
                return format!("{prompt}\u{a0}{rest}");
            }
        }
    }
    text.to_owned()
}

/// `step` and the waits its snapshot needs, so that the snapshot shows what the step drew and not
/// the screen before it: the wait for each run of `rows` (screen row, text as the screen draws
/// it) on a screen `height` rows tall that shows some text, then for the drawn cursor cell. A busy
/// machine draws a key up to half a second after it was written, longer than the quiet wait after
/// a step. A step with nothing to wait for keeps its quiet wait, and a key that changes nothing
/// these waits read is snapshot on a quiet screen too: the shell draws nothing to wait for.
fn drawn_after(
    step: Step,
    rows: &[(usize, String)],
    cursor: Option<(usize, usize)>,
    height: usize,
) -> Vec<Step> {
    let mut sorted = rows.to_vec();
    sorted.sort_by_key(|(at, _)| *at);
    let mut runs: Vec<Vec<(usize, String)>> = Vec::new();
    for row in sorted {
        match runs.last_mut() {
            Some(run) if run.last().is_some_and(|(at, _)| at + 1 == row.0) => run.push(row),
            _ => runs.push(vec![row]),
        }
    }
    runs.retain(|run| run.iter().any(|(_, text)| !text.trim().is_empty()));
    let waits = runs.len() + usize::from(cursor.is_some());
    if waits == 0 {
        return vec![step];
    }
    // The snapshot is taken at the last wait, which carries the label the comparisons read.
    let label = step.label();
    let named = |at: usize| match at + 1 == waits {
        true => label.clone(),
        false => format!("{label} drawn {at}"),
    };
    let mut steps = vec![acting(step)];
    for (at, run) in runs.iter().enumerate() {
        steps.push(wait_for_rows(&named(at), run, height));
    }
    if let Some((row, column)) = cursor {
        steps.push(wait_for_inverse(&named(runs.len()), row, column));
    }
    steps
}

#[test]
fn a_prompt_row_is_drawn_with_a_no_break_space_after_the_marker() {
    assert_eq!(drawn_prompt_row("❯"), "❯\u{a0}");
    assert_eq!(drawn_prompt_row("❯ draft"), "❯\u{a0}draft");
    assert_eq!(drawn_prompt_row("❯\u{a0}draft"), "❯\u{a0}draft");
    assert_eq!(drawn_prompt_row(">\u{a0}draft"), ">\u{a0}draft");
    assert_eq!(drawn_prompt_row("  second row"), "  second row");
    assert_eq!(drawn_prompt_row(""), "");
}

#[test]
fn a_step_waits_for_each_run_of_rows_and_its_snapshot_follows_the_last_wait() {
    let rows = [
        (34, "  hint".to_owned()),
        (36, "❯\u{a0}draft".to_owned()),
        (37, String::new()),
        (38, "───".to_owned()),
        (39, String::new()),
    ];
    let steps = drawn_after(text("typed", "draft"), &rows, Some((37, 2)), 40);
    let labels: Vec<String> = steps.iter().map(Step::label).collect();
    assert_eq!(
        labels,
        ["typed input", "typed drawn 0", "typed drawn 1", "typed"]
    );
}

#[test]
fn a_step_that_draws_nothing_keeps_its_quiet_wait() {
    let blank = [(37, String::new()), (38, "  ".to_owned())];
    let steps = drawn_after(keys("noop", &["Left"]), &blank, None, 40);
    let labels: Vec<String> = steps.iter().map(Step::label).collect();
    assert_eq!(labels, ["noop"]);
}

/// fixtures/terminal/composer-draft-keys-120x40.json, cx-editor.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn composer_ctrl_g_edits_the_draft() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let stub = probe.home.join("edstub.cmd");
    fs::write(
        &stub,
        "@echo off\r\n>\"%~dp0edit.log\" echo %*\r\n>>\"%~1\" echo  EDITED_PI\r\nexit /b 0\r\n",
    )
    .unwrap();
    // The editor runs as a process of its own, so its text comes back a little after the key: each
    // snapshot waits for the draft row and the cursor it compares.
    let mut steps = vec![composer()];
    let before = [(37, "❯\u{a0}to edit".to_owned())];
    steps.extend(drawn_after(
        text("before", "to edit"),
        &before,
        Some((37, 9)),
        40,
    ));
    let after = [(37, "❯\u{a0}to edit EDITED_PI".to_owned())];
    steps.extend(drawn_after(
        keys("after", &["Ctrl+G"]),
        &after,
        Some((37, 19)),
        40,
    ));
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let cap = probe.launch_with(
        &["--model", "claude-opus-5-5"],
        &ws,
        (120, 40),
        &steps,
        &[("VISUAL", stub.display().to_string())],
    );
    let screen = cap.screen("after");
    assert_eq!(
        row(screen, 37).replace('\u{a0}', " "),
        "❯ to edit EDITED_PI"
    );
    assert_drawn_cursor(screen, 37, 19, "cx-editor");
    assert_drawn_cursor(cap.screen("before"), 37, 9, "before Ctrl+G");
    // The editor gets no focus reports, and the composer asks for them again, as the comparator's
    // `modes.resume` does.
    let written = String::from_utf8_lossy(cap.output_after("after input"));
    assert!(written.contains("\x1b[?1004h"), "{written:?}");
    assert_rows(
        screen,
        &[(36, rule(120)), (38, rule(120)), (39, DRAFT_FOOTER.into())],
        "cx-editor",
    );
    let log = fs::read_to_string(probe.home.join("edit.log")).unwrap();
    let dir = probe.temp.join("ryuzi");
    let file = std::path::Path::new(log.trim().trim_matches('"'));
    assert_eq!(file.parent(), Some(dir.as_path()));
    let name = file.file_name().unwrap().to_str().unwrap();
    assert!(name.starts_with("ryuzi-prompt-") && name.ends_with(".md"));
    assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    assert!(!probe.profile.join("history.jsonl").exists());
    assert_eq!(cap.exit_code(), 0);
}

fn rule(columns: usize) -> String {
    "─".repeat(columns)
}

/// The paste of the fixtures' step 'pasted line one ABCDEFGHIJ×14 …': three lines, two breaks.
fn three_lines() -> String {
    format!(
        "pasted line one {}\npasted line two with 漢字 and 👍\npasted line three",
        "ABCDEFGHIJ".repeat(14)
    )
}

/// The paste of the fixtures' step 'block line 1 漢字 … block line 5 漢字': five lines.
fn five_lines() -> String {
    (1..=5)
        .map(|n| format!("block line {n} 漢字"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A fixture row with its '{N x}' runs written out.
fn expand(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        let Some(end) = rest[start..].find(" x}") else {
            break;
        };
        let count: usize = rest[start + 1..start + end].parse().unwrap();
        out.push_str(&rest[..start]);
        out.push_str(&"x".repeat(count));
        rest = &rest[start + end + 3..];
    }
    out.push_str(rest);
    out
}

/// One editing step of a fixture: what to send, and the draft rows and drawn cursor (draft row,
/// column) it expects, when the fixture states them.
struct Edit {
    label: String,
    step: Step,
    draft: Vec<String>,
    cursor: (usize, usize),
}

/// The editing steps up to the five-line paste (fixture steps `first..first + 13`), with their
/// expected drafts carried forward. `top` is the screen row of draft row 0 when the fixture gives
/// absolute cursor rows (classic), and `None` when it gives draft rows (fullscreen).
fn editing_steps(fixture: &Json, first: usize, top: Option<usize>) -> Vec<Edit> {
    let mut draft = vec!["❯\u{a0}".to_string()];
    let mut cursor = (0, 2);
    let mut edits = Vec::new();
    for (index, step) in fixture["steps"].array()[first..first + 13]
        .iter()
        .enumerate()
    {
        let label = format!("s{index}");
        let input = &step["input"];
        let send = if let Some(typed) = input.get("text") {
            text(&label, typed.str())
        } else if let Some(names) = input.get("keys") {
            let names = names.strings();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            keys(&label, &names)
        } else {
            let described = input["paste"].str();
            match described.starts_with("pasted line one") {
                true => paste(&label, &three_lines()),
                false => paste(&label, &five_lines()),
            }
        };
        if let Some(drawn) = step.get("drawnCursor") {
            let row = match top {
                Some(top) => drawn["row"].integer() as usize - top,
                None => drawn["draftRow"].integer() as usize,
            };
            cursor = (row, drawn["column"].integer() as usize);
        }
        if let Some(rows) = step.get("draftRows") {
            let rows: Vec<String> = rows.strings().iter().map(|row| expand(row)).collect();
            draft = match rows[0] == "…" {
                true => {
                    let mut kept = draft[..cursor.0].to_vec();
                    kept.extend(rows[1..].iter().cloned());
                    kept
                }
                false => rows,
            };
        }
        edits.push(Edit {
            label,
            step: send,
            draft: draft.clone(),
            cursor,
        });
    }
    edits
}

/// The steps of `edits` for a screen `height` rows tall, each followed by the waits for the draft
/// rows and the drawn cursor it expects ([`drawn_after`]), the draft's first row at the screen row
/// `top` gives. Each step is labelled `<label> input`, and the snapshot under its own label.
fn edits_drawn(edits: &[Edit], height: usize, top: impl Fn(&Edit) -> usize) -> Vec<Step> {
    let mut steps = Vec::new();
    for edit in edits {
        let first = top(edit);
        let rows: Vec<(usize, String)> = (first..).zip(edit.draft.iter().cloned()).collect();
        let cursor = (first + edit.cursor.0, edit.cursor.1);
        steps.extend(drawn_after(edit.step.clone(), &rows, Some(cursor), height));
    }
    steps
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn composer_editing_submits_the_paste_to_the_main_model() {
    let fixture = common::fixture("terminal/composer-editing-120x40.json");
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start(&probe.dir("mock"), "ok");
    let mut steps = vec![composer()];
    steps.extend(
        editing_steps(&fixture, 0, None)
            .into_iter()
            .map(|edit| edit.step),
    );
    steps.extend([keys("submit", &["Enter"]), wait_for("reply", "● ok")]);
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".into()),
        ],
    );
    let bodies: Vec<_> = mock
        .log()
        .iter()
        .filter(|item| item["type"].str() == "request")
        .map(|item| Json::parse(item["bodyUtf8"].str()))
        .collect();
    assert_eq!(bodies.len(), 2);
    assert_eq!(bodies[0]["model"].str(), "claude-haiku-5-5");
    assert_eq!(bodies[1]["model"].str(), "claude-opus-5-5");
    let main = bodies[1]["messages"][0]["content"][1]["text"].str();
    let id = main
        .split_once("<pasted_content id=\"")
        .unwrap()
        .1
        .split('"')
        .next()
        .unwrap();
    assert_eq!(id.len(), 4);
    assert!(id
        .bytes()
        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
    let expected = format!(
        "漢字テスト 👍 one\ntwo\nthr{}\n\n<pasted_content id=\"{id}\">\n{}\n</pasted_content id=\"{id}\">\n\nee ✨",
        three_lines(), five_lines()
    );
    assert_eq!(main, expected);
    assert!(bodies[0]["messages"][0]["content"][0]["text"]
        .str()
        .contains(main));
    let screen = capture.screen("reply");
    let transcript = fixture["steps"][13]["transcript"].strings();
    let first = (0..40).find(|&i| row(screen, i) == transcript[0]).unwrap();
    for (n, expected) in transcript[..14].iter().enumerate() {
        assert_eq!(&row(screen, first + n), expected);
    }
}

/// The fullscreen composer's rows: the header from row 1, the draft ending at row `rows - 3`
/// under its rule, the indicator row above the rule, the bottom rule and the footer.
fn fullscreen_rows(
    size: (usize, usize),
    workspace: &str,
    draft: &[String],
    indicator: Option<&str>,
    footer: &str,
) -> Vec<(usize, String)> {
    let (columns, rows) = size;
    let mut expected = composer_header(1, columns, workspace);
    let first = rows - 2 - draft.len();
    expected.extend(
        draft
            .iter()
            .enumerate()
            .map(|(i, text)| (first + i, text.clone())),
    );
    expected.push((first - 1, rule(columns)));
    if let Some(indicator) = indicator {
        expected.push((first - 2, ending_at(indicator, columns - 2)));
    }
    expected.push((rows - 2, rule(columns)));
    expected.push((rows - 1, footer.to_string()));
    expected
}

/// The classic frame from row `top`: the header, two blank rows, a rule, the draft, a rule and
/// the footer, whose right part ends at cell `columns - 2`.
fn classic_rows(
    columns: usize,
    top: usize,
    workspace: &str,
    draft: &[String],
    left: &str,
    right: Option<&str>,
) -> Vec<(usize, String)> {
    let mut expected = composer_header(top, columns, workspace);
    let first = top + 6;
    expected.push((first - 1, rule(columns)));
    expected.extend(
        draft
            .iter()
            .enumerate()
            .map(|(i, text)| (first + i, text.clone())),
    );
    let bottom = first + draft.len();
    expected.push((bottom, rule(columns)));
    let footer = match right {
        Some(right) => {
            let right = ending_at(right, columns - 2);
            format!("{left}{}", &right[left.chars().count()..])
        }
        None => left.to_string(),
    };
    expected.push((bottom + 1, footer));
    expected
}

/// Whether a hint shown from `since` for `period` ms is expected at `at`: `Some(true)` well
/// inside, `Some(false)` well after, `None` near the end. Near means within the fixtures' 0.3 s
/// before it, or within 1 s after it. The program starts the period when it handles the key,
/// and a busy machine handles a key up to half a second after the input was written.
fn timed(since: i64, period: i64, at: i64) -> Option<bool> {
    let elapsed = at - since;
    match elapsed {
        e if e < period - 300 => Some(true),
        e if e > period + 1000 => Some(false),
        _ => None,
    }
}

/// Whether the editor hint of the Ctrl+J written at `key` is expected at `at`. The program
/// starts the hint's 5 s period when it handles the key, between the write and the first draw of
/// the hint, and a busy machine handles a key seconds after the write: the hint is there until
/// the period from the write is nearly over, and gone only once the period from its first draw is
/// over. Between the two the screen may show either.
fn hint_expected(capture: &Capture, key: i64, at: i64) -> Option<bool> {
    let drawn = capture.output_time_of("Notepad", key).unwrap_or(key);
    match (timed(key, 5000, at), timed(drawn, 5000, at)) {
        (Some(true), _) => Some(true),
        (_, Some(false)) => Some(false),
        _ => None,
    }
}

/// A launch's profile and temporary directory after it exits: the seed with
/// hasUsedBackslashReturn, the prompt history of the `submitted` prompts, and nothing else
/// (ADR 0015, ADR 0019).
fn assert_profile_after_editing(probe: &Probe, settings: bool, submitted: &[&str], context: &str) {
    let mut expected = vec![".ryuzi.json".to_string()];
    if !submitted.is_empty() {
        expected.push("history.jsonl".into());
    }
    if settings {
        expected.push("settings.json".into());
    }
    assert_eq!(tree(&probe.profile), expected, "{context}: profile");
    let history: Vec<String> = probe
        .history()
        .iter()
        .map(|record| record["display"].str().to_owned())
        .collect();
    assert_eq!(history, submitted, "{context}: prompt history");
    assert_eq!(
        probe.global_state()["hasUsedBackslashReturn"],
        Json::Bool(true),
        "{context}: backslash return"
    );
    assert_eq!(
        tree(&probe.temp),
        TEMPORARY,
        "{context}: temporary directory"
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn composer_editing_in_the_fullscreen_renderer() {
    for (name, size) in [
        ("terminal/composer-editing-120x40.json", (120, 40)),
        ("terminal/composer-editing-80x24.json", (80, 24)),
    ] {
        let fixture = common::fixture(name);
        let context = format!("fullscreen at {}x{}", size.0, size.1);
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        let shown = workspace.to_string_lossy().into_owned();

        let edits = editing_steps(&fixture, 0, None);
        let mut steps = vec![composer()];
        steps.extend(edits_drawn(&edits, size.1, |edit| {
            size.1 - 2 - edit.draft.len()
        }));
        steps.extend([
            // The paste hint lasts PASTE_HINT, 8 s from the paste
            // (apps/cli/src/adapters/input/tui/composer/types.rs). The snapshot comes 300 ms
            // after that at the earliest, time for the frame that ends it.
            sleep("paste-hint-over", 8300),
            quick(keys("clear-paste", &["Ctrl+C"])),
            wait_for("clear-1", CTRL_C_HINT),
            wait_gone("window-1", CTRL_C_HINT),
            text("shift", "shift"),
            quick(keys("shift-enter", &["Shift+Enter"])),
            wait_for("submitted", NO_MODEL),
            quick(keys("clear-2", &["Ctrl+C"])),
            wait_for("armed", CTRL_C_HINT),
            wait_gone("window-2", CTRL_C_HINT),
            text("kitty", "kitty"),
            quick(raw("kitty-enter", "\x1b[13;2u")),
            wait_for("kitty-newline", EDITOR_HINT),
            quick(keys("interrupt", &["Ctrl+C"])),
            wait_for("ctrl-c-1", CTRL_C_HINT),
        ]);
        steps.extend(exit_after_first_ctrl_c("interrupt"));
        let capture = probe.launch(&workspace, size, &steps);

        let first = capture.screen("composer");
        assert_eq!(first["buffer"].str(), "alternate", "{context}");
        assert_shell_modes(first, true, &context);
        assert_screen(
            first,
            &fullscreen_rows(size, &shown, &["❯\u{a0}".into()], None, DEFAULT_FOOTER),
            &context,
        );
        assert_drawn_cursor(first, size.1 - 3, 2, &context);

        let ctrl_j = capture.input_times("s1 input")[0];
        let block = capture.input_times("s12 input")[0];
        for edit in &edits {
            let screen = capture.screen(&edit.label);
            let at = capture.snapshot_time(&edit.label);
            let step = format!("{context}, {}", edit.label);
            let multiline = edit.draft.len() > 1;
            let indicator = match multiline {
                true => hint_expected(&capture, ctrl_j, at),
                false => Some(false),
            };
            let footer = match edit.label.as_str() {
                "s12" => PASTE_HINT,
                _ => DRAFT_FOOTER,
            };
            let expected = |hint: bool| {
                fullscreen_rows(
                    size,
                    &shown,
                    &edit.draft,
                    hint.then_some(EDITOR_HINT),
                    footer,
                )
            };
            match indicator {
                Some(hint) => assert_screen(screen, &expected(hint), &step),
                None => {
                    let rows = expected(false);
                    let without: Vec<_> = rows
                        .iter()
                        .filter(|(row, _)| *row != size.1 - 4 - edit.draft.len())
                        .cloned()
                        .collect();
                    assert_rows(screen, &without, &step);
                }
            }
            let draft_top = size.1 - 2 - edit.draft.len();
            assert_drawn_cursor(screen, draft_top + edit.cursor.0, edit.cursor.1, &step);
        }

        // The paste hint ends 8.0 s after the paste.
        let last = &edits.last().unwrap();
        let over = capture.screen("paste-hint-over");
        assert!(capture.snapshot_time("paste-hint-over") - block > 8300);
        assert_screen(
            over,
            &fullscreen_rows(size, &shown, &last.draft, None, DRAFT_FOOTER),
            &format!("{context}: after the paste hint"),
        );

        // Ctrl+C clears the draft and arms exit; the hint goes after its window.
        let empty = vec!["❯\u{a0}".to_string()];
        assert_screen(
            capture.screen("clear-1"),
            &fullscreen_rows(size, &shown, &empty, None, CTRL_C_HINT),
            &format!("{context}: Ctrl+C clears"),
        );
        assert_screen(
            capture.screen("window-1"),
            &fullscreen_rows(size, &shown, &empty, None, DEFAULT_FOOTER),
            &format!("{context}: hint window over"),
        );

        // Shift+Enter as a win32 record reaches the shell as a plain Enter, which inserts no newline
        // and submits the draft, as on the comparator; with no Active Model nothing is sent.
        let submitted = |mut rows: Vec<(usize, String)>| {
            rows.extend([(6, "❯ shift".to_string()), (7, NO_MODEL.to_string())]);
            rows
        };
        assert_screen(
            capture.screen("submitted"),
            &submitted(fullscreen_rows(size, &shown, &empty, None, DEFAULT_FOOTER)),
            &format!("{context}: Shift+Enter"),
        );
        assert_drawn_cursor(capture.screen("submitted"), size.1 - 3, 2, &context);

        // CSI 13;2u inserts a newline, which shows the editor hint again.
        let kitty = vec!["❯\u{a0}kitty".to_string(), String::new()];
        assert_screen(
            capture.screen("kitty-newline"),
            &submitted(fullscreen_rows(
                size,
                &shown,
                &kitty,
                Some(EDITOR_HINT),
                DRAFT_FOOTER,
            )),
            &format!("{context}: CSI 13;2u"),
        );
        assert_drawn_cursor(capture.screen("kitty-newline"), size.1 - 3, 2, &context);

        // Ctrl+C clears the draft, ends the editor hint at once and arms exit.
        assert_screen(
            capture.screen("ctrl-c-1"),
            &submitted(fullscreen_rows(size, &shown, &empty, None, CTRL_C_HINT)),
            &format!("{context}: Ctrl+C on the two-line draft"),
        );

        assert_eq!(capture.exit_code(), 0, "{context}");
        let after = capture.screen("exit");
        assert_restored(after, &context);
        assert!(capture.transcript().is_empty(), "{context}: main screen");
        assert_eq!(after["cursor"]["row"].integer(), 0, "{context}");
        assert_eq!(after["cursor"]["col"].integer(), 0, "{context}");
        assert_profile_after_editing(&probe, false, &["shift"], &context);
        probe.assert_no_provider_request();
    }
}

/// The fixture's timed effects at 120x40: the editor hint, the paste hint and the Ctrl-C hint each
/// follow their key and go again by themselves, not before the 5.0 s, 8.0 s and 0.8 s recorded for
/// them. That none stays longer is proved on a clock the test moves (composer.rs,
/// `the_timed_hints_end_after_their_recorded_periods`): here a loaded machine draws late.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn composer_hints_last_their_periods() {
    let size = (120, 40);
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    // The key's hint, the screen at the moment it is gone, and the settled one after it.
    let timed = |key: Step, hint: &str, footer: &str| {
        let label = key.label();
        [
            quick(key),
            quick(wait_for(&format!("{label} hint"), hint)),
            quick(wait_gone(&format!("{label} gone"), hint)),
            wait_for(&format!("{label} after"), footer),
        ]
    };
    let mut steps = vec![composer(), text("a", "a")];
    steps.extend(timed(
        keys("ctrl-j", &["Ctrl+J"]),
        EDITOR_HINT,
        DRAFT_FOOTER,
    ));
    steps.extend(timed(
        paste("block", &five_lines()),
        PASTE_HINT,
        DRAFT_FOOTER,
    ));
    steps.extend(timed(
        keys("ctrl-c", &["Ctrl+C"]),
        CTRL_C_HINT,
        DEFAULT_FOOTER,
    ));
    steps.push(keys("ctrl-c-1", &["Ctrl+C"]));
    steps.extend(exit_after_first_ctrl_c("ctrl-c-1"));
    let capture = probe.launch(&workspace, size, &steps);
    for (label, period) in [("ctrl-j", 5_000), ("block", 8_000), ("ctrl-c", 800)] {
        let written = capture.input_times(label)[0];
        let lasted = capture.snapshot_time(&format!("{label} gone")) - written;
        assert!(
            lasted >= period,
            "the hint of {label} was gone after {lasted} ms"
        );
    }
    // The draft has two rows, so the indicator row is 34.
    let indicator = row(capture.screen("ctrl-j after"), 34);
    assert_eq!(indicator, "", "editor hint gone");
    for (label, footer) in [
        ("block after", DRAFT_FOOTER),
        ("ctrl-c after", DEFAULT_FOOTER),
    ] {
        assert_eq!(row(capture.screen(label), 39), footer, "{label}");
    }
    assert_eq!(capture.exit_code(), 0);
}

/// fixtures/terminal/composer-editing-120x40.json pasteLengthLimit: 800 characters inline, 801 a
/// placeholder.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn composer_pastes_up_to_800_characters_inline() {
    let fixture = common::fixture("terminal/composer-editing-120x40.json");
    let limit = &fixture["pasteLengthLimit"]["steps"];
    let size = (120, 40);
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let shown = workspace.to_string_lossy().into_owned();
    // Each paste waits for the draft rows and the cursor the fixture records after it.
    let drafts: Vec<Vec<String>> = (0..2)
        .map(|index| {
            let rows = limit[index]["draftRows"].strings();
            rows.iter().map(|row| expand(row)).collect()
        })
        .collect();
    let pasted = |index: usize, step: Step| {
        let draft = &drafts[index];
        let top = size.1 - 2 - draft.len();
        let rows: Vec<(usize, String)> = (top..).zip(draft.iter().cloned()).collect();
        let cursor = &limit[index]["drawnCursor"];
        let at = (
            top + cursor["draftRow"].integer() as usize,
            cursor["column"].integer() as usize,
        );
        drawn_after(step, &rows, Some(at), size.1)
    };
    let mut steps = vec![composer()];
    steps.extend(pasted(0, paste("800", &"x".repeat(800))));
    steps.extend([
        quick(keys("clear", &["Ctrl+C"])),
        wait_for("clear-hint", CTRL_C_HINT),
        wait_gone("window", CTRL_C_HINT),
    ]);
    steps.extend(pasted(1, paste("801", &"x".repeat(801))));
    steps.extend([keys("ctrl-c-1", &["Ctrl+C"])]);
    steps.extend(exit_after_first_ctrl_c("ctrl-c-1"));
    let capture = probe.launch(&workspace, size, &steps);
    for (index, label, footer) in [(0, "800", DRAFT_FOOTER), (1, "801", PASTE_HINT)] {
        let step = &limit[index];
        let draft = &drafts[index];
        let screen = capture.screen(label);
        let context = format!("a paste of {label} characters");
        assert_screen(
            screen,
            &fullscreen_rows(size, &shown, draft, None, footer),
            &context,
        );
        let cursor = &step["drawnCursor"];
        let top = size.1 - 2 - draft.len();
        assert_drawn_cursor(
            screen,
            top + cursor["draftRow"].integer() as usize,
            cursor["column"].integer() as usize,
            &context,
        );
    }
    assert_eq!(capture.exit_code(), 0);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn composer_editing_in_the_classic_renderer() {
    for (name, size) in [
        ("terminal/composer-editing-classic-120x40.json", (120, 40)),
        ("terminal/composer-editing-classic-80x24.json", (80, 24)),
    ] {
        let fixture = common::fixture(name);
        let context = format!("classic at {}x{}", size.0, size.1);
        let columns = size.0;
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        probe.write_settings(CLASSIC);
        let shown = workspace.to_string_lossy().into_owned();

        // The classic fixture's step 0 is the start; its steps 1-13 are the editing steps.
        let edits = editing_steps(&fixture, 1, Some(6));
        let empty = vec!["❯\u{a0}".to_string()];
        // The start frame is drawn in more than one write: its snapshot waits for the rows below
        // the header.
        let start = classic_rows(columns, 0, &shown, &empty, DEFAULT_FOOTER, None);
        let mut steps = vec![composer(), wait_for_rows("start", &start, size.1)];
        steps.extend(edits_drawn(&edits, size.1, |_| 6));
        // The frame the Ctrl+C that clears draws: the hint lasts for the exit window, so its
        // snapshot is taken as the frame is drawn. The draft it replaces was taller: the rows
        // below the frame are blank once the paste is gone from the screen.
        let cleared = classic_rows(columns, 0, &shown, &empty, CTRL_C_HINT, None);
        let below = cleared.last().map_or(0, |(at, _)| at + 1);
        steps.extend([
            // As in the fullscreen test: 300 ms past PASTE_HINT for the frame that ends the hint.
            sleep("paste-hint-over", 8300),
            quick(keys("clear-paste", &["Ctrl+C"])),
            quick(wait_for_rows("clear-1", &cleared, size.1)),
            wait_gone("cleared-below", "ABCDEFGHIJ"),
            wait_gone("window-1", CTRL_C_HINT),
            text("kitty", "kitty"),
            quick(raw("kitty-enter", "\x1b[13;2u")),
            wait_for("kitty-newline", EDITOR_HINT),
            keys("ctrl-c-1", &["Ctrl+C"]),
        ]);
        steps.extend(exit_after_first_ctrl_c("ctrl-c-1"));
        let capture = probe.launch(&workspace, size, &steps);

        let first = capture.screen("start");
        assert_eq!(first["buffer"].str(), "main", "{context}");
        assert_shell_modes(first, false, &context);
        assert_screen(first, &start, &context);
        let start = &fixture["steps"][0]["drawnCursor"];
        assert_drawn_cursor(
            first,
            start["row"].integer() as usize,
            start["column"].integer() as usize,
            &context,
        );

        let ctrl_j = capture.input_times("s1 input")[0];
        for edit in &edits {
            let screen = capture.screen(&edit.label);
            let at = capture.snapshot_time(&edit.label);
            let step = format!("{context}, {}", edit.label);
            let multiline = edit.draft.len() > 1;
            let left = match edit.label.as_str() {
                "s12" => PASTE_HINT,
                _ => DRAFT_FOOTER,
            };
            let right = match multiline {
                true => hint_expected(&capture, ctrl_j, at),
                false => Some(false),
            };
            match right {
                Some(hint) => assert_screen(
                    screen,
                    &classic_rows(
                        columns,
                        0,
                        &shown,
                        &edit.draft,
                        left,
                        hint.then_some(EDITOR_HINT),
                    ),
                    &step,
                ),
                None => {
                    let rows = classic_rows(columns, 0, &shown, &edit.draft, left, None);
                    assert_rows(screen, &rows[..rows.len() - 1], &step);
                }
            }
            assert_drawn_cursor(screen, 6 + edit.cursor.0, edit.cursor.1, &step);
        }

        // A shortened frame leaves the rows below it blank.
        let clears = capture.screen("clear-1");
        for index in 0..below {
            let want = cleared
                .iter()
                .find(|(at, _)| *at == index)
                .map_or("", |(_, text)| text.as_str());
            assert_eq!(
                row(clears, index),
                want,
                "{context}: Ctrl+C clears: row {index}"
            );
        }
        let gone = capture.screen("cleared-below");
        for index in below..size.1 {
            assert_eq!(
                row(gone, index),
                "",
                "{context}: Ctrl+C clears: row {index} below"
            );
        }
        let kitty = vec!["❯\u{a0}kitty".to_string(), String::new()];
        assert_screen(
            capture.screen("kitty-newline"),
            &classic_rows(columns, 0, &shown, &kitty, DRAFT_FOOTER, Some(EDITOR_HINT)),
            &format!("{context}: CSI 13;2u"),
        );
        assert_drawn_cursor(capture.screen("kitty-newline"), 7, 2, &context);

        // Ctrl+C twice leaves the last frame, its inverse cell and the restored modes.
        assert_eq!(capture.exit_code(), 0, "{context}");
        let after = capture.screen("exit");
        assert_restored(after, &context);
        assert_screen(
            after,
            &classic_rows(columns, 0, &shown, &empty, CTRL_C_HINT, None),
            &format!("{context}: after exit"),
        );
        assert_eq!(
            inverse_cells(after),
            [(6, 2)],
            "{context}: inverse cell left"
        );
        assert_eq!(after["cursor"]["row"].integer(), 9, "{context}");
        assert_eq!(after["cursor"]["col"].integer(), 0, "{context}");
        assert_profile_after_editing(&probe, true, &[], &context);
        assert_eq!(
            fs::read_to_string(probe.profile.join("settings.json")).unwrap(),
            CLASSIC,
            "{context}: settings.json"
        );
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn resize_with_a_draft_under_cmd() {
    let fixture = common::fixture("terminal/resize-with-draft.json");
    let launch = &fixture["launches"][1];
    let expect = &launch["expect"];
    let probe = Probe::new();
    for workspace in [probe.dir("ws"), probe.dir_of_length(93)] {
        probe.seed_profile(&[&workspace]);
        let shown = workspace.to_string_lossy().into_owned();
        let context = format!("resize in a workspace of {} characters", shown.len());
        let before: Vec<String> = expect["before"]["draftRows"].strings();
        let before: Vec<String> = before
            .iter()
            .map(|row| row.replacen("❯ ", "❯\u{a0}", 1))
            .collect();
        // At 120x40 the draft's rows end on row 37, above the rule and the footer. A wait for the
        // whole frame from the rule above the draft: a resize draws the rule and the footer after
        // the draft's rows, and the rule keeps the width of the frame before it until then.
        let top = 38 - before.len();
        let frame: Vec<(usize, String)> =
            fullscreen_rows((120, 40), &shown, &before, None, DRAFT_FOOTER)
                .into_iter()
                .filter(|(at, _)| at + 1 >= top)
                .collect();
        let at80 = fixture_rows_at_80(&expect["at80x24"]["rows"], &shown);
        let mut steps = vec![
            composer(),
            text("first", "first line 漢字 👍"),
            keys("ctrl-j", &["Ctrl+J"]),
        ];
        // The second line is typed a word at a time, each word waited for: written in one piece
        // after Ctrl+J, a busy machine showed it seconds late in most runs. The second
        // row of the draft holds the words in `fit`, the third the word after them.
        let fit = before[1].matches("wrap-me").count();
        steps.push(quick(text("second-0", "second line ")));
        steps.push(wait_for("second-0-drawn", "second line"));
        for word in 1..=fit + 1 {
            let drawn = match word <= fit {
                true => format!("second line{}", " wrap-me".repeat(word)),
                false => "  wrap-me".to_owned(),
            };
            steps.push(quick(text(&format!("second-{word}"), "wrap-me ")));
            steps.push(wait_for(&format!("second-{word}-drawn"), &drawn));
        }
        steps.extend([
            wait_for_rows("second", &frame, 40),
            quick(resize("narrow-size", 80, 24)),
            wait_for_rows("narrow", &at80, 24),
            quick(resize("wide-size", 120, 40)),
            wait_for_rows("wide", &frame, 40),
        ]);
        // Left moves the cursor one cell left and draws nothing else: wait for it.
        steps.extend(drawn_after(keys("left", &["Left"]), &[], Some((37, 9)), 40));
        // The hint lasts for the exit window: its snapshot is taken as the cleared prompt and
        // the hint are drawn, not after the wait for quiet output.
        let cleared = [
            (37, "❯\u{a0}".to_owned()),
            (38, rule(120)),
            (39, CTRL_C_HINT.to_owned()),
        ];
        steps.extend([
            quick(keys("ctrl-c-1", &["Ctrl+C"])),
            quick(wait_for_rows("ctrl-c-hint", &cleared, 40)),
        ]);
        steps.extend(exit_after_first_ctrl_c("ctrl-c-1"));
        let capture = probe.launch_under_cmd(&workspace, (120, 40), &steps);
        let at = |label: &str| capture.snapshot_time(label);
        let ctrl_j = capture.input_times("ctrl-j")[0];
        let check_wide = |label: &str, column: usize| {
            let screen = capture.screen(label);
            let hint = hint_expected(&capture, ctrl_j, at(label));
            let rows = fullscreen_rows((120, 40), &shown, &before, None, DRAFT_FOOTER);
            assert_rows(screen, &rows, &format!("{context}: {label}"));
            if let Some(hint) = hint {
                let indicator = if hint {
                    ending_at(EDITOR_HINT, 118)
                } else {
                    String::new()
                };
                assert_eq!(row(screen, 33), indicator.trim_end(), "{context}: {label}");
            }
            assert_drawn_cursor(screen, 37, column, &format!("{context}: {label}"));
        };
        check_wide("second", 10);

        // At 80x24 the draft is rewrapped to 76 cells and the header row cut to 76 cells.
        let narrow = capture.screen("narrow");
        assert_rows(narrow, &at80, &format!("{context}: at 80x24"));
        assert_eq!(narrow["buffer"].str(), "alternate");
        let indicator = row(narrow, 17);
        assert!(
            indicator.is_empty() || indicator == ending_at(EDITOR_HINT, 78),
            "{context}: indicator {indicator:?}"
        );
        assert_eq!(row(narrow, 23), DRAFT_FOOTER, "{context}: footer");
        assert_drawn_cursor(narrow, 21, 50, &format!("{context}: at 80x24"));

        check_wide("wide", 10);
        check_wide("left", 9);
        assert_rows(
            capture.screen("ctrl-c-hint"),
            &[(37, "❯\u{a0}".into()), (39, CTRL_C_HINT.into())],
            &context,
        );

        assert_eq!(capture.exit_code(), 0, "{context}");
        let after = capture.screen("exit");
        assert_restored(after, &context);
        let shell: Vec<String> = (1..=45).map(|n| format!("shell-line-{n}")).collect();
        assert_eq!(
            capture.transcript(),
            shell,
            "{context}: scrollback and screen"
        );
        for (index, line) in shell[6..].iter().enumerate() {
            assert_eq!(row(after, index), *line, "{context}: row {index}");
        }
        assert_eq!(after["cursor"]["row"].integer(), 39, "{context}");
        assert_eq!(after["cursor"]["col"].integer(), 0, "{context}");
    }
}

/// A row drawn later than the harness's quiet window after a step (ADR 0083): cmd.exe reads a
/// line, is silent for about two seconds (`ping -n 3`) and then writes the row. The snapshot of a
/// step that only lets the output settle is the frame before it; a wait for the row reads the
/// frame the comparison means; and with the row withheld, the same wait fails the launch.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_wait_reads_the_row_that_a_late_draw_brings() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let cmd = format!(r"{system_root}\System32\cmd.exe");
    let pause = "ping -n 3 127.0.0.1 >nul";
    let size = (80, 24);
    // The script, its second late draw writing `last`.
    let script = |last: &str| {
        let first = format!("echo first-row& set /p a=first-prompt& {pause}& echo late-row-1");
        format!("{first}& set /p b=second-prompt& {pause}& echo {last}")
    };
    let second = [
        (3, "second-prompt".to_owned()),
        (4, "late-row-2".to_owned()),
    ];
    let steps = [
        wait_for("first-prompt", "first-prompt"),
        keys("settled", &["Enter"]),
        wait_for("late-1", "late-row-1"),
        wait_for("second-prompt", "second-prompt"),
        quick(keys("enter-2", &["Enter"])),
        wait_for_rows("late-2", &second, size.1),
        wait_exit("exit"),
    ];
    let line = script("late-row-2");
    let args = ["/d", "/s", "/c", line.as_str()];
    let capture = probe.launch_program(&cmd, &args, &workspace, size, &steps, &[]);
    assert_eq!(capture.exit_code(), 0);
    // The step that only settles keeps the frame before the row: the prompt, then nothing.
    let settled = capture.screen("settled");
    assert_eq!(row(settled, 1), "first-prompt");
    assert_eq!(row(settled, 2), "", "the snapshot after the quiet window");
    let drawn = capture
        .output_time_of("late-row-1", 0)
        .expect("the late row");
    assert!(
        drawn > capture.snapshot_time("settled"),
        "drawn at {drawn} ms"
    );
    assert!(
        drawn - capture.input_times("settled")[0] > 150,
        "drawn at {drawn} ms"
    );
    println!(
        "Enter at {} ms, snapshot at {} ms with row 2 {:?}, late-row-1 drawn at {drawn} ms",
        capture.input_times("settled")[0],
        capture.snapshot_time("settled"),
        row(settled, 2)
    );
    // The waits read the rows the late draws bring.
    assert_eq!(row(capture.screen("late-1"), 2), "late-row-1");
    assert_rows(capture.screen("late-2"), &second, "the wait for the rows");

    // Withheld: the second late draw writes another row, and the wait for the rows fails.
    let line = script("other-row");
    let args = ["/d", "/s", "/c", line.as_str()];
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        probe.launch_program(&cmd, &args, &workspace, size, &steps, &[])
    }));
    let payload = failed.err().expect("the launch fails without the row");
    let message = payload
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_default();
    // Step 5 is the wait for the rows.
    let failure = r#"("reason", String("required wait did not match")), ("step", Number(5.0))"#;
    assert!(message.contains(failure), "{message}");
}

/// The fixture's 80x24 rows: the header row 3 by the cut rule, the rules, and the draft with the
/// no-break space after '❯'.
fn fixture_rows_at_80(rows: &Json, workspace: &str) -> Vec<(usize, String)> {
    let Json::Object(members) = rows else {
        panic!("rows is not an object")
    };
    let mut expected = Vec::new();
    for (index, text) in members {
        let index: usize = index.parse().unwrap();
        match index {
            3 => expected.push(composer_header(1, 80, workspace).remove(2)),
            17 | 23 => {}
            _ => expected.push((
                index,
                substitute(text.str(), 80, workspace).replacen("❯ ", "❯\u{a0}", 1),
            )),
        }
    }
    expected
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn lone_esc_hold_and_meta_pairs() {
    let fixture = common::fixture("terminal/lone-esc-hold-120x40.json");
    let first_esc = &fixture["expected"]["composerWithDraft"]["firstEsc"];
    let hint = first_esc["rows"]["35"].str().replace("{padTo100}", "");
    assert_eq!(hint, ESC_HINT);
    let size = (120, 40);
    for classic in [false, true] {
        let renderer = if classic { "classic" } else { "fullscreen" };
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        if classic {
            probe.write_settings(CLASSIC);
        }
        let shown = workspace.to_string_lossy().into_owned();
        let draft = vec!["❯\u{a0}draft text".to_string()];
        let empty = vec!["❯\u{a0}".to_string()];
        let frame = |draft: &[String], right: Option<&str>, left: &str| match classic {
            true => classic_rows(120, 0, &shown, draft, left, right),
            false => fullscreen_rows(size, &shown, draft, right, left),
        };
        let prompt_row = if classic { 6 } else { 37 };

        // The composer with a draft: Esc shows the hint after the hold; Esc again clears.
        let mut steps = vec![
            composer(),
            sleep("idle", 2500),
            quick(text("draft", "draft text")),
            wait_for("typed", "draft text"),
            quick(keys("first", &["Esc"])),
            wait_for("esc-1", ESC_HINT),
            quick(keys("second", &["Esc"])),
            // The second Esc of a busy shell can come after the hint: the pair then follows.
            again(
                wait_gone("esc-2", "draft text"),
                r#""keys": ["Esc", "Esc"]"#,
                2,
            ),
            keys("ctrl-c-1", &["Ctrl+C"]),
        ];
        steps.extend(exit_after_first_ctrl_c("ctrl-c-1"));
        let capture = probe.launch(&workspace, size, &steps);
        let context = format!("{renderer}: Esc with a draft");
        assert_screen(
            capture.screen("esc-1"),
            &frame(&draft, Some(ESC_HINT), DRAFT_FOOTER),
            &context,
        );
        assert_drawn_cursor(capture.screen("esc-1"), prompt_row, 12, &context);
        assert_screen(
            capture.screen("esc-2"),
            &frame(&empty, None, DEFAULT_FOOTER),
            &context,
        );
        assert_drawn_cursor(capture.screen("esc-2"), prompt_row, 2, &context);
        let history = probe.history();
        assert_eq!(history.len(), 1, "{context}: history");
        let record = &history[0];
        assert_eq!(record["display"].str(), "draft text", "{context}");
        assert_eq!(
            record["pastedContents"],
            Json::Object(Vec::new()),
            "{context}"
        );
        assert_eq!(record["project"].str(), shown, "{context}");
        assert!(
            record["timestamp"].integer() > 1_700_000_000_000,
            "{context}"
        );
        assert!(!record["sessionId"].str().is_empty(), "{context}");
        assert_eq!(capture.exit_code(), 0, "{context}");

        // The Ctrl+C window: Esc draws nothing and keeps exit armed.
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        if classic {
            probe.write_settings(CLASSIC);
        }
        let steps = [
            composer(),
            sleep("idle", 2500),
            quick(keys("arm", &["Ctrl+C"])),
            wait_for("armed", CTRL_C_HINT),
            keys("esc", &["Esc"]),
            wait_gone("expired", CTRL_C_HINT),
            keys_apart("ctrl-c-esc-ctrl-c", &["Ctrl+C", "Esc", "Ctrl+C"], 260),
            again(
                wait_exit("exit"),
                r#""keys": ["Ctrl+C", "Esc", "Ctrl+C"]"#,
                3,
            ),
        ];
        let capture = probe.launch(&workspace, size, &steps);
        let context = format!("{renderer}: Esc in the Ctrl+C window");
        // The hint lasts 0.8 s. A loaded machine may still be in the step of Esc when it ends, so
        // what counts is that nothing is drawn between Esc and that end.
        let (hint_end, esc) = (
            capture
                .input_times("armed")
                .last()
                .copied()
                .unwrap_or_else(|| capture.input_times("arm")[0])
                + 800,
            capture.input_times("esc")[0],
        );
        let drawn: Vec<i64> = capture
            .output_times()
            .into_iter()
            .filter(|at| (esc + 1..hint_end).contains(at))
            .collect();
        assert!(drawn.is_empty(), "{context}: output after Esc: {drawn:?}");
        let footer = prompt_row + 2;
        assert_eq!(
            row(capture.screen("armed"), footer),
            CTRL_C_HINT,
            "{context}"
        );
        assert_eq!(
            row(capture.screen("expired"), footer),
            DEFAULT_FOOTER,
            "{context}"
        );
        assert_eq!(capture.exit_code(), 0, "{context}");
        let after = capture.screen("exit");
        assert_restored(after, &context);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn lone_esc_hold_in_the_dialogs() {
    let decline = common::fixture("terminal/trust-decline.json");
    let message = decline["launches"][0]["expect"]["rowsFromTop"].strings();
    let message: Vec<String> = message[message.len() - 2..]
        .iter()
        .map(|line| substitute(line, 120, ""))
        .collect();
    for classic in [false, true] {
        let renderer = if classic { "classic" } else { "fullscreen" };
        // The trust dialog: Esc exits 0 like 'No, exit', also in its Ctrl+C window.
        for in_window in [false, true] {
            let probe = Probe::new();
            let workspace = probe.dir("ws");
            probe.seed_profile(&[]);
            if classic {
                probe.write_settings(CLASSIC);
            }
            let mut steps = vec![
                wait_for("dialog", "Accessing workspace:"),
                sleep("hold", 800),
            ];
            match in_window {
                false => steps.extend([
                    quick(keys("down", &["Down"])),
                    wait_for("yes", "❯ Yes, I trust this folder"),
                    quick(keys("up", &["Up"])),
                    wait_for("no", "❯ No, exit"),
                    keys("esc", &["Esc"]),
                ]),
                true => steps.extend([
                    quick(keys("ctrl-c", &["Ctrl+C"])),
                    wait_for("armed", CTRL_C_HINT.trim()),
                    keys("esc", &["Esc"]),
                ]),
            }
            steps.push(wait_exit("exit"));
            let capture = probe.launch(&workspace, (120, 40), &steps);
            let context = format!("{renderer}: Esc in the trust dialog, window {in_window}");
            assert_eq!(capture.exit_code(), 0, "{context}");
            let transcript = capture.transcript();
            assert_eq!(transcript[transcript.len() - 2..], message[..], "{context}");
            assert!(
                probe.trusted_projects().is_empty(),
                "{context}: trust recorded"
            );
        }

        // The invalid settings dialog: Esc exits 1 and leaves the dialog.
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        if classic {
            probe.write_settings(CLASSIC);
        }
        fs::create_dir(workspace.join(".ryuzi")).unwrap();
        fs::write(
            workspace.join(".ryuzi/settings.json"),
            "{\"model\": \"claude-opus-4-6\",\n",
        )
        .unwrap();
        let steps = [
            wait_for("dialog", "Settings Error"),
            sleep("hold", 800),
            quick(keys("down", &["Down"])),
            wait_for("manual", "❯ 2. Exit and fix manually"),
            quick(keys("up", &["Up"])),
            wait_for("fix", "❯ 1. Fix with Ryuzi"),
            keys("esc", &["Esc"]),
            wait_exit("exit"),
        ];
        let capture = probe.launch(&workspace, (120, 40), &steps);
        let context = format!("{renderer}: Esc in the settings dialog");
        assert_eq!(capture.exit_code(), 1, "{context}");
        assert_eq!(
            capture.screen("exit")["rows"],
            capture.screen("fix")["rows"],
            "{context}: the dialog stays"
        );
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn esc_and_b_are_meta_b_within_the_hold() {
    let fixture = common::fixture("terminal/esc-meta-pair-gaps-120x40.json");
    let outcomes = &fixture["expected"]["outcomes"];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    // One write for Meta+B. For the separate keys let Esc take effect before
    // sending b. The reader tests cover the exact 50 ms boundary.
    let mut steps = vec![
        composer(),
        sleep("idle", 2500),
        text("hello", "hello world"),
    ];
    // Meta+B draws the cursor a word back: wait for it, and for the draft the recording shows.
    let meta = &outcomes["metaKey"];
    let meta_draft = meta["rows"]["37"].str().replacen("❯ ", "❯\u{a0}", 1);
    let meta_cursor = (
        meta["drawnCursor"]["row"].integer() as usize,
        meta["drawnCursor"]["column"].integer() as usize,
    );
    steps.extend(drawn_after(
        text("metaKey", "\x1bb"),
        &[(37, meta_draft)],
        Some(meta_cursor),
        40,
    ));
    steps.extend([
        quick(keys("clear", &["Ctrl+C"])),
        wait_for("armed", CTRL_C_HINT),
        wait_gone("expired", CTRL_C_HINT),
        text("again", "hello world"),
        quick(keys_apart("esc", &["Esc"], 250)),
        wait_for("held", ESC_HINT),
        quick(keys("suffix", &["b"])),
        wait_for("escapeThenKey", "hello worldb"),
        quick(keys("clear-again", &["Ctrl+C"])),
        wait_for("rearmed", CTRL_C_HINT),
        wait_gone("expired-again", CTRL_C_HINT),
        keys("ctrl-c-1", &["Ctrl+C"]),
    ]);
    steps.extend(exit_after_first_ctrl_c("ctrl-c-1"));
    let capture = probe.launch(&workspace, (120, 40), &steps);
    for context in ["metaKey", "escapeThenKey"] {
        let screen = capture.screen(context);
        let outcome = &outcomes[context];
        let rows = outcome["rows"]
            .get("35")
            .filter(|text| text.str() != "unchanged")
            .map(|_| ESC_HINT);
        let draft = row(screen, 37);
        let want = outcome["rows"]["37"].str().replacen("❯ ", "❯\u{a0}", 1);
        assert_eq!(draft, want, "{context}");
        let indicator = rows.map(|hint| ending_at(hint, 118)).unwrap_or_default();
        assert_eq!(row(screen, 35), indicator.trim_end(), "{context}");
        let cursor = &outcome["drawnCursor"];
        assert_drawn_cursor(
            screen,
            cursor["row"].integer() as usize,
            cursor["column"].integer() as usize,
            context,
        );
    }
    assert_eq!(capture.exit_code(), 0);
}

/// The case `name` of fixtures/terminal/prefill-at-launch-120x40.json.
fn prefill_case<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"))
}

/// A launch with `case`'s arguments against the mock Provider, with the Model selected.
fn prefill_launch(probe: &Probe, case: &Json, mock: &MockProvider, steps: &[Step]) -> Capture {
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let args = case["args"].strings();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    probe.launch_with(
        &args,
        &workspace,
        (120, 40),
        steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".into()),
        ],
    )
}

/// The request bodies the mock Provider received.
fn request_bodies(mock: &MockProvider) -> Vec<Json> {
    mock.log()
        .iter()
        .filter(|item| item["type"].str() == "request")
        .map(|item| Json::parse(item["bodyUtf8"].str()))
        .collect()
}

/// Compares the snapshot's rows from row 4 on with the screen: each recorded row, with its
/// rules written out, and every other row blank. The effort notice is timed and left out where
/// either side shows it, as is the timed agents suffix of the comparator's footer (ADR 0025).
fn assert_prefill_snapshot(screen: &Json, snapshot: &Json, context: &str) {
    let Json::Object(rows) = &snapshot["rows"] else {
        panic!("{context}: rows")
    };
    for index in 4..40 {
        let want = rows
            .iter()
            .find(|(row, _)| row.parse::<usize>().unwrap() == index)
            .map_or(String::new(), |(_, text)| {
                text.str()
                    .replace("{120 × ─}", &rule(120))
                    .replace(" · ← for agents", "")
            });
        let shown = row(screen, index);
        let effort = |text: &str| text.ends_with("◐ medium · /effort");
        if effort(&want) || (want.is_empty() && effort(&shown)) {
            continue;
        }
        assert_eq!(shown, want, "{context}: row {index}");
    }
    let inverse = snapshot["inverse"].array();
    assert_eq!(inverse.len(), 1, "{context}: the fixture");
    assert_drawn_cursor(
        screen,
        inverse[0][0].integer() as usize,
        inverse[0][1].integer() as usize,
        context,
    );
}

/// fixtures/terminal/prefill-at-launch-120x40.json, pf-short, pf-long, pf-two-lines and pf-b64:
/// the text of --prefill is the draft at launch, the notice under it, and nothing is sent; Ctrl+C
/// clears both. --prefill-b64 alone leaves the draft empty.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prefill_puts_the_text_in_the_draft_without_sending_it() {
    let fixture = common::fixture("terminal/prefill-at-launch-120x40.json");
    for name in ["pf-short", "pf-long", "pf-two-lines", "pf-b64"] {
        let case = prefill_case(&fixture, name);
        let probe = Probe::new();
        let mock = MockProvider::start(&probe.dir("mock"), "ok");
        let mut steps = vec![
            composer(),
            sleep("start", 1500),
            sleep("later", 4000),
            keys("ctrl-c", &["Ctrl+C"]),
            sleep("clear", 1000),
        ];
        steps.extend(common::shell::exit_by_ctrl_c_twice());
        let capture = prefill_launch(&probe, case, &mock, &steps);
        for (index, label) in ["start", "later", "clear"].into_iter().enumerate() {
            let snapshot = &case["snapshots"][index];
            assert_eq!(snapshot["label"].str(), label, "{name}: the fixture");
            assert_prefill_snapshot(capture.screen(label), snapshot, &format!("{name}: {label}"));
        }
        assert!(
            request_bodies(&mock).is_empty(),
            "{name}: a request was sent"
        );
        assert_eq!(capture.exit_code(), 0, "{name}");
    }
}

/// fixtures/terminal/prefill-at-launch-120x40.json, pf-enter: Enter sends the prefilled text as
/// the prompt, and the notice goes with the draft.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prefill_is_sent_on_enter() {
    let fixture = common::fixture("terminal/prefill-at-launch-120x40.json");
    let case = prefill_case(&fixture, "pf-enter");
    let probe = Probe::new();
    let mock = MockProvider::start(&probe.dir("mock"), "ok");
    let mut steps = vec![
        composer(),
        sleep("start", 1500),
        keys("enter", &["Enter"]),
        wait_for("reply", "● ok"),
    ];
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = prefill_launch(&probe, case, &mock, &steps);
    assert_prefill_snapshot(
        capture.screen("start"),
        &case["snapshots"][0],
        "pf-enter: start",
    );
    let recorded = case["providerRequests"].array();
    assert_eq!(recorded.len(), 1, "the fixture");
    let bodies = request_bodies(&mock);
    // "hello" is too short to name the Session, so it is the only request, as recorded
    // (title-cadence-120x40.json, short-alone).
    assert_eq!(bodies.len(), 1);
    let messages = bodies[0]["messages"].array();
    let user = messages
        .iter()
        .rfind(|m| m["role"].str() == "user")
        .unwrap();
    let texts: Vec<&Json> = user["content"]
        .array()
        .iter()
        .filter(|block| block["type"].str() == "text")
        .collect();
    assert_eq!(
        texts.last().unwrap()["text"].str(),
        recorded[0]["lastUserText"].str()
    );
    let reply = capture.screen("reply");
    assert!(
        (0..40).all(|index| !row(reply, index).contains("Pre-filled")),
        "the notice stays after Enter"
    );
    assert_eq!(row(reply, 37), case["snapshots"][2]["rows"]["37"].str());
    assert_eq!(capture.exit_code(), 0);
}

/// fixtures/terminal/key-decoding-120x40.json: the keys of one launch, by name.
fn decoding_launch<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["expected"]["launches"]
        .array()
        .iter()
        .find(|launch| launch["name"].str() == name)
        .unwrap_or_else(|| panic!("no launch {name}"))
}

/// The bytes of a recorded key: 'ESC ' is 0x1b, and the rest is written as it is.
fn key_bytes(key: &Json) -> String {
    key.str().replace("ESC ", "\x1b")
}

/// A recorded row with its '{padToN}' written out.
fn padded(text: &str) -> String {
    match text
        .strip_prefix("{padTo")
        .and_then(|rest| rest.split_once('}'))
    {
        Some((count, text)) => format!("{}{text}", " ".repeat(count.parse().unwrap())),
        None => text.to_owned(),
    }
}

/// The steps of one recorded case, as the recording wrote them: the draft in one write, the
/// keys one write each (`gapMs` apart), the snapshot compared at the last key, then 1.2 s, Ctrl+C,
/// which clears the draft, and the wait for the exit window to run out.
fn decoding_steps(case: &Json, draft: &str) -> Vec<Step> {
    let label = case["label"].str();
    let mut steps = Vec::new();
    // Observe the draft before waiting for its disappearance.
    let clears = matches!(label, "kitty-esc-twice" | "kitty-ctrl-c" | "mok-ctrl-c");
    if clears {
        steps.push(quick(text(&format!("type-{label}"), draft)));
        steps.push(wait_for(&format!("draft-{label}"), draft));
    } else if !draft.is_empty() {
        steps.push(text(&format!("type-{label}"), draft));
    }
    let written = case["keys"].array();
    for (index, key) in written.iter().enumerate() {
        if index + 1 < written.len() {
            let gap = case["gapMs"].integer() as u64;
            steps.push(quick(raw(&format!("key-{label}-{index}"), &key_bytes(key))));
            steps.push(sleep(&format!("gap-{label}-{index}"), gap));
        } else if clears || label == "kitty-esc" {
            steps.push(quick(raw(&format!("send-{label}"), &key_bytes(key))));
            let snapshot = format!("key-{label}");
            steps.push(if clears {
                wait_gone(&snapshot, draft)
            } else {
                wait_for(&snapshot, ESC_HINT)
            });
        } else {
            let last = raw(&format!("key-{label}"), &key_bytes(key));
            steps.extend(decoded(last, case));
        }
    }
    // The Ctrl+C is read, and its hint drawn, up to seconds late on a busy machine: wait for the
    // hint and for the window to run out, so that the next case starts from the empty prompt and
    // its waits cannot match the draft of this one.
    steps.extend([
        sleep(&format!("after-{label}"), 1200),
        quick(keys(&format!("reset-{label}"), &["Ctrl+C"])),
        wait_for(&format!("armed-{label}"), CTRL_C_HINT),
        wait_gone(&format!("rest-{label}"), CTRL_C_HINT),
    ]);
    steps
}

/// `step`, the last key of a recorded case, and the waits for what the recording shows after it
/// ([`assert_decoded`]): the draft rows, the hint rows and the drawn cursor.
fn decoded(step: Step, case: &Json) -> Vec<Step> {
    let mut rows: Vec<(usize, String)> = Vec::new();
    if let Json::Object(draft) = &case["draftRows"] {
        for (index, text) in draft {
            rows.push((index.parse().unwrap(), drawn_prompt_row(text.str())));
        }
    }
    if let Some(Json::Object(hints)) = case.get("rows") {
        for (index, text) in hints {
            rows.push((index.parse().unwrap(), padded(text.str())));
        }
    }
    let cursor = case.get("drawnCursor").map(|at| {
        (
            at["row"].integer() as usize,
            at["column"].integer() as usize,
        )
    });
    drawn_after(step, &rows, cursor, 40)
}

/// Compares the draft rows and the drawn cursor of a recorded case with the screen, and the hint
/// rows the key changed: the Esc hint on row 35 and the exit hints on row 39.
fn assert_decoded(screen: &Json, case: &Json, context: &str) {
    assert_draft_rows(screen, case, context);
    let cursor = &case["drawnCursor"];
    assert_drawn_cursor(
        screen,
        cursor["row"].integer() as usize,
        cursor["column"].integer() as usize,
        context,
    );
    let hints = case.get("rows");
    if let Some(Json::Object(rows)) = hints {
        for (index, text) in rows {
            assert_eq!(
                row(screen, index.parse().unwrap()),
                padded(text.str()),
                "{context}: row {index}"
            );
        }
    }
    if hints.and_then(|rows| rows.get("35")).is_none() {
        assert_ne!(row(screen, 35).trim(), ESC_HINT, "{context}: Esc hint");
    }
}

/// The draft rows of a recorded case, as [`assert_decoded`] compares them: the prompt is '❯', or
/// '>' without a Unicode marker such as WT_SESSION, and the no-break space after it the
/// recording writes as a space.
fn assert_draft_rows(screen: &Json, case: &Json, context: &str) {
    let Json::Object(draft) = &case["draftRows"] else {
        panic!("{context}: no draft rows")
    };
    for (index, text) in draft {
        let want = match text.str() {
            prompt @ ("❯" | ">") => format!("{prompt}\u{a0}"),
            text => match text.split_once(' ') {
                Some((prompt @ ("❯" | ">"), rest)) => format!("{prompt}\u{a0}{rest}"),
                _ => text.to_owned(),
            },
        };
        let shown = row(screen, index.parse().unwrap());
        assert_eq!(shown, want, "{context}: draft row {index}");
    }
}

/// Launches the composer with `extra` variables, runs the typed-draft cases of a recorded launch,
/// then `more`.
fn run_decoding(launch: &Json, extra: &[(&'static str, String)], more: Vec<Step>) -> Capture {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mut steps = vec![composer(), sleep("idle", 1500)];
    for case in launch["cases"].array() {
        let draft = case.get("draft").map_or(launch["draft"].str(), Json::str);
        if case.get("exitCode").is_none() && case.get("panelRow").is_none() {
            steps.extend(decoding_steps(case, draft));
        }
    }
    steps.extend(more);
    probe.launch_with(&[], &workspace, (120, 40), &steps, extra)
}

/// The last steps of a launch: Ctrl+C twice and the exit.
fn exit_steps() -> Vec<Step> {
    let mut steps = vec![keys("ctrl-c-1", &["Ctrl+C"])];
    steps.extend(exit_after_first_ctrl_c("ctrl-c-1"));
    steps
}

/// Replay the bytes from OpenConsole 1.25 after the shell requests kitty keyboard flags.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn windows_terminal_modified_keys_edit_the_draft() {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let edits = [
        ("shift-backspace", "\x1b[127;2u", "one two thre"),
        ("ctrl-backspace", "\x1b[127;5u", "one two "),
        ("ctrl-shift-backspace", "\x1b[127;6u", "one "),
        ("ctrl-shift-enter", "\x1b[13;6u", "one "),
    ];
    // Each key's snapshot waits for the draft row it draws: a busy machine draws a key up to half
    // a second after it was written, longer than the quiet wait after it.
    let draft_row = |draft: &str| vec![(37, format!("❯\u{a0}{}", draft.trim_end()))];
    let mut steps = vec![composer()];
    steps.extend(drawn_rows(
        text("draft", "one two three"),
        &draft_row("one two three"),
        40,
    ));
    for (label, key, draft) in edits {
        steps.extend(drawn_rows(raw(label, key), &draft_row(draft), 40));
    }
    steps.push(raw("shift-esc", "\x1b[27;2u"));
    steps.extend(exit_steps());
    let capture = probe.launch(&workspace, (120, 40), &steps);
    for (label, _, draft) in edits {
        let screen = capture.screen(label);
        assert_eq!(
            row(screen, 37),
            format!("❯\u{a0}{}", draft.trim_end()),
            "{label}"
        );
        assert_drawn_cursor(screen, 37, 2 + draft.len(), label);
    }
    assert_eq!(row(capture.screen("shift-esc"), 35).trim(), ESC_HINT);
    assert_eq!(capture.exit_code(), 0);
}

/// fixtures/terminal/key-decoding-120x40.json, launches mods and event: the kitty keyboard
/// encoding and modifyOtherKeys, written to a typed draft, edit it as the recording shows. A kitty
/// key with an event type after its modifiers is no key.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn encoded_keys_edit_the_draft_as_recorded() {
    let fixture = common::fixture("terminal/key-decoding-120x40.json");
    for name in ["mods", "event"] {
        let launch = decoding_launch(&fixture, name);
        let capture = run_decoding(launch, &[], exit_steps());
        for case in launch["cases"].array() {
            let label = case["label"].str();
            let context = format!("{name}: {label} ({})", case["decoded"].to_text());
            assert_decoded(capture.screen(&format!("key-{label}")), case, &context);
        }
        assert_eq!(capture.exit_code(), 0, "{name}");
    }
}

/// fixtures/terminal/key-decoding-120x40.json, launch cancel: the kitty Esc and the kitty and
/// modifyOtherKeys Ctrl+C and Ctrl+D act as the keys do: Esc clears a typed draft and closes
/// /usage, and two Ctrl+C 300 ms apart exit. A Windows Terminal 1.25 console host sends them so
/// once the shell has asked for kitty flags 5; the inbox console host used here never encodes a
/// key this way, so the bytes are written as they are.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn encoded_esc_and_ctrl_c_cancel_as_recorded() {
    let fixture = common::fixture("terminal/key-decoding-120x40.json");
    let launch = decoding_launch(&fixture, "cancel");
    let cases = launch["cases"].array();
    let usage = cases.iter().find(|case| case.get("panelRow").is_some());
    let exit = cases.iter().find(|case| case.get("exitCode").is_some());
    let (usage, exit) = (usage.unwrap(), exit.unwrap());
    let interrupt = key_bytes(&exit["keys"][0]);
    let capture = run_decoding(
        launch,
        &[],
        vec![
            text("type-usage", "/usage"),
            keys("open-usage", &["Enter"]),
            wait_for("usage", "Estimated cost:"),
            quick(raw("close-usage", &key_bytes(&usage["keys"][2]))),
            wait_gone("key-usage-esc", "Estimated cost:"),
            sleep("rest-usage", 1200),
            quick(raw("exit-1", &interrupt)),
            sleep("exit-gap", exit["gapMs"].integer() as u64),
            raw("exit-2", &interrupt),
            wait_exit("exit"),
        ],
    );
    for case in cases.iter().filter(|case| case.get("exitCode").is_none()) {
        let label = case["label"].str();
        let context = format!("cancel: {label} ({})", case["decoded"].to_text());
        let screen = capture.screen(&format!("key-{label}"));
        assert_decoded(screen, case, &context);
        let shown = screen["rows"].strings().join("\n");
        assert!(!shown.contains("Estimated cost:"), "{context}: {shown}");
    }
    assert_eq!(capture.exit_code(), exit["exitCode"].integer());
}

/// fixtures/terminal/key-decoding-120x40.json, the AltGr launches: Ctrl+Alt with a printable
/// key is text as RYUZI_ALTGR_AS_TEXT (the reference's CLAUDE_CODE_ALTGR_AS_TEXT, ADR 0004) and
/// WT_SESSION decide, and the ticket's demo path: '@', then the kitty Ctrl+J.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn altgr_text_follows_the_variable_as_recorded() {
    let fixture = common::fixture("terminal/key-decoding-120x40.json");
    for (name, extra) in [
        ("altgr-unset", vec![]),
        ("altgr-1", vec![("RYUZI_ALTGR_AS_TEXT", "1".to_owned())]),
        ("altgr-0", vec![("RYUZI_ALTGR_AS_TEXT", "0".to_owned())]),
        ("altgr-no-wt", vec![("WT_SESSION", String::new())]),
    ] {
        let launch = decoding_launch(&fixture, name);
        let demo = launch
            .get("demo")
            .map_or(&[][..], |demo| demo["cases"].array());
        let mut more: Vec<Step> = demo
            .iter()
            .flat_map(|case| {
                let label = format!("key-{}", case["label"].str());
                decoded(raw(&label, &key_bytes(&case["keys"][0])), case)
            })
            .collect();
        if !demo.is_empty() {
            more.extend([keys("demo-reset", &["Ctrl+C"]), sleep("demo-rest", 1200)]);
        }
        more.extend(exit_steps());
        let capture = run_decoding(launch, &extra, more);
        for case in launch["cases"].array().iter().chain(demo) {
            let label = case["label"].str();
            let context = format!("{name}: {label} ({})", case["decoded"].to_text());
            let screen = capture.screen(&format!("key-{label}"));
            assert_decoded(screen, case, &context);
        }
        assert_eq!(capture.exit_code(), 0, "{name}");
    }
}

/// fixtures/terminal/key-decoding-120x40.json, launch backtab: the kitty Shift+Tab (CSI 9;2u),
/// which a Windows Terminal 1.25 console host sends, cycles the mode as Shift+Tab does. The timed
/// agents suffix of the mode row is omitted (ADR 0025).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn encoded_shift_tab_cycles_the_mode_as_recorded() {
    let fixture = common::fixture("terminal/key-decoding-120x40.json");
    let launch = decoding_launch(&fixture, "backtab");
    let cases = launch["cases"].array();
    let mut steps = vec![composer(), sleep(cases[0]["label"].str(), 1500)];
    for case in &cases[1..] {
        let label = case["label"].str();
        let key = &case["keys"][0];
        let step = match key.str() {
            "Shift+Tab" => keys(label, &["Shift+Tab"]),
            _ => raw(label, &key_bytes(key)),
        };
        // The key draws the next mode on row 39.
        let mode = case["modeRow"].str().replace(" · ← for agents", "");
        steps.extend(drawn_after(step, &[(39, mode)], None, 40));
    }
    steps.extend(exit_steps());
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let capture = probe.launch(&workspace, (120, 40), &steps);
    for case in cases {
        let label = case["label"].str();
        let screen = capture.screen(label);
        let mode = case["modeRow"].str().replace(" · ← for agents", "");
        assert_eq!(row(screen, 39), mode, "backtab: {label}");
        assert_decoded(screen, case, &format!("backtab: {label}"));
    }
    assert_eq!(capture.exit_code(), 0);
}

// ---- The history search, the draft stash and undo (f02-terminal-interaction/07) ----

/// A fixture row with its placeholders written out: `{ruleFullWidth}`, `{boxRuleN}` (N
/// strokes) and `{padToN}` (spaces up to column N). Every character of these rows takes one
/// cell. U+00A0 is a space, and trailing spaces are trimmed.
fn expand_row(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        let end = rest[at..].find('}').unwrap() + at;
        let name = &rest[at + 1..end];
        if name == "ruleFullWidth" {
            out.push_str(&"─".repeat(120));
        } else if let Some(n) = name.strip_prefix("boxRule") {
            out.push_str(&"─".repeat(n.parse().unwrap()));
        } else if let Some(n) = name.strip_prefix("padTo") {
            let n: usize = n.parse().unwrap();
            let have = out.chars().count();
            out.push_str(&" ".repeat(n.saturating_sub(have)));
        } else {
            panic!("unknown placeholder {name}");
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out.replace('\u{a0}', " ").trim_end().to_owned()
}

/// A list row of the search panel with its age masked: the age is a count of seconds that
/// differs between runs, in the nine cells after the four of the marker.
fn masked_age(row: &str) -> String {
    let chars: Vec<char> = row.chars().collect();
    let age = chars.len() > 13
        && chars[4].is_ascii_digit()
        && chars[4..13].iter().collect::<String>().contains(" ago");
    if !age {
        return row.to_owned();
    }
    let marker: String = chars[..4].iter().collect();
    let rest: String = chars[13..].iter().collect();
    format!("{marker}<age>    {rest}")
}

/// Row `index` of `screen` with U+00A0 as a space and trailing spaces trimmed.
fn screen_row(screen: &Json, index: usize) -> String {
    row(screen, index)
        .replace('\u{a0}', " ")
        .trim_end()
        .to_owned()
}

/// Compares the recorded rows of `step` and its drawn cursor with `screen`, ages masked.
fn assert_recorded_step(screen: &Json, step: &Json, context: &str) {
    let Json::Object(rows) = &step["rows"] else {
        panic!("{context}: rows")
    };
    for (index, text) in rows {
        let index: usize = index.parse().unwrap();
        let want = masked_age(&expand_row(text.str()));
        let shown = masked_age(&screen_row(screen, index));
        assert_eq!(shown, want, "{context}: row {index}");
    }
    let cursor = &step["drawnCursor"];
    assert_drawn_cursor(
        screen,
        cursor["row"].integer() as usize,
        cursor["column"].integer() as usize,
        context,
    );
}

/// `step` and the waits for what the recording shows after it ([`assert_recorded_step`]): its
/// rows, but those of the list, whose age differs between runs, and its drawn cursor. A busy
/// machine draws a key up to half a second after it was written, longer than the quiet wait after
/// a step.
fn recorded_drawn(step: Step, recorded: &Json) -> Vec<Step> {
    let mut rows: Vec<(usize, String)> = Vec::new();
    if let Json::Object(listed) = &recorded["rows"] {
        for (index, text) in listed {
            let row = drawn_prompt_row(&expand_row(text.str()));
            if masked_age(&row) == row {
                rows.push((index.parse().unwrap(), row));
            }
        }
    }
    let cursor = &recorded["drawnCursor"];
    let cursor = (
        cursor["row"].integer() as usize,
        cursor["column"].integer() as usize,
    );
    drawn_after(step, &rows, Some(cursor), 40)
}

/// A mock Provider that answers the Main Model's requests with `replies` in order.
fn mock_replying(probe: &Probe, replies: &[&str]) -> MockProvider {
    let dir = probe.dir("mock");
    let mut args = vec![
        "--reply".to_owned(),
        "ok".to_owned(),
        "--target-tools".to_owned(),
    ];
    for (index, reply) in replies.iter().enumerate() {
        let file = dir.join(format!("queue-{}.sse", index + 1));
        let script = common::mock::text_script(&format!("msg_{index}"), reply);
        fs::write(&file, script).unwrap();
        args.extend(["--queue-events".to_owned(), file.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    MockProvider::start_with(&dir, &args)
}

/// A launch at 120x40 in a fresh workspace, with the Model selected and `mock` as the Provider.
fn launch_against(probe: &Probe, mock: &MockProvider, steps: &[Step]) -> Capture {
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".into()),
        ],
    )
}

/// Steps that send `prompt` and wait for `reply`.
fn send(label: &str, prompt: &str, reply: &str) -> [Step; 3] {
    [
        text(&format!("{label}-text"), prompt),
        keys(&format!("{label}-enter"), &["Enter"]),
        wait_for(label, &format!("● {reply}")),
    ]
}

/// The prompts the Main Model's requests carry: the last text block of each request's user
/// messages that is neither a reminder nor the environment, of the requests that offer tools.
fn sent_prompts(mock: &MockProvider) -> Vec<String> {
    request_bodies(mock)
        .iter()
        .filter(|body| body.get("tools").is_some())
        .map(|body| {
            let texts: Vec<&Json> = body["messages"]
                .array()
                .iter()
                .filter(|message| message["role"].str() == "user")
                .filter_map(|message| match &message["content"] {
                    Json::Array(blocks) => Some(blocks),
                    _ => None,
                })
                .flatten()
                .filter(|block| block["type"].str() == "text")
                .filter(|block| !block["text"].str().starts_with(['<', '#']))
                .collect();
            texts.last().unwrap()["text"].str().to_owned()
        })
        .collect()
}

fn history_texts(probe: &Probe) -> Vec<String> {
    probe
        .history()
        .iter()
        .map(|record| record["display"].str().to_owned())
        .collect()
}

/// `step` with the rows of `later` put over its own, as a recording lists only the rows that
/// changed.
fn over(step: &Json, later: &Json) -> Json {
    let mut merged = step.clone();
    let (Json::Object(members), Json::Object(changes)) = (&mut merged, later) else {
        panic!("steps")
    };
    for (name, value) in changes {
        let slot = members.iter_mut().find(|(member, _)| member == name);
        match (slot, value) {
            (Some((_, Json::Object(rows))), Json::Object(more)) if name == "rows" => {
                for (index, text) in more {
                    match rows.iter_mut().find(|(at, _)| at == index) {
                        Some((_, old)) => *old = text.clone(),
                        None => rows.push((index.clone(), text.clone())),
                    }
                }
            }
            (Some((_, old)), _) => *old = value.clone(),
            (None, _) => members.push((name.clone(), value.clone())),
        }
    }
    merged
}

/// fixtures/terminal/composer-history-search-120x40.json: Ctrl+R opens the search over the two
/// prompts sent, `alp` leaves alpha one, Enter puts it in the draft without sending it, and Esc
/// then leaves the draft. The ages are not compared.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn history_search_filters_and_uses_a_prompt() {
    let fixture = common::fixture("terminal/composer-history-search-120x40.json");
    let recorded = fixture["steps"].array();
    let probe = Probe::new();
    let mock = mock_replying(&probe, &["ALPHA_REPLY", "BETA_REPLY"]);
    let mut steps = vec![composer(), sleep("start", 1500)];
    steps.extend(send("alpha", "alpha one", "ALPHA_REPLY"));
    steps.extend(send("beta", "beta two", "BETA_REPLY"));
    // Each step waits for the rows and the cursor the recording shows after it.
    let filtered = over(&recorded[2], &recorded[3]);
    steps.extend(recorded_drawn(keys("ctrl-r", &["Ctrl+R"]), &recorded[2]));
    steps.extend(recorded_drawn(text("alp", "alp"), &filtered));
    steps.extend(recorded_drawn(keys("enter", &["Enter"]), &recorded[4]));
    steps.extend(recorded_drawn(keys("esc", &["Esc"]), &recorded[5]));
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = launch_against(&probe, &mock, &steps);
    assert_recorded_step(capture.screen("ctrl-r"), &recorded[2], "ctrl-r");
    assert_recorded_step(capture.screen("alp"), &filtered, "alp");
    for (label, step) in [("enter", &recorded[4]), ("esc", &recorded[5])] {
        assert_recorded_step(capture.screen(label), step, label);
        assert_eq!(row(capture.screen(label), 39), DRAFT_FOOTER, "{label}");
    }
    assert_eq!(sent_prompts(&mock), ["alpha one", "beta two"]);
    assert_eq!(history_texts(&probe), ["alpha one", "beta two"]);
    assert_eq!(capture.exit_code(), 0);
}

/// fixtures/terminal/composer-history-search-keys-120x40.json: in each case, with three prompts
/// sent, the panel keys Ctrl+R, Down, Up, Ctrl+S, Esc, Tab and Ctrl+C, and a draft as the query,
/// do what the recording shows, and no key sends a request. The ages are not compared.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn history_search_panel_keys_as_recorded() {
    let fixture = common::fixture("terminal/composer-history-search-keys-120x40.json");
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let recorded = case["steps"].array();
        let probe = Probe::new();
        let mock = mock_replying(&probe, &["ALPHA_REPLY", "BETA_REPLY", "GAMMA_REPLY"]);
        let mut steps = vec![composer(), sleep("start", 1500)];
        steps.extend(send("alpha", "alpha one", "ALPHA_REPLY"));
        steps.extend(send("beta", "beta two", "BETA_REPLY"));
        steps.extend(send("gamma", "gamma three", "GAMMA_REPLY"));
        for (index, step) in recorded.iter().enumerate().skip(3) {
            let label = format!("step-{index}");
            let input = &step["input"];
            let sent = match input.get("text") {
                Some(typed) => text(&label, typed.str()),
                None => {
                    let names = input["keys"].strings();
                    let names: Vec<&str> = names.iter().map(String::as_str).collect();
                    keys(&label, &names)
                }
            };
            // The panel's title, its box and its query row, or the closed panel's draft row and
            // footer, as drawn after the key.
            steps.extend(recorded_drawn(sent, step));
        }
        steps.extend(common::shell::exit_by_ctrl_c_twice());
        let capture = launch_against(&probe, &mock, &steps);
        for (index, step) in recorded.iter().enumerate().skip(3) {
            let context = format!("{name}: step {index}");
            assert_recorded_step(capture.screen(&format!("step-{index}")), step, &context);
        }
        let expected = &fixture["expected"];
        assert_eq!(
            sent_prompts(&mock),
            expected["requestTexts"].strings(),
            "{name}"
        );
        let history = expected["files"]["history"].strings();
        assert_eq!(history_texts(&probe), history, "{name}");
        assert_eq!(capture.exit_code(), 0, "{name}");
    }
}

/// fixtures/terminal/composer-stash-replacement-120x40.json: Ctrl+S stashes `one`, then `two` in
/// its place; sending `go` brings `two` back with its notice; Ctrl+S on the empty draft after
/// Ctrl+U brings nothing back and leaves the deletion hint on row 35.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_s_stashes_the_draft_and_the_next_submit_restores_it() {
    let fixture = common::fixture("terminal/composer-stash-replacement-120x40.json");
    let recorded = fixture["steps"].array();
    let probe = Probe::new();
    let mock = mock_replying(&probe, &["GO_REPLY"]);
    let mut steps = vec![composer(), sleep("start", 1500)];
    steps.extend([
        text("one", "one"),
        keys("stash-one-key", &["Ctrl+S"]),
        wait_for("stash-one", "draft stashed"),
        text("two", "two"),
    ]);
    // Each key waits for the rows and the cursor the recording shows after it.
    steps.extend(recorded_drawn(keys("stash-two", &["Ctrl+S"]), &recorded[1]));
    steps.extend([
        text("go", "go"),
        keys("go-enter", &["Enter"]),
        wait_for("go-reply", "● GO_REPLY"),
    ]);
    steps.extend(recorded_drawn(keys("ctrl-u", &["Ctrl+U"]), &recorded[3]));
    steps.extend(recorded_drawn(
        keys("stash-empty", &["Ctrl+S"]),
        &recorded[4],
    ));
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = launch_against(&probe, &mock, &steps);
    for (label, step) in [
        ("stash-one", &recorded[0]),
        ("stash-two", &recorded[1]),
        ("go-reply", &recorded[2]),
        ("ctrl-u", &recorded[3]),
        ("stash-empty", &recorded[4]),
    ] {
        assert_recorded_step(capture.screen(label), step, label);
    }
    assert_eq!(row(capture.screen("go-reply"), 39), DRAFT_FOOTER);
    assert_eq!(sent_prompts(&mock), ["go"]);
    let history = fixture["expected"]["files"]["history"].strings();
    assert_eq!(history_texts(&probe), history);
    assert_eq!(capture.exit_code(), 0);
}

const KILL_HINT: &str = "ctrl+y to paste deleted text";

/// Steps of `case` of fixtures/terminal/composer-kill-yank-120x40.json whose notice row is not
/// compared: at u-3 the reference showed `Tip: ctrl+s to stash`, a tip no requirement builds.
const KILL_NOTICE_GAPS: [(&str, &str); 1] = [("ctrl-u", "u-3")];

/// The index of the notice row above the first rule of `step`, its recorded text (empty when it
/// was blank), and the recorded rows from that rule down, as the screen shows them.
fn kill_rows(step: &Json) -> (usize, String, Vec<(usize, String)>) {
    let Json::Object(rows) = &step["rows"] else {
        panic!("rows")
    };
    let mut rows: Vec<(usize, String)> = rows
        .iter()
        .map(|(index, text)| (index.parse().unwrap(), text.str().to_owned()))
        .collect();
    rows.sort();
    let rule = rows
        .iter()
        .find(|(_, text)| text == "{ruleFullWidth}")
        .expect("a rule")
        .0;
    let notice = rule - 1;
    let text = rows
        .iter()
        .find(|(index, _)| *index == notice)
        .map_or(String::new(), |(_, text)| expand_row(text));
    let draft = rows
        .into_iter()
        .filter(|(index, _)| *index >= rule)
        .map(|(index, text)| (index, expand_row(&text)))
        .collect();
    (notice, text, draft)
}

/// The step that waits for the last draft text `now` shows and `before` did not, or for text `before`
/// showed and `now` does not; with neither, for the prompt. Rows are compared without the prompt
/// and the space after it, which the screen draws as U+00A0.
fn kill_wait(label: &str, before: &[String], now: &[String]) -> Step {
    let texts = |rows: &[String]| -> Vec<String> {
        rows.iter()
            .map(|row| row.trim_start_matches('❯').trim_start().to_owned())
            .filter(|row| !row.is_empty())
            .collect()
    };
    let (before, now) = (texts(before), texts(now));
    let shown = |rows: &[String], text: &str| rows.iter().any(|row| row.contains(text));
    // The last new row is drawn when all of the step's text is: the first can be drawn while a
    // wrapped rest still waits on a busy machine.
    if let Some(new) = now.iter().rev().find(|row| !shown(&before, row)) {
        return wait_for(label, new);
    }
    if let Some(gone) = before.iter().find(|row| !shown(&now, row)) {
        return wait_gone(label, gone);
    }
    wait_for(label, "❯")
}

/// The wait, under `label`, for the drawn cursor of the recorded `step`.
fn cursor_wait(label: &str, step: &Json) -> Step {
    let cursor = &step["drawnCursor"];
    wait_for_inverse(
        label,
        cursor["row"].integer() as usize,
        cursor["column"].integer() as usize,
    )
}

/// Replays `name` of fixtures/terminal/composer-kill-yank-120x40.json against a mock Provider:
/// every step's input, a wait for the draft rows it changed and its cursor (or for the reply after
/// Enter, or the recorded 5000 ms where it sent nothing), then the rows from the notice row's rule
/// down and the drawn cursor as recorded. The notice row is compared where it shows the Ctrl+U
/// hint or the stop chord's notice; after a Ctrl+U the recording shows without the hint, and after
/// the recorded wait, the hint must be gone. Then the submitted prompts as recorded.
fn replay_kill_yank(name: &str) {
    let fixture = common::fixture("terminal/composer-kill-yank-120x40.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .expect("the case");
    let replies = case["replies"].strings();
    let replies: Vec<&str> = replies.iter().map(String::as_str).collect();
    let probe = Probe::new();
    let mock = mock_replying(&probe, &replies);
    let mut steps = vec![composer(), sleep("start", 1500)];
    let mut before = vec!["❯".to_owned()];
    let mut reply = replies.iter();
    let recorded = case["steps"].array();
    for (index, step) in recorded.iter().enumerate() {
        let label = format!("step-{index}");
        let mut submits = false;
        for (at, input) in step["input"].array().iter().enumerate() {
            let at = format!("{label}-input-{at}");
            if let Some(typed) = input.get("text") {
                steps.push(text(&at, typed.str()));
            } else if let Some(pasted) = input.get("paste") {
                steps.push(paste(&at, pasted.str()));
            } else {
                let names = input["keys"].strings();
                submits |= names.iter().any(|name| name == "Enter");
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                steps.push(keys(&at, &names));
            }
        }
        let (_, notice, rows) = kill_rows(step);
        let now: Vec<String> = rows
            .iter()
            .filter(|(_, text)| !text.starts_with('─'))
            .map(|(_, text)| text.clone())
            .collect();
        if submits {
            let reply = reply.next().expect("a reply");
            steps.push(wait_for(&label, &format!("● {reply}")));
        } else if step["input"].array().is_empty() {
            // The recording's own wait: the hint lasts 5000 ms from the key.
            steps.push(sleep(&label, 5000));
        } else {
            // The draft's text, the compared notice and the cursor: a motion leaves the text as
            // it was. A key that changes none of them, such as Ctrl+Y before any deletion, draws
            // nothing to wait for, so its snapshot is taken on a quiet screen.
            steps.push(kill_wait(&format!("{label} text"), &before, &now));
            if notice.contains(KILL_HINT) || notice.contains("No background agents") {
                steps.push(wait_for(&format!("{label} notice"), notice.trim_start()));
            }
            steps.push(cursor_wait(&label, step));
        }
        before = now;
    }
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = launch_against(&probe, &mock, &steps);
    for (index, step) in recorded.iter().enumerate() {
        let after = step["after"].str();
        let context = format!("{name}: {after}");
        let screen = capture.screen(&format!("step-{index}"));
        let (notice, recorded_notice, rows) = kill_rows(step);
        let notice_row = screen_row(screen, notice);
        let input = step["input"].array();
        let ctrl_u = input.iter().any(|input| {
            input
                .get("keys")
                .is_some_and(|keys| keys.strings().iter().any(|key| key == "Ctrl+U"))
        });
        if recorded_notice.contains(KILL_HINT) || recorded_notice.contains("No background agents") {
            assert_eq!(
                notice_row, recorded_notice,
                "{context}: notice row {notice}"
            );
        } else if (ctrl_u || input.is_empty()) && !KILL_NOTICE_GAPS.contains(&(name, after)) {
            assert!(!notice_row.contains(KILL_HINT), "{context}: {notice_row}");
        }
        for (at, text) in &rows {
            assert_eq!(&screen_row(screen, *at), text, "{context}: row {at}");
        }
        let cursor = &step["drawnCursor"];
        assert_drawn_cursor(
            screen,
            cursor["row"].integer() as usize,
            cursor["column"].integer() as usize,
            &context,
        );
    }
    let ids = |text: &str| {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find("pasted_content id=\"") {
            let start = at + "pasted_content id=\"".len();
            out.push_str(&rest[..start]);
            out.push_str("{pasteId}");
            rest = &rest[start + 4..];
        }
        out + rest
    };
    let sent: Vec<String> = sent_prompts(&mock).iter().map(|text| ids(text)).collect();
    assert_eq!(sent, case["expected"]["requestTexts"].strings(), "{name}");
    assert_eq!(capture.exit_code(), 0, "{name}");
}

/// composer-kill-yank-120x40.json, yank-first: Ctrl+Y before any deletion changes nothing; the
/// hint needs three UTF-16 units and ends after 5000 ms; the kept text outlasts a submit.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn kill_yank_first_and_the_hint() {
    replay_kill_yank("yank-first");
}

/// composer-kill-yank-120x40.json, ctrl-k: mid-line, then the line break, appended; Ctrl+Y twice.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn kill_ctrl_k_appends() {
    replay_kill_yank("ctrl-k");
}

/// composer-kill-yank-120x40.json, ctrl-w: three words across the line break, prepended; a
/// motion between deletions.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn kill_ctrl_w_prepends() {
    replay_kill_yank("ctrl-w");
}

/// composer-kill-yank-120x40.json, ctrl-u: mid-line, the line break, then the row above.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn kill_ctrl_u_prepends() {
    replay_kill_yank("ctrl-u");
}

/// composer-kill-yank-120x40.json, mixed: Ctrl+K then Ctrl+U join; a deletion after Ctrl+Y
/// starts a new text.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn kill_mixed_pair() {
    replay_kill_yank("mixed");
}

/// composer-kill-yank-120x40.json, between: typing ends the run of deletions; the stop chord
/// Ctrl+X Ctrl+K deletes nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn kill_typing_between_and_the_stop_chord() {
    replay_kill_yank("between");
}

/// composer-kill-yank-120x40.json, empty: an empty deletion ends the run; keys queued in one
/// write.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn kill_empty_and_queued() {
    replay_kill_yank("empty");
}

/// composer-kill-yank-120x40.json, paste: a placeholder goes whole and comes back with its paste.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn kill_paste_placeholder() {
    replay_kill_yank("paste");
}

/// composer-kill-yank-120x40.json, combining: graphemes with U+0301 go whole.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn kill_combining_marks() {
    replay_kill_yank("combining");
}

/// composer-kill-yank-120x40.json, wrap: Ctrl+U and Ctrl+K by drawn row.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn kill_wrapped_rows() {
    replay_kill_yank("wrap");
}

/// composer-kill-yank-120x40.json, meta: Alt+D appends and Alt+Backspace prepends.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn kill_meta_keys() {
    replay_kill_yank("meta");
}

/// fixtures/terminal/composer-undo-steps-120x40.json: three writes with pauses longer than a
/// typing burst, then Ctrl+_ three times takes them back one at a time, the last first; Ctrl+Y
/// and Ctrl+Shift+_ then bring nothing back, and nothing is sent.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_underscore_undoes_one_write_at_a_time() {
    let fixture = common::fixture("terminal/composer-undo-steps-120x40.json");
    let recorded = fixture["steps"].array();
    let probe = Probe::new();
    let mock = mock_replying(&probe, &["UNDO_UNUSED"]);
    // The pauses between the writes are what the recording measures (1100 ms configured, about
    // 1530 ms between the writes), so they are kept as sleeps, each after its write is drawn. Each
    // undo waits for the draft row it leaves; the empty draft also for the footer's hint.
    let draft = |text: &str| format!("\n❯\u{a0}{text}\n");
    let emptied = [
        (37, "❯\u{a0}".to_owned()),
        (38, rule(120)),
        (39, DEFAULT_FOOTER.to_owned()),
    ];
    let mut steps = vec![
        composer(),
        sleep("start", 1500),
        quick(text("w1-text", "aaa")),
        wait_for("w1", &draft("aaa")),
        sleep("w1-pause", 1100),
        quick(text("w2-text", " bbb")),
        wait_for("w2", &draft("aaa bbb")),
        sleep("w2-pause", 1100),
        quick(text("w3-text", " ccc")),
        wait_for("w3-drawn", &draft("aaa bbb ccc")),
        sleep("w3", 600),
        quick(keys("undo-1-key", &["Ctrl+_"])),
        wait_for("undo-1", &draft("aaa bbb")),
        quick(keys("undo-2-key", &["Ctrl+_"])),
        wait_for("undo-2", &draft("aaa")),
        quick(keys("undo-3-key", &["Ctrl+_"])),
        wait_for_rows("undo-3", &emptied, 40),
        keys("ctrl-y", &["Ctrl+Y"]),
        keys("ctrl-shift-underscore", &["Ctrl+Shift+_"]),
    ];
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = launch_against(&probe, &mock, &steps);
    for (label, step) in [
        ("w3", &recorded[2]),
        ("undo-1", &recorded[3]),
        ("undo-2", &recorded[4]),
        ("undo-3", &recorded[5]),
        ("ctrl-y", &recorded[6]),
        ("ctrl-shift-underscore", &recorded[7]),
    ] {
        assert_recorded_step(capture.screen(label), step, label);
    }
    assert_eq!(row(capture.screen("undo-3"), 39), DEFAULT_FOOTER);
    assert!(sent_prompts(&mock).is_empty());
    assert_eq!(capture.exit_code(), 0);
}

/// The recorded case `name` of fixtures/terminal/vim-modes-120x40.json.
fn vim_case(fixture: &Json, name: &str) -> Vec<Json> {
    fixture["expected"]["cases"][name]["steps"].array().to_vec()
}

/// A recorded footer row as Ryuzi draws it on the left: no timed agents suffix and, on the
/// classic footer row, no effort notice after it.
fn vim_footer(text: &str) -> String {
    let left = text.split("   ").next().unwrap_or_default();
    left.replace(" · ← for agents", "").trim_end().to_owned()
}

/// What a recorded Vim step shows that the step before it did not, which its keys must be seen to
/// have drawn before the screen is read.
#[derive(Debug, PartialEq)]
enum VimSeen {
    /// The footer's text, as [`vim_footer`] gives it.
    Footer(String),
    /// The indicator of the mode the keys left, which no footer shows any more.
    Left(String),
    /// The rows (screen row, text) the keys drew above the footer.
    Rows(Vec<(usize, String)>),
    /// A cell newly drawn in inverse video: the cursor, or the moving end of a selection.
    Inverse(usize, usize),
    /// A cell no longer drawn in inverse video: the end of a selection that shrank.
    Plain(usize, usize),
}

/// What the keys of the recorded step `step` drew since the step `before` (none at the start): a
/// mode change shows in the footer, then the draft's rows, then the cursor and the selection. A
/// step that drew none of them (a pending operator, a motion at the edge) has only the footer it
/// already shows to wait for, and its snapshot is the same screen whenever it is taken.
fn vim_seen(step: &Json, before: Option<&Json>) -> VimSeen {
    let Json::Object(rows) = &step["rows"] else {
        panic!("no rows")
    };
    let footer = vim_footer(rows.last().unwrap().1.str());
    let Some(before) = before else {
        return VimSeen::Footer(footer);
    };
    let (mode, old) = (vim_mode(step), vim_mode(before));
    // The NORMAL footer is also a suffix of each footer with an indicator.
    if mode == "NORMAL" && old != mode {
        return VimSeen::Left(format!("-- {old} --"));
    }
    let Json::Object(was) = &before["rows"] else {
        panic!("no rows")
    };
    if footer != vim_footer(was.last().unwrap().1.str()) {
        return VimSeen::Footer(footer);
    }
    let drawn = vim_drawn_rows(step, before);
    if !drawn.is_empty() {
        return VimSeen::Rows(drawn);
    }
    vim_moved(step, before).unwrap_or(VimSeen::Footer(footer))
}

/// The rows of the recorded step `step` above its footer, from the first one that the step
/// `before` did not show in its place through the last: the draft's rows, its rules and the
/// notice under it. A draft that grows or shrinks moves its rows, so the rows that changed alone
/// can read like other rows of the frame before it (a `.` that puts two more lines is rows 29 to
/// 33 now, and was rows 31 to 35); the rest of the frame down to the footer is what no earlier
/// frame shows.
fn vim_drawn_rows(step: &Json, before: &Json) -> Vec<(usize, String)> {
    let (Json::Object(rows), Json::Object(was)) = (&step["rows"], &before["rows"]) else {
        panic!("no rows")
    };
    let above = |rows: &[(String, Json)]| -> Vec<(usize, String)> {
        rows[..rows.len() - 1]
            .iter()
            .map(|(at, text)| (at.parse().unwrap(), drawn_prompt_row(text.str())))
            .collect()
    };
    let (now, then) = (above(rows), above(was));
    match now.iter().position(|row| !then.contains(row)) {
        Some(first) => now[first..].to_vec(),
        None => Vec::new(),
    }
}

/// The mode of the recorded step `step`; the recording of the editor modes without Vim lists none.
fn vim_mode(step: &Json) -> &str {
    step.get("mode").map_or("", Json::str)
}

/// The cells (row, column) the recorded step `step` draws in inverse video.
fn vim_cells(step: &Json) -> Vec<(usize, usize)> {
    let mut cells = Vec::new();
    for run in step["inverse"].array() {
        let run: Vec<usize> = run.array().iter().map(|at| at.integer() as usize).collect();
        cells.extend((run[1]..run[2]).map(|column| (run[0], column)));
    }
    cells
}

/// The cell the cursor or the selection's moving end of the recorded step `step` is drawn in
/// that the step `before` had plain, or else a cell it had in inverse video that is plain now.
fn vim_moved(step: &Json, before: &Json) -> Option<VimSeen> {
    let (now, then) = (vim_cells(step), vim_cells(before));
    if let Some(&(row, column)) = now.iter().rev().find(|cell| !then.contains(cell)) {
        return Some(VimSeen::Inverse(row, column));
    }
    let &(row, column) = then.iter().rev().find(|cell| !now.contains(cell))?;
    Some(VimSeen::Plain(row, column))
}

/// What the keys of the recorded step `step` must be seen to have drawn, in the order the screen
/// draws it: the rows, when the step changed both them and the footer (an `o` opens a line and
/// enters INSERT), then the footer or whatever [`vim_seen`] gives. The footer alone can read like
/// the footer before it (the NORMAL footer "manual mode on" is also the start of the empty draft's
/// footer "manual mode on · ? for shortcuts").
fn vim_all_seen(step: &Json, before: Option<&Json>) -> Vec<VimSeen> {
    let seen = vim_seen(step, before);
    let mut all = Vec::new();
    if let (VimSeen::Footer(_) | VimSeen::Left(_), Some(before)) = (&seen, before) {
        let rows = vim_drawn_rows(step, before);
        if !rows.is_empty() {
            all.push(VimSeen::Rows(rows));
        }
    }
    all.push(seen);
    all
}

/// The waits that prove the keys of a step were handled: one for each of [`vim_all_seen`], the
/// last one under `label`, where the snapshot of the step is taken.
fn vim_waits(label: &str, step: &Json, before: Option<&Json>) -> Vec<Step> {
    let all = vim_all_seen(step, before);
    let last = all.len() - 1;
    all.iter()
        .enumerate()
        .map(|(at, seen)| {
            let name = match at == last {
                true => label.to_owned(),
                false => format!("{label} drawn {at}"),
            };
            match seen {
                VimSeen::Footer(footer) => wait_for(&name, footer),
                VimSeen::Left(indicator) => wait_gone(&name, indicator),
                VimSeen::Rows(rows) => wait_for_rows(&name, rows, 40),
                VimSeen::Inverse(row, column) => wait_for_inverse(&name, *row, *column),
                VimSeen::Plain(row, column) => wait_for_not_inverse(&name, *row, *column),
            }
        })
        .collect()
}

/// A recorded step of a Vim case: its mode, its rows as (screen row, text) down to the footer and
/// its inverse runs as (row, first column, column after the last).
fn recorded_vim_step(
    mode: &str,
    rows: &[(usize, &str)],
    inverse: &[(usize, usize, usize)],
) -> Json {
    let rows: Vec<String> = rows
        .iter()
        .map(|(at, text)| {
            format!(
                "{}: {}",
                common::json::quote(&at.to_string()),
                common::json::quote(text)
            )
        })
        .collect();
    let inverse: Vec<String> = inverse
        .iter()
        .map(|(row, start, end)| format!("[{row}, {start}, {end}]"))
        .collect();
    Json::parse(&format!(
        r#"{{"mode": {}, "rows": {{{}}}, "inverse": [{}]}}"#,
        common::json::quote(mode),
        rows.join(", "),
        inverse.join(", ")
    ))
}

const RULE: &str = "────────────────────────────────────────────────────────────────────────";

#[test]
fn vim_first_step_waits_for_its_footer() {
    let start = recorded_vim_step(
        "INSERT",
        &[
            (36, RULE),
            (37, "❯"),
            (38, RULE),
            (39, "  -- INSERT -- ⏸ manual mode on · ← for agents"),
        ],
        &[(37, 2, 3)],
    );
    assert_eq!(
        vim_seen(&start, None),
        VimSeen::Footer("  -- INSERT -- ⏸ manual mode on".into())
    );
}

#[test]
fn vim_typed_text_waits_for_the_draft_row_it_drew() {
    let footer = "  -- INSERT -- ⏸ manual mode on";
    let start = recorded_vim_step(
        "INSERT",
        &[(36, RULE), (37, "❯"), (38, RULE), (39, footer)],
        &[(37, 2, 3)],
    );
    let typed = recorded_vim_step(
        "INSERT",
        &[
            (36, RULE),
            (37, "❯\u{a0}draft words gamma"),
            (38, RULE),
            (39, footer),
        ],
        &[(37, 19, 20)],
    );
    assert_eq!(
        vim_seen(&typed, Some(&start)),
        VimSeen::Rows(vec![
            (37, "❯\u{a0}draft words gamma".into()),
            (38, RULE.into())
        ])
    );
}

#[test]
fn vim_put_waits_for_the_draft_row_it_changed_though_the_footer_stays() {
    let footer = "  ⏸ manual mode on";
    let yanked = recorded_vim_step(
        "NORMAL",
        &[
            (36, RULE),
            (37, "❯\u{a0}draft words"),
            (38, RULE),
            (39, footer),
        ],
        &[(37, 8, 9)],
    );
    let put = recorded_vim_step(
        "NORMAL",
        &[
            (36, RULE),
            (37, "❯\u{a0}draft wwordsords"),
            (38, RULE),
            (39, footer),
        ],
        &[(37, 13, 14)],
    );
    assert_eq!(
        vim_seen(&put, Some(&yanked)),
        VimSeen::Rows(vec![
            (37, "❯\u{a0}draft wwordsords".into()),
            (38, RULE.into())
        ])
    );
}

#[test]
fn vim_emptied_draft_waits_for_the_prompt_row_as_the_screen_draws_it() {
    let footer = "  -- INSERT -- ⏸ manual mode on";
    let typed = recorded_vim_step(
        "INSERT",
        &[(36, RULE), (37, "❯\u{a0}draft"), (38, RULE), (39, footer)],
        &[(37, 8, 9)],
    );
    let emptied = recorded_vim_step(
        "INSERT",
        &[(36, RULE), (37, "❯"), (38, RULE), (39, footer)],
        &[(37, 2, 3)],
    );
    assert_eq!(
        vim_seen(&emptied, Some(&typed)),
        VimSeen::Rows(vec![(37, "❯\u{a0}".into()), (38, RULE.into())])
    );
}

#[test]
fn vim_line_put_waits_for_the_rows_the_draft_moved_to() {
    let footer = "  ⏸ manual mode on";
    let one = recorded_vim_step(
        "NORMAL",
        &[
            (36, RULE),
            (37, "❯\u{a0}draft words"),
            (38, RULE),
            (39, footer),
        ],
        &[(37, 13, 14)],
    );
    let two = recorded_vim_step(
        "NORMAL",
        &[
            (35, RULE),
            (36, "❯\u{a0}draft words"),
            (37, "  draft words"),
            (38, RULE),
            (39, footer),
        ],
        &[(37, 2, 3)],
    );
    assert_eq!(
        vim_seen(&two, Some(&one)),
        VimSeen::Rows(vec![
            (35, RULE.into()),
            (36, "❯\u{a0}draft words".into()),
            (37, "  draft words".into()),
            (38, RULE.into())
        ])
    );
}

/// The screen Ryuzi draws for a recorded Vim step, one line a row: the draft's rows as the screen
/// draws them and the footer as [`vim_footer`] gives it, the rows the recording does not list
/// blank.
fn vim_screen(step: &Json) -> Vec<String> {
    let Json::Object(rows) = &step["rows"] else {
        panic!("no rows")
    };
    let mut lines = vec![String::new(); 40];
    for (index, (at, text)) in rows.iter().enumerate() {
        lines[at.parse::<usize>().unwrap()] = match index + 1 == rows.len() {
            true => vim_footer(text.str()),
            false => drawn_prompt_row(text.str())
                .trim_end_matches(' ')
                .to_owned(),
        };
    }
    lines
}

/// Whether the wait for `seen` is satisfied by the screen of the recorded step `shown`.
fn vim_seen_on(seen: &VimSeen, shown: &Json) -> bool {
    let (screen, cells) = (vim_screen(shown).join("\n"), vim_cells(shown));
    match seen {
        VimSeen::Footer(footer) => screen.contains(footer.as_str()),
        VimSeen::Left(indicator) => !screen.contains(indicator.as_str()),
        VimSeen::Rows(rows) => screen.contains(&common::shell::rows_text(rows, 40)),
        VimSeen::Inverse(row, column) => cells.contains(&(*row, *column)),
        VimSeen::Plain(row, column) => !cells.contains(&(*row, *column)),
    }
}

#[test]
fn vim_line_put_repeat_waits_for_a_frame_the_one_before_it_does_not_show() {
    // `.` puts two lines more: the draft grows from five to seven rows and each row moves up two
    // (fixtures/terminal/vim-registers-and-repeat-120x40.json, lines, k11 and k12), so the rows
    // that changed, 29 to 33, read like rows 31 to 35 of the frame before.
    let footer = "  ⏸ manual mode on";
    let notice = "  ⚠ Pre-filled prompt · review before pressing Enter";
    let five = recorded_vim_step(
        "NORMAL",
        &[
            (31, RULE),
            (32, "❯\u{a0}alpha"),
            (33, "  beta"),
            (34, "  alpha"),
            (35, "  alpha"),
            (36, "  gamma"),
            (37, RULE),
            (38, notice),
            (39, footer),
        ],
        &[(34, 2, 3)],
    );
    let seven = recorded_vim_step(
        "NORMAL",
        &[
            (29, RULE),
            (30, "❯\u{a0}alpha"),
            (31, "  beta"),
            (32, "  alpha"),
            (33, "  alpha"),
            (34, "  alpha"),
            (35, "  alpha"),
            (36, "  gamma"),
            (37, RULE),
            (38, notice),
            (39, footer),
        ],
        &[(33, 2, 3)],
    );
    let seen = vim_all_seen(&seven, Some(&five));
    assert!(
        !seen.iter().all(|seen| vim_seen_on(seen, &five)),
        "the frame before shows what the step waits for: {seen:?}"
    );
    assert!(seen.iter().all(|seen| vim_seen_on(seen, &seven)));
}

#[test]
fn vim_step_that_changes_the_footer_and_the_rows_waits_for_both() {
    // fixtures/terminal/vim-registers-and-repeat-120x40.json, objcount2, k10: `.` puts X in an
    // empty draft, whose footer "manual mode on · ? for shortcuts" starts with the new one.
    let empty = recorded_vim_step(
        "NORMAL",
        &[
            (36, RULE),
            (37, "❯"),
            (38, RULE),
            (39, "  ⏸ manual mode on · ? for shortcuts"),
        ],
        &[(37, 2, 3)],
    );
    let put = recorded_vim_step(
        "NORMAL",
        &[
            (36, RULE),
            (37, "❯\u{a0}X"),
            (38, RULE),
            (39, "  ⏸ manual mode on"),
        ],
        &[(37, 2, 3)],
    );
    assert_eq!(
        vim_all_seen(&put, Some(&empty)),
        [
            VimSeen::Rows(vec![(37, "❯\u{a0}X".into()), (38, RULE.into())]),
            VimSeen::Footer("  ⏸ manual mode on".into())
        ]
    );
    let labels: Vec<String> = vim_waits("put", &put, Some(&empty))
        .iter()
        .map(Step::label)
        .collect();
    assert_eq!(labels, ["put drawn 0", "put"]);
}

/// Calls `visit` with each recorded Vim step that lists rows: its name (fixture, case, step) and
/// the step before it, none at the start of a case or after a step that lists no rows.
fn each_vim_step(mut visit: impl FnMut(&str, &Json, Option<&Json>)) {
    for file in [
        "vim-modes",
        "vim-motions",
        "vim-operators",
        "vim-registers-and-repeat",
        "vim-text-objects",
        "vim-turn-keys",
    ] {
        let fixture = common::fixture(&format!("terminal/{file}-120x40.json"));
        let Json::Object(cases) = &fixture["expected"]["cases"] else {
            panic!("{file}: cases")
        };
        for (name, case) in cases {
            let mut before: Option<&Json> = None;
            for step in case["steps"].array() {
                if step.get("rows").is_none() {
                    before = None;
                    continue;
                }
                visit(
                    &format!("{file}, {name}, {}", step["after"].str()),
                    step,
                    before,
                );
                before = Some(step);
            }
        }
    }
}

#[test]
fn every_recorded_vim_step_waits_for_what_the_frame_before_it_does_not_show() {
    let mut checked = 0;
    each_vim_step(|name, step, before| {
        let Some(before) = before else { return };
        let same = vim_screen(step) == vim_screen(before)
            && vim_cells(step) == vim_cells(before)
            && vim_mode(step) == vim_mode(before);
        if same {
            return;
        }
        checked += 1;
        let seen = vim_all_seen(step, Some(before));
        assert!(
            !seen.iter().all(|seen| vim_seen_on(seen, before)),
            "{name}: the frame before it shows what it waits for: {seen:?}"
        );
    });
    assert!(checked > 1000, "{checked} steps checked");
}

#[test]
fn every_recorded_vim_step_waits_for_what_its_own_frame_shows() {
    let mut checked = 0;
    each_vim_step(|name, step, before| {
        checked += 1;
        let seen = vim_all_seen(step, before);
        assert!(
            seen.iter().all(|seen| vim_seen_on(seen, step)),
            "{name}: its own frame does not show what it waits for: {seen:?}"
        );
    });
    assert!(checked > 1000, "{checked} steps checked");
}

#[test]
fn vim_motion_waits_for_the_cell_the_cursor_moved_to() {
    let rows = [
        (36, RULE),
        (37, "❯\u{a0}draft words"),
        (38, RULE),
        (39, "  ⏸ manual mode on"),
    ];
    let at_end = recorded_vim_step("NORMAL", &rows, &[(37, 13, 14)]);
    let back = recorded_vim_step("NORMAL", &rows, &[(37, 8, 9)]);
    assert_eq!(vim_seen(&back, Some(&at_end)), VimSeen::Inverse(37, 8));
}

#[test]
fn vim_shrunk_selection_waits_for_the_cell_it_left() {
    let rows = [
        (33, RULE),
        (34, "❯\u{a0}one"),
        (35, "  two"),
        (36, "  three"),
        (37, RULE),
        (38, "  -- VISUAL -- ⏸ manual mode on"),
    ];
    let three = recorded_vim_step("VISUAL", &rows, &[(34, 2, 26), (35, 2, 5), (36, 2, 18)]);
    let two = recorded_vim_step("VISUAL", &rows, &[(34, 2, 26), (35, 2, 5)]);
    assert_eq!(vim_seen(&two, Some(&three)), VimSeen::Plain(36, 17));
}

#[test]
fn vim_mode_change_waits_for_the_footer_or_the_end_of_the_indicator() {
    let draft = "❯\u{a0}draft words";
    let insert = recorded_vim_step(
        "INSERT",
        &[
            (36, RULE),
            (37, draft),
            (38, RULE),
            (39, "  -- INSERT -- ⏸ manual mode on"),
        ],
        &[(37, 14, 15)],
    );
    let normal = recorded_vim_step(
        "NORMAL",
        &[
            (36, RULE),
            (37, draft),
            (38, RULE),
            (39, "  ⏸ manual mode on"),
        ],
        &[(37, 13, 14)],
    );
    let visual = recorded_vim_step(
        "VISUAL",
        &[
            (36, RULE),
            (37, draft),
            (38, RULE),
            (39, "  -- VISUAL -- ⏸ manual mode on"),
        ],
        &[(37, 13, 14)],
    );
    assert_eq!(
        vim_seen(&normal, Some(&insert)),
        VimSeen::Left("-- INSERT --".into())
    );
    assert_eq!(
        vim_seen(&visual, Some(&normal)),
        VimSeen::Footer("  -- VISUAL -- ⏸ manual mode on".into())
    );
}

#[test]
fn vim_key_that_draws_nothing_waits_for_the_footer_it_shows() {
    let rows = [
        (36, RULE),
        (37, "❯\u{a0}draft words"),
        (38, RULE),
        (39, "  ⏸ manual mode on"),
    ];
    let before = recorded_vim_step("NORMAL", &rows, &[(37, 8, 9)]);
    let pending = recorded_vim_step("NORMAL", &rows, &[(37, 8, 9)]);
    assert_eq!(
        vim_seen(&pending, Some(&before)),
        VimSeen::Footer("  ⏸ manual mode on".into())
    );
}

/// The keys of a recorded step as steps labelled `label`: its text in one write, a key, or keys
/// `gap_ms` apart (a recorded pair's gap, moved off the remap window's edge by the caller).
fn vim_keys(label: &str, step: &Json, gap_ms: Option<u64>) -> Step {
    let pressed = step["keys"].str();
    if let Some(typed) = pressed.strip_prefix("text ") {
        return text(label, Json::parse(typed).str());
    }
    let names: Vec<&str> = pressed.split(", ").collect();
    match gap_ms {
        Some(gap) => keys_apart(label, &names, gap),
        None => keys(label, &names),
    }
}

/// Launches with the settings of the recorded case `name`, presses each step's keys, waits for
/// the footer row it recorded, and compares the rows from the rule above the draft to the footer
/// and the inverse cells among them. `idle_ms` waits before each step, as the recording did,
/// where a remap could join two steps' keys; `gap` maps a recorded pair's gap to the one sent.
fn replay_vim_case(name: &str, idle_ms: u64, gap: impl Fn(u64) -> u64) {
    let fixture = common::fixture("terminal/vim-modes-120x40.json");
    let case = &fixture["expected"]["cases"][name];
    let recorded = vim_case(&fixture, name);
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(&case["settings"].to_text());
    let mut steps = vec![composer()];
    let mut earlier: Option<&Json> = None;
    for step in &recorded {
        let label = step["after"].str();
        if label != "start" {
            if idle_ms > 0 {
                steps.push(sleep(&format!("idle-{label}"), idle_ms));
            }
            let recorded_gap = step
                .get("gapsMs")
                .map(|gaps| gap(gaps.array()[0].integer() as u64));
            steps.push(vim_keys(&format!("keys-{label}"), step, recorded_gap));
        }
        steps.extend(vim_waits(label, step, earlier));
        earlier = Some(step);
    }
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = probe.launch(&workspace, (120, 40), &steps);
    for step in &recorded {
        let label = step["after"].str();
        let context = format!("{name}: {label}");
        let screen = capture.screen(label);
        let Json::Object(rows) = &step["rows"] else {
            panic!("no rows")
        };
        let listed: Vec<usize> = rows.iter().map(|(at, _)| at.parse().unwrap()).collect();
        let (first, footer) = (listed[0], *listed.last().unwrap());
        for (at, text) in rows {
            let at: usize = at.parse().unwrap();
            let shown = row(screen, at).replace('\u{a0}', " ");
            let want = text.str().replace('\u{a0}', " ");
            if at == footer {
                assert_eq!(vim_footer(&shown), vim_footer(&want), "{context}: footer");
            } else {
                assert_eq!(shown.trim_end(), want, "{context}: row {at}");
            }
        }
        let want: Vec<(usize, usize, usize)> = step["inverse"]
            .array()
            .iter()
            .map(|run| {
                let at = |i: usize| run.array()[i].integer() as usize;
                (at(0), at(1), at(2))
            })
            .collect();
        let drawn: Vec<_> = inverse_runs(screen)
            .into_iter()
            .filter(|(at, ..)| (first..footer).contains(at))
            .collect();
        assert_eq!(drawn, want, "{context}: inverse cells");
    }
    assert_eq!(capture.exit_code(), 0, "{name}");
}

/// fixtures/terminal/vim-modes-120x40.json, modes-single: with editorMode vim the draft starts in
/// INSERT; Esc, i I a A o O, v V and their changes and exits move the drawn cursor, the
/// selection and the footer's indicator as recorded.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_modes_on_one_line_follow_the_recording() {
    replay_vim_case("modes-single", 0, |gap| gap);
}

/// fixtures/terminal/vim-modes-120x40.json, modes-empty: on an empty draft NORMAL shows the
/// shortcuts hint, Esc repeated arms nothing, and VISUAL draws no inverse cell.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_modes_on_an_empty_draft_follow_the_recording() {
    replay_vim_case("modes-empty", 0, |gap| gap);
}

/// fixtures/terminal/vim-modes-120x40.json, modes-multiline: I A o O V v and i on the middle
/// line of three.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_modes_on_three_lines_follow_the_recording() {
    replay_vim_case("modes-multiline", 0, |gap| gap);
}

/// fixtures/terminal/vim-modes-120x40.json, remap-jj: jj remaps to Esc within 1000 ms and types
/// both keys after it. The recorded gaps of 901 and 1108 ms are sent 600 and 1400 ms apart, off
/// the window's edge, which the unit replay checks at the recorded gaps; each step waits the
/// recording's 1500 ms first.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn jj_remaps_to_esc_within_its_window() {
    replay_vim_case("remap-jj", 1500, |gap| match gap {
        800..=999 => 600,
        1000..=1200 => 1400,
        gap => gap,
    });
}

/// The rejected keys and targets stay literal. The full-width pair, NFC equivalent and
/// mixed-case <Esc> target enter NORMAL as recorded in vim-modes-120x40.json.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_remap_filter_follows_the_recording() {
    replay_vim_case("remap-invalid", 1500, |gap| gap);
    replay_vim_case("remap-wide", 1500, |gap| gap);
    replay_vim_case("remap-nfd", 1500, |gap| gap);
}

/// fixtures/terminal/vim-modes-120x40.json, literal cases: with editorMode normal, absent
/// or emacs, Vim's keys and a jj remap are typed and no indicator shows. Each step waits
/// the recording's 1500 ms first, so its two Esc presses stay out of the clearing window.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn other_editor_modes_type_vim_keys() {
    replay_vim_case("literal-normal", 1500, |gap| gap);
    replay_vim_case("literal-absent", 1500, |gap| gap);
    replay_vim_case("literal-invalid", 1500, |gap| gap);
}

/// fixtures/terminal/vim-modes-120x40.json, modes-classic: the classic renderer draws the same
/// indicator before the mode label and VISUAL LINE's cells.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_modes_in_the_classic_renderer_follow_the_recording() {
    replay_vim_case("modes-classic", 0, |gap| gap);
}

/// Launches with the settings and `--prefill` text of the recorded case `name` of
/// fixtures/terminal/vim-motions-120x40.json, presses each step's keys (a sequence 40 ms apart, as
/// recorded), waits for what they drew ([`vim_seen`]), and compares the rows from the rule above
/// the draft to the footer and the inverse cells among them. A sent prompt waits for the mock
/// Provider's reply first.
fn replay_motion_case(name: &str) {
    replay_vim_keys(&common::fixture("terminal/vim-motions-120x40.json"), name);
}

/// Replays the recorded case `name` of `fixture` for [`replay_motion_case`] and the replays of the
/// other Vim fixtures: each step's keys, then the wait for what they drew, which the snapshot of the
/// step needs; a key that is handled late on a busy machine would else be read before it acted.
fn replay_vim_keys(fixture: &Json, name: &str) {
    let case = &fixture["expected"]["cases"][name];
    let recorded = vim_case(fixture, name);
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(&case["settings"].to_text());
    let mock = MockProvider::start(&probe.dir("mock"), "ok");
    let mut steps = vec![composer()];
    let mut previous = None;
    for step in &recorded {
        let label = step["after"].str();
        if label != "start" {
            let mut typed: Option<String> = None;
            for (index, part) in step["keys"].str().split(" | ").enumerate() {
                let part_label = format!("keys-{label}-{index}");
                // Enter after typed text with no backslash at its end sends it.
                let sends = typed.take().is_some_and(|text| !text.ends_with('\\'));
                if part == "Enter" && sends {
                    steps.push(keys(&part_label, &["Enter"]));
                    steps.push(wait_for(&format!("reply-{label}"), "● ok"));
                } else if let Some(text_part) = part.strip_prefix("text ") {
                    let text_part = Json::parse(text_part).str().to_owned();
                    steps.push(text(&part_label, &text_part));
                    typed = Some(text_part);
                } else {
                    let names: Vec<&str> = part.split(", ").collect();
                    steps.push(keys_apart(&part_label, &names, 40));
                }
            }
        }
        steps.extend(vim_waits(label, step, previous));
        previous = Some(step);
    }
    // The idle Vim Turn cases record a final Enter after the last draft snapshot.
    if case.get("requests").is_some() {
        steps.push(keys("submit-draft", &["Enter"]));
        steps.push(wait_for("draft-reply", "● ok"));
    }
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let mut args = Vec::new();
    if let Some(prefill) = case.get("prefill") {
        args = vec!["--prefill", prefill.str()];
    }
    let capture = probe.launch_with(
        &args,
        &workspace,
        (120, 40),
        &steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".into()),
        ],
    );
    for step in &recorded {
        let label = step["after"].str();
        let context = format!("{name}: {label}");
        let screen = capture.screen(label);
        let Json::Object(rows) = &step["rows"] else {
            panic!("no rows")
        };
        let listed: Vec<usize> = rows.iter().map(|(at, _)| at.parse().unwrap()).collect();
        let (first, footer) = (listed[0], *listed.last().unwrap());
        for (at, text) in rows {
            let at: usize = at.parse().unwrap();
            let shown = row(screen, at).replace('\u{a0}', " ");
            let want = text.str().replace('\u{a0}', " ");
            if at == footer {
                assert_eq!(vim_footer(&shown), vim_footer(&want), "{context}: footer");
            } else {
                assert_eq!(shown.trim_end(), want, "{context}: row {at}");
            }
        }
        let want: Vec<(usize, usize, usize)> = step["inverse"]
            .array()
            .iter()
            .map(|run| {
                let at = |i: usize| run.array()[i].integer() as usize;
                (at(0), at(1), at(2))
            })
            .collect();
        let drawn: Vec<_> = inverse_runs(screen)
            .into_iter()
            .filter(|(at, ..)| (first + 1..footer).contains(at))
            .collect();
        assert_eq!(drawn, want, "{context}: inverse cells");
    }
    assert_eq!(capture.exit_code(), 0, "{name}");
    if let Some(requests) = case.get("requests") {
        let [request] = requests.array() else {
            panic!("{name}: expected one idle submission");
        };
        assert_eq!(sent_prompts(&mock), request.strings(), "{name}: sent draft");
    }
}

/// fixtures/terminal/vim-motions-120x40.json, words: w b e W B E, 0 ^ $, h l, Space and
/// Backspace across lines, counts up to the cap, % and the arrows in NORMAL.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_word_and_line_motions_follow_the_recording() {
    replay_motion_case("words");
}

/// fixtures/terminal/vim-motions-120x40.json, lines: j and k keep their column over shorter
/// and empty lines and after $; G and gg with counts; Up and Down; j and k at the edges.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_j_and_k_keep_their_column_as_recorded() {
    replay_motion_case("lines");
}

/// fixtures/terminal/vim-motions-120x40.json, wrap: gj and gk move by drawn row on a line
/// wider than the draft, and aim for the kept column only between whole lines.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_gj_and_gk_move_by_drawn_row_as_recorded() {
    replay_motion_case("wrap");
}

/// fixtures/terminal/vim-motions-120x40.json, find: f F t T with counts, ; and , and finds
/// ended by Esc, Backspace and Left.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_finds_and_repeats_follow_the_recording() {
    replay_motion_case("find");
}

/// fixtures/terminal/vim-motions-120x40.json, visual: motions extend VISUAL and VISUAL LINE
/// from the anchor, and Esc ends a waiting command before the mode.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_visual_motions_follow_the_recording() {
    replay_motion_case("visual");
}

/// fixtures/terminal/vim-motions-120x40.json, tab: a tab drawn to its stop with the cursor
/// after it, and combining marks at a line's end.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_motions_over_tabs_and_marks_follow_the_recording() {
    replay_motion_case("tab");
}

/// fixtures/terminal/vim-motions-120x40.json, history: k on the first line and j on the last
/// recall the history.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_k_and_j_at_the_edges_recall_the_history() {
    replay_motion_case("history");
}

/// fixtures/terminal/vim-motions-120x40.json, vline: h, Space, Backspace, gj, gk, % and a find
/// in VISUAL LINE, and a count, g and find cancelled there, before and after the cancelling key.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_visual_line_motions_follow_the_recording() {
    replay_motion_case("vline");
}

/// fixtures/terminal/vim-motions-120x40.json, vcount: a counted character, word, find and line
/// motion in VISUAL, and a count, g and finds cancelled there, before and after the cancelling key.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_counted_visual_motions_follow_the_recording() {
    replay_motion_case("vcount");
}

/// fixtures/terminal/vim-motions-120x40.json, ncount: counted Backspace, ^ and $ in NORMAL, and
/// a count, g and finds cancelled there, before and after the cancelling key.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_counted_normal_motions_follow_the_recording() {
    replay_motion_case("ncount");
}

fn replay_emoji(name: &str) {
    let fixture = common::fixture("terminal/emoji-completion-120x40.json");
    let case = &fixture["expected"]["cases"][name];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(&case["settings"].to_text());
    let mut steps = vec![composer()];
    let mut previous = "";
    for step in case["steps"].array() {
        let label = step["after"].str();
        let action = format!("input-{label}");
        steps.push(if let Some(input) = step.get("text") {
            text(&action, input.str())
        } else {
            keys(&action, &[step["keys"][0].str()])
        });
        let draft = step["draft"].str();
        steps.push(if draft == "❯" {
            wait_gone(label, previous)
        } else if label == "esc" && name == "enabled" {
            wait_gone(label, ":smirk:")
        } else if label == "down" && name == "enabled" {
            wait_for(label, "❯ 😏")
        } else {
            wait_for(label, draft.trim_start_matches('❯').trim())
        });
        previous = draft.trim_start_matches('❯').trim();
    }
    steps.extend(exit_steps());
    let capture = probe.launch(&workspace, (120, 40), &steps);
    for step in case["steps"].array() {
        let label = step["after"].str();
        let screen = capture.screen(label);
        let menu: Vec<_> = (31..36)
            .map(|i| row(screen, i).trim_end().to_owned())
            .filter(|r| r.ends_with(':'))
            .collect();
        assert_eq!(menu, step["menu"].strings(), "{name} {label}");
        assert_eq!(
            row(screen, 37).trim_end().replace('\u{a0}', " "),
            step["draft"].str().replace('\u{a0}', " "),
            "{name} {label}"
        );
        assert_drawn_cursor(screen, 37, step["cursor"].integer() as usize, label);
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn emoji_completion() {
    replay_emoji("enabled");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn emoji_completion_disabled() {
    replay_emoji("disabled");
}

/// Replay each key of vim-operators-120x40.json, including intermediate commands.
fn replay_operator(name: &str) {
    replay_vim_keys(&common::fixture("terminal/vim-operators-120x40.json"), name);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_word_follow_the_recording() {
    replay_operator("word");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_counts_follow_the_recording() {
    replay_operator("counts");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_find_follow_the_recording() {
    replay_operator("find");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_double_follow_the_recording() {
    replay_operator("double");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_lines_follow_the_recording() {
    replay_operator("lines");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_logical_follow_the_recording() {
    replay_operator("logical");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_goto_follow_the_recording() {
    replay_operator("goto");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_screen_follow_the_recording() {
    replay_operator("screen");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_indent_follow_the_recording() {
    replay_operator("indent");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_chars_follow_the_recording() {
    replay_operator("chars");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_tails_follow_the_recording() {
    replay_operator("tails");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_visual_follow_the_recording() {
    replay_operator("visual");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_vline_follow_the_recording() {
    replay_operator("vline");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_replace_follow_the_recording() {
    replay_operator("replace");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_extras_follow_the_recording() {
    replay_operator("extras");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_forced_follow_the_recording() {
    replay_operator("forced");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_operators_back_follow_the_recording() {
    replay_operator("back");
}

/// Replay each key of vim-text-objects-120x40.json, including waiting and cancelled scopes.
fn replay_text_object(name: &str) {
    replay_vim_keys(
        &common::fixture("terminal/vim-text-objects-120x40.json"),
        name,
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_word_follow_the_recording() {
    replay_text_object("word");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_blank_follow_the_recording() {
    replay_text_object("blank");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_bigword_follow_the_recording() {
    replay_text_object("bigword");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_parens_follow_the_recording() {
    replay_text_object("parens");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_brackets_follow_the_recording() {
    replay_text_object("brackets");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_quotes_follow_the_recording() {
    replay_text_object("quotes");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_missing_follow_the_recording() {
    replay_text_object("missing");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_emptydraft_follow_the_recording() {
    replay_text_object("emptydraft");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_nested_follow_the_recording() {
    replay_text_object("nested");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_visual_follow_the_recording() {
    replay_text_object("visual");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_cancel_follow_the_recording() {
    replay_text_object("cancel");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_counts_follow_the_recording() {
    replay_text_object("counts");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_text_objects_vcancel_follow_the_recording() {
    replay_text_object("vcancel");
}

/// Replay each key of vim-registers-and-repeat-120x40.json: p and P, `.`, `u` and cancelled
/// commands.
fn replay_register(name: &str) {
    replay_vim_keys(
        &common::fixture("terminal/vim-registers-and-repeat-120x40.json"),
        name,
    );
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_empty_follow_the_recording() {
    replay_register("empty");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_chars_follow_the_recording() {
    replay_register("chars");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_lines_follow_the_recording() {
    replay_register("lines");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_multi_follow_the_recording() {
    replay_register("multi");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_visual_follow_the_recording() {
    replay_register("visual");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_insert_follow_the_recording() {
    replay_register("insert");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_delete_follow_the_recording() {
    replay_register("delete");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_objects_follow_the_recording() {
    replay_register("objects");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_replace_follow_the_recording() {
    replay_register("replace");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_indent_follow_the_recording() {
    replay_register("indent");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_join_follow_the_recording() {
    replay_register("join");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_vops_follow_the_recording() {
    replay_register("vops");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_misc_follow_the_recording() {
    replay_register("misc");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_cancel_follow_the_recording() {
    replay_register("cancel");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_delete2_follow_the_recording() {
    replay_register("delete2");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_join2_follow_the_recording() {
    replay_register("join2");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_indent2_follow_the_recording() {
    replay_register("indent2");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_joincount_follow_the_recording() {
    replay_register("joincount");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_objcount_follow_the_recording() {
    replay_register("objcount");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_registers_objcount2_follow_the_recording() {
    replay_register("objcount2");
}

/// The idle cases of fixtures/terminal/vim-turn-keys-120x40.json: Ctrl+W kills `gamma` and `yiw`
/// yanks `words` (or `yy` the line), then one key, then Esc, `$p`, `a`, Ctrl+Y and Esc show both
/// buffers again.
fn replay_turn_keys(names: &[&str]) {
    let fixture = common::fixture("terminal/vim-turn-keys-120x40.json");
    for name in names {
        replay_vim_keys(&fixture, name);
    }
}

/// Ctrl+Y in INSERT and NORMAL puts the kill buffer and `p` and `P` the register, after a word
/// and after a line yank.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_ctrl_y_and_puts_use_their_own_buffers_as_recorded() {
    replay_turn_keys(&[
        "yiw-insert",
        "yiw-normal",
        "yiw-put",
        "yiw-put-before",
        "yy-insert",
        "yy-normal",
        "yy-put",
        "yy-put-before",
    ]);
}

/// Ctrl+Y in VISUAL and VISUAL LINE returns to NORMAL without a put.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn vim_ctrl_y_leaves_visual_modes_as_recorded() {
    replay_turn_keys(&["yiw-visual", "yiw-vline", "yy-visual", "yy-vline"]);
}

/// fixtures/terminal/hidden-characters-120x40.json: a paste of a zero-width space, a no-break
/// space and a tab between letters, sent, answered after a `cat` of the same text, with
/// RYUZI_SHOW_HIDDEN_CHARACTERS unset, 1 and 0. The draft draws no marker in any case; the
/// reply reveals the zero-width space as an inverse `<U+200B>` only with 1. Enter removes the
/// U+200B from the prompt (R78): the `key-send` notice row, the echo and the request show it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn hidden_characters_follow_the_variable_as_recorded() {
    let fixture = common::fixture("terminal/hidden-characters-120x40.json");
    let sample = fixture["steps"][0]["paste"].str();
    for setting in ["unset", "1", "0"] {
        let recorded = &fixture["cases"][setting];
        let probe = Probe::new();
        let workspace = probe.dir("ws");
        probe.seed_profile(&[&workspace]);
        fs::write(
            workspace.join("sample.txt"),
            fixture["steps"][3]["fileContents"].str(),
        )
        .unwrap();
        fs::create_dir_all(workspace.join(".ryuzi")).unwrap();
        fs::write(
            workspace.join(".ryuzi").join("settings.local.json"),
            "{\"permissions\":{\"allow\":[\"Bash(cat sample.txt)\"]}}",
        )
        .unwrap();
        let dir = probe.dir("mock");
        let call = dir.join("call.sse");
        let input = format!("{{\"command\":\"{}\"}}", fixture["steps"][3]["Bash"].str());
        fs::write(
            &call,
            common::mock::tool_use_script("msg_hidden_1", "toolu_hidden", "Bash", &input),
        )
        .unwrap();
        let answer = dir.join("answer.sse");
        let reply = fixture["steps"][4]["reply"].str();
        fs::write(&answer, common::mock::text_script("msg_hidden_2", reply)).unwrap();
        let mock = MockProvider::start_with(
            &dir,
            &[
                "--target-tools",
                "--queue-events",
                &call.display().to_string(),
                "--queue-events",
                &answer.display().to_string(),
            ],
        );
        let mut steps = vec![composer(), paste("draft", sample), wait_for("ready", "Elm")];
        // The notice of what Enter removed, drawn a little after the key on a busy machine.
        let notice = recorded["key-send"]["rows"]["35"].str().to_owned();
        steps.extend(drawn_after(
            keys("send", &["Enter"]),
            &[(35, notice)],
            None,
            40,
        ));
        steps.push(wait_for("reply", "Elm Done"));
        steps.extend(common::shell::exit_by_ctrl_c_twice());
        let mut env = vec![
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".into()),
        ];
        if setting != "unset" {
            env.push(("RYUZI_SHOW_HIDDEN_CHARACTERS", setting.into()));
        }
        let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &env);
        let context = format!("setting {setting}");

        let ready = capture.screen("ready");
        let draft = &recorded["ready"];
        assert_eq!(
            row(ready, 37),
            draft["rows"]["37"].str(),
            "{context}: draft"
        );
        assert_eq!(
            inverse_runs(ready),
            [(37, 20, 21)],
            "{context}: draft cursor"
        );
        assert_cursor(ready, &draft["cursor"], &context);
        // Enter removed the U+200B from the prompt and says so on the notice row (R78).
        assert_eq!(
            row(capture.screen("send"), 35),
            recorded["key-send"]["rows"]["35"].str(),
            "{context}: notice row"
        );

        let shown = capture.screen("reply");
        let answered = &recorded["reply"];
        // The comparator's composer shows its announcement of auto permission mode at rows 5 to 8
        // (the fixture's `composer` rows). Ryuzi does not show it (auto mode is out of the first
        // release), so its transcript sits exactly this many rows higher: recorded row 10 at 6,
        // 12 at 8 and 14 at 10. The rows from the composer's down are not moved.
        const ANNOUNCEMENT_ROWS: usize = 4;
        for at in 5..5 + ANNOUNCEMENT_ROWS {
            assert!(
                recorded["composer"]["rows"].get(&at.to_string()).is_some(),
                "{context}: announcement row {at} recorded"
            );
        }
        let moved = |at: usize| if at < 35 { at - ANNOUNCEMENT_ROWS } else { at };
        assert_eq!(
            row(shown, moved(14)),
            answered["rows"]["14"].str(),
            "{context}: reply row {}",
            moved(14)
        );
        // The echo of the prompt, which lost its U+200B on Enter.
        assert_eq!(
            row(shown, moved(10)),
            answered["rows"]["10"].str(),
            "{context}: echo row {}",
            moved(10)
        );
        // Row 12 is the grouped call's row: the comparator groups `cat sample.txt` as
        // "  Read 1 file", with no marker text in any case.
        assert_eq!(
            row(shown, moved(12)),
            answered["rows"]["12"].str(),
            "{context}: call row {}",
            moved(12)
        );
        let runs: Vec<(usize, usize, usize)> = answered["inverse"]
            .array()
            .iter()
            .map(|run| {
                (
                    moved(run[0].integer() as usize),
                    run[1].integer() as usize,
                    run[2].integer() as usize,
                )
            })
            .collect();
        assert_eq!(inverse_runs(shown), runs, "{context}: inverse cells");
        assert_cursor(shown, &answered["cursor"], &context);

        // The request: no marker text, no U+200B, the no-break space and the tab's four spaces
        // as recorded.
        let prompts = sent_prompts(&mock);
        let sent = prompts.first().expect("a request");
        assert!(!sent.contains("<U+"), "{context}: request {sent:?}");
        assert_eq!(sent, recorded["request"].str(), "{context}: request");
        assert_eq!(capture.exit_code(), 0, "{context}: exit");
    }
}

/// Compares the console's own cursor of `screen` with a recorded one: hidden, as recorded. Where a
/// hidden cursor rests is where the last write of a frame ended, not a place either shell draws;
/// the cursor a person sees is the composer's drawn cell, compared on its own.
fn assert_cursor(screen: &Json, recorded: &Json, context: &str) {
    assert_eq!(
        screen["cursor"]["visible"].bool(),
        recorded["visible"].bool(),
        "{context}: cursor visible"
    );
}

/// The pre-Enter snapshots of prompt-cleaning-120x40.json whose draft row shows how a character
/// is drawn, not what Enter removes: the display of a draft's hidden characters is R54's, so
/// their draft row and drawn cursor are not compared here (bidi: U+202E drawn as U+FFFD; inline:
/// U+2028 drawn as itself; multi, scripts and joiners: soft hyphen, tags, joiners and selectors
/// drawn in no cell). After scripts' and joiners' Enter the emptied draft row keeps stale cells
/// of those drafts' combining marks, selectors and joiners: a plain draft of the scripts text,
/// never cleaned, leaves them too after Ctrl+C or Enter, so those rows are the renderer's (R54),
/// not the cleaning's.
const CLEANING_DISPLAY_ONLY: [&str; 7] = [
    "bidi-ready",
    "inline-ready",
    "multi-ready",
    "scripts-ready",
    "scripts-enter",
    "joiners-ready",
    "joiners-enter",
];

/// The cases of prompt-cleaning-120x40.json whose transcript rows show how kept joiners,
/// selectors and right-to-left text are drawn (R54), not what Enter removes: their echo rows are
/// not compared, their notice rows and requests are.
const CLEANING_DISPLAY_ONLY_CASES: [&str; 1] = ["scripts"];

/// Replays one case of prompt-cleaning-120x40.json: the recorded actions, then a wait for the
/// reply or the notice its snapshot shows when that is new, under the snapshot's label.
fn replay_cleaning(fixture: &Json, case: &str) -> (Capture, Vec<String>) {
    let recorded = &fixture["cases"][case];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let dir = probe.dir("mock");
    let mut queue = Vec::new();
    let steps_of = fixture["steps"][case].array();
    let replies = steps_of.last().unwrap()["replies"].strings();
    for (at, reply) in replies.iter().enumerate() {
        let path = dir.join(format!("reply-{at}.sse"));
        let script = common::mock::text_script(&format!("msg_clean_{at}"), reply);
        fs::write(&path, script).unwrap();
        queue.push(path.display().to_string());
    }
    let args: Vec<&str> = std::iter::once("--target-tools")
        .chain(
            queue
                .iter()
                .flat_map(|path| ["--queue-events", path.as_str()]),
        )
        .collect();
    let mock = MockProvider::start_with(&dir, &args);
    let mut steps = vec![composer()];
    let mut actions: Vec<&Json> = Vec::new();
    let mut previous: Option<&Json> = None;
    for step in steps_of {
        let Some(label) = step.get("snapshot").map(Json::str) else {
            actions.push(step);
            continue;
        };
        assert!(!actions.is_empty(), "an action before each snapshot");
        let shown = &recorded[label];
        let new_row = |test: &dyn Fn(&str) -> bool| {
            let Json::Object(rows) = &shown["rows"] else {
                panic!("rows")
            };
            rows.iter()
                .map(|(_, text)| text.str())
                .find(|text| {
                    test(text)
                        && previous.is_none_or(|before| {
                            let Json::Object(old) = &before["rows"] else {
                                panic!("rows")
                            };
                            !old.iter().any(|(_, row)| row.str() == *text)
                        })
                })
                .map(|text| text.trim().to_owned())
        };
        let wait = new_row(&|text| text.starts_with("\u{25cf} R-"))
            .or_else(|| new_row(&|text| text.contains("invisible character")))
            .or_else(|| new_row(&|text| text.contains("No commands match")));
        // Without a reply or a notice to wait for, the snapshot compares the draft row and its
        // drawn cursor, as the recording shows them, unless the draft's display is the
        // renderer's: a busy machine draws a key up to half a second after it was written,
        // longer than the quiet wait after a step.
        let drawn = match (&wait, CLEANING_DISPLAY_ONLY.contains(&label)) {
            (None, false) => {
                let draft = shown["rows"].get("37").map_or("", Json::str);
                let cursor = shown["inverse"]
                    .array()
                    .iter()
                    .find(|run| run[0].integer() == 37)
                    .map(|run| (37, run[1].integer() as usize));
                Some((vec![(37, drawn_prompt_row(draft))], cursor))
            }
            _ => None,
        };
        let act = match wait {
            Some(_) => format!("{label}-act"),
            None => label.to_owned(),
        };
        // Each action but the last is named after its place before the snapshot.
        let last = actions.len() - 1;
        for (at, action) in actions.drain(..).enumerate() {
            let named = match at == last {
                true => act.clone(),
                false => format!("{label}-before-{at}"),
            };
            let step = if let Some(pasted) = action.get("paste") {
                paste(&named, pasted.str())
            } else if let Some(typed) = action.get("type") {
                text(&named, typed.str())
            } else {
                let names = action["keys"].strings();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                keys(&named, &names)
            };
            match (&drawn, at == last) {
                (Some((rows, cursor)), true) => {
                    steps.extend(drawn_after(step, rows, *cursor, 40));
                }
                _ => steps.push(step),
            }
        }
        if let Some(wait) = wait {
            steps.push(wait_for(label, &wait));
        }
        previous = Some(shown);
    }
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let env = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".into()),
    ];
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &env);
    let prompts = sent_prompts(&mock)
        .into_iter()
        .map(|prompt| mask_paste_ids(&prompt))
        .collect();
    (capture, prompts)
}

/// `text` with the four hex digits of each `<pasted_content id>` written as `<id>`, as the
/// recording masks them.
fn mask_paste_ids(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("id=\"") {
        out.push_str(&rest[..at + 4]);
        rest = &rest[at + 4..];
        if rest.len() > 4 && rest.as_bytes()[4] == b'"' {
            out.push_str("<id>");
            rest = &rest[4..];
        }
    }
    out.push_str(rest);
    out
}

/// Compares each snapshot of a replayed case of prompt-cleaning-120x40.json: the transcript rows
/// 5 to 34 (recorded rows as they are, the others blank, the masked completion row left out),
/// the notice row 35 where the recording shows the notice or a list there, no notice where none
/// was posted yet, and the draft row 37 with its drawn cursor; then the requests.
fn assert_cleaning_case(fixture: &Json, case: &str) {
    let recorded = &fixture["cases"][case];
    let (capture, prompts) = replay_cleaning(fixture, case);
    let mut noticed = false;
    // The notice and the harness time of the key that posted it.
    let mut posted: Option<(String, i64)> = None;
    for step in fixture["steps"][case].array() {
        let Some(label) = step.get("snapshot").map(Json::str) else {
            continue;
        };
        let context = format!("{case}, {label}");
        let screen = capture.screen(label);
        let shown = &recorded[label];
        let recorded_row = |at: usize| {
            shown["rows"]
                .get(&at.to_string())
                .map_or(String::new(), |row| row.str().to_owned())
        };
        for at in 5..35 {
            let expected = recorded_row(at);
            if CLEANING_DISPLAY_ONLY_CASES.contains(&case)
                || expected.starts_with("\u{273b} {pastVerb}")
            {
                continue;
            }
            assert_eq!(row(screen, at), expected, "{context}: row {at}");
        }
        let notice = recorded_row(35);
        if notice.contains("invisible character") {
            noticed = true;
            if posted.as_ref().is_none_or(|(text, _)| *text != notice) {
                let key = capture.input_times(&format!("{label}-act"))[0];
                posted = Some((notice.clone(), key));
            }
            // The notice lasts 5 s: a machine so busy that a snapshot comes later has none.
            let at = capture.snapshot_time(label);
            if timed(posted.as_ref().unwrap().1, 5000, at) == Some(true) {
                assert_eq!(row(screen, 35), notice, "{context}: notice row");
            }
        } else if !notice.is_empty() && !notice.contains('\u{25d0}') {
            assert_eq!(row(screen, 35), notice, "{context}: row 35");
        } else if !noticed {
            assert!(
                !row(screen, 35).contains("invisible"),
                "{context}: no notice: {:?}",
                row(screen, 35)
            );
        }
        if CLEANING_DISPLAY_ONLY.contains(&label) {
            continue;
        }
        // The space after the prompt is drawn as a no-break space or not, as the comparator
        // happened to write the row; both shells' rows are compared with a plain space.
        let plain = |row: String| row.replace('\u{a0}', " ").trim_end().to_owned();
        assert_eq!(
            plain(row(screen, 37)),
            plain(recorded_row(37)),
            "{context}: draft row"
        );
        let drawn = |runs: Vec<(usize, usize, usize)>| -> Vec<(usize, usize, usize)> {
            runs.into_iter().filter(|run| run.0 == 37).collect()
        };
        let runs: Vec<(usize, usize, usize)> = shown["inverse"]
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
            drawn(inverse_runs(screen)),
            drawn(runs),
            "{context}: drawn cursor"
        );
    }
    assert_eq!(
        prompts,
        recorded["requests"].strings(),
        "{case}: the requests"
    );
    assert_eq!(capture.exit_code(), 0, "{case}: exit");
}

/// fixtures/terminal/prompt-cleaning-120x40.json, plain, scripts, inline and paste: a clean
/// prompt is sent with no notice; a cleaned one is sent on the same Enter without its invisible
/// characters, kept where their script needs them, and the notice counts them.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_cleaning_sends_the_cleaned_prompt_as_recorded() {
    let fixture = common::fixture("terminal/prompt-cleaning-120x40.json");
    for case in ["plain", "scripts", "inline", "paste"] {
        assert_cleaning_case(&fixture, case);
    }
}

/// fixtures/terminal/prompt-cleaning-120x40.json, bidi, slash, bang, quit, paste-bidi and
/// paste-count: the cleaned draft is held with the review notice, the cursor at its end and a
/// changed paste placeholder, and is sent or run on the next Enter as it then reads.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_cleaning_holds_the_draft_for_review_as_recorded() {
    let fixture = common::fixture("terminal/prompt-cleaning-120x40.json");
    for case in ["bidi", "slash", "bang", "quit", "paste-bidi", "paste-count"] {
        assert_cleaning_case(&fixture, case);
    }
}

/// fixtures/terminal/prompt-cleaning-120x40.json, empty: nothing is sent.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_cleaning_sends_nothing_when_nothing_is_left() {
    let fixture = common::fixture("terminal/prompt-cleaning-120x40.json");
    assert_cleaning_case(&fixture, "empty");
}

/// fixtures/terminal/prompt-cleaning-120x40.json, shell, and prompt-review-120x40.json, shell: in
/// shell mode the cleaned draft is held for review whatever it reads (chunk-19h2agpx.js `DFn`, its
/// mode guard): the first Enter runs nothing and keeps no history line, the second runs it and
/// keeps `!echo hi` once.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_cleaning_holds_a_shell_draft_for_review() {
    let fixture = common::fixture("terminal/prompt-cleaning-120x40.json");
    let recorded = &fixture["cases"]["shell"];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let mock = MockProvider::start(&probe.dir("mock"), "R-SHELL");
    let mut steps = vec![
        composer(),
        text("bang", "!"),
        wait_for("shell-mode", "! for shell mode"),
        paste("shell-paste", "echo\u{200b} hi"),
        // The draft holds the U+200B between "echo" and " hi" until Enter cleans it.
        wait_for("shell-ready", "echo"),
        keys("shell-enter-act", &["Enter"]),
        wait_for("shell-enter", "review and press Enter to send"),
        keys("shell-confirm-act", &["Enter"]),
        wait_for("shell-confirm", "\u{25cf} R-SHELL"),
    ];
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let env = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".into()),
    ];
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &env);
    let plain = |row: String| row.replace('\u{a0}', " ").trim_end().to_owned();
    let held = capture.screen("shell-enter");
    let shown = &recorded["shell-enter"];
    assert_eq!(
        row(held, 35),
        shown["rows"]["35"].str(),
        "shell-enter: notice"
    );
    assert_eq!(
        plain(row(held, 37)),
        plain(shown["rows"]["37"].str().to_owned()),
        "shell-enter: the draft held in shell mode"
    );
    let drawn: Vec<(usize, usize, usize)> = inverse_runs(held)
        .into_iter()
        .filter(|run| run.0 == 37)
        .collect();
    assert_eq!(drawn, [(37, 9, 10)], "shell-enter: drawn cursor");
    // Nothing ran on the first Enter: the transcript is empty.
    for at in 5..35 {
        assert_eq!(row(held, at), "", "shell-enter: row {at}");
    }
    let ran = capture.screen("shell-confirm");
    let shown = &recorded["shell-confirm"];
    for at in [6, 7] {
        let recorded_row = shown["rows"].get(&at.to_string()).expect("a recorded row");
        assert_eq!(
            plain(row(ran, at)),
            plain(recorded_row.str().to_owned()),
            "shell-confirm: row {at}"
        );
    }
    assert_eq!(capture.exit_code(), 0, "exit");
    let review = common::fixture("terminal/prompt-review-120x40.json");
    assert_eq!(
        history_texts(&probe),
        review["cases"]["shell"]["history"].strings(),
        "history"
    );
}

/// The fixture of the review cases while a Turn runs, in the question's Other input and in shell
/// mode.
const REVIEW: &str = "terminal/prompt-review-120x40.json";

/// Launches Ryuzi on a mock whose main replies are `replies` in order, each stream held until a
/// step releases it; sends "Hold on." and waits for its Turn to run, then takes the steps `then`
/// builds. Returns the capture, the prompts sent and the history lines.
fn replay_review(
    replies: &[&str],
    then: impl FnOnce(&MockProvider) -> Vec<Step>,
) -> (Capture, Vec<String>, Vec<String>) {
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let dir = probe.dir("mock");
    let mut args = vec![
        "--manual-ticks".to_owned(),
        "--reply".to_owned(),
        "ok".to_owned(),
        "--target-model".to_owned(),
        "claude-opus-5-5".to_owned(),
    ];
    for (at, reply) in replies.iter().enumerate() {
        let path = dir.join(format!("reply-{at}.sse"));
        let script = common::mock::text_script(&format!("msg_review_{at}"), reply);
        fs::write(&path, script).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&dir, &args);
    let mut steps = vec![
        composer(),
        text("type-hold", "Hold on."),
        quick(keys("submit-hold", &["Enter"])),
        quick(wait_for("held", "esc to interrupt")),
    ];
    steps.extend(then(&mock));
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let env = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".into()),
    ];
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &env);
    assert_eq!(capture.exit_code(), 0, "exit");
    (capture, sent_prompts(&mock), history_texts(&probe))
}

/// Releases every held event of the mock's streams.
fn release_all(mock: &MockProvider) -> Step {
    quick(common::shell::post(
        "release",
        &format!("{}/__mock/tick?n=1000", mock.base_url()),
    ))
}

/// Compares the snapshot `label` of the review case `case` with `screen`: the rows 5 to 35 and the
/// draft row 37, each recorded row as it is and every other row blank (the composer's rules are
/// left out of the recording), but for the spinner and completion rows
/// (masked in the recording, Ryuzi's own verbs) and row 35, which is compared only where the
/// recording shows the cleaning notice (elsewhere it holds the timed effort hint, or a notice the
/// replay, which does not idle between steps, may still show); then the draft row's drawn cursor.
fn assert_review_snapshot(screen: &Json, fixture: &Json, case: &str, label: &str) {
    let shown = &fixture["cases"][case][label];
    let context = format!("{case}, {label}");
    let plain = |row: String| row.replace('\u{a0}', " ").trim_end().to_owned();
    for at in (5..36).chain([37]) {
        let expected = shown["rows"]
            .get(&at.to_string())
            .map_or(String::new(), |row| row.str().to_owned());
        if expected == "{spinner}" || expected.starts_with("\u{273b} {pastVerb}") {
            continue;
        }
        if at == 35 && !expected.contains("invisible character") {
            continue;
        }
        if at == 34 && expected.is_empty() && row(screen, 34).ends_with('\u{2026}') {
            // Ryuzi's spinner row while the Turn runs, where the recording's was between frames.
            continue;
        }
        assert_eq!(
            plain(row(screen, at)),
            plain(expected),
            "{context}: row {at}"
        );
    }
    let drawn = |runs: Vec<(usize, usize, usize)>| -> Vec<(usize, usize, usize)> {
        runs.into_iter().filter(|run| run.0 == 37).collect()
    };
    let runs: Vec<(usize, usize, usize)> = shown["inverse"]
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
        drawn(inverse_runs(screen)),
        drawn(runs),
        "{context}: drawn cursor"
    );
}

/// fixtures/terminal/prompt-review-120x40.json, turn-clean, turn-one and turn-bidi-edit: while a
/// Turn runs, Enter cleans the draft before it is queued (chunk-7efwbsvy.js, the
/// `prompt-invisible-removed` branch comes before the queue). A clean or cleaned prompt is queued
/// at once, with the notice; a draft held for review is not queued until Enter confirms it, and
/// then once, with the edits made meanwhile. The queued prompt is the next request.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_review_queues_only_the_confirmed_prompt() {
    let fixture = common::fixture(REVIEW);
    let recorded = |case: &str| &fixture["cases"][case];

    // A clean prompt and one cleaned of a zero-width space are queued on the first Enter.
    for (case, label, draft, shows) in [
        ("turn-clean", "clean", "Plain words here", "here"),
        ("turn-one", "one", "Mint\u{200b}Bee", "Bee"),
    ] {
        let (capture, prompts, history) = replay_review(&["R-HOLD", "R-NEXT"], |mock| {
            let mut steps = vec![
                quick(paste("draft", draft)),
                quick(wait_for(&format!("{label}-ready"), shows)),
                quick(keys("enter", &["Enter"])),
            ];
            if case == "turn-one" {
                steps.push(quick(wait_for(
                    &format!("{label}-notice"),
                    "from your prompt",
                )));
            }
            steps.extend([
                quick(wait_for(
                    &format!("{label}-enter"),
                    "Press up to edit queued messages",
                )),
                release_all(mock),
                wait_for(&format!("{label}-release"), "R-NEXT"),
                wait_gone("done", "esc to interrupt"),
            ]);
            steps
        });
        let mut labels = vec![format!("{label}-enter"), format!("{label}-release")];
        if case == "turn-one" {
            labels.push(format!("{label}-notice"));
        }
        for label in &labels {
            assert_review_snapshot(capture.screen(label), &fixture, case, label);
        }
        assert_eq!(
            prompts,
            recorded(case)["requests"].strings(),
            "{case}: requests"
        );
        assert_eq!(
            history,
            recorded(case)["history"].strings(),
            "{case}: history"
        );
    }

    // A bidi control holds the cleaned draft: nothing is queued; the edited draft is queued on
    // the confirming Enter and sent once after the Turn.
    let case = "turn-bidi-edit";
    let (capture, prompts, history) = replay_review(&["R-HOLD", "R-NEXT"], |mock| {
        vec![
            quick(paste("draft", "abc\u{202e}def")),
            quick(wait_for("bidi-ready", "def")),
            quick(keys("enter", &["Enter"])),
            quick(wait_for("bidi-notice", "review and press Enter to send")),
            quick(text("edit", " more")),
            quick(wait_for("bidi-edited", "abcdef more")),
            quick(keys("confirm", &["Enter"])),
            quick(wait_for("bidi-confirm", "Press up to edit queued messages")),
            release_all(mock),
            wait_for("bidi-release", "R-NEXT"),
            wait_gone("done", "esc to interrupt"),
        ]
    });
    for label in ["bidi-notice", "bidi-edited", "bidi-confirm", "bidi-release"] {
        assert_review_snapshot(capture.screen(label), &fixture, case, label);
    }
    assert_eq!(
        prompts,
        recorded(case)["requests"].strings(),
        "{case}: requests"
    );
    assert_eq!(
        history,
        recorded(case)["history"].strings(),
        "{case}: history"
    );
}

/// fixtures/terminal/prompt-review-120x40.json, turn-empty and turn-bidi-release: a draft left
/// with nothing to send is neither queued nor sent; a draft held for review stays in the composer
/// through the end of the Turn, unsent, and the next Enter sends it as a new prompt.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_review_holds_through_the_turn_end() {
    let fixture = common::fixture(REVIEW);
    let recorded = |case: &str| &fixture["cases"][case];

    let case = "turn-empty";
    let (capture, prompts, history) = replay_review(&["R-HOLD", "R-NEXT"], |mock| {
        vec![
            quick(paste("draft", "\u{200b}")),
            quick(keys("enter", &["Enter"])),
            quick(wait_for("empty-notice", "nothing left to send")),
            release_all(mock),
            wait_for("empty-release", "R-HOLD"),
            wait_gone("done", "esc to interrupt"),
        ]
    });
    for label in ["empty-notice", "empty-release"] {
        assert_review_snapshot(capture.screen(label), &fixture, case, label);
    }
    assert_eq!(
        prompts,
        recorded(case)["requests"].strings(),
        "{case}: requests"
    );
    assert_eq!(
        history,
        recorded(case)["history"].strings(),
        "{case}: history"
    );

    let case = "turn-bidi-release";
    let (capture, prompts, history) = replay_review(&["R-HOLD", "R-NEXT"], |mock| {
        vec![
            quick(paste("draft", "abc\u{202e}def")),
            quick(wait_for("bidi-ready", "def")),
            quick(keys("enter", &["Enter"])),
            quick(wait_for("bidi-notice", "review and press Enter to send")),
            release_all(mock),
            wait_for("bidi-release", "R-HOLD"),
            wait_gone("bidi-after", "esc to interrupt"),
            keys("confirm", &["Enter"]),
            wait_for("bidi-next", "R-NEXT"),
            wait_gone("done", "esc to interrupt"),
        ]
    });
    for label in ["bidi-notice", "bidi-release", "bidi-after", "bidi-next"] {
        assert_review_snapshot(capture.screen(label), &fixture, case, label);
    }
    assert_eq!(
        prompts,
        recorded(case)["requests"].strings(),
        "{case}: requests"
    );
    assert_eq!(
        history,
        recorded(case)["history"].strings(),
        "{case}: history"
    );
}

/// fixtures/terminal/prompt-review-120x40.json, other-bidi: Enter in the question's Other input
/// answers the question with the text as typed (U+202E kept); the composer's cleaning takes no
/// part: no notice, no prompt queued, no request but the answer's (question.rs `Dialog::key`).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn prompt_review_keeps_question_enter_on_the_answer() {
    let fixture = common::fixture(REVIEW);
    let recorded = &fixture["cases"]["other-bidi"];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    let dir = probe.dir("mock");
    let question = r#"{"questions":[{"question":"Which color?","header":"Color","multiSelect":false,"options":[{"label":"Red","description":"Red option"},{"label":"Blue","description":"Blue option"}]}]}"#;
    let ask = dir.join("ask.sse");
    fs::write(
        &ask,
        common::mock::tool_use_script("msg_ask", "toolu_other", "AskUserQuestion", question),
    )
    .unwrap();
    let answer = dir.join("answer.sse");
    fs::write(&answer, common::mock::text_script("msg_other", "R-OTHER")).unwrap();
    let mock = MockProvider::start_with(
        &dir,
        &[
            "--reply",
            "ok",
            "--target-model",
            "claude-opus-5-5",
            "--queue-events",
            &ask.display().to_string(),
            "--queue-events",
            &answer.display().to_string(),
        ],
    );
    let mut steps = vec![
        composer(),
        text("type-ask", "Ask me."),
        keys("submit-ask", &["Enter"]),
        wait_for("dialog", "Which color?"),
        keys("down-1", &["Down"]),
        keys("down-2", &["Down"]),
        paste("other-paste", "abc\u{202e}def"),
        wait_for("other-ready", "def"),
        keys("other-enter", &["Enter"]),
        wait_for("other-reply", "R-OTHER"),
    ];
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let env = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".into()),
    ];
    let capture = probe.launch_with(&[], &workspace, (120, 40), &steps, &env);
    assert_eq!(capture.exit_code(), 0, "exit");
    for label in ["other-enter", "other-reply"] {
        let screen = capture.screen(label);
        for at in 0..40 {
            let shown = row(screen, at);
            assert!(
                !shown.contains("invisible character") && !shown.contains("Queued"),
                "{label}: row {at}: {shown:?}"
            );
        }
    }
    // The composer is left empty, as recorded.
    assert_eq!(
        row(capture.screen("other-reply"), 37).trim_end(),
        recorded["other-reply"]["rows"]["37"].str(),
        "composer row"
    );
    // The requests: the prompt, then the answer's, whose tool result carries the text as typed.
    let bodies: Vec<Json> = request_bodies(&mock)
        .into_iter()
        .filter(|body| body.get("tools").is_some())
        .collect();
    let requests = recorded["requests"].array();
    assert_eq!(bodies.len(), requests.len(), "requests");
    let recorded_answer = requests[1]["tool_result"].str();
    let typed = "abc\u{202e}def";
    assert!(recorded_answer.contains(&format!("=\"{typed}\"")));
    let messages = bodies[1]["messages"].array();
    let last = messages.last().expect("a message");
    let result = last["content"]
        .array()
        .iter()
        .find(|block| block["type"].str() == "tool_result")
        .expect("the answer's tool result");
    let text = match &result["content"] {
        Json::String(text) => text.clone(),
        blocks => blocks
            .array()
            .iter()
            .map(|block| block["text"].str())
            .collect(),
    };
    assert!(
        text.contains(&format!("\"Which color?\"=\"{typed}\"")),
        "the answer as typed: {text:?}"
    );
    assert_eq!(
        history_texts(&probe),
        recorded["history"].strings(),
        "history"
    );
}

/// Cmd+K as the kitty keyboard encodes it: k with the super modifier.
const CMD_K: &str = "\x1b[107;9u";

/// The launch `name` of fixtures/terminal/composer-clear-keys-120x40.json.
fn clear_keys_launch<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["launches"]
        .array()
        .iter()
        .find(|launch| launch["name"].str() == name)
        .unwrap_or_else(|| panic!("no launch {name}"))
}

/// The step `label` of a recorded launch.
fn recorded_step<'a>(launch: &'a Json, label: &str) -> &'a Json {
    launch["steps"]
        .array()
        .iter()
        .find(|step| step["label"].str() == label)
        .unwrap_or_else(|| panic!("no step {label}"))
}

/// Compares rows 4 to 39 of `screen` with the recorded rows of `step`, written out, every other
/// row blank, and the drawn cursor. Rows in `skip` are left out. The effort notice is timed and
/// left out where either side shows it, as is the timed agents suffix of the comparator's footer
/// (ADR 0025).
fn assert_recorded_rows(screen: &Json, step: &Json, skip: &[usize], context: &str) {
    for index in 4..40 {
        if skip.contains(&index) {
            continue;
        }
        let want = step["rows"]
            .get(&index.to_string())
            .map_or(String::new(), |text| {
                expand_row(&text.str().replace(" · ← for agents", ""))
            });
        let shown = screen_row(screen, index);
        let effort = |text: &str| text.ends_with("◐ medium · /effort");
        if effort(&want) || (want.is_empty() && effort(&shown)) {
            continue;
        }
        assert_eq!(shown, want, "{context}: row {index}");
    }
    let cursor = &step["drawnCursor"];
    assert_drawn_cursor(
        screen,
        cursor["row"].integer() as usize,
        cursor["column"].integer() as usize,
        context,
    );
}

/// Requires `screen` to show every row and inverse cell of `before`, rows in `skip` left out.
fn assert_unchanged(screen: &Json, before: &Json, skip: &[usize], context: &str) {
    for index in 0..screen["rows"].array().len() {
        if !skip.contains(&index) {
            assert_eq!(
                row(screen, index),
                row(before, index),
                "{context}: row {index}"
            );
        }
    }
    assert_eq!(
        inverse_cells(screen),
        inverse_cells(before),
        "{context}: drawn cursor"
    );
}

/// The output of step `label` wrote the screen again from its first row: the header, which no
/// frame of an unchanged screen writes, is in it; and, where `erases`, the screen was erased
/// first (CSI 2J), as composer-clear-keys-120x40.json records in the fullscreen renderer.
fn assert_redrawn(capture: &Capture, label: &str, erases: bool, context: &str) {
    let out = capture.raw_of(label);
    let has = |bytes: &[u8]| out.windows(bytes.len()).any(|window| window == bytes);
    // The name and the version are styled apart, so each is looked for on its own.
    assert!(
        has(PRODUCT.as_bytes()) && has(format!("v{VERSION}").as_bytes()),
        "{context}: the header was not written again ({} bytes)",
        out.len()
    );
    if erases {
        assert!(has(b"\x1b[2J"), "{context}: the screen was not erased");
    } else {
        assert!(has(b"\x1b[H"), "{context}: missing cursor home");
        assert!(!has(b"\x1b[2J"), "{context}: classic erased the screen");
    }
}

/// fixtures/terminal/composer-clear-keys-120x40.json, draft-run1 and empty: in the fullscreen
/// renderer Ctrl+L (chat:clearInput) and Cmd+K (chat:clearScreen) write the whole screen again
/// and leave every row, the draft and the drawn cursor as they were, with a draft of two lines
/// and with an empty draft. Neither sends a request.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_l_and_cmd_k_redraw_the_screen_and_keep_the_draft() {
    let fixture = common::fixture("terminal/composer-clear-keys-120x40.json");
    let draft = clear_keys_launch(&fixture, "draft-run1");
    let empty = clear_keys_launch(&fixture, "empty");
    let probe = Probe::new();
    let mock = mock_replying(&probe, &["CLEAR_UNUSED"]);
    let mut steps = vec![
        composer(),
        text("line-one", "line one"),
        keys("ctrl-j", &["Ctrl+J"]),
    ];
    // The second line and the cursor after it; the editor hint is there since Ctrl+J.
    let two_lines = [
        (36, "❯\u{a0}line one".to_owned()),
        (37, "  line two".to_owned()),
    ];
    steps.extend(drawn_after(
        text("line-two", "line two"),
        &two_lines,
        Some((37, 10)),
        40,
    ));
    steps.extend([
        keys("ctrl-l-draft", &["Ctrl+L"]),
        raw("cmd-k-draft", CMD_K),
        // The Ctrl+C that clears the draft opens the exit window: let it close.
        quick(keys("clear", &["Ctrl+C"])),
        quick(wait_for("clear-hint", CTRL_C_HINT)),
        wait_gone("start", CTRL_C_HINT),
        keys("ctrl-l-empty", &["Ctrl+L"]),
        raw("cmd-k-empty", CMD_K),
    ]);
    steps.extend(exit_steps());
    let capture = launch_against(&probe, &mock, &steps);

    // The editor hint on row 34 lasts 5 s from Ctrl+J; near or past its end the row is left out.
    let ctrl_j = capture.input_times("ctrl-j")[0];
    let hint_row = |label: &str| match timed(ctrl_j, 5000, capture.snapshot_time(label)) {
        Some(true) => vec![],
        _ => vec![34],
    };
    let before = capture.screen("line-two");
    assert_recorded_rows(
        before,
        recorded_step(draft, "line-two"),
        &hint_row("line-two"),
        "two-line draft",
    );
    for (label, key) in [("ctrl-l-draft", "Ctrl+L"), ("cmd-k-draft", "Cmd+K")] {
        let context = format!("{key} with a draft");
        let screen = capture.screen(label);
        assert_recorded_rows(
            screen,
            recorded_step(draft, label),
            &hint_row(label),
            &context,
        );
        assert_unchanged(screen, before, &[34], &context);
        assert_redrawn(&capture, label, true, &context);
    }

    let before = capture.screen("start");
    assert_recorded_rows(before, recorded_step(empty, "start"), &[], "empty draft");
    for (label, key) in [("ctrl-l-empty", "Ctrl+L"), ("cmd-k-empty", "Cmd+K")] {
        let context = format!("{key} with an empty draft");
        let screen = capture.screen(label);
        assert_recorded_rows(screen, recorded_step(empty, label), &[], &context);
        assert_unchanged(screen, before, &[35], &context);
        assert_redrawn(&capture, label, true, &context);
    }
    assert!(request_bodies(&mock).is_empty(), "a request was sent");
    assert!(probe.history().is_empty(), "a history entry was written");
    assert_eq!(capture.exit_code(), 0);
}

/// A launch at 120x40 in the classic renderer, with the Model selected and `mock` as the
/// Provider.
fn launch_classic_against(probe: &Probe, mock: &MockProvider, steps: &[Step]) -> Capture {
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(CLASSIC);
    probe.launch_with(
        &[],
        &workspace,
        (120, 40),
        steps,
        &[
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
            ("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".into()),
        ],
    )
}

/// fixtures/terminal/composer-clear-keys-120x40.json, classic-draft: in the classic renderer,
/// after one prompt, Ctrl+L and Cmd+K write the screen again from the header down and leave
/// every row, the draft and the drawn cursor as they were. The completion row (row 9) holds a
/// verb picked at random and the time of day, and is left out.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_l_and_cmd_k_redraw_the_classic_screen_and_keep_the_draft() {
    let fixture = common::fixture("terminal/composer-clear-keys-120x40.json");
    let classic = clear_keys_launch(&fixture, "classic-draft");
    let probe = Probe::new();
    let mock = mock_replying(&probe, &["CLEAR_DONE"]);
    let mut steps = vec![composer()];
    steps.extend(send("sent", "first prompt", "CLEAR_DONE"));
    steps.extend([text("line-one", "line one"), keys("ctrl-j", &["Ctrl+J"])]);
    // The second line and the cursor after it; the editor hint is there since Ctrl+J.
    let two_lines = [
        (12, "❯\u{a0}line one".to_owned()),
        (13, "  line two".to_owned()),
    ];
    steps.extend(drawn_after(
        text("line-two", "line two"),
        &two_lines,
        Some((13, 10)),
        40,
    ));
    steps.extend([keys("ctrl-l-draft", &["Ctrl+L"]), raw("cmd-k-draft", CMD_K)]);
    steps.extend(exit_steps());
    let capture = launch_classic_against(&probe, &mock, &steps);

    // The footer row 15 holds the editor hint for 5 s from Ctrl+J.
    let ctrl_j = capture.input_times("ctrl-j")[0];
    let skip = |label: &str| match timed(ctrl_j, 5000, capture.snapshot_time(label)) {
        Some(true) => vec![9],
        _ => vec![9, 15],
    };
    let before = capture.screen("line-two");
    assert_recorded_rows(
        before,
        recorded_step(classic, "line-two"),
        &skip("line-two"),
        "classic: two-line draft",
    );
    for (label, key) in [("ctrl-l-draft", "Ctrl+L"), ("cmd-k-draft", "Cmd+K")] {
        let context = format!("classic: {key} with a draft");
        let screen = capture.screen(label);
        assert_recorded_rows(
            screen,
            recorded_step(classic, label),
            &skip(label),
            &context,
        );
        assert_unchanged(screen, before, &[15], &context);
        assert_redrawn(&capture, label, false, &context);
    }
    assert_eq!(sent_prompts(&mock), ["first prompt"]);
    assert_eq!(capture.exit_code(), 0);
}

/// fixtures/terminal/composer-newlines-and-escape-120x40.json, run 1 and run 2: Shift+Enter, in
/// a terminal that does not report Shift as a distinct key, submits the draft; a backslash with
/// Enter, Ctrl+J and Alt+Enter each open a new row, with the editor hint above the frame and the
/// drawn cursor on the last row; an Esc pair 995 ms apart keeps the four rows and one 593 ms
/// apart clears them into the history. The exact threshold between the two is not recorded.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn newlines_and_the_esc_pair_gaps_as_recorded() {
    let fixture = common::fixture("terminal/composer-newlines-and-escape-120x40.json");
    let recorded = fixture["steps"].array();
    let history = &fixture["expected"]["files"]["history"];
    for (run, retyped, gap) in [("run1", false, 995), ("run2", true, 593)] {
        // A step whose rows differ by run lists them under the run's name.
        let of_run = |step: &Json| step.get(run).cloned().unwrap_or_else(|| step.clone());
        // The step as the comparison reads it, with the drawn cursor of its own step.
        let recorded_of_run = |index: usize| {
            over(
                &of_run(&recorded[index]),
                &Json::Object(vec![(
                    "drawnCursor".into(),
                    recorded[index]["drawnCursor"].clone(),
                )]),
            )
        };
        // The Esc pair lists its drawn cursor under the run's name.
        let esc_pair = of_run(&recorded[7]);
        let probe = Probe::new();
        let mock = mock_replying(&probe, &["NL_UNUSED"]);
        // Each step waits for the rows and the cursor the recording shows after it: a busy
        // machine draws a key up to half a second after it was written.
        let mut steps = vec![composer()];
        steps.extend(recorded_drawn(text("line1", "line1"), &recorded[0]));
        steps.extend([
            keys("shift-enter", &["Shift+Enter"]),
            wait_for("submitted", "● NL_UNUSED"),
        ]);
        if retyped {
            steps.extend(recorded_drawn(text("retyped", "line1"), &recorded[2]));
        }
        steps.push(text("backslash", "\\"));
        steps.extend(recorded_drawn(
            keys("backslash-enter", &["Enter"]),
            &recorded_of_run(3),
        ));
        steps.extend(recorded_drawn(
            keys("ctrl-j", &["Ctrl+J"]),
            &recorded_of_run(4),
        ));
        steps.extend(recorded_drawn(
            keys("alt-enter", &["Alt+Enter"]),
            &recorded_of_run(5),
        ));
        steps.extend(recorded_drawn(
            keys_apart("esc-pair", &["Esc", "Esc"], gap),
            &esc_pair,
        ));
        steps.extend(exit_steps());
        let capture = launch_against(&probe, &mock, &steps);

        assert_recorded_step(capture.screen("line1"), &recorded[0], run);
        assert_recorded_step(capture.screen("submitted"), &recorded[1], run);
        assert_eq!(sent_prompts(&mock), ["line1"], "{run}: Shift+Enter submits");
        if retyped {
            assert_recorded_step(capture.screen("retyped"), &recorded[2], run);
        }
        // The editor hint ends at cell 118 of the row above the frame, for 5 s from the first
        // newline.
        let first = capture.input_times("backslash-enter input")[0];
        for (label, index, hint) in [
            ("backslash-enter", 3, Some(34)),
            ("ctrl-j", 4, Some(33)),
            ("alt-enter", 5, None),
        ] {
            let context = format!("{run}: {label}");
            let screen = capture.screen(label);
            assert_recorded_step(screen, &recorded_of_run(index), &context);
            if let (Some(hint), Some(true)) =
                (hint, timed(first, 5000, capture.snapshot_time(label)))
            {
                assert_eq!(
                    screen_row(screen, hint),
                    ending_at(EDITOR_HINT, 118),
                    "{context}: editor hint"
                );
            }
        }

        // The pair at the recorded gap. The hint after its first Esc is compared by
        // terminal_default_renderer.rs::esc_pairs_and_the_keys_after_esc.
        let writes = capture.input_times("esc-pair input");
        let measured = writes[1] - writes[0];
        assert!(
            (measured - gap as i64).abs() < 100,
            "{run}: the harness wrote the pair {measured} ms apart, not {gap} ms"
        );
        assert_recorded_step(
            capture.screen("esc-pair"),
            &esc_pair,
            &format!("{run}: Esc pair"),
        );
        assert_eq!(
            history_texts(&probe),
            history[run].strings(),
            "{run}: history"
        );
        assert_eq!(capture.exit_code(), 0, "{run}");
    }
}

/// fixtures/terminal/draft-escape-120x40.json, draft-escape-held: while the Turn runs, a typed
/// draft waits in the composer; Esc interrupts the Turn and keeps the unsent draft and its
/// drawn cursor. The spinner's verb and the footer while the Turn runs are not compared.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn esc_interrupts_the_turn_and_keeps_the_draft() {
    let fixture = common::fixture("terminal/draft-escape-120x40.json");
    let variant = fixture["variants"]
        .array()
        .iter()
        .find(|variant| variant["variant"].str() == "draft-escape-held")
        .expect("draft-escape-held");
    let recorded = |label: &str| {
        variant["steps"]
            .array()
            .iter()
            .find(|step| step["labels"].strings().iter().any(|l| l == label))
            .unwrap_or_else(|| panic!("no step {label}"))
    };
    let probe = Probe::new();
    let dir = probe.dir("mock");
    let script = dir.join("queue-1.sse");
    fs::write(&script, common::mock::text_script("msg_held", "DRAFT_LATE")).unwrap();
    let script = script.display().to_string();
    let mock = MockProvider::start_with(
        &dir,
        &[
            "--reply",
            "ok",
            "--target-model",
            "claude-opus-5-5",
            "--manual-ticks",
            "--queue-events",
            &script,
        ],
    );
    let mut steps = vec![
        composer(),
        text("type-active", "DRAFT_ACTIVE"),
        keys("submit-active", &["Enter"]),
        wait_for("running", "esc to interrupt"),
    ];
    // The draft's snapshot waits for the typed text: a busy machine draws it after the quiet wait.
    steps.extend(drawn_rows(
        text("draft", "DRAFT_UNSENT"),
        &[(37, "❯\u{a0}DRAFT_UNSENT".to_owned())],
        40,
    ));
    steps.extend([
        keys("key-esc", &["Esc"]),
        wait_for("escaped", "Interrupted"),
        sleep("settled", 2000),
    ]);
    steps.extend(exit_steps());
    let capture = launch_against(&probe, &mock, &steps);

    let draft = recorded("draft");
    let shown = capture.screen("draft");
    for index in [6, 37] {
        assert_eq!(
            screen_row(shown, index),
            draft["rows"][index.to_string().as_str()]
                .str()
                .replace('\u{a0}', " "),
            "draft: row {index}"
        );
    }
    let column = draft["drawnCursor"]["column"].integer() as usize;
    assert_drawn_cursor(shown, 37, column, "draft");
    let interruption = "∷ Interrupted · What should Ryuzi do instead?";
    for label in ["escaped", "settled"] {
        let screen = capture.screen(label);
        assert_eq!(screen_row(screen, 8), interruption, "{label}: row 8");
        assert_eq!(screen_row(screen, 34), "", "{label}: the spinner row");
        assert_eq!(
            screen_row(screen, 37),
            screen_row(shown, 37),
            "{label}: the draft"
        );
        let cursor = &recorded(label)["drawnCursor"];
        assert_drawn_cursor(
            screen,
            cursor["row"].integer() as usize,
            cursor["column"].integer() as usize,
            label,
        );
    }
    assert_eq!(sent_prompts(&mock), ["DRAFT_ACTIVE"]);
    assert_eq!(capture.exit_code(), 0);
}

/// fixtures/terminal/composer-keys-queued-classic-120x40.json, keysEdit: in the classic
/// renderer Home, Right, Backspace, Delete (CSI 3~) and Meta+F (Esc and f in one write) move
/// and delete as recorded, and Enter submits the edited draft.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn classic_draft_keys_as_recorded() {
    let fixture = common::fixture("terminal/composer-keys-queued-classic-120x40.json");
    let recorded = fixture["steps"].array();
    let probe = Probe::new();
    let mock = mock_replying(&probe, &["DRAFT_DONE"]);
    // Each edit waits for the draft row and the cursor the recording shows after it: the draft
    // row is the last one listed up to the step, except that the draft after Delete is the one
    // the next step lists (keysEdit).
    let edits = [
        text("typed-draft", "DRAFT_FIRST DRAFT_SECOND"),
        keys("after-home", &["Home"]),
        keys("after-right", &["Right"]),
        keys("after-backspace", &["Backspace"]),
        raw("after-delete", "\x1b[3~"),
        raw("after-meta-f", "\x1bf"),
    ];
    let mut steps = vec![composer()];
    let mut draft = String::new();
    for (at, edit) in edits.into_iter().enumerate() {
        let listed = match edit.label().as_str() {
            "after-delete" => recorded[at + 1].get("rows"),
            _ => recorded[at].get("rows"),
        };
        if let Some(Json::Object(listed)) = listed {
            for (index, text) in listed {
                if index == "6" {
                    draft = drawn_prompt_row(&expand_row(text.str()));
                }
            }
        }
        let cursor = &recorded[at]["drawnCursor"];
        let cursor = (
            cursor["row"].integer() as usize,
            cursor["column"].integer() as usize,
        );
        steps.extend(drawn_after(edit, &[(6, draft.clone())], Some(cursor), 40));
    }
    steps.extend([
        keys("submit", &["Enter"]),
        wait_for("after-submit", "● DRAFT_DONE"),
    ]);
    steps.extend(exit_steps());
    let capture = launch_classic_against(&probe, &mock, &steps);
    // A step's unlisted rows are those of the step before it, until the submit, except that
    // the draft after Delete is the one after Meta+F (keysEdit); the footer's effort notice is
    // timed, so only the text before it is compared.
    assert!(fixture["expected"]["keysEdit"]
        .str()
        .contains("The draft after Delete matches after-meta-f."));
    let cut = |text: &str| text.split('◐').next().unwrap().trim_end().to_owned();
    let mut rows: Vec<(usize, String)> = Vec::new();
    for (at, step) in recorded[..7].iter().enumerate() {
        let label = step["label"].str();
        if label == "after-submit" {
            rows.clear();
        }
        let listed = match label {
            "after-delete" => recorded[at + 1].get("rows"),
            _ => step.get("rows"),
        };
        if let Some(Json::Object(listed)) = listed {
            for (index, text) in listed {
                let index: usize = index.parse().unwrap();
                rows.retain(|(at, _)| *at != index);
                rows.push((index, expand_row(text.str())));
            }
        }
        let screen = capture.screen(label);
        for (index, want) in &rows {
            let shown = screen_row(screen, *index);
            assert_eq!(cut(&shown), cut(want), "{label}: row {index}");
        }
        let cursor = &step["drawnCursor"];
        assert_drawn_cursor(
            screen,
            cursor["row"].integer() as usize,
            cursor["column"].integer() as usize,
            label,
        );
    }
    let sent = &fixture["expected"]["providerRequests"]["main"]["messages[0].content[1]"];
    assert_eq!(sent_prompts(&mock), [sent["text"].str()]);
    assert_eq!(capture.exit_code(), 0);
}

/// fixtures/terminal/paste-hint-clear-classic-120x40.json, hintEndings: in the classic renderer
/// a paste of five lines is the placeholder with the paste hint on row 8; Ctrl+C clears it with
/// its exit hint, then the empty footer and later the late one; the Esc pair clears it with the
/// empty footer, then the late one. Without a Model no effort notice is shown, and the
/// comparator's timed agents suffix is omitted (ADR 0025), so the empty and the late footers
/// are one row.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn classic_paste_hint_endings_as_recorded() {
    let fixture = common::fixture("terminal/paste-hint-clear-classic-120x40.json");
    let endings = &fixture["expected"]["hintEndings"];
    let footer = |name: &str| {
        let text = endings[name]["rows"]["8"].str();
        expand_row(text.split("{padTo").next().unwrap()).replace(" · ← for agents", "")
    };
    let pasted = endings["input"]["paste"].str().replace('\r', "\n");
    let placeholder = &endings["placeholder"];
    let cleared = &endings["cleared"];
    let probe = Probe::new();
    let workspace = probe.dir("ws");
    probe.seed_profile(&[&workspace]);
    probe.write_settings(CLASSIC);
    let launches = [
        (
            "ctrl-c",
            keys("key-ctrl-c", &["Ctrl+C"]),
            [
                ("key-ctrl-c", "ctrlC"),
                ("after-clear", "empty"),
                ("expired-hint", "late"),
            ],
        ),
        (
            "esc",
            keys_apart("key-esc", &["Esc", "Esc"], 250),
            [
                ("key-esc", "empty"),
                ("after-clear", "empty"),
                ("expired-hint", "lateWithEffort"),
            ],
        ),
    ];
    for (launch, clear, frames) in launches {
        // The paste and the clear each wait for the rows and the cursor the recording shows after
        // it: a busy machine draws a key up to half a second after it was written.
        let placeholder_row = drawn_prompt_row(&expand_row(placeholder["rows"]["6"].str()));
        let placeholder_column = placeholder["drawnCursor"]["column"].integer() as usize;
        let cleared_column = cleared["drawnCursor"]["column"].integer() as usize;
        let mut steps = vec![composer()];
        steps.extend(drawn_after(
            paste("hint-on", &pasted),
            &[(6, placeholder_row), (8, footer("placeholder"))],
            Some((6, placeholder_column)),
            40,
        ));
        steps.extend(drawn_after(
            clear,
            &[
                (6, drawn_prompt_row(&expand_row(cleared["rows"]["6"].str()))),
                (8, footer(frames[0].1)),
            ],
            Some((6, cleared_column)),
            40,
        ));
        steps.extend([
            wait_gone("after-clear", CTRL_C_HINT),
            sleep("expired-hint", 7500),
        ]);
        steps.extend(exit_steps());
        let capture = probe.launch(&workspace, (120, 40), &steps);
        let hint_on = capture.screen("hint-on");
        assert_eq!(
            screen_row(hint_on, 6),
            expand_row(placeholder["rows"]["6"].str()),
            "{launch}: placeholder"
        );
        assert_eq!(
            screen_row(hint_on, 8),
            footer("placeholder"),
            "{launch}: hint"
        );
        let column = placeholder["drawnCursor"]["column"].integer() as usize;
        assert_drawn_cursor(hint_on, 6, column, launch);
        for (label, frame) in frames {
            let context = format!("{launch}: {label}");
            let screen = capture.screen(label);
            assert_eq!(
                screen_row(screen, 6),
                expand_row(cleared["rows"]["6"].str()),
                "{context}"
            );
            assert_eq!(screen_row(screen, 8), footer(frame), "{context}: footer");
            let column = cleared["drawnCursor"]["column"].integer() as usize;
            assert_drawn_cursor(screen, 6, column, &context);
        }
        assert_eq!(capture.exit_code(), 0, "{launch}");
    }
    // Only the Esc pair puts the cleared draft into the history.
    assert_eq!(history_texts(&probe), ["[Pasted text #1 +4 lines]"]);
}

/// The recorded rows of `step` from the rule above the draft down, as the screen shows them:
/// that rule carries the `History N/M` label of a recalled entry. The row above it, where the
/// editor hint follows its own period, is not compared.
fn rows_from_rule(step: &Json) -> Vec<(usize, String)> {
    let Json::Object(rows) = &step["rows"] else {
        panic!("rows")
    };
    let mut rows: Vec<(usize, String)> = rows
        .iter()
        .map(|(index, text)| (index.parse().unwrap(), expand_row(text.str())))
        .collect();
    rows.sort();
    let rule = rows
        .iter()
        .position(|(_, text)| text.starts_with('─'))
        .expect("a rule");
    rows.split_off(rule)
}

/// Replays `name` of fixtures/terminal/multiline-history-keys-120x40.json against a mock
/// Provider: the three seeded prompts (the second of two lines), then every recorded step's
/// input and a wait for the draft rows it changed and its cursor (or for the reply after Enter),
/// then the rows from the rule above the draft down and the drawn cursor as recorded, and the
/// prompts sent.
fn replay_history_keys(name: &str) {
    let fixture = common::fixture("terminal/multiline-history-keys-120x40.json");
    let case = fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .expect("the case");
    let replies = case["replies"].strings();
    let replies: Vec<&str> = replies.iter().map(String::as_str).collect();
    let probe = Probe::new();
    let mock = mock_replying(&probe, &replies);
    let mut steps = vec![composer(), wait_for("start", "❯")];
    let seeds: [&[&str]; 3] = [
        &["alpha one"],
        &["bravo top", "bravo bottom row"],
        &["charlie three"],
    ];
    for (index, lines) in seeds.iter().enumerate() {
        let label = format!("seed-{index}");
        for (at, line) in lines.iter().enumerate() {
            if at > 0 {
                steps.push(keys(&format!("{label}-nl-{at}"), &["Ctrl+J"]));
            }
            steps.push(text(&format!("{label}-text-{at}"), line));
        }
        steps.push(keys(&format!("{label}-enter"), &["Enter"]));
        steps.push(wait_for(&label, &format!("● {}", replies[index])));
        steps.push(wait_gone(&format!("{label}-done"), "esc to interrupt"));
    }
    let mut reply = replies.iter().skip(seeds.len());
    let seeded: Vec<&str> = seeds
        .iter()
        .flat_map(|lines| lines.iter().copied())
        .collect();
    // The History label on the rule above the draft, and the draft's lines.
    let shown = |step: &Json| -> (Option<String>, Vec<String>) {
        let rows = rows_from_rule(step);
        let label = rows[0].1.trim_matches(['─', ' ']).to_owned();
        let lines = rows
            .iter()
            .filter(|(_, text)| !text.starts_with('─'))
            .map(|(_, text)| text.trim_start_matches('❯').trim().to_owned())
            .collect();
        ((!label.is_empty()).then_some(label), lines)
    };
    let mut before: (Option<String>, Vec<String>) = (None, Vec::new());
    let recorded = case["steps"].array();
    for (index, step) in recorded.iter().enumerate() {
        let label = format!("step-{index}");
        let mut submits = false;
        for (at, input) in step["input"].array().iter().enumerate() {
            let at = format!("{label}-input-{at}");
            if let Some(typed) = input.get("text") {
                steps.push(text(&at, typed.str()));
            } else {
                let names = input["keys"].strings();
                submits |= names.iter().any(|name| name == "Enter");
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                steps.push(keys(&at, &names));
            }
        }
        // The sent prompts stay in the transcript above, so a wait reads the label, or a line
        // of the draft no prompt holds, and then the cursor, which is all a move changes. The last
        // such line is drawn when all of the typed text is: the first can be drawn while the rest
        // still waits on a busy machine. A key that changes neither text nor cursor draws nothing
        // to wait for, so its snapshot is taken on a quiet screen.
        let now = shown(step);
        let new_line = now.1.iter().rev().find(|line| {
            !line.is_empty() && !before.1.contains(line) && !seeded.contains(&line.as_str())
        });
        if submits {
            let reply = reply.next().expect("a reply");
            steps.push(wait_for(&label, &format!("● {reply}")));
        } else {
            let text = format!("{label} text");
            steps.push(if now.0 != before.0 {
                match &now.0 {
                    Some(history) => wait_for(&text, history),
                    None => wait_gone(&text, "History "),
                }
            } else if let Some(line) = new_line {
                wait_for(&text, line)
            } else {
                wait_for(&text, "❯")
            });
            steps.push(cursor_wait(&label, step));
        }
        before = now;
    }
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let capture = launch_against(&probe, &mock, &steps);
    for (index, step) in recorded.iter().enumerate() {
        let context = format!("{name}: {}", step["after"].str());
        let screen = capture.screen(&format!("step-{index}"));
        for (at, text) in rows_from_rule(step) {
            assert_eq!(screen_row(screen, at), text, "{context}: row {at}");
        }
        let cursor = &step["drawnCursor"];
        assert_drawn_cursor(
            screen,
            cursor["row"].integer() as usize,
            cursor["column"].integer() as usize,
            &context,
        );
    }
    assert_eq!(
        sent_prompts(&mock),
        case["expected"]["requestTexts"].strings(),
        "{name}"
    );
    assert_eq!(capture.exit_code(), 0, "{name}");
}

/// multiline-history-keys-120x40.json, ctrl-up: Ctrl+P moves up from the middle line before it
/// recalls at the top row, walks a two-line entry row by row, and Ctrl+N brings the draft back.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn history_keys_ctrl_p_moves_before_it_recalls() {
    replay_history_keys("ctrl-up");
}

/// multiline-history-keys-120x40.json, arrow-up: the same walk with Up and Down.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn history_keys_up_moves_before_it_recalls() {
    replay_history_keys("arrow-up");
}

/// multiline-history-keys-120x40.json, ctrl-down: Ctrl+N moves down first and does nothing on
/// the last row without a recalled entry.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn history_keys_ctrl_n_moves_down_first() {
    replay_history_keys("ctrl-down");
}

/// multiline-history-keys-120x40.json, arrow-down: the same with Down and Up.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn history_keys_down_moves_down_first() {
    replay_history_keys("arrow-down");
}

/// multiline-history-keys-120x40.json, ctrl-wrap: Ctrl+P and Ctrl+N move by drawn row, and a
/// Ctrl+N right after a Ctrl+P that landed keeps the column the Ctrl+P started from.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn history_keys_ctrl_p_on_a_wrapped_line() {
    replay_history_keys("ctrl-wrap");
}

/// multiline-history-keys-120x40.json, arrow-wrap: the same with Up and Down.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn history_keys_up_on_a_wrapped_line() {
    replay_history_keys("arrow-wrap");
}

/// multiline-history-keys-120x40.json, ctrl-empty: Ctrl+P recalls at once on the empty draft.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn history_keys_ctrl_p_on_the_empty_draft() {
    replay_history_keys("ctrl-empty");
}

/// multiline-history-keys-120x40.json, arrow-empty: Up recalls at once on the empty draft.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn history_keys_up_on_the_empty_draft() {
    replay_history_keys("arrow-empty");
}

const DRAFT_CLICKS: &str = "terminal/draft-clicks-120x40.json";

/// Like scrolled top-row, the redraw moves only the inverse cell. Hold it beyond the quiet
/// window as in a_wait_reads_the_row_that_a_late_draw_brings.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_draft_click_waits_for_the_inverse_cell_when_the_text_does_not_change() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let cmd = format!(r"{root}\System32\cmd.exe");
    let script =
        "echo row01 ab& set /p a=ready& ping -n 3 127.0.0.1 >nul& echo \x1b[1;2H\x1b[7mo\x1b[0m";
    let steps = [
        wait_for("prompt", "ready"),
        quick(keys("go", &["Enter"])),
        common::shell::wait_for_inverse("redrawn", 0, 1),
        wait_exit("exit"),
    ];
    let capture = probe.launch_program(
        &cmd,
        &["/d", "/s", "/c", script],
        &ws,
        (80, 24),
        &steps,
        &[],
    );
    assert_eq!(inverse_runs(capture.screen("redrawn")), [(0, 1, 2)]);
    assert_eq!(row(capture.screen("redrawn"), 0), "row01 ab");
}

/// One recorded input of a draft-clicks case and the screen after it: its rows (a 'same' step
/// repeats the rows before), its inverse cells and the clipboard writes after it.
struct DraftClick {
    label: String,
    input: Json,
    rows: Vec<String>,
    inverse: Vec<(usize, usize, usize)>,
    writes: Vec<String>,
}

fn draft_clicks_case<'a>(fixture: &'a Json, name: &str) -> &'a Json {
    fixture["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"))
}

/// The case's rows before its first input, and each input with the screen after it, as Ryuzi's
/// console draws them ([`without_replacement`]).
fn draft_clicks(case: &Json) -> (Vec<String>, Vec<DraftClick>) {
    let mut rows = vec![String::new(); 40];
    let mut start = Vec::new();
    let mut inputs = Vec::new();
    for step in case["steps"].array() {
        if let Some(listed) = step.get("rows") {
            rows = vec![String::new(); 40];
            for (at, text) in common::shell::fixture_rows(listed, 120, "") {
                rows[at] = text;
            }
        }
        let inverse: Vec<(usize, usize, usize)> = step["inverse"]
            .array()
            .iter()
            .map(|run| {
                let at = |i: usize| run[i].integer() as usize;
                (at(0), at(1), at(2))
            })
            .collect();
        let (shown, inverse) = without_replacement(&rows, &inverse);
        let Some(input) = step.get("input") else {
            start = shown;
            continue;
        };
        inputs.push(DraftClick {
            label: step["label"].str().to_owned(),
            input: input.clone(),
            rows: shown,
            inverse,
            writes: step["writes"].strings(),
        });
    }
    (start, inputs)
}

/// The recorded `rows` and `inverse` cells as Ryuzi's console draws them: the hidden U+202E,
/// which the comparator's console draws as one replacement cell, takes none in Ryuzi's
/// (prompt-cleaning-120x40.json's display-only rows, R54), so the cells after it are one to the
/// left. The rows of draft-clicks that show it hold narrow characters only.
fn without_replacement(
    rows: &[String],
    inverse: &[(usize, usize, usize)],
) -> (Vec<String>, Vec<(usize, usize, usize)>) {
    let mut moved = inverse.to_vec();
    let rows = rows
        .iter()
        .enumerate()
        .map(|(at, text)| {
            let Some(column) = text.chars().position(|c| c == '\u{fffd}') else {
                return text.clone();
            };
            for run in moved.iter_mut().filter(|run| run.0 == at && run.1 > column) {
                *run = (run.0, run.1 - 1, run.2 - 1);
            }
            text.replace('\u{fffd}', "")
        })
        .collect();
    (rows, moved)
}

/// Whether a recorded row is compared: the comparator's own header rows and the detailed
/// transcript's footer are other requirements', and a row masked as a Turn's spinner or tip is
/// drawn by its own timer.
fn draft_click_compared(text: &str) -> bool {
    !(text.contains("Claude Code v")
        || text.contains("API Usage Billing")
        || text
            .chars()
            .any(|c| matches!(c, '▐' | '▛' | '▜' | '▝' | '▘' | '▀'))
        || text.starts_with("  Showing detailed transcript")
        || text == "{spinner}"
        || text == "{tip}")
}

/// A row without the timed notices the comparison leaves out, whose recorded snapshots came
/// later after their start than the replay's: the effort notice of the launch's first seconds,
/// at the end of the notice row or of the classic footer, the editor hint the draft's second line
/// shows for 5 s (composer-editing-120x40.json timedEffects) and the 5 s notice of the removed
/// invisible characters (prompt-review-120x40.json).
fn untimed(text: &str) -> String {
    let text = text.trim_end_matches(' ');
    let text = text.strip_suffix("◐ medium · /effort").unwrap_or(text);
    let text = text.strip_suffix(EDITOR_HINT).unwrap_or(text);
    let text = text.trim_end_matches(' ');
    if text.trim_start().starts_with("Removed ") && text.ends_with("review and press Enter to send")
    {
        return String::new();
    }
    text.to_owned()
}

/// A recorded row without the comparator's timed agents suffix, which Ryuzi omits (ADR 0025).
fn without_agents_suffix(text: &str) -> String {
    text.strip_suffix(" · ← for agents")
        .unwrap_or(text)
        .to_owned()
}

/// The recorded rows among `compared` that changed from `before` to `after` and can be waited
/// for.
fn draft_click_changes(
    before: &[String],
    after: &[String],
    compared: &dyn Fn(usize) -> bool,
) -> Vec<(usize, String)> {
    (5..40)
        .filter(|&at| compared(at) && untimed(&before[at]) != untimed(&after[at]))
        .filter(|&at| draft_click_compared(&after[at]) && !after[at].contains('{'))
        .map(|at| (at, without_agents_suffix(&untimed(&after[at]))))
        .collect()
}

/// What a draft-clicks replay saw: the capture, the recorded inputs, the clipboard writes, the
/// prompts sent and the probe's home.
type DraftReplay = (Capture, Vec<DraftClick>, Vec<String>, Vec<String>, String);

/// Replays a draft-clicks case: its prompts against its replies, its draft, then each recorded
/// input, waiting for the changed rows or the inverse cell when only the cursor moved.
fn replay_draft_clicks(
    fixture: &Json,
    name: &str,
    compared: &dyn Fn(usize) -> bool,
) -> DraftReplay {
    let case = draft_clicks_case(fixture, name);
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    probe.write_settings(&case["settings"].to_text());
    let dir = probe.dir("mock");
    let replies = case["replies"].strings();
    let mut queue = Vec::new();
    for (at, reply) in replies.iter().enumerate() {
        let path = dir.join(format!("reply-{at}.sse"));
        let script = common::mock::text_script(&format!("msg_click_{at}"), reply);
        fs::write(&path, script).unwrap();
        queue.push(path.display().to_string());
    }
    let args: Vec<&str> = std::iter::once("--target-tools")
        .chain(
            queue
                .iter()
                .flat_map(|path| ["--queue-events", path.as_str()]),
        )
        .collect();
    let mock = MockProvider::start_with(&dir, &args);
    let log = probe.dir("clipboard").join("writes.jsonl");
    fs::write(&log, "").unwrap();
    let mut steps = vec![composer()];
    for (index, prompt) in case["prompts"].strings().iter().enumerate() {
        steps.extend([
            text(&format!("prompt-{index}"), prompt),
            keys(&format!("send-{index}"), &["Enter"]),
            wait_for(
                &format!("reply-{index}"),
                &format!("{}\n\n✻ ", replies[index]),
            ),
        ]);
    }
    let draft = &case["draft"];
    if let Some(typed) = draft.get("text") {
        steps.push(text("draft", typed.str()));
    } else if let Some(pasted) = draft.get("paste") {
        steps.push(paste("draft", pasted.str()));
    } else if let Some(lines) = draft.get("lines") {
        for (index, line) in lines.strings().iter().enumerate() {
            if index > 0 {
                steps.push(keys(&format!("draft-newline-{index}"), &["Ctrl+J"]));
            }
            steps.push(text(&format!("draft-{index}"), line));
        }
    }
    let (start, inputs) = draft_clicks(case);
    let changed = draft_click_changes(&vec![String::new(); 40], &start, compared);
    if !changed.is_empty() {
        let shown = common::shell::rows_text(&changed, 40);
        steps.push(wait_for("draft shown", &shown));
    }
    let mut before = start;
    let mut inverse_before: Vec<(usize, usize, usize)> = Vec::new();
    for input in &inputs {
        let label = &input.label;
        if label == "sent" {
            // Hold the final Enter until the mock has been read after the last edit.
            let edited = steps.pop().unwrap();
            steps.push(common::shell::checkpoint(edited));
        }
        let step = |label: &str| {
            if let Some(seq) = input.input.get("raw") {
                raw(label, seq.str())
            } else if let Some(typed) = input.input.get("text") {
                text(label, typed.str())
            } else {
                let names = input.input["keys"].strings();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                keys(label, &names)
            }
        };
        let changed = draft_click_changes(&before, &input.rows, compared);
        if label == "cross-drag-press" {
            // The recording crosses a blank notice row. A faster replay can
            // otherwise include the transcript drag's notice in the copy.
            steps.push(wait_gone("previous copy gone", "chars to clipboard"));
            steps.push(wait_gone("effort gone", "◐ medium · /effort"));
        }
        if !input.writes.is_empty() {
            let notice = match label.as_str() {
                "cross-drag-release" => "chars to clipboard",
                _ => input.rows[35].trim(),
            };
            steps.push(quick(step(&format!("{label} input"))));
            steps.push(wait_for(label, notice));
        } else if changed.is_empty() {
            // On motion wait for the new highlight, not the unchanged cursor. The pointer's path
            // draws a selection a step at a time, so a drag waits for both ends of the cells it
            // newly highlights.
            let fresh: Vec<&(usize, usize, usize)> = input
                .inverse
                .iter()
                .filter(|run| !inverse_before.contains(run))
                .collect();
            let cell = if label.ends_with("-drag-move") {
                input.inverse.first()
            } else {
                input.inverse.last()
            };
            if let (true, Some(&&(row, column, _)), Some(&&(last, _, end))) =
                (label.ends_with("-drag-move"), fresh.first(), fresh.last())
            {
                steps.push(quick(step(&format!("{label} input"))));
                if (row, column) != (last, end - 1) {
                    let start = format!("{label} start");
                    steps.push(common::shell::wait_for_inverse(&start, row, column));
                }
                steps.push(common::shell::wait_for_inverse(label, last, end - 1));
            } else if let Some(&(row, column, _)) = cell {
                steps.push(quick(step(&format!("{label} input"))));
                let click = input
                    .input
                    .get("raw")
                    .is_some_and(|seq| seq.str().ends_with('m'));
                steps.push(if click {
                    common::shell::wait_for_single_click(label, row, column)
                } else {
                    common::shell::wait_for_inverse(label, row, column)
                });
            } else {
                // No row changes and no cell is highlighted, so there is nothing drawn to wait
                // for: the snapshot is taken on a quiet screen.
                steps.push(step(label));
            }
        } else {
            // A reply is waited for with the completion row under it.
            let reply = changed.iter().find_map(|(_, text)| text.strip_prefix("● "));
            let shown = match reply {
                Some(reply) => format!("{reply}\n\n✻ "),
                None => common::shell::rows_text(&changed, 40),
            };
            steps.push(quick(step(&format!("{label} input"))));
            steps.push(wait_for(label, &shown));
        }
        before = input.rows.clone();
        inverse_before = input.inverse.clone();
    }
    steps.extend(common::shell::exit_by_ctrl_c_twice());
    let mut extra = vec![
        ("ANTHROPIC_BASE_URL", mock.base_url()),
        ("ANTHROPIC_MODEL", "claude-opus-5-5".into()),
        ("ANTHROPIC_SMALL_FAST_MODEL", "claude-haiku-5-5".into()),
        ("CLIPBOARD_STAND_IN_LOG", log.to_string_lossy().into_owned()),
    ];
    if let Json::Object(env) = &case["env"] {
        for (key, value) in env {
            let key = match key.as_str() {
                "CLAUDE_CODE_DISABLE_MOUSE_CLICKS" => "RYUZI_DISABLE_MOUSE_CLICKS",
                other => panic!("no Ryuzi name for {other}"),
            };
            extra.push((key, value.str().to_owned()));
        }
    }
    let mut before_enter = None;
    let capture = probe.launch_observed(
        &["--permission-mode", "default"],
        &ws,
        (120, 40),
        &steps,
        &extra,
        |record| {
            if record["action"].get("onStop").is_some() {
                before_enter = Some(sent_prompts(&mock));
            }
        },
    );
    assert_eq!(before_enter, Some(case["prompts"].strings()), "{name}");
    let sent = sent_prompts(&mock);
    assert_eq!(
        sent.len(),
        case["mainRequests"].integer() as usize,
        "{name}"
    );
    let writes = fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(|line| Json::parse(line)["stdin"].str().to_owned())
        .collect();
    let home = probe.home.display().to_string();
    (capture, inputs, writes, sent, home)
}

/// The rows of `screen` that differ from the `recorded` rows the comparison reads
/// ([`draft_click_compared`] and `compared`): '{completion}' is a completion row with any verb
/// and '{stamp}' a reply's clock; the timed notices are left out ([`untimed`]).
fn draft_click_differences(
    screen: &Json,
    recorded: &[String],
    compared: impl Fn(usize) -> bool,
    home: &str,
) -> Vec<String> {
    let mut differences = Vec::new();
    for (at, want) in recorded.iter().enumerate() {
        if !draft_click_compared(want) || !compared(at) {
            continue;
        }
        let want = without_agents_suffix(&untimed(want));
        let actual = untimed(&row(screen, at).replace(home, "<run>"));
        let same = if want == "{completion}" {
            actual.starts_with("✻ ")
        } else if let Some((_, model)) = want.split_once("{stamp} ") {
            actual.ends_with(&format!(" {model}"))
        } else {
            actual == want
        };
        if !same {
            differences.push(format!("row {at}: expected {want:?}, got {actual:?}"));
        }
    }
    differences
}

fn draft_click_failure(
    name: &str,
    label: &str,
    differences: &[String],
    screen: &Json,
    home: &str,
) -> String {
    let rows: Vec<String> = (0..40)
        .map(|at| format!("{at:2}|{}", row(screen, at).replace(home, "<run>")))
        .collect();
    format!(
        "{name} {label}:\n{}\n{}",
        differences.join("\n"),
        rows.join("\n")
    )
}

/// Replays `name` and compares, after each input, the rows and the inverse cells, at the end the
/// clipboard writes and the text Enter sent.
fn assert_draft_clicks(name: &str) {
    let fixture = common::fixture(DRAFT_CLICKS);
    let case = draft_clicks_case(&fixture, name);
    let compared = |at| name != "drag" || (36..=38).contains(&at);
    let (capture, inputs, writes, sent, home) = replay_draft_clicks(&fixture, name, &compared);
    let mut failures = Vec::new();
    let mut recorded_writes = Vec::new();
    for input in &inputs {
        let screen = capture.screen(&input.label);
        let mut differences = draft_click_differences(screen, &input.rows, compared, &home);
        let actual = inverse_runs(screen);
        if actual != input.inverse {
            differences.push(format!(
                "inverse: expected {:?}, got {actual:?}",
                input.inverse
            ));
        }
        if input.label == "cross-drag-release" {
            // Only the completion's verb and clock vary between launches.
            let mut lines = input.writes[0]
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            lines[2] = row(screen, 10).trim_end().chars().skip(2).collect();
            recorded_writes.push(lines.join("\n"));
        } else {
            recorded_writes.extend(input.writes.iter().cloned());
        }
        if !differences.is_empty() {
            let failure = draft_click_failure(name, &input.label, &differences, screen, &home);
            failures.push(failure);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert_eq!(writes, recorded_writes, "{name}: clipboard writes");
    assert_eq!(sent.last(), Some(&case["sent"].str().to_owned()), "{name}");
    assert_eq!(capture.exit_code(), 0);
}

/// fixtures/terminal/draft-clicks-120x40.json, single: a click inside a word, at its start and
/// on the cell after the text puts the cursor before the character under it, or at the text's
/// end; the pointer's cells, the rules, the footer row and the transcript area move nothing; of
/// two clicks in one write the second wins; Enter sends the marker where the last click put it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_click_in_a_one_row_draft_moves_its_cursor_as_recorded() {
    assert_draft_clicks("single");
}

/// draft-clicks, wrapped and broken: past a row's text the cursor goes before the space a word
/// wrap ended it with, or to the next row's start after a word broken at the edge; the indent of
/// a later row moves nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_click_on_either_side_of_a_soft_wrap_as_recorded() {
    assert_draft_clicks("wrapped");
    assert_draft_clicks("broken");
}

/// draft-clicks, explicit: either half of a wide character, the end of a short row and the row
/// after Ctrl+J.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_click_on_wide_characters_and_explicit_rows_as_recorded() {
    assert_draft_clicks("explicit");
}

/// draft-clicks, scrolled: a click maps through the rows scrolled away and the view recentres on
/// the new cursor row; the second click of one write is read on the view the first one left.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_click_in_a_scrolled_draft_as_recorded() {
    assert_draft_clicks("scrolled");
}

/// draft-clicks, empty and search: an empty draft and the history search take no click, and a
/// click after leaving the search moves the cursor.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_empty_draft_and_the_history_search_take_no_click_as_recorded() {
    assert_draft_clicks("empty");
    assert_draft_clicks("search");
}

/// draft-clicks, ctrlo: two Ctrl+O before and after a click keep the cursor the click put, and a
/// click in the detailed transcript moves nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_detailed_transcript_keeps_a_clicked_cursor_as_recorded() {
    assert_draft_clicks("ctrlo");
}

/// draft-clicks, vars-clicks and classic: with clicks off and in the classic renderer a click
/// leaves the cursor.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn clicks_off_and_the_classic_renderer_leave_the_draft_cursor_as_recorded() {
    assert_draft_clicks("vars-clicks");
    assert_draft_clicks("classic");
}

/// draft-clicks, vim: INSERT moves as without Vim; in NORMAL the cursor goes on the clicked
/// character, past a row's end to the line's end, where x deletes nothing; j then aims for the
/// clicked column.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_click_in_vim_modes_as_recorded() {
    assert_draft_clicks("vim");
}

/// draft-clicks, hidden and held: a hidden character takes no cell for a click; the draft held
/// for review after its removal maps as any other.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_click_around_a_hidden_character_and_on_a_held_draft_as_recorded() {
    assert_draft_clicks("hidden");
    assert_draft_clicks("held");
}

/// draft-clicks, drag: dragging within the draft, within the transcript or
/// up from the draft copies the highlighted cells and keeps the cursor.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_drag_from_the_draft_leaves_its_cursor_as_recorded() {
    assert_draft_clicks("drag");
}
