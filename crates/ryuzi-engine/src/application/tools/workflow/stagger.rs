//! The hold of a workflow agent on a sibling's first reply (F12 R66; ticket 52). Agents whose
//! requests share a prompt prefix can reuse the Provider's cache once one of them was answered, so
//! the first agent of a prefix goes alone and the others wait for its first reply, at most a
//! while ([`hold`]); the reply keeps the prefix warm, and nobody waits for a warm one. One table
//! ([`Warmth`]) serves every run of the Session
//! (fixtures/background/workflow-stagger-print.json; chunk-dy1shxyf.js `mi`, `Ds`, `Ns`, `Zi`).
//! The wait is in the agent's slot of its run's gate: it has a worker, and its cache is cold.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::super::bash::{utf16_len, utf16_prefix};
use crate::application::workflow::journal::sha256;
use crate::domain::retry::js_integer;

/// How long an agent waits at most when the variable sets nothing (chunk-dy1shxyf.js `qi`).
const HOLD: Duration = Duration::from_millis(5_000);

/// How long a reply keeps its prefix warm (chunk-dy1shxyf.js `Xi`).
const WARM: Duration = Duration::from_millis(270_000);

/// The most milliseconds a whole number holds exactly, as a script or a variable gives one.
const SAFE: f64 = 9_007_199_254_740_991.0;

/// What the requests of two agents share when their keys are equal: what comes before their
/// tasks, as resolved when the agent starts.
#[derive(Debug, Clone, Copy)]
pub struct Prefix<'a> {
    /// The Provider and the Model the requests go to.
    pub model: &'a str,
    pub effort: &'a str,
    pub agent_type: &'a str,
    /// The names of the tools the requests offer, in their order.
    pub tools: &'a [String],
    /// The schema the agent's answer must fit, if it has one.
    pub schema: Option<&'a Value>,
    /// The working directory.
    pub cwd: &'a Path,
    /// The part the call's task shares with its siblings' ([`shared_head`]).
    pub head: Option<&'a str>,
}

impl Prefix<'_> {
    /// The components in one text, the schema and the head by their SHA-256.
    pub fn key(&self) -> String {
        let schema = self.schema.map(|schema| sha256(&[&schema.to_string()]));
        let mut components = vec![
            self.model.to_owned(),
            self.effort.to_owned(),
            self.agent_type.to_owned(),
            self.tools.join(","),
            schema.unwrap_or_default(),
            self.cwd.to_string_lossy().into_owned(),
        ];
        components.extend(self.head.map(|head| sha256(&[head])));
        components.join("\n")
    }
}

/// The head of `prompt` a call's `sharedHeadLength` names, in UTF-16 code units as a script counts
/// them, when the task splits there: both parts say something and no character is cut in two
/// (chunk-dy1shxyf.js `Mr`). The script's globals refused a length that is no whole number.
pub fn shared_head<'a>(prompt: &'a str, length: Option<&Value>) -> Option<&'a str> {
    let length = length?.as_f64()? as usize;
    let head = utf16_prefix(prompt, length);
    let split = utf16_len(head) == length
        && !head.trim().is_empty()
        && !prompt[head.len()..].trim().is_empty();
    split.then_some(head)
}

/// What `prompt` says after the head a call's `sharedHeadLength` names, when that is more than
/// white space, also where the task does not split there: what tells the call from its siblings
/// (chunk-dy1shxyf.js, `bt`). U+FFFD stands for the half of a character it may start with.
pub fn after_head(prompt: &str, length: Option<&Value>) -> Option<String> {
    let length = length?.as_f64()? as usize;
    let rest: Vec<u16> = prompt.encode_utf16().skip(length).collect();
    let rest = String::from_utf16_lossy(&rest);
    (!rest.trim().is_empty()).then_some(rest)
}

/// The longest wait RYUZI_WORKFLOW_PREFIX_STAGGER_MS sets (the comparator's
/// CLAUDE_CODE_WORKFLOW_PREFIX_STAGGER_MS, ADR 0004): milliseconds of at least 0, read as the
/// comparator reads a whole number, so 1500ms is 1500; anything else leaves 5000 ms
/// (chunk-9684av70.js `U.int`).
pub fn hold(var: Option<&str>) -> Duration {
    match var.map(js_integer) {
        Some(ms) if ms.is_finite() && ms >= 0.0 => Duration::from_millis(ms.min(SAFE) as u64),
        _ => HOLD,
    }
}

/// Which prefixes of a Session's workflow agents are being warmed or are warm, and who waits.
pub struct Warmth {
    hold: Duration,
    now: Box<dyn Fn() -> Instant + Send + Sync>,
    prefixes: Mutex<Prefixes>,
    changed: Condvar,
}

#[derive(Default)]
struct Prefixes {
    of: HashMap<String, State>,
    /// The number of the next agent that leads a prefix.
    next: u64,
    waiting: usize,
}

#[derive(PartialEq)]
enum State {
    /// The agent of this number goes first and has no reply yet.
    Warming(u64),
    /// Warm until then; a time past what the clock counts never comes.
    Warm(Option<Instant>),
}

impl Default for Warmth {
    fn default() -> Self {
        Warmth::new(HOLD)
    }
}

impl Warmth {
    /// A table whose agents wait `hold` at most.
    pub fn new(hold: Duration) -> Self {
        Warmth::timed(hold, Instant::now)
    }

    /// [`Warmth::new`] on the clock `now`.
    pub fn timed(hold: Duration, now: impl Fn() -> Instant + Send + Sync + 'static) -> Self {
        Warmth {
            hold,
            now: Box::new(now),
            prefixes: Mutex::default(),
            changed: Condvar::new(),
        }
    }

    /// Enters `key` before an agent's first attempt. The first agent of a cold prefix goes on at
    /// once. One that comes while that agent has no reply yet waits until the reply came, that
    /// agent ended without one, the hold passed or `stopped`. No one waits for a warm prefix.
    pub fn enter(self: &Arc<Self>, key: String, stopped: &dyn Fn() -> bool) -> Entered {
        let mut prefixes = self.prefixes();
        let now = (self.now)();
        let cold = |state: &State| matches!(state, State::Warm(Some(until)) if *until <= now);
        prefixes.of.retain(|_, state| !cold(state));
        let mut leads = None;
        match prefixes.of.get(&key) {
            None => {
                let number = prefixes.next;
                prefixes.next += 1;
                prefixes.of.insert(key.clone(), State::Warming(number));
                leads = Some(number);
            }
            Some(&State::Warming(first)) => {
                let until = now.checked_add(self.hold);
                prefixes.waiting += 1;
                while prefixes.of.get(&key) == Some(&State::Warming(first)) && !stopped() {
                    let left = until.map_or(Duration::MAX, |until| {
                        until.saturating_duration_since((self.now)())
                    });
                    if left.is_zero() {
                        break;
                    }
                    let woken = self.changed.wait_timeout(prefixes, left);
                    prefixes = woken.unwrap_or_else(PoisonError::into_inner).0;
                }
                prefixes.waiting -= 1;
            }
            Some(State::Warm(_)) => {}
        }
        drop(prefixes);
        Entered {
            warmth: self.clone(),
            key,
            leads,
        }
    }

    /// Takes part in `key` without a wait, for an attempt that starts again after a stall: its
    /// reply warms the prefix (chunk-dy1shxyf.js, the retries run outside `Un`).
    pub fn follow(self: &Arc<Self>, key: String) -> Entered {
        Entered {
            warmth: self.clone(),
            key,
            leads: None,
        }
    }

    /// Wakes the waits, so that each looks again whether it was stopped.
    pub fn wake(&self) {
        // Under the lock, no wait is between its look and its sleep.
        let _prefixes = self.prefixes();
        self.changed.notify_all();
    }

    /// How many agents wait now.
    pub fn waiting(&self) -> usize {
        self.prefixes().waiting
    }

    fn prefixes(&self) -> MutexGuard<'_, Prefixes> {
        self.prefixes.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// An attempt's part in its prefix. Dropped when the attempt ended: a first agent that got no
/// reply then leaves the prefix cold and releases those who wait for it.
pub struct Entered {
    warmth: Arc<Warmth>,
    key: String,
    /// The number of this agent while it goes first.
    leads: Option<u64>,
}

impl Entered {
    /// A reply to the agent started: its prefix is warm from now on.
    pub fn replied(&self) {
        let until = (self.warmth.now)().checked_add(WARM);
        let mut prefixes = self.warmth.prefixes();
        prefixes.of.insert(self.key.clone(), State::Warm(until));
        self.warmth.changed.notify_all();
    }
}

impl Drop for Entered {
    fn drop(&mut self) {
        let Some(number) = self.leads else {
            return;
        };
        let mut prefixes = self.warmth.prefixes();
        if prefixes.of.get(&self.key) == Some(&State::Warming(number)) {
            prefixes.of.remove(&self.key);
            self.warmth.changed.notify_all();
        }
    }
}

#[cfg(test)]
mod tests;
