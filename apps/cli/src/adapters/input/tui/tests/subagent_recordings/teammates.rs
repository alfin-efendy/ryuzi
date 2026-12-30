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

/// The question at exit names a teammate at work, and none that waits for mail (read from the
/// source: no recording has a teammate at exit).
#[test]
fn only_a_teammate_at_work_is_asked_about_at_exit() {
    let mut boot = Boot::default();
    let (mut shell, _record, replies) = team_shell(&mut boot, &["Go.", &task("alpha")]);
    replies[0].send(vec![spawn("alpha")]).unwrap();
    shell.enter("Go.");
    shell.wait(|s| !s.conversation.busy() && agents(s).len() == 1);
    assert!(shell.leave(None, WIDTH).is_none());
    let named = |row: &String| row == "  teammate · Worker alpha";
    assert!(shell.screen().iter().any(named), "{:#?}", shell.screen());
    replies[1].send(text("Ready.")).unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        shell.key(Key::Esc);
        if shell.leave(None, WIDTH).is_some() {
            break;
        }
        assert!(Instant::now() < until, "{:#?}", shell.screen());
        thread::sleep(Duration::from_millis(5));
    }
}

/// What the Session's person replies from the agent view is the Session's prompt, also while the
/// view of a teammate is open there, whose lines go to the teammate.
#[test]
fn a_reply_passes_the_view_of_a_teammate() {
    let mut boot = Boot::default();
    let (mut shell, record, replies) = team_shell(&mut boot, &["Go."]);
    replies[0].send(vec![spawn("alpha")]).unwrap();
    shell.enter("Go.");
    shell.wait(|s| !s.conversation.busy() && agents(s).len() == 1);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    assert!(shell.conversation.viewed_teammate().is_some());
    shell.reply("REPLY_PROMPT", Instant::now());
    let prompt = user("REPLY_PROMPT");
    shell.wait(|_| {
        let requests = record.provider.requests();
        (requests.iter()).any(|request| request.messages.last() == Some(&prompt))
    });
    shell.wait(|s| !s.conversation.busy());
    assert!(shell.conversation.viewed_teammate().is_some());
}

/// F12 R62: `x` on the row of a teammate that waits for mail takes the row away at once
/// (mate-idle-x-run-1).
#[test]
fn x_on_an_idle_teammate_takes_its_row_away() {
    let run = RowEnds::mate("mate-idle-x-run-1");
    let turns = vec![run.main(0), run.main(1), vec![], vec![], run.main(2)];
    let mut provider = row_provider(1200, turns);
    for (index, prompt) in [MATE_TASK, "toolu_m1"].into_iter().enumerate() {
        let reply = provider.hold_prompt(prompt);
        reply.send(run.child("MATE_ALPHA", index)).unwrap();
    }
    let mut boot = Boot::default();
    let (mut shell, record, _open) = row_shell_with(&mut boot, provider, true);
    let note = Path::new(fixture_path!("ws", "note.txt"));
    put_file(&record.files, note, b"alpha\nbeta\n");
    shell.enter("Start the work.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 5);
    shell.key(Key::Down);
    shell.key(Key::Down);
    run.compare(&shell.screen(), "alpha", &[36, 38, 39]);
    shell.key(Key::Char('x'));
    shell.tick(Instant::now());
    let screen = shell.screen();
    run.compare(&screen, "stopped", &[36, 37, 38]);
    assert!(screen[39].starts_with("  ⏸ manual mode on"), "{screen:#?}");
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
    let read = json!({"file_path": fixture_path!("ws", "none.txt")});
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

/// A shell whose teammate alpha answered its task with `ALPHA-ONE` and waits, with the lead's Turn
/// that told it so over too, and the replies of the lead's prompts `held`.
fn mate_at_rest<'a>(
    boot: &'a mut Boot,
    held: &[&str],
) -> (Shell<'a>, ToolRecord, Vec<Sender<Vec<Content>>>) {
    let alpha = task("alpha");
    let held: Vec<&str> = ["Go.", &alpha]
        .into_iter()
        .chain(held.iter().copied())
        .collect();
    let (mut shell, record, mut replies) = team_shell(boot, &held);
    replies[0].send(vec![spawn("alpha")]).unwrap();
    replies[1].send(text("ALPHA-ONE")).unwrap();
    shell.enter("Go.");
    shell.wait(|s| {
        let idle = agents(s).iter().any(|row| row.ends_with("idle"));
        idle && s.conversation.can_resume()
    });
    let left = replies.split_off(2);
    (shell, record, left)
}

/// fixtures/background/team-lifecycle-120x40.json, t-resumed-view: the view of a teammate that a
/// message started again shows what it said before it was stopped, and then the rest.
#[test]
fn the_view_of_a_teammate_started_again_shows_its_whole_conversation() {
    let again = "<teammate-message teammate_id=\"team-lead\" summary=\"Worker alpha\">\n\
                 AFTER_STOP\n</teammate-message>";
    let mut boot = Boot::default();
    let (mut shell, _record, replies) = mate_at_rest(&mut boot, &["Stop it.", "Send.", again]);
    replies[0].send(stop("alpha")).unwrap();
    shell.enter("Stop it.");
    shell.wait(|s| !s.conversation.busy() && agents(s).is_empty());
    let load = json!({"query": "select:SendMessage"});
    let send = json!({"to": "alpha", "summary": "next task", "message": "AFTER_STOP"});
    replies[1]
        .send(vec![
            tool_call("toolu_load", "ToolSearch", load),
            tool_call("toolu_send", "SendMessage", send),
        ])
        .unwrap();
    replies[2].send(text("ALPHA-TWO")).unwrap();
    shell.enter("Send.");
    shell.wait(|s| {
        let idle = agents(s).iter().any(|row| row.ends_with("idle"));
        idle && !s.conversation.busy()
    });
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    shell.tick(Instant::now());
    let rows = shell.screen();
    let shown: Vec<&str> = rows.iter().map(|row| row.trim_end()).collect();
    assert_eq!(shown[2], "Worker alpha", "{rows:#?}");
    let message = "› Message from @team-lead (ctrl+o to expand)";
    let before = [message, "", "● ALPHA-ONE", "", ""];
    let after = [message, "", "● ALPHA-TWO", ""];
    assert_eq!(shown[10..19], [&before[..], &after].concat(), "{rows:#?}");
}

/// fixtures/background/team-lifecycle-120x40.json, t-cron-watch: a job that a teammate made runs
/// in the teammate once it is due, where its view shows the job's prompt as a typed line. The
/// lead's transcript has no row of it.
#[test]
fn a_teammates_job_runs_in_its_view() {
    let mut boot = Boot::default();
    let (mut shell, record, _) = mate_at_rest(&mut boot, &[]);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    let made_by = shell.conversation.viewed_teammate().expect("its view");
    let due = crate::application::tools::cron::Job {
        agent: Some(made_by.id.clone()),
        ..scheduled::job("JOB_ALPHA", 0.0)
    };
    let requests = record.provider.requests().len();
    scheduled::plant(&record, due);
    // The teammate's request, and the lead's for the notice of the Turn.
    shell.wait(|s| record.provider.requests().len() == requests + 2 && !s.conversation.busy());
    shell.tick(Instant::now());
    let rows = shell.screen();
    let shown: Vec<&str> = rows.iter().map(|row| row.trim_end()).collect();
    let turns = ["● ALPHA-ONE", "", "❯ JOB_ALPHA", "", "● DONE", ""];
    assert_eq!(shown[12..18], turns, "{rows:#?}");
    shell.key(Key::Up);
    shell.key(Key::Enter);
    let rows = shell.screen();
    assert!(!rows[1].starts_with("Viewing"), "{rows:#?}");
    let ran = |row: &String| row.contains("Running scheduled task") || row.contains("JOB_ALPHA");
    assert!(!rows.iter().any(ran), "{rows:#?}");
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
/// (teammate-view-tools-120x40.json, mate-escape-run-1); the next one, with a draft too, interrupts
/// the teammate's Turn alone. The view stays, and a further Escape does nothing. The line typed then
/// starts a Turn with the history (team-interrupt-120x40.json, t-escape). `x` there is a letter for
/// the composer (mate-view-x-run-1).
#[test]
fn escape_in_a_teammates_view_drops_the_pointer_first() {
    for (label, key, step) in [
        ("mate-escape-run-1", Key::Esc, "escape"),
        ("mate-view-x-run-1", Key::Char('x'), "typed"),
    ] {
        let run = RowEnds::mate(label);
        let alpha = task("alpha");
        let mut boot = Boot::default();
        let (mut shell, record, replies) = team_shell(&mut boot, &["Go.", &alpha]);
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
        for _ in 0..2 {
            shell.key(Key::Esc);
            shell.wait(|s| {
                let screen = s.screen();
                screen[12].trim_end() == INTERRUPTED_ROW && screen[39].trim_end().ends_with("idle")
            });
            let screen = shell.screen();
            assert!(screen[1].starts_with("Viewing @alpha"), "{screen:#?}");
            assert!(screen[39].starts_with("  ● alpha"), "{screen:#?}");
        }
        let draft = if step == "typed" { "x" } else { "" };
        shell.enter("TYPED");
        let typed = [
            user(&alpha),
            user("[Request interrupted by user]\n"),
            user(&format!("{draft}TYPED")),
        ];
        shell.wait(|_| {
            let requests = record.provider.requests();
            requests.iter().any(|request| request.messages == typed)
        });
    }
}

/// The row of an interrupted Turn (t-escape, step interrupt).
const INTERRUPTED_ROW: &str = "∷ Interrupted · What should Ryuzi do instead?";

/// team-interrupt-120x40.json, t-compact: the view of a teammate whose history was summarized
/// starts at the summary, which Ctrl+O shows, and goes on with the prompt it was made for.
#[test]
fn a_teammates_view_starts_at_its_summary() {
    let reply = |words: &str| Message::AssistantBlocks(text(words));
    let summary = "Summary:\nSUMMED_UP";
    let messages = [
        user(MATE_TASK),
        reply("ALPHA-ONE"),
        user(MATE_MORE),
        Message::Summary(summary.into()),
        user(MATE_MORE),
        reply("ALPHA-TWO"),
    ];
    let mut boot = Boot::default();
    let (mut shell, _, _) = team_shell(&mut boot, &[]);
    let start = Instant::now();
    let conversation = &mut shell.conversation;
    let mut rows = |count: usize| {
        conversation.view_messages(&messages[..count], true, start);
        thinking_with_calls::viewed(conversation, start, true).join("\n")
    };
    assert!(rows(3).contains("ALPHA-ONE"));
    let shown = rows(6);
    let compacted = "∷ Conversation compacted (ctrl+o for the summary)";
    assert!(shown.starts_with(compacted), "{shown}");
    for part in ["SUMMED_UP", "SECOND_TASK: look again.", "ALPHA-TWO"] {
        assert_eq!(shown.matches(part).count(), 1, "{shown}");
    }
    assert!(!shown.contains("ALPHA-ONE"), "{shown}");
}

/// The first prompt of the recorded teammate alpha, and the lead's later message to it.
const MATE_TASK: &str = "<teammate-message teammate_id=\"team-lead\" summary=\"Worker Alpha\">\n\
    MATE_ALPHA: report ready.\n</teammate-message>";
const MATE_MORE: &str = "<teammate-message teammate_id=\"team-lead\" summary=\"More work\">\n\
    SECOND_TASK: look again.\n</teammate-message>";

/// The shell of `run` with the view of its teammate alpha open, whose first request waits for its
/// reply.
fn mate_view(boot: &mut Boot, provider: Recording) -> (Shell<'_>, ToolRecord, Sender<()>) {
    let (mut shell, record, open) = row_shell_with(boot, provider, true);
    let note = Path::new(fixture_path!("ws", "note.txt"));
    put_file(&record.files, note, b"alpha\nbeta\n");
    shell.enter("Run the team probe.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);
    let header = shell.screen()[1..4].to_vec();
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    // The splash header stands under what names the view.
    assert_eq!(shell.screen()[4..7], header);
    (shell, record, open)
}

/// F12 R62: the view of a teammate lays out its replies and calls as a sub-agent's view does,
/// under the message that started its Turn: with its spinner row, its count of tokens and, on
/// Ctrl+O, each call with its result (teammate-view-run-2).
#[test]
fn a_teammates_view_draws_its_calls_and_its_spinner_row() {
    let run = RowEnds::mate("teammate-view-run-2");
    let turns = vec![
        run.main(0),
        run.main(1),
        vec![],
        vec![],
        vec![],
        run.main(2),
    ];
    let mut provider = row_provider(12, turns);
    let first = provider.hold_prompt(MATE_TASK);
    let second = provider.hold_prompt("toolu_m_bash");
    let third = provider.hold_prompt("toolu_m_read");
    let mut boot = Boot::default();
    let (mut shell, record, open) = mate_view(&mut boot, provider);
    let rows = || (1..=3).chain(7..=17);
    let detailed = || 4..=21;
    first.send(run.child("MATE_ALPHA", 0)).unwrap();
    shell.wait(|s| shows(s, "mate-one (2s)"));
    run.compare_view(&shell.screen(), "running-later", rows());
    shell.key(Key::CtrlO);
    run.compare_view(&shell.screen(), "running-detail-open", detailed());
    shell.key(Key::CtrlO);
    run.compare_view(&shell.screen(), "running-detail-close", rows());
    open.send(()).unwrap();
    shell.wait(|_| record.provider.requests().len() == 4);
    shell.tick(Instant::now());
    run.compare_view(&shell.screen(), "bash-returned", rows());
    second.send(run.child("MATE_ALPHA", 1)).unwrap();
    shell.wait(|_| record.provider.requests().len() == 5);
    shell.tick(Instant::now());
    run.compare_view(&shell.screen(), "read-returned", rows());
    third.send(run.child("MATE_ALPHA", 2)).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 6);
    run.compare_view(&shell.screen(), "ended", rows());
    shell.key(Key::CtrlO);
    run.compare_view(&shell.screen(), "ended-detail-open", detailed());
    shell.key(Key::CtrlO);
    run.compare_view(&shell.screen(), "ended-detail-close", rows());
    shell.key(Key::Esc);
    run.compare_view(&shell.screen(), "escape", rows());
}

/// F12 R62: a message and a typed line each start a Turn under the earlier ones in the view, whose
/// spinner row and footer row count that Turn's own time and go on from the tokens and the arrow
/// of the last one; Ctrl+O shows who sent each message, its summary and its text
/// (mate-turns-run-1).
#[test]
fn a_teammates_view_goes_on_with_each_turn() {
    let run = RowEnds::mate("mate-turns-run-1");
    let turns = vec![
        run.main(0),
        run.main(1),
        vec![],
        vec![],
        // The recording's lead looks SendMessage up first.
        run.main(3),
        vec![],
        run.main(4),
        run.main(5),
        vec![],
        run.main(6),
    ];
    let mut provider = row_provider(1200, turns);
    let first = provider.hold_prompt(MATE_TASK);
    let report = provider.hold_prompt("toolu_m1");
    let second = provider.hold_prompt(MATE_MORE);
    let third = provider.hold_prompt("USER_NOTE_90");
    let mut boot = Boot::default();
    let (mut shell, record, _open) = mate_view(&mut boot, provider);
    let rows = || (1..=3).chain(7..=24);
    first.send(run.child("MATE_ALPHA", 0)).unwrap();
    shell.wait(|_| record.provider.requests().len() == 4);
    shell.tick(Instant::now());
    shell.conversation.age_viewed_agent(Duration::from_secs(60));
    assert!(shell.screen()[39].contains("1m "), "{:#?}", shell.screen());
    report.send(run.child("MATE_ALPHA", 1)).unwrap();
    let sent = |count: usize| record.provider.requests().len() == count;
    // The time is the second Turn's, not that of the first, which was made a minute old.
    let anew = |s: &Shell| shows(s, "s · ↑ 1.2k tokens)") && !shows(s, "1m ");
    shell.wait(|s| !s.conversation.busy() && sent(7) && anew(s));
    let screen = shell.screen();
    run.compare_view(&screen, "second-turn", rows());
    let spinner = screen.iter().find(|row| row.contains("s · ↑ 1.2k tokens)"));
    let apart = seconds(spinner.unwrap()).abs_diff(seconds(&screen[39]));
    assert!(apart <= 1, "{screen:#?}");
    second.send(run.child("MATE_ALPHA", 2)).unwrap();
    shell.wait(|s| !s.conversation.busy() && sent(8));
    run.compare_view(&shell.screen(), "second-ended", rows());
    shell.enter("USER_NOTE_90");
    third.send(run.child("MATE_ALPHA", 3)).unwrap();
    shell.wait(|s| !s.conversation.busy() && sent(10));
    run.compare_view(&shell.screen(), "third-ended", rows());
    shell.key(Key::CtrlO);
    run.compare_view(&shell.screen(), "detail", 4..=27);
    shell.key(Key::CtrlO);
    run.compare_view(&shell.screen(), "detail-close", rows());
}

/// F12 R62: the view of a teammate holds the end of its conversation, whose last 50 messages are
/// one content block each in the recording: 24 Reads of 30 and the reply after them, under the
/// task (mate-many-run-1).
#[test]
fn a_teammates_view_holds_its_last_messages() {
    let run = RowEnds::mate("mate-many-run-1");
    let calls: Vec<String> = (1..=30).map(|call| format!("toolu_m{call}")).collect();
    let mut turns = vec![run.main(0), run.main(1)];
    turns.extend(vec![vec![]; 1 + calls.len()]);
    turns.push(run.main(2));
    let mut provider = row_provider(1200, turns);
    let asked = std::iter::once(MATE_TASK).chain(calls.iter().map(String::as_str));
    for (index, prompt) in asked.enumerate() {
        let reply = provider.hold_prompt(prompt);
        reply.send(run.child("MATE_ALPHA", index)).unwrap();
    }
    let mut boot = Boot::default();
    let (mut shell, record, _open) = row_shell_with(&mut boot, provider, true);
    for part in 1..=30 {
        let part = format!("{}{MAIN_SEPARATOR}part{part:02}.txt", fixture_path!("ws"));
        put_file(&record.files, Path::new(&part), b"one line\n");
    }
    shell.enter("Start the work.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 34);
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    let rows = || (1..=3).chain(7..=17);
    run.compare_view(&shell.screen(), "view", rows());
    shell.key(Key::CtrlO);
    run.compare_view(&shell.screen(), "detail", 2..=36);
    shell.key(Key::CtrlHome);
    run.compare_view(&shell.screen(), "detail-top", 5..=36);
    shell.key(Key::CtrlO);
    run.compare_view(&shell.screen(), "detail-close", rows());
}

/// The classic renderer, which no recording has, draws a teammate's view under its transcript,
/// what names it first.
#[test]
fn the_classic_renderer_draws_a_teammates_view_under_what_names_it() {
    let run = RowEnds::mate("teammate-view-run-2");
    let turns = vec![run.main(0), run.main(1), vec![], vec![]];
    let mut provider = row_provider(12, turns);
    let first = provider.hold_prompt(MATE_TASK);
    let _second = provider.hold_prompt("toolu_m_read");
    let mut boot = Boot::default();
    let (mut shell, _record, _open) = mate_view(&mut boot, provider);
    first.send(run.child("MATE_ALPHA", 1)).unwrap();
    shell.wait(|s| shows(s, "Read 1 file"));
    shell.composer.classic = true;
    let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
    let rows = view::classic_frame(WIDTH, HEIGHT, &frame);
    assert_eq!(
        rows[..7],
        [
            "Viewing @alpha · esc to return",
            "MATE_ALPHA: report ready.",
            "",
            "",
            "› Message from @team-lead (ctrl+o to expand)",
            "",
            "  Read 1 file (ctrl+o to expand)",
        ],
        "{rows:#?}"
    );
}

/// The shell of `run` with the view of its teammate alpha open, which waits for mail, and under it
/// the teammate beta: `at_work`, its second request unanswered, or waiting too.
fn view_beside_beta<'a>(
    boot: &'a mut Boot,
    run: &RowEnds,
    at_work: bool,
) -> (Shell<'a>, Vec<Sender<Vec<Content>>>) {
    let beta = MATE_TASK.replace("Alpha", "Beta").replace("ALPHA", "BETA");
    let mut asked = vec![
        (MATE_TASK, "MATE_ALPHA", 0),
        (&beta, "MATE_BETA", 0),
        ("toolu_b1", "MATE_BETA", 1),
    ];
    if !at_work {
        asked.push(("toolu_a1", "MATE_ALPHA", 1));
    }
    let mut turns = vec![run.main(0), run.main(1)];
    turns.extend(vec![vec![]; asked.len()]);
    turns.extend((2..=4).map(|index| run.main(index)));
    let mut provider = row_provider(1200, turns);
    let mut replies = Vec::new();
    for (prompt, mate, index) in asked {
        let reply = provider.hold_prompt(prompt);
        if !at_work || prompt != "toolu_b1" {
            reply.send(run.child(mate, index)).unwrap();
        }
        replies.push(reply);
    }
    let (mut shell, record, _open) = row_shell_with(boot, provider, true);
    let note = Path::new(fixture_path!("ws", "note.txt"));
    put_file(&record.files, note, b"alpha\nbeta\n");
    shell.enter("Start the work.");
    let ends = ["idle", if at_work { "tokens" } else { "idle" }];
    shell.wait(|s| {
        let rows = agents(s);
        let ended = (rows.iter().zip(ends)).filter(|(row, end)| row.ends_with(end));
        !s.conversation.busy() && ended.count() == 2
    });
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    (shell, replies)
}

/// F12 R62: with a teammate's view open, `x` stops the other teammate the pointer is on. The row
/// of one at work stays for three seconds, with its tokens (mate-work-other-x-run-1), that of one
/// that waits goes at once (mate-view-other-x-run-1). The pointer is on `main` then, where `x` is
/// a letter for the composer.
#[test]
fn a_teammates_view_leaves_x_to_the_row_of_another_teammate() {
    for (label, at_work) in [
        ("mate-work-other-x-run-1", true),
        ("mate-view-other-x-run-1", false),
    ] {
        let run = RowEnds::mate(label);
        let mut boot = Boot::default();
        let (mut shell, _replies) = view_beside_beta(&mut boot, &run, at_work);
        run.compare(&shell.screen(), "view", &[1, 33, 37, 38, 39]);
        shell.key(Key::Down);
        run.compare(&shell.screen(), "beta", &[1, 33, 37, 38, 39]);
        shell.key(Key::Char('x'));
        let gone = [1, 34, 36, 38, 39];
        if at_work {
            run.compare(&shell.screen(), "beta-x", &[1, 33, 35, 37, 38, 39]);
            assert!(shell.tick(Instant::now() + Duration::from_secs(3)));
            run.compare(&shell.screen(), "beta-x-2s", &gone);
        } else {
            run.compare(&shell.screen(), "beta-x", &gone);
        }
        shell.key(Key::Char('x'));
        if !at_work {
            run.compare(&shell.screen(), "again-x", &gone);
        }
        assert_eq!(shell.composer.draft().text(), "x", "{label}");
    }
}

/// What the shell keeps for the view of a teammate goes with its row: it stays while the teammate
/// waits, and for the moment the row of a stopped one does. The view of one stopped at work ends
/// as a stopped sub-agent's.
#[test]
fn what_a_teammates_view_shows_is_kept_with_its_row() {
    let run = RowEnds::mate("teammate-view-run-2");
    let turns = vec![run.main(0), run.main(1), vec![], vec![]];
    let mut provider = row_provider(12, turns);
    let first = provider.hold_prompt(MATE_TASK);
    let _second = provider.hold_prompt("toolu_m_read");
    let mut boot = Boot::default();
    let (mut shell, record, _open) = mate_view(&mut boot, provider);
    first.send(run.child("MATE_ALPHA", 1)).unwrap();
    shell.wait(|_| record.provider.requests().len() == 4);
    shell.tick(Instant::now());
    assert_eq!(shell.conversation.kept_agent_views(), 1);
    // Back to the list, where x stops it.
    for key in [Key::Up, Key::Enter, Key::Down, Key::Down, Key::Char('x')] {
        shell.key(key);
    }
    assert!(pointed(&shell).contains("stopped"), "{:#?}", agents(&shell));
    shell.key(Key::Enter);
    let screen = shell.screen();
    assert_eq!(screen[12], "  Read 1 file", "{screen:#?}");
    assert_eq!(
        screen[14], "∷ Interrupted · What should Ryuzi do instead?",
        "{screen:#?}"
    );
    assert_eq!(spinner_status(&screen), None, "{screen:#?}");
    // The row's time is up, and the view closes with it.
    shell.wait(|s| agents(s).is_empty());
    assert!(!shows(&shell, "Viewing @alpha"), "{:#?}", shell.screen());
    assert_eq!(shell.conversation.kept_agent_views(), 0);
}

/// A view closes with its teammate's row whatever reads the roster first: here x on another
/// teammate, once the stopped row's time is up and before the shell looks again by itself.
#[test]
fn a_view_closes_when_x_on_another_teammate_finds_its_own_gone() {
    let (alpha, beta) = (task("alpha"), task("beta"));
    let mut boot = Boot::default();
    let (mut shell, _record, replies) = team_shell(&mut boot, &["Go.", &alpha, &beta]);
    replies[0]
        .send(vec![spawn("alpha"), spawn("beta")])
        .unwrap();
    shell.enter("Go.");
    shell.wait(|s| !s.conversation.busy() && agents(s).len() == 2);
    for key in [Key::Down, Key::Down, Key::Char('x'), Key::Enter, Key::Down] {
        shell.key(key);
    }
    assert!(shows(&shell, "Viewing @alpha"), "{:#?}", shell.screen());
    assert!(pointed(&shell).starts_with("❯ ◯ beta"));
    thread::sleep(Duration::from_millis(3_100));
    shell.key(Key::Char('x'));
    let stopped = pointed(&shell);
    assert!(
        stopped.starts_with("❯ ◯ beta") && stopped.contains("stopped"),
        "{stopped}"
    );
    shell.enter("Hello.");
    assert_eq!(shell.composer.draft().text(), "");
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
        // The teammate's own request can be recorded after the lead's.
        let asked = requests
            .iter()
            .find(|request| request.messages.last() == Some(&user("Hello.")));
        let first = asked.and_then(|request| request.messages.first());
        let opening = if left { "Hello." } else { "Go." };
        assert_eq!(first, Some(&user(opening)), "left: {left}");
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
