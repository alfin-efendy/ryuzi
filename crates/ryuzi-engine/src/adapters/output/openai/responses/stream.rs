//! Accumulate completed Responses output items in protocol order.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{error_details, failed, Access, Sinks};
use crate::application::{
    chat::{Delta, Request},
    tools::{kept, ToolSpec},
};
use crate::domain::{
    action::{Content, ToolUse},
    turn::{Block, Event, Part, Reply, Timeline, TurnError, Usage},
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Text,
    Thinking,
    Refusal,
}

type TextKey = (u64, u64, Kind);

struct Text {
    value: String,
    started: Instant,
    ended: Option<Instant>,
}

#[derive(Default)]
struct Call {
    item_id: String,
    call_id: String,
    name: String,
    arguments: String,
    sealed: bool,
    incomplete: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Active {
    Text(TextKey),
    Call(u64),
}

pub(super) struct Stream<'a> {
    sent: Instant,
    first_event: Option<Instant>,
    first_text: Option<Instant>,
    requested_model: &'a str,
    gateway: &'static str,
    require_completion: bool,
    /// A stateless host carries reasoning forward encrypted (Codex and OpenCode Go).
    keep_encrypted: bool,
    tools: &'a [ToolSpec],
    model: String,
    response_id: String,
    request_id: Option<String>,
    usage: Usage,
    stop: Option<&'static str>,
    active: Option<Active>,
    parts: BTreeMap<TextKey, Text>,
    calls: BTreeMap<u64, Call>,
    reasoning_encrypted: BTreeMap<u64, String>,
}

impl<'a> Stream<'a> {
    pub(super) fn new(
        sent: Instant,
        request: &'a Request,
        request_id: Option<String>,
        access: Access<'_>,
    ) -> Self {
        let codex = matches!(access, Access::Codex(..));
        Self::for_gateway(sent, request, request_id, access.gateway(), codex, codex)
    }

    pub(super) fn for_gateway(
        sent: Instant,
        request: &'a Request,
        request_id: Option<String>,
        gateway: &'static str,
        require_completion: bool,
        keep_encrypted: bool,
    ) -> Self {
        Self {
            sent,
            first_event: None,
            first_text: None,
            requested_model: &request.model,
            gateway,
            require_completion,
            keep_encrypted,
            tools: &request.tools,
            model: request.model.clone(),
            response_id: String::new(),
            request_id,
            usage: Usage::unreported(),
            stop: None,
            active: None,
            parts: BTreeMap::new(),
            calls: BTreeMap::new(),
            reasoning_encrypted: BTreeMap::new(),
        }
    }

    pub(super) fn has_output(&self) -> bool {
        self.active.is_some()
            || !self.parts.is_empty()
            || !self.calls.is_empty()
            || !self.reasoning_encrypted.is_empty()
    }

    pub(super) fn apply(&mut self, data: &str, sinks: &mut Sinks<'_>) -> Result<bool, TurnError> {
        self.first_event.get_or_insert_with(Instant::now);
        if data == "[DONE]" {
            // A sentinel alone does not establish that the Response completed.
            return Ok(true);
        }
        let json: Value =
            serde_json::from_str(data).map_err(|_| failed("Invalid Responses event."))?;
        match json["type"].as_str() {
            Some("response.created" | "response.in_progress") => self.metadata(&json["response"]),
            Some("response.completed") => {
                return self.complete(&json["response"], "end_turn", sinks)
            }
            Some("response.incomplete") if self.require_completion => {
                return Err(failed("Codex response was incomplete."))
            }
            Some("response.incomplete") => {
                return self.complete(
                    &json["response"],
                    incomplete_reason(&json["response"]),
                    sinks,
                )
            }
            Some("response.failed" | "response.cancelled") => {
                return Err(failed(error_details(&json["response"]).1));
            }
            Some("error") => return Err(failed(error_details(&json).1)),
            Some("response.output_item.added") if json["item"]["type"] == "function_call" => {
                self.call_item(index(&json, "output_index")?, &json["item"], false, sinks)?;
            }
            Some("response.output_item.done") => {
                self.output_item(index(&json, "output_index")?, &json["item"], true, sinks)?;
            }
            Some(
                "response.function_call_arguments.delta" | "response.function_call_arguments.done",
            ) => {
                self.argument_event(&json, sinks)?;
            }
            Some("response.output_text.delta" | "response.output_text.done") => {
                self.text_event(&json, Kind::Text, "content_index", "text", sinks)?;
            }
            Some("response.refusal.delta" | "response.refusal.done") => {
                self.text_event(&json, Kind::Refusal, "content_index", "refusal", sinks)?;
            }
            Some(
                "response.reasoning_summary_text.delta" | "response.reasoning_summary_text.done",
            ) => {
                self.text_event(&json, Kind::Thinking, "summary_index", "text", sinks)?;
            }
            Some("response.content_part.done" | "response.reasoning_summary_part.done") => {
                let part = &json["part"];
                if let Some((kind, text)) = output_text(part) {
                    let field = if kind == Kind::Thinking {
                        "summary_index"
                    } else {
                        "content_index"
                    };
                    self.text(
                        (index(&json, "output_index")?, index(&json, field)?, kind),
                        text,
                        true,
                        sinks,
                    )?;
                }
            }
            _ => {}
        }
        Ok(false)
    }

    pub(super) fn json_reply(
        &mut self,
        response: &Value,
        sinks: &mut Sinks<'_>,
    ) -> Result<(), TurnError> {
        self.first_event.get_or_insert_with(Instant::now);
        match response["status"].as_str() {
            Some("completed") => self.complete(response, "end_turn", sinks).map(|_| ()),
            Some("incomplete") if self.require_completion => {
                Err(failed("Codex response was incomplete."))
            }
            Some("incomplete") => self
                .complete(response, incomplete_reason(response), sinks)
                .map(|_| ()),
            _ => Err(failed(error_details(response).1)),
        }
    }

    fn metadata(&mut self, response: &Value) {
        if let Some(id) = response["id"].as_str() {
            id.clone_into(&mut self.response_id);
        }
        if let Some(model) = response["model"].as_str() {
            model.clone_into(&mut self.model);
        }
        if let Some(tier) = response["service_tier"].as_str() {
            self.usage.service_tier = Some(tier.to_owned());
        }
        let usage = &response["usage"];
        // Earlier snapshots can contain provisional counts. Only the last one is billable.
        let input = usage["input_tokens"].as_u64();
        let output = usage["output_tokens"].as_u64();
        self.usage.missing_input = input.is_none();
        self.usage.missing_output = output.is_none();
        let total_input = input.unwrap_or(
            self.usage
                .input_tokens
                .saturating_add(self.usage.cache_read_input_tokens),
        );
        if let Some(cached) = usage["input_tokens_details"]["cached_tokens"].as_u64() {
            self.usage.cache_read_input_tokens = cached;
        }
        self.usage.input_tokens = total_input.saturating_sub(self.usage.cache_read_input_tokens);
        if let Some(output) = output {
            self.usage.output_tokens = output;
        }
        if let Some(thinking) = usage["output_tokens_details"]["reasoning_tokens"].as_u64() {
            self.usage.thinking_tokens = thinking;
        }
    }

    fn complete(
        &mut self,
        response: &Value,
        stop: &'static str,
        sinks: &mut Sinks<'_>,
    ) -> Result<bool, TurnError> {
        if !response.is_object() {
            return Err(failed("Responses completion is missing its response."));
        }
        self.metadata(response);
        if let Some(output) = response["output"].as_array() {
            for (index, item) in output.iter().enumerate() {
                self.output_item(index as u64, item, stop == "end_turn", sinks)?;
            }
        }
        self.stop = Some(stop);
        Ok(true)
    }

    fn output_item(
        &mut self,
        index: u64,
        item: &Value,
        complete: bool,
        sinks: &mut Sinks<'_>,
    ) -> Result<(), TurnError> {
        match item["type"].as_str() {
            Some("function_call") if complete => self.call_item(index, item, true, sinks)?,
            // One of a cut response is not read, only known ([`Reply::cut_call`]).
            Some("function_call") => {
                self.calls.entry(index).or_default();
            }
            Some("message" | "reasoning") => {
                if self.keep_encrypted && item["type"] == "reasoning" {
                    if let Some(encrypted) =
                        item["encrypted_content"].as_str().filter(|s| !s.is_empty())
                    {
                        self.reasoning_encrypted.insert(index, encrypted.to_owned());
                    }
                }
                let field = if item["type"] == "reasoning" {
                    "summary"
                } else {
                    "content"
                };
                for (part_index, part) in item[field].as_array().into_iter().flatten().enumerate() {
                    if let Some((kind, text)) = output_text(part) {
                        self.text((index, part_index as u64, kind), text, true, sinks)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn text_event(
        &mut self,
        event: &Value,
        kind: Kind,
        part_index: &str,
        final_field: &str,
        sinks: &mut Sinks<'_>,
    ) -> Result<(), TurnError> {
        let done = event["type"]
            .as_str()
            .is_some_and(|kind| kind.ends_with(".done"));
        let key = (
            index(event, "output_index")?,
            index(event, part_index)?,
            kind,
        );
        let field = if done { final_field } else { "delta" };
        let text = event[field]
            .as_str()
            .ok_or_else(|| failed("Responses event is missing text."))?;
        self.text(key, text, done, sinks)
    }

    fn text(
        &mut self,
        key: TextKey,
        text: &str,
        snapshot: bool,
        sinks: &mut Sinks<'_>,
    ) -> Result<(), TurnError> {
        let previous = self.parts.get(&key);
        let suffix = if snapshot {
            let prior = previous.map_or("", |part| part.value.as_str());
            text.strip_prefix(prior)
                .ok_or_else(|| failed("Responses text changed after streaming."))?
        } else {
            if previous.is_some_and(|part| part.ended.is_some()) {
                return Err(failed("Responses text arrived after the part ended."));
            }
            text
        };
        let now = Instant::now();
        if !suffix.is_empty() {
            self.activate(Active::Text(key), "", sinks);
            let part = self.parts.entry(key).or_insert_with(|| Text {
                value: String::new(),
                started: now,
                ended: None,
            });
            part.value.push_str(suffix);
            if key.2 == Kind::Thinking {
                (sinks.delta)(Delta::Thinking(suffix.to_owned()));
                (sinks.event)(Event::Thinking {
                    text: suffix.to_owned(),
                    estimated_tokens: None,
                });
            } else {
                self.first_text.get_or_insert(now);
                (sinks.delta)(Delta::Text(suffix.to_owned()));
            }
        }
        if snapshot {
            if let Some(part) = self.parts.get_mut(&key) {
                part.ended.get_or_insert(now);
            }
            self.end_if(Active::Text(key), sinks);
        }
        Ok(())
    }

    fn call_item(
        &mut self,
        index: u64,
        item: &Value,
        done: bool,
        sinks: &mut Sinks<'_>,
    ) -> Result<(), TurnError> {
        let call = self.calls.entry(index).or_default();
        identity(&mut call.item_id, item["id"].as_str())?;
        identity(&mut call.call_id, item["call_id"].as_str())?;
        identity(&mut call.name, item["name"].as_str())?;
        let name = call.name.clone();
        let incomplete = matches!(item["status"].as_str(), Some("in_progress" | "incomplete"));
        if done {
            call.incomplete = incomplete;
        } else if !name.is_empty() {
            self.activate(Active::Call(index), &name, sinks);
        }
        if !done || !incomplete {
            if let Some(arguments) = item["arguments"].as_str() {
                self.arguments(index, arguments, done, sinks)?;
            }
        }
        if done {
            self.end_if(Active::Call(index), sinks);
        }
        Ok(())
    }

    fn argument_event(&mut self, event: &Value, sinks: &mut Sinks<'_>) -> Result<(), TurnError> {
        let index = index(event, "output_index")?;
        let call = self.calls.entry(index).or_default();
        identity(&mut call.item_id, event["item_id"].as_str())?;
        identity(&mut call.name, event["name"].as_str())?;
        let done = event["type"] == "response.function_call_arguments.done";
        let key = if done { "arguments" } else { "delta" };
        let arguments = event[key]
            .as_str()
            .ok_or_else(|| failed("Responses event is missing tool arguments."))?;
        self.arguments(index, arguments, done, sinks)
    }

    fn arguments(
        &mut self,
        index: u64,
        text: &str,
        snapshot: bool,
        sinks: &mut Sinks<'_>,
    ) -> Result<(), TurnError> {
        let call = self.calls.entry(index).or_default();
        let suffix = if snapshot {
            text.strip_prefix(&call.arguments)
                .ok_or_else(|| failed("Responses tool arguments changed after streaming."))?
        } else {
            text
        };
        if call.sealed && !suffix.is_empty() {
            return Err(failed(
                "Responses tool arguments arrived after the call ended.",
            ));
        }
        call.sealed |= snapshot;
        if !suffix.is_empty() {
            call.arguments.push_str(suffix);
            let name = call.name.clone();
            if !name.is_empty() {
                self.activate(Active::Call(index), &name, sinks);
                (sinks.delta)(Delta::ToolInput(suffix.to_owned()));
            }
        }
        if snapshot {
            self.end_if(Active::Call(index), sinks);
        }
        Ok(())
    }

    fn activate(&mut self, active: Active, tool: &str, sinks: &mut Sinks<'_>) {
        if self.active == Some(active) {
            return;
        }
        self.end(sinks);
        self.active = Some(active);
        (sinks.event)(Event::BlockStart);
        match active {
            Active::Text((_, _, kind)) => (sinks.delta)(Delta::BlockStart {
                thinking: kind == Kind::Thinking,
            }),
            Active::Call(_) => (sinks.delta)(Delta::ToolStart(tool.to_owned())),
        }
    }

    fn end_if(&mut self, active: Active, sinks: &mut Sinks<'_>) {
        if self.active == Some(active) {
            self.end(sinks);
        }
    }

    fn end(&mut self, sinks: &mut Sinks<'_>) {
        if self.active.take().is_some() {
            (sinks.delta)(Delta::BlockEnd);
        }
    }

    pub(super) fn stopped(mut self, idle: Option<Duration>, sinks: &mut Sinks<'_>) -> TurnError {
        let partial = self.has_output();
        self.end(sinks);
        TurnError::StreamStopped {
            idle,
            partial: partial.then(|| Box::new(self.usage)),
        }
    }

    pub(super) fn finish(mut self, sinks: &mut Sinks<'_>) -> Result<Reply, TurnError> {
        if self.require_completion && self.stop.is_none() {
            return Err(self.stopped(None, sinks));
        }
        self.end(sinks);
        let Some(first_event) = self.first_event else {
            return Err(TurnError::Cut);
        };
        let Some(mut stop) = self.stop else {
            return Err(TurnError::Dropped {
                usage: Box::new(self.usage),
                gateway: self.gateway,
            });
        };
        // The Provider's filter stopped the reply; a refusal part is the Model's own words.
        let refused = stop == "refusal";
        if self.parts.keys().any(|key| key.2 == Kind::Refusal) {
            stop = "refusal";
        }
        let now = Instant::now();
        let mut blocks = Vec::new();
        // A reasoning item can have encrypted content without a visible summary.
        for &index in self.reasoning_encrypted.keys() {
            self.parts
                .entry((index, 0, Kind::Thinking))
                .or_insert_with(|| Text {
                    value: String::new(),
                    started: now,
                    ended: Some(now),
                });
        }
        for ((index, _, kind), part) in self.parts {
            let block = if kind == Kind::Thinking {
                Block::Thinking {
                    thinking: part.value,
                    signature: self
                        .reasoning_encrypted
                        .get(&index)
                        .cloned()
                        .unwrap_or_default(),
                    duration: part
                        .ended
                        .unwrap_or(now)
                        .saturating_duration_since(part.started),
                }
            } else {
                Block::Text(part.value)
            };
            blocks.push((index, block));
        }
        let cut_call = stop != "end_turn" && !self.calls.is_empty();
        // Do not publish any calls until a terminal completion validates the entire batch.
        if stop == "end_turn" && !self.calls.is_empty() {
            let mut ids = BTreeSet::new();
            for (index, call) in self.calls {
                if !call.sealed
                    || call.incomplete
                    || call.name.is_empty()
                    || call.call_id.is_empty()
                    || !ids.insert(call.call_id.clone())
                {
                    return Err(failed(
                        "Responses returned an incomplete or duplicate tool call.",
                    ));
                }
                let input = serde_json::from_str(&call.arguments)
                    .map_err(|_| failed("Responses tool arguments are not a JSON object."))?;
                let call = kept(
                    &ToolUse {
                        id: call.call_id,
                        name: call.name,
                        input,
                    },
                    self.tools,
                );
                blocks.push((index, Block::ToolUse(call)));
            }
            stop = "tool_use";
        }
        blocks.sort_by_key(|(index, _)| *index);
        let mut text = String::new();
        let mut content = Vec::new();
        for (_, block) in blocks {
            let recorded = match &block {
                Block::Text(value) => {
                    text.push_str(value);
                    Content::Text(value.clone())
                }
                Block::Thinking {
                    thinking,
                    signature,
                    ..
                } => Content::Thinking {
                    thinking: thinking.clone(),
                    origin: None,
                    signature: signature.clone(),
                    took: None,
                },
                Block::ToolUse(call) => {
                    (sinks.delta)(Delta::ToolUse(call.clone()));
                    Content::ToolUse(call.clone())
                }
            };
            (sinks.event)(Event::Block(Box::new(Part {
                message_id: self.response_id.clone(),
                model: self.model.clone(),
                request_id: self.request_id.clone(),
                usage: self.usage.clone(),
                started_usage: None,
                block,
            })));
            content.push(recorded);
        }
        Ok(Reply {
            model: self.requested_model.to_owned(),
            text,
            stop_reason: Some(stop.to_owned()),
            refused,
            usage: self.usage,
            timeline: Timeline {
                sent: self.sent,
                first_event,
                first_text: self.first_text,
                finished: now,
            },
            requests: 1,
            after: None,
            cut_call,
            content,
        })
    }
}

fn index(event: &Value, key: &str) -> Result<u64, TurnError> {
    event[key]
        .as_u64()
        .ok_or_else(|| failed(format!("Responses event is missing {key}.")))
}

fn identity(existing: &mut String, incoming: Option<&str>) -> Result<(), TurnError> {
    if let Some(incoming) = incoming.filter(|value| !value.is_empty()) {
        if existing.is_empty() {
            incoming.clone_into(existing);
        } else if existing != incoming {
            return Err(failed("Responses tool identity changed after streaming."));
        }
    }
    Ok(())
}

fn output_text(part: &Value) -> Option<(Kind, &str)> {
    let (kind, key) = match part["type"].as_str()? {
        "output_text" => (Kind::Text, "text"),
        "summary_text" => (Kind::Thinking, "text"),
        "refusal" => (Kind::Refusal, "refusal"),
        _ => return None,
    };
    Some((kind, part[key].as_str()?))
}

fn incomplete_reason(response: &Value) -> &'static str {
    match response["incomplete_details"]["reason"].as_str() {
        Some("max_output_tokens") => "max_tokens",
        Some("content_filter") => "refusal",
        _ => "incomplete",
    }
}

/// The Provider's filter refuses a reply; a refusal part is the Model's own words, a finished
/// reply like any other.
#[test]
fn a_filtered_response_is_refused_and_a_declining_one_is_not() {
    let request = Request {
        model: "m".into(),
        messages: Vec::new(),
        tools: Vec::new(),
        context: Default::default(),
    };
    let mut sinks = Sinks {
        delta: &mut |_| {},
        event: &mut |_| {},
    };
    let filtered = serde_json::json!({"type": "response.incomplete", "response":
        {"status": "incomplete", "incomplete_details": {"reason": "content_filter"}}});
    let part = serde_json::json!({"type": "refusal", "refusal": "No."});
    let item = serde_json::json!({"type": "message", "content": [part]});
    let declined = serde_json::json!({"type": "response.completed", "response":
        {"status": "completed", "output": [item]}});
    for (event, refused) in [(filtered, true), (declined, false)] {
        let mut stream = Stream::new(Instant::now(), &request, None, Access::Zen);
        stream.apply(&event.to_string(), &mut sinks).unwrap();
        let reply = stream.finish(&mut sinks).unwrap();
        assert_eq!(reply.stop_reason.as_deref(), Some("refusal"));
        assert_eq!(reply.refused, refused);
    }
}

/// No call of a response that the output limit cut is taken up: the reply says that it had one.
#[test]
fn a_response_cut_at_the_output_limit_tells_of_its_call() {
    let request = Request {
        model: "m".into(),
        messages: Vec::new(),
        tools: Vec::new(),
        context: Default::default(),
    };
    let mut sinks = Sinks {
        delta: &mut |_| {},
        event: &mut |_| {},
    };
    let text = serde_json::json!({"type": "message",
        "content": [{"type": "output_text", "text": "Now."}]});
    let call = serde_json::json!({"type": "function_call", "status": "incomplete",
        "call_id": "c1", "name": "Read", "arguments": "{\"file_pa"});
    for (output, cut) in [(vec![text.clone()], false), (vec![text, call], true)] {
        let event = serde_json::json!({"type": "response.incomplete", "response":
            {"status": "incomplete", "incomplete_details": {"reason": "max_output_tokens"},
             "output": output}});
        let mut stream = Stream::new(Instant::now(), &request, None, Access::Zen);
        stream.apply(&event.to_string(), &mut sinks).unwrap();
        let reply = stream.finish(&mut sinks).unwrap();
        assert_eq!(reply.stop_reason.as_deref(), Some("max_tokens"));
        assert_eq!((reply.cut_call, reply.text.as_str()), (cut, "Now."));
    }
}

#[test]
fn responses_require_final_counts_even_after_an_in_progress_estimate() {
    let request = Request {
        model: "m".into(),
        messages: Vec::new(),
        tools: Vec::new(),
        context: Default::default(),
    };
    let mut sinks = Sinks {
        delta: &mut |_| {},
        event: &mut |_| {},
    };
    for (usage, missing) in [
        (serde_json::Value::Null, (true, true)),
        (serde_json::json!({"input_tokens": 3}), (false, true)),
        (
            serde_json::json!({"input_tokens": 0, "output_tokens": 0}),
            (false, false),
        ),
    ] {
        let mut stream = Stream::new(Instant::now(), &request, None, Access::Zen);
        stream
            .apply(
                r#"{"type":"response.in_progress","response":{"usage":{"input_tokens":1,"output_tokens":1}}}"#,
                &mut sinks,
            )
            .unwrap();
        let done = serde_json::json!({"type":"response.completed","response":{"usage":usage}});
        stream.apply(&done.to_string(), &mut sinks).unwrap();
        let reply = stream.finish(&mut sinks).unwrap();
        assert_eq!(
            (reply.usage.missing_input, reply.usage.missing_output),
            missing
        );
    }
}
