//! What the shell shows of a limit that moved the Session to another saved account, and of the
//! pause while all of them are used up (ADR 0101).

use super::*;
use crate::adapters::output::opencode::OpenCodeGo;
use crate::application::chat::accounts::Pause;
use crate::domain::account_limit;

impl Conversation {
    /// Takes up the accounts a limit moved the Session to, and adds the line of each move to
    /// `transcript`: whether there was one.
    pub(super) fn follow_account_moves(&mut self, transcript: &mut Vec<Entry>) -> bool {
        let moves = self.chat.follow_moves();
        let moved = !moves.is_empty();
        for (provider, line) in moves {
            transcript.push(Entry::Notice(line));
            self.list_models_of(&provider);
        }
        moved
    }

    /// Takes the Models that the account in use lists, for a Provider that lists them for each.
    fn list_models_of(&mut self, provider: &str) {
        if provider == "openai" || provider == OpenCodeGo::ID {
            let key = self.chat.credential(provider).ok().flatten();
            let account = key.as_ref().and_then(|(key, _)| codex_account(key));
            self.switch_catalog(provider, account);
        }
    }

    /// The Session started on `accounts`, those the process before this one was on: whether the
    /// conversation that `reopened` read goes on on one of them, and so to nobody new.
    pub(in super::super) fn goes_on_with(
        &mut self,
        accounts: &[(String, String)],
        reopened: &Reopened,
    ) -> bool {
        for (provider, _) in accounts {
            self.list_models_of(provider);
        }
        !self.changes_provider(reopened) && self.chat.goes_on_with(accounts)
    }

    /// The row that says that all accounts of a Provider are used up, or that it could not be
    /// reached, and until when, where a running Turn shows its state, and what of it goes on the
    /// row under that one on a screen of `width` columns. A running Turn or command shows its own
    /// wait alone. Without one it is that of the agents in the background. A sign-in's own row
    /// stands before it.
    pub fn pause_rows(&self, width: usize) -> Option<(String, Option<String>)> {
        if self.signing_in() {
            return None;
        }
        let own = self.own_interrupt();
        let pause = self.chat.accounts().pause(own)?;
        // The flat lines leave out what changes each minute, as they do the spinner's time.
        let (used, goes_on) = pause_words(&pause, own.is_some(), !self.flat);
        let row = format!("{used} {goes_on}");
        Some(match row.chars().count() <= width || self.flat {
            true => (row, None),
            false => (used, Some(format!("  {goes_on}"))),
        })
    }

    /// Whether what the person waits for waits itself, because all accounts of its Provider are used
    /// up: the running Turn, or a summary of the conversation.
    pub fn paused(&self) -> bool {
        let own = self.own_interrupt();
        own.is_some() && self.chat.accounts().pause(own).is_some()
    }

    /// What stops the running command, as `/compact`, or else the running Turn.
    fn own_interrupt(&self) -> Option<&Interrupt> {
        let running = self.running.as_ref().map(|running| &running.interrupt);
        (self.operation.as_ref().map(|op| &op.interrupt)).or(running)
    }

    /// What a request beside the running Turn goes out on, as a background agent's does.
    #[cfg(test)]
    pub(in super::super) fn beside_the_turn(&self) -> crate::application::chat::Outgoing {
        self.chat.fork_request().unwrap()
    }
}

/// That all accounts are used up, or that the one due first could not be reached, and when it goes
/// on or tries again: with how long that is when `counted`, and with the key that stops it for what
/// the person waits for (`own`).
fn pause_words(pause: &Pause, own: bool, counted: bool) -> (String, String) {
    let Pause {
        provider, at, left, ..
    } = pause;
    let used = match pause.alone {
        _ if pause.unreached => format!("{provider} could not be reached."),
        true => format!("The {provider} account is used up."),
        false => format!("All {provider} accounts are used up."),
    };
    let left = match counted {
        true => format!(" (in {})", account_limit::wait(*left)),
        false => String::new(),
    };
    let goes_on = match (own, pause.unreached) {
        (true, false) => format!("Going on {at}{left} · Esc to stop"),
        (true, true) => format!("Trying again {at}{left} · Esc to stop"),
        (false, false) => format!("Background agents go on {at}{left}"),
        (false, true) => format!("Background agents try again {at}{left}"),
    };
    (used, goes_on)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The state of a pause, as the longest usual one reads, fits 60 columns in two rows.
    #[test]
    fn the_words_of_a_pause_fit_a_narrow_screen() {
        let mut pause = Pause {
            provider: "Anthropic".into(),
            at: "at 13:30".into(),
            left: 7800,
            alone: false,
            unreached: false,
        };
        let (used, goes_on) = pause_words(&pause, true, true);
        assert_eq!(used, "All Anthropic accounts are used up.");
        assert_eq!(goes_on, "Going on at 13:30 (in 2 h 10 min) · Esc to stop");
        pause.provider = "OpenCode Go".into();
        pause.at = "30 Dec 02:00".into();
        pause.left = 6 * 86400;
        for (own, unreached) in [(true, false), (false, false), (true, true), (false, true)] {
            pause.unreached = unreached;
            let (used, goes_on) = pause_words(&pause, own, true);
            assert!(used.chars().count() <= 60 && goes_on.chars().count() <= 58);
        }
        let (used, goes_on) = pause_words(&pause, false, false);
        assert_eq!(used, "OpenCode Go could not be reached.");
        assert_eq!(goes_on, "Background agents try again 30 Dec 02:00");
        pause.unreached = false;
        pause.alone = true;
        let (used, goes_on) = pause_words(&pause, false, false);
        assert_eq!(used, "The OpenCode Go account is used up.");
        assert_eq!(goes_on, "Background agents go on 30 Dec 02:00");
    }
}
