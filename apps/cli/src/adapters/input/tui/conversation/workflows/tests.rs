//! What the recordings do not reach: the formats of long and large runs and of a narrow screen
//! (chunk-7efwbsvy.js `Jat`, chunk-k1v8mcjf.js `OYt` and `Ff`), the waiting row with sub-agents
//! (chunk-d6s07s7y.js), a script that did not compile and a reopened Session
//! (chunk-cjkrppb5.js), and the question of a run that stopped.

use super::*;
use crate::adapters::output::credentials::Memory;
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
    let at = |room| progress((1, 2, 13), Duration::from_secs(3), room);
    let bar = |filled, width| format!("{}{}", "▰".repeat(filled), "▱".repeat(width - filled));
    assert_eq!(at(100), format!("{}  1/2 · 3s · ↓ 13 tokens", bar(10, 20)));
    assert_eq!(at(40), format!("{}  3s · ↓ 13 tokens", bar(10, 20)));
    assert_eq!(at(33), format!("{}  3s · ↓ 13", bar(10, 20)));
    assert_eq!(at(28), format!("{}  ↓ 13", bar(10, 20)));
    assert_eq!(at(18), format!("{}  ↓ 13", bar(6, 12)));
    assert_eq!(at(14), format!("{}  ↓ 13", bar(4, 8)));
    assert_eq!(at(8), format!("{}  ", bar(4, 8)));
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
    let entry = entry(titles(), &report, uncompiled).unwrap();
    assert_eq!(rows_of(entry), ["✘ boom"]);

    let reopened = |failed, content| rows_of(reopened(titles(), failed, content));
    assert_eq!(
        reopened(Some(false), "launched"),
        ["/workflows to view dynamic workflow runs"]
    );
    assert_eq!(reopened(Some(true), uncompiled), ["✘ boom"]);
    assert_eq!(reopened(None, REJECTED), ["Dynamic workflow cancelled"]);
    assert_eq!(
        reopened(None, "<tool_use_error>no such</tool_use_error>"),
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
    conversation.poll_agents(&mut Vec::new());
    assert!(conversation.panel.is_none());
}
