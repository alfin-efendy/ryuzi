//! Vim modes of the draft when `editorMode` is `vim` (spec f02 R50): INSERT, NORMAL, VISUAL and
//! VISUAL LINE, the keys that move between them, the mode the footer's indicator names, and
//! INSERT's key-sequence remaps (`vimInsertModeRemaps`), as fixtures/terminal/vim-modes-120x40.json
//! records them and chunk-d3cxpte3.js (`I4i`, `tt`, `he`, `hn` and `Gt`) defines them; and the
//! motions and finds of NORMAL and the visual modes with their counts, the column `j` and `k`
//! keep and the last find, as fixtures/terminal/vim-motions-120x40.json records them and
//! chunk-d3cxpte3.js (`an`, `Qe`, `Ht`, `Jt`, `qt`, `wn`, `En`, `Rn` and `zt`) defines them.
//! Operators act on these motions and selections (vim-operators-120x40.json), and operators and
//! the visual modes on text objects (vim-text-objects-120x40.json); p and P put the register back,
//! `.` repeats the last change and `u` undoes (vim-registers-and-repeat-120x40.json).

mod motions;
mod objects;
mod operators;
mod registers;

use std::collections::HashSet;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

use super::{Composer, Draft, Effect, Key};
use crate::domain::turn::is_whitespace;
use motions::{Text, END};
use operators::{Action, Change, Register};
use registers::enters_insert;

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
    /// The NORMAL or visual command waiting for its next key.
    command: Command,
    /// The column `j`, `k`, `gj` and `gk` aim for.
    wanted: Option<Wanted>,
    /// The last f, F, t or T and the grapheme it looked for, which `;` and `,` repeat.
    last_find: Option<(char, Vec<char>)>,
    register: Option<Register>,
    change: Option<Change>,
    /// The text typed since INSERT was entered (chunk-d3cxpte3.js `insertedText`).
    inserted: String,
    /// The draft's text when a command entered INSERT (`Ke`).
    entered: Option<String>,
    /// Whether the last change entered this INSERT and waits for its typed text (`le`).
    insert_change: bool,
    /// While `.` replays the last change, which records none.
    repeating: bool,
    /// Whether the last `.` changed the draft on its way, also when it ended on the same text.
    repeat_edited: bool,
    /// Whether a change was kept as an undo step since the mode last changed (chunk-7efwbsvy.js
    /// `Oi`).
    undo_stepped: bool,
}

/// The highest count (chunk-d3cxpte3.js `gt`).
const COUNT_CAP: usize = 10_000;

/// A command of NORMAL or a visual mode waiting for its next key (chunk-d3cxpte3.js `Qe`, `Jt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Idle,
    /// A count being typed.
    Count(usize),
    /// f, F, t or T with its count, waiting for the grapheme to find.
    Find(char, usize),
    /// g with its count, waiting for j, k or g.
    G(usize),
    /// d, c or y with optional counts before and after the operator.
    Operator(char, Option<usize>, Option<usize>),
    OperatorFind(char, usize, char),
    OperatorG(char, usize),
    /// d, c or y with its count and scope (inner or not), waiting for a text object.
    OperatorObject(char, usize, bool),
    /// A visual mode's scope (inner or not), waiting for a text object.
    Object(bool),
    Replace(usize),
    Indent(char, usize),
}

/// The column `j`, `k`, `gj` and `gk` aim for, kept while the cursor stays at `offset` in `text`
/// (chunk-d3cxpte3.js `pe`); `END` past every line's end after `$`.
#[derive(Debug, Clone)]
struct Wanted {
    column: usize,
    offset: usize,
    text: Vec<char>,
}

/// What a NORMAL key leaves to the composer.
enum Normal {
    Done,
    /// The key as without Vim.
    Composer,
    /// `k` on the first line and `j` on the last recall the history (chunk-d3cxpte3.js `an`).
    HistoryUp,
    HistoryDown,
    /// `u` undoes as `chat:undo` does (chunk-d3cxpte3.js `onUndo`).
    Undo,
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
            command: Command::Idle,
            wanted: None,
            last_find: None,
            register: None,
            change: None,
            inserted: String::new(),
            entered: None,
            insert_change: false,
            repeating: false,
            repeat_edited: false,
            undo_stepped: false,
        }
    }

    /// INSERT to NORMAL, as Esc leaves it: the cursor one grapheme left unless a line starts
    /// there. The draft is not changed. The text typed joins the change that entered INSERT, or
    /// is a change of its own (chunk-d3cxpte3.js `J`).
    fn leave_insert(&mut self, draft: &mut Draft) {
        let inserted = std::mem::take(&mut self.inserted);
        let entered = self.entered.take();
        let waiting = std::mem::take(&mut self.insert_change);
        match self.change.as_mut() {
            Some(change) if waiting && matches!(change.action, Action::Visual { .. }) => {
                change.inserted = Some(inserted);
            }
            Some(change)
                if waiting
                    && enters_insert(&change.action)
                    && (!inserted.is_empty() || entered == Some(draft.text())) =>
            {
                change.inserted = Some(inserted);
            }
            _ if !inserted.is_empty() => {
                self.change = Some(Change {
                    action: Action::Insert(inserted),
                    count: 1,
                    inserted: None,
                });
            }
            _ => {}
        }
        let at = draft.cursor();
        if at > 0 && draft.chars()[at - 1] != '\n' {
            draft.left();
        }
        self.enter_normal();
    }

    /// INSERT entered by a command, with nothing typed yet (chunk-d3cxpte3.js `Ue`).
    fn start_insert(&mut self, draft: &Draft) {
        self.mode = Mode::Insert;
        self.command = Command::Idle;
        self.wanted = None;
        self.inserted.clear();
        self.insert_change = false;
        self.entered = Some(draft.text());
    }

    /// A click moved the cursor: `j` and `k` aim for its column (chunk-7efwbsvy.js `Jk` calls
    /// `forgetColumnRef`; fixtures/terminal/draft-clicks-120x40.json, vim).
    pub(super) fn forget_column(&mut self) {
        self.wanted = None;
    }

    /// NORMAL with no command waiting and no column kept.
    fn enter_normal(&mut self) {
        self.mode = Mode::Normal;
        self.command = Command::Idle;
        self.wanted = None;
    }

    /// A key in NORMAL (chunk-d3cxpte3.js `an`): Esc ends a waiting command; Enter, and Up, Down
    /// and Left on an empty draft with none waiting, are the composer's; `k` on the first line and
    /// `j` on the last recall the history; the arrows are `h`, `j`, `k` and `l`, Backspace is a
    /// motion and a key that a find cannot take ends it.
    fn normal_key(&mut self, key: Key, draft: &mut Draft, width: usize) -> Normal {
        let idle = self.command == Command::Idle;
        let finding = matches!(
            self.command,
            Command::Find(..) | Command::OperatorFind(..) | Command::Replace(_)
        );
        let text = draft.chars();
        let at = draft.cursor();
        let first_line = text.iter().position(|c| *c == '\n').is_none_or(|n| at <= n);
        let last_line = text.iter().rposition(|c| *c == '\n').is_none_or(|n| at > n);
        let typed = match key {
            Key::Esc => {
                self.command = Command::Idle;
                return Normal::Done;
            }
            Key::Up | Key::Down if idle => return Normal::Composer,
            Key::Left if idle && text.is_empty() => return Normal::Composer,
            Key::Char('k') if idle && first_line => return Normal::HistoryUp,
            Key::Char('j') if idle && last_line => return Normal::HistoryDown,
            Key::Char('u') if matches!(self.command, Command::Idle | Command::Count(_)) => {
                self.command = Command::Idle;
                self.wanted = None;
                return Normal::Undo;
            }
            Key::Left => (!finding).then_some('h'),
            Key::Right => (!finding).then_some('l'),
            Key::Up => (!finding).then_some('k'),
            Key::Down => (!finding).then_some('j'),
            Key::Backspace
                if matches!(
                    self.command,
                    Command::Idle | Command::Count(_) | Command::Operator(..)
                ) =>
            {
                Some('\u{8}')
            }
            Key::Backspace | Key::Delete if finding => None,
            Key::Delete if idle || matches!(self.command, Command::Operator(..)) => Some('x'),
            Key::Char(c) => Some(c),
            Key::Backspace | Key::Delete | Key::Home | Key::End => return Normal::Done,
            _ => return Normal::Composer,
        };
        if matches!(typed, Some('v' | 'V'))
            && matches!(self.command, Command::Idle | Command::Count(_))
        {
            self.visual(typed == Some('V'), at);
        } else {
            self.command(typed, draft, width);
        }
        Normal::Done
    }

    /// A key in VISUAL or VISUAL LINE (chunk-d3cxpte3.js `an`): Esc ends a waiting command, or
    /// returns to NORMAL with the cursor off a line's end; a Ctrl or Meta key returns to NORMAL;
    /// the arrows and Enter move as `h`, `j`, `k` and `l` with no command waiting. `false` for a
    /// key that is the composer's.
    fn visual_key(&mut self, key: Key, draft: &mut Draft, width: usize) -> bool {
        let ready = matches!(self.command, Command::Idle | Command::Count(_));
        let typed = match key {
            Key::Esc if self.command != Command::Idle => {
                self.command = Command::Idle;
                return true;
            }
            Key::Esc => {
                let rest = Text::new(draft.chars()).rest(draft.cursor());
                draft.set_cursor(rest);
                self.enter_normal();
                return true;
            }
            // Ctrl+C and Ctrl+D keep their draft and exit keys.
            Key::CtrlC | Key::CtrlD => return false,
            // A Ctrl or Meta key leaves a visual mode; Ctrl+Y puts nothing there
            // (fixtures/terminal/vim-turn-keys-120x40.json, yiw-visual and yiw-vline).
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
            | Key::CtrlY
            | Key::CtrlHome
            | Key::CtrlEnd
            | Key::Meta(_)
            | Key::MetaEnter
            | Key::MetaBackspace => {
                self.enter_normal();
                return true;
            }
            Key::Left => ready.then_some('h'),
            Key::Right => ready.then_some('l'),
            Key::Up => ready.then_some('k'),
            Key::Down => ready.then_some('j'),
            Key::Enter => Some(if ready { 'j' } else { '\n' }),
            Key::Backspace => ready.then_some('\u{8}'),
            Key::Delete if self.command == Command::Idle => Some('x'),
            Key::Delete => None,
            Key::Char(c) => Some(c),
            _ => return true,
        };
        match typed {
            Some(kind @ ('v' | 'V')) if ready => {
                let line = kind == 'V';
                if line == (self.mode == Mode::VisualLine) {
                    let text = draft.chars().to_vec();
                    let at = draft.cursor();
                    let rest = Text::new(&text).rest(at);
                    draft.set_cursor(rest);
                    let wanted = self
                        .wanted
                        .take()
                        .filter(|w| w.offset == at && w.text == text);
                    self.enter_normal();
                    self.wanted = wanted.map(|wanted| Wanted {
                        offset: rest,
                        ..wanted
                    });
                } else {
                    self.mode = if line { Mode::VisualLine } else { Mode::Visual };
                    self.command = Command::Idle;
                }
            }
            typed => self.command(typed, draft, width),
        }
        true
    }

    /// VISUAL, or VISUAL LINE for `line`, anchored at `at`, keeping the column.
    fn visual(&mut self, line: bool, at: usize) {
        self.anchor = at;
        self.command = Command::Idle;
        self.mode = if line { Mode::VisualLine } else { Mode::Visual };
    }

    /// `typed` after the command waiting for it, in NORMAL or a visual mode (chunk-d3cxpte3.js
    /// `Qe`, `Ht`, `wn` and `Rn`, and `Jt`, `qt` and `En`). `None` is a key that only ends the
    /// command. A NORMAL cursor rests off a line's end; a visual one may stand on it.
    fn command(&mut self, typed: Option<char>, draft: &mut Draft, width: usize) {
        let visual = self.mode != Mode::Normal;
        let command = std::mem::replace(&mut self.command, Command::Idle);
        if self.operator_key(command, typed, draft, width) {
            return;
        }
        let chars = draft.chars().to_vec();
        let text = Text::new(&chars);
        let at = draft.cursor();
        let column = match &self.wanted {
            Some(wanted) if wanted.offset == at && wanted.text == chars => wanted.column,
            _ => text.column(at),
        };
        let kept = |column: usize, offset: usize| {
            Some(Wanted {
                column,
                offset,
                text: chars.clone(),
            })
        };
        // Where the cursor is set, and the column kept after it: unchanged unless a key names one;
        // forgotten when the cursor is set.
        let mut to = None;
        let mut wanted = None;
        let (count, counted) = match command {
            Command::Count(count) => (count, true),
            _ => (1, false),
        };
        match (command, typed) {
            (Command::Find(kind, count), typed) => {
                if let Some(c) = typed {
                    self.last_find = Some((kind, vec![c]));
                }
                to = typed.and_then(|c| text.find(kind, &[c], count, at));
            }
            (Command::G(count), Some(key @ ('j' | 'k'))) => {
                let screen = text.screen(&draft.rows(width), key == 'j', count, at, column);
                let offset = match visual {
                    true => screen.offset,
                    false => text.rest(screen.offset),
                };
                if visual || offset != at {
                    to = Some(offset);
                    wanted = Some(screen.column.and_then(|column| kept(column, offset)));
                }
            }
            (Command::G(count), Some('g')) => {
                to = Some(if count > 1 { text.line(count) } else { 0 })
            }
            (Command::G(_), _) | (_, None) => {}
            (Command::Idle, Some(digit @ '1'..='9'))
            | (Command::Count(_), Some(digit @ '0'..='9')) => {
                let digit = digit.to_digit(10).unwrap_or(0) as usize;
                let count = if counted { count * 10 + digit } else { digit };
                self.command = Command::Count(count.min(COUNT_CAP));
            }
            (Command::Idle, Some('0')) => to = Some(text.line_start(at)),
            (_, Some('G')) => {
                to = Some(if counted {
                    text.line(count)
                } else {
                    text.last_line()
                })
            }
            (_, Some(key @ ('j' | 'k'))) => {
                let found = text.logical(key == 'j', count, at, column);
                let offset = match (visual, found) {
                    (true, found) => found.unwrap_or(at),
                    (false, Some(found)) => text.rest(found),
                    (false, None) => at,
                };
                if visual || found.is_some() {
                    to = Some(offset);
                }
                wanted = Some(kept(column, offset));
            }
            (_, Some('$')) => {
                let offset = match visual {
                    true => text.line_end(at),
                    false => text.last_char(at),
                };
                to = Some(offset);
                wanted = Some(kept(END, offset));
            }
            (
                _,
                Some(
                    key @ ('h' | 'l' | ' ' | '\u{8}' | 'w' | 'b' | 'e' | 'W' | 'B' | 'E' | '^'
                    | '%'),
                ),
            ) if !(key == '%' && counted) => {
                let offset = match (visual, key) {
                    (true, _) => text.motion(key, at, count),
                    (false, ' ' | '\u{8}') => text.rest(text.spaced(key, at, count)),
                    (false, _) => text.rest(text.motion(key, at, count)),
                };
                if offset != at || !matches!(key, 'h' | 'l' | ' ' | '\u{8}' | '%') {
                    to = Some(offset);
                }
            }
            (_, Some(kind @ ('f' | 'F' | 't' | 'T'))) => self.command = Command::Find(kind, count),
            (_, Some('g')) => self.command = Command::G(count),
            (_, Some(key @ (';' | ','))) => to = self.repeat_find(key == ',', count, &text, at),
            (_, Some(key @ ('i' | 'I' | 'a' | 'A' | 'o' | 'O'))) if !visual => {
                self.insert(key, draft);
                return;
            }
            _ => {}
        }
        if let Some(to) = to {
            draft.set_cursor(to);
        }
        match wanted {
            Some(wanted) => self.wanted = wanted,
            None if to.is_some() => self.wanted = None,
            None => {}
        }
    }

    /// `;` repeats the last find and `,` repeats it the other way; a `t` or `T` next to its
    /// grapheme looks for the one after (chunk-d3cxpte3.js `zt`).
    fn repeat_find(&self, reverse: bool, count: usize, text: &Text, at: usize) -> Option<usize> {
        let (kind, grapheme) = self.last_find.as_ref()?;
        let kind = match (reverse, *kind) {
            (false, kind) => kind,
            (true, 'f') => 'F',
            (true, 'F') => 'f',
            (true, 't') => 'T',
            (true, _) => 't',
        };
        let next_to = matches!(kind, 't' | 'T') && text.find(kind, grapheme, 1, at) == Some(at);
        let count = if next_to && count == 1 { 2 } else { count };
        text.find(kind, grapheme, count, at)
    }

    /// A NORMAL key that enters INSERT: i, I, a, A, o and O (chunk-d3cxpte3.js `tt` and `he`).
    fn insert(&mut self, key: char, draft: &mut Draft) {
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
            _ => return,
        }
        self.start_insert(draft);
        let action = match key {
            'o' | 'O' => Action::OpenLine(key == 'O'),
            _ => Action::InsertCommand(key),
        };
        self.record(action, 1);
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
            && now < pending.at + REMAP_WINDOW
            && draft.cursor() == pending.after
            && before.ends_with(&pending.grapheme))
        .then(|| pending.grapheme.chars().count())
    }

    /// After `typed` was typed in INSERT: it waits for a second key when a remap starts with it.
    fn typed(&mut self, typed: char, now: Instant, draft: &Draft) {
        let grapheme: String = typed.to_string().nfc().collect();
        self.inserted.push_str(&grapheme);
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
                let start = objects::snap(text, low).start;
                let end = objects::snap(text, high + next).end;
                Some((start, end))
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

    /// Whether Vim takes Esc before a running Turn: in every mode but NORMAL (chunk-7efwbsvy.js
    /// `isVimEditing`, which `NCe` counts in `isEscapeTaken`).
    pub fn vim_editing(&self) -> bool {
        self.vim_mode()
            .is_some_and(|mode| mode != Mode::Normal.name())
    }

    /// The draft's characters a visual mode selects, drawn in inverse video in place of the
    /// cursor's cell.
    pub fn vim_selection(&self) -> Option<(usize, usize)> {
        self.vim.as_ref()?.selection(&self.draft)
    }

    /// `key` as the Vim mode reads it at `now` on a draft that wraps at `width` cells, or `None`
    /// for a key the composer handles as it does with Vim off: INSERT's keys but Esc and a
    /// completed remap, and in NORMAL Enter, Up and Down with no command waiting, Tab and the Ctrl
    /// and Meta keys (chunk-d3cxpte3.js `an`). Any key ends a remap's wait.
    pub(super) fn vim_key(&mut self, key: Key, now: Instant, width: usize) -> Option<Vec<Effect>> {
        let vim = self.vim.as_mut()?;
        let pending = vim.pending.take();
        let draft = &mut self.draft;
        match (vim.mode, key) {
            (Mode::Insert, Key::Esc) => vim.leave_insert(draft),
            (Mode::Insert, Key::Char(c)) => {
                let length = vim.completes(pending, c, now, draft)?;
                let at = draft.cursor();
                draft.replace(at - length, at, "");
                // The remap's first key is no typed text (chunk-d3cxpte3.js `tn`).
                let kept = vim.inserted.chars().count().saturating_sub(length);
                vim.inserted = vim.inserted.chars().take(kept).collect();
                vim.leave_insert(draft);
            }
            (Mode::Insert, _) => return None,
            (Mode::Normal, key) => match vim.normal_key(key, draft, width) {
                Normal::Done => {}
                Normal::Composer => return None,
                Normal::Undo => {
                    self.undo(now);
                    // Undoing keeps no undo step of its own.
                    self.undo_owed = None;
                }
                recall @ (Normal::HistoryUp | Normal::HistoryDown) => {
                    match recall {
                        Normal::HistoryUp => self.history_up(),
                        _ => self.history_down(),
                    }
                    // The recalled entry's cursor rests on its last grapheme
                    // (vim-motions-120x40.json, history k-first).
                    let rest = Text::new(self.draft.chars()).rest(self.draft.cursor());
                    self.draft.set_cursor(rest);
                }
            },
            (_, key) => {
                if !vim.visual_key(key, draft, width) {
                    return None;
                }
            }
        }
        Some(Vec::new())
    }

    /// After the composer handled `key` in INSERT: a typed character that starts a remap waits for
    /// the next key. A line break Enter or Ctrl+J inserted joins the typed text, in place of the
    /// backslash Enter took (chunk-d3cxpte3.js `recordInsert`).
    pub(super) fn vim_typed(&mut self, key: Key, now: Instant) {
        let Some(vim) = self.vim.as_mut().filter(|vim| vim.mode == Mode::Insert) else {
            return;
        };
        match key {
            Key::Char(c) => vim.typed(c, now, &self.draft),
            // Both keys trim the last typed grapheme, even when Delete edits
            // the text ahead of the cursor (chunk-d3cxpte3.js `an`).
            Key::Backspace | Key::Delete => {
                if let Some((start, _)) = vim.inserted.grapheme_indices(true).next_back() {
                    vim.inserted.truncate(start);
                }
            }
            Key::Enter | Key::Newline if self.draft.before_cursor() == Some('\n') => {
                if key == Key::Enter && vim.inserted.ends_with('\\') {
                    vim.inserted.pop();
                }
                vim.inserted.push('\n');
            }
            _ => {}
        }
    }

    /// A draft saved in INSERT can have its cursor past the last character of a line.
    /// NORMAL rests on that character unless it belongs to a placeholder (chunk-7efwbsvy.js `_v`).
    pub(super) fn vim_rest_after_undo(&mut self) {
        if self.vim_mode() == Some(Mode::Normal.name()) {
            let chars = self.draft.chars();
            let rest = Text::new(chars).rest(self.draft.cursor());
            if objects::placeholder(chars, rest).is_none() {
                self.draft.set_cursor(rest);
            }
        }
    }

    /// Whether the key just read was a `.` that changed the draft on its way to a text equal to
    /// the one before it: the reference keeps the text before the key as an undo step then too.
    pub(super) fn vim_repeat_edited(&mut self) -> bool {
        self.vim
            .as_mut()
            .is_some_and(|vim| std::mem::take(&mut vim.repeat_edited))
    }

    /// Whether the edit is an immediate undo step (chunk-7efwbsvy.js `immediate`).
    /// With Vim on, every change outside INSERT and the first in each INSERT qualify.
    pub(super) fn vim_undo_step(&mut self, before: Option<&str>) -> bool {
        let Some(vim) = self.vim.as_mut() else {
            return false;
        };
        let own = before != Some(Mode::Insert.name()) || !vim.undo_stepped;
        vim.undo_stepped = true;
        own
    }

    /// After a key read in the mode `before`: a mode change makes the next INSERT change an undo
    /// step of its own (chunk-7efwbsvy.js, the vim input's `onModeChange`).
    pub(super) fn vim_mode_after(&mut self, before: Option<&str>) {
        if self.vim_mode() != before {
            if let Some(vim) = self.vim.as_mut() {
                vim.undo_stepped = false;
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
    use super::operators::{Action, Motion};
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

    fn motions_fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../../../../../../tests/fixtures/terminal/vim-motions-120x40.json"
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
            "Down" => Key::Down,
            "Left" => Key::Left,
            "Right" => Key::Right,
            "Delete" => Key::Delete,
            "Backspace" => Key::Backspace,
            "Space" => Key::Char(' '),
            "Ctrl+W" => Key::CtrlW,
            "Ctrl+Y" => Key::CtrlY,
            other if other.chars().count() == 1 => Key::Char(other.chars().next().unwrap()),
            other => panic!("unexpected key {other}"),
        }
    }

    fn press(composer: &mut Composer, key: Key, at: Instant) {
        composer.handle(super::super::Input::Key(key), at, WIDTH, ROWS);
    }

    /// Plays `step`'s keys from `at`, each recorded step of them in turn ('|' between them), with
    /// the gaps a single step recorded between its keys, and returns the time after the last.
    fn play(composer: &mut Composer, step: &Value, mut at: Instant) -> Instant {
        let Some(keys) = step["keys"].as_str() else {
            return at;
        };
        let gaps = step["gapsMs"].as_array().cloned().unwrap_or_default();
        for part in keys.split(" | ") {
            if let Some(text) = part.strip_prefix("text ") {
                let text: String = serde_json::from_str(text).unwrap();
                let count = text.chars().count();
                for (index, c) in text.chars().enumerate() {
                    composer.set_typing(index + 1 < count);
                    press(composer, Key::Char(c), at);
                }
                continue;
            }
            for (index, name) in part.split(", ").enumerate() {
                if index > 0 {
                    let gap = gaps.get(index - 1).and_then(Value::as_u64).unwrap_or(40);
                    at += Duration::from_millis(gap);
                }
                press(composer, key_named(name), at);
            }
        }
        at
    }

    /// The fullscreen frame's rows and inverse runs at 120x40 for `composer`'s draft.
    fn drawn(composer: &Composer) -> (Vec<String>, Vec<(usize, usize, usize)>) {
        let area = Rect::new(0, 0, 120, 40);
        let mut buffer = Buffer::empty(area);
        let frame = Frame {
            workspace: "w",
            draft: DraftView::new(composer.draft(), 120)
                .with_selection(composer.draft(), 120, composer.vim_selection())
                .with_history(composer.history_label()),
            footer: Some(match composer.prefill_notice() {
                Some(notice) => format!("  {notice}\n  ⏸ manual mode on"),
                None => "  ⏸ manual mode on".into(),
            }),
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
        replay_case(&fixture(), name);
    }

    /// Replays each step of the recorded `case` of `fixture`, from its prefilled draft if it has
    /// one.
    fn replay_case(fixture: &Value, name: &str) {
        let case = &fixture["expected"]["cases"][name];
        let mut composer = composer_for(&case["settings"]);
        let mut at = Instant::now();
        if let Some(text) = case["prefill"].as_str() {
            composer.prefill(text, at);
        }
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

    #[test]
    fn word_and_line_motions_replay_the_recording() {
        replay_case(&motions_fixture(), "words");
    }

    #[test]
    fn j_and_k_keep_their_column_as_recorded() {
        replay_case(&motions_fixture(), "lines");
    }

    /// fixtures/terminal/draft-clicks-120x40.json, vim: after a click `j` aims for the clicked
    /// column, also when the click leaves the cursor where it was (chunk-7efwbsvy.js `Jk` calls
    /// `forgetColumnRef`).
    #[test]
    fn a_click_forgets_the_column_j_and_k_kept() {
        let mut composer = composer_for(&serde_json::json!({"editorMode": "vim"}));
        let at = Instant::now();
        composer.prefill("alpha bravo charlie\ndelta echo foxtrot golf hotel", at);
        press(&mut composer, Key::Esc, at);
        press(&mut composer, Key::Char('k'), at);
        // On the shorter first line's last character, keeping the column of 'l' in "hotel".
        assert_eq!(composer.draft().cursor(), 18);
        composer.click_draft(0, 18, WIDTH);
        assert_eq!(composer.draft().cursor(), 18);
        press(&mut composer, Key::Char('j'), at);
        assert_eq!(composer.draft().cursor(), 20 + 18);
    }

    #[test]
    fn gj_and_gk_move_by_drawn_row_as_recorded() {
        replay_case(&motions_fixture(), "wrap");
    }

    #[test]
    fn screen_motions_skip_leading_spaces_only_on_continuation_rows() {
        // chunk-vd2jpngb.js Qt, getPositionFromOffset and getOffsetFromPosition.
        let mut composer = composer_for(&serde_json::json!({"editorMode": "vim"}));
        let at = Instant::now();
        composer.prefill(&format!("{}  abc\n  def", "x".repeat(WIDTH)), at);
        press(&mut composer, Key::Esc, at);
        for key in "gglgj".chars() {
            press(&mut composer, Key::Char(key), at);
        }
        // Column one on the continuation is b. The next line keeps its indentation.
        assert_eq!(composer.draft().cursor(), WIDTH + 3);
        for key in "gj".chars() {
            press(&mut composer, Key::Char(key), at);
        }
        assert_eq!(composer.draft().cursor(), WIDTH + 7);
        for key in "2gk".chars() {
            press(&mut composer, Key::Char(key), at);
        }
        assert_eq!(composer.draft().cursor(), 1);
    }

    #[test]
    fn finds_and_their_repeats_replay_the_recording() {
        replay_case(&motions_fixture(), "find");
    }

    #[test]
    fn visual_motions_extend_from_the_anchor_as_recorded() {
        replay_case(&motions_fixture(), "visual");
    }

    #[test]
    fn visual_offsets_and_ranges_include_the_undrawn_line_ends() {
        // The inverse runs alone cannot distinguish $ from the last character, or
        // horizontal motion in VISUAL LINE. Offsets follow qt and En in chunk-d3cxpte3.js.
        let fixture = motions_fixture();
        let case = &fixture["expected"]["cases"]["visual"];
        let mut composer = composer_for(&case["settings"]);
        let mut at = Instant::now();
        composer.prefill(case["prefill"].as_str().unwrap(), at);
        let offsets = [
            45, 44, 0, 0, 1, 3, 6, 9, 24, 28, 45, 28, 27, 25, 19, 29, 0, 11, 17, 17, 17, 18, 17,
            18, 17, 28, 17, 28, 28, 28, 28, 28, 28, 45, 28, 29, 25, 27, 25, 28, 27, 27, 28, 27, 0,
            0, 25, 29, 45, 29, 25, 0, 3, 3, 3,
        ];
        let steps = case["steps"].as_array().unwrap();
        assert_eq!(steps.len(), offsets.len());
        for (step, offset) in steps.iter().zip(offsets) {
            let label = step["after"].as_str().unwrap();
            at = play(&mut composer, step, at) + Duration::from_millis(1500);
            assert_eq!(composer.draft().cursor(), offset, "{label}");
            let range = match step["mode"].as_str().unwrap() {
                "VISUAL LINE" => Some((
                    0,
                    match offset {
                        0..=24 => 24,
                        25..=28 => 28,
                        _ => 45,
                    },
                )),
                "VISUAL" => {
                    let anchor = if label.starts_with("v2") { 27 } else { 0 };
                    Some((anchor, (offset + 1).min(45)))
                }
                _ => None,
            };
            assert_eq!(composer.vim_selection(), range, "{label}");
        }
    }

    #[test]
    fn a_miss_replaces_the_last_find_but_cancelling_and_reversing_do_not() {
        let fixture = motions_fixture();
        let case = &fixture["expected"]["cases"]["find"];
        let mut composer = composer_for(&case["settings"]);
        let mut at = Instant::now();
        composer.prefill(case["prefill"].as_str().unwrap(), at);
        let mut last = None;
        for step in case["steps"].as_array().unwrap() {
            let label = step["after"].as_str().unwrap();
            at = play(&mut composer, step, at) + Duration::from_millis(1500);
            match label {
                "f(" | "2f(" | "9f(" | "j-f(" => last = Some(('f', vec!['('])),
                "F(" | "j-F(" => last = Some(('F', vec!['('])),
                "t)" => last = Some(('t', vec![')'])),
                "T(" => last = Some(('T', vec!['('])),
                "fZ" => last = Some(('f', vec!['Z'])),
                "f-space" => last = Some(('f', vec![' '])),
                _ => {}
            }
            assert_eq!(composer.vim.as_ref().unwrap().last_find, last, "{label}");
        }
    }

    #[test]
    fn tabs_and_combining_marks_replay_the_recording() {
        replay_case(&motions_fixture(), "tab");
    }

    #[test]
    fn k_and_j_at_the_draft_edges_recall_the_history() {
        replay_case(&motions_fixture(), "history");
    }

    #[test]
    fn visual_line_motions_and_cancelled_commands_replay_the_recording() {
        replay_case(&motions_fixture(), "vline");
    }

    #[test]
    fn counted_visual_motions_and_cancelled_commands_replay_the_recording() {
        replay_case(&motions_fixture(), "vcount");
    }

    #[test]
    fn counted_normal_motions_and_cancelled_commands_replay_the_recording() {
        replay_case(&motions_fixture(), "ncount");
    }

    #[test]
    fn counts_stop_at_ten_thousand() {
        let mut composer = composer_for(&serde_json::json!({"editorMode": "vim"}));
        let at = Instant::now();
        composer.prefill(&"a".repeat(12_000), at);
        for key in [Key::Esc, Key::Char('0')] {
            press(&mut composer, key, at);
        }
        for key in "99999l".chars() {
            press(&mut composer, Key::Char(key), at);
        }
        assert_eq!(composer.draft().cursor(), 10_000);
        // A count before % does nothing; one with no bracket on the line does nothing either.
        for key in "3%%".chars() {
            press(&mut composer, Key::Char(key), at);
        }
        assert_eq!(composer.draft().cursor(), 10_000);
    }

    #[test]
    fn esc_ends_a_waiting_command_and_keeps_the_mode() {
        let mut composer = composer_for(&serde_json::json!({"editorMode": "vim"}));
        let at = Instant::now();
        composer.prefill("abc abc\nxyz", at);
        for key in [Key::Esc, Key::Char('g'), Key::Char('g'), Key::Char('v')] {
            press(&mut composer, key, at);
        }
        for key in [Key::Char('2'), Key::Esc, Key::Char('w')] {
            press(&mut composer, key, at);
        }
        assert_eq!(composer.vim_mode(), Some("VISUAL"));
        assert_eq!(composer.draft().cursor(), 4);
        for key in [Key::Char('f'), Key::Esc, Key::Char('a')] {
            press(&mut composer, key, at);
        }
        // a then waits for a text object: the cursor stays, and Esc ends the wait before the
        // mode (vim-text-objects-120x40.json, visual k22 and k23, vcancel k20 to k22).
        assert_eq!(composer.draft().cursor(), 4);
        press(&mut composer, Key::Esc, at);
        assert_eq!(composer.vim_mode(), Some("VISUAL"));
        press(&mut composer, Key::Esc, at);
        assert_eq!(composer.vim_mode(), Some("NORMAL"));
        // A find's grapheme can be v: v does not start a visual mode then.
        for key in [Key::Char('0'), Key::Char('f'), Key::Char('v')] {
            press(&mut composer, key, at);
        }
        assert_eq!(composer.vim_mode(), Some("NORMAL"));
        assert_eq!(composer.draft().cursor(), 0);
    }
    fn operated(before: &str, keys: &str) -> Composer {
        let mut composer = composer_for(&serde_json::json!({"editorMode":"vim"}));
        let now = Instant::now();
        composer.prefill(before, now);
        press(&mut composer, Key::Esc, now);
        for key in keys.chars() {
            press(&mut composer, Key::Char(key), now);
        }
        composer
    }

    #[test]
    fn operators_keep_the_affected_range_for_paste() {
        // Character offsets into the original draft. A last line has a synthetic
        // newline in the register even if none was present in the draft.
        let lines = "one\ntwo\nlast";
        for (before, keys, after, range, linewise, insert) in [
            ("hello world", "0dw", "world", 0..6, false, false),
            ("hello world", "0cw", " world", 0..5, false, true),
            ("hello world", "0yw", "hello world", 0..6, false, false),
            ("x y z w end", "02d2w", "end", 0..8, false, false),
            ("x y z w end", "02c2w", " end", 0..7, false, true),
            ("x y z w end", "02y2w", "x y z w end", 0..8, false, false),
            ("a bc d", "0dfc", " d", 0..4, false, false),
            ("a bc d", "0ctc", "c d", 0..3, false, true),
            ("a bc d", "yFb", "a bc d", 2..5, false, false),
            ("a bc d", "dTb", "a bd", 3..5, false, false),
            (lines, "ggd2d", "last", 0..8, true, false),
            (lines, "gg2cc", "\nlast", 0..8, true, true),
            (lines, "yy", lines, 8..12, true, false),
            (lines, "dd", "one\ntwo", 8..12, true, false),
            (lines, "ggdj", "last", 0..8, true, false),
            (lines, "ck", "one\n", 4..12, true, true),
            (lines, "ygg", lines, 0..12, true, false),
            (lines, "d2gg", "one", 4..12, true, false),
            (lines, "ggcG", "", 0..12, true, true),
            (lines, "ggdgj", "two\nlast", 0..4, false, false),
            (lines, "0ygk", lines, 4..8, false, false),
            (lines, "ggwY", lines, 4..8, true, false),
            (lines, "gglD", "o\ntwo\nlast", 1..3, false, false),
            (lines, "gglC", "o\ntwo\nlast", 1..3, false, true),
            (lines, "S", "one\ntwo\n", 8..12, true, true),
            (lines, "gg4x", "\ntwo\nlast", 0..3, false, false),
            (lines, "gg2s", "e\ntwo\nlast", 0..2, false, true),
            (lines, "ggvld", "e\ntwo\nlast", 0..2, false, false),
            (lines, "vhy", lines, 10..12, false, false),
            (lines, "ggVjc", "\nlast", 0..8, true, true),
            (lines, "vlR", "one\ntwo\n", 8..12, true, true),
            (lines, "ggvlX", "two\nlast", 0..4, true, false),
            (lines, "ggvlY", lines, 0..4, true, false),
            (lines, "ggvlC", "\ntwo\nlast", 0..4, true, true),
            (lines, "ggvlS", "\ntwo\nlast", 0..4, true, true),
            (lines, "ggvlD", "two\nlast", 0..4, true, false),
            ("(xyz) end", "0d%", " end", 0..5, false, false),
            ("abc def", "d0", "f", 0..6, false, false),
            ("e\u{301}xy", "0x", "xy", 0..2, false, false),
        ] {
            let composer = operated(before, keys);
            let vim = composer.vim.as_ref().unwrap();
            assert_eq!(composer.draft().text(), after, "{keys}");
            let mut text: String = before.chars().skip(range.start).take(range.len()).collect();
            if linewise && !text.ends_with('\n') {
                text.push('\n');
            }
            assert_eq!(
                vim.register,
                Some(Register {
                    range,
                    text,
                    linewise
                }),
                "{keys}"
            );
            assert_eq!(
                vim.mode,
                if insert { Mode::Insert } else { Mode::Normal },
                "{keys}"
            );
        }
    }

    #[test]
    fn a_yank_or_missed_find_keeps_the_last_change() {
        let composer = operated("a b c d rest", "02d2wyydfz");
        let vim = composer.vim.as_ref().unwrap();
        assert_eq!(
            vim.change,
            Some(Change {
                action: Action::Operator('d', Motion::Key('w')),
                count: 4,
                inserted: None,
            })
        );
        assert_eq!(vim.register.as_ref().unwrap().text, "rest\n");
        assert_eq!(vim.last_find, Some(('f', vec!['z'])));
    }

    #[test]
    fn replacements_case_indent_and_join_keep_the_register() {
        for (before, keys, after, cursor) in [
            ("abcd", "2rZ", "ZZcd", 1),
            ("abcd", "5rZ", "abcd", 0),
            ("aBcd", "2~", "Abcd", 2),
            ("abc\ndef", "vjrz", "zzz\nzef", 0),
            ("abc\ndef", "VjU", "ABC\nDEF", 0),
            ("aBCd", "vllu", "abcd", 0),
            ("abc\ndef", "2>>", "  abc\n  def", 2),
            ("abc\n  def", "Vj2>", "    abc\n      def", 4),
            ("abc\n\tdef", "Vj<", "abc\ndef", 0),
            ("abc\n  def\n)", "3J", "abc def)", 7),
            ("abc\n  def\n)", "VjJ", "abc def\n)", 3),
        ] {
            let composer = operated(before, &format!("ggyl{keys}"));
            assert_eq!(composer.draft().text(), after, "{keys}");
            assert_eq!(composer.draft().cursor(), cursor, "{keys}");
            assert_eq!(composer.vim.unwrap().register.unwrap().text, "a", "{keys}");
        }
    }

    #[test]
    fn operator_edges_respect_whole_lines_and_motion_boundaries() {
        for (before, keys, after, cursor, mode) in [
            ("ab\ncd", "ggd5gj", "ab\ncd", 3, Mode::Normal),
            ("ab\ncd", "ggdw", "\ncd", 0, Mode::Normal),
            ("ab\ncd", "gg2dw", "", 0, Mode::Normal),
            ("ab\ncd", "gg2cw", "", 0, Mode::Insert),
            ("abc", "2dd", "abc", 2, Mode::Normal),
            ("abc", "2>>", "abc", 2, Mode::Normal),
            ("abc", "3J", "abc", 0, Mode::Normal),
            ("abc", "d$", "ab", 1, Mode::Normal),
            ("abc", "0ch", "abc", 0, Mode::Insert),
            ("abc", "0dfz", "abc", 0, Mode::Normal),
            ("abc", "0d2%", "abc", 0, Mode::Normal),
            ("abc", "0xX", "bc", 0, Mode::Normal),
            ("abc", "0ldh", "bc", 0, Mode::Normal),
            ("abc", "0dl", "bc", 0, Mode::Normal),
            ("ab cd", "0de", " cd", 0, Mode::Normal),
            ("ab cd", "0wdb", "cd", 0, Mode::Normal),
            ("ab cd", "0wcb", "cd", 0, Mode::Insert),
            ("abc", "0vlorZ", "ZZc", 0, Mode::Normal),
            ("a\nb", "Vd", "a", 0, Mode::Normal),
            ("a\nb", "Vc", "a\n", 2, Mode::Insert),
            ("", "s", "", 0, Mode::Insert),
        ] {
            let composer = operated(before, keys);
            assert_eq!(composer.draft().text(), after, "{keys}");
            assert_eq!(composer.draft().cursor(), cursor, "{keys}");
            assert_eq!(composer.vim.unwrap().mode, mode, "{keys}");
        }
    }

    #[test]
    fn visual_lines_up_to_a_closing_line_break_follow_st() {
        // chunk-d3cxpte3.js `St` and `Fe`: a selection reaching the draft's end takes the line
        // break before it, and the register keeps the selected text with one line break.
        for (before, keys, after, cursor, mode, register) in [
            ("a\n", "Vky", "a\n", 0, Mode::Normal, "a\n"),
            ("a\n", "Vkd", "", 0, Mode::Normal, "a\n"),
            ("a\n", "Vkc", "", 0, Mode::Insert, "a\n"),
            ("a\n", "Vd", "a", 0, Mode::Normal, "\n"),
            ("a\nb\n", "kVd", "a", 0, Mode::Normal, "b\n"),
            ("a\nb\n", "kVc", "a\n\n", 2, Mode::Insert, "b\n"),
            ("a\nb\nc", "kVd", "a\nc", 2, Mode::Normal, "b\n"),
        ] {
            let composer = operated(before, keys);
            assert_eq!(composer.draft().text(), after, "{before:?} {keys}");
            assert_eq!(composer.draft().cursor(), cursor, "{before:?} {keys}");
            let vim = composer.vim.unwrap();
            assert_eq!(vim.mode, mode, "{before:?} {keys}");
            let kept = vim.register.unwrap();
            assert_eq!(
                (kept.text.as_str(), kept.linewise),
                (register, true),
                "{before:?} {keys}"
            );
        }
    }

    #[test]
    fn a_delete_of_nothing_records_no_change() {
        // chunk-d3cxpte3.js `oe` and `gn`: an e, E or $ that takes nothing records a change only
        // for c, and c empties the register; h, l, 0, ^ and w that stay put record d and c both
        // and leave the register to y.
        for (keys, change, register) in [
            ("ylkd$", None, "b"),
            ("ylkD", None, "b"),
            ("ylkc$", Some(Action::Operator('c', Motion::Key('$'))), ""),
            ("ylkd0", Some(Action::Operator('d', Motion::Key('0'))), "b"),
            ("ylkch", Some(Action::Operator('c', Motion::Key('h'))), "b"),
        ] {
            let composer = operated("a\n\nb", keys);
            let vim = composer.vim.as_ref().unwrap();
            assert_eq!(
                vim.change.as_ref().map(|c| &c.action),
                change.as_ref(),
                "{keys}"
            );
            assert_eq!(vim.register.as_ref().unwrap().text, register, "{keys}");
            assert_eq!(composer.draft().text(), "a\n\nb", "{keys}");
        }
    }

    // Each launch in vim-operators-120x40.json has its own assertion trail.
    fn replay_operator(name: &str) {
        let fixture = serde_json::from_str(include_str!(
            "../../../../../../../tests/fixtures/terminal/vim-operators-120x40.json"
        ))
        .unwrap();
        replay_case(&fixture, name);
    }

    #[test]
    fn operators_word_replay_the_recording() {
        replay_operator("word");
    }

    #[test]
    fn operators_counts_replay_the_recording() {
        replay_operator("counts");
    }

    #[test]
    fn operators_find_replay_the_recording() {
        replay_operator("find");
    }

    #[test]
    fn operators_double_replay_the_recording() {
        replay_operator("double");
    }

    #[test]
    fn operators_lines_replay_the_recording() {
        replay_operator("lines");
    }

    #[test]
    fn operators_logical_replay_the_recording() {
        replay_operator("logical");
    }

    #[test]
    fn operators_goto_replay_the_recording() {
        replay_operator("goto");
    }

    #[test]
    fn operators_screen_replay_the_recording() {
        replay_operator("screen");
    }

    #[test]
    fn operators_indent_replay_the_recording() {
        replay_operator("indent");
    }

    #[test]
    fn operators_chars_replay_the_recording() {
        replay_operator("chars");
    }

    #[test]
    fn operators_tails_replay_the_recording() {
        replay_operator("tails");
    }

    #[test]
    fn operators_visual_replay_the_recording() {
        replay_operator("visual");
    }

    #[test]
    fn operators_vline_replay_the_recording() {
        replay_operator("vline");
    }

    #[test]
    fn operators_replace_replay_the_recording() {
        replay_operator("replace");
    }

    #[test]
    fn operators_extras_replay_the_recording() {
        replay_operator("extras");
    }

    #[test]
    fn operators_forced_replay_the_recording() {
        replay_operator("forced");
    }

    #[test]
    fn operators_back_replay_the_recording() {
        replay_operator("back");
    }

    // Each launch in vim-text-objects-120x40.json has its own assertion trail.
    fn replay_object(name: &str) {
        let fixture = serde_json::from_str(include_str!(
            "../../../../../../../tests/fixtures/terminal/vim-text-objects-120x40.json"
        ))
        .unwrap();
        replay_case(&fixture, name);
    }

    #[test]
    fn objects_word_replay_the_recording() {
        replay_object("word");
    }

    #[test]
    fn objects_blank_replay_the_recording() {
        replay_object("blank");
    }

    #[test]
    fn objects_bigword_replay_the_recording() {
        replay_object("bigword");
    }

    #[test]
    fn objects_parens_replay_the_recording() {
        replay_object("parens");
    }

    #[test]
    fn objects_brackets_replay_the_recording() {
        replay_object("brackets");
    }

    #[test]
    fn objects_quotes_replay_the_recording() {
        replay_object("quotes");
    }

    #[test]
    fn objects_missing_replay_the_recording() {
        replay_object("missing");
    }

    #[test]
    fn objects_emptydraft_replay_the_recording() {
        replay_object("emptydraft");
    }

    #[test]
    fn objects_nested_replay_the_recording() {
        replay_object("nested");
    }

    #[test]
    fn objects_visual_replay_the_recording() {
        replay_object("visual");
    }

    #[test]
    fn objects_cancel_replay_the_recording() {
        replay_object("cancel");
    }

    #[test]
    fn objects_counts_replay_the_recording() {
        replay_object("counts");
    }

    #[test]
    fn objects_vcancel_replay_the_recording() {
        replay_object("vcancel");
    }

    #[test]
    fn text_objects_edit_the_selected_range() {
        // (draft, keys, after, cursor, mode, register text) from chunk-d3cxpte3.js `Le` and `Pe`.
        for (before, keys, after, cursor, mode, register) in [
            ("one two", "0wdiw", "one ", 3, Mode::Normal, Some("two")),
            ("one two", "0caw", "two", 0, Mode::Insert, Some("one ")),
            (
                "a (b c) d",
                "0fbyi(",
                "a (b c) d",
                3,
                Mode::Normal,
                Some("b c"),
            ),
            (
                "a (b c) d",
                "0fbda(",
                "a  d",
                2,
                Mode::Normal,
                Some("(b c)"),
            ),
            (
                "x \"y\" z",
                "0fyci\"",
                "x \"\" z",
                3,
                Mode::Insert,
                Some("y"),
            ),
            // A yank of an inner pair that opens a line, with a count of one only.
            (
                "{
x
}",
                "ggyi{",
                "{
x
}",
                2,
                Mode::Normal,
                Some(
                    "
x
",
                ),
            ),
            (
                "{
x
}",
                "gg2yi{",
                "{
x
}",
                0,
                Mode::Normal,
                Some(
                    "
x
",
                ),
            ),
            // An empty pair keeps the register; a missing one does nothing.
            ("a()", "0ldi(", "a()", 2, Mode::Normal, None),
            ("a()", "0lci(", "a()", 2, Mode::Insert, None),
            ("abc", "0di(", "abc", 0, Mode::Normal, None),
            // On an empty draft only ciw and ciW with a count of one enter INSERT.
            ("", "ciw", "", 0, Mode::Insert, None),
            ("", "ciW", "", 0, Mode::Insert, None),
            ("", "caw", "", 0, Mode::Normal, None),
            ("", "2ciw", "", 0, Mode::Normal, None),
            ("", "ci(", "", 0, Mode::Normal, None),
        ] {
            let composer = operated(before, keys);
            let vim = composer.vim.as_ref().unwrap();
            assert_eq!(composer.draft().text(), after, "{before:?} {keys}");
            assert_eq!(composer.draft().cursor(), cursor, "{before:?} {keys}");
            assert_eq!(vim.mode, mode, "{before:?} {keys}");
            assert_eq!(
                vim.register.as_ref().map(|kept| kept.text.as_str()),
                register,
                "{before:?} {keys}"
            );
            if let Some(kept) = &vim.register {
                assert!(!kept.linewise, "{before:?} {keys}");
            }
        }
    }

    #[test]
    fn text_object_edits_keep_placeholders_whole() {
        // Le snaps both ends before editing or filling the register.
        let before = "é [Pasted text #1] end";
        for (keys, after) in [
            ("0f[diw", "é  end"),
            ("0f[ci[", "é  end"),
            ("0f[yi[", before),
            ("0f[viwd", "é  end"),
        ] {
            let composer = operated(before, keys);
            assert_eq!(composer.draft().text(), after, "{keys}");
            let register = composer.vim.unwrap().register.unwrap();
            assert_eq!(register.range, 2..18, "{keys}");
            assert_eq!(register.text, "[Pasted text #1]", "{keys}");
        }
        // He stops around-blanks before a placeholder.
        assert_eq!(
            operated(before, "0ldaw").draft().text(),
            "é[Pasted text #1] end"
        );
    }

    #[test]
    fn visual_text_objects_keep_placeholders_whole() {
        // selectRange puts the cursor at the start even when the object ends inside.
        for keys in ["0vi[", "0viw", "0va["] {
            let composer = operated("[Pasted text #1] end", keys);
            assert_eq!(composer.draft().cursor(), 0, "{keys}");
            assert_eq!(composer.vim_selection(), Some((0, 16)), "{keys}");
        }
        let adjacent = operated("[Image #1][Image #2]", "0f[viw");
        assert_eq!(adjacent.vim_selection(), Some((10, 20)));
    }

    #[test]
    fn text_object_changes_keep_the_object_and_count_for_repeat() {
        // chunk-d3cxpte3.js `X`: d and c record the object, its scope and the count; y does not.
        for (keys, change) in [
            (
                "0fb2di(",
                Some((Action::Operator('d', Motion::Object(true, '(')), 2)),
            ),
            (
                "0fbd3aw",
                Some((Action::Operator('d', Motion::Object(false, 'w')), 3)),
            ),
            ("0fbci\"", None),
            ("0fbyiB", None),
            (
                "0fbca[",
                Some((Action::Operator('c', Motion::Object(false, '[')), 1)),
            ),
        ] {
            let composer = operated("x [a (b) \"c\"]", keys);
            let vim = composer.vim.as_ref().unwrap();
            assert_eq!(
                vim.change.as_ref().map(|c| (&c.action, c.count)),
                change.as_ref().map(|(action, count)| (action, *count)),
                "{keys}"
            );
        }
        let composer = operated("", "ciw");
        assert_eq!(
            composer.vim.unwrap().change,
            Some(Change {
                action: Action::Operator('c', Motion::Object(true, 'w')),
                count: 1,
                inserted: None,
            })
        );
    }

    // Each launch of vim-registers-and-repeat-120x40.json replays key by key.
    fn replay_register(name: &str) {
        let fixture = serde_json::from_str(include_str!(
            "../../../../../../../tests/fixtures/terminal/vim-registers-and-repeat-120x40.json"
        ))
        .unwrap();
        replay_case(&fixture, name);
    }

    #[test]
    fn registers_empty_replay_the_recording() {
        replay_register("empty");
    }

    #[test]
    fn registers_chars_replay_the_recording() {
        replay_register("chars");
    }

    #[test]
    fn registers_lines_replay_the_recording() {
        replay_register("lines");
    }

    #[test]
    fn registers_multi_replay_the_recording() {
        replay_register("multi");
    }

    #[test]
    fn registers_visual_replay_the_recording() {
        replay_register("visual");
    }

    #[test]
    fn registers_insert_replay_the_recording() {
        replay_register("insert");
    }

    #[test]
    fn registers_delete_replay_the_recording() {
        replay_register("delete");
    }

    #[test]
    fn registers_objects_replay_the_recording() {
        replay_register("objects");
    }

    #[test]
    fn registers_replace_replay_the_recording() {
        replay_register("replace");
    }

    #[test]
    fn registers_indent_replay_the_recording() {
        replay_register("indent");
    }

    #[test]
    fn registers_join_replay_the_recording() {
        replay_register("join");
    }

    #[test]
    fn registers_vops_replay_the_recording() {
        replay_register("vops");
    }

    #[test]
    fn registers_misc_replay_the_recording() {
        replay_register("misc");
    }

    #[test]
    fn registers_cancel_replay_the_recording() {
        replay_register("cancel");
    }

    #[test]
    fn registers_delete2_replay_the_recording() {
        replay_register("delete2");
    }

    #[test]
    fn registers_join2_replay_the_recording() {
        replay_register("join2");
    }

    #[test]
    fn registers_indent2_replay_the_recording() {
        replay_register("indent2");
    }

    #[test]
    fn registers_joincount_replay_the_recording() {
        replay_register("joincount");
    }

    #[test]
    fn registers_objcount_replay_the_recording() {
        replay_register("objcount");
    }

    #[test]
    fn registers_objcount2_replay_the_recording() {
        replay_register("objcount2");
    }

    #[test]
    fn a_visual_paste_keeps_the_replaced_text_for_the_next_put() {
        // chunk-d3cxpte3.js `Dt`: the selection's text becomes the register, linewise for VISUAL
        // LINE, and P puts it back before the cursor.
        let composer = operated("one two", "0yiwwviwp0P");
        assert_eq!(composer.draft().text(), "twoone one");
        assert_eq!(composer.draft().cursor(), 2);
        let composer = operated("ab\ncd", "ggyyjVpggP");
        assert_eq!(composer.draft().text(), "cd\nab\nab");
        assert_eq!(composer.draft().cursor(), 0);
    }

    #[test]
    fn a_count_before_dot_replaces_only_the_counts_fn_takes() {
        // chunk-d3cxpte3.js `ft` and `Fn`: x, s, p, text objects and operators but h, l, Space,
        // Backspace, gj, gk and % take the count typed before `.`; r and finds keep theirs.
        for (before, keys, after) in [
            ("abcdef", "0x3.", "ef"),
            ("abcdef", "0rZl3.", "ZZcdef"),
            ("a b c d e", "0dw2.", "d e"),
            ("a b c d e", "0dl3.", "b c d e"),
            ("abcabc", "0dfb2.", "c"),
            ("ab", "0yl2p3.", "aaaaaab"),
        ] {
            let composer = operated(before, keys);
            assert_eq!(composer.draft().text(), after, "{keys}");
        }
    }

    #[test]
    fn each_normal_change_is_an_undo_step_however_soon() {
        // chunk-7efwbsvy.js `immediate`: with Vim on, a change outside INSERT is kept at once,
        // also within a second of the last.
        let composer = operated("abc", "0xxu");
        assert_eq!(composer.draft().text(), "bc");
        let composer = operated("abc", "0xxuu");
        assert_eq!(composer.draft().text(), "abc");
    }

    #[test]
    fn a_repeat_types_the_text_of_the_insert_it_entered() {
        // chunk-d3cxpte3.js `J` and `ut`: the text typed after a change joins it; an INSERT left
        // with nothing typed after i repeats nothing; o with nothing typed opens a line again.
        // '!' is Esc.
        for (before, keys, after, cursor) in [
            ("ab cd", "0ciwXY!w.", "XY XY", 4),
            ("ab", "0i!l.", "ab", 1),
            ("ab", "0o!.", "ab\n\n", 4),
            ("ab", "0iQ!l.", "QQab", 1),
        ] {
            let mut composer = composer_for(&serde_json::json!({"editorMode":"vim"}));
            let now = Instant::now();
            composer.prefill(before, now);
            press(&mut composer, Key::Esc, now);
            for key in keys.chars() {
                let key = if key == '!' { Key::Esc } else { Key::Char(key) };
                press(&mut composer, key, now);
            }
            assert_eq!(composer.draft().text(), after, "{keys}");
            assert_eq!(composer.draft().cursor(), cursor, "{keys}");
            assert_eq!(composer.vim_mode(), Some("NORMAL"), "{keys}");
        }
    }

    #[test]
    fn register_review_repeat_after_insert_backspace() {
        for keys in ["0iXY", "0iXY\u{301}"] {
            let mut composer = operated("ab", keys);
            let now = Instant::now();
            for key in [Key::Backspace, Key::Esc, Key::Char('.')] {
                press(&mut composer, key, now);
            }
            assert_eq!(composer.draft().text(), "XXab");
        }
    }

    #[test]
    fn register_review_repeat_after_insert_delete() {
        // Delete removes the following 'a' from the draft and the last typed
        // grapheme from the text to repeat (chunk-d3cxpte3.js an).
        let mut composer = operated("ab", "0iXY");
        let now = Instant::now();
        for key in [Key::Delete, Key::Esc, Key::Char('.')] {
            press(&mut composer, key, now);
        }
        assert_eq!(composer.draft().text(), "XXYb");
    }

    #[test]
    fn register_review_repeated_operator_sets_the_last_find() {
        // The second dfb leaves xcb. The next ; finds b again, not c (ve).
        let composer = operated("abxcxbcb", "0dfbfc.;");
        assert_eq!(composer.draft().text(), "xcb");
        assert_eq!(composer.draft().cursor(), 2);

        // If the repeated dfb misses, ; still finds c.
        let composer = operated("abxcxc", "0dfbfc.;");
        assert_eq!(composer.draft().text(), "xcxc");
        assert_eq!(composer.draft().cursor(), 3);
    }

    #[test]
    fn register_review_undo_after_a_burst_of_insert_keys() {
        // FIe keeps the draft before the last quick key after a pause. An earlier undo
        // cancels that pending step, as does an intervening NORMAL edit.
        for (pause, edit, expected) in [(1500, false, "ab"), (300, false, ""), (300, true, "abc")] {
            let mut composer = composer_for(&serde_json::json!({"editorMode":"vim"}));
            let mut now = Instant::now();
            for c in "abc".chars() {
                press(&mut composer, Key::Char(c), now);
                now += Duration::from_millis(50);
            }
            press(&mut composer, Key::Esc, now);
            now += Duration::from_millis(pause);
            if edit {
                press(&mut composer, Key::Char('x'), now);
                now += Duration::from_secs(2);
            }
            press(&mut composer, Key::Char('u'), now);
            assert_eq!(composer.draft().text(), expected);
            press(&mut composer, Key::Char('u'), now + Duration::from_secs(2));
            assert_eq!(composer.draft().text(), "");
        }
    }

    #[test]
    fn register_review_undo_an_append_rests_on_the_last_grapheme() {
        let mut composer = operated("abc", "AX");
        let now = Instant::now();
        press(&mut composer, Key::Esc, now);
        press(&mut composer, Key::Char('u'), now);
        assert_eq!(composer.draft().text(), "abc");
        assert_eq!(composer.draft().cursor(), 2);
    }

    #[test]
    fn register_review_repeat_a_visual_line_change_on_an_empty_draft() {
        // Mt permits an empty span for VISUAL LINE. Undo only the text typed in INSERT.
        let mut composer = operated("abc", "VcX");
        let now = Instant::now();
        press(&mut composer, Key::Esc, now);
        press(&mut composer, Key::Char('u'), now);
        assert_eq!(composer.draft().text(), "");
        press(&mut composer, Key::Char('.'), now);
        assert_eq!(composer.draft().text(), "X");
        assert_eq!(composer.vim_mode(), Some("NORMAL"));
    }

    #[test]
    fn register_review_counted_dot_after_a_join_and_an_object_change() {
        // Fn keeps the join's count. An inner word change on an empty draft enters
        // INSERT only with count one (Le), so a counted dot must leave it empty.
        let composer = operated("a\nb\nc\nd\ne", "ggJ3.");
        assert_eq!(composer.draft().text(), "a b c\nd\ne");
        let mut composer = operated("abc", "0ciwX");
        let now = Instant::now();
        press(&mut composer, Key::Esc, now);
        for key in "u2.".chars() {
            press(&mut composer, Key::Char(key), now);
        }
        assert_eq!(composer.draft().text(), "");
        press(&mut composer, Key::Char('.'), now);
        assert_eq!(composer.draft().text(), "X");
    }

    #[test]
    fn a_line_break_typed_with_enter_is_repeated() {
        // chunk-d3cxpte3.js `recordInsert`: a backslash and Enter type a line break in place of
        // the backslash. Esc leaves the cursor at the second line's start, where `.` types again.
        let mut composer = composer_for(&serde_json::json!({"editorMode":"vim"}));
        let now = Instant::now();
        composer.prefill("ab", now);
        press(&mut composer, Key::Esc, now);
        for key in [
            Key::Char('0'),
            Key::Char('i'),
            Key::Char('Q'),
            Key::Char('\\'),
            Key::Enter,
            Key::Esc,
            Key::Char('.'),
        ] {
            press(&mut composer, key, now);
        }
        assert_eq!(composer.draft().text(), "Q\nQ\nab");
    }

    // The idle cases of vim-turn-keys-120x40.json: Ctrl+W kills `gamma`, `yiw` yanks `words` or
    // `yy` the line, then one key in a mode, then Esc, `$p`, `a`, Ctrl+Y and Esc.
    fn replay_turn_keys(name: &str) {
        let fixture = serde_json::from_str(include_str!(
            "../../../../../../../tests/fixtures/terminal/vim-turn-keys-120x40.json"
        ))
        .unwrap();
        replay_case(&fixture, name);
    }

    /// Ctrl+Y in INSERT and NORMAL puts the kill buffer, not the register (chunk-vd2jpngb.js
    /// `Dr` and `Wr`); `p` and `P` put the register (chunk-d3cxpte3.js `Ee`).
    #[test]
    fn ctrl_y_puts_the_kill_buffer_and_p_the_register_as_recorded() {
        for name in [
            "yiw-insert",
            "yiw-normal",
            "yiw-put",
            "yiw-put-before",
            "yy-insert",
            "yy-normal",
            "yy-put",
            "yy-put-before",
        ] {
            replay_turn_keys(name);
        }
    }

    /// Ctrl+Y in VISUAL and VISUAL LINE returns to NORMAL, the cursor and both buffers kept
    /// (chunk-d3cxpte3.js `an`, its Ctrl branch).
    #[test]
    fn ctrl_y_leaves_a_visual_mode_without_a_put_as_recorded() {
        for name in ["yiw-visual", "yiw-vline", "yy-visual", "yy-vline"] {
            replay_turn_keys(name);
        }
    }
}
