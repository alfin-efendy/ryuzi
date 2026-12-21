//! Mermaid sequence diagrams, drawn from a fence's statements (research/mermaid-fences.md,
//! section 5): participants and their aliases, lifelines, messages between two participants and
//! to the sender itself, their numbering, notes and the rules of frames (tickets 91 and 92).

use std::sync::LazyLock;

use regex::{Captures, Regex};

use super::canvas::{self, Area, Canvas, Point, Stroke};
use super::text::{self, Hidden};

/// The most participants a diagram may have (`Tt`).
const MAX_PARTICIPANTS: usize = 50;
/// The most steps a diagram may have (`Pt`).
const MAX_STEPS: usize = 400;
/// The cells a message to its sender runs right of the lifeline before it turns back (`me`).
const SELF_RUN: usize = 4;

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

/// Where a note stands against its participants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    /// Left of one participant (`left of`).
    Left,
    /// Right of one participant (`right of`).
    Right,
    /// Over one participant or between two (`over`).
    Over,
}

/// A note, by the places of the first and last participant it names.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Note {
    placement: Placement,
    first: usize,
    last: usize,
    /// Its text's lines, one at least.
    text: Vec<String>,
}

/// A step of the diagram, in the order of its statements.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Message(Message),
    Note(Note),
    /// A frame's rule: an opener, a branch or `end`, labelled with its statement.
    Frame(String),
}

impl Step {
    /// The rows the step takes below the header (`Pe`): a message's lines and two, or three to
    /// its sender; a note's lines and three; two for a frame's rule.
    fn rows(&self) -> usize {
        match self {
            Step::Message(message) if message.from == message.to => message.text.len() + 3,
            Step::Message(message) => message.text.len() + 2,
            Step::Note(note) => note.text.len() + 3,
            Step::Frame(_) => 2,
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
/// The statements that open a frame (`ve`).
static OPENER: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        "^(?:loop|alt|opt|par|critical|break)(?:{SPACE}|$)"
    ))
});
/// The statements that divide an open frame (`Lt`).
static BRANCH: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!("^(?:else|and|option)(?:{SPACE}|$)")));
/// A note (`_t`): its placement in any case, the identifiers before the first colon and its text.
static NOTE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        "(?i)^note{SPACE}+(over|left of|right of){SPACE}+({NOT_SPACE}[^:]*):({ANY}*)$"
    ))
});

/// What reading a diagram's statements keeps beside the diagram (`Ge`).
#[derive(Debug, Default)]
struct Reading {
    hidden: Hidden,
    /// The frames open.
    depth: usize,
    /// Whether an exact `autonumber` was read.
    numbered: bool,
}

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

    /// Reads one statement (`Bt`): `None` keeps the fence's source. An exact `autonumber` numbers
    /// the messages; an exact `end` closes a frame and an opener opens one, a branch needs one
    /// open, and each is a rule labelled with its statement; a declaration names its participant
    /// by the remainder or, split at the first ` as `, by its identifier and alias.
    fn read(&mut self, statement: &str, reading: &mut Reading) -> Option<()> {
        if statement == "autonumber" {
            reading.numbered = true;
            return Some(());
        }
        if statement == "end" {
            reading.depth = reading.depth.checked_sub(1)?;
            self.steps.push(Step::Frame(statement.to_owned()));
            return Some(());
        }
        let opens = OPENER.is_match(statement);
        if opens || BRANCH.is_match(statement) {
            reading.depth += usize::from(opens);
            self.steps
                .push(Step::Frame(text::label(statement).join(" ")));
            return (reading.depth > 0).then_some(());
        }
        if let Some(found) = DECLARATION.captures(statement) {
            let declared = found.get(1).map_or("", |rest| rest.as_str());
            let (id, label) = match declared.split_once(" as ") {
                Some((id, alias)) => (id, text::label(alias)),
                None => (declared, text::label(declared)),
            };
            let new = !self.ids.iter().any(|known| known == text::trim(id));
            let within = reading.hidden.spend(text::trim(id), &label);
            return (new && within && self.participant(id, Some(label)).is_some()).then_some(());
        }
        if let Some(found) = ACTIVATION.captures(statement) {
            let id = text::trim(found.get(1).map_or("", |rest| rest.as_str()));
            return self.ids.iter().any(|known| known == id).then_some(());
        }
        if let Some(found) = NOTE.captures(statement) {
            return self.note(&found);
        }
        self.message(statement)
    }

    /// Reads a note (`_t`): the participants it names, split at commas and each made when it is
    /// new, one or two over them and one beside, and its text after the first colon.
    fn note(&mut self, found: &Captures) -> Option<()> {
        let group = |n| found.get(n).map_or("", |part| part.as_str());
        let placement = match group(1).to_ascii_lowercase().as_str() {
            "over" => Placement::Over,
            "left of" => Placement::Left,
            _ => Placement::Right,
        };
        let places: Vec<Option<usize>> = group(2)
            .split(',')
            .map(|id| self.participant(id, None))
            .collect();
        let places: Vec<usize> = places.into_iter().collect::<Option<_>>()?;
        let most = if placement == Placement::Over { 2 } else { 1 };
        if places.len() > most {
            return None;
        }
        self.steps.push(Step::Note(Note {
            placement,
            first: *places.iter().min()?,
            last: *places.iter().max()?,
            text: text::label(group(3)),
        }));
        Some(())
    }

    /// Reads a message (`Ht`): before the first colon, the first operator of [`OPERATORS`] at the
    /// first hyphen that starts one, the sender before it and the receiver after it, less one
    /// leading sign; after the colon, its text. The receiver may be the sender.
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
/// after every statement, and every frame closed. After an `autonumber` anywhere each message's
/// first line starts with its number from one.
fn parse(statements: &[String]) -> Option<Sequence> {
    let (header, statements) = statements.split_first()?;
    if header != "sequenceDiagram" {
        return None;
    }
    let mut sequence = Sequence::default();
    let mut reading = Reading::default();
    for statement in statements {
        sequence.read(statement, &mut reading)?;
        if sequence.ids.len() > MAX_PARTICIPANTS || sequence.steps.len() > MAX_STEPS {
            return None;
        }
    }
    if reading.depth != 0 || sequence.ids.is_empty() {
        return None;
    }
    if reading.numbered {
        let messages = sequence.steps.iter_mut().filter_map(|step| match step {
            Step::Message(message) => Some(message),
            _ => None,
        });
        for (number, message) in (1..).zip(messages) {
            if let Some(first) = message.text.first_mut() {
                *first = format!("{number}. {first}");
            }
        }
    }
    Some(sequence)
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

/// The room the participants take while the steps are laid out (`Dt`): left of the first
/// participant's centre, between each two neighbouring centres and right of the last one.
struct Room {
    left: usize,
    gaps: Vec<usize>,
    right: usize,
}

impl Room {
    /// Makes room for `cells` after the participant of place `gap` (`X`): `None` is the room left
    /// of the first participant and a place past the last gap the room right of the last one,
    /// and a gap between two participants takes one cell more.
    fn reserve(&mut self, gap: Option<usize>, cells: usize) {
        match gap {
            None => self.left = self.left.max(cells),
            Some(gap) if gap >= self.gaps.len() => self.right = self.right.max(cells),
            Some(gap) => self.gaps[gap] = self.gaps[gap].max(cells.saturating_add(1)),
        }
    }

    /// Spreads participants `first` and `last` at least `cells` apart, the missing cells added to
    /// the last gap before `last` (`Be`).
    fn span(&mut self, first: usize, last: usize, cells: usize) {
        let spanned = self.gaps[first..last]
            .iter()
            .fold(0, |sum: usize, gap| sum.saturating_add(*gap));
        self.gaps[last - 1] = self.gaps[last - 1].saturating_add(cells.saturating_sub(spanned));
    }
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

/// Where `note` stands from row `top` with the participants at `centres` (`he`): its text and
/// four cells wide, over two participants at least their span and five, its lines and two high.
/// Left of its participant it ends a cell before the lifeline, right of it it starts two cells
/// after, and over one or two it is centred on their middle, both halves floored.
fn note_area(note: &Note, centres: &[usize], top: usize) -> Area {
    let (first, last) = (signed(centres[note.first]), signed(centres[note.last]));
    let boxed = widest(&note.text).saturating_add(4);
    let width = match note.placement == Placement::Over && note.first != note.last {
        true => boxed.max(usize::try_from(last - first + 5).unwrap_or(0)),
        false => boxed,
    };
    let cells = signed(width);
    let x = match note.placement {
        Placement::Left => first - 1 - cells,
        Placement::Right => first + 2,
        Placement::Over => (first + last).div_euclid(2) - cells / 2,
    };
    Area {
        x,
        y: signed(top),
        width,
        height: note.text.len() + 2,
    }
}

/// The participants' centres and the width of `sequence` (`Dt`): half of the first box on the
/// left and of the last on the right, half of each neighbouring box and two cells between two
/// centres, then what each step needs: a frame's label and six cells across the drawing, a
/// message's text and four cells between its ends, the room right of the sender for a message
/// to itself, and a note's room beside, over or between its participants. Every centre moves
/// right as far as a note would start left of the drawing, and the drawing widens with it.
fn layout(sequence: &Sequence) -> Layout {
    let boxes: Vec<usize> = sequence
        .participants
        .iter()
        .map(|lines| canvas::box_size(lines).0)
        .collect();
    let mut room = Room {
        left: boxes.first().map_or(0, |first| first / 2),
        gaps: boxes
            .windows(2)
            .map(|pair| pair[0].div_ceil(2) + pair[1].div_ceil(2) + 2)
            .collect(),
        right: boxes.last().map_or(0, |last| last.div_ceil(2)),
    };
    let mut frames = 0;
    for step in &sequence.steps {
        match step {
            Step::Frame(label) => frames = frames.max(text::width(label).saturating_add(6)),
            Step::Message(message) if message.from == message.to => {
                let cells = widest(&message.text).saturating_add(2);
                room.reserve(Some(message.from), cells.max(SELF_RUN + 1));
            }
            Step::Message(message) => {
                let (first, last) = (message.from.min(message.to), message.from.max(message.to));
                room.span(first, last, widest(&message.text).saturating_add(4));
            }
            Step::Note(note) => {
                let cells = widest(&note.text);
                let before = note.first.checked_sub(1);
                match note.placement {
                    Placement::Left => room.reserve(before, cells.saturating_add(5)),
                    Placement::Right => room.reserve(Some(note.first), cells.saturating_add(6)),
                    Placement::Over if note.first == note.last => {
                        let half = cells.saturating_add(4).div_ceil(2) + 1;
                        room.reserve(before, half);
                        room.reserve(Some(note.first), half);
                    }
                    Placement::Over => {
                        room.span(note.first, note.last, cells);
                        room.reserve(before, 2);
                        room.reserve(Some(note.last), 2);
                    }
                }
            }
        }
    }
    let mut centre = room.left;
    let mut centres = vec![room.left];
    for gap in room.gaps {
        centre = centre.saturating_add(gap);
        centres.push(centre);
    }
    let width = frames.max(centre.saturating_add(room.right).saturating_add(1));
    let notes: Vec<Area> = sequence
        .steps
        .iter()
        .filter_map(|step| match step {
            Step::Note(note) => Some(note_area(note, &centres, 0)),
            _ => None,
        })
        .collect();
    let shift = notes
        .iter()
        .map(|area| -area.x)
        .max()
        .unwrap_or(0)
        .max(0)
        .unsigned_abs();
    let ends = notes.iter().map(|area| {
        usize::try_from(area.x + signed(shift))
            .unwrap_or(0)
            .saturating_add(area.width)
    });
    Layout {
        centres: centres
            .into_iter()
            .map(|centre| centre.saturating_add(shift))
            .collect(),
        width: ends.fold(width.saturating_add(shift), usize::max),
    }
}

/// The head of a message stroked `stroke` that ends at its receiver from the left when
/// `rightward` (`Te`).
fn head(head: Head, rightward: bool, stroke: &'static str) -> &'static str {
    match (head, rightward) {
        (Head::Arrow, true) => "▶",
        (Head::Arrow, false) => "◀",
        (Head::Async, true) => ">",
        (Head::Async, false) => "<",
        (Head::Cross, _) => "x",
        (Head::Open, _) => stroke,
    }
}

/// The glyph of a message's horizontal stroke.
fn stroke(message: &Message) -> &'static str {
    match message.stroke {
        Stroke::Dotted => "┄",
        _ => "─",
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
    let stroke = stroke(message);
    let rightward = to > from;
    canvas.write(at(from, row), if rightward { "├" } else { "┤" });
    canvas.write(at(left + 1, row), &stroke.repeat(inside));
    let end = if rightward { to - 1 } else { to + 1 };
    canvas.write(at(end, row), head(message.head, rightward, stroke));
}

/// Draws `message` to its sender at `centre` from row `top` (`Ct`, `me` and `U`): its lines two
/// cells right of the lifeline, then a path [`SELF_RUN`] cells right, one down and back to the
/// cell after the lifeline, from a `├` on the lifeline to a head that points back at it.
fn draw_self(canvas: &mut Canvas, message: &Message, centre: usize, top: usize) {
    for (row, line) in message.text.iter().enumerate() {
        canvas.write(at(centre + 2, top + row), line);
    }
    let row = top + message.text.len();
    let mut path: Vec<Point> = (centre..=centre + SELF_RUN).map(|x| at(x, row)).collect();
    path.extend(
        (centre + 1..=centre + SELF_RUN)
            .rev()
            .map(|x| at(x, row + 1)),
    );
    canvas.path(&path, message.stroke);
    canvas.write(at(centre, row), "├");
    let head = head(message.head, false, stroke(message));
    canvas.write(at(centre + 1, row + 1), head);
}

/// The rows of `sequence` within `cells` columns (`He`): a header of square boxes as tall as the
/// tallest label, a lifeline down from the middle of each except through a note's box, then each
/// step below the one before (`Ct`): a frame's rule across the drawing, a note's square box, a
/// message, with a spare row after the header and after each step; no boxes at the foot. `None`
/// when it is wider than `cells` or holds more than [`canvas::MAX_CELLS`] cells.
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
    // The row each step starts on, and the cells the notes' boxes cover, borders included.
    let mut tops = Vec::with_capacity(sequence.steps.len());
    let mut covered = vec![false; layout.width * height];
    let mut top = header + 1;
    for step in &sequence.steps {
        tops.push(top);
        if let Step::Note(note) = step {
            let area = note_area(note, &layout.centres, top);
            let x = usize::try_from(area.x).unwrap_or(0);
            for y in top..(top + area.height).min(height) {
                for x in x..(x + area.width).min(layout.width) {
                    covered[y * layout.width + x] = true;
                }
            }
        }
        top += step.rows();
    }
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
            if !covered[row * layout.width + centre] {
                canvas.write(at(centre, row), "│");
            }
        }
    }
    for (step, &top) in sequence.steps.iter().zip(&tops) {
        match step {
            Step::Frame(label) => {
                let rule = format!("── {label} ");
                let fill = layout.width.saturating_sub(text::width(&rule));
                canvas.write(at(0, top), &format!("{rule}{}", "─".repeat(fill)));
            }
            Step::Note(note) => {
                canvas.boxed(note_area(note, &layout.centres, top), &note.text, false);
            }
            Step::Message(message) if message.from == message.to => {
                draw_self(&mut canvas, message, layout.centres[message.from], top);
            }
            Step::Message(message) => draw_message(&mut canvas, message, &layout.centres, top),
        }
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
