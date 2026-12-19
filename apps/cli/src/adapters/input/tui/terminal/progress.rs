//! The OSC 9;4 progress sequences, written as fixtures/terminal/title-and-progress-120x40.json
//! records them: only to a terminal that shows them, which the comparator tells by its
//! variables; a clear at launch, the indeterminate state while a Turn runs, written again every
//! 5 s in ghostty, a clear when the Turn ends, and two clears at exit, which
//! `terminalProgressBarEnabled` set to false does not turn off.

use std::env;
use std::io::{self, IsTerminal};
use std::time::{Duration, Instant};

use super::write;

const CLEAR: &str = "\x1b]9;4;0;\x07";
const INDETERMINATE: &str = "\x1b]9;4;3;\x07";
/// How often ghostty is given the running state again.
const REPEAT: Duration = Duration::from_secs(5);

/// A terminal that shows the progress sequences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Ghostty,
    Other,
}

/// Which terminal of those that show the sequences the variables name: none in Windows
/// Terminal (`WT_SESSION` not empty), ghostty from 1.2.0, iTerm2 from 3.6.6, or ConEmu.
fn shown_by(var: impl Fn(&str) -> Option<String>) -> Option<Shown> {
    let set = |name: &str| var(name).is_some_and(|value| !value.is_empty());
    if set("WT_SESSION") {
        return None;
    }
    if ["ConEmuANSI", "ConEmuPID", "ConEmuTask"]
        .into_iter()
        .any(set)
    {
        return Some(Shown::Other);
    }
    let version = var("TERM_PROGRAM_VERSION").unwrap_or_default();
    match var("TERM_PROGRAM").as_deref() {
        Some("ghostty") if at_least(&version, &[1, 2, 0]) => Some(Shown::Ghostty),
        Some("iTerm.app") if at_least(&version, &[3, 6, 6]) => Some(Shown::Other),
        _ => None,
    }
}

/// Whether the dotted `version` is `least` or later; a part's leading digits are its number.
fn at_least(version: &str, least: &[u64]) -> bool {
    let parts: Vec<u64> = version
        .split('.')
        .map(|part| {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().unwrap_or(0)
        })
        .collect();
    let part = |index: usize| parts.get(index).copied().unwrap_or(0);
    (0..least.len().max(parts.len()))
        .map(|index| part(index).cmp(&least.get(index).copied().unwrap_or(0)))
        .find(|order| order.is_ne())
        .is_none_or(|order| order.is_gt())
}

fn shown() -> Option<Shown> {
    if !io::stdout().is_terminal() {
        return None;
    }
    shown_by(|name| env::var(name).ok())
}

/// The clears written at exit to a terminal that shows the sequences.
pub fn at_exit() -> &'static str {
    if shown().is_some() {
        "\x1b]9;4;0;\x07\x1b]9;4;0;\x07"
    } else {
        ""
    }
}

/// The progress state the shell writes while it runs.
pub struct Progress {
    shown: Option<Shown>,
    /// When the running state was last written, while a Turn runs.
    written: Option<Instant>,
}

impl Progress {
    /// Writes the launch's clear when the terminal shows the sequences and `enabled`
    /// (`terminalProgressBarEnabled`, true unless set to false).
    pub fn start(enabled: bool) -> io::Result<Progress> {
        let shown = shown().filter(|_| enabled);
        if shown.is_some() {
            write(CLEAR)?;
        }
        Ok(Progress {
            shown,
            written: None,
        })
    }

    /// Writes the running state when a Turn starts and, in ghostty, every 5 s while it runs, and
    /// the clear when it ends.
    pub fn update(&mut self, running: bool, now: Instant) -> io::Result<()> {
        let Some(shown) = self.shown else {
            return Ok(());
        };
        match (running, self.written) {
            (true, None) => {
                self.written = Some(now);
                write(INDETERMINATE)
            }
            (true, Some(at)) if shown == Shown::Ghostty && now.duration_since(at) >= REPEAT => {
                self.written = Some(at + REPEAT);
                write(INDETERMINATE)
            }
            (false, Some(_)) => {
                self.written = None;
                write(CLEAR)
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(pairs: &[(&str, &str)]) -> Option<Shown> {
        shown_by(|name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn the_terminals_the_recording_names() {
        let ghostty = [("TERM_PROGRAM", "ghostty"), ("WT_SESSION", "")];
        let with = |version| {
            let mut pairs = ghostty.to_vec();
            pairs.push(("TERM_PROGRAM_VERSION", version));
            named(&pairs)
        };
        assert_eq!(with("1.2.0"), Some(Shown::Ghostty));
        assert_eq!(with("1.10.0"), Some(Shown::Ghostty));
        assert_eq!(with("1.1.9"), None);
        let iterm = |version| {
            named(&[
                ("TERM_PROGRAM", "iTerm.app"),
                ("TERM_PROGRAM_VERSION", version),
            ])
        };
        assert_eq!(iterm("3.6.6"), Some(Shown::Other));
        assert_eq!(iterm("3.6.5"), None);
        assert_eq!(named(&[("ConEmuANSI", "ON")]), Some(Shown::Other));
        assert_eq!(named(&[("WT_SESSION", "")]), None);
        assert_eq!(
            named(&[
                ("TERM_PROGRAM", "ghostty"),
                ("TERM_PROGRAM_VERSION", "1.2.0"),
                ("WT_SESSION", "0c02f1c0")
            ]),
            None
        );
    }
}
