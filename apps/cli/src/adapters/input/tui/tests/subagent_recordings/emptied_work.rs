//! As `emptied.rs` has it of agents, of the rest that starts in a conversation, outlasts its
//! emptying and is told to the Model then: a command, a monitor and a tool server's call in the
//! background, a job of the Session, and what waits for the next prompt. Each holds words or output
//! of the conversation it is from.

use super::super::super::Answer as Said;
use super::super::background_footer::monitoring;
use super::super::mcp_move::{moving, slow};
use super::super::panel::{rewind_turns, REWIND_ID};
use super::super::scheduled::{job, plant};
use super::emptied::{answered, got, moved, providers, question, By, Clear, Rewind, FOUND};
use super::*;
use crate::application::tools::workflow::{State, Watch};
use serde_json::json;

const CASES: [(By, bool); 4] = [
    (Clear, false),
    (Clear, true),
    (Rewind, false),
    (Rewind, true),
];

/// Whether `provider` was sent `words` after its first `before` requests.
fn told(provider: &Recording, before: usize, words: &str) -> bool {
    let requests = provider.requests();
    let mut later = requests.iter().skip(before);
    later.any(|request| format!("{:?}", request.messages).contains(words))
}

/// Empties the conversation, asks for the second Provider's Model and answers the question, if one
/// stands. What `comes` of the earlier work then starts a Turn there after a yes, and on the first
/// Provider after a no.
fn goes_by_a_yes_alone(
    (shell, record): (&mut Shell<'_>, &ToolRecord),
    second: &Recording,
    ((by, yes), scratch): ((By, bool), &Scratch),
    comes: impl FnOnce(),
) {
    by.empties(shell, scratch);
    let before = record.provider.requests().len();
    shell.enter("/model openai::far");
    let asked = answered(shell, yes);
    assert_eq!(moved(shell), yes || !asked);
    comes();
    shell.wait(|s| {
        (told(&record.provider, before, FOUND) || got(second, FOUND)) && !s.conversation.busy()
    });
    assert_eq!(got(second, FOUND), yes, "{by:?} asked {asked}");
    assert!(asked, "{by:?}");
}

/// A shell whose first Turn started what `call` starts, and the second Provider.
fn started<'a>(boot: &'a mut Boot, call: Content) -> (Shell<'a>, ToolRecord, Arc<Recording>) {
    let (first, second) = providers(vec![call]);
    let second = second.shared();
    let (mut shell, record) = monitoring(boot, first);
    shell.conversation.add_provider(second.clone());
    shell.prompt("Start it.");
    (shell, record, second)
}

fn command() -> Content {
    let input = json!({"command": "sleep 300", "description": FOUND, "run_in_background": true});
    tool_call("toolu_ran", "Bash", input)
}

fn monitor() -> Content {
    let input = json!({"command": "sleep 300", "description": FOUND, "timeout_ms": 300_000});
    tool_call("toolu_ran", "Monitor", input)
}

/// The end of a command or a monitor holds the description that the earlier Model gave it.
#[test]
fn a_commands_end_goes_to_another_provider_by_a_yes_alone() {
    for call in [command, monitor] {
        for case in CASES {
            let scratch = Scratch::new("emptied-command");
            let mut boot = Boot::default();
            let (mut shell, record, second) = started(&mut boot, call());
            goes_by_a_yes_alone((&mut shell, &record), &second, (case, &scratch), || {
                record.end_task(TASK, 0)
            });
        }
    }
}

/// The end of a tool server's call holds its whole answer.
#[test]
fn a_moved_calls_answer_goes_to_another_provider_by_a_yes_alone() {
    for (at, case) in CASES.into_iter().enumerate() {
        let scratch = Scratch::new("emptied-call");
        let turns = vec![slow("toolu_ran", FOUND), text("NOTED"), text("NOTED")];
        let mut boot = Boot::default();
        let mut moved = moving(&mut boot, &format!("emptied-{at}"), "none", turns);
        let (_, second) = providers(Vec::new());
        let second = second.shared();
        moved.shell.conversation.add_provider(second.clone());
        moved.shell.prompt("Start it.");
        let dir = moved.dir.0.clone();
        goes_by_a_yes_alone(
            (&mut moved.shell, &moved.record),
            &second,
            (case, &scratch),
            || std::fs::write(dir.join(format!("release-{FOUND}")), "").unwrap(),
        );
    }
}

/// A job of the Session runs the prompt it was made with, once it is due.
#[test]
fn a_jobs_prompt_goes_to_another_provider_by_a_yes_alone() {
    for case in CASES {
        let scratch = Scratch::new("emptied-job");
        let mut boot = Boot::default();
        let (mut shell, record, second) = started(&mut boot, text("NOTED").remove(0));
        plant(&record, job(FOUND, 0.0));
        goes_by_a_yes_alone((&mut shell, &record), &second, (case, &scratch), || ());
    }
}

/// A shell in Session [`REWIND_ID`] and the second Provider.
fn with_second<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
) -> (Shell<'a>, ToolRecord, Arc<Recording>) {
    let extra = vec![text("NOTED"), text("NOTED")];
    let (mut shell, record) = rewind_turns(boot, scratch, 1, extra);
    let (_, second) = providers(Vec::new());
    let second = second.shared();
    shell.conversation.add_provider(second.clone());
    (shell, record, second)
}

/// Puts a due job of Session `maker` in the file of saved jobs.
fn save_job(record: &ToolRecord, scratch: &Scratch, maker: &str) {
    let mut due = job(FOUND, 0.0);
    due.durable = true;
    due.session = Some(maker.into());
    let task = json!({"id": due.id, "cron": due.cron, "prompt": due.prompt, "createdAt": 0,
        "createdBySessionId": maker, "createdByPid": 1, "createdInProject": scratch.0,
        "createdUnderSignIn": "none"});
    let file = scratch.0.join(".ryuzi").join("scheduled_tasks.json");
    let tasks = json!({ "tasks": [task] }).to_string();
    (record.files.lock().unwrap()).push((file, tasks.into_bytes()));
    plant(record, due);
}

/// A job that the project's file keeps holds words of the conversation that made it all the same.
#[test]
fn a_saved_jobs_prompt_goes_to_another_provider_by_a_yes_alone() {
    for case in CASES {
        let scratch = Scratch::new("emptied-saved-job");
        let mut boot = Boot::default();
        let (mut shell, record, second) = with_second(&mut boot, &scratch);
        save_job(&record, &scratch, REWIND_ID);
        goes_by_a_yes_alone((&mut shell, &record), &second, (case, &scratch), || ());
    }
}

/// The saved job of a conversation that /resume left still runs in this shell, so it is asked about
/// in the one that /resume went to.
#[test]
fn a_saved_job_is_asked_about_after_another_session_was_resumed() {
    for yes in [false, true] {
        let scratch = Scratch::new("emptied-job-left");
        let mut boot = Boot::default();
        let (mut shell, record, second) = with_second(&mut boot, &scratch);
        Clear.empties(&mut shell, &scratch);
        shell.prompt("Say hello.");
        let left = shell.session.clone();
        assert_ne!(left, REWIND_ID);
        shell.session_data = Some(scratch.0.clone());
        let proceed = |_: &Shell<'_>, _: &Dialog| Ok(Said::Proceed);
        let resumed = shell.resume_selected(Resume::Previous(REWIND_ID.into()), None, proceed);
        assert!(resumed.unwrap());
        assert_eq!(shell.session, REWIND_ID);
        save_job(&record, &scratch, &left);
        let case = ((Rewind, yes), &scratch);
        goes_by_a_yes_alone((&mut shell, &record), &second, case, || ());
    }
}

/// A Session that the person declined to resume was never in hand here: its saved job is asked about
/// once /resume went there, and not before.
#[test]
fn a_saved_job_of_a_session_that_resume_did_not_go_to_is_not_asked_about() {
    const OTHER: &str = "0b5f6a52-6a0e-4c53-9d0c-3f1f2a7f9e11";
    for resumes in [false, true] {
        let scratch = Scratch::new("emptied-job-declined");
        let mut boot = Boot::default();
        let (mut shell, record, _second) = with_second(&mut boot, &scratch);
        let journal = |id: &str| crate::adapters::output::journal::path(&scratch.0, &scratch.0, id);
        std::fs::copy(journal(REWIND_ID), journal(OTHER)).unwrap();
        Rewind.empties(&mut shell, &scratch);
        shell.enter("/model openai::far");
        assert!(moved(&shell));
        let ask = |_: &Shell<'_>, dialog: &Dialog| {
            assert!(matches!(dialog, Dialog::Transfer(_)));
            Ok(match resumes {
                true => Said::Proceed,
                false => Said::Erase(quit(0)),
            })
        };
        let resumed = shell.resume_selected(Resume::Previous(OTHER.into()), None, ask);
        assert_eq!(resumed.unwrap(), resumes);
        save_job(&record, &scratch, OTHER);
        if resumes {
            Rewind.empties(&mut shell, &scratch);
        }
        let first = record.provider.requests()[0].model.clone();
        shell.enter(&format!("/model anthropic::{first}"));
        assert_eq!(question(&shell).is_some(), resumes);
        assert_eq!(moved(&shell), resumes);
    }
}

/// One of another Session, perhaps of an earlier day, is not asked about at each change.
#[test]
fn a_saved_job_of_another_session_is_not_asked_about() {
    for by in [Clear, Rewind] {
        let scratch = Scratch::new("emptied-others-job");
        let mut boot = Boot::default();
        let (mut shell, record, second) = with_second(&mut boot, &scratch);
        save_job(&record, &scratch, "another");
        by.empties(&mut shell, &scratch);
        shell.enter("/model openai::far");
        assert_eq!(question(&shell), None, "{by:?}");
        assert!(moved(&shell), "{by:?}");
        shell.wait(|s| got(&second, FOUND) && !s.conversation.busy());
    }
}

/// Sends the next prompt after asking for the second Provider's Model: the note that holds `words`
/// goes with it there after a yes, and to the first Provider after a no.
fn waits_for_a_yes(
    (shell, record): (&mut Shell<'_>, &ToolRecord),
    second: &Recording,
    (yes, scratch): (bool, &Scratch),
    words: &str,
) {
    let before = record.provider.requests().len();
    shell.enter("/model openai::far");
    let asked = answered(shell, yes);
    assert_eq!(moved(shell), yes || !asked);
    shell.prompt("Go on.");
    assert_eq!(got(second, words), yes, "asked {asked}");
    assert_eq!(told(&record.provider, before, words), !yes);
    assert!(asked);
    // Told once, it is not asked about again.
    Rewind.empties(shell, scratch);
    let first = format!("anthropic::{}", record.provider.requests()[0].model);
    let other = if yes { &first } else { "openai::far" };
    shell.enter(&format!("/model {other}"));
    assert_eq!(question(shell), None);
    assert_ne!(moved(shell), yes);
}

/// What the next prompt tells of a workflow that the person stopped, or of a tool server's call.
#[test]
fn a_stop_that_waits_goes_to_another_provider_by_a_yes_alone() {
    for yes in [false, true] {
        let scratch = Scratch::new("emptied-stop");
        let mut boot = Boot::default();
        let (mut shell, record, second) = started(&mut boot, text("NOTED").remove(0));
        let watch = Watch::standing("w1", FOUND, State::Running);
        shell.conversation.list_run(watch);
        Rewind.empties(&mut shell, &scratch);
        for key in [Key::Down, Key::Char('x')] {
            shell.key(key);
        }
        waits_for_a_yes(
            (&mut shell, &record),
            &second,
            (yes, &scratch),
            "stopped a background workflow",
        );
    }
    for yes in [false, true] {
        let turns = vec![slow("toolu_ran", FOUND), text("NOTED"), text("NOTED")];
        let scratch = Scratch::new("emptied-stop-call");
        let mut boot = Boot::default();
        let mut moved = moving(&mut boot, &format!("emptied-stop-{yes}"), "none", turns);
        let (_, second) = providers(Vec::new());
        let second = second.shared();
        moved.shell.conversation.add_provider(second.clone());
        moved.shell.prompt("Start it.");
        moved.shell.enter("/tasks");
        moved.shell.key(Key::Char('x'));
        moved.shell.key(Key::Esc);
        Rewind.empties(&mut moved.shell, &scratch);
        let session = (&mut moved.shell, &moved.record);
        waits_for_a_yes(
            session,
            &second,
            (yes, &scratch),
            "stopped a tool server's call",
        );
    }
}

/// What the next prompt tells of a file that a rewind of the files alone wrote back: its lines.
#[test]
fn a_restored_files_lines_go_to_another_provider_by_a_yes_alone() {
    for yes in [false, true] {
        let scratch = Scratch::new("emptied-file");
        let mut boot = Boot::default();
        let extra = vec![text("NOTED"), text("NOTED")];
        let (mut shell, record) = rewind_turns(&mut boot, &scratch, 2, extra);
        let (_, second) = providers(Vec::new());
        let second = second.shared();
        shell.conversation.add_provider(second.clone());
        std::fs::write(
            scratch.0.join("notes.txt"),
            "line one\nEDITED\nline three\n",
        )
        .unwrap();
        shell.enter("/rewind");
        for key in [Key::Up, Key::Enter, Key::Char('3')] {
            shell.key(key);
        }
        Rewind.empties(&mut shell, &scratch);
        waits_for_a_yes(
            (&mut shell, &record),
            &second,
            (yes, &scratch),
            "changed on disk",
        );
    }
}

/// Neither what ended and was told, nor a job that the project's file keeps without saying which
/// Session made it, is asked about.
#[test]
fn nothing_is_asked_about_what_holds_nothing_of_the_conversation() {
    for by in [Clear, Rewind] {
        let scratch = Scratch::new("emptied-nothing");
        let mut boot = Boot::default();
        let (mut shell, record, second) = started(&mut boot, command());
        record.end_task(TASK, 0);
        shell.wait(|s| record.provider.requests().len() == 3 && !s.conversation.busy());
        let mut durable = job(FOUND, f64::MAX);
        durable.durable = true;
        plant(&record, durable);
        by.empties(&mut shell, &scratch);
        shell.enter("/model openai::far");
        assert_eq!(question(&shell), None, "{by:?}");
        assert!(moved(&shell), "{by:?}");
        shell.prompt("Say hello.");
        assert!(got(&second, "Say hello.") && !got(&second, FOUND));
    }
}
