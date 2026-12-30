//! The screen-reader mode (f02/R40): flat lines on the main screen, without decorative borders,
//! glyphs or animations, with the terminal's own cursor, and the timing of what it writes and
//! announces (fixtures/terminal/screen-reader-120x40.json; the activation and the timing variables
//! from chunk-74vjqhew.js, the line writer from chunk-jejvrp4j.js, static reading). The
//! accessibility and native-cursor variables, which show the terminal's cursor in the decorated
//! renderer, are read here too.

use std::borrow::Cow;
use std::time::{Duration, Instant};

use super::conversation::{web_permission_text, DIFF_INDENT, INTERRUPTION};
use super::glyphs::glyphs;
use super::grouped::{self, Folded, Kind};
use super::markdown;
use super::printable;
use super::rewind;
use super::theme::Level;
use super::view::{self, Entry, Frame, COMMAND, DETAILED_FOOTER, PRODUCT, VERSION};
use super::wrap;
use crate::adapters::output::safe_mode;
use crate::application::tools::bash::NO_OUTPUT;

/// The first frame waits this long after the banner unless a key comes first.
const STARTUP_QUIET: Duration = Duration::from_millis(3_000);
const MAX_STARTUP_QUIET_MS: u64 = 600_000;
const MAX_PREPARK_MS: u64 = 5_000;
/// A held announcement stays this long before anything is drawn over it.
const HOLD: Duration = Duration::from_millis(1_000);
const MAX_HOLD_MS: u64 = 10_000;
/// More new announcement lines than this, or than a quarter of the screen, are written once and
/// not kept below the frame.
const KEPT_ANNOUNCEMENT_LINES: usize = 3;
/// The answer line of a numbered prompt; the typed digits follow it.
const SELECT: &str = "Then Enter to submit or Escape to cancel:";
/// What stands before the title of a prompt that asks for a permission.
pub(super) const PERMISSION: &str = "Permission Required: ";
/// The prefix of the draft's line: a dollar sign, a no-break space and a space.
const DRAFT: &str = "$\u{a0} ";
/// What ends a row that left something out.
const EXPAND: &str = " (ctrl+o to expand)";

/// The mode, as it was turned on, and its timing variables (ADR 0004 names them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Settings {
    /// `flag` or `env`, as the banner names it.
    pub(super) source: &'static str,
    pub(super) quiet: Duration,
    pub(super) prepark: Duration,
    pub(super) hold: Duration,
    /// Keep a held announcement below the lines that are drawn over it.
    pub(super) rewrite: bool,
}

impl Settings {
    /// The mode `--ax-screen-reader` (`flag`) or `RYUZI_AX_SCREEN_READER` turns on; the option
    /// wins over the variable, which turns it off when it says no.
    pub(super) fn read(flag: bool, var: impl Fn(&str) -> Option<String>) -> Option<Settings> {
        let source = match (flag, yes_or_no(var("RYUZI_AX_SCREEN_READER"))) {
            (true, _) => "flag",
            (false, Some(true)) => "env",
            _ => return None,
        };
        let millis = |name, default: Duration, max| {
            whole(var(name)).map_or(default, |ms: u64| Duration::from_millis(ms.min(max)))
        };
        Some(Settings {
            source,
            quiet: millis(
                "RYUZI_AX_STARTUP_QUIET_MS",
                STARTUP_QUIET,
                MAX_STARTUP_QUIET_MS,
            ),
            prepark: millis("RYUZI_AX_PREPARK_MS", Duration::ZERO, MAX_PREPARK_MS),
            hold: millis("RYUZI_AX_ANNOUNCEMENT_HOLD_MS", HOLD, MAX_HOLD_MS),
            rewrite: yes_or_no(var("RYUZI_AX_REWRITE_HELD_ANNOUNCEMENT")).unwrap_or(false),
        })
    }

    /// The line the mode writes first.
    pub(super) fn banner(&self) -> String {
        format!("[Screen Reader Mode: on via {}]", self.source)
    }
}

/// Where the decorated renderer shows the caret: in a drawn cell, or with the terminal's own
/// cursor, which `RYUZI_ACCESSIBILITY` also puts on a prompt's chosen option and
/// `RYUZI_NATIVE_CURSOR` hides there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Caret {
    Drawn,
    Terminal { on_choices: bool },
}

impl Caret {
    pub(super) fn read(var: impl Fn(&str) -> Option<String>) -> Caret {
        if yes(var("RYUZI_ACCESSIBILITY")) {
            Caret::Terminal { on_choices: true }
        } else if yes(var("RYUZI_NATIVE_CURSOR")) {
            Caret::Terminal { on_choices: false }
        } else {
            Caret::Drawn
        }
    }
}

/// A true or false value of a variable, or none for any other.
fn yes_or_no(value: Option<String>) -> Option<bool> {
    crate::adapters::input::variable::yes_or_no(&value?)
}

fn yes(value: Option<String>) -> bool {
    yes_or_no(value) == Some(true)
}

/// A whole number of at least 0: the leading digits of the value, as the reference parses it.
fn whole(value: Option<String>) -> Option<u64> {
    let value = value?;
    let digits: String = value
        .trim()
        .trim_start_matches('+')
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// What the flat screen shows besides the frame: the tool call of the running Turn and its
/// state, the digits typed into a numbered prompt and whether the open panel asks for permission.
#[derive(Default)]
pub(super) struct Extra<'a> {
    pub(super) live: Vec<Live>,
    pub(super) digits: &'a str,
    /// The open panel is a permission prompt, whose lines above its question are quoted.
    pub(super) permission: bool,
    /// The draft's text and what of it stands before the cursor.
    pub(super) draft: (String, String),
    /// The plan its open dialog asks about, which is read whole in the place of the rows the
    /// panel shows of it.
    pub(super) plan: Option<String>,
    /// An open question's own flat lines and the caret's line and column among them, which stand
    /// for the panel's rows.
    pub(super) question: Option<(Vec<String>, (usize, usize))>,
}

/// What a running Turn does, as the mode reads it.
pub(super) enum Live {
    /// The open group as the classic renderer draws it, and whether a call of it failed.
    Group(Vec<String>, bool),
    /// A command that ran without joining a group, as the transcript will hold it.
    Ended(Entry),
    /// `Bash (mkdir made)` and `Waiting…`, `Running…` or `Done`, or the lines of what a sub-agent
    /// does.
    Call(String, String),
    /// The row that offers to move the command to the background.
    Offer(&'static str),
}

/// The frame's flat lines on a screen `width` columns wide, and the caret, when the frame puts
/// it somewhere other than the end of the last line.
pub(super) fn lines(
    frame: &Frame,
    extra: &Extra,
    width: usize,
) -> (Vec<String>, Option<(usize, usize)>) {
    let mut lines = vec![format!("{PRODUCT} v{VERSION}")];
    lines.extend(frame.model.clone());
    if !frame.workspace.is_empty() {
        lines.push(frame.workspace.to_owned());
    }
    lines.extend(safe_mode::by().into_iter().flat_map(view::safe_mode_texts));
    for text in [&frame.info, &frame.startup, &frame.announcement]
        .into_iter()
        .flatten()
    {
        lines.extend(text.lines().filter_map(flat));
    }
    let code = markdown::Code {
        theme: (!frame.plain_code).then(|| frame.colours.theme_name()),
        level: Level::None,
    };
    // Every `!` output but the last folds, until the detailed transcript reads it whole
    // (screen-reader-details-120x40.json, shell).
    let latest_shell = frame
        .transcript
        .iter()
        .rposition(|entry| matches!(entry, Entry::Shell { .. }));
    for (index, entry) in frame.transcript.iter().enumerate() {
        let older = !frame.detailed && latest_shell.is_some_and(|last| index < last);
        match older.then(|| view::shell_preview(entry, width)).flatten() {
            Some((folded, cut)) => {
                lines.extend(entry_lines(&folded, width, code, false, frame.verbose));
                if let Some(more) = lines.last_mut().filter(|_| cut) {
                    more.push_str(EXPAND);
                }
            }
            None => lines.extend(entry_lines(
                entry,
                width,
                code,
                frame.detailed,
                frame.verbose,
            )),
        }
    }
    if extra.live.is_empty() {
        let group = frame.group.iter().flat_map(|group| group.iter());
        lines.extend(group.filter_map(|row| live(row)));
    }
    for part in &extra.live {
        match part {
            // A running group is read as one call: its count and hint, `tool error:` once a call
            // of it failed (screen-reader-questions-and-groups-120x40.json, r1-active and
            // r3-active).
            Live::Group(rows, failed) => {
                let mut rows = rows.iter().filter_map(|row| flat(row));
                lines.extend(rows.next().map(|row| format!("{} {row}", label(*failed))));
                lines.extend(rows);
            }
            Live::Ended(entry) => {
                let ended = entry_lines(entry, width, code, frame.detailed, frame.verbose);
                lines.extend(ended);
            }
            Live::Call(call, state) => {
                // A running command is cut as an ended one is, outside the detailed transcript
                // and the verbose view (chunk-da1c6w77.js `x`, chunk-d6s07s7y.js).
                let command = (call.strip_prefix("Bash ("))
                    .and_then(|rest| rest.strip_suffix(')'))
                    .filter(|_| !frame.detailed && !frame.verbose);
                let call = match command {
                    Some(command) => format!("Bash ({})", view::shortened_command(command)),
                    None => call.clone(),
                };
                lines.push(format!("tool: {call}"));
                lines.extend((!state.is_empty()).then(|| state.clone()));
            }
            Live::Offer(row) => lines.push((*row).to_owned()),
        }
    }
    let mut caret = None;
    if let Some((rows, (row, column))) = &extra.question {
        caret = Some((lines.len() + row, *column));
        lines.extend(rows.iter().cloned());
    } else if let Some(panel) = &frame.panel {
        let plan = extra.plan.as_deref();
        let plan = plan.map(|plan| {
            let lines = message_lines(plan, width, code).into_iter();
            let shown = lines.map(|line| web_permission_text(&line, false).into_owned());
            shown.collect()
        });
        let (rows, answer) = panel_lines(panel, extra, plan);
        caret = answer.map(|(row, column)| (lines.len() + row, column));
        lines.extend(rows);
    } else if frame.detailed {
        // The detailed transcript has no draft, footer or notice
        // (screen-reader-details-120x40.json, the detail snapshots).
        let action = if frame.show_all {
            "collapse"
        } else {
            "show all"
        };
        let footer = DETAILED_FOOTER.trim_start();
        lines.push(format!("{footer} · ctrl+e to {action} verbose"));
    } else {
        if let Some(spinner) = &frame.spinner {
            lines.extend(spinner_line(spinner));
        }
        if frame.waiting {
            lines.push(super::typing::WAITING.trim_start().to_owned());
        }
        lines.extend(frame.tip.as_deref().and_then(flat));
        if let Some(panel) = &frame.diff {
            lines.extend(panel.read.iter().cloned());
        }
        let footers = frame.footer.iter().flat_map(|text| text.lines());
        lines.extend(footers.filter_map(|row| under_footer(row).or_else(|| footer(row))));
        lines.extend(frame.notice.as_deref().and_then(notice));
        let (text, before) = &extra.draft;
        if !text.is_empty() {
            let before = format!("{DRAFT}{before}");
            let last = before.rsplit('\n').next().unwrap_or_default();
            let row = lines.len() + before.matches('\n').count();
            caret = Some((row, wrap::cells(last)));
        }
        let draft = format!("{DRAFT}{text}");
        lines.extend(draft.split('\n').map(|line| line.trim_end().to_owned()));
    }
    let mut wrapped = Vec::with_capacity(lines.len());
    let mut placed = None;
    for (index, line) in lines.into_iter().enumerate() {
        if let Some((_, column)) = caret.filter(|(row, _)| *row == index) {
            let width = width.max(1);
            placed = Some((wrapped.len() + column / width, column % width));
        }
        // The writer erases as many rows as it wrote lines, so each line is one row.
        for line in line.split('\n') {
            if wrap::cells(line) > width {
                wrapped.extend(wrap::words(line, width));
            } else {
                wrapped.push(line.to_owned());
            }
        }
    }
    (wrapped, placed)
}

/// The lines of an entry of the transcript: the prompt after `you:`, the reply's Markdown rows
/// without colours after the command's name, a tool call after `tool:` with its state, a `!`
/// command after `!` and two spaces with its output, and every other row without its glyph. A
/// reply keeps its blank rows and draws a fence as the reply renderer does, its language name on
/// a row of its own when `code` finds no grammar for it
/// (fixtures/terminal/mermaid-fences-120x40.json, `seed-reader-*` and `default-reader-*`).
/// `detailed` reads what the collapsed rows leave out
/// (fixtures/terminal/screen-reader-details-120x40.json). The `verbose` view reads a command
/// whole.
fn entry_lines(
    entry: &Entry,
    width: usize,
    code: markdown::Code,
    detailed: bool,
    verbose: bool,
) -> Vec<String> {
    let entry = printable::entry(entry, printable::Place::Read);
    let entry = entry.as_ref();
    match entry {
        Entry::Summary(summary) | Entry::Summarized(summary) if detailed => {
            std::iter::once("Compact summary")
                .chain(summary.lines().map(str::trim_end))
                .map(str::to_owned)
                .collect()
        }
        Entry::Summary(_) | Entry::Summarized(_) => Vec::new(),
        // The banner without its mark, and the saved-file line wrapped at the screen's edge with
        // no indent (compact-classic-120x40.json, the reader launches).
        Entry::Compacted { path, .. } => {
            let banner = rewind::COMPACTED_BANNER.trim_start_matches(view::NOTICE);
            let mut lines = vec![banner.to_owned()];
            if let Some(path) = path {
                lines.extend(wrap::hard(&rewind::saved_line(path), width));
            }
            lines
        }
        // A folded /loop tick is read only with the detailed transcript, as it is drawn.
        Entry::Folded(folded) if detailed => entry_lines(folded, width, code, detailed, verbose),
        Entry::ToolError(error) if detailed => error.clone(),
        Entry::ToolError(_) => vec!["Invalid tool parameters".into()],
        Entry::CallError { detail, .. } if detailed => detail.clone(),
        Entry::Shell { line, result } => format!("!  {line}")
            .split('\n')
            .chain(result.iter().map(|row| row.trim_end()))
            .map(str::to_owned)
            .collect(),
        Entry::FileChange { .. } => {
            // The error of a missing tool that joined the change's rows is not one of its lines;
            // the laid rows end with those errors as the entry holds them.
            let errors = view::joined_errors(entry);
            let mut lines = entry
                .laid_held(width, detailed, false, view::Alone::Commands)
                .rows;
            lines.truncate(lines.len() - errors.len());
            let mut lines = change_lines(&lines);
            lines.extend(errors.iter().filter_map(|row| flat(row)));
            lines
        }
        Entry::FileError {
            rows, path, error, ..
        } => {
            let mut title = rows.first().cloned().unwrap_or_default();
            // The detailed transcript names the whole path, and its error stands for the row
            // that says what failed.
            if let Some((verb, _)) = title
                .split_once('(')
                .filter(|_| detailed && !path.is_empty())
            {
                title = format!("{verb}({path})");
            }
            let error = error.lines().filter(|_| detailed).map(str::to_owned);
            let after = rows.iter().skip(if detailed { 2 } else { 1 });
            std::iter::once(format!("{} {}", label(true), call(&title)))
                .chain(error)
                .chain(after.filter_map(|row| flat(row)))
                .collect()
        }
        Entry::Submitted { line, result } | Entry::SlashPrompt { line, result } => {
            let mut lines: Vec<String> = line
                .split('\n')
                .enumerate()
                .map(|(index, line)| match index {
                    0 => format!("you: {line}"),
                    _ => line.to_owned(),
                })
                .collect();
            lines.extend(result.iter().filter_map(|row| flat(row)));
            lines
        }
        Entry::Reply { text, label } => {
            let reply = markdown::read(text, width, code)
                .into_iter()
                .enumerate()
                .map(|(index, line)| match index {
                    0 => format!("{COMMAND}: {}", line.trim_end()),
                    _ => line.trim_end().to_owned(),
                });
            let stamp = label.iter().filter(|_| detailed).cloned();
            stamp.chain(reply).collect()
        }
        Entry::Tool {
            summary,
            title,
            result,
            ..
        } if title.starts_with("● Bash(") => {
            let title = match detailed || verbose {
                true => title.into(),
                false => view::shortened(title),
            };
            call_lines(&title, result, summary.ends_with(" failed"))
        }
        Entry::ShellChange(change) => {
            let title = match detailed || verbose {
                true => change.title.as_str().into(),
                false => view::shortened(&change.title),
            };
            let mut lines = vec![format!("{} {}", label(false), call(&title))];
            lines.extend(change.result.iter().cloned());
            lines.extend(change.read(detailed, signed));
            lines
        }
        Entry::Tool { title, .. } => vec![format!("tool: {}", call(title)), "Done".into()],
        Entry::SuccessfulCall(rows) => {
            let mut rows = rows.iter();
            let mut lines: Vec<String> = rows
                .next()
                .map(|title| format!("tool: {}", call(title)))
                .into_iter()
                .collect();
            lines.push("Done".into());
            lines.extend(rows.filter_map(|row| flat(row)));
            lines
        }
        Entry::Group(members) => group_lines(members, detailed, verbose),
        // A question's answers keep their bullets (screen-reader-questions-and-groups-120x40.json,
        // q-done and e-esc). A file change that no longer applied is a failed call.
        Entry::Answered { row, result } => {
            let failed = ["● Update(", "● Write(", "● Edit Notebook("]
                .iter()
                .any(|name| row.starts_with(name))
                && result.first().is_some_and(|row| row.starts_with("Error: "));
            let title = match failed {
                true => Some(format!("{} {}", label(true), call(row))),
                false => flat(row),
            };
            title
                .into_iter()
                .chain(
                    (result.iter().flat_map(|line| line.lines()))
                        .map(|line| line.trim().to_owned())
                        .filter(|line| !line.is_empty()),
                )
                .collect()
        }
        Entry::OwnCall {
            title,
            result,
            detail,
            failed,
            ..
        } => {
            let whole = detail.as_ref().filter(|_| detailed || verbose);
            let shown = whole.unwrap_or(result).iter();
            let shown = shown.map(|line| line.trim().to_owned());
            let mut lines = vec![format!("{} {}", label(*failed), own_title(title))];
            lines.extend(shown.filter(|line| !line.is_empty()));
            if *failed && detail.is_some() && whole.is_none() {
                if let Some(count) = lines.last_mut() {
                    count.push_str(EXPAND);
                }
            }
            lines
        }
        // A message is its row until the detailed transcript reads who sent it, a teammate's
        // under its summary, and its body.
        Entry::PeerMessage {
            name,
            summary,
            body,
        } if detailed => {
            let summary = summary.as_deref().unwrap_or_default();
            let header = format!("@ {name}  {summary}");
            let mut lines = at_edge(&header, width);
            lines.extend(message_lines(body, width, code));
            lines
        }
        Entry::AgentMessage { name, body } if detailed => {
            let mut lines = at_edge(&format!("Message from {name}"), width);
            lines.extend(message_lines(body, width, code));
            lines
        }
        Entry::ObserverReport { .. } if detailed => entry
            .laid_held(width, true, false, view::Alone::Commands)
            .rows
            .iter()
            .filter_map(|row| flat(row))
            .collect(),
        // The detailed transcript reads the whole script.
        Entry::Workflow {
            title,
            detail,
            task,
            result,
        } => {
            let title = if detailed { detail } else { title };
            let lines = workflow_lines(title, task.is_some(), result);
            lines.iter().flat_map(|line| at_edge(line, width)).collect()
        }
        // A plan is read whole, also in the detailed transcript
        // (screen-reader-tables-120x40.json, plan-yes, plan-no, plan-long and plan-wide).
        Entry::ApprovedPlan { text, path } => {
            let mut lines = vec![format!("Approved {PRODUCT}'s plan")];
            if let Some(path) = path {
                let saved = format!("Plan saved to: {path} · /plan to edit");
                lines.extend(at_edge(&saved, width));
            }
            lines.extend(message_lines(text, width, code));
            lines
        }
        Entry::RejectedPlan { preceding, text } => {
            let mut lines: Vec<String> = preceding.iter().filter_map(|row| flat(row)).collect();
            lines.push(format!("Rejected {PRODUCT}'s plan:"));
            lines.extend(message_lines(text, width, code));
            lines
        }
        Entry::Agent { .. } => agent_lines(entry, width, code, detailed),
        // Once the run a Turn waited for was told, the detailed transcript reads the Turn's end
        // in the waiting row's place.
        Entry::Waiting {
            row,
            worked,
            settled,
        } => flat(if detailed && *settled { worked } else { row })
            .into_iter()
            .collect(),
        // The other kinds read as their collapsed rows do, without their glyphs.
        Entry::Folded(_)
        | Entry::Refusal(_)
        | Entry::CallError { .. }
        | Entry::Pasted(_)
        | Entry::Notice(_)
        | Entry::Row(_)
        | Entry::Wrapped(_)
        | Entry::Framed { .. }
        | Entry::Event { .. }
        | Entry::PeerMessage { .. }
        | Entry::AgentMessage { .. }
        | Entry::ObserverReport { .. }
        | Entry::AgentPrompt { .. }
        | Entry::Rows(_) => entry
            .laid_held(width, false, false, view::Alone::Commands)
            .rows
            .iter()
            .filter_map(|row| flat(row))
            .collect(),
    }
}

/// A message's body as its Markdown rows, none of them wrapped before the screen's edge does it,
/// so that a long row of a list keeps its indent
/// (fixtures/terminal/screen-reader-background-entries-120x40.json, teammate and peer).
fn message_lines(body: &str, width: usize, code: markdown::Code) -> Vec<String> {
    let rows = markdown::read(body, usize::MAX, code);
    rows.iter().flat_map(|row| at_edge(row, width)).collect()
}

/// A sub-agent's call after `tool:` with what its row shows: what it came to, that it went to the
/// background, or, after `tool error:`, why it failed. The detailed transcript reads its prompt,
/// its own calls and its answer as well (fixtures/terminal/screen-reader-tables-120x40.json, the
/// agent cases).
fn agent_lines(entry: &Entry, width: usize, code: markdown::Code, detailed: bool) -> Vec<String> {
    let Entry::Agent {
        managed,
        row,
        done,
        result,
        prompt,
        calls,
        ..
    } = entry
    else {
        return Vec::new();
    };
    let failure = result.as_deref().filter(|_| done.is_none());
    let mut lines = vec![format!("{} {}", label(failure.is_some()), call(row))];
    let background = failure.is_none() && done.is_none();
    if background {
        lines.push(match (detailed, managed) {
            (true, _) => "Backgrounded agent".to_owned(),
            (false, true) => "Backgrounded agent (↓ to manage · ctrl+o to expand)".to_owned(),
            (false, false) => format!("Backgrounded agent{EXPAND}"),
        });
    }
    if detailed {
        if !prompt.is_empty() {
            lines.push("Prompt:".to_owned());
            lines.extend(message_lines(prompt, width, code));
        }
        lines.extend(calls.iter().flat_map(|line| at_edge(line, width)));
    }
    if let Some(error) = failure {
        let named = error.starts_with("Error: ") || error == INTERRUPTION;
        let named = if named { "" } else { "Error: " };
        let error = format!("{named}{error}");
        lines.extend(error.lines().flat_map(|line| at_edge(line, width)));
    }
    if let Some(done) = done {
        if let Some(answer) = result.as_deref().filter(|_| detailed) {
            lines.push("Response:".to_owned());
            lines.extend(message_lines(answer, width, code));
        }
        lines.push(done.clone());
        if !detailed {
            lines.push(format!(" {EXPAND}"));
        }
    }
    lines
}

/// A sub-agent's own call and its result as [`agent_lines`] reads them: a command's output, why a
/// call failed, or `Done`.
pub(super) fn child_lines(title: &str, output: &str, failed: bool) -> Vec<String> {
    let mut lines = vec![own_title(title)];
    let shown = output.lines().map(str::trim_end);
    let shown = shown.filter(|line| !line.is_empty() && *line != NO_OUTPUT);
    lines.extend(shown.map(str::to_owned));
    if lines.len() == 1 && !failed {
        lines.push("Done".to_owned());
    }
    lines
}

/// The rows of a line that the screen's edge breaks: its indent and its spaces stay, the one that
/// starts a row after a full one among them (the same recording, teammate and workflow-invalid).
fn at_edge(line: &str, width: usize) -> Vec<String> {
    let rows = wrap::kept(line.trim_end(), width).into_iter();
    rows.map(|row| row.trim_end().to_owned()).collect()
}

/// A Workflow call after `tool:` with the rows under it, a run's tick read as `done:` and its
/// cross as `failed:`; a call that launched none and says why is a `tool error:`, its error's rows
/// and blank rows kept (fixtures/terminal/screen-reader-background-entries-120x40.json,
/// workflow-ok, workflow-fail and workflow-invalid).
fn workflow_lines(title: &str, launched: bool, result: &[String]) -> Vec<String> {
    let glyphs = glyphs();
    let mut rows = result
        .iter()
        .flat_map(|row| row.split('\n'))
        .map(str::trim_end);
    let first = rows.next().unwrap_or_default();
    let cross = first.strip_prefix(glyphs.cross).map(str::trim_start);
    let failed = !launched && (cross.is_some() || first.starts_with("Error:"));
    let first = match (first.strip_prefix(glyphs.tick), cross) {
        (Some(done), _) => format!("done: {}", done.trim_start()),
        (None, Some(error)) if launched => format!("failed: {error}"),
        (None, Some(error)) => error.to_owned(),
        (None, None) => first.to_owned(),
    };
    let title = format!("{} {}", label(failed), call(title));
    (title.split('\n').map(|line| line.trim_end().to_owned()))
        .chain([first])
        .chain(rows.map(str::to_owned))
        .collect()
}

/// The first word of a call's lines: `tool error:` for a call that failed, `tool:` otherwise
/// (chunk-cmp2kfjv.js, `Ipe`).
fn label(failed: bool) -> &'static str {
    match failed {
        true => "tool error:",
        false => "tool:",
    }
}

/// A file change's rows: its call after `tool:`, the row that counts its lines, and its lines in
/// a column of their own, without the result's indent and with a space after a diff's sign
/// (screen-reader-details-120x40.json, short, sixty, edit, hunks and huge).
fn change_lines(rows: &[String]) -> Vec<String> {
    let mut rows = rows.iter();
    let title = rows
        .next()
        .map(|row| format!("{} {}", label(false), call(row)));
    let counted = rows.next().and_then(|row| flat(row));
    let diff = counted
        .as_deref()
        .is_some_and(|row| row.starts_with("Added ") || row.starts_with("Removed "));
    let indent = " ".repeat(DIFF_INDENT);
    let numbered = rows.map(|row| {
        let row = row.strip_prefix(&indent).unwrap_or(row);
        match row.starts_with("… +") {
            true => format!("{row}{EXPAND}"),
            false if diff => signed(row),
            false => row.to_owned(),
        }
    });
    title.into_iter().chain(counted).chain(numbered).collect()
}

/// A diff's row, ` 3 -mark`, as ` 3 - mark`. A row without a number, such as the one that parts
/// two hunks, stays as it is.
fn signed(row: &str) -> String {
    let text = row.trim_start();
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    // The gutter's space and the sign follow the number.
    let at = row.len() - text.len() + digits + 2;
    match row.split_at_checked(at) {
        Some((head, rest)) if digits > 0 => format!("{head} {rest}"),
        _ => row.to_owned(),
    }
}

/// A call read on its own: `tool: Bash (printf hello)` and its output, or `Done` when it had
/// none; a failed one after `tool error:` with its error (screen-reader-120x40.json and
/// screen-reader-questions-and-groups-120x40.json, b1, b2 and o1).
fn call_lines(title: &str, result: &[String], failed: bool) -> Vec<String> {
    result_lines(&call(title), result, failed)
}

/// [`call_lines`] with the call's words as they are read.
fn result_lines(call: &str, result: &[String], failed: bool) -> Vec<String> {
    let mut lines = vec![format!("{} {call}", label(failed))];
    let output: Vec<String> = match result {
        [only] if only == NO_OUTPUT => Vec::new(),
        // expanded_result holds the command's own lines, without any UI markers.
        _ => result.to_vec(),
    };
    match output.is_empty() && !failed {
        true => lines.push("Done".into()),
        false => lines.extend(output),
    }
    lines
}

/// A group as the screen-reader mode reads it once it ended: each run of reads, searches and
/// listings as its count with `(ctrl+o to expand)` and any failures, and a shell command between
/// them as its own call (chunk-xghz0rbr.js, `SCe` without `gm`; screen-reader-questions-and-
/// groups-120x40.json, r1 to r4 and b3). The detailed transcript reads each call with its
/// result, without the space between its name and what it acts on
/// (screen-reader-details-120x40.json, group and missing).
fn group_lines(members: &[Folded], detailed: bool, verbose: bool) -> Vec<String> {
    let mut lines = Vec::new();
    let mut run: Vec<Folded> = Vec::new();
    let flush = |run: &mut Vec<Folded>, lines: &mut Vec<String>| {
        if !run.is_empty() {
            let summary = grouped::summary(run);
            let expand = if detailed { "" } else { EXPAND };
            lines.push(format!("{}{expand}", summary.trim()));
            run.clear();
        }
    };
    for member in &grouped::runs(members) {
        match &member.detail {
            Some((row, _)) if member.kind == Kind::Loaded => {
                flush(&mut run, &mut lines);
                lines.push(row.clone());
            }
            Some((text, _)) if detailed && member.is_thought() => {
                flush(&mut run, &mut lines);
                lines.push(format!("thinking: {text}"));
            }
            Some((_, rows)) if member.kind == Kind::NotRun => {
                flush(&mut run, &mut lines);
                lines.extend(rows.iter().filter_map(|row| flat(row)));
            }
            Some((title, result)) if detailed => {
                flush(&mut run, &mut lines);
                let title = flat(title).unwrap_or_default();
                lines.extend(result_lines(&title, result, member.failed));
            }
            Some((title, result)) if member.kind == Kind::Command => {
                flush(&mut run, &mut lines);
                let title = match verbose {
                    true => title.into(),
                    false => view::shortened(title),
                };
                lines.extend(call_lines(&title, result, member.failed));
            }
            _ if member.kind == Kind::Unshown => {}
            _ => run.push(member.clone()),
        }
    }
    flush(&mut run, &mut lines);
    lines
}

/// A tool call's title row, `● Bash(mkdir made)`, as `Bash (mkdir made)`.
fn call(title: &str) -> String {
    let title = flat(title).unwrap_or_default();
    match title.split_once('(') {
        Some((name, rest)) if !name.contains(' ') => format!("{name} ({rest}"),
        _ => title,
    }
}

/// The row of a call that is named and joins no group as it is read: a space before what it acts
/// on, as before any call's, although its name has one too (own-tool-rows-120x40.json, the reader
/// variants).
pub(super) fn own_title(title: &str) -> String {
    title.replacen('(', " (", 1)
}

/// A row of the running Turn: a reply's first row after the command's name, any other row
/// without its glyph.
fn live(row: &str) -> Option<String> {
    let trimmed = row.trim_start();
    match trimmed.strip_prefix("● ") {
        Some(text) if row.starts_with('●') => Some(format!("{COMMAND}: {}", text.trim_end())),
        _ => flat(row),
    }
}

/// The spinner's verb and its ellipsis, without the glyph, the time or the counts.
fn spinner_line(spinner: &str) -> Option<String> {
    let text = flat(spinner)?;
    Some(match text.find('…') {
        Some(at) => text[..at + '…'.len_utf8()].to_owned(),
        None => text,
    })
}

/// The footer without its glyph and its key hints, its items set apart by a spaced dot.
fn footer(text: &str) -> Option<String> {
    let text = flat(text)?;
    let items: Vec<&str> = text
        .split(" · ")
        .filter(|item| !matches!(*item, "? for shortcuts" | "← for agents"))
        .collect();
    Some(items.join("  ·  "))
}

/// A row under the footer, or none for any other row: the main conversation, an agent with its
/// words and state, or a run with the share of its agents that completed in the place of its bar
/// (fixtures/terminal/screen-reader-background-entries-120x40.json, teammate, workflow-ok and
/// waiting; chunk-7efwbsvy.js `gQ` and `WZ`). The pointer of a selected row stays.
fn under_footer(row: &str) -> Option<String> {
    let glyphs = glyphs();
    let row = row.trim();
    let (pointer, row) = match row.strip_prefix(glyphs.pointer) {
        Some(rest) => (format!("{} ", glyphs.pointer), rest.trim_start()),
        None => (String::new(), row),
    };
    let marks = ["●", glyphs.circle];
    let mark = marks.into_iter().find(|mark| row.starts_with(mark))?;
    let words = row[mark.len()..].trim_start();
    if words == "main" {
        return Some(format!("{pointer}{mark} main"));
    }
    let parts = words.split("  ").map(str::trim);
    let parts: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
    let words = match parts[..] {
        [name, bar, ref status @ ..] if bar.chars().all(|c| "▰▱".contains(c)) => {
            let status = status.join("  ");
            let counts = status.split(" · ").next().and_then(|of| of.split_once('/'));
            let counts =
                counts.and_then(|(done, all)| Some((done.parse().ok()?, all.parse().ok()?)));
            // A narrow screen leaves the count out, and the bar tells the share.
            let drawn = || (bar.matches('▰').count(), bar.chars().count());
            let (done, all): (usize, usize) = counts.unwrap_or_else(drawn);
            let share = (done * 100).checked_div(all).unwrap_or(0);
            format!("{name} {share}%  {status}")
        }
        _ => parts.join(" "),
    };
    Some(format!("{pointer}{mark}  {words}").trim_end().to_owned())
}

/// The notice above the draft; the effort notice reads `effort: <level> · /effort`.
fn notice(text: &str) -> Option<String> {
    let text = flat(text)?;
    Some(match text.ends_with("· /effort") {
        true => format!("effort: {text}"),
        false => text,
    })
}

/// The lines of an open panel without its rules and markers, and the index of the answer line
/// of a numbered prompt among them. A prompt's title becomes `Permission Required: <title>`;
/// under a permission prompt the lines before its question are quoted with `> `; each choice is
/// one line; the answer line with the typed digits follows them, and the hint's first item ends
/// the prompt.
/// The dialog of a plan holds the lines of the whole `plan` between its title and its question.
fn panel_lines(
    panel: &[String],
    extra: &Extra,
    plan: Option<Vec<String>>,
) -> (Vec<String>, Option<(usize, usize)>) {
    let rows: Vec<String> = panel.iter().filter_map(|row| flat(row)).collect();
    // The choices are numbered from the last "1.": what stands above them may be numbered too,
    // as the phases of a Workflow review are.
    // A scrolled list may start past it.
    let first = (rows.iter().rposition(|row| row.starts_with("1. ")))
        .or_else(|| rows.iter().position(|row| is_choice(row)));
    let Some(first) = first else {
        return (rows, None);
    };
    // A choice wrapped in the panel continues on the rows below its number.
    let mut choices: Vec<String> = Vec::new();
    // The row under a scrolled list that counts the hidden choices is a line of its own.
    let mut below = None;
    for (_, row) in panel_choice_rows(panel) {
        if is_choice(&row) {
            choices.push(row);
        } else if row.starts_with("↓ ") && row.ends_with(" more") {
            below = Some(row);
        } else if let Some(choice) = choices.last_mut() {
            choice.push(' ');
            choice.push_str(&row);
        }
    }
    let mut lines = Vec::new();
    let above = &rows[..first];
    let (question, before) = match above.split_last() {
        Some((question, before)) => (Some(question.clone()), before),
        None => (None, above),
    };
    let asked = plan.map(|plan| {
        // Why the plan could not be edited stands in the panel's top rule.
        let refused = panel.first().map(|row| row.trim_matches(['▔', ' ']));
        lines.extend(refused.filter(|row| !row.is_empty()).map(str::to_owned));
        let title = format!("Here is {PRODUCT}'s plan:");
        let mut rows = vec!["Ready to code?".to_owned(), title];
        rows.extend(plan);
        rows
    });
    let before = asked.as_deref().unwrap_or(before);
    for (index, row) in before.iter().enumerate() {
        lines.push(match (index, extra.permission) {
            (0, _) => format!("{PERMISSION}{row}"),
            (_, true) => format!("> {row}"),
            _ => row.clone(),
        });
    }
    lines.extend(question);
    let answer = format!("Select with numbers [1-{}]. {SELECT} ", choices.len());
    lines.extend(choices);
    lines.extend(below);
    let caret = (
        lines.len(),
        wrap::cells(&answer) + wrap::cells(extra.digits),
    );
    lines.push(format!("{answer}{}", extra.digits).trim_end().to_owned());
    let after: Vec<String> = panel_after_choices(panel)
        .into_iter()
        .filter_map(|row| flat(&row))
        .filter_map(|row| row.split(" · ").next().map(str::to_owned))
        .collect();
    lines.extend(after);
    (lines, Some(caret))
}

/// Whether a flat row starts a numbered choice: `1. Yes`.
fn is_choice(row: &str) -> bool {
    row.split_once(". ")
        .is_some_and(|(number, _)| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()))
}

/// The panel's rows from its first choice to its last, flat, with their indices.
fn panel_choice_rows(panel: &[String]) -> Vec<(usize, String)> {
    let mut rows = Vec::new();
    let mut started = false;
    let first = panel
        .iter()
        .rposition(|row| flat(row).is_some_and(|text| text.starts_with("1. ")));
    for (index, row) in panel.iter().enumerate().skip(first.unwrap_or_default()) {
        let Some(text) = flat(row) else {
            if started {
                break;
            }
            continue;
        };
        if is_choice(&text) {
            started = true;
        }
        if started {
            rows.push((index, text));
        }
    }
    rows
}

/// The panel's rows after its choices.
fn panel_after_choices(panel: &[String]) -> Vec<String> {
    let last = panel_choice_rows(panel).last().map(|(index, _)| *index);
    match last {
        Some(last) => panel[last + 1..].to_vec(),
        None => Vec::new(),
    }
}

/// A decorated row as a flat line: without its leading glyphs and the spaces around it, or none
/// for a blank row or a rule.
fn flat(row: &str) -> Option<String> {
    const GLYPHS: &[char] = &[
        '●', '❯', '⎿', '✻', '✽', '✢', '✳', '✶', '*', '·', '⏸', '⏵', '▎', 'ℹ', '◐', '◑', '◒', '◓',
        '○', '◯', '›', '⚠', '✔', '✘', '│', '▶',
    ];
    let mut text = bare(row)?;
    loop {
        let mut chars = text.chars();
        match chars.next() {
            Some(c) if GLYPHS.contains(&c) => {
                let rest = chars.as_str();
                if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                    text = rest.trim_start_matches(char::is_whitespace);
                } else if c == '⏵' {
                    text = rest;
                } else {
                    break;
                }
            }
            _ => break,
        }
    }
    (!text.is_empty()).then(|| text.trim_end().to_owned())
}

/// A decorated row without the spaces around it, or none for a blank row or a rule.
pub(super) fn bare(row: &str) -> Option<&str> {
    const RULES: &[char] = &['─', '╌', '▔', '━', '═', '▁'];
    let text = row.trim();
    (!text.chars().all(|c| RULES.contains(&c))).then_some(text)
}

/// The words of a dialog's choice, without its pointer and its number.
pub(super) fn choice(row: &str) -> String {
    let text = flat(row).unwrap_or_default();
    match text.split_once(". ").filter(|_| is_choice(&text)) {
        Some((_, words)) => words.to_owned(),
        None => text,
    }
}

/// What a render does: write `text` now, and wait until `until` before the next render.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Render {
    pub(super) text: String,
    pub(super) until: Option<Instant>,
}

/// The writer of the flat lines: it rewrites only what changed since the lines it wrote last,
/// from the first changed line down, and keeps the announcements below them.
pub(super) struct Writer {
    settings: Settings,
    /// The lines written last, announcements included.
    previous: Vec<String>,
    /// Where the cursor was left: its line and column.
    park: (usize, usize),
    /// The startup quiet ends at this time or at the first key.
    quiet_until: Option<Instant>,
    prepark_until: Option<Instant>,
    preparked: bool,
    hold_until: Option<Instant>,
    /// Announcements not yet written, and whether one asks to be held.
    pending: Vec<String>,
    hold_asked: bool,
    /// The announcement lines kept below the frame.
    held: Vec<String>,
    size: (usize, usize),
}

impl Writer {
    /// A writer whose banner was written at `now`.
    pub(super) fn new(settings: Settings, now: Instant, size: (usize, usize)) -> Writer {
        Writer {
            settings,
            previous: Vec::new(),
            park: (0, 0),
            quiet_until: Some(now + settings.quiet),
            prepark_until: None,
            preparked: false,
            hold_until: None,
            pending: Vec::new(),
            hold_asked: false,
            held: Vec::new(),
            size,
        }
    }

    /// A key ends the startup quiet.
    pub(super) fn end_quiet(&mut self) {
        self.quiet_until = None;
    }

    /// A key ends the hold and takes the announcements kept below the frame away at once, before
    /// the key's own frame (fixtures/terminal/screen-reader-120x40.json: `x` typed after
    /// `[accept edits on]`, also under `RYUZI_AX_PREPARK_MS`).
    pub(super) fn end_announcements(&mut self, now: Instant) -> String {
        self.hold_until = None;
        if self.held.is_empty() {
            return String::new();
        }
        let kept = self.previous.len().saturating_sub(self.held.len());
        self.held.clear();
        let lines = self.previous[..kept].to_vec();
        self.render(lines, None, self.size, now).text
    }

    /// Queues `text` to be written below the frame; `hold` keeps it there for the hold time.
    pub(super) fn announce(&mut self, text: String, hold: bool) {
        self.pending.push(text);
        self.hold_asked |= hold;
    }

    /// Writes `lines` with the cursor at `caret`, or after the last line, on a screen of `size`
    /// at `now`.
    pub(super) fn render(
        &mut self,
        mut lines: Vec<String>,
        caret: Option<(usize, usize)>,
        size: (usize, usize),
        now: Instant,
    ) -> Render {
        if size != self.size {
            // The console host reflowed what was written; everything is written again from
            // where the cursor stands.
            self.size = size;
            self.previous.clear();
            self.park = (0, 0);
            self.preparked = false;
        }
        for timer in [
            &mut self.quiet_until,
            &mut self.prepark_until,
            &mut self.hold_until,
        ] {
            match *timer {
                Some(until) if now < until => {
                    return Render {
                        text: String::new(),
                        until: Some(until),
                    }
                }
                _ => *timer = None,
            }
        }
        let (width, rows) = size;
        // Nothing of a line's text moves the cursor or talks to the terminal ([`printable`]).
        for line in &mut lines {
            if let Cow::Owned(printed) = printable::text(line, printable::Rule::Reader) {
                *line = printed;
            }
        }
        let fresh: Vec<String> = std::mem::take(&mut self.pending)
            .iter()
            .flat_map(|text| wrap::hard(&printable::text(text, printable::Rule::Reader), width))
            .map(|line| line.trim_end().to_owned())
            .collect();
        if !fresh.is_empty() {
            self.held = fresh.clone();
        }
        let frame_lines = lines.len();
        let announced = (!fresh.is_empty()).then_some(frame_lines);
        lines.extend(self.held.iter().cloned());
        let hold = std::mem::take(&mut self.hold_asked);
        let added = lines.len() - frame_lines;
        let too_many = added > KEPT_ANNOUNCEMENT_LINES.min(rows / 4);
        if too_many {
            self.held.clear();
        }
        let previous = &self.previous;
        if fresh.is_empty()
            && added > 0
            && (too_many
                || !self.settings.rewrite
                    && (previous.len() != lines.len()
                        || lines[..frame_lines]
                            .iter()
                            .zip(previous)
                            .any(|(new, old)| new != old)))
        {
            self.held.clear();
            lines.truncate(frame_lines);
        }
        let last = lines.len().saturating_sub(1);
        let target = caret.unwrap_or((last, lines.get(last).map_or(0, |line| wrap::cells(line))));
        let mut first = lines
            .iter()
            .zip(previous)
            .take_while(|(new, old)| new == old)
            .count();
        if let Some(announced) = announced {
            first = first.min(announced);
        }
        let same = first == previous.len() && first == lines.len();
        if same && target == self.park {
            let text = match std::mem::take(&mut self.preparked) {
                true => column(target.1),
                false => String::new(),
            };
            return Render { text, until: None };
        }
        if !same && announced.is_none() && !self.preparked && previous.len() == lines.len() {
            if let Some(text) = self.edit_in_place(&lines, first, caret, target, rows) {
                self.previous = lines;
                self.park = target;
                return Render { text, until: None };
            }
        }
        if !same
            && first < lines.len()
            && announced.is_none()
            && !self.preparked
            && !self.settings.prepark.is_zero()
        {
            self.preparked = true;
            let until = now + self.settings.prepark;
            self.prepark_until = Some(until);
            return Render {
                text: "\x1b[G".into(),
                until: Some(until),
            };
        }
        let previous_last = previous.len().saturating_sub(1);
        let mut text = vertical(self.park.0, previous_last);
        let erased = (previous.len() - first.min(previous.len())).min(rows);
        // The line the cursor stands on once the lines are written.
        let end = if same {
            previous_last
        } else if first == previous.len() {
            if first > 0 {
                text.push_str("\r\n");
            }
            text.push_str(&lines[first..].join("\r\n"));
            lines.len().saturating_sub(1)
        } else if first == lines.len() {
            text.push_str(&erase(erased));
            if first > 0 {
                text.push_str("\x1b[1A");
            }
            first.saturating_sub(1)
        } else {
            text.push_str(&erase(erased));
            text.push_str(&lines[first..].join("\r\n"));
            lines.len().saturating_sub(1)
        };
        text.push_str(&column(target.1));
        text.push_str(&vertical(end, target.0));
        let mut until = None;
        if announced.is_some() && hold && !self.settings.hold.is_zero() {
            let at = now + self.settings.hold;
            self.hold_until = Some(at);
            until = Some(at);
        }
        self.previous = lines;
        self.park = target;
        self.preparked = false;
        Render { text, until }
    }

    /// Text typed at the end of a line, or taken from its end, written in place: only the
    /// characters that changed, when every other line is the same.
    fn edit_in_place(
        &self,
        lines: &[String],
        first: usize,
        caret: Option<(usize, usize)>,
        target: (usize, usize),
        rows: usize,
    ) -> Option<String> {
        let previous = &self.previous;
        let visible = previous.len().saturating_sub(rows);
        if first < visible || self.park.0 < visible || lines[first + 1..] != previous[first + 1..] {
            return None;
        }
        let (old, new) = (&previous[first], &lines[first]);
        if new.contains('\t') || old.contains('\t') {
            return None;
        }
        let back = || match first == target.0 {
            true => column(target.1),
            false => column(target.1) + &vertical(first, target.0),
        };
        if let Some(added) = new
            .strip_prefix(old.as_str())
            .filter(|added| !added.is_empty())
        {
            let mut text = vertical(self.park.0, first);
            text.push_str(&column(wrap::cells(old)));
            text.push_str(added);
            text.push_str(&back());
            return Some(text);
        }
        let removed = old
            .strip_prefix(new.as_str())
            .filter(|removed| !removed.is_empty())?;
        let spaced = removed.contains(char::is_whitespace);
        let parked_at_end = self.park == (first, wrap::cells(old));
        if caret.is_none() || !parked_at_end || spaced && !removed.chars().all(char::is_whitespace)
        {
            return None;
        }
        Some(format!("{}\x1b[K{}", column(wrap::cells(new)), back()))
    }
}

/// Moves the cursor to the 0-based `column` of its line.
fn column(column: usize) -> String {
    format!("\x1b[{}G", column + 1)
}

/// Moves the cursor from line `from` to line `to`.
fn vertical(from: usize, to: usize) -> String {
    match to.cmp(&from) {
        std::cmp::Ordering::Less => format!("\x1b[{}A", from - to),
        std::cmp::Ordering::Greater => format!("\x1b[{}B", to - from),
        std::cmp::Ordering::Equal => String::new(),
    }
}

/// Erases `count` lines from the cursor's up, and leaves the cursor at the start of the highest.
fn erase(count: usize) -> String {
    if count == 0 {
        return String::new();
    }
    let mut text = "\x1b[2K".to_owned();
    for _ in 1..count {
        text.push_str("\x1b[1A\x1b[2K");
    }
    text.push_str("\x1b[G");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Workflow review numbers its phases above its choices: the answer line counts the
    /// choices alone.
    #[test]
    fn a_numbered_list_above_a_prompts_choices_is_no_choice() {
        let panel = [
            " Run a dynamic workflow?",
            "",
            "  Phases:",
            "    1. Ask",
            "    2. Answer",
            "",
            "  Dynamic workflows can use a lot of tokens quickly.",
            "",
            "  ❯ 1. Yes, run it",
            "    2. No",
            "",
            "  Esc to cancel · Tab to amend",
        ]
        .map(str::to_owned);
        let extra = Extra {
            permission: true,
            ..Extra::default()
        };
        let (lines, _) = panel_lines(&panel, &extra, None);
        let answer = lines
            .iter()
            .position(|line| line.starts_with("Select with numbers"))
            .unwrap();
        assert!(
            lines[answer].starts_with("Select with numbers [1-2]."),
            "{lines:?}"
        );
        assert_eq!(lines[answer - 2..answer], ["1. Yes, run it", "2. No"]);
        assert!(lines.contains(&"> 1. Ask".to_owned()), "{lines:?}");
    }

    /// A list scrolled past its first choice still has its answer line: the model picker shows
    /// only the entries around the focused one.
    #[test]
    fn a_scrolled_list_keeps_its_answer_line() {
        let panel = ["  Select a model", "    7. One", "  ❯ 8. Two", ""].map(str::to_owned);
        let (lines, caret) = panel_lines(&panel, &Extra::default(), None);
        assert!(caret.is_some(), "{lines:?}");
        assert_eq!(lines[1..3], ["7. One", "8. Two"]);
        assert!(lines[3].starts_with("Select with numbers"), "{lines:?}");
    }

    /// The row under a list's last choice that counts the hidden ones is read on its own.
    #[test]
    fn the_row_that_counts_hidden_choices_is_no_part_of_a_choice() {
        let panel = [
            "  Select model",
            "    ↑ 1 more",
            "  ❯ 2. Two",
            "    3. Three",
            "    ↓ 9 more",
            "",
        ]
        .map(str::to_owned);
        let (lines, _) = panel_lines(&panel, &Extra::default(), None);
        assert_eq!(lines[1..5], ["↑ 1 more", "2. Two", "3. Three", "↓ 9 more"]);
        assert!(
            lines[5].starts_with("Select with numbers [1-2]"),
            "{lines:?}"
        );
    }

    #[test]
    fn yes_or_no_reads_the_shared_table() {
        for &(value, expected) in crate::adapters::input::variable::CASES {
            assert_eq!(yes_or_no(value.map(str::to_owned)), expected, "{value:?}");
        }
    }

    fn settings(var: &[(&str, &str)], flag: bool) -> Option<Settings> {
        Settings::read(flag, |name| {
            var.iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn the_flag_wins_and_the_variable_turns_the_mode_on_or_off() {
        assert_eq!(settings(&[], true).unwrap().source, "flag");
        assert_eq!(
            settings(&[("RYUZI_AX_SCREEN_READER", "0")], true)
                .unwrap()
                .source,
            "flag"
        );
        assert_eq!(
            settings(&[("RYUZI_AX_SCREEN_READER", "1")], false)
                .unwrap()
                .source,
            "env"
        );
        assert_eq!(settings(&[("RYUZI_AX_SCREEN_READER", "0")], false), None);
        assert_eq!(
            settings(&[("RYUZI_AX_SCREEN_READER", "maybe")], false),
            None
        );
        assert_eq!(settings(&[], false), None);
        assert_eq!(
            settings(&[], true).unwrap().banner(),
            "[Screen Reader Mode: on via flag]"
        );
    }

    #[test]
    fn the_timing_variables_have_defaults_and_bounds() {
        let on = settings(&[], true).unwrap();
        assert_eq!(
            (on.quiet, on.prepark, on.hold, on.rewrite),
            (
                Duration::from_millis(3_000),
                Duration::ZERO,
                Duration::from_millis(1_000),
                false
            )
        );
        let set = settings(
            &[
                ("RYUZI_AX_STARTUP_QUIET_MS", "8000"),
                ("RYUZI_AX_PREPARK_MS", "9000"),
                ("RYUZI_AX_ANNOUNCEMENT_HOLD_MS", "4000"),
                ("RYUZI_AX_REWRITE_HELD_ANNOUNCEMENT", "1"),
            ],
            true,
        )
        .unwrap();
        assert_eq!(
            (set.quiet, set.prepark, set.hold, set.rewrite),
            (
                Duration::from_millis(8_000),
                Duration::from_millis(5_000),
                Duration::from_millis(4_000),
                true
            )
        );
        let bad = settings(&[("RYUZI_AX_STARTUP_QUIET_MS", "-5")], true).unwrap();
        assert_eq!(bad.quiet, Duration::from_millis(3_000));
    }

    #[test]
    fn the_cursor_variables_choose_the_terminal_cursor() {
        let read = |var: &[(&str, &str)]| {
            Caret::read(|name| {
                var.iter()
                    .find(|(n, _)| *n == name)
                    .map(|(_, v)| (*v).to_owned())
            })
        };
        assert_eq!(read(&[]), Caret::Drawn);
        assert_eq!(
            read(&[("RYUZI_ACCESSIBILITY", "1")]),
            Caret::Terminal { on_choices: true }
        );
        assert_eq!(
            read(&[("RYUZI_NATIVE_CURSOR", "1")]),
            Caret::Terminal { on_choices: false }
        );
    }

    fn writer(settings: Settings, now: Instant) -> Writer {
        let mut writer = Writer::new(settings, now, (120, 40));
        writer.end_quiet();
        writer
    }

    fn on() -> Settings {
        settings(&[], true).unwrap()
    }

    fn owned(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn the_first_frame_waits_for_the_quiet_or_a_key() {
        let now = Instant::now();
        let mut writer = Writer::new(on(), now, (120, 40));
        let held = writer.render(owned(&["a", "$"]), None, (120, 40), now);
        assert_eq!(held.text, "");
        assert_eq!(held.until, Some(now + Duration::from_millis(3_000)));
        let later = now + Duration::from_millis(3_000);
        assert_eq!(
            writer
                .render(owned(&["a", "$"]), None, (120, 40), later)
                .text,
            "a\r\n$\x1b[2G"
        );
        let mut keyed = Writer::new(on(), now, (120, 40));
        keyed.end_quiet();
        assert_eq!(
            keyed.render(owned(&["a", "$"]), None, (120, 40), now).text,
            "a\r\n$\x1b[2G"
        );
    }

    #[test]
    fn typed_text_is_written_in_place_and_a_change_from_its_line_down() {
        let now = Instant::now();
        let mut writer = writer(on(), now);
        writer.render(owned(&["a", "mode", "$"]), None, (120, 40), now);
        let typed = writer.render(
            owned(&["a", "mode", "$\u{a0} hi"]),
            Some((2, 5)),
            (120, 40),
            now,
        );
        assert_eq!(typed.text, "\x1b[2G\u{a0} hi\x1b[6G");
        let changed = writer.render(owned(&["a", "busy", "$"]), None, (120, 40), now);
        assert_eq!(changed.text, "\x1b[2K\x1b[1A\x1b[2K\x1b[Gbusy\r\n$\x1b[2G");
    }

    #[test]
    fn a_rewriting_frame_parks_the_cursor_first() {
        let now = Instant::now();
        let set = Settings {
            prepark: Duration::from_millis(2_000),
            ..on()
        };
        let mut writer = writer(set, now);
        let first = writer.render(owned(&["a", "$"]), None, (120, 40), now);
        assert_eq!(first.text, "\x1b[G");
        let drawn_at = now + Duration::from_millis(2_000);
        let drawn = writer.render(owned(&["a", "$"]), None, (120, 40), drawn_at);
        assert_eq!(drawn.text, "a\r\n$\x1b[2G");
        let parked = writer.render(owned(&["b", "$"]), None, (120, 40), drawn_at);
        assert_eq!(parked.text, "\x1b[G");
        assert_eq!(parked.until, Some(drawn_at + Duration::from_millis(2_000)));
        let held = writer.render(owned(&["b", "$"]), None, (120, 40), drawn_at);
        assert_eq!(held.text, "");
        let later = drawn_at + Duration::from_millis(2_000);
        let drawn = writer.render(owned(&["b", "$"]), None, (120, 40), later);
        assert_eq!(drawn.text, "\x1b[2K\x1b[1A\x1b[2K\x1b[Gb\r\n$\x1b[2G");
        // Typed text is written in place at once.
        let typed = writer.render(owned(&["b", "$\u{a0} x"]), Some((1, 4)), (120, 40), later);
        assert_eq!(typed.text, "\x1b[2G\u{a0} x\x1b[5G");
    }

    #[test]
    fn an_announcement_is_held_then_dropped_or_kept() {
        for rewrite in [false, true] {
            let now = Instant::now();
            let set = Settings {
                hold: Duration::from_millis(4_000),
                rewrite,
                ..on()
            };
            let mut writer = writer(set, now);
            writer.render(owned(&["a", "$"]), None, (120, 40), now);
            writer.announce("[manual mode on]".into(), true);
            let shown = writer.render(owned(&["a", "$"]), None, (120, 40), now);
            assert_eq!(shown.text, "\r\n[manual mode on]\x1b[17G");
            assert_eq!(shown.until, Some(now + Duration::from_millis(4_000)));
            let early = writer.render(owned(&["a", "reply", "$"]), None, (120, 40), now);
            assert_eq!(early.text, "");
            let later = now + Duration::from_millis(4_000);
            let after = writer.render(owned(&["a", "reply", "$"]), None, (120, 40), later);
            assert_eq!(
                after.text.contains("[manual mode on]"),
                rewrite,
                "{rewrite}"
            );
        }
    }

    #[test]
    fn a_key_takes_the_announcement_away_first() {
        let now = Instant::now();
        let set = Settings {
            prepark: Duration::from_millis(2_000),
            ..on()
        };
        let mut writer = writer(set, now);
        writer.render(owned(&["a", "$"]), None, (120, 40), now);
        let later = now + Duration::from_millis(2_000);
        writer.render(owned(&["a", "$"]), None, (120, 40), later);
        writer.announce("[accept edits on]".into(), false);
        writer.render(owned(&["a", "$"]), None, (120, 40), later);
        assert_eq!(
            writer.end_announcements(later),
            "\x1b[2K\x1b[G\x1b[1A\x1b[2G"
        );
        let typed = writer.render(owned(&["a", "$\u{a0} x"]), Some((1, 4)), (120, 40), later);
        assert_eq!(typed.text, "\x1b[2G\u{a0} x\x1b[5G");
    }

    #[test]
    fn bash_output_is_content_even_when_it_looks_like_a_marker() {
        assert_eq!(
            call_lines("● Bash(printf '*')", &["*".into()], false),
            ["tool: Bash (printf '*')", "*"]
        );
    }

    fn member(kind: Kind, path: Option<&str>, failed: bool) -> Folded {
        Folded {
            id: String::new(),
            kind,
            path: path.map(str::to_owned),
            failed,
            detail: None,
        }
    }

    /// fixtures/terminal/screen-reader-questions-and-groups-120x40.json: a group that ended is
    /// read as its counts with `(ctrl+o to expand)` and any failures, a shell command between its
    /// reads as its own call (r3, b3); a call on its own as `tool:` with its output or `Done`, a
    /// failed one as `tool error:` with its error (b1, b2, o1).
    #[test]
    fn calls_and_groups_are_read_as_recorded() {
        let read = |path, failed| member(Kind::Read, path, failed);
        let group = |members: &[Folded]| group_lines(members, false, false);
        assert_eq!(
            group(&[
                read(Some("sample.txt"), false),
                read(Some("missing.txt"), true)
            ]),
            ["Read 2 files · 1 failed (ctrl+o to expand)"]
        );
        let shell = Folded {
            detail: Some(("● Bash(mkdir third)".into(), vec![NO_OUTPUT.into()])),
            ..member(Kind::Command, None, false)
        };
        assert_eq!(
            group(&[
                read(None, false),
                shell,
                read(Some("sample.txt"), false),
                member(Kind::Search, None, false),
            ]),
            [
                "Read 1 file (ctrl+o to expand)",
                "tool: Bash (mkdir third)",
                "Done",
                "Searched for 1 pattern, read 1 file (ctrl+o to expand)",
            ]
        );
        let entry = |summary: &str, title: &str, result: &[&str]| Entry::Tool {
            summary: summary.into(),
            title: title.into(),
            result: result.iter().map(|row| (*row).to_owned()).collect(),
        };
        let code = markdown::Code {
            theme: Some("dark"),
            level: Level::None,
        };
        assert_eq!(
            entry_lines(
                &entry("  Ran 1 shell command", "● Bash(mkdir made)", &[NO_OUTPUT]),
                120,
                code,
                false,
                false
            ),
            ["tool: Bash (mkdir made)", "Done"]
        );
        assert_eq!(
            entry_lines(
                &entry("  Ran 1 shell command", "● Bash(printf hello)", &["hello"]),
                120,
                code,
                false,
                false
            ),
            ["tool: Bash (printf hello)", "hello"]
        );
        assert_eq!(
            entry_lines(
                &entry(
                    "  Ran 1 shell command · 1 failed",
                    "● Bash(mkdir made)",
                    &[
                        "Error: Exit code 1",
                        "mkdir: cannot create directory 'made': File exists"
                    ]
                ),
                120,
                code,
                false,
                false
            ),
            [
                "tool error: Bash (mkdir made)",
                "Error: Exit code 1",
                "mkdir: cannot create directory 'made': File exists",
            ]
        );
    }

    #[test]
    fn a_resize_writes_every_line_again_from_the_cursor() {
        let now = Instant::now();
        let mut writer = writer(on(), now);
        writer.render(owned(&["a", "$"]), None, (120, 40), now);
        assert_eq!(
            writer.render(owned(&["a", "$"]), None, (80, 24), now).text,
            "a\r\n$\x1b[2G"
        );
    }

    /// fixtures/terminal/mermaid-fences-120x40.json, `seed-reader-120` and `default-reader-120`:
    /// a reply keeps its blank rows, a fence no grammar answers to shows its language name on a
    /// row of its own and the JavaScript fence only its code, without delimiters or margins.
    #[test]
    fn a_reply_is_read_as_its_markdown_rows() {
        let code = markdown::Code {
            theme: Some("dark"),
            level: Level::None,
        };
        let read = |text: &str| entry_lines(&Entry::reply(text.into()), 120, code, false, false);
        assert_eq!(
            read("Before flow\n\n```mermaid\nflowchart LR\nA --> B\n```\n\nAfter flow"),
            [
                format!("{COMMAND}: Before flow"),
                String::new(),
                "mermaid".into(),
                "flowchart LR".into(),
                "A --> B".into(),
                String::new(),
                "After flow".into(),
            ]
        );
        assert_eq!(
            read("Before ordinary\n\n```js\nconst answer = 42;\n```\n\nAfter ordinary"),
            [
                format!("{COMMAND}: Before ordinary"),
                String::new(),
                "const answer = 42;".into(),
                String::new(),
                "After ordinary".into(),
            ]
        );
        let rows = read(&format!("Wide\n\n```mermaid\nA[{}]\n```", "W".repeat(121)));
        assert_eq!(rows[3], format!("A[{}", "W".repeat(118)));
        assert_eq!(rows[4], "WWW]");
    }

    fn entry(entry: &Entry, detailed: bool) -> Vec<String> {
        let code = markdown::Code {
            theme: Some("dark"),
            level: Level::None,
        };
        entry_lines(entry, 120, code, detailed, false)
    }

    /// fixtures/context/compact-classic-120x40.json, classic-short-path and reader-short-path: a
    /// journal's path of 111 cells takes the row under the words before it, in both renderers.
    #[test]
    fn a_journals_path_that_fits_a_row_is_not_broken() {
        let path = format!("~{}", "x".repeat(110));
        let compacted = Entry::Compacted {
            path: Some(path.clone()),
            command: None,
        };
        let trimmed = |rows: Vec<String>| -> Vec<String> {
            rows.iter().map(|row| row.trim_end().to_owned()).collect()
        };
        assert_eq!(
            trimmed(entry(&compacted, false)),
            [
                "Conversation compacted (ctrl+o for the summary)",
                "Earlier messages are saved in",
                &path,
            ]
        );
        assert_eq!(
            trimmed(compacted.transcript_rows(120, false, true)),
            [
                "∷ Conversation compacted (ctrl+o for the summary)",
                "  Earlier messages are saved in",
                &format!("  {path}"),
                "",
            ]
        );
    }

    fn change(path: &str, rows: &[&str], full: Option<Vec<String>>) -> Entry {
        Entry::FileChange {
            rows: owned(rows),
            path: path.to_owned(),
            full,
            added: 0,
            removed: 0,
            edited: Default::default(),
        }
    }

    /// fixtures/terminal/screen-reader-details-120x40.json, short, sixty, edit, hunks and huge:
    /// a file change is a tool call, its lines numbered in a column of their own and a space after
    /// each sign; the detailed transcript names the whole path and reads every line.
    #[test]
    fn a_file_change_is_read_as_a_tool_with_its_numbered_rows() {
        let write = change(
            r"C:\ws\note.txt",
            &[
                "● Write(note.txt)",
                "  ⎿ \u{a0}Wrote 2 lines to note.txt",
                "      1 line 00",
                "      2 line 01",
            ],
            None,
        );
        assert_eq!(
            entry(&write, false),
            [
                "tool: Write (note.txt)",
                "Wrote 2 lines to note.txt",
                " 1 line 00",
                " 2 line 01",
            ]
        );
        assert_eq!(
            entry(&write, true),
            [
                r"tool: Write (C:\ws\note.txt)",
                r"Wrote 2 lines to C:\ws\note.txt",
                " 1 line 00",
                " 2 line 01",
            ]
        );
        let all: Vec<String> = (0..12)
            .map(|n| format!("     {:>3} line {n:02}", n + 1))
            .collect();
        let mut rows = vec![
            "● Write(long.txt)".to_owned(),
            "  ⎿ \u{a0}Wrote 12 lines to long.txt".to_owned(),
        ];
        rows.extend(all[..10].iter().cloned());
        rows.push("     … +2 lines".to_owned());
        let long = Entry::FileChange {
            rows,
            path: "long.txt".to_owned(),
            full: Some(all),
            added: 12,
            removed: 0,
            edited: Default::default(),
        };
        let short = entry(&long, false);
        assert_eq!(short.len(), 13, "{short:?}");
        assert_eq!(short[11], " 10 line 09");
        assert_eq!(short[12], "… +2 lines (ctrl+o to expand)");
        let full = entry(&long, true);
        assert_eq!(full.len(), 14, "{full:?}");
        assert_eq!(full[13], " 12 line 11");

        let edit = change(
            r"C:\ws\note.txt",
            &[
                "● Update(note.txt)",
                "  ⎿ \u{a0}Added 2 lines, removed 2 lines",
                "      2  row 01",
                "      3 -mark",
                "      3 +done",
                "     ...",
                "       9  row 08",
                "      12 -  mark",
            ],
            None,
        );
        assert_eq!(
            entry(&edit, false),
            [
                "tool: Update (note.txt)",
                "Added 2 lines, removed 2 lines",
                " 2   row 01",
                " 3 - mark",
                " 3 + done",
                "...",
                "  9   row 08",
                " 12 -   mark",
            ]
        );
        let huge = change(
            r"C:\ws\note.txt",
            &[
                "● Update(note.txt)",
                "  ⎿ \u{a0}Added 2 lines, removed 1 line",
                "     … +3 lines (~44 KB)",
            ],
            Some(owned(&[
                "      1 -old",
                "      1 +fresh 0000",
                "      2 +fresh 0001",
            ])),
        );
        assert_eq!(
            entry(&huge, false)[2..],
            ["… +3 lines (~44 KB) (ctrl+o to expand)"]
        );
        assert_eq!(
            entry(&huge, true)[2..],
            [" 1 - old", " 1 + fresh 0000", " 2 + fresh 0001"]
        );
    }

    /// The error of a tool this build lacks joins the rows of the change before it
    /// (`multi_edit_after_a_write_joins_its_rows`): it is read without its glyph, and the
    /// detailed transcript, which reads the change's kept lines, does not lose it.
    #[test]
    fn a_missing_tools_error_after_a_change_is_read_without_its_glyph() {
        let refused = "  ⎿ \u{a0}Error: No such tool available: MultiEdit";
        let said = "Error: No such tool available: MultiEdit";
        let write = change(
            "new.txt",
            &[
                "● Write(new.txt)",
                "  ⎿ \u{a0}Wrote 1 line to new.txt",
                "      1 new line",
                refused,
            ],
            None,
        );
        assert_eq!(entry(&write, false)[2..], [" 1 new line", said]);
        assert_eq!(entry(&write, true)[2..], [" 1 new line", said]);
        let huge = change(
            "new.txt",
            &[
                "● Update(new.txt)",
                "  ⎿ \u{a0}Added 1 line",
                "     … +1 line (~9 KB)",
                refused,
            ],
            Some(owned(&["      1 +new line"])),
        );
        assert_eq!(
            entry(&huge, false)[2..],
            ["… +1 line (~9 KB) (ctrl+o to expand)", said]
        );
        assert_eq!(entry(&huge, true)[2..], [" 1 + new line", said]);
    }

    /// fixtures/terminal/screen-reader-details-120x40.json, error: a failed change is read after
    /// `tool error:`, its whole error only in the detailed transcript (chunk-cmp2kfjv.js, `Ipe`).
    #[test]
    fn a_failed_change_is_read_as_a_tool_error() {
        let failed = Entry::FileError {
            rows: owned(&["● Update(note.txt)", "  ⎿ \u{a0}Couldn't edit file"]),
            path: r"C:\ws\note.txt".to_owned(),
            error: "Error: String to replace not found in file.\nString: absent 00\nabsent 01"
                .to_owned(),
            lines: None,
        };
        assert_eq!(
            entry(&failed, false),
            ["tool error: Update (note.txt)", "Couldn't edit file"]
        );
        assert_eq!(
            entry(&failed, true),
            [
                r"tool error: Update (C:\ws\note.txt)",
                "Error: String to replace not found in file.",
                "String: absent 00",
                "absent 01",
            ]
        );
        // A change that no longer applies is a failed call too; a question's answers are not.
        let stale = Entry::Answered {
            row: "● Update(note.txt)".to_owned(),
            result: owned(&["Error: File has been modified since read."]),
        };
        assert_eq!(
            entry(&stale, false),
            [
                "tool error: Update (note.txt)",
                "Error: File has been modified since read."
            ]
        );
        let answered = Entry::Answered {
            row: "● User answered Ryuzi's questions:".to_owned(),
            result: owned(&["· Which color? → Red"]),
        };
        assert_eq!(
            entry(&answered, false),
            ["User answered Ryuzi's questions:", "· Which color? → Red"]
        );
    }

    fn read(transcript: &[Entry], detailed: bool) -> Vec<String> {
        let frame = Frame {
            transcript,
            detailed,
            ..Frame::default()
        };
        let (lines, _) = lines(&frame, &Extra::default(), 120);
        lines[1..].to_vec()
    }

    const DETAILED: &str =
        "Showing detailed transcript · ctrl+o to toggle · ctrl+e to show all verbose";

    /// fixtures/terminal/screen-reader-details-120x40.json, shell: every `!` output but the last
    /// folds after its third row, and the detailed transcript, which has no draft, reads it whole.
    #[test]
    fn older_shell_output_folds_until_the_detailed_transcript() {
        let shell = |line: &str, result: Vec<String>| Entry::Shell {
            line: line.to_owned(),
            result,
        };
        let numbers: Vec<String> = (1..=20).map(|n| n.to_string()).collect();
        let first = shell("seq 1 20", numbers.clone());
        let alone = read(std::slice::from_ref(&first), false);
        assert_eq!(alone[0], "!  seq 1 20");
        assert_eq!(alone[1..21], numbers[..]);
        let transcript = [first, shell("echo tail", owned(&["tail"]))];
        assert_eq!(
            read(&transcript, false),
            [
                "!  seq 1 20",
                "1",
                "2",
                "3",
                "… +17 lines (ctrl+o to expand)",
                "!  echo tail",
                "tail",
                "$",
            ]
        );
        let detailed = read(&transcript, true);
        assert_eq!(detailed[1..21], numbers[..]);
        assert_eq!(detailed[21..], ["!  echo tail", "tail", DETAILED]);
    }

    /// A /loop tick that changed nothing is folded under the next tick's row: Ctrl+O reads it as
    /// it was, and only then (fixtures/background/loop-120x40.json, tty-noop).
    #[test]
    fn a_folded_tick_is_read_only_with_the_detailed_transcript() {
        let tick = [
            Entry::Row("∷ Ryuzi resuming /loop wakeup (Dec 22 5:25am)".to_owned()),
            Entry::reply("TICK-QUIET".to_owned()),
        ];
        let folded = tick.clone().map(|entry| Entry::Folded(Box::new(entry)));
        assert_eq!(read(&folded, false), read(&[], false));
        let detailed = read(&folded, true);
        assert_eq!(detailed, read(&tick, true));
        assert!(
            detailed.iter().any(|line| line.contains("TICK-QUIET")),
            "{detailed:?}"
        );
    }

    /// fixtures/terminal/screen-reader-details-120x40.json, compact, invalid-search, missing and
    /// invalid-read: what the collapsed rows leave out is read with Ctrl+O and only then.
    #[test]
    fn the_detailed_flag_reads_what_the_rows_left_out() {
        let call = |kind, failed, title: &str, result: &[&str]| Folded {
            detail: Some((title.to_owned(), owned(result))),
            ..member(kind, None, failed)
        };
        let transcript = [
            Entry::Summary("Summary:\nFIRST\n\nSECOND".to_owned()),
            Entry::ToolError(owned(&[
                "Error: InputValidationError: ToolSearch failed due to the following issue:",
                "The required parameter `query` is missing",
            ])),
            Entry::Group(vec![
                call(Kind::Read, false, r"● Read(C:\ws\a.txt)", &["Read 3 lines"]),
                call(Kind::Read, true, "● Read", &["Error: InputValidationError"]),
                call(
                    Kind::Search,
                    false,
                    "● Search(pattern: \"needle\")",
                    &["Found 1 file", "a.txt"],
                ),
            ]),
            Entry::Reply {
                text: "CASE-DONE".to_owned(),
                label: Some("05:07 AM claude-opus-5-5".to_owned()),
            },
        ];
        let reply = format!("{COMMAND}: CASE-DONE");
        assert_eq!(
            read(&transcript, false),
            [
                "Invalid tool parameters",
                "Searched for 1 pattern, read 2 files · 1 failed (ctrl+o to expand)",
                &reply,
                "$",
            ]
        );
        assert_eq!(
            read(&transcript, true),
            [
                "Compact summary",
                "Summary:",
                "FIRST",
                "",
                "SECOND",
                "Error: InputValidationError: ToolSearch failed due to the following issue:",
                "The required parameter `query` is missing",
                r"tool: Read(C:\ws\a.txt)",
                "Read 3 lines",
                "tool error: Read",
                "Error: InputValidationError",
                "tool: Search(pattern: \"needle\")",
                "Found 1 file",
                "a.txt",
                "05:07 AM claude-opus-5-5",
                &reply,
                DETAILED,
            ]
        );
    }

    /// Rows `from` to `to` of a snapshot of the background entries' recording, a missing number
    /// being a blank row, with no time taken for its seconds.
    fn recorded(case: &str, label: &str, from: usize, to: usize) -> Vec<String> {
        const FIXTURE: &str = include_str!(
            "../../../../../../tests/fixtures/terminal/screen-reader-background-entries-120x40.json"
        );
        let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
        let named = |list: &serde_json::Value, key: &str, name: &str| {
            let mut list = list.as_array().unwrap().iter();
            list.find(|item| item[key] == name).unwrap().clone()
        };
        let launch = named(&fixture["launches"], "name", case);
        let snapshot = named(&launch["snapshots"], "label", label);
        (from..=to)
            .map(|row| snapshot["rows"][row.to_string()].as_str().unwrap_or(""))
            .map(|row| row.replace("{seconds}", "0"))
            .collect()
    }

    /// The body of a recorded message: Markdown, a list and a line wider than the screen.
    fn recorded_body(mark: &str) -> String {
        let words: Vec<String> = (1..=30).map(|n| format!("{mark}{n:02}")).collect();
        format!(
            "{}-FIRST line of the {}.\n\nIt has **bold** words and `code`.\n\n- item one\n\
             - item two\n{}",
            mark.to_uppercase(),
            if mark == "mate" { "report" } else { "message" },
            words.join(" ")
        )
    }

    fn message(name: &str, summary: Option<&str>, body: &str) -> Entry {
        Entry::PeerMessage {
            name: name.to_owned(),
            summary: summary.map(str::to_owned),
            body: body.to_owned(),
        }
    }

    /// fixtures/terminal/screen-reader-background-entries-120x40.json, teammate, teammate-bare and
    /// peer: a message is read as its row, and Ctrl+O reads its sender, a teammate's summary and
    /// the whole body.
    #[test]
    fn a_teammates_and_another_sessions_message_are_read_with_ctrl_o() {
        let mate = message("alpha", Some("alpha reports"), &recorded_body("mate"));
        assert_eq!(entry(&mate, false), recorded("teammate", "before", 7, 7));
        assert_eq!(entry(&mate, true), recorded("teammate", "detail", 8, 16));
        let bare = message(
            "alpha",
            Some("BARE-LINE of a message."),
            "BARE-LINE of a message.",
        );
        assert_eq!(
            entry(&bare, false),
            recorded("teammate-bare", "before", 7, 7)
        );
        assert_eq!(
            entry(&bare, true),
            recorded("teammate-bare", "detail", 8, 9)
        );
        let peer = message("builder", None, &recorded_body("peer"));
        assert_eq!(entry(&peer, false), recorded("peer", "before", 4, 4));
        assert_eq!(entry(&peer, true), recorded("peer", "detail", 4, 12));
        // The recorded rows of the long line: a full row, and the space after it kept.
        let long = recorded("teammate", "detail", 15, 16);
        let words = format!("{}{}", long[0], long[1]);
        assert_eq!(wrap::kept(&words, 120), long);
    }

    fn workflow(compact: &str, script: &str, task: Option<&str>, result: &str) -> Entry {
        Entry::Workflow {
            title: format!("Workflow({compact})"),
            detail: format!("Workflow({script})"),
            task: task.map(str::to_owned),
            result: vec![result.to_owned()],
        }
    }

    /// The same recording, workflow-ok, workflow-fail and workflow-invalid: a run's end is read
    /// as `done:` or `failed:`, a call that launched none after `tool error:` (chunk-cmp2kfjv.js,
    /// `Ipe`), and Ctrl+O reads the whole script.
    #[test]
    fn a_workflow_is_read_with_its_label_and_ctrl_o_reads_its_script() {
        let script = |name: &str, flow: &str, last: &str| {
            format!(
                "export const meta = {{ name: '{name}', description: '{flow}', phases: [] }};\n\
                 {last}\n"
            )
        };
        let glyphs = super::super::glyphs::glyphs();
        for (case, flow, name, last, glyph, word) in [
            (
                "workflow-ok",
                "Succeeding flow",
                "ok-one",
                "return { a: 1 };",
                glyphs.tick,
                "Completed",
            ),
            (
                "workflow-fail",
                "Failing flow",
                "fail-one",
                "throw new Error('BOOM-FAIL');",
                glyphs.cross,
                "Failed",
            ),
        ] {
            let result = format!("{glyph} {word} in 0s");
            let run = workflow(flow, &script(name, flow, last), Some("w1"), &result);
            assert_eq!(entry(&run, false), recorded(case, "before", 5, 6), "{case}");
            assert_eq!(entry(&run, true), recorded(case, "detail", 5, 8), "{case}");
        }
        let running =
            "Running in background · /workflows to monitor and save · medium size (/config)";
        let run = workflow("Waiting flow", "return 1;", Some("w1"), running);
        assert_eq!(
            entry(&run, false),
            ["tool: Workflow (Waiting flow)", running]
        );

        // A refused script and one that did not compile: the error keeps its rows. Its long line
        // is one line, which the screen's edge breaks with the space after the full row kept.
        let error = recorded("workflow-invalid", "detail", 8, 15).join("\n");
        let error = error.replace("generics)\n and", "generics) and");
        let summary =
            "export const meta = { name: 'bad-one', description: 'Broken flow' }; … +2 lines";
        let script =
            "export const meta = { name: 'bad-one', description: 'Broken flow' };\nreturn {;\n";
        let uncompiled = format!("{} {error}", glyphs.cross);
        for result in [error.as_str(), uncompiled.as_str()] {
            let refused = workflow(summary, script, None, result);
            assert_eq!(
                entry(&refused, false),
                [
                    recorded("workflow-invalid", "before", 5, 5),
                    recorded("workflow-invalid", "before", 6, 13),
                ]
                .concat()
            );
            assert_eq!(
                entry(&refused, true),
                recorded("workflow-invalid", "detail", 5, 15)
            );
        }
    }

    /// The same recording, waiting: the waiting row is read while the run runs and, collapsed,
    /// after it ended, when Ctrl+O reads the Turn's completion row in its place.
    #[test]
    fn ctrl_o_reads_a_wait_as_its_turns_end_once_it_ended() {
        let row = "Waiting for 1 dynamic workflow to finish";
        let worked = "Churned for 0s · done 6:00 AM";
        let waiting = |settled| Entry::Waiting {
            row: format!("✻ {row}"),
            worked: format!("✻ {worked}"),
            settled,
        };
        for detailed in [false, true] {
            assert_eq!(entry(&waiting(false), detailed), [row]);
        }
        assert_eq!(entry(&waiting(true), false), [row]);
        assert_eq!(entry(&waiting(true), true), [worked]);
    }

    /// The rows under the footer, of agents and of runs, are lines of their own: the writer erases
    /// as many rows as it counts lines (the same recording, teammate, rows 11 to 13).
    #[test]
    fn each_row_under_the_footer_is_a_line_of_its_own() {
        let under = |footer: &str| {
            let frame = Frame {
                footer: Some(footer.to_owned()),
                ..Frame::default()
            };
            let (lines, _) = lines(&frame, &Extra::default(), 120);
            lines[1..lines.len() - 1].to_vec()
        };
        let mode = "  ⏸ manual mode on · ? for shortcuts · ← for agents";
        let gap = " ".repeat(80);
        let circle = glyphs().circle;
        assert_eq!(
            under(&format!(
                "{mode} · ↓ to manage\n\n  ● main\n  {circle} alpha  Worker Alpha{gap}idle"
            )),
            recorded("teammate", "before", 11, 13)
        );
        let run = |row: &str| under(&format!("{mode}\n\n{row}"))[1].replace("0s", "{seconds}s");
        let empty = "▱".repeat(20);
        for (row, case, label) in [
            (
                format!("  {circle} ok-one  {empty}  0s"),
                "workflow-ok",
                "before",
            ),
            (
                format!("  {circle} wait-one  {empty}  0/1 · 0s"),
                "waiting",
                "held-before",
            ),
            (
                format!(
                    "  {circle} wait-one  {}  1/1 · 0s · ↓ 13 tokens",
                    "▰".repeat(20)
                ),
                "waiting",
                "before",
            ),
        ] {
            let at = if label == "held-before" { 10 } else { 13 };
            let want = recorded(case, label, at, at);
            assert_eq!([run(&row).replace("{seconds}", "0")], want[..], "{case}");
        }
        // The share counts the agents, not the bar's cells, unless the count is left out.
        assert_eq!(
            run(&format!("❯ {circle} two    ▰▱▱▱▱▱▱▱  1/7 · 3s")),
            format!("❯ {circle}  two 14%  1/7 · 3s")
        );
        assert_eq!(
            run(&format!("  {circle} two  ▰▰▱▱▱▱▱▱")),
            format!("{circle}  two 25%")
        );
        // A prefilled draft's notice stands above the footer.
        assert_eq!(
            under(&format!("  Prefilled\n{mode}")),
            ["Prefilled", "manual mode on"]
        );
    }

    /// A call of several lines is several lines of the screen, as a Workflow's script is
    /// (the same recording, workflow-ok, detail).
    #[test]
    fn no_line_holds_a_line_feed() {
        let call = Entry::Tool {
            summary: "  Ran 1 shell command".into(),
            title: "● Bash(echo a\necho b)".into(),
            result: owned(&["a", "b"]),
        };
        assert_eq!(
            read(&[call], false),
            ["tool: Bash (echo a", "echo b)", "a", "b", "$"]
        );
        // The caret stands in the draft's line that holds the cursor.
        let extra = Extra {
            draft: ("one\ntwo".into(), "one\ntw".into()),
            ..Extra::default()
        };
        let (lines, caret) = lines(&Frame::default(), &extra, 120);
        assert_eq!(lines[1..], ["$\u{a0} one", "two"]);
        assert_eq!(caret, Some((2, 2)));
    }

    /// chunk-da1c6w77.js `x` cuts only without `verbose`, which `G_` (chunk-d6s07s7y.js) passes
    /// on: the verbose view mode reads a command whole, on its own, in its group and while it
    /// runs.
    #[test]
    fn the_verbose_view_reads_a_whole_command() {
        let title = "● Bash(: a\n: b\n: c)".to_owned();
        let transcripts = [
            Entry::Tool {
                summary: "  Ran 1 shell command".into(),
                title: title.clone(),
                result: owned(&["out"]),
            },
            Entry::Group(vec![Folded {
                id: String::new(),
                kind: Kind::Command,
                path: None,
                failed: false,
                detail: Some((title, owned(&["out"]))),
            }]),
        ];
        let running = Extra {
            live: vec![Live::Call("Bash (: a\n: b\n: c)".into(), "Running…".into())],
            ..Extra::default()
        };
        let read = |transcript: &[Entry], extra: &Extra| {
            let frame = Frame {
                verbose: true,
                transcript,
                ..Frame::default()
            };
            lines(&frame, extra, 200).0.join("\n")
        };
        for entry in transcripts {
            let read = read(std::slice::from_ref(&entry), &Extra::default());
            assert!(read.contains(": c)"), "{read:?}");
        }
        let read = read(&[], &running);
        assert!(read.contains(": c)\nRunning…"), "{read:?}");
    }

    /// chunk-da1c6w77.js `x`: without the detailed transcript a command is read with two lines
    /// and 160 characters at most, on its own, in its group and while it runs.
    #[test]
    fn a_collapsed_command_is_cut_after_two_lines_or_160_characters() {
        let full = format!(": {}", "x".repeat(158));
        for (command, cut) in [
            (": a\n: b\n: c".to_owned(), ": a\n: b…".to_owned()),
            (format!("{full}y"), format!("{full}…")),
        ] {
            let title = format!("● Bash({command})");
            let alone = Entry::Tool {
                summary: "  Ran 1 shell command".into(),
                title: title.clone(),
                result: owned(&["out"]),
            };
            let grouped = Entry::Group(vec![Folded {
                id: String::new(),
                kind: Kind::Command,
                path: None,
                failed: false,
                detail: Some((title, owned(&["out"]))),
            }]);
            let read_as = |command: &str, name: &str| {
                let lines = format!("tool: {name}{command})");
                lines
                    .split('\n')
                    .map(str::to_owned)
                    .chain(["out".into()])
                    .collect::<Vec<_>>()
            };
            // A line that holds a line feed is written as two.
            let split = |shown: &Entry, detailed: bool| -> Vec<String> {
                let lines = entry(shown, detailed);
                let parts = lines.iter().flat_map(|line| line.split('\n'));
                parts.map(str::to_owned).collect()
            };
            assert_eq!(split(&alone, false), read_as(&cut, "Bash ("));
            assert_eq!(split(&grouped, false), read_as(&cut, "Bash ("));
            assert_eq!(split(&alone, true), read_as(&command, "Bash ("));
            assert_eq!(split(&grouped, true), read_as(&command, "Bash("));
            let extra = Extra {
                live: vec![Live::Call(format!("Bash ({command})"), "Running…".into())],
                ..Extra::default()
            };
            for (detailed, shown) in [(false, &cut), (true, &command)] {
                let frame = Frame {
                    detailed,
                    ..Frame::default()
                };
                let read = lines(&frame, &extra, 200).0.join("\n");
                let running = format!("tool: Bash ({shown})\nRunning…");
                assert!(read.contains(&running), "{read:?}");
            }
        }
    }

    /// A summary and a script's line wider than the screen keep their indent and their spaces.
    #[test]
    fn a_background_entrys_long_line_keeps_its_spaces() {
        let words = "word ".repeat(30);
        let words = words.trim_end();
        let mate = message("alpha", Some(words), "text");
        let first = format!("@ alpha  {}", "word ".repeat(22).trim_end());
        assert_eq!(
            entry(&mate, true)[..2],
            [first, "word ".repeat(8).trim_end().into()]
        );
        let run = workflow(
            "flow",
            &format!("if (a) {{\n    f(  '{words}');\n}}"),
            Some("w1"),
            "x",
        );
        let lines = entry(&run, true);
        assert!(lines[1].starts_with("    f(  'word word"), "{lines:?}");
        assert_eq!(lines[3], "})", "{lines:?}");
    }

    /// The body, the script and the wait's words are read without control characters
    /// (fixtures/terminal/control-characters-120x40.json).
    #[test]
    fn the_background_entries_are_read_without_control_characters() {
        let dirty = "A\x1b[2JB";
        let entries = [
            message(dirty, Some(dirty), dirty),
            message(dirty, None, dirty),
            workflow(dirty, dirty, Some("w1"), dirty),
            workflow(dirty, dirty, None, &format!("Error: {dirty}")),
            Entry::Waiting {
                row: dirty.to_owned(),
                worked: dirty.to_owned(),
                settled: true,
            },
        ];
        for detailed in [false, true] {
            for dirtied in &entries {
                let lines = entry(dirtied, detailed);
                let text = lines.concat();
                assert!(text.contains("AB"), "{lines:?}");
                assert!(!text.contains(char::is_control), "{lines:?}");
            }
        }
    }

    /// The lines and the announcements are written without the control characters of their text
    /// (fixtures/terminal/control-characters-120x40.json); U+200E stays, as the recording's
    /// screen reader keeps it.
    #[test]
    fn no_control_character_of_a_line_reaches_the_output() {
        let now = Instant::now();
        let mut writer = writer(on(), now);
        writer.announce("note \x1b]52;c;x\x07\u{9d}0;t\u{9c}!".into(), false);
        let lines = owned(&["a\x1b[7Cb\x07c\u{9b}31md\u{202e}e\u{200e}f\x1b", "$"]);
        let text = writer.render(lines, None, (120, 40), now).text;
        assert!(
            text.starts_with("abcd\u{fffd}e\u{200e}f\r\n$\r\nnote !"),
            "{text:?}"
        );
        let cursor = regex::Regex::new(r"\x1b\[\d*[ABGK]|\r\n").unwrap();
        let rest = cursor.replace_all(&text, "");
        let found = rest.chars().find(|c| c.is_control() || *c == '\u{202e}');
        assert_eq!(found, None, "{text:?}");
    }

    /// The rows a launch of screen-reader-tables-120x40.json shows at the snapshot `label`, those
    /// that left the screen first, from the last row that starts with `from` to the row before one
    /// that starts with `until`, in Ryuzi's words.
    fn spoken(case: &str, label: &str, from: &str, until: &str) -> Vec<String> {
        const FIXTURE: &str = include_str!(
            "../../../../../../tests/fixtures/terminal/screen-reader-tables-120x40.json"
        );
        let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
        let named = |list: &serde_json::Value, key: &str, name: &str| {
            let mut list = list.as_array().unwrap().iter();
            list.find(|item| item[key] == name).unwrap().clone()
        };
        let launch = named(&fixture["launches"], "name", case);
        let snapshot = named(&launch["snapshots"], "label", label);
        let left = snapshot["scrolledOff"].as_array().into_iter().flatten();
        let shown = (0..40).map(|row| snapshot["rows"][row.to_string()].as_str().unwrap_or(""));
        let rows: Vec<String> = left
            .map(|row| row.as_str().unwrap())
            .chain(shown)
            .map(|row| {
                row.replace("claude: ", &format!("{COMMAND}: "))
                    .replace("Claude", PRODUCT)
                    .replace("{seconds}", "9")
            })
            .collect();
        let from = from.replace("claude: ", &format!("{COMMAND}: "));
        let start = rows.iter().rposition(|row| row.starts_with(&from)).unwrap();
        let count = rows[start..].iter().position(|row| row.starts_with(until));
        let mut rows = rows[start..][..count.unwrap()].to_vec();
        while rows.last().is_some_and(String::is_empty) {
            rows.pop();
        }
        rows
    }

    /// The first table of the recording: an empty cell, cells that end a sentence, bold text and
    /// code, a row with fewer cells than the header, one with an empty cell more, one of empty
    /// cells and a link.
    const TABLE: &str = "| Name | State | Note |\n|:-----|:-----:|-----:|\n| Alpha | ready | |\n\
        | Beta | It works. | **bold** and `code` |\n| Gamma | short |\n| Delta | long | kept | |\n\
        | Really? | Yes! | more… |\n| | | |\n| (see this.) | \"end.\" | \
        [link](https://example.com/a) |";

    fn numbered(word: &str, count: usize) -> String {
        let words: Vec<String> = (1..=count).map(|n| format!("{word}{n:02}")).collect();
        words.join(" ")
    }

    /// fixtures/terminal/screen-reader-tables-120x40.json, the replies: a table is one line for
    /// each row, with no blank row around it but in a list's item or a quote; one with a filled
    /// cell more than its header has is a paragraph; the rows after the 200th are counted.
    #[test]
    fn a_table_in_a_reply_is_read_as_a_sentence_for_each_row() {
        let words = numbered("cell", 30);
        let many: String = (1..=205).map(|n| format!("| r{n} | w{n} |\n")).collect();
        let cases = [
            (
                "cells",
                format!("Before the table.\n\n{TABLE}\n\nAfter the table. CELLS-DONE"),
            ),
            (
                "extra",
                "Before the table.\n\n| Name | State |\n|---|---|\n| Alpha | ready |\n\
                 | Delta | long | EXTRA |\n| Beta | short |\n\nAfter the table. MORE-DONE"
                    .to_owned(),
            ),
            (
                "bare",
                format!(
                    "| One | Two! | |\n|---|---|---|\n\nText between.\n\n| | Value |\n|---|---|\n\
                     | left | right |\n\nA line directly above.\n\n| Key | Value |\n|---|---|\n\
                     | wide | {words} |\n| next | row |\n\nBARE-DONE"
                ),
            ),
            (
                "nested",
                "- item one\n\n  | A | B |\n  |---|---|\n  | 1 | 2 |\n  | 3 | 4. |\n- item two\n\n\
                 > quoted\n>\n> | C | D |\n> |---|---|\n> | 5 | 6 |\n>\n> after\n\nNESTED-DONE"
                    .to_owned(),
            ),
            (
                "long",
                format!("| Row | Word |\n|---|---|\n{many}\nLONG-DONE"),
            ),
        ];
        for (case, text) in cases {
            let reply = Entry::Reply { text, label: None };
            assert_eq!(
                entry(&reply, false),
                spoken(case, "go", "claude: ", "{pastVerb}"),
                "{case}"
            );
        }
    }

    /// The same recording, plan-yes, plan-no, plan-long and plan-wide: a plan is read whole under
    /// its row, with its blank rows and its lists' indents.
    #[test]
    fn a_plan_is_read_with_its_tables_and_its_lines() {
        let plan = format!("# Plan\n\nFirst this.\n\n{TABLE}\n\nThen that.\n");
        let paragraphs: String = (1..=30)
            .map(|n| format!("Paragraph {n} of the plan.\n\n"))
            .collect();
        let long = format!(
            "# Long plan\n\n1. first\n   - inner one\n   - inner two\n2. second\n\n* starred\n\n\
             {paragraphs}| Step | File |\n|---|---|\n| one | a.rs |\n\nPLAN-END.\n"
        );
        let wide = format!(
            "# Wide plan\n\n{}\n\n- {}\n- short\n\n> quoted\n\n| Key | Value |\n|---|---|\n\
             | wide | {} |\n\nWIDE-END.\n",
            numbered("prose", 25),
            numbered("item", 30),
            numbered("cell", 30)
        );
        let approved = Entry::ApprovedPlan {
            text: plan.clone(),
            path: Some(r"~\profile\plans\{planFile}.md".into()),
        };
        for (label, detailed) in [("done", false), ("detail", true), ("back", false)] {
            let until = if detailed { "{stamp}" } else { COMMAND };
            assert_eq!(
                entry(&approved, detailed),
                spoken("plan-yes", label, "Approved", until),
                "{label}"
            );
        }
        for (case, text) in [("plan-no", plan), ("plan-long", long), ("plan-wide", wide)] {
            let rejected = Entry::RejectedPlan {
                preceding: Vec::new(),
                text,
            };
            for detailed in [false, true] {
                assert_eq!(
                    entry(&rejected, detailed),
                    spoken(case, "done", "Rejected", "plan mode on"),
                    "{case}"
                );
            }
        }
    }

    /// The same recording, teammate: Ctrl+O reads a table in a message as one in a reply.
    #[test]
    fn a_table_in_a_teammates_message_is_read_as_one_in_a_reply() {
        let body = format!("MATE-FIRST line.\n\n{TABLE}\n\nMATE-LAST line.");
        let mate = message("alpha", Some("alpha reports"), &body);
        assert_eq!(
            entry(&mate, true),
            spoken("teammate", "detail", "@ alpha", "Teammate @alpha")
        );
    }

    fn agent(row: &str, done: Option<&str>, result: Option<&str>, prompt: &str) -> Entry {
        Entry::Agent {
            managed: false,
            row: row.into(),
            done: done.map(str::to_owned),
            result: result.map(str::to_owned),
            prompt: prompt.into(),
            calls: Vec::new(),
            label: String::new(),
        }
    }

    /// The same recording, the agent cases: a sub-agent's call after `tool:`, or `tool error:` when
    /// it failed, and with Ctrl+O its prompt, its own calls and its answer as Markdown.
    #[test]
    fn a_sub_agents_call_is_read_as_any_call_is() {
        let row = "● Agent(Worker Alpha)";
        let say = "SUB_ONE: say one word.";
        let answer = "SUB-ANSWER first.\n\n| Part | Count |\n|---|---|\n| one | 1 |\n";
        let mut ran = agent(
            row,
            Some("Done (1 tool use · 17 tokens · 9s)"),
            Some(answer),
            "SUB_ONE: say **one** word.\n\nThen stop.",
        );
        if let Entry::Agent { calls, .. } = &mut ran {
            *calls = owned(&["Bash (mkdir made)", "Done"]);
        }
        let mut launched = agent(row, None, None, say);
        if let Entry::Agent { managed, .. } = &mut launched {
            *managed = true;
        }
        let refused = spoken("agent-refused", "ended", "Error: ", COMMAND).join("");
        let refused = refused.strip_prefix("Error: ").unwrap();
        let unknown = spoken("agent-unknown", "ended", "Error: ", COMMAND).join(" ");
        let cases = [
            ("agent-ok", ran),
            ("agent-refused", agent(row, None, Some(refused), say)),
            (
                "agent-stopped",
                agent(
                    row,
                    None,
                    Some("Interrupted · What should Ryuzi do instead?"),
                    say,
                ),
            ),
            (
                "agent-unknown",
                agent("● nobody(Worker Alpha)", None, Some(&unknown), ""),
            ),
            ("agent-background", launched),
        ];
        for (case, call) in cases {
            let until = match case {
                "agent-stopped" => ("manual mode on", "Showing"),
                _ => (COMMAND, "{stamp}"),
            };
            let ended = spoken(case, "ended", "tool", until.0);
            assert_eq!(entry(&call, false), ended, "{case}");
            let detail = spoken(case, "detail", "tool", until.1);
            assert_eq!(entry(&call, true), detail, "{case}");
        }
    }
}
