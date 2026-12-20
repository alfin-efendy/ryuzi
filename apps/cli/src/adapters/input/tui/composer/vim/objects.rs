//! Vim text objects (spec f02 R50, vim-text-objects-120x40.json): the object keys (`Je`) and
//! the scope keys (`ze`) of chunk-d3cxpte3.js, and the range each object selects (`ce`).

use std::ops::Range;
use std::sync::LazyLock;

use super::motions::{blank, punctuation, word, Text};

/// The keys that name a text object (chunk-d3cxpte3.js `Je`).
pub(super) const OBJECTS: &str = "wW\"'`()b[]{}B<>";

/// Whether `key` names the scope of a text object, and whether that scope is inner
/// (chunk-d3cxpte3.js `ze`: `i` inner, `a` around).
pub(super) fn scope(key: char) -> Option<bool> {
    match key {
        'i' => Some(true),
        'a' => Some(false),
        _ => None,
    }
}

/// Placeholder syntax shared by aOr and snapOutOfPlaceholder in chunk-vd2jpngb.js.
static PLACEHOLDER: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"\[(?:Pasted text|Image|\.\.\.Truncated text|\x{2726} Team setup guide) #[0-9]+(?: \+[0-9]+ lines)?\.*\]|\[\x{29C9} [^\]\n]+\]",
    )
    .unwrap()
});

fn placeholder_at(chars: &[char], at: usize) -> bool {
    if chars.get(at) != Some(&'[') {
        return false;
    }
    let line: String = chars[at..].iter().take_while(|c| **c != '\n').collect();
    PLACEHOLDER.find(&line).is_some_and(|m| m.start() == 0)
}

/// The placeholder containing the character at this offset, including its opening bracket.
pub(super) fn placeholder(chars: &[char], at: usize) -> Option<Range<usize>> {
    if at >= chars.len() || !chars[..=at].contains(&'[') {
        return None;
    }
    let text: String = chars.iter().collect();
    let byte = chars[..at].iter().map(|c| c.len_utf8()).sum::<usize>();
    let found = PLACEHOLDER
        .find_iter(&text)
        .find(|m| m.range().contains(&byte))?;
    let start = text[..found.start()].chars().count();
    Some(start..start + found.as_str().chars().count())
}

/// A boundary inside a placeholder can move to either edge. Leave exact edges alone.
pub(super) fn snap(chars: &[char], at: usize) -> Range<usize> {
    placeholder(chars, at)
        .filter(|p| p.start < at)
        .unwrap_or(at..at)
}

/// The quotes `quote` of `line` that pair around `column` (`pt`): quotes pair in order, and with
/// `escapes` a backslash inside an open pair hides the character after it. A pair after the first
/// whose opening quote follows an odd run of backslashes is no pair.
fn quote_pair(line: &[char], column: usize, quote: char, escapes: bool) -> Option<(usize, usize)> {
    let mut quotes = Vec::new();
    let mut at = 0;
    while at < line.len() {
        if escapes && line[at] == '\\' && quotes.len() % 2 == 1 {
            at += 1;
        } else if line[at] == quote {
            quotes.push(at);
        }
        at += 1;
    }
    for (index, &[open, close]) in quotes.as_chunks::<2>().0.iter().enumerate() {
        if open <= column && column <= close {
            let slashes = line[..open]
                .iter()
                .rev()
                .take_while(|c| **c == '\\')
                .count();
            if escapes && index > 0 && slashes % 2 == 1 {
                return None;
            }
            return Some((open, close));
        }
    }
    None
}

impl Text<'_> {
    /// The characters the object `key` selects around `at`, inner or around (`ce`), or `None`
    /// when no such object surrounds `at`.
    pub(super) fn object(&self, key: char, inner: bool, at: usize) -> Option<Range<usize>> {
        match key {
            'w' => self.word_object(at, inner, &word, false),
            'W' => self.word_object(at, inner, &|grapheme| !blank(grapheme), false),
            '(' | ')' | 'b' => self.pair(at, '(', ')', inner),
            '[' | ']' => self.pair(at, '[', ']', inner),
            '{' | '}' | 'B' => self.pair(at, '{', '}', inner),
            '<' | '>' => self.pair(at, '<', '>', inner),
            '"' | '\'' | '`' => self.quoted(at, key, inner),
            _ => None,
        }
    }

    /// A word or, at white space, the blanks (`He`). It looks at the cursor's line, with the line
    /// break before it, unless an around object starts on white space: then at the whole text.
    /// Around takes the blanks after the word, or else those before it on its line; around
    /// blanks takes the word after them.
    fn word_object(
        &self,
        at: usize,
        inner: bool,
        is_word: &dyn Fn(&[char]) -> bool,
        whole: bool,
    ) -> Option<Range<usize>> {
        let chars = self.chars;
        let len = chars.len();
        let by_line = !whole && at < len && !chars.contains(&'\r');
        let (from, to) = match by_line {
            true => (
                chars[..at].iter().rposition(|c| *c == '\n').unwrap_or(0),
                chars[at..]
                    .iter()
                    .position(|c| *c == '\n')
                    .map_or(len, |n| at + n + 1),
            ),
            false => (0, len),
        };
        let mut starts = Vec::new();
        let mut start = from;
        while start < to {
            starts.push(start);
            start = self.next(start);
        }
        let count = starts.len();
        if count == 0 {
            return None;
        }
        let bound = |x: usize| starts.get(x).copied().unwrap_or(to);
        let grapheme = |x: usize| match x < count {
            true => &chars[starts[x]..bound(x + 1)],
            false => &[][..],
        };
        let spaced = |x: usize| grapheme(x) != ['\n'] && blank(grapheme(x));
        let worded = |x: usize| is_word(grapheme(x));
        let marked = |x: usize| punctuation(grapheme(x));
        let spacing = |x: usize| blank(grapheme(x));
        let g = (0..count)
            .find(|&x| at >= starts[x] && at < bound(x + 1))
            .unwrap_or(count - 1);
        let (mut first, mut last) = (g, g);
        if worded(g) {
            while first > 0 && worded(first - 1) {
                first -= 1;
            }
            while last < count && worded(last) {
                last += 1;
            }
        } else if spacing(g) {
            if !inner && to - from < len {
                return self.word_object(at, inner, is_word, true);
            }
            let past = at >= len;
            let over: &dyn Fn(usize) -> bool = match inner && !past {
                true => &spaced,
                false => &spacing,
            };
            while last < count && over(last) {
                last += 1;
            }
            let ran_out = !inner && last == count;
            let run: &dyn Fn(usize) -> bool = match worded(last) {
                true => &worded,
                false => &marked,
            };
            let next_word = !inner
                && spaced(g)
                && !chars[at.min(bound(last))..bound(last)]
                    .windows(2)
                    .any(|pair| pair == ['\n', '\n']);
            while next_word && last < count && run(last) && !placeholder_at(chars, bound(last)) {
                last += 1;
            }
            let back: &dyn Fn(usize) -> bool = match past || ran_out {
                true => &spacing,
                false => &spaced,
            };
            while first > 0 && back(first - 1) {
                first -= 1;
            }
            return Some(bound(first)..bound(last));
        } else if marked(g) {
            while first > 0 && marked(first - 1) {
                first -= 1;
            }
            while last < count && marked(last) {
                last += 1;
            }
        }
        if !inner {
            if last < count && spaced(last) {
                while last < count && spaced(last) {
                    last += 1;
                }
            } else {
                let mut x = first;
                while x > 0 && spaced(x - 1) {
                    x -= 1;
                }
                if x > 0 && grapheme(x - 1) != ['\n'] {
                    first = x;
                }
            }
        }
        Some(bound(first)..bound(last))
    }

    /// The pair of `open` and `close` around `at`, nested pairs counted, across lines (`dn`). A
    /// closing character under the cursor closes the pair it ends.
    fn pair(&self, at: usize, open: char, close: char, inner: bool) -> Option<Range<usize>> {
        let chars = self.chars;
        let mut depth = 0;
        let mut start = None;
        for index in (0..=at).rev() {
            match chars.get(index) {
                Some(c) if *c == close && index != at => depth += 1,
                Some(c) if *c == open => {
                    if depth == 0 {
                        start = Some(index);
                        break;
                    }
                    depth -= 1;
                }
                _ => {}
            }
        }
        let start = start?;
        depth = 0;
        let mut end = None;
        for (index, c) in chars.iter().enumerate().skip(start + 1) {
            if *c == open {
                depth += 1;
            } else if *c == close {
                if depth == 0 {
                    end = Some(index);
                    break;
                }
                depth -= 1;
            }
        }
        let end = end?;
        Some(match inner {
            true => start + 1..end,
            false => start..end + 1,
        })
    }

    /// The quotes around `at` on its line (`cn`). Around takes the blanks after the closing quote,
    /// or else those before the opening one.
    fn quoted(&self, at: usize, quote: char, inner: bool) -> Option<Range<usize>> {
        let start = self.line_start(at);
        let line = &self.chars[start..self.line_end(at)];
        let column = at - start;
        let (open, close) = quote_pair(line, column, quote, true)
            .or_else(|| quote_pair(line, column, quote, false))?;
        if inner {
            return Some(start + open + 1..start + close);
        }
        let blanks = |c: &&char| matches!(c, ' ' | '\t');
        let after = line[close + 1..].iter().take_while(blanks).count();
        let before = match after {
            0 => line[..open].iter().rev().take_while(blanks).count(),
            _ => 0,
        };
        Some(start + open - before..start + close + 1 + after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects_select_their_ranges() {
        // (draft, cursor, object key, inner, range) worked out from chunk-d3cxpte3.js `He`,
        // `dn`, `cn` and `pt`.
        type Case = (&'static str, usize, char, bool, Option<Range<usize>>);
        let cases: &[Case] = &[
            // A word, its trailing blanks, or its leading ones at a line's end.
            ("one two  three", 4, 'w', true, Some(4..7)),
            ("one two  three", 4, 'w', false, Some(4..9)),
            ("one two", 4, 'w', false, Some(3..7)),
            ("one .four", 4, 'w', false, Some(3..5)),
            ("ab\ncd", 3, 'w', false, Some(3..5)),
            // Blanks, and the word after them around.
            ("ab   cd", 2, 'w', true, Some(2..5)),
            ("ab   cd", 2, 'w', false, Some(2..7)),
            // Around blanks crosses the line break into the next line's word.
            ("ab  \ncd", 2, 'w', false, Some(2..7)),
            ("ab  \ncd", 2, 'w', true, Some(2..4)),
            ("", 0, 'w', true, None),
            ("foo.bar baz", 2, 'W', true, Some(0..7)),
            ("foo.bar baz", 2, 'W', false, Some(0..8)),
            // Brackets: the pair around the cursor, nested, on either delimiter, across lines.
            ("x (a)", 0, '(', true, None),
            ("x (a)", 3, '(', true, Some(3..4)),
            ("x (a)", 3, ')', false, Some(2..5)),
            ("(a (b) c)", 4, 'b', true, Some(4..5)),
            ("(a (b) c)", 4, '(', false, Some(3..6)),
            ("(a (b) c)", 5, '(', true, Some(4..5)),
            ("(a (b) c)", 1, '(', true, Some(1..8)),
            ("(a (b) c)", 3, ')', true, Some(4..5)),
            ("(abc", 2, '(', true, None),
            ("{\n a\n}", 3, '{', true, Some(1..5)),
            ("{\n a\n}", 3, 'B', false, Some(0..6)),
            ("[a]", 1, ']', true, Some(1..2)),
            ("a<b>", 2, '>', true, Some(2..3)),
            ("a<b>", 2, '<', false, Some(1..4)),
            ("()", 0, '(', true, Some(1..1)),
            ("()", 1, ')', false, Some(0..2)),
            // Quotes pair on the cursor's line, take trailing blanks or else leading ones.
            ("say \"hi\" x", 5, '"', true, Some(5..7)),
            ("say \"hi\" x", 5, '"', false, Some(4..9)),
            ("x \"hi\"", 3, '"', false, Some(1..6)),
            ("a \"b\"", 0, '"', true, None),
            ("\"a\" x \"b\"", 4, '"', true, None),
            ("\"a \\\" b\"", 6, '"', true, Some(1..7)),
            ("\"ab\"", 3, '"', true, Some(1..3)),
            ("\"a\nb\"", 1, '"', true, None),
            ("x 'y' z", 3, '\'', false, Some(2..6)),
            ("x `y`", 3, '`', false, Some(1..5)),
        ];
        for (draft, at, key, inner, range) in cases {
            let chars: Vec<char> = draft.chars().collect();
            assert_eq!(
                Text::new(&chars).object(*key, *inner, *at),
                *range,
                "{draft:?} at {at} {}{key}",
                if *inner { 'i' } else { 'a' }
            );
        }
    }

    #[test]
    fn the_object_and_scope_keys_follow_je_and_ze() {
        for key in "wW\"'`()b[]{}B<>".chars() {
            assert!(OBJECTS.contains(key), "{key}");
        }
        for key in "pstxhjkl0$%".chars() {
            assert!(!OBJECTS.contains(key), "{key}");
        }
        assert_eq!(scope('i'), Some(true));
        assert_eq!(scope('a'), Some(false));
        assert_eq!(scope('o'), None);
    }
}
