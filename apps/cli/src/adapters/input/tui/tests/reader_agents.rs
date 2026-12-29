//! What the screen-reader mode reads of an Agent call besides the recorded cases
//! (fixtures/terminal/screen-reader-tables-120x40.json, the agent cases): while its block streams,
//! and with calls of the sub-agent's own that did not run.
use serde_json::{json, Value};

use super::own_rows::shown;
use super::*;
use crate::application::driver::{Called, Event};
use crate::application::hooks::Meta;
use crate::application::tools::{self, Report};
use crate::domain::permission::Grant;

fn called(id: &str, name: &str, input: Value) -> ToolUse {
    let Content::ToolUse(call) = tool_call(id, name, input) else {
        unreachable!("a call")
    };
    call
}

/// A Turn whose events the test sends, in the screen-reader mode.
fn reading(boot: &mut Boot) -> (Shell<'_>, std::sync::mpsc::Sender<Event>) {
    let turns = vec![text("Unused.")];
    let (mut shell, _) = tool_shell(boot, turns, Policy::default(), None);
    shell.conversation.read_flat();
    shell.enter("Run it.");
    let events = shell.conversation.feed();
    (shell, events)
}

/// What is read under the prompt, up to the spinner's line or the footer.
fn read(shell: &mut Shell) -> Vec<String> {
    shell.tick(Instant::now());
    let lines = shown(shell, "reader").into_iter();
    let ends = |line: &String| {
        line.ends_with("ing…") && !line.contains(' ') && line != "Waiting…" && line != "Running…"
            || line.starts_with("Showing detailed")
    };
    let under = lines.skip_while(|line| line != "you: Run it.").skip(1);
    under.take_while(|line| !ends(line)).collect()
}

fn ran() -> Report {
    Report::Ran {
        grant: Grant::Workspace,
        shell: None,
        change: None,
    }
}

/// The end of the call `agent`, which ran.
fn ended(agent: ToolUse, content: &str, failed: bool) -> Event {
    let result = ToolResult::ran(&agent.id, content, Some(failed));
    Event::Answered {
        id: agent.id.clone(),
        failed,
        hook: false,
        report: ran(),
        called: Box::new(Called {
            call: agent,
            result,
            meta: Meta::Ordinary,
        }),
    }
}

/// The reference names an Agent call without a description by its tool alone
/// (chunk-d6s07s7y.js `JCc` gives no words then).
#[test]
fn an_agent_call_whose_block_streams_is_read_without_empty_parentheses() {
    let mut boot = Boot::default();
    let (mut shell, events) = reading(&mut boot);
    let start = Event::Delta(Delta::ToolStart("Agent".into()));
    events.send(start).unwrap();
    assert_eq!(read(&mut shell), ["tool: Agent", "Waiting…"]);
}

/// A sub-agent's own call is `Done` only when it ran without an error: one that failed, was refused
/// or denied, by the user too, reads its error, and one that was stopped reads the interruption, as
/// any call does (chunk-d6s07s7y.js `Jt`, chunk-kg3gryd5.js `yE`).
#[test]
fn a_sub_agents_own_call_reads_why_it_failed_or_did_not_run() {
    let mut boot = Boot::default();
    let (mut shell, events) = reading(&mut boot);
    let input = json!({
        "description": "Worker Alpha", "prompt": "Say it.", "subagent_type": "general-purpose",
    });
    let agent = called("toolu_agent", "Agent", input);
    let write = |file: &str| called(file, "Write", json!({"file_path": file, "content": "x"}));
    let bash = |command: &str| called(command, "Bash", json!({ "command": command }));
    let done = |call: ToolUse, content: &str, failed: bool| {
        let result = ToolResult::ran(&call.id, content, Some(failed));
        (call, result, ran())
    };
    let not_run = |call: ToolUse, content: &str, report: Report| {
        let result = ToolResult::not_run(&call.id, content);
        (call, result, report)
    };
    let unread = "<tool_use_error>File has not been read yet.</tool_use_error>";
    let own = [
        done(write("made.txt"), "File created.", false),
        done(bash("tabbed"), "a\tb", false),
        done(bash("fails"), "Exit code 1\nboom", true),
        not_run(write("denied.txt"), "Permission denied.", Report::Denied),
        not_run(write("unread.txt"), unread, Report::Refused),
        not_run(write("named.txt"), "Error: No such tool.", Report::Refused),
        not_run(write("stopped.txt"), tools::REJECTED, Report::Rejected),
        not_run(write("no.txt"), "The user said:\nno", Report::Declined),
    ];
    let start = Event::Delta(Delta::ToolUse(agent.clone()));
    events.send(start).unwrap();
    events.send(Event::Running(agent.id.clone())).unwrap();
    for (call, result, report) in own {
        let asked = vec![Content::ToolUse(call.clone())];
        events
            .send(Event::AgentReply(String::new(), asked))
            .unwrap();
        let meta = Meta::Ordinary;
        let called = Box::new(Called { call, result, meta });
        events.send(Event::AgentAnswered(called, report)).unwrap();
    }
    events.send(ended(agent, "Failed.\tLate.", true)).unwrap();
    shell.tick(Instant::now());
    shell.key(Key::CtrlO);
    let lines = read(&mut shell);
    let interrupted = "Interrupted · What should Ryuzi do instead?";
    let expected = [
        "tool error: Agent (Worker Alpha)",
        "Prompt:",
        "Say it.",
        "Write (made.txt)",
        "Done",
        "Bash (tabbed)",
        "a       b",
        "Bash (fails)",
        "Error: Exit code 1",
        "boom",
        "Write (denied.txt)",
        "Error: Permission denied.",
        "Write (unread.txt)",
        "Error: File has not been read yet.",
        "Write (named.txt)",
        "Error: No such tool.",
        "Write (stopped.txt)",
        interrupted,
        "Write (no.txt)",
        "Error: The user said:",
        "no",
        "Error: Failed. Late.",
    ];
    assert_eq!(lines, expected);
}

/// Tabs in a sub-agent's prompt and answer are read as spaces, as those of a reply are, and an
/// answer keeps its lines.
#[test]
fn a_sub_agents_prompt_and_answer_are_read_with_spaces_for_tabs() {
    let mut boot = Boot::default();
    let (mut shell, events) = reading(&mut boot);
    let input = json!({"description": "Worker Alpha", "prompt": "Say\tit.\n\n- one\ttwo"});
    let agent = called("toolu_agent", "Agent", input);
    let start = Event::Delta(Delta::ToolUse(agent.clone()));
    events.send(start).unwrap();
    events.send(Event::Running(agent.id.clone())).unwrap();
    let answer = "Name\tstate\n\n```\nif x:\n\tgo()\n```\n";
    events
        .send(Event::AgentReply(answer.into(), Vec::new()))
        .unwrap();
    let done = tools::agent::Progress {
        task: String::new(),
        call: agent.id.clone(),
        kind: String::new(),
        tokens: 17,
        tool_uses: 0,
        duration_ms: 0,
        tool: None,
        summary: None,
    };
    events.send(Event::Progress(done)).unwrap();
    events.send(ended(agent, answer, false)).unwrap();
    shell.tick(Instant::now());
    shell.key(Key::CtrlO);
    let expected = [
        "tool: Agent (Worker Alpha)",
        "Prompt:",
        "Say     it.",
        "",
        "- one   two",
        "Response:",
        "Name    state",
        "",
        "if x:",
        "        go()",
        "Done (17 tokens)",
    ];
    assert_eq!(read(&mut shell), expected);
}
