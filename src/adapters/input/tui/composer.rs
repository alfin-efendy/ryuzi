//! The composer between keys: the draft, the windows in which a second Ctrl+C, Ctrl+D or Esc
//! acts, the timed hints, and the commands it runs before a Turn exists. Timings follow
//! fixtures/terminal/exit-paths.json, composer-editing-120x40.json and lone-esc-hold-120x40.json.
//! Submitting a draft that is not a command waits for M2 (ADR 0007).

use std::env;
use std::path::Path;
use std::time::{Duration, Instant};

use super::draft::Draft;
use super::keys::{Input, Key};
use crate::domain::renderer::Renderer;

/// A second Ctrl+C, or Ctrl+D on an empty draft, within this time of the first exits.
pub const EXIT_WINDOW: Duration = Duration::from_millis(800);
/// A second Esc within this time of the first clears the draft.
const ESC_WINDOW: Duration = Duration::from_millis(800);
/// The editor hint shows this long after the draft gets its second line.
const EDITOR_HINT: Duration = Duration::from_secs(5);
/// The paste hint shows this long after a paste becomes a placeholder.
const PASTE_HINT: Duration = Duration::from_secs(8);
/// A paste longer than this many characters becomes a placeholder.
const PASTE_LIMIT: usize = 800;
/// A paste with more line breaks than this becomes a placeholder, and also one with more than
/// the screen's rows less this many.
const PASTE_BREAKS: usize = 2;
const PASTE_ROWS_KEPT: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExitKey {
    CtrlC,
    CtrlD,
}

/// What a key asks of the shell besides a new frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Adds this text to the prompt history.
    History(String),
    /// A trailing backslash and Enter inserted a newline.
    BackslashReturn,
    Exit,
    Switch(Renderer),
}

#[derive(Debug, Default)]
pub struct Composer {
    draft: Draft,
    exit: Option<(ExitKey, Instant)>,
    esc: Option<Instant>,
    editor_hint: Option<Instant>,
    /// The placeholder of the last long paste, and when it was pasted.
    paste_hint: Option<(String, Instant)>,
    pastes: usize,
}

impl Composer {
    pub fn draft(&self) -> &Draft {
        &self.draft
    }

    /// Acts on `input` at `now`, on a screen `rows` high whose draft wraps at `width` cells.
    pub fn handle(&mut self, input: Input, now: Instant, width: usize, rows: usize) -> Vec<Effect> {
        self.expire(now);
        let lines = self.draft.lines();
        let effects = match input {
            Input::Key(key) => self.key(key, now, width),
            Input::Paste(text) => {
                self.paste(&text, now, rows);
                Vec::new()
            }
        };
        match self.draft.lines() {
            1 => self.editor_hint = None,
            _ if lines == 1 => self.editor_hint = Some(now),
            _ => {}
        }
        // The paste hint ends with its placeholder: cleared, deleted or edited.
        let text = self.draft.text();
        self.paste_hint = self
            .paste_hint
            .take()
            .filter(|(placeholder, _)| text.contains(placeholder.as_str()));
        effects
    }

    fn key(&mut self, key: Key, now: Instant, width: usize) -> Vec<Effect> {
        let draft = &mut self.draft;
        match key {
            Key::CtrlC => {
                if self.exit.is_some_and(|(key, _)| key == ExitKey::CtrlC) {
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
            // Esc draws nothing while a second Ctrl+C or Ctrl+D would exit.
            Key::Esc if self.exit.is_some() || draft.is_empty() => {}
            Key::Esc if self.esc.is_some() => {
                let text = draft.text();
                draft.clear();
                self.esc = None;
                return vec![Effect::History(text)];
            }
            Key::Esc => self.esc = Some(now),
            Key::Enter => return self.enter(),
            Key::Newline => draft.insert("\n"),
            Key::Char(c) => draft.insert(c.encode_utf8(&mut [0; 4])),
            Key::Backspace => draft.backspace(),
            Key::Delete => draft.delete(),
            Key::Left => draft.left(),
            Key::Right => draft.right(),
            Key::Up => draft.up(width),
            Key::Down => draft.down(width),
            Key::Home => draft.home(width),
            Key::End => draft.end(width),
            Key::Meta('b') => draft.word_left(),
            Key::Meta('f') => draft.word_right(),
            Key::CtrlHome | Key::CtrlEnd | Key::Meta(_) => {}
        }
        Vec::new()
    }

    /// Enter after a backslash replaces it with a newline; Enter on a command runs it.
    fn enter(&mut self) -> Vec<Effect> {
        if self.draft.before_cursor() == Some('\\') {
            self.draft.backspace();
            self.draft.insert("\n");
            return vec![Effect::BackslashReturn];
        }
        let text = self.draft.text();
        let command = match text.trim() {
            "/exit" => Effect::Exit,
            "/tui classic" => Effect::Switch(Renderer::Classic),
            "/tui fullscreen" => Effect::Switch(Renderer::Fullscreen),
            _ => return Vec::new(),
        };
        self.draft.clear();
        vec![Effect::History(text.trim().to_owned()), command]
    }

    /// Inserts a paste, or a placeholder for it when it is long.
    fn paste(&mut self, text: &str, now: Instant, rows: usize) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let breaks = text.matches('\n').count();
        let most = PASTE_BREAKS.min(rows.saturating_sub(PASTE_ROWS_KEPT));
        if text.chars().count() <= PASTE_LIMIT && breaks <= most {
            self.draft.insert(&text);
            return;
        }
        self.pastes += 1;
        let placeholder = match breaks {
            0 => format!("[Pasted text #{}]", self.pastes),
            _ => format!("[Pasted text #{} +{breaks} lines]", self.pastes),
        };
        self.draft.insert(&placeholder);
        self.paste_hint = Some((placeholder, now));
    }

    /// Ends the windows and hints whose time is over.
    pub fn expire(&mut self, now: Instant) {
        let over = |since: Option<Instant>, period| since.filter(|since| now < *since + period);
        self.exit = self.exit.filter(|(_, since)| now < *since + EXIT_WINDOW);
        self.esc = over(self.esc, ESC_WINDOW);
        self.editor_hint = over(self.editor_hint, EDITOR_HINT);
        self.paste_hint = self
            .paste_hint
            .take()
            .filter(|(_, since)| now < *since + PASTE_HINT);
    }

    /// When the next window or hint ends.
    pub fn deadline(&self) -> Option<Instant> {
        [
            self.exit.map(|(_, since)| since + EXIT_WINDOW),
            self.esc.map(|since| since + ESC_WINDOW),
            self.editor_hint.map(|since| since + EDITOR_HINT),
            self.paste_hint
                .as_ref()
                .map(|(_, since)| *since + PASTE_HINT),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// The hint on the left of the footer row.
    pub fn footer(&self) -> Option<&'static str> {
        match self.exit {
            Some((ExitKey::CtrlC, _)) => Some("  Press Ctrl-C again to exit"),
            Some((ExitKey::CtrlD, _)) => Some("  Press Ctrl-D again to exit"),
            None => self.paste_hint.as_ref().map(|_| "  paste again to expand"),
        }
    }

    /// The notice on the right: above the draft in the fullscreen renderer, at the end of the
    /// footer row in the classic one.
    pub fn notice(&self) -> Option<String> {
        if self.esc.is_some() {
            return Some("esc again to clear".into());
        }
        self.editor_hint
            .map(|_| format!("ctrl+g to edit in {}", editor_name()))
    }
}

/// The editor ctrl+g would open: VISUAL, then EDITOR, by its file name; Notepad without them.
fn editor_name() -> String {
    let named = ["VISUAL", "EDITOR"]
        .into_iter()
        .filter_map(|name| env::var(name).ok())
        .find(|value| !value.trim().is_empty());
    match named {
        Some(command) => {
            let program = command.split_whitespace().next().unwrap_or_default();
            let stem = Path::new(program).file_stem().unwrap_or_default();
            stem.to_string_lossy().into_owned()
        }
        None => "Notepad".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 116;
    const ROWS: usize = 40;

    fn press(composer: &mut Composer, key: Key, at: Instant) -> Vec<Effect> {
        composer.handle(Input::Key(key), at, WIDTH, ROWS)
    }

    fn typed(composer: &mut Composer, text: &str, at: Instant) {
        for c in text.chars() {
            press(composer, Key::Char(c), at);
        }
    }

    #[test]
    fn ctrl_c_clears_the_draft_and_a_second_within_the_window_exits() {
        let start = Instant::now();
        let mut composer = Composer::default();
        typed(&mut composer, "draft", start);
        assert!(press(&mut composer, Key::CtrlC, start).is_empty());
        assert!(composer.draft().is_empty());
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        let later = start + Duration::from_millis(900);
        composer.expire(later);
        assert_eq!(composer.footer(), None);
        assert!(press(&mut composer, Key::CtrlC, later).is_empty());
        let exit = press(
            &mut composer,
            Key::CtrlC,
            later + Duration::from_millis(300),
        );
        assert_eq!(exit, [Effect::Exit]);
    }

    #[test]
    fn ctrl_d_deletes_forward_in_a_draft_and_exits_from_an_empty_one() {
        let start = Instant::now();
        let mut composer = Composer::default();
        typed(&mut composer, "draft", start);
        press(&mut composer, Key::Home, start);
        press(&mut composer, Key::CtrlD, start);
        assert_eq!(composer.draft().text(), "raft");
        assert_eq!(composer.footer(), None);
        press(&mut composer, Key::CtrlC, start);
        press(&mut composer, Key::CtrlD, start);
        assert_eq!(composer.footer(), Some("  Press Ctrl-D again to exit"));
        assert_eq!(press(&mut composer, Key::CtrlD, start), [Effect::Exit]);
    }

    #[test]
    fn esc_twice_clears_the_draft_into_the_history() {
        let start = Instant::now();
        let mut composer = Composer::default();
        typed(&mut composer, "draft text", start);
        assert!(press(&mut composer, Key::Esc, start).is_empty());
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        // A key between the two does not end the window.
        typed(&mut composer, "b", start);
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        let effects = press(&mut composer, Key::Esc, start + Duration::from_millis(500));
        assert_eq!(effects, [Effect::History("draft textb".into())]);
        assert!(composer.draft().is_empty());
    }

    #[test]
    fn esc_does_nothing_in_the_exit_window_or_on_an_empty_draft() {
        let start = Instant::now();
        let mut composer = Composer::default();
        press(&mut composer, Key::Esc, start);
        assert_eq!(composer.notice(), None);
        press(&mut composer, Key::CtrlC, start);
        press(&mut composer, Key::Esc, start);
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        assert_eq!(press(&mut composer, Key::CtrlC, start), [Effect::Exit]);
    }

    #[test]
    fn ctrl_c_leaves_the_esc_window_to_run_out() {
        let start = Instant::now();
        let mut composer = Composer::default();
        typed(&mut composer, "draft text", start);
        press(&mut composer, Key::Esc, start);
        press(
            &mut composer,
            Key::CtrlC,
            start + Duration::from_millis(400),
        );
        assert!(composer.draft().is_empty());
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        composer.expire(start + Duration::from_millis(810));
        assert_eq!(composer.notice(), None);
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
    }

    #[test]
    fn the_editor_hint_starts_with_a_second_line_and_ends_with_it() {
        let start = Instant::now();
        let mut composer = Composer::default();
        typed(&mut composer, "a", start);
        press(&mut composer, Key::Newline, start);
        assert!(composer.notice().is_some());
        // A further line does not restart it.
        let later = start + Duration::from_secs(3);
        press(&mut composer, Key::Newline, later);
        composer.expire(start + Duration::from_millis(5100));
        assert_eq!(composer.notice(), None);
        // Back to one line and down again, it starts over.
        press(&mut composer, Key::Backspace, later);
        press(&mut composer, Key::Backspace, later);
        press(&mut composer, Key::Newline, later);
        assert!(composer.notice().is_some());
        press(&mut composer, Key::Backspace, later);
        assert_eq!(composer.notice(), None);
    }

    #[test]
    fn a_trailing_backslash_and_enter_insert_a_newline() {
        let start = Instant::now();
        let mut composer = Composer::default();
        typed(&mut composer, "two\\", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::BackslashReturn]
        );
        assert_eq!(composer.draft().text(), "two\n");
        assert!(press(&mut composer, Key::Enter, start).is_empty());
    }

    #[test]
    fn commands_run_on_enter_and_are_kept_in_the_history() {
        let start = Instant::now();
        let mut composer = Composer::default();
        typed(&mut composer, "/tui classic", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/tui classic".into()),
                Effect::Switch(Renderer::Classic)
            ]
        );
        assert!(composer.draft().is_empty());
        typed(&mut composer, "/exit", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::History("/exit".into()), Effect::Exit]
        );
    }

    #[test]
    fn long_pastes_become_numbered_placeholders() {
        let start = Instant::now();
        let mut composer = Composer::default();
        let paste = |composer: &mut Composer, text: &str| {
            composer.handle(Input::Paste(text.into()), start, WIDTH, ROWS);
        };
        paste(&mut composer, &"x".repeat(800));
        assert_eq!(composer.draft().text().len(), 800);
        assert_eq!(composer.footer(), None);
        paste(&mut composer, "a\rb\rc");
        assert!(composer.draft().text().ends_with("a\nb\nc"));
        composer = Composer::default();
        paste(&mut composer, &"x".repeat(801));
        paste(&mut composer, "1\r2\r3\r4\r5");
        assert_eq!(
            composer.draft().text(),
            "[Pasted text #1][Pasted text #2 +4 lines]"
        );
        assert_eq!(composer.footer(), Some("  paste again to expand"));
        // On a short screen fewer line breaks make a placeholder.
        composer = Composer::default();
        composer.handle(Input::Paste("a\rb".into()), start, WIDTH, 10);
        assert_eq!(composer.draft().text(), "[Pasted text #1 +1 lines]");
    }

    #[test]
    fn the_paste_hint_ends_when_its_placeholder_leaves_the_draft() {
        let start = Instant::now();
        let mut composer = Composer::default();
        composer.handle(Input::Paste("1\r2\r3\r4".into()), start, WIDTH, ROWS);
        typed(&mut composer, " and more", start);
        assert_eq!(composer.footer(), Some("  paste again to expand"));
        // Ctrl+C clears the draft: the exit hint shows, then nothing.
        press(&mut composer, Key::CtrlC, start);
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        composer.expire(start + Duration::from_millis(900));
        assert_eq!(composer.footer(), None);

        composer.handle(Input::Paste("1\r2\r3\r4".into()), start, WIDTH, ROWS);
        press(&mut composer, Key::Backspace, start);
        assert_eq!(composer.draft().text(), "[Pasted text #2 +3 lines");
        assert_eq!(composer.footer(), None);
    }
}
