//! A click on a grouped tool row in the fullscreen transcript opens it in place, and a click on
//! the rows it opened closes it a moment later (f02-terminal-interaction R80;
//! tests/fixtures/terminal/result-clicks-120x40.json). The opened group draws its calls as the
//! detailed transcript does, with one blank row under them.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::shell::Shell;
use super::wrap;

/// How long after its click an opened entry closes; the close waits while the button is held,
/// and a selection made meanwhile cancels it (chunk-95501bc6.js `wm`: `Mi` and `Cp`).
pub const CLOSE_DELAY: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Result(usize),
    Jump,
}

/// On leave the comparator restores the dim foreground through the cell after
/// the label. Closing a painted group instead clears the full row.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Hover {
    pub target: Option<Target>,
    pub left: Option<usize>,
}

impl Hover {
    pub fn update(&mut self, target: Option<Target>) {
        if self.target != target {
            if let Some(Target::Result(index)) = self.target {
                self.left = Some(index);
            }
            self.target = target;
        }
    }
}

/// The transcript entries a click opened, and the closes their clicks scheduled.
#[derive(Debug, Default)]
pub struct Expanded {
    opened: Vec<usize>,
    pub(super) hover: Hover,
    pub(super) layout: super::view::LayoutCache,
    pub(super) pressed_on_selection: bool,
    /// The layout still on screen until the console has dispatched a batch of mouse reports: the
    /// opened entries, the transcript's scroll and the open panel's.
    pub(super) batch: Option<(Vec<usize>, usize, usize)>,
    /// Each closing entry and when it closes.
    closing: BTreeMap<usize, Instant>,
    /// The screen the last click was read on, whose rows keep a scrolled transcript in place.
    pub screen: (usize, usize),
    /// How many entries the transcript had when last seen.
    entries: usize,
}

impl Expanded {
    /// The opened entries, by their index in the transcript.
    pub fn opened(&self) -> &[usize] {
        &self.opened
    }

    /// A click at `now` on `entry`: a closing one closes at once, a closed one opens, and an open
    /// one closes after [`CLOSE_DELAY`].
    pub fn click(&mut self, entry: usize, now: Instant) {
        self.hover.left = None;
        if self.closing.remove(&entry).is_some() {
            self.opened.retain(|&open| open != entry);
        } else if !self.opened.contains(&entry) {
            self.opened.push(entry);
        } else {
            self.closing.insert(entry, now + CLOSE_DELAY);
        }
    }

    /// Closes the entries whose close is due at `now`, unless the button is `held`: then the
    /// close waits another [`CLOSE_DELAY`]. Whether an entry closed.
    pub fn expire(&mut self, now: Instant, held: bool) -> bool {
        let due: Vec<usize> = self
            .closing
            .iter()
            .filter(|(_, &at)| at <= now)
            .map(|(&entry, _)| entry)
            .collect();
        if held {
            for entry in due {
                self.closing.insert(entry, now + CLOSE_DELAY);
            }
            return false;
        }
        for entry in &due {
            self.closing.remove(entry);
            self.opened.retain(|open| open != entry);
        }
        !due.is_empty()
    }

    /// A selection with text was made: the scheduled closes are cancelled.
    pub fn cancel(&mut self) {
        self.closing.clear();
    }

    /// The transcript was switched to or from the detailed one: every entry is closed.
    pub fn clear(&mut self) {
        self.batch = None;
        self.hover = Hover::default();
        self.opened.clear();
        self.closing.clear();
    }

    /// Follows the transcript's length: a transcript that got shorter (cleared, rewound or
    /// resumed) has none of the entries opened before.
    pub fn follow(&mut self, entries: usize) {
        if entries < self.entries {
            self.clear();
        }
        self.entries = entries;
    }

    /// The transcript got an entry at `at`: the entries from there on are one further down.
    pub fn insert(&mut self, at: usize) {
        let moved = |entry: usize| entry + usize::from(entry >= at);
        for entry in &mut self.opened {
            *entry = moved(*entry);
        }
        if let Some((opened, ..)) = &mut self.batch {
            for entry in opened {
                *entry = moved(*entry);
            }
        }
        if let Some(Target::Result(entry)) = &mut self.hover.target {
            *entry = moved(*entry);
        }
        self.hover.left = self.hover.left.map(moved);
        let closing = std::mem::take(&mut self.closing);
        self.closing = closing
            .into_iter()
            .map(|(entry, due)| (moved(entry), due))
            .collect();
    }

    /// When the next scheduled close is due.
    pub fn deadline(&self) -> Option<Instant> {
        self.closing.values().min().copied()
    }
}

/// Internal spaces in a text node are hit cells too (chunk-jejvrp4j.js, br).
pub fn blank(row: &str, column: usize) -> bool {
    column < row.len() - row.trim_start_matches(' ').len()
        || column >= wrap::cells(row.trim_end_matches(' '))
}

impl Shell<'_> {
    /// A second click before redraw selects from the previous layout (seq and mixed).
    pub(super) fn mouse_frame(&self, width: usize, height: usize) -> super::view::Frame<'_> {
        let (_, mut frame) = self.frame(self.drawn_message, width, height);
        if let Some((opened, scroll, panel_scroll)) = &self.expanded.batch {
            frame.opened.clone_from(opened);
            frame.scroll = match frame.panel.is_some() && frame.scroll_test.is_none() {
                true => *panel_scroll,
                false => *scroll,
            };
        }
        frame
    }

    pub(super) fn click_result(&mut self, entry: usize, now: Instant, screen: (usize, usize)) {
        self.expanded.screen = screen;
        self.keeping_top(|expanded| expanded.click(entry, now));
    }

    /// Closes the opened entries whose close is due at `now`.
    pub(super) fn expire_results(&mut self, now: Instant) {
        self.expanded.follow(self.transcript.len());
        if self.expanded.deadline().is_some_and(|at| at <= now) {
            let held = self.selection.held();
            self.keeping_top(|expanded| {
                expanded.expire(now, held);
            });
        }
    }

    /// Applies `change` to the opened entries; a transcript scrolled up keeps its first visible
    /// row, as the comparator's does (fixtures/terminal/result-clicks-120x40.json, scroll), and one
    /// at its bottom keeps its last.
    fn keeping_top(&mut self, change: impl FnOnce(&mut Expanded)) {
        let (width, height) = self.expanded.screen;
        let limit = |shell: &Self| {
            let (_, frame) = shell.frame(None, width, height);
            frame
                .scroll_bounds(width, height)
                .map_or(0, |(_, limit)| limit)
        };
        if self.scroll == 0 {
            change(&mut self.expanded);
            return;
        }
        let before = limit(self);
        change(&mut self.expanded);
        let after = limit(self);
        self.scroll = (self.scroll + after).saturating_sub(before);
    }
}

#[cfg(test)]
mod tests {
    use super::{blank, Expanded, CLOSE_DELAY};
    use std::time::{Duration, Instant};

    #[test]
    fn a_click_opens_at_once_and_the_next_closes_after_the_delay() {
        let start = Instant::now();
        let mut expanded = Expanded::default();
        expanded.click(3, start);
        assert_eq!(expanded.opened(), [3]);
        assert_eq!(expanded.deadline(), None);
        let second = start + Duration::from_millis(700);
        expanded.click(3, second);
        assert_eq!(expanded.deadline(), Some(second + CLOSE_DELAY));
        // fixtures/terminal/result-clicks-120x40.json, seq: still open at 217 ms, closed at 325.
        assert!(!expanded.expire(second + Duration::from_millis(217), false));
        assert_eq!(expanded.opened(), [3]);
        assert!(expanded.expire(second + Duration::from_millis(250), false));
        assert!(expanded.opened().is_empty());
        assert_eq!(expanded.deadline(), None);
    }

    #[test]
    fn a_click_on_a_closing_entry_closes_it_at_once() {
        let start = Instant::now();
        let mut expanded = Expanded::default();
        expanded.click(1, start);
        expanded.click(1, start + Duration::from_millis(600));
        expanded.click(1, start + Duration::from_millis(650));
        assert!(expanded.opened().is_empty());
        assert_eq!(expanded.deadline(), None);
    }

    #[test]
    fn a_held_button_delays_the_close_and_a_selection_cancels_it() {
        let start = Instant::now();
        let mut expanded = Expanded::default();
        expanded.click(2, start);
        expanded.click(2, start);
        let due = start + CLOSE_DELAY;
        assert!(!expanded.expire(due, true));
        assert_eq!(expanded.opened(), [2]);
        assert_eq!(expanded.deadline(), Some(due + CLOSE_DELAY));
        expanded.cancel();
        assert_eq!(expanded.deadline(), None);
        assert!(!expanded.expire(due + CLOSE_DELAY * 4, false));
        assert_eq!(expanded.opened(), [2]);
    }

    #[test]
    fn a_shorter_transcript_closes_every_entry() {
        let mut expanded = Expanded::default();
        expanded.follow(6);
        expanded.click(5, Instant::now());
        expanded.follow(7);
        assert_eq!(expanded.opened(), [5]);
        expanded.follow(2);
        assert!(expanded.opened().is_empty());
    }

    #[test]
    fn two_entries_open_and_close_on_their_own() {
        let start = Instant::now();
        let mut expanded = Expanded::default();
        expanded.click(1, start);
        expanded.click(4, start);
        expanded.click(4, start);
        assert!(expanded.expire(start + CLOSE_DELAY, false));
        assert_eq!(expanded.opened(), [1]);
        expanded.clear();
        assert!(expanded.opened().is_empty());
    }

    #[test]
    fn a_cell_without_a_character_is_blank() {
        let row = "  ⎿ \u{a0}1";
        assert!(blank(row, 0));
        assert!(!blank(row, 2));
        assert!(!blank(row, 4));
        assert!(!blank(row, 5));
        assert!(blank(row, 6));
        assert!(!blank("● 日本", 3));
        assert!(!blank("● 日本", 4));
    }
}
