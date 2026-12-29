use super::super::background_panel::Count;
use super::loops::Scheduled;
use super::*;
use crate::adapters::output::safe_mode;
use crate::application::session::ToolRecord;
use crate::domain::looping;
use crate::domain::permission::Rule;
use crate::domain::statusline;
use crate::domain::worktree::resuming;

impl Conversation {
    /// A submitted prompt: echoed, and sent on its own thread when the Session may send it, or
    /// refused: with no Model after a launch whose configured Model named none, in that error's
    /// words (ADR 0036). The thread sends it once the journal has recorded it (and, in a reopened
    /// Session, what the Session owed it first), so that the prompt and its spinner are drawn
    /// before the journal's first record takes its lock and syncs it, as the comparator draws them
    /// at once (wave 9 report, finding 1c). A prompt the journal cannot record is not sent. What
    /// its mentions attach goes just before it, and each attachment's row under its echo
    /// (fixtures/discovery/mention-submit-120x40.json).
    pub fn submit(&mut self, draft: Draft, now: Instant, transcript: &mut Vec<Entry>) {
        self.submit_message(
            Submission {
                request: Message::User(draft.request()),
                recorded: Message::User(draft.text()),
                draft,
            },
            None,
            now,
            transcript,
        );
    }

    pub fn take_approved_command(&mut self) -> Option<Invocation> {
        self.approved_command.take()
    }

    pub fn answer_command_transfer(&mut self, accept: bool) {
        self.chat.answer_combo(accept);
    }

    pub fn submit_command(
        &mut self,
        invocation: Invocation,
        metadata: String,
        body: String,
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) {
        let line = invocation.line.clone();
        let message = Message::ExpandedPrompt {
            line: line.clone(),
            metadata,
            body,
        };
        self.submit_message(
            Submission {
                draft: line.as_str().into(),
                request: message.clone(),
                recorded: message,
            },
            Some(invocation),
            now,
            transcript,
        );
    }

    pub(super) fn submit_message(
        &mut self,
        submission: Submission,
        invocation: Option<Invocation>,
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) {
        for text in accounts::billing_warnings(&self.chat.billing_kinds(), self.chat.is_combo()) {
            if !self.warned_billing.contains(&text) {
                self.warned_billing.push(text);
                transcript.push(Entry::Notice(text.into()));
            }
        }
        self.placeholder = None;
        let line = submission.draft.echo();
        let root = self.places.as_ref().and_then(Places::root);
        // Only a typed prompt's mentions attach files.
        let mentioned = match (&submission.recorded, &self.attach) {
            (Message::User(text), Some(attach)) => attach(text, root.unwrap_or("".as_ref())),
            _ => Mentioned::default(),
        };
        let settings = crate::adapters::output::settings::auto_compact(root);
        if let Some(compaction) =
            self.chat
                .automatic_compaction(&settings, &submission.request, &mentioned.attached)
        {
            let waiting = Waiting::Prompt(Box::new(AutomaticSubmission {
                submission,
                invocation,
                mentioned,
                now,
            }));
            self.compact_before(compaction, line, waiting);
            return;
        }
        self.submit_prepared(submission, invocation, mentioned, now, transcript);
    }

    /// Starts the automatic `compaction` that goes before `waiting`, whose line is `line`.
    fn compact_before(&mut self, compaction: PromptCompaction, line: String, waiting: Waiting) {
        self.end_leave();
        let path = self.journal.as_ref().and_then(transcript_path);
        self.start_operation(line, "Compacting conversation…".into(), move |stop| {
            let (summary, _) = compaction
                .run(path.as_deref(), &stop, None)
                .map_err(|error| failure::reason(&error).into_owned())?;
            summary
                .map(OperationResult::Automatic)
                .ok_or_else(|| "No usable summary returned. The conversation is unchanged.".into())
        });
        self.operation.as_mut().unwrap().automatic = Some(waiting);
    }

    pub(super) fn submit_prepared(
        &mut self,
        submission: Submission,
        invocation: Option<Invocation>,
        mentioned: Mentioned,
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) {
        let line = submission.draft.echo();
        // A command's message is its expansion, a typed prompt's is the prompt.
        let typed = matches!(submission.recorded, Message::User(_));
        let hooks = self.actions.as_ref().and_then(|_| self.turn_hooks());
        let debug_command = invocation
            .as_ref()
            .is_some_and(|i| i.command.file.is_none() && i.command.name == "debug");
        let granted = (invocation.as_ref())
            .filter(|i| i.command.file.is_none() && i.command.name == statusline::NAME)
            .filter(|_| !safe_mode::on())
            .map(|_| statusline::grants())
            .unwrap_or_default();
        // The images whose chips the prompt holds follow its text in its message, then the paths
        // they are stored at, and a row under its echo shows each chip
        // (fixtures/terminal/image-paste-120x40.json, explore).
        let pasted = submission.draft.sent_images();
        let chips: Vec<Entry> = pasted
            .iter()
            .map(|image| Entry::Pasted(super::super::draft::image_chip(image.number)))
            .collect();
        let images = (!pasted.is_empty()).then(|| {
            let blocks = pasted
                .iter()
                .map(|image| Content::Image((*image.image).clone()));
            let sources = pasted.iter().filter_map(|image| image.source.as_ref());
            let sources = sources.map(|path| Content::Text(format!("[Image: source: {path}]")));
            Message::UserBlocks(blocks.chain(sources).collect())
        });
        if let Some(images) = &images {
            self.chat.note_prompt_context(images.clone());
        }
        self.take_up_agent_files();
        let (mut request, mut recorded) = (submission.request.clone(), submission.recorded.clone());
        if let Some(attached) = &self.attached {
            request = behind(attached.text.clone(), request);
            recorded = behind(attached.text.clone(), recorded);
        }
        if let Some(notice) = &self.job_reports.passed {
            request = behind(notice.clone(), request);
            recorded = behind(notice.clone(), recorded);
        }
        let submitted = self.chat.submit_message(request, &mentioned);
        if let (Err(_), Some(images)) = (&submitted, &images) {
            self.chat.withdraw_prompt_context(images);
        }
        let result = match (submitted, &self.launch_error) {
            (Ok(outgoing), _) => {
                let passed = self.job_reports.passed.take();
                self.attached = None;
                let asks_title = self.generate_titles
                    && invocation.is_none()
                    && !self.named()
                    && self.session_title.is_none()
                    && super::super::terminal::title_enabled();
                // A blocked prompt is never sent, so the title request waits for the prompt's hooks.
                let judged = hooks
                    .as_ref()
                    .is_some_and(driver::TurnHooks::judges_prompts);
                let asked_title =
                    asks_title && !judged && self.titles.ask(&outgoing, &submission.request);
                let unasked_title =
                    (asks_title && judged).then(|| (outgoing.title_route(), submission.request));
                if let Some(journal) = &self.journal {
                    let mut journal = journal
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    journal.protect(self.credential_mask());
                    journal.bind_recipient(self.recipient(true).as_deref());
                }
                self.points.push(Point {
                    line: line.clone(),
                    sent: now,
                    history: Some(self.chat.history().len()),
                    transcript: transcript.len(),
                    index: self.prompts,
                });
                self.prompts += 1;
                self.usage.prompt_id = hooks.as_ref().map(|turn| turn.prompt_id().to_owned());
                let attached = mentioned.attached.clone();
                self.snapshot_shells();
                self.chat.elsewhere().prompted();
                self.resolve_agent_models(&outgoing);
                let mode = self.mode();
                let mut running = start(
                    &mut self.turns,
                    None,
                    outgoing,
                    self.fallback.as_ref(),
                    Some(submission.draft),
                    (recorded, mode, true),
                    (&self.judgement, granted),
                    attached,
                    hooks,
                    now,
                );
                running.asked_title = asked_title;
                running.unasked_title = unasked_title;
                running.passed = passed;
                running.invocation = invocation;
                running.look = super::spinner::read(self.places.as_ref().and_then(Places::root));
                self.running = Some(running);
                mentioned.rows
            }
            (Err(Denied::NoModel), Some(error)) => vec![error.clone()],
            (Err(Denied::OtherProvider { .. }), _) if self.chat.pending_combo().is_some() => {
                self.panel = Some(Panel::Transfer {
                    drawn: PromptFrame::Pending,
                    submission: Box::new(submission),
                    invocation,
                    destination: self.chat.pending_combo().unwrap(),
                    waiting: None,
                    confirm: false,
                });
                return;
            }
            (Err(denied), _) => vec![selection::denied(&denied)],
        };
        transcript.push(match typed {
            true => Entry::prompt(line, result),
            false => Entry::Submitted { line, result },
        });
        transcript.extend(chips);
        self.show_stop_rows(transcript);
        if debug_command {
            if let Some(log) = &self.debug_log {
                transcript.push(Entry::Notice(log.notice()));
            }
        }
    }

    /// The running Turn's prompt could not be recorded, so it was not sent: the Session drops
    /// it, and the row under it says why, as a notice after a Cron job's row does; a background
    /// command's notification leaves only its row ([`Conversation::notify`]).
    pub(super) fn unrecorded(&mut self, failure: &PromptFailure, transcript: &mut Vec<Entry>) {
        let mut running = self.running.take();
        // Its command does nothing, so what works in the background gains nothing by it.
        self.end_leave();
        let passed = running.as_mut().and_then(|running| running.passed.take());
        self.job_reports.untold(passed);
        let scheduled = running.as_ref().is_some_and(|running| running.scheduled);
        // A prompt that was not sent names no Session.
        if running.as_ref().is_some_and(|running| running.asked_title) {
            self.titles = TitleRequests::default();
            self.unrecorded_title = None;
        }
        let draft = running.and_then(|running| running.prompt);
        self.chat.fail();
        // The journal did not take the prompt, so it has no number there.
        self.prompts = self.prompts.saturating_sub(1);
        self.points.retain(|point| point.index < self.prompts);
        if scheduled {
            transcript.push(Entry::Notice(match failure {
                PromptFailure::Blocked(reason) => reason.clone(),
                PromptFailure::Journal(why) => {
                    format!("The Session could not be recorded: {why}")
                }
            }));
        }
        if draft.is_none() {
            return;
        }
        let prompt = transcript
            .iter_mut()
            .rev()
            .find(|entry| matches!(entry, Entry::Submitted { .. } | Entry::SlashPrompt { .. }));
        if let Some(entry) = prompt {
            match failure {
                PromptFailure::Blocked(reason) => {
                    self.blocked_draft = draft;
                    *entry = Entry::Notice(reason.clone());
                }
                PromptFailure::Journal(why) => {
                    if let Entry::Submitted { result, .. } | Entry::SlashPrompt { result, .. } =
                        entry
                    {
                        result.push(format!("The Session could not be recorded: {why}"));
                    }
                }
            }
        }
    }

    /// With no Turn running and no unrelated panel open, the end of a background command the Actions
    /// started draws its summary as a row of its own and sends its notification as the next
    /// prompt, on its own (fixtures/authorization/bash-failures-120x40.json and
    /// bash-process-control-120x40.json, the wait for the command's end): '● Background command
    /// "{description}" completed (exit code 0)', then the reply and the completion row. The
    /// journal records the notification as the prompt, which a reopened transcript shows as that
    /// row. Without a Model, or with a journal that cannot record it, only the row is drawn.
    /// Reports whether it drew a row.
    pub(super) fn notify(&mut self, now: Instant, transcript: &mut Vec<Entry>) -> bool {
        if !matches!(
            self.panel,
            None | Some(Panel::Background(_) | Panel::BackgroundExit(_) | Panel::WorktreeExit(_))
        ) {
            return false;
        }
        let Some((actions, _)) = &self.actions else {
            return false;
        };
        let mut actions = match actions.try_lock() {
            Ok(actions) => actions,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return false,
        };
        // Whether one left its worktree is known once its run has ended.
        let untold = std::mem::take(&mut self.agents.untold);
        let ends = |task: &tools::Background| self.agents.winds_down(task, now);
        let (ends, ended): (Vec<_>, Vec<_>) = untold.into_iter().partition(ends);
        self.agents.untold = ends;
        for stopped in ended {
            actions.tell_stop(stopped);
        }
        let batch = actions.notification_batch();
        drop(actions);
        if batch.is_empty() {
            return self.notify_team(now, transcript);
        }
        // A run that went on by itself starts before the Turn of the end before it.
        self.launch_resumed(transcript);
        let hooks = self.turn_hooks();
        // The reply arrives while the exit dialog stays open
        // (fixtures/terminal/composer-shell-background-120x40.json, wait-exit).
        if !self.exit_dialog_open() {
            self.panel = None;
        }
        self.shells_changed();
        let at = transcript.len();
        for ended in &batch {
            // A sub-agent's messages show who sent them
            // (fixtures/background/sub-agent-messages-120x40.json, t-main-idle).
            match peers::replayed(&ended.prompt) {
                Some(rows) => transcript.extend(rows),
                None => transcript.extend(background::told_row(&ended.prompt)),
            }
            if ended.workflow {
                self.workflows.told(&ended.ended.task.id);
            } else if ended.ended.launched.is_some() && self.agents.enabled() {
                let elapsed = ended.ended.shell.started.elapsed();
                self.agents.finish(ended.ended.clone(), elapsed);
            }
        }
        self.settle_waiting(transcript);
        let prompts = batch.iter().map(|n| n.prompt.clone()).collect();
        self.send_unprompted(prompts, at, hooks, now);
        self.show_stop_rows(transcript);
        true
    }

    /// Tells of the work that ended with the shell this Session comes from, the next of what is
    /// told together: a row for each notice, and the notices in a Turn of their own or with the
    /// next request (fixtures/background/slash-background-state-120x40.json, `work-stops`).
    /// Reports whether there was any.
    pub(in super::super) fn tell_ended(
        &mut self,
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) -> bool {
        let ended = self.carried.as_mut().map(|carried| &mut carried.ended);
        let Some(ended) = ended.filter(|ended| !ended.is_empty()) else {
            return false;
        };
        let told = ended.remove(0);
        let at = transcript.len();
        let rows = told
            .texts
            .iter()
            .filter_map(|text| background::told_row(text));
        transcript.extend(rows);
        if told.asks {
            let hooks = self.turn_hooks();
            self.send_unprompted(told.texts, at, hooks, now);
            if let Some(running) = &mut self.running {
                running.untold = true;
            }
        } else {
            let told = told.texts.into_iter().map(Content::Text).collect();
            let told = Message::UserBlocks(told);
            self.record(|journal| journal.message(&told));
            self.chat.append_local(told);
        }
        true
    }

    /// With no run left to tell, the detailed transcript shows the waiting rows as the
    /// completion rows they stand for.
    pub(super) fn settle_waiting(&self, transcript: &mut [Entry]) {
        if self.workflows.pending() > 0 {
            return;
        }
        for entry in transcript {
            if let Entry::Waiting { settled, .. } = entry {
                *settled = true;
            }
        }
    }

    /// Starts a Turn with `texts`, which no one typed: background commands' notifications, a
    /// team's mail, or another Session's messages or idle notices. Their rows start the
    /// transcript's entry `at`. Without a Model, or with a journal that cannot record them, only
    /// the rows are drawn.
    pub(super) fn send_unprompted(
        &mut self,
        texts: Vec<String>,
        at: usize,
        hooks: Option<driver::TurnHooks>,
        now: Instant,
    ) {
        let Some(line) = texts.first().cloned() else {
            return;
        };
        self.placeholder = None;
        // A notice following only a local shell command joins the command's
        // blocks. It is not the first typed prompt (composer-shell-background).
        let shell_first = !self.chat.history().is_empty() && self.only_local_commands();
        let recorded = if texts.len() == 1 && !shell_first {
            Message::User(line.clone())
        } else {
            Message::UserBlocks(texts.into_iter().map(Content::Text).collect())
        };
        let outgoing = if shell_first {
            self.shell_request(recorded.clone())
        } else {
            self.chat
                .submit_message(recorded.clone(), &Mentioned::default())
        };
        let Ok(outgoing) = outgoing else {
            return;
        };
        self.points.push(Point {
            line,
            sent: now,
            history: Some(self.chat.history().len()),
            transcript: at,
            index: self.prompts,
        });
        self.prompts += 1;
        self.resolve_agent_models(&outgoing);
        let mode = self.mode();
        let mut running = start(
            &mut self.turns,
            None,
            outgoing,
            self.fallback.as_ref(),
            None,
            (recorded, mode, false),
            (&self.judgement, Vec::new()),
            Vec::new(),
            hooks,
            now,
        );
        running.look = super::spinner::read(self.places.as_ref().and_then(Places::root));
        self.running = Some(running);
    }

    /// Runs the prompt of a Cron job or a /loop wake-up whose time came while nothing runs and
    /// no dialog is open: a row with when it ran, then the prompt sent as the user's text, which
    /// the transcript does not echo (fixtures/background/cron-fire-120x40.json, fired: '∷ Running
    /// scheduled task (Dec 22 5:25am)'; requests, the last message), a `/loop` prompt aside
    /// ([`Conversation::scheduled`]). A conversation that fills its window is compacted first, as
    /// before a typed prompt. The Model is told of the one-shot jobs missed while no shell was
    /// open before any job runs.
    pub(in super::super) fn fire_scheduled(
        &mut self,
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) -> bool {
        if self.busy() {
            return false;
        }
        let Some((actions, _)) = &self.actions else {
            return false;
        };
        let at = process::now_ms() as i64;
        let mut actions = match actions.try_lock() {
            Ok(actions) => actions,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return false,
        };
        // An open dialog keeps what is due, and not the look at the durable file.
        actions.look_for_jobs(at);
        if !matches!(self.panel, None | Some(Panel::Background(_))) {
            return false;
        }
        let missed = actions.missed_scheduled(at);
        let fired = match missed {
            Some(_) => None,
            None => actions.due_scheduled(at),
        };
        let loops = actions
            .skill_catalog()
            .is_some_and(|catalog| looping::offered(&catalog));
        drop(actions);
        let scheduled = match (missed, fired) {
            (Some(missed), _) => Scheduled::missed(missed, transcript.len()),
            (None, Some(fired)) => self.scheduled(fired, loops, transcript),
            (None, None) => return false,
        };
        self.panel = None;
        self.placeholder = None;
        let settings = crate::adapters::output::settings::auto_compact(
            self.places.as_ref().and_then(Places::root),
        );
        let compaction = self
            .chat
            .automatic_compaction(&settings, &scheduled.message, &[]);
        if let Some(compaction) = compaction {
            self.compact_before(compaction, String::new(), Waiting::Job(scheduled));
            return true;
        }
        self.send_scheduled(scheduled, now, transcript);
        true
    }

    /// Sends what a Cron job or a wake-up runs, or says under its row why it cannot be sent. The
    /// Session's UserPromptSubmit and Stop hooks run as for a typed prompt
    /// (chunk-nnhbb6n2.js `so`). A note on missed jobs has no row: where it cannot be sent, they
    /// stay in the durable file for a later Session, and once it is sent they leave it.
    pub(super) fn send_scheduled(
        &mut self,
        scheduled: Scheduled,
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) {
        let Scheduled {
            prompt,
            message: recorded,
            row,
            wake_up,
            missed,
        } = scheduled;
        let hooks = self.turn_hooks();
        let submitted = self
            .chat
            .submit_message(recorded.clone(), &Mentioned::default());
        let outgoing = match (submitted, &self.launch_error) {
            (Ok(outgoing), _) => outgoing,
            (Err(_), _) if !missed.is_empty() => return,
            (Err(Denied::NoModel), Some(error)) => {
                transcript.push(Entry::Notice(error.clone()));
                return;
            }
            (Err(denied), _) => {
                transcript.push(Entry::Notice(selection::denied(&denied)));
                return;
            }
        };
        if let Some((actions, _)) = self.actions.as_ref().filter(|_| !missed.is_empty()) {
            let mut actions = actions.lock().unwrap_or_else(|p| p.into_inner());
            actions.forget_scheduled(&missed);
        }
        let draft = Draft::from(prompt.as_str());
        let wake = wake_up.then(|| prompt.clone());
        self.points.push(Point {
            line: prompt,
            sent: now,
            history: Some(self.chat.history().len()),
            transcript: row,
            index: self.prompts,
        });
        self.prompts += 1;
        self.resolve_agent_models(&outgoing);
        let mode = self.mode();
        let mut running = start(
            &mut self.turns,
            None,
            outgoing,
            self.fallback.as_ref(),
            Some(draft),
            (recorded, mode, false),
            (&self.judgement, Vec::new()),
            Vec::new(),
            hooks,
            now,
        );
        // The user typed no prompt to give back.
        running.prompt = None;
        running.scheduled = true;
        running.wake = wake;
        running.look = super::spinner::read(self.places.as_ref().and_then(Places::root));
        self.running = Some(running);
        self.show_stop_rows(transcript);
    }

    /// When the shell must look again for a job that comes due while it waits for input: at the
    /// job's time, within a second, or soon while a Turn's thread holds the Actions or the durable
    /// file is looked at; within a second too while that holds jobs that another shell may leave
    /// to this one. The comparator looks every second too (chunk-9rh1ezv6.js, `tn=1000`): a wait
    /// for the whole time would not count the time the machine sleeps, nor follow a clock that is
    /// set.
    pub(super) fn scheduled_deadline(&self, now: Instant) -> Option<Instant> {
        let (actions, _) = self.actions.as_ref()?;
        let actions = match actions.try_lock() {
            Ok(actions) => actions,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return Some(now + POLL),
        };
        let watched = actions.watches_jobs().then_some(f64::MAX);
        let next = match actions.looks_for_jobs() {
            true => 0.0,
            false => actions.next_scheduled().or(watched)?,
        };
        let wait = (next - process::now_ms() as f64).max(0.0);
        let wait = Duration::from_millis(wait.ceil() as u64);
        Some(now + wait.clamp(POLL, SCHEDULED_LOOK))
    }

    pub(super) fn drop_failed_point(&mut self) {
        if let Some(point) = self.points.pop_if(|point| point.index + 1 == self.prompts) {
            self.omitted.push(point.index);
        }
    }

    /// How many background commands and moved MCP calls run: while a Turn's thread holds the
    /// Actions the calls are not known, and the shell looks again. A command that ended is not
    /// counted, whether or not the Model was told of it (bg-monitor-tty-120x40.json, MON_T4).
    fn background_counts(&self) -> Option<Count> {
        let Some((actions, _)) = &self.actions else {
            return Some(Count::of(std::iter::empty(), 0));
        };
        let actions = match actions.try_lock() {
            Ok(actions) => actions,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        let calls = actions.mcp_rows().len();
        Some(Count::of(self.board.commands().iter(), calls))
    }

    /// [`Self::background_counts`], or while a Turn holds the Actions with the moved MCP calls the
    /// footer last saw. A Turn's own commands are counted while it runs
    /// (bg-monitor-tty-120x40.json, MON_T1; exit-dialog-kinds-120x40.json, busy-own).
    pub(super) fn footer_counts(&self) -> Count {
        self.background_counts()
            .unwrap_or_else(|| Count::of(self.board.commands().iter(), self.footer_mcp.len()))
    }

    /// Whether a background command's notification is still to come: a command the Actions
    /// run, or one that ended with its notification queued ([`tools::Actions::running`]), or
    /// something a teammate sent the lead. While a Turn's thread holds the Actions it is not
    /// known, and the shell looks again.
    pub(super) fn notification_pending(&self) -> Option<bool> {
        let Some((actions, _)) = &self.actions else {
            return Some(false);
        };
        let actions = match actions.try_lock() {
            Ok(actions) => actions,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        Some(actions.running() || actions.agents.team.has_mail())
    }

    /// background/shell-turn-footer-120x40.json leaves a draft during a Turn
    /// unmeasured. Keep the mode alone there. Agent rows stay under it
    /// (terminal/background-controls-120x40.json, busy-agent-*, drafted).
    pub fn shell_footer(&self, mode: Mode, empty: bool, width: usize, switching: bool) -> String {
        let footer = self.mode_footer(mode, empty, width, switching);
        // The workflow runs' rows stand under it, after a blank row or under the agents' own.
        let model = self.chat.model_id().unwrap_or_default();
        let runs = self.workflows.rows(width, model);
        if runs.is_empty() {
            return footer;
        }
        let gap = if footer.contains('\n') { "\n" } else { "\n\n" };
        format!("{footer}{gap}{}", runs.join("\n"))
    }

    fn mode_footer(&self, mode: Mode, empty: bool, width: usize, switching: bool) -> String {
        let busy = self.busy() || switching;
        let running = self.footer_counts();
        let count = running.total();
        let mut row = match mode {
            Mode::Default => self.footer.mode(),
            Mode::BypassPermissions => "  ⏵⏵ bypass permissions on".into(),
            Mode::AcceptEdits => "  ⏵⏵ accept edits on".into(),
            Mode::Plan => "  ⏸ plan mode on".into(),
            Mode::DontAsk => "  ⏵⏵ don't ask on".into(),
        };
        // The task count takes the place of the cycle hint (chunk-7efwbsvy.js).
        if mode != Mode::Default && (count == 0 || busy && !empty) {
            row.push_str(" (shift+tab to cycle)");
        }
        // A selected run's keys take the place of the whole mode row (chunk-7efwbsvy.js `Toe`),
        // over the agents' rows.
        if let Some(running) = self.workflows.selected_runs() {
            let [stop, clear] = super::super::background_panel::WORKFLOW_FOCUSED;
            let keys = if running { stop } else { clear };
            return (self.agents.listed() > 0)
                .then(|| self.agents.footer(keys, false, busy, width))
                .flatten()
                .unwrap_or_else(|| keys.into());
        }
        if let Some(footer) = self.agents.footer(&row, empty, busy, width) {
            return footer;
        }
        if busy && !empty {
            return row;
        }
        if let Some(counted) = running.said() {
            row.push_str(&format!(" · {counted}"));
        }
        if busy {
            row.push_str(" · esc to interrupt");
        } else if count == 0 && mode == Mode::Default && self.footer.has_links() {
            self.footer.append(&mut row);
        } else if empty && count == 0 {
            row.push_str(" · ? for shortcuts");
        }
        if empty && count > 0 {
            row.push_str(if self.shell_focus {
                super::super::background_panel::FOCUSED
            } else {
                " · ↓ to manage"
            });
        }
        row
    }

    /// Stops the running Turn through the Session's handle, which stops worker appends before
    /// signalling cancellation. The initial prompt has a separate acknowledgement and precedes
    /// any new records.
    fn stop_turn(
        &mut self,
        stop: Stop,
        transcript: &mut Vec<Entry>,
    ) -> Option<(Running, Vec<Message>)> {
        if self.running.is_some() {
            self.stop_departure();
        }
        let running = self.running.as_mut()?;
        let saved = match self.turns.interrupt() {
            Interrupted::Stopping => {
                running.stopping.get_or_insert(stop);
                return None;
            }
            Interrupted::Failed(why) => {
                self.unrecorded(&why, transcript);
                self.queue_paused = true;
                return None;
            }
            Interrupted::Saved(saved) => saved,
            Interrupted::Idle => Vec::new(),
        };
        Some((self.running.take().unwrap(), saved))
    }

    pub(super) fn record_interruption(
        &mut self,
        saved: &mut Vec<Message>,
        message: Message,
        record: fn(&mut Recorder, &Message) -> Result<(), String>,
        transcript: &mut Vec<Entry>,
    ) -> bool {
        if let Err(why) = self.try_record(|journal| record(journal, &message)) {
            journal::discard_unanswered(saved);
            self.queue_paused = true;
            transcript.push(Entry::Notice(format!(
                "The Session could not be recorded: {why}"
            )));
            return false;
        }
        journal::push_message(saved, message);
        true
    }

    pub(super) fn record_tool_interruption(
        &mut self,
        saved: &mut Vec<Message>,
        mut tail: Vec<Content>,
        waiting: bool,
        transcript: &mut Vec<Entry>,
    ) -> bool {
        // Without a waiting prompt each result has its own record, that of the stopped call
        // first, followed by any amendment and a separate marker.
        if !waiting {
            let results = tail.split_inclusive(|b| matches!(b, Content::ToolResult(_)));
            for (i, blocks) in results.enumerate() {
                let result = Message::UserBlocks(blocks.to_vec());
                let record = match i {
                    0 => |journal: &mut Recorder, result: &Message| {
                        journal.tool(result, ToolRecord::Stopped)
                    },
                    _ => Recorder::message,
                };
                if !self.record_interruption(saved, result, record, transcript) {
                    return false;
                }
            }
            tail.clear();
        }
        // A reopened Session sends the saved marker as is (evidence
        // 3cc1f419-b4cc-491a-b920-69a12d728110, fixtures/sessions/esc-interrupt-resume-120x40.json).
        // A running rejection with a waiting prompt shares the marker's
        // record. At a permission question the result was already recorded.
        let queued_refusal = waiting
            && tail.is_empty()
            && matches!(saved.as_slice(), [.., reply, Message::UserBlocks(results)]
                if single_bash(reply) && matches!(results.first(), Some(Content::ToolResult(r))
                    if r.outcome == Outcome::NotRun && r.content == REJECTED));
        tail.push(Content::Text(INTERRUPTED.into()));
        let record = match queued_refusal {
            true => |journal: &mut Recorder, _: &Message| journal.queued_refusal(),
            false => Recorder::message,
        };
        if !self.record_interruption(saved, Message::UserBlocks(tail), record, transcript) {
            return false;
        }
        // Only the live marker gets the LF (fixtures/terminal/esc-during-tool-call-120x40.json).
        if let Some(Message::UserBlocks(blocks)) = saved.last_mut() {
            if let Some(Content::Text(marker)) = blocks.last_mut() {
                marker.push('\n');
            }
        }
        true
    }

    fn finish_interruption(
        &mut self,
        mut running: Running,
        mut saved: Vec<Message>,
        marker: bool,
        transcript: &mut Vec<Entry>,
    ) -> bool {
        // close_results guarantees that every committed result has already
        // queued its Answered event. Never wait for another worker event.
        let log = running.log.lock().unwrap_or_else(|p| p.into_inner());
        let deferred = log.deferred_call.clone();
        drop(log);
        while let Ok(event) = running.events.try_recv() {
            let Some(event) = Event::shown(event) else {
                continue;
            };
            // Esc can end a call before its results are closed. Its rejection was reported but
            // not recorded: the call is still unanswered, and is closed below as the others are.
            if matches!(&event, Event::Answered { id, .. } if deferred.as_ref() == Some(id)) {
                continue;
            }
            if let Event::Stopped(left) = event {
                background::stopped(
                    &mut self.panel,
                    &mut self.footer_shells,
                    &mut self.footer_mcp,
                    &mut self.shell_focus,
                    left,
                );
                continue;
            }
            if let Event::Compacted(summary, reply) = event {
                let banner = self.classic.then(|| {
                    let path = self.journal.as_ref().and_then(transcript_path);
                    super::compacted_entry(path, self.places.as_ref(), None)
                });
                self.reprint |= banner.is_some();
                self.prompts += 1;
                let points = &mut self.points;
                let place = running.compacted(banner, summary, reply, transcript, points);
                self.inserted.extend(place);
                continue;
            }
            let now = Instant::now();
            if let Event::GoingOn(why, notice) = event {
                let model = self.chat.model_id();
                running.going_on((why, notice), now, transcript, model, &self.preferences);
                continue;
            }
            let label = || {
                let model = self.chat.model_id().unwrap_or_default();
                format!("{} {model}", self.preferences.clock(true))
            };
            let context = CallContext {
                label: &label,
                places: self.places.as_ref(),
                mcp: &self.mcp,
                flat: self.flat,
            };
            (running.calls).tool_event(event, now, context, transcript, &mut self.usage);
        }
        running.end_block(transcript, self.chat.model_id(), &self.preferences);
        let partial = unrecorded(&running.reply, &saved).to_owned();
        let mut additions = Vec::new();
        // Replacement can beat End after the worker recorded a rejection and
        // its cancelled siblings. They get no separate tool marker here.
        if let Some(Message::UserBlocks(blocks)) = saved.last() {
            for call in running.calls.call.iter().chain(&running.calls.pending) {
                if call.tool == tools::plan::ENTER.name
                    && blocks.iter().any(|block| {
                        matches!(block, Content::ToolResult(r) if r.tool_use_id == call.id
                            && matches!(r.content.as_str(), REJECTED | tools::CANCELLED))
                    })
                {
                    transcript.push(entry_rows(Entering::Interrupted));
                }
            }
        }
        let unanswered = journal::unanswered(&saved);
        let tool = marker
            && running.calls.call.as_ref().is_some_and(|call| {
                call.phase == Phase::Running && unanswered.first().is_some_and(|c| c.id == call.id)
            });
        let mut results: Vec<_> = unanswered
            .into_iter()
            .enumerate()
            .map(|(i, call)| {
                // A queued prompt can close the log before the worker receives Yes.
                // If the worker recorded it, it is no longer among the unanswered calls.
                if running.entered_plan() == Some(call.id.as_str()) {
                    transcript.push(entry_rows(Entering::Entered));
                    let entered = ToolResult::ran(&call.id, tools::plan::ENTERED, None);
                    return Content::ToolResult(entered);
                }
                let reason = if i == 0 { REJECTED } else { tools::CANCELLED };
                if call.name == tools::plan::ENTER.name {
                    let entering = if tool && i == 0 {
                        Entering::Declined
                    } else {
                        Entering::Interrupted
                    };
                    transcript.push(entry_rows(entering));
                } else if tool && i == 0 {
                    running.calls.answered(
                        &call.id,
                        &Report::Rejected,
                        (REJECTED, false),
                        true,
                        transcript,
                        &mut self.usage,
                    );
                } else if i != 0 || call.name != "ToolSearch" {
                    running.calls.cancelled(&call.id, transcript);
                }
                Content::ToolResult(ToolResult::not_run(&call.id, reason))
            })
            .collect();
        if !results.is_empty() {
            results.append(
                &mut running
                    .log
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .reminders,
            );
            if tool {
                if !self.record_tool_interruption(&mut saved, results, false, transcript) {
                    self.chat.finish_with(saved);
                    return false;
                }
            } else {
                additions.push(Message::UserBlocks(results));
            }
        }
        let log = running.log.lock().unwrap_or_else(|p| p.into_inner());
        if !log.directories.is_empty() {
            additions.push(Message::System(tools::directories_added(&log.directories)));
        }
        let mut context_anchor = log.context_anchor;
        drop(log);
        if !partial.is_empty() {
            context_anchor.observe(Default::default());
            additions.push(Message::AssistantBlocks(vec![Content::Text(partial)]));
        }
        if marker && !tool {
            additions.push(Message::UserBlocks(vec![Content::Text(
                USER_INTERRUPT.into(),
            )]));
        }
        for message in additions {
            if !self.record_interruption(&mut saved, message, Recorder::message, transcript) {
                self.chat.finish_with(saved);
                return false;
            }
        }
        self.chat.finish_with(saved);
        self.chat.remember_context(context_anchor);
        if marker && !tool {
            transcript.push(Entry::Row(format!("∷ {INTERRUPTION}")));
        }
        true
    }

    /// Ends the running Turn for what waits first: a batch of prompts, sent here, or a command,
    /// which the shell runs next as it does after any Turn
    /// (fixtures/background/batch-command-120x40.json, busy-send and busy-esc).
    pub fn send_now(
        &mut self,
        queue: &mut super::super::shell::Queue,
        interrupted: bool,
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) {
        let Some((running, saved)) = self.stop_turn(Stop::Replace { interrupted }, transcript)
        else {
            return;
        };
        if interrupted {
            let mut log = running.log.lock().unwrap_or_else(|p| p.into_inner());
            for reply in log.completed.drain(..) {
                self.usage.add(reply);
            }
        }
        let command = matches!(queue.front(), Some(super::super::Effect::SubmitCommand(_)));
        if self.finish_interruption(running, saved, command && interrupted, transcript) && !command
        {
            self.submit_batch(queue, interrupted, now, transcript);
        }
    }

    /// Consecutive queued prompts form one request, also when the previous Turn
    /// ended on its own. A block prompt separates a retained failed prompt with LF.
    pub fn submit_waiting(
        &mut self,
        queue: &mut super::super::shell::Queue,
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) {
        use super::super::Effect;

        // The first prompt of a Session stands alone, including while a switch to
        // a previous Session awaits consent. Keep single typed prompts' mentions.
        let batch = match self.chat.history().last() {
            None => false,
            Some(Message::User(_)) => true,
            Some(_) => matches!(queue.get(1), Some(Effect::Submit(_))),
        };
        if batch {
            self.submit_batch(queue, false, now, transcript);
        } else if let Some(Effect::Submit(prompt)) = queue.front() {
            self.submit(prompt.clone(), now, transcript);
            self.accept_waiting(queue, 1, false, transcript);
        }
    }

    fn submit_batch(
        &mut self,
        queue: &mut super::super::shell::Queue,
        interrupted: bool,
        now: Instant,
        transcript: &mut Vec<Entry>,
    ) {
        let prompts = super::super::shell::waiting_prompts(queue);
        self.submit_message(
            Submission {
                draft: Draft::join(&prompts),
                request: replacement(
                    &prompts.iter().map(Draft::request).collect::<Vec<_>>(),
                    interrupted,
                ),
                recorded: replacement(
                    &prompts.iter().map(Draft::text).collect::<Vec<_>>(),
                    interrupted,
                ),
            },
            None,
            now,
            transcript,
        );
        self.accept_waiting(queue, prompts.len(), interrupted, transcript);
    }

    /// Wait for the prompt write only for a queued handoff. A fresh
    /// submission still draws immediately, even on a slow disk.
    pub fn accept_waiting(
        &mut self,
        queue: &mut super::super::shell::Queue,
        count: usize,
        interrupted: bool,
        transcript: &mut Vec<Entry>,
    ) {
        if let Some(Panel::Transfer { waiting, .. }) = &mut self.panel {
            *waiting = Some((count, interrupted));
            return;
        }
        let Some(running) = self.running.as_mut() else {
            self.queue_paused = true;
            return;
        };
        if let Err(why) = self.turns.recorded() {
            self.unrecorded(&why, transcript);
            match why {
                PromptFailure::Blocked(_) => {
                    queue.drain(..count);
                    return;
                }
                PromptFailure::Journal(why) => {
                    transcript.pop();
                    transcript.push(Entry::Notice(format!(
                        "The Session could not be recorded: {why}"
                    )));
                }
            }
            self.queue_paused = true;
            return;
        }
        running.delivered = true;
        let prompts = queue.drain(..count);
        if !interrupted && count == 1 {
            return;
        }
        transcript.pop();
        if interrupted {
            transcript.push(Entry::Row(format!("∷ {INTERRUPTION}")));
        }
        transcript.extend(prompts.map(|effect| {
            let super::super::Effect::Submit(line) = effect else {
                unreachable!("only leading prompts")
            };
            Entry::prompt(line.echo(), Vec::new())
        }));
    }

    /// Esc while a Turn runs and nothing of its reply has arrived, before its first event or
    /// during a wait before a retry: the Turn is withdrawn. Its thread stops, sending nothing
    /// more; its prompt leaves the transcript and the Session, and is returned to go back to the
    /// composer; no interruption row is drawn (fixtures/terminal/esc-before-first-event-120x40.json,
    /// esc-during-retry-wait-120x40.json, esc-during-401-retry-120x40.json and
    /// esc-during-first-and-second-401-wait-120x40.json; ADR 0009). `None` once reply content has
    /// arrived, for a Turn a background command's end started, or with no Turn running.
    pub fn withdraw(&mut self, transcript: &mut Vec<Entry>) -> Option<(Draft, Option<Invocation>)> {
        if let Some(op) = self.operation.take() {
            self.stop_departure();
            op.interrupt.set();
            self.track_interrupted(op.worker);
            match op.automatic {
                Some(Waiting::Prompt(pending)) => {
                    return Some((pending.submission.draft, pending.invocation));
                }
                // The user typed no prompt to take back: the job's run ends as one whose Turn
                // is interrupted does.
                Some(Waiting::Job { .. }) => {
                    transcript.push(Entry::Row(format!("∷ {INTERRUPTION}")));
                    return None;
                }
                None => {}
            }
            let message = self.operation_failure(&op.line, "Operation cancelled.");
            transcript.push(Entry::Submitted {
                line: op.line,
                result: vec![message],
            });
            return None;
        }
        let (running, saved) = self.stop_turn(Stop::Withdraw, transcript)?;
        // Plan instructions and exits, and a resumed Session's environment update, travel with the
        // prompt, before any reply. A Turn no one typed a prompt for, a notification's or a Cron
        // job's, gives nothing back: it ends as an interrupted one.
        if running.keep_prompt
            || running.prompt.is_none()
            || running.delivered
            || saved.iter().any(|m| {
                !tools::plan::is_reminder(m) && !tools::plan::is_exit(m) && !resuming::is_update(m)
            })
            || running.progress.written
            || !running.block.is_empty()
            || !running.reply.is_empty()
        {
            self.finish_interruption(running, saved, true, transcript);
            return None;
        }
        self.chat.take_back(saved);
        self.job_reports.untold(running.passed);
        // The prompt goes back to the composer, so it no longer waits for a title.
        self.titles.withdraw();
        // stop_turn acknowledged the prompt and fenced further worker writes.
        // Leave its row on disk, but reuse its parent and checkpoint index.
        let index = self.prompts - 1;
        if self.journal.as_ref().is_none_or(|journal| {
            journal
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .withdraw(index)
        }) {
            self.prompts = index;
            self.points.pop();
        } else {
            self.drop_failed_point();
        }
        if let Some(at) = transcript
            .iter()
            .rposition(|entry| matches!(entry, Entry::Submitted { .. } | Entry::SlashPrompt { .. }))
        {
            transcript.remove(at);
        }
        let invocation = running.invocation;
        running.prompt.map(|prompt| (prompt, invocation))
    }

    /// While the first write is pending, keep the Turn busy and ignore its
    /// event channel. A cancelled worker can disconnect before the next poll.
    pub(in super::super) fn poll_stop(
        &mut self,
        now: Instant,
        transcript: &mut Vec<Entry>,
        queue: &mut super::super::shell::Queue,
        composer: &mut super::super::Composer,
    ) -> Option<bool> {
        match self.running.as_ref()?.stopping? {
            Stop::Withdraw => {
                if let Some((draft, invocation)) = self.withdraw(transcript) {
                    composer.restore(draft, invocation.map(|invocation| invocation.command));
                }
            }
            Stop::Replace { interrupted } => self.send_now(queue, interrupted, now, transcript),
        }
        Some(!self.stopping())
    }

    /// The next stop of the running Turn keeps its prompt, with the interruption row, as
    /// Esc or Ctrl+C with a draft waiting stops it.
    pub(in super::super) fn keep_prompt_on_stop(&mut self) {
        if let Some(running) = &mut self.running {
            running.keep_prompt = true;
        }
    }

    pub(in super::super) fn stopping(&self) -> bool {
        self.running.as_ref().is_some_and(|r| r.stopping.is_some())
    }

    /// The composer's placeholder after a Turn that failed: what to do before sending again.
    pub fn placeholder(&self) -> Option<&'static str> {
        self.placeholder
    }
}

/// What `said`, the words of a Turn's replies, holds after those of the replies in `saved`, which
/// are recorded already.
pub(super) fn unrecorded<'a>(said: &'a str, saved: &[Message]) -> &'a str {
    let mut rest = said;
    for message in saved {
        if let Message::AssistantBlocks(blocks) = message {
            for block in blocks {
                if let Content::Text(text) = block {
                    if !is_blank(text) {
                        rest = rest.strip_prefix(text.as_str()).unwrap_or_default();
                    }
                }
            }
        }
    }
    rest
}

/// Submits a `prompt`'s request through the Session's handle, `turns`, whose owner thread runs
/// it in the engine's Turn driver. The shell polls its events. The Turn first
/// records the prompt after its attachments in the Session's journal. If recording fails or
/// the user withdraws the Turn, it sends nothing. With the Session's Actions, the Turn
/// runs its tool loop: it asks the shell about each call that needs approval and waits for the
/// answer, and reports each call as it runs and ends, with the Turn's tool hooks around each call
/// when it has any. The Turn's messages go to the journal as they come (ADR 0010, part 4).
#[allow(clippy::too_many_arguments)]
pub(super) fn start(
    turns: &mut Turns,
    // The context after the prompt, when the journal already holds them.
    recorded_before: Option<Vec<Message>>,
    outgoing: Outgoing,
    fallback: Option<&ModelRef>,
    prompt: Option<Draft>,
    // The prompt as the journal records it, the mode, and whether the user typed it.
    (recorded, mode, typed): (Message, Mode, bool),
    // The Session's rules, and what the command that starts the Turn may do unasked: until the
    // next Turn of any kind starts, so that a sub-agent the Turn leaves running keeps it until
    // then, and nothing the user sends after a Turn that failed or was stopped has it
    // (fixtures/terminal/statusline-setup-120x40.json).
    (judgement, granted): (&tools::SharedJudgement, Vec<Rule>),
    attached: Vec<Attachment>,
    hooks: Option<driver::TurnHooks>,
    now: Instant,
) -> Running {
    let log = Arc::new(Mutex::new(TurnLog::anchored(outgoing.context_anchor)));
    let fallback = fallback
        .filter(|model| {
            !outgoing.is_combo()
                && outgoing.recipient() == model.provider
                && outgoing.request.model != model.id
        })
        .map(|model| model.id.clone());
    let report = Some(outgoing.title_route());
    tools::judged(judgement).policy.grant_command(granted);
    let submitted = turns.submit_prompt(driver::Submission {
        options: driver::Options {
            fallback,
            ..driver::Options::default()
        },
        outgoing,
        prompt: prompt.as_ref().map(Draft::request),
        typed,
        prompt_hooks_ran: false,
        interrupt: None,
        recorded,
        recorded_before,
        mode,
        attached,
        hooks,
        log: log.clone(),
    });
    Running {
        asked_title: false,
        unasked_title: None,
        passed: None,
        stopping: None,
        delivered: false,
        before_command: None,
        log,
        events: submitted.events,
        interrupt: submitted.interrupt,
        prompt,
        invocation: None,
        wait: None,
        cancel: submitted.cancel,
        calls: running::Calls::default(),
        handoff: None,
        started: now,
        #[cfg(test)]
        fixed_now: None,
        look: super::spinner::Look::default(),
        redrawn: now,
        progress: Progress::default(),
        block: String::new(),
        reply: String::new(),
        earlier: 0,
        waiting: None,
        thought: None,
        took: Duration::ZERO,
        keep_prompt: false,
        scheduled: false,
        untold: false,
        wake: None,
        report,
    }
}

/// What the Turn driver reaches of the shell's adapters: the automatic compaction settings of
/// the Workspace, the cap on Stop hook blocks, and the debug log, which writes each Turn's start
/// and end once /debug turned it on, and no line for each request.
pub(in super::super) const TURNS: driver::Environment = driver::Environment {
    auto_compact: crate::adapters::output::settings::auto_compact,
    stop_block_cap: super::super::super::stop_block_cap,
    turn_start: debug::turn_start,
    turn_end: debug::turn_end,
    request: |_| {},
};

#[cfg(test)]
impl Conversation {
    pub(in super::super) fn hold_steps(&self) -> Receiver<(tools::ToolStep, Sender<()>)> {
        let (send, steps) = mpsc::channel();
        self.actions.as_ref().unwrap().0.lock().unwrap().steps = Some(send);
        steps
    }

    pub(in super::super) fn turn_control(&self) -> (Cancel, Interrupt) {
        let running = self.running.as_ref().unwrap();
        (running.cancel.clone(), running.interrupt.clone())
    }

    /// Let the worker reach a gated reply with Answered still waiting for poll.
    /// Normally the prompt handoff sits behind Answered on the same channel.
    pub(in super::super) fn handoff_before_answered(&mut self) {
        let running = self.running.as_mut().unwrap();
        let next = || {
            running
                .events
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
        };
        let answered = next();
        assert!(matches!(answered, driver::Event::Answered { .. }));
        let driver::Event::TakePrompts(reply) = next() else {
            panic!("expected prompt handoff");
        };
        let (send, events) = mpsc::channel();
        send.send(answered).unwrap();
        running.events = events;
        reply.send(Ok(Vec::new())).unwrap();
    }

    /// Takes the running Turn's events from the test in the worker's place.
    pub(in super::super) fn feed(&mut self) -> Sender<driver::Event> {
        let (send, events) = mpsc::channel();
        self.running.as_mut().unwrap().events = events;
        send
    }

    /// [`Self::feed`], and the event the worker ended its own Turn with, which the test sends once
    /// its events are through.
    pub(in super::super) fn feed_to_end(&mut self) -> (Sender<driver::Event>, driver::Event) {
        let running = self.running.as_ref().unwrap();
        let end = loop {
            match (running.events.recv_timeout(Duration::from_secs(10))).unwrap() {
                driver::Event::TakePrompts(reply) => reply.send(Ok(Vec::new())).unwrap(),
                end @ driver::Event::End { .. } => break end,
                _ => {}
            }
        };
        (self.feed(), end)
    }

    pub(in super::super) fn history(&self) -> &[Message] {
        self.chat.history()
    }

    pub(in super::super) fn freeze_turn_clock(&mut self) {
        let running = self.running.as_mut().unwrap();
        running.fixed_now = Some(running.started);
    }

    pub(in super::super) fn pause_file(&mut self, release: Sender<()>, pause: tools::FilePause) {
        self.turns.release_on_contention(release.clone());
        let cancel = &mut self.running.as_mut().unwrap().cancel;
        cancel.release_on_contention = Some(release);
        *cancel.file_pause.lock().unwrap() = Some(pause);
    }

    pub(in super::super) fn worker_append(&self) -> impl FnOnce(&Message) -> Result<(), String> {
        let log = self.running.as_ref().unwrap().log.clone();
        let journal = self.journal.clone();
        move |message| log.lock().unwrap().append(journal.as_ref(), message, None)
    }

    /// Stops the running call as Esc does, and waits until its rejection was put off.
    pub(in super::super) fn stop_call_before_replacement(&self) {
        let running = self.running.as_ref().unwrap();
        assert!(!running.cancel.escape(false, true));
        let until = Instant::now() + std::time::Duration::from_secs(10);
        while running.log.lock().unwrap().deferred_call.is_none() {
            assert!(Instant::now() < until, "the call did not end");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    pub(in super::super) fn attach_reads(&self, attachments: Box<dyn tools::Attachments + Send>) {
        self.actions
            .as_ref()
            .unwrap()
            .0
            .lock()
            .unwrap()
            .attach_with(attachments);
    }
}
