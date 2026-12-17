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
        Vec::new(),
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
    for key in [Key::Tab, Key::Char('1'), Key::Char('2'), Key::BackTab] {
        shell.key(key);
        assert_eq!(shell.conversation.panel(WIDTH).unwrap(), question_rows(0));
    }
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
