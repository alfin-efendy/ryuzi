//! The agent view: `agents` on a terminal (chunk-6cmfpxzf.js `ie`, chunk-d49htyb6.js). It lists
//! the profile's background Sessions by section and hands a typed prompt to the background service
//! as a new Session in the view's Workspace, through the launch request of `--bg` (ADR 0089), as
//! fixtures/background/agent-view-dispatch-120x40.json and agents-filters-120x40.json record. Its
//! options reach each Session it dispatches, and its footer names them
//! (agent-view-options-120x40.json). Up and Down choose a heading or a Session, and Enter hides
//! the heading's rows or attaches this Client to the Session, which gives it back to the view
//! when it is left or ends (agent-view-open-120x40.json). Space takes a reply to the selected
//! Session ([`reply`]) and Ctrl+X removes it ([`removal`]); the keys of the view's other actions
//! (F02) are not built.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::building::confirm_bypass;
use super::conversation::{spinner_frame, SPIN};
use super::dialogs::{self, Dialog};
use super::draft::Draft;
use super::joined::draw_frame;
use super::keys::{Input, Key};
use super::shell::backend;
use super::terminal::{self, Console, Event};
use super::view::{self, COMMAND, CTRL_C_HINT, LOGO, PRODUCT, VERSION};
use super::{
    cli, printable, process, profile, wrap, Ending, Line, Paragraph, Terminal, EXIT_WINDOW,
};
use crate::adapters::input::cli::view_options::ViewOptions;
use crate::adapters::output::{catalog, daemon, history, safe_mode, settings};
use crate::domain::background::{self, shown as plain, started_in, Launch, Source};
use crate::domain::permission::{self, Mode};
use crate::domain::removal::Consent;

mod removal;
mod reply;

/// The composer's placeholder.
const PLACEHOLDER: &str = "describe a task for a new session";
/// What the empty view says below its sections, with Ryuzi's name (ADR 0003).
const INTRODUCTION: &str = "A different way to work with Ryuzi: hand off a bigger task than you would chat through, and Ryuzi organizes it in the sections above so you know when it needs you.";
/// What the view says above its sections while it stands in for the shell a person left, before
/// what becomes of that shell's Session as the view exits (agent-view-actions-120x40.json, `idle`).
const MOVED: &str = "Your session moved to the background · enter opens it · esc returns to it · ctrl+c twice exits and";
/// The name of that Session while nothing names it (`empty`).
const CURRENT: &str = "current session";
/// How often the list is read again, so that ages and states move on.
const REFRESH: Duration = Duration::from_secs(1);

/// The sections of the list, in their order (chunk-d49htyb6.js `Qd`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Section {
    NeedsInput,
    Working,
    Completed,
}

impl Section {
    const ALL: [Section; 3] = [Section::NeedsInput, Section::Working, Section::Completed];

    fn title(self) -> &'static str {
        match self {
            Section::NeedsInput => "Needs input",
            Section::Working => "Working",
            Section::Completed => "Completed",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Section::NeedsInput => "Sessions that have a question or need your decision land here",
            Section::Working => {
                "Sessions at work, even after you exit. New ones default to a git worktree"
            }
            Section::Completed => "Finished sessions wait here for you to review",
        }
    }
}

/// What tells a Session from the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Known {
    /// Its name, or the prompt it was started with.
    Named,
    /// Neither.
    Unnamed,
    /// Neither, and it waits for its first prompt ([`background::unstarted`]).
    Unstarted,
}

/// One listed Session: its job's short id, its name, what it is known by, its section, whether a
/// Turn runs, whether a permission question waits for an answer, whether it was started in the
/// view's Workspace, its job's detail, what its job waits for and what it delivered, when its job
/// was made, once it ended, when, and what its section sorts by, the latest first.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    short: String,
    name: String,
    known: Known,
    section: Section,
    busy: bool,
    asks: bool,
    here: bool,
    detail: String,
    needs: Option<String>,
    result: Option<String>,
    created: u64,
    ended: Option<u64>,
    order: u64,
}

/// A prompt stands in for a missing label (chunk-d49htyb6.js `on`).
fn prompt_name(prompt: &str) -> String {
    let mut words = prompt.split_whitespace();
    let mut label = words.by_ref().take(3).collect::<Vec<_>>().join(" ");
    if words.next().is_some() {
        label.push('…');
    }
    view::cut(&label, 25)
}

impl Row {
    /// The row of a listed Session `entry` (`agents --json --all`) and its job's record `job`,
    /// taken for one of another Workspace.
    fn of(entry: &Value, job: &Value) -> Row {
        // An idle Session launched without a prompt is blocked in the JSON listing,
        // but has no question for the user (chunk-d49htyb6.js `oi`). One a shell handed over
        // waits for that user (slash-background-120x40.json, `idle`).
        let idle = job["interactiveLineage"] != true
            && job["state"] == "working"
            && job["tempo"] == "blocked"
            && entry["status"] != "waiting"
            && matches!(
                job["needs"].as_str(),
                None | Some("" | "send a prompt to start")
            );
        let section = match entry["state"].as_str() {
            Some("blocked") if idle => Section::Working,
            Some("blocked") => Section::NeedsInput,
            Some("working") => Section::Working,
            _ => Section::Completed,
        };
        let busy = match entry["status"].as_str() {
            Some(status) => status == "busy",
            None => job["tempo"] == "active",
        };
        let created = job["createdAt"].as_u64().unwrap_or_default();
        let (ended, order) = if section == Section::Completed {
            let first = job["firstTerminalAt"]
                .as_u64()
                .or(job["updatedAt"].as_u64());
            (first, job["lastTerminalAt"].as_u64().or(first))
        } else {
            (None, job["updatedAt"].as_u64())
        };
        let given = |key: &str| job[key].as_str().is_some_and(|text| !text.is_empty());
        let known = match () {
            _ if background::unstarted(job) => Known::Unstarted,
            _ if ["name", "displayIntent", "intent"].into_iter().any(given) => Known::Named,
            _ => Known::Unnamed,
        };
        // One that waits for its first prompt shows its folder (agent-view-actions-120x40.json,
        // `shell-empty`).
        let folder = (section == Section::NeedsInput && known == Known::Unstarted)
            .then(|| Path::new(job["cwd"].as_str()?).file_name()?.to_str())
            .flatten();
        let name = if let Some(name) = job["name"].as_str().filter(|s| !s.is_empty()) {
            plain(name)
        } else {
            let prompt = job["displayIntent"].as_str().or(job["intent"].as_str());
            let name = prompt_name(&plain(
                prompt.or(entry["name"].as_str()).unwrap_or_default(),
            ));
            if !name.is_empty() {
                name
            } else if job["template"] == "bg" && job["state"] == "working" {
                "new session".to_owned()
            } else {
                plain(job["template"].as_str().unwrap_or_default())
            }
        };
        let told = |text: &Value| text.as_str().map(plain).filter(|text| !text.is_empty());
        Row {
            needs: told(&job["needs"]).filter(|_| section != Section::Completed),
            result: told(&job["output"]["result"]),
            short: entry["id"].as_str().unwrap_or_default().to_owned(),
            name,
            known,
            section,
            busy,
            asks: entry["waitingFor"] == "permission prompt",
            here: false,
            detail: plain(folder.or(job["detail"].as_str()).unwrap_or_default()),
            created,
            ended,
            order: order.unwrap_or(created),
        }
    }

    /// The mark before the name: a stopped or finished Session's dot, a running Turn's star or
    /// an idle Session's (agents-filters-120x40.json, agent-view-dispatch-120x40.json).
    fn glyph(&self, frame: char) -> char {
        match (self.section, self.busy) {
            (Section::Completed, _) => '∙',
            (_, true) => frame,
            (_, false) => '✻',
        }
    }

    /// The row while its Session opens (agent-view-open-120x40.json, `opening`).
    fn opening(&self) -> Row {
        Row {
            section: Section::Working,
            busy: true,
            detail: "opening… · esc to cancel".into(),
            ..self.clone()
        }
    }

    /// How long the Session has been, until it ended.
    fn age(&self, now: u64) -> String {
        lasting(self.ended.unwrap_or(now).saturating_sub(self.created))
    }
}

/// `ms` milliseconds in their largest unit. After the first minute the reference carries a rounded
/// 60 s into the next minute before taking it (chunk-k1v8mcjf.js `Mn`).
fn lasting(ms: u64) -> String {
    let seconds = if ms < 60_000 {
        ms
    } else {
        ms.saturating_add(500)
    } / 1000;
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3600 => format!("{}m", seconds / 60),
        3600..86400 => format!("{}h", seconds / 3600),
        _ => format!("{}d", seconds / 86400),
    }
}

/// What the cursor rests on: a section's heading or a Session.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Selected {
    Heading(Section),
    Job(String),
}

/// What the hint row says for a while.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Notice {
    None,
    /// The first Ctrl+C; a second within [`EXIT_WINDOW`] exits.
    Exit(Instant),
    /// The first Escape with a draft; a second within [`EXIT_WINDOW`] clears it.
    Clear(Instant),
    /// The draft was cleared; Ctrl+Y puts it back.
    Cleared,
    /// What came of the last prompt or of opening a Session, until the next key.
    Said(String),
    /// The Session opened last ended: its job then, null once it is removed. Until the next key.
    Ended(Value),
}

/// What Enter asks for.
#[derive(Debug, PartialEq, Eq)]
enum Entered {
    Nothing,
    /// To open the Session of this short id.
    Open(String),
    /// To dispatch the prompt of this draft.
    Dispatch(Draft),
    /// To give the Session of this short id this reply.
    Reply(String, String),
    /// To ask this of the service.
    Ask(removal::Asked),
}

/// What a dispatch that fails puts back.
struct Launched {
    /// The composer as it was sent.
    draft: Draft,
    /// What was selected then.
    selected: Option<Selected>,
}

/// The view's state.
struct AgentView {
    /// The options the view names and its Sessions start with.
    options: ViewOptions,
    opened: Instant,
    reduced_motion: bool,
    /// The Model, effort and Workspace new Sessions start with, as row 2 names them.
    new_sessions: String,
    rows: Vec<Row>,
    /// The running Sessions a `--cwd` filter leaves out of the list.
    elsewhere: usize,
    /// Sessions dispatched from here that the list does not hold yet.
    pending: Vec<Row>,
    /// The dispatches the service has not answered, by their Sessions' short ids.
    launched: BTreeMap<String, Launched>,
    selected: Option<Selected>,
    /// Where the selection stood in [`AgentView::places`].
    at: usize,
    /// The sections whose rows are hidden.
    collapsed: BTreeSet<Section>,
    /// The Session the service wakes for this Client, until it is attached or given up.
    opening: Option<String>,
    /// The Session opened last, or the one an attached Client came from with `/background`:
    /// Enter on its row returns.
    from: Option<String>,
    /// The Session of the shell that became this view, which Escape returns to.
    origin: Option<String>,
    /// Whether that Session was opened from here, and so runs on after the view.
    stays: bool,
    draft: Draft,
    cleared: Option<String>,
    notice: Notice,
    /// What the notice was before a [`Notice::Said`] that came by itself took its place.
    covered: Notice,
    removals: removal::Removals,
    replies: reply::Replies,
    /// How many of the stops, removals and replies asked for have no answer yet.
    unanswered: usize,
    /// Since its person left it, the view waits for the answers still to come: when it took the
    /// last one.
    leaving: Option<Instant>,
    /// What is told of the answers it took since, once it has ended.
    told: Vec<String>,
}

impl AgentView {
    fn new(new_sessions: String) -> AgentView {
        AgentView {
            options: ViewOptions::default(),
            opened: Instant::now(),
            reduced_motion: false,
            new_sessions,
            rows: Vec::new(),
            elsewhere: 0,
            pending: Vec::new(),
            launched: BTreeMap::new(),
            selected: None,
            at: 0,
            collapsed: BTreeSet::new(),
            opening: None,
            from: None,
            origin: None,
            stays: false,
            draft: Draft::default(),
            cleared: None,
            notice: Notice::None,
            covered: Notice::None,
            removals: removal::Removals::default(),
            replies: reply::Replies::default(),
            unanswered: 0,
            leaving: None,
            told: Vec::new(),
        }
    }

    /// Every row the list shows: the listed ones and those dispatched but not listed yet.
    fn listed(&self) -> Vec<&Row> {
        let listed = |short: &str| self.rows.iter().any(|row| row.short == short);
        (self.rows.iter())
            .chain(self.pending.iter().filter(|row| !listed(&row.short)))
            .collect()
    }

    /// Takes the list `rows` read now; the pending rows it holds are pending no more.
    fn update(&mut self, mut rows: Vec<Row>) {
        self.removals.apply(&mut rows);
        self.replies.apply(&mut rows);
        self.pending
            .retain(|pending| !rows.iter().any(|row| row.short == pending.short));
        // `rm` ends a Session before it removes it.
        let gone = !(rows.iter()).any(|row| Some(&row.short) == self.from.as_ref());
        if gone && matches!(self.notice, Notice::Ended(_)) {
            self.notice = Notice::Ended(Value::Null);
        }
        self.rows = rows;
        self.settle();
    }

    /// The rows of `section` in the order they show: the latest first by what it sorts by, then
    /// the newest.
    fn members(&self, section: Section) -> Vec<&Row> {
        let mut members: Vec<&Row> = (self.listed().into_iter())
            .filter(|row| self.removals.place(row) == section)
            .collect();
        members.sort_by_key(|row| std::cmp::Reverse((row.order, row.created)));
        members
    }

    /// Whether the Session opened last is the only one: the view then keeps the form of the empty
    /// one, its row among the described sections (agent-view-open-120x40.json, `alone`).
    fn alone(&self) -> bool {
        let rows = self.listed();
        rows.len() == 1 && self.from.as_ref() == Some(&rows[0].short) && self.draft.is_empty()
    }

    /// The places the selection can rest on, from the top: each heading and the rows that show
    /// below it, or only the row of the one Session among the described sections.
    fn places(&self) -> Vec<Selected> {
        let alone = self.alone();
        let mut places = Vec::new();
        for section in Section::ALL {
            let members = self.members(section);
            if !alone && !members.is_empty() {
                places.push(Selected::Heading(section));
            }
            if alone || !self.collapsed.contains(&section) {
                places.extend(members.iter().map(|row| Selected::Job(row.short.clone())));
            }
        }
        places
    }

    /// The selection: the one chosen, while it is there, or else what took its place, or the
    /// last place. Before any choice it is the first Session, when that one was started in the
    /// view's Workspace, or else the first heading (agents-filters-120x40.json, `agents-all` and
    /// `agents-cwd`).
    fn selection(&self) -> Option<Selected> {
        let places = self.places();
        let at = match &self.selected {
            Some(selected) if places.contains(selected) => return Some(selected.clone()),
            Some(_) => self.at,
            None => {
                let mut rows = Section::ALL.into_iter().flat_map(|of| self.members(of));
                usize::from(rows.next().is_some_and(|row| row.here))
            }
        };
        places.get(at).or(places.last()).cloned()
    }

    /// Makes the selection that shows the one chosen, so that it stays when the list changes.
    fn settle(&mut self) {
        let selected = self.selection();
        let places = self.places();
        let at = (places.iter()).position(|place| Some(place) == selected.as_ref());
        self.at = at.unwrap_or_default();
        self.selected = selected;
    }

    /// Moves the selection to the place below, or above, round either end. A draft holds it.
    fn step(&mut self, down: bool) {
        let places = self.places();
        if !self.draft.is_empty() || places.is_empty() {
            return;
        }
        self.notice = Notice::None;
        self.settle();
        let by = if down { 1 } else { places.len() - 1 };
        self.at = (self.at + by) % places.len();
        self.selected = places.get(self.at).cloned();
    }

    /// Takes Enter: a draft is a prompt to dispatch; without one a heading hides its rows or
    /// shows them again, and a Session opens once the service has it.
    fn enter(&mut self) -> Entered {
        self.notice = Notice::None;
        if let Some(entered) = self.reply() {
            return entered;
        }
        if !self.draft.is_empty() {
            if self.draft.text().trim().is_empty() {
                return Entered::Nothing;
            }
            return Entered::Dispatch(std::mem::take(&mut self.draft));
        }
        match self.selection() {
            Some(Selected::Heading(section)) => {
                if !self.collapsed.remove(&section) {
                    self.collapsed.insert(section);
                }
                self.settle();
                Entered::Nothing
            }
            Some(Selected::Job(short)) => self.open(short),
            None => Entered::Nothing,
        }
    }

    /// Opens the Session `short`, once the list holds it.
    fn open(&mut self, short: String) -> Entered {
        if !self.rows.iter().any(|row| row.short == short) {
            return Entered::Nothing;
        }
        self.opening = Some(short.clone());
        Entered::Open(short)
    }

    /// Shows `said`, what came by itself of something asked for before: a first Ctrl+C or Escape
    /// still counts.
    fn say(&mut self, said: String) {
        let before = std::mem::replace(&mut self.notice, Notice::Said(said));
        if !matches!(before, Notice::Said(_)) {
            self.covered = before;
        }
    }

    /// The notice the last key left.
    fn pressed(&self) -> &Notice {
        match self.notice {
            Notice::Said(_) => &self.covered,
            _ => &self.notice,
        }
    }

    /// Takes Ctrl+C; whether it is the second within the exit window. As in the shell, presses are
    /// paired by when they arrived, not by when the view, which reads files between two frames,
    /// takes them up.
    fn second_ctrl_c(&mut self, console: &Console) -> bool {
        let read = console.last_read;
        if matches!(self.pressed(), Notice::Exit(since) if read < *since + EXIT_WINDOW) {
            return true;
        }
        self.notice = Notice::Exit(read);
        false
    }

    /// Takes Escape with a draft: the second within the exit window clears it.
    fn escape_draft(&mut self, console: &Console) {
        let read = console.last_read;
        self.notice = match self.pressed() {
            Notice::Clear(since) if read < *since + EXIT_WINDOW => {
                self.cleared = Some(self.draft.text());
                self.draft.clear();
                Notice::Cleared
            }
            _ => Notice::Clear(read),
        };
    }

    /// Takes Escape without a draft: back to the Session of the shell that became this view,
    /// while it is there. None leaves the view.
    fn escape(&mut self) -> Option<Entered> {
        let origin = self.origin.clone()?;
        self.notice = Notice::None;
        self.listed().iter().find(|row| row.short == origin)?;
        Some(self.open(origin))
    }

    /// Whether `input` is for the view. While a Session opens, Escape and Ctrl+C give that up, an
    /// arrow gives it up and moves on, and other input is dropped (agent-view-open-120x40.json,
    /// `opening`; Escape and the dropped input from chunk-d49htyb6.js).
    fn takes(&mut self, input: &Input) -> bool {
        if self.opening.is_none() {
            return true;
        }
        let moves = matches!(input, Input::Key(Key::Up | Key::Down)) && self.places().len() > 1;
        if moves || matches!(input, Input::Key(Key::CtrlC | Key::Esc)) {
            self.opening = None;
        }
        moves
    }

    /// Takes the answer whether the service runs the Session `short`: whether to attach to it,
    /// which is not so once its opening was given up.
    fn ready(&mut self, short: &str, ready: Result<(), String>) -> bool {
        if self.opening.as_deref() != Some(short) {
            return false;
        }
        match ready {
            Ok(()) => true,
            Err(why) => {
                self.opening = None;
                self.say(why);
                false
            }
        }
    }

    /// Selects `row`, dispatched from here with `draft`, which shows until the list holds it.
    fn dispatched(&mut self, row: Row, draft: Draft) {
        let selected = (self.selected).replace(Selected::Job(row.short.clone()));
        let launched = Launched { draft, selected };
        self.launched.insert(row.short.clone(), launched);
        self.pending.push(row);
        self.settle();
    }

    /// Takes the view back from the Session `short`, opened from here, with what it says of it.
    fn returned(&mut self, short: &str, notice: Notice) {
        self.opening = None;
        self.stays |= self.origin.as_deref() == Some(short);
        self.from = Some(short.to_owned());
        self.selected = Some(Selected::Job(short.to_owned()));
        self.notice = notice;
    }

    /// The count row beside the logo (chunk-d49htyb6.js).
    fn counts(&self) -> String {
        let rows = self.listed();
        let count = |section| rows.iter().filter(|row| row.section == section).count();
        let parts: Vec<String> = [
            (count(Section::NeedsInput), "awaiting input"),
            (count(Section::Working), "working"),
            (count(Section::Completed), "completed"),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, what)| format!("{count} {what}"))
        .collect();
        match parts.is_empty() {
            true => "nothing running".into(),
            false => parts.join(" · "),
        }
    }

    /// The Session of the shell that became this view, when it ends with it: one that still waits
    /// for its first prompt and was not opened since (agent-view-actions-120x40.json,
    /// `shell-ends`).
    fn ends(&self) -> Option<&str> {
        let origin = self.origin.as_deref().filter(|_| !self.stays)?;
        let mut rows = self.rows.iter();
        rows.any(|row| row.short == origin && row.known == Known::Unstarted)
            .then_some(origin)
    }

    /// What the row above the sections says of the Session of the shell that became this view.
    fn moved(&self) -> String {
        let fate = match self.ends() {
            Some(_) => "ends it",
            None => "it keeps running",
        };
        format!("{MOVED} {fate}")
    }

    /// The name `row` shows.
    fn name<'a>(&self, row: &'a Row) -> &'a str {
        match self.origin.as_ref() == Some(&row.short) && row.known != Known::Named {
            true => CURRENT,
            false => &row.name,
        }
    }

    /// The Sessions that keep running after the view exits, those a filter leaves out included
    /// (agents-filters-120x40.json, `agents-cwd` `exit-1`).
    fn running(&self) -> usize {
        let ends = self.ends();
        (self.listed().iter())
            .filter(|row| row.section != Section::Completed && ends != Some(&row.short))
            .count()
            + self.elsewhere
    }

    /// An acknowledged job is now read from the list, which may filter it out. A failed one puts
    /// its draft back with what was selected, and closes the box of a reply, unless something else
    /// was typed since or another dispatch is on its way (chunk-d49htyb6.js). A reply being typed
    /// keeps its box, where the reference's next keys go on in the draft that came back.
    fn answer(&mut self, short: &str, failure: Option<String>) {
        let replying = self.replying().map(|row| row.short.clone());
        self.pending.retain(|row| row.short != short);
        let launched = self.launched.remove(short);
        let Some(reason) = failure else { return };
        if replying.as_deref() == Some(short) {
            self.replies.close();
        }
        let free = self.draft.is_empty() && self.pending.is_empty();
        if let Some(launched) = launched.filter(|_| free) {
            self.draft = launched.draft;
            if !replying.is_some_and(|on| on != short && self.replies.typed(&on)) {
                self.selected = launched.selected;
                self.replies.close();
            }
        }
        self.settle();
        self.say(reason);
    }

    /// Takes `answer`; the Session to attach to, once the service runs it.
    fn take(&mut self, answer: Answer) -> Option<String> {
        match answer {
            Answer::Dispatched(short, failure) => self.answer(&short, failure),
            Answer::Ready(short, ready) => {
                return self.ready(&short, ready).then_some(short);
            }
            Answer::Stopped(short, failure) => self.stop_answered(&short, failure),
            Answer::Replied(short, failure) => self.replied(&short, failure),
            Answer::Removed(short, consent, removed) => self.removed(&short, &consent, *removed),
        }
        None
    }

    /// Wake for the next frame or a hint's expiry without polling an expired hint.
    fn deadline(&self, now: Instant, refresh: Instant) -> Instant {
        let mut deadline = refresh;
        if !self.reduced_motion
            && (self.opening.is_some()
                || (self.listed().iter()).any(|row| row.busy && row.section != Section::Completed))
        {
            let elapsed = now.saturating_duration_since(self.opened);
            let into_frame = elapsed.as_millis() % SPIN.as_millis();
            deadline = deadline.min(now + SPIN - Duration::from_millis(into_frame as u64));
        }
        if let Some(until) = self.removals.deadline() {
            deadline = deadline.min(until);
        }
        if let Notice::Exit(since) | Notice::Clear(since) = self.notice {
            if since + EXIT_WINDOW > now {
                deadline = deadline.min(since + EXIT_WINDOW);
            }
        }
        deadline
    }

    /// The hint row's text in `width` cells: what the options name before the view's own keys.
    fn hint(&self, now: Instant, width: usize) -> String {
        let cut = |text: &str| view::cut(text, width.saturating_sub(2));
        let keys = |keys: &str| {
            let mut named = named(&self.options);
            if named.is_empty() {
                return keys.to_owned();
            }
            named.push(keys.to_owned());
            cut(&named.join(" · "))
        };
        if self.leaving.is_some() {
            return cut(self.waits());
        }
        let replying = self.replying();
        if let Some(asks) = self.removals.hint().filter(|_| replying.is_none()) {
            return asks.to_owned();
        }
        match &self.notice {
            Notice::Exit(since) if now < *since + EXIT_WINDOW => {
                let running = self.running();
                let agents = if running == 1 { "agent" } else { "agents" };
                match running {
                    0 => CTRL_C_HINT.into(),
                    _ => format!("{CTRL_C_HINT} · {running} {agents} will keep running"),
                }
            }
            Notice::Clear(since) if now < *since + EXIT_WINDOW => "esc again to clear".into(),
            Notice::Cleared => "Cleared · ctrl+y to restore".into(),
            Notice::Said(said) => cut(said),
            Notice::Ended(job) => {
                let from = self.from.clone().map(Selected::Job);
                cut(&ended(job, self.selection() == from))
            }
            _ if replying.is_some() => {
                cut(&replying.map_or_else(String::new, |row| self.reply_hint(row)))
            }
            _ if !self.draft.is_empty() => {
                keys("enter to create · esc×2 to clear · ctrl+f to find")
            }
            _ => {
                match self.selection() {
                    None => keys("? for shortcuts"),
                    Some(Selected::Heading(section)) => {
                        let enter = match self.collapsed.contains(&section) {
                            true => "expand",
                            false => "collapse",
                        };
                        keys(&format!(
                            "enter to {enter} · ctrl+x to remove all · ? for shortcuts"
                        ))
                    }
                    Some(Selected::Job(short)) => {
                        let rows = self.listed();
                        let row = rows.iter().find(|row| row.short == short);
                        // fixtures/background/slash-background-120x40.json, `idle`.
                        let enter = match () {
                            _ if self.from.as_ref() == Some(&short) => "return",
                            _ if row.is_some_and(|row| row.section == Section::Completed) => {
                                "resume"
                            }
                            _ => "open",
                        };
                        let space = match row.is_some_and(|row| row.asks) {
                            true => "see more",
                            false => "reply",
                        };
                        keys(&format!(
                            "enter to {enter} · space to {space} · ctrl+x to remove · ? for shortcuts"
                        ))
                    }
                }
            }
        }
    }
}

/// The console title: the Sessions that wait for their person before the view's name
/// (chunk-d49htyb6.js `sp`).
fn title(view: &AgentView) -> String {
    let rows = view.listed();
    let waiting = (rows.iter())
        .filter(|row| row.section == Section::NeedsInput)
        .count();
    match waiting {
        0 => format!("{COMMAND} agents"),
        _ => format!("{waiting} awaiting input · {COMMAND} agents"),
    }
}

/// The view's screen of `width` by `height` cells at `now` (milliseconds since the epoch for the
/// ages, an instant for the notices), one string per row without trailing spaces.
fn screen(view: &AgentView, width: usize, height: usize, now: u64, at: Instant) -> Vec<String> {
    let mut rows = vec![String::new(); height];
    let mut put = |index: usize, text: String| {
        if let Some(row) = rows.get_mut(index) {
            *row = printable::line(text).trim_end().to_owned();
        }
    };
    put(1, format!("{} {PRODUCT} v{VERSION}", LOGO[0]));
    put(
        2,
        format!("{} New sessions: {}", LOGO[1], view.new_sessions),
    );
    put(3, format!("{} {}", LOGO[2], view.counts()));
    // The body runs from row 5, or below the row on the shell's Session, to the blank row above
    // the composer's first rule or the box of a reply.
    let foot = height.saturating_sub(1);
    let room = foot.saturating_sub(7);
    let replying = (view.replying()).map(|row| view.reply_box(row, width, room, now));
    let below = foot.saturating_sub(replying.as_ref().map_or(3, Vec::len));
    let end = below.saturating_sub(1);
    let mut top = 5;
    if view.origin.is_some() {
        put(
            top,
            format!("  {}", view::cut(&view.moved(), width.saturating_sub(4))),
        );
        top += 2;
    }
    let listed = view.listed();
    // The sections with their descriptions and the introduction, while there is little to list.
    let guide = view.draft.is_empty() && (listed.is_empty() || view.alone());
    let selection = view.selection();
    let marks = view.draft.is_empty() || replying.is_some();
    let mark = |selected: bool| match selected && marks {
        true => "❯ ",
        false => "  ",
    };
    let names = (listed.iter()).map(|row| wrap::cells(view.name(row))).max();
    let names = names.unwrap_or_default().max(12).min(40.max(width / 3));
    let frame = spinner_frame(
        at.saturating_duration_since(view.opened),
        view.reduced_motion,
    );
    let mut body = Vec::new();
    let mut marked = 0;
    for section in Section::ALL {
        let members = view.members(section);
        if members.is_empty() && !guide {
            continue;
        }
        if !body.is_empty() {
            body.push(String::new());
        }
        let heading = selection == Some(Selected::Heading(section));
        if heading {
            marked = body.len();
        }
        let hidden = !guide && view.collapsed.contains(&section);
        let count = match hidden {
            true => format!(" {}", members.len()),
            false => String::new(),
        };
        body.push(format!("{}{}{count}", mark(heading), section.title()));
        if guide {
            body.push(format!("  {}", section.description()));
        }
        for row in members.into_iter().filter(|_| !hidden) {
            let selected = selection == Some(Selected::Job(row.short.clone()));
            if selected {
                marked = body.len();
            }
            let changed = match view.opening.as_ref() == Some(&row.short) {
                true => Some(row.opening()),
                false => (view.removals.said(row)).map(|detail| Row {
                    detail,
                    ..row.clone()
                }),
            };
            let row = changed.as_ref().unwrap_or(row);
            let name = view.name(row);
            body.push(entry(row, name, mark(selected), names, width, now, frame));
        }
    }
    if guide {
        let introduction = wrap::words(INTRODUCTION, width.saturating_sub(4));
        let first = end.saturating_sub(introduction.len());
        if first >= top + body.len() {
            for (offset, line) in introduction.into_iter().enumerate() {
                put(first + offset, format!("  {line}"));
            }
        }
    }
    // A list longer than the screen moves up as far as the selected row needs.
    let room = end.saturating_sub(top);
    let above = (marked + 1).saturating_sub(room);
    for (offset, line) in body.into_iter().skip(above).enumerate().take(room) {
        put(top + offset, line);
    }
    let composer = replying.unwrap_or_else(|| {
        let rule = "─".repeat(width);
        let draft = match view.draft.is_empty() {
            true => PLACEHOLDER.to_owned(),
            false => view.draft.text(),
        };
        vec![rule.clone(), format!("❯ {draft}"), rule]
    });
    for (offset, line) in composer.into_iter().enumerate() {
        put(below + offset, line);
    }
    put(foot, format!("  {}", view.hint(at, width)));
    rows
}

/// A Session's row: the selection mark, its glyph, its `name` padded to `names` cells and its
/// detail, with its age at the right edge of `width` (agents-filters-120x40.json); a detail too
/// long for the row is cut with an ellipsis (agent-view-open-120x40.json, `given-up`).
fn entry(
    row: &Row,
    name: &str,
    mark: &str,
    names: usize,
    width: usize,
    now: u64,
    frame: char,
) -> String {
    let age = row.age(now);
    let names = names.min(width.saturating_sub(6 + age.len()));
    if names == 0 {
        // Even an ellipsis would push the age past the edge. Keep as much of
        // the single-cell prefix as fits before it.
        return format!("{mark}{}   ", row.glyph(frame))
            .chars()
            .take(width.saturating_sub(age.len()))
            .chain(age.chars())
            .take(width)
            .collect();
    }
    let name = view::cut(name, names);
    let padding = " ".repeat(names.saturating_sub(wrap::cells(&name)));
    let left = format!("{mark}{} {name}{padding}  ", row.glyph(frame));
    let room = width.saturating_sub(wrap::cells(&left) + age.len());
    let detail = if room > 2 {
        view::cut(&row.detail, room - 2)
    } else {
        String::new()
    };
    let gap = room.saturating_sub(wrap::cells(&detail));
    format!("{left}{detail}{}{age}", " ".repeat(gap))
}

/// The options the footer names before its hint, in the reference's order (chunk-d49htyb6.js
/// `Bi`): the permission mode, or without one that bypass is available, the agent, the Model as
/// written and the effort.
fn named(options: &ViewOptions) -> Vec<String> {
    let mode = match options.mode.unwrap_or_default() {
        Mode::Default => options.allow_bypass.then_some("⏵⏵ bypass available"),
        Mode::AcceptEdits => Some("⏵⏵ accept edits"),
        Mode::Plan => Some("⏸ plan mode"),
        Mode::DontAsk => Some("⏵⏵ don't ask"),
        Mode::BypassPermissions => Some("⏵⏵ bypass permissions"),
    };
    let agent = (options.agent.as_ref()).map(|agent| format!("@{}", plain(agent)));
    let model = options.model.as_deref().map(plain);
    [
        mode.map(str::to_owned),
        agent,
        model,
        options.effort.clone(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// `agents` on a terminal: the view of the profile's Sessions under `cwd`, dispatching with
/// `options`, until two Ctrl+C or an Escape with an empty composer end it with status 0.
pub fn open(cwd: Option<String>, options: ViewOptions) -> ExitCode {
    show(cwd, None, false, options)
}

/// The view an attached Client of the Session `short` goes to with `/background`, that Session
/// selected (fixtures/background/slash-background-120x40.json, `idle`). The Client is the view's
/// from then on (agent-view-open-120x40.json, `attached`).
pub fn from_session(short: &str) -> ExitCode {
    show(None, Some(short), false, ViewOptions::default())
}

/// The view a shell becomes when its person leaves it with Left, its Session `short` selected
/// (agent-view-actions-120x40.json, `idle`).
pub(super) fn from_shell(short: &str) -> ExitCode {
    show(None, Some(short), true, ViewOptions::default())
}

/// Shows the view and attaches this Client to each Session it opens, until the view ends. The
/// Session `from` was open before it, in this process's shell with `shell`.
fn show(
    cwd: Option<String>,
    from: Option<&str>,
    shell: bool,
    mut options: ViewOptions,
) -> ExitCode {
    let (Some(profile), Ok(workspace)) = (daemon::Profile::current(), env::current_dir()) else {
        return cli::unsupported();
    };
    if safe_mode::on() {
        options.dispatch_in_safe_mode();
    }
    let filter = cwd.map(|cwd| workspace.join(cwd));
    let user_file = settings::user_settings_file();
    let (settings, stored) = settings::tool_settings(&workspace, user_file.as_deref());
    let sources: Vec<_> = (settings.sources.iter())
        .map(|(source, rules)| (*source, rules))
        .collect();
    // chunk-6g6dmv9p.js `applyBypassPolicyGate`: said before the view opens, with no warning.
    let bypass = options.allow_bypass || options.mode == Some(Mode::BypassPermissions);
    if bypass && launch_of(&options).bypass_disabled(&sources) {
        cli::report("Bypass permissions mode was disabled by settings");
        options.without_bypass();
    }
    let ended = Console::open().and_then(|mut console| {
        let consented = consent(&mut console, &sources, stored, &mut options);
        if !matches!(consented, Ok(None)) {
            console.close(&[], false)?;
            return consented.map(|ending| ending.map_or(0, |ending| ending.code));
        }
        let mut view = AgentView::new(new_sessions(&workspace, &options));
        view.options = options;
        view.reduced_motion = settings::reduced_motion(&workspace);
        if let Some(short) = from {
            view.returned(short, Notice::None);
            view.origin = shell.then(|| short.to_owned());
        }
        let dispatches = mpsc::channel();
        loop {
            let ran = run(
                &mut console,
                &profile,
                &workspace,
                filter.as_deref(),
                &mut view,
                &dispatches,
            );
            console.close(&[], false)?;
            let Some(short) = ran? else {
                // What was answered just as its person left at once.
                while let Ok(answer) = dispatches.1.try_recv() {
                    view.tell(answer, Instant::now());
                }
                for told in view.left() {
                    cli::report(told);
                }
                if let Some(short) = view.ends() {
                    let job = daemon::job(&profile, short);
                    if job.is_some_and(|job| background::unstarted(&job)) {
                        daemon::remove(&profile, short, &Consent::default());
                    }
                }
                return Ok(0);
            };
            // The console's reader leaves its input to the Client of the Session.
            drop(console);
            view.returned(&short, visit(&profile, &short));
            console = Console::open()?;
        }
    });
    match ended {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            cli::report(format_args!("{COMMAND}: {error}"));
            ExitCode::FAILURE
        }
    }
}

/// Attaches this Client to the Session `short` until it is left or ends, and what the view then
/// says.
fn visit(profile: &daemon::Profile, short: &str) -> Notice {
    use daemon::Attached;
    match daemon::attach(profile, short, super::takes_colours()) {
        Attached::Detached | Attached::Left => Notice::None,
        Attached::Replaced(notice) => Notice::Said(notice),
        Attached::Ended | Attached::NoSession => {
            Notice::Ended(daemon::job(profile, short).unwrap_or_default())
        }
        Attached::Failed(reason) => Notice::Said(format!("Couldn't attach to {short} — {reason}")),
    }
}

/// What the view says of the Session it opened once that one ended, whose job is `job` then
/// (chunk-yw9syv6a.js `Gr`). Of one that was given up it says what its process printed, if
/// anything (agent-view-open-120x40.json, `given-up`). Enter resumes one only while it is
/// `selected`.
fn ended(job: &Value, selected: bool) -> String {
    if job.is_null() {
        return "That session was removed".into();
    }
    match job["state"].as_str() {
        Some("failed") => {
            let detail = plain(job["detail"].as_str().unwrap_or_default());
            let printed = (detail.split_once(" before init — ")).map_or(&*detail, |(_, text)| text);
            let why = (printed.strip_prefix("Error:")).map_or(printed, str::trim_start);
            let said = [why, &*detail, "it crashed repeatedly"];
            let why = said.into_iter().find(|why| !why.is_empty());
            format!("Session can't start — {}", why.unwrap_or_default())
        }
        Some("stopped") => "That session was stopped".into(),
        _ if selected => "That session exited. Press Enter to resume it".into(),
        _ => "That session exited".into(),
    }
}

/// The bypass options of `options` as a launch's.
fn launch_of(options: &ViewOptions) -> permission::Launch {
    permission::Launch {
        mode: options.mode,
        allow_skip: options.allow_bypass,
        disable_bypass: options.disable_bypass,
        ..Default::default()
    }
}

/// Before the view opens with a bypass option, asks for the consent a launch needs for it, as the
/// shell does (agent-view-options-120x40.json, `bypass` and `allow-bypass`), unless `stored` has
/// it, and then names the mode the settings `sources` give in place of an inherited one. How the
/// launch ends when consent is declined.
fn consent(
    console: &mut Console,
    sources: &[(permission::Source, &permission::SourceSettings)],
    stored: settings::BypassConsent<'_>,
    options: &mut ViewOptions,
) -> io::Result<Option<Ending>> {
    let consented =
        matches!(&stored, settings::BypassConsent::File(file) if settings::bypass_consent(file));
    if options.allow_bypass || options.mode == Some(Mode::BypassPermissions) {
        let ask = || dialogs::ask(console, &Dialog::Bypass);
        if let Err(ending) = confirm_bypass(&mut launch_of(options), sources, stored, ask)? {
            return Ok(Some(ending));
        }
    }
    options.settle_inherited(sources, consented || options.allow_bypass);
    Ok(None)
}

/// The Model and effort a new Session starts with, those `options` name or else as the shell
/// would select them here, and the Workspace, for row 2. The Model's id is shown unchanged
/// (ADR 0001).
fn new_sessions(workspace: &Path, options: &ViewOptions) -> String {
    let mut parts = Vec::new();
    let named = |level: Option<String>| {
        let level = options.effort.clone().or(level);
        level.map(|level| format!("{level} effort"))
    };
    if let Some(selected) = options.model.clone().or_else(crate::configured_model) {
        // The Providers connect as a launch's do, without a request (ADR 0021), so that a
        // Model's id resolves to its Provider and its effort.
        let mut chat = crate::access_chat();
        chat.login_all();
        match chat.resolve(&selected) {
            Ok(model) => {
                parts.push(model.id.clone());
                let level = catalog::Effort::user().level(&model.provider, &model.id);
                parts.extend(named(level.ok().flatten()));
            }
            Err(_) => {
                parts.push(plain(&selected));
                parts.extend(named(None));
            }
        }
    } else {
        parts.extend(named(None));
    }
    parts.push(view::shown_workspace(
        workspace,
        profile::home_dir().as_deref(),
    ));
    parts.join(" · ")
}

/// What a thread of the view answers about the Session of a short id.
enum Answer {
    /// It was dispatched, or why it was not.
    Dispatched(String, Option<String>),
    /// The service runs it, or why it does not.
    Ready(String, Result<(), String>),
    /// It is stopped, or why that is not known.
    Stopped(String, Option<String>),
    /// It has its person's reply, or why it does not.
    Replied(String, Option<String>),
    /// What came of its removal with these consents.
    Removed(String, Consent, Box<daemon::Rm>),
}

/// Shows `view` until it ends, or until it opens a Session: that one's short id, once the
/// service runs it.
fn run(
    console: &mut Console,
    profile: &daemon::Profile,
    workspace: &Path,
    filter: Option<&Path>,
    view: &mut AgentView,
    (sender, answers): &(mpsc::Sender<Answer>, mpsc::Receiver<Answer>),
) -> io::Result<Option<String>> {
    console.enter_alternate()?;
    let mut titled = String::new();
    let mut terminal = Terminal::new(backend())?;
    let mut refreshed: Option<Instant> = None;
    loop {
        let now = Instant::now();
        while let Ok(answer) = answers.try_recv() {
            refreshed = None;
            if view.leaving.is_some() {
                view.tell(answer, now);
            } else if let Some(short) = view.take(answer) {
                return Ok(Some(short));
            }
        }
        if view.gone(now) {
            return Ok(None);
        }
        view.expire(now);
        if refreshed.is_none_or(|at| now >= at + REFRESH) {
            let rows = |filter| -> Vec<Row> {
                let sessions = daemon::sessions(profile, filter);
                sessions
                    .iter()
                    .map(|(entry, job)| Row {
                        here: started_in(job, &workspace.to_string_lossy()),
                        ..Row::of(entry, job)
                    })
                    .collect()
            };
            let listed = rows(filter);
            view.elsewhere = match filter {
                Some(_) => (rows(None).iter())
                    .filter(|row| row.section != Section::Completed)
                    .filter(|row| !listed.iter().any(|kept| kept.short == row.short))
                    .count(),
                None => 0,
            };
            view.update(listed);
            refreshed = Some(now);
        }
        let at_ms = process::now_ms();
        let named = title(view);
        if named != titled {
            terminal::write(&terminal::title(&named))?;
            titled = named;
        }
        draw_frame(&mut terminal, |frame| {
            let area = frame.area();
            let rows = screen(view, area.width.into(), area.height.into(), at_ms, now);
            let lines: Vec<Line> = rows.into_iter().map(Line::raw).collect();
            frame.render_widget(Paragraph::new(lines), area);
        })?;
        let deadline = view.deadline(now, refreshed.map_or(now, |at| at + REFRESH));
        let Some(Event::Input(input)) = console.next(Some(deadline))? else {
            continue;
        };
        if view.leaving.is_some() {
            // The second press leaves at once.
            if matches!(input, Input::Key(Key::CtrlC | Key::Esc)) {
                return Ok(None);
            }
            continue;
        }
        if !view.takes(&input) {
            continue;
        }
        let now = Instant::now();
        view.expire(now);
        if view.gives_up(&input) || view.replies_take(&input) {
            continue;
        }
        match input {
            input if removal::pressed(&input) => {
                for asked in view.ctrl_x(now, process::now_ms()) {
                    removal::ask(profile, asked, sender, console.waker());
                }
            }
            Input::Key(Key::CtrlC) => {
                if view.second_ctrl_c(console) {
                    view.leaving = Some(now);
                }
            }
            Input::Key(Key::Esc) if view.draft.is_empty() => match view.escape() {
                Some(Entered::Open(short)) => wake(profile, short, sender, console.waker()),
                Some(_) => {}
                None => view.leaving = Some(now),
            },
            Input::Key(Key::Esc) => view.escape_draft(console),
            Input::Key(Key::CtrlY) if view.draft.is_empty() && view.cleared.is_some() => {
                let text = view.cleared.take().unwrap_or_default();
                view.draft.set(&text, true);
                view.notice = Notice::None;
            }
            Input::Key(Key::Enter) => match view.enter() {
                Entered::Nothing => {}
                Entered::Open(short) => wake(profile, short, sender, console.waker()),
                Entered::Dispatch(draft) => {
                    let prompt = draft.text().trim().to_owned();
                    let options = view.options.words.clone();
                    let row = dispatch(workspace, prompt, options, sender, console.waker());
                    view.dispatched(row, draft);
                }
                Entered::Reply(short, text) => {
                    reply::send(profile, short, text, sender, console.waker());
                }
                Entered::Ask(asked) => removal::ask(profile, asked, sender, console.waker()),
            },
            Input::Key(key @ (Key::Up | Key::Down)) => view.step(key == Key::Down),
            Input::Key(Key::Backspace) => {
                view.notice = Notice::None;
                view.draft.backspace();
            }
            Input::Key(Key::Char(c)) => {
                view.notice = Notice::None;
                view.draft.insert(&c.to_string());
            }
            Input::Paste(text) => {
                view.notice = Notice::None;
                view.draft.insert(&text);
            }
            Input::Key(_) => {}
        }
    }
}

/// Has the service run the Session `short`, starting one when none does, on a thread of its own,
/// which answers on `answers` and wakes the console.
fn wake(
    profile: &daemon::Profile,
    short: String,
    answers: &mpsc::Sender<Answer>,
    done: impl Fn() + Send + 'static,
) {
    let (profile, answers) = (profile.clone(), answers.clone());
    thread::spawn(move || {
        let ready = cli::background::ready(&profile, &short);
        let _ = answers.send(Answer::Ready(short, ready));
        done();
    });
}

/// Hands `prompt` to the profile's service as a new Session in `workspace`, started with
/// `options`, on a thread of its own, which answers on `answers` and wakes the console; the row it
/// shows until it is listed.
fn dispatch(
    workspace: &Path,
    prompt: String,
    options: Vec<String>,
    answers: &mpsc::Sender<Answer>,
    wake: impl Fn() + Send + 'static,
) -> Row {
    let launch = Launch {
        session_id: history::new_session_id(),
        workspace: workspace.to_string_lossy().into_owned(),
        prompt: Some(prompt.clone()),
        options,
        created_at: process::now_ms(),
        source: Source::View,
        resumed: None,
        handed: None,
        carried: None,
    };
    let row = Row {
        short: launch.short().to_owned(),
        name: prompt_name(&plain(&prompt)),
        known: Known::Named,
        section: Section::Working,
        busy: true,
        asks: false,
        here: true,
        detail: plain(&prompt),
        needs: None,
        result: None,
        created: launch.created_at,
        ended: None,
        order: launch.created_at,
    };
    let answers = answers.clone();
    let workspace: PathBuf = workspace.to_path_buf();
    thread::spawn(move || {
        let short = launch.short().to_owned();
        let failure = hand_over(&workspace, &launch).err();
        let _ = answers.send(Answer::Dispatched(short, failure));
        wake();
    });
    row
}

/// Starts the profile's service when none runs and hands it `launch`; why not, in Ryuzi's words.
pub(super) fn hand_over(workspace: &Path, launch: &Launch) -> Result<daemon::Accepted, String> {
    if !crate::workspace_trusted() {
        return Err(format!(
            "Workspace not trusted. Run `{COMMAND}` in {} once and accept the trust prompt, then retry.",
            workspace.display()
        ));
    }
    let profile = daemon::Profile::current().ok_or("no profile folder")?;
    cli::background::start_service(&profile, workspace, || {})
        .and_then(|()| daemon::dispatch(&profile, launch))
        .map_err(cli::background::failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPATCH: &str =
        include_str!("../../../../../../tests/fixtures/background/agent-view-dispatch-120x40.json");
    const FILTERS: &str =
        include_str!("../../../../../../tests/fixtures/background/agents-filters-120x40.json");
    const OPEN: &str =
        include_str!("../../../../../../tests/fixtures/background/agent-view-open-120x40.json");
    const OPTIONS: &str =
        include_str!("../../../../../../tests/fixtures/background/agent-view-options-120x40.json");
    /// What the tests' new Sessions start with, in place of the recording's `Opus 5.5 · medium
    /// effort · ~\ws` (ADR 0001: the Model's id unchanged).
    const NEW_SESSIONS: &str = r"claude-opus-5-5 · medium effort · ~\ws";
    const ACTIONS: &str =
        include_str!("../../../../../../tests/fixtures/background/agent-view-actions-120x40.json");
    const LEAVING: &str =
        include_str!("../../../../../../tests/fixtures/background/agent-view-leaving-120x40.json");

    fn fixture(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    /// A recorded row with Ryuzi's identity (ADR 0001, ADR 0003): the logo, product and version
    /// in rows 1-3, the Model's id in row 2 and Ryuzi's name in the introduction, which wraps
    /// again at its width.
    fn ryuzi(index: usize, row: &str) -> String {
        if row.starts_with("{rule") {
            return "─".repeat(120);
        }
        match index {
            1 => format!("{} {PRODUCT} v{VERSION}", LOGO[0]),
            2 => format!("{} New sessions: {NEW_SESSIONS}", LOGO[1]),
            3 => format!("{} {}", LOGO[2], row.chars().skip(11).collect::<String>()),
            _ => row.replace("Claude", PRODUCT),
        }
    }

    /// The recorded screens of one launch, each step's rows applied over the step before it.
    fn screens(launch: &Value) -> Vec<(String, Vec<String>)> {
        let mut rows = vec![String::new(); 40];
        let mut screens = Vec::new();
        for step in launch["steps"].as_array().unwrap() {
            for (index, row) in step["rows"].as_object().unwrap() {
                let index: usize = index.parse().unwrap();
                rows[index] = ryuzi(index, row.as_str().unwrap());
            }
            screens.push((step["label"].as_str().unwrap().to_owned(), rows.clone()));
        }
        screens
    }

    fn recorded(launch: &Value, label: &str) -> Vec<String> {
        let screens = screens(launch);
        let (_, rows) = screens.iter().find(|(name, _)| name == label).unwrap();
        rows.clone()
    }

    fn assert_rows(got: &[String], want: &[String]) {
        for (index, (got, want)) in got.iter().zip(want).enumerate() {
            assert_eq!(got, want, "row {index}");
        }
        assert_eq!(got.len(), want.len());
    }

    pub(super) fn shown(view: &AgentView, now: u64, at: Instant) -> Vec<String> {
        screen(view, 120, 40, now, at)
    }

    pub(super) fn view() -> AgentView {
        AgentView::new(NEW_SESSIONS.into())
    }

    /// The view's rows go to a Paragraph, whose backend prints a control character as it is.
    #[test]
    fn no_control_character_reaches_the_view() {
        let mut view = AgentView::new("m\x1b]52;c;cnl1emk=\x07 \u{202e}ws".into());
        view.notice = Notice::Said("no\x1b[7Copen".into());
        let rows = shown(&view, 0, Instant::now());
        assert_eq!(
            rows[2],
            format!("{} New sessions: m \u{fffd}ws", LOGO[1]),
            "{rows:#?}"
        );
        assert!(rows.iter().any(|row| row.contains("noopen")), "{rows:#?}");
        assert!(!rows.concat().contains(char::is_control), "{rows:#?}");
    }

    /// AC2, `empty-view` and `after-remove` of both launches: the sections with their
    /// descriptions, the introduction wrapped above the composer and its placeholder.
    #[test]
    fn the_empty_view_shows_the_sections_the_introduction_and_the_placeholder() {
        let fixture = fixture(DISPATCH);
        let at = Instant::now();
        for launch in fixture["launches"].as_array().unwrap() {
            let want = recorded(launch, "empty-view");
            assert_rows(&shown(&view(), 0, at), &want);
            assert_eq!(recorded(launch, "after-remove"), want);
        }
    }

    /// AC2, `composer`, `draft`, `draft-esc-1` and `draft-esc-2`: a draft hides the empty view's
    /// sections and names its keys; the first Escape names the second, which clears it.
    #[test]
    fn a_draft_hides_the_empty_sections_and_two_escapes_clear_it() {
        let fixture = fixture(DISPATCH);
        let launch = &fixture["launches"][1];
        let at = Instant::now();
        let mut view = view();
        view.draft.insert("AVD_ESC_DRAFT");
        assert_rows(&shown(&view, 0, at), &recorded(launch, "draft"));
        view.notice = Notice::Clear(at);
        assert_rows(&shown(&view, 0, at), &recorded(launch, "draft-esc-1"));
        view.draft.clear();
        view.notice = Notice::Cleared;
        assert_rows(&shown(&view, 0, at), &recorded(launch, "draft-esc-2"));
        view.notice = Notice::None;
        view.draft.insert("AVD_ESC_PROMPT");
        assert_rows(&shown(&view, 0, at), &recorded(launch, "composer"));
        // The Escape's window has passed: the draft's own hint comes back.
        view.notice = Notice::Clear(at);
        let later = shown(&view, 0, at + EXIT_WINDOW);
        assert_eq!(
            later[39],
            "  enter to create · esc×2 to clear · ctrl+f to find"
        );
    }

    /// agent-view-options-120x40.json: the footer names the permission mode or that bypass is
    /// available, the agent, the Model and the effort before its own hint, in the empty view,
    /// with a draft and with a Session selected, and is cut at the width. The launches whose
    /// option Ryuzi's shell does not take yet are refused instead (view_options).
    #[test]
    fn the_footer_names_the_options_before_its_hint() {
        let fixture = fixture(OPTIONS);
        let run = crate::adapters::input::cli::view_options::tests::Run::new("footer");
        let at = Instant::now();
        let mut compared = 0;
        for launch in fixture["launches"].as_array().unwrap() {
            let label = launch["label"].as_str().unwrap();
            if ["settings", "setting-sources", "restricted"].contains(&label) {
                continue;
            }
            let given: Vec<&str> = (launch["argv"].as_array().unwrap().iter().skip(1))
                .map(|word| word.as_str().unwrap())
                .collect();
            let setting = (label == "agent-setting").then_some("avo-reviewer");
            let mut view = view();
            view.options = run.view(&given, setting).unwrap();
            let footer = |view: &AgentView| shown(view, 0, at)[39].clone();
            for (step, rows) in screens(launch) {
                view.draft.clear();
                view.pending.clear();
                match step.as_str() {
                    "start" if rows[39].is_empty() => continue,
                    "start" | "after-consent" | "empty-after" => {}
                    "composer" => view.draft.insert("AVO_PROMPT"),
                    "new-row" => view.pending.push(Row {
                        short: "0c12c12c".into(),
                        name: "ok".into(),
                        known: Known::Named,
                        section: Section::Working,
                        busy: false,
                        asks: false,
                        here: true,
                        detail: "AVO_DONE".into(),
                        needs: None,
                        result: None,
                        created: 0,
                        ended: None,
                        order: 0,
                    }),
                    _ => continue,
                }
                assert_eq!(footer(&view), rows[39], "{label} {step}");
                compared += 1;
            }
        }
        assert!(compared >= 80, "{compared}");
    }

    /// AC2, `dispatched` and `exit-1`: the dispatched prompt is the new row's name and detail,
    /// selected under Working, 0 s old; after its removal the first Ctrl+C names no Session.
    #[test]
    fn a_dispatched_prompt_is_selected_under_working() {
        let fixture = fixture(DISPATCH);
        let at = Instant::now();
        for (launch, prompt) in fixture["launches"]
            .as_array()
            .unwrap()
            .iter()
            .zip(["AVD_CTRLC_PROMPT", "AVD_ESC_PROMPT"])
        {
            let mut view = view();
            let row = Row {
                short: "0c12c12c".into(),
                name: prompt.into(),
                known: Known::Named,
                section: Section::Working,
                busy: false,
                asks: false,
                here: true,
                detail: prompt.into(),
                needs: None,
                result: None,
                created: 10_000,
                ended: None,
                order: 10_000,
            };
            view.pending.push(row);
            view.selected = Some(Selected::Job("0c12c12c".into()));
            assert_rows(&shown(&view, 10_999, at), &recorded(launch, "dispatched"));
        }
        let launch = &fixture["launches"][0];
        let mut view = view();
        view.notice = Notice::Exit(at);
        assert_rows(&shown(&view, 0, at), &recorded(launch, "exit-1"));
        assert_eq!(shown(&view, 0, at + EXIT_WINDOW)[39], "  ? for shortcuts");
    }

    /// A Session of agent-view-open-120x40.json, made at `created` and changed then last, its id
    /// its name's first word in the recording.
    pub(super) fn session(short: &str, section: Section, created: u64) -> Row {
        let (name, detail) = match short {
            "ask" => ("ASK_PROMPT", "approve Bash: mkdir open-marker"),
            "late" => ("LATE_PROMPT", "approve Bash: mkdir late-marker"),
            "busy" => ("BUSY_PROMPT", "starting…"),
            "new" => ("NEW_PROMPT", "NEW_REPLY"),
            _ => ("ok", "IDLE_REPLY"),
        };
        let detail = match section {
            Section::NeedsInput => detail,
            Section::Working if ["ask", "late"].contains(&short) => "starting…",
            Section::Working => detail,
            Section::Completed => "stopped",
        };
        Row {
            short: short.into(),
            name: name.into(),
            known: Known::Named,
            section,
            busy: detail == "starting…",
            asks: section == Section::NeedsInput,
            here: true,
            detail: detail.into(),
            needs: None,
            result: None,
            created,
            ended: (section == Section::Completed).then_some(created + 1),
            order: created,
        }
    }

    /// The four Sessions the launches `arrows`, `headings` and `open` start with.
    pub(super) fn four() -> Vec<Row> {
        vec![
            session("idle", Section::Working, 1),
            session("done", Section::Completed, 2),
            session("ask", Section::NeedsInput, 3),
            session("busy", Section::Working, 4),
        ]
    }

    fn opened() -> Vec<Value> {
        fixture(OPEN)["launches"].as_array().unwrap().clone()
    }

    /// The recorded screen `label` of the launch `launch` in agent-view-actions-120x40.json or
    /// agent-view-leaving-120x40.json.
    pub(super) fn action(launch: &str, label: &str) -> Vec<String> {
        let launches = [ACTIONS, LEAVING].map(|text| fixture(text)["launches"].take());
        let of = (launches
            .iter()
            .flat_map(|launches| launches.as_array().unwrap()))
        .find(|of| of["label"] == launch);
        recorded(of.unwrap(), label)
    }

    /// As [`assert_shows`], against the fixtures of [`action`].
    pub(super) fn assert_action(view: &AgentView, launch: &str, label: &str) {
        assert_screen(view, action(launch, label), &format!("{launch} {label}"));
    }

    fn assert_shows(view: &AgentView, launch: &str, label: &str) {
        let launches = opened();
        let of = (launches.iter()).find(|of| of["label"] == launch).unwrap();
        assert_screen(view, recorded(of, label), &format!("{launch} {label}"));
    }

    /// Whether `view` shows the recorded screen `want`: every row but the ages and the star's
    /// frame, which tests of their own compare.
    fn assert_screen(view: &AgentView, want: Vec<String>, label: &str) {
        let plain = |rows: Vec<String>| -> Vec<String> {
            let still = |(at, c): (usize, char)| match at == 2 && "·✢*✶✻✽".contains(c) {
                true => '✻',
                false => c,
            };
            (rows.iter())
                .map(|row| {
                    let row: String = row.chars().enumerate().map(still).collect();
                    let (rest, age) = row.rsplit_once(' ').unwrap_or(("", &row));
                    let number = age.strip_suffix(['s', 'm']).unwrap_or_default();
                    match number.parse::<u64>() {
                        Ok(_) if wrap::cells(&row) == 120 => rest.trim_end().to_owned(),
                        _ => row,
                    }
                })
                .collect()
        };
        let got = plain(shown(view, 10, Instant::now()));
        let want = plain(want);
        for (index, (got, want)) in got.iter().zip(&want).enumerate() {
            assert_eq!(got, want, "{label}: row {index}");
        }
    }

    /// AC2, `arrows`: Up and Down go over the headings and the rows, wrapping round at both ends,
    /// and the footer names what Enter and Space do with each.
    #[test]
    fn up_and_down_go_over_headings_and_sessions_and_wrap_round() {
        let mut view = view();
        view.update(four());
        assert_shows(&view, "arrows", "start");
        for n in 1..=8 {
            view.step(true);
            assert_shows(&view, "arrows", &format!("down-{n}"));
        }
        for n in 1..=3 {
            view.step(false);
            assert_shows(&view, "arrows", &format!("up-{n}"));
        }
    }

    /// `headings`: Enter on a heading hides its rows behind their number, the arrows pass them
    /// over, and Enter shows them again.
    #[test]
    fn enter_on_a_heading_hides_its_rows_and_shows_them_again() {
        let mut view = view();
        view.update(four());
        view.step(false);
        assert_shows(&view, "headings", "heading");
        assert_eq!(view.enter(), Entered::Nothing);
        assert_shows(&view, "headings", "collapsed");
        view.step(true);
        assert_shows(&view, "headings", "below");
        view.step(false);
        assert_shows(&view, "headings", "back");
        assert_eq!(view.enter(), Entered::Nothing);
        assert_shows(&view, "headings", "expanded");
    }

    /// AC2, `moves`: the selected Session stays selected when another one's question moves that
    /// one above it, and when its own question moves it to another section.
    #[test]
    fn the_selected_session_stays_selected_when_sessions_change_their_section() {
        let mut view = view();
        let mut rows = vec![
            session("idle", Section::Working, 1),
            session("ask", Section::Working, 2),
            session("late", Section::Working, 3),
        ];
        view.update(rows.clone());
        assert_shows(&view, "moves", "start");
        view.step(true);
        assert_shows(&view, "moves", "to-ask");
        view.step(true);
        assert_shows(&view, "moves", "to-idle");
        rows[1] = session("ask", Section::NeedsInput, 2);
        view.update(rows.clone());
        assert_shows(&view, "moves", "first-asks");
        view.step(false);
        assert_shows(&view, "moves", "up-late");
        rows[2] = session("late", Section::NeedsInput, 3);
        view.update(rows);
        assert_shows(&view, "moves", "late-asks");
    }

    /// AC2, `changes`: a Session started elsewhere leaves the selection where it is; a selected
    /// heading stays while its section lists a Session; once the selected Session is removed the
    /// one that took its place is selected, or else the last one.
    #[test]
    fn the_selection_stays_while_sessions_come_stop_and_go() {
        let mut view = view();
        let idle = session("idle", Section::Working, 2);
        let done = session("done", Section::Completed, 1);
        let busy = session("busy", Section::Working, 3);
        view.update(vec![idle.clone(), done.clone()]);
        assert_shows(&view, "changes", "start");
        view.update(vec![idle, done.clone(), busy.clone()]);
        assert_shows(&view, "changes", "started-elsewhere");
        for step in ["up-1", "up-2"] {
            view.step(false);
            assert_shows(&view, "changes", step);
        }
        let stopped = session("idle", Section::Completed, 2);
        view.update(vec![stopped, done.clone(), busy.clone()]);
        assert_shows(&view, "changes", "stopped-elsewhere");
        for step in ["down-1", "down-2", "down-3"] {
            view.step(true);
            assert_shows(&view, "changes", step);
        }
        view.update(vec![done, busy.clone()]);
        assert_shows(&view, "changes", "selected-removed");
        view.update(vec![busy]);
        assert_shows(&view, "changes", "removed-last");
        view.update(vec![session("busy", Section::Completed, 3)]);
        assert_shows(&view, "changes", "selected-stopped");
    }

    /// AC5, `draft`: with a draft no row is marked and the arrows move nothing; the mark is back
    /// once the draft is cleared, and Enter dispatches a draft and selects its Session, whatever
    /// was selected.
    #[test]
    fn a_draft_holds_the_selection_and_enter_dispatches_it() {
        let mut view = view();
        let rows = vec![
            session("done", Section::Completed, 1),
            session("idle", Section::Working, 2),
            session("ask", Section::NeedsInput, 3),
        ];
        view.update(rows.clone());
        assert_shows(&view, "draft", "start");
        view.draft.insert("NEW_PROMPT");
        assert_shows(&view, "draft", "draft");
        view.step(true);
        view.step(true);
        assert_shows(&view, "draft", "draft-down");
        view.step(false);
        assert_shows(&view, "draft", "draft-up");
        view.notice = Notice::Clear(Instant::now());
        assert_shows(&view, "draft", "esc-1");
        view.draft.clear();
        view.notice = Notice::Cleared;
        assert_shows(&view, "draft", "esc-2");
        view.draft.insert(" NEW_PROMPT ");
        let draft = Draft::from(" NEW_PROMPT ");
        assert_eq!(view.enter(), Entered::Dispatch(draft.clone()));
        view.dispatched(session("new", Section::Working, 4), draft);
        assert_shows(&view, "draft", "dispatched");
        view.answer("new", None);
        let listed = rows
            .into_iter()
            .chain([session("new", Section::Working, 4)]);
        view.update(listed.collect());
        assert_shows(&view, "draft", "dispatched");
    }

    /// Enter with a blank draft, and on a prompt the service has not taken yet, does nothing.
    #[test]
    fn enter_opens_neither_a_blank_draft_nor_a_session_that_is_not_there_yet() {
        let mut view = view();
        view.update(four());
        view.draft.insert("  ");
        assert_eq!(view.enter(), Entered::Nothing);
        view.draft.clear();
        view.dispatched(session("new", Section::Working, 5), Draft::from("new"));
        assert_eq!(view.enter(), Entered::Nothing);
        view.answer("new", None);
        view.update(vec![session("new", Section::Working, 5)]);
        assert_eq!(view.enter(), Entered::Open("new".into()));
    }

    /// Types `prompt` and dispatches it as the Session `short`.
    pub(super) fn send(view: &mut AgentView, short: &str, prompt: &str) {
        view.draft.insert(prompt);
        let Entered::Dispatch(draft) = view.enter() else {
            panic!("{prompt} is not dispatched");
        };
        assert!(view.draft.is_empty());
        view.dispatched(session(short, Section::Working, 5), draft);
    }

    /// By static reading of chunk-d49htyb6.js: a dispatch that fails puts its draft back as it was
    /// typed, the cursor behind it, with why and with what was selected; Enter sends it anew once.
    #[test]
    fn a_failed_dispatch_puts_its_draft_back() {
        let mut view = view();
        view.update(four());
        view.selected = Some(Selected::Job("done".into()));
        view.settle();
        send(&mut view, "new", " Two\nlines ");
        assert_eq!(view.selected, Some(Selected::Job("new".into())));
        // The box of a reply would hide it.
        view.replies_take(&Input::Key(Key::Char(' ')));
        assert!(view.replying().is_some());
        view.answer("new", Some("Couldn't start".into()));
        assert_eq!(view.draft, Draft::from(" Two\nlines "));
        assert_eq!(view.selected, Some(Selected::Job("done".into())));
        assert!(view.replying().is_none());
        let rows = shown(&view, 10, Instant::now());
        assert_eq!(rows[39], "  Couldn't start");
        assert!(rows[3].ends_with(&view.counts()) && view.pending.is_empty());

        send(&mut view, "again", "more");
        assert_eq!(view.enter(), Entered::Nothing);
        view.answer("again", None);
        assert!(view.draft.is_empty() && view.launched.is_empty());
    }

    /// By static reading of chunk-d49htyb6.js: a dispatch that fails writes over nothing typed
    /// since, and of several only the last one unanswered comes back.
    #[test]
    fn a_failed_dispatch_leaves_what_was_typed_since() {
        let mut view = view();
        send(&mut view, "a", "first");
        view.draft.insert("next");
        view.answer("a", Some("Couldn't start".into()));
        assert_eq!(view.draft, Draft::from("next"));
        assert_eq!(view.notice, Notice::Said("Couldn't start".into()));

        view.draft.clear();
        send(&mut view, "b", "second");
        send(&mut view, "c", "third");
        view.answer("b", Some("Couldn't start".into()));
        assert!(view.draft.is_empty());
        view.answer("c", Some("Couldn't start".into()));
        assert_eq!(view.draft, Draft::from("third"));
    }

    /// A dispatch that fails while a reply is being typed leaves the reply's box open, so that no
    /// key meant for it goes on in the prompt that came back.
    #[test]
    fn a_failed_dispatch_leaves_the_box_of_a_reply_being_typed() {
        let mut view = view();
        view.update(four());
        let fails = |view: &mut AgentView, on: &str| {
            send(view, "new", "prompt");
            view.selected = Some(Selected::Job(on.into()));
            view.settle();
            view.replies_take(&Input::Key(Key::Char(' ')));
            view.replies_take(&Input::Paste("Go".into()));
            assert_eq!(view.replying().unwrap().short, on);
            view.answer("new", Some("Couldn't start".into()));
            assert_eq!(view.notice, Notice::Said("Couldn't start".into()));
            assert_eq!(view.draft, Draft::from("prompt"));
        };
        fails(&mut view, "done");
        assert_eq!(view.replying().unwrap().short, "done");
        view.replies_take(&Input::Paste(" on.".into()));
        assert_eq!(view.draft, Draft::from("prompt"));
        let marked = |view: &AgentView| {
            let rows = shown(view, 10, Instant::now());
            rows.iter().any(|row| row.starts_with("❯ ∙ ok"))
        };
        assert!(marked(&view));
        // The box's keys work beside the draft behind it.
        assert_eq!(view.ctrl_x(Instant::now(), 5), []);
        assert!(view.gives_up(&Input::Key(Key::Esc)));
        assert_eq!(view.enter(), Entered::Reply("done".into(), "Go on.".into()));
        view.replies_take(&Input::Key(Key::Esc));
        assert!(!marked(&view));
        assert_eq!(view.enter(), Entered::Dispatch(Draft::from("prompt")));

        // The box on the Session that did not start goes with it.
        fails(&mut view, "new");
        assert!(view.replying().is_none());
    }

    /// By static reading of chunk-d49htyb6.js: what Ctrl+Y puts back outlasts a dispatch.
    #[test]
    fn a_dispatch_keeps_what_was_cleared_before_it() {
        let mut view = view();
        view.cleared = Some("cleared".into());
        send(&mut view, "new", "prompt");
        view.answer("new", None);
        assert_eq!(view.cleared.as_deref(), Some("cleared"));
    }

    /// AC3 and AC4, `open`: Enter opens the selected Session, waiting, busy or stopped, and the
    /// view comes back with it selected and `enter to return` in the footer, above the others of
    /// its section once it was woken; after its /stop the footer says so until the next key.
    #[test]
    fn enter_opens_the_selected_session_and_the_view_comes_back_with_it() {
        let mut view = view();
        let mut rows = four();
        view.update(rows.clone());
        assert_shows(&view, "open", "start");
        let back = |view: &mut AgentView, short: &str, rows: &[Row], label: &str| {
            assert_eq!(view.enter(), Entered::Open(short.into()), "before {label}");
            view.returned(short, Notice::None);
            view.update(rows.to_vec());
            assert_shows(view, "open", label);
        };
        let down = |view: &mut AgentView, label: &str| {
            view.step(true);
            assert_shows(view, "open", label);
        };
        back(&mut view, "ask", &rows, "ask-left");
        down(&mut view, "to-working");
        down(&mut view, "to-busy");
        back(&mut view, "busy", &rows, "busy-left");
        for step in ["to-idle", "to-completed", "to-done"] {
            down(&mut view, step);
        }
        // Woken: its job changed last, its detail is empty.
        rows[1] = Row {
            detail: String::new(),
            busy: false,
            order: 5,
            ..session("done", Section::Working, 0)
        };
        back(&mut view, "done", &rows, "done-left");
        rows[1].detail = "ok".into();
        back(&mut view, "done", &rows, "done-exited");
        back(&mut view, "done", &rows, "ctrl-c-2");
        assert_eq!(view.enter(), Entered::Open("done".into()));
        rows[1] = Row {
            detail: "stopped from session".into(),
            ..session("done", Section::Completed, 6)
        };
        view.returned("done", ended_as("stopped", "stopped from session"));
        view.update(rows.clone());
        assert_shows(&view, "open", "done-stopped");
        view.step(false);
        assert_shows(&view, "open", "away");
        down(&mut view, "returned");
        rows[1] = Row {
            detail: String::new(),
            busy: false,
            order: 7,
            ..session("done", Section::Working, 0)
        };
        back(&mut view, "done", &rows, "woken-left");
    }

    /// `opening`: while the service wakes a Session its row says so under a moving mark, and the
    /// footer stays. Ctrl+C and Escape give the opening up and do no more, an arrow moves on too,
    /// and other input is dropped. An answer opens only what is still opening.
    #[test]
    fn a_session_opens_until_a_key_gives_that_up() {
        let mut view = view();
        let mut rows: Vec<Row> = (["one", "two", "three"].iter().zip(1..))
            .map(|(short, at)| session(short, Section::Completed, at))
            .collect();
        let woken = |short: &str, order| Row {
            detail: String::new(),
            order,
            ..session(short, Section::Working, 0)
        };
        view.update(rows.clone());
        assert_shows(&view, "opening", "start");
        assert_eq!(view.enter(), Entered::Open("three".into()));
        assert!(!view.takes(&Input::Key(Key::CtrlC)));
        assert!(!view.ready("three", Ok(())), "given up");
        rows[2] = woken("three", 4);
        view.update(rows.clone());
        assert_shows(&view, "opening", "ctrl-c");
        for step in ["to-heading", "to-two"] {
            assert!(view.takes(&Input::Key(Key::Down)));
            view.step(true);
            assert_shows(&view, "opening", step);
        }
        assert_eq!(view.enter(), Entered::Open("two".into()));
        assert!(view.takes(&Input::Key(Key::Down)));
        view.step(true);
        rows[1] = woken("two", 5);
        view.update(rows.clone());
        assert_shows(&view, "opening", "down");
        assert_eq!(view.enter(), Entered::Open("one".into()));
        assert_shows(&view, "opening", "opening");
        let now = view.opened + SPIN;
        assert_eq!(view.deadline(now, now + REFRESH), now + SPIN);
        for input in [
            Input::Key(Key::Enter),
            Input::Key(Key::Char('x')),
            Input::Paste("x".into()),
        ] {
            assert!(!view.takes(&input));
        }
        assert!(!view.ready("two", Ok(())), "another one's answer");
        assert_shows(&view, "opening", "opening");
        assert!(!view.ready("one", Err("refused".into())));
        assert_eq!(view.notice, Notice::Said("refused".into()));
        assert_eq!(view.enter(), Entered::Open("one".into()));
        assert!(!view.takes(&Input::Key(Key::Esc)));
        assert_eq!(view.enter(), Entered::Open("one".into()));
        assert!(view.ready("one", Ok(())));
        view.returned("one", Notice::None);
        rows[0] = woken("one", 6);
        view.update(rows);
        assert_shows(&view, "opening", "left");
    }

    /// AC3 and AC4, `alone`, and `back-view` of agent-view-options-120x40.json: while the Session
    /// opened last is the only one, the view shows every section with its description, as when it
    /// is empty, and the arrows pass the headings over.
    #[test]
    fn the_only_session_comes_back_among_the_described_sections() {
        let mut view = view();
        let idle = session("idle", Section::Working, 1);
        view.update(vec![idle.clone()]);
        assert_shows(&view, "alone", "start");
        view.step(false);
        assert_shows(&view, "alone", "before-up");
        view.step(true);
        assert_shows(&view, "alone", "before-down");
        assert_eq!(view.enter(), Entered::Open("idle".into()));
        view.returned("idle", Notice::None);
        view.update(vec![idle.clone()]);
        for (step, down) in [("left", None), ("down", Some(true)), ("up", Some(false))] {
            down.into_iter().for_each(|down| view.step(down));
            assert_shows(&view, "alone", step);
        }
        assert_eq!(view.enter(), Entered::Open("idle".into()));
        view.returned("idle", ended_as("stopped", "stopped from session"));
        let stopped = Row {
            detail: "stopped from session".into(),
            ..session("idle", Section::Completed, 1)
        };
        view.update(vec![stopped]);
        assert_shows(&view, "alone", "stopped");
        assert_eq!(view.enter(), Entered::Open("idle".into()));
        view.returned("idle", Notice::None);
        view.update(vec![Row {
            detail: String::new(),
            ..idle.clone()
        }]);
        assert_shows(&view, "alone", "woken-left");
        for step in ["ctrl-z", "left", "background"] {
            view.update(vec![idle.clone()]);
            assert_shows(&view, "leave", step);
        }

        let options = fixture(OPTIONS);
        let launches = options["launches"].as_array().unwrap();
        let control = (launches.iter()).find(|of| of["label"] == "control");
        let want = recorded(control.unwrap(), "back-view");
        view.update(vec![Row {
            detail: "AVO_DONE".into(),
            ..idle
        }]);
        let got = shown(&view, 0, view.opened);
        for index in [5, 6, 8, 9, 12, 13, 33, 34, 39] {
            assert_eq!(got[index], want[index], "back-view: row {index}");
        }
        assert!(
            got[10].starts_with("❯ ✻ ok            AVO_DONE"),
            "{}",
            got[10]
        );
    }

    /// The notice of an opened Session that ended with its job in `state`.
    fn ended_as(state: &str, detail: &str) -> Notice {
        Notice::Ended(serde_json::json!({"state": state, "detail": detail}))
    }

    /// AC4, `hidden` and `removed`: once the opened Session's row is hidden with its section, or
    /// gone, the row in its place is selected. The footer then offers to resume none, for Enter
    /// opens the selected one. `rm` ends a Session before it removes it.
    #[test]
    fn a_session_that_ends_out_of_sight_leaves_its_place_to_the_next() {
        let (done, busy) = (Section::Completed, Section::Working);
        let rows = vec![
            session("done", done, 1),
            Row {
                detail: "LATE_REPLY".into(),
                ..session("third", busy, 2)
            },
            Row {
                name: "IDLE_PROMPT".into(),
                ..session("idle", busy, 3)
            },
            session("busy", busy, 4),
        ];
        let mut view = view();
        view.update(rows.clone());
        assert_shows(&view, "hidden", "start");
        for step in ["to-idle", "to-late", "to-heading"] {
            view.step(true);
            assert_shows(&view, "hidden", step);
        }
        assert_eq!(view.enter(), Entered::Nothing);
        assert_shows(&view, "hidden", "collapsed");
        for step in ["back-late", "back-idle"] {
            view.step(false);
            assert_shows(&view, "hidden", step);
        }
        assert_eq!(view.enter(), Entered::Open("idle".into()));
        view.returned("idle", ended_as("stopped", "stopped from session"));
        let mut hidden = rows.clone();
        hidden[2] = Row {
            name: "IDLE_PROMPT".into(),
            detail: "stopped from session".into(),
            ..session("idle", done, 5)
        };
        view.update(hidden);
        assert_shows(&view, "hidden", "stopped");
        view.notice = ended_as("working", "IDLE_REPLY");
        assert_eq!(view.hint(view.opened, 120), "That session exited");
        view.step(true);
        assert_shows(&view, "hidden", "to-heading-2");
        assert_eq!(view.enter(), Entered::Nothing);
        assert_shows(&view, "hidden", "expanded");

        let mut view = self::view();
        view.update(rows.clone());
        view.step(true);
        assert_shows(&view, "removed", "to-idle");
        assert_eq!(view.enter(), Entered::Open("idle".into()));
        view.returned("idle", ended_as("stopped", "stopped"));
        view.update(rows.clone());
        assert_eq!(view.hint(view.opened, 120), "That session was stopped");
        view.update(rows.into_iter().filter(|row| row.short != "idle").collect());
        assert_shows(&view, "removed", "removed");
        for (step, down) in [("up", false), ("down", true)] {
            view.step(down);
            assert_shows(&view, "removed", step);
        }
    }

    /// AC4, `crashed` and `given-up`: the footer says why the service gave the opened Session up,
    /// what its process printed without what comes before that in its row, cut at the width, and
    /// Enter opens it again.
    #[test]
    fn the_view_says_why_the_opened_session_was_given_up() {
        let printed = format!(
            "exit 1 before init — …{}❯ {}",
            "─".repeat(61),
            "─".repeat(118)
        );
        for (launch, detail) in [
            ("crashed", "exit 1 within 5s of spawn ×3"),
            ("given-up", printed.as_str()),
        ] {
            let mut view = view();
            let idle = session("idle", Section::Working, 1);
            view.update(vec![idle.clone()]);
            assert_shows(&view, launch, "start");
            assert_eq!(view.enter(), Entered::Open("idle".into()));
            view.returned("idle", ended_as("failed", detail));
            view.update(vec![Row {
                detail: detail.into(),
                ended: Some(27_001),
                ..session("idle", Section::Completed, 1)
            }]);
            assert_shows(&view, launch, "given-up");
            view.step(true);
            assert_shows(&view, launch, "key");
            assert_eq!(view.enter(), Entered::Open("idle".into()));
            view.returned("idle", Notice::None);
            view.update(vec![Row {
                detail: String::new(),
                ..idle
            }]);
            assert_shows(&view, launch, "woken-left");
        }
    }

    /// chunk-yw9syv6a.js `Gr`: what the view says of an opened Session that ended.
    #[test]
    fn the_view_says_how_the_opened_session_ended() {
        for (state, detail, want) in [
            ("stopped", "", "That session was stopped"),
            (
                "working",
                "",
                "That session exited. Press Enter to resume it",
            ),
            (
                "failed",
                "exit 1 before init",
                "Session can't start — exit 1 before init",
            ),
            (
                "failed",
                "exit 1 before init — Error: no such model",
                "Session can't start — no such model",
            ),
            ("failed", "", "Session can't start — it crashed repeatedly"),
        ] {
            let job = serde_json::json!({"state": state, "detail": detail});
            assert_eq!(ended(&job, true), want);
        }
        assert_eq!(ended(&Value::Null, true), "That session was removed");
    }

    /// On a screen too short for the list, the rows above the selected one make room for it, with
    /// a draft too.
    #[test]
    fn a_short_screen_scrolls_to_the_selected_session() {
        let mut view = view();
        view.update(four());
        let marked = |view: &AgentView| {
            let rows = screen(view, 120, 14, 10, Instant::now());
            let body = rows[5..9].to_vec();
            assert_eq!(rows[9], "", "{rows:#?}");
            let marks = body.iter().filter(|row| row.starts_with('❯')).count();
            assert_eq!(marks, 1, "{rows:#?}");
            body
        };
        assert!(marked(&view)[0].starts_with("  Needs input"));
        for _ in 0..5 {
            view.step(true);
            marked(&view);
        }
        assert!(marked(&view)[3].starts_with("❯ ∙ ok"));
        // A draft hides the mark and leaves the list where it is.
        view.draft.insert("d");
        let rows = screen(&view, 120, 14, 10, Instant::now());
        assert!(rows[8].starts_with("  ∙ ok"), "{rows:#?}");
    }

    /// A Session that waits for an answer to a permission question offers to see more, one that
    /// waits for anything else does not (agent-view-open-120x40.json, `arrows`); a section that
    /// has not ended sorts by its jobs' last change, the newer Session first when two changed at
    /// once.
    #[test]
    fn a_row_takes_its_question_and_its_order_from_its_records() {
        let entry = |id: &str, waiting: Option<&str>| {
            let mut entry = serde_json::json!({"id": id, "state": "blocked", "status": "waiting"});
            if let Some(waiting) = waiting {
                entry["waitingFor"] = waiting.into();
            }
            entry
        };
        let job = |created: u64, updated: u64| {
            serde_json::json!({"createdAt": created, "updatedAt": updated, "state": "working",
                "name": "n", "detail": "d"})
        };
        assert!(Row::of(&entry("a", Some("permission prompt")), &job(1, 1)).asks);
        assert!(!Row::of(&entry("a", Some("input needed")), &job(1, 1)).asks);
        assert!(!Row::of(&entry("a", None), &job(1, 1)).asks);
        let mut view = view();
        view.update(vec![
            Row::of(&entry("old-changed", None), &job(1, 9)),
            Row::of(&entry("older", None), &job(2, 5)),
            Row::of(&entry("newer", None), &job(3, 5)),
        ]);
        let mut order = Vec::new();
        for _ in 0..3 {
            view.step(true);
            if let Some(Selected::Job(short)) = view.selection() {
                order.push(short);
            }
        }
        assert_eq!(order, ["old-changed", "newer", "older"]);
    }

    /// The seeded Sessions of agents-filters-120x40.json as rows: `{short}` in `{ws}`, idle,
    /// named by its label, and `{short2}` in `{ws2}`, eight seconds younger.
    fn filtered(short_stopped: bool) -> Vec<Row> {
        let short = Row {
            short: "0c12c12c".into(),
            name: "ok".into(),
            known: Known::Named,
            section: Section::Working,
            busy: false,
            asks: false,
            here: true,
            detail: "BG_FILTER_DONE".into(),
            needs: None,
            result: None,
            created: 100_000,
            ended: None,
            order: 100_000,
        };
        let second = Row {
            short: "1d23d23d".into(),
            name: "BG_FILTER_ACTIVE".into(),
            known: Known::Named,
            section: Section::Working,
            busy: true,
            asks: false,
            here: false,
            detail: "starting…".into(),
            needs: None,
            result: None,
            created: 108_000,
            ended: None,
            order: 108_000,
        };
        match short_stopped {
            false => vec![short, second],
            true => vec![
                Row {
                    section: Section::Completed,
                    detail: "stopped".into(),
                    ended: Some(124_500),
                    ..short
                },
                Row {
                    name: "ok".into(),
                    busy: false,
                    detail: "BG_FILTER_ACTIVE_DONE".into(),
                    ..second
                },
            ],
        }
    }

    /// AC1 against agents-filters-120x40.json `agents-all`, `agents-cwd` and `agents-stopped`:
    /// two working Sessions select the Working heading, the newer one first; the one Session of
    /// a folder is selected itself; after a stop the stopped one waits under Completed, its age
    /// kept, and the first Ctrl+C counts the Sessions that keep running.
    #[test]
    fn the_list_selects_working_and_orders_each_section_newest_first() {
        let fixture = fixture(FILTERS);
        let at = Instant::now();
        let launches = fixture["launches"].as_array().unwrap();
        let row = |launch: &Value, step: usize, index: &str| {
            let text = launch["steps"][step]["rows"][index].as_str().unwrap();
            ryuzi(index.parse().unwrap(), text)
        };
        let mut view = view();
        view.update(filtered(false));
        view.opened = at - Duration::from_millis(360);
        let all = shown(&view, 114_000, at);
        for index in ["3", "5", "6", "7", "39"] {
            assert_eq!(
                all[index.parse::<usize>().unwrap()],
                row(&launches[0], 0, index)
            );
        }
        view.notice = Notice::Exit(at);
        assert_eq!(shown(&view, 114_000, at)[39], row(&launches[0], 1, "39"));

        let mut view = self::view();
        view.update(filtered(false).into_iter().take(1).collect());
        view.elsewhere = 1;
        let cwd = shown(&view, 120_000, at);
        assert_eq!(cwd[3], row(&launches[1], 0, "3"));
        assert_eq!(cwd[5], "  Working");
        assert_eq!(cwd[6], row(&launches[1], 0, "6"));
        assert_eq!(
            cwd[39],
            "  enter to open · space to reply · ctrl+x to remove · ? for shortcuts"
        );
        view.notice = Notice::Exit(at);
        assert_eq!(shown(&view, 120_000, at)[39], row(&launches[1], 1, "39"));

        let mut view = self::view();
        view.update(filtered(true));
        let stopped = shown(&view, 127_000, at);
        for index in ["3", "5", "6", "9", "39"] {
            assert_eq!(
                stopped[index.parse::<usize>().unwrap()],
                row(&launches[2], 0, index)
            );
        }
        assert_eq!(stopped[7], "");
        assert_eq!(stopped[8], "  Completed");
        view.notice = Notice::Exit(at);
        assert_eq!(shown(&view, 127_000, at)[39], row(&launches[2], 1, "39"));
    }

    #[test]
    fn only_a_busy_turn_animates_every_120_ms() {
        let mut view = view();
        view.update(filtered(false));
        let start = view.opened;
        let frame = |ms| shown(&view, 114_000, start + Duration::from_millis(ms));
        for (n, mark) in "·✢*✶✻✽✽✻✶*✢··".chars().enumerate() {
            let rows = frame(n as u64 * 120);
            assert_eq!(rows[6].chars().nth(2), Some(mark));
            assert_eq!(rows[7].chars().nth(2), Some('✻'));
        }
        assert_eq!(
            view.deadline(start, start + REFRESH),
            start + Duration::from_millis(120)
        );
    }

    /// Two presses are paired by when they arrived at the console, however late the view, which
    /// reads the Sessions' files between two frames, takes the second one up.
    #[test]
    fn a_view_pairs_presses_by_their_arrival() {
        let start = Instant::now() - Duration::from_secs(10);
        for (gap, paired) in [(309, true), (799, true), (800, false)] {
            let mut console = terminal::scripted("");
            let mut view = view();
            view.draft.insert("draft");
            console.last_read = start;
            view.escape_draft(&console);
            console.last_read = start + Duration::from_millis(gap);
            view.escape_draft(&console);
            assert_eq!(view.draft.is_empty(), paired, "Escape, {gap} ms");

            console.last_read = start;
            assert!(!view.second_ctrl_c(&console));
            console.last_read = start + Duration::from_millis(gap);
            assert_eq!(view.second_ctrl_c(&console), paired, "Ctrl+C, {gap} ms");
        }
    }

    /// What came of something asked for before can arrive between two presses, as the end of a
    /// removal does: it shows, and the second press is still the second.
    #[test]
    fn an_answer_between_two_presses_does_not_part_them() {
        let start = Instant::now();
        let later = start + Duration::from_millis(300);
        let mut console = terminal::scripted("");
        let mut view = view();
        console.last_read = start;
        assert!(!view.second_ctrl_c(&console));
        view.answer("a", Some("Couldn't start".into()));
        view.answer("b", Some("Couldn't start either".into()));
        assert_eq!(shown(&view, 0, later)[39], "  Couldn't start either");
        console.last_read = later;
        assert!(view.second_ctrl_c(&console));

        view.draft.insert("draft");
        console.last_read = start;
        view.escape_draft(&console);
        view.answer("a", Some("Couldn't start".into()));
        console.last_read = later;
        view.escape_draft(&console);
        assert!(view.draft.is_empty());

        // A key between them parts them.
        view.update(filtered(false));
        console.last_read = start;
        assert!(!view.second_ctrl_c(&console));
        view.step(true);
        view.answer("a", Some("Couldn't start".into()));
        console.last_read = later;
        assert!(!view.second_ctrl_c(&console));
    }

    #[test]
    fn expired_key_hints_stop_waking_the_view() {
        let mut view = view();
        let start = Instant::now();
        let end = start + EXIT_WINDOW;
        for notice in [Notice::Clear(start), Notice::Exit(start)] {
            view.notice = notice;
            assert_eq!(view.deadline(start, end + REFRESH), end);
            assert_eq!(view.deadline(end, end + REFRESH), end + REFRESH);
        }
    }

    #[test]
    fn a_dispatch_outside_the_filter_is_counted_once_and_never_sticks() {
        let mut view = view();
        let row = filtered(false).pop().unwrap();
        view.selected = Some(Selected::Job(row.short.clone()));
        view.pending.push(row.clone());
        view.answer(&row.short, None);
        view.elsewhere = 1;
        view.update(vec![]);
        assert_eq!(view.running(), 1);
        assert_eq!(view.selection(), None);
        assert_eq!(view.counts(), "nothing running");
    }

    #[test]
    fn the_intro_never_writes_over_the_header_on_resize() {
        let rows = screen(&view(), 30, 14, 0, Instant::now());
        assert_eq!(rows[3], format!("{} nothing running", LOGO[2]));
    }

    #[test]
    fn a_short_screen_keeps_the_header_and_a_narrow_row_keeps_its_age() {
        let mut view = view();
        let at = Instant::now();
        let empty = screen(&view, 40, 14, 114_000, at);
        assert_eq!(empty[3], format!("{} nothing running", LOGO[2]));
        view.update(filtered(false));
        let rows = screen(&view, 22, 14, 114_000, at);
        assert_eq!(wrap::cells(&rows[6]), 22);
        assert!(rows[6].ends_with(" 6s"), "{}", rows[6]);
        assert_eq!(rows[10], "─".repeat(22));
    }

    #[test]
    fn the_age_fits_even_when_no_cells_remain_for_the_name() {
        let mut view = view();
        view.update(filtered(false));
        for width in 6..=10 {
            let rows = screen(&view, width, 14, 114_000, Instant::now());
            assert_eq!(wrap::cells(&rows[6]), width, "{}", rows[6]);
            assert!(rows[6].ends_with("6s"));
        }
    }

    #[test]
    fn a_prompt_without_a_label_uses_three_words_and_at_most_25_cells() {
        let entry =
            serde_json::json!({"id":"12345678","state":"working","name":"one two three four"});
        let mut job =
            serde_json::json!({"intent":"one two three four","template":"bg","state":"working"});
        assert_eq!(Row::of(&entry, &job).name, "one two three…");
        job["intent"] = "12345678901234567890123456".into();
        assert_eq!(Row::of(&entry, &job).name, "123456789012345678901234…");
        job["name"] = "one two three four".into();
        assert_eq!(Row::of(&entry, &job).name, "one two three four");
    }

    #[test]
    fn an_idle_job_without_a_prompt_is_working_until_it_needs_input() {
        let entry = serde_json::json!({"id":"12345678","state":"blocked"});
        let mut job = serde_json::json!({"state":"working","template":"bg","tempo":"blocked",
            "intent":"","needs":"send a prompt to start"});
        let row = Row::of(&entry, &job);
        assert_eq!(row.section, Section::Working);
        assert_eq!(row.name, "new session");
        job["needs"] = "Allow this action?".into();
        assert_eq!(Row::of(&entry, &job).section, Section::NeedsInput);
    }

    /// slash-background-120x40.json `idle`, `again-after1`: a handed-over Session that waits
    /// for a prompt is listed under Needs input with its reply as its detail.
    #[test]
    fn a_handed_over_session_that_waits_needs_input() {
        let entry = serde_json::json!({"id":"12345678","state":"blocked","status":"idle"});
        let job = serde_json::json!({"state":"working","template":"bg","tempo":"blocked",
            "intent":"Say hello.","detail":"Hello.","needs":"send a prompt to start",
            "interactiveLineage":true});
        let row = Row::of(&entry, &job);
        assert_eq!(row.section, Section::NeedsInput);
        assert_eq!(
            (row.name.as_str(), row.detail.as_str()),
            ("Say hello.", "Hello.")
        );
    }

    #[test]
    fn stopping_a_session_without_a_prompt_shows_its_template() {
        let job = serde_json::json!({"state":"stopped","template":"bg","tempo":"idle",
            "intent":"","name":null,"detail":"stopped"});
        let entry = serde_json::json!({"id":"12345678","state":"stopped"});
        assert_eq!(Row::of(&entry, &job).name, "bg");
    }

    #[test]
    fn an_empty_need_is_not_a_question_but_a_waiting_registration_is() {
        let job = serde_json::json!({"state":"working","template":"bg","tempo":"blocked",
            "intent":"","needs":""});
        let mut entry = serde_json::json!({"id":"12345678","state":"blocked","status":"idle"});
        assert_eq!(Row::of(&entry, &job).section, Section::Working);
        entry["status"] = "waiting".into();
        assert_eq!(Row::of(&entry, &job).section, Section::NeedsInput);
    }

    #[test]
    fn completed_rows_sort_by_last_end_but_age_until_first_end() {
        let mut view = view();
        let job = |id: &str, created, first, last| {
            Row::of(
                &serde_json::json!({"id":id, "name":id, "state":"stopped"}),
                &serde_json::json!({"createdAt":created, "firstTerminalAt":first,
                    "lastTerminalAt":last, "updatedAt":last}),
            )
        };
        view.update(vec![
            job("recent", 1_000, 5_000, 30_000),
            job("early", 2_000, 7_000, 9_000),
        ]);
        let rows = shown(&view, 100_000, Instant::now());
        assert!(
            rows[6].contains("recent") && rows[6].ends_with(" 4s"),
            "{}",
            rows[6]
        );
        assert!(rows[7].contains("early") && rows[7].ends_with(" 5s"));
    }

    #[test]
    fn ages_carry_rounded_seconds_only_after_the_first_minute() {
        let row = filtered(false).remove(0);
        for (ms, want) in [
            (59_999, "59s"),
            (60_000, "1m"),
            (3_599_499, "59m"),
            (3_599_500, "1h"),
            (86_399_500, "1d"),
        ] {
            assert_eq!(row.age(row.created + ms), want);
        }
    }

    /// A listed Session's row from `agents --json --all` and its job (agents-list-piped.json
    /// entries; chunk-fhsb242g.js job records): its section by state, a running Turn by the
    /// registration's status or else the job's tempo, and an ended job's age kept.
    #[test]
    fn a_listed_session_takes_its_section_its_turn_and_its_end() {
        let job = serde_json::json!({"detail": "d", "createdAt": 1_000, "tempo": "active", "firstTerminalAt": 7_500,
            "lastTerminalAt": 7_500, "updatedAt": 9_000});
        let entry = |state: &str, status: Option<&str>| {
            let mut entry = serde_json::json!({"id": "0c12c12c", "name": "n", "state": state});
            if let Some(status) = status {
                entry["status"] = status.into();
            }
            entry
        };
        let working = Row::of(&entry("working", Some("idle")), &job);
        assert_eq!((working.section, working.busy), (Section::Working, false));
        assert_eq!(working.glyph('✢'), '✻');
        assert_eq!(working.age(62_000), "1m");
        let starting = Row::of(&entry("working", None), &job);
        assert!(starting.busy);
        assert_eq!(starting.glyph('✶'), '✶');
        assert_eq!(
            Row::of(&entry("blocked", None), &job).section,
            Section::NeedsInput
        );
        let stopped = Row::of(&entry("stopped", None), &job);
        assert_eq!(
            (stopped.section, stopped.glyph('✢')),
            (Section::Completed, '∙')
        );
        assert_eq!(stopped.age(99_000), "6s");
        assert_eq!(
            Row::of(&entry("failed", None), &job).section,
            Section::Completed
        );
    }
}
