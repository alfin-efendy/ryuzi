//! Left on an empty composer: the shell leaves its Session for the agent view, at once or once the
//! work has ended that the Session it hands over would lose
//! (fixtures/background/agent-view-actions-120x40.json and agent-view-leaving-120x40.json;
//! chunk-7efwbsvy.js, `onLeftArrow`).

use std::time::{Duration, Instant};

use super::composer::Effect;
use super::conversation::HandedOff;
use super::draft::Draft;
use super::shell::{queued_prompt, Shell};
use super::view::Entry;

/// How long work is waited for, unless more than it would be lost.
const WAIT: Duration = Duration::from_secs(10);
/// How long after a press another one no longer waits.
const AGAIN: Duration = Duration::from_secs(1);
/// The most time between two presses of a key held down.
const HELD: Duration = Duration::from_millis(150);

const FINISHING: &str = "Backgrounding after the current tool finishes…";
const UNSENT: &str = "you have unsent text in the input. Send it or clear it, then press ← again.";

/// A Left that waits for the Session's work to end.
pub(super) struct Departure {
    since: Instant,
    /// The last press, and the one the next is measured from.
    pressed: Instant,
    from: Instant,
    /// Whether [`WAIT`] passed with something that keeps it waiting.
    overdue: bool,
    /// Whether the work was stopped or failed, which keeps the Session here.
    pub(super) stopped: bool,
}

impl Departure {
    fn new(read: Instant) -> Departure {
        Departure {
            since: read,
            pressed: read,
            from: read,
            overdue: false,
            stopped: false,
        }
    }

    /// Takes the press read at `read`, or up to `by`; whether the person waits no longer. A key
    /// held down and two quick presses are one.
    fn again(&mut self, read: Instant, by: Instant) -> bool {
        if read.saturating_duration_since(self.pressed) < HELD {
            self.from = by;
        }
        self.pressed = by;
        read.saturating_duration_since(self.from) >= AGAIN
    }

    /// When it stops waiting.
    fn due(&self) -> Option<Instant> {
        (!self.overdue).then(|| self.since + WAIT)
    }
}

impl Shell<'_> {
    /// Leaves the Session for the agent view, as the Left key read at `read` asks. A background
    /// Session gives its Client to the view and runs on. Any other shell hands its conversation
    /// over and becomes the view: at once while the words of a reply come in, else not before its
    /// work has ended or the key is pressed again. Queued commands keep it here.
    pub(super) fn leave_for_agents(&mut self, read: Instant) {
        if self.conversation.hosted {
            return self.conversation.give_client(&mut self.transcript);
        }
        if let Some((commands, them)) = self.lost() {
            return self.say(format!(
                "Cannot open agents — {commands} would be lost. Run or clear {them} first."
            ));
        }
        let by = read + self.conversation.read_late;
        let leaves = match &mut self.conversation.departure {
            Some(departure) => departure.again(read, by),
            None => !self.works() || self.conversation.replying(),
        };
        if leaves {
            self.depart();
        } else if self.conversation.departure.is_none() {
            self.conversation.departure = Some(Departure::new(by));
            self.say(FINISHING.to_owned());
        }
    }

    /// When a Left that waits has waited long enough.
    pub(super) fn departure_due(&self) -> Option<Instant> {
        self.conversation.departure.as_ref()?.due()
    }

    /// Follows, at `now`, a Left that waits and then the handoff: how the shell ends once the
    /// service holds its Session. A handoff that failed gives the Session the prompts back that
    /// were to go along.
    pub(super) fn departed(&mut self, now: Instant) -> Option<HandedOff> {
        self.follow(now);
        let moving = self.conversation.modal();
        let handed = self.conversation.handed_off(&mut self.transcript);
        if handed.is_none() && moving && !self.conversation.modal() {
            self.drain_queue(now);
        }
        handed
    }

    /// Leaves once the work has ended that a Left waits for, or was waited for long enough. A
    /// stop, a queued command and a draft keep the Session here.
    fn follow(&mut self, now: Instant) {
        let works = self.works();
        let modal = self.conversation.modal();
        let Some(departure) = &mut self.conversation.departure else {
            return;
        };
        if departure.stopped {
            if !self.conversation.stopping() {
                self.stay("the turn was stopped.", now);
            }
            return;
        }
        if works {
            // Prompts that wait and a sub-agent's work are waited for as long as it takes.
            if departure.due().is_none_or(|due| now < due) {
                return;
            }
            departure.overdue = true;
            if !self.queue.is_empty() {
                return;
            }
            match self.conversation.running_agents() {
                0 => {}
                count => {
                    let (agents, them) = match count {
                        1 => ("1 running subagent".to_owned(), "it"),
                        _ => (format!("{count} running subagents"), "them"),
                    };
                    return self.say(format!(
                        "Still backgrounding after the current tool — waiting for {agents} so the \
                         work carries over. Press ← again to skip ahead and restart {them} from \
                         the beginning."
                    ));
                }
            }
        } else if let Some((commands, _)) = self.lost() {
            let why = format!("{commands} would be lost. Press ← again once the queue clears.");
            return self.stay(&why, now);
        }
        if !self.composer.draft().is_empty() {
            return self.stay(UNSENT, now);
        }
        if modal {
            if self.conversation.asking() {
                self.say(
                    "Still backgrounding after the current tool — a question is waiting for your \
                     answer."
                        .to_owned(),
                );
            }
            return;
        }
        self.depart();
    }

    /// Whether work runs that a Session handed over now would lose or repeat.
    fn works(&self) -> bool {
        self.conversation.works() || self.checking_skills()
    }

    /// The queued commands and prompts with pictures, which do not go with the Session: how many,
    /// and the word for them.
    pub(super) fn lost(&self) -> Option<(String, &'static str)> {
        let goes = |prompt: &Draft| prompt.sent_images().is_empty();
        let queued = (self.queue.iter())
            .filter(|effect| !matches!(effect, Effect::Submit(prompt) if goes(prompt)));
        let unrecorded = (self.conversation.unrecorded_prompt()).filter(|prompt| !goes(prompt));
        match queued.count() + unrecorded.into_iter().count() {
            0 => None,
            1 => Some(("1 queued command".to_owned(), "it")),
            count => Some((format!("{count} queued commands"), "them")),
        }
    }

    /// Hands the Session over with the prompts that wait.
    fn depart(&mut self) {
        self.conversation.departure = None;
        let prompts = self.waiting();
        self.conversation
            .leave_for_agents(&prompts, &self.session, &self.workspace);
    }

    /// The prompts that wait, first the one that waits for an automatic compaction or for its hooks.
    fn waiting(&self) -> Vec<Draft> {
        let unrecorded = self.conversation.unrecorded_prompt().cloned();
        let queued = self.queue.iter().filter_map(queued_prompt);
        unrecorded.into_iter().chain(queued).collect()
    }

    /// Those that go along with a Session that is handed over while all accounts are used up, however
    /// the person asks for it: they would wait for the reset here (ADR 0101). Otherwise only Left
    /// takes them along.
    pub(super) fn waiting_in_a_pause(&self) -> Vec<Draft> {
        match self.conversation.paused() {
            true => self.waiting(),
            false => Vec::new(),
        }
    }

    /// Gives up a Left that waits, and says `why`.
    fn stay(&mut self, why: &str, now: Instant) {
        self.conversation.departure = None;
        self.say(format!("Backgrounding cancelled — {why}"));
        self.drain_queue(now);
    }

    /// Adds the notice `notice` to the transcript, unless it is the last there.
    fn say(&mut self, notice: String) {
        let notice = Entry::Notice(notice);
        if self.transcript.last() != Some(&notice) {
            self.transcript.push(notice);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second press a second after the first leaves at once; a key held down and a double press
    /// are one press (chunk-7efwbsvy.js, `absorbAnchorMs`; agent-view-leaving-120x40.json, `again`).
    #[test]
    fn a_second_press_is_told_from_a_held_key() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        for (presses, last) in [
            (vec![2500], true),
            (vec![1000], true),
            (vec![999], false),
            (vec![300, 1000], true),
            // Held for three seconds, then pressed again after 400 ms and after one second.
            ((1..100).map(|press| press * 30).collect(), false),
            (
                (1..100).map(|press| press * 30).chain([3370]).collect(),
                false,
            ),
            (
                (1..100).map(|press| press * 30).chain([3970]).collect(),
                true,
            ),
        ] {
            let mut departure = Departure::new(start);
            let taken: Vec<bool> = (presses.iter())
                .map(|ms| departure.again(at(*ms), at(*ms)))
                .collect();
            assert_eq!(taken.last(), Some(&last), "{presses:?}");
            assert!(!taken[..taken.len() - 1].contains(&true), "{presses:?}");
        }
    }
}
