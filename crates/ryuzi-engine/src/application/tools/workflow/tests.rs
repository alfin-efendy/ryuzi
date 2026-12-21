//! The Workflow tool's own rules: its schema, the IDs it gives, a launch on the QuickJS runner
//! and the notification of the run's end (fixtures/background/workflow-inline-print.json).

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;

use super::super::tests::call;
use super::*;
use crate::adapters::output::workflow::QuickJs;

/// A bound for a test that never gets what it waits for, not a measure of anything.
const WATCHDOG: Duration = Duration::from_secs(60);

fn workflow(input: serde_json::Value) -> ToolUse {
    call("toolu_wf43", "Workflow", &input.to_string())
}

fn runner() -> Arc<dyn Runner + Send + Sync> {
    Arc::new(QuickJs::default())
}

/// Launches `input` in `runs` with its output file in `folder`.
fn launched(runs: &mut Runs, input: serde_json::Value) -> Launch {
    let folder = PathBuf::from(r"D:\s\session");
    let output = |task: &str| Ok(PathBuf::from(format!(r"D:\t\tasks\{task}.output")));
    launch(&workflow(input), runner(), runs, Some(&folder), output).unwrap()
}

/// The end of the run `runs` holds, once it came.
fn end_of(runs: &mut Runs) -> End {
    let deadline = Instant::now() + WATCHDOG;
    loop {
        if let Some(end) = runs.next_end() {
            return end;
        }
        assert!(Instant::now() < deadline, "the run did not end");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// `args` is taken as given, whatever its type, and the legacy title and description are taken
/// and ignored (chunk-8d7sd4x9.js, `Fe`).
#[test]
fn the_schema_takes_untyped_args_and_ignores_the_legacy_inputs() {
    let args = json!({"list": [1, "two", {"three": [3, null, true]}], "n": 2});
    let input = input(&workflow(json!({
        "script": "export const meta = { name: 'a', description: 'b' };",
        "args": args,
        "title": "ignored",
        "description": "ignored too",
    })))
    .unwrap();
    assert_eq!(input.args, Some(args));
    let text = input_text(json!({"script": "s", "args": "[1,2]"}));
    assert_eq!(text, Ok(Some(json!("[1,2]"))));
    assert_eq!(
        input_text(json!({"script": "s", "args": 7})),
        Ok(Some(json!(7)))
    );
}

fn input_text(given: serde_json::Value) -> Result<Option<serde_json::Value>, Option<String>> {
    input(&workflow(given)).map(|input| input.args)
}

/// A call that names no script, name or path, or only empty ones, gets the recorded custom
/// issue; a script with a control character an approval cannot show gets the other one, and tab
/// and line feed are not such characters.
#[test]
fn the_schema_refuses_no_script_and_hidden_controls_with_the_recorded_texts() {
    for given in [
        json!({"args": {"a": 1}}),
        json!({"script": ""}),
        json!({"script": "", "name": "", "scriptPath": ""}),
    ] {
        assert_eq!(input_text(given), Err(Some(NO_SCRIPT.into())));
    }
    for control in ['\u{1b}', '\r', '\u{0}', '\u{7f}', '\u{85}', '\u{9f}'] {
        let script = format!("export const meta = {{}};{control}");
        assert_eq!(
            input_text(json!({ "script": script })),
            Err(Some(CONTROL.into())),
            "{control:?}"
        );
    }
    assert!(input_text(json!({"script": "a\tb\nc"})).is_ok());
    assert_eq!(input_text(json!({"script": 1})), Err(None));
    assert_eq!(input_text(json!({"script": "s", "other": 1})), Err(None));
    assert_eq!(
        input_text(json!({"script": "s", "resumeFromRunId": "run"})),
        Err(None)
    );
}

/// The Task ID is w and eight characters of a-z and 0-9; the run ID is wf_ and the first 12
/// characters of a version-4 UUID.
#[test]
fn ids_have_the_recorded_forms() {
    for _ in 0..50 {
        let task = task_id();
        assert_eq!(task.len(), 9);
        assert!(task.starts_with('w'));
        assert!(task[1..]
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()));
        let run = run_id();
        let (head, tail) = run.strip_prefix("wf_").unwrap().split_once('-').unwrap();
        assert_eq!((head.len(), tail.len()), (8, 3));
        assert!(run_id_pattern(&run));
        let hex = |part: &str| {
            part.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        };
        assert!(hex(head) && hex(tail), "{run}");
    }
}

/// A launch answers with the Task and the summary, starts the run, which the run list holds as
/// running, and its end carries the value it returned as JSON, its usage, and the run as
/// completed in the list.
#[test]
fn a_launch_runs_its_script_and_its_end_carries_the_value() {
    let mut runs = Runs::default();
    let launch = launched(
        &mut runs,
        json!({
            "script": "export const meta = { name: 'echo', description: 'Echo the args', title: 'Echo' };\n\
                       await new Promise((done) => setTimeout(done, 10));\n\
                       return { got: args };",
            "args": {"a": [1, {"b": null}]},
        }),
    );
    assert!(!launch.error);
    let record = &launch.record;
    let task = record["taskId"].as_str().unwrap();
    let run = record["runId"].as_str().unwrap().to_owned();
    assert_eq!(record["status"], "async_launched");
    assert_eq!(record["taskType"], "local_workflow");
    assert_eq!(record["workflowName"], "echo");
    assert_eq!(record["summary"], "Echo the args");
    let folder = format!(r"D:\s\session\subagents\workflows\{run}");
    assert_eq!(record["transcriptDir"], folder.as_str());
    for fact in [task, "Echo the args", folder.as_str()] {
        assert!(launch.text.contains(fact), "{fact}");
    }
    let listed = &runs.list()[0];
    assert_eq!(
        (listed.id.as_str(), listed.task.as_str()),
        (run.as_str(), task)
    );
    assert_eq!(
        (listed.title.as_str(), listed.state),
        ("Echo", State::Running)
    );
    assert!(runs.running());
    let end = end_of(&mut runs);
    assert!(end.completed);
    assert_eq!(end.summary, "Dynamic workflow \"Echo the args\" completed");
    let notice = &end.notice;
    assert!(notice.starts_with(&format!("{NOTICE}\n\n<task-notification>\n")));
    assert!(notice.contains(&format!("<task-id>{task}</task-id>\n<tool-use-id>toolu_wf43</tool-use-id>\n<output-file>D:\\t\\tasks\\{task}.output</output-file>\n<status>completed</status>\n")));
    assert!(notice.contains("\n<result>{\"got\":{\"a\":[1,{\"b\":null}]}}</result>\n<usage><agent_count>0</agent_count>"));
    assert!(notice.ends_with("</duration_ms></usage>\n</task-notification>"));
    assert_eq!(runs.list()[0].state, State::Completed);
    assert!(!runs.running());
}

/// A script that throws fails its run: the summary names what it threw, escaped, the recovery
/// note names the transcript folder, and no result is told.
#[test]
fn a_thrown_error_fails_the_run() {
    let mut runs = Runs::default();
    launched(
        &mut runs,
        json!({"script": "export const meta = { name: 't', description: 'Throw <it>' };\nthrow new Error('boom & more');"}),
    );
    let end = end_of(&mut runs);
    assert!(!end.completed);
    assert!(
        end.summary
            .starts_with("Dynamic workflow \"Throw <it>\" failed: Error: boom & more"),
        "{}",
        end.summary
    );
    let notice = &end.notice;
    assert!(notice
        .contains("<summary>Dynamic workflow \"Throw &lt;it&gt;\" failed: Error: boom &amp; more"));
    assert!(notice.contains("<status>failed</status>"));
    assert!(!notice.contains("<result>"));
    assert!(notice.contains(
        "<recovery>Transcripts of the run's agents: D:\\s\\session\\subagents\\workflows\\wf_"
    ));
    assert_eq!(runs.list()[0].state, State::Failed);
}

/// agent() and workflow() calls fail with an error the script can catch until their tickets are
/// built: each callback answers at once.
#[test]
fn agent_and_workflow_calls_fail_at_once_and_can_be_caught() {
    let mut runs = Runs::default();
    launched(
        &mut runs,
        json!({"script": "export const meta = { name: 'c', description: 'Catch' };\n\
               const said = [];\n\
               try { await agent('x'); } catch (error) { said.push(error.message); }\n\
               try { await workflow('y'); } catch (error) { said.push(error.message); }\n\
               return said;"}),
    );
    let end = end_of(&mut runs);
    let expected = json!([NO_AGENTS, NO_CHILDREN]).to_string();
    assert!(
        end.notice.contains(&format!("<result>{expected}</result>")),
        "{}",
        end.notice
    );
}

/// A script that does not compile is answered with the recorded first line and the failure, as
/// an error, and starts no run: the run list stays empty.
#[test]
fn a_script_that_does_not_compile_starts_no_run() {
    let mut runs = Runs::default();
    let launch = launched(
        &mut runs,
        json!({"script": "export const meta = { name: 'r', description: 'Reserved' };\nconst __wRg$x = 1;\nreturn __wRg$x;"}),
    );
    assert!(launch.error);
    assert!(launch
        .text
        .starts_with(&format!("{NOT_LAUNCHED}\nSyntaxError: ")));
    let error = launch.record["error"].as_str().unwrap();
    assert!(launch.text.ends_with(error));
    assert!(launch.record.get("transcriptDir").is_none());
    assert!(runs.list().is_empty());
    assert!(!runs.running());
}

/// A run's value is told up to 8,000 UTF-16 code units of its escaped JSON, the rest counted in
/// a note (chunk-j66yfj5v.js, `Aoa`).
#[test]
fn a_long_result_is_cut_at_eight_thousand_units() {
    let short = "x".repeat(RESULT_UNITS);
    assert_eq!(result(&short), short);
    let long = format!("{short}<é");
    let told = result(&long);
    assert_eq!(
        told,
        format!("{short}\n… (5 more characters of the result are not shown)")
    );
}

/// The inputs later tickets build are refused at validation with Ryuzi's own words.
#[test]
fn names_files_and_resume_are_refused_until_built() {
    let runner = QuickJs::default();
    let check = |given| validate(&input(&workflow(given)).unwrap(), &runner).map(|_| ());
    assert_eq!(
        check(json!({"name": "deep-research"})),
        Err(NO_NAMES.into())
    );
    assert_eq!(check(json!({"scriptPath": "a.js"})), Err(NO_FILES.into()));
    assert_eq!(
        check(json!({"script": "s", "resumeFromRunId": "wf_12345678-abc"})),
        Err(NO_RESUME.into())
    );
}
