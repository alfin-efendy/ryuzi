//! The terminal modes a background Session has set, read from its console's output, so that a
//! Client that attaches later sets them on its own terminal and resets them when it leaves
//! (fixtures/background/attach-120x40.json, `modeResend` and `launches[0].steps[5].output`).

use std::sync::LazyLock;

use regex::Regex;

use crate::domain::secret;

/// The DEC private modes a Client sets for the Session and resets when it leaves: the input
/// modes, which change what the Client's terminal reports. The console's own win32-input mode
/// (9001), the cursor (25), the alternate buffer (1049) and synchronized output (2026) are not
/// among them.
const TRACKED: [u16; 9] = [1000, 1002, 1003, 1004, 1005, 1006, 1015, 2004, 2031];
/// The alternate buffer's modes.
const ALTERNATE: [u16; 3] = [47, 1047, 1049];
/// The longest escape sequence kept while its end has not arrived.
const PENDING: usize = 4096;
/// How many characters of what a console printed are told (chunk-dmyq58fg.js `we`), and how many
/// bytes are kept for them: enough that a secret cut at their start is never told.
const TOLD: usize = 200;
const KEPT: usize = 4096;
/// The keyboard protocol a Client asks for with the modes (chunk-yw9syv6a.js `ze`): the kitty
/// flags popped and pushed again as 5, and modifyOtherKeys 2.
const KEYBOARD: &str = "\x1b[<u\x1b[>5u\x1b[>4;2m";

/// The modes the output read so far has set.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Modes {
    /// The tracked modes that are set, in the order they were first set.
    set: Vec<u16>,
    alternate: bool,
    cursor_hidden: bool,
    title: Option<String>,
    /// An escape sequence whose end has not arrived yet.
    pending: Vec<u8>,
    /// The end of what was written besides escape sequences, its spaces and controls one space.
    printed: Vec<u8>,
}

impl Modes {
    /// Reads `bytes` of the console's output.
    pub fn feed(&mut self, bytes: &[u8]) {
        let mut input = std::mem::take(&mut self.pending);
        input.extend_from_slice(bytes);
        let mut at = 0;
        while let Some(found) = input[at..].iter().position(|&byte| byte == 0x1b) {
            let start = at + found;
            self.text(&input[at..start]);
            match sequence(&input[start..]) {
                Some((length, sequence)) => {
                    self.apply(sequence);
                    at = start + length;
                }
                None => {
                    if input.len() - start <= PENDING {
                        self.pending = input[start..].to_vec();
                    }
                    return;
                }
            }
        }
        self.text(&input[at..]);
    }

    fn text(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            match byte > b' ' && byte != 0x7f {
                true => self.printed.push(byte),
                false if self.printed.last().is_some_and(|last| *last != b' ') => {
                    self.printed.push(b' ')
                }
                false => {}
            }
        }
        let excess = self.printed.len().saturating_sub(KEPT);
        self.printed.drain(..excess);
    }

    fn apply(&mut self, sequence: Sequence) {
        match sequence {
            Sequence::Private(modes, set) => {
                for mode in modes {
                    match mode {
                        25 => self.cursor_hidden = !set,
                        mode if ALTERNATE.contains(&mode) => self.alternate = set,
                        // A mode set again keeps its place; one reset and set again comes last.
                        mode if TRACKED.contains(&mode) => match set {
                            true if !self.set.contains(&mode) => self.set.push(mode),
                            true => {}
                            false => self.set.retain(|kept| *kept != mode),
                        },
                        _ => {}
                    }
                }
            }
            Sequence::Title(title) => self.title = Some(title),
            Sequence::Other => {}
        }
    }

    /// The end of what the output read so far printed, if anything, after an ellipsis when there
    /// was more (chunk-dmyq58fg.js `preInitErrorTail`). It is written to the job and the log, so
    /// secrets are masked, with the end of a key that the environment key's question shows
    /// (ADR 0010).
    pub fn printed(&self) -> Option<String> {
        static SHOWN_KEY: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"(_API_KEY: ?)\S+").unwrap());
        let text = String::from_utf8_lossy(&self.printed);
        let text = secret::masked(&SHOWN_KEY.replace_all(&text, "${1}<token>"));
        let text = text.trim();
        match text.chars().count().saturating_sub(TOLD) {
            0 => (!text.is_empty()).then(|| text.to_owned()),
            more => Some(format!("…{}", text.chars().skip(more).collect::<String>())),
        }
    }

    /// Reads another console's output from here on: what is printed counts anew.
    pub fn next_console(&mut self) {
        self.pending.clear();
        self.printed.clear();
    }

    /// The tracked modes that are set, in the order they were first set.
    #[cfg(test)]
    fn set(&self) -> &[u16] {
        &self.set
    }

    /// The modes as a Client writes them again (chunk-yw9syv6a.js `or`): the keyboard protocol,
    /// then each set mode, when focus reporting is among them.
    pub fn resend(&self) -> Option<String> {
        self.set.contains(&1004).then(|| {
            let mut text = KEYBOARD.to_owned();
            for mode in &self.set {
                text += &format!("\x1b[?{mode}h");
            }
            text
        })
    }

    /// What a Client writes when it attaches: the alternate buffer, which it draws the Session's
    /// screen in whatever buffer the Session uses, so that what the Session writes first never
    /// reaches the Client's main screen (attach-120x40.json `launches[2]`), then the Session's
    /// modes, its cursor and, when requested, its title.
    pub fn enter(&self, replay_title: bool) -> String {
        let mut text = "\x1b[?1049h".to_owned();
        text += &self.resend().unwrap_or_else(|| {
            (self.set.iter())
                .map(|mode| format!("\x1b[?{mode}h"))
                .collect()
        });
        if self.cursor_hidden {
            text += "\x1b[?25l";
        }
        if let Some(title) = self.title.as_ref().filter(|_| replay_title) {
            text += &format!("\x1b]0;{title}\x07");
        }
        text
    }

    /// What a Client writes when it leaves (attach-120x40.json `launches[0].steps[5].output`):
    /// synchronized output off, every set mode reset in reverse order, the kitty flags popped, the
    /// cursor shown where it is, the main buffer, and modifyOtherKeys reset. Focus reporting is
    /// reset with the rest (chunk-yw9syv6a.js: `snapshot().map(Bwe).reverse()`), so that the next
    /// program does not read `ESC[I` and `ESC[O` as keys. The recording lacks `ESC[?1004l` because
    /// the console host keeps focus reporting for itself and writes its own reset when it closes
    /// (`afterClientExit`).
    pub fn leave(&self) -> String {
        let mut text = "\x1b[?2026l".to_owned();
        for mode in self.set.iter().rev() {
            text += &format!("\x1b[?{mode}l");
        }
        text += "\x1b[<u\x1b[?25h";
        if self.alternate {
            text += "\x1b[?1049l";
        }
        text + "\x1b[>4m"
    }
}

/// An escape sequence the tracker reads.
enum Sequence {
    /// `CSI ? Pm h` or `CSI ? Pm l`: the modes, and whether they are set.
    Private(Vec<u16>, bool),
    /// OSC 0 or 2: the window title.
    Title(String),
    Other,
}

/// The escape sequence at the start of `bytes` and its length, or `None` when its end has not
/// arrived.
fn sequence(bytes: &[u8]) -> Option<(usize, Sequence)> {
    match bytes.get(1)? {
        b'[' => {
            let end = 2 + bytes[2..]
                .iter()
                .position(|byte| (0x40..=0x7e).contains(byte))?;
            let parameters = &bytes[2..end];
            let sequence = match (parameters.split_first(), bytes[end]) {
                (Some((b'?', modes)), final_byte @ (b'h' | b'l')) => {
                    let modes = String::from_utf8_lossy(modes)
                        .split(';')
                        .filter_map(|mode| mode.parse().ok())
                        .collect();
                    Sequence::Private(modes, final_byte == b'h')
                }
                _ => Sequence::Other,
            };
            Some((end + 1, sequence))
        }
        b']' => {
            let mut index = 2;
            let (end, length) = loop {
                match bytes.get(index)? {
                    0x07 => break (index, index + 1),
                    0x1b if bytes.get(index + 1)? == &b'\\' => break (index, index + 2),
                    _ => index += 1,
                }
            };
            let text = String::from_utf8_lossy(&bytes[2..end]);
            let sequence = match text.split_once(';') {
                Some(("0" | "2", title)) => Sequence::Title(title.to_owned()),
                _ => Sequence::Other,
            };
            Some((length, sequence))
        }
        _ => Some((2, Sequence::Other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The start of a Ryuzi Session's console output as its worker's pseudo-console passed it on.
    const START: &str = "\x1b[?9001h\x1b[?1004h\x1b[?2004h\x1b[?2031h\x1b[?1004h\x1b[<u\x1b[>5u\x1b[>4;2m\x1b[2J\x1b[m\x1b]0;ryuzi\x07\x1b[?25l\x1b[?1049h\x1b[2J\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h\x1b[H";

    /// attach-120x40.json `modeResend.rule`: the 72-byte block, its modes in the order the
    /// Session first set them, without the console's own win32-input mode.
    #[test]
    fn the_resent_modes_are_the_recorded_72_bytes() {
        let mut modes = Modes::default();
        modes.feed(START.as_bytes());
        assert_eq!(modes.set(), [1004, 2004, 2031, 1000, 1002, 1003, 1006]);
        let resend = modes.resend().unwrap();
        assert_eq!(resend, "\x1b[<u\x1b[>5u\x1b[>4;2m\x1b[?1004h\x1b[?2004h\x1b[?2031h\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h");
        assert_eq!(resend.len(), 72);
        assert!(modes.enter(true).starts_with("\x1b[?1049h\x1b[<u"));
        assert!(modes.enter(true).ends_with("\x1b[?25l\x1b]0;ryuzi\x07"));
    }

    /// Every set mode is reset in reverse order, focus reporting last of them, before the
    /// alternate buffer is left (chunk-yw9syv6a.js: `snapshot().map(Bwe).reverse()`). The recording
    /// (`launches[0].steps[5].output`) shows these bytes without `ESC[?1004l`: the console host
    /// keeps it for itself and writes its own at its close (`afterClientExit`).
    #[test]
    fn leaving_resets_every_mode_in_reverse_focus_reports_included() {
        let mut modes = Modes::default();
        modes.feed(START.as_bytes());
        assert_eq!(
            modes.leave(),
            "\x1b[?2026l\x1b[?1006l\x1b[?1003l\x1b[?1002l\x1b[?1000l\x1b[?2031l\x1b[?2004l\x1b[?1004l\x1b[<u\x1b[?25h\x1b[?1049l\x1b[>4m"
        );
    }

    /// Only what a Session writes besides escape sequences, spaces and controls counts as
    /// printed, also when a sequence is cut between two reads; the end of it is told on one
    /// line, its last 200 characters after an ellipsis when there was more (chunk-dmyq58fg.js
    /// `preInitErrorTail`).
    #[test]
    fn the_end_of_the_text_between_sequences_is_what_was_printed() {
        let mut modes = Modes::default();
        for chunk in [
            START.as_bytes(),
            b"\r\n \x07",
            b"\x1b[2",
            b"J\x1b]0;a",
            b"b\x07",
        ] {
            modes.feed(chunk);
            assert_eq!(modes.printed(), None, "{chunk:?}");
        }
        modes.feed(b"\x1b[31mError:\x1b[0m \r\n  no caf\xc3");
        modes.feed(b"\xa9\r\n");
        assert_eq!(modes.printed().as_deref(), Some("Error: no caf\u{e9}"));
        modes.feed("x".repeat(185).as_bytes());
        let whole = format!("Error: no caf\u{e9} {}", "x".repeat(185));
        assert_eq!(whole.chars().count(), 200);
        assert_eq!(modes.printed(), Some(whole.clone()));
        modes.feed(b"y");
        assert_eq!(modes.printed(), Some(format!("\u{2026}{}y", &whole[1..])));
        modes.feed("\u{e9}".repeat(100_000).as_bytes());
        assert_eq!(
            modes.printed(),
            Some(format!("\u{2026}{}", "\u{e9}".repeat(200)))
        );
        // What the environment key's question shows of a key, and a whole key.
        modes.feed(b" ANTHROPIC_API_KEY: sk-ant-...0123456789abcdefghij Do you want to use it?");
        modes.feed(b" OPENAI_API_KEY:\x1b[1C...wxyz\r\n sk-ant-api03-0123456789abcdefghij failed");
        let told = modes.printed().unwrap();
        assert!(
            told.ends_with(
                " ANTHROPIC_API_KEY: <token> Do you want to use it? OPENAI_API_KEY:<token> <token> failed"
            ),
            "{told}"
        );
        // Another console's output: a sequence the earlier one cut short is not glued to it.
        modes.feed(b"\x1b]0;cut");
        modes.next_console();
        assert_eq!(modes.printed(), None);
        modes.feed(b"\x1b]2;next\x07");
        assert!(modes.enter(true).ends_with("\x1b]0;next\x07"), "{modes:?}");
        assert_eq!(modes.printed(), None);
        modes.feed(b"x");
        assert_eq!(modes.printed().as_deref(), Some("x"));
    }

    /// A sequence cut between two reads is read whole, a reset mode leaves the list and comes
    /// back last, and the last title wins.
    #[test]
    fn sequences_cut_between_reads_count_once() {
        let mut modes = Modes::default();
        for chunk in START.as_bytes().chunks(3) {
            modes.feed(chunk);
        }
        assert_eq!(modes.set(), [1004, 2004, 2031, 1000, 1002, 1003, 1006]);
        modes.feed(b"\x1b[?2004l\x1b]2;\xe2\x9c\xb3 Ryuzi\x1b");
        modes.feed(b"\\\x1b[?2004h\x1b[?25h");
        assert_eq!(modes.set(), [1004, 2031, 1000, 1002, 1003, 1006, 2004]);
        assert!(modes.enter(true).ends_with("\x1b]0;✳ Ryuzi\x07"));
        assert!(!modes.enter(true).contains("\x1b[?25l"));
        modes.feed(b"\x1b[?1049l\x1b[?1004l");
        assert_eq!(modes.resend(), None);
        assert!(!modes.leave().contains("1049"));
    }
}
