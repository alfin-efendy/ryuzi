//! AS4: the engine's public Action operations on a real repository, in a process with the
//! repository's private Git environment. TaskStop interrupts a workflow's run while its two
//! isolated agents work: each worktree is settled as after an agent that ended, and the
//! Session's directory never moves. Not recorded: the mock Provider's queue cannot name a
//! generated Task ID.

use super::*;
use ryuzi_engine::adapters::output::tools::Local;
use ryuzi_engine::application::tools::agent::Template;
use ryuzi_engine::application::tools::workflow::agents::{
    Attempt, End, Spawned, Spawner, Start, Waiting,
};
use ryuzi_engine::application::tools::{self, Actions, Answer, Cancel, TurnRequest};
use ryuzi_engine::domain::action::{Content, ToolUse};
use ryuzi_engine::domain::permission::{Mode, Places};
use ryuzi_engine::domain::session::Message;
use ryuzi_engine::domain::turn::{Reply, Timeline, Usage};
use std::sync::{mpsc, Arc, Mutex};

const SCRIPT: &str = "export const meta = { name: 'held', description: 'Held agents' };\n\
    await parallel([\n\
    () => agent('Read.', { isolation: 'worktree' }),\n\
    () => agent('Write.', { isolation: 'worktree' }),\n\
    ]);\n";

fn local() -> Local {
    Local::new(|name| std::env::var(name).ok(), false)
}

fn reply(call: Option<(&str, &str, Value)>) -> Reply {
    let now = Instant::now();
    let content = match &call {
        Some((id, name, input)) => Content::ToolUse(ToolUse {
            id: (*id).into(),
            name: (*name).into(),
            input: input.as_object().unwrap().clone(),
        }),
        None => Content::Text("OK".into()),
    };
    Reply {
        model: "m".into(),
        text: if call.is_none() { "OK" } else { "" }.into(),
        requests: 1,
        after: None,
        cut_call: false,
        refused: false,
        stop_reason: Some(
            if call.is_some() {
                "tool_use"
            } else {
                "end_turn"
            }
            .into(),
        ),
        usage: Usage::default(),
        timeline: Timeline {
            sent: now,
            first_event: now,
            first_text: None,
            finished: now,
        },
        content: vec![content],
    }
}

/// The Task ID the Workflow call's result names.
fn task(messages: &[Message]) -> String {
    let results = messages.iter().filter_map(|message| match message {
        Message::UserBlocks(blocks) => Some(blocks),
        _ => None,
    });
    let launched = (results.flatten())
        .find_map(|block| match block {
            Content::ToolResult(result) => result.content.split_once("background as task "),
            _ => None,
        })
        .expect("a launch result");
    launched.1.split_once('.').unwrap().0.to_owned()
}

/// What starts a run's agents so that each works, and is held, until it is stopped: the agent
/// told to write leaves a file in its worktree. Each gives its worktree on `working`.
fn held_agents(working: mpsc::Sender<std::path::PathBuf>) -> Spawner {
    let working = Mutex::new(working);
    let start: Start = Arc::new(move |attempt: Attempt| -> Waiting {
        let folder = attempt.folder.expect("an isolated agent");
        if attempt.prompt.contains("\n  Write.") {
            fs::write(folder.join("note.txt"), "NOTE\n").unwrap();
        }
        working.lock().unwrap().send(folder).unwrap();
        let cancel = attempt.cancel;
        Box::new(move || {
            while !cancel.is_cancelled() {
                std::thread::sleep(Duration::from_millis(10));
            }
            Spawned {
                id: String::new(),
                tools: Vec::new(),
                usage: Usage::default(),
                tokens: 0,
                tool_uses: 0,
                end: End::Stopped,
                denials: Vec::new(),
                retyped: None,
            }
        })
    });
    Arc::new(move |template: Template| (start.clone(), template.isolator(Arc::new(local))))
}

/// The Session's side of the run: launches the workflow, waits for its two agents to work in
/// worktrees of their own, each locked, stops the run with TaskStop and ends.
fn session(root: &Path) {
    let places = Places {
        working: vec![root.to_path_buf()],
        home: None,
    };
    let mut actions = Actions::new(Default::default(), places, local());
    tools::judged(&actions.judgement()).policy.mode = Mode::BypassPermissions;
    let (working, folders) = mpsc::channel();
    actions.start_workflow_agents_with(held_agents(working), 2);
    let mut round = 0;
    tools::run_with_hooks(
        &mut actions,
        &[Message::User("Run it.".into())],
        &mut |request| {
            let TurnRequest::Conversation(messages, ..) = request else {
                panic!("a request of the main conversation");
            };
            round += 1;
            Ok(match round {
                1 => reply(Some(("wf", "Workflow", json!({ "script": SCRIPT })))),
                2 => {
                    for _ in 0..2 {
                        let folder = folders.recv_timeout(PATIENCE).expect("a working agent");
                        let name = folder.file_name().unwrap();
                        let lock = root.join(".git/worktrees").join(name).join("locked");
                        let lock = fs::read_to_string(lock).expect("a locked worktree");
                        assert!(lock.starts_with("ryuzi agent wf_"), "{lock}");
                    }
                    let input = json!({ "task_id": task(messages) });
                    reply(Some(("stop", "TaskStop", input)))
                }
                _ => reply(None),
            })
        },
        &mut |_, _| Answer::Yes,
        &mut |_, _| {},
        &Cancel::default(),
        &mut |_, _| Ok(()),
        &mut |_, _, _| None,
        &mut 0,
    )
    .unwrap();
    assert_eq!(round, 3);
    assert_eq!(actions.places().root(), Some(root));
}

#[test]
fn task_stop_settles_the_worktrees_of_interrupted_isolated_agents() {
    const MARK: &str = "RYUZI_TEST_WORKFLOW_ISOLATION";
    if std::env::var_os(MARK).is_some() {
        // Dropping the Session's Actions waits for the stopped agents and their cleanup.
        session(&std::env::current_dir().unwrap());
        return;
    }
    let dirs = FreshDirs::new();
    repository(&dirs, &[]);
    let name = "workflow_isolation::interrupt::\
                task_stop_settles_the_worktrees_of_interrupted_isolated_agents";
    let out = dirs
        .command_of(
            std::env::current_exe().unwrap(),
            &[name, "--exact", "--nocapture"],
        )
        .env(MARK, "1")
        .env("PATH", path_with_git())
        .envs(git_environment(&dirs))
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && stdout.contains("1 passed"),
        "{out:?}"
    );
    assert_eq!(dirs.ssh_log(), "");
    let ws = &dirs.workspace;
    let folders: Vec<_> = fs::read_dir(ws.join(".ryuzi/worktrees"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(
        folders.len(),
        1,
        "the unchanged worktree is gone: {folders:?}"
    );
    let kept = folders[0].file_name().unwrap().to_string_lossy();
    assert!(folders[0].join("note.txt").exists(), "{kept}");
    let admin = ws.join(".git/worktrees").join(&*kept);
    assert!(!admin.join("locked").exists(), "{kept} is unlocked");
    let branches = git(
        &dirs,
        ws,
        &["branch", "--list", "--format=%(refname:short)"],
    );
    let branches: Vec<&str> = branches.lines().collect();
    assert_eq!(branches, ["main", &format!("worktree-{kept}")]);
    assert!(!ws.join("note.txt").exists());
}
