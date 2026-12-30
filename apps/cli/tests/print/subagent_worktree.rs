//! Agent with isolation "worktree" (and "remote" without a remote service) and the worktree tools
//! in a sub-agent, in print mode with the packaged binary against the mock Provider and a real
//! git: the replays of fixtures/background/subagent-worktree-print.json. Each case compares the
//! requests, the tool results, the stream records and the repository the run changed. The
//! comparator's spellings become Ryuzi's by ADR 0087 as amended for agents (the folder
//! `.ryuzi/worktrees`, the lock reasons and the base file) and ADR 0005.
//!
//! A text the Model is sent is compared word for word where it is a short functional text: a
//! refusal's first sentence, a line that names a path or a branch. Where a recorded text goes on
//! with guidance, Ryuzi's own words follow and are compared by the facts listed beside the test
//! (ADR 0025, ADR 0079).

use super::agent_gates::Gates;
use super::mock_session::provider;
use super::worktree::{git, git_environment, ours, path_with_git, strings};
use super::worktree_tools::{repository, with_origin};
use super::{forward, state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Stdio;

#[path = "subagent_worktree/lifetime.rs"]
mod lifetime;
#[path = "subagent_worktree/settlement.rs"]
mod settlement;

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/subagent-worktree-print.json"
    ))
    .unwrap()
}

/// What only a sub-agent's requests hold: Ryuzi's instructions of a sub-agent.
const CHILD: &str = "You are a sub-agent:";

/// A recorded text as Ryuzi spells it (ADR 0087, ADR 0005).
fn ryuzi(recorded: &str) -> String {
    ours(recorded).replace("claude agent ", "ryuzi agent ")
}

/// What a run showed: its exit status and streams, its records, the bodies of its Model requests
/// in the order they were sent, and the process id.
struct Run {
    status: Option<i32>,
    stderr: String,
    records: Vec<Value>,
    bodies: Vec<Value>,
    pid: u32,
}

/// The run's paths, commits, process id and sub-agent IDs written as the recording's
/// placeholders.
struct Names<'a> {
    dirs: &'a FreshDirs,
    shas: &'a BTreeMap<String, String>,
    pid: u32,
}

impl Names<'_> {
    fn norm(&self, text: &str) -> String {
        let ws = self.dirs.workspace.to_string_lossy().into_owned();
        let slash = forward(&self.dirs.workspace);
        let posix = format!("/{}{}", slash[..1].to_ascii_lowercase(), &slash[2..]);
        let mut text = text
            .replace(&ws, "{ws}")
            .replace(&slash, "{wsSlash}")
            .replace(&posix, "{wsPosix}")
            .replace(&self.dirs.workspace_in_bash_tmp(), "{wsPosix}")
            .replace(&format!("(pid {})", self.pid), "(pid {pid})");
        for (name, sha) in self.shas {
            text = text.replace(sha, &format!("{{{name}}}"));
            text = text.replace(&sha[..7], &format!("{{{name}7}}"));
        }
        let id = regex::Regex::new(r"\ba[0-9a-f]{16}\b").unwrap();
        id.replace_all(&text, "{agentId}").into_owned()
    }
}

/// Makes the workspace as the case's `prepare` says: the commits it names.
fn prepare(dirs: &FreshDirs, name: &str) -> BTreeMap<String, String> {
    match name {
        "fg-settings" => {
            let settings = json!({"worktree": {
                "baseRef": "head", "symlinkDirectories": ["node_modules"], "sparsePaths": ["src"]
            }});
            with_origin(dirs, &settings)
        }
        "child-switch" | "plain-child-switch" | "plain-child-in-wt" => {
            let shas = repository(dirs, &[]);
            let other = dirs.workspace.join(".ryuzi/worktrees/other");
            let other = other.to_string_lossy().into_owned();
            let add = [
                "worktree",
                "add",
                "-q",
                "-b",
                "worktree-other",
                &other,
                "HEAD",
            ];
            git(dirs, &dirs.workspace, &add);
            shas
        }
        _ => repository(dirs, &[]),
    }
}

/// A recorded input with the run's workspace for `{ws}`, as Ryuzi spells it.
fn placed(value: &Value, ws: &str) -> Value {
    match value {
        Value::String(text) => Value::String(ryuzi(&text.replace("{ws}", ws))),
        Value::Object(members) => members
            .iter()
            .map(|(k, v)| (k.clone(), placed(v, ws)))
            .collect(),
        other => other.clone(),
    }
}

/// The recorded case's replies as the mock's scripts, in the order of the recording. The replies
/// of a background launch are routed: the Agent call, the Turn's reply after it and the
/// notification Turn's go to the main conversation's requests, those between them to the
/// sub-agent's, which wait until the Turn has ended. The Turn's request after the call and the
/// sub-agent's first one leave together, so which of them reaches the mock first is not known.
fn scripts(case: &Value, ws: &str) -> Vec<String> {
    let events = case["queueEvents"].as_array().unwrap();
    let background = events[0]["queuedToolUse"]["input"]["run_in_background"] == true;
    let last = events.len() - 1;
    let script = |(n, event): (usize, &Value)| {
        let script = match event.get("queuedToolUse") {
            Some(call) => tool_use_script(
                &format!("msg_a_{n}"),
                call["id"].as_str().unwrap(),
                call["name"].as_str().unwrap(),
                &placed(&call["input"], ws).to_string(),
            ),
            None => text_script(&format!("msg_a_{n}"), event["text"].as_str().unwrap()),
        };
        match (background, n <= 1 || n == last) {
            (false, _) => script,
            (true, true) => format!("@unless {CHILD}\n\n{script}"),
            (true, false) => format!("@match {CHILD}\n@hold {{gates}}/waiting\n\n{script}"),
        }
    };
    events.iter().enumerate().map(script).collect()
}

/// Runs the recorded case `name` in fresh directories prepared as it says, with its argv and its
/// queue.
fn launch(dirs: &FreshDirs, case: &Value, recorded: &Value) -> Run {
    let ws = dirs.workspace.to_string_lossy().into_owned();
    let mut queue = scripts(case, &ws);
    let gates = Gates::prepare(dirs.harness(), &mut queue);
    let mock = provider(dirs, &[], &queue);
    let argv: Vec<&str> = case["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let mut command = dirs.command(&argv);
    command.current_dir(&dirs.workspace);
    // Ryuzi has no built-in Model (ADR 0020): the recording's target Model is named.
    let model = recorded["provider"]["targetModel"].as_str().unwrap();
    command
        .env("ANTHROPIC_MODEL", model)
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("PATH", path_with_git())
        .envs(git_environment(dirs))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // A case built from a recorded one may name a switch.
    if let Some(switch) = case["switch"].as_str() {
        command.env(switch, "1");
    }
    let (pid, output) = gates.run(&mut command, |command| {
        let child = command.spawn().expect("launch the packaged binary");
        (child.id(), child.wait_with_output().unwrap())
    });
    let bodies = mock
        .finish()
        .into_iter()
        .filter(|request| request["path"].str() == "/v1/messages")
        .map(|request| serde_json::from_str::<Value>(request["bodyUtf8"].str()).unwrap())
        .filter(|body| body["tools"].is_array())
        .collect();
    let records = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(dirs.ssh_log(), "", "git tried ssh");
    Run {
        status: output.status.code(),
        stderr: String::from_utf8(output.stderr).unwrap(),
        records,
        bodies,
        pid,
    }
}

/// Whose request a body is: the sub-agent's, whose first prompt is the Agent call's.
fn conversation(body: &Value) -> &'static str {
    let mut texts = Vec::new();
    strings(&body["messages"][0], &mut texts);
    match texts.iter().any(|text| text == "Do the task.") {
        true => "sub-agent",
        false => "main",
    }
}

/// The record kinds of the main conversation and of the foreground sub-agent's, as the
/// recording lists them: type, subtype and whether the record is the sub-agent's. The place of a
/// task_progress record among the sub-agent's records is F01's (f01/R32), not compared here.
fn kinds(records: &[Value], recorded: bool) -> Vec<String> {
    records
        .iter()
        .filter(|record| record["subtype"] != "task_progress")
        .map(|record| {
            let sub = match recorded {
                true => record["subAgent"] == true,
                false => record["parent_tool_use_id"].is_string(),
            };
            format!(
                "{} {}{}",
                record["type"].as_str().unwrap(),
                record["subtype"].as_str().unwrap_or(""),
                if sub { " (sub-agent)" } else { "" }
            )
        })
        .collect()
}

/// The text of the tool result for `id` in the requests' messages, and whether it is an error.
fn tool_result(bodies: &[Value], id: &str) -> (String, bool) {
    for body in bodies {
        for message in body["messages"].as_array().unwrap() {
            for block in message["content"].as_array().into_iter().flatten() {
                if block["type"] == "tool_result" && block["tool_use_id"] == id {
                    let text = match &block["content"] {
                        Value::String(text) => text.clone(),
                        Value::Array(blocks) => blocks
                            .iter()
                            .filter_map(|b| b["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n"),
                        other => other.to_string(),
                    };
                    return (text, block["is_error"] == true);
                }
            }
        }
    }
    panic!("no tool result for {id}");
}

/// The recorded tool result for `id`, from the requests' new messages.
fn recorded_result(case: &Value, id: &str) -> (String, bool) {
    let requests = case["expected"]["requests"].as_array().unwrap();
    for request in requests {
        for message in request["newMessages"].as_array().into_iter().flatten() {
            for block in message["content"].as_array().unwrap() {
                if block["type"] == "tool_result" && block["tool_use_id"] == id {
                    let text = match &block["content"] {
                        Value::String(text) => text.clone(),
                        Value::Array(blocks) => blocks
                            .iter()
                            .filter_map(|b| b["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n"),
                        other => other.to_string(),
                    };
                    return (text, block["is_error"] == true);
                }
            }
        }
    }
    panic!("no recorded tool result for {id}");
}

/// The repository after the run: its worktrees, branches and status, the agent worktrees' locks
/// and base files, and each worktree's files, head and status.
fn check_repository(dirs: &FreshDirs, name: &str, case: &Value, names: &Names) {
    let repository = &case["expected"]["repository"];
    let ws = &dirs.workspace;
    let list = |args: &[&str]| names.norm(&git(dirs, ws, args));
    let want = |member: &str| ryuzi(repository[member].as_str().unwrap());
    assert_eq!(
        list(&["worktree", "list", "--porcelain"]),
        want("worktreeListPorcelain"),
        "{name}: worktrees"
    );
    assert_eq!(list(&["branch", "--list"]), want("branchList"), "{name}");
    assert_eq!(
        list(&["status", "--porcelain", "--untracked-files=all"]),
        want("statusPorcelain"),
        "{name}: status"
    );
    let folders = ws.join(".ryuzi/worktrees");
    let mut found: Vec<String> = fs::read_dir(&folders)
        .map(|entries| {
            entries
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    let recorded: Vec<String> = repository["worktreeFolders"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        found.iter().map(|f| names.norm(f)).collect::<Vec<_>>(),
        recorded,
        "{name}: folders"
    );
    let admin = ws.join(".git/worktrees");
    for (file, member) in [("locked", "locks"), ("RYUZI_BASE", "baseFiles")] {
        let mut got = serde_json::Map::new();
        for folder in &found {
            if let Ok(text) = fs::read_to_string(admin.join(folder).join(file)) {
                got.insert(names.norm(folder), Value::String(names.norm(&text)));
            }
        }
        let want: serde_json::Map<String, Value> = repository[member]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(ryuzi(v.as_str().unwrap()))))
            .collect();
        assert_eq!(got, want, "{name}: {member}");
    }
    for folder in &found {
        let worktree = &repository["worktrees"][names.norm(folder)];
        let path = folders.join(folder);
        let mut entries = Vec::new();
        listing(&path, &path, &mut entries);
        let want: Vec<String> = worktree["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| ryuzi(e.as_str().unwrap()))
            .collect();
        assert_eq!(entries, want, "{name}: entries of {folder}");
        let head = git(dirs, &path, &["rev-parse", "HEAD"]);
        assert_eq!(names.norm(head.trim()), worktree["head"], "{name}");
        let status = git(
            dirs,
            &path,
            &["status", "--porcelain", "--untracked-files=all"],
        );
        assert_eq!(
            names.norm(&status),
            ryuzi(worktree["status"].as_str().unwrap()),
            "{name}: status of {folder}"
        );
    }
}

/// A worktree's entries as the recording lists them: a folder with `/`, a link with `@`, nothing
/// below a link and nothing of `.git`.
fn listing(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap()).collect();
    entries.sort_by_key(|e| e.file_name());
    let mut folders = Vec::new();
    for entry in &entries {
        let path = entry.path();
        let rel = forward(path.strip_prefix(root).unwrap());
        if rel == ".git" {
            continue;
        }
        let kind = fs::symlink_metadata(&path).unwrap().file_type();
        if kind.is_symlink() {
            out.push(format!("{rel}@"));
        } else if kind.is_dir() {
            out.push(format!("{rel}/"));
            folders.push(path);
        } else {
            out.push(rel);
        }
    }
    for folder in folders {
        listing(root, &folder, out);
    }
}

/// The facts the environment of a sub-agent in a worktree carries after its primary working
/// directory, in Ryuzi's words (the recorded guidance: a worktree, an isolated copy; run every
/// command there and do not `cd` to the main checkout; the stash stack all checkouts share, no
/// bare `git stash` or `git stash pop`, a temporary commit, a tagged stash found by its SHA,
/// applied and dropped).
const WORKTREE_FACTS: [&str; 8] = [
    "git worktree",
    "Run every command here",
    "`cd`",
    "stash stack",
    "`git stash`",
    "temporary commit",
    "`git stash apply <sha>`",
    "`stash@{n}`",
];

/// The sub-agent's first request: its primary working directory, the worktree guidance after
/// it, the additional working directory, the git reminder's branch and the worktree tools among
/// its deferred tools.
fn check_child_request(name: &str, case: &Value, run: &Run, names: &Names) {
    let recorded = case["expected"]["requests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["conversation"] == "sub-agent")
        .unwrap();
    let body = run
        .bodies
        .iter()
        .find(|b| conversation(b) == "sub-agent")
        .unwrap_or_else(|| panic!("{name}: no sub-agent request"));
    let mut texts = Vec::new();
    strings(&body["messages"], &mut texts);
    let texts: Vec<String> = texts.iter().map(|t| names.norm(t)).collect();
    let environment = texts
        .iter()
        .find(|t| t.contains(" - Primary working directory: "))
        .unwrap_or_else(|| panic!("{name}: no environment"));
    let primary = ryuzi(recorded["primaryWorkingDirectory"].as_str().unwrap());
    let line = format!(" - Primary working directory: {primary}\n");
    assert!(environment.contains(&line), "{name}: {environment}");
    // A session's own worktree (-w) and its environment are ticket 22's; the agent's worktree is
    // this ticket's.
    let isolated = primary.contains("agent-{agentId}");
    if isolated {
        let after = &environment[environment.find(&line).unwrap() + line.len()..];
        let guidance = &after[..after.find(" - Is a git repository: true").unwrap()];
        for fact in WORKTREE_FACTS {
            assert!(guidance.contains(fact), "{name}: {fact:?} in {guidance:?}");
        }
        let additional = format!(" - Additional working directories:\n  - {primary}\n");
        assert!(environment.contains(&additional), "{name}: {environment}");
    } else if primary == "{ws}" {
        assert!(!environment.contains("stash"), "{name}: {environment}");
    }
    let branch = recorded["gitReminder"].as_str().unwrap();
    let branch = &branch[branch.find("Current branch: ").unwrap()..];
    let branch = &branch[..branch.find('\n').unwrap() + 1];
    assert!(
        texts.iter().any(|t| t.contains(branch)),
        "{name}: no {branch:?}"
    );
    let announced = texts
        .iter()
        .find(|t| t.contains("via ToolSearch"))
        .unwrap_or_else(|| panic!("{name}: no announcement"));
    for tool in ["EnterWorktree", "ExitWorktree"] {
        assert!(
            recorded["deferredTools"]
                .as_array()
                .unwrap()
                .contains(&json!(tool)),
            "{name}"
        );
        assert!(
            announced.contains(&format!("\n{tool}\n")),
            "{name}: {tool} not announced: {announced}"
        );
    }
}

/// The lines of the foreground hand-back about a worktree kept, as recorded: `worktreePath:` and
/// `worktreeBranch:` just before `<usage>`, or none.
fn worktree_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.starts_with("worktreePath: ") || l.starts_with("worktreeBranch: "))
        .map(str::to_owned)
        .collect()
}

/// Replays the recorded case `name` and compares the run with the recording: the exit, the
/// record kinds of a foreground case, the sub-agent's request, the Agent call's result and its
/// worktree lines, the sub-agent's Bash pwd, and the repository.
fn replay(name: &str) -> (FreshDirs, Run, BTreeMap<String, String>) {
    let recorded = recording();
    let case = &recorded["cases"][name];
    assert!(case.is_object(), "no case {name}");
    replay_case(name, case, &recorded)
}

/// Replays `case`, the recorded case `name` or one built from it, as [`replay`] does.
fn replay_case(
    name: &str,
    case: &Value,
    recorded: &Value,
) -> (FreshDirs, Run, BTreeMap<String, String>) {
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let shas = prepare(&dirs, name);
    let run = launch(&dirs, case, recorded);
    let names = Names {
        dirs: &dirs,
        shas: &shas,
        pid: run.pid,
    };
    let expected = &case["expected"];
    assert_eq!(run.status, Some(0), "{name}: {}", run.stderr);
    assert_eq!(run.stderr, "", "{name}");
    assert_eq!(
        run.bodies.len() as u64,
        expected["providerRequests"].as_u64().unwrap(),
        "{name}: requests"
    );
    let background = name.starts_with("bg-");
    if !background {
        let recorded_kinds = kinds(expected["records"].as_array().unwrap(), true);
        assert_eq!(
            kinds(&run.records, false),
            recorded_kinds,
            "{name}: records"
        );
    }
    check_child_request(name, case, &run, &names);
    // The Agent call's result: the hand-back of a foreground call names a worktree kept.
    if !background {
        let (want, _) = recorded_result(case, "toolu_a1");
        let (got, error) = tool_result(&run.bodies, "toolu_a1");
        assert!(!error, "{name}: {got}");
        assert!(got.contains("[Subagent hand-back]"), "{name}: {got}");
        let want = worktree_lines(&ryuzi(&want));
        assert_eq!(worktree_lines(&names.norm(&got)), want, "{name}: {got}");
        if !want.is_empty() {
            let at = got.find("\nworktreePath: ").unwrap();
            assert!(got[at..].contains("\n<usage>"), "{name}: {got}");
            let record = run
                .records
                .iter()
                .rev()
                .find(|r| {
                    r["type"] == "user"
                        && !r["parent_tool_use_id"].is_string()
                        && r["message"]["content"][0]["tool_use_id"] == "toolu_a1"
                })
                .unwrap();
            let used = names.norm(record["tool_use_result"].as_str().unwrap_or_default());
            for line in &want {
                assert!(used.contains(line.as_str()), "{name}: {used}");
            }
        }
    }
    for id in ["toolu_pwd", "toolu_list"] {
        if case["queueEvents"].to_string().contains(id) {
            let (want, _) = recorded_result(case, id);
            let (got, error) = tool_result(&run.bodies, id);
            assert!(!error, "{name}: {got}");
            assert_eq!(names.norm(&got), ryuzi(&want), "{name}: {id}");
        }
    }
    check_repository(&dirs, name, case, &names);
    (dirs, run, shas)
}

/// AC1: a foreground sub-agent runs in `.ryuzi/worktrees/agent-<agentId>` on branch
/// `worktree-agent-<agentId>`; having changed nothing, the worktree and the branch are deleted
/// when it ends, and the hand-back names no worktree.
#[test]
fn subagent_worktree_removed_when_unchanged() {
    replay("fg-noop");
}

/// AC1: a sub-agent that wrote a file with a relative path keeps its worktree and branch,
/// unlocked, and its result carries worktreePath and worktreeBranch.
#[test]
fn subagent_worktree_kept_with_a_change() {
    replay("fg-write");
}

/// F12 R34: a foreground sub-agent has the same worktree on the thread of its own that the
/// automatic switch gives it.
#[test]
fn a_waiting_sub_agent_has_its_worktree_with_the_automatic_switch() {
    let recorded = recording();
    for name in ["fg-noop", "fg-write"] {
        let mut case = recorded["cases"][name].clone();
        case["switch"] = json!("RYUZI_AUTO_BACKGROUND_TASKS");
        replay_case(name, &case, &recorded);
    }
}

/// AC1: the `worktree` settings of ticket 22 apply to the agent's worktree (baseRef head,
/// sparsePaths and symlinkDirectories); its linked folder counts as a change, so it stays.
#[test]
fn subagent_worktree_settings() {
    replay("fg-settings");
}

/// AC1: while the sub-agent runs its worktree carries the agent's git lock.
#[test]
fn subagent_worktree_lock() {
    replay("fg-lock");
}

/// AC1, ruled by the recording: cwd beside isolation "worktree" is not refused; the call runs
/// as without cwd.
#[test]
fn subagent_worktree_with_cwd() {
    replay("cwd-iso");
}

/// The recorded case `name` with its Agent call naming no isolation and the type `worker`, whose
/// `--agents` definition holds `isolation` and the members of `more`.
fn by_definition(name: &str, more: Value) -> (Value, Value) {
    let recorded = recording();
    let mut case = recorded["cases"][name].clone();
    let call = &mut case["queueEvents"][0]["queuedToolUse"]["input"];
    let isolation = call.as_object_mut().unwrap().remove("isolation").unwrap();
    call["subagent_type"] = json!("worker");
    let mut worker = json!({
        "description": "Works apart",
        "prompt": "WORKER_PROMPT",
        "isolation": isolation,
    });
    for (member, value) in more.as_object().unwrap() {
        worker[member] = value.clone();
    }
    let argv = case["argv"].as_array_mut().unwrap();
    argv.push(json!("--agents"));
    argv.push(json!(json!({ "worker": worker }).to_string()));
    (case, recorded)
}

/// Ticket 05's rule meets this one: an `--agents` definition with isolation "worktree", called
/// without isolation, runs its sub-agent in a worktree of its own, settled as for a call that
/// names the isolation: removed when the sub-agent changed nothing, kept with its change.
#[test]
fn a_definitions_isolation_makes_the_worktree() {
    for name in ["fg-noop", "fg-write"] {
        let (case, recorded) = by_definition(name, json!({}));
        replay_case(name, &case, &recorded);
    }
}

/// Outside a repository the two choices differ: remote falls back to a local run,
/// worktree is refused. The call wins in both directions (chunk-g998fret.js, co).
#[test]
fn the_calls_isolation_overrides_the_definition() {
    for (defined, called) in [("worktree", "remote"), ("remote", "worktree")] {
        let (mut case, recorded) = by_definition("fg-noop", json!({"isolation":defined}));
        let events = case["queueEvents"].as_array_mut().unwrap();
        events[0]["queuedToolUse"]["input"]["isolation"] = json!(called);
        events.remove(1); // No pwd call.
        let refused = called == "worktree";
        if refused {
            events.remove(1); // No child reply.
        }
        let dirs = FreshDirs::new();
        fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        let run = launch(&dirs, &case, &recorded);
        assert_eq!(run.status, Some(0), "{}", run.stderr);
        let (result, error) = tool_result(&run.bodies, "toolu_a1");
        assert_eq!(error, refused, "{result}");
        if refused {
            assert_eq!(run.bodies.len(), 2);
            assert!(result.contains("not in a git repository"), "{result}");
        } else {
            assert_eq!(run.bodies.len(), 3);
            assert_eq!(conversation(&run.bodies[1]), "sub-agent");
            assert!(result.contains("CHILD-DONE"), "{result}");
        }
    }
}

/// A definition refused as unsupported (a hook, ticket 05) that names isolation starts nothing:
/// the Agent call fails with the refusal, no sub-agent asks the Model, and no worktree, folder or
/// branch is made.
#[test]
fn a_refused_definition_with_isolation_makes_no_worktree() {
    let hooks = json!({"PreToolUse": [{"matcher": "Read", "hooks": [
        {"type": "command", "command": "echo HOOK_26"}
    ]}]});
    let (mut case, recorded) = by_definition("fg-noop", json!({ "hooks": hooks }));
    let events = case["queueEvents"].as_array_mut().unwrap();
    events.drain(1..events.len() - 1);
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let shas = prepare(&dirs, "fg-noop");
    let run = launch(&dirs, &case, &recorded);
    assert_eq!(run.status, Some(0), "{}", run.stderr);
    assert_eq!(run.bodies.len(), 2, "a sub-agent asked the Model");
    assert!(run.bodies.iter().all(|body| conversation(body) == "main"));
    let (refusal, error) = tool_result(&run.bodies, "toolu_a1");
    assert!(error, "{refusal}");
    assert!(refusal.contains("not supported yet"), "{refusal}");
    let ws = &dirs.workspace;
    assert!(!ws.join(".ryuzi/worktrees").exists());
    let names = Names {
        dirs: &dirs,
        shas: &shas,
        pid: run.pid,
    };
    let worktrees = names.norm(&git(&dirs, ws, &["worktree", "list", "--porcelain"]));
    assert_eq!(worktrees.matches("worktree ").count(), 1, "{worktrees}");
    let branches = git(&dirs, ws, &["branch", "--list"]);
    assert!(!branches.contains("worktree-"), "{branches}");
}

/// The notification's `<worktree>` element of a background sub-agent, as recorded: none for a
/// worktree removed.
fn notified_worktree(names: &Names, run: &Run) -> Option<String> {
    let body = run.bodies.last().unwrap();
    let mut texts = Vec::new();
    strings(&body["messages"], &mut texts);
    let notice = texts
        .iter()
        .find(|t| t.contains("<task-notification>"))
        .expect("a notification");
    let start = notice.find("<worktree>")?;
    let end = notice.find("</worktree>").unwrap() + "</worktree>".len();
    Some(names.norm(&notice[start..end]))
}

/// The recorded `<worktree>` element of case `name`'s notification.
fn recorded_worktree(name: &str) -> Option<String> {
    let recorded = recording();
    let requests = recorded["cases"][name]["expected"]["requests"]
        .as_array()
        .unwrap()
        .clone();
    let mut texts = Vec::new();
    strings(&json!(requests.last()), &mut texts);
    let notice = texts.iter().find(|t| t.contains("<task-notification>"))?;
    let start = notice.find("<worktree>")?;
    let end = notice.find("</worktree>").unwrap() + "</worktree>".len();
    Some(ryuzi(&notice[start..end]))
}

/// AC1: a background launch whose sub-agent changed nothing: the worktree is gone and the
/// notification names none. Only the worktree's effects and the result's worktree members are
/// compared; notification timing is ticket 39's.
#[test]
fn subagent_worktree_background_unchanged() {
    let (dirs, run, shas) = replay("bg-noop");
    let names = Names {
        dirs: &dirs,
        shas: &shas,
        pid: run.pid,
    };
    assert_eq!(recorded_worktree("bg-noop"), None);
    assert_eq!(notified_worktree(&names, &run), None);
}

/// AC1: a background sub-agent that wrote a file keeps its worktree, and its notification
/// carries the worktree's path and branch.
#[test]
fn subagent_worktree_background_kept() {
    let (dirs, run, shas) = replay("bg-write");
    let names = Names {
        dirs: &dirs,
        shas: &shas,
        pid: run.pid,
    };
    let want = recorded_worktree("bg-write").expect("a recorded worktree");
    assert_eq!(notified_worktree(&names, &run), Some(want));
}

/// The Turn's request after a background launch and the sub-agent's first one leave together and
/// reach the mock in either order. Each takes the replies of its own conversation, also when the
/// sub-agent's request arrives first, and the sub-agent's first reply stays held until its gate
/// opens. The mock handed its replies out by arrival: that request took the Turn's reply after the
/// launch, and the Turn took the sub-agent's Write call (gate flake: mock replies by arrival while
/// sub-agents run).
#[test]
fn background_mock_answers_each_request_whichever_arrives_first() {
    let recorded = recording();
    let case = &recorded["cases"]["bg-write"];
    let dirs = FreshDirs::new();
    let ws = dirs.workspace.to_string_lossy().into_owned();
    let mut queue = scripts(case, &ws);
    let _gates = Gates::prepare(dirs.harness(), &mut queue);
    let mock = provider(&dirs, &[], &queue);
    let prompt = json!({"role": "user", "content": "Delegate it."});
    let call = json!({"type": "tool_use", "id": "toolu_a1", "name": "Agent", "input": {}});
    let result = json!({"type": "tool_result", "tool_use_id": "toolu_a1", "content": "Launched"});
    let launch = json!([
        prompt,
        {"role": "assistant", "content": [call]},
        {"role": "user", "content": [result]},
    ]);
    let called = mock.ask(json!([prompt]));
    // The sub-agent's first request reaches the mock before the Turn's.
    let child = mock.send(json!([{"role": "user", "content": format!("{CHILD} Do the task.")}]));
    let turn = mock.ask(launch);
    fs::write(dirs.harness().join("waiting"), "").unwrap();
    let child = child.answer();
    assert_eq!(
        [called, turn, child],
        [
            (200, String::new()),
            (200, "DONE-26".to_owned()),
            (200, String::new())
        ]
    );
}

/// AC5: isolation "remote" without a remote service runs in a worktree in a git repository, as
/// isolation "worktree" does.
#[test]
fn subagent_worktree_remote_in_a_repository() {
    replay("remote-git");
}

/// The facts of Ryuzi's words after the recorded first sentence of a sub-agent's refused
/// worktree call, by that sentence:
/// - `EnterWorktree cannot create a worktree from a subagent…`: the sub-agent keeps the working
///   directory its Agent call gave it. (The comparator's pointers to a `path` switch and to an
///   Agent `cwd` are left out: neither works in a sub-agent, as child-switch and cwd-iso record.)
/// - `ExitWorktree cannot be called from a subagent…`: the sub-agent stays where it is; `cd` in
///   Bash moves within its folder.
/// - `Entering “…” would not give this agent write access there…`: the sub-agent writes only in
///   the worktree it works in, the path is another worktree, and the change belongs in the copy
///   under its own worktree; both folders named.
fn child_facts(head: &str, cwd: &str, path: &str) -> Vec<String> {
    match head {
        h if h.starts_with("EnterWorktree cannot") => {
            vec!["working directory its Agent call".into()]
        }
        h if h.starts_with("ExitWorktree cannot") => vec!["`cd`".into(), "Bash".into()],
        h if h.starts_with("Entering ") => vec![
            format!("writes only in the worktree {cwd}"),
            format!("{path} is another worktree"),
            format!("copy under {cwd}"),
        ],
        _ => Vec::new(),
    }
}

/// Compares a sub-agent's worktree call result with the recorded one: its first sentence word
/// for word, the rest by its facts, the tags and the error flag as recorded.
fn compare_child(name: &str, id: &str, case: &Value, run: &Run, names: &Names, cwd: &str) {
    let (want, want_error) = recorded_result(case, id);
    let (got, error) = tool_result(&run.bodies, id);
    let got = names.norm(&got);
    let want = ryuzi(&want);
    assert_eq!(error, want_error, "{name} {id}: {got}");
    let tag = "<tool_use_error>";
    assert_eq!(
        got.starts_with(tag),
        want.starts_with(tag),
        "{name} {id}: {got}"
    );
    let want = want
        .trim_start_matches(tag)
        .trim_end_matches("</tool_use_error>");
    let got = got
        .trim_start_matches(tag)
        .trim_end_matches("</tool_use_error>");
    let end = |text: &str| {
        let at = text.find(". ").map_or(text.len(), |at| at + 1);
        // A quoted path holds dots: the first sentence ends after the closing quote.
        match text.find('\u{201d}') {
            Some(quote) if quote < at => {
                quote
                    + text[quote..]
                        .find(". ")
                        .map_or(text.len() - quote, |at| at + 1)
            }
            _ => at,
        }
    };
    let head = &want[..end(want)];
    assert!(got.starts_with(head), "{name} {id}: {got:?} vs {head:?}");
    if head.len() == want.len() {
        assert_eq!(got, want, "{name} {id}");
        return;
    }
    let path = "{ws}\\.ryuzi\\worktrees\\other";
    for fact in child_facts(head, cwd, path) {
        assert!(got.contains(&fact), "{name} {id}: {fact:?} in {got:?}");
    }
}

/// AC2: in a sub-agent isolated in a worktree the worktree tools are deferred tools; EnterWorktree
/// without path and ExitWorktree are refused with the recorded first sentences.
#[test]
fn subagent_worktree_tools_refused_in_the_child() {
    let (dirs, run, shas) = replay("child-enter");
    let names = Names {
        dirs: &dirs,
        shas: &shas,
        pid: run.pid,
    };
    let case = &recording()["cases"]["child-enter"];
    for id in ["toolu_enter", "toolu_exit"] {
        compare_child("child-enter", id, case, &run, &names, "");
    }
}

/// AC2, ruled by the recording: EnterWorktree with the path of another worktree fails in the
/// isolated sub-agent: it stays in its own worktree, and the parent stays in the workspace.
#[test]
fn subagent_worktree_switch_refused_in_the_child() {
    let (dirs, run, shas) = replay("child-switch");
    let names = Names {
        dirs: &dirs,
        shas: &shas,
        pid: run.pid,
    };
    let case = &recording()["cases"]["child-switch"];
    let own = "{ws}\\.ryuzi\\worktrees\\agent-{agentId}";
    compare_child("child-switch", "toolu_enter", case, &run, &names, own);
    let (want, _) = recorded_result(case, "toolu_mpwd");
    let (got, _) = tool_result(&run.bodies, "toolu_mpwd");
    assert_eq!(names.norm(&got), want);
}

/// AC2: a sub-agent without isolation is refused EnterWorktree with a name, a switch from the
/// repository root and ExitWorktree; the parent stays where it was.
#[test]
fn subagent_worktree_tools_refused_in_a_plain_child() {
    for name in ["plain-child-enter", "plain-child-switch"] {
        let (dirs, run, shas) = replay(name);
        let names = Names {
            dirs: &dirs,
            shas: &shas,
            pid: run.pid,
        };
        let case = &recording()["cases"][name];
        for id in ["toolu_enter", "toolu_exit"] {
            if case["queueEvents"].to_string().contains(id) {
                compare_child(name, id, case, &run, &names, "");
            }
        }
        let (want, _) = recorded_result(case, "toolu_mpwd");
        let (got, _) = tool_result(&run.bodies, "toolu_mpwd");
        assert_eq!(names.norm(&got), want, "{name}");
    }
}

/// AC2: a sub-agent without isolation in a session launched with -w cannot switch into another
/// worktree either; the session's worktree keeps its lock.
#[test]
fn subagent_worktree_switch_refused_in_a_session_worktree() {
    let (dirs, run, shas) = replay("plain-child-in-wt");
    let names = Names {
        dirs: &dirs,
        shas: &shas,
        pid: run.pid,
    };
    let case = &recording()["cases"]["plain-child-in-wt"];
    let session = "{ws}\\.ryuzi\\worktrees\\pw";
    compare_child(
        "plain-child-in-wt",
        "toolu_enter",
        case,
        &run,
        &names,
        session,
    );
}
