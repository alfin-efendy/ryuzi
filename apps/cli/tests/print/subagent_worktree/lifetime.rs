//! Drive the engine's cancellation handles and workers directly in a process with the
//! repository's private Git environment.
use super::*;
use ryuzi_engine::adapters::output::tools::Local;
use ryuzi_engine::application::tools::{self, Actions, Answer, Cancel, TurnRequest};
use ryuzi_engine::domain::action::{Content, Outcome, ToolResult, ToolUse};
use ryuzi_engine::domain::permission::Places;
use ryuzi_engine::domain::session::Message;
use ryuzi_engine::domain::turn::{Reply, Timeline, TurnError};
use std::time::Instant;

fn local() -> Local {
    Local::new(|name| std::env::var(name).ok(), false)
}

fn checkout(test: &str, run: impl FnOnce(&Path, &mut Actions<Local>)) {
    const MARK: &str = "RYUZI_TEST_AGENT_CHECKOUT";
    if std::env::var(MARK).as_deref() == Ok(test) {
        let root = std::env::current_dir().unwrap();
        let places = Places {
            working: vec![root.clone()],
            home: None,
        };
        let mut parent = Actions::new(Default::default(), places, local());
        parent.enable_agents(&Default::default(), Vec::new(), Some(1));
        run(&root, &mut parent);
        assert_eq!(parent.places().root(), Some(root.as_path()));
        return;
    }
    let dirs = FreshDirs::new();
    repository(&dirs, &[]);
    let name = format!("subagent_worktree::lifetime::{test}");
    let out = dirs
        .command_of(
            std::env::current_exe().unwrap(),
            &[&name, "--exact", "--nocapture"],
        )
        .env(MARK, test)
        .env("PATH", path_with_git())
        .envs(git_environment(&dirs))
        .output()
        .unwrap();
    assert!(
        out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"),
        "{out:?}"
    );
    assert_eq!(dirs.ssh_log(), "");
}

fn call(id: &str, name: &str, input: Value) -> Content {
    Content::ToolUse(ToolUse {
        id: id.into(),
        name: name.into(),
        input: input.as_object().unwrap().clone(),
    })
}

fn agent(id: &str, background: bool) -> Content {
    call(
        id,
        "Agent",
        json!({"description":"Work apart","prompt":"Check","isolation":"worktree","run_in_background":background}),
    )
}

fn reply(calls: Vec<Content>) -> Reply {
    let now = Instant::now();
    let done = calls.is_empty();
    let text = if done { "OK" } else { "" }.to_owned();
    Reply {
        model: "m".into(),
        text: text.clone(),
        requests: 1,
        after: None,
        cut_call: false,
        stop_reason: Some(if done { "end_turn" } else { "tool_use" }.into()),
        refused: false,
        usage: Default::default(),
        timeline: Timeline {
            sent: now,
            first_event: now,
            first_text: None,
            finished: now,
        },
        content: if done {
            vec![Content::Text(text)]
        } else {
            calls
        },
    }
}

fn turn(
    parent: &mut Actions<Local>,
    cancel: &Cancel,
    mut send: impl FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
) -> Result<tools::Turn, TurnError> {
    tools::run_with_hooks(
        parent,
        &[Message::User("Check".into())],
        &mut send,
        &mut |_, _| Answer::Yes,
        &mut |_, _| {},
        cancel,
        &mut |_, _| Ok(()),
        &mut |_, _, _| None,
        &mut 0,
    )
}

/// A background sub-agent whose own call ran a sub-agent in a worktree goes on where it worked
/// before, once that sub-agent has ended and its worktree is gone.
#[test]
fn a_caller_goes_on_in_its_own_folder_after_an_isolated_child() {
    checkout(
        "a_caller_goes_on_in_its_own_folder_after_an_isolated_child",
        |root, parent| {
            parent.enable_agents(&Default::default(), Vec::new(), None);
            let outer = call(
                "outer",
                "Agent",
                json!({"description": "Call one", "prompt": "Call one"}),
            );
            let mut calls = vec![outer];
            turn(parent, &Cancel::default(), |_| {
                Ok(reply(std::mem::take(&mut calls)))
            })
            .unwrap();
            let (mut worker, cancel) = parent.next_agent(local).unwrap();
            let mut inner = vec![agent("inner", false)];
            let mut asked = Vec::new();
            worker.run_agent(
                &cancel,
                &mut |request, _, _| {
                    asked.push(format!("{:?}", request.context.environment));
                    Ok(reply(std::mem::take(&mut inner)))
                },
                &mut |_, _| Ok(()),
                &mut |_, _| Answer::Yes,
                &mut |_, _, _| None,
            );
            assert_eq!(asked.len(), 3);
            assert_eq!(worker.places().root(), Some(root));
        },
    );
}

#[test]
fn simultaneous_workers_keep_their_own_places_and_locks() {
    checkout(
        "simultaneous_workers_keep_their_own_places_and_locks",
        |root, parent| {
            parent.enable_agents(&Default::default(), Vec::new(), None);
            fs::write(root.join("README.md"), "parent only").unwrap();
            tools::judged(&parent.judgement()).background_agents = true;
            let mut calls = vec![agent("a", true), agent("b", true)];
            turn(parent, &Cancel::default(), |_| {
                Ok(reply(std::mem::take(&mut calls)))
            })
            .unwrap();
            let (mut first, stop) = parent.next_agent(local).unwrap();
            let (mut second, finish) = parent.next_agent(local).unwrap();
            let paths = root.join(".ryuzi/worktrees");
            let mut ids = Vec::new();
            let note = first.run_agent(
                &stop,
                &mut |_, a, _| {
                    let id = &a.unwrap().id;
                    let name = format!("agent-{id}");
                    let lock = root.join(".git/worktrees").join(&name).join("locked");
                    let one = paths.join(&name);
                    assert!(lock.exists());
                    ids.push(id.clone());
                    fs::write(one.join("pending"), "keep").unwrap();
                    let mut read = false;
                    let notification = second
                        .run_agent(
                            &finish,
                            &mut |request, b, _| {
                                let id = &b.unwrap().id;
                                let other = format!("agent-{id}");
                                assert_ne!(name, other);
                                assert!(
                                    lock.exists()
                                        && root
                                            .join(".git/worktrees")
                                            .join(other)
                                            .join("locked")
                                            .exists()
                                );
                                if !read {
                                    read = true;
                                    ids.push(id.clone());
                                    return Ok(reply(vec![call(
                                        "r",
                                        "Read",
                                        json!({"file_path":"README.md"}),
                                    )]));
                                }
                                let Some(Message::UserBlocks(blocks)) = request.messages.last()
                                else {
                                    panic!("no Read result")
                                };
                                let Some(Content::ToolResult(read)) = blocks.first() else {
                                    panic!("no Read result")
                                };
                                assert_eq!(read.content, "1\tprobe\n2\t");
                                Ok(reply(vec![]))
                            },
                            &mut |_, _| Ok(()),
                            &mut |_, _| Answer::Yes,
                            &mut |_, _, _| None,
                        )
                        .unwrap();
                    assert_eq!(notification.code, 0);
                    assert!(!paths.join(format!("agent-{}", ids[1])).exists());
                    assert!(one.is_dir() && lock.exists());
                    assert!(parent.agents.stop(id).is_some());
                    assert!(stop.stopped());
                    Err(TurnError::Interrupted)
                },
                &mut |_, _| Ok(()),
                &mut |_, _| Answer::Yes,
                &mut |_, _, _| None,
            );
            assert!(note.is_none());
            let name = format!("agent-{}", ids[0]);
            assert!(paths.join(&name).join("pending").exists());
            assert!(!root
                .join(".git/worktrees")
                .join(&name)
                .join("locked")
                .exists());
            assert_eq!(ids.len(), 2);
        },
    );
}

#[test]
fn parent_interrupt_removes_the_clean_checkout() {
    checkout(
        "parent_interrupt_removes_the_clean_checkout",
        |root, parent| {
            let cancel = Cancel::default();
            let mut seen = false;
            let result = turn(parent, &cancel, |req| {
                if let TurnRequest::Isolated(_, Some(child), _) = req {
                    assert!(root
                        .join(".ryuzi/worktrees")
                        .join(format!("agent-{}", child.id))
                        .is_dir());
                    seen = true;
                    cancel.stop();
                    return Err(TurnError::Interrupted);
                }
                Ok(reply(vec![agent("a", false)]))
            });
            assert!(
                seen && (matches!(result, Err(TurnError::Interrupted))
                    || result.is_ok_and(|turn| turn.stopped))
            );
            assert!(fs::read_dir(root.join(".ryuzi/worktrees"))
                .unwrap()
                .next()
                .is_none());
            assert!(
                !root.join(".git/worktrees").exists()
                    || fs::read_dir(root.join(".git/worktrees"))
                        .unwrap()
                        .next()
                        .is_none()
            );
        },
    );
}

/// The background command outlives its Agent reply (chunk-g998fret.js, findOccupant).
/// Keep the checkout intact, even before the command writes anything. The worker stops
/// its own job on drop as well as on the explicit stop below.
#[test]
fn a_running_command_keeps_the_checkout_intact() {
    checkout(
        "a_running_command_keeps_the_checkout_intact",
        |root, parent| {
            parent.enable_agents(&Default::default(), Vec::new(), None);
            {
                let shared = parent.judgement();
                let mut judged = tools::judged(&shared);
                judged.background_agents = true;
                judged.policy.mode = ryuzi_engine::domain::permission::Mode::BypassPermissions;
            }
            let mut calls = vec![agent("a", true)];
            turn(parent, &Cancel::default(), |_| {
                Ok(reply(std::mem::take(&mut calls)))
            })
            .unwrap();
            let (mut worker, cancel) = parent.next_agent(local).unwrap();
            let mut command = vec![call(
                "hold",
                "Bash",
                json!({
                    "command":"sleep 30", "run_in_background":true, "timeout":30000
                }),
            )];
            let mut name = String::new();
            let end = worker
                .run_agent(
                    &cancel,
                    &mut |_, agent, _| {
                        name = format!("agent-{}", agent.unwrap().id);
                        Ok(reply(std::mem::take(&mut command)))
                    },
                    &mut |_, _| Ok(()),
                    &mut |_, _| Answer::Yes,
                    &mut |_, _, _| None,
                )
                .unwrap();
            let task = worker.shells().next().expect("live command").id.clone();
            let lock = root.join(".git/worktrees").join(&name).join("locked");
            let held = lock.exists();
            assert!(worker.stop_shell(&task));
            assert!(
                held && !lock.exists(),
                "release only once the last command ends"
            );
            let path = root.join(".ryuzi/worktrees").join(&name);
            assert!(
                path.join("README.md").is_file() && path.join(".git").is_file(),
                "partial removal: {}",
                end.notice
            );
            assert!(root
                .join(".git/refs/heads")
                .join(format!("worktree-{name}"))
                .exists());
            assert!(
                end.notice.contains("<worktreePath>") && !end.notice.contains("could not remove")
            );
        },
    );
}

fn failed_child(test: &str, limit: bool) {
    checkout(test, |root, parent| {
        let mut main = vec![agent("a", false)];
        let mut name = String::new();
        turn(parent, &Cancel::default(), |req| match req {
            TurnRequest::Isolated(_, Some(child), _) => {
                name = format!("agent-{}", child.id);
                let path = root.join(".ryuzi/worktrees").join(&name);
                assert!(path.is_dir());
                if limit {
                    fs::write(path.join("pending"), "work").unwrap();
                    Ok(reply(vec![call(
                        "read",
                        "Read",
                        json!({"file_path":"pending"}),
                    )]))
                } else {
                    Err(TurnError::Failed("provider failed".into()))
                }
            }
            TurnRequest::Conversation(messages, ..) => {
                if main.is_empty() {
                    let expected = if limit {
                        "Reached max turns (1)"
                    } else {
                        "provider failed"
                    };
                    let Some(Message::UserBlocks(blocks)) = messages.last() else {
                        panic!("no Agent result")
                    };
                    let Some(Content::ToolResult(result)) = blocks.first() else {
                        panic!("no Agent result")
                    };
                    assert!(result.content.contains(expected), "{}", result.content);
                }
                Ok(reply(std::mem::take(&mut main)))
            }
            _ => unreachable!(),
        })
        .unwrap();
        assert!(!name.is_empty());
        assert!(!root
            .join(".git/worktrees")
            .join(&name)
            .join("locked")
            .exists());
        let path = root.join(".ryuzi/worktrees").join(&name);
        assert_eq!(path.is_dir(), limit);
        assert_eq!(
            root.join(".git/refs/heads")
                .join(format!("worktree-{name}"))
                .exists(),
            limit
        );
        if limit {
            assert_eq!(fs::read_to_string(path.join("pending")).unwrap(), "work");
        }
    });
}

#[test]
fn provider_error_removes_the_clean_checkout() {
    failed_child("provider_error_removes_the_clean_checkout", false);
}

#[test]
fn turn_limit_keeps_pending_work_unlocked() {
    failed_child("turn_limit_keeps_pending_work_unlocked", true);
}

/// Git refuses the removal and the call still succeeds, as the reference's does when its removal
/// returns false (chunk-706v46py.js, `could not remove it`): the Session is back in its checkout,
/// and the worktree and its branch stay with the lock released, as for `keep`.
#[test]
fn a_refused_removal_keeps_the_worktree_and_the_session_leaves_it() {
    checkout(
        "a_refused_removal_keeps_the_worktree_and_the_session_leaves_it",
        |root, parent| {
            let mut run = |tool, input| {
                let mut calls = vec![call("call", tool, input)];
                turn(parent, &Cancel::default(), |_| {
                    Ok(reply(std::mem::take(&mut calls)))
                })
                .unwrap();
            };
            run("EnterWorktree", json!({"name":"retry"}));
            let path = root.join(".ryuzi/worktrees/retry");
            let admin = root.join(".git/worktrees/retry");
            let lock = admin.join("locked");
            assert!(lock.is_file());
            // Git refuses removal of a worktree with submodules before deleting any files.
            fs::create_dir(admin.join("modules")).unwrap();
            run("ExitWorktree", json!({"action":"remove"}));
            assert_eq!(parent.places().root(), Some(root));
            assert!(path.join(".git").is_file());
            assert!(!lock.exists());
            assert!(root.join(".git/refs/heads/worktree-retry").exists());
        },
    );
}

/// What the calling Model reads of a foreground sub-agent that wrote a file in its worktree and
/// then got `end` for a reply: the call's result, and whether the result names the worktree and
/// its branch.
fn left_work(test: &str, end: fn() -> Result<Reply, TurnError>, reason: &str) {
    checkout(test, |root, parent| {
        let mut main = vec![agent("a", false)];
        let mut name = String::new();
        let turned = turn(parent, &Cancel::default(), |req| match req {
            TurnRequest::Isolated(_, Some(child), _) => {
                name = format!("agent-{}", child.id);
                let path = root.join(".ryuzi/worktrees").join(&name);
                fs::write(path.join("pending"), "work").unwrap();
                end()
            }
            TurnRequest::Conversation(..) => Ok(reply(std::mem::take(&mut main))),
            _ => unreachable!(),
        })
        .unwrap();
        let kept = root.join(".ryuzi/worktrees").join(&name).join("pending");
        assert!(kept.is_file());
        let told = result_of(&turned.messages, "a");
        assert_eq!(told.outcome, Outcome::Ran(Some(true)));
        assert!(told.content.contains(reason), "{}", told.content);
        let (_, worktree) = told.content.split_once("\nworktreePath: ").unwrap();
        let named = format!("\\.ryuzi\\worktrees\\{name}\nworktreeBranch: worktree-{name}");
        assert!(worktree.ends_with(&named), "{}", told.content);
    });
}

/// A stopped background sub-agent that wrote a file is told of with the worktree it left: by the
/// result of the TaskStop that stopped it, and by the refusal of a message to one the person
/// stopped.
#[test]
fn a_stopped_background_agent_names_the_worktree_it_left() {
    let test = "a_stopped_background_agent_names_the_worktree_it_left";
    checkout(test, |root, parent| {
        parent.enable_agents(&Default::default(), Vec::new(), None);
        for by_person in [false, true] {
            let mut calls = vec![agent("a", true)];
            turn(parent, &Cancel::default(), |_| {
                Ok(reply(std::mem::take(&mut calls)))
            })
            .unwrap();
            let (mut worker, cancel) = parent.next_agent(local).unwrap();
            let id = parent.agents.active().next().unwrap().task.id.clone();
            let name = format!("agent-{id}");
            let pending = root.join(".ryuzi/worktrees").join(&name).join("pending");
            let (tool, input) = match by_person {
                false => ("TaskStop", json!({"task_id": id})),
                true => ("SendMessage", json!({"to": id, "message": "Go on."})),
            };
            let search = json!({"query": format!("select:{tool}")});
            let mut calls = [
                vec![call("load", "ToolSearch", search)],
                vec![call("then", tool, input)],
                Vec::new(),
            ]
            .into_iter();
            let (wrote, written) = std::sync::mpsc::channel();
            let told = std::thread::scope(|scope| {
                scope.spawn(|| {
                    let note = worker.run_agent(
                        &cancel,
                        &mut |_, _, _| {
                            fs::write(&pending, "work").unwrap();
                            wrote.send(()).unwrap();
                            while !cancel.stopped() {
                                std::thread::sleep(std::time::Duration::from_millis(5));
                            }
                            Err(TurnError::Interrupted)
                        },
                        &mut |_, _| Ok(()),
                        &mut |_, _| Answer::Yes,
                        &mut |_, _, _| None,
                    );
                    assert!(note.is_none());
                });
                written.recv().unwrap();
                if by_person {
                    parent.agents.stop_by_person(&id).unwrap();
                }
                let turned = turn(parent, &Cancel::default(), |_| {
                    Ok(reply(calls.next().unwrap()))
                });
                result_of(&turned.unwrap().messages, "then").content
            });
            assert!(pending.is_file());
            let told: Value = serde_json::from_str(&told).unwrap();
            let folder = format!("\\.ryuzi\\worktrees\\{name}");
            if by_person {
                let told = told["message"].as_str().unwrap();
                let (first, worktree) = told.split_once("\nworktreePath: ").unwrap();
                assert!(first.contains("was stopped and was not resumed."), "{told}");
                let branch = format!("{folder}\nworktreeBranch: worktree-{name}");
                assert!(worktree.ends_with(&branch), "{told}");
            } else {
                assert_eq!(told["task_id"], *id);
                assert!(told["worktreePath"].as_str().unwrap().ends_with(&folder));
                assert_eq!(told["worktreeBranch"], format!("worktree-{name}"));
            }
        }
    });
}

/// So is a foreground one, by the rejected result of its call.
#[test]
fn a_stopped_foreground_agent_names_the_worktree_it_left() {
    let test = "a_stopped_foreground_agent_names_the_worktree_it_left";
    checkout(test, |root, parent| {
        let mut calls = vec![agent("a", false)];
        let mut name = String::new();
        let cancel = Cancel::default();
        let turned = turn(parent, &cancel, |req| match req {
            TurnRequest::Isolated(_, Some(child), _) => {
                name = format!("agent-{}", child.id);
                let path = root.join(".ryuzi/worktrees").join(&name);
                fs::write(path.join("pending"), "work").unwrap();
                cancel.stop();
                Ok(reply(Vec::new()))
            }
            _ => Ok(reply(std::mem::take(&mut calls))),
        })
        .unwrap();
        assert!(turned.stopped);
        let told = result_of(&turned.messages, "a");
        assert_eq!(told.outcome, Outcome::NotRun);
        let (rejected, worktree) = told.content.split_once("\nworktreePath: ").unwrap();
        assert_eq!(rejected, tools::REJECTED);
        let named = format!("\\.ryuzi\\worktrees\\{name}\nworktreeBranch: worktree-{name}");
        assert!(worktree.ends_with(&named), "{}", told.content);
    });
}

/// A foreground sub-agent stopped while its worktree is made never started: its call is rejected as
/// one stopped later is, and is no failure of making the worktree.
#[test]
fn a_foreground_agent_stopped_before_its_worktree_is_made_is_rejected() {
    let test = "a_foreground_agent_stopped_before_its_worktree_is_made_is_rejected";
    checkout(test, |root, parent| {
        let mut calls = vec![agent("a", false)];
        let cancel = Cancel::default();
        let turned = tools::run_with_hooks(
            parent,
            &[Message::User("Check".into())],
            &mut |request| match request {
                TurnRequest::Isolated(..) => panic!("the sub-agent sent a request"),
                _ => Ok(reply(std::mem::take(&mut calls))),
            },
            &mut |_, _| Answer::Yes,
            &mut |step, _| {
                if matches!(step, tools::Step::Running("a")) {
                    cancel.stop();
                }
            },
            &cancel,
            &mut |_, _| Ok(()),
            &mut |_, _, _| None,
            &mut 0,
        )
        .unwrap();
        assert!(turned.stopped);
        let told = result_of(&turned.messages, "a");
        assert_eq!(told, ToolResult::not_run("a", tools::REJECTED));
        assert_eq!(parent.agents.stats.failed, 0);
        assert!(!root.join(".ryuzi/worktrees").exists());
    });
}

/// Nor is a background one: nothing is told of it, as of one stopped later.
#[test]
fn a_background_agent_stopped_before_its_worktree_is_made_is_not_told_as_failed() {
    let test = "a_background_agent_stopped_before_its_worktree_is_made_is_not_told_as_failed";
    checkout(test, |root, parent| {
        parent.enable_agents(&Default::default(), Vec::new(), None);
        let mut calls = vec![agent("a", true)];
        turn(parent, &Cancel::default(), |_| {
            Ok(reply(std::mem::take(&mut calls)))
        })
        .unwrap();
        let (mut worker, cancel) = parent.next_agent(local).unwrap();
        cancel.stop();
        let note = worker.run_agent(
            &cancel,
            &mut |_, _, _| panic!("the sub-agent sent a request"),
            &mut |_, _| Ok(()),
            &mut |_, _| Answer::Yes,
            &mut |_, _, _| None,
        );
        assert!(note.is_none(), "{note:?}");
        assert_eq!(worker.agents.stats.failed, 0);
        assert!(!root.join(".ryuzi/worktrees").exists());
    });
}

/// A sub-agent that is stopped while its last reply comes was stopped, also when that reply was cut
/// at the output limit: it has not failed there.
#[test]
fn a_stopped_agent_whose_reply_was_cut_is_not_told_as_failed() {
    let test = "a_stopped_agent_whose_reply_was_cut_is_not_told_as_failed";
    checkout(test, |_, parent| {
        parent.enable_agents(&Default::default(), Vec::new(), None);
        let cut = || Reply {
            text: String::new(),
            content: Vec::new(),
            stop_reason: Some("max_tokens".into()),
            ..reply(Vec::new())
        };
        let cancel = Cancel::default();
        let mut calls = vec![agent("a", false)];
        let turned = turn(parent, &cancel, |request| match request {
            TurnRequest::Isolated(..) => {
                cancel.stop();
                Ok(cut())
            }
            _ => Ok(reply(std::mem::take(&mut calls))),
        })
        .unwrap();
        let told = result_of(&turned.messages, "a");
        assert_eq!(told, ToolResult::not_run("a", tools::REJECTED));

        let mut calls = vec![agent("b", true)];
        turn(parent, &Cancel::default(), |_| {
            Ok(reply(std::mem::take(&mut calls)))
        })
        .unwrap();
        let (mut worker, cancel) = parent.next_agent(local).unwrap();
        let note = worker.run_agent(
            &cancel,
            &mut |_, _, _| {
                cancel.stop();
                Ok(cut())
            },
            &mut |_, _| Ok(()),
            &mut |_, _| Answer::Yes,
            &mut |_, _, _| None,
        );
        assert!(note.is_none(), "{note:?}");
        assert_eq!(parent.agents.stats.failed + worker.agents.stats.failed, 0);
    });
}

/// The result of the call `id` in `messages`.
fn result_of(messages: &[Message], id: &str) -> ToolResult {
    let blocks = messages.iter().filter_map(|message| match message {
        Message::UserBlocks(blocks) => Some(blocks),
        _ => None,
    });
    let found = blocks.flatten().find_map(|block| match block {
        Content::ToolResult(result) if result.tool_use_id == id => Some(result.clone()),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("no result of {id}: {messages:?}"))
}

#[test]
fn a_failed_foreground_agent_names_the_worktree_it_left() {
    left_work(
        "a_failed_foreground_agent_names_the_worktree_it_left",
        || Err(TurnError::Failed("provider failed".into())),
        "The sub-agent ended without a final message: provider failed",
    );
}

#[test]
fn a_foreground_agent_cut_at_the_output_limit_names_the_worktree_it_left() {
    left_work(
        "a_foreground_agent_cut_at_the_output_limit_names_the_worktree_it_left",
        || {
            Ok(Reply {
                text: String::new(),
                content: Vec::new(),
                stop_reason: Some("max_tokens".into()),
                ..reply(Vec::new())
            })
        },
        "The last reply stopped at the output limit",
    );
}

#[test]
fn a_child_leaves_the_sessions_entered_worktree_alone() {
    checkout(
        "a_child_leaves_the_sessions_entered_worktree_alone",
        |root, parent| {
            let mut calls = vec![call("enter", "EnterWorktree", json!({"name":"parent"}))];
            turn(parent, &Cancel::default(), |_| {
                Ok(reply(std::mem::take(&mut calls)))
            })
            .unwrap();
            let entered = root.join(".ryuzi/worktrees/parent");
            assert_eq!(parent.places().root(), Some(entered.as_path()));
            let lock = root.join(".git/worktrees/parent/locked");
            let before = fs::read(&lock).unwrap();
            let mut queue = vec![agent("a", false)];
            let mut child_path = None;
            turn(parent, &Cancel::default(), |req| {
                if let TurnRequest::Isolated(_, Some(child), _) = req {
                    let path = entered
                        .join(".ryuzi/worktrees")
                        .join(format!("agent-{}", child.id));
                    assert!(path.is_dir());
                    child_path = Some(path);
                }
                Ok(reply(std::mem::take(&mut queue)))
            })
            .unwrap();
            assert!(!child_path.unwrap().exists());
            assert_eq!(parent.places().root(), Some(entered.as_path()));
            assert_eq!(fs::read(&lock).unwrap(), before);
            let mut exit = vec![call("exit", "ExitWorktree", json!({"action":"keep"}))];
            turn(parent, &Cancel::default(), |_| {
                Ok(reply(std::mem::take(&mut exit)))
            })
            .unwrap();
            assert!(entered.exists() && !lock.exists());
        },
    );
}
