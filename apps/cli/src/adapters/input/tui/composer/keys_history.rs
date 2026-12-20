//! What a key or an edit does to the composer: the draft keys, the Ctrl+C, Ctrl+D and Esc
//! windows, and this launch's history that Up and Down recall.

use super::super::keys::Name;
use super::*;

impl Composer {
    /// Acts on `input` at `now`, on a screen `rows` high whose draft wraps at `width` cells.
    pub fn handle(&mut self, input: Input, now: Instant, width: usize, rows: usize) -> Vec<Effect> {
        self.expire(now);
        if input != Input::Key(Key::Esc) {
            self.empty_esc = None;
        }
        let lines = self.draft.lines();
        let before = self.draft.text();
        let held = std::mem::take(&mut self.typing) && matches!(input, Input::Key(Key::Char(_)));
        let recall = matches!(input, Input::Key(Key::Up | Key::Down));
        self.undo_owed.get_or_insert_with(|| self.draft.clone());
        let replacement = self.replaced_prompt.take();
        let (effects, refresh) = match (input, replacement) {
            (Input::Key(Key::Enter), Some(old)) => {
                let history = vec![Effect::History(format!("/{}", old.typed).as_str().into())];
                (
                    self.run(&old.command, &old.typed, "", history)
                        .unwrap_or_default(),
                    true,
                )
            }
            (Input::Key(Key::Tab), Some(old)) => {
                self.draft.set(&format!("/{} ", old.typed), true);
                self.completed_prompt = Some(old);
                (Vec::new(), true)
            }
            (Input::Key(key), old) => {
                if !matches!(key, Key::Up | Key::Down)
                    || !matches!(self.list, Some(List::Commands { .. }))
                {
                    self.replaced_prompt = old;
                }
                if let Some(effects) = self.vim_key(key, now, width) {
                    (effects, true)
                } else {
                    let taken = match self.list_key(key, now) {
                        Some(taken) => taken,
                        None => (self.key(key, now, width), true),
                    };
                    self.vim_typed(key, now);
                    taken
                }
            }
            (Input::Paste(text), old) => {
                self.vim_pasted();
                self.replaced_prompt = old;
                self.paste(&text, now, rows);
                (Vec::new(), true)
            }
        };
        // A change is one undo step once the write it was typed in ends; recalling the history
        // keeps none. A submit forgets the steps and brings the stashed draft back.
        if !(refresh && held) {
            let owed = self.undo_owed.take();
            if let Some(owed) = owed.filter(|owed| !recall && owed.text() != self.draft.text()) {
                self.keep_undo(owed, now);
            }
        }
        if effects
            .iter()
            .any(|effect| matches!(effect, Effect::Submit(_)))
        {
            self.forget_undo();
            self.restore_stash(now);
        }
        if refresh && held {
            self.owed.get_or_insert(before);
        } else if refresh {
            let before = self.owed.take().unwrap_or(before);
            if !self.emoji_disabled {
                emoji::replace(&mut self.draft, &before);
            }
            let edited = self.draft.text() != before;
            if edited {
                self.replaced_prompt = None;
                self.dismissed = false;
            }
            self.refresh(edited, now);
            self.end_clearing_for_redrawn_list(edited);
        }
        self.update_hints(lines, now);
        effects
            .into_iter()
            .filter(|effect| match effect {
                Effect::History(text) if self.history.last() == Some(text) => false,
                Effect::History(text) => {
                    self.history.push(text.clone());
                    self.history_at.push(now);
                    true
                }
                _ => true,
            })
            .collect()
    }

    pub fn edited(&mut self, result: Result<String, String>, now: Instant) {
        self.expire(now);
        let text = match result {
            Ok(text) => text,
            Err(message) => {
                self.notices.push(Entry::Notice(message));
                return;
            }
        };
        let lines = self.draft.lines();
        self.draft.edited(&text);
        self.replaced_prompt = None;
        self.dismissed = false;
        self.browsing = None;
        self.paste_hint = None;
        self.refresh(true, now);
        self.end_clearing_for_redrawn_list(true);
        self.update_hints(lines, now);
    }

    /// An edit that draws an argument list again ends the armed clearing. No recording shows Esc
    /// on an argument list; after that redraw, the Esc that closes the list arms clearing as an
    /// ordinary first Esc does, with its prompt drawn, and the following Esc clears. An ordinary
    /// draft's hold is not changed.
    fn end_clearing_for_redrawn_list(&mut self, edited: bool) {
        if !matches!(self.list, Some(List::Choices { .. })) {
            self.redrawn_clearing = false;
            return;
        }
        if edited && self.esc.take().is_some() {
            self.redrawn_clearing = true;
        }
    }

    pub(super) fn update_hints(&mut self, lines: usize, now: Instant) {
        if self.draft.is_empty() {
            self.prefilled = None;
        }
        let editor = self.editor_hint;
        match self.draft.lines() {
            1 => self.editor_hint = None,
            _ if lines == 1 => self.editor_hint = Some(now),
            _ => {}
        }
        if self.editor_hint != editor {
            self.restart_effort(now);
        }
        // The paste hint ends with its placeholder: cleared, deleted or edited.
        let text = self.draft.text();
        self.paste_hint = self
            .paste_hint
            .take()
            .filter(|(number, _)| self.draft.pastes().any(|(id, _)| id == *number));
        if self.completed_prompt.as_ref().is_some_and(|completion| {
            text.strip_prefix('/')
                .and_then(|line| line.split_whitespace().next())
                .is_none_or(|name| name != completion.typed)
        }) {
            self.completed_prompt = None;
        }
        // A cleared draft, by Ctrl+C, Esc twice or a command, leaves the history.
        if text.is_empty() {
            self.browsing = None;
        }
    }

    fn key(&mut self, key: Key, now: Instant, width: usize) -> Vec<Effect> {
        // Kr handles Shift+Escape and Shift+Return only in the draft. Ctrl+Return
        // belongs to chat:sendNow and has no fallback if the binding did not match.
        let key = match key {
            Key::Modified(d) if d.name == Name::Return && d.ctrl => return Vec::new(),
            Key::Modified(d) if d.name == Name::Return && d.shift => Key::MetaEnter,
            Key::Modified(d) if d.name == Name::Escape && self.list_open() => return Vec::new(),
            _ => key.handler(),
        };
        let draft = &mut self.draft;
        match key {
            Key::CtrlC => {
                if self.exit.is_some_and(|(key, _)| key == ExitKey::CtrlC) {
                    self.exit = None;
                    return vec![Effect::Exit];
                }
                // The Esc window, and its notice, run out on their own.
                draft.clear();
                self.exit = Some((ExitKey::CtrlC, now));
            }
            Key::CtrlD if !draft.is_empty() => draft.delete(),
            Key::CtrlD => {
                if self.exit.is_some_and(|(key, _)| key == ExitKey::CtrlD) {
                    return vec![Effect::Exit];
                }
                self.exit = Some((ExitKey::CtrlD, now));
            }
            // Esc on an empty draft draws nothing, also while a second Ctrl+C or Ctrl+D would
            // exit; on a draft typed after Ctrl+C within the Esc window it is the second press
            // (fixtures/terminal/esc-window-ctrlc-120x40.json).
            // rewind-picker-open-cancel-120x40.json: no hint on the first press.
            // In shell mode Esc and Backspace on an empty draft leave it
            // (fixtures/terminal/composer-shell-mode-120x40.json, cx-bang-leave).
            Key::Esc | Key::Backspace if self.shell && draft.is_empty() => self.shell = false,
            Key::Esc if draft.is_empty() => {
                if self.exit.is_none() && self.empty_esc.replace(now).is_some() {
                    self.empty_esc = None;
                    return vec![Effect::Rewind];
                }
            }
            Key::Esc if self.esc.is_some() => {
                let text = draft.snapshot(false, false);
                draft.clear();
                self.esc = None;
                self.restart_effort(now);
                return vec![Effect::History(text)];
            }
            Key::Esc => {
                self.esc = Some(now);
                self.restart_effort(now);
            }
            Key::Enter => return self.enter(),
            Key::Newline => draft.insert("\n"),
            Key::CtrlG => return vec![Effect::EditDraft],
            // A '!' that starts an empty draft enters shell mode and is not typed.
            Key::Char('!') if !self.shell && draft.is_empty() => self.shell = true,
            Key::Char(c) => draft.insert(c.encode_utf8(&mut [0; 4])),
            Key::CtrlA => draft.move_to_line_start(),
            Key::CtrlU => {
                let start = draft.line_start();
                if start < draft.cursor() {
                    draft.replace_before_cursor(start, "");
                    // The deletion hint replaces the restore notice (composer-stash-replacement).
                    self.post_key_notice(
                        "ctrl+y to paste deleted text",
                        now,
                        Duration::from_secs(5),
                    );
                }
            }
            Key::Backspace => draft.backspace(),
            Key::Delete => draft.delete(),
            Key::Left => draft.left(),
            Key::Right => draft.right(),
            Key::Up => {
                if !draft.up(width) {
                    self.history_up();
                }
            }
            Key::Down => {
                if !draft.down(width) {
                    self.history_down();
                }
            }
            Key::Home => draft.home(width),
            Key::End => draft.end(width),
            Key::Meta('b') => draft.word_left(),
            Key::Meta('f') => draft.word_right(),
            Key::Meta('d') => draft.delete_word_after(),
            Key::MetaBackspace => draft.delete_word_before(),
            Key::MetaEnter if draft.before_cursor() == Some('\\') => return self.enter(),
            Key::MetaEnter => draft.insert("\n"),
            // meta-p opens the model picker, which waits for the Active Model (ADR 0018). The
            // shell takes Shift+Tab before the composer, for the mode cycle.
            // Tab takes a shell draft's suggestion from the history
            // (fixtures/terminal/composer-shell-tab-and-silent-120x40.json, tab).
            Key::Tab if self.shell => {
                if let Some(rest) = self.shell_suggestion() {
                    self.draft.insert(&rest);
                }
            }
            Key::Tab
            | Key::BackTab
            | Key::CtrlHome
            | Key::CtrlEnd
            | Key::PageUp
            | Key::PageDown
            | Key::WheelUp
            | Key::WheelDown
            | Key::CtrlP
            | Key::CtrlR
            | Key::CtrlN
            | Key::CtrlB
            | Key::CtrlO
            | Key::CtrlE
            | Key::CtrlT
            | Key::SendNow
            | Key::Meta(_)
            | Key::Modified(_)
            | Key::Other(_) => {}
        }
        Vec::new()
    }

    /// Up on the draft's first row: the next older entry of this launch's history in place of the
    /// draft, with the cursor at its end; the draft is kept to come back to.
    pub(super) fn history_up(&mut self) {
        let index = self.browsing.as_ref().map_or(0, |browse| browse.index) + 1;
        let recalled = self.recalled();
        let Some(entry) = recalled.len().checked_sub(index).map(|at| recalled[at]) else {
            return;
        };
        // Paste recall is unmeasured. Keep the original spans and text with each history entry.
        let entry = self.recall(entry);
        let completion = self.completed_prompt.take();
        let (saved, saved_completion) = match self.browsing.take() {
            Some(browse) => (browse.saved, browse.saved_completion),
            None => (
                (!self.draft.text().trim().is_empty()).then(|| self.draft.clone()),
                completion,
            ),
        };
        self.draft = entry;
        self.browsing = Some(Browse {
            index,
            saved,
            saved_completion,
            entry: self.draft.text(),
        });
    }

    /// Down on the draft's last row while an entry is shown: the next newer entry, or the kept
    /// draft after the newest, with the cursor at its start.
    pub(super) fn history_down(&mut self) {
        let Some(browse) = self.browsing.take() else {
            return;
        };
        self.completed_prompt = None;
        if browse.index == 1 {
            self.completed_prompt = browse.saved_completion;
            self.draft = browse.saved.unwrap_or_default();
            self.draft.rewind();
            return;
        }
        let index = browse.index - 1;
        let recalled = self.recalled();
        self.draft = self.recall(recalled[recalled.len() - index]);
        self.draft.rewind();
        self.browsing = Some(Browse {
            index,
            entry: self.draft.text(),
            ..browse
        });
    }

    /// The places in the history of the entries Up recalls in the draft's mode: the shell
    /// commands, which start with '!', in shell mode, the others otherwise
    /// (fixtures/terminal/composer-shell-history-120x40.json).
    fn recalled(&self) -> Vec<usize> {
        (0..self.history.len())
            .filter(|&at| self.history[at].text().starts_with('!') == self.shell)
            .collect()
    }

    /// The history entry at `at` as the draft shows it: a shell command without its '!'.
    fn recall(&self, at: usize) -> Draft {
        let entry = &self.history[at];
        match self.shell {
            true => entry.text()[1..].into(),
            false => entry.clone(),
        }
    }

    /// Whether the draft is in shell mode.
    pub fn shell_mode(&self) -> bool {
        self.shell
    }

    /// Puts `command` back in the draft in shell mode, with the cursor at its end: a running
    /// command Esc stopped (fixtures/terminal/composer-shell-escape-120x40.json).
    pub fn restore_shell(&mut self, command: &str) {
        if self.draft.is_empty() {
            self.shell = true;
            self.draft = command.into();
        }
    }

    /// The shell commands of the prompt history file, newest first, which shell drafts are
    /// completed from.
    pub fn set_shell_commands(&mut self, commands: Vec<String>) {
        self.shell_commands = commands;
    }

    /// The rest of the newest shell command that starts with a shell draft of at least two
    /// characters and is longer, with the cursor at the draft's end: this launch's commands
    /// first, then the history file's (chunk-7efwbsvy.js, `tit`;
    /// fixtures/terminal/composer-shell-tab-and-silent-120x40.json, tab).
    pub fn shell_suggestion(&self) -> Option<String> {
        if !self.shell {
            return None;
        }
        let text = self.draft.text();
        if text.chars().count() < 2 || text.trim().is_empty() {
            return None;
        }
        if self.draft.cursor() != text.chars().count() {
            return None;
        }
        let typed = self
            .history
            .iter()
            .rev()
            .filter_map(|entry| Some(entry.text().strip_prefix('!')?.trim().to_owned()));
        typed
            .chain(self.shell_commands.iter().cloned())
            .find(|command| command.starts_with(&text) && *command != text)
            .map(|command| command[text.len()..].to_owned())
    }

    /// The label of the upper rule while a history entry is shown unedited: its place counted
    /// from the oldest, of all (fixtures/terminal/composer-keys-queued-120x40.json).
    pub fn history_label(&self) -> Option<String> {
        let browse = self.browsing.as_ref()?;
        let total = self.recalled().len();
        (self.draft.text() == browse.entry)
            .then(|| format!("History {}/{total}", total + 1 - browse.index))
    }
}
