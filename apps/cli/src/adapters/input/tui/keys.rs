//! Keys from the console's virtual-terminal input: the text the console host sends while the
//! shell reads in raw VT mode (input mode 0x0208), parsed into the keys and pastes the shell acts
//! on. A lone ESC is held as an incomplete sequence for [`ESCAPE_HOLD`], and a key that arrives
//! within the hold may join it as a meta key. The comparator was measured joining the lowercase
//! letters but v, the capitals A B D F P T Y Z, the digits, Tab, CR and DEL, and ending the hold
//! at once at a full stop, ESC or Left (fixtures/terminal/lone-esc-hold-120x40.json,
//! esc-meta-pair-gaps-120x40.json, esc-key-pairs-120x40.json,
//! esc-key-pairs-more-keys-120x40.json). The keys not measured follow the same rule: every ASCII
//! letter and digit joins, and any other character ends the hold.

use std::time::{Duration, Instant};

/// How long a lone ESC waits for a following character before it is the Escape key.
pub const ESCAPE_HOLD: Duration = Duration::from_millis(50);
/// Keys that follow each other within this time are typed in one go. The comparator holds a
/// permission prompt back for as long after the last key typed into the draft
/// (chunk-7efwbsvy.js `UG`).
pub const ONE_GO: Duration = Duration::from_millis(1500);
/// Longer than the time between two repeats of a held key, of which the first comes half a second
/// after the press unless the system is set otherwise.
pub const REPEAT: Duration = Duration::from_millis(600);

/// A key the shell can act on. A decoded key with no key of its own here is [`Key::Other`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    /// Carriage return: Enter, and Shift+Enter as the console host translates it.
    Enter,
    /// A newline: Ctrl+J, or Shift+Enter in the kitty encoding (CSI 13;2u).
    Newline,
    Tab,
    /// Shift+Tab: CSI Z.
    BackTab,
    Esc,
    CtrlA,
    CtrlB,
    CtrlC,
    CtrlD,
    /// Ctrl+E: edit the highlighted custom theme in the theme picker.
    CtrlE,
    CtrlG,
    /// Ctrl+K: delete to the end of the row, keeping the text for Ctrl+Y.
    CtrlK,
    /// Ctrl+O: the detailed transcript.
    CtrlO,
    CtrlP,
    CtrlR,
    /// Ctrl+T: turn syntax highlighting over in the theme picker.
    CtrlT,
    CtrlU,
    /// Ctrl+W: delete the whitespace-delimited word before the cursor, keeping it for Ctrl+Y.
    CtrlW,
    /// Ctrl+Y: put the text the last deletion kept back at the cursor.
    CtrlY,
    CtrlN,
    /// `chat:sendNow`: Ctrl+X followed by Ctrl+S, as the action table reads the chord.
    SendNow,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    CtrlHome,
    CtrlEnd,
    PageUp,
    PageDown,
    WheelUp,
    WheelDown,
    /// A press, a motion with the button held or a release of the left mouse button.
    Mouse(Mouse),
    /// ESC followed by a letter, digit or Tab within the hold: Alt (meta) and that character.
    Meta(char),
    /// Alt+Return, including ESC CR within the hold.
    MetaEnter,
    /// Alt+Backspace, also the editing action for Ctrl+Backspace.
    MetaBackspace,
    /// Keep the modifiers through binding lookup, even when an editor ignores them.
    Modified(Decoded),
    /// A decoded key that none of the others is, such as Ctrl+X, Ctrl+S or Cmd+K. Only the
    /// action table and the agent view read it; no other handler sees it.
    Other(Decoded),
}

impl Key {
    /// The key with a full-width digit as its ASCII one, as a numbered list reads it before it
    /// chooses or toggles (chunk-wpg1dt0m.js `Nq`). A text input takes the key as it is.
    pub(super) fn folded_digit(self) -> Key {
        match self {
            // U+FF10 to U+FF19 stand 0xFEE0 above '0' to '9'.
            Self::Char(c @ '\u{ff10}'..='\u{ff19}') => {
                char::from_u32(u32::from(c) - 0xfee0).map_or(self, Self::Char)
            }
            key => key,
        }
    }

    /// The key as the action table reads it: the decoded key the parser read for it, with its
    /// name and modifiers. Every encoding of a key (its byte, the kitty and the modifyOtherKeys
    /// forms) is one [`Key`], so the table and every handler read the same key. `None` for
    /// [`Key::SendNow`], which the table makes and does not read.
    pub fn decoded(self) -> Option<Decoded> {
        let plain = |name| Decoded::new(name, 1);
        let ctrl = |letter| Decoded::new(Name::Char(letter), 5);
        let meta = |name| Decoded::new(name, 3);
        Some(match self {
            Self::Other(decoded) | Self::Modified(decoded) => decoded,
            Self::Char(' ') => plain(Name::Space),
            Self::Char(c) => Decoded::new(
                Name::Char(c.to_lowercase().next().unwrap_or(c)),
                if c.is_uppercase() { 2 } else { 1 },
            ),
            Self::Enter => plain(Name::Return),
            Self::Newline => ctrl('j'),
            Self::Tab => plain(Name::Tab),
            Self::BackTab => Decoded::new(Name::Tab, 2),
            Self::Esc => plain(Name::Escape),
            Self::CtrlA => ctrl('a'),
            Self::CtrlB => ctrl('b'),
            Self::CtrlC => ctrl('c'),
            Self::CtrlD => ctrl('d'),
            Self::CtrlE => ctrl('e'),
            Self::CtrlG => ctrl('g'),
            Self::CtrlK => ctrl('k'),
            Self::CtrlO => ctrl('o'),
            Self::CtrlP => ctrl('p'),
            Self::CtrlR => ctrl('r'),
            Self::CtrlT => ctrl('t'),
            Self::CtrlU => ctrl('u'),
            Self::CtrlW => ctrl('w'),
            Self::CtrlY => ctrl('y'),
            Self::CtrlN => ctrl('n'),
            Self::SendNow | Self::Mouse(_) => return None,
            Self::Backspace => plain(Name::Backspace),
            Self::Delete => plain(Name::Delete),
            Self::Up => plain(Name::Up),
            Self::Down => plain(Name::Down),
            Self::Left => plain(Name::Left),
            Self::Right => plain(Name::Right),
            Self::Home => plain(Name::Home),
            Self::End => plain(Name::End),
            Self::CtrlHome => Decoded::new(Name::Home, 5),
            Self::CtrlEnd => Decoded::new(Name::End, 5),
            Self::PageUp => plain(Name::PageUp),
            Self::PageDown => plain(Name::PageDown),
            Self::WheelUp => plain(Name::WheelUp),
            Self::WheelDown => plain(Name::WheelDown),
            Self::Meta('\t') => meta(Name::Tab),
            Self::Meta(c) => Decoded::new(
                Name::Char(c.to_ascii_lowercase()),
                if c.is_ascii_uppercase() { 4 } else { 3 },
            ),
            Self::MetaEnter => meta(Name::Return),
            Self::MetaBackspace => meta(Name::Backspace),
        })
    }

    /// The editing key after binding lookup.
    pub(super) fn handler(self) -> Key {
        match self {
            // The draft reads modified arrows as Meta+B/F and Alt+Delete as Ctrl+K
            // (chunk-vd2jpngb.js). Only share their actions after binding lookup.
            Self::Modified(d) if d.name == Name::Left && (d.ctrl || d.meta) => Self::Meta('b'),
            Self::Modified(d) if d.name == Name::Right && (d.ctrl || d.meta) => Self::Meta('f'),
            Self::Modified(d) if d.name == Name::Delete && d.meta => Self::CtrlK,
            Self::Modified(decoded) => decoded
                .key(None)
                .unwrap_or_else(|| Decoded::new(decoded.name, 1).key(None).unwrap_or(self)),
            _ => self,
        }
    }

    /// Select and Confirmation bind bare Enter and Escape. Leave modified ones
    /// intact for a focused text field instead of accepting or cancelling a choice.
    pub(super) fn unbound(self) -> Key {
        match self {
            Self::Modified(Decoded {
                name: Name::Return | Name::Escape,
                ..
            }) => self,
            _ => self.handler(),
        }
    }

    /// Single-line search (chunk-xxmeht65.js vx) reads Return and Escape by name.
    pub(super) fn search_key(self) -> Key {
        match self.decoded().map(|d| d.name) {
            Some(Name::Return) => Self::Enter,
            Some(Name::Escape) => Self::Esc,
            _ => self.handler(),
        }
    }

    /// Move a viewport measured from the top of its content.
    pub fn scroll(self, start: usize, rows: usize, limit: usize) -> Option<usize> {
        let step = match self {
            Self::PageUp | Self::PageDown => (rows / 2).max(1),
            Self::WheelUp | Self::WheelDown => 3,
            _ => return None,
        };
        let start = start.min(limit);
        Some(match self {
            Self::WheelUp | Self::PageUp => start.saturating_sub(step),
            _ => start.saturating_add(step).min(limit),
        })
    }
}

/// A pointer report (SGR 1006) at a zero-based screen cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mouse {
    pub action: MouseAction,
    pub ctrl_or_alt: bool,
    /// A press of the left button that brought the window to the front.
    pub activation: bool,
    pub row: usize,
    pub column: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseAction {
    Move,
    Press,
    /// A motion with the button held.
    Drag,
    Release,
    RightPress,
    RightRelease,
}

/// What the parser read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Key(Key),
    /// The text of a bracketed paste, with its line breaks as the terminal sent them.
    Paste(String),
}

impl Input {
    pub fn paging(&self) -> bool {
        matches!(
            self,
            Self::Key(Key::PageUp | Key::PageDown | Key::WheelUp | Key::WheelDown)
        )
    }

    pub fn cancels(&self) -> bool {
        matches!(self, Self::Key(Key::Esc | Key::CtrlC))
    }

    /// Whether it only moves the focus of a prompt or scrolls it, and so gives no answer.
    pub fn moves(&self) -> bool {
        self.paging()
            || matches!(
                self,
                Self::Key(Key::Up | Key::Down | Key::Left | Key::Right | Key::Tab)
            )
    }

    /// Whether it can write, choose or move a focus, which page keys and the mouse do not.
    pub fn types(&self) -> bool {
        !self.paging() && !matches!(self, Self::Key(Key::Mouse(_)))
    }
}

const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";

/// How soon after the window got the focus a press brought it to the front (chunk-jejvrp4j.js
/// `Tx`, fixtures/terminal/window-activation-clicks-120x40.json).
const ACTIVATION: Duration = Duration::from_millis(400);

/// What the terminal's focus reports and the input since say about the next press
/// (chunk-jejvrp4j.js `noteFocusReport` and `consumeWindowActivationLatch`).
#[derive(Debug, Default, Clone, Copy)]
struct Window {
    /// No key or press has used up the last focus change.
    armed: bool,
    /// When the window was last given the focus.
    focused: Option<Instant>,
    /// The window lost the focus and is not known to have it again.
    away: bool,
    /// When the last key, paste or press was read.
    input: Option<Instant>,
}

impl Window {
    fn focus(&mut self, gained: bool, at: Instant) {
        // Without a loss before it, a report right after a key or a press is not the window
        // coming to the front.
        let quiet = |input: Instant| at.saturating_duration_since(input) >= ACTIVATION;
        if !gained || self.input.is_none_or(quiet) {
            self.armed = true;
        }
        if gained {
            self.focused = Some(at);
        }
        self.away = !gained;
    }

    fn input(&mut self, at: Instant) {
        self.armed = false;
        self.away = false;
        self.input = Some(at);
    }

    /// The window that takes a press, or a motion with a button held, has the focus, whether or
    /// not its report came.
    fn pointed(&mut self, at: Instant) {
        if self.away {
            self.focus(true, at);
        }
    }

    /// A press of any button; gives whether it brought the window to the front.
    fn press(&mut self, at: Instant) -> bool {
        self.pointed(at);
        let armed = self.armed;
        self.input(at);
        armed
            && self
                .focused
                .is_some_and(|focused| at.saturating_duration_since(focused) < ACTIVATION)
    }

    /// Follows what a token says about the window; gives whether it is a press of the left
    /// button that brought the window to the front.
    fn note(&mut self, token: &Token, at: Instant) -> bool {
        match token {
            // The wheel is no key here, and neither is the pointer's motion or a release.
            Token::Key(decoded, _) if matches!(decoded.name, Name::WheelUp | Name::WheelDown) => {}
            Token::Key(..) | Token::PasteStart => self.input(at),
            Token::Mouse(mouse) => match mouse.action {
                MouseAction::Press => return self.press(at),
                MouseAction::RightPress => {
                    self.press(at);
                }
                MouseAction::Drag => self.pointed(at),
                MouseAction::Move | MouseAction::Release | MouseAction::RightRelease => {}
            },
            Token::OtherPress => {
                self.press(at);
            }
            Token::OtherDrag => self.pointed(at),
            Token::Focus(gained) => self.focus(*gained, at),
        }
        false
    }
}

/// The cell, by row and column, that the mouse report `text` names.
fn reported_cell(text: &str) -> Option<(usize, usize)> {
    let mut fields = text.strip_suffix('M')?.split(';').skip(1);
    let mut place = || fields.next()?.parse::<usize>().ok()?.checked_sub(1);
    let column = place()?;
    Some((place()?, column))
}

/// Parses console input text as it arrives. Text that may be the start of a longer sequence is
/// kept until more text arrives or the hold ends.
#[derive(Debug, Default)]
pub struct Parser {
    pending: String,
    paste: Option<String>,
    discarding: bool,
    expired_sequence: bool,
    window: Window,
    /// The cell of the wheel's last report, by row and column.
    pub wheel: Option<(usize, usize)>,
}

impl Parser {
    pub fn starts_escape(text: &str) -> bool {
        text == "\x1b"
            || matches!(
                next(text),
                Parsed::Done(_, Some(Token::Key(_, Some(Key::Esc))))
            )
    }

    /// Forgets the text being read; what is known of the window stays.
    pub fn reset(&mut self) {
        *self = Self {
            window: self.window,
            ..Self::default()
        };
    }

    /// The window got or lost the focus, as a record of the console says.
    pub fn focus(&mut self, gained: bool, at: Instant) {
        self.window.focus(gained, at);
    }

    /// A key that never went through the parser: a held Escape.
    pub fn key_read(&mut self, at: Instant) {
        self.window.input(at);
    }

    /// Reads `text` when it is nothing but focus reports. They are no keys: a consent question
    /// neither answers them nor starts its quiet period again.
    pub fn focus_only(&mut self, text: &str, at: Instant) -> bool {
        if self.paste.is_some() || self.discarding || self.expired_sequence {
            return false;
        }
        let joined = format!("{}{text}", self.pending);
        let mut rest = joined.as_str();
        let mut reports = Vec::new();
        while let Parsed::Done(length, Some(Token::Focus(gained))) = next(rest) {
            reports.push(gained);
            rest = &rest[length..];
        }
        if reports.is_empty() || !rest.is_empty() {
            return false;
        }
        self.pending.clear();
        for gained in reports {
            self.window.focus(gained, at);
        }
        true
    }

    /// Follows what a read says about the window when its text is not read as input: a consent
    /// question takes one key from a read, or throws the read away. Call it before that.
    pub fn note_history(&mut self, text: &str, at: Instant) {
        if self.paste.is_some() || self.expired_sequence {
            return;
        }
        let joined = format!("{}{text}", self.pending);
        let mut rest = joined.as_str();
        while let Parsed::Done(length, token) = next(rest) {
            rest = &rest[length..];
            if let Some(token) = token {
                self.window.note(&token, at);
                // What follows is the paste's text.
                if matches!(token, Token::PasteStart) {
                    return;
                }
            }
        }
    }

    /// Finish parsing the old screen's last sequence, including a possible
    /// bracketed paste, without reporting it or retaining the paste body.
    pub fn discard(&mut self) {
        if let Some(paste) = &mut self.paste {
            paste.clear();
        }
        self.discarding = self.paste.is_some() || !self.pending.is_empty();
    }

    /// Forget the key, but still reject a late sequence tail and track paste markers.
    pub fn expire_history(&mut self) {
        self.expired_sequence = self.in_sequence();
        self.discard_history("");
    }

    /// During history consent's quiet period only paste delimiters matter.
    /// Keep at most a partial delimiter, even for an unbounded paste.
    pub fn discard_history(&mut self, text: &str) {
        // Parameter bytes can be followed by a final byte in yet another read.
        self.expired_sequence &= text.bytes().all(|byte| (0x20..=0x3f).contains(&byte));
        self.pending.push_str(text);
        let mut rest = self.pending.as_str();
        loop {
            let open = self.paste.is_some();
            let marker = if open { PASTE_END } else { PASTE_START };
            let Some((_, after)) = rest.split_once(marker) else {
                let keep = partial_suffix(rest, marker);
                self.pending.drain(..self.pending.len() - keep);
                self.discard();
                return;
            };
            self.paste = (!open).then(String::new);
            rest = after;
        }
    }

    /// A delayed read can itself finish an opener split by publication.
    /// Unrelated fresh keys must still break a stale escape prefix.
    pub fn continues_history(&self, text: &str) -> bool {
        self.paste.is_some()
            || (self.expired_sequence && matches!(text.as_bytes().first(), Some(0x20..=0x7e)))
            || (!self.pending.is_empty()
                && PASTE_START
                    .strip_prefix(&self.pending)
                    .is_some_and(|rest| text.starts_with(rest) || rest.starts_with(text)))
    }

    /// Consent needs the entire read, including bytes the normal parser ignores.
    /// A discarded prefix can only continue a paste (checked by the caller).
    pub fn history_key(&mut self, text: &str, partial: bool, at: Instant) -> Option<Key> {
        if self.discarding || self.expired_sequence {
            self.reset();
        }
        self.pending.push_str(text);
        // The general CSI parser tolerates stray controls in its parameters.
        let malformed = self
            .pending
            .strip_prefix("\x1b[")
            .is_some_and(|body| !body.bytes().all(|byte| (0x20..=0x7e).contains(&byte)));
        if !partial && !malformed {
            match next(&self.pending) {
                Parsed::Done(n, Some(token @ Token::Key(_, Some(key))))
                    if n == self.pending.len() =>
                {
                    self.window.note(&token, at);
                    self.pending.clear();
                    return Some(key);
                }
                Parsed::Incomplete => return None,
                _ => {}
            }
        }
        self.note_history("", at);
        self.discard_history("");
        None
    }

    /// The mouse events of the reports that `text` completes, when it holds mouse and focus
    /// reports and at most the start of one more mouse report, which is kept; a consent read
    /// takes no other bytes.
    pub fn history_mouse(&mut self, text: &str, at: Instant) -> Option<Vec<Input>> {
        if self.discarding || self.expired_sequence || self.paste.is_some() {
            return None;
        }
        let joined = format!("{}{text}", self.pending);
        let mut rest = joined.as_str();
        let mut reports = Vec::new();
        while let Parsed::Done(length, Some(token @ (Token::Mouse(_) | Token::Focus(_)))) =
            next(rest)
        {
            reports.push(token);
            rest = &rest[length..];
        }
        // An SGR report begins ESC [ <.
        let whole = rest.is_empty() && !reports.is_empty();
        let begun = rest.starts_with("\x1b[<") && matches!(next(rest), Parsed::Incomplete);
        if !whole && !begun {
            return None;
        }
        self.pending = rest.to_owned();
        let inputs = reports.into_iter().filter_map(|report| {
            let activation = self.window.note(&report, at);
            match report {
                Token::Mouse(mouse) => Some(Input::Key(Key::Mouse(Mouse {
                    activation,
                    ..mouse
                }))),
                _ => None,
            }
        });
        Some(inputs.collect())
    }

    /// Adds `text` and returns every input it completes.
    pub fn push(&mut self, text: &str) -> Vec<Input> {
        self.push_at(text, Instant::now())
    }

    pub fn push_at(&mut self, text: &str, at: Instant) -> Vec<Input> {
        self.push_decoded(text, at, |_| {})
    }

    /// Report each decoded key, including unbound keys, before dispatch to existing handlers.
    pub fn push_decoded(
        &mut self,
        text: &str,
        at: Instant,
        mut report: impl FnMut(Decoded),
    ) -> Vec<Input> {
        self.pending.push_str(text);
        let mut inputs = Vec::new();
        loop {
            if let Some(paste) = &mut self.paste {
                match self.pending.find(PASTE_END) {
                    Some(end) => {
                        if self.discarding {
                            self.discarding = false;
                            self.paste = None;
                        } else {
                            paste.push_str(&self.pending[..end]);
                            inputs.push(Input::Paste(self.paste.take().unwrap_or_default()));
                        }
                        self.pending.drain(..end + PASTE_END.len());
                        continue;
                    }
                    None => {
                        // Keep what could be the start of the end marker.
                        let keep = partial_suffix(&self.pending, PASTE_END);
                        let take = self.pending.len() - keep;
                        if !self.discarding {
                            paste.push_str(&self.pending[..take]);
                        }
                        self.pending.drain(..take);
                        return inputs;
                    }
                }
            }
            match next(&self.pending) {
                Parsed::Incomplete | Parsed::Empty => return inputs,
                Parsed::Done(length, parsed) => {
                    if let Some(Token::Key(_, Some(Key::WheelUp | Key::WheelDown))) = parsed {
                        self.wheel = reported_cell(&self.pending[..length]);
                    }
                    self.pending.drain(..length);
                    // Discarded input counts too: the window's focus belongs to no screen.
                    let activation = parsed
                        .as_ref()
                        .is_some_and(|token| self.window.note(token, at));
                    match parsed {
                        Some(Token::Key(decoded, action)) if !self.discarding => {
                            report(decoded);
                            // Chords, such as Ctrl+X Ctrl+S, are the action table's.
                            let key = match action {
                                Some(key) if decoded.needs_modifiers(key) => Key::Modified(decoded),
                                Some(key) => key,
                                None => Key::Other(decoded),
                            };
                            inputs.push(Input::Key(key));
                        }
                        Some(Token::Mouse(mouse)) if !self.discarding => {
                            inputs.push(Input::Key(Key::Mouse(Mouse {
                                activation,
                                ..mouse
                            })));
                        }
                        Some(Token::PasteStart) => self.paste = Some(String::new()),
                        _ => {}
                    }
                    self.discarding &= self.paste.is_some();
                }
            }
        }
    }

    /// Whether a lone ESC or the start of a sequence is waiting for more text.
    pub fn holding(&self) -> bool {
        self.prefix() && (!self.discarding || self.pending.len() == 1)
    }

    pub fn in_sequence(&self) -> bool {
        self.holding() && self.pending.len() > 1
    }

    /// Includes a discarded prefix, but not a partial end marker inside a paste.
    pub fn prefix(&self) -> bool {
        self.paste.is_none() && !self.pending.is_empty()
    }

    /// Finish only the old key. In particular, never let the ordinary malformed
    /// CSI fallback replay its parameters, or let SS3 eat a new Escape.
    pub fn finish_prefix(&mut self, text: &str, at: Instant) -> usize {
        let mut used = 0;
        for byte in text.bytes() {
            let complete = match (self.pending.as_str(), byte) {
                ("\x1b", b'[' | b'O') => false,
                ("\x1b", c) if c.is_ascii_alphanumeric() => true,
                ("\x1bO", 0x40..=0x7e) => true,
                (csi, 0x20..=0x7e) if csi.starts_with("\x1b[") => byte >= 0x40,
                _ => {
                    self.reset();
                    break;
                }
            };
            self.pending.push(char::from(byte));
            used += 1;
            if complete {
                // The old screen gets no input of it, but the window does.
                self.note_history("", at);
                if self.pending == PASTE_START {
                    self.paste = Some(String::new());
                } else {
                    self.discarding = false;
                }
                self.pending.clear();
                break;
            }
        }
        used
    }

    /// A key or paste begun on the current screen still belongs to it.
    pub fn incomplete(&self) -> bool {
        self.holding() || (self.paste.is_some() && !self.discarding)
    }

    pub fn pasting(&self) -> bool {
        // A lone ESC still gets its normal hold. Once the CSI starts,
        // keep a possible paste opener intact across the draw timeout.
        self.paste.is_some() || (self.pending.len() > 1 && PASTE_START.starts_with(&self.pending))
    }

    /// An interrupt, as its byte or encoded, breaks a held key sequence, but is literal inside a
    /// paste.
    pub fn push_waiting(&mut self, mut text: &str, at: Instant) -> Vec<Input> {
        let mut inputs = Vec::new();
        while let Some((start, length)) = first_interrupt(text) {
            inputs.extend(self.push_at(&text[..start], at));
            if self.paste.is_some() {
                self.push_at(&text[start..start + length], at);
            } else {
                self.reset();
                self.window.input(at);
                inputs.push(Input::Key(Key::CtrlC));
            }
            text = &text[start + length..];
        }
        inputs.extend(self.push_at(text, at));
        inputs
    }

    /// Ends the hold: a waiting ESC is the Escape key, and what followed it is read again.
    pub fn flush(&mut self) -> Vec<Input> {
        if !self.holding() {
            return Vec::new();
        }
        self.discarding = false;
        self.window.input(Instant::now());
        let rest = self.pending.split_off(1);
        self.pending.clear();
        let mut inputs = vec![Input::Key(Key::Esc)];
        inputs.extend(self.push(&rest));
        inputs
    }
}

enum Parsed {
    Empty,
    Incomplete,
    /// The number of bytes read, and what they were, if anything the shell acts on.
    Done(usize, Option<Token>),
}

enum Token {
    Key(Decoded, Option<Key>),
    Mouse(Mouse),
    /// A press of a button the shell ignores.
    OtherPress,
    /// A motion with such a button, or the right one, held.
    OtherDrag,
    /// A focus report: whether the window got the focus or lost it.
    Focus(bool),
    PasteStart,
}

fn key(length: usize, decoded: Decoded, action: Option<Key>) -> Parsed {
    Parsed::Done(length, Some(Token::Key(decoded, action)))
}

fn ignored(length: usize) -> Parsed {
    Parsed::Done(length, None)
}

/// Reads one key or sequence from the start of `text`.
fn next(text: &str) -> Parsed {
    let Some(first) = text.chars().next() else {
        return Parsed::Empty;
    };
    let (name, modifier, action) = match first {
        '\x1b' => return escape(text),
        '\r' => (Name::Return, 1, Some(Key::Enter)),
        '\n' => (Name::Enter, 1, Some(Key::Newline)),
        // chunk-ajg1nr7c.js A and ze: conhost sends BS for Ctrl+Backspace and DEL
        // for Backspace. Ctrl+H in the kitty encoding is a separate alias below.
        '\x08'
            if cfg!(windows)
                && std::env::var("TERM_PROGRAM").as_deref() != Ok("mintty")
                && std::env::var("TERM").as_deref() != Ok("cygwin") =>
        {
            (Name::Backspace, 5, Some(Key::MetaBackspace))
        }
        '\x7f' | '\x08' => (Name::Backspace, 1, Some(Key::Backspace)),
        '\t' => (Name::Tab, 1, Some(Key::Tab)),
        '\x01'..='\x1a' => {
            let letter = char::from(first as u8 + b'a' - 1);
            (Name::Char(letter), 5, control(letter))
        }
        '\x1c'..='\x1f' => (Name::Char(char::from(first as u8 + 64)), 5, None),
        ' ' => (Name::Space, 1, Some(Key::Char(' '))),
        c if c.is_control() => return ignored(c.len_utf8()),
        c => (
            Name::Char(c.to_ascii_lowercase()),
            if c.is_ascii_uppercase() { 2 } else { 1 },
            Some(Key::Char(c)),
        ),
    };
    key(first.len_utf8(), Decoded::new(name, modifier), action)
}

/// Reads a sequence that starts with ESC.
fn escape(text: &str) -> Parsed {
    let mut chars = text[1..].chars();
    let Some(second) = chars.next() else {
        return Parsed::Incomplete;
    };
    match second {
        '[' => csi(text),
        'O' => match chars.next() {
            None => Parsed::Incomplete,
            Some('\x1b') => ignored(2),
            Some(c @ 'P'..='S') => key(3, Decoded::new(Name::F(c as u8 - b'P' + 1), 1), None),
            Some(c) => cursor_key(2 + c.len_utf8(), c, 1),
        },
        '\r' => key(2, Decoded::new(Name::Return, 3), Some(Key::MetaEnter)),
        '\x7f' => key(
            2,
            Decoded::new(Name::Backspace, 3),
            Some(Key::MetaBackspace),
        ),
        '\t' => key(2, Decoded::new(Name::Tab, 3), Some(Key::Meta('\t'))),
        c if c.is_ascii_alphanumeric() => {
            let modifier = if c.is_ascii_uppercase() { 4 } else { 3 };
            let name = match c {
                'b' => Name::Left,
                'f' => Name::Right,
                _ => Name::Char(c.to_ascii_lowercase()),
            };
            key(2, Decoded::new(name, modifier), Some(Key::Meta(c)))
        }
        // Any other character, ESC included, ends the hold at once: Escape, then that character.
        _ => key(1, Decoded::new(Name::Escape, 1), Some(Key::Esc)),
    }
}

/// Reads a control sequence `ESC [ params final`.
fn csi(text: &str) -> Parsed {
    let body = &text[2..];
    // A fresh ESC starts its own sequence, even if its '[' is in the next read.
    let Some(end) = body.find(|c: char| c == '\x1b' || ('\x40'..='\x7e').contains(&c)) else {
        return if body.bytes().all(|b| (0x20..=0x3f).contains(&b)) {
            Parsed::Incomplete
        } else {
            key(1, Decoded::new(Name::Escape, 1), Some(Key::Esc))
        };
    };
    if body.as_bytes()[end] == 0x1b {
        return ignored(2 + end);
    }
    let params = &body[..end];
    let final_char = body[end..].chars().next().unwrap_or_default();
    let length = 2 + end + final_char.len_utf8();
    if format!("\x1b[{params}{final_char}") == PASTE_START {
        return Parsed::Done(length, Some(Token::PasteStart));
    }
    if params.is_empty() && matches!(final_char, 'I' | 'O') {
        return Parsed::Done(length, Some(Token::Focus(final_char == 'I')));
    }
    if let Some(report) = params.strip_prefix('<') {
        let mut fields = report.split(';').map(str::parse::<u32>);
        if let (Some(Ok(button)), Some(Ok(column)), Some(Ok(row)), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        {
            // The left button's press, its motions while held and its release select text
            // (fixtures/terminal/mouse-selection-120x40.json); Ctrl or Alt on release follows a link.
            let cell = |action| {
                let mouse = Mouse {
                    action,
                    ctrl_or_alt: button & 24 != 0,
                    activation: false,
                    row: row.saturating_sub(1) as usize,
                    column: column.saturating_sub(1) as usize,
                };
                Parsed::Done(length, Some(Token::Mouse(mouse)))
            };
            let (name, action) = match (final_char, button & !28) {
                ('M', 64) => (Name::WheelUp, Key::WheelUp),
                ('M', 65) => (Name::WheelDown, Key::WheelDown),
                ('M', 0) => return cell(MouseAction::Press),
                ('M', 35) => return cell(MouseAction::Move),
                ('M', 32) => return cell(MouseAction::Drag),
                ('m', 0) => return cell(MouseAction::Release),
                // A right click (fixtures/terminal/right-click-120x40.json).
                ('M', 2) => return cell(MouseAction::RightPress),
                ('m', 2) => return cell(MouseAction::RightRelease),
                // The middle button and the further ones; bits 32 and 64 are motion and wheel.
                ('M', other) if other & 96 == 0 => {
                    return Parsed::Done(length, Some(Token::OtherPress));
                }
                ('M', other) if other & 96 == 32 && other & 3 != 3 => {
                    return Parsed::Done(length, Some(Token::OtherDrag));
                }
                _ => return ignored(length),
            };
            return key(
                length,
                Decoded::new(name, 1 + ((button >> 2) & 7)),
                Some(action),
            );
        }
        return ignored(length);
    }
    if final_char == 'u' || (final_char == '~' && params.starts_with("27;")) {
        // The kitty keyboard encoding and modifyOtherKeys, which the shell asks the terminal for.
        return match encoded(params, final_char, AltGr::current) {
            Some((decoded, shifted)) => key(length, decoded, decoded.key(shifted)),
            None => ignored(length),
        };
    }
    let numbers: Vec<u32> = params
        .split(';')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    let modifier = numbers.get(1).copied().unwrap_or(1);
    let code = numbers.first().copied().unwrap_or(0);
    let (name, action) = match (final_char, code) {
        ('~', 2) => (Name::Insert, None),
        ('~', 3) => (Name::Delete, Some(Key::Delete)),
        ('~', 1 | 7) => (Name::Home, Some(Key::Home)),
        ('~', 4 | 8) => (Name::End, Some(Key::End)),
        ('~', 5) => (Name::PageUp, Some(Key::PageUp)),
        ('~', 6) => (Name::PageDown, Some(Key::PageDown)),
        ('~', 11..=15) => (Name::F((code - 10) as u8), None),
        ('~', 17..=21) => (Name::F((code - 11) as u8), None),
        ('~', 23 | 24) => (Name::F((code - 12) as u8), None),
        ('P' | 'Q' | 'S', _) => (Name::F(final_char as u8 - b'P' + 1), None),
        ('Z', _) => {
            let mut decoded = Decoded::new(Name::Tab, modifier);
            decoded.shift = true;
            return key(length, decoded, Some(Key::BackTab));
        }
        _ => return cursor_key(length, final_char, modifier),
    };
    key(length, Decoded::new(name, modifier), action)
}

/// The cursor keys, with the xterm modifier parameter (1 for none, 5 for Ctrl).
fn cursor_key(length: usize, final_char: char, modifier: u32) -> Parsed {
    let (name, action) = match final_char {
        'A' => (Name::Up, Key::Up),
        'B' => (Name::Down, Key::Down),
        'C' => (Name::Right, Key::Right),
        'D' => (Name::Left, Key::Left),
        'H' if modifier == 5 => (Name::Home, Key::CtrlHome),
        'F' if modifier == 5 => (Name::End, Key::CtrlEnd),
        'H' => (Name::Home, Key::Home),
        'F' => (Name::End, Key::End),
        _ => return ignored(length),
    };
    key(length, Decoded::new(name, modifier), Some(action))
}

/// A key's name and modifiers before it is matched to a shell action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decoded {
    pub name: Name,
    pub ctrl: bool,
    /// Alt.
    pub meta: bool,
    pub shift: bool,
    /// Cmd.
    pub super_key: bool,
}

/// The name of a decoded key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Name {
    Char(char),
    Return,
    Enter,
    F(u8),
    WheelUp,
    WheelDown,
    Escape,
    Tab,
    Backspace,
    Space,
    Delete,
    Insert,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
}

/// The xterm and kitty modifier parameter is one more than its bits (chunk-ajg1nr7c.js F).
fn modifier_flags(modifiers: u32) -> (bool, bool, bool, bool) {
    let bits = modifiers.wrapping_sub(1);
    (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0)
}

impl Decoded {
    /// These keys can share an editing action without sharing a binding. Shift with Left, Right,
    /// Home or End is bound to the selection's keys (fixtures/terminal/mouse-selection-120x40.json).
    fn needs_modifiers(self, key: Key) -> bool {
        // ESC b/f already have their own Meta letter bindings despite their arrow names.
        if matches!(key, Key::Left | Key::Right) && (self.ctrl || self.meta) {
            return true;
        }
        let shifted = self.shift && !self.ctrl && !self.meta;
        (matches!(
            self.name,
            Name::Up | Name::Down | Name::Return | Name::Escape | Name::Backspace | Name::Delete
        ) || (shifted && matches!(self.name, Name::Left | Name::Right | Name::Home | Name::End)))
            && key.decoded() != Some(self)
    }

    fn new(name: Name, modifiers: u32) -> Self {
        let (shift, meta, ctrl, super_key) = modifier_flags(modifiers);
        Self {
            name,
            shift,
            meta,
            ctrl,
            super_key,
        }
    }

    /// The key the shell acts on: the one the console host's own bytes for the same key give, so
    /// that an encoded key reaches the handler of that key. `shifted` is the text of a shifted
    /// key, from the kitty encoding's shifted code. `None` for a key the shell ignores.
    fn key(self, shifted: Option<char>) -> Option<Key> {
        let Self {
            name,
            ctrl,
            meta,
            shift,
            super_key,
        } = self;
        // Preserve Return's identity for the binding table and focused field.
        if name == Name::Return {
            return Some(match (ctrl, meta, shift, super_key) {
                (false, false, true, false) => Key::Newline,
                (false, true, false, false) => Key::MetaEnter,
                _ => Key::Enter,
            });
        }
        if super_key {
            return None;
        }
        Some(match (ctrl, meta, shift, name) {
            (false, false, false, Name::Char(c)) => Key::Char(c),
            (false, false, false, Name::Space) => Key::Char(' '),
            (false, false, _, Name::Escape) => Key::Esc,
            (false, false, false, Name::Tab) => Key::Tab,
            (false, false, _, Name::Backspace) => Key::Backspace,
            (true, false, _, Name::Backspace) => Key::MetaBackspace,
            (_, _, _, Name::Delete) if !shift || ctrl || meta => Key::Delete,
            (false, false, false, Name::Up) => Key::Up,
            (false, false, false, Name::Down) => Key::Down,
            (_, _, _, Name::Left) if !shift || ctrl || meta => Key::Left,
            (_, _, _, Name::Right) if !shift || ctrl || meta => Key::Right,
            (false, false, false, Name::Home) => Key::Home,
            (false, false, false, Name::End) => Key::End,
            (false, false, false, Name::PageUp) => Key::PageUp,
            (false, false, false, Name::PageDown) => Key::PageDown,
            (false, false, true, Name::Tab) => Key::BackTab,
            (false, false, true, Name::Char(c)) => Key::Char(shifted.or_else(|| upper(c))?),
            (false, true, false, Name::Char(c)) if c.is_ascii_alphanumeric() => Key::Meta(c),
            (false, true, false, Name::Tab) => Key::Meta('\t'),
            (false, true, false, Name::Backspace) => Key::MetaBackspace,
            // Ctrl+Alt with a letter that is not AltGr text acts as Ctrl and the letter
            // (fixtures/terminal/key-decoding-120x40.json, altgr-a).
            (true, _, false, Name::Char(c)) => control(c)?,
            _ => return None,
        })
    }
}

/// The key of a control byte the shell acts on, by its letter.
fn control(letter: char) -> Option<Key> {
    Some(match letter {
        'a' => Key::CtrlA,
        'b' => Key::CtrlB,
        'c' => Key::CtrlC,
        'd' => Key::CtrlD,
        'e' => Key::CtrlE,
        'g' => Key::CtrlG,
        'j' => Key::Newline,
        'k' => Key::CtrlK,
        'n' => Key::CtrlN,
        'o' => Key::CtrlO,
        'p' => Key::CtrlP,
        'r' => Key::CtrlR,
        't' => Key::CtrlT,
        'u' => Key::CtrlU,
        'w' => Key::CtrlW,
        'y' => Key::CtrlY,
        _ => return None,
    })
}

/// The one uppercase character of `c`, if it has one that differs.
fn upper(c: char) -> Option<char> {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(u), None) if u != c => Some(u),
        _ => None,
    }
}

/// Whether a key with Ctrl and Alt is AltGr text (chunk-ajg1nr7c.js Ze), by the variable
/// `RYUZI_ALTGR_AS_TEXT` (the reference's CLAUDE_CODE_ALTGR_AS_TEXT, ADR 0004) and `WT_SESSION`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AltGr {
    /// Every printable character.
    Force,
    /// Every printable character but an ASCII letter or digit.
    Auto,
    Off,
}

impl AltGr {
    fn from_vars(var: impl Fn(&str) -> Option<String>) -> Self {
        let value = var("RYUZI_ALTGR_AS_TEXT");
        match value.and_then(|value| crate::adapters::input::variable::yes_or_no(&value)) {
            Some(true) => Self::Force,
            Some(false) => Self::Off,
            None if var("WT_SESSION").is_some_and(|session| !session.is_empty()) => Self::Auto,
            None => Self::Off,
        }
    }

    fn current() -> Self {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    /// chunk-ajg1nr7c.js Z, for a key with Ctrl and Alt and without Cmd.
    fn text(self, code: u32) -> bool {
        printable(code)
            && match self {
                Self::Force => true,
                Self::Auto => !char::from_u32(code).is_some_and(|c| c.is_ascii_alphanumeric()),
                Self::Off => false,
            }
    }
}

/// chunk-ajg1nr7c.js ie.
fn printable(code: u32) -> bool {
    (33..127).contains(&code) || (160..55296).contains(&code)
}

/// Decodes `CSI params final` in the kitty keyboard encoding (`CSI code[:shifted[:base]][;mods]u`)
/// or the modifyOtherKeys encoding (`CSI 27;mods;code~`) as chunk-ajg1nr7c.js A does, with the
/// shifted code's text. `None` when the sequence is in neither encoding, or names no key: the
/// reference reads a kitty key with an event type after its modifiers (`;mods:event`) as no key.
fn encoded(
    params: &str,
    final_char: char,
    altgr: impl FnOnce() -> AltGr,
) -> Option<(Decoded, Option<char>)> {
    let digits = |text: &str| {
        (!text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| text.parse::<u32>().ok())
            .flatten()
    };
    let (code, shifted, base, modifiers) = match final_char {
        'u' => {
            let (fields, modifiers) = match params.split_once(';') {
                Some((fields, modifiers)) => (fields, digits(modifiers)?),
                None => (params, 1),
            };
            let mut fields = fields.split(':');
            let code = digits(fields.next()?)?;
            let shifted = match fields.next() {
                Some("") | None => None,
                Some(shifted) => Some(digits(shifted)?),
            };
            let base = match fields.next() {
                Some(base) => Some(digits(base)?),
                None => None,
            };
            if fields.next().is_some() {
                return None;
            }
            (code, shifted, base, modifiers)
        }
        '~' => {
            let (modifiers, code) = params.strip_prefix("27;")?.split_once(';')?;
            (digits(code)?, None, None, digits(modifiers)?)
        }
        _ => return None,
    };
    let (shift, meta, ctrl, super_key) = modifier_flags(modifiers);
    if ctrl && meta && !super_key && altgr().text(code) {
        let character = char::from_u32(code)?;
        let key = Decoded {
            name: Name::Char(character),
            ctrl: false,
            meta: false,
            shift,
            super_key: false,
        };
        return Some((key, Some(character)));
    }
    let named = match base {
        Some(base) if ctrl && code > 127 => base,
        Some(base) if !ctrl && meta && code >= 880 && (97..=122).contains(&base) => base,
        _ => code,
    };
    // chunk-ajg1nr7c.js Q: Ctrl alone with [, m, i or h.
    let control = match named {
        91 => Some(Name::Escape),
        77 | 109 => Some(Name::Return),
        73 | 105 => Some(Name::Tab),
        72 | 104 => Some(Name::Backspace),
        _ => None,
    }
    .filter(|_| ctrl && !shift && !meta && !super_key);
    let key = Decoded {
        name: control.or_else(|| name(named))?,
        ctrl: ctrl && control.is_none(),
        meta,
        shift,
        super_key,
    };
    let shifted = shifted
        .filter(|&code| printable(code))
        .and_then(char::from_u32);
    Some((key, shifted))
}

/// chunk-ajg1nr7c.js j: the name of a key code.
fn name(code: u32) -> Option<Name> {
    const KEYPAD: &str = "0123456789./*-+";
    Some(match code {
        8 | 127 => Name::Backspace,
        9 => Name::Tab,
        13 | 57414 => Name::Return,
        27 => Name::Escape,
        32 => Name::Space,
        57399..=57413 => Name::Char(char::from(KEYPAD.as_bytes()[(code - 57399) as usize])),
        57415 => Name::Char('='),
        57416 => Name::Char(','),
        57417 => Name::Left,
        57418 => Name::Right,
        57419 => Name::Up,
        57420 => Name::Down,
        57421 => Name::PageUp,
        57422 => Name::PageDown,
        57423 => Name::Home,
        57424 => Name::End,
        57425 => Name::Insert,
        57426 => Name::Delete,
        33..=126 => Name::Char(char::from_u32(code)?.to_ascii_lowercase()),
        160..=55295 => Name::Char(char::from_u32(code)?),
        _ => return None,
    })
}

/// Whether `text` is one Ctrl+C: its byte, or its kitty or modifyOtherKeys encoding.
pub fn is_interrupt(text: &str) -> bool {
    interrupt_length(text) == Some(text.len())
}

/// The length of the Ctrl+C at the start of `text`, if one is there.
fn interrupt_length(text: &str) -> Option<usize> {
    match next(text) {
        Parsed::Done(length, Some(Token::Key(_, Some(Key::CtrlC)))) => Some(length),
        _ => None,
    }
}

/// Where the first Ctrl+C in `text` starts, and its length.
fn first_interrupt(text: &str) -> Option<(usize, usize)> {
    text.char_indices()
        .filter(|&(_, c)| c == '\x03' || c == '\x1b')
        .find_map(|(start, _)| Some((start, interrupt_length(&text[start..])?)))
}

impl Parser {
    /// Whether `text` holds a Ctrl+C, as its byte or encoded.
    pub fn interrupts(text: &str) -> bool {
        first_interrupt(text).is_some()
    }
}

/// The length of the longest suffix of `text` that is a proper prefix of `marker`.
fn partial_suffix(text: &str, marker: &str) -> usize {
    (1..marker.len())
        .rev()
        .find(|&length| text.ends_with(&marker[..length]))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn other(name: Name, modifiers: u32) -> Input {
        Input::Key(Key::Other(Decoded::new(name, modifiers)))
    }

    /// The key of the wheel does not name its cell; the parser keeps it, counted from 0.
    #[test]
    fn the_wheels_cell_is_kept() {
        let mut parser = Parser::default();
        assert_eq!(parser.wheel, None);
        parser.push("\x1b[<65;101;21M\x1b[<35;3;4M");
        assert_eq!(parser.wheel, Some((20, 100)));
        parser.push("\x1b[<68;1;1M");
        assert_eq!(parser.wheel, Some((0, 0)));
    }

    #[test]
    fn a_key_with_no_key_of_its_own_reaches_the_action_table() {
        // Chords are the action table's: the parser reports each of their keys.
        assert_eq!(
            keys("\x18\x13x\x18\x1b[115;5u\x0b\x14\x1f"),
            [
                other(Name::Char('x'), 5),
                other(Name::Char('s'), 5),
                Input::Key(Key::Char('x')),
                other(Name::Char('x'), 5),
                other(Name::Char('s'), 5),
                // Ctrl+K deletes to the row's end in the draft; the stop chord is read through
                // `Key::decoded` as well.
                Input::Key(Key::CtrlK),
                // Ctrl+T has a key of its own (the theme picker's); the table reads it
                // through `Key::decoded`, as the next test pins.
                Input::Key(Key::CtrlT),
                other(Name::Char('_'), 5),
            ]
        );
        // Cmd+K and F1: the table reads them with their modifiers.
        assert_eq!(keys("\x1b[107;9u"), [other(Name::Char('k'), 9)]);
        assert_eq!(keys("\x1bOP"), [other(Name::F(1), 1)]);
        // A held Esc after Ctrl+X is still the Escape key.
        let mut parser = Parser::default();
        assert_eq!(parser.push("\x18\x1b"), [other(Name::Char('x'), 5)]);
        assert_eq!(parser.flush(), [Input::Key(Key::Esc)]);
    }

    #[test]
    fn a_key_reads_as_the_decoded_key_the_parser_read_for_it() {
        // Each encoding of a key gives one Key, and that Key gives the parser's decoded key back.
        for text in [
            "a",
            "A",
            " ",
            "\r",
            "\n",
            "\t",
            "\x1b[Z",
            "\x1b[9;2u",
            "\x03",
            "\x1b[99;5u",
            "\x1b[27;5;99~",
            "\x04",
            "\x05",
            "\x07",
            "\x0f",
            "\x01",
            "\x02",
            "\x0e",
            "\x10",
            "\x12",
            "\x14",
            "\x15",
            "\x0b",
            "\x17",
            "\x19",
            "\x1b[107;5u",
            "\x7f",
            "\x1b[3~",
            "\x1b[A",
            "\x1b[B",
            "\x1b[C",
            "\x1b[D",
            "\x1b[H",
            "\x1b[F",
            "\x1b[1;5H",
            "\x1b[1;5F",
            "\x1b[1;2A",
            "\x1b[1;5B",
            "\x1b[1;3A",
            "\x1b[13;5u",
            "\x1b[5~",
            "\x1b[6~",
            "\x1b[<64;1;1M",
            "\x1b[<65;1;1M",
            "\x1bp",
            "\x1bP",
            "\x1b[112;3u",
            "\x1b\r",
            "\x1b\x7f",
            "\x1b\t",
            "\x1b[27u",
            "\x18",
            "\x1b[107;9u",
        ] {
            let mut seen = Vec::new();
            let inputs = Parser::default().push_decoded(text, Instant::now(), |key| seen.push(key));
            let [Input::Key(key)] = inputs.as_slice() else {
                panic!("{text:?}: {inputs:?}")
            };
            let mut expected = seen[0];
            // The parser names ESC b and ESC f by the word moves they are; the table reads the
            // letters.
            if let (Name::Left | Name::Right, true) = (expected.name, expected.meta) {
                expected.name = Name::Char(if expected.name == Name::Left {
                    'b'
                } else {
                    'f'
                });
            }
            // A newline is Ctrl+J.
            if expected.name == Name::Enter {
                expected = Decoded::new(Name::Char('j'), 5);
            }
            assert_eq!(key.decoded(), Some(expected), "{text:?}");
        }
        assert_eq!(Key::SendNow.decoded(), None);
    }

    fn keys(text: &str) -> Vec<Input> {
        Parser::default().push(text)
    }

    /// Reads each text at its time, in milliseconds after the first, and gives for each press of
    /// the left button whether it brought the window to the front.
    fn activations(parser: &mut Parser, reads: &[(u64, &str)]) -> Vec<bool> {
        let start = Instant::now();
        let read =
            |&(ms, text): &(u64, &str)| parser.push_at(text, start + Duration::from_millis(ms));
        reads
            .iter()
            .flat_map(read)
            .filter_map(|input| match input {
                Input::Key(Key::Mouse(mouse)) if mouse.action == MouseAction::Press => {
                    Some(mouse.activation)
                }
                _ => None,
            })
            .collect()
    }

    const AWAY: &str = "\x1b[O";
    const BACK: &str = "\x1b[I";
    /// A press of the left button and its release.
    const CLICK: &str = "\x1b[<0;8;34M\x1b[<0;8;34m";

    /// chunk-jejvrp4j.js `Tx`, fixtures/terminal/window-activation-clicks-120x40.json, perm_early
    /// and perm_late: the press within 400 ms of the focus brought the window to the front.
    #[test]
    fn a_press_within_400_ms_of_the_focus_brought_the_window_to_the_front() {
        for (after, activation) in [(0, true), (399, true), (400, false)] {
            let reads = [(0, AWAY), (1000, BACK), (1000 + after, CLICK)];
            let got = activations(&mut Parser::default(), &reads);
            assert_eq!(got, [activation], "{after} ms");
        }
        // The reports and the press of one read.
        let read = format!("{AWAY}{BACK}{CLICK}");
        assert_eq!(activations(&mut Parser::default(), &[(0, &read)]), [true]);
        // No focus report: no press brings the window to the front.
        assert_eq!(activations(&mut Parser::default(), &[(0, CLICK)]), [false]);
    }

    /// window-activation-clicks-120x40.json, perm_second and key_between: a press, a key or a
    /// paste uses the activation up, while the wheel and the pointer's motion leave it.
    #[test]
    fn a_key_or_an_earlier_press_uses_the_activation_up() {
        let back = [(0, AWAY), (1000, BACK)];
        for (between, activation) in [
            (CLICK, false),
            // The right and the middle buttons.
            ("\x1b[<2;8;34M\x1b[<2;8;34m", false),
            ("\x1b[<1;8;34M\x1b[<1;8;34m", false),
            ("x", false),
            ("\x1b[B", false),
            // Ctrl+S, which no handler reads.
            ("\x13", false),
            ("\x1b[200~x\x1b[201~", false),
            // The wheel, the pointer's motion and a report that is no key.
            ("\x1b[<64;1;1M", true),
            ("\x1b[<35;8;34M", true),
            ("\x1b[?64;1c", true),
        ] {
            let reads = [back[0], back[1], (1050, between), (1100, CLICK)];
            let got = activations(&mut Parser::default(), &reads);
            assert_eq!(got.last(), Some(&activation), "{between:?}");
        }
        // A second press is never one.
        let reads = [back[0], back[1], (1050, CLICK), (1100, CLICK)];
        assert_eq!(activations(&mut Parser::default(), &reads), [true, false]);
        // Focus lost and given back arms it again, whatever was pressed just before.
        let reads = [(0, CLICK), (10, AWAY), (20, BACK), (30, CLICK)];
        assert_eq!(activations(&mut Parser::default(), &reads), [false, true]);
    }

    /// chunk-jejvrp4j.js `noteFocusReport`, window-activation-clicks-120x40.json, focus_only and
    /// focus_after_key: a focus report with no loss before it counts only when no key or press
    /// came in the last 400 ms.
    #[test]
    fn a_focus_without_a_loss_counts_only_after_400_ms_of_no_input() {
        for (after, activation) in [(399, false), (400, true)] {
            let reads = [(0, "x"), (after, BACK), (after + 50, CLICK)];
            let got = activations(&mut Parser::default(), &reads);
            assert_eq!(got, [activation], "{after} ms after a key");
            let reads = [(0, CLICK), (after, BACK), (after + 50, CLICK)];
            let got = activations(&mut Parser::default(), &reads);
            assert_eq!(got, [false, activation], "{after} ms after a press");
        }
    }

    /// window-activation-clicks-120x40.json, blurred_press: a press while the window is reported
    /// to be without the focus gives it the focus (chunk-jejvrp4j.js, the `mouse` branch of the
    /// input loop), so it brought the window to the front however long it was away.
    #[test]
    fn a_press_while_the_window_is_away_brought_it_to_the_front() {
        let reads = [(0, AWAY), (5000, CLICK), (6000, CLICK)];
        assert_eq!(activations(&mut Parser::default(), &reads), [true, false]);
        // A key came first: the focus came back without its report.
        let reads = [(0, AWAY), (5000, "x"), (5010, CLICK)];
        assert_eq!(activations(&mut Parser::default(), &reads), [false]);
    }

    /// chunk-jejvrp4j.js, the `mouse` branch of the input loop: a motion with a button held says
    /// that the window has the focus, as a press does, and one without a button says nothing.
    #[test]
    fn a_drag_while_the_window_is_away_brought_it_to_the_front() {
        for drag in ["\x1b[<32;8;34M", "\x1b[<33;8;34M", "\x1b[<34;8;34M"] {
            for (after, activation) in [(399, true), (400, false)] {
                let reads = [(0, AWAY), (5000, drag), (5000 + after, CLICK)];
                let got = activations(&mut Parser::default(), &reads);
                assert_eq!(got, [activation], "{after} ms after {drag:?}");
            }
        }
        let reads = [(0, AWAY), (5000, "\x1b[<35;8;34M"), (5400, CLICK)];
        assert_eq!(activations(&mut Parser::default(), &reads), [true]);
        // With the window in front, a drag is no news.
        let reads = [
            (0, AWAY),
            (1000, BACK),
            (1300, "\x1b[<32;8;34M"),
            (1400, CLICK),
        ];
        assert_eq!(activations(&mut Parser::default(), &reads), [false]);
    }

    /// The reports are cut at each byte, and byte by byte.
    #[test]
    fn a_focus_report_split_across_reads_types_nothing_and_still_counts() {
        let reports = format!("{AWAY}{BACK}");
        for cut in 1..reports.len() {
            let mut parser = Parser::default();
            for part in [&reports[..cut], &reports[cut..]] {
                assert_eq!(parser.push(part), [], "{cut}");
            }
            assert!(!parser.holding(), "{cut}");
            let got = activations(&mut parser, &[(0, CLICK)]);
            assert_eq!(got, [true], "{cut}");
        }
        let mut parser = Parser::default();
        for at in 0..reports.len() {
            assert_eq!(parser.push(&reports[at..=at]), [], "{at}");
        }
        assert_eq!(activations(&mut parser, &[(0, CLICK)]), [true]);
        // The press that follows is one press however its report is cut.
        for cut in 1..CLICK.len() {
            let mut parser = Parser::default();
            let reads = [(0, &reports[..]), (10, &CLICK[..cut]), (11, &CLICK[cut..])];
            assert_eq!(activations(&mut parser, &reads), [true], "{cut}");
        }
    }

    /// Alt+[ and then I, typed by hand, end the hold of the first; I and O with parameters are
    /// cursor sequences that no key of the shell sends.
    #[test]
    fn what_only_looks_like_a_focus_report_stays_what_it_was() {
        let mut parser = Parser::default();
        assert_eq!(parser.push("\x1b["), []);
        let typed = [Key::Esc, Key::Char('['), Key::Char('I')].map(Input::Key);
        assert_eq!(parser.flush(), typed[..2]);
        assert_eq!(parser.push("I"), typed[2..]);
        let later = Instant::now() + ACTIVATION;
        let press = parser.push_at("\x1b[<0;8;34M", later);
        assert!(
            matches!(press[..], [Input::Key(Key::Mouse(mouse))] if !mouse.activation),
            "{press:?}"
        );
        for text in ["\x1b[1;5I", "\x1b[1;5O", "\x1b[0I", "\x1bOI"] {
            let mut parser = Parser::default();
            assert_eq!(parser.push(text), [], "{text:?}");
            let got = activations(&mut parser, &[(0, CLICK)]);
            assert_eq!(got, [false], "{text:?}");
        }
    }

    /// The input being read belongs to a screen; the window's focus does not.
    #[test]
    fn a_reset_keeps_what_is_known_of_the_window_and_nothing_else() {
        for begun in ["", "\x1b", "\x1b[<0;8"] {
            let mut parser = Parser::default();
            assert_eq!(parser.push(&format!("{AWAY}{BACK}{begun}")), []);
            parser.reset();
            assert!(!parser.holding(), "{begun:?}");
            let got = activations(&mut parser, &[(0, CLICK)]);
            assert_eq!(got, [true], "{begun:?}");
        }
        let mut parser = Parser::default();
        parser.push("\x1b[200~pasted");
        parser.reset();
        assert_eq!(parser.push("x"), [Input::Key(Key::Char('x'))]);
    }

    /// A focus report types nothing, and one read before a frame still counts.
    #[test]
    fn a_focus_report_in_discarded_input_still_counts() {
        let mut parser = Parser::default();
        assert!(parser.push("\x1b[O\x1b[I").is_empty());
        let mut parser = Parser::default();
        parser.push("\x1b[O\x1b[");
        // The frame drops the sequence begun before it; its end still comes.
        parser.discard();
        assert_eq!(activations(&mut parser, &[(0, "I"), (10, CLICK)]), [true]);
    }

    #[test]
    fn ctrl_g_reaches_the_editor() {
        assert_eq!(keys("\x07"), [Input::Key(Key::CtrlG)]);
    }

    #[test]
    fn text_and_control_keys() {
        assert_eq!(
            keys("a漢👍\r\n\t\x03\x04\x7f"),
            [
                Input::Key(Key::Char('a')),
                Input::Key(Key::Char('漢')),
                Input::Key(Key::Char('👍')),
                Input::Key(Key::Enter),
                Input::Key(Key::Newline),
                Input::Key(Key::Tab),
                Input::Key(Key::CtrlC),
                Input::Key(Key::CtrlD),
                Input::Key(Key::Backspace),
            ]
        );
    }

    #[test]
    fn the_sequences_the_console_host_sends() {
        let sequences = [
            // Shift+Tab (fixtures/authorization/mode-cycle-no-auto-120x40.json).
            ("\x1b[Z", Key::BackTab),
            ("\x1b[A", Key::Up),
            ("\x1b[B", Key::Down),
            ("\x1b[C", Key::Right),
            ("\x1b[D", Key::Left),
            ("\x1b[H", Key::Home),
            ("\x1b[F", Key::End),
            ("\x1b[1;5F", Key::CtrlEnd),
            ("\x1b[1;5H", Key::CtrlHome),
            ("\x1b[5~", Key::PageUp),
            ("\x1b[6~", Key::PageDown),
            ("\x1b[<64;12;23M", Key::WheelUp),
            ("\x1b[<65;12;23M", Key::WheelDown),
            ("\x1b[3~", Key::Delete),
            ("\x1b[13;2u", Key::Modified(Decoded::new(Name::Return, 2))),
            ("\x1bOA", Key::Up),
            ("\x1bb", Key::Meta('b')),
        ];
        for (text, expected) in sequences {
            assert_eq!(keys(text), [Input::Key(expected)], "{text:?}");
        }
        // The middle button and a motion with the right one held are not read. Motion without
        // a button and the left button's press, motions and release are, at zero-based cells
        // (fixtures/terminal/mouse-selection-120x40.json), and so are the right button's press
        // and release, with any modifier (fixtures/terminal/right-click-120x40.json).
        assert!(keys("\x1b[I\x1b[O\x1b[<1;2;3M\x1b[<1;2;3m\x1b[<34;2;3M").is_empty());
        let right = |action, ctrl_or_alt| {
            Input::Key(Key::Mouse(Mouse {
                action,
                ctrl_or_alt,
                activation: false,
                row: 4,
                column: 9,
            }))
        };
        assert_eq!(
            keys("\x1b[<2;10;5M\x1b[<22;10;5m"),
            [
                right(MouseAction::RightPress, false),
                right(MouseAction::RightRelease, true),
            ]
        );
        let mouse = |action, row, column| {
            Input::Key(Key::Mouse(Mouse {
                action,
                ctrl_or_alt: false,
                activation: false,
                row,
                column,
            }))
        };
        assert_eq!(
            keys("\x1b[<35;10;5M\x1b[<0;9;9M\x1b[<32;21;9M\x1b[<0;21;9m"),
            [
                mouse(MouseAction::Move, 4, 9),
                mouse(MouseAction::Press, 8, 8),
                mouse(MouseAction::Drag, 8, 20),
                mouse(MouseAction::Release, 8, 20),
            ]
        );
    }

    #[test]
    fn a_bracketed_paste_is_one_input_across_reads() {
        let mut parser = Parser::default();
        assert_eq!(parser.push("x\x1b[200~p1\rp"), [Input::Key(Key::Char('x'))]);
        assert!(!parser.holding());
        assert!(parser.push("2\x1b[20").is_empty());
        assert_eq!(
            parser.push("1~y"),
            [Input::Paste("p1\rp2".into()), Input::Key(Key::Char('y'))]
        );
    }

    #[test]
    fn a_lone_escape_waits_for_the_hold() {
        let mut parser = Parser::default();
        assert!(parser.push("\x1b").is_empty());
        assert!(parser.holding());
        // A character within the hold makes a meta key.
        assert_eq!(parser.push("b"), [Input::Key(Key::Meta('b'))]);
        assert!(!parser.holding());

        assert!(parser.push("\x1b").is_empty());
        assert_eq!(parser.flush(), [Input::Key(Key::Esc)]);
        assert_eq!(parser.push("b"), [Input::Key(Key::Char('b'))]);
        assert!(parser.flush().is_empty());
    }

    #[test]
    fn only_measured_keys_join_a_held_escape() {
        // Joining: b, f, d, p, CR and DEL (fixtures/terminal/esc-key-pairs-120x40.json); the
        // other lowercase letters but v, the capitals A B D F P T Y Z, the digits and Tab
        // (esc-key-pairs-more-keys-120x40.json). A full stop, Esc or Left ends the hold at once,
        // and the Esc is the Escape key before it (esc-key-pairs-120x40.json).
        let mut pairs: Vec<(String, Vec<Key>)> = "abcdefghijklmnopqrstuwxyzABDFPTYZ0123456789"
            .chars()
            .map(|c| (format!("\x1b{c}"), vec![Key::Meta(c)]))
            .collect();
        pairs.extend([
            ("\x1b\t".to_owned(), vec![Key::Meta('\t')]),
            ("\x1b.".to_owned(), vec![Key::Esc, Key::Char('.')]),
            ("\x1b\x1b[D".to_owned(), vec![Key::Esc, Key::Left]),
        ]);
        for (text, expected) in pairs {
            let expected: Vec<Input> = expected.into_iter().map(Input::Key).collect();
            assert_eq!(keys(&text), expected, "{text:?}");
        }
        assert_eq!(keys("\x1b\r"), [Input::Key(Key::MetaEnter)]);
        assert_eq!(keys("\x1b\x7f"), [Input::Key(Key::MetaBackspace)]);
    }

    fn decoded(sequence: &str, altgr: AltGr) -> Option<Decoded> {
        let body = sequence.strip_prefix("\x1b[").unwrap();
        let (params, final_char) = body.split_at(body.len() - 1);
        encoded(params, final_char.chars().next().unwrap(), || altgr).map(|(key, _)| key)
    }

    fn named(name: Name, modifiers: &str) -> Option<Decoded> {
        Some(Decoded {
            name,
            ctrl: modifiers.contains("ctrl"),
            meta: modifiers.contains("meta"),
            shift: modifiers.contains("shift"),
            super_key: modifiers.contains("super"),
        })
    }

    #[test]
    fn parser_reports_names_and_modifiers_before_dispatch() {
        let mut parser = Parser::default();
        let mut seen = Vec::new();
        let now = Instant::now();
        for text in [
            "\x1b[107;",
            "9u\x1b[98;6u\x1b[27;3;112~\x1b[1;2A",
            "\x1bP\r\n\x1bOP\x1b[24~\x1b[<64;1;2M\x1b[<65;1;2M",
        ] {
            parser.push_decoded(text, now, |key| seen.push(Some(key)));
        }
        assert_eq!(
            seen,
            [
                named(Name::Char('k'), "super"),
                named(Name::Char('b'), "ctrl shift"),
                named(Name::Char('p'), "meta"),
                named(Name::Up, "shift"),
                named(Name::Char('p'), "meta shift"),
                named(Name::Return, ""),
                named(Name::Enter, ""),
                named(Name::F(1), ""),
                named(Name::F(12), ""),
                named(Name::WheelUp, ""),
                named(Name::WheelDown, ""),
            ]
        );
    }

    #[test]
    fn waiting_paste_keeps_a_large_run_of_interrupt_bytes_literal() {
        let mut parser = Parser::default();
        let body = "\x03".repeat(8192);
        parser.push("\x1b[200~");
        assert!(parser.push_waiting(&body, Instant::now()).is_empty());
        assert_eq!(parser.push("\x1b[201~"), [Input::Paste(body)]);
    }

    #[test]
    fn unfinished_sequences_leave_the_next_encoded_key_intact() {
        for prefix in ["\x1bO", "\x1b[1;"] {
            for (sequence, key) in [
                ("\x1b[27u", Key::Esc),
                ("\x1b[99;5u", Key::CtrlC),
                ("\x1b[100;5u", Key::CtrlD),
                ("\x1b[9;2u", Key::BackTab),
            ] {
                for split in 0..=sequence.len() {
                    let mut parser = Parser::default();
                    assert!(parser.push(prefix).is_empty());
                    let mut inputs = parser.push(&sequence[..split]);
                    inputs.extend(parser.push(&sequence[split..]));
                    assert_eq!(
                        inputs,
                        [Input::Key(key)],
                        "{prefix:?}, {sequence:?} at {split}"
                    );
                }
            }
        }
    }

    #[test]
    fn kitty_and_modify_other_keys_decode_as_the_reference() {
        // chunk-ajg1nr7c.js A, Q, j and F, checked against fixtures/terminal/key-decoding-120x40.json.
        let cases = [
            ("\x1b[106;5u", named(Name::Char('j'), "ctrl")),
            ("\x1b[104;5u", named(Name::Backspace, "")),
            ("\x1b[109;5u", named(Name::Return, "")),
            ("\x1b[105;5u", named(Name::Tab, "")),
            ("\x1b[91;5u", named(Name::Escape, "")),
            ("\x1b[98;3u", named(Name::Char('b'), "meta")),
            ("\x1b[107;9u", named(Name::Char('k'), "super")),
            ("\x1b[13;2u", named(Name::Return, "shift")),
            ("\x1b[27;5;106~", named(Name::Char('j'), "ctrl")),
            ("\x1b[27u", named(Name::Escape, "")),
            ("\x1b[27;1u", named(Name::Escape, "")),
            ("\x1b[99;5u", named(Name::Char('c'), "ctrl")),
            ("\x1b[100;5u", named(Name::Char('d'), "ctrl")),
            ("\x1b[27;5;99~", named(Name::Char('c'), "ctrl")),
            ("\x1b[9;2u", named(Name::Tab, "shift")),
            ("\x1b[67;6u", named(Name::Char('c'), "ctrl shift")),
            ("\x1b[32u", named(Name::Space, "")),
            ("\x1b[57399u", named(Name::Char('0'), "")),
            ("\x1b[57414u", named(Name::Return, "")),
            ("\x1b[57426u", named(Name::Delete, "")),
            // The optional fields: the shifted code and the base-layout code.
            ("\x1b[97:65:97;2u", named(Name::Char('a'), "shift")),
            ("\x1b[97::97;2u", named(Name::Char('a'), "shift")),
            // Ctrl and a code above 127: the base-layout code names the key.
            ("\x1b[1089::99;5u", named(Name::Char('c'), "ctrl")),
            // Meta, a code of 880 or more and a base code a-z: the base code.
            ("\x1b[1080::98;3u", named(Name::Char('b'), "meta")),
            ("\x1b[1080::98u", named(Name::Char('и'), "")),
        ];
        for (sequence, expected) in cases {
            assert_eq!(decoded(sequence, AltGr::Off), expected, "{sequence:?}");
        }
        // An event type after the modifiers (press, repeat, release) is no key at all
        // (key-decoding-120x40.json, the event cases), nor is a malformed field or a code with no name.
        for sequence in [
            "\x1b[27;1:1u",
            "\x1b[27;1:2u",
            "\x1b[27;1:3u",
            "\x1b[99;5:1u",
            "\x1b[99;5:3u",
            "\x1b[97:65:u",
            "\x1b[;5u",
            "\x1b[99;5;1u",
            "\x1b[57441u",
            "\x1b[27;5~",
        ] {
            assert_eq!(decoded(sequence, AltGr::Off), None, "{sequence:?}");
        }
    }

    #[test]
    fn word_keys_keep_their_binding_before_the_editor_handles_them() {
        for (sequence, name, modifier, handler) in [
            ("\x1b[1;5D", Name::Left, 5, Key::Meta('b')),
            ("\x1b[1;5C", Name::Right, 5, Key::Meta('f')),
            ("\x1b[1;3D", Name::Left, 3, Key::Meta('b')),
            ("\x1b[1;3C", Name::Right, 3, Key::Meta('f')),
            ("\x1b[1;6D", Name::Left, 6, Key::Meta('b')),
            ("\x1b[1;6C", Name::Right, 6, Key::Meta('f')),
            ("\x1b[1;4D", Name::Left, 4, Key::Meta('b')),
            ("\x1b[1;4C", Name::Right, 4, Key::Meta('f')),
            ("\x1b[57417;5u", Name::Left, 5, Key::Meta('b')),
            ("\x1b[57418;3u", Name::Right, 3, Key::Meta('f')),
        ] {
            let [Input::Key(key)] = keys(sequence)[..] else {
                panic!("{sequence:?}")
            };
            assert_eq!(
                key.decoded(),
                Some(Decoded::new(name, modifier)),
                "{sequence:?}"
            );
            assert_eq!(key.unbound(), handler, "{sequence:?}");
        }
    }

    #[test]
    fn word_keys_distinguish_alt_delete_from_ctrl_delete() {
        for (sequence, handler) in [
            ("\x1b[3;5~", Key::Delete),
            ("\x1b[3;3~", Key::CtrlK),
            ("\x1b[57426;5u", Key::Delete),
            ("\x1b[57426;3u", Key::CtrlK),
        ] {
            let [Input::Key(key)] = keys(sequence)[..] else {
                panic!("{sequence:?}")
            };
            assert_eq!(key.unbound(), handler);
        }
    }

    #[test]
    fn windows_terminal_modifiers_reach_bindings_and_editing_keys() {
        for (sequence, name, modifier, handler) in [
            ("\x1b[127;2u", Name::Backspace, 2, Key::Backspace),
            ("\x1b[127;5u", Name::Backspace, 5, Key::MetaBackspace),
            ("\x1b[127;6u", Name::Backspace, 6, Key::MetaBackspace),
            ("\x1b[127;3u", Name::Backspace, 3, Key::MetaBackspace),
            ("\x1b[13;2u", Name::Return, 2, Key::Newline),
            ("\x1b[13;3u", Name::Return, 3, Key::MetaEnter),
            ("\x1b[57414u", Name::Return, 1, Key::Enter),
            ("\x1b[27;2u", Name::Escape, 2, Key::Esc),
            ("\x1b[3;2~", Name::Delete, 2, Key::Delete),
            ("\x1b[9;2u", Name::Tab, 2, Key::BackTab),
            (" ", Name::Space, 1, Key::Char(' ')),
        ] {
            let [Input::Key(key)] = keys(sequence)[..] else {
                panic!("{sequence:?}")
            };
            assert_eq!(
                key.decoded(),
                Some(Decoded::new(name, modifier)),
                "{sequence:?}"
            );
            assert_eq!(key.handler(), handler, "{sequence:?}");
        }
    }

    #[test]
    fn windows_terminal_shift_return_is_distinct_from_control_j() {
        assert_ne!(keys("\x1b[13;2u"), keys("\n"));
        assert_eq!(keys("\x1b[13;2u"), keys("\x1b[27;2;13~"));
    }

    #[test]
    fn windows_terminal_locks_do_not_change_keys() {
        for locks in [64, 128, 192] {
            for code in [13, 127, 57414] {
                for modifier in [1, 2, 3, 5, 6] {
                    assert_eq!(
                        keys(&format!("\x1b[{code};{}u", modifier + locks)),
                        keys(&format!("\x1b[{code};{modifier}u"))
                    );
                }
            }
        }
    }

    #[test]
    fn decoded_keys_reach_the_handlers_of_the_same_keys() {
        // As key-decoding-120x40.json shows them acting, and as the console host's own bytes for the
        // same key: Esc, Ctrl+C, Ctrl+D, Shift+Tab, Ctrl+G and Ctrl+O among them.
        let cases = [
            ("\x1b[27u", Key::Esc),
            ("\x1b[27;1u", Key::Esc),
            ("\x1b[91;5u", Key::Esc),
            ("\x1b[99;5u", Key::CtrlC),
            ("\x1b[67;5u", Key::CtrlC),
            ("\x1b[27;5;99~", Key::CtrlC),
            ("\x1b[100;5u", Key::CtrlD),
            ("\x1b[9;2u", Key::BackTab),
            ("\x1b[103;5u", Key::CtrlG),
            ("\x1b[111;5u", Key::CtrlO),
            ("\x1b[106;5u", Key::Newline),
            ("\x1b[27;5;106~", Key::Newline),
            ("\x1b[13;2u", Key::Newline),
            ("\x1b[13u", Key::Enter),
            ("\x1b[13;3u", Key::MetaEnter),
            ("\x1b[13;5u", Key::Enter),
            ("\x1b[13;6u", Key::Enter),
            ("\x1b[13;9u", Key::Enter),
            ("\x1b[109;5u", Key::Enter),
            ("\x1b[105;5u", Key::Tab),
            ("\x1b[104;5u", Key::Backspace),
            ("\x1b[98;3u", Key::Meta('b')),
            ("\x1b[97:65:97;2u", Key::Char('A')),
            ("\x1b[97u", Key::Char('a')),
        ];
        for (sequence, expected) in cases {
            let inputs = keys(sequence);
            let [Input::Key(key)] = inputs.as_slice() else {
                panic!("{sequence:?}: {inputs:?}")
            };
            assert_eq!(key.handler(), expected, "{sequence:?}");
        }
        for sequence in [
            "\x1b[13;1:1u",
            "\x1b[27;1:1u",
            "\x1b[99;5:3u",
            "\x1b[27;1:2u",
        ] {
            assert!(keys(sequence).is_empty(), "{sequence:?}");
        }
        // Cmd+K has no key of its own: the action table reads it.
        assert_eq!(keys("\x1b[107;9u"), [other(Name::Char('k'), 9)]);
        // Ctrl+X Ctrl+S in the kitty encoding: the keys of the send-now chord.
        assert_eq!(
            keys("\x1b[120;5u\x1b[115;5u"),
            [other(Name::Char('x'), 5), other(Name::Char('s'), 5)]
        );
    }

    #[test]
    fn altgr_reads_the_shared_table() {
        let wt = "0c02f1c0-0000-4000-8000-0000000002f2";
        for &(value, expected) in crate::adapters::input::variable::CASES {
            for session in [None, Some(""), Some(wt)] {
                let mode = AltGr::from_vars(|name| match name {
                    "RYUZI_ALTGR_AS_TEXT" => value.map(str::to_owned),
                    "WT_SESSION" => session.map(str::to_owned),
                    _ => None,
                });
                let want = match expected {
                    Some(true) => AltGr::Force,
                    Some(false) => AltGr::Off,
                    None if session == Some(wt) => AltGr::Auto,
                    None => AltGr::Off,
                };
                assert_eq!(mode, want, "{value:?} {session:?}");
            }
        }
    }

    #[test]
    fn altgr_text_follows_the_variable_and_wt_session() {
        // chunk-ajg1nr7c.js Ze and Z, under Ryuzi's name for the variable (ADR 0004).
        let mode = |value: Option<&str>, wt: Option<&str>| {
            AltGr::from_vars(|name| match name {
                "RYUZI_ALTGR_AS_TEXT" => value.map(str::to_owned),
                "WT_SESSION" => wt.map(str::to_owned),
                _ => None,
            })
        };
        let wt = Some("0c02f1c0-0000-4000-8000-0000000002f2");
        for value in ["1", "true", "YES", " On "] {
            assert_eq!(mode(Some(value), None), AltGr::Force, "{value:?}");
        }
        for value in ["0", "false", "No", "OFF"] {
            assert_eq!(mode(Some(value), wt), AltGr::Off, "{value:?}");
        }
        assert_eq!(mode(None, None), AltGr::Off);
        assert_eq!(mode(Some("maybe"), None), AltGr::Off);
        assert_eq!(mode(None, Some("")), AltGr::Off);
        assert_eq!(mode(None, wt), AltGr::Auto);
        assert_eq!(mode(Some("maybe"), wt), AltGr::Auto);

        let text = |sequence: &str, altgr: AltGr| {
            let body = sequence.strip_prefix("\x1b[").unwrap();
            let (params, final_char) = body.split_at(body.len() - 1);
            encoded(params, final_char.chars().next().unwrap(), || altgr)
                .and_then(|(key, shifted)| key.key(shifted))
        };
        let ctrl_meta = |name| named(name, "ctrl meta");
        // Forced: every printable character is text, letters and digits too.
        for (sequence, c) in [
            ("\x1b[64;7u", '@'),
            ("\x1b[97;7u", 'a'),
            ("\x1b[53;7u", '5'),
        ] {
            assert_eq!(text(sequence, AltGr::Force), Some(Key::Char(c)));
        }
        assert_eq!(
            decoded("\x1b[64;7u", AltGr::Force),
            named(Name::Char('@'), "")
        );
        // Auto (WT_SESSION set): text unless an ASCII letter or digit.
        assert_eq!(text("\x1b[64;7u", AltGr::Auto), Some(Key::Char('@')));
        assert_eq!(text("\x1b[8364;7u", AltGr::Auto), Some(Key::Char('€')));
        assert_eq!(
            decoded("\x1b[97;7u", AltGr::Auto),
            ctrl_meta(Name::Char('a'))
        );
        assert_eq!(
            decoded("\x1b[53;7u", AltGr::Auto),
            ctrl_meta(Name::Char('5'))
        );
        // AltGr supplies the character itself, even with Shift held.
        assert_eq!(text("\x1b[64;8u", AltGr::Auto), Some(Key::Char('@')));
        assert_eq!(text("\x1b[27;8;8364~", AltGr::Force), Some(Key::Char('€')));
        // Off: never text.
        assert_eq!(
            decoded("\x1b[64;7u", AltGr::Off),
            ctrl_meta(Name::Char('@'))
        );
        assert_eq!(text("\x1b[64;7u", AltGr::Off), None);
        // Ctrl+Alt+A that is not text moves to the line start, as Ctrl+A does
        // (key-decoding-120x40.json, the altgr-a cases).
        assert_eq!(text("\x1b[97;7u", AltGr::Auto), Some(Key::CtrlA));
        // Super, or a missing meta, is never AltGr text.
        assert_eq!(text("\x1b[64;15u", AltGr::Force), None);
        assert_eq!(
            decoded("\x1b[64;5u", AltGr::Force),
            named(Name::Char('@'), "ctrl")
        );
        // A space (32) is not a printable code for AltGr.
        assert_eq!(decoded("\x1b[32;7u", AltGr::Force), ctrl_meta(Name::Space));
    }

    #[test]
    fn an_encoded_interrupt_is_an_interrupt_everywhere_the_byte_is() {
        for interrupt in ["\x03", "\x1b[99;5u", "\x1b[27;5;99~", "\x1b[67;5u"] {
            assert!(is_interrupt(interrupt), "{interrupt:?}");
            assert!(
                Parser::interrupts(&format!("a{interrupt}b")),
                "{interrupt:?}"
            );
            // An interrupt breaks a held key sequence, and the sequence is not typed.
            let mut parser = Parser::default();
            assert!(parser.push("\x1b[1;").is_empty());
            assert_eq!(
                parser.push_waiting(&format!("{interrupt}x"), Instant::now()),
                [Input::Key(Key::CtrlC), Input::Key(Key::Char('x'))],
                "{interrupt:?}"
            );
            // Inside a paste it is literal text.
            let mut parser = Parser::default();
            parser.push("\x1b[200~a");
            assert!(parser
                .push_waiting(&format!("{interrupt}b"), Instant::now())
                .is_empty());
            assert_eq!(
                parser.push("\x1b[201~"),
                [Input::Paste(format!("a{interrupt}b"))]
            );
        }
        for other in [
            "\x1b[99;5:3u",
            "\x1b[100;5u",
            "\x1b[99;5ux",
            "c",
            "\x1b[27u",
        ] {
            assert!(!is_interrupt(other), "{other:?}");
        }
        assert!(!Parser::interrupts("a\x1b[99;3ub"));
        // A sequence that is still open when the next one starts does not swallow it.
        let mut parser = Parser::default();
        assert!(parser.push("\x1b[1;").is_empty());
        assert!(parser.push("\x1b[99;5u").contains(&Input::Key(Key::CtrlC)));
        // The question's quiet time knows the encoded Esc as an Escape.
        assert!(Parser::starts_escape("\x1b[27u"));
    }

    #[test]
    fn an_incomplete_sequence_flushes_as_escape_then_its_text() {
        let mut parser = Parser::default();
        assert!(parser.push("\x1b[").is_empty());
        assert_eq!(
            parser.flush(),
            [Input::Key(Key::Esc), Input::Key(Key::Char('['))]
        );
        assert_eq!(
            keys("\x1b\x1b[A"),
            [Input::Key(Key::Esc), Input::Key(Key::Up)]
        );
    }
}
