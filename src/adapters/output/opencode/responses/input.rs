//! Encode a complete Turn without relying on a server-side response or conversation ID.

use serde_json::{json, Value};

use super::Access;
use crate::application::chat::Request;
use crate::domain::{
    action::{Content, ToolResult},
    session::Message,
    turn::{reminder, TurnError},
};

pub(super) fn body(
    request: &Request,
    follow_up: Option<&str>,
    streaming: bool,
    access: Access<'_>,
) -> Result<String, TurnError> {
    let context = &request.context;
    let instruction_role = if matches!(access, Access::Zen) {
        "system"
    } else {
        "developer"
    };
    let mut input = Vec::new();
    let mut first_prompt = true;
    for message in &request.messages {
        match message {
            Message::Summary(text) => input.push(text_item("user", text)),
            Message::User(prompt)
            | Message::Command {
                metadata: prompt, ..
            } => {
                let first = std::mem::take(&mut first_prompt);
                let mut text = if first && !context.reminders.is_empty() {
                    format!("{}\n\n{prompt}", context.reminders.join("\n\n"))
                } else {
                    prompt.clone()
                };
                if let Message::Command { body, .. } = message {
                    text.push('\n');
                    text.push_str(body);
                }
                input.push(text_item("user", &text));
                if let Some(environment) = context.environment.as_ref().filter(|_| first) {
                    input.push(text_item(instruction_role, environment));
                }
            }
            Message::Assistant(text) => input.push(text_item("assistant", text)),
            Message::System(text) => input.push(text_item(instruction_role, text)),
            Message::Attached(files) => {
                let text = files
                    .iter()
                    .map(|file| file.result())
                    .collect::<Vec<_>>()
                    .join("\n");
                input.push(text_item("user", &text));
            }
            Message::AssistantBlocks(blocks) => {
                for block in blocks {
                    match block {
                        Content::Text(text) => input.push(text_item("assistant", text)),
                        Content::Thinking {
                            thinking,
                            signature,
                        } => {
                            // Stateless continuation: replay the reasoning
                            // item the backend issued, encrypted content and
                            // all, ahead of the call it produced.
                            if matches!(access, Access::Codex(..)) && !signature.is_empty() {
                                // Summary parts stream as separate blocks but
                                // share the enclosing item's encrypted content.
                                if !input.last().is_some_and(|item| {
                                    item["type"] == "reasoning"
                                        && item["encrypted_content"] == *signature
                                }) {
                                    input.push(json!({
                                        "type": "reasoning",
                                        "encrypted_content": signature,
                                        "summary": [],
                                    }));
                                }
                                if !thinking.is_empty() {
                                    input.last_mut().unwrap()["summary"]
                                        .as_array_mut()
                                        .unwrap()
                                        .push(json!({"type":"summary_text", "text":thinking}));
                                }
                            }
                        }
                        Content::ToolUse(call) => {
                            input.push(json!({
                                "type": "function_call",
                                "call_id": call.id,
                                "name": call.name,
                                "arguments": json!(call.input).to_string(),
                            }));
                        }
                        _ => {}
                    }
                }
            }
            Message::UserBlocks(blocks) => {
                // Send the full batch of call outputs before any follow-up context.
                input.extend(blocks.iter().filter_map(|block| match block {
                    Content::ToolResult(result) => Some(tool_output(result)),
                    _ => None,
                }));
                input.extend(blocks.iter().filter_map(|block| match block {
                    Content::Text(text) => Some(text_item("user", text)),
                    _ => None,
                }));
            }
        }
    }
    if let Some(follow_up) = follow_up {
        input.push(text_item("user", &reminder(follow_up)));
    }
    let mut body = json!({
        "model": request.model,
        "stream": streaming,
        "store": false,
    });
    if let Access::Codex(_, effort) = access {
        body["instructions"] = json!("You are Ryuzi, a coding assistant.");
        if effort != Some("none") {
            body["include"] = json!(["reasoning.encrypted_content"]);
        }
    }
    if let Access::Codex(_, Some(effort)) = access {
        let effort = if effort == "ultra" { "max" } else { effort };
        if effort == "none" {
            body["reasoning"] = json!({"effort": effort});
        } else {
            body["reasoning"] = json!({"effort": effort, "summary": "auto"});
        }
    }
    if !context.system.is_empty() {
        body["instructions"] = json!(context
            .system
            .iter()
            .map(|block| block.text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n"));
    }
    if !request.tools.is_empty() {
        let tools = request
            .tools
            .iter()
            .map(|tool| {
                let mut parameters: Value = serde_json::from_str(tool.schema).map_err(|_| {
                    TurnError::Invalid(format!("Invalid schema for tool {}.", tool.name))
                })?;
                if matches!(access, Access::Codex(..)) {
                    strip_unsupported_patterns(&mut parameters);
                }
                Ok(json!({
                    "type": "function",
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": parameters,
                    "strict": false,
                }))
            })
            .collect::<Result<Vec<_>, TurnError>>()?;
        body["tools"] = json!(tools);
    }
    body["input"] = json!(input);
    if let Access::Codex(credential, _) = access {
        let seed = credential.account_id.as_deref().unwrap_or("default");
        body["prompt_cache_key"] = json!(super::session_id_for(seed));
    }
    Ok(body.to_string())
}

/// Drops `pattern` members whose regex the Codex backend rejects outright
/// (lookaround and Unicode-property escapes). The schema stays usable; only
/// the client-side pattern constraint goes.
pub(super) fn strip_unsupported_patterns(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.retain(|key, pattern| {
                !(key == "pattern"
                    && pattern
                        .as_str()
                        .is_some_and(|regex| regex.contains("(?") || regex.contains("\\p")))
            });
            map.values_mut().for_each(strip_unsupported_patterns);
        }
        Value::Array(items) => items.iter_mut().for_each(strip_unsupported_patterns),
        _ => {}
    }
}

fn text_item(role: &str, text: &str) -> Value {
    json!({ "role": role, "content": text })
}

fn tool_output(result: &ToolResult) -> Value {
    let output = if let Some(image) = &result.image {
        let mut parts = Vec::new();
        if !result.content.is_empty() {
            parts.push(json!({ "type": "input_text", "text": result.content }));
        }
        parts.push(json!({
            "type": "input_image",
            "image_url": format!("data:{};base64,{}", image.media_type, image.data),
            "detail": "auto",
        }));
        json!(parts)
    } else {
        json!(result.content)
    };
    json!({ "type": "function_call_output", "call_id": result.tool_use_id, "output": output })
}
