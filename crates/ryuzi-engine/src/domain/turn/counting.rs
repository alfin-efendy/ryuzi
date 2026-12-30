//! The tokens of a reply counted while it comes, before the Provider reports them, and how long
//! the Model thinks (fixtures/terminal/spinner-token-count-120x40.json).
//!
//! Text counts as a quarter token for each UTF-16 unit, so counts are kept in quarters.

use std::time::{Duration, Instant};

use super::{Block, Event, Reply};
use crate::domain::action::Content;

/// The quarters of a token.
const QUARTERS: u64 = 4;
/// How often a shown count moves on towards the count it stands for.
const STEP: Duration = Duration::from_millis(50);
/// The gap past which a shown count no longer runs, but jumps.
const JUMP: u64 = 2_000;
/// How long a Client says how long the thinking took.
pub const THOUGHT_NOTE: Duration = Duration::from_millis(2_000);
/// How long a Client says at least that the Model thinks.
const THINKING_NOTE: Duration = Duration::from_millis(2_000);

/// The output of a Turn's replies as counted so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counting {
    /// The replies of the Turn before this one.
    earlier: u64,
    /// This reply so far.
    reply: u64,
    /// The reply's count as the block that comes started, what the block's thinking deltas
    /// estimate, whether one did, and the length of the signature that streamed.
    block: u64,
    estimate: u64,
    estimated: bool,
    signature: u64,
}

impl Counting {
    /// The conversation's next request goes out: what its replies came to so far stays.
    pub fn request(&mut self) {
        *self = Self {
            earlier: self.earlier + self.reply,
            ..Self::default()
        };
    }

    /// Counts what the stream reported. A thinking delta counts for the tokens it estimates, or
    /// else for its text's; a complete thinking block for the tokens its signature's length
    /// stands for, as far as its deltas estimated fewer.
    pub fn take(&mut self, event: &Event) {
        match event {
            Event::BlockStart => {
                self.block = self.reply;
                self.estimate = 0;
                self.estimated = false;
                self.signature = 0;
            }
            Event::Signature(signature) => self.signature = units(signature),
            Event::Thinking {
                text,
                estimated_tokens,
            } => {
                let tokens = match estimated_tokens {
                    Some(tokens) => tokens.max(0.0).round() as u64,
                    None => units(text).div_ceil(QUARTERS),
                };
                if tokens > 0 {
                    self.estimated = true;
                    self.estimate += tokens;
                    self.raise();
                }
            }
            Event::Block(part) if matches!(part.block, Block::Thinking { .. }) => {
                // Base64 holds three bytes in four characters.
                let bytes = (std::mem::take(&mut self.signature) * 3 + 2) / 4;
                if self.estimated {
                    self.estimate = self.estimate.max(bytes.div_ceil(QUARTERS));
                    self.raise();
                } else {
                    self.reply += bytes;
                }
            }
            _ => {}
        }
    }

    /// Counts text of the reply, or of a tool use's input.
    pub fn wrote(&mut self, text: &str) {
        self.reply += units(text);
    }

    /// The Provider reported the reply's output, which is what it counts for from now on, more
    /// or less than so far.
    pub fn reported(&mut self, output: u64) {
        if output > 0 {
            self.reply = output * QUARTERS;
        }
    }

    pub fn quarters(&self) -> u64 {
        self.earlier + self.reply
    }

    fn raise(&mut self) {
        self.reply = self.reply.max(self.block + self.estimate * QUARTERS);
    }
}

fn units(text: &str) -> u64 {
    text.encode_utf16().count() as u64
}

/// Whole tokens of a count in quarters, rounded.
pub fn tokens(quarters: u64) -> u64 {
    (quarters + QUARTERS / 2) / QUARTERS
}

/// A count as a Client shows it: it runs after the count it stands for, up or down, instead of
/// jumping there, unless that is far away.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    from: u64,
    since: Option<Instant>,
    to: u64,
}

impl Shown {
    /// The count changed at `now`.
    pub fn aim(&mut self, to: u64, now: Instant) {
        if to == self.to {
            return;
        }
        let (from, steps) = self.run(now);
        // A count that still runs keeps its steps' times.
        self.since = match self.since {
            Some(since) if from != self.to => Some(since + STEP * steps),
            _ => Some(now),
        };
        self.from = from;
        self.to = to;
    }

    /// What it shows at `now`, in quarters.
    pub fn at(&self, now: Instant) -> u64 {
        self.run(now).0
    }

    /// What it shows at `now`, and the steps it took there.
    fn run(&self, now: Instant) -> (u64, u32) {
        let run = (self.since).map_or(Duration::ZERO, |since| now.saturating_duration_since(since));
        let (mut at, mut steps) = (self.from, 0);
        while at != self.to && STEP * (steps + 1) <= run {
            let gap = at.abs_diff(self.to);
            let step = match gap {
                0..70 => 3,
                70..200 => (gap * 15).div_ceil(100).max(8),
                200..=JUMP => 50,
                _ => gap,
            };
            let step = step.min(gap);
            at = if at < self.to { at + step } else { at - step };
            steps += 1;
        }
        // It jumps at once, not a step later.
        if at.abs_diff(self.to) > JUMP {
            at = self.to;
        }
        (at, steps)
    }
}

/// Whether the Model thinks: from a thinking block's start until other content comes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Thinking {
    since: Option<Instant>,
    /// When the last thinking began, and how long it took.
    last: Option<(Instant, Duration)>,
}

/// What a Client says of the Model's thinking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// It thinks, for this long so far.
    Thinks(Duration),
    /// It thought, for this long.
    Thought(Duration),
}

impl Thinking {
    /// A thinking block started, or went on, at `now`.
    pub fn begin(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }

    /// Other content came at `now`, or the reply ended. Whether that ended a thinking.
    pub fn end(&mut self, now: Instant) -> bool {
        let Some(since) = self.since.take() else {
            return false;
        };
        self.last = Some((since, now.saturating_duration_since(since)));
        true
    }

    pub fn going_on(&self) -> bool {
        self.since.is_some()
    }

    /// What a Client says at `now`: that the Model thinks, for [`THINKING_NOTE`] at least, then
    /// how long it did for [`THOUGHT_NOTE`].
    pub fn note(&self, now: Instant) -> Option<Note> {
        if let Some(since) = self.since {
            return Some(Note::Thinks(now.saturating_duration_since(since)));
        }
        let (began, took) = self.last?;
        let ago = now.saturating_duration_since(began);
        let held = took.max(THINKING_NOTE);
        match ago {
            _ if ago < held => Some(Note::Thinks(ago)),
            _ if ago < held + THOUGHT_NOTE => Some(Note::Thought(took)),
            _ => None,
        }
    }
}

/// What a Client shows of an agent's reply while it comes: the tokens of its conversation, and
/// whether it thinks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Following {
    /// The tokens of the reply's prompt.
    prompt: u64,
    reply: Counting,
    /// Whether a reply asked for a call so far.
    pub called: bool,
    /// Whether the reply that comes has started.
    answering: bool,
    thinking: Thinking,
    shown: Shown,
}

impl Following {
    /// The stream of the agent's own reply reported `event` at `now`.
    pub fn take(&mut self, event: &Event, now: Instant) {
        match event {
            Event::Retry(_) => return,
            Event::Streamed(streamed) => match streamed.event["type"].as_str() {
                Some("message_start") => {
                    self.start();
                    let usage = &streamed.event["message"]["usage"];
                    let parts = [
                        "input_tokens",
                        "cache_creation_input_tokens",
                        "cache_read_input_tokens",
                    ];
                    self.prompted(parts.iter().filter_map(|part| usage[part].as_u64()).sum());
                }
                Some("message_delta") => {
                    let output = streamed.event["usage"]["output_tokens"].as_u64();
                    self.reply.reported(output.unwrap_or_default());
                }
                _ => return,
            },
            other => {
                if let Event::Block(part) = other {
                    self.called |= matches!(part.block, Block::ToolUse(_));
                }
                self.start();
                self.reply.take(other);
            }
        }
        self.aim(now);
    }

    /// A block started at `now`, of the Model's thinking or of other content.
    pub fn block(&mut self, thinking: bool, now: Instant) {
        if thinking {
            self.thinking.begin(now);
        } else {
            self.thinking.end(now);
        }
    }

    /// The reply wrote `text`, or a part of a call's input.
    pub fn wrote(&mut self, text: &str, now: Instant) {
        self.start();
        self.reply.wrote(text);
        self.aim(now);
    }

    /// The reply is complete.
    pub fn replied(&mut self, reply: &Reply, now: Instant) {
        self.start();
        let usage = &reply.usage;
        self.prompted(
            usage.input_tokens + usage.cache_creation_input_tokens + usage.cache_read_input_tokens,
        );
        self.reply.reported(usage.reported_output());
        let call = |block: &Content| matches!(block, Content::ToolUse(_));
        self.called |= reply.content.iter().any(call);
        self.answering = false;
        self.thinking.end(now);
        self.aim(now);
    }

    fn prompted(&mut self, tokens: u64) {
        if tokens > 0 {
            self.prompt = tokens;
        }
    }

    /// The first thing the reply reports: until its own usage comes, its prompt counts for what
    /// the conversation came to so far.
    fn start(&mut self) {
        if !std::mem::replace(&mut self.answering, true) {
            self.prompt = self.tokens();
            self.reply = Counting::default();
        }
    }

    fn aim(&mut self, now: Instant) {
        self.shown.aim(self.tokens() * QUARTERS, now);
    }

    /// Whole tokens alone: the footer row shows no fraction rounded up.
    pub fn tokens(&self) -> u64 {
        self.prompt + self.reply.quarters() / QUARTERS
    }

    /// The tokens as they show at `now`, on their way to [`Following::tokens`].
    pub fn running(&self, now: Instant) -> u64 {
        tokens(self.shown.at(now))
    }

    pub fn answering(&self) -> bool {
        self.answering
    }

    /// What a later run of the agent goes on from: the tokens so far, until a reply of its own.
    pub fn at_rest(&self) -> Following {
        let tokens = self.tokens();
        let shown = tokens * QUARTERS;
        Following {
            prompt: tokens,
            called: self.called,
            shown: Shown {
                from: shown,
                since: None,
                to: shown,
            },
            ..Following::default()
        }
    }

    pub fn note(&self, now: Instant) -> Option<Note> {
        self.thinking.note(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::turn::{Part, Streamed, Timeline, Usage};

    fn thinking(text: &str, estimated_tokens: Option<f64>) -> Event {
        Event::Thinking {
            text: text.into(),
            estimated_tokens,
        }
    }

    /// A thinking block's signature, and its stop.
    fn signed(chars: usize) -> [Event; 2] {
        let signature = Event::Signature("c".repeat(chars));
        let stop = Event::Block(Box::new(Part {
            message_id: String::new(),
            model: String::new(),
            request_id: None,
            usage: Usage::default(),
            started_usage: None,
            block: Block::Thinking {
                thinking: String::new(),
                signature: "c".repeat(chars),
                duration: Duration::ZERO,
            },
        }));
        [signature, stop]
    }

    fn counted(counting: &Counting) -> u64 {
        tokens(counting.quarters())
    }

    /// spinner-token-count-120x40.json, other-thinking: thinking text without an estimate counts
    /// for a quarter of its length, rounded up for each delta; a signature counts for what its
    /// deltas did not estimate, and alone for its own length, once its block is complete.
    #[test]
    fn a_thinking_block_counts_its_text_its_estimates_or_its_signature() {
        let mut counting = Counting::default();
        counting.take(&Event::BlockStart);
        counting.take(&thinking("I look at the note first, ok.", None));
        assert_eq!(counted(&counting), 8);
        counting.take(&thinking("Then I answer.", None));
        assert_eq!(counted(&counting), 12);
        let [signature, stop] = signed(400);
        counting.take(&signature);
        assert_eq!(counted(&counting), 12);
        counting.take(&stop);
        assert_eq!(counted(&counting), 75);
        counting.take(&Event::BlockStart);
        counting.take(&thinking("", None));
        signed(1_600).iter().for_each(|event| counting.take(event));
        assert_eq!(counted(&counting), 375);
        counting.take(&Event::BlockStart);
        counting.take(&thinking("", Some(20.0)));
        assert_eq!(counted(&counting), 395);
        signed(800).iter().for_each(|event| counting.take(event));
        assert_eq!(counted(&counting), 525);
        counting.take(&Event::BlockStart);
        counting.take(&thinking("", Some(900.0)));
        assert_eq!(counted(&counting), 1_425);
    }

    /// two-requests and reported-less: the reported output takes the place of the reply's count,
    /// more or less, and the Turn's next reply counts on from there.
    #[test]
    fn a_reported_output_replaces_the_count_and_the_next_reply_adds_to_it() {
        let mut counting = Counting::default();
        counting.take(&Event::BlockStart);
        (0..4).for_each(|_| counting.take(&thinking("", Some(100.0))));
        counting.take(&Event::BlockStart);
        counting.wrote(&"a".repeat(112));
        assert_eq!(counted(&counting), 428);
        counting.reported(0);
        assert_eq!(counted(&counting), 428);
        counting.reported(150);
        assert_eq!(counted(&counting), 150);
        counting.request();
        counting.take(&Event::BlockStart);
        counting.take(&thinking("", Some(200.0)));
        assert_eq!(counted(&counting), 350);
    }

    /// two-requests: the number runs by 50 characters every 50 ms, then by a share of the rest
    /// and last by three; past 2,000 characters it jumps. It runs down the same way.
    #[test]
    fn a_shown_count_runs_after_the_count() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut shown = Shown::default();
        shown.aim(520, start);
        assert_eq!(shown.at(at(0)), 0);
        assert_eq!(shown.at(at(50)), 50);
        assert_eq!(shown.at(at(300)), 300);
        // A gap of 170: 26 of it.
        assert_eq!((shown.at(at(350)), shown.at(at(400))), (350, 376));
        assert_eq!(shown.at(at(3_000)), 520);
        assert_eq!(shown.at(at(9_000)), 520);
        shown.aim(120, at(9_000));
        assert_eq!(shown.at(at(9_100)), 420);
        // A new aim keeps the steps' times.
        shown.aim(1_000, at(9_120));
        assert_eq!(shown.at(at(9_149)), 420);
        assert_eq!(shown.at(at(9_150)), 470);
        shown.aim(9_000, at(9_160));
        assert_eq!(shown.at(at(9_160)), 9_000);
    }

    fn streamed(event: serde_json::Value) -> Event {
        Event::Streamed(Box::new(Streamed {
            event,
            after: Duration::ZERO,
            tool_start: None,
        }))
    }

    fn reply(input_tokens: u64, output_tokens: u64, now: Instant) -> Reply {
        Reply {
            text: String::new(),
            model: String::new(),
            stop_reason: None,
            refused: false,
            usage: Usage {
                input_tokens,
                output_tokens,
                ..Usage::default()
            },
            timeline: Timeline {
                sent: now,
                first_event: now,
                first_text: None,
                finished: now,
            },
            content: Vec::new(),
            requests: 1,
            after: None,
            cut_call: false,
        }
    }

    /// agent-less: an agent's count is its reply's prompt and what came of the reply; the reply's
    /// own usage takes both places, and until the next reply's comes, all of the conversation so
    /// far counts as its prompt.
    #[test]
    fn an_agents_count_follows_its_replies() {
        let now = Instant::now();
        let start = |input| {
            let usage = serde_json::json!({"input_tokens": input, "output_tokens": 1});
            let message = serde_json::json!({"usage": usage});
            streamed(serde_json::json!({"type": "message_start", "message": message}))
        };
        let mut agent = Following::default();
        assert!(!agent.answering());
        agent.take(&start(100), now);
        assert!(agent.answering());
        assert_eq!(agent.tokens(), 100);
        agent.take(&Event::BlockStart, now);
        (0..4).for_each(|_| agent.take(&thinking("", Some(100.0)), now));
        agent.wrote(&"a".repeat(108), now);
        assert_eq!(agent.tokens(), 527);
        let usage = serde_json::json!({"output_tokens": 150});
        let end = serde_json::json!({"type": "message_delta", "usage": usage});
        agent.take(&streamed(end), now);
        assert_eq!(agent.tokens(), 250);
        agent.replied(&reply(100, 150, now), now);
        assert!(!agent.answering());
        assert_eq!(agent.tokens(), 250);

        // A Provider that reports nothing before the reply's end.
        agent.wrote("abcdefghijk", now);
        assert_eq!(agent.tokens(), 252);
        agent.replied(&reply(300, 20, now), now);
        assert_eq!(agent.tokens(), 320);
    }
}
