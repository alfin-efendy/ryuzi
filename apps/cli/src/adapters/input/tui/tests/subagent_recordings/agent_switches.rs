//! The background switches and the shell's sub-agents (F12 R34): with
//! RYUZI_DISABLE_BACKGROUND_TASKS every sub-agent runs within its call, and with
//! RYUZI_AUTO_BACKGROUND_TASKS one in the foreground goes on in the background after the delay.
//! The recorded cases are those of fixtures/background/agent-switches-120x40.json and, for the
//! keys on the sub-agent's row and in its view, agent-switch-rows-120x40.json.

use super::shell_offer::{answer, assert_row, offered, rows};
use super::*;

/// The recorded case `name`.
fn case(name: &str) -> Value {
    let fixtures = [
        include_str!(
            "../../../../../../../../tests/fixtures/background/agent-switches-120x40.json"
        ),
        include_str!(
            "../../../../../../../../tests/fixtures/background/agent-switch-rows-120x40.json"
        ),
    ];
    let mut launches = fixtures.into_iter().flat_map(|fixture| {
        let fixture: Value = serde_json::from_str(fixture).unwrap();
        fixture["launches"].as_array().unwrap().clone()
    });
    let case = launches.find(|launch| launch["case"] == name);
    case.unwrap_or_else(|| panic!("no case {name}"))
}

/// The switches the recorded case sets, by the names Ryuzi gives them.
fn switches(case: &Value) -> Switches {
    let ours = |name: &str| {
        let name = name.replacen("CLAUDE_CODE", "RYUZI", 1);
        name.replacen("CLAUDE", "RYUZI", 1)
    };
    Switches::from_env(|name| {
        let mut set = case["env"].as_object().unwrap().iter();
        let (_, value) = set.find(|(recorded, _)| ours(recorded) == name)?;
        value.as_str().map(str::to_owned)
    })
}

/// A shell with the switches of `case`, whose Provider answers with its queues, and the sender
/// of the sub-agent's first reply.
fn started<'a>(boot: &'a mut Boot, case: &Value) -> (Shell<'a>, ToolRecord, Sender<Vec<Content>>) {
    let mut turns = vec![text("HELLO_DONE"), queued(called(case)), vec![]];
    turns.push(text("CHILD_REPORT"));
    turns.extend(vec![text("CALL_DONE"); 4]);
    let mut provider = anthropic().turns(turns);
    // Each recorded reply's.
    (provider.input_tokens, provider.output_tokens) = (12, 5);
    let release = provider.hold_prompt(called(case)["input"]["prompt"].as_str().unwrap());
    let setup = Setup {
        policy: allow_bash(),
        switches: switches(case),
        ..Setup::default()
    };
    let (mut shell, record) = background_shell_from(boot, provider, setup);
    shell.prompt("Say hello.");
    (shell, record, release)
}

/// The recorded Agent call.
fn called(case: &Value) -> &Value {
    &case["queue"][1]["queuedToolUse"]
}

/// F12 R34, AC2: with the disable switch neither tool offers run_in_background, and the members
/// the Agent tool has are the recorded ones.
#[test]
fn the_shell_offers_no_background_member_with_the_disable_switch() {
    for (name, bash_offers) in [("offer-base", true), ("offer-disable", false)] {
        let case = case(name);
        let setup = Setup {
            switches: switches(&case),
            ..Setup::default()
        };
        let mut boot = Boot::default();
        let provider = anthropic().turns(vec![text("HELLO_DONE")]);
        let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
        shell.prompt("Say hello.");
        let request = &record.provider.requests()[0];
        let members = |schema: &Value| -> Vec<String> {
            let members = schema["properties"].as_object().unwrap();
            members.keys().cloned().collect()
        };
        let (description, schema) = offered(request);
        let recorded = &case["offer"]["Agent"];
        let expected: Vec<String> = serde_json::from_value(recorded["properties"].clone()).unwrap();
        assert_eq!(members(&schema), expected, "{name}");
        let named = description.contains("run_in_background");
        assert_eq!(named, recorded["namesRunInBackground"], "{description}");

        let bash = request.tools.iter().find(|tool| tool.name == "Bash");
        let bash = bash.expect("the Bash tool");
        let schema: Value = serde_json::from_str(bash.schema).unwrap();
        let recorded = &case["offer"]["Bash"];
        assert_eq!(recorded["namesRunInBackground"], bash_offers);
        let member = "run_in_background".to_owned();
        assert_eq!(members(&schema).contains(&member), bash_offers, "{name}");
        let named = bash.description.contains("run_in_background");
        assert!(bash_offers || !named, "{}", bash.description);
    }
}

/// F12 R34, AC2: with the disable switch a sub-agent runs within its call, one whose call asks
/// for the background and a fork too: the call is answered with the hand-back, its row ends as
/// done, and no notification follows. While it runs, the footer lists it.
#[test]
fn every_sub_agent_of_the_shell_runs_within_its_call_with_the_disable_switch() {
    for name in ["disable-agent", "disable-agent-bg", "disable-fork"] {
        let case = case(name);
        assert_eq!(case["notices"].as_array().unwrap().len(), 0);
        let mut boot = Boot::default();
        let (mut shell, record, release) = started(&mut boot, &case);
        shell.enter("Delegate it.");
        shell.wait(|_| record.provider.requests().len() == 3);
        assert!(shell.conversation.busy(), "{name}: the call answered");
        assert_listed(&mut shell, &case);
        let hint = |rows: &[String]| rows.iter().any(|row| row.contains("ctrl+b"));
        assert!(!hint(&rows(&case, "running")) && !hint(&shell.screen()));

        release
            .send(queued(&case["childQueue"][0]["queuedToolUse"]))
            .unwrap();
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() >= 5);
        for _ in 0..5 {
            shell.tick(Instant::now());
        }
        assert!(!shell.conversation.busy(), "{name}: a notification");
        assert_eq!(shell.conversation.agent_count(), 0, "{name}");
        let requests = record.provider.requests();
        assert_eq!(requests.len(), case["requests"].as_array().unwrap().len());
        let id = called(&case)["id"].as_str().unwrap();
        // A fork's own requests carry a result of the call too.
        let (result, error) = answer(&requests[4..], id);
        let mut results = case["results"].as_array().unwrap().iter();
        let recorded = results.find(|r| r["toolUseId"] == id).unwrap();
        assert_eq!(recorded["handBack"][0], "  CHILD_REPORT");
        assert!(!error && result.contains("  CHILD_REPORT\n"), "{result}");
        let titled = match name {
            "disable-fork" => "● fork(",
            _ => "● Agent(",
        };
        assert_row(&shell, &case, "late", titled);
        assert_row(&shell, &case, "late", "● CALL_DONE");
        let done = |rows: &[String]| {
            rows.iter()
                .any(|row| row.contains("Done (1 tool use · 17 tokens"))
        };
        assert!(done(&rows(&case, "late")));
        assert!(done(&shell.screen()), "{name}: {:#?}", shell.screen());
        let finished = |rows: &[String]| rows.iter().any(|row| row.contains(" finished · "));
        assert!(!finished(&rows(&case, "late")) && !finished(&shell.screen()));
        assert!(starting(&rows(&case, "late"), "  ◯ ").is_empty());
        assert!(starting(&shell.screen(), "  ◯ ").is_empty(), "{name}");
    }
}

/// F12 R34, AC2: with the disable switch a Bash call that asks for the background is refused as
/// one with a member the tool does not have.
#[test]
fn the_shell_refuses_a_background_command_with_the_disable_switch() {
    let case = case("disable-bash-bg");
    let turns = vec![queued(called(&case)), text("CALL_DONE")];
    let setup = Setup {
        policy: allow_bash(),
        switches: switches(&case),
        ..Setup::default()
    };
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell_from(&mut boot, anthropic().turns(turns), setup);
    shell.prompt("Delegate it.");
    let id = called(&case)["id"].as_str().unwrap();
    let (refused, error) = answer(&record.provider.requests(), id);
    assert!(error);
    assert_eq!(refused, case["results"][0]["content"].as_str().unwrap());
    assert!(record.ran.lock().unwrap().is_empty());
}

/// F12 R34, AC2: with the disable switch a running command shows no Ctrl+B hint, and the key moves
/// nothing.
#[test]
fn ctrl_b_moves_no_command_with_the_disable_switch() {
    let case = case("disable-bash-key");
    let command = called(&case);
    for (set, moves) in [(Switches::default(), true), (switches(&case), false)] {
        let setup = Setup {
            policy: allow_bash(),
            switches: set,
            ..Setup::default()
        };
        let provider = anthropic().turns(vec![queued(command), text("CALL_DONE")]);
        let mut boot = Boot::default();
        let (mut shell, _record) = background_shell_from(&mut boot, provider, setup);
        let steps = shell.conversation.hold_steps();
        shell.enter("Delegate it.");
        let running = at_step(&steps, ToolStep::Running);
        let (cancel, _) = shell.conversation.turn_control();
        *cancel.foreground() = Some(tools::bash::Foreground {
            call: command["id"].as_str().unwrap().to_owned(),
            started: Instant::now() - Duration::from_secs(8),
            lines: 2,
            requested: None,
        });
        shell.tick(Instant::now());
        let screen = shell.screen();
        let row = |rows: &[String], part: &str| rows.iter().any(|row| row.contains(part));
        assert!(row(&screen, " · 8s") && row(&rows(&case, "running"), " · 8s"));
        assert!(!row(&rows(&case, "running"), "ctrl+b"));
        // The key is armed once the hint is drawn.
        let hinted =
            row(&screen, "(ctrl+b to run in background)") && shell.conversation.move_drawn();
        assert_eq!(hinted, moves);
        shell.key(Key::CtrlB);
        let moved = shell
            .conversation
            .finish_move(tools::bash::AfterMove::Continue);
        assert_eq!(moved, moves);
        drop(steps);
        running.send(()).unwrap();
        shell.wait(|shell| !shell.conversation.busy());
    }
}

/// A shell with the switches of `case`, on `clock`, whose main conversation delegates and says
/// CALL_DONE and MAIN_AFTER, and the sender of the sub-agent's first reply. A reply after its
/// first is one of `child`.
fn waiting<'a>(
    boot: &'a mut Boot,
    case: &Value,
    clock: &Arc<Stepped>,
    after: Vec<Vec<Content>>,
) -> (Shell<'a>, ToolRecord, Sender<Vec<Content>>) {
    let mut turns = vec![text("HELLO_DONE"), queued(called(case)), vec![]];
    turns.extend(after);
    let mut provider = anthropic().turns(turns);
    // Each recorded reply's.
    (provider.input_tokens, provider.output_tokens) = (12, 5);
    let release = provider.hold_prompt(called(case)["input"]["prompt"].as_str().unwrap());
    let setup = Setup {
        policy: allow_bash(),
        switches: switches(case),
        pace: Some(clock.clone()),
        ..Setup::default()
    };
    let (mut shell, record) = background_shell_from(boot, provider, setup);
    shell.prompt("Say hello.");
    shell.enter("Delegate it.");
    shell.wait(|_| record.provider.requests().len() == 3);
    (shell, record, release)
}

/// The rows of `rows` that start with `start`.
fn starting<'a>(rows: &'a [String], start: &str) -> Vec<&'a String> {
    rows.iter().filter(|row| row.starts_with(start)).collect()
}

/// The footer comes to list the sub-agent that runs within its call, by its type and description
/// as recorded.
fn assert_listed(shell: &mut Shell<'_>, case: &Value) {
    let recorded = rows(case, "running");
    let [recorded] = starting(&recorded, "  ◯ ")[..] else {
        panic!("no such row: {recorded:#?}");
    };
    let (row, _) = recorded.split_once("{pad").unwrap();
    shell.wait(|shell| starting(&shell.screen(), row).len() == 1);
}

/// F12 R34, AC3: with the automatic switch the call waits for its foreground sub-agent for two
/// minutes and not longer. Then the sub-agent goes on in the background: the call is answered as a
/// launch is, its row becomes a background agent's, the footer goes on listing the agent, and its
/// end is told once, in a Turn of its own.
#[test]
fn a_foreground_sub_agent_goes_on_in_the_background_after_two_minutes() {
    let case = case("auto-agent");
    let clock = Stepped::new();
    let mut boot = Boot::default();
    let after = vec![text("CALL_DONE"), text("MAIN_AFTER"), text("MORE")];
    let (mut shell, record, release) = waiting(&mut boot, &case, &clock, after);
    let footer = "  ◯ general-purpose  Side task";
    shell.wait(|s| s.screen()[39].starts_with(footer));
    assert_eq!(starting(&rows(&case, "before"), footer).len(), 1);
    clock.advance(Duration::from_millis(119_900));
    // Longer than the call takes to look at the clock.
    for _ in 0..30 {
        shell.tick(Instant::now());
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(record.provider.requests().len(), 3);
    assert!(shell.conversation.busy());
    // The question at exit lists what runs in the background, not what a call waits for
    // (exit-dialog-kinds-120x40.json, agent-front).
    let asks = |shell: &mut Shell| {
        let asked = background_exit::Asked::ByKey;
        shell.conversation.ask_background_exit(asked, None)
    };
    assert!(!asks(&mut shell));
    let titled = "● Agent(Side task)";
    let backgrounded = "  ⎿ \u{a0}Backgrounded agent (↓ to manage · ctrl+o to expand)";
    assert!(starting(&shell.screen(), "  ⎿ \u{a0}Backgrounded").is_empty());

    clock.advance(Duration::from_millis(100));
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
    let id = called(&case)["id"].as_str().unwrap();
    let (result, error) = answer(&record.provider.requests(), id);
    let mut results = case["results"].as_array().unwrap().iter();
    let recorded = results.find(|r| r["toolUseId"] == id).unwrap();
    assert!(!error && result.starts_with(recorded["firstWords"].as_str().unwrap()));
    for row in [
        titled,
        backgrounded,
        "● CALL_DONE",
        "✻ Waiting for 1 background agent",
    ] {
        assert_row(&shell, &case, "call", row);
    }
    assert!(shell.screen()[39].starts_with(footer));
    assert_eq!(shell.conversation.agent_count(), 1);
    assert!(asks(&mut shell));
    shell.key(Key::Esc);

    release.send(text("CHILD_REPORT")).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 5, "its end is told once");
    let Some(Message::User(notice)) = requests[4].messages.last() else {
        panic!("no notification: {:#?}", requests[4].messages);
    };
    for part in [
        format!("<tool-use-id>{id}</tool-use-id>"),
        "<status>completed</status>".to_owned(),
        "<result>CHILD_REPORT</result>".to_owned(),
    ] {
        let recorded = case["notices"][0]["text"].as_str().unwrap();
        assert!(recorded.contains(&part) && notice.contains(&part), "{part}");
    }
    for row in [titled, backgrounded, "● CALL_DONE", "● MAIN_AFTER"] {
        assert_row(&shell, &case, "ended", row);
    }
    let finished = "● Agent \"Side task\" finished · ";
    assert_eq!(starting(&rows(&case, "ended"), finished).len(), 1);
    assert_eq!(starting(&shell.screen(), finished).len(), 1);
    assert_eq!(shell.conversation.agent_count(), 0);
}

/// F12 R34, AC3: a sub-agent that ends before the two minutes are over ended within its call, as
/// without the switch: its rows, the hand-back, no notification and nothing in the footer. While
/// it runs, its row shows its last call.
#[test]
fn a_foreground_sub_agent_that_ends_in_time_stays_within_its_call() {
    let case = case("auto-short");
    let clock = Stepped::new();
    let mut boot = Boot::default();
    let after = vec![text("CHILD_REPORT"), text("CALL_DONE"), text("MORE")];
    let (mut shell, record, release) = waiting(&mut boot, &case, &clock, after);
    clock.advance(Duration::from_secs(119));
    let look = &case["childQueue"][0]["queuedToolUse"];
    release.send(queued(look)).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    clock.advance(Duration::from_secs(60));
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 5, "no notification follows");
    let (result, error) = answer(&requests, called(&case)["id"].as_str().unwrap());
    assert!(!error && result.contains("  CHILD_REPORT\n"), "{result}");
    assert_eq!(case["notices"].as_array().unwrap().len(), 0);
    for row in ["● Agent(Side task)", "● CALL_DONE"] {
        assert_row(&shell, &case, "ended", row);
    }
    let done = "  ⎿ \u{a0}Done (1 tool use · 17 tokens";
    assert_eq!(starting(&rows(&case, "ended"), done).len(), 1);
    let screen = shell.screen();
    assert_eq!(starting(&screen, done).len(), 1, "{screen:#?}");
    assert!(starting(&screen, "  ◯ ").is_empty(), "{screen:#?}");
    assert_eq!(shell.conversation.agent_count(), 0);
}

/// F12 R34, AC3: without the automatic switch, and with both switches, the two minutes change
/// nothing: the sub-agent stays within its call.
#[test]
fn a_foreground_sub_agent_never_moves_without_the_switch_or_with_both() {
    for name in ["auto-base", "auto-both"] {
        let case = case(name);
        let clock = Stepped::new();
        let mut boot = Boot::default();
        let after = vec![text("CALL_DONE"), text("MORE")];
        let (mut shell, record, release) = waiting(&mut boot, &case, &clock, after);
        assert_listed(&mut shell, &case);
        clock.advance(Duration::from_secs(130));
        for _ in 0..30 {
            shell.tick(Instant::now());
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(record.provider.requests().len(), 3, "{name}");
        release.send(text("CHILD_REPORT")).unwrap();
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
        let id = called(&case)["id"].as_str().unwrap();
        let (result, _) = answer(&record.provider.requests(), id);
        assert!(result.contains("  CHILD_REPORT\n"), "{name}: {result}");
        assert_eq!(case["notices"].as_array().unwrap().len(), 0, "{name}");
        let moved = |rows: &[String]| rows.iter().any(|row| row.contains("Backgrounded agent"));
        assert!(!moved(&rows(&case, "ended")) && !moved(&shell.screen()));
    }
}

/// Esc while the call waits stops the Turn and the sub-agent with it, which nothing tells later.
#[test]
fn escape_stops_a_sub_agent_its_call_waits_for() {
    let case = case("auto-agent");
    let clock = Stepped::new();
    let mut boot = Boot::default();
    let after = vec![text("MORE"), text("MORE")];
    let (mut shell, record, _release) = waiting(&mut boot, &case, &clock, after);
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy() && s.conversation.agent_count() == 0);
    clock.advance(Duration::from_secs(130));
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    assert!(!shell.conversation.busy());
    assert_eq!(record.provider.requests().len(), 3);
    let screen = shell.screen();
    assert!(starting(&screen, "  ◯ ").is_empty(), "{screen:#?}");
}

/// The shell where a call with run_in_background false waits for its sub-agent.
fn within() -> Setup {
    Setup {
        policy: allow_bash(),
        switches: Switches {
            fork: Fork::Off,
            ..Switches::default()
        },
        ..Setup::default()
    }
}

/// A message resumes a sub-agent that ended within its call. Its next run is a background one,
/// whose end a Turn of its own tells, and which leaves no sub-agent running behind.
#[test]
fn a_message_resumes_a_sub_agent_that_ended_within_its_call() {
    let case = case("auto-base");
    let mut turns = vec![queued(called(&case)), text("CHILD_REPORT")];
    turns.extend([text("CALL_DONE"), vec![], text("SENT")]);
    turns.extend([vec![], text("TOLD")]);
    let mut provider = anthropic().turns(turns);
    let send = provider.hold_prompt("Go on.");
    let resumed = provider.hold_prompt(ROW_MESSAGE);
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell_from(&mut boot, provider, within());
    shell.prompt("Delegate it.");
    let id = called(&case)["id"].as_str().unwrap();
    let (result, _) = answer(&record.provider.requests(), id);
    let agent = regex::Regex::new(r"agentId: (\w+)").unwrap();
    let agent = agent.captures(&result).unwrap()[1].to_owned();
    let message = serde_json::json!({"to": agent, "message": "MARKER_ROW: read it again."});
    send.send(vec![tool_call("toolu_send", "SendMessage", message)])
        .unwrap();
    shell.enter("Go on.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 6);
    resumed.send(text("REPORT_TWO")).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 7);
    let requests = record.provider.requests();
    let Some(Message::User(notice)) = requests[6].messages.last() else {
        panic!("no notification: {:#?}", requests[6].messages);
    };
    assert!(notice.contains("<result>REPORT_TWO</result>"), "{notice}");
    assert_eq!(shell.conversation.agent_count(), 0);
    let screen = shell.screen();
    assert!(starting(&screen, "  ◯ ").is_empty(), "{screen:#?}");
}

/// A sub-agent whose call waits for it waits for its own background sub-agent in turn: the call
/// hands back what it says once that one has told it its end, which nobody else is told.
#[test]
fn a_waiting_sub_agent_waits_for_its_own_background_sub_agent() {
    let case = case("auto-base");
    let below = serde_json::json!({"description": "Below", "prompt": "BELOW: report."});
    let mut turns = vec![queued(called(&case))];
    turns.push(vec![tool_call("toolu_nested", "Agent", below)]);
    turns.extend([vec![], vec![], text("CHILD_REPORT"), text("CALL_DONE")]);
    let mut provider = anthropic().turns(turns);
    let nested = provider.hold_prompt("BELOW: report.");
    let child = provider.hold_prompt("toolu_nested");
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell_from(&mut boot, provider, within());
    shell.enter("Delegate it.");
    child.send(text("CHILD_WAITS")).unwrap();
    shell.wait(|_| record.provider.requests().len() == 4);
    nested.send(text("BELOW_REPORT")).unwrap();
    shell.wait(|s| !s.conversation.busy() && s.conversation.agent_count() == 0);
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 6);
    let (result, error) = answer(&requests, called(&case)["id"].as_str().unwrap());
    assert!(!error && result.contains("CHILD_REPORT"), "{result}");
}

/// What a sub-agent puts on the task list while its call waits for it is on the Session's list,
/// which the main conversation goes on from.
#[test]
fn a_waiting_sub_agent_adds_to_the_task_list_of_the_session() {
    let case = case("auto-base");
    let load = |id: &str, name: &str| {
        let query = serde_json::json!({"query": format!("select:{name}")});
        vec![tool_call(id, "ToolSearch", query)]
    };
    let task = serde_json::json!({"subject": "Check the marker", "description": "Look for it."});
    let list = serde_json::json!({});
    let turns = vec![
        queued(called(&case)),
        load("toolu_load_1", "TaskCreate"),
        vec![tool_call("toolu_task", "TaskCreate", task)],
        text("CHILD_REPORT"),
        load("toolu_load_2", "TaskList"),
        vec![tool_call("toolu_list", "TaskList", list)],
        text("CALL_DONE"),
    ];
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell_from(&mut boot, anthropic().turns(turns), within());
    shell.prompt("Delegate it.");
    let requests = record.provider.requests();
    let (made, error) = answer(&requests, "toolu_task");
    assert!(!error, "{made}");
    let (listed, _) = answer(&requests, "toolu_list");
    assert!(listed.contains("Check the marker"), "{listed}");
}

/// F12 R34, AC2: with the disable switch a sub-agent's own sub-agent runs within its call too.
#[test]
fn a_nested_sub_agent_runs_within_its_call_with_the_disable_switch() {
    let case = case("disable-agent");
    let nested = tool_call(
        "toolu_nested",
        "Agent",
        serde_json::json!({"description": "Below", "prompt": "BELOW: report."}),
    );
    let mut turns = vec![queued(called(&case)), vec![nested], text("BELOW_REPORT")];
    turns.extend([text("CHILD_REPORT"), text("CALL_DONE"), text("MORE")]);
    let setup = Setup {
        switches: switches(&case),
        ..Setup::default()
    };
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell_from(&mut boot, anthropic().turns(turns), setup);
    shell.prompt("Delegate it.");
    let requests = record.provider.requests();
    let (result, error) = answer(&requests, "toolu_nested");
    assert!(!error && result.contains("  BELOW_REPORT\n"), "{result}");
    assert_eq!(requests.len(), 5);
}

/// The shell shows the recorded rows `at` of the snapshot `label` where the recording has them,
/// but for the product's name.
fn assert_rows_at(shell: &Shell<'_>, case: &Value, label: &str, at: &[usize]) {
    let steps = case["steps"].as_array().unwrap();
    let step = steps.iter().find(|step| step["label"] == label).unwrap();
    let screen = shell.screen();
    for at in at {
        let recorded = step["rows"][at.to_string()].as_str().unwrap_or_default();
        let recorded = recorded.replace("should Claude", "should Ryuzi");
        assert_eq!(screen[*at].trim_end(), recorded.trim_end(), "{label} {at}");
    }
}

/// The shell of `case` once the sub-agent whose call waits for it was started and `keys` pressed.
fn pressed<'a>(
    boot: &'a mut Boot,
    case: &Value,
    keys: &[Key],
) -> (Shell<'a>, ToolRecord, Sender<Vec<Content>>) {
    let mut turns = vec![text("HELLO_DONE"), queued(called(case)), vec![]];
    turns.extend([text("CALL_DONE"), text("MAIN_AFTER"), text("MORE")]);
    let mut provider = anthropic().turns(turns);
    // Each recorded reply's.
    (provider.input_tokens, provider.output_tokens) = (12, 5);
    let release = provider.hold_prompt(called(case)["input"]["prompt"].as_str().unwrap());
    let setup = Setup {
        switches: switches(case),
        ..Setup::default()
    };
    let (mut shell, record) = background_shell_from(boot, provider, setup);
    shell.prompt("Say hello.");
    shell.enter("Delegate it.");
    shell.wait(|_| record.provider.requests().len() == 3);
    shell.wait(|s| !starting(&s.screen(), "  ◯ ").is_empty());
    for key in keys {
        shell.key(*key);
    }
    (shell, record, release)
}

/// The person's stop of a sub-agent whose call waits for it, with `x` on its row or with the
/// second Escape in its view, answers that call as interrupted, and the Turn goes on: nothing
/// tells of the stop later, no stopped row stays, and the view closes.
#[test]
fn a_waiting_sub_agent_stopped_alone_answers_its_call_and_the_turn_goes_on() {
    let row = [Key::Down, Key::Down];
    let view = [Key::Down, Key::Down, Key::Enter, Key::Esc];
    for (name, keys, before, stop, after) in [
        ("row-x", &row[..], "down-2", Key::Char('x'), "x"),
        ("view-esc", &view[..], "view", Key::Esc, "esc-2"),
    ] {
        let case = case(name);
        let mut boot = Boot::default();
        let (mut shell, record, _release) = pressed(&mut boot, &case, keys);
        match name {
            "row-x" => assert_rows_at(&shell, &case, before, &[12, 15, 36, 38]),
            _ => assert_rows_at(&shell, &case, before, &[7]),
        }
        shell.key(stop);
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
        let id = called(&case)["id"].as_str().unwrap();
        let (result, error) = answer(&record.provider.requests(), id);
        let recorded = &case["results"][0];
        assert_eq!(result, recorded["content"].as_str().unwrap(), "{name}");
        assert_eq!(error, recorded["isError"], "{name}");
        for _ in 0..5 {
            shell.tick(Instant::now());
        }
        assert!(!shell.conversation.busy(), "{name}: a notification");
        assert_rows_at(&shell, &case, after, &[12, 14, 15, 16, 17, 37, 39]);
        assert_eq!(shell.conversation.agent_count(), 0, "{name}");
        assert!(shell.conversation.agent_view().is_none(), "{name}");
        assert!(shell.conversation.agent_tasks().is_empty(), "{name}");
        assert_eq!(shell.conversation.kept_agent_views(), 0, "{name}");
        shell.prompt("Say more.");
        assert_eq!(record.provider.requests().len(), 5, "{name}");
        assert!(told_stops(&record).iter().all(|told| *told == 0), "{name}");
    }
}

/// A sub-agent that ends within its call takes its row, the pointer on it and its open view with
/// it.
#[test]
fn a_waiting_sub_agent_that_ended_leaves_no_view_and_no_pointer() {
    let row = [Key::Down, Key::Down];
    let view = [Key::Down, Key::Down, Key::Enter];
    for (name, keys) in [("row-end", &row[..]), ("view-end", &view[..])] {
        let case = case(name);
        let mut boot = Boot::default();
        let (mut shell, record, release) = pressed(&mut boot, &case, keys);
        assert_eq!(
            shell.conversation.agent_view().is_some(),
            name == "view-end"
        );
        release.send(text("CHILD_REPORT")).unwrap();
        shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);
        shell.tick(Instant::now());
        assert_rows_at(&shell, &case, "ended", &[12, 14, 16, 17, 18, 37, 39]);
        // A sub-agent that made no call shows none.
        let done = "  ⎿ \u{a0}Done (17 tokens";
        for rows in [&rows(&case, "ended"), &shell.screen()] {
            assert_eq!(starting(rows, done).len(), 1, "{name}: {rows:#?}");
        }
        assert_eq!(shell.conversation.kept_agent_views(), 0, "{name}");
        // Neither a view nor a pointer takes the next key.
        shell.key(Key::Char('y'));
        assert_eq!(shell.composer.draft().text(), "y", "{name}");
    }
}

/// The metadata beside the journal of a sub-agent that ran within its call are the recorded ones,
/// whether it ended, the person stopped it alone or the Turn's stop took it along.
#[test]
fn the_metadata_of_a_waiting_sub_agent_are_a_foreground_ones() {
    let row = [Key::Down, Key::Down, Key::Char('x')];
    for (name, keys) in [("row-end", &[][..]), ("row-x", &row), ("esc", &[Key::Esc])] {
        let case = case(name);
        let scratch = Scratch::new(&format!("agent-switch-{name}"));
        let mut boot = Boot::default();
        let mut turns = vec![queued(called(&case)), vec![]];
        turns.extend([text("CALL_DONE"), text("MORE")]);
        let mut provider = anthropic().turns(turns);
        let release = provider.hold_prompt(called(&case)["input"]["prompt"].as_str().unwrap());
        let setup = Setup {
            switches: switches(&case),
            ..Setup::default()
        };
        let (mut shell, record) = background_shell_from(&mut boot, provider, setup);
        let writer = Writer::create(
            scratch.0.join("session.jsonl"),
            Path::new(fixture_path!("ws")),
            Entrypoint::Shell,
        );
        let recorder = Recorder::new(Box::new(writer));
        (shell.conversation).open_journal(recorder, &Reopened::default());
        shell.enter("Delegate it.");
        shell.wait(|_| record.provider.requests().len() == 2);
        shell.wait(|s| !starting(&s.screen(), "  ◯ ").is_empty());
        for key in keys {
            shell.key(*key);
        }
        if keys.is_empty() {
            release.send(text("CHILD_REPORT")).unwrap();
        }
        let folder = scratch.0.join("session/subagents");
        let metadata = || -> Option<Value> {
            let mut files = std::fs::read_dir(&folder).ok()?.map(|file| file.unwrap());
            let file = files.find(|file| file.path().extension().is_some_and(|e| e == "json"))?;
            serde_json::from_slice(&std::fs::read(file.path()).ok()?).ok()
        };
        shell.wait(|s| {
            !s.conversation.busy() && metadata().is_some_and(|meta| meta["finished"] != false)
        });
        let (mut written, mut recorded) = (metadata().unwrap(), case["agentMetadata"].clone());
        // The Model the test's Provider lists.
        for meta in [&mut written, &mut recorded] {
            for member in ["model", "pickedEffortModel"] {
                assert!(meta[member].take().is_string(), "{name}: {member}");
            }
        }
        assert_eq!(written, recorded, "{name}");
    }
}

/// A sub-agent that ran within its call reopens as it showed: with what it came to, also one of a
/// type whose hand-back does not say it, and with what it said; one that failed with its error
/// (fixtures/terminal/reopened-agents-and-writes-120x100.json, agents).
#[test]
fn a_sub_agent_within_its_call_reopens_as_it_showed() {
    use super::super::one_transcript::{compared, recorded, store, ID};
    use crate::application::session::Store as _;
    let agent = |id: &str, kind: &str, prompt: &str| {
        let input =
            serde_json::json!({"description": kind, "prompt": prompt, "subagent_type": kind});
        tool_call(id, "Agent", input)
    };
    let look = |id: &str| vec![bash_call(id, "echo CHILD_LOOK", "Look")];
    let mut provider = anthropic().turns(vec![
        vec![agent("a1", "general-purpose", "CHILD_ONE")],
        look("b1"),
        text("First report.\nIn two lines."),
        vec![
            agent("a2", "Explore", "CHILD_TWO"),
            agent("a3", "general-purpose", "CHILD_THREE"),
            agent("a4", "Plan", "CHILD_FOUR"),
        ],
        look("b2"),
        text("Second report."),
        text("Fourth report."),
        text("Done."),
    ]);
    let failure = TurnError::Answered(Box::new(Answer {
        status: 400,
        message: "mock-provider: invalid request".into(),
        ..Answer::default()
    }));
    provider.fail_prompt("CHILD_THREE", failure);
    (provider.input_tokens, provider.output_tokens) = (12, 5);
    let setup = || Setup {
        policy: allow_bash(),
        switches: switches(&case("disable-agent")),
        ..Setup::default()
    };
    let scratch = Scratch::new("agents-within-reopened");
    let store = store(&scratch);
    let mut boot = Boot::default();
    let (mut shell, _record) = background_shell_from(&mut boot, provider, setup());
    let recorder = Recorder::new(store.create(ID));
    (shell.conversation).open_journal(recorder, &Reopened::default());
    shell.prompt("Delegate them.");
    let live = compared(&shell.transcript);
    let done = |entry: &Entry| match entry {
        Entry::Agent { done, .. } => done.clone(),
        _ => None,
    };
    let recorded: Vec<String> =
        serde_json::from_value(recorded("agents")["detail"].clone()).unwrap();
    let recorded = (recorded.iter()).filter_map(|row| Some(&row[row.find("Done (")?..]));
    let expected: Vec<&str> = recorded.take(3).collect();
    // A line ends with the sub-agent's seconds once it ran for one, which the recorded ones did
    // not.
    let seconds = regex::Regex::new(r" · [1-9]\d*s\)$").unwrap();
    let counted = (live.iter().filter_map(done))
        .map(|line| seconds.replace(&line, ")").into_owned())
        .collect::<Vec<_>>();
    assert_eq!(counted, expected);
    drop(shell);

    let (journal, reopened) = store.open(&store.find(ID).unwrap()).unwrap();
    let mut boot = Boot::default();
    let (mut shell, _record) = background_shell_from(&mut boot, anthropic().turns(vec![]), setup());
    let recorder = Recorder::reopened(journal, &reopened);
    let entries = shell.conversation.open_journal(recorder, &reopened);
    assert_eq!(compared(&entries), live);
}
