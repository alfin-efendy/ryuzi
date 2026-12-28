//! The question at exit for every kind of work that ends with the shell, and its choice to move
//! the Session to the background (F12 R36 and R73;
//! tests/fixtures/background/exit-dialog-kinds-120x40.json).

use super::super::conversation::{Held, Service};
use super::subagent_recordings::{agent_shell, background_shell};
use super::*;
use crate::application::tools::cron::Job;
use crate::application::tools::workflow::{State, Watch};
use crate::domain::background::{Carried, Launch, Source, REPLY_ON_RESUME};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const DAY: i64 = 24 * 3_600_000;

/// The question's last row.
const HINT: &str = "  Enter to confirm · Esc to cancel";

/// The recorded screen `label` of `case`, by row.
fn recorded(case: &str, label: &str) -> Vec<(usize, String)> {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/exit-dialog-kinds-120x40.json"
    ))
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let case = cases.iter().find(|c| c["name"] == case).unwrap();
    let screens = case["screens"].as_array().unwrap();
    let screen = screens.iter().find(|s| s["label"] == label).unwrap();
    let rows = screen["rows"].as_array().unwrap().iter();
    rows.map(|row| {
        let at = row[0].as_u64().unwrap() as usize;
        (at, row[1].as_str().unwrap().to_owned())
    })
    .collect()
}

/// The recorded rows from the question's rule to the last row of the screen.
pub(super) fn question(recorded: &[(usize, String)]) -> Vec<String> {
    let rule = |row: &str| ["─", "▔"].iter().any(|rule| row == rule.repeat(WIDTH));
    let (first, _) = recorded.iter().find(|(_, row)| rule(row)).unwrap();
    let mut rows = vec![String::new(); HEIGHT - first];
    for (at, row) in recorded.iter().filter(|(at, _)| at >= first) {
        rows[at - first].clone_from(row);
    }
    rows
}

/// The screen ends with the question of the recorded `case` at `label`.
fn asks_as(shell: &Shell, case: &str, label: &str) {
    let want = question(&recorded(case, label));
    let screen = shell.screen();
    assert_eq!(screen[HEIGHT - want.len()..], want, "{case}, {label}");
}

/// Lets the calls that start the work run.
fn allowed() -> Policy {
    Policy::new(
        &permission::Launch {
            allow: ["Bash", "Monitor"].map(|r| Rule::parse(r).unwrap()).into(),
            ..permission::Launch::default()
        },
        &[],
        true,
    )
}

/// A shell with a kept Session of one Turn, which `calls` are made in.
fn worked<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
    calls: Vec<Content>,
) -> (Shell<'a>, ToolRecord) {
    let mut turns = vec![text("STARTED-DONE")];
    if !calls.is_empty() {
        turns.insert(0, calls);
    }
    let path = scratch.0.join("session.jsonl");
    let (mut shell, record) = journal_shell(boot, turns, allowed(), None, &path);
    shell.prompt("Run it.");
    (shell, record)
}

/// A shell with a kept Session whose first Turn still runs: it made `calls`, the first of them
/// `bg`, and gets no reply to their results before the sender returned sends one or is dropped.
fn working<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
    calls: Vec<Content>,
) -> (Shell<'a>, Sender<Vec<Content>>) {
    let mut provider = anthropic().turns(vec![calls]);
    let reply = provider.hold_prompt("bg");
    let provider = provider.shared();
    let places = Places {
        working: vec![PathBuf::from(r"D:\p\ws")],
        home: None,
    };
    let (mut shell, _) = tool_shell_with(
        boot,
        provider.clone(),
        allowed(),
        None,
        places,
        Vec::new(),
        true,
    );
    let journal = scratch.0.join("session.jsonl");
    open_in(&mut shell, &journal, Renderer::Fullscreen);
    shell.enter("Run it.");
    shell.wait(|_| provider.requests().len() == 2);
    (shell, reply)
}

fn shell_call(id: &str, description: &str) -> Content {
    tool_call(
        id,
        "Bash",
        json!({"command": "sleep 300", "description": description, "run_in_background": true}),
    )
}

/// Launches a sub-agent that the recordings hold at its prompt.
pub(super) fn agent_call() -> Content {
    let input = json!({"description": "Read the notes", "prompt": "Hold.",
        "subagent_type": "general-purpose", "run_in_background": true});
    tool_call("agent", "Agent", input)
}

fn monitor_call() -> Content {
    tool_call(
        "monitor",
        "Monitor",
        json!({"command": "sleep 300", "description": "Watch the log", "persistent": true}),
    )
}

fn now() -> i64 {
    process::now_ms() as i64
}

pub(super) fn job(cron: &str, prompt: &str) -> Job {
    Job {
        wake_up: None,
        agent: None,
        session: None,
        id: "0123abcd".into(),
        cron: cron.into(),
        prompt: prompt.into(),
        created_at: now(),
        recurring: true,
        max_age: None,
        durable: false,
        last_fired_at: None,
        next: None,
    }
}

/// The expression of the minute `ahead` milliseconds from now.
fn once_at(ahead: i64) -> String {
    crate::domain::cron::pinning(now() + ahead, &process::local_offset_ms)
}

pub(super) fn plant(record: &ToolRecord, job: Job) {
    crate::application::tools::judged(&record.judgement).plant_job(job);
}

fn list_workflow(shell: &mut Shell) {
    let watch = Watch::standing("w1", "One held agent", State::Running);
    shell.conversation.list_run(watch);
}

fn ask(shell: &mut Shell) {
    for _ in 0..2 {
        assert!(shell.key(Key::CtrlC).is_empty());
    }
}

/// Types `/exit`: whether the shell ends.
fn leaves(shell: &mut Shell) -> bool {
    let effects = shell.enter("/exit");
    assert_eq!(effects.last(), Some(&Effect::Exit));
    shell.leave(Some("/exit".into()), WIDTH).is_some()
}

/// Whether the transcript shows the line of `/exit`.
fn echoed(shell: &Shell) -> bool {
    shell.screen().iter().any(|row| row == "❯ /exit")
}

/// How often the journal in `scratch` holds `/exit`.
fn exits_kept(scratch: &Scratch) -> usize {
    let journal = std::fs::read_to_string(scratch.0.join("session.jsonl")).unwrap();
    journal.matches("/exit").count()
}

/// cron-fire-120x40.json, fire-recurring: with only a recurring job left the question comes, in
/// place of an exit that loses the job without a word.
#[test]
fn a_scheduled_job_is_asked_about() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/cron-fire-120x40.json"
    ))
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let case = cases.iter().find(|c| c["name"] == "fire-recurring");
    let steps = case.unwrap()["observed"]["steps"].as_array().unwrap();
    let rows = (steps.iter().rev())
        .find_map(|step| {
            step["rows"]
                .as_object()
                .filter(|rows| rows.contains_key("33"))
        })
        .unwrap();
    let mut asked: Vec<(usize, String)> = (rows.iter())
        .map(|(at, row)| {
            let row = row.as_str().unwrap().replace("{rule120}", &"─".repeat(120));
            (at.parse().unwrap(), row)
        })
        .collect();
    asked.sort();
    let scratch = Scratch::new("exit-kinds-job");
    let mut boot = Boot::default();
    let (mut shell, record) = worked(&mut boot, &scratch, vec![]);
    plant(&record, job("* * * * *", "Say the tick word."));
    ask(&mut shell);
    let want = question(&asked);
    assert_eq!(want.len(), 11);
    assert_eq!(shell.screen()[HEIGHT - want.len()..], want);
}

/// keys: Down and Up go round, and a digit chooses at once.
#[test]
fn the_three_choices_go_round() {
    let scratch = Scratch::new("exit-kinds-keys");
    let mut boot = Boot::default();
    let calls = vec![shell_call("bg", "Held shell")];
    let (mut shell, _) = worked(&mut boot, &scratch, calls);
    ask(&mut shell);
    asks_as(&shell, "keys", "asked");
    let keys = [
        (Key::Down, "down1"),
        (Key::Down, "down2"),
        (Key::Down, "down3"),
        (Key::Up, "up"),
    ];
    for (key, label) in keys {
        assert!(shell.key(key).is_empty());
        asks_as(&shell, "keys", label);
    }
    assert!(shell.key(Key::Char('3')).is_empty());
    assert!(!shell.conversation.background_exit_open());
    ask(&mut shell);
    assert_eq!(shell.key(Key::Char('1')), [Effect::Exit]);
}

#[test]
fn a_monitor_is_listed_as_one() {
    let scratch = Scratch::new("exit-kinds-monitor");
    let mut boot = Boot::default();
    let (mut shell, _) = worked(&mut boot, &scratch, vec![monitor_call()]);
    ask(&mut shell);
    asks_as(&shell, "monitor", "asked");
}

#[test]
fn a_workflow_is_listed() {
    let scratch = Scratch::new("exit-kinds-workflow");
    let mut boot = Boot::default();
    let (mut shell, _) = worked(&mut boot, &scratch, vec![]);
    list_workflow(&mut shell);
    ask(&mut shell);
    asks_as(&shell, "workflow", "asked");
}

/// agent-ctrlc and agent-slash: the first Ctrl+C stops a sub-agent, so only `/exit` and Ctrl+D
/// find one to ask about. `/exit` has its own rule, and its line stays when the person stays.
#[test]
fn a_sub_agent_is_listed_where_nothing_stopped_it() {
    let scratch = Scratch::new("exit-kinds-agent");
    let mut boot = Boot::default();
    let turns = vec![vec![agent_call()], text("STARTED-DONE"), vec![]];
    let mut provider = anthropic().turns(turns);
    let _release = provider.hold_prompt("Hold.");
    let (mut shell, record) = background_shell(&mut boot, provider);
    keep(&mut shell, &scratch);
    shell.enter("Run it.");
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 3);

    assert!(!leaves(&mut shell));
    asks_as(&shell, "agent-slash", "asked");
    assert!(shell.key(Key::Esc).is_empty());
    assert!(echoed(&shell));
    assert_eq!(exits_kept(&scratch), 1);

    assert!(shell.key(Key::CtrlD).is_empty());
    assert_eq!(shell.key(Key::CtrlD), [Effect::Exit]);
    assert!(shell.leave(None, WIDTH).is_none());
    asks_as(&shell, "agent-slash", "d-asked");
    assert!(shell.key(Key::Esc).is_empty());

    // The first Ctrl+C ends it: nothing is left to ask about.
    assert!(shell.key(Key::CtrlC).is_empty());
    assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
    assert!(shell.leave(None, WIDTH).is_some());
}

/// agent-shell: a command a sub-agent started is asked about beside it, and ends with it.
#[test]
fn a_command_of_a_sub_agent_is_listed() {
    let scratch = Scratch::new("exit-kinds-agent-shell");
    let mut boot = Boot::default();
    let turns = vec![vec![agent_call()], text("STARTED-DONE"), vec![], vec![]];
    let mut provider = anthropic().turns(turns);
    let calls = provider.hold_prompt("Hold.");
    let _waits = provider.hold_prompt("own");
    let (mut shell, record) = agent_shell(&mut boot, provider, allowed());
    keep(&mut shell, &scratch);
    shell.enter("Run it.");
    calls.send(vec![shell_call("own", "Own shell")]).unwrap();
    shell.wait(|s| !s.conversation.busy() && record.provider.requests().len() == 4);

    assert!(!leaves(&mut shell));
    asks_as(&shell, "agent-shell", "asked");
    assert!(shell.key(Key::Esc).is_empty());
    assert!(shell.key(Key::CtrlC).is_empty());
    assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
    assert!(shell.leave(None, WIDTH).is_some());
}

/// busy-own: a command is asked about while the Turn that started it runs on under the question.
#[test]
fn work_of_the_running_turn_is_listed() {
    let scratch = Scratch::new("exit-kinds-own");
    let mut boot = Boot::default();
    let calls = vec![shell_call("bg", "Held shell")];
    let (mut shell, _reply) = working(&mut boot, &scratch, calls);
    shell.key(Key::CtrlD);
    shell.key(Key::CtrlD);
    assert!(shell.leave(None, WIDTH).is_none());
    asks_as(&shell, "busy-own", "asked");
    assert!(shell.key(Key::Esc).is_empty());
    assert!(shell.conversation.turn_running());
}

/// busy-slash-stay: `/exit` typed during a Turn leaves no line when the person stays.
#[test]
fn an_exit_typed_during_a_turn_leaves_no_line() {
    let scratch = Scratch::new("exit-kinds-line");
    let mut boot = Boot::default();
    let calls = vec![shell_call("bg", "Held shell")];
    let (mut shell, _reply) = working(&mut boot, &scratch, calls);
    assert!(!leaves(&mut shell));
    asks_as(&shell, "busy-slash-stay", "asked");
    assert!(shell.key(Key::Esc).is_empty());
    let stayed = recorded("busy-slash-stay", "esc");
    assert!(!stayed.iter().any(|(_, row)| row == "❯ /exit"));
    assert!(!echoed(&shell));
}

/// asking: Ctrl+D does nothing at a permission prompt.
#[test]
fn ctrl_d_does_nothing_at_a_permission_prompt() {
    let mut boot = Boot::default();
    let mut shell = permission_shell(&mut boot);
    list_workflow(&mut shell);
    let asked = shell.screen();
    shell.conversation.drawn();
    for _ in 0..2 {
        assert!(shell.key(Key::CtrlD).is_empty());
        assert_eq!(shell.screen(), asked);
    }
}

/// compacting: the question stands over a compaction as over a Turn, and the Ctrl+C that stops it
/// does not count toward the exit.
#[test]
fn a_compaction_goes_on_under_the_question() {
    let mut boot = Boot::default();
    let (provider, release) = anthropic().gated(&["The reply."]);
    let provider = provider.shared();
    let mut shell = shell(&mut boot, talk(chat(std::slice::from_ref(&provider))).0);
    shell.login_recording("anthropic");
    for prompt in ["One.", "Two."] {
        (0..3).for_each(|_| release.send(()).unwrap());
        shell.prompt(prompt);
    }
    list_workflow(&mut shell);
    shell.enter("/compact");
    assert!(shell.key(Key::CtrlD).is_empty());
    assert_eq!(shell.key(Key::CtrlD), [Effect::Exit]);
    assert!(shell.leave(None, WIDTH).is_none());
    assert!(shell.key(Key::Esc).is_empty());
    assert!(!leaves(&mut shell));
    assert!(shell.key(Key::Esc).is_empty());
    assert!(!echoed(&shell));
    assert!(shell.conversation.busy());
    ask(&mut shell);
    assert!(!shell.conversation.background_exit_open());
}

/// shell-mode and shell-mode-ctrlc: the question does not name the command that shell mode runs,
/// and the Ctrl+C that stops it, which gives it back as a draft, does not count toward the exit.
#[test]
fn a_shell_mode_command_is_stopped_before_the_exit_is_armed() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        anthropic().shared(),
        allow_bash(),
        Some(("wait", Arc::new(AtomicBool::new(false)))),
        read_places(),
        Vec::new(),
        true,
    );
    list_workflow(&mut shell);
    shell.key(Key::Char('!'));
    shell.enter("wait");
    shell.wait(|_| record.ran() == ["wait"]);
    assert!(shell.key(Key::CtrlD).is_empty());
    assert_eq!(shell.key(Key::CtrlD), [Effect::Exit]);
    assert!(shell.leave(None, WIDTH).is_none());
    let named = |row: &String| row.starts_with("  shell · ");
    assert!(!shell.screen().iter().any(named));
    assert!(shell.key(Key::Esc).is_empty());
    assert!(shell.key(Key::CtrlC).is_empty());
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(shell.composer.draft().text(), "wait");
    assert!(shell.key(Key::CtrlC).is_empty());
    let armed = recorded("shell-mode-ctrlc", "press-c-asked-2").pop();
    assert!(shell.screen().contains(&armed.unwrap().1));
    assert!(shell.key(Key::CtrlC).is_empty());
    assert!(shell.conversation.background_exit_open());
}

/// classic-busy and classic-idle: the classic renderer prints `/exit` above the question, unless a
/// Turn runs, and the Session of whoever stays keeps it.
#[test]
fn the_classic_renderer_prints_the_command_when_nothing_runs() {
    let scratch = Scratch::new("exit-kinds-classic");
    let mut boot = Boot::default();
    let calls = vec![shell_call("bg", "Held shell")];
    let (mut shell, reply) = working(&mut boot, &scratch, calls);
    shell.composer.set_renderer(Renderer::Classic);
    let mut reply = Some(reply);
    for (case, lines) in [("classic-busy", 0), ("classic-idle", 1)] {
        assert!(!leaves(&mut shell));
        let mut screen = vec![String::new(); HEIGHT];
        for (at, row) in recorded(case, "asked") {
            screen[at] = row;
        }
        let at = |words: &str| screen.iter().position(|row| row == words).unwrap();
        let question = at("  Background work is running") - 2..=at(HINT);
        let rows = shell.conversation.panel(WIDTH).unwrap();
        assert_eq!(rows, screen[question], "{case}");
        let echoed = screen.iter().filter(|row| *row == "❯ /exit").count();
        assert_eq!(echoed, lines, "{case}");
        assert!(shell.key(Key::Esc).is_empty());
        let entries = shell.transcript.iter();
        let printed = entries
            .filter(|entry| matches!(entry, Entry::Submitted { line, .. } if line == "/exit"));
        assert_eq!(printed.count(), lines, "{case}");
        assert_eq!(exits_kept(&scratch), lines, "{case}");
        drop(reply.take());
        shell.wait(|shell| !shell.conversation.busy());
    }
}

/// Gives `shell` a journal, as [`journal_shell`] does.
pub(super) fn keep(shell: &mut Shell, scratch: &Scratch) {
    let path = scratch.0.join("session.jsonl");
    let writer = Writer::create(path, Path::new(r"D:\p\ws"), Entrypoint::Shell);
    let recorder = Recorder::new(Box::new(writer));
    shell.transcript = (shell.conversation).open_journal(recorder, &Reopened::default());
}

/// two-kinds: the running work in the order it started, then the jobs, whichever came first.
#[test]
fn several_kinds_are_listed_in_order() {
    let scratch = Scratch::new("exit-kinds-two");
    let mut boot = Boot::default();
    let calls = vec![monitor_call(), shell_call("bg", "Held shell")];
    let (mut shell, record) = worked(&mut boot, &scratch, calls);
    plant(&record, job("*/7 * * * *", "Say the tick word."));
    list_workflow(&mut shell);
    ask(&mut shell);
    asks_as(&shell, "two-kinds", "asked");
}

/// A pending wake-up in 3 h: hours off, so that no test depends on the second it runs in.
fn plant_wake_up(record: &ToolRecord) {
    let mut wake_up = job(&once_at(3 * 3_600_000 + 30 * 60_000), "check the build");
    (wake_up.recurring, wake_up.wake_up) = (false, Some(false));
    plant(record, wake_up);
}

/// wakeup-slash.
#[test]
fn a_wake_up_is_listed_after_exit_and_ctrl_d() {
    let scratch = Scratch::new("exit-kinds-wakeup");
    let mut boot = Boot::default();
    let (mut shell, record) = worked(&mut boot, &scratch, vec![]);
    plant_wake_up(&record);
    let asks = |shell: &Shell, label| {
        let want: Vec<String> = (question(&recorded("wakeup-slash", label)).iter())
            .map(|row| row.replace("wakes in 25m", "wakes in 3h"))
            .collect();
        assert!(want.contains(&"  scheduled task · wakes in 3h · check the build".into()));
        assert_eq!(shell.screen()[HEIGHT - want.len()..], want, "{label}");
    };
    assert!(!leaves(&mut shell));
    asks(&shell, "asked");
    shell.key(Key::Esc);
    shell.key(Key::CtrlD);
    shell.key(Key::CtrlD);
    assert!(shell.leave(None, WIDTH).is_none());
    asks(&shell, "d-asked");
}

/// wakeup: at an idle prompt the first Ctrl+C cancels the wake-up and arms no exit.
#[test]
fn ctrl_c_ends_a_wake_up_before_the_shell() {
    let scratch = Scratch::new("exit-kinds-wakeup-key");
    let mut boot = Boot::default();
    let (mut shell, record) = worked(&mut boot, &scratch, vec![]);
    plant_wake_up(&record);
    assert!(shell.key(Key::CtrlC).is_empty());
    let screen = shell.screen();
    let (at, notice) = &recorded("wakeup", "asked-first")[3];
    assert_eq!((*at, &screen[*at]), (35, notice));
    assert!(!screen[39].contains("again to exit"), "{}", screen[39]);
    assert!(shell.key(Key::CtrlC).is_empty());
    assert_eq!(shell.screen()[39], "  Press Ctrl-C again to exit");
    assert_eq!(shell.key(Key::CtrlC), [Effect::Exit]);
    assert!(shell.leave(None, WIDTH).is_some());
}

#[test]
fn a_one_shot_job_says_when_it_runs() {
    let scratch = Scratch::new("exit-kinds-once");
    let mut boot = Boot::default();
    let (mut shell, record) = worked(&mut boot, &scratch, vec![]);
    let cron = once_at(66 * DAY + 3_600_000);
    let once = Job {
        recurring: false,
        ..job(&cron, "Remind me once.")
    };
    plant(&record, once);
    ask(&mut shell);
    asks_as(&shell, "oneshot", "asked");
}

/// long-words: a row holds the first line of a description or a prompt, in at most 50 cells.
#[test]
fn a_row_holds_one_short_line() {
    let scratch = Scratch::new("exit-kinds-words");
    let mut boot = Boot::default();
    let calls = vec![
        shell_call("bg", "First line of words\nand a second line"),
        shell_call(
            "bg2",
            "A description that is far longer than the fifty cells a row leaves for it",
        ),
    ];
    let (mut shell, record) = worked(&mut boot, &scratch, calls);
    for (cron, prompt) in [
        ("*/5 * * * *", "First prompt line.\nSecond prompt line."),
        (
            "13 9 * * 1-5",
            "A prompt that is far longer than the fifty cells a row leaves for it",
        ),
        ("7 * * * *", "Hourly."),
        ("0 9 1 * *", "Monthly."),
    ] {
        plant(&record, job(cron, prompt));
    }
    ask(&mut shell);
    asks_as(&shell, "long-words", "asked");
}

/// too-many, too-many-ctrlc and too-many-view-off: the list leaves room for the question.
#[test]
fn a_long_list_says_how_much_is_left_out() {
    let scratch = Scratch::new("exit-kinds-many");
    let mut boot = Boot::default();
    let (mut shell, record) = worked(&mut boot, &scratch, vec![]);
    for n in 1..=40 {
        plant(&record, job("*/7 * * * *", &format!("Job {n}.")));
    }
    ask(&mut shell);
    asks_as(&shell, "too-many-ctrlc", "asked");
    shell.key(Key::Esc);
    assert!(!leaves(&mut shell));
    asks_as(&shell, "too-many", "asked");
    shell.key(Key::Esc);
    shell.conversation.turn_off_agent_view();
    assert!(!leaves(&mut shell));
    asks_as(&shell, "too-many-view-off", "asked");
}

/// view-off and view-off-setting: without the agent view there is nowhere to move the Session
/// to, so the question has two choices and 2 is `Stay`.
#[test]
fn without_the_agent_view_there_are_two_choices() {
    let scratch = Scratch::new("exit-kinds-off");
    let mut boot = Boot::default();
    let calls = vec![shell_call("bg", "Held shell")];
    let (mut shell, _) = worked(&mut boot, &scratch, calls);
    shell.conversation.turn_off_agent_view();
    ask(&mut shell);
    asks_as(&shell, "view-off", "asked");
    asks_as(&shell, "view-off-setting", "asked");
    assert!(shell.key(Key::Char('2')).is_empty());
    assert!(!shell.conversation.background_exit_open());
}

/// Presses keys until the shell asks and chooses to move the Session, which `service` answers:
/// the shell drew the wait first, and ends as returned.
fn moved(shell: &mut Shell, service: Service, asked: &str) -> (Vec<String>, Ending) {
    shell.conversation.service = service;
    match asked {
        "/exit" => assert!(!leaves(shell)),
        "Ctrl+D" => {
            assert!(shell.key(Key::CtrlD).is_empty());
            assert_eq!(shell.key(Key::CtrlD), [Effect::Exit]);
            assert!(shell.leave(None, WIDTH).is_none());
        }
        _ => ask(shell),
    }
    assert!(shell.key(Key::Char('2')).is_empty());
    let screen = shell.screen();
    let until = Instant::now() + Duration::from_secs(10);
    let answer = loop {
        if let Some(answer) = shell.conversation.handed_off(&mut shell.transcript) {
            break answer;
        }
        assert!(Instant::now() < until);
        thread::yield_now();
    };
    (screen, shell.handed_off(answer, WIDTH))
}

/// move-shell and move-agent: the wait's row stands at the left edge after the keys and under
/// `/exit`'s rule after the command. The service gets a copy of the Session, and the shell names
/// under the block what ended with it.
#[test]
fn the_second_choice_hands_the_session_over() {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    fn takes(_: &Path, launch: &Launch) -> Result<Held, String> {
        assert_eq!(launch.source, Source::Slash);
        let resumed = launch.resumed.as_ref().unwrap();
        assert!(resumed.copy && resumed.from == "session");
        assert_eq!(launch.prompt, None);
        assert_eq!(launch.handed.as_ref().unwrap().intent, "Run it.");
        // slash-background-state-120x40.json, `work-stops`: what is told of the work there.
        let ended = &launch.carried.as_ref().unwrap().ended;
        let told: Vec<_> = (ended.iter())
            .map(|told| (told.texts.len(), told.asks))
            .collect();
        assert_eq!(told, [(1, true), (2, false)], "{ended:?}");
        ASKED.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(|_: &Carried| ()))
    }
    for (asked, case, label) in [
        ("Ctrl+C", "move-shell", "move-moving"),
        ("/exit", "move-agent", "moving"),
    ] {
        let scratch = Scratch::new(&format!("exit-kinds-{case}"));
        let mut boot = Boot::default();
        let calls = vec![shell_call("bg", "Held shell"), monitor_call()];
        let (mut shell, record) = worked(&mut boot, &scratch, calls);
        plant(&record, job("*/7 * * * *", "Say the tick word."));
        let (screen, ending) = moved(&mut shell, takes, asked);
        let waits = |rows: &[String]| {
            let at = rows
                .iter()
                .position(|row| row.contains("Moving to background…"));
            let rows = &rows[at.unwrap() - 1..];
            rows.to_vec()
        };
        let mut want = vec![String::new(); HEIGHT];
        for (at, row) in recorded(case, label) {
            want[at] = row;
        }
        assert_eq!(waits(&screen), waits(&want), "{asked}");
        assert_eq!(ending.code, 0);
        assert!(ending.message.is_empty());
        let block = ending.block.unwrap();
        assert!(block.starts_with("backgrounded · "), "{block}");
        assert!(
            block.ends_with(
                "stop this session\n1 shell, 1 monitor, 1 scheduled task couldn't be moved and \
                 were stopped.\n"
            ),
            "{block}"
        );
    }
    assert_eq!(ASKED.load(Ordering::SeqCst), 2);
}

/// busy-move and busy-queued: the move waits for nothing. The copy answers the Turn's prompt again,
/// and a prompt that waits stays behind. What the Turn started ends with it, which the shell names.
#[test]
fn a_running_turn_is_moved_at_once() {
    fn takes(_: &Path, launch: &Launch) -> Result<Held, String> {
        assert!(launch
            .options
            .iter()
            .any(|option| option == REPLY_ON_RESUME));
        assert_eq!(launch.prompt, None);
        Ok(Box::new(|_: &Carried| ()))
    }
    let scratch = Scratch::new("exit-kinds-moved-turn");
    let mut boot = Boot::default();
    let calls = vec![shell_call("bg", "Held shell"), monitor_call()];
    let (mut shell, _reply) = working(&mut boot, &scratch, calls);
    shell.enter("And then this.");
    let (_, ending) = moved(&mut shell, takes, "Ctrl+D");
    let block = ending.block.unwrap();
    let named = "stop this session\n1 shell, 1 monitor couldn't be moved and were stopped.\n";
    assert!(block.ends_with(named), "{block}");
}

/// hook-move and hook-first-move: a prompt its hooks still look at stays behind and names nothing.
/// What came before it goes along, a command of shell mode too, which no journal holds until then.
#[test]
fn a_prompt_its_hooks_look_at_stays_behind() {
    fn refused(_: &Path, launch: &Launch) -> Result<Held, String> {
        Err(launch.to_json().to_string())
    }
    for (case, before) in [
        ("hook-move", "Run it."),
        ("hook-first-move", "(backgrounded)"),
    ] {
        let scratch = Scratch::new(&format!("exit-kinds-{case}"));
        let mut boot = Boot::default();
        let hook = "case $(cat) in *HELD*) until test -e go; do sleep 0.1; done;; esac";
        let hooks = json!({"UserPromptSubmit": [lifecycle_hooks::group(hook)]});
        let turns = vec![text("STARTED-DONE")];
        let (mut shell, record) = lifecycle_hooks::lifecycle(&mut boot, &scratch, hooks, turns);
        plant(&record, job("*/7 * * * *", "Say the tick word."));
        if case == "hook-move" {
            shell.prompt(before);
        } else {
            let (now, transcript) = (Instant::now(), &mut shell.transcript);
            (shell.conversation).run_shell("npm test".into(), false, now, transcript);
            shell.wait(|shell| !shell.conversation.busy());
        }
        shell.enter("HELD_PROMPT");
        let (_, ending) = moved(&mut shell, refused, "/exit");
        let mut said = ending.message.iter();
        let launch = said.find(|line| line.starts_with('{')).unwrap();
        let launch = Launch::from_json(&serde_json::from_str(launch).unwrap()).unwrap();
        assert_eq!(launch.prompt, None, "{case}");
        assert_eq!(launch.handed.unwrap().intent, before, "{case}");
        assert!(launch.resumed.is_some(), "{case}");
        let asks = |option: &String| option == REPLY_ON_RESUME;
        let asked = launch.options.iter().any(asks);
        assert_eq!(asked, case == "hook-first-move", "{case}");
        let journal = std::fs::read_to_string(scratch.0.join("new.jsonl")).unwrap();
        assert!(!journal.contains("HELD_PROMPT"), "{case}: {journal}");
        let kept = if case == "hook-move" {
            before
        } else {
            "<bash-input>npm test"
        };
        assert_eq!(journal.matches(kept).count(), 1, "{case}: {journal}");
    }
}

/// move-ctrlc and move-twice: no key takes the Session back while the service is asked for it.
#[test]
fn keys_do_nothing_while_the_session_moves() {
    static ANSWERS: AtomicBool = AtomicBool::new(false);
    fn waits(_: &Path, _: &Launch) -> Result<Held, String> {
        while !ANSWERS.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(5));
        }
        Ok(Box::new(|_: &Carried| ()))
    }
    let scratch = Scratch::new("exit-kinds-moving");
    let mut boot = Boot::default();
    let calls = vec![shell_call("bg", "Held shell")];
    let (mut shell, _) = worked(&mut boot, &scratch, calls);
    shell.conversation.service = waits;
    ask(&mut shell);
    assert!(shell.key(Key::Char('2')).is_empty());
    let moving = shell.screen();
    assert_eq!(
        moving[39],
        recorded("move-ctrlc", "moving-c").last().unwrap().1
    );
    let keys = [
        Key::Char('2'),
        Key::Enter,
        Key::Esc,
        Key::CtrlC,
        Key::CtrlC,
        Key::CtrlD,
        Key::CtrlD,
    ];
    for key in keys {
        assert!(shell.key(key).is_empty(), "{key:?}");
        assert_eq!(shell.screen(), moving, "{key:?}");
    }
    ANSWERS.store(true, Ordering::SeqCst);
    let until = Instant::now() + Duration::from_secs(10);
    while (shell.conversation.handed_off(&mut shell.transcript)).is_none() {
        assert!(Instant::now() < until);
        thread::yield_now();
    }
}

/// fail-daemon and fail-jobs: the person chose to exit, so the shell exits, with the reason under
/// the hint that resumes the Session.
#[test]
fn a_session_the_service_does_not_take_can_be_resumed() {
    let scratch = Scratch::new("exit-kinds-refused");
    let mut boot = Boot::default();
    let calls = vec![shell_call("bg", "Held shell")];
    let (mut shell, _) = worked(&mut boot, &scratch, calls);
    let refuses: Service = |_, _| Err("The service is gone.".into());
    let (_, ending) = moved(&mut shell, refuses, "Ctrl+C");
    assert_eq!((ending.code, ending.block), (0, None));
    let recorded = recorded("fail-daemon", "move-exit");
    assert_eq!(ending.message.len(), 3);
    assert_eq!(ending.message[0], recorded[0].1);
    assert!(ending.message[1].starts_with("ryuzi "));
    assert_eq!(ending.message[2], "The service is gone.");
}
