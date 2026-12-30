//! The prompt with which the screen-reader mode asks a question of two answers: `y.` and `n.` stand
//! for the decorated dialog's options, and the typed answer counts on Enter (chunk-yvcsrpsf.js
//! `U4i`; fixtures/terminal/screen-reader-yes-no-120x40.json).

use std::time::{Duration, Instant};

use super::keys::{Input, Key};
use super::option_clicks::Options;
use super::{reader, wrap};

/// How long after its first frame a dialog refuses keys (chunk-yvcsrpsf.js `E_`), and how long the
/// question that trusts a directory does (`Vu`).
pub(super) const WINDOW: Duration = Duration::from_millis(150);
pub(super) const TRUST_WINDOW: Duration = Duration::from_millis(250);

/// How long keys are refused after the Enter that ended a spoiled line (`Vu`).
const AFTER_SPOILED: Duration = Duration::from_millis(250);

const ANSWER: &str = "Enter y/n: ";
const UNCLEAR: &str = "Answer y or n.";

/// An open dialog that is asked this way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Question {
    /// Which of its two options says yes.
    pub yes: usize,
    /// How long after its first frame it refuses keys.
    pub window: Duration,
    /// Its title is read after `Permission Required: `.
    pub permission: bool,
}

/// When a key was read, and whether more characters of the same write follow it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Press {
    pub read: Instant,
    /// How much later than that it can have been typed.
    pub late: Duration,
    pub more: bool,
}

/// Whether the answer line reads `input`: a character, a key that edits or ends the line, Esc, or a
/// paste.
pub(super) fn takes(input: &Input) -> bool {
    matches!(
        input,
        Input::Paste(_)
            | Input::Key(Key::Char(_) | Key::Backspace | Key::Delete | Key::Enter | Key::Esc)
    )
}

/// The answer line of a question.
#[derive(Debug, Default)]
pub(super) struct Prompt {
    typed: String,
    /// The last Enter answered nothing, which the line above the answer says.
    unclear: bool,
    /// A paste or a refused key came in: what is typed shows nothing until Enter ends the line,
    /// which then answers nothing.
    spoiled: bool,
    drawn: Option<Instant>,
    window: Duration,
    refuses_until: Option<Instant>,
}

impl Prompt {
    /// The prompt of a dialog whose first frame was written at `drawn` and that refuses keys for
    /// `window` from then on.
    pub fn drawn(drawn: Instant, window: Duration) -> Prompt {
        Prompt {
            drawn: Some(drawn),
            window,
            refuses_until: Some(drawn + window),
            ..Prompt::default()
        }
    }

    /// Whether no frame has shown the question yet.
    pub fn undrawn(&self) -> bool {
        self.drawn.is_none()
    }

    /// Whether the question was not on the screen yet at `read`: nothing read then answers it.
    pub fn unseen_at(&self, read: Instant) -> bool {
        self.drawn.is_some_and(|drawn| read < drawn)
    }

    /// Whether something read at `read`, or up to `late` after, came too soon, which makes the
    /// question wait anew.
    fn refuses(&mut self, read: Instant, late: Duration) -> bool {
        let refused = self.refuses_until.is_some_and(|until| read < until);
        if refused {
            self.refuses_until = self.refuses_until.max(Some(read + late + self.window));
        }
        refused
    }

    fn spoil(&mut self) {
        self.unclear = false;
        self.spoiled = true;
    }

    /// Takes `key`; the answer once it is given: yes or no.
    pub fn key(&mut self, key: Key, press: Press) -> Option<bool> {
        match key {
            Key::Esc if self.refuses(press.read, press.late) => self.spoil(),
            Key::Esc => return Some(false),
            Key::Enter => {
                let refused = self.refuses(press.read, press.late);
                let typed = std::mem::take(&mut self.typed);
                if std::mem::take(&mut self.spoiled) || refused {
                    let rested = Some(press.read + press.late + AFTER_SPOILED);
                    self.refuses_until = self.refuses_until.max(rested);
                } else {
                    match typed.trim().to_lowercase().as_str() {
                        "y" | "yes" => return Some(true),
                        "n" | "no" => return Some(false),
                        _ => {}
                    }
                }
                self.unclear = true;
            }
            Key::Backspace | Key::Delete => {
                self.typed.pop();
            }
            Key::Char(c) => {
                let refused = self.refuses(press.read, press.late);
                if self.spoiled {
                    return None;
                }
                // Characters of one write on an empty line are a paste without its marks.
                if refused || press.more && self.typed.is_empty() {
                    self.spoil();
                } else {
                    self.unclear = false;
                    self.typed.push(c);
                }
            }
            _ => {}
        }
        None
    }

    /// Takes a paste read at `read`: it answers nothing, clears what was typed and then spoils the
    /// line.
    pub fn paste(&mut self, read: Instant, late: Duration) {
        if self.refuses(read, late) || !self.typed.is_empty() {
            self.typed.clear();
            self.spoil();
        }
    }

    /// The answers, any message and the answer line, and the caret's column on that last line.
    pub fn lines(&self, yes: &str, no: &str) -> (Vec<String>, usize) {
        let mut lines = vec![format!("y. {yes}"), format!("n. {no}")];
        lines.extend(self.unclear.then(|| UNCLEAR.to_owned()));
        let answer = format!("{ANSWER}{}", self.typed);
        lines.push(answer.trim_end().to_owned());
        (lines, wrap::cells(&answer))
    }
}

/// The flat lines of a dialog that asks `question`, and the caret's line and column among them: the
/// `rows` above its options without rules and blank rows, a bullet with its dot; the prompt; and
/// `footer`, the rows below its options as drawn, whole.
pub(super) fn lines(
    question: Question,
    rows: &[String],
    options: &Options,
    footer: &[String],
    prompt: &Prompt,
) -> (Vec<String>, (usize, usize)) {
    let start = options.row_of(0).unwrap_or(rows.len());
    let mut lines: Vec<String> = rows[..start]
        .iter()
        .filter_map(|row| reader::bare(row))
        .map(str::to_owned)
        .collect();
    if let Some(title) = lines.first_mut().filter(|_| question.permission) {
        title.insert_str(0, reader::PERMISSION);
    }
    let answer = |option| {
        options
            .row_of(option)
            .map_or_else(String::new, |row| reader::choice(&rows[row]))
    };
    let (asked, column) = prompt.lines(&answer(question.yes), &answer(1 - question.yes));
    lines.extend(asked);
    let caret = (lines.len() - 1, column);
    lines.extend(
        footer
            .iter()
            .filter_map(|row| reader::bare(row))
            .map(str::to_owned),
    );
    (lines, caret)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATER: Duration = Duration::from_secs(1);

    /// A prompt long past its window.
    fn asked() -> (Prompt, Instant) {
        let now = Instant::now();
        (Prompt::drawn(now, WINDOW), now + LATER)
    }

    fn press(read: Instant) -> Press {
        Press {
            read,
            late: Duration::ZERO,
            more: false,
        }
    }

    /// The lines below the two answers.
    fn below(prompt: &Prompt) -> Vec<String> {
        prompt.lines("Yes", "No").0.split_off(2)
    }

    /// screen-reader-yes-no-120x40.json, switch-y, switch-no, switch-y-keys, switch-empty and
    /// switch-x: y, yes, n and no answer in any case, with spaces around them, on Enter alone;
    /// any other answer asks again.
    #[test]
    fn only_yes_and_no_in_any_case_answer() {
        for (typed, answer) in [
            ("y", Some(true)),
            ("Y", Some(true)),
            ("yes", Some(true)),
            ("YES", Some(true)),
            (" YeS", Some(true)),
            ("n", Some(false)),
            ("N", Some(false)),
            ("no", Some(false)),
            ("nO ", Some(false)),
            ("", None),
            (" ", None),
            ("x", None),
            ("1", None),
            ("ye", None),
            ("yn", None),
            ("yes!", None),
            ("nope", None),
        ] {
            let (mut prompt, at) = asked();
            for c in typed.chars() {
                assert_eq!(prompt.key(Key::Char(c), press(at)), None, "{typed:?}");
            }
            let shown = format!("{ANSWER}{typed}");
            assert_eq!(below(&prompt), [shown.trim_end()], "{typed:?}");
            assert_eq!(prompt.lines("Yes", "No").1, 11 + typed.len(), "{typed:?}");
            assert_eq!(prompt.key(Key::Enter, press(at)), answer, "{typed:?}");
            if answer.is_none() {
                assert_eq!(below(&prompt), [UNCLEAR, "Enter y/n:"], "{typed:?}");
                // The message stays until a character is typed, and the line asks again.
                prompt.key(Key::Enter, press(at));
                prompt.key(Key::Backspace, press(at));
                assert_eq!(below(&prompt), [UNCLEAR, "Enter y/n:"], "{typed:?}");
                prompt.key(Key::Char('n'), press(at));
                assert_eq!(below(&prompt), ["Enter y/n: n"], "{typed:?}");
                assert_eq!(prompt.key(Key::Enter, press(at)), Some(false));
            }
        }
    }

    /// The same recording, switch-y-keys and switch-empty: Backspace takes a character back, and
    /// Esc declines with something typed too.
    #[test]
    fn backspace_takes_a_character_back_and_esc_declines() {
        for key in [Key::Backspace, Key::Delete] {
            let (mut prompt, at) = asked();
            for key in [Key::Char('n'), Key::Char('o'), key, key, Key::Char('y')] {
                assert_eq!(prompt.key(key, press(at)), None);
            }
            assert_eq!(below(&prompt), ["Enter y/n: y"]);
            assert_eq!(prompt.key(Key::Enter, press(at)), Some(true));
        }
        let (mut prompt, at) = asked();
        prompt.key(Key::Char('y'), press(at));
        assert_eq!(prompt.key(Key::Esc, press(at)), Some(false));
    }

    /// The same recording, switch-paste, switch-paste-empty and review-paste: a paste clears what
    /// was typed and answers nothing, nor does what follows it on the line.
    #[test]
    fn a_paste_clears_the_typed_answer_and_answers_nothing() {
        let (mut prompt, at) = asked();
        prompt.key(Key::Char('y'), press(at));
        prompt.paste(at, Duration::ZERO);
        assert_eq!(below(&prompt), ["Enter y/n:"]);
        for key in [Key::Char('n'), Key::Char('o')] {
            prompt.key(key, press(at));
        }
        assert_eq!(below(&prompt), ["Enter y/n:"]);
        assert_eq!(prompt.key(Key::Enter, press(at)), None);
        assert_eq!(below(&prompt), [UNCLEAR, "Enter y/n:"]);
        let at = at + LATER;
        prompt.key(Key::Char('y'), press(at));
        assert_eq!(prompt.key(Key::Enter, press(at)), Some(true));

        // On an empty line it leaves nothing behind.
        let (mut prompt, at) = asked();
        prompt.paste(at, Duration::ZERO);
        assert_eq!(below(&prompt), ["Enter y/n:"]);
        prompt.key(Key::Char('n'), press(at));
        assert_eq!(prompt.key(Key::Enter, press(at)), Some(false));
        // Esc declines after a paste.
        let (mut prompt, at) = asked();
        prompt.key(Key::Char('y'), press(at));
        prompt.paste(at, Duration::ZERO);
        assert_eq!(prompt.key(Key::Esc, press(at)), Some(false));
    }

    /// The same recording, switch-x: characters that arrive in one write on an empty line are
    /// refused as a paste is. After a typed character they join it (the source; not recorded).
    #[test]
    fn a_word_written_at_once_is_no_answer() {
        let write = |prompt: &mut Prompt, text: &str, read| {
            let count = text.chars().count();
            for (index, c) in text.chars().enumerate() {
                let more = index + 1 < count;
                prompt.key(
                    Key::Char(c),
                    Press {
                        more,
                        ..press(read)
                    },
                );
            }
        };
        let (mut prompt, at) = asked();
        prompt.key(Key::Enter, press(at));
        write(&mut prompt, "YES", at);
        assert_eq!(below(&prompt), ["Enter y/n:"]);
        assert_eq!(prompt.key(Key::Enter, press(at)), None);
        assert_eq!(below(&prompt), [UNCLEAR, "Enter y/n:"]);

        let (mut prompt, at) = asked();
        write(&mut prompt, "y", at);
        write(&mut prompt, "es", at);
        assert_eq!(below(&prompt), ["Enter y/n: yes"]);
        assert_eq!(prompt.key(Key::Enter, press(at)), Some(true));
    }

    /// The same recording, switch-window, trust-window and trust-window-esc: keys that come before
    /// the window ended are refused, and each of them starts it again; the Enter that ends their
    /// line refuses the keys right after it.
    #[test]
    fn a_question_refuses_the_keys_that_come_too_soon() {
        for window in [WINDOW, TRUST_WINDOW] {
            let drawn = Instant::now();
            let before = |ms: u64| press(drawn + window - Duration::from_millis(ms));
            let mut prompt = Prompt::drawn(drawn, window);
            assert_eq!(prompt.key(Key::Char('y'), before(1)), None);
            assert_eq!(below(&prompt), ["Enter y/n:"]);
            // The refused key started the window again.
            let again = press(drawn + window + Duration::from_millis(100));
            assert_eq!(prompt.key(Key::Enter, again), None);
            assert_eq!(below(&prompt), [UNCLEAR, "Enter y/n:"]);
            let soon = press(again.read + AFTER_SPOILED - Duration::from_millis(1));
            prompt.key(Key::Char('y'), soon);
            assert_eq!(below(&prompt), ["Enter y/n:"]);
            prompt.key(Key::Enter, soon);
            let late = press(soon.read + AFTER_SPOILED);
            prompt.key(Key::Char('y'), late);
            assert_eq!(prompt.key(Key::Enter, late), Some(true));

            // The end of the window is no part of it.
            let mut prompt = Prompt::drawn(drawn, window);
            prompt.key(Key::Char('y'), before(0));
            assert_eq!(prompt.key(Key::Enter, before(0)), Some(true));

            // A refused Esc leaves the question, whose line then takes nothing until Enter; a
            // later one declines.
            let mut prompt = Prompt::drawn(drawn, window);
            assert_eq!(prompt.key(Key::Esc, before(60)), None);
            let at = press(drawn + LATER);
            prompt.key(Key::Char('n'), at);
            assert_eq!(below(&prompt), ["Enter y/n:"]);
            assert_eq!(prompt.key(Key::Enter, at), None);
            assert_eq!(prompt.key(Key::Esc, press(at.read + LATER)), Some(false));

            // A paste that comes too soon spoils an empty line too.
            let mut prompt = Prompt::drawn(drawn, window);
            prompt.paste(before(1).read, Duration::ZERO);
            prompt.key(Key::Char('y'), at);
            assert_eq!(prompt.key(Key::Enter, at), None);
        }
    }

    #[test]
    fn a_question_is_unseen_before_its_first_frame() {
        let drawn = Instant::now();
        let prompt = Prompt::drawn(drawn, WINDOW);
        assert!(prompt.unseen_at(drawn - Duration::from_millis(1)));
        assert!(!prompt.unseen_at(drawn));
        assert!(!Prompt::default().unseen_at(drawn));
    }
}
