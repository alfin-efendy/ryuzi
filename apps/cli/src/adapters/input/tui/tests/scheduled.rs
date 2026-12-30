//! The Cron tools' jobs in the shell (F12 R73): when a due job runs, and when it waits. The jobs
//! are put into the Session with the time they are due, so that no test waits for a minute.
use super::*;
use crate::application::tools::cron::Job;

const PROMPT: &str = "Say the fire word.";

/// A one-shot job of the Session due at `next`, in milliseconds since the Unix epoch.
pub(super) fn job(prompt: &str, next: f64) -> Job {
    Job {
        wake_up: None,
        agent: None,
        session: None,
        id: "0123abcd".into(),
        cron: "7 * * * *".into(),
        prompt: prompt.into(),
        created_at: 0,
        recurring: false,
        max_age: None,
        durable: false,
        last_fired_at: None,
        next: Some(next),
    }
}

pub(super) fn plant(record: &ToolRecord, job: Job) {
    crate::application::tools::judged(&record.judgement).plant_job(job);
}

fn rows_with<'a>(shell: &'a Shell<'_>, text: &str) -> Vec<&'a Entry> {
    let rows = shell.transcript.iter();
    rows.filter(|entry| matches!(entry, Entry::Row(row) if row.contains(text)))
        .collect()
}

const HOUR: i64 = 3_600_000;

/// A one-shot job of `cron` that an earlier Session of this Workspace saved at `made`.
fn saved(id: &str, cron: &str, prompt: &str, made: i64) -> serde_json::Value {
    serde_json::json!({"id": id, "cron": cron, "prompt": prompt, "createdAt": made,
        "createdBySessionId": "11111111-2222-4333-8444-555555555555", "createdByPid": 1,
        "createdInProject": fixture_path!("ws"), "createdUnderSignIn": "none"})
}

fn tasks_file() -> PathBuf {
    PathBuf::from(fixture_path!("ws", ".ryuzi", "scheduled_tasks.json"))
}

/// A shell opened on a Workspace whose durable file holds `tasks`.
fn shell_with_tasks<'a>(
    boot: &'a mut Boot,
    turns: Vec<Vec<Content>>,
    tasks: serde_json::Value,
) -> (Shell<'a>, ToolRecord) {
    let bytes = serde_json::json!({ "tasks": tasks }).to_string();
    tool_shell_with(
        boot,
        anthropic().turns(turns).shared(),
        Policy::default(),
        None,
        read_places(),
        vec![(tasks_file(), bytes.into_bytes())],
        true,
    )
}

/// The IDs of the jobs the durable file still holds.
fn kept(record: &ToolRecord) -> Vec<String> {
    let bytes = file(&record.files, &tasks_file()).unwrap();
    let file: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let tasks = file["tasks"].as_array().unwrap().iter();
    tasks
        .map(|task| task["id"].as_str().unwrap().to_owned())
        .collect()
}

/// cron-durable-120x40.json, missed: a one-shot job whose time passed while no shell was open is
/// put to the Model, which asks the user, and does not run. No row shows the note; the job leaves
/// the file and the others stay.
#[test]
fn a_missed_one_shot_job_is_asked_about_and_does_not_run() {
    let mut boot = Boot::default();
    let now = process::now_ms() as i64;
    let pinned = |at| crate::domain::cron::pinning(at, &|_| 0);
    let made = now - 2 * HOUR;
    let tasks = serde_json::json!([
        saved("00000001", &pinned(now - HOUR), PROMPT, made),
        saved("00000002", &pinned(now + HOUR), "Say it later.", made),
    ]);
    let turns = vec![text("Shall I still say it?")];
    let (mut shell, record) = shell_with_tasks(&mut boot, turns, tasks);
    shell.wait(|shell| record.provider.requests().len() == 1 && !shell.conversation.busy());
    let requests = record.provider.requests();
    let Some(Message::User(note)) = requests[0].messages.last() else {
        panic!("{:?}", requests[0].messages)
    };
    assert!(crate::domain::cron::is_missed_note(note), "{note}");
    assert!(note.contains(PROMPT) && !note.contains("Say it later."));
    let screen = shell.screen().join("\n");
    assert!(screen.contains("● Shall I still say it?"), "{screen}");
    for hidden in ["Running scheduled task", "missed", PROMPT] {
        assert!(!screen.contains(hidden), "{screen}");
    }
    assert_eq!(kept(&record), ["00000002"]);
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    assert!(!shell.conversation.busy());
    assert_eq!(record.provider.requests().len(), 1);
}

/// Missed jobs that the Model cannot be told of stay in the durable file for a later Session, and
/// no row speaks of them.
#[test]
fn missed_jobs_that_cannot_be_told_stay_in_the_file() {
    let mut boot = Boot::default();
    let now = process::now_ms() as i64;
    let cron = crate::domain::cron::pinning(now - HOUR, &|_| 0);
    let tasks = serde_json::json!([saved("00000001", &cron, PROMPT, now - 2 * HOUR)]);
    let (mut shell, record) = shell_with_tasks(&mut boot, vec![], tasks);
    shell.enter("/logout");
    let shown = shell.transcript.len();
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    assert!(!shell.conversation.busy());
    assert!(record.provider.requests().is_empty());
    assert_eq!(shell.transcript.len(), shown, "{:?}", shell.transcript);
    assert_eq!(kept(&record), ["00000001"]);
}

/// A reopened Session shows no more of a note on missed jobs than the live one did.
#[test]
fn a_reopened_session_hides_the_note_on_missed_jobs() {
    let missed = crate::domain::cron::Missed {
        cron: "7 9 * * *".into(),
        prompt: PROMPT.into(),
        created_at: 0,
    };
    let note = crate::domain::cron::missed_note(&[missed], &|_| 0);
    let records = [
        Record::Message(user(&note)),
        Record::Message(Message::Assistant("Shall I still say it?".into())),
    ];
    let entries = super::conversation::preview(&records);
    assert_eq!(entries, [Entry::reply("Shall I still say it?".to_owned())]);
}

/// cron-durable-120x40.json, last-run: the last run of a recurring job past its longest age shows
/// the same row and sends the prompt, and beside it the note that the job ended, which no row
/// shows. A `/loop` prompt keeps its expansion.
#[test]
fn the_last_run_of_a_recurring_job_says_that_it_ends() {
    let note = crate::domain::cron::last_run_note("00000001", "* * * * *", 720 * HOUR);
    for (prompt, sent) in [
        (PROMPT, note.clone()),
        (
            "/loop check the build",
            format!("## Input\n\ncheck the build\n\n{note}"),
        ),
    ] {
        let mut boot = Boot::default();
        let now = process::now_ms() as i64;
        let mut job = saved("00000001", "* * * * *", prompt, now - 721 * HOUR);
        job["recurring"] = true.into();
        job["maxAgeMs"] = (720 * HOUR).into();
        job["lastFiredAt"] = (now - HOUR).into();
        let turns = vec![text("Said for the last time.")];
        let (mut shell, record) =
            shell_with_tasks(&mut boot, turns, serde_json::json!([job.clone()]));
        let catalog = crate::domain::command::Catalog::new(Vec::new(), Vec::new(), false);
        shell.conversation.refresh_skills(catalog);
        shell.wait(|shell| record.provider.requests().len() == 1 && !shell.conversation.busy());
        assert_eq!(rows_with(&shell, "∷ Running scheduled task (").len(), 1);
        let requests = record.provider.requests();
        assert!(
            matches!(requests[0].messages.last(),
                Some(Message::ExpandedPrompt { line, metadata, body })
                    if line == prompt
                        && (prompt != PROMPT || *metadata == format!("{prompt}\n"))
                        && body.ends_with(&sent)),
            "{:?}",
            requests[0].messages
        );
        let screen = shell.screen().join("\n");
        assert!(!screen.contains("last time:"), "{screen}");
        assert!(kept(&record).is_empty());
    }
}

/// A drive that does not answer holds no frame: the durable file is looked at beside the shell,
/// which takes what the user types meanwhile. Its job runs once it answers, and leaves the draft.
#[test]
fn no_frame_waits_for_the_durable_file() {
    let scratch = Scratch::new("scheduled-slow-drive");
    let folder = scratch.0.join(".ryuzi");
    std::fs::create_dir(&folder).unwrap();
    let job = serde_json::json!({"id": "00000001", "cron": "* * * * *", "prompt": PROMPT,
        "createdAt": process::now_ms() as i64 - HOUR, "recurring": true});
    let tasks = serde_json::json!({ "tasks": [job] }).to_string();
    std::fs::write(folder.join("scheduled_tasks.json"), tasks).unwrap();
    let (answer, held) = std::sync::mpsc::channel();
    let (mut local, _) = tools::Local::for_task_test(&scratch.0);
    local.hold_beside = Some(held);
    let effects: Box<dyn Effects + Send> = Box::new(local);
    let places = Places {
        working: vec![scratch.0.clone()],
        home: None,
    };
    let actions = Actions::new(Policy::default(), places, effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let provider = anthropic().turns(vec![text("It ran.")]).shared();
    let conversation = talk(chat(std::slice::from_ref(&provider)))
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    for c in "Draft".chars() {
        shell.key(Key::Char(c));
        shell.tick(Instant::now());
    }
    assert_eq!(composer_row(&shell), "❯\u{a0}Draft");
    assert!(provider.requests().is_empty() && !shell.conversation.busy());
    answer.send(()).unwrap();
    shell.wait(|shell| provider.requests().len() == 1 && !shell.conversation.busy());
    assert_eq!(
        rows_with(&shell, "∷ Running scheduled task (").len(),
        1,
        "{:?}",
        shell.transcript
    );
    assert_eq!(composer_row(&shell), "❯\u{a0}Draft");
    let lock = folder.join("scheduled_tasks.lock");
    assert!(lock.exists());
    drop(shell);
    assert!(!lock.exists());
}

/// The note on missed jobs and a job of an earlier Session wait for an open dialog, and leave
/// what the user typed as it is.
#[test]
fn durable_jobs_wait_for_a_dialog_and_leave_the_draft() {
    let mut boot = Boot::default();
    let now = process::now_ms() as i64;
    let cron = crate::domain::cron::pinning(now - HOUR, &|_| 0);
    let mut late = saved("00000002", "* * * * *", "Say it again.", now - HOUR);
    late["recurring"] = true.into();
    let missed = saved("00000001", &cron, PROMPT, now - 2 * HOUR);
    let turns = vec![text("Shall I still say it?"), text("Again.")];
    let (mut shell, record) = shell_with_tasks(&mut boot, turns, serde_json::json!([missed, late]));
    for c in "Draft".chars() {
        shell.key(Key::Char(c));
    }
    shell.key(Key::Meta('p'));
    let dialog = shell.screen();
    assert!(shell.conversation.panel(WIDTH).is_some(), "{dialog:?}");
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    assert_eq!(shell.screen(), dialog);
    assert!(record.provider.requests().is_empty());
    shell.key(Key::Esc);
    shell.wait(|shell| record.provider.requests().len() == 2 && !shell.conversation.busy());
    let requests = record.provider.requests();
    assert!(
        matches!(requests[0].messages.last(), Some(Message::User(note))
            if crate::domain::cron::is_missed_note(note)),
        "{:?}",
        requests[0].messages
    );
    assert_eq!(rows_with(&shell, "Running scheduled task (").len(), 1);
    assert_eq!(composer_row(&shell), "❯\u{a0}Draft");
}

/// A shell on a Workspace with jobs in the durable file looks at it as it opens, before its first
/// Turn, and each second from then on, also while it has none to run itself: another shell's end
/// leaves it the jobs.
#[test]
fn the_shell_looks_each_second_while_the_file_holds_jobs() {
    let mut elsewhere = saved("00000001", "* * * * *", PROMPT, 0);
    elsewhere["createdInProject"] = fixture_path!("other").into();
    for (tasks, looks) in [
        (serde_json::json!([elsewhere]), true),
        (serde_json::json!([]), false),
    ] {
        let mut boot = Boot::default();
        let (shell, record) = shell_with_tasks(&mut boot, vec![], tasks);
        let now = Instant::now();
        let next = shell.conversation.deadline(now);
        let soon = next.is_some_and(|at| at <= now + Duration::from_secs(1));
        assert_eq!(soon, looks, "{next:?}");
        assert!(record.provider.requests().is_empty());
    }
}

const TICK: &str = "check the build";

/// A reply that calls ScheduleWakeup with `input`.
fn wake(id: &str, input: serde_json::Value) -> Vec<Content> {
    let serde_json::Value::Object(input) = input else {
        unreachable!()
    };
    vec![Content::ToolUse(ToolUse {
        id: id.into(),
        name: "ScheduleWakeup".into(),
        input,
    })]
}

/// A reply that schedules the next tick of `prompt`, marked as `noop` when given.
fn pace(id: &str, prompt: &str, noop: Option<bool>) -> Vec<Content> {
    let mut input =
        serde_json::json!({"delaySeconds": 60, "reason": "Watching.", "prompt": prompt});
    if let Some(noop) = noop {
        input["noop"] = noop.into();
    }
    wake(id, input)
}

/// Makes the pending wake-up due, lets the shell take it up and waits until `requests` requests
/// were answered.
fn fire(shell: &mut Shell<'_>, record: &ToolRecord, requests: usize) {
    crate::application::tools::judged(&record.judgement).due_wake_ups();
    shell.tick(Instant::now());
    shell.wait(|shell| record.provider.requests().len() == requests && !shell.conversation.busy());
}

/// The wake-up rows the screen shows.
fn resumed(shell: &Shell<'_>) -> Vec<String> {
    let rows = shell.screen().into_iter();
    rows.filter(|row| row.starts_with("∷ Ryuzi resuming /loop wakeup ("))
        .collect()
}

/// loop-120x40.json, tty-noop: a due wake-up shows its row and runs its prompt as the user's text;
/// ticks marked unchanged are folded under the next tick's row, which counts them since the first,
/// and the prompt is sent behind a note that counts them; after a changed tick the next row stands
/// on its own; the detailed transcript shows every tick.
#[test]
fn a_wake_up_runs_its_prompt_and_unchanged_ticks_fold() {
    let mut boot = Boot::default();
    let turns = vec![
        pace("a", TICK, None),
        text("SCHEDULED-LOOP"),
        pace("b", TICK, Some(true)),
        text("TICK-ONE-QUIET"),
        pace("c", TICK, Some(true)),
        text("TICK-TWO-QUIET"),
        pace("d", TICK, Some(false)),
        text("TICK-THREE-WORK"),
        wake("e", serde_json::json!({"stop": true})),
        text("LOOP-STOPPED"),
    ];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.prompt("Watch the build.");
    assert!(resumed(&shell).is_empty());

    fire(&mut shell, &record, 4);
    let first = resumed(&shell);
    let [first] = first.as_slice() else {
        panic!("{first:?}")
    };
    let when = first
        .strip_prefix("∷ Ryuzi resuming /loop wakeup (")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("{first}"));
    let screen = shell.screen().join("\n");
    assert!(screen.contains("● TICK-ONE-QUIET"), "{screen}");
    assert!(!screen.contains("❯ check the build"), "{screen}");
    let requests = record.provider.requests();
    assert_eq!(requests[2].messages.last(), Some(&user(TICK)));

    fire(&mut shell, &record, 6);
    let rows = resumed(&shell);
    let [second] = rows.as_slice() else {
        panic!("{rows:?}")
    };
    let since = format!(" \u{b7} 1 no-op tick since {when}");
    assert!(second.ends_with(&since), "{second}");
    let screen = shell.screen().join("\n");
    assert!(!screen.contains("TICK-ONE-QUIET"), "{screen}");
    assert!(screen.contains("● SCHEDULED-LOOP"), "{screen}");
    let requests = record.provider.requests();
    let noted = |request: usize, start: &str| {
        matches!(requests[request].messages.last(),
            Some(Message::ExpandedPrompt { metadata, body, .. })
                if metadata.starts_with(start) && body == TICK)
    };
    assert!(noted(4, "[1 earlier /loop wakeup "), "{:?}", requests[4]);

    fire(&mut shell, &record, 8);
    let rows = resumed(&shell);
    let [third] = rows.as_slice() else {
        panic!("{rows:?}")
    };
    let since = format!(" \u{b7} 2 no-op ticks since {when}");
    assert!(third.ends_with(&since), "{third}");
    let requests = record.provider.requests();
    assert!(
        matches!(requests[6].messages.last(),
            Some(Message::ExpandedPrompt { metadata, .. })
                if metadata.starts_with("[2 earlier /loop wakeups ")),
        "{:?}",
        requests[6]
    );
    let third = third.clone();

    fire(&mut shell, &record, 10);
    let rows = resumed(&shell);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0], third);
    assert!(!rows[1].contains("no-op"), "{rows:?}");
    let requests = record.provider.requests();
    assert_eq!(requests[8].messages.last(), Some(&user(TICK)));
    let stopped = format!("{:?}", requests[9].messages.last().unwrap());
    assert!(stopped.contains("no pending wakeup to cancel"), "{stopped}");

    shell.key(Key::CtrlO);
    let detailed = shell.screen().join("\n");
    assert_eq!(resumed(&shell).len(), 4, "{detailed}");
    for reply in ["TICK-ONE-QUIET", "TICK-TWO-QUIET", "TICK-THREE-WORK"] {
        assert!(detailed.contains(reply), "{detailed}");
    }
    shell.key(Key::CtrlO);
    assert_eq!(resumed(&shell).len(), 2);
}

/// A folded tick that edited a file is read back with the detailed transcript, its change with it.
#[test]
fn the_detailed_transcript_shows_a_folded_tick_that_edited_a_file() {
    let file = fixture_path!("ws", "state.txt");
    let serde_json::Value::Object(input) =
        serde_json::json!({"file_path": file, "old_string": "before", "new_string": "TICK-STATE"})
    else {
        unreachable!()
    };
    let edit = Content::ToolUse(ToolUse {
        id: "edit".into(),
        name: "Edit".into(),
        input,
    });
    let turns = vec![
        pace("a", TICK, None),
        text("Scheduled."),
        vec![read_call("read", file)],
        vec![edit],
        pace("b", TICK, Some(true)),
        text("TICK-ONE-QUIET"),
        pace("c", TICK, Some(true)),
        text("TICK-TWO-QUIET"),
    ];
    let mut boot = Boot::default();
    let mut policy = Policy::default();
    policy.mode = permission::Mode::AcceptEdits;
    let places = Places {
        working: vec![std::path::PathBuf::from(fixture_path!("ws"))],
        home: None,
    };
    let files = vec![(file.into(), b"before".to_vec())];
    let (mut shell, record) = tool_shell_in(&mut boot, turns, policy, None, places, files);
    shell.prompt("Watch the build.");
    fire(&mut shell, &record, 6);
    fire(&mut shell, &record, 8);
    let screen = shell.screen().join("\n");
    assert!(!screen.contains("TICK-STATE"), "{screen}");

    shell.key(Key::CtrlO);
    let detailed = shell.screen().join("\n");
    assert!(detailed.contains("TICK-STATE"), "{detailed}");
}

/// A tick after which the user wrote is not folded away.
#[test]
fn a_tick_the_user_answered_is_not_folded() {
    let mut boot = Boot::default();
    let turns = vec![
        pace("a", TICK, None),
        text("Scheduled."),
        pace("b", TICK, Some(true)),
        text("TICK-ONE-QUIET"),
        text("Answer."),
        pace("c", TICK, Some(true)),
        text("TICK-TWO-QUIET"),
    ];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.prompt("Watch the build.");
    fire(&mut shell, &record, 4);
    shell.prompt("Anything yet?");
    fire(&mut shell, &record, 7);
    let rows = resumed(&shell);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(!rows[1].contains("no-op"), "{rows:?}");
    let requests = record.provider.requests();
    assert_eq!(requests[5].messages.last(), Some(&user(TICK)));
}

/// Whether `screen` says that the pending wake-up is cancelled.
fn cancelled(screen: &[String]) -> bool {
    let mut rows = screen.iter();
    rows.any(|row| row.trim() == "Pending wakeup cancelled")
}

/// loop-lifetime-120x40.json, ctrl-c and ctrl-c-draft: Ctrl+C at the idle prompt cancels the
/// pending wake-up and nothing else: the draft stays, and only the presses after it clear the
/// draft and exit.
#[test]
fn ctrl_c_cancels_the_pending_wake_up_before_anything_else() {
    for draft in ["", "A draft."] {
        let mut boot = Boot::default();
        let turns = vec![pace("a", TICK, None), text("Scheduled.")];
        let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
        shell.prompt("Watch the build.");
        for c in draft.chars() {
            shell.key(Key::Char(c));
        }
        let armed = |shell: &Shell<'_>| shell.screen()[39] == "  Press Ctrl-C again to exit";
        assert_eq!(shell.key(Key::CtrlC), []);
        let screen = shell.screen();
        assert!(cancelled(&screen), "{screen:#?}");
        assert!(!armed(&shell), "{screen:#?}");
        assert_eq!(shell.composer.draft().text(), draft);
        crate::application::tools::judged(&record.judgement).due_wake_ups();
        for _ in 0..5 {
            shell.tick(Instant::now());
        }
        assert!(!shell.conversation.busy());
        assert_eq!(record.provider.requests().len(), 2);

        assert_eq!(shell.key(Key::CtrlC), []);
        assert!(armed(&shell), "{:#?}", shell.screen());
        assert_eq!(shell.composer.draft().text(), "");
        assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
    }
}

/// Ctrl+C in a panel closes it and leaves the pending wake-up (chunk-7efwbsvy.js `wr`; not
/// measured).
#[test]
fn ctrl_c_in_a_panel_leaves_the_pending_wake_up() {
    let mut boot = Boot::default();
    let turns = vec![pace("a", TICK, None), text("Scheduled.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.prompt("Watch the build.");
    shell.enter("/permissions");
    assert!(shell.conversation.panel_open());
    shell.key(Key::CtrlC);
    assert!(!cancelled(&shell.screen()));
    let judgement = crate::application::tools::judged(&record.judgement);
    assert_eq!(judgement.cancel_wake_ups(), 1);
}

/// loop-120x40.json, tty-esc: Esc on an empty composer cancels the pending wake-up and says so.
#[test]
fn escape_cancels_the_pending_wake_up() {
    let mut boot = Boot::default();
    let turns = vec![pace("a", TICK, None), text("Scheduled.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.prompt("Watch the build.");
    // Esc that leaves shell mode is the composer's alone (chunk-7efwbsvy.js `isEscapeTaken`).
    shell.key(Key::Char('!'));
    shell.key(Key::Esc);
    assert!(!shell.composer.shell_mode());
    assert!(!cancelled(&shell.screen()));
    shell.key(Key::Esc);
    let screen = shell.screen();
    assert!(cancelled(&screen), "{screen:#?}");
    crate::application::tools::judged(&record.judgement).due_wake_ups();
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    assert!(!shell.conversation.busy());
    assert_eq!(record.provider.requests().len(), 2);
}

/// Esc that stops a Turn cancels the wake-up the Turn set as well, and says so
/// (chunk-7efwbsvy.js `wr`, chunk-3cxhyny5.js `i1t`; not measured).
#[test]
fn escape_that_stops_a_turn_cancels_its_wake_up() {
    let mut boot = Boot::default();
    // The call's reply comes at once; the one after it waits at the gate.
    let (provider, release) = anthropic()
        .turns(vec![pace("a", TICK, None)])
        .gated(&["Scheduled."]);
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    shell.enter("Watch the build.");
    shell.wait(|_| record.provider.requests().len() == 2);
    shell.key(Key::Esc);
    let screen = shell.screen();
    assert!(
        screen
            .iter()
            .any(|row| row.trim() == "Pending wakeup cancelled"),
        "{screen:#?}"
    );
    (0..3).for_each(|_| release.send(()).unwrap());
    shell.wait(|shell| !shell.conversation.busy() && shell.conversation.can_resume());
    crate::application::tools::judged(&record.judgement).due_wake_ups();
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    assert!(!shell.conversation.busy());
    assert_eq!(record.provider.requests().len(), 2);
}

/// Of the two keys that send a queued prompt in place of the running Turn, Esc cancels the
/// pending wake-up; the send key leaves it, as it is no abort (chunk-7efwbsvy.js `_rt` names
/// Esc and Ctrl+C alone).
#[test]
fn only_escape_cancels_the_wake_up_as_a_queued_prompt_is_sent() {
    for key in [Key::Esc, Key::SendNow] {
        let mut boot = Boot::default();
        let (provider, release) = anthropic()
            .turns(vec![pace("a", TICK, None)])
            .gated(&["Scheduled."]);
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            provider.shared(),
            Policy::default(),
            None,
            read_places(),
            vec![],
            true,
        );
        shell.enter("Watch the build.");
        shell.wait(|_| record.provider.requests().len() == 2);
        shell.enter("Instead.");
        shell.key(key);
        // Enough for the interrupted reply's stream and the next one's.
        (0..6).for_each(|_| release.send(()).unwrap());
        shell.wait(|shell| {
            record.provider.requests().len() == 3
                && !shell.conversation.busy()
                && shell.conversation.can_resume()
        });
        let pending = crate::application::tools::judged(&record.judgement).cancel_wake_ups();
        assert_eq!(pending, usize::from(key == Key::SendNow), "{key:?}");
    }
}

/// loop-120x40.json, tty-no-rearm and tty-keepalive: a tick that calls ScheduleWakeup for
/// nothing ends the loop; with RYUZI_LOOP_KEEPALIVE it is given one fallback wake-up.
#[test]
fn the_keepalive_gives_a_tick_that_scheduled_nothing_one_fallback() {
    for keepalive in [false, true] {
        let mut boot = Boot::default();
        let turns = vec![
            pace("a", TICK, None),
            text("Scheduled."),
            text("TICK-NOT-REARMED"),
            wake("s", serde_json::json!({"stop": true})),
            text("LOOP-STOPPED"),
        ];
        let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
        crate::application::tools::judged(&record.judgement).keep_loops = keepalive;
        shell.prompt("Watch the build.");
        fire(&mut shell, &record, 3);
        shell.prompt("Stop it.");
        let requests = record.provider.requests();
        let stopped = format!("{:?}", requests[4].messages.last().unwrap());
        let said = match keepalive {
            true => "cancelled 1 pending wakeup(s)",
            false => "no pending wakeup to cancel",
        };
        assert!(stopped.contains(said), "{keepalive}: {stopped}");
    }
}

/// A tick whose request failed keeps its loop with the same fallback, also without
/// RYUZI_LOOP_KEEPALIVE (the source's `useScheduledTasks`: `isApiErrorMessage` beside the
/// switch, before chunk-3cxhyny5.js `s7l`; not measured).
#[test]
fn a_tick_whose_request_failed_is_given_one_fallback() {
    let mut boot = Boot::default();
    let (provider, release) = anthropic()
        .turns(vec![pace("a", TICK, None), text("Scheduled.")])
        .scripted(vec![], Some(answered(400, "failed")));
    drop(release);
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    shell.prompt("Watch the build.");
    fire(&mut shell, &record, 3);
    let screen = shell.screen().join("\n");
    assert!(screen.contains("API Error: 400"), "{screen}");
    let judgement = crate::application::tools::judged(&record.judgement);
    assert_eq!(judgement.cancel_wake_ups(), 1);
}

/// loop-120x40.json, tty-noop (the submitted prompt): a typed /loop is sent as the command's
/// tags and its instruction, and the transcript shows what was typed.
#[test]
fn a_typed_loop_command_sends_its_instruction() {
    let mut boot = Boot::default();
    let turns = vec![text("Looping.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.prompt("/loop check the build");
    let screen = shell.screen().join("\n");
    assert!(screen.contains("❯ /loop check the build"), "{screen}");
    let requests = record.provider.requests();
    assert!(
        matches!(requests[0].messages.last(),
            Some(Message::ExpandedPrompt { metadata, body, .. })
                if metadata.starts_with("<command-message>loop</command-message>")
                    && body.ends_with("## Input\n\ncheck the build")),
        "{:?}",
        requests[0].messages
    );
}

/// A due `/loop` prompt is expanded as a typed one is, and echoed (loop-120x40.json,
/// tty-no-rearm).
#[test]
fn a_due_loop_command_is_expanded_and_echoed() {
    let mut boot = Boot::default();
    let turns = vec![
        pace("a", "/loop check the build", None),
        text("Scheduled."),
        text("TICK"),
    ];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    // The Session's skills hold the bundled commands, as a launch with slash commands gives them.
    let catalog = crate::domain::command::Catalog::new(Vec::new(), Vec::new(), false);
    shell.conversation.refresh_skills(catalog);
    shell.prompt("Watch the build.");
    fire(&mut shell, &record, 3);
    let screen = shell.screen().join("\n");
    assert!(screen.contains("❯ /loop check the build"), "{screen}");
    let requests = record.provider.requests();
    assert!(
        matches!(requests[2].messages.last(),
            Some(Message::ExpandedPrompt { line, metadata, body })
                if line == "/loop check the build"
                    && metadata.starts_with("<command-message>loop</command-message>")
                    && body.ends_with("## Input\n\ncheck the build")),
        "{:?}",
        requests[2].messages
    );
}

/// loop-lifetime-print.json, changing: a wake-up of a loop over loop.md takes the file up as it is
/// then. The first tick is given the tasks and an unchanged file is only referred to; a changed
/// one is given anew; without a file the autonomous check stands in, and the profile's file is
/// taken once it is there.
#[test]
fn a_due_loop_over_loop_md_follows_the_file() {
    follow_loop_md("changing", 5);
    let profile = crate::adapters::output::profile::data_dir().unwrap();
    std::fs::remove_file(profile.join("loop.md")).unwrap();
}

/// loop-lifetime-print.json, shrinking: a file cut down to the part before its own `---` is given
/// anew too.
#[test]
fn a_due_loop_over_a_shortened_loop_md_is_given_what_is_left() {
    follow_loop_md("shrinking", 2);
}

/// Runs the `ticks` wake-ups of the recorded print case `name` and holds each against its request.
fn follow_loop_md(name: &str, ticks: usize) {
    let recorded: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/loop-lifetime-print.json"
    ))
    .unwrap();
    let cases = recorded["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["name"] == name).unwrap();
    let replies = case["scriptedReplies"].as_array().unwrap();
    let turns = replies.iter().map(|reply| match &reply["toolUse"] {
        serde_json::Value::Null => text(reply["text"].as_str().unwrap()),
        call => wake(call["id"].as_str().unwrap(), call["input"].clone()),
    });
    let scratch = Scratch::new(&format!("loop-md-{name}"));
    let workspace = scratch.0.join("ws");
    let profile = crate::adapters::output::profile::data_dir().unwrap();
    let place = |name: &str| match name.strip_prefix(r"{profile}\") {
        Some(name) => profile.join(name),
        None => workspace.join(
            name.replace(r"{ws}\.claude", ".ryuzi")
                .replace('\\', std::path::MAIN_SEPARATOR_STR),
        ),
    };
    let put = |files: &serde_json::Value| {
        for (name, content) in files.as_object().unwrap() {
            let path = place(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            match content.as_str() {
                Some(text) => std::fs::write(path, text).unwrap(),
                None => std::fs::remove_file(path).unwrap(),
            }
        }
    };
    put(&case["workspaceFiles"]);
    let places = Places {
        working: vec![workspace.clone()],
        home: None,
    };
    let mut boot = Boot::default();
    let turns = turns.collect();
    let (mut shell, record) =
        tool_shell_in(&mut boot, turns, Policy::default(), None, places, vec![]);
    shell.prompt("/loop");

    let requests = case["observed"]["requests"].as_array().unwrap();
    let changes = case["fileChanges"].as_array().unwrap();
    let mut seen = 0;
    for request in requests.iter().skip(2).step_by(2) {
        let n = request["n"].as_u64().unwrap();
        for change in changes
            .iter()
            .filter(|change| change["afterRequest"] == n - 1)
        {
            put(&change["files"]);
        }
        fire(&mut shell, &record, n as usize + 1);
        let sent = &record.provider.requests()[n as usize - 1];
        let Some(Message::User(sent)) = sent.messages.last() else {
            panic!("{n}: {:?}", sent.messages.last())
        };
        let holds = &request["newMessages"][0]["content"][0]["holds"];
        let tasks = holds["tasks"].as_array();
        for (word, task) in [
            ("WORKSPACE-TASK", "WORKSPACE-TASK: tidy the notes."),
            ("CHANGED-TASK", "CHANGED-TASK: water the plants."),
            ("PROFILE-TASK", "PROFILE-TASK: sort the photos."),
            ("FIRST-TASK", "FIRST-TASK: tidy the notes."),
            ("SECOND-TASK", "SECOND-TASK: water the plants."),
        ] {
            let given = tasks.is_some_and(|tasks| tasks.iter().any(|task| task == word));
            assert_eq!(sent.contains(task), given, "{n}: {sent}");
        }
        if let Some(file) = holds["file"][0].as_str() {
            let file = place(file);
            assert!(sent.contains(&*file.to_string_lossy()), "{n}: {sent}");
        }
        let alone = sent.starts_with("# Autonomous loop check");
        assert_eq!(holds["autonomousCheck"], alone, "{n}: {sent}");
        let referred = sent.starts_with("# The tasks of this loop, unchanged");
        assert_eq!(referred, tasks.is_none() && !alone, "{n}: {sent}");
        assert!(sent.contains("<<loop.md-dynamic>>"), "{n}: {sent}");
        seen += 1;
    }
    assert_eq!(seen, ticks);
}

/// The wake-up the call `a` set for `at`, as the folder of the job `job` keeps it, taken over by
/// `shell` as the process of that background Session does. Where it is kept.
fn take_over(shell: &mut Shell<'_>, job: &str, at: i64) -> PathBuf {
    let jobs = crate::adapters::output::profile::data_dir().unwrap();
    let folder = jobs.join("jobs").join(job);
    std::fs::create_dir_all(&folder).unwrap();
    let kept = serde_json::json!(
        {"toolUseId": "a", "scheduledFor": at, "chainStartedAt": at - 60_000}
    );
    let path = folder.join(".pending-wakeup");
    std::fs::write(&path, kept.to_string()).unwrap();
    let history = [
        Message::AssistantBlocks(pace("a", TICK, None)),
        Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
            "a",
            "Next wakeup",
            None,
        ))]),
    ];
    shell.conversation.job = Some(job.into());
    shell
        .conversation
        .take_over_wake_up(&history, &mut shell.transcript);
    path
}

/// What `request` tells the Model of the passed wake-up `a`, before the typed `prompt`.
fn told_passed(request: &Request, prompt: &str) -> bool {
    matches!(request.messages.last(), Some(Message::ExpandedPrompt { metadata, body, .. })
        if metadata.contains("<task-id>a</task-id>") && body == prompt)
}

/// loop-lifetime-120x40.json, job-due: a wake-up whose time passed is told with the next prompt
/// that is sent. One that Esc took back before a reply told the Model nothing.
#[test]
fn a_prompt_taken_back_leaves_the_passed_wake_up_to_tell() {
    let mut boot = Boot::default();
    let (provider, release) = anthropic().scripted(vec![], Some(answered(400, "late failure")));
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    let past = process::now_ms() as i64 - 60_000;
    take_over(&mut shell, "85000001", past);
    let row = "will not fire";
    assert_eq!(shell.transcript.len(), 1, "{:?}", shell.transcript);
    assert!(shell.screen().join("\n").contains(row));
    shell.enter("One.");
    shell.wait(|_| !record.provider.requests().is_empty());
    assert!(told_passed(&record.provider.requests()[0], "One."));
    shell.key(Key::Esc);
    assert_eq!(shell.composer.draft().text(), "One.");
    drop(release);
    shell.wait(|shell| shell.conversation.can_resume());
    shell.key(Key::CtrlU);
    shell.prompt("Two.");
    let requests = record.provider.requests();
    assert!(told_passed(&requests[1], "Two."), "{:?}", requests[1]);
    shell.prompt("Three.");
    let requests = record.provider.requests();
    assert_eq!(requests[2].messages.last(), Some(&user("Three.")));
}

/// A prompt that a hook blocks is not sent, so the next one tells of the passed wake-up.
#[test]
fn a_blocked_prompt_leaves_the_passed_wake_up_to_tell() {
    let scratch = Scratch::new("passed-wake-up-blocked");
    let mut boot = Boot::default();
    let once = "if ! test -e once; then touch once; echo REFUSED >&2; exit 2; fi";
    let hooks = serde_json::json!({"UserPromptSubmit": command(once)});
    let (mut shell, record) = hooked(&mut boot, &scratch, hooks);
    let past = process::now_ms() as i64 - 60_000;
    take_over(&mut shell, "85000002", past);
    shell.prompt("One.");
    assert!(record.provider.requests().is_empty(), "nothing is sent");
    shell.key(Key::CtrlU);
    shell.prompt("Two.");
    let requests = record.provider.requests();
    assert!(told_passed(&requests[0], "Two."), "{:?}", requests[0]);
}

/// A cancelled wake-up that the job's folder could not let go is taken away later, so that the
/// next process does not run it.
#[test]
fn a_wake_up_its_job_still_keeps_is_taken_away_later() {
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, vec![], Policy::default(), None);
    let session = "85000003-1111-4222-8333-000000000085";
    let job = serde_json::json!({
        "short": &session[..8], "sessionId": session, "cwd": "ws", "state": "working",
        "detail": "", "template": "bg", "intent": "", "createdAt": 1, "updatedAt": 1
    });
    shell.conversation.found_job(session, &job);
    let ahead = process::now_ms() as i64 + 600_000;
    let kept = take_over(&mut shell, &session[..8], ahead);
    assert!(shell.conversation.cancel_wake_ups());
    let now = Instant::now();
    shell.conversation.note_wake_up(now);

    // From here on the job's folder can be written.
    std::fs::write(kept.with_file_name("state.json"), job.to_string()).unwrap();
    let again = Duration::from_secs(5);
    let before = now + again - Duration::from_millis(1);
    shell.conversation.note_wake_up(before);
    assert!(kept.exists());
    shell.conversation.note_wake_up(now + again);
    assert!(!kept.exists());
}

/// A job that comes due while a summary is being written waits for its end, and then runs once.
#[test]
fn a_due_job_waits_for_a_compaction() {
    let mut boot = Boot::default();
    let (provider, release) = anthropic().gated(&["Reply."]);
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    let answer = || (0..3).for_each(|_| release.send(()).unwrap());
    for prompt in ["One.", "Two."] {
        answer();
        shell.prompt(prompt);
    }
    shell.enter("/compact");
    assert!(shell.conversation.busy() && !shell.conversation.turn_running());
    plant(&record, job(PROMPT, 0.0));
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    assert!(!shell.conversation.turn_running());
    assert!(rows_with(&shell, "Running scheduled task").is_empty());
    answer();
    answer();
    shell.wait(|shell| record.provider.requests().len() == 4 && !shell.conversation.busy());
    assert_eq!(rows_with(&shell, "Running scheduled task").len(), 1);
    let requests = record.provider.requests();
    assert_eq!(requests[3].messages.last(), Some(&user(PROMPT)));
    shell.tick(Instant::now());
    assert!(!shell.conversation.busy());
}

/// No one typed a job's prompt, so the keyword in it asks for nothing: the comparator sends it as
/// its own words (chunk-g2mfk55t.js, `isMeta`; chunk-nnhbb6n2.js, `isHumanTypedPrompt`; not
/// recorded).
#[test]
fn the_keyword_in_a_jobs_prompt_asks_for_nothing() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        anthropic().turns(vec![text("Reply.")]).shared(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    plant(&record, job("ultracode: list the files.", 0.0));
    shell.wait(|shell| record.provider.requests().len() == 1 && !shell.conversation.busy());
    let requests = record.provider.requests();
    assert!(!super::orchestration::opted_in(&requests[0].messages));
}

/// A prompt the user queued goes before a job that came due meanwhile, as the comparator's queue
/// keeps a job's prompt for later (chunk-g2mfk55t.js, `priority:"later"`).
#[test]
fn a_due_job_waits_for_the_users_queued_prompt() {
    let mut boot = Boot::default();
    let (provider, release) = anthropic().gated(&["Reply."]);
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    let answer = || (0..3).for_each(|_| release.send(()).unwrap());
    for prompt in ["One.", "Two."] {
        answer();
        shell.prompt(prompt);
    }
    shell.enter("/compact");
    assert!(shell.conversation.busy() && !shell.conversation.turn_running());
    shell.enter("Queued.");
    plant(&record, job(PROMPT, 0.0));
    (0..3).for_each(|_| answer());
    shell.wait(|shell| record.provider.requests().len() == 5 && !shell.conversation.busy());
    let requests = record.provider.requests();
    let last = |index: usize| format!("{:?}", requests[index].messages.last().unwrap());
    assert!(last(3).contains("Queued."), "{}", last(3));
    assert_eq!(requests[4].messages.last(), Some(&user(PROMPT)));
}

/// A queued prompt that an open detailed transcript holds back still goes before a due job.
#[test]
fn a_due_job_waits_for_a_prompt_the_detailed_view_holds() {
    let mut boot = Boot::default();
    let (provider, release) = anthropic().gated(&["Reply."]);
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    let answer = || (0..3).for_each(|_| release.send(()).unwrap());
    shell.enter("One.");
    shell.enter("Queued.");
    shell.key(Key::CtrlO);
    answer();
    shell.wait(|shell| !shell.conversation.busy());
    plant(&record, job(PROMPT, 0.0));
    for _ in 0..5 {
        shell.tick(Instant::now());
    }
    assert!(!shell.conversation.busy(), "{:?}", shell.transcript);
    shell.key(Key::CtrlO);
    (0..2).for_each(|_| answer());
    shell.wait(|shell| record.provider.requests().len() == 3 && !shell.conversation.busy());
    let requests = record.provider.requests();
    let queued = format!("{:?}", requests[1].messages.last().unwrap());
    assert!(queued.contains("Queued."), "{queued}");
    assert_eq!(requests[2].messages.last(), Some(&user(PROMPT)));
}

/// A job that comes due while the skill the user named is still being read waits for that Turn:
/// two prompts never start at once.
#[test]
fn a_due_job_waits_for_a_skill_that_is_read() {
    let (workspace, _) = skill_workspace("scheduled-skill");
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        anthropic()
            .turns(vec![text("First reply."), text("Second reply.")])
            .shared(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    let skills = Skills::start(
        workspace.0.clone(),
        Some(workspace.0.join("profile")),
        vec![],
        vec![],
        || {},
    );
    let catalog = skills.catalog.clone();
    shell.composer.set_catalog(catalog, Instant::now());
    shell.skills = Some(skills);
    shell.enter("/p29-skill");
    assert!(shell.checking_skills());
    plant(&record, job(PROMPT, 0.0));
    shell.wait(|shell| {
        record.provider.requests().len() == 2
            && !shell.conversation.busy()
            && !shell.checking_skills()
    });
    let requests = record.provider.requests();
    assert!(
        matches!(requests[0].messages.last(), Some(Message::ExpandedPrompt { body, .. })
            if body.contains("The original skill.")),
        "{:?}",
        requests[0].messages
    );
    assert_eq!(requests[1].messages.last(), Some(&user(PROMPT)));
    let screen = shell.screen().join("\n");
    for reply in ["First reply.", "Second reply."] {
        assert!(screen.contains(reply), "{screen}");
    }
}

/// Esc before a job's reply began ends that Turn with the interruption row, so that a job whose
/// Provider does not answer can be stopped. The rows the user's own prompts left stay, and nothing
/// comes back to the composer (chunk-7efwbsvy.js takes back only a prompt a person sent,
/// chunk-apeq4vjx.js `Ete`).
#[test]
fn escape_before_a_jobs_reply_keeps_the_users_rows() {
    let mut boot = Boot::default();
    let (provider, release) = anthropic().gated(&["Reply."]);
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    (0..3).for_each(|_| release.send(()).unwrap());
    shell.prompt("One.");
    let before = shell.transcript.clone();
    plant(&record, job(PROMPT, 0.0));
    shell.wait(|_| record.provider.requests().len() == 2);
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(
        matches!(&shell.transcript[..], [kept @ .., Entry::Row(fired), Entry::Row(ended)]
            if before == *kept
                && fired.starts_with("∷ Running scheduled task")
                && ended.starts_with("∷ Interrupted")),
        "{:?}",
        shell.transcript
    );
    assert_eq!(shell.composer.draft().text(), "");
}

/// A job whose prompt the journal cannot record is not sent, and its row is followed by why.
#[test]
fn a_due_job_the_journal_cannot_record_says_why() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, vec![text("Done.")], Policy::default(), None);
    shell.transcript = shell.conversation.open_journal(
        Recorder::new(Box::<FullOnce>::default()),
        &Reopened::default(),
    );
    plant(&record, job(PROMPT, 0.0));
    shell.tick(Instant::now());
    shell.wait(|shell| !shell.conversation.busy());
    assert!(record.provider.requests().is_empty(), "nothing is sent");
    assert!(
        matches!(&shell.transcript[..], [Entry::Row(fired), Entry::Notice(why)]
            if fired.starts_with("∷ Running scheduled task")
                && why == "The Session could not be recorded: the disk is full"),
        "{:?}",
        shell.transcript
    );
}

/// The Session with `hooks` of a settings file, which run in `scratch`.
fn hooked<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
    hooks: serde_json::Value,
) -> (Shell<'a>, ToolRecord) {
    use crate::adapters::output::hooks::Commands;
    let turns = vec![text("Fired."), text("Next.")];
    let (mut shell, record) = tool_shell(boot, turns, Policy::default(), None);
    shell.conversation.hooks = Some(ToolHooks::new(
        Commands::shell_from_settings(&serde_json::json!({ "hooks": hooks })),
        scratch.0.clone(),
        scratch.0.clone(),
        &shell.session,
    ));
    (shell, record)
}

fn command(command: &str) -> serde_json::Value {
    serde_json::json!([{"hooks": [{"type": "command", "command": command}]}])
}

/// A job's prompt goes through the UserPromptSubmit hooks, and its Turn through the Stop hooks, as
/// a typed one does: the comparator leaves them out only for a prompt that says so, which a job's
/// does not (chunk-nnhbb6n2.js `so`, `skipSubmissionHooks`; chunk-g2mfk55t.js).
#[test]
fn a_due_jobs_prompt_goes_through_the_hooks() {
    let scratch = Scratch::new("scheduled-hooks");
    let mut boot = Boot::default();
    let log = command("cat >> events; echo >> events");
    let hooks = serde_json::json!({"UserPromptSubmit": log, "Stop": log});
    let (mut shell, record) = hooked(&mut boot, &scratch, hooks);
    plant(&record, job(PROMPT, 0.0));
    shell.tick(Instant::now());
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.provider.requests().len(), 1);
    let events = std::fs::read_to_string(scratch.0.join("events")).unwrap_or_default();
    let events = events.lines().filter(|line| !line.is_empty());
    let events = events.map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap());
    let events = events.collect::<Vec<_>>();
    let names = events.iter().map(|event| &event["hook_event_name"]);
    assert_eq!(names.collect::<Vec<_>>(), ["UserPromptSubmit", "Stop"]);
    assert_eq!(events[0]["prompt"], PROMPT);
}

/// A job whose prompt a UserPromptSubmit hook blocks is not sent: its row is followed by why, and
/// nothing comes to the composer. The next prompt the user types is sent.
#[test]
fn a_due_job_a_hook_blocks_says_why() {
    let scratch = Scratch::new("scheduled-blocked");
    let mut boot = Boot::default();
    let once = "if ! test -e once; then touch once; echo REFUSED >&2; exit 2; fi";
    let hooks = serde_json::json!({"UserPromptSubmit": command(once)});
    let (mut shell, record) = hooked(&mut boot, &scratch, hooks);
    plant(&record, job(PROMPT, 0.0));
    shell.tick(Instant::now());
    shell.wait(|shell| !shell.conversation.busy());
    assert!(record.provider.requests().is_empty(), "nothing is sent");
    assert!(
        matches!(&shell.transcript[..], [Entry::Row(fired), Entry::Notice(why)]
            if fired.starts_with("∷ Running scheduled task") && why.contains("REFUSED")),
        "{:?}",
        shell.transcript
    );
    assert_eq!(shell.composer.draft().text(), "");
    shell.prompt("Typed.");
    assert_eq!(record.provider.requests().len(), 1);
}

/// Esc while a hook still looks at a job's prompt ends that Turn alone: the prompt is not sent, and
/// the next one the user types is.
#[test]
fn escape_while_a_hook_looks_at_a_jobs_prompt() {
    let scratch = Scratch::new("scheduled-hook-escape");
    let mut boot = Boot::default();
    // The hook runs until Esc ends it.
    let once = "if ! test -e once; then touch once; sleep 60; echo REFUSED >&2; exit 2; fi";
    let hooks = serde_json::json!({"UserPromptSubmit": command(once)});
    let (mut shell, record) = hooked(&mut boot, &scratch, hooks);
    plant(&record, job(PROMPT, 0.0));
    shell.tick(Instant::now());
    shell.wait(|_| scratch.0.join("once").exists());
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(record.provider.requests().is_empty(), "nothing is sent");
    assert!(
        matches!(&shell.transcript[..], [Entry::Row(fired), Entry::Row(ended)]
            if fired.starts_with("∷ Running scheduled task")
                && ended.starts_with("∷ Interrupted")),
        "{:?}",
        shell.transcript
    );
    assert_eq!(shell.composer.draft().text(), "");
    shell.prompt("Typed.");
    assert_eq!(record.provider.requests().len(), 1);
}

/// A job whose prompt cannot be sent says why under its row.
#[test]
fn a_due_job_that_cannot_be_sent_says_why() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        anthropic().turns(vec![text("One.")]).shared(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    shell.prompt("One.");
    shell.enter("/logout");
    plant(&record, job(PROMPT, 0.0));
    shell.tick(Instant::now());
    assert!(!shell.conversation.busy());
    assert_eq!(record.provider.requests().len(), 1);
    let last = shell.transcript.len() - 2;
    assert!(
        matches!(&shell.transcript[last], Entry::Row(row) if row.starts_with("∷ Running")),
        "{:?}",
        shell.transcript
    );
    assert_eq!(
        shell.transcript[last + 1],
        Entry::Notice("No model selected · Run /model to choose one".into())
    );
}

/// The shell looks at the clock again within a second while a job waits, as the comparator does
/// (chunk-9rh1ezv6.js, `tn=1000`): one long wait would stand still while the machine sleeps, and
/// would not follow a changed clock.
#[test]
fn a_waiting_job_is_looked_at_every_second() {
    let mut boot = Boot::default();
    let (shell, record) = tool_shell_with(
        &mut boot,
        anthropic().shared(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    let now = Instant::now();
    assert_eq!(shell.conversation.deadline(now), None);
    let hours_ahead = crate::adapters::output::process::now_ms() as f64 + 8.0 * 3_600_000.0;
    plant(&record, job(PROMPT, hours_ahead));
    let until = shell.conversation.deadline(now).unwrap();
    assert!(until <= now + Duration::from_secs(1), "{:?}", until - now);
}

/// A job's prompt that crosses the window is sent after an automatic compaction, as a typed one
/// is, so that a job which runs for days does not fill the context. The prompt is not echoed.
#[test]
fn a_due_job_compacts_a_full_conversation_first() {
    let scratch = Scratch::new("scheduled-auto-compact");
    let project = scratch.0.join(".ryuzi");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("settings.json"),
        r#"{"autoCompactWindow":100000}"#,
    )
    .unwrap();
    let mut boot = Boot::default();
    let mut provider = anthropic().replying(&[
        "One.",
        "Two.",
        "Three.",
        "<summary>Short.</summary>",
        "Fired.",
    ]);
    provider.input_tokens = 99_990;
    provider.output_tokens = 5;
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        Places {
            working: vec![scratch.0.clone()],
            home: None,
        },
        vec![],
        true,
    );
    for prompt in ["First.", "Second.", "Third."] {
        shell.prompt(prompt);
    }
    let fired = "This prompt crosses the window.";
    plant(&record, job(fired, 0.0));
    shell.tick(Instant::now());
    shell.wait(|shell| !shell.conversation.busy());
    let requests = record.provider.requests();
    assert_eq!(
        requests
            .iter()
            .map(|request| request.context.compacting)
            .collect::<Vec<_>>(),
        [false, false, false, true, false]
    );
    assert_eq!(requests[4].messages.last(), Some(&user(fired)));
    assert_eq!(rows_with(&shell, "Running scheduled task").len(), 1);
    assert!(!shell
        .transcript
        .iter()
        .any(|entry| matches!(entry, Entry::Submitted { line, .. } if line == fired)));
}

/// In the classic renderer the compaction leaves the job's row, once, below what is kept: the last
/// reply, or nothing after a Turn that failed. /rewind then offers the job's prompt alone, and
/// restoring it leaves the screen that starts at the compaction.
#[test]
fn a_due_job_keeps_its_row_under_a_classic_compaction() {
    for fails in [false, true] {
        let scratch = Scratch::new("scheduled-compact-classic");
        let project = scratch.0.join(".ryuzi");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join("settings.json"),
            r#"{"autoCompactWindow":100000}"#,
        )
        .unwrap();
        let mut boot = Boot::default();
        let mut provider = anthropic().turns(
            ["One.", "Two.", "<summary>Short.</summary>", "Fired."]
                .map(text)
                .into(),
        );
        provider.fail_prompt("Fails.", answered(400, "REFUSED"));
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            provider.shared(),
            Policy::default(),
            None,
            Places {
                working: vec![scratch.0.clone()],
                home: None,
            },
            vec![],
            true,
        );
        let path = scratch.0.join("session.jsonl");
        let writer = Writer::create(path, &scratch.0, Entrypoint::Shell);
        shell
            .conversation
            .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
        shell.composer.set_renderer(Renderer::Classic);
        shell.prompt("First.");
        shell.prompt("Second.");
        if fails {
            shell.prompt("Fails.");
        }
        let fired = "x".repeat(400_000);
        plant(&record, job(&fired, 0.0));
        shell.tick(Instant::now());
        shell.wait(|shell| !shell.conversation.busy());
        let requests = record.provider.requests();
        assert!(requests.iter().any(|r| r.context.compacting), "{fails}");

        let replies = |shell: &Shell<'_>| -> Vec<String> {
            let replies = shell.transcript.iter().filter_map(|entry| match entry {
                Entry::Reply { text, .. } => Some(text.clone()),
                _ => None,
            });
            replies.collect()
        };
        let starts = |shell: &Shell<'_>| {
            matches!(
                &shell.transcript[..2],
                [Entry::Compacted { command: None, .. }, Entry::Summary(_)]
            )
        };
        let kept: &[&str] = if fails {
            &["Fired."]
        } else {
            &["Two.", "Fired."]
        };
        assert_eq!(replies(&shell), kept, "{fails}");
        assert!(starts(&shell), "{fails}");
        assert_eq!(
            rows_with(&shell, "Running scheduled task").len(),
            1,
            "{fails}"
        );

        shell.enter("/rewind");
        assert!(!shell.screen().iter().any(|row| row.contains("Second.")));
        for key in [Key::Up, Key::Enter, Key::Enter] {
            shell.key(key);
        }
        assert_eq!(replies(&shell), &kept[..kept.len() - 1], "{fails}");
        assert!(starts(&shell), "{fails}");
        assert_eq!(
            rows_with(&shell, "Running scheduled task").len(),
            0,
            "{fails}"
        );
    }
}

/// A wake-up's row that a compaction came before is still the one a quiet tick folds, also where the
/// classic renderer moves it.
#[test]
fn a_quiet_tick_folds_the_one_before_it_after_a_compaction() {
    for renderer in [Renderer::Classic, Renderer::Fullscreen] {
        quiet_tick_after_a_compaction(renderer);
    }
}

fn quiet_tick_after_a_compaction(renderer: Renderer) {
    let scratch = Scratch::new("scheduled-compact-tick");
    let project = scratch.0.join(".ryuzi");
    std::fs::create_dir_all(&project).unwrap();
    let settings = r#"{"autoCompactWindow":100000}"#;
    std::fs::write(project.join("settings.json"), settings).unwrap();
    let mut boot = Boot::default();
    let summary = "<summary>Short.</summary>";
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        anthropic()
            .turns(
                ["One.", "Two.", summary, "Quiet.", summary, "Again."]
                    .map(text)
                    .into(),
            )
            .shared(),
        Policy::default(),
        None,
        Places {
            working: vec![scratch.0.clone()],
            home: None,
        },
        vec![],
        true,
    );
    shell.composer.set_renderer(renderer);
    shell.prompt("First.");
    shell.prompt("Second.");
    for prompt in ["x".repeat(400_000), "Check.".into()] {
        let mut tick = job(&prompt, 0.0);
        tick.wake_up = Some(true);
        plant(&record, tick);
        shell.tick(Instant::now());
        shell.wait(|shell| !shell.conversation.busy());
    }
    assert_eq!(record.provider.requests().len(), 6);
    let rows = rows_with(&shell, "Ryuzi resuming /loop wakeup");
    assert!(
        matches!(rows[..], [Entry::Row(row)] if row.contains("1 no-op tick since")),
        "{rows:?}"
    );
    let screen = shell.screen();
    let replies = screen.iter().filter(|row| row.starts_with("● "));
    let shown: &[&str] = match renderer {
        Renderer::Classic => &["● Again."],
        Renderer::Fullscreen => &["● One.", "● Two.", "● Again."],
    };
    assert_eq!(replies.collect::<Vec<_>>(), shown, "{screen:#?}");
}

/// Esc during the compaction that goes before a job's prompt ends that run: the interruption is
/// shown, nothing comes back to the composer, since the user typed nothing, and the prompt is not
/// sent later.
#[test]
fn escape_ends_a_job_that_waits_for_its_compaction() {
    let scratch = Scratch::new("scheduled-compact-escape");
    let project = scratch.0.join(".ryuzi");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("settings.json"),
        r#"{"autoCompactWindow":100000}"#,
    )
    .unwrap();
    let mut boot = Boot::default();
    let (mut provider, release) = anthropic().gated(&["Reply."]);
    provider.input_tokens = 99_990;
    provider.output_tokens = 5;
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        Places {
            working: vec![scratch.0.clone()],
            home: None,
        },
        vec![],
        true,
    );
    let answer = || (0..3).for_each(|_| release.send(()).unwrap());
    for prompt in ["First.", "Second.", "Third."] {
        answer();
        shell.prompt(prompt);
    }
    plant(&record, job("This prompt crosses the window.", 0.0));
    shell.tick(Instant::now());
    assert!(shell.conversation.busy() && !shell.conversation.turn_running());
    shell.key(Key::Esc);
    assert!(!shell.conversation.busy());
    let last = shell.transcript.len() - 2;
    assert!(
        matches!(&shell.transcript[last..], [Entry::Row(fired), Entry::Row(ended)]
            if fired.starts_with("∷ Running scheduled task") && ended.starts_with("∷ Interrupted")),
        "{:?}",
        shell.transcript
    );
    assert_eq!(shell.composer.draft().text(), "");
    answer();
    shell.wait(|shell| shell.conversation.can_resume());
    shell.tick(Instant::now());
    assert!(!shell.conversation.busy());
    assert!(!record
        .provider
        .requests()
        .iter()
        .any(|request| request.messages.last() == Some(&user("This prompt crosses the window."))));
}

/// A Cron call that ran and failed shows its error under its title, not the rows of a job; one
/// that cancelled a job shows its row (chunk-d6s07s7y.js `iC`).
#[test]
fn a_cron_call_shows_what_it_did_or_why_it_failed() {
    let mut boot = Boot::default();
    let call = |id: &str, name: &str, input: serde_json::Value| {
        let serde_json::Value::Object(input) = input else {
            unreachable!()
        };
        vec![Content::ToolUse(ToolUse {
            id: id.into(),
            name: name.into(),
            input,
        })]
    };
    let search = serde_json::json!({"query": "select:CronCreate,CronDelete"});
    let durable = serde_json::json!({"cron": "17 8 * * *", "prompt": "Daily.", "durable": true});
    let cancel = serde_json::json!({"id": "0123abcd"});
    let places = read_places();
    let file = places.working[0]
        .join(".ryuzi")
        .join("scheduled_tasks.json");
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        anthropic()
            .turns(vec![
                call("s", "ToolSearch", search),
                call("c", "CronCreate", durable),
                call("d", "CronDelete", cancel),
                text("Done."),
            ])
            .shared(),
        Policy::default(),
        None,
        places,
        vec![(file, b"{ broken".to_vec())],
        true,
    );
    let hours_ahead = crate::adapters::output::process::now_ms() as f64 + 8.0 * 3_600_000.0;
    plant(&record, job(PROMPT, hours_ahead));
    shell.prompt("Schedule it.");
    let failed = shell.transcript.iter().find_map(|entry| match entry {
        Entry::Answered { row, result } => Some((row.as_str(), result[0].as_str())),
        _ => None,
    });
    let (row, error) = failed.unwrap_or_else(|| panic!("{:?}", shell.transcript));
    assert_eq!(row, "● CronCreate(17 8 * * *: Daily.)");
    assert!(
        error.starts_with("Error: Could not read .ryuzi/scheduled_tasks.json"),
        "{error}"
    );
    let cancelled = Entry::SuccessfulCall(vec![
        "● CronDelete(0123abcd)".into(),
        "  ⎿ \u{a0}Cancelled 0123abcd".into(),
    ]);
    assert!(
        shell.transcript.contains(&cancelled),
        "{:?}",
        shell.transcript
    );
}
