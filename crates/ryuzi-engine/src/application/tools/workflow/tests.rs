//! The Workflow tool's own rules: its schema, the IDs it gives, a launch on the QuickJS runner
//! and the notification of the run's end (fixtures/background/workflow-inline-print.json).

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use super::super::tests::call;
use super::*;
use crate::adapters::output::workflow::QuickJs;
use crate::application::workflow::lookup::{self, Definition};

mod files;
mod resume;
mod stop;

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
    launched_with(runs, input, Catalog::default())
}

/// Launches `input` in `runs`, its names and its children's found in `catalog`.
fn launched_with(runs: &mut Runs, input: serde_json::Value, catalog: Catalog) -> Launch {
    let folder = PathBuf::from(r"D:\s\session");
    let output = |task: &str| Ok(PathBuf::from(format!(r"D:\t\tasks\{task}.output")));
    launch(
        &workflow(input),
        runner(),
        runs,
        Some(&folder),
        None,
        output,
        catalog,
    )
    .unwrap()
}

/// A project definition of `name` whose script's body is `body`.
fn defined(name: &str, body: &str) -> Definition {
    Definition {
        source: lookup::Source::Project,
        name: name.to_owned(),
        description: format!("Marker {name}"),
        script: format!(
            "export const meta = {{ name: '{name}', description: 'Marker {name}' }};\n{body}"
        ),
        file: None,
    }
}

/// `definitions` as found in one project folder.
fn found(definitions: Vec<Definition>) -> Found {
    Found {
        user: Vec::new(),
        projects: vec![definitions],
    }
}

/// The catalog of `definitions`, all in one project folder.
fn named(definitions: Vec<Definition>) -> Catalog {
    catalog(found(definitions), Vec::new(), &QuickJs::default())
}

/// The `<result>` of a notice.
fn told(notice: &str) -> &str {
    let (_, rest) = notice.split_once("<result>").expect(notice);
    rest.split_once("</result>").unwrap().0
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
    for id in ["run", "wf_abc", "wf_ABCDEFGH-123"] {
        assert_eq!(
            input_text(json!({"script": "s", "resumeFromRunId": id})),
            Err(Some(MALFORMED_RUN.into())),
            "{id}"
        );
    }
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
    let folder = PathBuf::from(r"D:\s\session")
        .join("subagents")
        .join("workflows")
        .join(&run)
        .display()
        .to_string();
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
    assert!(notice.contains(&format!(
        "<recovery>Transcripts of the run's agents: {}",
        PathBuf::from(r"D:\s\session")
            .join("subagents")
            .join("workflows")
            .join("wf_")
            .display()
    )));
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
               try { await agent('x'); } catch (error) { said.push(error instanceof Error && error.message); }\n\
               try { await workflow('y'); } catch (error) { said.push(error instanceof Error && error.message); }\n\
               return said;"}),
    );
    let end = end_of(&mut runs);
    let missing = "workflow('y'): no workflow with that name. Available: (none)";
    let expected = json!([NO_AGENTS, missing]).to_string();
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

/// A run that cannot be resumed is refused at validation with why, and so is a script file
/// where the client has no file system; a name no workflow has, with the
/// recorded text and the names there are, the bundled ones first (workflow-names-print.json,
/// n-repo-trusted).
#[test]
fn a_script_file_without_files_a_busy_run_and_an_unknown_name_are_refused() {
    let runner = QuickJs::default();
    let catalog = named(vec![
        defined("marker", "return 1;"),
        defined("broken", "return (;"),
    ]);
    let check = |given| {
        validate(
            &input(&workflow(given)).unwrap(),
            &runner,
            &catalog,
            None,
            None,
        )
        .map(|_| ())
    };
    assert_eq!(
        check(json!({"name": "nope"})),
        Err("Workflow \"nope\" not found. Available: deep-research, broken, marker".into())
    );
    assert_eq!(
        validate(
            &input(&workflow(json!({"name": "x"}))).unwrap(),
            &runner,
            &Catalog::default(),
            None,
            None
        )
        .map(|_| ()),
        Err("Workflow \"x\" not found. Available: (none)".into())
    );
    assert_eq!(check(json!({"scriptPath": "a.js"})), Err(NO_FILES.into()));
    let resume = input(&workflow(
        json!({"script": "s", "resumeFromRunId": "wf_12345678-abc"}),
    ));
    let busy = Some("busy".to_owned());
    let refused = validate(&resume.unwrap(), &runner, &catalog, None, busy);
    assert_eq!(refused.map(|_| ()), Err("busy".into()));
}

/// A named workflow's file is validated when it is called: a body that does not parse is an
/// invalid script, a control character an approval cannot show is refused with the recorded first
/// sentence (code 17), and a clock read passes, as only an inline script is checked for one
/// (workflow-names-print.json, n-repo-trusted: broken, ctl and random). Beside an inline script,
/// the inline one is validated, for the clock too.
#[test]
fn a_named_file_is_validated_at_the_call() {
    let runner = QuickJs::default();
    let catalog = named(vec![
        defined("broken", "return (;\n"),
        defined("ctl", "return 'a\u{1b}b';\n"),
        defined(
            "random",
            "return Math.random() < 2 ? 'random-ran' : 'no';\n",
        ),
    ]);
    let check = |given| {
        validate(
            &input(&workflow(given)).unwrap(),
            &runner,
            &catalog,
            None,
            None,
        )
        .map(|_| ())
    };
    let broken = check(json!({"name": "broken"})).unwrap_err();
    assert!(broken.starts_with(validation::INVALID), "{broken}");
    let control = check(json!({"name": "ctl"})).unwrap_err();
    assert!(
        control.starts_with(
            "The file of workflow \"ctl\" contains a control character that an approval \
             prompt cannot show"
        ),
        "{control}"
    );
    assert_eq!(check(json!({"name": "random"})), Ok(()));
    let inline = json!({"name": "random", "script": "export const meta = {name:'i', description:'d'};\nreturn Date.now();"});
    let clock = check(inline).unwrap_err();
    assert!(
        clock.starts_with("Workflow scripts must be deterministic: "),
        "{clock}"
    );
}

/// A call by name runs its definition's script, also beside an inline script of another name
/// (workflow-names-print.json, p-name-allow, p-mismatch-rule and p-mismatch-whole): the run's
/// summary and name are the definition's, and its value is the definition's marker.
#[test]
fn a_name_runs_its_definition_even_beside_an_inline_script() {
    for input in [
        json!({"name": "marker"}),
        json!({"name": "marker", "script": "export const meta = { name: 'inline-other', description: 'Marker inline-other' };\nreturn 'inline-marker';\n"}),
    ] {
        let mut runs = Runs::default();
        let catalog = named(vec![defined("marker", "return 'named-marker';\n")]);
        let launch = launched_with(&mut runs, input.clone(), catalog);
        assert!(!launch.error, "{input}");
        assert_eq!(launch.record["workflowName"], "marker");
        assert_eq!(launch.record["summary"], "Marker marker");
        let end = end_of(&mut runs);
        assert!(end.completed);
        assert_eq!(told(&end.notice), "\"named-marker\"");
    }
}

/// A call by name gives its definition's script the call's `args`, as an inline one gets them.
#[test]
fn a_named_script_gets_the_calls_arguments() {
    let mut runs = Runs::default();
    let catalog = named(vec![defined("echo", "return { got: args };\n")]);
    let input = json!({"name": "echo", "args": {"files": ["a.rs"], "n": 2}});
    launched_with(&mut runs, input, catalog);
    let value: Value = serde_json::from_str(told(&end_of(&mut runs).notice)).unwrap();
    assert_eq!(value, json!({"got": {"files": ["a.rs"], "n": 2}}));
}

/// The script that runs is the one the permission check validated and somebody allowed, also
/// when its file was edited before the answer: the comparator's check hands the call its
/// definition's script (chunk-8d7sd4x9.js, `checkPermissions`: `updatedInput`). So are the
/// children the script names.
#[test]
fn a_launch_runs_the_script_its_check_allowed() {
    use super::super::tests::{answering, reply, run_turn, Memory};
    use super::super::{Answer, Cancel, Content, Message, Policy};

    let files = |marker: &str| {
        let flow = format!("return ['{marker}', await workflow('child')];\n");
        found(vec![
            defined("flow", &flow),
            defined("child", &format!("return '{marker}-child';\n")),
        ])
    };
    let mut memory = Memory::default();
    memory.workflows = true;
    memory.named = files("allowed").into();
    memory.edited = Some(files("edited")).into();
    let mut actions = answering(Policy::default(), &mut memory);
    let call = workflow(json!({"name": "flow"}));
    let mut replies = vec![
        reply(vec![Content::Text("Done".into())], "end_turn"),
        reply(vec![Content::ToolUse(call)], "tool_use"),
    ];
    let mut asked = 0;
    run_turn(
        &mut actions,
        &[Message::User("Run the workflow.".into())],
        &mut |_| Ok(replies.pop().unwrap()),
        &mut |_, _| {
            asked += 1;
            Answer::Yes
        },
        &mut |_| {},
        &Cancel::default(),
        &mut |_| Ok(()),
    )
    .unwrap();
    assert_eq!(asked, 1);
    // The script can end before the Turn does, which then takes its end up: the Actions hold it
    // either way.
    let deadline = Instant::now() + WATCHDOG;
    let end = loop {
        if let Some(end) = actions.notification() {
            break end;
        }
        assert!(Instant::now() < deadline, "the run did not end");
        std::thread::yield_now();
    };
    let value: Value = serde_json::from_str(told(&end.notice)).unwrap();
    assert_eq!(value, json!(["allowed", "allowed-child"]));
}

/// The end of a run that comes while the Turn still calls tools is told in that Turn: after a
/// later call's result, as a message of role system, and at the earliest in the request after the
/// one that carried its own launch's result, even for a run that ended by then. The end of a run
/// the Turn's last call launched is left for a Turn of its own (workflow-names-print.json,
/// n-repo-trusted: the notifications' `request` and `role` beside the tool results' requests).
#[test]
fn an_end_is_told_in_the_running_turn_after_a_later_result() {
    use super::super::tests::{places, reply, run_turn, Memory};
    use super::super::{Actions, Answer, Cancel, Content, Message, Policy, Rule, Source};
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    static ENDED: AtomicUsize = AtomicUsize::new(0);
    let mut memory = Memory::default();
    memory.workflows = true;
    memory.named = found(vec![defined("marker", "return 1;\n")]).into();
    let mut policy = Policy::default();
    policy.allow(Rule::parse("Workflow").unwrap(), Source::Local);
    let mut actions = Actions::new(policy, places(), &mut memory);
    actions.workflows.on_end = || {
        ENDED.fetch_add(1, SeqCst);
    };
    let launch = |id: &str| {
        let call = call(id, "Workflow", r#"{"name":"marker"}"#);
        reply(vec![Content::ToolUse(call)], "tool_use")
    };
    let mut replies = vec![
        reply(vec![Content::Text("Done".into())], "end_turn"),
        launch("w2"),
        launch("w1"),
    ];
    let mut requests = Vec::new();
    let mut launched = 0;
    run_turn(
        &mut actions,
        &[Message::User("Run the workflows.".into())],
        &mut |messages| {
            requests.push(messages.to_vec());
            Ok(replies.pop().unwrap())
        },
        &mut |_, _| Answer::Unanswerable,
        &mut |_| {},
        &Cancel::default(),
        &mut |message| {
            // Each run has ended before the request after its launch is made.
            if matches!(message, Message::UserBlocks(_)) {
                launched += 1;
                let since = Instant::now();
                while ENDED.load(SeqCst) < launched {
                    assert!(since.elapsed() < WATCHDOG, "run {launched} did not end");
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            Ok(())
        },
    )
    .unwrap();
    /// The calls of the runs whose ends `request` tells.
    fn ends(request: &[Message]) -> Vec<&str> {
        (request.iter())
            .filter_map(|message| match message {
                Message::System(text) => text.split_once("<tool-use-id>"),
                _ => None,
            })
            .map(|(_, rest)| rest.split_once("</tool-use-id>").unwrap().0)
            .collect()
    }
    let told: Vec<Vec<&str>> = requests.iter().map(|request| ends(request)).collect();
    assert_eq!(told, [vec![], vec![], vec!["w1"]]);
    let [.., before, last] = requests[2].as_slice() else {
        panic!("{:?}", requests[2]);
    };
    assert!(matches!(before, Message::UserBlocks(_)), "{before:?}");
    assert!(matches!(last, Message::System(_)), "{last:?}");
    assert!(actions.awaits_workflow());
    let own = actions.notification_batch();
    let own: Vec<&str> = own.iter().map(|told| told.ended.call.as_str()).collect();
    assert_eq!(own, ["w2"]);
    assert!(!actions.awaits_workflow());
}

/// One level of child workflows (workflow-names-print.json, c-child): a child returns its value
/// to the parent with the arguments it was given; an unknown name rejects with the recorded text
/// and the names there are; a child's own workflow() call rejects, caught there or passed on as
/// the child's error; a named workflow run at the top level may call a child.
#[test]
fn a_script_runs_named_children_one_level_deep() {
    let children = || {
        named(vec![
            defined(
                "child-a",
                "log('child says');\nphase('Child phase');\nreturn { child: args };\n",
            ),
            defined(
                "deep",
                "try { await workflow('child-a', { from: 'deep' }); return 'nested-ran'; }\n\
                 catch (e) { return 'nested-refused: ' + e.message; }\n",
            ),
            defined("deep-throw", "return await workflow('child-a');\n"),
        ])
    };
    let parent = "export const meta = { name: 'parent', description: 'Run children' };\n\
                  phase('Parent phase');\n\
                  const a = await workflow('child-a', { n: 1 });\n\
                  let unknown;\n\
                  try { await workflow('nope'); unknown = 'ran'; } catch (e) { unknown = e.message; }\n\
                  let deep;\n\
                  try { deep = await workflow('deep'); } catch (e) { deep = 'threw: ' + e.message; }\n\
                  let deepThrow;\n\
                  try { deepThrow = await workflow('deep-throw'); } catch (e) { deepThrow = 'threw: ' + e.message; }\n\
                  return { a, unknown, deep, deepThrow };\n";
    let mut runs = Runs::default();
    launched_with(&mut runs, json!({"script": parent}), children());
    let end = end_of(&mut runs);
    assert!(end.completed, "{}", end.notice);
    let value: Value = serde_json::from_str(told(&end.notice)).unwrap();
    assert_eq!(value["a"], json!({"child": {"n": 1}}));
    assert_eq!(
        value["unknown"],
        "workflow('nope'): no workflow with that name. Available: deep-research, child-a, deep, \
         deep-throw"
    );
    for (key, start) in [("deep", "nested-refused: "), ("deepThrow", "threw: ")] {
        let text = value[key].as_str().unwrap();
        assert!(text.starts_with(start), "{key}: {text}");
        for fact in ["workflow()", "child workflow", "one level"] {
            assert!(text.contains(fact), "{key}: {fact:?} in {text}");
        }
    }
    let mut runs = Runs::default();
    launched_with(&mut runs, json!({"name": "deep"}), children());
    let end = end_of(&mut runs);
    assert_eq!(told(&end.notice), "\"nested-ran\"");
}

/// A child whose file does not pass validation or compilation rejects the call, naming the
/// child, as the comparator's errors start (chunk-dy1shxyf.js `Zr` and `As`).
#[test]
fn a_child_that_does_not_validate_or_compile_rejects_the_call() {
    let catalog = named(vec![
        defined("broken", "return (;\n"),
        defined("reserved", "const __wRg$x = 1;\nreturn __wRg$x;\n"),
    ]);
    let runner = QuickJs::default();
    let reference = |name: &str| Reference::Name(name.into());
    let broken = child(&catalog, &runner, None, &reference("broken")).unwrap_err();
    assert!(broken.starts_with("workflow('broken'): "), "{broken}");
    assert!(!broken.contains(validation::INVALID), "{broken}");
    let reserved = child(&catalog, &runner, None, &reference("reserved")).unwrap_err();
    assert!(
        reserved.starts_with("workflow('reserved'): SyntaxError: "),
        "{reserved}"
    );
    let script = Reference::ScriptPath("a.js".into());
    let path = child(&catalog, &runner, None, &script).unwrap_err();
    assert_eq!(
        path,
        format!("workflow({{scriptPath: 'a.js'}}): {NO_FILES}")
    );
}

#[test]
fn the_inline_schema_counts_utf16_units_before_validation() {
    let at = "🚀".repeat(SCRIPT_BYTES / 2);
    assert!(input_text(json!({"script": at})).is_ok());
    assert_eq!(input_text(json!({"script": format!("{at}x")})), Err(None));
}

/// A pending callback need never supply its answer. The Session must be able to stop
/// and join the script worker itself, including while a timer is pending.
#[test]
fn the_session_joins_the_script_thread_without_waiting_for_an_agent_answer() {
    struct Pending(Sender<(thread::ThreadId, Answer)>);
    impl Callbacks for Pending {
        fn agent(&self, _: AgentCall, answer: Answer) {
            self.0.send((thread::current().id(), answer)).unwrap();
        }
        fn child(&self, _: &Reference, _: Resolution) {
            unreachable!()
        }
        fn progress(&self, _: Progress) {}
        fn spent(&self) -> u64 {
            0
        }
    }
    let (send, receive) = mpsc::channel();
    let runner = runner();
    let host = Globals::new(
        Arc::new(Pending(send)),
        runner.clone(),
        Arc::new(Wall::default()),
        None,
    );
    let script = "export const meta = {name:'held', description:'Held'};\n\
                  setTimeout(() => {}, 2147483647); await agent('wait');";
    let validated = validation::validate(script, Origin::Inline, runner.as_ref()).unwrap();
    let run = new_run(&validated, "held", PathBuf::new(), None, None);
    let mut runs = Runs::default();
    runs.launch(runner, host, &validated, None, run).unwrap();
    let (worker, answer) = receive.recv_timeout(WATCHDOG).unwrap();
    let joined = runs.list()[0].thread.as_ref().unwrap().thread().id();
    runs.stop();
    assert_eq!(joined, worker);
    assert!(runs.list().is_empty());
    answer.value(None);
    assert!(runs.next_end().is_none());
}

#[test]
fn leaving_a_session_discards_running_and_finished_workflows_and_their_notifications() {
    use super::super::tests::{places, Memory};
    use super::super::{Actions, Policy};

    let mut memory = Memory::default();
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    for body in [
        "return 1;",
        "while (true) {}",
        "await new Promise(done => setTimeout(done, 2147483647));",
    ] {
        let script = format!("export const meta = {{name:'a', description:'A'}};\n{body}");
        assert!(!launched(&mut actions.workflows, json!({"script": script})).error);
    }
    assert!(end_of(&mut actions.workflows).completed);
    assert_eq!(actions.workflow_runs().len(), 3);
    assert!(actions.running());
    // No further Turn picks up a stopped run.
    actions.leave_session();
    assert!(!actions.running());
    assert!(actions.workflow_runs().is_empty());
    assert!(actions.notification().is_none());
}

/// The wait can poll before any Turn has taken up the ends. Completions already in the
/// channel are waiting together too (chunk-7pst6nva.js, p1l).
#[test]
fn workflow_ends_already_in_the_channel_share_one_notification_turn() {
    use super::super::tests::{places, Memory};
    use super::super::{Actions, Policy};

    let mut memory = Memory::default();
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    for name in ["first", "second"] {
        let script =
            format!("export const meta = {{name:'{name}', description:'Quick'}}; return 1;");
        assert!(!launched(&mut actions.workflows, json!({"script": script})).error);
    }
    let deadline = Instant::now() + WATCHDOG;
    for run in actions.workflow_runs() {
        while !run.thread.as_ref().unwrap().is_finished() {
            assert!(Instant::now() < deadline);
            thread::yield_now();
        }
    }
    assert_eq!(actions.waiting_notifications(), 2);
    assert_eq!(actions.waiting_notifications(), 2, "counted, not taken");
    let batch = actions.notification_batch();
    assert_eq!(batch.len(), 2);
    assert_ne!(batch[0].ended.task.id, batch[1].ended.task.id);
    assert_eq!(actions.waiting_notifications(), 0);
    assert!(actions.notification_batch().is_empty());
    assert!(actions.stop_workflows().is_empty());
    assert!(actions
        .workflow_runs()
        .iter()
        .all(|r| r.state == State::Completed));
}

/// Print mode's wait ceiling counts a running workflow as it counts a monitor or a sub-agent,
/// and stops it with them: the reference sweeps every running task but a script's once the
/// ceiling passed (chunk-jweyq8hm.js, `Hv.park`: `jwe`, `oWe`, `vD`), and lists it as `workflow`
/// (`I$a`). A stopped run's end is never told. Settled from the source, not recorded.
#[test]
fn the_wait_ceiling_counts_a_running_workflow_and_stops_it() {
    use super::super::tests::{monitor, places, start_monitor, Memory};
    use super::super::{Actions, Policy};

    let mut memory = Memory::default();
    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
    let held = "export const meta = {name:'held', description:'Held run'};
                await new Promise(done => setTimeout(done, 2147483647));";
    assert!(!launched(&mut actions.workflows, json!({"script": held})).error);
    assert!(actions.wait_ceiling_applies(), "a workflow alone");
    start_monitor(&mut actions, &monitor("m1", "echo hi"), 0, 10_000.0);
    assert!(actions.wait_ceiling_applies(), "with a monitor");
    let quick = "export const meta = {name:'quick', description:'Quick'};
return 1;";
    assert!(!launched(&mut actions.workflows, json!({"script": quick})).error);

    let stopped = actions.stop_workflows();
    let described: Vec<&str> = (stopped.iter())
        .map(|task| task.shell.description.as_str())
        .collect();
    // The quick run may have ended by now: still running until its end is taken up, it is
    // stopped with the other one.
    assert_eq!(described, ["Held run", "Quick"]);
    assert!(stopped.iter().all(|task| task.launched.is_none()));
    let states: Vec<State> = actions
        .workflow_runs()
        .iter()
        .map(|run| run.state)
        .collect();
    assert_eq!(states, [State::Stopped, State::Stopped]);
    assert!(
        actions.stop_workflows().is_empty(),
        "each run is stopped once"
    );
    assert!(!actions.awaits_workflow());
    assert!(actions.wait_ceiling_applies(), "the monitor is left");
    assert!(actions.workflows.next_end().is_none(), "no end is told");
}

/// Print mode and the shell alike offer Workflow where the build runs scripts
/// (fixtures/background/workflow-shell-120x40.json; ticket 53).
#[test]
fn workflow_needs_a_runner_in_print_mode_and_in_the_shell() {
    use super::super::tests::{places, Memory};
    use super::super::{Actions, ClientCapabilities, Entrypoint, Policy};

    let mut memory = Memory::default();
    let offered = |actions: &Actions<&mut Memory>| {
        actions.offered().iter().any(|tool| tool.name == "Workflow")
    };
    fn shell(actions: Actions<&mut Memory>) -> Actions<&mut Memory> {
        actions.for_client(ClientCapabilities::all(), Entrypoint::Shell)
    }
    assert!(!offered(&Actions::new(
        Policy::default(),
        places(),
        &mut memory
    )));
    assert!(!offered(&shell(Actions::new(
        Policy::default(),
        places(),
        &mut memory
    ))));
    memory.workflows = true;
    let actions = Actions::new(Policy::default(), places(), &mut memory);
    assert!(offered(&actions));
    assert!(offered(&shell(actions)));
}

/// Count actual runs as well as the requests and denials. Even a compilation failure
/// names a Task in the stream, but the Session must never own one for that call.
#[test]
fn only_an_approved_valid_script_adds_a_run_to_the_session() {
    use super::super::tests::{places, reply, run_turn, Memory};
    use super::super::{Actions, Answer, Cancel, Content, Message, Policy, Rule, Source};
    use crate::domain::permission::Kind;

    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/background/workflow-inline-print.json"
    ))
    .unwrap();
    for case in recorded["cases"].as_array().unwrap() {
        let name = case["case"].as_str().unwrap();
        let mut policy = Policy::default();
        for kind in [Kind::Allow, Kind::Ask, Kind::Deny] {
            let rules = &case["localSettings"]["permissions"][kind.name()];
            for rule in rules.as_array().into_iter().flatten() {
                policy.add(
                    kind,
                    Rule::parse(rule.as_str().unwrap()).unwrap(),
                    Source::Local,
                );
            }
        }
        let mut memory = Memory::default();
        memory.workflows = true;
        let mut actions = Actions::new(policy, places(), &mut memory);
        let call = workflow(case["queuedToolUse"]["input"].clone());
        let mut replies = vec![
            reply(vec![Content::Text("Done".into())], "end_turn"),
            reply(vec![Content::ToolUse(call)], "tool_use"),
        ];
        let turn = run_turn(
            &mut actions,
            &[Message::User("Run the workflow.".into())],
            &mut |_| Ok(replies.pop().unwrap()),
            &mut |_, _| Answer::Unanswerable,
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert!(replies.is_empty(), "{name}");
        let expected = &case["expect"];
        let denials = expected["resultRecords"][0]["permission_denials"]
            .as_array()
            .unwrap();
        assert_eq!(turn.denials.len(), denials.len(), "{name}");
        let launched = expected["taskRecords"]
            .as_array()
            .unwrap()
            .iter()
            .any(|record| record["subtype"] == "task_started");
        assert_eq!(
            actions.workflow_runs().len(),
            usize::from(launched),
            "{name}"
        );
    }
}

/// The permission cases of fixtures/background/workflow-names-print.json, replayed on the
/// Actions with the case's rules and workflow files: each refused call lists one denial and
/// starts no run, and each allowed call starts one, as recorded.
#[test]
fn the_rules_for_a_name_decide_its_run_as_recorded() {
    use super::super::tests::{places, reply, run_turn, Memory};
    use super::super::{Actions, Answer, Cancel, Content, Message, Policy, Rule, Source};
    use crate::domain::permission::Kind;

    let recorded: Value = serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/background/workflow-names-print.json"
    ))
    .unwrap();
    let cases = recorded["cases"].as_array().unwrap();
    let permission = cases
        .iter()
        .filter(|case| case["case"].as_str().unwrap().starts_with("p-"));
    let mut replayed = 0;
    for case in permission {
        let name = case["case"].as_str().unwrap();
        let mut policy = Policy::default();
        for kind in [Kind::Allow, Kind::Ask, Kind::Deny] {
            let rules = &case["localSettings"]["permissions"][kind.name()];
            for rule in rules.as_array().into_iter().flatten() {
                let rule = Rule::parse(rule.as_str().unwrap()).unwrap();
                policy.add(kind, rule, Source::Local);
            }
        }
        let files = case["files"].as_array().unwrap();
        let definitions = files
            .iter()
            .map(|file| file["text"].as_str().unwrap())
            .map(|script| {
                let meta = validation::read(script).unwrap();
                Definition {
                    source: lookup::Source::Project,
                    name: meta.name,
                    description: meta.description,
                    script: script.to_owned(),
                    file: None,
                }
            })
            .collect();
        let mut memory = Memory::default();
        memory.workflows = true;
        memory.named = found(definitions).into();
        let mut actions = Actions::new(policy, places(), &mut memory);
        let queued = &case["queuedToolUses"][0];
        let call = call(
            queued["id"].as_str().unwrap(),
            "Workflow",
            &queued["input"].to_string(),
        );
        let mut replies = vec![
            reply(vec![Content::Text("Done".into())], "end_turn"),
            reply(vec![Content::ToolUse(call)], "tool_use"),
        ];
        let turn = run_turn(
            &mut actions,
            &[Message::User("Run the workflows.".into())],
            &mut |_| Ok(replies.pop().unwrap()),
            &mut |_, _| Answer::Unanswerable,
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let expected = &case["expect"];
        let denials = expected["resultRecords"][0]["permission_denials"]
            .as_array()
            .unwrap();
        assert_eq!(turn.denials.len(), denials.len(), "{name}");
        let notified = expected["notifications"].as_array().unwrap().len();
        assert_eq!(actions.workflow_runs().len(), notified, "{name}");
        replayed += 1;
    }
    assert_eq!(replayed, 10);
}

/// A run whose engine thread cannot start is no run: the Client is not left with its watch,
/// which would show it running for good, though it takes the watches up at any moment.
#[test]
fn a_run_that_cannot_start_leaves_no_watch() {
    struct NoThread(QuickJs, Launched);
    impl Runner for NoThread {
        fn start(
            &self,
            _script: Script,
            _host: Box<dyn crate::application::workflow::Host>,
            _stop: Stop,
            _ended: Box<dyn FnOnce(Outcome) + Send>,
        ) -> std::io::Result<JoinHandle<()>> {
            if let Ok(watches) = self.1.try_lock() {
                assert!(
                    watches.is_empty(),
                    "the Client can take up a run that never starts"
                );
            }
            Err(std::io::Error::other("no thread"))
        }

        fn run(
            &self,
            script: &Script,
            host: Box<dyn crate::application::workflow::Host>,
            stop: &Stop,
        ) -> Outcome {
            self.0.run(script, host, stop)
        }

        fn check(&self, body: &str) -> Result<(), crate::application::workflow::Diagnostic> {
            self.0.check(body)
        }
    }

    let mut runs = Runs::default();
    let script = "export const meta = { name: 'a', description: 'b' };
return 1;";
    let failed = launch(
        &workflow(json!({ "script": script })),
        Arc::new(NoThread(QuickJs::default(), runs.launched.clone())),
        &mut runs,
        None,
        None,
        |task| Ok(PathBuf::from(format!("{task}.output"))),
        Catalog::default(),
    );
    assert_eq!(failed.err().as_deref(), Some("no thread"));
    assert!(runs.list().is_empty());
    assert!(lock(&runs.launched).is_empty());

    launched(&mut runs, json!({ "script": script }));
    assert_eq!(lock(&runs.launched).len(), 1);
}
