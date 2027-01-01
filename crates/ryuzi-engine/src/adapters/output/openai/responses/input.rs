//! Encode a complete Turn without relying on a server-side response or conversation ID.

use serde_json::{json, Value};

use super::{Access, CodexIdentity};
use crate::application::chat::Request;
use crate::domain::{
    action::{Content, Image, ResultBlock, ToolResult},
    session::Message,
    turn::{reminder, TurnError},
};

const CODEX_DEFAULT_INSTRUCTIONS: &str = "You are a ChatGPT agent.";

pub(super) fn body(
    request: &Request,
    follow_up: Option<&str>,
    streaming: bool,
    access: Access<'_>,
    identity: Option<&CodexIdentity>,
) -> Result<String, TurnError> {
    let format = match access {
        Access::Codex(_, effort) => Format::Codex(effort),
        Access::Zen => Format::Zen,
    };
    Ok(payload(request, follow_up, streaming, format, identity)?.to_string())
}

enum Format<'a> {
    Zen,
    Codex(Option<&'a str>),
    Go,
}

pub(in crate::adapters::output) fn go_body(
    request: &Request,
    max: Option<u64>,
    effort: Option<&str>,
    follow_up: Option<&str>,
) -> Result<Value, TurnError> {
    let mut body = payload(request, follow_up, true, Format::Go, None)?;
    body["include"] = json!(["reasoning.encrypted_content"]);
    if let Some(max) = max {
        body["max_output_tokens"] = json!(max);
    }
    if let Some(effort) = effort {
        body["reasoning"] = json!({"effort":effort});
    }
    Ok(body)
}

/// The level the body of a Codex request to `model` names for `effort`: it names one in every
/// case, `none` included.
pub(in crate::adapters::output::openai) fn codex_effort<'a>(
    model: &str,
    lite: bool,
    effort: Option<&'a str>,
) -> &'a str {
    let raw_effort = effort.unwrap_or(if lite { "medium" } else { "low" });
    let model = model.to_ascii_lowercase();
    let base = model
        .split('(')
        .next()
        .unwrap_or(&model)
        .trim()
        .trim_end_matches("[1m]");
    let max_alias = matches!(
        base,
        "gpt-6.2-sol"
            | "gpt-6.1-sol"
            | "gpt-6.1-terra"
            | "gpt-6-astra"
            | "gpt-6-sol"
            | "gpt-6-luna"
            | "gpt-5.6-sol"
            | "gpt-5.6-terra"
            | "gpt-5.6-luna"
    );
    if raw_effort == "ultra" {
        if lite || max_alias {
            "max"
        } else {
            "xhigh"
        }
    } else if lite && matches!(raw_effort, "none" | "minimal") {
        "low"
    } else {
        raw_effort
    }
}

#[expect(
    clippy::cognitive_complexity,
    reason = "One body for both the public API and Codex, which differ in roles, kept items, reasoning, tools and identity."
)]
fn payload(
    request: &Request,
    follow_up: Option<&str>,
    streaming: bool,
    format: Format<'_>,
    identity: Option<&CodexIdentity>,
) -> Result<Value, TurnError> {
    let codex = matches!(format, Format::Codex(_));
    let instruction_role = if codex { "developer" } else { "system" };
    let mut input = Vec::new();
    let mut first_prompt = true;
    for message in &request.messages {
        match message {
            Message::Summary(text) => input.push(text_item("user", text, codex)),
            Message::User(prompt)
            | Message::ExpandedPrompt {
                metadata: prompt, ..
            } => {
                let body = match message {
                    Message::ExpandedPrompt { body, .. } => Some(body.as_str()),
                    _ => None,
                };
                let (first, text) = crate::adapters::output::plain_prompt(
                    prompt,
                    body,
                    &mut first_prompt,
                    &request.context.reminders,
                );
                input.push(text_item("user", &text, codex));
                if let Some(environment) = request.context.environment.as_ref().filter(|_| first) {
                    input.push(text_item(instruction_role, environment, codex));
                }
            }
            Message::Assistant(text) => input.push(text_item("assistant", text, codex)),
            Message::System(text) => input.push(text_item(instruction_role, text, codex)),
            Message::Attached(files) => {
                let text = files
                    .iter()
                    .map(|file| file.result())
                    .collect::<Vec<_>>()
                    .join("\n");
                input.push(text_item("user", &text, codex));
            }
            Message::AssistantBlocks(blocks) => {
                for block in blocks {
                    match block {
                        Content::Text(text) => input.push(text_item("assistant", text, codex)),
                        Content::Thinking {
                            thinking,
                            signature,
                            ..
                        } => {
                            // Stateless continuation: replay the reasoning
                            // item the backend issued, encrypted content and
                            // all, ahead of the call it produced.
                            if !matches!(format, Format::Zen) && !signature.is_empty() {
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
                    Content::Text(text) => Some(text_item("user", text, codex)),
                    _ => None,
                }));
            }
        }
    }
    if let Some(follow_up) = follow_up {
        input.push(text_item("user", &reminder(follow_up), codex));
    }
    if input.is_empty() {
        input.push(text_item("user", "...", codex));
    }
    // Drop server-generated item references that cannot resolve with store=false,
    // and strip stored item IDs from the items that remain.
    if codex {
        input.retain_mut(|item| {
            if item["type"] == "item_reference" {
                return false;
            }
            let stored_id = item["id"].as_str().is_some_and(|id| {
                id.starts_with("rs_")
                    || id.starts_with("fc_")
                    || id.starts_with("resp_")
                    || id.starts_with("msg_")
            });
            if stored_id {
                if let Some(object) = item.as_object_mut() {
                    object.remove("id");
                }
            }
            true
        });
        let call_ids: std::collections::HashSet<String> = input
            .iter()
            .filter(|item| item["type"] == "function_call")
            .filter_map(|item| item["call_id"].as_str().map(str::to_owned))
            .collect();
        input.retain(|item| {
            item["type"] != "function_call_output"
                || item["call_id"]
                    .as_str()
                    .is_some_and(|call_id| call_ids.contains(call_id))
        });
    }

    let system_text = if request.context.system.is_empty() {
        None
    } else {
        Some(
            request
                .context
                .system
                .iter()
                .map(|block| block.text.as_str())
                .collect::<Vec<_>>()
                .join("\n\n"),
        )
    };
    let tools = if request.tools.is_empty() {
        Vec::new()
    } else {
        request
            .tools
            .iter()
            .map(|tool| {
                let mut parameters: Value = serde_json::from_str(tool.schema).map_err(|_| {
                    TurnError::Invalid(format!("Invalid schema for tool {}.", tool.name))
                })?;
                if codex {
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
            .collect::<Result<Vec<_>, TurnError>>()?
    };

    let mut body = json!({
        "model": request.model,
        "stream": streaming,
        "store": false,
    });
    if let Format::Codex(effort) = format {
        let lite = identity.is_some_and(|identity| identity.lite);
        let effort = codex_effort(&request.model, lite, effort);
        if effort != "none" {
            body["include"] = json!(["reasoning.encrypted_content"]);
        }
        if lite {
            body["reasoning"] = json!({"effort": effort, "context": "all_turns"});
            body["parallel_tool_calls"] = json!(false);
            body["tool_choice"] = json!("auto");
        } else if effort == "none" {
            body["reasoning"] = json!({"effort": effort});
        } else {
            body["reasoning"] = json!({"effort": effort, "summary": "auto"});
        }
        if lite {
            let mut prefix = vec![json!({
                "type": "additional_tools",
                "role": "developer",
                "tools": tools,
            })];
            let instructions = system_text
                .as_deref()
                .filter(|text| !text.trim().is_empty())
                .unwrap_or(CODEX_DEFAULT_INSTRUCTIONS);
            prefix.push(text_item("developer", instructions, true));
            prefix.extend(input);
            input = prefix;
            body["instructions"] = json!("");
            body["tools"] = Value::Null;
        } else {
            if let Some(system) = system_text
                .as_deref()
                .filter(|text| !text.trim().is_empty())
            {
                input.insert(0, text_item("developer", system, true));
            }
            body["instructions"] = json!(CODEX_DEFAULT_INSTRUCTIONS);
            if !tools.is_empty() {
                body["tools"] = json!(tools);
            }
        }
    } else {
        if let Some(system) = system_text
            .as_deref()
            .filter(|text| !text.trim().is_empty())
        {
            if matches!(format, Format::Go) {
                input.insert(
                    0,
                    json!({"type":"message","role":"developer","content":system}),
                );
            } else {
                body["instructions"] = json!(system);
            }
        }
        if !tools.is_empty() {
            body["tools"] = json!(tools);
        }
    }
    body["input"] = json!(input);
    if let Some(identity) = identity {
        body["prompt_cache_key"] = json!(identity.session_id);
        body["client_metadata"] = identity.client_metadata();
    }
    Ok(body)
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

fn text_item(role: &str, text: &str, codex: bool) -> Value {
    if !codex {
        return json!({ "role": role, "content": text });
    }
    let content_type = if role == "assistant" {
        "output_text"
    } else {
        "input_text"
    };
    json!({
        "type": "message",
        "role": role,
        "content": [{ "type": content_type, "text": text }],
    })
}

fn tool_output(result: &ToolResult) -> Value {
    let picture = |image: &Image| {
        json!({
            "type": "input_image",
            "image_url": format!("data:{};base64,{}", image.media_type, image.data),
            "detail": "auto",
        })
    };
    let output = if !result.blocks.is_empty() {
        json!(result
            .blocks
            .iter()
            .map(|block| match block {
                ResultBlock::Text(text) => json!({ "type": "input_text", "text": text }),
                ResultBlock::Image(image) => picture(image),
            })
            .collect::<Vec<_>>())
    } else if let Some(image) = &result.image {
        let mut parts = Vec::new();
        if !result.content.is_empty() {
            parts.push(json!({ "type": "input_text", "text": result.content }));
        }
        parts.push(picture(image));
        json!(parts)
    } else {
        json!(result.content)
    };
    json!({ "type": "function_call_output", "call_id": result.tool_use_id, "output": output })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fixtures/protocols/mcp-image-result-blocks-print.json, case c: both pictures of a tool
    /// server's result go to the Provider, each after the text that precedes it, in order.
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
            ..ToolResult::ran("call_1", "[Image: source: one.png]\nBETWEEN", None)
        };
        let part = |data: &str| json!({"type": "input_image", "image_url": format!("data:image/png;base64,{data}"), "detail": "auto"});
        assert_eq!(
            tool_output(&result)["output"],
            json!([
                part("AAA"),
                {"type": "input_text", "text": "[Image: source: one.png]"},
                {"type": "input_text", "text": "BETWEEN"},
                part("BBB"),
                {"type": "input_text", "text": "[Image: source: two.png]"},
            ])
        );
    }
}
