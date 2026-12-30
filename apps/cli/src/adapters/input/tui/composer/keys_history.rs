//! What a key or an edit does to the composer: the draft keys, the Ctrl+C, Ctrl+D and Esc
//! windows, and this launch's history that Up and Down recall.

use super::super::keys::Name;
use super::*;

impl Composer {
    /// Advance past reads known to have been handled. A timer wake alone cannot do this.
    fn expire_presses(&mut self, read: Instant) {
        self.last_exit = self.last_exit.filter(|(_, at)| read < *at + EXIT_WINDOW);
        self.last_esc = self.last_esc.filter(|at| read < *at + ESC_WINDOW);
        self.empty_esc = self.empty_esc.filter(|at| read < *at + ESC_WINDOW);
    }

    /// Recording steps separated by idle time have no queued keys.
    #[cfg(test)]
    pub(in super::super) fn idle_until(&mut self, at: Instant) {
        self.expire(at);
        self.expire_presses(at);
    }

    #[cfg(test)]
    pub fn handle(&mut self, input: Input, now: Instant, width: usize, rows: usize) -> Vec<Effect> {
        self.handle_read(input, now, now, width, rows)
    }

    /// Compare presses at read time and start visible hints at dispatch.
    pub fn handle_read(
        &mut self,
        input: Input,
        read: Instant,
        now: Instant,
        width: usize,
        rows: usize,
    ) -> Vec<Effect> {
        self.expire(now);
        self.expire_presses(read);
        if input != Input::Key(Key::Esc) {
            self.empty_esc = None;
        }
        let lines = self.draft.lines();
        let before = self.draft.text();
        let vim_before = self.vim_mode();
        let held = std::mem::take(&mut self.typing) && matches!(input, Input::Key(Key::Char(_)));
        let recall = matches!(
            input,
            Input::Key(Key::Up | Key::Down | Key::CtrlP | Key::CtrlN)
        );
        let browsing = self.browsing.is_some();
        self.undo_owed.get_or_insert_with(|| self.draft.clone());
        // Right after an image's chip a typed character that is not a space or closing
        // punctuation comes after a space; any input ends that (chunk-7efwbsvy.js `SA`, chunk-
        // xxmeht65.js `q2i` and `yAr`; fixtures/terminal/image-paste-120x40.json, follow).
        if std::mem::take(&mut self.follows_chip) {
            if let Input::Key(Key::Char(c)) = &input {
                let spaced = !c.is_whitespace() && !".,?!:;)]".contains(*c);
                if spaced && self.vim_mode().is_none_or(|mode| mode == "INSERT") {
                    self.draft.insert(" ");
                }
            }
        }
        // Only the key right after a vertical move continues it.
        let vertical = self.vertical.take();
        let entered = input == Input::Key(Key::Enter);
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
                if !matches!(key, Key::Up | Key::Down | Key::CtrlP | Key::CtrlN)
                    || !matches!(self.list, Some(List::Commands { .. }))
                {
                    self.replaced_prompt = old;
                }
                if let Some(effects) = self.vim_key(key, read, width) {
                    (effects, true)
                } else {
                    let taken = match self.list_key(key, read, now) {
                        Some(taken) => taken,
                        None => (self.key(key, read, now, width, vertical), true),
                    };
                    self.vim_typed(key, read);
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
            let edited = self.vim_repeat_edited();
            let changed = |owed: &Draft| edited || owed.text() != self.draft.text();
            if let Some(owed) = owed.filter(|owed| !recall && changed(owed)) {
                let own = self.vim_undo_step(vim_before);
                self.keep_undo(owed, now, own);
            }
        }
        self.vim_mode_after(vim_before);
        if effects.iter().any(|it| matches!(it, Effect::Submit(_))) {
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
            // The kept draft that Down brings back after the newest entry draws no no-match row
            // until it is typed in (fixtures/terminal/suggestion-queue-keys-120x40.json, lists,
            // nomatch-n). No recording shows a recalled entry without one.
            let kept = browsing && self.browsing.is_none();
            if recall && kept && edited && matches!(self.list, Some(List::NoMatch)) {
                self.list = None;
            }
            self.end_clearing_for_redrawn_list(edited);
        }
        self.update_hints(lines, now);
        // What Ctrl+C cleared comes before the line sent after it
        // (fixtures/background/draft-interrupt-120x40.json, idle-one-upsent).
        if entered && effects.iter().any(|it| matches!(it, Effect::History(_))) {
            self.recall_cleared();
        }
        self.keep_history(effects, now)
    }

    /// Keeps the lines that `effects` put in the history at `now`, for Up and Ctrl+R. Those not
    /// to be kept, or kept last, go no further.
    pub(super) fn keep_history(&mut self, effects: Vec<Effect>, now: Instant) -> Vec<Effect> {
        let submitted = effects.iter().any(|it| matches!(it, Effect::Submit(_)));
        effects
            .into_iter()
            .filter(|effect| match effect {
                Effect::History(text) if enter_run_menu::kept_out(text) => false,
                Effect::History(text) => self.remember(text, submitted, now),
                _ => true,
            })
            .collect()
    }

    /// Keeps `text` for Up and Ctrl+R. Whether it is not the line kept last.
    fn remember(&mut self, text: &Draft, submitted: bool, now: Instant) -> bool {
        let new = self.history.last() != Some(text);
        if new {
            self.history.push(text.clone());
            self.history_at.push(now);
        }
        self.forget_cleared(Some(text));
        self.recall_order.push(Recall::Line {
            at: self.history.len() - 1,
            submitted,
        });
        new
    }

    /// The draft Ctrl+C cleared joins what Up recalls, unless the history keeps no such line or
    /// has it as its last (chunk-n6c43ec6.js `keepClearedDraft`).
    fn recall_cleared(&mut self) {
        let line = match self.cleared.take() {
            Some((draft, true)) => format!("!{}", draft.text()).as_str().into(),
            Some((draft, false)) => draft.snapshot(false, false),
            None => return,
        };
        if !enter_run_menu::kept_out(&line) && self.history.last() != Some(&line) {
            self.forget_cleared(Some(&line));
            self.recall_order.push(Recall::Cleared(line));
        }
    }

    /// Up recalls no cleared draft that reads `line` anymore, or none at all: they are of the
    /// Session they were typed in.
    pub(in super::super) fn forget_cleared(&mut self, line: Option<&Draft>) {
        if line.is_none() {
            self.cleared = None;
        }
        self.recall_order.retain(|entry| match entry {
            Recall::Cleared(draft) => line.is_some_and(|line| line != draft),
            Recall::Line { .. } => true,
        });
    }

    pub fn edited(&mut self, result: Result<String, String>, now: Instant) {
        self.expire(now);
        self.expire_presses(now);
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
        if edited {
            self.esc = None;
            if self.last_esc.take().is_some() {
                self.redrawn_clearing = true;
            }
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

    fn key(
        &mut self,
        key: Key,
        read: Instant,
        now: Instant,
        width: usize,
        vertical: Option<Vertical>,
    ) -> Vec<Effect> {
        // Kr handles Shift+Escape and Shift+Return only in the draft. Ctrl+Return
        // belongs to chat:sendNow and has no fallback if the binding did not match.
        let key = match key {
            Key::Modified(d) if d.name == Name::Return && d.ctrl => return Vec::new(),
            Key::Modified(d) if d.name == Name::Return && d.shift => Key::MetaEnter,
            Key::Modified(d) if d.name == Name::Escape && self.list_open() => return Vec::new(),
            _ => key.handler(),
        };
        // Any key but one that deletes text for Ctrl+Y, and Ctrl+Y itself, ends the run of
        // deletions that add to one text (chunk-vd2jpngb.js `Ur`, `vn` and `Ln`).
        let kills = matches!(
            key,
            Key::CtrlK | Key::CtrlU | Key::CtrlW | Key::CtrlY | Key::Meta('d') | Key::MetaBackspace
        );
        if !kills {
            self.killed.interrupt();
        }
        let draft = &mut self.draft;
        match key {
            Key::CtrlC => {
                if self.last_exit.is_some_and(|(key, _)| key == ExitKey::CtrlC) {
                    self.last_exit = None;
                    self.exit = None;
                    return vec![Effect::Exit];
                }
                // The Esc window, and its notice, run out on their own.
                self.last_exit = Some((ExitKey::CtrlC, read));
                self.exit = Some((ExitKey::CtrlC, now));
                self.clear_and_hold();
            }
            Key::CtrlD if !draft.is_empty() => draft.delete(),
            Key::CtrlD => {
                if self.last_exit.is_some_and(|(key, _)| key == ExitKey::CtrlD) {
                    self.last_exit = None;
                    return vec![Effect::Exit];
                }
                self.last_exit = Some((ExitKey::CtrlD, read));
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
                if self.last_exit.is_none() && self.empty_esc.replace(read).is_some() {
                    self.empty_esc = None;
                    return vec![Effect::Rewind];
                }
            }
            Key::Esc if self.last_esc.is_some() => {
                let text = draft.snapshot(false, false);
                draft.clear();
                self.last_esc = None;
                self.esc = None;
                self.restart_effort(now);
                // The reference reads a cleared shell draft with its '!' (`P$t`,
                // chunk-7efwbsvy.js).
                if self.shell && secret::holds(&text.text()) {
                    return Vec::new();
                }
                return vec![Effect::History(text)];
            }
            Key::Esc => {
                self.last_esc = Some(read);
                self.esc = Some(now);
                self.restart_effort(now);
            }
            Key::Enter => return self.enter(now),
            Key::Newline => draft.insert("\n"),
            Key::CtrlG => return vec![Effect::EditDraft],
            // A '!' that starts an empty draft enters shell mode and is not typed.
            Key::Char('!') if !self.shell && draft.is_empty() => self.shell = true,
            Key::Char(c) => draft.insert(c.encode_utf8(&mut [0; 4])),
            Key::CtrlA => draft.move_to_line_start(),
            Key::CtrlU => {
                let killed = draft.kill_to_row_start(width);
                // The deletion hint, for three UTF-16 units or more, replaces the restore notice
                // (chunk-vd2jpngb.js Sn; composer-stash-replacement, composer-kill-yank).
                if killed.text().encode_utf16().count() >= 3 {
                    self.post_key_notice(
                        "ctrl+y to paste deleted text",
                        now,
                        Duration::from_secs(5),
                    );
                }
                self.killed.kill(killed, true);
            }
            Key::CtrlK => {
                let killed = draft.kill_to_row_end(width);
                self.killed.kill(killed, false);
            }
            Key::CtrlW => {
                let killed = draft.kill_word_before();
                self.killed.kill(killed, true);
            }
            Key::CtrlY => {
                if let Some(killed) = self.killed.yank() {
                    draft.put_back(killed);
                }
            }
            Key::Backspace => draft.backspace(),
            Key::Delete => draft.delete(),
            Key::Left => draft.left(),
            Key::Right => draft.right(),
            // Ctrl+P and Ctrl+N are Up and Down: they move in the draft and recall the history
            // only on its first or last row (chunk-vd2jpngb.js `Dr`, `kn` and `An`;
            // fixtures/terminal/multiline-history-keys-120x40.json). A footer link leaves focus
            // in the draft (footer-badges-120x40, alt).
            Key::Up | Key::CtrlP => self.vertical(true, vertical, width),
            Key::Down | Key::CtrlN => self.vertical(false, vertical, width),
            Key::Home => draft.home(width),
            Key::End => draft.end(width),
            Key::Meta('b') => draft.word_left(),
            Key::Meta('f') => draft.word_right(),
            Key::Meta('d') => {
                let killed = draft.delete_word_after();
                self.killed.kill(killed, false);
            }
            Key::MetaBackspace => {
                let killed = draft.delete_word_before();
                self.killed.kill(killed, true);
            }
            Key::MetaEnter if draft.before_cursor() == Some('\\') => return self.enter(now),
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
            | Key::CtrlR
            | Key::CtrlB
            | Key::CtrlO
            | Key::CtrlE
            | Key::CtrlT
            | Key::SendNow
            | Key::Mouse(_)
            | Key::Meta(_)
            | Key::Modified(_)
            | Key::Other(_) => {}
        }
        Vec::new()
    }

    /// Ctrl+C clears the draft and holds it for Up; one it held before joins the history. A draft of
    /// blanks, and a history entry shown unedited, are not held (chunk-7efwbsvy.js `holdCleared`;
    /// fixtures/background/draft-interrupt-120x40.json, idle-one-uptwice and agent-blank-up).
    fn clear_and_hold(&mut self) {
        let holds = !self.draft.text().trim().is_empty() && self.history_label().is_none();
        let draft = std::mem::take(&mut self.draft);
        if holds {
            self.recall_cleared();
            self.cleared = Some((draft, self.shell));
        }
    }

    /// Whether Up or Ctrl+P brings back the draft Ctrl+C cleared.
    pub(in super::super) fn brings_cleared_back(&self) -> bool {
        self.draft.is_empty() && self.cleared.is_some()
    }

    /// Up or Down: to the row above or below, at the column of the move just before when it
    /// left the draft as it is, else at the cursor's; on the first or last row, the history.
    fn vertical(&mut self, up: bool, before: Option<Vertical>, width: usize) {
        let draft = &mut self.draft;
        let column = before
            .filter(|move_| move_.width == width && move_.landed == *draft)
            .map_or_else(
                || draft.position(&draft.rows(width)).1,
                |move_| move_.column,
            );
        let moved = match up {
            true => draft.up_to(width, column),
            false => draft.down_to(width, column),
        };
        match (moved, up) {
            (true, _) => {
                self.vertical = Some(Vertical {
                    column,
                    landed: self.draft.clone(),
                    width,
                })
            }
            (false, true) => self.history_up(),
            (false, false) => self.history_down(),
        }
    }

    /// Whether Up or Ctrl+P reaches the history from here: no list takes the key and the cursor
    /// is on the draft's first row `width` cells wide. Queued prompts come back there before the
    /// history (chunk-7efwbsvy.js `q0`; fixtures/terminal/suggestion-queue-keys-120x40.json).
    pub(in super::super) fn up_reaches_history(&self, width: usize) -> bool {
        let list_takes = match &self.list {
            None | Some(List::NoMatch) => false,
            Some(List::Choices { narrowed, .. }) => !narrowed,
            Some(_) => true,
        };
        !list_takes && self.draft.position(&self.draft.rows(width)).0 == 0
    }

    /// Queued prompts taken back for editing: in place of the empty draft with the cursor at
    /// their end (fixtures/terminal/queued-prompt-120x40.json, up), or before the draft on a row
    /// of their own with the cursor kept in the draft
    /// (fixtures/terminal/suggestion-queue-keys-120x40.json, queue-multiline).
    pub(in super::super) fn take_back(&mut self, prompts: &[Draft]) {
        // A second Up recalls the held prompt (queue-empty, q1-p2). Remove just the
        // submissions returned for editing, leaving intervening commands in place.
        for prompt in prompts.iter().rev() {
            let sent = |entry: &Recall| match entry {
                Recall::Line { at, submitted } => *submitted && self.history[*at] == *prompt,
                Recall::Cleared(_) => false,
            };
            if let Some(at) = self.recall_order.iter().rposition(sent) {
                self.recall_order.remove(at);
            }
        }
        // The returned message supplies the mode (chunk-7efwbsvy.js KIe). Only
        // prompts are taken from the queue, never shell commands.
        self.shell = false;
        self.browsing = None;
        self.list = None;
        self.completed_prompt = None;
        self.replaced_prompt = None;
        let prompts = Draft::join(prompts);
        if self.draft.is_empty() {
            self.draft = prompts;
            return;
        }
        let cursor = prompts.chars().len() + 1 + self.draft.cursor();
        self.draft = Draft::join(&[prompts, self.draft.clone()]);
        self.draft.set_cursor(cursor);
    }

    /// Up on the draft's first row: the next older entry of this launch's history in place of the
    /// draft, with the cursor at its end; the draft is kept to come back to. On an empty draft the
    /// one Ctrl+C cleared comes back first (fixtures/background/draft-interrupt-120x40.json,
    /// idle-one-upedit).
    pub(super) fn history_up(&mut self) {
        if self.brings_cleared_back() {
            if let Some((cleared, shell)) = self.cleared.take() {
                self.draft = cleared.snapshot(false, false);
                self.shell = shell;
            }
            return;
        }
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

    /// The entries Up recalls in the draft's mode: the shell commands, which start with '!', in
    /// shell mode, the others otherwise (fixtures/terminal/composer-shell-history-120x40.json).
    fn recalled(&self) -> Vec<&Draft> {
        let mut entries = Vec::new();
        let mut last = None;
        for entry in &self.recall_order {
            let line = match entry {
                Recall::Line { at, .. } if last == Some(*at) => continue,
                Recall::Line { at, .. } => &self.history[*at],
                Recall::Cleared(draft) => draft,
            };
            if line.text().starts_with('!') == self.shell {
                entries.push(line);
                if let Recall::Line { at, .. } = entry {
                    last = Some(*at);
                }
            }
        }
        entries
    }

    /// `entry` as the draft shows it: a shell command without its '!'.
    fn recall(&self, entry: &Draft) -> Draft {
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
