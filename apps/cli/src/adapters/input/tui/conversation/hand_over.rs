//! `/background` and `/stop` in the shell (ticket f12-background-and-delegated-work/20). A shell
//! hands its conversation to the profile's background service as a copy and ends, a background
//! Session's shell sends its attached Client to the agent view instead, and `/stop` there stops
//! the Session (fixtures/background/slash-background-120x40.json, slash-stop-120x40.json). The
//! reference has no `/daemon` (slash-daemon-120x40.json), so there is none here.

use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use super::super::background_exit::{not_moved, Asked};
use super::list_agents::CAVEAT;
use super::*;
use crate::adapters::input::cli;
use crate::adapters::output::daemon;
use crate::domain::background::{self, Handed, Launch, Resumed, Source, REPLY_ON_RESUME};

/// The handoff's progress row (slash-background-120x40.json, `expected.handoffProgress`).
const MOVING: &str = "Moving to the background…";
/// The same after the question at exit (exit-dialog-kinds-120x40.json, move-shell).
const MOVING_OUT: &str = "Moving to background…";
/// What `/background` says before the Session's first prompt (`scenarios.nothingYet`).
const NOTHING_YET: &str = "Nothing to background yet. Send a message first.";
/// What the Session keeps of a command that prints nothing.
pub(super) const NO_CONTENT: &str = "(no content)";
/// What a job is named after when nothing was typed before it.
const NO_INTENT: &str = "(backgrounded)";

/// Hands a launch working in a folder to the background service, or says why that failed.
pub(in super::super) type ToService = fn(&Path, &Launch) -> Result<(), String>;

/// Who asked for a handoff.
enum Asker {
    /// The command typed as this line.
    Command(String),
    /// The question at exit, which was asked this way.
    Exit(Asked),
}

/// How the shell ends once the service answered a handoff.
pub(in super::super) enum HandedOff {
    /// The service holds the Session: what to print.
    Moved(String),
    /// It does not, and the person had chosen to exit: why.
    Failed(String),
}

/// A handoff the service has not answered yet: who asked for it, when it began, the id of the
/// Session it asks for and the service's answer.
pub(super) struct Backgrounding {
    asker: Asker,
    started: Instant,
    short: String,
    answer: Receiver<Result<(), String>>,
}

impl Backgrounding {
    /// The panel in the composer's place while the service takes the Session.
    pub(super) fn rows(&self, width: usize, still: bool) -> Vec<String> {
        match self.asker {
            Asker::Command(_) => {
                let glyph = spinner_frame(self.started.elapsed(), still);
                vec!["▔".repeat(width), format!("  {glyph} {MOVING}")]
            }
            Asker::Exit(asked @ Asked::ByCommand) => {
                vec![asked.rule(width), format!("  {MOVING_OUT}")]
            }
            Asker::Exit(_) => vec![String::new(), MOVING_OUT.to_owned()],
        }
    }
}

impl Conversation {
    /// Runs `/background`, typed as `line` with `prompt`, in the Session `session` working in
    /// `workspace`: a background Session sends its Client to the agent view and drops the prompt;
    /// any other shell hands its conversation over, unless it has none yet.
    pub(in super::super) fn background(
        &mut self,
        line: String,
        prompt: &str,
        session: &str,
        workspace: &Path,
        transcript: &mut Vec<Entry>,
    ) {
        if let Some(job) = self.job.clone() {
            self.keep_command(&line, "background", prompt, NO_CONTENT, transcript);
            let left = daemon::Profile::current()
                .ok_or_else(|| "no profile folder".to_owned())
                .and_then(|profile| daemon::leave(&profile, &job));
            if let Err(reason) = left {
                transcript.push(Entry::Notice(format!(
                    "Couldn't open the agent view: {reason}"
                )));
            }
            return;
        }
        if !self.said_anything() {
            self.keep_command(&line, "background", prompt, NOTHING_YET, transcript);
            return;
        }
        self.hand_over(Asker::Command(line), prompt, session, workspace);
    }

    /// Hands the Session `session`, working in `workspace`, over as the person chose at exit.
    pub(in super::super) fn move_out(&mut self, session: &str, workspace: &Path) {
        if let Some(Panel::BackgroundExit(dialog)) = &self.panel {
            self.hand_over(Asker::Exit(dialog.asked), "", session, workspace);
        }
    }

    /// Whether the conversation holds something to go on from: a prompt, a reply, or a command of
    /// shell mode (exit-dialog-kinds-120x40.json, no-prompt).
    pub(super) fn said_anything(&self) -> bool {
        self.running.is_some()
            || (self.chat.history().iter()).any(|message| {
                typed(message).is_some()
                    || replied(message).is_some()
                    || user_shell::ran(message)
                    || matches!(
                        message,
                        Message::Summary(_) | Message::ExpandedPrompt { .. }
                    )
            })
    }

    /// Asks the service to take the Session, as [`Self::handed_launch`] describes it.
    fn hand_over(&mut self, asker: Asker, prompt: &str, session: &str, workspace: &Path) {
        self.keep_local_commands();
        let launch = self.handed_launch(prompt, session, workspace);
        let short = launch.short().to_owned();
        let (sender, answer) = mpsc::channel();
        let to_service = self.to_service;
        thread::spawn(move || {
            let _ = sender.send(to_service(Path::new(&launch.workspace), &launch));
        });
        self.panel = Some(Panel::Backgrounding(Backgrounding {
            asker,
            started: Instant::now(),
            short,
            answer,
        }));
    }

    /// Writes the commands of shell mode that ran before the first prompt, which the journal does
    /// not hold until then, for the copy to hold them.
    fn keep_local_commands(&self) {
        if self.running.is_some() || self.session_kept() {
            return;
        }
        let (mask, recipient) = (self.credential_mask(), self.recipient(true));
        self.record(|journal| {
            journal.protect(mask);
            journal.bind_recipient(recipient.as_deref());
            (self.chat.history().iter()).try_for_each(|message| journal.message(message))
        });
    }

    /// The request that hands the Session `session` in `workspace` over as a copy: the launch's
    /// options with the Model or Combo and the permission mode the shell has now, `prompt`, or
    /// without one and during a Turn the request to answer it again.
    fn handed_launch(&self, prompt: &str, session: &str, workspace: &Path) -> Launch {
        let mut options = self.relaunch.clone();
        let model = (self.chat.combo_name().map(str::to_owned))
            .or_else(|| self.chat.active().map(|model| model.qualified()));
        if let Some(model) = model {
            options.extend(["--model".to_owned(), model]);
        }
        let mode = self.mode().name().to_owned();
        options.extend(["--permission-mode".to_owned(), mode]);
        if self.running.is_some() && prompt.is_empty() {
            options.push(REPLY_ON_RESUME.to_owned());
        }
        let prompt = (!prompt.is_empty()).then(|| prompt.to_owned());
        // The job is named after the prompt given now, or else the conversation's first one.
        let intent = prompt.clone().or_else(|| {
            let first = self.chat.history().iter().find_map(typed);
            first.or_else(|| self.running.as_ref()?.prompt.as_ref().map(Draft::text))
        });
        let intent = intent.unwrap_or_else(|| NO_INTENT.to_owned());
        let reply = (self.chat.history().iter().rev()).find_map(replied);
        // The job record takes these from the conversation: no credential Ryuzi holds goes there.
        let mask = self.credential_mask();
        let handed = Some(Handed {
            intent: mask.redact(&intent),
            reply: reply.map(|reply| mask.redact(&reply)),
        });
        Launch {
            session_id: crate::adapters::output::history::new_session_id(),
            workspace: workspace.to_string_lossy().into_owned(),
            prompt,
            options,
            created_at: crate::adapters::output::process::now_ms(),
            source: Source::Slash,
            resumed: Some(Resumed {
                from: session.to_owned(),
                copy: true,
            }),
            handed,
        }
    }

    /// Takes the service's answer to a handoff. Once it holds the Session, the running Turn stops
    /// with nothing more recorded, and the block to print as the shell ends is returned. A
    /// failure leaves the Session here and says why under the command's line; after the question
    /// at exit the shell ends all the same (exit-dialog-kinds-120x40.json, fail-daemon and
    /// fail-jobs).
    pub(in super::super) fn handed_off(
        &mut self,
        transcript: &mut Vec<Entry>,
    ) -> Option<HandedOff> {
        let Some(Panel::Backgrounding(handoff)) = &self.panel else {
            return None;
        };
        let answer = match handoff.answer.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("The handoff ended with no answer.".into()),
        };
        let Some(Panel::Backgrounding(handoff)) = self.panel.take() else {
            return None;
        };
        match (answer, handoff.asker) {
            (Ok(()), asker) => {
                self.leave_turn();
                let mut block = cli::background::block(&handoff.short, false, None);
                if matches!(asker, Asker::Exit(_)) {
                    // Nothing that runs here goes with the Session.
                    let stopped = not_moved(&self.ending_work());
                    block.extend(stopped.map(|line| line + "\n"));
                }
                Some(HandedOff::Moved(block))
            }
            (Err(reason), Asker::Exit(_)) => Some(HandedOff::Failed(reason)),
            (Err(reason), Asker::Command(line)) => {
                let result = vec![reason];
                self.command(&line, &result);
                transcript.push(Entry::Submitted { line, result });
                None
            }
        }
    }

    /// Keeps a handed-over Session's copy of the conversation at once, bound to where its
    /// requests go, so that it can be opened again before its first Turn.
    pub(in super::super) fn keep_copy(&mut self, transcript: &mut Vec<Entry>) {
        let Some(journal) = &self.journal else {
            return;
        };
        let mut journal = journal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        journal.protect(self.credential_mask());
        journal.bind_recipient(self.recipient(true).as_deref());
        if let Err(why) = journal.publish() {
            transcript.push(Entry::Notice(format!(
                "The Session could not be recorded: {why}"
            )));
        }
    }

    /// Answers the Turn this Session was handed over in, whose prompt `pending` and the context
    /// after it its journal holds (slash-background-120x40.json, `busy`).
    pub(in super::super) fn answer_unanswered(
        &mut self,
        (pending, context): (Message, Vec<Message>),
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) {
        let outgoing = match self
            .chat
            .submit_message(pending.clone(), &Mentioned::default())
        {
            Ok(outgoing) => outgoing,
            Err(denied) => {
                transcript.push(Entry::Notice(selection::denied(&denied)));
                return;
            }
        };
        if let Some(journal) = &self.journal {
            let mut journal = journal
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            journal.protect(self.credential_mask());
            journal.bind_recipient(self.recipient(true).as_deref());
        }
        let mode = self.mode();
        let hooks = self.actions.as_ref().and_then(|_| self.turn_hooks());
        let mut running = super::submit::start(
            &mut self.turns,
            Some(context),
            outgoing,
            self.fallback.as_ref(),
            None,
            (pending, mode, false),
            Vec::new(),
            hooks,
            now,
        );
        running.look = super::spinner::read(self.places.as_ref().and_then(Places::root));
        self.running = Some(running);
    }

    /// Ends the work that holds the Session's Actions as the shell ends: the running Turn and a
    /// command typed in shell mode. A command of theirs would keep the worktree it works in from
    /// its removal (fixtures/background/worktree-shell-120x40.json, command-remove and
    /// shell-remove). The work in the background ends as the Actions are dropped.
    pub(in super::super) fn leave_work(&mut self) {
        self.leave_turn();
        let deadline = Instant::now() + Duration::from_secs(5);
        self.leave_user_shell(deadline);
        while !self.turns.interrupted_ended() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Stops the running Turn for a Session that has been handed over: its tool work ends and it
    /// records nothing more, so that the copy holds the Turn as it was left.
    fn leave_turn(&mut self) {
        if self.running.is_none() {
            return;
        }
        // An unconfirmed prompt is waited for: the copy takes it from the journal.
        let deadline = Instant::now() + Duration::from_secs(5);
        while matches!(self.turns.interrupt(), Interrupted::Stopping) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        self.running = None;
    }

    /// Runs `/stop`, typed as `line`, in a background Session: the command is kept, unless a Turn
    /// runs, and the service stops the Session, this process with it.
    pub(in super::super) fn stop_session(&mut self, line: String, transcript: &mut Vec<Entry>) {
        let Some(job) = self.job.clone() else {
            return;
        };
        if self.running.is_none() {
            self.keep_command(&line, "stop", "", NO_CONTENT, transcript);
        }
        let stopped = daemon::Profile::current()
            .ok_or_else(|| "no profile folder".to_owned())
            .and_then(|profile| daemon::stop_from_session(&profile, &job));
        if let Err(reason) = stopped {
            let short = background::short_id(&job);
            transcript.push(Entry::Notice(format!(
                "couldn't confirm {short} was stopped — {reason}"
            )));
        }
    }

    /// Keeps the command `name`, typed as `line` with `args`: its line in the transcript, with
    /// `output` under it unless it printed nothing, in the journal, and for the Model as a
    /// command it did not see.
    pub(super) fn keep_command(
        &mut self,
        line: &str,
        name: &str,
        args: &str,
        output: &str,
        transcript: &mut Vec<Entry>,
    ) {
        let result: Vec<String> = (output != NO_CONTENT)
            .then(|| output.to_owned())
            .into_iter()
            .collect();
        if self.running.is_none() {
            self.command(line, &result);
            let command = format!(
                "<command-name>/{name}</command-name>\n            \
                 <command-message>{name}</command-message>\n            \
                 <command-args>{args}</command-args>\n"
            );
            let output = format!("<local-command-stdout>{output}</local-command-stdout>\n");
            let blocks = [CAVEAT.to_owned(), command, output].map(Content::Text);
            self.chat.append_local(Message::UserBlocks(blocks.to_vec()));
        }
        transcript.push(Entry::Submitted {
            line: line.to_owned(),
            result,
        });
    }
}

/// The text a person typed in `message`, when it is a prompt: not a command kept for the Model,
/// nor a reminder or a tool's result.
fn typed(message: &Message) -> Option<String> {
    let text = match message {
        Message::User(text) => text,
        Message::UserBlocks(blocks) => blocks.iter().find_map(|block| match block {
            Content::Text(text) => Some(text),
            _ => None,
        })?,
        _ => return None,
    };
    (!text.starts_with('<')).then(|| text.clone())
}

/// The last text of a reply in `message`.
fn replied(message: &Message) -> Option<String> {
    match message {
        Message::Assistant(text) => Some(text.clone()),
        Message::AssistantBlocks(blocks) => blocks.iter().rev().find_map(|block| match block {
            Content::Text(text) => Some(text.clone()),
            _ => None,
        }),
        _ => None,
    }
    .filter(|text| !text.trim().is_empty())
}
