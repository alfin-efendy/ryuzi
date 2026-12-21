//! The argument hint, a paste and its placeholder, and the timed windows, hints and notices the
//! footer and the notice row show.

use super::*;

impl Composer {
    /// The argument hint shown after the draft while it is a command's name and one space, as
    /// Tab leaves it.
    pub fn hint(&self) -> Option<String> {
        let text = self.draft.text();
        let name = text.strip_prefix('/')?.strip_suffix(' ')?;
        if name.is_empty() || name.contains(char::is_whitespace) {
            return None;
        }
        self.command_for_draft(name)?.hint.clone()
    }

    pub(super) fn command_for_draft(&self, name: &str) -> Option<&Command> {
        self.completed_prompt
            .as_ref()
            .filter(|completion| completion.typed == name)
            .map(|completion| &completion.command)
            .or_else(|| self.catalog.find(name))
    }

    /// Inserts a paste, or a placeholder for it when it is long. A paste of the last placeholder's
    /// text, while that placeholder is the draft's highest-numbered, expands it in place instead,
    /// the cursor after the text, with or without the hint showing
    /// (fixtures/terminal/second-paste-expand-120x40.json).
    pub(super) fn paste(&mut self, text: &str, now: Instant, rows: usize) {
        let text = normalize_paste(text, true);
        if self.draft.expand_repeat(self.pastes, &text) {
            return;
        }
        let breaks = text.matches('\n').count();
        let most = PASTE_BREAKS.min(rows.saturating_sub(PASTE_ROWS_KEPT));
        if text.chars().count() <= PASTE_LIMIT && breaks <= most {
            self.draft.insert(&text);
            return;
        }
        self.pastes += 1;
        self.draft.insert_paste(self.pastes, breaks, text);
        self.paste_hint = Some((self.pastes, now));
    }

    /// Puts the chip of a pasted image, numbered as the next paste, in the draft at the cursor,
    /// after a space when the last edit put a chip there too; `image` makes the image of that
    /// number (fixtures/terminal/image-paste-120x40.json, explore and follow).
    pub(in super::super) fn paste_image(
        &mut self,
        now: Instant,
        image: impl FnOnce(usize) -> PastedImage,
    ) {
        self.expire(now);
        let lines = self.draft.lines();
        self.pastes += 1;
        let spaced = std::mem::take(&mut self.follows_chip);
        self.draft.insert_image(image(self.pastes), spaced);
        self.follows_chip = true;
        self.replaced_prompt = None;
        self.dismissed = false;
        self.refresh(true, now);
        self.update_hints(lines, now);
    }

    /// Counts one more paste and gives its number: an image pasted into the question dialog's
    /// Other input takes it (fixtures/terminal/question-attachments-120x40.json, after-composer).
    pub(in super::super) fn next_paste(&mut self) -> usize {
        self.pastes += 1;
        self.pastes
    }

    /// Counts the pastes up to `number`, the last one a closed question dialog numbered
    /// (question-attachments-120x40.json, after-dialog).
    pub(in super::super) fn pasted_up_to(&mut self, number: usize) {
        self.pastes = self.pastes.max(number);
    }

    /// The notice of the image paste key when the clipboard has no image and no text, naming
    /// the last binding of it the profile leaves in Chat, for 1000 ms (chunk-7efwbsvy.js;
    /// fixtures/terminal/image-paste-120x40.json, empty; question-bindings-120x40.json, notices).
    pub(in super::super) fn post_no_image(&mut self, now: Instant) {
        let table = match &self.keybindings {
            Some(file) => file.bindings(),
            None => keybindings::table(),
        };
        let key = keybindings::named(table, "chat:imagePaste", Context::Chat);
        let key = key.unwrap_or_else(|| "ctrl+v".into());
        self.post_key_notice(no_image(&key), now, NO_IMAGE_NOTICE);
    }

    /// Ends the windows and hints whose time is over, and makes the list again when the index
    /// it waited for has arrived.
    pub fn expire(&mut self, now: Instant) {
        let look = self
            .files
            .as_mut()
            .map_or(Look::Nothing, |files| files.poll(now));
        if look == Look::Failed {
            self.notices.push(Entry::Notice(INDEX_FAILED.into()));
        }
        // Mid-write, the list is made after the write's last character.
        if look != Look::Nothing && self.owed.is_none() {
            self.refresh(false, now);
        }
        let over = |since: Option<Instant>, period| since.filter(|since| now < *since + period);
        self.bypass_notice = self.bypass_notice.filter(|end| now < *end);
        self.key_notice = self.key_notice.take().filter(|(end, _)| now < *end);
        self.exit = self.exit.filter(|(_, since)| now < *since + EXIT_WINDOW);
        self.esc = over(self.esc, ESC_WINDOW);
        self.editor_hint = over(self.editor_hint, EDITOR_HINT);
        if self
            .effort_notice
            .as_ref()
            .is_some_and(|(end, _)| now >= *end)
        {
            self.effort_notice = None;
        }
        // A chord can outlast the effort indicator. Only restart it if still active.
        if let Some(shown) = self.chords.expire(now) {
            self.post_key_notice(keybindings::timeout_notice(&shown), now, CHORD_NOTICE);
        }
        self.paste_hint = self
            .paste_hint
            .take()
            .filter(|(_, since)| now < *since + PASTE_HINT);
    }

    /// The notices the composer has for the transcript, oldest first; taking them empties the
    /// queue.
    pub fn take_notices(&mut self) -> Vec<Entry> {
        std::mem::take(&mut self.notices)
    }

    /// When the next window or hint ends.
    pub fn deadline(&self) -> Option<Instant> {
        [
            self.exit.map(|(_, since)| since + EXIT_WINDOW),
            self.esc.map(|since| since + ESC_WINDOW),
            self.editor_hint.map(|since| since + EDITOR_HINT),
            self.bypass_notice,
            self.chords.deadline(),
            self.key_notice.as_ref().map(|(end, _)| *end),
            self.effort_notice.as_ref().map(|(end, _)| *end),
            self.paste_hint
                .as_ref()
                .map(|(_, since)| *since + PASTE_HINT),
            self.files.as_ref().and_then(Files::next_look),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// The disabled notice precedes the effort indicator on row 35. The
    /// snapshots bracket its timeout between 6.5 and 9.9 seconds.
    pub fn bypass_disabled(&mut self) {
        self.bypass_notice = Some(Instant::now() + Duration::from_secs(8));
    }

    /// The launch or a picker can post a timed effort notice; a panel clears it.
    pub fn post_effort(&mut self, effort: Option<String>) {
        self.effort_notice = effort.map(|text| (Instant::now() + EFFORT_NOTICE, text));
    }

    pub(in super::super) fn has_effort_notice(&self) -> bool {
        self.effort_notice.is_some()
    }

    /// Effort gets a fresh window when the last hint or key notice ends, including
    /// after replacement (effort-notices-120x40.json) or dismissal (slash-menu-120x40.json).
    pub(super) fn restart_effort(&mut self, now: Instant) {
        if let Some((end, _)) = &mut self.effort_notice {
            let esc = self.esc.map(|since| since + ESC_WINDOW);
            let editor = self.editor_hint.map(|since| since + EDITOR_HINT);
            let key = self.key_notice.as_ref().map(|(end, _)| *end);
            *end = esc.max(editor).max(key).unwrap_or(now) + EFFORT_NOTICE;
        }
    }

    pub(in super::super) fn interrupt_hint(&self) -> Option<&'static str> {
        matches!(self.exit, Some((ExitKey::CtrlC, _))).then_some("  Press Ctrl-C again to exit")
    }

    /// The hint on the left of the footer row.
    pub fn footer(&self) -> Option<&'static str> {
        match self.exit {
            Some((ExitKey::CtrlC, _)) => self.interrupt_hint(),
            Some((ExitKey::CtrlD, _)) => Some("  Press Ctrl-D again to exit"),
            None => self.paste_hint.as_ref().map(|_| "  paste again to expand"),
        }
    }

    /// The notice under the draft from the launch until the draft is first empty.
    pub fn prefill_notice(&self) -> Option<&str> {
        self.prefilled.as_deref()
    }

    /// The notice on the right: above the draft in the fullscreen renderer, at the end of the
    /// footer row in the classic one.
    pub fn notice(&self) -> Option<String> {
        let notice = if let Some((_, text)) = &self.key_notice {
            Some(text.clone())
        } else if self.esc.is_some() {
            Some("esc again to clear".into())
        } else if self.bypass_notice.is_some() {
            Some("Bypass permissions mode was disabled by settings".into())
        } else {
            self.editor_hint
                .map(|_| format!("ctrl+g to edit in {}", editor_name()))
                .or_else(|| self.effort_notice.as_ref().map(|(_, text)| text.clone()))
        };
        self.with_stash_mark(notice)
    }

    /// Reads `key`, read at `at`, against the bindings of the `focused` contexts, with the chord
    /// that waits for its next key. A chord whose time ran out first posts its notice.
    pub(in super::super) fn bind(
        &mut self,
        focused: &[Context],
        key: Decoded,
        at: Instant,
    ) -> Resolved<'_> {
        self.expire(at);
        // A wake posted a timeout while the next key was already queued.
        if self.chords.deadline().is_none() && self.chords.waiting_at(at) {
            self.key_notice = None;
        }
        let table = in_force(&mut self.keybindings);
        self.chords.press(table, focused, key, at)
    }

    /// The bindings in force, the profile's file read again when it changed, as the composer's
    /// own keys read them.
    pub(in super::super) fn key_table(&mut self) -> &[keybindings::Binding] {
        in_force(&mut self.keybindings)
    }

    /// As [`Composer::bind`], reading only the bindings `kept` accepts, as a list that passes
    /// over the actions it does not run (keybindings::Chords::press_kept).
    pub(in super::super) fn bind_kept(
        &mut self,
        focused: &[Context],
        key: Decoded,
        at: Instant,
        kept: &dyn Fn(&keybindings::Binding) -> bool,
    ) -> Resolved<'_> {
        self.expire(at);
        if self.chords.deadline().is_none() && self.chords.waiting_at(at) {
            self.key_notice = None;
        }
        let table = match (&self.bindings, &mut self.keybindings) {
            (Some(table), _) => table.as_slice(),
            (None, Some(file)) => {
                file.refresh(std::time::SystemTime::now());
                file.bindings()
            }
            (None, None) => keybindings::table(),
        };
        self.chords.press_kept(table, focused, key, at, kept)
    }

    /// The bindings a list reads now: the profile's, after any change to its file.
    pub(in super::super) fn list_table(&mut self) -> &[keybindings::Binding] {
        match (&self.bindings, &mut self.keybindings) {
            (Some(table), _) => table.as_slice(),
            (None, Some(file)) => {
                file.refresh(std::time::SystemTime::now());
                file.bindings()
            }
            (None, None) => keybindings::table(),
        }
    }

    /// A paste, a resize or a change of input owner ends a waiting chord.
    pub(in super::super) fn cancel_chord(&mut self) {
        self.chords.cancel();
    }

    /// Shows `text` on the notice row for `period` from `now`.
    pub(in super::super) fn post_key_notice(
        &mut self,
        text: impl Into<String>,
        now: Instant,
        period: Duration,
    ) {
        self.key_notice = Some((now + period, text.into()));
        self.restart_effort(now);
    }

    /// Whether the stop chord at `read` is the second press, at most 3 s after the one that asked
    /// for it; then its question goes. Otherwise it asks for another press for 3 s.
    pub(in super::super) fn confirm_kill_agents(&mut self, read: Instant, now: Instant) -> bool {
        if self
            .kill_agents
            .is_some_and(|asked| read <= asked + KILL_AGENTS_WINDOW)
        {
            self.kill_agents = None;
            self.key_notice = self
                .key_notice
                .take()
                .filter(|(_, text)| text != KILL_AGENTS_CONFIRM);
            return true;
        }
        self.kill_agents = Some(read);
        self.post_key_notice(KILL_AGENTS_CONFIRM, now, KILL_AGENTS_WINDOW);
        false
    }

    /// Whether a list (the command menu, the @ list or a command's choices) is open under the
    /// draft: the Autocomplete context.
    pub(in super::super) fn list_open(&self) -> bool {
        !matches!(self.list, None | Some(List::NoMatch))
    }
}

/// The notice of a prefilled `text`: past 1000 characters it gives their count, grouped by
/// thousands, and asks to scroll (fixtures/terminal/prefill-at-launch-120x40.json, pf-long).
/// Characters are counted as the comparator's string length counts them, in UTF-16 units.
pub(super) fn prefilled(text: &str) -> String {
    let count = text.encode_utf16().count();
    if count <= 1000 {
        return "⚠ Pre-filled prompt · review before pressing Enter".into();
    }
    let digits = count.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("⚠ Pre-filled prompt ({grouped} chars) · scroll to review it all before pressing Enter")
}

/// The bindings of the profile's file, read again when it changed, or the defaults without one.
fn in_force(file: &mut Option<keybindings::file::Profile>) -> &[keybindings::Binding] {
    match file {
        Some(file) => {
            file.refresh(std::time::SystemTime::now());
            file.bindings()
        }
        None => keybindings::table(),
    }
}

/// What the notice row says when the image paste key, bound to `key`, finds nothing to paste.
fn no_image(key: &str) -> String {
    format!("no image in clipboard · {key} to paste images")
}

#[cfg(test)]
mod image_tests {
    use super::super::super::keybindings::{defaults, named, Platform};
    use super::*;

    /// fixtures/terminal/image-paste-120x40.json, empty: on Windows the notice names Alt+V, the
    /// key the image paste is bound to there.
    #[test]
    fn the_notice_names_the_image_paste_key() {
        let windows = defaults(Platform::Windows);
        let key = named(&windows, "chat:imagePaste", Context::Chat);
        assert_eq!(key.as_deref(), Some("alt+v"));
        assert_eq!(
            no_image("alt+v"),
            "no image in clipboard · alt+v to paste images"
        );
        let other = defaults(Platform::Other);
        assert_eq!(
            named(&other, "chat:imagePaste", Context::Chat).as_deref(),
            Some("ctrl+v")
        );
    }

    /// fixtures/terminal/question-bindings-120x40.json, c-both: with Alt+V and the chord Ctrl+K
    /// Ctrl+E both pasting, the notice names the last of them, the profile's.
    #[test]
    fn the_notice_names_the_profiles_last_paste_key() {
        use crate::adapters::output::profile::tests::Scratch;
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../../tests/fixtures/terminal/question-bindings-120x40.json"
        ))
        .unwrap();
        let notice = &fixture["expected"]["notices"]["c-both"];
        let dir = Scratch::new("composer-paste-notice");
        let path = dir.0.join("keybindings.json");
        let profile = &fixture["profiles"][notice["profile"].as_str().unwrap()];
        std::fs::write(&path, profile.to_string()).unwrap();
        let mut composer = Composer::new(Default::default(), None);
        composer.keybindings = Some(keybindings::file::Profile::open(path));
        composer.post_no_image(Instant::now());
        let recorded = notice["keys"][0]["notice"].as_str().unwrap().trim_start();
        assert_eq!(composer.notice().as_deref(), Some(recorded));
    }
}
