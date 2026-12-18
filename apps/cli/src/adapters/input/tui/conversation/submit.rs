use super::*;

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
        // Only a typed prompt's mentions attach files.
        let mentioned = match (&submission.recorded, &self.attach) {
            (Message::User(text), Some(attach)) => attach(text),
            _ => Mentioned::default(),
        };
        let settings = crate::adapters::output::settings::auto_compact(
            self.places.as_ref().and_then(Places::root),
        );
        if let Some(outgoing) =
            self.chat
                .automatic_compaction(&settings, &submission.request, &mentioned.attached)
        {
            let path = self.journal.as_ref().and_then(transcript_path);
            self.start_operation(line, "Compacting conversation…".into(), move |stop| {
                let reply = outgoing
                    .run(&mut |_| {}, &stop)
                    .map_err(|error| failure::reason(&error).into_owned())?;
                crate::domain::context::summary_message(
                    &reply.text,
                    path.as_deref(),
                    &outgoing.request.messages,
                )
                .map(OperationResult::Compacted)
                .ok_or_else(|| "No usable summary returned. The conversation is unchanged.".into())
            });
            self.operation.as_mut().unwrap().automatic = Some(Box::new(AutomaticSubmission {
                submission,
                invocation,
                mentioned,
                now,
            }));
            return;
        }
        self.submit_prepared(submission, invocation, mentioned, now, transcript);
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
        let actions = self
            .actions
            .as_ref()
            .map(|(actions, _)| (actions.clone(), self.turn_hooks()));
        let debug_command = invocation
            .as_ref()
            .is_some_and(|i| i.command.file.is_none());
        let submitted = self
            .chat
            .submit_message(submission.request.clone(), &mentioned);
        let result = match (submitted, &self.launch_error) {
            (Ok(outgoing), _) => {
                if let Some(journal) = &self.journal {
                    let mut journal = journal
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    journal.protect(self.credential_mask());
                    journal.bind_recipient(self.recipient(true).as_deref());
                }
                let journal = self.journal.clone();
                self.points.push(Point {
                    line: line.clone(),
                    sent: now,
                    history: Some(self.chat.history().len()),
                    transcript: transcript.len(),
                    index: self.prompts,
                });
                self.prompts += 1;
                let attached = mentioned.attached.clone();
                self.snapshot_shells();
                let mut running = start(
                    outgoing,
                    Some(submission.draft),
                    (submission.recorded, self.mode()),
                    attached,
                    actions,
                    journal,
                    now,
                );
                running.invocation = invocation;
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
        transcript.push(Entry::Submitted { line, result });
        if debug_command {
            if let Some(log) = &self.debug_log {
                transcript.push(Entry::Notice(log.notice()));
            }
        }
    }

    /// The running Turn's prompt could not be recorded, so it was not sent: the Session drops
    /// it, and the row under it says why; a background command's notification leaves only its
    /// row ([`Conversation::notify`]).
    pub(super) fn unrecorded(&mut self, failure: &PromptFailure, transcript: &mut [Entry]) {
        let draft = self.running.take().and_then(|running| running.prompt);
        self.chat.fail();
        // The journal did not take the prompt, so it has no number there.
        self.prompts = self.prompts.saturating_sub(1);
        self.points.retain(|point| point.index < self.prompts);
        if draft.is_none() {
            return;
        }
        let prompt = transcript
            .iter_mut()
            .rev()
            .find(|entry| matches!(entry, Entry::Submitted { .. }));
        if let Some(entry) = prompt {
            match failure {
                PromptFailure::Blocked(reason) => {
                    self.blocked_draft = draft;
                    *entry = Entry::Notice(reason.clone());
                }
                PromptFailure::Journal(why) => {
                    if let Entry::Submitted { result, .. } = entry {
                        result.push(format!("The Session could not be recorded: {why}"));
                    }
                }
            }
        }
    }

    /// With no Turn running and no panel open, the end of a background command the Actions
    /// started draws its summary as a row of its own and sends its notification as the next
    /// prompt, on its own (fixtures/authorization/bash-failures-120x40.json and
    /// bash-process-control-120x40.json, the wait for the command's end): '● Background command
    /// "{description}" completed (exit code 0)', then the reply and the completion row. The
    /// journal records the notification as the prompt, which a reopened transcript shows as that
    /// row. Without a Model, or with a journal that cannot record it, only the row is drawn.
    /// Reports whether it drew a row.
    pub(super) fn notify(&mut self, now: Instant, transcript: &mut Vec<Entry>) -> bool {
        if self.panel.is_some() && !matches!(self.panel, Some(Panel::Background(_))) {
            return false;
        }
        let Some((actions, _)) = &self.actions else {
            return false;
        };
        let batch = match actions.try_lock() {
            Ok(mut actions) => actions.notification_batch(),
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner().notification_batch(),
            Err(TryLockError::WouldBlock) => return false,
        };
        let Some(first) = batch.first() else {
            return false;
        };
        let actions = Some((actions.clone(), self.turn_hooks()));
        self.panel = None;
        self.shells_changed(transcript);
        let at = transcript.len();
        for ended in &batch {
            let mut summary = format!("● {}", web_permission_text(&ended.summary, false));
            if ended.ended.launched.is_some() && self.agents.enabled() {
                summary.push_str(&format!(
                    " · {}",
                    duration(ended.ended.shell.started.elapsed())
                ));
                self.agents.finished.push(ended.ended.clone());
            }
            transcript.push(Entry::Row(summary));
        }
        self.placeholder = None;
        let recorded = if batch.len() == 1 {
            Message::User(first.prompt.clone())
        } else {
            Message::UserBlocks(
                batch
                    .iter()
                    .map(|n| Content::Text(n.prompt.clone()))
                    .collect(),
            )
        };
        let outgoing = match &recorded {
            Message::User(prompt) => self.chat.submit(prompt),
            _ => self
                .chat
                .submit_message(recorded.clone(), &Mentioned::default()),
        };
        let Ok(outgoing) = outgoing else {
            return true;
        };
        let journal = self.journal.clone();
        self.points.push(Point {
            line: first.prompt.clone(),
            sent: now,
            history: Some(self.chat.history().len()),
            transcript: at,
            index: self.prompts,
        });
        self.prompts += 1;
        self.running = Some(start(
            outgoing,
            None,
            (recorded, self.mode()),
            Vec::new(),
            actions,
            journal,
            now,
        ));
        true
    }

    pub(super) fn drop_failed_point(&mut self) {
        if let Some(point) = self.points.pop_if(|point| point.index + 1 == self.prompts) {
            self.omitted.push(point.index);
        }
    }

    /// How many background commands the Actions are running: while a Turn's thread
    /// holds the Actions it is not known, and the shell looks again.
    pub(super) fn background_count(&self) -> Option<usize> {
        let Some((actions, _)) = &self.actions else {
            return Some(0);
        };
        match actions.try_lock() {
            Ok(actions) => Some(actions.shell_count()),
            Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner().shell_count()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    /// Whether a background command's notification is still to come: a command the Actions
    /// run, or one that ended with its notification queued ([`tools::Actions::running`]). While a
    /// Turn's thread holds the Actions it is not known, and the shell looks again.
    pub(super) fn notification_pending(&self) -> Option<bool> {
        let Some((actions, _)) = &self.actions else {
            return Some(false);
        };
        match actions.try_lock() {
            Ok(actions) => Some(actions.running()),
            Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner().running()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    /// background/shell-turn-footer-120x40.json leaves a draft during a Turn
    /// unmeasured. Keep the mode alone there.
    pub fn shell_footer(&self, empty: bool, width: usize) -> String {
        let mut row = view::MANUAL_MODE.to_owned();
        if self.busy() && !empty {
            return row;
        }
        if let Some(footer) = self.agents.footer(&row, empty, self.busy(), width) {
            return footer;
        }
        let count = self.background_count().unwrap_or(self.footer_shells.len());
        if count > 0 {
            let noun = if count == 1 { "shell" } else { "shells" };
            row.push_str(&format!(" · {count} {noun}"));
        }
        if self.busy() {
            row.push_str(" · esc to interrupt");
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

    /// Stop worker appends before signalling cancellation. The initial
    /// prompt has a separate acknowledgement and precedes any new records.
    fn stop_turn(
        &mut self,
        stop: Stop,
        transcript: &mut [Entry],
    ) -> Option<(Running, Vec<Message>)> {
        let running = self.running.as_mut()?;
        running.cancel.close_results();
        let saved = running.close_log();
        if running.stopping.is_none() {
            running.interrupt.set();
            running.cancel.cancel();
        }
        let result = match running.first.as_ref().map(Receiver::try_recv) {
            Some(Err(TryRecvError::Empty)) => {
                running.stopping.get_or_insert(stop);
                return None;
            }
            Some(Err(TryRecvError::Disconnected)) => {
                Err(PromptFailure::Journal("Turn ended before recording".into()))
            }
            Some(Ok(result)) => result,
            None => Ok(()),
        };
        if let Err(why) = result {
            self.unrecorded(&why, transcript);
            self.queue_paused = true;
            return None;
        }
        let mut running = self.running.take().unwrap();
        self.track_interrupted(running.worker.take().unwrap());
        Some((running, saved))
    }

    pub(super) fn record_interruption(
        &mut self,
        saved: &mut Vec<Message>,
        message: Message,
        queued_refusal: bool,
        transcript: &mut Vec<Entry>,
    ) -> bool {
        let recorded = if queued_refusal {
            self.try_record(Recorder::queued_refusal)
        } else {
            self.try_record(|journal| journal.message(&message))
        };
        if let Err(why) = recorded {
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
        // Without a waiting prompt each result has its own record, followed
        // by any amendment and a separate marker.
        if !waiting {
            for blocks in tail.split_inclusive(|b| matches!(b, Content::ToolResult(_))) {
                let result = Message::UserBlocks(blocks.to_vec());
                if !self.record_interruption(saved, result, false, transcript) {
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
        if !self.record_interruption(saved, Message::UserBlocks(tail), queued_refusal, transcript) {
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
        while let Ok(event) = running.events.try_recv() {
            if let Event::Stopped(left) = event {
                background::stopped(
                    &mut self.panel,
                    &mut self.footer_shells,
                    &mut self.shell_focus,
                    left,
                    transcript,
                );
                continue;
            }
            running.tool_event(
                event,
                Instant::now(),
                CallContext {
                    model: self.chat.model_id(),
                    places: self.places.as_ref(),
                    mode: self.mode(),
                    mcp: &self.mcp,
                },
                transcript,
                &mut self.usage,
            );
        }
        running.collapse_call(transcript);
        running.end_block(transcript);
        // A streamed prefix can follow earlier, already recorded replies.
        let mut partial = running.reply.as_str();
        for message in &saved {
            if let Message::AssistantBlocks(blocks) = message {
                for block in blocks {
                    if let Content::Text(text) = block {
                        if !is_blank(text) {
                            partial = partial.strip_prefix(text).unwrap_or_default();
                        }
                    }
                }
            }
        }
        let partial = partial.to_owned();
        let mut additions = Vec::new();
        // Replacement can beat End after the worker recorded a rejection and
        // its cancelled siblings. They get no separate tool marker here.
        if let Some(Message::UserBlocks(blocks)) = saved.last() {
            for call in running.call.iter().chain(&running.pending) {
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
            && running.call.as_ref().is_some_and(|call| {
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
                    running.answered(
                        &call.id,
                        &Report::Rejected,
                        (REJECTED, false),
                        true,
                        transcript,
                        &mut self.usage,
                    );
                } else if i != 0 || call.name != "ToolSearch" {
                    let mut shown = Call::streaming(call.name.clone(), Instant::now(), &self.mcp);
                    shown.describe(call, self.places.as_ref(), self.mode());
                    transcript.push(Entry::Rows(shown.not_run()));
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
            if !self.record_interruption(&mut saved, message, false, transcript) {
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
        if !self.finish_interruption(running, saved, false, transcript) {
            return;
        }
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
        if let Err(why) = running.recorded() {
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
            Entry::Submitted {
                line: line.echo(),
                result: Vec::new(),
            }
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
            op.interrupt.set();
            self.track_interrupted(op.worker);
            if let Some(pending) = op.automatic {
                return Some((pending.submission.draft, pending.invocation));
            }
            let message = self.operation_failure(&op.line, "Operation cancelled.");
            transcript.push(Entry::Submitted {
                line: op.line,
                result: vec![message],
            });
            return None;
        }
        let (running, saved) = self.stop_turn(Stop::Withdraw, transcript)?;
        // Plan instructions and exits travel with the prompt, before any reply.
        if running.delivered
            || saved
                .iter()
                .any(|m| !tools::plan::is_reminder(m) && !tools::plan::is_exit(m))
            || running.received > 0
            || !running.block.is_empty()
            || !running.reply.is_empty()
        {
            self.finish_interruption(running, saved, true, transcript);
            return None;
        }
        self.chat.fail();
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
            .rposition(|entry| matches!(entry, Entry::Submitted { .. }))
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

    pub(in super::super) fn stopping(&self) -> bool {
        self.running.as_ref().is_some_and(|r| r.stopping.is_some())
    }

    /// The composer's placeholder after a Turn that failed: what to do before sending again.
    pub fn placeholder(&self) -> Option<&'static str> {
        self.placeholder
    }
}

/// Sends a submitted `prompt`'s request on its own thread, whose events the shell polls. The
/// thread first records the prompt in `journal`, after the files its mentions `attached`, and
/// sends nothing when it cannot, or when the Turn was withdrawn meanwhile. With the shell's `actions`, the thread runs the Turn's tool loop:
/// it asks the shell about each call that needs approval and waits for the answer, and reports
/// each call as it runs and ends, with the Turn's tool hooks around each call when it has any.
/// The Turn's messages go to `journal` as they come (ADR 0010, part 4).
fn start(
    mut outgoing: Outgoing,
    prompt: Option<Draft>,
    (recorded, mode): (Message, Mode),
    attached: Vec<Attachment>,
    actions: Option<(SharedActions, Option<tool_hooks::Turn>)>,
    journal: Option<SharedRecorder>,
    now: Instant,
) -> Running {
    let (send, events) = mpsc::channel();
    let interrupt = Interrupt::default();
    let ended = interrupt.clone();
    let cancel = Cancel::with_interrupt(interrupt.clone());
    let stop = cancel.clone();
    // A background notification has tool hooks, but no submission or Stop hooks.
    let submitted = actions
        .as_ref()
        .and_then(|(_, hooks)| hooks.as_ref())
        .and_then(|_| prompt.as_ref().map(Draft::request));
    let recording = journal.is_some() || submitted.is_some();
    let (ready, first) = mpsc::channel();
    let log = Arc::new(Mutex::new(TurnLog::anchored(outgoing.context_anchor)));
    let worker_log = log.clone();
    let worker = thread::spawn(move || {
        let mut notice = |text| {
            let _ = send.send(Event::Notice(text));
        };
        let mut prepare = || -> Result<_, PromptFailure> {
            let mut notes = Vec::new();
            if let (Some((_, Some(hooks))), Some(prompt)) = (&actions, &submitted) {
                notes = hooks
                    .submit(prompt, mode, &ended, &mut notice)
                    .map_err(PromptFailure::Blocked)?;
            }
            if let Some(journal) = &journal {
                let mut journal = journal.lock().unwrap_or_else(|p| p.into_inner());
                journal
                    .prompt_message(&attached, &recorded, &outgoing.model(), Some(mode))
                    .map_err(PromptFailure::Journal)?;
                for note in &notes {
                    journal.message(note).map_err(PromptFailure::Journal)?;
                }
            }
            Ok(notes)
        };
        let mut notes = match prepare() {
            Ok(notes) => notes,
            Err(why) => {
                drop(journal);
                let _ = ready.send(Err(why.clone()));
                let _ = send.send(Event::Unrecorded(why));
                return;
            }
        };
        if !notes.is_empty() {
            let request = &mut outgoing.request;
            request.messages.extend(notes.iter().cloned());
            if let Some(environment) = &mut Arc::make_mut(&mut request.context).environment {
                hooks::in_environment(&mut request.messages, environment);
            }
            let mut log = worker_log.lock().unwrap_or_else(|p| p.into_inner());
            log.records
                .extend(notes.iter().cloned().map(Record::Message));
        }
        let _ = ready.send(Ok(()));
        if ended.is_set() {
            return;
        }
        let parts = send.clone();
        let mut delta = |delta| {
            let _ = parts.send(Event::Delta(delta));
        };
        let summary_path = journal.as_ref().and_then(transcript_path);
        let mut record = |message: &Message, detail: Option<tools::RecordDetail<'_>>| {
            let mut log = worker_log.lock().unwrap_or_else(|p| p.into_inner());
            // Keep the marker adjacent to its results in both histories.
            if !log.closed && matches!(detail, Some(tools::RecordDetail::Directories)) {
                if stop.stopped() {
                    return Ok(());
                }
                log.directories.clear();
            }
            // Let poll group the stopped batch's tail with its marker if a prompt waits.
            if !log.closed && stop.is_cancelled() {
                if let Message::UserBlocks(blocks) = message {
                    if let (
                        Some(tools::RecordDetail::Report(Report::Rejected)),
                        Some(Content::ToolResult(result)),
                    ) = (&detail, blocks.first())
                    {
                        log.deferred_call = Some(result.tool_use_id.clone());
                    }
                    if log.deferred_call.is_some() {
                        return Ok(());
                    }
                }
            }
            log.append(journal.as_ref(), message, detail)
        };
        // Local journal and queue failures can also return TurnError::Failed.
        // Classify only errors from the conversation request itself.
        let mut request_failed = false;
        let mut sent_error = |error: &TurnError| {
            request_failed = !matches!(error, TurnError::Invalid(_) | TurnError::Interrupted);
        };
        let mut launch = None;
        // The Turn's start and end go to the debug log once /debug turned it on.
        let turn = debug::turn_start();
        let outcome = match actions {
            None => outgoing
                .run(&mut delta, &ended)
                .inspect_err(&mut sent_error)
                .and_then(|reply| {
                    if !reply.content.is_empty() {
                        record(
                            &Message::AssistantBlocks(reply.content.clone()),
                            Some(tools::RecordDetail::Message(MessageDetail::Reply(
                                reply.usage.context(),
                            ))),
                        )
                        .map_err(|why| {
                            TurnError::Failed(format!("the Session could not be recorded: {why}"))
                        })?;
                    }
                    Ok(None)
                }),
            Some((actions, hooks)) => {
                let mut actions = actions
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                #[cfg(test)]
                let stop = {
                    let mut control = stop.clone();
                    control.steps.clone_from(&actions.steps);
                    control
                };
                let mut messages = outgoing.messages().to_vec();
                let (asks, steps) = (send.clone(), send.clone());
                let compact_settings =
                    crate::adapters::output::settings::auto_compact(actions.places().root());
                let mut sent_main = false;
                let turn = tool_hooks::run_turn(
                    &mut actions,
                    &mut messages,
                    &mut |request| match request {
                        TurnRequest::Conversation(wire, _, _, _, _, save_compaction) => {
                            let mut compacted_wire = None;
                            if sent_main {
                                let reported = worker_log
                                    .lock()
                                    .unwrap_or_else(|p| p.into_inner())
                                    .context_anchor;
                                if let Some((Some(summary), _)) = outgoing.round_compaction(
                                    &compact_settings,
                                    wire,
                                    reported,
                                    summary_path.as_deref(),
                                    &ended,
                                ) {
                                    save_compaction(summary.clone())?;
                                    outgoing.reset_after_compaction();
                                    let mut next = wire.to_vec();
                                    journal::compact(&mut next, summary);
                                    compacted_wire = Some(next);
                                }
                            }
                            sent_main = true;
                            outgoing
                                .continue_with(
                                    compacted_wire.as_deref().unwrap_or(wire),
                                    &mut delta,
                                    &mut |_| {},
                                    &ended,
                                )
                                .inspect_err(&mut sent_error)
                                .inspect(|reply| {
                                    let mut log =
                                        worker_log.lock().unwrap_or_else(|p| p.into_inner());
                                    if !log.closed
                                        && reply.stop_reason.as_deref() == Some("tool_use")
                                    {
                                        log.completed.push(ReplyUsage::from(reply));
                                    }
                                })
                        }
                        TurnRequest::Isolated(request, agent, apart) => outgoing
                            .isolated(request, agent, &mut |_| {}, &ended)
                            .inspect(|reply| {
                                if agent.is_some() && !apart {
                                    let calls = reply
                                        .content
                                        .iter()
                                        .filter_map(Call::agent_progress)
                                        .collect();
                                    let _ = send.send(Event::AgentReply(reply.text.clone(), calls));
                                }
                            }),
                        TurnRequest::WebFetch(prompt) => outgoing
                            .helper(prompt)
                            .ok_or_else(|| {
                                TurnError::Invalid("No active Model for the web tool.".into())
                            })?
                            .send(&ended),
                    },
                    &mut |call, question| {
                        let (reply, answer) = mpsc::channel();
                        let event = match question {
                            tools::Inquiry::Permission(q) => {
                                Event::Ask(call.clone(), q.clone(), reply)
                            }
                            tools::Inquiry::Collect(item) => {
                                Event::Collect(Dialog::new(item, reply))
                            }
                            tools::Inquiry::Plan(approval) => Event::Plan(approval.clone(), reply),
                        };
                        match asks.send(event) {
                            Ok(()) => {
                                #[cfg(test)]
                                stop.pause_step(tools::ToolStep::Question);
                                answer.recv().unwrap_or(Answer::No)
                            }
                            Err(_) => Answer::No,
                        }
                    },
                    &mut |step, meta| {
                        let _ = steps.send(match step {
                            Step::Running(id) => Event::Running(id.to_owned()),
                            Step::Answered(call, result, report) => {
                                Event::Answered {
                                    id: result.tool_use_id.clone(),
                                    hook: matches!(meta, Meta::Blocked),
                                    report: report.clone(),
                                    // MCP results are visible until the next reply.
                                    content: match report {
                                        _ if call.name == "Agent"
                                            && result.outcome == Outcome::Ran(Some(true)) =>
                                        {
                                            result.content.clone()
                                        }
                                        Report::Mcp { .. }
                                        | Report::Refused
                                        | Report::Denied
                                        | Report::RedirectionDenied(_) => result.content.clone(),
                                        _ => String::new(),
                                    },
                                    failed: result.outcome == Outcome::Ran(Some(true)),
                                }
                            }
                            Step::Loaded(id, files) => Event::Loaded(id.to_owned(), files.to_vec()),
                            Step::Stopped(stopped) => Event::Stopped(stopped.running.clone()),
                            // The shell takes up no end within a Turn and tells no start.
                            Step::Began(_) | Step::Ended(_) => return,
                            Step::TakePrompts(prompts) => {
                                let (reply, waiting) = mpsc::channel();
                                if steps.send(Event::TakePrompts(reply)).is_ok() {
                                    #[cfg(test)]
                                    stop.pause_step(tools::ToolStep::Handoff);
                                    *prompts = waiting
                                        .recv()
                                        .unwrap_or_else(|_| Err("Turn replaced".into()));
                                } else {
                                    *prompts = Err("Turn replaced".into());
                                }
                                return;
                            }
                        });
                    },
                    &stop,
                    &mut record,
                    hooks.as_ref(),
                    submitted.is_some(),
                    &mut notice,
                )
                .map(|mut turn| {
                    if !notes.is_empty() {
                        notes.append(&mut turn.messages);
                        turn.messages = notes;
                    }
                    Some(turn)
                });
                if turn
                    .as_ref()
                    .is_ok_and(|t| t.as_ref().is_some_and(|t| !t.stopped))
                    && actions.agents.has_launches()
                {
                    launch = Some(Arc::new(outgoing));
                }
                #[cfg(test)]
                stop.pause_step(tools::ToolStep::End);
                turn
            }
        };
        debug::turn_end(turn);
        stop.finished();
        drop(journal);
        let _ = send.send(Event::End {
            launch,
            result: outcome,
            request_failed,
        });
    });
    Running {
        worker: Some(worker),
        stopping: None,
        first: recording.then_some(first),
        delivered: false,
        before_command: None,
        log,
        events,
        interrupt,
        prompt,
        invocation: None,
        wait: None,
        cancel,
        call: None,
        handoff: None,
        pending: Vec::new(),
        started: now,
        #[cfg(test)]
        fixed_now: None,
        received: 0,
        block: String::new(),
        reply: String::new(),
        waiting: None,
        thinking: None,
        thought: None,
        said: None,
    }
}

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
        assert!(matches!(answered, Event::Answered { .. }));
        let Event::TakePrompts(reply) = next() else {
            panic!("expected prompt handoff");
        };
        let (send, events) = mpsc::channel();
        send.send(answered).unwrap();
        running.events = events;
        reply.send(Ok(Vec::new())).unwrap();
    }

    pub(in super::super) fn history(&self) -> &[Message] {
        self.chat.history()
    }

    pub(in super::super) fn freeze_turn_clock(&mut self) {
        let running = self.running.as_mut().unwrap();
        running.fixed_now = Some(running.started);
    }

    pub(in super::super) fn pause_file(&mut self, release: Sender<()>, pause: tools::FilePause) {
        let cancel = &mut self.running.as_mut().unwrap().cancel;
        cancel.release_on_contention = Some(release);
        *cancel.file_pause.lock().unwrap() = Some(pause);
    }

    pub(in super::super) fn worker_append(&self) -> impl FnOnce(&Message) -> Result<(), String> {
        let log = self.running.as_ref().unwrap().log.clone();
        let journal = self.journal.clone();
        move |message| log.lock().unwrap().append(journal.as_ref(), message, None)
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
