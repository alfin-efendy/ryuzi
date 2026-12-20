//! Vim modes of the draft when `editorMode` is `vim` (spec f02 R50): INSERT, NORMAL, VISUAL and
//! VISUAL LINE, the keys that move between them, the mode the footer's indicator names, and
//! INSERT's key-sequence remaps (`vimInsertModeRemaps`), as fixtures/terminal/vim-modes-120x40.json
//! records them and chunk-d3cxpte3.js (`I4i`, `tt`, `he`, `hn` and `Gt`) defines them. NORMAL and
//! VISUAL take their other keys and do nothing with them: motions (ticket 44), operators (45),
//! text objects (46), registers, repeat and undo (47) are not built.

use std::collections::HashSet;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

use super::{Composer, Draft, Effect, Key};
use crate::domain::turn::is_whitespace;

/// How long after a remap's first key its second still completes it (chunk-d3cxpte3.js `Gt`):
/// gaps of 316 and 901 ms remapped, 1108 and 1314 ms did not.
const REMAP_WINDOW: Duration = Duration::from_millis(1000);

/// A mode of the draft with Vim on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Insert,
    Normal,
    Visual,
    VisualLine,
}

impl Mode {
    /// The mode's name, as the indicator and the status command give it.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Insert => "INSERT",
            Mode::Normal => "NORMAL",
            Mode::Visual => "VISUAL",
            Mode::VisualLine => "VISUAL LINE",
        }
    }
}

/// The Vim state of the draft: its mode, the anchor of a visual selection, the remaps INSERT acts
/// on and the remap waiting for its second key.
#[derive(Debug)]
pub(super) struct Vim {
    mode: Mode,
    anchor: usize,
    remaps: HashSet<String>,
    pending: Option<Pending>,
}

/// A typed grapheme that starts a remap: when it was typed and where the cursor was after it.
#[derive(Debug)]
struct Pending {
    grapheme: String,
    at: Instant,
    after: usize,
}

impl Vim {
    /// Vim on, in INSERT (vim-modes-120x40.json, start), with the remaps of `settings`.
    pub(super) fn new(settings: &Map<String, Value>) -> Vim {
        Vim {
            mode: Mode::Insert,
            anchor: 0,
            remaps: insert_remaps(settings),
            pending: None,
        }
    }

    /// INSERT to NORMAL, as Esc leaves it: the cursor one grapheme left unless a line starts
    /// there. The draft is not changed.
    fn leave_insert(&mut self, draft: &mut Draft) {
        let at = draft.cursor();
        if at > 0 && draft.chars()[at - 1] != '\n' {
            draft.left();
        }
        self.mode = Mode::Normal;
    }

    /// A NORMAL key: i, I, a, A, o and O enter INSERT (chunk-d3cxpte3.js `tt` and `he`), v and V
    /// a visual mode anchored at the cursor. Any other key does nothing yet.
    fn normal(&mut self, key: char, draft: &mut Draft) {
        let text = draft.chars();
        let at = draft.cursor();
        let start = draft.line_start();
        let end = text[at..]
            .iter()
            .position(|c| *c == '\n')
            .map_or(text.len(), |length| at + length);
        let blank = text[start..end]
            .iter()
            .take_while(|c| is_whitespace(**c))
            .count();
        let on_character = at < text.len() && text[at] != '\n';
        match key {
            'i' => {}
            'I' => draft.set_cursor(start + blank),
            'a' if on_character => draft.right(),
            'a' => {}
            'A' => draft.set_cursor(end),
            'o' => {
                draft.replace(end, end, "\n");
            }
            'O' => {
                draft.replace(start, start, "\n");
                draft.set_cursor(start);
            }
            'v' | 'V' => {
                self.anchor = at;
                self.mode = if key == 'v' {
                    Mode::Visual
                } else {
                    Mode::VisualLine
                };
                return;
            }
            _ => return,
        }
        self.mode = Mode::Insert;
    }

    /// The characters before the cursor that `typed` removes when it completes the remap waiting
    /// since `pending`: within the window, with the cursor where the first key left it, after the
    /// first key's grapheme.
    fn completes(
        &self,
        pending: Option<Pending>,
        typed: char,
        now: Instant,
        draft: &Draft,
    ) -> Option<usize> {
        let pending = pending?;
        let typed: String = typed.to_string().nfc().collect();
        let before: String = draft.chars()[..draft.cursor()].iter().collect();
        (self
            .remaps
            .contains(&format!("{}{typed}", pending.grapheme))
            && now.saturating_duration_since(pending.at) <= REMAP_WINDOW
            && draft.cursor() == pending.after
            && before.ends_with(&pending.grapheme))
        .then(|| pending.grapheme.chars().count())
    }

    /// After `typed` was typed in INSERT: it waits for a second key when a remap starts with it.
    fn typed(&mut self, typed: char, now: Instant, draft: &Draft) {
        let grapheme: String = typed.to_string().nfc().collect();
        if self.remaps.iter().any(|key| key.starts_with(&grapheme)) {
            self.pending = Some(Pending {
                grapheme,
                at: now,
                after: draft.cursor(),
            });
        }
    }

    /// The characters a visual mode selects, as the draft draws them in inverse video: VISUAL the
    /// graphemes from the anchor to the cursor, both included and none on an empty draft; VISUAL
    /// LINE their whole lines, one cell on an empty line (vim-modes-120x40.json, v and V).
    fn selection(&self, draft: &Draft) -> Option<(usize, usize)> {
        let text = draft.chars();
        // A draft key such as Ctrl+C can shorten the text while the selection is active.
        let anchor = self.anchor.min(text.len());
        let (low, high) = (anchor.min(draft.cursor()), anchor.max(draft.cursor()));
        match self.mode {
            Mode::Visual => {
                let rest: String = text[high..].iter().collect();
                let next = rest.graphemes(true).next().map_or(0, |g| g.chars().count());
                Some((low, high + next))
            }
            Mode::VisualLine => {
                let start = text[..low]
                    .iter()
                    .rposition(|c| *c == '\n')
                    .map_or(0, |at| at + 1);
                let end = text[high..]
                    .iter()
                    .position(|c| *c == '\n')
                    .map_or(text.len(), |length| high + length);
                Some((start, end.max(start + 1)))
            }
            Mode::Insert | Mode::Normal => None,
        }
    }
}

/// The remaps INSERT acts on (chunk-d3cxpte3.js `hn`): an entry whose target is `<Esc>` in any
/// case, keyed by its key after NFC, when that is two code points outside Unicode categories C
/// and Z making two graphemes. The reference counts graphemes, not cells: a full-width pair is
/// kept (vim-modes-120x40.json, remap-wide).
fn insert_remaps(settings: &Map<String, Value>) -> HashSet<String> {
    static PAIR: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\A[^\p{C}\p{Z}]{2}\z").unwrap());
    settings
        .iter()
        .filter(|(_, target)| {
            target
                .as_str()
                .is_some_and(|target| target.to_lowercase() == "<esc>")
        })
        .map(|(key, _)| key.nfc().collect::<String>())
        .filter(|key| PAIR.is_match(key) && key.graphemes(true).count() == 2)
        .collect()
}

impl Composer {
    /// Turns Vim modes on, in INSERT, with the remaps of `vimInsertModeRemaps`.
    pub fn set_vim(&mut self, remaps: &Map<String, Value>) {
        self.vim = Some(Vim::new(remaps));
    }

    /// The current Vim mode, also when the footer draws no indicator for it; none with Vim off.
    pub fn vim_mode(&self) -> Option<&'static str> {
        self.vim.as_ref().map(|vim| vim.mode.name())
    }

    /// The mode the footer's indicator names: every mode but NORMAL (chunk-7efwbsvy.js
    /// `vimIndicatorShown`).
    pub fn vim_indicator(&self) -> Option<&'static str> {
        self.vim_mode().filter(|mode| *mode != Mode::Normal.name())
    }

    /// The draft's characters a visual mode selects, drawn in inverse video in place of the
    /// cursor's cell.
    pub fn vim_selection(&self) -> Option<(usize, usize)> {
        self.vim.as_ref()?.selection(&self.draft)
    }

    /// `key` as the Vim mode reads it at `now`, or `None` for a key the composer handles as it does
    /// with Vim off: INSERT's keys but Esc and a completed remap, and in NORMAL Enter, Up, Down,
    /// Tab and the Ctrl and Meta keys (chunk-d3cxpte3.js `an`). Any key ends a remap's wait.
    pub(super) fn vim_key(&mut self, key: Key, now: Instant) -> Option<Vec<Effect>> {
        let vim = self.vim.as_mut()?;
        let pending = vim.pending.take();
        let draft = &mut self.draft;
        match (vim.mode, key) {
            (Mode::Insert, Key::Esc) => vim.leave_insert(draft),
            (Mode::Insert, Key::Char(c)) => {
                let length = vim.completes(pending, c, now, draft)?;
                let at = draft.cursor();
                draft.replace(at - length, at, "");
                vim.leave_insert(draft);
            }
            (Mode::Insert, _) => return None,
            (Mode::Normal, Key::Esc) => {}
            (Mode::Normal, Key::Char(c)) => vim.normal(c, draft),
            (Mode::Normal, Key::Left) if draft.is_empty() => return None,
            (
                Mode::Normal,
                Key::Left | Key::Right | Key::Backspace | Key::Delete | Key::Home | Key::End,
            ) => {}
            (Mode::Normal, _) => return None,
            (Mode::Visual, Key::Char('v')) | (Mode::VisualLine, Key::Char('V')) | (_, Key::Esc) => {
                vim.mode = Mode::Normal
            }
            (_, Key::Char('v')) => vim.mode = Mode::Visual,
            (_, Key::Char('V')) => vim.mode = Mode::VisualLine,
            // Ctrl+C and Ctrl+D keep their draft and exit keys.
            (_, Key::CtrlC | Key::CtrlD) => return None,
            // A Ctrl or Meta key leaves a visual mode.
            (
                _,
                Key::CtrlA
                | Key::CtrlB
                | Key::CtrlE
                | Key::CtrlG
                | Key::CtrlO
                | Key::CtrlP
                | Key::CtrlR
                | Key::CtrlT
                | Key::CtrlU
                | Key::CtrlN
                | Key::CtrlHome
                | Key::CtrlEnd
                | Key::Meta(_)
                | Key::MetaEnter
                | Key::MetaBackspace,
            ) => vim.mode = Mode::Normal,
            _ => {}
        }
        Some(Vec::new())
    }

    /// After the composer handled `key` in INSERT: a typed character that starts a remap waits for
    /// the next key.
    pub(super) fn vim_typed(&mut self, key: Key, now: Instant) {
        if let (Some(vim), Key::Char(c)) = (self.vim.as_mut(), key) {
            if vim.mode == Mode::Insert {
                vim.typed(c, now, &self.draft);
            }
        }
    }

    /// A paste ends a remap's wait.
    pub(super) fn vim_pasted(&mut self) {
        if let Some(vim) = self.vim.as_mut() {
            vim.pending = None;
        }
    }
}

/// The footer row with the indicator of `mode` before it: '  -- INSERT -- ' and the row after its
/// two leading spaces. The empty draft's '? for shortcuts' is left out while the indicator shows
/// (vim-modes-120x40.json, start and modes-empty).
pub fn indicated(footer: &str, mode: Option<&str>) -> String {
    match mode {
        Some(mode) => {
            let row = footer.replacen(" · ? for shortcuts", "", 1);
            format!("  -- {mode} -- {}", row.strip_prefix("  ").unwrap_or(&row))
        }
        None => footer.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::view::{DraftView, Frame};
    use super::*;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::style::Modifier;
    use ratatui::widgets::Widget;

    const WIDTH: usize = 116;
    const ROWS: usize = 40;

    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../../../../../tests/fixtures/terminal/vim-modes-120x40.json"
        ))
        .unwrap()
    }

    fn composer_for(settings: &Value) -> Composer {
        let mut composer = Composer::new(
            crate::domain::command::Catalog::new(Vec::new(), Vec::new(), false),
            None,
        );
        if settings["editorMode"].as_str() == Some("vim") {
            let remaps = settings["vimInsertModeRemaps"].as_object().cloned();
            composer.set_vim(&remaps.unwrap_or_default());
        }
        composer
    }

    fn key_named(name: &str) -> Key {
        match name {
            "Escape" => Key::Esc,
            "Enter" => Key::Enter,
            "Up" => Key::Up,
            "Backspace" => Key::Backspace,
            "Space" => Key::Char(' '),
            other if other.chars().count() == 1 => Key::Char(other.chars().next().unwrap()),
            other => panic!("unexpected key {other}"),
        }
    }

    fn press(composer: &mut Composer, key: Key, at: Instant) {
        composer.handle(super::super::Input::Key(key), at, WIDTH, ROWS);
    }

    /// Plays `step`'s keys from `at`, with the gaps it recorded between them, and returns the time
    /// after the last.
    fn play(composer: &mut Composer, step: &Value, mut at: Instant) -> Instant {
        let Some(keys) = step["keys"].as_str() else {
            return at;
        };
        if let Some(text) = keys.strip_prefix("text ") {
            let text: String = serde_json::from_str(text).unwrap();
            let count = text.chars().count();
            for (index, c) in text.chars().enumerate() {
                composer.set_typing(index + 1 < count);
                press(composer, Key::Char(c), at);
            }
            return at;
        }
        let gaps = step["gapsMs"].as_array().cloned().unwrap_or_default();
        for (index, name) in keys.split(", ").enumerate() {
            if index > 0 {
                at += Duration::from_millis(gaps[index - 1].as_u64().unwrap());
            }
            press(composer, key_named(name), at);
        }
        at
    }

    /// The fullscreen frame's rows and inverse runs at 120x40 for `composer`'s draft.
    fn drawn(composer: &Composer) -> (Vec<String>, Vec<(usize, usize, usize)>) {
        let area = Rect::new(0, 0, 120, 40);
        let mut buffer = Buffer::empty(area);
        let frame = Frame {
            workspace: "w",
            draft: DraftView::new(composer.draft(), 120).with_selection(
                composer.draft(),
                120,
                composer.vim_selection(),
            ),
            footer: Some("  ⏸ manual mode on".into()),
            ..Default::default()
        };
        (&frame).render(area, &mut buffer);
        let rows = (0..40u16)
            .map(|y| {
                (0..120u16)
                    .map(|x| buffer[(x, y)].symbol().to_owned())
                    .collect::<String>()
                    .trim_end()
                    .replace('\u{a0}', " ")
            })
            .collect();
        let mut runs: Vec<(usize, usize, usize)> = Vec::new();
        for y in 0..40u16 {
            for x in 0..120u16 {
                if !buffer[(x, y)].modifier.contains(Modifier::REVERSED) {
                    continue;
                }
                let (y, x) = (usize::from(y), usize::from(x));
                match runs.last_mut() {
                    Some(run) if run.0 == y && run.2 == x => run.2 += 1,
                    _ => runs.push((y, x, x + 1)),
                }
            }
        }
        (rows, runs)
    }

    /// Replays each step of the recorded `case`: the draft's rows from the rule above it to the
    /// rule below it, the inverse runs among them and the mode.
    fn replay(name: &str) {
        let fixture = fixture();
        let case = &fixture["expected"]["cases"][name];
        let mut composer = composer_for(&case["settings"]);
        let mut at = Instant::now();
        for step in case["steps"].as_array().unwrap() {
            let label = step["after"].as_str().unwrap();
            at = play(&mut composer, step, at) + Duration::from_millis(1500);
            let (rows, runs) = drawn(&composer);
            let recorded = step["rows"].as_object().unwrap();
            let listed: Vec<usize> = recorded.keys().map(|row| row.parse().unwrap()).collect();
            let (first, footer) = (listed[0], *listed.last().unwrap());
            for (row, text) in recorded {
                let row: usize = row.parse().unwrap();
                if row < footer {
                    let want = text.as_str().unwrap().replace('\u{a0}', " ");
                    assert_eq!(rows[row], want, "{name} {label}: row {row}");
                }
            }
            let want: Vec<(usize, usize, usize)> = step["inverse"]
                .as_array()
                .unwrap()
                .iter()
                .map(|run| {
                    let run = run.as_array().unwrap();
                    let at = |i: usize| run[i].as_u64().unwrap() as usize;
                    (at(0), at(1), at(2))
                })
                .collect();
            let runs: Vec<_> = runs
                .into_iter()
                .filter(|(row, ..)| (first..footer).contains(row))
                .collect();
            assert_eq!(runs, want, "{name} {label}: inverse cells");
            assert_eq!(
                composer.vim_mode(),
                step["mode"].as_str(),
                "{name} {label}: mode"
            );
            assert_eq!(
                composer.vim_indicator().is_some(),
                step["rows"][footer.to_string()]
                    .as_str()
                    .unwrap()
                    .starts_with("  -- "),
                "{name} {label}: indicator"
            );
        }
    }

    #[test]
    fn single_line_modes_replay_the_recording() {
        replay("modes-single");
    }

    #[test]
    fn empty_draft_modes_replay_the_recording() {
        replay("modes-empty");
    }

    #[test]
    fn multiline_modes_replay_the_recording() {
        replay("modes-multiline");
    }

    #[test]
    fn jj_remaps_within_its_window_only() {
        replay("remap-jj");
    }

    #[test]
    fn rejected_and_accepted_remaps_replay_the_recording() {
        replay("remap-invalid");
        replay("remap-nfd");
        replay("remap-wide");
    }

    #[test]
    fn other_editor_modes_type_the_keys() {
        for name in ["literal-normal", "literal-absent", "literal-invalid"] {
            replay(name);
        }
    }

    #[test]
    fn clearing_a_visual_line_keeps_the_selection_inside_the_draft() {
        let mut composer = composer_for(&serde_json::json!({"editorMode": "vim"}));
        let now = Instant::now();
        for key in [Key::Char('a'), Key::Char('b'), Key::Esc, Key::Char('V')] {
            press(&mut composer, key, now);
        }
        assert_eq!(composer.vim_selection(), Some((0, 2)));
        press(&mut composer, Key::CtrlC, now);
        assert!(composer.draft().is_empty());
        assert_eq!(composer.vim_selection(), Some((0, 1)));
        press(&mut composer, Key::Char('v'), now);
        assert_eq!(composer.vim_selection(), Some((0, 0)));
    }

    #[test]
    fn the_remap_filter_follows_hn() {
        let settings: Value = serde_json::from_str(
            r#"{"jj": "<Esc>", "jK": "<ESC>", "kk": "x", "q": "<Esc>", "qqq": "<Esc>",
                "ww": "Esc", "  ": "<Esc>", "a\u00a0": "<Esc>", "\uff4a\uff4a": "<esc>",
                "e\u0301e\u0301": "<Esc>", "q\u0307": "<Esc>", "a\u200b": "<Esc>",
                "a\ue000": "<Esc>", "a\u0378": "<Esc>", "dd": 5}"#,
        )
        .unwrap();
        let mut kept: Vec<_> = insert_remaps(settings.as_object().unwrap())
            .into_iter()
            .collect();
        kept.sort();
        assert_eq!(kept, ["jK", "jj", "éé", "\u{ff4a}\u{ff4a}"]);
    }

    #[test]
    fn the_indicator_comes_before_the_footer_row() {
        // vim-modes-120x40.json, modes-empty: start, esc-1 and v.
        let row = "  ⏸ manual mode on · ? for shortcuts";
        assert_eq!(
            indicated(row, Some("INSERT")),
            "  -- INSERT -- ⏸ manual mode on"
        );
        assert_eq!(indicated(row, None), row);
        assert_eq!(
            indicated("  ⏸ manual mode on", Some("VISUAL LINE")),
            "  -- VISUAL LINE -- ⏸ manual mode on"
        );
    }

    #[test]
    fn the_mode_is_known_without_an_indicator() {
        let mut composer = composer_for(&serde_json::json!({"editorMode": "vim"}));
        let at = Instant::now();
        assert_eq!(composer.vim_mode(), Some("INSERT"));
        press(&mut composer, Key::Esc, at);
        assert_eq!(composer.vim_mode(), Some("NORMAL"));
        assert_eq!(composer.vim_indicator(), None);
        // Esc in NORMAL arms neither clearing nor the rewind.
        press(&mut composer, Key::Char('i'), at);
        press(&mut composer, Key::Char('x'), at);
        press(&mut composer, Key::Esc, at);
        assert!(composer
            .handle(super::super::Input::Key(Key::Esc), at, WIDTH, ROWS)
            .is_empty());
        assert!(composer
            .handle(super::super::Input::Key(Key::Esc), at, WIDTH, ROWS)
            .is_empty());
        assert_eq!(composer.draft().text(), "x");
        assert_eq!(composer_for(&Value::Null).vim_mode(), None);
    }
}
