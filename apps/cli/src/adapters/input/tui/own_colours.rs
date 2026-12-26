//! The colours a text brings itself: a command's output, the rows of a file change and a reply hold
//! colour sequences (SGR) of their own, and the cells after one take its attributes
//! (f02-terminal-interaction R6 and R13; tests/fixtures/terminal/own-colours-120x40.json;
//! chunk-vsw7kzfy.js `Wyd`).
//!
//! No sequence reaches the terminal: the text is filtered and laid out without them
//! ([`super::printable`]). A second copy of it, in which a mark stands where each sequence stood,
//! goes through the same layout for one answer only: which cells of the text's rows take which
//! style ([`runs`]). A mark is made of C1 control characters, which no filtered text holds and
//! which take no cell. A row that the copy has in another way stays plain, as where a sequence
//! before a sign of Markdown hides the sign there; the rows after it take their colours again.

use std::ops::Range;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use unicode_segmentation::UnicodeSegmentation;

use super::highlight::edit;
use super::markdown::{Mark, Marked};
use super::theme::{self, Level};
use super::wrap;

/// The parameters of a sequence follow, up to [`END`].
const START: char = '\u{80}';
const END: char = '\u{81}';
/// What stands before this on its row is the layout's, not the text's: a list's marker, a bar.
pub(super) const EDGE: char = '\u{82}';
/// As [`EDGE`], where a text of its own starts, which no colour of the one before it goes on into.
pub(super) const FRESH: char = '\u{83}';
/// The characters of a sequence's parameters, which its mark holds as U+0090 and up.
const PARAMETERS: &str = "0123456789;:";
/// The sequence has a character between its parameters and its `m`.
const ODD: char = '\u{9c}';

/// Whether `c` is a part of a mark.
pub(super) fn is_mark(c: char) -> bool {
    matches!(c, START | END | EDGE | FRESH | '\u{90}'..=ODD)
}

/// Whether `text` holds a mark.
pub(super) fn held(text: &str) -> bool {
    text.contains(is_mark)
}

/// Whether `text` is empty but for its marks.
pub(super) fn empty(text: &str) -> bool {
    text.chars().all(is_mark)
}

/// Adds the mark of the colour sequence `sequence`, from its introducer to its `m`, to `out`. Any
/// other sequence colours nothing, a private one (`ESC [ > … m`) among them.
pub(super) fn mark(sequence: &str, out: &mut String) {
    let body = sequence.strip_prefix("\x1b[");
    let body = body.or_else(|| sequence.strip_prefix('\u{9b}'));
    let Some(body) = body.and_then(|body| body.strip_suffix('m')) else {
        return;
    };
    let parameters = body.trim_end_matches(|c| (' '..='/').contains(&c));
    let marks: Option<String> = parameters
        .chars()
        .map(|c| char::from_u32(0x90 + PARAMETERS.find(c)? as u32))
        .collect();
    let Some(marks) = marks else { return };
    out.push(START);
    out.push_str(&marks);
    if parameters.len() < body.len() {
        out.push(ODD);
    }
    out.push(END);
}

/// The rows `wrap` breaks `line` into, with the marks of `line` before the characters they stood
/// before. `wrap` is given the text alone.
pub(super) fn through(line: &str, wrap: impl FnOnce(&str) -> Vec<String>) -> Vec<String> {
    if !held(line) {
        return wrap(line);
    }
    let mut text = String::with_capacity(line.len());
    let mut marks = Vec::new();
    for c in line.chars() {
        match is_mark(c) {
            true => marks.push((text.len(), c)),
            false => text.push(c),
        }
    }
    let mut rows = wrap(&text);
    let left_out = wrap::left_out(&text, &rows);
    let mut marks = marks.into_iter().peekable();
    let mut at = 0;
    for (row, left_out) in rows.iter_mut().zip(left_out) {
        at += left_out;
        for c in std::mem::take(row).chars() {
            while let Some((_, mark)) = marks.next_if(|(before, _)| *before <= at) {
                row.push(mark);
            }
            row.push(c);
            at += c.len_utf8();
        }
    }
    if let Some(last) = rows.last_mut() {
        last.extend(marks.map(|(_, mark)| mark));
    }
    rows
}

/// Whose text it is, which says how far a sequence reaches and how it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// A command's output: from its first row to its last. The parameter `4` draws no underline
    /// (chunk-18e76bzb.js `d`).
    Output,
    /// A Write's rows, each on its own.
    File,
    /// An Edit's rows, each on its own, whose text goes to the terminal by the comparator's diff
    /// renderer: it draws a blink, and its reset takes the row's own colours too.
    Diff,
    /// A reply, from one [`FRESH`] mark to the next.
    Reply,
}

/// How the `rows` of a file change read their colours, none for a notebook's.
pub(super) fn change(rows: &[String]) -> Option<Kind> {
    let header = rows.get(1)?;
    if edit::result_header(header) {
        return Some(Kind::Diff);
    }
    let wrote = header.strip_prefix("  ⎿ \u{a0}")?.starts_with("Wrote ");
    wrote.then_some(Kind::File)
}

/// The cells from the first column to before the second in a style, over what the shell draws.
pub(super) type Run = (usize, usize, Style);

/// The cells a result's rows start at.
const INDENT: &str = "     ";

/// The own colours of each of the `plain` rows of a text, from the same row of its `marked` copy,
/// as a terminal of colour `level` shows them. `base` are the marks of the plain rows, which only
/// a reply has.
pub(super) fn runs(
    kind: Kind,
    marked: &[String],
    plain: &[String],
    base: &[Vec<Marked>],
    level: Level,
) -> Vec<Vec<Run>> {
    let bare = |row: &String| row.chars().filter(|c| !is_mark(*c)).collect::<String>();
    let copy: Vec<String> = marked.iter().map(bare).collect();
    let copy: Vec<&str> = copy.iter().map(|row| row.trim_end()).collect();
    let text: Vec<&str> = plain.iter().map(|row| row.trim_end()).collect();
    let mut runs = vec![Vec::new(); plain.len()];
    let mut pen = Pen::default();
    let mut read = 0;
    for (copy_end, end, length) in same_rows(&copy, &text) {
        // A colour that starts on a row the text has in another way goes on below it.
        for row in &marked[read..copy_end - length] {
            pen.row(kind, row, &[], level);
        }
        for back in (1..=length).rev() {
            let index = end - back;
            let base = base.get(index).map_or(&[][..], Vec::as_slice);
            runs[index] = pen.row(kind, &marked[copy_end - back], base, level);
        }
        read = copy_end;
    }
    runs
}

/// The rows a text shares with its copy, as [`edit::matches`] gives them; of a long text that the
/// copy has in another way those above the first difference, because the time of the comparison
/// grows with the square of the rows.
fn same_rows(copy: &[&str], text: &[&str]) -> Vec<(usize, usize, usize)> {
    const COMPARED: usize = 1_000;
    if copy.len().max(text.len()) <= COMPARED {
        return edit::matches(copy, text);
    }
    let pairs = copy.iter().zip(text);
    let same = pairs.take_while(|(copy, text)| copy == text).count();
    vec![(same, same, same)]
}

/// Draws the `runs` of the text on row `y` of `area` over it, but on the columns `covered`.
pub(super) fn paint(buf: &mut Buffer, area: Rect, y: u16, runs: &[Run], covered: Range<usize>) {
    for &(from, to, style) in runs {
        for x in (from..to).filter(|x| !covered.contains(x)) {
            let Some(x) = u16::try_from(x).ok().filter(|x| *x < area.width) else {
                break;
            };
            buf[(area.x + x, area.y + y)].set_style(style);
        }
    }
}

/// The attributes the sequences read so far give. A colour of none is the row's own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Pen {
    fg: Option<Color>,
    bg: Option<Color>,
    bold: bool,
    dim: bool,
    italic: bool,
    underlined: bool,
    blink: bool,
    inverse: bool,
    struck: bool,
}

/// A parameter: its number, and the numbers that colons join to it.
struct Parameter {
    number: Option<u32>,
    joined: Option<Vec<u32>>,
}

fn parameters(text: &str) -> Vec<Parameter> {
    let number = |digits: &str| match digits {
        "" => None,
        // Longer than any code: it stands for one there is not.
        digits => Some(digits.parse().unwrap_or(u32::MAX)),
    };
    text.split(';')
        .map(|part| {
            let mut numbers = part.split(':').map(number);
            Parameter {
                number: numbers.next().flatten(),
                joined: part.contains(':').then(|| numbers.flatten().collect()),
            }
        })
        .collect()
}

/// `text` without the parameter `4`, but where it is a part of a colour; none when nothing is left.
fn without_underline(text: &str) -> Option<String> {
    let parts: Vec<&str> = text.split(';').collect();
    let mut kept: Vec<&str> = Vec::new();
    let mut at = 0;
    while let Some(part) = parts.get(at) {
        let taken = match (*part, parts.get(at + 1)) {
            ("38" | "48" | "58", Some(&"5")) => 3,
            ("38" | "48" | "58", Some(&"2")) => 5,
            _ => 1,
        };
        if *part != "4" {
            kept.extend(parts.iter().skip(at).take(taken));
        }
        at += taken;
    }
    (!kept.is_empty()).then(|| kept.join(";"))
}

/// The colour that the parameter `at` starts, 38 or 48, and how many parameters it takes. The
/// colour is none when it is cut off, and the terminal's own for a number past 255.
fn extended(parameters: &[Parameter], at: usize) -> (Option<Color>, usize) {
    let channel = |number: u32| u8::try_from(number).ok();
    let indexed = |index: u32| channel(index).map_or(Color::Reset, Color::Indexed);
    let rgb = |r, g, b| match (channel(r), channel(g), channel(b)) {
        (Some(r), Some(g), Some(b)) => Color::Rgb(r, g, b),
        _ => Color::Reset,
    };
    if let Some(joined) = &parameters[at].joined {
        let colour = match joined[..] {
            [5, index, ..] => Some(indexed(index)),
            // After the 2 a colour space may stand.
            [2, _, r, g, b, ..] | [2, r, g, b] => Some(rgb(r, g, b)),
            _ => None,
        };
        return (colour, 1);
    }
    let number = |offset| {
        let parameter: Option<&Parameter> = parameters.get(at + offset);
        parameter.and_then(|parameter| parameter.number)
    };
    match number(1) {
        Some(5) => (number(2).map(indexed), 3),
        Some(2) => match (number(2), number(3), number(4)) {
            (Some(r), Some(g), Some(b)) => (Some(rgb(r, g, b)), 5),
            _ => (None, 5),
        },
        _ => (None, 1),
    }
}

impl Pen {
    /// Reads `row` and gives the runs of its cells.
    fn row(&mut self, kind: Kind, row: &str, base: &[Marked], level: Level) -> Vec<Run> {
        let first = match kind {
            // The row that starts a result, and any that is no result's, has the glyph or the text
            // of another there.
            Kind::Output if !row.starts_with(INDENT) => {
                *self = Pen::default();
                INDENT.len()
            }
            Kind::Output => INDENT.len(),
            Kind::File | Kind::Diff => {
                *self = Pen::default();
                0
            }
            Kind::Reply => 0,
        };
        let mut runs: Vec<Run> = Vec::new();
        let mut column = 0;
        let mut sequence = String::new();
        let mut coloured = None;
        for grapheme in row.graphemes(true) {
            match grapheme.chars().next() {
                Some(START) => sequence.clear(),
                Some(END) => self.read(kind, &sequence, coloured.is_some()),
                Some(EDGE) => runs.clear(),
                Some(FRESH) => {
                    *self = Pen::default();
                    runs.clear();
                }
                Some(ODD) => sequence.push(' '),
                Some(c @ '\u{90}'..=ODD) => {
                    let index = c as usize - 0x90;
                    sequence.push_str(&PARAMETERS[index..=index]);
                }
                _ => {
                    // The shell's colour of a code span or a token starts and ends as sequences of
                    // the comparator's do.
                    let shell = base.iter().find(|(from, to, mark)| {
                        (*from..*to).contains(&column) && has_colour(mark)
                    });
                    let shell = shell.map(|(from, ..)| *from);
                    if shell != coloured {
                        self.fg = None;
                        coloured = shell;
                    }
                    let end = column + wrap::cells(grapheme);
                    let style = self.style(kind, level);
                    if column >= first && end > column && style != Style::new() {
                        match runs.last_mut() {
                            Some((_, to, last)) if *to == column && *last == style => *to = end,
                            _ => runs.push((column, end, style)),
                        }
                    }
                    column = end;
                }
            }
        }
        runs
    }

    /// Reads the parameters `text` of a sequence. `coloured` when the shell colours the text here.
    fn read(&mut self, kind: Kind, text: &str, coloured: bool) {
        let numbers = text.trim_end();
        let kept;
        let numbers = if kind == Kind::Output && numbers == text && !text.contains(':') {
            let Some(left) = without_underline(text) else {
                return;
            };
            kept = left;
            &kept
        } else {
            numbers
        };
        let parameters = parameters(numbers);
        let diff = kind == Kind::Diff;
        // The diff renderer reads no more than these forms.
        if diff
            && (numbers != text
                || parameters.len() > 32
                || parameters
                    .iter()
                    .any(|p| p.joined.is_some() || p.number.is_some_and(|n| n > 255)))
        {
            return;
        }
        // Where the shell drew a colour of its own, the text's reset leaves the terminal's.
        let reset = (diff || coloured).then_some(Color::Reset);
        let bare = diff.then_some(Color::Reset);
        let mut at = 0;
        while let Some(parameter) = parameters.get(at) {
            let mut taken = 1;
            match parameter.number.unwrap_or(0) {
                0 => {
                    *self = Pen {
                        fg: reset,
                        bg: bare,
                        ..Pen::default()
                    }
                }
                1 => self.bold = true,
                2 => self.dim = true,
                3 => self.italic = true,
                4 => self.underlined = parameter.joined.as_deref() != Some(&[0]),
                5 | 6 => self.blink = true,
                7 => self.inverse = true,
                9 => self.struck = true,
                21 => self.underlined = true,
                22 => (self.bold, self.dim) = (false, false),
                23 => self.italic = false,
                24 => self.underlined = false,
                25 => self.blink = false,
                27 => self.inverse = false,
                29 => self.struck = false,
                code @ 30..=37 => self.fg = Some(Color::Indexed((code - 30) as u8)),
                39 => self.fg = reset,
                code @ 40..=47 => self.bg = Some(Color::Indexed((code - 40) as u8)),
                49 => self.bg = bare,
                code @ 90..=97 => self.fg = Some(Color::Indexed((code - 90 + 8) as u8)),
                code @ 100..=107 => self.bg = Some(Color::Indexed((code - 100 + 8) as u8)),
                code @ (38 | 48 | 58) => {
                    let (colour, length) = extended(&parameters, at);
                    // The diff renderer knows no underline colour, and reads on after a 38 or a 48
                    // whose colour is cut off.
                    let known = !diff || colour.is_some() && code != 58;
                    taken = if known { length } else { 1 };
                    match (code, colour) {
                        (38, Some(colour)) => self.fg = Some(colour),
                        (48, Some(colour)) => self.bg = Some(colour),
                        _ => {}
                    }
                }
                // Hidden text, an overline and what no terminal has.
                _ => {}
            }
            at += taken;
        }
    }

    fn style(&self, kind: Kind, level: Level) -> Style {
        let diff = kind == Kind::Diff;
        let mut style = Style::new();
        if self.inverse {
            style = style.add_modifier(Modifier::REVERSED);
        }
        // An Edit's rows have their colours without a colour level too.
        if level == Level::None && !diff {
            return style;
        }
        for (held, modifier) in [
            (self.bold && (diff || !self.dim), Modifier::BOLD),
            (self.dim, Modifier::DIM),
            (self.italic, Modifier::ITALIC),
            (self.underlined, Modifier::UNDERLINED),
            (self.blink && diff, Modifier::SLOW_BLINK),
            (self.struck, Modifier::CROSSED_OUT),
        ] {
            if held {
                style = style.add_modifier(modifier);
            }
        }
        let shown = |colour: Color| match (colour, level) {
            (_, Level::TrueColour) => colour,
            (Color::Rgb(r, g, b), _) if diff => Color::Indexed(edit::quantised(r, g, b)),
            _ => theme::palette_256(colour),
        };
        style.fg = self.fg.map(shown);
        style.bg = self.bg.map(shown);
        style
    }
}

/// Whether the shell draws text with `mark` in a colour.
fn has_colour(mark: &Mark) -> bool {
    match mark {
        Mark::Code => true,
        Mark::Syntax(style) => style.fg.is_some(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marked(text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find('\x1b') {
            out.push_str(&rest[..at]);
            let end = at + rest[at..].find('m').unwrap() + 1;
            mark(&rest[at..end], &mut out);
            rest = &rest[end..];
        }
        out + rest
    }

    /// The runs of the one row `text` of `kind`, as `from-to style`.
    fn read(kind: Kind, text: &str) -> Vec<Run> {
        let row = marked(text);
        let plain: String = row.chars().filter(|c| !is_mark(*c)).collect();
        runs(kind, &[row], &[plain], &[], Level::TrueColour).remove(0)
    }

    #[test]
    fn a_mark_takes_no_cell_and_holds_the_parameters_alone() {
        let row = marked("a\x1b[38;5;1mb\x1b[>4mc\x1b[?25md");
        assert_eq!(
            row.chars().filter(|c| !is_mark(*c)).collect::<String>(),
            "abcd"
        );
        assert_eq!(wrap::cells(&row), 4);
        assert_eq!(row.matches(START).count(), 1, "{row:?}");
        assert!(held(&row) && !held("abcd") && empty(&marked("\x1b[m")));
    }

    #[test]
    fn a_wrap_breaks_the_text_as_it_does_without_marks() {
        for (text, width) in [
            ("one \x1b[31mtwo three\x1b[0m four", 5),
            ("abcde\x1b[31m fg", 5),
            ("abcde \x1b[31mfg", 5),
            ("\x1b[31mabcdefghijk\x1b[0m l", 4),
            ("ab\x1b[31m\u{6f22}\u{5b57}\x1b[0m", 3),
            ("\x1b[31m\x1b[0m", 5),
        ] {
            let row = marked(text);
            let plain: String = row.chars().filter(|c| !is_mark(*c)).collect();
            for wrap in [wrap::hard, wrap::kept, wrap::graphemes] {
                let rows = wrap(&row, width);
                let shown = |row: &String| row.chars().filter(|c| !is_mark(*c)).collect::<String>();
                assert_eq!(
                    rows.iter().map(shown).collect::<Vec<_>>(),
                    wrap(&plain, width),
                    "{text:?}"
                );
                let marks = |text: &str| text.chars().filter(|c| is_mark(*c)).collect::<String>();
                assert_eq!(marks(&rows.concat()), marks(&row), "{text:?}");
            }
        }
    }

    /// own-colours-120x40.json, e01 to e08, and the forms no terminal reads.
    #[test]
    fn sequences_are_read_as_recorded() {
        let red = Style::new().fg(Color::Indexed(1));
        let green = Style::new().fg(Color::Rgb(10, 200, 30));
        let hundred = format!("     \x1b[{}31mX", "0;".repeat(99));
        for (text, style) in [
            (hundred.as_str(), Some(red)),
            ("     \x1b[38:2::10:200:30mX", Some(green)),
            ("     \x1b[38:2:10:200:30mX", Some(green)),
            ("     \x1b[38:2:1:10:200:30mX", Some(green)),
            (
                "     \x1b[48:5:208mX",
                Some(Style::new().bg(Color::Indexed(208))),
            ),
            (
                "     \x1b[4:3mX",
                Some(Style::new().add_modifier(Modifier::UNDERLINED)),
            ),
            ("     \x1b[4mX", None),
            ("     \x1b[31;4mX", Some(red)),
            ("     \x1b[58;5;1;4mX", None),
            ("     \x1b[38;5mX", None),
            ("     \x1b[38;2;10;20mX", None),
            ("     \x1b[38mX", None),
            ("     \x1b[38;5;300mX", Some(Style::new().fg(Color::Reset))),
            ("     \x1b[999;31mX", Some(red)),
            ("     \x1b[99999999999999999999;31mX", Some(red)),
            ("     \x1b[31 mX", Some(red)),
            ("     \x1b[>31mX", None),
            ("     \x1b[31m\x1b[mX", None),
            ("     \x1b[31m\x1b[4mX", Some(red)),
            (
                "     \x1b[1;2mX",
                Some(Style::new().add_modifier(Modifier::DIM)),
            ),
            ("     \x1b[5;8;53mX", None),
        ] {
            let expected: Vec<Run> = style.map(|style| (5, 6, style)).into_iter().collect();
            assert_eq!(read(Kind::Output, text), expected, "{text:?}");
        }
    }

    /// own-colours-120x40.json, fileedges: the diff renderer reads fewer forms.
    #[test]
    fn an_edits_rows_read_fewer_forms() {
        let bare = Style::new().fg(Color::Reset).bg(Color::Reset);
        let hundred = format!("\x1b[{}31mX", "0;".repeat(99));
        for text in [
            hundred.as_str(),
            "\x1b[48:5:208mX",
            "\x1b[4:3mX",
            "\x1b[999;31mX",
            "\x1b[31 mX",
            "\x1b[38;5;300mX",
        ] {
            assert_eq!(read(Kind::Diff, text), [], "{text:?}");
        }
        let both = Modifier::BOLD | Modifier::DIM;
        assert_eq!(
            read(Kind::Diff, "\x1b[1;2mX\x1b[0mY"),
            [(0, 1, Style::new().add_modifier(both)), (1, 2, bare)]
        );
    }

    /// A colour goes on over the rows of its output and no further, and never onto what stands
    /// before the text.
    #[test]
    fn a_colour_goes_on_to_the_end_of_its_output() {
        let rows = |rows: &[&str]| rows.iter().map(|row| marked(row)).collect::<Vec<_>>();
        let red = Style::new().fg(Color::Indexed(1));
        let shown = rows(&[
            "\u{25cf} Bash(a)",
            "  \u{23bf} \u{a0}\x1b[31mone",
            "     two",
            "\u{25cf} Bash(b)",
            "  \u{23bf} \u{a0}three",
        ]);
        let plain = shown
            .iter()
            .map(|row| row.chars().filter(|c| !is_mark(*c)).collect());
        let plain: Vec<String> = plain.collect();
        assert_eq!(
            runs(Kind::Output, &shown, &plain, &[], Level::TrueColour),
            [vec![], vec![(5, 8, red)], vec![(5, 8, red)], vec![], vec![]]
        );
        // A row of another text stays plain.
        let other = vec!["     other".to_owned(); 5];
        assert_eq!(
            runs(Kind::Output, &shown, &other, &[], Level::TrueColour),
            vec![Vec::new(); 5]
        );
    }

    /// A sequence on a line of its own, or before a sign of Markdown, gives the copy other rows
    /// than the text: each row that both have takes its own colours, and no other row's.
    #[test]
    fn a_row_takes_the_colours_of_its_own_row_of_the_copy() {
        let red = Style::new().fg(Color::Indexed(1));
        let shown = |copy: &[&str], plain: &[&str]| {
            let copy: Vec<String> = copy.iter().map(|row| marked(row)).collect();
            let plain: Vec<String> = plain.iter().map(|row| row.to_string()).collect();
            runs(Kind::Reply, &copy, &plain, &[], Level::TrueColour)
        };
        let x = [vec![], vec![], vec![(0, 1, red)], vec![]];
        for copy in [
            // The copy has a row more, a row less and another row before them.
            &["a", "\x1b[0m", "", "\x1b[31mx\x1b[0m", "x"][..],
            &["a", "\x1b[31mx\x1b[0m", "x"],
            &["# a", "", "\x1b[31mx\x1b[0m", "x"],
        ] {
            assert_eq!(shown(copy, &["a", "", "x", "x"]), x, "{copy:?}");
        }
        // The colour of a row that is not the text's goes on below it.
        assert_eq!(
            shown(&["\x1b[31m| a |", "|---|", "x"], &["a", "x"]),
            [vec![], vec![(0, 1, red)]]
        );
    }

    /// A long text that the copy has in another way keeps the colours above the first difference:
    /// the comparison of all its rows would hold the shell up.
    #[test]
    fn a_long_text_is_compared_up_to_its_first_difference() {
        let red = Style::new().fg(Color::Indexed(1));
        let row = |index: usize, start: &str| format!("{start}{index}");
        let plain: Vec<String> = (0..20_000).map(|index| row(index, "")).collect();
        let mut copy = plain.clone();
        copy[0] = marked("\x1b[31m0");
        let same = runs(Kind::Reply, &copy, &plain, &[], Level::TrueColour);
        assert_eq!(same[19_999], [(0, 5, red)]);
        for (index, copied) in copy.iter_mut().enumerate().skip(10) {
            *copied = row(index, "| ");
        }
        let cut = runs(Kind::Reply, &copy, &plain, &[], Level::TrueColour);
        assert_eq!(cut[9], [(0, 1, red)]);
        assert!(cut[10..].iter().all(Vec::is_empty));
    }
}
