//! Tool permission decisions, validation, and proposed file changes.

use super::*;

/// What running a Write or an Edit makes of its file: the change, and the note its result ends
/// with; or nothing written, with the text the call fails with.
pub(super) enum Applying {
    Make(Change, &'static str),
    Stale(String),
}

/// What a Read or an Edit of a file that does not exist fails with, before the working directory
/// and a full stop (fixtures/context/read-tool-results-print.json).
pub const MISSING_FILE: &str = "File does not exist. Note: your current working directory is";

/// The input check an Edit whose old_string equals its new_string fails, before anything else
/// about its file is looked at (fixtures/authorization/edit-write-remaining-print.json).
pub(super) const NO_CHANGE: &str =
    "No changes to make: old_string and new_string are exactly the same.";

/// Whether the Edit `call` changes nothing: its old_string equals its new_string.
fn unchanged(call: &ToolUse) -> bool {
    call.text("old_string").unwrap_or_default() == call.text("new_string").unwrap_or_default()
}

/// Edit checks the literal suffix, unlike Read. An empty old_string requests creation
/// (fixtures/authorization/notebook-edit-write-tools-print.json, chunk-pxyy77ek.js).
fn check_edit_path(path: &Path, old: &str) -> Result<(), String> {
    if !old.is_empty() && path.to_string_lossy().ends_with(".ipynb") {
        return Err("File is a Jupyter Notebook. Use the NotebookEdit to edit this file.".into());
    }
    Ok(())
}

/// The input check an Edit fails whose old_string the file holds `count` times without
/// replace_all (fixtures/authorization/write-over-and-edit-failures-print.json).
pub(super) fn many_matches(count: usize, old: &str) -> String {
    format!(
        "Found {count} matches of the string to replace, but replace_all is false. To replace \
         all occurrences, set replace_all to true. To replace only one occurrence, please \
         provide more context to uniquely identify the instance.\nString: {old}"
    )
}

/// Before the prompt, a Write or an Edit that no longer applies fails this input check. An
/// Edit that still applies carries [`MODIFIED`] instead (measured on 2026-12-14, cases
/// changed-write, changed-edit-gone and changed-edit).
pub(super) const CHANGED_SINCE_READ: &str =
    "File has been modified since read, either by the user or by a \
                                  linter. Read it again before attempting to write it.";

/// The result of a Write whose file changed on disk while its prompt was open, and of an Edit of
/// a file the Session read whose old_string is gone since, which write nothing (the comparator at
/// 120x40, evidence ff0687ae-07e4-4d0a-95fc-ca48abef8fc2, cases stale-write and stale-edit-read).
pub(super) const STALE: &str =
    "File content has changed since it was last read. This commonly happens when a \
                     linter or formatter run via Bash rewrites the file. Call Read on this file to \
                     refresh, then retry the edit.";

/// The result of an Edit of a file the Session never read whose old_string is gone since its
/// prompt opened (evidence ff0687ae-07e4-4d0a-95fc-ca48abef8fc2, case stale-edit).
const NOT_APPLIED: &str = "String not found in file. Failed to apply edit.";

/// The input check a Write or an Edit of an existing file the Session never read fails where the
/// Session may not read that file without asking (fixtures/settings/add-dir-120x40-and-print.json,
/// print-accept-edits-not-added, its Edit).
pub const NOT_READ: &str = "File has not been read yet. Read it first before writing to it.";

/// The first input check of a NotebookEdit: a path whose extension is not exactly '.ipynb', a
/// folder, a missing file and an empty path among them
/// (fixtures/authorization/notebook-edit-more-print.json, paths).
pub(super) const NOT_A_NOTEBOOK_PATH: &str =
    "File must be a Jupyter notebook (.ipynb file). For editing \
                                   other file types, use the FileEdit tool.";

/// What a Read of a notebook with no cells returns
/// (fixtures/authorization/notebook-edit-more-print.json, read-valid, nocells.ipynb).
pub(super) const NO_CELLS: &str = "(Read completed with no output)";

/// The note a Write's result, and an Edit's of a file fully in context, ends with
/// (fixtures/authorization/write-over-and-edit-failures-print.json).
pub(super) const CURRENT: &str =
    " (file state is current in your context — no need to Read it back)";

/// The note an Edit's result ends with when the file the Session read changed before its prompt
/// (measured on 2026-12-14, case changed-edit) or while it was open (evidence
/// ff0687ae-07e4-4d0a-95fc-ca48abef8fc2, case stale-edit-read-kept).
pub(super) const MODIFIED: &str =
    " (note: the file had been modified on disk since you last read it — the \
                        edit applied cleanly, but the file contains other changes not in your \
                        context. Read it before edits that depend on surrounding content.)";

/// Whether `word` is a plain command or subcommand word (neither a flag nor a path, URL, quote,
/// assignment or wildcard) eligible for the measured two-word Bash prefix rule.
fn plain_prefix_word(word: &str) -> bool {
    !word.is_empty()
        && !word.starts_with('-')
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// The rule a prompt's second choice saves for a command without a path target: its first word
/// with a wildcard (`Bash(ping *)`, fixtures/authorization/bash-repeat-approval-120x40.json), or
/// its first two words when a single command begins with two plain words separated by a space
/// (`Bash({w1} {w2} *)`, fixtures/authorization/prompt-choice-wrap-120x40-80x24.json; comparator
/// `d9s`/`eMr`/`tMr` in `chunk-apeq4vjx.js`). The words are the command's after the assignments it
/// begins with, which the rule keeps before them as written, so that it allows no other command
/// behind them; assignments with no command after them get none (comparator `ipe`,
/// option-label-urls-120x40.json, permission_plain). Behind a wrapper whose command the
/// comparator reads, the rule keeps the wrapper's words and then that command's own
/// ([`wrapped_prefix`]). A rule that would end in a wrapper's own words gets none, since it would
/// allow any command after them, and so does a command whose text hides what it does, since the
/// rule would not allow it.
fn lasting_rule(part: &str, single_command: bool) -> Option<Rule> {
    if permission::hidden(part) {
        return None;
    }
    let prefix = offered_prefix(part, single_command, 0)?;
    if permission::ends_in_wrapper(&prefix) {
        return None;
    }
    Some(Rule {
        tool: "Bash".to_owned(),
        content: Some(format!("{prefix} *")),
    })
}

/// The words a rule offered for `command` begins with, `depth` wrappers inside the asked command
/// (comparator `ipe`): the assignments it begins with as written, then the words of a wrapper the
/// comparator reads or else the command's own prefix. None without a command, or past the third
/// wrapper, where `ipe` gives no prefix.
fn offered_prefix(command: &str, single_command: bool, depth: usize) -> Option<String> {
    if depth > 2 {
        return None;
    }
    let (assignments, command) = permission::leading_assignments(command.trim_start());
    let words = words_at(command);
    let &(_, first) = words.first()?;
    let prefix = match first {
        "nice" | "timeout" | "time" | "nohup" | "srun" => {
            wrapped_prefix(command, &words, single_command, depth)?
        }
        _ => own_prefix(command, first, single_command),
    };
    Some(format!("{assignments}{prefix}"))
}

/// The blank-separated words of `text`, each with the offset it starts at.
fn words_at(text: &str) -> Vec<(usize, &str)> {
    let mut words = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(at),
            (true, Some(from)) => {
                words.push((from, &text[from..at]));
                start = None;
            }
            _ => {}
        }
    }
    words
}

/// A command's own prefix: its first word, or its first two when a single command begins with
/// two plain words separated by a space.
fn own_prefix(command: &str, first: &str, single_command: bool) -> String {
    if single_command && plain_prefix_word(first) {
        if let Some(after_first) = command
            .strip_prefix(first)
            .and_then(|rest| rest.strip_prefix(' '))
        {
            if let Some(second) = after_first.split_whitespace().next() {
                if plain_prefix_word(second)
                    && after_first
                        .strip_prefix(second)
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
                {
                    return format!("{first} {second}");
                }
            }
        }
    }
    first.to_owned()
}

/// The words the comparator offers for a wrapper and the command it runs (chunk-apeq4vjx.js
/// `rMr`). For `timeout`, `time`, `nohup` and `srun`, whose built-in specs (`J_n`) have a command
/// argument, these are the words before that argument as written and then the command's own. For
/// `nice` (`nMr`), they are `nice` and the own words of the first word that is not an option, a
/// number or an assignment, with the words skipped left out as `rMr` leaves them. None where `rMr`
/// finds no command, and where an option or assignment comes before the command argument:
/// `rMr` counts those words by position and would take a wrong word for the command.
fn wrapped_prefix(
    command: &str,
    words: &[(usize, &str)],
    single_command: bool,
    depth: usize,
) -> Option<String> {
    let (wrapper, args) = (words[0].1, &words[1..]);
    let inner = |at: usize| offered_prefix(&command[at..], single_command, depth + 1);
    // F_n in chunk-apeq4vjx.js.
    let assignment = |word: &str| {
        word.split_once('=').is_some_and(|(name, _)| {
            name.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
                && name.bytes().all(|b| b == b'_' || b.is_ascii_alphanumeric())
        })
    };
    if wrapper == "nice" {
        let (skipped, &(at, _)) = args.iter().enumerate().find(|(_, (_, word))| {
            !word.starts_with('-') && !word.bytes().all(|b| b.is_ascii_digit()) && !assignment(word)
        })?;
        let inner = inner(at)?;
        return Some(if skipped == 0 {
            format!("{}{inner}", &command[..at])
        } else {
            format!("{wrapper} {inner}")
        });
    }
    let position = usize::from(wrapper == "timeout");
    let &(at, _) = args.get(position)?;
    let moved = args[..=position]
        .iter()
        .any(|(_, word)| word.starts_with('-'))
        || args[..position].iter().any(|(_, word)| assignment(word));
    if moved {
        return None;
    }
    Some(format!("{}{}", &command[..at], inner(at)?))
}

/// The first input member `call` carries that its tool's schema in [`TOOLS`] does not name, for
/// the tool whose refusal of an unexpected parameter is recorded: Grep (`-c` beside output_mode
/// content, fixtures/context/grep-context-and-aliases-print.json, grep-alias-pairs). Other tools
/// have no recorded refusal and are not checked; NotebookEdit keeps its general text by the
/// notebook recording's identity note.
fn unexpected_parameter(call: &ToolUse) -> Option<String> {
    if call.name != "Grep" {
        return None;
    }
    let tool = TOOLS.iter().find(|tool| tool.name == call.name)?;
    let Ok(Value::Object(schema)) = serde_json::from_str::<Value>(tool.schema) else {
        return None;
    };
    let Some(Value::Object(properties)) = schema.get("properties") else {
        return None;
    };
    call.input
        .keys()
        .find(|key| !properties.contains_key(key.as_str()))
        .cloned()
}

/// `run_in_background` when a Bash call names it while RYUZI_DISABLE_BACKGROUND_TASKS has taken
/// it out of Bash's offer: the call is refused as one with an unexpected parameter
/// (fixtures/background/bg-switch-disable-print.json, disable).
fn unoffered_background(call: &ToolUse, judged: &Judgement) -> Option<String> {
    let named = call.name == "Bash" && call.input.contains_key("run_in_background");
    (named && judged.no_background).then(|| "run_in_background".to_owned())
}

/// The edit a NotebookEdit call asks for, or none for an input the comparator's schema refuses:
/// notebook_path and new_source must be strings, cell_id a string when given, cell_type 'code' or
/// 'markdown', edit_mode 'replace', 'insert' or 'delete', and no other member is taken
/// (fixtures/authorization/notebook-edit-more-print.json, expected.schema).
pub(super) fn notebook_edit(call: &ToolUse) -> Option<notebook::Edit<'_>> {
    const MEMBERS: [&str; 5] = [
        "notebook_path",
        "cell_id",
        "new_source",
        "cell_type",
        "edit_mode",
    ];
    let input = &call.input;
    if input.keys().any(|key| !MEMBERS.contains(&key.as_str())) {
        return None;
    }
    let optional = |key| match input.get(key) {
        None => Some(None),
        Some(value) => value.as_str().map(Some),
    };
    call.file_path()?;
    let operation = match optional("edit_mode")? {
        None | Some("replace") => Operation::Replace,
        Some("insert") => Operation::Insert,
        Some("delete") => Operation::Delete,
        Some(_) => return None,
    };
    let cell_type = optional("cell_type")?;
    if !matches!(cell_type, None | Some("code" | "markdown")) {
        return None;
    }
    Some(notebook::Edit {
        operation,
        cell_id: optional("cell_id")?.unwrap_or_default(),
        cell_type,
        new_source: call.text("new_source")?,
    })
}

/// The longest folder a prompt's folder choice names; a longer one gives the command's rule
/// instead (fixtures/authorization/prompt-choice-wrap-120x40-80x24.json, lengthRules.folderCap).
const FOLDER_CHOICE_CAP: usize = 160;

impl<E: Effects> Actions<E> {
    /// The change the Write or Edit `call` proposes to the file at `path`, read only once
    /// [`Actions::check`] found no deny rule for it. A Write over an existing file the Session
    /// never read is refused with [`NOT_READ`] for notebooks or if Read would ask. An Edit's input
    /// checks look at the file, each refused with the comparator's text: old_string equal to
    /// new_string, before the file is read; a file that does not exist, with the Read tool's text
    /// (fixtures/context/read-tool-results-print.json), unless old_string is empty, which makes
    /// the file; an empty old_string over a file that holds more than whitespace (these two
    /// measured outside any fixture, evidence 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4); a file the
    /// Session never read and may not read without asking, as for a Write. A change since Read
    /// takes precedence over a missing or ambiguous old_string (see [`CHANGED_SINCE_READ`]).
    /// Otherwise the Edit reports the missing string or the match count. None for an Edit of a
    /// file that exists but cannot be read, whose run then fails. NotebookEdit always needs a
    /// prior Read and checks for a change before parsing or looking up the cell
    /// (fixtures/authorization/notebook-edit-print.json, expected.rule); before those it checks
    /// the path's extension and that an insert names a cell type, and a file gone since its Read
    /// fails as the comparator's check of its time does
    /// (fixtures/authorization/notebook-edit-more-print.json, expected.inputChecks).
    fn propose(&mut self, call: &ToolUse, path: &Path) -> Result<Option<Change>, String> {
        let change = |before, after| Change {
            path: path.to_path_buf(),
            before,
            after,
            cell: None,
        };
        if call.name == "NotebookEdit" {
            let edit = notebook_edit(call).ok_or("Invalid notebook edit")?;
            if path
                .extension()
                .is_none_or(|extension| extension != "ipynb")
            {
                return Err(NOT_A_NOTEBOOK_PATH.into());
            }
            if edit.operation == Operation::Insert && edit.cell_type.is_none() {
                return Err("Cell type is required when using edit_mode=insert.".into());
            }
            if !self.was_read(path) {
                return Err(NOT_READ.into());
            }
            let bytes = self
                .effects
                .read(path)
                .map_err(|error| match error.kind() {
                    io::ErrorKind::NotFound => format!(
                    "Error calling tool (NotebookEdit): ENOENT: no such file or directory, stat \
                     '{}'",
                    path.display()
                ),
                    _ => error.to_string(),
                })?;
            if self.read.changed(path, &bytes) {
                return Err(CHANGED_SINCE_READ.into());
            }
            let mut id = String::new();
            if edit.operation == Operation::Insert {
                use ring::rand::{SecureRandom, SystemRandom};
                let mut random = [0; 4];
                SystemRandom::new()
                    .fill(&mut random)
                    .map_err(|_| "Cannot generate cell ID")?;
                id = format!("{:08x}", u32::from_be_bytes(random));
            }
            let (after, cell) = notebook::edit(&bytes, &edit, &id)?;
            return Ok(Some(Change {
                cell: Some(Box::new(cell)),
                ..change(Some(bytes), after)
            }));
        }
        if call.name == "Write" {
            if self.effects.exists(path) && self.unread_refused(&call.name, path) {
                return Err(NOT_READ.into());
            }
            let before = self.bytes(path);
            if before
                .as_deref()
                .is_some_and(|bytes| self.read.changed(path, bytes))
            {
                return Err(CHANGED_SINCE_READ.into());
            }
            let content = call.text("content").unwrap_or_default();
            return Ok(Some(change(before, content.as_bytes().to_vec())));
        }
        if unchanged(call) {
            return Err(NO_CHANGE.into());
        }
        let old = call.text("old_string").unwrap_or_default();
        let new = call.text("new_string").unwrap_or_default();
        if !self.effects.exists(path) {
            return match old.is_empty() {
                true => Ok(Some(change(None, new.as_bytes().to_vec()))),
                false => Err(format!("{MISSING_FILE} {}.", self.cwd().display())),
            };
        }
        check_edit_path(path, old)?;
        // The edit works on the file's bytes, so that bytes that are not UTF-8 elsewhere in it
        // are kept as they are.
        let Ok(bytes) = self.effects.read(path) else {
            return Ok(None);
        };
        let text = EditText::of(&bytes);
        if old.is_empty() {
            return match String::from_utf8_lossy(&bytes).trim().is_empty() {
                true => Ok(Some(change(
                    Some(bytes),
                    text.saved(new.as_bytes().to_vec()),
                ))),
                false => Err("Cannot create new file - file already exists.".into()),
            };
        }
        if self.unread_refused(&call.name, path) {
            return Err(NOT_READ.into());
        }
        let all = call
            .input
            .get("replace_all")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let count = text.occurrences(old);
        // Recovery requires an unambiguous match (or replace_all) and permission to read
        // without asking (static reading of the comparator's bundle, chunk-apeq4vjx.js).
        let applies = count == 1 || (all && count > 1);
        if self.read.changed(path, &bytes) && (!applies || !self.can_read(path)) {
            return Err(CHANGED_SINCE_READ.into());
        }
        if !applies {
            return Err(match count {
                0 => format!("String to replace not found in file.\nString: {old}"),
                many => many_matches(many, old),
            });
        }
        Ok(Some(change(Some(bytes), text.replaced(old, new))))
    }

    /// What running the Write or Edit `call` makes of the file at `path`: the change its check
    /// proposed, or one proposed now (an input check's text when it fails), as it stands against
    /// the file now, as the comparator applies it (the clearance stale-and-unknown.json,
    /// evidence ff0687ae-07e4-4d0a-95fc-ca48abef8fc2). A Write is judged against the Session's
    /// read of its file, not against its proposal: one whose file the Session read and which no
    /// longer holds the bytes its change was proposed from writes nothing (case stale-write); one
    /// whose file the Session never read writes its content over what the file holds now, its
    /// rows the diff against that (evidence d9f504d6-edd5-4b44-b7e2-e21ae4159e55 and
    /// 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc, case stale-write-new: the file was made while the
    /// Create prompt was open), unless it may not
    /// read that file without asking (static reading). An Edit whose file changed is made again
    /// on what the file holds now: where its old_string is gone nothing is written, and where it
    /// is still there the edit is made, its result noting, for a file the Session read, that the
    /// file holds other changes. Where it is there more than once without replace_all nothing is
    /// written: a file the Session never read fails with the input check's text (evidence
    /// d9f504d6-edd5-4b44-b7e2-e21ae4159e55, case stale-edit-many), one it read with the stale
    /// text (static reading of the comparator's bundle, chunk-apeq4vjx.js). An Edit that makes a
    /// new file carries the note that its state is current, as a Write does (evidence
    /// 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4, case create-acceptedits). An Edit of a file that
    /// exists but cannot be read fails with the read's error.
    pub(super) fn change_for(&mut self, call: &ToolUse, path: &Path) -> Result<Applying, String> {
        let proposed = match self.proposed.take() {
            Some((id, change)) if id == call.id => {
                if call.name == "Edit" {
                    check_edit_path(path, call.text("old_string").unwrap_or_default())?;
                }
                Some(change)
            }
            _ => match self.propose(call, path) {
                // The notebook check that comes after the permission check fails with its text
                // as it is (fixtures/authorization/notebook-edit-more-print.json,
                // attachments-and-removed-file).
                Err(text) if notebook::after_permission(&text) => return Ok(Applying::Stale(text)),
                proposed => proposed?,
            },
        };
        let Some(change) = proposed else {
            let error = self.effects.read(path).err();
            return Err(error.map_or_else(|| STALE.to_owned(), |error| error.to_string()));
        };
        let now = self.bytes(path);
        if now == change.before {
            let note = match now {
                _ if change.cell.is_some() => "",
                None => CURRENT,
                Some(_) if call.name == "Write" => CURRENT,
                Some(bytes) if self.read.changed(path, &bytes) => MODIFIED,
                Some(_) if self.read.get(path).is_some_and(|file| file.in_context) => CURRENT,
                Some(_) => "",
            };
            return Ok(Applying::Make(change, note));
        }
        if change.cell.is_some() {
            return Err(CHANGED_SINCE_READ.into());
        }
        let read = self.was_read(path);
        if call.name == "Write" {
            return match (read, now) {
                (true, _) => Ok(Applying::Stale(STALE.to_owned())),
                (false, Some(_)) if self.unread_refused(&call.name, path) => Err(NOT_READ.into()),
                (false, now) => Ok(Applying::Make(
                    Change {
                        before: now,
                        ..change
                    },
                    CURRENT,
                )),
            };
        }
        let Some(now) = now else {
            return Ok(Applying::Stale(STALE.to_owned()));
        };
        let old = call.text("old_string").unwrap_or_default();
        let new = call.text("new_string").unwrap_or_default();
        let all = call.input.get("replace_all").and_then(Value::as_bool) == Some(true);
        let text = EditText::of(&now);
        match text.occurrences(old) {
            count if count == 1 || (count > 1 && all) => {
                let after = text.replaced(old, new);
                let change = Change {
                    path: path.to_path_buf(),
                    before: Some(now),
                    after,
                    cell: None,
                };
                Ok(Applying::Make(change, if read { MODIFIED } else { "" }))
            }
            _ if read => Ok(Applying::Stale(STALE.to_owned())),
            0 => Ok(Applying::Stale(NOT_APPLIED.to_owned())),
            many => Ok(Applying::Stale(many_matches(many, old))),
        }
    }

    /// The question a call that needs approval for `ask` is put with: what its prompt's second
    /// choice offers, and the `change` it previews. A command that changes a path, in a working
    /// directory or outside them all, offers the path when it is a folder and otherwise the folder
    /// that holds it (fixtures/authorization/bash-repeat-approval-120x40.json,
    /// grant-outside-and-repeat-120x40.json); a folder longer than [`FOLDER_CHOICE_CAP`]
    /// characters gives the rule for the command's first word instead, which allows the command
    /// in the working directories only. A `cp` or `mv` with an option gets that rule too, which
    /// does not stop the next one from asking (comparator run of 2026-12-14, ticket 34's second
    /// comment of that date: "2. Yes, and don’t ask again for: cp *" for
    /// `cp --target-directory=.. a.txt`, saved and asked again). A file change outside them
    /// is offered acceptEdits with its folder, or in acceptEdits its folder alone.
    pub(super) fn question(
        &self,
        judged: &Judgement,
        call: &ToolUse,
        ask: Ask,
        change: Option<Change>,
    ) -> Question {
        let folder = |path: &PathBuf| match self.effects.is_dir(path) {
            true => path.clone(),
            false => path
                .parent()
                .map_or_else(|| path.clone(), Path::to_path_buf),
        };
        let reading = matches!(call.name.as_str(), "Read" | "Glob" | "Grep");
        let (mode, plans, cycled) = self.offering(judged);
        let offer = match (&ask, call.name.as_str()) {
            (Ask::SuspiciousPath(path), _) => Offer::Directory(folder(path)),
            // bash-shapes-follow-ups-120x40.json, d-plain-default-tty.
            (Ask::Command(part), "Bash")
                if judged.policy.mode == Mode::Default
                    && call.text("command") == Some(part.as_str())
                    && permission::mkdir_output(part).is_some() =>
            {
                judged
                    .places
                    .root()
                    .map_or(Offer::Nothing, |root| Offer::Directory(root.to_owned()))
            }
            (Ask::ShellPath { path, command, .. } | Ask::ShellOutside { path, command, .. }, _) => {
                let folder = folder(path);
                match folder.display().to_string().chars().count() > FOLDER_CHOICE_CAP {
                    true => lasting_rule(command, false).map_or(Offer::Nothing, Offer::Rule),
                    false => Offer::Directory(folder),
                }
            }
            (Ask::Command(part), _) => {
                let single = call.text("command").is_some_and(|raw| {
                    raw.trim() == part && permission::split_command(raw).len() == 1
                });
                lasting_rule(part, single).map_or(Offer::Nothing, Offer::Rule)
            }
            (Ask::ShellFlags(part), _) => {
                lasting_rule(part, false).map_or(Offer::Nothing, Offer::Rule)
            }
            (Ask::Read(path), _) => {
                let dir = folder(path);
                // A session rule is a glob. Never turn a literal Unix name into a wider grant.
                if cfg!(unix) && dir.to_str().is_none_or(|name| name.contains(['*', '?'])) {
                    Offer::Nothing
                } else {
                    Offer::ReadFolder(dir)
                }
            }
            (Ask::Skill { .. }, _) => Offer::Rule(Rule {
                tool: call.name.clone(),
                content: call.text("skill").map(str::to_owned),
            }),
            (Ask::ToolSearch { rule, .. }, _) => Offer::Rule(rule.clone()),
            (Ask::Mcp, _) => Offer::Rule(Rule {
                tool: call.name.clone(),
                content: None,
            }),
            (Ask::WebSearch(_), _) => Offer::Rule(Rule {
                tool: call.name.clone(),
                content: None,
            }),
            (Ask::WebFetch { host, .. }, _) => Offer::Rule(Rule {
                tool: call.name.clone(),
                content: Some(format!("domain:{host}")),
            }),
            // In acceptEdits, a read an ask rule matches asks with Yes and No only
            // (webfetch-read-ask-prompt-120x40.json, readAskRulePrompt.afterAcceptEdits). A
            // Session in dontAsk, where a sub-agent alone asks, offers no other mode either.
            (Ask::Rule, _) if reading => match mode {
                Mode::AcceptEdits | Mode::DontAsk => Offer::Nothing,
                _ => Offer::AcceptEdits,
            },
            // In acceptEdits only the folder is offered (fixtures/settings/
            // add-dir-120x40-and-print.json, writeOutsideAddedDir).
            (Ask::Edit(path), "Write" | "Edit" | "NotebookEdit")
                if judged.places.holding(path).is_none() =>
            {
                match mode {
                    Mode::AcceptEdits | Mode::DontAsk => Offer::SessionFolder(folder(path)),
                    _ => Offer::AcceptEditsIn(folder(path)),
                }
            }
            // plan-mode-questions-120x40: only the cycled workspace prompt omits choice 2.
            (Ask::Edit(_), "Write" | "Edit") if plans => {
                if cycled {
                    Offer::Nothing
                } else {
                    Offer::AcceptEditsFromPlan
                }
            }
            (_, "Write" | "Edit" | "NotebookEdit") if mode == Mode::DontAsk => Offer::Nothing,
            (_, "Write" | "Edit" | "NotebookEdit") => Offer::AcceptEdits,
            _ => Offer::Nothing,
        };
        Question {
            mode_revision: judged.mode_revision,
            ask,
            offer,
            change,
            workflow: None,
        }
    }

    /// The mode that says what a question's second choice offers about a file, whether it plans
    /// and whether it came to plan from another mode. The shell's choice changes the Session, so
    /// the Session's own mode says it, whatever mode a sub-agent's definition names
    /// (fixtures/background/agent-modes-120x40.json).
    fn offering(&self, judged: &Judgement) -> (Mode, bool, bool) {
        let of = |judged: &Judgement| {
            let plan = &judged.plan;
            (judged.policy.mode, plan.active, plan.cycled)
        };
        match &self.agents.live {
            Some(live) if judged.entrypoint == Entrypoint::Shell => of(&super::judged(live)),
            _ => of(judged),
        }
    }

    /// The text a Monitor call that needs approval for `ask` gets where nobody can be asked:
    /// the usual one, naming the tool whose rule asked, for a rule; the comparator's own where
    /// only the rule that asks before the whole Bash tool runs keeps a command from running
    /// that Bash's decision lets run, and for a command no rule allows; and otherwise what the
    /// Bash tool gives.
    pub(super) fn monitor_unanswered(&self, ask: &Ask) -> String {
        let judged = self.judged();
        let asks = |tool: &str| {
            let mut rules = judged.policy.rules(permission::Kind::Ask).iter();
            rules.any(|(rule, _)| rule.covers(tool, None, permission::Kind::Ask))
        };
        match ask {
            Ask::Rule if asks(monitor::SPEC.name) => unanswered_text(monitor::SPEC.name, ask),
            Ask::Rule if self.asks_as_bash => monitor::ASKS_AS_BASH.to_owned(),
            Ask::Command(part) if !permission::command_substitution(part) => {
                monitor::NEEDS_APPROVAL.to_owned()
            }
            ask => unanswered_text("Bash", ask),
        }
    }

    /// The decision for `call` before any effect. A Write or an Edit reads its file to propose
    /// its change, which its input checks look at first ([`Actions::propose`]): a call they refuse
    /// is refused before the ask and allow decision (fixtures/authorization/
    /// write-over-and-edit-failures-print.json, edit-write-remaining-print.json). Its deny rules
    /// come before the file is read, after only the check that an Edit changes something, so that
    /// a denied file is neither read nor described by the checks' texts
    /// (fixtures/settings/permission-rule-forms-print.json; the deny rules before the file's
    /// checks and the Read rule's refusal measured outside any fixture in the default mode and
    /// bypassPermissions, evidence 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4; the no-change check
    /// before the deny rules by static reading of the comparator's bundle, chunk-apeq4vjx.js).
    #[cfg(any(test, feature = "testing"))]
    pub fn check(&mut self, call: &ToolUse) -> Check {
        self.check_for(call, "")
    }

    pub(super) fn check_for(&mut self, call: &ToolUse, model: &str) -> Check {
        self.check_with_rule_for(call, false, model)
    }

    #[cfg(test)]
    pub(super) fn check_with_rule(&mut self, call: &ToolUse, one_call: bool) -> Check {
        self.check_with_rule_for(call, one_call, "")
    }

    fn check_with_rule_for(&mut self, call: &ToolUse, one_call: bool, model: &str) -> Check {
        let snapshot = self.judged().clone();
        self.check_snapshot(call, one_call, snapshot, model)
    }

    pub(super) fn allow_one_call(
        &self,
        judged: &mut Judgement,
        call: &ToolUse,
        path: Option<&Path>,
    ) -> Result<(), permission::HookBlock> {
        use permission::HookBlock::Ordinary;
        let places = &judged.places;
        match (call.name.as_str(), path) {
            ("Bash", _) => {
                return judged.policy.allow_hook_shell(
                    call.text("command").ok_or(Ordinary)?,
                    places,
                    self.effects.shell_home(),
                    |p, d| self.effects.bash_path(p, d),
                );
            }
            ("Read" | "Write" | "Edit" | "NotebookEdit", Some(path)) => {
                let resolved = self.effects.bash_path(path, false).ok_or(Ordinary)?;
                let roots = places.hook_roots(|p, d| self.effects.bash_path(p, d))?;
                if places.holding(path).is_some() != roots.holding(&resolved).is_some() {
                    return Err(Ordinary);
                }
                let write = call.name == "Write" && path == resolved;
                places.hook_target(path, write)?;
                places.hook_target(&resolved, write)?;
            }
            ("WebFetch" | "WebSearch", _) => {}
            (name, _) if name.starts_with("mcp__") => {}
            _ => return Err(Ordinary),
        }
        judged.policy.allow(
            Rule {
                tool: call.name.clone(),
                content: None,
            },
            Source::Session,
        );
        Ok(())
    }

    /// The decision for `call` under its PreToolUse hooks' `verdict`, judged on the snapshot
    /// `judged`. Where somebody can be asked, a hook's ask gives this one call a whole-tool ask
    /// rule of the Session, so that the usual evaluator forms the question, also over an allow
    /// rule (fixtures/extensions/pretooluse-ask-with-allow-rule-120x40.json). A Glob or a Grep
    /// is judged by the rules that name Read, so its rule names Read, and its question is the
    /// one about reading where it searches.
    pub(super) fn check_hooked(
        &mut self,
        call: &mut ToolUse,
        verdict: &Verdict,
        mut judged: Judgement,
        model: &str,
    ) -> (Check, Meta) {
        let child = matches!(judged.agents, agent::Scope::Child(_));
        let asked = judged.capabilities.permission_question;
        let asks = asked && matches!(verdict, Verdict::Ask(_));
        let search = asks && matches!(call.name.as_str(), "Glob" | "Grep");
        if asks {
            let rule = Rule {
                tool: if search { "Read" } else { &call.name }.to_owned(),
                content: None,
            };
            judged.policy.ask(rule, Source::Session);
        }
        let (mut check, meta) = hooks::decide(call, Some(verdict), child, asked, |call, allow| {
            self.check_snapshot(call, allow, judged, model)
        });
        if let (true, Check::Ask(question)) = (search, &mut check) {
            if question.ask == Ask::Rule {
                let (searched, _) = read_aliases(call);
                question.ask = Ask::Read(match call.name.as_str() {
                    "Glob" => self.glob_target(&searched).0,
                    _ => self.search_target(&searched),
                });
            }
        }
        (check, meta)
    }

    pub(super) fn check_snapshot(
        &mut self,
        call: &ToolUse,
        one_call: bool,
        judged: Judgement,
        model: &str,
    ) -> Check {
        let unasked = judged.asks_nobody;
        match self.decide(call, one_call, judged, model) {
            // Neither the mode that would ask nor the one the definition names is told
            // (fixtures/background/agent-modes-print.json, plan with dontAsk).
            Check::Ask(_) | Check::ModeDenied(_) if unasked => {
                let tool = permission_tool(&call.name);
                let text = format!("Permission to use {tool} has been denied. {DONT_ASK_GUIDANCE}");
                Check::ModeDenied(ToolResult::not_run(&call.id, text))
            }
            check => check,
        }
    }

    #[expect(
        clippy::cognitive_complexity,
        reason = "One call's permission decision: each tool's input checks, then the rules, in an order where the first that applies answers."
    )]
    fn decide(
        &mut self,
        call: &ToolUse,
        one_call: bool,
        mut judged: Judgement,
        model: &str,
    ) -> Check {
        self.skill_body = None;
        self.dangerous_removal = false;
        self.safety_check = false;
        let name = call.name.as_str();
        if !self.callable(name, &judged, model) {
            let child = matches!(judged.agents, agent::Scope::Child(_));
            if let Some(text) = mcp_task::refusal(name, child) {
                return Check::Refuse(ToolResult::not_run(&call.id, text), Report::Refused);
            }
            // A deny rule leaves a workflow agent its StructuredOutput and refuses the calls
            // (fixtures/background/workflow-schema-print.json, deny).
            if name == structured_output::NAME && judged.structured_for_agent() {
                let text = format!("Permission to use {name} has been denied.");
                return Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied);
            }
            // A tool that only the tools list of the sub-agent's agent file keeps out, Agent
            // included (fixtures/background/subagent-tools-print.json, thirdRequestToolResult). A
            // tool server's tool is refused as an unknown one (agent-mcp-servers-print.json,
            // session-narrow and session-disallowed).
            let withheld = judged.withheld_by_agent(name) && !name.starts_with("mcp__");
            let kept = judged.kept_from_coordinator(name);
            let hands_over = kept && self.callable(agent::SPEC.name, &judged, model);
            judged.agent_tools = None;
            judged.agent_exclusions.clear();
            judged.coordinator = None;
            let undeclared = (withheld || kept)
                && (name == agent::SPEC.name || self.available_in(name, &judged, model));
            // A worker's tool that coordinator mode alone keeps from the coordinator, while the
            // coordinator can start a worker (fixtures/background/coordinator-print.json,
            // coord-direct and coord-direct-more).
            if undeclared && hands_over && coordinator::is_workers(name) {
                let result = ToolResult::not_run(&call.id, coordinator::refused(name));
                return Check::Refuse(result, Report::Refused);
            }
            // So is Monitor where only a deny rule for the whole Bash tool takes it away.
            let undeclared = undeclared
                || (name == monitor::SPEC.name
                    && !judged.agents.omits(name)
                    && self.effects.has_shell()
                    && judged.policy.disables("Bash", None)
                    && !judged.policy.disables(name, None));
            let known = !judged.agents.omits(name)
                && TOOLS.iter().any(|tool| tool.name == name)
                && (name != agent::SPEC.name || judged.entrypoint == Entrypoint::Print)
                && (name != plan::SPEC.name || judged.capabilities.plan_approval)
                && (name != plan::ENTER.name || judged.capabilities.plan_approval)
                && !(name == "ToolSearch" && judged.discovery.disabled);
            let text = match known {
                _ if undeclared => format!(
                    "<tool_use_error>Error: No such tool available: {name}. {name} is not among \
                     the tools available here. Continue with the tools you have.</tool_use_error>"
                ),
                true => format!(
                    "<tool_use_error>Error: No such tool available: {name}. {name} is disabled \
                     for this session, in subagents as well as here.</tool_use_error>"
                ),
                false => format!(
                    "<tool_use_error>Error: No such tool available: {name}</tool_use_error>"
                ),
            };
            return Check::Refuse(ToolResult::not_run(&call.id, text), Report::Refused);
        }
        let invalid = || {
            let text = format!(
                "<tool_use_error>InputValidationError: {name} failed due to missing or invalid \
                 input</tool_use_error>"
            );
            Check::Refuse(ToolResult::not_run(&call.id, text), Report::Refused)
        };
        let refused = |text: String| {
            let text = format!("<tool_use_error>{text}</tool_use_error>");
            Check::Refuse(ToolResult::not_run(&call.id, text), Report::Refused)
        };
        if worktree::is_tool(name) {
            return self.worktree_check(call, &judged);
        }
        if let Err(text) = valid_numbers(call) {
            return match text {
                Some(text) => Check::Refuse(
                    ToolResult::not_run(
                        &call.id,
                        format!("<tool_use_error>{text}</tool_use_error>"),
                    ),
                    Report::Refused,
                ),
                None => invalid(),
            };
        }
        let (aliased, _) = read_aliases(call);
        let call = &aliased;
        // No recording pins an unexpected parameter against Grep's other input errors; it is
        // refused with them, before any permission decision (fixtures/context/
        // grep-context-and-aliases-print.json, grep-alias-pairs).
        if let Some(parameter) =
            unexpected_parameter(call).or_else(|| unoffered_background(call, &judged))
        {
            return refused(format!(
                "InputValidationError: {name} failed due to the following issue:\nAn \
                 unexpected parameter `{parameter}` was provided"
            ));
        }
        if name == "NotebookEdit" && notebook_edit(call).is_none() {
            return invalid();
        }
        // An Agent call's name is checked before anything starts (team-in-process-print.json,
        // names-on and names-off).
        if name == agent::SPEC.name {
            if let Some(text) = team::name_refusal(call) {
                return refused(text);
            }
        }
        // ObserverReport takes one report that says something, and nothing else
        // (fixtures/background/observer-print.json, report-bad).
        if name == agent::observers::SPEC.name {
            let Some(report) = call.input.get("report").and_then(Value::as_str) else {
                return invalid();
            };
            if let Some(parameter) = call.input.keys().find(|key| *key != "report") {
                return refused(format!(
                    "InputValidationError: {name} failed due to the following issue:\nAn \
                     unexpected parameter `{parameter}` was provided"
                ));
            }
            if report.is_empty() {
                return refused(EMPTY_REPORT.into());
            }
        }
        // SendMessage refuses a broadcast and a team address before any lookup or question
        // (fixtures/background/list-agents-command-120x40.json, sends).
        if name == messaging::SEND.name {
            // An object is one of a team's protocol messages, where the schema takes them.
            let object = (call.input.get("message")).filter(|message| !message.is_string());
            if let Some(object) = object {
                if !judged.takes_protocol() {
                    let issue = tool_search::mistyped("message", "string", object);
                    return refused(format!(
                        "InputValidationError: {name} failed due to the following issue:\n{issue}"
                    ));
                }
                if messaging::Protocol::parse(object).is_none() {
                    return invalid();
                }
            }
            let child = matches!(judged.agents, agent::Scope::Child(_));
            if let Some(text) = messaging::refusal(call, child) {
                return refused(text);
            }
        }
        // TaskStop checks its input and looks its task up before its permission decision, so an
        // ID that names no task is refused without a question and lists no denial
        // (fixtures/background/bg-unknown-stop-print.json). A command that has ended is no task
        // even before the Turn takes its end up (bk-stop-ended-print.json); an end taken up here
        // is told before the call's result, as any other ([`Actions::ended_now`]).
        if name == bash::STOP.name {
            let id = match bash::stop_target(&call.input) {
                Ok(id) => id,
                Err(Some(text)) => return refused(text.into()),
                Err(None) => return invalid(),
            };
            self.take_up_ends();
            if self.stoppable(id).is_none()
                && !self.agents.team.holds(id)
                && !self.agents.active().any(|a| a.task.id == id)
                && !self.mcp_stoppable(id)
                && !self.stoppable_run(id)
            {
                return refused(bash::no_task(id));
            }
        }
        // The Cron tools check their input, the expression and what it names before any
        // permission decision, so a refusal lists no denial and has no meta
        // (fixtures/background/cron-print.json, main and fifty-one).
        if cron::is_tool(name) {
            match self.cron_check(call) {
                Ok(()) => {}
                Err(Some(text)) => return refused(text),
                Err(None) => return invalid(),
            }
        }
        // ScheduleWakeup's input is checked before any permission decision as well
        // (fixtures/background/wakeup-print.json, calls).
        if name == wakeup::NAME {
            if let Some(text) = wakeup::refusal(&call.input) {
                return refused(text);
            }
        }
        let denied = |denial| {
            let result = ToolResult::not_run(&call.id, denial_text(name, &denial));
            match denial {
                Denial::Plan(_) | Denial::DontAsk => Check::ModeDenied(result),
                Denial::Redirection { source, .. } => {
                    Check::Refuse(result, Report::RedirectionDenied(source))
                }
                _ => Check::Refuse(result, Report::Denied),
            }
        };
        // Workflow's schema and its validation come before its permission decision
        // (chunk-8d7sd4x9.js, `validateInput` then `checkPermissions`; fixtures/background/
        // workflow-inline-print.json, the v- cases with an allow rule and p-none without one).
        if name == workflow::SPEC.name {
            let input = match workflow::input(call) {
                Ok(input) => input,
                Err(Some(text)) => return refused(text),
                Err(None) => return invalid(),
            };
            let Some(runner) = self.effects.workflow_runner() else {
                return invalid();
            };
            let print = judged.entrypoint == Entrypoint::Print;
            let found = self.effects.workflows(&self.cwd(), print);
            let plugins = self.effects.plugin_workflows(&self.plugins);
            let catalog = workflow::catalog(found, plugins, runner.as_ref());
            let reader = self.script_reader(&judged);
            let unresumable = (input.resume.as_deref()).and_then(|run| self.resumable(run).err());
            let valid = workflow::validate(
                &input,
                runner.as_ref(),
                &catalog,
                reader.as_ref(),
                unresumable,
            );
            if let Err(text) = valid {
                return refused(text);
            }
            // The decision is made with a scriptPath's file read again, and what it read is
            // what runs. A file that cannot be loaded now refuses the call as a rule does.
            let script = match workflow::review(&input, reader.as_ref()) {
                Ok(script) => script,
                Err(text) => {
                    return Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied)
                }
            };
            if one_call {
                let whole = Rule {
                    tool: name.into(),
                    content: None,
                };
                judged.policy.allow(whole, Source::Session);
            }
            let review = workflow::review_of(&input, &catalog, script.as_deref());
            let reviewed = workflow::Reviewed {
                catalog,
                reader,
                script,
                edited: None,
                mask: None,
                resume: None,
            };
            self.reviewed = Some((call.id.clone(), reviewed));
            let call_name = workflow::rule_name(&input);
            return match (judged.policy).decide(Call::Workflow { name: call_name }, &judged.places)
            {
                Decision::Allow(grant) => Check::Run(grant),
                Decision::Ask(ask) => {
                    let mut question = self.question(&judged, call, ask, None);
                    // Offered under an ask rule for the name too
                    // (workflow-shell-120x40.json, r-named-askrule).
                    question.offer = call_name.map_or(Offer::Nothing, |named| {
                        Offer::Rule(Rule {
                            tool: name.into(),
                            content: Some(named.to_owned()),
                        })
                    });
                    question.workflow = Some(Box::new(review));
                    Check::Ask(question)
                }
                Decision::Deny(denial) => denied(denial),
            };
        }
        // Monitor checks its input, then asks where a rule asks before the whole Monitor tool
        // runs. Otherwise its decision is Bash's for its command, below, made with each allow
        // rule for the whole Monitor tool standing in the place of those for the whole Bash
        // tool, which do not let a monitor run. A rule that asks before the whole Bash tool runs
        // is set aside for that decision and asks afterwards, about a command the decision lets
        // run, also one Bash would run without a question, and about one no rule matches: a
        // deny rule that matches the command still refuses it, and a question a rule or a path
        // puts stays that question (chunk-pttehbb1.js, `He`:
        // `if(c===null||h.behavior==="deny")return h`, then only `h.behavior==="ask"` is
        // returned, and a command no rule matches is `behavior:"passthrough"` in
        // chunk-apeq4vjx.js; chunk-x81e5t9f.js, `Umo`).
        let mut watched = None;
        let mut bash_asks = false;
        self.asks_as_bash = false;
        if name == monitor::SPEC.name {
            match monitor::input(&call.input, judged.entrypoint) {
                Ok(_) => {}
                Err(Some(text)) => return refused(text),
                Err(None) => return invalid(),
            }
            let whole = |kind, tool: &str| {
                let rules = judged.policy.rules(kind).iter();
                let whole: Vec<_> = rules
                    .filter(|(rule, _)| rule.covers(tool, None, kind))
                    .cloned()
                    .collect();
                whole
            };
            if !whole(permission::Kind::Ask, name).is_empty() {
                return match judged.policy.mode {
                    Mode::DontAsk => denied(Denial::DontAsk),
                    _ => Check::Ask(self.question(&judged, call, Ask::Rule, None)),
                };
            }
            let asking = whole(permission::Kind::Ask, "Bash");
            let own = whole(permission::Kind::Allow, name);
            let allowing = whole(permission::Kind::Allow, "Bash");
            bash_asks = !asking.is_empty();
            for (rule, source) in asking {
                judged.policy.remove(permission::Kind::Ask, &rule, source);
            }
            for (rule, source) in allowing {
                judged.policy.remove(permission::Kind::Allow, &rule, source);
            }
            for (_, source) in &own {
                let bash = Rule {
                    tool: "Bash".into(),
                    content: None,
                };
                judged.policy.add(permission::Kind::Allow, bash, *source);
            }
            watched = Some(own.first().map(|(_, source)| *source));
        }
        if name == "Skill" {
            let (Some(expand), Some(skill)) = (self.expand_skill, call.text("skill")) else {
                return invalid();
            };
            if call
                .input
                .iter()
                .any(|(k, v)| !matches!(k.as_str(), "skill" | "args") || !v.is_string())
            {
                return invalid();
            }
            // Deny before lookup or file I/O. Release the lock while reading the snapshot.
            let catalog = {
                if judged
                    .policy
                    .skill_rule(permission::Kind::Deny, skill)
                    .is_some()
                {
                    return denied(Denial::SkillRule);
                }
                judged.skills.as_ref().expect("Skill offered").0.clone()
            };
            let loaded = catalog.model_prompt(skill).and_then(|command| {
                expand(command, call.text("args").unwrap_or_default())
                    .map(|prompt| (command, prompt))
            });
            // The coordinator's load only reads: it runs nothing and grants nothing, so the tools
            // a skill declares ask nothing of it. A deny or an ask rule still holds
            // (fixtures/background/coordinator-print.json, coord-skill-call; chunk-zd8df33b.js,
            // `checkPermissions`, where only the last step lets it through).
            let coordinating = judged.coordinating();
            let (error, disabled) = match loaded {
                Ok((command, prompt)) => {
                    let declares_tools = prompt.declares_tools && !coordinating;
                    if one_call && !declares_tools {
                        judged.policy.allow(
                            Rule {
                                tool: name.into(),
                                content: Some(command.name.clone()),
                            },
                            Source::Session,
                        );
                    }
                    let decision = judged.policy.decide(
                        Call::Skill {
                            name: &command.name,
                            description: &command.description,
                            declares_tools,
                            workflow: command.file.as_ref().is_some_and(|f| f.workflow.is_some()),
                        },
                        &judged.places,
                    );
                    let check = match decision {
                        Decision::Deny(reason) => return denied(reason),
                        Decision::Allow(grant) => Check::Run(grant),
                        Decision::Ask(ask) => Check::Ask(self.question(&judged, call, ask, None)),
                    };
                    drop(judged);
                    self.skill_body = Some(match coordinating {
                        true => coordinator::read_only(&prompt.body),
                        false => prompt.body,
                    });
                    return check;
                }
                Err(SkillError::Unknown) => (format!("Unknown skill: {skill}"), false),
                Err(SkillError::Disabled) => (
                    format!(
                    "Skill {skill} cannot be used with Skill tool due to disable-model-invocation. \
                     Only the user can start it, by typing /{skill}. Say so, and do not carry out \
                     its steps in another way."
                ),
                    true,
                ),
            };
            return Check::RefuseSkill {
                result: ToolResult::not_run(
                    &call.id,
                    format!("<tool_use_error>{error}</tool_use_error>"),
                ),
                disabled,
            };
        }
        if let ("Bash", Some(command)) = (name, call.text("command")) {
            if command.contains(|c: char| c.is_control() && !matches!(c, '\t' | '\n')) {
                return refused(BASH_CONTROL_ERROR.into());
            }
            // Only suggest a background call when it is available (bash-process-control-print.json,
            // chunk-apeq4vjx.js Q9i guarded by !vy()).
            let background = call.input.get("run_in_background") == Some(&Value::Bool(true));
            if let Some(text) =
                bash::blocked(command).filter(|_| !background && !judged.no_background)
            {
                return refused(text);
            }
        }
        // A workflow agent's clamp comes before every rule, mode and hook answer, and grants
        // nothing (chunk-apeq4vjx.js `kjr`).
        if let (Some(clamp), "Bash" | "Monitor", Some(command)) =
            (&judged.clamp, name, call.text("command"))
        {
            if let Some(outside) = clamp.refuses(command) {
                let text = clamp_text(command, clamp, &outside);
                return Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied);
            }
        }
        let path = call
            .file_path()
            .map(|path| judged.places.resolve(Path::new(path)));
        if name == question::SPEC.name {
            return match question::parse(call, judged.question_format) {
                Err(Some(issue)) => refused(issue),
                Err(None) => invalid(),
                Ok(_) if judged.shell_mode() == Mode::DontAsk => denied(Denial::DontAsk),
                Ok(item) => Check::Collect(item),
            };
        }
        if name == plan::SPEC.name {
            if judged.shell_mode() != Mode::Plan {
                return refused(plan::NOT_IN_PLAN_MODE.into());
            }
            return Check::ApprovePlan(self.plan_approval(call, &judged));
        }
        // Only the person at the terminal can agree: no rule, hook answer or saved choice is
        // consulted, and the question offers none. In plan mode the call succeeds at once.
        if name == plan::ENTER.name {
            if matches!(judged.agents, agent::Scope::Child(_)) {
                return refused(plan::ONLY_MAIN.into());
            }
            if judged.shell_mode() == Mode::Plan {
                return Check::Run(Grant::Mode);
            }
            return Check::Ask(Question {
                mode_revision: judged.mode_revision,
                ask: Ask::Rule,
                offer: Offer::Nothing,
                change: None,
                workflow: None,
            });
        }
        // A background Session's hold on the shared checkout comes before every rule and mode
        // (fixtures/background/bg-isolation-piped.json).
        if let ("Write" | "Edit" | "NotebookEdit", Some(path)) = (name, &path) {
            if let Some(text) = self.closed_to_write(&judged, path) {
                return refused(text);
            }
        }
        let change = match (name, &path) {
            ("Write" | "Edit" | "NotebookEdit", Some(path)) => {
                if name == "Edit" && unchanged(call) {
                    return refused(NO_CHANGE.into());
                }
                // A notebook's deny rules come after its input checks, with the decision below
                // (fixtures/authorization/notebook-edit-more-print.json,
                // deny-edit-rule-after-input-checks).
                let denial = match name {
                    "NotebookEdit" => None,
                    _ => judged.policy.denies_change(name, path, &judged.places),
                };
                if let Some(denial) = denial {
                    return denied(denial);
                }
                match self.propose(call, path) {
                    Ok(change) => change,
                    // This check comes after the permission check, when the call runs.
                    Err(text) if notebook::after_permission(&text) => None,
                    Err(text) => return refused(text),
                }
            }
            _ => None,
        };
        self.proposed = change.clone().map(|change| (call.id.clone(), change));
        // Evaluate the same snapshot before adding a one-call rule. A matching
        // wildcard can otherwise hide a Workspace grant such as `echo $HOME`.
        let mut try_hook = one_call;
        // The one place a read of the Session's own saved tool results is let through.
        let mut own = self.own_results();
        // Only this Read of the registered file gets the Session's tasks folder. The
        // output registry outlives the running Task, so the completion notice works too.
        if let ("Read", Some(path), Some((id, _))) = (name, path.as_deref(), &self.session) {
            if self.effects.owns_task_output(id, path) {
                own.extend(path.parent().map(Path::to_path_buf));
            }
        }
        // And a Read of a script a Session of this project saved gets that Session's scripts
        // folder, so that the Model can edit what a launch named (F12 R66, ticket 46).
        let saved = match (name, path.as_deref()) {
            ("Read", Some(path)) => self.saved_scripts_holding(path),
            _ => None,
        };
        own.extend(saved.clone());
        let (decision, blocked) = loop {
            let decide = |call: Call| judged.policy.decide(call, &judged.places);
            let decision = match (name, call.text("command"), path.as_deref()) {
                ("Agent", ..) if agent::valid(call) => Decision::Allow(Grant::Mode),
                (name, ..) if tasks::is_task(name) && tasks::valid(call) => {
                    Decision::Allow(Grant::Mode)
                }
                // ScheduleWakeup is allowed as the Cron tools are (wakeup-print.json, dont-ask and
                // ask-rule).
                (name, ..) if cron::is_tool(name) || name == wakeup::NAME => {
                    cron::decision(&judged.policy, name)
                }
                (name, ..)
                    if judged
                        .structured_spec()
                        .is_some_and(|tool| tool.name == name) =>
                {
                    Decision::Allow(Grant::Mode)
                }
                (name, ..) if name.starts_with("mcp__") => match judged.mcp_server(name) {
                    Some(server) => judged.policy.decide_with_paths(
                        Call::Mcp {
                            name,
                            server,
                            read_only: judged.shell_mode() == Mode::Plan && self.only_reads(name),
                        },
                        &judged.places,
                        judged.shell_mode(),
                        |path, _| Some(path.to_owned()),
                    ),
                    // The availability check above lets no such name through; a tool with no
                    // known server is never granted by a rule.
                    None => Decision::Ask(Ask::Mcp),
                },
                (name, ..) if name == bash::STOP.name => decide(Call::TaskStop),
                (name, ..) if messaging::is_tool(name) => Decision::Allow(Grant::Mode),
                (name, ..) if name == agent::observers::SPEC.name => Decision::Allow(Grant::Mode),
                ("ToolSearch", ..) => {
                    if let Err(issue) = tool_search::query(call) {
                        return refused(issue);
                    }
                    decide(Call::ToolSearch)
                }
                ("Bash" | "Monitor", Some(command), _) => {
                    let decision = judged.policy.decide_with_paths(
                        Call::Bash(command),
                        &judged.places,
                        judged.shell_mode(),
                        |path, directory| self.effects.bash_path(path, directory),
                    );
                    if decision == Decision::Allow(Grant::Workspace)
                        && permission::echoes_home(command)
                        && self.effects.shell_home().is_some_and(|home| {
                            Some(home) != judged.places.home.as_deref().and_then(Path::to_str)
                        })
                    {
                        return Check::Ask(self.question(
                            &judged,
                            call,
                            Ask::Command(command.into()),
                            None,
                        ));
                    }
                    if decision == Decision::Allow(Grant::Mode)
                        && judged.policy.mode == Mode::AcceptEdits
                    {
                        if let Some((_, file)) = permission::mkdir_output(command) {
                            let path = judged.places.resolve(Path::new(file));
                            if !self.effects.missing_or_regular_file(&path) {
                                return Check::Ask(self.question(
                                    &judged,
                                    call,
                                    Ask::Command(command.into()),
                                    None,
                                ));
                            }
                        }
                    }
                    decision
                }
                ("Write" | "Edit" | "NotebookEdit", _, Some(path)) => {
                    let saved = name != "NotebookEdit" && self.writes_saved_script(path);
                    match (judged.policy).decide_own_edit(name, path, &judged.places, saved) {
                        Decision::Ask(Ask::Edit(_))
                            if name != "NotebookEdit"
                                && self.plan_file(&judged.plan, path, true) =>
                        {
                            Decision::Allow(Grant::PlanFile)
                        }
                        decision => decision,
                    }
                }
                ("Read", _, Some(path)) => {
                    let decision = match self.file_read(&judged, path, &own) {
                        Decision::Allow(Grant::Workspace)
                            if saved.is_some() && judged.places.holding(path).is_none() =>
                        {
                            Decision::Allow(Grant::SavedScript)
                        }
                        decision => decision,
                    };
                    // validateInput honors a deny rule before rejecting a binary suffix.
                    // No other permission decision may turn this refusal into a question.
                    if decision != Decision::Deny(Denial::Path) {
                        if let Some(text) = read::binary_error(path) {
                            return Check::Refuse(
                                ToolResult::not_run(&call.id, text),
                                Report::Refused,
                            );
                        }
                    }
                    decision
                }
                ("WebSearch", ..) if web_search::Search::parse(call).is_some() => {
                    decide(Call::WebSearch)
                }
                ("WebFetch", ..) => {
                    let Some(fetch) = web_fetch::Fetch::parse(call) else {
                        return invalid();
                    };
                    decide(Call::WebFetch(fetch.host()))
                }
                ("Glob", ..) if call.text("pattern").is_some() => {
                    self.read_decision(&judged, &self.glob_target(call).0, &own)
                }
                ("Grep", ..) if call.text("pattern").is_some() => {
                    self.read_decision(&judged, &self.search_target(call), &own)
                }
                _ => return invalid(),
            };
            if !try_hook || !matches!(decision, Decision::Ask(_) | Decision::Deny(Denial::DontAsk))
            {
                break (decision, None);
            }
            try_hook = false;
            if let Err(block) = self.allow_one_call(&mut judged, call, path.as_deref()) {
                break (decision, Some(block));
            }
        };
        // A monitor that may run reports why: the mode that lets everything run, else the allow
        // rule for the whole Monitor tool, else that Bash's decision for its command let it
        // (the comparator's `subcommandResults`), which the Workspace grant stands for here.
        let decision = match (decision, watched) {
            (Decision::Allow(_), Some(_)) if bash_asks => {
                self.asks_as_bash = true;
                match judged.policy.mode {
                    Mode::DontAsk => Decision::Deny(Denial::DontAsk),
                    _ => Decision::Ask(Ask::Rule),
                }
            }
            (Decision::Ask(Ask::Command(part)), Some(_))
                if bash_asks && !permission::command_substitution(&part) =>
            {
                self.asks_as_bash = true;
                Decision::Ask(Ask::Rule)
            }
            (Decision::Allow(_), Some(rule)) => Decision::Allow(match rule {
                _ if judged.policy.mode == Mode::BypassPermissions => Grant::Mode,
                Some(source) => Grant::Rule(source),
                None => Grant::Workspace,
            }),
            (decision, _) => decision,
        };
        if !judged.capabilities.permission_question
            && matches!(name, "Bash" | "Write")
            && matches!(
                decision,
                Decision::Ask(
                    Ask::Edit(_)
                        | Ask::Command(_)
                        | Ask::ShellOutside { .. }
                        | Ask::ShellPath { .. }
                        | Ask::ShellFlags(_)
                        | Ask::ShellTraversal
                        | Ask::OutsidePipe(_)
                ) | Decision::Deny(Denial::DontAsk)
            )
        {
            // A settings path (HookBlock::Write) is recorded with two different decisions,
            // which this cause does not tell apart; it keeps its plain record.
            self.safety_check = matches!(
                blocked,
                Some(permission::HookBlock::Sensitive(_) | permission::HookBlock::Symlink { .. })
            );
            let text = match blocked {
                Some(permission::HookBlock::Write(path)) => {
                    Some(unanswered_text(name, &Ask::Edit(path)))
                }
                Some(permission::HookBlock::Sensitive(path)) => Some(format!(
                    "Ryuzi requested permissions to edit {} which is a sensitive file.",
                    path.display()
                )),
                Some(permission::HookBlock::Symlink { path, target }) => Some(format!(
                    "{} resolves through a symlink to {}, which is outside the allowed working directories",
                    path.display(), target.display()
                )),
                _ => None,
            };
            if let Some(text) = text {
                return Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied);
            }
        }
        match decision {
            Decision::Allow(grant) => Check::Run(grant),
            Decision::Ask(ask) => Check::Ask(self.question(&judged, call, ask, change)),
            // A search in a folder a Read deny rule denies names the folder
            // (fixtures/context/searches-under-read-deny-print.json, the negative cases).
            Decision::Deny(Denial::Path) if matches!(name, "Glob" | "Grep") => {
                let target = match name {
                    "Glob" => self.glob_target(call).0,
                    _ => self.search_target(call),
                };
                let text = format!("Permission to read {} has been denied.", target.display());
                Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied)
            }
            // A notebook an Edit deny rule denies names the file
            // (fixtures/authorization/notebook-edit-more-print.json, deny-edit-rule).
            Decision::Deny(Denial::Path) if name == "NotebookEdit" => {
                let path = path.unwrap_or_default();
                let text = format!("Permission to edit {} has been denied.", path.display());
                Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied)
            }
            Decision::Deny(denial) => {
                self.dangerous_removal = matches!(denial, Denial::DangerousRemoval(_));
                denied(denial)
            }
        }
    }

    /// The folder of saved scripts of a Session of this project that holds `path`, when
    /// Windows reads its names as the rules do.
    fn saved_scripts_holding(&self, path: &Path) -> Option<PathBuf> {
        let folder = self.session_folder()?;
        let folder = workflow::paths::saved_scripts(path, folder.parent()?)?;
        (!workflow::paths::misread(path)).then_some(folder)
    }

    /// Whether `path` is a script a Write or an Edit changes without a question: a `.js` file
    /// among the scripts this Session saved, where no link below the profile's project leads it
    /// elsewhere and no second name of it lies elsewhere
    /// (chunk-jr8btpsj.js `om`; fixtures/background/workflow-paths-print.json, own).
    fn writes_saved_script(&self, path: &Path) -> bool {
        let script = || -> Option<bool> {
            let own = self.session_folder()?.join("workflows").join("scripts");
            let folder = self.saved_scripts_holding(path)?;
            let below = path.strip_prefix(&folder).ok()?;
            if !permission::same_spelling(&folder, &own) || !path.to_str()?.ends_with(".js") {
                return Some(false);
            }
            let (reached, exists) = self.reached(path)?;
            let there = self.own_place(&folder, exists)?.join(below);
            let alone = || matches!(self.effects.plan_entry(path), Some(PlanEntry::File { .. }));
            Some(permission::same_path(&reached, &there) && (!exists || alone()))
        };
        script() == Some(true)
    }

    pub(super) fn file_read(&self, judged: &Judgement, path: &Path, own: &[PathBuf]) -> Decision {
        match self.read_decision(judged, path, own) {
            Decision::Ask(Ask::Read(_)) if self.plan_file(&judged.plan, path, false) => {
                Decision::Allow(Grant::PlanFile)
            }
            decision => decision,
        }
    }

    /// The decision for a read of `path`, a file or a folder. A path inside a working directory
    /// that leads elsewhere through a link or a junction is judged by where it leads as well,
    /// against the working directories' own places, so that it widens nothing; the question still
    /// names the path asked for. For a Read, Grep or Glob call, `own` holds the running Session's
    /// folders of saved tool results ([`Actions::own_results`]): a read in one is not asked about
    /// for lying outside the working directories, judged the same way, so that a link in it that
    /// leads out of it asks. Any other judgement of a read passes none. Outside the working
    /// directories a target that does not exist is judged by its nearest existing ancestor
    /// ([`Actions::reached`]); inside one it is left to the read, as before.
    fn read_decision(&self, judged: &Judgement, path: &Path, own: &[PathBuf]) -> Decision {
        let decision = judged.policy.decide_own_read(path, &judged.places, own);
        if decision != Decision::Allow(Grant::Workspace) {
            return decision;
        }
        let (resolved, exists) = match self.effects.resolved(path) {
            Some(resolved) => (resolved, true),
            None if judged.places.holding(path).is_some() => return decision,
            None => match self.reached(path) {
                Some(reached) => reached,
                None => return judged.policy.decide_own_read(path, &judged.places, &[]),
            },
        };
        let places = self.places_reached(judged);
        let own: Vec<_> = own
            .iter()
            .filter_map(|dir| self.own_place(dir, exists))
            .collect();
        match judged.policy.decide_own_read(&resolved, &places, &own) {
            Decision::Ask(Ask::Read(_)) => Decision::Ask(Ask::Read(path.to_path_buf())),
            decision => decision,
        }
    }

    /// The working directories where they lead.
    fn places_reached(&self, judged: &Judgement) -> Places {
        let resolve = |dir: &PathBuf| self.effects.resolved(dir).unwrap_or_else(|| dir.clone());
        Places {
            working: judged.places.working.iter().map(resolve).collect(),
            home: judged.places.home.clone(),
        }
    }

    /// Whether a Read deny rule refuses `path`, or the place it leads to through a link or a
    /// junction, also when there is no file any more. One that cannot be followed is refused.
    pub(super) fn read_denied_where_it_leads(&self, path: &Path) -> bool {
        let judged = self.judged();
        let denied = |path: &Path, places: &Places| {
            let decided = judged.policy.decide(permission::Call::Read(path), places);
            matches!(decided, Decision::Deny(_))
        };
        let reached = || {
            let places = self.places_reached(&judged);
            self.reached(path)
                .is_none_or(|(reached, _)| denied(&reached, &places))
        };
        denied(path, &judged.places) || reached()
    }

    /// Where an existing `path` leads, itself when through no link.
    pub(super) fn real(&self, path: &Path) -> Option<PathBuf> {
        self.effects
            .resolved(path)
            .or_else(|| self.effects.exists(path).then(|| path.to_path_buf()))
    }

    /// Where `path` leads, and whether it exists: when it does not, where its nearest existing
    /// ancestor leads with the missing names after it. None when an ancestor is there but cannot
    /// be resolved (a dangling link) or the path cannot be taken apart.
    fn reached(&self, path: &Path) -> Option<(PathBuf, bool)> {
        let mut missing = Vec::new();
        for ancestor in path.ancestors() {
            if let Some(real) = self.real(ancestor) {
                let exists = missing.is_empty();
                return Some((
                    missing.iter().rev().fold(real, |at, name| at.join(name)),
                    exists,
                ));
            }
            if !self.effects.missing_or_regular_file(ancestor) {
                return None;
            }
            missing.push(ancestor.file_name()?);
        }
        None
    }

    /// The place an own folder `dir` (tool-results or tasks under a key and Session ID) holds
    /// for a read: the resolved base folder joined with the same three names, when the
    /// folder resolves there, through no link or junction below the base. None when it
    /// resolves elsewhere, or cannot be resolved while the target `exists`.
    fn own_place(&self, dir: &Path, exists: bool) -> Option<PathBuf> {
        let session = dir.parent()?;
        let key = session.parent()?;
        let expected = self
            .real(key.parent()?)?
            .join(key.file_name()?)
            .join(session.file_name()?)
            .join(dir.file_name()?);
        match self.real(dir) {
            Some(real) => permission::same_path(&real, &expected).then_some(expected),
            None => (!exists).then_some(expected),
        }
    }
}

/// A Grep call with its alias inputs read as the comparator reads them before it checks the call,
/// and the note its result then ends with; any other call as it is.
pub(super) fn read_aliases(call: &ToolUse) -> (ToolUse, Option<String>) {
    match (call.name == "Grep")
        .then(|| search::grep_aliases(&call.input))
        .flatten()
    {
        Some((input, note)) => (
            ToolUse {
                input,
                ..call.clone()
            },
            Some(note),
        ),
        None => (call.clone(), None),
    }
}

/// The comparator's refusal of an empty report (observer-print.json, report-bad).
const EMPTY_REPORT: &str = r#"InputValidationError: [
  {
    "origin": "string",
    "code": "too_small",
    "minimum": 1,
    "inclusive": true,
    "path": [
      "report"
    ],
    "message": "Too small: expected string to have >=1 characters"
  }
]"#;

/// Bash's command refinement (chunk-apeq4vjx.js, "command contains control characters")
/// rejects C0 except tab and LF, DEL and C1 (chunk-aesextkh.js, iH). TW in
/// chunk-q7msxwwc.js returns the custom issue as indented JSON.
pub(super) const BASH_CONTROL_ERROR: &str = r#"InputValidationError: [
  {
    "code": "custom",
    "path": [
      "command"
    ],
    "message": "command contains control characters that would be hidden in the approval dialog"
  }
]"#;

/// Checks a call's number inputs as the comparator's schema and checks do: Read's offset (0 or
/// more) and limit (1 or more), and Grep's context counts, as integers, a schema error when not;
/// Grep's head_limit and offset as whole numbers of 0 or more, with the comparator's message when
/// not (static reading, chunk-apeq4vjx.js).
fn valid_numbers(call: &ToolUse) -> Result<(), Option<String>> {
    let input = &call.input;
    let keys: &[(&str, u64)] = match call.name.as_str() {
        "Read" => &[("offset", 0), ("limit", 1)],
        "Grep" => &[("-B", 0), ("-A", 0), ("-C", 0), ("context", 0)],
        _ => &[],
    };
    for (key, least) in keys {
        if let Some(value) = search::number(input, key) {
            if value.is_err() || value.is_ok_and(|value| value < *least) {
                return Err(None);
            }
        }
    }
    if call.name == "Grep" {
        for key in ["head_limit", "offset"] {
            if let Some(Err(value)) = search::number(input, key) {
                let unlimited = match key {
                    "head_limit" => " Pass 0 for unlimited.",
                    _ => "",
                };
                return Err(Some(format!(
                    "{key} must be a whole number of 0 or more, got {value}.{unlimited}"
                )));
            }
        }
    }
    Ok(())
}

fn permission_tool(tool: &str) -> std::borrow::Cow<'_, str> {
    if tool == "WebSearch" {
        format!("WebSearch via {}", web_search::DESTINATION).into()
    } else {
        tool.into()
    }
}

/// Why a clamped agent's command is denied: the opening a deny rule's refusal has, then Ryuzi's
/// own words for the clamp, the part no rule admits and the forms that are allowed
/// (fixtures/background/workflow-agent-types-print.json, clamp and clamp-forms).
fn clamp_text(command: &str, clamp: &permission::Clamp, outside: &permission::Outside) -> String {
    let why = match outside {
        permission::Outside::Unverifiable => "Ryuzi cannot check this command's structure (such \
             as an expansion, a substitution, a group, a control word or a declaration), so no \
             rule can admit it. Run plain commands of the allowed forms"
            .to_owned(),
        permission::Outside::Part(part) => {
            format!(
                "the part {} matches none of them",
                Value::from(part.as_str())
            )
        }
    };
    format!(
        "Permission to use Bash with command {} has been denied: this agent's commands are \
         clamped to the forms its agent() call gave (bashCommandClamp), and {why}. Allowed \
         forms: {}",
        command.trim(),
        clamp.rules().join(", ")
    )
}

impl<E: Effects> Actions<E> {
    /// What the Model is told of a Skill load that needs a person's approval where nobody can
    /// be asked. Of a workflow's command, which the user's allow rule lets load, it names that
    /// rule too, unless an ask rule holds it or a rule cannot name it
    /// (workflow-commands-print.json, p-skill, p-skill-ask and p-skill-words).
    pub(super) fn skill_unanswered_text(&self, name: &str) -> String {
        let judged = self.judged();
        let workflow = (judged.skills.as_ref())
            .and_then(|(catalog, _)| catalog.model_prompt(name).ok())
            .and_then(|command| command.file.as_ref())
            .is_some_and(|file| file.workflow.is_some());
        if !workflow {
            return denial_text("Skill", &Denial::Skill(name.into()));
        }
        let mut text = format!(
            "Execute skill: {name}. A workflow's command loads only after a person approves it, \
             and nobody can be asked here."
        );
        let asked = judged.policy.skill_rule(permission::Kind::Ask, name);
        // What a rule can name: words of letters, digits, `_`, `.` and `-` with single colons
        // between them, not begun as one of the tool's inputs (chunk-zd8df33b.js).
        let word = |part: &str| {
            let plain = |c: char| c.is_ascii_alphanumeric() || "_.-".contains(c);
            !part.is_empty() && part.chars().all(plain)
        };
        let plain = name.split(':').all(word)
            && !["skill:", "args:"]
                .iter()
                .any(|input| name.starts_with(input));
        if asked.is_none() && plain {
            text.push_str(&format!(
                " The user can add the allow rule Skill({name}) to .ryuzi/settings.local.json \
             to let it load without asking."
            ));
        }
        text
    }
}

/// How a call of `tool` that did not run was refused, by the text of its result alone, which is
/// what the journal keeps: with the user's words, by a rule or a mode, two of whose texts are
/// marked as an input check's, or by a check before those.
pub fn refusal(tool: &str, content: &str) -> Report {
    if content.starts_with(DECLINED) {
        return Report::Declined;
    }
    let denied = [Denial::Path, Denial::ReadRule]
        .iter()
        .any(|denial| denial_text(tool, denial) == content);
    // Texts of checks that are not marked. A count of matches starts that of [`many_matches`].
    let unmarked = match tool {
        "Write" | "Edit" | "NotebookEdit" => {
            content == STALE || content == NOT_APPLIED || content.starts_with("Found ")
        }
        "Read" | "Agent" => !content.starts_with("Permission to use "),
        _ => content.starts_with("Task #") && content.ends_with(" not found"),
    };
    match !denied && (content.starts_with("<tool_use_error>") || unmarked) {
        true => Report::Refused,
        false => Report::Denied,
    }
}

/// The text a denial gives the Model.
pub(super) fn denial_text(tool: &str, denial: &Denial) -> String {
    let denied = |target: &str| format!("Permission to use {target} has been denied.");
    match denial {
        Denial::Skill(name) => format!(
            "Execute skill: {name}. This skill declares tools of its own, so a person has to \
             approve loading it, and nobody can be asked here."
        ),
        // fixtures/terminal/grouped-other-tools-120x40.json, skilldeny, and
        // fixtures/background/workflow-commands-print.json, p-skill-deny.
        Denial::SkillRule => "Skill execution blocked by permission rules".to_owned(),
        Denial::Command(command) | Denial::Redirection { command, .. } => {
            denied(&format!("Bash with command {command}"))
        }
        Denial::Domain(host) => format!("WebFetch denied access to domain:{host}."),
        Denial::Path => "<tool_use_error>File is in a directory that is denied by your \
                         permission settings.</tool_use_error>"
            .to_owned(),
        // Evidence 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4, cases deny-default and deny-bypass; no
        // fixture records it yet.
        Denial::ReadRule => {
            let verb = match tool {
                "Write" => "written",
                _ => "edited",
            };
            format!(
                "<tool_use_error>File is covered by a Read deny rule in your permission settings \
                 and cannot be {verb}.</tool_use_error>"
            )
        }
        Denial::Plan(path) => format!("Cannot write to {} while in plan mode.", path.display()),
        Denial::DontAsk => format!(
            "Permission to use {tool} has been denied because Ryuzi is running in don't ask \
             mode. {DONT_ASK_GUIDANCE}",
            tool = permission_tool(tool)
        ),
        // The first line as recorded; the prose after the blank line is Ryuzi's own, of the
        // recorded 221 characters.
        Denial::DangerousRemoval(path) => format!(
            "{DANGEROUS_REMOVAL}'{}'\n\n{DANGEROUS_REMOVAL_PROSE}",
            path.display()
        ),
        // fixtures/background/workflow-names-print.json, p-name-deny: the whole text, unmarked.
        Denial::WorkflowRule(name) => format!("Workflow {name} blocked by permission rules"),
        // fixtures/background/agent-mcp-servers-print.json, inline-deny.
        Denial::ServerRule => denied(tool),
    }
}

/// How the refusal of a removal of the working directory or one of its ancestors starts
/// (fixtures/authorization/default-mode-workspace-removal-print.json).
pub(super) const DANGEROUS_REMOVAL: &str = "Dangerous rm operation detected: ";
pub(super) const DANGEROUS_REMOVAL_PROSE: &str = "This command would remove the Session's working \
    directory or a folder that holds it, and Ryuzi refuses that in every permission mode, \
    whatever a rule or a hook allows. Remove only the files that must go, each by its name.";

pub const UNCLEAR_ARITHMETIC: &str = "Ryuzi can't be sure it read this command the way the shell \
    will, so it can't rule out a dangerous removal.";

fn listed(working: &[PathBuf]) -> String {
    working
        .iter()
        .map(|dir| format!("'{}'", dir.display()))
        .collect::<Vec<_>>()
        .join(", ")
}

fn inside_approval(subject: &str, working: &[PathBuf]) -> String {
    format!(
        "{subject} needs approval. The path is inside the working directories \
             for this session ({}), and Ryuzi asks before a shell command creates, changes or \
             removes files there.",
        listed(working)
    )
}

fn pipe_approval(part: &str) -> String {
    format!("This Bash command contains multiple operations. The following part requires approval: {part}")
}

/// A pipeline names its unallowed part when approval cannot be obtained
/// (fixtures/settings/permission-rule-forms-more-print.json).
pub(super) fn bash_unanswered_text(command: &str, ask: &Ask) -> String {
    if let Ask::Command(part) = ask {
        if !permission::hidden(part)
            && permission::command_parts(command)
                .iter()
                .any(|(text, piped)| *piped && text == part)
        {
            return pipe_approval(part);
        }
    }
    unanswered_text("Bash", ask)
}

/// The text a call that needs approval gets where nobody can be asked: print mode denies it
/// (fixtures/authorization/bash-default-deny-print.json, write-default-and-accept-edits-print.json
/// and settings/permission-ask-rules-print.json).
pub fn unanswered_text(tool: &str, ask: &Ask) -> String {
    // Each working directory quoted, comma-separated (probe evidence
    // e55720c8-0424-42ce-83e0-e30a2cce3910 with one; fixtures/settings/
    // add-dir-120x40-and-print.json, print-default-mode, with two).
    match ask {
        Ask::UnclearArithmetic => format!(
            "{UNCLEAR_ARITHMETIC} This requires explicit approval. A command that deletes \
             nothing can be sent again in plain syntax that bash and zsh both read, and that \
             is not a workaround. A command that deletes anything, by rm or any other means, \
             needs the user: do not send that part again."
        ),
        Ask::SuspiciousPath(path) => format!(
            "Ryuzi requested permissions to write to {}, which contains a suspicious Windows \
             path pattern that requires manual approval.",
            path.display()
        ),
        Ask::ShellPath {
            command,
            shown,
            working,
            ..
        } => inside_approval(&format!("{command} in '{shown}'"),working),
        Ask::ShellOutside {
            command,
            shown,
            working,
            ..
        } => {
            let preposition = match command.as_str() {
                "Input redirection" => "from",
                "Output redirection" => "to",
                _ => "in",
            };
            let subject = format!("{command} {preposition} '{shown}'");
            if matches!(command.as_str(), "mkdir" | "touch" | "rm" | "rmdir" | "mv" | "cp" | "tee" | "Output redirection") {
                return format!(
                    "{subject} needs approval. The path is outside the working directories for this session ({}). Allowing runs the command as written.",
                    listed(working)
                );
            }
            let action = permission::bash_action(command).unwrap_or("read files in");
            format!(
                "{subject} was blocked. For security, Ryuzi may only {action} the allowed working directories for this session: {}.",
                listed(working)
            )
        }
        Ask::ShellTraversal => "Path contains '..' traversal after a directory segment, which may follow a symlink outside the working directory".into(),
        Ask::OutsidePipe(first) => pipe_approval(first),
        Ask::EnvChdir(option) => format!("'env {option}' can't be checked before it runs"),
        Ask::FindAction(option) => format!(
            "find with '{option}' executes commands or modifies files — cannot be auto-allowed by a Bash(find:*) prefix rule"
        ),
        Ask::Command(part) if permission::command_substitution(part) => {
            "A nested command in this command can't be checked before it runs".into()
        }
        Ask::ShellFlags(command) => format!(
            "{command} with flags requires manual approval to ensure path safety. For security, \
             Ryuzi cannot automatically validate {command} commands that use flags, as some \
             flags like --target-directory=PATH can bypass path validation."
        ),
        Ask::Edit(path) => format!(
            "Ryuzi requested permissions to write to {}, but you haven't granted it yet.",
            path.display()
        ),
        Ask::Read(path) => format!(
            "Ryuzi requested permissions to read from {}, but you haven't granted it yet.",
            path.display()
        ),
        Ask::Worktree(question) => question.clone(),
        Ask::Workflow => workflow::REVIEW.to_owned(),
        Ask::Rule
        | Ask::Mcp
        | Ask::Skill { .. }
        | Ask::ToolSearch { .. }
        | Ask::WebSearch(_)
        | Ask::WebFetch { .. }
        | Ask::Command(_) => {
            format!(
                "Ryuzi requested permissions to use {tool}, but you haven't granted it yet.",
                tool = permission_tool(tool)
            )
        }
    }
}

/// A file as an Edit matches in it and saves it. The comparator reads the file with every CRLF
/// as LF, which is also what Read shows, and saves the edited text with CRLF line ends
/// throughout when CRLF line ends outnumber bare LF ones in the file's first 4096 UTF-16 units;
/// otherwise it saves the text as it stands, a CRLF in new_string included (static reading of
/// its bundle: chunk-z95m62s3.js `lineEndings`, chunk-h8q3eefp.js `!=="CRLF"`; not measured). A
/// Write saves its content as sent (chunk-apeq4vjx.js `savesTextAsSent`). A file that starts
/// with either UTF-16 byte-order mark keeps its bytes as they are.
pub(super) struct EditText {
    text: Vec<u8>,
    crlf: bool,
}

impl EditText {
    pub(super) fn of(bytes: &[u8]) -> Self {
        if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
            return Self {
                text: bytes.to_vec(),
                crlf: false,
            };
        }
        let (mut units, mut crlf, mut lf) = (0, 0, 0);
        for (at, &byte) in bytes.iter().enumerate() {
            // A continuation byte belongs to the units counted at its first byte.
            if byte & 0xC0 == 0x80 {
                continue;
            }
            if units >= 4096 {
                break;
            }
            units += if byte >= 0xF0 { 2 } else { 1 };
            if byte == b'\n' {
                match at > 0 && bytes[at - 1] == b'\r' {
                    true => crlf += 1,
                    false => lf += 1,
                }
            }
        }
        Self {
            text: replace_bytes(bytes, b"\r\n", b"\n"),
            crlf: crlf > lf,
        }
    }

    /// How many times `old` occurs in the text.
    pub(super) fn occurrences(&self, old: &str) -> usize {
        occurrences(&self.text, old.as_bytes())
    }

    /// The bytes to save for the text with every `old` replaced by `new`. Only the replacement
    /// is brought to LF; the text's own bytes, a lone CR before a line end included, are not
    /// read again.
    pub(super) fn replaced(&self, old: &str, new: &str) -> Vec<u8> {
        let text = replace_bytes(&self.text, old.as_bytes(), &self.lf(new.as_bytes()));
        self.line_ends(text)
    }

    /// The bytes to save for `text` in place of the file's own.
    pub(super) fn saved(&self, text: Vec<u8>) -> Vec<u8> {
        self.line_ends(self.lf(&text))
    }

    /// `new` as a CRLF file's text holds it, with every CRLF as LF; as sent in any other file.
    fn lf(&self, new: &[u8]) -> Vec<u8> {
        match self.crlf {
            true => replace_bytes(new, b"\r\n", b"\n"),
            false => new.to_vec(),
        }
    }

    /// `text` with the file's line ends: CRLF at every LF in a CRLF file.
    fn line_ends(&self, text: Vec<u8>) -> Vec<u8> {
        match self.crlf {
            true => replace_bytes(&text, b"\n", b"\r\n"),
            false => text,
        }
    }
}

/// How many times `needle` occurs in `haystack` without overlapping; none for an empty needle.
fn occurrences(haystack: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() {
        return 0;
    }
    let mut count = 0;
    let mut at = 0;
    while let Some(found) = find_bytes(&haystack[at..], needle) {
        count += 1;
        at += found + needle.len();
    }
    count
}

/// `haystack` with every non-overlapping occurrence of `needle` replaced by `with`.
fn replace_bytes(haystack: &[u8], needle: &[u8], with: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(haystack.len());
    let mut at = 0;
    while let Some(found) = find_bytes(&haystack[at..], needle).filter(|_| !needle.is_empty()) {
        out.extend_from_slice(&haystack[at..at + found]);
        out.extend_from_slice(with);
        at += found + needle.len();
    }
    out.extend_from_slice(&haystack[at..]);
    out
}

/// Where `needle` first occurs in `haystack`.
fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len().max(1))
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{call, Memory};
    use super::*;

    /// CRLF line ends are saved when they outnumber bare LF ones in the first 4096 UTF-16 units
    /// of the file; a tie, or a file with no line end there, saves as it stands.
    #[test]
    fn edit_text_counts_line_ends_in_the_first_4096_units() {
        assert!(EditText::of(b"a\r\nb\r\nc\n").crlf);
        assert!(!EditText::of(b"a\r\nb\n").crlf);
        assert!(!EditText::of(b"no line end").crlf);
        // 2048 bare LF fill the first 4096 units; the CRLF after them outnumber them in the
        // whole text but are not counted.
        let lf_first = format!("{}{}", "a\n".repeat(2048), "b\r\n".repeat(3000));
        assert!(!EditText::of(lf_first.as_bytes()).crlf);
        // 1365 CRLF and a one-unit character fill the first 4096 units; the bare LF after them
        // are not counted.
        let crlf_first = format!("{}\u{e9}{}", "a\r\n".repeat(1365), "b\n".repeat(2000));
        assert!(EditText::of(crlf_first.as_bytes()).crlf);
        let within = format!(
            "{}{}{}",
            "\u{e9}".repeat(4090),
            "\r\n".repeat(3),
            "\n".repeat(3)
        );
        assert!(EditText::of(within.as_bytes()).crlf);
        let past = format!("{}{}", "\u{e9}".repeat(4095), "\r\n".repeat(3));
        assert!(!EditText::of(past.as_bytes()).crlf);
        // A four-byte character is two units: after it, a CRLF whose LF is unit 4096 counts and
        // one whose LF is unit 4097 does not.
        let emoji_within = format!("{}\u{1F600}\r\n\n\n", "x".repeat(4092));
        assert!(EditText::of(emoji_within.as_bytes()).crlf);
        let emoji_past = format!("{}\u{1F600}\r\n", "x".repeat(4093));
        assert!(!EditText::of(emoji_past.as_bytes()).crlf);
        assert_eq!(EditText::of(b"a\r\nb\rc\n").text, b"a\nb\rc\n");
    }

    /// The bytes outside the replaced span change only by the file's line ends: a lone CR, also
    /// one before a CRLF, stays; a CRLF in new_string becomes one CRLF in a CRLF file.
    #[test]
    fn edit_text_keeps_the_bytes_around_the_replacement() {
        assert_eq!(
            EditText::of(b"a\r\r\nb\r\n").replaced("b", "B"),
            b"a\r\r\nB\r\n"
        );
        assert_eq!(
            EditText::of(b"a\rb\r\nc\r\n").replaced("c", "C"),
            b"a\rb\r\nC\r\n"
        );
        assert_eq!(EditText::of(b"a\rb\nc\n").replaced("c", "C"), b"a\rb\nC\n");
        let crlf = EditText::of(b"one\r\ntwo\r\n");
        assert_eq!(crlf.replaced("one\n", "1\r\n1b\n"), b"1\r\n1b\r\ntwo\r\n");
        assert_eq!(
            EditText::of(b"\r\n").saved(b"a\r\nb\n".to_vec()),
            b"a\r\nb\r\n"
        );
        let several = EditText::of(b"x\r\ny\r\nx\r\n");
        assert_eq!(several.occurrences("x\n"), 2);
        assert_eq!(
            several.replaced("x\n", "z\nz\n"),
            b"z\r\nz\r\ny\r\nz\r\nz\r\n"
        );
    }

    /// A file with no line end, or none at all, is saved as the edited text stands.
    #[test]
    fn edit_text_saves_a_file_without_line_ends_as_it_stands() {
        let line = EditText::of(b"abc");
        assert!(!line.crlf);
        assert_eq!(line.replaced("b", "\n"), b"a\nc");
        let empty = EditText::of(b"");
        assert!(!empty.crlf);
        assert_eq!(empty.occurrences("x"), 0);
        assert_eq!(empty.saved(b"a\r\nb\n".to_vec()), b"a\r\nb\n");
    }

    /// A file that starts with either UTF-16 byte-order mark keeps its bytes as they are.
    #[test]
    fn edit_text_leaves_utf16_files_byte_wise() {
        for bytes in [
            [0xFE, 0xFF, b'\r', b'\n', b'\r', b'\n'],
            [0xFF, 0xFE, b'\r', b'\n', b'\r', b'\n'],
        ] {
            let text = EditText::of(&bytes);
            assert!(!text.crlf, "{bytes:?}");
            assert_eq!(text.text, bytes, "{bytes:?}");
        }
    }

    /// fixtures/authorization/prompt-choice-wrap-120x40-80x24.json, folder160 and folder161: the
    /// folder choice is offered for a folder of at most 160 characters; past that, choice 2 is the
    /// rule for the command's first word.
    #[test]
    fn a_folder_over_160_characters_is_offered_as_a_rule() {
        let root = PathBuf::from(format!(r"D:\{}\ws", "p".repeat(27)));
        for (length, offered) in [(126, true), (127, false)] {
            let mut memory = Memory::default();
            let places = Places {
                working: vec![root.clone()],
                home: None,
            };
            let mut actions = Actions::new(Policy::default(), places, &mut memory);
            let d = "d".repeat(length);
            let mkdir = call(
                "t1",
                "Bash",
                &format!(r#"{{"command": "mkdir -p {d}/marker"}}"#),
            );
            let Check::Ask(question) = actions.check(&mkdir) else {
                panic!("mkdir needs approval")
            };
            let folder = root.join(&d);
            assert_eq!(folder.display().to_string().chars().count(), length + 34);
            match offered {
                true => assert_eq!(question.offer, Offer::Directory(folder)),
                false => assert_eq!(
                    question.offer,
                    Offer::Rule(Rule::parse("Bash(mkdir *)").unwrap())
                ),
            }
        }
    }

    fn assignment_places() -> Places {
        Places {
            working: vec![PathBuf::from(r"D:\p\ws")],
            home: None,
        }
    }

    /// What the prompt for the Bash `command` offers as its second choice, from no rule.
    fn offered(command: &str) -> Offer {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), assignment_places(), &mut memory);
        let input = serde_json::json!({ "command": command }).to_string();
        let Check::Ask(question) = actions.check(&call("t1", "Bash", &input)) else {
            panic!("{command} needs approval")
        };
        question.offer
    }

    /// The commands of `commands` that `rule`, saved for the Session, allows.
    fn allowed_by<'a>(rule: &Rule, commands: &[&'a str]) -> Vec<&'a str> {
        let mut policy = Policy::default();
        policy.add(permission::Kind::Allow, rule.clone(), Source::Session);
        let places = assignment_places();
        let allows = |command: &&str| {
            let decision = policy.decide(permission::Call::Bash(command), &places);
            matches!(decision, Decision::Allow(_))
        };
        commands.iter().copied().filter(allows).collect()
    }

    /// The comparator offers the assignments before a command as written, joined by a blank, and
    /// then the command's own prefix (chunk-apeq4vjx.js `ipe`, the assignments from
    /// chunk-10hp9tet.js `dr`): each rule allows its command and none outside its prefix.
    #[test]
    fn a_rule_behind_assignments_keeps_them_and_the_commands_own_prefix() {
        for (asked, rule, also, outside) in [
            (
                "A=1 B=two ./run.sh",
                "Bash(A=1 B=two ./run.sh *)",
                "A=1 B=two ./run.sh --fast",
                ["A=1 B=two rm -rf x", "A=1 B=two sh -c id", "./run.sh"],
            ),
            (
                r#"MSG="a b" ./run.sh"#,
                r#"Bash(MSG="a b" ./run.sh *)"#,
                r#"MSG="a b" ./run.sh --fast"#,
                [
                    r#"MSG="a b" rm -rf x"#,
                    "MSG=a rm -rf x",
                    r#"MSG="a b" sh -c id"#,
                ],
            ),
            (
                "NOTE='x y' COUNT+=2 ./run.sh",
                "Bash(NOTE='x y' COUNT+=2 ./run.sh *)",
                "NOTE='x y' COUNT+=2 ./run.sh --fast",
                [
                    "NOTE='x y' COUNT+=2 rm -rf x",
                    "NOTE='x y' rm -rf x",
                    "NOTE='x y' COUNT+=2 sh -c id",
                ],
            ),
            (
                "ITEMS[0]=a ./run.sh",
                "Bash(ITEMS[0]=a ./run.sh *)",
                "ITEMS[0]=a ./run.sh --fast",
                ["ITEMS[0]=a rm -rf x", "ITEMS[0]=a sh -c id", "./run.sh"],
            ),
            // A single command whose own prefix takes two words keeps both (chunk-apeq4vjx.js
            // `d9s`, as recorded without an assignment in prompt-option-clicks-120x40.json:
            // `npm run *` for `npm run build`).
            (
                "APP_MODE=test npm run build",
                "Bash(APP_MODE=test npm run *)",
                "APP_MODE=test npm run lint",
                [
                    "APP_MODE=test npm install x",
                    "APP_MODE=test rm -rf x",
                    "npm run build",
                ],
            ),
            (
                "APP_MODE=test git commit -m note",
                "Bash(APP_MODE=test git commit *)",
                "APP_MODE=test git commit -m other",
                [
                    "APP_MODE=test git push",
                    "APP_MODE=test sh -c id",
                    "git commit -m note",
                ],
            ),
        ] {
            let Offer::Rule(offered) = offered(asked) else {
                panic!("no rule offered for {asked}")
            };
            assert_eq!(offered, Rule::parse(rule).unwrap(), "{asked}");
            assert_eq!(allowed_by(&offered, &[asked, also]), [asked, also]);
            assert_eq!(allowed_by(&offered, &outside), [""; 0], "{asked}");
        }
    }

    /// In a compound command the comparator reads the assignments of each part with that part
    /// (chunk-apeq4vjx.js `Zod` calls `ipe` for each part): the part that is asked about keeps its
    /// own, and the assignments of another part are not offered.
    #[test]
    fn a_rule_for_one_part_keeps_that_parts_assignments() {
        for (asked, rule, outside) in [
            (
                "API_URL=https://example.invalid/a ./run.sh && ./other.sh",
                "Bash(API_URL=https://example.invalid/a ./run.sh *)",
                "API_URL=https://example.invalid/a rm -rf x",
            ),
            (
                "echo ok && API_URL=https://example.invalid/a ./run.sh",
                "Bash(API_URL=https://example.invalid/a ./run.sh *)",
                "API_URL=https://example.invalid/a sh -c id",
            ),
            (
                "API_URL=https://example.invalid/a ./run.sh | ./other.sh",
                "Bash(API_URL=https://example.invalid/a ./run.sh *)",
                "API_URL=https://example.invalid/a curl https://example.invalid/b",
            ),
            (
                "./other.sh; API_URL=https://example.invalid/a ./run.sh",
                "Bash(./other.sh *)",
                "rm -rf x",
            ),
        ] {
            let Offer::Rule(offered) = offered(asked) else {
                panic!("no rule offered for {asked}")
            };
            assert_eq!(offered, Rule::parse(rule).unwrap(), "{asked}");
            assert_eq!(allowed_by(&offered, &[outside]), [""; 0], "{asked}");
        }
    }

    /// Assignments with no command after them have no command prefix, and the comparator offers
    /// no prefix rule for them (chunk-apeq4vjx.js `ipe`: `commandPrefix:null` without a command
    /// node).
    #[test]
    fn assignments_alone_offer_no_rule() {
        for asked in ["API_URL=https://example.invalid/a", "A=1 B=two"] {
            assert_eq!(offered(asked), Offer::Nothing, "{asked}");
        }
    }

    /// Behind a wrapper whose command it reads (chunk-apeq4vjx.js `rMr`: `nice` from `nMr`, and
    /// `timeout`, `time`, `nohup` and `srun`, whose built-in specs in `J_n` have a command
    /// argument), the comparator offers the wrapper's words before that command as written and
    /// then the command's own prefix: each rule allows its command and no other behind the wrapper.
    #[test]
    fn a_rule_behind_a_wrapper_keeps_its_words_and_the_wrapped_commands_own_prefix() {
        for (asked, rule, also, outside) in [
            (
                "timeout 5 ./run.sh",
                "Bash(timeout 5 ./run.sh *)",
                "timeout 5 ./run.sh --fast",
                [
                    "timeout 5 rm -rf x",
                    "timeout 5 sh -c id",
                    "timeout 5 curl https://example.invalid/b",
                ],
            ),
            (
                "timeout 5s npm run build",
                "Bash(timeout 5s npm run *)",
                "timeout 5s npm run lint",
                [
                    "timeout 5s rm -rf x",
                    "timeout 5s sh -c id",
                    "timeout 5s curl https://example.invalid/b",
                ],
            ),
            (
                "nice ./run.sh",
                "Bash(nice ./run.sh *)",
                "nice ./run.sh --fast",
                [
                    "nice rm -rf x",
                    "nice sh -c id",
                    "nice curl https://example.invalid/b",
                ],
            ),
            (
                "nohup ./run.sh",
                "Bash(nohup ./run.sh *)",
                "nohup ./run.sh --fast",
                [
                    "nohup rm -rf x",
                    "nohup sh -c id",
                    "nohup curl https://example.invalid/b",
                ],
            ),
            (
                "srun ./run.sh",
                "Bash(srun ./run.sh *)",
                "srun ./run.sh --fast",
                [
                    "srun rm -rf x",
                    "srun sh -c id",
                    "srun curl https://example.invalid/b",
                ],
            ),
            // `ipe` keeps the assignments before the wrapper, and `rMr` reads a wrapper inside
            // another.
            (
                "A=1 timeout 5 ./run.sh",
                "Bash(A=1 timeout 5 ./run.sh *)",
                "A=1 timeout 5 ./run.sh --fast",
                [
                    "A=1 timeout 5 rm -rf x",
                    "A=1 timeout 5 sh -c id",
                    "A=1 timeout 5 curl https://example.invalid/b",
                ],
            ),
            (
                "nice timeout 5 ./run.sh",
                "Bash(nice timeout 5 ./run.sh *)",
                "nice timeout 5 ./run.sh --fast",
                [
                    "nice timeout 5 rm -rf x",
                    "nice timeout 5 sh -c id",
                    "nice curl https://example.invalid/b",
                ],
            ),
        ] {
            let Offer::Rule(offered) = offered(asked) else {
                panic!("no rule offered for {asked}")
            };
            assert_eq!(offered, Rule::parse(rule).unwrap(), "{asked}");
            assert_eq!(allowed_by(&offered, &[asked, also]), [asked, also]);
            assert_eq!(allowed_by(&offered, &outside), [""; 0], "{asked}");
        }
    }

    /// `time` gets `rMr`'s rule too, and it allows no other command behind `time`. Ryuzi's matcher
    /// also decides the command after the reserved word `time` alone (shell_lexing
    /// `opened_groups`), so no wildcard rule allows `time ./run.sh` itself, as `time *` did not
    /// before; the comparator's matcher allows it (`p4` tries the command as written and with
    /// `CA`'s `time` stripped).
    #[test]
    fn a_rule_behind_time_is_the_comparators_and_allows_no_other_command() {
        let asked = "time ./run.sh";
        let Offer::Rule(offered) = offered(asked) else {
            panic!("no rule offered for {asked}")
        };
        assert_eq!(offered, Rule::parse("Bash(time ./run.sh *)").unwrap());
        let outside = [
            "time rm -rf x",
            "time sh -c id",
            "time curl https://example.invalid/b",
        ];
        assert_eq!(allowed_by(&offered, &outside), [""; 0]);
    }

    /// `rMr` reads `nice`'s options (`-n 10`, `-10`) only to skip them, so its rule names `nice`
    /// and the command's own prefix without them. That rule does not allow the asked command
    /// itself, in the comparator either (its matcher tries the command as written and with `CA`'s
    /// wrappers stripped), and it allows no other command behind `nice`.
    #[test]
    fn a_rule_behind_nice_leaves_out_its_options_as_the_comparator_does() {
        for (asked, rule, allowed, outside) in [
            (
                "nice -n 10 ./run.sh",
                "Bash(nice ./run.sh *)",
                ["nice ./run.sh", "nice ./run.sh --fast"],
                [
                    "nice -n 10 rm -rf x",
                    "nice -n 10 sh -c id",
                    "nice curl https://example.invalid/b",
                ],
            ),
            (
                "nice -10 npm test",
                "Bash(nice npm test *)",
                ["nice npm test", "nice npm test --watch"],
                ["nice -10 rm -rf x", "nice sh -c id", "nice npm install x"],
            ),
        ] {
            let Offer::Rule(offered) = offered(asked) else {
                panic!("no rule offered for {asked}")
            };
            assert_eq!(offered, Rule::parse(rule).unwrap(), "{asked}");
            assert_eq!(allowed_by(&offered, &allowed), allowed);
            assert_eq!(allowed_by(&offered, &[asked]), [""; 0], "{asked}");
            assert_eq!(allowed_by(&offered, &outside), [""; 0], "{asked}");
        }
    }

    /// Where the comparator's rule would end in a wrapper's own words, and so allow any command
    /// after them, Ryuzi offers none: `env`, `sudo` and `stdbuf`, whose command `rMr` does not
    /// read (`d9s` offers `env A=x *`, `env *`, `sudo *`, `stdbuf *` and `timeout 5 env A=x *`);
    /// an option before the wrapped command, since `rMr` counts the words before it by position
    /// (`timeout 5 *`, `timeout 5 10 *`, `time -p *`, `nohup -- *`, `srun -n 4 *`); a wrapper with
    /// no command (`timeout *`, `nice *`); and wrappers nested past `ipe`'s depth, for which it
    /// has no prefix.
    #[test]
    fn a_rule_that_would_allow_any_command_behind_a_wrapper_is_not_offered() {
        for asked in [
            "env A=x ./run.sh",
            "env ./run.sh",
            "sudo ./run.sh",
            "stdbuf -oL ./run.sh",
            "timeout 5 env A=x ./run.sh",
            "timeout --preserve-status 5 ./run.sh",
            "timeout -k 5 10 ./run.sh",
            "time -p ./run.sh",
            "nohup -- ./run.sh",
            "srun -n 4 ./run.sh",
            "timeout 5",
            "nice",
            "nice nice nice ./run.sh",
        ] {
            assert_eq!(offered(asked), Offer::Nothing, "{asked}");
        }
    }

    /// In a compound command the asked part behind a wrapper keeps the wrapper and its command.
    #[test]
    fn a_rule_for_a_wrapped_part_keeps_the_wrapper() {
        for (asked, rule, outside) in [
            (
                "timeout 5 ./run.sh && ./other.sh",
                "Bash(timeout 5 ./run.sh *)",
                "timeout 5 rm -rf x",
            ),
            (
                "echo ok && nice ./run.sh",
                "Bash(nice ./run.sh *)",
                "nice sh -c id",
            ),
        ] {
            let Offer::Rule(offered) = offered(asked) else {
                panic!("no rule offered for {asked}")
            };
            assert_eq!(offered, Rule::parse(rule).unwrap(), "{asked}");
            assert_eq!(allowed_by(&offered, &[outside]), [""; 0], "{asked}");
        }
    }

    /// option-label-urls-120x40.json, permission_plain: behind an assignment the comparator offers
    /// the assignment and the command's own prefix (chunk-apeq4vjx.js `ipe`), so its rule allows no
    /// other command there.
    #[test]
    fn a_rule_offered_behind_an_assignment_allows_no_other_command() {
        let places = Places {
            working: vec![PathBuf::from(r"D:\p\ws")],
            home: None,
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places.clone(), &mut memory);
        let asked = "API_URL=https://example.invalid/a ./run.sh";
        let input = format!(r#"{{"command": "{asked}"}}"#);
        let Check::Ask(question) = actions.check(&call("t1", "Bash", &input)) else {
            panic!("the script needs approval")
        };
        let Offer::Rule(rule) = question.offer else {
            panic!("no rule offered: {:?}", question.offer)
        };
        let mut policy = Policy::default();
        policy.add(permission::Kind::Allow, rule.clone(), Source::Session);
        let allowed = |command: &&str| {
            let decision = policy.decide(permission::Call::Bash(command), &places);
            matches!(decision, Decision::Allow(_))
        };
        assert!(allowed(&asked));
        let others = [
            "API_URL=https://example.invalid/a rm -rf x",
            "API_URL=https://example.invalid/a curl https://example.invalid/b",
            "API_URL=https://example.invalid/a sh -c id",
        ];
        let others: Vec<_> = others.into_iter().filter(allowed).collect();
        assert!(others.is_empty(), "{rule:?} allows {others:?}");
    }

    /// A reopened Session tells by the result's text alone how a call that did not run was refused:
    /// two denials are marked as an input check's error, and some checks' errors are not marked.
    #[test]
    fn a_result_tells_how_its_call_was_refused() {
        let told = |tool: &str, content: &str| match refusal(tool, content) {
            Report::Refused => "refused",
            Report::Denied => "denied",
            Report::Declined => "declined",
            other => panic!("{tool}: {other:?}"),
        };
        for tool in ["Read", "Write", "Edit", "Bash", "WebFetch"] {
            for denial in [Denial::Path, Denial::ReadRule, Denial::DontAsk] {
                let text = denial_text(tool, &denial);
                assert_eq!(told(tool, &text), "denied", "{text}");
            }
            let check = "<tool_use_error>InputValidationError: x</tool_use_error>";
            assert_eq!(told(tool, check), "refused");
        }
        for tool in ["Write", "Edit", "NotebookEdit"] {
            assert_eq!(told(tool, STALE), "refused");
            assert_eq!(told(tool, NOT_APPLIED), "refused");
        }
        assert_eq!(told("Read", MISSING_FILE), "refused");
        assert_eq!(told("TaskUpdate", "Task #7 not found"), "refused");
        assert_eq!(told("Bash", STALE), "denied");
        assert_eq!(told("AskUserQuestion", DECLINED), "declined");
    }
}
