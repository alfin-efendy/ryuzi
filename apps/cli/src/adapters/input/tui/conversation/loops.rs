//! The shell's side of the dynamic /loop (F12 R74): the row of a wake-up, the folding of ticks
//! that changed nothing, the prompt a due job or wake-up sends, the keepalive and the
//! cancellation of a pending wake-up (fixtures/background/loop-120x40.json). Every sentence the
//! Model reads is Ryuzi's own (ADR 0025, ADR 0079).

use super::*;
use crate::adapters::output::commands;
use crate::application::tools::cron::{Fired, Missed};
use crate::domain::looping;

/// The last /loop wake-up the shell ran, under whose row a later quiet one folds.
pub(super) struct Tick {
    /// Its row's place in the transcript, and the row.
    at: usize,
    row: String,
    /// Its prompt's number, as the Session counts them.
    point: usize,
    /// The ticks folded under its row, and when the first tick of the streak ran.
    quiet: usize,
    since: String,
}

/// A due job's or wake-up's prompt, as it is sent.
pub(super) struct Scheduled {
    /// The prompt as it was scheduled.
    pub(super) prompt: String,
    /// What is sent for it.
    pub(super) message: Message,
    /// Its row's place in the transcript.
    pub(super) row: usize,
    /// Whether a wake-up, not a Cron job, runs it.
    pub(super) wake_up: bool,
    /// The missed jobs `message` tells the Model of, which then leave the durable file; none
    /// where it runs a job.
    pub(super) missed: Vec<String>,
}

impl Scheduled {
    /// What tells the Model of missed one-shot jobs, at the transcript's entry `row`: no row
    /// shows it (fixtures/background/cron-durable-120x40.json, missed).
    pub(super) fn missed(missed: Missed, row: usize) -> Scheduled {
        Scheduled {
            prompt: missed.note.clone(),
            message: Message::User(missed.note),
            row,
            wake_up: false,
            missed: missed.ids,
        }
    }
}

impl Conversation {
    /// Whether RYUZI_LOOP_PERSISTENT keeps a loop going where there is nothing to do.
    pub(in super::super) fn persistent_loops(&self) -> bool {
        tools::judged(&self.judgement).persistent_loops
    }

    /// The tasks of the user's loop.md, as the file is now.
    pub(in super::super) fn loop_tasks(&self) -> Option<looping::Tasks> {
        let places = tools::judged(&self.judgement).places.clone();
        commands::loop_tasks(places.root())
    }

    /// Draws the row of the due job or wake-up `fired` and gives what it sends. A wake-up of an
    /// unchanged tick folds the tick before it, when nothing came since, and its row counts the
    /// ticks folded. A `/loop` prompt, where the command is offered (`loops`), is expanded and
    /// echoed as a typed one is, and a sentinel stands for the autonomous check or the tasks of
    /// loop.md. The last run of a recurring job is sent with the note that the job ended, a text of
    /// its own after the prompt, which no row shows
    /// (fixtures/background/cron-durable-120x40.json, last-run).
    pub(super) fn scheduled(
        &mut self,
        fired: Fired,
        loops: bool,
        transcript: &mut Vec<Entry>,
    ) -> Scheduled {
        let when = crate::domain::cron::fire_time(fired.at, &process::local_offset_ms);
        let mut quiet = 0;
        let row = match fired.wake_up {
            None => format!("∷ Running scheduled task ({when})"),
            Some(unchanged) => {
                let folded = unchanged.then(|| self.fold(transcript)).flatten();
                let mut row = format!("∷ Ryuzi resuming /loop wakeup ({when})");
                let since = match folded {
                    Some((ticks, since)) => {
                        quiet = ticks;
                        let noun = if ticks == 1 { "tick" } else { "ticks" };
                        row.push_str(&format!(" · {ticks} no-op {noun} since {since}"));
                        since
                    }
                    None => when,
                };
                self.tick = Some(Tick {
                    at: transcript.len(),
                    row: row.clone(),
                    point: self.prompts,
                    quiet,
                    since,
                });
                row
            }
        };
        let at = transcript.len();
        transcript.push(Entry::Row(row));
        let persistent = self.persistent_loops();
        let prompt = fired.prompt;
        let mut message = match looping::invoked(&prompt).filter(|_| loops) {
            Some(args) => {
                transcript.push(Entry::Submitted {
                    line: prompt.clone(),
                    result: Vec::new(),
                });
                Message::ExpandedPrompt {
                    line: prompt.clone(),
                    metadata: commands::tags(looping::NAME, args),
                    body: looping::expansion(args, persistent, || self.loop_tasks()),
                }
            }
            None => {
                let tasks = || self.loop_tasks();
                let run = looping::tick(&prompt, persistent, tasks, self.chat.history());
                Message::User(run.unwrap_or(prompt.clone()))
            }
        };
        if quiet > 0 {
            let noun = if quiet == 1 { "wakeup" } else { "wakeups" };
            let note = format!(
                "[{quiet} earlier /loop {noun} had nothing to act on; the loop is healthy.]\n"
            );
            message = match message {
                Message::ExpandedPrompt {
                    line,
                    metadata,
                    body,
                } => Message::ExpandedPrompt {
                    line,
                    metadata: format!("{note}{metadata}"),
                    body,
                },
                Message::User(body) => Message::ExpandedPrompt {
                    line: prompt.clone(),
                    metadata: note,
                    body,
                },
                other => other,
            };
        }
        if let Some(note) = fired.ended {
            message = match message {
                Message::ExpandedPrompt {
                    line,
                    metadata,
                    body,
                } => Message::ExpandedPrompt {
                    line,
                    metadata,
                    body: format!("{body}\n\n{note}"),
                },
                Message::User(sent) => Message::ExpandedPrompt {
                    line: prompt.clone(),
                    metadata: format!("{sent}\n"),
                    body: note,
                },
                other => other,
            };
        }
        Scheduled {
            prompt,
            message,
            row: at,
            wake_up: fired.wake_up.is_some(),
            missed: Vec::new(),
        }
    }

    /// The row of the last tick, if it is the entry `from`, is now the entry `to`, and its prompt
    /// is the next one: a compaction came before it.
    pub(super) fn move_tick(&mut self, from: usize, to: usize) {
        if let Some(tick) = self.tick.as_mut().filter(|tick| tick.at == from) {
            tick.at = to;
            tick.point = self.prompts;
        }
    }

    /// Folds the last tick's entries away when nothing but that tick came since its row: the
    /// ticks now folded and when the first of them ran.
    fn fold(&mut self, transcript: &mut [Entry]) -> Option<(usize, String)> {
        let tick = self.tick.take()?;
        let alone = self
            .points
            .last()
            .is_some_and(|point| point.index == tick.point)
            && transcript.get(tick.at) == Some(&Entry::Row(tick.row))
            // The tick's own echo of its /loop prompt stands right under its row.
            && !transcript[tick.at + 1..].iter().skip(1).any(|entry| {
                matches!(
                    entry,
                    Entry::Submitted { .. } | Entry::SlashPrompt { .. } | Entry::Summarized(_)
                )
            });
        if !alone {
            return None;
        }
        for entry in &mut transcript[tick.at..] {
            let shown = std::mem::replace(entry, Entry::Row(String::new()));
            *entry = Entry::Folded(Box::new(shown));
        }
        Some((tick.quiet + 1, tick.since))
    }

    /// Gives a tick of a dynamic /loop that ended on its own the keepalive's fallback wake-up,
    /// when the tick scheduled nothing and RYUZI_LOOP_KEEPALIVE asks for it or the tick's request
    /// `failed` (the source's `useScheduledTasks`: the switch or `isApiErrorMessage`); `prompt` is
    /// the one its wake-up ran.
    pub(super) fn keep_loop(&mut self, prompt: &str, failed: bool) {
        let Some((actions, _)) = &self.actions else {
            return;
        };
        if failed || tools::judged(&self.judgement).keep_loops {
            let mut actions = actions.lock().unwrap_or_else(|p| p.into_inner());
            actions.keep_loop(prompt, process::now_ms() as i64);
        }
    }

    /// Cancels the pending wake-up of a dynamic /loop, as Esc does: whether there was one.
    pub(in super::super) fn cancel_wake_ups(&self) -> bool {
        tools::judged(&self.judgement).cancel_wake_ups() > 0
    }
}
