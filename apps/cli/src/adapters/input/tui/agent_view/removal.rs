//! Ctrl+X in the agent view (agent-view-actions-120x40.json, `remove` to `commits-discarded`;
//! chunk-d49htyb6.js): the first press stops a Session that runs and asks, and a second within
//! [`CONFIRM`] removes it as `rm` does. On a heading the pair removes the section's Sessions.

use std::sync::{Mutex, PoisonError};

use super::*;
use crate::adapters::input::tui::keys::Name;
use crate::domain::removal::Kept;

/// How long the first Ctrl+X waits for the second.
const CONFIRM: Duration = Duration::from_secs(2);
/// How long the view waits for the next answer once its person leaves it, who can leave it at once
/// with a second press: a Session that has to be woken for a reply takes longest.
const FINISH: Duration = Duration::from_secs(60);
/// Why a Session was neither stopped nor removed when nothing says more.
const UNCONFIRMED: &str = "session may still be running";

/// Whether `input` is Ctrl+X.
pub(super) fn pressed(input: &Input) -> bool {
    let Input::Key(key) = input else { return false };
    (key.decoded()).is_some_and(|key| key.name == Name::Char('x') && key.ctrl)
}

/// What Ctrl+X asks of the service.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Asked {
    Stop(String),
    Remove(String, Consent),
}

/// The first Ctrl+X: what it was pressed on, the Sessions the second removes, the section the
/// Session it stopped is shown in until then, and when it was.
struct Armed {
    on: Selected,
    jobs: Vec<String>,
    stopped: Option<Section>,
    since: Instant,
}

/// The removals the person of the view asked for.
#[derive(Default)]
pub(super) struct Removals {
    armed: Option<Armed>,
    /// The Sessions being stopped, since when, which the list shows as stopped at once.
    stopping: BTreeMap<String, u64>,
    /// The Sessions being removed, which the list shows no more.
    removing: BTreeSet<String>,
    /// Why a removal kept a Session, until it runs again.
    kept: BTreeMap<String, Kept>,
    /// The Session removed last from under the selection, and what that rests on since.
    left: Option<(String, Option<Selected>)>,
}

impl Removals {
    /// Makes `rows`, read now, say what the person asked for.
    pub(super) fn apply(&mut self, rows: &mut Vec<Row>) {
        rows.retain(|row| !self.removing.contains(&row.short));
        for row in rows {
            if row.section == Section::Completed {
                self.stopping.remove(&row.short);
            } else if let Some(since) = self.stopping.get(&row.short) {
                *row = row.stopped(*since);
            } else {
                self.kept.remove(&row.short);
            }
        }
    }

    /// The section `row` is shown in: the one a first Ctrl+X found it in while it waits for the
    /// second.
    pub(super) fn place(&self, row: &Row) -> Section {
        let armed = (self.armed.as_ref()).filter(|armed| armed.jobs.contains(&row.short));
        armed.and_then(|armed| armed.stopped).unwrap_or(row.section)
    }

    /// What `row` says in place of its detail.
    pub(super) fn said(&self, row: &Row) -> Option<String> {
        match &self.armed {
            Some(armed) if armed.jobs.contains(&row.short) => Some(match armed.stopped {
                Some(_) => "stopped · ctrl+x again to remove".into(),
                None => "ctrl+x again to remove".into(),
            }),
            _ => (self.kept.get(&row.short))
                .filter(|_| row.section == Section::Completed)
                .map(Kept::row),
        }
    }

    /// What the hint row says while the first Ctrl+X waits for the second.
    pub(super) fn hint(&self) -> Option<&'static str> {
        self.armed.as_ref().map(|_| "ctrl+x to confirm")
    }

    /// When the first Ctrl+X waits no longer.
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.armed.as_ref().map(|armed| armed.since + CONFIRM)
    }
}

impl Row {
    /// The row once its Session is stopped at `at`.
    fn stopped(&self, at: u64) -> Row {
        Row {
            section: Section::Completed,
            busy: false,
            asks: false,
            detail: "stopped".into(),
            needs: None,
            ended: Some(at),
            order: at,
            ..self.clone()
        }
    }
}

impl AgentView {
    /// Forgets a first Ctrl+X whose time has passed.
    pub(super) fn expire(&mut self, now: Instant) {
        if self.removals.deadline().is_some_and(|until| until <= now) {
            self.disarm();
        }
    }

    fn disarm(&mut self) {
        self.removals.armed = None;
        self.settle();
    }

    /// Takes any other `input` than Ctrl+X after the first one, which that gives up; whether
    /// Escape did, which then does no more.
    pub(super) fn gives_up(&mut self, input: &Input) -> bool {
        if self.removals.armed.is_none() || pressed(input) {
            return false;
        }
        self.disarm();
        matches!(input, Input::Key(Key::Esc))
    }

    /// Takes Ctrl+X at `now` (`ms` since the epoch) with an empty composer or in the box of a reply.
    pub(super) fn ctrl_x(&mut self, now: Instant, ms: u64) -> Vec<Asked> {
        let free = self.draft.is_empty() || self.replying().is_some();
        let Some(on) = self.selection().filter(|_| free) else {
            return Vec::new();
        };
        self.notice = Notice::None;
        if let Some(armed) = (self.removals.armed.take()).filter(|armed| armed.on == on) {
            return self.confirmed(armed);
        }
        let listed = |short: &str| self.rows.iter().find(|row| row.short == short);
        let (jobs, stopped) = match &on {
            Selected::Heading(section) => {
                let members = self.members(*section).into_iter();
                (members.map(|row| row.short.clone()).collect(), None)
            }
            Selected::Job(short) => {
                let section = listed(short).map(|row| row.section);
                let runs = section.filter(|section| *section != Section::Completed);
                (vec![short.clone()], runs)
            }
        };
        // One dispatched from here is there for the service once the list holds it.
        let jobs: Vec<String> = (jobs.into_iter())
            .filter(|short| listed(short).is_some())
            .collect();
        if jobs.is_empty() {
            return Vec::new();
        }
        let asked = stopped.map(|_| self.stop(&jobs[0], ms));
        self.removals.armed = Some(Armed {
            on,
            jobs,
            stopped,
            since: now,
        });
        self.settle();
        asked.into_iter().collect()
    }

    /// Stops the Session `short`, which the list shows as stopped at `ms` from now on.
    pub(super) fn stop(&mut self, short: &str, ms: u64) -> Asked {
        self.removals.stopping.insert(short.to_owned(), ms);
        for row in self.rows.iter_mut().filter(|row| row.short == short) {
            *row = row.stopped(ms);
        }
        self.unanswered += 1;
        Asked::Stop(short.to_owned())
    }

    /// Takes the second Ctrl+X. The removal of one Session consents to what its last refusal
    /// offered.
    fn confirmed(&mut self, armed: Armed) -> Vec<Asked> {
        let mut asked = Vec::new();
        for short in armed.jobs {
            let kept = self.removals.kept.remove(&short);
            let consent = match kept.filter(|_| matches!(armed.on, Selected::Job(_))) {
                Some(kept) => kept.offered(),
                None => Consent {
                    confirmed: true,
                    ..Consent::default()
                },
            };
            self.removals.stopping.remove(&short);
            self.removals.removing.insert(short.clone());
            self.replies.close();
            asked.push(Asked::Remove(short, consent));
        }
        self.rows
            .retain(|row| !self.removals.removing.contains(&row.short));
        self.settle();
        if let Selected::Job(short) = armed.on {
            self.removals.left = Some((short, self.selected.clone()));
        }
        self.unanswered += asked.len();
        asked
    }

    /// Takes the answer to [`Asked::Stop`]: why the end of the Session `short` is not known.
    pub(super) fn stop_answered(&mut self, short: &str, failure: Option<String>) {
        self.unanswered -= 1;
        let typed = self.replies.stopped(short);
        let Some(why) = failure else { return };
        // The list has it stopped by now, or its removal says what became of it.
        if self.removals.stopping.remove(short).is_none() {
            return;
        }
        if let Some(armed) = &mut self.removals.armed {
            armed.stopped = armed
                .stopped
                .filter(|_| !armed.jobs.iter().any(|job| job == short));
        }
        let why = format!("Couldn't stop — {why}");
        self.say(why.clone());
        if typed {
            self.replies.give_back(short, reply::STOP, why);
        }
    }

    /// Takes the answer to [`Asked::Remove`]: a Session that was kept comes back with why, and with
    /// the reply typed for it (chunk-d49htyb6.js).
    pub(super) fn removed(&mut self, short: &str, consent: &Consent, removed: daemon::Rm) {
        use daemon::Rm;
        self.unanswered -= 1;
        self.removals.removing.remove(short);
        let said = match removed {
            Rm::NoMatch => {
                self.replies.forget(short);
                return;
            }
            Rm::Removed(_, what) => {
                self.replies.forget(short);
                if let Some(said) = what.footer(consent) {
                    self.say(said);
                }
                return;
            }
            Rm::Kept { path, reason, .. } => {
                let said = reason.footer(&path);
                self.removals.kept.insert(short.to_owned(), reason);
                said
            }
            Rm::Unconfirmed(_, why) => {
                let why = why.unwrap_or_else(|| UNCONFIRMED.into());
                format!("Couldn't remove — {why}")
            }
            Rm::Ambiguous(_) => format!("Couldn't remove — {UNCONFIRMED}"),
            Rm::Left(_, why) => {
                format!("Couldn't remove — couldn't remove the session's state directory ({why})")
            }
        };
        self.say(said);
        let left = self.removals.left.take_if(|(left, _)| left == short);
        if left.is_some_and(|(_, since)| since == self.selected) {
            self.selected = Some(Selected::Job(short.to_owned()));
        }
    }

    /// Whether the view, once its person left it, ends at `now`: when what was asked for is
    /// answered, so that no removal ends half done with the view and no prompt or reply is lost
    /// (the service gives up a launch whose Client ends before it has the answer, ADR 0089), or
    /// when no answer comes.
    pub(super) fn gone(&self, now: Instant) -> bool {
        self.leaving
            .is_some_and(|since| self.answered() || now >= since + FINISH)
    }

    fn answered(&self) -> bool {
        self.unanswered == 0 && self.launched.is_empty()
    }

    /// What the hint row says while the view waits to end.
    pub(super) fn waits(&self) -> &'static str {
        match self.launched.is_empty() {
            false => {
                "The background service is still starting your session · esc or ctrl+c to leave \
                 without it"
            }
            true => "The background service hasn't answered yet · esc or ctrl+c to leave now",
        }
    }

    /// Takes `answer`, which came at `now` after the view was left: what it would say of it is
    /// told once it has ended, with its Session's short id and what did not get there.
    pub(super) fn tell(&mut self, answer: Answer, now: Instant) {
        let (short, text) = match &answer {
            Answer::Dispatched(short, _) => {
                let sent = self.launched.get(short);
                (short, sent.map(|sent| sent.draft.text()))
            }
            Answer::Replied(short, _) => (short, self.replies.on_its_way(short)),
            Answer::Stopped(short, _) | Answer::Removed(short, ..) => (short, None),
            Answer::Ready(..) => return,
        };
        let short = short.clone();
        self.notice = Notice::None;
        self.take(answer);
        if let Notice::Said(what) = &self.notice {
            self.told.push(format!("{short}: {what}{}", quoted(text)));
        }
        self.leaving = Some(now);
    }

    /// What is told of what was asked for once the view has ended: what [`AgentView::tell`] took,
    /// then that the rest had no answer, with each prompt and reply that may be lost with it.
    pub(super) fn left(&mut self) -> Vec<String> {
        let mut told = std::mem::take(&mut self.told);
        if self.answered() {
            return told;
        }
        told.push("The background service didn't answer".to_owned());
        for (short, sent) in &self.launched {
            let prompt = quoted(Some(sent.draft.text()));
            told.push(format!("{short}: It may not have started{prompt}"));
        }
        for (short, reply) in self.replies.unanswered() {
            let reply = quoted(Some(reply.to_owned()));
            told.push(format!("{short}: It may not have your reply{reply}"));
        }
        for short in &self.removals.removing {
            told.push(format!("{short}: It may not be removed"));
        }
        told
    }
}

/// `text`, which did not get where it was sent, as it ends what is told of it.
fn quoted(text: Option<String>) -> String {
    text.map_or_else(String::new, |text| format!(" (“{}”)", plain(&text)))
}

/// Asks `asked` of the service on a thread of its own, which answers on `answers` and wakes the
/// console. One request goes at a time, since a repository takes one removal of a worktree at a
/// time.
pub(super) fn ask(
    profile: &daemon::Profile,
    asked: Asked,
    answers: &mpsc::Sender<Answer>,
    done: impl Fn() + Send + 'static,
) {
    static ONE: Mutex<()> = Mutex::new(());
    let (profile, answers) = (profile.clone(), answers.clone());
    thread::spawn(move || {
        let one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let answer = match asked {
            Asked::Stop(short) => {
                let failure = match daemon::stop(&profile, &short) {
                    daemon::Stop::Unconfirmed(_, why) => {
                        Some(why.unwrap_or_else(|| UNCONFIRMED.into()))
                    }
                    _ => None,
                };
                Answer::Stopped(short, failure)
            }
            Asked::Remove(short, consent) => {
                let removed = daemon::remove(&profile, &short, &consent);
                Answer::Removed(short, consent, Box::new(removed))
            }
        };
        drop(one);
        let _ = answers.send(answer);
        done();
    });
}

#[cfg(test)]
mod tests {
    use super::super::tests::{action, assert_action, four, send, session, view};
    use super::*;
    use crate::domain::removal::{Pin, Removed, Unpushed};

    fn select(view: &mut AgentView, short: &str) {
        view.selected = Some(Selected::Job(short.into()));
        view.settle();
    }

    fn remove(short: &str) -> Asked {
        let confirmed = Consent {
            confirmed: true,
            ..Consent::default()
        };
        Asked::Remove(short.into(), confirmed)
    }

    /// `remove-running`: the first Ctrl+X stops the waiting Session at once, which keeps its place
    /// until two seconds have passed; on a stopped one it only asks, and Escape gives that up. A
    /// second within two seconds removes it, and the next Session is selected.
    #[test]
    fn the_first_ctrl_x_stops_and_asks_and_a_second_within_two_seconds_removes() {
        let at = Instant::now();
        let later = at + CONFIRM;
        let mut view = view();
        view.update(four());
        assert_action(&view, "remove-running", "start");
        assert_eq!(view.ctrl_x(at, 4), [Asked::Stop("ask".into())]);
        assert_action(&view, "remove-running", "ask-1");
        // The list still has it running when it is read again.
        view.update(four());
        assert_action(&view, "remove-running", "ask-1");
        assert_eq!(view.deadline(at, later + CONFIRM), at + SPIN);
        view.reduced_motion = true;
        assert_eq!(view.deadline(at, later + CONFIRM), later);
        view.reduced_motion = false;
        view.expire(later);
        assert_action(&view, "remove-running", "ask-1-later");
        view.stop_answered("ask", None);

        let busy = |rows: &mut Vec<Row>| {
            let row = rows.iter_mut().find(|row| row.short == "busy").unwrap();
            (row.busy, row.detail) = (false, "BUSY_REPLY".into());
        };
        let mut rows = four();
        busy(&mut rows);
        view.update(rows);
        assert_eq!(view.ctrl_x(at, 5), []);
        assert_action(&view, "remove-running", "last-1");
        assert!(view.gives_up(&Input::Key(Key::Esc)));
        assert_action(&view, "remove-running", "last-esc");
        assert!(!view.gives_up(&Input::Key(Key::Esc)));
        assert_eq!(view.ctrl_x(at, 5), []);
        assert_eq!(view.ctrl_x(at, 6), [remove("ask")]);
        assert_action(&view, "remove-running", "last-removed");
        // It stays out of the list while its files go, and after.
        let mut rows = four();
        busy(&mut rows);
        view.update(rows);
        assert_action(&view, "remove-running", "last-removed");
        view.removed("ask", &Consent::default(), daemon::Rm::NoMatch);
        assert_action(&view, "remove-running", "last-removed");
        assert_eq!(view.unanswered, 0);
    }

    /// `remove`: a stopped Session is only asked for; another key gives that up and does what it
    /// does.
    #[test]
    fn another_key_gives_the_first_ctrl_x_up() {
        let at = Instant::now();
        let mut view = view();
        view.update(four());
        select(&mut view, "done");
        assert_action(&view, "remove", "to-done-2");
        assert_eq!(view.ctrl_x(at, 5), []);
        assert_action(&view, "remove", "done-1");
        assert!(!view.gives_up(&Input::Key(Key::Up)));
        assert_action(&view, "remove", "to-done-2");
        // The place chosen since is asked for anew.
        view.ctrl_x(at, 5);
        view.selected = Some(Selected::Job("idle".into()));
        assert_eq!(view.ctrl_x(at, 6), [Asked::Stop("idle".into())]);
        // A draft holds the key back.
        view.disarm();
        view.draft.insert("a");
        assert_eq!(view.ctrl_x(at, 7), []);
        assert!(view.removals.armed.is_none());
    }

    /// `remove-section`: on a heading the pair removes the section's Sessions, and the first stops
    /// none of them.
    #[test]
    fn ctrl_x_on_a_heading_removes_its_sessions() {
        let at = Instant::now();
        let mut view = view();
        let mut second = session("done", Section::Completed, 3);
        second.short = "done-2".into();
        view.update(vec![
            session("idle", Section::Working, 1),
            session("done", Section::Completed, 2),
            second,
        ]);
        assert_action(&view, "remove-section", "start");
        view.step(true);
        assert_action(&view, "remove-section", "to-completed");
        assert_eq!(view.ctrl_x(at, 5), []);
        assert_action(&view, "remove-section", "all-1");
        assert!(view.gives_up(&Input::Key(Key::Esc)));
        assert_action(&view, "remove-section", "all-esc");
        view.ctrl_x(at, 5);
        assert_eq!(view.ctrl_x(at, 5), [remove("done-2"), remove("done")]);
        assert_action(&view, "remove-section", "all-removed");
        view.step(false);
        assert_eq!(view.selected, Some(Selected::Heading(Section::Working)));
        assert_eq!(view.ctrl_x(at, 5), []);
        assert_eq!(view.ctrl_x(at, 5), [remove("idle")]);
    }

    /// `commits` and `commits-discarded`: a kept Session comes back selected with why, in its row
    /// until it runs again and in the footer until the next key; the next pair consents to what
    /// that offered.
    #[test]
    fn a_kept_session_says_why_and_the_next_pair_discards_what_it_offered() {
        let at = Instant::now();
        let mut view = view();
        let rows = || vec![session("done", Section::Completed, 2)];
        view.update(rows());
        view.ctrl_x(at, 5);
        assert_action(&view, "commits", "first-1");
        assert_eq!(view.ctrl_x(at, 5), [remove("done")]);
        let pin = Pin {
            head: "7f71e95aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            worktree: "0".repeat(32),
        };
        let kept = daemon::Rm::Kept {
            short: "done".into(),
            path: "{ws}".into(),
            reason: Kept::Unpushed {
                unpushed: Some(Box::new(Unpushed {
                    count: 2,
                    branch: Some("worktree-commits".into()),
                    head: pin.head.clone(),
                    subject: "add work".into(),
                })),
                offer: Some(pin.clone()),
            },
        };
        view.removed("done", &Consent::default(), kept);
        view.update(rows());
        assert_action(&view, "commits", "first-2");
        view.step(true);
        assert_action(&view, "commits", "down");
        view.step(false);
        assert_action(&view, "commits", "up");
        view.ctrl_x(at, 5);
        assert_action(&view, "commits-discarded", "third-1");
        let consent = Consent {
            discard: Some(pin),
            force: None,
            confirmed: true,
        };
        let asked = view.ctrl_x(at, 5);
        assert_eq!(asked, [Asked::Remove("done".into(), consent.clone())]);
        let path = action("commits-discarded", "third-2")[39].clone();
        let path = path.split_once('“').unwrap().1.trim_end_matches('…');
        let what = Removed::Worktree(format!("{path}/worktrees/commits"));
        view.removed("done", &consent, daemon::Rm::Removed("done".into(), what));
        view.update(Vec::new());
        let footer = screen(&view, 120, 40, 0, at).remove(39);
        assert!(footer.contains(path), "{footer}");
        view.notice = Notice::Said("Session removed and its worktree deleted: “{ws}\\.c…".into());
        assert_action(&view, "commits-discarded", "third-2");

        // A Session that runs again is no longer one that was kept.
        view.removals.kept.insert("done".into(), Kept::Dirty);
        view.update(vec![session("done", Section::Working, 2)]);
        view.update(rows());
        assert_eq!(view.removals.said(&view.rows[0]), None);
    }

    /// What was asked for as its person leaves the view is waited for, and what the view would have
    /// said of it is told: each Session's id before it, a prompt or reply that did not get there
    /// with its words. What succeeded with nothing to say is not. What has no answer when the view
    /// ends, after a second press or a minute, is told too.
    #[test]
    fn leaving_the_view_tells_what_came_of_what_was_asked() {
        let mut view = view();
        let at = Instant::now();
        assert!(!view.gone(at));
        view.leaving = Some(at);
        assert!(view.gone(at));
        assert_eq!(view.left(), [""; 0]);
        view.leaving = None;
        view.update(four());
        select(&mut view, "idle");
        view.replies_take(&Input::Key(Key::Char(' ')));
        for short in ["idle", "done"] {
            // The box goes with the selection.
            select(&mut view, short);
            view.replies_take(&Input::Paste(format!("For {short}.")));
            assert!(matches!(view.enter(), Entered::Reply(..)));
        }
        view.replies_take(&Input::Key(Key::Esc));
        select(&mut view, "ask");
        assert_eq!(view.ctrl_x(Instant::now(), 5).len(), 1);
        for short in ["new", "lost", "slow"] {
            send(&mut view, short, &format!("Do {short}."));
        }
        let unsent = Some("Couldn't reach the session".to_owned());
        for answer in [
            Answer::Replied("idle".into(), None),
            Answer::Replied("done".into(), unsent),
            Answer::Stopped("ask".into(), Some(UNCONFIRMED.into())),
            Answer::Dispatched("new".into(), None),
            Answer::Dispatched("lost".into(), Some("Couldn't start".into())),
        ] {
            assert!(!view.gone(at + FINISH / 2));
            view.tell(answer, at + FINISH / 2);
        }
        // Each answer gives the next one its time.
        assert!(!view.gone(at + FINISH));
        assert!(view.gone(at + FINISH / 2 + FINISH));
        let hint = |view: &AgentView| screen(view, 120, 40, 0, at).remove(39);
        assert!(hint(&view).contains("still starting your session · esc or ctrl+c"));
        assert_eq!(
            view.left(),
            [
                "done: Couldn't reach the session (“For done.”)".to_owned(),
                format!("ask: Couldn't stop — {UNCONFIRMED}"),
                "lost: Couldn't start (“Do lost.”)".to_owned(),
                "The background service didn't answer".to_owned(),
                "slow: It may not have started (“Do slow.”)".to_owned(),
            ]
        );
        view.tell(Answer::Dispatched("slow".into(), None), at);
        assert!(view.gone(at));
        assert_eq!(view.left(), [""; 0]);

        view.leaving = None;
        view.draft.clear();
        select(&mut view, "idle");
        view.replies_take(&Input::Key(Key::Char(' ')));
        view.replies_take(&Input::Paste("Once\nmore.".into()));
        assert!(matches!(view.enter(), Entered::Reply(..)));
        view.replies.close();
        view.removals.removing.insert("busy".into());
        view.leaving = Some(at);
        assert!(hint(&view).contains("hasn't answered yet · esc or ctrl+c to leave now"));
        assert_eq!(
            view.left(),
            [
                "The background service didn't answer",
                "idle: It may not have your reply (“Once more.”)",
                "busy: It may not be removed",
            ]
        );
    }

    /// By static reading of chunk-d49htyb6.js: what was typed for a Session stays while it is being
    /// removed, and goes with it.
    #[test]
    fn a_session_that_was_kept_still_has_the_reply_typed_for_it() {
        let at = Instant::now();
        for (removed, typed) in [
            (daemon::Rm::Unconfirmed("done".into(), None), "Go on."),
            (daemon::Rm::NoMatch, ""),
        ] {
            let mut view = view();
            view.update(four());
            select(&mut view, "done");
            view.replies_take(&Input::Key(Key::Char(' ')));
            view.replies_take(&Input::Paste("Go on.".into()));
            view.ctrl_x(at, 5);
            assert_eq!(view.ctrl_x(at, 6), [remove("done")]);
            assert!(view.replying().is_none());
            view.removed("done", &Consent::default(), removed);
            view.update(four());
            select(&mut view, "done");
            view.replies_take(&Input::Key(Key::Char(' ')));
            let entered = view.enter();
            match typed {
                "" => assert_eq!(entered, Entered::Open("done".into())),
                _ => assert_eq!(entered, Entered::Reply("done".into(), typed.into())),
            }
        }
    }

    /// By static reading of chunk-d49htyb6.js: what is said of a Session whose end is not known.
    #[test]
    fn a_session_whose_end_is_not_known_comes_back_with_why() {
        let at = Instant::now();
        let mut view = view();
        view.update(four());
        view.ctrl_x(at, 5);
        view.stop_answered("ask", Some(UNCONFIRMED.into()));
        view.update(four());
        assert_eq!(
            view.removals.said(&view.rows[2]).unwrap(),
            "ctrl+x again to remove"
        );
        view.disarm();
        let footer = |view: &AgentView| screen(view, 120, 40, 0, at).remove(39);
        assert_eq!(footer(&view), format!("  Couldn't stop — {UNCONFIRMED}"));
        view.notice = Notice::None;
        assert_action(&view, "remove-running", "start");
    }
}
