//! The agent view: `agents` on a terminal (chunk-6cmfpxzf.js `ie`, chunk-d49htyb6.js). It lists
//! the profile's background Sessions by section and hands a typed prompt to the background service
//! as a new Session in the view's Workspace, through the launch request of `--bg` (ADR 0089), as
//! fixtures/background/agent-view-dispatch-120x40.json and agents-filters-120x40.json record. Its
//! options reach each Session it dispatches, and its footer names them
//! (agent-view-options-120x40.json). Removal (ticket f12-background-and-delegated-work/23) and the
//! keys of its other actions (F02) are not built.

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
use super::keys::{Input, Key};
use super::shell::backend;
use super::terminal::{self, Console, Event};
use super::view::{self, COMMAND, CTRL_C_HINT, LOGO, PRODUCT, VERSION};
use super::{
    cli, printable, process, profile, wrap, Ending, Line, Paragraph, Terminal, EXIT_WINDOW,
};
use crate::adapters::input::cli::view_options::ViewOptions;
use crate::adapters::output::{catalog, daemon, history, settings};
use crate::domain::background::{shown as plain, Launch, Source};
use crate::domain::permission::{self, Mode};

/// The composer's placeholder.
const PLACEHOLDER: &str = "describe a task for a new session";
/// What the empty view says below its sections, with Ryuzi's name (ADR 0003).
const INTRODUCTION: &str = "A different way to work with Ryuzi: hand off a bigger task than you would chat through, and Ryuzi organizes it in the sections above so you know when it needs you.";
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

/// One listed Session: its job's short id, its name, its section, whether a Turn runs, its
/// job's detail, when its job was made and, once it ended, when.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    short: String,
    name: String,
    section: Section,
    busy: bool,
    detail: String,
    created: u64,
    ended: Option<u64>,
    last_end: Option<u64>,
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
    /// The row of a listed Session `entry` (`agents --json --all`) and its job's record `job`.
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
        let (ended, last_end) = if section == Section::Completed {
            let first = job["firstTerminalAt"]
                .as_u64()
                .or(job["updatedAt"].as_u64());
            (first, job["lastTerminalAt"].as_u64().or(first))
        } else {
            (None, None)
        };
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
        Row {
            short: entry["id"].as_str().unwrap_or_default().to_owned(),
            name,
            section,
            busy,
            detail: plain(job["detail"].as_str().unwrap_or_default()),
            created: job["createdAt"].as_u64().unwrap_or_default(),
            ended,
            last_end,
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

    /// How long the Session has been, until it ended.
    fn age(&self, now: u64) -> String {
        let ms = self.ended.unwrap_or(now).saturating_sub(self.created);
        // After the first minute the reference carries a rounded 60 s into the next
        // minute before taking the largest unit (chunk-k1v8mcjf.js `Mn`).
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
    /// Why the last prompt was not dispatched.
    Failed(String),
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
    selected: Option<Selected>,
    /// The Session an attached Client came from with `/background`: Enter on its row returns.
    from: Option<String>,
    draft: Draft,
    cleared: Option<String>,
    notice: Notice,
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
            selected: None,
            from: None,
            draft: Draft::default(),
            cleared: None,
            notice: Notice::None,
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
    fn update(&mut self, rows: Vec<Row>) {
        self.pending
            .retain(|pending| !rows.iter().any(|row| row.short == pending.short));
        self.rows = rows;
    }

    /// The selection: the one chosen, while it is listed, or else the only Session, or else the
    /// first section's heading (agents-filters-120x40.json, `agents-all` and `agents-cwd`).
    fn selection(&self) -> Option<Selected> {
        let rows = self.listed();
        let present = |selected: &Selected| match selected {
            Selected::Job(short) => rows.iter().any(|row| &row.short == short),
            Selected::Heading(section) => rows.iter().any(|row| row.section == *section),
        };
        if let Some(selected) = self.selected.clone().filter(present) {
            return Some(selected);
        }
        match rows.as_slice() {
            [] => None,
            [only] => Some(Selected::Job(only.short.clone())),
            _ => Section::ALL
                .into_iter()
                .find(|section| rows.iter().any(|row| row.section == *section))
                .map(Selected::Heading),
        }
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

    /// The Sessions that keep running after the view exits, those a filter leaves out included
    /// (agents-filters-120x40.json, `agents-cwd` `exit-1`).
    fn running(&self) -> usize {
        let listed = self.listed();
        listed
            .iter()
            .filter(|row| row.section != Section::Completed)
            .count()
            + self.elsewhere
    }

    /// An acknowledged job is now read from the list, which may filter it out.
    fn answer(&mut self, short: &str, failure: Option<String>) {
        self.pending.retain(|row| row.short != short);
        if let Some(reason) = failure {
            self.notice = Notice::Failed(reason);
        }
    }

    /// Wake for the next frame or a hint's expiry without polling an expired hint.
    fn deadline(&self, now: Instant, refresh: Instant) -> Instant {
        let mut deadline = refresh;
        if !self.reduced_motion
            && self
                .listed()
                .iter()
                .any(|row| row.busy && row.section != Section::Completed)
        {
            let elapsed = now.saturating_duration_since(self.opened);
            let into_frame = elapsed.as_millis() % SPIN.as_millis();
            deadline = deadline.min(now + SPIN - Duration::from_millis(into_frame as u64));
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
        let keys = |keys: &str| {
            let mut named = named(&self.options);
            if named.is_empty() {
                return keys.to_owned();
            }
            named.push(keys.to_owned());
            view::cut(&named.join(" · "), width.saturating_sub(2))
        };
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
            Notice::Failed(reason) => reason.clone(),
            _ if !self.draft.is_empty() => {
                keys("enter to create · esc×2 to clear · ctrl+f to find")
            }
            _ => {
                match self.selection() {
                    None => keys("? for shortcuts"),
                    Some(Selected::Heading(_)) => {
                        keys("enter to collapse · ctrl+x to remove all · ? for shortcuts")
                    }
                    Some(Selected::Job(short)) => {
                        let ended = (self.listed().iter())
                            .any(|row| row.short == short && row.section == Section::Completed);
                        // fixtures/background/slash-background-120x40.json, `idle`.
                        let enter = match () {
                            _ if self.from.as_ref() == Some(&short) => "return",
                            _ if ended => "resume",
                            _ => "open",
                        };
                        keys(&format!(
                            "enter to {enter} · space to reply · ctrl+x to remove · ? for shortcuts"
                        ))
                    }
                }
            }
        }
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
    // The body runs from row 5 to the blank row above the composer's first rule.
    let end = height.saturating_sub(5);
    let listed = view.listed();
    let mut body = Vec::new();
    if listed.is_empty() && view.draft.is_empty() {
        for section in Section::ALL {
            if !body.is_empty() {
                body.push(String::new());
            }
            body.push(format!("  {}", section.title()));
            body.push(format!("  {}", section.description()));
        }
        let introduction = wrap::words(INTRODUCTION, width.saturating_sub(4));
        let first = end.saturating_sub(introduction.len());
        if first >= 5 + body.len() {
            for (offset, line) in introduction.into_iter().enumerate() {
                put(first + offset, format!("  {line}"));
            }
        }
    }
    let selection = view.selection();
    let mark = |selected: bool| if selected { "❯ " } else { "  " };
    let names = (listed.iter()).map(|row| wrap::cells(&row.name)).max();
    let names = names.unwrap_or_default().max(12).min(40.max(width / 3));
    let frame = spinner_frame(
        at.saturating_duration_since(view.opened),
        view.reduced_motion,
    );
    for section in Section::ALL {
        let mut members: Vec<&Row> = (listed.iter().copied())
            .filter(|row| row.section == section)
            .collect();
        if members.is_empty() {
            continue;
        }
        members.sort_by_key(|row| std::cmp::Reverse(row.last_end.unwrap_or(row.created)));
        if !body.is_empty() {
            body.push(String::new());
        }
        let heading = selection == Some(Selected::Heading(section));
        body.push(format!("{}{}", mark(heading), section.title()));
        for row in members {
            let selected = selection == Some(Selected::Job(row.short.clone()));
            body.push(entry(row, mark(selected), names, width, now, frame));
        }
    }
    for (offset, line) in body.into_iter().enumerate().take(end.saturating_sub(5)) {
        put(5 + offset, line);
    }
    let rule = "─".repeat(width);
    put(height.saturating_sub(4), rule.clone());
    let draft = match view.draft.is_empty() {
        true => PLACEHOLDER.to_owned(),
        false => view.draft.text(),
    };
    put(height.saturating_sub(3), format!("❯ {draft}"));
    put(height.saturating_sub(2), rule);
    put(
        height.saturating_sub(1),
        format!("  {}", view.hint(at, width)),
    );
    rows
}

/// A Session's row: the selection mark, its glyph, its name padded to `names` cells and its
/// detail, with its age at the right edge of `width` (agents-filters-120x40.json); a detail too
/// long for the row is cut with an ellipsis.
fn entry(row: &Row, mark: &str, names: usize, width: usize, now: u64, frame: char) -> String {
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
    let name = view::cut(&row.name, names);
    let padding = " ".repeat(names.saturating_sub(wrap::cells(&name)));
    let left = format!("{mark}{} {name}{padding}  ", row.glyph(frame));
    let room = width.saturating_sub(wrap::cells(&left) + age.len());
    let detail = if room > 1 {
        view::cut(&row.detail, room - 1)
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
    match shown(cwd, None, options) {
        Ok(_) => ExitCode::SUCCESS,
        Err(code) => code,
    }
}

/// The view an attached Client of the Session `short` goes to with `/background`
/// (fixtures/background/slash-background-120x40.json, `idle`): `true` when Enter returns to that
/// Session.
pub fn from_session(short: &str) -> Result<bool, ExitCode> {
    shown(None, Some(short), ViewOptions::default())
}

fn shown(
    cwd: Option<String>,
    from: Option<&str>,
    mut options: ViewOptions,
) -> Result<bool, ExitCode> {
    let (Some(profile), Ok(workspace)) = (daemon::Profile::current(), env::current_dir()) else {
        return Err(cli::unsupported());
    };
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
        let ran = consented.and_then(|ending| match ending {
            Some(ending) => Ok(Err(ending.code)),
            None => {
                let mut view = AgentView::new(new_sessions(&workspace, &options));
                view.options = options;
                view.reduced_motion = settings::reduced_motion(&workspace);
                view.from = from.map(str::to_owned);
                view.selected = view.from.clone().map(Selected::Job);
                run(&mut console, &profile, &workspace, filter.as_deref(), view).map(Ok)
            }
        });
        console.close(&[], false)?;
        ran
    });
    match ended {
        Ok(ran) => ran.map_err(ExitCode::from),
        Err(error) => {
            cli::report(format_args!("{COMMAND}: {error}"));
            Err(ExitCode::FAILURE)
        }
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

/// The answer of a dispatch thread: the short id and why it was not dispatched, if it was not.
type Dispatched = (String, Option<String>);

fn run(
    console: &mut Console,
    profile: &daemon::Profile,
    workspace: &Path,
    filter: Option<&Path>,
    mut view: AgentView,
) -> io::Result<bool> {
    console.enter_alternate()?;
    terminal::write(&terminal::title(&format!("{COMMAND} agents")))?;
    let mut terminal = Terminal::new(backend())?;
    let (sender, answers) = mpsc::channel::<Dispatched>();
    let mut refreshed: Option<Instant> = None;
    loop {
        while let Ok((short, failure)) = answers.try_recv() {
            view.answer(&short, failure);
            refreshed = None;
        }
        let now = Instant::now();
        if refreshed.is_none_or(|at| now >= at + REFRESH) {
            let rows = |filter| -> Vec<Row> {
                let sessions = daemon::sessions(profile, filter);
                sessions
                    .iter()
                    .map(|(entry, job)| Row::of(entry, job))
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
        terminal.draw(|frame| {
            let area = frame.area();
            let rows = screen(&view, area.width.into(), area.height.into(), at_ms, now);
            let lines: Vec<Line> = rows.into_iter().map(Line::raw).collect();
            frame.render_widget(Paragraph::new(lines), area);
        })?;
        let deadline = view.deadline(now, refreshed.map_or(now, |at| at + REFRESH));
        let Some(Event::Input(input)) = console.next(Some(deadline))? else {
            continue;
        };
        let now = Instant::now();
        match input {
            Input::Key(Key::CtrlC) => match view.notice {
                Notice::Exit(since) if now < since + EXIT_WINDOW => return Ok(false),
                _ => view.notice = Notice::Exit(now),
            },
            Input::Key(Key::Esc) if view.draft.is_empty() => return Ok(false),
            Input::Key(Key::Esc) => match view.notice {
                Notice::Clear(since) if now < since + EXIT_WINDOW => {
                    view.cleared = Some(view.draft.text());
                    view.draft.clear();
                    view.notice = Notice::Cleared;
                }
                _ => view.notice = Notice::Clear(now),
            },
            Input::Key(Key::CtrlY) if view.draft.is_empty() && view.cleared.is_some() => {
                let text = view.cleared.take().unwrap_or_default();
                view.draft.set(&text, true);
                view.notice = Notice::None;
            }
            Input::Key(Key::Enter) => {
                view.notice = Notice::None;
                let prompt = view.draft.text().trim().to_owned();
                if prompt.is_empty() {
                    let from = view.from.clone().map(Selected::Job);
                    if from.is_some() && view.selection() == from {
                        return Ok(true);
                    }
                    continue;
                }
                view.draft.clear();
                view.cleared = None;
                let options = view.options.words.clone();
                let row = dispatch(workspace, prompt, options, &sender, console.waker());
                view.selected = Some(Selected::Job(row.short.clone()));
                view.pending.push(row);
            }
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

/// Hands `prompt` to the profile's service as a new Session in `workspace`, started with
/// `options`, on a thread of its own, which answers on `answers` and wakes the console; the row it
/// shows until it is listed.
fn dispatch(
    workspace: &Path,
    prompt: String,
    options: Vec<String>,
    answers: &mpsc::Sender<Dispatched>,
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
    };
    let row = Row {
        short: launch.short().to_owned(),
        name: prompt_name(&plain(&prompt)),
        section: Section::Working,
        busy: true,
        detail: plain(&prompt),
        created: launch.created_at,
        ended: None,
        last_end: None,
    };
    let answers = answers.clone();
    let workspace: PathBuf = workspace.to_path_buf();
    thread::spawn(move || {
        let short = launch.short().to_owned();
        let failure = hand_over(&workspace, &launch).err();
        let _ = answers.send((short, failure));
        wake();
    });
    row
}

/// Starts the profile's service when none runs and hands it `launch`; why not, in Ryuzi's words.
pub(super) fn hand_over(workspace: &Path, launch: &Launch) -> Result<(), String> {
    if !crate::workspace_trusted() {
        return Err(format!(
            "Workspace not trusted. Run `{COMMAND}` in {} once and accept the trust prompt, then retry.",
            workspace.display()
        ));
    }
    let profile = daemon::Profile::current().ok_or("no profile folder")?;
    cli::background::start_service(&profile, workspace, || {})
        .and_then(|()| daemon::dispatch(&profile, launch).map(drop))
        .map_err(cli::background::failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPATCH: &str =
        include_str!("../../../../../../tests/fixtures/background/agent-view-dispatch-120x40.json");
    const FILTERS: &str =
        include_str!("../../../../../../tests/fixtures/background/agents-filters-120x40.json");
    const OPTIONS: &str =
        include_str!("../../../../../../tests/fixtures/background/agent-view-options-120x40.json");
    /// What the tests' new Sessions start with, in place of the recording's `Opus 5.5 · medium
    /// effort · ~\ws` (ADR 0001: the Model's id unchanged).
    const NEW_SESSIONS: &str = r"claude-opus-5-5 · medium effort · ~\ws";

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

    fn shown(view: &AgentView, now: u64, at: Instant) -> Vec<String> {
        screen(view, 120, 40, now, at)
    }

    fn view() -> AgentView {
        AgentView::new(NEW_SESSIONS.into())
    }

    /// The view's rows go to a Paragraph, whose backend prints a control character as it is.
    #[test]
    fn no_control_character_reaches_the_view() {
        let mut view = AgentView::new("m\x1b]52;c;cnl1emk=\x07 \u{202e}ws".into());
        view.notice = Notice::Failed("no\x1b[7Copen".into());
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
                        section: Section::Working,
                        busy: false,
                        detail: "AVO_DONE".into(),
                        created: 0,
                        ended: None,
                        last_end: None,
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
                section: Section::Working,
                busy: false,
                detail: prompt.into(),
                created: 10_000,
                ended: None,
                last_end: None,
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

    /// The seeded Sessions of agents-filters-120x40.json as rows: `{short}` in `{ws}`, idle,
    /// named by its label, and `{short2}` in `{ws2}`, eight seconds younger.
    fn filtered(short_stopped: bool) -> Vec<Row> {
        let short = Row {
            short: "0c12c12c".into(),
            name: "ok".into(),
            section: Section::Working,
            busy: false,
            detail: "BG_FILTER_DONE".into(),
            created: 100_000,
            ended: None,
            last_end: None,
        };
        let second = Row {
            short: "1d23d23d".into(),
            name: "BG_FILTER_ACTIVE".into(),
            section: Section::Working,
            busy: true,
            detail: "starting…".into(),
            created: 108_000,
            ended: None,
            last_end: None,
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
