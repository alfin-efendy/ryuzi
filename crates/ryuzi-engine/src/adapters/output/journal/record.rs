//! Build records and blocks from journal objects, and check and write their checksums.

use std::time::Duration;

use serde_json::{json, Map, Value};

use super::writer::SYNTHETIC;
use crate::domain::action::{Content, Image, Outcome, ResultBlock, ToolResult, ToolUse};
use crate::domain::context::{Attachment, Count, Reading};
use crate::domain::journal::{self, ModeOrigin, PlanDecision, PlanReview, Record};
use crate::domain::permission::Mode;
use crate::domain::session::Message;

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

pub(super) fn recorded_mode(record: &Map<String, Value>) -> Option<Mode> {
    let name = record.get("permissionMode")?.as_str()?;
    Mode::parse(name).filter(|mode| mode.name() == name)
}

#[expect(
    clippy::cognitive_complexity,
    reason = "One arm for each record type and subtype a journal can hold, where an unknown or incomplete record gives none."
)]
pub(super) fn record_from(record: &Map<String, Value>) -> Option<Record> {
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
            "informational" => Record::Notice(record.get("content")?.as_str()?.to_owned()),
            "pictures_removed" => Record::PicturesRemoved {
                notice: record.get("content")?.as_str()?.to_owned(),
                removal: crate::domain::image::Removal {
                    pictures: record
                        .get("pictures")?
                        .as_array()?
                        .iter()
                        .map(|key| {
                            Some(crate::domain::image::Key {
                                length: key.get("length")?.as_u64()?.try_into().ok()?,
                                sha256: key.get("sha256")?.as_str()?.to_owned(),
                            })
                        })
                        .collect::<Option<_>>()?,
                    reason: record.get("reason")?.as_str()?.to_owned(),
                },
            },
            _ => return None,
        },
        "title" => Record::Title(record.get("title")?.as_str()?.to_owned()),
        "ai-title" => Record::AiTitle(record.get("aiTitle")?.as_str()?.to_owned()),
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

/// The journal subtype for a retried Provider error.
pub(super) const API_ERROR: &str = "api_error";

/// Whether `record` is an `api_error` row: on the chain, but no record of the conversation.
pub(super) fn is_api_error(record: &Map<String, Value>) -> bool {
    record.get("type").and_then(Value::as_str) == Some("system")
        && record.get("subtype").and_then(Value::as_str) == Some(API_ERROR)
}

pub(super) fn with_checksum(record: Map<String, Value>) -> String {
    let body = Value::Object(record).to_string();
    format!(
        "{},\"crc\":\"{:08x}\"}}",
        &body[..body.len() - 1],
        crc32(body.as_bytes())
    )
}

/// The record of a line whose last member is the checksum of the record without it,
/// `{...,"crc":"xxxxxxxx"}`, as JSON text without that member; `None` when the check fails.
pub(super) fn checked(line: &str) -> Option<String> {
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
pub(super) fn blocks_json(blocks: &[Content]) -> Value {
    let blocks = blocks.iter().map(|block| match block {
        Content::Text(text) => json!({"type": "text", "text": text}),
        Content::Thinking {
            thinking,
            signature,
            origin,
            took,
        } => {
            let mut block =
                json!({"type": "thinking", "thinking": thinking, "signature": signature});
            if let Some(origin) = origin {
                block["origin"] = json!(origin);
            }
            if let Some(took) = took {
                block["tookMs"] = json!(u64::try_from(took.as_millis()).unwrap_or(u64::MAX));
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
            if result.text_block {
                block["text_block"] = Value::Bool(true);
            }
            if let Some(image) = &result.image {
                block["image"] = json!({"media_type": image.media_type, "data": image.data});
            }
            // `content` and `image` stay as a result of one picture has always had them; the
            // blocks say the order of every text and picture of a tool server's result.
            if !result.blocks.is_empty() {
                block["blocks"] = Value::Array(
                    result
                        .blocks
                        .iter()
                        .map(|block| match block {
                            ResultBlock::Text(text) => json!({"type": "text", "text": text}),
                            ResultBlock::Image(image) => json!({"type": "image",
                                "media_type": image.media_type, "data": image.data}),
                        })
                        .collect(),
                );
            }
            block
        }
        Content::Image(image) => json!({
            "type": "image",
            "source": {"type": "base64", "media_type": image.media_type, "data": image.data},
        }),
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

pub(super) fn blocks_from(blocks: &[Value]) -> Option<Vec<Content>> {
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
                    took: block["tookMs"].as_u64().map(Duration::from_millis),
                },
                "tool_use" => Content::ToolUse(ToolUse {
                    id: text("id")?,
                    name: text("name")?,
                    input: block.get("input")?.as_object()?.clone(),
                }),
                "tool_result" => Content::ToolResult(ToolResult {
                    tool_use_id: text("tool_use_id")?,
                    text_block: block["text_block"] == true,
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
                    // A journal written before the blocks has none: `content` and `image` then
                    // say the whole result.
                    blocks: match block.get("blocks") {
                        None => Vec::new(),
                        Some(blocks) => blocks
                            .as_array()?
                            .iter()
                            .map(|block| {
                                Some(match block.get("type")?.as_str()? {
                                    "text" => {
                                        ResultBlock::Text(block.get("text")?.as_str()?.to_owned())
                                    }
                                    "image" => ResultBlock::Image(Image {
                                        media_type: block.get("media_type")?.as_str()?.to_owned(),
                                        data: block.get("data")?.as_str()?.to_owned(),
                                    }),
                                    _ => return None,
                                })
                            })
                            .collect::<Option<_>>()?,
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
                "image" => Content::Image(Image {
                    media_type: block["source"].get("media_type")?.as_str()?.to_owned(),
                    data: block["source"].get("data")?.as_str()?.to_owned(),
                }),
                _ => return None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{prompt, records, writer};
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::session::Journal;
    use std::fs;

    #[test]
    fn legacy_and_nested_compaction_boundaries_decode_the_same_summary() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/context/compact-boundary-records.json"
        ))
        .unwrap();
        for trigger in ["auto", "manual"] {
            let mut nested = fixture["journal"][trigger].clone();
            nested["summary"] = json!("A condensed conversation.");
            let mut legacy = nested.clone();
            legacy.as_object_mut().unwrap().remove("compactMetadata");
            legacy["trigger"] = json!(trigger);
            let expected = Record::Message(Message::Summary("A condensed conversation.".into()));
            assert_eq!(
                record_from(legacy.as_object().unwrap()),
                Some(expected.clone())
            );
            assert_eq!(record_from(nested.as_object().unwrap()), Some(expected));
        }
    }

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

    #[test]
    fn a_send_message_text_block_survives_reopening_the_session() {
        use crate::adapters::output::anthropic::tool_result_json;

        let saved = json!([{
            "type":"tool_result", "tool_use_id":"send", "outcome":"ran",
            "content":"{}", "text_block":true
        }]);
        let blocks = blocks_from(saved.as_array().unwrap()).unwrap();
        let Content::ToolResult(result) = &blocks[0] else {
            panic!("expected a tool result")
        };
        assert_eq!(
            tool_result_json(result),
            r#"{"tool_use_id":"send","type":"tool_result","content":[{"type":"text","text":"{}"}]}"#
        );
        assert_eq!(blocks_json(&blocks), saved);
        let plain = ToolResult::ran("other", "{}", None);
        assert_eq!(
            tool_result_json(&plain),
            r#"{"tool_use_id":"other","type":"tool_result","content":"{}"}"#
        );
        assert!(blocks_json(&[Content::ToolResult(plain)])[0]
            .get("text_block")
            .is_none());
    }

    /// A tool server's result of two pictures with a text between them is kept block by block
    /// and read back as it was, so the request after reopening carries the same blocks.
    #[test]
    fn a_result_of_two_pictures_is_kept_and_read_back_in_order() {
        use crate::adapters::output::anthropic::tool_result_json;
        let image = |data: &str| Image {
            media_type: "image/png".into(),
            data: data.into(),
        };
        let result = ToolResult {
            blocks: vec![
                ResultBlock::Image(image("AAA")),
                ResultBlock::Text("[Image: source: one.png]".into()),
                ResultBlock::Text("BETWEEN".into()),
                ResultBlock::Image(image("BBB")),
                ResultBlock::Text("[Image: source: two.png]".into()),
            ],
            image: Some(image("AAA")),
            ..ToolResult::ran("t1", "[Image: source: one.png]\nBETWEEN", None)
        };
        let content = [Content::ToolResult(result)];
        let saved = blocks_json(&content);
        // The two members a result of one picture has always had stay beside the blocks.
        assert_eq!(saved[0]["image"]["data"], "AAA");
        assert_eq!(saved[0]["content"], "[Image: source: one.png]\nBETWEEN");
        let read = blocks_from(saved.as_array().unwrap()).unwrap();
        assert_eq!(read, content);
        let (Content::ToolResult(was), Content::ToolResult(is)) = (&content[0], &read[0]) else {
            panic!("expected a tool result")
        };
        assert_eq!(tool_result_json(is), tool_result_json(was));
        assert_eq!(
            serde_json::from_str::<Value>(&tool_result_json(is)).unwrap()["content"]
                .as_array()
                .unwrap()
                .len(),
            5
        );
    }

    /// A journal written before a result kept its blocks holds one picture, `content` with its
    /// caption and a last line naming the file, and no blocks: it opens and sends that picture.
    #[test]
    fn a_result_of_one_picture_written_before_blocks_still_opens() {
        use crate::adapters::output::anthropic::tool_result_json;
        let old = json!([{
            "type":"tool_result", "tool_use_id":"t1", "outcome":"ran",
            "content":"CAPTION\n[Image: source: one.png]",
            "image":{"media_type":"image/png","data":"AAA"}
        }]);
        let read = blocks_from(old.as_array().unwrap()).unwrap();
        let Content::ToolResult(result) = &read[0] else {
            panic!("expected a tool result")
        };
        assert_eq!(result.image.as_ref().unwrap().data, "AAA");
        assert_eq!(
            serde_json::from_str::<Value>(&tool_result_json(result)).unwrap()["content"],
            json!([
                {"type":"text","text":"CAPTION"},
                {"type":"image","source":{"type":"base64","data":"AAA","media_type":"image/png"}},
                {"type":"text","text":"[Image: source: one.png]"},
            ])
        );
    }

    /// A pasted image is kept as the request carries it, and read back.
    #[test]
    fn an_image_block_is_kept_and_read_back() {
        let image = Content::Image(Image {
            media_type: "image/png".into(),
            data: "iVBORw0KGgo=".into(),
        });
        let saved = blocks_json(std::slice::from_ref(&image));
        assert_eq!(
            saved[0],
            json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": "iVBORw0KGgo="}})
        );
        assert_eq!(blocks_from(saved.as_array().unwrap()), Some(vec![image]));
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
                    took: Some(Duration::from_millis(2_400)),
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

    /// A Session whose journal holds a result of two pictures, written to its file and opened
    /// again, sends the same blocks in its next request.
    #[test]
    fn a_reopened_session_sends_the_blocks_of_a_result_of_two_pictures() {
        use crate::adapters::output::anthropic::tool_result_json;
        let scratch = Scratch::new("journal-two-pictures");
        let image = |data: &str| Image {
            media_type: "image/png".into(),
            data: data.into(),
        };
        let result = ToolResult {
            blocks: vec![
                ResultBlock::Image(image("AAA")),
                ResultBlock::Text("[Image: source: one.png]".into()),
                ResultBlock::Text("BETWEEN".into()),
                ResultBlock::Image(image("BBB")),
                ResultBlock::Text("[Image: source: two.png]".into()),
            ],
            image: Some(image("AAA")),
            ..ToolResult::ran("t1", "[Image: source: one.png]\nBETWEEN", None)
        };
        let written = vec![
            prompt("Look."),
            Record::Message(Message::AssistantBlocks(vec![Content::ToolUse(ToolUse {
                id: "t1".into(),
                name: "mcp__probe__two_shots".into(),
                input: Map::new(),
            })])),
            Record::Message(Message::UserBlocks(vec![Content::ToolResult(
                result.clone(),
            )])),
        ];
        let mut writer = writer(&scratch);
        for record in &written {
            writer.append(record).unwrap();
        }
        drop(writer);
        let reopened = journal::reopen(records(&scratch));
        // The reopened conversation ends with the reply a Session owes a result nobody answered.
        let Some(Message::UserBlocks(blocks)) = reopened
            .history
            .iter()
            .find(|message| matches!(message, Message::UserBlocks(_)))
        else {
            panic!("the results: {:?}", reopened.history)
        };
        let Content::ToolResult(back) = &blocks[0] else {
            panic!("a result")
        };
        assert_eq!(back, &result);
        assert_eq!(tool_result_json(back), tool_result_json(&result));
    }
}
