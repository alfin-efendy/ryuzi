//! EnterPlanMode in the shell: its question, its rows, and what a resumed Session keeps.
use super::*;
use crate::adapters::output::journal::Projects;
use crate::application::session::Store;
use crate::application::tools;
use serde_json::json;

const ENTER: &str = "EnterPlanMode";

// A resume by identifier needs a UUID.
const YES: &str = "11111111-1111-4111-8111-111111111111";
const KEY: &str = "22222222-2222-4222-8222-222222222222";
const NO: &str = "33333333-3333-4333-8333-333333333333";
const ESC: &str = "44444444-4444-4444-8444-444444444444";

/// A store of Sessions for the workspace D:\p\ws in `scratch`.
fn store(scratch: &Scratch) -> Projects {
    Projects {
        workspace: PathBuf::from(r"D:\p\ws"),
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
fn resumed(boot: &mut Boot, store: &Projects, id: &str) -> (Vec<Entry>, Mode) {
    let saved = store.find(id).unwrap();
    let (journal, reopened) = store.open(&saved).unwrap();
    let mode = resumed_mode(
        Mode::Default,
        reopened.saved_mode,
        &permission::Launch::default(),
        ModeOpening::Launch(Opener::Shell, &cli::Reopen::Resume(id.into())),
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
    messages.iter().find_map(|message| match message {
        Message::UserBlocks(blocks) => blocks.iter().find_map(|block| match block {
            Content::ToolResult(result) if result.tool_use_id == id => Some(result.clone()),
            _ => None,
        }),
        _ => None,
    })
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
        if key == Key::BackTab {
            modes.push(Mode::Default);
            assert_eq!(requests.len(), 2);
            assert!(!requests[1].messages.iter().any(tools::plan::is_exit));
            assert!(!requests[1].messages.iter().any(tools::plan::is_reminder));
        } else {
            assert_eq!(requests.len(), if queued { 2 } else { 1 }, "{key:?}");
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
        let path = r"D:\p\ws\unread.txt";
        let second = if edit {
            edit_call("p2", path, "unread line", "edited line", None)
        } else {
            tool_call("p2", ENTER, json!({}))
        };
        let calls = vec![tool_call("p1", ENTER, json!({})), second];
        let turns = vec![calls, text("Done.")];
        let (mut shell, record) = session(&mut boot, turns, Policy::default(), &store, YES);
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
            assert!(live.iter().any(|r| r == "● Declined to enter plan mode"));
        }
        let (entries, reopened) = resumed(&mut boot, &store, YES);
        assert_eq!(reopened, mode);
        assert_eq!(rows(&entries), live);
    }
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
