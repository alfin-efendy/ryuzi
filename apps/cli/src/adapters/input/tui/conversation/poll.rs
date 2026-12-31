use super::*;
use crate::application::assembly::servers_started;

/// Opens the question `asked` of the running Turn, or has it wait while another panel is open or
/// while questions are `held` back.
fn place(asked: Panel, panel: &mut Option<Panel>, running: &mut Running, held: bool) {
    if panel.is_some() || held {
        running.waiting = Some(asked);
    } else {
        *panel = Some(asked);
    }
}

impl Conversation {
    /// Takes the events the running Turn's thread sent: a text block's end adds the reply, unless
    /// it holds only whitespace, and the Turn's end adds the completion row. A reply with no
    /// visible output draws nothing while its follow-up runs (ADR 0039,
    /// fixtures/terminal/no-content-block-120x40.json). A permission prompt that waited for a
    /// panel opens once no panel is open. With no Turn running, a background command that ended
    /// starts one ([`Conversation::notify`]).
    #[expect(
        clippy::cognitive_complexity,
        reason = "The shell's one idle step: all that can change without a key, then the running Turn's events and its end, in an order that matters."
    )]
    pub fn poll(
        &mut self,
        now: Instant,
        transcript: &mut Entries,
        queue: &mut super::super::shell::Queue,
        input_pending: bool,
    ) -> bool {
        // A remote server may finish starting while a Turn owns Actions. Take up
        // the startup only when the owner has released them; never block the shell.
        if let Some((startup, _)) = &mut self.mcp_startup {
            let (actions, _) = self.actions.as_ref().expect("shell actions");
            if let Ok(mut shared) = actions.try_lock() {
                if let Some((client, notices)) = startup.poll() {
                    let (_, records) = self.mcp_startup.take().unwrap();
                    self.started_servers = client.started_servers();
                    let notices = servers_started(&mut shared, client, notices, &records);
                    self.mcp = McpTool::inventory(&shared.servers(), &shared.places());
                    transcript.extend(notices.into_iter().map(|notice| {
                        Entry::Notice(web_permission_text(&notice, false).into_owned())
                    }));
                }
            }
        }
        if let Some(Panel::Mcp(panel)) = &mut self.panel {
            if let Some(message) = panel.poll(&mut self.started_servers) {
                self.panel = None;
                self.context_notice("/mcp".into(), message, transcript);
            }
        }
        // A key already read belongs to the browser wait. Let Esc drop even
        // a queued success before the next idle poll can commit it.
        if !input_pending || !matches!(self.panel, Some(Panel::Connect(_))) {
            self.poll_sign_in(transcript);
        }
        self.poll_operation(transcript);
        self.show_waiting_prompt(now);
        self.refresh_background(now);
        let brought = self.receive_peers(now, transcript);
        let mut took = self.poll_user_shell(now, transcript) || brought;
        took |= self.poll_catalogs();
        took |= self.follow_account_moves(transcript);
        if self.chat.provider_billing("opencode-go")
            == crate::application::chat::Billing::OpenCodeGo
            && !self.warned_billing.contains(&accounts::GO_WARNING)
            && self.effort.show_go_warning()
        {
            self.warned_billing.push(accounts::GO_WARNING);
            transcript.push(Entry::Notice(accounts::GO_WARNING.into()));
            took = true;
        }
        if let Some(Panel::Powerup(panel)) = &mut self.panel {
            panel.advance(now);
        }
        took |= self.poll_agents(now, transcript);
        took |= self.workflows.refresh(now, transcript);
        let elsewhere = self.chat.elsewhere();
        elsewhere.keep_runs(|call| self.workflows.goes_on(call));
        // A background agent runs from the call that launched it, beside the Turn.
        took |= self.take_handed_agents();
        if let Some(Panel::Connect(panel)) = &mut self.panel {
            took |= panel.poll();
        }
        if let Some(Panel::Accounts(panel)) = &mut self.panel {
            took |= panel.poll();
        }
        if let Some(Panel::Status {
            first_frame: Some(_),
            plans,
            picker,
            ..
        }) = &mut self.panel
        {
            if self
                .redemption
                .as_ref()
                .is_some_and(|worker| worker.is_finished())
            {
                self.redemption = None;
                took = true;
            }
            for plan in plans {
                let redeeming = plan.redeeming;
                took |= plan.poll();
                if redeeming && !plan.redeeming {
                    *picker = None;
                }
            }
        }
        took |= self.follow_workflows();
        took |= self.follow_job();
        // A Combo's title request waits for a target to answer the Turn.
        self.titles.send_awaited();
        if let Some(title) = self.titles.take_title() {
            // A name or a job's label given first wins: the title is neither shown nor recorded.
            if !self.named() && self.session_title.is_none() {
                self.session_title = Some(title.clone());
                self.unrecorded_title = Some(title);
                took = true;
            }
        }
        if self.running.is_none() {
            self.record_title();
        }
        let held = self.typing.holds(now);
        let Some(running) = &mut self.running else {
            // Another Session's messages wait for the person's own queued input.
            let sent = queue.is_empty() && self.send_resumes(now, transcript)
                || self.notify(now, transcript)
                || queue.is_empty() && self.submit_peers(now, transcript);
            return sent || took;
        };
        #[cfg(test)]
        let now = running.fixed_now.unwrap_or(now);
        running.progress.tick(now);
        let mut launched = None;
        let (ended, request_failed) = loop {
            let next = match running.handoff.take() {
                Some(reply) => Ok(Event::TakePrompts(reply)),
                None => loop {
                    let received = running.events.try_recv();
                    if let Ok(event) = &received {
                        let (changed, ended) = running.progress.take(event, now);
                        took |= changed;
                        if ended {
                            // The end of the thinking draws the Turn's rows again.
                            running.redrawn = now;
                        }
                    }
                    // The prompt's hooks let it through and the journal has it.
                    if matches!(received, Ok(driver::Event::Requesting)) {
                        running.untold = false;
                        running.earlier = running.reply.len();
                        self.job_reports.turn_sent(self.job.as_deref(), running);
                        if let Some((route, prompt)) = running.unasked_title.take() {
                            running.asked_title = self.titles.ask_on(route, &prompt);
                        }
                    }
                    match received.map(Event::shown) {
                        Ok(None) => continue,
                        Ok(Some(event)) => break Ok(event),
                        Err(error) => break Err(error),
                    }
                },
            };
            let event = match next {
                Ok(event) => {
                    took = true;
                    event
                }
                Err(TryRecvError::Empty) => return took,
                Err(TryRecvError::Disconnected) => {
                    break (
                        Err(TurnError::Failed("the request ended unexpectedly".into())),
                        false,
                    )
                }
            };
            match event {
                Event::Compacted(summary, reply) => {
                    let banner = self.classic.then(|| {
                        let path = self.journal.as_ref().and_then(transcript_path);
                        super::compacted_entry(path, self.places.as_ref(), None)
                    });
                    self.reprint |= banner.is_some();
                    self.prompts += 1;
                    let points = &mut self.points;
                    let place = running.compacted(banner, summary, reply, transcript, points);
                    self.inserted.extend(place);
                }
                Event::Delta(Delta::BlockStart { thinking: true }) => {
                    running.thought = Some(String::new());
                }
                Event::Delta(Delta::Thinking(text)) => {
                    if let Some(thought) = &mut running.thought {
                        thought.push_str(&text);
                    }
                }
                Event::Delta(Delta::Thought(took)) => running.took = took,
                Event::Delta(Delta::Text(text)) => running.block.push_str(&text),
                Event::Delta(Delta::BlockEnd) => {
                    // A block's end draws the Turn's rows again, but for thinking that says
                    // nothing.
                    match running.thought.take() {
                        Some(text) => {
                            if !is_blank(&text) {
                                running.redrawn = now;
                            }
                            let took = std::mem::take(&mut running.took);
                            running.calls.think(text, took, now, transcript);
                        }
                        None => {
                            running.redrawn = now;
                            running.end_block(transcript, self.chat.model_id(), &self.preferences);
                        }
                    }
                }
                Event::GoingOn(why, notice) => running.going_on(
                    (why, notice),
                    now,
                    transcript,
                    self.chat.model_id(),
                    &self.preferences,
                ),
                Event::Delta(Delta::Retry(retrying)) => {
                    running.wait = Some(Wait::new(&retrying, now));
                }
                Event::Delta(Delta::AccountRefused(line)) => transcript.push(Entry::Notice(line)),
                Event::Delta(Delta::Resent) => running.wait = None,
                Event::Collect(_) | Event::Plan(..) | Event::Ask(..)
                    if running.cancel.stopped() =>
                {
                    // Dropping the reply sender closes the question.
                    continue;
                }
                Event::Collect(dialog) => {
                    // What the dialog leaves comes after the calls before it
                    // (reopened-call-kinds-120x100.json, loaded).
                    running.calls.collapse_call(transcript);
                    place(
                        Panel::Collect(Box::new(dialog)),
                        &mut self.panel,
                        running,
                        held,
                    );
                }
                Event::Plan(approval, reply) => {
                    if approval.mode_revision != tools::judged(&self.judgement).mode_revision {
                        let _ = reply.send(Answer::Recheck);
                        continue;
                    }
                    running.calls.collapse_call(transcript);
                    let mut dialog = PlanDialog::new(approval, self.places.as_ref(), reply);
                    dialog.bypass = tools::judged(&self.judgement).policy.bypass_available;
                    place(Panel::Plan(dialog), &mut self.panel, running, held);
                }
                Event::Ask(call, question, reply) => {
                    if question.mode_revision != tools::judged(&self.judgement).mode_revision {
                        let _ = reply.send(Answer::Recheck);
                        continue;
                    }
                    let child = tools::judged(&self.judgement).active_agent.is_some();
                    if !child && running.calls.select(&call.id, transcript).is_none() {
                        running.calls.show(
                            Call::streaming(call.name.clone(), now, &self.mcp),
                            transcript,
                        );
                    }
                    let file =
                        from_root(call.file_path().unwrap_or_default(), self.places.as_ref());
                    let hunks = preview_hunks(&call, question.change.as_ref());
                    // The call's rows after the answer reuse the diff rather than work it out
                    // again.
                    let mut search = None;
                    if let Some(shown) = running.calls.call.as_mut().filter(|_| !child) {
                        shown.describe(&call, self.places.as_ref());
                        shown.flat = self.flat;
                        shown.phase = Phase::Asking;
                        shown.change.clone_from(&question.change);
                        shown.hunks.clone_from(&hunks);
                        if matches!(question.ask, Ask::Read(_)) {
                            search = shown
                                .pattern
                                .as_deref()
                                .map(|pattern| search_summary(&call, pattern));
                        } else {
                            shown.pattern = None;
                        }
                    }
                    let workflow = workflow_review::Review::of(&question, self.places.as_ref());
                    let prompt = Box::new(Prompt {
                        mcp: self.mcp.get(&call.name).cloned(),
                        call,
                        search,
                        question,
                        file,
                        hunks,
                        focus: 0,
                        past: 0,
                        drawn: false,
                        description_expanded: false,
                        amend: [None, None],
                        workflow,
                        reply,
                    });
                    // A panel the user opened during the Turn, such as /login's, keeps what was
                    // typed into it and the keys meant for it; the prompt waits for it to close.
                    place(Panel::Permission(prompt), &mut self.panel, running, held);
                }
                // A Session being left sends no further request here.
                Event::TakePrompts(reply)
                    if input_pending
                        || self.departure.is_some()
                        || matches!(self.panel, Some(Panel::Backgrounding(_))) =>
                {
                    running.handoff = Some(reply);
                    return true;
                }
                Event::TakePrompts(reply) => {
                    if running.cancel.stopped() {
                        let _ = reply.send(Ok(Vec::new()));
                        continue;
                    }
                    let mut prompts = super::super::shell::waiting_prompts(queue);
                    if let Some(limit) = &mut running.before_command {
                        prompts.truncate(std::mem::take(limit));
                    }
                    let mut notes = Vec::new();
                    if let Some(hooks) = &self.hooks {
                        // The worker waits for this batch. Check only the human prompts,
                        // before wrapping them with the tool results or journaling them.
                        let mut blocked = Vec::new();
                        prompts.retain(|draft| {
                            let path = self.journal.as_ref().and_then(transcript_path);
                            let turn = hooks.turn(path, None);
                            let mode = tools::judged(&self.judgement).shell_mode();
                            match turn.submit(
                                &draft.request(),
                                mode,
                                &running.interrupt,
                                &mut |s| {
                                    transcript.push(Entry::Notice(s));
                                },
                            ) {
                                Ok(context) => {
                                    notes.push(context);
                                    true
                                }
                                Err(reason) => {
                                    transcript.push(Entry::Notice(reason));
                                    queue.remove(notes.len());
                                    blocked.push(draft.clone());
                                    false
                                }
                            }
                        });
                        if !blocked.is_empty() {
                            self.blocked_draft = Some(Draft::join(&blocked));
                        }
                    }
                    // Messages from other Sessions join the same request, after the
                    // person's own words.
                    let messages = self.peers.as_ref().map(peers::Desk::messages);
                    let messages = messages.unwrap_or_default();
                    if prompts.is_empty() && messages.is_empty() {
                        let _ = reply.send(Ok(Vec::new()));
                        continue;
                    }
                    if !prompts.is_empty() {
                        self.chat.elsewhere().prompted();
                    }
                    let blocks = tools::waiting_blocks(
                        &prompts.iter().map(Draft::request).collect::<Vec<_>>(),
                    );
                    let mut recorded =
                        tools::waiting_blocks(&prompts.iter().map(Draft::text).collect::<Vec<_>>());
                    let received = peers::waiting_message_blocks(&messages);
                    recorded.extend(received.iter().map(|prompt| prompt.block.clone()));
                    let written = running
                        .log
                        .lock()
                        .unwrap_or_else(|p| p.into_inner())
                        .append(self.journal.as_ref(), &Message::UserBlocks(recorded), None);
                    if let Err(why) = written {
                        self.queue_paused = true;
                        let _ =
                            reply.send(Err(format!("the Session could not be recorded: {why}")));
                        continue;
                    }
                    // The worker waits in recv until this handoff. No key can
                    // recall or replace this batch between append and send.
                    let mut notes = notes.into_iter();
                    let batch = blocks.into_iter().map(|block| tools::WaitingPrompt {
                        block,
                        notes: notes.next().unwrap_or_default(),
                    });
                    let batch = batch.chain(received);
                    if reply.send(Ok(batch.collect())).is_ok() {
                        queue.drain(..prompts.len());
                        if let Some(desk) = &mut self.peers {
                            desk.handed_over(messages.len());
                        }
                        running.calls.collapse_call(transcript);
                        transcript.extend(
                            prompts
                                .into_iter()
                                .map(|line| Entry::prompt(line.echo(), Vec::new())),
                        );
                        transcript
                            .extend(messages.iter().map(|content| peers::message_entry(content)));
                    }
                }
                Event::Unrecorded(why) => {
                    self.unrecorded(&why, transcript);
                    return true;
                }
                // Under the rows of the calls before it (observer-120x40.json, report-turn).
                Event::Reported(report) => {
                    running.calls.collapse_call(transcript);
                    transcript.push(observers::report_entry(&report.from, &report.shown));
                }
                Event::Stopped(left) => background::stopped(
                    &mut self.panel,
                    &mut self.footer_shells,
                    &mut self.footer_mcp,
                    &mut self.shell_focus,
                    left,
                ),
                Event::End {
                    launch,
                    result,
                    request_failed,
                } => {
                    launched = launch;
                    break (result, request_failed);
                }
                event => {
                    // The completion row that waited for a teammate this call stopped comes
                    // under the call's rows (team-in-process-120x40.json, t-stop).
                    let stop = matches!(&event, Event::Answered { content, .. }
                        if tools::team::stopped_teammate(content).is_some());
                    let moved = matches!(&event, Event::Answered { report, .. }
                        if matches!(report, Report::Worktree { .. }));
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
                    running
                        .calls
                        .tool_event(event, now, context, transcript, &mut self.usage);
                    // The calls after a worktree call name their files from the folder it moved
                    // to (worktree-shell-120x40.json, dirty-keep: 'Write(dirty.txt)').
                    if moved {
                        self.places = Some(tools::judged(&self.judgement).places.clone());
                    }
                    if stop {
                        self.agents.refresh_mates(now);
                        transcript.extend(self.agents.mates.completion(&self.preferences));
                    }
                }
            }
        };
        // A Turn stopped at a call the user refused or interrupted shows the call's rows only.
        let stopped = matches!(&ended, Ok(Some(turn)) if turn.stopped);
        if let Some(departure) = self
            .departure
            .as_mut()
            .filter(|_| stopped || ended.is_err())
        {
            departure.stopped = true;
        }
        if let Ok(Some(turn)) = &ended {
            self.usage.add(ReplyUsage::from(&turn.reply));
            self.usage.cached = self
                .chat
                .active()
                .filter(|model| {
                    model.provider == "anthropic" && turn.reply.usage.output_tokens > 0 && !stopped
                })
                .map(|model| (model.clone(), turn.reply.timeline.finished));
        }
        let context_anchor = running
            .log
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .context_anchor;
        if ended.is_ok() && !stopped {
            running.end_block(transcript, self.chat.model_id(), &self.preferences);
        }
        let mut omitted = false;
        if ended.is_err() {
            let mut saved = running.close_log();
            if !saved.is_empty() {
                running.calls.collapse_call(transcript);
                journal::discard_unanswered(&mut saved);
            }
            if request_failed {
                self.chat.retain_failed_turn(saved);
            } else if !saved.is_empty() {
                self.chat.finish_with(saved);
            } else {
                self.chat.fail();
                omitted = true;
                // The removed prompt's own text waits for no title. A Turn that asked for none,
                // such as a command's, leaves an earlier prompt's text waiting.
                if running.asked_title {
                    self.titles.withdraw_own();
                }
            }
        }
        let (deferred_call, deferred_directories) = if stopped {
            let mut log = running.log.lock().unwrap_or_else(|p| p.into_inner());
            (log.deferred_call.take(), !log.directories.is_empty())
        } else {
            (None, false)
        };
        let waiting = queue
            .iter()
            .any(|effect| matches!(effect, super::super::Effect::Submit(_)));
        // A wake-up's Turn that ended on its own, or with a failed request, may keep its loop
        // alive.
        let woken = (running.wake.take())
            .filter(|_| request_failed || matches!(ended, Ok(Some(_))) && !stopped);
        if stopped {
            let refused = running.calls.call.as_ref().map(|call| &call.id);
            let entering = match waiting && deferred_call.as_ref() == refused {
                true => Entering::Interrupted,
                false => Entering::Declined,
            };
            running.calls.stayed_out_of_plan(entering, transcript);
            // Later cancellations have no Answered event.
            running.calls.cancel_pending(transcript);
        }
        if stopped && running.cancel.stopped() && deferred_call.is_none() {
            running.calls.collapse_call(transcript);
            transcript.push(Entry::Row(format!("∷ {INTERRUPTION}")));
        }
        let reply = std::mem::take(&mut running.reply);
        let elapsed = now.saturating_duration_since(running.started);
        let report = running.report.take();
        self.running = None;
        let done = ended.as_ref().ok().and_then(Option::as_ref);
        let unfinished = done.is_some_and(|turn| turn.unfinished.is_some());
        if done.is_some() && !stopped {
            self.name_conversation();
        }
        if let Some(turn) = done.filter(|_| !stopped && !unfinished) {
            self.report_turn(report, turn);
        }
        if let Some(prompt) = woken {
            self.keep_loop(&prompt, request_failed || unfinished);
        }
        // The first reply may have ended the Turn: the open request keeps the shell polling.
        self.titles.send_awaited();
        self.record_title();
        if matches!(ended, Ok(Some(_))) && !stopped {
            if let Some(places) = &self.places {
                match spinner::pick(places.root()) {
                    Ok(tip) => self.picked_tip = tip,
                    Err(error) => transcript.push(Entry::Notice(format!(
                        "Could not save tip history: {error}"
                    ))),
                }
            }
        }
        // The agents the Turn handed over at its last calls, any it left queued, then their rows.
        self.take_handed_agents();
        match launched {
            Some(outgoing) => self.launch_agents(outgoing, transcript),
            None => self.draw_launches(transcript),
        }
        if omitted {
            self.drop_failed_point();
        }
        self.workflows.take_up();
        // A finished Turn's completion row, which the journal keeps for a reopened transcript.
        let worked = |conversation: &mut Conversation, transcript: &[Entry]| {
            let clock = conversation.preferences.clock(false);
            let elapsed_ms = u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX);
            conversation.record(|journal| journal.ended(elapsed_ms, &clock));
            let (agents, runs) = (
                conversation.agents.active.len() + conversation.agents.observers.at_turn_end(),
                conversation.workflows.pending(),
            );
            match workflows::waiting_row(agents, runs) {
                Some(row) if peers::still_waits(transcript, &row) => return None,
                Some(row) if runs == 0 => return Some(Entry::Row(row)),
                Some(row) => {
                    return Some(Entry::Waiting {
                        row,
                        worked: worked_row(elapsed, &clock),
                        settled: false,
                    })
                }
                None => {}
            }
            // With teammates on the roster the row comes once they are gone
            // (team-in-process-120x40.json, t-life and t-kill).
            if !conversation.agents.mates.team.is_empty() {
                let since = now.checked_sub(elapsed).unwrap_or(now);
                conversation.agents.mates.worked_since.get_or_insert(since);
                return None;
            }
            Some(Entry::Row(worked_row(elapsed, &clock)))
        };
        match ended {
            // The interruption follows the rejection in the history, and the next prompt joins
            // them (fixtures/terminal/esc-during-tool-call-120x40.json). No completion is
            // recorded for an interrupted Turn (fixtures/sessions/esc-interrupt-resume-120x40.json).
            Ok(Some(turn)) if turn.stopped => {
                let mut messages = turn.messages;
                if let Some(at) = messages
                    .iter()
                    .rposition(|m| matches!(m, Message::UserBlocks(_)))
                {
                    let mut updates = messages.split_off(at + 1);
                    let mut tail = Vec::new();
                    if let (Some(id), Message::UserBlocks(blocks)) =
                        (deferred_call, &mut messages[at])
                    {
                        if let Some(i) = blocks.iter().position(
                            |b| matches!(b, Content::ToolResult(r) if r.tool_use_id == id),
                        ) {
                            tail = blocks.split_off(i);
                            if blocks.is_empty() {
                                messages.pop();
                            }
                        }
                    }
                    if turn.plan_rejected {
                        let marker =
                            Message::UserBlocks(vec![Content::Text(INTERRUPTED.to_owned())]);
                        self.record(|journal| journal.append(Record::PlanInterruption(marker)));
                        journal::push_message(
                            &mut messages,
                            Message::UserBlocks(vec![Content::Text(format!("{INTERRUPTED}\n"))]),
                        );
                    } else if !self.record_tool_interruption(
                        &mut messages,
                        tail,
                        waiting,
                        transcript,
                    ) {
                        self.queue_paused = waiting;
                    }
                    let directories = deferred_directories.then(|| updates.pop()).flatten();
                    messages.extend(updates);
                    if let Some(update) = directories {
                        let record = Recorder::message;
                        self.record_interruption(&mut messages, update, record, transcript);
                    }
                }
                self.chat.finish_with(messages);
            }
            // What the Turn did stays, and its row says why it failed.
            Ok(Some(tools::Turn {
                unfinished: Some(why),
                messages,
                reply: last,
                ..
            })) => {
                self.chat.finish_with(messages);
                let text = failure::unfinished(why, &last.model);
                self.record(|journal| {
                    journal.append(Record::TurnError {
                        text: text.clone(),
                        status: None,
                        kind: None,
                    })
                });
                show_error(transcript, None, text);
            }
            // Text-only turns can also carry a plan reminder or an exit.
            Ok(Some(turn))
                if turn
                    .messages
                    .iter()
                    .any(|m| matches!(m, Message::UserBlocks(_) | Message::System(_))) =>
            {
                self.chat.finish_with(turn.messages);
                let row = worked(self, transcript);
                transcript.extend(row);
            }
            Ok(_) => {
                self.chat.finish(&reply);
                let row = worked(self, transcript);
                transcript.extend(row);
            }
            Err(error) => {
                self.check_go_access();
                let (status, kind) = match &error {
                    TurnError::Answered(a) | TurnError::Overloaded(a) => {
                        (Some(a.status), a.kind.clone())
                    }
                    _ => (None, None),
                };
                let reason = failure::reason_in(&error, true);
                let text = match error {
                    TurnError::Answered(_)
                    | TurnError::Overloaded(_)
                    | TurnError::Unreachable(_)
                    | TurnError::StreamStopped { partial: None, .. }
                    | TurnError::Cut => reason.into_owned(),
                    _ => format!("  ⎿ \u{a0}{reason}"),
                };
                if request_failed {
                    self.record(|journal| {
                        journal.append(Record::TurnError {
                            text: text.clone(),
                            status,
                            kind,
                        })
                    });
                }
                show_error(transcript, status, text);
                self.placeholder = match &error {
                    TurnError::Answered(answer) if answer.status == 401 => Some(FIX_KEY),
                    TurnError::Answered(answer) if !resend_may_cure(answer) => None,
                    TurnError::Answered(_)
                    | TurnError::Overloaded(_)
                    | TurnError::Unreachable(_)
                    | TurnError::StreamStopped { partial: None, .. }
                    | TurnError::Cut => Some(RESEND),
                    _ => None,
                };
            }
        }
        self.footer.scan(self.chat.history());
        self.chat.remember_context(context_anchor);
        took
    }
}
