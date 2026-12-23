use std::time::Instant;

use unicode_segmentation::UnicodeSegmentation;

use super::markdown::Mark;
use super::{markdown, selection::MULTI_CLICK, terminal, wrap};
use crate::adapters::input::debug::{self, Level};
use crate::adapters::output::opener;

/// The link a click opens: it waits out the time in which one more click would make it a
/// selection.
pub(super) struct Links {
    pub open: Box<dyn Fn(&str)>,
    /// VS Code's terminal follows links itself, so the shell opens none there: one click would
    /// open a link twice (chunk-6tytccr5.js `YOr`;
    /// fixtures/terminal/url-clicks-120x40.json, vs_reply).
    pub vscode: bool,
    pending: Option<(Instant, String)>,
}

impl Default for Links {
    fn default() -> Self {
        Self {
            open: Box::new(|target| log_failed_start(opener::open(target))),
            vscode: terminal::in_vscode(),
            pending: None,
        }
    }
}

/// A link program that did not start leaves a warning in the debug log, and the shell goes on.
pub(super) fn log_failed_start(opened: Result<(), String>) {
    if let Err(failure) = opened {
        debug::log(Level::Warn, &failure);
    }
}

impl Links {
    pub fn click(&mut self, url: String, now: Instant) {
        if !self.vscode {
            self.pending = Some((now + MULTI_CLICK, url));
        }
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.pending.as_ref().map(|(at, _)| *at)
    }

    pub fn expire(&mut self, now: Instant) {
        if self.deadline().is_some_and(|at| at <= now) {
            if let Some((_, url)) = self.pending.take() {
                (self.open)(&url);
            }
        }
    }
}

/// The OSC 8 target of `column` in a row with `marks`. It goes before the URL the row's text
/// shows (chunk-jejvrp4j.js `getHyperlinkAt`).
pub(super) fn marked(marks: &[markdown::Marked], column: usize) -> Option<String> {
    marks.iter().find_map(|(from, to, mark)| match mark {
        Mark::Link(url) if (*from..*to).contains(&column) => Some(url.to_string()),
        _ => None,
    })
}

/// A URL drawn under a cell: the whole of it, and its first and last columns in the cell's row.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Url {
    pub url: String,
    pub from: usize,
    pub to: usize,
}

/// The URL under `column` of row 0 (chunk-jejvrp4j.js `yx`;
/// fixtures/terminal/double-click-url-120x40.json). `row` gives a row of one text by its offset
/// from that row, with the column its text starts in, or nothing where the wraps do not join it to
/// row 0.
///
/// A URL is in the run of printable ASCII around the cell, without `<`, `>`, `"`, `'`, the
/// backtick and the space, which goes on over a wrap from one row's end to the next one's start.
/// It begins at the run's last `http://`, `https://` or `file://` at or before the cell, ends
/// before the next one, and is trimmed by [`markdown::trim_url`]. One that a `…` cuts is none.
pub(super) fn under<'a>(
    row: impl Fn(isize) -> Option<(&'a str, usize)>,
    column: usize,
) -> Option<Url> {
    let read = |offset: isize| row(offset).map(|(text, start)| (cells(text), start));
    let of_url = |c: &char| c.is_ascii_graphic() && !matches!(c, '<' | '>' | '"' | '\'' | '`');
    let (line, start) = read(0)?;
    if column < start || !line.get(column).is_some_and(of_url) {
        return None;
    }
    let mut lo = column;
    while lo > start && of_url(&line[lo - 1]) {
        lo -= 1;
    }
    let mut hi = column + 1;
    while line.get(hi).is_some_and(of_url) {
        hi += 1;
    }
    let mut text: String = line[lo..hi].iter().collect();
    // Where the cell is in `text`, whose characters take one cell each.
    let mut at = column - lo;
    let (mut reached, mut offset) = (lo == start, 0);
    while reached {
        offset -= 1;
        let Some((above, start)) = read(offset) else {
            break;
        };
        let mut from = above.len();
        while from > start && of_url(&above[from - 1]) {
            from -= 1;
        }
        reached = from == start && from < above.len();
        at += above.len() - from;
        text.insert_str(0, &above[from..].iter().collect::<String>());
    }
    // The cell after the run, in the last row the run reaches.
    let mut after = line.get(hi).copied();
    let (mut reached, mut offset) = (hi == line.len(), 0);
    while reached {
        offset += 1;
        let Some((below, start)) = read(offset) else {
            break;
        };
        let mut to = start;
        while below.get(to).is_some_and(of_url) {
            to += 1;
        }
        if to == start {
            break;
        }
        reached = to == below.len();
        after = below.get(to).copied();
        text.extend(&below[start..to]);
    }
    let (mut from, mut end) = (None, text.len());
    for (colon, _) in text.match_indices("://") {
        let before = &text[..colon];
        let Some(scheme) = ["https", "http", "file"]
            .into_iter()
            .find(|scheme| before.ends_with(scheme))
        else {
            continue;
        };
        let begins = colon - scheme.len();
        if begins > at {
            end = begins;
            break;
        }
        from = Some(begins);
    }
    let from = from?;
    if end == text.len() && after == Some('…') {
        return None;
    }
    let url = markdown::trim_url(&text[from..end]);
    if at >= from + url.len() {
        return None;
    }
    // The URL's part of the clicked row.
    Some(Url {
        url: url.to_owned(),
        from: (column + from).saturating_sub(at).max(lo),
        to: (column + from + url.len() - 1 - at).min(hi - 1),
    })
}

/// The character in each cell of `row`, and `\0` in a cell that holds no character of its own.
fn cells(row: &str) -> Vec<char> {
    let mut cells = Vec::new();
    for grapheme in row.graphemes(true) {
        let mut chars = grapheme.chars();
        let single = chars.next().filter(|_| chars.next().is_none());
        for cell in 0..wrap::cells(grapheme) {
            cells.push(single.filter(|_| cell == 0).unwrap_or('\0'));
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The URL under `column` of `rows[at]`, each with the column its text starts in.
    fn found(rows: &[(&str, usize)], at: usize, column: usize) -> Option<(String, usize, usize)> {
        under(
            |offset| rows.get(at.checked_add_signed(offset)?).copied(),
            column,
        )
        .map(|found| (found.url, found.from, found.to))
    }

    fn one(row: &str, column: usize) -> Option<String> {
        found(&[(row, 0)], 0, column).map(|found| found.0)
    }

    fn url(url: &str, from: usize, to: usize) -> Option<(String, usize, usize)> {
        Some((url.to_owned(), from, to))
    }

    #[test]
    fn it_reads_the_three_schemes_from_any_of_their_cells() {
        for scheme in ["http", "https", "file"] {
            let row = format!("x {scheme}://a.invalid/b y");
            let expected = url(&row[2..row.len() - 2], 2, row.len() - 3);
            for column in [2, row.len() - 3] {
                assert_eq!(found(&[(&row, 0)], 0, column), expected, "{scheme}");
            }
        }
        for row in ["HTTPS://a.invalid", "ftp://a.invalid", "see a.invalid/b"] {
            assert_eq!(one(row, 8), None, "{row}");
        }
    }

    #[test]
    fn it_stops_at_quotes_angles_spaces_and_what_is_not_printable_ascii() {
        for stop in ['<', '>', '"', '\'', '`', ' ', 'é', '界'] {
            let row = format!("http://a.invalid/b{stop}c");
            assert_eq!(
                one(&row, 3).as_deref(),
                Some("http://a.invalid/b"),
                "{stop}"
            );
        }
        // The cells of a wide character before the URL count.
        assert_eq!(
            found(&[("界 http://a.invalid", 0)], 0, 3),
            url("http://a.invalid", 3, 18)
        );
    }

    #[test]
    fn it_drops_trailing_punctuation_and_brackets_without_a_partner() {
        for (row, expected) in [
            ("http://a.invalid/.,;:!?", "http://a.invalid/"),
            ("(http://a.invalid/b)", "http://a.invalid/b"),
            ("http://a.invalid/b_(c)).", "http://a.invalid/b_(c)"),
            ("[{http://a.invalid/[1]{2}}]", "http://a.invalid/[1]{2}"),
        ] {
            let from = row.find('h').unwrap();
            assert_eq!(one(row, from).as_deref(), Some(expected), "{row}");
            // A cell of what was dropped is not on the URL.
            let after = from + expected.len();
            if after < row.len() {
                assert_eq!(one(row, after), None, "{row}");
            }
        }
    }

    #[test]
    fn it_takes_the_last_scheme_at_or_before_the_cell() {
        let row = "(http://a.invalidhttps://b.invalid";
        assert_eq!(found(&[(row, 0)], 0, 16), url("http://a.invalid", 1, 16));
        assert_eq!(found(&[(row, 0)], 0, 17), url("https://b.invalid", 17, 33));
        assert_eq!(one(row, 0), None);
    }

    #[test]
    fn a_url_that_wraps_is_whole_and_takes_its_part_of_the_row() {
        let rows = [
            ("● see http://a.invalid/b.", 2),
            ("  c?d=(", 2),
            ("  e). f", 2),
        ];
        let whole = "http://a.invalid/b.c?d=(e)";
        assert_eq!(found(&rows, 0, 6), url(whole, 6, 24));
        assert_eq!(found(&rows, 1, 3), url(whole, 2, 6));
        assert_eq!(found(&rows, 2, 2), url(whole, 2, 3));
        // The indent under the first row is no cell of the text.
        assert_eq!(found(&rows, 1, 1), None);
        // A row that does not reach its end, or one that starts with a space, joins nothing.
        let apart = [("http://a.invalid/b c", 0), ("d", 0)];
        assert_eq!(found(&apart, 1, 0), None);
        let spaced = [("http://a.invalid/b", 0), (" d", 0)];
        assert_eq!(found(&spaced, 1, 1), None);
    }

    #[test]
    fn a_url_cut_with_an_ellipsis_is_none() {
        assert_eq!(one("$ http://a.invalid/b… (9s)", 4), None);
        let rows = [("http://a.invalid/", 0), ("dd…", 0)];
        assert_eq!(found(&rows, 0, 3), None);
        // Only the URL the ellipsis cuts.
        let row = "http://a.invalidhttp://b…";
        assert_eq!(one(row, 3).as_deref(), Some("http://a.invalid"));
        assert_eq!(one(row, 18), None);
    }

    /// fixtures/terminal/double-click-url-120x40.json, cut and cut_query: the '…' two rows below
    /// the URL's start cuts it. Ryuzi draws a running command's row whole, so these rows are
    /// read here and not replayed.
    #[test]
    fn a_double_click_on_the_recorded_cut_rows_takes_the_word() {
        use super::super::selection::{Selection, View};
        let first = format!(
            "  ⎿  $ sleep 24 # https://example.invalid/cut?x=1&{}",
            "d".repeat(70)
        );
        let second = format!("     {}", "d".repeat(115));
        let third = format!("     {}… (9s)", "d".repeat(69));
        let rows = [
            (first.as_str(), 0),
            (second.as_str(), 5),
            (third.as_str(), 5),
        ];
        let view = View {
            skipped: 0,
            shown: 35,
        };
        for (column, expected) in [(28, "//example.invalid/cut"), (48, "1")] {
            let at = Instant::now();
            let cell = super::super::selection::Cell { row: 9, column };
            let url = found(&rows, 0, column).map(|found| (found.1, found.2));
            let mut selection = Selection::default();
            for _ in 0..2 {
                let row = (first.clone(), 0, url);
                selection.start(cell, view, at, (120, 40), 0, row);
            }
            let (from, to) = selection.range(view).expect("a selection");
            assert_eq!(
                &first.chars().collect::<Vec<_>>()[from.column..=to.column]
                    .iter()
                    .collect::<String>(),
                expected
            );
        }
    }
}
