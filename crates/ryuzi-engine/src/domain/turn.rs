//! A Turn's reply as its Provider streamed it: the text, why it stopped, the tokens it used and
//! when each part arrived, the events of its stream; and the follow-up a reply without visible
//! output gets (ADR 0039).

pub mod counting;
pub mod failure;

use std::ops::Add;
use std::time::{Duration, Instant};

use super::action::{Content, ToolUse};
use super::retry::Retrying;
use super::session::Message;

/// What follows up a reply that ended normally with no visible output (ADR 0039,
/// fixtures/print/no-content-block-follow-up.json): a short functional message to the Model,
/// kept as the comparator sends it (ADR 0025).
const NO_VISIBLE_OUTPUT: &str = "[Your previous response had no visible output. Please continue \
                                 and produce a user-visible response.]";
/// What follows up such a reply that stopped at the output limit.
const OUTPUT_LIMIT: &str = "Output token limit hit. Resume directly — no apology, no recap of \
                            what you were doing. Pick up mid-thought if that is where the cut \
                            happened. Break remaining work into smaller pieces.";
/// What follows a reply the Provider's safety check stopped: a short functional message to the
/// Model, kept as the comparator sends it (ADR 0025, fixtures/print/unfinished-reply.json).
const REFUSED: &str = "Your response above was stopped by a safety classifier — this is not a \
                       tool or API error. The rest of it was withheld, and tool calls in it that \
                       had not finished did not run. Do not produce that content again, even \
                       reworded.";
/// What follows a reply that stopped for a tool call and holds none.
const NO_CALL: &str = "The previous response failed to produce a valid tool call. Please retry \
                       the tool call now.";

/// Catalog limits of the account and Model that served a request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModelLimits {
    pub context_window: Option<u64>,
    pub max_output_tokens: Option<u64>,
}

/// The context occupied by one Provider reply, independent of Turn and Session totals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContextUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_input_tokens: u64,
    pub cache_read_input_tokens: u64,
}

impl ContextUsage {
    pub fn tokens(self) -> Option<u64> {
        let input = self
            .input_tokens
            .saturating_add(self.cache_creation_input_tokens)
            .saturating_add(self.cache_read_input_tokens);
        (input != 0).then(|| input.saturating_add(self.output_tokens))
    }
}

/// Token counts a Provider reports for one reply, and how it served the request where it says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// A follow-up combines costs, but only its final response describes the context.
    pub last_reply: Option<ContextUsage>,
    pub limits: ModelLimits,
    /// Missing counts stay distinct from explicit zeroes, including across requests.
    pub missing_input: bool,
    pub missing_output: bool,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_input_tokens: u64,
    pub cache_read_input_tokens: u64,
    /// The output tokens the Provider counts as thinking.
    pub thinking_tokens: u64,
    /// The web searches and web fetches the Provider ran itself.
    pub web_search_requests: u64,
    pub web_fetch_requests: u64,
    /// The cache-creation tokens written to the one-hour and to the five-minute cache.
    pub cache_creation_1h_tokens: u64,
    pub cache_creation_5m_tokens: u64,
    /// The cache writes by duration as model usage counts them: each request's one-hour writes up
    /// to its cache-creation count, then its five-minute writes up to the rest (chunk-48dbct1s.js,
    /// IKn), added up over requests (chunk-apeq4vjx.js, hTo). `count_cache_writes` sets them for
    /// one request.
    pub counted_1h_tokens: u64,
    pub counted_5m_tokens: u64,
    /// The service tier, inference region and speed the Provider names.
    pub service_tier: Option<String>,
    pub inference_geo: Option<String>,
    pub speed: Option<String>,
}

impl Usage {
    pub fn context(&self) -> ContextUsage {
        self.last_reply.unwrap_or(ContextUsage {
            input_tokens: self.input_tokens,
            output_tokens: self.output_tokens,
            cache_creation_input_tokens: self.cache_creation_input_tokens,
            cache_read_input_tokens: self.cache_read_input_tokens,
        })
    }

    /// A new request has no reported counts yet. The default is an empty sum.
    pub fn unreported() -> Self {
        Self {
            missing_input: true,
            missing_output: true,
            ..Self::default()
        }
    }

    /// The output tokens the Provider reported once the reply was complete, 0 if it did not.
    pub fn reported_output(&self) -> u64 {
        match self.missing_output {
            true => 0,
            false => self.output_tokens,
        }
    }

    /// Counts one request's cache writes by duration as model usage counts them, from that
    /// request's own counts: the one-hour writes up to the cache-creation count, then the
    /// five-minute writes up to what is left of it.
    pub fn count_cache_writes(&mut self) {
        let created = self.cache_creation_input_tokens;
        self.counted_1h_tokens = self.cache_creation_1h_tokens.min(created);
        self.counted_5m_tokens = self
            .cache_creation_5m_tokens
            .min(created - self.counted_1h_tokens);
    }
}

/// The usage of two requests, as the comparator adds them up (chunk-apeq4vjx.js, hWt and hTo): the
/// counts summed, each request's counted cache writes too, and the later request's service tier,
/// inference region and speed.
impl Add for Usage {
    type Output = Usage;

    fn add(self, other: Usage) -> Usage {
        Usage {
            last_reply: other.last_reply,
            limits: other.limits,
            missing_input: self.missing_input || other.missing_input,
            missing_output: self.missing_output || other.missing_output,
            input_tokens: self.input_tokens + other.input_tokens,
            output_tokens: self.output_tokens + other.output_tokens,
            cache_creation_input_tokens: self.cache_creation_input_tokens
                + other.cache_creation_input_tokens,
            cache_read_input_tokens: self.cache_read_input_tokens + other.cache_read_input_tokens,
            thinking_tokens: self.thinking_tokens + other.thinking_tokens,
            web_search_requests: self.web_search_requests + other.web_search_requests,
            web_fetch_requests: self.web_fetch_requests + other.web_fetch_requests,
            cache_creation_1h_tokens: self.cache_creation_1h_tokens
                + other.cache_creation_1h_tokens,
            cache_creation_5m_tokens: self.cache_creation_5m_tokens
                + other.cache_creation_5m_tokens,
            counted_1h_tokens: self.counted_1h_tokens + other.counted_1h_tokens,
            counted_5m_tokens: self.counted_5m_tokens + other.counted_5m_tokens,
            service_tier: other.service_tier,
            inference_geo: other.inference_geo,
            speed: other.speed,
        }
    }
}

/// When the parts of a reply arrived.
#[derive(Clone, Copy, Debug)]
pub struct Timeline {
    /// The request was about to be sent.
    pub sent: Instant,
    /// The first event of the reply arrived.
    pub first_event: Instant,
    /// The first reply text arrived; `None` when the reply has no text.
    pub first_text: Option<Instant>,
    /// The reply was complete.
    pub finished: Instant,
}

/// A complete reply to one submitted prompt.
#[derive(Clone, Debug)]
pub struct Reply {
    /// The Model ID the request named, unchanged.
    pub model: String,
    /// The reply's text blocks, in order.
    pub text: String,
    pub stop_reason: Option<String>,
    /// Whether the Provider's safety check stopped the reply before it was finished, which the
    /// Model's own words declining a request are not.
    pub refused: bool,
    pub usage: Usage,
    pub timeline: Timeline,
    /// How many requests the reply took: two after a follow-up.
    pub requests: u64,
    /// The follow-up's text it came after, if one was sent ([`Reply::followed_up`]).
    pub after: Option<&'static str>,
    /// Whether the input of a call in it ended before it was whole. `content` leaves such a call
    /// out, or has it with the input it could not read.
    pub cut_call: bool,
    /// The last reply's content blocks, in order: thinking, text and tool uses.
    pub content: Vec<Content>,
}

impl Reply {
    /// In max-tokens-tool-120x40.json the single Write block closed before
    /// the output limit. Its result, not a blank-reply follow-up, comes next.
    pub fn complete_write_at_limit(&self) -> bool {
        self.at_limit()
            && matches!(self.content.as_slice(), [Content::ToolUse(call)]
                if call.name == "Write"
                    && !call.id.is_empty()
                    && call.file_path().is_some_and(|path| !path.is_empty())
                    && call.text("content").is_some())
    }

    /// Whether it stopped at the output limit and every call in it is whole: a sub-agent makes
    /// them (ADR 0039).
    pub fn whole_calls_at_limit(&self) -> bool {
        self.at_limit() && !self.cut_call && self.has_call()
    }

    /// The text that follows up this reply in the same Turn, if it needs one: a first reply that
    /// stopped at the end of its turn, at a stop sequence or at the output limit with no text
    /// block holding more than whitespace (no block, blank text or thinking only). One of a
    /// sub-agent, a `child`, that stopped at the limit needs one when it is
    /// [`Reply::cut_short`]. Only one follow-up is sent per Turn.
    pub fn follow_up(&self, child: bool) -> Option<&'static str> {
        let needed = match child && self.at_limit() {
            true => self.cut_short(),
            false => is_blank(&self.text) && !self.complete_write_at_limit(),
        };
        if self.requests > 1 || !needed {
            return None;
        }
        match self.stop_reason.as_deref()? {
            "end_turn" | "stop_sequence" => Some(NO_VISIBLE_OUTPUT),
            "max_tokens" => Some(OUTPUT_LIMIT),
            _ => None,
        }
    }

    /// Whether it stopped at the output limit in the middle of a call, or with neither text nor a
    /// call: nothing a sub-agent can end with (ADR 0039).
    pub fn cut_short(&self) -> bool {
        self.at_limit() && (self.cut_call || (is_blank(&self.text) && !self.has_call()))
    }

    pub fn at_limit(&self) -> bool {
        self.stop_reason.as_deref() == Some("max_tokens")
    }

    fn has_call(&self) -> bool {
        (self.content.iter()).any(|block| matches!(block, Content::ToolUse(_)))
    }

    /// Why the Turn cannot end with this reply, if it stopped before it was finished.
    pub fn unfinished(&self) -> Option<Unfinished> {
        match self.stop_reason.as_deref() {
            _ if self.refused => Some(Unfinished::Refused),
            Some("tool_use") if !self.has_call() => Some(Unfinished::NoCall),
            _ => None,
        }
    }

    /// This reply followed by `next`, the reply to the follow-up with the text `text`.
    pub fn followed_up(self, text: &'static str, next: Reply) -> Reply {
        Reply {
            after: Some(text),
            ..self.followed_by(next)
        }
    }

    /// This reply followed by `next`, its follow-up's reply: the Turn's reply is the follow-up's,
    /// with the usage of both requests, timed from the first request.
    pub fn followed_by(self, next: Reply) -> Reply {
        let last_reply = next.usage.context();
        Reply {
            usage: Usage {
                last_reply: Some(last_reply),
                ..self.usage + next.usage
            },
            timeline: Timeline {
                sent: self.timeline.sent,
                first_event: self.timeline.first_event,
                ..next.timeline
            },
            requests: self.requests + next.requests,
            ..next
        }
    }
}

/// Why a reply stopped before it was finished (fixtures/print/unfinished-reply.json). The Turn
/// goes on from such a reply with a note, and fails once its tries are spent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfinished {
    /// The Provider's safety check stopped it.
    Refused,
    /// It stopped for a tool call and holds no whole one.
    NoCall,
}

impl Unfinished {
    /// How many such replies a Turn goes on from: of refused ones in all, of ones without their
    /// call in a row.
    pub fn tries(self) -> usize {
        match self {
            Unfinished::Refused => 1,
            Unfinished::NoCall => 2,
        }
    }

    /// What the next request tells the Model about the reply.
    pub fn note(self) -> &'static str {
        match self {
            Unfinished::Refused => REFUSED,
            Unfinished::NoCall => NO_CALL,
        }
    }

    /// The blocks of the reply that the next request keeps, of `content`: a refused reply's text
    /// and whole calls, without its thinking; nothing of one without its call.
    pub fn kept(self, content: Vec<Content>) -> Vec<Content> {
        let keeps = |block: &Content| match block {
            Content::Thinking { .. } => false,
            // The Provider refuses a request with a blank text block.
            Content::Text(text) => !is_blank(text),
            _ => true,
        };
        match self {
            Unfinished::Refused => content.into_iter().filter(keeps).collect(),
            Unfinished::NoCall => Vec::new(),
        }
    }
}

/// A Turn's elapsed time as the spinner and completion rows write it, in the comparator's format:
/// whole seconds under a minute; from a minute on, minutes and seconds rounded to the nearest
/// second, with hours before them from an hour on, and days, hours and minutes from a day on
/// (evidence 9ee8894d-0f40-4e93-ae0e-7eb65adb07fa, claude-b-stream-one-line run 1: '1m 1s' at
/// 61,143 ms; hours and days by static reading of its bundle's duration format).
pub fn duration(elapsed: Duration) -> String {
    let ms = elapsed.as_millis();
    if ms < 60_000 {
        return format!("{}s", ms / 1000);
    }
    let mut days = ms / 86_400_000;
    let mut hours = ms % 86_400_000 / 3_600_000;
    let mut minutes = ms % 3_600_000 / 60_000;
    let mut seconds = (ms % 60_000 + 500) / 1000;
    if seconds == 60 {
        seconds = 0;
        minutes += 1;
    }
    if minutes == 60 {
        minutes = 0;
        hours += 1;
    }
    if hours == 24 {
        hours = 0;
        days += 1;
    }
    match (days, hours) {
        (0, 0) => format!("{minutes}m {seconds}s"),
        (0, _) => format!("{hours}h {minutes}m {seconds}s"),
        _ => format!("{days}d {hours}h {minutes}m"),
    }
}

/// How a follow-up's text is sent: as a system reminder of its own.
pub fn reminder(text: &str) -> String {
    format!("<system-reminder>\n{text}\n</system-reminder>")
}

/// The message that keeps a follow-up's text in the history.
pub fn follow_up_message(text: &str) -> Message {
    Message::UserBlocks(vec![Content::Text(reminder(text))])
}

/// Whether `message` is one of [`follow_up_message`]'s.
pub fn is_follow_up(message: &Message) -> bool {
    let told = |text: &str| {
        [NO_VISIBLE_OUTPUT, OUTPUT_LIMIT]
            .iter()
            .any(|follow_up| text == reminder(follow_up))
    };
    matches!(message, Message::UserBlocks(blocks)
        if matches!(blocks.as_slice(), [Content::Text(text)] if told(text)))
}

/// Whether `text` is only whitespace; an empty text is.
pub fn is_blank(text: &str) -> bool {
    text.chars().all(is_whitespace)
}

/// Whitespace and line terminators as the comparator trims them (ECMAScript's set).
pub fn is_whitespace(c: char) -> bool {
    const SINGLES: &str =
        "\t\n\u{B}\u{C}\r \u{A0}\u{1680}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";
    SINGLES.contains(c) || ('\u{2000}'..='\u{200A}').contains(&c)
}

/// Whether `c` is a control character (Cc), U+2028, U+2029 or a format character (Cf) of the
/// comparator's runtime's Unicode tables (evidence f9391fa4-092d-4289-bc24-c02191e9f370, x-all-sj
/// and x-all-json, which cover every code point of the BMP and of planes 1 and 14; Unicode places
/// no format character in the other planes).
pub fn is_control_or_format(c: char) -> bool {
    const RANGES: [(char, char); 23] = [
        ('\u{0}', '\u{1F}'),
        ('\u{7F}', '\u{9F}'),
        ('\u{AD}', '\u{AD}'),
        ('\u{600}', '\u{605}'),
        ('\u{61C}', '\u{61C}'),
        ('\u{6DD}', '\u{6DD}'),
        ('\u{70F}', '\u{70F}'),
        ('\u{890}', '\u{891}'),
        ('\u{8E2}', '\u{8E2}'),
        ('\u{180E}', '\u{180E}'),
        ('\u{200B}', '\u{200F}'),
        ('\u{2028}', '\u{202E}'),
        ('\u{2060}', '\u{2064}'),
        ('\u{2066}', '\u{206F}'),
        ('\u{FEFF}', '\u{FEFF}'),
        ('\u{FFF9}', '\u{FFFB}'),
        ('\u{110BD}', '\u{110BD}'),
        ('\u{110CD}', '\u{110CD}'),
        ('\u{13430}', '\u{1343F}'),
        ('\u{1BCA0}', '\u{1BCA3}'),
        ('\u{1D173}', '\u{1D17A}'),
        ('\u{E0001}', '\u{E0001}'),
        ('\u{E0020}', '\u{E007F}'),
    ];
    RANGES.iter().any(|(low, high)| (*low..=*high).contains(&c))
}

/// What a streamed reply reports as its events arrive, for print mode's stream-json records.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A content block of any type started.
    BlockStart,
    /// A thinking delta: its text, and the token estimate the event itself carries, if it is a
    /// JSON number.
    Thinking {
        text: String,
        estimated_tokens: Option<f64>,
    },
    /// A signature delta of a thinking block.
    Signature(String),
    /// A text or thinking block completed.
    Block(Box<Part>),
    /// Only the visible text received before the user interrupted an open block.
    Aborted(Box<Part>),
    /// A reply with no visible output is followed up with this text (ADR 0039).
    FollowUp(&'static str),
    /// A request failed before any response content and is sent again after this wait (ADR
    /// 0040).
    Retry(Retrying),
    /// A request refused for a picture went again without it and got this reply.
    PicturesRemoved(super::image::Removal),
    /// One event of the stream as the Provider sent it, for print mode's partial messages.
    Streamed(Box<Streamed>),
}

/// An event of a reply's stream: its JSON as the Provider sent it, and how long after the request
/// was sent it arrived.
#[derive(Clone, Debug, PartialEq)]
pub struct Streamed {
    pub event: serde_json::Value,
    pub after: Duration,
    /// The Model and usage so far if this event starts a tool call. A client
    /// stopping at the call cannot wait for the final usage.
    pub tool_start: Option<Box<(String, Usage)>>,
}

/// A complete text or thinking block, with the message it belongs to: the message's ID and Model
/// as `message_start` named them, the request ID the response's `request-id` header gave, if
/// any, the usage reported so far, and `message_start`'s usage object as the Provider sent it,
/// which the comparator copies into its records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub message_id: String,
    pub model: String,
    pub request_id: Option<String>,
    pub usage: Usage,
    pub started_usage: Option<String>,
    pub block: Block,
}

/// A complete content block of a reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Text(String),
    /// The Model's thinking, its signature, and how long the block took to stream.
    Thinking {
        thinking: String,
        signature: String,
        duration: Duration,
    },
    /// A tool use, its input as streamed.
    ToolUse(ToolUse),
}

/// Why a prompt got no reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnError {
    /// The request was sent but did not end in a complete reply; holds the reason.
    Failed(String),
    /// The Provider answered the request with an error status, before any response content.
    Answered(Box<Answer>),
    /// The Provider answered three requests in a row as overloaded (529); holds the last answer.
    Overloaded(Box<Answer>),
    /// The request got no response: the connection could not be made, or it ended before the
    /// status line.
    Unreachable(Connection),
    /// The connection ended after the status line and headers, before the message started: no
    /// response content had arrived.
    Cut,
    /// A stream stopped before completion. Only a stream with no partial output can be retried.
    StreamStopped {
        idle: Option<Duration>,
        partial: Option<Box<Usage>>,
    },
    /// The connection ended after the response started and before the message was complete; holds
    /// the usage the Provider reported and the setting that names the Provider's gateway, which
    /// the message points the user to. The Turn is not re-sent (ADR 0009).
    Dropped {
        usage: Box<Usage>,
        gateway: &'static str,
    },
    /// The stream stopped arriving for its idle limit after the response started and before the
    /// message was complete; holds the usage the Provider reported and whether a content block
    /// had streamed, which the message says. The Turn is not re-sent (ADR 0009).
    Stalled { usage: Box<Usage>, shown: bool },
    /// The Provider's settings cannot make a valid request, so nothing was sent; holds the
    /// message that says which setting to fix.
    Invalid(String),
    /// The saved sign-in of the request's account could not be renewed, or its Models or its project
    /// not be looked up, so nothing was sent: for good when `refused`, for the service no longer
    /// takes the account, and otherwise for now. Only what decides on the account that goes on sees
    /// this ([`TurnError::told`], ADR 0101); it holds what the request ends with.
    SignIn {
        refused: bool,
        error: Box<TurnError>,
    },
    /// The user interrupted the Turn before its reply was complete.
    Interrupted,
}

impl TurnError {
    /// What the request ends with where nothing follows a sign-in that could not be used.
    pub fn told(self) -> TurnError {
        match self {
            TurnError::SignIn { error, .. } => *error,
            error => error,
        }
    }
}

/// An error status a Provider answered a request with, and what its response said about it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    /// The adapter confirmed that the account itself cannot serve this request.
    pub account_refused: bool,
    /// The error's message, or the response's body when it names none.
    pub message: String,
    /// The response's body, as received.
    pub body: String,
    /// The error's type, as the body names it.
    pub kind: Option<String>,
    /// The request's ID, as the response's headers name it.
    pub request_id: Option<String>,
    /// Retry-After, normalized to seconds for OpenCode (Go can report fractional seconds).
    pub retry_after: Option<String>,
    /// The provider's retry hint, overridden by explicit service restrictions.
    pub should_retry: Option<String>,
    /// The rate limit a rejected request reached, as the `anthropic-ratelimit-unified-*` headers
    /// name it.
    pub limit: Option<Limit>,
    /// The adapter confirmed that the request reached a limit of the account itself: waiting for
    /// its reset or another account lifts it, and sending it again does not (ADR 0101).
    pub reached: Option<super::account_limit::Reached>,
    /// The `host:port` of the server requests went to, when it is not the Provider's own.
    pub gateway: Option<String>,
    /// The name of the Provider that answered, when it is none of the conversation's: a
    /// sub-agent's on another one.
    pub provider: Option<String>,
    /// The pictures of the request the error points at, when it refused one.
    pub pictures: crate::domain::image::Pointed,
}

impl Answer {
    /// An explicit service restriction stops both retries and Combo fallback.
    pub fn is_service_restriction(&self) -> bool {
        matches!(
            self.kind.as_deref(),
            Some("FreeUsageLimitError" | "FreeTierError")
        )
    }
}

/// A rate limit a request reached: the limit's name, as the Provider claims it, and when it
/// resets, in seconds since the Unix epoch, if it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limit {
    pub claim: String,
    pub reset: Option<u64>,
}

/// How a request got no response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Connection {
    /// Nothing accepted the connection.
    Refused,
    /// The connection was closed or reset before the status line.
    Dropped,
    /// No response head arrived within the first-byte window: the window, and on the request's
    /// retry the longer window the retry had.
    NoResponse {
        waited: Duration,
        retry: Option<Duration>,
    },
    /// It could not be made for another reason, which this holds.
    Other(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(text: &str, stop_reason: Option<&str>) -> Reply {
        let now = Instant::now();
        Reply {
            model: "m".into(),
            text: text.into(),
            stop_reason: stop_reason.map(str::to_owned),
            refused: false,
            usage: Usage {
                input_tokens: 12,
                output_tokens: 5,
                ..Usage::default()
            },
            timeline: Timeline {
                sent: now,
                first_event: now,
                first_text: None,
                finished: now,
            },
            requests: 1,
            after: None,
            cut_call: false,
            content: Vec::new(),
        }
    }

    #[test]
    fn usage_sums_its_counts_and_keeps_the_later_requests_service() {
        let first = Usage {
            last_reply: None,
            limits: ModelLimits {
                context_window: Some(1000),
                max_output_tokens: Some(50),
            },
            missing_input: true,
            missing_output: false,
            input_tokens: 1,
            output_tokens: 2,
            cache_creation_input_tokens: 3,
            cache_read_input_tokens: 4,
            thinking_tokens: 5,
            web_search_requests: 6,
            web_fetch_requests: 7,
            cache_creation_1h_tokens: 8,
            cache_creation_5m_tokens: 9,
            counted_1h_tokens: 3,
            counted_5m_tokens: 0,
            service_tier: Some("priority".into()),
            inference_geo: Some("us".into()),
            speed: Some("fast".into()),
        };
        let second = Usage {
            missing_output: true,
            input_tokens: 10,
            web_search_requests: 1,
            cache_creation_5m_tokens: 1,
            counted_5m_tokens: 1,
            inference_geo: Some("eu".into()),
            ..Usage::default()
        };
        assert_eq!(
            first + second,
            Usage {
                limits: ModelLimits::default(),
                last_reply: None,
                missing_input: true,
                missing_output: true,
                input_tokens: 11,
                output_tokens: 2,
                cache_creation_input_tokens: 3,
                cache_read_input_tokens: 4,
                thinking_tokens: 5,
                web_search_requests: 7,
                web_fetch_requests: 7,
                cache_creation_1h_tokens: 8,
                cache_creation_5m_tokens: 10,
                counted_1h_tokens: 3,
                counted_5m_tokens: 1,
                service_tier: None,
                inference_geo: Some("eu".into()),
                speed: None,
            }
        );
    }

    /// Model usage counts a request's one-hour writes up to its cache-creation count and its
    /// five-minute writes up to the rest, request by request, so two requests count more than
    /// their summed counts would allow when one of them reports more writes than its
    /// cache-creation count (evidence 99829239-4ecb-4eff-95c9-c75187536876, j12 to j16).
    #[test]
    fn cache_writes_are_counted_up_to_each_requests_cache_creation_count() {
        let request = |created, one_hour, five_minutes| {
            let mut usage = Usage {
                cache_creation_input_tokens: created,
                cache_creation_1h_tokens: one_hour,
                cache_creation_5m_tokens: five_minutes,
                ..Usage::default()
            };
            usage.count_cache_writes();
            usage
        };
        let counted = |usage: &Usage| (usage.counted_1h_tokens, usage.counted_5m_tokens);
        assert_eq!(counted(&request(3, 2, 1)), (2, 1));
        assert_eq!(counted(&request(3, 5, 1)), (3, 0));
        assert_eq!(counted(&request(3, 1, 5)), (1, 2));
        assert_eq!(counted(&request(2, 4, 1)), (2, 0));
        assert_eq!(counted(&request(0, 1, 1)), (0, 0));
        let turn = request(3, 2, 1) + request(2, 4, 1);
        assert_eq!(counted(&turn), (4, 1));
        assert_eq!(
            (turn.cache_creation_1h_tokens, turn.cache_creation_5m_tokens),
            (6, 2)
        );
    }

    #[test]
    fn whitespace_follows_the_comparators_trim() {
        assert!(" \t\r\n\u{B}\u{C}\u{A0}\u{2007}\u{3000}\u{FEFF}"
            .chars()
            .all(is_whitespace));
        assert!(!is_whitespace('\u{85}'));
        assert!(!is_whitespace('\u{200B}'));
    }

    #[test]
    fn a_first_reply_without_visible_text_is_followed_up_by_its_stop_reason() {
        for stop in ["end_turn", "stop_sequence"] {
            assert_eq!(
                reply("", Some(stop)).follow_up(false),
                Some(NO_VISIBLE_OUTPUT)
            );
            assert_eq!(
                reply(" \n\t", Some(stop)).follow_up(false),
                Some(NO_VISIBLE_OUTPUT)
            );
        }
        assert_eq!(
            reply("", Some("max_tokens")).follow_up(false),
            Some(OUTPUT_LIMIT)
        );
        assert_eq!(reply("Hi.", Some("end_turn")).follow_up(false), None);
        assert_eq!(reply("", Some("refusal")).follow_up(false), None);
        assert_eq!(reply("", None).follow_up(false), None);
        let followed = reply("", Some("end_turn")).followed_by(reply("", Some("end_turn")));
        assert_eq!(followed.follow_up(false), None);
    }

    /// A sub-agent's reply at the output limit is judged by its calls before its text: whole ones
    /// run, a cut one is followed up whatever stands before it, and text alone stands. The main
    /// conversation is followed up as before.
    #[test]
    fn a_childs_reply_at_the_output_limit_is_judged_by_its_calls() {
        let read = || {
            vec![Content::ToolUse(ToolUse {
                id: "t1".into(),
                name: "Read".into(),
                input: Default::default(),
            })]
        };
        let limit = Some(OUTPUT_LIMIT);
        let cases = [
            ("", read(), false, None, limit),
            ("Now.", read(), false, None, None),
            ("Now.", read(), true, limit, None),
            ("Now.", Vec::new(), true, limit, None),
            ("", Vec::new(), true, limit, limit),
            ("", Vec::new(), false, limit, limit),
            ("Now.", Vec::new(), false, None, None),
        ];
        for (text, content, cut_call, child, main) in cases {
            let runs = !content.is_empty() && !cut_call;
            let reply = Reply {
                content,
                cut_call,
                ..reply(text, Some("max_tokens"))
            };
            assert_eq!(reply.follow_up(true), child, "{reply:?}");
            assert_eq!(reply.follow_up(false), main, "{reply:?}");
            assert_eq!(reply.whole_calls_at_limit(), runs, "{reply:?}");
            assert_eq!(reply.cut_short(), child.is_some(), "{reply:?}");
        }
    }

    /// Another Provider's stop reason of the same name ends the Turn as before: only the reply's
    /// own mark says that a safety check stopped it.
    #[test]
    fn a_reply_is_unfinished_when_refused_or_without_its_call() {
        let refused = Reply {
            refused: true,
            ..reply("Half", Some("refusal"))
        };
        assert_eq!(refused.unfinished(), Some(Unfinished::Refused));
        assert_eq!(reply("No.", Some("refusal")).unfinished(), None);
        let without_call = reply("Now the report.", Some("tool_use"));
        assert_eq!(without_call.unfinished(), Some(Unfinished::NoCall));
        for stop in [
            Some("end_turn"),
            Some("max_tokens"),
            Some("pause_turn"),
            None,
        ] {
            assert_eq!(reply("Hi.", stop).unfinished(), None);
        }
    }

    #[test]
    fn a_followed_up_reply_is_the_follow_ups_with_both_requests_usage() {
        let first = reply("", Some("max_tokens"));
        let sent = first.timeline.sent;
        let followed = first.followed_by(reply("Follow-up reply.", Some("end_turn")));
        assert_eq!(followed.text, "Follow-up reply.");
        assert_eq!(followed.stop_reason.as_deref(), Some("end_turn"));
        assert_eq!(
            (followed.usage.input_tokens, followed.usage.output_tokens),
            (24, 10)
        );
        assert_eq!(followed.usage.context().tokens(), Some(17));
        assert_eq!(followed.requests, 2);
        assert_eq!(followed.timeline.sent, sent);
        assert_eq!(
            reminder("text"),
            "<system-reminder>\ntext\n</system-reminder>"
        );
    }
}
