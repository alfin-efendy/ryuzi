//! What a Bash call shows of the files it changed, and the panel of /diff, on a 120x40 pseudo
//! console (seam S2; F08 R6 and R44), against fixtures/terminal/bash-file-diff-120x40.json and
//! fixtures/terminal/diff-panel-120x40.json. The panel's keys in every recorded case are replayed
//! without a console in `tui/diff_panel/tests.rs`.
#![cfg(windows)]

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, inverse_runs, keys, post, row, text, wait_for, wait_gone, Capture, Probe,
    Step, PRODUCT, VERSION,
};
use common::worktree::git_path;
use serde_json::{json, Value};

const MODEL: &str = "claude-opus-5-5";
const DEFAULT: [&str; 2] = ["--permission-mode", "default"];
/// What starts a call's result, and the row of a command that printed nothing.
const NEXT: &str = "  ⎿ \u{a0}";
const SILENT: &str = "  ⎿ \u{a0}(Bash completed with no output)";
const DETAILED: &str = "Showing detailed transcript";

/// A case of a recording in tests/fixtures/terminal, with the files of its Workspace.
struct Case {
    recorded: Value,
    files: Value,
}

impl Case {
    fn new(fixture: &str, name: &str) -> Case {
        let path = format!(
            "{}/../../tests/fixtures/terminal/{fixture}",
            env!("CARGO_MANIFEST_DIR")
        );
        let fixture: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        let mut cases = fixture["cases"].as_array().unwrap().iter();
        Case {
            recorded: cases.find(|case| case["name"] == name).unwrap().clone(),
            files: fixture["files"].clone(),
        }
    }

    fn argv(&self) -> Vec<&str> {
        let argv = self.recorded["argv"].as_array().unwrap().iter();
        argv.map(|arg| arg.as_str().unwrap()).collect()
    }
}

/// A profile and a Workspace whose files are committed.
struct Bench {
    probe: Probe,
    ws: PathBuf,
}

impl Bench {
    fn new(case: &Case) -> Bench {
        let bench = Bench::without_a_repository(case);
        bench.git(&["init", "-q", "-b", "main"]);
        bench.git(&["config", "user.name", "Probe"]);
        bench.git(&["config", "user.email", "probe@example.invalid"]);
        bench.git(&["config", "core.autocrlf", "false"]);
        fs::write(bench.ws.join(".git/info/exclude"), ".ryuzi/\n").unwrap();
        bench.git(&["add", "-A"]);
        bench.git(&["commit", "-q", "-m", "one"]);
        bench
    }

    fn without_a_repository(case: &Case) -> Bench {
        let probe = Probe::with_short_home();
        let ws = probe.home.join("ws");
        fs::create_dir_all(ws.join("src")).unwrap();
        for (name, text) in case.files.as_object().unwrap() {
            let text = match name.as_str() {
                "a.txt" => (1..=12).map(|n| format!("line {n}\n")).collect(),
                _ => text.as_str().unwrap().to_owned(),
            };
            fs::write(ws.join(name), text).unwrap();
        }
        probe.seed_profile(&[&ws]);
        let mut settings = case.recorded["userSettings"].clone();
        settings["permissions"]["allow"] = json!(["Bash", "Read", "Edit", "Write"]);
        settings["skipDangerousModePermissionPrompt"] = json!(true);
        probe.write_settings(&settings.to_string());
        Bench { probe, ws }
    }

    fn git(&self, args: &[&str]) {
        let output = Command::new("git")
            .args(args)
            .current_dir(&self.ws)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.probe.home.join("none"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
    }

    fn mock(&self, replies: &[String], more: &[&str]) -> MockProvider {
        let root = self.probe.dir("mock");
        let mut args: Vec<String> = ["--target-model", MODEL].map(str::to_owned).to_vec();
        args.extend(more.iter().map(|arg| (*arg).to_owned()));
        for (n, reply) in replies.iter().enumerate() {
            let path = root.join(format!("queue-{n}.sse"));
            fs::write(&path, reply).unwrap();
            args.extend(["--queue-events".to_owned(), path.display().to_string()]);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        MockProvider::start_with(&root, &args)
    }

    fn launch(
        &self,
        mock: &MockProvider,
        args: &[&str],
        mut steps: Vec<Step>,
        variables: &[(&'static str, String)],
    ) -> Capture {
        steps.extend(exit_by_ctrl_c_twice());
        let mut extra = vec![
            ("ANTHROPIC_BASE_URL", mock.base_url()),
            ("ANTHROPIC_MODEL", MODEL.into()),
            ("GIT_CONFIG_NOSYSTEM", "1".into()),
            ("PATH", git_path()),
        ];
        extra.extend_from_slice(variables);
        let capture = self
            .probe
            .launch_with(args, &self.ws, (120, 40), &steps, &extra);
        assert_eq!(capture.exit_code(), 0);
        capture
    }

    /// The replies of the two Turns the panel's cases ran.
    fn turns(&self) -> Vec<String> {
        let path = |name: &str| self.ws.join(name).display().to_string();
        let edit = |name: &str, old: &str, new: &str| json!({"file_path": path(name), "old_string": old, "new_string": new});
        let read = |name: &str| json!({"file_path": path(name)});
        let call = |id: &str, name: &str, input: Value| {
            tool_use_script(&format!("msg_{id}"), id, name, &input.to_string())
        };
        let lib = "src\\lib.rs";
        let notes = json!({"file_path": path("notes.md"), "content": "# Notes\n\nfirst\n"});
        vec![
            call("toolu_r1", "Read", read("a.txt")),
            call(
                "toolu_e1",
                "Edit",
                edit("a.txt", "line 3\n", "line three\n"),
            ),
            text_script("msg_1", "ONE-DONE"),
            call("toolu_w2", "Write", notes),
            call("toolu_r2", "Read", read(lib)),
            call("toolu_e2", "Edit", edit(lib, "let x = 1;", "let x = 2;")),
            text_script("msg_2", "TWO-DONE"),
        ]
    }
}

fn started() -> Step {
    wait_for("composer", &format!("{PRODUCT} v{VERSION}"))
}

fn say(label: &str, line: &str, answer: &str) -> [Step; 3] {
    [
        text(&format!("type-{label}"), line),
        keys(&format!("send-{label}"), &["Enter"]),
        wait_for(label, answer),
    ]
}

fn two_turns() -> Vec<Step> {
    let second = "Write the notes and change the number, please.";
    let mut steps = vec![started()];
    steps.extend(say("one", "Change the third line.", "ONE-DONE"));
    steps.extend(say("two", second, "TWO-DONE"));
    steps
}

fn rows(capture: &Capture, label: &str) -> Vec<String> {
    let screen = capture.screen(label);
    (0..40).map(|at| row(screen, at)).collect()
}

/// The rows of the last call on the screen `label`, from the prompt to the reply, as the
/// recording was cut.
fn call_rows(capture: &Capture, label: &str) -> Vec<String> {
    let mut rows = rows(capture, label);
    let prompt = rows.iter().rposition(|row| row.ends_with(" Run it."));
    let mut rows = rows.split_off(prompt.unwrap_or(0));
    let end = rows.iter().position(|row| row.contains("-DONE"));
    rows.truncate(end.expect("the reply"));
    // The time and the Model of the detailed view are not in the recording either.
    while rows
        .last()
        .is_some_and(|row| row.is_empty() || row.trim_end().ends_with(MODEL))
    {
        rows.pop();
    }
    rows
}

/// Runs the commands of the recorded case `name`, one a prompt, and compares each call's rows with
/// the screens of the case `like`.
fn replay_calls(name: &str, like: &str, variables: &[(&'static str, String)]) {
    let case = Case::new("bash-file-diff-120x40.json", name);
    let like = Case::new("bash-file-diff-120x40.json", like);
    let bench = Bench::new(&case);
    if name == "git" {
        bench.git(&["checkout", "-q", "-b", "topic"]);
        let text = fs::read_to_string(bench.ws.join("a.txt")).unwrap();
        fs::write(
            bench.ws.join("a.txt"),
            text.replace("line 5\n", "line five\n"),
        )
        .unwrap();
        bench.git(&["commit", "-q", "-a", "-m", "topic"]);
        bench.git(&["checkout", "-q", "main"]);
        fs::write(bench.ws.join("b.txt"), "b\n").unwrap();
    }
    let commands = case.recorded["commands"].as_array().unwrap();
    let mut replies = Vec::new();
    let mut steps = vec![started()];
    for (at, command) in commands.iter().enumerate() {
        let n = at + 1;
        let input = json!({"command": command, "description": "Run it"}).to_string();
        let id = format!("toolu_{n}");
        replies.push(tool_use_script(&format!("msg_c{n}"), &id, "Bash", &input));
        replies.push(text_script(&format!("msg_{n}"), &format!("T{n}-DONE")));
        steps.extend(say(&format!("t{n}"), "Run it.", &format!("T{n}-DONE")));
        let detail = format!("t{n}-detail");
        if !like.recorded["screens"][&detail].is_null() {
            steps.extend([
                keys("open-detail", &["Ctrl+O"]),
                wait_for(&detail, DETAILED),
                keys("close-detail", &["Ctrl+O"]),
                wait_gone("closed-detail", DETAILED),
            ]);
        }
    }
    let mock = bench.mock(&replies, &[]);
    let capture = bench.launch(&mock, &case.argv(), steps, variables);
    let run = bench.probe.home.display().to_string();
    for n in 1..=commands.len() {
        for label in [format!("t{n}"), format!("t{n}-detail")] {
            let Some(recorded) = like.recorded["screens"][&label].as_array() else {
                continue;
            };
            let shown = call_rows(&capture, &label).into_iter().map(|row| {
                // The stash names its commit.
                match row.split_once("WIP on topic: ") {
                    Some((start, commit)) => {
                        format!("{start}WIP on topic: 4d2e920{}", &commit[7..])
                    }
                    None => row.replace(&run, "<run>"),
                }
            });
            let mut shown: Vec<String> = shown.collect();
            // Ryuzi names a command that printed nothing as it does in every call's row, which is
            // not this diff's: the comparator says `Done` or `(No output)`.
            let quiet = |row: &str| ["Done", "(No output)"].contains(&row.trim_start_matches(NEXT));
            let mut recorded: Vec<&str> = (recorded.iter().map(|row| row.as_str().unwrap()))
                .map(|row| if quiet(row) { SILENT } else { row })
                .collect();
            // A call longer than the screen: how much of it shows is the footer's height.
            if !recorded[0].ends_with(" Run it.") {
                let count = shown.len().min(recorded.len());
                assert!(count > 20, "{name} {label}: {shown:#?}");
                shown.drain(..shown.len() - count);
                recorded.drain(..recorded.len() - count);
            }
            assert_eq!(shown, recorded, "{name} {label}");
        }
    }
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_setting_shows_what_a_command_changed() {
    replay_calls("setting", "setting", &[]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_fullscreen_renderer_shows_what_a_command_changed() {
    replay_calls("setting-full", "setting-full", &[]);
}

/// The variable is Ryuzi's own; the comparator's does nothing (ADR 0005).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_variable_shows_what_a_command_changed() {
    let on = || "1".to_owned();
    replay_calls("env", "env", &[("RYUZI_BASH_EDIT_DIFF", on())]);
    replay_calls("env", "off", &[("CLAUDE_CODE_BASH_EDIT_DIFF", on())]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn without_either_only_bypass_permissions_shows_it() {
    replay_calls("off", "off", &[]);
    replay_calls("bypass", "bypass", &[]);
}

/// Neither the diff of a command nor the panel is a customization that safe mode turns off.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn safe_mode_shows_both_diffs() {
    replay_calls("safe-mode", "safe-mode", &[]);
    walk("safe-mode", "default");
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_git_command_says_that_its_diff_is_skipped() {
    replay_calls("git", "git", &[]);
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_screen_reader_reads_what_a_command_changed() {
    replay_calls("reader", "reader", &[]);
}

/// A resumed Session draws the diff of its journal, without the setting that showed it first.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_resumed_session_shows_what_a_command_changed() {
    let case = Case::new("bash-file-diff-120x40.json", "bypass");
    let bench = Bench::new(&case);
    let input = json!({"command": case.recorded["commands"][0]}).to_string();
    let replies = [
        tool_use_script("msg_c", "toolu_1", "Bash", &input),
        text_script("msg_1", "T1-DONE"),
    ];
    let mock = bench.mock(&replies, &[]);
    let mut steps = vec![started()];
    steps.extend(say("t1", "Run it.", "T1-DONE"));
    let first = bench.launch(&mock, &case.argv(), steps, &[]);
    let steps = vec![wait_for("t1", "T1-DONE")];
    let again = [&DEFAULT[..], &["--continue"]].concat();
    let second = bench.launch(&mock, &again, steps, &[]);
    let note =
        |row: &String| !row.contains("(files that changed") && !row.contains("review or audit");
    let mut shown = call_rows(&first, "t1");
    assert!(
        shown.contains(&format!("{NEXT}Updated a.txt +1 -1")),
        "{shown:#?}"
    );
    shown.retain(note);
    let mut resumed = call_rows(&second, "t1");
    resumed.retain(note);
    assert_eq!(resumed, shown);
}

/// The recorded `rows` of the panel as Ryuzi draws them in the run's folder.
fn drawn(rows: &Value, bench: &Bench) -> Vec<String> {
    let run = bench.probe.home.display().to_string();
    let rows = rows.as_array().unwrap().iter();
    rows.map(|row| {
        let row = row.as_str().unwrap();
        if !row.contains("<run>") {
            return row.to_owned();
        }
        let row = row.replace("<run>", &run);
        let inner = row.trim_matches('│').trim_end();
        match inner.rsplit_once("  ") {
            Some((name, counts)) if inner.starts_with(" ❯") || counts.starts_with(['+', '-']) => {
                let name = name.trim_end();
                let gap = 117 - name.chars().count() - counts.chars().count();
                format!("│{name}{}{counts} │", " ".repeat(gap))
            }
            _ => format!("│{inner}{} │", " ".repeat(117 - inner.chars().count())),
        }
    })
    .collect()
}

/// The steps that replay the recorded keys from `first` on, each waiting for the recorded panel,
/// and the steps whose screens then show it.
fn panel_steps(case: &Case, bench: &Bench, first: &str) -> (Vec<Step>, Vec<(String, Value)>) {
    let mut steps = Vec::new();
    let mut shown = Vec::new();
    let recorded = case.recorded["steps"].as_array().unwrap().iter();
    for step in recorded.skip_while(|step| step["step"] != first) {
        let label = step["step"].as_str().unwrap();
        if let Some(key) = step["key"].as_str() {
            steps.push(keys(&format!("press-{label}"), &[key]));
        }
        if step["rows"].is_null() {
            steps.push(wait_gone(label, "Esc to close"));
        } else if step["rows"] != "as before" {
            let rows = drawn(&step["rows"], bench);
            if !rows.iter().any(|row| row.contains("Loading diff…")) {
                steps.push(wait_for(label, &rows.join("\n")));
                shown.push((label.to_owned(), step.clone()));
            }
        }
    }
    (steps, shown)
}

/// What has the focus in the panel of each of `shown`, and the composer under it.
fn assert_panels(capture: &Capture, shown: &[(String, Value)]) {
    for (label, step) in shown {
        let rows = rows(capture, label);
        let top = rows.iter().rposition(|row| row.starts_with('╭')).unwrap();
        let end = rows.iter().rposition(|row| row.starts_with('╰')).unwrap();
        let focus: Vec<_> = (inverse_runs(capture.screen(label)).into_iter())
            .filter(|(row, ..)| (top..=end).contains(row))
            .map(|(row, from, to)| [row - top, from, to])
            .collect();
        if !step["rows"].to_string().contains("<run>") {
            assert_eq!(json!(focus), step["inverse"], "{label}: what has the focus");
        }
        assert_eq!(rows[end + 1], "", "{label}");
        assert!(rows[end + 2].starts_with("────"), "{label}: {rows:#?}");
        let footer = rows.iter().rfind(|row| !row.is_empty()).unwrap();
        assert!(!footer.contains("? for shortcuts"), "{label}: {footer}");
    }
}

fn slash(line: &str) -> [Step; 2] {
    [text("type-slash", line), keys("enter-slash", &["Enter"])]
}

/// Opens the panel after two Turns and walks it, with the renderer `tui`.
fn walk(name: &str, tui: &str) {
    let mut case = Case::new("diff-panel-120x40.json", name);
    case.recorded["userSettings"]["tui"] = json!(tui);
    let bench = Bench::new(&case);
    let mock = bench.mock(&bench.turns(), &[]);
    let mut steps = two_turns();
    steps.extend(slash("/diff"));
    let (panel, shown) = panel_steps(&case, &bench, "open");
    steps.extend(panel);
    let capture = bench.launch(&mock, &case.argv(), steps, &[]);
    assert!(shown.len() > 3);
    assert_panels(&capture, &shown);
    // The panel leaves no row in the transcript.
    assert!(!rows(&capture, "a1-Down")
        .iter()
        .any(|row| row.contains("/diff")));
}

#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_panel_shows_files_turns_and_lines_as_recorded() {
    walk("diff-inline", "default");
}

/// The fullscreen renderer draws the same panel above its composer until the one beside the
/// transcript is there (fixtures/terminal/diff-panel-fullscreen-120x40.json, f02 ticket 48).
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_fullscreen_renderer_draws_the_same_panel() {
    walk("diff-inline", "fullscreen");
}

/// `[ ask ]` sends the file's diff with the next prompt alone, in Ryuzi's words.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_asked_diff_goes_with_the_next_prompt() {
    let case = Case::new("diff-panel-120x40.json", "keys-ask2");
    let bench = Bench::new(&case);
    let mut replies = bench.turns();
    replies.push(text_script("msg_3", "THREE-DONE"));
    replies.push(text_script("msg_4", "FOUR-DONE"));
    let mock = bench.mock(&replies, &[]);
    let waits = "  ⚠ a.txt rides your next prompt (press asked ✓ to drop it)";
    let mut steps = two_turns();
    steps.extend(slash("/diff"));
    steps.extend([
        wait_for("open", "❯ a.txt"),
        keys("view", &["Enter"]),
        wait_for("viewed", "[ ask ]"),
        keys("ask", &["Enter"]),
        wait_for("asked", waits),
        wait_for("marked", "[ asked ✓ ]"),
        keys("drop", &["Enter"]),
        wait_gone("dropped", waits),
        keys("ask-again", &["Enter"]),
        wait_for("asked-again", waits),
        keys("back", &["Escape"]),
        wait_for("listed", "❯ a.txt"),
        keys("close", &["Escape"]),
        wait_gone("closed", "Esc to close"),
        wait_for("still-asked", waits),
    ]);
    steps.extend(say("three", "What about this?", "THREE-DONE"));
    steps.push(wait_gone("sent", waits));
    steps.extend(say("four", "And now?", "FOUR-DONE"));
    bench.launch(&mock, &case.argv(), steps, &[]);
    let prompt = |body: &Value, prompt: &str| -> Vec<String> {
        let messages = body["messages"].as_array().unwrap().iter();
        let mut blocks = messages.filter_map(|message| message["content"].as_array());
        let blocks = blocks.find(|blocks| blocks.iter().any(|block| block["text"] == prompt));
        let blocks = blocks
            .unwrap_or_else(|| panic!("no {prompt}: {body}"))
            .iter();
        blocks
            .map(|block| block["text"].as_str().unwrap().to_owned())
            .collect()
    };
    let log = mock.finish();
    let bodies: Vec<Value> = log
        .iter()
        .filter(|record| record["type"].str() == "request")
        .filter(|record| record["bodyUtf8"].str().contains("And now?"))
        .map(|record| serde_json::from_str(record["bodyUtf8"].str()).unwrap())
        .collect();
    let last = bodies.last().expect("the last request");
    let asked = prompt(last, "What about this?");
    let diff = "@@ -1 +1 @@\n line 1\n line 2\n-line 3\n+line three\n line 4\n line 5\n line 6\n";
    assert_eq!(asked.len(), 2, "{asked:#?}");
    assert!(
        asked[0].contains("a.txt") && asked[0].contains(diff),
        "{asked:#?}"
    );
    assert_eq!(prompt(last, "And now?").len(), 1);
}

/// What becomes of a diff that waits, as recorded in the ask- cases: a command of the person's own
/// (`!`) leaves it, a prompt command takes it as it was when it was asked, a prompt that Escape
/// brings back has lost it, and /clear drops it. The detailed transcript and the history have the
/// prompt alone.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn an_asked_diff_goes_once_and_not_with_another_conversation() {
    let case = Case::new("diff-panel-120x40.json", "ask-command");
    let bench = Bench::new(&case);
    let changed = "line 3\n";
    let file = bench.ws.join("a.txt");
    let committed = fs::read_to_string(&file).unwrap();
    fs::write(&file, committed.replace(changed, "line three\n")).unwrap();
    fs::create_dir_all(bench.ws.join(".ryuzi/commands")).unwrap();
    // The first line is the command's description, which every request lists.
    let command = "Greeting.\n\nSay hi to me.\n";
    fs::write(bench.ws.join(".ryuzi/commands/hi.md"), command).unwrap();
    let replies = ["ONE", "TWO", "THREE", "FOUR"];
    let replies = replies.map(|name| text_script(&format!("msg_{name}"), &format!("{name}-DONE")));
    let mock = bench.mock(&replies, &[]);
    let waits = "  ⚠ a.txt rides your next prompt (press asked ✓ to drop it)";
    let ask = |name: &str| {
        let [typed, entered] = slash("/diff");
        let label = |step: &str| format!("{step}-{name}");
        [
            typed,
            entered,
            wait_for(&label("open"), "❯ a.txt"),
            keys(&label("view"), &["Enter"]),
            wait_for(&label("viewed"), "[ ask ]"),
            keys(&label("ask"), &["Enter"]),
            wait_for(&label("asked"), waits),
            keys(&label("back"), &["Escape"]),
            wait_for(&label("listed"), "❯ a.txt"),
            keys(&label("close"), &["Escape"]),
            wait_gone(&label("closed"), "Esc to close"),
        ]
    };
    let mut steps = vec![started()];
    steps.extend(ask("command"));
    steps.extend(say("bang", "!echo later >> a.txt", "ONE-DONE"));
    steps.push(wait_for("still-waits", waits));
    steps.extend(say("command", "/hi", "TWO-DONE"));
    steps.extend([
        wait_gone("sent", waits),
        keys("detailed", &["Ctrl+O"]),
        wait_for("detail", DETAILED),
        keys("plain", &["Ctrl+O"]),
        wait_gone("no-detail", DETAILED),
        keys("history", &["Up"]),
        wait_for("up", "❯\u{a0}/hi"),
        keys("emptied", &["Ctrl+C"]),
        wait_gone("draft", "History"),
    ]);
    steps.extend(ask("clear"));
    steps.extend(slash("/clear"));
    steps.push(wait_gone("cleared", waits));
    steps.extend(say("after", "After the clear.", "THREE-DONE"));
    let capture = bench.launch(&mock, &case.argv(), steps, &[]);
    assert!(!rows(&capture, "detail").join("\n").contains("attached"));
    let log = mock.finish();
    let requests = log
        .iter()
        .filter(|record| record["type"].str() == "request");
    let requests: Vec<&str> = requests.map(|record| record["bodyUtf8"].str()).collect();
    let last = |prompt: &str| {
        let holds = requests.iter().rev().find(|body| body.contains(prompt));
        *holds.unwrap_or_else(|| panic!("no {prompt}"))
    };
    assert!(!last("later >> a.txt</bash-input>").is_empty());
    let first = requests.iter().find(|body| body.contains("bash-input"));
    assert!(!first.unwrap().contains("attached the uncommitted diff"));
    let command = last("Say hi to me.");
    assert_eq!(
        command
            .matches("attached the uncommitted diff of a.txt")
            .count(),
        1
    );
    // As it was when it was asked, not as the file is now.
    assert!(
        command.contains("-line 3\\n+line three\\n line 4"),
        "{command}"
    );
    assert!(!command.contains("+later"));
    assert!(!last("After the clear.").contains("attached the uncommitted diff"));
}

/// The case ask-cancel: the prompt comes back without the diff it took along.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_stopped_prompt_comes_back_without_its_diff() {
    let case = Case::new("diff-panel-120x40.json", "ask-cancel");
    let bench = Bench::new(&case);
    let file = bench.ws.join("a.txt");
    let committed = fs::read_to_string(&file).unwrap();
    fs::write(&file, committed.replace("line 3\n", "line three\n")).unwrap();
    let replies = [
        text_script("msg_1", "ONE-DONE"),
        text_script("msg_2", "TWO-DONE"),
    ];
    let mock = bench.mock(&replies, &["--manual-ticks"]);
    let waits = "rides your next prompt";
    let mut steps = vec![started()];
    steps.extend(slash("/diff"));
    steps.extend([
        wait_for("open", "❯ a.txt"),
        keys("view", &["Enter"]),
        wait_for("viewed", "[ ask ]"),
        keys("ask", &["Enter"]),
        wait_for("asked", waits),
        keys("back", &["Escape"]),
        wait_for("listed", "❯ a.txt"),
        keys("close", &["Escape"]),
        wait_gone("closed", "Esc to close"),
        text("draft", "Cancel me."),
        keys("send", &["Enter"]),
        wait_for("sent", "esc to interrupt"),
        keys("stop", &["Escape"]),
        wait_for("stopped", "❯\u{a0}Cancel me."),
        wait_gone("idle", "esc to interrupt"),
        post("release", &format!("{}/__mock/tick?n=100", mock.base_url())),
    ]);
    steps.extend(say("again", " Again.", "TWO-DONE"));
    let capture = bench.launch(&mock, &case.argv(), steps, &[]);
    assert!(!rows(&capture, "idle").join("\n").contains(waits));
    let log = mock.finish();
    let requests = log
        .iter()
        .filter(|record| record["type"].str() == "request");
    let again = requests.map(|record| record["bodyUtf8"].str());
    let mut again = again.filter(|body| body.contains("Cancel me. Again."));
    let again = again.next_back().expect("the second prompt");
    assert!(!again.contains("attached the uncommitted diff"), "{again}");
}

/// The cases escape-turn and escape-vim: once a prompt went out the panel stays without the keys,
/// and Escape stops the Turn, or leaves vim's insert mode, before it closes the panel.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn escape_closes_a_panel_without_the_keys_last() {
    let changed = |bench: &Bench| {
        let file = bench.ws.join("a.txt");
        let committed = fs::read_to_string(&file).unwrap();
        fs::write(&file, committed.replace("line 3\n", "line three\n")).unwrap();
    };
    let case = Case::new("diff-panel-120x40.json", "escape-turn");
    let bench = Bench::new(&case);
    changed(&bench);
    let mock = bench.mock(&[text_script("msg_1", "ONE-DONE")], &["--manual-ticks"]);
    let mut steps = vec![started()];
    steps.extend(slash("/diff"));
    steps.extend([
        wait_for("open", "❯ a.txt"),
        text("draft", "Wait."),
        keys("send", &["Enter"]),
        wait_for("sent", "esc to interrupt"),
        keys("stop", &["Escape"]),
        wait_for("stopped", "❯\u{a0}Wait."),
        wait_gone("idle", "esc to interrupt"),
    ]);
    let capture = bench.launch(&mock, &case.argv(), steps, &[]);
    assert!(rows(&capture, "idle")
        .iter()
        .any(|row| row.contains("Esc to close")));

    let case = Case::new("diff-panel-120x40.json", "escape-vim");
    let bench = Bench::new(&case);
    changed(&bench);
    let mock = bench.mock(&[text_script("msg_1", "ONE-DONE")], &[]);
    let mut steps = vec![started()];
    steps.extend(slash("/diff"));
    steps.extend([
        wait_for("open", "❯ a.txt"),
        keys("close", &["Escape"]),
        wait_gone("closed", "Esc to close"),
        wait_for("inserting", "-- INSERT --"),
    ]);
    steps.extend(slash("/diff"));
    steps.push(wait_for("again", "❯ a.txt"));
    steps.extend(say("typed", "j", "ONE-DONE"));
    steps.extend([
        keys("normal", &["Escape"]),
        wait_gone("left", "-- INSERT --"),
        wait_for("stays", "Esc to close"),
        keys("close-again", &["Escape"]),
        wait_gone("closed-again", "Esc to close"),
    ]);
    bench.launch(&mock, &case.argv(), steps, &[]);
}

/// What is typed goes to the composer; the panel stays while the draft is there, and Escape on an
/// empty draft closes it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn typing_with_the_panel_open_is_the_composers() {
    let case = Case::new("diff-panel-120x40.json", "keys-type");
    let bench = Bench::new(&case);
    let mut replies = bench.turns();
    replies.push(text_script("msg_3", "THREE-DONE"));
    let mock = bench.mock(&replies, &[]);
    let mut steps = two_turns();
    steps.extend(slash("/diff"));
    steps.extend([
        wait_for("open", "❯ a.txt"),
        text("draft", "hi x"),
        wait_for("typed", "❯\u{a0}hi x"),
        keys("send", &["Enter"]),
        wait_for("sent", "THREE-DONE"),
        wait_for("stays", "Esc to close"),
        keys("close", &["Escape"]),
        wait_gone("closed", "Esc to close"),
    ]);
    let capture = bench.launch(&mock, &case.argv(), steps, &[]);
    let typed = case.recorded["steps"][1].clone();
    assert_panels(&capture, &[("typed".to_owned(), typed)]);
}

/// While a Turn runs /diff waits as a queued command, and the panel opens when it is over.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_panel_waits_for_the_running_turn() {
    let case = Case::new("diff-panel-120x40.json", "diff-running2");
    let bench = Bench::new(&case);
    let mock = bench.mock(&bench.turns()[..3], &["--manual-ticks"]);
    // The two calls' events; the reply after them is held.
    mock.tick(12);
    let mut steps = vec![started()];
    steps.extend(say("changed", "Change it.", "+line three"));
    steps.extend(slash("/diff"));
    steps.extend([
        wait_for("queued", "❯ /diff"),
        wait_for("waits", "Queued · ctrl+x ctrl+s to send now"),
        post("release", &format!("{}/__mock/tick?n=100", mock.base_url())),
    ]);
    let (panel, shown) = panel_steps(&case, &bench, "loaded");
    steps.extend(panel);
    let capture = bench.launch(&mock, &case.argv(), steps, &[]);
    assert!(!rows(&capture, "waits")
        .iter()
        .any(|row| row.starts_with('╭')));
    assert_panels(&capture, &shown);
}

/// After /clear the panel names no Turn; a resumed Session has them again.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_turns_go_with_the_conversation() {
    let case = Case::new("diff-panel-120x40.json", "diff-clear-resume");
    let bench = Bench::new(&case);
    let mock = bench.mock(&bench.turns(), &[]);
    let mut steps = two_turns();
    steps.extend(slash("/clear"));
    steps.push(wait_gone("cleared", "TWO-DONE"));
    steps.extend(slash("/diff"));
    let (panel, shown) = panel_steps(&case, &bench, "open");
    steps.extend(panel);
    let capture = bench.launch(&mock, &DEFAULT, steps, &[]);
    assert_panels(&capture, &shown);

    let case = Case::new("diff-panel-120x40.json", "diff-resume2");
    let bench = Bench::new(&case);
    let mock = bench.mock(&bench.turns(), &[]);
    bench.launch(&mock, &DEFAULT, two_turns(), &[]);
    let mut steps = vec![wait_for("resumed", "TWO-DONE")];
    steps.extend(slash("/diff"));
    let (panel, shown) = panel_steps(&case, &bench, "loaded");
    steps.extend(panel);
    let again = [&DEFAULT[..], &["--continue"]].concat();
    let capture = bench.launch(&mock, &again, steps, &[]);
    assert_panels(&capture, &shown);
}

/// Outside a repository a row under the command says so.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn without_a_repository_the_panel_does_not_open() {
    let case = Case::new("diff-panel-120x40.json", "diff-plain");
    let bench = Bench::without_a_repository(&case);
    let mock = bench.mock(&[], &[]);
    let mut steps = vec![started()];
    steps.extend(slash("/diff"));
    steps.push(wait_for("said", "isn't in a git repository"));
    let capture = bench.launch(&mock, &case.argv(), steps, &[]);
    let recorded = case.recorded["steps"][0]["transcript"].as_array().unwrap();
    let recorded: Vec<&str> = recorded.iter().map(|row| row.as_str().unwrap()).collect();
    let rows = rows(&capture, "said");
    let start = rows.iter().position(|row| row == "❯ /diff").unwrap();
    assert_eq!(rows[start..start + recorded.len()], recorded);
}

/// A file that a Read rule hides is counted and not shown, also by the name it has through a
/// junction.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_file_that_a_rule_hides_is_only_counted() {
    let mut case = Case::new("diff-panel-120x40.json", "ask-command");
    case.recorded["userSettings"]["permissions"] = json!({"deny": ["Read(./private/**)"]});
    let bench = Bench::new(&case);
    let (link, folder) = (bench.ws.join("link"), bench.ws.join("private"));
    fs::create_dir(&folder).unwrap();
    let linked = Command::new("cmd")
        .args(["/d", "/c", "mklink", "/J"])
        .args([&link, &folder])
        .output()
        .unwrap();
    assert!(linked.status.success(), "{linked:?}");
    fs::write(folder.join("new.txt"), "hidden\n").unwrap();
    fs::write(bench.ws.join("open.txt"), "open\n").unwrap();
    let mock = bench.mock(&[], &[]);
    let mut steps = vec![started()];
    steps.extend(slash("/diff"));
    steps.push(wait_for("open", "2 files are hidden by a Read rule"));
    let capture = bench.launch(&mock, &case.argv(), steps, &[]);
    let rows = rows(&capture, "open").join("\n");
    assert!(
        rows.contains("open.txt") && !rows.contains("new.txt"),
        "{rows}"
    );
}

/// The screen reader reads the panel row by row, without its frame.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn the_screen_reader_reads_the_panel() {
    let case = Case::new("diff-panel-120x40.json", "diff-reader");
    let bench = Bench::new(&case);
    let mock = bench.mock(&bench.turns(), &[]);
    let mut steps = two_turns();
    steps.extend(slash("/diff"));
    for step in case.recorded["steps"].as_array().unwrap() {
        let label = step["step"].as_str().unwrap();
        if let Some(key) = step["key"].as_str() {
            steps.push(keys(&format!("press-{label}"), &[key]));
        }
        match step["rows"].as_array() {
            Some(rows) => {
                let rows: Vec<&str> = rows.iter().map(|row| row.as_str().unwrap()).collect();
                steps.push(wait_for(label, &rows.join("\n")));
            }
            None if step["rows"].is_null() => steps.push(wait_gone(label, "Esc to close")),
            None => {}
        }
    }
    bench.launch(&mock, &case.argv(), steps, &[]);
}
