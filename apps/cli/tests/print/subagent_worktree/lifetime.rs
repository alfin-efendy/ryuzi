//! Drive the engine's cancellation handles and workers directly in a process with the
//! repository's private Git environment.
use super::*;
use ryuzi_engine::adapters::output::tools::Local;
use ryuzi_engine::application::chat::Request;
use ryuzi_engine::application::client::ClientCapabilities;
use ryuzi_engine::application::tools::agent::{Fork, Switches};
use ryuzi_engine::application::tools::{self, Actions, Answer, Cancel, Notification, TurnRequest};
use ryuzi_engine::domain::action::{Content, Outcome, ToolResult, ToolUse};
use ryuzi_engine::domain::context::Context;
use ryuzi_engine::domain::permission::{Mode, Places};
use ryuzi_engine::domain::session::{Entrypoint, Message};
use ryuzi_engine::domain::turn::{Reply, Timeline, TurnError};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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

/// Runs the isolated sub-agent of a call, which waits for it unless `background`, in a repository
/// whose origin takes git's request and never answers, and stops it then: it ends without the
/// answer, for which the first fetch would wait ten minutes, asks for nothing and leaves no
/// worktree and no branch.
fn stopped_at_the_fetch(test: &str, background: bool) {
    checkout(test, |root, parent| {
        std::env::set_var("GIT_ALLOW_PROTOCOL", "file:http");
        let git = |args: &[&str]| {
            let run = std::process::Command::new("git").args(args).output();
            String::from_utf8(run.unwrap().stdout).unwrap()
        };
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}/repo.git", server.local_addr().unwrap());
        git(&["remote", "add", "origin", &origin]);
        let hold = |stop: Cancel| {
            std::thread::spawn(move || {
                let _held = server.accept();
                stop.stop();
                // A sub-agent that waits fails the test and does not hang it.
                std::thread::sleep(Duration::from_secs(40));
            });
            Instant::now()
        };
        let mut calls = vec![agent("a", background)];
        let asks = |request: TurnRequest<'_>| match request {
            TurnRequest::Isolated(..) => panic!("a request of the stopped sub-agent"),
            _ => Ok(reply(std::mem::take(&mut calls))),
        };
        let waited = if background {
            parent.enable_agents(&Default::default(), Vec::new(), None);
            turn(parent, &Cancel::default(), asks).unwrap();
            let (mut worker, cancel) = parent.next_agent(local).unwrap();
            let since = hold(cancel.clone());
            let end = worker.run_agent(
                &cancel,
                &mut |_, _, _| panic!("a request of the stopped sub-agent"),
                &mut |_, _| Ok(()),
                &mut |_, _| Answer::Yes,
                &mut |_, _, _| None,
            );
            assert!(end.is_none(), "a stopped sub-agent has no notification");
            since.elapsed()
        } else {
            let cancel = Cancel::default();
            let since = hold(cancel.clone());
            let ended = turn(parent, &cancel, asks);
            assert!(ended.is_err() || ended.unwrap().stopped);
            since.elapsed()
        };
        assert!(waited < Duration::from_secs(20), "it waited {waited:?}");
        let made = fs::read_dir(root.join(".ryuzi/worktrees"));
        assert!(made.is_err() || made.unwrap().next().is_none());
        let branches = git(&["branch", "--format", "%(refname:short)"]);
        assert_eq!(branches.trim(), "main");
    });
}

#[test]
fn a_stopped_sub_agent_waits_for_no_answer_of_origin() {
    stopped_at_the_fetch("a_stopped_sub_agent_waits_for_no_answer_of_origin", true);
}

#[test]
fn a_stopped_call_waits_for_no_answer_of_origin() {
    stopped_at_the_fetch("a_stopped_call_waits_for_no_answer_of_origin", false);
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

/// The content of the first tool result of a request's last message.
fn answered(messages: &[Message]) -> &str {
    let Some(Message::UserBlocks(blocks)) = messages.last() else {
        panic!("no result: {messages:?}")
    };
    let Some(Content::ToolResult(result)) = blocks.first() else {
        panic!("no result: {blocks:?}")
    };
    &result.content
}

fn read_readme(id: &str) -> Content {
    call(id, "Read", json!({"file_path":"README.md"}))
}

/// In the shell with RYUZI_FORK_SUBAGENT false a call can wait for its isolated sub-agent
/// (agent-shell-offer-120x40.json, offer-false): that works in its own checkout too, while the
/// Session's policy holds for it as it changes, and the Session is back in its folder after.
#[test]
fn a_shells_waiting_call_runs_its_child_in_its_own_checkout() {
    checkout(
        "a_shells_waiting_call_runs_its_child_in_its_own_checkout",
        |root, parent| {
            *parent = Actions::new(Default::default(), parent.places(), local())
                .for_client(ClientCapabilities::all(), Entrypoint::Shell);
            let switches = Switches {
                fork: Fork::Off,
                ..Switches::default()
            };
            parent.enable_agents_with(&Default::default(), Vec::new(), None, switches);
            fs::write(root.join("README.md"), "parent only").unwrap();
            let live = parent.judgement();
            let mut main = vec![agent("a", false)];
            let mut folder = None;
            let mut step = 0;
            turn(parent, &Cancel::default(), |request| {
                let TurnRequest::Isolated(request, Some(child), _) = request else {
                    return Ok(reply(std::mem::take(&mut main)));
                };
                step += 1;
                let path = root
                    .join(".ryuzi/worktrees")
                    .join(format!("agent-{}", child.id));
                assert!(path.is_dir());
                Ok(reply(match step {
                    1 => {
                        tools::judged(&live).policy.mode = Mode::AcceptEdits;
                        vec![read_readme("r")]
                    }
                    2 => {
                        assert_eq!(answered(&request.messages), "1\tprobe\n2\t");
                        let made = json!({"file_path":"made.txt","content":"made"});
                        folder = Some(path);
                        vec![call("w", "Write", made)]
                    }
                    _ => vec![],
                }))
            })
            .unwrap();
            let folder = folder.expect("the child's folder");
            assert_eq!(fs::read_to_string(folder.join("made.txt")).unwrap(), "made");
            assert!(!root.join("made.txt").exists());
            let mut own = vec![read_readme("own")];
            let mut seen = String::new();
            turn(parent, &Cancel::default(), |request| {
                if let (TurnRequest::Conversation(messages, ..), true) = (request, own.is_empty()) {
                    seen = answered(messages).to_owned();
                }
                Ok(reply(std::mem::take(&mut own)))
            })
            .unwrap();
            assert_eq!(seen, "1\tparent only");
            assert_eq!(tools::judged(&live).policy.mode, Mode::AcceptEdits);
        },
    );
}

/// A background sub-agent whose own call waited for an isolated sub-agent goes on in its folder,
/// not in the checkout that is gone.
#[test]
fn a_worker_leaves_its_childs_checkout_with_it() {
    checkout(
        "a_worker_leaves_its_childs_checkout_with_it",
        |_, parent| {
            parent.enable_agents(&Default::default(), Vec::new(), None);
            let task = json!({"description":"Work","prompt":"Check","run_in_background":true});
            let mut calls = vec![call("a", "Agent", task)];
            turn(parent, &Cancel::default(), |_| {
                Ok(reply(std::mem::take(&mut calls)))
            })
            .unwrap();
            let (mut worker, cancel) = parent.next_agent(local).unwrap();
            let mut own = None;
            let mut steps = vec![vec![], vec![read_readme("r")], vec![agent("b", false)]];
            let mut seen = Vec::new();
            let end = worker
                .run_agent(
                    &cancel,
                    &mut |request, child, _| {
                        let id = &child.unwrap().id;
                        if own.get_or_insert_with(|| id.clone()) != id {
                            return Ok(reply(vec![]));
                        }
                        if steps.len() < 3 {
                            seen.push(answered(&request.messages).to_owned());
                        }
                        Ok(reply(steps.pop().unwrap()))
                    },
                    &mut |_, _| Ok(()),
                    &mut |_, _| Answer::Yes,
                    &mut |_, _, _| None,
                )
                .unwrap();
            assert_eq!(end.code, 0);
            assert_eq!(seen[1], "1\tprobe\n2\t", "{seen:?}");
        },
    );
}

/// agent-shell-offer-120x40.json, nested-worktree: a sub-agent that an isolated one starts works
/// in the same checkout, not in the conversation's, and its environment names it. A fork, which
/// carries the conversation's environment, is told of the checkout after its directive.
#[test]
fn a_sub_agent_of_an_isolated_one_works_in_its_checkout() {
    let test = "a_sub_agent_of_an_isolated_one_works_in_its_checkout";
    checkout(test, |root, parent| {
        let primary = |folder: &Path| format!(" - Primary working directory: {}", folder.display());
        let context = Context {
            environment: Some(format!("{}\n - Platform: test", primary(root))),
            ..Context::default()
        };
        fs::write(root.join("README.md"), "parent only").unwrap();
        for kind in ["general-purpose", "fork"] {
            let (mut worker, cancel) = isolated_in_the_shell(parent, &context);
            let asked: Arc<Mutex<Vec<Request>>> = Arc::default();
            // Its own sub-agent runs to its end at the call that launches it.
            worker.start_agents_with(
                |worker, asked| {
                    let asked = asked.downcast_ref::<Arc<Mutex<Vec<Request>>>>().unwrap();
                    let (nested, stop) = worker.next_agent(local).unwrap();
                    let (id, end, requests) = reads(nested, &stop);
                    asked.lock().unwrap().extend(requests);
                    worker.finish_agent(&id, end);
                },
                Box::new(asked.clone()),
            );
            let nested = json!({"description":"Nested","prompt":"Check","subagent_type":kind});
            let mut calls = vec![call("n", "Agent", nested)];
            let (mut folder, mut environment) = (PathBuf::new(), None);
            run(&mut worker, &cancel, &mut |request, id| {
                folder = worktree_of(root, id);
                environment.clone_from(&request.context.environment);
                Ok(reply(std::mem::take(&mut calls)))
            });
            let asked = asked.lock().unwrap();
            assert_eq!(answered(&asked[1].messages), "1\tprobe\n2\t", "{kind}");
            let there = primary(&folder);
            match (kind, asked[0].messages.last()) {
                ("fork", Some(Message::System(update))) => {
                    let moved = format!("{there} (was {})", root.display());
                    assert!(update.contains(&moved), "{update}");
                }
                ("fork", other) => panic!("{other:?}"),
                _ => {
                    assert!(environment.as_deref().unwrap().contains(&there));
                    assert_eq!(asked[0].context.environment, environment);
                }
            }
            assert!(!folder.exists(), "{kind}: nothing changed in it");
        }
    });
}

/// A checkout stays as long as a sub-agent its owner started works in it, here because the owner
/// failed before that one ended.
#[test]
fn a_checkout_in_use_stays() {
    type Held = Arc<Mutex<Option<(Actions<Local>, Cancel)>>>;
    checkout("a_checkout_in_use_stays", |root, parent| {
        let (mut worker, cancel) = isolated_in_the_shell(parent, &Context::default());
        let held = Held::default();
        worker.start_agents_with(
            |worker, held| {
                let held = held.downcast_ref::<Held>().unwrap();
                *held.lock().unwrap() = worker.next_agent(local);
            },
            Box::new(held.clone()),
        );
        let nested = json!({"description":"Nested","prompt":"Check"});
        let mut calls = vec![call("n", "Agent", nested)];
        let mut folder = PathBuf::new();
        let end = run(&mut worker, &cancel, &mut |_, id| {
            folder = worktree_of(root, id);
            match calls.is_empty() {
                true => Err(TurnError::Failed("no reply".into())),
                false => Ok(reply(std::mem::take(&mut calls))),
            }
        });
        let end = end.expect("its end");
        assert!(end.notice.contains(&folder.display().to_string()));
        let (nested, stop) = held.lock().unwrap().take().unwrap();
        let (_, _, requests) = reads(nested, &stop);
        assert_eq!(answered(&requests[1].messages), "1\tprobe\n2\t");
        assert!(folder.is_dir());
    });
}

/// The worktree of the sub-agent `id` of a conversation in `root`.
fn worktree_of(root: &Path, id: &str) -> PathBuf {
    let trees = root.join(".ryuzi").join("worktrees");
    trees.join(format!("agent-{id}"))
}

/// The worker of the isolated background sub-agent that a shell's conversation with `context`
/// launches in the place of `parent`, and what stops it.
fn isolated_in_the_shell(
    parent: &mut Actions<Local>,
    context: &Context,
) -> (Actions<Local>, Cancel) {
    *parent = Actions::new(Default::default(), parent.places(), local())
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    parent.enable_agents(context, Vec::new(), None);
    let mut calls = vec![agent("a", true)];
    turn(parent, &Cancel::default(), |_| {
        Ok(reply(std::mem::take(&mut calls)))
    })
    .unwrap();
    parent.next_agent(local).unwrap()
}

/// Runs the sub-agent `worker` holds to its end, with each request and its ID answered by `send`.
fn run(
    worker: &mut Actions<Local>,
    cancel: &Cancel,
    send: &mut dyn FnMut(Request, &str) -> Result<Reply, TurnError>,
) -> Option<Notification> {
    worker.run_agent(
        cancel,
        &mut |request, child, _| send(request, &child.unwrap().id),
        &mut |_, _| Ok(()),
        &mut |_, _| Answer::Yes,
        &mut |_, _, _| None,
    )
}

/// Runs the sub-agent `worker` holds, which reads README.md and ends: its ID, its end and its
/// requests.
fn reads(
    mut worker: Actions<Local>,
    cancel: &Cancel,
) -> (String, Option<Notification>, Vec<Request>) {
    let mut calls = vec![read_readme("r")];
    let (mut own, mut requests) = (String::new(), Vec::new());
    let end = run(&mut worker, cancel, &mut |request, id| {
        id.clone_into(&mut own);
        requests.push(request);
        Ok(reply(std::mem::take(&mut calls)))
    });
    (own, end, requests)
}

/// agent-shell-offer-120x40.json, resume-fork-clean and resume-plain-clean: a message resumes a
/// fork, and any sub-agent, whose worktree is gone because nothing changed in it, where the
/// conversation that launched it works, and an environment update after the message says so. A
/// fork's own conversation still names the worktree as its folder.
#[test]
fn a_resumed_sub_agent_is_told_that_its_worktree_is_gone() {
    let test = "a_resumed_sub_agent_is_told_that_its_worktree_is_gone";
    checkout(test, |root, parent| {
        let recording: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/background/agent-shell-offer-120x40.json"
        ))
        .unwrap();
        *parent = Actions::new(Default::default(), parent.places(), local())
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        parent.enable_agents(&Default::default(), Vec::new(), None);
        for (case, kind) in [
            ("resume-fork-clean", "fork"),
            ("resume-plain-clean", "general-purpose"),
        ] {
            let launches = recording["launches"].as_array().unwrap();
            let case = launches.iter().find(|launch| launch["case"] == case);
            let recorded = strings_of(&case.unwrap()["resumed"]["environmentUpdate"]);
            let task = json!({
                "description":"Side task","prompt":"Check","subagent_type":kind,"isolation":"worktree"
            });
            let (id, first) = ends(parent, call("a", "Agent", task));
            let folder = root.join(format!(".ryuzi/worktrees/agent-{id}"));
            assert!(!folder.exists(), "{kind}: it changed nothing");
            let again = json!({"to":id,"summary":"look again","message":"Look again."});
            let (resumed, told) = ends(parent, call("s", "SendMessage", again));
            assert_eq!(resumed, id);
            // Its conversation so far, its report, the message and the update.
            let added = &told[first.len()..];
            let [_, Message::User(message), Message::System(update)] = added else {
                panic!("{kind}: {added:#?}")
            };
            assert!(message.contains("Look again."), "{message}");
            let place = |line: &str| {
                let line = line.replace("{ws}", &root.display().to_string());
                line.replace(".claude", ".ryuzi").replace("{agentId}", &id)
            };
            let got: Vec<&str> = update.lines().collect();
            let want: Vec<String> = recorded.iter().map(|line| place(line)).collect();
            assert_eq!(got.len(), want.len(), "{kind}: {update}");
            for (got, want) in got.iter().zip(&want) {
                assert!(
                    got == want || want.starts_with("{guidance"),
                    "{kind}: {got}"
                );
            }
        }
    });
}

/// A sub-agent that a message resumes goes on in the worktree kept for it, however old that is: the
/// cleanup of old worktrees leaves it from then on until the run is over. Once a cleanup took it,
/// the send says that it is not there.
#[test]
fn a_resumed_sub_agent_holds_its_old_worktree() {
    use ryuzi_engine::adapters::output::git::worktree::cleanup;
    use std::time::SystemTime;
    let test = "a_resumed_sub_agent_holds_its_old_worktree";
    checkout(test, |root, parent| {
        *parent = Actions::new(Default::default(), parent.places(), local());
        parent.enable_agents(&Default::default(), Vec::new(), None);
        let cleaned = |cutoff: SystemTime| {
            let log = Mutex::new(Vec::new());
            cleanup::remove_old(root, cutoff, &|line| {
                log.lock().unwrap().push(line.to_owned())
            })
            .unwrap();
            log.into_inner().unwrap().join("\n")
        };
        let later = || SystemTime::now() + Duration::from_secs(60);
        let send = |parent: &mut Actions<Local>, mut calls: Vec<Content>| {
            let turned = turn(parent, &Cancel::default(), |_| {
                Ok(reply(std::mem::take(&mut calls)))
            });
            turned.unwrap().messages
        };
        send(parent, vec![agent("a", true)]);
        let (mut worker, cancel) = parent.next_agent(local).unwrap();
        let mut id = String::new();
        let end = run(&mut worker, &cancel, &mut |_, own| {
            own.clone_into(&mut id);
            fs::write(worktree_of(root, own).join("note.txt"), "note").unwrap();
            Ok(reply(Vec::new()))
        });
        parent.finish_agent(&id, end);
        // Somebody took the note away: nothing but its age keeps the worktree now.
        let folder = worktree_of(root, &id);
        fs::remove_file(folder.join("note.txt")).unwrap();
        let before = SystemTime::now();

        let again = json!({"to":id,"summary":"look again","message":"Look again."});
        send(parent, vec![call("s", "SendMessage", again.clone())]);
        let (mut worker, cancel) = parent.next_agent(local).expect("the resumed sub-agent");
        let end = run(&mut worker, &cancel, &mut |_, _| {
            assert!(cleaned(before).contains("it is not old"));
            assert!(cleaned(later()).contains("it is locked"));
            assert!(folder.join("README.md").is_file());
            Ok(reply(Vec::new()))
        });
        parent.finish_agent(&id, end);
        drop(worker);

        assert!(cleaned(later()).contains("Removed"));
        assert!(!folder.exists());
        let messages = send(parent, vec![call("t", "SendMessage", again)]);
        let told = result_of(&messages, "t").content;
        assert!(told.contains("no longer exists"), "{told}");
        assert!(parent.next_agent(local).is_none());
    });
}

/// A resumed sub-agent works where the conversation works by then, here in a worktree that print
/// mode's entered since, and its environment update names that folder.
#[test]
fn a_resumed_sub_agent_is_told_the_folder_the_conversation_moved_to() {
    let test = "a_resumed_sub_agent_is_told_the_folder_the_conversation_moved_to";
    checkout(test, |root, parent| {
        *parent = Actions::new(Default::default(), parent.places(), local());
        parent.enable_agents(&Default::default(), Vec::new(), None);
        let (id, _) = ends(parent, agent("a", true));
        fs::write(root.join("README.md"), "parent only").unwrap();
        let mut run = |mut calls: Vec<Content>| {
            let calls = &mut calls;
            turn(parent, &Cancel::default(), |_| {
                Ok(reply(std::mem::take(calls)))
            })
            .unwrap();
            parent.next_agent(local)
        };
        let again = json!({"to":id,"summary":"look again","message":"Look again."});
        let resumed = run(vec![
            call("e", "EnterWorktree", json!({"name":"side"})),
            call("s", "SendMessage", again),
        ]);
        let (worker, cancel) = resumed.expect("the resumed sub-agent");
        let (_, _, requests) = reads(worker, &cancel);
        assert_eq!(
            answered(&requests[1].messages),
            "1	probe
2	"
        );
        let Some(Message::System(update)) = requests[0].messages.last() else {
            panic!("{:?}", requests[0].messages)
        };
        let side = root.join(".ryuzi").join("worktrees").join("side");
        let own = worktree_of(root, &id);
        let place = format!("directory: {} (was {})\n", side.display(), own.display());
        assert!(update.contains(&place), "{update}");
        assert!(!update.contains("is not a git worktree"), "{update}");
        run(vec![call("x", "ExitWorktree", json!({"action":"keep"}))]);
    });
}

/// One that an isolated sub-agent resumes from within its call works where it did before, in the
/// conversation's folder, and not in the checkout of that one.
#[test]
fn a_sub_agent_an_isolated_one_resumes_works_where_it_did() {
    let test = "a_sub_agent_an_isolated_one_resumes_works_where_it_did";
    checkout(test, |root, parent| {
        *parent = Actions::new(Default::default(), parent.places(), local());
        parent.enable_agents(&Default::default(), Vec::new(), None);
        fs::write(root.join("README.md"), "parent only").unwrap();
        let task = json!({"description":"Side task","prompt":"Check"});
        let (id, _) = ends(parent, call("a", "Agent", task));
        let asked: Arc<Mutex<Vec<Request>>> = Arc::default();
        // It is resumed, and here runs to its end, at the send.
        parent.start_agents_with(
            |sender, asked| {
                let asked = asked.downcast_ref::<Arc<Mutex<Vec<Request>>>>().unwrap();
                let (resumed, stop) = sender.next_agent(local).unwrap();
                let (id, end, requests) = reads(resumed, &stop);
                asked.lock().unwrap().extend(requests);
                sender.finish_agent(&id, end);
            },
            Box::new(asked.clone()),
        );
        let load = call("l", "ToolSearch", json!({"query":"select:SendMessage"}));
        let again = json!({"to":id,"summary":"look again","message":"Look again."});
        let mut calls = [agent("b", false), load, call("s", "SendMessage", again)].into_iter();
        turn(parent, &Cancel::default(), |_| {
            Ok(reply(calls.next().into_iter().collect()))
        })
        .unwrap();
        assert_eq!(
            answered(&asked.lock().unwrap()[1].messages),
            "1\tparent only"
        );
    });
}

/// Runs a Turn of `parent` with the call `asks`, then the background sub-agent it launches or
/// resumes, which reports at once: that sub-agent's ID and the messages of its request.
fn ends(parent: &mut Actions<Local>, asks: Content) -> (String, Vec<Message>) {
    let mut calls = vec![asks];
    turn(parent, &Cancel::default(), |_| {
        Ok(reply(std::mem::take(&mut calls)))
    })
    .unwrap();
    let (mut worker, cancel) = parent.next_agent(local).expect("a sub-agent");
    let mut asked = None;
    let end = worker.run_agent(
        &cancel,
        &mut |request, child, _| {
            asked = Some((child.unwrap().id.clone(), request.messages));
            Ok(reply(vec![]))
        },
        &mut |_, _| Ok(()),
        &mut |_, _| Answer::Yes,
        &mut |_, _, _| None,
    );
    let (id, messages) = asked.expect("a request");
    parent.finish_agent(&id, end);
    (id, messages)
}

fn strings_of(value: &Value) -> Vec<String> {
    let texts = value.as_array().unwrap().iter();
    texts.map(|text| text.as_str().unwrap().into()).collect()
}
