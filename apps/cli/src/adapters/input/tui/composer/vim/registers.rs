//! The register put back with p and P, in NORMAL and over a selection, and `.` repeating the last
//! change with the text typed in the INSERT it entered (F02 R50, vim-registers-and-repeat-120x40.json;
//! chunk-d3cxpte3.js `Ee`, `Wt`, `Dt`, `Bt`, `lt`, `ft`, `Fn`, `ut` and `J`).

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use super::objects::{placeholder, snap};
use super::operators::{shift_lines, transform, Action, Change, Register, Target};
use super::{Draft, Mode, Text, Vim};

impl Vim {
    /// Ee: p, or P for `after` false, puts the register `count` times after or before the cursor,
    /// or below or above its line when the register is linewise. An empty register does nothing
    /// and records no change.
    pub(super) fn paste(&mut self, draft: &mut Draft, after: bool, count: usize) {
        let Some(register) = self.register.clone().filter(|kept| !kept.text.is_empty()) else {
            return;
        };
        self.record(Action::Paste(after), count);
        self.wanted = None;
        let chars = draft.chars().to_vec();
        if register.linewise {
            let saved = register.text.strip_suffix('\n').unwrap_or(&register.text);
            let put = vec![saved; count].join("\n");
            let line = chars[..draft.cursor()]
                .iter()
                .filter(|c| **c == '\n')
                .count();
            let lines = chars.iter().filter(|c| **c == '\n').count() + 1;
            let start = if after { line + 1 } else { line };
            let at = if start < lines {
                let at = Text::new(&chars).line(start + 1);
                draft.replace(at, at, &format!("{put}\n"));
                at
            } else {
                draft.replace(chars.len(), chars.len(), &format!("\n{put}"));
                chars.len() + 1
            };
            let first: Vec<char> = saved.split('\n').next().unwrap_or("").chars().collect();
            draft.set_cursor(at + first_offset(&first));
        } else {
            let put = register.text.repeat(count);
            let at = draft.cursor();
            let text = Text::new(&chars);
            let on_break = chars.get(at) == Some(&'\n');
            let at = if after && at < chars.len() && !on_break {
                snap(&chars, text.next(at)).end
            } else {
                snap(&chars, at).start
            };
            draft.replace(at, at, &put);
            let to = if put.contains('\n') {
                Text::new(draft.chars()).rest(at)
            } else {
                at + put.chars().count() - last_grapheme(&put)
            };
            draft.set_cursor(to);
        }
    }

    /// Wt: p or P over the selection puts the register in its place and keeps the replaced text
    /// in the register. With an empty register the selection stays.
    pub(super) fn visual_paste(&mut self, draft: &mut Draft) {
        let Some(register) = self.register.clone().filter(|kept| !kept.text.is_empty()) else {
            return;
        };
        let linewise = self.mode == Mode::VisualLine;
        let chars = draft.chars().to_vec();
        let text = Text::new(&chars);
        let at = draft.cursor();
        let anchor = self.anchor.min(chars.len());
        let (low, high) = (at.min(anchor), at.max(anchor));
        let range = if linewise {
            let end = chars[high..]
                .iter()
                .position(|c| *c == '\n')
                .map_or(chars.len(), |length| high + length + 1);
            text.line_start(low)..end
        } else {
            low..text.next(high)
        };
        let selected: String = chars[range.clone()].iter().collect();
        let mut but_last = selected.clone();
        but_last.pop();
        let trailing = linewise && chars.last() == Some(&'\n') && high >= chars.len();
        let edges = snap(&chars, range.start).start..snap(&chars, range.end).end;
        self.enter_normal();
        self.put_over(draft, &register, edges, linewise, trailing);
        self.record(
            Action::VisualPaste {
                content: register,
                ends_line: selected.ends_with('\n'),
                one_line: !but_last.contains('\n'),
                span: span(&selected, linewise),
                linewise,
            },
            1,
        );
    }

    /// Dt: `register` in place of `range`, a selection of whole lines for `linewise`. The replaced
    /// text becomes the register, linewise when the selection was.
    fn put_over(
        &mut self,
        draft: &mut Draft,
        register: &Register,
        range: Range<usize>,
        linewise: bool,
        trailing: bool,
    ) {
        let chars = draft.chars().to_vec();
        let replaced: String = chars[range.clone()].iter().collect();
        let saved = match register.linewise {
            true => register.text.strip_suffix('\n').unwrap_or(&register.text),
            false => &register.text,
        };
        let keeps_break = replaced.ends_with('\n') && !trailing;
        let mut at = range.start;
        let put = if linewise {
            match keeps_break {
                true => format!("{saved}\n"),
                false => saved.to_owned(),
            }
        } else if register.linewise {
            at += 1;
            match chars.is_empty() {
                true => format!("\n{saved}"),
                false => format!("\n{saved}\n"),
            }
        } else {
            register.text.clone()
        };
        let mut kept = replaced;
        if linewise && !keeps_break {
            kept.push('\n');
        }
        if !kept.is_empty() {
            self.register = Some(Register {
                range: range.clone(),
                text: kept,
                linewise,
            });
        }
        draft.replace(range.start, range.end, &put);
        let after = draft.chars().to_vec();
        let text = Text::new(&after);
        let to = if linewise || register.linewise {
            let start = text.line_start(at);
            let line = &after[start..text.line_end(at)];
            match placeholder_first(line) {
                true => at,
                false => start + first_nonblank_index(line),
            }
        } else if put.contains('\n') {
            text.rest(range.start)
        } else {
            range
                .start
                .max(range.start + put.chars().count() - last_grapheme(&put))
        };
        draft.set_cursor(to);
    }

    /// `.` (ct, ft and lt): the last change again at the cursor, with `count` in place of its own
    /// where the change takes one (Fn), typing again the text typed in the INSERT it entered and
    /// staying in NORMAL. It records no change. Nothing without a last change.
    pub(super) fn repeat(&mut self, count: Option<usize>, draft: &mut Draft, width: usize) {
        let Some(change) = self.change.clone() else {
            return;
        };
        self.wanted = None;
        let count = match count {
            Some(count) if takes_count(&change.action) => count,
            _ => change.count,
        };
        self.repeating = true;
        let before = draft.text();
        self.replay(&change, count, draft, width);
        self.repeat_edited = draft.text() != before;
        if self.mode == Mode::Insert {
            if let Some(text) = &change.inserted {
                type_again(draft, text);
                self.enter_normal();
            }
        }
        self.repeating = false;
    }

    fn replay(&mut self, change: &Change, count: usize, draft: &mut Draft, width: usize) {
        match &change.action {
            Action::Insert(text) => {
                if !text.is_empty() {
                    type_again(draft, text);
                }
            }
            // A command whose INSERT has not ended, or ended with nothing typed, does nothing.
            Action::InsertCommand(key) => {
                if change
                    .inserted
                    .as_ref()
                    .is_some_and(|text| !text.is_empty())
                {
                    self.insert(*key, draft);
                }
            }
            Action::OpenLine(above) => self.insert(if *above { 'O' } else { 'o' }, draft),
            action
            @ (Action::Delete | Action::Substitute | Action::Toggle | Action::Replace(_)) => {
                self.characters(draft, action.clone(), count)
            }
            Action::Indent(dir) => self.indent(draft, *dir, count),
            // wt: nothing on the last line.
            Action::Join => {
                let text = Text::new(draft.chars());
                if text.line_end(draft.cursor()) < text.chars.len() {
                    self.join(draft, count);
                }
            }
            Action::Operator(op, motion) => self.operate(draft, *op, motion.clone(), count, width),
            Action::Visual {
                key,
                span,
                linewise,
                replacement,
            } => self.visual_again(draft, *key, *span, *linewise, *replacement, count),
            Action::Paste(after) => self.paste(draft, *after, count),
            Action::VisualPaste {
                content,
                ends_line,
                one_line,
                span,
                linewise,
            } => {
                let chars = draft.chars().to_vec();
                let text = Text::new(&chars);
                let at = draft.cursor();
                let mut range = spanned(&text, at, *span, *linewise);
                if range.is_empty() && !linewise {
                    return;
                }
                if !linewise && *one_line {
                    range.end = range.end.min(text.line_end(at) + usize::from(*ends_line));
                }
                self.put_over(draft, content, range, *linewise, false);
            }
        }
    }

    /// Vt, Pt, Ft and Lt: a visual change again on `span` graphemes, or lines for `linewise`,
    /// from the cursor; an indent shifts `count` times.
    fn visual_again(
        &mut self,
        draft: &mut Draft,
        key: char,
        span: usize,
        linewise: bool,
        replacement: Option<char>,
        count: usize,
    ) {
        let chars = draft.chars().to_vec();
        let text = Text::new(&chars);
        let at = draft.cursor();
        let range = spanned(&text, at, span, linewise);
        match key {
            '>' | '<' => {
                let start = text.line_start(at);
                let mut last = start;
                for _ in 1..span {
                    let end = text.line_end(last);
                    if end == chars.len() {
                        break;
                    }
                    last = end + 1;
                }
                shift_lines(draft, key, start..text.line_end(last), count);
            }
            'r' | '~' | 'u' | 'U' => {
                if range.is_empty() {
                    return;
                }
                let value = transform(&chars[range.clone()], key, replacement);
                draft.replace(range.start, range.end, &value);
                draft.set_cursor(Text::new(draft.chars()).rest(range.start));
            }
            _ => {
                let op = if "csCSR".contains(key) { 'c' } else { 'd' };
                // Mt can change an empty last line even in an empty draft. Vt needs
                // some text in the draft for a linewise delete.
                if range.is_empty() && (!linewise || (op == 'd' && chars.is_empty())) {
                    return;
                }
                let target = Target {
                    yank_at: range.start,
                    range,
                    linewise,
                    trailing_empty: false,
                    selection: true,
                };
                self.edit(draft, op, target);
            }
        }
    }
}

/// Fn: the changes whose repeat takes a count typed before `.`.
fn takes_count(action: &Action) -> bool {
    use super::operators::Motion;
    match action {
        Action::Delete | Action::Substitute | Action::Paste(_) => true,
        Action::Operator(_, Motion::Key(key)) => !"hl \u{8}%".contains(*key),
        Action::Operator(_, Motion::Object(..) | Motion::FirstLine) => true,
        _ => false,
    }
}

/// rt: the changes that enter INSERT.
pub(super) fn enters_insert(action: &Action) -> bool {
    match action {
        Action::InsertCommand(_) | Action::OpenLine(_) | Action::Substitute => true,
        Action::Operator(op, _) => *op == 'c',
        Action::Visual { key, .. } => "csCSR".contains(*key),
        _ => false,
    }
}

/// xe: `span` graphemes from `at`, or `span` lines from its line for `linewise`.
fn spanned(text: &Text<'_>, at: usize, span: usize, linewise: bool) -> Range<usize> {
    let length = text.chars.len();
    if linewise {
        let start = text.line_start(at);
        let mut end = start;
        for _ in 0..span {
            match text.chars[end..].iter().position(|c| *c == '\n') {
                Some(found) => end += found + 1,
                None => {
                    end = length;
                    break;
                }
            }
        }
        return start..end;
    }
    let mut end = at;
    for _ in 0..span {
        if end >= length {
            break;
        }
        end = text.next(end);
    }
    at..end
}

/// je: the lines a linewise selection covers, or the graphemes of a characterwise one.
fn span(selected: &str, linewise: bool) -> usize {
    match linewise {
        true => {
            let breaks = selected.matches('\n').count();
            breaks + usize::from(!selected.ends_with('\n'))
        }
        false => selected.graphemes(true).count(),
    }
}

/// ut: `text` typed again at the cursor, the cursor on its last grapheme, after a closing line
/// break, or one grapheme left for no text, as Esc leaves INSERT.
fn type_again(draft: &mut Draft, text: &str) {
    let at = draft.cursor();
    draft.replace(at, at, text);
    let end = at + text.chars().count();
    let to = if text.is_empty() {
        match at > 0 && draft.chars()[at - 1] != '\n' {
            true => Text::new(draft.chars()).prev(at),
            false => at,
        }
    } else if text.ends_with('\n') {
        end
    } else {
        end - last_grapheme(text)
    };
    draft.set_cursor(to);
}

/// wq: the characters of the last grapheme of `text`, at least one.
fn last_grapheme(text: &str) -> usize {
    text.graphemes(true)
        .next_back()
        .map_or(1, |grapheme| grapheme.chars().count())
}

/// Te: the offset of the first grapheme of `line` that is not a space or tab, or of its last
/// grapheme when all are.
fn first_nonblank_index(line: &[char]) -> usize {
    let line: String = line.iter().collect();
    let mut found = 0;
    let mut at = 0;
    for grapheme in line.graphemes(true) {
        found = at;
        if grapheme != " " && grapheme != "\t" {
            break;
        }
        at += grapheme.chars().count();
    }
    found
}

/// Whether a paste placeholder starts at the first nonblank grapheme of `line`.
fn placeholder_first(line: &[char]) -> bool {
    let first = first_nonblank_index(line);
    placeholder(line, first).is_some_and(|found| found.start == first)
}

/// Where a put line's cursor goes: its first nonblank grapheme, or its start when a paste
/// placeholder starts there (`De` and `placeholderStartingAt`).
fn first_offset(line: &[char]) -> usize {
    match placeholder_first(line) {
        true => 0,
        false => first_nonblank_index(line),
    }
}
