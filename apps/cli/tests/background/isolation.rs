//! `worktree.bgIsolation` of a background Session (ticket f12-background-and-delegated-work/23,
//! R54) at seam AS4 against tests/fixtures/background/bg-isolation-piped.json: a seeded print
//! conversation goes on with `--bg --resume` in a disposable repository, the mock's Model reads,
//! edits and writes, enters and leaves worktrees or starts a sub-agent, and the call results, the
//! job, the files, `stop`, `rm` and git's view of the repository are compared case by case.
//!
//! The recording's names are Ryuzi's (ADR 0003, ADR 0005). Refusals are Ryuzi's prose after
//! their first sentence (ADR 0025 as amended by ADR 0079), compared by these facts: the guard
//! names EnterWorktree, that a linked worktree entered by `path` is accepted and the setting
//! `"worktree": {"bgIsolation": "none"}` of `.ryuzi/settings.json` that turns it off; a
//! sub-agent's also that it can be started again with `isolation: "worktree"`. The worktree's
//! files have LF endings, since the test's git does not rewrite them.

use super::remove::{idle_session, Repo};
use super::*;

const RECORDING: &str =
    include_str!("../../../../tests/fixtures/background/bg-isolation-piped.json");
/// The seeded Session's id (`{S}`).
const SESSION: &str = "23232323-0000-4000-8000-000000000023";

/// The paths the recording's placeholders name.
struct Places {
    ws: PathBuf,
    linked: PathBuf,
    foreign: PathBuf,
}

impl Places {
    /// `recorded` with Ryuzi's names, the placeholders filled in.
    fn ours(&self, recorded: &str) -> String {
        let text = recorded.replace("claude", "ryuzi");
        let slash = |path: &Path| path.to_string_lossy().replace('\\', "/");
        text.replace("{wsFwd}", &slash(&self.ws))
            .replace("{ws}", &self.ws.to_string_lossy())
            .replace("{linkedFwd}", &slash(&self.linked))
            .replace("{linked}", &self.linked.to_string_lossy())
            .replace("{foreignFwd}", &slash(&self.foreign))
            .replace("{S}", SESSION)
            .replace("{short}", &SESSION[..8])
    }

    fn value(&self, recorded: &Value) -> Value {
        match recorded {
            Value::String(text) => Value::String(self.ours(text)),
            Value::Array(items) => items.iter().map(|item| self.value(item)).collect(),
            Value::Object(members) => Value::Object(
                (members.iter())
                    .map(|(key, value)| (self.ours(key), self.value(value)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

/// The prompt the Session is given, which only its own conversation carries.
const PROMPT: &str = "Change base.txt and add a file.";

/// Each tool result the requests carry, by its call: whether it is an error and its text.
fn results(mock: &MockProvider) -> std::collections::HashMap<String, (bool, String)> {
    let mut results = std::collections::HashMap::new();
    for request in main_requests(mock) {
        let blocks = (request["messages"].as_array().unwrap().iter())
            .filter_map(|message| message["content"].as_array())
            .flatten()
            .filter(|block| block["type"] == "tool_result");
        for block in blocks {
            let text = match &block["content"] {
                Value::String(text) => text.clone(),
                Value::Array(items) => (items.iter())
                    .map(|item| match item["text"].as_str() {
                        Some(text) => text.to_owned(),
                        None => item.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => String::new(),
            };
            let id = block["tool_use_id"].as_str().unwrap().to_owned();
            results.insert(id, (block["is_error"] == true, text));
        }
    }
    results
}

/// The first sentence of a tool's error, with its opening tag.
fn first_sentence(text: &str) -> &str {
    text.split_once(". ").map_or(text, |(first, _)| first)
}

/// The files below `root` by their relative paths, without git's and the settings, with LF
/// endings.
fn files(root: &Path) -> std::collections::BTreeMap<String, String> {
    let mut found = std::collections::BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if name == ".git" {
                continue;
            }
            if entry.file_type().unwrap().is_dir() {
                folders.push(path);
                continue;
            }
            let relative = path.strip_prefix(root).unwrap();
            let relative = relative.to_string_lossy().replace('\\', "/");
            if !relative.starts_with(".ryuzi/settings") {
                let text = fs::read_to_string(&path).unwrap();
                found.insert(relative, text.replace("\r\n", "\n"));
            }
        }
    }
    found
}

/// A listing's lines with commits and process ids as the recording writes them.
fn masked(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .map(|line| {
            let mut words: Vec<String> = line.split(' ').map(str::to_owned).collect();
            for word in &mut words {
                if word.len() == 40 && word.chars().all(|c| c.is_ascii_hexdigit()) {
                    *word = "{sha}".into();
                }
            }
            let line = words.join(" ");
            match line.split_once(" (pid ") {
                Some((before, _)) => format!("{before} (pid {{pid}})"),
                None => line,
            }
        })
        .collect()
}

/// Runs the recorded case `case` and compares it.
fn check(case: &str) {
    let recording = recorded(RECORDING);
    let expected = &recording["expected"][case];
    let git = case != "nogit";
    let repo = match git {
        true => Repo::with_base("base\n"),
        false => Repo::without_git(),
    };
    let ws = repo.probe.workspace.clone();
    let places = Places {
        ws: ws.clone(),
        linked: ws.with_file_name("linked-wt"),
        foreign: ws.with_file_name("foreign-wt"),
    };
    if !git {
        fs::write(ws.join("base.txt"), "base\n").unwrap();
    }
    let path = |path: &Path| path.to_string_lossy().into_owned();
    if ["none", "enter-clean", "enter-path"].contains(&case) {
        let theirs = ws.join(".ryuzi").join("worktrees").join("theirs");
        let foreign = path(&places.foreign);
        repo.git(&ws, &["worktree", "add", "-q", "-b", "foreign", &foreign]);
        repo.git(
            &ws,
            &["worktree", "add", "-q", "-b", "theirs", &path(&theirs)],
        );
        repo.git(&ws, &["branch", "plain"]);
    }
    let cwd = match case {
        "linked" => {
            let linked = path(&places.linked);
            repo.git(&ws, &["worktree", "add", "-q", "-b", "linked", &linked]);
            let state_file = repo.probe.profile.join(".ryuzi.json");
            let mut state: Value =
                serde_json::from_str(&fs::read_to_string(&state_file).unwrap()).unwrap();
            state["projects"][linked.replace('\\', "/")] = json!({"hasTrustDialogAccepted": true});
            fs::write(state_file, state.to_string()).unwrap();
            places.linked.clone()
        }
        _ => ws.clone(),
    };
    let settings = expected["userSettings"].to_string();
    fs::write(repo.probe.profile.join("settings.json"), settings).unwrap();
    if case == "none-project" {
        let folder = ws.join(".ryuzi");
        fs::create_dir_all(&folder).unwrap();
        let settings = json!({"worktree": {"bgIsolation": "none"}}).to_string();
        fs::write(folder.join("settings.json"), settings).unwrap();
    }

    // The mock's script: the seeding reply, then each recorded call and the closing reply.
    let scripts = repo.probe.dirs.harness().join("scripts");
    fs::create_dir(&scripts).unwrap();
    let mut script = vec![common::mock::text_script("msg_seed", "Seeded.")];
    let calls = expected["toolResults"].as_array().unwrap();
    for call in calls {
        let input = places.value(&call["input"]).to_string();
        let (id, name) = (call["id"].as_str().unwrap(), call["name"].as_str().unwrap());
        script.push(common::mock::tool_use_script(id, id, name, &input));
    }
    // A sub-agent's requests come beside its caller's, so each reply names the conversation it
    // is for: only the caller's carries the prompt. The sub-agent's end wakes its caller for one
    // more Turn, so the last reply of each waits for its file: then the listings are read after
    // that Turn, never during it.
    let ends = ["sub-agent", "caller"].map(|whose| scripts.join(format!("{whose}-ends")));
    let held = |end: &Path, reply: &str| format!("@hold {}\n\n{reply}", path(end));
    if case == "sub" {
        let [seed, agent, write] = &script[..] else {
            panic!("the recorded calls: {script:?}");
        };
        let to = |matching: &str, reply: &str| {
            format!(
                "{matching} {PROMPT}

{reply}"
            )
        };
        script = vec![
            seed.clone(),
            to("@match", agent),
            to("@match", &common::mock::text_script("msg_wait", "Waiting.")),
            to("@unless", write),
            format!(
                "@unless {PROMPT}\n{}",
                held(
                    &ends[0],
                    &common::mock::text_script("msg_sub", "Not written.")
                )
            ),
        ];
    }
    let done = common::mock::text_script("msg_done", "Done.");
    script.push(match case {
        "sub" => held(&ends[1], &done),
        _ => done,
    });
    let mut args = vec![
        "--target-model".to_owned(),
        MAIN_MODEL.to_owned(),
        "--reply".to_owned(),
        "ok".to_owned(),
    ];
    for (index, events) in script.iter().enumerate() {
        let file = scripts.join(format!("{index}.sse"));
        fs::write(&file, events).unwrap();
        args.extend(["--queue-events".to_owned(), path(&file)]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(repo.probe.dirs.harness(), &args);
    let mut owned = Owned::new(&repo.probe);
    let before = files(&ws);
    let listings = || match git {
        true => (masked(repo.worktrees()), repo.branches()),
        false => (Vec::new(), Vec::new()),
    };
    let listed_before = listings();

    let seed = ["-p", "Seed the conversation.", "--session-id", SESSION];
    let seeded = repo.run(&cwd, &seed, &mock);
    assert_eq!(seeded.status.code(), Some(0), "{}", seeded.stderr);
    let mut argv: Vec<String> = (expected["argv"].as_array().unwrap().iter())
        .map(|word| places.ours(word.as_str().unwrap()))
        .collect();
    // `--bg --resume` does not take `--permission-mode` yet (the ledger's R47); the recorded
    // `default` is what a Session starts in without it.
    if let Some(at) = argv.iter().position(|word| word == "--permission-mode") {
        assert_eq!(argv[at + 1], "default");
        argv.drain(at..at + 2);
    }
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    assert_eq!(argv.last(), Some(&PROMPT));
    let launch = repo.run(&cwd, &argv, &mock);
    owned.record();
    assert_eq!(launch.status.code(), Some(0), "{}", launch.stderr);
    let short = short_of(&launch.stdout);
    assert_eq!(short, SESSION[..8]);
    let service = service_of(&repo.probe);
    wait_for(Duration::from_secs(90), "the scripted calls", || {
        let asked = match case {
            "sub" => results(&mock).contains_key("toolu_s_write"),
            _ => main_requests(&mock).len() == script.len(),
        };
        asked.then_some(())
    });
    idle_session(&repo.probe, &short, &mut owned);
    if case == "sub" {
        fs::write(&ends[0], "").unwrap();
        wait_for(
            Duration::from_secs(90),
            "the Turn of the notification",
            || (repo.probe.session(&short)).filter(|record| record["status"] == "busy"),
        );
        fs::write(&ends[1], "").unwrap();
        idle_session(&repo.probe, &short, &mut owned);
    }

    let found = results(&mock);
    for call in calls {
        let (id, name) = (call["id"].as_str().unwrap(), call["name"].as_str().unwrap());
        let (is_error, text) = &found[id];
        assert_eq!(*is_error, call["isError"] == true, "{id}: {text}");
        let Some(recorded) = call["content"].as_str() else {
            continue;
        };
        let recorded = places.ours(recorded);
        if *is_error {
            assert_eq!(first_sentence(text), first_sentence(&recorded), "{id}");
            assert!(
                text.starts_with("<tool_use_error>") && text.ends_with("</tool_use_error>"),
                "{text}"
            );
            if recorded.contains("bgIsolation") {
                for fact in [
                    "EnterWorktree",
                    r#""worktree": {"bgIsolation": "none"}"#,
                    ".ryuzi/settings.json",
                ] {
                    assert!(text.contains(fact), "{fact}: {text}");
                }
                let way = match case {
                    "sub" => r#"`isolation: "worktree"`"#,
                    _ => "`path`",
                };
                assert!(text.contains(way), "{way}: {text}");
            }
        } else if name == "Read" {
            assert_eq!(text.replace("\r\n", "\n"), recorded, "{id}");
        } else if name == "ToolSearch" {
            for tool in ["EnterWorktree", "ExitWorktree"] {
                let offered = format!(r#""name":"{tool}""#);
                assert_eq!(text.contains(&offered), recorded.contains(tool), "{text}");
            }
        }
    }

    // The job and the listing while the Session is idle.
    let job = |repo: &Repo| {
        let job = repo.probe.job(&SESSION[..8]);
        json!({
            "state": job["state"],
            "worktreePath": job["worktreePath"],
            "worktreeBranch": job["worktreeBranch"],
        })
    };
    let listed = |recorded: &Value| {
        let run = repo.run(&cwd, &["agents", "--json", "--all"], &mock);
        let entries: Vec<Value> = serde_json::from_str(&run.stdout).unwrap();
        let entries: Vec<Value> = (entries.iter())
            .map(|entry| {
                let mut kept = serde_json::Map::new();
                for key in ["cwd", "state", "status"] {
                    if let Some(value) = entry.get(key) {
                        kept.insert(key.into(), value.clone());
                    }
                }
                Value::Object(kept)
            })
            .collect();
        assert_eq!(
            Value::Array(entries),
            places.value(recorded),
            "{}",
            run.stdout
        );
    };
    assert_eq!(job(&repo), places.value(&expected["jobIdle"]));
    listed(&expected["agentsIdle"]);

    let said = |args: &[&str], recorded: &Value| {
        let run = repo.run(&cwd, args, &mock);
        let stdout = places.ours(recorded["stdoutUtf8"].as_str().unwrap());
        assert_eq!(run.stdout, stdout, "{args:?}: {}", run.stderr);
        assert_eq!(run.stderr, "", "{args:?}");
        let code = recorded["exitCode"].as_i64().map(|code| code as i32);
        assert_eq!(run.status.code(), code, "{args:?}");
    };
    said(&["stop", &short], &expected["stop"]);
    assert_eq!(job(&repo), places.value(&expected["jobStopped"]));
    let stopped = (files(&ws), listings());
    said(&["rm", &short], &expected["rm"]);
    let removed = expected["rm"]["exitCode"] == 0;
    assert_eq!(repo.probe.exists(&format!("jobs/{short}")), !removed);
    listed(&expected["agentsRemoved"]);

    // The files and git's view of the repository after `rm`.
    let after = &expected["removed"];
    let want: std::collections::BTreeMap<String, String> = (after["files"].as_object().unwrap())
        .iter()
        .map(|(file, text)| {
            let text = text.as_str().unwrap().replace("\r\n", "\n");
            (places.ours(file), text)
        })
        .filter(|(file, _)| !file.starts_with(".ryuzi/settings"))
        .collect();
    assert_eq!(files(&ws), want);
    if git {
        let lines = |value: &Value| -> Vec<String> {
            (value.as_array().unwrap().iter())
                .map(|line| places.ours(line.as_str().unwrap()))
                .collect()
        };
        let (worktrees, branches) = listings();
        assert_eq!(worktrees, lines(&after["worktreeList"]));
        let branches: Vec<&str> = branches.iter().map(|line| line.trim()).collect();
        assert_eq!(branches, lines(&after["branchList"]));
    }
    // AC5: under `none` a Session that stays in the Workspace deletes no folder and no branch.
    if case == "none-project" {
        assert_eq!((files(&ws), listings()), stopped);
        assert_eq!(listings(), listed_before);
        assert!(before.keys().all(|file| files(&ws).contains_key(file)));
    }
    service_gone(&repo.probe, service);
    owned.end();
}

#[test]
fn unset_isolation_refuses_the_main_checkout_until_a_worktree_is_entered() {
    check("unset");
}

#[test]
fn worktree_isolation_refuses_the_main_checkout_until_a_worktree_is_entered() {
    check("worktree");
}

#[test]
fn no_isolation_edits_the_main_checkout_and_rm_keeps_foreign_worktrees() {
    check("none");
}

#[test]
fn a_projects_no_isolation_edits_the_main_checkout_and_rm_deletes_nothing() {
    check("none-project");
}

#[test]
fn rm_removes_only_the_worktree_the_session_made() {
    check("enter-clean");
}

#[test]
fn a_sub_agent_cannot_write_the_main_checkout_of_an_unisolated_session() {
    check("sub");
}

#[test]
fn a_launch_in_a_linked_worktree_is_not_guarded() {
    check("linked");
}

#[test]
fn a_launch_outside_git_is_not_guarded() {
    check("nogit");
}

#[test]
fn rm_leaves_a_worktree_the_session_entered_by_path() {
    check("enter-path");
}

#[test]
fn a_session_that_leaves_its_worktree_is_guarded_again_and_keeps_it_after_rm() {
    check("exit-keep");
}
