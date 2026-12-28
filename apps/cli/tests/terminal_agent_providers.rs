//! Sub-agents of the shell on a Model of another connected Provider (ADR 0100), with the packaged
//! binary on a pseudo console against two mock Providers: the conversation runs on Anthropic, and
//! a sub-agent's file or a workflow's call names a Model of OpenAI. What each mock received tells
//! that nothing reaches OpenAI before a person's yes, nothing after a no, and after a yes the
//! sub-agent's own conversation alone, with OpenAI's key.
//!
//! It builds and runs `tools/conpty-capture`, so it runs only when asked for:
//! `cargo test --test terminal_agent_providers -- --ignored --test-threads=1`.

#![cfg(windows)]

mod common;

use common::json::Json;
use common::mock::{text_script, tool_use_script, MockProvider};
use common::shell::{
    exit_by_ctrl_c_twice, keys, keys_apart, post, sleep, text, tree, wait_exit, wait_for,
    wait_for_within, Capture, Probe, Step,
};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

const MODEL: &str = "claude-opus-5-5";
/// What the main conversation's requests hold and no sub-agent's does.
const MAIN: &str = "MAIN_PROMPT start the reviewer.";
/// The key saved for OpenAI: it reaches that Provider alone.
const OPENAI_KEY: &str = "sk-elsewhere-openai-key-NOT-REAL-0123456789abcdef";
const QUESTION: &str = "Send sub-agents to OpenAI?";
const YES: &str = "Yes, allow OpenAI for sub-agents in this session";
/// The question's rows under its rule, as the reviewer leads to it.
const PANEL: [&str; 11] = [
    "  Send sub-agents to OpenAI?",
    "  reviewer agent \"Review the change\" asks to run on openai::gpt-mock",
    "",
    "  OpenAI gets each sub-agent's own conversation: its task and instructions, the messages sent to it, and whatever it",
    "  reads and gets back from its tools. This conversation is not sent. A yes holds for every sub-agent on OpenAI, in",
    "  workflows too, until this session ends.",
    "",
    "    Yes, allow OpenAI for sub-agents in this session",
    "  ❯ No, do not send",
    "",
    "  ↑/↓ to navigate · Enter to confirm · Esc to cancel",
];
/// What a refused call tells the Model after a no.
const DECLINED: &str = "The user chose not to send a sub-agent to OpenAI (openai::gpt-mock)";
/// What it is told where nobody can answer, as before: in print mode, and in a shell that asks
/// nothing.
const UNANSWERED: &str = "Sending this conversation to OpenAI (openai::gpt-mock) needs your \
                          confirmation, which a non-interactive run cannot give. Nothing was sent.";
const UNASKED: &str = "Sending this conversation to OpenAI (openai::gpt-mock) needs your \
                       confirmation, which a sub-agent cannot ask for. Nothing was sent.";

/// A shell in a workspace of its own, connected to both Providers, and the replies the first one
/// gives the main conversation.
struct Run {
    probe: Probe,
    ws: PathBuf,
    queue: Vec<String>,
    mode: &'static str,
    /// The variables it runs with besides the Providers'.
    vars: Vec<(&'static str, String)>,
    size: (usize, usize),
}

/// What a run left: its screens, what each Provider got, and the sub-agents' metadata.
struct Left {
    capture: Capture,
    first: Vec<Json>,
    /// The requests and the ticks the second Provider logged, in order.
    second: Vec<Json>,
    metadata: Vec<Value>,
}

impl Run {
    fn new() -> Run {
        let probe = Probe::new();
        let ws = probe.dir("ws");
        probe.seed_profile(&[&ws]);
        probe.write_settings(
            r#"{"theme":"auto","skipDangerousModePermissionPrompt":true,"permissions":{"allow":["Agent","Workflow"]}}"#,
        );
        let folder = ws.join(".ryuzi/agents");
        fs::create_dir_all(&folder).unwrap();
        let reviewer = "---\nname: reviewer\ndescription: Reviews a change\n\
                        model: openai::gpt-mock\n---\nREVIEWER_BODY\n";
        fs::write(folder.join("reviewer.md"), reviewer).unwrap();
        Run {
            probe,
            ws,
            queue: Vec::new(),
            mode: "default",
            vars: Vec::new(),
            size: (120, 40),
        }
    }

    fn mode(mut self, mode: &'static str) -> Run {
        self.mode = mode;
        self
    }

    /// The next reply of the main conversation calls `tool`.
    fn calls(&mut self, id: &str, tool: &str, input: Value) {
        let script = tool_use_script(&format!("msg_{id}"), id, tool, &input.to_string());
        self.queue.push(script);
    }

    fn says(&mut self, reply: &str) {
        let id = format!("msg_text{}", self.queue.len());
        self.queue.push(text_script(&id, reply));
    }

    /// The next reply starts the reviewer in the background, with `prompt` as its task.
    fn reviews(&mut self, id: &str, prompt: &str) {
        let input = json!({"description": "Review the change", "prompt": prompt,
                           "subagent_type": "reviewer"});
        self.calls(id, "Agent", input);
    }

    /// Runs the program with `args`, both Providers answering, the second one with `answers`.
    fn launch(self, answers: &[&str], args: &[&str], steps: impl Fn(&str) -> Vec<Step>) -> Left {
        let folder = self.probe.dir("first");
        let mut first = vec!["--reply".to_owned(), "NOTED".to_owned()];
        for (n, script) in self.queue.iter().enumerate() {
            let file = folder.join(format!("{n}.sse"));
            fs::write(&file, format!("@match {MAIN}\n\n{script}")).unwrap();
            first.push("--queue-events".to_owned());
            first.push(file.to_string_lossy().into_owned());
        }
        let first: Vec<&str> = first.iter().map(String::as_str).collect();
        let first = MockProvider::start_with(&folder, &first);
        let answers: Vec<String> = (answers.iter())
            .map(|answer| match answer.starts_with("status:") {
                true => (*answer).to_owned(),
                false => format!("reply:{answer}"),
            })
            .collect();
        let mut second = vec!["--reply", "SECOND_DEFAULT"];
        for answer in &answers {
            second.extend(["--respond", answer.as_str()]);
        }
        let second = MockProvider::start_with(&self.probe.dir("second"), &second);
        let mut env = vec![
            ("OPENAI_BASE_URL", second.openai_base_url()),
            ("ANTHROPIC_BASE_URL", first.base_url()),
        ];
        env.extend(self.vars.iter().cloned());
        // Print mode reads the key of a Provider its Model does not name from the environment.
        match args.contains(&"-p") {
            true => env.push(("OPENAI_API_KEY", OPENAI_KEY.to_owned())),
            false => (self.probe).save_key(&self.ws, "openai", "OpenAI", OPENAI_KEY, &env[..1]),
        }
        let steps = steps(&format!("{}/__mock/tick?n=0", second.base_url()));
        let mut all = vec!["--model", "anthropic::claude-opus-5-5"];
        all.extend(["--permission-mode", self.mode]);
        all.extend(args);
        let capture = (self.probe).launch_with(&all, &self.ws, self.size, &steps, &env);
        assert_eq!(capture.exit_code(), 0);
        let root = self.probe.profile.join("projects");
        let metadata = (tree(&root).iter())
            .filter(|path| path.contains("agent-") && path.ends_with(".meta.json"))
            .map(|path| serde_json::from_slice(&fs::read(root.join(path)).unwrap()).unwrap())
            .collect();
        Left {
            capture,
            first: first.finish(),
            second: second.finish_log(),
            metadata,
        }
    }
}

/// The shell's steps: the main prompt, `steps`, and the exit.
fn asked(steps: Vec<Step>) -> Vec<Step> {
    let mut all = vec![
        wait_for("composer", MODEL),
        text("type-main", MAIN),
        keys("submit-main", &["Enter"]),
    ];
    all.extend(steps);
    all.extend(exit_by_ctrl_c_twice());
    all
}

impl Left {
    fn rows(&self, label: &str) -> Vec<String> {
        self.capture.screen(label)["rows"].strings()
    }

    fn assert_shows(&self, label: &str, words: &str) {
        let rows = self.rows(label);
        // Words may stand on both sides of a row's end.
        let shown = rows.join(" ");
        let shown: Vec<&str> = shown.split_whitespace().collect();
        assert!(shown.join(" ").contains(words), "{words}: {rows:#?}");
    }

    /// The bodies the second Provider got, after requiring that each came after the tick `before`
    /// of them, with that Provider's key alone, and holds nothing of the main conversation.
    fn sent_elsewhere(&self) -> Vec<Value> {
        let mut bodies = Vec::new();
        for record in &self.second {
            if record["type"].str() != "request" {
                continue;
            }
            assert_eq!(record["path"].str(), "/v1/chat/completions");
            let headers = record["headers"].array();
            let bearer = format!("Bearer {OPENAI_KEY}");
            let carried = (headers.iter())
                .find(|pair| pair[0].str().eq_ignore_ascii_case("authorization"))
                .map(|pair| pair[1].str());
            assert_eq!(carried, Some(bearer.as_str()));
            assert!(!(headers.iter()).any(|p| p[0].str().eq_ignore_ascii_case("x-api-key")));
            let body = record["bodyUtf8"].str();
            assert!(!body.contains("MAIN_PROMPT"), "{body}");
            bodies.push(serde_json::from_str(body).unwrap());
        }
        bodies
    }

    /// How many requests the second Provider had got at its first tick.
    fn before_the_first_tick(&self) -> usize {
        let records = self.second.iter().map(|record| record["type"].str());
        records
            .take_while(|kind| *kind != "tick")
            .filter(|kind| *kind == "request")
            .count()
    }

    /// The text of every request the first Provider got.
    fn first_got(&self) -> String {
        let bodies = self.first.iter().map(|request| request["bodyUtf8"].str());
        let bodies = bodies.collect::<Vec<_>>().join("\n");
        assert!(!bodies.contains(OPENAI_KEY));
        bodies
    }
}

/// A reviewer whose file names an OpenAI Model asks first, naming the Provider, the Model, the
/// sub-agent and what goes there. A yes sends its own conversation there, and its metadata and its
/// row name that Provider and Model; the next one asks no more.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_sub_agent_goes_to_another_provider_after_a_yes() {
    let mut run = Run::new();
    run.reviews("toolu_one", "REVIEW_ONE");
    run.reviews("toolu_two", "REVIEW_TWO");
    run.says("BOTH_LAUNCHED");
    let left = run.launch(&["FINDINGS", "FINDINGS"], &[], |tick| {
        asked(vec![
            wait_for_within("asked", YES, 60_000),
            post("before", tick),
            sleep("settled", 500),
            keys("yes", &["Up", "Enter"]),
            wait_for_within("launched", "BOTH_LAUNCHED", 60_000),
            wait_for_within("ended", "/tasks to see subagents", 60_000),
            text("type-tasks", "/tasks"),
            sleep("typed-tasks", 300),
            keys("open-tasks", &["Enter"]),
            wait_for("tasks", "openai::gpt-mock"),
            keys("close-tasks", &["Esc"]),
        ])
    });
    let asked = left.rows("asked");
    let top = asked.iter().position(|row| row.starts_with('▔')).unwrap();
    assert_eq!(asked[top + 1..top + 12], PANEL.map(str::to_owned));
    assert_eq!(left.before_the_first_tick(), 0);
    let sent = left.sent_elsewhere();
    assert_eq!(sent.len(), 2, "{sent:#?}");
    for (body, task) in sent.iter().zip(["REVIEW_ONE", "REVIEW_TWO"]) {
        assert_eq!(body["model"], "gpt-mock");
        assert!(body.to_string().contains(task));
        assert!(body.to_string().contains("REVIEWER_BODY"));
    }
    // The first Provider got the sub-agents' reports and none of their requests.
    assert!(!left.first_got().contains("REVIEWER_BODY"));
    assert_eq!(left.metadata.len(), 2);
    for meta in &left.metadata {
        assert_eq!(meta["model"], "openai::gpt-mock", "{meta}");
        assert_eq!(meta["pickedEffortModel"], MODEL);
    }
}

/// A question that comes while the /export dialog is open waits until it is closed: the dialog
/// keeps its keys.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_question_waits_for_the_export_dialog() {
    let script = "export const meta = { name: 'late', description: 'Late reviewer' };\n\
                  await new Promise((done) => setTimeout(done, 5000));\n\
                  return await agent('REVIEW_LATE', { label: 'late', model: 'openai::gpt-mock' });\n";
    let mut run = Run::new();
    run.calls("toolu_wf", "Workflow", json!({"script": script}));
    run.says("WORKFLOW_LAUNCHED");
    run.says("WORKFLOW_NOTED");
    let left = run.launch(&[], &[], |_| {
        asked(vec![
            wait_for_within("launched", "WORKFLOW_LAUNCHED", 60_000),
            text("type-export", "/export"),
            sleep("typed-export", 400),
            keys("open-export", &["Enter"]),
            sleep("covered", 7_000),
            keys("down", &["Down"]),
            sleep("after-down", 500),
            keys("close-export", &["Esc"]),
            wait_for_within("asked", YES, 60_000),
            sleep("asked-settled", 500),
            keys("escape", &["Esc"]),
            wait_for_within("noted", "WORKFLOW_NOTED", 60_000),
        ])
    });
    assert!(!left.rows("after-down").join(" ").contains(QUESTION));
    left.assert_shows("covered", "❯ Copy to clipboard");
    left.assert_shows("after-down", "❯ Save to file");
    assert_eq!(left.sent_elsewhere(), Vec::<Value>::new());
}

/// The question takes a yes on a narrow screen too, where the row with the sub-agent and the Model
/// wraps when their names are long.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_long_name_is_answered_on_a_narrow_screen() {
    let kind = "silent-failure-and-regression-reviewer";
    let model = "openai::gpt-mock-with-a-longer-name";
    for size in [(80, 30), (60, 30)] {
        let mut run = Run::new();
        run.size = size;
        let file = format!(
            "---\nname: {kind}\ndescription: Reviews a change\nmodel: {model}\n---\nBODY\n"
        );
        fs::write(run.ws.join(".ryuzi/agents/long.md"), file).unwrap();
        let input = json!({"description": "Review the change", "prompt": "REVIEW_ONE",
                           "subagent_type": kind});
        run.calls("toolu_one", "Agent", input);
        run.says("LONG_LAUNCHED");
        run.says("LONG_NOTED");
        let left = run.launch(&["FINDINGS"], &[], |_| {
            asked(vec![
                wait_for_within("asked", YES, 60_000),
                sleep("asked-settled", 500),
                keys("yes", &["Up", "Enter"]),
                wait_for_within("noted", "LONG_NOTED", 60_000),
            ])
        });
        left.assert_shows("asked", &format!("asks to run on {model}"));
        assert_eq!(left.sent_elsewhere().len(), 1, "{size:?}");
    }
}

/// A no refuses the call with a reason the Model can act on and sends nothing. The next call is
/// refused with it, and the first one after the person's next prompt asks again: Esc and the focus
/// the question opens with are both a no.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_no_sends_nothing_and_holds_until_the_next_prompt() {
    let mut run = Run::new();
    run.reviews("toolu_one", "REVIEW_ONE");
    run.reviews("toolu_two", "REVIEW_TWO");
    run.says("NONE_LAUNCHED");
    run.reviews("toolu_three", "REVIEW_THREE");
    run.says("STILL_NONE");
    let left = run.launch(&[], &[], |_| {
        asked(vec![
            wait_for_within("first", YES, 60_000),
            sleep("first-settled", 500),
            keys("escape", &["Esc"]),
            wait_for_within("refused", "NONE_LAUNCHED", 60_000),
            text("type-again", MAIN),
            keys("submit-again", &["Enter"]),
            wait_for_within("second", YES, 60_000),
            sleep("second-settled", 500),
            keys("enter", &["Enter"]),
            wait_for_within("done", "STILL_NONE", 60_000),
        ])
    });
    assert_eq!(left.sent_elsewhere(), Vec::<Value>::new());
    let refused = |request: &Json| request["bodyUtf8"].str().matches(DECLINED).count();
    let refused: Vec<usize> = left.first.iter().map(refused).collect();
    assert_eq!(refused.iter().max(), Some(&3), "{refused:?}");
}

/// A no to a workflow's agent holds for all of its run, whose later agents ask nothing, and not
/// for the next run, whose call has the first one's ID here, as a server gives it that numbers the
/// calls of each reply anew.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_no_to_a_workflow_holds_until_its_run_ends() {
    let script = "export const meta = { name: 'six', description: 'Six reviewers' };\n\
                  const all = await parallel(['A', 'B', 'C', 'D', 'E', 'F'].map((n) => () => \
                  agent('REVIEW_' + n, { label: 'review-' + n, model: 'openai::gpt-mock' })));\n\
                  return { all };\n";
    let mut run = Run::new();
    run.vars
        .push(("RYUZI_WORKFLOW_MAX_CONCURRENT_AGENTS", "2".into()));
    run.calls("toolu_wf", "Workflow", json!({"script": script}));
    run.says("WORKFLOW_LAUNCHED");
    run.says("WORKFLOW_NOTED");
    run.calls("toolu_wf", "Workflow", json!({"script": script}));
    run.says("NEXT_LAUNCHED");
    run.says("NEXT_NOTED");
    let left = run.launch(&[], &[], |_| {
        asked(vec![
            wait_for_within("asked", YES, 60_000),
            sleep("asked-settled", 500),
            keys("escape", &["Esc"]),
            wait_for_within("noted", "WORKFLOW_NOTED", 60_000),
            text("type-again", MAIN),
            keys("submit-again", &["Enter"]),
            wait_for_within("again", YES, 60_000),
            sleep("again-settled", 500),
            keys("escape-again", &["Esc"]),
            wait_for_within("noted-again", "NEXT_NOTED", 60_000),
        ])
    });
    assert_eq!(left.sent_elsewhere(), Vec::<Value>::new());
}

/// Ctrl+C on the question is a no that also stops the workflow run that waits, as x on its row
/// does, so its next agents ask nothing and the usual presses leave the shell.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_c_on_the_question_stops_the_workflow_that_waits() {
    let script = "export const meta = { name: 'twelve', description: 'Twelve reviewers' };\n\
                  for (let n = 1; n <= 12; n++) {\n\
                  try { await agent('REVIEW_' + n, { model: 'openai::gpt-mock' }); } catch {}\n\
                  }\n\
                  return {};\n";
    let mut run = Run::new();
    run.calls("toolu_wf", "Workflow", json!({"script": script}));
    run.says("WORKFLOW_LAUNCHED");
    run.says("AFTER_THE_STOP");
    let left = run.launch(&[], &[], |_| {
        asked(vec![
            wait_for_within("asked", YES, 60_000),
            sleep("asked-settled", 500),
            keys("interrupt", &["Ctrl+C"]),
            sleep("after", 2_500),
            text("type-again", MAIN),
            keys("submit-again", &["Enter"]),
            wait_for_within("done", "AFTER_THE_STOP", 60_000),
        ])
    });
    assert!(!left.rows("after").join(" ").contains(QUESTION));
    left.assert_shows("after", "Stopped");
    assert!(left.first_got().contains("was stopped by the user"));
    assert_eq!(left.sent_elsewhere(), Vec::<Value>::new());
}

/// A Ctrl+C pressed as the question opens, meant for the shell before it, is no answer: the
/// question stands, and the next key answers it.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn ctrl_c_as_the_question_opens_is_dropped() {
    let script = "export const meta = { name: 'late', description: 'Late reviewer' };\n\
                  await new Promise((done) => setTimeout(done, 4000));\n\
                  return await agent('REVIEW_LATE', { model: 'openai::gpt-mock' });\n";
    let mut run = Run::new();
    run.calls("toolu_wf", "Workflow", json!({"script": script}));
    run.says("WORKFLOW_LAUNCHED");
    run.says("WORKFLOW_NOTED");
    let left = run.launch(&[], &[], |_| {
        asked(vec![
            wait_for_within("launched", "WORKFLOW_LAUNCHED", 60_000),
            wait_for_within("asked", QUESTION, 60_000),
            keys("press", &["Ctrl+C"]),
            sleep("after", 1_500),
            keys("escape", &["Esc"]),
            wait_for_within("noted", "WORKFLOW_NOTED", 60_000),
        ])
    });
    left.assert_shows("after", QUESTION);
    assert!(left.first_got().contains(DECLINED));
    assert_eq!(left.sent_elsewhere(), Vec::<Value>::new());
}

/// The question lets a person write on: it opens once the composer had no key for a while, a digit
/// meant for the draft does not answer it, and the draft is there again after the answer.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_digit_typed_into_a_draft_sends_nothing() {
    let mut run = Run::new();
    run.reviews("toolu_one", "REVIEW_ONE");
    run.says("NONE_LAUNCHED");
    let draft: Vec<String> = "also-do-the-second-step"
        .chars()
        .map(String::from)
        .collect();
    let left = run.launch(&[], &[], |_| {
        let draft: Vec<&str> = draft.iter().map(String::as_str).collect();
        asked(vec![
            keys_apart("draft", &draft, 120),
            wait_for_within("asked", YES, 60_000),
            sleep("asked-settled", 500),
            keys("digit", &["1"]),
            sleep("after-digit", 1_000),
            keys("escape", &["Esc"]),
            wait_for_within("done", "NONE_LAUNCHED", 60_000),
        ])
    });
    left.assert_shows("draft", "also-do-the-second-step");
    assert!(!left.rows("draft").join(" ").contains(QUESTION));
    left.assert_shows("after-digit", QUESTION);
    left.assert_shows("done", "also-do-the-second-step");
    assert_eq!(left.sent_elsewhere(), Vec::<Value>::new());
}

/// A message resumes a sub-agent that ended on the other Provider: its conversation goes on there,
/// with no second question.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_resumed_sub_agent_goes_on_where_it_ran() {
    let mut run = Run::new();
    let input = json!({"description": "Review the change", "prompt": "REVIEW_ONE",
                       "subagent_type": "reviewer", "name": "rev"});
    run.calls("toolu_one", "Agent", input);
    run.says("FIRST_LAUNCHED");
    run.says("FIRST_NOTED");
    let load = json!({"query": "select:SendMessage"});
    run.calls("toolu_load", "ToolSearch", load);
    let message = json!({"to": "rev", "message": "REVIEW_MORE", "summary": "More"});
    run.calls("toolu_send", "SendMessage", message);
    run.says("MESSAGE_SENT");
    run.says("SECOND_NOTED");
    let left = run.launch(&["FINDINGS_ONE", "FINDINGS_TWO"], &[], |_| {
        asked(vec![
            wait_for_within("asked", YES, 60_000),
            sleep("asked-settled", 500),
            keys("yes", &["Up", "Enter"]),
            wait_for_within("noted", "FIRST_NOTED", 60_000),
            text("type-again", MAIN),
            keys("submit-again", &["Enter"]),
            wait_for_within("resumed", "SECOND_NOTED", 60_000),
        ])
    });
    let sent = left.sent_elsewhere();
    assert_eq!(sent.len(), 2, "{sent:#?}");
    let again = sent[1].to_string();
    for words in ["REVIEW_ONE", "FINDINGS_ONE", "REVIEW_MORE"] {
        assert!(again.contains(words), "{words}: {again}");
    }
}

/// What the first Provider got after the other one answered the reviewer with `answer` each time:
/// the sub-agent alone ends, its report reaches the conversation, and the next prompt is answered.
fn refused_there(answer: &str) -> String {
    let mut run = Run::new();
    run.reviews("toolu_one", "REVIEW_ONE");
    run.says("FIRST_LAUNCHED");
    run.says("FIRST_NOTED");
    run.says("STILL_HERE");
    let left = run.launch(&[answer; 14], &[], |_| {
        asked(vec![
            wait_for_within("asked", YES, 60_000),
            sleep("asked-settled", 500),
            keys("yes", &["Up", "Enter"]),
            wait_for_within("noted", "FIRST_NOTED", 120_000),
            text("type-again", MAIN),
            keys("submit-again", &["Enter"]),
            wait_for_within("still", "STILL_HERE", 60_000),
        ])
    });
    assert!(!left.sent_elsewhere().is_empty());
    let got = left.first_got();
    assert!(got.contains("<status>failed</status>"), "{got}");
    got
}

/// A key that the other Provider refuses ends the sub-agent and nothing else, with a reason that
/// names that Provider, so a person with two keys knows which one to fix.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_key_refused_there_names_the_provider() {
    let got = refused_there("status:401;x-should-retry=false");
    let reason = "OpenAI: Invalid API key · Fix external API key";
    assert!(got.contains(reason), "{got}");
}

/// A limit there ends the sub-agent and nothing else too.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_limit_reached_there_ends_the_sub_agent_alone() {
    let got = refused_there("status:429;x-should-retry=false");
    assert!(got.contains("Request rejected (429)"), "{got}");
}

/// The agents of a workflow that wait for the same answer lead to one question, although the
/// Session bypasses permissions; the yes then holds for the shell's own sub-agents too.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_workflows_waiting_agents_lead_to_one_question_while_permissions_are_bypassed() {
    let script = "export const meta = { name: 'three', description: 'Three reviewers' };\n\
                  const all = await parallel(['ONE', 'TWO', 'THREE'].map((n) => () => \
                  agent('REVIEW_' + n, { label: 'review-' + n, model: 'openai::gpt-mock' })));\n\
                  return { all };\n";
    let mut run = Run::new().mode("bypassPermissions");
    run.calls("toolu_wf", "Workflow", json!({"script": script}));
    run.says("WORKFLOW_LAUNCHED");
    run.reviews("toolu_after", "REVIEW_AFTER");
    run.says("AFTER_LAUNCHED");
    let answers = ["FINDINGS"; 4];
    let left = run.launch(&answers, &[], |tick| {
        asked(vec![
            wait_for_within("asked", YES, 60_000),
            sleep("all-wait", 1_500),
            post("before", tick),
            keys("yes", &["Up", "Enter"]),
            wait_for_within("after", "AFTER_LAUNCHED", 60_000),
            sleep("settled", 3_000),
        ])
    });
    left.assert_shows("asked", "review-");
    assert_eq!(left.before_the_first_tick(), 0);
    let sent = left.sent_elsewhere();
    let sent: Vec<String> = sent.iter().map(Value::to_string).collect();
    for task in ["REVIEW_ONE", "REVIEW_TWO", "REVIEW_THREE", "REVIEW_AFTER"] {
        assert_eq!(
            sent.iter().filter(|b| b.contains(task)).count(),
            1,
            "{task}"
        );
    }
    let named = |meta: &&Value| meta["inWorkflowRun"] == true;
    let agents: Vec<&Value> = left.metadata.iter().filter(named).collect();
    assert_eq!(agents.len(), 3);
    assert!(agents
        .iter()
        .all(|meta| meta["model"] == "openai::gpt-mock"));
    // One question: it was gone once answered.
    left.assert_shows("after", "AFTER_LAUNCHED");
    assert!(!left
        .rows("settled")
        .iter()
        .any(|row| row.contains(QUESTION)));
}

/// /clear ends the yes: the new Session asks again.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_cleared_session_asks_again() {
    let mut run = Run::new();
    run.reviews("toolu_one", "REVIEW_ONE");
    run.says("FIRST_LAUNCHED");
    run.says("FIRST_NOTED");
    run.reviews("toolu_two", "REVIEW_TWO");
    run.says("SECOND_REFUSED");
    let left = run.launch(&["FINDINGS"], &[], |_| {
        asked(vec![
            wait_for_within("asked", YES, 60_000),
            sleep("asked-settled", 500),
            keys("yes", &["Up", "Enter"]),
            wait_for_within("noted", "FIRST_NOTED", 60_000),
            text("type-clear", "/clear"),
            sleep("typed-clear", 300),
            keys("clear", &["Enter"]),
            sleep("cleared", 1_500),
            text("type-again", MAIN),
            keys("submit-again", &["Enter"]),
            wait_for_within("again", YES, 60_000),
            sleep("again-settled", 500),
            keys("escape", &["Esc"]),
            wait_for_within("refused", "SECOND_REFUSED", 60_000),
        ])
    });
    let sent = left.sent_elsewhere();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].to_string().contains("REVIEW_ONE"));
}

/// A logout of the Provider ends the yes, and its sub-agents are refused as before, with how to
/// get access back; nothing is asked.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_logout_ends_the_yes() {
    let mut run = Run::new();
    run.reviews("toolu_one", "REVIEW_ONE");
    run.says("FIRST_LAUNCHED");
    run.says("FIRST_NOTED");
    run.reviews("toolu_two", "REVIEW_TWO");
    run.says("SECOND_REFUSED");
    let left = run.launch(&["FINDINGS"], &[], |_| {
        asked(vec![
            wait_for_within("asked", YES, 60_000),
            sleep("asked-settled", 500),
            keys("yes", &["Up", "Enter"]),
            wait_for_within("noted", "FIRST_NOTED", 60_000),
            text("type-logout", "/logout openai"),
            sleep("typed-logout", 300),
            keys("logout", &["Enter"]),
            wait_for("logged-out", "logged out from your OpenAI account"),
            text("type-again", MAIN),
            keys("submit-again", &["Enter"]),
            wait_for_within("refused", "SECOND_REFUSED", 60_000),
        ])
    });
    assert_eq!(left.sent_elsewhere().len(), 1);
    assert!(left.first_got().contains("Run /login openai"));
}

/// A workflow that goes on after the logout asks nothing, as no yes could let its agents go: each
/// is refused at once, and its run is told how to log in again.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_workflow_asks_nothing_after_the_logout() {
    let script = "export const meta = { name: 'three', description: 'Three reviewers' };\n\
                  const told = [];\n\
                  for (let n = 1; n <= 3; n++) {\n\
                  try { await agent('REVIEW_' + n, { model: 'openai::gpt-mock' }); }\n\
                  catch (why) { told.push(String(why)); }\n\
                  if (n == 1) await new Promise((done) => setTimeout(done, 6000));\n\
                  }\n\
                  return { told };\n";
    let mut run = Run::new();
    run.calls("toolu_wf", "Workflow", json!({"script": script}));
    run.says("WORKFLOW_LAUNCHED");
    run.says("WORKFLOW_NOTED");
    let left = run.launch(&["FINDINGS"], &[], |_| {
        asked(vec![
            wait_for_within("asked", YES, 60_000),
            sleep("asked-settled", 500),
            keys("yes", &["Up", "Enter"]),
            sleep("running", 1_000),
            text("type-logout", "/logout openai"),
            sleep("typed-logout", 300),
            keys("logout", &["Enter"]),
            wait_for("logged-out", "logged out from your OpenAI account"),
            wait_for_within("noted", "WORKFLOW_NOTED", 20_000),
        ])
    });
    assert_eq!(left.sent_elsewhere().len(), 1);
    let got = left.first_got();
    assert_eq!(got.matches("Run /login openai").count(), 2, "{got}");
    assert!(!got.contains("The user chose not to send"), "{got}");
}

/// What a run left whose conversation `empties` emptied while a workflow was between its two agents,
/// the second of which gets the first one's answer. `/model` then named OpenAI, `answer` was pressed,
/// and a prompt followed.
fn emptied_beside_a_workflow(empties: &[Step], answer: &str) -> Left {
    let script = "export const meta = { name: 'two', description: 'Two reviewers' };\n\
                  const one = await agent('EARLIER_ONE');\n\
                  await new Promise((done) => setTimeout(done, 15000));\n\
                  return await agent('EARLIER_TWO after ' + one);\n";
    let mut run = Run::new();
    run.calls("toolu_wf", "Workflow", json!({"script": script}));
    run.says("WORKFLOW_LAUNCHED");
    run.launch(&[], &[], |_| {
        let mut steps = vec![wait_for_within("launched", "WORKFLOW_LAUNCHED", 60_000)];
        steps.extend(empties.iter().cloned());
        steps.extend([
            sleep("emptied", 1_000),
            text("type-model", "/model openai::gpt-mock"),
            sleep("typed-model", 300),
            keys("model", &["Enter"]),
            sleep("asked", 1_000),
            keys("answer", &[answer]),
            sleep("answered", 500),
            text("type-next", "NEXT_PROMPT"),
            sleep("typed-next", 300),
            keys("next", &["Enter"]),
            wait_for_within(
                "ended",
                "Dynamic workflow \"Two reviewers\" completed",
                60_000,
            ),
            sleep("told", 2_000),
        ]);
        asked(steps)
    })
}

/// A workflow that goes on after the conversation was emptied takes its later agents, which can
/// carry earlier answers, and its result to another Provider only by the yes that `/model` asks
/// for: with a no it all stays on the first one.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_workflow_from_before_goes_elsewhere_by_a_yes_alone() {
    let clear = [
        text("type-clear", "/clear"),
        sleep("typed-clear", 300),
        keys("clear", &["Enter"]),
    ];
    let rewind = [
        text("type-rewind", "/rewind"),
        sleep("typed-rewind", 300),
        keys("rewind", &["Enter"]),
        sleep("points", 500),
        keys("oldest", &["Home", "Enter"]),
        sleep("choices", 500),
        keys("restore", &["Enter"]),
        sleep("restored", 500),
        keys("emptied-draft", &["Ctrl+U"]),
    ];
    for empties in [&clear[..], &rewind[..]] {
        for (answer, yes) in [("Esc", false), ("Enter", true)] {
            let left = emptied_beside_a_workflow(empties, answer);
            let sent = left.sent_elsewhere();
            let sent = |words: &str| sent.iter().any(|body| body.to_string().contains(words));
            let second = "EARLIER_TWO after NOTED";
            assert_eq!(sent(second), yes, "{answer}");
            assert_eq!(left.first_got().contains(second), !yes, "{answer}");
            assert_eq!(sent("Two reviewers"), yes, "{answer}");
            assert_eq!(sent("NEXT_PROMPT"), yes, "{answer}");
            left.assert_shows("asked", "Switch model?");
        }
    }
}

/// What a run left whose reviewer waited to be sent again after a 429 while `end` was typed, which
/// answers with `over`: OpenAI got the one request before it and none in the time after, in which
/// the wait would have been over.
fn sent_once_before(end: &str, over: &str) -> Left {
    let mut run = Run::new();
    run.reviews("toolu_one", "REVIEW_ONE");
    run.says("FIRST_LAUNCHED");
    let left = run.launch(&["status:429;retry-after=8"; 14], &[], |tick| {
        asked(vec![
            wait_for_within("asked", YES, 60_000),
            sleep("asked-settled", 500),
            keys("yes", &["Up", "Enter"]),
            wait_for_within("launched", "FIRST_LAUNCHED", 60_000),
            sleep("sent", 1_500),
            text("type-end", end),
            sleep("typed-end", 300),
            keys("end", &["Enter"]),
            wait_for_within("over", over, 20_000),
            post("after", tick),
            sleep("later", 15_000),
        ])
    });
    assert_eq!(left.before_the_first_tick(), 1);
    assert_eq!(left.sent_elsewhere().len(), 1);
    left
}

/// A logout also ends a request that waits to be sent again: it never goes, and the sub-agent ends
/// at once, told why.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_request_that_waits_is_not_sent_after_the_logout() {
    let left = sent_once_before("/logout openai", "logged out from your OpenAI account");
    let got = left.first_got();
    let reason = "consent to send sub-agents to OpenAI has ended";
    assert!(got.contains(reason), "{got}");
}

/// Nor does it go after /clear.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_request_that_waits_is_not_sent_after_clear() {
    sent_once_before("/clear", MODEL);
}

/// A shell that never asks refuses as before, and asks nothing.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn a_shell_that_does_not_ask_still_refuses() {
    let mut run = Run::new().mode("dontAsk");
    run.reviews("toolu_one", "REVIEW_ONE");
    run.says("NOT_LAUNCHED");
    let left = run.launch(&[], &[], |_| {
        asked(vec![wait_for_within("done", "NOT_LAUNCHED", 60_000)])
    });
    assert_eq!(left.sent_elsewhere(), Vec::<Value>::new());
    assert!(left.first_got().contains(UNASKED));
}

/// Print mode, which has nobody to ask, refuses both kinds of sub-agent as before, also while it
/// bypasses permissions.
#[test]
#[ignore = "pseudo-console lane: builds and runs tools/conpty-capture"]
fn print_mode_still_refuses() {
    let script = "export const meta = { name: 'one', description: 'One reviewer' };\n\
                  return await agent('REVIEW_WF', { model: 'openai::gpt-mock' });\n";
    let mut run = Run::new().mode("bypassPermissions");
    run.reviews("toolu_one", "REVIEW_ONE");
    run.calls("toolu_wf", "Workflow", json!({"script": script}));
    run.says("PRINT_DONE");
    run.says("PRINT_NOTED");
    let left = run.launch(&[], &["-p", MAIN], |_| {
        vec![wait_for_within("done", "PRINT_", 60_000), wait_exit("exit")]
    });
    assert_eq!(left.sent_elsewhere(), Vec::<Value>::new());
    assert!(left.first_got().matches(UNANSWERED).count() >= 2);
}
