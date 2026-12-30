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
    let path = actions.plan_for_replay(Path::new(fixture_path!("profile")), false);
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

/// A shell on the classic renderer, where the command `held`, typed in shell mode, runs until the
/// flag is set and then prints `HELD-OUT`.
fn holding<'a>(
    boot: &'a mut Boot,
    held: &'static str,
) -> (Shell<'a>, Printed, Arc<std::sync::atomic::AtomicBool>) {
    let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let places = Places {
        working: vec![PathBuf::from(fixture_path!("ws"))],
        home: None,
    };
    let (mut shell, record) = tool_shell_in(
        boot,
        vec![text("Seen."), text("Seen too.")],
        allow_bash(),
        Some((held, release.clone())),
        places,
        vec![(held.into(), b"HELD-OUT\n".to_vec())],
    );
    let mut screen = Printed::new(&mut shell);
    shell.enter(&format!("!{held}"));
    shell.wait(|_| record.ran().len() == 1);
    screen.draw(&mut shell);
    (shell, screen, release)
}

/// The rows of `screen` that hold one of `of`, in order.
fn in_order<'a>(screen: &'a Printed, of: &[&str]) -> Vec<&'a str> {
    let rows = screen.rows.iter().map(String::as_str);
    rows.filter(|row| of.iter().any(|of| row.contains(of)))
        .collect()
}

/// More comes in under a command typed in shell mode than the screen holds: the command waits for
/// its output all the same, and everything is printed once and in order.
#[test]
fn a_shell_mode_command_waits_for_its_output_above_more_than_the_screen_holds() {
    let mut boot = Boot::default();
    let (mut shell, mut screen, release) = holding(&mut boot, "wait");
    let told: Vec<_> = (10..50).map(|n| format!("Told {n}.")).collect();
    for told in &told {
        shell.transcript.push(Entry::Notice(told.clone()));
        screen.draw(&mut shell);
        assert_eq!(screen.count(told), 1, "{:#?}", screen.rows);
    }
    release.store(true, std::sync::atomic::Ordering::SeqCst);
    shell.wait(|shell| !shell.conversation.busy());
    screen.draw(&mut shell);
    let told: Vec<_> = told.iter().map(|told| format!("∷ {told}")).collect();
    let mut expected = vec!["! wait", "  ⎿ \u{a0}HELD-OUT"];
    expected.extend(told.iter().map(|told| &told[..]));
    expected.push("● Seen.");
    let all = ["! wait", "Running…", "HELD-OUT", "Told ", "Seen."];
    assert_eq!(in_order(&screen, &all), expected);
}

/// The same for a command that is itself taller than the screen.
#[test]
fn a_shell_mode_command_taller_than_the_screen_is_printed_with_its_output() {
    const TALL: &str =
        "a\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\
                        \na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na\na";
    let mut boot = Boot::default();
    let (mut shell, mut screen, release) = holding(&mut boot, TALL);
    release.store(true, std::sync::atomic::Ordering::SeqCst);
    shell.wait(|shell| !shell.conversation.busy());
    screen.draw(&mut shell);
    let all = ["! a", "Running…", "HELD-OUT", "Seen."];
    assert_eq!(
        in_order(&screen, &all),
        ["! a", "  ⎿ \u{a0}HELD-OUT", "● Seen."]
    );
}

/// Esc takes a running command off the screen; what came in under it stays, once. The next command
/// waits for the first, and each has its own output.
#[test]
fn a_stopped_and_a_second_shell_mode_command_leave_every_other_entry() {
    let mut boot = Boot::default();
    let (mut shell, mut screen, _release) = holding(&mut boot, "wait");
    let told: Vec<_> = (10..50).map(|n| format!("∷ Told {n}.")).collect();
    for told in &told {
        let told = told.trim_start_matches("∷ ").to_owned();
        shell.transcript.push(Entry::Notice(told));
        screen.draw(&mut shell);
    }
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    screen.draw(&mut shell);
    // Only the draft holds the command now.
    assert_eq!(in_order(&screen, &["! wait", "Running…"]), [""; 0]);
    assert_eq!(shell.composer.draft().text(), "wait");
    assert_eq!(in_order(&screen, &["Told "]), told);

    let mut boot = Boot::default();
    let (mut shell, mut screen, release) = holding(&mut boot, "wait");
    shell.enter("!cat missing.txt");
    screen.draw(&mut shell);
    shell.transcript.push(Entry::Notice("Told.".into()));
    screen.draw(&mut shell);
    release.store(true, std::sync::atomic::Ordering::SeqCst);
    shell.wait(|shell| !shell.conversation.busy() && shell.queue.is_empty());
    screen.draw(&mut shell);
    let all = [
        "! ",
        "Running…",
        "HELD-OUT",
        "Told.",
        "No such file",
        "Seen",
    ];
    assert_eq!(
        in_order(&screen, &all),
        [
            "! wait",
            "  ⎿ \u{a0}HELD-OUT",
            "∷ Told.",
            "● Seen.",
            "! cat missing.txt",
            "  ⎿ \u{a0}cat: missing.txt: No such file or directory",
            "● Seen too."
        ]
    );
}

/// The error of a missing tool joins any call's rows above it, not only a change's: under rows that
/// are printed it is printed too, once.
#[test]
fn a_missing_tools_error_is_printed_under_every_printed_call() {
    let rows = || vec!["● Monitor(m)".to_owned(), "  ⎿ \u{a0}Started".to_owned()];
    let failed = Entry::FileError {
        rows: rows(),
        path: "a.txt".into(),
        lines: None,
        error: "Error".into(),
    };
    for entry in [Entry::Rows(rows()), Entry::SuccessfulCall(rows()), failed] {
        let mut boot = Boot::default();
        let (mut shell, _) = history_shell(&mut boot, false);
        shell.transcript = vec![entry].into();
        let mut screen = Printed::new(&mut shell);
        screen.draw(&mut shell);
        for tool in ["MultiEdit", "NotebookRead"] {
            let (Entry::Rows(rows) | Entry::SuccessfulCall(rows) | Entry::FileError { rows, .. }) =
                &mut shell.transcript[0]
            else {
                unreachable!("the call")
            };
            rows.push(format!("  ⎿ \u{a0}No such tool: {tool}"));
            screen.redraw(&mut shell);
        }
        shell.transcript.push(Entry::Notice("Below.".into()));
        screen.redraw(&mut shell);
        assert_eq!(
            screen.rows[..6],
            [
                "● Monitor(m)",
                "  ⎿ \u{a0}Started",
                "  ⎿ \u{a0}No such tool: MultiEdit",
                "  ⎿ \u{a0}No such tool: NotebookRead",
                "",
                "∷ Below."
            ],
            "{:#?}",
            shell.transcript
        );
    }
}

/// A hook refuses a prompt that is printed: why stands under it.
#[test]
fn why_a_printed_prompt_was_refused_is_printed() {
    let scratch = Scratch::new("classic-refused-prompt");
    let mut boot = Boot::default();
    let hook = "while ! test -e go; do sleep 0.05; done; echo REFUSED >&2; exit 2";
    let hooks = serde_json::json!({"UserPromptSubmit": [lifecycle_hooks::group(hook)]});
    let (mut shell, _record) = lifecycle_hooks::lifecycle(&mut boot, &scratch, hooks, vec![]);
    let mut screen = Printed::new(&mut shell);
    shell.enter("Keep this.");
    screen.draw(&mut shell);
    assert_eq!(screen.count("❯ Keep this."), 1, "{:#?}", screen.rows);
    std::fs::write(scratch.0.join("go"), "").unwrap();
    shell.wait(|shell| !shell.conversation.busy());
    screen.draw(&mut shell);
    assert_eq!(screen.count("REFUSED"), 1, "{:#?}", screen.rows);
}

/// A refused key stands under the prompt it was sent with, which is printed by then, and below
/// everything that is printed under that prompt.
#[test]
fn a_refused_key_is_printed_under_the_printed_prompt() {
    for below in [false, true] {
        let error = TurnError::Answered(Box::new(Answer {
            status: 401,
            message: "invalid x-api-key".into(),
            ..Default::default()
        }));
        let mut boot = Boot::default();
        let (mut shell, gate) = scripted(&mut boot, vec![], Some(error));
        let mut screen = Printed::new(&mut shell);
        shell.enter("Say hi.");
        screen.draw(&mut shell);
        if below {
            shell.transcript.push(Entry::Notice("Told.".into()));
            screen.draw(&mut shell);
        }
        drop(gate);
        shell.wait(|shell| !shell.conversation.busy());
        screen.draw(&mut shell);
        shell.transcript.push(Entry::Notice("Later.".into()));
        screen.draw(&mut shell);
        let key = "Invalid API key · Fix external API key";
        let expected: &[&str] = match below {
            false => &["❯ Say hi.", &format!("  ⎿ \u{a0}{key}"), "", "∷ Later."],
            true => &[
                "❯ Say hi.",
                "",
                "∷ Told.",
                "",
                &format!("∷ {key}"),
                "",
                "∷ Later.",
            ],
        };
        assert_eq!(screen.rows[..expected.len()], *expected);
    }
}

/// A call that did not run stands on the row of the thinking before it, which is printed by then
/// when both do not fit above the question that was open.
#[test]
fn a_call_that_did_not_run_is_printed_under_the_printed_thinking() {
    let mut boot = Boot::default();
    let (mut shell, _release) = scripted(&mut boot, vec![], None);
    let mut screen = Printed::new(&mut shell);
    let thought = grouped::Folded::thought("Hm.".into(), Duration::from_secs(2));
    shell.transcript.push(Entry::Group(vec![thought]));
    screen.draw(&mut shell);
    assert_eq!(screen.count("Thought for 2s"), 1, "{:#?}", screen.rows);
    let rows = vec!["● Update(a.txt)".into(), "  ⎿ Refused.".into()];
    let Some(Entry::Group(members)) = shell.transcript.last_mut() else {
        panic!("the group is the last entry");
    };
    members.push(grouped::Folded::not_run("toolu_a", rows, None));
    screen.draw(&mut shell);
    shell.transcript.push(Entry::Notice("Later.".into()));
    screen.draw(&mut shell);
    let marks = ["Thought for 2s", "● Update(a.txt)", "⎿ Refused.", "Later."];
    for once in marks {
        assert_eq!(screen.count(once), 1, "{once}: {:#?}", screen.rows);
    }
}
