//! Shutting a teammate down by agreement (F12 R62; fixtures/background/team-shutdown-120x40.json
//! and team-shutdown-print.json), with the model's replies given directly. The refusals of an
//! input are read from the comparator (chunk-nkgzbsyw.js `validateInput`) where a recording did
//! not reach them.

use super::*;
use crate::domain::action::{Outcome, ToolResult};

const ASK: &str = r#"{"to":"alpha","message":{"type":"shutdown_request","reason":"DONE_69"}}"#;

fn answered(content: &str) -> Value {
    serde_json::from_str(content).unwrap_or_else(|error| panic!("{error}: {content}"))
}

fn approval(request: &str) -> String {
    json!({"to": "team-lead", "message":
        {"type": "shutdown_response", "request_id": request, "approve": true}})
    .to_string()
}

/// The text of the last user message of `request`, a tool result's content among it.
fn last_said(request: &Request) -> String {
    match request.messages.last() {
        Some(Message::User(prompt)) => prompt.clone(),
        Some(Message::UserBlocks(blocks)) => blocks
            .iter()
            .filter_map(|block| match block {
                Content::Text(text) => Some(text.clone()),
                Content::ToolResult(result) => Some(result.content.clone()),
                _ => None,
            })
            .collect(),
        other => panic!("{other:?}"),
    }
}

/// The request ID a shutdown request's frame in `prompt` gives.
fn requested(prompt: &str) -> Option<String> {
    let rest = prompt.split_once("\"requestId\":\"")?.1;
    Some(rest.split_once('"')?.0.to_owned())
}

/// The member names of the JSON object `frame`, in order.
fn members(frame: &Value) -> Vec<&str> {
    let frame = frame.as_object().unwrap();
    frame.keys().map(String::as_str).collect()
}

fn names(team: &Team) -> Vec<String> {
    team.members()
        .into_iter()
        .map(|member| member.name)
        .collect()
}

/// t-busy: what a teammate reads first of its waiting mail is the request to shut down, by itself.
/// After the frame comes how to answer it, in Ryuzi's words; facts: the object form, the request's
/// ID, both answers, and that a plain-text answer shuts nothing down.
#[test]
fn a_request_to_shut_down_is_read_alone_before_the_rest_of_the_mail() {
    let mut memory = Memory::default();
    let mut actions = lead(&mut memory, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let id = team.members()[0].id.clone();
    team.send(Sender::Lead, "alpha", None, "FIRST_69").unwrap();
    let answer = answered(&lead_sends(&mut actions, ASK));
    let request = answer["request_id"]
        .as_str()
        .unwrap_or_else(|| panic!("{answer}"));
    assert!(
        request.starts_with("shutdown-") && request.ends_with("@alpha"),
        "{request}"
    );
    let told = format!("Shutdown request sent to alpha. Request ID: {request}");
    assert_eq!(
        answer,
        json!({"success": true, "message": told, "request_id": request, "target": "alpha"})
    );

    team.turn_ended(&id, Ok("ALPHA-ONE"));
    let Next::Prompt(prompt) = team.next(&id) else {
        panic!("the request")
    };
    let head = "<teammate-message teammate_id=\"team-lead\">\n{\"type\":\"shutdown_request\"";
    assert!(prompt.starts_with(head), "{prompt}");
    assert!(!prompt.contains("FIRST_69"), "{prompt}");
    let frame: Value = serde_json::from_str(prompt.lines().nth(1).unwrap()).unwrap();
    assert_eq!(
        members(&frame),
        ["type", "requestId", "from", "reason", "timestamp"]
    );
    assert_eq!(
        (&frame["requestId"], &frame["from"], &frame["reason"]),
        (&json!(request), &json!("team-lead"), &json!("DONE_69"))
    );
    let hint = prompt.split_once("}\n\n").expect("how to answer").1;
    for fact in [
        "SendMessage",
        "shutdown_response",
        request,
        "\"approve\":true",
        "\"approve\": false",
        "reason",
        "plain-text",
    ] {
        assert!(hint.contains(fact), "{fact}: {hint}");
    }
    // The comparator's words on how to decline are not Ryuzi's (ADR 0025).
    assert!(!hint.contains("send the same input with"), "{hint}");
    assert!(
        matches!(team.next(&id), Next::Prompt(rest) if rest.contains("\nFIRST_69\n")),
        "the message that waited"
    );
}

/// t-approve and t-peer: an approval ends the teammate, which makes no request after it. The lead
/// is told of the approval and, in a later Turn and only while others remain, that the teammate
/// has shut down.
#[test]
fn an_approved_shutdown_ends_the_teammate_and_tells_the_lead() {
    for others in [false, true] {
        let (mut main, mut own) = (Memory::default(), Memory::default());
        let mut actions = lead(&mut main, Vec::new(), true);
        launch(&mut actions, SPAWN, Vec::new());
        if others {
            launch(
                &mut actions,
                &SPAWN.replace("\"alpha\"", "\"beta\""),
                Vec::new(),
            );
        }
        lead_sends(&mut actions, ASK);
        let team = actions.agents.team.clone();
        let mut prompts = Vec::new();
        work(&mut actions, &mut own, |request| {
            prompts.push(last_said(&request));
            Ok(match (prompts.len(), requested(prompts.last().unwrap())) {
                (1, _) => says("ALPHA-ONE"),
                (2, Some(asked)) => uses("toolu_y", "SendMessage", &approval(&asked)),
                _ => {
                    team.stop("alpha");
                    says("ALPHA-STILL")
                }
            })
        });
        assert_eq!(prompts.len(), 2, "{prompts:#?}");
        let left: &[&str] = if others { &["beta"] } else { &[] };
        assert_eq!(names(&team), left);

        let mail = team.take_mail().expect("the approval");
        let told = notices(&mail);
        let kinds: Vec<&Value> = told.iter().map(|notice| &notice["type"]).collect();
        assert_eq!(kinds, ["idle_notification", "shutdown_approved"], "{mail}");
        let approved = &told[1];
        assert_eq!(
            members(approved),
            [
                "type",
                "requestId",
                "from",
                "timestamp",
                "paneId",
                "backendType"
            ]
        );
        assert_eq!(approved["from"], "alpha");
        assert_eq!(
            approved["requestId"],
            json!(requested(&prompts[1]).unwrap())
        );
        assert_eq!(
            (&approved["paneId"], &approved["backendType"]),
            (&json!("[invalid id]"), &json!("in-process"))
        );
        assert!(
            mail.contains("teammate_id=\"alpha\" color=\"blue\">\n{\"type\":\"shutdown_approved\"")
        );
        if others {
            assert!(team.has_mail());
            let later = team.take_mail().expect("the notice of the end");
            let gone = "<teammate-message teammate_id=\"system\">\n{\"type\":\"teammate_terminated\",\"message\":\"alpha has shut down.\"}\n</teammate-message>";
            assert!(later.contains(gone), "{later}");
            let rows = format!("{:?}", mail_rows(&later).unwrap());
            for part in ["Teammate stopped (from system)", "alpha has shut down."] {
                assert!(rows.contains(part), "{part}: {rows}");
            }
            assert!(!rows.contains("Message from"), "{rows}");
        }
        assert_eq!(team.take_mail(), None);
        // The approval draws no row of its own.
        let rows = format!("{:?}", mail_rows(&mail).unwrap());
        assert!(!rows.contains("Message from"), "{rows}");
    }
}

/// t-wrong-id and t-reject: an approval needs the ID of a request the teammate was sent; a
/// rejection reaches the lead, which the screen tells in a frame.
#[test]
fn an_approval_without_its_request_is_refused_and_a_rejection_reaches_the_lead() {
    let (mut main, mut own) = (Memory::default(), Memory::default());
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let refusal = r#"{"to":"team-lead","message":{"type":"shutdown_response","request_id":"shutdown-1@nobody","approve":false,"reason":"BUSY_69"}}"#;
    let mut replies = vec![
        uses("toolu_y", "SendMessage", &approval("shutdown-1@nobody")),
        uses("toolu_n", "SendMessage", refusal),
    ]
    .into_iter();
    let mut results = Vec::new();
    work(&mut actions, &mut own, |request| {
        results.push(last_said(&request));
        Ok(replies.next().unwrap_or_else(|| {
            assert_eq!(names(&team), ["alpha"]);
            team.stop("alpha");
            says("ALPHA-STAYS")
        }))
    });
    let unknown = answered(&results[1]);
    assert_eq!(unknown["success"], false, "{unknown}");
    assert_eq!(unknown["request_id"], "shutdown-1@nobody");
    let first = "No shutdown request with that ID from your team lead has reached this session, so nothing was done and you keep running.";
    assert!(unknown["message"].as_str().unwrap().starts_with(first));
    assert_eq!(
        answered(&results[2]),
        json!({"success": true,
            "message": "Shutdown rejected. Reason: \"BUSY_69\". Continuing to work.",
            "request_id": "shutdown-1@nobody"})
    );

    let mail = team.take_mail().expect("the rejection");
    let told = notices(&mail);
    assert_eq!(told.len(), 1, "{mail}");
    assert_eq!(
        members(&told[0]),
        ["type", "requestId", "from", "reason", "timestamp"]
    );
    assert_eq!(
        (&told[0]["type"], &told[0]["from"], &told[0]["reason"]),
        (
            &json!("shutdown_rejected"),
            &json!("alpha"),
            &json!("BUSY_69")
        )
    );
    let rows = format!("{:?}", mail_rows(&mail).unwrap());
    for part in [
        "Shutdown rejected by alpha",
        "Reason: BUSY_69",
        "Teammate is still working. You can ask it to shut down again later.",
    ] {
        assert!(rows.contains(part), "{part}: {rows}");
    }
    assert!(!rows.contains("Message from"), "{rows}");
}

/// The lead's run of the SendMessage `input`.
fn run_send(actions: &mut Actions<&mut Memory>, input: &str) -> ToolResult {
    let send = call("toolu_m", "SendMessage", input);
    actions.run_messaging(&send, Grant::Mode).0
}

/// p-forms and t-forms: the lead approves nothing, which is an error; its refusal is answered and
/// delivers nothing; and to itself a request goes nowhere.
#[test]
fn the_lead_answers_no_request_of_its_own() {
    let mut memory = Memory::default();
    let mut actions = lead(&mut memory, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let id = team.members()[0].id.clone();
    let result = run_send(&mut actions, &approval("shutdown-1@alpha"));
    assert_eq!(result.outcome, Outcome::Ran(Some(true)), "{result:?}");
    let first = "Only a teammate can approve a shutdown request, and this session is not running as one. Nothing was sent.";
    assert!(result.content.starts_with(first), "{}", result.content);
    for fact in ["shutdown_request", "teammate"] {
        assert!(result.content[first.len()..].contains(fact), "{fact}");
    }
    let row = messaging::shown(&result.content).expect("the error's row");
    assert_eq!(row, format!("Error: {}", result.content));

    let long = "N".repeat(60);
    let input = json!({"to": "team-lead", "message": {"type": "shutdown_response",
        "request_id": "shutdown-1@alpha", "approve": false, "reason": long}});
    let result = run_send(&mut actions, &input.to_string());
    let cut = format!("{}\u{2026}", "N".repeat(49));
    assert_eq!(
        answered(&result.content),
        json!({"success": true,
            "message": format!("Shutdown rejected. Reason: \"{cut}\". Continuing to work."),
            "request_id": "shutdown-1@alpha"})
    );
    assert!(!team.has_mail());
    assert!(
        matches!(team.next(&id), Next::Wait),
        "nothing was delivered"
    );

    for to in ["team-lead", "main", "ghost"] {
        let input = json!({"to": to, "message": {"type": "shutdown_request"}});
        let answer = answered(&run_send(&mut actions, &input.to_string()).content);
        assert_eq!(answer["success"], false, "{to}: {answer}");
        let message = answer["message"].as_str().unwrap();
        let first = format!("No agent named '{to}' is reachable.\n");
        assert!(message.starts_with(&first), "{to}: {message}");
        let row = messaging::shown(&answer.to_string()).unwrap();
        assert_eq!(
            row,
            format!("Not sent \u{2014} no agent named '{to}' is reachable.")
        );
    }
    // A request that was sent draws no row.
    let sent = run_send(&mut actions, ASK);
    assert_eq!(messaging::shown(&sent.content), None, "{}", sent.content);
}

/// t-peer and t-forms: one teammate may ask another, or the lead, which takes no request; a
/// request another teammate sends carries no colour and no word on how to answer it.
#[test]
fn a_teammate_may_ask_another_to_shut_down() {
    let (mut main, mut own) = (Memory::default(), Memory::default());
    let mut actions = lead(&mut main, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    launch(
        &mut actions,
        &SPAWN.replace("\"alpha\"", "\"beta\""),
        Vec::new(),
    );
    let team = actions.agents.team.clone();
    let beta = team.members()[1].id.clone();
    let ask = |to: &str| json!({"to": to, "message": {"type": "shutdown_request"}}).to_string();
    let mut replies = vec![
        uses("toolu_b", "SendMessage", &ask("beta")),
        uses("toolu_l", "SendMessage", &ask("team-lead")),
    ]
    .into_iter();
    let mut results = Vec::new();
    work(&mut actions, &mut own, |request| {
        results.push(last_said(&request));
        Ok(replies.next().unwrap_or_else(|| {
            team.stop("alpha");
            says("ALPHA-ONE")
        }))
    });
    for (at, to) in [(1, "beta"), (2, "team-lead")] {
        let answer = answered(&results[at]);
        assert_eq!(
            (answer["success"] == true, &answer["target"]),
            (true, &json!(to))
        );
    }
    assert!(!team.has_mail(), "the lead takes no request");
    let Next::Prompt(prompt) = team.next(&beta) else {
        panic!("the request")
    };
    let head = "<teammate-message teammate_id=\"alpha\">\n{\"type\":\"shutdown_request\"";
    assert!(prompt.starts_with(head), "{prompt}");
    assert!(prompt.ends_with("\"}\n</teammate-message>"), "{prompt}");
    assert!(!prompt.contains("reason"), "{prompt}");
}

/// p-forms: print mode has no team, so a request to any bare name is answered as sent; a
/// sub-agent's ID reaches nobody.
#[test]
fn print_mode_answers_a_request_to_a_name_as_sent() {
    let mut memory = Memory::default();
    let mut actions = Actions::new(Policy::default(), places(), &mut memory)
        .for_client(ClientCapabilities::all(), Entrypoint::Print);
    let switches = Switches {
        teams: true,
        ..Switches::default()
    };
    actions.enable_agents_with(&Context::default(), Vec::new(), None, switches);
    for to in ["alpha", "ghost"] {
        let input = json!({"to": to, "message": {"type": "shutdown_request"}});
        let answer = answered(&run_send(&mut actions, &input.to_string()).content);
        let request = answer["request_id"]
            .as_str()
            .unwrap_or_else(|| panic!("{answer}"));
        assert!(request.ends_with(&format!("@{to}")), "{request}");
        assert_eq!(
            (answer["success"] == true, &answer["target"]),
            (true, &json!(to))
        );
    }
}

/// t-peer: only the conversations of the team send its protocol; their sub-agents do not.
#[test]
fn a_sub_agent_sends_no_protocol_message() {
    let within = r#"{"description":"Check","prompt":"Check it.","run_in_background":false}"#;
    let mut memory = Memory::default();
    let mut actions = lead(&mut memory, Vec::new(), true);
    launch(&mut actions, SPAWN, Vec::new());
    let team = actions.agents.team.clone();
    let id = team.members()[0].id.clone();
    let mut replies = vec![
        uses("toolu_s", "ToolSearch", r#"{"query":"select:SendMessage"}"#),
        uses("toolu_m", "SendMessage", ASK),
        says("CHECKED"),
    ]
    .into_iter();
    let mut results = Vec::new();
    agent::run(
        &mut actions,
        &call("toolu_c", "Agent", within),
        Grant::Mode,
        &mut |request: TurnRequest<'_>| {
            let TurnRequest::Isolated(request, Some(_), _) = request else {
                panic!("the sub-agent's request")
            };
            results.push(format!("{:?}", request.messages.last()));
            Ok(replies.next().expect("no more requests"))
        },
        &Cancel::default(),
        &mut Vec::new(),
        &mut |_, _, _| None,
    )
    .unwrap();
    let refused = "are acts of the session itself and cannot be sent by a background subagent.";
    assert!(results[2].contains(refused), "{}", results[2]);
    assert!(results[2].contains("plain text"), "{}", results[2]);
    assert!(
        matches!(team.next(&id), Next::Wait),
        "nothing was delivered"
    );
}

/// What SendMessage refuses before anything is looked up (p-forms, t-forms; chunk-nkgzbsyw.js).
#[test]
fn a_protocol_message_is_refused_where_it_does_not_belong() {
    let refused =
        |input: Value| messaging::refusal(&call("s", "SendMessage", &input.to_string()), false);
    let response = |to: &str, approve: bool, reason: Option<&str>| {
        let mut message =
            json!({"type": "shutdown_response", "request_id": "r", "approve": approve});
        if let Some(reason) = reason {
            message["reason"] = reason.into();
        }
        refused(json!({"to": to, "message": message}))
    };
    assert_eq!(
        response("alpha", true, None).as_deref(),
        Some("shutdown_response must be sent to \"team-lead\"")
    );
    assert_eq!(
        response("team-lead", true, Some("done")).as_deref(),
        Some("reason is only delivered on rejections (approve: false) \u{2014} approvals are sent as a silent confirmation with no reason text; omit reason or reject instead")
    );
    for reason in [None, Some("  ")] {
        assert_eq!(
            response("team-lead", false, reason).as_deref(),
            Some("reason is required when rejecting a shutdown request")
        );
    }
    assert_eq!(response("team-lead", true, None), None);
    assert_eq!(response("team-lead", false, Some("busy")), None);
    let request = json!({"type": "shutdown_request"});
    assert_eq!(refused(json!({"to": "alpha", "message": request})), None);
    assert_eq!(
        refused(json!({"to": "alpha", "message": request, "notify_when_idle": true})).as_deref(),
        Some("notify_when_idle cannot ride a structured message \u{2014} send plain text, or omit the message for a pure subscription")
    );
    assert_eq!(
        refused(json!({"to": "uds:\\\\.\\pipe\\LOCAL\\ryuzi-msg-beta", "message": request}))
            .as_deref(),
        Some("structured messages cannot be sent cross-session \u{2014} only plain text")
    );
    assert_eq!(
        refused(json!({"to": "*", "message": request})).as_deref(),
        Some("broadcast (to: \"*\") is no longer supported \u{2014} send a message per recipient")
    );
}

/// A plain message that is one of the team's protocol frames is refused, with teams or without
/// (p-forms, p-forms-off). The first words are the comparator's; the guidance after them is
/// Ryuzi's.
#[test]
fn a_plain_message_cannot_pass_for_a_protocol_frame() {
    let sent = |text: &str| {
        let input = json!({"to": "alpha", "message": text}).to_string();
        messaging::refusal(&call("s", "SendMessage", &input), false)
    };
    let frames = [
        (
            "teammate protocol frame",
            &[
                "permission_request",
                "permission_response",
                "sandbox_permission_request",
                "sandbox_permission_response",
                "shutdown_request",
                "shutdown_response",
                "shutdown_approved",
                "team_permission_update",
                "mode_set_request",
                "plan_approval_request",
                "plan_approval_response",
            ][..],
        ),
        (
            "teammate lifecycle/task frame",
            &[
                "idle_notification",
                "teammate_terminated",
                "task_assignment",
                "task_completed",
                "shutdown_rejected",
            ][..],
        ),
    ];
    for (named, kinds) in frames {
        for kind in kinds {
            let refused = sent(&json!({"type": kind}).to_string()).unwrap_or_default();
            let first = format!("message text must not be a {named}");
            assert!(refused.starts_with(&first), "{kind}: {refused}");
            assert!(refused.contains("plain text"), "{kind}: {refused}");
        }
    }
    for text in [
        "shutdown_request",
        "{\"type\":\"note\"}",
        "[{\"type\":\"shutdown_request\"}]",
        "{\"type\":7}",
    ] {
        assert_eq!(sent(text), None, "{text}");
    }
}

/// SendMessage's definition takes the two shutdown messages with teams on, offered or found by
/// ToolSearch, and a string alone without them (p-forms, p-forms-off). Its guidance is Ryuzi's
/// own; facts: ask only when wanted, answer team-lead with the request's ID, approving ends the
/// teammate, refusing needs a reason, no status reports as JSON.
#[test]
fn send_message_takes_shutdown_messages_with_teams_on() {
    for teams in [true, false] {
        let mut memory = Memory::default();
        let actions = lead(&mut memory, Vec::new(), teams);
        actions.judged().discovery.loaded.insert("SendMessage");
        let offered = actions.judged().offered_for(true, "");
        let send = offered
            .iter()
            .find(|tool| tool.name == "SendMessage")
            .unwrap();
        let schema: Value = serde_json::from_str(send.schema).unwrap();
        let message = &schema["properties"]["message"];
        assert_eq!(message["default"], "");
        if !teams {
            assert_eq!(message["type"], "string");
            assert!(!send.description.contains("shutdown"));
            continue;
        }
        assert_eq!(message["anyOf"][0]["type"], "string");
        let forms = message["anyOf"][1]["anyOf"].as_array().unwrap();
        let form = |at: usize| {
            let properties = forms[at]["properties"].as_object().unwrap();
            assert_eq!(forms[at]["additionalProperties"], false);
            (
                properties["type"]["const"].as_str().unwrap().to_owned(),
                properties.keys().cloned().collect::<Vec<_>>(),
                forms[at]["required"].clone(),
            )
        };
        assert_eq!(forms.len(), 2);
        assert_eq!(
            form(0),
            (
                "shutdown_request".into(),
                vec!["type".into(), "reason".into()],
                json!(["type"])
            )
        );
        assert_eq!(
            form(1),
            (
                "shutdown_response".into(),
                vec![
                    "type".into(),
                    "request_id".into(),
                    "approve".into(),
                    "reason".into()
                ],
                json!(["type", "request_id", "approve"])
            )
        );
        for fact in [
            "shutdown_request",
            "shutdown_response",
            "team-lead",
            "requestId",
            "approve",
            "ends",
            "reason",
            "only when",
            "plain text",
        ] {
            assert!(send.description.contains(fact), "{fact}");
        }
        let query = call("s", "ToolSearch", r#"{"query":"select:SendMessage"}"#);
        let found = actions
            .judged()
            .search(&query, true, "")
            .map(|found| found.text);
        assert!(found.unwrap().contains("shutdown_response"));
    }
}
