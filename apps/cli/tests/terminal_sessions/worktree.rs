//! A Session resumed after it was in a worktree (f12-background-and-delegated-work/81): the cases
//! of fixtures/background/worktree-resume-120x40.json, each with its launches in order in one
//! disposable repository. A launch types what the recording typed and compares the screens, the
//! header's folder, the exit status, the working directories the Provider is told, and what it
//! leaves: git's worktrees and branches, the folders, and whether the journals still name a
//! worktree.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::common::shell::{
    close_console, keys, row, text, wait_exit, wait_for, wait_gone, Capture, Step, PRODUCT, VERSION,
};
use super::common::worktree::{in_run, input, Bench};

const CASES: &str = "worktree-resume-120x40.json";
const KEEP: &str = "❯ 1. Keep worktree";
const REMOVE: &str = "❯ 2. Remove worktree";

/// Replays the recorded case `name` and compares every launch with it.
pub(super) fn replay(name: &str) {
    replay_in(&Bench::new(CASES, name), name);
}

/// The SessionStart hooks of away-w-gone: those of the two launches run in their folders, and the
/// one of `/resume` where the shell was started, as the worktree is gone.
pub(super) fn start_hooks() {
    let bench = Bench::new(CASES, "away-w-gone");
    let slashes = |path: &Path| path.to_str().unwrap().replace(char::from(92), "/");
    let seen = bench.run.join("seen");
    let command = format!("pwd -W >> '{}'", slashes(&seen));
    let hook = serde_json::json!({"hooks": [{"type": "command", "command": command}]});
    let settings = serde_json::json!({"hooks": {"SessionStart": [hook]}});
    bench.probe.write_settings(&settings.to_string());
    replay_in(&bench, "away-w-gone");
    let ws = slashes(&bench.ws);
    let ran = fs::read_to_string(seen).unwrap();
    let ran: Vec<&str> = ran.lines().collect();
    assert_eq!(ran, [&ws, &format!("{ws}/.ryuzi/worktrees/c12wt"), &ws]);
}

fn replay_in(bench: &Bench, name: &str) {
    prepare(bench, name);
    let launches = bench.case["launches"].as_array().unwrap();
    let mut seen = 0;
    for (n, launch) in launches.iter().enumerate() {
        let context = format!("{name}, launch {}", n + 1);
        if let Some(before) = launch["before"].as_str() {
            change(bench, before);
        }
        let sessions = sessions(bench);
        let argv = bench.argv(launch);
        let argv: Vec<String> = argv.iter().map(|arg| known(arg, &sessions)).collect();
        let steps = typed(bench, name, launch, &sessions);
        let capture = bench.launch_with(&argv, &steps, &fullscreen());
        compare(bench, launch, &capture, &context);
        seen = assert_told(bench, launch, seen, &context);
        bench.assert_after(&launch["after"], &context);
        assert_bound(bench, &launch["after"]["worktreeState"], &context);
    }
}

/// The picker of a bare `--resume` after the first launch of cut-picker. The comparator's list
/// leaves out a Session in a worktree until Ctrl+W, which Ryuzi's picker does not have.
pub(super) fn pick() {
    let bench = Bench::new(CASES, "cut-picker");
    let first = &bench.case["launches"][0];
    let steps = typed(&bench, "cut-picker", first, &[]);
    bench.launch_with(&bench.argv(first), &steps, &fullscreen());
    let steps = [
        wait_for("picker", "Work in a worktree."),
        keys("pick", &["Enter"]),
        wait_for("opened", "● DONE-1"),
        close_console("closed"),
    ];
    let capture = bench.launch_with(&["--resume".to_owned()], &steps, &fullscreen());
    let shown: Vec<String> = (0..40)
        .map(|at| row(capture.screen("opened"), at))
        .collect();
    let folder = r"\ws\.ryuzi\worktrees\c12wt".to_owned();
    assert_eq!(header(&shown), Some(folder));
}

/// The renderer of the recording also after a launch whose window was closed in its first ten
/// seconds, which the boot record counts as a failed start.
fn fullscreen() -> [(&'static str, String); 1] {
    [("RYUZI_NO_FLICKER", "1".to_owned())]
}

/// `text` with the Sessions the recording numbers.
fn known(text: &str, sessions: &[String]) -> String {
    let mut text = text.to_owned();
    for (n, session) in sessions.iter().enumerate() {
        text = text.replace(&format!("{{session{}}}", n + 1), session);
    }
    text
}

/// The profile's journals, the oldest first.
fn journals(bench: &Bench) -> Vec<PathBuf> {
    let projects = fs::read_dir(bench.probe.profile.join("projects"));
    let mut journals: Vec<PathBuf> = (projects.into_iter().flatten())
        .flat_map(|project| fs::read_dir(project.unwrap().path()).unwrap())
        .map(|file| file.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        .collect();
    journals.sort_by_key(|path| path.metadata().unwrap().created().unwrap());
    journals
}

fn sessions(bench: &Bench) -> Vec<String> {
    let name = |path: &PathBuf| path.file_stem().unwrap().to_str().unwrap().to_owned();
    journals(bench).iter().map(name).collect()
}

/// The worktree each Session's journal names last, as the recording's journals do.
fn assert_bound(bench: &Bench, recorded: &Value, context: &str) {
    for (n, journal) in journals(bench).iter().enumerate() {
        let journal = fs::read_to_string(journal).unwrap();
        let mut rows = journal
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|row| row["type"] == "worktree-state");
        let bound = rows.next_back().map(|row| row["worktreeSession"].clone());
        let recorded = recorded[format!("{{session{}}}", n + 1)].as_array();
        let recorded = recorded.and_then(|rows| rows.last()).cloned();
        let path = |bound: Option<Value>| Some(bound?["worktreePath"].as_str()?.to_owned());
        let want = path(recorded.map(|row| in_run(row, &bench.run)));
        let context = format!("{context}: the worktree of Session {}", n + 1);
        assert_eq!(path(bound), want, "{context}");
    }
}

/// The case's repository before its first launch.
fn prepare(bench: &Bench, name: &str) {
    let [path, branch] = match name {
        "w-exists" | "path" => [".ryuzi/worktrees/other", "worktree-other"],
        "far" => ["../far", "far"],
        _ => return,
    };
    bench.git(&["worktree", "add", "-q", "-b", branch, path, "HEAD"]);
}

/// What the person, or another process, does before a launch.
fn change(bench: &Bench, before: &str) {
    let tree = bench.ws.join(r".ryuzi\worktrees\c12wt");
    let path = tree.to_str().unwrap();
    let remove = || bench.git(&["worktree", "remove", "-f", "-f", path]);
    let note = |folder: &Path| {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("note.txt"), "note\n").unwrap();
    };
    if before.contains("a junction to the plain folder") {
        remove();
        let away = bench.run.join("away");
        note(&away);
        let mut link = Command::new("cmd");
        link.args(["/d", "/c", "mklink", "/J"]).args([&tree, &away]);
        let made = link.output().unwrap();
        assert!(made.status.success(), "{made:?}");
    } else if before.contains("a plain folder with note.txt") {
        remove();
        note(&tree);
    } else if before.starts_with("git worktree remove") {
        remove();
    } else if before.starts_with("the worktree's folder is deleted") {
        fs::remove_dir_all(&tree).unwrap();
    } else if before.starts_with("dirty.txt is deleted") {
        fs::remove_file(tree.join("dirty.txt")).unwrap();
    } else if before.starts_with("the worktree's lock is replaced") {
        let reason = format!("ryuzi session c12wt (pid {})", std::process::id());
        // Keep has released the Session's own.
        if (bench.git(&["worktree", "list", "--porcelain"])).contains("locked ") {
            bench.git(&["worktree", "unlock", path]);
        }
        bench.git(&["worktree", "lock", "--reason", &reason, path]);
    } else {
        panic!("no change is known for {before:?}");
    }
}

/// What the launch types: the input of each recorded step, and the wait for what its rows show.
fn typed(bench: &Bench, name: &str, launch: &Value, sessions: &[String]) -> Vec<Step> {
    let recorded = launch["steps"].as_array().unwrap();
    let first = recorded[0]["label"].as_str().unwrap();
    if first == "ended" {
        return vec![wait_exit("ended")];
    }
    let mut steps = Vec::new();
    if first != "opened" {
        steps.push(wait_for("composer", &format!("{PRODUCT} v{VERSION}")));
        if first != "work" {
            // Of a first launch the recording keeps the last screens only.
            let typed = match name {
                "far" => "Work over there.",
                _ if name.starts_with("away-") => "Say it.",
                _ => "Work in a worktree.",
            };
            steps.push(text("work-text", typed));
            steps.push(keys("work-key", &["Enter"]));
            if name == "far" {
                steps.push(wait_for("asked", "Do you want"));
                steps.push(keys("yes", &["Enter"]));
            }
            steps.extend(replied("work", "● DONE-1"));
        }
    }
    let mut before: Vec<String> = Vec::new();
    let mut ended = false;
    for step in recorded {
        let label = step["label"].as_str().unwrap();
        let typed = known(&step["input"].to_string(), sessions);
        for part in input(label, &serde_json::from_str(&typed).unwrap()) {
            let sent = part.label();
            steps.push(part);
            if sent.ends_with("-key-0") && has(&before, "  cwd:") {
                steps.push(wait_gone(&format!("{label}-closed"), "cwd:"));
            } else if sent == "next-key-1" && typed.contains("/clear") {
                steps.push(wait_gone("cleared", "DONE-1"));
            }
        }
        ended = !step["cursor"].is_null();
        let rows = bench.rows(step);
        steps.extend(waits(label, &before, &rows, ended));
        before = rows;
    }
    if launch["exitCode"].as_i64().is_none() {
        steps.push(close_console("closed"));
    } else if !ended {
        steps.extend([keys("keep", &["Enter"]), wait_exit("kept")]);
    }
    steps
}

fn has(rows: &[String], text: &str) -> bool {
    rows.iter().any(|row| row.contains(text))
}

/// The wait for the reply of a Turn, which has ended when the footer names its key no more.
fn replied(label: &str, reply: &str) -> [Step; 2] {
    [
        wait_for(&format!("{label}-reply"), reply),
        wait_gone(label, "esc to interrupt"),
    ]
}

/// The wait for what the step's rows show and the rows `before` did not; its screen is `label`'s.
fn waits(label: &str, before: &[String], rows: &[String], ended: bool) -> Vec<Step> {
    let last = |rows: &[String], mark: &str| -> Option<String> {
        let row = rows.iter().rfind(|row| row.starts_with(mark));
        row.cloned()
    };
    let new = |mark: &str| last(rows, mark).filter(|row| Some(row) != last(before, mark).as_ref());
    if ended {
        vec![wait_exit(label)]
    } else if let Some(choice) = [KEEP, REMOVE].iter().find(|choice| has(rows, choice)) {
        vec![wait_for(label, choice)]
    } else if has(rows, "  cwd:") {
        vec![wait_for(label, "cwd:")]
    } else if let Some(notice) = new("∷ ") {
        // The rows end at other words than the recording's: Ryuzi's folder has a shorter name.
        vec![wait_for(label, notice.split(' ').next_back().unwrap())]
    } else if let Some(reply) = new("● ") {
        replied(label, &reply).to_vec()
    } else {
        vec![wait_for(label, &format!("{PRODUCT} v{VERSION}"))]
    }
}

/// The screens of the launch, its header's folder, and its exit status.
fn compare(bench: &Bench, launch: &Value, capture: &Capture, context: &str) {
    if let Some(code) = launch["exitCode"].as_i64() {
        assert_eq!(capture.exit_code(), code, "{context}");
    }
    for step in launch["steps"].as_array().unwrap() {
        let label = step["label"].as_str().unwrap();
        let context = format!("{context}, {label}");
        let mut recorded = bench.rows(step);
        // The comparator prints this line when making the worktree takes longer than a second.
        recorded.retain(|row| !row.starts_with("Setting up worktree "));
        let shown: Vec<String> = (0..40).map(|at| row(capture.screen(label), at)).collect();
        if label == "ended" {
            let recorded = in_run(printed(&recorded).into(), &bench.run);
            assert_eq!(printed(&shown), recorded, "{context}");
            continue;
        }
        bench.compare(capture, step, &recorded, &context);
        if let Some(folder) = header(&shown) {
            assert_eq!(Some(folder), header(&recorded), "{context}: the header");
        }
        // The command in the last rows names the Session.
        let command = |rows: &[String]| -> Option<String> {
            let named = |row: &&String| row.starts_with("ryuzi ") || row.starts_with("claude ");
            let (_, session) = rows.iter().find(named)?.split_once(" --resume ")?;
            Some(known(session.trim_end(), &sessions(bench)))
        };
        assert_eq!(
            command(&shown),
            command(&recorded),
            "{context}: the Session"
        );
    }
}

/// The folder in the header from the workspace's name, while the screen shows it.
fn header(rows: &[String]) -> Option<String> {
    let model = |row: &String| row.ends_with("· API Usage Billing");
    let folder = &rows[rows.iter().take(4).position(model)? + 1];
    let start = folder.rfind(r"\ws").expect("the workspace");
    Some(folder[start..].trim_end().to_owned())
}

/// What a refused launch printed, wherever the console broke it, without the commit git names.
fn printed(rows: &[String]) -> String {
    let text: String = rows.concat().split_whitespace().collect();
    let commit = regex::Regex::new("wasat[0-9a-f]{7}").unwrap();
    commit.replace(&text, "wasat").into_owned()
}

/// The working directories the launch's requests tell the Provider, each request's from the reply
/// before it. `seen` records of the mock's log are of earlier launches.
fn assert_told(bench: &Bench, launch: &Value, seen: usize, context: &str) -> usize {
    const FOLDER: &str = " - Primary working directory: ";
    let folders = |text: &str| -> Vec<String> {
        let lines = text.lines().filter_map(|line| line.strip_prefix(FOLDER));
        lines.map(str::to_owned).collect()
    };
    let log = bench.mock.log();
    let requests = (log[seen..].iter()).filter(|record| record["type"].str() == "request");
    let bodies = requests
        .filter_map(|record| serde_json::from_str::<Value>(record["bodyUtf8"].str()).ok())
        .filter(|body| {
            body["tools"]
                .as_array()
                .is_some_and(|list| !list.is_empty())
        });
    let told: Vec<Vec<String>> = bodies
        .map(|body| {
            let messages = body["messages"].as_array().unwrap();
            let reply = messages.iter().rposition(|m| m["role"] == "assistant");
            let new = messages[reply.map_or(0, |at| at + 1)..].iter();
            new.flat_map(|message| {
                let blocks = message["content"].as_array().into_iter().flatten();
                let texts = blocks.filter_map(|block| block["text"].as_str());
                let texts = texts.chain(message["content"].as_str());
                texts.flat_map(folders).collect::<Vec<_>>()
            })
            .collect()
        })
        .collect();
    let recorded = in_run(launch["requests"].clone(), &bench.run);
    let recorded: Vec<Vec<String>> = (recorded.as_array().unwrap().iter())
        .map(|request| {
            let parts = request.as_array().unwrap().iter();
            parts
                .flat_map(|part| match part["environment"].as_str() {
                    Some(folder) => vec![folder.to_owned()],
                    None => folders(part["system"].as_str().unwrap_or_default()),
                })
                .collect()
        })
        .collect();
    assert_eq!(told, recorded, "{context}: the folders of the requests");
    log.len()
}
