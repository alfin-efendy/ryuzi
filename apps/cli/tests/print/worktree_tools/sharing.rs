//! Two Sessions at one worktree (f12-background-and-delegated-work/81): while a Session works in
//! it, another Session, a second launch or `ryuzi rm` neither takes it over nor removes it.
//! Ryuzi's own rules, not recorded. And what a Session there keeps of its launch's folder.

use super::*;
use std::path::PathBuf;
use std::process::{Child, Command};

/// A repository and the Provider all its Sessions send to, which answers with the calls `calls`
/// in order; None is a text that ends the Turn.
struct Shared {
    dirs: FreshDirs,
    mock: MockProvider,
    /// The profile as `RYUZI_CONFIG_DIR` names it.
    profile: PathBuf,
}

type Reply = Option<(&'static str, Value)>;

const DONE: Reply = None;

fn select() -> Reply {
    let query = json!({"query": "select:EnterWorktree,ExitWorktree"});
    Some(("ToolSearch", query))
}

fn exit_remove() -> Reply {
    Some(("ExitWorktree", json!({"action": "remove"})))
}

impl Shared {
    fn new(replies: &[Reply]) -> Shared {
        let dirs = FreshDirs::new();
        repository(&dirs, &[]);
        fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        let mut args = Vec::new();
        for (n, reply) in replies.iter().enumerate() {
            let message = format!("msg_{n}");
            let script = match reply {
                Some((name, input)) => {
                    tool_use_script(&message, &call(n), name, &input.to_string())
                }
                None => text_script(&message, "Done."),
            };
            let file = dirs.harness().join(format!("reply-{n}.sse"));
            fs::write(&file, script).unwrap();
            args.push("--queue-events".to_owned());
            args.push(file.to_string_lossy().into_owned());
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mock = MockProvider::start_with(dirs.harness(), &args);
        let profile = dirs.dir("config").to_path_buf();
        Shared {
            dirs,
            mock,
            profile,
        }
    }

    fn tree(&self) -> PathBuf {
        folders_path(&self.dirs, "c12wt")
    }

    fn start(&self, args: &[&str]) -> Child {
        let mut command: Command = self.dirs.command(args);
        command
            .env("ANTHROPIC_MODEL", "claude-opus-5-5")
            .env("RYUZI_CONFIG_DIR", &self.profile)
            .env("ANTHROPIC_API_KEY", DUMMY_KEY)
            .env("ANTHROPIC_BASE_URL", self.mock.base_url())
            .env("PATH", path_with_git())
            .envs(git_environment(&self.dirs))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command.spawn().unwrap()
    }

    /// A print launch with `args`.
    fn session(&self, args: &[&str]) -> Child {
        let print = ["-p", "Go on.", "--output-format", "stream-json"];
        let print = [&print[..], &["--verbose", "--allowedTools", "Bash"], args];
        self.start(&print.concat())
    }

    /// The Session that made the worktree c12wt, for the first three replies.
    fn made(&self) -> String {
        let records = records(self.session(&[]));
        records[0]["session_id"].as_str().unwrap().to_owned()
    }

    fn git(&self, args: &[&str]) -> String {
        git(&self.dirs, &self.dirs.workspace, args)
    }

    /// The lock git lists on the only worktree.
    fn lock(&self) -> Option<String> {
        let listed = self.git(&["worktree", "list", "--porcelain"]);
        let mut lines = listed.lines();
        lines.find_map(|line| line.strip_prefix("locked ").map(str::to_owned))
    }
}

/// The id of the call in the reply `n`.
fn call(n: usize) -> String {
    format!("toolu_{n}")
}

/// What a launch printed until it ended.
fn records(child: Child) -> Vec<Value> {
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines = stdout.lines();
    lines
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The result of the call in the reply `n`.
fn said(records: &[Value], n: usize) -> String {
    content(&answer("sharing", records, &call(n))["message"]["content"][0])
}

/// The resumed Session locks its worktree for its own process. A launch with `-w` of that name
/// enters the worktree without a right to it, and `rm` of a job that names it leaves it.
#[test]
fn a_resumed_session_keeps_others_off_its_worktree() {
    let wait = "for n in $(seq 300); do [ -f ../../../../go ] && break; sleep 0.1; done; pwd";
    let shared = Shared::new(&[
        select(),
        Some(("EnterWorktree", json!({"name": "c12wt"}))),
        DONE,
        Some(("Bash", json!({"command": wait}))),
        select(),
        exit_remove(),
        DONE,
        DONE,
    ]);
    let session = shared.made();
    let first = shared.session(&["--resume", &session]);
    super::super::wait_for_mock_request(&shared.mock, 4, "the resumed Session");
    let pid = first.id();
    let held = format!("ryuzi session c12wt (pid {pid})");
    assert_eq!(shared.lock().as_ref(), Some(&held));

    let second = records(shared.session(&["-w", "c12wt"]));
    let refused = said(&second, 5);
    assert!(refused.contains("not the owner"), "{refused}");

    let job = shared.dirs.dir("config").join("jobs").join("0c12c12c");
    fs::create_dir_all(&job).unwrap();
    let ws = &shared.dirs.workspace;
    let record = json!({
        "short": "0c12c12c", "sessionId": session, "cwd": ws, "originCwd": ws,
        "state": "stopped", "tempo": "idle", "detail": "stopped", "template": "bg",
        "intent": "Say hello.", "createdAt": 1, "updatedAt": 1,
        "worktreePath": shared.tree(), "worktreeBranch": "worktree-c12wt",
    });
    fs::write(job.join("state.json"), record.to_string()).unwrap();
    let kept = shared
        .start(&["rm", "0c12c12c"])
        .wait_with_output()
        .unwrap();
    let kept = String::from_utf8(kept.stdout).unwrap();
    assert!(
        kept.contains(&format!("still running (pid {pid})")),
        "{kept}"
    );

    assert_eq!(shared.lock(), Some(held));
    assert!(shared.tree().join("README.md").is_file());
    fs::write(shared.dirs.harness().join("go"), "").unwrap();
    let folder = said(&records(first), 3);
    assert!(folder.trim_end().ends_with("/c12wt"), "{folder}");
}

/// The process of a resumed Session works in the worktree, and its profile is still the folder
/// that a relative `RYUZI_CONFIG_DIR` names from the launch's.
#[test]
fn a_relative_profile_folder_is_named_from_the_launch_folder() {
    let mut shared = Shared::new(&[
        select(),
        Some(("EnterWorktree", json!({"name": "c12wt"}))),
        DONE,
        DONE,
    ]);
    shared.profile = "../config".into();
    let session = shared.made();
    let resumed = records(shared.session(&["--resume", &session]));
    assert_eq!(resumed[0]["cwd"], json!(shared.tree()));
}

/// What the launch folder's settings allow runs in the worktree. What only the worktree's own
/// settings allow does not (measured on the pinned 2.1.337 on 2026-12-26).
#[test]
fn a_resumed_session_keeps_the_rules_of_the_launch_folder() {
    let touch = |file: &str| Some(("Bash", json!({"command": format!("touch {file}")})));
    let shared = Shared::new(&[
        select(),
        Some(("EnterWorktree", json!({"name": "c12wt"}))),
        DONE,
        touch("launch-1"),
        touch("tree-1"),
        DONE,
    ]);
    let session = shared.made();
    let tree = shared.tree();
    for (folder, file) in [(&shared.dirs.workspace, "launch"), (&tree, "tree")] {
        let rule = format!("Bash(touch {file}-*)");
        let settings = json!({"permissions": {"allow": [rule]}});
        put(&folder.join(".ryuzi/settings.json"), &settings.to_string());
    }
    let print = ["-p", "Go on.", "--output-format", "stream-json"];
    let print = [&print[..], &["--verbose", "--resume", &session]].concat();
    let resumed = records(shared.start(&print));
    let refused = said(&resumed, 4);
    assert!(refused.contains("needs approval"), "{refused}");
    assert!(tree.join("launch-1").is_file());
    assert!(!tree.join("tree-1").exists());
}

/// The hooks of the launch's settings guard every call of a Session that leaves its worktree and
/// removes it. They run in the folder it works in. The project's folder is the launch's, as long
/// as that is there (measured on the pinned 2.1.337 on 2026-12-26, a resume and `-w`).
fn hooks_follow(resumed: bool) {
    let made = [
        select(),
        Some(("EnterWorktree", json!({"name": "c12wt"}))),
        DONE,
    ];
    let calls = [
        Some(("Bash", json!({"command": "touch first"}))),
        select(),
        exit_remove(),
        Some(("Bash", json!({"command": "touch second"}))),
        DONE,
    ];
    let before = if resumed { &made[..] } else { &[] };
    let shared = Shared::new(&[before, &calls].concat());
    let session = resumed.then(|| shared.made());
    let ws = &shared.dirs.workspace;
    let seen = shared.dirs.harness().join("seen");
    let guard = format!(
        "{{ cat; echo \"$RYUZI_PROJECT_DIR\"; pwd -W; }} >> '{}'; echo GUARD >&2; exit 2",
        forward(&seen)
    );
    let hook = json!({"matcher": "Bash", "hooks": [{"type": "command", "command": guard}]});
    let settings = json!({"hooks": {"PreToolUse": [hook]}});
    put(&ws.join(".ryuzi/settings.json"), &settings.to_string());
    let launch = match &session {
        Some(session) => ["--resume", session],
        None => {
            shared.git(&["add", "-f", ".ryuzi/settings.json"]);
            shared.git(&["commit", "-q", "-m", "guard"]);
            ["-w", "c12wt"]
        }
    };
    let launched = records(shared.session(&launch));
    for call in [before.len(), before.len() + 3] {
        let blocked = said(&launched, call);
        assert!(blocked.contains("GUARD"), "{call}: {blocked}");
    }
    let seen = fs::read_to_string(seen).unwrap();
    let lines: Vec<&str> = seen.lines().collect();
    let ran: Vec<(String, &str, &str)> = (lines.chunks(3))
        .map(|run| {
            let input: Value = serde_json::from_str(run[0]).unwrap();
            let cwd = input["cwd"].as_str().unwrap().replace('\\', "/");
            (cwd, run[1], run[2])
        })
        .collect();
    let (ws, tree) = (forward(ws), forward(&shared.tree()));
    let project = if resumed { &ws } else { &tree };
    assert_eq!(
        ran,
        [
            (tree.clone(), &project[..], &tree[..]),
            (ws.clone(), &ws[..], &ws[..])
        ]
    );
}

#[test]
fn hooks_follow_a_resumed_session() {
    hooks_follow(true);
}

#[test]
fn hooks_follow_a_launch_with_w() {
    hooks_follow(false);
}

/// The long output of a command and a hook's long reason go beside the Session's journal, from
/// where a later resume may read them (measured on the pinned 2.1.337 on 2026-12-26 for a
/// command).
#[test]
fn a_resumed_session_saves_long_output_beside_its_journal() {
    let shared = Shared::new(&[
        select(),
        Some(("EnterWorktree", json!({"name": "c12wt"}))),
        DONE,
        Some(("Bash", json!({"command": "seq 1 20000"}))),
        Some(("Bash", json!({"command": "touch guarded"}))),
        DONE,
    ]);
    let session = shared.made();
    let guard = "case $(cat) in *guarded*) seq 1 20000 >&2; exit 2;; esac";
    let hook = json!({"matcher": "Bash", "hooks": [{"type": "command", "command": guard}]});
    let settings = json!({"hooks": {"PreToolUse": [hook]}});
    let ws = &shared.dirs.workspace;
    put(&ws.join(".ryuzi/settings.json"), &settings.to_string());
    let resumed = records(shared.session(&["--resume", &session]));
    let projects = fs::read_dir(shared.dirs.dir("config").join("projects")).unwrap();
    let journal = projects
        .map(|project| project.unwrap().path().join(format!("{session}.jsonl")))
        .find(|journal| journal.is_file());
    let beside = journal.unwrap().with_extension("").join("tool-results");
    for call in [3, 4] {
        let said = said(&resumed, call);
        let (_, path) = said.split_once("Full output saved to: ").unwrap();
        let path = Path::new(path.lines().next().unwrap());
        assert_eq!(path.parent(), Some(beside.as_path()), "{call}");
        assert!(path.is_file(), "{path:?}");
    }
}

/// A worktree entered with `path` has no lock of the Session that entered it. The Session that
/// made the worktree does not remove it as long as that one works there.
#[test]
fn a_worktree_another_session_works_in_without_a_lock_is_not_removed() {
    let shared = Shared::new(&[
        select(),
        Some(("EnterWorktree", json!({"name": "c12wt"}))),
        DONE,
        exit_remove(),
        DONE,
    ]);
    let session = shared.made();
    let tree = shared.tree();
    shared.git(&["worktree", "unlock", &forward(&tree)]);
    // The test's own process stands in for a shell that works in a folder of the worktree.
    let sessions = shared.dirs.dir("config").join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let pid = std::process::id();
    let record = json!({
        "pid": pid, "sessionId": "0c12c12c-0000-4000-8000-000000000081",
        "cwd": tree.join("src"), "startedAt": 1, "kind": "interactive",
    });
    fs::write(sessions.join(format!("{pid}.json")), record.to_string()).unwrap();

    let stays = said(&records(shared.session(&["--resume", &session])), 3);
    assert!(
        stays.starts_with("Exited worktree but could not remove it."),
        "{stays}"
    );
    assert!(tree.join("README.md").is_file());
    let branches = shared.git(&["branch", "--list"]);
    assert!(branches.contains("worktree-c12wt"), "{branches}");
    assert_eq!(shared.lock(), None);
}
