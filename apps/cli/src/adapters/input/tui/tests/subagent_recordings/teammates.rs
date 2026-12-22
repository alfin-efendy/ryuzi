//! In-process teammates in the footer and at the lead's dialog (F12 R62) where the recordings
//! have one teammate alone: more than one, and one that goes while it asks.

use super::*;
use serde_json::json;

/// A shell with agent teams on. The lead's prompts and the teammates' tasks that `held` names
/// wait for their replies; every other request is answered 'DONE'.
fn team_shell<'a>(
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
fn spawn(name: &str) -> Content {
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

/// A view closes with its teammate, when the Session is left or when the stopped row's time is
/// up: the next line is the lead's.
#[test]
fn a_view_whose_teammate_is_gone_takes_no_more_lines() {
    for left in [true, false] {
        let alpha = task("alpha");
        let mut boot = Boot::default();
        let (mut shell, record, replies) = team_shell(&mut boot, &["Go.", &alpha]);
        replies[0].send(vec![spawn("alpha")]).unwrap();
        shell.enter("Go.");
        shell.wait(|s| !s.conversation.busy() && agents(s).len() == 1);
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
            shell.key(Key::Char('x'));
            shell.wait(|s| !s.screen().iter().any(|row| row.contains("alpha  Worker")));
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
