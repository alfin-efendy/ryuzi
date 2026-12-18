//! The Session journal on disk (ADR 0010, part 4) in Ryuzi's profile (ADR 0004):
//! `{data}/projects/{projectKey}/{sessionId}.jsonl`, the layout the comparator keeps in its own
//! profile (fixtures/sessions/print-create.json), with Ryuzi's own records. Each line is one
//! compact JSON object ended by LF, UTF-8 without BOM, whose last member is the CRC-32 of the
//! record without it, and is flushed to disk before the Turn goes on. A line that fails its
//! checksum or does not parse is skipped, so a torn tail keeps the valid prefix; it is left as it
//! is, and the next record starts on a line of its own (fixtures/sessions/print-torn-record.json).
//!
//! One writer at a time owns a journal. Its lock file `{sessionId}.lock`, created atomically
//! beside the journal, names the owner's process id, that process's start time and a random
//! nonce. A writer takes the lock over only once its owner is verified dead, and checks before
//! each append that the lock still holds its own nonce, so a writer whose ownership passed to
//! another cannot append.

#[cfg(test)]
use std::fs;
#[cfg(test)]
use std::path::Path;

use serde_json::{json, Map, Value};

mod backups;
mod decode;
mod implementation;
mod owner_lock;
mod projects;
mod writer;

use decode::{checked_object, decode_records, decode_through, preview_record};
pub use owner_lock::OpenError;
pub use projects::{
    find, latest, list, path, project_key, session_of, tool_results, Entrypoint, Projects,
};

use writer::SYNTHETIC;
pub use writer::{environment_recipient, matches_recipient, Writer};

use super::process;
use crate::application::chat::CredentialMask;
#[cfg(test)]
use crate::application::session::Journal;
use crate::application::session::{Refused, SkillDecision, ToolRecord};
use crate::domain::action::{Content, Image, Outcome, ToolResult, ToolUse};
use crate::domain::context::{Attachment, Count, Reading};
use crate::domain::journal::{self, ModeOrigin, PlanDecision, PlanReview, Record};
use crate::domain::permission::{Mode, Source};
use crate::domain::session::Message;

fn skill_decision(decision: SkillDecision) -> Value {
    match decision {
        SkillDecision::Config => json!({"decision":"accept","source":"config"}),
        SkillDecision::Once => {
            json!({"decision":"accept","source":"user_temporary","grantScope":"once","reasonCode":"unknown"})
        }
        SkillDecision::Saved => {
            json!({"decision":"accept","source":"user_permanent","reasonCode":"unknown"})
        }
        SkillDecision::Rule(source) => {
            let (source, rule) = match source {
                Source::User => ("user_permanent", "userSettings"),
                Source::Project => ("user_permanent", "projectSettings"),
                Source::Local => ("user_permanent", "localSettings"),
                Source::CliArg => ("user_temporary", "cliArg"),
                Source::Session => ("user_temporary", "session"),
            };
            json!({"decision":"accept","source":source,"reasonType":"rule","ruleSource":rule})
        }
    }
}

// skill-tool-print.json. Keep these fields outside message.content so earlier readers
// see ordinary results followed by user text. The checksum covers both.
fn encode_tool(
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
        ToolRecord::RejectedWrite => {
            object.insert("toolDenialKind".into(), json!("user-rejected"));
            object.insert("toolDenialBeforeRun".into(), json!(true));
            json!("User rejected tool use")
        }
        ToolRecord::Bash {
            source,
            no_output_expected,
        } => {
            let decision = if source == Source::CliArg {
                json!({"decision":"accept","source":"config",
                    "reasonType":"rule","ruleSource":"cliArg"})
            } else if source == Source::Local {
                json!({"decision":"accept","source":"user_permanent",
                    "reasonCode":"bashMiss:no-rule-match"})
            } else {
                json!({"decision":"accept","source":"user_temporary","grantScope":"once",
                    "reasonCode":"bashMiss:no-rule-match"})
            };
            object.insert("permissionDecision".into(), decision);
            // Use the already masked result, without the empty-output placeholder.
            let stdout = match result.content.as_str() {
                crate::application::tools::bash::NO_OUTPUT => "",
                text => text,
            };
            json!({"stdout":stdout,"stderr":"","interrupted":false,"isImage":false,
                "noOutputExpected":no_output_expected})
        }
        ToolRecord::Task { result, .. } => {
            object.insert(
                "permissionDecision".into(),
                json!({"decision":"accept","source":"config"}),
            );
            object.insert("toolResultScreened".into(), json!(false));
            result
        }
        ToolRecord::Mcp(grant, content) => {
            object.insert("permissionDecision".into(), super::mcp::decision(grant));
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
        ToolRecord::Stop(value) | ToolRecord::Background(value) => value,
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
        ToolRecord::Body(_) | ToolRecord::Refused(_) => unreachable!(),
    };
    object.insert("toolUseResult".into(), value);
}

/// The toolDenialKind and permissionDecision of a refused call's result, as recorded:
/// fixtures/authorization/default-mode-workspace-removal-print.json (tw-nohook-a, -e, -f) and
/// extensions/pretooluse-allow-reach-print.json (ha-plan) for an unanswered approval;
/// extensions/pretooluse-allow-protected-inside-print.json, -outside-print.json and
/// pretooluse-allow-outside-print.json (hc-out-p) for the safety check;
/// extensions/user-tool-hook-inputs-and-matchers-print.json (hk-pre-block, hk-pre-json-deny) for a
/// hook's block; pretooluse-allow-reach-print.json (ha-two-hooks-b) for a hook's ask.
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
    }
}

// ADR 0041, plan-dialog-no-auto-outcomes-120x40.json expected.transcript.
// Decision metadata belongs only to the durable copy of the result.
fn encode_review(object: &mut Map<String, Value>, blocks: &[Content], review: &PlanReview) {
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
                object.insert("toolUseResult".into(), json!("User rejected tool use"));
                object.insert("toolDenialBeforeRun".into(), json!(true));
            }
        }
    }
}

fn decode_review(record: &Map<String, Value>) -> Option<PlanReview> {
    let (snapshot, decision) = if let Some(shown) = record.get("shownPlan") {
        let decision = match record.get("userFeedback").and_then(Value::as_str) {
            Some(text) => PlanDecision::Feedback(text.to_owned()),
            None => PlanDecision::Stopped,
        };
        (shown, decision)
    } else {
        let result = record.get("toolUseResult")?;
        let permission = record.get("permissionDecision")?;
        if result.get("isAgent")? != false || permission["decision"] != "accept" {
            return None;
        }
        let shown_plan_digest = permission["shownPlanDigest"].as_str().map(str::to_owned);
        (result, PlanDecision::Approved { shown_plan_digest })
    };
    Some(PlanReview {
        plan: snapshot["plan"].as_str().map(str::to_owned),
        path: snapshot["filePath"].as_str().map(str::to_owned),
        decision,
    })
}

fn recorded_mode(record: &Map<String, Value>) -> Option<Mode> {
    let name = record.get("permissionMode")?.as_str()?;
    Mode::parse(name).filter(|mode| mode.name() == name)
}

fn record_from(record: &Map<String, Value>) -> Option<Record> {
    let message = record.get("message");
    let content = || message?.get("content");
    let prompt = |message: Message| match record.get("model").and_then(Value::as_str) {
        Some(model) => Record::Prompt {
            message,
            model: model.to_owned(),
        },
        None => Record::Message(message),
    };
    let decoded = match record.get("type")?.as_str()? {
        "user" if record.contains_key("commandLine") => {
            let line = record.get("commandLine")?.as_str()?.to_owned();
            let blocks = content()?.as_array()?;
            let [metadata, body] = blocks.as_slice() else {
                return None;
            };
            prompt(Message::ExpandedPrompt {
                line,
                metadata: metadata.get("text")?.as_str()?.to_owned(),
                body: body.get("text")?.as_str()?.to_owned(),
            })
        }
        "user" => match content()? {
            Value::String(text) => prompt(Message::User(text.clone())),
            Value::Array(blocks) => match (user_blocks_from(blocks)?, decode_review(record)) {
                (Record::Message(message), Some(review)) => Record::PlanResult { message, review },
                (Record::Message(message), None)
                    if record.get("rowSource").is_some_and(|s| s == "harness") =>
                {
                    Record::PlanInterruption(message)
                }
                (Record::Message(message), None)
                    if record
                        .get("permissionDecision")
                        .is_some_and(|d| d["source"] == "config" && d["reasonType"] == "other") =>
                {
                    let owner = match record.get("planFileIdentity") {
                        Some(value) => Some(serde_json::from_value(value.clone()).ok()?),
                        None => None,
                    };
                    Record::PlanWrite(message, owner)
                }
                (Record::Message(Message::UserBlocks(blocks)), None)
                    if record.get("queuedRefusal") == Some(&Value::Bool(true))
                        && matches!(blocks.as_slice(), [Content::Text(t)] if t == journal::INTERRUPTED) =>
                {
                    Record::QueuedRefusal
                }
                (Record::Message(message), None) => prompt(message),
                (other, _) => other,
            },
            _ => return None,
        },
        "assistant" if message?.get("model").and_then(Value::as_str) == Some(SYNTHETIC) => {
            Record::NoResponse
        }
        "assistant" => Record::Message(Message::AssistantBlocks(blocks_from(
            content()?.as_array()?,
        )?)),
        "system" => match record.get("subtype")?.as_str()? {
            "message" => {
                Record::Message(Message::System(record.get("content")?.as_str()?.to_owned()))
            }
            "compact_boundary" if record.get("rewind").is_some() => {
                let range = record.get("rewind")?;
                // decode_through resolves the UUID on the selected chain.
                let before = range.get("before")?.as_bool()?;
                match range.get("cutUuid")? {
                    Value::String(_) => {}
                    Value::Null if before => {}
                    _ => return None,
                }
                Record::RewindSummary(crate::domain::journal::RewindSummary {
                    cut: None,
                    omitted: Vec::new(),
                    before,
                    count: range.get("count")?.as_u64().and_then(|n| n.try_into().ok()),
                    context: range.get("context")?.as_str()?.to_owned(),
                    summary: record.get("summary")?.as_str()?.to_owned(),
                })
            }
            "compact_boundary" => Record::Message(Message::Summary(
                record.get("summary")?.as_str()?.to_owned(),
            )),
            "local_command" => Record::Command {
                line: record.get("line")?.as_str()?.to_owned(),
                result: serde_json::from_value(record.get("result")?.clone()).ok()?,
            },
            "turn_duration" => Record::TurnEnded {
                elapsed_ms: record.get("durationMs")?.as_u64()?,
                clock: record.get("clock")?.as_str()?.to_owned(),
            },
            _ => return None,
        },
        "title" => Record::Title(record.get("title")?.as_str()?.to_owned()),
        "custom-title" => Record::Title(record.get("customTitle")?.as_str()?.to_owned()),
        "turn-error" => Record::TurnError {
            text: record.get("text")?.as_str()?.to_owned(),
            status: record
                .get("status")
                .and_then(Value::as_u64)
                .and_then(|n| n.try_into().ok()),
            kind: record
                .get("errorType")
                .and_then(Value::as_str)
                .map(str::to_owned),
        },
        "permission-mode" => Record::PermissionMode {
            mode: recorded_mode(record)?,
            origin: match (record.get("modeKey"), record.get("questionSwitch")) {
                (Some(Value::Bool(true)), None) => ModeOrigin::Key,
                (None, Some(Value::Bool(true))) => ModeOrigin::QuestionSwitch,
                _ => ModeOrigin::Unmarked,
            },
        },
        "attachment"
            if record
                .get("attachment")
                .is_some_and(|a| a["type"] == "plan_mode_exit") =>
        {
            Record::PlanExit {
                message: Message::System(record.get("content")?.as_str()?.to_owned()),
                path: record["attachment"]["planFilePath"]
                    .as_str()
                    .map(str::to_owned),
            }
        }
        "attachment" => Record::Message(Message::Attached(
            record
                .get("files")?
                .as_array()?
                .iter()
                .map(|file| {
                    let number = |key| file.get(key).and_then(Value::as_f64).map(Count);
                    let reading = match (file.get("folder"), number("offset"), number("limit")) {
                        (Some(Value::Bool(true)), _, _) => Reading::Folder,
                        // Only an infinite limit is written as no number.
                        (_, Some(offset), limit) => Reading::Lines {
                            offset,
                            limit: limit.unwrap_or(Count(f64::INFINITY)),
                        },
                        _ => Reading::Whole,
                    };
                    Some(Attachment {
                        path: file.get("path")?.as_str()?.into(),
                        reading,
                        numbered: file.get("numbered")?.as_str()?.to_owned(),
                    })
                })
                .collect::<Option<_>>()?,
        )),
        _ => return None,
    };
    Some(decoded)
}

fn with_checksum(record: Map<String, Value>) -> String {
    let body = Value::Object(record).to_string();
    format!(
        "{},\"crc\":\"{:08x}\"}}",
        &body[..body.len() - 1],
        crc32(body.as_bytes())
    )
}

/// The record of a line whose last member is the checksum of the record without it,
/// `{...,"crc":"xxxxxxxx"}`, as JSON text without that member; `None` when the check fails.
fn checked(line: &str) -> Option<String> {
    const TAIL: usize = r#","crc":"00000000"}"#.len();
    let start = line.len().checked_sub(TAIL)?;
    let hex = line
        .get(start..)?
        .strip_prefix(r#","crc":""#)?
        .strip_suffix(r#""}"#)?;
    let body = format!("{}}}", &line[..start]);
    (u32::from_str_radix(hex, 16).ok()? == crc32(body.as_bytes())).then_some(body)
}

/// CRC-32 (IEEE 802.3, reflected).
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// Content blocks as the journal keeps them. A tool_result says whether its call ran, did not
/// run or has an unknown outcome, and, for one that ran, whether its result says it failed, and
/// keeps the image a result returns in place of text.
fn blocks_json(blocks: &[Content]) -> Value {
    let blocks = blocks.iter().map(|block| match block {
        Content::Text(text) => json!({"type": "text", "text": text}),
        Content::Thinking {
            thinking,
            signature,
            origin,
        } => {
            let mut block =
                json!({"type": "thinking", "thinking": thinking, "signature": signature});
            if let Some(origin) = origin {
                block["origin"] = json!(origin);
            }
            block
        }
        Content::ToolUse(call) => json!({
            "type": "tool_use",
            "id": call.id,
            "name": call.name,
            "input": Value::Object(call.input.clone()),
        }),
        Content::ToolResult(result) => {
            let mut block = json!({
                "type": "tool_result",
                "tool_use_id": result.tool_use_id,
                "content": result.content,
            });
            let (outcome, is_error) = match result.outcome {
                Outcome::Ran(is_error) => ("ran", is_error),
                Outcome::NotRun => ("not-run", None),
                Outcome::Unknown => ("unknown", None),
            };
            block["outcome"] = json!(outcome);
            if let Some(is_error) = is_error {
                block["is_error"] = json!(is_error);
            }
            if let Some(image) = &result.image {
                block["image"] = json!({"media_type": image.media_type, "data": image.data});
            }
            block
        }
    });
    Value::Array(blocks.collect())
}

/// The content blocks the journal kept; `None` when one of them cannot be read.
fn user_blocks_from(blocks: &[Value]) -> Option<Record> {
    if let Some(blocks) = blocks_from(blocks) {
        return Some(Record::Message(Message::UserBlocks(blocks)));
    }
    // Older journals tolerated a malformed is_error as an omitted flag. Preserve
    // that history without trusting the affected results for tool discovery.
    let mut repaired = blocks.to_vec();
    let mut indices = Vec::new();
    for (index, block) in repaired.iter_mut().enumerate() {
        if block["type"] == "tool_result" && block.get("is_error").is_some_and(|v| !v.is_boolean())
        {
            block.as_object_mut()?.remove("is_error");
            indices.push(index);
        }
    }
    Some(Record::InvalidResultFlags {
        message: Message::UserBlocks(blocks_from(&repaired)?),
        indices,
    })
}

fn blocks_from(blocks: &[Value]) -> Option<Vec<Content>> {
    blocks
        .iter()
        .map(|block| {
            let text = |key: &str| Some(block.get(key)?.as_str()?.to_owned());
            Some(match block.get("type")?.as_str()? {
                "text" => Content::Text(text("text")?),
                "thinking" => Content::Thinking {
                    thinking: text("thinking")?,
                    signature: text("signature")?,
                    // Also read the earlier [provider, account, revision] form.
                    origin: block["origin"]
                        .as_array()
                        .and_then(|parts| match &parts[..] {
                            [provider, account] | [provider, account, _] => {
                                Some([provider.as_str()?.into(), account.as_str()?.into()])
                            }
                            _ => None,
                        }),
                },
                "tool_use" => Content::ToolUse(ToolUse {
                    id: text("id")?,
                    name: text("name")?,
                    input: block.get("input")?.as_object()?.clone(),
                }),
                "tool_result" => Content::ToolResult(ToolResult {
                    tool_use_id: text("tool_use_id")?,
                    content: match block.get("content")? {
                        Value::Array(blocks) => {
                            crate::application::tools::mcp::text(blocks).ok()?
                        }
                        _ => text("content")?,
                    },
                    image: match block.get("image") {
                        None => None,
                        Some(image) => Some(Image {
                            media_type: image.get("media_type")?.as_str()?.to_owned(),
                            data: image.get("data")?.as_str()?.to_owned(),
                        }),
                    },
                    outcome: match block.get("outcome")?.as_str()? {
                        "ran" => Outcome::Ran(match block.get("is_error") {
                            None => None,
                            Some(flag) => Some(flag.as_bool()?),
                        }),
                        "not-run" => Outcome::NotRun,
                        "unknown" => Outcome::Unknown,
                        _ => return None,
                    },
                }),
                _ => return None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::session::{Saved, Store};

    #[test]
    fn thinking_replay_distinguishes_legacy_blocks_from_revision_bound_blocks() {
        let old = json!({"type":"thinking","thinking":"private","signature":"signed"});
        let mut bound = old.clone();
        bound["origin"] = json!(["anthropic", "work", "old"]);
        let blocks = blocks_from(&[old.clone(), bound]).unwrap();
        let saved = blocks_json(&blocks);
        assert_eq!(saved[0], old);
        assert_eq!(saved[1]["origin"], json!(["anthropic", "work"]));
    }

    pub(super) fn mode_store(scratch: &Scratch) -> Projects {
        Projects {
            workspace: scratch.0.clone(),
            data: scratch.0.clone(),
            entrypoint: Entrypoint::Shell,
            recipient: None,
        }
    }

    pub(super) fn prompt(text: &str) -> Record {
        Record::Message(Message::User(text.into()))
    }

    pub(super) fn records(scratch: &Scratch) -> Vec<Record> {
        let journal = scratch.0.join("projects").join("ws").join("s1.jsonl");
        Writer::open(journal, Path::new("ws"), Entrypoint::Print)
            .map(|(_, records)| records)
            .unwrap()
    }

    pub(super) fn writer(scratch: &Scratch) -> Writer {
        let journal = scratch.0.join("projects").join("ws").join("s1.jsonl");
        Writer::create(journal, Path::new(r"D:\w\ws"), Entrypoint::Print)
    }

    #[test]
    fn failed_turn_record_closes_only_the_marked_tail() {
        let first = prompt("A");
        assert_eq!(
            journal::reopen(vec![first.clone()]).repairs,
            [Record::NoResponse]
        );
        let error = json!({"type":"turn-error","text":"API Error: 400 bad",
                           "status":400,"errorType":"invalid_request_error"});
        let failure = record_from(error.as_object().unwrap()).expect("a failed Turn");
        assert_eq!(
            failure,
            Record::TurnError {
                text: "API Error: 400 bad".into(),
                status: Some(400),
                kind: Some("invalid_request_error".into()),
            }
        );
        let scratch = Scratch::new("failed-turn");
        let mut writer = writer(&scratch);
        writer.append(&first).unwrap();
        writer.append(&failure).unwrap();
        drop(writer);
        let reopened = journal::reopen(records(&scratch));
        assert_eq!(reopened.records, [first, failure]);
        assert_eq!(reopened.history, [Message::User("A".into())]);
        assert!(reopened.repairs.is_empty());
    }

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
                        .append_tool(record, ToolRecord::Background(used.clone()))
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

    /// Every kind of record is read back as written, each line ending with the checksum of the
    /// record before it, and each record's parent the record before it.
    #[test]
    fn records_round_trip_with_their_checksums() {
        let scratch = Scratch::new("journal-round-trip");
        let mut input = Map::new();
        input.insert("command".into(), json!("echo é"));
        let attached = |path: &str, reading| Attachment {
            path: path.into(),
            reading,
            numbered: "2\tb".into(),
        };
        let written = vec![
            Record::Message(Message::Attached(vec![
                attached(r"D:\w\ws\a.txt", Reading::Whole),
                attached(
                    r"D:\w\ws\b.txt",
                    Reading::Lines {
                        offset: 2.into(),
                        limit: 1.into(),
                    },
                ),
                attached(
                    r"D:\w\ws\c.txt",
                    Reading::Lines {
                        offset: Count(1e21),
                        limit: Count(f64::INFINITY),
                    },
                ),
                attached(r"D:\w\ws\src", Reading::Folder),
            ])),
            prompt("First prompt."),
            Record::Message(Message::AssistantBlocks(vec![
                Content::Thinking {
                    thinking: "Hmm.".into(),
                    signature: "sig".into(),
                    origin: Some(["anthropic".into(), "work".into()]),
                },
                Content::Text("Running it.".into()),
                Content::ToolUse(ToolUse {
                    id: "t1".into(),
                    name: "Bash".into(),
                    input,
                }),
            ])),
            Record::Message(Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::ran("t1", "é\n", Some(false))),
                Content::ToolResult(ToolResult::ran("t2", "Written.", None)),
                Content::ToolResult(ToolResult::not_run("t3", "No.")),
                Content::ToolResult(ToolResult::unknown("t4")),
                Content::Text("[Request interrupted by user for tool use]\n".into()),
            ])),
            Record::Message(Message::System("Directories added.".into())),
            Record::Title("Alpha title".into()),
            Record::Prompt {
                message: Message::User("Second prompt.".into()),
                model: "anthropic::claude-opus-5-5".into(),
            },
            Record::NoResponse,
            Record::TurnError {
                text: "Connection error".into(),
                status: None,
                kind: None,
            },
            Record::TurnEnded {
                elapsed_ms: 1234,
                clock: "1:02 PM".into(),
            },
        ];
        let mut writer = writer(&scratch);
        for record in &written {
            writer.append(record).unwrap();
        }
        drop(writer);
        assert_eq!(records(&scratch), written);
        let text = fs::read_to_string(scratch.0.join("projects/ws/s1.jsonl")).unwrap();
        let mut parent = Value::Null;
        for line in text.lines() {
            let body = checked(line).expect("a valid checksum");
            let record: Value = serde_json::from_str(&body).unwrap();
            assert_eq!(record["sessionId"], "s1");
            assert_eq!(record["parentUuid"], parent);
            assert_eq!(record["entrypoint"], "sdk-cli");
            assert_eq!(record["cwd"], r"D:\w\ws");
            parent = record["uuid"].clone();
        }
        assert!(text.ends_with('\n') && !text.contains('\r'));
        assert!(
            !scratch.0.join("projects/ws/s1.lock").exists(),
            "the lock goes with its writer"
        );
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
