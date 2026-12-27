//! An open agent of a run in every state it can stand in (ADR 0098), from what a run keeps: no
//! recording shows the reference's own view of an agent.

use super::*;
use crate::adapters::output::credentials::Memory;
use crate::adapters::output::profile::tests::Scratch;
use crate::adapters::output::workflow::records::Disk;
use crate::application::tools::workflow::records::Records;
use crate::domain::action::{Content, ToolResult, ToolUse};
use serde_json::json;

const MODEL: &str = "claude-opus-5-5";

/// An agent that ran, by the ID `a1`.
fn agent(standing: Standing) -> SeenAgent {
    SeenAgent {
        label: "reader".into(),
        phase: None,
        standing,
        model: Some(MODEL.into()),
        effort: Some("high".into()),
        isolated: false,
        tokens: Some(1_234),
        time: Some(Duration::from_secs(65)),
        idle: Duration::ZERO,
        id: Some("a1".into()),
        kind: None,
        task: Some("Read the…".into()),
        result: None,
        error: None,
        cached: false,
    }
}

fn text(text: &str) -> Content {
    Content::Text(text.into())
}

fn used(id: &str, tool: &str, input: serde_json::Value) -> Content {
    Content::ToolUse(ToolUse {
        id: id.into(),
        name: tool.into(),
        input: input.as_object().unwrap().clone(),
    })
}

fn call(id: &str, command: &str) -> Content {
    used(id, "Bash", json!({ "command": command }))
}

fn result(id: &str, output: &str) -> Message {
    let result = ToolResult::ran(id, output, None);
    Message::UserBlocks(vec![Content::ToolResult(result)])
}

/// The panel of one run whose records are in a folder of the test's own.
struct Opening {
    scratch: Scratch,
    conversation: Conversation,
    /// What writes the agent's conversation, once it was given its task.
    journal: Option<Recorder>,
}

impl Opening {
    /// The view of `agent`, opened by the keys.
    fn of(name: &str, agent: SeenAgent) -> Opening {
        let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
        let mut opening = Opening {
            scratch: Scratch::new(name),
            conversation: Conversation::new(chat, None, Box::new(|_| Ok(()))),
            journal: None,
        };
        opening.conversation.show_workflows();
        opening.stands(agent);
        for _ in 0..2 {
            opening.conversation.workflows_key(Key::Enter);
        }
        opening
    }

    fn folder(&self) -> std::path::PathBuf {
        records::folder(&self.scratch.0, "wf_1")
    }

    /// The run's one agent stands as `agent` says from now on.
    fn stands(&mut self, agent: SeenAgent) {
        let run = Seen {
            id: "wf_1".into(),
            name: "one".into(),
            description: "One agent".into(),
            state: State::Running,
            took: Duration::from_secs(70),
            total: 1,
            tokens: 0,
            folder: Some(self.folder()),
            phases: Vec::new(),
            agents: vec![agent],
        };
        self.panel().recorded = vec![run];
        self.conversation.follow_workflows();
    }

    fn panel(&mut self) -> &mut Browser {
        match &mut self.conversation.panel {
            Some(Panel::Workflows(panel)) => panel,
            _ => panic!("no panel"),
        }
    }

    /// Records the task the agent is given, and then what it says and does.
    fn asked(&mut self, task: &str) {
        let file = records::conversation(&self.folder(), "a1");
        let mut journal = Recorder::new(Disk.conversation(file, &self.scratch.0));
        let model = ModelRef {
            provider: "anthropic".into(),
            id: MODEL.into(),
        };
        let task = Message::User(agents::framed(task));
        journal.prompt_message(&[], &task, &model, None).unwrap();
        self.journal = Some(journal);
        self.conversation.follow_workflows();
    }

    fn said(&mut self, message: Message) {
        self.journal.as_mut().unwrap().message(&message).unwrap();
        self.conversation.follow_workflows();
    }

    fn replied(&mut self, blocks: Vec<Content>) {
        self.said(Message::AssistantBlocks(blocks));
    }

    fn key(&mut self, key: Key) {
        self.conversation.workflows_key(key);
    }

    fn at(&self, width: usize, height: usize) -> Vec<String> {
        self.conversation.panel_at(width, height).unwrap()
    }

    /// Every row of the conversation as the open view has laid it out for 120 columns.
    fn laid(&mut self) -> Vec<String> {
        let opened = self.panel().opened.as_ref().unwrap();
        opened.laid(120, false).clone()
    }

    /// The rows between the details and the hint, without the blank ones at their end.
    fn shown(&self) -> Vec<String> {
        let mut rows = self.at(120, 40);
        rows.pop();
        while rows.last().is_some_and(String::is_empty) {
            rows.pop();
        }
        rows.split_off(4)
    }
}

/// The task as the script gave it and each reply and call, as they are recorded: a call with no
/// result yet runs, and is counted once its result came. The agent's end shows in its state, and
/// why it failed after what it did.
#[test]
fn a_running_agent_is_followed_from_its_task_to_its_end() {
    let mut view = Opening::of("run-agent-followed", agent(Standing::Running));
    view.asked("Read the notes.\n\nAll of them.");
    let rows = view.at(120, 40);
    assert_eq!(rows.len(), 37);
    assert_eq!(rows[1], "  reader");
    assert_eq!(
        rows[2],
        "  running · workflow-subagent · Opus 5.5 · high effort · 1m05s · 1.2k tokens"
    );
    assert_eq!(view.shown(), ["❯ Read the notes.", "", "All of them."]);
    assert_eq!(rows[36], "  ctrl+o to expand · Esc to go back");

    view.replied(vec![text("I look."), call("t1", "make all")]);
    let rows = view.shown();
    assert_eq!(rows[4], "● I look.");
    assert!(rows[6].ends_with("Running 1 shell command…"), "{rows:#?}");
    assert_eq!(rows[7], "  ⎿  $ make all");
    view.said(result("t1", "a.txt"));
    view.replied(vec![text("All **read**.")]);
    let rows = view.shown();
    assert_eq!(rows[6..], ["  Ran 1 shell command", "", "● All read."]);

    view.stands(SeenAgent {
        error: Some("API Error: 500 down".into()),
        ..agent(Standing::Failed)
    });
    assert!(view.at(120, 40)[2].starts_with("  failed · workflow-subagent · "));
    assert_eq!(view.shown()[9..], ["", "● API Error: 500 down"]);
}

/// A call its agent did not get back to when it ended does not run any more.
#[test]
fn a_call_without_a_result_does_not_run_once_the_agent_ended() {
    let mut view = Opening::of("run-agent-cut", agent(Standing::Running));
    view.asked("Wait.");
    view.replied(vec![call("t1", "sleep 9")]);
    assert!(view.shown()[2].contains("Running 1 shell command"));
    view.stands(agent(Standing::Stopped));
    assert!(view.at(120, 40)[2].starts_with("  stopped · "));
    let rows = view.shown();
    assert!(!rows.iter().any(|row| row.contains("Running")), "{rows:#?}");
    assert!(
        rows.iter().any(|row| row.contains("No result recorded")),
        "{rows:#?}"
    );
}

/// An agent without a conversation opens too, and says why there is none, with what the run tells
/// of it: one that waits, one that never started and one whose Session kept none.
#[test]
fn an_agent_without_a_conversation_says_so() {
    let bare = |standing| SeenAgent {
        model: None,
        effort: None,
        tokens: None,
        time: None,
        id: None,
        ..agent(standing)
    };
    let view = Opening::of("run-agent-queued", bare(Standing::Queued));
    let rows = view.at(120, 40);
    // Its effort is not known before it starts, so none is told.
    assert!(rows[2].starts_with("  queued · workflow-subagent · "));
    assert!(!rows[2].contains("effort"), "{}", rows[2]);
    let waits = "It has not started yet, so there is no conversation.";
    assert_eq!(view.shown(), ["❯ Read the…", "", waits]);
    assert_eq!(rows[36], "  Esc to go back");

    let refused = SeenAgent {
        error: Some("the schema is no schema".into()),
        ..bare(Standing::Failed)
    };
    let view = Opening::of("run-agent-refused", refused);
    let never = "It never started, so there is no conversation.";
    let why = "● the schema is no schema";
    assert_eq!(view.shown(), ["❯ Read the…", "", never, "", why]);

    let unsaved = SeenAgent {
        result: Some("ALPHA".into()),
        ..agent(Standing::Done)
    };
    let view = Opening::of("run-agent-unsaved", unsaved);
    let none = "No conversation of this agent was kept.";
    assert_eq!(view.shown(), ["❯ Read the…", "", none, "", "● ALPHA"]);
}

/// A call given a result an earlier run saved shows the conversation of the agent that gave it,
/// with the type and the effort that agent's metadata names; the run's own row tells neither.
#[test]
fn a_cached_agent_opens_the_conversation_its_result_came_from() {
    let cached = SeenAgent {
        effort: None,
        tokens: None,
        time: None,
        cached: true,
        ..agent(Standing::Done)
    };
    let mut view = Opening::of("run-agent-cached", cached.clone());
    assert_eq!(view.at(120, 40)[2], "  done · cached · Opus 5.5");
    view.asked("Read the notes.");
    let meta = records::metadata(&view.folder(), "a1");
    let told = json!({"agentType": "Explore", "effort": "low"});
    std::fs::write(meta, told.to_string()).unwrap();
    view.replied(vec![text("Read.")]);
    assert_eq!(
        view.at(120, 40)[2],
        "  done · cached · Explore · Opus 5.5 · low effort"
    );
    assert_eq!(view.shown(), ["❯ Read the notes.", "", "● Read."]);
}

/// The view opens at the end and follows it; once scrolled up it keeps its rows while the
/// conversation grows, until the person is back at the end.
#[test]
fn a_scrolled_view_keeps_its_rows_while_the_conversation_grows() {
    let mut view = Opening::of("run-agent-scrolled", agent(Standing::Running));
    view.asked("Count.");
    let reply = |view: &mut Opening, from: usize, to: usize| {
        let lines: Vec<String> = (from..=to).map(|n| format!("- L{n}")).collect();
        view.replied(vec![text(&lines.join("\n"))]);
    };
    reply(&mut view, 1, 60);
    let ends = |view: &Opening| {
        let rows = view.shown();
        let last = rows.len() - 2;
        (rows[0].trim().to_owned(), rows[last].trim().to_owned())
    };
    let hint = |view: &Opening| view.at(120, 40).pop().unwrap();
    assert_eq!(
        hint(&view),
        "  ↑/↓ to scroll · PgUp/PgDn · Home/End · ctrl+o to expand · Esc to go back"
    );
    assert_eq!(ends(&view), ("- L30".into(), "- L60".into()));
    assert!(view.at(120, 40)[35].ends_with(" ↑ 32–62 of 62   "));
    reply(&mut view, 61, 70);
    assert_eq!(ends(&view).1, "- L70", "it follows the end");
    view.key(Key::PageUp);
    let held = view.shown();
    reply(&mut view, 71, 80);
    assert_eq!(
        view.shown()[..31],
        held[..31],
        "scrolled up it holds its rows"
    );
    view.key(Key::Home);
    assert_eq!(view.shown()[0], "❯ Count.");
    view.key(Key::End);
    reply(&mut view, 81, 90);
    assert_eq!(ends(&view).1, "- L90");
}

/// Ctrl+O shows a call with its result in full, and back.
#[test]
fn ctrl_o_expands_the_calls_of_the_conversation() {
    let mut view = Opening::of("run-agent-expanded", agent(Standing::Done));
    view.asked("List.");
    view.replied(vec![call("t1", "make all")]);
    view.said(result("t1", "a.txt\nb.txt"));
    let folded = view.shown();
    assert_eq!(folded[2..], ["  Ran 1 shell command"]);
    view.key(Key::CtrlO);
    let rows = view.shown();
    assert_eq!(rows[2], "● Bash(make all)");
    assert!(
        rows[3].contains("a.txt") && rows[4].contains("b.txt"),
        "{rows:#?}"
    );
    assert_eq!(
        view.at(120, 40)[36],
        "  ctrl+o to collapse · Esc to go back"
    );
    view.key(Key::CtrlO);
    assert_eq!(view.shown(), folded);
}

/// A Write or an Edit that ran tells its file and what it changed, as a directly started
/// sub-agent's does: what its own input says, since the run keeps no copy of the file. So the lines
/// of an Edit have no numbers.
#[test]
fn a_write_and_an_edit_tell_their_file_and_what_they_changed() {
    let mut view = Opening::of("run-agent-changes", agent(Standing::Done));
    view.asked("Write.");
    let content: String = (1..=12).map(|n| format!("L{n}\n")).collect();
    let edit = |old: &str, new: &str| json!({"file_path": "note.txt", "old_string": old, "new_string": new});
    let mut everywhere = edit("L2", "TWO");
    everywhere["replace_all"] = true.into();
    for (id, tool, input) in [
        (
            "w",
            "Write",
            json!({"file_path": "note.txt", "content": content}),
        ),
        ("e", "Edit", edit("L1\nL2", "L1\nTWO\nTHREE")),
        ("a", "Edit", everywhere),
        ("n", "Edit", edit("", "NEW\n")),
    ] {
        view.replied(vec![used(id, tool, input)]);
        view.said(result(id, "It worked."));
    }
    let edited = [
        "",
        "● Update(note.txt)",
        "  ⎿ \u{a0}Added 2 lines, removed 1 line",
        "      L1",
        "     -L2",
        "     +TWO",
        "     +THREE",
        "",
        "● Update(note.txt)",
        "  ⎿ \u{a0}Added 1 line, removed 1 line at every match",
        "     -L2",
        "     +TWO",
        "",
        "● Update(note.txt)",
        "  ⎿ \u{a0}Wrote 1 line to note.txt",
        "      1 NEW",
    ];
    let folded = view.laid();
    assert_eq!(folded[2], "● Write(note.txt)");
    assert_eq!(folded[3], "  ⎿ \u{a0}Wrote 12 lines to note.txt");
    assert_eq!(folded[13], "      10 L10");
    assert_eq!(folded[14], "     … +2 lines");
    assert_eq!(folded[15..], edited);
    view.key(Key::CtrlO);
    let expanded = view.laid();
    assert_eq!(expanded[2..4], folded[2..4]);
    assert_eq!(expanded[15], "      12 L12");
    assert_eq!(expanded[16..], edited);
}

/// A change that failed as it ran shows its file and the error, and one of a notebook its cell and
/// what its result says of it.
#[test]
fn a_change_its_input_does_not_tell_shows_its_result() {
    let mut view = Opening::of("run-agent-results", agent(Standing::Done));
    view.asked("Write.");
    let write = json!({"file_path": "note.txt", "content": "ONE"});
    view.replied(vec![used("w", "Write", write)]);
    let failed = ToolResult::ran("w", "The disk is full.", Some(true));
    view.said(Message::UserBlocks(vec![Content::ToolResult(failed)]));
    let cell = json!({"notebook_path": "nb.ipynb", "cell_id": "c1", "new_source": "print(1)"});
    view.replied(vec![used("n", "NotebookEdit", cell)]);
    view.said(result("n", "Updated cell c1 with print(1)"));
    assert_eq!(
        view.shown()[2..],
        [
            "● Write(note.txt)",
            "  ⎿ \u{a0}Error: The disk is full.",
            "",
            "● Edit Notebook(nb.ipynb@c1)",
            "  ⎿ \u{a0}Updated cell c1 with print(1)",
        ]
    );
}

/// The answer of an agent whose call named a schema shows as its last reply; one the schema did
/// not take is none.
#[test]
fn a_structured_answer_shows_as_the_last_reply() {
    let mut view = Opening::of("run-agent-structured", agent(Standing::Done));
    view.asked("Judge.");
    let answer = |verdict: &str| json!({"verdict": verdict, "notes": ["*one*", "two"]});
    view.replied(vec![used("s1", "StructuredOutput", answer("WRONG"))]);
    let refused = ToolResult::not_run("s1", "Output does not match required schema: /verdict");
    view.said(Message::UserBlocks(vec![Content::ToolResult(refused)]));
    view.replied(vec![used("s2", "StructuredOutput", answer("FINE"))]);
    view.said(result("s2", "Structured output provided successfully"));
    for _ in 0..2 {
        let rows = view.shown();
        let reply = [
            "",
            "● {",
            "    \"verdict\": \"FINE\",",
            "    \"notes\": [",
            "      \"*one*\",",
            "      \"two\"",
            "    ]",
            "  }",
        ];
        assert_eq!(rows[rows.len() - 8..], reply, "{rows:#?}");
        assert!(!rows.iter().any(|row| row.contains("WRONG")), "{rows:#?}");
        view.key(Key::CtrlO);
    }
}

/// On every size of the screen the view keeps to its rows and columns, shows the label, a part of
/// the details and of the conversation, and how to go back; a view scrolled on one size stays
/// inside the conversation on another.
#[test]
fn the_view_keeps_to_every_size_of_the_screen() {
    let mut view = Opening::of("run-agent-sizes", agent(Standing::Running));
    view.asked("Count.");
    view.replied(vec![text(&"word ".repeat(400))]);
    for scrolled in [false, true] {
        for (width, height) in [(120, 40), (80, 24), (60, 16), (48, 14), (30, 9), (20, 7)] {
            let rows = view.at(width, height);
            let size = format!("{width}x{height}: {rows:#?}");
            assert!(rows.len() < height, "{size}");
            assert!(rows.iter().all(|row| wrap::cells(row) <= width), "{size}");
            assert_eq!(rows[1], "  reader", "{size}");
            assert!(rows[2].starts_with("  running"), "{size}");
            assert!(rows.last().unwrap().ends_with("Esc to go back"), "{size}");
            assert!(rows.iter().any(|row| row.contains("word")), "{size}");
            if scrolled {
                view.key(Key::Up);
            }
        }
    }
    // Details that do not fit on one row go on on the next, and a short screen has no gap under
    // them.
    let rows = view.at(48, 14);
    assert_eq!(rows[2], "  running · workflow-subagent · Opus 5.5");
    assert_eq!(rows[3], "  high effort · 1m05s · 1.2k tokens");
    assert!(rows[4].contains("word"), "{rows:#?}");
}

/// An ID of a snapshot that is no plain name opens nothing outside the run's folder: neither the
/// run's nor an agent's, neither the conversation nor the metadata.
#[test]
fn an_id_of_a_snapshot_cannot_lead_out_of_the_runs_folder() {
    let scratch = Scratch::new("run-agent-outside");
    let session = scratch.0.join("session");
    let workflows = session.join("workflows");
    std::fs::create_dir_all(&workflows).unwrap();
    // The folder the paths below start in is there, so that each of them could be followed.
    std::fs::create_dir_all(records::folder(&session, "wf_1").join("agent-x")).unwrap();
    let file = scratch.0.join("agent-other.jsonl");
    let mut journal = Recorder::new(Disk.conversation(file, &scratch.0));
    let model = ModelRef {
        provider: "anthropic".into(),
        id: MODEL.into(),
    };
    let other = Message::User("ANOTHER-CONVERSATION".into());
    journal.prompt_message(&[], &other, &model, None).unwrap();
    let meta = json!({"agentType": "ANOTHER-TYPE"}).to_string();
    std::fs::write(scratch.0.join("agent-other.meta.json"), meta).unwrap();
    for (run, id) in [
        ("wf_1", "x/../../../../../agent-other"),
        ("wf_1", "x\\..\\..\\..\\..\\..\\agent-other"),
        ("../../..", "other"),
        (scratch.0.to_str().unwrap(), "other"),
    ] {
        let snapshot = json!({
            "runId": run, "workflowName": "one", "summary": "One agent", "status": "completed",
            "startTime": 1, "durationMs": 5, "agentCount": 1, "totalTokens": 13,
            "workflowProgress": [{"type": "workflow_agent", "index": 1, "label": "reader",
                "agentId": id, "model": MODEL, "state": "done", "promptPreview": "Read.",
                "cached": true}],
        });
        std::fs::write(workflows.join("wf_1.json"), snapshot.to_string()).unwrap();
        let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
        let mut conversation = Conversation::new(chat, None, Box::new(|_| Ok(())));
        conversation.panel = Some(Panel::Workflows(Browser::open(&[], Some(&workflows))));
        for _ in 0..2 {
            conversation.workflows_key(Key::Enter);
        }
        let rows = conversation.panel_at(120, 40).unwrap();
        assert_eq!(rows[2], "  done · cached · Opus 5.5", "{run} {id}");
        let none = "No conversation of this agent was kept.";
        assert_eq!(rows[6], none, "{run} {id}: {rows:#?}");
    }
}

/// An agent of a run that a snapshot tells of has the folder of that run, and one of an older
/// snapshot tells no effort.
#[test]
fn a_recorded_runs_agent_opens_from_the_sessions_folder() {
    let scratch = Scratch::new("run-agent-recorded");
    let workflows = scratch.0.join("workflows");
    std::fs::create_dir_all(&workflows).unwrap();
    let mut snapshot = json!({
        "runId": "wf_1", "workflowName": "one", "summary": "One agent", "status": "completed",
        "startTime": 1, "durationMs": 5, "agentCount": 1, "totalTokens": 13,
        "workflowProgress": [{"type": "workflow_agent", "index": 1, "label": "reader",
            "agentId": "a1", "model": MODEL, "effort": "low", "state": "done", "tokens": 13,
            "durationMs": 5, "promptPreview": "Read."}],
    });
    let row = |snapshot: &serde_json::Value| {
        std::fs::write(workflows.join("wf_1.json"), snapshot.to_string()).unwrap();
        let panel = Browser::open(&[], Some(&workflows));
        let folder = panel.recorded[0].folder.clone().unwrap();
        assert_eq!(folder, records::folder(&scratch.0, "wf_1"));
        panel.rows(&[], MODEL, 120, 40)[5].clone()
    };
    let told = row(&snapshot);
    assert!(
        told.contains("✔ reader       Opus 5.5 · low effort · 13 tokens"),
        "{told}"
    );
    let entry = snapshot["workflowProgress"][0].as_object_mut().unwrap();
    entry.remove("effort");
    let told = row(&snapshot);
    assert!(
        told.contains("✔ reader       Opus 5.5 · 13 tokens"),
        "{told}"
    );
}
