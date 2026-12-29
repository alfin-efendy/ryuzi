use super::super::background_exit::Asked;
use super::*;

impl Conversation {
    /// Whether the conversation takes a key before the composer: every key while a panel is open
    /// or the detailed transcript is shown, and Ctrl+O, which toggles that transcript.
    pub fn key(
        &mut self,
        key: Key,
        read: Instant,
        size: (usize, usize),
        transcript: &mut Vec<Entry>,
        queue: &mut super::super::shell::Queue,
        composer: &mut super::super::Composer,
    ) -> bool {
        // The worker can still be publishing a permission request. Stop it
        // the same way as an escape just before its notification arrived.
        if key == Key::Esc && matches!(&self.panel, Some(Panel::Permission(p)) if !p.drawn) {
            self.defer_prompt();
        }
        // An interrupt while the Turn's question waits for the draft is the question's own No
        // (fixtures/authorization/question-while-typing-120x40.json, escape-*).
        if key == Key::Esc && self.panel.is_none() && !self.detailed && self.typing.holds(read) {
            self.panel = self.running.as_mut().and_then(|r| r.waiting.take());
            if let Some(Panel::Permission(prompt)) = &mut self.panel {
                prompt.drawn = true;
            }
        }
        if key == Key::CtrlB && self.panel.is_some() {
            return true;
        }
        match &mut self.panel {
            Some(Panel::Background(_)) => self.background_key(key, transcript),
            Some(Panel::BackgroundExit(dialog)) => {
                if dialog.key(key) {
                    let (asked, typed) = (dialog.asked, dialog.typed.take());
                    self.panel = None;
                    if let Some(line) = typed {
                        // The classic renderer has drawn the line above the question.
                        let drawn = &mut Vec::new();
                        let transcript = match asked {
                            Asked::Classic => drawn,
                            _ => transcript,
                        };
                        self.keep_command(&line, "exit", "", hand_over::NO_CONTENT, transcript);
                    }
                }
            }
            Some(Panel::WorktreeExit(dialog)) => {
                if dialog.key(key) {
                    let typed = dialog.typed.take();
                    let result = Vec::new();
                    transcript.extend(typed.map(|line| Entry::Submitted { line, result }));
                    self.panel = None;
                }
            }
            Some(Panel::Offer(offer)) => {
                if let Some(answer) = offer.key(key) {
                    self.panel = None;
                    self.offer_answer = Some(answer);
                }
            }
            Some(Panel::PeerReview(review)) => {
                let id = review.id;
                if let Some(deliver) = review.key(key) {
                    self.reviewed(id, deliver, transcript);
                }
            }
            Some(Panel::Status {
                panel,
                first_frame,
                notify_on_close,
                plans,
                picker,
            }) => {
                let was_usage = panel.tab == Tab::Usage;
                if was_usage && first_frame.is_none() && !matches!(key, Key::Esc | Key::CtrlC) {
                    return true;
                }
                if picker.is_some() && plans.iter().any(|plan| plan.redeeming) {
                    // Esc cannot cancel a request already sent. Keep receiving its result
                    // in the main usage view while the panel remains open.
                    if key == Key::Esc {
                        *picker = None;
                    }
                } else if let Some(step) = picker {
                    if key == Key::Esc && !step.confirm {
                        *picker = None;
                    } else if let Some((account, credit)) = step.key(key) {
                        let plan = &mut plans[account];
                        plan.result = None;
                        // The worker outlives a dismissed panel. Guard a reopened panel too.
                        self.redemption =
                            plan.send(Some(plan.account.choices[credit].choice.clone()));
                    } else if key == Key::Enter {
                        // Publish the irreversible-action prompt before accepting confirmation.
                        *first_frame = None;
                    }
                } else if was_usage
                    && key == Key::Char('r')
                    && !plans.iter().any(|p| p.redeeming)
                    && self.redemption.is_none()
                {
                    *picker = CreditPicker::open(plans);
                    if picker.is_none() {
                        for plan in plans.iter_mut().filter(|plan| plan.pending.is_none()) {
                            plan.send(None);
                        }
                    }
                } else if key == Key::CtrlC || panel.key(key) {
                    if *notify_on_close {
                        self.usage.dismissed_until = Some(Instant::now() + Duration::from_secs(3));
                    }
                    self.panel = None;
                } else if !was_usage && panel.tab == Tab::Usage && plans.is_empty() {
                    *plans = Self::plan_usage(&self.chat);
                }
            }
            Some(Panel::Rewind(picker)) if picker.pending && key == Key::Esc => {
                if let Some(op) = self.operation.take() {
                    op.interrupt.set();
                }
                self.panel = None;
            }
            Some(Panel::Rewind(picker)) => match picker.key(key) {
                Decision::Summarize {
                    at,
                    context,
                    before,
                } => self.summarize(at, context, before),
                Decision::Stay => {}
                Decision::Close => {
                    if picker.summary_error {
                        self.summary_notice = Some("Error compacting conversation");
                    }
                    self.panel = None;
                }
                Decision::Previous(id) => {
                    self.panel = None;
                    self.resume = Some(id);
                }
                Decision::Restore {
                    at,
                    files,
                    conversation,
                } => {
                    let point = &self.points[at];
                    // The `/compact` command whose earlier Turns left the classic screen, or that
                    // a reopened Session starts at, is gone back to just after: its summary stays
                    // (compact-classic-120x40.json, compact-resume-120x40.json).
                    let compacted = self.compacted_at == Some(point.index) || transcript.iter().any(|e| {
                        matches!(e, Entry::Compacted { command, .. } if *command == Some(point.index))
                    });
                    let index = point.index + usize::from(compacted);
                    let mut failure = None;
                    let mut restored = None;
                    let mut branch = None;
                    // What the next prompt tells still of the runs that did not finish.
                    let mut notice = None;
                    // Nothing may follow the command: the history then stands as it is.
                    let mut stands = false;
                    if let Some(journal) = &self.journal {
                        let mut journal = journal.lock().unwrap_or_else(|p| p.into_inner());
                        if files {
                            match journal.restore_files(point.index) {
                                Ok(changes) => restored = Some(changes),
                                Err(count) => failure = Some(count),
                            }
                        }
                        if conversation {
                            stands = compacted
                                && at + 1 == self.points.len()
                                && journal.checkpoints().len() <= index;
                            branch = journal.rewind(index);
                            notice = journal.unfinished_notice().cloned();
                        }
                    }
                    // If the journal cannot supply an earlier turn, the successful
                    // file restore still needs the same notes as Restore code.
                    let missing_history = branch.is_none()
                        && !stands
                        && (point.history.is_none()
                            || self.journal.as_ref().is_some_and(|j| {
                                j.lock().unwrap_or_else(|p| p.into_inner()).kept()
                            }));
                    if let Some(changes) = restored.filter(|_| !conversation || missing_history) {
                        for change in changes {
                            self.chat.changed_on_disk(&change);
                        }
                        if conversation {
                            picker.conversation_failure();
                            return true;
                        }
                    }
                    if conversation {
                        // Preserve the live messages before masking (ADR 0054). Earlier
                        // launches and compacted turns need the journal's original chain.
                        if missing_history {
                            return true;
                        }
                        let prefix = branch.as_ref().is_some_and(|b| b.summarized_prefix);
                        if let Some(count) = point.history {
                            self.chat.restore_history(
                                crate::domain::rewind::cut(self.chat.history(), count),
                                prefix,
                            );
                            if let Some(branch) = &branch {
                                self.chat.remember_context(branch.context_anchor);
                            }
                            if let Some(notice) = &notice {
                                self.chat.append_local(notice.clone());
                            }
                        } else if let Some(branch) = &branch {
                            self.chat.restore_journal(branch);
                        }
                        if let Some((actions, _)) = &self.actions {
                            let actions = actions.lock().unwrap_or_else(|p| p.into_inner());
                            // Surviving records include discoveries before a summary.
                            if let Some(branch) = &branch {
                                actions.restore_tools(&branch.records);
                                if let Some((_, records)) = &mut self.mcp_startup {
                                    records.clone_from(&branch.records);
                                }
                            } else {
                                actions.restore_messages(self.chat.history().iter());
                            }
                        }
                        self.titles.withdraw();
                        self.restored_prompt = Some(point.line.clone());
                        let point_history = point.history;
                        let point_transcript = point.transcript;
                        self.prompts = index;
                        self.omitted.retain(|&index| index < self.prompts);
                        // Where a compaction replaced the Turns, only a prompt whose entries a
                        // rewind summary removed needs a rebuild from the journal.
                        let replaced = super::super::rewind::starts_at_compaction(transcript);
                        let above = transcript.iter().take(point_transcript).next_back();
                        let summary =
                            |e: &Entry| matches!(e, Entry::Summary(_) | Entry::Summarized(_));
                        let covered = !compacted && above.is_some_and(summary);
                        self.reprint |= replaced;
                        if let Some(branch) = branch.as_ref().filter(|_| {
                            !compacted
                                && (!replaced || covered)
                                && point_history.is_none()
                                && transcript.iter().any(summary)
                        }) {
                            let journal = self
                                .journal
                                .as_ref()
                                .unwrap()
                                .lock()
                                .unwrap_or_else(|p| p.into_inner());
                            // A reopened Session does not offer all of the journal's prompts.
                            let oldest = self.points.first().map_or(0, |p| p.index);
                            let mut points = Vec::new();
                            let (places, mcp) = (self.places.as_ref(), &self.mcp);
                            let (flat, classic) = (self.flat, self.classic);
                            let records =
                                Replayed::session(branch, &journal, places, mcp, flat, classic);
                            (*transcript, _) = self::transcript(records, &mut points);
                            points.retain(|p| p.index >= oldest);
                            resolve_points(&mut points, branch, &journal);
                            self.points = points;
                        } else {
                            transcript.truncate(point_transcript);
                            self.points.truncate(at);
                            let kept_banners = branch.as_ref().map_or(0, |b| {
                                b.records
                                    .iter()
                                    .filter(|r| matches!(r, Record::RewindSummary(s) if !s.before))
                                    .count()
                            });
                            let current_banners = transcript
                                .iter()
                                .take_while(|e| super::super::rewind::is_compacted_banner(e))
                                .count();
                            let extra = current_banners.saturating_sub(kept_banners);
                            if extra > 0 {
                                transcript.drain(..extra);
                                for point in &mut self.points {
                                    point.transcript = point.transcript.saturating_sub(extra);
                                }
                            }
                        }
                        transcript.extend(notice.iter().flat_map(background::told_rows));
                        self.placeholder = None;
                    }
                    if let Some(count) = failure {
                        picker.failure(count);
                    } else {
                        self.panel = None;
                    }
                }
            },
            Some(Panel::Powerup(panel)) => match panel.key(key) {
                Ok(false) => (),
                result => {
                    self.panel = None;
                    let message = match result {
                        Ok(_) => "Power-ups closed".into(),
                        Err(error) => error.to_string(),
                    };
                    self.context_notice("/powerup".into(), message, transcript);
                }
            },
            Some(Panel::Help(panel)) => {
                if key == Key::CtrlC || panel.key(key) {
                    self.panel = None;
                }
            }
            Some(Panel::Hooks(panel)) => {
                if panel.key(key) {
                    self.panel = None;
                }
            }
            Some(Panel::Workflows(_)) => self.workflows_key(key, transcript),
            // The Session is on its way: no key takes it back.
            Some(Panel::Backgrounding(_)) => {}
            Some(Panel::Mcp(panel)) => match panel.handle(key, &mut self.started_servers) {
                Ok(true) => self.panel = None,
                Ok(false) => (),
                Err(message) => {
                    self.panel = None;
                    self.context_notice("/mcp".into(), message, transcript);
                }
            },
            Some(Panel::Skills(panel)) => {
                if panel.key(key) {
                    self.panel = None;
                }
            }
            Some(Panel::Plugins(panel)) => {
                if matches!(key, Key::Esc | Key::CtrlC) {
                    let line = std::mem::take(&mut panel.line);
                    self.panel = None;
                    self.command(&line, &[]);
                    transcript.push(Entry::Submitted {
                        line,
                        result: Vec::new(),
                    });
                } else {
                    panel.key(key);
                }
            }
            Some(Panel::Memory(browser)) => {
                if browser.key(key, &self.memory.files, size) {
                    self.panel = None;
                    self.context_notice("/memory".into(), "Closed memory".into(), transcript);
                }
            }
            Some(Panel::ModelPicker(picker)) => {
                if let Some(decision) = picker.key(key) {
                    self.pick_model(decision, transcript);
                }
            }
            Some(Panel::Effort(panel)) => match panel.key(key) {
                Some(effort_panel::Decision::Cancel) => {
                    self.panel = None;
                    composer.post_effort(None);
                    transcript.push(Entry::Submitted {
                        line: "/effort".into(),
                        result: vec!["Cancelled".into()],
                    });
                }
                Some(effort_panel::Decision::Apply(level, notice, save)) => {
                    self.panel = None;
                    self.apply_effort(&level, "/effort".into(), transcript, save);
                    composer.post_effort(notice);
                }
                None => {}
            },
            Some(Panel::ScrollSpeed(dialog)) => {
                use super::super::wheel::Decision;
                let line = "/scroll-speed".to_owned();
                match dialog.key(key) {
                    Some(Decision::Live(variable)) => self.wheel.set_variable(variable),
                    Some(Decision::Cancel(variable, row)) => {
                        self.panel = None;
                        self.wheel.set_variable(variable);
                        transcript.push(Entry::Submitted {
                            line,
                            result: vec![row],
                        });
                    }
                    Some(Decision::Save(saved)) => {
                        let written = crate::adapters::output::settings::set_user_variable(
                            super::super::wheel::VARIABLE,
                            saved.as_deref(),
                        );
                        let row = match written {
                            Ok(()) => dialog.saved(&saved, &user_settings_shown()),
                            Err(error) => {
                                let (variable, row) = dialog.failed(&error.to_string());
                                self.wheel.set_variable(variable);
                                row
                            }
                        };
                        self.panel = None;
                        transcript.push(Entry::Submitted {
                            line,
                            result: vec![row],
                        });
                    }
                    None => {}
                }
            }
            Some(Panel::Theme(picker)) => match picker.key(key) {
                Some(super::super::theme::Decision::Cancel) => self.panel = None,
                Some(super::super::theme::Decision::Choose(value)) => {
                    self.panel = None;
                    // The picker applies the theme for this Session even when saving fails.
                    // Report that failure separately, as the comparator's saveFailed event does.
                    if let Err(error) = crate::adapters::output::settings::set_user_theme(&value) {
                        debug::log(
                            debug::Level::Error,
                            &format!("Could not save the theme to user settings: {error}"),
                        );
                    }
                    self.theme.set(&value);
                    let notice = match self.theme.custom(&value) {
                        Some(custom) => format!("Using custom theme \"{}\"", custom.name),
                        None => format!("Theme set to {value}"),
                    };
                    self.context_notice("/theme".into(), notice, transcript);
                }
                // Ctrl+T writes the setting at once; Esc does not undo it (syntaxToggle).
                Some(super::super::theme::Decision::ToggleSyntax) => {
                    if let Some(disabled) = self.theme.toggle_syntax() {
                        let saved = crate::adapters::output::settings::set_user_syntax_highlighting_disabled(
                            disabled,
                        );
                        if let Err(error) = saved {
                            debug::log(
                                debug::Level::Error,
                                &format!(
                                    "Could not save syntax highlighting to user settings: {error}"
                                ),
                            );
                        }
                    }
                }
                Some(super::super::theme::Decision::Save(custom)) => {
                    if let Err(error) = crate::adapters::output::themes::write(&custom.file()) {
                        debug::log(
                            debug::Level::Error,
                            &format!("Could not save the custom theme {}: {error}", custom.slug),
                        );
                    }
                    self.theme.save_custom(&custom);
                }
                None => {}
            },
            Some(Panel::Collect(dialog)) => {
                let press = Press {
                    read,
                    late: self.read_late,
                    more: composer.typing(),
                };
                if dialog.press(key, press, size, transcript) {
                    composer.pasted_up_to(dialog.numbered());
                    self.panel = None;
                }
            }
            Some(Panel::Plan(dialog)) => {
                let before = tools::judged(&self.judgement).shell_mode();
                if dialog.key(key, size, &self.judgement, transcript) {
                    self.panel = None;
                    let mode = self.mode();
                    if mode != before {
                        self.record_mode(mode, ModeOrigin::Unmarked);
                    }
                }
            }
            // Up from the first choice wraps to the last; Down on the last stays there, and each
            // Down past it must be undone by an Up before Up moves again. Enter or a choice's
            // digit picks it at once; Esc is No
            // (fixtures/authorization/bash-prompt-deny-120x40.json,
            // prompt-digits-and-mode-cycle-120x40.json). Tab turns a focused Yes or No into an
            // input for the user's words, which takes typed keys, and a second Tab closes it
            // (bash-prompt-amend-120x40.json). In an input Up also puts the cursor before the
            // words and Down after them, whether the focus moves or not, and a character or a
            // Backspace acts at the cursor. Esc is a plain No inside an input too (the comparator
            // measured on the Bash prompt, 2026-12-14, ticket 34).
            Some(Panel::Permission(prompt)) => {
                if key == Key::BackTab && prompt.call.name == tools::plan::ENTER.name {
                    self.cycle_mode();
                    return true;
                }
                // IGt in chunk-7efwbsvy.js closes Yes, then No, before
                // considering the session choice, even if focus moved.
                if key == Key::BackTab && matches!(prompt.call.name.as_str(), "Write" | "Edit") {
                    if let Some(open) = prompt.amend.iter_mut().find(|field| field.is_some()) {
                        *open = None;
                        return true;
                    }
                }
                // On a Bash question Shift+Tab toggles the same field as Tab.
                let key = match key {
                    Key::BackTab if prompt.call.name == "Bash" => Key::Tab,
                    key => key,
                };
                let count = prompt.choices().len();
                if prompt.is_rule(prompt.focus) {
                    if let Offer::Rule(Rule {
                        content: Some(words),
                        ..
                    }) = &mut prompt.question.offer
                    {
                        match key {
                            Key::Char(c) => {
                                words.push(c);
                                return true;
                            }
                            Key::Backspace => {
                                words.pop();
                                return true;
                            }
                            _ => {}
                        }
                    }
                }
                let slot = prompt.slot(prompt.focus);
                if let Some(open) = slot.map(|slot| &mut prompt.amend[slot]) {
                    if key == Key::Tab && open.is_some() {
                        *open = None;
                        return true;
                    }
                    if let Some(input) = open {
                        match key {
                            Key::Char(c) => {
                                input.insert(c);
                                return true;
                            }
                            Key::Backspace => {
                                input.backspace();
                                return true;
                            }
                            Key::Up => input.at = 0,
                            Key::Down => input.at = input.words.chars().count(),
                            _ => {}
                        }
                    }
                }
                // The rule's words and an amendment took their characters above.
                match key.folded_digit() {
                    Key::CtrlO if prompt.call.name == "ToolSearch" => {
                        prompt.description_expanded = !prompt.description_expanded;
                    }
                    Key::Up if prompt.past > 0 => prompt.past -= 1,
                    Key::Up => prompt.focus_on((prompt.focus + count - 1) % count),
                    Key::Down if prompt.focus + 1 == count => prompt.past += 1,
                    Key::Down => prompt.focus_on(prompt.focus + 1),
                    Key::BackTab
                        if prompt.file_shortcut() && prompt.amend.iter().all(Option::is_none) =>
                    {
                        self.answer(1)
                    }
                    Key::Tab => {
                        if let Some(slot) = slot {
                            prompt.amend[slot] = Some(Amend::default());
                        }
                    }
                    Key::Enter => {
                        let focus = prompt.focus;
                        self.answer(focus);
                    }
                    // EnterPlanMode's choices have no numbers to type.
                    Key::Char(digit @ '1'..='9') if prompt.call.name != tools::plan::ENTER.name => {
                        let chosen = digit as usize - '1' as usize;
                        if chosen < count {
                            self.answer(chosen);
                        }
                    }
                    // Esc is a plain No, words or not.
                    Key::Esc => {
                        prompt.amend = [None, None];
                        self.answer(count - 1);
                    }
                    _ => {}
                }
            }
            Some(Panel::Transfer { confirm, .. }) => match key {
                Key::Up | Key::Down => *confirm = !*confirm,
                Key::Enter | Key::Esc => {
                    let accept = *confirm && key == Key::Enter;
                    if let Some(Panel::Transfer {
                        waiting,
                        submission,
                        invocation,
                        ..
                    }) = self.panel.take()
                    {
                        if accept {
                            // A file must be checked again. A bundled prompt can be sent as approved.
                            if invocation
                                .as_ref()
                                .is_some_and(|i| i.command.file.is_some())
                            {
                                self.approved_command = invocation;
                            } else {
                                self.chat.answer_combo(true);
                                self.submit_message(
                                    *submission,
                                    invocation,
                                    Instant::now(),
                                    transcript,
                                );
                                if let Some((count, interrupted)) = waiting {
                                    self.accept_waiting(queue, count, interrupted, transcript);
                                }
                            }
                        } else if waiting.is_some() {
                            self.chat.answer_combo(false);
                            self.queue_paused = true;
                            transcript
                                .push(Entry::Notice("Transfer cancelled. No request sent.".into()));
                        } else {
                            self.chat.answer_combo(false);
                            let line = submission.draft.echo();
                            let result = vec!["Transfer cancelled. No request sent.".into()];
                            transcript.push(match invocation {
                                None => Entry::prompt(line, result),
                                Some(_) => Entry::Submitted { line, result },
                            });
                        }
                    }
                }
                _ => {}
            },
            Some(Panel::Accounts(_)) => self.account_key(key, transcript),
            Some(Panel::Account { confirm, .. }) => match key {
                Key::Up | Key::Down => *confirm = !*confirm,
                Key::Enter | Key::Esc => {
                    let accepted = *confirm && key == Key::Enter;
                    if let Some(Panel::Account {
                        just_saved,
                        go_models,
                        choice,
                        line,
                        provider,
                        label,
                        key,
                        ..
                    }) = self.panel.take()
                    {
                        let result = if just_saved {
                            self.finish_sign_in(&provider, &label, key, go_models, accepted)
                        } else if accepted {
                            self.activate_account(&provider, &label, key, choice)
                        } else if let Some(choice) = choice {
                            self.open_accounts(&provider);
                            if let Some(Panel::Accounts(panel)) = &mut self.panel {
                                panel.restore_focus(choice.focus);
                            }
                            return true;
                        } else {
                            "Account unchanged.".into()
                        };
                        transcript.push(Entry::Submitted {
                            line,
                            result: vec![result],
                        });
                    }
                }
                _ => {}
            },
            // The question of a sub-agent opens by itself, over what the person writes: no
            // character answers it. Ctrl+C is a no that also stops the workflow runs that wait,
            // so that the next presses leave the shell (ADR 0100).
            Some(Panel::Switch(Switch {
                reason: SwitchReason::SubAgents(release),
                ..
            })) if matches!(key, Key::Char(_) | Key::CtrlC) => {
                if key == Key::CtrlC {
                    for call in self.chat.elsewhere().waiting_runs(release.id) {
                        let stopped = self.workflows.stop_launched_by(&call);
                        self.tell_stopped(stopped);
                    }
                    self.refuse(transcript);
                }
            }
            Some(Panel::Switch(switch)) => match key.folded_digit() {
                Key::Up | Key::Down | Key::CtrlN | Key::CtrlP => switch.focus = 1 - switch.focus,
                Key::Char('1') => self.accept(transcript),
                Key::Enter if switch.focus == 0 => self.accept(transcript),
                Key::Char('2') | Key::Enter | Key::Esc => self.refuse(transcript),
                _ => {}
            },
            Some(Panel::Connect(panel)) => {
                let action = panel.key(key);
                self.connect_action(action, transcript);
            }
            Some(Panel::Permissions { panel, line }) => {
                let mut host = PanelHost {
                    policy: self.policy.as_mut(),
                    chat: &mut self.chat,
                };
                if let Some(result) = panel.key(key, &mut host) {
                    let line = std::mem::take(line);
                    self.panel = None;
                    if !result.is_empty() {
                        transcript.push(Entry::Submitted { line, result });
                    }
                }
            }
            Some(Panel::AddDir { dialog, line }) => {
                let mut host = PanelHost {
                    policy: self.policy.as_mut(),
                    chat: &mut self.chat,
                };
                if let Some(result) = dialog.key(key, &mut host) {
                    let line = std::mem::take(line);
                    self.panel = None;
                    transcript.push(Entry::Submitted {
                        line,
                        result: vec![result],
                    });
                }
            }
            Some(Panel::Key { secret, .. }) => match key {
                Key::Char(c) => secret.push(c),
                Key::Backspace => {
                    secret.pop();
                }
                Key::Enter => self.save_key(transcript),
                Key::Esc => {
                    if let Some(Panel::Key { line, .. }) = self.panel.take() {
                        interrupted(line, transcript);
                    }
                }
                _ => {}
            },
            None => {
                if self.user_shell_key(key) {
                    return true;
                }
                if key == Key::CtrlB {
                    if let Some(running) = &mut self.running {
                        if let Some(call) = &mut running.calls.call {
                            call.move_pending = call.move_drawn
                                && call.phase == Phase::Running
                                && !running.cancel.is_cancelled()
                                && running.cancel.can_move(&call.id);
                        }
                    }
                    return true;
                }
                if key == Key::Esc && self.finish_move(bash::AfterMove::Interrupt) {
                    return true;
                }
                return match key {
                    Key::Esc => {
                        let Some(running) = &mut self.running else {
                            return self.detailed;
                        };
                        let replace =
                            matches!(queue.front(), Some(super::super::Effect::Submit(_)));
                        // An undrawn question deferred by route_input must not
                        // block the worker waiting for another key.
                        // A notification's Turn stops as any other, also before any of its
                        // reply arrives (fixtures/background/second-interrupt-120x40.json,
                        // notified-pair and notified-escape).
                        let handled = running.cancel.escape(self.detailed, replace);
                        if running.waiting.take().is_some() {
                            if let Some(call) = &mut running.calls.call {
                                call.phase = Phase::Stopped;
                            }
                        }
                        handled
                    }
                    Key::CtrlO => {
                        self.detailed = !self.detailed;
                        self.show_all = false;
                        self.agents.managed |= !self.agents.active.is_empty();
                        true
                    }
                    // Ctrl+C leaves the detailed transcript and keeps the draft
                    // (fixtures/settings/settings-key-order-and-detailed-view-120x40.json,
                    // detailed-ctrlc-draft).
                    Key::CtrlC if self.detailed => {
                        self.leave_detailed();
                        true
                    }
                    _ => self.detailed,
                };
            }
        }
        true
    }

    /// Answers the open permission prompt with its choice at `index`; a choice that saves a rule
    /// saves it first. Words typed into the chosen Yes or No go with the answer, wherever the
    /// focus is, and the other choice's words do not; an empty input is a plain answer
    /// (fixtures/authorization/bash-prompt-amend-120x40.json; ticket 34, 2026-12-14).
    pub(super) fn answer(&mut self, index: usize) {
        let Some(Panel::Permission(mut prompt)) = self.panel.take() else {
            return;
        };
        let choices = prompt.choices();
        if index >= choices.len() {
            self.panel = Some(Panel::Permission(prompt));
            return;
        }
        // A Workflow review's choice that swaps what it shows answers nothing.
        if let Some(review) = (prompt.workflow.as_mut())
            .filter(|r| r.choice(index) == Some(super::workflow_review::Choice::Toggle))
        {
            review.toggle();
            self.panel = Some(Panel::Permission(prompt));
            return;
        }
        let words = prompt
            .input(index)
            .map(|input| input.words.clone())
            .filter(|words| !words.is_empty());
        let answer = if index == 0 && prompt.call.name == tools::plan::ENTER.name {
            // Yes enters plan mode as Shift+Tab does, so that the running Turn's next call
            // and a resumed Session see it as a manual entry.
            let mut judged = tools::judged(&self.judgement);
            if judged.shell_mode() != Mode::Plan {
                judged.cycle_by_key(Mode::Plan);
                drop(judged);
                self.record_mode(Mode::Plan, ModeOrigin::Key);
            }
            Answer::PlanEntered
        } else if prompt.is_rule(index)
            && matches!(&prompt.question.offer, Offer::Rule(rule)
                if rule.content.as_ref().is_some_and(|s| s.trim().is_empty()))
        {
            // Empty parentheses would grant the entire tool on reload.
            Answer::Yes
        } else if prompt.is_yes(index) {
            words.map_or(Answer::Yes, Answer::YesWith)
        } else if index + 1 == choices.len() {
            words.map_or(Answer::No, Answer::NoWith)
        } else {
            if let (Offer::Rule(rule), Some((_, save))) =
                (&prompt.question.offer, &mut self.actions)
            {
                save(rule);
            }
            let mut judged = tools::judged(&self.judgement);
            // Edit has Write's second choice in fixtures/authorization/edit-prompt-120x40.json,
            // steps[0].rows["36"]. Other offers can also grant the mode.
            let switch = prompt.question.mode_revision == judged.mode_revision
                && judged.shell_mode() == Mode::Default
                && prompt.question.offer == Offer::AcceptEdits
                && matches!(prompt.call.name.as_str(), "Write" | "Edit")
                && matches!(&prompt.question.ask,
                    Ask::Edit(path) if judged.places.holding(path).is_some());
            let (grant, added) = judged.accept(&prompt.question.offer);
            let mode = judged.shell_mode();
            drop(judged);
            if grant == permission::Grant::Mode {
                let origin = if switch && added.is_none() {
                    ModeOrigin::QuestionSwitch
                } else {
                    ModeOrigin::Unmarked
                };
                self.record_mode(mode, origin);
            }
            Answer::Granted(grant, added)
        };
        // An answer that allows the call carries the script the user edited in its review.
        let edited = (prompt.workflow.as_ref()).and_then(|review| review.edited_script());
        let answer = match edited {
            Some(script) if !matches!(answer, Answer::No | Answer::NoWith(_)) => {
                Answer::Edited(Box::new(answer), script)
            }
            _ => answer,
        };
        if self.agents.asks() {
            self.agents.asking = None;
            let _ = prompt.reply.send(answer);
            return;
        }
        if let Some(running) = self.running.as_mut() {
            if let Answer::Granted(_, Some(dir)) = &answer {
                let mut log = running.log.lock().unwrap_or_else(|p| p.into_inner());
                log.directories.push(dir.clone());
            }
            let given = match &answer {
                Answer::Edited(answer, _) => answer,
                answer => answer,
            };
            // Escape can arrive before the worker's Running notification.
            if let Some(call) = &mut running.calls.call {
                match given {
                    Answer::PlanEntered => call.phase = Phase::PlanEntered,
                    Answer::Yes | Answer::YesWith(_) | Answer::Granted(..) => {
                        call.phase = Phase::Running;
                    }
                    _ => {}
                }
            }
            if let Answer::YesWith(words) = given {
                running.calls.said = Some(words.clone());
            }
        }
        let _ = prompt.reply.send(answer);
    }

    /// Whether the question dialog's Other input has the focus, where Ctrl+G opens the editor
    /// on its text (fixtures/authorization/ask-user-question-edit-ctrlg-120x40.json).
    pub(in super::super) fn on_other(&self) -> bool {
        matches!(&self.panel, Some(Panel::Collect(dialog)) if dialog.on_other())
    }

    /// What the bindings `table` make of `key`, read at `at`, in the question dialog
    /// (fixtures/terminal/question-attachments-120x40.json, question-bindings-120x40.json).
    pub(in super::super) fn question_action(
        &mut self,
        table: &[super::super::keybindings::Binding],
        key: Key,
        at: std::time::Instant,
    ) -> Option<super::super::question::Route> {
        match &mut self.panel {
            Some(Panel::Collect(dialog)) => dialog.input_action(table, key, at),
            _ => None,
        }
    }

    /// Gives the question dialog's hints the keys the composer's bindings profile binds.
    pub(in super::super) fn question_bindings(&mut self, composer: &mut super::super::Composer) {
        if let Some(Panel::Collect(dialog)) = &mut self.panel {
            dialog.set_bindings(composer.key_table());
        }
    }

    /// Adds an image pasted as number `number` to the question dialog's Other input.
    pub(in super::super) fn paste_question_image(
        &mut self,
        number: usize,
        image: crate::domain::action::Image,
    ) {
        if let Some(Panel::Collect(dialog)) = &mut self.panel {
            dialog.paste_image(number, image);
        }
    }

    /// Runs an Attachments action in the question dialog's Other input.
    pub(in super::super) fn question_attachments(&mut self, action: &str) {
        if let Some(Panel::Collect(dialog)) = &mut self.panel {
            dialog.attachments(action);
        }
    }

    /// Edits the question dialog's Other input in the editor; false when no question is open.
    pub(in super::super) fn edit_other(&mut self, console: &mut super::super::Console) -> bool {
        let Some(Panel::Collect(dialog)) = &mut self.panel else {
            return false;
        };
        dialog.edit_other(console);
        true
    }

    /// A paste while a panel is open: the key panel, question Other input, and a prompt's open
    /// input take it without line breaks; the others ignore it.
    pub fn paste(&mut self, text: &str) {
        match &mut self.panel {
            Some(Panel::ModelPicker(picker)) => picker.paste(text),
            Some(Panel::Accounts(panel)) => panel.paste(text),
            Some(Panel::Rewind(picker)) => picker.paste(text),
            Some(Panel::Workflows(panel)) => panel.paste(text),
            Some(Panel::Connect(panel)) => panel.paste(text),
            Some(Panel::Collect(dialog)) => dialog.paste(text),
            Some(Panel::Key { secret, .. }) => {
                secret.extend(text.chars().filter(|c| !matches!(c, '\r' | '\n')));
            }
            Some(Panel::Plan(dialog)) => {
                dialog.paste(text.chars().filter(|c| !matches!(c, '\r' | '\n')));
            }
            Some(Panel::Permission(prompt)) => {
                let slot = prompt.slot(prompt.focus);
                if let Some(input) = slot.and_then(|slot| prompt.amend[slot].as_mut()) {
                    text.chars()
                        .filter(|c| !matches!(c, '\r' | '\n'))
                        .for_each(|c| input.insert(c));
                }
            }
            _ => {}
        }
    }
}

/// The user settings file as /scroll-speed names it, its home folder shown as `~`
/// (chunk-2mqctdsf.js `bs`).
fn user_settings_shown() -> String {
    let file = crate::adapters::output::settings::user_settings_file()
        .unwrap_or_else(|| std::path::PathBuf::from("settings.json"));
    home_shown(&file)
}

/// `file` as a person reads it, the home folder shown as `~`.
pub(super) fn home_shown(file: &std::path::Path) -> String {
    let home = crate::adapters::output::profile::home_dir();
    match home
        .as_deref()
        .and_then(|home| file.strip_prefix(home).ok())
    {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => file.display().to_string(),
    }
}
