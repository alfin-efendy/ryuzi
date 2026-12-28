//! A background Session's job, kept up to date with what the Session asks about itself after each
//! Turn (F12 R55): where it stands and what to call it. While the Session's process runs it is the
//! only one that writes the job (ADR 0089, "One writer").

use super::*;
use crate::adapters::input::debug::{self, Level};
use crate::adapters::output::daemon;
use crate::application::chat::TitleRoute;
use crate::application::job_report::{Ended, Report, Reports};
use crate::domain::background::{self, Carried, Restarting};
use crate::domain::job_report;
use crate::domain::wakeup::Pending;
use serde_json::Value;

/// How long a changed mode or wake-up that the job did not take waits for its next try.
const AGAIN: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct JobReports {
    reports: Reports,
    /// The Session the job was launched for, whatever conversation its shell went on to.
    session: String,
    /// The conversation the shell has open.
    pub(super) open: String,
    /// The conversation the job names.
    named: String,
    /// The permission mode the Session has, as far as the job is to know.
    mode: Option<Mode>,
    /// When a mode the job did not take may be tried again.
    mode_again: Option<Instant>,
    /// The pending wake-up of a /loop that the job's folder keeps.
    wake_up: Option<Pending>,
    /// When a change of it that the folder did not take may be tried again.
    wake_up_again: Option<Instant>,
    /// What the job's folder keeps, as this process left it, of what the Session's shell sent along,
    /// and when a change of it may be tried again.
    carried: Option<Carried>,
    carried_again: Option<Instant>,
    /// The accounts the Session was put on, as they were last looked at.
    accounts: Vec<(String, String)>,
    /// What tells the Model, with the next prompt, of a wake-up whose time passed before this
    /// process took the Session over.
    pub(super) passed: Option<String>,
    /// The service restarted the Session, and its job does not say yet that it is at its prompt.
    restarted: bool,
    /// The name the job was given, until the Session's registration takes it.
    given: Option<String>,
    /// The job's name, which its Session shows until the user names it or goes on to another
    /// conversation.
    name: Option<String>,
    /// The job says what the running Turn was asked, so it is to say what came of it.
    asked: bool,
    /// The person replied from the agent view, so the next Turn's prompt goes on the job.
    replied: bool,
}

impl JobReports {
    /// Another conversation has taken the Session's place: the job's name is shown no more
    /// (chunk-6sn3r9zx.js `standaloneAgentContext`), and nothing is told of the wake-up of the
    /// one left.
    pub(super) fn leave_conversation(&mut self) {
        self.name = None;
        self.passed = None;
    }

    /// The prompt that was to tell the Model of a passed wake-up with `notice` was not sent: the
    /// next one tells it.
    pub(super) fn untold(&mut self, notice: Option<String>) {
        self.passed = notice.or(self.passed.take());
    }

    /// Whether reports may still come.
    pub(super) fn is_open(&self) -> bool {
        self.reports.is_open()
    }

    /// The request of `running`, a Turn of the job `job`, is being sent: the job works again,
    /// when its Session will be asked where it stands or has been before. One that waited for a
    /// prompt, or was replied to in the agent view, says that prompt until the Turn ends
    /// (agent-view-actions-120x40.json).
    pub(super) fn turn_sent(&mut self, job: Option<&str>, running: &Running) {
        let (Some(job), Some(route)) = (job, &running.report) else {
            return;
        };
        let prompt = running
            .prompt
            .as_ref()
            .map(Draft::request)
            .unwrap_or_default();
        self.reports.turn_started(&prompt);
        let record = daemon::Profile::current().and_then(|it| daemon::job(&it, job));
        let is = |of: fn(&Value) -> bool| record.as_ref().is_some_and(of);
        self.asked = std::mem::take(&mut self.replied) || is(background::awaits_prompt);
        if self.asked {
            self.write(job, |record, _| job_report::prompted(record, &prompt));
        } else if route.may_help() || is(job_report::stands) {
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
    /// The job's `record` as its shell found it when it opened the conversation `opened`. A job
    /// that names another conversation is not this Session's, and is left as it is.
    pub(in super::super) fn found_job(&mut self, opened: &str, record: &Value) {
        let own = record["sessionId"].as_str();
        let own = own.filter(|_| background::conversation(record) == Some(opened));
        own.unwrap_or(opened)
            .clone_into(&mut self.job_reports.session);
        opened.clone_into(&mut self.job_reports.open);
        opened.clone_into(&mut self.job_reports.named);
        self.job_reports.restarted = record["state"] == "resuming";
        let name = record["name"].as_str().filter(|name| !name.is_empty());
        self.job_reports.name = name.map(str::to_owned);
    }

    /// The id of the Session the job was launched for.
    pub(in super::super) fn job_session(&self) -> &str {
        &self.job_reports.session
    }

    /// Puts the conversation the shell has open on the job, which a wake and a restart then open:
    /// at once after /clear, and after /resume once a Turn has ended there
    /// (background-wake-120x40.json `expected.conversation`).
    pub(super) fn name_conversation(&mut self) {
        let reports = &mut self.job_reports;
        let Some(job) = (self.job.as_ref()).filter(|_| reports.open != reports.named) else {
            return;
        };
        match daemon::record_conversation(job, &reports.session, &reports.open) {
            Ok(()) => reports.named.clone_from(&reports.open),
            Err(error) => debug::log(
                Level::Warn,
                &format!("[job] {job} still names its earlier conversation: {error}"),
            ),
        }
    }

    /// The name on the composer's rule: the user's, or else the job's (attach-120x40.json
    /// `launches[0].steps[1]`), or else that of the agent the conversation runs as
    /// (agent-options-120x40.json, start). That a name goes before the agent's is read from source
    /// (chunk-kjvk014p.js, `oa`).
    pub(in super::super) fn shown_name(&self) -> Option<String> {
        let name = self.session_name.as_ref();
        name.or(self.job_reports.name.as_ref())
            .or(self.agent.as_ref())
            .cloned()
    }

    /// What the header's row under the Model shows with the folder shown as `folder`: the agent
    /// the conversation runs as stands before it (agent-options-120x40.json, start). A hidden
    /// folder leaves the agent alone, which is not recorded.
    pub(in super::super) fn place(&self, folder: String) -> String {
        match &self.agent {
            None => folder,
            Some(agent) if folder.is_empty() => format!("@{agent}"),
            Some(agent) => format!("@{agent} · {folder}"),
        }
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

    /// Keeps a permission mode changed since the last call on the job, whose Session a wake or a
    /// restart then starts in it (background-wake-120x40.json `expected.mode`).
    pub(in super::super) fn note_mode(&mut self, now: Instant) {
        let mode = self.mode();
        let known = *self.job_reports.mode.get_or_insert(mode);
        let waits = (self.job_reports.mode_again).is_some_and(|again| now < again);
        let Some(job) = (self.job.as_ref()).filter(|_| known != mode && !waits) else {
            return;
        };
        match daemon::record_mode(job, &self.job_reports.session, mode) {
            Ok(()) => self.job_reports.mode = Some(mode),
            Err(error) => {
                let message = format!("[job] {job} still keeps its earlier mode: {error}");
                debug::log(Level::Warn, &message);
                self.job_reports.mode_again = Some(now + AGAIN);
            }
        }
    }

    /// Keeps the pending wake-up of a dynamic /loop in the job's folder as it is now, for the
    /// process that takes the Session over (loop-lifetime-120x40.json, job-pending).
    pub(in super::super) fn note_wake_up(&mut self, now: Instant) {
        let Some(job) = &self.job else {
            return;
        };
        let pending = tools::judged(&self.judgement).pending_wake_up();
        let reports = &mut self.job_reports;
        let waits = reports.wake_up_again.is_some_and(|again| now < again);
        if pending == reports.wake_up || waits {
            return;
        }
        match daemon::keep_wake_up(job, &reports.session, pending.as_ref()) {
            Ok(()) => reports.wake_up = pending,
            Err(error) => {
                let message = format!("[job] {job} still keeps its earlier wake-up: {error}");
                debug::log(Level::Warn, &message);
                reports.wake_up_again = Some(now + AGAIN);
            }
        }
    }

    /// Keeps in the job's folder, for the process that takes the Session over, what is left of what
    /// its shell sent along ([`Conversation::carried`]), and the account that a limit moved the
    /// Session to since, in a job of any kind. Until the Session has its conversation on
    /// disk that process starts as this one did, and needs all of it; until the conversation holds
    /// what a Turn tells of ended work, that process is to tell it.
    pub(in super::super) fn note_carried(&mut self, now: Instant) {
        self.drop_what_was_taken_back();
        self.note_accounts();
        let untold = (self.running.as_ref()).is_some_and(|running| running.untold);
        let kept = self.session_kept() && !untold;
        let (Some(job), Some(carried)) = (&self.job, &self.carried) else {
            return;
        };
        let reports = &mut self.job_reports;
        let waits = reports.carried_again.is_some_and(|again| now < again);
        if !kept || waits || reports.carried.as_ref() == Some(carried) {
            return;
        }
        let written = daemon::Profile::current()
            .ok_or_else(|| std::io::Error::other("no profile directory"))
            .and_then(|profile| daemon::keep_carried(&profile, job, carried));
        match written {
            Ok(()) => reports.carried = Some(carried.clone()),
            Err(error) => {
                let message = format!("[job] {job} still keeps what its shell sent: {error}");
                debug::log(Level::Warn, &message);
                reports.carried_again = Some(now + AGAIN);
            }
        }
    }

    /// Looks at the accounts of a background Session again, when it was put on another one.
    fn note_accounts(&mut self) {
        let selected = self.chat.selected_ids();
        if self.job.is_none() || selected == self.job_reports.accounts {
            return;
        }
        self.job_reports.accounts = selected;
        let accounts = self.chat.accounts_in_use();
        match &mut self.carried {
            Some(carried) => carried.accounts = accounts,
            None if accounts.is_empty() => {}
            None => {
                self.carried = Some(Carried {
                    accounts,
                    ..Carried::default()
                });
            }
        }
    }

    /// Takes over the wake-up the process before this one left pending in the Session of the
    /// conversation `history`. One whose time passed does not run: a row says so and the next
    /// prompt tells the Model (loop-lifetime-120x40.json, job-due).
    pub(in super::super) fn take_over_wake_up(
        &mut self,
        history: &[Message],
        transcript: &mut Vec<Entry>,
    ) {
        let kept = self.job.as_deref().and_then(daemon::kept_wake_up);
        let (Some(kept), Some((actions, _))) = (kept, &self.actions) else {
            return;
        };
        let mut actions = actions.lock().unwrap_or_else(|p| p.into_inner());
        let passed = actions.take_over_wakeup(&kept, history, process::now_ms() as i64);
        drop(actions);
        if let Some(passed) = passed {
            transcript.push(Entry::Wrapped(format!("● {}", passed.summary)));
            self.job_reports.passed = Some(passed.notice);
        }
        self.job_reports.wake_up = tools::judged(&self.judgement).pending_wake_up();
    }

    /// Asks about `turn`, which ran to its end on `route`, for a background Session's job.
    pub(super) fn report_turn(&mut self, route: Option<TitleRoute>, turn: &tools::Turn) {
        let (Some(job), Some(route)) = (&self.job, route) else {
            return;
        };
        if std::mem::take(&mut self.job_reports.asked) && !route.may_help() {
            let reply = job_report::unread(&turn.reply.text);
            let said = |record: &mut Value, now| job_report::assessed(record, &reply, now);
            self.job_reports.write(job, said);
        }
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

    /// The oldest line the person replied from the agent view. The job says it at once, also while
    /// a Turn runs (agent-view-actions-120x40.json, `busy-sent`) and when it is a command
    /// (agent-view-leaving-120x40.json, `commands-idle`).
    pub(in super::super) fn take_reply(&mut self) -> Option<String> {
        let reply = self.peers.as_ref()?.take_reply()?;
        if let Some(job) = &self.job {
            self.job_reports.replied = true;
            self.job_reports.asked |= self.running.is_some();
            if !self.asking() {
                (self.job_reports).write(job, |record, _| job_report::prompted(record, &reply));
            }
        }
        Some(reply)
    }

    /// The name the job was given since the last call.
    pub(in super::super) fn take_job_name(&mut self) -> Option<String> {
        self.job_reports.given.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::credentials::Memory;
    use crate::adapters::output::profile::data_dir;
    use serde_json::json;

    /// A job that cannot be written is not read again with each frame: a changed mode it did not
    /// take waits for its next try.
    #[test]
    fn a_mode_its_job_did_not_take_is_tried_again_later() {
        let chat = Chat::new(Vec::new(), Box::new(Memory::default()));
        let mut view = Conversation::new(chat, None, Box::new(|_| Ok(())));
        let session = "75000002-1111-4222-8333-000000000075";
        let job = json!({
            "short": &session[..8], "sessionId": session, "cwd": "ws", "state": "working",
            "detail": "", "template": "bg", "intent": "", "createdAt": 1, "updatedAt": 1
        });
        view.job = Some(session[..8].to_owned());
        view.found_job(session, &job);
        let now = Instant::now();
        view.note_mode(now);
        view.cycle_mode();
        view.note_mode(now);

        // From here on the record can be written.
        let folder = data_dir().unwrap().join("jobs").join(&session[..8]);
        std::fs::create_dir_all(&folder).unwrap();
        let state = folder.join("state.json");
        std::fs::write(&state, job.to_string()).unwrap();
        let kept = || {
            let job = std::fs::read_to_string(&state).unwrap();
            serde_json::from_str::<Value>(&job).unwrap()["respawnFlags"].clone()
        };
        view.note_mode(now + AGAIN - Duration::from_millis(1));
        assert_eq!(kept(), Value::Null);
        view.note_mode(now + AGAIN);
        assert_eq!(kept(), json!(["--permission-mode", "acceptEdits"]));
    }
}
