//! EnterPlanMode in the shell: its question, its rows, and what a resumed Session keeps.
use super::*;
use crate::adapters::output::journal::Projects;
use crate::application::session::Store;
use crate::application::tools;
use serde_json::json;

const ENTER: &str = "EnterPlanMode";
const INTERRUPTED_ROW: &str = "● Interrupted while entering plan mode";
const DECLINED_ROW: &str = "● Declined to enter plan mode";

// A resume by identifier needs a UUID.
const YES: &str = "11111111-1111-4111-8111-111111111111";
const KEY: &str = "22222222-2222-4222-8222-222222222222";
const NO: &str = "33333333-3333-4333-8333-333333333333";
const ESC: &str = "44444444-4444-4444-8444-444444444444";

/// A store of Sessions for the workspace D:\p\ws in `scratch`.
fn store(scratch: &Scratch) -> Projects {
    Projects {
        workspace: PathBuf::from(fixture_path!("ws")),
        data: scratch.0.clone(),
        entrypoint: Entrypoint::Shell,
        recipient: None,
    }
}

/// An interactive shell whose Model gives `turns`, keeping Session `id` in `store`.
fn session<'a>(
    boot: &'a mut Boot,
    turns: Vec<Vec<Content>>,
    policy: Policy,
    store: &Projects,
    id: &str,
) -> (Shell<'a>, ToolRecord) {
    let provider = anthropic().turns(turns).shared();
    let (mut shell, record) = tool_shell_with(
        boot,
        provider,
        policy,
        None,
        read_places(),
        edit_files(),
        true,
    );
    shell
        .conversation
        .open_journal(Recorder::new(store.create(id)), &Reopened::default());
    (shell, record)
}

/// A shell whose Model calls EnterPlanMode and then replies, its question open.
fn asking<'a>(
    boot: &'a mut Boot,
    policy: Policy,
    store: &Projects,
    id: &str,
) -> (Shell<'a>, ToolRecord) {
    let turns = vec![vec![tool_call("p1", ENTER, json!({}))], text("Planning.")];
    let (mut shell, record) = session(boot, turns, policy, store, id);
    shell.enter("Add a feature.");
    shell.wait(|s| s.conversation.modal());
    (shell, record)
}

/// Session `id` reopened in a new shell: its transcript and the mode a resume starts in.
fn resumed(boot: &mut Boot, store: &Projects, id: &str) -> (Entries, Mode) {
    let saved = store.find(id).unwrap();
    let (journal, reopened) = store.open(&saved).unwrap();
    let mode = resumed_mode(
        Mode::Default,
        reopened.saved_mode,
        &permission::Launch::default(),
        ModeOpening::Launch(Entrypoint::Shell, &cli::Reopen::Resume(id.into())),
    );
    let provider = anthropic().turns(vec![]).shared();
    let (mut shell, _) = tool_shell_with(
        boot,
        provider,
        Policy::default(),
        None,
        read_places(),
        Vec::new(),
        true,
    );
    let entries = shell
        .conversation
        .open_journal(Recorder::reopened(journal, &reopened), &reopened);
    (entries, mode)
}

/// The result of call `id` among `messages`.
fn result_of(messages: &[Message], id: &str) -> Option<ToolResult> {
    let mut results = messages
        .iter()
        .filter_map(|message| match message {
            Message::UserBlocks(blocks) => Some(blocks),
            _ => None,
        })
        .flatten()
        .filter_map(|block| match block {
            Content::ToolResult(result) if result.tool_use_id == id => Some(result.clone()),
            _ => None,
        });
    let first = results.next();
    assert!(results.next().is_none(), "duplicate result for {id}");
    first
}

fn question_rows(focus: usize) -> Vec<String> {
    let marker = |index| if index == focus { '❯' } else { ' ' };
    vec![
        String::new(),
        String::new(),
        "─".repeat(WIDTH),
        " Enter plan mode?".into(),
        " Ryuzi explores the code and writes a plan. No code changes until you approve it.".into(),
        String::new(),
        " In plan mode, you are still asked about every action that you would otherwise be asked \
         about."
            .into(),
        String::new(),
        format!(" {} Yes, enter plan mode", marker(0)),
        format!(" {} No", marker(1)),
    ]
}

const ENTERED_ROWS: [&str; 2] = [
    "● Entered plan mode",
    "  ⎿ \u{a0}Ryuzi is exploring and planning an approach.",
];

/// The question's rows and choices, with no lasting choice, even under a rule that allows
/// EnterPlanMode; arrows move the focus, and Tab and digits do nothing.
#[test]
fn enter_plan_question() {
    let scratch = Scratch::new("enter-plan-question");
    let store = store(&scratch);
    let launch = permission::Launch {
        allow: vec![Rule::parse(ENTER).unwrap()],
        ..permission::Launch::default()
    };
    let mut boot = Boot::default();
    let (mut shell, record) = asking(&mut boot, Policy::new(&launch, &[], true), &store, "q");
    let rows = shell.conversation.panel(WIDTH).unwrap();
    assert_eq!(rows, question_rows(0));
    assert!(!rows
        .iter()
        .any(|row| row.contains("always") || row.contains("ask again")));
    shell.key(Key::Tab);
    assert_eq!(shell.conversation.panel(WIDTH).unwrap(), question_rows(0));
    for c in "yes0123456789".chars() {
        shell.key(Key::Char(c));
        assert_eq!(shell.conversation.panel(WIDTH).unwrap(), question_rows(0));
    }
    let paste = Input::Paste("no\n1".into());
    shell.input(paste, Instant::now(), WIDTH, HEIGHT);
    assert_eq!(shell.conversation.panel(WIDTH).unwrap(), question_rows(0));
    assert!(shell.composer.draft().is_empty());
    shell.key(Key::Down);
    assert_eq!(shell.conversation.panel(WIDTH).unwrap(), question_rows(1));
    shell.key(Key::Up);
    assert_eq!(shell.conversation.panel(WIDTH).unwrap(), question_rows(0));
    // Both lines wrap at words on a narrow screen.
    let narrow = shell.conversation.panel(64).unwrap();
    assert_eq!(
        narrow[4..10],
        [
            " Ryuzi explores the code and writes a plan. No code changes",
            " until you approve it.",
            "",
            " In plan mode, you are still asked about every action that you",
            " would otherwise be asked about.",
            "",
        ]
    );
    assert_eq!(shell.conversation.mode(), Mode::Default);
    assert_eq!(record.provider.requests().len(), 1);
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
}

/// Yes enters plan mode as Shift+Tab does: the footer, the result the Model gets, the rows in
/// place of the call, and a resume that restores plan mode as it does after Shift+Tab.
#[test]
fn enter_plan_yes() {
    let scratch = Scratch::new("enter-plan-yes");
    let store = store(&scratch);
    let mut boot = Boot::default();
    let (mut shell, record) = asking(&mut boot, Policy::default(), &store, YES);
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    let screen = shell.screen();
    let at = screen
        .iter()
        .position(|row| row == ENTERED_ROWS[0])
        .unwrap();
    assert_eq!(screen[at..=at + 1], ENTERED_ROWS);
    assert!(!screen.iter().any(|row| row.contains(ENTER)));
    assert!(screen.iter().any(|row| row.starts_with(PLAN_FOOTER)));
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    let result = result_of(&requests[1].messages, "p1").unwrap();
    assert_eq!(result.content, tools::plan::ENTERED);
    assert!(requests[1].messages.iter().any(tools::plan::is_reminder));
    assert!(tools::judged(&record.judgement).plan_path().is_some());
    let live = shell.transcript.clone();
    drop(shell);
    let saved = journal::reopen(kept(&store.find(YES).unwrap().location));
    assert!(saved.records.contains(&Record::PermissionMode {
        mode: Mode::Plan,
        origin: journal::ModeOrigin::Key
    }));
    let (entries, mode) = resumed(&mut boot, &store, YES);
    let shown = live.iter().find(|e| e.rows(WIDTH) == ENTERED_ROWS).unwrap();
    assert!(entries.contains(shown));
    // The same Session entered by Shift+Tab resumes in the same mode.
    let (mut manual, _) = session(
        &mut boot,
        vec![text("Planning.")],
        Policy::default(),
        &store,
        KEY,
    );
    manual.key(Key::BackTab);
    manual.key(Key::BackTab);
    assert_eq!(manual.conversation.mode(), Mode::Plan);
    manual.prompt("Add a feature.");
    drop(manual);
    let (_, by_hand) = resumed(&mut boot, &store, KEY);
    assert_eq!((mode, by_hand), (Mode::Plan, Mode::Plan));
}

/// No and Esc each leave the mode as it was, give the Model the rejection a declined call gets,
/// and show one row, also when the Session is resumed.
#[test]
fn enter_plan_no_and_esc() {
    for (case, keys) in [(NO, vec![Key::Down, Key::Enter]), (ESC, vec![Key::Esc])] {
        let scratch = Scratch::new(&format!("enter-plan-{}", &case[..1]));
        let store = store(&scratch);
        let mut boot = Boot::default();
        let (mut shell, record) = asking(&mut boot, Policy::default(), &store, case);
        for key in keys {
            shell.key(key);
        }
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(shell.conversation.mode(), Mode::Default, "{case}");
        assert!(shell
            .transcript
            .contains(&Entry::Row("● Declined to enter plan mode".into())));
        let screen = shell.screen();
        assert!(!screen
            .iter()
            .any(|row| row.contains(ENTER) || row.contains("Entered")));
        assert_eq!(record.provider.requests().len(), 1, "{case}");
        drop(shell);
        let saved = journal::reopen(kept(&store.find(case).unwrap().location));
        let result = result_of(&saved.history, "p1").unwrap();
        assert_eq!(result.content, tools::REJECTED);
        assert!(!saved
            .records
            .iter()
            .any(|r| matches!(r, Record::PermissionMode { .. })));
        let (entries, mode) = resumed(&mut boot, &store, case);
        assert_eq!(mode, Mode::Default);
        assert!(entries.contains(&Entry::Row("● Declined to enter plan mode".into())));
        assert!(!entries
            .iter()
            .any(|e| e.rows(WIDTH).join("\n").contains(ENTER)));
    }
}

fn mode_keys(records: &[Record]) -> Vec<Mode> {
    records
        .iter()
        .filter_map(|record| match record {
            Record::PermissionMode { mode, origin } => {
                assert_eq!(*origin, journal::ModeOrigin::Key);
                Some(*mode)
            }
            _ => None,
        })
        .collect()
}

/// Hold the worker before it receives the answer, so the second key always wins the race.
#[test]
fn enter_plan_immediate_key() {
    for (key, queued) in [
        (Key::Esc, false),
        (Key::CtrlC, false),
        (Key::Esc, true),
        (Key::SendNow, true),
        (Key::BackTab, false),
    ] {
        let scratch = Scratch::new("enter-immediate");
        let store = store(&scratch);
        let mut boot = Boot::default();
        let turns = vec![vec![tool_call("p1", ENTER, json!({}))], text("Done.")];
        let (mut shell, record) = session(&mut boot, turns, Policy::default(), &store, YES);
        let steps = shell.conversation.hold_steps();
        shell.enter("Plan it.");
        let resume = at_step(&steps, ToolStep::Question);
        drop(steps);
        if queued {
            shell.enter("Next.");
        }
        shell.wait(|s| s.conversation.modal());
        shell.key(Key::Enter);
        assert_eq!(shell.conversation.mode(), Mode::Plan);
        shell.key(key);
        resume.send(()).unwrap();
        finish_turn(&mut shell);
        let requests = record.provider.requests();
        let mut modes = vec![Mode::Plan];
        // Ctrl+C stops the running Turn as Esc does
        // (fixtures/terminal/ctrlc-during-turn-120x40.json).
        let continued = queued || matches!(key, Key::BackTab);
        assert_eq!(requests.len(), 1 + usize::from(continued), "{key:?}");
        if key == Key::BackTab {
            modes.push(Mode::Default);
            assert!(!requests[1].messages.iter().any(tools::plan::is_exit));
            assert!(!requests[1].messages.iter().any(tools::plan::is_reminder));
        }
        if let Some(next) = requests.get(1) {
            let result = result_of(&next.messages, "p1").unwrap();
            assert_eq!(result.content, tools::plan::ENTERED);
        }
        let mode = *modes.last().unwrap();
        assert_eq!(shell.conversation.mode(), mode);
        let rows = |e: &&Entry| e.rows(WIDTH) == ENTERED_ROWS;
        assert_eq!(shell.transcript.iter().filter(rows).count(), 1);
        drop(shell);
        let saved = journal::reopen(kept(&store.find(YES).unwrap().location));
        assert_eq!(mode_keys(&saved.records), modes);
        let result = result_of(&saved.history, "p1").unwrap();
        assert_eq!(result.content, tools::plan::ENTERED);
        let (entries, reopened) = resumed(&mut boot, &store, YES);
        assert_eq!(reopened, mode);
        assert_eq!(entries.iter().filter(rows).count(), 1);
    }
}

#[test]
fn enter_plan_ctrl_c_then_escape_during_reply() {
    let scratch = Scratch::new("enter-provider");
    let store = store(&scratch);
    let mut boot = Boot::default();
    let (provider, gate) = anthropic()
        .turns(vec![vec![tool_call("p1", ENTER, json!({}))]])
        .gated(&["Later."]);
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        read_places(),
        Vec::new(),
        true,
    );
    shell
        .conversation
        .open_journal(Recorder::new(store.create(YES)), &Reopened::default());
    shell.enter("Plan it.");
    shell.wait(|s| s.conversation.modal());
    shell.key(Key::Enter);
    shell.conversation.handoff_before_answered();
    let until = Instant::now() + Duration::from_secs(10);
    while record.provider.requests().len() < 2 {
        assert!(Instant::now() < until);
        thread::yield_now();
    }
    let (_, interrupt) = shell.conversation.turn_control();
    // Ctrl+C stops the running Turn as Esc does, and the Esc after it finds nothing to stop
    // (fixtures/terminal/ctrlc-during-turn-120x40.json).
    shell.key(Key::CtrlC);
    assert!(interrupt.is_set());
    assert!(!shell.conversation.busy());
    shell.key(Key::Esc);
    assert!(!shell.conversation.busy());
    drop(gate);
    shell.prompt("Continue.");
    for request in &record.provider.requests()[1..] {
        let result = result_of(&request.messages, "p1").unwrap();
        assert_eq!(result.content, tools::plan::ENTERED);
    }
    drop(shell);
    let saved = journal::reopen(kept(&store.find(YES).unwrap().location));
    let result = result_of(&saved.history, "p1").unwrap();
    assert_eq!(result.content, tools::plan::ENTERED);
}

#[test]
fn enter_plan_behind_panel() {
    for cycle in [false, true] {
        let scratch = Scratch::new("enter-panel");
        let mut boot = Boot::default();
        let turns = vec![vec![tool_call("p1", ENTER, json!({}))], text("Done.")];
        let (mut shell, record) =
            session(&mut boot, turns, Policy::default(), &store(&scratch), KEY);
        let steps = shell.conversation.hold_steps();
        shell.enter("Plan it.");
        shell.enter("/status");
        let resume = at_step(&steps, ToolStep::Question);
        drop(steps);
        shell.tick(Instant::now());
        assert!(shell.conversation.modal());
        assert_ne!(shell.conversation.panel(WIDTH).unwrap(), question_rows(0));
        if cycle {
            shell.conversation.cycle_mode();
            shell.conversation.cycle_mode();
        }
        shell.key(Key::Esc);
        resume.send(()).unwrap();
        if !cycle {
            shell.wait(|s| s.conversation.modal());
            assert_eq!(shell.conversation.panel(WIDTH).unwrap(), question_rows(0));
            shell.key(Key::Enter);
        }
        finish_turn(&mut shell);
        assert_eq!(shell.conversation.mode(), Mode::Plan);
        let requests = record.provider.requests();
        let result = result_of(&requests[1].messages, "p1").unwrap();
        assert_eq!(result.content, tools::plan::ENTERED);
    }
}

#[test]
fn enter_plan_interrupted_before_question() {
    for (key, queued, behind_panel, step) in [
        (Key::Esc, false, false, ToolStep::Ready),
        (Key::Esc, true, false, ToolStep::Ready),
        (Key::SendNow, true, false, ToolStep::Ready),
        (Key::Esc, true, false, ToolStep::Question),
        (Key::SendNow, true, false, ToolStep::Question),
        (Key::Esc, false, true, ToolStep::Question),
        (Key::SendNow, true, true, ToolStep::Question),
    ] {
        let scratch = Scratch::new("enter-interrupt");
        let store = store(&scratch);
        let mut boot = Boot::default();
        let mut calls = vec![
            tool_call("p1", ENTER, json!({})),
            tool_call("p2", ENTER, json!({})),
        ];
        if behind_panel {
            calls.insert(0, read_call("r", fixture_path!("ws", "unread.txt")));
        }
        let (mut shell, record) = session(
            &mut boot,
            vec![calls, text("Done.")],
            Policy::default(),
            &store,
            ESC,
        );
        let steps = shell.conversation.hold_steps();
        shell.enter("Plan it.");
        // Queue after Esc at Ready so the deferred result shares the marker.
        let queue_later = queued && key == Key::Esc && step == ToolStep::Ready;
        if queued && !queue_later {
            shell.enter("Next.");
        }
        if behind_panel {
            shell.enter("/status");
            for step in [ToolStep::Running, ToolStep::Recorded, ToolStep::Answered] {
                at_step(&steps, step).send(()).unwrap();
            }
        }
        let resume = at_step(&steps, step);
        drop(steps);
        if behind_panel {
            shell.tick(Instant::now());
            assert!(shell.conversation.modal());
            shell.key(Key::Esc);
        }
        shell.key(key);
        if queue_later {
            shell.enter("Next.");
        }
        resume.send(()).unwrap();
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(shell.conversation.mode(), Mode::Default);
        let requests = record.provider.requests();
        assert_eq!(requests.len(), 1 + usize::from(queued));
        let live = shell.transcript.clone();
        drop(shell);
        let saved = journal::reopen(kept(&store.find(ESC).unwrap().location));
        for history in
            std::iter::once(&saved.history).chain(requests.iter().skip(1).map(|r| &r.messages))
        {
            if behind_panel {
                assert!(result_of(history, "r")
                    .unwrap()
                    .content
                    .contains("unread line"));
            }
            assert_eq!(result_of(history, "p1").unwrap().content, tools::REJECTED);
            assert_eq!(result_of(history, "p2").unwrap().content, tools::CANCELLED);
        }
        let (entries, _) = resumed(&mut boot, &store, ESC);
        for transcript in [live, entries] {
            let rows: Vec<_> = transcript.iter().flat_map(|e| e.rows(WIDTH)).collect();
            assert!(!rows.iter().any(|r| r.contains("Did not run")), "{rows:?}");
            let plan: Vec<_> = rows
                .iter()
                .filter(|r| r.contains("plan mode"))
                .map(String::as_str)
                .collect();
            let first = if queued {
                INTERRUPTED_ROW
            } else {
                DECLINED_ROW
            };
            assert_eq!(plan, [first, INTERRUPTED_ROW], "{key:?} {rows:?}");
        }
    }
}

#[test]
fn enter_plan_replacement_after_recorded_rejection() {
    let scratch = Scratch::new("enter-replace-rejection");
    let store = store(&scratch);
    let mut boot = Boot::default();
    let calls = vec![
        tool_call("p1", ENTER, json!({})),
        tool_call("p2", ENTER, json!({})),
    ];
    let (mut shell, record) = session(
        &mut boot,
        vec![calls, text("Done.")],
        Policy::default(),
        &store,
        NO,
    );
    let steps = shell.conversation.hold_steps();
    shell.enter("Plan it.");
    shell.enter("Next.");
    let resume = at_step(&steps, ToolStep::Question);
    shell.wait(|s| s.conversation.modal());
    shell.key(Key::Esc);
    resume.send(()).unwrap();
    for step in [ToolStep::Recorded, ToolStep::Answered] {
        at_step(&steps, step).send(()).unwrap();
    }
    let resume = at_step(&steps, ToolStep::End);
    drop(steps);
    shell.key(Key::SendNow);
    resume.send(()).unwrap();
    finish_turn(&mut shell);
    let messages = &record.provider.requests()[1].messages;
    assert_eq!(result_of(messages, "p1").unwrap().content, tools::REJECTED);
    assert_eq!(result_of(messages, "p2").unwrap().content, tools::CANCELLED);
    let live = shell.transcript.clone();
    drop(shell);
    let (entries, _) = resumed(&mut boot, &store, NO);
    for transcript in [live, entries] {
        let count = transcript
            .iter()
            .filter(|entry| entry.rows(WIDTH) == [INTERRUPTED_ROW])
            .count();
        assert_eq!(count, 2);
    }
}

#[test]
fn enter_plan_cycle_while_asking() {
    for yes in [true, false] {
        let scratch = Scratch::new("enter-cycle");
        let store = store(&scratch);
        let mut boot = Boot::default();
        let (mut shell, record) = asking(&mut boot, Policy::default(), &store, KEY);
        shell.key(Key::BackTab);
        shell.key(Key::BackTab);
        assert_eq!(shell.conversation.mode(), Mode::Plan);
        assert_eq!(shell.conversation.panel(WIDTH).unwrap(), question_rows(0));
        let revision = tools::judged(&record.judgement).mode_revision;
        if !yes {
            shell.key(Key::Down);
        }
        shell.key(Key::Enter);
        finish_turn(&mut shell);
        assert_eq!(tools::judged(&record.judgement).mode_revision, revision);
        assert_eq!(shell.conversation.mode(), Mode::Plan);
        assert_eq!(record.provider.requests().len(), if yes { 2 } else { 1 });
        drop(shell);
        let saved = journal::reopen(kept(&store.find(KEY).unwrap().location));
        assert_eq!(mode_keys(&saved.records), [Mode::AcceptEdits, Mode::Plan]);
        let result = result_of(&saved.history, "p1").unwrap();
        if yes {
            assert_eq!(result.content, tools::plan::ENTERED);
        } else {
            assert_eq!(result.content, tools::REJECTED);
        }
    }
}

#[test]
fn enter_plan_batch() {
    for (yes, edit) in [(true, false), (false, false), (true, true)] {
        let scratch = Scratch::new("enter-batch");
        let store = store(&scratch);
        let mut boot = Boot::default();
        let path = fixture_path!("ws", "unread.txt");
        let second = if edit {
            edit_call("p2", path, "unread line", "edited line", None)
        } else {
            tool_call("p2", ENTER, json!({}))
        };
        let calls = vec![tool_call("p1", ENTER, json!({})), second];
        let turns = vec![calls, text("Done.")];
        let (mut shell, record) = session(&mut boot, turns, Policy::default(), &store, YES);
        if edit {
            shell.key(Key::BackTab);
            assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
        }
        shell.enter("Plan it.");
        shell.wait(|s| s.conversation.modal());
        assert_eq!(shell.conversation.panel(WIDTH).unwrap(), question_rows(0));
        if !yes {
            shell.key(Key::Down);
        }
        shell.key(Key::Enter);
        if edit {
            shell.wait(|s| s.conversation.modal() || !s.conversation.busy());
            let panel = shell.conversation.panel(WIDTH).unwrap();
            assert!(panel.iter().any(|r| r == " Edit file"));
            assert!(panel.iter().any(|r| r == "   2. No"), "{panel:?}");
            shell.key(Key::Enter);
        }
        finish_turn(&mut shell);
        let mode = if yes { Mode::Plan } else { Mode::Default };
        assert_eq!(shell.conversation.mode(), mode);
        assert_eq!(record.provider.requests().len(), if yes { 2 } else { 1 });
        let rows = |entries: &[Entry]| {
            entries
                .iter()
                .flat_map(|e| e.rows(WIDTH))
                .filter(|r| !r.starts_with('✻'))
                .collect::<Vec<_>>()
        };
        let live = rows(&shell.transcript);
        let entered = live.iter().filter(|r| *r == ENTERED_ROWS[0]).count();
        assert_eq!(entered, usize::from(yes) + usize::from(yes && !edit));
        if edit {
            assert_eq!(record.file(path).as_deref(), Some("edited line\n"));
            assert!(live.iter().any(|r| r == "● Update(unread.txt)"));
        }
        drop(shell);
        let saved = journal::reopen(kept(&store.find(YES).unwrap().location));
        let first = result_of(&saved.history, "p1").unwrap();
        let second = result_of(&saved.history, "p2").unwrap();
        if yes {
            assert_eq!(first.content, tools::plan::ENTERED);
            if !edit {
                assert_eq!(second.content, tools::plan::ENTERED);
            }
        } else {
            assert_eq!(first.content, tools::REJECTED);
            assert_eq!(second.content, tools::CANCELLED);
            assert!(live.iter().any(|r| r == INTERRUPTED_ROW));
            assert!(live.iter().any(|r| r == "● Declined to enter plan mode"));
        }
        let (entries, reopened) = resumed(&mut boot, &store, YES);
        assert_eq!(reopened, mode);
        assert_eq!(rows(&entries), live);
    }
}

#[test]
fn enter_plan_after_mode_change_in_same_reply() {
    for exit in [false, true] {
        let scratch = Scratch::new("enter-after-change");
        let store = store(&scratch);
        let mut boot = Boot::default();
        let path = fixture_path!("ws", "unread.txt");
        let first = if exit {
            tool_call("first", "ExitPlanMode", json!({}))
        } else {
            edit_call("first", path, "unread line", "edited line", None)
        };
        let calls = vec![first, tool_call("p", ENTER, json!({}))];
        let (mut shell, record) = session(
            &mut boot,
            vec![calls, text("Done.")],
            Policy::default(),
            &store,
            YES,
        );
        if exit {
            shell.key(Key::BackTab);
            shell.key(Key::BackTab);
        }
        shell.enter("Plan it.");
        shell.wait(|s| s.conversation.modal());
        shell.key(if exit { Key::Enter } else { Key::Char('2') });
        shell.wait(|s| s.conversation.modal() || !s.conversation.busy());
        let mode = if exit {
            Mode::Default
        } else {
            Mode::AcceptEdits
        };
        assert_eq!(shell.conversation.mode(), mode);
        assert_eq!(shell.conversation.panel(WIDTH).unwrap(), question_rows(0));
        shell.key(Key::Enter);
        finish_turn(&mut shell);
        assert_eq!(shell.conversation.mode(), Mode::Plan);
        let requests = record.provider.requests();
        let last = &requests[1].messages;
        assert!(result_of(last, "first").is_some());
        assert_eq!(result_of(last, "p").unwrap().content, tools::plan::ENTERED);
        if !exit {
            assert_eq!(record.file(path).as_deref(), Some("edited line\n"));
        }
        drop(shell);
        assert_eq!(resumed(&mut boot, &store, YES).1, Mode::Plan);
    }
}

#[test]
fn enter_plan_already_in_plan_mode() {
    let scratch = Scratch::new("enter-already");
    let mut boot = Boot::default();
    let turns = vec![vec![tool_call("p", ENTER, json!({}))], text("Done.")];
    let (mut shell, record) = session(&mut boot, turns, Policy::default(), &store(&scratch), KEY);
    shell.key(Key::BackTab);
    shell.key(Key::BackTab);
    let revision = tools::judged(&record.judgement).mode_revision;
    shell.enter("Plan it.");
    finish_turn(&mut shell);
    assert_eq!(tools::judged(&record.judgement).mode_revision, revision);
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    let requests = record.provider.requests();
    let result = result_of(&requests[1].messages, "p").unwrap();
    assert_eq!(result.content, tools::plan::ENTERED);
    assert!(shell
        .transcript
        .iter()
        .any(|e| e.rows(WIDTH) == ENTERED_ROWS));
}

#[test]
fn enter_plan_disabled() {
    let launch = cli::parse(&["--disallowedTools".into(), ENTER.into()]);
    let Ok(cli::Invocation::Interactive { permissions, .. }) = launch else {
        panic!("interactive launch");
    };
    let settings = permission::SourceSettings {
        deny: vec![Rule::parse(ENTER).unwrap()],
        ..Default::default()
    };
    for policy in [
        Policy::new(&permissions, &[], true),
        Policy::new(
            &permission::Launch::default(),
            &[(permission::Source::User, &settings)],
            true,
        ),
    ] {
        let scratch = Scratch::new("enter-disabled");
        let mut boot = Boot::default();
        let turns = vec![vec![tool_call("p1", ENTER, json!({}))], text("Done.")];
        let (mut shell, record) = session(&mut boot, turns, policy, &store(&scratch), NO);
        shell.enter("Plan it.");
        finish_turn(&mut shell);
        assert_eq!(shell.conversation.mode(), Mode::Default);
        let requests = record.provider.requests();
        let result = result_of(&requests[1].messages, "p1").unwrap();
        assert!(result.content.contains("EnterPlanMode is disabled"));
    }
}

/// A resumed Session shows an interrupted question as interrupted, and a declined one as
/// declined, from where the interruption marker stands.
#[test]
fn enter_plan_interrupted_row() {
    let call = Record::Message(Message::AssistantBlocks(vec![tool_call(
        "p1",
        ENTER,
        json!({}),
    )]));
    let rejected = Content::ToolResult(ToolResult::not_run("p1", tools::REJECTED));
    let marker = Content::Text(tools::INTERRUPTED.into());
    let interrupted = [
        call.clone(),
        Record::Message(Message::UserBlocks(vec![rejected.clone(), marker.clone()])),
    ];
    assert_eq!(
        conversation::preview(&interrupted),
        [Entry::Row("● Interrupted while entering plan mode".into())]
    );
    let declined = [
        call,
        Record::Message(Message::UserBlocks(vec![rejected])),
        Record::Message(Message::UserBlocks(vec![marker])),
    ];
    assert_eq!(
        conversation::preview(&declined)[0],
        Entry::Row("● Declined to enter plan mode".into())
    );
}

/// After a Yes, ExitPlanMode's approval asks and ends as after Shift+Tab into plan mode.
#[test]
fn exit_plan_after_entering_by_tool_or_by_key() {
    let exit = || vec![tool_call("e1", "ExitPlanMode", json!({}))];
    let mut outcomes = Vec::new();
    for by_tool in [true, false] {
        let scratch = Scratch::new("enter-then-exit");
        let store = store(&scratch);
        let mut boot = Boot::default();
        let turns = match by_tool {
            true => vec![
                vec![tool_call("p1", ENTER, json!({}))],
                exit(),
                text("Coding."),
            ],
            false => vec![exit(), text("Coding.")],
        };
        let (mut shell, record) = session(&mut boot, turns, Policy::default(), &store, "s");
        if !by_tool {
            shell.key(Key::BackTab);
            shell.key(Key::BackTab);
        }
        shell.enter("Add a feature.");
        if by_tool {
            shell.wait(|s| s.conversation.modal());
            shell.key(Key::Enter);
        }
        shell.wait(|s| s.conversation.modal() && s.conversation.mode() == Mode::Plan);
        let judged = tools::judged(&record.judgement).clone();
        let dialog = shell.conversation.panel(WIDTH).unwrap();
        assert!(
            dialog.iter().any(|row| row == "   Exit plan mode?"),
            "{dialog:?}"
        );
        shell.key(Key::Enter);
        shell.wait(|s| !s.conversation.busy());
        let requests = record.provider.requests();
        let last = &requests.last().unwrap().messages;
        let exited = last
            .iter()
            .filter(
                |m| matches!(m, Message::System(text) if text.starts_with("## Exited Plan Mode")),
            )
            .count();
        outcomes.push((
            judged.plan_path().is_some(),
            judged.shell_mode(),
            dialog,
            result_of(last, "e1").unwrap().content,
            exited,
            shell.conversation.mode(),
        ));
    }
    assert_eq!(outcomes[0], outcomes[1]);
    assert_eq!(outcomes[0].5, Mode::Default);
}
