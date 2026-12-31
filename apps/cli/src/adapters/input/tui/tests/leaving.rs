//! Left on an empty composer, which leaves the Session for the agent view: what it waits for,
//! what keeps the Session here and what goes along
//! (fixtures/background/agent-view-actions-120x40.json and agent-view-leaving-120x40.json). What
//! it opens is checked in tests/terminal_agents.rs and tests/background.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

use super::super::conversation::Held;
use super::subagent_recordings::background_shell;
use super::*;
use crate::adapters::input::tui::draft::PastedImage;
use crate::application::driver::Event;
use crate::application::tools::workflow::{State, Watch};
use crate::domain::action::Image;
use crate::domain::background::{Carried, Launch, Notices, REPLY_ON_RESUME};

/// Stands in for the background service: it refuses the Session and says which it was asked for.
pub(super) fn refused(_: &Path, launch: &Launch) -> Result<Held, String> {
    Err(launch.to_json().to_string())
}

/// A shell whose Provider sends each reply in three parts, its words, their end and its own, as
/// they are released.
fn released(boot: &mut Boot) -> (Shell<'_>, Arc<Recording>, Sender<()>) {
    let (provider, release) = anthropic().gated(&["The reply."]);
    let provider = provider.shared();
    let mut shell = shell(boot, talk(chat(std::slice::from_ref(&provider))).0);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    shell.conversation.service = refused;
    (shell, provider, release)
}

/// A shell in which `wait`, typed as a command or called by the first reply, runs until it is
/// released.
fn calling(boot: &mut Boot) -> (Shell<'_>, ToolRecord, Arc<AtomicBool>) {
    let release = Arc::new(AtomicBool::new(false));
    let turns = vec![vec![bash_call("a", "wait", "Wait")], text("Done.")];
    let (mut shell, record) = tool_shell_with(
        boot,
        anthropic().turns(turns).shared(),
        allow_bash(),
        Some(("wait", release.clone())),
        read_places(),
        Vec::new(),
        true,
    );
    shell.conversation.service = refused;
    (shell, record, release)
}

/// [`calling`], with the call running.
fn in_a_call(boot: &mut Boot) -> (Shell<'_>, ToolRecord, Arc<AtomicBool>) {
    let (mut shell, record, release) = calling(boot);
    shell.enter("TOOL_PROMPT");
    shell.wait(|_| record.ran() == ["wait"]);
    (shell, record, release)
}

/// The recorded row of the launch `label` that says `start`.
fn recorded(label: &str, start: &str) -> String {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../../tests/fixtures/background/agent-view-leaving-120x40.json"
    ))
    .unwrap();
    let launch = (fixture["launches"].as_array().unwrap().iter())
        .find(|launch| launch["label"] == label)
        .unwrap();
    let start = format!("∷ {start}");
    (launch["steps"].as_array().unwrap().iter())
        .flat_map(|step| step["rows"].as_object().unwrap().values())
        .find_map(|row| row.as_str().filter(|row| row.starts_with(&start)))
        .unwrap_or_else(|| panic!("{label} has no row {start:?}"))
        .to_owned()
}

/// The rows of the screen that say something about leaving.
fn told(shell: &Shell) -> Vec<String> {
    let mut rows = shell.screen();
    rows.retain(|row| {
        let of = ["∷ Backgrounding", "∷ Still backgrounding", "∷ Cannot open"];
        of.iter().any(|start| row.starts_with(start))
    });
    rows
}

fn waits() -> String {
    recorded("ten-seconds", "Backgrounding after")
}

/// Checks that the shell isn't being left at `at`.
fn stays(shell: &mut Shell, at: Instant) {
    assert_eq!(shell.departed(at), None);
    assert!(!shell.conversation.modal(), "{:#?}", shell.screen());
}

/// Whether the screen says that the Session moves, as it does until the service's answer is taken.
fn moving(shell: &Shell) -> bool {
    let screen = shell.screen();
    screen.iter().any(|row| row.contains("Moving to the"))
}

thread_local! {
    /// The ids of the Sessions that [`asked_for`] has given.
    static GIVEN: RefCell<HashSet<String>> = RefCell::default();
}

/// The Session that the service last refused, unless [`asked_for`] has given it.
fn refusal(shell: &Shell) -> Option<Launch> {
    let why = (shell.transcript.iter().rev()).find_map(|entry| match entry {
        Entry::Notice(why) => why.strip_prefix("Couldn't open the agent view: "),
        _ => None,
    })?;
    let launch = Launch::from_json(&serde_json::from_str(why).unwrap()).unwrap();
    GIVEN
        .with_borrow(|given| !given.contains(&launch.session_id))
        .then_some(launch)
}

/// The Session that the service is asked for once the shell is left, which it refuses. The service
/// can answer within the call that asks it: its refusal stays, the row that says the Session moves
/// does not.
pub(super) fn asked_for(shell: &mut Shell) -> Launch {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(launch) = refusal(shell) {
            GIVEN.with_borrow_mut(|given| given.insert(launch.session_id.clone()));
            return launch;
        }
        assert!(Instant::now() < until, "not left: {:#?}", shell.screen());
        if !moving(shell) {
            shell.tick(Instant::now());
        }
        assert_eq!(shell.departed(Instant::now()), None);
        thread::sleep(Duration::from_millis(2));
    }
}

pub(super) fn asks_again(launch: &Launch) -> bool {
    launch
        .options
        .iter()
        .any(|option| option == REPLY_ON_RESUME)
}

/// What names the job of `launch`, and the last reply it says.
fn named(launch: &Launch) -> (&str, Option<&str>) {
    let handed = launch.handed.as_ref().unwrap();
    (&handed.intent, handed.reply.as_deref())
}

/// `shell-empty`, `draft-left` and `draft-typed`: within a draft the key moves the cursor.
#[test]
fn left_moves_the_cursor_in_a_draft() {
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[anthropic().shared()]));
    let mut shell = shell(&mut boot, conversation);
    for key in [Key::Char('a'), Key::Char('b'), Key::Char('c'), Key::Left] {
        shell.key(key);
    }
    shell.key(Key::Char('X'));
    assert_eq!(shell.composer.draft().text(), "abXc");
    assert!(!shell.conversation.modal());
    assert_eq!(shell.transcript, []);
}

/// A press that the reader found after it was held up can have come at any time meanwhile. The
/// second after which another press no longer waits starts at the latest of them, so a key held
/// down leaves no work behind.
#[test]
fn the_second_of_a_left_that_waits_starts_no_sooner_than_its_press() {
    for (after, leaves) in [(1030, false), (2000, true)] {
        let mut boot = Boot::default();
        let (mut shell, _, _release) = released(&mut boot);
        shell.enter("HELD_PROMPT");
        let start = Instant::now();
        shell.conversation.read_late = Duration::from_secs(1);
        shell.leave_for_agents(start);
        shell.conversation.read_late = Duration::ZERO;
        shell.leave_for_agents(start + Duration::from_millis(after));
        assert_eq!(shell.conversation.modal(), leaves, "{after} ms");
    }
}

/// `waits` and `words`: a Turn that waits for its reply is waited for, so that the reply goes
/// along and is asked for once. While its words come in the shell is left at once, and the
/// background Session asks again.
#[test]
fn left_waits_for_a_reply_but_not_for_its_words() {
    let mut boot = Boot::default();
    let (mut shell, provider, release) = released(&mut boot);
    shell.enter("HELD_PROMPT");
    let start = Instant::now();
    shell.key(Key::Left);
    // A key held down is one press.
    shell.leave_for_agents(start + Duration::from_millis(30));
    assert_eq!(told(&shell), [waits()]);
    stays(&mut shell, start + Duration::from_secs(9));
    (0..3).for_each(|_| release.send(()).unwrap());
    let launch = asked_for(&mut shell);
    assert_eq!(launch.prompt, None);
    assert!(!asks_again(&launch));
    assert_eq!(launch.carried.as_ref().unwrap().words, None);
    assert_eq!(named(&launch), ("HELD_PROMPT", Some("The reply.")));
    assert_eq!(provider.requests().len(), 1);

    shell.enter("TEXT_PROMPT");
    release.send(()).unwrap();
    shell.wait(|shell| shell.conversation.replying());
    shell.key(Key::Left);
    assert!(moving(&shell), "{:#?}", shell.screen());
    let launch = asked_for(&mut shell);
    assert!(asks_again(&launch));
    let words = launch.carried.as_ref().unwrap().words.as_deref();
    assert_eq!(words, Some("The reply."));
    assert_eq!(named(&launch).0, "TEXT_PROMPT");
    assert_eq!(told(&shell), [waits()], "nothing was waited for");
    // The service refused the Session: its Turn goes on here.
    (0..2).for_each(|_| release.send(()).unwrap());
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(provider.requests().len(), 2);
}

/// slash-background-state-120x40.json, `rule` and `folder`: the rules and folders of the Session
/// go along, and those of the settings do not.
#[test]
fn what_the_person_set_for_the_session_goes_along() {
    use permission::Kind;
    let mut boot = Boot::default();
    let (mut shell, record, release) = calling(&mut boot);
    release.store(true, Ordering::SeqCst);
    shell.prompt("TOOL_PROMPT");
    let rule = |text: &str| Rule::parse(text).unwrap();
    let (notes, fetch) = (rule("Read(//d/notes/**)"), rule("WebFetch"));
    let mut judged = crate::application::tools::judged(&record.judgement);
    for (kind, rule, source) in [
        (Kind::Allow, notes.clone(), Source::Session),
        (Kind::Allow, rule("WebSearch"), Source::Local),
        (Kind::Deny, fetch.clone(), Source::Session),
    ] {
        judged.policy.add(kind, rule, source);
    }
    for folder in [r"D:\set", r"D:\added"] {
        judged.places.add(folder.into());
    }
    // One of the launch options' two rules was taken back.
    judged.policy.add(Kind::Allow, rule("Glob"), Source::CliArg);
    let dropped = vec![(Kind::Allow, rule("Grep"))];
    drop(judged);
    shell.conversation.launch_rules = [&[(Kind::Allow, rule("Glob"))], &dropped[..]].concat();
    shell.conversation.settings_folders = vec![r"D:\set".into()];
    shell.key(Key::Left);
    let launch = asked_for(&mut shell);
    let carried = launch.carried.unwrap();
    let rules = vec![(Kind::Allow, notes), (Kind::Deny, fetch)];
    assert_eq!((carried.rules, carried.dropped), (rules, dropped));
    assert_eq!(carried.folders, [r"D:\added"]);
    assert_eq!((carried.words, carried.ended), (None, vec![]));
}

/// The Turn goes on while the service takes the Session, so what goes along is what stands as the
/// shell is left: a reply that ended meanwhile is not told of as cut off, and what else came
/// meanwhile is not lost.
#[test]
fn what_stands_as_the_shell_is_left_goes_along() {
    static TAKES: AtomicBool = AtomicBool::new(false);
    static LEFT: Mutex<Option<Carried>> = Mutex::new(None);
    fn takes(_: &Path, _: &Launch) -> Result<Held, String> {
        while !TAKES.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(2));
        }
        Ok(Box::new(|carried: &Carried| {
            *LEFT.lock().unwrap() = Some(carried.clone());
        }))
    }
    let left = |shell: &mut Shell| {
        TAKES.store(true, Ordering::SeqCst);
        let until = Instant::now() + Duration::from_secs(10);
        while shell.departed(Instant::now()).is_none() {
            assert!(Instant::now() < until, "not left: {:#?}", shell.screen());
            thread::sleep(Duration::from_millis(2));
        }
        TAKES.store(false, Ordering::SeqCst);
        LEFT.lock().unwrap().take().unwrap()
    };

    // More words come.
    let mut boot = Boot::default();
    let mut provider = anthropic().turns(vec![vec![]]);
    let _reply = provider.hold_prompt("TEXT_PROMPT");
    let mut shell = shell(&mut boot, talk(chat(&[provider.shared()])).0);
    shell.login_recording("anthropic");
    shell.conversation.service = takes;
    shell.enter("TEXT_PROMPT");
    let events = shell.conversation.feed();
    let says = |words: &str| {
        let words = Delta::Text(words.to_owned());
        events.send(Event::Delta(words)).unwrap();
    };
    says("It had ");
    shell.wait(|shell| shell.conversation.replying());
    shell.key(Key::Left);
    says("begun.");
    shell.tick(Instant::now());
    assert_eq!(left(&mut shell).words.as_deref(), Some("It had begun."));

    // The reply ends.
    let mut boot = Boot::default();
    let (mut shell, _provider, release) = released(&mut boot);
    shell.conversation.service = takes;
    shell.enter("TEXT_PROMPT");
    release.send(()).unwrap();
    shell.wait(|shell| shell.conversation.replying());
    shell.key(Key::Left);
    (0..2).for_each(|_| release.send(()).unwrap());
    shell.wait(|shell| !shell.conversation.turn_running());
    assert_eq!(left(&mut shell).words, None);

    // The copy leaves out a reply while its call has no result.
    for ended in [false, true] {
        let mut boot = Boot::default();
        let release = Arc::new(AtomicBool::new(false));
        let call = [text("I look."), vec![bash_call("a", "wait", "Wait")]].concat();
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            anthropic().turns(vec![call, text("Done.")]).shared(),
            allow_bash(),
            Some(("wait", release.clone())),
            read_places(),
            Vec::new(),
            true,
        );
        shell.conversation.service = takes;
        shell.enter("TOOL_PROMPT");
        shell.wait(|_| record.ran() == ["wait"]);
        // Its words came before the call ran.
        shell.tick(Instant::now());
        let start = Instant::now();
        shell.leave_for_agents(start);
        shell.leave_for_agents(start + Duration::from_secs(1));
        assert!(shell.conversation.modal());
        if ended {
            release.store(true, Ordering::SeqCst);
            shell.wait(|shell| !shell.conversation.works());
            let rule = Rule::parse("WebFetch").unwrap();
            crate::application::tools::judged(&record.judgement)
                .policy
                .add(permission::Kind::Allow, rule, Source::Session);
            exit_kinds::plant(
                &record,
                exit_kinds::job("*/7 * * * *", "Say the tick word."),
            );
        }
        let carried = left(&mut shell);
        assert_eq!(carried.words.as_deref(), (!ended).then_some("I look."));
        let came = usize::from(ended);
        assert_eq!((carried.rules.len(), carried.ended.len()), (came, came));
        assert_eq!(record.provider.requests().len(), 1);
    }
}

/// What goes along is kept in files, and no credential that Ryuzi holds goes there: not in a task,
/// in the words of a reply, or in what is told of ended work.
#[test]
fn no_credential_goes_along_in_a_file() {
    let scratch = Scratch::new("left-credential");
    let mut boot = Boot::default();
    let words = format!("{ANTHROPIC_KEY} is the key.");
    // Its last words go along, and the cut would leave the key's end.
    let words = format!("{words}{}", "a".repeat(16 * 1024 - words.len() + 5));
    let call = [text(&words), vec![bash_call("a", "wait", "Wait")]].concat();
    let release = Arc::new(AtomicBool::new(false));
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        anthropic().turns(vec![call, text("Done.")]).shared(),
        allow_bash(),
        Some(("wait", release.clone())),
        read_places(),
        Vec::new(),
        true,
    );
    shell.conversation.service = refused;
    let task = serde_json::json!({"id": "1", "subject": "Try the key", "description": "",
        "metadata": {"token": ANTHROPIC_KEY}, "status": "pending", "blocks": [], "blockedBy": []});
    let reopened = Reopened {
        tasks: vec![task],
        ..Reopened::default()
    };
    (shell.conversation).open_journal(cleared_journal(&scratch), &reopened);
    let prompt = format!("Try {ANTHROPIC_KEY} again.");
    exit_kinds::plant(&record, exit_kinds::job("*/7 * * * *", &prompt));
    shell.enter("TOOL_PROMPT");
    shell.wait(|_| record.ran() == ["wait"]);
    // Its words came before the call ran.
    shell.tick(Instant::now());
    let start = Instant::now();
    shell.leave_for_agents(start);
    shell.leave_for_agents(start + Duration::from_secs(1));
    let carried = asked_for(&mut shell).carried.unwrap();
    assert_eq!(carried.tasks[0]["metadata"]["token"], "<token>");
    let words = carried.words.unwrap();
    assert!(
        words.starts_with("<token> is the key.aaa"),
        "{}",
        &words[..40]
    );
    let ended = &carried.ended[0].texts[0];
    assert!(
        ended.contains("Stopped scheduled task: Try <token> again."),
        "{ended}"
    );
    release.store(true, Ordering::SeqCst);
    shell.wait(|shell| !shell.conversation.busy());
}

/// slash-background-state-120x40.json, `untold`, `untold-workflow` and `untold-stopped`: work that
/// ended during the Turn, before the Model was told so, is told of as work that did not finish. A
/// run that was stopped is told of nowhere.
#[test]
fn work_whose_end_was_not_told_is_told_of_as_unfinished() {
    let told = |shell: &mut Shell| {
        let start = Instant::now();
        shell.leave_for_agents(start);
        shell.leave_for_agents(start + Duration::from_secs(1));
        let ended = asked_for(shell).carried.unwrap().ended;
        let texts = ended.iter().flat_map(|notices| &notices.texts);
        texts.cloned().collect::<Vec<_>>()
    };
    let unfinished = "didn't finish before the previous session ended";

    let mut boot = Boot::default();
    let quick = serde_json::json!({"command": "sleep 6", "description": "Quick shell",
        "run_in_background": true});
    let mut provider = anthropic().turns(vec![vec![tool_call("bg", "Bash", quick)]]);
    let _reply = provider.hold_prompt("bg");
    let provider = provider.shared();
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.clone(),
        allow_bash(),
        None,
        read_places(),
        Vec::new(),
        true,
    );
    shell.conversation.service = refused;
    shell.enter("TOOL_PROMPT");
    shell.wait(|_| provider.requests().len() == 2);
    record.end_task(TASK, 0);
    for (name, state) in [("done", State::Completed), ("gone", State::Stopped)] {
        shell
            .conversation
            .list_run(Watch::standing(name, name, state));
    }
    let ended = told(&mut shell);
    assert_eq!(ended.len(), 2, "{ended:?}");
    let command = format!("Background shell command {unfinished}");
    assert!(ended[0].contains(&command), "{ended:?}");
    let run = format!("Background workflow \"done\" (run done) {unfinished}");
    assert!(ended[1].contains(&run), "{ended:?}");

    // The person stops a sub-agent.
    let mut boot = Boot::default();
    let mut provider = anthropic().turns(vec![vec![exit_kinds::agent_call()]]);
    let _agent = provider.hold_prompt("Hold.");
    let _reply = provider.hold_prompt("agent");
    let (mut shell, record) = background_shell(&mut boot, provider);
    shell.conversation.service = refused;
    shell.enter("TOOL_PROMPT");
    shell.wait(|_| record.provider.requests().len() == 3);
    for key in [Key::Down, Key::Down, Key::Char('x')] {
        shell.key(key);
    }
    let ended = told(&mut shell);
    assert_eq!(ended.len(), 1, "{ended:?}");
    let agent = format!("Background agent \"Read the notes\" {unfinished}");
    assert!(ended[0].contains(&agent), "{ended:?}");
}

/// What a shell sent along that tells of ended work with `notice`.
fn telling(notice: &str) -> Carried {
    let notices = Notices {
        texts: vec![notice.to_owned()],
        asks: true,
    };
    Carried {
        ended: vec![notices],
        ..Default::default()
    }
}

/// slash-background-state-120x40.json, `work-stops`: the background Session tells of ended work
/// once the person's prompts were sent, one that waited as the Session started among them.
#[test]
fn a_waiting_prompt_comes_before_the_notices_of_ended_work() {
    let mut boot = Boot::default();
    let turns = vec![text("Done."), text("Told.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    (shell.queue).push_back(Effect::Submit("QUEUED_PROMPT".into()));
    shell.conversation.take_along(telling("ENDED"), &[]);
    shell.wait(|shell| record.provider.requests().len() == 2 && !shell.conversation.busy());
    let requests = record.provider.requests();
    let last = |at: usize| requests[at].messages.last();
    assert_eq!(last(0), Some(&user("QUEUED_PROMPT")));
    assert_eq!(last(1), Some(&user("ENDED")));
}

/// Wherever the Session's process dies, ended work is told of once: the job's folder keeps a notice
/// until the conversation holds it, and the process that follows does not tell what that holds.
#[cfg(windows)]
#[test]
fn a_notice_of_ended_work_is_kept_until_the_conversation_holds_it() {
    use crate::adapters::output::{daemon, profile::data_dir};
    let scratch = Scratch::new("left-notices");
    let journal = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let turns = vec![text("First."), text("Told.")];
    let (mut shell, record) = journal_shell(&mut boot, turns, Policy::default(), None, &journal);
    let (profile, job) = (daemon::Profile::current().unwrap(), "0e87e87e");
    std::fs::create_dir_all(data_dir().unwrap().join("jobs").join(job)).unwrap();
    shell.conversation.job = Some(job.to_owned());
    let held = || daemon::carried(&profile, job);
    let sent = telling("ENDED");

    // Before the conversation is on disk another process would start as this one did.
    shell.conversation.take_along(sent.clone(), &[]);
    shell.conversation.note_carried(Instant::now());
    assert_eq!(held(), None);
    shell.conversation.carried = None;
    shell.prompt("FIRST_PROMPT");
    shell.conversation.take_along(sent.clone(), &[]);
    shell.conversation.note_carried(Instant::now());
    assert_eq!(held().as_ref(), Some(&sent));

    // Its Turn has begun, and nothing has said yet that the conversation holds the notice.
    shell.tick(Instant::now());
    let (events, end) = shell.conversation.feed_to_end();
    shell.conversation.note_carried(Instant::now());
    assert_eq!(held().as_ref(), Some(&sent));
    events.send(Event::Requesting).unwrap();
    shell.tick(Instant::now());
    shell.conversation.note_carried(Instant::now());
    assert_eq!(held(), Some(Carried::default()));
    events.send(end).unwrap();
    shell.wait(|shell| !shell.conversation.busy());
    let requests = record.provider.requests();
    assert_eq!(requests[1].messages.last(), Some(&user("ENDED")));

    // The process died before its job's folder said so.
    drop(shell);
    let mut boot = Boot::default();
    let (mut shell, _) = journal_shell(&mut boot, vec![], Policy::default(), None, &journal);
    let history = shell.conversation.history().to_vec();
    shell.conversation.take_along(sent, &history);
    assert_eq!(shell.conversation.carried, Some(Carried::default()));
}

/// `shell-tool` of the first fixture: a running call is waited for, and the shell sends no
/// request after it. When the service refuses the Session, the Turn goes on here.
#[test]
fn left_waits_for_a_running_call() {
    let mut boot = Boot::default();
    let (mut shell, record, release) = in_a_call(&mut boot);
    let start = Instant::now();
    shell.key(Key::Left);
    assert_eq!(told(&shell), [waits()]);
    stays(&mut shell, start + Duration::from_secs(9));
    release.store(true, Ordering::SeqCst);
    let launch = asked_for(&mut shell);
    assert!(asks_again(&launch));
    assert_eq!(record.provider.requests().len(), 1);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.provider.requests().len(), 2);
    assert!(shell.screen().contains(&"● Done.".to_owned()));
}

/// `again` and `ten-seconds`: a second Left ends the wait, and so do ten seconds.
#[test]
fn a_second_left_or_ten_seconds_end_the_wait() {
    for again in [true, false] {
        let mut boot = Boot::default();
        let (mut shell, _record, release) = in_a_call(&mut boot);
        let start = Instant::now();
        shell.leave_for_agents(start);
        stays(&mut shell, start + Duration::from_millis(9_999));
        if again {
            shell.leave_for_agents(start + Duration::from_secs(1));
        } else {
            assert_eq!(shell.departed(start + Duration::from_secs(10)), None);
        }
        // After ten seconds the service is asked, and may have answered, within that one call.
        let asked = shell.conversation.modal() || refusal(&shell).is_some();
        assert!(asked, "again: {again}");
        assert!(asks_again(&asked_for(&mut shell)));
        release.store(true, Ordering::SeqCst);
        shell.wait(|shell| !shell.conversation.busy());
    }
}

/// `queued` and `queued-in-call`: a prompt that waits for the Turn is waited for longer than ten
/// seconds and goes along. A Turn without its reply is asked for again before it. When the service
/// refuses the Session, the prompt is sent here.
#[test]
fn a_queued_prompt_goes_along() {
    let mut boot = Boot::default();
    let (mut shell, provider, release) = released(&mut boot);
    shell.enter("BUSY_PROMPT");
    shell.enter("QUEUED_PROMPT");
    let start = Instant::now();
    shell.key(Key::Left);
    stays(&mut shell, start + Duration::from_secs(60));
    assert_eq!(told(&shell), [waits()]);
    (0..3).for_each(|_| release.send(()).unwrap());
    let launch = asked_for(&mut shell);
    assert_eq!(launch.prompt.as_deref(), Some("QUEUED_PROMPT"));
    assert!(!asks_again(&launch));
    assert_eq!(named(&launch), ("BUSY_PROMPT", Some("The reply.")));
    (0..3).for_each(|_| release.send(()).unwrap());
    shell.wait(|shell| !shell.conversation.busy());
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].messages.last(), Some(&user("QUEUED_PROMPT")));

    let mut boot = Boot::default();
    let (mut shell, record, release) = in_a_call(&mut boot);
    shell.key(Key::Left);
    shell.enter("NEXT_PROMPT");
    release.store(true, Ordering::SeqCst);
    let launch = asked_for(&mut shell);
    assert_eq!(launch.prompt.as_deref(), Some("NEXT_PROMPT"));
    assert!(asks_again(&launch));
    assert_eq!(named(&launch).0, "TOOL_PROMPT");
    shell.wait(|shell| !shell.conversation.busy());
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    assert!(format!("{:?}", requests[1].messages.last()).contains("NEXT_PROMPT"));
}

/// A prompt its hooks still look at is in no journal, so a second press takes it along: the Session
/// it opens asks its own hooks. With nothing before it, that Session is a new one.
#[test]
fn a_prompt_its_hooks_look_at_goes_along() {
    for later in [false, true] {
        let scratch = Scratch::new("left-hook");
        let mut boot = Boot::default();
        let hook = "case $(cat) in *HELD*) until test -e go; do sleep 0.1; done;; esac";
        let hooks = serde_json::json!({"UserPromptSubmit": [lifecycle_hooks::group(hook)]});
        let turns = vec![text("The reply."); 2];
        let (mut shell, record) = lifecycle_hooks::lifecycle(&mut boot, &scratch, hooks, turns);
        shell.conversation.service = refused;
        if later {
            shell.prompt("FIRST_PROMPT");
        }
        shell.enter("HELD_PROMPT");
        let start = Instant::now();
        shell.leave_for_agents(start);
        stays(&mut shell, start);
        shell.leave_for_agents(start + Duration::from_secs(1));
        let launch = asked_for(&mut shell);
        assert_eq!(launch.prompt.as_deref(), Some("HELD_PROMPT"));
        assert!(!asks_again(&launch));
        assert_eq!(launch.resumed.is_some(), later);
        assert_eq!(named(&launch).0, "HELD_PROMPT");
        assert_eq!(record.provider.requests().len(), usize::from(later));
        // The service refused the Session: the prompt is sent here once its hook has ended.
        std::fs::write(scratch.0.join("go"), "").unwrap();
        shell.wait(|shell| !shell.conversation.busy());
        assert_eq!(record.provider.requests().len(), 1 + usize::from(later));
    }
}

/// `late-question`: ten seconds after the key the shell says that a question waits; it is left
/// once that is answered and the call has run.
#[test]
fn a_question_is_waited_for() {
    let mut boot = Boot::default();
    let mut provider = anthropic().turns(vec![vec![], text("Done.")]);
    let answer = provider.hold_prompt("TOOL_PROMPT");
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        read_places(),
        Vec::new(),
        true,
    );
    shell.conversation.service = refused;
    shell.enter("TOOL_PROMPT");
    let start = Instant::now();
    shell.leave_for_agents(start);
    answer
        .send(vec![bash_call("ask", "mkdir open-marker", "Make a folder")])
        .unwrap();
    shell.wait(|shell| shell.conversation.asking());
    for seconds in [9, 10, 11, 60] {
        assert_eq!(shell.departed(start + Duration::from_secs(seconds)), None);
        assert!(shell.conversation.asking());
    }
    let waiting = recorded("late-question", "Still backgrounding");
    let notices =
        |entry: &Entry| matches!(entry, Entry::Notice(text) if *text == waiting["∷ ".len()..]);
    let said = shell.transcript.iter().filter(|entry| notices(entry));
    assert_eq!(said.count(), 1, "{:?}", shell.transcript);
    shell.key(Key::Enter);
    assert!(asks_again(&asked_for(&mut shell)));
    assert_eq!(record.ran(), ["mkdir open-marker"]);
    shell.wait(|shell| !shell.conversation.busy());
}

/// The work of a sub-agent that the Turn waits for would begin again in the background Session,
/// so it is waited for until the key is pressed again (chunk-5gvh4fmz.js, `N7l`; not recorded:
/// the reference ran every sub-agent in the background).
#[test]
fn a_running_sub_agent_is_waited_for() {
    let call = |id: &str, prompt: &str| {
        let input = serde_json::json!({"description": "FG task", "prompt": prompt,
            "subagent_type": "general-purpose", "run_in_background": false});
        tool_call(id, "Agent", input)
    };
    let mut boot = Boot::default();
    let calls = vec![call("one", "Say hello.")];
    let mut provider = anthropic().turns(vec![calls, vec![], text("Done.")]);
    let answer = provider.hold_prompt("Say hello.");
    let (mut shell, record) =
        subagent_recordings::agent_shell(&mut boot, provider, Policy::default());
    shell.conversation.service = refused;
    shell.enter("AGENT_PROMPT");
    shell.wait(|shell| {
        shell.conversation.running_agents() == 1 && record.provider.requests().len() == 2
    });
    let start = Instant::now();
    shell.leave_for_agents(start);
    stays(&mut shell, start + Duration::from_secs(10));
    let waiting = "Still backgrounding after the current tool — waiting for 1 running subagent so \
                   the work carries over. Press ← again to skip ahead and restart it from the \
                   beginning.";
    assert_eq!(
        shell.transcript.last(),
        Some(&Entry::Notice(waiting.into()))
    );
    stays(&mut shell, start + Duration::from_secs(60));
    shell.leave_for_agents(start + Duration::from_secs(61));
    assert!(asks_again(&asked_for(&mut shell)));
    answer.send(text("Hello.")).unwrap();
    shell.wait(|shell| !shell.conversation.busy());
}

/// `draft`: a draft that stands as the wait ends keeps the Session here, whether the ten seconds
/// or the work ended it, and the Turn goes on.
#[test]
fn a_draft_keeps_the_session() {
    for ended in [true, false] {
        let mut boot = Boot::default();
        let (mut shell, record, release) = in_a_call(&mut boot);
        let start = Instant::now();
        shell.leave_for_agents(start);
        shell.key(Key::Char('a'));
        let unsent = recorded("draft", "Backgrounding cancelled");
        if ended {
            release.store(true, Ordering::SeqCst);
            shell.wait(|shell| shell.conversation.turn_running() && !shell.conversation.works());
            stays(&mut shell, start + Duration::from_secs(1));
        } else {
            stays(&mut shell, start + Duration::from_secs(10));
        }
        assert_eq!(told(&shell), [waits(), unsent], "ended: {ended}");
        // Nothing is waited for any more, and the next Left moves the cursor.
        stays(&mut shell, start + Duration::from_secs(60));
        shell.key(Key::Left);
        shell.key(Key::Char('b'));
        assert_eq!(shell.composer.draft().text(), "ba");
        release.store(true, Ordering::SeqCst);
        shell.wait(|shell| !shell.conversation.busy());
        assert_eq!(record.provider.requests().len(), 2);
        stays(&mut shell, start + Duration::from_secs(60));
    }
}

/// `stopped` and `stopped-ctrl-c`: a stop keeps the Session here. The next Left leaves at once.
#[test]
fn a_stopped_turn_keeps_its_session() {
    for (label, stop) in [("stopped", Key::Esc), ("stopped-ctrl-c", Key::CtrlC)] {
        let mut boot = Boot::default();
        let (mut shell, record, _release) = in_a_call(&mut boot);
        shell.key(Key::Left);
        shell.key(stop);
        shell.wait(|shell| !shell.conversation.busy());
        stays(&mut shell, Instant::now());
        let cancelled = recorded(label, "Backgrounding cancelled");
        assert_eq!(told(&shell), [waits(), cancelled], "{label}");
        shell.key(Key::Left);
        assert!(shell.conversation.modal(), "{label}");
        assert_eq!(asked_for(&mut shell).prompt, None);
        assert_eq!(record.provider.requests().len(), 1);
    }
}

/// `queued-command`: a command that waits for the Turn would be lost, so the Session stays and
/// says so once. So would the picture of a prompt. One queued during the wait ends it.
#[test]
fn a_queued_command_keeps_the_session() {
    for pictured in [false, true] {
        let mut boot = Boot::default();
        let (mut shell, _provider, release) = released(&mut boot);
        shell.enter("BUSY_PROMPT");
        if pictured {
            enter_picture(&mut shell, "Look.");
        } else {
            shell.enter("/compact");
        }
        for _ in 0..2 {
            shell.key(Key::Left);
            stays(&mut shell, Instant::now() + Duration::from_secs(60));
        }
        assert_eq!(told(&shell), [recorded("queued-command", "Cannot open")]);
        drop(release);
        shell.wait(|shell| !shell.conversation.busy());
    }

    let mut boot = Boot::default();
    let (mut shell, provider, release) = released(&mut boot);
    shell.enter("BUSY_PROMPT");
    shell.key(Key::Left);
    shell.enter("/compact");
    (0..3).for_each(|_| release.send(()).unwrap());
    shell.wait(|shell| !shell.conversation.turn_running());
    assert_eq!(provider.requests().len(), 1);
    stays(&mut shell, Instant::now());
    let lost = "∷ Backgrounding cancelled — 1 queued command would be lost. Press ← again once \
                the queue clears.";
    assert_eq!(told(&shell), [waits(), lost.to_owned()]);
    drop(release);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(provider.requests().len(), 2, "the compaction follows");
}

/// Sends `prompt` with a picture.
fn enter_picture(shell: &mut Shell, prompt: &str) {
    prompt.chars().for_each(|c| drop(shell.key(Key::Char(c))));
    let image = Image {
        media_type: "image/png".into(),
        data: String::new(),
    };
    shell
        .composer
        .paste_image(Instant::now(), |number| PastedImage {
            number,
            image: Arc::new(image),
            source: None,
        });
    shell.key(Key::Enter);
}

/// A prompt that crosses the window waits for an automatic compaction, and goes along when that is
/// waited for no longer. When the service refuses the Session, it is sent here. A picture would not
/// go along, so a prompt with one keeps the Session.
#[test]
fn a_prompt_that_waits_for_a_compaction_goes_along() {
    let crossing = "This prompt crosses the window.";
    for pictured in [false, true] {
        let scratch = Scratch::new("left-compacting");
        let project = scratch.0.join(".ryuzi");
        std::fs::create_dir_all(&project).unwrap();
        let settings = r#"{"autoCompactWindow":100000}"#;
        std::fs::write(project.join("settings.json"), settings).unwrap();
        let mut boot = Boot::default();
        let summary = "<summary>Short.</summary>";
        let mut provider = anthropic().replying(&["1", "2", "THIRD_REPLY", summary, "Done."]);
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
        shell.conversation.service = refused;
        for prompt in ["First.", "Second.", "THIRD_PROMPT"] {
            shell.prompt(prompt);
        }
        let start = Instant::now();
        if pictured {
            enter_picture(&mut shell, crossing);
            shell.leave_for_agents(start);
            stays(&mut shell, start + Duration::from_secs(60));
            let kept = recorded("queued-command", "Cannot open");
            assert_eq!(told(&shell), [kept]);
        } else {
            shell.enter(crossing);
            shell.leave_for_agents(start);
            assert_eq!(told(&shell), [waits()]);
            assert_eq!(shell.departed(start + Duration::from_secs(10)), None);
            let launch = asked_for(&mut shell);
            assert_eq!(launch.prompt.as_deref(), Some(crossing));
            assert!(!asks_again(&launch));
            assert_eq!(named(&launch), ("THIRD_PROMPT", Some("THIRD_REPLY")));
        }
        shell.wait(|shell| !shell.conversation.busy());
        let requests = record.provider.requests();
        assert_eq!(requests.len(), 5, "pictured: {pictured}");
        assert!(requests[3].context.compacting);
        let sent = format!("{:?}", requests[4].messages);
        assert_eq!(sent.matches(crossing).count(), 1, "{sent}");
        assert_eq!(sent.contains("image/png"), pictured, "{sent}");
    }
}

/// `command` and `compaction`: a command typed in shell mode and a compaction are waited for as
/// a Turn is, and the whole conversation goes along.
#[test]
fn left_waits_for_a_command_and_a_compaction() {
    let mut boot = Boot::default();
    let (mut shell, record, release) = calling(&mut boot);
    shell.enter("!wait");
    shell.wait(|_| record.ran() == ["wait"]);
    let start = Instant::now();
    shell.leave_for_agents(start);
    assert_eq!(told(&shell), [waits()]);
    stays(&mut shell, start + Duration::from_secs(9));
    assert_eq!(shell.departed(start + Duration::from_secs(10)), None);
    asked_for(&mut shell);
    release.store(true, Ordering::SeqCst);
    shell.wait(|shell| !shell.conversation.busy());

    let mut boot = Boot::default();
    let (mut shell, _provider, release) = released(&mut boot);
    for prompt in ["One.", "Two."] {
        (0..3).for_each(|_| release.send(()).unwrap());
        shell.prompt(prompt);
    }
    shell.enter("/compact");
    let start = Instant::now();
    shell.leave_for_agents(start);
    assert_eq!(told(&shell), [waits()]);
    stays(&mut shell, start + Duration::from_secs(9));
    shell.leave_for_agents(start + Duration::from_secs(2));
    let launch = asked_for(&mut shell);
    assert_eq!(launch.prompt, None);
    assert!(!asks_again(&launch));
    assert_eq!(named(&launch), ("Two.", Some("The reply.")));
}

/// `named` and `shell-only`: the job is named after the conversation's last prompt. A conversation
/// without a prompt goes along unnamed, and one that Ryuzi's commands alone fill does not.
#[test]
fn the_job_is_named_after_the_last_prompt() {
    let mut boot = Boot::default();
    let mut shell = answering(&mut boot, &["FIRST_REPLY", "SECOND_REPLY"]);
    shell.conversation.service = refused;
    shell.enter("/status");
    shell.key(Key::Esc);
    shell.key(Key::Left);
    let launch = asked_for(&mut shell);
    assert_eq!((launch.resumed, launch.handed), (None, None));
    for prompt in ["FIRST_PROMPT", "SECOND_PROMPT"] {
        shell.prompt(prompt);
    }
    shell.key(Key::Left);
    let launch = asked_for(&mut shell);
    assert!(launch.resumed.is_some());
    assert_eq!(named(&launch), ("SECOND_PROMPT", Some("SECOND_REPLY")));

    let mut boot = Boot::default();
    let turns = vec![text("BANG_REPLY")];
    let (mut shell, _record) = tool_shell(&mut boot, turns, allow_bash(), None);
    shell.conversation.service = refused;
    shell.prompt("!echo BANG_RAN");
    shell.wait(|shell| !shell.conversation.busy());
    shell.key(Key::Left);
    let launch = asked_for(&mut shell);
    assert!(launch.resumed.is_some());
    assert_eq!(named(&launch), ("(backgrounded)", Some("BANG_REPLY")));
}

/// A sub-agent's message that started the last Turn names no job: the person's last prompt does.
#[test]
fn a_sub_agents_message_names_no_job() {
    let mut turns = vec![
        vec![one_transcript::agent("a1", "One task", "CHILD_ONE", true)],
        text("STARTED."),
        text("TOLD."),
    ];
    turns.extend(vec![vec![]; 3]);
    let mut provider = anthropic().turns(turns);
    let [child, offered, _sent] = ["CHILD_ONE", "s1", "m1"].map(|of| provider.hold_prompt(of));
    let mut boot = Boot::default();
    let (mut shell, _record) = subagent_recordings::background_shell(&mut boot, provider);
    shell.conversation.service = refused;
    let idle = |shell: &Shell, reply: &str| {
        !shell.conversation.busy() && shell.screen().iter().any(|row| row.contains(reply))
    };
    shell.enter("ONLY_PROMPT");
    shell.wait(|shell| idle(shell, "STARTED."));
    let offer = serde_json::json!({"query": "select:SendMessage"});
    child
        .send(vec![tool_call("s1", "ToolSearch", offer)])
        .unwrap();
    let message = serde_json::json!({"to": "main", "message": "MESSAGE_BODY"});
    offered
        .send(vec![tool_call("m1", "SendMessage", message)])
        .unwrap();
    shell.wait(|shell| idle(shell, "TOLD."));
    shell.key(Key::Left);
    let launch = asked_for(&mut shell);
    assert_eq!(named(&launch), ("ONLY_PROMPT", Some("TOLD.")));
}

/// `listed`: Left on the footer's selected agent list, and in the view of a sub-agent, does
/// nothing.
#[test]
fn left_does_nothing_on_the_footers_list() {
    let mut boot = Boot::default();
    let (mut shell, _record, _release) = subagent_recordings::held_kill_agent(&mut boot);
    shell.conversation.service = |_, _| panic!("the Session was left");
    shell.key(Key::Down);
    shell.key(Key::Down);
    let selected = shell.screen();
    assert!(
        selected.iter().any(|row| row.starts_with("❯ ◯")),
        "{selected:#?}"
    );
    shell.key(Key::Left);
    assert_eq!(shell.screen()[36..], selected[36..]);
    shell.key(Key::Enter);
    assert!(shell.conversation.viewed_agent().is_some());
    shell.key(Key::Left);
    assert!(shell.conversation.viewed_agent().is_some());
    assert!(!shell.conversation.modal());
}
