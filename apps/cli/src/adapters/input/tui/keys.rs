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

// chunk-b91r404j.js, Qe: "Chord timeout - cancelling", Ue = 3000.
const CHORD_TIMEOUT: Duration = Duration::from_secs(3);

/// How long a lone ESC waits for a following character before it is the Escape key.
pub const ESCAPE_HOLD: Duration = Duration::from_millis(50);

/// A key the shell can act on. Keys it ignores are not reported.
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
    CtrlG,
    /// Ctrl+O: the detailed transcript.
    CtrlO,
    CtrlP,
    CtrlR,
    CtrlU,
    CtrlN,
    /// Ctrl+X followed by Ctrl+S.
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
    /// ESC followed by a letter, digit or Tab within the hold: Alt (meta) and that character.
    Meta(char),
    /// ESC CR within the hold.
    MetaEnter,
    /// ESC DEL within the hold.
    MetaBackspace,
}

impl Key {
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
}

const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";

/// Parses console input text as it arrives. Text that may be the start of a longer sequence is
/// kept until more text arrives or the hold ends.
#[derive(Debug, Default)]
pub struct Parser {
    pending: String,
    ctrl_x: Option<Instant>,
    paste: Option<String>,
    discarding: bool,
    expired_sequence: bool,
}

impl Parser {
    pub fn starts_escape(text: &str) -> bool {
        text == "\x1b" || matches!(next(text), Parsed::Done(_, Some(Token::Key(Key::Esc))))
    }

    /// Finish parsing the old screen's last sequence, including a possible
    /// bracketed paste, without reporting it or retaining the paste body.
    pub fn discard(&mut self) {
        self.ctrl_x = None;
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
    pub fn history_key(&mut self, text: &str, partial: bool) -> Option<Key> {
        if self.discarding || self.expired_sequence {
            *self = Self::default();
        }
        self.pending.push_str(text);
        // The general CSI parser tolerates stray controls in its parameters.
        let malformed = self
            .pending
            .strip_prefix("\x1b[")
            .is_some_and(|body| !body.bytes().all(|byte| (0x20..=0x7e).contains(&byte)));
        if !partial && !malformed {
            match next(&self.pending) {
                Parsed::Done(n, Some(Token::Key(key))) if n == self.pending.len() => {
                    self.pending.clear();
                    return Some(key);
                }
                Parsed::Incomplete => return None,
                _ => {}
            }
        }
        self.discard_history("");
        None
    }

    /// Adds `text` and returns every input it completes.
    pub fn push(&mut self, text: &str) -> Vec<Input> {
        self.push_at(text, Instant::now())
    }

    pub fn push_at(&mut self, text: &str, at: Instant) -> Vec<Input> {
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
                    // Mse in chunk-xp3vtj82.js cancels a pending chord on
                    // an unmatched second key, even another Ctrl+X.
                    let pending = self
                        .ctrl_x
                        .take()
                        .is_some_and(|start| at.saturating_duration_since(start) < CHORD_TIMEOUT);
                    let chord = ctrl_letter(&self.pending[..length]);
                    if pending && chord == Some('s') {
                        inputs.push(Input::Key(Key::SendNow));
                    } else if !pending && chord == Some('x') {
                        self.ctrl_x = Some(at);
                    }
                    self.pending.drain(..length);
                    match parsed {
                        Some(Token::Key(key)) if !self.discarding => inputs.push(Input::Key(key)),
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
    pub fn finish_prefix(&mut self, text: &str) -> usize {
        let mut used = 0;
        for byte in text.bytes() {
            let complete = match (self.pending.as_str(), byte) {
                ("\x1b", b'[' | b'O') => false,
                ("\x1b", c) if c.is_ascii_alphanumeric() => true,
                ("\x1bO", 0x40..=0x7e) => true,
                (csi, 0x20..=0x7e) if csi.starts_with("\x1b[") => byte >= 0x40,
                _ => {
                    *self = Self::default();
                    break;
                }
            };
            self.pending.push(char::from(byte));
            used += 1;
            if complete {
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
    pub fn push_waiting(&mut self, text: &str, at: Instant) -> Vec<Input> {
        let Some((start, length)) = first_interrupt(text) else {
            return self.push_at(text, at);
        };
        let mut inputs = self.push_at(&text[..start], at);
        let interrupt = &text[start..start + length];
        if self.paste.is_some() {
            self.push_at(interrupt, at);
        } else {
            *self = Self::default();
            inputs.push(Input::Key(Key::CtrlC));
        }
        inputs.extend(self.push_waiting(&text[start + length..], at));
        inputs
    }

    /// Ends the hold: a waiting ESC is the Escape key, and what followed it is read again.
    pub fn flush(&mut self) -> Vec<Input> {
        if !self.holding() {
            return Vec::new();
        }
        self.ctrl_x = None;
        self.discarding = false;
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
    Key(Key),
    PasteStart,
}

fn key(length: usize, key: Key) -> Parsed {
    Parsed::Done(length, Some(Token::Key(key)))
}

fn ignored(length: usize) -> Parsed {
    Parsed::Done(length, None)
}

/// Reads one key or sequence from the start of `text`.
fn next(text: &str) -> Parsed {
    let Some(first) = text.chars().next() else {
        return Parsed::Empty;
    };
    let one = first.len_utf8();
    match first {
        '\x1b' => escape(text),
        '\r' => key(one, Key::Enter),
        '\n' => key(one, Key::Newline),
        '\x01' => key(one, Key::CtrlA),
        '\x02' => key(one, Key::CtrlB),
        '\x03' => key(one, Key::CtrlC),
        '\x04' => key(one, Key::CtrlD),
        '\x07' => key(one, Key::CtrlG),
        '\x0f' => key(one, Key::CtrlO),
        '\x10' => key(one, Key::CtrlP),
        '\x12' => key(one, Key::CtrlR),
        '\x15' => key(one, Key::CtrlU),
        '\x0e' => key(one, Key::CtrlN),
        '\x7f' | '\x08' => key(one, Key::Backspace),
        '\t' => key(one, Key::Tab),
        c if c.is_control() => ignored(one),
        c => key(one, Key::Char(c)),
    }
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
            Some(final_char) => {
                let length = 2 + final_char.len_utf8();
                match cursor_key(final_char, 1) {
                    Some(found) => key(length, found),
                    None => ignored(length),
                }
            }
        },
        '\r' => key(2, Key::MetaEnter),
        '\x7f' => key(2, Key::MetaBackspace),
        c if c.is_ascii_alphanumeric() || c == '\t' => key(2, Key::Meta(c)),
        // Any other character, ESC included, ends the hold at once: Escape, then that character.
        _ => key(1, Key::Esc),
    }
}

/// Reads a control sequence `ESC [ params final`.
fn csi(text: &str) -> Parsed {
    let body = &text[2..];
    let Some(end) = body.find(|c: char| ('\x40'..='\x7e').contains(&c)) else {
        // Parameters and intermediates only: wait, unless something else interrupts them.
        return match body.find(|c: char| !('\x20'..='\x3f').contains(&c)) {
            Some(_) => key(1, Key::Esc),
            None => Parsed::Incomplete,
        };
    };
    // The ESC of the next sequence ends one left open: drop the open one, so that its final
    // byte is not taken from the next sequence, which is read on its own.
    if let Some(next) = body[..end].find('\x1b') {
        return ignored(2 + next);
    }
    let params = &body[..end];
    let final_char = body[end..].chars().next().unwrap_or_default();
    let length = 2 + end + final_char.len_utf8();
    if format!("\x1b[{params}{final_char}") == PASTE_START {
        return Parsed::Done(length, Some(Token::PasteStart));
    }
    if let Some(report) = params.strip_prefix('<') {
        let mut fields = report.split(';').map(str::parse::<u32>);
        if let ('M', Some(Ok(button)), Some(Ok(_)), Some(Ok(_)), None) = (
            final_char,
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) {
            // Ignore Shift, Alt and Ctrl, but keep motion and horizontal wheel bits.
            match button & !28 {
                64 => return key(length, Key::WheelUp),
                65 => return key(length, Key::WheelDown),
                _ => {}
            }
        }
        return ignored(length);
    }
    if final_char == 'u' || (final_char == '~' && params.starts_with("27;")) {
        // The kitty keyboard encoding and modifyOtherKeys, which the shell asks the terminal for.
        return match encoded(params, final_char, AltGr::current)
            .and_then(|(found, shifted)| found.key(shifted))
        {
            Some(found) => key(length, found),
            None => ignored(length),
        };
    }
    let numbers: Vec<u32> = params
        .split(';')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    let modifier = numbers.get(1).copied().unwrap_or(1);
    let found = match (final_char, numbers.first().copied().unwrap_or(0)) {
        ('~', 3) => Some(Key::Delete),
        ('~', 1 | 7) => Some(Key::Home),
        ('~', 4 | 8) => Some(Key::End),
        ('~', 5) => Some(Key::PageUp),
        ('~', 6) => Some(Key::PageDown),
        ('Z', _) => Some(Key::BackTab),
        _ => cursor_key(final_char, modifier),
    };
    match found {
        Some(found) => key(length, found),
        None => ignored(length),
    }
}

/// The cursor keys, with the xterm modifier parameter (1 for none, 5 for Ctrl).
fn cursor_key(final_char: char, modifier: u32) -> Option<Key> {
    let ctrl = modifier == 5;
    Some(match final_char {
        'A' => Key::Up,
        'B' => Key::Down,
        'C' => Key::Right,
        'D' => Key::Left,
        'H' if ctrl => Key::CtrlHome,
        'F' if ctrl => Key::CtrlEnd,
        'H' => Key::Home,
        'F' => Key::End,
        _ => return None,
    })
}

/// A key of the kitty keyboard encoding or the modifyOtherKeys encoding, with the name and the
/// modifiers the reference gives it.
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

impl Decoded {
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
        if super_key {
            return None;
        }
        Some(match (ctrl, meta, shift, name) {
            (false, false, false, Name::Char(c)) => Key::Char(c),
            (false, false, false, Name::Space) => Key::Char(' '),
            (false, false, false, Name::Return) => Key::Enter,
            (false, false, false, Name::Escape) => Key::Esc,
            (false, false, false, Name::Tab) => Key::Tab,
            (false, false, false, Name::Backspace) => Key::Backspace,
            (false, false, false, Name::Delete) => Key::Delete,
            (false, false, false, Name::Up) => Key::Up,
            (false, false, false, Name::Down) => Key::Down,
            (false, false, false, Name::Left) => Key::Left,
            (false, false, false, Name::Right) => Key::Right,
            (false, false, false, Name::Home) => Key::Home,
            (false, false, false, Name::End) => Key::End,
            (false, false, false, Name::PageUp) => Key::PageUp,
            (false, false, false, Name::PageDown) => Key::PageDown,
            (false, false, true, Name::Tab) => Key::BackTab,
            (false, false, true, Name::Return) => Key::Newline,
            (false, false, true, Name::Char(c)) => Key::Char(shifted.or_else(|| upper(c))?),
            (false, true, false, Name::Char(c)) if c.is_ascii_alphanumeric() => Key::Meta(c),
            (false, true, false, Name::Tab) => Key::Meta('\t'),
            (false, true, false, Name::Return) => Key::MetaEnter,
            (false, true, false, Name::Backspace) => Key::MetaBackspace,
            (true, false, false, Name::Return) => Key::Enter,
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
        'g' => Key::CtrlG,
        'j' => Key::Newline,
        'n' => Key::CtrlN,
        'o' => Key::CtrlO,
        'p' => Key::CtrlP,
        'r' => Key::CtrlR,
        'u' => Key::CtrlU,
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
        let value = var("RYUZI_ALTGR_AS_TEXT").map(|value| value.trim().to_lowercase());
        match value.as_deref() {
            Some("1" | "true" | "yes" | "on") => Self::Force,
            Some("0" | "false" | "no" | "off") => Self::Off,
            _ if var("WT_SESSION").is_some_and(|session| !session.is_empty()) => Self::Auto,
            _ => Self::Off,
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
    // chunk-ajg1nr7c.js F: the modifier parameter is one more than its bits.
    let bits = modifiers.wrapping_sub(1);
    let (shift, meta, ctrl, super_key) =
        (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0);
    if ctrl && meta && !super_key && altgr().text(code) {
        let key = Decoded {
            name: Name::Char(char::from_u32(code)?),
            ctrl: false,
            meta: false,
            shift,
            super_key: false,
        };
        return Some((key, None));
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
        Parsed::Done(length, Some(Token::Key(Key::CtrlC))) => Some(length),
        _ => None,
    }
}

/// Where the first Ctrl+C in `text` starts, and its length.
fn first_interrupt(text: &str) -> Option<(usize, usize)> {
    text.char_indices()
        .filter(|&(_, c)| c == '\x03' || c == '\x1b')
        .find_map(|(start, _)| Some((start, interrupt_length(&text[start..])?)))
}

/// The letter of Ctrl and a letter, as a control byte or encoded, for the Ctrl+X Ctrl+S chord.
fn ctrl_letter(sequence: &str) -> Option<char> {
    match sequence {
        "\x13" => return Some('s'),
        "\x18" => return Some('x'),
        _ => {}
    }
    let body = sequence.strip_prefix("\x1b[")?;
    let final_char = body.chars().last()?;
    let params = &body[..body.len() - final_char.len_utf8()];
    let (key, _) = encoded(params, final_char, AltGr::current)?;
    match key {
        Decoded {
            name: Name::Char(c),
            ctrl: true,
            meta: false,
            shift: false,
            super_key: false,
        } => Some(c),
        _ => None,
    }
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

    #[test]
    fn waiting_chord_clears_on_escape_or_timeout() {
        let mut parser = Parser::default();
        assert_eq!(parser.push("\x18\x13"), [Input::Key(Key::SendNow)]);
        assert!(parser.push("\x18\x18\x13").is_empty());
        assert_eq!(parser.push("\x18x\x13"), [Input::Key(Key::Char('x'))]);
        parser.push("\x18\x1b");
        assert_eq!(parser.flush(), [Input::Key(Key::Esc)]);
        assert!(parser.push("\x13").is_empty());
        let start = Instant::now();
        parser.push_at("\x18", start);
        assert!(parser
            .push_at("\x13", start + Duration::from_secs(3))
            .is_empty());
    }

    fn keys(text: &str) -> Vec<Input> {
        Parser::default().push(text)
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
            ("\x1b[13;2u", Key::Newline),
            ("\x1bOA", Key::Up),
            ("\x1bb", Key::Meta('b')),
        ];
        for (text, expected) in sequences {
            assert_eq!(keys(text), [Input::Key(expected)], "{text:?}");
        }
        assert!(keys("\x1b[I\x1b[O\x1b[<35;10;5M\x1b[<0;2;3M\x1b[<0;2;3m").is_empty());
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
            ("\x1b[109;5u", Key::Enter),
            ("\x1b[105;5u", Key::Tab),
            ("\x1b[104;5u", Key::Backspace),
            ("\x1b[98;3u", Key::Meta('b')),
            ("\x1b[97:65:97;2u", Key::Char('A')),
            ("\x1b[97u", Key::Char('a')),
        ];
        for (sequence, expected) in cases {
            assert_eq!(keys(sequence), [Input::Key(expected)], "{sequence:?}");
        }
        for sequence in [
            "\x1b[107;9u",
            "\x1b[27;1:1u",
            "\x1b[99;5:3u",
            "\x1b[27;1:2u",
        ] {
            assert!(keys(sequence).is_empty(), "{sequence:?}");
        }
        // Ctrl+X Ctrl+S in the kitty encoding is the send-now chord.
        assert_eq!(keys("\x1b[120;5u\x1b[115;5u"), [Input::Key(Key::SendNow)]);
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
