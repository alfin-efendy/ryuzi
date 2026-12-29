//! `/background` and `/stop` in the shell (ticket f12-background-and-delegated-work/20). A shell
//! hands its conversation to the profile's background service as a copy and ends, a background
//! Session's shell sends its attached Client to the agent view instead, and `/stop` there stops
//! the Session (fixtures/background/slash-background-120x40.json, slash-stop-120x40.json). The
//! reference has no `/daemon` (slash-daemon-120x40.json), so there is none here.

use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use super::super::background_exit::{self, not_moved, Asked};
use super::list_agents::CAVEAT;
use super::*;
use crate::adapters::input::cli;
use crate::adapters::output::{daemon, workflow::records};
use crate::application::tools::left_behind;
use crate::domain::background::{self, Handed, Launch, Resumed, Source, REPLY_ON_RESUME};

/// The handoff's progress row (slash-background-120x40.json, `expected.handoffProgress`).
const MOVING: &str = "Moving to the background…";
/// The same after the question at exit (exit-dialog-kinds-120x40.json, move-shell).
const MOVING_OUT: &str = "Moving to background…";
/// What `/background` says before the Session's first prompt (`scenarios.nothingYet`).
const NOTHING_YET: &str = "Nothing to background yet. Send a message first.";
/// What the Session keeps of a command that prints nothing.
pub(super) const NO_CONTENT: &str = "(no content)";
/// What names the job of a conversation without a prompt.
const UNNAMED: &str = "(backgrounded)";

/// Lets the Session the service holds start once the shell has left it, with what goes along
/// then ([`daemon::Accepted::leave`]).
pub(in super::super) type Held = Box<dyn FnOnce(&Carried) + Send>;

/// How the service is asked for the Session of a launch in a workspace; why it is not there.
pub(in super::super) type Service = fn(&Path, &Launch) -> Result<Held, String>;

/// Who asked for a handoff.
enum Asker {
    /// `/background`, typed as this line.
    Command(String),
    /// Left on an empty composer.
    Left,
    /// The question at exit, which was asked this way.
    Exit(Asked),
}

/// A handoff the service has not answered yet: who asked for it, when it began, the id of the
/// Session it asks for, its short id and the service's answer.
pub(super) struct Backgrounding {
    asker: Asker,
    started: Instant,
    session: String,
    short: String,
    answer: Receiver<Result<Held, String>>,
}

/// How the shell ends once the service answered a handoff.
#[derive(Debug, PartialEq, Eq)]
pub(in super::super) enum HandedOff {
    /// Under this block, printed as the shell ends: the service holds the Session.
    Block(String),
    /// As the agent view, with the Session of this short id in it.
    View(String),
    /// With this reason: the service does not hold the Session, and the person had chosen to exit.
    Failed(String),
}

impl Backgrounding {
    /// The panel in the composer's place while the service takes the Session.
    pub(super) fn rows(&self, width: usize, still: bool) -> Vec<String> {
        match self.asker {
            Asker::Command(_) | Asker::Left => {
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
    /// any other shell hands its conversation over, unless it has none yet. A prompt its hooks
    /// still look at is none (slash-background-hook-120x40.json): with nothing before it the
    /// notice for the row above the draft is given back and the Turn goes on; otherwise the prompt
    /// is left behind, and the copy waits for one. What waits in a pause goes along as `waiting`,
    /// before `prompt`.
    pub(in super::super) fn background(
        &mut self,
        line: String,
        prompt: &str,
        waiting: &[Draft],
        session: &str,
        workspace: &Path,
        transcript: &mut Vec<Entry>,
    ) -> Option<&'static str> {
        if let Some(job) = self.job.clone() {
            self.keep_command(&line, "background", prompt, NO_CONTENT, transcript);
            give_to_view(&job, transcript);
            return None;
        }
        if !self.begun() {
            self.keep_command(&line, "background", prompt, NOTHING_YET, transcript);
            return None;
        }
        if self.judged().is_some() && !self.said() {
            return Some(NOTHING_YET);
        }
        let waiting = (!waiting.is_empty()).then(|| Draft::join(waiting).echo());
        let given = (!prompt.is_empty()).then(|| prompt.to_owned());
        let prompts = waiting.into_iter().chain(given);
        let prompt = prompts.collect::<Vec<_>>().join("\n");
        self.hand_over(Asker::Command(line), &prompt, session, workspace);
        None
    }

    /// Hands the Session `session` in `workspace` over as the person chose at exit, with what waits
    /// in a pause.
    pub(in super::super) fn move_out(
        &mut self,
        waiting: &[Draft],
        session: &str,
        workspace: &Path,
    ) {
        if let Some(Panel::BackgroundExit(dialog)) = &self.panel {
            let asker = Asker::Exit(dialog.asked);
            self.hand_over(asker, &Draft::join(waiting).echo(), session, workspace);
        }
    }

    /// Whether the Session moves out after the question at exit, which no key takes back
    /// (exit-dialog-kinds-120x40.json, move-ctrlc).
    pub(in super::super) fn moves_out(&self) -> bool {
        matches!(&self.panel, Some(Panel::Backgrounding(handoff))
            if matches!(handoff.asker, Asker::Exit(_)))
    }

    /// Sends the Client of this background Session to the agent view, as Left asks on an empty
    /// composer: the Session runs on (agent-view-actions-120x40.json, `attached`).
    pub(in super::super) fn give_client(&self, transcript: &mut Vec<Entry>) {
        if let Some(job) = &self.job {
            give_to_view(job, transcript);
        }
    }

    /// Hands the Session `session` in `workspace` over for a shell that becomes the agent view,
    /// or a Session that waits for its first prompt where it has none yet
    /// (agent-view-actions-120x40.json). The `prompts` that wait go along
    /// (agent-view-leaving-120x40.json, `queued`).
    pub(in super::super) fn leave_for_agents(
        &mut self,
        prompts: &[Draft],
        session: &str,
        workspace: &Path,
    ) {
        let prompt = Draft::join(prompts).echo();
        self.hand_over(Asker::Left, &prompt, session, workspace);
    }

    /// Whether work runs that a Session handed over now would lose or repeat: the running Turn,
    /// until it waits before its next request ([`Running::handoff`]), a compaction or another
    /// operation, a sign-in and a command typed in shell mode. While all accounts are used up
    /// neither a Turn nor a compaction works: what waits there begins again as well (ADR 0101).
    pub(in super::super) fn works(&self) -> bool {
        let turn = (self.running.as_ref()).is_some_and(|running| running.handoff.is_none());
        let works = turn || self.operation.is_some();
        works && !self.paused() || self.signing_in() || self.user_shell.is_some()
    }

    /// The prompt that no journal holds yet: it waits for an automatic compaction or for its hooks.
    pub(in super::super) fn unrecorded_prompt(&self) -> Option<&Draft> {
        if let Some(running) = self.judged() {
            return running.prompt.as_ref();
        }
        match self.operation.as_ref()?.automatic.as_ref()? {
            Waiting::Prompt(waiting) => Some(&waiting.submission.draft),
            Waiting::Job(_) => None,
        }
    }

    /// The running Turn while hooks still look at its prompt, which they may block or add to.
    fn judged(&self) -> Option<&Running> {
        (self.running.as_ref()).filter(|_| self.turns.prompt_in_hooks())
    }

    /// Whether the words of a reply come in now.
    pub(in super::super) fn replying(&self) -> bool {
        (self.running.as_ref()).is_some_and(|running| !running.block.is_empty())
    }

    /// How many sub-agents of the running Turn it waits for.
    pub(in super::super) fn running_agents(&self) -> usize {
        self.running.as_ref().map_or(0, |running| {
            let calls = running.calls.call.iter().chain(&running.calls.pending);
            calls
                .filter(|call| call.tool == "Agent" && call.phase == Phase::Running)
                .count()
        })
    }

    /// Keeps a Session here that waits to be left: its work was stopped, or failed.
    pub(super) fn stop_departure(&mut self) {
        if let Some(departure) = &mut self.departure {
            departure.stopped = true;
        }
    }

    /// Whether the conversation has something to hand over: a prompt, a command for the shell
    /// (agent-view-leaving-120x40.json, `shell-only`), a reply or a running Turn. What a command
    /// of Ryuzi's said is nothing.
    pub(super) fn begun(&self) -> bool {
        self.running.is_some() || self.said()
    }

    /// Whether the history holds something to hand over.
    fn said(&self) -> bool {
        let command =
            |text: &str| text.starts_with("<local-command-") || text.starts_with("<command-name>");
        let said = |message: &Message| match message {
            Message::System(_) | Message::Attached(_) => false,
            Message::UserBlocks(blocks) => {
                (blocks.iter()).any(|block| !matches!(block, Content::Text(text) if command(text)))
            }
            _ => true,
        };
        self.chat.history().iter().any(said)
    }

    /// Whether the history ends in something of the user's that no reply followed.
    fn unreplied(&self) -> bool {
        let last = self
            .chat
            .history()
            .iter()
            .rev()
            .find_map(|message| match message {
                Message::User(_) | Message::ExpandedPrompt { .. } | Message::UserBlocks(_) => {
                    Some(true)
                }
                Message::Assistant(_) | Message::AssistantBlocks(_) => Some(false),
                _ => None,
            });
        last == Some(true)
    }

    /// Asks the service to take the Session, as [`Self::handed_launch`] describes it.
    fn hand_over(&mut self, asker: Asker, prompt: &str, session: &str, workspace: &Path) {
        let kept = self.keep_local_commands();
        let launch = self.handed_launch(&asker, prompt, session, workspace);
        let (session, short) = (launch.session_id.clone(), launch.short().to_owned());
        let (sender, answer) = mpsc::channel();
        let service = self.service;
        thread::spawn(move || {
            let held = kept.and_then(|()| service(Path::new(&launch.workspace), &launch));
            let _ = sender.send(held);
        });
        self.panel = Some(Panel::Backgrounding(Backgrounding {
            asker,
            started: Instant::now(),
            session,
            short,
            answer,
        }));
    }

    /// Writes the commands of shell mode that ran before the first prompt, which the journal does
    /// not hold until then, for the copy to hold them.
    fn keep_local_commands(&self) -> Result<(), String> {
        if !self.said() {
            return Ok(());
        }
        self.try_record(|journal| match journal.kept() {
            true => Ok(()),
            false => (self.chat.history().iter()).try_for_each(|message| journal.message(message)),
        })
    }

    /// The request that hands the Session `session` in `workspace` over as a copy, or, where it
    /// holds nothing yet, asks for a new one: the launch's options with the effort level the
    /// person chose, the Model or Combo and the permission mode the shell has now, during a Turn
    /// the request to answer it again, what goes along ([`Self::carried`]) and `prompt`. One given
    /// with `/background` takes the Turn's place; one that waited for the Turn follows it, as one
    /// given while the Turn waits for an account does.
    fn handed_launch(
        &self,
        asker: &Asker,
        prompt: &str,
        session: &str,
        workspace: &Path,
    ) -> Launch {
        let given = matches!(asker, Asker::Command(_)) && !prompt.is_empty();
        let effort =
            (self.chat.active()).and_then(|model| self.effort.selected(&model.provider, &model.id));
        let mut options: Vec<String> = (effort.into_iter())
            .flat_map(|level| ["--effort".to_owned(), level])
            .chain(self.relaunch.iter().cloned())
            .collect();
        let model = (self.chat.combo_name().map(str::to_owned))
            .or_else(|| self.chat.active().map(|model| model.qualified()));
        if let Some(model) = model {
            options.extend(["--model".to_owned(), model]);
        }
        let mode = self.mode().name().to_owned();
        options.extend(["--permission-mode".to_owned(), mode]);
        let turn = self.running.as_ref();
        let judged = self.judged().is_some();
        // Where hooks still look at the prompt and it is left behind, what came before it is asked
        // about, unless a reply answered that (exit-dialog-kinds-120x40.json, hook-first-move and
        // hook-move).
        let asks = !judged || self.unreplied() && !matches!(asker, Asker::Left);
        if turn.is_some() && asks && (!given || self.paused()) {
            options.push(REPLY_ON_RESUME.to_owned());
        }
        let prompt = (!prompt.is_empty()).then(|| prompt.to_owned());
        // The job is named after the prompt given with the command, or else the conversation's last
        // one (agent-view-leaving-120x40.json, `named`; chunk-91ax2v50.js, `aUt`).
        // A prompt that hooks still look at names nothing where it is left behind
        // (slash-background-hook-120x40.json).
        let running = turn.filter(|_| !judged || matches!(asker, Asker::Left));
        let intent = (prompt.clone().filter(|_| given))
            .or_else(|| running?.prompt.as_ref().map(Draft::text))
            .or_else(|| self.chat.history().iter().rev().find_map(typed))
            .or_else(|| self.begun().then(|| UNNAMED.to_owned()));
        let reply = (self.chat.history().iter().rev()).find_map(replied);
        // The job record takes these from the conversation: no credential Ryuzi holds goes there.
        let mask = self.credential_mask();
        let handed = intent.map(|intent| Handed {
            intent: mask.redact(&intent),
            reply: reply.map(|reply| mask.redact(&reply)),
        });
        Launch {
            session_id: crate::adapters::output::history::new_session_id(),
            workspace: workspace.to_string_lossy().into_owned(),
            prompt,
            options,
            created_at: crate::adapters::output::process::now_ms(),
            source: match asker {
                Asker::Left => Source::Left,
                Asker::Command(_) | Asker::Exit(_) => Source::Slash,
            },
            // Such a prompt is in no journal: with nothing before it there is nothing to open.
            resumed: (self.said() || turn.is_some() && !judged).then(|| Resumed {
                from: session.to_owned(),
                copy: true,
            }),
            handed,
            carried: Some(self.carried(asker, self.unrecorded_words(), &self.untold_work())),
        }
    }

    /// What goes along with the conversation as it is now: the rules and folders of the Session,
    /// and what is told of the work `untold`. Only Left takes the task list and the `words` of a
    /// reply that had come (slash-background-state-120x40.json, `tasks`, `cut` and `left`;
    /// agent-view-leaving-120x40.json, `words`). These go to files: no credential Ryuzi holds goes
    /// there. A rule and a folder are what they were given as, or they would not hold.
    fn carried(
        &self,
        asker: &Asker,
        words: Option<String>,
        untold: &[left_behind::Work],
    ) -> Carried {
        let left = matches!(asker, Asker::Left);
        let mut tasks = match left {
            true => tools::judged(&self.judgement).tasks().to_vec(),
            false => Vec::new(),
        };
        let mut ended = left_behind::ended(untold);
        let mask = self.credential_mask();
        (tasks.iter_mut()).for_each(|task| mask.redact_json(None, task));
        for text in ended.iter_mut().flat_map(|notices| &mut notices.texts) {
            *text = mask.redact(text);
        }
        Carried {
            tasks,
            words: words.filter(|_| left),
            ended,
            accounts: self.chat.accounts_in_use(),
            ..self.grants()
        }
    }

    /// The rules and folders of the Session, those of its launch options that the person took back
    /// among them.
    fn grants(&self) -> Carried {
        let judged = tools::judged(&self.judgement);
        let launched = judged.policy.given_by(permission::Source::CliArg);
        let dropped = self.launch_rules.iter();
        let folders = judged.places.additional().iter();
        Carried {
            rules: judged.policy.given_by(permission::Source::Session),
            dropped: (dropped.filter(|rule| !launched.contains(rule)))
                .cloned()
                .collect(),
            // The settings give the Session theirs.
            folders: (folders.filter(|folder| !self.settings_folders.contains(folder)))
                .filter_map(|folder| folder.to_str().map(str::to_owned))
                .collect(),
            ..Default::default()
        }
    }

    /// The words that have come of a reply the copy does not hold: it is not recorded yet, or its
    /// calls gave no result, and then the copy leaves it out.
    fn unrecorded_words(&self) -> Option<String> {
        let running = self.running.as_ref()?;
        let log = running.log.lock().unwrap_or_else(|p| p.into_inner());
        let mut saved = journal::history(&log.records);
        drop(log);
        let calls = |blocks: &[Content]| blocks.iter().any(|it| matches!(it, Content::ToolUse(_)));
        if matches!(saved.last(), Some(Message::AssistantBlocks(blocks)) if calls(blocks)) {
            saved.pop();
        }
        let said = format!("{}{}", running.reply, running.block);
        // Before it is cut, which would leave a credential's end.
        let words = self
            .credential_mask()
            .redact(super::submit::unrecorded(&said, &saved));
        left_behind::words(&words)
    }

    /// Leaves the Session `session` what the agents of the workflow runs among `untold` gave, for
    /// the call that resumes a run there. The reference links the runs' folders.
    fn leave_runs(&self, untold: &[left_behind::Work], session: &str) {
        let Some(journal) = self.journal.as_ref().and_then(transcript_path) else {
            return;
        };
        let (from, to) = (journal.with_extension(""), journal.with_file_name(session));
        for work in untold {
            if let left_behind::Kind::Workflow { run, .. } = &work.kind {
                // A run without its journal cannot be resumed, which the call then says.
                let _ = records::copy_journal(&from, &to, run);
            }
        }
    }

    /// Takes the service's answer to a handoff. Once it holds the Session, the work of this one
    /// stops with nothing more recorded, and how the shell ends is returned. A failure leaves the
    /// Session here and says why, under the command's line where there is one; after the question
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
        let held = match (answer, &handoff.asker) {
            (Ok(held), _) => held,
            (Err(reason), Asker::Exit(_)) => return Some(HandedOff::Failed(reason)),
            (Err(reason), Asker::Command(line)) => {
                let result = vec![reason];
                self.command(line, &result);
                let line = line.clone();
                transcript.push(Entry::Submitted { line, result });
                return None;
            }
            (Err(reason), Asker::Left) => {
                transcript.push(not_opened(&reason));
                return None;
            }
        };
        // Nothing that runs here goes with the Session. The end of the Turn already stops some.
        let (ended, mut untold) = (self.ending_work(), self.untold_work());
        self.turns.handed_over();
        let words = self.leave_work();
        self.end_agents(&mut untold);
        self.leave_runs(&untold, &handoff.session);
        held(&self.carried(&handoff.asker, words, &untold));
        let ended: Vec<_> = ended.iter().map(background_exit::Work::of).collect();
        let stopped = not_moved(&ended);
        let block = |stopped: Option<String>| {
            let mut block = cli::background::block(&handoff.short, false, None);
            block.extend(stopped.map(|line| line + "\n"));
            HandedOff::Block(block)
        };
        Some(match handoff.asker {
            Asker::Left => HandedOff::View(handoff.short),
            Asker::Command(_) => block(None),
            Asker::Exit(_) => block(stopped),
        })
    }

    /// Takes `carried` along, what is left of what the shell that handed this Session over sent.
    /// The notices in `history` were told before the Session's process ended, and are not told
    /// again.
    pub(in super::super) fn take_along(&mut self, mut carried: Carried, history: &[Message]) {
        let told = |notice: &str| {
            history.iter().any(|message| match message {
                Message::User(text) => text == notice,
                Message::UserBlocks(blocks) => (blocks.iter())
                    .any(|block| matches!(block, Content::Text(text) if text == notice)),
                _ => false,
            })
        };
        for notices in &mut carried.ended {
            notices.texts.retain(|text| !told(text));
        }
        carried.ended.retain(|notices| !notices.texts.is_empty());
        self.carried = Some(carried);
    }

    /// Of the rules and folders its shell sent along, this Session keeps those that still hold: what
    /// the person takes back here does not come again with a restart, which is narrower than the
    /// recorded wake (slash-background-state-120x40.json, `removed`).
    pub(super) fn drop_what_was_taken_back(&mut self) {
        if self.carried.is_none() {
            return;
        }
        let now = self.grants();
        if let Some(carried) = &mut self.carried {
            carried.rules.retain(|rule| now.rules.contains(rule));
            (carried.folders).retain(|folder| now.folders.contains(folder));
            carried.dropped = now.dropped;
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
        self.resolve_agent_models(&outgoing);
        let mode = self.mode();
        let hooks = self.actions.as_ref().and_then(|_| self.turn_hooks());
        let mut running = super::submit::start(
            &mut self.turns,
            Some(context),
            outgoing,
            self.fallback.as_ref(),
            None,
            (pending, mode, false),
            (&self.judgement, Vec::new()),
            Vec::new(),
            hooks,
            now,
        );
        running.look = super::spinner::read(self.places.as_ref().and_then(Places::root));
        self.running = Some(running);
    }

    /// Ends the work of the Session as the shell ends: the running Turn, a compaction, a sign-in and
    /// a command typed in shell mode. A command of theirs would keep the worktree it works in from
    /// its removal (fixtures/background/worktree-shell-120x40.json, command-remove and
    /// shell-remove), and run on under a shell that becomes the agent view. The work in the
    /// background ends as the Actions are dropped. Gives the words of the Turn's reply that no
    /// record holds.
    pub(in super::super) fn leave_work(&mut self) -> Option<String> {
        let words = self.leave_turn();
        if let Some(op) = self.operation.take() {
            op.interrupt.set();
        }
        self.stop_sign_in();
        let deadline = Instant::now() + Duration::from_secs(5);
        self.leave_user_shell(deadline);
        while !self.turns.interrupted_ended() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        words
    }

    /// Stops the running Turn for a Session that has been handed over: its tool work ends and it
    /// records nothing more, so that the copy holds the Turn as it was left. Gives the words that
    /// had come of a reply the copy does not hold.
    fn leave_turn(&mut self) -> Option<String> {
        self.running.as_ref()?;
        // An unconfirmed prompt is waited for: the copy takes it from the journal, unless its
        // hooks were still at it.
        let deadline = Instant::now() + Duration::from_secs(5);
        while matches!(self.turns.interrupt(), Interrupted::Stopping) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let words = self.unrecorded_words();
        self.running = None;
        words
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

/// Sends the Client attached to the background Session of the job `job` to the agent view.
fn give_to_view(job: &str, transcript: &mut Vec<Entry>) {
    let left = daemon::Profile::current()
        .ok_or_else(|| "no profile folder".to_owned())
        .and_then(|profile| daemon::leave(&profile, job));
    if let Err(reason) = left {
        transcript.push(not_opened(&reason));
    }
}

fn not_opened(reason: &str) -> Entry {
    Entry::Notice(format!("Couldn't open the agent view: {reason}"))
}

/// The text a person typed in `message`, when it is a prompt: not a command kept for the Model,
/// nor a reminder, a tool's result or what another agent sent.
fn typed(message: &Message) -> Option<String> {
    let text = match message {
        Message::User(text) => text,
        Message::UserBlocks(blocks) => blocks.iter().find_map(|block| match block {
            Content::Text(text) => Some(text),
            _ => None,
        })?,
        _ => return None,
    };
    (!text.starts_with('<') && peers::replayed(text).is_none()).then(|| text.clone())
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
