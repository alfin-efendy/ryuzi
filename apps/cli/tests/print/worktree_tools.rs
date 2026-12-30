//! EnterWorktree and ExitWorktree in print mode with the packaged binary against the mock Provider
//! and a real git: the replays of fixtures/background/worktree-tools-print.json. Each case compares
//! the requests, the tool results, the stream records and the repository the calls changed. The
//! comparator's spellings become Ryuzi's by ADR 0087 (the folder `.ryuzi/worktrees`, the lock
//! reason and the base file), ADR 0005 (the project settings file) and ADR 0026 (the instruction
//! file `AGENTS.md`).
//!
//! A text the tools send is compared word for word where it is a short functional text: an input
//! error, a permission question, a status sentence that names a path, a branch or a count. Where a
//! recorded text goes on with guidance, Ryuzi's own words follow the same functional head and are
//! compared by the facts listed beside [`facts`] (ADR 0025, ADR 0079).

use super::worktree::{commit, git, git_environment, ours, path_with_git, put, strings};
use super::{forward, state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Stdio;

#[path = "worktree_tools/resuming.rs"]
mod resuming;
#[path = "worktree_tools/sharing.rs"]
mod sharing;

const TOOLS: [&str; 2] = ["EnterWorktree", "ExitWorktree"];

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/worktree-tools-print.json"
    ))
    .unwrap()
}

/// A recorded text as Ryuzi sends it: ADR 0087's names and Ryuzi's instruction file.
fn ryuzi(recorded: &str) -> String {
    ours(recorded).replace("CLAUDE.md", "AGENTS.md")
}

/// The workspace as a repository with one commit of README.md and `files`: its commit as `head`.
pub(super) fn repository(dirs: &FreshDirs, files: &[(&str, &str)]) -> BTreeMap<String, String> {
    let ws = &dirs.workspace;
    git(dirs, ws, &["init", "-q", "-b", "main"]);
    git(dirs, ws, &["config", "user.name", "Probe"]);
    git(dirs, ws, &["config", "user.email", "probe@example.invalid"]);
    put(&ws.join("README.md"), "probe\n");
    for (file, text) in files {
        put(&ws.join(file), text);
    }
    git(dirs, ws, &["add", "-A"]);
    git(dirs, ws, &["commit", "-q", "-m", "first"]);
    let head = git(dirs, ws, &["rev-parse", "HEAD"]).trim().to_owned();
    BTreeMap::from([("head".to_owned(), head)])
}

/// The settings case's origin layout: a bare origin at A with the settings file, the workspace
/// cloned from it over file://, origin moved on to C by another clone, and the workspace's own
/// unpushed commit B; an ignored node_modules folder in the workspace.
pub(super) fn with_origin(dirs: &FreshDirs, settings: &Value) -> BTreeMap<String, String> {
    let root = dirs.harness();
    let origin = root.join("origin.git");
    let seed = root.join("seed");
    let url = format!("file:///{}", forward(&origin));
    git(
        dirs,
        root,
        &["init", "-q", "--bare", "-b", "main", &forward(&origin)],
    );
    git(dirs, root, &["clone", "-q", &url, &forward(&seed)]);
    put(&seed.join(".ryuzi/settings.json"), &settings.to_string());
    put(&seed.join(".gitignore"), "node_modules/\n");
    put(&seed.join("src/a.txt"), "a\n");
    put(&seed.join("docs/b.txt"), "b\n");
    let a = commit(dirs, &seed, "README.md", "probe");
    git(dirs, &seed, &["push", "-q", "origin", "main"]);
    git(dirs, &dirs.workspace, &["clone", "-q", &url, "."]);
    let c = commit(dirs, &seed, "remote.txt", "remote");
    git(dirs, &seed, &["push", "-q", "origin", "main"]);
    let b = commit(dirs, &dirs.workspace, "src/local.txt", "local");
    put(
        &dirs.workspace.join("node_modules/pkg/index.js"),
        "module.exports = 1;\n",
    );
    BTreeMap::from([("A".into(), a), ("B".into(), b), ("C".into(), c)])
}

/// Makes the workspace as the case's `prepare` says: the commits it names.
fn prepare(dirs: &FreshDirs, name: &str, case: &Value) -> BTreeMap<String, String> {
    let other = |dirs: &FreshDirs| {
        let path = dirs
            .workspace
            .join(".ryuzi")
            .join("worktrees")
            .join("other");
        let path = path.to_string_lossy().into_owned();
        git(
            dirs,
            &dirs.workspace,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "worktree-other",
                &path,
                "HEAD",
            ],
        );
    };
    match name {
        "enter-nogit" => BTreeMap::new(),
        "settings" => with_origin(dirs, &case["projectSettings"]["json"]),
        "switch-unknown" => {
            let shas = repository(dirs, &[(".gitignore", "elsewhere/\n")]);
            put(&dirs.workspace.join("elsewhere/note.txt"), "note\n");
            shas
        }
        "name-and-path" | "already-and-switch" | "switch-remove" => {
            let shas = repository(dirs, &[]);
            other(dirs);
            shas
        }
        _ => repository(dirs, &[]),
    }
}

/// What a run showed: its exit status, streams and records, the bodies of the main requests and
/// the child's process id.
struct Run {
    status: Option<i32>,
    stderr: String,
    records: Vec<Value>,
    bodies: Vec<Value>,
    pid: u32,
}

/// Replays the recorded case `name` in fresh directories and compares it with the recording.
fn replay(name: &str) {
    let recorded = recording();
    let case = &recorded["cases"][name];
    assert!(case.is_object(), "no case {name}");
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let mut shas = prepare(&dirs, name, case);
    let run = launch(&dirs, name, case, &recorded);
    if name == "exit-remove-commit"
        && !git(
            &dirs,
            &dirs.workspace,
            &["branch", "--list", "worktree-c12wt"],
        )
        .is_empty()
    {
        let wip = git(&dirs, &dirs.workspace, &["rev-parse", "worktree-c12wt"]);
        shas.insert("wip".into(), wip.trim().to_owned());
    }
    check(&dirs, name, case, &run, &shas);
    let root = dirs.harness().to_owned();
    drop(dirs);
    assert!(
        !root.try_exists().unwrap(),
        "{name}: test repository left behind"
    );
}

fn launch(dirs: &FreshDirs, name: &str, case: &Value, recorded: &Value) -> Run {
    launch_in(dirs, &dirs.workspace, name, case, recorded)
}

/// [`launch`] with `dir` as the Session's working directory.
fn launch_in(dirs: &FreshDirs, dir: &Path, name: &str, case: &Value, recorded: &Value) -> Run {
    let ws = dirs.workspace.to_string_lossy().into_owned();

    let mut mock_args = Vec::new();
    for (n, event) in case["queueEvents"].as_array().unwrap().iter().enumerate() {
        let script = match event.get("queuedToolUse") {
            Some(call) => {
                let input = placed(&call["input"], &ws).to_string();
                tool_use_script(
                    &format!("msg_w_{n}"),
                    call["id"].as_str().unwrap(),
                    call["name"].as_str().unwrap(),
                    &input,
                )
            }
            None => text_script(&format!("msg_w_{n}"), event["text"].as_str().unwrap()),
        };
        let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
        fs::write(&file, script).unwrap();
        mock_args.push("--queue-events".to_owned());
        mock_args.push(file.to_string_lossy().into_owned());
    }
    let mock_args: Vec<&str> = mock_args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &mock_args);
    let argv: Vec<&str> = case["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let mut command = dirs.command(&argv);
    command.current_dir(dir);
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
    let child = command.spawn().expect("launch the packaged binary");
    let pid = child.id();
    let output = child.wait_with_output().unwrap();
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
        .map(|line| serde_json::from_str(line).unwrap_or_else(|_| panic!("{name}: {line}")))
        .collect();
    let run = Run {
        status: output.status.code(),
        stderr: String::from_utf8(output.stderr).unwrap(),
        records,
        bodies,
        pid,
    };
    assert_eq!(dirs.ssh_log(), "", "git tried ssh");
    run
}

/// The run's paths, commits, process id and generated name written as the recording's
/// placeholders.
struct Names<'a> {
    dirs: &'a FreshDirs,
    shas: &'a BTreeMap<String, String>,
    pid: u32,
    generated: Option<String>,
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
        }
        if let Some(generated) = &self.generated {
            text = text.replace(generated, "{name}");
        }
        text
    }

    /// Every string in `value` normalized.
    fn value(&self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.norm(text)),
            Value::Array(items) => Value::Array(items.iter().map(|v| self.value(v)).collect()),
            Value::Object(members) => Value::Object(
                members
                    .iter()
                    .map(|(k, v)| (k.clone(), self.value(v)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

/// A recorded input with the run's workspace for `{ws}`, as Ryuzi spells it.
fn placed(value: &Value, ws: &str) -> Value {
    match value {
        Value::String(text) => Value::String(ryuzi(&text.replace("{ws}", ws))),
        Value::Object(members) => Value::Object(
            members
                .iter()
                .map(|(k, v)| (k.clone(), placed(v, ws)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Every string of a recorded value as Ryuzi spells it.
fn ryuzi_value(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(ryuzi(text)),
        Value::Array(items) => Value::Array(items.iter().map(ryuzi_value).collect()),
        Value::Object(members) => Value::Object(
            members
                .iter()
                .map(|(k, v)| (k.clone(), ryuzi_value(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The facts a recorded text carries after its functional head, which Ryuzi's own words must
/// carry too, by the head that starts the text:
/// - `Created worktree at`, `Entered worktree at`: the session now works in the worktree, which
///   ExitWorktree leaves; at the end of the session the user is asked about it.
/// - `Already in a worktree session.`: pass `path` to move into another worktree; leave with
///   ExitWorktree before making a new one.
/// - `No-op: there is no active EnterWorktree session to exit.`: the tool only acts on a worktree
///   EnterWorktree made or entered in this session, never on one made by hand or in an earlier
///   session, and nothing on disk changed.
/// - `Worktree has …. Removing will discard this work permanently.` as a refusal: ask the user,
///   then call again with `discard_changes: true`, or keep the worktree with `"keep"`.
/// - `This session is not the owner of the worktree at “…”`: the session entered a worktree it
///   did not make, so the tool will not remove it; `"keep"` returns to the original folder; `git
///   worktree remove` removes it, and git refuses while another session's lock is on it.
/// - `Cannot create a worktree: not in a git repository and no WorktreeCreate hooks are
///   configured.`: other version control needs the WorktreeCreate and WorktreeRemove hooks.
/// - The environment update after a worktree was entered: run every command in the worktree and
///   do not `cd` back; the stash stack is shared with every checkout, so no bare `git stash` or
///   `git stash pop`, a temporary commit instead, or a tagged stash found again by its SHA and
///   applied, not popped, and dropped. After leaving: the directory is no longer a worktree.
fn facts(head: &str) -> &'static [&'static str] {
    match head {
        h if h.starts_with("Created worktree at") || h.starts_with("Entered worktree at") => {
            &["works in this worktree", "ExitWorktree", "asked"]
        }
        h if h.starts_with("Already in a worktree session.") => &["`path`", "ExitWorktree"],
        h if h.starts_with("No-op:") => &["EnterWorktree", "by hand", "earlier session", "Nothing"],
        h if h.starts_with("Worktree has") => &["user", "discard_changes: true", "\"keep\""],
        h if h.starts_with("This session is not the owner") => {
            &["did not make", "\"keep\"", "git worktree remove", "lock"]
        }
        h if h.starts_with("Cannot create a worktree") => &["WorktreeCreate", "WorktreeRemove"],
        h if h.split(" (was ").next().unwrap().contains("worktrees") => &[
            "every command",
            "`cd`",
            "stash stack",
            "`git stash`",
            "`git stash pop`",
            "temporary commit",
            "`git stash push -u -m \"<unique-tag>\"`",
            "`git stash list --format='%H %gs'`",
            "`git stash apply <sha>`",
            "`stash@{n}`",
        ],
        h if h.contains("(was ") => &["not a git worktree"],
        _ => &[],
    }
}

/// The functional head of a recorded text whose rest is guidance, or None when the whole text is
/// functional and compared word for word.
fn head(recorded: &str) -> Option<String> {
    let tag = "<tool_use_error>";
    let text = recorded.strip_prefix(tag).unwrap_or(recorded);
    let (from, mark) = [
        ("Created worktree at ", "”."),
        ("Entered worktree at ", "”."),
        ("Already in a worktree session", "."),
        (
            "No-op: there is no active EnterWorktree session to exit",
            ".",
        ),
        ("This session is not the owner of the worktree at “", "”"),
        ("Cannot create a worktree", "configured."),
        ("Worktree has ", "permanently."),
        ("# Environment update\n - Primary working directory: ", ")"),
    ]
    .into_iter()
    .filter(|_| !text.contains("\n - Is a git repository: "))
    .find(|(from, _)| text.starts_with(from))?;
    // A branch, a path and a count come before the mark.
    let after = match from {
        "Created worktree at " | "Entered worktree at " => text.find("on branch “")?,
        _ => from.len(),
    };
    let end = after + text[after..].find(mark)? + mark.len();
    let head = format!(
        "{}{}",
        &recorded[..recorded.len() - text.len()],
        &text[..end]
    );
    (end < text.trim_end_matches("</tool_use_error>").len()).then_some(head)
}

/// Compares Ryuzi's text with the recorded one: word for word, or by its head and facts.
fn compare_text(name: &str, recorded: &str, got: &str) {
    let recorded = ryuzi(recorded);
    let Some(head) = head(&recorded) else {
        assert_eq!(got, recorded, "{name}");
        return;
    };
    assert!(
        got.starts_with(&head),
        "{name}: {got:?} does not start {head:?}"
    );
    let rest = &got[head.len()..];
    assert!(!rest.trim().is_empty(), "{name}: nothing after {head:?}");
    let core = head
        .trim_start_matches("<tool_use_error>")
        .trim_start_matches("Error: ");
    for fact in facts(core) {
        assert!(rest.contains(fact), "{name}: {fact:?} missing in {got:?}");
    }
    let end = "</tool_use_error>";
    assert_eq!(
        got.ends_with(end),
        recorded.ends_with(end),
        "{name}: {got:?}"
    );
}

/// The text of a tool_result block's content.
fn content(block: &Value) -> String {
    match &block["content"] {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// The calls of the worktree tools and of Bash in the recorded records, by ID.
fn compared_calls(records: &[Value]) -> Vec<(String, String)> {
    records
        .iter()
        .filter(|r| r["type"] == "assistant")
        .flat_map(|r| r["content"].as_array().unwrap().iter())
        .filter(|b| b["type"] == "tool_use")
        .map(|b| {
            (
                b["id"].as_str().unwrap().to_owned(),
                b["name"].as_str().unwrap().to_owned(),
            )
        })
        .filter(|(_, tool)| TOOLS.contains(&tool.as_str()) || tool == "Bash")
        .collect()
}

/// Ryuzi's user record that answers `id`.
fn answer<'a>(name: &str, records: &'a [Value], id: &str) -> &'a Value {
    records
        .iter()
        .find(|r| {
            r["type"] == "user"
                && r["message"]["content"]
                    .as_array()
                    .is_some_and(|c| c.iter().any(|b| b["tool_use_id"] == id))
        })
        .unwrap_or_else(|| panic!("{name}: no user record for {id}"))
}

/// Compares the run with the recording's `expected` after the identity substitutions.
fn check(dirs: &FreshDirs, name: &str, case: &Value, run: &Run, shas: &BTreeMap<String, String>) {
    let expected = &case["expected"];
    let folders = dirs.workspace.join(".ryuzi/worktrees");
    let found: Vec<String> = fs::read_dir(&folders)
        .map(|entries| {
            let mut names: Vec<String> = entries
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        })
        .unwrap_or_default();
    let generated = case.get("generatedName").map(|generated| {
        let form = regex::Regex::new(generated["form"].as_str().unwrap()).unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(form.is_match(&found[0]), "generated name {:?}", found[0]);
        found[0].clone()
    });
    let names = Names {
        dirs,
        shas,
        pid: run.pid,
        generated,
    };
    assert_eq!(
        run.status,
        Some(expected["exitCode"].as_i64().unwrap() as i32),
        "{name}: {}",
        run.stderr
    );
    assert_eq!(
        names.norm(&run.stderr),
        ryuzi(expected["stderrUtf8"].as_str().unwrap())
    );
    check_records(name, expected, run, &names);
    check_requests(name, case, run, &names);
    check_repository(dirs, name, expected, &found, &names);
}

/// The init record's offer, each compared call's user record, the permission denials and the
/// result's list of them.
fn check_records(name: &str, expected: &Value, run: &Run, names: &Names) {
    let recorded = expected["records"].as_array().unwrap();
    let kinds = |records: &[Value]| -> Vec<String> {
        records
            .iter()
            .map(|r| format!("{} {}", r["type"], r["subtype"]))
            .collect()
    };
    assert_eq!(kinds(&run.records), kinds(recorded), "{name}: record kinds");
    let init = run
        .records
        .iter()
        .find(|r| r["type"] == "system" && r["subtype"] == "init")
        .expect("an init record");
    let listed: Vec<&str> = init["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap())
        .collect();
    for tool in TOOLS {
        assert!(listed.contains(&tool), "{name}: init lists {listed:?}");
    }
    for (id, tool) in compared_calls(recorded) {
        let want = recorded
            .iter()
            .find(|r| {
                r["type"] == "user"
                    && r["content"]
                        .as_array()
                        .is_some_and(|c| c.iter().any(|b| b["tool_use_id"] == id))
            })
            .unwrap();
        let got = answer(name, &run.records, &id);
        let want_block = &want["content"][0];
        let got_block = got["message"]["content"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["tool_use_id"] == id.as_str())
            .unwrap();
        let label = format!("{name} {id}");
        compare_text(
            &label,
            &content(want_block),
            &names.norm(&content(got_block)),
        );
        assert_eq!(
            got_block.get("is_error").cloned().unwrap_or(Value::Null),
            want_block.get("is_error").cloned().unwrap_or(Value::Null),
            "{label}: is_error"
        );
        if tool == "Bash" {
            continue;
        }
        let used = names.value(&got["tool_use_result"]);
        match &want["tool_use_result"] {
            Value::String(text) => {
                let text = text.strip_prefix("Error: ").unwrap_or(text);
                let got = used.as_str().unwrap_or_else(|| panic!("{label}: {used}"));
                let prefix = if text.starts_with("InputValidationError") {
                    ""
                } else {
                    "Error: "
                };
                let got = got
                    .strip_prefix(prefix)
                    .unwrap_or_else(|| panic!("{label}: {got:?} lacks {prefix:?}"));
                compare_text(&label, text, got);
            }
            Value::Object(members) => {
                let mut rest: Map<String, Value> = members.clone();
                let message = rest.remove("message").unwrap();
                let mut got = used.as_object().unwrap().clone();
                let got_message = got.remove("message").unwrap();
                assert_eq!(
                    Value::Object(got),
                    ryuzi_value(&Value::Object(rest)),
                    "{label}"
                );
                compare_text(
                    &label,
                    message.as_str().unwrap(),
                    got_message.as_str().unwrap(),
                );
            }
            other => panic!("{label}: recorded {other}"),
        }
        assert_eq!(
            names.value(&got["tool_result_meta"]),
            ryuzi_value(&want["tool_result_meta"]),
            "{label}: meta"
        );
    }
    let denials = |records: &[Value]| -> Vec<Value> {
        records
            .iter()
            .filter(|r| r["subtype"] == "permission_denied")
            .map(|r| {
                let mut r = r.as_object().unwrap().clone();
                for key in ["uuid", "session_id", "written_at"] {
                    r.remove(key);
                }
                Value::Object(r)
            })
            .collect()
    };
    let got: Vec<Value> = denials(&run.records)
        .iter()
        .map(|d| names.value(d))
        .collect();
    let want: Vec<Value> = denials(recorded).iter().map(ryuzi_value).collect();
    assert_eq!(got, want, "{name}: permission_denied records");
    let result = run.records.last().unwrap();
    let want = recorded.last().unwrap();
    assert_eq!(result["type"], "result", "{name}");
    assert_eq!(result["subtype"], want["subtype"], "{name}");
    assert_eq!(result["is_error"], want["is_error"], "{name}");
    assert_eq!(
        names.value(&result["permission_denials"]),
        ryuzi_value(&want["permission_denials"]),
        "{name}: permission_denials"
    );
}

/// The system texts of a request that start an environment update, normalized.
fn updates(body: &Value, names: &Names) -> Vec<String> {
    let mut texts = Vec::new();
    strings(&body["messages"], &mut texts);
    texts
        .into_iter()
        .filter(|text| text.starts_with("# Environment update\n - Primary working directory"))
        .map(|text| names.norm(&text))
        .collect()
}

/// The requests: their number, the announcement and offer of the two tools, the definitions a
/// search loads, and the environment update after each move of the working directory.
fn check_requests(name: &str, case: &Value, run: &Run, names: &Names) {
    let expected = &case["expected"];
    let requests = expected["requests"].as_array().unwrap();
    assert_eq!(run.bodies.len(), requests.len(), "{name}: main requests");
    let offered = |body: &Value| -> Vec<String> {
        body["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let first = &run.bodies[0];
    let mut texts = Vec::new();
    strings(&first["messages"], &mut texts);
    let deferred: Vec<&str> = requests[0]["deferredTools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap())
        .collect();
    for tool in TOOLS {
        assert!(deferred.contains(&tool));
        assert!(
            texts
                .iter()
                .any(|t| t.contains("via ToolSearch") && t.contains(&format!("\n{tool}\n"))),
            "{name}: {tool} not announced"
        );
        assert!(
            !offered(first).contains(&tool.to_owned()),
            "{name}: {tool} sent at once"
        );
    }
    let line = format!(
        "Primary working directory: {}\n",
        requests[0]["primaryWorkingDirectory"].as_str().unwrap()
    );
    assert!(
        texts.iter().any(|text| names.norm(text).contains(&line)),
        "{name}: no {line:?} in the first request"
    );
    // The search loads both: from the next request on they are ordinary definitions (ADR 0058).
    let select = &case["queueEvents"][0]["queuedToolUse"];
    let reply = answer(name, &run.records, select["id"].as_str().unwrap());
    let text = content(&reply["message"]["content"][0]);
    let functions = text
        .strip_prefix("<functions>\n")
        .unwrap()
        .strip_suffix("\n</functions>")
        .unwrap();
    let hits: Vec<Value> = functions
        .lines()
        .map(|line| {
            let json = line
                .strip_prefix("<function>")
                .unwrap()
                .strip_suffix("</function>")
                .unwrap();
            serde_json::from_str(json).unwrap()
        })
        .collect();
    assert_eq!(
        hits.iter()
            .map(|hit| hit["name"].as_str().unwrap())
            .collect::<Vec<_>>(),
        TOOLS
    );
    for body in &run.bodies[1..] {
        for (tool, hit) in TOOLS.into_iter().zip(&hits) {
            let definition = body["tools"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["name"] == tool)
                .unwrap_or_else(|| panic!("{name}: {tool} not loaded"));
            assert!(definition.get("defer_loading").is_none());
            assert_eq!(
                shape(&definition["input_schema"]),
                shape(&hit["parameters"]),
                "{name}: {tool}"
            );
        }
    }
    let recorded_updates: Vec<String> = requests
        .iter()
        .flat_map(|r| r["newMessages"].as_array().into_iter().flatten())
        .filter(|m| m["role"] == "system")
        .flat_map(|m| m["content"].as_array().unwrap().iter())
        .filter_map(|b| b["text"].as_str())
        .filter(|t| t.starts_with("# Environment update"))
        // The comparator's note about a quiet Model is no part of these tools.
        .map(|t| {
            t.split("\n\nThe user hasn't heard")
                .next()
                .unwrap()
                .to_owned()
        })
        .collect();
    let last = run.bodies.last().unwrap();
    let got = updates(last, names);
    assert_eq!(got.len(), recorded_updates.len(), "{name}: updates {got:?}");
    for (got, want) in got.iter().zip(&recorded_updates) {
        compare_text(name, want, got);
    }
}

/// The repository after the run: its worktrees, branches, status, locks and base files, and each
/// worktree's files, head and status.
fn check_repository(
    dirs: &FreshDirs,
    name: &str,
    expected: &Value,
    found: &[String],
    names: &Names,
) {
    let mut top: Vec<String> = fs::read_dir(&dirs.workspace)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    top.sort();
    let mut want: Vec<String> = expected["workspaceEntries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| ours(e.as_str().unwrap()))
        .collect();
    want.sort();
    assert_eq!(top, want, "{name}: workspace entries");
    let Some(repository) = expected.get("repository") else {
        return;
    };
    let ws = &dirs.workspace;
    let list = |args: &[&str]| names.norm(&git(dirs, ws, args));
    let want = |member: &str| ours(repository[member].as_str().unwrap());
    assert_eq!(
        list(&["worktree", "list", "--porcelain"]),
        want("worktreeListPorcelain"),
        "{name}"
    );
    assert_eq!(list(&["branch", "--list"]), want("branchList"), "{name}");
    assert_eq!(
        list(&["status", "--porcelain", "--untracked-files=all"]),
        want("statusPorcelain"),
        "{name}"
    );
    let folders: Vec<String> = found.iter().map(|f| names.norm(f)).collect();
    assert_eq!(
        folders,
        repository["worktreeFolders"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f.as_str().unwrap().to_owned())
            .collect::<Vec<_>>(),
        "{name}: folders"
    );
    let admin = ws.join(".git").join("worktrees");
    for (file, member) in [("locked", "locks"), ("RYUZI_BASE", "baseFiles")] {
        let mut got = Map::new();
        for folder in found {
            if let Ok(text) = fs::read_to_string(admin.join(folder).join(file)) {
                got.insert(names.norm(folder), Value::String(names.norm(&text)));
            }
        }
        assert_eq!(
            Value::Object(got),
            ryuzi_value(&repository[member]),
            "{name}: {member}"
        );
    }
    let added: Vec<String> = git(dirs, ws, &["config", "--local", "--list"])
        .lines()
        .filter(|line| line.starts_with("ryuzi.") || line.starts_with("extensions."))
        .map(str::to_owned)
        .collect();
    let recorded: Vec<String> = repository["repositoryConfigAdded"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| ours(line.as_str().unwrap()))
        .collect();
    assert_eq!(added, recorded, "{name}: repository configuration");
    for folder in found {
        let worktree = &repository["worktrees"][names.norm(folder)];
        let path = folders_path(dirs, folder);
        let mut entries = Vec::new();
        listing(&path, &path, &mut entries);
        let want: Vec<String> = worktree["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| ours(e.as_str().unwrap()))
            .collect();
        assert_eq!(entries, want, "{name}: entries of {folder}");
        assert_eq!(
            names.norm(git(dirs, &path, &["rev-parse", "HEAD"]).trim()),
            worktree["head"].as_str().unwrap(),
            "{name}"
        );
        assert_eq!(
            names.norm(&git(
                dirs,
                &path,
                &["status", "--porcelain", "--untracked-files=all"]
            )),
            ours(worktree["status"].as_str().unwrap()),
            "{name}: status of {folder}"
        );
    }
}

fn folders_path(dirs: &FreshDirs, folder: &str) -> std::path::PathBuf {
    dirs.workspace.join(".ryuzi").join("worktrees").join(folder)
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

/// AC1: both tools are listed, deferred, announced and loaded by `select:`, with the recorded
/// names, input keys and key types and Ryuzi's own descriptions.
#[test]
fn worktree_tools_offer() {
    replay("offer");
    let recorded = recording();
    let definitions = &recorded["cases"]["offer"]["expected"]["definitions"];
    for tool in TOOLS {
        let spec = offered_definition(tool);
        let want = &definitions[tool]["input_schema"];
        assert_eq!(shape(&spec["input_schema"]), shape(want), "{tool}");
    }
    let enter = offered_definition("EnterWorktree")["description"]
        .as_str()
        .unwrap()
        .to_owned();
    let exit = offered_definition("ExitWorktree")["description"]
        .as_str()
        .unwrap()
        .to_owned();
    // Creation and switching (EnterWorktree); keeping, removal and the risk of discarding changes
    // (ExitWorktree).
    for fact in [
        ".ryuzi/worktrees/",
        "new branch",
        "baseRef",
        "`path`",
        "ExitWorktree",
        "git worktree list",
    ] {
        assert!(enter.contains(fact), "EnterWorktree: {fact}");
    }
    for fact in [
        "\"keep\"",
        "\"remove\"",
        "discard_changes",
        "uncommitted",
        "commits",
        "EnterWorktree",
    ] {
        assert!(exit.contains(fact), "ExitWorktree: {fact}");
    }
}

/// A schema's members without their descriptions: names, types, enums and what is required.
fn shape(schema: &Value) -> Value {
    let mut schema = schema.clone();
    if let Some(properties) = schema["properties"].as_object_mut() {
        for property in properties.values_mut() {
            property.as_object_mut().unwrap().remove("description");
        }
    }
    schema
}

/// The definition a request offers for `tool` once `select:` loaded it, from a fresh run of the
/// offer case's queue.
fn offered_definition(tool: &str) -> Value {
    let recorded = recording();
    let case = &recorded["cases"]["offer"];
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    repository(&dirs, &[]);
    let file = dirs.harness().join("queue-1.sse");
    let call = &case["queueEvents"][0]["queuedToolUse"];
    fs::write(
        &file,
        tool_use_script(
            "msg_w_0",
            call["id"].as_str().unwrap(),
            "ToolSearch",
            &call["input"].to_string(),
        ),
    )
    .unwrap();
    let mock =
        MockProvider::start_with(dirs.harness(), &["--queue-events", file.to_str().unwrap()]);
    let argv = ["-p", "Use the worktree tools."];
    let output = dirs
        .command(&argv)
        .env(
            "ANTHROPIC_MODEL",
            recorded["provider"]["targetModel"].as_str().unwrap(),
        )
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("PATH", path_with_git())
        .envs(git_environment(&dirs))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let bodies: Vec<Value> = mock
        .finish()
        .into_iter()
        .filter(|r| r["path"].str() == "/v1/messages")
        .map(|r| serde_json::from_str(r["bodyUtf8"].str()).unwrap())
        .collect();
    let found = bodies[1]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == tool)
        .cloned()
        .unwrap_or_else(|| json!({}));
    found
}

/// AC2: a named worktree; a Bash call runs in it.
#[test]
fn worktree_tools_enter_named() {
    replay("enter-named");
}

/// AC2: without a name a name is generated.
#[test]
fn worktree_tools_enter_unnamed() {
    replay("enter-unnamed");
}

/// AC2: a name with a space is an input error.
#[test]
fn worktree_tools_name_with_a_space() {
    replay("name-space");
}

/// AC2: a name of 64 characters is taken.
#[test]
fn worktree_tools_name_of_64() {
    replay("name-64");
}

/// AC2: a name of 65 characters is an input error.
#[test]
fn worktree_tools_name_of_65() {
    replay("name-65");
}

/// AC2: name and path together are an input error.
#[test]
fn worktree_tools_name_and_path() {
    replay("name-and-path");
}

/// AC2: the `worktree` settings apply to a worktree EnterWorktree makes.
#[test]
fn worktree_tools_settings() {
    replay("settings");
}

/// EnterWorktree outside a git repository.
#[test]
fn worktree_tools_outside_a_repository() {
    replay("enter-nogit");
}

/// AC3: a second EnterWorktree is refused without path, and moves into another worktree with it.
#[test]
fn worktree_tools_already_and_switch() {
    replay("already-and-switch");
}

/// AC3: a path git worktree list does not show is a question print mode refuses.
#[test]
fn worktree_tools_switch_to_an_unknown_path() {
    replay("switch-unknown");
}

/// AC3 and AC4: a worktree entered with path is not removed.
#[test]
fn worktree_tools_switch_then_remove() {
    replay("switch-remove");
}

/// AC4: ExitWorktree with no worktree entered.
#[test]
fn worktree_tools_exit_without_a_worktree() {
    replay("exit-none");
}

/// AC4: keep returns and leaves the worktree and its branch.
#[test]
fn worktree_tools_exit_keep() {
    replay("exit-keep");
}

/// AC4: remove deletes a clean worktree and its branch.
#[test]
fn worktree_tools_exit_remove() {
    replay("exit-remove");
}

/// AC4: remove refuses an uncommitted file; discard_changes asks, which print mode refuses.
#[test]
fn worktree_tools_exit_remove_dirty() {
    replay("exit-remove-dirty");
}

/// AC4: where the question passes, discard_changes removes the dirty worktree.
#[test]
fn worktree_tools_exit_remove_discard() {
    replay("exit-remove-discard");
}

/// AC4: remove refuses a commit the starting commit lacks.
#[test]
fn worktree_tools_exit_remove_commit() {
    replay("exit-remove-commit");
}

/// AC2: a Session that was in a worktree is resumed there, and ExitWorktree brings it back.
#[test]
fn worktree_resume_kept() {
    resuming::replay("print-kept");
}

/// AC2: the resumed Session still owns the worktree it made.
#[test]
fn worktree_resume_kept_then_removed() {
    resuming::replay("print-kept-remove");
}

/// AC2: work in it is guarded as in the Session that made it.
#[test]
fn worktree_resume_kept_with_work_in_it() {
    resuming::replay("print-kept-dirty");
}

/// AC2: the resumed Session is in a worktree for EnterWorktree too.
#[test]
fn worktree_resume_kept_makes_no_second_one() {
    resuming::replay("print-kept-enter");
}

/// AC2: a resumed Session that stays there is resumed there again.
#[test]
fn worktree_resume_kept_twice() {
    resuming::replay("print-kept-twice");
}

/// AC2: a worktree entered with `path` is entered again and not removed.
#[test]
fn worktree_resume_entered_with_path() {
    resuming::replay("print-path");
}

/// AC2: a worktree another process holds is entered and not removed.
#[test]
fn worktree_resume_held_by_another_process() {
    resuming::replay("print-held");
}

/// AC2: a worktree without a lock is entered, and removed as the Session's own.
#[test]
fn worktree_resume_without_its_lock() {
    resuming::replay("print-unlocked");
}

/// AC2: the folder the resume is launched from does not matter.
#[test]
fn worktree_resume_from_another_folder() {
    resuming::replay("print-elsewhere");
}

/// AC2: nor does the repository it is launched from.
#[test]
fn worktree_resume_from_another_repository() {
    resuming::replay("print-other-repo");
}

/// AC2: also from the worktree itself, which ExitWorktree leaves.
#[test]
fn worktree_resume_from_the_worktree() {
    resuming::replay("print-from-tree");
}

/// AC2: a worktree of a launch with -w is entered without -w.
#[test]
fn worktree_resume_of_a_launch_with_w() {
    resuming::replay("print-w");
}

/// AC2: -w names the worktree the Session is in.
#[test]
fn worktree_resume_with_w() {
    resuming::replay("print-w-again");
}

/// `-c` takes no Session that is in a worktree.
#[test]
fn worktree_resume_not_by_continue() {
    resuming::replay("print-continue");
}

/// A fork starts where it is launched and is told so.
#[test]
fn worktree_resume_not_by_a_fork() {
    resuming::replay("print-fork");
}

/// AC3: with the worktree gone the Session goes on in the launch folder and says so once.
#[test]
fn worktree_resume_gone() {
    resuming::replay("print-gone");
}

/// AC3: the same when only the folder went.
#[test]
fn worktree_resume_folder_gone() {
    resuming::replay("print-folder-gone");
}

/// AC3: a Session that left its worktree starts where it is launched.
#[test]
fn worktree_resume_left_with_keep() {
    resuming::replay("print-left-keep");
}

/// AC3: the same when it removed the worktree.
#[test]
fn worktree_resume_left_with_remove() {
    resuming::replay("print-left-remove");
}

/// AC4: a folder that belongs to the checkout around it is not entered.
#[test]
fn worktree_resume_plain_folder_in_its_place() {
    resuming::replay("print-plain");
}

/// AC4: text output gives the refusal on stderr alone.
#[test]
fn worktree_resume_plain_folder_text() {
    resuming::replay("print-plain-text");
}

/// AC4: so does json output.
#[test]
fn worktree_resume_plain_folder_json() {
    resuming::replay("print-plain-json");
}

/// AC4: a folder behind a link is not entered.
#[test]
fn worktree_resume_link_in_its_place() {
    resuming::replay("print-link-out");
}

/// AC4: nor is the worktree itself behind one.
#[test]
fn worktree_resume_worktree_behind_a_link() {
    resuming::replay("print-link-moved");
}

/// AC4: a journal that names the checkout of the launch is refused.
#[test]
fn worktree_resume_changed_to_the_main_checkout() {
    resuming::replay("print-changed-main");
}

/// A journal that names another worktree of the repository is followed, as recorded.
#[test]
fn worktree_resume_changed_to_another_worktree() {
    resuming::replay("print-changed-far");
}

/// A journal that names a folder outside every repository is followed, as recorded.
#[test]
fn worktree_resume_changed_to_a_plain_folder() {
    resuming::replay("print-changed-plain");
}

/// So is one that names another repository's main checkout.
#[test]
fn worktree_resume_changed_to_another_repository() {
    resuming::replay("print-changed-other");
}

/// -w enters a worktree that is there.
#[test]
fn worktree_resume_w_names_a_worktree() {
    resuming::replay("print-w-exists");
}

/// -w refuses a folder that is no worktree.
#[test]
fn worktree_resume_w_names_a_plain_folder() {
    resuming::replay("print-w-exists-plain");
}

/// -w refuses a link.
#[test]
fn worktree_resume_w_names_a_link() {
    resuming::replay("print-w-exists-link");
}

/// -w enters a worktree another process holds and leaves it its lock.
#[test]
fn worktree_resume_w_names_a_held_worktree() {
    resuming::replay("print-w-exists-held");
}

/// -w takes over the lock of a process that ended.
#[test]
fn worktree_resume_w_names_a_worktree_of_an_ended_process() {
    resuming::replay("print-w-exists-dead");
}

/// ExitWorktree removes the worktree of a launch with -w.
#[test]
fn worktree_resume_w_worktree_is_removed() {
    resuming::replay("print-w-exit");
}

/// Additional ownership and working directory checks in the same disposable repositories.
/// The offer case supplies the select call and the final reply.
fn exercise(dirs: &FreshDirs, args: &[&str], calls: &[(&str, Value)]) -> Run {
    exercise_in(dirs, &dirs.workspace, args, calls)
}

/// [`exercise`] with `dir` as the Session's working directory.
fn exercise_in(dirs: &FreshDirs, dir: &Path, args: &[&str], calls: &[(&str, Value)]) -> Run {
    fs::write(state_file(dirs), trust_record(dirs)).unwrap();
    let recorded = recording();
    let mut case = recorded["cases"]["offer"].clone();
    case["argv"]
        .as_array_mut()
        .unwrap()
        .extend(args.iter().map(|arg| json!(arg)));
    let events = case["queueEvents"].as_array_mut().unwrap();
    let end = events.pop().unwrap();
    for (i, (name, input)) in calls.iter().enumerate() {
        events.push(
            json!({"queuedToolUse":{"id":format!("toolu_check_{i}"),"name":name,"input":input}}),
        );
    }
    events.push(end);
    let run = launch_in(dirs, dir, "ownership", &case, &recorded);
    assert_eq!(run.status, Some(0), "{}", run.stderr);
    run
}

fn result(run: &Run, n: usize) -> &Value {
    &answer("ownership", &run.records, &format!("toolu_check_{n}"))["message"]["content"][0]
}

#[test]
fn worktree_tools_names_cannot_address_another_folder() {
    let dirs = FreshDirs::new();
    let ws = &dirs.workspace;
    repository(&dirs, &[]);
    let names = [
        "..",
        "a/../b",
        "/root",
        r"a\b",
        "D:/folder",
        r"\\server\share",
    ];
    let calls: Vec<_> = names
        .iter()
        .map(|name| ("EnterWorktree", json!({"name":name})))
        .collect();
    let run = exercise(&dirs, &[], &calls);
    for (n, name) in names.iter().enumerate() {
        assert!(
            content(result(&run, n)).contains("Invalid worktree name"),
            "{name}"
        );
    }
    assert!(!ws.join(".ryuzi/worktrees").exists());
    assert_eq!(git(&dirs, ws, &["branch", "--list"]), "* main\n");
}

#[test]
fn worktree_tools_existing_branch_keeps_its_commit() {
    let dirs = FreshDirs::new();
    let ws = &dirs.workspace;
    repository(&dirs, &[]);
    let saved = git(
        &dirs,
        ws,
        &["commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", "saved"],
    );
    git(&dirs, ws, &["branch", "worktree-c12wt", saved.trim()]);
    let run = exercise(
        &dirs,
        &[],
        &[
            ("EnterWorktree", json!({"name":"c12wt"})),
            ("ExitWorktree", json!({"action":"remove"})),
        ],
    );
    assert_eq!(
        git(&dirs, ws, &["branch", "--list"]),
        "* main\n  worktree-c12wt\n"
    );
    assert_eq!(git(&dirs, ws, &["rev-parse", "worktree-c12wt"]), saved);
    assert_eq!(result(&run, 0)["is_error"], true);
    assert!(content(result(&run, 1)).contains("No-op:"));
}

#[test]
fn worktree_tools_does_not_claim_a_preexisting_empty_folder() {
    let dirs = FreshDirs::new();
    repository(&dirs, &[]);
    let folder = folders_path(&dirs, "c12wt");
    fs::create_dir_all(&folder).unwrap();
    let run = exercise(
        &dirs,
        &[],
        &[
            ("EnterWorktree", json!({"name":"c12wt"})),
            ("ExitWorktree", json!({"action":"remove"})),
        ],
    );
    assert!(folder.is_dir());
    assert_eq!(result(&run, 0)["is_error"], true);
    assert_eq!(fs::read_dir(folder).unwrap().count(), 0);
}

#[test]
fn worktree_tools_unowned_paths_stay_on_disk() {
    let dirs = FreshDirs::new();
    let ws = &dirs.workspace;
    prepare(&dirs, "switch-remove", &Value::Null);
    let outside = dirs.harness().join("outside");
    git(
        &dirs,
        ws,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "outside",
            &forward(&outside),
            "HEAD",
        ],
    );
    let alias = folders_path(&dirs, "alias");
    std::os::windows::fs::symlink_dir(&outside, &alias).unwrap();
    let list = || git(&dirs, ws, &["worktree", "list", "--porcelain"]);
    let before = list();
    let run = exercise(
        &dirs,
        &[],
        &[
            ("EnterWorktree", json!({"path":ws})),
            ("EnterWorktree", json!({"path":alias})),
            ("EnterWorktree", json!({"path":folders_path(&dirs,"OTHER")})),
            (
                "ExitWorktree",
                json!({"action":"remove","discard_changes":true}),
            ),
        ],
    );
    assert_eq!(list(), before);
    for i in [0, 1] {
        assert!(content(result(&run, i)).contains("Enter the worktree at"));
    }
    assert!(content(result(&run, 2)).starts_with("Entered worktree at"));
    assert!(content(result(&run, 3)).contains("not the owner"));
    for folder in [ws.clone(), outside, folders_path(&dirs, "other")] {
        let text = fs::read_to_string(folder.join("README.md")).unwrap();
        assert_eq!(text.lines().collect::<Vec<_>>(), ["probe"]);
    }
}

#[test]
fn worktree_tools_redirected_worktrees_folder_is_not_managed() {
    let dirs = FreshDirs::new();
    let ws = &dirs.workspace;
    repository(&dirs, &[]);
    let outside = dirs.harness().join("outside");
    let other = outside.join("other");
    git(
        &dirs,
        ws,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "outside",
            &forward(&other),
            "HEAD",
        ],
    );
    fs::create_dir_all(ws.join(".ryuzi")).unwrap();
    std::os::windows::fs::symlink_dir(&outside, ws.join(".ryuzi/worktrees")).unwrap();
    let run = exercise(
        &dirs,
        &[],
        &[
            ("EnterWorktree", json!({"path":folders_path(&dirs,"other")})),
            ("EnterWorktree", json!({"name":"c12wt"})),
        ],
    );
    assert!(content(result(&run, 0)).contains("Enter the worktree at"));
    assert_eq!(result(&run, 1)["is_error"], true);
    assert!(!outside.join("c12wt").exists());
    assert!(other.join("README.md").is_file());
}

#[test]
fn worktree_tools_creation_stays_under_the_repository() {
    let dirs = FreshDirs::new();
    let ws = &dirs.workspace;
    repository(&dirs, &[]);
    let outside = dirs.harness().join("outside");
    fs::create_dir_all(&outside).unwrap();
    std::os::windows::fs::symlink_dir(&outside, ws.join(".ryuzi")).unwrap();
    let run = exercise(&dirs, &[], &[("EnterWorktree", json!({"name":"c12wt"}))]);
    assert!(!outside.join("worktrees").exists());
    assert_eq!(result(&run, 0)["is_error"], true);
    assert_eq!(git(&dirs, ws, &["branch", "--list"]), "* main\n");
}

#[test]
fn worktree_tools_launch_with_w_already_entered() {
    let dirs = FreshDirs::new();
    repository(&dirs, &[]);
    let run = exercise(
        &dirs,
        &["-w", "launch"],
        &[
            ("EnterWorktree", json!({"name":"nested"})),
            ("ExitWorktree", json!({"action":"keep"})),
        ],
    );
    assert!(content(result(&run, 0)).contains("Already in a worktree session."));
    assert_eq!(
        answer("launch", &run.records, "toolu_check_1")["tool_use_result"]["restoredCwd"],
        json!(dirs.workspace)
    );
    assert!(folders_path(&dirs, "launch").join("README.md").is_file());
    assert!(!folders_path(&dirs, "launch")
        .join(".ryuzi/worktrees/nested")
        .exists());
}

#[test]
fn worktree_tools_write_follows_the_current_directory() {
    let dirs = FreshDirs::new();
    let ws = &dirs.workspace;
    repository(&dirs, &[]);
    let run = exercise(
        &dirs,
        &["--permission-mode", "acceptEdits"],
        &[
            ("EnterWorktree", json!({"name":"c12wt"})),
            (
                "Write",
                json!({"file_path":ws.join("left.txt"),"content":"outside"}),
            ),
            (
                "Write",
                json!({"file_path":"inside.txt","content":"inside"}),
            ),
            ("ExitWorktree", json!({"action":"keep"})),
            ("Write", json!({"file_path":"back.txt","content":"back"})),
        ],
    );
    assert_eq!(result(&run, 1)["is_error"], true);
    assert!(!ws.join("left.txt").exists());
    assert_eq!(
        fs::read_to_string(folders_path(&dirs, "c12wt").join("inside.txt")).unwrap(),
        "inside"
    );
    assert_eq!(fs::read_to_string(ws.join("back.txt")).unwrap(), "back");
}

/// Another owner's lock stops the removal. The call still brings the Session back, as the
/// reference's does when its removal returns false (chunk-706v46py.js, `could not remove it`),
/// and leaves the worktree and the other owner's lock as they were.
#[test]
fn worktree_tools_remove_requires_the_sessions_lock() {
    let dirs = FreshDirs::new();
    let ws = &dirs.workspace;
    repository(&dirs, &[]);
    let run = exercise(
        &dirs,
        &["--allowedTools", "Bash", "--permission-mode", "acceptEdits"],
        &[
            ("EnterWorktree", json!({"name":"c12wt"})),
            (
                "Bash",
                json!({"command":"git worktree unlock . && git worktree lock --reason other ."}),
            ),
            ("ExitWorktree", json!({"action":"remove"})),
            ("Write", json!({"file_path":"back.txt","content":"back"})),
        ],
    );
    assert_ne!(
        result(&run, 1)["is_error"],
        true,
        "{}",
        content(result(&run, 1))
    );
    assert_ne!(
        result(&run, 2)["is_error"],
        true,
        "{}",
        content(result(&run, 2))
    );
    let text = content(result(&run, 2));
    assert!(
        text.starts_with("Exited worktree but could not remove it. It is kept at \u{201c}"),
        "{text}"
    );
    assert!(
        text.contains("\u{201d}. Session is now back in \u{201c}"),
        "{text}"
    );
    assert_eq!(fs::read_to_string(ws.join("back.txt")).unwrap(), "back");
    assert!(git(&dirs, ws, &["worktree", "list", "--porcelain"]).contains("locked other"));
    assert!(folders_path(&dirs, "c12wt").join("README.md").is_file());
}

#[test]
fn worktree_tools_keep_leaves_another_owners_lock() {
    let dirs = FreshDirs::new();
    let ws = &dirs.workspace;
    repository(&dirs, &[]);
    let run = exercise(
        &dirs,
        &["--allowedTools", "Bash"],
        &[
            ("EnterWorktree", json!({"name":"c12wt"})),
            (
                "Bash",
                json!({"command":"git worktree unlock . && git worktree lock --reason other ."}),
            ),
            ("ExitWorktree", json!({"action":"keep"})),
        ],
    );
    assert_ne!(
        result(&run, 1)["is_error"],
        true,
        "{}",
        content(result(&run, 1))
    );
    assert!(git(&dirs, ws, &["worktree", "list", "--porcelain"]).contains("locked other"));
}

/// A branch renamed behind the Session's back is not the one it made: the worktree and the
/// renamed branch stay, and the Session leaves, as it does when git's removal returns false.
#[test]
fn worktree_tools_remove_checks_the_registered_branch() {
    let dirs = FreshDirs::new();
    let ws = &dirs.workspace;
    repository(&dirs, &[]);
    let run = exercise(
        &dirs,
        &["--allowedTools", "Bash"],
        &[
            ("EnterWorktree", json!({"name":"c12wt"})),
            ("Bash", json!({"command":"git branch -m renamed"})),
            ("ExitWorktree", json!({"action":"remove"})),
        ],
    );
    assert_ne!(
        result(&run, 1)["is_error"],
        true,
        "{}",
        content(result(&run, 1))
    );
    assert_ne!(
        result(&run, 2)["is_error"],
        true,
        "{}",
        content(result(&run, 2))
    );
    assert!(
        content(result(&run, 2)).starts_with("Exited worktree but could not remove it."),
        "{}",
        content(result(&run, 2))
    );
    let listed = git(&dirs, ws, &["worktree", "list", "--porcelain"]);
    assert!(listed.contains("branch refs/heads/renamed"), "{listed}");
    assert!(
        !listed.contains("locked"),
        "the Session's own lock is released: {listed}"
    );
    assert!(folders_path(&dirs, "c12wt").join("README.md").is_file());
}

/// A branch git will not delete once its worktree is gone (here its ref is locked by another
/// process) does not fail the call. The reference counts the worktree as removed whatever its
/// branch delete gives and answers with the text of a removal that went through (chunk-nxp9v23a.js,
/// `Ai`, `ht`; chunk-706v46py.js, `Exited and removed`, by static reading). The folder is gone, the
/// branch stays and the Session is back.
#[test]
fn worktree_tools_remove_ignores_a_branch_git_will_not_delete() {
    let dirs = FreshDirs::new();
    let ws = &dirs.workspace;
    repository(&dirs, &[]);
    let run = exercise(
        &dirs,
        &["--allowedTools", "Bash", "--permission-mode", "acceptEdits"],
        &[
            ("EnterWorktree", json!({"name":"c12wt"})),
            (
                "Bash",
                json!({"command":"touch \"$(git rev-parse --git-path refs/heads/worktree-c12wt.lock)\""}),
            ),
            ("ExitWorktree", json!({"action":"remove"})),
            ("Write", json!({"file_path":"back.txt","content":"back"})),
        ],
    );
    assert_ne!(
        result(&run, 1)["is_error"],
        true,
        "{}",
        content(result(&run, 1))
    );
    assert_ne!(
        result(&run, 2)["is_error"],
        true,
        "{}",
        content(result(&run, 2))
    );
    let text = content(result(&run, 2));
    assert!(
        text.starts_with("Exited and removed worktree at \u{201c}"),
        "{text}"
    );
    assert!(
        text.contains("\u{201d}. Session is now back in \u{201c}"),
        "{text}"
    );
    assert_eq!(fs::read_to_string(ws.join("back.txt")).unwrap(), "back");
    assert!(!folders_path(&dirs, "c12wt").exists());
    let branches = git(&dirs, ws, &["branch", "--list", "worktree-c12wt"]);
    assert!(branches.contains("worktree-c12wt"), "{branches}");
}

/// Git records a worktree under its real path. A working directory spelled in other letter case
/// names the same folders, so the Session still owns, keeps and removes what it made.
#[test]
fn worktree_tools_own_worktree_under_another_spelling() {
    let dirs = FreshDirs::new();
    let ws = &dirs.workspace;
    repository(&dirs, &[]);
    let folder = ws.file_name().unwrap().to_string_lossy().to_uppercase();
    let spelled = ws.parent().unwrap().join(folder);
    assert_ne!(&spelled, ws);
    let run = exercise_in(
        &dirs,
        &spelled,
        &[],
        &[
            ("EnterWorktree", json!({"name":"kept"})),
            ("ExitWorktree", json!({"action":"keep"})),
            ("EnterWorktree", json!({"name":"c12wt"})),
            ("ExitWorktree", json!({"action":"remove"})),
        ],
    );
    for n in 0..4 {
        assert_ne!(
            result(&run, n)["is_error"],
            true,
            "{}",
            content(result(&run, n))
        );
    }
    let listed = git(&dirs, ws, &["worktree", "list", "--porcelain"]);
    assert!(!listed.contains("locked"), "{listed}");
    assert!(folders_path(&dirs, "kept").join("README.md").is_file());
    assert!(!folders_path(&dirs, "c12wt").exists());
    assert_eq!(
        git(&dirs, ws, &["branch", "--list"]),
        "* main\n+ worktree-kept\n"
    );
}

/// A worktree removed behind the Session's back holds no lock to release: keep still brings the
/// Session back to where it started. A PreToolUse hook removes it with git itself, which leaves
/// the worktree before deleting it (git's launcher and Bash's would hold the folder open).
#[test]
fn worktree_tools_keep_after_the_worktree_is_gone() {
    let dirs = FreshDirs::new();
    let ws = &dirs.workspace;
    repository(&dirs, &[]);
    let program = git(&dirs, ws, &["--exec-path"]);
    let program = Path::new(program.trim()).join("git.exe");
    let folder = folders_path(&dirs, "c12wt");
    let remove = json!({"type":"command","command":program,"args":[
        "-C", ws, "worktree", "remove", "-f", "-f", folder,
    ]});
    let hooks = json!({"hooks":{"PreToolUse":[{"matcher":"ExitWorktree","hooks":[remove]}]}});
    fs::write(dirs.dir("config").join("settings.json"), hooks.to_string()).unwrap();
    let run = exercise(
        &dirs,
        &[],
        &[
            ("EnterWorktree", json!({"name":"c12wt"})),
            ("ExitWorktree", json!({"action":"keep"})),
        ],
    );
    assert!(!folder.exists());
    assert_ne!(
        result(&run, 1)["is_error"],
        true,
        "{}",
        content(result(&run, 1))
    );
    assert_eq!(
        answer("ownership", &run.records, "toolu_check_1")["tool_use_result"]["restoredCwd"],
        json!(ws)
    );
}
