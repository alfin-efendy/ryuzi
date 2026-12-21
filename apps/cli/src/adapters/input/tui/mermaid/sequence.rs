//! Mermaid sequence diagrams, drawn from a fence's statements (research/mermaid-fences.md,
//! section 5). Ticket 91 draws participants, their lifelines and messages between two of them;
//! aliases, self messages, notes, frames and numbering are ticket 92's, and until then a fence
//! with one of them stays source.

use std::sync::LazyLock;

use regex::Regex;

use super::canvas::{self, Area, Canvas, Point, Stroke};
use super::text::{self, Hidden};

/// The most participants a diagram may have (`Tt`).
const MAX_PARTICIPANTS: usize = 50;
/// The most steps a diagram may have (`Pt`).
const MAX_STEPS: usize = 400;

/// How a message ends at its receiver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Head {
    /// A filled arrow (`>>`).
    Arrow,
    /// A cross (`x`).
    Cross,
    /// An open arrow (`)`).
    Async,
    /// No head: the line runs on (`>`).
    Open,
}

/// The message operators in the order they are tried at a hyphen, each with its stroke and head
/// (`Rt`).
const OPERATORS: [(&str, Stroke, Head); 8] = [
    ("-->>", Stroke::Dotted, Head::Arrow),
    ("->>", Stroke::Solid, Head::Arrow),
    ("--x", Stroke::Dotted, Head::Cross),
    ("--)", Stroke::Dotted, Head::Async),
    ("-->", Stroke::Dotted, Head::Open),
    ("-x", Stroke::Solid, Head::Cross),
    ("-)", Stroke::Solid, Head::Async),
    ("->", Stroke::Solid, Head::Open),
];

/// A message from one participant to another, by their places in the diagram.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Message {
    from: usize,
    to: usize,
    /// Its text's lines, one at least.
    text: Vec<String>,
    stroke: Stroke,
    head: Head,
}

/// A step of the diagram, in the order of its statements.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Message(Message),
}

impl Step {
    /// The rows the step takes below the header (`Pe`): a message's lines and two.
    fn rows(&self) -> usize {
        match self {
            Step::Message(message) => message.text.len() + 2,
        }
    }
}

/// A sequence diagram as its statements read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Sequence {
    /// Each participant's identifier, in the order of first use.
    ids: Vec<String>,
    /// Each participant's label lines, in the same order.
    participants: Vec<Vec<String>>,
    steps: Vec<Step>,
}

/// JavaScript's `\s`: U+FEFF a space, U+0085 not.
const SPACE: &str = r"[[\s\x{feff}]--\x{85}]";
/// JavaScript's `\S`.
const NOT_SPACE: &str = r"[\x{85}[^\s\x{feff}]]";
/// JavaScript's `.`: anything but a line end.
const ANY: &str = r"[^\n\r\x{2028}\x{2029}]";

/// A pattern of the grammar, `source` in the classes above.
fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("sequence diagram pattern")
}

/// A declaration and what it declares (`Ot`).
static DECLARATION: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        "^(?:participant|actor){SPACE}+({NOT_SPACE}{ANY}*)$"
    ))
});
/// An activation and its participant (`Nt`).
static ACTIVATION: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        "^(?:activate|deactivate){SPACE}+({NOT_SPACE}{ANY}*)$"
    ))
});
/// The statements that open or divide a frame (`ve` and `Lt`).
static FRAME: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        "^(?:loop|alt|opt|par|critical|break|else|and|option)(?:{SPACE}|$)"
    ))
});
/// A note (`_t`), its keywords in any case.
static NOTE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        "(?i)^note{SPACE}+(?:over|left of|right of){SPACE}+{NOT_SPACE}[^:]*:{ANY}*$"
    ))
});

impl Sequence {
    /// The place of participant `id`, trimmed, given `label` or its own label when it is new
    /// (`ue`); `None` for an empty identifier or one with `<`, `>` or `:`.
    fn participant(&mut self, id: &str, label: Option<Vec<String>>) -> Option<usize> {
        let id = text::trim(id);
        if id.is_empty() || id.contains(['<', '>', ':']) {
            return None;
        }
        if let Some(at) = self.ids.iter().position(|known| known == id) {
            return Some(at);
        }
        self.ids.push(id.to_owned());
        self.participants
            .push(label.unwrap_or_else(|| text::label(id)));
        Some(self.ids.len() - 1)
    }

    /// Reads one statement (`Bt`): `None` keeps the fence's source. The numbering, frames,
    /// aliases and notes ticket 92 draws keep it too.
    fn read(&mut self, statement: &str, hidden: &mut Hidden) -> Option<()> {
        if matches!(statement, "autonumber" | "end") || FRAME.is_match(statement) {
            return None;
        }
        if let Some(found) = DECLARATION.captures(statement) {
            let declared = found.get(1).map_or("", |rest| rest.as_str());
            if declared.contains(" as ") {
                return None;
            }
            let label = text::label(declared);
            let new = !self.ids.iter().any(|known| known == text::trim(declared));
            let within = hidden.spend(text::trim(declared), &label);
            return (new && within && self.participant(declared, Some(label)).is_some())
                .then_some(());
        }
        if let Some(found) = ACTIVATION.captures(statement) {
            let id = text::trim(found.get(1).map_or("", |rest| rest.as_str()));
            return self.ids.iter().any(|known| known == id).then_some(());
        }
        if NOTE.is_match(statement) {
            return None;
        }
        self.message(statement)
    }

    /// Reads a message (`Ht`): before the first colon, the first operator of [`OPERATORS`] at the
    /// first hyphen that starts one, the sender before it and the receiver after it, less one
    /// leading sign; after the colon, its text. A message to its sender is ticket 92's.
    fn message(&mut self, statement: &str) -> Option<()> {
        let colon = statement.find(':')?;
        let prefix = &statement[..colon];
        let (at, &(operator, stroke, head)) = prefix.match_indices('-').find_map(|(at, _)| {
            OPERATORS
                .iter()
                .find(|(operator, ..)| prefix[at..].starts_with(operator))
                .map(|found| (at, found))
        })?;
        let receiver = text::trim(&prefix[at + operator.len()..]);
        let receiver = receiver.strip_prefix(['+', '-']).unwrap_or(receiver);
        let from = self.participant(&prefix[..at], None);
        let to = self.participant(receiver, None);
        let (from, to) = (from?, to?);
        if from == to {
            return None;
        }
        self.steps.push(Step::Message(Message {
            from,
            to,
            text: text::label(&statement[colon + 1..]),
            stroke,
            head,
        }));
        Some(())
    }
}

/// The sequence diagram `statements` make (`Ge`): one participant at least and at most
/// [`MAX_PARTICIPANTS`], at most [`MAX_STEPS`] steps and the hidden cells within their budget
/// after every statement.
fn parse(statements: &[String]) -> Option<Sequence> {
    let (header, statements) = statements.split_first()?;
    if header != "sequenceDiagram" {
        return None;
    }
    let mut sequence = Sequence::default();
    let mut hidden = Hidden::default();
    for statement in statements {
        sequence.read(statement, &mut hidden)?;
        if sequence.ids.len() > MAX_PARTICIPANTS || sequence.steps.len() > MAX_STEPS {
            return None;
        }
    }
    (!sequence.ids.is_empty()).then_some(sequence)
}

/// The cells of the widest of `lines` (`se` and `w`).
fn widest(lines: &[String]) -> usize {
    lines
        .iter()
        .map(|line| text::width(line))
        .max()
        .unwrap_or(0)
}

/// Where the participants stand: each centre's column and the drawing's width (`Dt`).
#[derive(Debug, PartialEq, Eq)]
struct Layout {
    centres: Vec<usize>,
    width: usize,
}

/// The participants' centres and the width of `sequence` (`Dt`): half of the first box on the
/// left and of the last on the right, half of each neighbouring box and two cells between two
/// centres, and each message's text and four cells between its ends, the missing cells added to
/// the last gap before the right one (`Be`).
fn layout(sequence: &Sequence) -> Layout {
    let boxes: Vec<usize> = sequence
        .participants
        .iter()
        .map(|lines| canvas::box_size(lines).0)
        .collect();
    let mut gaps: Vec<usize> = boxes
        .windows(2)
        .map(|pair| pair[0].div_ceil(2) + pair[1].div_ceil(2) + 2)
        .collect();
    let left = boxes.first().map_or(0, |first| first / 2);
    let right = boxes.last().map_or(0, |last| last.div_ceil(2));
    for step in &sequence.steps {
        let Step::Message(message) = step;
        let (first, last) = (message.from.min(message.to), message.from.max(message.to));
        let room = widest(&message.text).saturating_add(4);
        let spanned: usize = gaps[first..last].iter().sum();
        gaps[last - 1] += room.saturating_sub(spanned);
    }
    let mut centre = left;
    let mut centres = vec![left];
    for gap in gaps {
        centre = centre.saturating_add(gap);
        centres.push(centre);
    }
    let width = centre.saturating_add(right).saturating_add(1);
    Layout { centres, width }
}

/// A column or row as the canvas counts it.
fn signed(value: usize) -> isize {
    isize::try_from(value).unwrap_or(isize::MAX)
}

/// The cell at column `x` and row `y`.
fn at(x: usize, y: usize) -> Point {
    Point {
        x: signed(x),
        y: signed(y),
    }
}

/// Draws `message` from row `top` with the participants at `centres` (`Ct` and `Te`): its lines
/// centred between the two lifelines, the offset floored, then the stroke from the sender's
/// lifeline to the head just before the receiver's.
fn draw_message(canvas: &mut Canvas, message: &Message, centres: &[usize], top: usize) {
    let (from, to) = (centres[message.from], centres[message.to]);
    let left = from.min(to);
    let inside = from.abs_diff(to) - 1;
    for (row, line) in message.text.iter().enumerate() {
        let offset = (signed(inside) - signed(text::width(line))).div_euclid(2);
        let start = Point {
            x: signed(left + 1) + offset,
            y: signed(top + row),
        };
        canvas.write(start, line);
    }
    let row = top + message.text.len();
    let stroke = match message.stroke {
        Stroke::Dotted => "┄",
        _ => "─",
    };
    let rightward = to > from;
    canvas.write(at(from, row), if rightward { "├" } else { "┤" });
    canvas.write(at(left + 1, row), &stroke.repeat(inside));
    let head = match (message.head, rightward) {
        (Head::Arrow, true) => "▶",
        (Head::Arrow, false) => "◀",
        (Head::Async, true) => ">",
        (Head::Async, false) => "<",
        (Head::Cross, _) => "x",
        (Head::Open, _) => stroke,
    };
    let end = if rightward { to - 1 } else { to + 1 };
    canvas.write(at(end, row), head);
}

/// The rows of `sequence` within `cells` columns (`He`): a header of square boxes as tall as the
/// tallest label, a lifeline down from the middle of each, then each step below the one before,
/// with a spare row after the header and after each step; no boxes at the foot. `None` when it
/// is wider than `cells` or holds more than [`canvas::MAX_CELLS`] cells.
fn draw(sequence: &Sequence, cells: usize) -> Option<Vec<String>> {
    let layout = layout(sequence);
    let header = sequence
        .participants
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        + 2;
    let height = sequence
        .steps
        .iter()
        .fold(header + 1, |rows, step| rows.saturating_add(step.rows()));
    if layout.width > cells {
        return None;
    }
    let mut canvas = Canvas::new(layout.width, height)?;
    for (lines, &centre) in sequence.participants.iter().zip(&layout.centres) {
        let (width, _) = canvas::box_size(lines);
        let area = Area {
            x: signed(centre) - signed(width / 2),
            y: 0,
            width,
            height: header,
        };
        canvas.boxed(area, lines, false);
        canvas.link(at(centre, header - 1), at(centre, header), Stroke::Solid);
        for row in header..height {
            canvas.write(at(centre, row), "│");
        }
    }
    let mut top = header + 1;
    for step in &sequence.steps {
        let Step::Message(message) = step;
        draw_message(&mut canvas, message, &layout.centres, top);
        top += step.rows();
    }
    Some(canvas.rows())
}

/// The rows of the sequence diagram `statements` make within `cells` columns, or `None` when they
/// make none or it does not fit (`Ge` and `He`).
pub(super) fn diagram(statements: &[String], cells: usize) -> Option<Vec<String>> {
    draw(&parse(statements)?, cells)
}

#[cfg(test)]
mod tests;
