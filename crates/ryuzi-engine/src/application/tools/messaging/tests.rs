use super::super::team::{Joining, Next};
use super::super::tests::{call, places, reply, Memory};
use super::super::{agent, Answer, Cancel, ClientCapabilities, Policy};
use super::*;
use crate::domain::action::Content;
use crate::domain::cross_session::Inbound;
use crate::domain::peer::Unsent;
use crate::domain::permission::Mode;
use crate::domain::session::{Entrypoint, Message};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

mod between;
mod resume;

fn identity() -> Identity {
    Identity {
        name: "ws-19".into(),
        reference: "58f3fc".into(),
    }
}

fn agent(id: &str, name: Option<&str>, status: Status, started: Instant) -> Listed {
    Listed {
        id: id.into(),
        name: name.map(str::to_owned),
        kind: "general-purpose".into(),
        started,
        status,
        teammate: false,
        parent: None,
        ended: None,
        inbox: Default::default(),
        shown: true,
        observer: false,
    }
}

/// The empty listing as list-agents-command-print.json's stdout reads it, without its last line
/// break, with Ryuzi named in place of the comparator (ADR 0003).
#[test]
fn the_empty_command_listing_names_the_session_and_no_agent() {
    assert_eq!(
        command_text(&identity(), &[], &[], Instant::now()),
        "This session: ws-19 [58f3fc] (the name other sessions use to message it)\n\nNo \
         subagents, teammates or other Ryuzi sessions — no other session is running on this \
         machine right now; peer messaging itself is available."
    );
}

/// list-agents-command-120x40.json, list-running and list-completed: the state, the name, the
/// type and the age; without a name the type alone.
#[test]
fn the_command_lists_each_sub_agent_with_its_state_and_age() {
    let now = Instant::now();
    let three = now - Duration::from_millis(3_400);
    let alpha = agent("a0b587c1ae62db6d3", Some("alpha"), Status::Running, three);
    let own = "This session: ws-19 [58f3fc] (the name other sessions use to message it)";
    assert_eq!(
        command_text(&identity(), std::slice::from_ref(&alpha), &[], now),
        format!(
            "{own}\n\nSubagents (1):\n  [running]  ·  alpha  ·  general-purpose  ·  started 3s ago"
        )
    );
    let unnamed = agent("a1", None, Status::Completed, now - Duration::from_secs(32));
    assert_eq!(
        command_text(&identity(), &[unnamed], &[], now),
        format!("{own}\n\nSubagents (1):\n  [completed]  ·  general-purpose  ·  started 32s ago")
    );
}

/// ListAgents' rows (list-agents-and-send-message-120x40.json listResults[1] textEnd, and
/// list-agents-command-120x40.json listResult): an unnamed sub-agent by its agent ID, a named one
/// by its name and the ref its agent ID gives (a0b587c1ae62db6d3 gave 877857 in names-1), with
/// type, state and age. The prose before them is Ryuzi's, compared by its facts.
#[test]
fn the_tool_lists_sub_agents_by_id_or_by_name_and_ref() {
    let now = Instant::now();
    let unnamed = agent("ab12", None, Status::Completed, now);
    let text = tool_text(&identity(), &[unnamed], &[], now);
    assert!(text.ends_with(
        "\n\nSubagents (1):\n  ab12  ·  general-purpose  ·  completed  ·  started 0s ago"
    ));
    let named = agent(
        "a0b587c1ae62db6d3",
        Some("alpha"),
        Status::Completed,
        now - Duration::from_secs(36),
    );
    let text = tool_text(&identity(), &[named], &[], now);
    assert!(text.ends_with(
        "\n\nSubagents (1):\n  alpha [877857]  ·  general-purpose  ·  completed  ·  started 36s ago"
    ));
    // The facts: the Session's name and ref, the ref in brackets, not listed, a message to it
    // reaches the caller.
    let own = text.split("\n\n").next().unwrap();
    assert!(own.starts_with("This session is ws-19 [58f3fc]"), "{own}");
    for fact in [
        "other sessions message it",
        "ref in the brackets",
        "not in this listing",
        "reach you",
    ] {
        assert!(own.contains(fact), "{fact}: {own}");
    }
}

/// list-agents-and-send-message-120x40.json listResults[0]: the Session's line, then that no
/// agent is reachable because no other session runs on this machine.
#[test]
fn the_empty_tool_listing_reports_no_reachable_agent() {
    let text = tool_text(&identity(), &[], &[], Instant::now());
    let (own, rest) = text.split_once("\n\n").unwrap();
    assert!(own.starts_with("This session is ws-19 [58f3fc]"));
    assert!(rest.starts_with("No agent is reachable"), "{rest}");
    assert!(rest.contains("no other Ryuzi session is running on this machine right now"));
}

/// The most significant unit, as the comparator's `Mn` gives it.
#[test]
fn ages_keep_their_most_significant_unit() {
    let age = |ms| age(Duration::from_millis(ms));
    assert_eq!(age(0), "0s");
    assert_eq!(age(999), "0s");
    assert_eq!(age(59_999), "59s");
    assert_eq!(age(60_000), "1m");
    assert_eq!(age(119_600), "2m");
    assert_eq!(age(3_599_500), "1h");
    assert_eq!(age(7_200_000), "2h");
    assert_eq!(age(86_400_000 * 3 + 5), "3d");
}

/// A broadcast and an address with an at sign are refused before any lookup, with the
/// recorded messages; any other recipient passes.
#[test]
fn a_broadcast_and_a_team_address_are_refused() {
    let send = |to: &str| {
        call(
            "s",
            "SendMessage",
            &json!({"to": to, "message": "Hi."}).to_string(),
        )
    };
    assert_eq!(
        refusal(&send("*"), false).unwrap(),
        r#"broadcast (to: "*") is no longer supported — send a message per recipient"#
    );
    assert_eq!(
        refusal(&send("@general-purpose"), false).unwrap(),
        "to must be a bare teammate name — there is only one team per session"
    );
    assert_eq!(
        refusal(&send("alpha@team"), false).unwrap(),
        "to must be a bare teammate name — there is only one team per session"
    );
    assert_eq!(refusal(&send("nobody"), false), None);
    // chunk-sgwgm3b0.js `Vks`: a recipient or an address with nothing in it, and an address of
    // no pipe of this machine.
    assert_eq!(refusal(&send(" "), false).unwrap(), "to must not be empty");
    assert_eq!(
        refusal(&send("uds: "), false).unwrap(),
        "address target must not be empty"
    );
    assert_eq!(
        refusal(&send(r"uds:\\server\pipe\x"), false).unwrap(),
        r"'uds:\\server\pipe\x' is not a local socket address. Use an address from ListAgents."
    );
    assert_eq!(refusal(&send(r"uds:\\.\pipe\LOCAL\x"), false), None);
}

/// A recipient nobody answers to: the recorded JSON's members and first sentence, Ryuzi's
/// guidance after it (fact: ListAgents lists everyone the caller can message), and the row the
/// shell shows.
#[test]
fn a_missing_recipient_is_not_reachable() {
    let send = call(
        "s",
        "SendMessage",
        r#"{"to":"Worker Alpha","message":"Say AGAIN_DONE."}"#,
    );
    let listed = [agent("a1", None, Status::Completed, Instant::now())];
    let text = answer(&listed, &send, true, false);
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value.as_object().unwrap().len(), 2);
    assert_eq!(value["success"], false);
    let (first, guidance) = value["message"].as_str().unwrap().split_once('\n').unwrap();
    assert_eq!(first, "No agent named 'Worker Alpha' is reachable.");
    assert!(guidance.contains("ListAgents") && guidance.contains("everyone you can message"));
    assert_eq!(
        shown(&text).unwrap(),
        "Not sent — no agent named 'Worker Alpha' is reachable."
    );
    // A caller without ListAgents is told to check the spelling or use a launch's agent ID.
    let text = answer(&listed, &send, false, false);
    assert!(
        !text.contains("ListAgents") && text.contains("agent ID"),
        "{text}"
    );
}

/// A background observer takes no message, running or ended, and sends none: the comparator's
/// words (observer-print.json, send-id; the send from an observer is read from source,
/// chunk-nkgzbsyw.js, since an observer is offered no SendMessage).
#[test]
fn an_observer_takes_no_message_and_sends_none() {
    let send = call("s", "SendMessage", r#"{"to":"a1","message":"Hello."}"#);
    let message = |listed: &[Listed], observer: bool| {
        let value: Value = serde_json::from_str(&answer(listed, &send, true, observer)).unwrap();
        assert_eq!(value["success"], false);
        value["message"].as_str().unwrap().to_owned()
    };
    for ended in [None, Some(Instant::now())] {
        let listed = [Listed::observer("a1", "watcher", Instant::now(), ended)];
        assert_eq!(
            message(&listed, false),
            "That agent cannot receive messages (it is a background observer, or its status \
             could not be verified)."
        );
    }
    assert_eq!(
        message(&[], true),
        "Observers report via ObserverReport, not SendMessage. SendMessage is not available from \
         an observer."
    );
}

/// The lookup finds a sub-agent by its agent ID or by its call's name, the latest launch first,
/// in any letter case (chunk-xs97k5af.js `me`; read from source, unmeasured).
#[test]
fn the_lookup_finds_an_agent_by_id_or_name() {
    let now = Instant::now();
    let agents = [
        agent("a1", Some("alpha"), Status::Completed, now),
        agent("a2", None, Status::Running, now),
        agent("a3", Some("alpha"), Status::Running, now),
    ];
    assert_eq!(lookup(&agents, "a2").unwrap().id, "a2");
    assert_eq!(lookup(&agents, "alpha").unwrap().id, "a3");
    assert_eq!(lookup(&agents, " Alpha").unwrap().id, "a3");
    assert!(lookup(&agents, "general-purpose").is_none());
}

/// The input schemas: ListAgents' three optional strings of at most 256 characters, and
/// SendMessage's four members with to and message required, neither open to other members.
#[test]
fn the_schemas_have_the_recorded_members() {
    let schema = |spec: ToolSpec| serde_json::from_str::<Value>(spec.schema).unwrap();
    let list = schema(LIST);
    for name in ["channel", "q", "cursor"] {
        assert_eq!(list["properties"][name]["type"], "string");
        assert_eq!(list["properties"][name]["maxLength"], 256);
    }
    assert_eq!(list["properties"].as_object().unwrap().len(), 3);
    assert!(list.get("required").is_none());
    assert_eq!(list["additionalProperties"], false);
    let send = schema(SEND);
    let types: Vec<(&str, &str)> = send["properties"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, value)| (name.as_str(), value["type"].as_str().unwrap()))
        .collect();
    assert_eq!(
        types,
        [
            ("to", "string"),
            ("summary", "string"),
            ("message", "string"),
            ("notify_when_idle", "boolean")
        ]
    );
    assert_eq!(send["required"], json!(["to", "message"]));
    assert_eq!(send["additionalProperties"], false);
}

/// The offer and the checks through the main conversation's Actions and a sub-agent's: ListAgents
/// is offered to main directly and to no sub-agent; SendMessage is deferred for both, offered
/// once a search loaded it; a broadcast and a team address are refused before any question with
/// the recorded texts in the error wrapper; a missing recipient runs and is not reachable
/// (list-agents-command-120x40.json, expected.requests and sends;
/// list-agents-and-send-message-120x40.json, run 3).
#[test]
fn main_is_offered_list_agents_and_send_message_answers_through_the_actions() {
    use super::super::{deferred, Check};
    let has = |tools: Vec<ToolSpec>, name: &str| tools.iter().any(|tool| tool.name == name);
    let mut memory = Memory::default();
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    assert!(has(actions.offered(), "ListAgents"));
    assert!(deferred("SendMessage") && !deferred("ListAgents"));
    assert!(!has(actions.offered(), "SendMessage"));
    assert!(actions.available("SendMessage"));
    actions.judged().discovery.loaded.insert("SendMessage");
    assert!(has(actions.offered(), "SendMessage"));
    let send = |to: &str| {
        call(
            "s",
            "SendMessage",
            &json!({"to": to, "message": "Hi."}).to_string(),
        )
    };
    let refused = |text: &str| {
        Check::Refuse(
            ToolResult::not_run("s", format!("<tool_use_error>{text}</tool_use_error>")),
            Report::Refused,
        )
    };
    assert_eq!(
        actions.check(&send("*")),
        refused(r#"broadcast (to: "*") is no longer supported — send a message per recipient"#)
    );
    assert_eq!(
        actions.check(&send("@general-purpose")),
        refused("to must be a bare teammate name — there is only one team per session")
    );
    assert_eq!(actions.check(&send("nobody")), Check::Run(Grant::Mode));
    assert_eq!(
        actions.check(&call("l", "ListAgents", "{}")),
        Check::Run(Grant::Mode)
    );
    let (result, _, _) = actions.run_messaging(&send("nobody"), Grant::Mode);
    assert_eq!(result.outcome, crate::domain::action::Outcome::Ran(None));
    assert!(result
        .content
        .starts_with(r#"{"success":false,"message":"No agent named 'nobody' is reachable.\n"#));

    let mut memory = Memory::default();
    let child = Actions::new(Policy::default(), places(), &mut memory);
    child.judged().agents = agent::Scope::Child(Vec::new());
    assert!(!has(child.offered(), "ListAgents"));
    assert!(!has(child.offered(), "SendMessage"));
    assert!(!child.available("ListAgents"));
    // A foreground sub-agent is offered ListAgents, and SendMessage stays deferred
    // (subagent-limits-print.json, depth-fg and nested-fg).
    child.judged().foreground_child = true;
    assert!(has(child.offered(), "ListAgents"));
    assert!(!has(child.offered(), "SendMessage"));
}

fn launch(actions: &mut Actions<&mut Memory>, id: &str) {
    let input = r#"{"name":"alpha","description":"Worker Alpha","prompt":"Look."}"#;
    let (_, report) = agent::run(
        actions,
        &call(id, "Agent", input),
        Grant::Mode,
        &mut |_| panic!("the launch only queues work"),
        &Cancel::default(),
        &mut Vec::new(),
        &mut |_, _, _| None,
    )
    .unwrap();
    assert!(matches!(report, Report::Ran { .. }));
}

#[test]
fn discarding_an_interrupted_turns_queued_launch_ends_its_listing() {
    let mut memory = Memory::default();
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    actions.enable_agents(&Default::default(), Vec::new(), None);
    launch(&mut actions, "a");
    assert_eq!(actions.listed_agents()[0].status, Status::Running);
    actions.agents.discard_launches();
    assert_eq!(actions.listed_agents()[0].status, Status::Killed);
}

#[test]
fn leaving_a_session_drops_its_list_and_pending_launches() {
    let mut memory = Memory::default();
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    actions.enable_agents(&Default::default(), Vec::new(), None);
    launch(&mut actions, "a");
    actions.leave_session();
    assert!(actions.listed_agents().is_empty());
    assert!(!actions.agents.has_launches());
}

#[test]
fn a_fresh_session_does_not_list_the_previous_sessions_recipients() {
    let mut memory = Memory::default();
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    actions.enable_agents(&Default::default(), Vec::new(), None);
    launch(&mut actions, "a");
    actions.agents.discard_launches();
    actions.clear_session();
    assert!(actions.listed_agents().is_empty());
}

/// Ordinary terminal tasks become eligible for eviction 30 seconds after ending
/// (chunk-apeq4vjx.js EYr and chunk-s8tbmrxs.js yW, B). Running work stays listed.
#[test]
fn ended_agents_expire_while_a_long_running_agent_stays_listed() {
    let mut memory = Memory::default();
    let mut other = Memory::default();
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    actions.enable_agents(&Default::default(), Vec::new(), None);
    launch(&mut actions, "a");
    let (_worker, cancel) = actions.next_agent(|| &mut other).unwrap();
    let id = actions.listed_agents()[0].id.clone();
    let before = Instant::now();
    actions.stop_agents();
    assert!(cancel.is_cancelled());
    let after = Instant::now();
    launch(&mut actions, "b");
    let recent = actions.listed_agents_at(before + Duration::from_secs(29));
    assert_eq!(lookup(&recent, &id).unwrap().status, Status::Killed);
    let later = actions.listed_agents_at(after + Duration::from_secs(30));
    assert!(lookup(&later, &id).is_none());
    assert_eq!(later.len(), 1);
    assert_eq!(later[0].status, Status::Running);
}

#[test]
fn different_sessions_in_one_process_have_stable_independent_refs() {
    let mut memory = Memory::default();
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    actions.set_session("one", "one".into());
    let first = actions.identity();
    assert_eq!(first, actions.identity());
    actions.leave_session();
    actions.set_session("two", "two".into());
    assert_ne!(first.reference, actions.identity().reference);
}

/// What the text of a queued send's answer starts with, which a program parses
/// (send-message-delivery-print.json, toolResult).
fn queued_prefix(to: &str) -> String {
    format!("Message queued for delivery to {to} at its next tool round.")
}

fn entered(memory: &mut Memory, entrypoint: Entrypoint) -> Actions<&mut Memory> {
    let mut actions = Actions::new(Policy::default(), places(), memory)
        .for_client(ClientCapabilities::none(), entrypoint);
    actions.enable_agents(&Default::default(), Vec::new(), None);
    actions
}

/// Launches a background sub-agent for the Agent call `id`, named `name`, and gives its ID.
fn launch_named(actions: &mut Actions<&mut Memory>, id: &str, name: &str) -> String {
    let input = json!({"name": name, "description": "Work", "prompt": "Look.",
        "run_in_background": true});
    let input = input.to_string();
    agent::run(
        actions,
        &call(id, "Agent", &input),
        Grant::Mode,
        &mut |_| panic!("the launch only queues work"),
        &Cancel::default(),
        &mut Vec::new(),
        &mut |_, _, _| None,
    )
    .unwrap();
    actions.listed_agents().last().unwrap().id.clone()
}

/// Sends `message` to `to` and gives the answer's object and what the records keep of it.
fn send(actions: &mut Actions<&mut Memory>, to: &str, message: &str) -> (Value, Option<Value>) {
    let input = json!({"to": to, "message": message}).to_string();
    let sending = call("s", "SendMessage", &input);
    let (result, _, record) = actions.run_messaging(&sending, Grant::Mode);
    (serde_json::from_str(&result.content).unwrap(), record)
}

/// Runs `worker`'s sub-agent through `rounds` tool rounds and a final reply, calling `during`
/// while each request is out, and gives the messages of its requests.
fn run_rounds(
    worker: &mut Actions<&mut Memory>,
    cancel: &Cancel,
    rounds: usize,
    mut during: impl FnMut(usize),
) -> Vec<Vec<Message>> {
    let mut requests: Vec<Vec<Message>> = Vec::new();
    worker.run_agent(
        cancel,
        &mut |request, _, _| {
            requests.push(request.messages);
            during(requests.len());
            Ok(match requests.len() <= rounds {
                true => {
                    let read = call(
                        &format!("r{}", requests.len()),
                        "Read",
                        r#"{"file_path":"D:\\p\\ws\\note.txt"}"#,
                    );
                    reply(vec![Content::ToolUse(read)], "tool_use")
                }
                false => reply(vec![Content::Text("Done.".into())], "end_turn"),
            })
        },
        &mut |_, _| Ok(()),
        &mut |_, _| Answer::No,
        &mut |_, _, _| None,
    );
    requests
}

/// The system messages of `request` that hold `marker`.
fn delivered<'a>(request: &'a [Message], marker: &str) -> Vec<&'a str> {
    let system = request.iter().filter_map(|message| match message {
        Message::System(text) => Some(text.as_str()),
        _ => None,
    });
    system.filter(|text| text.contains(marker)).collect()
}

/// f12-background-and-delegated-work/56 AC2 (send-message-delivery-print.json, p-send and
/// p-order): a message sent while a request of the sub-agent is out follows the tool results of
/// its reply in the next request, once, and stays there. It is framed in Ryuzi's words (facts:
/// from the conversation that started the sub-agent, while it worked, the message as written, to
/// be dealt with before the task is done). The answer is success with the recorded prefix and
/// the pin, says that a sub-agent that ends first is resumed with the message (ticket 57), and
/// the records keep queuedForAgent.
#[test]
fn a_sent_message_reaches_the_sub_agents_next_tool_round_once() {
    for during_request in [1, 2] {
        let mut memory = Memory::default();
        let mut other = Memory::default();
        let mut actions = entered(&mut memory, Entrypoint::Print);
        let id = launch_named(&mut actions, "a", "alpha");
        let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
        let mut sent = None;
        let requests = run_rounds(&mut worker, &cancel, 3, |request| {
            if request == during_request {
                sent = Some(send(&mut actions, "alpha", "MARKER <&>\nsecond line."));
            }
        });

        assert_eq!(requests.len(), 4);
        for (at, request) in requests.iter().enumerate() {
            let found = delivered(request, "MARKER");
            assert_eq!(
                found.len(),
                usize::from(at >= during_request),
                "request {at}"
            );
        }
        let next = &requests[during_request];
        let framed = delivered(next, "MARKER")[0];
        assert!(
            framed.contains("\nMARKER <&>\nsecond line.\n")
                && framed.contains("started you")
                && framed.contains("while you worked")
                && framed.contains("before you finish"),
            "{framed}"
        );
        let last = next.len() - 1;
        assert_eq!(next[last], Message::System(framed.to_owned()));
        assert!(matches!(next[last - 1], Message::UserBlocks(_)));

        let (answer, record) = sent.unwrap();
        let message = answer["message"].as_str().unwrap();
        assert!(message.starts_with(&queued_prefix("alpha")), "{message}");
        // Facts: the recipient and the timing; when it ends first it is resumed with the message.
        assert!(
            message.contains("If alpha finishes before that round, it is resumed with the message"),
            "{message}"
        );
        assert!(!message.contains("background"), "{message}");
        let pin = json!({"id": id, "name": "alpha", "ref": reference(&id)});
        assert_eq!(
            answer.to_string(),
            json!({"success": true, "message": message, "pin": pin}).to_string()
        );
        assert_eq!(
            record.unwrap().to_string(),
            json!({"success": true, "message": message, "queuedForAgent": true, "pin": pin})
                .to_string()
        );
    }
}

/// p-byid: a recipient named by its agent ID is pinned and named by it.
#[test]
fn a_message_sent_by_agent_id_names_the_id() {
    let mut memory = Memory::default();
    let mut other = Memory::default();
    let mut actions = entered(&mut memory, Entrypoint::Print);
    let id = launch_named(&mut actions, "a", "alpha");
    let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
    let mut sent = None;
    let requests = run_rounds(&mut worker, &cancel, 1, |request| {
        if request == 1 {
            sent = Some(send(&mut actions, &id, "MARKER."));
        }
    });
    assert_eq!(delivered(&requests[1], "MARKER").len(), 1);
    let (answer, record) = sent.unwrap();
    let message = answer["message"].as_str().unwrap();
    assert!(message.starts_with(&queued_prefix(&id)), "{message}");
    assert_eq!(
        answer["pin"],
        json!({"id": id, "name": id, "ref": reference(&id)})
    );
    assert_eq!(record.unwrap()["queuedForAgent"], true);
}

/// p-two: of two sub-agents, the message reaches the addressee alone, and two sends reach one
/// round in their order (p-twice).
#[test]
fn a_message_reaches_its_addressee_alone() {
    let mut memory = Memory::default();
    let mut first = Memory::default();
    let mut second = Memory::default();
    let mut actions = entered(&mut memory, Entrypoint::Print);
    launch_named(&mut actions, "a", "alpha");
    launch_named(&mut actions, "b", "beta");
    let (mut alpha, alpha_cancel) = actions.next_agent(|| &mut first).unwrap();
    let (mut beta, beta_cancel) = actions.next_agent(|| &mut second).unwrap();
    send(&mut actions, "alpha", "MARKER one.");
    send(&mut actions, "alpha", "MARKER two.");
    let others = run_rounds(&mut beta, &beta_cancel, 1, |_| {});
    assert!(others
        .iter()
        .all(|request| delivered(request, "MARKER").is_empty()));
    let requests = run_rounds(&mut alpha, &alpha_cancel, 1, |_| {});
    assert!(delivered(&requests[0], "MARKER").is_empty());
    let found = delivered(&requests[1], "MARKER");
    assert_eq!(found.len(), 2);
    assert!(found[0].contains("MARKER one.") && found[1].contains("MARKER two."));
}

/// send-message-delivery-120x40.json, t-send and t-busy: in the interactive shell the answer says
/// what the send moved to the background (fact: nothing, so the message waits for that round),
/// and the record has no queuedForAgent. With background tasks off nothing is ever moved: no
/// notice, and the flag.
#[test]
fn the_shells_answer_says_nothing_was_moved_and_keeps_no_flag() {
    for disabled in [false, true] {
        let mut memory = Memory::default();
        let mut other = Memory::default();
        let mut actions = entered(&mut memory, Entrypoint::Shell);
        actions.judged().no_background = disabled;
        launch_named(&mut actions, "a", "alpha");
        let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
        let mut sent = None;
        let requests = run_rounds(&mut worker, &cancel, 1, |request| {
            if request == 1 {
                sent = Some(send(&mut actions, "alpha", "MARKER."));
            }
        });
        assert_eq!(delivered(&requests[1], "MARKER").len(), 1);
        let (answer, record) = sent.unwrap();
        let message = answer["message"].as_str().unwrap();
        assert!(message.starts_with(&queued_prefix("alpha")), "{message}");
        let noticed = message.contains("was moved to the background")
            && message.contains("waits for that round");
        assert_eq!(noticed, !disabled, "{message}");
        let flag = record.unwrap().get("queuedForAgent").cloned();
        assert_eq!(flag, disabled.then_some(Value::Bool(true)));
    }
}

/// A teammate, or a sub-agent of one, reaches no sub-agent of the conversation yet, running or
/// ended, and is told so.
#[test]
fn a_teammate_queues_a_sub_agent_nothing_and_resumes_none() {
    let mut memory = Memory::default();
    let mut other = Memory::default();
    let mut actions = entered(&mut memory, Entrypoint::Print);
    let id = launch_named(&mut actions, "a", "alpha");
    let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
    let sender = agent::Owner {
        id: "a0000000000000000".into(),
        foreground: true,
        depth: 1,
    };
    let unsent = |actions: &mut Actions<&mut Memory>| {
        actions.agent_owner = Some(sender.clone());
        actions.judged().teammate = Some("mate".into());
        let (answer, record) = send(actions, "alpha", "MARKER.");
        actions.agent_owner = None;
        actions.judged().teammate = None;
        let message = answer["message"].as_str().unwrap();
        assert_eq!((answer["success"].clone(), record), (json!(false), None));
        assert!(message.contains("cannot deliver a teammate's"), "{message}");
    };
    unsent(&mut actions);
    let mut requests = Vec::new();
    let told = worker.run_agent(
        &cancel,
        &mut |request, _, _| {
            requests.push(request.messages);
            Ok(reply(vec![Content::Text("Done.".into())], "end_turn"))
        },
        &mut |_, _| Ok(()),
        &mut |_, _| Answer::No,
        &mut |_, _, _| None,
    );
    assert!(requests
        .iter()
        .all(|request| delivered(request, "MARKER").is_empty()));
    actions.finish_agent(&id, told);
    assert!(!actions.agents.has_launches());
    unsent(&mut actions);
    assert!(!actions.agents.has_launches());
}

/// The name `main` addresses the main conversation, so no sub-agent is registered under it
/// (chunk-g998fret.js `registerName`, skipped for chunk-9pnpynvy.js `Lv`; read from source,
/// unmeasured): the sub-agent is listed without a name and reached by its ID alone.
#[test]
fn no_sub_agent_is_registered_as_main() {
    let mut memory = Memory::default();
    let mut other = Memory::default();
    let mut actions = entered(&mut memory, Entrypoint::Print);
    let id = launch_named(&mut actions, "a", "main");
    let (_worker, _cancel) = actions.next_agent(|| &mut other).unwrap();
    assert_eq!(actions.listed_agents()[0].name, None);
    let (answer, record) = send(&mut actions, "main", "MARKER.");
    assert_eq!(answer["success"], false, "{answer}");
    assert!(record.is_none());
    let (answer, _) = send(&mut actions, &id, "MARKER.");
    assert_eq!(answer["success"], true, "{answer}");
}

/// A send that asks to be told when its recipient is idle is refused for a sub-agent, and its
/// message is not delivered (chunk-nkgzbsyw.js `Ce`, `as` and `nn`; read from source,
/// unmeasured). Ryuzi's words carry the facts: a sub-agent takes no notify_when_idle, nothing was
/// sent, and the message can be sent again without it.
#[test]
fn a_send_that_asks_to_hear_of_an_idle_recipient_delivers_nothing() {
    let mut memory = Memory::default();
    let mut other = Memory::default();
    let mut actions = entered(&mut memory, Entrypoint::Print);
    launch_named(&mut actions, "a", "alpha");
    let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
    let input = json!({"to": "alpha", "message": "MARKER.", "notify_when_idle": true});
    let asking = call("s", "SendMessage", &input.to_string());
    let (result, _, record) = actions.run_messaging(&asking, Grant::Mode);
    let answer: Value = serde_json::from_str(&result.content).unwrap();
    assert_eq!(answer["success"], false, "{answer}");
    let message = answer["message"].as_str().unwrap();
    for fact in ["notify_when_idle", "not sent", "again without it"] {
        assert!(message.contains(fact), "{fact}: {message}");
    }
    assert!(record.is_none());
    let requests = run_rounds(&mut worker, &cancel, 1, |_| {});
    assert!(requests
        .iter()
        .all(|request| delivered(request, "MARKER").is_empty()));
}

/// Runs alpha in the shell through one Bash call of `command`: a message is sent to it while its
/// first request is out when `waiting`, and `during` runs in the command's place with the handle
/// that moves it, once the fake shell holds a command that has run for `age`. Gives what the
/// send's answer said.
fn during_command(
    command: &str,
    age: Duration,
    waiting: bool,
    during: impl FnOnce(&Cancel, &Inbox) + 'static,
) -> String {
    let mut memory = Memory::default();
    let mut other = Memory::default();
    let mut policy = Policy::default();
    policy.mode = Mode::BypassPermissions;
    let mut actions = Actions::new(policy, places(), &mut memory)
        .for_client(ClientCapabilities::none(), Entrypoint::Shell);
    actions.enable_agents(&Default::default(), Vec::new(), None);
    launch_named(&mut actions, "a", "alpha");
    let inbox = actions.agents.known.sub_agents()[0].inbox.clone();
    let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
    let stop = cancel.clone();
    worker.effects.during_bash = Some(Box::new(move || {
        *stop.foreground() = Some(bash::Foreground {
            call: "b".into(),
            started: Instant::now().checked_sub(age).unwrap(),
            lines: 0,
            requested: None,
        });
        during(&stop, &inbox);
    }));
    let input = json!({"command": command}).to_string();
    let mut replies = vec![
        reply(vec![Content::Text("Done.".into())], "end_turn"),
        reply(
            vec![Content::ToolUse(call("b", "Bash", &input))],
            "tool_use",
        ),
    ];
    let mut said = String::new();
    worker.run_agent(
        &cancel,
        &mut |_, _, _| {
            if waiting && replies.len() == 2 {
                let (answer, _) = send(&mut actions, "alpha", "MARKER.");
                said = answer["message"].as_str().unwrap().to_owned();
            }
            Ok(replies.pop().expect("a reply"))
        },
        &mut |_, _| Ok(()),
        &mut |_, _| Answer::No,
        &mut |_, _, _| None,
    );
    said
}

/// In the shell a message may move the command its recipient runs to the background once that has
/// run for two seconds (chunk-apeq4vjx.js `Jnr`, the age at which the comparator registers a
/// command it can move; read from source, unmeasured), but not a `sleep`, which is never moved on
/// its own (send-message-delivery-120x40.json, t-ping and t-busy). The fake shell holds the
/// command as the real one does while it runs.
#[test]
fn a_message_may_move_a_running_command_but_no_sleep() {
    let ping = "ping -n 13 127.0.0.1";
    for (command, seconds, movable) in [(ping, 2, true), (ping, 0, false), ("sleep 12", 2, false)] {
        let asked = Rc::new(Cell::new(None));
        let told = asked.clone();
        let age = Duration::from_secs(seconds);
        during_command(command, age, false, move |cancel, inbox| {
            told.set(Some(inbox.move_command(cancel)));
        });
        assert_eq!(asked.get(), Some(movable), "{command} after {seconds} s");
    }
}

/// A message that found nothing to move moves the command its recipient starts later: the
/// comparator looks again every second until the message is delivered (chunk-debmregp.js `oZt`,
/// `te`; read from source, unmeasured).
#[test]
fn a_message_that_waits_moves_the_command_that_starts_later() {
    let moved = Rc::new(Cell::new(false));
    let told = moved.clone();
    let age = Duration::from_secs(2);
    let said = during_command("ping -n 13 127.0.0.1", age, true, move |cancel, _| {
        let bound = Instant::now() + Duration::from_secs(10);
        while !told.get() && Instant::now() < bound {
            std::thread::sleep(Duration::from_millis(20));
            let foreground = cancel.foreground();
            let requested = foreground.as_ref().and_then(|shell| shell.requested);
            told.set(requested == Some(bash::AfterMove::Continue));
        }
    });
    assert!(moved.get(), "the waiting message moved the command");
    // Facts of the answer: nothing was moved by then, and the round waits unless something is.
    assert!(
        said.contains("Nothing it is running") && said.contains("unless a command"),
        "{said}"
    );
}

/// A name that a later sub-agent took over does not carry a message to it: the send is refused,
/// for the sub-agent the name reached before may be the one that is meant (chunk-debmregp.js
/// `h2l`, chunk-nkgzbsyw.js `rebound`; read from source, unmeasured). Facts in Ryuzi's words:
/// nothing was sent, and each of the two is reached by its agent ID. The row the shell shows is
/// the comparator's, with Ryuzi named (ADR 0003).
#[test]
fn a_name_that_changed_hands_is_not_sent_to() {
    let mut memory = Memory::default();
    let mut other = Memory::default();
    let mut actions = entered(&mut memory, Entrypoint::Print);
    let first = launch_named(&mut actions, "a", "alpha");
    assert_eq!(send(&mut actions, "alpha", "ONE.").0["success"], true);
    assert_eq!(send(&mut actions, "alpha", "TWO.").0["success"], true);
    let second = launch_named(&mut actions, "b", "alpha");
    let (answer, record) = send(&mut actions, "alpha", "MARKER.");
    assert_eq!(answer["success"], false, "{answer}");
    assert_eq!(answer.get("pin"), None);
    assert!(record.is_none());
    let message = answer["message"].as_str().unwrap();
    for fact in ["Not sent", "agent ID", first.as_str(), second.as_str()] {
        assert!(message.contains(fact), "{fact}: {message}");
    }
    assert_eq!(
        shown(&answer.to_string()).unwrap(),
        "Not sent — 'alpha' now means a different agent than it did earlier in this \
         conversation; asked Ryuzi to confirm which one it wants."
    );
    // By its ID the later one is reached, and nothing else was delivered to it.
    assert_eq!(send(&mut actions, &second, "BY ID.").0["success"], true);
    let (_first, _) = actions.next_agent(|| &mut other).unwrap();
    let mut later = Memory::default();
    let (mut worker, cancel) = actions.next_agent(|| &mut later).unwrap();
    let requests = run_rounds(&mut worker, &cancel, 1, |_| {});
    assert!(delivered(&requests[1], "MARKER").is_empty());
    assert_eq!(delivered(&requests[1], "BY ID.").len(), 1);
    // A name first used after it changed hands reaches the latest, and a Session left behind
    // leaves no name taken.
    actions.leave_session();
    launch_named(&mut actions, "c", "alpha");
    assert_eq!(send(&mut actions, "alpha", "MARKER.").0["success"], true);
}

/// A message of nothing but white space is refused before any lookup, in the comparator's words
/// (chunk-nkgzbsyw.js `validateInput`, `Ct`; read from source, unmeasured), after the checks of
/// the recipient. Only a send that asks to hear of an idle recipient may carry none.
#[test]
fn an_empty_message_is_refused() {
    let send = |input: Value| call("s", "SendMessage", &input.to_string());
    for message in ["", " \n\t\u{feff}"] {
        assert_eq!(
            refusal(&send(json!({"to": "alpha", "message": message})), false).as_deref(),
            Some("message must not be empty")
        );
    }
    let team = json!({"to": "alpha@team", "message": ""});
    assert!(refusal(&send(team), false)
        .unwrap()
        .starts_with("to must be"));
    let idle = json!({"to": "alpha", "message": "", "notify_when_idle": true});
    assert_eq!(refusal(&send(idle), false), None);
}

/// A message that is no text is an invalid input, as the schema says, and never delivered as an
/// empty one: a program can send a structured message, which only a team takes. The refusal is in
/// the comparator's words, which a program parses (team-shutdown-print.json, p-forms-off).
#[test]
fn a_message_that_is_no_text_is_an_invalid_input() {
    use super::super::Check;
    let mut memory = Memory::default();
    let mut actions = entered(&mut memory, Entrypoint::Print);
    launch_named(&mut actions, "a", "alpha");
    for (message, kind) in [
        (json!({"type": "shutdown_request"}), "object"),
        (json!(["MARKER."]), "array"),
        (json!(7), "number"),
    ] {
        let input = json!({"to": "alpha", "message": message});
        let Check::Refuse(result, _) = actions.check(&call("s", "SendMessage", &input.to_string()))
        else {
            panic!("the send is refused");
        };
        assert_eq!(
            result.content,
            format!(
                "<tool_use_error>InputValidationError: SendMessage failed due to the following \
                 issue:\nThe parameter `message` type is expected as `string` but provided as \
                 `{kind}`</tool_use_error>"
            )
        );
    }
}

const OWN_PIPE: &str = r"\\.\pipe\LOCAL\ryuzi-msg-own";
const ALPHA_PIPE: &str = r"\\.\pipe\LOCAL\ryuzi-msg-alpha";
const BETA_PIPE: &str = r"\\.\pipe\LOCAL\ryuzi-msg-beta";
const MAIN_PIPE: &str = r"\\.\pipe\LOCAL\ryuzi-msg-main";

/// The other Sessions of this machine as a test has them: `beta`, one called `main`, and one under
/// the name of the sub-agent `alpha`. It keeps each frame sent, with the pipe it went to.
#[derive(Default)]
struct Machine(Mutex<Vec<(String, Value)>>);

impl Machine {
    fn sent(&self) -> Vec<(String, Value)> {
        self.0.lock().unwrap().clone()
    }
}

impl Peers for Machine {
    fn sessions(&self) -> Vec<PeerSession> {
        [
            ("alpha", ALPHA_PIPE),
            ("beta", BETA_PIPE),
            ("main", MAIN_PIPE),
        ]
        .map(|(name, path)| PeerSession {
            name: name.into(),
            reference: String::new(),
            path: path.into(),
            kind: Some("interactive".into()),
            status: Some("idle".into()),
            cwd: String::new(),
            started_ms: 0,
            idle_notices: true,
        })
        .into()
    }

    fn own(&self) -> Option<Own> {
        Some(Own {
            name: "ws-19".into(),
            path: OWN_PIPE.into(),
        })
    }

    fn inbound(&self) -> Option<Inbound> {
        None
    }

    fn send(&self, path: &str, frame: &Value) -> Result<(), Unsent> {
        self.0.lock().unwrap().push((path.into(), frame.clone()));
        Ok(())
    }

    fn expect_idle(&self, _: &str, _: &str, _: &str) -> Result<(), &'static str> {
        Ok(())
    }

    fn forget_idle(&self, _: &str) {}

    fn expect_receipt(&self, _: &str, _: &str, _: &str) -> bool {
        true
    }

    fn forget_receipt(&self, _: &str) {}

    fn message_id(&self) -> String {
        "id".into()
    }
}

/// The main conversation in print mode, with the sub-agent `alpha` launched, which reaches the
/// Sessions of `machine`.
fn beside<'a>(memory: &'a mut Memory, machine: &Arc<Machine>) -> Actions<&'a mut Memory> {
    let mut actions = entered(memory, Entrypoint::Print);
    actions.set_peers(machine.clone());
    launch_named(&mut actions, "a", "alpha");
    actions
}

/// f12-background-and-delegated-work/56 AC2 beside /10 AC2: a sub-agent of this conversation is
/// the one its name means, also when another Session of the machine has that name. The message is
/// queued for it, and nothing goes to a Session.
#[test]
fn a_running_sub_agent_takes_its_message_beside_a_session_of_its_name() {
    let mut memory = Memory::default();
    let mut other = Memory::default();
    let machine = Arc::new(Machine::default());
    let mut actions = beside(&mut memory, &machine);
    let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
    let (answer, record) = send(&mut actions, "alpha", "MARKER.");
    assert_eq!(answer["success"], true, "{answer}");
    let message = answer["message"].as_str().unwrap();
    assert!(message.starts_with(&queued_prefix("alpha")), "{message}");
    assert_eq!(shown(&answer.to_string()).as_deref(), Some(message));
    assert_eq!(record.unwrap()["queuedForAgent"], true);
    assert!(machine.sent().is_empty());
    let requests = run_rounds(&mut worker, &cancel, 1, |_| {});
    assert_eq!(delivered(&requests[1], "MARKER").len(), 1);
}

/// f12-background-and-delegated-work/10 AC2 beside /56: a name no sub-agent has, and an address,
/// still reach their Session while a sub-agent runs, which is sent nothing.
#[test]
fn a_message_to_another_session_goes_to_it_beside_a_running_sub_agent() {
    let mut memory = Memory::default();
    let mut other = Memory::default();
    let machine = Arc::new(Machine::default());
    let mut actions = beside(&mut memory, &machine);
    let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
    let address = format!("uds:{ALPHA_PIPE}");
    for (to, pipe) in [("beta", BETA_PIPE), (address.as_str(), ALPHA_PIPE)] {
        let (answer, record) = send(&mut actions, to, "MARKER.");
        assert_eq!(answer["success"], true, "{answer}");
        assert_eq!(record, None);
        let (path, frame) = machine.sent().pop().unwrap();
        assert_eq!(path, pipe);
        assert_eq!(frame["type"], "user");
        let content = frame["message"]["content"].as_str().unwrap();
        assert!(content.contains("\nMARKER.\n"), "{content}");
        let row = shown(&answer.to_string()).unwrap();
        assert!(row.contains(" sent to "), "{row}");
    }
    assert_eq!(machine.sent().len(), 2);
    let requests = run_rounds(&mut worker, &cancel, 1, |_| {});
    assert!(delivered(&requests[1], "MARKER").is_empty());
}

/// The flag given as text asks what the boolean asks (chunk-nkgzbsyw.js `Ce`): such a send to a
/// sub-agent delivers nothing, to it or to the Session of its name.
#[test]
fn a_flag_given_as_text_still_asks_a_sub_agent_for_no_notice() {
    let mut memory = Memory::default();
    let mut other = Memory::default();
    let machine = Arc::new(Machine::default());
    let mut actions = beside(&mut memory, &machine);
    let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
    let input = json!({"to": "alpha", "message": "MARKER.", "notify_when_idle": "true"});
    let asking = call("s", "SendMessage", &input.to_string());
    let (result, _, record) = actions.run_messaging(&asking, Grant::Mode);
    let answer: Value = serde_json::from_str(&result.content).unwrap();
    assert_eq!(answer["success"], false, "{answer}");
    assert_eq!(record, None);
    assert!(machine.sent().is_empty());
    let requests = run_rounds(&mut worker, &cancel, 1, |_| {});
    assert!(delivered(&requests[1], "MARKER").is_empty());
}

/// What the refusal takes for no message is none to send either: a subscription that carries
/// white space alone sends the subscription alone.
#[test]
fn a_subscription_with_a_blank_message_sends_no_message() {
    use super::super::Check;
    let mut memory = Memory::default();
    let machine = Arc::new(Machine::default());
    let mut actions = entered(&mut memory, Entrypoint::Print);
    actions.set_peers(machine.clone());
    let input = json!({"to": "beta", "message": " \u{feff}", "notify_when_idle": true});
    let asking = call("s", "SendMessage", &input.to_string());
    assert!(matches!(actions.check(&asking), Check::Run(_)));
    let (result, _, _) = actions.run_messaging(&asking, Grant::Mode);
    let answer: Value = serde_json::from_str(&result.content).unwrap();
    assert_eq!(answer["success"], true, "{answer}");
    let sent = machine.sent();
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(sent[0].1["type"], "control");
}

/// An observer sends to no one, another Session of the machine included (chunk-nkgzbsyw.js; read
/// from source, unmeasured), though its Actions reach those Sessions as their maker's do.
#[test]
fn an_observers_send_reaches_no_session() {
    use super::super::agent::observers::Pairing;
    let mut memory = Memory::default();
    let mut other = Memory::default();
    let machine = Arc::new(Machine::default());
    let mut lead = crate::domain::agent::agent("lead", "Leads");
    lead.definition.observer = Some("w1".into());
    let agents = vec![lead, crate::domain::agent::agent("w1", "Watches")];
    let switches = agent::Switches {
        observers: true,
        ..agent::Switches::default()
    };
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    actions.enable_agents_with(&Default::default(), agents, None, switches);
    actions.set_peers(machine.clone());
    actions
        .run_as(&mut Default::default(), "lead", &Default::default())
        .unwrap();
    let (started, deliveries) = std::sync::mpsc::channel::<Arc<Pairing>>();
    let started = Mutex::new(started);
    actions.observe_with(Arc::new(move |_, observer| {
        started.lock().unwrap().send(observer).unwrap();
    }));
    let observing = actions.agents.observing.clone().unwrap();
    actions.observed_turn_begins(&Message::User("Task".into()), true);
    actions.observed_turn_ends("completed");
    let observer = deliveries.try_recv().unwrap();
    let home = || crate::domain::model::ModelRef {
        provider: "anthropic".into(),
        id: "claude-opus-5-5".into(),
    };
    let (mut worker, ..) = observer.next(&observing, &mut other, home).unwrap();
    // A teammate of the Session is no one an observer sends to either.
    let team = actions.agents.team.clone();
    let mate = Joining {
        name: "mate".into(),
        id: "amate-0123456789abcdef".into(),
        kind: "general-purpose".into(),
        description: "Mate".into(),
        prompt: "wait.".into(),
        call: "toolu_t".into(),
        run: Default::default(),
    };
    team.join(mate, Cancel::default());
    for to in ["mate", "beta", &format!("uds:{BETA_PIPE}")] {
        let (answer, _) = send(&mut worker, to, "MARKER.");
        assert_eq!(answer["success"], false, "{answer}");
        let message = answer["message"].as_str().unwrap();
        assert!(message.starts_with("Observers report via"), "{message}");
    }
    assert!(machine.sent().is_empty());
    assert_eq!(team.next("amate-0123456789abcdef"), Next::Wait);
}

/// A name is matched as the comparator does, in any letter case and without the spaces around it
/// (chunk-xs97k5af.js `me`, chunk-48dbct1s.js `ci`; read from source, unmeasured): in another
/// spelling it still means the sub-agent, which gets the message under its own name, or the main
/// conversation, and never the Session of that name.
#[test]
fn a_name_in_another_spelling_still_means_the_sub_agent() {
    let mut memory = Memory::default();
    let mut other = Memory::default();
    let machine = Arc::new(Machine::default());
    let mut actions = beside(&mut memory, &machine);
    let (mut worker, cancel) = actions.next_agent(|| &mut other).unwrap();
    for to in ["Alpha", " alpha "] {
        let (answer, _) = send(&mut actions, to, "MARKER.");
        assert!(machine.sent().is_empty(), "{to}: {answer}");
        assert_eq!(answer["success"], true, "{to}: {answer}");
        let message = answer["message"].as_str().unwrap();
        assert!(message.starts_with(&queued_prefix("alpha")), "{message}");
        assert_eq!(answer["pin"]["name"], "alpha");
    }
    let requests = run_rounds(&mut worker, &cancel, 1, |_| {});
    assert_eq!(delivered(&requests[1], "MARKER").len(), 2);
    let (answer, _) = send(&mut actions, "Main", "MARKER.");
    assert_eq!(answer["success"], false, "{answer}");
    assert!(machine.sent().is_empty());
}

/// While a sub-agent has a name, no ref and no start of the name reaches the Session of that name
/// (chunk-xs97k5af.js `be` and `Le` after chunk-z91079e9.js `tFn`; read from source, unmeasured),
/// only its address does. Another Session is still reached by its ref.
#[test]
fn a_session_of_a_sub_agents_name_is_reached_by_its_address_alone() {
    let mut memory = Memory::default();
    let machine = Arc::new(Machine::default());
    let mut actions = beside(&mut memory, &machine);
    let with_ref = |name: &str, pipe: &str| format!("{name} [{}]", local::reference(pipe));
    for to in [with_ref("alpha", ALPHA_PIPE), "alp".into()] {
        let (answer, _) = send(&mut actions, &to, "MARKER.");
        assert_eq!(answer["success"], false, "{to}: {answer}");
        let message = answer["message"].as_str().unwrap();
        assert!(message.starts_with(&unreachable(&to)), "{message}");
    }
    assert!(machine.sent().is_empty());
    let (answer, _) = send(&mut actions, &with_ref("beta", BETA_PIPE), "MARKER.");
    assert_eq!(answer["success"], true, "{answer}");
    let (answer, _) = send(&mut actions, &format!("uds:{ALPHA_PIPE}"), "MARKER.");
    assert_eq!(answer["success"], true, "{answer}");
    let paths: Vec<String> = machine.sent().into_iter().map(|(path, _)| path).collect();
    assert_eq!(paths, [BETA_PIPE, ALPHA_PIPE]);
}

/// The names of a conversation's sub-agents are one set for all of them, as the comparator's
/// registry is (chunk-xs97k5af.js `me` reads `agentNameRegistry`; read from source, unmeasured):
/// a sub-agent's send to another's name, and the main conversation's to one a sub-agent started,
/// reach that sub-agent and no Session of that name. Once the Session is left, the names are free.
#[test]
fn a_name_of_another_sub_agent_of_the_conversation_reaches_no_session() {
    let mut memory = Memory::default();
    let (mut first, mut second) = (Memory::default(), Memory::default());
    let machine = Arc::new(Machine::default());
    let mut actions = entered(&mut memory, Entrypoint::Print);
    actions.set_peers(machine.clone());
    launch_named(&mut actions, "o", "one");
    let (mut one, _cancel) = actions.next_agent(|| &mut first).unwrap();
    let id = launch_named(&mut actions, "a", "alpha");
    let (_alpha, _cancel) = actions.next_agent(|| &mut second).unwrap();
    launch_named(&mut one, "b", "beta");
    for to in ["alpha", "Alpha", id.as_str()] {
        let (answer, _) = send(&mut one, to, "MARKER.");
        assert_eq!(answer["pin"]["id"], id.as_str(), "{answer}");
    }
    let asking = json!({"to": "alpha", "message": "MARKER.", "notify_when_idle": true});
    let asking = call("s", "SendMessage", &asking.to_string());
    let (refused, _, record) = one.run_messaging(&asking, Grant::Mode);
    assert!(refused.content.contains("is a sub-agent of this session"));
    assert!(refused.content.contains("notify_when_idle") && record.is_none());
    let (answer, _) = send(&mut actions, "beta", "MARKER.");
    assert_eq!(answer["pin"]["name"], "beta", "{answer}");
    assert!(machine.sent().is_empty());
    actions.leave_session();
    for to in ["alpha", "beta"] {
        let (answer, _) = send(&mut actions, to, "MARKER.");
        assert_eq!(answer["success"], true, "{answer}");
    }
    assert_eq!(machine.sent().len(), 2);
}
