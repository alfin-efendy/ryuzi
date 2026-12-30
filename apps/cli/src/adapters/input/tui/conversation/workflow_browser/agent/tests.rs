//! An open agent of a run in every state it can stand in (ADR 0098), from what a run keeps: no
//! recording shows the reference's own view of an agent.

use super::*;
use crate::adapters::output::credentials::Memory;
use crate::adapters::output::profile::tests::Scratch;
use crate::adapters::output::workflow::records::Disk;
use crate::application::session::{Refused, ToolRecord};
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
            opening
                .conversation
                .workflows_key(Key::Enter, &mut Entries::default());
        }
        opening
    }

    fn folder(&self) -> std::path::PathBuf {
        records::folder(&self.scratch.0, "wf_1")
    }

    /// The run's one agent stands as `agent` says from now on.
    fn stands(&mut self, agent: SeenAgent) {
        let run = Seen {
            resumable: false,
            script: "".into(),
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
        let file = records::conversation(&self.folder(), "a1").unwrap();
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

    /// As [`Self::said`], with what the record keeps of the call beside its result.
    fn kept(&mut self, message: Message, detail: ToolRecord<'_>) {
        self.journal
            .as_mut()
            .unwrap()
            .tool(&message, detail)
            .unwrap();
        self.conversation.follow_workflows();
    }

    fn replied(&mut self, blocks: Vec<Content>) {
        self.said(Message::AssistantBlocks(blocks));
    }

    fn key(&mut self, key: Key) {
        self.conversation
            .workflows_key(key, &mut Entries::default());
    }

    fn at(&self, width: usize, height: usize) -> Vec<String> {
        self.conversation.panel_at(width, height).unwrap()
    }

    /// Every row of the conversation as the open view has laid it out for 120 columns.
    fn laid(&mut self) -> Vec<String> {
        let opened = self.panel().opened.as_ref().unwrap();
        opened.laid(120).rows.clone()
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
        model: Some(MODEL.into()),
        error: Some("the schema is no schema".into()),
        ..bare(Standing::Failed)
    };
    let view = Opening::of("run-agent-refused", refused);
    // The type it named may be what was refused, and its row does not tell it.
    assert_eq!(view.at(120, 40)[2], "  failed · Opus 5.5");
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
/// with the type, the Model and the effort that agent's metadata names. The run's own row tells
/// neither the type nor the effort, and the Model of the Session that took the run up again.
#[test]
fn a_cached_agent_opens_the_conversation_its_result_came_from() {
    let cached = SeenAgent {
        model: Some("claude-sonnet-5-5".into()),
        effort: None,
        tokens: None,
        time: None,
        cached: true,
        ..agent(Standing::Done)
    };
    let mut view = Opening::of("run-agent-cached", cached.clone());
    assert_eq!(view.at(120, 40)[2], "  done · cached · claude-sonnet-5-5");
    view.asked("Read the notes.");
    let meta = records::metadata(&view.folder(), "a1").unwrap();
    let told = json!({"agentType": "Explore", "model": MODEL, "modelNotNamed": true,
        "effort": "low"});
    std::fs::write(meta, told.to_string()).unwrap();
    view.replied(vec![text("Read.")]);
    assert_eq!(
        view.at(120, 40)[2],
        "  done · cached · Explore · Opus 5.5 · low effort"
    );
    assert_eq!(view.shown(), ["❯ Read the notes.", "", "● Read."]);
}

/// A cached agent whose call named a family tells the Model that its requests went to, and the
/// family where its metadata is of before that was kept.
#[test]
fn a_cached_agent_of_a_family_tells_the_model_it_ran_on() {
    let cached = SeenAgent {
        effort: None,
        tokens: None,
        time: None,
        cached: true,
        ..agent(Standing::Done)
    };
    for (kept, shown) in [
        (json!({"resolvedModel": "claude-sonnet-5-6"}), "Sonnet 5.6"),
        (json!({}), "sonnet"),
    ] {
        let mut view = Opening::of("run-agent-family", cached.clone());
        view.asked("Read the notes.");
        let mut told = json!({"agentType": agents::NAME, "model": "sonnet", "effort": "medium"});
        let members = kept.as_object().unwrap().clone();
        told.as_object_mut().unwrap().extend(members);
        let meta = records::metadata(&view.folder(), "a1").unwrap();
        std::fs::write(meta, told.to_string()).unwrap();
        view.replied(vec![text("Read.")]);
        let row = format!("  done · cached · workflow-subagent · {shown} · medium effort");
        assert_eq!(view.at(120, 40)[2], row);
    }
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

/// What the record of a call keeps beside its result tells how it shows, as in a directly started
/// sub-agent's view: how much a page answered, and that a hook blocked a command. A view that
/// followed the agent and one opened then show the same.
#[test]
fn a_call_shows_by_what_its_record_keeps_beside_its_result() {
    let mut view = Opening::of("run-agent-kept", agent(Standing::Done));
    view.asked("Look.");
    let page = json!({"url": "https://example.com/", "prompt": "What is it?"});
    view.replied(vec![used("f", "WebFetch", page)]);
    let page = ToolRecord::Used(json!({"bytes": 2048, "status": "200 OK"}));
    view.kept(result("f", "THE_ANSWER"), page);
    view.replied(vec![call("b", "make")]);
    let blocked = ToolResult::not_run("b", "PreToolUse:Bash hook error: [guard]: NO_MAKE");
    let blocked = Message::UserBlocks(vec![Content::ToolResult(blocked)]);
    view.kept(blocked, ToolRecord::Refused(Refused::HookBlocked));
    view.replied(vec![text("Done.")]);
    for _ in 0..2 {
        assert_eq!(
            view.shown()[2..],
            [
                "● Fetch(https://example.com/)",
                "  ⎿ \u{a0}Received 2048 bytes (200 OK)",
                "",
                "  Did not run 1 call",
                "  ⎿ \u{a0}$ make",
                "  ⎿ \u{a0}Not run · permission denied",
                "     │ Reason: PreToolUse:Bash hook error: NO_MAKE",
                "",
                "● Done.",
            ]
        );
        view.key(Key::Esc);
        view.key(Key::Enter);
    }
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

/// What is read and laid out as the conversation goes on is what a view opened then shows, folded
/// and in full: also calls that join the group before them, and those answered late.
#[test]
fn a_followed_conversation_reads_as_one_opened_anew() {
    let mut view = Opening::of("run-agent-grown", agent(Standing::Running));
    view.asked("Go on.");
    let read = |id: &str| used(id, "Read", json!({"file_path": format!("{id}.txt")}));
    let messages = [
        Message::AssistantBlocks(vec![text("I look."), read("r1")]),
        result("r1", "1\tone"),
        Message::AssistantBlocks(vec![read("r2"), call("b1", "make")]),
        result("r2", "1\ttwo"),
        result("b1", "made"),
        Message::AssistantBlocks(vec![call("b2", "make all")]),
        result("b2", "made\nall"),
        Message::User("A note between.".into()),
        Message::AssistantBlocks(vec![used(
            "w1",
            "Write",
            json!({"file_path": "a.txt", "content": "A\n"}),
        )]),
        result("w1", "Written."),
        Message::AssistantBlocks(vec![call("b3", "make one")]),
        Message::AssistantBlocks(vec![call("b4", "make two")]),
        result("b4", "two"),
        Message::AssistantBlocks(vec![text("Nearly.")]),
        result("b3", "one"),
        Message::AssistantBlocks(vec![text("Done.")]),
    ];
    let anew = |view: &mut Opening| {
        let opened = view.panel().opened.take().unwrap();
        let expanded = opened.expanded;
        view.panel().opened = Some(Box::default());
        view.panel().opened.as_mut().unwrap().expanded = expanded;
        view.conversation.follow_workflows();
        let rows = (view.laid(), view.at(120, 40));
        view.panel().opened = Some(opened);
        rows
    };
    for expanded in [false, true] {
        if expanded {
            view.key(Key::CtrlO);
        }
        for (at, message) in messages.iter().enumerate() {
            view.said(message.clone());
            let followed = (view.laid(), view.at(120, 40));
            assert_eq!(followed, anew(&mut view), "message {at}, {expanded}");
        }
    }
    view.stands(agent(Standing::Done));
    let followed = (view.laid(), view.at(120, 40));
    assert_eq!(followed, anew(&mut view));
}

/// One more message of a long conversation lays out the entries it changed and leaves the others
/// as they were.
#[test]
fn one_more_message_lays_out_only_what_it_changed() {
    let mut view = Opening::of("run-agent-long", agent(Standing::Running));
    view.asked("Go on.");
    for n in 0..40 {
        let id = format!("t{n}");
        view.replied(vec![text(&format!("Step {n}.")), call(&id, "make")]);
        view.said(result(&id, "made"));
    }
    view.at(120, 40);
    for expanded in [false, true] {
        if expanded {
            view.key(Key::CtrlO);
            view.at(120, 40);
        }
        for message in [
            Message::AssistantBlocks(vec![text("One more."), call("last", "make")]),
            result("last", "made"),
        ] {
            let before = view::LAYOUTS.get();
            view.said(message);
            view.at(120, 40);
            let laid = view::LAYOUTS.get() - before;
            assert_eq!(laid, 1, "entries laid out");
        }
    }
}

/// Ctrl+O leaves the entry at the top of the view where it is, and so does the way back and
/// another width.
#[test]
fn ctrl_o_and_a_new_width_keep_the_place() {
    let mut view = Opening::of("run-agent-place", agent(Standing::Done));
    view.asked("Go on.");
    let output = "made\n".repeat(9);
    for n in 0..60 {
        let id = format!("t{n}");
        let step = format!("Step {n}. {}", "word ".repeat(20));
        view.replied(vec![text(&step), call(&id, &format!("make {n}"))]);
        view.said(result(&id, &output));
    }
    view.at(120, 40);
    for _ in 0..3 {
        view.key(Key::PageUp);
    }
    // Onto a reply's row, whichever the pages ended on.
    while !view.at(120, 40)[4].starts_with("● Step ") {
        view.key(Key::Up);
    }
    let folded = view.shown();
    let step = folded[0].split_once('.').unwrap().0.to_owned();
    let number = step.rsplit(' ').next().unwrap().to_owned();
    view.key(Key::CtrlO);
    let expanded = view.shown();
    assert!(expanded[0].starts_with(&step), "{expanded:#?}");
    let made = format!("● Bash(make {number})");
    assert!(expanded.contains(&made), "{expanded:#?}");
    let narrow = view.at(60, 40);
    assert!(narrow[5].starts_with(&step), "{narrow:#?}");
    view.key(Key::CtrlO);
    assert_eq!(view.shown(), folded);
}

/// A view scrolled up on a small screen has no rows past the conversation's end on a large one.
#[test]
fn a_scrolled_view_stays_inside_the_conversation_on_a_larger_screen() {
    let mut view = Opening::of("run-agent-enlarged", agent(Standing::Done));
    view.asked("Count.");
    let lines: Vec<String> = (1..=60).map(|n| format!("- L{n}")).collect();
    view.replied(vec![text(&lines.join("\n"))]);
    view.at(48, 14);
    view.key(Key::Up);
    let rows = view.at(120, 40);
    assert_eq!(rows[34], "  - L60", "{rows:#?}");
    assert!(rows[4].contains("L30"), "{rows:#?}");
}

/// A conversation that is there but cannot be read says so, with why, and shows as soon as it can
/// be read, though nothing was written to it.
#[test]
fn a_conversation_that_cannot_be_read_says_so_and_is_tried_again() {
    let mut view = Opening::of("run-agent-unreadable", agent(Standing::Done));
    view.asked("Read the notes.");
    view.key(Key::Esc);
    let file = records::conversation(&view.folder(), "a1").unwrap();
    let kept = file.with_extension("kept");
    std::fs::rename(&file, &kept).unwrap();
    // A folder in its place cannot be read as a file.
    std::fs::create_dir(&file).unwrap();
    view.key(Key::Enter);
    let rows = view.shown();
    let why = "The conversation of this agent could not be read: ";
    assert_eq!(rows[0], "❯ Read the…");
    assert!(
        rows[2].starts_with(why) && rows[2].len() > why.len(),
        "{rows:#?}"
    );
    assert!(!view.conversation.follow_workflows(), "it is told once");
    std::fs::remove_dir(&file).unwrap();
    std::fs::rename(&kept, &file).unwrap();
    assert!(view.conversation.follow_workflows());
    assert_eq!(view.shown(), ["❯ Read the notes."]);

    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        view.key(Key::Esc);
        let mut held = std::fs::OpenOptions::new();
        let held = held.read(true).share_mode(0).open(&file).unwrap();
        view.key(Key::Enter);
        assert!(view.shown()[2].starts_with(why), "{:#?}", view.shown());
        drop(held);
        assert!(view.conversation.follow_workflows());
        assert_eq!(view.shown(), ["❯ Read the notes."]);
    }

    std::fs::write(&file, "no journal\n").unwrap();
    view.key(Key::Esc);
    view.key(Key::Enter);
    let rows = view.shown();
    assert_eq!(rows[2], "The conversation of this agent could not be read.");
}

/// No row of the panel is wider than the screen, in none of its views: a wider one would take a
/// further row in the classic renderer, which the panel does not count.
#[test]
fn no_row_is_wider_than_the_screen() {
    let mut view = Opening::of("run-agent-narrow", agent(Standing::Stopped));
    view.asked("Go on.");
    let long = "word ".repeat(30);
    let write = json!({"file_path": "note.txt", "content": long});
    let edit = json!({"file_path": "note.txt", "old_string": "a", "new_string": long});
    for (id, tool, input) in [("w", "Write", write), ("e", "Edit", edit)] {
        view.replied(vec![used(id, tool, input)]);
        view.said(result(id, "It worked."));
    }
    view.replied(vec![call("cut", "sleep 9")]);
    view.panel().waiting = 2;
    let mut other = view.panel().recorded[0].clone();
    other.id = "wf_2".into();
    view.panel().recorded.push(other);
    // The conversation, folded and in full, the agents, the phases and the runs.
    for level in 0..5 {
        for width in [120, 60, 52, 50, 48, 40, 30, 20] {
            for row in view.at(width, 40) {
                assert!(wrap::cells(&row) <= width, "{level} at {width}: {row:?}");
            }
        }
        match level {
            0 => {
                let rows = view.at(40, 40);
                // What does not fit on a row goes on on the next.
                let told = rows.iter().position(|row| row.contains("Interrupted · "));
                assert_eq!(rows[told.unwrap() + 1], "     instead?", "{rows:#?}");
                view.key(Key::CtrlO);
            }
            1 => view.key(Key::Esc),
            2 | 3 => {
                let hint = view.at(48, 14).pop().unwrap();
                let keys = match level {
                    2 => "  p to pause · f to filter · Esc to go back",
                    _ => "  x to stop workflow · Esc to go back",
                };
                assert_eq!(hint, keys);
                view.key(Key::Esc);
            }
            _ => assert_eq!(view.at(120, 40)[2], "  Dynamic workflows"),
        }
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

/// Keeps the conversation and the metadata of an agent `other` in `folder`.
fn another_conversation(folder: &Path) {
    let file = folder.join("agent-other.jsonl");
    let mut journal = Recorder::new(Disk.conversation(file, folder));
    let model = ModelRef {
        provider: "anthropic".into(),
        id: MODEL.into(),
    };
    let other = Message::User("ANOTHER-CONVERSATION".into());
    journal.prompt_message(&[], &other, &model, None).unwrap();
    let meta = json!({"agentType": "ANOTHER-TYPE"}).to_string();
    std::fs::write(folder.join("agent-other.meta.json"), meta).unwrap();
}

/// A conversation whose file was gone for a look shows again once it is back as it was.
#[test]
fn a_conversation_whose_file_comes_back_shows_again() {
    let mut view = Opening::of("run-agent-back", agent(Standing::Done));
    view.asked("Read the notes.");
    view.replied(vec![text("All read.")]);
    let before = view.shown();
    let file = records::conversation(&view.folder(), "a1").unwrap();
    let kept = file.with_extension("kept");
    std::fs::rename(&file, &kept).unwrap();
    view.conversation.follow_workflows();
    assert_ne!(view.shown(), before);
    std::fs::rename(&kept, &file).unwrap();
    view.conversation.follow_workflows();
    assert_eq!(view.shown(), before);
}

/// The ID of a live run's agent, which a run that is resumed takes from its journal, leads out of
/// the run's folder no more than one of a snapshot does.
#[test]
fn an_id_of_a_live_run_cannot_lead_out_of_the_runs_folder() {
    let outside = SeenAgent {
        id: Some("x/../../../../agent-other".into()),
        cached: true,
        ..agent(Standing::Done)
    };
    let mut view = Opening::of("run-agent-live-outside", outside);
    std::fs::create_dir_all(view.folder().join("agent-x")).unwrap();
    another_conversation(&view.scratch.0);
    view.conversation.follow_workflows();
    let shown = view.at(120, 40).concat();
    assert!(!shown.contains("ANOTHER-"), "{shown}");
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
    another_conversation(&scratch.0);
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
            conversation.workflows_key(Key::Enter, &mut Entries::default());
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
