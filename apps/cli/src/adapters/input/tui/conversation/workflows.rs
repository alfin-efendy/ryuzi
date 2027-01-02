//! The shell's view of the Session's workflow runs (F12 R66; ticket 53): each Workflow call's
//! row and what it says of its run, a row for each run under the composer, the waiting row of a
//! Turn whose runs are still to be told, and whose a question is
//! (fixtures/background/workflow-shell-120x40.json).

use super::super::glyphs::glyphs;
use super::workflow_review::one_line;
use super::*;
use crate::adapters::output::workflow::QuickJs;
use crate::application::tools::mcp_task::StoppedByPerson;
use crate::application::tools::workflow::{Launched, Resume, Seen, State, Watch, NOT_LAUNCHED};
use crate::application::workflow::validation::{self, Origin};
use crate::domain::orchestration::Switches;

#[cfg(test)]
mod tests;

/// How long a run's row stays under the composer after it ended, and a sub-agent's once it was
/// stopped (chunk-s8tbmrxs.js `yW`).
pub(super) const KEPT: Duration = Duration::from_secs(30);
/// What a call's row says of a run that left the list, or that an earlier process launched
/// (chunk-cjkrppb5.js).
const VIEW_RUNS: &str = "/workflows to view dynamic workflow runs";
const RUNNING: &str = "Running in background · /workflows to monitor and save";
/// What that row adds while no size guideline is configured (workflow-size-warning-120x40.json).
const DEFAULT_SIZE: &str = " · medium size (/config)";
/// What a large run's row under the composer ends with, and its shorter form (chunk-7efwbsvy.js
/// `Dat`, `Nat`, `Lat`), after the warning glyph.
const LARGE: [&str; 3] = [
    " Large workflow · /workflows to stop",
    " Large workflow",
    "",
];
const CANCELLED: &str = "Dynamic workflow cancelled";
/// The widest and the narrowest the column of the runs' names is (`qs`).
const NAMES: (usize, usize) = (4, 28);

/// The runs the Session's Turns launched that are still shown, in launch order.
#[derive(Default)]
pub(super) struct Workflows {
    /// Where the engine lists each run as it launches.
    launched: Launched,
    runs: Vec<Shown>,
    /// Every run this Session launched, in launch order, for /workflows: it stays there after
    /// its row left.
    session: Vec<Watch>,
    /// What a /workflows panel that was opened during a Turn left when it closed, and until when
    /// it stands.
    pub(super) notice: Option<(String, Instant)>,
    /// The prompts that resume paused runs, asked for while a Turn runs.
    pub(super) resuming: Vec<String>,
    /// The rows under the composer when the shell last looked.
    drawn: Vec<String>,
    /// The workflow switches of the Session.
    switches: Switches,
    /// The run whose row under the composer is selected, by its Task.
    focus: Option<String>,
}

#[cfg(test)]
impl Conversation {
    /// Lists `watch` as the engine lists a run it launches.
    pub(in super::super) fn list_run(&mut self, watch: Watch) {
        self.workflows.launched.lock().unwrap().push(watch);
        self.workflows.take_up();
    }
}

struct Shown {
    watch: Watch,
    /// Its end's notification went out.
    told: bool,
    /// The user cleared its row; an end not told yet still comes.
    cleared: bool,
}

impl Shown {
    /// Whether its end is still to be told.
    fn pending(&self) -> bool {
        !self.told && !matches!(self.watch.state(), State::Stopped | State::Paused)
    }

    /// When its row leaves: once it ended and its end was told, or a stop ended it. A stopped run's
    /// stays while its agents still end (chunk-s8tbmrxs.js `B`).
    fn leaves(&self) -> Option<Instant> {
        let done = self.told || self.watch.state() == State::Stopped;
        self.watch
            .ended_at()
            .filter(|_| done)
            .map(|ended| ended + KEPT)
    }
}

impl Workflows {
    /// Follows the runs the engine lists in `launched`.
    pub(super) fn follow(&mut self, launched: Launched, switches: Switches) {
        self.launched = launched;
        self.switches = switches;
    }

    /// Another Session is taken up: the runs that are over leave, and one that goes on stays,
    /// since its end and its agents' questions still come to the shell.
    pub(super) fn clear(&mut self) {
        self.runs.retain(Shown::pending);
        self.resuming.clear();
        self.forget_ended();
    }

    /// Takes the runs that ended off the list of /workflows, as another Session begins.
    pub(super) fn forget_ended(&mut self) {
        self.session.retain(|run| run.state() == State::Running);
    }

    /// The Session's runs as they stand, the last launched first; a resumed run stands in the
    /// place of the run it resumed.
    pub(super) fn seen(&self) -> Vec<Seen> {
        let mut seen: Vec<Seen> = Vec::new();
        for watch in self.session.iter().rev() {
            let run = watch.seen();
            if !seen.iter().any(|later| later.id == run.id) {
                seen.push(run);
            }
        }
        seen
    }

    /// The running workflows.
    pub(super) fn running(&self) -> impl Iterator<Item = &Watch> {
        let runs = self.runs.iter().map(|run| &run.watch);
        runs.filter(|watch| watch.state() == State::Running)
    }

    /// The runs that run, or ended with the Model not told of it yet.
    pub(super) fn untold(&self) -> impl Iterator<Item = &Watch> {
        let runs = self.runs.iter().filter(|run| run.pending());
        runs.map(|run| &run.watch)
    }

    /// Takes up the runs launched since it last looked. A run that resumes a paused one stands in
    /// its place, whose call then points at /workflows.
    pub(super) fn take_up(&mut self) {
        let mut launched = self.launched.lock().unwrap_or_else(|p| p.into_inner());
        for watch in launched.drain(..) {
            let paused = |run: &Shown| run.watch.state() == State::Paused;
            (self.runs).retain(|run| !paused(run) || run.watch.id() != watch.id());
            self.session.push(watch.clone());
            self.runs.push(Shown {
                watch,
                told: false,
                cleared: false,
            });
        }
    }

    /// The runs that have a row under the composer, in launch order: a paused one has none
    /// (fixtures/background/workflow-panel-actions-120x40.json, wa-view-pause).
    fn listed(&self) -> impl Iterator<Item = &Shown> {
        let listed = |run: &&Shown| !run.cleared && run.watch.state() != State::Paused;
        self.runs.iter().filter(listed)
    }

    /// Marks the end of the run of the Task `task` told.
    pub(super) fn told(&mut self, task: &str) {
        let run = self.runs.iter_mut().find(|run| run.watch.task == task);
        if let Some(run) = run {
            run.told = true;
        }
    }

    /// How many runs' ends are still to be told.
    pub(super) fn pending(&self) -> usize {
        self.runs.iter().filter(|run| run.pending()).count()
    }

    /// The name of the running run whose agent `id` is.
    pub(super) fn owner(&self, id: &str) -> Option<&str> {
        self.runs
            .iter()
            .filter(|run| run.watch.state() == State::Running)
            .find(|run| run.watch.owns(id))
            .map(|run| run.watch.name.as_str())
    }

    /// Where the selected row is among the rows.
    fn focused(&self) -> Option<usize> {
        let task = self.focus.as_ref()?;
        self.listed().position(|run| run.watch.task == *task)
    }

    /// Selects the row at `at` among the rows, or none where there is none.
    fn point(&mut self, at: Option<usize>) {
        let run = at.and_then(|at| self.listed().nth(at));
        self.focus = run.map(|run| run.watch.task.clone());
    }

    /// Once rows left: where the selected one, at `at`, is not among them anymore, the row that
    /// took its place is selected, the last one for the last, and none without a row
    /// (chunk-7efwbsvy.js, the effect that keeps `workflowFooterIndex` inside the list).
    fn keep_selected(&mut self, at: Option<usize>) {
        if self.focused().is_none() {
            let last = self.listed().count().checked_sub(1);
            self.point(at.zip(last).map(|(at, last)| at.min(last)));
        }
    }

    /// Selects the first row, or the row after the selected one, which the last row stays
    /// (fixtures/background/workflow-shell-120x40.json, t-two: down, down-2). Whether a row is
    /// selected.
    pub(super) fn select_next(&mut self) -> bool {
        let last = self.listed().count().checked_sub(1);
        let next = match (self.focused(), last) {
            (_, None) => return false,
            (None, Some(_)) => 0,
            (Some(at), Some(last)) => (at + 1).min(last),
        };
        self.point(Some(next));
        true
    }

    /// Selects the row before the selected one, or none from the first: the composer has the keys
    /// again.
    pub(super) fn select_previous(&mut self) {
        let before = self.focused().and_then(|at| at.checked_sub(1));
        self.point(before);
    }

    pub(super) fn unselect(&mut self) {
        self.focus = None;
    }

    /// The run whose row is selected.
    fn chosen(&self) -> Option<&Watch> {
        let at = self.focused()?;
        self.listed().nth(at).map(|run| &run.watch)
    }

    /// The ID of the run whose row is selected, as /workflows names it.
    pub(super) fn selected(&self) -> Option<String> {
        self.chosen().map(|watch| watch.seen().id)
    }

    /// Whether the run of the selected row runs.
    pub(super) fn selected_runs(&self) -> Option<bool> {
        self.chosen().map(|watch| watch.state() == State::Running)
    }

    /// x on the selected row (chunk-7efwbsvy.js `OCe`, which `footer:close` calls): a running run
    /// is stopped and keeps its row, and what the next prompt tells of it is given. A stopped one
    /// whose agents still end has them signalled again and keeps its row too. An ended run's row
    /// is cleared.
    pub(super) fn close_selected(&mut self) -> Option<StoppedByPerson> {
        let at = self.focused()?;
        let task = self.listed().nth(at)?.watch.task.clone();
        let run = self.runs.iter_mut().find(|run| run.watch.task == task)?;
        if run.watch.state() == State::Running {
            return run.watch.stop_by_person();
        }
        if !run.watch.stop_again() {
            run.cleared = true;
            self.keep_selected(Some(at));
        }
        None
    }

    /// The last launched run of the Session with the ID `id`.
    fn of(&self, id: &str) -> Option<&Watch> {
        self.session.iter().rev().find(|watch| watch.id() == id)
    }

    /// x on the run `id` in /workflows: the stop of its row.
    pub(super) fn stop(&self, id: &str) -> Option<StoppedByPerson> {
        self.of(id)?.stop_by_person()
    }

    /// p on the running run `id` in /workflows, whose row under the composer leaves.
    pub(super) fn pause(&mut self, id: &str) -> Option<StoppedByPerson> {
        let at = self.focused();
        let paused = self.of(id)?.pause_by_person();
        self.keep_selected(at);
        paused
    }

    /// r on the running agent `agent` of the run `id` in /workflows.
    pub(super) fn restart_agent(&self, id: &str, agent: &str) {
        if let Some(run) = self.of(id) {
            run.restart_agent(agent);
        }
    }

    /// x on the running agent `agent` of the run `id` in /workflows, which goes on.
    pub(super) fn skip_agent(&self, id: &str, agent: &str) {
        if let Some(run) = self.of(id) {
            run.skip_agent(agent);
        }
    }

    /// p on the paused run `id` in /workflows.
    pub(super) fn resume(&self, id: &str) -> Option<Resume> {
        self.of(id)?.resume_by_person()
    }

    /// Stops the run that the Workflow call `call` launched, if it runs: what the next prompt
    /// tells of it.
    pub(super) fn stop_launched_by(&mut self, call: &str) -> Option<StoppedByPerson> {
        self.take_up();
        let runs = self.runs.iter().map(|run| &run.watch);
        (runs.filter(|watch| watch.launched_by(call))).find_map(Watch::stop_by_person)
    }

    /// Whether the run that the Workflow call `call` launched, or an agent of it, still runs.
    pub(super) fn goes_on(&self, call: &str) -> bool {
        let mut runs = self.runs.iter().map(|run| &run.watch);
        runs.any(|watch| watch.launched_by(call) && !watch.exited())
    }

    /// A row for each run on a screen `width` columns wide: the pointer on the selected one, its
    /// name, padded so that the bars align, then what [`progress`] shows of it, with a warning
    /// while a running run is large for a Session of `model`.
    pub(super) fn rows(&self, width: usize, model: &str) -> Vec<String> {
        let names: Vec<String> = self.listed().map(|run| one_line(&run.watch.name)).collect();
        let widest = names.iter().map(|name| wrap::cells(name)).max();
        let column = widest.unwrap_or_default().clamp(NAMES.0, NAMES.1);
        let focused = self.focused();
        self.listed()
            .zip(&names)
            .enumerate()
            .map(|(at, (run, name))| {
                let (done, total, tokens) = run.watch.counts();
                let name = view::cut(name, column);
                let pad = " ".repeat(column.saturating_sub(wrap::cells(&name)));
                // The pointer and circle before the name, the gap after it and the margin.
                let room = width.saturating_sub(4 + column + 2 + 4);
                let large = run.watch.state() == State::Running
                    && (self.switches).large(model, (total, run.watch.started(), tokens));
                let status = progress((done, total, tokens), run.watch.took(), room, large);
                let pointer = if focused == Some(at) {
                    glyphs().pointer
                } else {
                    " "
                };
                let row = format!("{pointer} {} {name}{pad}  {status}", glyphs().circle);
                row.trim_end().to_owned()
            })
            .collect()
    }

    /// Brings `transcript` up to the runs: a call's rows follow its run while it is listed, and
    /// a run leaves the list [`KEPT`] after its end. Whether anything shown changed.
    pub(super) fn refresh(&mut self, now: Instant, transcript: &mut Entries) -> bool {
        self.take_up();
        if self.runs.is_empty() && self.drawn.is_empty() {
            return false;
        }
        let at = self.focused();
        self.runs
            .retain(|run| !run.watch.exited() || run.leaves().is_none_or(|leaves| now < leaves));
        self.keep_selected(at);
        let changed = |(at, entry): (usize, &Entry)| {
            let Entry::Workflow {
                task: Some(task),
                result,
                ..
            } = entry
            else {
                return None;
            };
            // A paused run's call says what it said while it ran, until the run is resumed.
            let shown = |run: &&Shown| !run.cleared && run.watch.task == *task;
            let run = self.runs.iter().find(shown);
            let row = run.map_or_else(
                || VIEW_RUNS.to_owned(),
                |run| status(&run.watch, self.switches.size.is_none()),
            );
            (result.first() != Some(&row)).then_some((at, row))
        };
        let called: Vec<_> = transcript.iter().enumerate().filter_map(changed).collect();
        let mut changed = !called.is_empty();
        for (at, row) in called {
            if let Entry::Workflow { result, .. } = &mut transcript[at] {
                *result = vec![row];
            }
        }
        let rows = self.rows(usize::MAX, "");
        changed |= rows != self.drawn;
        self.drawn = rows;
        changed
    }

    /// When a row next leaves the list, or is looked at again for its run's agents to have ended.
    pub(super) fn deadline(&self, now: Instant) -> Option<Instant> {
        let next = |run: &Shown| match run.watch.exited() {
            true => run.leaves(),
            false => run.leaves().map(|leaves| leaves.max(now + POLL)),
        };
        self.runs.iter().filter_map(next).min()
    }
}

/// What a run's row shows after its name, in `room` cells: a bar of its agents that completed,
/// then their count, its time and their tokens. What does not fit is left out, the count first,
/// then the bar narrows (chunk-7efwbsvy.js `Jat`). The warning of a `large` run shortens before
/// the tokens do, and leaves last.
fn progress(
    (done, total, tokens): (usize, usize, u64),
    time: Duration,
    room: usize,
    large: bool,
) -> String {
    let of = (total > 0).then(|| format!("{done}/{total}"));
    let time = Some(elapsed(time));
    let long = (tokens > 0).then(|| format!("↓ {} tokens", thousands(tokens)));
    let short = (tokens > 0).then(|| format!("↓ {}", thousands(tokens)));
    let plain = [
        (20, [&of, &time, &long]),
        (20, [&None, &time, &long]),
        (20, [&None, &time, &short]),
        (20, [&None, &None, &short]),
        (12, [&None, &None, &short]),
        (8, [&None, &None, &short]),
        (8, [&None, &None, &None]),
    ];
    let warning = |form: usize| Some(format!("{}{}", glyphs().warning, LARGE[form]));
    let [full, named, bare] = [warning(0), warning(1), warning(2)];
    let warned = [
        (20, [&of, &time, &long], &full),
        (20, [&of, &time, &long], &named),
        (20, [&None, &time, &long], &named),
        (20, [&None, &time, &long], &bare),
        (20, [&None, &time, &short], &bare),
        (20, [&None, &None, &short], &bare),
        (12, [&None, &None, &short], &bare),
        (8, [&None, &None, &short], &bare),
        (8, [&None, &None, &None], &bare),
    ];
    let none = None;
    let choices: Vec<_> = match large {
        true => warned.into_iter().chain([(8, [&None; 3], &none)]).collect(),
        false => (plain.into_iter())
            .map(|(bar, parts)| (bar, parts, &none))
            .collect(),
    };
    let fitted = |(bar, parts, warning): &(usize, [&Option<String>; 3], &Option<String>)| {
        let parts: Vec<&str> = (parts.iter().copied().chain([*warning]))
            .filter_map(|part| part.as_deref())
            .collect();
        let text = parts.join(" · ");
        let gap = if text.is_empty() { 0 } else { 2 };
        (*bar + gap + wrap::cells(&text) <= room).then_some((*bar, text))
    };
    let (bar, text) = choices
        .iter()
        .find_map(fitted)
        .unwrap_or_else(|| (8, String::new()));
    let filled = (done * bar).checked_div(total).unwrap_or(0).min(bar);
    format!("{}{}  {text}", "▰".repeat(filled), "▱".repeat(bar - filled))
}

/// What a run's time shows in its row under the composer (chunk-k1v8mcjf.js `OYt`).
pub(super) fn elapsed(time: Duration) -> String {
    let seconds = time.as_secs();
    let minutes = seconds / 60;
    let hours = minutes / 60;
    match seconds {
        ..60 => format!("{seconds}s"),
        60..3_600 => format!("{minutes}m{:02}s", seconds % 60),
        3_600..86_400 => format!("{hours}h{:02}m", minutes % 60),
        _ => format!("{}d{:02}h", hours / 24, hours % 24),
    }
}

/// A token count as a run's rows show it: from 1,000, in thousands with one decimal
/// (chunk-k1v8mcjf.js `Ff`).
pub(super) fn thousands(count: u64) -> String {
    let mut unit = 1_000;
    for suffix in ['k', 'm', 'b', 't'] {
        if count < 1_000 {
            break;
        }
        let tenths = (count.saturating_mul(10) + unit / 2) / unit;
        if tenths < 10_000 {
            return format!("{}.{}{suffix}", tenths / 10, tenths % 10);
        }
        unit *= 1_000;
    }
    count.to_string()
}

/// What a call's row says of its run (chunk-cjkrppb5.js `renderToolResultMessage`).
fn status(watch: &Watch, default_size: bool) -> String {
    let (glyph, word) = match watch.state() {
        State::Running | State::Paused => {
            let size = if default_size { DEFAULT_SIZE } else { "" };
            return format!("{RUNNING}{size}");
        }
        State::Completed => (glyphs().tick, "Completed"),
        State::Failed => (glyphs().cross, "Failed"),
        State::Stopped => (glyphs().cross, "Stopped"),
    };
    let (_, agents, tokens) = watch.counts();
    let mut row = format!("{glyph} {word} in {}", duration(watch.took()));
    if agents > 0 {
        let noun = if agents == 1 { "agent" } else { "agents" };
        row.push_str(&format!(" · {agents} {noun}"));
    }
    if tokens > 0 {
        let tokens = thousands(tokens).replace(".0", "");
        row.push_str(&format!(" · {tokens} tokens"));
    }
    row
}

/// A Workflow call's row, compact and as the detailed transcript shows it (chunk-8d7sd4x9.js
/// `renderToolUseMessage`).
pub(super) fn titles(call: &ToolUse) -> (String, String) {
    let text = |key: &str| call.text(key).filter(|text| !text.is_empty());
    let script = text("script");
    let full = |text: &str| web_permission_text(text, true).into_owned();
    let (compact, detail) = if let Some(path) = text("scriptPath") {
        let path = one_line(path);
        let file = path.rsplit(['/', '\\']).next().unwrap_or(&path).to_owned();
        match script {
            None => (file, path),
            Some(script) => (
                format!("{file} · {}", summary(script)),
                format!("{path}\n{}", full(script)),
            ),
        }
    } else if let Some(name) = text("name") {
        let named = format!("dynamic workflow: {}", one_line(name));
        match script {
            None => (named.clone(), named),
            Some(script) => (
                format!("{named} · {}", summary(script)),
                format!("{named}\n{}", full(script)),
            ),
        }
    } else {
        let script = script.unwrap_or_default();
        (summary(script), full(script))
    };
    (
        format!("Workflow({compact})"),
        format!("Workflow({detail})"),
    )
}

/// A script in a row: its `meta` description when it compiles, or else its first line that is
/// not blank, cut at 80 characters, with how many more lines it has (chunk-8d7sd4x9.js `O`).
fn summary(script: &str) -> String {
    if let Ok(read) = validation::validate(script, Origin::Stored, &QuickJs::default()) {
        return one_line(&read.meta.description);
    }
    let first = script.split('\n').find(|line| !line.trim().is_empty());
    let first = first.map_or_else(|| script.chars().take(40).collect(), str::to_owned);
    let mut first = web_permission_text(&first, false).into_owned();
    if first.encode_utf16().count() > 80 || wrap::cells(&first) > 80 {
        first = view::cut(&first, 80);
    }
    match script.matches('\n').count() {
        0 => first,
        1 => format!("{first} … +1 line"),
        more => format!("{first} … +{more} lines"),
    }
}

/// The row under a call whose script did not compile: the failure after the line of `content`
/// that says so.
fn uncompiled(content: &str) -> Vec<String> {
    let failure = content.split_once('\n').map_or(content, |(_, rest)| rest);
    let failure = web_permission_text(failure, true);
    vec![format!("{} {failure}", glyphs().cross)]
}

/// The row under a call that was refused with `content`.
fn refused(content: &str) -> Vec<String> {
    let message = content
        .strip_prefix("<tool_use_error>")
        .and_then(|text| text.strip_suffix("</tool_use_error>"))
        .unwrap_or(content);
    vec![format!("Error: {}", web_permission_text(message, true))]
}

/// The rows a Workflow call leaves in the transcript once it was answered with `report`: its
/// title and, under it, what follows the run it launched, or why it launched none. The records of a
/// reopened Session say that it ran, whether it `failed`, and nothing of the run, which is not
/// listed.
pub(super) fn entry(
    (title, detail): (String, String),
    report: &Report,
    content: &str,
    failed: bool,
) -> Entry {
    let (task, result) = match report {
        Report::Workflow { record, .. } if record.get("error").is_none() => {
            match record["taskId"].as_str() {
                Some(task) => (Some(task.to_owned()), vec![RUNNING.to_owned()]),
                // A script file that turned out to be no script.
                None => (None, refused(content)),
            }
        }
        Report::Workflow { .. } => (None, uncompiled(content)),
        Report::Rejected | Report::Declined => (None, vec![CANCELLED.to_owned()]),
        Report::Denied | Report::Refused => (None, refused(content)),
        _ if !failed => (None, vec![VIEW_RUNS.to_owned()]),
        _ if content.starts_with(NOT_LAUNCHED) => (None, uncompiled(content)),
        _ => (None, refused(content)),
    };
    Entry::Workflow {
        title,
        detail,
        task,
        result,
    }
}

/// The row of a run's end that `summary` tells, a failure's lines joined.
pub(super) fn end_row(summary: &str) -> String {
    format!("● {}", one_line(summary))
}

/// The row of a Turn that ended while `agents` background sub-agents run or `workflows` runs are
/// still to be told (chunk-d6s07s7y.js).
pub(super) fn waiting_row(agents: usize, workflows: usize) -> Option<String> {
    let counted = |count: usize, noun: &str| {
        let plural = if count == 1 { "" } else { "s" };
        (count > 0).then(|| format!("{count} {noun}{plural}"))
    };
    let waited: Vec<String> = [
        counted(agents, "background agent"),
        counted(workflows, "dynamic workflow"),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!waited.is_empty()).then(|| format!("✻ Waiting for {} to finish", waited.join(" and ")))
}
