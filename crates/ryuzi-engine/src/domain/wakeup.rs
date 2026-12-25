//! The timing of a dynamic /loop's wake-up (F12 R74): the wait a ScheduleWakeup call gets and
//! when its prompt runs. The bounds and the times follow fixtures/background/wakeup-print.json and
//! chunk-3cxhyny5.js `P`; what a process does with the wake-up of a Session it takes over,
//! loop-lifetime-120x40.json.

use super::action::Content;
use super::session::Message;

const SHORTEST: i64 = 60;
const LONGEST: i64 = 3600;
/// How long before a prompt cache ends a wake-up it can still serve runs, in milliseconds.
const CACHE_LEAD: i64 = 15_000;
/// How long the Provider keeps a prompt cache, in milliseconds.
const CACHES: [i64; 2] = [300_000, 3_600_000];

/// A dynamic loop: the wake-ups of one prompt, each asked for within an hour after the time of the
/// one before it (chunk-3cxhyny5.js `E`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chain {
    /// When its first wake-up was asked for, in milliseconds since the Unix epoch.
    pub began: i64,
    /// The time of its last wake-up.
    last: i64,
    /// Whether a wake-up was refused because the loop is past its longest age.
    ended: bool,
}

impl Chain {
    /// The loop that `began` then, with a wake-up set for `last`.
    pub fn new(began: i64, last: i64) -> Chain {
        Chain {
            began,
            last,
            ended: false,
        }
    }

    /// When the loop that a wake-up asked for at `now` belongs to began, where `known` is the
    /// loop of its prompt so far: another one begins once that is over. A loop as old as a
    /// recurring job may get gets no wake-up more: it is given as it ended, and its prompt begins
    /// another loop when more than a minute has passed since then.
    pub fn at(known: Option<Chain>, now: i64) -> Result<i64, Chain> {
        let Some(chain) = known.filter(|chain| now <= chain.last + LONGEST * 1000) else {
            return Ok(now);
        };
        if now - chain.began < super::cron::MAX_AGE_MS {
            return Ok(chain.began);
        }
        Err(match chain.ended {
            true => chain,
            false => Chain {
                last: now - (LONGEST - SHORTEST) * 1000,
                ended: true,
                ..chain
            },
        })
    }
}

/// The pending wake-up of a dynamic loop as a background Session keeps it, for the process that
/// takes the Session over (loop-lifetime-120x40.json, job-pending).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    /// The ScheduleWakeup call that set it.
    pub call: String,
    /// When it is due, and when its loop began, in milliseconds since the Unix epoch.
    pub at: i64,
    pub began: i64,
}

/// What becomes of a wake-up in the process that takes its Session over.
#[derive(Debug, PartialEq, Eq)]
pub enum TakenOver {
    /// It is pending again and runs this prompt.
    Ahead(String),
    /// Its time passed while no process had the Session: it does not run, and the Model is told.
    Past,
}

impl Pending {
    /// What becomes of the wake-up at `now` in the Session of the conversation `history`: nothing
    /// unless the last ScheduleWakeup call that was answered set it, nor once the Model was told
    /// that its time passed (chunk-66kjg17e.js `pt`).
    pub fn taken_over(&self, history: &[Message], now: i64) -> Option<TakenOver> {
        let answered = |id: &str| {
            history.iter().any(|message| match message {
                Message::UserBlocks(blocks) => blocks.iter().any(
                    |block| matches!(block, Content::ToolResult(result) if result.tool_use_id == id),
                ),
                _ => false,
            })
        };
        let calls = history.iter().rev().flat_map(|message| match message {
            Message::AssistantBlocks(blocks) => blocks.as_slice(),
            _ => &[],
        });
        let mut calls = calls.filter_map(|block| match block {
            Content::ToolUse(call) => Some(call),
            _ => None,
        });
        let call = calls
            .find(|call| call.name == "ScheduleWakeup" && answered(&call.id))
            .filter(|call| call.id == self.call)?;
        let prompt = call.input.get("prompt")?.as_str()?;
        if self.at > now {
            return Some(TakenOver::Ahead(prompt.to_owned()));
        }
        let named = format!("<task-id>{}</task-id>", self.call);
        let told = history.iter().any(|message| {
            matches!(message, Message::ExpandedPrompt { metadata, .. } if metadata.contains(&named))
        });
        (!told).then_some(TakenOver::Past)
    }
}

/// The wait in whole seconds that `requested` seconds get, within the bounds, and whether the
/// bounds changed it.
pub fn delay(requested: f64) -> (i64, bool) {
    if requested.is_nan() {
        return (SHORTEST, true);
    }
    let rounded = requested.round();
    let kept = rounded.clamp(SHORTEST as f64, LONGEST as f64);
    (kept as i64, !requested.is_finite() || kept != rounded)
}

/// When a wake-up of `seconds` set at `now` runs, both times in milliseconds since the Unix epoch.
pub fn due(now: i64, seconds: i64) -> i64 {
    let wait = seconds * 1000;
    let mut at = (now + wait + 59_999).div_euclid(60_000) * 60_000;
    for cache in CACHES {
        if wait > cache {
            continue;
        }
        while at - now > cache - CACHE_LEAD && at - 60_000 >= now + SHORTEST * 1000 {
            at -= 60_000;
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    /// wakeup-print.json, calls: the rounded value is kept within 60 and 3600, both ends of
    /// which stand as asked, and only a value the bounds moved is told as clamped (59.6 rounds
    /// to 60 and is not).
    #[test]
    fn a_wait_is_rounded_and_kept_within_its_bounds() {
        for (requested, expected) in [
            (120.0, (120, false)),
            (60.0, (60, false)),
            (3600.0, (3600, false)),
            (5.0, (60, true)),
            (-30.0, (60, true)),
            (59.4, (60, true)),
            (59.6, (60, false)),
            (7200.0, (3600, true)),
            (3600.4, (3600, false)),
            (f64::NAN, (60, true)),
            (f64::INFINITY, (3600, true)),
            (f64::NEG_INFINITY, (60, true)),
        ] {
            assert_eq!(delay(requested), expected, "{requested}");
        }
    }

    /// chunk-3cxhyny5.js `E`: the wake-ups of a prompt are one loop as long as each is asked for
    /// within an hour of the last one's time; at 30 days it gets none, and a minute later the
    /// prompt begins another one.
    #[test]
    fn a_loop_ends_at_thirty_days_and_begins_anew_a_minute_later() {
        const HOUR: i64 = 3_600_000;
        const LONGEST_AGE: i64 = 30 * 24 * HOUR;
        assert_eq!(Chain::at(None, 7), Ok(7));
        let known = |last| Some(Chain::new(7, last));
        assert_eq!(Chain::at(known(1_000), 1_000 + HOUR), Ok(7));
        assert_eq!(Chain::at(known(1_000), 1_001 + HOUR), Ok(1_001 + HOUR));
        let end = 7 + LONGEST_AGE;
        assert_eq!(Chain::at(known(end), end - 1), Ok(7));
        let ended = Chain::at(known(end), end).unwrap_err();
        assert_eq!(ended.began, 7);
        assert_eq!(Chain::at(Some(ended), end + 60_000), Err(ended));
        assert_eq!(Chain::at(Some(ended), end + 60_001), Ok(end + 60_001));
    }

    /// loop-lifetime-120x40.json, job-pending and job-due, and chunk-66kjg17e.js `pt`: a wake-up
    /// ahead is pending again, one whose time passed is told once, and one that is not of the last
    /// answered call is left alone.
    #[test]
    fn only_the_wake_up_of_the_last_answered_call_is_taken_over() {
        use crate::domain::action::{ToolResult, ToolUse};
        let set = |id: &str, prompt: &str| {
            let input = serde_json::json!({"delaySeconds": 60, "reason": "r", "prompt": prompt});
            Message::AssistantBlocks(vec![Content::ToolUse(ToolUse {
                id: id.into(),
                name: "ScheduleWakeup".into(),
                input: input.as_object().unwrap().clone(),
            })])
        };
        let answer = |id: &str| {
            let result = ToolResult::ran(id, "Next wakeup", None);
            Message::UserBlocks(vec![Content::ToolResult(result)])
        };
        let pending = Pending {
            call: "b".into(),
            at: 1_000,
            began: 7,
        };
        let mut history = vec![set("a", "one"), answer("a"), set("b", "two"), answer("b")];
        let ahead = Some(TakenOver::Ahead("two".into()));
        assert_eq!(pending.taken_over(&history, 999), ahead);
        assert_eq!(pending.taken_over(&history, 1_000), Some(TakenOver::Past));
        // A call that a killed process left without an answer set nothing.
        history.push(set("c", "three"));
        assert_eq!(pending.taken_over(&history, 999), ahead);
        assert_eq!(pending.taken_over(&history[..2], 999), None);
        let told = "<task-notification><task-id>b</task-id></task-notification>";
        history.push(Message::ExpandedPrompt {
            line: "Go on.".into(),
            metadata: told.into(),
            body: "Go on.".into(),
        });
        assert_eq!(pending.taken_over(&history, 1_000), None);
        history.push(answer("c"));
        assert_eq!(pending.taken_over(&history, 999), None);
    }

    /// A wake-up runs at a whole minute (wakeup-print.json, calls, asked 29 seconds into a
    /// minute: 120 s runs 151 s later, 60 s 91 s later), a minute earlier where the wait would
    /// outlast the Provider's prompt cache (3600 s runs 3571 s later), and never under a minute
    /// from now (chunk-3cxhyny5.js `P`).
    #[test]
    fn a_wake_up_runs_at_a_whole_minute_within_the_prompt_cache() {
        let now = 600_000 + 29_000;
        for (seconds, after) in [
            (60, 91),
            (120, 151),
            (240, 271),
            (300, 271),
            (301, 331),
            (600, 631),
            (3600, 3571),
        ] {
            assert_eq!(due(now, seconds), now + after * 1000, "{seconds}");
        }
        // A wait that would end under a minute from now is not pulled below it.
        assert_eq!(due(601_000, 240), 601_000 + 239_000);
        assert_eq!(due(600_000, 60), 660_000);
        assert_eq!(due(600_001, 60), 720_000);
    }
}
