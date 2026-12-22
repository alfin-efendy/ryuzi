//! Teammates in the shell (F12 R62; ADR 0094): their rows under the footer beside the
//! sub-agents', the messages and idle notices that start the lead's Turns, the view of one
//! teammate and the line typed to it (fixtures/background/team-in-process-120x40.json).

use super::*;
use crate::application::tools::team::{self, Said, Team, Teammate};
use std::cell::Cell;
use std::collections::HashMap;

/// How long a stopped teammate's row stays (t-kill: there 1.5 s after the stop, gone by 5 s).
const STOPPED_ROW: Duration = Duration::from_secs(3);
/// How long the notice of started teammates shows (chunk-7efwbsvy.js, `teammate-spawn`): it
/// waits behind every other notice, and its time begins when it is first drawn (t-life, where it
/// shows at `noted`, after the effort notice).
const NOTICE: Duration = Duration::from_secs(5);

/// The Session's teammates as the shell last saw them.
#[derive(Default)]
pub(super) struct Mates {
    pub(super) team: Team,
    shown: Vec<Teammate>,
    /// The teammates in the form the footer lists a sub-agent.
    pub(super) rows: Vec<tools::Background>,
    /// How many teammates the notice counts, and since when it shows.
    started: usize,
    shown_since: Cell<Option<Instant>>,
    /// The teammates stopped here whose rows stay for a moment: when, and whether it was idle.
    pub(super) stopped: HashMap<String, (Instant, bool)>,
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
        if members == self.shown {
            return false;
        }
        self.rows = members.iter().map(Teammate::listed).collect();
        self.shown = members;
        true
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

    /// The stopped rows whose time is up.
    pub(super) fn expired(&mut self, now: Instant) -> Vec<String> {
        let expired: Vec<String> = (self.stopped.iter())
            .filter(|(_, (at, _))| now.saturating_duration_since(*at) >= STOPPED_ROW)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &expired {
            self.stopped.remove(id);
        }
        expired
    }

    /// When the screen next changes on its own for the teammates.
    pub(super) fn deadline(&self, now: Instant) -> Option<Instant> {
        let notice = self.shown_since.get().map(|since| since + NOTICE);
        let stopped = self.stopped.values().map(|(at, _)| *at + STOPPED_ROW);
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
        self.agents.mates.refresh(now);
        let at = transcript.len();
        for row in team::mail_rows(&prompt).into_iter().flatten() {
            transcript.push(Entry::Wrapped(web_permission_text(&row, true).into_owned()));
        }
        self.start_notice(prompt.clone(), vec![prompt], at, now)
    }
}

/// The rows of a teammate's view, above the composer: its name, its task and what was said to it
/// and by it (t-view, `view` and `sent`).
pub(in super::super) fn view_rows(member: &Teammate, width: usize) -> Vec<String> {
    let pointer = super::super::glyphs::glyphs().pointer;
    let message = |from: &str| format!("\u{203a} Message from @{from} (ctrl+o to expand)");
    let mut rows = vec![format!("Viewing @{} \u{b7} esc to return", member.name)];
    let prompt = web_permission_text(&member.prompt, true);
    rows.extend(wrap::hard(&prompt, width));
    rows.push(String::new());
    for said in &member.said {
        rows.push(String::new());
        match said {
            Said::From(from) => rows.push(message(&web_permission_text(from, false))),
            Said::Typed(line) => {
                let line = web_permission_text(line, true);
                rows.extend(wrap::hard(&format!("{pointer} {line}"), width));
            }
            Said::Reply(text) => {
                let text = web_permission_text(text, true).into_owned();
                rows.extend(Entry::reply(text).rows(width));
            }
        }
    }
    rows
}
