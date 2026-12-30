//! The console the shell runs in: virtual-terminal key input read on a thread of its own, the
//! modes the shell sets while it runs, and their restoration. The mode sequences are written as
//! the comparator writes them (fixtures/terminal/first-run-120x40.json, exit-paths.json); the
//! console input mode follows fixtures/terminal/console-mode-interactive-80x24.json: 0x0208 while
//! the shell runs, then 0x0007, then the mode it started with.

mod mode;
mod notify;
mod progress;
mod reader;
mod reading;

use std::io::{self, Write};
use std::time::{Duration, Instant};

use super::view::COMMAND;

use notify::Notifier;
use progress::Progress;
#[cfg(test)]
pub(super) use reading::scripted;
pub use reading::{Console, Event};

/// Crossterm reads a cursor report from the same input as the Unix key reader.
/// Exclude that reader until the terminal has answered the query.
pub(super) struct CursorQuery(std::sync::Arc<std::sync::Mutex<reading::Reader>>);

impl CursorQuery {
    pub(super) fn for_console(console: &Console) -> Option<Self> {
        cfg!(unix).then(|| Self(console.reader.clone()))
    }

    pub(super) fn lock(&self) -> impl Drop + '_ {
        self.0.lock().unwrap()
    }
}

/// Bracketed paste, 2031, focus reporting, kitty keyboard flags 5 and modifyOtherKeys 2.
const SHELL_MODES: &str = "\x1b[?2004h\x1b[?2031h\x1b[?1004h\x1b[<u\x1b[>5u\x1b[>4;2m";
/// The modes written again before a key read long after the previous one.
const RESUMED_MODES: &str = "\x1b[?2004h\x1b[<u\x1b[>5u\x1b[>4;2m";
/// Reset pixel mouse coordinates even if never enabled (console-mode-classic-80x24.json and
/// kept-classic-frame-after-tui.json). The recordings lack 1004: the console host takes its reset
/// and passes none on. Left set, the next program reads the focus reports as keys.
const RESET_SHELL_MODES: &str = "\x1b[>4m\x1b[<u\x1b[?1004l\x1b[?2031l\x1b[?2004l\x1b[?1016l";
const MOUSE: &str = "\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h";
/// The wheel's modes only: presses and releases without motion, in the SGR encoding.
const SCROLL_MOUSE: &str = "\x1b[?1000h\x1b[?1006h";
const RESET_MOUSE: &str = "\x1b[?1006l\x1b[?1003l\x1b[?1002l\x1b[?1000l";
/// A key read longer than this after the previous read is preceded by `RESUMED_MODES`.
const RESUME_AFTER: Duration = Duration::from_secs(5);
const PASTE_IDLE: Duration = Duration::from_secs(1);
const HISTORY_QUIET: Duration = Duration::from_millis(300);
/// Leaves one blank row below the cursor, scrolling the screen when the cursor is on its last row.
pub const SPARE_ROW: &str = "\n\x1b[A";

pub fn write(text: &str) -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    stdout.write_all(text.as_bytes())?;
    stdout.flush()
}

/// How much mouse reporting the fullscreen renderer asks for: every report, the wheel's only, or
/// none. A defined `RYUZI_DISABLE_MOUSE` turns it off when true and leaves it all on otherwise,
/// before `RYUZI_DISABLE_MOUSE_CLICKS` is read, which leaves the wheel's when true
/// (chunk-2h7h8xbz.js `aF`, fixtures/terminal/mouse-selection-120x40.json).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseMode {
    Full,
    Scroll,
    Off,
}

pub fn mouse_mode() -> MouseMode {
    let truthy = crate::adapters::input::debug::truthy;
    if let Ok(value) = std::env::var("RYUZI_DISABLE_MOUSE") {
        return if truthy(Some(value)) {
            MouseMode::Off
        } else {
            MouseMode::Full
        };
    }
    if truthy(std::env::var("RYUZI_DISABLE_MOUSE_CLICKS").ok()) {
        MouseMode::Scroll
    } else {
        MouseMode::Full
    }
}

/// Whether the shell runs in VS Code's terminal, as `TERM_PROGRAM` names it. That terminal
/// has its own right-click paste (chunk-wpqpmtpn.js `iW`).
pub fn in_vscode() -> bool {
    std::env::var("TERM_PROGRAM").is_ok_and(|program| program == "vscode")
}

/// The modes [`mouse_mode`] sets.
fn mouse() -> &'static str {
    match mouse_mode() {
        MouseMode::Full => MOUSE,
        MouseMode::Scroll => SCROLL_MOUSE,
        MouseMode::Off => "",
    }
}

/// Ryuzi's title glyph, the corner block of the header logo (`view::LOGO`), written where the
/// comparator writes ✳ (ADR 0082).
const TITLE_GLYPH: char = '▜';
/// The title frames of a running Turn, written in turn every [`TITLE_FRAME`] as the comparator
/// writes them (fixtures/terminal/title-and-progress-120x40.json).
const TITLE_FRAMES: [char; 2] = ['◐', '◑'];
const TITLE_FRAME: Duration = Duration::from_millis(960);
/// The comparator marks the title 82-94 ms after the composer's first frame, which carries its
/// product name until then (fixtures/terminal/title-and-progress-120x40.json, launchTitles).
const FIRST_TITLE: Duration = Duration::from_millis(80);

/// Whether Ryuzi writes the terminal title: `RYUZI_DISABLE_TERMINAL_TITLE` turns off every title
/// write, the clearing one at exit included.
pub fn title_enabled() -> bool {
    !crate::adapters::input::debug::truthy(std::env::var("RYUZI_DISABLE_TERMINAL_TITLE").ok())
}

/// The sequence that sets the terminal title to `title`, or nothing when titles are off.
pub fn title(title: &str) -> String {
    if title_enabled() {
        format!("\x1b]0;{title}\x07")
    } else {
        String::new()
    }
}

/// The marked title the shell shows.
#[derive(Default)]
struct Title {
    shown: Option<String>,
    /// When the composer's first frame was drawn, until the first marked title follows it.
    first_frame: Option<Instant>,
    /// When the Turn's frames started, or started again after a permission prompt's Yes.
    animated: Option<Instant>,
}

impl Title {
    /// The title to write at `now` for the Session's `name`, if it changed; see
    /// [`Status::update`].
    fn update(&mut self, name: &str, busy: bool, asking: bool, now: Instant) -> Option<String> {
        if self.shown.is_none() && now < *self.first_frame.get_or_insert(now) + FIRST_TITLE {
            return None;
        }
        if !busy || asking {
            self.animated = None;
        }
        let mark = if busy && !asking {
            let since = *self.animated.get_or_insert(now);
            let frame = now.duration_since(since).as_millis() / TITLE_FRAME.as_millis();
            TITLE_FRAMES[frame as usize % TITLE_FRAMES.len()]
        } else {
            TITLE_GLYPH
        };
        let wanted = format!("{mark} {}", name.replace(char::is_control, ""));
        if self.shown.as_ref() == Some(&wanted) {
            return None;
        }
        self.shown = Some(wanted.clone());
        Some(wanted)
    }

    /// When the first marked title is due, until it is written.
    fn deadline(&self) -> Option<Instant> {
        let first_frame = self.first_frame.filter(|_| self.shown.is_none());
        first_frame.map(|drawn| drawn + FIRST_TITLE)
    }
}

/// The title, the progress state and the notifications the shell writes while it runs.
pub struct Status {
    title: Title,
    progress: Progress,
    notifier: Notifier,
}

impl Status {
    /// Writes the launch's progress clear; `progress_bar` is `terminalProgressBarEnabled`. The
    /// notifications follow the settings of `workspace`.
    pub fn start(progress_bar: bool, workspace: &std::path::Path) -> io::Result<Status> {
        Ok(Status {
            title: Title::default(),
            progress: Progress::start(progress_bar)?,
            notifier: Notifier::start(workspace),
        })
    }

    /// Writes the progress state of a Turn that is `busy` and the title `name`, where they
    /// changed. The title is marked with Ryuzi's glyph, or with the Turn's frame while it runs and
    /// is not `asking`. The recorded Bash permission prompt showed the idle title and restarted
    /// the frames from the first one after Yes. We apply this to permission prompts generally.
    /// AskUserQuestion and plan dialogs were not measured and keep the animation.
    /// The first marked title follows the composer's first frame by [`FIRST_TITLE`].
    /// The notification due at `now` is written first. Its time counts from when the prompt is
    /// `in_view`, which it is not while it waits for the draft.
    pub fn update(
        &mut self,
        name: &str,
        busy: bool,
        asking: bool,
        in_view: bool,
        now: Instant,
    ) -> io::Result<()> {
        let notification = self.notifier.update(busy, in_view, now);
        if !notification.is_empty() {
            write(&notification)?;
        }
        self.progress.update(busy, now)?;
        match self.title.update(name, busy, asking, now) {
            Some(wanted) => write(&title(&wanted)),
            None => Ok(()),
        }
    }

    /// When the first marked title is due, until it is written, or a notification.
    pub fn deadline(&self) -> Option<Instant> {
        let title = self.title.deadline().into_iter();
        title.chain(self.notifier.deadline()).min()
    }
}

/// Names the console after Ryuzi's command, as the comparator names its own before it checks an
/// accepted command line; a launch refused before the shell opens leaves the name
/// (fixtures/sessions/resume-picker-and-continue-120x40.json, launch 8). For stdout on a
/// terminal only.
pub fn name_console() {
    #[cfg(windows)]
    crossterm::ansi_support::supports_ansi();
    let _ = write(&title(COMMAND));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// title-and-progress-120x40.json: the first marked title 80 ms after the first frame, the
    /// Turn's two frames in turn, each for 960 ms, and the idle title at its end. A permission
    /// prompt shows the idle title, and the frames start again after it. A shell that draws late
    /// shows the frame of that time.
    #[test]
    fn the_title_frames_alternate_every_960_ms() {
        let mut title = Title::default();
        let start = Instant::now();
        let mut at = |ms: u64, busy: bool, asking: bool| {
            title.update("ryuzi", busy, asking, start + Duration::from_millis(ms))
        };
        assert_eq!(at(0, false, false), None);
        assert_eq!(at(79, false, false), None);
        assert_eq!(at(80, false, false).as_deref(), Some("▜ ryuzi"));
        assert_eq!(at(1_000, true, false).as_deref(), Some("◐ ryuzi"));
        for (changes, frame) in [(1_960, "◑ ryuzi"), (2_920, "◐ ryuzi"), (3_880, "◑ ryuzi")] {
            assert_eq!(at(changes - 1, true, false), None, "{changes}");
            assert_eq!(at(changes, true, false).as_deref(), Some(frame));
        }
        assert_eq!(at(4_000, true, true).as_deref(), Some("▜ ryuzi"));
        assert_eq!(at(9_000, true, false).as_deref(), Some("◐ ryuzi"));
        // Two frames late: the first one again.
        assert_eq!(at(9_000 + 2 * 960, true, false), None);
        assert_eq!(at(9_000 + 3 * 960, true, false).as_deref(), Some("◑ ryuzi"));
        assert_eq!(at(12_000, false, false).as_deref(), Some("▜ ryuzi"));
        assert_eq!(at(20_000, false, false), None);
    }

    #[test]
    fn the_first_title_is_due_until_it_is_written() {
        let mut title = Title::default();
        let start = Instant::now();
        assert_eq!(title.deadline(), None);
        title.update("ryuzi", false, false, start);
        assert_eq!(title.deadline(), Some(start + FIRST_TITLE));
        title.update("ryuzi", false, false, start + FIRST_TITLE);
        assert_eq!(title.deadline(), None);
    }
}
