//! EnterWorktree and ExitWorktree (fixtures/background/worktree-tools-print.json and
//! worktree-shell-120x40.json; R58 of the F12 spec): the main conversation moves its working
//! directory into a git worktree under `.ryuzi/worktrees` (ADR 0087), made with `-w`'s settings,
//! or into one that exists there, and back, keeping or removing it. Their names, input keys and
//! types and their short functional texts are the comparator's; their descriptions and guidance
//! are Ryuzi's own (ADR 0025, ADR 0079).
//!
//! The Session knows a worktree is its own because EnterWorktree made it in this Session: only
//! then does [`worktree::Session::made_from`] hold its starting commit, and ExitWorktree removes no
//! worktree without it, nor any folder or branch but that worktree's own.

use super::*;
use crate::domain::isolation::{self, Isolation};
use crate::domain::worktree::resuming::Stay;
use crate::domain::worktree::{self, Enter};
use serde_json::json;

/// EnterWorktree: deferred, the main conversation's alone.
pub const ENTER: ToolSpec = ToolSpec {
    name: "EnterWorktree",
    description: "Moves the session into a git worktree: an isolated checkout of the \
                  repository on a branch of its own. Call it only when the user, or the \
                  project's instructions, ask for work in a worktree; for ordinary branch work \
                  use git itself.\n\nWithout `path` it creates a new worktree in \
                  `.ryuzi/worktrees/` of the repository, on a new branch named after the \
                  worktree, and makes that worktree the session's working directory. The \
                  `worktree.baseRef` setting picks the starting point: `fresh`, the default, \
                  starts from origin's default branch, and `head` from the local HEAD. `name` \
                  names the worktree; without it a name is made up. A session already in a \
                  worktree cannot create another one: it leaves with ExitWorktree first.\n\nWith \
                  `path` it switches the session into a worktree that already exists: one that \
                  `git worktree list` shows for this repository, under its `.ryuzi/worktrees/`. \
                  This works from inside a worktree too, and the one left stays on disk as it \
                  is. ExitWorktree will not delete a worktree entered this way. Give `name` or \
                  `path`, never both.\n\nOutside a git repository the call fails. At the end of \
                  the session the user is asked whether to keep a worktree the session is still \
                  in.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"name":{"description":"A name for the new worktree: at most 64 characters, each /-separated part made of letters, digits, dots, underscores and dashes. Made up when left out. Not together with path.","type":"string"},"path":{"description":"The folder of a worktree that already exists, to move into instead of creating one: a worktree of this repository that git worktree list shows, under .ryuzi/worktrees/. Not together with name.","type":"string"}},"additionalProperties":false}"#,
};

/// ExitWorktree: deferred, the main conversation's alone.
pub const EXIT: ToolSpec = ToolSpec {
    name: "ExitWorktree",
    description: "Leaves the worktree that EnterWorktree put this session in and brings the \
                  session back to the working directory it had before. Call it only when the \
                  user asks to leave the worktree, never on your own.\n\n`action` is required. \
                  `\"keep\"` leaves the worktree folder and its branch on disk, for the user to \
                  come back to. `\"remove\"` will delete the worktree folder and its branch; it \
                  is refused for a worktree the session entered with `path` instead of creating \
                  it.\n\nBefore a removal the tool looks for work it would lose: uncommitted \
                  files, and commits on the worktree's branch that its starting point lacks. If \
                  there are any, it refuses and says what it found, unless `discard_changes` is \
                  true. Set `discard_changes` only after the user has confirmed that this work \
                  may be thrown away: it is gone for good.\n\nThe tool acts only on a worktree \
                  EnterWorktree made or entered in this session: worktrees that `git worktree \
                  list` shows but this session did not enter, or that an earlier session made, \
                  are never touched. Called outside such a worktree it changes nothing and says \
                  so.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"action":{"description":"\"keep\" leaves the worktree and its branch on disk; \"remove\" deletes both.","type":"string","enum":["keep","remove"]},"discard_changes":{"description":"Must be true to remove a worktree with uncommitted files or with commits its starting point lacks; otherwise the tool refuses and says what it found. Set it only once the user has confirmed.","type":"boolean"}},"required":["action"],"additionalProperties":false}"#,
};

/// Whether `name` is EnterWorktree or ExitWorktree.
pub fn is_tool(name: &str) -> bool {
    name == ENTER.name || name == EXIT.name
}

/// The reason type and reason print mode reports when it refuses a worktree call's question
/// `question`: a move into a folder outside `.ryuzi/worktrees` is a safety check, a removal that
/// would discard work another reason (fixtures/background/worktree-tools-print.json,
/// switch-unknown and exit-remove-dirty).
pub fn denial_reason(name: &str, question: &str) -> Option<(&'static str, String)> {
    if name == ENTER.name {
        let path = question.strip_prefix("Enter the worktree at \"")?;
        let path = &path[..path.find("\"?")?];
        return Some(("safetyCheck", worktree::question_reason(path)));
    }
    (name == EXIT.name && question.starts_with("Worktree has "))
        .then(|| ("other", question.to_owned()))
}

/// A worktree call's row in the shell (fixtures/background/worktree-shell-120x40.json, tools,
/// rows and path-registered).
pub fn call_title(call: &ToolUse) -> String {
    if call.name == EXIT.name {
        return match call.text("action") {
            Some("remove") => "Cleaning up worktree".to_owned(),
            _ => "Exiting worktree".to_owned(),
        };
    }
    match (call.text("path"), call.text("name")) {
        (Some(path), _) => format!("Entering worktree({path})"),
        (None, Some(name)) => format!("Creating worktree({name})"),
        (None, None) => "Creating worktree".to_owned(),
    }
}

/// What the shell's permission question says the tool `name` does (path-registered; ExitWorktree's
/// by static reading, chunk-706v46py.js `description`).
pub fn about(name: &str) -> &'static str {
    match name == EXIT.name {
        true => {
            "Exits a worktree session created by EnterWorktree and restores the original working \
             directory"
        }
        false => {
            "Creates an isolated worktree (via git or configured hooks) and switches the session \
             into it"
        }
    }
}

/// The rows under a worktree call that ran, by the object of its record. A worktree that could
/// not be removed is said to be kept.
pub fn shown_rows(record: &Value) -> Vec<String> {
    let text = |key: &str| record[key].as_str();
    let branch = text("worktreeBranch");
    let path = text("worktreePath").unwrap_or_default();
    let Some(original) = text("restoredCwd") else {
        let on = branch.map_or_else(String::new, |branch| format!(" on branch {branch}"));
        return vec![format!("Switched to worktree{on}"), path.to_owned()];
    };
    let refused = worktree::not_removed(Path::new(path), Path::new(original));
    let done = match text("action") {
        Some("remove") if text("message") != Some(&refused) => "Removed",
        _ => "Kept",
    };
    let on = branch.map_or_else(String::new, |branch| format!(" (branch {branch})"));
    vec![
        format!("{done} worktree{on}"),
        format!("Returned to {original}"),
    ]
}

impl<E: Effects> Actions<E> {
    /// The launch entered this worktree with `-w`, before the Workspace opened.
    pub fn started_in_worktree(&mut self, session: worktree::Session) {
        let mut judged = self.judged();
        if session.owned() {
            judged.own_worktree = Some(session.path.clone());
        }
        judged.worktree = Some(session);
    }

    /// A resumed Session goes on in the worktree it was in, and a background one's writes are
    /// held to it. Its job goes on naming the worktree the Session made.
    pub fn resume_in_worktree(&mut self, session: worktree::Session) {
        self.set_root(&session.path);
        if let Some(background) = &mut self.judged().background {
            background.fence = Some((session.path.clone(), session.repository.clone()));
        }
        self.started_in_worktree(session);
    }

    /// The worktree the Session is in, if it is in one.
    fn worktree(&self) -> Option<worktree::Session> {
        self.judged().worktree.clone()
    }

    /// What the journal keeps of that worktree.
    pub fn stay(&self) -> Option<Stay> {
        self.judged().worktree.as_ref().map(Stay::from)
    }

    /// This process runs the Session of the background job `job`, its short id and the id of its
    /// Session: with `required` its file tools leave the shared checkout alone until it works in a
    /// worktree (F12 R54). `named` is the worktree the job names, which a restarted Session starts
    /// in.
    pub fn run_in_background(
        &mut self,
        job: (String, String),
        required: bool,
        named: Option<&Path>,
    ) {
        let fence = match self.worktree() {
            Some(entered) => Some((entered.path, entered.repository)),
            None => {
                let named = named.map(|named| self.effects.place(named));
                isolation::launched_in(&self.effects.place(&self.cwd()), named.as_ref())
            }
        };
        self.judged().background = Some(Isolation {
            job,
            required,
            fence,
        });
    }

    /// Why a background Session's write to `target` is refused. A sub-agent with a worktree of its
    /// own is held to that one.
    pub(super) fn closed_to_write(&self, judged: &Judgement, target: &Path) -> Option<String> {
        let background = judged.background.as_ref()?;
        let cwd = self.effects.place(judged.places.root()?);
        let target = self.effects.place(target);
        let own = (self.agents.worktree_root.as_ref()).and_then(|_| isolation::fence_of(&cwd));
        let held = own.as_ref().or(background.fence.as_ref());
        let fence = held.map(|(tree, checkout)| {
            (
                self.effects.place(tree).path,
                self.effects.place(checkout).path,
            )
        });
        let fence = (fence.as_ref()).map(|(tree, checkout)| (tree.as_path(), checkout.as_path()));
        let child = matches!(judged.agents, agent::Scope::Child(_));
        let closed = isolation::closed(&cwd, &target, fence, background.required, child)?;
        let tree = held.map(|(tree, _)| tree.as_path());
        Some(isolation::refusal(closed, tree, own.is_some()))
    }

    /// A background Session's writes are fenced to the worktree it moved to, and its job names
    /// that worktree when the Session made it, which is what `rm` removes. The error tells the
    /// call's row and the Model that the job could not be written.
    fn follow_worktree(&mut self) -> Result<(), String> {
        let entered = self.worktree();
        let fence =
            (entered.as_ref()).map(|entered| (entered.path.clone(), entered.repository.clone()));
        let job = {
            let mut judged = self.judged();
            let Some(background) = &mut judged.background else {
                return Ok(());
            };
            background.fence = fence;
            background.job.clone()
        };
        let (job, session) = &job;
        let made = (entered.as_ref())
            .filter(|entered| entered.owned())
            .and_then(|entered| Some((entered.path.as_path(), entered.branch.as_deref()?)));
        (self.effects.record_job_worktree(job, session, made)).map_err(|error| {
            format!(
                "\nWarning: background job {job} could not record this move ({error}). `ryuzi rm \
                 {job}` still goes by the worktree the job named before it."
            )
        })
    }

    /// The decision for a worktree call before any effect: its input checks and the refusals of
    /// its state first, then a question or the grant it runs under. A rule that names the tool
    /// asks or allows, bypassPermissions allows, and otherwise the tool's own check does, which
    /// the Workspace grant stands for.
    pub(super) fn worktree_check(&mut self, call: &ToolUse, judged: &Judgement) -> Check {
        let name = call.name.as_str();
        let refused = |text: &str| {
            let text = format!("<tool_use_error>{text}</tool_use_error>");
            Check::Refuse(ToolResult::not_run(&call.id, text), Report::Refused)
        };
        let invalid = || {
            refused(&format!(
                "InputValidationError: {name} failed due to missing or invalid input"
            ))
        };
        let ask = |this: &Self, ask: Ask| Check::Ask(this.question(judged, call, ask, None));
        let rule = |kind| {
            let rules = judged.policy.rules(kind).iter();
            rules
                .filter(|(rule, _)| rule.covers(name, None, kind))
                .map(|(_, source)| *source)
                .next()
        };
        let allowed = |this: &Self| {
            if rule(permission::Kind::Ask).is_some() {
                return match judged.policy.mode {
                    Mode::DontAsk => this.refuse_dont_ask(call),
                    _ => ask(this, Ask::Rule),
                };
            }
            match (rule(permission::Kind::Allow), judged.policy.mode) {
                (Some(source), _) => Check::Run(Grant::Rule(source)),
                (None, Mode::BypassPermissions) => Check::Run(Grant::Mode),
                (None, _) => Check::Run(Grant::Workspace),
            }
        };
        // A sub-agent never moves: the worktree tools would move the Session it works for
        // (fixtures/background/subagent-worktree-print.json, child-enter).
        let child = matches!(judged.agents, agent::Scope::Child(_));
        if name == ENTER.name {
            let input = match worktree::enter_input(&call.input) {
                Ok(input) => input,
                Err(Some(text)) => return refused(&text),
                Err(None) => return invalid(),
            };
            let Some(root) = judged.places.root() else {
                return invalid();
            };
            return match input {
                Enter::New(_) if child => refused(worktree::CHILD_CREATE),
                Enter::New(_) if judged.worktree.is_some() => refused(worktree::ALREADY),
                Enter::New(_) => allowed(self),
                Enter::Existing(path) => {
                    let path = judged.places.resolve(Path::new(&path));
                    match self.effects.find_worktree(root, &path) {
                        Some(found) if found.managed => allowed(self),
                        _ => ask(self, Ask::Worktree(worktree::question(&path))),
                    }
                }
            };
        }
        let Some(input) = worktree::exit_input(&call.input) else {
            return invalid();
        };
        if child {
            return refused(worktree::CHILD_EXIT);
        }
        let Some(entered) = &judged.worktree else {
            return refused(worktree::NOTHING_TO_EXIT);
        };
        if input.remove && !entered.owned() {
            return refused(&worktree::not_owner(&entered.path, &entered.original));
        }
        if input.remove {
            let base = entered.made_from.as_deref().unwrap_or_default();
            let Some(changes) = self.effects.worktree_changes(&entered.path, base) else {
                return refused(&worktree::unverified(&entered.path));
            };
            if changes.any() {
                let branch = entered.branch.as_deref();
                if !input.discard {
                    return refused(&worktree::unconfirmed(changes, branch));
                }
                if judged.policy.mode != Mode::BypassPermissions {
                    return ask(self, Ask::Worktree(worktree::at_stake(changes, branch)));
                }
            }
        }
        allowed(self)
    }

    /// dontAsk's refusal of a call an ask rule names.
    fn refuse_dont_ask(&self, call: &ToolUse) -> Check {
        let text = denial_text(&call.name, &permission::Denial::DontAsk);
        Check::ModeDenied(ToolResult::not_run(&call.id, text))
    }

    /// The grant a person's Yes to `ask` gives. The Yes to a worktree call's own question reaches
    /// what that question named and no more: its run looks again, and does not discard work, or
    /// enter a folder, that it would have to ask about in other words.
    pub(super) fn agreed_to(&mut self, ask: &Ask) -> Grant {
        if let Ask::Worktree(question) = ask {
            self.agreed = Some(question.clone());
        }
        Grant::Rule(Source::Session)
    }

    /// Runs a worktree call its check allowed under `grant`: the move, the result, what print
    /// mode's record reports and the environment update the next request carries.
    pub(super) fn run_worktree(&mut self, call: &ToolUse, grant: Grant) -> (ToolResult, Report) {
        let before = self.worktree().map(|entered| entered.path);
        let agreed = self.agreed.take();
        let (mut result, report) = self.move_session(call, grant, agreed.as_deref());
        if self.worktree().map(|entered| entered.path) != before {
            if let Err(error) = self.follow_worktree() {
                result.content.push_str(&error);
            }
        }
        (result, report)
    }

    fn move_session(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        agreed: Option<&str>,
    ) -> (ToolResult, Report) {
        let report = |record: Value| Report::Worktree { grant, record };
        let failed = |text: String| {
            let record = Value::String(format!("Error: {text}"));
            (ToolResult::ran(&call.id, text, Some(true)), report(record))
        };
        let Some(root) = self.judged().places.root().map(Path::to_path_buf) else {
            return failed("No working directory to move from".into());
        };
        if call.name == ENTER.name {
            return match worktree::enter_input(&call.input) {
                Ok(Enter::Existing(path)) => {
                    let path = self.judged().places.resolve(Path::new(&path));
                    let child = matches!(self.judged().agents, agent::Scope::Child(_));
                    let entered = self.worktree();
                    let Some(found) = self.effects.find_worktree(&root, &path) else {
                        let repository = entered.map_or(root, |entered| entered.repository);
                        let place = |path: &Path| self.effects.place(path).path;
                        return failed(match place(&path) == place(&repository) {
                            true => worktree::main_checkout(&path),
                            false => worktree::unregistered(&path, &repository),
                        });
                    };
                    if let Some(why) = worktree::closed(&found, &path, entered.is_some()) {
                        failed(why)
                    } else if child {
                        failed(self.child_switch(&root, &found.path))
                    } else if found.managed || agreed == Some(&worktree::question(&path)) {
                        self.enter(call, grant, &root, found)
                    } else {
                        failed(worktree::question(&path))
                    }
                }
                Ok(Enter::New(name)) => match self.effects.make_worktree(&root, name.as_deref()) {
                    Ok(made) => {
                        let text = worktree::created(&made.path, &made.branch);
                        let record = json!({
                            "worktreePath": made.path, "worktreeBranch": made.branch,
                            "message": text,
                        });
                        self.move_to(&made.path, &root, true);
                        self.started_in_worktree(made.entered(root));
                        (ToolResult::ran(&call.id, text, None), report(record))
                    }
                    Err(worktree::Unmade::NotARepository) => {
                        failed(worktree::NOT_A_REPOSITORY.to_owned())
                    }
                    Err(worktree::Unmade::Failed(detail)) => failed(detail),
                },
                Err(_) => failed("The input was checked before the call ran".into()),
            };
        }
        let (Some(input), Some(entered)) = (worktree::exit_input(&call.input), self.worktree())
        else {
            return failed(worktree::NOTHING_TO_EXIT.to_owned());
        };
        let branch = entered.branch.as_deref();
        let original = entered.original.display().to_string();
        let path = entered.path.display().to_string();
        if !input.remove {
            if let Err(error) = self.effects.unlock_worktree(&entered) {
                return failed(error);
            }
            let text = worktree::kept(&entered.path, branch, &entered.original);
            let record = json!({
                "action": "keep", "originalCwd": original, "worktreePath": path,
                "worktreeBranch": branch, "restoredCwd": original, "originalCwdMissing": false,
                "message": text,
            });
            self.move_out(&entered);
            return (ToolResult::ran(&call.id, text, None), report(record));
        }
        if !entered.owned() {
            return failed(worktree::not_owner(&entered.path, &entered.original));
        }
        let base = entered.made_from.as_deref().unwrap_or_default();
        let Some(discarded) = self.effects.worktree_changes(&entered.path, base) else {
            return failed(worktree::unverified(&entered.path));
        };
        let discard = input.discard
            && (self.judged().policy.mode == Mode::BypassPermissions
                || agreed == Some(&worktree::at_stake(discarded, branch)));
        if discarded.any() && !discard {
            return failed(worktree::unconfirmed(discarded, branch));
        }
        match self.effects.remove_worktree(&entered, discard) {
            // A branch git would not delete once the folder is gone is a removal all the same: the
            // reference counts the worktree as removed whatever its branch delete gave after one
            // more try, and answers as for any removal (chunk-nxp9v23a.js, `Ai`, `ht`;
            // chunk-706v46py.js, `Exited and removed`).
            Ok(()) | Err(worktree::RemovalError::Branch(_)) => {}
            // As in the reference, a removal that could not be done does not fail the call: the
            // Session goes back, the worktree stays and nothing is discarded. The reference
            // unlocks the worktree before it tries and does not lock it again, and its release
            // of the lock is no condition of the exit (chunk-nxp9v23a.js, `Ai`, `e4e`, `BSe`);
            // a lock another owner holds is not released here, as for `keep`.
            Err(worktree::RemovalError::Worktree(_)) => {
                let _ = self.effects.unlock_worktree(&entered);
                let text = worktree::not_removed(&entered.path, &entered.original);
                let record = json!({
                    "action": "remove", "originalCwd": original, "worktreePath": path,
                    "worktreeBranch": branch, "discardedFiles": 0, "discardedCommits": 0,
                    "restoredCwd": original, "originalCwdMissing": false, "message": text,
                });
                self.move_out(&entered);
                return (ToolResult::ran(&call.id, text, None), report(record));
            }
        }
        let text = worktree::removed(&entered.path, discarded, &entered.original);
        let record = json!({
            "action": "remove", "originalCwd": original, "worktreePath": path,
            "worktreeBranch": branch, "discardedFiles": discarded.files,
            "discardedCommits": discarded.commits, "restoredCwd": original,
            "originalCwdMissing": false, "message": text,
        });
        self.move_out(&entered);
        (ToolResult::ran(&call.id, text, None), report(record))
    }

    /// Why a sub-agent working in `cwd` does not switch into the worktree at `path`: from the main
    /// checkout there is no worktree to switch from, and from a worktree its writes stay there
    /// (fixtures/background/subagent-worktree-print.json, plain-child-switch, child-switch and
    /// plain-child-in-wt).
    fn child_switch(&self, cwd: &Path, path: &Path) -> String {
        match self.effects.find_worktree(cwd, cwd) {
            Some(_) => worktree::child_elsewhere(path, cwd),
            None => worktree::child_at_root(cwd),
        }
    }

    /// Moves the Session into the worktree `found`, which exists; a worktree the Session made
    /// and leaves for it loses its lock and stays on disk.
    fn enter(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        root: &Path,
        found: worktree::Found,
    ) -> (ToolResult, Report) {
        let left = self.worktree();
        if let Some(left) = &left {
            if let Err(error) = self.effects.unlock_worktree(left) {
                return (
                    ToolResult::ran(&call.id, &error, Some(true)),
                    Report::Worktree {
                        grant,
                        record: json!(format!("Error: {error}")),
                    },
                );
            }
        }
        let text = worktree::entered(&found.path, found.branch.as_deref());
        let record = json!({
            "worktreePath": found.path, "worktreeBranch": found.branch, "message": text,
        });
        self.move_to(&found.path, root, left.is_none());
        self.judged().worktree = Some(worktree::Session {
            original: left.map_or_else(|| root.to_path_buf(), |left| left.original),
            path: found.path,
            branch: found.branch,
            repository: found.repository,
            lock: None,
            made_from: None,
        });
        (
            ToolResult::ran(&call.id, text, None),
            Report::Worktree { grant, record },
        )
    }

    /// Makes `to` the Session's working directory in place of `from`, and notes the environment
    /// update for the next request.
    fn move_to(&mut self, to: &Path, from: &Path, first: bool) {
        self.set_root(to);
        self.moved = Some(worktree::moved_in(to, from, first));
    }

    /// Brings the Session back from the worktree it was in.
    fn move_out(&mut self, entered: &worktree::Session) {
        self.set_root(&entered.original);
        self.judged().worktree = None;
        self.moved = Some(worktree::moved_out(&entered.original, &entered.path));
    }

    fn set_root(&mut self, dir: &Path) {
        let mut judged = self.judged();
        match judged.places.working.first_mut() {
            Some(root) => *root = dir.to_path_buf(),
            None => judged.places.working.push(dir.to_path_buf()),
        }
    }

    /// The environment update the last worktree call asks the next request to carry, once.
    pub(super) fn take_moved(&mut self) -> Option<String> {
        self.moved.take()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{call, places, reply_for, Memory};
    use super::*;
    use crate::domain::action::Outcome;

    /// The Session left its worktree, but its background job still names it, so `rm` would remove
    /// it: the call's result says so. The job is that of the Session it was launched for, also once
    /// /clear began another conversation.
    #[test]
    fn a_move_the_background_job_does_not_record_is_said() {
        let mut memory = Memory::default();
        memory.unrecorded = Some("Access is denied.".into());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.session = Some(("cleared".into(), PathBuf::new()));
        let original = actions.cwd();
        let path = original.join(".ryuzi/worktrees/test");
        actions.set_root(&path);
        actions.started_in_worktree(worktree::Session {
            repository: original.clone(),
            original: original.clone(),
            path,
            branch: Some("worktree-test".into()),
            lock: Some("lock".into()),
            made_from: Some("base".into()),
        });
        actions.run_in_background(("0c12c12c".into(), "launched".into()), true, None);
        let keep = call("exit", "ExitWorktree", r#"{"action":"keep"}"#);
        let (result, _) = actions.run_worktree(&keep, Grant::Workspace);
        assert_eq!(actions.cwd(), original);
        assert!(
            result.content.contains("0c12c12c")
                && result.content.contains("Access is denied. launched"),
            "{result:?}"
        );
    }

    /// A background Session that goes back to a worktree writes there and not in the shared
    /// checkout, also when its job names no worktree, and one that leaves it for another
    /// conversation is no longer held to it.
    #[test]
    fn a_resumed_background_session_is_held_to_the_worktree_it_goes_back_to() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let launch = actions.cwd();
        actions.run_in_background(("0c12c12c".into(), "launched".into()), false, None);
        let closed = |actions: &Actions<&mut Memory>, file: &Path| {
            let judged = actions.judged();
            actions.closed_to_write(&judged, file).is_some()
        };
        let trees = ["first", "second"].map(|name| launch.join(".ryuzi/worktrees").join(name));
        for path in &trees {
            actions.resume_in_worktree(worktree::Session {
                repository: launch.clone(),
                original: launch.clone(),
                path: path.clone(),
                branch: None,
                lock: None,
                made_from: None,
            });
            assert!(closed(&actions, &launch.join("a.txt")));
            assert!(!closed(&actions, &path.join("a.txt")));
        }
        actions.restore_permissions(Policy::default(), places(), Default::default());
        assert!(!closed(&actions, &launch.join("a.txt")));
    }

    /// Memory cannot inspect a Git worktree. An unknown status is not a clean checkout.
    #[test]
    fn exit_worktree_requires_a_verified_status() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let original = actions.cwd();
        let path = original.join(".ryuzi/worktrees/test");
        actions.set_root(&path);
        actions.started_in_worktree(worktree::Session {
            repository: original.clone(),
            original,
            path: path.clone(),
            branch: Some("worktree-test".into()),
            lock: Some("lock".into()),
            made_from: Some("base".into()),
        });
        let remove = call("exit", "ExitWorktree", r#"{"action":"remove"}"#);
        let check = actions.check(&remove);
        assert!(
            matches!(&check, Check::Refuse(result, Report::Refused)
            if result.content.contains("Could not verify worktree state")),
            "{check:?}"
        );
        let (result, _) = actions.run_worktree(&remove, Grant::Workspace);
        assert!(
            result.content.contains("Could not verify worktree state"),
            "{result:?}"
        );
        assert_eq!(actions.cwd(), path);
    }

    /// The Session's own worktree, as EnterWorktree made it, with the Session working in it.
    fn entered_worktree(actions: &mut Actions<&mut Memory>) -> worktree::Session {
        let original = actions.cwd();
        let path = original.join(".ryuzi/worktrees/test");
        actions.set_root(&path);
        let entered = worktree::Session {
            repository: original.clone(),
            original,
            path,
            branch: Some("worktree-test".into()),
            lock: Some("lock".into()),
            made_from: Some("base".into()),
        };
        actions.started_in_worktree(entered.clone());
        entered
    }

    /// The reference's removal that returns false (chunk-706v46py.js, `could not remove it`): git
    /// refuses, and the call still succeeds. The Session is back in its original directory and no
    /// longer in a worktree, the worktree stays with nothing discarded, and its lock is released
    /// as for `keep`.
    #[test]
    fn a_worktree_git_will_not_remove_is_kept_and_the_session_leaves_it() {
        let mut memory = Memory::default();
        memory.tree_changes.set(Some(worktree::Changes::default()));
        memory.removal_refused = Some(worktree::RemovalError::Worktree(
            "fatal: cannot remove a locked working tree".into(),
        ));
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let entered = entered_worktree(&mut actions);
        let remove = call("exit", "ExitWorktree", r#"{"action":"remove"}"#);
        let (result, report) = actions.run_worktree(&remove, Grant::Workspace);

        let text = format!(
            "Exited worktree but could not remove it. It is kept at \u{201c}{}\u{201d}. Session \
             is now back in \u{201c}{}\u{201d}.",
            entered.path.display(),
            entered.original.display()
        );
        assert_eq!(result.content, text);
        assert_eq!(result.outcome, Outcome::Ran(None));
        let Report::Worktree { record, .. } = report else {
            panic!("{report:?}");
        };
        assert_eq!(
            record,
            json!({
                "action": "remove",
                "originalCwd": entered.original.display().to_string(),
                "worktreePath": entered.path.display().to_string(),
                "worktreeBranch": "worktree-test",
                "discardedFiles": 0,
                "discardedCommits": 0,
                "restoredCwd": entered.original.display().to_string(),
                "originalCwdMissing": false,
                "message": text,
            })
        );
        assert_eq!(actions.cwd(), entered.original);
        assert!(actions.worktree().is_none());
        assert_eq!(
            actions.take_moved(),
            Some(worktree::moved_out(&entered.original, &entered.path))
        );
        assert_eq!(memory.unlocked, [entered.path]);
    }

    /// The reference does not look at the outcome of the unlock before a removal (chunk-nxp9v23a.js,
    /// `e4e`, `BSe`): a lock that cannot be released does not hold the Session in the worktree.
    #[test]
    fn a_lock_that_will_not_release_does_not_hold_the_session_in() {
        let mut memory = Memory::default();
        memory.tree_changes.set(Some(worktree::Changes::default()));
        memory.unlock_refused = Some("Access is denied.".into());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let entered = entered_worktree(&mut actions);
        let remove = call("exit", "ExitWorktree", r#"{"action":"remove"}"#);
        let (result, _) = actions.run_worktree(&remove, Grant::Workspace);

        assert_eq!(result.outcome, Outcome::Ran(None));
        assert!(
            result
                .content
                .starts_with("Exited worktree but could not remove it."),
            "{result:?}"
        );
        assert_eq!(actions.cwd(), entered.original);
        assert!(actions.worktree().is_none());
    }

    /// resume-away: a Session picked with /resume works in the folder of the launch. The worktree
    /// the one before it entered is not its own, and no request of it names that move. With -w
    /// the folder of the launch is the worktree, which stays the shell's.
    #[test]
    fn a_picked_session_keeps_the_worktree_of_the_launch_alone() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let entered = entered_worktree(&mut actions);
        actions.moved = Some(worktree::moved_in(&entered.path, &entered.original, true));
        actions.restore_permissions(Policy::default(), places(), Default::default());
        assert_eq!(actions.cwd(), entered.original);
        assert_eq!(actions.worktree(), None);
        assert_eq!(actions.take_moved(), None);

        let launched = entered;
        actions.started_in_worktree(launched.clone());
        let mut there = places();
        there.working[0] = launched.path.clone();
        actions.restore_permissions(Policy::default(), there, Default::default());
        assert_eq!(actions.worktree(), Some(launched));
    }

    /// worktree-shell-120x40.json, deferredTools and tools: the shell offers both, as print mode
    /// does.
    #[test]
    fn the_shell_is_offered_both_worktree_tools() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        let announced = actions.judged().announcement().unwrap();
        for name in [ENTER.name, EXIT.name] {
            assert!(announced.lines().any(|line| line == name), "{announced}");
        }
        let enter = call("enter", ENTER.name, r#"{"name":"c12wt"}"#);
        let check = actions.check(&enter);
        assert!(matches!(check, Check::Run(Grant::Workspace)), "{check:?}");
    }

    /// Runs the call `called` in a turn whose permission question gets Yes, after `meanwhile`
    /// changed what the call finds. Gives the call's result and the question's text.
    fn approved(
        actions: &mut Actions<&mut Memory>,
        called: ToolUse,
        meanwhile: impl Fn(),
    ) -> (String, Option<String>) {
        let mut replies = vec![
            reply_for("m", vec![Content::Text("Done.".into())], "end_turn"),
            reply_for("m", vec![Content::ToolUse(called)], "tool_use"),
        ];
        let mut asked = None;
        let turn = run_turn(
            actions,
            &[Message::User("Go.".into())],
            &mut |_| Ok(replies.pop().unwrap()),
            &mut |_, inquiry| {
                let Inquiry::Permission(question) = inquiry else {
                    panic!("no permission question");
                };
                let Ask::Worktree(text) = &question.ask else {
                    panic!("{question:?}");
                };
                asked = Some(text.clone());
                meanwhile();
                Answer::Yes
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
        )
        .unwrap();
        let Message::UserBlocks(blocks) = &turn.messages[1] else {
            panic!("{:?}", turn.messages);
        };
        let Content::ToolResult(result) = &blocks[0] else {
            panic!("{blocks:?}");
        };
        (result.content.clone(), asked)
    }

    const DISCARD: &str = r#"{"action":"remove","discard_changes":true}"#;

    /// worktree-shell-120x40.json, rows: a person's Yes to "Worktree has 1 uncommitted file" lets
    /// the call discard that work.
    #[test]
    fn a_persons_yes_discards_the_work_the_question_named() {
        let mut memory = Memory::default();
        memory.tree_changes.set(Some(worktree::Changes {
            files: 1,
            commits: 0,
        }));
        memory.removes = true;
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        let entered = entered_worktree(&mut actions);
        let (result, asked) = approved(&mut actions, call("exit", EXIT.name, DISCARD), || {});
        assert_eq!(
            asked.as_deref(),
            Some("Worktree has 1 uncommitted file. Removing will discard this work permanently.")
        );
        assert!(
            result.starts_with("Exited and removed worktree at ")
                && result.contains("Discarded 1 uncommitted file."),
            "{result}"
        );
        assert_eq!(actions.cwd(), entered.original);
        assert_eq!(memory.removed, [(entered.path, true)]);
    }

    /// The Yes was to the work the question named. Work that came after it is not discarded.
    #[test]
    fn a_yes_does_not_reach_work_the_question_did_not_name() {
        let mut memory = Memory::default();
        let changes = memory.tree_changes.clone();
        changes.set(Some(worktree::Changes {
            files: 1,
            commits: 0,
        }));
        memory.removes = true;
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        let entered = entered_worktree(&mut actions);
        let (result, _) = approved(&mut actions, call("exit", EXIT.name, DISCARD), || {
            changes.set(Some(worktree::Changes {
                files: 1,
                commits: 1,
            }));
        });
        assert!(
            result.starts_with("Worktree has 1 uncommitted file and 1 commit on "),
            "{result}"
        );
        assert_eq!(actions.cwd(), entered.path);
        assert!(memory.removed.is_empty(), "{:?}", memory.removed);
    }

    /// The worktree `path` outside `.ryuzi/worktrees` of the repository `repository`.
    fn found(path: &Path, repository: &Path) -> worktree::Found {
        worktree::Found {
            path: path.to_path_buf(),
            branch: Some("far".into()),
            repository: repository.to_path_buf(),
            managed: false,
            current: false,
            held: None,
        }
    }

    /// worktree-shell-120x40.json, path-registered and path-outside: after Yes the Session moves
    /// into a registered worktree outside `.ryuzi/worktrees`, and a folder that is none is
    /// refused.
    #[test]
    fn a_persons_yes_enters_a_registered_worktree_outside_the_managed_folder() {
        for registered in [true, false] {
            let mut memory = Memory::default();
            let original = places().root().unwrap().to_path_buf();
            let far = original.parent().unwrap().join("far");
            memory.found = registered.then(|| found(&far, &original));
            let mut actions = Actions::new(Policy::default(), places(), &mut memory)
                .for_client(ClientCapabilities::all(), Entrypoint::Shell);
            let input = json!({"path": far}).to_string();
            let (result, asked) = approved(&mut actions, call("enter", ENTER.name, &input), || {});
            assert_eq!(asked, Some(worktree::question(&far)));
            if registered {
                assert!(result.starts_with("Entered worktree at "), "{result}");
                assert_eq!(actions.cwd(), far);
            } else {
                assert_eq!(
                    result,
                    format!(
                        "Cannot enter worktree: {} is not a registered worktree of {root}. Run \
                         'git -C {root} worktree list' to see registered worktrees.",
                        far.display(),
                        root = original.display()
                    )
                );
                assert_eq!(actions.cwd(), original);
            }
        }
    }

    /// worktree-shell-120x40.json, path-self, path-locked, path-registered-in and path-main: a
    /// refused move, also one the person agreed to, leaves the Session the worktree it made, which
    /// the shell asks about at its end.
    #[test]
    fn a_refused_move_leaves_the_session_its_own_worktree() {
        let original = places().root().unwrap().to_path_buf();
        let trees = original.join(".ryuzi").join("worktrees");
        let (own, other) = (trees.join("test"), trees.join("other"));
        let far = original.parent().unwrap().join("far");
        let managed = |path: &Path| worktree::Found {
            managed: true,
            ..found(path, &original)
        };
        for (path, found, asks, why) in [
            (
                &own,
                Some(worktree::Found {
                    current: true,
                    ..managed(&own)
                }),
                false,
                "is the current working directory.".to_owned(),
            ),
            (
                &other,
                Some(worktree::Found {
                    held: Some("ryuzi session other (pid 7)".into()),
                    ..managed(&other)
                }),
                false,
                "belongs to another running Ryuzi session (locked: \u{201c}ryuzi session other \
                 (pid 7)\u{201d}). Wait for that session to finish or choose a different worktree."
                    .to_owned(),
            ),
            (
                &far,
                Some(found(&far, &original)),
                true,
                format!(
                    "is not under {}. Switching from this session is limited to worktrees managed \
                     by Ryuzi (created under .ryuzi/worktrees/ of this repository).",
                    trees.display()
                ),
            ),
            (
                &original,
                None,
                true,
                "is the main working tree, not a linked worktree.".to_owned(),
            ),
        ] {
            let mut memory = Memory::default();
            memory.found = found;
            let mut actions = Actions::new(Policy::default(), places(), &mut memory)
                .for_client(ClientCapabilities::all(), Entrypoint::Shell);
            let entered = entered_worktree(&mut actions);
            let input = json!({"path": path}).to_string();
            let (result, asked) = approved(&mut actions, call("enter", ENTER.name, &input), || {});
            assert_eq!(actions.cwd(), entered.path, "{result}");
            assert_eq!(actions.worktree(), Some(entered), "{result}");
            let text = format!("Cannot enter worktree: {} {why}", path.display());
            assert_eq!(result, text);
            assert_eq!(asked, asks.then(|| worktree::question(path)));
            assert!(memory.unlocked.is_empty(), "{:?}", memory.unlocked);
        }
    }

    /// A sub-agent stays where it works, and so does the Session it works for, whose worktree
    /// keeps its lock: the person's Yes to the sub-agent's question changes nothing.
    #[test]
    fn a_persons_yes_does_not_move_a_sub_agent() {
        let mut memory = Memory::default();
        let original = places().root().unwrap().to_path_buf();
        let far = original.parent().unwrap().join("far");
        memory.found = Some(found(&far, &original));
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        let entered = entered_worktree(&mut actions);
        actions.judged().agents = agent::Scope::Child(vec![ENTER.name]);
        let input = json!({"path": far}).to_string();
        let (result, asked) = approved(&mut actions, call("enter", ENTER.name, &input), || {});
        assert_eq!(asked, Some(worktree::question(&far)));
        assert!(!result.starts_with("Entered worktree at "), "{result}");
        assert_eq!(actions.cwd(), entered.path);
        assert_eq!(actions.worktree(), Some(entered));
        assert!(memory.unlocked.is_empty(), "{:?}", memory.unlocked);
    }

    /// The reference counts a worktree as removed once git has removed it, whether or not its
    /// branch could then be deleted: `Ai` tries the branch once more, ignores what that gives and
    /// answers true (chunk-nxp9v23a.js, `Ai`, `ht`), so ExitWorktree answers with the text of a
    /// removal that went through, and not as an error. The branch stays; nothing else of the
    /// worktree does.
    #[test]
    fn a_branch_git_will_not_delete_does_not_fail_the_removal() {
        let mut memory = Memory::default();
        memory.tree_changes.set(Some(worktree::Changes::default()));
        memory.removal_refused = Some(worktree::RemovalError::Branch(
            "Removed the worktree but could not delete branch worktree-test: busy".into(),
        ));
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let entered = entered_worktree(&mut actions);
        let remove = call("exit", "ExitWorktree", r#"{"action":"remove"}"#);
        let (result, report) = actions.run_worktree(&remove, Grant::Workspace);

        let text = worktree::removed(
            &entered.path,
            worktree::Changes::default(),
            &entered.original,
        );
        assert_eq!(result.content, text);
        assert_eq!(result.outcome, Outcome::Ran(None));
        let Report::Worktree { record, .. } = report else {
            panic!("{report:?}");
        };
        assert_eq!(
            record,
            json!({
                "action": "remove",
                "originalCwd": entered.original.display().to_string(),
                "worktreePath": entered.path.display().to_string(),
                "worktreeBranch": "worktree-test",
                "discardedFiles": 0,
                "discardedCommits": 0,
                "restoredCwd": entered.original.display().to_string(),
                "originalCwdMissing": false,
                "message": text,
            })
        );
        assert_eq!(actions.cwd(), entered.original);
        assert!(actions.worktree().is_none());
        assert_eq!(
            actions.take_moved(),
            Some(worktree::moved_out(&entered.original, &entered.path))
        );
        assert!(memory.unlocked.is_empty(), "the worktree is gone");
    }
}
