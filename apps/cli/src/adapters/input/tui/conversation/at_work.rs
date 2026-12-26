//! What is at work under the entries of a transcript, drawn the same for the running Turn and for an
//! agent in its view: the calls that run, and the spinner's rows. What the reference draws
//! differently in the two is in [`Whose`] and [`Working::awaited`], each with its recording.

use super::running::Calls;
use super::*;

/// The calls that are at work and what tells how they are drawn.
pub(super) struct AtWork<'a> {
    pub(super) calls: &'a Calls,
    pub(super) whose: Whose<'a>,
    /// Their marks stand (fixtures/terminal/reduced-motion-120x40.json).
    pub(super) still: bool,
    /// The focus view: it shows neither the text of thinking
    /// (fixtures/terminal/thinking-with-calls-120x40.json, focus-worded) nor the files a read
    /// attached (fixtures/terminal/reopened-call-kinds-120x100.json, loaded-focus).
    pub(super) focus: bool,
    /// The Model thinks: the time of the thinking that ends the group goes on.
    pub(super) thinks: bool,
}

/// Whose calls they are.
#[derive(Clone, Copy)]
pub(super) enum Whose<'a> {
    /// The running Turn's, whose shell command `cancel` holds; `hosted`, a background Session's;
    /// `moves`, one whose commands can move to the background
    /// ([`Conversation::moves_commands`]).
    Turn {
        cancel: &'a Cancel,
        hosted: bool,
        moves: bool,
    },
    /// An agent's in its view, all of whose calls without a result run, the first since the
    /// agent's last record came.
    Agent { since: Instant },
}

impl AtWork<'_> {
    /// Whether a group's row counts what the group holds in every phase, since no Model names what
    /// runs: in a view (fixtures/terminal/thinking-with-calls-120x40.json, view-worded) and in a
    /// background Session (bg-worktree-permission.json, attach row 8).
    fn counted(&self) -> bool {
        match self.whose {
            Whose::Turn { hosted, .. } => hosted,
            Whose::Agent { .. } => true,
        }
    }

    /// Whether a call behind another says that it waits: in the main conversation alone
    /// (fixtures/terminal/thinking-with-calls-120x40.json, main-worded-detail against
    /// view-worded-detail).
    fn queues(&self) -> bool {
        matches!(self.whose, Whose::Turn { .. })
    }

    /// Whether a running command can be moved to the background, which a row then offers: there
    /// alone too (main-worded against view-worded).
    fn moves(&self) -> bool {
        matches!(self.whose, Whose::Turn { moves: true, .. })
    }

    /// The call whose rows show what runs. A view names the latest command of the group
    /// (fixtures/terminal/thinking-with-calls-120x40.json, view-worded).
    fn shown(&self) -> Option<&Call> {
        if self.queues() {
            return self.calls.shown_call();
        }
        let mut running = self.calls.pending.iter().filter(|c| c.shows_running());
        let first = running.next()?;
        let grouped = |call: &&Call| first.counted().is_some() && call.counted().is_some();
        running.take_while(grouped).last().or(Some(first))
    }

    /// How long the shell command `call` has run and the lines it wrote, once that shows.
    fn time(&self, call: &Call, now: Instant) -> Option<(String, String)> {
        match self.whose {
            Whose::Turn { cancel, .. } => call.progress(now, cancel),
            Whose::Agent { since } => {
                let first = self.calls.pending.first()?;
                let foreground = bash::Foreground {
                    call: first.id.clone(),
                    started: since,
                    lines: 0,
                    requested: None,
                };
                call.ran_for(&foreground, now)
            }
        }
    }

    /// Whether the rows stand for the group ending the transcript, whose last entry is `last`:
    /// while a call of it runs or ran last (fixtures/terminal/grouped-bash-120x40.json, m4-active
    /// and g1-active), and while thinking is what it holds (thinking-with-calls-120x40.json).
    pub(super) fn folds(&self, last: Option<&Entry>) -> bool {
        let members = match last {
            Some(Entry::Group(members)) if !grouped::closed(members) => members,
            _ => return false,
        };
        match self.shown() {
            Some(call) if call.kind() == Some(grouped::Kind::Unshown) => false,
            // One that asks too (thinking-with-calls-120x40.json, main-asks).
            Some(call) if matches!(call.phase, Phase::Asking | Phase::Running | Phase::Ran) => {
                call.kind().is_some()
            }
            Some(call) => {
                call.counted().is_some()
                    && (members.iter().all(Folded::is_thought) || self.calls.begun())
            }
            None => self.calls.thinks(last),
        }
    }

    /// The rows on a screen `width` columns wide at `now`, under a transcript that ends with
    /// `last`: those of the call; or, while thinking is all its open group holds, from the block's
    /// stop until the text block after it stops, how long the Model came to it, which goes on
    /// until other content comes, and the thinking's text
    /// (fixtures/terminal/thinking-with-calls-120x40.json; spinner-token-count-120x40.json,
    /// other-thinking).
    pub(super) fn rows(&self, now: Instant, width: usize, last: Option<&Entry>) -> Option<Laid> {
        let closed = |last: &&Entry| matches!(last, Entry::Group(m) if grouped::closed(m));
        let last = last.filter(|last| !closed(last));
        // The files attached so far stand under the group's active row
        // (reopened-call-kinds-120x100.json, loaded-full).
        let folded = last.filter(|_| self.folds(last));
        let loaded = || match self.focus {
            true => Vec::new(),
            false => grouped::loaded(self.calls.open(folded)),
        };
        let mut counts = self.calls.counts(last);
        let thought = || {
            let thinking = self.calls.thinking.as_ref().filter(|_| !self.focus);
            thinking.and_then(|thinking| thinking.rows(now, width))
        };
        let Some(call) = self.shown() else {
            let thinking = (self.calls.thinking.as_ref()).filter(|_| self.calls.thinks(last))?;
            let since = now.saturating_duration_since(thinking.stopped);
            if self.thinks {
                counts.think(since);
            }
            let title = format!("{}{}…", bullet(since, self.still), counts.words(true));
            let mut rows = Laid::from(vec![title]);
            rows.append(thought().unwrap_or_default());
            rows.append(loaded().into());
            return Some(rows);
        };
        let mut writes = (self.calls.pending.iter())
            .filter(|c| c.tool == "Write")
            .peekable();
        let batch = matches!(
            (call.phase, call.tool.as_str()),
            (Phase::Asking, "Write") | (Phase::Running, "Bash")
        ) && writes.peek().is_some();
        let rows_for = |call: &Call, batch| {
            let thinking = (call.counted().is_some() && counts.thinks())
                .then(thought)
                .flatten();
            call.rows(Active {
                now,
                width,
                time: self.time(call, now),
                moves: self.moves(),
                batch,
                still: self.still,
                counted: self.counted(),
                counts,
                begun: self.calls.begun(),
                thinking,
            })
        };
        let mut rows = rows_for(call, batch);
        if batch {
            // The move shortcut belongs below the whole group.
            let hint = rows.rows.pop_if(|row| row == MOVE_HINT);
            for next in writes {
                rows.push(String::new());
                rows.append(rows_for(next, false));
            }
            rows.rows.extend(hint);
        }
        rows.append(loaded().into());
        call.push_after(&mut rows, width);
        Some(rows)
    }

    /// Each call by itself: the one that ran last as the transcript will hold it, with what came
    /// after it, then the one that runs and those that wait; in the `detailed` transcript none
    /// before its block stopped (fixtures/terminal/thinking-with-calls-120x40.json,
    /// main-worded-detail, view-worded-detail and verbose-worded).
    pub(super) fn opened(&self, now: Instant, width: usize, detailed: bool) -> Option<Laid> {
        let mut parts: Vec<Laid> = Vec::new();
        let mut waiting = false;
        for call in self.calls.call.iter().chain(&self.calls.pending) {
            if call.rests() {
                let mut entries = Vec::new();
                call.record_run(&mut entries);
                for left in &call.after {
                    leave(left.clone(), &mut entries);
                }
                parts.extend(entries.iter().map(|entry| entry.laid(width, true, false)));
                continue;
            }
            let streams = call.phase == Phase::Streaming;
            if !call.shows_running() || detailed && streams {
                continue;
            }
            // Its tool alone, until its block stopped (thinking-with-calls-120x40.json,
            // verbose-worded).
            if streams && call.counted().is_some() {
                parts.push(vec![format!("● {}", call.tool)].into());
                continue;
            }
            let time = self.time(call, now);
            let opened = call.opened_rows(now, width, time.clone(), self.still, waiting, None);
            waiting |= self.queues() && call.phase != Phase::Asking;
            parts.push(opened.unwrap_or_else(|| {
                call.rows(Active {
                    now,
                    width,
                    time,
                    moves: self.moves(),
                    batch: false,
                    still: self.still,
                    counted: self.counted(),
                    counts: self.calls.counts(None),
                    begun: true,
                    thinking: None,
                })
            }));
        }
        if let Some(call) = self.calls.coming.as_ref().filter(|_| !detailed) {
            parts.push(vec![format!("● {}", call.tool)].into());
        }
        let mut laid = Laid::default();
        for part in parts.into_iter().filter(|part| !part.is_empty()) {
            if !laid.is_empty() {
                laid.push(String::new());
            }
            laid.append(part);
        }
        if let Whose::Turn {
            cancel,
            moves: true,
            ..
        } = self.whose
        {
            if (self.calls.call.as_ref()).is_some_and(|call| call.offers_move(now, cancel)) {
                let hint = match detailed {
                    true => MOVE_CHORD_HINT,
                    false => MOVE_HINT,
                };
                laid.push(hint.to_owned());
            }
        }
        (!laid.is_empty()).then_some(laid)
    }
}

/// The running Turn, or an agent at work in its view, as the spinner's rows tell of it.
pub(super) struct Working<'a> {
    pub(super) look: &'a spinner::Look,
    pub(super) started: Instant,
    /// When its rows were last drawn again, which decides the tip.
    pub(super) redrawn: Instant,
    /// What its replies come to so far.
    pub(super) tokens: u64,
    /// What the Model's thinking is at.
    pub(super) note: Option<Note>,
    /// Its count has `↑`: a view's while a reply is awaited
    /// (fixtures/background/subagent-view-activity-120x40.json, steps enter and returned). The
    /// Turn's has `↓` throughout (fixtures/terminal/spinner-token-count-120x40.json).
    pub(super) awaited: bool,
}

impl Working<'_> {
    /// The spinner row at `now`: the frame, or a mark that stands when `still`, and the verb, then
    /// in brackets the elapsed time, the tokens once there are any, and the words on the thinking.
    /// With neither, the time shows once it is past [`TIMER`].
    pub(super) fn row(&self, now: Instant, still: bool) -> String {
        let elapsed = now.saturating_duration_since(self.started);
        let glyph = spinner_frame(elapsed, still);
        let note = thinking_note(self.note);
        let mut row = format!("{glyph} {}…", self.look.verb);
        if let Some(count) = subagent_view::row_count(self.tokens, !self.awaited) {
            row.push_str(&format!(" ({} · {count}{note})", duration(elapsed)));
        } else if !note.is_empty() || elapsed > TIMER {
            row.push_str(&format!(" ({}{note})", duration(elapsed)));
        }
        row
    }

    /// The tip row under the spinner row: `picked`, the tip picked when the last Turn ended, or
    /// the /btw tip when the look allows it and what works was older than [`spinner::TIP_AFTER`]
    /// when its rows were last drawn again.
    pub(super) fn tip(&self, picked: Option<&spinner::Tip>) -> Option<String> {
        let age = self.redrawn.saturating_duration_since(self.started);
        spinner::tip_row(self.look, picked, age)
    }
}

/// What a spinner row says of the Model's thinking: words that change as it goes on, then how
/// long it took in whole seconds (fixtures/terminal/spinner-token-count-120x40.json).
fn thinking_note(note: Option<Note>) -> String {
    let words = match note {
        None => return String::new(),
        Some(Note::Thought(took)) => {
            let seconds = (took.as_millis() + 500) / 1_000;
            return format!(" · thought for {}s", seconds.max(1));
        }
        Some(Note::Thinks(so_far)) => match so_far.as_secs() {
            0..10 => "thinking",
            10..20 => "still thinking",
            20..30 => "thinking more",
            30..45 => "thinking some more",
            _ => "deep in thought",
        },
    };
    format!(" · {words}")
}
