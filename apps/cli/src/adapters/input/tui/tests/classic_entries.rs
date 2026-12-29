//! The classic renderer prints every entry of the transcript once, also when entries it has
//! already printed are replaced or taken back.

use super::background_footer::Printed;
use super::subagent_recordings::background_shell;
use super::*;

fn launch(id: &str, title: &str) -> Content {
    let input = serde_json::json!({"description": title, "prompt": format!("Work on {title}."),
        "subagent_type": "general-purpose", "run_in_background": true});
    Content::ToolUse(ToolUse {
        id: id.into(),
        name: "Agent".into(),
        input: input.as_object().unwrap().clone(),
    })
}

/// Two background sub-agents that one Turn launches in two replies, each drawn before the next
/// reply comes: the reply after them is printed, and so is what follows.
#[test]
fn the_reply_after_two_launches_is_printed() {
    let mut boot = Boot::default();
    let first = vec![launch("toolu_a", "Alpha task")];
    let turns = vec![first, vec![], vec![], vec![], vec![], text("AFTER-DONE")];
    let mut provider = anthropic().turns(turns);
    let _agents = ["Alpha", "Beta"].map(|of| provider.hold_prompt(&format!("Work on {of} task.")));
    let [second, last] = ["toolu_a", "toolu_b"].map(|of| provider.hold_prompt(of));
    let (mut shell, _record) = background_shell(&mut boot, provider);
    let mut screen = Printed::new(&mut shell);
    let agents = |shell: &Shell| shell.conversation.agent_tasks().len();
    shell.enter("Run it.");
    shell.wait(|shell| agents(shell) == 1);
    screen.draw(&mut shell);
    second.send(vec![launch("toolu_b", "Beta task")]).unwrap();
    shell.wait(|shell| agents(shell) == 2);
    screen.draw(&mut shell);
    last.send(text("BOTH-LAUNCHED")).unwrap();
    shell.wait(|shell| !shell.conversation.busy());
    screen.draw(&mut shell);
    shell.prompt("Say after.");
    screen.draw(&mut shell);
    for once in [
        "● Agent(Alpha task)",
        "● Agent(Beta task)",
        "● BOTH-LAUNCHED",
        "❯ Say after.",
        "● AFTER-DONE",
    ] {
        assert_eq!(screen.count(once), 1, "{once}: {:#?}", screen.rows);
    }
}

/// Esc takes a prompt back that is printed, and the command that waited for its Turn runs before
/// the next frame.
#[test]
fn a_command_that_waited_for_a_withdrawn_turn_is_printed() {
    let mut boot = Boot::default();
    let (mut shell, _release) = scripted(&mut boot, vec![Delta::Text("Never.".into())], None);
    let mut screen = Printed::new(&mut shell);
    shell.enter("Say hi.");
    screen.draw(&mut shell);
    shell.enter("/color red");
    screen.draw(&mut shell);
    assert_eq!(screen.count("❯ Say hi."), 1);
    shell.key(Key::Esc);
    assert_eq!(shell.composer.draft().text(), "Say hi.");
    screen.draw(&mut shell);
    assert_eq!(screen.count("❯ /color red"), 1, "{:#?}", screen.rows);
}

/// fixtures/background/classic-launches-120x40.json, classic-plan: a rejected plan stands right
/// under the change that wrote it, which is printed by then.
#[test]
fn a_rejected_plan_is_printed_under_a_printed_change() {
    let mut boot = Boot::default();
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Default::default(),
        held: None,
        files: Files::default(),
        ended: Default::default(),
    });
    let mut policy = Policy::default();
    policy.mode = Mode::Plan;
    let actions = Actions::new(policy, read_places(), effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let path = actions.plan_for_replay(Path::new(r"D:\p\profile"), false);
    let write = write_call("w", path.to_str().unwrap(), "Write the marker.");
    let exit = tool_call("x", "ExitPlanMode", serde_json::json!({}));
    let turns = vec![vec![write], vec![exit], text("AFTER-DONE")];
    let conversation = talk(chat(&[anthropic().turns(turns).shared()]))
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    let mut screen = Printed::new(&mut shell);
    shell.enter("Plan it.");
    shell.wait(|shell| shell.conversation.modal());
    screen.draw(&mut shell);
    assert_eq!(screen.count("● Updated plan"), 1, "{:#?}", screen.rows);
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    screen.draw(&mut shell);
    shell.prompt("Say after.");
    screen.draw(&mut shell);
    let rows = &screen.rows;
    let at = rows.iter().position(|row| row == "● Updated plan").unwrap();
    assert_eq!(
        rows[at + 1..at + 3],
        [
            "  ⎿ \u{a0}/plan to preview",
            "  ⎿ \u{a0}Rejected Ryuzi's plan:"
        ],
        "{rows:#?}"
    );
    for once in [
        "● Updated plan",
        "Rejected Ryuzi's plan:",
        "Write the marker.",
        "● AFTER-DONE",
    ] {
        assert_eq!(screen.count(once), 1, "{once}: {rows:#?}");
    }
}

/// What a command typed in shell mode printed goes under it, also when a command that waits for
/// nothing left its rows below it while it ran.
#[test]
fn the_output_of_a_shell_mode_command_is_printed_above_a_later_entry() {
    let mut boot = Boot::default();
    let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let held = Some(("wait", release.clone()));
    let (mut shell, record) = tool_shell(&mut boot, vec![text("Seen.")], allow_bash(), held);
    let mut screen = Printed::new(&mut shell);
    shell.key(Key::Char('!'));
    shell.enter("wait");
    shell.wait(|_| record.ran().len() == 1);
    screen.draw(&mut shell);
    shell
        .transcript
        .push(Entry::Notice("Told meanwhile.".into()));
    screen.draw(&mut shell);
    release.store(true, std::sync::atomic::Ordering::SeqCst);
    shell.wait(|shell| !shell.conversation.busy());
    screen.draw(&mut shell);
    let rows = &screen.rows;
    assert_eq!(screen.count("! wait"), 1, "{rows:#?}");
    let at = rows.iter().position(|row| row == "! wait").unwrap();
    let Entry::Shell { result, .. } = &shell.transcript[0] else {
        panic!("{:#?}", shell.transcript)
    };
    assert_eq!(
        rows[at + 1],
        format!("  ⎿ \u{a0}{}", result[0]),
        "{rows:#?}"
    );
    assert_eq!(screen.count("Told meanwhile."), 1, "{rows:#?}");
}
