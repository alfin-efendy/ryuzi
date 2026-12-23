//! A background Session's job, kept up to date with what the Session asks about itself after each
//! Turn (F12 R55): where it stands and what to call it. While the Session's process runs it is the
//! only one that writes the job (ADR 0089, "One writer").

use super::*;
use crate::adapters::input::debug::{self, Level};
use crate::adapters::output::daemon;
use crate::application::chat::TitleRoute;
use crate::application::job_report::{Ended, Report, Reports};
use crate::domain::background::{self, Restarting};
use crate::domain::job_report;
use serde_json::Value;

#[derive(Default)]
pub(super) struct JobReports {
    reports: Reports,
    /// The Session the job was launched for, whatever conversation its shell went on to.
    session: String,
    /// The service restarted the Session, and its job does not say yet that it is at its prompt.
    restarted: bool,
    /// The name the job was given, until the Session's registration takes it.
    given: Option<String>,
    /// The job's name, which its Session shows until the user names it or goes on to another
    /// conversation.
    name: Option<String>,
}

impl JobReports {
    /// Shows the job's name no more: another conversation has taken the Session's place
    /// (chunk-6sn3r9zx.js `standaloneAgentContext`).
    pub(super) fn hide_name(&mut self) {
        self.name = None;
    }

    /// Whether reports may still come.
    pub(super) fn is_open(&self) -> bool {
        self.reports.is_open()
    }

    /// The request of `running`, a Turn of the job `job`, is being sent: the job works again,
    /// when its Session will be asked where it stands or has been before.
    pub(super) fn turn_sent(&mut self, job: Option<&str>, running: &Running) {
        let (Some(job), Some(route)) = (job, &running.report) else {
            return;
        };
        let prompt = running.prompt.as_ref().map(Draft::request);
        self.reports.turn_started(&prompt.unwrap_or_default());
        let stands = || {
            let record = daemon::Profile::current().and_then(|it| daemon::job(&it, job));
            record.is_some_and(|record| job_report::stands(&record))
        };
        if route.may_help() || stands() {
            self.write(job, |record, _| job_report::resumed(record));
        }
    }

    /// Rewrites the record of the job `job` as `change` leaves it; whether it could.
    fn write(&self, job: &str, change: impl FnOnce(&mut Value, u64)) -> bool {
        let written = daemon::update_job(job, &self.session, change);
        if let Err(error) = &written {
            debug::log(Level::Warn, &format!("[job] {job} not updated: {error}"));
        }
        written.is_ok()
    }
}

impl Conversation {
    /// The job's `record` as the Session `session` found it when its shell opened.
    pub(in super::super) fn found_job(&mut self, session: &str, record: &Value) {
        session.clone_into(&mut self.job_reports.session);
        self.job_reports.restarted = record["state"] == "resuming";
        let name = record["name"].as_str().filter(|name| !name.is_empty());
        self.job_reports.name = name.map(str::to_owned);
    }

    /// The name on the composer's rule: the user's, or else the job's (attach-120x40.json
    /// `launches[0].steps[1]`).
    pub(in super::super) fn shown_name(&self) -> Option<String> {
        let name = self.session_name.as_ref();
        name.or(self.job_reports.name.as_ref()).cloned()
    }

    /// The name of a background Session's job while the Session asks its user something: it stands
    /// under the question (bg-worktree-permission.json `expected.attach.steps[0].rows["39"]`).
    pub(in super::super) fn name_under_question(&self) -> Option<String> {
        let shows = self.job.is_some() && self.asking();
        self.shown_name().filter(|_| shows)
    }

    /// Puts on the job, once after a restart, that the Session is at its prompt again
    /// (agents-list-piped.json `expected.afterRestart.jobStates`).
    pub(in super::super) fn note_restarted(&mut self) {
        if !self.job_reports.restarted || self.busy() || self.asking() {
            return;
        }
        self.job_reports.restarted = false;
        if let Some(job) = &self.job {
            self.job_reports.write(job, |record, now| {
                *record = background::restarting(record, Restarting::Running, now);
            });
        }
    }

    /// Asks about `turn`, which ran to its end on `route`, for a background Session's job.
    pub(super) fn report_turn(&mut self, route: Option<TitleRoute>, turn: &tools::Turn) {
        let (Some(job), Some(route)) = (&self.job, route) else {
            return;
        };
        let profile = daemon::Profile::current();
        let Some(record) = profile.and_then(|profile| daemon::job(&profile, job)) else {
            return;
        };
        let text = |key: &str| record[key].as_str().unwrap_or_default();
        let ended = Ended {
            intent: text("intent").to_owned(),
            named: self.session_name.is_some() || !text("name").is_empty(),
            taken: daemon::names_in_use(job),
            reply: turn.reply.text.clone(),
            messages: turn.messages.clone(),
        };
        self.job_reports.reports.turn_ended(route, ended);
    }

    /// Puts the reports that have arrived on the job. Whether any has.
    pub(super) fn follow_job(&mut self) -> bool {
        let Some(job) = &self.job else {
            return false;
        };
        let mut took = false;
        while let Some(report) = self.job_reports.reports.take() {
            took = true;
            match report {
                Report::Assessed(assessment) => {
                    self.job_reports.write(job, |record, now| {
                        job_report::assessed(record, &assessment, now);
                    });
                }
                // A name the user gave meanwhile stands.
                Report::Named(name) if self.session_name.is_none() => {
                    let mut taken = false;
                    let written = self.job_reports.write(job, |record, _| {
                        if record["name"].as_str().is_none_or(str::is_empty) {
                            record["name"] = name.as_str().into();
                            record["nameSource"] = "auto".into();
                            taken = true;
                        }
                    });
                    if written && taken {
                        // It also takes the place of the Session's title
                        // (chunk-apeq4vjx.js `z6o`).
                        self.session_title = Some(name.clone());
                        self.unrecorded_title = Some(name.clone());
                        self.job_reports.name = Some(name.clone());
                        self.job_reports.given = Some(name);
                    }
                }
                Report::Named(_) => {}
            }
        }
        took
    }

    /// The name the job was given since the last call.
    pub(in super::super) fn take_job_name(&mut self) -> Option<String> {
        self.job_reports.given.take()
    }
}
