//! The terminal modes a background Session has set, read from its console's output, so that a
//! Client that attaches later sets them on its own terminal and resets them when it leaves
//! (fixtures/background/attach-120x40.json, `modeResend` and `launches[0].steps[5].output`).

/// The DEC private modes a Client sets for the Session and resets when it leaves: the input
/// modes, which change what the Client's terminal reports. The console's own win32-input mode
/// (9001), the cursor (25), the alternate buffer (1049) and synchronized output (2026) are not
/// among them.
const TRACKED: [u16; 9] = [1000, 1002, 1003, 1004, 1005, 1006, 1015, 2004, 2031];
/// The alternate buffer's modes.
const ALTERNATE: [u16; 3] = [47, 1047, 1049];
/// The longest escape sequence kept while its end has not arrived.
const PENDING: usize = 4096;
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
    /// Whether anything but escape sequences, spaces and controls has been written.
    printed: bool,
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
        self.printed |= bytes.iter().any(|&byte| byte > b' ' && byte != 0x7f);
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

    /// Whether the output read so far printed anything.
    pub fn printed(&self) -> bool {
        self.printed
    }

    /// Reads another console's output from here on: what is printed counts anew.
    pub fn next_console(&mut self) {
        self.pending.clear();
        self.printed = false;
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
    /// synchronized output off, the set modes reset in reverse order but focus reporting, the
    /// kitty flags popped, the cursor shown where it is, the main buffer, and modifyOtherKeys reset.
    pub fn leave(&self) -> String {
        let mut text = "\x1b[?2026l".to_owned();
        for mode in self.set.iter().rev().filter(|mode| **mode != 1004) {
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

    /// `launches[0].steps[5].output`: the modes reset in reverse order but focus reporting,
    /// before the alternate buffer is left.
    #[test]
    fn leaving_resets_the_modes_in_reverse_but_focus() {
        let mut modes = Modes::default();
        modes.feed(START.as_bytes());
        assert_eq!(
            modes.leave(),
            "\x1b[?2026l\x1b[?1006l\x1b[?1003l\x1b[?1002l\x1b[?1000l\x1b[?2031l\x1b[?2004l\x1b[<u\x1b[?25h\x1b[?1049l\x1b[>4m"
        );
    }

    /// Only what a Session writes besides escape sequences, spaces and controls counts as
    /// printed, also when a sequence is cut between two reads.
    #[test]
    fn only_text_between_sequences_counts_as_printed() {
        let mut modes = Modes::default();
        for chunk in [
            START.as_bytes(),
            b"\r\n \x07",
            b"\x1b[2",
            b"J\x1b]0;a",
            b"b\x07",
        ] {
            modes.feed(chunk);
            assert!(!modes.printed(), "{chunk:?}");
        }
        modes.feed(b"\x1b[31mE\x1b[0m");
        assert!(modes.printed());
        // Another console's output: a sequence the earlier one cut short is not glued to it.
        modes.feed(b"\x1b]0;cut");
        modes.next_console();
        assert!(!modes.printed());
        modes.feed(b"\x1b]2;next\x07");
        assert!(modes.enter(true).ends_with("\x1b]0;next\x07"), "{modes:?}");
        assert!(!modes.printed());
        modes.feed(b"x");
        assert!(modes.printed());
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
