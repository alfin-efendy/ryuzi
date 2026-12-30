//! Encode durable tool results and their decision metadata.

use serde_json::{json, Map, Value};

use crate::application::session::{Refused, SkillDecision, ToolRecord};
use crate::domain::action::Content;
use crate::domain::journal::{PlanDecision, PlanReview};
use crate::domain::permission::Source;

/// The toolUseResult of a call the user refused or stopped.
pub(super) const REJECTED_USE: &str = "User rejected tool use";

/// The name of the settings a rule came from.
fn rule_source(source: Source) -> &'static str {
    match source {
        Source::User => "userSettings",
        Source::Project => "projectSettings",
        Source::Local => "localSettings",
        Source::CliArg => "cliArg",
        Source::Session => "session",
        Source::Command => "command",
    }
}

/// The settings [`rule_source`] names `name`.
pub(super) fn rule_source_from(name: &str) -> Option<Source> {
    let sources = [
        Source::User,
        Source::Project,
        Source::Local,
        Source::CliArg,
        Source::Session,
        Source::Command,
    ];
    (sources.into_iter()).find(|source| rule_source(*source) == name)
}

fn skill_decision(decision: SkillDecision) -> Value {
    match decision {
        SkillDecision::Config => json!({"decision":"accept","source":"config"}),
        SkillDecision::Once => {
            json!({"decision":"accept","source":"user_temporary","grantScope":"once","reasonCode":"unknown"})
        }
        SkillDecision::Saved => {
            json!({"decision":"accept","source":"user_permanent","reasonCode":"unknown"})
        }
        SkillDecision::Rule(rule) => {
            let source = match rule {
                Source::User | Source::Project | Source::Local => "user_permanent",
                Source::CliArg | Source::Session => "user_temporary",
                Source::Command => "config",
            };
            json!({"decision":"accept","source":source,"reasonType":"rule",
                "ruleSource":rule_source(rule)})
        }
    }
}

// skill-tool-print.json. Keep these fields outside message.content so earlier readers
// see ordinary results followed by user text. The checksum covers both.
pub(super) fn encode_tool(
    object: &mut Map<String, Value>,
    blocks: &[Content],
    detail: ToolRecord<'_>,
    assistant: &str,
) {
    if let ToolRecord::Body(id) = detail {
        object.insert("isMeta".into(), json!(true));
        object.insert("turnCompanion".into(), json!(true));
        object.insert("sourceToolUseID".into(), json!(id));
        return;
    }
    if let ToolRecord::Words(id) = detail {
        object.insert("holdsPersonsWords".into(), json!(true));
        object.insert("sourceToolUseID".into(), json!(id));
        return;
    }
    let [Content::ToolResult(result)] = blocks else {
        return;
    };
    // Only the two members the recordings show; the rest of the record stays as it was.
    if let ToolRecord::Refused(refused) = detail {
        let (kind, decision) = refusal_members(refused);
        object.insert("toolDenialKind".into(), json!(kind));
        object.insert("permissionDecision".into(), decision);
        return;
    }
    object.insert("sourceToolAssistantUUID".into(), json!(assistant));
    let value = match detail {
        // fixtures/terminal/reopened-call-kinds-120x100.json, asked, journal.
        ToolRecord::Rejected | ToolRecord::Stopped => {
            object.insert("toolDenialKind".into(), json!("user-rejected"));
            if matches!(detail, ToolRecord::Rejected) {
                object.insert("toolDenialBeforeRun".into(), json!(true));
            }
            json!(REJECTED_USE)
        }
        ToolRecord::Bash {
            source,
            no_output_expected,
            diff,
        } => {
            let decision = source.map(|source| match source {
                Source::CliArg => json!({"decision":"accept","source":"config",
                    "reasonType":"rule","ruleSource":"cliArg"}),
                Source::Local => json!({"decision":"accept","source":"user_permanent",
                    "reasonCode":"bashMiss:no-rule-match"}),
                _ => json!({"decision":"accept","source":"user_temporary","grantScope":"once",
                    "reasonCode":"bashMiss:no-rule-match"}),
            });
            if let Some(decision) = decision {
                object.insert("permissionDecision".into(), decision);
            }
            // Use the already masked result, without the empty-output placeholder.
            let stdout = match result.content.as_str() {
                crate::application::tools::bash::NO_OUTPUT => "",
                text => text,
            };
            let mut used = json!({"stdout":stdout,"stderr":"","interrupted":false,
                "isImage":false,"noOutputExpected":no_output_expected});
            if let Some(diff) = diff {
                used["bashEditDiff"] = diff;
            }
            used
        }
        ToolRecord::Task { result, .. } => {
            object.insert(
                "permissionDecision".into(),
                json!({"decision":"accept","source":"config"}),
            );
            object.insert("toolResultScreened".into(), json!(false));
            result
        }
        ToolRecord::Mcp(grant, content, _) => {
            object.insert(
                "permissionDecision".into(),
                super::super::mcp::decision(grant),
            );
            if grant.is_none() {
                object.insert("toolDenialKind".into(), json!("user-rejected"));
            }
            content.unwrap_or_else(|| json!(format!("Error: {}", result.content)))
        }
        ToolRecord::Loaded(name, decision) => {
            object.insert("permissionDecision".into(), skill_decision(decision));
            object.insert("toolResultScreened".into(), json!(false));
            json!({"success":true,"commandName":name})
        }
        ToolRecord::Disabled(name) => {
            object.insert("toolResultTypedCommand".into(), json!(name));
            json!(format!("Error: {}", result.content))
        }
        ToolRecord::Unknown => json!(format!("Error: {}", result.content)),
        ToolRecord::Stop(value) | ToolRecord::Used(value) => value,
        ToolRecord::Denied => {
            object.insert("toolDenialKind".into(), json!("user-rejected"));
            object.insert(
                "permissionDecision".into(),
                json!({"decision":"reject","source":"config","reasonCode":"unknown"}),
            );
            json!(format!("Error: {}", result.content))
        }
        // fixtures/authorization/default-mode-workspace-removal-print.json, journal.
        ToolRecord::DangerousRemoval => {
            object.insert("toolDenialKind".into(), json!("user-rejected"));
            object.insert(
                "permissionDecision".into(),
                json!({"decision":"reject","source":"config","reasonCode":"safetyCheck",
                    "circuitBreaker":"dangerousRemoval"}),
            );
            json!(format!("Error: {}", result.content))
        }
        ToolRecord::Body(_) | ToolRecord::Words(_) | ToolRecord::Refused(_) => unreachable!(),
    };
    object.insert("toolUseResult".into(), value);
}

/// The toolDenialKind and permissionDecision of a refused call's result, as recorded:
/// fixtures/authorization/default-mode-workspace-removal-print.json (tw-nohook-a, -e, -f) and
/// extensions/pretooluse-allow-reach-print.json (ha-plan) for an unanswered approval;
/// extensions/pretooluse-allow-protected-inside-print.json, -outside-print.json and
/// pretooluse-allow-outside-print.json (hc-out-p) for the safety check;
/// extensions/user-tool-hook-inputs-and-matchers-print.json (hk-pre-block, hk-pre-json-deny) for a
/// hook's block; pretooluse-allow-reach-print.json (ha-two-hooks-b) for a hook's ask;
/// terminal/reopened-call-kinds-120x100.json (journal) for a redirection a rule denies.
fn refusal_members(refused: Refused) -> (&'static str, Value) {
    match refused {
        Refused::Unanswered => (
            "user-rejected",
            json!({"decision":"reject","source":"config","reasonCode":"unknown"}),
        ),
        Refused::SafetyCheck => (
            "user-rejected",
            json!({"decision":"reject","source":"config","reasonCode":"safetyCheck"}),
        ),
        Refused::HookBlocked => (
            "permission-rule",
            json!({"decision":"reject","source":"hook","reasonType":"hook",
                "reasonCode":"hook:PreToolUse"}),
        ),
        Refused::HookAsked => (
            "user-rejected",
            json!({"decision":"reject","source":"config","reasonCode":"hook:PreToolUse"}),
        ),
        Refused::Redirection(source) => {
            let source = rule_source(source);
            (
                "permission-rule",
                json!({"decision":"reject","source":"config","reasonType":"subcommandResults",
                    "ruleSource":source,"reasonCode":format!("rule:{source}")}),
            )
        }
    }
}

// ADR 0041, plan-dialog-no-auto-outcomes-120x40.json expected.transcript.
// Decision metadata belongs only to the durable copy of the result.
pub(super) fn encode_review(
    object: &mut Map<String, Value>,
    blocks: &[Content],
    review: &PlanReview,
) {
    let Some(Content::ToolResult(result)) = blocks.first() else {
        return;
    };
    match &review.decision {
        PlanDecision::Approved { shown_plan_digest } => {
            object.insert(
                "toolUseResult".into(),
                json!({"plan":review.plan,"filePath":review.path,"isAgent":false}),
            );
            let mut decision = json!({"decision":"accept","source":"user_temporary","grantScope":"session","reasonCode":"unknown"});
            if let Some(digest) = shown_plan_digest {
                decision["shownPlanDigest"] = json!(digest);
            }
            object.insert("permissionDecision".into(), decision);
        }
        PlanDecision::Feedback(_) | PlanDecision::Stopped => {
            object.insert("toolDenialKind".into(), json!("user-rejected"));
            object.insert(
                "shownPlan".into(),
                json!({"plan":review.plan,"filePath":review.path}),
            );
            if let PlanDecision::Feedback(words) = &review.decision {
                object.insert(
                    "toolUseResult".into(),
                    json!(format!("Error: {}", result.content)),
                );
                object.insert(
                    "permissionDecision".into(),
                    json!({"decision":"reject","source":"user_reject","reasonCode":"unknown"}),
                );
                object.insert("userFeedback".into(), json!(words));
                object.insert("holdsPersonsWords".into(), json!(true));
            } else {
                object.insert("toolUseResult".into(), json!(REJECTED_USE));
                object.insert("toolDenialBeforeRun".into(), json!(true));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        decode::checked_object,
        record::{checked, with_checksum},
        tests::mode_store,
    };
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::session::{Saved, Store};
    use crate::domain::action::{ToolResult, ToolUse};
    use crate::domain::journal::Record;
    use crate::domain::permission::Grant;
    use crate::domain::session::Message;
    use std::fs;
    use std::path::Path;

    /// A Bash call that started a background command keeps the start's object as its
    /// toolUseResult beside its result text (fixtures/background/bg-start-1-print.json,
    /// expected.journal). A Session written so, and one written before, whose record has no such
    /// member, give the same records back: reopened, read as `-c` and `--resume` find it, rewound
    /// to its first prompt, and forked, whose copy keeps the object as written.
    #[test]
    fn a_background_start_reads_back_with_or_without_its_object() {
        let started = "Command running in background with ID: b1. Output is being written to: \
                       D:\\t\\b1.output. You will be notified when it completes. To check interim \
                       output, use Read on that file path.";
        let mut input = Map::new();
        input.insert("command".into(), json!("sleep 3"));
        input.insert("run_in_background".into(), json!(true));
        let reply = |text: &str| {
            Record::Message(Message::AssistantBlocks(vec![Content::Text(text.into())]))
        };
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "anthropic::example".into(),
        };
        let result = Record::Message(Message::UserBlocks(vec![Content::ToolResult(
            ToolResult::ran("t1", started, Some(false)),
        )]));
        let written = vec![
            submit("Start it."),
            Record::Message(Message::AssistantBlocks(vec![Content::ToolUse(ToolUse {
                id: "t1".into(),
                name: "Bash".into(),
                input,
            })])),
            result.clone(),
            reply("Started."),
            submit("And then?"),
            reply("Done."),
        ];
        let used = json!({"stdout":"","stderr":"","interrupted":false,"isImage":false,
            "noOutputExpected":false,"backgroundTaskId":"b1","backgroundOutputPath":"D:\\t\\b1.output"});
        for (id, object) in [("before", None), ("after", Some(used))] {
            let scratch = Scratch::new(&format!("background-start-{id}"));
            let store = mode_store(&scratch);
            let mut journal = store.create(id);
            for record in &written {
                match (&object, record == &result) {
                    (Some(used), true) => journal
                        .append_tool(record, ToolRecord::Used(used.clone()))
                        .unwrap(),
                    _ => journal.append(record).unwrap(),
                }
            }
            drop(journal);
            let kept = |file: &Path| {
                let text = fs::read_to_string(file).unwrap();
                text.lines()
                    .filter_map(checked)
                    .map(|body| serde_json::from_str::<Value>(&body).unwrap())
                    .find_map(|record| record.get("toolUseResult").cloned())
            };
            let saved = store.find(id).unwrap();
            assert_eq!(kept(&saved.location), object, "{id}");
            assert_eq!(store.read(&saved).records, written, "{id}");
            let (mut journal, reopened) = store.open(&saved).unwrap();
            assert_eq!(reopened.records, written, "{id}");
            let rewound = journal.rewind(1).unwrap();
            assert_eq!(rewound.records, written[..4], "{id}");
            drop(journal);
            let mut fork = store.fork(&saved, "fork", true).unwrap();
            assert_eq!(fork.reopened.records, written, "{id}");
            fork.recorder
                .message(&Message::User("Next.".into()))
                .unwrap();
            drop(fork);
            let forked = store.find("fork").unwrap();
            assert_eq!(kept(&forked.location), object, "{id}");
            let (_, reopened) = store.open(&forked).unwrap();
            assert_eq!(reopened.records[..written.len()], written, "{id}");
        }
    }

    /// What a transcript made from the records needs of a call beside its result's text comes back
    /// as it was given ([`ToolRecord::kept`]): reopened, forked, rewound and read as an agent's view
    /// reads it. The words of a Yes, and the images of an answer, stand beside the call they were
    /// given to.
    #[test]
    fn what_the_journal_keeps_of_a_result_comes_back() {
        let kinds = || {
            vec![
                ToolRecord::Rejected,
                ToolRecord::Stopped,
                ToolRecord::Refused(Refused::HookBlocked),
                ToolRecord::Refused(Refused::Redirection(Source::Project)),
                ToolRecord::Used(json!({"query":"q","searchCount":2})),
                ToolRecord::Used(json!("Error: the job is gone")),
                ToolRecord::Refused(Refused::SafetyCheck),
            ]
        };
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "p::m".into(),
        };
        let said = Content::Text("and then tell me".into());
        let scratch = Scratch::new("kept-results");
        let store = mode_store(&scratch);
        let mut journal = store.create("kept");
        let mut expected = crate::domain::journal::KeptResults::new();
        for (turn, text) in ["First.", "Second."].into_iter().enumerate() {
            journal.append(&submit(text)).unwrap();
            for (at, detail) in kinds().into_iter().enumerate() {
                let id = format!("t{turn}{at}");
                let call = Content::ToolUse(ToolUse {
                    id: id.clone(),
                    name: "Bash".into(),
                    input: Map::new(),
                });
                (journal.append(&Record::Message(Message::AssistantBlocks(vec![call])))).unwrap();
                let result = Content::ToolResult(ToolResult::ran(&id, "Said.", None));
                let result = Record::Message(Message::UserBlocks(vec![result]));
                let kept = detail.kept();
                journal.append_tool(&result, detail).unwrap();
                if kept != Default::default() {
                    expected.insert(id, kept);
                }
            }
            let id = format!("t{turn}4");
            let words = Record::Message(Message::UserBlocks(vec![said.clone()]));
            journal.append_tool(&words, ToolRecord::Words(&id)).unwrap();
            expected.get_mut(&id).unwrap().words = Some("and then tell me".into());
            let done = Message::Assistant("Done.".into());
            journal.append(&Record::Message(done)).unwrap();
        }
        drop(journal);
        assert_eq!(expected.len(), 12, "a safety check's denial keeps nothing");
        let saved = store.find("kept").unwrap();
        assert_eq!(store.read(&saved).results, expected);
        let fork = store.fork(&saved, "kept-fork", true).unwrap();
        assert_eq!(fork.reopened.results, expected);
        drop(fork);
        let (mut journal, reopened) = store.open(&saved).unwrap();
        assert_eq!(reopened.results, expected);
        // The words are the Model's to read, and part of its history as before.
        let sent = |message: &&Message| match message {
            Message::UserBlocks(blocks) => blocks.contains(&said),
            _ => false,
        };
        assert_eq!(reopened.history.iter().filter(sent).count(), 2);
        let rewound = journal.rewind(1).unwrap();
        for (id, kept) in expected.iter().filter(|(id, _)| id.starts_with("t0")) {
            assert_eq!(rewound.results.get(id), Some(kept));
        }
    }

    /// The record of a tool server's call can hold more than the Model got: the blocks a preview
    /// stands for, or an error's text without the note after it. The result in its message is
    /// what the Model got, and that is what a reopened Session has.
    #[test]
    fn a_tool_servers_result_reads_back_as_the_model_got_it() {
        let blocks = json!([{"type":"text","text":"One."},{"type":"text","text":"Two."}]);
        let cases = [
            ("blocks", "One.\nTwo.", None, blocks.clone(), true),
            ("preview", "The start of One.", None, blocks, false),
            (
                "named",
                "Saved in a.txt.",
                None,
                json!("Saved in a.txt."),
                false,
            ),
            (
                "error",
                "Broken.\n\nNo schema was loaded.",
                Some(true),
                json!("Error: Broken."),
                false,
            ),
        ];
        for (id, got, failed, used, same) in cases {
            let result = Content::ToolResult(ToolResult::ran("t1", got, failed));
            let written = [
                Record::Prompt {
                    message: Message::User("Look.".into()),
                    model: "p::m".into(),
                },
                Record::Message(Message::AssistantBlocks(vec![Content::ToolUse(ToolUse {
                    id: "t1".into(),
                    name: "mcp__probe__text".into(),
                    input: Map::new(),
                })])),
                Record::Message(Message::UserBlocks(vec![result])),
                Record::Message(Message::AssistantBlocks(vec![Content::Text(
                    "Done.".into(),
                )])),
            ];
            let scratch = Scratch::new(&format!("tool-server-result-{id}"));
            let store = mode_store(&scratch);
            let mut journal = store.create(id);
            for (at, record) in written.iter().enumerate() {
                let detail = ToolRecord::Mcp(Some(Grant::Workspace), Some(used.clone()), same);
                match at {
                    2 => journal.append_tool(record, detail).unwrap(),
                    _ => journal.append(record).unwrap(),
                }
            }
            drop(journal);
            let saved = store.find(id).unwrap();
            let text = fs::read_to_string(&saved.location).unwrap();
            let line = text.lines().find(|line| line.contains("toolUseResult"));
            let line: Value = serde_json::from_str(line.unwrap()).unwrap();
            assert_eq!(line["toolUseResult"], used, "{id}");
            let content = &line["message"]["content"][0]["content"];
            assert_eq!(content, &if same { used } else { json!(got) }, "{id}");
            let (_, reopened) = store.open(&saved).unwrap();
            assert_eq!(reopened.records, written, "{id}");
        }
    }

    /// A refused call's decision members (session::Refused) are additions to its result's
    /// record and nothing else: the line is the plain line plus toolDenialKind and
    /// permissionDecision. A Session with them reopens, resumes, rewinds and forks as the same
    /// Session written before them, which still opens unchanged.
    #[test]
    fn refusal_members_keep_a_session_readable() {
        let kinds = [
            Refused::Unanswered,
            Refused::SafetyCheck,
            Refused::HookBlocked,
            Refused::HookAsked,
        ];
        let scratch = Scratch::new("refusal-members");
        let store = mode_store(&scratch);
        let submit = |text: &str| Record::Prompt {
            message: Message::User(text.into()),
            model: "p::m".into(),
        };
        let write = |id: &str, members: bool| {
            let mut journal = store.create(id);
            for (turn, text) in ["First.", "Second."].into_iter().enumerate() {
                journal.append(&submit(text)).unwrap();
                for (i, &kind) in kinds.iter().enumerate() {
                    let call = format!("t{turn}{i}");
                    let tool = Content::ToolUse(ToolUse {
                        id: call.clone(),
                        name: "Bash".into(),
                        input: Map::new(),
                    });
                    journal
                        .append(&Record::Message(Message::AssistantBlocks(vec![tool])))
                        .unwrap();
                    let refused = ToolResult::not_run(&call, "Refused.");
                    let result =
                        Record::Message(Message::UserBlocks(vec![Content::ToolResult(refused)]));
                    match members {
                        true => journal.append_tool(&result, ToolRecord::Refused(kind)),
                        false => journal.append(&result),
                    }
                    .unwrap();
                }
                let done = Message::Assistant("Done.".into());
                journal.append(&Record::Message(done)).unwrap();
            }
            store.find(id).unwrap()
        };
        let with = write("with", true);
        let before = write("before", false);
        let result_lines = |saved: &Saved| -> Vec<String> {
            let text = fs::read_to_string(&saved.location).unwrap();
            text.lines()
                .filter(|line| line.contains(r#""type":"tool_result""#))
                .map(str::to_owned)
                .collect()
        };
        let (new, old) = (result_lines(&with), result_lines(&before));
        assert_eq!((new.len(), old.len()), (2 * kinds.len(), 2 * kinds.len()));
        for ((new, old), &kind) in new.iter().zip(&old).zip(kinds.iter().cycle()) {
            let mut object = checked_object(new.as_bytes()).unwrap();
            let plain = checked_object(old.as_bytes()).unwrap();
            assert!(!plain.contains_key("toolDenialKind"));
            assert!(!plain.contains_key("permissionDecision"));
            let (denial, decision) = refusal_members(kind);
            assert_eq!(object.shift_remove("toolDenialKind"), Some(json!(denial)));
            assert_eq!(object.shift_remove("permissionDecision"), Some(decision));
            // Byte for byte the plain line once that line's own identity is put in.
            for key in ["uuid", "parentUuid", "sessionId", "timestamp"] {
                object.insert(key.into(), plain[key].clone());
            }
            assert_eq!(&with_checksum(object), old);
        }
        let read = |saved: &Saved| {
            let (journal, reopened) = store.open(saved).unwrap();
            drop(journal);
            (reopened.records, reopened.history, reopened.repairs)
        };
        assert_eq!(read(&with), read(&before));
        let refused = |records: &[Record]| {
            let result = |r: &&Record| {
                matches!(r, Record::Message(Message::UserBlocks(b))
                    if matches!(b.as_slice(), [Content::ToolResult(_)]))
            };
            records.iter().filter(result).count()
        };
        assert_eq!(refused(&read(&with).0), 2 * kinds.len());
        // Rewind to the first prompt, then resume with another.
        let rewound = [&with, &before].map(|saved| {
            let (mut journal, _) = store.open(saved).unwrap();
            let kept = journal.rewind(1).unwrap();
            journal.append(&submit("Again.")).unwrap();
            (kept.records, kept.history)
        });
        assert_eq!(rewound[0], rewound[1]);
        assert_eq!(refused(&rewound[0].0), kinds.len());
        assert_eq!(read(&with), read(&before));
        let (records, _, _) = read(&with);
        assert_eq!(records.last(), Some(&submit("Again.")));
        // A fork copies the members with the records and reads as the plain fork.
        let fork = |saved: &Saved, id: &str| {
            let mut child = store.fork(saved, id, true).unwrap();
            let reopened = child.reopened.clone();
            child.recorder.command("/help", &[]).unwrap();
            drop(child);
            (reopened.records, reopened.history)
        };
        assert_eq!(fork(&with, "with-fork"), fork(&before, "before-fork"));
        let with_fork = store.find("with-fork").unwrap();
        let before_fork = store.find("before-fork").unwrap();
        assert_eq!(read(&with_fork), read(&before_fork));
        let copied = result_lines(&with_fork);
        assert!(!copied.is_empty());
        assert!(copied
            .iter()
            .all(|line| line.contains(r#""toolDenialKind""#)));
        assert!(result_lines(&before_fork)
            .iter()
            .all(|line| !line.contains(r#""toolDenialKind""#)));
    }
}
