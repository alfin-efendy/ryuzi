//! Text of tools and files as it reaches the terminal, without its control characters, so what a
//! tool reads, writes or prints cannot move the cursor, set the clipboard or colour the screen
//! (f02-terminal-interaction R6 and R40; tests/fixtures/terminal/control-characters-120x40.json;
//! chunk-jejvrp4j.js `Sc`). The filter runs before the shell adds its own colours and links: a
//! transcript entry passes it as it is laid out ([`entry`]), and what a running Turn or a panel
//! shows passes it as its rows are built. A permission prompt shows the characters instead
//! ([`consent`]).

use std::borrow::Cow;

use unicode_width::UnicodeWidthChar;

use super::grouped;
use super::own_colours;
use super::view::{self, Entry, ShellChange};
use crate::application::tools::team::Part;
use crate::domain::patch::{Hunk, Line};
use crate::domain::shell_diff::{FileDiff, ShellDiff};
use crate::domain::turn::is_control_or_format;

/// Whose text it is, and where it is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    /// A command's output, a tool's result and a file's rows, drawn.
    Output,
    /// An Edit's rows, drawn, whose sequences the comparator's diff renderer reads: the C1
    /// introducer starts one too, and one cut off at the end of its row leaves whole.
    Diff,
    /// A tool's error, drawn: a C1 introducer takes its whole sequence too.
    Error,
    /// A reply's markdown, drawn: only a colour sequence leaves whole, and every other control
    /// character leaves alone, so what follows it is read as text.
    Reply,
    /// [`Rule::Reply`] where the hidden characters are drawn as markers, which keeps the
    /// direction marks for them.
    Revealed,
    /// Anything but a reply, read by the screen reader, which also keeps U+200E and U+200F; a
    /// line the user typed, drawn.
    Reader,
    /// A reply read by the screen reader.
    ReaderReply,
}

/// Where text is shown: drawn, a reply's hidden characters as markers when `reveal`, or read by
/// the screen reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    Drawn { reveal: bool },
    Read,
}

/// Whose text a string of an entry is.
#[derive(Debug, Clone, Copy)]
enum Source {
    Output,
    Diff,
    Error,
    Reply,
    /// Markdown that is no reply's text, which draws no markers.
    Markdown,
    Typed,
}

/// `input` without the control characters `rule` takes, its direction marks that reorder the
/// text as U+FFFD. A line feed and a tab stay ([`tabbed`]).
pub(super) fn text(input: &str, rule: Rule) -> Cow<'_, str> {
    filtered(input, rule, false)
}

/// [`text`], with a mark where each colour sequence stood ([`own_colours`]): a copy of the text
/// that is laid out to know its cells' colours, and never drawn.
pub(super) fn coloured(input: &str, rule: Rule) -> Cow<'_, str> {
    filtered(input, rule, true)
}

fn filtered(input: &str, rule: Rule, coloured: bool) -> Cow<'_, str> {
    if !input.chars().any(changed) {
        return Cow::Borrowed(input);
    }
    let reply = matches!(rule, Rule::Reply | Rule::Revealed | Rule::ReaderReply);
    let whole = matches!(rule, Rule::Error | Rule::Reader);
    let mut out = String::with_capacity(input.len());
    let mut at = 0;
    while let Some(c) = input[at..].chars().next() {
        let rest = &input[at..];
        at += c.len_utf8();
        match c {
            '\n' | '\t' => out.push(c),
            // A reply breaks its line at a carriage return, as its markdown does.
            '\r' if reply && !rest[1..].starts_with('\n') => out.push('\n'),
            '\x1b' => {
                let taken = match reply {
                    true => colour(rest),
                    false => escape(rest).or_else(|| {
                        let after = rest.strip_prefix("\x1b[").filter(|_| rule == Rule::Diff)?;
                        cut_off(after).map(|taken| 2 + taken)
                    }),
                };
                if let Some(taken) = taken.filter(|_| coloured) {
                    own_colours::mark(&rest[..taken], &mut out);
                }
                at += taken.map_or(0, |taken| taken - 1);
            }
            '\u{9b}' if rule == Rule::Diff => {
                let after = &input[at..];
                let taken = control_sequence(after).or_else(|| cut_off(after));
                let taken = taken.unwrap_or(0);
                if coloured {
                    own_colours::mark(&rest[..c.len_utf8() + taken], &mut out);
                }
                at += taken;
            }
            '\u{9b}' if whole => at += control_sequence(&input[at..]).unwrap_or(0),
            '\u{90}' | '\u{98}' | '\u{9d}' | '\u{9e}' | '\u{9f}' if whole => {
                at += control_string(&input[at..], c == '\u{9d}')
            }
            '\u{90}' | '\u{98}' | '\u{9d}' | '\u{9e}' | '\u{9f}'
                if matches!(rule, Rule::Output | Rule::Diff) =>
            {
                out.push('\u{fffd}')
            }
            '\u{61c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {
                out.push(if rule == Rule::Revealed {
                    c
                } else {
                    '\u{fffd}'
                })
            }
            '\u{200e}' | '\u{200f}' => {
                if matches!(rule, Rule::Revealed | Rule::Reader | Rule::ReaderReply) {
                    out.push(c);
                }
            }
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// Whether some rule changes `c`.
fn changed(c: char) -> bool {
    (c.is_control() && c != '\n') || direction(c)
}

/// Whether `c` is a direction mark (Unicode Bidi_Control).
pub(super) fn direction(c: char) -> bool {
    matches!(
        c,
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// The bytes of the escape sequence `text` starts with, or none when only its ESC is to leave: a
/// control sequence with no final character on its line, or no sequence at all. A string sequence
/// with no end takes the rest of its line.
fn escape(text: &str) -> Option<usize> {
    match text[1..].chars().next()? {
        '[' => control_sequence(&text[2..]).map(|taken| 2 + taken),
        ']' => Some(2 + control_string(&text[2..], true)),
        'P' | 'X' | '^' | '_' => Some(2 + control_string(&text[2..], false)),
        ' '..='/' => {
            let rest = text[2..].trim_start_matches(|c| (' '..='/').contains(&c));
            let end = usize::from(rest.starts_with(|c| ('0'..='~').contains(&c)));
            Some(text.len() - rest.len() + end)
        }
        '0'..='~' => Some(2),
        _ => None,
    }
}

/// The bytes of a control sequence after its introducer, to its final character on the line.
fn control_sequence(text: &str) -> Option<usize> {
    let end = text.find(|c| matches!(c, '@'..='~' | '\n' | '\x1b'))?;
    matches!(text.as_bytes()[end], b'@'..=b'~').then_some(end + 1)
}

/// The bytes of a control sequence after its introducer that the end of its row cuts off, or none
/// when text follows that is no part of one.
fn cut_off(text: &str) -> Option<usize> {
    let part = |c: char| matches!(c, ' '..='?') || c.is_control() && !matches!(c, '\n' | '\x1b');
    text.chars().all(part).then_some(text.len())
}

/// The bytes of a string sequence after its introducer: to its terminator, BEL among them when
/// `bell`, or else to the end of its line.
fn control_string(text: &str, bell: bool) -> usize {
    for (at, c) in text.char_indices() {
        match c {
            '\x07' if bell => return at + 1,
            '\u{9c}' => return at + c.len_utf8(),
            '\x1b' if text[at + 1..].starts_with('\\') => return at + 2,
            '\n' => return at,
            _ => {}
        }
    }
    text.len()
}

/// The bytes of the colour sequence (SGR) `text` starts with.
fn colour(text: &str) -> Option<usize> {
    let parameters = text.strip_prefix("\x1b[")?;
    let rest =
        parameters.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, ';' | ':'));
    rest.starts_with('m').then(|| text.len() - rest.len() + 1)
}

/// `input` with each tab as the spaces to the next of the stops eight cells apart, counted from
/// its line's start; an escape sequence and a control character take no cell.
pub(super) fn tabbed(input: &str) -> Cow<'_, str> {
    if !input.contains('\t') {
        return Cow::Borrowed(input);
    }
    let mut out = String::with_capacity(input.len() + 8);
    let mut column = 0;
    let mut at = 0;
    while let Some(c) = input[at..].chars().next() {
        let sequence = match c {
            '\x1b' => escape(&input[at..]),
            _ => None,
        };
        if let Some(taken) = sequence {
            out.push_str(&input[at..at + taken]);
            at += taken;
            continue;
        }
        at += c.len_utf8();
        match c {
            '\t' => {
                let spaces = 8 - column % 8;
                out.extend(std::iter::repeat_n(' ', spaces));
                column += spaces;
            }
            '\n' => {
                out.push(c);
                column = 0;
            }
            c => {
                out.push(c);
                column += c.width().unwrap_or(0);
            }
        }
    }
    Cow::Owned(out)
}

/// `text` as a permission prompt shows it: a control character as U+FFFD, the rest of its sequence
/// as text, a character that draws nothing or turns the text around as `<U+XXXX>`. A line feed
/// stays, and so do the joiners, which emoji and some scripts are written with
/// (chunk-3ng23a62.js `gg`).
pub(super) fn consent(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\t' | '\n' => shown.push(c),
            c if c.is_control() => shown.push('\u{fffd}'),
            c if hidden(c) => shown.push_str(&format!("<U+{:04X}>", u32::from(c))),
            c => shown.push(c),
        }
    }
    tabbed(&shown).into_owned()
}

/// Whether `c` is a format character other than a joiner, or a line or paragraph separator.
fn hidden(c: char) -> bool {
    !c.is_control() && is_control_or_format(c) && !matches!(c, '\u{200c}' | '\u{200d}')
}

/// The rows a permission prompt draws for a `line` that a call would add to a file: [`consent`],
/// and after a character some programs end a line at the rest goes on a further row that starts
/// with a mark. A line that starts with the mark itself loses its bracket, so it does not pass for
/// such a row (chunk-cmf2dtz3.js `m`).
pub(super) fn consent_rows(line: &str) -> Vec<String> {
    const MARK: &str = "[line break] ";
    let ends =
        |c| matches!(c, '\x0b'..='\r' | '\x1c'..='\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}');
    let mut rows: Vec<String> = line
        .split_inclusive(ends)
        .enumerate()
        .map(|(at, part)| match at {
            0 => consent(part),
            _ => consent(&format!("{MARK}{part}")),
        })
        .collect();
    match rows.first_mut() {
        Some(first) if line.trim_start_matches(hidden).starts_with(MARK) => {
            *first = first.replacen('[', "\u{fffd}", 1);
        }
        Some(_) => {}
        None => rows.push(String::new()),
    }
    rows
}

/// A row of a panel, which hides nothing: each control character and direction mark as a
/// permission prompt shows it, on the one row.
pub(super) fn visible(row: &mut String) {
    if row.chars().any(changed) {
        *row = consent(row);
    }
}

/// A row of a live view, drawn: as [`Rule::Output`], its tabs expanded.
pub(super) fn row(row: &mut String) {
    pass(row, Source::Output, Place::Drawn { reveal: false });
}

/// [`row`], by value.
pub(super) fn line(mut text: String) -> String {
    row(&mut text);
    text
}

fn pass(string: &mut String, source: Source, place: Place) {
    if !string.chars().any(changed) {
        return;
    }
    let markdown = matches!(source, Source::Reply | Source::Markdown);
    let rule = match (source, place) {
        (Source::Reply | Source::Markdown, Place::Read) => Rule::ReaderReply,
        (_, Place::Read) | (Source::Typed, _) => Rule::Reader,
        (Source::Output, _) => Rule::Output,
        (Source::Diff, _) => Rule::Diff,
        (Source::Error, _) => Rule::Error,
        (Source::Reply, Place::Drawn { reveal: true }) => Rule::Revealed,
        (Source::Reply | Source::Markdown, Place::Drawn { .. }) => Rule::Reply,
    };
    // A reply's tabs are its markdown's to lay out.
    let tabbed = match markdown {
        true => Cow::Borrowed(string.as_str()),
        false => tabbed(string),
    };
    let filtered = text(&tabbed, rule).into_owned();
    *string = filtered;
}

/// The source of a result's rows: an error's when the first says so (`tool_error`, a failed Bash
/// call).
fn source(rows: &[String]) -> Source {
    match rows.first().is_some_and(|row| says_error(row)) {
        true => Source::Error,
        false => Source::Output,
    }
}

fn says_error(row: &str) -> bool {
    row.trim_start_matches([' ', '⎿', '\u{a0}'])
        .starts_with("Error:")
}

/// Calls `$each` with every string of `$entry` and its source, on `&Entry` and `&mut Entry`
/// alike.
macro_rules! strings {
    ($entry:expr, $each:ident, $again:ident, $pointed:path) => {
        match $entry {
            Entry::Summary(text)
            | Entry::Summarized(text)
            | Entry::Refusal(text)
            | Entry::Pasted(text)
            | Entry::Notice(text)
            | Entry::Row(text)
            | Entry::Wrapped(text) => $each(text, Source::Output),
            Entry::Event { row, whole } => {
                $each(row, Source::Output);
                $each(whole, Source::Output);
            }
            Entry::Compacted { path, command: _ } => {
                if let Some(path) = path {
                    $each(path, Source::Output);
                }
            }
            Entry::ToolError(rows) => {
                for row in rows {
                    $each(row, Source::Error);
                }
            }
            Entry::CallError { shown, detail } => {
                $each(shown, Source::Error);
                for row in detail {
                    $each(row, Source::Error);
                }
            }
            Entry::Folded(folded) => $again(folded, $each),
            Entry::Framed { title, parts } => {
                $each(title, Source::Output);
                for part in parts {
                    match part {
                        Part::Text(text) | Part::Ruled(text) => $each(text, Source::Output),
                        Part::Gap => {}
                    }
                }
            }
            Entry::ObserverReport { from, text } => {
                $each(from, Source::Output);
                $each(text, Source::Output);
            }
            Entry::PeerMessage {
                name,
                summary,
                body,
            } => {
                $each(name, Source::Output);
                if let Some(summary) = summary {
                    $each(summary, Source::Output);
                }
                $each(body, Source::Markdown);
            }
            Entry::AgentMessage { name, body } => {
                $each(name, Source::Output);
                $each(body, Source::Markdown);
            }
            Entry::Group(members) => {
                for grouped::Folded {
                    id: _,
                    kind: _,
                    path,
                    failed,
                    detail,
                } in members
                {
                    if let Some(path) = path {
                        $each(path, Source::Output);
                    }
                    let source = match *failed {
                        true => Source::Error,
                        false => Source::Output,
                    };
                    if let Some((title, rows)) = detail {
                        $each(title, Source::Output);
                        for row in rows {
                            $each(row, source);
                        }
                    }
                }
            }
            Entry::Rows(rows) | Entry::SuccessfulCall(rows) => {
                // Ryuzi's own rows: a change that failed says so under its call's row.
                let source = match rows.iter().any(|row| says_error(row)) {
                    true => Source::Error,
                    false => Source::Output,
                };
                for row in rows {
                    $each(row, source);
                }
            }
            Entry::FileError {
                rows,
                path,
                error,
                lines: _,
            } => {
                for row in rows {
                    $each(row, Source::Error);
                }
                $each(path, Source::Output);
                $each(error, Source::Error);
            }
            Entry::FileChange {
                rows,
                path,
                full,
                added: _,
                removed: _,
                // The panel of /diff passes them through the filter itself.
                edited: _,
            } => {
                let source = match own_colours::change(rows) {
                    Some(own_colours::Kind::Diff) => Source::Diff,
                    _ => Source::Output,
                };
                for row in rows {
                    $each(row, source);
                }
                for row in full.into_iter().flatten() {
                    $each(row, source);
                }
                $each(path, Source::Output);
            }
            Entry::ShellChange(change) => {
                let ShellChange {
                    title,
                    result,
                    diff,
                    ..
                } = $pointed(change);
                $each(title, Source::Output);
                for row in result {
                    $each(row, Source::Output);
                }
                let ShellDiff { files, changed, .. } = diff;
                for FileDiff { path, hunks, .. } in files {
                    $each(path, Source::Output);
                    for Hunk { lines, .. } in hunks {
                        for Line { text, .. } in lines {
                            $each(text, Source::Diff);
                        }
                    }
                }
                for path in changed {
                    $each(path, Source::Output);
                }
            }
            Entry::Tool {
                summary,
                title,
                result,
            } => {
                $each(summary, Source::Output);
                $each(title, Source::Output);
                let source = source(result);
                for row in result {
                    $each(row, source);
                }
            }
            Entry::Workflow {
                title,
                detail,
                task: _,
                result,
            } => {
                $each(title, Source::Output);
                $each(detail, Source::Output);
                let source = source(result);
                for row in result {
                    $each(row, source);
                }
            }
            Entry::Waiting {
                row,
                worked,
                settled: _,
            } => {
                $each(row, Source::Output);
                $each(worked, Source::Output);
            }
            Entry::Agent {
                managed: _,
                row,
                done: _,
                result,
                prompt,
                calls,
                label,
            } => {
                $each(row, Source::Output);
                if let Some(result) = result {
                    $each(result, Source::Output);
                }
                $each(prompt, Source::Output);
                for line in calls {
                    $each(line, Source::Output);
                }
                $each(label, Source::Output);
            }
            // A sub-agent's prompt is the main Model's text, as an agent row's prompt is.
            Entry::AgentPrompt {
                from_main: _,
                prompt,
            } => $each(prompt, Source::Output),
            Entry::ApprovedPlan { text, path } => {
                $each(text, Source::Markdown);
                if let Some(path) = path {
                    $each(path, Source::Output);
                }
            }
            Entry::RejectedPlan { preceding, text } => {
                for row in preceding {
                    $each(row, Source::Output);
                }
                $each(text, Source::Markdown);
            }
            // The line the user typed keeps the marks its cleaning kept, and what its command
            // printed is output however it starts.
            Entry::Submitted { line, result }
            | Entry::SlashPrompt { line, result }
            | Entry::Shell { line, result } => {
                $each(line, Source::Typed);
                for row in result {
                    $each(row, Source::Output);
                }
            }
            Entry::Answered { row, result } => {
                $each(row, Source::Output);
                let source = source(result);
                for row in result {
                    $each(row, source);
                }
            }
            Entry::OwnCall {
                title,
                result,
                detail,
                margin: _,
                failed,
            } => {
                $each(title, Source::Output);
                let source = match *failed {
                    true => Source::Error,
                    false => Source::Output,
                };
                for row in result {
                    $each(row, source);
                }
                if let Some(rows) = detail {
                    for row in rows {
                        $each(row, source);
                    }
                }
            }
            Entry::Reply { text, label } => {
                $each(text, Source::Reply);
                if let Some(label) = label {
                    $each(label, Source::Output);
                }
            }
        }
    };
}

#[expect(
    clippy::cognitive_complexity,
    reason = "`strings!` writes the body: an arm for each kind of entry, so that no new kind can keep a string from this pass."
)]
fn read_strings(entry: &Entry, each: &mut dyn FnMut(&String, Source)) {
    strings!(entry, each, read_strings, Box::as_ref)
}

#[expect(
    clippy::cognitive_complexity,
    reason = "The arms of `read_strings` from the same macro, here lending each string to be changed."
)]
fn write_strings(entry: &mut Entry, each: &mut dyn FnMut(&mut String, Source)) {
    strings!(entry, each, write_strings, Box::as_mut)
}

/// `entry` for `place`: each of its strings without the control characters its source loses.
pub(super) fn entry(entry: &Entry, place: Place) -> Cow<'_, Entry> {
    let mut held = false;
    read_strings(entry, &mut |string, _| held |= string.chars().any(changed));
    if !held {
        return Cow::Borrowed(entry);
    }
    let mut filtered = entry.clone();
    write_strings(&mut filtered, &mut |string, source| {
        pass(string, source, place)
    });
    Cow::Owned(filtered)
}

/// Whether `text` may hold a colour sequence.
pub(super) fn holds_colour(text: &str) -> bool {
    text.contains("\x1b[") || text.contains('\u{9b}')
}

/// [`entry`] as it is drawn, with a mark where each colour sequence stood of what a command
/// printed, for `!` and for a Bash result that is no error, and of a Write's and an Edit's rows
/// (own-colours-120x40.json), with whose text it is; none when there is no such sequence. A
/// reply's text is the caller's.
pub(super) fn marked(entry: &Entry) -> Option<(own_colours::Kind, Entry)> {
    let mut held = false;
    read_strings(entry, &mut |string, _| held |= holds_colour(string));
    if !held {
        return None;
    }
    let mut marked = self::entry(entry, Place::Drawn { reveal: false }).into_owned();
    let kind = match entry {
        Entry::FileChange { rows, .. } => own_colours::change(rows)?,
        _ => own_colours::Kind::Output,
    };
    let rule = match kind {
        own_colours::Kind::Diff => Rule::Diff,
        _ => Rule::Output,
    };
    let mark = |raw: &[String], rows: &mut [String]| {
        for (raw, row) in raw.iter().zip(rows) {
            if holds_colour(raw) {
                *row = coloured(&tabbed(raw), rule).into_owned();
            }
        }
    };
    let bash = |title: &str| title.starts_with("● Bash(");
    match (entry, &mut marked) {
        (Entry::Shell { result: raw, .. }, Entry::Shell { result, .. }) => mark(raw, result),
        (Entry::Tool { result: raw, .. }, Entry::Tool { title, result, .. })
            if bash(title) && !raw.first().is_some_and(|row| says_error(row)) =>
        {
            mark(raw, result);
        }
        (Entry::Group(raw), Entry::Group(members)) => {
            for (raw, member) in raw.iter().zip(members).filter(|(raw, _)| !raw.failed) {
                if let (Some((title, raw)), Some((_, rows))) = (&raw.detail, &mut member.detail) {
                    if bash(title) {
                        mark(raw, rows);
                    }
                }
            }
        }
        (
            Entry::FileChange {
                rows: raw,
                full: raw_full,
                ..
            },
            Entry::FileChange { rows, full, .. },
        ) => {
            // The errors that joined the change are no rows of its file.
            let last = raw.len() - view::joined_errors(entry).len();
            mark(&raw[2..last], &mut rows[2..last]);
            if let (Some(raw), Some(full)) = (raw_full, full) {
                mark(raw, full);
            }
        }
        _ => return None,
    }
    Some((kind, marked))
}

#[cfg(test)]
mod tests {
    use super::*;

    const OSC52: &str = "\x1b]52;c;cnl1emktb3NjNTItcHJvYmU=\x07";

    #[test]
    fn output_errors_replies_and_the_screen_reader_lose_what_the_recording_shows() {
        use Rule::*;
        let osc = format!("osc[{OSC52}]osc");
        for (rule, input, shown) in [
            (Output, osc.as_str(), "osc[]osc"),
            (Output, "cur[\x1b[7C]cur", "cur[]cur"),
            (Output, "sgr[\x1b[31mRED\x1b[0m]sgr", "sgr[RED]sgr"),
            (Output, "esc[end\x1b", "esc[end"),
            (
                Output,
                "bel[\x07] bs[ab\x08] cr[left\rRIGHT] del[a\x7fb] nel[a\u{85}b]",
                "bel[] bs[ab] cr[leftRIGHT] del[ab] nel[ab]",
            ),
            (Output, "c1csi[a\u{9b}31mb]c1csi", "c1csi[a31mb]c1csi"),
            (
                Output,
                "rlo[a\u{202e}b] lri[a\u{2066}b] alm[a\u{61c}b] lrm[a\u{200e}b] rlm[a\u{200f}b]",
                "rlo[a\u{fffd}b] lri[a\u{fffd}b] alm[a\u{fffd}b] lrm[ab] rlm[ab]",
            ),
            (
                Output,
                "st[\x1b]52;c;x\x1b\\]st title[\x1b]0;t\x07] dcs[\x1bP1$qm\x1b\\]",
                "st[]st title[] dcs[]",
            ),
            (
                Output,
                "esc2[\x1b\x1b[7C] nul[a\0b] vt[a\x0bb\x0cc]",
                "esc2[] nul[ab] vt[abc]",
            ),
            (Output, "open[\x1b]52;c;cnl1emk\nnext", "open[\nnext"),
            (Output, "csi[\x1b[31", "csi[[31"),
            (Output, "c1osc[\u{9d}0;t\u{9c}]", "c1osc[\u{fffd}0;t]"),
            (Error, "c1csi[a\u{9b}31mb]c1csi", "c1csi[ab]c1csi"),
            (Error, "c1osc[\u{9d}0;t\u{9c}]", "c1osc[]"),
            // The Edit's error: the recording shows 'gone   ere'.
            (
                Error,
                "gone \x1b]52;c;x\x07 \x1b \x07 \u{9b} \u{202e} here",
                "gone   ere",
            ),
            (Reply, "osc[\x1b]52;c;cnl\x07]osc", "osc[]52;c;cnl]osc"),
            (Reply, "cur[\x1b[7C]cur", "cur[[7C]cur"),
            (Reply, "sgr[\x1b[31mRED\x1b[0m]sgr", "sgr[RED]sgr"),
            (Reply, "cr[left\rRIGHT] crlf\r\n", "cr[left\nRIGHT] crlf\n"),
            (
                Reply,
                "a\u{9b}31mb \u{9d}0;t\u{9c} tab[\t]",
                "a31mb 0;t tab[\t]",
            ),
            (
                Reply,
                "link[\x1b]8;;http://a/x\x07L\x1b]8;;\x07]",
                "link[]8;;http://a/xL]8;;]",
            ),
            (
                Reply,
                "rlo[a\u{202e}b] lrm[a\u{200e}b]",
                "rlo[a\u{fffd}b] lrm[ab]",
            ),
            (
                Revealed,
                "rlo[a\u{202e}b] lrm[a\u{200e}b] \x07",
                "rlo[a\u{202e}b] lrm[a\u{200e}b] ",
            ),
            (Reader, "lrm[a\u{200e}b\u{200f}]", "lrm[a\u{200e}b\u{200f}]"),
            (
                Reader,
                "c1csi[a\u{9b}31mb] \x1b[31mRED\x1b[0m",
                "c1csi[ab] RED",
            ),
            (Reader, "rlo[a\u{202e}b]", "rlo[a\u{fffd}b]"),
            (
                ReaderReply,
                "lrm[a\u{200e}b] cur[\x1b[7C] rlo[\u{202e}]",
                "lrm[a\u{200e}b] cur[[7C] rlo[\u{fffd}]",
            ),
        ] {
            assert_eq!(text(input, rule), shown, "{rule:?} {input:?}");
        }
    }

    /// own-colours-120x40.json, edges: a sequence cut off at the end of its line, one of a hundred
    /// parameters and one with colons leave as the short ones do, and the copy that is laid out
    /// for the colours holds the same text and no byte of a sequence either.
    #[test]
    fn no_form_of_a_colour_sequence_stays() {
        use Rule::*;
        let hundred = format!("e01 [\x1b[{}31mHUNDRED\x1b[0m]", "0;".repeat(99));
        let colons = "[\x1b[38:2::10:200:30mCOLON\x1b[m][\x1b[4:3mCURLY\x1b[m]";
        let private = "[\x1b[>31mP\x1b[?31mQ\x1b[31 mS]";
        for (rule, input, shown) in [
            (Output, "e10 [cut\x1b[31", "e10 [cut[31"),
            (Output, "e10 [cut\x1b[31\ne11 end", "e10 [cut[31\ne11 end"),
            (Output, hundred.as_str(), "e01 [HUNDRED]"),
            (Output, colons, "[COLON][CURLY]"),
            (Output, private, "[PQS]"),
            (Diff, "e10 [cut\x1b[31", "e10 [cut"),
            (Diff, "e09 [a\u{9b}31mC1]", "e09 [aC1]"),
            // Text that is no part of a sequence stays, whatever stands before it.
            (
                Diff,
                "[cut\x1b[31 \u{6f22}\u{5b57}",
                "[cut[31 \u{6f22}\u{5b57}",
            ),
            (Diff, "[cut\u{9b}\u{6f22} 1", "[cut\u{6f22} 1"),
            (Diff, "e09 [a\u{9b}31", "e09 [a"),
            (Diff, "e13 [\x1b[31\x1b[0m]", "e13 [[31]"),
            (Diff, hundred.as_str(), "e01 [HUNDRED]"),
            (Diff, colons, "[COLON][CURLY]"),
            (Error, hundred.as_str(), "e01 [HUNDRED]"),
            (Error, colons, "[COLON][CURLY]"),
            (Reply, "e10 [cut\x1b[31\ne11 end", "e10 [cut[31\ne11 end"),
            (Reply, hundred.as_str(), "e01 [HUNDRED]"),
            (Reply, colons, "[COLON][CURLY]"),
            (Reply, private, "[[>31mP[?31mQ[31 mS]"),
            (Reader, hundred.as_str(), "e01 [HUNDRED]"),
            (ReaderReply, colons, "[COLON][CURLY]"),
        ] {
            assert_eq!(text(input, rule), shown, "{rule:?} {input:?}");
            let copy = coloured(input, rule);
            let plain: String = copy.chars().filter(|c| !own_colours::is_mark(*c)).collect();
            assert_eq!(plain, shown, "{rule:?} {input:?}");
            assert!(!copy.contains('\x1b'), "{copy:?}");
        }
    }

    /// The startup dialogs go to a Paragraph, whose backend prints a control character as it is.
    #[test]
    fn a_dialog_shows_the_characters_of_a_path() {
        use super::super::dialogs::Dialog;
        let folder = std::path::PathBuf::from("a\x1b]0;t\x07b\u{202e}c");
        let imports = [folder.clone()];
        for dialog in [
            Dialog::AddDirectory(&folder),
            Dialog::ExternalImports(&imports),
        ] {
            let rows = dialog.rows(100, 0, false).join("\n");
            assert!(rows.contains("a\u{fffd}]0;t\u{fffd}b<U+202E>c"), "{rows}");
        }
    }

    #[test]
    fn tabs_stop_every_eight_cells_of_the_line() {
        for (input, shown) in [
            (
                "k08 tab[\tx\tyy\t]tab",
                "k08 tab[        x       yy      ]tab",
            ),
            ("a\tb\n\tc", "a       b\n        c"),
            // An escape sequence takes no cell.
            ("\x1b[31m\tx", "\x1b[31m        x"),
        ] {
            assert_eq!(tabbed(input), shown, "{input:?}");
        }
    }

    #[test]
    fn a_permission_prompt_shows_the_characters() {
        for (line, shown) in [
            (
                "cr[left\rRIGHT]cr",
                &["cr[left\u{fffd}", "[line break] RIGHT]cr"][..],
            ),
            ("nel[a\u{85}b]", &["nel[a\u{fffd}", "[line break] b]"]),
            ("sgr[\x1b[31mR\x1b[0m]", &["sgr[\u{fffd}[31mR\u{fffd}[0m]"]),
            (
                "c1[\u{9b}31m] bel[\x07] bs[\x08] del[\x7f]",
                &["c1[\u{fffd}31m] bel[\u{fffd}] bs[\u{fffd}] del[\u{fffd}]"],
            ),
            (
                "[\u{202e}][\u{2066}][\u{61c}][\u{200e}][\u{200f}]",
                &["[<U+202E>][<U+2066>][<U+061C>][<U+200E>][<U+200F>]"],
            ),
            ("cr[\r", &["cr[\u{fffd}"]),
            ("", &[""]),
            ("tab[\tx]", &["tab[    x]"]),
        ] {
            assert_eq!(consent_rows(line), shown, "{line:?}");
        }
    }
}
