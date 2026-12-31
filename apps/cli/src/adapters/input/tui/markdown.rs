//! A reply's markdown as the comparator draws it without colors
//! (fixtures/terminal/reply-rendering-120x40.json, reply-rendering-80x24.json and
//! reply-wrap-and-markdown.json): headings and paragraphs as their text, emphasis, code and link
//! markers removed (a link shows its text), bullets as '- ' and numbered items renumbered from
//! the list's first, a nested list one column past its parent's marker, fenced and indented code
//! without its fences or indentation, a block quote after '▎ ', and a table drawn with
//! box-drawing lines, a rule between every two rows. On the screen a table is fitted to the
//! terminal ([`fit::table`]).
//!
//! The rows are laid out as the comparator's reply component lays them out (chunk-jqy333nh.js):
//! paragraphs, headings, code and blank lines gather into one text, each source line of which
//! keeps its own rows, wrapped at words as the comparator wraps a reply's lines ([`wrap::hard`]);
//! a list, a table or a block quote is drawn on its own, after the text before it is drawn
//! without the whitespace it ends with (reply-line-before-block.json).
//!
//! Block quotes nest as the comparator nests them (chunk-8ztk2q1k.js, `isAtMaxNesting` and
//! `Je`; measured 2026-12-14 on a line of 2 to 10000 '>' and a word, at 120x40 and 80x24): a
//! quote inside [`NESTING`] quotes is text, and at most [`BARS`] bars are drawn before a quote's
//! text, the first of them on every row its text wraps to.
//!
//! What a block quote holds is one text (chunk-jqy333nh.js, `ln`, and chunk-8ztk2q1k.js, `ce`
//! and the `table` and `list` cases of `Pt`; measured 2026-12-14 at 120x40): its lists and tables
//! are lines of that text like its paragraphs, a table drawn with '|' and '-', and the quotes
//! inside it add their bars to their lines and no rows. The text is wrapped as a whole, so a
//! row a list item or a table row wraps to starts under the first bar.
//!
//! A fenced code block is drawn as Markdown `Pt` draws it (chunk-8ztk2q1k.js, `case"code"`):
//! without an info string, its text in the `permission` colour from the first to the last glyph
//! of each line; with one, in the colours of [`reply_block`], after the info string on a dim row
//! of its own when no grammar answers to it or highlighting is off. A reply's labelled blocks
//! share one allowance of highlighting work, in their order ([`Message`]).
//!
//! [`reply_block`]: super::highlight::reply::reply_block

mod fit;

use std::collections::BTreeSet;
use std::sync::{Arc, LazyLock};

use ratatui::style::Style;
use regex::Regex;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::highlight::reply::{Fence, Message};
use super::javascript;
use super::own_colours;
use super::selection::{Copying, Join};
use super::theme::Level;
use super::wrap;

/// The block quotes a block quote nests in at most. One more '>' is text.
const NESTING: usize = 100;

/// The bars drawn before a block quote's text at most.
const BARS: usize = 16;

/// The rows of `text` in a column `width` cells wide. Line ends of CR LF or a lone CR are read
/// as LF, as the comparator's lexer reads them (fixtures/terminal/reply-line-before-block.json,
/// cr-lf-at-full-width).
pub fn rows(text: &str, width: usize) -> Vec<String> {
    marked(text, width, width, false, false).0
}

/// A plan's [`rows`] with the rows that continue the one above them. Its tables are fitted to
/// `place`, the cells of the place the plan is drawn in
/// (fixtures/terminal/plan-table-120x40.json).
pub(super) fn plan_rows(
    text: &str,
    width: usize,
    place: usize,
) -> (Vec<String>, Vec<(usize, Join)>) {
    let code = Code {
        theme: Some("dark"),
        level: Level::None,
    };
    let (rows, _, copying) = layout(text, width, width, false, code, Tables::Within(place));
    (rows, copying.joins)
}

/// A reply cell containing code, a language name, struck text or highlighted code in its style,
/// or a cell of an Edit result in its style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    Link(Arc<str>),
    Code,
    Language,
    Struck,
    Syntax(Style),
    /// A label of a table drawn as a list.
    Bold,
    /// A hidden character's marker (RYUZI_SHOW_HIDDEN_CHARACTERS).
    Hidden,
    Edit(Style),
}

/// A run of a row's cells drawn with a mark: its first column, its end column (exclusive) and
/// its mark.
pub type Marked = (usize, usize, Mark);

/// Text with each character's mark.
type Chars = Vec<(char, Option<Mark>)>;

/// The rows of `text` as [`rows`] draws them, and each row's marked cells
/// (fixtures/terminal/colour-levels-120x40.json): inline code and a fenced code block without a
/// language as code in paragraphs and headings, and `~~text~~` without its tildes and struck
/// through when `struck`; else the tildes stay. Lists and block quotes keep marks on labelled fences only.
/// Paragraphs, headings, lists and quotes wrap at most at `prose` cells. Code blocks and tables
/// keep the whole column (`maxProseWidth`, fixtures/terminal/reply-max-prose-width-120x40.json).
/// With highlighting off, a labelled fence starts with its dim language name. Code is drawn at
/// colour level zero ([`marked_with`]).
pub fn marked(
    text: &str,
    width: usize,
    prose: usize,
    struck: bool,
    plain_code: bool,
) -> (Vec<String>, Vec<Vec<Marked>>) {
    let code = Code {
        theme: (!plain_code).then_some("dark"),
        level: Level::None,
    };
    marked_with(text, width, prose, struck, code)
}

/// How a reply's fenced code is highlighted: under the theme named `theme`, none when
/// highlighting is off, at colour `level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Code {
    pub theme: Option<&'static str>,
    pub level: Level,
}

/// All labelled fences in a reply share Message `yi`'s traversal, including the ones
/// inside a list or quote. A question preview draws only text.
struct Fences {
    /// The text holds the marks of its own colours ([`own_colours`]).
    own: bool,
    message: Message,
    next: usize,
    highlighting: Option<Code>,
    tables: Tables,
}

impl Fences {
    fn new(highlighting: Option<Code>, tables: Tables) -> Self {
        // The screen reader has its own flat renderer, so the streamed gates stay off here.
        Self {
            own: false,
            message: Message::new(false),
            next: 0,
            highlighting,
            tables,
        }
    }

    fn draw(&mut self, label: &str, text: &str) -> (Option<Chars>, Vec<Chars>) {
        let Some(Code { theme, level }) = self.highlighting else {
            return (None, text.split('\n').map(unmarked).collect());
        };
        let block = self
            .message
            .block(Fence(self.next), text, label, theme, level);
        self.next += 1;
        let label = block
            .label
            .map(|s| s.chars().map(|c| (c, Some(Mark::Language))).collect());
        let rows = block
            .rows
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|(c, style)| (c, style.map(Mark::Syntax)))
                    .collect::<Chars>()
            })
            .collect::<Vec<_>>();
        (label, rows)
    }

    fn nested(&mut self, label: &str, text: &str) -> Vec<Chars> {
        if label.is_empty() {
            return text.split('\n').map(unmarked).collect();
        }
        let (label, code) = self.draw(label, text);
        label.into_iter().chain(code).collect()
    }
}

fn unmarked(text: &str) -> Chars {
    text.chars().map(|c| (c, None)).collect()
}

/// As [`marked`], with fenced code highlighted as `highlighting` says.
pub fn marked_with(
    text: &str,
    width: usize,
    prose: usize,
    struck: bool,
    highlighting: Code,
) -> (Vec<String>, Vec<Vec<Marked>>) {
    let (rows, marks, _) = layout(text, width, prose, struck, highlighting, Tables::Natural);
    (rows, marks)
}

/// The rows of `text` as the screen-reader mode reads it: as [`rows`] has them, but for a table,
/// which is a line of words for each row ([`sentences`]), and a quote, which has no bar
/// (fixtures/terminal/screen-reader-tables-120x40.json).
pub fn read(text: &str, width: usize, highlighting: Code) -> Vec<String> {
    layout(text, width, width, false, highlighting, Tables::Sentences).0
}

/// How a table is drawn: its columns as wide as their widest cells, or as fits the terminal or a
/// place in it so many cells wide ([`fit::table`]), or read as [`sentences`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tables {
    Natural,
    Fitted,
    Sentences,
    Within(usize),
}

/// The reply's rows, the marks of their cells and what a selection copies of them.
pub(super) fn layout(
    text: &str,
    width: usize,
    prose: usize,
    struck: bool,
    highlighting: Code,
    tables: Tables,
) -> (Vec<String>, Vec<Vec<Marked>>, Copying) {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let own = own_colours::held(&text);
    let mut reply = Reply {
        own,
        width: prose.min(width),
        code_width: width,
        ..Reply::default()
    };
    let mut at = 0;
    let mut fences = Fences::new(Some(highlighting), tables);
    fences.own = own;
    while at < lines.len() {
        let line = lines[at];
        at = if blank(line) {
            reply.text("", 1);
            skip(&lines, at, blank)
        } else if indented(line) {
            let (code, next) = indented_code(&lines, at);
            reply.code(&code.chars().map(|c| (c, None)).collect::<Chars>());
            next
        } else if let Some(fence) = fence(line) {
            let (code, next) = code(&lines, at, fence);
            let label = info(line, fence);
            if label.is_empty() {
                reply.code(&permission(&code));
            } else {
                let (label, rows) = fences.draw(&label, &code);
                if let Some(label) = label {
                    reply.marked(&label, 1);
                }
                reply.code(&rows.join(&('\n', None)));
            }
            next
        } else if let Some(title) = heading(line) {
            reply.marked(&inline_marked(title, struck), 2);
            skip(&lines, at + 1, str::is_empty)
        } else if is_table(&lines, at, tables) {
            match tables {
                Tables::Natural => {
                    let (rows, next) = table(&lines, at);
                    reply.block(rows, Drawn::Block);
                    next
                }
                Tables::Fitted | Tables::Within(_) => {
                    let place = match tables {
                        Tables::Within(place) => place,
                        // The reply starts two cells in.
                        _ => reply.code_width.saturating_add(2),
                    };
                    let (rows, next) = fit::table(&lines, at, reply.code_width, place, struck);
                    reply.nested(rows, Drawn::Block, "");
                    next
                }
                Tables::Sentences => {
                    let (rows, next) = sentences(&lines, at, fit::ROWS);
                    reply.read(rows.iter().map(|row| unmarked(row)).collect());
                    next
                }
            }
        } else if quote(line).is_some() {
            let end = skip(&lines, at, |line| quote(line).is_some());
            let held = lines[at..end]
                .iter()
                .filter_map(|line| quote(line))
                .collect();
            let rows = quoted(held, 1, &mut fences);
            let rows = trim_quote(rows);
            if tables == Tables::Sentences {
                reply.read(rows);
            } else {
                let rows = rows.into_iter().map(|row| (row, true, None));
                reply.nested(rows.collect(), Drawn::Block, "▎ ");
            }
            end
        } else if item(line).is_some() {
            let (rows, next) = list(&lines, at, reply.width, &mut fences, true);
            reply.nested(rows, Drawn::List, "");
            next
        } else {
            let (text, next) = paragraph_marked(&lines, at, struck, tables);
            reply.marked(&text, 1);
            next
        };
    }
    reply.flush();
    let mut marks = vec![Vec::new(); reply.rows.len()];
    for (row, run) in reply.marks {
        marks[row].push(run);
    }
    (reply.rows, marks, reply.copying)
}

/// What a reply drew last, which decides the blank row before what follows.
#[derive(Clone, Copy, Default, PartialEq)]
enum Drawn {
    #[default]
    Nothing,
    Prose,
    List,
    Block,
}

#[derive(Default)]
struct Reply {
    /// The text holds the marks of its own colours ([`own_colours`]).
    own: bool,
    copying: Copying,
    /// The column prose wraps in.
    width: usize,
    /// The column code wraps in.
    code_width: usize,
    rows: Vec<String>,
    /// The paragraphs, headings, code and blank lines since the last list, table or block
    /// quote, as the comparator gathers them: a paragraph's text and a line end, a heading's and
    /// two, code's and one, and one line end for a run of blank lines.
    prose: String,
    /// The lines of `prose` that are code, by their index in it.
    code: BTreeSet<usize>,
    /// The mark of each character of the prose.
    prose_marks: Vec<Option<Mark>>,
    /// The marked cells of the rows drawn, by row.
    marks: Vec<(usize, Marked)>,
    drawn: Drawn,
    /// Whether the prose drawn last ended with a blank line, or only blank lines came after it.
    blank_line: bool,
}

impl Reply {
    /// Adds `text` and `ends` line ends to the prose.
    fn text(&mut self, text: &str, ends: usize) {
        self.marked(&text.chars().map(|c| (c, None)).collect::<Chars>(), ends);
    }

    /// Adds `text` with its marks and `ends` line ends to the prose.
    fn marked(&mut self, text: &[(char, Option<Mark>)], ends: usize) {
        for (c, mark) in text.iter().cloned() {
            self.prose.push(c);
            self.prose_marks.push(mark);
        }
        self.prose.push_str(&"\n".repeat(ends));
        self.prose_marks.extend(vec![None; ends]);
    }

    /// Adds code with its marks and a line end to the prose, its lines kept apart to wrap in the
    /// whole column.
    fn code(&mut self, code: &[(char, Option<Mark>)]) {
        let first = self.prose.matches('\n').count();
        let ends = code.iter().filter(|(c, _)| *c == '\n').count();
        self.code.extend(first..=first + ends);
        self.marked(code, 1);
    }

    /// Draws the prose gathered, without the line ends it starts with or the whitespace it ends
    /// with, after a blank row unless it is the reply's first or follows a list with no blank
    /// line between.
    fn flush(&mut self) {
        let prose = std::mem::take(&mut self.prose);
        let code = std::mem::take(&mut self.code);
        let prose_marks = std::mem::take(&mut self.prose_marks);
        if prose.is_empty() {
            return;
        }
        let text = prose.trim_start_matches('\n').trim_end();
        let skipped = prose.len() - prose.trim_start_matches('\n').len();
        let mut marks = prose_marks.into_iter().skip(skipped);
        if text.is_empty() {
            self.blank_line = true;
            return;
        }
        let blank_row = match self.drawn {
            Drawn::Nothing => false,
            Drawn::List => prose.starts_with('\n'),
            Drawn::Prose | Drawn::Block => true,
        };
        if blank_row {
            self.rows.push(String::new());
        }
        for (index, line) in text.split('\n').enumerate() {
            let width = match code.contains(&(skipped + index)) {
                true => self.code_width,
                false => self.width,
            };
            let fresh = (self.own && index == 0).then_some((own_colours::FRESH, None));
            let line = fresh.into_iter().chain(line.chars().zip(marks.by_ref()));
            let line: Chars = line.collect();
            marks.next();
            for (row, runs, join) in wrapped_marked(line, width) {
                let at = self.rows.len();
                self.copying.joins.extend(join.map(|join| (at, join)));
                self.marks.extend(runs.into_iter().map(|run| (at, run)));
                self.rows.push(row);
            }
        }
        self.drawn = Drawn::Prose;
        self.blank_line = ends_with_blank_line(&prose);
    }

    /// Prefix each wrapped row of a quotation, shifting its syntax colours by the same width.
    /// A selection never takes the prefix (fixtures/terminal/copy-soft-wraps-120x40.json, md).
    /// A line that does not wrap is a list's text row, unmarked and drawn as the list wrapped it.
    fn nested(&mut self, lines: Vec<ListRow>, drawn: Drawn, prefix: &str) {
        self.block(Vec::new(), drawn);
        let offset = prefix.width();
        let first = self.rows.len();
        for (line, wraps, list_join) in lines {
            let rows = match wraps {
                true => wrapped_marked(line, self.width.saturating_sub(offset)),
                false => {
                    let (row, runs) = marked_row(line);
                    vec![(row, runs, list_join)]
                }
            };
            for (row, runs, join) in rows {
                let at = self.rows.len();
                if offset > 0 {
                    self.copying.gutters.push((at, offset));
                }
                if let Some(mut join) = join {
                    join.column += offset;
                    self.copying.joins.push((at, join));
                }
                for (from, to, mark) in runs {
                    self.marks.push((at, (from + offset, to + offset, mark)));
                }
                // Each item of a list has marked its own rows.
                let edge = match self.own && drawn == Drawn::Block {
                    true if at == first => String::from(own_colours::FRESH),
                    true => String::from(own_colours::EDGE),
                    false => String::new(),
                };
                self.rows.push(format!("{prefix}{edge}{row}"));
            }
        }
    }

    /// Adds the rows of a table or a quote that is read: no blank row parts them from what stands
    /// around them (screen-reader-tables-120x40.json, cells, bare and nested).
    fn read(&mut self, rows: Vec<Chars>) {
        self.flush();
        self.drawn = Drawn::Nothing;
        let rows = rows.into_iter().map(|row| (row, true, None)).collect();
        self.nested(rows, Drawn::Nothing, "");
    }

    /// Draws a list, a table or a block quote after the prose before it, a blank row between
    /// them when that prose ended with a blank line or a table or a block quote is on either
    /// side.
    fn block(&mut self, rows: Vec<String>, drawn: Drawn) {
        self.flush();
        if self.drawn != Drawn::Nothing
            && (drawn == Drawn::Block || self.drawn == Drawn::Block || self.blank_line)
        {
            self.rows.push(String::new());
        }
        self.rows.extend(rows);
        self.drawn = drawn;
        self.blank_line = false;
    }
}

/// Whether `prose` ends with a line end that only whitespace separates from the one before it.
fn ends_with_blank_line(prose: &str) -> bool {
    prose.strip_suffix('\n').is_some_and(|rest| {
        rest.trim_end_matches(|c: char| c.is_whitespace() && c != '\n')
            .ends_with('\n')
    })
}

/// Whether `line` holds only spaces and tabs.
fn blank(line: &str) -> bool {
    line.trim_matches([' ', '\t']).is_empty()
}

/// The first line from `from` that `skipped` does not hold for, or the end.
fn skip(lines: &[&str], from: usize, skipped: impl Fn(&str) -> bool) -> usize {
    (from..lines.len())
        .find(|&at| !skipped(lines[at]))
        .unwrap_or(lines.len())
}

/// The spaces `line` starts with.
fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// A line's rows, wrapped at words as the comparator wraps a reply's lines: a word longer than the
/// row starts on the row of the word before it unless that takes more rows, and after a row that
/// is exactly full the next holds one cell less ([`wrap::hard`], evidence
/// 694b6f36-cf78-48de-b5e2-598987e0358d and 0a59ade9-9b6a-470f-883a-bb7feeb07bcf). A tab moves to
/// the next multiple of eight cells from the line's first column before the line is wrapped
/// (reply-wrap-and-markdown.json, leading). The space a row ends with is not drawn. An empty line
/// keeps one row. Each row after the first comes with how it continues the one before it, its
/// text in the first column, which a selection's copy follows (screen-selection-120x40.json,
/// reply-soft; copy-soft-wraps-120x40.json, edges).
fn wrapped(line: Chars, width: usize) -> Vec<(Chars, Option<Join>)> {
    let mut expanded: Chars = Vec::new();
    let mut text = String::new();
    for (c, mark) in line {
        if c == '\t' {
            let spaces = 8 - wrap::cells(&text) % 8;
            expanded.extend(vec![(' ', mark); spaces]);
            text.push_str(&" ".repeat(spaces));
        } else {
            expanded.push((c, mark));
            text.push(c);
        }
    }
    let mut source = expanded.into_iter();
    let rows = wrap::hard(&text, width);
    let left = wrap::left_out(&text, &rows);
    let mut trailing = 0;
    rows.into_iter()
        .zip(left)
        .enumerate()
        .map(|(index, (row, skipped))| {
            let join = (index > 0).then_some(Join {
                trailing,
                skipped,
                column: 0,
            });
            trailing = row.len() - row.trim_end_matches(' ').len();
            let row = row
                .trim_end_matches(' ')
                .chars()
                .map(|c| source.find(|(next, _)| *next == c).unwrap_or((c, None)))
                .collect();
            (row, join)
        })
        .collect()
}

fn wrapped_marked(line: Chars, width: usize) -> Vec<(String, Vec<Marked>, Option<Join>)> {
    wrapped(line, width)
        .into_iter()
        .map(|(row, join)| {
            let (row, runs) = marked_row(row);
            (row, runs, join)
        })
        .collect()
}

fn marked_row(line: Chars) -> (String, Vec<Marked>) {
    let row = line.iter().map(|c| c.0).collect::<String>();
    let mut source = line.into_iter();
    let mut runs: Vec<Marked> = Vec::new();
    let mut column = 0;
    for grapheme in row.graphemes(true) {
        let mark = source.next().and_then(|(_, mark)| mark);
        for _ in grapheme.chars().skip(1) {
            source.next();
        }
        let cells = wrap::cells(grapheme);
        match (mark, runs.last_mut()) {
            (Some(mark), Some(run)) if run.2 == mark && run.1 == column => {
                run.1 += cells;
            }
            (Some(mark), _) => runs.push((column, column + cells, mark)),
            (None, _) => {}
        }
        column += cells;
    }
    (row, runs)
}

/// Whether `line` starts indented code: four spaces, or a tab after up to three.
fn indented(line: &str) -> bool {
    !blank(line) && (indent(line) >= 4 || line[indent(line)..].starts_with('\t'))
}

/// The text of the indented code that starts at `at`, each line without four columns of its
/// indentation, and the line after the blank lines that follow it, which it takes
/// (reply-wrap-and-markdown.json, leading: the next paragraph follows with no blank row).
fn indented_code(lines: &[&str], at: usize) -> (String, usize) {
    let mut end = at;
    let mut next = at;
    while let Some(line) = lines.get(next) {
        if indented(line) {
            end = next + 1;
        } else if !blank(line) {
            break;
        }
        next += 1;
    }
    let text: Vec<&str> = lines[at..end]
        .iter()
        .map(|line| {
            let rest = &line[indent(line).min(3)..];
            match (indent(line).min(3), rest.chars().next()) {
                (3, Some(' ')) | (0, Some('\t')) => &rest[1..],
                _ => rest,
            }
        })
        .collect();
    (text.join("\n"), next)
}

/// The fence a code block starts with: three or more backticks or tildes.
fn fence(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    ["```", "~~~"].into_iter().find_map(|marker| {
        let run = trimmed.len() - trimmed.trim_start_matches(&marker[..1]).len();
        (trimmed.starts_with(marker)).then(|| &trimmed[..run])
    })
}

/// The info string of a fenced code block's opening `line` after its `fence`: the rest of the
/// line, trimmed as in JavaScript, with backslashes before Unicode punctuation and symbols
/// dropped (chunk-3ng23a62.js, `uo`, `K` and `de`).
fn info(line: &str, fence: &str) -> String {
    static ESCAPE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\\([\p{P}\p{S}])").expect("fence label escape"));
    let label = javascript::trim(&line.trim_start()[fence.len()..]);
    if label.contains('\\') {
        ESCAPE.replace_all(label, "$1").into_owned()
    } else {
        label.to_owned()
    }
}

/// An unlabelled fenced block's code, each line's run from its first to its last glyph in the
/// `permission` colour (Markdown `Pt`, `/\S(?:.*\S)?/g`).
fn permission(code: &str) -> Chars {
    let mut chars = Chars::new();
    for (index, line) in code.split('\n').enumerate() {
        if index > 0 {
            chars.push(('\n', None));
        }
        let (start, end) = (line.len() - line.trim_start().len(), line.trim_end().len());
        for (at, c) in line.char_indices() {
            chars.push((c, (start..end).contains(&at).then_some(Mark::Code)));
        }
    }
    chars
}

fn closes(line: &str, fence: &str) -> bool {
    line.trim_start().starts_with(fence) && line.trim().chars().all(|c| fence.contains(c))
}

/// The text of a fenced code block from its opening fence at `at`, and the line after its
/// closing fence (or the end).
fn code(lines: &[&str], at: usize, fence: &str) -> (String, usize) {
    let mut text = Vec::new();
    let mut next = at + 1;
    while next < lines.len() {
        let line = lines[next];
        next += 1;
        if closes(line, fence) {
            break;
        }
        text.push(line);
    }
    (text.join("\n"), next)
}

/// The text of an ATX heading.
fn heading(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let level = trimmed.len() - trimmed.trim_start_matches('#').len();
    if !(1..=6).contains(&level) {
        return None;
    }
    let rest = &trimmed[level..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    Some(rest.trim().trim_end_matches('#').trim_end())
}

/// A list item: the spaces before its marker, its number (none for a bullet), the width of its
/// marker as written and its text.
fn item(line: &str) -> Option<(usize, Option<u64>, usize, &str)> {
    let rest = &line[indent(line)..];
    if let Some(text) = ["- ", "* ", "+ "]
        .iter()
        .find_map(|marker| rest.strip_prefix(marker))
    {
        return Some((indent(line), None, 1, text));
    }
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let after = &rest[digits..];
    match (digits, after.chars().next()) {
        (1..=9, Some('.' | ')')) if after[1..].starts_with(' ') => Some((
            indent(line),
            rest[..digits].parse().ok(),
            digits + 1,
            &after[2..],
        )),
        _ => None,
    }
}

/// A row of a list: its cells, whether it is a fence's code, a quote's or a table's, which the
/// reply wraps, and when the list wrapped it itself how it continues the row above it.
type ListRow = (Chars, bool, Option<Join>);

/// An open list: the column its items' text starts at in the source, the column its markers
/// are drawn at, the width of the marker drawn last, and its first and next number (none for
/// bullets).
struct Open {
    content: usize,
    column: usize,
    marker: usize,
    numbers: Option<(u64, u64)>,
}

/// The rows of the list that starts at `at`, and the line after it. An item whose marker is at
/// or past the text of the item before it starts a list nested in that item, drawn one column
/// past that item's marker; a numbered item is drawn with its list's first number and its place
/// in the list, as a letter in a list nested once and a roman numeral in one nested twice
/// (chunk-8ztk2q1k.js, x4i; reply-wrap-and-markdown.json, md-lists). When `continued`, the lines
/// directly after an item's text belong to it ([`held`]): text stands under the item's, a block
/// quote and a table at the list's edge, and a blank row parts a table from the next item of an
/// open list (list-continuation-120x40.json; chunk-jqy333nh.js, `Ki` and `io`).
#[expect(
    clippy::cognitive_complexity,
    reason = "One walk over the list's lines with a stack of open lists, which numbering, markers, code blocks and blank rows all change."
)]
fn list(
    lines: &[&str],
    at: usize,
    width: usize,
    fences: &mut Fences,
    continued: bool,
) -> (Vec<ListRow>, usize) {
    // A quote is one text with the lists in it.
    let own = fences.own && continued;
    let mut open: Vec<Open> = Vec::new();
    let mut after_table = false;
    let mut rows = Vec::new();
    let mut next = at;
    while let Some((spaces, number, written, text)) = lines.get(next).and_then(|line| item(line)) {
        let depth = open
            .iter()
            .take_while(|list| list.content <= spaces)
            .count();
        let parted = std::mem::take(&mut after_table);
        open.truncate(depth + 1);
        if open
            .get(depth)
            .is_some_and(|list| list.numbers.is_some() != number.is_some())
        {
            open.truncate(depth);
        }
        match open.get_mut(depth) {
            Some(list) => {
                if parted {
                    rows.push((Vec::new(), false, None));
                }
                if let Some((_, next)) = &mut list.numbers {
                    *next += 1;
                }
            }
            None => {
                let column = open.last().map_or(0, |list| list.column + list.marker + 1);
                open.push(Open {
                    content: 0,
                    column,
                    marker: 0,
                    numbers: number.map(|first| (first, first)),
                });
            }
        }
        let list = &mut open[depth];
        let marker = match list.numbers {
            None => "-".to_owned(),
            Some((first, number)) => format!("{}.", numeral(depth, first, number)),
        };
        list.content = spaces + written + 1;
        list.marker = marker.width();
        let list = &open[depth];
        let hanging = list.column + list.marker + 1;
        let starts_code = fences.highlighting.is_some() && fence(text).is_some() && !indented(text);
        if starts_code {
            let row = format!("{}{marker}", " ".repeat(list.column));
            rows.push((unmarked(&row), false, None));
        } else {
            next += 1;
            let continued =
                continued && !blank(text) && !interrupts_item(text) && quote(text).is_none();
            let mut body = vec![text.to_owned()];
            let mut closed = indented(text) || text.trim_start().starts_with('#');
            while let Some(line) = held(lines, next, &open).filter(|_| continued) {
                if line.lazy && closed
                    || line.starts_quote()
                    || line.starts_table(lines, next, fences.tables)
                {
                    break;
                }
                closed = line.deep || line.text.trim_start().starts_with('#');
                body.push(line.text);
                next += 1;
            }
            let last = body.len() - 1;
            for (at, text) in body.iter().enumerate() {
                let text = match at < last && text.ends_with("  ") {
                    true => text.trim_end_matches(' '),
                    false => text,
                };
                let mut text = inline_marked(text, false);
                for (_, mark) in &mut text {
                    if !matches!(mark, Some(Mark::Link(_))) {
                        *mark = None;
                    }
                }
                for (index, (row, join)) in wrapped(text, width.saturating_sub(hanging))
                    .into_iter()
                    .enumerate()
                {
                    let prefix = match (at, index) {
                        (0, 0) => format!("{}{marker} ", " ".repeat(list.column)),
                        _ => " ".repeat(hanging),
                    };
                    let mut line = unmarked(&prefix);
                    if own {
                        let edge = match (at, index) {
                            (0, 0) => own_colours::FRESH,
                            _ => own_colours::EDGE,
                        };
                        line.push((edge, None));
                    }
                    line.extend(row);
                    let join = join.map(|join| Join {
                        column: hanging,
                        ..join
                    });
                    rows.push((line, false, join));
                }
            }
            while let Some(line) = held(lines, next, &open).filter(|_| continued) {
                let (block, end) = if line.starts_quote() {
                    held_quote(lines, next, &open, fences)
                } else if line.starts_table(lines, next, fences.tables) {
                    let (table, end) = held_table(lines, next, fences.tables);
                    (table.iter().map(|row| unmarked(row)).collect(), end)
                } else {
                    break;
                };
                after_table = !line.starts_quote();
                rows.extend(block.into_iter().map(|row| (row, true, None)));
                next = end;
            }
        }
        if fences.highlighting.is_some() {
            let mut opening = starts_code.then_some(text);
            loop {
                let start = skip(lines, next, blank);
                let Some(line) = opening.take().or_else(|| {
                    let line = *lines.get(start)?;
                    (indent(line) >= list.content).then(|| &line[list.content..])
                }) else {
                    break;
                };
                if fences.tables == Tables::Sentences
                    && !indented(line)
                    && is_table(lines, start, fences.tables)
                {
                    if start > next {
                        rows.push((Vec::new(), false, None));
                    }
                    let (table, end) = held_table(lines, start, fences.tables);
                    rows.extend(table.iter().map(|row| (unmarked(row), true, None)));
                    after_table = true;
                    next = end;
                    continue;
                }
                let Some(marker) = fence(line).filter(|_| !indented(line)) else {
                    break;
                };
                if start > next {
                    rows.push((Vec::new(), false, None));
                }
                let (body, end) = list_code(lines, start, list.content, line, marker);
                let code = fences.nested(&info(line, marker), &body);
                rows.extend(code.into_iter().map(|row| (row, true, None)));
                next = end;
            }
        }
        let after = skip(lines, next, blank);
        let goes_on = |(spaces, number, _, _): (usize, Option<u64>, usize, &str)| {
            let depth = open
                .iter()
                .take_while(|list| list.content <= spaces)
                .count();
            depth > 0 || open[0].numbers.is_some() == number.is_some()
        };
        if after > next
            && lines
                .get(after)
                .and_then(|line| item(line))
                .is_some_and(goes_on)
        {
            next = after;
        }
    }
    (rows, next)
}

/// A line that belongs to the item before it.
struct Held {
    /// The line without the indentation the item takes.
    text: String,
    /// Whether it starts before the item's text.
    lazy: bool,
    /// Whether it was indented as code, which is text directly after text.
    deep: bool,
}

impl Held {
    fn starts_quote(&self) -> bool {
        !self.deep && quote(&self.text).is_some()
    }

    /// Whether a table starts at this line, `at` of `lines`.
    fn starts_table(&self, lines: &[&str], at: usize, tables: Tables) -> bool {
        !self.deep && is_table(lines, at, tables)
    }
}

/// Line `at` as the innermost of the `open` items holds it, none when it is blank or starts a
/// block that ends the item's text. Each item takes its own indentation from a line that has it,
/// and a line of four more spaces loses those (chunk-3ng23a62.js, `ze`;
/// list-continuation-120x40.json, indents and indent-seven).
fn held(lines: &[&str], at: usize, open: &[Open]) -> Option<Held> {
    let line = lines.get(at)?;
    let rest = line.trim_start_matches([' ', '\t']);
    let mut spaces: usize = line[..line.len() - rest.len()]
        .chars()
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum();
    let mut lazy = false;
    let mut outer = 0;
    for list in open {
        let own = list.content - outer;
        lazy = spaces < own;
        if !lazy {
            spaces -= own;
        }
        outer = list.content;
    }
    let deep = spaces >= 4;
    let ends = match deep {
        true => starts_item(rest),
        false => interrupts_item(rest) || lazy && (rest.starts_with('#') || starts_tag(rest)),
    };
    if rest.is_empty() || ends {
        return None;
    }
    if deep {
        spaces -= 4;
    }
    Some(Held {
        text: format!("{}{rest}", " ".repeat(spaces)),
        lazy,
        deep,
    })
}

/// Whether `text` starts with a list's marker, also one without text or with a tab after it.
fn starts_item(text: &str) -> bool {
    item(&format!("{} ", text.replacen('\t', " ", 1))).is_some()
}

/// Whether `text` starts with markup, which ends an item only on a line that starts before the
/// item's text (chunk-3ng23a62.js, `Yr`).
fn starts_tag(text: &str) -> bool {
    text.strip_prefix('<').is_some_and(|tag| {
        tag.starts_with("!--")
            || tag.starts_with(|c: char| c.is_ascii_alphabetic()) && tag.contains('>')
    })
}

/// Whether `text` starts a block that is no part of an item's text: an item, a heading, a fence
/// or a rule (chunk-3ng23a62.js, `Yr`). A block quote and a table are the item's own.
fn interrupts_item(text: &str) -> bool {
    let rule = ['-', '_', '*'].iter().any(|&mark| {
        text.starts_with(mark)
            && text.matches(mark).count() >= 3
            && text.chars().all(|c| c == mark || c == ' ')
    });
    rule || starts_item(text) || heading(text).is_some() || fence(text).is_some()
}

/// The rows of the block quote an item holds from `at`, and the line after it. The line after
/// the quote's text belongs to that text (list-continuation-120x40.json, quote-line). The
/// comparator draws the quote as text, so a row it wraps to has no bar (quote-long).
fn held_quote(
    lines: &[&str],
    at: usize,
    open: &[Open],
    fences: &mut Fences,
) -> (Vec<Chars>, usize) {
    let mut quotes: Vec<String> = Vec::new();
    let mut in_text = false;
    let mut next = at;
    while let Some(line) = held(lines, next, open) {
        if line.starts_quote() {
            let text = line.text.trim_start_matches([' ', '>']);
            in_text = !blank(text) && !interrupts_item(text);
            quotes.push(quote(&line.text).unwrap_or_default().to_owned());
        } else if in_text {
            quotes.push(line.text);
        } else {
            break;
        }
        next += 1;
    }
    let quotes = quotes.iter().map(String::as_str).collect();
    let mut rows = trim_quote(quoted(quotes, 1, fences));
    for row in rows.iter_mut().filter(|row| !row.is_empty()) {
        row.splice(..0, unmarked("▎ "));
    }
    (rows, next)
}

/// A list item loses its indentation before lexing. An indented backtick fence also
/// removes its own indentation from the code (chunk-3ng23a62.js `ze` and `uo`).
fn list_code(
    lines: &[&str],
    start: usize,
    content: usize,
    opening: &str,
    marker: &str,
) -> (String, usize) {
    let extra = if marker.starts_with('`') {
        indent(opening)
    } else {
        0
    };
    let mut body = Vec::new();
    let mut next = start + 1;
    while let Some(&line) = lines.get(next) {
        if indent(line) < content && !blank(line) {
            break;
        }
        let part = &line[indent(line).min(content)..];
        next += 1;
        if closes(part, marker) {
            break;
        }
        body.push(if indent(part) >= extra {
            &part[extra..]
        } else {
            part
        });
    }
    (body.join("\n"), next)
}

/// An item's number in a list nested `depth` times whose first number is `first`.
fn numeral(depth: usize, first: u64, number: u64) -> String {
    match depth {
        1 if first >= 1 => {
            let mut letters = String::new();
            let mut left = number;
            while left > 0 {
                left -= 1;
                letters.insert(0, char::from(b'a' + (left % 26) as u8));
                left /= 26;
            }
            letters
        }
        2 if first >= 1 && number <= 3999 => {
            const ROMAN: [(u64, &str); 13] = [
                (1000, "m"),
                (900, "cm"),
                (500, "d"),
                (400, "cd"),
                (100, "c"),
                (90, "xc"),
                (50, "l"),
                (40, "xl"),
                (10, "x"),
                (9, "ix"),
                (5, "v"),
                (4, "iv"),
                (1, "i"),
            ];
            let mut roman = String::new();
            let mut left = number;
            for (value, numeral) in ROMAN {
                while left >= value {
                    roman.push_str(numeral);
                    left -= value;
                }
            }
            roman
        }
        _ => number.to_string(),
    }
}

/// The text of a block quote's line: after up to three spaces, '>' and the space after it.
fn quote(line: &str) -> Option<&str> {
    let rest = line[indent(line).min(3)..].strip_prefix('>')?;
    Some(rest.strip_prefix([' ', '\t']).unwrap_or(rest))
}

/// Quotes drop leading line ends and trailing whitespace.
fn trim_quote(mut rows: Vec<Chars>) -> Vec<Chars> {
    while let Some(last) = rows.last_mut() {
        while last.last().is_some_and(|(c, _)| c.is_whitespace()) {
            last.pop();
        }
        if !last.is_empty() {
            break;
        }
        rows.pop();
    }
    let first = rows.iter().take_while(|line| line.is_empty()).count();
    rows.drain(..first);
    rows
}

/// The lines of an option's preview as the question dialog's box draws them (chunk-7efwbsvy.js,
/// `vje`; tests/fixtures/terminal/question-preview-format-120x40.json): the text a block quote
/// holds ([`quoted`]), a heading and a list as their text and a table drawn with '|' and '-',
/// without the line ends it starts with or the whitespace it ends with.
pub fn preview(text: &str) -> Vec<String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let rows = quoted(
        text.split('\n').collect(),
        1,
        &mut Fences::new(None, Tables::Natural),
    );
    let rows = trim_quote(rows);
    if rows.is_empty() {
        return vec![String::new()];
    }
    rows.into_iter()
        .map(|line| line.into_iter().map(|c| c.0).collect())
        .collect()
}

/// The text of the lines a block quote inside `quotes - 1` others holds, as the comparator
/// gathers it: a paragraph's or code's text and a line end, a heading's and two, one line end
/// for a run of blank lines, a list's items as lines ([`list`], not wrapped), a table's lines
/// ([`quoted_table`]) and a blank one in place of the empty lines after it, and the text of the
/// quotes inside it. A line that is not blank comes after the bars of the quotes inside the
/// first, [`BARS`] less one at most. A quote that holds nothing but another is entered in a
/// loop, so that a line of many '>' takes no stack.
fn quoted(mut lines: Vec<&str>, mut quotes: usize, fences: &mut Fences) -> Vec<Chars> {
    while quotes < NESTING && lines.iter().all(|line| quote(line).is_some()) {
        lines = lines.into_iter().filter_map(quote).collect();
        quotes += 1;
    }
    let bars = "▎ ".repeat(quotes.min(BARS) - 1);
    let mut text = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        let plain = |(text, next): (String, usize)| {
            (text.split('\n').map(unmarked).collect::<Vec<_>>(), next)
        };
        let (mut block, next) = if blank(line) {
            (vec![Vec::new()], skip(&lines, at, blank))
        } else if indented(line) {
            plain(indented_code(&lines, at))
        } else if let Some(fence) = fence(line) {
            let (code, next) = code(&lines, at, fence);
            (fences.nested(&info(line, fence), &code), next)
        } else if let Some(title) = heading(line) {
            let title = format!("{}\n", inline(title));
            plain((title, skip(&lines, at + 1, str::is_empty)))
        } else if is_table(&lines, at, fences.tables) {
            let (rows, next) = held_table(&lines, at, fences.tables);
            let table = format!("{}\n", rows.join("\n"));
            plain((table, skip(&lines, next, str::is_empty)))
        } else if quote(line).is_some() && quotes == NESTING {
            plain((unnested(&lines[at..]), lines.len()))
        } else if quote(line).is_some() {
            let next = skip(&lines, at, |line| quote(line).is_some());
            let held = lines[at..next].iter().filter_map(|line| quote(line));
            text.extend(quoted(held.collect(), quotes + 1, fences));
            at = next;
            continue;
        } else if item(line).is_some() {
            let (rows, next) = list(&lines, at, usize::MAX, fences, false);
            (rows.into_iter().map(|(row, ..)| row).collect(), next)
        } else {
            plain(paragraph(&lines, at, fences.tables))
        };
        for line in &mut block {
            if !bars.is_empty() && line.iter().any(|(c, _)| !matches!(c, ' ' | '\t')) {
                line.splice(..0, unmarked(&bars));
            }
        }
        text.extend(block);
        at = next;
    }
    text
}

/// The lines of the table that starts at `at` in a quote or a list's item, and the line after it.
/// Read as sentences, it reads every row: only a table outside them counts the rows after the
/// first [`fit::ROWS`].
fn held_table(lines: &[&str], at: usize, tables: Tables) -> (Vec<String>, usize) {
    match tables {
        Tables::Sentences => sentences(lines, at, usize::MAX),
        Tables::Natural | Tables::Fitted | Tables::Within(_) => quoted_table(lines, at),
    }
}

/// The rows of the table that starts at `at` as words, and the line after it: each row's cells
/// after their headers, `State: ready.`, or alone where the column has no header, each ended as a
/// sentence is; the headers when it has no rows; and after the first `most` rows how many follow
/// (chunk-8ztk2q1k.js, `P4i`; fixtures/terminal/screen-reader-tables-120x40.json).
fn sentences(lines: &[&str], at: usize, most: usize) -> (Vec<String>, usize) {
    let words = |cell: &String| {
        let text = inline(cell);
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let ended = |text: String| {
        let end = text.trim_end_matches(['"', '\'', ')', ']']);
        match end.ends_with(['.', '!', '?', '…']) {
            true => text,
            false => format!("{text}."),
        }
    };
    let headers: Vec<String> = parted(lines[at]).iter().map(words).collect();
    let body: Vec<&str> = table_body(lines, at).collect();
    let next = at + 2 + body.len();
    if body.is_empty() {
        let headers = headers.into_iter().filter(|header| !header.is_empty());
        let row = headers.map(ended).collect::<Vec<_>>().join(" ");
        return (vec![row], next);
    }
    let mut rows = Vec::new();
    for line in body.iter().take(most) {
        let mut cells = parted(line).into_iter();
        let parts = headers.iter().filter_map(|header| {
            let value = cells.next().map_or_else(String::new, |cell| words(&cell));
            match (header.is_empty(), value.is_empty()) {
                (true, true) => None,
                (true, false) => Some(ended(value)),
                (false, _) => Some(ended(format!("{header}: {value}"))),
            }
        });
        let row = parts.collect::<Vec<_>>().join(" ");
        rows.extend((!row.is_empty()).then_some(row));
    }
    let hidden = body.len().saturating_sub(most);
    rows.extend((hidden > 0).then(|| fit::more(hidden)));
    (rows, next)
}

/// The rows under the delimiter row of the table that starts at `at`.
fn table_body<'a>(lines: &'a [&'a str], at: usize) -> impl Iterator<Item = &'a str> {
    let rows = lines[at + 2..].iter().copied();
    rows.take_while(|line| line.trim().starts_with('|'))
}

/// The lines of the table that starts at `at` as a block quote holds it, and the line after it
/// (chunk-8ztk2q1k.js, the `table` case of `Pt`): a row is '|' around its cells, a space on each
/// side of a cell, each column as wide as its widest cell and at least three cells, a cell at
/// the left, the right or the middle of its column as the delimiter row's colons say; a row of
/// '-' follows the first.
fn quoted_table(lines: &[&str], at: usize) -> (Vec<String>, usize) {
    let mut table: Vec<Vec<String>> =
        vec![cells(lines[at]).iter().map(|cell| inline(cell)).collect()];
    let mut next = at + 2;
    while let Some(line) = lines.get(next).filter(|line| line.trim().starts_with('|')) {
        table.push(cells(line).iter().map(|cell| inline(cell)).collect());
        next += 1;
    }
    let delimiters = cells(lines[at + 1]);
    fn cell(row: &[String], column: usize) -> &str {
        row.get(column).map_or("", String::as_str)
    }
    let widths: Vec<usize> = (0..table[0].len())
        .map(|column| {
            let widest = table.iter().map(|row| cell(row, column).width()).max();
            widest.unwrap_or(0).max(3)
        })
        .collect();
    let mut rows: Vec<String> = table
        .iter()
        .map(|row| {
            let mut line = String::from("|");
            for (column, width) in widths.iter().enumerate() {
                let text = cell(row, column);
                let room = width - text.width();
                let delimiter = delimiters.get(column).map_or("", String::as_str);
                let left = match (delimiter.starts_with(':'), delimiter.ends_with(':')) {
                    (true, true) => room / 2,
                    (false, true) => room,
                    _ => 0,
                };
                line.push_str(&format!(
                    " {}{text}{} |",
                    " ".repeat(left),
                    " ".repeat(room - left)
                ));
            }
            line
        })
        .collect();
    let rule: Vec<String> = widths.iter().map(|width| "-".repeat(width + 2)).collect();
    rows.insert(1, format!("|{}|", rule.join("|")));
    (rows, next)
}

/// The text of `lines`, the first of which starts a block quote where no more nest, as the
/// comparator reads them (chunk-8ztk2q1k.js, `re`): one paragraph, each line without the spaces
/// and tabs it starts with, the ones among the '>' it starts with drawn as one space, and a run
/// of blank lines as one.
fn unnested(lines: &[&str]) -> String {
    let mut text: Vec<String> = Vec::new();
    for line in lines {
        let rest = line.trim_start_matches([' ', '\t', '>']);
        let mut marks = String::new();
        for c in line[..line.len() - rest.len()].chars() {
            match c {
                '>' => marks.push('>'),
                _ if marks.is_empty() || marks.ends_with(' ') => {}
                _ => marks.push(' '),
            }
        }
        let line = inline(&format!("{marks}{rest}"));
        if !(line.is_empty() && text.last().is_some_and(String::is_empty)) {
            text.push(line);
        }
    }
    text.join("\n")
}

/// The text of the paragraph that starts at `at`, and the line after it: its lines as they are
/// written, but two or more spaces directly before the paragraph's next line are a hard break,
/// drawn without them (chunk-3ng23a62.js, Hi; evidence 4b34a15c-e023-49d6-a847-70c41febc9f7,
/// cases iw-sp2-m and iw-sp2-80-m). Any other whitespace there stays, so after a full row it
/// wraps to a blank row (fixtures/terminal/reply-tab-before-line-break.json). A blank line, a
/// fence, a heading, a block quote, a bullet or an item numbered 1 ends the paragraph
/// (chunk-3ng23a62.js, Fe).
fn paragraph(lines: &[&str], at: usize, tables: Tables) -> (String, usize) {
    let (text, next) = paragraph_marked(lines, at, false, tables);
    (text.into_iter().map(|(c, _)| c).collect(), next)
}

/// As [`paragraph`], with each character's mark ([`inline_marked`]).
fn paragraph_marked(lines: &[&str], at: usize, struck: bool, tables: Tables) -> (Chars, usize) {
    let interrupts = |next: usize| {
        let line = lines[next];
        blank(line)
            || indent(line) <= 3
                && (fence(line).is_some()
                    || heading(line).is_some()
                    || quote(line).is_some()
                    || is_table(lines, next, tables)
                    || item(line).is_some_and(|(_, number, _, _)| number.is_none_or(|n| n == 1)))
    };
    let next = (at + 1..lines.len())
        .find(|&next| interrupts(next))
        .unwrap_or(lines.len());
    let mut text = Chars::new();
    for (line, line_text) in lines.iter().enumerate().take(next).skip(at) {
        if line > at {
            text.push(('\n', None));
        }
        text.extend(if line + 1 < next && line_text.ends_with("  ") {
            inline_marked(line_text.trim_end_matches(' '), struck)
        } else {
            inline_marked(line_text, struck)
        });
    }
    (text, next)
}

/// Whether a table starts at `at`: a row of cells, then a delimiter row of as many cells, as the
/// reference's lexer reads one (chunk-8ztk2q1k.js `table`: `Gvo(delimiter).length` against
/// `Gvo(Te(header)).length`). One that is read as [`sentences`] has no row with a filled cell after
/// the header's last column, which makes the lines a paragraph for that lexer (the same function;
/// screen-reader-tables-120x40.json, extra).
fn is_table(lines: &[&str], at: usize, tables: Tables) -> bool {
    let row = |line: &str| line.trim().starts_with('|');
    let delimiter = |line: &str| {
        let cells = cells(line);
        !cells.is_empty()
            && cells.iter().all(|cell| {
                cell.contains('-') && cell.chars().all(|c| matches!(c, '-' | ':' | ' '))
            })
    };
    row(lines[at])
        && lines
            .get(at + 1)
            .is_some_and(|line| delimiter(line) && counted_cells(line) == counted_cells(lines[at]))
        && (tables != Tables::Sentences || {
            let columns = counted_cells(lines[at]);
            table_body(lines, at).all(|line| {
                let mut extra = parted(line).into_iter().skip(columns);
                extra.all(|cell| cell.is_empty())
            })
        })
}

/// The number of cells the lexer counts in a row: a pipe that is escaped or stands in a code
/// span parts none, and the row's own first and last pipes open and close no cell
/// (chunk-3ng23a62.js `Gvo`, chunk-8ztk2q1k.js `Te`).
fn counted_cells(line: &str) -> usize {
    let line = line.trim();
    let pipes = pipes(line);
    let opens = usize::from(pipes.first() == Some(&0));
    let closes = usize::from(pipes.last().is_some_and(|&at| at + 1 == line.len()));
    (pipes.len() + 1).saturating_sub(opens + closes)
}

/// The cells of a row as [`counted_cells`] counts them, trimmed, an escaped pipe as a pipe.
fn parted(line: &str) -> Vec<String> {
    let line = line.trim();
    let mut cells = Vec::new();
    let mut from = 0;
    for at in pipes(line) {
        if at > 0 {
            cells.push(&line[from..at]);
        }
        from = at + 1;
    }
    if from < line.len() {
        cells.push(&line[from..]);
    }
    let cells = cells.into_iter();
    cells.map(|cell| cell.trim().replace("\\|", "|")).collect()
}

/// Where the pipes that part the cells of `line` stand.
fn pipes(line: &str) -> Vec<usize> {
    let line = line.as_bytes();
    let run = |at: usize| line[at..].iter().take_while(|&&b| b == b'`').count();
    // The end of the code span whose opening run of `length` backticks ends at `from`.
    let closed = |mut from: usize, length: usize| {
        while from < line.len() {
            match run(from) {
                0 => from += 1,
                found if found == length => return Some(from + found),
                found => from += found,
            }
        }
        None
    };
    let (mut pipes, mut at) = (Vec::new(), 0);
    while at < line.len() {
        match line[at] {
            b'\\' if line.get(at + 1) != Some(&b'`') => at += 2,
            b'`' => {
                let length = run(at);
                at = closed(at + length, length).unwrap_or(at + length);
            }
            b'|' => {
                pipes.push(at);
                at += 1;
            }
            _ => at += 1,
        }
    }
    pipes
}

/// The cells of a table row, trimmed.
fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    line.split('|').map(|cell| cell.trim().to_owned()).collect()
}

/// The rows of the table that starts at `at`, and the line after it: each column as wide as its
/// widest cell and a space on each side, the header's cells centered (the odd cell after them)
/// and the others left-aligned (reply-max-prose-width-120x40.json).
fn table(lines: &[&str], at: usize) -> (Vec<String>, usize) {
    let mut table: Vec<Vec<String>> =
        vec![cells(lines[at]).iter().map(|cell| inline(cell)).collect()];
    let mut next = at + 2;
    while let Some(line) = lines.get(next).filter(|line| line.trim().starts_with('|')) {
        table.push(cells(line).iter().map(|cell| inline(cell)).collect());
        next += 1;
    }
    let columns = table.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|column| {
            table
                .iter()
                .filter_map(|row| row.get(column))
                .map(|cell| cell.width())
                .max()
                .unwrap_or(0)
        })
        .collect();
    let rule = |left: &str, middle: &str, right: &str| {
        let parts: Vec<String> = widths.iter().map(|width| "─".repeat(width + 2)).collect();
        format!("{left}{}{right}", parts.join(middle))
    };
    let mut rows = vec![rule("┌", "┬", "┐")];
    for (index, row) in table.iter().enumerate() {
        if index > 0 {
            rows.push(rule("├", "┼", "┤"));
        }
        let parts: Vec<String> = widths
            .iter()
            .enumerate()
            .map(|(column, width)| {
                let cell = row.get(column).map_or("", String::as_str);
                let room = width - cell.width();
                let before = match index {
                    0 => room / 2,
                    _ => 0,
                };
                format!(
                    " {}{cell}{} ",
                    " ".repeat(before),
                    " ".repeat(room - before)
                )
            })
            .collect();
        rows.push(format!("│{}│", parts.join("│")));
    }
    rows.push(rule("└", "┴", "┘"));
    (rows, next)
}

/// Inline text with its markers removed: code spans as their text, links as their text, images
/// as their alt text and path in parentheses, and emphasis delimiters (`***`, `**`, `*` and the
/// same of `_`) that close later on the line; a backslash escapes the character after it.
fn inline(text: &str) -> String {
    inline_marked(text, false)
        .into_iter()
        .map(|(c, _)| c)
        .collect()
}

/// As [`inline`], with each character's mark: a code span's characters are code, and with
/// `struck` a `~~text~~` whose tildes close later on the line is drawn without them and struck
/// through (fixtures/terminal/colour-levels-120x40.json).
fn inline_marked(text: &str, struck: bool) -> Chars {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Chars::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if matches!(c, 'h' | 'H')
            && (at == 0 || !chars[at - 1].is_alphanumeric())
            && chars
                .get(at + 1)
                .is_some_and(|c| c.eq_ignore_ascii_case(&'t'))
        {
            let word: String = chars[at..]
                .iter()
                .copied()
                .take_while(|c| !c.is_whitespace() && !matches!(c, '<' | '>' | '`' | '"'))
                .collect();
            if let Some(url) = web_url(&word) {
                let mark = link_mark(url);
                out.extend(url.chars().map(|c| (c, mark.clone())));
                at += url.chars().count();
                continue;
            }
        }
        match c {
            '\\' if chars
                .get(at + 1)
                .is_some_and(|next| next.is_ascii_punctuation()) =>
            {
                out.push((chars[at + 1], None));
                at += 2;
            }
            '`' => match closing(&chars, at + 1, &['`']) {
                Some(end) => {
                    let code: String = chars[at + 1..end].iter().collect();
                    let mark = web_url(&code)
                        .filter(|url| *url == code)
                        .and_then(link_mark)
                        .unwrap_or(Mark::Code);
                    out.extend(code.chars().map(|c| (c, Some(mark.clone()))));
                    at = end + 1;
                }
                None => {
                    out.push((c, None));
                    at += 1;
                }
            },
            '!' if chars.get(at + 1) == Some(&'[') && link(&chars, at + 1).is_some() => {
                // An image: its alt text and its path in parentheses
                // (reply-wrap-and-markdown-more-120x40.json, extra-markdown-blocks).
                let (alt, path, end) = link(&chars, at + 1).unwrap_or_default();
                out.extend(inline_marked(&alt, struck));
                out.extend(format!(" ({path})").chars().map(|c| (c, None)));
                at = end;
            }
            '[' => match link(&chars, at) {
                Some((label, target, end)) => {
                    let mark = link_mark(&target);
                    out.extend(
                        inline_marked(&label, struck)
                            .into_iter()
                            .map(|(c, style)| (c, mark.clone().or(style))),
                    );
                    at = end;
                }
                None => {
                    out.push((c, None));
                    at += 1;
                }
            },
            '~' if struck && chars[at..].starts_with(&['~', '~']) => {
                let start = at + 2;
                let opens = chars.get(start).is_some_and(|next| !next.is_whitespace());
                match closing(&chars, start, &['~', '~'])
                    .filter(|&end| opens && end > start && !chars[end - 1].is_whitespace())
                {
                    Some(end) => {
                        let inner: String = chars[start..end].iter().collect();
                        out.extend(
                            inline_marked(&inner, struck)
                                .into_iter()
                                .map(|(c, mark)| (c, mark.or(Some(Mark::Struck)))),
                        );
                        at = end + 2;
                    }
                    None => {
                        out.extend([('~', None), ('~', None)]);
                        at = start;
                    }
                }
            }
            '*' | '_' => {
                let run = chars[at..].iter().take_while(|&&next| next == c).count();
                let marker = vec![c; run.min(3)];
                let start = at + marker.len();
                let opens = chars.get(start).is_some_and(|next| !next.is_whitespace())
                    && (c == '*' || at == 0 || !chars[at - 1].is_alphanumeric());
                match closing(&chars, start, &marker).filter(|&end| {
                    opens
                        && end > start
                        && !chars[end - 1].is_whitespace()
                        && (c == '*'
                            || chars
                                .get(end + marker.len())
                                .is_none_or(|after| !after.is_alphanumeric()))
                }) {
                    Some(end) => {
                        let inner: String = chars[start..end].iter().collect();
                        out.extend(inline_marked(&inner, struck));
                        at = end + marker.len();
                    }
                    None => {
                        out.extend(marker.iter().map(|&c| (c, None)));
                        at = start;
                    }
                }
            }
            _ => {
                out.push((c, None));
                at += 1;
            }
        }
    }
    out
}

/// Where `marker` next occurs in `chars` from `from`.
fn closing(chars: &[char], from: usize, marker: &[char]) -> Option<usize> {
    (from..chars.len()).find(|&at| chars[at..].starts_with(marker))
}

// OSC strings must never carry a terminator supplied by the reply.
fn link_mark(target: &str) -> Option<Mark> {
    (!target.is_empty() && !target.contains(char::is_control))
        .then(|| Mark::Link(Arc::from(target)))
}

fn web_url(word: &str) -> Option<&str> {
    let (scheme, _) = word.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let url = trim_url(word);
    url::Url::parse(url).ok().map(|_| url)
}

pub(super) fn trim_url(mut word: &str) -> &str {
    while let Some(last) = word.chars().next_back() {
        let unmatched = [(')', '('), (']', '['), ('}', '{')]
            .iter()
            .any(|&(close, open)| {
                last == close && word.matches(close).count() > word.matches(open).count()
            });
        if !unmatched && !".,;:!?".contains(last) {
            break;
        }
        word = &word[..word.len() - 1];
    }
    word
}

/// A link `[label](target)` starting at `at`: its label, its target and the index after it.
fn link(chars: &[char], at: usize) -> Option<(String, String, usize)> {
    let close = closing(chars, at + 1, &[']'])?;
    if chars.get(close + 1) != Some(&'(') {
        return None;
    }
    let end = closing(chars, close + 2, &[')'])?;
    Some((
        chars[at + 1..close].iter().collect(),
        chars[close + 2..end].iter().collect(),
        end + 1,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reference reads a table only where the delimiter row has as many cells as the header
    /// row, an escaped pipe and one in a code span splitting none (chunk-8ztk2q1k.js `table`,
    /// chunk-3ng23a62.js `Gvo`).
    #[test]
    fn a_table_needs_as_many_delimiter_cells_as_header_cells() {
        let drawn = |text: &str| super::rows(text, 80);
        let boxed = |rows: &[String]| rows.iter().any(|row| row.starts_with('┌'));
        for text in [
            "| a | b | c |\n|---|---|\n| 1 | 2 | 3 |",
            "| a | b |\n|---|---|---|\n| 1 | 2 |",
        ] {
            let rows = drawn(text);
            assert!(!boxed(&rows), "{rows:#?}");
            assert!(rows[0].starts_with("| a | b |"), "{rows:#?}");
        }
        for text in [
            "| a | b | c |\n|---|---|---|\n| 1 | 2 | 3 |",
            "| a | b\n|---|:--:",
            "| a \\| b | `x|y` |\n|---|---|",
        ] {
            let rows = drawn(text);
            assert!(boxed(&rows), "{text}: {rows:#?}");
        }
    }

    /// With highlighting off, a fenced block's first row is its language's name and the code
    /// follows it; a block with no language, and the rows without highlighting off, have none
    /// (fixtures/terminal/custom-themes-and-highlighting-120x40.json, codeHighlighting).
    #[test]
    fn without_highlighting_a_fenced_block_names_its_language() {
        let text = "Before.\n\n```rust\nfn main() {}\n```\n\n```\nplain\n```\n\nDone.";
        let (rows, marks) = marked(text, 118, 118, false, true);
        assert_eq!(
            rows,
            [
                "Before.",
                "",
                "rust",
                "fn main() {}",
                "",
                "plain",
                "",
                "Done."
            ]
        );
        assert_eq!(marks[2], [(0, 4, Mark::Language)]);
        assert!(marks[3].is_empty());
        // The whole info string, as the reference's lexer keeps it (chunk-3ng23a62.js, `uo`).
        let (first, languages) = marked("~~~ go extra\nx := 1\n~~~", 118, 118, false, true);
        assert_eq!(
            (first, languages),
            (
                vec!["go extra".into(), "x := 1".into()],
                vec![vec![(0, 8, Mark::Language)], vec![]]
            )
        );
        assert_eq!(
            super::rows(text, 118),
            ["Before.", "", "fn main() {}", "", "plain", "", "Done."]
        );
    }

    /// The reply of fixtures/terminal/reply-rendering-120x40.json's markdown variant (evidence
    /// ee1ce2ba-7464-47d5-aa8a-35a88bf3bb91, sse/markdown.sse), drawn after '● ' and two spaces.
    const MARKDOWN: &str = "# Release notes\n\nHere is **bold text**, *italic text* and \
                            `inline code` in one line.\n\n## Lists\n\n- First bullet\n- Second \
                            bullet with **bold**\n  - Nested bullet\n\n1. First step\n2. Second \
                            step\n3. Third step\n\n```python\ndef greet(name):\n    return \
                            f\"Hello, {name}!\"\n```\n\n| Name | Value |\n| --- | --- |\n| alpha \
                            | 1 |\n| beta | 22 |\n\nSee [the docs](https://example.com/docs) for \
                            more.";

    #[test]
    fn an_image_shows_its_alt_text_and_path_and_html_and_task_markers_stay() {
        // fixtures/terminal/reply-wrap-and-markdown-more-120x40.json, extra-markdown-blocks.
        let text = "> QUOTE_MARK\n\n![IMAGE_ALT](probe-image.png)\n\n<span>HTML_MARK</span>\n\n\
                    - [ ] TASK_OPEN\n- [x] TASK_DONE";
        assert_eq!(
            rows(text, 118),
            [
                "▎ QUOTE_MARK",
                "",
                "IMAGE_ALT (probe-image.png)",
                "",
                "<span>HTML_MARK</span>",
                "",
                "- [ ] TASK_OPEN",
                "- [x] TASK_DONE",
            ]
        );
    }

    #[test]
    fn a_list_goes_on_after_blank_lines_without_a_blank_row() {
        // fixtures/terminal/reply-wrap-and-markdown-more-120x40.json, ordered-list-numbers: the
        // items after a blank line go on with the list's numbers and no blank row; a paragraph
        // ends it, and an item numbered other than 1 does not interrupt that paragraph.
        let text = "1. LIST_ONE\n3. LIST_THREE\n7. LIST_SEVEN\n\n5. LIST_FIVE\n6. LIST_SIX\n\n\
                    LIST_PARA\n3. LIST_CONT\n\n1. LIST_OUTER\n   2. LIST_NEST\n      4. LIST_DEEP";
        assert_eq!(
            rows(text, 118),
            [
                "1. LIST_ONE",
                "2. LIST_THREE",
                "3. LIST_SEVEN",
                "4. LIST_FIVE",
                "5. LIST_SIX",
                "",
                "LIST_PARA",
                "3. LIST_CONT",
                "",
                "1. LIST_OUTER",
                "   b. LIST_NEST",
                "      iv. LIST_DEEP",
            ]
        );
    }

    /// A list's text rows are drawn as the list wraps them, also when the column is narrower
    /// than an item's marker and when an item is empty.
    #[test]
    fn list_rows_are_drawn_as_the_list_wraps_them() {
        assert_eq!(
            rows("2) second", 3),
            ["2. s", "   e", "   c", "   o", "   n", "   d"]
        );
        assert_eq!(rows("- \n- b", 20), ["- ", "- b"]);
    }

    #[test]
    fn markdown_is_drawn_without_its_markers() {
        assert_eq!(
            rows(MARKDOWN, 118),
            [
                "Release notes",
                "",
                "Here is bold text, italic text and inline code in one line.",
                "",
                "Lists",
                "",
                "- First bullet",
                "- Second bullet with bold",
                "  - Nested bullet",
                "",
                "1. First step",
                "2. Second step",
                "3. Third step",
                "",
                "def greet(name):",
                "    return f\"Hello, {name}!\"",
                "",
                "┌───────┬───────┐",
                "│ Name  │ Value │",
                "├───────┼───────┤",
                "│ alpha │ 1     │",
                "├───────┼───────┤",
                "│ beta  │ 22    │",
                "└───────┴───────┘",
                "",
                "See the docs for more.",
            ]
        );
    }

    #[test]
    fn markers_inside_words_and_unclosed_ones_stay() {
        assert_eq!(
            inline("snake_case_name and 2 * 3"),
            "snake_case_name and 2 * 3"
        );
        assert_eq!(inline("an *unclosed marker"), "an *unclosed marker");
        assert_eq!(inline(r"a \*literal\* star"), "a *literal* star");
        assert_eq!(inline("__strong__ and _em_"), "strong and em");
    }

    /// A reply of one line, `depth` '>' and a word, as the comparator drew it at 120x40
    /// (measured 2026-12-14 with the pseudo-console capture against the loopback mock, the
    /// setup of reply-wrap-and-markdown.json): a bar for each quote up to 16, a quote inside
    /// 100 others as text, and one bar on the rows the text wraps to. A line of 3000 overflowed
    /// the stack before.
    #[test]
    fn nested_block_quotes_draw_sixteen_bars_and_nest_a_hundred_deep() {
        let drawn = |depth: usize| rows(&format!("{} x", ">".repeat(depth)), 118);
        let bars = |count: usize| "▎ ".repeat(count);
        let marks = |count: usize| ">".repeat(count);
        let full = format!("▎ {}", marks(116));
        assert_eq!(drawn(2), ["▎ ▎ x"]);
        assert_eq!(drawn(5), [format!("{}x", bars(5))]);
        assert_eq!(drawn(16), [format!("{}x", bars(16))]);
        for depth in [17, 50, 100] {
            assert_eq!(drawn(depth), [format!("{}x", bars(16))], "{depth}");
        }
        assert_eq!(drawn(101), [format!("{}> x", bars(16))]);
        assert_eq!(drawn(102), [format!("{}>> x", bars(16))]);
        assert_eq!(
            drawn(500),
            [
                format!("{}{}", bars(16), marks(86)),
                full.clone(),
                full.clone(),
                format!("▎ {} x", marks(82)),
            ]
        );
        // At 80x24.
        let mut narrow = vec![format!("{}{}", bars(16), marks(46))];
        narrow.extend(vec![format!("▎ {}", marks(76)); 4]);
        narrow.push(format!("▎ {} x", marks(50)));
        assert_eq!(rows(&format!("{} x", marks(500)), 78), narrow);
        let mut thousand = vec![bars(16).trim_end().to_owned()];
        thousand.extend(vec![full.clone(); 7]);
        thousand.push(format!("▎ {} x", marks(88)));
        assert_eq!(drawn(1000), thousand);
        let mut three_thousand = vec![bars(16).trim_end().to_owned()];
        three_thousand.extend(vec![full; 25]);
        three_thousand.push("▎ x".to_owned());
        // On a quarter of the main thread's stack.
        let small = std::thread::Builder::new().stack_size(256 * 1024);
        let drawn = small.spawn(move || drawn(3000)).unwrap().join().unwrap();
        assert_eq!(drawn, three_thousand);
    }

    /// Quotes that each hold a line and the next quote are entered one call inside another, a
    /// hundred at most: 300 of them are drawn on a stack of the main thread's size. What the
    /// comparator draws for them was not measured.
    #[test]
    fn quotes_that_hold_text_and_a_quote_stay_within_the_stack() {
        let lines: Vec<String> = (1..=300)
            .map(|depth| format!("{} a", ">".repeat(depth)))
            .collect();
        let reply = lines.join("\n");
        let main = std::thread::Builder::new().stack_size(1024 * 1024);
        let drawn = main
            .spawn(move || rows(&reply, 118))
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(drawn[0], "▎ a");
    }

    /// Measured with the reply above's setup: '> ' written 103 times and a word, a list marker
    /// after 101 '>', and forty words after three.
    #[test]
    fn a_nested_quote_keeps_its_marks_past_the_limit_and_one_bar_on_wrapped_rows() {
        let bars = "▎ ".repeat(16);
        assert_eq!(
            rows(&format!("{}x", "> ".repeat(103)), 118),
            [format!("{bars}> > > x")]
        );
        assert_eq!(
            rows(&format!("{} - item", ">".repeat(101)), 118),
            [format!("{bars}> - item")]
        );
        let words = |range: std::ops::RangeInclusive<usize>| {
            let words: Vec<String> = range.map(|word| format!("word{word}")).collect();
            words.join(" ")
        };
        assert_eq!(
            rows(&format!(">>> {}", words(1..=40)), 118),
            [
                format!("▎ ▎ ▎ {}", words(1..=17)),
                format!("▎ {}", words(18..=33)),
                format!("▎ {}", words(34..=40)),
            ]
        );
    }

    /// The words `range` numbers, a space between them.
    fn words(range: std::ops::RangeInclusive<usize>) -> String {
        let words: Vec<String> = range.map(|word| format!("word{word}")).collect();
        words.join(" ")
    }

    /// Measured 2026-12-14 with the setup of the depths above, at 120x40: a list inside 20
    /// quotes has the 16 bars a paragraph there has, and the rows an item wraps to have one,
    /// with no indentation.
    #[test]
    fn a_list_inside_more_than_sixteen_quotes_has_sixteen_bars_and_one_on_wrapped_rows() {
        let bars = "▎ ".repeat(16);
        let marks = ">".repeat(20);
        let item = [
            format!("{bars}- {}", words(1..=13)),
            format!("▎ {}", words(14..=29)),
            format!("▎ {}", words(30..=40)),
        ];
        assert_eq!(rows(&format!("{marks} - {}", words(1..=40)), 118), item);
        let mut nested = vec![format!("{bars}- one"), format!("{bars}  - nested")];
        nested.extend(item);
        assert_eq!(
            rows(
                &format!(
                    "{marks} - one\n{marks}   - nested\n{marks} - {}",
                    words(1..=40)
                ),
                118
            ),
            nested
        );
        assert_eq!(
            rows(&format!("{} 1. n20", marks), 118),
            [format!("{bars}1. n20")]
        );
    }

    /// Measured as above: in a quote a list is text. The rows an item wraps to start under the
    /// quote's first bar, whatever the item's marker or nesting, and a table is drawn with '|'
    /// and '-', each column at least three cells wide and aligned as its delimiter says, with a
    /// blank row after it.
    #[test]
    fn a_quoted_list_wraps_as_text_and_a_quoted_table_is_drawn_with_pipes() {
        assert_eq!(
            rows(
                &format!("> - one\n>   - nested {}\n> - three", words(1..=40)),
                118
            ),
            [
                "▎ - one".to_owned(),
                format!("▎   - nested {}", words(1..=16)),
                format!("▎ {}", words(17..=32)),
                format!("▎ {}", words(33..=40)),
                "▎ - three".to_owned(),
            ]
        );
        assert_eq!(
            rows(&format!("> 1. {}\n> 2. two", words(1..=40)), 118),
            [
                format!("▎ 1. {}", words(1..=17)),
                format!("▎ {}", words(18..=33)),
                format!("▎ {}", words(34..=40)),
                "▎ 2. two".to_owned(),
            ]
        );
        assert_eq!(
            rows(&format!(">> - one\n>> - two {}", words(1..=40)), 118),
            [
                "▎ ▎ - one".to_owned(),
                format!("▎ ▎ - two {}", words(1..=16)),
                format!("▎ {}", words(17..=32)),
                format!("▎ {}", words(33..=40)),
            ]
        );
        assert_eq!(
            rows("> 1. one\n>    1. sub\n>    2. sub2\n> 2. two", 118),
            ["▎ 1. one", "▎    a. sub", "▎    b. sub2", "▎ 2. two"]
        );
        assert_eq!(
            rows(
                "> | name | value | x |\n> |:-:|--:|---|\n> | alpha beta | 1 | **b** |\n\
                 > | g | 22222 | |",
                118
            ),
            [
                "▎ |    name    | value | x   |",
                "▎ |------------|-------|-----|",
                "▎ | alpha beta |     1 | b   |",
                "▎ |     g      | 22222 |     |",
            ]
        );
        assert_eq!(
            rows(
                "> before\n> | a | b |\n> |---|---|\n> | 1 | 2 |\n>\n> after2",
                118
            ),
            [
                "▎ before",
                "▎ | a   | b   |",
                "▎ |-----|-----|",
                "▎ | 1   | 2   |",
                "▎ ",
                "▎ after2",
            ]
        );
        assert_eq!(
            rows(
                ">>> | a | b |\n>>> |---|---|\n>>> | 1 | 2 |\n>>>\n>>> end",
                118
            ),
            [
                "▎ ▎ ▎ | a   | b   |",
                "▎ ▎ ▎ |-----|-----|",
                "▎ ▎ ▎ | 1   | 2   |",
                "▎ ",
                "▎ ▎ ▎ end",
            ]
        );
        assert_eq!(
            rows("> text\n> - a\n>\n> after", 118),
            ["▎ text", "▎ - a", "▎ ", "▎ after"]
        );
    }

    /// Measured as above: a quote's lines and the quotes inside it are one text, so a staircase
    /// of quotes has no blank rows but the ones its source has, and those have one bar (drawn
    /// here with the space after it).
    #[test]
    fn a_staircase_of_quotes_has_no_blank_rows_of_its_own() {
        assert_eq!(rows("> a\n>> b\n>>> c", 118), ["▎ a", "▎ ▎ b", "▎ ▎ ▎ c"]);
        assert_eq!(
            rows("> a\n>\n>> b\n>>\n>>> c", 118),
            ["▎ a", "▎ ", "▎ ▎ b", "▎ ", "▎ ▎ ▎ c"]
        );
        let stairs: Vec<String> = (1..=20)
            .map(|depth| format!("{} s{depth}", ">".repeat(depth)))
            .collect();
        let drawn: Vec<String> = (1..=20)
            .map(|depth: usize| format!("{}s{depth}", "▎ ".repeat(depth.min(16))))
            .collect();
        assert_eq!(rows(&stairs.join("\n"), 118), drawn);
        assert_eq!(
            rows("> a\n>> b\n\nafter", 118),
            ["▎ a", "▎ ▎ b", "", "after"]
        );
    }

    #[test]
    fn paragraph_lines_keep_their_rows_and_wrap_at_words() {
        assert_eq!(rows("one two three\nfour", 8), ["one two", "three", "four"]);
    }

    /// The reply of fixtures/terminal/colour-levels-120x40.json at 118 columns: its rows, with
    /// the struck text's tildes only where strikethrough is not drawn, and the cells of its inline
    /// code, its unlabelled code block and its struck text.
    #[test]
    fn code_and_struck_text_are_marked() {
        const REPLY: &str = "# Style heading\n\nSome **bold words**, `inline code` and \
                             ~~struck text~~ here.\n\n```\ndef greet():\n    return \"hi\"\n```\n\n\
                             STYLE_REPLY_END";
        let (rows, marks) = marked(REPLY, 118, 118, true, false);
        assert_eq!(
            rows,
            [
                "Style heading",
                "",
                "Some bold words, inline code and struck text here.",
                "",
                "def greet():",
                "    return \"hi\"",
                "",
                "STYLE_REPLY_END",
            ]
        );
        let none: Vec<Marked> = Vec::new();
        assert_eq!(
            marks,
            [
                none.clone(),
                none.clone(),
                vec![(17, 28, Mark::Code), (33, 44, Mark::Struck)],
                none.clone(),
                vec![(0, 12, Mark::Code)],
                // From the first glyph (fixtures/terminal/colour-levels-120x40.json, row 13).
                vec![(4, 15, Mark::Code)],
                none.clone(),
                none,
            ]
        );
        let (rows, marks) = marked(REPLY, 118, 118, false, false);
        assert_eq!(
            rows[2],
            "Some bold words, inline code and ~~struck text~~ here."
        );
        assert_eq!(marks[2], [(17, 28, Mark::Code)]);
        assert_eq!(rows, super::rows(REPLY, 118));
    }

    /// With highlighting on, an info string no grammar answers to is drawn dim on a row of its
    /// own, also when its leading run chooses the grammar; one a grammar answers to, after its
    /// escapes are read, is not (Markdown `Pt`).
    #[test]
    fn a_label_no_grammar_answers_to_is_drawn_dim_before_the_code() {
        for (fence, label) in [
            ("```nosuch", Some("nosuch")),
            ("```rust,ignore", Some("rust,ignore")),
            ("``` rust ", None),
            ("```c\\+\\+", None),
            ("~~~ C\\#", None),
        ] {
            let close = &fence[..3];
            let (rows, marks) = marked(&format!("{fence}\nx\n{close}"), 118, 118, false, false);
            let expected: Vec<&str> = label.into_iter().chain(["x"]).collect();
            assert_eq!(rows, expected, "{fence}");
            let label_marks = label.map(|label| vec![(0, label.len(), Mark::Language)]);
            assert_eq!(marks[0], label_marks.unwrap_or_default(), "{fence}");
            assert!(marks.last().unwrap().is_empty(), "{fence}");
        }
    }

    #[test]
    fn a_fence_label_unescapes_unicode_punctuation_and_symbols_only() {
        let text = r"~~~rust\，\★\é
x
~~~";
        for plain in [true, false] {
            let (rows, marks) = marked(text, 118, 118, false, plain);
            assert_eq!(rows, [r"rust，★\é", "x"]);
            assert_eq!(marks[0], [(0, 9, Mark::Language)]);
        }
    }

    #[test]
    fn a_fence_label_uses_javascript_whitespace() {
        let text = "~~~\u{feff}rust\u{feff}\nx\n~~~";
        assert_eq!(marked(text, 118, 118, false, false).0, ["x"]);
        assert_eq!(marked(text, 118, 118, false, true).0, ["rust", "x"]);
    }

    #[test]
    fn indented_code_stays_plain_with_highlighting_enabled() {
        let code = Code {
            theme: Some("dark"),
            level: Level::TrueColour,
        };
        let calls = super::super::highlight::reply::engine_calls();
        let (rows, marks) = marked_with("    fn main() {}", 118, 118, false, code);
        assert_eq!(rows, ["fn main() {}"]);
        assert!(marks.iter().all(Vec::is_empty));
        assert_eq!(super::super::highlight::reply::engine_calls(), calls);
    }

    #[test]
    fn a_labelled_fence_and_unclosed_tildes_are_not_marked() {
        let (rows, marks) = marked(
            "```python\nx = 1\n```\n\na ~~b and ~~ c",
            40,
            40,
            true,
            false,
        );
        assert_eq!(rows, ["x = 1", "", "a ~~b and ~~ c"]);
        assert!(marks.iter().all(Vec::is_empty));
    }

    #[test]
    fn marks_follow_their_text_onto_wrapped_rows() {
        let (rows, marks) = marked("one `two three` four", 118, 9, true, false);
        assert_eq!(rows, ["one two", "three", "four"]);
        assert_eq!(marks[0], [(4, 7, Mark::Code)]);
        assert_eq!(marks[1], [(0, 5, Mark::Code)]);
        assert!(marks[2].is_empty());
    }
}
