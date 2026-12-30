//! The journal of a workflow run (F12 R66; ticket 47): the replay key of each agent() call, the
//! lines a run writes and what a later run reads back from them (chunk-dy1shxyf.js `Ws`, `mr`,
//! `_to` and `yKs`; fixtures/background/workflow-journal-print.json). Which options a key covers,
//! and in what form, is the script's side (`globals.js`), as it writes them with JSON.
//!
//! A key is chained: it holds the key before it in its chain, so a call whose prompt or options
//! changed, or whose chain changed before it, gets another key. Each parallel() and pipeline()
//! slot has a chain of its own that starts from the caller's, so the order calls end in changes no
//! key. A child workflow's calls extend the chain its workflow() was called in.

use std::collections::{HashMap, HashSet};

use ring::digest;
use serde_json::{json, Value};

/// The key of a call: `v2:` and the SHA-256, in hexadecimal digits, of the preceding key of its
/// chain, its prompt and its canonical options, with a NUL between them (`Ws`).
pub fn key(previous: &str, prompt: &str, options: &str) -> String {
    format!("v2:{}", sha256(&[previous, "\0", prompt, "\0", options]))
}

/// How a chain derives from the chain `parallel()` or `pipeline()` was called in.
#[derive(Debug, Clone, Copy)]
pub enum Link<'a> {
    /// What the caller's chain goes on from once the helper was called.
    Fork,
    /// What the chain of the slot with this index starts from.
    Slot(u64),
    /// What the caller's chain goes on from once every slot ended, over the last key of each.
    Join(&'a [String]),
}

/// The chain value `link` derives from `previous` for the helper `helper` (`mr`).
pub fn link(previous: &str, helper: &str, link: Link<'_>) -> String {
    let mut parts = vec![previous, "\0", helper, "\0"];
    let slot;
    match link {
        Link::Fork => parts.push("fork"),
        Link::Slot(index) => {
            slot = format!("slot:{index}");
            parts.push(&slot);
        }
        Link::Join(ends) => {
            parts.push("join");
            parts.extend(ends.iter().flat_map(|end| ["\0", end.as_str()]));
        }
    }
    sha256(&parts)
}

/// What a chain goes on from in the place of `key` once the agent `agent` gave a result for a key
/// that an earlier attempt of it already had, so that no later run takes what followed the
/// earlier one (`rn`).
pub fn replaced(key: &str, agent: &str) -> String {
    sha256(&[key, "\0replaced\0", agent])
}

/// The SHA-256 of `parts`, one after the other, in hexadecimal digits.
pub(crate) fn sha256(parts: &[&str]) -> String {
    let mut context = digest::Context::new(&digest::SHA256);
    for part in parts {
        context.update(part.as_bytes());
    }
    let digest = context.finish();
    digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// One line of a run's journal.
#[derive(Debug, Clone, Copy)]
pub enum Entry<'a> {
    /// The run was launched.
    Launched,
    /// An attempt of a call started its agent. A call that stalled starts another.
    Started {
        key: &'a str,
        agent: &'a str,
        label: &'a str,
        phase: Option<&'a str>,
    },
    /// The call's agent answered.
    Result {
        key: &'a str,
        agent: &'a str,
        result: &'a Value,
        /// The tools the agent used, in the order it first used them.
        tools: &'a [String],
        session: &'a str,
    },
    /// The call ended without an answer. `agent` is empty when none started for it.
    Failed { key: &'a str, agent: &'a str },
}

impl Entry<'_> {
    /// The entry as its line holds it, without the line feed.
    pub fn line(&self) -> String {
        let entry = match *self {
            Entry::Launched => json!({"type": "launched"}),
            Entry::Started {
                key,
                agent,
                label,
                phase,
            } => {
                let mut entry = json!({"type": "started", "key": key, "agentId": agent});
                if !label.is_empty() {
                    entry["label"] = label.into();
                }
                if let Some(phase) = phase.filter(|phase| !phase.is_empty()) {
                    entry["phase"] = phase.into();
                }
                entry
            }
            Entry::Result {
                key,
                agent,
                result,
                tools,
                session,
            } => {
                // Ryuzi has no remote control, whose report the comparator's member marks.
                let mut entry = json!({"type": "result", "key": key, "agentId": agent,
                    "result": result, "remoteControlDeviceReport": false});
                if !tools.is_empty() {
                    entry["toolsUsed"] = json!(tools);
                }
                entry["sessionId"] = session.into();
                entry
            }
            Entry::Failed { key, agent } => {
                json!({"type": "failed", "key": key, "agentId": agent})
            }
        };
        entry.to_string()
    }
}

/// What a journal gives a later run of its workflow: the saved results, and which calls ran
/// (`yKs`, and the use `agent()` makes of it).
#[derive(Debug, Default)]
pub struct Replay {
    results: HashMap<String, Value>,
    /// The agent of each saved result.
    agents: HashMap<String, String>,
    /// The keys whose result is not the key's first outcome: another result, a failure or a
    /// new start came before it.
    replaced: HashSet<String>,
    started: HashSet<String>,
    failed: HashSet<String>,
    /// The calls that started again after their result was saved.
    demoted: HashSet<String>,
    /// A call ran anew for another reason than that the earlier run never finished it: no saved
    /// result is given any more.
    ended: bool,
}

impl Replay {
    /// Reads a journal's lines. A line that is no entry is skipped, as a line torn by a process
    /// that ended while it wrote.
    pub fn read(journal: &str) -> Replay {
        let mut replay = Replay::default();
        for line in journal.lines() {
            let Ok(mut entry) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let Some(key) = entry["key"].as_str().map(str::to_owned) else {
                continue;
            };
            match entry["type"].as_str() {
                Some("started") => {
                    if replay.results.remove(&key).is_some() {
                        replay.demoted.insert(key.clone());
                    }
                    replay.started.insert(key);
                }
                Some("result") => {
                    if replay.knows(&key) {
                        replay.replaced.insert(key.clone());
                    }
                    replay.demoted.remove(&key);
                    let agent = entry["agentId"].as_str().unwrap_or_default();
                    replay.agents.insert(key.clone(), agent.to_owned());
                    replay.results.insert(key, entry["result"].take());
                }
                Some("failed") => {
                    replay.results.remove(&key);
                    replay.failed.insert(key);
                }
                _ => {}
            }
        }
        replay
    }

    /// How many calls have a saved result.
    pub fn saved(&self) -> usize {
        self.results.len()
    }

    /// The agent that gave the saved result of `key`, or nothing without one.
    pub fn agent(&self, key: &str) -> &str {
        self.agents.get(key).map_or("", String::as_str)
    }

    /// Whether the saved result of `key` came after another outcome of it.
    pub fn replaced(&self, key: &str) -> bool {
        self.replaced.contains(key)
    }

    /// Whether the journal holds an outcome of `key`: a result, a failure or a result that a new
    /// start took back.
    pub fn knows(&self, key: &str) -> bool {
        self.results.contains_key(key) || self.demoted.contains(key) || self.failed(key)
    }

    /// Whether the call with `key` was journaled as failed.
    pub fn failed(&self, key: &str) -> bool {
        self.failed.contains(key)
    }

    /// Whether the reuse of saved results has ended.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// The saved result of the call with `key`, or `None` when the call runs anew. A call that
    /// only started runs anew alone; any other call without a result ends the reuse.
    pub fn hit(&mut self, key: &str) -> Option<&Value> {
        if !self.ended {
            if let Some(result) = self.results.get(key) {
                return Some(result);
            }
        }
        let unfinished =
            self.started.contains(key) && !self.failed.contains(key) && !self.demoted.contains(key);
        self.ended |= !unfinished;
        None
    }
}

#[cfg(test)]
mod tests;
