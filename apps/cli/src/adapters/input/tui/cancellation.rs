//! The focused dialog's cancellation window (fixtures/terminal/dialog-cancellation-120x40.json).
//! The shell exit and a running Turn have their own interrupt handlers.

use super::{Key, EXIT_WINDOW};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dismiss {
    Cancel,
    Close,
    Back,
    Switch,
    /// A sub-agent's question, which one Ctrl+C answers.
    Question,
    Exit,
}

pub(super) enum Action {
    Interrupt,
    Exit,
    No,
}

impl Action {
    pub fn from_binding(action: &str) -> Option<Self> {
        match action {
            "app:interrupt" => Some(Self::Interrupt),
            "app:exit" => Some(Self::Exit),
            "confirm:no" => Some(Self::No),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(super) struct Cancellation {
    interrupt: Window,
    exit: Window,
}

/// Expiry hides the hint, but a key already read before the deadline can
/// still be queued for dispatch. The window is judged by read instants only.
#[derive(Default)]
struct Window {
    until: Option<Instant>,
    pending: bool,
}

impl Window {
    fn deadline(&self) -> Option<Instant> {
        self.until.filter(|_| self.pending)
    }

    fn expire(&mut self, now: Instant) -> bool {
        if self.deadline().is_some_and(|until| now >= until) {
            self.pending = false;
            return true;
        }
        false
    }
}

impl Cancellation {
    /// The panel handles Esc itself. A confirmed close can instead dismiss the
    /// whole panel even where Esc only backs out of a nested control.
    pub fn resolve(&mut self, dialog: Dismiss, action: Action, read: Instant) -> Option<Key> {
        let window = match action {
            Action::No => {
                *self = Self::default();
                return Some(Key::Esc);
            }
            Action::Interrupt if dialog == Dismiss::Question => {
                *self = Self::default();
                return Some(Key::CtrlC);
            }
            Action::Interrupt => &mut self.interrupt,
            Action::Exit => &mut self.exit,
        };
        // A read at the deadline is late, whenever the expiry runs.
        if window.until.is_some_and(|until| read < until) {
            *self = Self::default();
            return Some(if dialog == Dismiss::Close {
                Key::CtrlC
            } else {
                Key::Esc
            });
        }
        window.until = Some(read + EXIT_WINDOW);
        window.pending = true;
        None
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.interrupt
            .deadline()
            .into_iter()
            .chain(self.exit.deadline())
            .min()
    }

    pub fn expire(&mut self, now: Instant) -> bool {
        let interrupt = self.interrupt.expire(now);
        self.exit.expire(now) || interrupt
    }

    pub fn hint(&self, dialog: Dismiss) -> Option<&'static str> {
        self.deadline()?;
        Some(
            match (dialog, self.exit.deadline() > self.interrupt.deadline()) {
                (Dismiss::Close, false) => "  Press Ctrl-C again to close",
                (Dismiss::Close, true) => "  Press Ctrl-D again to close",
                (Dismiss::Exit, false) => "  Press Ctrl-C again to exit",
                (Dismiss::Exit, true) => "  Press Ctrl-D again to exit",
                (Dismiss::Back, _) => "  Press Ctrl-C again to go back",
                (_, false) => "  Press Ctrl-C again to cancel",
                (_, true) => "  Press Ctrl-D again to cancel",
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    // chunk-9s2a9ah9.js gFo (800 ms), read times only: a second press read 799 ms after the
    // first confirms, one read at 800 ms arms the window again.
    #[test]
    fn the_window_ends_at_its_read_time_boundary() {
        let start = Instant::now();
        for (gap, confirmed) in [(799, true), (800, false)] {
            let mut cancellation = Cancellation::default();
            assert_eq!(
                cancellation.resolve(Dismiss::Exit, Action::Interrupt, start),
                None
            );
            let second = start + Duration::from_millis(gap);
            let resolved = cancellation.resolve(Dismiss::Exit, Action::Interrupt, second);
            assert_eq!(resolved.is_some(), confirmed, "{gap} ms");
        }
    }
}
