//! Space in the agent view (agent-view-actions-120x40.json, `reply` to `reply-keys`;
//! chunk-d49htyb6.js `Ou`): a box in the composer's place shows what the selected Session waits
//! for, delivered or said last, and takes a reply, which goes to it as its person's next prompt. A
//! Session that asks a permission question is answered in the Session.

use super::*;
use crate::adapters::input::tui::prompt_cleaning::{self, Outcome};
use crate::domain::peer::Unsent;

/// The most rows of what the Session said.
const SAID: usize = 5;
/// The reply that ends the Session instead.
pub(super) const STOP: &str = "/stop";
/// Why a Session has not taken a reply, as one with a question or a panel open does not.
const UNTAKEN: &str =
    "The session didn't take it — something may be open there. Press Enter to retry";
/// Why a Session that no process runs does not have a reply.
const NOT_RUNNING: &str = "That session isn't running — restart it first";

/// The replies the person types and sends in the view.
#[derive(Default)]
pub(super) struct Replies {
    /// Whether the box is open, on the selected Session.
    open: bool,
    /// What was typed for each Session and not sent.
    drafts: BTreeMap<String, Draft>,
    /// What is on its way to each Session, since when, which the list shows as taken at once.
    sent: BTreeMap<String, (String, u64)>,
    /// The Sessions being stopped by a `/stop` typed for them.
    stops: BTreeSet<String>,
    /// The Session whose last reply did not get there, and why, until one is sent.
    failed: Option<(String, String)>,
}

impl Replies {
    /// Makes `rows`, read now, say what the person sent.
    pub(super) fn apply(&self, rows: &mut [Row]) {
        for row in rows {
            if let Some((text, at)) = self.sent.get(&row.short) {
                *row = row.replied(text, *at);
            }
        }
    }

    /// Forgets the Session `short`, which is removed.
    pub(super) fn forget(&mut self, short: &str) {
        self.drafts.remove(short);
    }

    /// Takes the end of the Session `short` being asked for; whether a `/stop` typed for it did.
    pub(super) fn stopped(&mut self, short: &str) -> bool {
        self.stops.remove(short)
    }

    /// Types `text`, which did not get to the Session `short`, there again with `why`, unless
    /// something else was typed there since.
    pub(super) fn give_back(&mut self, short: &str, text: &str, why: String) {
        let draft = self.drafts.entry(short.to_owned()).or_default();
        if draft.is_empty() {
            draft.insert(text);
        }
        self.failed = Some((short.to_owned(), why));
    }

    pub(super) fn close(&mut self) {
        self.open = false;
    }

    /// The reply that is on its way to the Session `short`.
    pub(super) fn on_its_way(&self, short: &str) -> Option<String> {
        self.sent.get(short).map(|(text, _)| text.clone())
    }

    /// The replies on their way, each with its Session's short id.
    pub(super) fn unanswered(&self) -> impl Iterator<Item = (&str, &str)> {
        (self.sent.iter()).map(|(short, (text, _))| (&**short, &**text))
    }

    pub(super) fn typed(&self, short: &str) -> bool {
        (self.drafts.get(short)).is_some_and(|draft| !draft.text().trim().is_empty())
    }

    /// Whether the reply typed for the Session `short` is a command for its shell.
    fn typed_for_shell(&self, short: &str) -> bool {
        (self.drafts.get(short)).is_some_and(|draft| draft.text().starts_with('!'))
    }
}

impl Row {
    /// The row once its Session has the reply `text`, sent at `at`.
    fn replied(&self, text: &str, at: u64) -> Row {
        Row {
            section: Section::Working,
            busy: true,
            detail: plain(text),
            needs: None,
            result: None,
            ended: None,
            order: at,
            ..self.clone()
        }
    }

    /// What the box shows of the Session.
    fn said(&self) -> &str {
        let said = self.needs.as_ref().or(self.result.as_ref());
        said.unwrap_or(&self.detail)
    }
}

impl AgentView {
    /// The Session the box is open on.
    pub(super) fn replying(&self) -> Option<&Row> {
        let selected = self.selection().filter(|_| self.replies.open)?;
        let mut rows = self.listed().into_iter();
        rows.find(|row| selected == Selected::Job(row.short.clone()))
    }

    /// Takes `input` when it is for the box, or is the Space that opens it. Enter, Ctrl+C, which
    /// closes the box, and Ctrl+X do more, so they are left to the view.
    pub(super) fn replies_take(&mut self, input: &Input) -> bool {
        let space = matches!(input, Input::Key(Key::Char(' ')));
        let Some(short) = self.replying().map(|row| row.short.clone()) else {
            self.replies.open = space
                && self.draft.is_empty()
                && matches!(self.selection(), Some(Selected::Job(_)));
            if self.replies.open {
                self.notice = Notice::None;
            }
            // On a heading there is nothing to reply to.
            let heading = matches!(self.selection(), Some(Selected::Heading(_)));
            return self.replies.open || space && self.draft.is_empty() && heading;
        };
        if removal::pressed(input) || matches!(input, Input::Key(Key::Enter)) {
            return false;
        }
        self.notice = Notice::None;
        let draft = self.replies.drafts.entry(short).or_default();
        match input {
            Input::Key(Key::CtrlC) => {
                self.replies.open = false;
                return false;
            }
            Input::Key(Key::Esc) => self.replies.open = false,
            Input::Key(Key::Char(' ')) if draft.is_empty() => self.replies.open = false,
            Input::Key(Key::Char(c)) => draft.insert(&c.to_string()),
            Input::Key(Key::Backspace) => draft.backspace(),
            Input::Paste(text) => draft.insert(text),
            Input::Key(key @ (Key::Up | Key::Down)) => self.step_over(*key == Key::Down),
            Input::Key(_) => {}
        }
        true
    }

    /// Moves the box to the Session below, or above, round either end.
    fn step_over(&mut self, down: bool) {
        let selected = self.selection();
        let mut sessions = self.places();
        sessions.retain(|place| matches!(place, Selected::Job(_)));
        let at = (sessions.iter()).position(|place| Some(place) == selected.as_ref());
        if let Some(at) = at {
            let by = if down { 1 } else { sessions.len() - 1 };
            self.selected = Some(sessions[(at + by) % sessions.len()].clone());
            self.settle();
        }
    }

    /// Takes Enter with the box open: without a reply its Session opens; with one it is sent, but
    /// not to a Session that asks a question, that the list does not hold yet or that the last
    /// reply is still on its way to. `/stop` stops the Session, also at a question, and a command
    /// for the shell wakes none (agent-view-leaving-120x40.json, `commands-idle` and
    /// `commands-stopped`). Of a reply with invisible characters the box keeps the rest, for its
    /// person to see before it goes (chunk-d49htyb6.js, `MFn`).
    pub(super) fn reply(&mut self) -> Option<Entered> {
        let row = self.replying()?.clone();
        let short = row.short;
        let runs = row.section != Section::Completed;
        let draft = self.replies.drafts.entry(short.clone()).or_default();
        if draft.is_empty() {
            self.replies.open = false;
            return Some(self.open(short));
        }
        let (cleaned, removed) = draft.without_invisible();
        *draft = cleaned;
        let text = draft.text().trim().to_owned();
        if removed.total > 0 {
            let outcome = match text.is_empty() {
                true => Outcome::Empty,
                false => Outcome::Review,
            };
            let said = prompt_cleaning::notice(removed.total, outcome);
            self.replies.failed = Some((short, said));
            return Some(Entered::Nothing);
        }
        let listed = self.rows.iter().any(|row| row.short == short);
        let stops = runs && text == STOP;
        let waits = row.asks && !stops || !listed || self.replies.sent.contains_key(&short);
        if text.is_empty() || waits {
            return Some(Entered::Nothing);
        }
        if !runs && text.starts_with('!') {
            self.replies.failed = Some((short, NOT_RUNNING.into()));
            return Some(Entered::Nothing);
        }
        draft.clear();
        self.replies.failed = None;
        if stops {
            self.replies.open = false;
            self.replies.stops.insert(short.clone());
            let asked = self.stop(&short, process::now_ms());
            self.settle();
            return Some(Entered::Ask(asked));
        }
        let sent = (text.clone(), process::now_ms());
        self.replies.sent.insert(short.clone(), sent);
        self.replies.apply(&mut self.rows);
        self.settle();
        self.unanswered += 1;
        Some(Entered::Reply(short, text))
    }

    /// Takes what came of the reply to the Session `short`: one that did not get there is typed
    /// there again, with why.
    pub(super) fn replied(&mut self, short: &str, failure: Option<String>) {
        self.unanswered -= 1;
        let sent = self.replies.sent.remove(short);
        let Some((why, (text, _))) = failure.zip(sent) else {
            return;
        };
        if self.replying().is_none_or(|row| row.short != short) {
            self.say(why.clone());
        }
        self.replies.give_back(short, &text, why);
    }

    /// What the hint row says while the box is open on `row`.
    pub(super) fn reply_hint(&self, row: &Row) -> String {
        let typed = self.replies.typed(&row.short);
        let listed = self.rows.iter().any(|listed| listed.short == row.short);
        let shell = self.replies.typed_for_shell(&row.short);
        let enter = match typed {
            true if row.asks => None,
            true => Some("enter to send"),
            false if row.section == Section::Completed => Some("enter to resume"),
            false => Some("enter to open"),
        };
        let close = match typed {
            true => "esc to close",
            false => "space to close",
        };
        let remove = self.removals.hint().unwrap_or("ctrl+x to remove");
        let mode = shell.then_some("! for shell mode");
        let keys = [mode, enter.filter(|_| listed), Some(close), Some(remove)];
        keys.into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }

    /// The box on `row` in `width` cells and at most `height` rows, at `now` (milliseconds since
    /// the epoch).
    pub(super) fn reply_box(
        &self,
        row: &Row,
        width: usize,
        height: usize,
        now: u64,
    ) -> Vec<String> {
        let inner = width.saturating_sub(4).max(1);
        let mut inside: Vec<String> = (row.said().lines())
            .flat_map(|line| wrap::words(line, inner))
            .collect();
        if inside.is_empty() {
            inside.push(String::new());
        }
        if inside.len() > SAID {
            inside.truncate(SAID);
            inside[SAID - 1].push('…');
        }
        if row.asks || row.needs.is_some() {
            let waiting = lasting(now.saturating_sub(row.order));
            inside.push(format!("  waiting {waiting}"));
        }
        inside.push(String::new());
        let failed = self.replies.failed.as_ref();
        let why = failed.filter(|(short, _)| *short == row.short);
        let below = match row.asks && self.replies.typed(&row.short) {
            true => Some("esc then enter to open and answer"),
            false => why.map(|(_, why)| &**why),
        };
        let draft = (self.replies.drafts.get(&row.short)).filter(|draft| !draft.is_empty());
        let shell = self.replies.typed_for_shell(&row.short);
        let mut lines = match draft {
            Some(draft) => {
                // The '!' is the box's mark then.
                let text = draft.text();
                let shown = Draft::from(text.strip_prefix('!').unwrap_or(&text));
                (shown.rows(inner.saturating_sub(2).max(1)).into_iter())
                    .map(|line| shown.row_text(line))
                    .collect()
            }
            None if row.asks => vec!["enter to open and answer".to_owned()],
            None => vec!["reply".to_owned()],
        };
        // The end of a long reply is what is being typed.
        let taken = inside.len() + below.iter().len() + 2;
        let room = height.saturating_sub(taken).max(1);
        lines.drain(..lines.len().saturating_sub(room));
        for (index, line) in lines.into_iter().enumerate() {
            let mark = match index {
                0 if shell => '!',
                0 => '❯',
                _ => ' ',
            };
            inside.push(format!("{mark} {line}"));
        }
        inside.extend(below.map(str::to_owned));
        let rule = "─".repeat(width.saturating_sub(2));
        let mut rows = vec![format!("╭{rule}╮")];
        rows.extend(inside.into_iter().map(|line| {
            let line = view::cut(&line, inner);
            let gap = " ".repeat(inner.saturating_sub(wrap::cells(&line)));
            format!("│ {line}{gap} │")
        }));
        rows.push(format!("╰{rule}╯"));
        rows
    }
}

/// Gives the Session `short`, woken first when it is stopped, the reply `text` on a thread of its
/// own, which answers on `answers` and wakes the console.
pub(super) fn send(
    profile: &daemon::Profile,
    short: String,
    text: String,
    answers: &mpsc::Sender<Answer>,
    done: impl Fn() + Send + 'static,
) {
    let (profile, answers) = (profile.clone(), answers.clone());
    thread::spawn(move || {
        let given = cli::background::ready(&profile, &short)
            .and_then(|()| daemon::reply(&profile, &short, &text).map_err(unsent));
        let failure = match given {
            Ok(taken) => (!taken).then(|| UNTAKEN.to_owned()),
            Err(why) => Some(why),
        };
        let _ = answers.send(Answer::Replied(short, failure));
        done();
    });
}

/// Why a reply did not get to its Session (chunk-yw9syv6a.js `SUt` and `Yr`; Ryuzi gives it to
/// the Session, not to the service).
fn unsent(unsent: Unsent) -> String {
    match unsent {
        Unsent::Gone(_) => NOT_RUNNING.into(),
        Unsent::Busy(_) => {
            "Couldn't reach the session — it may be restarting. Press Enter to retry".into()
        }
        Unsent::Other(why) => format!("Couldn't reach the session — {why}"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{action, assert_action, four, session, shown, view};
    use super::*;

    fn type_(view: &mut AgentView, text: &str) {
        for c in text.chars() {
            assert!(view.replies_take(&Input::Key(Key::Char(c))));
        }
    }

    fn press(view: &mut AgentView, key: Key) -> bool {
        view.replies_take(&Input::Key(key))
    }

    /// `reply`, `ask-peek` to `ask-space`: on a Session that asks a question the box shows the
    /// question and how long it has waited; a text typed there is not sent, and is there again
    /// when the box opens again.
    #[test]
    fn a_question_is_shown_and_takes_no_reply() {
        let mut view = view();
        let mut rows = four();
        view.update(rows.clone());
        assert_action(&view, "reply", "start");
        assert!(press(&mut view, Key::Char(' ')));
        // Asked 11 seconds ago by the test's clock, which stands at 10 ms.
        assert_eq!(view.replying().unwrap().order, 3);
        let waits = |view: &AgentView, label: &str, seconds: u64| {
            let mut want = action("reply", label);
            want.truncate(39);
            let got = screen(view, 120, 40, 3 + seconds * 1000, Instant::now());
            assert_eq!(got[32..39], want[32..39], "{label}");
            assert_eq!(got[39], action("reply", label)[39], "{label}");
        };
        waits(&view, "ask-peek", 11);
        type_(&mut view, "no");
        waits(&view, "ask-typed", 12);
        assert_eq!(view.enter(), Entered::Nothing);
        waits(&view, "ask-enter", 14);
        assert!(press(&mut view, Key::Esc));
        assert_action(&view, "reply", "ask-esc");
        press(&mut view, Key::Char(' '));
        waits(&view, "ask-again", 17);
        press(&mut view, Key::Backspace);
        press(&mut view, Key::Backspace);
        waits(&view, "ask-cleared", 19);
        assert_eq!(view.enter(), Entered::Open("ask".into()));
        assert!(view.replying().is_none());
        // Another Session's box is another one's.
        view.opening = None;
        rows.remove(2);
        view.update(rows);
        assert!(view.replying().is_none());
    }

    /// `reply`, `busy-peek` to `idle-closed`: the box takes the reply, shows it as taken at once
    /// and stays open; the Session it went to is the first that works.
    #[test]
    fn a_reply_is_shown_as_taken_at_once_and_sent_once() {
        let mut view = view();
        view.update(four());
        view.selected = Some(Selected::Job("busy".into()));
        press(&mut view, Key::Char(' '));
        assert_action(&view, "reply", "busy-peek");
        type_(&mut view, "BUSY_ANSWER");
        assert_action(&view, "reply", "busy-typed");
        let sent = Entered::Reply("busy".into(), "BUSY_ANSWER".into());
        assert_eq!(view.enter(), sent);
        assert_action(&view, "reply", "busy-sent");
        // The list has not got it yet, and no other goes before it is there.
        view.update(four());
        assert_action(&view, "reply", "busy-sent");
        type_(&mut view, "AGAIN");
        assert_eq!(view.enter(), Entered::Nothing);
        for _ in 0..5 {
            press(&mut view, Key::Backspace);
        }
        assert_eq!(view.unanswered, 1);
        view.replied("busy", None);
        assert_eq!(view.unanswered, 0);
        let mut rows = four();
        rows[3].detail = "BUSY_ANSWER".into();
        view.update(rows.clone());
        assert_action(&view, "reply", "busy-sent");
        assert!(press(&mut view, Key::Char(' ')));
        assert_action(&view, "reply", "busy-closed");

        view.selected = Some(Selected::Job("idle".into()));
        press(&mut view, Key::Char(' '));
        assert_action(&view, "reply", "idle-peek");
        type_(&mut view, "IDLE_ANSWER");
        press(&mut view, Key::Esc);
        assert_action(&view, "reply", "idle-esc");
        press(&mut view, Key::Char(' '));
        assert_action(&view, "reply", "idle-kept");
        assert_eq!(
            view.enter(),
            Entered::Reply("idle".into(), "IDLE_ANSWER".into())
        );
        view.replied("idle", None);
        (rows[0].detail, rows[0].order) = ("IDLE_AGAIN".into(), 5);
        view.update(rows);
        assert_action(&view, "reply", "idle-sent");
    }

    /// `space-on-heading` and `reply-keys`: Space on a heading does nothing; Up and Down take the
    /// box to the next Session, past the headings; Ctrl+C closes it and asks to leave the view.
    #[test]
    fn the_keys_of_the_box() {
        let mut view = view();
        view.update(vec![
            session("idle", Section::Working, 2),
            session("done", Section::Completed, 1),
        ]);
        view.step(false);
        assert_eq!(view.selected, Some(Selected::Heading(Section::Working)));
        assert!(press(&mut view, Key::Char(' ')));
        assert!(view.replying().is_none() && view.draft.is_empty());
        view.step(true);
        press(&mut view, Key::Char(' '));
        assert_action(&view, "reply-keys", "peek");
        press(&mut view, Key::Down);
        assert_action(&view, "reply-keys", "down");
        press(&mut view, Key::Up);
        assert_action(&view, "reply-keys", "up");
        let at = Instant::now();
        assert!(!view.replies_take(&Input::Key(Key::CtrlC)));
        assert!(view.replying().is_none());
        press(&mut view, Key::Char(' '));

        // The first Ctrl+X stops the Session under the open box, which then says so.
        view.ctrl_x(at, 10);
        let footer = shown(&view, 10, at).remove(39);
        assert_eq!(
            footer,
            "  enter to resume · space to close · ctrl+x to confirm"
        );
        view.expire(at + Duration::from_secs(2));
        assert_action(&view, "reply-keys", "ctrl-x");
        press(&mut view, Key::Esc);
        assert_action(&view, "reply-keys", "esc");
        press(&mut view, Key::Char(' '));
        assert_action(&view, "reply-keys", "peek-2");
        press(&mut view, Key::Char(' '));
        assert_action(&view, "reply-keys", "space");
    }

    /// agent-view-leaving-120x40.json, `commands-idle`: a reply may be a command. After a '!' the
    /// box is in shell mode; `/stop` stops the Session, also at a question, and closes the box.
    #[test]
    fn a_command_is_a_reply_but_stop_is_not() {
        let mut view = view();
        view.update(vec![session("idle", Section::Working, 1)]);
        press(&mut view, Key::Char(' '));
        assert_action(&view, "commands-idle", "peek");
        type_(&mut view, "/rename NEW_NAME");
        assert_action(&view, "commands-idle", "rename-typed");
        let sent = |reply: &str| Entered::Reply("idle".into(), reply.into());
        assert_eq!(view.enter(), sent("/rename NEW_NAME"));
        view.replied("idle", None);
        let mut row = session("idle", Section::Working, 1);
        (row.name, row.detail) = ("NEW_NAME".into(), "/rename NEW_NAME".into());
        view.update(vec![row]);
        assert_action(&view, "commands-idle", "rename");
        type_(&mut view, "!echo BANG_RAN");
        assert_action(&view, "commands-idle", "bang-typed");
        assert_eq!(view.enter(), sent("!echo BANG_RAN"));
        view.replied("idle", None);
        press(&mut view, Key::Esc);

        view.update(four());
        for short in ["idle", "ask"] {
            view.selected = Some(Selected::Job(short.into()));
            press(&mut view, Key::Char(' '));
            assert!(view.replies_take(&Input::Paste(" /stop ".into())));
            assert_eq!(
                view.enter(),
                Entered::Ask(removal::Asked::Stop(short.into()))
            );
            assert!(view.replying().is_none());
            let row = view.rows.iter().find(|row| row.short == short).unwrap();
            assert_eq!((row.section, &*row.detail), (Section::Completed, "stopped"));
            assert_eq!(view.selected, Some(Selected::Job(short.into())));
        }
        assert_eq!(view.unanswered, 2);

        // By static reading of chunk-d49htyb6.js: one that did not stop its Session is typed there
        // again with why; what stopped it is not.
        view.stop_answered("idle", None);
        view.stop_answered("ask", Some("no answer".into()));
        assert_eq!(
            view.notice,
            Notice::Said("Couldn't stop — no answer".into())
        );
        assert!(!view.replies.typed("idle"));
        assert_eq!(view.replies.drafts["ask"], Draft::from("/stop"));
        // Nor is it typed for a Session that Ctrl+X did not stop.
        view.replies.drafts.clear();
        view.update(four());
        view.selected = Some(Selected::Job("busy".into()));
        view.ctrl_x(Instant::now(), 6);
        view.stop_answered("busy", Some("no answer".into()));
        assert!(!view.replies.typed("busy"));
    }

    /// `commands-stopped`: a command for the shell does not wake a stopped Session: the box keeps
    /// it and says so until a reply is sent.
    #[test]
    fn a_command_for_the_shell_wakes_no_session() {
        let mut view = view();
        view.update(vec![session("done", Section::Completed, 1)]);
        press(&mut view, Key::Char(' '));
        type_(&mut view, "!echo BANG_RAN");
        assert_action(&view, "commands-stopped", "bang-typed");
        assert_eq!(view.enter(), Entered::Nothing);
        assert_action(&view, "commands-stopped", "bang");
        for _ in 0.."!echo BANG_RAN".len() {
            press(&mut view, Key::Backspace);
        }
        assert_action(&view, "commands-stopped", "cleared");
        type_(&mut view, "/rename NEW_NAME");
        assert_action(&view, "commands-stopped", "rename-typed");
        let woken = Entered::Reply("done".into(), "/rename NEW_NAME".into());
        assert_eq!(view.enter(), woken);
        assert!(view.replies.failed.is_none());
    }

    /// Characters no one sees are taken out of a reply, which then waits for its person to look
    /// at it (chunk-d49htyb6.js, `MFn`; not recorded).
    #[test]
    fn a_reply_with_invisible_characters_is_shown_cleaned_first() {
        let mut view = view();
        view.update(vec![session("idle", Section::Working, 1)]);
        press(&mut view, Key::Char(' '));
        let hidden = "Go on.\u{e0041}\u{e0042}";
        assert!(view.replies_take(&Input::Paste(hidden.into())));
        assert_eq!(view.enter(), Entered::Nothing);
        let rows = shown(&view, 10, Instant::now());
        assert!(rows[36].starts_with("│ ❯ Go on. "), "{rows:#?}");
        assert!(rows[37].contains("2 invisible characters"), "{rows:#?}");
        let sent = Entered::Reply("idle".into(), "Go on.".into());
        assert_eq!(view.enter(), sent);
    }

    /// By static reading of chunk-d49htyb6.js: a reply that did not get there is typed again with
    /// why; the box shows what a job delivered, in at most five rows, before its detail; and one
    /// that waits for something says that.
    #[test]
    fn a_reply_that_did_not_get_there_is_typed_again_with_why() {
        let mut view = view();
        view.update(vec![session("done", Section::Completed, 1)]);
        press(&mut view, Key::Char(' '));
        type_(&mut view, "Go on.");
        view.enter();
        view.replied("done", Some(unsent(Unsent::Gone("why".into()))));
        view.update(vec![session("done", Section::Completed, 1)]);
        let rows = shown(&view, 10, Instant::now());
        assert!(rows[36].starts_with("│ ❯ Go on. "), "{rows:#?}");
        let why = "│ That session isn't running — restart it first ";
        assert!(rows[37].starts_with(why), "{rows:#?}");
        assert_eq!(
            rows[39],
            "  enter to send · esc to close · ctrl+x to remove"
        );

        let mut row = session("done", Section::Completed, 1);
        row.result = Some("one\ntwo\nthree\nfour\nfive\nsix".into());
        let said = view.reply_box(&row, 40, 40, 10);
        assert!(
            said[1].starts_with("│ one ") && said[5].starts_with("│ five… "),
            "{said:#?}"
        );
        row = session("idle", Section::NeedsInput, 1);
        (row.asks, row.needs) = (false, Some("Which colour?".into()));
        let said = view.reply_box(&row, 40, 40, 5001);
        assert!(said[1].starts_with("│ Which colour? "), "{said:#?}");
        assert!(said[2].starts_with("│   waiting 5s "), "{said:#?}");
        assert!(said[4].starts_with("│ ❯ reply "), "{said:#?}");
        // A long reply keeps the box within its rows.
        view.replies
            .drafts
            .entry("idle".into())
            .or_default()
            .insert(&"word ".repeat(200));
        assert_eq!(view.reply_box(&row, 40, 12, 10).len(), 12);
    }
}
