//! Interactive plan approval dialog (`Ready to code?` and `Exit plan mode?`),
//! ADR 0041, fixtures/authorization/plan-dialog-no-auto{,-outcomes}-120x40.json.
use super::composer::editor_name;
use super::conversation::web_permission_text;
use super::keys::Key;
use super::markdown;
use super::option_clicks::Options;
use super::selection::Copying;
use super::view::{self, Entries, Entry};
use super::wrap;
use crate::application::tools::{self, plan::Approval, Answer, Report, SharedJudgement};
use crate::domain::permission::{Mode, Places};
use std::cell::Cell;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

pub(super) struct Dialog {
    pub bypass: bool,
    approval: Approval,
    shown_path: Option<String>,
    focus: usize,
    past: usize,
    scroll: usize,
    feedback: String,
    editor_notice: Option<(Instant, Result<(), String>)>,
    edited: bool,
    /// The frame that first showed it as it is now: scrolled, edited and on this size of screen.
    pub drawn: Option<u64>,
    /// Whether a frame has shown it since it opened, or since another panel or the other renderer
    /// took its place.
    pub shown: bool,
    pub visible: Cell<bool>,
    reply: Sender<Answer>,
}

/// Both renderers show a suffix of the panel. The first required row is
/// the last nonblank plan line, or choice 1 on the short panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Layout<'a> {
    size: (usize, usize),
    first_required: Option<usize>,
    choice_width: usize,
    visible: &'a Cell<bool>,
    /// The cells of each choice.
    pub options: Options,
}

impl Layout<'_> {
    pub fn rendered(&self, hidden: usize, width: usize, height: usize) {
        self.visible.set(
            self.size == (width, height)
                && self.first_required.is_some_and(|row| row >= hidden)
                && width >= self.choice_width,
        );
    }
}

fn shown(text: &str) -> std::borrow::Cow<'_, str> {
    web_permission_text(text, false)
}

fn home_relative(path: &Path, places: Option<&Places>) -> String {
    if let Some(rest) = places
        .and_then(|p| p.home.as_deref())
        .and_then(|home| path.strip_prefix(home).ok())
        .filter(|rest| !rest.as_os_str().is_empty())
    {
        return format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display());
    }
    path.display().to_string()
}

fn trimmed(text: &str) -> Option<String> {
    let s = text.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

fn with_indicator(row: &str, width: usize, indicator: char) -> String {
    if width == 0 {
        return String::new();
    }
    let limit = width - 1;
    let cells = wrap::cells(row);
    if cells >= limit {
        let cut = view::cut(row, limit);
        let pad = limit.saturating_sub(wrap::cells(&cut));
        format!("{cut}{}{indicator}", " ".repeat(pad))
    } else {
        format!("{row}{}{indicator}", " ".repeat(limit - cells))
    }
}

impl Dialog {
    pub fn new(approval: Approval, places: Option<&Places>, reply: Sender<Answer>) -> Self {
        let shown_path = approval
            .path
            .as_deref()
            .map(|path| home_relative(path, places));
        Self {
            approval,
            shown_path,
            bypass: false,
            focus: 0,
            past: 0,
            scroll: 0,
            feedback: String::new(),
            editor_notice: None,
            edited: false,
            drawn: None,
            shown: false,
            visible: Cell::new(false),
            reply,
        }
    }

    pub fn mode_revision(&self) -> u64 {
        self.approval.mode_revision
    }

    pub fn recheck(self) {
        let _ = self.reply.send(Answer::Recheck);
    }

    fn has_plan(&self) -> bool {
        self.approval.plan.is_some()
    }

    pub fn text(&self) -> Option<&str> {
        self.approval.plan.as_deref()
    }

    /// The plan as the dialog shows it: the CR of an edited CRLF line as U+FFFD, the file's bytes
    /// intact for the transcript.
    fn displayed(&self) -> std::borrow::Cow<'_, str> {
        let plan = self.approval.plan.as_deref().unwrap_or_default();
        match self.edited && plan.contains('\r') {
            true => plan.replace('\r', "\u{fffd}").into(),
            false => plan.into(),
        }
    }

    /// The whole plan for the screen-reader mode, which reads it as Markdown.
    pub fn read(&self) -> Option<String> {
        let plan = self.has_plan().then(|| self.displayed())?;
        Some(plan.into_owned())
    }

    pub fn editor_path(&self) -> Option<&Path> {
        self.approval.path.as_deref().filter(|_| self.has_plan())
    }

    pub fn edited(&mut self, result: Result<String, String>, now: Instant) {
        self.editor_notice = Some(match result {
            Ok(text) => {
                self.approval.plan = Some(text);
                self.edited = true;
                self.scroll = 0;
                (now + Duration::from_secs(5), Ok(()))
            }
            Err(error) => (now + Duration::from_secs(8), Err(error)),
        });
        self.invalidate();
    }

    pub fn editor_deadline(&self) -> Option<Instant> {
        self.editor_notice.as_ref().map(|(until, _)| *until)
    }

    pub fn paste(&mut self, chars: impl Iterator<Item = char>) {
        if self.has_plan() && self.focus == 2 {
            self.feedback.extend(chars);
        }
    }

    /// The feedback typed so far, while its field has the focus.
    pub fn focused_feedback(&self) -> Option<&str> {
        (self.has_plan() && self.focus == 2).then_some(self.feedback.as_str())
    }

    pub fn invalidate(&mut self) {
        self.drawn = None;
    }

    /// Whether `key` approves the plan.
    pub fn approves(&self, key: Key) -> bool {
        if !self.has_plan() {
            return key.folded_digit() == Key::Char('1') || key == Key::Enter && self.focus == 0;
        }
        match key.folded_digit() {
            Key::BackTab => true,
            Key::Enter => self.focus != 2,
            Key::Char('1') => self.focus != 2 && !self.bypass,
            Key::Char('2') => self.focus != 2,
            _ => false,
        }
    }

    // svt (chunk-mj5w9p1s.js) passes no maxVisibleLines to NI
    // (chunk-vd2jpngb.js). Keep the last three rows, including the cursor.
    fn feedback_rows(&self, width: usize, height: usize) -> Vec<String> {
        const MAX_FEEDBACK_ROWS: usize = 3;
        // At minimum height reserve eight fixed rows, one plan line and
        // the classic renderer's trailing cursor row. The top rule may clip.
        let limit = height.saturating_sub(10).clamp(1, MAX_FEEDBACK_ROWS);
        let room = width.saturating_sub(9).max(1);
        let mut lines = wrap::graphemes(&shown(&self.feedback), room);
        let skip = lines.len().saturating_sub(limit);
        lines.drain(..skip);
        lines
    }

    fn viewport(height: usize) -> usize {
        // The two spare rows can hold feedback without displacing the plan.
        height.saturating_sub(12).max(1)
    }

    fn content(&self, width: usize) -> (Vec<String>, std::ops::Range<usize>) {
        let rule = "─".repeat(width.saturating_sub(4));
        let dashed = "╌".repeat(width.saturating_sub(4));
        let mut lines = vec![
            String::new(),
            format!("  {rule}"),
            "   Ready to code?".into(),
            format!("   Here is {}'s plan:", view::PRODUCT),
            String::new(),
            format!("  {dashed}"),
        ];
        let first = lines.len();
        let body_width = width.saturating_sub(5).max(1);
        // The box between the rules; its text starts one cell in.
        let place = width.saturating_sub(4);
        for line in markdown::plan_rows(&self.displayed(), body_width, place).0 {
            if line.is_empty() {
                lines.push(String::new());
            } else {
                lines.push(format!("   {}", shown(&line)));
            }
        }
        let text = first..lines.len();
        lines.push(format!("  {dashed}"));
        (lines, text)
    }

    #[cfg(test)]
    fn rows(&self, width: usize, height: usize) -> Vec<String> {
        self.layout(width, height).0
    }

    pub fn layout(&self, width: usize, height: usize) -> (Vec<String>, Layout<'_>) {
        let rule = "─".repeat(width.saturating_sub(4));
        let marker = |index| if index == self.focus { '❯' } else { ' ' };
        let mut layout = Layout {
            size: (width, height),
            first_required: None,
            choice_width: 0,
            visible: &self.visible,
            options: Options::default(),
        };
        if !self.has_plan() {
            let mut rows = vec![
                "▔".repeat(width),
                String::new(),
                format!("  {rule}"),
                "   Exit plan mode?".into(),
                String::new(),
                format!("   {} wants to exit plan mode", view::PRODUCT),
                String::new(),
            ];
            layout.first_required = Some(rows.len());
            let choices = [
                format!(
                    "   {} 1. Yes, and switch to default (ask each time) for this session",
                    marker(0)
                ),
                format!("   {} 2. No", marker(1)),
            ];
            layout.choice_width = choices.iter().map(|s| wrap::cells(s)).max().unwrap();
            let first = rows.len();
            for (option, choice) in choices.into_iter().enumerate() {
                layout
                    .options
                    .add(rows.len()..rows.len() + 1, 3..width, option);
                rows.push(choice);
            }
            layout.options.end_with(&rows[first..]);
            return (rows, layout);
        }
        let feedback = self.feedback_rows(width, height);
        let viewport = Self::viewport(height);
        let (lines, text) = self.content(width);
        let max_scroll = lines.len().saturating_sub(viewport);
        let start = self.scroll.min(max_scroll);
        let end = (start + viewport).min(lines.len());
        let mut body: Vec<String> = lines[start..end].to_vec();
        // Count only text from the plan, before adding scroll indicators.
        layout.first_required = body
            .iter()
            .enumerate()
            .rposition(|(i, row)| text.contains(&(start + i)) && !row.trim().is_empty())
            .map(|i| 1 + i); // The top rule precedes the viewport.
        body.resize(viewport, String::new());
        if start > 0 && !body.is_empty() {
            body[0] = with_indicator(&body[0], width, '↑');
        }
        if end < lines.len() && !body.is_empty() {
            let last = body.len() - 1;
            body[last] = with_indicator(&body[last], width, '↓');
        }
        let mut footer = match &self.shown_path {
            Some(path) => format!("   ctrl+g to edit in {} · {}", editor_name(), shown(path)),
            None => format!("   ctrl+g to edit in {}", editor_name()),
        };
        let mut rows = Vec::with_capacity(viewport + 10);
        let mut top = "▔".repeat(width);
        if let Some((_, notice)) = self
            .editor_notice
            .as_ref()
            .filter(|(until, _)| Instant::now() < *until)
        {
            match notice {
                Ok(()) => footer.push_str(" · ✔ plan saved"),
                Err(error) if width >= 3 => {
                    let text = view::cut(&shown(error), width - 3);
                    let pad = width.saturating_sub(wrap::cells(&text) + 3);
                    top = format!("{} {text} ▔", "▔".repeat(pad));
                }
                Err(_) => {}
            }
        }
        rows.push(top);
        rows.extend(body);
        rows.extend([
            format!("  {rule}"),
            "   Would you like to proceed?".into(),
            String::new(),
        ]);
        let mut choices = [
            if self.bypass {
                format!(
                    "   {} 1. Yes, and switch to BYPASS PERMISSIONS (no further prompts) for this session",
                    marker(0)
                )
            } else {
                format!("   {} 1. Yes, auto-accept edits", marker(0))
            },
            format!("   {} 2. Yes, manually approve edits", marker(1)),
            format!("   {} 3. Tell {} what to change", marker(2), view::PRODUCT),
        ];
        layout.choice_width = choices.iter().map(|s| wrap::cells(s)).max().unwrap();
        if !self.feedback.is_empty() {
            choices[2] = format!("   {} 3. {}", marker(2), feedback[0]);
        }
        let first = rows.len();
        rows.extend(choices);
        rows.extend(
            feedback
                .iter()
                .skip(1)
                .map(|line| format!("        {line}")),
        );
        // The last choice is an input, whose further rows are its own.
        for (option, rows) in [
            first..first + 1,
            first + 1..first + 2,
            first + 2..rows.len(),
        ]
        .into_iter()
        .enumerate()
        {
            layout.options.add(rows, 3..width, option);
        }
        rows.push("        shift+tab to approve with this feedback".into());
        layout.options.end_with(&rows[first..]);
        rows.extend([String::new(), footer]);
        (rows, layout)
    }

    pub fn cursor(&self, width: usize, height: usize) -> Option<(usize, usize)> {
        (self.has_plan() && self.focus == 2).then(|| {
            let feedback = self.feedback_rows(width, height);
            let row = Self::viewport(height) + 5 + feedback.len();
            (row, 8 + wrap::cells(feedback.last().unwrap()))
        })
    }

    /// A click on the choice at `option` (R65): the input for what to change takes the focus,
    /// and so does the bypass choice, which only Enter takes (ADR 0025), as its digit does. Any
    /// other is chosen as Enter on it chooses it. Whether the dialog ends.
    pub fn click(
        &mut self,
        option: usize,
        size: (usize, usize),
        judgement: &SharedJudgement,
        transcript: &mut Entries,
    ) -> bool {
        self.focus = option;
        self.past = 0;
        if self.has_plan() && (option == 2 || option == 0 && self.bypass) {
            return false;
        }
        self.key(Key::Enter, size, judgement, transcript)
    }

    pub fn key(
        &mut self,
        key: Key,
        (width, height): (usize, usize),
        judgement: &SharedJudgement,
        transcript: &mut Entries,
    ) -> bool {
        if !self.has_plan() {
            match key.folded_digit() {
                Key::Up if self.past > 0 => self.past -= 1,
                Key::Up => self.focus = (self.focus + 1) % 2,
                Key::Down if self.focus == 1 => self.past += 1,
                Key::Down => self.focus = 1,
                Key::Enter if self.focus == 0 => {
                    self.approve(Mode::Default, None, judgement, transcript);
                    return true;
                }
                Key::Char('1') => {
                    self.approve(Mode::Default, None, judgement, transcript);
                    return true;
                }
                Key::Enter | Key::Char('2') | Key::Esc => {
                    self.reject(Answer::No, transcript);
                    return true;
                }
                _ => {}
            }
            return false;
        }
        let first_mode = if self.bypass {
            Mode::BypassPermissions
        } else {
            Mode::AcceptEdits
        };
        // The feedback field takes a full-width digit as typed.
        let key = if self.focus == 2 {
            key
        } else {
            key.folded_digit()
        };
        match key {
            Key::PageDown | Key::PageUp | Key::WheelUp | Key::WheelDown => {
                let viewport = Self::viewport(height);
                let max_scroll = self.content(width).0.len().saturating_sub(viewport);
                let next = key.scroll(self.scroll, viewport, max_scroll).unwrap();
                if next != self.scroll {
                    self.scroll = next;
                    self.invalidate();
                }
            }
            Key::Down if self.focus == 2 => self.past += 1,
            Key::Down => self.focus += 1,
            Key::Up if self.past > 0 => self.past -= 1,
            Key::Up => self.focus = (self.focus + 2) % 3,
            Key::BackTab => {
                self.approve(
                    Mode::AcceptEdits,
                    trimmed(&self.feedback),
                    judgement,
                    transcript,
                );
                return true;
            }
            Key::Esc => {
                self.reject(Answer::No, transcript);
                return true;
            }
            Key::Char(c) if self.focus == 2 => self.feedback.push(c),
            Key::Backspace if self.focus == 2 => {
                self.feedback.pop();
            }
            Key::Enter if self.focus == 2 => {
                let answer = match trimmed(&self.feedback) {
                    Some(words) => Answer::NoWith(words),
                    None => Answer::No,
                };
                self.reject(answer, transcript);
                return true;
            }
            Key::Enter if self.focus == 0 => {
                self.approve(first_mode, trimmed(&self.feedback), judgement, transcript);
                return true;
            }
            Key::Enter => {
                self.approve(
                    Mode::Default,
                    trimmed(&self.feedback),
                    judgement,
                    transcript,
                );
                return true;
            }
            // Only Enter on the named choice can switch into bypass.
            Key::Char('1') if self.bypass => self.focus = 0,
            Key::Char('1') => {
                self.approve(first_mode, trimmed(&self.feedback), judgement, transcript);
                return true;
            }
            Key::Char('2') => {
                self.approve(
                    Mode::Default,
                    trimmed(&self.feedback),
                    judgement,
                    transcript,
                );
                return true;
            }
            Key::Char('3') => {
                if let Some(words) = trimmed(&self.feedback) {
                    self.reject(Answer::NoWith(words), transcript);
                    return true;
                }
                self.focus = 2;
                self.past = 0;
            }
            _ => {}
        }
        false
    }

    fn approve(
        &self,
        mode: Mode,
        feedback: Option<String>,
        judgement: &SharedJudgement,
        transcript: &mut Entries,
    ) {
        // Apply through the exact same path as Shift+Tab so later calls in the
        // running Turn see the new mode before the reply goes back.
        tools::judged(judgement).cycle_to(mode);
        approved(
            self.approval.plan.as_deref(),
            self.shown_path.as_deref(),
            transcript,
        );
        if let Some(line) = &feedback {
            transcript.push(Entry::prompt(line.clone(), Vec::new()));
        }
        let _ = self.reply.send(Answer::PlanApproved { mode, feedback });
    }

    fn reject(&self, answer: Answer, transcript: &mut Entries) {
        let text = self
            .approval
            .plan
            .as_deref()
            .unwrap_or(&self.approval.fallback);
        rejected(text, transcript);
        let _ = self.reply.send(answer);
    }
}

pub(super) fn replay(
    review: &crate::domain::journal::PlanReview,
    places: Option<&Places>,
    transcript: &mut Entries,
) {
    let path = review
        .path
        .as_deref()
        .map(|p| home_relative(Path::new(p), places));
    match review.decision {
        crate::domain::journal::PlanDecision::Approved { .. } => {
            approved(review.plan.as_deref(), path.as_deref(), transcript)
        }
        _ => rejected(
            review.plan.as_deref().unwrap_or("No plan found"),
            transcript,
        ),
    }
}

fn approved(plan: Option<&str>, shown_path: Option<&str>, transcript: &mut Entries) {
    if let Some(plan) = plan {
        transcript.push(Entry::ApprovedPlan {
            text: plan.to_owned(),
            path: shown_path.map(str::to_owned),
        });
    } else {
        transcript.push(Entry::Row("● Exited plan mode".into()));
    }
}

fn rejected(text: &str, transcript: &mut Entries) {
    let rejected = |preceding| Entry::RejectedPlan {
        preceding,
        text: text.to_owned(),
    };
    // It joins the rows above it, which the classic renderer may have printed.
    match transcript.last_mut() {
        Some(entry @ (Entry::Rows(_) | Entry::SuccessfulCall(_))) => {
            let (Entry::Rows(rows) | Entry::SuccessfulCall(rows)) = &mut *entry else {
                unreachable!("matched above")
            };
            let rows = std::mem::take(rows);
            *entry = rejected(rows);
        }
        _ => transcript.push(rejected(Vec::new())),
    }
}

pub(super) fn approved_rows(plan: &str, shown_path: Option<&str>, width: usize) -> view::Laid {
    let mut rows = vec![format!("● Approved {}'s plan", view::PRODUCT)];
    if let Some(path) = shown_path {
        rows.push(format!(
            "  ⎿ \u{a0}Plan saved to: {} · /plan to edit",
            shown(path)
        ));
    }
    let body_width = width.saturating_sub(5).max(1);
    let (lines, joins) = markdown::plan_rows(plan, body_width, body_width);
    let first = rows.len();
    for line in lines {
        if line.is_empty() {
            rows.push(String::new());
        } else {
            rows.push(format!("     {}", shown(&line)));
        }
    }
    let mut laid = view::Laid::from(rows);
    let gutters = Vec::new();
    laid.copying.append(Copying { joins, gutters }, first, 5);
    laid
}

pub(super) fn rejected_rows(text: &str, width: usize) -> Vec<String> {
    let body_width = width.saturating_sub(9).max(1);
    let rendered: Vec<String> = markdown::plan_rows(text, body_width, body_width)
        .0
        .into_iter()
        .map(|line| shown(&line).into_owned())
        .collect();
    let title = format!("Rejected {}'s plan:", view::PRODUCT);
    // The box is as wide as its title at least (fixtures/terminal/plan-table-120x40.json, narrow).
    let inner = rendered
        .iter()
        .map(|line| wrap::cells(line))
        .fold((wrap::cells(&title) - 4).min(body_width), usize::max);
    let border = "─".repeat(inner + 2);
    let mut rows = vec![format!("  ⎿ \u{a0}{title}"), format!("     ╭{border}╮")];
    for line in rendered {
        let pad = inner.saturating_sub(wrap::cells(&line));
        rows.push(format!("     │ {line}{} │", " ".repeat(pad)));
    }
    rows.push(format!("     ╰{border}╯"));
    rows
}

/// EnterPlanMode's choices, without numbers; the first has focus when the question opens.
pub(super) const ENTER_CHOICES: [&str; 2] = ["Yes, enter plan mode", "No"];

/// EnterPlanMode's question on a screen `width` columns wide, with `focus` on a choice from 0:
/// the permission prompt's rule and title, what plan mode does, and where other questions give
/// their reason, what it does not change. It offers no lasting choice.
pub(super) fn enter_rows(focus: usize, width: usize) -> Vec<String> {
    let text = |line: &str| {
        wrap::words(line, width.saturating_sub(2).max(1))
            .into_iter()
            .map(|row| format!(" {row}"))
            .collect::<Vec<_>>()
    };
    let mut rows = vec![
        String::new(),
        String::new(),
        "─".repeat(width),
        " Enter plan mode?".to_owned(),
    ];
    rows.extend(text(&format!(
        "{} explores the code and writes a plan. No code changes until you approve it.",
        view::PRODUCT
    )));
    rows.push(String::new());
    rows.extend(text(
        "In plan mode, you are still asked about every action that you would otherwise be \
         asked about.",
    ));
    rows.push(String::new());
    for (index, label) in ENTER_CHOICES.iter().enumerate() {
        let marker = if index == focus { '❯' } else { ' ' };
        rows.push(format!(" {marker} {label}"));
    }
    rows
}

/// How an EnterPlanMode call ended.
pub(super) enum Entering {
    Entered,
    Declined,
    Interrupted,
}

/// What an EnterPlanMode call leaves in the transcript; the call has no row of its own.
pub(super) fn entry_rows(entering: Entering) -> Entry {
    match entering {
        Entering::Entered => Entry::Answered {
            row: "● Entered plan mode".into(),
            result: vec![format!(
                "{} is exploring and planning an approach.",
                view::PRODUCT
            )],
        },
        Entering::Declined => Entry::Row("● Declined to enter plan mode".into()),
        Entering::Interrupted => Entry::Row("● Interrupted while entering plan mode".into()),
    }
}

pub(super) fn error(report: &Report, content: &str, transcript: &mut Entries) {
    let text = content
        .strip_prefix("<tool_use_error>")
        .and_then(|s| s.strip_suffix("</tool_use_error>"))
        .unwrap_or(content);
    let reason = match report {
        Report::Refused | Report::Denied => format!("Error: {text}"),
        _ => return,
    };
    transcript.push(Entry::Refusal(reason));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::tools::Judgement;
    use std::path::PathBuf;
    use std::sync::{mpsc, Arc, Mutex};

    fn sample_dialog(plan: Option<&str>) -> (Dialog, mpsc::Receiver<Answer>, SharedJudgement) {
        let (tx, rx) = mpsc::channel();
        let mut judgement = Judgement::default();
        judgement.cycle_to(Mode::Plan);
        let shared = Arc::new(Mutex::new(judgement));
        let path = plan.map(|_| {
            PathBuf::from(fixture_path!(
                "profile",
                "plans",
                "plan-the-marker-airy-alder.md"
            ))
        });
        let approval = Approval {
            mode_revision: 1,
            plan: plan.map(str::to_owned),
            path,
            fallback: "## Plan\n\n1. Fallback.\n".into(),
        };
        let places = Places {
            working: vec![PathBuf::from(fixture_path!("ws"))],
            home: Some(PathBuf::from(fixture_path!())),
        };
        (Dialog::new(approval, Some(&places), tx), rx, shared)
    }

    #[test]
    fn plan_replay_wraps() {
        use crate::domain::journal::{PlanDecision, PlanReview};
        for decision in [
            PlanDecision::Approved {
                shown_plan_digest: None,
            },
            PlanDecision::Stopped,
        ] {
            let text = "check the marker and report back ".repeat(6);
            let review = PlanReview {
                plan: Some(text.clone()),
                path: None,
                decision,
            };
            let mut entries = Entries::default();
            replay(&review, None, &mut entries);
            for width in [80, 46] {
                let live = match review.decision {
                    PlanDecision::Approved { .. } => approved_rows(&text, None, width).rows,
                    _ => rejected_rows(&text, width),
                };
                assert_eq!(entries[0].rows(width), live);
                assert!(live.iter().all(|row| wrap::cells(row) <= width));
            }
        }
    }

    #[test]
    fn arrows_digits_scroll_and_feedback_behave_as_measured() {
        let mut tall = String::from("## Tall plan\n\n");
        for i in 1..=60 {
            tall.push_str(&format!("{i}. Step {i} of the tall plan.\n"));
        }
        let (mut dialog, rx, judgement) = sample_dialog(Some(&tall));
        let mut transcript = Entries::default();
        let rows = dialog.rows(120, 40);
        assert_eq!(rows.len(), 38);
        assert!(rows[28].ends_with('↓'));
        assert!(!rows[1].ends_with('↑'));
        // PageDown twice, PageUp once.
        assert!(!dialog.key(Key::PageDown, (120, 40), &judgement, &mut transcript));
        let rows = dialog.rows(120, 40);
        assert!(rows[1].starts_with("   7. Step 7 of the tall plan.") && rows[1].ends_with('↑'));
        assert!(
            rows[28].starts_with("   34. Step 34 of the tall plan.") && rows[28].ends_with('↓')
        );
        assert!(!dialog.key(Key::PageDown, (120, 40), &judgement, &mut transcript));
        assert!(!dialog.key(Key::PageUp, (120, 40), &judgement, &mut transcript));
        assert_eq!(dialog.rows(120, 40)[1], rows[1]);
        // Digit '3' with empty feedback focuses choice 3 instead of submitting.
        assert!(!dialog.key(Key::Char('3'), (120, 40), &judgement, &mut transcript));
        assert_eq!(dialog.cursor(120, 40), Some((34, 8)));
        // Typing on choice 3 updates cursor and ignores digits as shortcuts.
        assert!(!dialog.key(Key::Char('1'), (120, 40), &judgement, &mut transcript));
        assert_eq!(dialog.cursor(120, 40), Some((34, 9)));
        assert!(!dialog.key(Key::Backspace, (120, 40), &judgement, &mut transcript));
        dialog.paste("Add a test.".chars());
        assert_eq!(dialog.cursor(120, 40), Some((34, 19)));
        // Shift+Tab approves into acceptEdits with the typed feedback.
        assert!(dialog.key(Key::BackTab, (120, 40), &judgement, &mut transcript));
        assert_eq!(tools::judged(&judgement).shell_mode(), Mode::AcceptEdits);
        assert_eq!(
            rx.try_recv().unwrap(),
            Answer::PlanApproved {
                mode: Mode::AcceptEdits,
                feedback: Some("Add a test.".into())
            }
        );
    }

    #[test]
    fn empty_plan_renders_exit_plan_mode_and_switches_to_default() {
        let (mut dialog, rx, judgement) = sample_dialog(None);
        let mut transcript = Entries::default();
        let rows = dialog.rows(120, 40);
        assert_eq!(rows.len(), 9);
        assert_eq!(rows[3], "   Exit plan mode?");
        assert_eq!(rows[5], "   Ryuzi wants to exit plan mode");
        assert!(dialog.cursor(120, 40).is_none());
        assert!(dialog.key(Key::Enter, (120, 40), &judgement, &mut transcript));
        assert_eq!(tools::judged(&judgement).shell_mode(), Mode::Default);
        assert_eq!(
            rx.try_recv().unwrap(),
            Answer::PlanApproved {
                mode: Mode::Default,
                feedback: None
            }
        );
        assert_eq!(transcript, [Entry::Row("● Exited plan mode".into())]);
    }

    const TABLES: &str =
        include_str!("../../../../../../tests/fixtures/terminal/plan-table-120x40.json");

    /// The recorded plans with a table, each with its name.
    fn recorded_plans() -> Vec<(String, serde_json::Value)> {
        let recording: serde_json::Value = serde_json::from_str(TABLES).unwrap();
        let plans = recording["plans"].as_array().unwrap();
        plans
            .iter()
            .map(|plan| (plan["name"].as_str().unwrap().to_owned(), plan.clone()))
            .collect()
    }

    /// Recorded rows with this product's name, the editor of this machine and the plan file of
    /// [`sample_dialog`].
    fn as_drawn(recorded: &serde_json::Value) -> Vec<String> {
        let rows = recorded["rows"].as_array().unwrap().iter();
        rows.map(|row| {
            row.as_str()
                .unwrap()
                .replace("Claude", view::PRODUCT)
                .replace("Notepad", &editor_name())
                .replace("plan-it-{adj}-{noun}", "plan-the-marker-airy-alder")
                .replace(
                    r"~\profile\plans\",
                    if cfg!(windows) {
                        r"~\profile\plans\"
                    } else {
                        "~/profile/plans/"
                    },
                )
        })
        .collect()
    }

    fn trimmed_rows(rows: Vec<String>) -> Vec<String> {
        rows.iter().map(|row| row.trim_end().to_owned()).collect()
    }

    #[test]
    fn the_dialog_fits_a_plans_tables_as_recorded() {
        for (name, plan) in recorded_plans() {
            let (dialog, _rx, _) = sample_dialog(plan["plan"].as_str());
            let drawn = trimmed_rows(dialog.rows(120, 40));
            assert_eq!(drawn, as_drawn(&plan["dialog"]), "{name}: {drawn:#?}");
        }
    }

    #[test]
    fn the_keys_reach_the_last_row_of_a_plan_whose_tables_wrap() {
        let mut paged = 0;
        for (name, plan) in recorded_plans() {
            let (mut dialog, _rx, judgement) = sample_dialog(plan["plan"].as_str());
            for page in plan["pageDown"].as_array().into_iter().flatten() {
                assert!(!dialog.key(
                    Key::PageDown,
                    (120, 40),
                    &judgement,
                    &mut Entries::default()
                ));
                let drawn = trimmed_rows(dialog.rows(120, 40));
                assert_eq!(drawn, as_drawn(page), "{name}: {drawn:#?}");
                paged += 1;
            }
            for _ in 0..3 {
                dialog.key(
                    Key::PageDown,
                    (120, 40),
                    &judgement,
                    &mut Entries::default(),
                );
            }
            let rows = dialog.rows(120, 40);
            let last = "   After the table.";
            assert!(rows.iter().any(|row| row == last), "{name}: {rows:#?}");
            assert!(!rows.iter().any(|row| row.ends_with('↓')), "{name}");
        }
        assert_eq!(paged, 4);
    }

    /// A recorded box that its title made so wide, as wide as this product's title.
    fn boxed_under_the_title(rows: Vec<String>) -> Vec<String> {
        let recorded = wrap::cells("Rejected Claude's plan:");
        let titled = |row: &String| row.starts_with("     ╰") && wrap::cells(row) == 5 + recorded;
        if !rows.iter().any(titled) {
            return rows;
        }
        let title = wrap::cells(&format!("Rejected {}'s plan:", view::PRODUCT));
        let mut rows = rows.into_iter();
        let mut out: Vec<String> = rows.next().into_iter().collect();
        out.extend(rows.map(|row| {
            let mut cells: Vec<char> = row.chars().collect();
            cells.drain(4 + title..4 + recorded);
            cells.into_iter().collect()
        }));
        out
    }

    fn assert_answered(answer: &str, entry: impl Fn(String) -> Entry) {
        for (name, plan) in recorded_plans() {
            let mut recorded = as_drawn(&plan[answer]);
            if answer == "rejected" {
                recorded = boxed_under_the_title(recorded);
            }
            let drawn = trimmed_rows(entry(plan["plan"].as_str().unwrap().to_owned()).rows(120));
            // A plan taller than the screen is recorded from the screen's first row on.
            let hidden = match plan[answer]["tail"] == true {
                true => drawn.len().saturating_sub(recorded.len()),
                false => 0,
            };
            assert_eq!(drawn[hidden..], recorded[..], "{name}: {drawn:#?}");
        }
    }

    #[test]
    fn an_approved_plan_fits_its_tables_as_recorded() {
        assert_answered("approved", |text| Entry::ApprovedPlan {
            text,
            path: Some(
                r"~\profile\plans\plan-the-marker-airy-alder.md"
                    .replace('\\', std::path::MAIN_SEPARATOR_STR),
            ),
        });
    }

    #[test]
    fn a_rejected_plan_fits_its_tables_as_recorded() {
        assert_answered("rejected", |text| Entry::RejectedPlan {
            preceding: Vec::new(),
            text,
        });
    }

    /// Four cells less than the place a plan is drawn in, at another width too
    /// (chunk-jqy333nh.js, `Cr`).
    #[test]
    fn a_plans_tables_follow_the_screens_width() {
        let plan = format!("| a | b |\n|---|---|\n| 1 | {} |", "word ".repeat(40));
        let widest = |rows: Vec<String>, start: usize| {
            let rule = rows.iter().find(|row| row.contains('┌')).unwrap();
            wrap::cells(rule.trim_end_matches([' ', '│'])) - start
        };
        let (dialog, _rx, _) = sample_dialog(Some(&plan));
        assert_eq!(widest(dialog.rows(80, 40), 3), 72);
        assert_eq!(widest(approved_rows(&plan, None, 80).rows, 5), 71);
        assert_eq!(widest(rejected_rows(&plan, 80), 7), 67);
    }

    /// The recorded plans on narrower screens than the recorded one, down to the width of the
    /// rejected plan's title.
    #[test]
    fn no_row_of_a_plan_with_tables_runs_off_a_narrower_screen() {
        for (name, plan) in recorded_plans() {
            let text = plan["plan"].as_str().unwrap();
            let (dialog, _rx, _) = sample_dialog(Some(text));
            for width in [28, 40, 60, 80, 100, 119] {
                for rows in [
                    dialog.content(width).0,
                    approved_rows(text, None, width).rows,
                    rejected_rows(text, width),
                ] {
                    let off = rows.iter().find(|row| wrap::cells(row) > width);
                    assert_eq!(off, None, "{name} at {width}");
                }
            }
        }
    }
}
