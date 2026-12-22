//! A message resumes an ended sub-agent (F12 R19, ticket 57;
//! fixtures/background/agent-resume-print.json and agent-resume-120x40.json).

use super::*;
use crate::application::tools::Notification;
use crate::domain::turn::TurnError;

/// What one run of a sub-agent left: the messages of its requests and its notification.
struct Run {
    requests: Vec<Vec<Message>>,
    told: Option<Notification>,
}

/// Runs the next queued sub-agent on a worker on `other` to its end, its first reply a Bash call
/// of `command`, if any, calling `during` while each request is out.
fn run_next<'a>(
    actions: &mut Actions<&'a mut Memory>,
    other: &'a mut Memory,
    command: Option<&str>,
    mut during: impl FnMut(&mut Actions<&'a mut Memory>, usize),
) -> Run {
    let (mut worker, cancel) = actions.next_agent(|| other).expect("a queued sub-agent");
    let mut requests: Vec<Vec<Message>> = Vec::new();
    let told = worker.run_agent(
        &cancel,
        &mut |request, _, _| {
            requests.push(request.messages);
            during(actions, requests.len());
            Ok(match command.filter(|_| requests.len() == 1) {
                Some(command) => {
                    let input = json!({"command": command, "description": "Run"}).to_string();
                    let bash = call("toolu_first", "Bash", &input);
                    reply(vec![Content::ToolUse(bash)], "tool_use")
                }
                None => reply(vec![Content::Text("Report.".into())], "end_turn"),
            })
        },
        &mut |_, _| Ok(()),
        &mut |_, _| Answer::No,
        &mut |_, _, _| None,
    );
    Run { requests, told }
}

/// Runs alpha, launched by the Agent call `a`, to its end as [`run_next`] does, and takes its
/// end up: its ID and the run.
fn ended_alpha<'a>(
    actions: &mut Actions<&'a mut Memory>,
    other: &'a mut Memory,
    command: Option<&str>,
) -> (String, Run) {
    let id = launch_named(actions, "a", "alpha");
    let run = run_next(actions, other, command, |_, _| {});
    actions.finish_agent(&id, run.told.clone());
    (id, run)
}

/// Print mode's Actions, which may run any Bash command.
fn bypassing(memory: &mut Memory) -> Actions<&mut Memory> {
    let mut policy = Policy::default();
    policy.mode = Mode::BypassPermissions;
    let mut actions = Actions::new(policy, places(), memory)
        .for_client(ClientCapabilities::none(), Entrypoint::Print);
    actions.enable_agents(&Default::default(), Vec::new(), None);
    actions
}

/// The user messages of `request` that hold `marker`, a resumed run's next prompts.
fn prompted<'a>(request: &'a [Message], marker: &str) -> Vec<&'a str> {
    let user = request.iter().filter_map(|message| match message {
        Message::User(text) => Some(text.as_str()),
        _ => None,
    });
    user.filter(|text| text.contains(marker)).collect()
}

/// AC1 and AC3 (p-done): a send by name after a normal completion answers 'Resuming agent alpha'
/// with the recorded members, the records add revivedAgentId, and the sub-agent runs again on its
/// history, its prior tool call with its result and its report, then the message once as its next
/// prompt, framed. Nothing it ran before runs again, its second end notifies under the send's
/// call with its tool uses counted from the launch, and the Session counts it completed once.
#[test]
fn an_ended_sub_agent_is_resumed_with_its_history_and_the_message() {
    let (mut memory, mut other, mut again) =
        (Memory::default(), Memory::default(), Memory::default());
    let mut actions = bypassing(&mut memory);
    let (id, first) = ended_alpha(&mut actions, &mut other, Some("npm test"));
    assert_eq!(actions.notification_batch().len(), 1);
    assert!(!actions.agents.has_launches());

    let (answer, record) = send(&mut actions, "alpha", "MARKER: again.");
    let pin = json!({"id": id, "name": "alpha", "ref": reference(&id)});
    assert_eq!(
        answer.to_string(),
        json!({"success": true, "message": "Resuming agent alpha", "resumedAgentId": id,
            "pin": pin})
        .to_string()
    );
    assert_eq!(
        record.unwrap().to_string(),
        json!({"success": true, "message": "Resuming agent alpha", "resumedAgentId": id,
            "revivedAgentId": id, "pin": pin})
        .to_string()
    );
    assert_eq!(actions.listed_agents()[0].status, Status::Running);

    let second = run_next(&mut actions, &mut again, Some("never twice"), |_, _| {});
    let resumed = &second.requests[0];
    let before = first.requests.last().unwrap();
    assert_eq!(resumed[..before.len()], before[..]);
    assert_eq!(resumed.len(), before.len() + 2, "{resumed:#?}");
    assert_eq!(
        resumed[before.len()],
        Message::AssistantBlocks(vec![Content::Text("Report.".into())])
    );
    let framed = prompted(resumed, "MARKER: again.");
    assert_eq!(framed.len(), 1);
    assert_eq!(resumed.last(), Some(&Message::User(framed[0].to_owned())));
    assert!(framed[0].contains("\nMARKER: again.\n"), "{}", framed[0]);

    let told = second.told.unwrap();
    assert_eq!(told.ended.task.id, id);
    assert_eq!(told.ended.call, "s");
    assert!(
        told.notice.contains("<tool-use-id>s</tool-use-id>"),
        "{}",
        told.notice
    );
    let report = told.ended.launched.as_ref().unwrap().end.clone();
    assert_eq!(report.unwrap().unwrap().tool_uses, 2);
    actions.finish_agent(&id, Some(told));
    assert_eq!(actions.notification_batch().len(), 1);
    assert_eq!(actions.agents.stats.completed, 1);
    assert_eq!(actions.agents.stats.launched, 1);
    drop(actions);
    // The first run's command ran once; the resumed run ran the one its own reply asked for.
    assert_eq!(other.commands, ["npm test"]);
    assert_eq!(again.commands, ["never twice"]);
}

/// p-byid: a recipient named by its agent ID is named by the ID's first seven characters in the
/// message and by the whole ID in the pin.
#[test]
fn a_resume_by_agent_id_names_the_first_seven_characters() {
    let (mut memory, mut other) = (Memory::default(), Memory::default());
    let mut actions = entered(&mut memory, Entrypoint::Print);
    let (id, _) = ended_alpha(&mut actions, &mut other, None);
    let (answer, _) = send(&mut actions, &id, "MARKER.");
    assert_eq!(answer["message"], format!("Resuming agent {}", &id[..7]));
    assert_eq!(answer["resumedAgentId"], id);
    assert_eq!(answer["pin"]["name"], id);
}

/// AC2 (p-race): a message still waiting when a run ends is not lost: after that run's
/// notification, which names its Agent call, the sub-agent runs once more with the message as its
/// next prompt, and notifies again, naming no call. Nothing resumes it after that.
#[test]
fn a_message_left_when_a_run_ends_resumes_it_once_after_its_notification() {
    let (mut memory, mut other, mut again) =
        (Memory::default(), Memory::default(), Memory::default());
    let mut actions = entered(&mut memory, Entrypoint::Print);
    let id = launch_named(&mut actions, "a", "alpha");
    let mut answer = None;
    let first = run_next(&mut actions, &mut other, None, |actions, _| {
        answer = Some(send(actions, "alpha", "MARKER.").0);
    });
    let message = answer.unwrap()["message"].as_str().unwrap().to_owned();
    assert!(message.starts_with(&queued_prefix("alpha")), "{message}");
    // Facts: finishing first resumes it with the message, it notifies again, and the sender
    // waits for that notification before sending again.
    for fact in [
        "ends before that round",
        "resumed with the message",
        "another notification",
        "wait for that notification before you send it again",
    ] {
        assert!(message.contains(fact), "{fact}: {message}");
    }
    assert!(!actions.agents.has_launches());
    actions.finish_agent(&id, first.told.clone());
    assert!(actions.agents.has_launches());
    let told = actions.notification_batch();
    assert_eq!(told.len(), 1);
    assert!(told[0].notice.contains("<tool-use-id>a</tool-use-id>"));
    assert_eq!(actions.listed_agents()[0].status, Status::Running);

    let second = run_next(&mut actions, &mut again, None, |_, _| {});
    assert_eq!(prompted(&second.requests[0], "MARKER.").len(), 1);
    let ended = second.told.unwrap();
    assert!(!ended.notice.contains("<tool-use-id>"), "{}", ended.notice);
    actions.finish_agent(&id, Some(ended));
    assert!(!actions.agents.has_launches());
    assert_eq!(actions.notification_batch().len(), 1);
}

/// AC2 (p-race-two): each message left when a run ends is a run of its own, in the order sent.
#[test]
fn two_messages_left_at_the_end_resume_it_one_at_a_time() {
    let (mut memory, mut one, mut two, mut three) = (
        Memory::default(),
        Memory::default(),
        Memory::default(),
        Memory::default(),
    );
    let mut actions = entered(&mut memory, Entrypoint::Print);
    let id = launch_named(&mut actions, "a", "alpha");
    let first = run_next(&mut actions, &mut one, None, |actions, _| {
        send(actions, "alpha", "FIRST.");
        send(actions, "alpha", "SECOND.");
    });
    actions.finish_agent(&id, first.told);
    let second = run_next(&mut actions, &mut two, None, |_, _| {});
    assert_eq!(prompted(&second.requests[0], "FIRST.").len(), 1);
    assert!(prompted(&second.requests[0], "SECOND.").is_empty());
    actions.finish_agent(&id, second.told);
    let third = run_next(&mut actions, &mut three, None, |_, _| {});
    assert_eq!(prompted(&third.requests[0], "SECOND.").len(), 1);
    assert_eq!(prompted(&third.requests[0], "FIRST.").len(), 1);
    actions.finish_agent(&id, third.told);
    assert!(!actions.agents.has_launches());
}

/// AC2, the other orders: a message sent once the run has ended, before the main conversation
/// took that up, waits for the end and then resumes it.
#[test]
fn a_message_sent_before_the_end_is_taken_up_resumes_it_once() {
    let (mut memory, mut other, mut again) =
        (Memory::default(), Memory::default(), Memory::default());
    let mut actions = entered(&mut memory, Entrypoint::Print);
    let id = launch_named(&mut actions, "a", "alpha");
    let first = run_next(&mut actions, &mut other, None, |_, _| {});
    let (answer, _) = send(&mut actions, "alpha", "MARKER.");
    let message = answer["message"].as_str().unwrap();
    assert!(message.starts_with(&queued_prefix("alpha")), "{message}");
    assert!(!actions.agents.has_launches());
    actions.finish_agent(&id, first.told);
    let second = run_next(&mut actions, &mut again, None, |_, _| {});
    assert_eq!(prompted(&second.requests[0], "MARKER.").len(), 1);
}

/// AC1 (agent-resume-120x40.json, t-userstop): a sub-agent the person stopped is not resumed, by
/// name or by agent ID: the recorded first sentence with the recipient as it was named, then
/// Ryuzi's words (facts: treat its work as cancelled, start a new agent only if the user asks).
/// The same holds while it still winds down.
#[test]
fn a_sub_agent_the_person_stopped_is_not_resumed() {
    for wound_down in [false, true] {
        let (mut memory, mut other) = (Memory::default(), Memory::default());
        let mut actions = entered(&mut memory, Entrypoint::Shell);
        let id = launch_named(&mut actions, "a", "alpha");
        let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
        actions.agents.listed[0].inbox.stop_by_person();
        if wound_down {
            actions.agents.stop(&id).unwrap();
            run_rounds(&mut worker, &cancel, 0, |_| {});
        }
        for to in ["alpha", id.as_str()] {
            let (answer, record) = send(&mut actions, to, "MARKER.");
            let message = answer["message"].as_str().unwrap();
            let first = format!("Agent \"{to}\" was stopped and was not resumed.");
            assert!(message.starts_with(&first), "{message}");
            for fact in ["cancelled", "only if the user asks"] {
                assert!(message.contains(fact), "{fact}: {message}");
            }
            assert_eq!(
                answer.to_string(),
                json!({"success": false, "message": message}).to_string()
            );
            assert!(record.is_none());
            assert_eq!(shown(&answer.to_string()).as_deref(), Some(message));
        }
        assert!(!actions.agents.has_launches());
    }
}

/// p-stopped: a sub-agent TaskStop stopped while its request was out is resumed, its history
/// ending with the interruption before the message.
#[test]
fn a_sub_agent_task_stop_stopped_is_resumed_after_an_interruption_marker() {
    let (mut memory, mut other, mut again) =
        (Memory::default(), Memory::default(), Memory::default());
    let mut actions = entered(&mut memory, Entrypoint::Print);
    let id = launch_named(&mut actions, "a", "alpha");
    let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
    let mut first = Vec::new();
    worker.run_agent(
        &cancel,
        &mut |request, _, _| {
            first = request.messages;
            actions.agents.stop(&id).unwrap();
            Err(TurnError::Interrupted)
        },
        &mut |_, _| Ok(()),
        &mut |_, _| Answer::No,
        &mut |_, _, _| None,
    );
    let (answer, _) = send(&mut actions, "alpha", "MARKER.");
    assert_eq!(answer["message"], "Resuming agent alpha", "{answer}");
    let second = run_next(&mut actions, &mut again, None, |_, _| {});
    let resumed = &second.requests[0];
    assert_eq!(resumed[..first.len()], first[..]);
    assert_eq!(resumed.len(), first.len() + 2, "{resumed:#?}");
    assert_eq!(
        resumed[first.len()],
        Message::User(
            "[Request interrupted by user]
"
            .into()
        )
    );
    assert_eq!(prompted(resumed, "MARKER.").len(), 1);
}

/// p-failed: a sub-agent a failed request ended is resumed from its last tool result on, with no
/// marker, and the Session counts it failed once.
#[test]
fn a_failed_sub_agent_is_resumed_from_its_last_result() {
    let (mut memory, mut other, mut again) =
        (Memory::default(), Memory::default(), Memory::default());
    let mut actions = bypassing(&mut memory);
    let id = launch_named(&mut actions, "a", "alpha");
    let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
    let mut requests: Vec<Vec<Message>> = Vec::new();
    let told = worker.run_agent(
        &cancel,
        &mut |request, _, _| {
            requests.push(request.messages);
            if requests.len() > 1 {
                return Err(TurnError::Failed("403".into()));
            }
            let bash = call("toolu_first", "Bash", r#"{"command":"npm test"}"#);
            Ok(reply(vec![Content::ToolUse(bash)], "tool_use"))
        },
        &mut |_, _| Ok(()),
        &mut |_, _| Answer::No,
        &mut |_, _, _| None,
    );
    actions.finish_agent(&id, told);
    assert_eq!(actions.listed_agents()[0].status, Status::Failed);
    send(&mut actions, "alpha", "MARKER.");
    let second = run_next(&mut actions, &mut again, None, |_, _| {});
    let resumed = &second.requests[0];
    assert_eq!(resumed[..requests[1].len()], requests[1][..]);
    assert_eq!(resumed.len(), requests[1].len() + 1, "{resumed:#?}");
    assert_eq!(prompted(resumed, "MARKER.").len(), 1);
    actions.finish_agent(&id, second.told);
    assert_eq!(actions.agents.stats.failed, 1);
    assert_eq!(actions.agents.stats.completed, 0);
    drop(actions);
    assert!(again.commands.is_empty());
}

/// p-late and p-limit: a sub-agent whose listing has expired is still resumed, and a resume is
/// not held to the limit on sub-agents running at once.
#[test]
fn an_expired_sub_agent_is_resumed_past_the_concurrency_limit() {
    let (mut memory, mut other, mut beta) =
        (Memory::default(), Memory::default(), Memory::default());
    let mut actions = entered(&mut memory, Entrypoint::Print);
    actions.set_subagent_limits(agent::Limits {
        concurrent: 1,
        ..Default::default()
    });
    let (id, _) = ended_alpha(&mut actions, &mut other, None);
    actions.agents.listed[0].ended = Instant::now().checked_sub(Duration::from_secs(60));
    assert!(actions.listed_agents().is_empty());
    launch_named(&mut actions, "b", "beta");
    let _running = actions.next_agent(|| &mut beta).unwrap();
    let (answer, _) = send(&mut actions, "alpha", "MARKER.");
    assert_eq!(answer["resumedAgentId"], id, "{answer}");
    let listed = actions.listed_agents();
    assert!(listed
        .iter()
        .any(|agent| agent.id == id && agent.status == Status::Running));
}

/// p-fg: a sub-agent that ran in the foreground is not listed, and a send by its name resumes it
/// in the background, its counts starting anew.
#[test]
fn a_foreground_sub_agent_is_resumed_in_the_background() {
    let (mut memory, mut again) = (Memory::default(), Memory::default());
    let mut actions = entered(&mut memory, Entrypoint::Print);
    let input = json!({"name": "alpha", "description": "Work", "prompt": "Look.",
        "run_in_background": false});
    let (result, _) = agent::run(
        &mut actions,
        &call("a", "Agent", &input.to_string()),
        Grant::Mode,
        &mut |_| Ok(reply(vec![Content::Text("Report.".into())], "end_turn")),
        &Cancel::default(),
        &mut Vec::new(),
        &mut |_, _, _| None,
    )
    .unwrap();
    assert!(result.content.contains("Report."), "{}", result.content);
    assert!(actions.listed_agents().is_empty());
    let (answer, _) = send(&mut actions, "alpha", "MARKER.");
    assert_eq!(answer["message"], "Resuming agent alpha", "{answer}");
    assert_eq!(actions.listed_agents()[0].status, Status::Running);
    let second = run_next(&mut actions, &mut again, None, |_, _| {});
    assert_eq!(second.requests[0].len(), 3, "{:#?}", second.requests[0]);
    let report = second.told.unwrap().ended.launched.unwrap().end.unwrap();
    assert_eq!(report.unwrap().tool_uses, 0);
}

/// A sub-agent of the Session left is not reached from the next one.
#[test]
fn leaving_the_session_drops_what_was_kept_to_resume() {
    let (mut memory, mut other) = (Memory::default(), Memory::default());
    let mut actions = entered(&mut memory, Entrypoint::Print);
    ended_alpha(&mut actions, &mut other, None);
    actions.leave_session();
    let (answer, _) = send(&mut actions, "alpha", "MARKER.");
    let message = answer["message"].as_str().unwrap();
    assert!(
        message.starts_with("No agent named 'alpha' is reachable."),
        "{message}"
    );
    assert!(!actions.agents.has_launches());
}

/// The end of a stopped run can reach the main conversation after a send has resumed the
/// sub-agent under the same ID: it ends the run it is of, not the run that goes on.
#[test]
fn a_stopped_runs_late_end_leaves_the_resumed_run_running() {
    let (mut memory, mut other, mut again) =
        (Memory::default(), Memory::default(), Memory::default());
    let mut actions = entered(&mut memory, Entrypoint::Print);
    let id = launch_named(&mut actions, "a", "alpha");
    let (mut worker, stopped) = actions.next_agent(|| &mut other).unwrap();
    actions.agents.stop(&id).unwrap();
    run_rounds(&mut worker, &stopped, 0, |_| {});
    send(&mut actions, "alpha", "MARKER.");
    let (_resumed, cancel) = actions.next_agent(|| &mut again).unwrap();
    let late = crate::application::tools::Arrived::ended(id.clone(), None, Box::new(|| {}));
    actions.arrival().send(late.of(stopped)).unwrap();
    assert_eq!(actions.listed_agents()[0].status, Status::Running);
    assert!(!cancel.is_cancelled());
    assert_eq!(actions.agents.active().count(), 1);
}
