//! The client capabilities and the Session's entrypoint decide what the interactive flag decided:
//! each capability its own answer, and the entrypoint every other use (engine-session-and-turn
//! R10, the table "What the interactive flag becomes").

use super::*;

const ASKING_TOOLS: [&str; 3] = [question::SPEC.name, plan::ENTER.name, plan::SPEC.name];

fn declaring(
    memory: &mut Memory,
    capabilities: ClientCapabilities,
    entrypoint: Entrypoint,
) -> Actions<&mut Memory> {
    Actions::new(Policy::default(), places(), memory).for_client(capabilities, entrypoint)
}

fn names(tools: Vec<ToolSpec>) -> Vec<&'static str> {
    tools.into_iter().map(|tool| tool.name).collect()
}

fn only_user_question() -> ClientCapabilities {
    ClientCapabilities {
        user_question: true,
        ..ClientCapabilities::none()
    }
}

fn only_plan_approval() -> ClientCapabilities {
    ClientCapabilities {
        plan_approval: true,
        ..ClientCapabilities::none()
    }
}

fn only_permission_question() -> ClientCapabilities {
    ClientCapabilities {
        permission_question: true,
        ..ClientCapabilities::none()
    }
}

fn only_sign_in() -> ClientCapabilities {
    ClientCapabilities {
        sign_in: true,
        ..ClientCapabilities::none()
    }
}

#[test]
fn the_user_question_capability_alone_offers_ask_user_question_and_no_plan_tool() {
    let mut memory = Memory::default();
    let actions = declaring(&mut memory, only_user_question(), Entrypoint::Print);
    let listed = names(actions.listed());
    assert!(listed.contains(&question::SPEC.name), "{listed:?}");
    assert!(names(actions.offered()).contains(&question::SPEC.name));
    for plan in [plan::ENTER.name, plan::SPEC.name] {
        assert!(!listed.contains(&plan), "{plan} in {listed:?}");
        assert!(!actions.available(plan), "{plan}");
    }
}

#[test]
fn the_plan_approval_capability_alone_offers_the_plan_tools_and_no_question() {
    let mut memory = Memory::default();
    let actions = declaring(&mut memory, only_plan_approval(), Entrypoint::Print);
    let listed = names(actions.listed());
    for plan in [plan::ENTER.name, plan::SPEC.name] {
        assert!(listed.contains(&plan), "{plan} in {listed:?}");
        assert!(actions.available(plan), "{plan}");
    }
    assert!(!listed.contains(&question::SPEC.name), "{listed:?}");
    assert!(!actions.available(question::SPEC.name));
}

/// The calls a Turn asked about, run on `actions` with a Bash call that a PreToolUse hook
/// allows and whose command writes a settings file, which the policy asks about; and the result
/// the call got.
fn asked_about_settings_write(actions: &mut Actions<&mut Memory>) -> (Vec<String>, ToolResult) {
    let bash = hook_command("touch .ryuzi/settings.json");
    let mut replies = [
        reply(vec![Content::ToolUse(bash)], "tool_use"),
        reply(vec![Content::Text("Done".into())], "end_turn"),
    ]
    .into_iter();
    let mut asked = Vec::new();
    let mut result = None;
    run_with_hooks(
        actions,
        &[],
        &mut |_| Ok(replies.next().unwrap()),
        &mut |call, inquiry| {
            assert!(
                matches!(inquiry, Inquiry::Permission(_)),
                "a permission question"
            );
            asked.push(call.id.clone());
            Answer::No
        },
        &mut |step, _| {
            if let Step::Answered(_, answered, _) = step {
                result = Some(answered.clone());
            }
        },
        &Cancel::default(),
        &mut |_, _| Ok(()),
        &mut |_, _, _| {
            Some(hooks::ToolHooks {
                before: Some(Verdict::Allow(None)),
                ..Default::default()
            })
        },
        &mut 0,
    )
    .unwrap();
    (asked, result.unwrap())
}

#[test]
fn the_permission_question_capability_alone_turns_an_asking_bash_call_into_a_question() {
    let mut memory = Memory::default();
    let mut actions = declaring(&mut memory, only_permission_question(), Entrypoint::Print);
    let (asked, result) = asked_about_settings_write(&mut actions);
    assert_eq!(asked, ["b"]);
    assert_eq!(result.content, REJECTED);
}

#[test]
fn without_the_permission_question_capability_an_asking_bash_call_is_refused_unanswered() {
    let path = places().working[0].join(".ryuzi").join("settings.json");
    let unanswered = unanswered_text("Bash", &Ask::Edit(path));
    for capabilities in [
        ClientCapabilities::none(),
        only_user_question(),
        only_plan_approval(),
        only_sign_in(),
    ] {
        let mut memory = Memory::default();
        let mut actions = declaring(&mut memory, capabilities, Entrypoint::Shell);
        let (asked, result) = asked_about_settings_write(&mut actions);
        assert!(asked.is_empty(), "{capabilities:?}");
        assert_eq!(result.content, unanswered, "{capabilities:?}");
    }
}

#[test]
fn an_ordinary_policy_question_reaches_only_a_client_that_answers_permissions() {
    for (capabilities, expected) in [
        (only_permission_question(), 1),
        (ClientCapabilities::none(), 0),
        (only_user_question(), 0),
    ] {
        let mut memory = Memory::default();
        let mut actions = declaring(&mut memory, capabilities, Entrypoint::Print);
        let bash = hook_command("mkdir marker");
        let mut replies = [
            reply(vec![Content::ToolUse(bash.clone())], "tool_use"),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let mut asked = 0;
        let mut result = None;
        let turn = run_with_hooks(
            &mut actions,
            &[],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, inquiry| {
                assert!(matches!(inquiry, Inquiry::Permission(_)));
                asked += 1;
                Answer::Unanswerable
            },
            &mut |step, _| {
                if let Step::Answered(_, answer, _) = step {
                    result = Some(answer.content.clone());
                }
            },
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, _, _| None,
            &mut 0,
        )
        .unwrap();
        assert_eq!(asked, expected, "{capabilities:?}");
        assert_eq!(turn.denials, [bash]);
        assert!(result.unwrap().contains("needs approval"));
    }
}

/// A hook's ask becomes a question only where the client answers permission questions; the
/// check then forms it with Yes and No alone.
#[test]
fn a_hooks_ask_becomes_a_question_only_with_the_permission_question_capability() {
    let bash = hook_command("echo hi");
    let ask = Verdict::Ask("Check first.".into());
    for (capabilities, question) in [
        (only_permission_question(), true),
        (ClientCapabilities::none(), false),
        (only_user_question(), false),
    ] {
        let mut memory = Memory::default();
        let mut actions = declaring(&mut memory, capabilities, Entrypoint::Print);
        let judged = actions.judged().clone();
        let (check, _) = actions.check_hooked(&mut bash.clone(), &ask, judged, "");
        match question {
            true => assert!(
                matches!(&check, Check::Ask(asked) if asked.offer == Offer::Nothing),
                "{check:?}"
            ),
            false => assert!(!matches!(check, Check::Ask(_)), "{check:?}"),
        }
    }
}

/// What a Turn that starts a command in the background and then runs another sends, with every
/// request it sent.
fn background_turn(actions: &mut Actions<&mut Memory>) -> Vec<Vec<Message>> {
    let background = call(
        "t1",
        "Bash",
        r#"{"command": "echo bg", "description": "Echo in the background",
            "run_in_background": true}"#,
    );
    let foreground = call("t2", "Bash", r#"{"command": "sleep 3; echo fg"}"#);
    let mut replies = vec![
        reply(vec![Content::Text("Done.".into())], "end_turn"),
        reply(vec![Content::ToolUse(foreground)], "tool_use"),
        reply(vec![Content::ToolUse(background)], "tool_use"),
    ];
    let mut sent = Vec::new();
    run_turn(
        actions,
        &[Message::User("Run the commands.".into())],
        &mut |messages| {
            sent.push(messages.to_vec());
            Ok(replies.pop().unwrap())
        },
        &mut |_, _| panic!("nothing is asked"),
        &mut |_| {},
        &Cancel::default(),
        &mut |_| Ok(()),
    )
    .unwrap();
    sent
}

/// Every use the table gives the entrypoint follows it, not the capabilities: with all four and
/// print mode's entrypoint, Monitor and Agent are offered and refused, and a background start
/// is worded and taken up within the Turn, as on the Actions print mode builds.
#[test]
fn every_capability_with_the_print_entrypoint_behaves_as_print_mode() {
    let print_mode = |memory| Actions::new(Policy::default(), places(), memory);
    let declared =
        |memory| print_mode(memory).for_client(ClientCapabilities::all(), Entrypoint::Print);
    let without_asking = |tools: Vec<ToolSpec>| {
        let mut names = names(tools);
        names.retain(|name| !ASKING_TOOLS.contains(name));
        names
    };

    let (mut print_memory, mut declared_memory) = (Memory::default(), Memory::default());
    let mut print = print_mode(&mut print_memory);
    let mut both = declared(&mut declared_memory);
    assert!(names(print.listed()).contains(&monitor::SPEC.name));
    assert_eq!(
        without_asking(both.listed()),
        without_asking(print.listed())
    );
    assert_eq!(
        without_asking(both.offered()),
        without_asking(print.offered())
    );
    for name in [monitor::SPEC.name, agent::SPEC.name] {
        assert_eq!(both.available(name), print.available(name), "{name}");
    }
    let watch = monitor("m1", "echo READONLY");
    let agent = call(
        "a1",
        agent::SPEC.name,
        r#"{"description": "Look", "prompt": "Look around."}"#,
    );
    for call in [&watch, &agent] {
        assert_eq!(both.check(call), print.check(call), "{}", call.name);
    }
    // A deny rule for the whole Bash tool takes Monitor away with the undeclared tool's text.
    for actions in [&mut print, &mut both] {
        let rule = Rule::parse("Bash").unwrap();
        (actions.judged().policy).add(permission::Kind::Deny, rule, Source::Local);
    }
    assert_eq!(both.check(&watch), print.check(&watch));

    let launch = Launch {
        allow: vec![Rule::parse("Bash").unwrap()],
        ..Launch::default()
    };
    let allowed = |memory| Actions::new(Policy::new(&launch, &[], true), places(), memory);
    let (mut print_memory, mut declared_memory) = (Memory::default(), Memory::default());
    let mut print = allowed(&mut print_memory);
    let mut both =
        allowed(&mut declared_memory).for_client(ClientCapabilities::all(), Entrypoint::Print);
    let print_sent = background_turn(&mut print);
    assert_eq!(background_turn(&mut both), print_sent);
    assert_eq!(print_sent.len(), 3);
}

/// The shell's entrypoint keeps the shell's uses with no capability at all: Monitor among them
/// (fixtures/background/bg-monitor-tty-120x40.json, ADR 0092).
#[test]
fn the_shell_entrypoint_decides_the_uses_the_table_gives_it() {
    let mut memory = Memory::default();
    let shell = declaring(&mut memory, ClientCapabilities::none(), Entrypoint::Shell);
    assert!(names(shell.listed()).contains(&monitor::SPEC.name));
    for name in ASKING_TOOLS {
        assert!(!shell.available(name), "{name}");
    }
}

#[test]
fn interactive_declares_every_capability_and_the_shell_entrypoint() {
    let mut memory = Memory::default();
    let actions = Actions::new(Policy::default(), places(), &mut memory)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let judged = actions.judged();
    assert_eq!(judged.capabilities(), ClientCapabilities::all());
    assert_eq!(judged.entrypoint(), Entrypoint::Shell);
}

#[test]
fn actions_start_with_no_capability_and_the_print_entrypoint() {
    let mut memory = Memory::default();
    let actions = Actions::new(Policy::default(), places(), &mut memory);
    let judged = actions.judged();
    assert_eq!(judged.capabilities(), ClientCapabilities::none());
    assert_eq!(judged.entrypoint(), Entrypoint::Print);
}

/// The sign-in capability is carried and changes no Turn: no tool is offered for it, and a call
/// that asks is refused as with no capability (D24).
#[test]
fn the_sign_in_capability_is_carried_and_asks_nothing() {
    let (mut none_memory, mut sign_in_memory) = (Memory::default(), Memory::default());
    let none = declaring(
        &mut none_memory,
        ClientCapabilities::none(),
        Entrypoint::Print,
    );
    let sign_in = declaring(&mut sign_in_memory, only_sign_in(), Entrypoint::Print);
    assert_eq!(sign_in.judged().capabilities(), only_sign_in());
    assert_eq!(names(sign_in.listed()), names(none.listed()));
    assert_eq!(names(sign_in.offered()), names(none.offered()));
}
