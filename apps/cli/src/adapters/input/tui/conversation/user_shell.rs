//! A command the user typed in the composer's shell mode: run as the Bash tool runs a call, on a
//! thread of its own that holds the Session's Actions, its rows under '!' and the command, and
//! its blocks sent to the Model at once or kept for the next request (chunk-j7ep6f9q.js,
//! `processBashCommand`; fixtures/terminal/composer-shell-*-120x40.json).

use std::sync::PoisonError;

use super::*;

/// The running command: its text, the call ID its progress and Ctrl+B use, its stop, when it
/// started, where its entry is in the transcript, whether its output goes to the Model at once,
/// and where its end arrives.
pub(in super::super) struct UserShell {
    command: String,
    id: String,
    cancel: Cancel,
    started: Instant,
    at: usize,
    respond: bool,
    ended: Receiver<bash::UserCommand>,
}

impl Conversation {
    /// Runs `command`, typed in shell mode, and draws it as '! command' over '⎿  Running…'; with
    /// `respond` its output starts a Turn, as respondToBashCommands says
    /// (fixtures/terminal/composer-shell-tab-and-silent-120x40.json, silent). Without the
    /// Session's Actions nothing can run it, and its row says so.
    pub fn run_shell(
        &mut self,
        command: String,
        respond: bool,
        now: Instant,
        transcript: &mut Entries,
    ) {
        self.placeholder = None;
        let Some((actions, _)) = &self.actions else {
            transcript.push(Entry::Shell {
                line: command,
                result: vec!["No shell is available in this Session".into()],
            });
            return;
        };
        let actions = actions.clone();
        let cancel = Cancel::default();
        let id = format!(
            "shell_{}",
            crate::adapters::output::history::new_session_id()
        );
        let (send, ended) = mpsc::channel();
        let (stop, call, text) = (cancel.clone(), id.clone(), command.clone());
        thread::spawn(move || {
            let mut actions = actions.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = send.send(actions.run_user_command(&call, &text, &stop));
        });
        transcript.push(Entry::Shell {
            line: command.clone(),
            result: vec![RUNNING.into()],
        });
        self.user_shell = Some(UserShell {
            command,
            id,
            cancel,
            started: now,
            at: transcript.len() - 1,
            respond,
            ended,
        });
    }

    /// The whole seconds the command typed in shell mode has run, while it runs.
    pub fn shell_seconds(&self, now: Instant) -> Option<u64> {
        let shell = self.user_shell.as_ref()?;
        Some(now.saturating_duration_since(shell.started).as_secs())
    }

    /// The index of the entry of the command typed in shell mode, while it runs.
    pub(in super::super) fn user_shell_entry(&self) -> Option<usize> {
        self.user_shell.as_ref().map(|shell| shell.at)
    }

    /// A key while a command typed in shell mode runs: Esc stops it, and the command comes back
    /// as a shell draft (fixtures/terminal/composer-shell-escape-120x40.json); Ctrl+B moves it to
    /// the background (composer-shell-background-120x40.json) where commands move at all. Whether
    /// the key was taken.
    pub(super) fn user_shell_key(&mut self, key: Key) -> bool {
        let Some(shell) = &self.user_shell else {
            return false;
        };
        match key {
            Key::Esc => shell.cancel.cancel(),
            Key::CtrlB if self.moves_commands() => shell
                .cancel
                .background(&shell.id, bash::AfterMove::Continue),
            Key::CtrlB => {}
            _ => return false,
        }
        true
    }

    /// Stops the running command as the shell ends, and waits for its end until `deadline`.
    pub(super) fn leave_user_shell(&mut self, deadline: Instant) {
        if let Some(shell) = self.user_shell.take() {
            shell.cancel.cancel();
            let left = deadline.saturating_duration_since(Instant::now());
            let _ = shell.ended.recv_timeout(left);
        }
    }

    /// Takes up the running command's progress and end: its row shows the time from two
    /// seconds on, with the Ctrl+B hint under it (composer-shell-escape-120x40.json,
    /// snap-running); at its end its output, the move's text or nothing, after an interrupt, and
    /// its blocks start a Turn or wait in the history. Whether anything changed.
    pub(super) fn poll_user_shell(&mut self, now: Instant, transcript: &mut Entries) -> bool {
        let Some(shell) = &self.user_shell else {
            return false;
        };
        let ended = match shell.ended.try_recv() {
            Ok(ended) => ended,
            Err(TryRecvError::Empty) => {
                let elapsed = now.saturating_duration_since(shell.started);
                let mut rows = vec![RUNNING.to_owned()];
                if elapsed.as_secs() >= 2 {
                    rows[0] = format!("{RUNNING} ({})", duration(elapsed));
                    if self.moves_commands() {
                        rows.push(MOVE_HINT.trim_start().to_owned());
                    }
                }
                let shown = transcript.get(shell.at);
                if !matches!(shown, Some(Entry::Shell { result, .. }) if *result != rows) {
                    return false;
                }
                if let Some(Entry::Shell { result, .. }) = transcript.get_mut(shell.at) {
                    *result = rows;
                }
                return true;
            }
            Err(TryRecvError::Disconnected) => bash::UserCommand::Failed("Shell ended".into()),
        };
        let shell = self.user_shell.take().expect("a running shell");
        self.end_leave();
        let input = bash::shell_input(&shell.command);
        let caveat = || Content::Text(bash::LOCAL_CAVEAT.into());
        let mut set = |rows: Vec<String>| {
            if let Some(Entry::Shell { result, .. }) = transcript.get_mut(shell.at) {
                *result = rows;
            }
        };
        let output = match ended {
            bash::UserCommand::Interrupted => {
                // The stopped command leaves the transcript and comes back as a shell draft;
                // only the caveat stays for the next request.
                if shell.at < transcript.len() {
                    transcript.remove(shell.at);
                }
                self.restored_shell = Some(shell.command);
                self.stop_departure();
                self.chat.append_local(Message::UserBlocks(vec![caveat()]));
                return true;
            }
            bash::UserCommand::Moved(text) => {
                // The output file's path starts a row of its own
                // (composer-shell-background-120x40.json, snap-bg).
                let rows = match text.split_once(" Output is being written to: ") {
                    Some((moved, path)) => vec![
                        format!("{moved} Output is being written to:"),
                        path.to_owned(),
                    ],
                    None => vec![text.clone()],
                };
                set(rows);
                let blocks = vec![
                    caveat(),
                    Content::Text(input),
                    Content::Text(bash::shell_moved(&text)),
                ];
                self.chat.append_local(Message::UserBlocks(blocks));
                return true;
            }
            bash::UserCommand::Ran { output, code } => bash::shell_output(&output, code),
            bash::UserCommand::Saved(preview) => bash::shell_saved(&preview),
            bash::UserCommand::Failed(why) => bash::shell_failed(&why),
        };
        let blocks = vec![Content::Text(input), Content::Text(output)];
        if let Some(Entry::Shell { result, .. }) = entry(&blocks) {
            set(result);
        }
        if !shell.respond {
            let mut kept = vec![caveat()];
            kept.extend(blocks);
            self.chat.append_local(Message::UserBlocks(kept));
            return true;
        }
        self.submit_shell(blocks, shell.command, shell.at, now, transcript);
        true
    }

    /// Before the first Turn, the history can already hold local commands
    /// (including just the caveat of a stopped command), and the lines of
    /// /subtask (fixtures/background/subtask-command-120x40.json, subtask-first: the
    /// notification's request carries the date).
    pub(super) fn only_local_commands(&self) -> bool {
        self.chat.history().iter().all(|message| {
            matches!(message, Message::UserBlocks(blocks)
                if matches!(blocks.first(), Some(Content::Text(text))
                    if text == bash::LOCAL_CAVEAT
                        || text.starts_with("<bash-input>")
                        || text.starts_with("<command-name>/subtask</command-name>")))
        })
    }

    /// A shell command or its end notice opening the conversation carries
    /// the date. The environment waits for the first typed prompt
    /// (composer-shell-mode-120x40.json, cx-bang, requests 1 and 3).
    pub(super) fn shell_request(&mut self, message: Message) -> Result<Outgoing, Denied> {
        if self.only_local_commands() {
            let now = process::iso_time(process::now_ms());
            let date = Message::System(format!("UTC date is now {}.", &now[..10]));
            self.chat.submit_with_note(message, date)
        } else {
            self.chat.submit_message(message, &Mentioned::default())
        }
    }

    /// Sends the blocks of a command, whose entry is the transcript's `at`, to the Model as the
    /// prompt of a Turn of their own, with no UserPromptSubmit hooks, as a background command's
    /// notification is sent ([`Conversation::notify`]).
    fn submit_shell(
        &mut self,
        blocks: Vec<Content>,
        line: String,
        at: usize,
        now: Instant,
        transcript: &mut Entries,
    ) {
        let message = Message::UserBlocks(blocks);
        let outgoing = match self.shell_request(message.clone()) {
            Ok(outgoing) => outgoing,
            Err(denied) => {
                let reason = match (&denied, &self.launch_error) {
                    (Denied::NoModel, Some(error)) => error.clone(),
                    _ => selection::denied(&denied),
                };
                transcript.push(Entry::Notice(reason));
                self.chat
                    .append_local(Message::UserBlocks(vec![Content::Text(
                        bash::LOCAL_CAVEAT.into(),
                    )]));
                self.chat.append_local(message);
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
        self.points.push(Point {
            line,
            sent: now,
            history: Some(self.chat.history().len()),
            transcript: at,
            index: self.prompts,
        });
        self.prompts += 1;
        let hooks = self.actions.as_ref().and_then(|_| self.turn_hooks());
        self.resolve_agent_models(&outgoing);
        let mode = self.mode();
        let mut running = super::submit::start(
            &mut self.turns,
            None,
            outgoing,
            self.fallback.as_ref(),
            None,
            (message, mode, false),
            (&self.judgement, Vec::new()),
            Vec::new(),
            hooks,
            now,
        );
        running.look = super::spinner::read(self.places.as_ref().and_then(Places::root));
        self.running = Some(running);
    }
}

/// The row of a command that runs, as the Bash tool's (fixtures/terminal/composer-shell-mode-120x40
/// .json, submit-cmd).
const RUNNING: &str = "Running…";

/// The entry of the command whose prompt's `blocks` these are, as it shows once the command ended
/// and in a reopened Session (fixtures/terminal/thinking-with-calls-120x40.json, shellMode).
pub(super) fn entry(blocks: &[Content]) -> Option<Entry> {
    let (line, ended) = bash::user_command(blocks)?;
    let result = match ended {
        bash::UserCommand::Ran { output, code } => shown_lines(&output, Some(code)),
        // Its tags leave an empty row at each end (shell-mode-long-output-120x40.json, screens).
        bash::UserCommand::Saved(preview) => shown_lines(bash::shown_preview(&preview), None),
        bash::UserCommand::Failed(why) => vec![why],
        bash::UserCommand::Moved(_) | bash::UserCommand::Interrupted => return None,
    };
    Some(Entry::Shell { line, result })
}

/// What a command printed as its result rows, as its block holds it: each line without its
/// carriage return; after exit code 0 without the trailing line break, after another code, or for
/// a preview, which has none, with the empty line after it (composer-shell-mode-120x40.json,
/// cx-bang and cx-bang-fail). One that printed nothing says so (thinking-with-calls-120x40.json,
/// shellMode).
fn shown_lines(output: &str, code: Option<i32>) -> Vec<String> {
    let output = match code {
        Some(0) => output.trim_end(),
        _ => output,
    };
    if output.is_empty() {
        return vec!["(Bash completed with no output)".to_owned()];
    }
    output
        .split('\n')
        .map(|line| line.trim_end_matches('\r').to_owned())
        .collect()
}
