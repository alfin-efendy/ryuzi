//! Decode the valid records on a journal's active chain, including the saved mode.

use std::path::Path;

use serde_json::{Map, Value};

use super::encode::{rule_source_from, REJECTED_USE};
use super::projects::same_folder;
use super::record::{checked, is_api_error, record_from, recorded_mode};
use crate::domain::action::Content;
use crate::domain::journal::{Kept, KeptResults, ModeOrigin, Record, SavedMode};
use crate::domain::permission::Mode;
use crate::domain::session::{ContextAnchor, Message};

pub(super) struct Decoded {
    pub(super) records: Vec<Record>,
    pub(super) results: KeptResults,
    pub(super) context_anchor: ContextAnchor,
    pub(super) recipient: Option<String>,
    pub(super) leaf: Option<String>,
    pub(super) mode: Option<SavedMode>,
    pub(super) last_mode: Option<(Mode, ModeOrigin)>,
}

/// Read the recipient and mode from the same bytes as the history.
pub(super) fn decode_records(
    bytes: &[u8],
    session: &str,
    workspace: &Path,
    mut copy: impl FnMut(Map<String, Value>),
) -> Decoded {
    decode_through(
        bytes,
        None,
        |row, _, _| copy(row),
        record_from,
        Some((session, workspace)),
    )
}

/// Follow a chosen prompt's parent even across a summary (rewind-edges-120x40.json).
#[expect(
    clippy::cognitive_complexity,
    reason = "One pass over a journal that has to keep its chain, permission mode, recipient and context anchor together."
)]
pub(super) fn decode_through(
    bytes: &[u8],
    through: Option<&str>,
    mut copy: impl FnMut(Map<String, Value>, Option<(Mode, ModeOrigin)>, ContextAnchor),
    decode: fn(&Map<String, Value>) -> Option<Record>,
    scope: Option<(&str, &Path)>,
) -> Decoded {
    let mut records = Vec::new();
    let mut results = KeptResults::new();
    let mut context_anchor = ContextAnchor::default();
    let mut common = None;
    let mut leaf = None;
    // History can skip a damaged line. A permission mode before that line
    // cannot safely be treated as the Session's final mode.
    let mut mode = None;
    let mut last_mode = None;
    let mut valid_since = None;
    let mut objects = Vec::new();
    for line in bytes
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
    {
        let Some(object) = checked_object(line) else {
            valid_since = Some(objects.len());
            continue;
        };
        if let Some(uuid) = object.get("uuid").and_then(Value::as_str) {
            objects.push((uuid.to_owned(), object));
        } else if object.contains_key("permissionMode")
            || object.get("type").is_some_and(|t| t == "permission-mode")
        {
            valid_since = Some(objects.len());
        }
    }
    if let Some(id) = through {
        if let Some(at) = objects.iter().position(|(uuid, _)| uuid == id) {
            objects.truncate(at + 1);
        }
    }
    let read = on_chain(&objects, &mut valid_since);
    let mut local_prefix = true;
    let mut positions = std::collections::HashMap::new();
    for (index, ((uuid, object), read)) in objects.into_iter().zip(read).enumerate() {
        if !read {
            continue;
        }
        // An api_error row links the chain but bears on no record, mode or recipient.
        if is_api_error(&object) {
            copy(object, last_mode, context_anchor);
            leaf = Some(uuid);
            continue;
        }
        let recipient = object
            .get("recipient")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut record = decode(&object);
        if let Some((session, workspace)) = scope {
            let local = object.get("sessionId").and_then(Value::as_str) == Some(session);
            let local_shell = object.get("entrypoint").is_some_and(|v| v == "cli")
                && object
                    .get("cwd")
                    .and_then(Value::as_str)
                    .is_some_and(|cwd| same_folder(cwd, workspace));
            // Only a question switch depends on every record leading up to it.
            local_prefix &= local && local_shell && record.is_some();
            if !local || record.is_none() {
                last_mode = None;
                mode = None;
            } else if matches!(
                record,
                Some(Record::Prompt { .. } | Record::PermissionMode { .. })
            ) {
                let mark = match &record {
                    Some(Record::PermissionMode { origin, .. }) => *origin,
                    _ => ModeOrigin::Unmarked,
                };
                let value = recorded_mode(&object);
                last_mode = value.map(|mode| (mode, mark));
                mode = match record {
                    Some(Record::PermissionMode {
                        origin: ModeOrigin::QuestionSwitch,
                        mode: Mode::AcceptEdits,
                    }) if local_prefix && valid_since.is_none() => Some(SavedMode::QuestionSwitch),
                    Some(
                        Record::Prompt { .. }
                        | Record::PermissionMode {
                            origin: ModeOrigin::Key,
                            ..
                        },
                    ) if local_shell && index >= valid_since.unwrap_or(0) => {
                        value.map(SavedMode::PromptOrKey)
                    }
                    _ => None,
                };
            } else if object.contains_key("permissionMode") {
                last_mode = None;
                mode = None;
            }
        }
        if let Some(Record::RewindSummary(boundary)) = &mut record {
            let range = &object["rewind"];
            if let Some(id) = range["cutUuid"].as_str() {
                let Some(&cut) = positions.get(id) else {
                    local_prefix = false;
                    continue;
                };
                boundary.cut = Some(cut);
            }
            boundary.omitted = range["omitted"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|id| positions.get(id.as_str()?).copied())
                .collect();
        }
        match &record {
            Some(Record::NoResponse) => context_anchor.observe(Default::default()),
            Some(Record::Message(Message::AssistantBlocks(blocks))) if !blocks.is_empty() => {
                let usage = &object["message"]["usage"];
                context_anchor.observe(crate::domain::turn::ContextUsage {
                    input_tokens: usage["input_tokens"].as_u64().unwrap_or_default(),
                    output_tokens: usage["output_tokens"].as_u64().unwrap_or_default(),
                    cache_creation_input_tokens: usage["cache_creation_input_tokens"]
                        .as_u64()
                        .unwrap_or_default(),
                    cache_read_input_tokens: usage["cache_read_input_tokens"]
                        .as_u64()
                        .unwrap_or_default(),
                });
            }
            Some(Record::Message(Message::Summary(_)) | Record::RewindSummary(_)) => {
                context_anchor = ContextAnchor::default()
            }
            _ => {}
        }
        if let Some(Record::Message(Message::UserBlocks(blocks))) = &record {
            keep_result(&object, blocks, &mut results);
        }
        copy(object, last_mode, context_anchor);
        let Some(record) = record else {
            continue;
        };
        if records.is_empty() {
            common = recipient;
        } else if common != recipient && !matches!(record, Record::Notice(_)) {
            // A notice is written before the shell knows whom the conversation goes to.
            common = one_recipient(common, recipient);
        }
        positions.insert(uuid.clone(), records.len());
        records.push(record);
        leaf = Some(uuid);
    }
    Decoded {
        records,
        results,
        context_anchor,
        recipient: common,
        leaf,
        mode,
        last_mode,
    }
}

/// Adds what `object`, whose message is `blocks`, keeps of a call's result beside its text.
pub(super) fn keep_result(
    object: &Map<String, Value>,
    blocks: &[Content],
    results: &mut KeptResults,
) {
    let set = |name: &str| object.get(name) == Some(&Value::Bool(true));
    if set("holdsPersonsWords") {
        let id = object.get("sourceToolUseID").and_then(Value::as_str);
        if let (Some(id), Some(Content::Text(words))) = (id, blocks.first()) {
            results.entry(id.to_owned()).or_default().words = Some(words.clone());
        }
        return;
    }
    let Some(Content::ToolResult(result)) = blocks.first() else {
        return;
    };
    let refused = (object.get("permissionDecision")).filter(|d| d["decision"] == "reject");
    let by_user = (object.get("toolUseResult")).is_some_and(|used| used == REJECTED_USE);
    let before_run = set("toolDenialBeforeRun");
    let kept = Kept {
        // A command's object says what the text says, but for the files it changed; so do a tool
        // server's blocks, and that of a refused call that it was refused.
        used: (object.get("toolUseResult"))
            .filter(|used| !by_user && !used.is_array())
            .and_then(|used| match used.get("stdout") {
                Some(_) => used
                    .get("bashEditDiff")
                    .map(|diff| serde_json::json!({"bashEditDiff": diff})),
                None => Some(used.clone()),
            }),
        rejected: by_user && before_run,
        stopped: by_user && !before_run,
        hook: refused.is_some_and(|decision| decision["source"] == "hook"),
        redirection: refused
            .filter(|decision| decision["reasonType"] == "subcommandResults")
            .and_then(|decision| rule_source_from(decision["ruleSource"].as_str()?)),
        words: None,
    };
    if kept != Kept::default() {
        results.insert(result.tool_use_id.clone(), kept);
    }
}

/// The recipient two records share when one is the other with the shell's mark, which stays:
/// print mode writes none. Any other difference leaves the history without a common one.
fn one_recipient(one: Option<String>, other: Option<String>) -> Option<String> {
    let (one, other) = (one?, other?);
    if one.strip_prefix("shell:") == Some(other.as_str()) {
        Some(one)
    } else {
        (other.strip_prefix("shell:") == Some(one.as_str())).then_some(other)
    }
}

/// Which of the records, in the file's order, lead to the last one. A restore leaves the turns
/// it removed in the file, and the prompt after it names the record before them as its parent
/// (fixtures/sessions/rewind-conversation-120x40.json): the records between the two are not
/// read. A record whose parent is no earlier record of the file follows the one before it, as
/// every record did before the parents were read.
fn on_chain(
    objects: &[(String, Map<String, Value>)],
    valid_since: &mut Option<usize>,
) -> Vec<bool> {
    let places: std::collections::HashMap<&str, usize> = objects
        .iter()
        .enumerate()
        .map(|(at, (uuid, _))| (uuid.as_str(), at))
        .collect();
    let mut read = vec![false; objects.len()];
    let mut next = objects.len().checked_sub(1);
    while let Some(at) = next {
        read[at] = true;
        if objects[at].1.get("parentUuid") == Some(&Value::Null) {
            break;
        }
        let parent = objects[at].1.get("parentUuid").and_then(Value::as_str);
        next = parent
            .and_then(|parent| places.get(parent).copied())
            .filter(|parent| *parent < at)
            .or_else(|| {
                // Keep the history fallback, but it cannot establish mode ancestry.
                *valid_since = (*valid_since).max(Some(at));
                at.checked_sub(1)
            });
    }
    read
}

pub(super) fn checked_object(line: &[u8]) -> Option<Map<String, Value>> {
    let body = checked(std::str::from_utf8(line).ok()?)?;
    serde_json::from_str(&body).ok()
}

/// vAr counts a user row with text even when another block cannot be
/// decoded. Keep only its text for preview, never for history or dispatch.
pub(super) fn preview_record(record: &Map<String, Value>) -> Option<Record> {
    record_from(record).or_else(|| {
        if record.get("type")? != "user" {
            return None;
        }
        let blocks = record.get("message")?.get("content")?.as_array()?;
        let text = blocks
            .iter()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str().map(|s| Content::Text(s.to_owned())))
            .collect::<Vec<_>>();
        (!text.is_empty()).then_some(Record::Message(Message::UserBlocks(text)))
    })
}

#[cfg(test)]
mod tests {
    use super::super::{
        path,
        projects::saved,
        record::{blocks_from, with_checksum},
        tests::mode_store,
        Entrypoint, Projects, Writer,
    };
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::application::session::{Journal, Refusal, Saved, Store};
    use crate::domain::action::ToolResult;
    use crate::domain::journal;
    use serde_json::json;
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::path::PathBuf;
    use SavedMode::PromptOrKey;

    fn save_accept(store: &Projects, id: &str) -> Saved {
        let mut writer = store.create(id);
        writer
            .append_prompt(
                &Record::Prompt {
                    message: Message::User("First.".into()),
                    model: "p::m".into(),
                },
                Some(Mode::AcceptEdits),
            )
            .unwrap();
        store.find(id).unwrap()
    }

    #[test]
    fn resume_mode_other_workspace() {
        let scratch = Scratch::new("other-workspace");
        let mut store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        store.workspace = scratch.0.join("other");
        let found = store.find("parent").unwrap();
        assert_eq!(found.location, saved.location);
        assert_eq!(store.open(&found).unwrap().1.saved_mode, None);
        assert!(matches!(
            store.fork(&found, "child", true),
            Err(Refusal::CrossWorkspaceFork(_))
        ));
    }

    #[test]
    fn resume_mode_foreign_prompt() {
        let scratch = Scratch::new("foreign-mode");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let other = path(&store.data, &store.workspace, "other");
        fs::copy(saved.location, &other).unwrap();
        assert_eq!(
            store
                .open(&store.find("other").unwrap())
                .unwrap()
                .1
                .saved_mode,
            None
        );
    }

    #[test]
    fn resume_mode_missing_parent() {
        let scratch = Scratch::new("missing-parent");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let tail = json!({"uuid":"tail","type":"title","title":"Later",
            "parentUuid":"missing","sessionId":"parent","cwd":store.workspace,"entrypoint":"cli"});
        let line = with_checksum(tail.as_object().unwrap().clone());
        writeln!(
            OpenOptions::new()
                .append(true)
                .open(&saved.location)
                .unwrap(),
            "{line}"
        )
        .unwrap();
        let reopened = store.open(&saved).unwrap().1;
        assert_eq!(reopened.records.len(), 2);
        assert_eq!(reopened.saved_mode, None);
    }

    #[test]
    fn resume_mode_copied_prompt() {
        let scratch = Scratch::new("copied-mode");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let mut child = store.fork(&saved, "child", true).unwrap();
        assert_eq!(
            child.reopened.saved_mode,
            Some(PromptOrKey(Mode::AcceptEdits))
        );
        child.recorder.command("/help", &[]).unwrap();
        drop(child);
        let child = store.find("child").unwrap();
        assert_eq!(store.open(&child).unwrap().1.saved_mode, None);
    }

    #[test]
    fn resume_mode_copied_key() {
        let scratch = Scratch::new("copied-key");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        store
            .open(&saved)
            .unwrap()
            .0
            .append(&Record::PermissionMode {
                mode: Mode::Plan,
                origin: ModeOrigin::Key,
            })
            .unwrap();
        let mut child = store.fork(&saved, "child", true).unwrap();
        assert_eq!(child.reopened.saved_mode, Some(PromptOrKey(Mode::Plan)));
        child.recorder.command("/help", &[]).unwrap();
        drop(child);
        let child = store.find("child").unwrap();
        assert_eq!(store.open(&child).unwrap().1.saved_mode, None);
    }

    #[test]
    fn resume_mode_question_switch_prefix() {
        let scratch = Scratch::new("switch-prefix");
        let workspace = &scratch.0;
        let line = |v: &Value| with_checksum(v.as_object().unwrap().clone());
        let local = json!({"uuid":"a","parentUuid":null,"type":"title","title":"Here",
            "sessionId":"s","cwd":workspace,"entrypoint":"cli"});
        let switch = json!({"uuid":"b","parentUuid":"a","type":"permission-mode",
            "sessionId":"s","cwd":workspace,"entrypoint":"cli",
            "permissionMode":"acceptEdits","questionSwitch":true});
        let key = json!({"uuid":"k","parentUuid":"b","type":"permission-mode",
            "sessionId":"s","cwd":workspace,"entrypoint":"cli",
            "permissionMode":"plan","modeKey":true});
        let prompt = json!({"uuid":"p","parentUuid":"b","type":"user",
            "sessionId":"s","cwd":workspace,"entrypoint":"cli","model":"p::m",
            "message":{"content":"Next."},"permissionMode":"plan"});
        let read = |rows: &[&Value]| {
            let bytes = rows
                .iter()
                .map(|row| line(row))
                .collect::<Vec<_>>()
                .join("\n");
            decode_records(bytes.as_bytes(), "s", workspace, |_| {}).mode
        };
        let switched = Some(SavedMode::QuestionSwitch);
        assert_eq!(read(&[&local, &switch]), switched);
        for (field, value, after) in [
            ("sessionId", json!("other"), None),
            ("entrypoint", json!("print"), switched),
            ("cwd", json!(workspace.join("other")), switched),
            ("type", json!("unknown"), None),
        ] {
            let mut bad = local.clone();
            bad[field] = value;
            assert_eq!(read(&[&bad, &switch]), None, "{field}");
            for next in [&key, &prompt] {
                assert_eq!(read(&[&bad, &switch, next]), Some(PromptOrKey(Mode::Plan)));
            }
            bad["uuid"] = json!("c");
            bad["parentUuid"] = json!("b");
            assert_eq!(read(&[&local, &switch, &bad]), after, "{field}");
            bad["parentUuid"] = json!("a");
            assert_eq!(read(&[&local, &bad, &switch]), switched, "{field}");
        }
    }

    #[test]
    fn resume_mode_question_switch_then_equal_key() {
        let scratch = Scratch::new("switch-key");
        let store = mode_store(&scratch);
        let mut writer = store.create("session");
        writer
            .append_prompt(
                &Record::Prompt {
                    message: Message::User("Write.".into()),
                    model: "p::m".into(),
                },
                Some(Mode::Default),
            )
            .unwrap();
        writer
            .append(&Record::PermissionMode {
                mode: Mode::AcceptEdits,
                origin: ModeOrigin::QuestionSwitch,
            })
            .unwrap();
        drop(writer);
        let saved = store.find("session").unwrap();
        let key = Record::PermissionMode {
            mode: Mode::AcceptEdits,
            origin: ModeOrigin::Key,
        };
        let (mut writer, reopened) = store.open(&saved).unwrap();
        assert_eq!(reopened.saved_mode, Some(SavedMode::QuestionSwitch));
        writer.append(&key).unwrap();
        writer.append(&key).unwrap();
        drop(writer);
        let reopened = store.read(&saved);
        assert_eq!(reopened.saved_mode, Some(PromptOrKey(Mode::AcceptEdits)));
        assert_eq!(reopened.records.last(), Some(&key));
        assert_eq!(reopened.records.len(), 3);
    }

    #[test]
    fn resume_mode_copied_question_switch() {
        let scratch = Scratch::new("copied-switch");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let prompt = json!({"uuid":"a","parentUuid":null,"type":"user","model":"p::m",
            "message":{"content":"Write."},"permissionMode":"default"});
        let switch = json!({"uuid":"b","parentUuid":"a","type":"permission-mode",
            "permissionMode":"acceptEdits","questionSwitch":true});
        let line = |mut row: Value| {
            row["sessionId"] = json!("parent");
            row["cwd"] = json!(store.workspace);
            row["entrypoint"] = json!("cli");
            with_checksum(row.as_object().unwrap().clone())
        };
        std::fs::write(&saved.location, [line(prompt), line(switch)].join("\n")).unwrap();
        let mut child = store.fork(&saved, "child", true).unwrap();
        assert_eq!(child.reopened.saved_mode, Some(SavedMode::QuestionSwitch));
        child.recorder.command("/help", &[]).unwrap();
        drop(child);
        let child = store.find("child").unwrap();
        assert_eq!(store.open(&child).unwrap().1.saved_mode, None);
        let copy = fs::read_to_string(child.location).unwrap();
        assert!(copy.contains("permission-mode"));
        assert!(!copy.contains("questionSwitch"));
    }

    #[test]
    fn resume_mode_print_prompt_and_exit_clear_the_shell_mode() {
        let scratch = Scratch::new("mode-origins");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let (mut writer, _) =
            Writer::open(saved.location.clone(), &store.workspace, Entrypoint::Print).unwrap();
        writer
            .append_prompt(
                &Record::Prompt {
                    message: Message::User("Again.".into()),
                    model: "p::m".into(),
                },
                None,
            )
            .unwrap();
        assert_eq!(store.read(&saved).saved_mode, None);
        writer
            .append(&Record::PermissionMode {
                mode: Mode::AcceptEdits,
                origin: ModeOrigin::Unmarked,
            })
            .unwrap();
        drop(writer);
        assert_eq!(store.open(&saved).unwrap().1.saved_mode, None);
    }

    #[test]
    fn resume_mode_unmarked_tail_preserves_history() {
        let scratch = Scratch::new("mode-tail");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let (mut writer, reopened) = store.open(&saved).unwrap();
        assert_eq!(reopened.saved_mode, Some(PromptOrKey(Mode::AcceptEdits)));
        let before = reopened.history;
        writer
            .append(&Record::PermissionMode {
                mode: Mode::Plan,
                origin: ModeOrigin::Unmarked,
            })
            .unwrap();
        drop(writer);
        let reopened = store.open(&saved).unwrap().1;
        assert_eq!(reopened.saved_mode, None);
        assert!(matches!(
            reopened.records.last(),
            Some(Record::PermissionMode {
                mode: Mode::Plan,
                origin: ModeOrigin::Unmarked
            })
        ));
        assert_eq!(reopened.history, before);
    }

    #[test]
    fn resume_mode_kept_after_a_hook_context() {
        // A PostToolUse hook's added context is one system message record, one line.
        let scratch = Scratch::new("mode-hook-context");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let before = fs::read_to_string(&saved.location).unwrap().lines().count();
        let context = Record::Message(Message::System(
            "PostToolUse:Write hook additional context: CONTEXT".into(),
        ));
        let (mut writer, _) = store.open(&saved).unwrap();
        writer.append(&context).unwrap();
        drop(writer);
        let text = fs::read_to_string(&saved.location).unwrap();
        assert_eq!(text.lines().count(), before + 1);
        let reopened = store.open(&saved).unwrap().1;
        assert_eq!(reopened.saved_mode, Some(PromptOrKey(Mode::AcceptEdits)));
        assert_eq!(reopened.records.last(), Some(&context));
    }

    /// An api_error row links the reply to the prompt but is no record: a reopened Session keeps
    /// its records and mode, and its next record follows the reply
    /// (fixtures/print/retry-after-http-date-529-500.json).
    #[test]
    fn an_api_error_row_links_the_chain_but_is_no_record() {
        let scratch = Scratch::new("mode-api-error");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "parent");
        let before = store.open(&saved).unwrap().1.records;
        let (mut writer, _) = store.open(&saved).unwrap();
        let body = r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#;
        let retrying = crate::domain::retry::Retrying {
            attempt: 1,
            max_retries: 10,
            delay: std::time::Duration::from_millis(512),
            error: crate::domain::turn::TurnError::Answered(Box::new(
                crate::domain::turn::Answer {
                    status: 529,
                    message: "Overloaded".into(),
                    body: body.into(),
                    request_id: Some("req_1".into()),
                    ..Default::default()
                },
            )),
        };
        writer.provider_error(&retrying).unwrap();
        let reply = Record::Message(Message::AssistantBlocks(vec![Content::Text(
            "Hello.".into(),
        )]));
        writer.append(&reply).unwrap();
        drop(writer);
        let text = fs::read_to_string(&saved.location).unwrap();
        let rows: Vec<Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let at = rows
            .iter()
            .position(|row| row["subtype"] == "api_error")
            .unwrap();
        let row = &rows[at];
        assert_eq!(row["parentUuid"], rows[at - 1]["uuid"]);
        assert_eq!(rows[at + 1]["parentUuid"], row["uuid"]);
        assert_eq!(
            row["error"],
            json!({"message": format!("529 {body}"), "status": 529, "requestId": "req_1",
                "formatted": "529 Overloaded", "connection": null, "isNetworkDown": false,
                "rateLimits": null, "noResponse": null})
        );
        assert_eq!(
            (
                &row["retryInMs"],
                &row["retryAttempt"],
                &row["maxRetries"],
                &row["source"]
            ),
            (&json!(512), &json!(1), &json!(10), &json!("request_retry"))
        );
        let (mut writer, reopened) = store.open(&saved).unwrap();
        assert_eq!(reopened.saved_mode, Some(PromptOrKey(Mode::AcceptEdits)));
        assert_eq!(reopened.records, [before, vec![reply]].concat());
        writer.append(&Record::Title("Next".into())).unwrap();
        let text = fs::read_to_string(&saved.location).unwrap();
        let last: Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
        assert_eq!(last["parentUuid"], rows[at + 1]["uuid"]);
    }

    #[test]
    fn resume_mode_duplicate_check_follows_rewind() {
        let scratch = Scratch::new("mode-rewind");
        let store = mode_store(&scratch);
        let saved = save_accept(&store, "session");
        let (mut writer, _) = store.open(&saved).unwrap();
        writer
            .append_prompt(
                &Record::Prompt {
                    message: Message::User("Discard.".into()),
                    model: "p::m".into(),
                },
                Some(Mode::Plan),
            )
            .unwrap();
        drop(writer);
        let (mut writer, _) = store.open(&saved).unwrap();
        writer.rewind(1).unwrap();
        writer
            .append(&Record::PermissionMode {
                mode: Mode::Plan,
                origin: ModeOrigin::Key,
            })
            .unwrap();
        drop(writer);
        let reopened = store.read(&saved);
        assert!(matches!(
            reopened.records.last(),
            Some(Record::PermissionMode {
                mode: Mode::Plan,
                origin: ModeOrigin::Key
            })
        ));
        assert_eq!(reopened.saved_mode, Some(PromptOrKey(Mode::Plan)));
        assert_eq!(reopened.records.len(), 2);
    }

    #[test]
    fn resume_mode_canonical_names_only() {
        let row = |name: &str| {
            let object = json!({"type":"permission-mode","permissionMode":name});
            record_from(object.as_object().unwrap())
        };
        for mode in [
            Mode::Default,
            Mode::AcceptEdits,
            Mode::Plan,
            Mode::DontAsk,
            Mode::BypassPermissions,
        ] {
            assert_eq!(
                row(mode.name()),
                Some(Record::PermissionMode {
                    mode,
                    origin: ModeOrigin::Unmarked
                })
            );
        }
        assert_eq!(row("manual"), None);
    }

    #[test]
    fn resume_mode_reads_only_the_last_reliable_mode_on_the_active_chain() {
        let scratch = Scratch::new("resume-mode");
        let store = mode_store(&scratch);
        let path = scratch.0.join("session.jsonl");
        let line = |mut value: Value| {
            value["sessionId"] = json!("session");
            value["cwd"] = json!(store.workspace);
            value["entrypoint"] = json!("cli");
            with_checksum(value.as_object().unwrap().clone())
        };
        let accept = line(json!({"uuid":"a","type":"user","model":"p::m",
            "message":{"content":"Edit."},"permissionMode":"acceptEdits"}));
        let plan = line(
            json!({"uuid":"b","parentUuid":"a","type":"user","model":"p::m",
            "message":{"content":"Plan."},"permissionMode":"plan"}),
        );
        let abandoned = line(
            json!({"uuid":"c","parentUuid":"b","type":"user","model":"p::m",
            "message":{"content":"Changed."},"permissionMode":"acceptEdits"}),
        );
        let branch = line(json!({"uuid":"d","parentUuid":"b","type":"title","title":"Branch"}));
        let read = |lines: &[&str]| {
            fs::write(&path, lines.join("\n")).unwrap();
            store.open(&saved(&path).unwrap()).unwrap().1.saved_mode
        };
        assert_eq!(read(&[&accept]), Some(PromptOrKey(Mode::AcceptEdits)));
        assert_eq!(
            read(&[&accept, &plan, &abandoned, &branch]),
            Some(PromptOrKey(Mode::Plan))
        );
        assert_eq!(
            read(&[&accept, &plan, &abandoned]),
            Some(PromptOrKey(Mode::AcceptEdits))
        );
        for bad in [
            // A legacy question switch and a plan approval are indistinguishable.
            line(
                json!({"uuid":"b","parentUuid":"a","type":"permission-mode","permissionMode":"acceptEdits"}),
            ),
            line(
                json!({"uuid":"b","parentUuid":"a","type":"permission-mode","permissionMode":"acceptEdits","questionSwitch":"true"}),
            ),
            line(
                json!({"uuid":"b","parentUuid":"a","type":"permission-mode","permissionMode":"acceptEdits","questionSwitch":true,"modeKey":true}),
            ),
            line(
                json!({"uuid":"b","parentUuid":"a","type":"permission-mode","permissionMode":"plan","questionSwitch":true}),
            ),
            line(
                json!({"uuid":"b","parentUuid":"a","type":"permission-mode","permissionMode":"future"}),
            ),
            line(json!({"uuid":"b","parentUuid":"a","type":"permission-mode"})),
            line(
                json!({"uuid":"b","parentUuid":"a","type":"user","model":"p::m",
                "message":{"content":"Next."},"permissionMode":false}),
            ),
            plan.replace("Plan.", "damaged"),
            "{".into(),
        ] {
            assert_eq!(read(&[&accept, &bad]), None, "{bad}");
        }
    }

    #[test]
    fn tool_search_malformed_flag_keeps_siblings_on_reopen() {
        use crate::adapters::output::tools::Local;
        use crate::application::tools::Actions;
        use crate::domain::permission::{Places, Policy};

        let hit = |name| {
            format!(
                "<functions>\n<function>{}</function>\n</functions>",
                json!({"name":name,"description":"tool","parameters":{}})
            )
        };
        let calls = json!({"uuid":"a","type":"assistant","message":{"content":[
            {"type":"tool_use","id":"r","name":"Read","input":{}},
            {"type":"tool_use","id":"s","name":"ToolSearch","input":{}},
            {"type":"tool_use","id":"t","name":"ToolSearch","input":{}}
        ]}});
        let results = json!({"uuid":"b","parentUuid":"a","type":"user","message":{"content":[
            {"type":"tool_result","tool_use_id":"r","outcome":"ran","content":"read","is_error":null},
            {"type":"tool_result","tool_use_id":"s","outcome":"ran","content":hit("WebFetch"),"is_error":null},
            {"type":"text","text":"sibling"},
            {"type":"tool_result","tool_use_id":"t","outcome":"ran","content":hit("NotebookEdit")}
        ]}});
        let bytes = [calls, results]
            .map(|v| with_checksum(v.as_object().unwrap().clone()))
            .join("\n");
        let reopened =
            journal::reopen(decode_records(bytes.as_bytes(), "s", Path::new("."), |_| {}).records);
        assert_eq!(
            reopened.history[1],
            Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::ran("r", "read", None)),
                Content::ToolResult(ToolResult::ran("s", hit("WebFetch"), None)),
                Content::Text("sibling".into()),
                Content::ToolResult(ToolResult::ran("t", hit("NotebookEdit"), None)),
            ])
        );
        let places = Places {
            working: vec![PathBuf::from("ws")],
            home: None,
        };
        let actions = Actions::new(Policy::default(), places, Local::new(|_| None, false));
        actions.restore_tools(&reopened.records);
        assert!(!actions.offered().iter().any(|t| t.name == "WebFetch"));
        assert!(actions.offered().iter().any(|t| t.name == "NotebookEdit"));
    }

    #[test]
    fn tool_search_malformed_error_flag_is_not_a_success() {
        for invalid in [json!("false"), json!(null), json!(0)] {
            let result = json!({"type":"tool_result","tool_use_id":"s","outcome":"ran",
                "content":"<functions>\n<function>{\"name\":\"WebFetch\"}</function>\n</functions>",
                "is_error":invalid});
            assert!(blocks_from(&[result]).is_none());
        }
    }
}
