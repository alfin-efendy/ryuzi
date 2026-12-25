//! In-process teammates in the footer and at the lead's dialog (F12 R62) where the recordings
//! have one teammate alone: more than one, and one that goes while it asks.

use super::*;
use serde_json::json;

/// A shell with agent teams on. The lead's prompts and the teammates' tasks that `held` names
/// wait for their replies; every other request is answered 'DONE'.
pub(super) fn team_shell<'a>(
    boot: &'a mut Boot,
    held: &[&str],
) -> (Shell<'a>, ToolRecord, Vec<Sender<Vec<Content>>>) {
    let mut provider = anthropic().turns(vec![text("DONE"); 20]);
    let releases = held
        .iter()
        .map(|prompt| provider.hold_prompt(prompt))
        .collect();
    let (shell, record) = background_shell_with(boot, provider, true);
    (shell, record, releases)
}

/// The Agent call that starts the teammate `name`, described as `Worker <name>`.
pub(super) fn spawn(name: &str) -> Content {
    let input = json!({"description": format!("Worker {name}"),
        "prompt": format!("{name}: report ready."), "name": name});
    tool_call(&format!("toolu_{name}"), "Agent", input)
}

/// The teammate `name`'s first prompt.
fn task(name: &str) -> String {
    format!(
        "<teammate-message teammate_id=\"team-lead\" summary=\"Worker {name}\">\n{name}: report \
         ready.\n</teammate-message>"
    )
}

fn stop(name: &str) -> Vec<Content> {
    vec![tool_call(
        "toolu_stop",
        "TaskStop",
        json!({"task_id": name}),
    )]
}

/// The footer's rows of agents, from the pointer's column on.
fn agents(shell: &Shell<'_>) -> Vec<String> {
    let rows = shell.screen();
    rows.into_iter().filter(|row| row.contains('◯')).collect()
}

/// The footer's row the pointer is on.
fn pointed(shell: &Shell<'_>) -> String {
    let rows = agents(shell);
    let row = rows.iter().find(|row| row.starts_with('❯'));
    row.unwrap_or_else(|| panic!("no pointer: {rows:#?}"))
        .clone()
}

/// team-in-process-120x40.json, t-kill: x stops the teammate under the pointer, whose row stays
/// for a moment with the pointer on it, and a second x clears it. With another teammate after
/// it, that one keeps running.
#[test]
fn x_twice_on_a_teammate_leaves_the_next_one_running() {
    let (alpha, beta) = (task("alpha"), task("beta"));
    let mut boot = Boot::default();
    let (mut shell, _record, replies) = team_shell(&mut boot, &["Go.", &alpha, &beta]);
    replies[0]
        .send(vec![spawn("alpha"), spawn("beta")])
        .unwrap();
    shell.enter("Go.");
    shell.wait(|s| !s.conversation.busy() && agents(s).len() == 2);
    shell.key(Key::Down);
    shell.key(Key::Down);
    assert!(pointed(&shell).starts_with("❯ ◯ alpha"));
    shell.key(Key::Char('x'));
    let stopped = pointed(&shell);
    assert!(
        stopped.starts_with("❯ ◯ alpha") && stopped.contains("stopped"),
        "{stopped}"
    );
    shell.key(Key::Char('x'));
    let left = agents(&shell);
    assert_eq!(left.len(), 1, "{left:#?}");
    assert!(
        left[0].contains("◯ beta") && !left[0].contains("stopped"),
        "{left:#?}"
    );
}

/// Rows that come and go above the pointer leave it on its teammate: x must not stop another
/// one. The lead stops the teammate before it, then launches a sub-agent, which is listed first.
#[test]
fn the_pointer_stays_on_its_teammate_while_rows_come_and_go() {
    let (alpha, beta) = (task("alpha"), task("beta"));
    let held = ["Go.", &alpha, &beta, "Stop it.", "Launch.", "Say C."];
    let mut boot = Boot::default();
    let (mut shell, _record, replies) = team_shell(&mut boot, &held);
    replies[0]
        .send(vec![spawn("alpha"), spawn("beta")])
        .unwrap();
    shell.enter("Go.");
    shell.wait(|s| !s.conversation.busy() && agents(s).len() == 2);
    for (prompt, reply, rows) in [
        ("Stop it.", stop("alpha"), 1),
        (
            "Launch.",
            vec![tool_call(
                "toolu_c",
                "Agent",
                json!({"description": "Task C", "prompt": "Say C."}),
            )],
            2,
        ),
    ] {
        shell.enter(prompt);
        shell.wait(|s| s.conversation.turn_running());
        // From the composer to main, then along the teammates to the last one, beta.
        for _ in 0..=agents(&shell).len() {
            shell.key(Key::Down);
        }
        assert!(
            pointed(&shell).starts_with("❯ ◯ beta"),
            "{prompt} {:#?}",
            agents(&shell)
        );
        let index = held.iter().position(|held| *held == prompt).unwrap();
        replies[index].send(reply).unwrap();
        shell.wait(|s| !s.conversation.busy() && agents(s).len() == rows);
        assert!(
            pointed(&shell).starts_with("❯ ◯ beta"),
            "{prompt} {:#?}",
            agents(&shell)
        );
        shell.key(Key::Esc);
    }
}

/// A sub-agent that fails keeps a row above the teammates'. The pointer stays on its teammate, so
/// that x does not stop the one before it.
#[test]
fn the_pointer_stays_on_its_teammate_when_a_sub_agent_fails() {
    let (alpha, beta) = (task("alpha"), task("beta"));
    let failure = TurnError::Answered(Box::new(Answer {
        status: 400,
        message: "invalid request".into(),
        ..Answer::default()
    }));
    let mut provider = anthropic().turns(vec![text("DONE"); 20]);
    let go = provider.hold_prompt("Go.");
    let launch = provider.hold_prompt("Launch.");
    let _held = [provider.hold_prompt(&alpha), provider.hold_prompt(&beta)];
    // The sub-agent's request after its call fails.
    let first = provider.hold_prompt("Say C.");
    provider.fail_prompt("toolu_read", failure);
    let mut boot = Boot::default();
    let (mut shell, record) = background_shell_with(&mut boot, provider, true);
    let sent = record.provider.clone();
    go.send(vec![spawn("alpha"), spawn("beta")]).unwrap();
    shell.enter("Go.");
    shell.wait(|s| !s.conversation.busy() && agents(s).len() == 2 && sent.requests().len() == 4);
    let task_c = json!({"description": "Task C", "prompt": "Say C."});
    launch
        .send(vec![tool_call("toolu_c", "Agent", task_c)])
        .unwrap();
    shell.enter("Launch.");
    shell.wait(|s| !s.conversation.busy() && agents(s).len() == 3 && sent.requests().len() == 7);
    for _ in 0..4 {
        shell.key(Key::Down);
    }
    assert!(pointed(&shell).starts_with("❯ ◯ beta"));
    let read = json!({"file_path": r"D:\p\ws\none.txt"});
    first
        .send(vec![tool_call("toolu_read", "Read", read)])
        .unwrap();
    shell.wait(|s| agents(s).iter().any(|row| row.contains("failed")));
    assert!(
        pointed(&shell).starts_with("❯ ◯ beta"),
        "{:#?}",
        agents(&shell)
    );
}

/// A shell with the teammates alpha and beta at work and, above their rows, a sub-agent whose
/// reply waits for the last of the senders.
fn mates_below_a_sub_agent<'a>(
    boot: &'a mut Boot,
) -> (Shell<'a>, ToolRecord, Vec<Sender<Vec<Content>>>) {
    let (alpha, beta) = (task("alpha"), task("beta"));
    let held = ["Go.", &alpha, &beta, "Launch.", "Say C."];
    let (mut shell, record, replies) = team_shell(boot, &held);
    replies[0]
        .send(vec![spawn("alpha"), spawn("beta")])
        .unwrap();
    shell.enter("Go.");
    shell.wait(|s| !s.conversation.busy() && agents(s).len() == 2);
    let task_c = json!({"description": "Task C", "prompt": "Say C."});
    replies[3]
        .send(vec![tool_call("toolu_c", "Agent", task_c)])
        .unwrap();
    shell.enter("Launch.");
    shell.wait(|s| !s.conversation.busy() && agents(s).len() == 3);
    (shell, record, replies)
}

/// The view of a completed sub-agent holds its row. Enter on a teammate below opens that one's
/// view, and the row goes: the pointer stays on the teammate, so that x does not stop the next.
#[test]
fn the_pointer_stays_on_the_teammate_whose_view_enter_opens() {
    let mut boot = Boot::default();
    let (mut shell, _record, replies) = mates_below_a_sub_agent(&mut boot);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    replies[4].send(text("C-DONE")).unwrap();
    shell.wait(|s| s.conversation.agent_count() == 0 && !s.conversation.busy());
    // The footer follows the Actions one poll later.
    shell.tick(Instant::now());
    shell.key(Key::Down);
    assert!(
        pointed(&shell).starts_with("❯ ◯ alpha"),
        "{:#?}",
        agents(&shell)
    );
    shell.key(Key::Enter);
    let rows = shell.screen();
    let on = rows.iter().find(|row| row.starts_with("❯ ●"));
    assert!(
        on.is_some_and(|row| row.starts_with("❯ ● alpha")),
        "{rows:#?}"
    );
}

/// A `subagentStatusLine` that hides a sub-agent's row leaves the pointer on its teammate.
#[test]
fn the_pointer_stays_on_its_teammate_when_a_row_is_hidden() {
    let mut boot = Boot::default();
    let (mut shell, _record, _replies) = mates_below_a_sub_agent(&mut boot);
    for _ in 0..3 {
        shell.key(Key::Down);
    }
    assert!(pointed(&shell).starts_with("❯ ◯ alpha"));
    let id = shell.conversation.agent_tasks()[0].id.clone();
    let hidden = std::collections::HashMap::from([(id, String::new())]);
    shell.conversation.decorate_agents(&hidden);
    assert_eq!(agents(&shell).len(), 2);
    assert!(
        pointed(&shell).starts_with("❯ ◯ alpha"),
        "{:#?}",
        agents(&shell)
    );
}

/// Escape in a teammate's view first drops the pointer and leaves the view open
/// (teammate-view-tools-120x40.json, mate-escape-run-1); the next one closes it, Ryuzi's choice:
/// the recorded one interrupts the teammate's Turn. `x` there is a letter for the composer
/// (mate-view-x-run-1).
#[test]
fn escape_in_a_teammates_view_drops_the_pointer_first() {
    for (label, key, step) in [
        ("mate-escape-run-1", Key::Esc, "escape"),
        ("mate-view-x-run-1", Key::Char('x'), "typed"),
    ] {
        let run = RowEnds::mate(label);
        let alpha = task("alpha");
        let mut boot = Boot::default();
        let (mut shell, _record, replies) = team_shell(&mut boot, &["Go.", &alpha]);
        replies[0].send(vec![spawn("alpha")]).unwrap();
        shell.enter("Go.");
        shell.wait(|s| !s.conversation.busy() && agents(s).len() == 1);
        for key in [Key::Down, Key::Down, Key::Enter] {
            shell.key(key);
        }
        let rows = [33, 34, 35, 36, 38];
        run.compare(&shell.screen(), "running", &rows);
        shell.key(key);
        run.compare(&shell.screen(), step, &rows);
        assert!(
            shows(&shell, "Viewing @alpha · esc to return"),
            "{:#?}",
            shell.screen()
        );
        assert!(shell.conversation.agents_running(), "{label}");
        shell.key(Key::Esc);
        let screen = shell.screen();
        assert!(screen[38].starts_with("  ● main"), "{screen:#?}");
        assert!(shell.conversation.agents_running(), "{label}");
    }
}

/// A view closes with its teammate, when the Session is left or when the lead stops it: the next
/// line is the lead's.
#[test]
fn a_view_whose_teammate_is_gone_takes_no_more_lines() {
    for left in [true, false] {
        let alpha = task("alpha");
        let mut boot = Boot::default();
        let held = ["Go.", &alpha, "Stop it."];
        let (mut shell, record, replies) = team_shell(&mut boot, &held);
        replies[0].send(vec![spawn("alpha")]).unwrap();
        shell.enter("Go.");
        shell.wait(|s| !s.conversation.busy() && agents(s).len() == 1);
        if !left {
            shell.enter("Stop it.");
            shell.wait(|s| s.conversation.turn_running());
        }
        for key in [Key::Down, Key::Down, Key::Enter] {
            shell.key(key);
        }
        let view = shell.screen();
        assert!(
            view.iter().any(|row| row.contains("Viewing @alpha")),
            "{view:#?}"
        );
        if left {
            shell.conversation.reset_session();
        } else {
            replies[2].send(stop("alpha")).unwrap();
            shell.wait(|s| !s.conversation.busy());
        }
        shell.tick(Instant::now());
        shell.enter("Hello.");
        shell.tick(Instant::now());
        assert_eq!(shell.composer.draft().text(), "", "left: {left}");
        shell.wait(|s| !s.conversation.busy());
        let requests = record.provider.requests();
        let last = requests.last().unwrap().messages.last();
        assert_eq!(last, Some(&user("Hello.")), "left: {left}");
    }
}

/// The Turn a team's mail starts is one no one typed, as a notification's is: with no run left
/// to tell, the detailed transcript then shows a waiting row as its Turn's completion row.
#[test]
fn a_teams_turn_settles_a_waiting_row_with_no_run_left() {
    let alpha = task("alpha");
    let mut boot = Boot::default();
    let (mut shell, _record, replies) = team_shell(&mut boot, &["Go.", &alpha]);
    replies[0].send(vec![spawn("alpha")]).unwrap();
    shell.enter("Go.");
    shell.wait(|s| !s.conversation.busy() && agents(s).len() == 1);
    shell.transcript.push(Entry::Waiting {
        row: "✻ Waiting for 1 dynamic workflow to finish".into(),
        worked: "✻ Worked for 7s".into(),
        settled: false,
    });
    // The teammate's Turn ends, so its idle notice reaches the lead.
    replies[1].send(text("ALPHA-DONE")).unwrap();
    let told = |s: &Shell<'_>| {
        let rows = s.screen();
        rows.iter()
            .any(|row| row.contains("Teammate @alpha finished"))
    };
    shell.wait(|s| told(s) && !s.conversation.busy());
    shell.key(Key::CtrlO);
    let screen = shell.screen();
    assert!(screen.contains(&"✻ Worked for 7s".into()), "{screen:#?}");
}

/// A teammate the lead stops while it asks takes its question with it.
#[test]
fn a_stopped_teammates_question_leaves_the_screen() {
    let alpha = task("alpha");
    let mut boot = Boot::default();
    let (mut shell, record, replies) = team_shell(&mut boot, &["Go.", &alpha, "Stop it."]);
    replies[0].send(vec![spawn("alpha")]).unwrap();
    shell.enter("Go.");
    shell.wait(|s| !s.conversation.busy() && agents(s).len() == 1);
    shell.enter("Stop it.");
    shell.wait(|s| s.conversation.turn_running());
    let mkdir = json!({"command": "mkdir marker", "description": "Make it"});
    replies[1]
        .send(vec![tool_call("toolu_b", "Bash", mkdir)])
        .unwrap();
    shell.wait(|s| s.conversation.panel(WIDTH).is_some());
    let asked = shell.screen();
    assert!(
        asked.iter().any(|row| row.contains("from the alpha agent")),
        "{asked:#?}"
    );
    replies[2].send(stop("alpha")).unwrap();
    shell.wait(|s| !s.conversation.busy());
    assert!(
        shell.conversation.panel(WIDTH).is_none(),
        "{:#?}",
        shell.screen()
    );
    assert!(record.ran().is_empty());
}
