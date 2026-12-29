//! The bottom-aligned picker of rewind-picker-open-cancel-120x40.json.
use std::time::Instant;

use super::draft::Draft;
use super::grouped::Kind;
use super::keys::Key;
use super::option_clicks::Options;
use super::view::Entry as Transcript;
use crate::domain::action::Content;
use crate::domain::journal::RewindSummary;
use crate::domain::rewind::Entry;
use crate::domain::session::Message;

/// Where the Session stood when a prompt was sent.
pub struct Point {
    pub line: String,
    pub sent: Instant,
    /// Offset in active history, or None to restore from the journal's original chain.
    pub history: Option<usize>,
    /// How many transcript entries stood above the prompt.
    pub transcript: usize,
    /// The prompt's number on the current journal chain, which is how
    /// the journal finds it: the list of points can be shorter than the journal's.
    pub index: usize,
}

pub enum Decision {
    Stay,
    Close,
    Previous(String),
    Summarize {
        at: usize,
        context: String,
        before: bool,
    },
    Restore {
        at: usize,
        files: bool,
        conversation: bool,
    },
}

pub struct Picker {
    previous: Option<String>,
    changes: Vec<Entry>,
    focus: usize,
    option: Option<usize>,
    /// The frame that first showed the choices with their focus where it is now.
    pub drawn: Option<u64>,
    /// Whether a frame has shown this screen of it.
    pub shown: bool,
    pub pending: bool,
    context: Draft,
    pub summary_error: bool,
    failed: Option<[String; 2]>,
}

#[derive(Clone, Copy)]
enum Action {
    Both,
    Conversation,
    Code,
    From,
    Until,
    Cancel,
}

use Action::*;

impl Action {
    fn label(self) -> &'static str {
        match self {
            Both => "Restore code and conversation",
            Conversation => "Restore conversation",
            Code => "Restore code",
            From => "Summarize from here",
            Until => "Summarize up to here",
            Cancel => "Never mind",
        }
    }
}

const CONTEXT: &str = ": add context (optional)";

impl Picker {
    pub(super) fn exit_on_interrupt(&self) -> bool {
        self.option.is_some() && !self.pending
    }

    fn offset(&self) -> usize {
        usize::from(self.previous.is_some())
    }

    fn with_files(&self) -> bool {
        self.changes
            .get(self.focus - self.offset())
            .is_some_and(|entry| entry.restore.changed())
    }

    fn options(&self) -> &'static [Action] {
        if self.with_files() {
            &[Both, Conversation, Code, From, Until, Cancel]
        } else {
            &[Conversation, From, Until, Cancel]
        }
    }

    fn choose(&mut self, action: Action) -> Decision {
        match action {
            Cancel => {
                self.option = None;
                self.context.clear();
                self.turned();
            }
            Conversation | Code | Both => {
                return Decision::Restore {
                    at: self.focus - self.offset(),
                    files: matches!(action, Code | Both),
                    conversation: matches!(action, Conversation | Both),
                }
            }
            From | Until => {
                return Decision::Summarize {
                    before: matches!(action, Until),
                    at: self.focus - self.offset(),
                    context: self.context.text(),
                }
            }
        }
        Decision::Stay
    }

    /// The cursor cell of the focused "Summarize" input, on the row that draws it.
    pub fn cursor(&self, points: &[Point], width: usize) -> Option<(usize, usize)> {
        if self.pending {
            return None;
        }
        let focus = self.option?;
        let action = self.options()[focus];
        if !matches!(action, From | Until) {
            return None;
        }
        let end = if self.context.is_empty() {
            CONTEXT.len()
        } else {
            2 + self.context.position(&self.context.rows(usize::MAX / 2)).1
        };
        let mut cells = Options::default();
        self.rows_in(points, width, &mut cells);
        Some((cells.row_of(focus)?, 7 + action.label().len() + end))
    }

    /// rewind-confirmation-120x40.json. The one-line summaries move the top rule down.
    fn confirmation(
        &self,
        rows: &mut Vec<String>,
        point: &Point,
        focus: usize,
        width: usize,
        cells: &mut Options,
    ) {
        let elapsed = point.sent.elapsed().as_secs();
        let age = if elapsed < 60 {
            format!("{elapsed}s")
        } else {
            format!("{}m", elapsed / 60)
        };
        rows.extend([
            "  Restore to the point before you sent this message:".into(),
            String::new(),
            format!("  │ {}", point.line),
            format!("  │ ({age} ago)"),
            String::new(),
        ]);
        let options = self.options();
        let selected = options[focus];
        match selected {
            From => rows.push("  Messages after this point will be summarized.".into()),
            Until => rows.push("  Earlier messages will be summarized. This message and later ones stay as they are.".into()),
            _ => {
                rows.push(if matches!(selected, Both | Conversation) {
                    "  The conversation goes back to before this message."
                } else {
                    "  The conversation will be unchanged."
                }.into());
                rows.push(if matches!(selected, Both | Code) {
                    format!("  {}", self.changes[self.focus - self.offset()].restore.preview())
                } else {
                    "  The code will be unchanged.".into()
                });
            }
        }
        rows.push(String::new());
        for (i, action) in options.iter().enumerate() {
            let marker = if i == focus { '❯' } else { ' ' };
            let context = if i == focus && matches!(action, From | Until) {
                if self.context.is_empty() {
                    CONTEXT.to_owned()
                } else {
                    format!(": {}", self.context.text())
                }
            } else {
                String::new()
            };
            let row = format!("  {marker} {}. {}{context}", i + 1, action.label());
            cells.draw(rows, row, width, 2, i);
        }
        if self.with_files() {
            rows.extend([
                String::new(),
                "  ⚠ Restored files go back whole, losing later changes by anyone. \
                 Bash changes to other files are not undone."
                    .into(),
                String::new(),
            ]);
        }
        #[cfg(test)]
        super::option_clicks::row_below(rows);
    }

    pub fn new(previous: Option<String>, changes: Vec<Entry>) -> Self {
        Self {
            focus: changes.len() + usize::from(previous.is_some()),
            previous,
            changes,
            option: None,
            failed: None,
            context: Draft::default(),
            drawn: None,
            shown: false,
            pending: false,
            summary_error: false,
        }
    }

    /// Another screen of it takes the place of the last one, which no frame has shown yet.
    pub fn turned(&mut self) {
        self.shown = false;
        self.drawn = None;
    }

    pub fn failure(&mut self, count: usize) {
        self.option = None;
        let noun = if count == 1 { "file" } else { "files" };
        self.failed = Some([
            "  ✘ Failed to restore the code:".into(),
            format!("    No files were restored: {count} {noun} failed (backup missing, or the file could not be updated)"),
        ]);
    }

    pub fn conversation_failure(&mut self) {
        self.option = None;
        self.failed = Some([
            "  ✘ Failed to restore the conversation.".into(),
            "    The code was restored. The conversation is unchanged.".into(),
        ]);
    }

    pub fn summary_failure(&mut self, reason: String) {
        self.pending = false;
        self.turned();
        self.option = None;
        self.summary_error = true;
        self.failed = Some(["  ✘ Couldn't summarize:".into(), format!("    {reason}")]);
    }

    /// Whether the confirmation of a point, with its choices, is shown.
    pub fn confirming(&self) -> bool {
        self.option.is_some() && !self.pending && self.failed.is_none()
    }

    /// Gives the confirmation's choice `index` the focus, and returns whether Enter is then to
    /// choose it: a choice that is an input only takes the focus
    /// (tests/fixtures/terminal/dialog-option-clicks-120x40.json, the rewind cases).
    pub fn click(&mut self, index: usize) -> bool {
        let input = matches!(self.options()[index], From | Until);
        let moved = self.option.replace(index) != Some(index);
        if input && moved {
            self.drawn = None;
        }
        !input
    }

    /// Whether `key` chooses something: Enter, or a choice's number where no input takes it.
    pub fn answers(&self, key: Key) -> bool {
        let input = (self.option).is_some_and(|i| matches!(self.options()[i], From | Until));
        match key.folded_digit() {
            Key::Enter => true,
            Key::Char('1'..='6') => self.confirming() && !input,
            _ => false,
        }
    }

    /// Whether a context stands in the field that has the focus.
    pub fn filled(&self) -> bool {
        let field = (self.option).is_some_and(|i| matches!(self.options()[i], From | Until));
        field && !self.context.is_empty()
    }

    pub fn paste(&mut self, text: &str) {
        if !self.pending
            && self
                .option
                .is_some_and(|i| matches!(self.options()[i], From | Until))
        {
            self.context.insert(&text.replace(['\r', '\n'], ""));
        }
    }

    pub fn key(&mut self, key: Key) -> Decision {
        if self.pending {
            return Decision::Stay;
        }
        let count = self.changes.len() + self.offset();
        if self.failed.is_some() {
            return if key == Key::Esc {
                Decision::Close
            } else {
                Decision::Stay
            };
        }
        if let Some(focus) = self.option {
            let options = self.options();
            let n = options.len();
            if matches!(options[focus], From | Until) {
                match key {
                    Key::Char(c) => self.context.insert(c.encode_utf8(&mut [0; 4])),
                    Key::Backspace => self.context.backspace(),
                    Key::Delete => self.context.delete(),
                    Key::Left => self.context.left(),
                    Key::Right => self.context.right(),
                    Key::Home => self.context.home(usize::MAX / 2),
                    Key::End => self.context.end(usize::MAX / 2),
                    _ => {}
                }
                if matches!(key, Key::Char(_)) {
                    return Decision::Stay;
                }
            }
            match key.folded_digit() {
                Key::Esc => {
                    self.option = None;
                    self.context.clear();
                    self.turned();
                }
                Key::Up => self.option = Some((focus + n - 1) % n),
                Key::Down => self.option = Some((focus + 1) % n),
                Key::Enter => return self.choose(options[focus]),
                Key::Char(digit @ '1'..='6') => {
                    if let Some(&action) = options.get(digit as usize - '1' as usize) {
                        if !matches!(action, From | Until) {
                            return self.choose(action);
                        }
                    }
                }
                _ => {}
            }
            if self.option != Some(focus) {
                self.drawn = None;
            }
            return Decision::Stay;
        }
        match key {
            Key::Esc => return Decision::Close,
            Key::Enter if self.focus < self.offset() => {
                return Decision::Previous(self.previous.take().unwrap())
            }
            Key::Enter if self.focus < count => {
                self.option = Some(0);
                self.turned();
            }
            Key::Enter if count > 0 && self.focus == count => return Decision::Close,
            Key::Up | Key::CtrlP | Key::Char('k') => self.focus = self.focus.saturating_sub(1),
            Key::Down | Key::CtrlN | Key::Char('j') => self.focus = (self.focus + 1).min(count),
            Key::Home => self.focus = 0,
            Key::End => self.focus = count,
            _ => {}
        }
        Decision::Stay
    }

    pub fn rows(&self, points: &[Point], width: usize) -> Vec<String> {
        self.rows_in(points, width, &mut Options::default())
    }

    /// The picker's rows, and in `cells` the cells of a confirmation's choices.
    pub fn rows_in(&self, points: &[Point], width: usize, cells: &mut Options) -> Vec<String> {
        let mut rows = vec!["▔".repeat(width), "  Rewind".into(), String::new()];
        if self.pending {
            rows.extend([
                "  Compacting conversation…".into(),
                String::new(),
                "  Esc to cancel".into(),
            ]);
            return rows;
        }
        if let Some(failed) = &self.failed {
            if self.summary_error {
                let label = " Error compacting conversation ▔";
                rows[0] = format!(
                    "{}{label}",
                    "▔".repeat(width.saturating_sub(label.chars().count()))
                );
            }
            rows.extend(failed.iter().cloned());
            rows.extend([String::new(), "  Esc to cancel".into()]);
            return rows;
        }
        if let Some(focus) = self.option {
            let point = &points[self.focus - self.offset()];
            self.confirmation(&mut rows, point, focus, width, cells);
            return rows;
        }
        if points.is_empty() && self.previous.is_none() {
            rows.extend([
                "  Nothing to rewind to yet.".into(),
                String::new(),
                "  Esc to cancel".into(),
            ]);
            return rows;
        }
        rows.push("  Restore the code and/or conversation to the point before…".into());
        rows.push(String::new());
        let marker = |i| if i == self.focus { '❯' } else { ' ' };
        if let Some(id) = &self.previous {
            rows.extend([
                format!("  {} /resume {id} (previous session)", marker(0)),
                String::new(),
                String::new(),
            ]);
        }
        for (i, point) in points.iter().enumerate() {
            let summary = self
                .changes
                .get(i)
                .map(|entry| entry.turn.summary())
                .unwrap_or_else(|| "No code changes".into());
            rows.push(format!("  {} {}", marker(i + self.offset()), point.line));
            rows.push(format!("    {summary}"));
            rows.push(String::new());
        }
        rows.push(format!(
            "  {} (current)",
            marker(points.len() + self.offset())
        ));
        rows.extend([String::new(), String::new(), String::new()]);
        rows.push("  ↑/↓ to navigate · Enter to continue · Esc to cancel".into());
        rows
    }
}

pub(super) const COMPACTED_BANNER: &str = "∷ Conversation compacted (ctrl+o for the summary)";

pub fn is_compacted_banner(entry: &Transcript) -> bool {
    matches!(entry, Transcript::Rows(rows) if rows.first().is_some_and(|row| row == COMPACTED_BANNER))
}

/// Whether the classic renderer's screen starts at a compaction.
pub(super) fn starts_at_compaction(entries: &[Transcript]) -> bool {
    matches!(entries.first(), Some(Transcript::Compacted { .. }))
}

/// The line under the banner that names the journal shown as `location`.
pub(super) fn saved_line(location: &str) -> String {
    format!("Earlier messages are saved in {location}")
}

/// Where what a compaction keeps starts among `entries`, all that draws `reply`, the Model's last
/// message ([`crate::domain::journal::shown_reply`]): the entry and, in a group, the member; or
/// the end when that message leaves the screen too. The thinking a message begins with is its
/// first row (fixtures/context/compact-detail-thinking-120x40.json).
pub fn kept_from(entries: &[Transcript], reply: Option<&Message>) -> (usize, usize) {
    let (mut words, mut thoughts, mut calls) = (0, 0, Vec::new());
    match reply {
        Some(Message::AssistantBlocks(blocks)) => {
            for block in blocks {
                match block {
                    Content::Text(text) => words += usize::from(!text.trim().is_empty()),
                    // Its last words tell where a message starts, but for what came before them.
                    _ if words > 0 => {}
                    Content::Thinking {
                        thinking,
                        took: Some(_),
                        ..
                    } => thoughts += usize::from(!thinking.trim().is_empty()),
                    Content::ToolUse(call) => calls.push(call),
                    _ => {}
                }
            }
        }
        Some(_) => words = 1,
        None => {}
    }
    // A quiet /loop tick's reply is folded under the tick after it.
    let replied = |entry: &Transcript| match entry {
        Transcript::Folded(entry) => matches!(**entry, Transcript::Reply { .. }),
        entry => matches!(entry, Transcript::Reply { .. }),
    };
    let mut start = (entries.len(), 0);
    if words > 0 {
        let mut replies = (0..entries.len()).rev().filter(|&at| replied(&entries[at]));
        let Some(first) = replies.nth(words - 1) else {
            return start;
        };
        start = (first, 0);
        // The history has a Turn without calls as its words alone: the thinking right above them
        // is of the same message.
        if let (Some(Message::Assistant(_)), Some(Transcript::Group(members))) =
            (reply, entries[..first].last())
        {
            let above = members.iter().rev();
            thoughts = above.take_while(|member| member.is_thought()).count();
        }
    }
    // The calls in a group have their IDs there. Of the others that leave rows only the number is
    // known.
    let members = || {
        entries.iter().flat_map(|entry| match entry {
            Transcript::Group(members) => members.as_slice(),
            _ => &[],
        })
    };
    calls.retain(|call| leaves_rows(&call.name));
    let all = calls.len();
    calls.retain(|call| members().any(|member| member.id == call.id));
    let mut joined = calls.len();
    let mut alone = all - joined;
    for (at, entry) in entries[..start.0].iter().enumerate().rev() {
        if thoughts + joined + alone == 0 {
            break;
        }
        match entry {
            Transcript::Group(members) => {
                for (member, call) in members.iter().enumerate().rev() {
                    if call.is_thought() && thoughts > 0 {
                        thoughts -= 1;
                    } else if makes_call(reply, &call.id) {
                        joined = joined.saturating_sub(1);
                    } else if call.kind == Kind::Loaded {
                        continue;
                    } else {
                        return start;
                    }
                    start = (at, member);
                }
            }
            entry if replied(entry) => break,
            entry if alone > 0 && draws_call(entry) => {
                alone -= 1;
                start = (at, 0);
            }
            _ => {}
        }
    }
    start
}

/// Whether a call of `tool` leaves something in the transcript.
fn leaves_rows(tool: &str) -> bool {
    !matches!(
        tool,
        "ToolSearch" | "ListAgents" | "SendMessage" | "ScheduleWakeup"
    )
}

/// Whether `entry` is of the kinds that draw one call, which ran or did not.
fn draws_call(entry: &Transcript) -> bool {
    matches!(
        entry,
        Transcript::Rows(_)
            | Transcript::SuccessfulCall(_)
            | Transcript::Answered { .. }
            | Transcript::FileChange { .. }
            | Transcript::FileError { .. }
            | Transcript::Tool { .. }
            | Transcript::ShellChange(_)
            | Transcript::Workflow { .. }
            | Transcript::Agent { .. }
            | Transcript::ApprovedPlan { .. }
            | Transcript::RejectedPlan { .. }
    )
}

/// Whether `reply` made the call `id`.
pub(super) fn makes_call(reply: Option<&Message>, id: &str) -> bool {
    matches!(reply, Some(Message::AssistantBlocks(blocks)) if blocks.iter().any(
        |block| matches!(block, Content::ToolUse(call) if call.id == id)
    ))
}

/// `reply` but for its call `id`.
pub(super) fn without_call(reply: &Message, id: &str) -> Message {
    let mut reply = reply.clone();
    if let Message::AssistantBlocks(blocks) = &mut reply {
        blocks.retain(|block| !matches!(block, Content::ToolUse(call) if call.id == id));
    }
    reply
}

/// [`kept_from`], or `pending` when what waits for the compaction comes first. Thinking that
/// `reply` begins with has no time from here on ([`Kind::Thought`]).
fn cut(entries: &mut [Transcript], reply: Option<&Message>, pending: usize) -> (usize, usize) {
    let (at, first) = kept_from(entries, reply);
    if at >= pending {
        return (pending, 0);
    }
    if let Transcript::Group(members) = &mut entries[at] {
        // Thinking after the message's first call is drawn above that call all the same.
        let begins = match reply {
            Some(Message::AssistantBlocks(blocks)) => {
                matches!(blocks.first(), Some(Content::Thinking { .. }))
            }
            _ => true,
        };
        if let (true, Kind::Thought(took)) = (begins, &mut members[first].kind) {
            *took = None;
        }
    }
    (at, first)
}

/// The entries a compaction puts above what the classic renderer keeps.
pub(super) const COMPACTED_HEAD: usize = 2;

/// The classic renderer's transcript after a compaction: `compacted`, its summary and the entries
/// from the one that draws `reply` on, or from `pending` on when no entry draws it: what waits for
/// the compaction stays. Gives the first entry kept. A group that earlier rounds share keeps what
/// is of `reply`. The points of the prompts still drawn follow their entries; those of removed
/// prompts go (fixtures/context/compact-classic-120x40.json, auto-compact-screen-120x40.json).
pub fn replace_compacted(
    entries: &mut Vec<Transcript>,
    points: &mut Vec<Point>,
    compacted: Transcript,
    summary: String,
    reply: Option<&Message>,
    pending: usize,
) -> usize {
    let (start, first) = cut(entries, reply, pending);
    if let Some(Transcript::Group(members)) = entries.get_mut(start) {
        members.drain(..first);
    }
    let head: [_; COMPACTED_HEAD] = [compacted, Transcript::Summary(summary)];
    entries.splice(..start, head);
    // A prompt that a rewind summary covered has no entry left: it points at the end.
    points.retain(|point| point.transcript > start);
    for point in points {
        point.transcript = point.transcript - start + COMPACTED_HEAD;
    }
    start
}

/// The fullscreen renderer's transcript after a compaction: every entry stays, and `summary`
/// goes above the one that draws `reply`, or above `pending` when no entry draws it
/// (fixtures/context/compact-detail-120x40.json). Gives the place it took among them, which the
/// points below follow. In a group that earlier rounds share it takes none: it goes above the
/// first member of `reply` there, and the group stays one
/// (fixtures/context/compact-detail-edges-120x40.json).
pub(super) fn insert_summary(
    entries: &mut Vec<Transcript>,
    points: &mut [Point],
    summary: String,
    reply: Option<&Message>,
    pending: usize,
) -> Option<usize> {
    let (at, first) = cut(entries, reply, pending);
    if let Some(Transcript::Group(members)) = entries.get_mut(at) {
        if !super::grouped::silent(&members[..first]) {
            members.insert(first, super::grouped::Folded::compacted(&summary));
            return None;
        }
    }
    entries.insert(at, Transcript::Summary(summary));
    for point in points.iter_mut().filter(|point| point.transcript >= at) {
        point.transcript += 1;
    }
    Some(at)
}

/// Apply the same transcript edit live and while reading a journal.
pub fn show_summary(
    entries: &mut Vec<Transcript>,
    points: &mut Vec<Point>,
    boundary: &RewindSummary,
    checkpoints: &[usize],
    path: Option<&std::path::Path>,
    home: Option<&std::path::Path>,
) {
    // Only failed or withdrawn Turns are absent from the picker on replay.
    let record = |p: &Point| checkpoints.get(p.index).copied().unwrap_or(p.index);
    points.retain(|p| !boundary.omitted.contains(&record(p)));
    let at = match boundary.cut {
        Some(cut) => {
            let Some(at) = points.iter().position(|p| record(p) == cut) else {
                return;
            };
            at
        }
        None => points.len(),
    };
    let direction = if boundary.before { "up to" } else { "from" };
    let mut rows = vec![
        "● Summarized conversation".into(),
        match boundary.count {
            Some(n) => format!("    ⎿  Summarized {n} messages {direction} this point"),
            None => format!("    ⎿  Summarized {direction} this point"),
        },
    ];
    if !boundary.context.is_empty() {
        rows.push(format!("       Context: “{}”", boundary.context));
    }
    rows.push("       (ctrl+o to expand history)".into());
    if boundary.before {
        let start = points.get(at).map_or(entries.len(), |p| p.transcript);
        entries.splice(
            start..start,
            [
                Transcript::Rows(rows),
                Transcript::Summarized(boundary.summary.clone()),
            ],
        );
        for point in &mut points[at..] {
            point.transcript += 2;
        }
        return;
    }
    entries.truncate(points[at].transcript);
    // A compaction's banner stays the only one.
    if !starts_at_compaction(entries) {
        let mut banner = vec![COMPACTED_BANNER.into()];
        if let Some(path) = path {
            let location = super::view::shown_workspace(path, home);
            let line = saved_line(&location);
            banner.extend(
                super::wrap::graphemes(&line, 57)
                    .into_iter()
                    .map(|row| format!("  {row}")),
            );
        }
        entries.insert(0, Transcript::Rows(banner));
        for point in &mut points[..at] {
            point.transcript += 1;
        }
    }
    entries.push(Transcript::Rows(rows));
    entries.push(Transcript::Summarized(boundary.summary.clone()));
    for point in &mut points[at..] {
        point.transcript = entries.len();
    }
}
