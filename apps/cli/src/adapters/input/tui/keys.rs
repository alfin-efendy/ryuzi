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
    /// Ctrl+E: edit the highlighted custom theme in the theme picker.
    CtrlE,
    CtrlG,
    /// Ctrl+O: the detailed transcript.
    CtrlO,
    CtrlP,
    CtrlR,
    /// Ctrl+T: turn syntax highlighting over in the theme picker.
    CtrlT,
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
                    if pending && self.pending.starts_with('\x13') {
                        inputs.push(Input::Key(Key::SendNow));
                    } else if !pending && self.pending.starts_with('\x18') {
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

    /// An interrupt breaks a held key sequence, but is literal inside a paste.
    pub fn push_waiting(&mut self, text: &str, at: Instant) -> Vec<Input> {
        let mut parts = text.split('\x03');
        let mut inputs = self.push_at(parts.next().unwrap(), at);
        for rest in parts {
            if self.paste.is_some() {
                self.push_at("\x03", at);
            } else {
                *self = Self::default();
                inputs.push(Input::Key(Key::CtrlC));
            }
            inputs.extend(self.push_at(rest, at));
        }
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
        '\x05' => key(one, Key::CtrlE),
        '\x07' => key(one, Key::CtrlG),
        '\x0f' => key(one, Key::CtrlO),
        '\x10' => key(one, Key::CtrlP),
        '\x12' => key(one, Key::CtrlR),
        '\x14' => key(one, Key::CtrlT),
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
        // The kitty keyboard protocol's Shift+Enter.
        ('u', 13) if modifier == 2 => Some(Key::Newline),
        ('u', 13) => Some(Key::Enter),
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
