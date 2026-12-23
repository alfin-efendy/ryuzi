//! The Cron tools' jobs in the shell (F12 R73): when a due job runs, and when it waits. The jobs
//! are put into the Session with the time they are due, so that no test waits for a minute.
use super::*;
use crate::application::tools::cron::Job;

const PROMPT: &str = "Say the fire word.";

/// A one-shot job of the Session due at `next`, in milliseconds since the Unix epoch.
fn job(prompt: &str, next: f64) -> Job {
    Job {
        id: "0123abcd".into(),
        cron: "7 * * * *".into(),
        prompt: prompt.into(),
        created_at: 0,
        recurring: false,
        durable: false,
        last_fired_at: None,
        next: Some(next),
    }
}

fn plant(record: &ToolRecord, job: Job) {
    crate::application::tools::judged(&record.judgement).plant_job(job);
}

fn rows_with<'a>(shell: &'a Shell<'_>, text: &str) -> Vec<&'a Entry> {
    let rows = shell.transcript.iter();
    rows.filter(|entry| matches!(entry, Entry::Row(row) if row.contains(text)))
        .collect()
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
            if kept == before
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
    let once = "if ! test -e once; then touch once; sleep 2; echo REFUSED >&2; exit 2; fi";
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
