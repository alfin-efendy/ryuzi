//! Mermaid fences in a reply, drawn in their place as box-drawing text, as the reference draws
//! them with its switch on (R82, R83 and R86; ADR 0090, D28; research/mermaid-fences.md,
//! sections 2 and 3). The fullscreen frame and the classic renderer show a reply's text through
//! [`shown`] once they know the conversation's columns and before its Markdown is drawn; the
//! screen-reader mode reads the original text, and the Session keeps it for the next request.
//!
//! A fence whose drawing declines stays as it was, for the ordinary renderer: an unknown kind, a
//! statement it cannot read, a drawing too wide or too tall and every limit below.

mod canvas;
mod flow;
mod sequence;
mod text;

use std::borrow::Cow;
use std::cell::RefCell;

/// The columns a reply is fitted to when its width is not known (`Ut`).
const COLUMNS: usize = 80;
/// The reply's margin, taken from the columns once, with the fence's indent (`Xt`).
const MARGIN: usize = 2;
/// The longest fence body that is drawn, in UTF-16 units (`Xe`).
const MAX_SOURCE: usize = 20_000;
/// The most rows a drawing may take, its label and delimiters aside (`je`).
const MAX_ROWS: usize = 300;
/// The longest a reply may grow to by its drawings, in UTF-16 units (`qe`).
const MAX_REWRITTEN: usize = 60_000;
/// The most rewritten replies kept (`ye`).
const KEPT_ENTRIES: usize = 32;
/// The most UTF-16 units of keys and results kept (`ye`).
const KEPT_UNITS: usize = 250_000;
/// The longest key and result kept together, in UTF-16 units (`ye`).
const KEPT_ONE: usize = 50_000;

/// A column, a row or a count of them as the canvas counts it.
fn signed(cells: usize) -> isize {
    isize::try_from(cells).unwrap_or(isize::MAX)
}

/// What a fence draws as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Flowchart,
    Sequence,
}

impl Kind {
    /// The kind's name on the drawing's label row, after `mermaid · `.
    fn name(self) -> &'static str {
        match self {
            Kind::Flowchart => "flowchart",
            Kind::Sequence => "sequence diagram",
        }
    }
}

/// Whether `row` is a drawing's label: `mermaid`, alone or with a kind's name after ` · `.
pub(super) fn is_label(row: &str) -> bool {
    row.strip_prefix("mermaid").is_some_and(|rest| {
        rest.is_empty()
            || rest.strip_prefix(" · ").is_some_and(|name| {
                [Kind::Flowchart, Kind::Sequence]
                    .iter()
                    .any(|kind| kind.name() == name)
            })
    })
}

/// A fence's drawing: its kind and its rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Diagram {
    pub(super) kind: Kind,
    pub(super) rows: Vec<String>,
}

/// The kind whose function reads `statements`: the sequence diagram's for the exact header
/// `sequenceDiagram`, the flowchart's for any other. The reference tries the flowchart after a
/// sequence diagram that does not read; a flowchart never reads under that header, so the
/// flowchart's function is not asked then (`xe`).
fn kind(statements: &[String]) -> Kind {
    match statements.first().map(String::as_str) {
        Some("sequenceDiagram") => Kind::Sequence,
        _ => Kind::Flowchart,
    }
}

/// The drawing of a fence's `statements` in `cells` columns: its kind's rows, or `None` when the
/// kind declines (`xe`, after the statements are read).
pub(super) fn diagram(statements: &[String], cells: usize) -> Option<Diagram> {
    let kind = kind(statements);
    let rows = match kind {
        Kind::Flowchart => flow::diagram(statements, cells),
        Kind::Sequence => sequence::diagram(statements, cells),
    }?;
    Some(Diagram { kind, rows })
}

/// A fence body's statements (`$e`): each line trimmed and split at semicolons outside double
/// quotes and brackets, parentheses and braces, the parts trimmed and the empty ones dropped. A
/// line of exactly `%%` is skipped; any other line that starts with `%%` fails the fence.
fn statements(body: &str) -> Option<Vec<String>> {
    let mut statements = Vec::new();
    for line in body.split('\n') {
        let line = text::trim(line);
        if line.starts_with("%%") {
            if line != "%%" {
                return None;
            }
            continue;
        }
        let (mut depth, mut quoted, mut from) = (0_usize, false, 0);
        for (at, c) in line.char_indices() {
            match c {
                '"' => quoted = !quoted,
                '[' | '(' | '{' if !quoted => depth += 1,
                ']' | ')' | '}' if !quoted => depth = depth.saturating_sub(1),
                ';' if !quoted && depth == 0 => {
                    statements.push(text::trim(&line[from..at]).to_owned());
                    from = at + 1;
                }
                _ => {}
            }
        }
        statements.push(text::trim(&line[from..]).to_owned());
    }
    statements.retain(|statement| !statement.is_empty());
    Some(statements)
}

/// A drawing of a fence's statements in the cells offered: [`diagram`], or a test's drawing.
type Draw<'a> = &'a dyn Fn(&[String], usize) -> Option<Diagram>;

/// Draws the fence `body` in `cells` columns with `draw` (`xe`): `None` for a body longer than
/// [`MAX_SOURCE`] units, statements that do not read or hold a scalar of undefined width, a
/// declined drawing or one of more than [`MAX_ROWS`] rows.
fn render(body: &str, cells: usize, draw: Draw) -> Option<Diagram> {
    if text::units(body) > MAX_SOURCE {
        return None;
    }
    let statements = statements(body)?;
    if !statements
        .iter()
        .all(|statement| text::measurable(statement))
    {
        return None;
    }
    draw(&statements, cells).filter(|diagram| diagram.rows.len() <= MAX_ROWS)
}

/// A line that opens a fence (`Wt`): up to three spaces, at least three backticks or tildes, and
/// the rest of the line, its info string untrimmed.
fn opener(line: &str) -> Option<(&str, &str, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let mark = rest.chars().next().filter(|&c| c == '`' || c == '~')?;
    let run = rest.len() - rest.trim_start_matches(mark).len();
    (run >= 3).then(|| (&line[..indent], &rest[..run], &rest[run..]))
}

/// The marker of a line that may close a fence (`vt`): up to three spaces and at least three
/// backticks or tildes, then only spaces, tabs and carriage returns.
fn closer(line: &str) -> Option<&str> {
    opener(line)
        .filter(|(_, _, rest)| rest.chars().all(|c| matches!(c, ' ' | '\t' | '\r')))
        .map(|(_, marker, _)| marker)
}

/// A line's cost in the rewritten reply: its UTF-16 units and its line end (`Ue`).
fn cost(lines: &[impl AsRef<str>]) -> usize {
    lines
        .iter()
        .map(|line| text::units(line.as_ref()) + 1)
        .sum()
}

/// A fence open while the reply's lines are read.
struct Open<'a> {
    indent: &'a str,
    marker: &'a str,
    info: &'a str,
    /// The index of its opening line.
    line: usize,
}

/// `text` with each closed fence whose whole info string is `mermaid`, in any case, replaced by
/// its drawing in `columns` columns from `draw` (`Fe`). One fence of any language is open at a
/// time and nothing nests. The drawing is offered the columns less the margin and the opener's
/// indent, its body with that indent taken from the lines that start with it. It is fenced in one
/// backtick more than its longest run (three at least) after the `mermaid · <kind>` label, every
/// line after the indent. A drawing that would grow the reply past [`MAX_REWRITTEN`] units keeps
/// its fence; one that does not grow it is always drawn. Every other line stays as it was.
fn rewrite(text: &str, columns: usize, draw: Draw) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut shown: Vec<Cow<str>> = Vec::with_capacity(lines.len());
    let mut open: Option<Open> = None;
    let mut length = text::units(text);
    for (at, &line) in lines.iter().enumerate() {
        shown.push(Cow::Borrowed(line));
        let Some(fence) = &open else {
            open = opener(line)
                .filter(|(_, marker, info)| !(marker.starts_with('`') && info.contains('`')))
                .map(|(indent, marker, info)| Open {
                    indent,
                    marker,
                    info: text::trim(info),
                    line: at,
                });
            continue;
        };
        let closes = closer(line).is_some_and(|marker| {
            marker.starts_with(&fence.marker[..1]) && marker.len() >= fence.marker.len()
        });
        if !closes {
            continue;
        }
        let Some(fence) = open.take() else { continue };
        if fence.info.to_lowercase() != "mermaid" {
            continue;
        }
        let body = lines[fence.line + 1..at]
            .iter()
            .map(|&line| line.strip_prefix(fence.indent).unwrap_or(line))
            .collect::<Vec<_>>()
            .join("\n");
        let cells = columns.saturating_sub(MARGIN + fence.indent.len());
        let Some(diagram) = render(&body, cells, draw) else {
            continue;
        };
        let longest = diagram
            .rows
            .iter()
            .flat_map(|row| row.split(|c| c != '`').map(str::len))
            .max()
            .unwrap_or(0);
        let ticks = "`".repeat(longest.max(2) + 1);
        let indent = fence.indent;
        let mut block = vec![format!("{indent}{ticks}mermaid · {}", diagram.kind.name())];
        block.extend(diagram.rows.iter().map(|row| format!("{indent}{row}")));
        block.push(format!("{indent}{ticks}"));
        let replaced = shown.len() - (at - fence.line + 1);
        let (grown, shrunk) = (cost(&block), cost(&shown[replaced..]));
        if grown > shrunk && length + (grown - shrunk) > MAX_REWRITTEN {
            continue;
        }
        length = length + grown - shrunk;
        shown.truncate(replaced);
        shown.extend(block.into_iter().map(Cow::Owned));
    }
    shown.join("\n")
}

/// Whether a line of `text` opens a fence of `mermaid` (`jt`), its lines ended as JavaScript ends
/// them in a multiline pattern; a reply without one is shown as it is and not kept.
fn mentions_mermaid(text: &str) -> bool {
    text.split(['\n', '\r', '\u{2028}', '\u{2029}'])
        .any(|line| {
            opener(line).is_some_and(|(_, _, info)| {
                info.trim_matches([' ', '\t'])
                    .eq_ignore_ascii_case("mermaid")
            })
        })
}

/// Rewritten replies by their key, the oldest first (`ye`).
#[derive(Debug, Default)]
struct Kept {
    /// Each key, its result and their UTF-16 units together.
    entries: Vec<(String, String, usize)>,
}

impl Kept {
    /// The result kept for `key`.
    fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(kept, ..)| kept == key)
            .map(|(_, result, _)| result.as_str())
    }

    /// Keeps `result` for `key` as the newest entry, dropping what was kept for it: nothing when
    /// the two pass [`KEPT_ONE`] units together; then the oldest entries go until at most
    /// [`KEPT_ENTRIES`] of at most [`KEPT_UNITS`] units are left.
    fn keep(&mut self, key: String, result: String) {
        self.entries.retain(|(kept, ..)| *kept != key);
        let units = text::units(&key) + text::units(&result);
        if units > KEPT_ONE {
            return;
        }
        self.entries.push((key, result, units));
        let mut total: usize = self.entries.iter().map(|(.., units)| units).sum();
        while self.entries.len() > KEPT_ENTRIES || total > KEPT_UNITS {
            let (.., units) = self.entries.remove(0);
            total -= units;
        }
    }
}

thread_local! {
    // Each shell renders on its own thread.
    static KEPT: RefCell<Kept> = RefCell::new(Kept::default());
}

/// The drawing of a fence's statements: [`diagram`], or the drawing a test supplies.
fn drawing(statements: &[String], cells: usize) -> Option<Diagram> {
    #[cfg(test)]
    if let Some(drawn) =
        CONTROLLED.with_borrow(|draw| draw.as_ref().map(|draw| draw(statements, cells)))
    {
        return drawn;
    }
    diagram(statements, cells)
}

/// The reply `text` as the terminal shows it in `columns` columns, 80 when they are not known:
/// each Mermaid fence that draws replaced by its drawing (`Ke`). The result is kept by the
/// columns and the whole text, a reply that draws nothing too.
pub(super) fn shown(text: &str, columns: Option<usize>) -> Cow<'_, str> {
    if !mentions_mermaid(text) {
        return Cow::Borrowed(text);
    }
    let columns = columns.unwrap_or(COLUMNS);
    let key = format!("{columns}\n{text}");
    let result = KEPT.with_borrow_mut(|kept| {
        let result = match kept.get(&key) {
            Some(result) => result.to_owned(),
            None => rewrite(text, columns, &drawing),
        };
        kept.keep(key, result.clone());
        result
    });
    match result == text {
        true => Cow::Borrowed(text),
        false => Cow::Owned(result),
    }
}

/// A drawing a test supplies.
#[cfg(test)]
type Controlled = Box<dyn Fn(&[String], usize) -> Option<Diagram>>;

#[cfg(test)]
thread_local! {
    static CONTROLLED: RefCell<Option<Controlled>> = const { RefCell::new(None) };
}

/// Runs `run` with `draw` in place of [`diagram`] on this thread, nothing kept before or after:
/// a test chooses each fence's drawing or refusal, and sees when and with what one is asked for.
#[cfg(test)]
pub(super) fn controlled<T>(
    draw: impl Fn(&[String], usize) -> Option<Diagram> + 'static,
    run: impl FnOnce() -> T,
) -> T {
    KEPT.set(Kept::default());
    CONTROLLED.set(Some(Box::new(draw)));
    let result = run();
    CONTROLLED.set(None);
    KEPT.set(Kept::default());
    result
}

#[cfg(test)]
mod tests;
