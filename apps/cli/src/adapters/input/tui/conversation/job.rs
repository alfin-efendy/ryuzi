//! A background Session's job, kept up to date with what the Session asks about itself after each
//! Turn (F12 R55): where it stands and what to call it.

use super::*;
use crate::adapters::output::daemon;
use crate::application::chat::TitleRoute;
use crate::application::job_report::{Ended, Report, Reports};
use crate::domain::job_report;

#[derive(Default)]
pub(super) struct JobReports {
    reports: Reports,
    /// The Session of the last Turn that was sent.
    session: String,
    /// The name the job was given, until the Session's registration takes it.
    given: Option<String>,
}

impl JobReports {
    /// Whether reports may still come.
    pub(super) fn is_open(&self) -> bool {
        self.reports.is_open()
    }

    /// The request of `running`, a Turn of the job `job`, is being sent: the job works again,
    /// when its Session will be asked where it stands.
    pub(super) fn turn_sent(&mut self, job: Option<&str>, running: &Running) {
        let (Some(job), Some(route)) = (job, &running.report) else {
            return;
        };
        let prompt = running.prompt.as_ref().map(Draft::request);
        self.reports.turn_started(&prompt.unwrap_or_default());
        let Some(session) = route.session_id() else {
            return;
        };
        session.clone_into(&mut self.session);
        if route.may_help() {
            let _ = daemon::update_job(job, session, |record, _| job_report::resumed(record));
        }
    }
}

impl Conversation {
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
            let session = &self.job_reports.session;
            match report {
                Report::Assessed(assessment) => {
                    let _ = daemon::update_job(job, session, |record, now| {
                        job_report::assessed(record, &assessment, now);
                    });
                }
                // A name the user gave meanwhile stands.
                Report::Named(name) if self.session_name.is_none() => {
                    let mut taken = false;
                    let written = daemon::update_job(job, session, |record, _| {
                        if record["name"].as_str().is_none_or(str::is_empty) {
                            record["name"] = name.as_str().into();
                            record["nameSource"] = "auto".into();
                            taken = true;
                        }
                    });
                    if written.is_ok() && taken {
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
