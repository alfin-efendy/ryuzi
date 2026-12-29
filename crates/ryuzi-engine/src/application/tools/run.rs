//! Execution and result reporting for individual tool calls.

use super::*;
use crate::domain::action::Outcome;
use crate::domain::permission::only_reads;
use crate::domain::shell_diff::{self, ShellDiff};

pub fn is_web_tool(name: &str) -> bool {
    matches!(name, "WebFetch" | "WebSearch")
}

impl<E: Effects> Actions<E> {
    pub(super) fn run_web_fetch(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        cancel: &Cancel,
        protect_result: impl FnOnce(),
        summarize: impl FnOnce(&str) -> Result<Reply, TurnError>,
    ) -> (ToolResult, Report) {
        let fetch = web_fetch::Fetch::parse(call).expect("the checked WebFetch input");
        let (text, error) = match self
            .effects
            .fetch(&fetch, self.tool_results.as_deref(), cancel)
        {
            web_fetch::Fetched::Page(page) => {
                let (prompt, note) = match fetch.summary(&page.text) {
                    Ok(summary) => summary,
                    Err(notice) => {
                        protect_result();
                        return (
                            ToolResult::ran(&call.id, notice, None),
                            Report::Ran {
                                grant,
                                shell: None,
                                change: None,
                            },
                        );
                    }
                };
                if cancel.is_cancelled() {
                    return (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                }
                let reply = summarize(&prompt);
                if cancel.is_cancelled() {
                    return (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                }
                match reply {
                    Ok(reply) => {
                        protect_result();
                        return (
                            ToolResult::ran(
                                &call.id,
                                format!("{}{note}{}", reply.text, page.saved),
                                None,
                            ),
                            Report::Fetched {
                                grant,
                                receipt: page.receipt,
                            },
                        );
                    }
                    Err(TurnError::Interrupted) => {
                        return (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                    }
                    Err(_) => (
                        "The helper Model could not summarize the page.".into(),
                        Some(true),
                    ),
                }
            }
            web_fetch::Fetched::Notice(text) => (text, None),
            web_fetch::Fetched::Error(text) => (text, Some(true)),
            web_fetch::Fetched::Cancelled => {
                return (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
            }
        };
        protect_result();
        (
            ToolResult::ran(&call.id, text, error),
            Report::Ran {
                grant,
                shell: None,
                change: None,
            },
        )
    }

    // The append commits the search. A concurrent policy change affects which
    // definitions are offered, never which names the recorded answer matched.
    pub(super) fn record_search(
        &self,
        (result, report): (ToolResult, Report),
        names: Vec<&'static str>,
        cancel: &Cancel,
        mut record: impl FnMut(&Message, &Report) -> Result<(), TurnError>,
    ) -> Result<(ToolResult, Report), TurnError> {
        let message = Message::UserBlocks(vec![Content::ToolResult(result.clone())]);
        if cancel.is_cancelled() {
            let rejected = ToolResult::not_run(&result.tool_use_id, REJECTED);
            record(
                &Message::UserBlocks(vec![Content::ToolResult(rejected.clone())]),
                &Report::Rejected,
            )?;
            return Ok((rejected, Report::Rejected));
        }
        record(&message, &report)?;
        self.judged().discovery.loaded.extend(names);
        Ok((result, report))
    }

    #[cfg(test)]
    pub(super) fn run(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        cancel: &Cancel,
    ) -> (ToolResult, Report) {
        let plan = self.judged().plan.clone();
        self.run_with_plan(call, grant, cancel, &plan, || {}, None)
    }

    /// Runs `call`, which was allowed under `grant`, until it ends or `cancel` is set.
    pub(super) fn run_with_plan(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        cancel: &Cancel,
        plan: &plan::Plan,
        protect_result: impl FnOnce(),
        capture: Capture<'_>,
    ) -> (ToolResult, Report) {
        let ran =
            |content: String, is_error: Option<bool>| ToolResult::ran(&call.id, content, is_error);
        let failed = |text: String| {
            (
                ToolResult::not_run(&call.id, format!("<tool_use_error>{text}</tool_use_error>")),
                Report::Refused,
            )
        };
        // A file change that no longer applies fails with its text as it is.
        let stale = |text: &str| (ToolResult::not_run(&call.id, text), Report::Refused);
        let (path, root) = {
            let judged = self.judged();
            let path = call
                .file_path()
                .map(|path| judged.places.resolve(Path::new(path)));
            (path, judged.places.root().map(Path::to_path_buf))
        };
        match (call.name.as_str(), path) {
            (name, _) if worktree::is_tool(name) => {
                let ran = self.run_worktree(call, grant);
                protect_result();
                ran
            }
            ("Bash", _) => {
                let command = call.text("command").unwrap_or_default();
                let Some(cwd) = root else {
                    return failed("No working directory to run the command in".into());
                };
                let session = self.session.as_ref().map(|(id, _)| id.clone());
                let session = session.as_deref().unwrap_or_default();
                let mut shell = ShellCommand {
                    command,
                    cwd: &cwd,
                    timeout: self.timeouts.of(call.input.get("timeout")),
                    interactive: (self.judged().entrypoint == Entrypoint::Shell)
                        .then_some((&call.id, session)),
                };
                let started = Instant::now();
                if call.input.get("run_in_background") == Some(&Value::Bool(true)) {
                    if shell.interactive.is_none() {
                        shell.timeout = bash::background_timeout(call.input.get("timeout"));
                    }
                    let task = self.effects.start_task(&shell, session);
                    protect_result();
                    return self.started(call, command, grant, task, Start::Asked, started);
                }
                // Print mode's main conversation moves a command that reaches its timeout to the
                // background (fixtures/background/bg-switch-auto-print.json).
                let moving = shell.interactive.is_none()
                    && self.agent_owner.is_none()
                    && !self.judged().no_background
                    && bash::moves_at_timeout(command);
                // A message to this sub-agent may move the command to the background while it
                // runs (interactive shell, send-message-delivery-120x40.json, t-ping), unless it
                // is one that is never moved on its own (t-busy).
                let background = (self.agent_owner.as_ref()).is_some_and(|own| !own.foreground);
                let inbox = (self.inbox())
                    .filter(|_| {
                        background
                            && shell.interactive.is_some()
                            && !self.judged().no_background
                            && bash::moves_at_timeout(command)
                    })
                    .cloned();
                let before = self.files_before(command, &cwd, cancel);
                let (run, forwarded) = match inbox {
                    Some(inbox) => {
                        inbox.while_running(&call.id, cancel, || self.effects.bash(&shell, cancel))
                    }
                    None if moving => (self.effects.bash_moving(&shell, cancel, session), false),
                    None => (self.effects.bash(&shell, cancel), false),
                };
                protect_result();
                // Exit or timeout can win before the worker takes the move. Keep
                // the command's result and carry Escape through to the Turn.
                if cancel.foreground().take().and_then(|s| s.requested)
                    == Some(bash::AfterMove::Interrupt)
                {
                    cancel.cancel();
                }
                match run {
                    Ok(ShellRun {
                        moved: Some(task),
                        timed_out: true,
                        output,
                        ..
                    }) => {
                        let how = Start::TimedOut(shell.timeout, output);
                        self.started(call, command, grant, Ok(task), how, started)
                    }
                    Ok(ShellRun {
                        moved: Some(task), ..
                    }) if forwarded => {
                        // The sub-agent waits for its end before it ends itself.
                        self.agents.forwarded.push(task.id.clone());
                        self.started(call, command, grant, Ok(task), Start::Forwarded, started)
                    }
                    Ok(ShellRun {
                        moved: Some(task), ..
                    }) => self.started(call, command, grant, Ok(task), Start::Moved, started),
                    Ok(run) if run.interrupted => {
                        (ToolResult::not_run(&call.id, REJECTED), Report::Rejected)
                    }
                    Ok(mut run) => {
                        let result = self.shell_result(call, &shell, &mut run);
                        self.discard_long(&mut run);
                        if result.outcome == Outcome::Ran(Some(false)) {
                            run.diff = self.files_changed(before, command, cancel).map(Box::new);
                        }
                        (
                            result,
                            Report::Ran {
                                grant,
                                shell: Some(run),
                                change: None,
                            },
                        )
                    }
                    Err(error) => failed(error),
                }
            }
            // A Write over an existing file says it updated it, whether the Session read it or
            // not (fixtures/authorization/write-over-and-edit-failures-print.json, existing.txt
            // and unread.txt).
            ("Write", Some(path)) => {
                let existed = self.effects.exists(&path);
                let creating = self.creating_plan(plan, &call.id, &path);
                let (change, note) = match self.change_for(call, &path) {
                    Ok(Applying::Make(change, note)) => (change, note),
                    Ok(Applying::Stale(text)) => return stale(&text),
                    Err(text) => return failed(text),
                };
                // w9-e2-taken reports creation over an empty plan.
                let empty_plan = change.before.as_ref().is_some_and(Vec::is_empty)
                    && self.plan_file(plan, &path, false);
                match self.write_change(plan, &change, grant, creating) {
                    Ok(()) => {
                        let text = match existed && !empty_plan {
                            true => format!(
                                "The file {} has been updated successfully.",
                                path.display()
                            ),
                            false => format!("File created successfully at: {}", path.display()),
                        };
                        self.read.remember(&path, &change.after, true);
                        let report = Report::Ran {
                            grant,
                            shell: None,
                            change: Some(change),
                        };
                        (ran(format!("{text}{note}"), None), report)
                    }
                    Err(error) => failed(error.to_string()),
                }
            }
            ("Read", Some(path)) => self.run_read(call, &path, grant, capture),
            ("Glob", _) => self.run_glob(call, grant, capture),
            ("Grep", _) => self.run_grep(call, grant, capture),
            // An Edit of a file the Session never read runs as any other, its result without the
            // note that the file's state is current; replace_all says it replaced every occurrence
            // (fixtures/authorization/edit-write-remaining-print.json,
            // write-over-and-edit-failures-print.json).
            ("Edit" | "NotebookEdit", Some(path)) => {
                let creating = self.creating_plan(plan, &call.id, &path);
                let (change, note) = match self.change_for(call, &path) {
                    Ok(Applying::Make(change, note)) => (change, note),
                    Ok(Applying::Stale(text)) => return stale(&text),
                    Err(text) => return failed(text),
                };
                match self.write_change(plan, &change, grant, creating) {
                    Ok(()) => {
                        let all = call.input.get("replace_all").and_then(Value::as_bool);
                        let text = match (&change.cell, all) {
                            (Some(cell), _) => cell.result(),
                            (None, Some(true)) => format!(
                                "The file {} has been updated. All occurrences were successfully \
                                 replaced.",
                                path.display()
                            ),
                            _ => format!(
                                "The file {} has been updated successfully.",
                                path.display()
                            ),
                        };
                        self.read.remember(&path, &change.after, note == CURRENT);
                        let report = Report::Ran {
                            grant,
                            shell: None,
                            change: Some(change),
                        };
                        (ran(format!("{text}{note}"), None), report)
                    }
                    Err(error) => failed(error.to_string()),
                }
            }
            _ => failed(format!(
                "{} failed due to missing or invalid input",
                call.name
            )),
        }
    }

    /// The state of the repository's files before `command` runs in `cwd`, when its changes are
    /// shown: not for a command that only reads, prints or waits, and not for a git command that
    /// moves the working tree, whose files are not compared.
    fn files_before(
        &mut self,
        command: &str,
        cwd: &Path,
        cancel: &Cancel,
    ) -> Option<effects::FilesBefore> {
        if !self.judged().diffs_commands() || shell_diff::moves_only(command) || only_reads(command)
        {
            return None;
        }
        self.effects.files_before(cwd, cancel)
    }

    /// What `command` changed since `before`, without the lines of the files a Read deny rule
    /// keeps from the Model.
    fn files_changed(
        &mut self,
        before: Option<effects::FilesBefore>,
        command: &str,
        cancel: &Cancel,
    ) -> Option<ShellDiff> {
        if shell_diff::moves_only(command) && self.judged().diffs_commands() {
            return Some(ShellDiff::skipped());
        }
        let mut diff = self.effects.files_changed(before?, cancel);
        diff.hide(|path| self.read_denied_where_it_leads(Path::new(path)));
        (!diff.is_empty()).then_some(diff)
    }

    /// The result of a command that ran: a timeout's error, exit code 143 and what it printed
    /// before, after the timeout's line; an error result for an exit code that means one, its
    /// output cut as the comparator cuts an error; or the output of a success, saved whole in
    /// the Session's folder and previewed when it is too long (fixtures/authorization/
    /// bash-failures-print.json, bash-process-control-print.json).
    fn shell_result(
        &mut self,
        call: &ToolUse,
        shell: &ShellCommand<'_>,
        run: &mut ShellRun,
    ) -> ToolResult {
        let failed = |text| ToolResult::ran(&call.id, text, Some(true));
        if run.timed_out {
            return failed(bash::stopped_text(shell.timeout, &run.output));
        }
        let code = run.code.unwrap_or(1);
        if bash::is_error(shell.command, code) {
            return failed(bash::failure_text(code, &run.output));
        }
        let text = match self.long_success(run) {
            Some(Ok(text) | Err(text)) => text,
            None => bash::success_text(&run.output),
        };
        ToolResult::ran(&call.id, text, Some(false))
    }

    /// The text of a success too long to send whole: the preview of its output, saved whole in the
    /// Session's folder, which `run` then names, or its beginning when it could not be saved. None
    /// when it is sent whole.
    fn long_success(&mut self, run: &mut ShellRun) -> Option<Result<String, String>> {
        let text = bash::visible(&run.output);
        if run.long.is_none() && !bash::too_long(text) {
            return None;
        }
        let saved = match (&self.session, &run.long) {
            (Some((_, folder)), None) => self.effects.save_output(folder, &run.output).ok(),
            (Some((_, folder)), Some(long)) => (long.file.as_ref())
                .and_then(|file| self.effects.save_output_file(folder, file).ok()),
            (None, _) => None,
        };
        Some(match saved {
            Some(file) => {
                let text = bash::persisted(&file, run.bytes(), text);
                run.saved = Some((file, run.bytes()));
                Ok(text)
            }
            None => Err(bash::unsaved(text)),
        })
    }

    /// Removes the file of an output too long to hold, once `run`'s result is made.
    fn discard_long(&mut self, run: &mut ShellRun) {
        if let Some(file) = run.long.as_mut().and_then(|long| long.file.take()) {
            self.effects.discard_output(&file);
        }
    }

    /// Runs `command`, which the user typed in the composer's shell mode, as the Bash tool runs a
    /// call of the interactive shell: in the working directory under the default timeout, with
    /// no permission check, its progress and Ctrl+B taken as call `id`'s. A move to the
    /// background starts a task whose end is notified as any other's, under the command's text
    /// as its description (fixtures/terminal/composer-shell-background-120x40.json). A long output
    /// is saved and previewed, or stops at the limit when the command failed or was stopped
    /// (shell-mode-long-output-120x40.json).
    pub fn run_user_command(
        &mut self,
        id: &str,
        command: &str,
        cancel: &Cancel,
    ) -> bash::UserCommand {
        let Some(cwd) = self.judged().places.root().map(Path::to_path_buf) else {
            return bash::UserCommand::Failed("No working directory to run the command in".into());
        };
        let session = self.session.as_ref().map(|(id, _)| id.clone());
        let session = session.unwrap_or_default();
        let shell = ShellCommand {
            command,
            cwd: &cwd,
            timeout: self.timeouts.of(None),
            interactive: Some((id, &session)),
        };
        let started = Instant::now();
        let run = self.effects.bash(&shell, cancel);
        cancel.foreground().take();
        match run {
            Ok(ShellRun {
                moved: Some(task), ..
            }) => {
                let call = ToolUse {
                    id: id.to_owned(),
                    name: "Bash".into(),
                    input: serde_json::Map::from_iter([("command".into(), command.into())]),
                };
                let (result, _) =
                    self.started(&call, command, Grant::Mode, Ok(task), Start::Moved, started);
                bash::UserCommand::Moved(result.content)
            }
            Ok(run) if run.interrupted => bash::UserCommand::Interrupted,
            Ok(mut run) => {
                let (output, code) = match run.code.unwrap_or(1) {
                    _ if run.timed_out => (bash::stopped_output(shell.timeout, &run.output), 143),
                    0 => match self.long_success(&mut run) {
                        Some(Ok(text)) => {
                            self.discard_long(&mut run);
                            return bash::UserCommand::Saved(bash::shell_preview(&text));
                        }
                        Some(Err(text)) => (text, 0),
                        None => (std::mem::take(&mut run.output), 0),
                    },
                    code => (bash::head(&run.output).to_owned(), code),
                };
                self.discard_long(&mut run);
                bash::UserCommand::Ran { output, code }
            }
            Err(error) => bash::UserCommand::Failed(error),
        }
    }

    /// Runs the Monitor `call`, allowed under `grant`: starts its command in the background, to
    /// be watched ([`Actions::watch`]) until it ends, its timeout is reached or a TaskStop call
    /// ends it.
    pub(super) fn run_monitor(&mut self, call: &ToolUse, grant: Grant) -> (ToolResult, Report) {
        let refused = |text: &str| {
            let text = format!("<tool_use_error>{text}</tool_use_error>");
            (ToolResult::not_run(&call.id, text), Report::Refused)
        };
        let Ok(input) = monitor::input(&call.input, self.judged().entrypoint) else {
            return refused("Monitor failed due to missing or invalid input");
        };
        let Some(cwd) = self.judged().places.root().map(Path::to_path_buf) else {
            return refused("No working directory to run the command in");
        };
        let session = self.session.as_ref().map(|(id, _)| id.clone());
        let session = session.as_deref().unwrap_or_default();
        let shell = ShellCommand {
            command: input.command,
            cwd: &cwd,
            timeout: Duration::from_secs_f64(input.timeout_ms / 1_000.0),
            interactive: None,
        };
        let started = Instant::now();
        let watch = monitor::Watch::new(started, input.timeout_ms);
        let watch = Arc::new(Mutex::new(watch));
        let task = self.effects.start_monitor(&shell, session, &watch);
        let how = Start::Monitor(input.timeout_ms, watch);
        self.started(call, input.command, grant, task, how, started)
    }

    /// Records a command in the background: its result says where its output goes, in print
    /// mode's words or the interactive shell's, or that a monitor started, and its end is
    /// notified later ([`Actions::notification`]).
    fn started(
        &mut self,
        call: &ToolUse,
        command: &str,
        grant: Grant,
        task: Result<Task, String>,
        how: Start,
        started: Instant,
    ) -> (ToolResult, Report) {
        match task {
            Ok(task) => {
                let moved_at_timeout = match &how {
                    Start::TimedOut(limit, output) => {
                        let output = bash::so_far(output, &task.file);
                        Some((output, limit.as_millis() as u64))
                    }
                    _ => None,
                };
                // A monitor's result has no error member, as recorded
                // (fixtures/background/bg-monitor-print.json, expected.toolResults[1]).
                let (text, is_error, watch) = match how {
                    Start::Moved => (bash::moved(&task.id, &task.file), Some(false), None),
                    Start::Forwarded => {
                        let text = bash::moved_for_message(&task.id, &task.file);
                        (text, Some(false), None)
                    }
                    Start::TimedOut(limit, _) => {
                        let output = moved_at_timeout.as_ref().map_or("", |(output, _)| output);
                        let text = bash::moved_at_timeout(&task.id, &task.file, limit, output);
                        (text, Some(false), None)
                    }
                    Start::Asked => {
                        let shell = self.judged().entrypoint == Entrypoint::Shell;
                        let text = bash::started(&task.id, &task.file, shell);
                        (text, Some(false), None)
                    }
                    Start::Monitor(timeout, watch) => {
                        let text = match self.judged().entrypoint {
                            Entrypoint::Print => monitor::started(&task.id, timeout),
                            Entrypoint::Shell => monitor::shell_started(&task.id, timeout),
                        };
                        (text, None, Some(watch))
                    }
                };
                let description = call.text("description").unwrap_or(command);
                let kind = match watch {
                    Some(_) => board::Kind::Monitor,
                    None => board::Kind::Command,
                };
                let over = self.effects.task_over(&task.id);
                self.tasks.push(Started {
                    _posted: self
                        .board
                        .post(kind, &task.id, description, command, started, over),
                    shell: RunningShell {
                        id: task.id.clone(),
                        description: description.to_owned(),
                        command: command.to_owned(),
                        started,
                        moved_at_timeout,
                        monitor: watch.is_some(),
                    },
                    task,
                    call: call.id.clone(),
                    owner: self.agent_owner.clone(),
                    watch,
                });
                (
                    ToolResult::ran(&call.id, text, is_error),
                    Report::Ran {
                        grant,
                        shell: None,
                        change: None,
                    },
                )
            }
            Err(error) => (
                ToolResult::not_run(
                    &call.id,
                    format!("<tool_use_error>{error}</tool_use_error>"),
                ),
                Report::Refused,
            ),
        }
    }

    /// The working directory: the project root, which relative paths start from and results are
    /// shown from.
    pub(super) fn cwd(&self) -> PathBuf {
        self.judged()
            .places
            .root()
            .map(Path::to_path_buf)
            .unwrap_or_default()
    }

    /// The folder a Glob call lists and the pattern it matches there: an absolute pattern's
    /// folder before its first wildcard and the rest of it, else the `path` given, resolved, or
    /// the working directory, with the pattern as given, or, when its leading folders repeat the
    /// end of that folder and are not folders in it, the rest anchored at it; and whether it is
    /// anchored there (static reading of the comparator's bundle, chunk-apeq4vjx.js;
    /// fixtures/context/glob-tool-results-more-print.json).
    pub(super) fn glob_target(&self, call: &ToolUse) -> (PathBuf, String, bool) {
        let pattern = call.text("pattern").unwrap_or_default();
        if Path::new(pattern).is_absolute() {
            let wildcard = pattern.find(['*', '?', '[', '{']).unwrap_or(pattern.len());
            if let Some(at) = pattern[..wildcard].rfind(['/', '\\']) {
                let folder = match &pattern[..at] {
                    "" => "/".to_owned(),
                    drive if drive.len() == 2 && drive.ends_with(':') => format!("{drive}\\"),
                    folder => folder.to_owned(),
                };
                let rest = &pattern[at + 1..];
                let folder = self.judged().places.resolve(Path::new(&folder));
                return (folder, rest.to_owned(), false);
            }
        }
        let target = self.search_target(call);
        match search::repeated_folders(pattern, &target) {
            Some((folders, rest))
                if !self.effects.is_dir(
                    &folders
                        .iter()
                        .fold(target.clone(), |path, folder| path.join(folder)),
                ) =>
            {
                (target, rest, true)
            }
            _ => (target, pattern.to_owned(), false),
        }
    }

    /// The file or folder a Grep call searches, or a Glob call lists: the `path` given, resolved
    /// against the working directory, or the working directory.
    pub(super) fn search_target(&self, call: &ToolUse) -> PathBuf {
        match call.text("path").filter(|path| !path.is_empty()) {
            Some(path) => self.judged().places.resolve(Path::new(path)),
            None => self.cwd(),
        }
    }

    /// The folder a search's `--glob` patterns are relative to, as the comparator's ripgrep runs in
    /// it: the working directory when `target` lies in it, else `target` when it is a folder.
    fn search_base(&self, target: &Path) -> PathBuf {
        let cwd = self.cwd();
        match target.starts_with(&cwd) || !self.effects.is_dir(target) {
            true => cwd,
            false => target.to_path_buf(),
        }
    }

    /// Whether a Read deny rule refuses `path`, which a search then leaves out of its results.
    fn read_denied(&self, path: &Path) -> bool {
        let judged = self.judged();
        matches!(
            judged.policy.decide(Call::Read(path), &judged.places),
            Decision::Deny(Denial::Path)
        )
    }

    /// Runs a Read of the file at `path`: its lines from `offset` for `limit`, or the picture it
    /// holds. Failed Reads leave the Session's earlier file state alone
    /// (fixtures/context/read-tool-results-print.json and read-tool-results-more-print.json).
    fn run_read(
        &mut self,
        call: &ToolUse,
        path: &Path,
        grant: Grant,
        capture: Capture<'_>,
    ) -> (ToolResult, Report) {
        let failed = |text: String| (ToolResult::not_run(&call.id, text), Report::Refused);
        if let Some(text) = read::binary_error(path) {
            return failed(text);
        }
        // Whatever the case of its extension, where NotebookEdit takes '.ipynb' only
        // (fixtures/authorization/notebook-edit-more-print.json, paths, UPPER.IPYNB).
        let is_notebook = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("ipynb"));
        if self.effects.is_dir(path) {
            // A folder named as a notebook fails without its path (the same fixture,
            // read-broken, dir.ipynb).
            return failed(match is_notebook {
                true => "EISDIR: illegal operation on a directory, read".to_owned(),
                false => format!(
                    "EISDIR: illegal operation on a directory, read '{}'",
                    path.display()
                ),
            });
        }
        let number = |key| search::number(&call.input, key).and_then(Result::ok);
        let (offset, limit) = (number("offset"), number("limit"));
        let allow_large = call.input.get("allow_large") == Some(&Value::Bool(true));
        let loaded = if let Some(cap) = read::byte_limit(path, limit, allow_large) {
            self.effects
                .open_read(path)
                .and_then(|(size, file)| read::load(file, size, cap))
        } else {
            self.effects.read(path)
        };
        let bytes = match loaded {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return failed(format!("{MISSING_FILE} {}.", self.cwd().display()))
            }
            Err(error) => return failed(error.to_string()),
        };
        // A limited Read counts as complete only if it stopped short of the limit (static
        // reading of the comparator's bundle, chunk-951pchen.js, function HG).
        let complete = offset.unwrap_or(1) <= 1
            && limit.is_none_or(|limit| {
                !bytes.is_empty() && (bytes.split(|&b| b == b'\n').count() as u64) < limit
            });
        // A notebook is returned whole whatever offset and limit say; none of its failures
        // counts as a Read (fixtures/authorization/notebook-edit-more-print.json, expected.read,
        // readErrors and readLarge).
        let reading = if is_notebook {
            match notebook::read_with_cells(&bytes) {
                Ok((text, cells)) => {
                    if let Some(slot) = capture {
                        *slot = Some(Completion::Notebook(cells));
                    }
                    Reading::Text(if text.is_empty() {
                        NO_CELLS.to_owned()
                    } else {
                        text
                    })
                }
                Err(Unreadable::Invalid(text)) => return failed(text),
                Err(Unreadable::TooLarge(size)) => {
                    return failed(format!(
                        "Notebook content ({}) exceeds maximum allowed size ({}). Use Bash with \
                         jq to read specific portions:\n  cat <notebook_path> | jq '.cells[:20]' \
                         # First 20 cells\n  cat <notebook_path> | jq '.cells[100:120]' # Cells \
                         100-120\n  cat <notebook_path> | jq '.cells | length' # Count total \
                         cells\n  cat <notebook_path> | jq '.cells[] | \
                         select(.cell_type==\"code\") | .source' # All code sources",
                        bash::size(size),
                        bash::size(notebook::READ_LIMIT)
                    ))
                }
            }
        } else {
            let mut text = None;
            let wanted = capture.is_some();
            let reading =
                read::read_selected(path, &bytes, offset, limit, |lines, start, total| {
                    text = wanted.then(|| Completion::Text {
                        content: lines.join("\n"),
                        start,
                        count: lines.len(),
                        total,
                    });
                });
            // A picture is fitted to the limits before it enters the history, and one that
            // cannot be sent fails the Read (chunk-apeq4vjx.js `ORa`; ADR 0095).
            self.pictured = None;
            let reading = match reading {
                Reading::Image(image) => match (self.effects.pictures())(&bytes) {
                    Err(reason) => return failed(reason),
                    Ok(Some(fitted)) => {
                        self.pictured = fitted.note(None);
                        Reading::Image(fitted.image())
                    }
                    Ok(None) => Reading::Image(image),
                },
                lines => lines,
            };
            if let Some(slot) = capture {
                *slot = match &reading {
                    Reading::Image(image) => Some(Completion::Image {
                        media_type: image.media_type.clone(),
                        size: bytes.len(),
                    }),
                    Reading::Text(_) => text,
                };
            }
            reading
        };
        // Read showed the cells, so a subsequent text Edit cannot claim the whole JSON
        // is in context (authorization/notebook-edit-write-tools-print.json, UPPER.IPYNB).
        self.read.remember(path, &bytes, complete && !is_notebook);
        let result = match reading {
            Reading::Text(text) => ToolResult::ran(&call.id, text, None),
            Reading::Image(image) => ToolResult {
                image: Some(image),
                ..ToolResult::ran(&call.id, "", None)
            },
        };
        (
            result,
            Report::Ran {
                grant,
                shell: None,
                change: None,
            },
        )
    }

    /// What the Model is told beside the picture the last Read scaled down, once.
    pub(super) fn take_pictured(&mut self) -> Option<String> {
        self.pictured.take()
    }

    /// Runs a Glob listing: the files its pattern matches, least recently modified first, at most
    /// 100 (fixtures/context/glob-tool-results-print.json). A folder given that is missing or not
    /// a folder is refused with the comparator's texts (static reading, chunk-apeq4vjx.js).
    fn run_glob(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        capture: Capture<'_>,
    ) -> (ToolResult, Report) {
        let failed = |text: String| (ToolResult::not_run(&call.id, text), Report::Refused);
        let (target, pattern, at_target) = self.glob_target(call);
        let cwd = self.cwd();
        if let Some(given) = call.text("path").filter(|path| !path.is_empty()) {
            if !self.effects.exists(&target) {
                return failed(format!(
                    "Directory does not exist: {given}. Note: your current working directory is \
                     {}.",
                    cwd.display()
                ));
            }
            if !self.effects.is_dir(&target) {
                return failed(format!("Path is not a directory: {given}"));
            }
        }
        let base = self.search_base(&target);
        // A pattern anchored at the folder listed is anchored at the folder the globs are
        // relative to, through the folders between them.
        let pattern = match (at_target, target.strip_prefix(&base)) {
            (true, Ok(between)) if !between.as_os_str().is_empty() => {
                format!("/{}{pattern}", between.to_string_lossy().replace('\\', "/"))
            }
            (true, _) => pattern,
            (false, _) => search::anchored(&pattern),
        };
        let query = FileQuery {
            base,
            pattern,
            target,
        };
        match self.effects.find_files(&query) {
            Ok(SearchResult {
                items: mut found,
                timed_out,
                walked_all,
            }) => {
                if let Some(limit) = timed_out.filter(|_| found.is_empty()) {
                    return failed(search::timeout_error(limit));
                }
                found.retain(|file| !self.read_denied(&file.path));
                let total = found.len();
                let mut names = Vec::new();
                let text = search::glob_listing(
                    found,
                    &cwd,
                    capture.as_ref().map(|_| &mut names),
                    walked_all,
                );
                let text = search::with_timeout_notice(text, timed_out.is_some());
                if let Some(slot) = capture {
                    *slot = Some(Completion::Files { names, total });
                }
                (
                    ToolResult::ran(&call.id, text, None),
                    Report::Ran {
                        grant,
                        shell: None,
                        change: None,
                    },
                )
            }
            Err(message) => failed(search::rejected(&message)),
        }
    }

    /// Runs a Grep search and shapes its result for its mode
    /// (fixtures/context/grep-tool-results-print.json). A path given that is missing is refused
    /// with the comparator's text (static reading, chunk-apeq4vjx.js).
    fn run_grep(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        capture: Capture<'_>,
    ) -> (ToolResult, Report) {
        let (call, note) = read_aliases(call);
        let call = &call;
        let failed = |text: String| (ToolResult::not_run(&call.id, text), Report::Refused);
        let target = self.search_target(call);
        let cwd = self.cwd();
        if let Some(given) = call.text("path").filter(|path| !path.is_empty()) {
            if !self.effects.exists(&target) {
                return failed(format!(
                    "Path does not exist: {given}. Note: your current working directory is {}.",
                    cwd.display()
                ));
            }
        }
        let input = &call.input;
        let number = |key| {
            search::number(input, key)
                .and_then(Result::ok)
                .map(|value| usize::try_from(value).unwrap_or(usize::MAX))
        };
        let mode = match call.text("output_mode") {
            Some("content") => search::Mode::Content,
            Some("count") => search::Mode::Count,
            _ => search::Mode::Files,
        };
        // Context belongs to content mode: context, else -C, else -B and -A, as the comparator
        // hands them to ripgrep (static reading, chunk-apeq4vjx.js).
        let around = number("context")
            .filter(|lines| *lines > 0)
            .or(number("-C").or(number("context")));
        let (before, after) = match (mode, around) {
            (search::Mode::Content, Some(lines)) if lines > 0 => (lines, lines),
            (search::Mode::Content, around) => (
                number("-B").or(around).unwrap_or(0),
                number("-A").or(around).unwrap_or(0),
            ),
            _ => (0, 0),
        };
        let glob = call.text("glob").unwrap_or_default();
        let query = LineQuery {
            base: self.search_base(&target),
            pattern: call.text("pattern").unwrap_or_default().to_owned(),
            globs: search::glob_patterns(glob)
                .iter()
                .map(|pattern| search::anchored(pattern))
                .collect(),
            file_type: call
                .text("type")
                .filter(|kind| !kind.is_empty())
                .map(str::to_owned),
            case_insensitive: search::switch(input, "-i").unwrap_or(false),
            multiline: search::switch(input, "multiline").unwrap_or(false),
            only_matching: mode == search::Mode::Content
                && search::switch(input, "-o").unwrap_or(false),
            before,
            after,
            mode,
            target: target.clone(),
        };
        match self.effects.search(&query) {
            Ok(SearchResult {
                items: mut hits,
                timed_out,
                ..
            }) => {
                if let Some(limit) = timed_out.filter(|_| hits.is_empty()) {
                    return failed(search::timeout_error(limit));
                }
                hits.retain(|hit| !self.read_denied(&hit.path));
                let paging = Paging {
                    head_limit: number("head_limit"),
                    offset: number("offset").unwrap_or(0),
                };
                let printing = Printing {
                    numbers: search::switch(input, "-n").unwrap_or(true),
                    single_file: !self.effects.is_dir(&target),
                    context: before > 0 || after > 0,
                    cwd: &cwd,
                };
                let text = match (mode, capture) {
                    (search::Mode::Files, Some(slot)) => {
                        let mut names = Vec::new();
                        let text = search::files_text(&hits, paging, &cwd, Some(&mut names));
                        *slot = Some(Completion::Files {
                            names,
                            total: hits.len(),
                        });
                        text
                    }
                    (_, capture) => {
                        if let Some(slot) = capture {
                            *slot = Some(Completion::Matches {
                                mode: if mode == search::Mode::Content {
                                    "content"
                                } else {
                                    "count"
                                },
                                names: search::matched_names(mode, &hits, &cwd),
                            });
                        }
                        search::grep_text(mode, &hits, paging, printing)
                    }
                };
                let text = search::with_timeout_notice(text, timed_out.is_some());
                let text = match note {
                    Some(note) => format!("{text}\n\n{note}"),
                    None => text,
                };
                (
                    ToolResult::ran(&call.id, text, None),
                    Report::Ran {
                        grant,
                        shell: None,
                        change: None,
                    },
                )
            }
            Err(message) => failed(search::rejected(&message)),
        }
    }
}

/// A file's lines as the Read tool returns them, from line `offset` for `limit` lines when given:
/// numbered, each number and its line joined by a tab (fixtures/settings/
/// permission-rule-forms-print.json: 'alpha' and LF give '1\talpha\n2\t'), and an empty file as
/// its warning.
pub fn numbered(text: &str, offset: Option<u64>, limit: Option<u64>) -> String {
    read::lines(text, offset, limit)
}

/// What the Read tool returns from line `offset` of a file whose `total` lines end before it.
pub fn past_the_end(offset: impl std::fmt::Display, total: usize) -> String {
    read::past_the_end(offset, total)
}

#[cfg(all(test, windows))]
mod tests {
    use super::super::tests::{call, places, Memory};
    use super::*;

    #[test]
    #[cfg(windows)]
    fn read_allow_large_has_a_ceiling() {
        let mut memory = Memory::default();
        let file = Path::new(r"D:\p\ws\large.txt");
        // c3o floors the room to 116,899 tokens before xzi converts it to bytes.
        let cap = read::byte_limit(file, None, true).unwrap();
        assert_eq!(cap, 1_052_091);
        let mut bytes = vec![b'x'; cap as usize];
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let read = call(
            "r",
            "Read",
            r#"{"file_path":"large.txt","allow_large":true}"#,
        );
        actions.effects.write(file, &bytes).unwrap();
        let cancel = Cancel::default();
        assert_eq!(
            actions
                .run(&read, Grant::Workspace, &cancel)
                .0
                .content
                .len(),
            bytes.len() + 2
        );
        bytes.push(b'x');
        actions.effects.write(file, &bytes).unwrap();
        let (result, report) = actions.run(&read, Grant::Workspace, &cancel);
        assert_eq!(report, Report::Refused);
        assert!(result
            .content
            .starts_with("File content (1MB) exceeds maximum allowed size (1MB)."));
        assert!(result.content.contains("Even with allow_large"));
        assert!(!result.content.contains("call Read again"));
    }

    /// On Windows an exclusive file lock permits querying the size but blocks data reads.
    #[test]
    #[cfg(windows)]
    fn read_checks_size_before_loading() {
        use crate::adapters::output::profile::tests::Scratch;
        use crate::adapters::output::tools::Local;
        let root = Scratch::new("read-size");
        let path = root.0.join("big.txt");
        let file = std::fs::File::create_new(&path).unwrap();
        file.set_len(300_042).unwrap();
        file.try_lock().unwrap();
        let effects: Box<dyn Effects + Send> = Box::new(Local::new(|_| None, false));
        let mut actions = Actions::new(Policy::default(), places(), effects);
        let input = serde_json::json!({"file_path": path});
        let read = call("r", "Read", &input.to_string());
        let (result, report) = actions.run(&read, Grant::Workspace, &Cancel::default());
        assert_eq!(report, Report::Refused);
        assert!(
            result.content.starts_with("File content (293KB) exceeds"),
            "{result:?}"
        );
    }
}
