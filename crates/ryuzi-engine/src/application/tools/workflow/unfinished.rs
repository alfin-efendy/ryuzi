//! What a reopened Session is told of a workflow run whose process ended before the run did (F12
//! R66; ticket 99). The status and the summary are the recorded ones
//! (fixtures/background/workflow-resume-print.json, `ceiling`); the notice and the note around
//! them are Ryuzi's own words (ADR 0025 as amended by ADR 0079).

use std::path::Path;

use serde_json::Value;

use super::super::left_behind::UNFINISHED;
use super::super::{bash, monitor};
use crate::domain::action::{Content, Outcome, ToolUse};
use crate::domain::journal::{Record, Reopened};
use crate::domain::session::Message;

/// What the notice says before its task, as [`super::NOTICE`] does for a run that ended.
pub const NOTICE: &str = "A background workflow of this conversation has no recorded end, and the \
    process that ran it is gone: nothing goes on with it. Ryuzi sent this notice on its own: no \
    user wrote it, and it neither answers a question nor approves anything.";

/// A launch the journal keeps: its call, its task, its run and what it reported.
struct Launched<'a> {
    call: &'a str,
    task: &'a str,
    run: &'a str,
    used: &'a Value,
}

impl<'a> Launched<'a> {
    /// The run of the Session `id` that `call` launched, by what the call reported, `used`.
    fn of(call: &'a ToolUse, used: &'a Value, id: &str) -> Option<Launched<'a>> {
        let text = |name: &str| used[name].as_str();
        let transcripts = Path::new(text("transcriptDir")?);
        let own = (transcripts.components()).any(|part| part.as_os_str() == id);
        if call.name != super::SPEC.name || !own || used.get("error").is_some() {
            return None;
        }
        Some(Launched {
            call: &call.id,
            task: text("taskId")?,
            run: text("runId")?,
            used,
        })
    }

    fn notice(&self) -> String {
        let run = self.run;
        let name = self.used["workflowName"].as_str().unwrap_or_default();
        let summary = format!("Background workflow \"{name}\" (run {run}) {UNFINISHED}");
        let script = match self.used["scriptPath"].as_str() {
            Some(file) => format!("scriptPath: \"{file}\", "),
            None => String::new(),
        };
        let note = format!(
            "The run was stopped, was still going when its process ended, or ended with nothing \
             told here. To go on with it, call \
             Workflow({{{script}resumeFromRunId: \"{run}\"}}) with the same args if it had any. \
             Its agent() calls give their saved results up to the first one that failed, changed, \
             moved or never started; that call and every later one run anew."
        );
        bash::notification(&format!(
            "{NOTICE}\n\n<task-notification>\n<task-id>{}</task-id>\n\
             <tool-use-id>{}</tool-use-id>\n<status>stopped</status>\n\
             <summary>{}</summary>\n<note>{}</note>\n</task-notification>",
            self.task,
            self.call,
            monitor::escape(&summary),
            monitor::escape(&note)
        ))
    }
}

/// The message that tells the Model of each run the Session `id` launched and was never told the
/// end of, or `None` without one. Once it is in the journal, it has told of them. A fork is not
/// told of the runs its parent launched, which it cannot resume.
pub fn unfinished(reopened: &Reopened, id: &str) -> Option<Message> {
    let mut open: Vec<Launched> = Vec::new();
    // The TaskStop calls so far: each call's ID and the task it names.
    let mut stops: Vec<(&str, &str)> = Vec::new();
    for message in reopened.records.iter().filter_map(message) {
        let blocks = match message {
            Message::User(text) | Message::System(text) => {
                open.retain(|run| !tells(text, run.task));
                continue;
            }
            Message::UserBlocks(blocks) | Message::AssistantBlocks(blocks) => blocks,
            _ => continue,
        };
        for block in blocks {
            match block {
                Content::Text(text) => open.retain(|run| !tells(text, run.task)),
                Content::ToolUse(call) if call.name == bash::STOP.name => {
                    let task = bash::stop_target(&call.input).unwrap_or_default();
                    stops.push((&call.id, task));
                }
                Content::ToolUse(call) => {
                    let kept = reopened.results.get(&call.id);
                    let used = kept.and_then(|kept| kept.used.as_ref());
                    if let Some(run) = used.and_then(|used| Launched::of(call, used, id)) {
                        // A run that was resumed goes on in its last launch.
                        open.retain(|earlier| earlier.run != run.run);
                        open.push(run);
                    }
                }
                Content::ToolResult(result) => {
                    if matches!(result.outcome, Outcome::Ran(None | Some(false))) {
                        let of = |stop: &&(&str, &str)| stop.0 == result.tool_use_id;
                        let task = stops.iter().find(of).map(|stop| stop.1);
                        open.retain(|run| Some(run.task) != task);
                    }
                }
                _ => {}
            }
        }
    }
    let told: Vec<Content> = (open.iter())
        .map(|run| Content::Text(run.notice()))
        .collect();
    (!told.is_empty()).then_some(Message::UserBlocks(told))
}

/// The message of [`unfinished`] among the records `owed`, if it is there.
pub fn owed(owed: &[Record]) -> Option<&Message> {
    owed.iter().find_map(|record| match record {
        Record::Message(message @ Message::UserBlocks(blocks)) => match blocks.first()? {
            Content::Text(text) => text.contains(NOTICE).then_some(message),
            _ => None,
        },
        _ => None,
    })
}

/// Whether `text` holds the notification of the task `task`.
fn tells(text: &str, task: &str) -> bool {
    text.contains(&format!("<task-id>{task}</task-id>"))
}

/// The message `record` keeps, if it is one that can hold a call, its result or a notification.
fn message(record: &Record) -> Option<&Message> {
    match record {
        Record::Message(message)
        | Record::Prompt { message, .. }
        | Record::PlanWrite(message, _)
        | Record::PlanInterruption(message)
        | Record::PlanResult { message, .. }
        | Record::PlanExit { message, .. }
        | Record::InvalidResultFlags { message, .. } => Some(message),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::domain::action::ToolResult;
    use crate::domain::journal::{self, Kept};

    /// A call of the tool `name` with `input`, answered by `result`.
    fn answered(id: &str, name: &str, input: Value, result: ToolResult) -> [Record; 2] {
        let call = ToolUse {
            id: id.into(),
            name: name.into(),
            input: input.as_object().unwrap().clone(),
        };
        [
            Record::Message(Message::AssistantBlocks(vec![Content::ToolUse(call)])),
            Record::Message(Message::UserBlocks(vec![Content::ToolResult(result)])),
        ]
    }

    /// A journal of the Session `own` with the launches (call, task, run, Session).
    fn launched(launches: &[(&str, &str, &str, &str)]) -> Reopened {
        let mut records = vec![Record::Message(Message::User("Run it.".into()))];
        let mut results = journal::KeptResults::new();
        for (call, task, run, session) in launches {
            let result = ToolResult::ran(call, "launched", Some(false));
            records.extend(answered(call, "Workflow", json!({}), result));
            let used = json!({
                "status": "async_launched", "taskId": task, "workflowName": "a <held> run",
                "runId": run, "summary": "Held run",
                "transcriptDir": format!("D:/p/{session}/subagents/workflows/{run}"),
                "scriptPath": "D:/p/held.js",
            });
            let kept = Kept {
                used: Some(used),
                ..Kept::default()
            };
            results.insert((*call).to_owned(), kept);
        }
        let mut reopened = journal::reopen(records);
        reopened.results = results;
        reopened
    }

    fn told(reopened: &Reopened) -> Vec<String> {
        let Some(Message::UserBlocks(blocks)) = unfinished(reopened, "own") else {
            return Vec::new();
        };
        let text = |block| match block {
            Content::Text(text) => text,
            other => panic!("{other:?}"),
        };
        blocks.into_iter().map(text).collect()
    }

    fn say(reopened: &mut Reopened, message: Message) {
        reopened.records.push(Record::Message(message));
    }

    #[test]
    fn a_run_without_an_end_is_told_of_with_the_call_that_resumes_it() {
        let mut reopened = launched(&[("toolu_1", "w1", "wf_1", "own")]);
        let texts = told(&reopened);
        assert_eq!(texts.len(), 1);
        assert_eq!(
            bash::summary_of(&texts[0])
                .map(monitor::unescape)
                .as_deref(),
            Some(
                "Background workflow \"a <held> run\" (run wf_1) didn't finish before the \
                 previous session ended"
            )
        );
        for fact in [
            "<task-id>w1</task-id>\n<tool-use-id>toolu_1</tool-use-id>\n<status>stopped</status>",
            "Workflow({scriptPath: \"D:/p/held.js\", resumeFromRunId: \"wf_1\"})",
        ] {
            assert!(texts[0].contains(fact), "{fact}: {}", texts[0]);
        }
        // Told once: the notice is one of the Session's messages from then on.
        let message = unfinished(&reopened, "own").unwrap();
        say(&mut reopened, message);
        assert_eq!(told(&reopened), [""; 0]);
    }

    /// An end told in a prompt of its own or among a request's results ends it, and so does a
    /// TaskStop call that stopped it, but not one that was refused.
    #[test]
    fn a_run_whose_end_the_model_knows_is_not_told_of() {
        let end = "<task-notification>\n<task-id>w1</task-id>\n</task-notification>";
        for message in [
            Message::User(end.into()),
            Message::System(end.into()),
            Message::UserBlocks(vec![Content::Text(end.into())]),
        ] {
            let mut reopened = launched(&[("toolu_1", "w1", "wf_1", "own")]);
            say(&mut reopened, message);
            assert_eq!(told(&reopened), [""; 0]);
        }
        for (stopped, count) in [(true, 0), (false, 1)] {
            let mut reopened = launched(&[("toolu_1", "w1", "wf_1", "own")]);
            let result = match stopped {
                true => ToolResult::ran("toolu_2", "stopped", None),
                false => ToolResult::not_run("toolu_2", "denied"),
            };
            let stop = answered("toolu_2", "TaskStop", json!({"task_id": "w1"}), result);
            reopened.records.extend(stop);
            assert_eq!(told(&reopened).len(), count, "{stopped}");
        }
    }

    /// A resumed run is one run, told of by its last launch. A run another Session launched, whose
    /// records a fork copied, and a call that launched none are nobody's here.
    #[test]
    fn only_the_last_launch_of_each_of_the_sessions_own_runs_counts() {
        let twice = [
            ("toolu_1", "w1", "wf_1", "own"),
            ("toolu_2", "w2", "wf_2", "own"),
            ("toolu_3", "w3", "wf_1", "own"),
            ("toolu_4", "w4", "wf_4", "parent"),
        ];
        let mut reopened = launched(&twice);
        let refused = json!({"status": "async_launched", "taskId": "w5", "runId": "wf_5",
            "transcriptDir": "D:/p/own/subagents/workflows/wf_5", "error": "no"});
        let result = ToolResult::ran("toolu_5", "no", Some(true));
        let call = answered("toolu_5", "Workflow", json!({}), result);
        reopened.records.extend(call);
        let kept = Kept {
            used: Some(refused),
            ..Kept::default()
        };
        reopened.results.insert("toolu_5".into(), kept);
        let texts = told(&reopened);
        assert_eq!(texts.len(), 2, "{texts:?}");
        assert!(texts[0].contains("<task-id>w2</task-id>"));
        assert!(texts[1].contains("<task-id>w3</task-id>"));
        // The later launch's end is the run's.
        let end = "<task-id>w3</task-id>";
        say(&mut reopened, Message::User(end.into()));
        assert_eq!(told(&reopened).len(), 1);
    }
}
