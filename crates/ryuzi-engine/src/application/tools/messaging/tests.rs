use super::super::tests::{call, places, Memory};
use super::super::{agent, Cancel, Policy};
use super::*;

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
        ended: None,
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
    let text = answer(&listed, &send, true);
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
    let text = answer(&listed, &send, false);
    assert!(
        !text.contains("ListAgents") && text.contains("agent ID"),
        "{text}"
    );
}

/// The lookup finds a sub-agent by its agent ID or by its call's name, the latest launch first.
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
    assert!(lookup(&agents, "Alpha").is_none());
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
    let (result, _) = actions.run_messaging(&send("nobody"), Grant::Mode);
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
