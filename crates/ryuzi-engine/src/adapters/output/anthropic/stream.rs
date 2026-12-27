//! Streamed and unstreamed reply parsing and the completed reply's usage.

use std::collections::HashMap;
use std::io::BufRead;
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use crate::application::chat::Delta;
use crate::application::tools::{kept, ToolSpec};
use crate::domain::action::{Content, ToolUse};
use crate::domain::turn::{
    Block, Connection, Event, Part, Reply, Streamed, Timeline, TurnError, Usage,
};

/// The reply of a request to `model` sent without streaming: one JSON message, whose blocks are
/// read into the fresh `stream` and reported to `delta` and `report` as completed ones. A body cut
/// before its end is a cut connection.
pub(super) fn unstreamed(
    mut body: Box<dyn BufRead>,
    model: &str,
    mut stream: Stream,
    delta: &mut dyn FnMut(Delta),
    report: &mut dyn FnMut(Event),
) -> Result<Reply, TurnError> {
    let mut text = String::new();
    if body.read_to_string(&mut text).is_err() {
        return Err(TurnError::Unreachable(Connection::Dropped));
    }
    let message: Value = serde_json::from_str(&text)
        .map_err(|error| failed(format!("unreadable reply: {error}")))?;
    let first_event = Instant::now();
    stream.first_event = Some(first_event);
    stream.started = true;
    if let Some(id) = message["id"].as_str() {
        stream.message_id = id.to_owned();
    }
    if let Some(served) = message["model"].as_str() {
        stream.model = served.to_owned();
    }
    if message["usage"].is_object() {
        stream.started_usage = Some(message["usage"].to_string());
    }
    stream.count(&message["usage"]);
    let blocks = message["content"].as_array().cloned().unwrap_or_default();
    for (index, block) in blocks.iter().enumerate() {
        for event in [
            json!({"type": "content_block_start", "index": index, "content_block": block}),
            json!({"type": "content_block_stop", "index": index}),
        ] {
            stream.apply_event(&event, first_event, delta, report)?;
        }
    }
    stream.stop_reason = message["stop_reason"].as_str().map(str::to_owned);
    stream.complete = true;
    stream.finish(model)
}

pub(super) fn failed(reason: String) -> TurnError {
    TurnError::Failed(reason)
}

/// A Turn whose stream ended before its message was complete, with the usage reported until
/// then; its message names the variable the base URL comes from.
fn dropped(usage: Usage) -> TurnError {
    TurnError::Dropped {
        usage: Box::new(usage),
        gateway: "ANTHROPIC_BASE_URL",
    }
}

/// The request's ID, from the response's headers as `header` gives them: its `request-id`, else
/// its `x-amzn-requestid`, as the comparator reads them (chunk-19h2agpx.js); an empty value names
/// none (fixtures/print/stream-json-usage-and-request-id.json).
pub(super) fn request_id<'a>(header: impl Fn(&str) -> Option<&'a str>) -> Option<String> {
    ["request-id", "x-amzn-requestid"]
        .into_iter()
        .find_map(|name| header(name).filter(|id| !id.is_empty()))
        .map(str::to_owned)
}

/// The search response can contain encrypted page data. Only public link fields
/// belong in the client tool result sent back to the conversation.
#[derive(Default)]
pub(super) struct SearchResults {
    sections: Vec<String>,
    failed: bool,
}

impl SearchResults {
    fn observe(&mut self, block: &Value, text: &mut String) {
        if block["type"] != "web_search_tool_result" {
            return;
        }
        let Some(results) = block["content"].as_array() else {
            self.failed = true;
            return;
        };
        // Each server result separates runs of text. Keep one group per search.
        if !text.is_empty() {
            self.sections.push(std::mem::take(text));
        }
        let mut links = Vec::new();
        for result in results {
            if result["type"] != "web_search_result" {
                continue;
            }
            if let (Some(title), Some(url)) = (result["title"].as_str(), result["url"].as_str()) {
                links.push(json!({"title":title,"url":url}));
            }
        }
        self.sections.push(if links.is_empty() {
            "No links found.".to_owned()
        } else {
            format!("Links: {}", Value::Array(links))
        });
    }

    fn finish(mut self, text: String) -> String {
        if self.failed {
            return String::new();
        }
        if self.sections.is_empty() {
            return text;
        }
        if !text.is_empty() {
            self.sections.push(text);
        }
        self.sections.join("\n\n")
    }
}

/// A reply being assembled from its stream events.
pub(super) struct Stream {
    pub(super) search: Option<SearchResults>,
    sent: Instant,
    first_event: Option<Instant>,
    first_text: Option<Instant>,
    text: String,
    /// The message's ID and Model as `message_start` names them, and the request's ID.
    message_id: String,
    model: String,
    request_id: Option<String>,
    /// The usage object of `message_start`, as the Provider sent it.
    started_usage: Option<String>,
    /// Whether message_start arrived: from then on the Provider has served the request.
    started: bool,
    /// The text, thinking or tool use block being streamed.
    block: Option<OpenBlock>,
    /// The completed blocks, in order.
    content: Vec<Content>,
    /// The tools the request offered, whose schemas a tool use's input is kept to (`kept`).
    pub(super) tools: Vec<ToolSpec>,
    /// Subscription tool-name mapping: the suffixed name the Model was offered, to the tool's own.
    pub(super) tool_names: HashMap<String, String>,
    /// Whether a content block of any type has started and not stopped.
    in_block: bool,
    /// Whether a tool use stopped before its input was whole.
    cut_call: bool,
    /// Whether the last block is a tool use that gave no input at all: one without input, or, in a
    /// reply that the output limit stopped, one that was cut before any of it came.
    bare_call: bool,
    stop_reason: Option<String>,
    /// Whether message_delta gave a stop reason after the last content event.
    stop_reason_last: bool,
    usage: Usage,
    /// A summary request rejected after message_start and before any content
    /// can fall back to a non-streaming request.
    pub(super) bad_request_before_content: bool,
    /// Whether message_stop arrived.
    complete: bool,
}

/// A block being streamed: its index and kind, its text so far (a tool use's input JSON as it
/// arrives) and, for thinking, its signature, and when it started.
struct OpenBlock {
    index: u64,
    kind: Kind,
    text: String,
    signature: String,
    started: Instant,
}

/// What a streamed block is.
#[derive(Clone, PartialEq, Eq)]
enum Kind {
    Text,
    Thinking,
    /// A tool use: its ID, its tool's name and the input its start event gave.
    Tool {
        id: String,
        name: String,
        input: Map<String, Value>,
    },
}

impl Stream {
    pub(super) fn interrupted_text(&self) -> Option<Part> {
        let open = self.block.as_ref()?;
        if open.kind != Kind::Text || open.text.is_empty() {
            return None;
        }
        Some(Part {
            message_id: self.message_id.clone(),
            model: self.model.clone(),
            request_id: self.request_id.clone(),
            started_usage: self.started_usage.clone(),
            usage: self.usage.clone(),
            block: Block::Text(open.text.clone()),
        })
    }

    pub(super) fn new(sent: Instant, model: &str, request_id: Option<String>) -> Stream {
        Stream {
            search: None,
            sent,
            first_event: None,
            first_text: None,
            text: String::new(),
            message_id: String::new(),
            model: model.to_owned(),
            request_id,
            started_usage: None,
            started: false,
            block: None,
            content: Vec::new(),
            tools: Vec::new(),
            tool_names: HashMap::new(),
            in_block: false,
            cut_call: false,
            bare_call: false,
            stop_reason: None,
            stop_reason_last: false,
            usage: Usage::unreported(),
            bad_request_before_content: false,
            complete: false,
        }
    }

    /// Applies one event's data, reports a text part or a text block's end to `delta` and a block's
    /// start, a thinking or signature delta or a completed text or thinking block to `report`,
    /// and then the event itself, if it is one of the six a reply's stream is made of (pings and
    /// errors are not); `Ok(true)` once the message has stopped.
    pub(super) fn apply(
        &mut self,
        data: &str,
        delta: &mut dyn FnMut(Delta),
        report: &mut dyn FnMut(Event),
    ) -> Result<bool, TurnError> {
        let now = Instant::now();
        self.first_event.get_or_insert(now);
        let event: Value = serde_json::from_str(data)
            .map_err(|error| failed(format!("unreadable reply event: {error}")))?;
        let applied = self.apply_event(&event, now, delta, report)?;
        if let Some(
            "message_start"
            | "content_block_start"
            | "content_block_delta"
            | "content_block_stop"
            | "message_delta"
            | "message_stop",
        ) = event["type"].as_str()
        {
            let after = now.saturating_duration_since(self.sent);
            let starts_tool = event["type"] == "content_block_start"
                && matches!(
                    event["content_block"]["type"].as_str(),
                    Some("tool_use" | "server_tool_use" | "mcp_tool_use")
                );
            let tool_start =
                starts_tool.then(|| Box::new((self.model.clone(), self.usage.clone())));
            report(Event::Streamed(Box::new(Streamed {
                event,
                after,
                tool_start,
            })));
        }
        Ok(applied)
    }

    fn apply_event(
        &mut self,
        event: &Value,
        now: Instant,
        delta: &mut dyn FnMut(Delta),
        report: &mut dyn FnMut(Event),
    ) -> Result<bool, TurnError> {
        let kind = event["type"].as_str();
        if let Some("content_block_start" | "content_block_delta" | "content_block_stop") = kind {
            self.stop_reason_last = false;
        }
        match kind {
            Some("message_start") => {
                self.started = true;
                let message = &event["message"];
                if let Some(id) = message["id"].as_str() {
                    self.message_id = id.to_owned();
                }
                if let Some(model) = message["model"].as_str() {
                    self.model = model.to_owned();
                }
                if message["usage"].is_object() {
                    self.started_usage = Some(message["usage"].to_string());
                }
                self.count(&message["usage"]);
                // message_start counts only the output generated so far.
                self.usage.missing_output = true;
            }
            Some("content_block_start") => {
                self.in_block = true;
                self.bare_call = false;
                report(Event::BlockStart);
                let block = &event["content_block"];
                if let Some(results) = &mut self.search {
                    results.observe(block, &mut self.text);
                }
                let kind = match block["type"].as_str() {
                    Some("text") => Kind::Text,
                    Some("thinking") => Kind::Thinking,
                    Some("tool_use") => Kind::Tool {
                        id: block["id"].as_str().unwrap_or_default().to_owned(),
                        name: {
                            let name = block["name"].as_str().unwrap_or_default();
                            self.tool_names
                                .get(name)
                                .map_or_else(|| name.to_owned(), Clone::clone)
                        },
                        input: block["input"].as_object().cloned().unwrap_or_default(),
                    },
                    // Other blocks are not reported yet.
                    _ => return Ok(false),
                };
                match &kind {
                    Kind::Tool { name, .. } => delta(Delta::ToolStart(name.clone())),
                    kind => delta(Delta::BlockStart {
                        thinking: *kind == Kind::Thinking,
                    }),
                }
                self.block = Some(OpenBlock {
                    index: event["index"].as_u64().unwrap_or_default(),
                    kind: kind.clone(),
                    text: String::new(),
                    signature: block["signature"].as_str().unwrap_or_default().to_owned(),
                    started: now,
                });
                match kind {
                    Kind::Thinking => self.push_thinking(block["thinking"].as_str()),
                    Kind::Text => self.push_text(block["text"].as_str(), now, delta),
                    Kind::Tool { .. } => {}
                }
            }
            Some("content_block_delta") => {
                let change = &event["delta"];
                match change["type"].as_str() {
                    Some("text_delta") => self.push_text(change["text"].as_str(), now, delta),
                    Some("input_json_delta") => {
                        let json = change["partial_json"].as_str().unwrap_or_default();
                        if let Some(block) = self.block.as_mut() {
                            if let Kind::Tool { .. } = block.kind {
                                block.text.push_str(json);
                            }
                        }
                        delta(Delta::ToolInput(json.to_owned()));
                    }
                    Some("thinking_delta") => {
                        let text = change["thinking"].as_str();
                        self.push_thinking(text);
                        delta(Delta::Thinking(text.unwrap_or_default().to_owned()));
                        report(Event::Thinking {
                            text: text.unwrap_or_default().to_owned(),
                            estimated_tokens: change["estimated_tokens"].as_f64(),
                        });
                    }
                    // The block keeps its last signature delta, as on the comparator.
                    Some("signature_delta") => {
                        let signature = change["signature"].as_str().unwrap_or_default();
                        if let Some(block) = self
                            .block
                            .as_mut()
                            .filter(|block| block.kind == Kind::Thinking)
                        {
                            signature.clone_into(&mut block.signature);
                        }
                        report(Event::Signature(signature.to_owned()));
                    }
                    _ => {}
                }
            }
            Some("content_block_stop") => {
                self.in_block = false;
                let index = event["index"].as_u64().unwrap_or_default();
                if let Some(block) = self.block.take_if(|block| block.index == index) {
                    let block = match block.kind {
                        Kind::Thinking => {
                            delta(Delta::BlockEnd);
                            self.content.push(Content::Thinking {
                                thinking: block.text.clone(),
                                origin: None,
                                signature: block.signature.clone(),
                                took: None,
                            });
                            Block::Thinking {
                                thinking: block.text,
                                signature: block.signature,
                                duration: now.saturating_duration_since(block.started),
                            }
                        }
                        Kind::Text => {
                            delta(Delta::BlockEnd);
                            if !block.text.is_empty() {
                                self.content.push(Content::Text(block.text.clone()));
                            }
                            Block::Text(block.text)
                        }
                        Kind::Tool { id, name, input } => {
                            // The streamed input, or the start event's when none streamed.
                            let input = match block.text.trim() {
                                "" => {
                                    self.bare_call = input.is_empty();
                                    input
                                }
                                text => serde_json::from_str::<Map<String, Value>>(text)
                                    .unwrap_or_else(|_| {
                                        self.cut_call = true;
                                        Map::new()
                                    }),
                            };
                            let call = kept(&ToolUse { id, name, input }, &self.tools);
                            delta(Delta::ToolUse(call.clone()));
                            self.content.push(Content::ToolUse(call.clone()));
                            Block::ToolUse(call)
                        }
                    };
                    report(Event::Block(Box::new(Part {
                        message_id: self.message_id.clone(),
                        model: self.model.clone(),
                        request_id: self.request_id.clone(),
                        started_usage: self.started_usage.clone(),
                        usage: self.usage.clone(),
                        block,
                    })));
                }
            }
            Some("message_delta") => {
                if let Some(reason) = event["delta"]["stop_reason"].as_str() {
                    self.stop_reason = Some(reason.to_owned());
                    self.stop_reason_last = true;
                }
                self.count(&event["usage"]);
            }
            Some("message_stop") => {
                self.complete = true;
                return Ok(true);
            }
            Some("error") => {
                self.bad_request_before_content = self.started
                    && self.content.is_empty()
                    && !self.in_block
                    && event["error"]["type"] == "invalid_request_error";
                let message = event["error"]["message"]
                    .as_str()
                    .unwrap_or("unknown error");
                return Err(failed(format!("the Provider reported an error: {message}")));
            }
            // Pings, thinking and other blocks add nothing to the reply's text.
            _ => {}
        }
        Ok(false)
    }

    fn push_text(&mut self, text: Option<&str>, now: Instant, delta: &mut dyn FnMut(Delta)) {
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            self.first_text.get_or_insert(now);
            self.text.push_str(text);
            if let Some(block) = self.block.as_mut().filter(|block| block.kind == Kind::Text) {
                block.text.push_str(text);
            }
            delta(Delta::Text(text.to_owned()));
        }
    }

    fn push_thinking(&mut self, thinking: Option<&str>) {
        if let Some(block) = self
            .block
            .as_mut()
            .filter(|block| block.kind == Kind::Thinking)
        {
            block.text.push_str(thinking.unwrap_or_default());
        }
    }

    /// Takes what a usage object of message_start or message_delta reports, as the comparator
    /// updates a reply's usage (chunk-apeq4vjx.js, wwe): a member it leaves out or sets to null
    /// keeps the earlier value, and so does an input, cache-read or cache-creation count of 0. The
    /// cache writes by duration are taken whenever they add up to more than 0, and then, without a
    /// cache-creation count, their sum gives it. Model usage's count of those writes follows.
    fn count(&mut self, usage: &Value) {
        let count = |value: &Value| value.as_u64();
        let positive = |name: &str| count(&usage[name]).filter(|&tokens| tokens > 0);
        let text = |name: &str| usage[name].as_str().map(str::to_owned);
        let cache = &usage["cache_creation"];
        let one_hour = count(&cache["ephemeral_1h_input_tokens"]);
        let five_minutes = count(&cache["ephemeral_5m_input_tokens"]);
        let written = one_hour.unwrap_or(0) + five_minutes.unwrap_or(0);
        let tools = &usage["server_tool_use"];
        let reported = &mut self.usage;
        reported.missing_input &= count(&usage["input_tokens"]).is_none();
        reported.missing_output &= count(&usage["output_tokens"]).is_none();
        let updates = [
            (&mut reported.input_tokens, positive("input_tokens")),
            (
                &mut reported.cache_creation_input_tokens,
                positive("cache_creation_input_tokens").or((written > 0).then_some(written)),
            ),
            (
                &mut reported.cache_read_input_tokens,
                positive("cache_read_input_tokens"),
            ),
            (&mut reported.output_tokens, count(&usage["output_tokens"])),
            (
                &mut reported.thinking_tokens,
                count(&usage["output_tokens_details"]["thinking_tokens"]),
            ),
            (
                &mut reported.web_search_requests,
                count(&tools["web_search_requests"]),
            ),
            (
                &mut reported.web_fetch_requests,
                count(&tools["web_fetch_requests"]),
            ),
            (
                &mut reported.cache_creation_1h_tokens,
                one_hour.filter(|_| written > 0),
            ),
            (
                &mut reported.cache_creation_5m_tokens,
                five_minutes.filter(|_| written > 0),
            ),
        ];
        for (field, value) in updates {
            if let Some(value) = value {
                *field = value;
            }
        }
        for (field, value) in [
            (&mut reported.service_tier, text("service_tier")),
            (&mut reported.inference_geo, text("inference_geo")),
            (&mut reported.speed, text("speed")),
        ] {
            if value.is_some() {
                *field = value;
            }
        }
        reported.count_cache_writes();
    }

    /// The complete reply to a request for `model`. The message is complete once message_stop
    /// arrived, or, as on the comparator, once message_delta gave a stop reason with no block
    /// open and no content event after it. A stream that ended before message_start was cut
    /// before any response content (dropped-stream.json's boundary); one that ended after it
    /// and before the message was complete dropped the Turn, with the usage reported until then.
    pub(super) fn finish(mut self, model: &str) -> Result<Reply, TurnError> {
        let complete = self.complete || (self.stop_reason_last && !self.in_block);
        let (true, Some(first_event)) = (complete, self.first_event) else {
            return Err(match self.started {
                false => TurnError::Cut,
                true => dropped(self.usage),
            });
        };
        if let Some(results) = self.search {
            self.text = results.finish(self.text);
        }
        let open_call = |block: &OpenBlock| matches!(block.kind, Kind::Tool { .. });
        let limited = self.stop_reason.as_deref() == Some("max_tokens");
        let cut_call = self.cut_call
            || self.block.as_ref().is_some_and(open_call)
            || (limited && self.bare_call);
        Ok(Reply {
            model: model.to_owned(),
            text: self.text,
            cut_call,
            refused: self.stop_reason.as_deref() == Some("refusal"),
            stop_reason: self.stop_reason,
            usage: self.usage,
            timeline: Timeline {
                sent: self.sent,
                first_event,
                first_text: self.first_text,
                finished: Instant::now(),
            },
            requests: 1,
            after: None,
            content: self.content,
        })
    }

    /// The failure of a stream that sent nothing for its `idle` limit. Before message_start the
    /// request stopped before any response content and may be sent again; after it the Turn
    /// stalls with the usage reported until then, and says whether a content block had streamed
    /// (chunk-apeq4vjx.js line 2511, its `has_output`). The Turn is not re-sent (ADR 0009).
    pub(super) fn stalled(self, idle: Duration) -> TurnError {
        if !self.started {
            return TurnError::StreamStopped {
                idle: Some(idle),
                partial: None,
            };
        }
        TurnError::Stalled {
            usage: Box::new(self.usage),
            shown: self.in_block || !self.content.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Read};

    use super::super::super::sse::read_events;
    use super::*;

    fn events(wire: &'static str) -> Result<Reply, TurnError> {
        let mut stream = Stream::new(Instant::now(), "m", None);
        read_events(Box::new(wire.as_bytes()), |event| {
            stream.apply(event, &mut |_| {}, &mut |_| {})
        })?;
        stream.finish("m")
    }

    #[test]
    fn interruption_reports_the_open_text_once_without_tool_fragments() {
        let mut stream = Stream::new(Instant::now(), "example", Some("req-test".into()));
        for data in [
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hello "}}"#,
        ] {
            stream.apply(data, &mut |_| {}, &mut |_| {}).unwrap();
        }
        let part = stream.interrupted_text().unwrap();
        assert_eq!(part.block, Block::Text("Hello ".into()));
        assert_eq!(part.request_id.as_deref(), Some("req-test"));
        stream
            .apply(
                r#"{"type":"content_block_stop","index":0}"#,
                &mut |_| {},
                &mut |_| {},
            )
            .unwrap();
        assert!(stream.interrupted_text().is_none());
    }

    #[test]
    fn a_streamed_reply_joins_its_text_deltas_and_usage() {
        let reply = events(concat!(
            "event: message_start\r\n",
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":12,\"cache_read_input_tokens\":3,\"output_tokens\":1}}}\r\n\r\n",
            ": a comment\n\n",
            "event: content_block_start\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "event: ping\ndata: {\"type\":\"ping\"}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"hm\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Mock \"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"reply.\"}}\n\n",
            "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":5}}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n",
        ))
        .unwrap();
        assert_eq!(reply.text, "Mock reply.");
        assert_eq!(reply.stop_reason.as_deref(), Some("end_turn"));
        assert_eq!(
            reply.usage,
            Usage {
                input_tokens: 12,
                output_tokens: 5,
                cache_read_input_tokens: 3,
                ..Usage::default()
            }
        );
        assert!(reply.timeline.first_text.is_some());
    }

    /// A call counts as cut when the output limit stopped the reply before any of its input came,
    /// and only the last one can be: one without input is whole in any other reply (ADR 0039).
    #[test]
    fn a_call_without_any_input_is_cut_when_the_limit_stopped_the_reply_there() {
        let call = |index: u32, input: Value, json: &str| {
            [
                json!({"type":"content_block_start","index":index,"content_block":{
                    "type":"tool_use","id":format!("t{index}"),"name":"Read","input":input}}),
                json!({"type":"content_block_delta","index":index,"delta":{
                    "type":"input_json_delta","partial_json":json}}),
                json!({"type":"content_block_stop","index":index}),
            ]
        };
        let cut = |calls: &[[Value; 3]], stop: &str| {
            let mut stream = Stream::new(Instant::now(), "m", None);
            let ends = [
                json!({"type":"message_delta","delta":{"stop_reason":stop}}),
                json!({"type":"message_stop"}),
            ];
            let start = [json!({"type":"message_start","message":{}})];
            for event in start.iter().chain(calls.iter().flatten()).chain(&ends) {
                (stream.apply(&event.to_string(), &mut |_| {}, &mut |_| {})).unwrap();
            }
            stream.finish("m").unwrap().cut_call
        };
        let bare = |index| call(index, json!({}), "");
        let whole = |index| call(index, json!({}), "{}");
        assert!(cut(&[bare(0)], "max_tokens"));
        assert!(cut(&[whole(0), bare(1)], "max_tokens"));
        assert!(!cut(&[bare(0)], "tool_use"));
        assert!(!cut(&[bare(0), whole(1)], "max_tokens"));
        assert!(!cut(&[call(0, json!({"file_path":"a"}), "")], "max_tokens"));
    }

    /// fixtures/print/stream-json-usage-and-request-id.json, message-start-usage-with-extra-fields:
    /// message_start's usage and then message_delta's, as the comparator updates a reply's usage
    /// (chunk-apeq4vjx.js); and that update's rules for zero, null and missing members.
    #[test]
    fn a_replys_usage_takes_each_usage_object_as_the_comparator_does() {
        let usage = |start: &str, delta: &str| {
            let wire = format!(
                "data: {{\"type\":\"message_start\",\"message\":{{\"usage\":{start}}}}}\n\n\
                 data: {{\"type\":\"message_delta\",\"delta\":{{\"stop_reason\":\"end_turn\"}},\"usage\":{delta}}}\n\n\
                 data: {{\"type\":\"message_stop\"}}\n\n"
            );
            let wire: &'static str = Box::leak(wire.into_boxed_str());
            events(wire).unwrap().usage
        };
        let rich = r#"{"input_tokens":21,"cache_creation_input_tokens":3,"cache_read_input_tokens":4,"output_tokens":2,"service_tier":"priority","cache_creation":{"ephemeral_5m_input_tokens":1,"ephemeral_1h_input_tokens":2},"server_tool_use":{"web_search_requests":1},"inference_geo":"us","extra_field":"kept?"}"#;
        assert_eq!(
            usage(rich, r#"{"output_tokens":9,"cache_read_input_tokens":5}"#),
            Usage {
                input_tokens: 21,
                output_tokens: 9,
                cache_creation_input_tokens: 3,
                cache_read_input_tokens: 5,
                web_search_requests: 1,
                cache_creation_1h_tokens: 2,
                cache_creation_5m_tokens: 1,
                counted_1h_tokens: 2,
                counted_5m_tokens: 1,
                service_tier: Some("priority".into()),
                inference_geo: Some("us".into()),
                ..Usage::default()
            }
        );
        // An input, cache-read or cache-creation count of 0 or null keeps the earlier one; an
        // output count of 0 replaces it, and null keeps it.
        let start = r#"{"input_tokens":21,"cache_creation_input_tokens":3,"cache_read_input_tokens":4,"output_tokens":2}"#;
        let kept = Usage {
            missing_output: true,
            input_tokens: 21,
            output_tokens: 2,
            cache_creation_input_tokens: 3,
            cache_read_input_tokens: 4,
            ..Usage::default()
        };
        assert_eq!(
            usage(
                start,
                r#"{"input_tokens":0,"cache_creation_input_tokens":null,"cache_read_input_tokens":0,"output_tokens":null}"#
            ),
            kept
        );
        assert_eq!(
            usage(start, r#"{"output_tokens":0}"#),
            Usage {
                missing_output: false,
                output_tokens: 0,
                ..kept.clone()
            }
        );
        // The writes by duration are taken whenever they add up to more than 0; without a
        // cache-creation count, their sum gives it.
        assert_eq!(
            usage(
                start,
                r#"{"cache_creation":{"ephemeral_1h_input_tokens":7,"ephemeral_5m_input_tokens":null}}"#
            ),
            Usage {
                cache_creation_input_tokens: 7,
                cache_creation_1h_tokens: 7,
                counted_1h_tokens: 7,
                ..kept.clone()
            }
        );
        // With a cache-creation count, the writes are taken as given, and model usage counts the
        // one-hour writes up to it and the five-minute writes up to the rest (evidence
        // 99829239-4ecb-4eff-95c9-c75187536876, j14).
        assert_eq!(
            usage(
                r#"{"input_tokens":21,"cache_creation_input_tokens":2,"cache_read_input_tokens":4,"output_tokens":2,"cache_creation":{"ephemeral_1h_input_tokens":4,"ephemeral_5m_input_tokens":1}}"#,
                r#"{"output_tokens":9}"#
            ),
            Usage {
                input_tokens: 21,
                output_tokens: 9,
                cache_creation_input_tokens: 2,
                cache_read_input_tokens: 4,
                cache_creation_1h_tokens: 4,
                cache_creation_5m_tokens: 1,
                counted_1h_tokens: 2,
                ..Usage::default()
            }
        );
        assert_eq!(
            usage(
                start,
                r#"{"cache_creation":{"ephemeral_1h_input_tokens":0,"ephemeral_5m_input_tokens":0}}"#
            ),
            kept
        );
        // The thinking, tool and service members, and a later value of each.
        assert_eq!(
            usage(
                r#"{"output_tokens_details":{"thinking_tokens":4},"server_tool_use":{"web_search_requests":1,"web_fetch_requests":2},"speed":"fast"}"#,
                r#"{"server_tool_use":{"web_fetch_requests":3},"speed":"standard","service_tier":null}"#
            ),
            Usage {
                thinking_tokens: 4,
                web_search_requests: 1,
                web_fetch_requests: 3,
                speed: Some("standard".into()),
                ..Usage::unreported()
            }
        );
    }

    /// The request ID is the response's request-id, else its x-amzn-requestid; an empty value
    /// names none (fixtures/print/stream-json-usage-and-request-id.json; chunk-19h2agpx.js).
    #[test]
    fn the_request_id_falls_back_to_x_amzn_requestid() {
        let id = |headers: &[(&'static str, &'static str)]| {
            let headers = headers.to_vec();
            request_id(move |name| {
                headers
                    .iter()
                    .find(|(header, _)| header.eq_ignore_ascii_case(name))
                    .map(|(_, value)| *value)
            })
        };
        assert_eq!(id(&[]), None);
        assert_eq!(id(&[("request-id", "")]), None);
        assert_eq!(id(&[("request-id", "req_1")]).as_deref(), Some("req_1"));
        assert_eq!(
            id(&[("X-Amzn-RequestId", "amzn_1")]).as_deref(),
            Some("amzn_1")
        );
        assert_eq!(
            id(&[("request-id", ""), ("x-amzn-requestid", "amzn_1")]).as_deref(),
            Some("amzn_1")
        );
        assert_eq!(
            id(&[("x-amzn-requestid", "amzn_1"), ("request-id", "req_1")]).as_deref(),
            Some("req_1")
        );
        assert_eq!(id(&[("x-amzn-requestid", "")]), None);
    }

    /// A reset and an orderly close alike: the body ends, or cannot be read further, before
    /// message_stop and before message_delta gave a stop reason.
    #[test]
    fn a_stream_that_ends_before_message_stop_is_a_dropped_connection() {
        let result = events(
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":12,\"output_tokens\":1}}}\n\n\
             data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Mock\"}}\n\n",
        );
        let usage = Usage {
            input_tokens: 12,
            output_tokens: 1,
            missing_output: true,
            ..Usage::default()
        };
        assert_eq!(result.unwrap_err(), dropped(usage));
        let broken = std::io::BufReader::new(Failing(
            Some(b"data: {\"type\":\"message_start\",\"message\":{\"usage\":{}}}\n\n"),
            io::ErrorKind::ConnectionReset,
        ));
        let mut stream = Stream::new(Instant::now(), "m", None);
        read_events(Box::new(broken), |event| {
            stream.apply(event, &mut |_| {}, &mut |_| {})
        })
        .unwrap();
        assert_eq!(
            stream.finish("m").unwrap_err(),
            dropped(Usage::unreported())
        );
        // A body that ends before message_start was cut before any response content.
        assert_eq!(events("").unwrap_err(), TurnError::Cut);
    }

    /// Once message_delta has given a stop reason, with no block open and no content event after
    /// it, the message is complete when the body ends there, by an orderly end or a cut, as on the
    /// comparator (evidence 2d901d77-efe7-4fc8-a19a-2acb8b65c325, n-nostop-then-reply,
    /// p-drop5-then-reply and p-reset5-then-reply). A ping after it changes nothing. A block still
    /// open, a content event after it, or a message_delta without a stop reason leaves the stream
    /// dropped: the comparator sends the request again there, which ADR 0009 does not (evidence
    /// 368d52d8-24fd-4111-8492-bf7eb6905ff7, the s- cases).
    #[test]
    fn a_stream_that_ends_after_its_stop_reason_is_complete() {
        let start = "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":12,\"output_tokens\":1}}}\n\n\
            data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n\
            data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hello world.\"}}\n\n";
        let block_stop = "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n";
        let stop_reason = |reason: &str| {
            format!(
                "data: {{\"type\":\"message_delta\",\"delta\":{{\"stop_reason\":{reason},\"stop_sequence\":null}},\"usage\":{{\"output_tokens\":5}}}}\n\n"
            )
        };
        let end_turn = stop_reason("\"end_turn\"");
        let ping = "data: {\"type\":\"ping\"}\n\n";
        let later_block = "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n\
            data: {\"type\":\"content_block_stop\",\"index\":1}\n\n";
        // The wire, ended by an orderly end of the body or by a reset after it.
        let read = |wire: String, cut: bool| {
            let wire: &'static [u8] = Box::leak(wire.into_bytes().into_boxed_slice());
            let body: Box<dyn BufRead> = match cut {
                true => Box::new(std::io::BufReader::new(Failing(
                    Some(wire),
                    io::ErrorKind::ConnectionReset,
                ))),
                false => Box::new(wire),
            };
            let mut stream = Stream::new(Instant::now(), "m", None);
            read_events(body, |event| stream.apply(event, &mut |_| {}, &mut |_| {}))?;
            stream.finish("m")
        };
        let usage = Usage {
            input_tokens: 12,
            output_tokens: 5,
            ..Usage::default()
        };
        for cut in [false, true] {
            for wire in [
                format!("{start}{block_stop}{end_turn}"),
                format!("{start}{block_stop}{end_turn}{ping}"),
            ] {
                let reply = read(wire.clone(), cut).unwrap_or_else(|error| {
                    panic!("cut {cut}: {error:?} for {wire}");
                });
                assert_eq!(reply.text, "Hello world.");
                assert_eq!(reply.stop_reason.as_deref(), Some("end_turn"));
                assert_eq!(reply.usage, usage);
            }
            for wire in [
                format!("{start}{end_turn}"),
                format!("{start}{block_stop}{end_turn}{later_block}"),
                format!("{start}{block_stop}{}", stop_reason("null")),
            ] {
                assert_eq!(
                    read(wire.clone(), cut).map(|reply| reply.text),
                    Err(dropped(usage.clone())),
                    "cut {cut}: {wire}"
                );
            }
        }
    }

    /// A body that yields its bytes, if any, then fails with an error of this kind.
    struct Failing(Option<&'static [u8]>, io::ErrorKind);

    impl Read for Failing {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            match self.0.take() {
                Some(bytes) => {
                    buffer[..bytes.len()].copy_from_slice(bytes);
                    Ok(bytes.len())
                }
                None => Err(io::Error::new(self.1, "test")),
            }
        }
    }

    /// An abort, a broken pipe or a close in the middle of a chunk is a cut like a reset; any
    /// other read error fails the Turn with its reason, and an invalid UTF-8 sequence in a line is
    /// read as a replacement character.
    #[test]
    fn only_a_cut_connection_drops_the_turn() {
        let start = b"data: {\"type\":\"message_start\",\"message\":{\"usage\":{}}}\n\n";
        let read = |body: Failing| {
            let mut stream = Stream::new(Instant::now(), "m", None);
            read_events(Box::new(std::io::BufReader::new(body)), |event| {
                stream.apply(event, &mut |_| {}, &mut |_| {})
            })
            .and_then(|()| stream.finish("m").map(|reply| reply.text))
        };
        for kind in [
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::ConnectionAborted,
            io::ErrorKind::BrokenPipe,
            io::ErrorKind::UnexpectedEof,
        ] {
            assert_eq!(
                read(Failing(Some(start), kind)),
                Err(dropped(Usage::unreported())),
                "{kind:?}"
            );
        }
        assert_eq!(
            read(Failing(Some(start), io::ErrorKind::InvalidData)),
            Err(TurnError::Failed(
                "the reply stream broke off: test".to_owned()
            ))
        );
        let mut stream = Stream::new(Instant::now(), "m", None);
        let wire: &'static [u8] = b"data: {\"type\":\"message_start\",\"message\":{\"usage\":{}}}\n\n\
            data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n\
            data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"a\xffb\"}}\n\n\
            data: {\"type\":\"message_stop\"}\n\n";
        read_events(Box::new(wire), |event| {
            stream.apply(event, &mut |_| {}, &mut |_| {})
        })
        .unwrap();
        assert_eq!(stream.finish("m").unwrap().text, "a\u{FFFD}b");
    }

    /// Each block's start, each thinking and signature delta, with the estimate a thinking delta
    /// carries as any JSON number, and each completed block are reported as their events arrive;
    /// the block keeps its last signature delta. The shell gets the thinking block's start, text
    /// and end.
    #[test]
    fn stream_events_are_reported_as_they_arrive() {
        let wire = concat!(
            "data: {\"type\":\"message_start\",\"message\":{\"usage\":{}}}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"Hm.\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"\",\"estimated_tokens\":7}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"bG9uZ2VyLXNpZw==\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"c2ln\"}}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"tool_use\",\"id\":\"t\",\"name\":\"n\",\"input\":{}}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"a\\\": \"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"1, \\\"b\\\": 2}\"}}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":1}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n",
        );
        let (mut events, mut parts) = (Vec::new(), Vec::new());
        let mut stream = Stream::new(Instant::now(), "m", None);
        read_events(Box::new(wire.as_bytes()), |data| {
            stream.apply(data, &mut |part| parts.push(part), &mut |event| {
                events.push(event)
            })
        })
        .unwrap();
        // The events themselves are reported as well (`each_stream_event_is_reported_as_sent`).
        events.retain(|event| !matches!(event, Event::Streamed(_)));
        let thinking = |text: &str, estimated_tokens| Event::Thinking {
            text: text.to_owned(),
            estimated_tokens,
        };
        assert_eq!(
            events[..5],
            [
                Event::BlockStart,
                thinking("Hm.", None),
                thinking("", Some(7.0)),
                Event::Signature("bG9uZ2VyLXNpZw==".to_owned()),
                Event::Signature("c2ln".to_owned()),
            ]
        );
        let call = ToolUse {
            id: "t".into(),
            name: "n".into(),
            input: serde_json::from_str(r#"{"a": 1, "b": 2}"#).unwrap(),
        };
        assert_eq!(
            parts,
            [
                Delta::BlockStart { thinking: true },
                Delta::Thinking("Hm.".into()),
                Delta::Thinking(String::new()),
                Delta::BlockEnd,
                Delta::ToolStart("n".into()),
                Delta::ToolInput("{\"a\": ".into()),
                Delta::ToolInput("1, \"b\": 2}".into()),
                Delta::ToolUse(call.clone()),
            ]
        );
        assert!(matches!(
            &events[5],
            Event::Block(part) if matches!(
                &part.block,
                Block::Thinking { thinking, signature, .. } if thinking == "Hm." && signature == "c2ln"
            )
        ));
        // A tool use block is reported when it stops, its input joined from its deltas.
        assert_eq!(events[6], Event::BlockStart);
        assert!(matches!(
            &events[7],
            Event::Block(part) if part.block == Block::ToolUse(call.clone())
        ));
        assert_eq!(events.len(), 8);
        let mut stream = Stream::new(Instant::now(), "m", None);
        read_events(Box::new(wire.as_bytes()), |data| {
            stream.apply(data, &mut |_| {}, &mut |_| {})
        })
        .unwrap();
        let reply = stream.finish("m").unwrap();
        assert!(matches!(&reply.content[1], Content::ToolUse(used) if *used == call));
    }

    /// Each event of the six kinds a reply's stream is made of is reported as the Provider sent
    /// it, its members in their order, after what its own handling reports: a completed block
    /// before its content_block_stop. A ping is not.
    #[test]
    fn each_stream_event_is_reported_as_sent() {
        let sent = [
            r#"{"type":"message_start","message":{"id":"msg","usage":{"output_tokens":1,"input_tokens":2}}}"#,
            r#"{"type":"ping"}"#,
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"a"}}"#,
            r#"{"type":"content_block_stop","index":0}"#,
            r#"{"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},"usage":{"output_tokens":3}}"#,
            r#"{"type":"message_stop"}"#,
        ];
        let wire: String = sent
            .iter()
            .map(|data| format!("data: {data}\n\n"))
            .collect();
        let mut reported = Vec::new();
        let mut stream = Stream::new(Instant::now(), "m", None);
        read_events(Box::new(std::io::Cursor::new(wire)), |data| {
            stream.apply(data, &mut |_| {}, &mut |event| {
                reported.push(match event {
                    Event::Streamed(streamed) => streamed.event.to_string(),
                    Event::BlockStart => "block start".to_owned(),
                    Event::Block(_) => "block".to_owned(),
                    other => panic!("{other:?}"),
                })
            })
        })
        .unwrap();
        assert_eq!(
            reported,
            [
                sent[0],
                "block start",
                sent[2],
                sent[3],
                "block",
                sent[4],
                sent[5],
                sent[6]
            ]
        );
    }

    /// A progress summary stops at any of these tool starts (chunk-4zpg8dzx.js, Vd,
    /// and chunk-apeq4vjx.js, BMn). Only usage up to that block counts.
    #[test]
    fn each_tool_start_reports_the_model_and_usage_so_far() {
        let mut starts = Vec::new();
        for kind in ["tool_use", "server_tool_use", "mcp_tool_use", "text"] {
            let mut stream = Stream::new(Instant::now(), "requested", None);
            let message = json!({"type":"message_start","message":{"model":"answered",
                "usage":{"input_tokens":12,"output_tokens":1}}});
            let block =
                json!({"type":"content_block_start","index":0,"content_block":{"type":kind}});
            let mut report = |event| {
                let Event::Streamed(part) = event else { return };
                if let Some(start) = part.tool_start {
                    let (model, usage) = *start;
                    assert_eq!(model, "answered");
                    assert_eq!((usage.input_tokens, usage.output_tokens), (12, 1));
                    starts.push(part.event["content_block"]["type"].clone());
                }
            };
            for event in [message, block] {
                stream
                    .apply(&event.to_string(), &mut |_| {}, &mut report)
                    .unwrap();
            }
        }
        assert_eq!(starts, ["tool_use", "server_tool_use", "mcp_tool_use"]);
    }

    /// A thinking block, then a text block: each is reported as it stops, with the message's ID
    /// and Model, the request's ID and the usage so far; only the text reaches the reply.
    #[test]
    fn completed_blocks_are_reported_with_their_message() {
        let wire = concat!(
            "data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"model\":\"served\",\"usage\":{\"input_tokens\":12,\"output_tokens\":1}}}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"Hm.\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"c2ln\"}}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
            "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
            "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hi.\"}}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":1}\n\n",
            "data: {\"type\":\"message_stop\"}\n\n",
        );
        let mut parts = Vec::new();
        let mut stream = Stream::new(Instant::now(), "m", Some("req_1".into()));
        read_events(Box::new(wire.as_bytes()), |event| {
            stream.apply(event, &mut |_| {}, &mut |event| {
                if let Event::Block(part) = event {
                    parts.push(part)
                }
            })
        })
        .unwrap();
        assert_eq!(stream.finish("m").unwrap().text, "Hi.");
        assert_eq!(parts.len(), 2);
        let Block::Thinking {
            thinking,
            signature,
            ..
        } = &parts[0].block
        else {
            panic!("{parts:?}");
        };
        assert_eq!((thinking.as_str(), signature.as_str()), ("Hm.", "c2ln"));
        assert_eq!(parts[1].block, Block::Text("Hi.".into()));
        for part in &parts {
            assert_eq!(part.message_id, "msg_1");
            assert_eq!(part.model, "served");
            assert_eq!(part.request_id.as_deref(), Some("req_1"));
            assert_eq!(part.usage.input_tokens, 12);
        }
    }

    #[test]
    fn an_error_event_is_a_failure_with_its_message() {
        let result = events(
            "event: error\ndata: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n\n",
        );
        assert_eq!(
            result.unwrap_err(),
            TurnError::Failed("the Provider reported an error: Overloaded".to_owned())
        );
    }

    #[test]
    fn web_search_keeps_each_group_of_public_links_in_reply_order() {
        let blocks = [
            json!({"type":"text","text":"Start."}),
            json!({"type":"web_search_tool_result","content":[
                {"type":"web_search_result","title":"Heron","url":"https://example.org/h","encrypted_content":"private"},
                {"type":"web_search_result","title":"Egret","url":"https://example.org/e"}
            ]}),
            json!({"type":"text","text":"First."}),
            json!({"type":"text","text":"Next."}),
            json!({"type":"web_search_tool_result","content":[]}),
            json!({"type":"text","text":"Last."}),
        ];
        let expected = concat!(
            "Start.\n\nLinks: [{\"title\":\"Heron\",\"url\":\"https://example.org/h\"},",
            "{\"title\":\"Egret\",\"url\":\"https://example.org/e\"}]\n\n",
            "First.Next.\n\nNo links found.\n\nLast."
        );

        let body = json!({"content":blocks,"stop_reason":"end_turn"}).to_string();
        let mut stream = Stream::new(Instant::now(), "m", None);
        stream.search = Some(SearchResults::default());
        let body = Box::new(std::io::Cursor::new(body));
        let reply = unstreamed(body, "m", stream, &mut |_| {}, &mut |_| {}).unwrap();
        assert_eq!(reply.text, expected);

        let mut stream = Stream::new(Instant::now(), "m", None);
        stream.search = Some(SearchResults::default());
        let mut emit = |event: Value| {
            stream
                .apply(&event.to_string(), &mut |_| {}, &mut |_| {})
                .unwrap();
        };
        emit(json!({"type":"message_start","message":{"id":"search"}}));
        for (index, block) in blocks.iter().enumerate() {
            emit(json!({"type":"content_block_start","index":index,"content_block":block}));
            emit(json!({"type":"content_block_stop","index":index}));
        }
        emit(json!({"type":"message_stop"}));
        assert_eq!(stream.finish("m").unwrap().text, expected);
    }

    /// Such a message's calls and thinking are the reply's as well: without its call, a reply that
    /// stopped for one would end a sub-agent before its work is done.
    #[test]
    fn an_unstreamed_reply_keeps_its_calls_and_thinking() {
        let body = json!({"id": "msg_1", "stop_reason": "tool_use", "content": [
            {"type": "thinking", "thinking": "Read it.", "signature": "sig"},
            {"type": "text", "text": "Reading."},
            {"type": "tool_use", "id": "t1", "name": "mapped", "input": {"file_path": "a.txt"}},
        ]});
        let mut stream = Stream::new(Instant::now(), "m", None);
        stream.tool_names = [("mapped".to_owned(), "Read".to_owned())].into();
        let (mut parts, mut blocks) = (Vec::new(), Vec::new());
        let reply = unstreamed(
            Box::new(std::io::Cursor::new(body.to_string())),
            "m",
            stream,
            &mut |delta| parts.push(delta),
            &mut |event| {
                if let Event::Block(part) = event {
                    blocks.push(part.block)
                }
            },
        )
        .unwrap();
        let input = json!({"file_path": "a.txt"});
        let call = ToolUse {
            id: "t1".into(),
            name: "Read".into(),
            input: input.as_object().unwrap().clone(),
        };
        let thinking = Content::Thinking {
            thinking: "Read it.".into(),
            signature: "sig".into(),
            origin: None,
            took: None,
        };
        let text = Content::Text("Reading.".into());
        assert_eq!(
            reply.content,
            [thinking, text, Content::ToolUse(call.clone())]
        );
        assert_eq!(reply.unfinished(), None);
        assert_eq!(parts.last(), Some(&Delta::ToolUse(call.clone())));
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[2], Block::ToolUse(call));
    }

    /// A request sent without streaming gets one JSON message: its text blocks are reported as
    /// completed blocks and joined into the reply, with its usage and stop reason.
    #[test]
    fn an_unstreamed_reply_is_read_from_one_json_message() {
        let body = r#"{"id":"msg_1","type":"message","role":"assistant","model":"served","content":[{"type":"text","text":"Hello "},{"type":"text","text":"world."}],"stop_reason":"end_turn","usage":{"input_tokens":12,"output_tokens":5}}"#;
        let (mut parts, mut blocks) = (Vec::new(), Vec::new());
        let reply = unstreamed(
            Box::new(body.as_bytes()),
            "m",
            Stream::new(Instant::now(), "m", Some("req_1".into())),
            &mut |delta| parts.push(delta),
            &mut |event| {
                if let Event::Block(part) = event {
                    blocks.push(*part)
                }
            },
        )
        .unwrap();
        assert_eq!(reply.text, "Hello world.");
        assert_eq!(reply.stop_reason.as_deref(), Some("end_turn"));
        assert_eq!(
            (reply.usage.input_tokens, reply.usage.output_tokens),
            (12, 5)
        );
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[1].block, Block::Text("world.".into()));
        assert_eq!(
            (blocks[0].message_id.as_str(), blocks[0].model.as_str()),
            ("msg_1", "served")
        );
        assert_eq!(parts[0], Delta::BlockStart { thinking: false });
    }
}
