//! What the recordings do not reach: the formats of long and large runs and of a narrow screen
//! (chunk-7efwbsvy.js `Jat`, chunk-k1v8mcjf.js `OYt` and `Ff`), the waiting row with sub-agents
//! (chunk-d6s07s7y.js), a script that did not compile and a reopened Session
//! (chunk-cjkrppb5.js), and the question of a run that stopped.

use super::super::super::Input;
use super::super::background::told_row;
use super::*;
use crate::adapters::output::credentials::Memory;
use crate::adapters::output::journal::Projects;
use crate::adapters::output::profile::tests::Scratch;
use crate::application::session::{self, Reopen, Store, ToolRecord};
use crate::application::tools::{Offer, Question};
use crate::domain::permission::Ask;
use serde_json::json;

#[test]
fn times_and_tokens_read_as_the_rows_show_them() {
    let shown = |seconds| elapsed(Duration::from_secs(seconds));
    assert_eq!(shown(0), "0s");
    assert_eq!(shown(59), "59s");
    assert_eq!(shown(125), "2m05s");
    assert_eq!(shown(3_660), "1h01m");
    assert_eq!(shown(90_000), "1d01h");
    assert_eq!(thousands(13), "13");
    assert_eq!(thousands(999), "999");
    assert_eq!(thousands(1_000), "1.0k");
    assert_eq!(thousands(12_345), "12.3k");
    assert_eq!(thousands(1_000_000), "1.0m");
}

#[test]
fn a_narrow_row_leaves_out_the_count_then_narrows_its_bar() {
    let at = |room| progress((1, 2, 13), Duration::from_secs(3), room, false);
    let bar = |filled, width| format!("{}{}", "▰".repeat(filled), "▱".repeat(width - filled));
    assert_eq!(at(100), format!("{}  1/2 · 3s · ↓ 13 tokens", bar(10, 20)));
    assert_eq!(at(40), format!("{}  3s · ↓ 13 tokens", bar(10, 20)));
    assert_eq!(at(33), format!("{}  3s · ↓ 13", bar(10, 20)));
    assert_eq!(at(28), format!("{}  ↓ 13", bar(10, 20)));
    assert_eq!(at(18), format!("{}  ↓ 13", bar(6, 12)));
    assert_eq!(at(14), format!("{}  ↓ 13", bar(4, 8)));
    assert_eq!(at(8), format!("{}  ", bar(4, 8)));
}

/// The shorter forms of the warning are read from the source (chunk-7efwbsvy.js `Jat`): the
/// recordings hold the whole row alone.
#[test]
fn a_narrow_row_shortens_the_size_warning_before_it_drops_the_tokens() {
    let at = |room| progress((1, 2, 13), Duration::from_secs(3), room, true);
    let bar = "▰".repeat(10) + &"▱".repeat(10);
    let whole = "1/2 · 3s · ↓ 13 tokens · ⚠ Large workflow · /workflows to stop";
    assert_eq!(at(100), format!("{bar}  {whole}"));
    let named = "1/2 · 3s · ↓ 13 tokens · ⚠ Large workflow";
    assert_eq!(at(70), format!("{bar}  {named}"));
    assert_eq!(at(45), format!("{bar}  3s · ↓ 13 tokens · ⚠"));
}

#[test]
fn the_waiting_row_counts_sub_agents_and_runs() {
    assert_eq!(waiting_row(0, 0), None);
    let row = |agents, runs| waiting_row(agents, runs).unwrap();
    assert_eq!(row(2, 0), "✻ Waiting for 2 background agents to finish");
    assert_eq!(row(0, 2), "✻ Waiting for 2 dynamic workflows to finish");
    assert_eq!(
        row(1, 1),
        "✻ Waiting for 1 background agent and 1 dynamic workflow to finish"
    );
}

/// What the records of a reopened Session tell of a call that ran.
fn ran() -> Report {
    Report::Ran {
        grant: permission::Grant::Mode,
        shell: None,
        change: None,
    }
}

/// The rows under the call of `entry`.
fn rows_of(entry: Entry) -> Vec<String> {
    let Entry::Workflow { result, .. } = entry else {
        panic!("{entry:?}");
    };
    result
}

#[test]
fn a_script_that_did_not_compile_and_a_reopened_call_say_what_became_of_them() {
    let titles = || ("Workflow(a)".to_owned(), "Workflow(a)".to_owned());
    let uncompiled = "Workflow script has a syntax error and was not launched:\nboom";
    let report = Report::Workflow {
        grant: permission::Grant::Mode,
        record: json!({"status": "async_launched", "taskId": "w1", "error": "boom"}),
    };
    let live = entry(titles(), &report, uncompiled, false);
    assert_eq!(rows_of(live), ["✘ boom"]);

    let reopened = |report, failed, content| rows_of(entry(titles(), &report, content, failed));
    assert_eq!(
        reopened(ran(), false, "launched"),
        ["/workflows to view dynamic workflow runs"]
    );
    assert_eq!(reopened(ran(), true, uncompiled), ["✘ boom"]);
    assert_eq!(
        reopened(Report::Rejected, false, REJECTED),
        ["Dynamic workflow cancelled"]
    );
    let refused = "<tool_use_error>no such</tool_use_error>";
    assert_eq!(
        reopened(Report::Refused, false, refused),
        ["Error: no such"]
    );
}

#[test]
fn the_question_of_a_run_that_stopped_is_withdrawn() {
    let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
    let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
    // Its agent's Write asks while no run of the list is the agent's: the run stopped.
    conversation.panel = Some(Panel::Permission(Box::new(Prompt {
        mcp: None,
        call: ToolUse {
            id: "write".into(),
            name: "Write".into(),
            input: Default::default(),
        },
        search: None,
        question: Question {
            mode_revision: 0,
            ask: Ask::Rule,
            offer: Offer::Nothing,
            change: None,
            workflow: None,
        },
        file: String::new(),
        hunks: Vec::new(),
        focus: 0,
        past: 0,
        drawn: true,
        description_expanded: false,
        amend: [None, None],
        workflow: None,
        reply: std::sync::mpsc::channel().0,
    })));
    conversation.agents.ask_of_workflow("a1", "writer");
    conversation.poll_agents(Instant::now(), &mut Entries::default());
    assert!(conversation.panel.is_none());
}

/// A stored script that is no workflow ran nothing, and its call says so reopened as it did live.
#[test]
fn a_reopened_call_of_an_invalid_file_shows_its_live_row() {
    let content = "Invalid workflow script: no meta";
    let titles = || ("Workflow(a.js)".to_owned(), "Workflow(a.js)".to_owned());
    let report = Report::Workflow {
        grant: permission::Grant::Mode,
        record: json!(format!("Error: {content}")),
    };
    let live = rows_of(entry(titles(), &report, content, true));
    assert_eq!(live, ["Error: Invalid workflow script: no meta"]);
    assert_eq!(rows_of(entry(titles(), &ran(), content, true)), live);
}

/// Another Session taken up in the shell takes the rows of the runs that are over, and not those
/// of the runs that go on: their questions and their ends still come to the shell.
#[test]
fn a_resumed_session_keeps_the_runs_that_go_on() {
    let mut workflows = Workflows::default();
    let watches = [
        Watch::standing("w1", "going", State::Running),
        Watch::standing("w2", "untold", State::Completed),
        Watch::standing("w3", "told", State::Completed),
        Watch::standing("w4", "stopped", State::Stopped),
    ];
    workflows.launched.lock().unwrap().extend(watches);
    workflows.take_up();
    workflows.told("w3");
    workflows.clear();
    let names: Vec<&str> = (workflows.runs.iter())
        .map(|run| run.watch.name.as_str())
        .collect();
    assert_eq!(names, ["going", "untold"]);
}

/// The row of a run's end reads reopened as it did live: the notification's entities as the
/// characters they stand for, a failure's lines joined, and controls as text.
#[test]
fn a_reopened_end_reads_as_it_did_live() {
    let row = |sentence: &str, summary: &str| {
        let file = std::path::Path::new("w1.output");
        let summary = tools::monitor::escape(summary);
        let notice = bash::notice(sentence, "w1", "call", file, "failed", &summary, &[]);
        told_row(&bash::notification(&notice))
    };
    let failed = "Dynamic workflow \"a &lt; b\" failed: Error: \u{1b}[2J\n    at <anonymous>";
    let shown = |row: &str| Some(Entry::Wrapped(row.to_owned()));
    assert_eq!(
        row(tools::workflow::NOTICE, failed),
        shown("● Dynamic workflow \"a &lt; b\" failed: Error: \\u{1b}[2J at <anonymous>")
    );
    assert_eq!(
        row(bash::NOTICE, "Background command \"x & <y>\" failed"),
        shown("● Background command \"x & <y>\" failed")
    );
    assert_eq!(told_row("typed"), None);
}

/// The row of a run's end is one row, live and reopened, whatever its name holds: a character
/// that draws nothing shows its code in both, and an emoji sequence is whole in both.
#[test]
fn an_end_row_shows_the_same_live_and_reopened() {
    let row = |name: &str| format!("Dynamic workflow \"{name}\" completed");
    let summary = row("\u{26a0}\u{fe0f} a\u{3164}b");
    let file = std::path::Path::new("w1.output");
    let notice = bash::notice(
        tools::workflow::NOTICE,
        "w1",
        "call",
        file,
        "completed",
        &tools::monitor::escape(&summary),
        &["<usage><duration_ms>65000</duration_ms></usage>".to_owned()],
    );
    let coded = format!("\u{26a0}\u{fe0f} a{}b", r"\u{3164}");
    let shown = format!("● {}", row(&coded));
    assert_eq!(end_row(&summary), shown);
    // workflow-browser-120x40.json, wb-r-continue: the reopened row keeps the run's time.
    let shown = format!("{shown} · 1m 5s");
    let told = told_row(&bash::notification(&notice));
    assert_eq!(told, Some(Entry::Wrapped(shown)));
}

/// A run that did not finish before the process that ran it ended is shown as the shell reopens
/// its Session, and the Model learns of it with the next prompt: only that prompt writes the
/// notice, whose row the Session then shows once (ticket 99 AC3). A fork shows none of its
/// parent's runs. The recorded reopening is print mode's (workflow-resume-print.json, ceiling);
/// the row in the shell is recorded for a command (exit-leave-running-120x40.json).
#[test]
fn a_reopened_shell_shows_a_run_that_did_not_finish_until_the_model_is_told() {
    let scratch = Scratch::new("unfinished-run");
    let store = Projects {
        data: scratch.0.clone(),
        workspace: "D:\\w".into(),
        entrypoint: Entrypoint::Shell,
        recipient: None,
    };
    let id = "0f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b";
    let model = ModelRef {
        provider: "anthropic".into(),
        id: "m".into(),
    };
    let mut recorder = Recorder::new(store.create(id));
    recorder.prompt("Run it.", &model).unwrap();
    let call = ToolUse {
        id: "toolu_1".into(),
        name: "Workflow".into(),
        input: serde_json::Map::new(),
    };
    let asked = Message::AssistantBlocks(vec![Content::ToolUse(call)]);
    recorder.message(&asked).unwrap();
    let result = ToolResult::ran("toolu_1", "launched", Some(false));
    let used = json!({
        "status": "async_launched", "taskId": "w1", "taskType": "local_workflow",
        "workflowName": "held", "runId": "wf_1", "summary": "Held run",
        "transcriptDir": format!("D:\\p\\{id}\\subagents\\workflows\\wf_1").replace('\\',std::path::MAIN_SEPARATOR_STR),
    });
    let launched = Message::UserBlocks(vec![Content::ToolResult(result)]);
    recorder.tool(&launched, ToolRecord::Used(used)).unwrap();
    recorder
        .message(&Message::Assistant("Launched.".into()))
        .unwrap();
    drop(recorder);

    let summary = "Background workflow \"held\" (run wf_1) didn't finish before the previous \
                   session ended";
    let open = |reopen: Reopen| {
        let opened = session::open(Some(&store), &reopen, Entrypoint::Shell, true, || {
            "1f6e1b52-6d3a-4c1e-9b7a-2d4c8e6f1a3b".into()
        });
        let opened = opened.unwrap_or_else(|_| panic!("no Session"));
        let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
        let mut view = Conversation::new(chat, None, Box::new(|_| Ok(())));
        let rows = view.open_journal(opened.recorder, &opened.reopened);
        let shown = Entry::Wrapped(format!("● {summary}"));
        let shown = rows.iter().filter(|row| **row == shown).count();
        let told = view.chat.history().iter().filter(|message| {
            matches!(message, Message::UserBlocks(blocks) if blocks.iter().any(|block| {
                matches!(block, Content::Text(text) if bash::summary_of(text) == Some(summary))
            }))
        });
        let told = told.count();
        (view, shown, told)
    };
    for _ in 0..2 {
        let (_, shown, told) = open(Reopen::Resume(id.into()));
        assert_eq!((shown, told), (1, 1), "nothing was sent yet");
    }
    let fork = Reopen::Fork {
        source: Box::new(Reopen::Resume(id.into())),
        id: None,
    };
    let (_, shown, told) = open(fork);
    assert_eq!((shown, told), (0, 0));
    let (view, ..) = open(Reopen::Resume(id.into()));
    let journal = view.journal.clone().unwrap();
    (journal.lock().unwrap().prompt("Go on.", &model)).unwrap();
    drop((view, journal));
    let (_, shown, told) = open(Reopen::Resume(id.into()));
    assert_eq!((shown, told), (1, 1), "told once");
}

/// Ends that one Turn told together are a prompt of several blocks: a reopened Session shows
/// each as its row, not as text the user typed.
#[test]
fn ends_told_together_are_each_a_row_in_a_reopened_session() {
    let told = |sentence: &str, summary: &str| {
        let file = std::path::Path::new("t.output");
        let notice = bash::notice(sentence, "t", "call", file, "completed", summary, &[]);
        Content::Text(bash::notification(&notice))
    };
    let prompt = Record::Prompt {
        message: Message::UserBlocks(vec![
            told(tools::workflow::NOTICE, "Dynamic workflow one completed"),
            told(bash::NOTICE, "Background command two completed"),
            Content::Text("typed".into()),
        ]),
        model: "anthropic::example".into(),
    };
    assert_eq!(
        preview(&[prompt]),
        [
            Entry::Wrapped("● Dynamic workflow one completed".into()),
            Entry::Wrapped("● Background command two completed".into()),
            Entry::Submitted {
                line: "typed".into(),
                result: Vec::new()
            },
        ]
    );
}

/// Nobody typed the prompt that has the Model resume a paused run: a reopened Session shows no row
/// of it, as the shell showed none, only those of the command (workflow-panel-actions-120x40.json,
/// wa-view-pause, resume).
#[test]
fn the_prompt_that_resumes_a_run_has_no_row_in_a_reopened_session() {
    let watch = Watch::standing("w1", "flow", State::Running);
    watch.pause_by_person().unwrap();
    let asked = |text: String| Record::Prompt {
        message: Message::User(text),
        model: "anthropic::example".into(),
    };
    let resume = watch.resume_by_person().unwrap();
    assert_eq!(preview(&[asked(resume.prompt)]), []);
    assert_eq!(preview(&[asked(resume.call)]).len(), 1);
}

/// fixtures/background/workflow-shell-120x40.json, t-inline and t-two: Down selects the first
/// run's row and then the next, the mode row says Enter views it, Up goes back and Escape leaves
/// the rows; Enter opens the selected run's view in /workflows, from which Escape goes back to
/// the list of two (the owner's smoke test of 2026-12-23 found Down doing nothing).
#[test]
fn down_selects_a_runs_row_and_enter_opens_its_view() {
    let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
    let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
    let launched = conversation.workflows.launched.clone();
    for (task, name) in [("w1", "first-run"), ("w2", "b")] {
        let watch = Watch::standing(task, name, State::Running);
        launched.lock().unwrap().push(watch);
    }
    conversation.workflows.take_up();
    let now = Instant::now();
    let press = |conversation: &mut Conversation, key: Key| {
        conversation.background_input(&Input::Key(key), true, now)
    };
    let footer = |conversation: &Conversation| {
        let footer = conversation.shell_footer(Mode::Default, true, 120, false);
        footer.lines().map(str::to_owned).collect::<Vec<_>>()
    };
    let pointed = |rows: &[String]| {
        let pointer = format!("{} ", glyphs().pointer);
        (rows.iter().filter(|row| row.starts_with(&pointer)))
            .map(|row| row.split_whitespace().nth(2).unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    assert!(press(&mut conversation, Key::Down));
    let rows = footer(&conversation);
    assert_eq!(rows[0], "  enter to view · x to stop");
    assert_eq!(pointed(&rows), ["first-run"]);
    assert!(press(&mut conversation, Key::Down));
    assert!(
        press(&mut conversation, Key::Down),
        "the last row stays selected"
    );
    assert_eq!(pointed(&footer(&conversation)), ["b"]);
    assert!(press(&mut conversation, Key::Up));
    assert!(press(&mut conversation, Key::Up));
    let rows = footer(&conversation);
    assert!(pointed(&rows).is_empty(), "{rows:?}");
    assert_ne!(rows[0], "  enter to view · x to stop");
    assert!(
        !press(&mut conversation, Key::Up),
        "Up with no row selected is the composer's"
    );
    assert!(press(&mut conversation, Key::Down));
    assert!(press(&mut conversation, Key::Esc));
    assert!(pointed(&footer(&conversation)).is_empty());
    assert!(press(&mut conversation, Key::Down));
    assert!(press(&mut conversation, Key::Down));
    assert!(press(&mut conversation, Key::Enter));
    assert!(pointed(&footer(&conversation)).is_empty());
    let Some(Panel::Workflows(panel)) = &conversation.panel else {
        panic!("Enter opened no /workflows panel");
    };
    assert!(panel.goes_back(&conversation.workflows.seen()));
}

/// A key the rows do not take leaves them to the composer, and a draft keeps Down for the prompt
/// history.
#[test]
fn another_key_or_a_draft_leaves_the_runs_rows_alone() {
    let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
    let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
    let watch = Watch::standing("w1", "first-run", State::Running);
    conversation.workflows.launched.lock().unwrap().push(watch);
    conversation.workflows.take_up();
    let now = Instant::now();
    assert!(!conversation.background_input(&Input::Key(Key::Down), false, now));
    assert_eq!(conversation.workflows.selected(), None);
    assert!(conversation.background_input(&Input::Key(Key::Down), true, now));
    assert!(!conversation.background_input(&Input::Key(Key::Char('a')), true, now));
    assert_eq!(conversation.workflows.selected(), None);
    // x with no row selected is typed, and stops nothing.
    assert!(!conversation.background_input(&Input::Key(Key::Char('x')), true, now));
    assert_eq!(conversation.workflows.pending(), 1);
}

/// x on a run's row, as `footer:close` calls `OCe` (chunk-7efwbsvy.js): a running run is stopped
/// and keeps its row, which is selected still. An ended run's task is dismissed, so its row is
/// cleared and its call points at /workflows, though an end not told yet still comes; the row that
/// takes its place is selected, the one before for the last one (the effect that keeps
/// `workflowFooterIndex` inside the list).
#[test]
fn x_stops_a_running_run_and_clears_an_ended_runs_row() {
    let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
    let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
    for (task, name, state) in [
        ("w1", "done-run", State::Completed),
        ("w2", "failed-run", State::Failed),
        ("w3", "going-run", State::Running),
    ] {
        let watch = Watch::standing(task, name, state);
        conversation.workflows.launched.lock().unwrap().push(watch);
    }
    conversation.workflows.take_up();
    let now = Instant::now();
    let going = conversation.workflows.runs[2].watch.clone();
    let press = |conversation: &mut Conversation, key: Key| {
        conversation.background_input(&Input::Key(key), true, now)
    };
    // The mode row, and the names of the runs' rows, `>` on the selected one.
    let shown = |conversation: &Conversation| {
        let footer = conversation.shell_footer(Mode::Default, true, 120, false);
        let pointer = format!("{} ", glyphs().pointer);
        let circle = format!(" {} ", glyphs().circle);
        let runs: Vec<String> = (footer.lines())
            .filter_map(|row| {
                let (before, after) = row.split_once(&circle)?;
                let pointed = if before == pointer.trim_end() {
                    ">"
                } else {
                    ""
                };
                Some(format!("{pointed}{}", after.split_whitespace().next()?))
            })
            .collect();
        (footer.lines().next().unwrap_or_default().to_owned(), runs)
    };
    let runs = |names: &[&str]| {
        names
            .iter()
            .map(|&name| name.to_owned())
            .collect::<Vec<_>>()
    };
    let clear = "  enter to view · x to clear";
    let stop = "  enter to view · x to stop";
    let mut transcript = Entries::from(vec![Entry::Workflow {
        title: "Workflow(a)".into(),
        detail: "Workflow(a)".into(),
        task: Some("w2".into()),
        result: Vec::new(),
    }]);

    // The second of three: the next one takes its place.
    assert!(press(&mut conversation, Key::Down));
    assert!(press(&mut conversation, Key::Down));
    assert_eq!(shown(&conversation).0, clear);
    assert!(press(&mut conversation, Key::Char('x')), "x is the row's");
    let left = runs(&["done-run", ">going-run"]);
    assert_eq!(shown(&conversation), (stop.to_owned(), left.clone()));
    conversation.workflows.refresh(now, &mut transcript);
    let revisions = transcript.revisions().to_vec();
    conversation.workflows.refresh(now, &mut transcript);
    assert_eq!(transcript.revisions(), revisions, "nothing changed");
    assert_eq!(
        rows_of(transcript.remove(0)),
        ["/workflows to view dynamic workflow runs"]
    );
    assert_eq!(conversation.workflows.pending(), 3, "each end still comes");

    // A running run is stopped, keeps its row and is selected still.
    assert!(press(&mut conversation, Key::Char('x')));
    assert_eq!(shown(&conversation), (clear.to_owned(), left.clone()));
    assert_eq!(conversation.workflows.pending(), 2, "a stop is not told");

    // While its agents still end, x signals them again and the row stays.
    assert!(press(&mut conversation, Key::Char('x')));
    assert_eq!(shown(&conversation), (clear.to_owned(), left));
    going.exit();

    // The last one: the one before it is selected.
    assert!(press(&mut conversation, Key::Char('x')));
    assert_eq!(
        shown(&conversation),
        (clear.to_owned(), runs(&[">done-run"]))
    );
    // The only one: nothing is selected, and x is the composer's again.
    assert!(press(&mut conversation, Key::Char('x')));
    let (mode, rows) = shown(&conversation);
    assert!(
        mode != clear && mode != stop && rows.is_empty(),
        "{mode:?} {rows:?}"
    );
    assert!(!press(&mut conversation, Key::Char('x')));
}

/// 30 s after a run ended its row leaves, and the row that takes its place is selected, the one
/// before for the last (chunk-7efwbsvy.js, the effect that keeps `workflowFooterIndex` inside the
/// list); a stopped run's row stays while its agents still end (chunk-s8tbmrxs.js `B`, `tU`).
#[test]
fn the_row_after_one_that_left_is_selected() {
    let mut runs = Workflows::default();
    let names = ["w1", "w2", "w3"];
    let watches = names.map(|name| Watch::standing(name, name, State::Running));
    let listed = watches.iter().cloned();
    runs.launched.lock().unwrap().extend(listed);
    runs.take_up();
    let row = |runs: &Workflows| runs.focused().zip(runs.focus.clone());
    let selected = |at: usize, task: &str| Some((at, task.to_owned()));
    assert!(runs.select_next() && runs.select_next());
    assert_eq!(row(&runs), selected(1, "w2"));

    assert!(runs.close_selected().is_some());
    let later = Instant::now() + KEPT;
    runs.refresh(later, &mut Entries::default());
    assert_eq!(row(&runs), selected(1, "w2"), "its agents still end");
    assert!(runs.deadline(later).is_some_and(|at| at > later));
    watches[1].exit();
    runs.refresh(later, &mut Entries::default());
    assert_eq!(row(&runs), selected(1, "w3"));

    assert!(runs.close_selected().is_some());
    watches[2].exit();
    let later = Instant::now() + KEPT;
    runs.refresh(later, &mut Entries::default());
    assert_eq!(row(&runs), selected(0, "w1"));

    assert!(runs.close_selected().is_some());
    watches[0].exit();
    let later = Instant::now() + KEPT;
    runs.refresh(later, &mut Entries::default());
    assert_eq!(row(&runs), None);
    assert_eq!(runs.deadline(later), None);
}

/// wa-view-pause and wa-resume-turn (workflow-panel-actions-120x40.json): a run paused in
/// /workflows has no row under the composer and nothing waits for it, while the panel lists it;
/// the run that resumes it takes its place.
#[test]
fn a_paused_run_has_no_row_until_it_is_resumed() {
    let mut runs = Workflows::default();
    let launch = |runs: &mut Workflows, name: &str| {
        let watch = Watch::standing(name, name, State::Running);
        runs.launched.lock().unwrap().push(watch);
        runs.take_up();
    };
    launch(&mut runs, "w1");
    launch(&mut runs, "w2");
    assert!(runs.select_next());
    let paused = runs.pause("w1").expect("a running run");
    assert_eq!(paused.row, "Task \"w1\" was paused by the user");
    assert!(runs.pause("w1").is_none() && runs.stop("w1").is_none());
    let resume = |runs: &Workflows, id: &str| runs.resume(id).map(|resume| resume.call);
    let call = "Workflow({scriptPath: 'w1.js', resumeFromRunId: 'w1'})";
    assert_eq!(resume(&runs, "w1").as_deref(), Some(call));
    assert_eq!(resume(&runs, "w2"), None);
    let listed = |runs: &Workflows| -> Vec<String> {
        let listed = runs.listed().map(|run| run.watch.task.clone());
        listed.collect()
    };
    assert_eq!(listed(&runs), ["w2"]);
    assert_eq!(runs.selected().as_deref(), Some("w2"));
    assert_eq!((runs.running().count(), runs.pending()), (1, 1));
    let states: Vec<State> = runs.seen().iter().map(|run| run.state).collect();
    assert_eq!(states, [State::Running, State::Paused]);

    launch(&mut runs, "w1");
    assert_eq!(listed(&runs), ["w2", "w1"]);
    assert_eq!(runs.runs.len(), 2, "the paused run is not kept beside it");
    assert!(runs.stop("w1").is_some());
    assert_eq!(listed(&runs), ["w2", "w1"], "a stopped run keeps its row");
}
