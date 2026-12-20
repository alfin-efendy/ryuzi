//! The cleaning of a prompt's invisible characters on Enter (R78): which characters go, how they
//! are counted by class, the notice that reports them and whether the cleaned draft is held for
//! review (fixtures/terminal/prompt-cleaning-120x40.json). The rules are the reference's: `ub`,
//! `ost` and `ef` (chunk-sgwgm3b0.js) for the characters, `wYt` (chunk-sgwgm3b0.js) for the
//! notice and `DFn` (chunk-19h2agpx.js) for the review. The marker display of
//! RYUZI_SHOW_HIDDEN_CHARACTERS is `hidden.rs` (R54) and changes no text.

use std::collections::VecDeque;
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;

/// How long the notice shows (chunk-7efwbsvy.js `fv`, the notification's `timeoutMs`).
pub(super) const NOTICE: Duration = Duration::from_millis(5000);

/// The characters removed, in total and by class (chunk-sgwgm3b0.js `ef`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Removed {
    pub total: usize,
    pub tags: usize,
    pub bidi: usize,
    pub zero_width: usize,
    pub selectors: usize,
    pub other: usize,
}

impl Removed {
    /// Adds the removals of another text, as the reference adds a paste's (`jL`).
    pub fn add(&mut self, other: &Removed) {
        self.total += other.total;
        self.tags += other.tags;
        self.bidi += other.bidi;
        self.zero_width += other.zero_width;
        self.selectors += other.selectors;
        self.other += other.other;
    }

    /// The count of the class of `code` (chunk-sgwgm3b0.js `ef`).
    fn class(&mut self, code: u32) -> &mut usize {
        match code {
            0xE0000..=0xE007F => &mut self.tags,
            0x061C | 0x200E | 0x200F | 0x202A..=0x202E | 0x2066..=0x2069 => &mut self.bidi,
            0x200B..=0x200D | 0x2060 | 0xFEFF => &mut self.zero_width,
            0xFE00..=0xFE0F | 0xE0100..=0xE01EF | 0x180B..=0x180D | 0x180F => &mut self.selectors,
            _ => &mut self.other,
        }
    }
}

/// A text after cleaning: its characters, what was removed, and where the text changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cleaned {
    pub text: Vec<char>,
    pub removed: Removed,
    /// The index of each original character that was dropped; a character replaced by a line
    /// break keeps its place and is not listed.
    pub dropped: Vec<usize>,
}

/// What the notice says follows the removal (chunk-7efwbsvy.js "prompt-invisible-removed").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The cleaned text was sent on the same Enter.
    Cleaned,
    /// The cleaned text is held in the draft until Enter is pressed again.
    Review,
    /// Nothing but blanks was left; nothing is sent.
    Empty,
}

/// The characters the reference counts as invisible (chunk-sgwgm3b0.js `ost`, its ranges
/// `uBi` in chunk-9w54w8k8.js): the controls but the tab and the line feed, the line and
/// paragraph separators and the listed format and filler characters.
fn hidden(code: u32) -> bool {
    const RANGES: [(u32, u32); 20] = [
        (0xAD, 0xAD),
        (0x34F, 0x34F),
        (0x61C, 0x61C),
        (0x115F, 0x1160),
        (0x17B4, 0x17B5),
        (0x180B, 0x180F),
        (0x200B, 0x200F),
        (0x202A, 0x202E),
        (0x2060, 0x206F),
        (0x3164, 0x3164),
        (0xFE00, 0xFE0F),
        (0xFEFF, 0xFEFF),
        (0xFFA0, 0xFFA0),
        (0xFFF0, 0xFFFB),
        (0x1107F, 0x1107F),
        (0x13430, 0x1343F),
        (0x16FE4, 0x16FE4),
        (0x1BCA0, 0x1BCA3),
        (0x1D173, 0x1D17A),
        (0xE0000, 0xE0FFF),
    ];
    if code < 0xA0 {
        return code < 0x20 && code != 0x09 && code != 0x0A || code >= 0x7F;
    }
    code == 0x2028
        || code == 0x2029
        || RANGES
            .iter()
            .any(|(low, high)| (*low..=*high).contains(&code))
}

/// The line breaks the reference ends a line at (chunk-sgwgm3b0.js `Qn`).
fn line_break(code: u32) -> bool {
    matches!(code, 0x0A..=0x0D | 0x85 | 0x2028 | 0x2029)
}

/// A class of single characters, as the reference's one-character regular expressions.
fn class(pattern: &str) -> Regex {
    Regex::new(&format!(r"\A[{pattern}]\z")).expect("a character class")
}

/// The characters of some scripts: `base` by Script, `mark` by Script_Extensions for the marks
/// that may follow them (chunk-sgwgm3b0.js `er`), or both by Script (`ut`).
struct Scripts {
    base: Regex,
    mark: Regex,
}

impl Scripts {
    fn of(names: &str) -> Scripts {
        let set = |key: &str| -> String {
            names
                .split(' ')
                .map(|name| format!(r"\p{{{key}={name}}}"))
                .collect()
        };
        Scripts {
            base: class(&set("Script")),
            mark: class(&set("Script_Extensions")),
        }
    }

    fn same(names: &str) -> Scripts {
        let set: String = names
            .split(' ')
            .map(|name| format!(r"\p{{Script={name}}}"))
            .collect();
        Scripts {
            base: class(&set),
            mark: class(&set),
        }
    }
}

static LETTER: LazyLock<Regex> = LazyLock::new(|| class(r"\p{L}"));
static MARK: LazyLock<Regex> = LazyLock::new(|| class(r"\p{M}"));
static DIGIT: LazyLock<Regex> = LazyLock::new(|| class(r"\p{Nd}"));
static ASCII_DIGIT: LazyLock<Regex> = LazyLock::new(|| class("0-9"));
static SPACE: LazyLock<Regex> = LazyLock::new(|| class(r"\p{White_Space}"));
static MATH: LazyLock<Regex> = LazyLock::new(|| class(r"\p{Sm}"));
static EMOJI: LazyLock<Regex> = LazyLock::new(|| class(r"\p{Emoji}\p{Extended_Pictographic}"));
static PICTOGRAPHIC: LazyLock<Regex> = LazyLock::new(|| class(r"\p{Extended_Pictographic}"));
/// The scripts a zero-width non-joiner may follow (`Ha`).
static NON_JOINING: LazyLock<Scripts> = LazyLock::new(|| {
    Scripts::of(
        "Arabic Syriac Nko Mongolian Devanagari Bengali Gurmukhi Gujarati Oriya Tamil Telugu \
         Kannada Malayalam Sinhala Myanmar Khmer Tibetan",
    )
});
/// The scripts a zero-width joiner may follow (`Wd`).
static JOINING: LazyLock<Scripts> = LazyLock::new(|| {
    Scripts::of(
        "Devanagari Bengali Gurmukhi Gujarati Oriya Tamil Telugu Kannada Malayalam Sinhala \
         Myanmar Khmer Tibetan Arabic Syriac Tifinagh",
    )
});
/// The scripts a zero-width joiner may come before (`jd`).
static JOINED: LazyLock<Scripts> = LazyLock::new(|| Scripts::of("Arabic Syriac Mongolian Nko"));
/// The scripts written without spaces between words, in which a zero-width space stays (`Ya`).
static UNSPACED: LazyLock<Scripts> = LazyLock::new(|| Scripts::same("Khmer Thai Lao Myanmar"));
static MONGOLIAN: LazyLock<Scripts> = LazyLock::new(|| Scripts::same("Mongolian"));
static KHMER: LazyLock<Scripts> = LazyLock::new(|| Scripts::same("Khmer"));
static EGYPTIAN: LazyLock<Scripts> = LazyLock::new(|| Scripts::same("Egyptian_Hieroglyphs"));
static DUPLOYAN: LazyLock<Scripts> = LazyLock::new(|| Scripts::same("Duployan"));
static BRAHMI: LazyLock<Regex> = LazyLock::new(|| class(r"\p{Script=Brahmi}"));
/// The scripts the first variation selector may follow (`Yd`).
static VARIED: LazyLock<Regex> =
    LazyLock::new(|| class(r"\p{Script=Myanmar}\p{Script=Phags_Pa}\p{Script=Manichaean}"));
/// The right-to-left scripts that keep a direction mark on their line (`za`).
static RIGHT_TO_LEFT: LazyLock<Regex> = LazyLock::new(|| {
    class(
        r"\p{Script=Arabic}\p{Script=Hebrew}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Nko}\p{Script=Samaritan}\p{Script=Mandaic}\p{Script=Adlam}\p{Script=Hanifi_Rohingya}\p{Script=Yezidi}",
    )
});
/// The scripts that keep the Arabic letter mark on their line (`Kd`).
static ARABIC_MARKED: LazyLock<Regex> = LazyLock::new(|| {
    class(r"\p{Script=Arabic}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Hanifi_Rohingya}")
});

/// Whether `code` is a character of `set` (`D`).
fn is(set: &Regex, code: Option<u32>) -> bool {
    code.and_then(char::from_u32)
        .is_some_and(|c| set.is_match(c.encode_utf8(&mut [0; 4])))
}

/// Whether `code` is a visible character of `set` (`it`).
fn visible_in(set: &Regex, code: Option<u32>) -> bool {
    code.is_some_and(|code| !hidden(code)) && is(set, code)
}

/// Whether `code` is a letter of `scripts` (`tr`).
fn letter_of(scripts: &Scripts, code: Option<u32>) -> bool {
    is(&LETTER, code) && is(&scripts.base, code)
}

/// Whether `code` is a visible letter of `scripts` (`at`).
fn visible_letter_of(scripts: &Scripts, code: Option<u32>) -> bool {
    code.is_some_and(|code| !hidden(code)) && letter_of(scripts, code)
}

/// The last characters kept, newest last, and whether the newest is an invisible one kept
/// (chunk-sgwgm3b0.js `ot`, `Ge`, its ring of 16).
#[derive(Default)]
struct Ring {
    recent: VecDeque<u32>,
    hidden: bool,
}

const RING: usize = 16;

impl Ring {
    fn push(&mut self, code: u32, hidden: bool) {
        if self.recent.len() == RING {
            self.recent.pop_front();
        }
        self.recent.push_back(code);
        self.hidden = hidden;
    }

    /// The `n`th character kept before, from the newest (0).
    fn back(&self, n: usize) -> Option<u32> {
        self.recent.iter().rev().nth(n).copied()
    }

    /// Whether the newest character is a visible one of `set` (`Zn`).
    fn right_after(&self, set: &Regex) -> bool {
        !self.hidden && is(set, self.back(0))
    }

    /// Whether, past the marks `scripts` allows, the newest character is of `scripts`: any
    /// character of them when `any`, else a letter (`Xa`, `st`).
    fn follows(&self, scripts: &Scripts, any: bool) -> bool {
        if self.hidden {
            return false;
        }
        for code in self.recent.iter().rev().map(|code| Some(*code)) {
            if is(&MARK, code) {
                if !is(&scripts.mark, code) {
                    return false;
                }
                continue;
            }
            return match any {
                true => is(&scripts.base, code),
                false => letter_of(scripts, code),
            };
        }
        false
    }
}

/// Whether the line of `text` from `start` holds a right-to-left letter of `set` (`Wa`).
fn right_to_left(set: &Regex, text: &[char], start: usize) -> bool {
    text[start..]
        .iter()
        .map(|c| *c as u32)
        .take_while(|code| !line_break(*code))
        .any(|code| {
            matches!(code, 0x590..=0x8FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF | 0x10800..=0x10FFF
                | 0x1E800..=0x1EFFF)
                && is(&LETTER, Some(code))
                && is(set, Some(code))
        })
}

/// Whether a direction mark before `next` adds nothing: the characters on either side already
/// go the same way, or an invisible character comes before (`Zd`, `ja`).
fn same_direction(ring: &Ring, next: Option<u32>) -> bool {
    let rtl = |code: Option<u32>| code == Some(0x640) || is(&RIGHT_TO_LEFT, code);
    let letter = is(&LETTER, next);
    if !letter && !is(&DIGIT, next) {
        return false;
    }
    for code in ring.recent.iter().rev().map(|code| Some(*code)) {
        if code.is_some_and(hidden) {
            return true;
        }
        if is(&MARK, code) {
            continue;
        }
        return match letter {
            true => is(&LETTER, code) && rtl(code) == rtl(next),
            false => is(&DIGIT, code),
        };
    }
    ring.recent.len() >= RING
}

/// The number of tags after a black flag at `text[0]` that make one of the three subdivision
/// flags the reference keeps, the cancel tag included (`Crl`).
fn flag_tags(text: &[char]) -> Option<usize> {
    const FLAGS: [&str; 3] = ["gbeng", "gbsct", "gbwls"];
    let mut name = String::new();
    for (at, c) in text.iter().enumerate().skip(1).take(6) {
        match *c as u32 {
            0xE007F => return FLAGS.contains(&name.as_str()).then_some(at),
            code @ 0xE0061..=0xE007A => name.push(char::from_u32(code - 0xE0000)?),
            _ => return None,
        }
    }
    None
}

/// A zero-width joiner (U+200D) or non-joiner (U+200C) stays after a letter of the scripts that
/// join, inside an emoji sequence, or before a letter of those scripts after a visible
/// character (`ub`, cases 8204 and 8205).
fn joiner_kept(ring: &Ring, code: u32, next: Option<u32>) -> bool {
    let non_joiner = code == 0x200C;
    if ring.follows(if non_joiner { &NON_JOINING } else { &JOINING }, false) {
        return true;
    }
    let prev = ring.back(0);
    if !non_joiner {
        let skipped = |code: Option<u32>| {
            code.is_some_and(|code| code == 0xFE0F || (0x1F3FB..=0x1F3FF).contains(&code))
        };
        let mut base = prev;
        if skipped(base) {
            base = ring.back(1);
            if skipped(base) {
                base = ring.back(2);
            }
        }
        if prev.is_some_and(|prev| prev != 0x200D)
            && is(&PICTOGRAPHIC, base)
            && visible_in(&PICTOGRAPHIC, next)
        {
            return true;
        }
    }
    if prev.is_none() || ring.hidden {
        return false;
    }
    match non_joiner {
        true => visible_letter_of(&NON_JOINING, next) && !is(&SPACE, prev) && !is(&MARK, prev),
        false => {
            visible_letter_of(&JOINED, next)
                && !is(&LETTER, prev)
                && !is(&DIGIT, prev)
                && !is(&MARK, prev)
        }
    }
}

/// Removes the invisible characters of `text` that their neighbours do not need, and turns the
/// other line breaks into line feeds (chunk-sgwgm3b0.js `ub`). A carriage return before a line
/// feed goes uncounted.
pub fn clean(text: &[char]) -> Cleaned {
    let mut cleaned = Cleaned {
        text: Vec::with_capacity(text.len()),
        removed: Removed::default(),
        dropped: Vec::new(),
    };
    if !text.iter().any(|c| hidden(*c as u32)) {
        cleaned.text = text.to_vec();
        return cleaned;
    }
    let mut ring = Ring::default();
    // Where the line starts, and whether it holds a right-to-left letter for the direction
    // marks (`p`) and for the Arabic letter mark (`g`), each found once per line.
    let mut line = 0;
    let mut marked: [Option<bool>; 2] = [None, None];
    let mut at = 0;
    while at < text.len() {
        let c = text[at];
        let code = c as u32;
        if !hidden(code) {
            if code == 0x0A {
                (line, marked) = (at + 1, [None, None]);
            } else if code == 0x1F3F4 {
                if let Some(tags) = flag_tags(&text[at..]) {
                    ring.push(code, false);
                    for tag in &text[at + 1..=at + tags] {
                        ring.push(*tag as u32, true);
                    }
                    cleaned.text.extend_from_slice(&text[at..=at + tags]);
                    at += tags + 1;
                    continue;
                }
            }
            ring.push(code, false);
            cleaned.text.push(c);
            at += 1;
            continue;
        }
        if line_break(code) {
            if code == 0x0D && text.get(at + 1) == Some(&'\n') {
                cleaned.dropped.push(at);
            } else {
                cleaned.text.push('\n');
                cleaned.removed.total += 1;
                cleaned.removed.other += 1;
                ring.push(0x0A, false);
                (line, marked) = (at + 1, [None, None]);
            }
            at += 1;
            continue;
        }
        let next = text.get(at + 1).map(|c| *c as u32);
        let prev = ring.back(0);
        let after_visible = prev.is_some() && !ring.hidden;
        let kept = match code {
            0x200C | 0x200D => joiner_kept(&ring, code, next),
            0x200B => {
                let unspaced = visible_in(&UNSPACED.base, next) && !is(&MARK, next);
                ring.follows(&UNSPACED, true) && (unspaced || visible_in(&ASCII_DIGIT, next))
                    || unspaced && ring.right_after(&ASCII_DIGIT)
            }
            0xFE0E | 0xFE0F => {
                after_visible
                    && prev.is_some_and(|prev| {
                        prev >= 0xA9 && is(&EMOJI, Some(prev))
                            || (matches!(prev, 0x30..=0x39 | 0x23 | 0x2A) && next == Some(0x20E3))
                    })
            }
            0xFE00..=0xFE02 => {
                after_visible
                    && (is(&EGYPTIAN.base, prev)
                        || code == 0xFE00
                            && (prev.is_some_and(|prev| (0x2200..=0x2AFF).contains(&prev))
                                && is(&MATH, prev)
                                || is(&VARIED, prev)))
            }
            0x200E | 0x200F | 0x061C => {
                let (slot, set) = match code {
                    0x061C => (1, &*ARABIC_MARKED),
                    _ => (0, &*RIGHT_TO_LEFT),
                };
                *marked[slot].get_or_insert_with(|| right_to_left(set, text, line))
                    && !ring.hidden
                    && next.is_none_or(|next| {
                        line_break(next) || !hidden(next) && !is(&MARK, Some(next))
                    })
                    && !same_direction(&ring, next)
            }
            0x034F => ring.right_after(&MARK) || !ring.hidden && visible_in(&MARK, next),
            0x17B4 | 0x17B5 => ring.follows(&KHMER, false),
            0x180B..=0x180F => {
                ring.follows(&MONGOLIAN, false)
                    || !ring.hidden && visible_letter_of(&MONGOLIAN, next)
            }
            0x1107F => ring.right_after(&BRAHMI) && visible_in(&BRAHMI, next),
            0x13430..=0x1343F => {
                ring.follows(&EGYPTIAN, false) || !ring.hidden && visible_letter_of(&EGYPTIAN, next)
            }
            0x1BCA0..=0x1BCA3 => {
                ring.follows(&DUPLOYAN, false) || !ring.hidden && visible_letter_of(&DUPLOYAN, next)
            }
            _ => false,
        };
        if kept {
            ring.push(code, true);
            cleaned.text.push(c);
        } else {
            cleaned.dropped.push(at);
            cleaned.removed.total += 1;
            *cleaned.removed.class(code) += 1;
        }
        at += 1;
    }
    cleaned
}

/// The notice for `count` removed characters (chunk-sgwgm3b0.js `wYt`, the key named Enter).
pub fn notice(count: usize, outcome: Outcome) -> String {
    let removed = match count {
        1 => "Removed 1 invisible character".to_owned(),
        _ => format!("Removed {count} invisible characters"),
    };
    match outcome {
        Outcome::Cleaned => format!("{removed} from your prompt"),
        Outcome::Review => format!("{removed} \u{b7} review and press Enter to send"),
        Outcome::Empty => format!("{removed} \u{b7} nothing left to send"),
    }
}

/// Whether the cleaned `text` waits in the draft for review instead of being sent
/// (chunk-19h2agpx.js `DFn`): outside the prompt mode, when nothing is left, when a bidi control
/// was removed, when it starts with `/` or `!`, or when it is one of the exit words (`hG`).
pub fn held_for_review(text: &str, removed: &Removed, prompt_mode: bool) -> bool {
    const EXIT_WORDS: [&str; 6] = ["exit", "quit", ":q", ":q!", ":wq", ":wq!"];
    let text = text.trim();
    !prompt_mode
        || text.is_empty()
        || removed.bidi > 0
        || text.starts_with(['/', '!'])
        || EXIT_WORDS.contains(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cleaned(text: &str) -> (String, Removed) {
        let chars: Vec<char> = text.chars().collect();
        let result = clean(&chars);
        (result.text.into_iter().collect(), result.removed)
    }

    fn zero_width(count: usize) -> Removed {
        Removed {
            total: count,
            zero_width: count,
            ..Removed::default()
        }
    }

    /// U+200B stays between two characters of Khmer, Thai, Lao or Myanmar, and between one of
    /// them and an ASCII digit on either side; elsewhere it goes (`ub` case 8203, `Ya`, `Vd`,
    /// `Ua`; fixtures/terminal/prompt-cleaning-120x40.json, scripts).
    #[test]
    fn a_zero_width_space_stays_only_inside_the_four_scripts() {
        let cases = [
            ("ab\u{200b}cd", "abcd"),
            ("\u{1780}\u{200b}\u{1781}", "\u{1780}\u{200b}\u{1781}"),
            ("\u{e01}\u{200b}\u{e02}", "\u{e01}\u{200b}\u{e02}"),
            ("\u{e81}\u{200b}\u{e82}", "\u{e81}\u{200b}\u{e82}"),
            ("\u{1000}\u{200b}\u{1001}", "\u{1000}\u{200b}\u{1001}"),
            ("\u{e01}\u{200b}5", "\u{e01}\u{200b}5"),
            ("5\u{200b}\u{e01}", "5\u{200b}\u{e01}"),
            ("1\u{200b}2", "12"),
            ("\u{e01}\u{200b}x", "\u{e01}x"),
            ("x\u{200b}\u{e01}", "x\u{e01}"),
            // A mark of the script before it counts as its letter; a mark after it does not.
            (
                "\u{e01}\u{e31}\u{200b}\u{e02}",
                "\u{e01}\u{e31}\u{200b}\u{e02}",
            ),
            ("\u{e01}\u{200b}\u{e31}", "\u{e01}\u{e31}"),
            // A digit that is not ASCII is no digit here.
            ("\u{e01}\u{200b}\u{e51}", "\u{e01}\u{200b}\u{e51}"),
            ("\u{661}\u{200b}\u{e01}", "\u{661}\u{e01}"),
        ];
        for (text, expected) in cases {
            let removed = usize::from(text.chars().count() != expected.chars().count());
            assert_eq!(
                cleaned(text),
                (expected.to_owned(), zero_width(removed)),
                "{text:?}"
            );
        }
    }

    /// A joiner stays inside an emoji sequence and after a letter of the scripts that join; a
    /// selector stays after an emoji or as a keycap's; the tags of a subdivision flag stay
    /// (fixtures/terminal/prompt-cleaning-120x40.json, joiners).
    #[test]
    fn joiners_selectors_and_tags_follow_their_neighbours() {
        let kept = [
            "\u{1f468}\u{200d}\u{1f469}",
            "\u{1f469}\u{1f3fd}\u{200d}\u{1f4bb}",
            "\u{2764}\u{fe0f}\u{200d}\u{1f525}",
            "\u{a9}\u{fe0f}",
            "1\u{fe0f}\u{20e3}",
            "\u{645}\u{64a}\u{200c}\u{62e}",
            "\u{915}\u{94d}\u{200d}\u{937}",
            "\u{1f3f4}\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
        ];
        for text in kept {
            assert_eq!(
                cleaned(text),
                (text.to_owned(), Removed::default()),
                "{text:?}"
            );
        }
        let removed = [
            ("a\u{200d}b", "ab", zero_width(1)),
            ("a\u{200c}b", "ab", zero_width(1)),
            ("\u{200d}\u{1f469}", "\u{1f469}", zero_width(1)),
            ("a\u{fe0f}", "a", selectors(1)),
            ("1\u{fe0f}", "1", selectors(1)),
            ("x\u{e0041}", "x", tags(1)),
            (
                "\u{1f3f4}\u{e0061}\u{e007f}",
                "\u{1f3f4}",
                Removed {
                    total: 2,
                    tags: 2,
                    ..Removed::default()
                },
            ),
        ];
        for (text, expected, count) in removed {
            assert_eq!(cleaned(text), (expected.to_owned(), count), "{text:?}");
        }
    }

    fn selectors(count: usize) -> Removed {
        Removed {
            total: count,
            selectors: count,
            ..Removed::default()
        }
    }

    fn tags(count: usize) -> Removed {
        Removed {
            total: count,
            tags: count,
            ..Removed::default()
        }
    }

    /// Source-only neighbours of format characters and variation selectors (chunk-sgwgm3b0.js
    /// ub and ef). The same character between Latin letters is removed.
    #[test]
    fn format_characters_and_selectors_need_their_script_or_mark() {
        let cases = [
            ("a", "\u{34f}", "\u{301}", false),
            ("\u{1780}", "\u{17b4}", "", false),
            ("\u{1820}", "\u{180b}", "", true),
            ("\u{11005}", "\u{1107f}", "\u{11006}", false),
            ("\u{13000}", "\u{13430}", "", false),
            ("", "\u{1bca0}", "\u{1bc00}", false),
            ("\u{2229}", "\u{fe00}", "", true),
            ("\u{13000}", "\u{fe01}", "", true),
            ("\u{13000}", "\u{fe02}", "", true),
        ];
        for (before, hidden, after, selector) in cases {
            let kept = format!("{before}{hidden}{after}");
            assert_eq!(cleaned(&kept), (kept, Removed::default()), "{hidden:?}");
            let removed = if selector {
                selectors(1)
            } else {
                Removed {
                    total: 1,
                    other: 1,
                    ..Removed::default()
                }
            };
            assert_eq!(
                cleaned(&format!("a{hidden}b")),
                ("ab".to_owned(), removed),
                "{hidden:?}"
            );
        }
    }

    /// Each removal is counted in its class (`ef`): the recorded draft of four removals and one
    /// character of every class.
    #[test]
    fn removals_are_counted_by_class() {
        assert_eq!(
            cleaned("Ash\u{200b}Elm\u{ad}Fig\u{fe0f}Oak\u{e0041}Yew"),
            (
                "AshElmFigOakYew".to_owned(),
                Removed {
                    total: 4,
                    tags: 1,
                    zero_width: 1,
                    selectors: 1,
                    other: 1,
                    ..Removed::default()
                }
            )
        );
        let classes = [
            ("\u{202e}", "bidi"),
            ("\u{202a}", "bidi"),
            ("\u{2066}", "bidi"),
            ("\u{2069}", "bidi"),
            ("\u{200e}", "bidi"),
            ("\u{61c}", "bidi"),
            ("\u{200b}", "zero width"),
            ("\u{2060}", "zero width"),
            ("\u{feff}", "zero width"),
            ("\u{e0001}", "tags"),
            ("\u{fe00}", "selectors"),
            ("\u{e0100}", "selectors"),
            ("\u{180b}", "selectors"),
            ("\u{180e}", "other"),
            ("\u{ad}", "other"),
            ("\u{2061}", "other"),
            ("\u{3164}", "other"),
            ("\u{1}", "other"),
            ("\u{7f}", "other"),
        ];
        for (hidden, class) in classes {
            let (text, removed) = cleaned(&format!("a{hidden}b"));
            let counted = match class {
                "bidi" => removed.bidi,
                "zero width" => removed.zero_width,
                "tags" => removed.tags,
                "selectors" => removed.selectors,
                _ => removed.other,
            };
            assert_eq!(
                (text.as_str(), removed.total, counted),
                ("ab", 1, 1),
                "{hidden:?}"
            );
        }
    }

    /// The other line separators become line breaks and count as removed; a carriage return
    /// before a line break goes uncounted (fixtures/terminal/prompt-cleaning-120x40.json, inline).
    #[test]
    fn line_separators_become_line_breaks() {
        let other = |count| Removed {
            total: count,
            other: count,
            ..Removed::default()
        };
        let cases = [
            ("a\u{2028}b", "a\nb", other(1)),
            ("a\u{2029}b", "a\nb", other(1)),
            ("a\u{b}b\u{c}c", "a\nb\nc", other(2)),
            ("a\rb", "a\nb", other(1)),
            ("a\u{85}b", "a\nb", other(1)),
            ("a\r\nb", "a\nb", Removed::default()),
            ("a\tb\nc", "a\tb\nc", Removed::default()),
        ];
        for (text, expected, removed) in cases {
            assert_eq!(cleaned(text), (expected.to_owned(), removed), "{text:?}");
        }
    }

    /// A direction mark stays on a line with a right-to-left letter unless the characters on
    /// either side already go the same way (`ub` cases 8206, 8207 and 1564, `Wa`, `Zd`).
    #[test]
    fn direction_marks_stay_only_where_a_right_to_left_line_needs_them() {
        let cases = [
            ("\u{5d0}\u{200f}1", true),
            ("\u{5d0}\u{200f}", true),
            ("\u{5d0}\u{200f}\u{5d1}", false),
            ("abc\u{200f}def", false),
            ("1\u{200e}\u{5d0}", true),
            ("\u{5d0}\nabc\u{200f}", false),
            ("\u{644}\u{61c}1", true),
            ("\u{5d0}\u{61c}1", false),
        ];
        for (text, stays) in cases {
            let (result, removed) = cleaned(text);
            assert_eq!(
                (result == text, removed.total == 0),
                (stays, stays),
                "{text:?}"
            );
        }
    }

    #[test]
    fn the_notice_names_the_count_and_what_follows() {
        let cases = [
            (
                1,
                Outcome::Cleaned,
                "Removed 1 invisible character from your prompt",
            ),
            (
                4,
                Outcome::Cleaned,
                "Removed 4 invisible characters from your prompt",
            ),
            (
                1,
                Outcome::Review,
                "Removed 1 invisible character \u{b7} review and press Enter to send",
            ),
            (
                2,
                Outcome::Review,
                "Removed 2 invisible characters \u{b7} review and press Enter to send",
            ),
            (
                2,
                Outcome::Empty,
                "Removed 2 invisible characters \u{b7} nothing left to send",
            ),
            (
                1,
                Outcome::Empty,
                "Removed 1 invisible character \u{b7} nothing left to send",
            ),
        ];
        for (count, outcome, expected) in cases {
            assert_eq!(notice(count, outcome), expected);
        }
    }

    /// Each guard of `DFn` on its own; the plain cleaned prompt is sent.
    #[test]
    fn review_follows_each_guard() {
        let none = Removed {
            total: 1,
            zero_width: 1,
            ..Removed::default()
        };
        let bidi = Removed {
            total: 1,
            bidi: 1,
            ..Removed::default()
        };
        assert!(!held_for_review("MintBee", &none, true));
        assert!(
            held_for_review("MintBee", &none, false),
            "not the prompt mode"
        );
        assert!(held_for_review("", &none, true), "empty");
        assert!(held_for_review(" \n ", &none, true), "blank");
        assert!(held_for_review("abcdef", &bidi, true), "bidi");
        assert!(held_for_review("/zzq", &none, true), "slash");
        assert!(held_for_review("  !echo hi", &none, true), "bang");
        for word in ["exit", "quit", ":q", ":q!", ":wq", ":wq!", " quit "] {
            assert!(held_for_review(word, &none, true), "{word:?}");
        }
        for text in ["quit later", "Exit", "a /b", "q"] {
            assert!(!held_for_review(text, &none, true), "{text:?}");
        }
    }
}
