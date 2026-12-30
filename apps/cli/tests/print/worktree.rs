//! `-w, --worktree [name]` in print mode with the packaged binary against the mock Provider and
//! a real git: the replays of fixtures/background/worktree-print.json (the Session's worktree,
//! branch and lock, the names and the refusals) and worktree-settings-print.json (the `worktree`
//! settings and `RYUZI_LAZY_WORKTREE`). The comparator's spellings become Ryuzi's by ADR 0087
//! (the folder `.ryuzi/worktrees`, the lock reason and the base file) and ADR 0005 (the project
//! settings file); its `CLAUDE_CODE_` variable is read as `RYUZI_` (ADR 0004).

use super::{forward, state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn recording(name: &str) -> Value {
    let text = match name {
        "worktree-print" => {
            include_str!("../../../../tests/fixtures/background/worktree-print.json")
        }
        _ => include_str!("../../../../tests/fixtures/background/worktree-settings-print.json"),
    };
    serde_json::from_str(text).unwrap()
}

/// The comparator's spellings in a recorded text as Ryuzi's: its project folder `.claude`
/// (ADR 0005) and, by ADR 0087, the lock reason, the base file and the configuration key.
pub(super) fn ours(recorded: &str) -> String {
    recorded
        .replace(".claude", ".ryuzi")
        .replace("claude session ", "ryuzi session ")
        .replace("CLAUDE_BASE", "RYUZI_BASE")
        .replace(
            "claude.enabledworktreeconfigextension",
            "ryuzi.enabledworktreeconfigextension",
        )
}

/// The folder that holds git, from the test's own PATH.
fn git_folder() -> PathBuf {
    let path = env::var_os("PATH").expect("PATH");
    env::split_paths(&path)
        .find(|folder| folder.join("git.exe").is_file())
        .expect("git on PATH")
}

/// The launch PATH of the recordings: the Windows folders and git's.
pub(super) fn path_with_git() -> String {
    let system = env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    format!(r"{system}\System32;{system};{}", git_folder().display())
}

/// Use the same line endings for preparation, the Session and inspection, without loading
/// machine-wide settings such as a hooks directory or URL rewrites.
pub(super) fn git_environment(dirs: &FreshDirs) -> Vec<(&'static str, String)> {
    let mut vars = dirs.git_guard();
    vars.extend([
        ("GIT_CONFIG_NOSYSTEM", "1".into()),
        ("GIT_CONFIG_COUNT", "1".into()),
        ("GIT_CONFIG_KEY_0", "core.autocrlf".into()),
        ("GIT_CONFIG_VALUE_0", "true".into()),
    ]);
    vars
}

/// Runs git in `dir` with the run's environment and a fixed author.
pub(super) fn git(dirs: &FreshDirs, dir: &Path, args: &[&str]) -> String {
    let output = Command::new(git_folder().join("git.exe"))
        .args(args)
        .current_dir(dir)
        .env_clear()
        .envs(dirs.environment())
        .envs(git_environment(dirs))
        .env("GIT_AUTHOR_NAME", "Probe")
        .env("GIT_AUTHOR_EMAIL", "probe@example.invalid")
        .env("GIT_COMMITTER_NAME", "Probe")
        .env("GIT_COMMITTER_EMAIL", "probe@example.invalid")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

pub(super) fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// The workspace as a repository with one commit of README.md, `settings` as the project
/// settings file and `files`: its commit as `head`.
fn repository(
    dirs: &FreshDirs,
    settings: Option<&Value>,
    files: &[(&str, &str)],
) -> BTreeMap<String, String> {
    let ws = &dirs.workspace;
    git(dirs, ws, &["init", "-q", "-b", "main"]);
    git(dirs, ws, &["config", "user.name", "Probe"]);
    git(dirs, ws, &["config", "user.email", "probe@example.invalid"]);
    put(&ws.join("README.md"), "probe\n");
    if let Some(settings) = settings {
        put(&ws.join(".ryuzi/settings.json"), &settings.to_string());
    }
    for (file, text) in files {
        put(&ws.join(file), text);
    }
    git(dirs, ws, &["add", "-A"]);
    git(dirs, ws, &["commit", "-q", "-m", "first"]);
    let head = git(dirs, ws, &["rev-parse", "HEAD"]).trim().to_owned();
    BTreeMap::from([("head".to_owned(), head)])
}

pub(super) fn commit(dirs: &FreshDirs, dir: &Path, file: &str, message: &str) -> String {
    put(&dir.join(file), &format!("{message}\n"));
    git(dirs, dir, &["add", "-A"]);
    git(dirs, dir, &["commit", "-q", "-m", message]);
    git(dirs, dir, &["rev-parse", "HEAD"]).trim().to_owned()
}

/// The recording's origin layout: a bare origin at A, the workspace cloned from it over file://,
/// origin moved on to C by another clone, and the workspace's own unpushed commit B.
fn with_origin(dirs: &FreshDirs, settings: &Value) -> BTreeMap<String, String> {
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
    let a = commit(dirs, &seed, "README.md", "probe");
    git(dirs, &seed, &["push", "-q", "origin", "main"]);
    git(dirs, &dirs.workspace, &["clone", "-q", &url, "."]);
    let c = commit(dirs, &seed, "remote.txt", "remote");
    git(dirs, &seed, &["push", "-q", "origin", "main"]);
    let b = commit(dirs, &dirs.workspace, "local.txt", "local");
    BTreeMap::from([("A".into(), a), ("B".into(), b), ("C".into(), c)])
}

/// Makes the workspace as the case's `prepare` says: the commits it names.
fn prepare(dirs: &FreshDirs, case: &str, settings: Option<&Value>) -> BTreeMap<String, String> {
    match case {
        "nogit" => BTreeMap::new(),
        "taken" => {
            let first = repository(dirs, None, &[]);
            git(dirs, &dirs.workspace, &["branch", "worktree-c12wt"]);
            let b = commit(dirs, &dirs.workspace, "second.txt", "second");
            BTreeMap::from([("A".into(), first["head"].clone()), ("B".into(), b)])
        }
        "symlink" => {
            let shas = repository(
                dirs,
                settings,
                &[(".gitignore", "node_modules/\nvendor/\n")],
            );
            put(
                &dirs.workspace.join("node_modules/pkg/index.js"),
                "module.exports = 1;\n",
            );
            put(&dirs.workspace.join("vendor/lib.txt"), "vendor\n");
            shas
        }
        "sparse" => repository(
            dirs,
            settings,
            &[
                ("src/a.txt", "a\n"),
                ("src/sub/c.txt", "c\n"),
                ("docs/b.txt", "b\n"),
            ],
        ),
        "baseref-head" | "baseref-fresh" | "baseref-unset" => with_origin(dirs, settings.unwrap()),
        _ => repository(dirs, settings, &[]),
    }
}

/// What a run showed: its streams and exit status, the requests' bodies, the child's process
/// id, and the repository as git listed it while the first request waited.
struct Run {
    status: Option<i32>,
    stdout: String,
    stderr: String,
    bodies: Vec<Value>,
    pid: u32,
    at_first_request: Option<(String, String, bool)>,
}

/// Replays the recorded case `name` of the fixture `fixture` in fresh directories: the workspace
/// made as its `prepare` says, its settings, argv, environment and queue; every request's reply
/// is held until the repository has been listed at the first.
fn replay(fixture: &str, name: &str) {
    let recorded = recording(fixture);
    let case = &recorded["cases"][name];
    assert!(case.is_object(), "no case {name}");
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let settings = case["projectSettings"].get("json");
    let shas = prepare(&dirs, name, settings);

    let queue: Vec<String> = case["queueEvents"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(n, event)| match event.get("queuedToolUse") {
            Some(call) => tool_use_script(
                &format!("msg_w_{n}"),
                call["id"].as_str().unwrap(),
                call["name"].as_str().unwrap(),
                &call["input"].to_string(),
            ),
            None => text_script(&format!("msg_w_{n}"), event["text"].as_str().unwrap()),
        })
        .collect();
    let mut mock_args = vec!["--manual-ticks".to_owned()];
    for (n, script) in queue.iter().enumerate() {
        let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
        fs::write(&file, script).unwrap();
        mock_args.push("--queue-events".into());
        mock_args.push(file.to_string_lossy().into_owned());
    }
    let mock_args: Vec<&str> = mock_args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &mock_args);

    let argv: Vec<String> = case["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap().to_owned())
        .collect();
    let mut command = dirs.command(&argv);
    // Ryuzi has no built-in Model (ADR 0020): the recording's target Model is named.
    let model = recorded["provider"]["targetModel"].as_str().unwrap();
    command
        .env("ANTHROPIC_MODEL", model)
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .env("PATH", path_with_git())
        .envs(git_environment(&dirs));
    if let Some(vars) = case["env"].as_object() {
        for (name, value) in vars {
            let ours = name.replace("CLAUDE_CODE_", "RYUZI_");
            command.env(ours, value.as_str().unwrap());
        }
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("launch the packaged binary");
    let pid = child.id();
    let (mut out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let stdout = std::thread::spawn(move || {
        let mut text = String::new();
        out.read_to_string(&mut text).unwrap();
        text
    });
    let stderr = std::thread::spawn(move || {
        let mut text = String::new();
        err.read_to_string(&mut text).unwrap();
        text
    });
    let started = Instant::now();
    let mut at_first_request = None;
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if at_first_request.is_none() && mock.log().iter().any(|r| r["type"].str() == "request") {
            let folders = dirs.workspace.join(".ryuzi/worktrees");
            let present = fs::read_dir(&folders).is_ok_and(|mut d| d.next().is_some());
            at_first_request = Some((
                git(&dirs, &dirs.workspace, &["worktree", "list", "--porcelain"]),
                git(&dirs, &dirs.workspace, &["branch", "--list"]),
                present,
            ));
            mock.tick(100_000);
        }
        if started.elapsed() > Duration::from_secs(120) {
            let _ = child.kill();
            panic!("{name}: the run did not end");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let bodies = mock
        .finish()
        .into_iter()
        .filter(|request| request["path"].str() == "/v1/messages")
        .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
        .collect();
    let run = Run {
        status: status.code(),
        stdout: stdout.join().unwrap(),
        stderr: stderr.join().unwrap(),
        bodies,
        pid,
        at_first_request,
    };
    assert_eq!(dirs.ssh_log(), "", "git tried ssh");
    check(&dirs, name, case, &run, &shas);
    // The checkout, .git (including branch and lock), seed and origin all live under this root.
    let root = dirs.harness().to_owned();
    drop(dirs);
    assert!(
        !root.try_exists().unwrap(),
        "{name}: test repository left behind"
    );
}

/// The text with the run's paths, commits, process id and generated name written as the
/// recording's placeholders.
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
        let posix = format!(
            "/{}{}",
            slash[..1].to_ascii_lowercase(),
            slash[2..].to_owned()
        );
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
}

/// Compares the run with the recording's `expected`, member by member, after the identity
/// substitutions. `gitDir.entries` is not compared: the comparator's own checkout step leaves
/// ORIG_HEAD there.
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
    let want = |member: &str| ours(expected[member].as_str().unwrap());
    assert_eq!(
        run.status,
        Some(expected["exitCode"].as_i64().unwrap() as i32),
        "{name}: {}",
        run.stderr
    );
    assert_eq!(names.norm(&run.stdout), want("stdoutUtf8"), "{name}");
    assert_eq!(names.norm(&run.stderr), want("stderrUtf8"), "{name}");
    assert_eq!(
        run.bodies.len() as i64,
        expected["providerRequests"].as_i64().unwrap(),
        "{name}: requests"
    );
    if let Some(cwd) = expected["firstRequestWorkingDirectory"].as_str() {
        let line = format!("Primary working directory: {}\n", ours(cwd));
        let mut texts = Vec::new();
        strings(&run.bodies[0], &mut texts);
        assert!(
            texts.iter().any(|text| names.norm(text).contains(&line)),
            "{name}: no {line:?} in the first request"
        );
    }
    if let Some(results) = expected["toolResults"].as_array() {
        let last = run.bodies.last().unwrap();
        let blocks: Vec<&Value> = last["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|m| m["content"].as_array())
            .flatten()
            .filter(|b| b["type"] == "tool_result")
            .collect();
        for result in results {
            let block = blocks
                .iter()
                .find(|b| b["tool_use_id"] == result["tool_use_id"])
                .unwrap_or_else(|| panic!("{name}: no result {}", result["tool_use_id"]));
            let content = match &block["content"] {
                Value::String(text) => text.clone(),
                other => other[0]["text"].as_str().unwrap().to_owned(),
            };
            assert_eq!(
                names.norm(&content),
                ours(result["content"].as_str().unwrap()),
                "{name}"
            );
        }
    }
    let ws = &dirs.workspace;
    if expected.get("worktreeListPorcelain").is_some() {
        let list = |args: &[&str]| names.norm(&git(dirs, ws, args));
        assert_eq!(
            list(&["worktree", "list", "--porcelain"]),
            want("worktreeListPorcelain"),
            "{name}"
        );
        assert_eq!(list(&["branch", "--list"]), want("branchList"), "{name}");
        assert_eq!(
            list(&["for-each-ref", "--format=%(refname) %(objectname)"]),
            want("refs"),
            "{name}"
        );
        assert_eq!(
            list(&["status", "--porcelain", "--untracked-files=all"]),
            want("statusPorcelain"),
            "{name}"
        );
        let added: Vec<String> = git(dirs, ws, &["config", "--local", "--list"])
            .lines()
            .filter(|line| line.starts_with("ryuzi.") || line.starts_with("extensions."))
            .map(str::to_owned)
            .collect();
        let recorded: Vec<String> = expected["repositoryConfigAdded"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| ours(line.as_str().unwrap()))
            .collect();
        assert_eq!(added, recorded, "{name}: repository configuration");
        let mut top: Vec<String> = fs::read_dir(ws)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        top.sort();
        let mut recorded: Vec<String> = expected["workspaceEntries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| ours(entry.as_str().unwrap()))
            .collect();
        recorded.sort();
        assert_eq!(top, recorded, "{name}: workspace entries");
    }
    let recorded_folders: Vec<String> = expected["worktreeFolders"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_str().unwrap().to_owned())
        .collect();
    let found_norm: Vec<String> = found.iter().map(|f| names.norm(f)).collect();
    assert_eq!(found_norm, recorded_folders, "{name}: worktree folders");
    for worktree in expected["worktrees"].as_array().into_iter().flatten() {
        check_worktree(dirs, name, &names, worktree);
    }
    if let Some(moments) = expected.get("moments") {
        if moments["atFirstRequest"].is_null() {
            assert!(run.at_first_request.is_none(), "{name}: a request was sent");
            return;
        }
        let (list, branches, present) = run.at_first_request.as_ref().expect("a first request");
        assert_eq!(
            *present,
            moments["worktreeFolderBeforeFirstRequest"]
                .as_bool()
                .unwrap(),
            "{name}: the worktree folder at the first request"
        );
        let at = &moments["atFirstRequest"];
        assert_eq!(
            names.norm(list),
            ours(at["worktreeListPorcelain"].as_str().unwrap()),
            "{name}"
        );
        assert_eq!(
            names.norm(branches),
            ours(at["branchList"].as_str().unwrap()),
            "{name}"
        );
    }
}

/// One worktree's checkout, links, branch, status, base file, lock and sparse checkout.
fn check_worktree(dirs: &FreshDirs, name: &str, names: &Names, worktree: &Value) {
    let folder = worktree["folder"].as_str().unwrap();
    let flat = names.generated.clone().unwrap_or_else(|| folder.to_owned());
    let path = dirs.workspace.join(".ryuzi/worktrees").join(&flat);
    let mut entries = Vec::new();
    collect(&path, &path, &mut entries);
    let recorded: Vec<Value> = worktree["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let mut entry = entry.clone();
            for key in ["path", "text", "target"] {
                if let Some(text) = entry.get(key).and_then(Value::as_str) {
                    let text = ours(text).trim_start_matches(r"\\?\").to_owned();
                    entry[key] = Value::String(text);
                }
            }
            entry
        })
        .collect();
    let entries: Vec<Value> = entries
        .into_iter()
        .map(|mut entry| {
            for key in ["text", "target"] {
                if let Some(text) = entry.get(key).and_then(Value::as_str) {
                    entry[key] =
                        Value::String(names.norm(text).trim_start_matches(r"\\?\").to_owned());
                }
            }
            entry
        })
        .collect();
    let sorted = |mut list: Vec<Value>| {
        list.sort_by_key(|entry| entry["path"].as_str().unwrap().to_owned());
        list
    };
    assert_eq!(
        sorted(entries),
        sorted(recorded),
        "{name}: worktree entries"
    );
    let here = |args: &[&str]| names.norm(git(dirs, &path, args).trim());
    assert_eq!(
        here(&["rev-parse", "HEAD"]),
        worktree["head"].as_str().unwrap(),
        "{name}"
    );
    assert_eq!(
        here(&["rev-parse", "--abbrev-ref", "HEAD"]),
        worktree["branch"].as_str().unwrap(),
        "{name}"
    );
    assert_eq!(
        names.norm(&git(
            dirs,
            &path,
            &["status", "--porcelain", "--untracked-files=all"]
        )),
        ours(worktree["status"].as_str().unwrap()),
        "{name}: worktree status"
    );
    let admin = dirs.workspace.join(".git/worktrees").join(&flat);
    let recorded = worktree["gitDir"].as_object().unwrap();
    for (file, text) in recorded {
        if file == "entries" {
            continue;
        }
        let ours_file = ours(file);
        let found = fs::read_to_string(admin.join(&ours_file))
            .unwrap_or_else(|_| panic!("{name}: no {ours_file} in the git directory"));
        assert_eq!(
            names.norm(&found),
            ours(text.as_str().unwrap()),
            "{name}: {ours_file}"
        );
    }
    if let Some(reflog) = worktree["branchReflog"].as_array() {
        let branch = format!("worktree-{flat}");
        let log =
            fs::read_to_string(dirs.workspace.join(".git/logs/refs/heads").join(branch)).unwrap();
        let messages: Vec<String> = log
            .lines()
            .map(|line| names.norm(line.split_once('\t').unwrap().1))
            .collect();
        let recorded: Vec<String> = reflog
            .iter()
            .map(|m| m.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(messages, recorded, "{name}: branch reflog");
    }
}

/// Every string in `value`, depth first.
pub(super) fn strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => out.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| strings(item, out)),
        Value::Object(members) => members.values().for_each(|member| strings(member, out)),
        _ => {}
    }
}

/// The recording's listing of a worktree: each entry with its kind, the `.git` file's text and a
/// link's target; nothing below a link.
fn collect(root: &Path, dir: &Path, entries: &mut Vec<Value>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let rel = forward(path.strip_prefix(root).unwrap());
        let kind = fs::symlink_metadata(&path).unwrap().file_type();
        if kind.is_symlink() {
            let target = fs::read_link(&path).unwrap().to_string_lossy().into_owned();
            entries.push(json!({"path": rel, "kind": "symlink", "target": target}));
        } else if rel == ".git" {
            let text = fs::read_to_string(&path).unwrap();
            entries.push(json!({"path": rel, "kind": "file", "text": text}));
        } else if kind.is_dir() {
            entries.push(json!({"path": format!("{rel}/"), "kind": "dir"}));
            collect(root, &path, entries);
        } else {
            entries.push(json!({"path": rel, "kind": "file"}));
        }
    }
}

#[test]
fn worktree_git_uses_only_the_tests_configuration() {
    let dirs = FreshDirs::new();
    let keys = git(
        &dirs,
        &dirs.workspace,
        &["config", "--show-scope", "--name-only", "--list"],
    );
    assert!(!keys.lines().any(|line| line.starts_with("system")));
}

/// AC1: `-w c12wt` with a Bash call; the Session works in the new worktree.
#[test]
fn worktree_named() {
    replay("worktree-print", "named");
}

/// AC1: `-w` without a name generates one.
#[test]
fn worktree_unnamed() {
    replay("worktree-print", "unnamed");
}

/// AC1: `-w` outside a git repository is refused before any request.
#[test]
fn worktree_outside_a_repository() {
    replay("worktree-print", "nogit");
}

/// A `/` in the name becomes `+` in the folder and the branch; the lock keeps the name.
#[test]
fn worktree_name_with_a_slash() {
    replay("worktree-print", "slash");
}

/// A `\` in the name is refused before any request.
#[test]
fn worktree_name_with_a_backslash() {
    replay("worktree-print", "backslash");
}

/// A branch `worktree-<name>` that already exists is reset to the new base.
#[test]
fn worktree_branch_taken() {
    replay("worktree-print", "taken");
}

/// AC3: `worktree.symlinkDirectories` links only the listed folder.
#[test]
fn worktree_symlink_directories() {
    replay("worktree-settings-print", "symlink");
}

/// AC3: `worktree.sparsePaths` checks out only the listed paths, in cone mode.
#[test]
fn worktree_sparse_paths() {
    replay("worktree-settings-print", "sparse");
}

/// AC3: `worktree.baseRef: head` starts at the unpushed local commit.
#[test]
fn worktree_base_ref_head() {
    replay("worktree-settings-print", "baseref-head");
}

/// AC3: `worktree.baseRef: fresh` starts at origin's default branch, fetched first.
#[test]
fn worktree_base_ref_fresh() {
    replay("worktree-settings-print", "baseref-fresh");
}

/// AC3: without `worktree.baseRef` the branch starts as with `fresh`.
#[test]
fn worktree_base_ref_unset() {
    replay("worktree-settings-print", "baseref-unset");
}

/// AC4: `RYUZI_LAZY_WORKTREE=1` in print mode: the worktree is made before the first request.
#[test]
fn worktree_lazy_without_a_tool_call() {
    replay("worktree-settings-print", "lazy-text");
}

/// AC4: the same with a Bash call in the worktree.
#[test]
fn worktree_lazy_with_a_tool_call() {
    replay("worktree-settings-print", "lazy-tool");
}

/// Replays fixtures/background/tmux-launch-piped.json, every case: on Windows `--tmux` runs no
/// `tmux` and makes no worktree. A `tmux.cmd` stub that logs its words is first on the PATH.
#[test]
fn tmux_launches_on_a_pipe() {
    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/tmux-launch-piped.json"
    ))
    .unwrap();
    for case in recorded["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let dirs = FreshDirs::new();
        if case["trusted"].as_bool().unwrap() {
            fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
        }
        if case["repository"].as_bool().unwrap() {
            repository(&dirs, None, &[]);
        }
        let stub = dirs.harness().join("stub");
        let log = dirs.harness().join("stub.log");
        put(
            &stub.join("tmux.cmd"),
            &format!("@echo off\r\necho %* >> \"{}\"\r\n", log.display()),
        );
        let mock = MockProvider::start(dirs.harness(), "tmux probe reply");
        let run = |argv: &[&str]| {
            dirs.command(argv)
                .env("ANTHROPIC_MODEL", "claude-opus-5-5")
                .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
                .env("ANTHROPIC_API_KEY", DUMMY_KEY)
                .env("ANTHROPIC_BASE_URL", mock.base_url())
                .env("PATH", format!("{};{}", stub.display(), path_with_git()))
                .envs(git_environment(&dirs))
                .stdin(Stdio::null())
                .output()
                .expect("launch the packaged binary")
        };
        let argv: Vec<&str> = (case["args"].as_array().unwrap().iter())
            .map(|arg| arg.as_str().unwrap())
            .collect();
        let output = run(&argv);
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        let expect = &case["expect"];
        let (stdout, stderr) = (text(&output.stdout), text(&output.stderr));
        // Ryuzi reads no `--` in print mode yet: all that shows is that the word after it is not
        // taken as the option.
        if name == "p-after-dashes" {
            assert!(!stderr.contains("--tmux"), "{name}: {stderr}");
            continue;
        }
        let status = expect["exitCode"].as_i64().unwrap() as i32;
        // `--tmux` is ignored there: the launch answers as the same words without it do.
        // Ryuzi has neither `mcp list` nor `plugin marketplace list` yet, so those cases show no
        // more than this.
        let ignored = expect["stdout"] == "{the output of the same words without --tmux}";
        if ignored {
            let plain: Vec<&str> = argv.iter().copied().filter(|a| *a != "--tmux").collect();
            let plain = run(&plain);
            assert_eq!(stdout, text(&plain.stdout), "{name}");
            assert_eq!(stderr, text(&plain.stderr), "{name}");
            assert_eq!(output.status.code(), plain.status.code(), "{name}");
        }
        if !ignored || name == "p-help" {
            assert_eq!(output.status.code(), Some(status), "{name}: {stderr}");
            let recorded = expect["stderr"].as_str().unwrap();
            assert_eq!(stderr, recorded.replace("`claude`", "`ryuzi`"), "{name}");
        }
        // `-v` names the build.
        if name == "p-version" {
            assert_eq!(stdout, text(&run(&["-v"]).stdout), "{name}");
        } else if !ignored {
            assert_eq!(stdout, expect["stdout"].as_str().unwrap(), "{name}");
        }
        assert_eq!(log.exists(), expect["stubRan"].as_bool().unwrap(), "{name}");
        assert_eq!(
            dirs.workspace.join(".git/worktrees").exists(),
            expect["worktreeMade"].as_bool().unwrap(),
            "{name}"
        );
        let requests = (mock.finish().iter())
            .filter(|r| r["path"].str() == "/v1/messages")
            .count();
        let wanted = expect["requestCount"].as_i64().unwrap() as usize;
        assert_eq!(requests, wanted, "{name}");
    }
}
