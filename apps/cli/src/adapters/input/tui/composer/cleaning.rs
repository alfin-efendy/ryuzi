//! Enter cleans the prompt of its invisible characters before anything else reads it, reports
//! the removal and holds the cleaned draft for review when the reference does
//! (chunk-7efwbsvy.js "prompt-invisible-removed"; fixtures/terminal/prompt-cleaning-120x40.json).

use super::super::prompt_cleaning::{self, Outcome};
use super::*;

impl Composer {
    /// Cleans the draft on Enter. With nothing removed the draft is left as it is and `None`
    /// lets Enter go on; otherwise the cleaned draft replaces it, the cursor at its end, and the
    /// notice is posted for 5 s. `Some` holds the draft: nothing is sent, nothing kept in the
    /// history. A draft in shell mode is held whatever it reads (`DFn`'s mode guard;
    /// fixtures/terminal/prompt-review-120x40.json, shell). Enter while a Turn runs cleans the
    /// same way before the shell queues anything (prompt-review-120x40.json, turn cases).
    pub(super) fn clean_prompt(&mut self, now: Instant) -> Option<Vec<Effect>> {
        let (cleaned, removed) = self.draft.without_invisible();
        if removed.total == 0 {
            return None;
        }
        let text = cleaned.text();
        let outcome = if text.trim().is_empty() {
            Outcome::Empty
        } else if prompt_cleaning::held_for_review(&text, &removed, !self.shell) {
            Outcome::Review
        } else {
            Outcome::Cleaned
        };
        self.draft = cleaned;
        let notice = prompt_cleaning::notice(removed.total, outcome);
        self.post_key_notice(notice, now, prompt_cleaning::NOTICE);
        (outcome != Outcome::Cleaned).then(Vec::new)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::keys::{Input, Key};
    use super::*;

    const WIDTH: usize = 116;
    const ROWS: usize = 40;

    fn fresh() -> Composer {
        Composer::new(Catalog::new(Vec::new(), Vec::new(), false), None)
    }

    fn paste(composer: &mut Composer, text: &str, at: Instant) {
        composer.handle(Input::Paste(text.into()), at, WIDTH, ROWS);
    }

    fn press(composer: &mut Composer, key: Key, at: Instant) -> Vec<Effect> {
        composer.handle(Input::Key(key), at, WIDTH, ROWS)
    }

    /// fixtures/terminal/prompt-cleaning-120x40.json, plain: the cleaned prompt goes on the same
    /// Enter, and the notice says so for 5 s.
    #[test]
    fn enter_sends_the_cleaned_prompt_with_a_notice() {
        let start = Instant::now();
        let mut composer = fresh();
        paste(&mut composer, "Mint\u{200b}Bee", start);
        assert_eq!(composer.draft().text(), "Mint\u{200b}Bee");
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("MintBee".into()),
                Effect::Submit("MintBee".into())
            ]
        );
        assert_eq!(
            composer.notice().as_deref(),
            Some("Removed 1 invisible character from your prompt")
        );
        composer.expire(start + prompt_cleaning::NOTICE - Duration::from_millis(1));
        assert!(composer.notice().is_some());
        composer.expire(start + prompt_cleaning::NOTICE);
        assert_eq!(composer.notice(), None);

        // A clean prompt posts nothing.
        let mut composer = fresh();
        paste(&mut composer, "Plain words here", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("Plain words here".into()),
                Effect::Submit("Plain words here".into())
            ]
        );
        assert_eq!(composer.notice(), None);
    }

    /// fixtures/terminal/prompt-cleaning-120x40.json, bidi and quit: a held draft is the cleaned
    /// text with the cursor at its end; the next Enter sends it as it then reads.
    #[test]
    fn enter_holds_a_draft_for_review_until_the_next_enter() {
        let start = Instant::now();
        let review = "Removed 1 invisible character \u{b7} review and press Enter to send";
        let mut composer = fresh();
        paste(&mut composer, "abc\u{202e}def", start);
        assert!(press(&mut composer, Key::Enter, start).is_empty());
        assert_eq!(composer.draft().text(), "abcdef");
        assert_eq!(composer.draft().cursor(), 6);
        assert_eq!(composer.notice().as_deref(), Some(review));
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("abcdef".into()),
                Effect::Submit("abcdef".into())
            ]
        );

        let mut composer = fresh();
        paste(&mut composer, "quit\u{200b}", start);
        assert!(press(&mut composer, Key::Enter, start).is_empty());
        assert_eq!(composer.draft().text(), "quit");
        assert_eq!(composer.notice().as_deref(), Some(review));
        for c in " later".chars() {
            press(&mut composer, Key::Char(c), start);
        }
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("quit later".into()),
                Effect::Submit("quit later".into())
            ]
        );

        // A command name is held too; the next Enter runs it as typed (slash).
        let mut composer = fresh();
        paste(&mut composer, "\u{200b}/zzq", start);
        assert!(press(&mut composer, Key::Enter, start).is_empty());
        assert_eq!(composer.draft().text(), "/zzq");
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/zzq".into()),
                Effect::Transcript(Entry::Notice("Unknown command: /zzq".into()))
            ]
        );
    }

    /// fixtures/terminal/prompt-cleaning-120x40.json, shell: in shell mode a cleaned draft is held
    /// for review whatever it reads (chunk-19h2agpx.js `DFn`, its mode guard); the first Enter
    /// runs nothing and keeps no history line, the next runs it.
    #[test]
    fn enter_holds_a_shell_draft_for_review() {
        let start = Instant::now();
        let mut composer = fresh();
        press(&mut composer, Key::Char('!'), start);
        assert!(composer.shell_mode());
        paste(&mut composer, "echo\u{200b} hi", start);
        assert!(press(&mut composer, Key::Enter, start).is_empty());
        assert_eq!(composer.draft().text(), "echo hi");
        assert!(composer.shell_mode());
        assert_eq!(
            composer.notice().as_deref(),
            Some("Removed 1 invisible character \u{b7} review and press Enter to send")
        );
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("!echo hi".into()),
                Effect::Shell("echo hi".into())
            ]
        );
        assert!(!composer.shell_mode());
    }

    /// fixtures/terminal/prompt-cleaning-120x40.json, empty: nothing is sent and the draft is
    /// left empty.
    #[test]
    fn enter_sends_nothing_when_cleaning_leaves_nothing() {
        let start = Instant::now();
        let mut composer = fresh();
        paste(&mut composer, "\u{200b}\u{200b}", start);
        assert!(press(&mut composer, Key::Enter, start).is_empty());
        assert_eq!(composer.draft().text(), "");
        assert_eq!(
            composer.notice().as_deref(),
            Some("Removed 2 invisible characters \u{b7} nothing left to send")
        );
        assert!(press(&mut composer, Key::Enter, start).is_empty());
    }
}
