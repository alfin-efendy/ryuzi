//! Which process of a background Session is held to which worktree (ticket
//! f12-background-and-delegated-work/23, R54) at seam AS4, by static reading of the reference's
//! guard (chunk-3sjxd294.js `cQ`, chunk-s61811fm.js `Ace`), not measured: a launch in any linked
//! worktree is not held, a restarted Session is held to the worktree its job names, and an agent
//! with a worktree of its own to that one.

use super::remove::{idle_session, Repo};
use super::*;
use common::mock::{text_script, tool_use_script};

/// The id of each case's Write into the shared checkout.
const WRITE: &str = "toolu_write";

/// A mock that answers the main Model's requests with `scripts`, each with its directives, and
/// every other request with `ok`.
fn scripted(repo: &Repo, scripts: &[String]) -> MockProvider {
    let folder = repo.probe.dirs.harness().join("scripts");
    fs::create_dir(&folder).unwrap();
    let mut args = ["--target-model", MAIN_MODEL, "--reply", "ok"]
        .map(str::to_owned)
        .to_vec();
    for (index, script) in scripts.iter().enumerate() {
        let file = folder.join(format!("{index}.sse"));
        fs::write(&file, script).unwrap();
        args.extend(["--queue-events".into(), file.to_string_lossy().into_owned()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    MockProvider::start_with(repo.probe.dirs.harness(), &args)
}

fn write_to(id: &str, file: &Path) -> String {
    let input = json!({"file_path": file, "content": "new\n"}).to_string();
    tool_use_script(id, id, "Write", &input)
}

/// Waits for the result of the call `id`: whether it is an error, and its text.
fn result(mock: &MockProvider, id: &str) -> (bool, String) {
    wait_for(Duration::from_secs(90), "the call's result", || {
        main_requests(mock).iter().find_map(|request| {
            (request["messages"].as_array()?.iter())
                .filter_map(|message| message["content"].as_array())
                .flatten()
                .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
                .map(|block| (block["is_error"] == true, block["content"].to_string()))
        })
    })
}

/// A repository, and a profile whose settings allow the calls and say `isolation`.
fn repository(isolation: &str) -> Repo {
    let repo = Repo::with_base("base\n");
    let settings = json!({
        "permissions": {"allow": ["Read", "Edit", "Write", "Workflow"]},
        "worktree": {"bgIsolation": isolation},
    });
    let file = repo.probe.profile.join("settings.json");
    fs::write(file, settings.to_string()).unwrap();
    repo
}

/// The short id of the Session `launch` started.
fn launched(launch: &Run, owned: &mut Owned) -> String {
    owned.record();
    assert_eq!(launch.status.code(), Some(0), "{}", launch.stderr);
    short_of(&launch.stdout)
}

fn end(repo: &Repo, short: &str, mock: &MockProvider, owned: Owned) {
    let service = service_of(&repo.probe);
    let stop = repo.client(&["stop", short], mock);
    assert_eq!(stop.status.code(), Some(0), "{}", stop.stderr);
    service_gone(&repo.probe, service);
    owned.end();
}

/// The recording's `linked` case with the worktree under the project folder: where a launch's
/// worktree lies does not matter (`cQ`: `Ioe(i)`), only that its Session did not enter it.
#[test]
fn a_launch_in_any_linked_worktree_is_not_held_to_it() {
    let repo = repository("worktree");
    let ws = repo.probe.workspace.clone();
    let theirs = ws.join(".ryuzi").join("worktrees").join("theirs");
    let tree = theirs.to_string_lossy().into_owned();
    repo.git(&ws, &["worktree", "add", "-q", "-b", "theirs", &tree]);
    let state_file = repo.probe.profile.join(".ryuzi.json");
    let mut state: Value = serde_json::from_str(&fs::read_to_string(&state_file).unwrap()).unwrap();
    state["projects"][tree.replace('\\', "/")] = json!({"hasTrustDialogAccepted": true});
    fs::write(state_file, state.to_string()).unwrap();
    let mock = scripted(
        &repo,
        &[
            write_to(WRITE, &ws.join("new.txt")),
            text_script("done", "Done."),
        ],
    );
    let mut owned = Owned::new(&repo.probe);
    let launch = repo.run(&theirs, &["--bg", "Write new.txt."], &mock);
    let short = launched(&launch, &mut owned);
    let (is_error, text) = result(&mock, WRITE);
    assert!(!is_error, "{text}");
    assert_eq!(fs::read_to_string(ws.join("new.txt")).unwrap(), "new\n");
    idle_session(&repo.probe, &short, &mut owned);
    end(&repo, &short, &mock, owned);
}

/// Ends the idle Session `short` as a crash, waits for the process that takes it up again and
/// types `prompt` into it.
fn prompt_after_a_crash(
    repo: &Repo,
    short: &str,
    prompt: &str,
    owned: &mut Owned,
) -> std::fs::File {
    let first = idle_session(&repo.probe, short, owned);
    let pid = number(&first["pid"]) as u32;
    let started = processes::started(pid).expect("the Session's process");
    assert!(processes::end_with(pid, started, 222));
    super::restart::idle_session(&repo.probe, short, &[u64::from(pid)]);
    owned.record();

    let attach = json!({"op": "attach", "short": short, "cols": 120, "rows": 40});
    let (answer, mut pipe) = repo.probe.control_open(attach);
    assert_eq!(answer["ok"], true, "{answer}");
    // Nothing reads the pipe: a pending read would hold back the writes on the same handle.
    let mut key = |typed: &str| {
        let mut frame = vec![b'i'];
        frame.extend((typed.len() as u32).to_le_bytes());
        frame.extend(typed.as_bytes());
        pipe.write_all(&frame).unwrap();
    };
    key(prompt);
    wait_for(Duration::from_secs(20), "the draft", || {
        text_of(&repo.probe.screen_output(short))
            .contains(prompt)
            .then_some(())
    });
    key("\r");
    pipe
}

/// The Session's write to `new.txt` in the shared checkout was refused, and its write to the file
/// of that name in `tree` was not.
fn held_to(repo: &Repo, tree: &Path, mock: &MockProvider) {
    let (is_error, text) = result(mock, WRITE);
    assert!(is_error, "{text}");
    assert!(
        text.contains("This session is isolated in the worktree"),
        "{text}"
    );
    assert!(!repo.probe.workspace.join("new.txt").exists());
    let (is_error, text) = result(mock, "toolu_own");
    assert!(!is_error, "{text}");
    assert!(tree.join("new.txt").is_file());
}

/// A crashed `-w` Session goes on in its worktree (ADR 0089) and is held to it, also under
/// `none`.
#[test]
fn a_restarted_session_is_held_to_the_worktree_its_job_names() {
    let repo = repository("none");
    let ws = repo.probe.workspace.clone();
    let tree = ws.join(".ryuzi").join("worktrees").join("kept");
    let mock = scripted(
        &repo,
        &[
            text_script("first", "Hello."),
            write_to(WRITE, &ws.join("new.txt")),
            write_to("toolu_own", &tree.join("new.txt")),
            text_script("done", "Done."),
        ],
    );
    let mut owned = Owned::new(&repo.probe);
    let launch = repo.client(&["--bg", "-w", "kept", "Say hello."], &mock);
    let short = launched(&launch, &mut owned);
    let pipe = prompt_after_a_crash(&repo, &short, "Write new.txt.", &mut owned);
    held_to(&repo, &tree, &mock);
    idle_session(&repo.probe, &short, &mut owned);
    drop(pipe);
    end(&repo, &short, &mock, owned);
}

/// A Session that entered a worktree somebody else made is held to it too, although its job names
/// none: the process that takes it up starts in the shared checkout and goes back by its journal
/// (R56).
#[test]
fn a_restarted_session_is_held_to_the_worktree_its_journal_names() {
    let repo = repository("worktree");
    let ws = repo.probe.workspace.clone();
    let tree = ws.join(".ryuzi").join("worktrees").join("theirs");
    let made = tree.to_string_lossy().into_owned();
    repo.git(&ws, &["worktree", "add", "-q", "-b", "theirs", &made]);
    let enter = json!({"path": made}).to_string();
    let mock = scripted(
        &repo,
        &[
            tool_use_script("enter", "toolu_enter", "EnterWorktree", &enter),
            text_script("first", "Entered."),
            write_to(WRITE, &ws.join("new.txt")),
            write_to("toolu_own", &tree.join("new.txt")),
            text_script("done", "Done."),
        ],
    );
    let mut owned = Owned::new(&repo.probe);
    let launch = repo.client(&["--bg", "Enter the worktree."], &mock);
    let short = launched(&launch, &mut owned);
    let pipe = prompt_after_a_crash(&repo, &short, "Write new.txt.", &mut owned);
    held_to(&repo, &tree, &mock);
    let state = repo
        .probe
        .profile
        .join("jobs")
        .join(&short)
        .join("state.json");
    let job: Value = serde_json::from_str(&fs::read_to_string(state).unwrap()).unwrap();
    assert_eq!(job["worktreePath"], Value::Null);
    idle_session(&repo.probe, &short, &mut owned);
    drop(pipe);
    end(&repo, &short, &mock, owned);
}

/// A workflow's agent with isolation "worktree" is held to its own worktree, so the shared
/// checkout stays closed although the Session has not moved.
#[test]
fn an_agent_with_its_own_worktree_leaves_the_shared_checkout_alone() {
    const PROMPT: &str = "Run the workflow.";
    let repo = repository("worktree");
    let ws = repo.probe.workspace.clone();
    let script = "export const meta = { name: 'one', description: 'one agent' };\n\
                  return await agent('Write the file.', { isolation: 'worktree' });";
    let run = json!({"script": script}).to_string();
    let to = |matching: &str, reply: &str| format!("{matching} {PROMPT}\n\n{reply}");
    let mock = scripted(
        &repo,
        &[
            to(
                "@match",
                &tool_use_script("run", "toolu_run", "Workflow", &run),
            ),
            to("@match", &text_script("wait", "Waiting.")),
            to("@unless", &write_to(WRITE, &ws.join("new.txt"))),
            to("@unless", &text_script("sub", "Not written.")),
            text_script("done", "Done."),
        ],
    );
    let mut owned = Owned::new(&repo.probe);
    let launch = repo.client(&["--bg", PROMPT], &mock);
    let short = launched(&launch, &mut owned);
    let (is_error, text) = result(&mock, WRITE);
    assert!(is_error, "{text}");
    assert!(
        text.contains("This agent is isolated in the worktree"),
        "{text}"
    );
    assert!(!ws.join("new.txt").exists());
    idle_session(&repo.probe, &short, &mut owned);
    end(&repo, &short, &mock, owned);
}
