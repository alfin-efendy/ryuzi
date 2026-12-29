//! A Session in a worktree: the two tools in the shell, and the question about the worktree when
//! the person leaves. Each test types what a case of
//! fixtures/background/worktree-shell-120x40.json typed, with the mock answering as recorded, and
//! compares the screens and what git and the folder say after the program ended (F12 R58).

use std::path::Path;

use serde_json::Value;

use super::common::shell::{
    keys, row, text, wait_exit, wait_for, wait_gone, Step, PRODUCT, VERSION,
};
use super::common::worktree::{age, in_run, input, Bench, RUNNING};
use super::composer;

const CASES: &str = "worktree-shell-120x40.json";

impl Bench {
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
        let capture = self.launch(&self.argv(&self.case), &typed);
        assert_eq!(capture.exit_code(), 0, "{context}");
        for step in steps {
            let label = step["label"].as_str().unwrap();
            self.compare(
                &capture,
                step,
                &self.rows(step),
                &format!("{context}, {label}"),
            );
        }
        self.assert_after(&self.case["after"], context);
    }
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
    Bench::new(CASES, "tools").replay("tools");
}

/// The hooks of the shell run where the Session works, and the project's folder is the launch's
/// (measured on the pinned 2.1.337 on 2026-12-26).
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn the_hooks_run_in_the_worktree() {
    let bench = Bench::new(CASES, "tools");
    let slashes = |path: &std::path::Path| path.to_string_lossy().replace(char::from(92), "/");
    let seen = bench.run.join("seen");
    let command = format!(
        "echo \"$(pwd -W) $RYUZI_PROJECT_DIR\" >> '{}'",
        slashes(&seen)
    );
    let hook = serde_json::json!({"hooks": [{"type": "command", "command": command}]});
    let settings = serde_json::json!({"hooks": {"UserPromptSubmit": [hook]}});
    bench.probe.write_settings(&settings.to_string());
    bench.replay("tools");
    let ws = slashes(&bench.ws);
    let tree = format!("{ws}/.ryuzi/worktrees/c12wt");
    let ran = [&ws, &tree, &tree].map(|folder| format!("{folder} {ws}\n"));
    assert_eq!(std::fs::read_to_string(seen).unwrap(), ran.concat());
}

/// mention-one and mention-list: in the worktree `@` offers its files, and a prompt that names one
/// reads it there, and not that of the checkout the Session left.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_mention_reads_the_file_of_the_worktree() {
    for case in ["mention-one", "mention-list"] {
        Bench::new(CASES, case).replay(case);
    }
}

/// export: a file /export names without a folder is written in the worktree.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn an_export_is_written_in_the_worktree() {
    Bench::new(CASES, "export").replay("export");
}

/// rule: the rule that a question's second choice saves goes into the settings of the worktree, and
/// after ExitWorktree into those of the original folder. A command prints both files' rules.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_rule_is_saved_in_the_worktree() {
    Bench::new(CASES, "rule").replay("rule");
}

/// registration: the folder the other Sessions list for the shell is the worktree from
/// EnterWorktree to ExitWorktree. The Model's commands print it from the Session's registration.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn the_other_sessions_list_the_worktree() {
    let bench = Bench::new(CASES, "registration");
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
        Bench::new(CASES, case).replay(case);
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
        Bench::new(CASES, case).replay(case);
    }
}

/// Remove with the worktree on another branch, which stays, and on a detached commit.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn remove_deletes_only_the_branch_the_session_made() {
    for case in ["other-branch", "detached"] {
        Bench::new(CASES, case).replay(case);
    }
}

/// Escape at the question of /exit and at that of Ctrl+C twice: the Session goes on, nothing is
/// deleted, and the next /exit asks again.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn escape_goes_on_in_the_worktree() {
    for case in ["dirty-escape", "commit-escape"] {
        Bench::new(CASES, case).replay(case);
    }
}

/// /clear begins a Session in the same worktree, and the shell asks about it as before.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn clear_goes_on_in_the_worktree() {
    Bench::new(CASES, "clear-stay").replay("clear-stay");
}

/// A worktree with nothing to lose goes without a question, unless the Session has a name; a file
/// git ignores is nothing to lose. One the Session entered by `path` stays.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_worktree_with_nothing_to_lose_goes_unasked() {
    for case in ["clean", "clean-ctrlc", "named-clean"] {
        Bench::new(CASES, case).replay(case);
    }
    let bench = Bench::new(CASES, "ignored");
    std::fs::write(bench.ws.join(".gitignore"), "secret.env\n").unwrap();
    bench.git(&["add", ".gitignore"]);
    bench.git(&["commit", "-q", "-m", "ignore"]);
    bench.replay("ignored");
    let bench = Bench::new(CASES, "path-dirty");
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
        Bench::new(CASES, case).replay(case);
    }
}

/// A worktree that another owner has locked stays, with its branch and its lock, and the shell
/// says where (AC4).
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_worktree_another_owner_holds_stays() {
    Bench::new(CASES, "locked-remove").replay("locked-remove");
}

/// Another Session works in the worktree, which it entered with `path` and so without a lock: the
/// end of the Session that made it leaves it there (not recorded).
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_worktree_another_session_works_in_stays() {
    let bench = Bench::new(CASES, "clean");
    // The mock's process stands in for the other shell.
    let pid = bench.mock.pid();
    let tree = bench.ws.join(r".ryuzi\worktrees\c12wt");
    let record = serde_json::json!({
        "pid": pid, "sessionId": "0c12c12c-0000-4000-8000-000000000081", "cwd": tree,
        "startedAt": 1, "kind": "interactive",
    });
    let sessions = bench.probe.profile.join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    std::fs::write(sessions.join(format!("{pid}.json")), record.to_string()).unwrap();
    let mut steps = vec![composer()];
    steps.extend(input("work", &bench.case["steps"][0]["input"]));
    steps.extend([
        wait_for("reply", "-DONE"),
        wait_gone("work", "esc to interrupt"),
        text("exit-text", "/exit"),
        keys("exit-key", &["Enter"]),
        wait_exit("ended"),
    ]);
    let capture = bench.launch(&bench.argv(&bench.case), &steps);
    let last = capture.transcript().join("");
    assert!(last.contains("Couldn't remove worktree. Kept at"), "{last}");
    assert!(tree.join("README.md").is_file());
    let branches = bench.git(&["branch", "--format=%(refname:short)"]);
    assert_eq!(branches, "main\nworktree-c12wt\n");
}

/// A command of the running Turn, or one typed in shell mode, works in the worktree as the person
/// leaves: it ends, and the worktree goes.
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_running_command_does_not_hold_the_worktree() {
    for case in ["command-clean", "command-remove", "shell-remove"] {
        Bench::new(CASES, case).replay(case);
    }
}

/// A background shell in the worktree: the question of the worktree is the only one. Keep stops
/// the shell, and so does Remove, which the shell's folder does not keep from working (the second
/// is not recorded).
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn a_background_shell_does_not_hold_the_worktree() {
    Bench::new(CASES, "background-dirty").replay("background-dirty");
    let bench = Bench::new(CASES, "background-dirty");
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
    let capture = bench.launch(&bench.argv(&bench.case), &steps);
    let last = capture.transcript().pop().unwrap();
    let removed = "Worktree removed. Uncommitted changes were discarded.";
    assert_eq!(last.trim_end(), removed);
    assert!(!bench.ws.join(r".ryuzi\worktrees\c12wt").exists());
    assert_eq!(
        bench.git(&["branch", "--format=%(refname:short)"]),
        "main\n"
    );
}

/// The cleanup of agents' old worktrees runs beside the shell and shows nothing (F12 R61).
#[test]
#[ignore = "needs the Windows console host; run with --ignored"]
fn the_cleanup_of_old_worktrees_shows_nothing() {
    let bench = Bench::new(CASES, "resume-away");
    let folder = bench.ws.join(".ryuzi").join("worktrees");
    let [old, young] = [(1, 40), (2, 20)].map(|(number, days)| {
        let name = format!("agent-a{number:016x}");
        let path = folder.join(&name);
        let (branch, target) = (format!("worktree-{name}"), path.to_string_lossy());
        bench.git(&["worktree", "add", "-q", "-b", &branch, &target]);
        let own = bench.git_in(&path, &["rev-parse", "--absolute-git-dir"]);
        let base = bench.git(&["rev-parse", "HEAD"]);
        std::fs::write(Path::new(own.trim()).join("RYUZI_BASE"), base).unwrap();
        age(&path, days);
        path
    });
    // The cleanup writes its record when it has ended.
    let record = bench.probe.global_state_path();
    let record = record.with_file_name("worktree-cleanup.json");
    let record = record.to_string_lossy().replace(char::from(92), "/");
    let wait = format!("!until [ -s '{record}' ]; do sleep 0.1; done; echo CLEANED-$((1+1))");
    let steps = [
        composer(),
        text("wait", &wait),
        keys("wait-key", &["Enter"]),
        wait_for("cleaned", "CLEANED-2"),
        // The command goes to the Model.
        wait_for("reply", "FIRST-DONE"),
        wait_gone("done", "esc to interrupt"),
        text("exit-text", "/exit"),
        keys("exit-key", &["Enter"]),
        wait_exit("ended"),
    ];
    let delay = [("RYUZI_TEST_WORKTREE_CLEANUP_DELAY_MS", "0".to_owned())];
    let capture = bench.launch_with(&bench.argv(&bench.case), &steps, &delay);
    assert_eq!(capture.exit_code(), 0);
    for screen in capture.screens() {
        for at in 0..40 {
            let shown = row(screen, at);
            let told = ["agent-a", "Removed", "Kept"]
                .iter()
                .any(|word| shown.contains(word));
            assert!(!told, "{shown}");
        }
    }
    assert!(!old.exists() && young.join("README.md").is_file());
    let branches = bench.git(&["branch", "--format=%(refname:short)"]);
    assert_eq!(branches, "main\nworktree-agent-a0000000000000002\n");
}
