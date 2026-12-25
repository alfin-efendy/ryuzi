//! Teammates in the shell (F12 R62; ADR 0093): their rows under the footer beside the
//! sub-agents', the messages and idle notices that start the lead's Turns, the view of one
//! teammate and the line typed to it (fixtures/background/team-in-process-120x40.json).

use super::subagent_view::Said;
use super::*;
use crate::application::tools::team::{self, Team, Teammate};
use std::cell::Cell;
use std::collections::HashMap;

/// How long a stopped teammate's row stays (t-kill: there 1.5 s after the stop, gone by 5 s).
const STOPPED_ROW: Duration = Duration::from_secs(3);
/// How long the notice of started teammates shows (chunk-7efwbsvy.js, `teammate-spawn`): it
/// waits behind every other notice, and its time begins when it is first drawn (t-life, where it
/// shows at `noted`, after the effort notice).
const NOTICE: Duration = Duration::from_secs(5);

/// A teammate stopped here, as its row tells it.
pub(super) struct Stopped {
    at: Instant,
    idle: bool,
    /// How long its last Turn had run.
    elapsed: Duration,
}

impl Stopped {
    pub(super) fn now(member: &Teammate) -> Stopped {
        Stopped {
            at: Instant::now(),
            idle: member.idle,
            elapsed: member.turn_started.elapsed(),
        }
    }

    /// Whether the stop cut a Turn.
    pub(super) fn at_work(&self) -> bool {
        !self.idle
    }

    pub(super) fn word(&self) -> String {
        match self.idle {
            true => "stopped".to_owned(),
            false => format!("stopped \u{b7} {}", duration(self.elapsed)),
        }
    }
}

/// The Session's teammates as the shell last saw them.
#[derive(Default)]
pub(super) struct Mates {
    pub(super) team: Team,
    shown: Vec<Teammate>,
    /// The teammates in the form the footer lists a sub-agent, a stopped one in its place until
    /// its row goes.
    pub(super) rows: Vec<tools::Background>,
    /// How many teammates the notice counts, and since when it shows.
    started: usize,
    shown_since: Cell<Option<Instant>>,
    /// What each teammate with a row said and did so far, for its view, by agent ID.
    pub(super) said: HashMap<String, Arc<Mutex<Said>>>,
    /// The teammates stopped here whose rows stay for a moment, by agent ID.
    pub(super) stopped: HashMap<String, Stopped>,
    /// When the first Turn began whose completion row waits for the roster to empty.
    pub(super) worked_since: Option<Instant>,
}

impl Mates {
    pub(super) fn new(team: Team) -> Mates {
        Mates {
            team,
            ..Mates::default()
        }
    }

    /// Reads the roster again: whether what the screen shows of it changed.
    pub(super) fn refresh(&mut self, now: Instant) -> bool {
        let members = self.team.members();
        let new = members
            .iter()
            .filter(|member| !self.shown.iter().any(|seen| seen.id == member.id))
            .count();
        if new > 0 {
            if self.notice_over(now) {
                self.started = 0;
            }
            self.started += new;
            self.shown_since.set(None);
        }
        let stopped = self.stopped.len();
        (self.stopped).retain(|_, row| now.saturating_duration_since(row.at) < STOPPED_ROW);
        if members == self.shown && stopped == self.stopped.len() {
            return false;
        }
        let member = |id: &str| members.iter().find(|member| member.id == id);
        let mut rows = Vec::new();
        for row in std::mem::take(&mut self.rows) {
            match member(&row.task.id) {
                Some(member) => rows.push(member.listed()),
                None if self.stopped.contains_key(&row.task.id) => rows.push(row),
                None => {}
            }
        }
        for member in &members {
            if !rows.iter().any(|row| row.task.id == member.id) {
                rows.push(member.listed());
            }
        }
        self.rows = rows;
        self.shown = members;
        true
    }

    /// Whether agent `id` has a row here, as a teammate or a stopped one.
    pub(super) fn lists(&self, id: &str) -> bool {
        self.rows.iter().any(|row| row.task.id == id)
    }

    /// Takes the row of the stopped teammate `id` away: whether it was one.
    pub(super) fn clear(&mut self, id: &str) -> bool {
        let stopped = self.stopped.remove(id).is_some();
        if stopped {
            self.rows.retain(|row| row.task.id != id);
        }
        stopped
    }

    pub(super) fn member(&self, id: &str) -> Option<&Teammate> {
        self.shown.iter().find(|member| member.id == id)
    }

    /// The widest name on the roster, which the footer pads the names to (t-names).
    pub(super) fn name_width(&self) -> usize {
        let names = self.shown.iter().map(|member| wrap::cells(&member.name));
        names.max().unwrap_or(0)
    }

    pub(super) fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    /// The completion row that waited for the roster to empty, now that it has
    /// (team-in-process-120x40.json, t-kill and t-stop).
    pub(super) fn completion(&mut self, preferences: &Preferences) -> Option<Entry> {
        if !self.is_empty() {
            return None;
        }
        let since = self.worked_since.take()?;
        let clock = preferences.clock(false);
        Some(Entry::Row(worked_row(since.elapsed(), &clock)))
    }

    fn notice_over(&self, now: Instant) -> bool {
        let since = self.shown_since.get();
        since.is_some_and(|since| now.saturating_duration_since(since) >= NOTICE)
    }

    /// '1 teammate started', asked for only when no other notice shows.
    fn notice(&self, now: Instant) -> Option<String> {
        if self.started == 0 || self.notice_over(now) {
            return None;
        }
        if self.shown_since.get().is_none() {
            self.shown_since.set(Some(now));
        }
        Some(match self.started {
            1 => "1 teammate started".to_owned(),
            count => format!("{count} teammates started"),
        })
    }

    /// When the screen next changes on its own for the teammates.
    pub(super) fn deadline(&self, now: Instant) -> Option<Instant> {
        let notice = self.shown_since.get().map(|since| since + NOTICE);
        let stopped = self.stopped.values().map(|row| row.at + STOPPED_ROW);
        notice
            .into_iter()
            .chain(stopped)
            .filter(|at| *at > now)
            .min()
    }
}

impl Conversation {
    pub(in super::super) fn teammate_notice(&self) -> Option<String> {
        self.agents.mates.notice(Instant::now())
    }

    /// The teammate whose view is open.
    pub(in super::super) fn viewed_teammate(&self) -> Option<&Teammate> {
        let task = self.agent_view()?;
        self.agents.mates.member(&task.task.id)
    }

    /// The name the viewed agent goes by: a teammate's, or the one its call gave a sub-agent.
    pub(in super::super) fn viewed_name(&self) -> Option<&str> {
        let task = self.agent_view()?;
        let child = task.launched.as_ref()?;
        match self.agents.mates.lists(&task.task.id) {
            true => Some(&child.kind),
            false => child.name.as_deref(),
        }
    }

    /// The rows over the splash header of a teammate's view, `width` cells wide: its name and its
    /// task (team-in-process-120x40.json, t-view `key-view`).
    pub(in super::super) fn teammate_head(&self, width: usize) -> Option<Laid> {
        let task = self.agent_view()?;
        let mate = self.agents.mates.lists(&task.task.id);
        let child = task.launched.as_ref().filter(|_| mate)?;
        let name = web_permission_text(&child.kind, false);
        let mut rows = Laid::from(vec![format!("Viewing @{name} \u{b7} esc to return")]);
        // A selection takes the task from its first cell
        // (fixtures/terminal/background-wraps-copy-120x40.json, mate).
        let prompt = web_permission_text(&child.prompt, true);
        rows.append(Laid::wrapped(&prompt, width, "", "").selectable());
        Some(rows)
    }

    /// Sends `line`, typed in the view of a teammate, to it as its next prompt.
    pub(in super::super) fn message_teammate(&mut self, line: String) {
        if let Some(id) = self.viewed_teammate().map(|member| member.id.clone()) {
            self.agents.mates.team.type_to(&id, line);
        }
    }

    /// With no Turn running, what waits for the lead from its team draws its rows and starts one
    /// Turn that carries it all. Reports whether it drew a row.
    pub(super) fn notify_team(&mut self, now: Instant, transcript: &mut Vec<Entry>) -> bool {
        let Some(prompt) = self.agents.mates.team.take_mail() else {
            return false;
        };
        // The roster the rows speak of is the one the footer shows with them.
        self.agents.refresh_mates(now);
        let at = transcript.len();
        transcript.extend(mail_entries(&prompt).into_iter().flatten());
        let hooks = self.turn_hooks();
        self.settle_waiting(transcript);
        self.send_unprompted(vec![prompt], at, hooks, now);
        self.show_stop_rows(transcript);
        true
    }
}

/// What the team's mail of `prompt` draws in the lead's transcript, when it is such a prompt.
pub(super) fn mail_entries(prompt: &str) -> Option<Vec<Entry>> {
    Some(team::mail_rows(prompt)?.into_iter().map(entry).collect())
}

/// What the prompt of a teammate's Turn draws in its view: the messages it brought, under a blank
/// row more than an entry has, or the line the person typed (teammate-view-tools-120x40.json,
/// mate-turns-run-1).
pub(super) fn received(prompt: &str) -> Vec<Entry> {
    match team::received(prompt) {
        Some(told) => {
            let gap = Entry::Rows(Vec::new());
            let messages = told.into_iter().map(entry);
            std::iter::once(gap).chain(messages).collect()
        }
        None => {
            let line = web_permission_text(prompt, true).into_owned();
            vec![Entry::prompt(line, Vec::new())]
        }
    }
}

/// How a transcript shows one thing a team's mail told.
fn entry(told: team::Told) -> Entry {
    let shown = |text: &str| web_permission_text(text, true).into_owned();
    match told {
        team::Told::Row(row) => Entry::Wrapped(shown(&row)),
        team::Told::Message {
            from,
            summary,
            text,
        } => Entry::PeerMessage {
            name: shown(&from),
            summary: Some(summary),
            body: text,
        },
        team::Told::Framed { title, parts } => Entry::Framed {
            title: shown(&title),
            parts: parts
                .into_iter()
                .map(|part| match part {
                    team::Part::Text(text) => team::Part::Text(shown(&text)),
                    team::Part::Ruled(text) => team::Part::Ruled(shown(&text)),
                    team::Part::Gap => team::Part::Gap,
                })
                .collect(),
        },
    }
}
