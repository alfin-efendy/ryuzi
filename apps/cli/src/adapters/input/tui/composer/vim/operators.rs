//! Vim operators on the draft (F02 R50, vim-operators-120x40.json).
//! Motion destinations are character offsets. Edit ranges exclude their end,
//! including the line break in a whole line when there is one.

use std::ops::Range;

use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

use super::objects::{placeholder, scope, snap, OBJECTS};
use super::registers::enters_insert;
use super::{Command, Draft, Mode, Text, Vim, COUNT_CAP};

/// The last text cut or yanked. A linewise register always ends in a newline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Register {
    pub range: Range<usize>,
    pub text: String,
    pub linewise: bool,
}

/// The last change, which `.` repeats (chunk-d3cxpte3.js `recordChange`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Change {
    pub action: Action,
    pub count: usize,
    /// The text typed in the INSERT the change entered, typed again by its repeat; none when the
    /// change did not enter INSERT or INSERT has not ended (`insertedText`).
    pub inserted: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Action {
    Operator(char, Motion),
    Replace(char),
    Toggle,
    Delete,
    Substitute,
    Indent(char),
    Join,
    Visual {
        key: char,
        span: usize,
        linewise: bool,
        replacement: Option<char>,
    },
    /// Text typed in an INSERT that no change entered (`insert`).
    Insert(String),
    /// i, I, a or A (`insertCommand`).
    InsertCommand(char),
    /// o, or O for `true` (`openLine`).
    OpenLine(bool),
    /// p, or P for `false` (`paste`).
    Paste(bool),
    /// p or P over a selection (`visualPaste`): the register it put, the selection's span and
    /// kind, and whether the selection ended a line and stayed on one line.
    VisualPaste {
        content: Register,
        ends_line: bool,
        one_line: bool,
        span: usize,
        linewise: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Motion {
    Key(char),
    Find(char, char),
    Screen(char),
    FirstLine,
    /// A text object: inner or around, and its key.
    Object(bool, char),
}

impl Vim {
    /// A repeat records nothing. A change that entered INSERT waits there for its typed text.
    pub(super) fn record(&mut self, action: Action, count: usize) {
        if self.repeating {
            return;
        }
        self.insert_change = self.mode == Mode::Insert && enters_insert(&action);
        self.change = Some(Change {
            action,
            count,
            inserted: None,
        });
    }

    /// Qe, Cn, xn and Sn. A count on either side of an operator is capped
    /// separately. A leading zero after the operator is itself a motion.
    pub(super) fn operator_key(
        &mut self,
        command: Command,
        typed: Option<char>,
        draft: &mut Draft,
        width: usize,
    ) -> bool {
        let Some(key) = typed else { return false };
        match command {
            Command::Operator(op, prefix, suffix) => {
                if key.is_ascii_digit() && (key != '0' || suffix.is_some()) {
                    let digit = (key as u8 - b'0') as usize;
                    let n = (10 * suffix.unwrap_or(0) + digit).min(COUNT_CAP);
                    self.command = Command::Operator(op, prefix, Some(n));
                    return true;
                }
                let count = prefix.unwrap_or(1) * suffix.unwrap_or(1);
                let counted = prefix.is_some() || suffix.is_some();
                match key {
                    'i' | 'a' => self.command = Command::OperatorObject(op, count, key == 'i'),
                    'f' | 'F' | 't' | 'T' => self.command = Command::OperatorFind(op, count, key),
                    'g' => self.command = Command::OperatorG(op, count),
                    'G' => self.operate(
                        draft,
                        op,
                        Motion::Key(key),
                        if counted { count } else { 0 },
                        width,
                    ),
                    '%' if counted => {}
                    _ if key == op || "hl \u{8}jkwbeWBE0^$%".contains(key) => {
                        self.operate(draft, op, Motion::Key(key), count, width)
                    }
                    _ => {}
                }
            }
            Command::OperatorFind(op, count, find) => {
                self.operate(draft, op, Motion::Find(find, key), count, width);
            }
            Command::OperatorObject(op, count, inner) => {
                if OBJECTS.contains(key) {
                    self.operate(draft, op, Motion::Object(inner, key), count, width);
                }
            }
            Command::Object(inner) => {
                if OBJECTS.contains(key) {
                    self.select_object(draft, inner, key);
                }
            }
            Command::OperatorG(op, count) => match key {
                'g' => self.operate(draft, op, Motion::FirstLine, count, width),
                'j' | 'k' => self.operate(draft, op, Motion::Screen(key), count, width),
                _ => {}
            },
            Command::Indent(dir, count) => {
                if dir == key {
                    self.indent(draft, dir, count);
                }
            }
            Command::Replace(count) if self.mode == Mode::Normal => {
                self.characters(draft, Action::Replace(key), count)
            }
            Command::Replace(_) => self.visual_edit(draft, 'r', 1, Some(key)),
            Command::Idle | Command::Count(_) => {
                let prefix = match command {
                    Command::Count(n) => Some(n),
                    _ => None,
                };
                let count = prefix.unwrap_or(1);
                if key == 'r' {
                    self.command = Command::Replace(count);
                } else if self.mode != Mode::Normal {
                    if let Some(inner) = scope(key) {
                        self.command = Command::Object(inner);
                        return true;
                    }
                    if matches!(key, 'p' | 'P') {
                        self.visual_paste(draft);
                        return true;
                    }
                    if !"dcyxsXDCSRY~uU><oJ".contains(key) {
                        return false;
                    }
                    self.visual_edit(draft, key, count, None);
                } else {
                    match key {
                        'd' | 'c' | 'y' => self.command = Command::Operator(key, prefix, None),
                        '>' | '<' => self.command = Command::Indent(key, count),
                        'x' => self.characters(draft, Action::Delete, count),
                        's' => self.characters(draft, Action::Substitute, count),
                        '~' => self.characters(draft, Action::Toggle, count),
                        'J' => self.join(draft, count),
                        'C' | 'D' => self.operate(
                            draft,
                            key.to_ascii_lowercase(),
                            Motion::Key('$'),
                            1,
                            width,
                        ),
                        'S' => self.operate(draft, 'c', Motion::Key('c'), count, width),
                        'Y' => self.operate(draft, 'y', Motion::Key('y'), count, width),
                        'p' | 'P' => self.paste(draft, key == 'p', count),
                        '.' => self.repeat(prefix, draft, width),
                        _ => return false,
                    }
                }
            }
            _ => return false,
        }
        true
    }

    /// oe, ie, ve, Be and We. Logical vertical motions take whole lines.
    /// A screen motion takes the characters between the two offsets.
    pub(super) fn operate(
        &mut self,
        draft: &mut Draft,
        op: char,
        motion: Motion,
        count: usize,
        width: usize,
    ) {
        if let Motion::Object(inner, key) = motion {
            return self.object_edit(draft, op, inner, key, count);
        }
        let text = Text::new(draft.chars());
        let at = draft.cursor();
        let column = || {
            self.wanted
                .as_ref()
                .filter(|w| w.offset == at && w.text == text.chars)
                .map_or_else(|| text.column(at), |w| w.column)
        };
        let target = match motion {
            Motion::Find(find, key) => {
                let found = text.find(find, &[key], count, at);
                // A typed find is remembered even on a miss. A repeat calls
                // ve directly, which updates the last find only on a hit.
                if !self.repeating || found.is_some() {
                    self.last_find = Some((find, vec![key]));
                }
                let Some(to) = found else {
                    return;
                };
                let end = if matches!(find, 'F' | 'T') {
                    at
                } else {
                    text.next(to)
                };
                Target::chars(at.min(to)..end)
            }
            Motion::Screen(key) => {
                let rows = draft.rows(width);
                let mut to = at;
                for _ in 0..count {
                    let next = text.row_step(&rows, to, key == 'j');
                    if next == to {
                        // vn: when the rows run out, just move the cursor.
                        let found = text.screen(&rows, key == 'j', count, at, column());
                        let offset = text.rest(found.offset);
                        if offset != at {
                            self.wanted = found.column.map(|column| super::Wanted {
                                column,
                                offset,
                                text: text.chars.to_vec(),
                            });
                            draft.set_cursor(offset);
                        }
                        return;
                    }
                    to = next;
                }
                Target::chars(at.min(to)..at.max(to))
            }
            Motion::FirstLine | Motion::Key('G') => {
                let to = if count == 0 {
                    text.last_line()
                } else {
                    text.line(count)
                };
                text.lines_between(at, to, at.min(first_nonblank(&text, to)))
            }
            Motion::Key(key) if key == op => {
                if count > 1 && text.line_end(at) == text.chars.len() {
                    return;
                }
                let to = text.logical(true, count - 1, at, 0).unwrap_or(at);
                text.lines_between(at, to, at)
            }
            Motion::Key(key @ ('j' | 'k')) => {
                let Some(to) = text.logical(key == 'j', count, at, column()) else {
                    return;
                };
                text.lines_between(at, to, at.min(text.rest(to)))
            }
            Motion::Object(..) => unreachable!("a text object is edited above"),
            Motion::Key(key) => {
                let Some(target) = text.motion_target(op, key, count, at) else {
                    return;
                };
                // gn: an e, E or $ that takes nothing deletes nothing and records no change;
                // c and y empty the register.
                if target.range.is_empty() && !target.linewise && "eE$".contains(key) {
                    if op == 'd' {
                        self.enter_normal();
                        return;
                    }
                    self.register = Some(Register {
                        range: target.range.clone(),
                        text: String::new(),
                        linewise: false,
                    });
                }
                target
            }
        };
        self.edit(draft, op, target);
        if op != 'y' {
            self.record(Action::Operator(op, motion), count);
        }
    }

    /// Le and In: the operator on the text object `key` around the cursor. A yank of an inner
    /// pair that opens a line leaves the cursor on the line after it. With no object, only c with
    /// iw or iW on an empty draft acts: it enters INSERT. The count only decides those two cases.
    fn object_edit(&mut self, draft: &mut Draft, op: char, inner: bool, key: char, count: usize) {
        let text = Text::new(draft.chars());
        let motion = Motion::Object(inner, key);
        let Some(range) = text.object(key, inner, draft.cursor()) else {
            if op == 'c' && count == 1 && inner && text.chars.is_empty() && "wW".contains(key) {
                self.enter_normal();
                draft.set_cursor(0);
                self.start_insert(draft);
                self.record(Action::Operator(op, motion), count);
            }
            return;
        };
        let start = range.start;
        let opens_line = inner
            && count == 1
            && start > 0
            && "([{<".contains(text.chars[start - 1])
            && text.chars.get(start) == Some(&'\n');
        let from = snap(text.chars, start).start;
        let to = snap(text.chars, range.end).end;
        self.edit(draft, op, Target::chars(from..to));
        if op != 'y' {
            self.record(Action::Operator(op, motion), count);
        } else if opens_line {
            draft.set_cursor(start + 1);
        }
    }

    /// An and selectRange: a visual mode selects the text object `key` around the cursor, from
    /// its start to its last grapheme, and keeps its kind. No object leaves the selection.
    fn select_object(&mut self, draft: &mut Draft, inner: bool, key: char) {
        let text = Text::new(draft.chars());
        let Some(range) = text.object(key, inner, draft.cursor()) else {
            return;
        };
        let start = snap(text.chars, range.start);
        let mut from = start.start;
        let mut end = range.end;
        // A punctuation run can span the touching brackets of adjacent placeholders.
        // selectRange keeps only the one under the cursor in that case.
        if let Some(current) = placeholder(text.chars, draft.cursor()) {
            if start.end == current.start {
                from = current.start;
            }
            if snap(text.chars, end).start == current.end {
                end = current.end;
            }
        }
        let to = if end > from { text.prev(end) } else { from };
        self.anchor = from;
        self.wanted = None;
        draft.set_cursor(snap(text.chars, to).start);
    }

    /// Pe, Oe and St. Save the original range before splicing. Removing
    /// the last line consumes its preceding separator, but the separator
    /// does not belong to the register.
    pub(super) fn edit(&mut self, draft: &mut Draft, op: char, target: Target) {
        let Target {
            range,
            linewise,
            yank_at,
            ..
        } = target;
        let (start, end) = (range.start, range.end);
        let chars = draft.chars();
        let mut text: String = chars[range.clone()].iter().collect();
        // A selection (St) adds no second line break for the draft's empty last line.
        if linewise && (!text.ends_with('\n') || (target.trailing_empty && !target.selection)) {
            text.push('\n');
        }
        if !text.is_empty() || op == 'y' {
            self.register = Some(Register {
                range,
                text,
                linewise,
            });
        }
        self.enter_normal();
        match op {
            'y' => draft.set_cursor(Text::new(chars).rest(yank_at)),
            'c' => {
                let keep_break =
                    linewise && end > start && chars[end - 1] == '\n' && !target.trailing_empty;
                draft.replace(start, end, if keep_break { "\n" } else { "" });
                draft.set_cursor(start);
                self.start_insert(draft);
            }
            'd' => {
                // St takes the line break before selected lines that end the draft.
                let last = linewise
                    && end == chars.len()
                    && if target.selection {
                        start > 0
                    } else {
                        end == start || chars[end - 1] != '\n' || target.trailing_empty
                    };
                let from = if last { start.saturating_sub(1) } else { start };
                draft.replace(from, end, "");
                let text = Text::new(draft.chars());
                let to = if linewise {
                    first_nonblank(&text, if last { text.last_line() } else { start })
                } else {
                    text.rest(start)
                };
                draft.set_cursor(to);
            }
            _ => unreachable!(),
        }
    }

    /// Se, ke, Ve and Me stop at a line break. Only r requires the
    /// entire count to fit.
    pub(super) fn characters(&mut self, draft: &mut Draft, action: Action, count: usize) {
        let text = Text::new(draft.chars());
        let start = draft.cursor();
        let end = text.line_end(start);
        let mut to = start;
        for _ in 0..count {
            if to >= end {
                if matches!(action, Action::Replace(_)) {
                    return;
                }
                break;
            }
            to = text.next(to);
        }
        if start == to && action != Action::Substitute {
            return;
        }
        match action {
            Action::Delete => self.edit(draft, 'd', Target::chars(start..to)),
            Action::Substitute => self.edit(draft, 'c', Target::chars(start..to)),
            Action::Replace(key) => {
                draft.replace(start, to, &key.to_string().repeat(count));
                draft.set_cursor(start + count - 1);
            }
            Action::Toggle => {
                let value = transform(&text.chars[start..to], '~', None)
                    .nfc()
                    .collect::<String>();
                draft.replace(start, to, &value);
                draft.set_cursor(Text::new(draft.chars()).rest(draft.cursor()));
            }
            _ => unreachable!(),
        }
        self.wanted = None;
        self.record(action, count);
    }

    /// qt and Fe. The drawing excludes an undrawn line break at the end
    /// of a selected line. The edit includes it.
    fn visual_edit(
        &mut self,
        draft: &mut Draft,
        key: char,
        count: usize,
        replacement: Option<char>,
    ) {
        let at = draft.cursor();
        let anchor = self.anchor.min(draft.chars().len());
        match key {
            'o' => {
                self.anchor = at;
                draft.set_cursor(anchor);
                self.wanted = None;
                return;
            }
            '>' | '<' => return self.indent(draft, key, count),
            'J' => return self.join(draft, count),
            _ => {}
        }
        let text = Text::new(draft.chars());
        let linewise = self.mode == Mode::VisualLine || "XDCSRY".contains(key);
        let target = if linewise {
            Target {
                selection: true,
                ..text.lines_between(at, anchor, text.line_start(at.min(anchor)))
            }
        } else {
            let (start, end) = self.selection(draft).unwrap();
            Target::chars(start..end)
        };
        let range = target.range.clone();
        let value: String = text.chars[range.clone()].iter().collect();
        let span = if linewise {
            value.lines().count().max(1)
        } else {
            value.graphemes(true).count()
        };
        match key {
            'r' | '~' | 'u' | 'U' => {
                let result = transform(&text.chars[range.clone()], key, replacement);
                draft.replace(range.start, range.end, &result);
                draft.set_cursor(Text::new(draft.chars()).rest(range.start));
                self.enter_normal();
            }
            _ => {
                let op = match key {
                    'y' | 'Y' => 'y',
                    'c' | 's' | 'C' | 'S' | 'R' => 'c',
                    _ => 'd',
                };
                self.edit(draft, op, target);
                if op == 'y' {
                    return;
                }
            }
        }
        self.record(
            Action::Visual {
                key,
                span,
                linewise,
                replacement,
            },
            1,
        );
    }

    /// Ae, Ye and vt. NORMAL counts lines, VISUAL counts shifts.
    pub(super) fn indent(&mut self, draft: &mut Draft, dir: char, count: usize) {
        let text = Text::new(draft.chars());
        let at = draft.cursor();
        let visual = self.mode != Mode::Normal;
        let (other, shifts) = if visual {
            (self.anchor.min(text.chars.len()), count)
        } else {
            if count > 1 && text.line_end(at) == text.chars.len() {
                return;
            }
            (text.logical(true, count - 1, at, 0).unwrap_or(at), 1)
        };
        let start = text.line_start(at.min(other));
        let end = text.line_end(at.max(other));
        let lines = shift_lines(draft, dir, start..end, shifts);
        self.enter_normal();
        let action = if visual {
            Action::Visual {
                key: dir,
                span: lines,
                linewise: true,
                replacement: None,
            }
        } else {
            Action::Indent(dir)
        };
        self.record(action, count);
    }
}

/// Shifts the lines of `range` `shifts` times by two spaces, right for `>` and left for `<`
/// (chunk-d3cxpte3.js `Ye`), and puts the cursor on the first one's first nonblank. The number of
/// lines shifted.
pub(super) fn shift_lines(
    draft: &mut Draft,
    dir: char,
    range: Range<usize>,
    shifts: usize,
) -> usize {
    let (start, end) = (range.start, range.end);
    let old: String = draft.chars()[start..end].iter().collect();
    let spaces = "  ".repeat(shifts);
    let lines: Vec<_> = old
        .split('\n')
        .map(|mut line| {
            if line.is_empty() {
                return String::new();
            }
            if dir == '>' {
                return format!("{spaces}{line}");
            }
            for _ in 0..shifts {
                if let Some(rest) = line.strip_prefix('\t') {
                    line = rest;
                } else {
                    let len = line
                        .chars()
                        .take(2)
                        .take_while(|c| c.is_whitespace())
                        .map(char::len_utf8)
                        .sum::<usize>();
                    if len == 0 {
                        break;
                    }
                    line = &line[len..];
                }
            }
            line.to_owned()
        })
        .collect();
    draft.replace(start, end, &lines.join("\n"));
    draft.set_cursor(first_nonblank(&Text::new(draft.chars()), start));
    lines.len()
}

impl Vim {
    /// Xe, Rt and Tt. J leaves the cursor on the last join.
    pub(super) fn join(&mut self, draft: &mut Draft, count: usize) {
        let text = Text::new(draft.chars());
        let at = draft.cursor();
        let visual = self.mode != Mode::Normal;
        let other = if visual {
            self.anchor.min(text.chars.len())
        } else {
            at
        };
        let low = at.min(other);
        let start = text.line_start(low);
        let count = if visual {
            text.chars[low..at.max(other)]
                .iter()
                .filter(|c| **c == '\n')
                .count()
                + 1
        } else {
            count
        };
        let mut end = text.line_end(start);
        if end == text.chars.len() {
            if visual || count >= 3 {
                draft.set_cursor(if self.mode == Mode::Visual {
                    text.rest(low)
                } else {
                    start
                });
                self.enter_normal();
                self.record(Action::Join, 2);
            }
            return;
        }
        let mut joined: String = text.chars[start..end].iter().collect();
        let mut spaced = joined.ends_with([' ', '\t']);
        let mut offset = 0;
        let mut used = 1;
        while used < count.max(2) && end < text.chars.len() {
            let next = end + 1;
            end = text.line_end(next);
            let line: String = text.chars[next..end].iter().collect();
            let line = line.trim_start_matches([' ', '\t', '\r']);
            offset = joined.len();
            if !line.is_empty() && !joined.is_empty() && !line.starts_with(')') && !spaced {
                joined.push(' ');
            }
            joined.push_str(line);
            spaced = line.ends_with([' ', '\t']);
            used += 1;
        }
        draft.replace(start, end, &joined);
        draft.set_cursor(Text::new(draft.chars()).rest(start + joined[..offset].chars().count()));
        self.enter_normal();
        self.record(Action::Join, used);
    }
}

fn first_nonblank(text: &Text<'_>, start: usize) -> usize {
    (start..text.line_end(start))
        .find(|&i| !matches!(text.chars[i], ' ' | '\t'))
        .unwrap_or_else(|| text.last_char(start))
}

pub(super) fn transform(chars: &[char], key: char, replacement: Option<char>) -> String {
    let value: String = chars.iter().collect();
    value
        .graphemes(true)
        .map(|g| match key {
            'r' if g == "\n" => g.to_string(),
            'r' => replacement.unwrap().to_string(),
            'u' => g.to_lowercase(),
            'U' => g.to_uppercase(),
            _ if g.to_uppercase() == g => g.to_lowercase(),
            _ => g.to_uppercase(),
        })
        .collect()
}

pub(super) struct Target {
    pub range: Range<usize>,
    pub linewise: bool,
    pub yank_at: usize,
    pub trailing_empty: bool,
    /// Selected lines (St) rather than the lines a motion covers (Oe).
    pub selection: bool,
}

impl Target {
    fn chars(range: Range<usize>) -> Self {
        Self {
            yank_at: range.start,
            range,
            linewise: false,
            trailing_empty: false,
            selection: false,
        }
    }
}

impl Text<'_> {
    fn lines_between(&self, a: usize, b: usize, yank_at: usize) -> Target {
        let start = self.line_start(a.min(b));
        let end = self.line_end(a.max(b));
        Target {
            range: start..self.next(end),
            linewise: true,
            yank_at,
            trailing_empty: end == self.chars.len() && self.chars.last() == Some(&'\n'),
            selection: false,
        }
    }

    /// gn and Ct. e, E, $ and % are inclusive. dw stops before crossing
    /// the final line break, while cw ends with the last changed word.
    fn motion_target(&self, op: char, key: char, count: usize, at: usize) -> Option<Target> {
        let mut to = self.motion(key, at, count);
        let word = matches!(key, 'w' | 'W');
        if key == '%' && to == at {
            return None;
        }
        if to == at && !"eE$0^wWhl \u{8}".contains(key) {
            return None;
        }
        let start = at.min(to);
        let mut end = at.max(to);
        if word
            && op == 'c'
            && self
                .chars
                .get(at)
                .is_some_and(|c| !matches!(c, ' ' | '\t' | '\n'))
        {
            to = at;
            for _ in 1..count {
                let next = self.motion(key, to, 1);
                if next == to {
                    break;
                }
                to = next;
                while self.empty_line(to) {
                    to = self.motion(key, to, 1);
                }
            }
            let next = self.next(to);
            let single = next == self.chars.len()
                || self.chars[next].is_whitespace()
                || self.motion(key, to, 1) == next;
            let last = if single {
                to
            } else {
                self.motion(if key == 'w' { 'e' } else { 'E' }, to, 1)
            };
            end = self.next(last);
        } else if word {
            let last = self.motion(key, at, count - 1);
            let limit = self.line_end(last);
            if end > limit {
                end = limit + usize::from(last == limit)
            }
        } else if "eE$%".contains(key) && self.chars.get(end) != Some(&'\n') {
            end = self.next(end);
        }
        let line = self.line_start(start);
        let leading = self.chars[line..start]
            .iter()
            .all(|c| matches!(c, ' ' | '\t'));
        if (word || matches!(key, ' ' | 'b' | 'B')) && end > start && self.chars[end - 1] == '\n' {
            if leading {
                return Some(self.lines_between(line, end - 1, start));
            }
            end -= 1;
        } else if op == 'd'
            && word
            && leading
            && self.chars[start..end].contains(&'\n')
            && self.chars[end..self.line_end(end)]
                .iter()
                .all(|c| matches!(c, ' ' | '\t'))
        {
            return Some(self.lines_between(line, end.saturating_sub(1), start));
        }
        Some(Target::chars(start..end))
    }
}
