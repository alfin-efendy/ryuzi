//! The Messages API request and its wire messages, tools and content blocks.

use serde_json::{json, Map, Value};

use crate::application::retry::Streaming;
use crate::application::tools::{
    web_search::{Domains, Search},
    ToolSpec,
};
use crate::domain::action::{Content, Image, Outcome, ResultBlock, ToolResult, ToolUse};
use crate::domain::context::Context;
use crate::domain::session::Message;
use crate::domain::turn::reminder;

/// One request's content: the Model ID, unchanged, the messages, the tools offered and the
/// context around the messages.
#[derive(Clone, Copy)]
pub(super) struct Outbound<'a> {
    pub(super) search: Option<&'a Search<'a>>,
    pub(super) model: &'a str,
    pub(super) messages: &'a [Message],
    pub(super) tools: &'a [ToolSpec],
    pub(super) context: &'a Context,
}

impl Outbound<'_> {
    pub(super) fn has_system_turn(&self) -> bool {
        // request_body inserts the environment after the first user prompt.
        self.messages.iter().any(|message| match message {
            Message::System(_) => true,
            Message::User(_) | Message::ExpandedPrompt { .. } => self.context.environment.is_some(),
            _ => false,
        })
    }
}

/// A message's content on the wire: a string, as the environment message and a mention's Read
/// call are, a typed prompt alone in its message, or content blocks.
enum Wire {
    Text(String),
    /// A prompt, sent as a string as the comparator sends an earlier typed prompt (lane TIP-tools,
    /// evidence a75c6c38-89e8-4545-ad7d-9918c8819caf); a user message next to it joins it as one
    /// text block.
    Prompt(String),
    Blocks(Vec<Value>),
}

impl Wire {
    /// Whether a user message next to this one joins it: blocks and a prompt do.
    fn joins(&self) -> bool {
        matches!(self, Wire::Prompt(_) | Wire::Blocks(_))
    }

    /// This content as blocks, a prompt or a string as its one text block.
    fn into_blocks(self) -> Vec<Value> {
        match self {
            Wire::Text(text) | Wire::Prompt(text) => vec![json!({"type": "text", "text": text})],
            Wire::Blocks(blocks) => blocks,
        }
    }
}

pub(super) fn tool_definitions(tools: &[ToolSpec]) -> Vec<Value> {
    tools
        .iter()
        .map(|tool| {
            let schema: Value = serde_json::from_str(tool.schema).unwrap_or(Value::Null);
            json!({"name": tool.name, "description": tool.description, "input_schema": schema})
        })
        .collect()
}

/// The comparator's defaults (2.1.337, `Av` and the baked catalog), and for the Models newer than
/// it the ones Anthropic documents (ADR 0099). The Provider's own limit overrides this in
/// `exchange`. Normalize only for the lookup.
pub(super) fn default_output_tokens(model: &str) -> u64 {
    let id = model.to_ascii_lowercase().replace('.', "-");
    let id = id.trim_end_matches("[1m]").trim_end_matches("[2m]");
    let id = match id.rsplit_once(['-', '@']) {
        Some((base, date)) if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) => base,
        _ => id,
    };
    let id = id.trim_end_matches("-latest").trim_end_matches("-fast");
    match id.strip_suffix("-0").unwrap_or(id) {
        "claude-3-opus" | "claude-3-haiku" => 4096,
        "claude-3-sonnet" | "claude-3-5-haiku" | "claude-3-5-sonnet" => 8192,
        "claude-opus-4-6" | "claude-opus-4-7" | "claude-opus-4-8" | "claude-opus-5"
        | "claude-sonnet-5" | "claude-fable-5" | "claude-fable-5-1" | "claude-mythos-5"
        | "claude-mythos-5-1" => 64000,
        "claude-opus-5-5" | "claude-sonnet-5-5" | "claude-haiku-5-5" | "claude-fable-5-2"
        | "claude-mythos-5-2" | "claude-opus-5-6" | "claude-sonnet-5-6" => 128000,
        _ => 32000,
    }
}

/// The request: the Model ID unchanged, the messages, the system field, the tools offered with
/// their input schemas when there are any, thinking off and a streamed reply, or with
/// `Streaming::Off` the same request with `stream` false. A text message is its one text block,
/// and block messages of the same role in a row join into one, as a user's prompt after an
/// interrupted tool call joins the rejection (fixtures/terminal/esc-during-tool-call-120x40.json).
/// A follow-up's prompt gains a LF and its text follows as a system reminder in the same message
/// (fixtures/print/no-content-block-follow-up.json).
///
/// The context goes where the comparator puts it (fixtures/context/*-print.json, ADR 0044): its
/// reminders open the first prompt's message, before the prompt and after any mention's Read
/// result; its environment message follows that message; and its system blocks form the system
/// field after the messages. The last block of the last message carries the comparator's one
/// message cache marker, `cache_control` ephemeral, as its last member: a tool_result or a prompt
/// that ends the request carries it (fixtures/context/read-tool-results-print.json,
/// fixtures/print/stream-json-input-batching.json), and a block it ended in an earlier request no
/// longer does (ancestor-local-user-print.json); a string message, and a typed prompt alone in its
/// message, is sent as a string unless it is last, when it becomes one text block carrying it
/// (prompt-sources-print.json; lane TIP-tools, evidence a75c6c38-89e8-4545-ad7d-9918c8819caf).
/// Without an environment message, which takes the marker after the first prompt, a request of
/// one message carries none on its blocks.
pub(super) fn request_body(
    request: &Outbound<'_>,
    follow_up: Option<&str>,
    streaming: Streaming,
) -> String {
    let max_tokens = default_output_tokens(request.model);
    if let Some(search) = request.search {
        let mut tool = json!({"type":"web_search_20250305","name":"web_search","max_uses":8});
        match &search.domains {
            Some(Domains::Allowed(names)) => tool["allowed_domains"] = json!(names),
            Some(Domains::Blocked(names)) => tool["blocked_domains"] = json!(names),
            None => {}
        }
        return json!({
            "model":request.model,
            "system":"Use web search to answer the query. Cite the pages you rely on.",
            "messages":[{"role":"user","content":[{"type":"text","text":format!("Perform a web search for the query: {}",search.query)}]}],
            "tools":[tool],"tool_choice":{"type":"auto"},"max_tokens":max_tokens,"stream":streaming==Streaming::On
        }).to_string();
    }
    let context = request.context;
    let breakpoint = || json!({"type": "ephemeral"});
    let messages = wire_messages(request.messages, context, follow_up);
    let system = match context.system.as_slice() {
        [] => String::new(),
        blocks => {
            let blocks: Vec<Value> = blocks
                .iter()
                .map(|block| match block.cached {
                    true => {
                        json!({"type": "text", "text": block.text, "cache_control": breakpoint()})
                    }
                    false => json!({"type": "text", "text": block.text}),
                })
                .collect();
            format!(r#","system":{}"#, Value::from(blocks))
        }
    };
    let tools = match request.tools {
        [] => String::new(),
        tools => {
            let tools = tool_definitions(tools);
            format!(r#","tools":{}"#, Value::from(tools))
        }
    };
    format!(
        r#"{{"model":{},"messages":{}{system}{tools},"max_tokens":{max_tokens},"thinking":{{"type":"disabled"}},"stream":{}}}"#,
        Value::from(request.model),
        Value::from(messages),
        streaming == Streaming::On
    )
}

/// Extend only existing wire breakpoints. A nested tool input or schema
/// may itself have a member named cache_control.
pub(super) fn extend_cache(body: &mut Value, short_messages: bool) {
    fn extend(blocks: &mut Value) {
        for block in blocks.as_array_mut().into_iter().flatten() {
            if let Some(mark) = block.get_mut("cache_control") {
                mark["ttl"] = json!("1h");
            }
        }
    }
    for field in ["system", "tools"] {
        if let Some(blocks) = body.get_mut(field) {
            extend(blocks);
        }
    }
    if !short_messages {
        for message in body["messages"].as_array_mut().into_iter().flatten() {
            extend(&mut message["content"]);
        }
    }
}

/// Share message and content-block serialization with explicit token counts.
/// Counting supplies an empty context because those sections are counted separately.
pub(super) fn wire_messages(
    messages: &[Message],
    context: &Context,
    follow_up: Option<&str>,
) -> Vec<Value> {
    // What a follow-up's text joins: the last message, before any system message after it.
    let last = messages
        .iter()
        .rposition(|message| !matches!(message, Message::System(_)));
    let typed =
        |message: &Message| matches!(message, Message::User(_) | Message::ExpandedPrompt { .. });
    // The reminders open the first prompt's message, or a command the user ran in shell mode
    // before it; the environment follows the first typed prompt
    // (fixtures/terminal/composer-shell-mode-120x40.json, cx-bang requests 1 and 3).
    let first_prompt = messages
        .iter()
        .position(|message| typed(message) || is_shell_input(message));
    let first_typed = messages.iter().position(typed);
    let text = |text: &str| json!({"type": "text", "text": text});
    let mut wire: Vec<(&str, Wire)> = Vec::new();
    let mut environment_after = None;
    for (at, message) in messages.iter().enumerate() {
        let reminders = || {
            if Some(at) == first_prompt {
                context
                    .reminders
                    .iter()
                    .map(|reminder| text(reminder))
                    .collect()
            } else {
                Vec::new()
            }
        };
        let parts: Vec<(&str, Wire)> = match message {
            Message::Summary(text) => vec![("user", Wire::Text(text.clone()))],
            Message::User(prompt) => {
                let mut blocks = reminders();
                let content = match follow_up.filter(|_| Some(at) == last) {
                    Some(follow_up) => {
                        blocks.push(text(&format!("{prompt}\n")));
                        blocks.push(text(&reminder(follow_up)));
                        Wire::Blocks(blocks)
                    }
                    None if blocks.is_empty() => Wire::Prompt(prompt.clone()),
                    None => {
                        blocks.push(text(prompt));
                        Wire::Blocks(blocks)
                    }
                };
                vec![("user", content)]
            }
            Message::ExpandedPrompt { metadata, body, .. } => {
                let mut blocks = reminders();
                blocks.push(text(metadata));
                if !body.is_empty() {
                    blocks.push(text(body));
                }
                if let Some(follow_up) = follow_up.filter(|_| Some(at) == last) {
                    blocks.push(text(&reminder(follow_up)));
                }
                vec![("user", Wire::Blocks(blocks))]
            }
            Message::Assistant(reply) => vec![("assistant", Wire::Blocks(vec![text(reply)]))],
            Message::AssistantBlocks(content) => {
                vec![(
                    "assistant",
                    Wire::Blocks(content.iter().map(block).collect()),
                )]
            }
            Message::UserBlocks(content) => {
                let mut blocks = match is_shell_input(message) {
                    true => reminders(),
                    false => Vec::new(),
                };
                blocks.extend(content.iter().map(block));
                if let Some(follow_up) = follow_up.filter(|_| Some(at) == last) {
                    blocks.push(text(&reminder(follow_up)));
                }
                vec![("user", Wire::Blocks(blocks))]
            }
            // A system message keeps its place in the history, as the comparator sends the
            // working directories an answer added (fixtures/authorization/
            // bash-repeat-approval-120x40.json, the path case).
            Message::System(update) => vec![("system", Wire::Text(update.clone()))],
            // A mention's files, as if the Model had called Read: each call in a message of its
            // own, then the results, which join the prompt's message
            // (fixtures/context/file-mentions-print.json).
            Message::Attached(files) => {
                let mut parts: Vec<(&str, Wire)> = files
                    .iter()
                    .map(|file| ("user", Wire::Text(file.call())))
                    .collect();
                let results = files.iter().map(|file| text(&file.result())).collect();
                parts.push(("user", Wire::Blocks(results)));
                parts
            }
        };
        for (role, content) in parts {
            match wire.last_mut() {
                Some((previous, joined))
                    if *previous == role && joined.joins() && content.joins() =>
                {
                    let mut blocks =
                        std::mem::replace(joined, Wire::Blocks(Vec::new())).into_blocks();
                    // A shell command's output that another block follows ends with a line
                    // break (fixtures/terminal/composer-shell-tab-and-silent-120x40.json, silent).
                    if let Some(Value::String(text)) =
                        blocks.last_mut().and_then(|last| last.get_mut("text"))
                    {
                        if at > 0
                            && is_shell_input(&messages[at - 1])
                            && text.ends_with("</bash-stderr>")
                        {
                            text.push('\n');
                        }
                    }
                    blocks.extend(content.into_blocks());
                    *joined = Wire::Blocks(blocks);
                }
                _ => wire.push((role, content)),
            }
        }
        if Some(at) == first_typed {
            environment_after = Some(wire.len());
        }
    }
    if let (Some(at), Some(environment)) = (environment_after, &context.environment) {
        wire.insert(at, ("system", Wire::Text(environment.clone())));
    }
    let breakpoint = || json!({"type": "ephemeral"});
    let count = wire.len();
    let marked = count > 1;
    let cache_end = count.saturating_sub(usize::from(context.compacting));
    wire.into_iter()
        .enumerate()
        .map(|(at, (role, content))| {
            let content = match (content, marked && at + 1 == cache_end) {
                // A prompt alone in the request stays one text block, with no marker.
                (Wire::Prompt(text), false) if !marked => json!([{"type": "text", "text": text}]),
                (Wire::Text(text) | Wire::Prompt(text), false) => Value::from(text),
                (Wire::Text(text) | Wire::Prompt(text), true) => {
                    json!([{"type": "text", "text": text, "cache_control": breakpoint()}])
                }
                (Wire::Blocks(blocks), false) => Value::from(blocks),
                (Wire::Blocks(mut blocks), true) => {
                    if let Some(Value::Object(last)) = blocks.last_mut() {
                        last.insert("cache_control".to_owned(), breakpoint());
                    }
                    Value::from(blocks)
                }
            };
            json!({"role": role, "content": content})
        })
        .collect()
}

/// Whether `message` holds a command the user ran in the composer's shell mode: its blocks start
/// with its input or with the caveat before it; or /subtask's line, which the reminders
/// open as they open a shell command (fixtures/background/subtask-command-120x40.json,
/// emptyCommandBlocks).
fn is_shell_input(message: &Message) -> bool {
    let Message::UserBlocks(content) = message else {
        return false;
    };
    matches!(content.first(), Some(Content::Text(text))
        if text.starts_with("<bash-input>")
            || text.starts_with("<local-command-caveat>")
            || text.starts_with("<command-name>/subtask</command-name>"))
}

/// A content block as the Messages API takes it. A tool_result's members follow the
/// comparator's order: type, content, is_error, tool_use_id for a call that did not run or whose
/// outcome is unknown (fixtures/sessions/print-killed-action.json, evidence
/// ecb5d2b3-6730-4b17-8251-e077c08372ab);
/// tool_use_id, type, content, then is_error when the tool's result says it, for one that ran
/// (fixtures/authorization/bash-default-deny-print.json, bash-allowed-tools-print.json and
/// write-default-and-accept-edits-print.json).
fn block(content: &Content) -> Value {
    match content {
        Content::Text(text) => json!({"type": "text", "text": text}),
        Content::Thinking {
            thinking,
            signature,
            ..
        } => json!({"type": "thinking", "thinking": thinking, "signature": signature}),
        Content::ToolUse(call) => {
            json!({"type": "tool_use", "id": call.id, "name": call.name, "input": echoed(call)})
        }
        Content::ToolResult(result) => tool_result(result),
        // A pasted image: {type, source: {type, media_type, data}}
        // (fixtures/terminal/image-paste-120x40.json, request).
        Content::Image(image) => json!({
            "type": "image",
            "source": {"type": "base64", "media_type": image.media_type, "data": image.data},
        }),
    }
}

/// A tool use's input as the comparator sends it back in the history: as the history keeps it
/// (`kept`), except that an Edit's `replace_all` comes first (differential: `{replace_all,
/// file_path, old_string, new_string}` where the denial lists `{file_path, old_string,
/// new_string, replace_all}`).
fn echoed(call: &ToolUse) -> Map<String, Value> {
    match (call.name.as_str(), call.input.get("replace_all")) {
        ("Edit", Some(all)) => {
            let mut input = Map::new();
            input.insert("replace_all".to_owned(), all.clone());
            for (name, value) in &call.input {
                if name != "replace_all" {
                    input.insert(name.clone(), value.clone());
                }
            }
            input
        }
        _ => call.input.clone(),
    }
}

/// A tool_result carries a string, a single text block (SendMessage), or an image
/// with any surrounding caption and source (fixtures/context/read-tool-results-print.json).
fn tool_result(result: &ToolResult) -> Value {
    let ToolResult {
        tool_use_id,
        content,
        text_block,
        image,
        blocks,
        outcome,
    } = result;
    let picture = |image: &Image| {
        json!({
            "type": "image",
            "source": {"type": "base64", "data": image.data, "media_type": image.media_type},
        })
    };
    let content = match image {
        // A tool server's result: every text and picture, in the server's order.
        _ if !blocks.is_empty() => Value::Array(
            blocks
                .iter()
                .map(|block| match block {
                    ResultBlock::Text(text) => json!({"type": "text", "text": text}),
                    ResultBlock::Image(image) => picture(image),
                })
                .collect(),
        ),
        Some(image) => {
            let block = picture(image);
            match content.rsplit_once('\n') {
                Some((caption, source)) => json!([
                    {"type":"text","text":caption}, block, {"type":"text","text":source}
                ]),
                None => json!([block]),
            }
        }
        None if *text_block => json!([{"type": "text", "text": content}]),
        None => Value::from(content.as_str()),
    };
    // An error result that ran, such as a command's nonzero exit, has the members of one that
    // did not (fixtures/authorization/bash-failures-print.json).
    match outcome {
        Outcome::NotRun | Outcome::Unknown | Outcome::Ran(Some(true)) => json!({
            "type": "tool_result",
            "content": content,
            "is_error": true,
            "tool_use_id": tool_use_id,
        }),
        Outcome::Ran(Some(is_error)) => json!({
            "tool_use_id": tool_use_id,
            "type": "tool_result",
            "content": content,
            "is_error": is_error,
        }),
        Outcome::Ran(None) => json!({
            "tool_use_id": tool_use_id,
            "type": "tool_result",
            "content": content,
        }),
    }
}

/// A tool_result as records and requests write it.
pub fn tool_result_json(result: &ToolResult) -> String {
    tool_result(result).to_string()
}

/// No context, as a request without a workspace has.
#[cfg(test)]
static NONE: Context = Context {
    compacting: false,
    compaction_attempts: 0,
    system: Vec::new(),
    reminders: Vec::new(),
    environment: None,
};

#[cfg(test)]
pub(super) fn outbound<'a>(model: &'a str, messages: &'a [Message]) -> Outbound<'a> {
    Outbound {
        search: None,
        model,
        messages,
        tools: &[],
        context: &NONE,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::super::sse::read_events;
    use super::super::stream::Stream;
    use super::*;
    use crate::application::chat::Delta;
    use crate::domain::turn::{Block, Event};

    #[test]
    fn leading_rename_keeps_reminders_with_the_prompt() {
        let rename = "<command-name>/rename</command-name>";
        let history = [
            Message::UserBlocks(vec![Content::Text(rename.into())]),
            Message::User("Hello".into()),
        ];
        let context = Context {
            reminders: vec!["Reminder".into()],
            ..NONE.clone()
        };
        let wire = wire_messages(&history, &context, None);
        assert_eq!(wire[0]["content"][0]["text"], rename);
        assert_eq!(wire[0]["content"][1]["text"], "Reminder");
    }

    #[test]
    fn joining_prompts_preserves_a_literal_shell_tag() {
        let history = [
            Message::User("Explain </bash-stderr>".into()),
            Message::User("Give an example.".into()),
        ];
        let wire = wire_messages(&history, &NONE, None);
        assert_eq!(wire[0]["content"][0]["text"], "Explain </bash-stderr>");
    }

    #[test]
    fn prompts_around_a_removed_thinking_only_reply_join_on_resume() {
        use crate::domain::journal::{reopen, Record};

        // The durable copy omits a signed thinking block that would require redaction.
        let resumed = reopen(vec![
            Record::Message(Message::User("First.".into())),
            Record::Message(Message::AssistantBlocks(Vec::new())),
            Record::Message(Message::User("Second.".into())),
            Record::Message(Message::Assistant("Answer.".into())),
        ]);
        assert!(resumed.repairs.is_empty());
        let wire = wire_messages(&resumed.history, &NONE, None);
        assert_eq!(wire.len(), 2);
        assert_eq!(
            wire[0],
            json!({"role":"user","content":[
                {"type":"text","text":"First."},
                {"type":"text","text":"Second."}
            ]})
        );
        assert_eq!(wire[1]["role"], "assistant");
        assert_eq!(wire[1]["content"][0]["text"], "Answer.");
    }

    /// The request carries the tools after the messages, each with its name, description and
    /// input schema; content blocks keep their members' order, and messages of one role in a row
    /// join (ADR 0025; fixtures/authorization/bash-default-deny-print.json).
    #[test]
    fn tool_blocks_and_tools_are_sent_in_the_comparators_shapes() {
        let call = ToolUse {
            id: "t1".into(),
            name: "Bash".into(),
            input: serde_json::from_str(r#"{"command":"mkdir marker","description":"d"}"#).unwrap(),
        };
        let messages = [
            Message::User("Go.".into()),
            Message::AssistantBlocks(vec![Content::ToolUse(call)]),
            Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::not_run("t1", "No.")),
                Content::Text("[Request interrupted by user for tool use]\n".into()),
            ]),
            Message::User("Again.".into()),
        ];
        let tools = &crate::application::tools::TOOLS[..1];
        let request = Outbound {
            search: None,
            model: "m",
            messages: &messages,
            tools,
            context: &NONE,
        };
        let body = request_body(&request, None, Streaming::On);
        let names: Vec<String> = serde_json::from_str::<Map<String, Value>>(&body)
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(
            names,
            [
                "model",
                "messages",
                "tools",
                "max_tokens",
                "thinking",
                "stream"
            ]
        );
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(body["tools"][0]["name"], "Bash");
        assert_eq!(body["tools"][0]["input_schema"]["required"][0], "command");
        assert_eq!(body["messages"].as_array().unwrap().len(), 3);
        assert_eq!(
            body["messages"][1]["content"][0].to_string(),
            r#"{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"mkdir marker","description":"d"}}"#
        );
        assert_eq!(
            body["messages"][2]["content"].to_string(),
            r#"[{"type":"tool_result","content":"No.","is_error":true,"tool_use_id":"t1"},{"type":"text","text":"[Request interrupted by user for tool use]\n"},{"type":"text","text":"Again.","cache_control":{"type":"ephemeral"}}]"#
        );
        let ran = |is_error| ToolResult::ran("t2", "ok", is_error);
        assert_eq!(
            tool_result_json(&ran(Some(false))),
            r#"{"tool_use_id":"t2","type":"tool_result","content":"ok","is_error":false}"#
        );
        assert_eq!(
            tool_result_json(&ran(None)),
            r#"{"tool_use_id":"t2","type":"tool_result","content":"ok"}"#
        );
    }

    /// The request's one message cache marker is the last member of its last block: the
    /// tool_result that ends a tool loop's request (members tool_use_id, type, content,
    /// cache_control, or type, content, is_error, tool_use_id, cache_control), a system message
    /// that ends one, or a later prompt's follow-up reminder; no other block carries it, and a
    /// request of the first prompt alone, whose marker the comparator puts on the environment
    /// message after it, carries none (fixtures/context/read-tool-results-print.json,
    /// ancestor-local-user-print.json, fixtures/print/no-content-block-follow-up.json and
    /// stream-json-input-batching.json).
    #[test]
    fn the_last_block_of_the_request_carries_the_cache_marker() {
        let marked = |messages: &[Message], follow_up: Option<&str>| {
            let body: Value = serde_json::from_str(&request_body(
                &outbound("m", messages),
                follow_up,
                Streaming::On,
            ))
            .unwrap();
            let mut marks = Vec::new();
            for (at, message) in body["messages"].as_array().unwrap().iter().enumerate() {
                // A string carries no marker.
                let Some(blocks) = message["content"].as_array() else {
                    continue;
                };
                for (place, block) in blocks.iter().enumerate() {
                    if let Some(mark) = block.get("cache_control") {
                        assert_eq!(mark.to_string(), r#"{"type":"ephemeral"}"#);
                        let names: Vec<&String> = block.as_object().unwrap().keys().collect();
                        assert_eq!(names.last().unwrap().as_str(), "cache_control");
                        marks.push((at, place, names.len()));
                    }
                }
            }
            marks
        };
        let call = ToolUse {
            id: "t1".into(),
            name: "Read".into(),
            input: serde_json::from_str(r#"{"file_path":"a.txt"}"#).unwrap(),
        };
        let mut messages = vec![
            Message::User("Go.".into()),
            Message::AssistantBlocks(vec![Content::ToolUse(call)]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
                "t1", "1\ta", None,
            ))]),
        ];
        assert!(marked(&messages[..1], None).is_empty());
        assert!(marked(&messages[..1], Some("Answer.")).is_empty());
        assert_eq!(marked(&messages, None), [(2, 0, 4)]);
        messages[2] =
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run("t1", "No"))]);
        assert_eq!(marked(&messages, None), [(2, 0, 5)]);
        messages.push(Message::System("Added a folder.".into()));
        assert_eq!(marked(&messages, None), [(3, 0, 3)]);
        let prompts = [
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Three.".into()),
        ];
        assert_eq!(marked(&prompts, None), [(2, 0, 3)]);
        assert_eq!(marked(&prompts, Some("Answer.")), [(2, 1, 3)]);
    }

    /// The comparator sends a typed prompt that is not the request's last message as a string,
    /// and the last one as one text block with the marker; the first prompt's message keeps the
    /// reminders as blocks, and a prompt after an interrupted call joins the rejection's message
    /// (lane TIP-tools, evidence a75c6c38-89e8-4545-ad7d-9918c8819caf, repeat-ping: requests 5,
    /// 6 and 8; system-field.json).
    #[test]
    fn an_earlier_typed_prompt_is_sent_as_a_string() {
        let context = Context {
            compacting: false,
            compaction_attempts: 0,
            system: Vec::new(),
            reminders: vec!["<system-reminder>\nr\n</system-reminder>".into()],
            environment: Some("env".into()),
        };
        let call = ToolUse {
            id: "t1".into(),
            name: "Bash".into(),
            input: serde_json::from_str(r#"{"command":"mkdir m"}"#).unwrap(),
        };
        let messages = [
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Again.".into()),
            Message::AssistantBlocks(vec![Content::ToolUse(call)]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run("t1", "No."))]),
            Message::User("Once more.".into()),
        ];
        let contents = |messages: &[Message]| -> Vec<String> {
            let request = Outbound {
                search: None,
                model: "m",
                messages,
                tools: &[],
                context: &context,
            };
            let body: Value =
                serde_json::from_str(&request_body(&request, None, Streaming::On)).unwrap();
            body["messages"]
                .as_array()
                .unwrap()
                .iter()
                .map(|message| message["content"].to_string())
                .collect()
        };
        let text = |text: &str| format!(r#"{{"type":"text","text":"{text}"}}"#);
        let marked = |text: &str| {
            format!(r#"{{"type":"text","text":"{text}","cache_control":{{"type":"ephemeral"}}}}"#)
        };
        let reminder = text(r"<system-reminder>\nr\n</system-reminder>");
        assert_eq!(
            contents(&messages[..3]),
            [
                format!("[{reminder},{}]", text("One.")),
                r#""env""#.to_owned(),
                format!("[{}]", text("Two.")),
                format!("[{}]", marked("Again.")),
            ]
        );
        let all = contents(&messages);
        assert_eq!(all[3], r#""Again.""#);
        assert_eq!(
            all[5],
            format!(
                r#"[{{"type":"tool_result","content":"No.","is_error":true,"tool_use_id":"t1"}},{}]"#,
                marked("Once more.")
            )
        );
    }

    #[test]
    fn the_request_carries_the_prompt_unchanged_as_the_last_user_text_block() {
        let messages = [Message::User("Say \"hi\".\n".into())];
        let body: Value = serde_json::from_str(&request_body(
            &outbound("claude-opus-5-5", &messages),
            None,
            Streaming::On,
        ))
        .unwrap();
        assert_eq!(body["model"], "claude-opus-5-5");
        assert_eq!(body["messages"][0]["role"], "user");
        assert_eq!(body["messages"][0]["content"][0]["text"], "Say \"hi\".\n");
        assert_eq!(body["max_tokens"], 128000);
        assert_eq!(body["thinking"]["type"], "disabled");
        assert_eq!(body["stream"], true);
    }

    /// fixtures/terminal/image-paste-120x40.json, request: the prompt's text, then its pasted
    /// images, then the texts that name where each is stored, in one user message.
    #[test]
    fn a_prompts_pasted_images_join_its_message() {
        use crate::domain::action::Image;
        let image = |data: &str| {
            Content::Image(Image {
                media_type: "image/png".into(),
                data: data.into(),
            })
        };
        let messages = [
            Message::User("[Image #1] [Image #2]Describe it.".into()),
            Message::UserBlocks(vec![
                image("AAA"),
                image("BBB"),
                Content::Text(r"[Image: source: C:\t\1.png]".into()),
                Content::Text(r"[Image: source: C:\t\2.png]".into()),
            ]),
        ];
        let body: Value = serde_json::from_str(&request_body(
            &outbound("m", &messages),
            None,
            Streaming::On,
        ))
        .unwrap();
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
        let source = |data: &str| serde_json::json!({"type": "image", "source": {"type": "base64", "media_type": "image/png", "data": data}});
        assert_eq!(
            body["messages"][0]["content"],
            serde_json::json!([
                {"type": "text", "text": "[Image #1] [Image #2]Describe it."},
                source("AAA"),
                source("BBB"),
                {"type": "text", "text": r"[Image: source: C:\t\1.png]"},
                {"type": "text", "text": r"[Image: source: C:\t\2.png]"},
            ])
        );
        // The source's members are in the comparator's order.
        let block = body["messages"][0]["content"][1]["source"]
            .as_object()
            .unwrap();
        assert_eq!(
            block.keys().collect::<Vec<_>>(),
            ["type", "media_type", "data"]
        );
    }

    /// fixtures/protocols/mcp-image-result-blocks-print.json, case c: a tool server's result of
    /// two pictures with a text between them is sent block by block in the server's order.
    #[test]
    fn a_result_of_two_pictures_sends_both_in_order() {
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
        let source = |data: &str| serde_json::json!({"type": "image", "source": {"type": "base64", "data": data, "media_type": "image/png"}});
        let sent = tool_result(&result);
        assert_eq!(
            sent["content"],
            serde_json::json!([
                source("AAA"),
                {"type": "text", "text": "[Image: source: one.png]"},
                {"type": "text", "text": "BETWEEN"},
                source("BBB"),
                {"type": "text", "text": "[Image: source: two.png]"},
            ])
        );
    }

    /// fixtures/print/no-content-block-follow-up.json: the follow-up's prompt block gains a LF
    /// and the follow-up's text follows it, as a system reminder, in the same message.
    #[test]
    fn a_follow_up_adds_a_lf_to_the_prompt_and_its_text_as_a_system_reminder() {
        let messages = [
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Say hello.\n".into()),
        ];
        let body: Value = serde_json::from_str(&request_body(
            &outbound("m", &messages),
            Some("Nudge."),
            Streaming::On,
        ))
        .unwrap();
        let text = |text: &str| serde_json::json!({"type": "text", "text": text});
        // An earlier prompt with no reminders is a string, as the comparator sends it.
        assert_eq!(body["messages"][0]["content"], serde_json::json!("One."));
        assert_eq!(
            body["messages"][1]["content"],
            serde_json::json!([text("Two.")])
        );
        assert_eq!(
            body["messages"][2]["content"],
            serde_json::json!([
                text("Say hello.\n\n"),
                {
                    "type": "text",
                    "text": "<system-reminder>\nNudge.\n</system-reminder>",
                    "cache_control": {"type": "ephemeral"}
                }
            ])
        );
    }

    /// A follow-up after a tool round says why it was sent too: its text joins the message of the
    /// results, before a system message that follows them. Without it the same request went out
    /// again, and the Model thought up to the output limit once more. The recordings have no
    /// follow-up after tool use.
    #[test]
    fn a_follow_up_after_tool_results_joins_their_message() {
        use crate::domain::action::ToolResult;
        let results = Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
            "t1", "Done.", None,
        ))]);
        let update = Message::System("Now.".into());
        for messages in [vec![results.clone()], vec![results, update]] {
            let messages = [vec![Message::User("One.".into())], messages].concat();
            let body = request_body(&outbound("m", &messages), Some("Nudge."), Streaming::On);
            let body: Value = serde_json::from_str(&body).unwrap();
            let mut sent = body["messages"].as_array().unwrap().iter();
            let blocks = sent.find_map(|message| {
                let blocks = message["content"].as_array()?;
                (blocks.iter().any(|block| block["type"] == "tool_result")).then_some(blocks)
            });
            let told = blocks.unwrap().last().unwrap();
            let text = "<system-reminder>\nNudge.\n</system-reminder>";
            assert_eq!(told["text"], text);
        }
    }

    /// The context goes where the comparator puts it (fixtures/context/*-print.json, ADR 0044):
    /// the system field after the messages, the reminders before the first prompt and after a
    /// mention's Read result, the environment message after the first prompt's message as a
    /// string, and the cache breakpoint on the last block of the last message.
    #[test]
    fn the_context_goes_where_the_comparator_puts_it() {
        use crate::domain::context::{Attachment, Reading, SystemBlock};
        let context = Context {
            compacting: false,
            compaction_attempts: 0,
            system: vec![
                SystemBlock {
                    text: "client".into(),
                    cached: false,
                },
                SystemBlock {
                    text: "identity".into(),
                    cached: true,
                },
            ],
            reminders: vec!["r1".into(), "r2".into()],
            environment: Some("env".into()),
        };
        let attached = Attachment {
            path: std::path::PathBuf::from(r"D:\w\a.txt"),
            reading: Reading::Whole,
            numbered: "1\ta".into(),
        };
        let messages = [
            Message::Attached(vec![attached.clone()]),
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Three.".into()),
        ];
        let request = Outbound {
            search: None,
            model: "m",
            messages: &messages,
            tools: &[],
            context: &context,
        };
        let body = request_body(&request, None, Streaming::On);
        let names: Vec<String> = serde_json::from_str::<Map<String, Value>>(&body)
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(
            names,
            [
                "model",
                "messages",
                "system",
                "max_tokens",
                "thinking",
                "stream"
            ]
        );
        let body: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            body["system"],
            serde_json::json!([
                {"type": "text", "text": "client"},
                {"type": "text", "text": "identity", "cache_control": {"type": "ephemeral"}}
            ])
        );
        let text = |text: &str| serde_json::json!({"type": "text", "text": text});
        assert_eq!(
            body["messages"],
            serde_json::json!([
                {"role": "user", "content": attached.call()},
                {"role": "user", "content": [text(&attached.result()), text("r1"), text("r2"), text("One.")]},
                {"role": "system", "content": "env"},
                {"role": "assistant", "content": [text("Two.")]},
                {"role": "user", "content": [{"type": "text", "text": "Three.", "cache_control": {"type": "ephemeral"}}]},
            ])
        );
        // A string message that is last becomes one text block carrying the breakpoint.
        let messages = [Message::User("One.".into())];
        let request = Outbound {
            messages: &messages,
            ..request
        };
        let body: Value =
            serde_json::from_str(&request_body(&request, None, Streaming::On)).unwrap();
        assert_eq!(
            body["messages"][1]["content"],
            serde_json::json!([{"type": "text", "text": "env", "cache_control": {"type": "ephemeral"}}])
        );
    }

    #[test]
    fn nested_tool_data_is_not_a_system_turn() {
        let call = ToolUse {
            name: "Read".into(),
            id: "one".into(),
            input: serde_json::from_str(r#"{"role":"system"}"#).unwrap(),
        };
        let messages = [Message::AssistantBlocks(vec![Content::ToolUse(call)])];
        assert!(!outbound("fixture", &messages).has_system_turn());
        assert!(outbound("fixture", &[Message::System("update".into())]).has_system_turn());
        let context = Context {
            compacting: false,
            compaction_attempts: 0,
            environment: Some("workspace".into()),
            system: Vec::new(),
            reminders: Vec::new(),
        };
        let user = [Message::User("hello".into())];
        let request = Outbound {
            context: &context,
            ..outbound("fixture", &user)
        };
        assert!(request.has_system_turn());
    }

    #[test]
    fn request_body_keeps_the_system_turn_for_every_model() {
        // The comparator's shape, recorded by the parity fixtures. Folding for
        // models that reject system turns happens only in the subscription
        // body (`subscription_body`), never on the API-key path.
        let messages = [
            Message::User("One.".into()),
            Message::System("env".into()),
            Message::Assistant("Two.".into()),
            Message::User("Three.".into()),
        ];
        for model in [
            "claude-haiku-4-5-20251001",
            "claude-sonnet-4-6",
            "claude-opus-4-8",
        ] {
            let body: Value = serde_json::from_str(&request_body(
                &outbound(model, &messages),
                None,
                Streaming::On,
            ))
            .unwrap();
            assert_eq!(body["messages"][1]["role"], "system", "{model}");
        }
    }

    #[test]
    fn a_compacted_history_sends_the_summary_without_an_empty_system_turn() {
        // In fixtures/context/compact-120x40.json the system turn after the summary
        // carries output_config.effort. Ryuzi sets effort on the request instead.
        let context = Context {
            compacting: false,
            compaction_attempts: 0,
            system: Vec::new(),
            reminders: vec!["A reminder.".into()],
            environment: Some("Environment.".into()),
        };
        let messages = [
            Message::Summary("Earlier turns were condensed.".into()),
            Message::Assistant("Reply two.".into()),
            Message::User("Next prompt.".into()),
        ];
        let request = Outbound {
            context: &context,
            ..outbound("fixture", &messages)
        };
        let body: Value =
            serde_json::from_str(&request_body(&request, None, Streaming::On)).unwrap();
        assert_eq!(
            body["messages"],
            serde_json::json!([
                {"role": "user", "content": "Earlier turns were condensed."},
                {"role": "assistant", "content": [{"type": "text", "text": "Reply two."}]},
                {"role": "user", "content": [
                    {"type": "text", "text": "A reminder."},
                    {"type": "text", "text": "Next prompt."},
                ]},
                {"role": "system", "content": [
                    {"type": "text", "text": "Environment.", "cache_control": {"type": "ephemeral"}},
                ]},
            ])
        );

        // The compaction request itself: the marker sits on the last reply before the
        // compaction prompt, which stays a plain string (the same fixture).
        let context = Context {
            compacting: true,
            compaction_attempts: 0,
            ..NONE.clone()
        };
        let messages = [
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Condense.".into()),
        ];
        let request = Outbound {
            context: &context,
            ..outbound("fixture", &messages)
        };
        let body: Value =
            serde_json::from_str(&request_body(&request, None, Streaming::On)).unwrap();
        assert_eq!(body["messages"][0]["content"], "One.");
        assert_eq!(
            body["messages"][1]["content"][0]["cache_control"],
            serde_json::json!({"type": "ephemeral"})
        );
        assert_eq!(body["messages"][2]["content"], "Condense.");
    }

    #[test]
    fn the_history_goes_before_the_prompt_and_text_parts_are_reported_as_they_arrive() {
        let messages = [
            Message::User("One.".into()),
            Message::Assistant("Two.".into()),
            Message::User("Three.".into()),
        ];
        let body: Value = serde_json::from_str(&request_body(
            &outbound("m", &messages),
            None,
            Streaming::On,
        ))
        .unwrap();
        // Without streaming, the same request with stream false.
        let unstreamed: Value = serde_json::from_str(&request_body(
            &outbound("m", &messages),
            None,
            Streaming::Off,
        ))
        .unwrap();
        let mut streamed = body.clone();
        streamed["stream"] = Value::Bool(false);
        assert_eq!(unstreamed, streamed);
        assert_eq!(body["messages"][1]["role"], "assistant");
        assert_eq!(body["messages"][1]["content"][0]["text"], "Two.");
        assert_eq!(body["messages"][2]["role"], "user");
        assert_eq!(body["messages"][2]["content"][0]["text"], "Three.");
        let wire = concat!(
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{}}}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello \"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"world.\"}}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n",
        );
        let mut parts = Vec::new();
        let mut blocks = Vec::new();
        let mut stream = Stream::new(Instant::now(), "m", None);
        read_events(Box::new(wire.as_bytes()), |event| {
            stream.apply(event, &mut |delta| parts.push(delta), &mut |event| {
                if let Event::Block(part) = event {
                    blocks.push(part.block)
                }
            })
        })
        .unwrap();
        assert_eq!(blocks, [Block::Text("Hello world.".into())]);
        assert_eq!(
            parts,
            [
                Delta::BlockStart { thinking: false },
                Delta::Text("Hello ".into()),
                Delta::Text("world.".into()),
                Delta::BlockEnd
            ]
        );
    }
}
