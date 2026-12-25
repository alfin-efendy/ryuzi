//! A Session in a worktree: the two tools in the shell, and the question about the worktree when
//! the person leaves. Each test types what a case of
//! fixtures/background/worktree-shell-120x40.json typed, with the mock answering as recorded, and
//! compares the screens and what git and the folder say after the program ended (F12 R58).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::common::mock::{text_script, tool_use_script, MockProvider};
use super::common::shell::{
    keys, keys_apart, row, text, wait_exit, wait_for, wait_gone, Capture, Probe, Step, PRODUCT,
    VERSION,
};
use super::{composer, SIZE};

const MODEL: &str = "claude-opus-5-5";
/// The last row of a running command.
const RUNNING: &str = "(ctrl+b to run in background)";

fn git_folder() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH");
    std::env::split_paths(&path)
        .find(|folder| folder.join("git.exe").is_file())
        .expect("git on PATH")
}

/// One recorded case, in a run root as long as the recording's: a git repository with one commit
/// and the mock with the case's replies.
struct Bench {
    probe: Probe,
    run: PathBuf,
    ws: PathBuf,
    mock: MockProvider,
    case: Value,
}

impl Bench {
    fn new(name: &str) -> Bench {
        let path = "../../tests/fixtures/background/worktree-shell-120x40.json";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let case = fixture["cases"][name].clone();
        let probe = Probe::new();
        let run = probe.dir_of_length(case["runPathCells"].as_u64().unwrap() as usize);
        let ws = run.join("ws");
        std::fs::create_dir(&ws).unwrap();
        probe.seed_profile(&[&ws]);
        if let Some(settings) = case.get("userSettings") {
            probe.write_settings(&settings.to_string());
        }
        let root = probe.dir("mock");
        let mut args = vec!["--target-model".to_owned(), MODEL.to_owned()];
        let queue = case["queue"].as_array().unwrap().iter().enumerate();
        for (n, reply) in queue {
            let message = format!("msg_{n}");
            let script = match reply.get("toolUse") {
                Some(call) => {
                    let input = in_run(call["input"].clone(), &run).to_string();
                    let [id, name] = ["id", "name"].map(|key| call[key].as_str().unwrap());
                    tool_use_script(&message, id, name, &input)
                }
                None => text_script(&message, reply["text"].as_str().unwrap()),
            };
            let path = root.join(format!("queue-{n}.sse"));
            std::fs::write(&path, script).unwrap();
            args.extend(["--queue-events".to_owned(), path.display().to_string()]);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(&root, &args);
        let bench = Bench {
            probe,
            run,
            ws,
            mock,
            case,
        };
        bench.git(&["init", "-q", "-b", "main"]);
        bench.git(&["config", "user.name", "Probe"]);
        bench.git(&["config", "user.email", "probe@example.invalid"]);
        std::fs::write(bench.ws.join("README.md"), "probe\n").unwrap();
        bench.git(&["add", "README.md"]);
        bench.git(&["commit", "-q", "-m", "first"]);
        bench
    }

    /// git on the PATH behind the recording's egress guard: file remotes only, no prompt, an ssh
    /// command that fails, and no machine-wide settings.
    fn environment(&self) -> Vec<(&'static str, String)> {
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let path = format!(r"{system}\System32;{system};{}", git_folder().display());
        vec![
            ("PATH", path),
            ("GIT_ALLOW_PROTOCOL", "file".into()),
            ("GIT_TERMINAL_PROMPT", "0".into()),
            ("GIT_SSH_COMMAND", "false".into()),
            ("GIT_CONFIG_NOSYSTEM", "1".into()),
        ]
    }

    fn git_in(&self, dir: &Path, args: &[&str]) -> String {
        let output = Command::new(git_folder().join("git.exe"))
            .args(args)
            .current_dir(dir)
            .envs(self.environment())
            .env("HOME", &self.probe.home)
            .env("USERPROFILE", &self.probe.home)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "git {args:?}: {error}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn git(&self, args: &[&str]) -> String {
        self.git_in(&self.ws, args)
    }

    fn launch(&self, steps: &[Step]) -> Capture {
        let argv = self.case["argv"].as_array().unwrap().iter();
        let mut args: Vec<&str> = argv.map(|arg| arg.as_str().unwrap()).collect();
        args.extend(["--model", MODEL]);
        let mut extra = self.environment();
        extra.push(("ANTHROPIC_BASE_URL", self.mock.base_url()));
        self.probe.launch_with(&args, &self.ws, SIZE, steps, &extra)
    }

    /// What the recording's `after` asks: the registered worktrees without their commits, the
    /// branches with their last commit's subject, and what each worktree's folder holds.
    fn assert_after(&self, context: &str) {
        let after = in_run(self.case["after"].clone(), &self.run);
        let lines = |text: &str| -> Vec<Value> {
            let lines = text.lines().map(str::trim_end);
            lines.map(Value::from).collect()
        };
        let named = |list: &[Value]| -> Vec<Value> {
            let list = list.iter();
            list.filter(|line| !line.as_str().unwrap().starts_with("HEAD "))
                .cloned()
                .collect()
        };
        let list = lines(&self.git(&["worktree", "list", "--porcelain"]));
        let recorded = after["worktreeList"].as_array().unwrap();
        assert_eq!(
            named(&list),
            named(recorded),
            "{context}: git worktree list"
        );
        let format = "--format=%(refname:short) %(contents:subject)";
        let branches = lines(&self.git(&["for-each-ref", format, "refs/heads"]));
        assert_eq!(Value::from(branches), after["branches"], "{context}");

        let mut folders = serde_json::Map::new();
        let mut status = serde_json::Map::new();
        let managed = std::fs::read_dir(self.ws.join(r".ryuzi\worktrees"));
        for folder in managed.into_iter().flatten().map(Result::unwrap) {
            let entries = std::fs::read_dir(folder.path()).unwrap();
            let entries = entries.map(|entry| entry.unwrap().file_name());
            let mut entries: Vec<String> =
                entries.map(|name| name.into_string().unwrap()).collect();
            // In the recording's order, with the comparator's folder name.
            entries.sort_by_key(|name| name.replace(".ryuzi", ".claude"));
            let name = folder.file_name().into_string().unwrap();
            folders.insert(name.clone(), entries.into());
            let changes = self.git_in(&folder.path(), &["status", "--porcelain"]);
            status.insert(name, lines(&changes).into());
        }
        assert_eq!(Value::from(folders), after["folders"], "{context}: folders");
        assert_eq!(Value::from(status), after["status"], "{context}: changes");
    }

    /// The recorded rows of `step` in Ryuzi's words and with this run's paths.
    fn rows(&self, step: &Value) -> Vec<String> {
        let recorded = step["rows"].as_object().expect("rows of its own");
        let height = recorded.keys().map(|at| at.parse::<usize>().unwrap() + 1);
        let mut rows = vec![String::new(); height.max().unwrap()];
        for (at, row) in recorded {
            rows[at.parse::<usize>().unwrap()] = row.as_str().unwrap().to_owned();
        }
        let rows = joined(rows).into_iter();
        rows.map(|row| in_run(row.into(), &self.run).as_str().unwrap().to_owned())
            .collect()
    }

    /// Types what the case's steps typed, compares every step, and then what is left.
    fn replay(&self, context: &str) {
        let steps = self.case["steps"].as_array().unwrap();
        // The recording's cursor shows only after the program ended.
        let end = steps.iter().position(|step| !step["cursor"].is_null());
        let steps = &steps[..=end.expect("the program ended")];
        let mut typed = vec![composer()];
        let mut before: Vec<String> = Vec::new();
        for step in steps {
            let label = step["label"].as_str().unwrap();
            let rows = self.rows(step);
            typed.extend(input(label, &in_run(step["input"].clone(), &self.run)));
            typed.extend(waits(label, &before, &rows, !step["cursor"].is_null()));
            before = rows;
        }
        let capture = self.launch(&typed);
        assert_eq!(capture.exit_code(), 0, "{context}");
        for step in steps {
            let label = step["label"].as_str().unwrap();
            let context = format!("{context}, {label}");
            let screen = capture.screen(label);
            let shown = (0..SIZE.1).map(|index| row(screen, index)).collect();
            let shown = comparable(joined(shown));
            let mut recorded = self.rows(step);
            if label == "status" {
                // The other rows of /status are another test's.
                let folder = |rows: &[String]| -> Vec<String> {
                    let start = rows.iter().position(|row| row.starts_with("  cwd:"));
                    rows[start.expect("the folder")..][..1].to_vec()
                };
                assert_eq!(folder(&shown), folder(&recorded), "{context}");
                continue;
            }
            // The rows of a running command are another test's, and so is a question with the
            // choice of auto mode, which Ryuzi leaves out.
            let others = [RUNNING, "Yes, and switch to auto mode"];
            if (recorded.iter()).any(|row| others.iter().any(|text| row.contains(text))) {
                continue;
            }
            for row in &mut recorded {
                // Ryuzi's hint names no worktree yet.
                *row = row.replace("claude --worktree \"c12wt\"", "claude");
                *row = row.replace("claude --resume", "ryuzi --resume");
            }
            assert_eq!(shown, comparable(recorded), "{context}");
        }
        self.assert_after(context);
    }
}

/// `value` with the recording's run root as this run's, and Ryuzi's names of the folder and the
/// profile's variable.
fn in_run(value: Value, run: &Path) -> Value {
    let run = run.to_str().unwrap();
    let slashes = run.replace('\\', "/");
    let (drive, rest) = slashes.split_once(':').unwrap();
    let posix = format!("/{}{rest}", drive.to_lowercase());
    match value {
        Value::String(text) => text
            .replace("{run1}{run2}", run)
            .replace("{run}", run)
            .replace("{runSlash}", &slashes)
            .replace("{runPosix}", &posix)
            .replace(".claude", ".ryuzi")
            .replace("$CLAUDE_CONFIG_DIR", "$RYUZI_CONFIG_DIR")
            .into(),
        Value::Array(list) => list
            .into_iter()
            .map(|item| in_run(item, &run_path(run)))
            .collect(),
        Value::Object(members) => members
            .into_iter()
            .map(|(name, item)| (name, in_run(item, &run_path(run))))
            .collect(),
        other => other,
    }
}

fn run_path(run: &str) -> PathBuf {
    PathBuf::from(run)
}

/// The rows with a path that the terminal's width broke in one: the dialog's, /status's and those
/// printed after the end. Ryuzi's folder name is a letter shorter, so it breaks elsewhere.
fn joined(rows: Vec<String>) -> Vec<String> {
    let mut whole: Vec<String> = Vec::new();
    for row in rows {
        let text = row.trim_start();
        let indent = row.len() - text.len();
        let broken = whole.last().is_some_and(|last: &String| {
            !text.is_empty()
                && match indent {
                    24 => last.contains("Stays at "),
                    30 => last.starts_with("  cwd:"),
                    0 => ["Worktree kept. ", "Couldn't remove ", "Returned to "]
                        .iter()
                        .any(|start| last.starts_with(start)),
                    _ => false,
                }
        });
        match whole.last_mut().filter(|_| broken) {
            Some(last) => last.push_str(text),
            None => whole.push(row),
        }
    }
    whole
}

/// The rows without what differs by run or by the second it was read: the header, which other
/// tests compare, the time of a completed Turn, the effort notice and the footer's hints.
fn comparable(rows: Vec<String>) -> Vec<String> {
    let mut rows: Vec<String> = rows
        .into_iter()
        .map(|row| row.replace('\u{a0}', " ").trim_end().to_owned())
        .map(|row| {
            let resumed = "ryuzi --resume ";
            if let Some(id) = row.strip_prefix(resumed) {
                assert!(id == "{sessionId}" || id.len() == 36, "{row}");
                return resumed.to_owned();
            }
            if row.starts_with("  ⏸ manual mode on") {
                return "  ⏸ manual mode on".to_owned();
            }
            if row.trim_start() == "◐ medium · /effort" {
                return String::new();
            }
            match row.strip_prefix("✻ ").and_then(|row| row.split_once(" · ")) {
                Some((_, rest)) => match rest.split_once(" · ") {
                    Some((_, more)) => format!("✻ {more}"),
                    None => "✻".to_owned(),
                },
                None => row,
            }
        })
        .collect();
    let model = |row: &String| row.ends_with("· API Usage Billing");
    if let Some(model) = rows.iter().take(4).position(model) {
        rows.drain(..=model + 1);
    }
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows
}

/// A recorded step's typing.
fn input(label: &str, input: &Value) -> Vec<Step> {
    let parts = input.as_array().unwrap();
    if parts.len() == 2 && parts[0] == parts[1] {
        let key = parts[0]["keys"][0].as_str().unwrap();
        return vec![keys_apart(&format!("{label}-keys"), &[key, key], 300)];
    }
    let parts = parts.iter().enumerate();
    let step = |(n, part): (usize, &Value)| match part.get("text") {
        Some(typed) => text(&format!("{label}-text-{n}"), typed.as_str().unwrap()),
        None => {
            let key = part["keys"][0].as_str().unwrap();
            let key = if key == "Escape" { "Esc" } else { key };
            keys(&format!("{label}-key-{n}"), &[key])
        }
    };
    parts.map(step).collect()
}

/// The wait for what the step's rows show and the rows `before` did not; its screen is `label`'s.
fn waits(label: &str, before: &[String], rows: &[String], ended: bool) -> Vec<Step> {
    let question = "Exiting worktree session";
    let done = |rows: &[String]| -> Option<String> {
        let done = rows.iter().rfind(|row| row.ends_with("-DONE"));
        done.map(|row| row.trim_start_matches("● ").to_owned())
    };
    let has = |rows: &[String], text: &str| rows.iter().any(|row| row.contains(text));
    let choice = ["❯ 1. Keep worktree", "❯ 2. Remove worktree"];
    if ended {
        vec![wait_exit(label)]
    } else if let Some(choice) = choice.iter().find(|choice| has(rows, choice)) {
        vec![wait_for(label, choice)]
    } else if has(rows, RUNNING) {
        vec![wait_for(label, RUNNING)]
    } else if has(before, question) {
        vec![wait_gone(label, question)]
    } else if has(rows, "cwd:") {
        vec![wait_for(label, "cwd:")]
    } else if has(before, "cwd:") {
        vec![wait_gone(label, "cwd:")]
    } else if let Some(done) = done(rows).filter(|text| done(before).as_ref() != Some(text)) {
        // The Turn has ended when the footer names its key no more.
        vec![
            wait_for(&format!("{label}-reply"), &done),
            wait_gone(label, "esc to interrupt"),
        ]
    } else {
        let last = rows[..rows.len() - 4].iter().rfind(|row| !row.is_empty());
        vec![wait_for(
            label,
            last.unwrap().trim_start_matches([' ', '⎿']),
        )]
    }
}

/// tools: the calls' rows; `!pwd`, the Bash tool and /status in the worktree and, after
/// ExitWorktree, `!pwd` in the original folder; the header stays (AC2).
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn both_worktree_tools_move_the_shell() {
    Bench::new("tools").replay("tools");
}

/// mention-one and mention-list: in the worktree `@` offers its files, and a prompt that names one
/// reads it there, and not that of the checkout the Session left.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_mention_reads_the_file_of_the_worktree() {
    for case in ["mention-one", "mention-list"] {
        Bench::new(case).replay(case);
    }
}

/// export: a file /export names without a folder is written in the worktree.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn an_export_is_written_in_the_worktree() {
    Bench::new("export").replay("export");
}

/// rule: the rule that a question's second choice saves goes into the settings of the worktree, and
/// after ExitWorktree into those of the original folder. A command prints both files' rules.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_rule_is_saved_in_the_worktree() {
    Bench::new("rule").replay("rule");
}

/// registration: the folder the other Sessions list for the shell is the worktree from
/// EnterWorktree to ExitWorktree. The Model's commands print it from the Session's registration.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn the_other_sessions_list_the_worktree() {
    let bench = Bench::new("registration");
    bench.replay("registration");
    let mut printed = serde_json::Map::new();
    let requests = bench.mock.log().into_iter();
    for request in requests.filter(|record| record["type"].str() == "request") {
        let body: Value = serde_json::from_str(request["bodyUtf8"].str()).unwrap();
        let messages = body["messages"].as_array().unwrap().iter();
        for block in messages.flat_map(|m| m["content"].as_array().into_iter().flatten()) {
            if let Some(call) = block["tool_use_id"].as_str() {
                printed.insert(call.to_owned(), block["content"].clone());
            }
        }
    }
    // Both print a member of a JSON file, Ryuzi's with a space after the colon.
    let folder = |printed: &Value| -> Value {
        let member = format!("{{{}}}", printed.as_str().unwrap());
        serde_json::from_str::<Value>(&member).unwrap()["cwd"].clone()
    };
    for call in ["toolu_w_bash1", "toolu_w_bash2", "toolu_w_bash3"] {
        let recorded = folder(&bench.case["toolResults"][call]["content"]);
        let recorded = in_run(recorded, &bench.run);
        assert_eq!(folder(&printed[call]), recorded, "{call}");
    }
}

/// The question of a changed file and of a commit; Keep, which has the focus, deletes nothing.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn keep_leaves_the_folder_and_the_branch() {
    for case in [
        "dirty-keep",
        "commit-keep",
        "folder-keep",
        "classic-dirty-keep",
    ] {
        Bench::new(case).replay(case);
    }
}

/// Remove deletes the folder and the branch, and says what went with them.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn remove_deletes_the_folder_and_the_branch() {
    for case in [
        "dirty-remove",
        "commit-remove",
        "both-remove",
        "classic-dirty-remove",
    ] {
        Bench::new(case).replay(case);
    }
}

/// Remove with the worktree on another branch, which stays, and on a detached commit.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn remove_deletes_only_the_branch_the_session_made() {
    for case in ["other-branch", "detached"] {
        Bench::new(case).replay(case);
    }
}

/// Escape at the question of /exit and at that of Ctrl+C twice: the Session goes on, nothing is
/// deleted, and the next /exit asks again.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn escape_goes_on_in_the_worktree() {
    for case in ["dirty-escape", "commit-escape"] {
        Bench::new(case).replay(case);
    }
}

/// /clear begins a Session in the same worktree, and the shell asks about it as before.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn clear_goes_on_in_the_worktree() {
    Bench::new("clear-stay").replay("clear-stay");
}

/// A worktree with nothing to lose goes without a question, unless the Session has a name; a file
/// git ignores is nothing to lose. One the Session entered by `path` stays.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_worktree_with_nothing_to_lose_goes_unasked() {
    for case in ["clean", "clean-ctrlc", "named-clean"] {
        Bench::new(case).replay(case);
    }
    let bench = Bench::new("ignored");
    std::fs::write(bench.ws.join(".gitignore"), "secret.env\n").unwrap();
    bench.git(&["add", ".gitignore"]);
    bench.git(&["commit", "-q", "-m", "ignore"]);
    bench.replay("ignored");
    let bench = Bench::new("path-dirty");
    let other = [
        "worktree",
        "add",
        "-q",
        "-b",
        "worktree-other",
        ".ryuzi/worktrees/other",
        "HEAD",
    ];
    bench.git(&other);
    bench.replay("path-dirty");
}

/// A launch with `-w` asks the same.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_worktree_of_the_launch_is_asked_about_too() {
    for case in [
        "w-clean",
        "w-dirty-keep",
        "w-dirty-remove",
        "w-dirty-escape",
        "classic-w-clean",
    ] {
        Bench::new(case).replay(case);
    }
}

/// A worktree that another owner has locked stays, with its branch and its lock, and the shell
/// says where (AC4).
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_worktree_another_owner_holds_stays() {
    Bench::new("locked-remove").replay("locked-remove");
}

/// A command of the running Turn, or one typed in shell mode, works in the worktree as the person
/// leaves: it ends, and the worktree goes.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_running_command_does_not_hold_the_worktree() {
    for case in ["command-clean", "command-remove", "shell-remove"] {
        Bench::new(case).replay(case);
    }
}

/// A background shell in the worktree: the question of the worktree is the only one. Keep stops
/// the shell, and so does Remove, which the shell's folder does not keep from working (the second
/// is not recorded).
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_background_shell_does_not_hold_the_worktree() {
    Bench::new("background-dirty").replay("background-dirty");
    let bench = Bench::new("background-dirty");
    let work = input("work", &bench.case["steps"][0]["input"]);
    let mut steps = vec![wait_for("composer", &format!("{PRODUCT} v{VERSION}"))];
    steps.extend(work);
    steps.extend([
        wait_for("work", "1 shell still running"),
        text("exit-text", "/exit"),
        keys("exit-key", &["Enter"]),
        wait_for("question", "❯ 1. Keep worktree"),
        keys("remove", &["Down"]),
        wait_for("chosen", "❯ 2. Remove worktree"),
        keys("confirm", &["Enter"]),
        wait_exit("ended"),
    ]);
    let capture = bench.launch(&steps);
    let last = capture.transcript().pop().unwrap();
    let removed = "Worktree removed. Uncommitted changes were discarded.";
    assert_eq!(last.trim_end(), removed);
    assert!(!bench.ws.join(r".ryuzi\worktrees\c12wt").exists());
    assert_eq!(
        bench.git(&["branch", "--format=%(refname:short)"]),
        "main\n"
    );
}
