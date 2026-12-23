//! A background Session's requests about itself after a Turn (F12 R55), on the Provider that
//! answered the Turn (ADR 0007): where its job stands, asked again once when the reply is not the
//! object, and then, for a Session without a name, what to call it.

use super::chat::{Outgoing, TitleRoute};
use super::retry::Interrupt;
use crate::domain::job_report::{self, Assessment};
use crate::domain::session::Message;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Instant;

/// The names asked for while each one given is taken.
const NAMES: usize = 3;

/// The Turn that ended, as the requests tell it.
pub struct Ended {
    /// What the job was launched for; empty when it had no prompt, and then the latest one
    /// stands for it.
    pub intent: String,
    /// Whether the Session has a name already.
    pub named: bool,
    /// The names of the profile's other jobs that have not ended.
    pub taken: Vec<String>,
    /// The text of the Turn's last reply.
    pub reply: String,
    /// The messages the Turn added after its prompt.
    pub messages: Vec<Message>,
}

pub enum Report {
    Assessed(Assessment),
    Named(String),
}

/// One Session's requests: at most one Turn's are open, and a new Turn drops them.
#[derive(Default)]
pub struct Reports {
    open: Option<Open>,
    /// The state the last assessment gave, and since when the job has been in it.
    state: Option<(String, Instant)>,
    /// The prompt submitted last.
    ask: String,
}

struct Open {
    reports: Receiver<Report>,
    stop: Interrupt,
}

impl Drop for Open {
    fn drop(&mut self) {
        self.stop.set();
    }
}

impl Reports {
    /// A Turn started, for `prompt` when the user submitted one.
    pub fn turn_started(&mut self, prompt: &str) {
        self.open = None;
        if !prompt.trim().is_empty() {
            prompt.trim().clone_into(&mut self.ask);
        }
        let (state, since) = self.state();
        if matches!(state.as_str(), "done" | "failed") {
            *state = "working".to_owned();
            *since = Instant::now();
        }
    }

    fn state(&mut self) -> &mut (String, Instant) {
        (self.state).get_or_insert_with(|| ("working".to_owned(), Instant::now()))
    }

    /// Asks about the Turn that ended, on `route`, when its Provider may be asked.
    pub fn turn_ended(&mut self, route: TitleRoute, mut ended: Ended) {
        let Some(route) = route.helper() else {
            return;
        };
        if ended.intent.is_empty() {
            ended.intent.clone_from(&self.ask);
        }
        let ask = self.ask.clone();
        let (previous, since) = self.state();
        let question = job_report::question(
            previous,
            (since.elapsed().as_secs() + 30) / 60,
            &job_report::tools_used(&ended.messages),
            &ask,
            &ended.reply,
        );
        let previous = previous.clone();
        let (send, reports) = mpsc::channel();
        let stop = Interrupt::default();
        let cancel = stop.clone();
        // A thread that cannot start drops the sender, which reads as no report.
        let _ = std::thread::Builder::new().spawn(move || {
            report(&route, &ended, &question, &previous, &cancel, &send);
        });
        self.open = Some(Open { reports, stop });
    }

    /// Whether reports may still come.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The next report that has arrived.
    pub fn take(&mut self) -> Option<Report> {
        let report = match self.open.as_ref()?.reports.try_recv() {
            Ok(report) => report,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => {
                self.open = None;
                return None;
            }
        };
        if let Report::Assessed(assessment) = &report {
            let (state, since) = self.state();
            if *state != assessment.state {
                assessment.state.clone_into(state);
                *since = Instant::now();
            }
        }
        Some(report)
    }
}

fn report(
    route: &Outgoing,
    ended: &Ended,
    question: &str,
    previous: &str,
    stop: &Interrupt,
    send: &Sender<Report>,
) {
    let ask = |role: &'static str, system: &str, question: &str| {
        let helper = route.helper_for(role, question)?.whole(system);
        helper.send(stop).ok().map(|reply| reply.text)
    };
    let assess = |question: &str| ask("job-state", job_report::ASSESSOR, question);
    let assessment = assess(question).and_then(|reply| {
        job_report::read(&reply, previous).or_else(|| {
            let again = format!("{question}{}", job_report::ASK_AGAIN);
            job_report::read(&assess(&again)?, previous)
        })
    });
    let assessment = assessment.unwrap_or_else(|| job_report::unread(&ended.reply));
    if stop.is_set() || send.send(Report::Assessed(assessment)).is_err() {
        return;
    }
    if ended.named || ended.intent.is_empty() {
        return;
    }
    let first = job_report::first_reply(&ended.messages).unwrap_or(&ended.reply);
    let mut taken = ended.taken.clone();
    for _ in 0..NAMES {
        let question = job_report::name_question(&ended.intent, first, &taken);
        let reply = ask("job-name", job_report::NAMER, &question);
        let Some(name) = reply.and_then(|reply| job_report::name(&reply)) else {
            return;
        };
        if !taken.contains(&name) {
            let _ = send.send(Report::Named(name));
            return;
        }
        taken.push(name);
    }
}
