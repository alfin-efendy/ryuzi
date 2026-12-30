//! The composer's shell mode on a 120x40 pseudo console (seam AS2), its prompt history file
//! (AS4) and the requests the mock Provider logged, against the eight shell-mode fixtures
//! (fixtures/terminal/composer-shell-*-120x40.json) and shell-mode-long-output-120x40.json. The commands run in Ryuzi's own shell; where
//! a fixture's command ran the comparator's Python, a shell command prints the same text, with the
//! same line breaks.
//!
//! The pseudo-console tests build the harness with Cargo and need the inbox Windows console
//! host, so they run only when asked for: `cargo test -- --ignored`.

#![cfg(windows)]

mod common;

use std::fs;
use std::path::PathBuf;

use common::json::Json;
use common::mock::{text_script, MockProvider};
use common::shell::{
    assert_drawn_cursor, cell_styles, exit_by_ctrl_c_twice, keys, keys_apart, post, quick, resize,
    row, text, wait_for, wait_for_any, wait_gone, Capture, Probe, Step, PRODUCT, VERSION,
};
use ryuzi_engine::adapters::output::process;

const MODEL: &str = "claude-opus-5-5";

fn composer() -> Step {
    wait_for("composer", &format!("{PRODUCT} v{VERSION}"))
}

/// A fixture's case.
fn case(fixture: &str, name: &str) -> Json {
    let fixture = common::fixture(&format!("terminal/{fixture}"));
    fixture["expected"]["cases"][name].clone()
}

/// The `steps` of a fixture in the step form, by position.
fn steps_of(fixture: &str) -> Vec<Json> {
    common::fixture(&format!("terminal/{fixture}"))["steps"]
        .array()
        .to_vec()
}

/// Whether `actual` is `template` once {ruleFullWidth} and {padToN} are expanded and each other
/// placeholder stands for any text; U+00A0 counts as a space and trailing spaces are ignored.
fn fits(template: &str, actual: &str) -> bool {
    let mut template = template.replace("{ruleFullWidth}", &"─".repeat(120));
    while let Some(at) = template.find("{padTo") {
        let end = at + template[at..].find('}').unwrap();
        let column: usize = template[at + 6..end].parse().unwrap();
        let before: usize = template[..at].chars().count();
        let pad = " ".repeat(column.saturating_sub(before));
        template.replace_range(at..=end, &pad);
    }
    let actual = actual.replace('\u{a0}', " ");
    let actual = actual.trim_end();
    let template = template.trim_end();
    let mut pieces = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        pieces.push(&rest[..open]);
        rest = &rest[open + close + 1..];
    }
    pieces.push(rest);
    if pieces.len() == 1 {
        return actual == template;
    }
    let (first, last) = (pieces[0], pieces[pieces.len() - 1]);
    if !actual.starts_with(first)
        || !actual.ends_with(last)
        || actual.len() < first.len() + last.len()
    {
        return false;
    }
    let mut middle = &actual[first.len()..actual.len() - last.len()];
    for piece in &pieces[1..pieces.len() - 1] {
        match middle.find(piece) {
            Some(at) => middle = &middle[at + piece.len()..],
            None => return false,
        }
    }
    true
}

/// Compares the rows of a fixture step, `{"row": "text"}`, with `replace` applied to each
/// template first.
fn check_rows(screen: &Json, rows: &Json, replace: &dyn Fn(&str) -> String, context: &str) {
    let Json::Object(members) = rows else {
        panic!("{context}: rows is not an object");
    };
    for (index, template) in members {
        let index: usize = index.parse().unwrap();
        let template = replace(template.str());
        let actual = row(screen, index);
        assert!(
            fits(&template, &actual),
            "{context}: row {index}: {actual:?} is not {template:?}"
        );
    }
}

/// Compares a step's rows and drawn cursor, in either form the fixtures use.
fn check_step(screen: &Json, step: &Json, replace: &dyn Fn(&str) -> String, context: &str) {
    if let Some(rows) = step.get("rows") {
        check_rows(screen, rows, replace, context);
    }
    match step.get("drawnCursor") {
        Some(Json::Array(at)) => assert_drawn_cursor(
            screen,
            at[0].integer() as usize,
            at[1].integer() as usize,
            context,
        ),
        Some(at) => assert_drawn_cursor(
            screen,
            at["row"].integer() as usize,
            at["column"].integer() as usize,
            context,
        ),
        None => {}
    }
}

/// The running command's row two seconds on, as recorded, or later: a loaded machine can draw no
/// frame for a whole second.
const RUNNING: [&str; 4] = [
    "Running… (2s)",
    "Running… (3s)",
    "Running… (4s)",
    "Running… (5s)",
];

/// Compares the screen of a [`RUNNING`] wait with the recorded one, but for the second it shows.
fn check_running(screen: &Json, step: &Json, replace: &dyn Fn(&str) -> String) {
    let rows = screen["rows"].strings();
    let shown = |text: &&str| rows.iter().any(|row| row.contains(text));
    let shown = RUNNING.into_iter().find(shown).expect("the running row");
    let replace = |text: &str| replace(text).replace(RUNNING[0], shown);
    check_step(screen, step, &replace, "running");
}

fn same(text: &str) -> String {
    text.to_owned()
}

/// A launch with the mock Provider answering the main Model with `replies` in order, the user
/// settings `settings`, and `history` as the prompt history file's lines (`{ws}` standing for
/// the workspace).
struct Launch {
    started: u64,
    probe: Probe,
    ws: PathBuf,
    capture: Capture,
    log: Vec<Json>,
}

impl Launch {
    fn run(
        replies: &[&str],
        manual: bool,
        settings: Option<&str>,
        history: Option<&str>,
        steps: impl FnOnce(&str) -> Vec<Step>,
    ) -> Launch {
        Launch::run_core(replies, manual, settings, history, &[], |_, mock| {
            steps(mock)
        })
    }

    /// As [`Launch::run`], the steps made with the probe.
    fn run_in(
        replies: &[&str],
        manual: bool,
        settings: Option<&str>,
        history: Option<&str>,
        steps: impl FnOnce(&Probe) -> Vec<Step>,
    ) -> Launch {
        Launch::run_core(replies, manual, settings, history, &[], |probe, _| {
            steps(probe)
        })
    }

    fn run_core(
        replies: &[&str],
        manual: bool,
        settings: Option<&str>,
        history: Option<&str>,
        env: &[(&'static str, String)],
        steps: impl FnOnce(&Probe, &str) -> Vec<Step>,
    ) -> Launch {
        let probe = Probe::with_short_home();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        if let Some(settings) = settings {
            probe.write_settings(settings);
        }
        if let Some(history) = history {
            let ws = ws.display().to_string().replace('\\', "\\\\");
            fs::write(
                probe.profile.join("history.jsonl"),
                history.replace("{ws}", &ws),
            )
            .unwrap();
        }
        let root = probe.dir("mock");
        let mut args: Vec<String> = vec!["--target-model".into(), MODEL.into()];
        if manual {
            args.push("--manual-ticks".into());
        }
        args.extend(["--reply".into(), "ok".into()]);
        for (i, reply) in replies.iter().enumerate() {
            let path = root.join(format!("reply{i}.sse"));
            fs::write(&path, text_script(&format!("msg_shell_{i}"), reply)).unwrap();
            args.extend(["--queue-events".into(), path.display().to_string()]);
        }
        let mock =
            MockProvider::start_with(&root, &args.iter().map(String::as_str).collect::<Vec<_>>());
        let mut steps = steps(&probe, &mock.base_url());
        steps.extend(exit_by_ctrl_c_twice());
        let started = process::now_ms();
        let mut set = vec![
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
        ];
        set.extend_from_slice(env);
        let capture = probe.launch_with(&[], &ws, (120, 40), &steps, &set);
        let log = mock.finish_log();
        Launch {
            started,
            probe,
            ws,
            capture,
            log,
        }
    }

    /// The bodies of the requests to the main Model, in arrival order.
    fn requests(&self) -> Vec<Json> {
        self.log
            .iter()
            .filter(|r| r["type"].str() == "request")
            .map(|r| Json::parse(r["bodyUtf8"].str()))
            .filter(|body| body["model"].str() == MODEL && !is_title(body))
            .collect()
    }

    /// The display values of the prompt history file.
    fn history(&self) -> Vec<String> {
        self.probe
            .history()
            .iter()
            .map(|entry| {
                let Json::Object(fields) = entry else {
                    panic!("expected a history record");
                };
                assert_eq!(
                    fields
                        .iter()
                        .map(|(key, _)| key.as_str())
                        .collect::<Vec<_>>(),
                    [
                        "display",
                        "pastedContents",
                        "timestamp",
                        "project",
                        "sessionId"
                    ]
                );
                assert_eq!(entry["project"].str(), self.ws.to_string_lossy());
                assert_eq!(entry["pastedContents"], Json::Object(Vec::new()));
                entry["display"].str().to_owned()
            })
            .collect()
    }

    fn screen(&self, label: &str) -> &Json {
        self.capture.screen(label)
    }

    /// The file a block's preview names as the whole output, in the Session's folder for them.
    fn saved_file(&self, block: &str) -> PathBuf {
        let (_, rest) = block.split_once("Full output saved to: ").unwrap();
        let path = PathBuf::from(rest.lines().next().unwrap());
        let folder = path.parent().unwrap();
        assert!(folder.ends_with("tool-results"), "{}", path.display());
        assert!(path.starts_with(self.probe.profile.join("projects")));
        path
    }

    /// A command opening the conversation carries the date. The next
    /// request repeats that date as a string before the first reply.
    fn check_shell_date(&self, requests: &[Json]) {
        assert_eq!(roles(&requests[0]), ["user", "system"]);
        let content = &requests[0]["messages"][1]["content"];
        assert_eq!(content.array().len(), 1);
        let date = content[0]["text"].str();
        assert!(date.contains("UTC"), "{date}");
        assert!(
            [self.started, process::now_ms()]
                .iter()
                .any(|&ms| date.contains(&process::iso_time(ms)[..10])),
            "{date}"
        );
        if let Some(next) = requests.get(1) {
            assert_eq!(
                roles(next),
                ["user", "system", "assistant", "user", "system"]
            );
            assert_eq!(next["messages"][1]["content"].str(), date);
        }
    }
}

/// Whether a request names the Session: its one message asks for a title.
fn is_title(body: &Json) -> bool {
    body["messages"].array().len() == 1
        && texts(&body["messages"][0])
            .iter()
            .any(|text| text.contains("<session>"))
}

/// A message's texts: its string, or each block's text.
fn texts(message: &Json) -> Vec<String> {
    match &message["content"] {
        Json::String(text) => vec![text.clone()],
        Json::Array(blocks) => blocks.iter().map(|b| b["text"].str().to_owned()).collect(),
        other => panic!("content {other:?}"),
    }
}

/// The roles of a request's messages.
fn roles(body: &Json) -> Vec<String> {
    body["messages"]
        .array()
        .iter()
        .map(|m| m["role"].str().to_owned())
        .collect()
}

/// The texts of a command's blocks in a user message: from its caveat or input on, without the
/// reminders before them.
fn shell_blocks(message: &Json) -> Vec<String> {
    let texts = texts(message);
    let first = texts
        .iter()
        .position(|t| t.starts_with("<bash-input>") || t.starts_with("<local-command-caveat>"))
        .unwrap_or_else(|| panic!("no shell block in {texts:?}"));
    texts[first..].to_vec()
}

/// The reminders that open the first prompt's message: every block before the command's.
fn reminders_before(message: &Json) -> usize {
    let texts = texts(message);
    texts
        .iter()
        .position(|t| t.starts_with("<bash-input>") || t.starts_with("<local-command-caveat>"))
        .unwrap()
}

/// AC3: the caveat's tags and its four facts in Ryuzi's words: it names Ryuzi and not the
/// comparator, says the command was run directly there, that it is no request for the Model,
/// that its output went straight to the user and that it stays as context for later messages;
/// and it is not the comparator's sentence.
fn check_caveat(text: &str) {
    assert!(text.starts_with("<local-command-caveat>"), "{text:?}");
    assert!(text.ends_with("</local-command-caveat>\n"), "{text:?}");
    assert!(
        text.contains("Ryuzi") && !text.contains("Claude"),
        "{text:?}"
    );
    assert!(text.contains("ran it directly"), "run directly: {text:?}");
    assert!(
        text.contains("no request for you"),
        "not a request: {text:?}"
    );
    assert!(
        text.contains("output was shown straight to the user"),
        "output: {text:?}"
    );
    assert!(
        text.contains("context for the later messages"),
        "context: {text:?}"
    );
    assert!(
        !text.contains("not sent to you as a request"),
        "copied: {text:?}"
    );
    assert!(
        !text.contains("recorded here as context"),
        "copied: {text:?}"
    );
}

/// composer-shell-mode-120x40.json, cx-bang: '!' enters shell mode, the command runs, its
/// output and the reply follow, and the next prompt carries both.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_mode_runs_a_command_and_sends_its_output() {
    let case = case("composer-shell-mode-120x40.json", "cx-bang");
    let run = Launch::run(&["BANG_REPLY", "BANG_EXTRA"], false, None, None, |_| {
        vec![
            composer(),
            text("bang-mode", "!"),
            text("type-cmd", "echo bang-one"),
            keys("submit-cmd", &["Enter"]),
            wait_for("snap-cmd", "● BANG_REPLY"),
            text("type-ask", "What did I run?"),
            keys("submit-ask", &["Enter"]),
            wait_for("ask", "● BANG_EXTRA"),
        ]
    });
    assert_eq!(run.capture.exit_code(), 0);
    for step in case["steps"].array() {
        let label = step["after"].str();
        let mut step = step.clone();
        // The command can finish before the submit snapshot. The effort notice
        // expires on its own timer.
        match label {
            "submit-cmd" => drop_rows(&mut step, &["7", "39"]),
            "ask" => drop_rows(&mut step, &["35"]),
            _ => {}
        }
        check_step(
            run.screen(label),
            &step,
            &|t| t.replace(" · ← for agents", ""),
            label,
        );
    }
    let requests = run.requests();
    assert_eq!(requests.len(), 2, "two main requests");
    let first = &requests[0];
    run.check_shell_date(&requests);
    assert!(
        reminders_before(&first["messages"][0]) > 0,
        "the reminders open the message"
    );
    assert_eq!(
        shell_blocks(&first["messages"][0]),
        [
            "<bash-input>echo bang-one</bash-input>\n",
            "<bash-stdout>bang-one</bash-stdout><bash-stderr></bash-stderr>"
        ]
    );
    let second = &requests[1];
    assert_eq!(
        shell_blocks(&second["messages"][0]),
        shell_blocks(&first["messages"][0])
    );
    assert_eq!(texts(&second["messages"][2]), ["BANG_REPLY"]);
    assert_eq!(texts(&second["messages"][3]), ["What did I run?"]);
    assert!(texts(&second["messages"][4])[0].starts_with("# Environment"));
    assert_eq!(run.history(), ["!echo bang-one", "What did I run?"]);
}

/// ADR 0036 also applies to the request after a command. Keep the local result
/// visible and tell the user why the Model did not answer.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_mode_shows_a_refused_request_after_the_output() {
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let mut steps = vec![
        composer(),
        text("command", "!echo bang-one"),
        keys("submit", &["Enter"]),
        wait_for("result", "⎿ \u{a0}bang-one"),
    ];
    steps.extend(exit_by_ctrl_c_twice());
    let capture = probe.launch_with(
        &["--model", "nowhere::some-model"],
        &ws,
        (120, 40),
        &steps,
        &[],
    );
    assert_eq!(row(capture.screen("result"), 7), "  ⎿ \u{a0}bang-one");
    assert!((8..35)
        .any(|i| row(capture.screen("result"), i).contains("Not logged in to provider: nowhere")));
    probe.assert_no_provider_request();
}

/// The program each fixture's `{python}` ran, as a shell script at a 51-character path with
/// forward slashes, as `{python}` and `{pythonFwd}` were: it prints what the comparator's Python
/// printed for each command, with the same line breaks and exit code, and sleeps for the
/// `time.sleep(20)` cases (6 s: long enough for their keys).
const PYTHON: &str = "#!/bin/sh\n\
case \"$3\" in\n\
*What*) printf '  File \"<string>\", line 1\\r\\n    import time; time.sleep(20)What\\r\\n                               ^^^^\\r\\nSyntaxError: invalid syntax\\r\\n' >&2; exit 1;;\n\
*ERR_RHO*) printf 'ERR_RHO\\r\\n' >&2; exit 3;;\n\
*OUT_ONE*) printf 'OUT_ONE\\r\\n'; exit 3;;\n\
*sleep*) sleep 6;;\n\
*range*) i=1; while [ $i -le 300 ]; do printf 'LINE_%03d\\r\\n' $i; i=$((i+1)); done;;\n\
esac\n";

/// Writes [`PYTHON`] in the probe and returns its path with forward slashes, 51 characters long.
fn python(probe: &Probe) -> String {
    let base = probe.dir("py").display().to_string().replace('\\', "/");
    let pad = 51usize
        .checked_sub(base.len() + "/".len() + "/python".len())
        .filter(|pad| *pad > 0)
        .unwrap_or_else(|| panic!("the probe root is too long for a 51-character path: {base}"));
    let dir = format!("{base}/{}", "p".repeat(pad));
    fs::create_dir(&dir).unwrap();
    fs::write(format!("{dir}/python"), PYTHON).unwrap();
    let path = format!("{dir}/python");
    assert_eq!(path.chars().count(), 51);
    path
}

/// Each fixture template with `{python}` and `{pythonFwd}` as `python`, and without the agents
/// hint Ryuzi's footer leaves out (ADR 0025).
fn with_python(python: &str) -> impl Fn(&str) -> String + '_ {
    move |text: &str| {
        text.replace("{python}", python)
            .replace("{pythonFwd}", python)
            .replace(" · ← for agents", "")
    }
}

/// Runs a step-form fixture's launch with its program at `python`'s path.
fn launch_with_python(
    replies: &[&str],
    settings: Option<&str>,
    steps: impl FnOnce(&str) -> Vec<Step>,
) -> (Launch, String) {
    let mut path = String::new();
    let launch = Launch::run_in(replies, false, settings, None, |probe| {
        path = python(probe);
        steps(&path)
    });
    (launch, path)
}

/// composer-shell-mode-120x40.json, cx-bang-leave: Backspace and Esc on the empty shell draft
/// leave shell mode, and a '!' after other text is part of the draft; nothing is recorded.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn shell_mode_is_left_and_only_a_leading_bang_enters_it() {
    let case = case("composer-shell-mode-120x40.json", "cx-bang-leave");
    let run = Launch::run(&["UNUSED"], false, None, None, |_| {
        vec![
            composer(),
            text("snap-bang-1", "!"),
            keys("after-bs", &["Backspace"]),
            text("snap-bang-2", "!"),
            keys("after-esc", &["Esc"]),
            text("abc", "abc"),
            text("snap-abc-bang", "!"),
        ]
    });
    for step in case["steps"].array() {
        let label = step["after"].str();
        // Row 35's effort notice ends on a timer the steps do not keep.
        let mut step = step.clone();
        drop_rows(&mut step, &["35"]);
        check_step(run.screen(label), &step, &with_python(""), label);
    }
    assert!(run.requests().is_empty());
    assert!(!run.probe.profile.join("history.jsonl").exists());
}

/// Leaves out `rows` of a fixture step.
fn drop_rows(step: &mut Json, rows: &[&str]) {
    if let Json::Object(members) = step {
        for (name, value) in members.iter_mut() {
            if let (true, Json::Object(listed)) = (name == "rows", value) {
                listed.retain(|(row, _)| !rows.contains(&row.as_str()));
            }
        }
    }
}

/// composer-shell-mode-120x40.json, cx-bang-fail, and composer-shell-exit-code-120x40.json: a
/// command that fails shows what it printed, and its request carries it whole, CRLF included, as
/// standard error with no exit status.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_failing_command_sends_its_output_as_standard_error() {
    let case = case("composer-shell-mode-120x40.json", "cx-bang-fail");
    let (run, py) = launch_with_python(&["UNUSED"], None, |py| {
        vec![
            composer(),
            text("bang", "!"),
            text(
                "type-cmd",
                &format!(
                    "{py} -I -c \"import sys; print('ERR_RHO', file=sys.stderr); sys.exit(3)\""
                ),
            ),
            keys("submit-cmd", &["Enter"]),
            wait_for("snap-err", "● UNUSED"),
        ]
    });
    for step in case["steps"].array() {
        let label = step["after"].str();
        let mut step = step.clone();
        if label == "submit-cmd" {
            drop_rows(&mut step, &["8", "39"]);
        }
        check_step(run.screen(label), &step, &with_python(&py), label);
    }
    let requests = run.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        shell_blocks(&requests[0]["messages"][0]),
        [
            format!("<bash-input>{py} -I -c \"import sys; print('ERR_RHO', file=sys.stderr); sys.exit(3)\"</bash-input>\n"),
            "<bash-stdout></bash-stdout><bash-stderr>ERR_RHO\r\n</bash-stderr>".to_owned(),
        ]
    );

    assert_eq!(
        run.history(),
        [format!(
            "!{py} -I -c \"import sys; print('ERR_RHO', file=sys.stderr); sys.exit(3)\""
        )]
    );

    let steps = steps_of("composer-shell-exit-code-120x40.json");
    let (run, py) = launch_with_python(&["EXIT_REPLY", "EXIT_EXTRA"], None, |py| {
        vec![
            composer(),
            text("bang", "!"),
            text(
                "type-cmd",
                &format!("{py} -I -c \"import sys; print('OUT_ONE'); sys.exit(3)\""),
            ),
            keys("submit", &["Enter"]),
            wait_for("cmd", "● EXIT_REPLY"),
            text("type-ask", "What did I run?"),
            keys("submit-ask", &["Enter"]),
            wait_for("ask", "● EXIT_EXTRA"),
        ]
    });
    check_step(
        run.screen("cmd"),
        &steps[1],
        &with_python(&py),
        "exit-code cmd",
    );
    check_step(
        run.screen("ask"),
        &steps[2],
        &with_python(&py),
        "exit-code ask",
    );
    let requests = run.requests();
    assert_eq!(requests.len(), 2);
    let blocks = shell_blocks(&requests[0]["messages"][0]);
    assert_eq!(
        blocks,
        [
            format!("<bash-input>{py} -I -c \"import sys; print('OUT_ONE'); sys.exit(3)\"</bash-input>\n"),
            "<bash-stdout></bash-stdout><bash-stderr>OUT_ONE\r\n</bash-stderr>".to_owned(),
        ]
    );
    run.check_shell_date(&requests);
    assert_eq!(shell_blocks(&requests[1]["messages"][0]), blocks);
    assert_eq!(
        run.history(),
        [
            format!("!{py} -I -c \"import sys; print('OUT_ONE'); sys.exit(3)\""),
            "What did I run?".to_owned()
        ]
    );
}

/// composer-shell-mode-120x40.json, cx-bang-busy: a shell command typed while a Turn runs waits
/// as '! echo busy-two', runs after the reply and its output goes with the next request.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_shell_command_typed_during_a_turn_waits_for_it() {
    let case = case("composer-shell-mode-120x40.json", "cx-bang-busy");
    let run = Launch::run(&["BUSY_DONE", "SECOND_DONE"], true, None, None, |mock| {
        vec![
            composer(),
            text("type-p1", "Wait please."),
            keys("submit-p1", &["Enter"]),
            text("type-bang", "!echo busy-two"),
            keys("queue", &["Enter"]),
            wait_for("send-bang-busy", "! echo busy-two"),
            quick(post("release", &format!("{mock}/__mock/tick?n=100"))),
            wait_for("snap-after", "● SECOND_DONE"),
        ]
    });
    let steps = case["steps"].array();
    let mut queued = steps[1].clone();
    // The spinner and effort notice change on timers.
    drop_rows(&mut queued, &["34", "35"]);
    check_step(
        run.screen("send-bang-busy"),
        &queued,
        &with_python(""),
        "send-bang-busy",
    );
    let mut after = steps[3].clone();
    // Row 35's effort notice ends on a timer the steps do not keep.
    drop_rows(&mut after, &["35"]);
    check_step(
        run.screen("snap-after"),
        &after,
        &|t: &str| t.replace("for 6s", "for {seconds}"),
        "snap-after",
    );
    let requests = run.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(roles(&requests[1]), ["user", "system", "assistant", "user"]);
    assert_eq!(
        texts(&requests[1]["messages"][3]),
        [
            "<bash-input>echo busy-two</bash-input>\n",
            "<bash-stdout>busy-two</bash-stdout><bash-stderr></bash-stderr>"
        ]
    );
    assert_eq!(run.history(), ["Wait please.", "!echo busy-two"]);
}

/// composer-shell-history-120x40.json: Up in shell mode recalls the shell command with the
/// history rule; the ordinary composer's Up does not.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn up_recalls_shell_commands_in_shell_mode_only() {
    let steps = steps_of("composer-shell-history-120x40.json");
    let run = Launch::run(&["HIST_UNUSED"], false, None, None, |_| {
        vec![
            composer(),
            text("bang", "!"),
            text("type-cmd", "echo first-cmd"),
            keys("submit", &["Enter"]),
            wait_for("cmd", "● HIST_UNUSED"),
            text("bang-2", "!"),
            keys("up", &["Up"]),
            keys("esc", &["Esc"]),
            wait_gone("esc-done", "esc again to clear"),
            keys("ctrl-u", &["Ctrl+U"]),
            keys("esc-2", &["Esc"]),
            keys("up-2", &["Up"]),
        ]
    });
    let labels = ["", "cmd", "up", "esc-done", "ctrl-u", "esc-2", "up-2"];
    for (step, label) in steps.iter().zip(labels).skip(1) {
        check_step(run.screen(label), step, &same, label);
    }
    assert!(
        row(run.screen("up"), 36).contains("History 1/1"),
        "the history rule"
    );
    assert!(!row(run.screen("up-2"), 36).contains("History"));
    assert_eq!(run.requests().len(), 1);
    run.check_shell_date(&run.requests());
    assert_eq!(run.history(), ["!echo first-cmd"]);
}

/// composer-shell-escape-120x40.json: Esc stops the running command, which comes back as a shell
/// draft; the edited command's request carries the caveat before its blocks, and nothing of the
/// stopped run.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn esc_stops_a_command_and_gives_it_back_as_a_draft() {
    let steps = steps_of("composer-shell-escape-120x40.json");
    let (run, py) = launch_with_python(&["STOP_REPLY", "STOP_EXTRA"], None, |py| {
        vec![
            composer(),
            text("bang", "!"),
            text(
                "type-cmd",
                &format!("{py} -I -c \"import time; time.sleep(20)\""),
            ),
            keys("submit", &["Enter"]),
            wait_for_any("running", &RUNNING),
            keys("stopped", &["Esc"]),
            wait_for("restored", "! for shell mode"),
            text("type-more", "What happened?"),
            keys("submit-more", &["Enter"]),
            wait_for("replied", "● STOP_REPLY"),
        ]
    });
    let replace = with_python(&py);
    check_running(run.screen("running"), &steps[1], &replace);
    assert_eq!(
        row(run.screen("running"), 8),
        "     (ctrl+b to run in background)"
    );
    let mut restored = steps[2].clone();
    // Row 35's effort notice ends on a timer the steps do not keep.
    drop_rows(&mut restored, &["35"]);
    check_step(run.screen("restored"), &restored, &replace, "restored");
    check_step(run.screen("replied"), &steps[3], &replace, "replied");
    assert_eq!(
        run.history(),
        [
            format!("!{py} -I -c \"import time; time.sleep(20)\""),
            format!("!{py} -I -c \"import time; time.sleep(20)\"What happened?"),
        ]
    );
    let requests = run.requests();
    assert_eq!(requests.len(), 1, "no request for the stopped command");
    run.check_shell_date(&requests);
    let blocks = shell_blocks(&requests[0]["messages"][0]);
    assert_eq!(blocks.len(), 3);
    check_caveat(&blocks[0]);
    assert_eq!(
        blocks[1],
        format!(
            "<bash-input>{py} -I -c \"import time; time.sleep(20)\"What happened?</bash-input>\n"
        )
    );
    assert_eq!(
        blocks[2],
        "<bash-stdout></bash-stdout><bash-stderr>  File \"&lt;string&gt;\", line 1\r\n    import time; time.sleep(20)What\r\n                               ^^^^\r\nSyntaxError: invalid syntax\r\n</bash-stderr>"
    );
}

/// The classic renderer prints a command only with its output, also one that is taller than the
/// screen while it runs.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_classic_renderer_prints_the_output_of_a_command_taller_than_the_screen() {
    let words = "word ".repeat(150);
    let run = Launch::run(
        &["SEEN_REPLY"],
        false,
        Some(r#"{"theme":"auto","tui":"default"}"#),
        None,
        |_| {
            vec![
                composer(),
                resize("small", 60, 12),
                text("bang", "!"),
                text(
                    "type-cmd",
                    &format!("sleep 2; echo OUT-$((40+2)); : {words}LAST"),
                ),
                keys("submit", &["Enter"]),
                wait_for("running", "Running…"),
                wait_for("replied", "● SEEN_REPLY"),
            ]
        },
    );
    let rows = run.capture.transcript();
    let count = |of: &str| rows.iter().filter(|row| row.contains(of)).count();
    assert_eq!(count("! sleep 2; echo OUT-$((40+2));"), 1, "{rows:#?}");
    assert_eq!(count("OUT-42"), 1, "{rows:#?}");
    assert_eq!(count("Running…"), 0, "{rows:#?}");
    assert_eq!(count("LAST"), 1, "{rows:#?}");
    assert_eq!(count("● SEEN_REPLY"), 1, "{rows:#?}");
}

/// composer-shell-background-120x40.json: Ctrl+B moves the running command to the background,
/// its row says where its output goes, and its end draws the background row and sends the caveat,
/// the command's blocks and the notice that the existing notice builds.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_b_moves_a_command_to_the_background() {
    let steps = steps_of("composer-shell-background-120x40.json");
    let (run, py) = launch_with_python(&["BG_UNUSED"], None, |py| {
        vec![
            composer(),
            text("bang", "!"),
            text(
                "type-cmd",
                &format!("{py} -I -c \"import time; time.sleep(20)\""),
            ),
            keys("submit", &["Enter"]),
            wait_for_any("running", &RUNNING),
            keys("move", &["Ctrl+B"]),
            wait_for("moved", "1 shell · ↓ to manage"),
            keys_apart("ask", &["Ctrl+C", "Ctrl+C"], 100),
            wait_for("dialog", "Background work is running"),
            wait_for("ended", "● BG_UNUSED"),
            keys("close", &["Esc"]),
        ]
    });
    let replace = with_python(&py);
    check_running(run.screen("running"), &steps[1], &replace);
    let description = steps[3]["rows"]["33"]
        .str()
        .replace("{pythonPrefix}", &py[..49]);
    assert_eq!(row(run.screen("dialog"), 33), description);
    assert_eq!(row(run.screen("ended"), 33), description);
    assert_eq!(row(run.screen("dialog"), 27), "");
    assert_eq!(
        row(run.screen("ended"), 39),
        "  Enter to confirm · Esc to cancel"
    );
    assert_eq!(
        run.history(),
        [format!("!{py} -I -c \"import time; time.sleep(20)\"")]
    );
    let mut moved = steps[2].clone();
    // The output file is under Ryuzi's own temporary folder (ADR 0004).
    // Row 35's effort notice ends on a timer the steps do not keep.
    drop_rows(&mut moved, &["8", "9", "35"]);
    check_step(run.screen("moved"), &moved, &replace, "moved");
    assert_eq!(
        row(run.screen("moved"), 6),
        format!("! {py} -I -c \"import time; time.sleep(20)\"")
    );
    assert_eq!(
        row(run.screen("moved"), 39),
        "  ⏸ manual mode on · 1 shell · ↓ to manage"
    );
    // They stand a row higher where the output file's path takes one row, not two.
    let ended = run.screen("ended");
    let first = (0..40).find(|at| row(ended, *at).starts_with("● Background command"));
    for at in [11, 12, 14] {
        let want = replace(steps[4]["rows"][at.to_string().as_str()].str());
        assert_eq!(row(ended, first.unwrap() + at - 11), want);
    }
    let requests = run.requests();
    assert_eq!(requests.len(), 1);
    let blocks = shell_blocks(&requests[0]["messages"][0]);
    assert_eq!(blocks.len(), 4);
    run.check_shell_date(&requests);
    check_caveat(&blocks[0]);
    assert_eq!(
        blocks[1],
        format!("<bash-input>{py} -I -c \"import time; time.sleep(20)\"</bash-input>\n")
    );
    let moved = blocks[2]
        .strip_prefix("<bash-stdout>Command was manually backgrounded by user with ID: ")
        .unwrap_or_else(|| panic!("{:?}", blocks[2]));
    assert!(
        moved.ends_with(".output.</bash-stdout><bash-stderr></bash-stderr>\n"),
        "{moved:?}"
    );
    let notice = &blocks[3];
    for part in [
        "<system-reminder>",
        "<task-notification>",
        &format!("{py} -I -c \"import time; time.sleep(20)\""),
        "completed",
        "exit code 0",
    ] {
        assert!(notice.contains(part), "{part:?} in {notice:?}");
    }
    assert!(
        notice.contains("Ryuzi sent this notice on its own"),
        "Ryuzi's NOTICE: {notice:?}"
    );
}

/// composer-shell-long-output-120x40.json: all 300 lines are drawn, the screen showing the last
/// of them, and the request carries them whole.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_long_output_is_drawn_and_sent_whole() {
    let steps = steps_of("composer-shell-long-output-120x40.json");
    let (run, py) = launch_with_python(&["LONG_REPLY", "LONG_EXTRA"], None, |py| {
        vec![
            composer(),
            text("bang", "!"),
            text(
                "type-cmd",
                &format!("{py} -I -c \"for i in range(1,301): print(f'LINE_{{i:03d}}')\""),
            ),
            keys("submit", &["Enter"]),
            wait_for("cmd", "● LONG_REPLY"),
            text("type-ask", "What did I run?"),
            keys("submit-ask", &["Enter"]),
            wait_for("ask", "● LONG_EXTRA"),
        ]
    });
    let replace = with_python(&py);
    check_step(run.screen("cmd"), &steps[1], &replace, "cmd");
    check_step(run.screen("ask"), &steps[2], &replace, "ask");
    let requests = run.requests();
    assert_eq!(requests.len(), 2);
    let lines: Vec<String> = (1..=300).map(|i| format!("LINE_{i:03}")).collect();
    run.check_shell_date(&requests);
    let command = format!("{py} -I -c \"for i in range(1,301): print(f'LINE_{{i:03d}}')\"");
    assert_eq!(
        run.history(),
        [format!("!{command}"), "What did I run?".into()]
    );
    assert_eq!(
        shell_blocks(&requests[0]["messages"][0]),
        [
            format!("<bash-input>{command}</bash-input>\n"),
            format!(
                "<bash-stdout>{}</bash-stdout><bash-stderr></bash-stderr>",
                lines.join("\r\n")
            )
        ]
    );
}

/// The first and the last 90 characters of `text`, as the recording keeps a long one.
fn ends(text: &str) -> (String, String) {
    let chars: Vec<char> = text.chars().collect();
    let end = chars.len().saturating_sub(90);
    (
        chars.iter().take(90).collect(),
        chars[end..].iter().collect(),
    )
}

/// Replays case `name` of shell-mode-long-output-120x40.json, a command that printed about
/// 100,000 characters, with `more` steps after its reply, and compares its screen and its blocks:
/// the launch and the case. A failure prints the ends of a block, never all of it.
fn long_output(name: &str, more: Vec<Step>) -> (Launch, Json) {
    let fixture = common::fixture("terminal/shell-mode-long-output-120x40.json");
    let mut cases = fixture["cases"].array().iter();
    let case = cases.find(|case| case["name"].str() == name).unwrap();
    let env: Vec<_> = (case["env"].get("BASH_DEFAULT_TIMEOUT_MS"))
        .map(|ms| ("BASH_DEFAULT_TIMEOUT_MS", ms.str().to_owned()))
        .into_iter()
        .collect();
    let typed = case["typed"][1].str();
    let run = Launch::run_core(&["WHOLE_REPLY"], false, None, None, &env, |_, _| {
        let mut steps = vec![
            composer(),
            text("bang", "!"),
            text("type-cmd", typed),
            keys("submit", &["Enter"]),
            wait_for("cmd", "● WHOLE_REPLY"),
        ];
        steps.extend(more);
        steps
    });
    let expect = &case["expect"];
    let requests = run.requests();
    assert_eq!(requests.len(), 1);
    let blocks = shell_blocks(&requests[0]["messages"][0]);
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0], expect["inputBlock"].str());
    let sent = &blocks[1];
    let length = sent.chars().count();
    match &expect["outputBlock"] {
        Json::String(template) => {
            assert!(length < 5_000, "{length} characters: {:?}", ends(sent));
            let path = run.saved_file(sent);
            let mut wanted = template.replace(
                r"{profile}\projects\{projectKey}\{uuid}\tool-results\{id9}.txt",
                &path.display().to_string(),
            );
            if wanted.contains("{note}") {
                let (_, note) = sent.split_once("\n...\n").unwrap();
                let note = note.lines().next().unwrap();
                assert!(
                    note.contains("Ryuzi") && note.contains("backslash"),
                    "Ryuzi's own sentence: {note:?}"
                );
                wanted = wanted.replace("{note}", note);
            }
            assert_eq!(*sent, wanted);
            let saved = fs::read_to_string(path).unwrap();
            let recorded = &expect["savedFile"];
            assert_eq!(saved.len() as i64, recorded["characters"].integer());
            assert!(saved.starts_with(recorded["startsWith"].str()));
            assert!(saved.ends_with(recorded["endsWith"].str()));
        }
        recorded => {
            let (first, last) = ends(sent);
            let wanted = recorded["characters"].integer() as usize;
            assert_eq!(length, wanted, "{first:?}");
            assert_eq!(first, recorded["startsWith"].str());
            assert_eq!(last, recorded["endsWith"].str());
        }
    }
    check_rows(run.screen("cmd"), &expect["screens"]["cmd"], &same, name);
    (run, case.clone())
}

/// shell-mode-long-output-120x40.json, shell-end: a command that succeeded sends the preview a
/// Bash call gets, over the saved file with everything; its rows and Ctrl+O show that preview
/// without its tags.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_very_long_output_is_saved_and_previewed() {
    let mut more = vec![keys("detail", &["Ctrl+O"]), keys("back", &["Ctrl+O"])];
    more.extend(["up", "up-2", "up-3", "up-4"].map(|label| keys(label, &["PageUp"])));
    let (run, case) = long_output("shell-end", more);
    let screens = &case["expect"]["screens"];
    check_rows(run.screen("detail"), &screens["detail"], &same, "detail");
    // The path wraps by its length, so the rows after it are found, not counted.
    let rows: Vec<String> = (0..36).map(|at| row(run.screen("up-4"), at)).collect();
    let recorded = &screens["up-4"];
    let at = |text: &str| {
        let found = rows.iter().position(|row| row.starts_with(text));
        found.unwrap_or_else(|| panic!("no {text:?} in {rows:#?}"))
    };
    let command = at(recorded["6"].str());
    assert_eq!(rows[command + 1].trim_end(), recorded["7"].str());
    let saved = recorded["8"].str().split('{').next().unwrap();
    assert_eq!(at(saved.trim_end()), command + 2);
    let preview = at(recorded["12"].str());
    assert_eq!(rows[preview - 1], "");
    assert_eq!(rows[preview + 1], recorded["13"].str());
}

/// shell-mode-long-output-120x40.json, shell-marks: the preview goes to the Model unescaped, so
/// backslashes break its angle brackets, and a sentence says that they were added.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_very_long_outputs_preview_marks_its_angle_brackets() {
    long_output("shell-marks", Vec::new());
}

/// shell-mode-long-output-120x40.json, shell-fail: a command that failed sends the first 30,000
/// characters it printed.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_very_long_output_of_a_failed_command_stops_at_the_limit() {
    long_output("shell-fail", Vec::new());
}

/// shell-mode-long-output-120x40.json, shell-stop: so does one stopped at its timeout, after the
/// line that says so.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_very_long_output_of_a_stopped_command_follows_the_timeouts_line() {
    long_output("shell-stop", Vec::new());
}

/// composer-shell-completion-120x40.json: with no shell command in the history Tab changes
/// nothing, and '@' opens no list in shell mode.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn tab_without_history_and_at_change_nothing() {
    let steps = steps_of("composer-shell-completion-120x40.json");
    let run = Launch::run(&["TAB_UNUSED"], false, None, None, |_| {
        vec![
            composer(),
            text("bang", "!"),
            text("ec", "ec"),
            keys("tab", &["Tab"]),
            keys("ctrl-u", &["Ctrl+U"]),
            keys("esc", &["Esc"]),
            text("bang-2", "!"),
            text("at", "@"),
        ]
    });
    let labels = ["bang", "ec", "tab", "ctrl-u", "esc", "bang-2", "at"];
    for (step, label) in steps.iter().zip(labels).skip(1) {
        check_step(run.screen(label), step, &same, label);
    }
    for index in 20..35 {
        assert_eq!(row(run.screen("at"), index), "", "no list: row {index}");
    }
    assert!(run.requests().is_empty());
    assert!(!run.probe.profile.join("history.jsonl").exists());
}

/// composer-shell-tab-and-silent-120x40.json, tab (AC1's recording): a shell command of the
/// history file completes the draft, its rest drawn after the cursor, and Tab takes it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn tab_completes_a_shell_draft_from_the_history_file() {
    let case = case("composer-shell-tab-and-silent-120x40.json", "tab");
    let seeded = r#"{"display":"!echo first-cmd","pastedContents":{},"timestamp":1797000000000,"project":"{ws}","sessionId":"0f02f013-0000-4000-8000-000000000013"}"#;
    let run = Launch::run(
        &["TAB_UNUSED"],
        false,
        None,
        Some(&format!("{seeded}\n")),
        |_| {
            vec![
                composer(),
                text("bang", "!"),
                text("ec", "ec"),
                keys("tab", &["Tab"]),
                keys("tab-2", &["Tab"]),
                keys("exit-1", &["Ctrl+C"]),
            ]
        },
    );
    for step in case["steps"].array() {
        let label = step["after"].str();
        check_step(run.screen(label), step, &same, label);
    }
    assert!(run.requests().is_empty());
    assert_eq!(run.history(), ["!echo first-cmd"]);
}

/// composer-shell-tab-and-silent-120x40.json, silent (AC1's recording): with
/// respondToBashCommands false the output is not sent; the next prompt's request carries the
/// caveat and the command's blocks before it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn respond_to_bash_commands_false_keeps_the_output_for_the_next_prompt() {
    let case = case("composer-shell-tab-and-silent-120x40.json", "silent");
    let settings = r#"{"theme":"auto","disableAutoMode":"disable","respondToBashCommands":false}"#;
    let run = Launch::run(
        &["NORESP_FIRST", "NORESP_SECOND"],
        false,
        Some(settings),
        None,
        |_| {
            vec![
                composer(),
                text("bang", "!"),
                text("type-cmd", "echo bang-one"),
                keys("submit-cmd", &["Enter"]),
                wait_for("snap-cmd", "⎿ \u{a0}bang-one"),
                text("type-ask", "What did I run?"),
                keys("submit-ask", &["Enter"]),
                wait_for("ask", "● NORESP_FIRST"),
            ]
        },
    );
    for step in case["steps"].array() {
        let label = step["after"].str();
        let mut step = step.clone();
        match label {
            // The command ends within the step's quiet window.
            "submit-cmd" => drop_rows(&mut step, &["7", "39"]),
            // Row 35's effort notice ends on a timer the steps do not keep.
            "type-cmd" | "snap-cmd" => drop_rows(&mut step, &["35"]),
            _ => {}
        }
        check_step(run.screen(label), &step, &with_python(""), label);
    }
    let requests = run.requests();
    assert_eq!(requests.len(), 1, "no request after the output");
    assert_eq!(roles(&requests[0]), ["user", "system"]);
    let message = &requests[0]["messages"][0];
    assert!(
        reminders_before(message) > 0,
        "the reminders open the message"
    );
    let blocks = shell_blocks(message);
    assert_eq!(blocks.len(), 4);
    check_caveat(&blocks[0]);
    assert_eq!(
        blocks[1..],
        [
            "<bash-input>echo bang-one</bash-input>\n",
            "<bash-stdout>bang-one</bash-stdout><bash-stderr></bash-stderr>\n",
            "What did I run?"
        ]
    );
    assert!(texts(&requests[0]["messages"][1])[0].starts_with("# Environment"));
    assert_eq!(run.history(), ["!echo bang-one", "What did I run?"]);
}

/// own-colours-120x40.json: a red word a command prints is red in either renderer, one that is
/// never reset to the end of its row, and no other cell of the screen.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_red_word_of_a_command_is_drawn_red() {
    for renderer in ["fullscreen", "default"] {
        let probe = Probe::with_short_home();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        probe.write_settings(&format!(r#"{{"theme":"dark","tui":"{renderer}"}}"#));
        let words = "one \x1b[31mred\x1b[0m word\nnever \x1b[31mreset\n";
        fs::write(ws.join("red.txt"), words).unwrap();
        let root = probe.dir("mock");
        let reply = root.join("reply.sse");
        fs::write(&reply, text_script("msg_red", "RED_REPLY")).unwrap();
        let mock = MockProvider::start_with(
            &root,
            &[
                "--target-model",
                MODEL,
                "--reply",
                "ok",
                "--queue-events",
                &reply.display().to_string(),
            ],
        );
        let mut steps = vec![
            composer(),
            text("bang-mode", "!"),
            text("type-cmd", "cat red.txt"),
            keys("submit-cmd", &["Enter"]),
            wait_for("replied", "● RED_REPLY"),
            wait_gone("ended", "esc to interrupt"),
        ];
        steps.extend(exit_by_ctrl_c_twice());
        let set = [
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ];
        let capture = probe.launch_coloured(&[], &ws, (120, 40), &steps, &set);
        mock.finish();
        assert_eq!(capture.exit_code(), 0, "{renderer}");
        let screen = capture.screen("ended");
        let mut red = Vec::new();
        for (index, row) in screen["rows"].strings().iter().enumerate() {
            let cells = cell_styles(screen, index);
            let drawn = row
                .chars()
                .zip(&cells)
                .filter(|(_, style)| *style == "fg=1");
            let drawn: String = drawn.map(|(c, _)| c).collect();
            if !drawn.is_empty() {
                red.push((row.trim_end().replace('\u{a0}', " "), drawn));
            }
        }
        let expected = [("  ⎿  one red word", "red"), ("     never reset", "reset")];
        let expected = expected.map(|(row, word)| (row.to_owned(), word.to_owned()));
        assert_eq!(red, expected, "{renderer}: {:#?}", screen["rows"].strings());
    }
}

/// thinking-with-calls-120x40.json, shellMode: a reopened Session draws each command typed in shell
/// mode, and what it printed, as they showed.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_reopened_session_draws_its_shell_commands() {
    let recorded = common::fixture("terminal/thinking-with-calls-120x40.json")["shellMode"].clone();
    let probe = Probe::new();
    let ws = probe.dir("ws");
    probe.seed_profile(&[&ws]);
    let root = probe.dir("mock");
    let mut args = ["--target-model", MODEL, "--reply", "ok"]
        .map(str::to_owned)
        .to_vec();
    let replies = ["BANG_ONE", "BANG_TWO", "BANG_THREE", "ALL_DONE"];
    for reply in replies {
        let path = root.join(format!("{reply}.sse"));
        fs::write(&path, text_script(reply, reply)).unwrap();
        args.extend(["--queue-events".to_owned(), path.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(&root, &args);
    let launch = |args: &[&str], mut steps: Vec<Step>| {
        steps.extend(exit_by_ctrl_c_twice());
        let set = [
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.to_owned()),
        ];
        probe.launch_with(args, &ws, (120, 40), &steps, &set)
    };

    let mut steps = vec![composer()];
    for (command, reply) in recorded["commands"].array().iter().zip(replies) {
        steps.push(text(&format!("bang-{reply}"), "!"));
        steps.push(text(&format!("type-{reply}"), command.str()));
        steps.push(keys(&format!("submit-{reply}"), &["Enter"]));
        steps.push(wait_for(reply, &format!("● {reply}")));
        steps.push(wait_gone(&format!("after-{reply}"), "esc to interrupt"));
    }
    steps.push(text("type-prompt", "Say done."));
    steps.push(keys("submit-prompt", &["Enter"]));
    steps.push(wait_for("ended", "● ALL_DONE"));
    let ended = launch(&[], steps);
    let reopened = launch(&["--continue"], vec![wait_for("reopened", "● ALL_DONE")]);
    mock.finish();
    let mut rows = recorded["reopened"].clone();
    let Json::Object(kept) = &mut rows else {
        panic!("rows is not an object");
    };
    // The header is the product's own, and the last Turn's end may come after its reply.
    kept.retain(|(index, _)| !["1", "2", "3", "33"].contains(&index.as_str()));
    let spaced = |text: &str| text.replace('\u{a0}', " ");
    check_rows(ended.screen("ended"), &rows, &spaced, "ended");
    check_rows(reopened.screen("reopened"), &rows, &spaced, "reopened");
}
