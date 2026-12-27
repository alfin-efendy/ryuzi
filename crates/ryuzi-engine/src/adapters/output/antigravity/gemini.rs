//! Go speaks GenerateContent directly. Only the Google stream decoder and
//! signature cache are shared with the Cloud Code adapter.
use super::{cached_signature, signature_key, text_part, Stream};
use crate::adapters::output::{
    digest,
    opencode::{GoStream, OpenCodeGo},
    plain_prompt,
};
use crate::application::chat::{Credential, Delta, Request};
use crate::application::hooks;
use crate::domain::{
    action::{Content, Image, ToolResult},
    session::Message,
    turn::{reminder, Event, Reply, TurnError},
};
use serde_json::{json, Value};
use std::{collections::HashMap, sync::LazyLock};

static LEGACY_TOOL_MEDIA: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"(?i)gemini-2[.-]5(?:[.-]|$)").unwrap());

pub(in crate::adapters::output) struct GoGemini<'a> {
    pub session: &'a str,
    pub key: &'a Credential,
}

impl GoGemini<'_> {
    // Keep call signatures local to the Provider, Session and account. A
    // personal key supplied without a saved account has no revision.
    fn seed(&self) -> String {
        let account = self
            .key
            .account_id
            .clone()
            .unwrap_or_else(|| digest::sha256_hex(self.key.secret().as_bytes()));
        json!([OpenCodeGo::ID, self.session, account, self.key.revision]).to_string()
    }

    pub fn body(
        &self,
        request: &Request,
        max: Option<u64>,
        effort: Option<&str>,
        follow_up: Option<&str>,
    ) -> Result<Value, TurnError> {
        let context = &request.context;
        let mut system: Vec<_> = context.system.iter().map(|b| text_part(&b.text)).collect();
        if let Some(environment) = &context.environment {
            system.push(text_part(environment));
        }
        let contents = contents(request, &self.seed(), follow_up)?;
        let mut body = json!({"contents":contents});
        if !system.is_empty() {
            body["systemInstruction"] = json!({"parts":system});
        }
        if let Some(max) = max {
            body["generationConfig"]["maxOutputTokens"] = json!(max);
        }
        if let Some(level) = effort {
            body["generationConfig"]["thinkingConfig"] =
                json!({"thinkingLevel":level,"includeThoughts":true});
        }
        if !request.tools.is_empty() {
            let mut declarations = Vec::new();
            for tool in &request.tools {
                let schema: Value = serde_json::from_str(tool.schema)
                    .map_err(|_| TurnError::Invalid("Invalid OpenCode Go tool schema.".into()))?;
                declarations.push(json!({
                    "name": tool.name,
                    "description": tool.description,
                    "parametersJsonSchema": schema,
                }));
            }
            body["tools"] = json!([{"functionDeclarations":declarations}]);
        }
        Ok(body)
    }

    pub fn reply(
        &self,
        stream: GoStream<'_>,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
    ) -> Result<Reply, TurnError> {
        let mut state = Stream::new(stream.sent, &stream.request.model, None);
        state.seed = self.seed();
        let interrupt = stream.interrupt;
        let read = stream.read(|data| {
            let mut value: Value = serde_json::from_str(data).map_err(|error| {
                if error.is_eof() {
                    TurnError::Dropped {
                        usage: Box::new(state.usage.clone()),
                        gateway: "OpenCode Go",
                    }
                } else {
                    TurnError::Failed("Invalid GenerateContent event.".into())
                }
            })?;
            if value["candidates"][0]["finishReason"] == "FINISH_REASON_UNSPECIFIED" {
                value["candidates"][0]["finishReason"] = Value::Null;
            }
            // Cumulative and additional to promptTokenCount, unlike cached input.
            if let Some(count) = value["usageMetadata"]["toolUsePromptTokenCount"].as_u64() {
                state.tool_prompt_tokens = count;
            }
            state.apply_value(&value, delta, event)
        });
        if interrupt.is_set() {
            if let Some(part) = state.aborted_part() {
                event(Event::Aborted(Box::new(part)));
            }
            return Err(TurnError::Interrupted);
        }
        read?;
        state.finish(delta, event)
    }
}

fn contents(
    request: &Request,
    seed: &str,
    follow_up: Option<&str>,
) -> Result<Vec<Value>, TurnError> {
    let mut contents = Vec::new();
    let mut media = Vec::new();
    let mut first = true;
    let mut functions = Functions {
        names: HashMap::new(),
        model: &request.model,
        seed,
        ids: accepts_ids(&request.model),
    };
    for message in &request.messages {
        if !matches!(message, Message::UserBlocks(_)) {
            flush_media(&mut contents, &mut media);
        }
        match message {
            Message::User(prompt)
            | Message::ExpandedPrompt {
                metadata: prompt, ..
            } => {
                let body = match message {
                    Message::ExpandedPrompt { body, .. } => Some(body.as_str()),
                    _ => None,
                };
                let (_, text) = plain_prompt(prompt, body, &mut first, &request.context.reminders);
                contents.push(user(&text));
            }
            Message::Summary(text) => contents.push(user(text)),
            // It can relay what an agent wrote, which must not end the reminder.
            Message::System(text) => contents.push(user(&reminder(&hooks::escape(text)))),
            Message::Attached(files) => {
                let parts: Vec<_> = files.iter().map(|file| text_part(&file.result())).collect();
                contents.push(json!({"role":"user","parts":parts}));
            }
            Message::Assistant(text) => {
                contents.push(json!({"role":"model","parts":[text_part(text)]}))
            }
            Message::AssistantBlocks(blocks) => {
                let parts = functions.model_parts(blocks);
                if !parts.is_empty() {
                    contents.push(json!({"role":"model","parts":parts}));
                }
            }
            Message::UserBlocks(blocks) => {
                let mut parts = Vec::new();
                for block in blocks {
                    match block {
                        Content::Text(text) => {
                            flush_media(&mut contents, &mut media);
                            if parts.is_empty() {
                                contents.push(user(text));
                            } else {
                                // The composer appends source labels after the pasted images.
                                parts.push(text_part(text));
                            }
                        }
                        Content::Image(image) => {
                            flush_media(&mut contents, &mut media);
                            parts.push(image_part(image));
                        }
                        Content::ToolResult(result) => {
                            flush_user_parts(&mut contents, &mut parts);
                            let part = functions.response(result, &mut media)?;
                            push_result(&mut contents, part);
                        }
                        _ => {}
                    }
                }
                flush_user_parts(&mut contents, &mut parts);
            }
        }
    }
    flush_media(&mut contents, &mut media);
    if let Some(text) = follow_up {
        contents.push(user(&reminder(text)));
    }
    Ok(contents)
}

// Results carry only a call ID in the engine. Google needs the original
// function name as well, including on models that omit IDs on the wire.
struct Functions<'a> {
    names: HashMap<&'a str, &'a str>,
    model: &'a str,
    seed: &'a str,
    ids: bool,
}

impl<'a> Functions<'a> {
    fn model_parts(&mut self, blocks: &'a [Content]) -> Vec<Value> {
        let mut parts = Vec::new();
        let mut signed = false;
        for block in blocks {
            match block {
                // Google streams can end with an empty text part. Leave it out on replay.
                Content::Text(text) if text.is_empty() => {}
                Content::Text(text) => parts.push(text_part(text)),
                // The decoder keeps no signature for reasoning, so a signature here came
                // from Messages or Responses on the same Go account. Google gets none.
                Content::Thinking { thinking, .. } if !thinking.is_empty() => {
                    parts.push(json!({"text":thinking,"thought":true}));
                }
                Content::Thinking { .. } => {}
                Content::ToolUse(call) => {
                    self.names.insert(call.id.as_str(), call.name.as_str());
                    let mut part = json!({"functionCall":{"name":call.name,"args":call.input}});
                    if self.ids {
                        part["functionCall"]["id"] = json!(call.id);
                    }
                    if let Some(signature) =
                        cached_signature(&signature_key(self.seed, self.model, &call.id))
                    {
                        part["thoughtSignature"] = Value::String(signature);
                        signed = true;
                    } else if !signed {
                        // Google's replay sentinel when history lacks a signature.
                        part["thoughtSignature"] = json!("skip_thought_signature_validator");
                    }
                    parts.push(part);
                }
                Content::ToolResult(_) | Content::Image(_) => {}
            }
        }
        parts
    }

    fn response(&self, result: &ToolResult, media: &mut Vec<Value>) -> Result<Value, TurnError> {
        let name = self.names.get(result.tool_use_id.as_str()).ok_or_else(|| {
            TurnError::Invalid("Missing tool call for OpenCode Go result.".into())
        })?;
        let mut response = json!({"name":name,"response":{"name":name,"content":result.content}});
        if self.ids {
            response["id"] = json!(result.tool_use_id);
        }
        let parts: Vec<_> = result.pictures().map(image_part).collect();
        if !parts.is_empty() {
            if LEGACY_TOOL_MEDIA.is_match(self.model) {
                media.extend(parts);
            } else {
                response["parts"] = json!(parts);
            }
        }
        Ok(json!({"functionResponse":response}))
    }
}

fn image_part(image: &Image) -> Value {
    json!({"inlineData":{"mimeType":image.media_type,"data":image.data}})
}

fn flush_user_parts(contents: &mut Vec<Value>, parts: &mut Vec<Value>) {
    if !parts.is_empty() {
        contents.push(json!({"role":"user","parts":std::mem::take(parts)}));
    }
}

fn user(text: &str) -> Value {
    json!({"role":"user","parts":[text_part(text)]})
}

// Gemini 2.5 accepts images only after the whole function-response batch.
fn flush_media(contents: &mut Vec<Value>, media: &mut Vec<Value>) {
    if !media.is_empty() {
        let mut parts = vec![text_part("Images from tool results:")];
        parts.append(media);
        contents.push(json!({"role":"user","parts":parts}));
    }
}

// Gemini 1.x and 2.x reject explicit call and response IDs.
fn accepts_ids(model: &str) -> bool {
    let lower = model.to_ascii_lowercase();
    let Some(version) = lower.strip_prefix("gemini-") else {
        return true;
    };
    let version = version.strip_prefix("live-").unwrap_or(version);
    let major = version
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap_or_default();
    !matches!(major, "1" | "2")
}

// A parallel batch of responses must occupy a single user message on
// its own, even when the engine recorded separate result messages.
fn push_result(contents: &mut Vec<Value>, part: Value) {
    if let Some(parts) = contents.last_mut().and_then(|c| c["parts"].as_array_mut()) {
        if parts
            .first()
            .is_some_and(|p| p.get("functionResponse").is_some())
        {
            parts.push(part);
            return;
        }
    }
    contents.push(json!({"role":"user","parts":[part]}));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::action::{ResultBlock, ToolUse};
    use crate::domain::context::Context;
    use std::sync::Arc;

    /// fixtures/protocols/mcp-image-result-blocks-print.json, case c: both pictures of a tool
    /// server's result go to the Provider, in the server's order.
    #[test]
    fn a_result_of_two_pictures_sends_both_in_order() {
        let image = |data: &str| Image {
            media_type: "image/png".into(),
            data: data.into(),
        };
        let call = ToolUse {
            id: "call_2".into(),
            name: "mcp__probe__two_shots".into(),
            input: Default::default(),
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
            ..ToolResult::ran("call_2", "[Image: source: one.png]\nBETWEEN", None)
        };
        let request = Request {
            model: "gemini-3-pro".into(),
            messages: vec![
                Message::User("Go.".into()),
                Message::AssistantBlocks(vec![Content::ToolUse(call)]),
                Message::UserBlocks(vec![Content::ToolResult(result)]),
            ],
            tools: Vec::new(),
            context: Arc::new(Context::default()),
        };
        let contents = contents(&request, "seed", None).unwrap();
        let data: Vec<_> = contents
            .iter()
            .flat_map(|turn| {
                let mut parts = turn["parts"].as_array().cloned().unwrap_or_default();
                parts.extend(
                    turn["parts"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|p| p["functionResponse"]["parts"].as_array().cloned())
                        .flatten(),
                );
                parts
            })
            .filter_map(|part| part["inlineData"]["data"].as_str().map(str::to_owned))
            .collect();
        assert_eq!(data, ["AAA", "BBB"]);
    }
}
