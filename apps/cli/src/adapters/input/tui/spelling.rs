//! Spell checking of the draft: the words of the draft that are checked, when they are asked
//! for, and those drawn as misspelled, underlined in the `spellcheck` colour
//! (chunk-7efwbsvy.js `ubt`, `$Ie`, `a1o`; fixtures/terminal/draft-spelling-120x40.json).

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use ratatui::style::{Color, Modifier, Style};
use regex::Regex;

use super::javascript;
use super::theme::custom;
use crate::adapters::output::settings::Spellcheck;
use crate::adapters::output::spell_checker::{self, Checker};

/// The pause after the last change of the draft before its new words are asked for (`t1o`).
const SETTLE: Duration = Duration::from_millis(250);
/// The shortest and longest word checked, in UTF-16 code units (`ZVo`, `e1o`).
const WORD_LEAST: usize = 2;
const WORD_MOST: usize = 64;

/// A word of the draft that is checked: its text and its first and end character indices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

fn pattern(cell: &'static OnceLock<Regex>, source: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(source).expect("a valid pattern"))
}

/// The words of `text` that are checked (`ubt`): runs of letters and marks, with inner
/// apostrophes, of 2 to 64 code units, with no capital after the first letter, in no script
/// written without spaces, outside code in backticks, and in a whitespace-separated token that
/// looks like prose: one that does not start with `-`, `.x` or a tag, and has no digit, path,
/// operator or `.x` inside its outer punctuation.
pub fn words(text: &str) -> Vec<Word> {
    static WORD: OnceLock<Regex> = OnceLock::new();
    static SCRIPTS: OnceLock<Regex> = OnceLock::new();
    static OPENING: OnceLock<Regex> = OnceLock::new();
    static EDGES: OnceLock<Regex> = OnceLock::new();
    static CODE_LIKE: OnceLock<Regex> = OnceLock::new();
    static FLAG_LIKE: OnceLock<Regex> = OnceLock::new();
    let word = pattern(&WORD, r"\p{L}[\p{L}\p{M}]*(?:['\x{2019}][\p{L}\p{M}]+)*");
    let scripts = pattern(
        &SCRIPTS,
        r"[\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}\p{Thai}\p{Lao}\p{Khmer}\p{Myanmar}]",
    );
    // JavaScript's \s without U+FEFF, which no token holds.
    const PUNCTUATION: &str = r#"[[\s--\x{85}].,;:!?"'\x{2018}\x{2019}\x{201c}\x{201d}\x{ab}\x{bb}()\[\]{}<>\x{2014}\x{2013}\x{2026}*_~-]"#;
    let opening = pattern(
        &OPENING,
        r#"^["'\x{2018}\x{2019}\x{201c}\x{201d}\x{ab}\x{bb}(\[{*_~]+"#,
    );
    let edges = EDGES
        .get_or_init(|| Regex::new(&format!("^{PUNCTUATION}+|{PUNCTUATION}+$")).expect("valid"));
    let code_like = pattern(&CODE_LIKE, r"[0-9_/\\@#=<>{}\[\]()|~^$%*+:;`]|\.\p{L}");
    let flag_like = pattern(&FLAG_LIKE, r"^(?:-|\.\p{L}|</?\p{L}[^<>]*>)");
    let code = code_spans(text);
    let units = |text: &str| text.encode_utf16().count();
    let space = |at: usize| text[at..].chars().next().is_some_and(javascript::space);
    let mut found = Vec::new();
    let mut token_end = 0;
    let mut prose = false;
    for matched in word.find_iter(text) {
        let (start, end) = (matched.start(), matched.end());
        if code.iter().any(|&(from, to)| from < end && to > start) {
            continue;
        }
        let candidate = matched.as_str();
        if !(WORD_LEAST..=WORD_MOST).contains(&units(candidate)) {
            continue;
        }
        let rest: String = candidate.chars().skip(1).collect();
        if rest != rest.to_lowercase() || scripts.is_match(candidate) {
            continue;
        }
        if start >= token_end {
            let mut from = start;
            while let Some(before) = text[..from].chars().next_back() {
                if javascript::space(before) {
                    break;
                }
                from -= before.len_utf8();
            }
            token_end = end;
            while token_end < text.len() && !space(token_end) {
                token_end += text[token_end..].chars().next().map_or(1, char::len_utf8);
            }
            let token = &text[from..token_end];
            prose = !flag_like.is_match(&opening.replace(token, ""))
                && !code_like.is_match(&edges.replace_all(token, ""));
        }
        if prose {
            found.push(Word {
                text: candidate.to_owned(),
                start: text[..start].chars().count(),
                end: text[..end].chars().count(),
            });
        }
    }
    found
}

/// The byte ranges of code in `text`: a run of two or more backticks to the same run or the
/// end, and one backtick to the next backtick, line break or the end (`GVo`).
fn code_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut at = 0;
    while let Some(found) = text[at..].find('`') {
        let start = at + found;
        let run = text[start..].bytes().take_while(|b| *b == b'`').count();
        let end = if run >= 2 {
            let fence = &text[start..start + run];
            text[start + run..]
                .find(fence)
                .map_or(text.len(), |close| start + run + close + run)
        } else {
            text[start + 1..]
                .find(['`', '\n'])
                .map_or(text.len(), |close| start + 1 + close + 1)
        };
        spans.push((start, end));
        at = end;
    }
    spans
}

/// Whether `word` ends at the cursor, or before only apostrophes up to it: the word being typed,
/// neither asked for nor marked.
fn at_cursor(word: &Word, chars: &[char], cursor: usize) -> bool {
    cursor >= word.end
        && chars[word.end..cursor.min(chars.len())]
            .iter()
            .all(|c| matches!(c, '\'' | '\u{2019}'))
}

/// The colour misspelled words take: `color` as `ansi:<color>` or as written once spaces inside
/// parentheses are dropped, when it names a colour; else none, for the theme's error colour
/// (`a1o`).
pub fn colour(color: Option<&str>) -> Option<Color> {
    let color = javascript::trim(color?);
    // No colour holds U+0085, which JavaScript keeps and `custom::colour` would trim.
    if color.contains('\u{85}') {
        return None;
    }
    let mut compact = String::new();
    let mut depth = 0usize;
    for c in color.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if !(javascript::space(c) && depth > 0) {
            compact.push(c);
        }
    }
    custom::colour(&format!("ansi:{compact}")).or_else(|| custom::colour(&compact))
}

/// Spell checking for one launch: off unless the settings enable it.
pub struct Spelling {
    checker: Option<Checker>,
    colour: Option<Color>,
    /// The draft and its unchecked words when they last changed, and when they are asked for.
    seen: (String, Vec<String>),
    due: Option<Instant>,
    /// Whether the draft is checked: in the prompt mode only.
    active: bool,
}

impl Spelling {
    /// Spell checking as `settings` set it, with the checker they name, started on the first
    /// words asked for.
    pub fn new(settings: &Spellcheck) -> Spelling {
        let checker = settings.enabled.then(|| {
            let name = settings
                .checker
                .clone()
                .filter(|name| spell_checker::CHECKERS.contains(&name.as_str()))
                .unwrap_or_else(|| "auto".to_owned());
            let language = settings
                .language
                .clone()
                .filter(|name| spell_checker::plain_language(name));
            Checker::new(spell_checker::launcher(name, language))
        });
        Spelling::with(checker, colour(settings.color.as_deref()))
    }

    pub fn with(checker: Option<Checker>, colour: Option<Color>) -> Spelling {
        Spelling {
            checker,
            colour,
            seen: Default::default(),
            due: None,
            active: true,
        }
    }

    /// The words of `text` that are checked: none in the paste placeholders `pasted`, given as
    /// character ranges, nor the word at `cursor`.
    fn checked(text: &str, cursor: usize, pasted: &[(usize, usize)]) -> Vec<Word> {
        let chars: Vec<char> = text.chars().collect();
        words(text)
            .into_iter()
            .filter(|word| {
                !pasted
                    .iter()
                    .any(|&(from, to)| word.start < to && word.end > from)
            })
            .filter(|word| !at_cursor(word, &chars, cursor))
            .collect()
    }

    /// Follows the draft at `now`: its unchecked words are asked for once it has not changed for
    /// [`SETTLE`]; the checker's answers are taken. True when verdicts changed.
    pub fn follow(
        &mut self,
        text: &str,
        cursor: usize,
        pasted: &[(usize, usize)],
        now: Instant,
    ) -> bool {
        let Some(checker) = &self.checker else {
            return false;
        };
        // An unavailable checker takes no new requests. Its earlier verdicts still apply.
        if !checker.available() {
            self.due = None;
            return false;
        }
        // Off, the draft lists no words: none is asked for, and a pending request is dropped.
        let words = match self.active {
            true => Self::checked(text, cursor, pasted),
            false => Vec::new(),
        };
        let unchecked: Vec<String> = words
            .into_iter()
            .filter(|word| checker.verdict(&word.text).is_none())
            .map(|word| word.text)
            .collect();
        if self.seen.0 != text || self.seen.1 != unchecked {
            self.due = (!unchecked.is_empty()).then_some(now + SETTLE);
            self.seen = (text.to_owned(), unchecked);
        }
        let Some(checker) = &mut self.checker else {
            return false;
        };
        if self.due.is_some_and(|due| now >= due) {
            self.due = None;
            checker.request(self.seen.1.iter().map(String::as_str), now);
        }
        checker.poll(now)
    }

    /// Turns the checking of the draft on or off: it is on in the prompt mode only. Off, no word
    /// is asked for or marked; answers still come in and are kept (chunk-7efwbsvy.js `$Ie`,
    /// `active`; fixtures/terminal/prompt-review-120x40.json, spell).
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// When [`Spelling::follow`] has something to do after `now`.
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        let checker = self.checker.as_ref()?.deadline(now);
        [self.due, checker].into_iter().flatten().min()
    }

    /// The character ranges of the misspelled words of `text`, but for the one the cursor is on:
    /// the input drops a highlight over the cursor (chunk-vd2jpngb.js, `rJn`).
    pub fn misspelled(
        &self,
        text: &str,
        cursor: usize,
        pasted: &[(usize, usize)],
    ) -> Vec<(usize, usize)> {
        let Some(checker) = self.checker.as_ref().filter(|_| self.active) else {
            return Vec::new();
        };
        Self::checked(text, cursor, pasted)
            .into_iter()
            .filter(|word| !(word.start..word.end).contains(&cursor))
            .filter(|word| checker.verdict(&word.text) == Some(true))
            .map(|word| (word.start, word.end))
            .collect()
    }

    /// The style of a misspelled word: underlined, in the `spellcheck` colour or `error`.
    pub fn style(&self, error: Color) -> Style {
        Style::new()
            .fg(self.colour.unwrap_or(error))
            .add_modifier(Modifier::UNDERLINED)
    }
}

#[cfg(test)]
mod tests;
