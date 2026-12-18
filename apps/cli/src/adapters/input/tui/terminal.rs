//! The console the shell runs in: virtual-terminal key input read on a thread of its own, the
//! modes the shell sets while it runs, and their restoration. The mode sequences are written as
//! the comparator writes them (fixtures/terminal/first-run-120x40.json, exit-paths.json); the
//! console input mode follows fixtures/terminal/console-mode-interactive-80x24.json: 0x0208 while
//! the shell runs, then 0x0007, then the mode it started with.

mod reader;
mod reading;

use std::io::{self, Write};
use std::time::Duration;

use super::view::COMMAND;

#[cfg(test)]
pub(super) use reading::scripted;
pub use reading::{Console, Event};

/// Bracketed paste, 2031, focus reporting, kitty keyboard flags 5 and modifyOtherKeys 2.
const SHELL_MODES: &str = "\x1b[?2004h\x1b[?2031h\x1b[?1004h\x1b[<u\x1b[>5u\x1b[>4;2m";
/// The modes written again before a key read long after the previous one.
const RESUMED_MODES: &str = "\x1b[?2004h\x1b[<u\x1b[>5u\x1b[>4;2m";
/// Everything `SHELL_MODES` set except focus reporting, which the comparator leaves set too.
const RESET_SHELL_MODES: &str = "\x1b[>4m\x1b[<u\x1b[?2031l\x1b[?2004l";
const MOUSE: &str = "\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h";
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

/// Names the console after Ryuzi's command, as the comparator names its own before it checks an
/// accepted command line; a launch refused before the shell opens leaves the name
/// (fixtures/sessions/resume-picker-and-continue-120x40.json, launch 8). For stdout on a
/// terminal only.
pub fn name_console() {
    #[cfg(windows)]
    crossterm::ansi_support::supports_ansi();
    let _ = write(&format!("\x1b]0;{COMMAND}\x07"));
}

/// The console input mode.
#[cfg(windows)]
mod mode {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::io::AsRawHandle;

    /// Window input and virtual-terminal input: no processed input, line input or echo.
    const RAW: u32 = 0x0208;
    /// Processed input, line input and echo.
    const COOKED: u32 = 0x0007;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleMode(console: *mut c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(console: *mut c_void, mode: u32) -> i32;
    }

    /// The input mode the shell started with, while the shell has set another.
    pub struct Saved {
        original: u32,
        restored: bool,
    }

    impl Saved {
        #[cfg(test)]
        pub(super) fn restored() -> Self {
            Self {
                original: 0,
                restored: true,
            }
        }

        pub fn raw() -> io::Result<Saved> {
            let mut original = 0;
            // SAFETY: the handle is this process's stdin, and `original` is valid for writes.
            if unsafe { GetConsoleMode(io::stdin().as_raw_handle(), &mut original) } == 0 {
                return Err(io::Error::last_os_error());
            }
            resume_raw()?;
            Ok(Saved {
                original,
                restored: false,
            })
        }

        pub fn cooked(&self) {
            let _ = set(COOKED);
        }

        pub fn restore(&mut self) {
            if !self.restored {
                self.restored = true;
                let _ = set(self.original);
            }
        }
    }

    pub fn resume_raw() -> io::Result<()> {
        set(RAW)
    }

    fn set(mode: u32) -> io::Result<()> {
        // SAFETY: the handle is this process's stdin, a console; the mode is a plain value.
        match unsafe { SetConsoleMode(io::stdin().as_raw_handle(), mode) } {
            0 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::super::reader::decode_utf8;
        use super::super::reading::{console, Read, Received};
        use super::super::*;
        use crate::adapters::input::tui::keys::{Input, Key, ESCAPE_HOLD};
        use crate::adapters::input::tui::{
            ask_on, ask_with,
            tests::{history_shell, user},
            Answer, Boot, Dialog, Drawing, Effect, PromptFrame, Screen, Shell,
        };
        use ratatui::{
            backend::{Backend, TestBackend, WindowSize},
            buffer::Cell,
            layout::{Position, Size},
            Terminal, TerminalOptions, Viewport,
        };
        use std::time::Instant;

        fn deliver(console: &Console, text: &str) {
            let units: Vec<_> = text.encode_utf16().collect();
            let mut remaining = units.as_slice();
            let mut reader = console.reader.lock().unwrap();
            while !remaining.is_empty() {
                let (frame, count) = reader.batch(remaining.len());
                let mut batch = remaining[..count].to_vec();
                remaining = &remaining[count..];
                reader.consumed(count);
                assert!(reader::send_text(&mut batch, &console.wake, frame, 0));
            }
        }

        #[test]
        fn ctrl_b_escape_order() {
            use crate::adapters::input::tui::{tests::foreground_shell, Boot};
            use crate::adapters::output::{profile::tests::Scratch, tools};
            for (keys, moved) in [("\x02\x1b", true), ("\x1b\x02", false)] {
                let scratch = Scratch::new("bash-order");
                let mut boot = Boot::default();
                let mut console = console();
                let (mut shell, folder) = foreground_shell(&mut boot, &scratch.0);
                assert!(shell.conversation.move_drawn());
                console.progress_drawn().unwrap();
                deliver(&console, keys);
                for _ in 0..2 {
                    let Some(Event::Input(input)) = console.next(None).unwrap() else {
                        panic!("expected a key")
                    };
                    shell.tick(Instant::now());
                    shell.console_input(&console, input, Instant::now(), 120, 40);
                }
                shell.wait(|s| !s.conversation.busy());
                let rows = shell.screen().join("\n");
                assert!(rows.contains("Interrupted"), "{keys:?}: {rows}");
                assert_eq!(rows.contains("Ran 1 shell command"), moved);
                assert_eq!(rows.contains("No result recorded for 1 call"), !moved);
                assert!(!rows.contains("Started."));
                assert_eq!(tools::listed(&folder), moved);
                std::fs::write(scratch.0.join("release"), "").unwrap();
                shell.wait(|s| s.can_resume());
                assert_eq!(scratch.0.join("finished").exists(), moved);
                assert_eq!(
                    shell.screen().join("\n").contains("Background command"),
                    moved
                );
            }
        }

        #[test]
        fn waiting_buffered_chord_uses_read_times() {
            for seconds in [4, 3, 2] {
                let mut console = console();
                for (key, ago) in [("\x18", seconds), ("\x13.", 0)] {
                    let mut read = Read::new(false, false);
                    read.at -= Duration::from_secs(ago);
                    console
                        .buffered
                        .push_back(Received::Text(0, key.into(), read));
                }
                let key = if seconds < 3 {
                    Key::SendNow
                } else {
                    Key::Char('.')
                };
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(key)))
                );
            }
        }

        #[test]
        fn ctrl_b_escape_after_exit() {
            interrupt_during_move("\x02\x1b", true);
        }

        #[test]
        fn ctrl_b_escape_ctrl_b() {
            interrupt_during_move("\x02\x1b\x02", false);
        }

        fn interrupt_during_move(keys: &str, exited: bool) {
            use crate::adapters::input::tui::{tests::held_shell, Boot};
            use crate::adapters::output::{profile::tests::Scratch, tools};
            let scratch = Scratch::new(if exited { "bash-exited" } else { "bash-live" });
            let mut boot = Boot::default();
            let mut console = console();
            let (mut shell, folder, resume) = held_shell(&mut boot, &scratch.0, exited);
            assert!(shell.conversation.move_drawn());
            console.progress_drawn().unwrap();
            deliver(&console, keys);
            for _ in keys.chars() {
                let Some(Event::Input(input)) = console.next(None).unwrap() else {
                    panic!("expected a key")
                };
                shell.console_input(&console, input, Instant::now(), 120, 40);
            }
            resume.send(()).unwrap();
            shell.wait(|s| !s.conversation.busy());
            let rows = shell.screen().join("\n");
            assert!(rows.contains("Interrupted"), "{rows}");
            assert!(rows.contains("Ran 1 shell command"), "{rows}");
            assert!(!rows.contains("Started."));
            assert_eq!(tools::listed(&folder), !exited);
            if !exited {
                std::fs::write(scratch.0.join("release"), "").unwrap();
                shell.wait(|s| s.can_resume());
                assert!(scratch.0.join("finished").exists());
            }
        }

        #[test]
        fn ctrl_b_needs_a_drawn_hint() {
            use crate::adapters::input::tui::{tests::foreground_shell, Boot};
            use crate::adapters::output::{profile::tests::Scratch, tools};
            let scratch = Scratch::new("bash-before-draw");
            let mut boot = Boot::default();
            let mut console = console();
            let (mut shell, folder) = foreground_shell(&mut boot, &scratch.0);
            // The progress threshold has passed, but no frame was published.
            shell.console_input(&console, Input::Key(Key::CtrlB), Instant::now(), 120, 40);
            // A key already read when the hint appears belongs to the older frame too.
            deliver(&console, "\x02");
            assert!(shell.conversation.move_drawn());
            console.progress_drawn().unwrap();
            let Some(Event::Input(input)) = console.next(None).unwrap() else {
                panic!("expected Ctrl+B")
            };
            shell.console_input(&console, input, Instant::now(), 120, 40);
            std::thread::sleep(Duration::from_millis(150));
            std::fs::write(scratch.0.join("release"), "").unwrap();
            shell.wait(|s| s.can_resume());
            assert!(!tools::listed(&folder));
            assert!(scratch.0.join("finished").exists());
        }

        #[test]
        fn plan_digit_at_publication() {
            use crate::adapters::input::tui::{tests::plan_dialog_shell, Boot};
            let mut boot = Boot::default();
            let mut shell = plan_dialog_shell(&mut boot);
            let mut console = console();
            // One unread OS unit at publication, delivered after the frame.
            console.available = || Ok(1);
            shell
                .publish_prompt(|shell| {
                    console
                        .draw_prompt(|| {
                            let (_, frame) = shell.frame(None, 120, 40);
                            super::super::super::view::classic_frame(120, 40, &frame);
                            Ok(())
                        })
                        .map(|drawn| drawn.then_some(console.frame))
                })
                .unwrap();
            deliver(&console, "1");
            take(&mut console, &mut shell);
            assert_eq!(shell.composer.draft().text(), "1");
            assert!(shell.conversation.busy());
        }

        #[test]
        fn question_early_enter() {
            use crate::adapters::input::tui::{tests::question_shell, Boot};
            let mut boot = Boot::default();
            let mut console = console();
            deliver(&console, "/permissions");
            let mut shell = question_shell(&mut boot);
            // A separate write already read when the dialog is about to draw.
            deliver(&console, "\r");
            for _ in "/permissions\r".chars() {
                shell.conversation.show_waiting_prompt();
                assert!(shell.conversation.undrawn_prompt());
                console.draw_prompt(|| panic!("drew before Enter")).unwrap();
                let Some(Event::Input(input)) = console.next(None).unwrap() else {
                    panic!()
                };
                shell.input(input, Instant::now(), 120, 40);
            }
            assert!(shell.conversation.modal());
            assert!(shell.conversation.busy());
            assert!(!shell.conversation.undrawn_prompt());
            assert!(shell
                .conversation
                .panel_at(120, 40)
                .unwrap()
                .iter()
                .any(|r| r.contains("Permissions")));
            for _ in 0..3 {
                if !shell.conversation.modal() {
                    break;
                }
                shell.input(Input::Key(Key::Esc), Instant::now(), 120, 40);
            }
            shell.conversation.show_waiting_prompt();
            assert!(shell.conversation.undrawn_prompt());
            console
                .draw_prompt(|| {
                    shell.conversation.drawn();
                    Ok(())
                })
                .unwrap();
            assert!(!shell.conversation.undrawn_prompt());
            shell.input(Input::Key(Key::Enter), Instant::now(), 120, 40);
            assert!(!shell.conversation.modal());
        }

        #[test]
        fn turn_keys_split_paste_start() {
            let mut console = console();
            deliver(&console, "\x1b[20");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.prompt_deadline = Some(Instant::now());
            console.draw_prompt(|| Ok(())).unwrap();
            // Finish the opener after publication but within its original hold.
            deliver(&console, "0~1\x1b[201~2");
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Paste("1".into())))
            );
            assert!(console.before_prompt());
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('2'))))
            );
            assert!(!console.before_prompt());
        }

        #[test]
        fn turn_keys_idle_prefix() {
            let mut console = console();
            let mut units: Vec<_> = "\x1b[200~a".encode_utf16().collect();
            units.push(0xd83d);
            assert!(reader::send_text(&mut units, &console.wake, 0, 0));
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= Duration::from_secs(1);
            units.push(0xde00);
            units.extend("\x1b[201~1".encode_utf16());
            assert!(reader::send_text(&mut units, &console.wake, 0, 1));
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Paste("a😀".into())))
            );
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('1'))))
            );
        }

        #[test]
        fn turn_keys_paste_idle() {
            let mut console = console();
            deliver(&console, "\x1b[200~unfinished");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= Duration::from_secs(1);
            deliver(&console, "2");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= PASTE_IDLE;
            deliver(&console, "\x032");
            // As in fixtures/authorization/turn-keys-120x40.json (k-early-paste),
            // the digit belongs to the paste. This read restarts the idle interval.
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            deliver(&console, "\x03");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            deliver(&console, "\x1b[201~");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Paste("unfinished2\x032\x03".into())))
            );
        }

        fn stalled_paste_interrupt(console: &mut Console) -> Input {
            console.last_read -= PASTE_IDLE;
            deliver(console, "\x031");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            assert!(console.parser.pasting());
            console.last_read -= PASTE_IDLE;
            deliver(console, "\x03");
            let Some(Event::Input(input)) = console.next(Some(Instant::now())).unwrap() else {
                panic!("expected an interrupt");
            };
            assert_eq!(input, Input::Key(Key::CtrlC));
            assert!(!console.parser.pasting());
            assert!(!console.before_prompt());
            input
        }

        #[test]
        fn turn_keys_permission_stalled_paste() {
            use crate::adapters::input::tui::{tests::permission_shell, Boot};
            let mut boot = Boot::default();
            let mut shell = permission_shell(&mut boot);
            let mut console = console();
            assert!(console.draw_prompt(|| Ok(())).unwrap());
            shell.conversation.drawn();
            deliver(&console, "\x1b[200~unfinished");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            let interrupt = stalled_paste_interrupt(&mut console);
            shell.console_input(&console, interrupt, Instant::now(), 120, 40);
            assert!(!shell.conversation.modal());
            assert_eq!(
                shell.composer.footer(),
                Some("  Press Ctrl-C again to exit")
            );
        }

        #[test]
        fn turn_keys_picker_stalled_paste() {
            let mut console = console();
            deliver(&console, "\x1b[200~unfinished");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.first_frame().unwrap();
            stalled_paste_interrupt(&mut console);
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
        }

        #[test]
        fn turn_keys_late_paste() {
            let mut console = console();
            deliver(&console, "\x1b[200~before");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.prompt_deadline = Some(Instant::now());
            let mut drawn = false;
            console
                .draw_prompt(|| {
                    drawn = true;
                    Ok(())
                })
                .unwrap();
            assert!(drawn);
            deliver(&console, "1\r\x1b[20");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            deliver(&console, "1~2");
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Paste("before1\r".into())))
            );
            assert!(console.before_prompt());
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('2'))))
            );
            assert!(!console.before_prompt());
        }

        fn take(console: &mut Console, shell: &mut Shell<'_>) -> Vec<Effect> {
            shell.conversation.show_waiting_prompt();
            let Some(Event::Input(input)) = console.next(None).unwrap() else {
                panic!("expected input");
            };
            shell.console_input(console, input, Instant::now(), 120, 40)
        }

        fn drawing(height: u16) -> Drawing<TestBackend> {
            Drawing {
                screen: Screen::Fullscreen(Box::new(
                    Terminal::new(TestBackend::new(120, height)).unwrap(),
                )),
                message: None,
                shown: None,
                printed: 0,
            }
        }

        fn send_at(console: &Console, frame: u64, text: &str, at: Instant) {
            let mut read = Read::new(false, text == "\x03");
            read.at = at;
            console
                .wake
                .send(Received::Text(frame, text.into(), read))
                .unwrap();
        }

        fn step(shell: &mut Shell<'_>, console: &mut Console, screen: &mut Drawing<impl Backend>) {
            shell.read_effects(console, screen, &mut false).unwrap();
        }

        #[test]
        fn rewind_summary_held_escape() {
            use crate::adapters::input::tui::tests::summary_shell;
            use crate::adapters::output::profile::tests::Scratch;

            for arrow in [false, true] {
                let scratch = Scratch::new("summary-held-escape");
                let path = scratch.0.join("session.jsonl");
                let mut boot = Boot::default();
                let (mut shell, provider, release) = summary_shell(&mut boot, &path);
                let before = std::fs::read(&path).unwrap();
                let rows = shell.screen();
                let mut console = console();
                let mut screen = drawing(40);
                deliver(&console, "/rewind\r");
                for _ in "/rewind\r".chars() {
                    step(&mut shell, &mut console, &mut screen);
                }
                for key in ["\x1b[A", "\r", "\x1b[B", "\r"] {
                    if shell.conversation.undrawn_prompt() {
                        shell.draw_prompt(&mut console, &mut screen).unwrap();
                    }
                    deliver(&console, key);
                    step(&mut shell, &mut console, &mut screen);
                }
                shell.draw_prompt(&mut console, &mut screen).unwrap();
                assert!(shell
                    .screen()
                    .join("\n")
                    .contains("Compacting conversation"));

                // The read has reached the decoder, but no key has been dispatched.
                deliver(&console, "\x1b");
                assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
                assert!(console.parser.holding());
                drop(release);
                shell.conversation.queue_completed_operation();
                console.wake.send(Received::Wake).unwrap();
                step(&mut shell, &mut console, &mut screen);
                assert!(shell.conversation.busy());
                assert_eq!(std::fs::read(&path).unwrap(), before);

                if arrow {
                    deliver(&console, "[D");
                }
                // A poll can come before the 50 ms hold expires.
                for _ in 0..3 {
                    step(&mut shell, &mut console, &mut screen);
                    if !shell.conversation.busy() {
                        break;
                    }
                }
                assert!(!shell.conversation.busy());
                assert!(!shell.conversation.rewind_open());
                if arrow {
                    assert_ne!(std::fs::read(&path).unwrap(), before);
                    assert_eq!(shell.composer.draft().text(), "Alpha");
                } else {
                    assert_eq!(std::fs::read(&path).unwrap(), before);
                    assert_eq!(shell.screen(), rows);
                    deliver(&console, "B\r");
                    step(&mut shell, &mut console, &mut screen);
                    step(&mut shell, &mut console, &mut screen);
                    shell.wait(|s| !s.conversation.busy());
                    let requests = provider.requests();
                    assert_eq!(requests[2].messages[..2], requests[1].messages[..2]);
                    assert_eq!(requests[2].messages[2..], [user("B")]);
                }
            }
        }

        fn history_approval(shell: &mut Shell<'_>, line: &str, prefix: &str, focus: &str) {
            let mut console = console();
            let mut screen = drawing(40);
            let tail = if prefix.is_empty() {
                "\x1b[A\r"
            } else {
                prefix
            };
            if line.is_empty() {
                // The Account dialog opens with a previous read already parsed.
                deliver(&console, &format!("\r{tail}"));
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Enter)))
                );
            } else {
                deliver(&console, &format!("{line}{tail}"));
            }
            for _ in line.chars() {
                step(shell, &mut console, &mut screen);
            }
            assert!(shell.conversation.undrawn_prompt());
            console.wake.send(Received::Wake).unwrap();
            step(shell, &mut console, &mut screen);
            assert_eq!(
                shell.conversation.history_frame(),
                Some(PromptFrame::Visible)
            );
            let Screen::Fullscreen(terminal) = &screen.screen else {
                unreachable!()
            };
            assert!(format!("{:?}", terminal.backend().buffer()).contains(focus));
            // A split paste opener must continue inside the original Escape hold.
            let now = console.last_read;
            let early = if prefix == "\x1b" {
                "[200~\x1b[A\r"
            } else {
                "\x1b[B\r"
            };
            for (ms, text) in [
                (0, early),
                (200, "draft"),
                (if prefix == "\x1b" { 550 } else { 400 }, "\r"),
                (600, "\x1b[201~"),
                (699, "\x1b[200~"),
                (699, "\x1b[201~"),
            ] {
                send_at(
                    &console,
                    console.frame,
                    text,
                    now + Duration::from_millis(ms),
                );
                console.wake.send(Received::Wake).unwrap();
                assert!(shell
                    .read_effects(&mut console, &mut screen, &mut false)
                    .unwrap()
                    .is_none());
            }
            assert_eq!(shell.composer.draft().text(), "");
            send_at(
                &console,
                console.frame,
                "\x1b[B",
                now + Duration::from_millis(999),
            );
            send_at(
                &console,
                console.frame,
                "\r",
                now + Duration::from_millis(1300),
            );
            console.wake.send(Received::Wake).unwrap();
            step(shell, &mut console, &mut screen);
            assert!(shell.conversation.modal());
            step(shell, &mut console, &mut screen);
            let Screen::Fullscreen(terminal) = &screen.screen else {
                unreachable!()
            };
            let moved = if focus == "❯ No" {
                "❯ Yes"
            } else {
                "❯ 2. No"
            };
            assert!(format!("{:?}", terminal.backend().buffer()).contains(moved));
            assert!(!shell.conversation.modal());
        }

        #[test]
        fn turn_keys_frame_combo() {
            for prefix in ["\x1b", "", "\x1bO", "\x1b[1;", "\x1b[200~"] {
                let mut boot = Boot::default();
                let (mut shell, recipient) = history_shell(&mut boot, true);
                history_approval(&mut shell, "send\r", prefix, "❯ No");
                shell.take_until(|s| !s.conversation.busy());
                assert_eq!(
                    recipient.requests()[0].messages,
                    [user("previous"), user("send")]
                );
            }
        }

        #[test]
        fn turn_keys_frame_account() {
            for prefix in ["", "\x1b", "\x1bO", "\x1b[1;"] {
                let mut boot = Boot::default();
                let (mut shell, recipient) = history_shell(&mut boot, false);
                shell.conversation.ask_about_saved_account();
                history_approval(&mut shell, "", prefix, "❯ No");
                assert!(recipient.requests().is_empty());
                assert_eq!(recipient.logins().last().unwrap(), "synthetic");
                assert_eq!(shell.conversation.selected_account("openai"), Some("work"));
            }
        }

        #[test]
        fn turn_keys_frame_switch() {
            for prefix in ["", "\x1b", "\x1bO", "\x1b[1;"] {
                let mut boot = Boot::default();
                let (mut shell, recipient) = history_shell(&mut boot, false);
                history_approval(
                    &mut shell,
                    "/model openai::openai-default\r",
                    prefix,
                    "❯ 1. Yes",
                );
                assert!(shell
                    .conversation
                    .model_label()
                    .unwrap()
                    .contains("anthropic-default"));
                assert!(recipient.requests().is_empty());
            }
        }

        #[test]
        fn turn_keys_frame_switch_approval() {
            let mut boot = Boot::default();
            let (mut shell, recipient) = history_shell(&mut boot, false);
            let mut console = console();
            let mut screen = drawing(40);
            let line = "/model openai::openai-default\r";
            deliver(&console, line);
            for _ in line.chars() {
                step(&mut shell, &mut console, &mut screen);
            }
            console.wake.send(Received::Wake).unwrap();
            step(&mut shell, &mut console, &mut screen);
            std::thread::sleep(HISTORY_QUIET);
            deliver(&console, "\r");
            console.wake.send(Received::Closed).unwrap();
            step(&mut shell, &mut console, &mut screen);
            assert!(!shell.conversation.modal());
            assert!(shell
                .conversation
                .model_label()
                .unwrap()
                .contains("openai-default"));
            assert!(recipient.requests().is_empty());
        }

        #[test]
        fn turn_keys_frame_inner_close() {
            single_key_reads(
                "\x1b[200~before",
                &["\x1b[200~inner\x1b[201~", "\x1b[A\r\x1b[201~"],
            );
        }

        #[test]
        fn turn_keys_frame_pasted_interrupt() {
            single_key_reads("\x1b[200~before", &["\x03\x1b[201~", "\x1b[A\r"]);
        }

        #[test]
        fn turn_keys_frame_one_key() {
            single_key_reads("", &["\x1b[A\r"]);
        }

        #[test]
        fn turn_keys_frame_extra_bytes() {
            single_key_reads(
                "",
                &[
                    "\r\x1b[201~",
                    "\x1b[A\x1b[20",
                    "x\r",
                    "\x1b[I\r",
                    "\x1b[\rA",
                ],
            );
        }

        const READ_GAP: Duration = Duration::from_millis(400);

        #[test]
        fn turn_keys_frame_native_bytes() {
            let mut console = console();
            console.history_frame().unwrap();
            let mut at = Instant::now() + READ_GAP;
            for report in ["\x1b[I", "\x1b[<0;1;2M", "\x1b[8;24;80t", "\x00"] {
                for text in [format!("\r{report}"), format!("{report}\r")] {
                    let bytes = decode_utf8(&mut text.into_bytes());
                    send_at(&console, console.frame, &bytes, at);
                    console.wake.send(Received::Wake).unwrap();
                    assert_eq!(console.next(None).unwrap(), None, "{bytes:?}");
                    at += READ_GAP;
                }
            }
        }

        #[test]
        fn turn_keys_frame_native_hold() {
            for (middle, end) in [(400, 800), (30, 60), (10, 50), (10, 49)] {
                let mut console = console();
                console.history_frame().unwrap();
                let at = Instant::now() + READ_GAP;
                send_at(&console, 1, "\x1b[", at);
                send_at(&console, 1, "13", at + Duration::from_millis(middle));
                let last = at + Duration::from_millis(end);
                send_at(&console, 1, "u", last);
                if end >= 50 {
                    send_at(&console, 1, "\r", last + Duration::from_millis(299));
                    console.wake.send(Received::Wake).unwrap();
                    assert_eq!(console.next(None).unwrap(), None, "{middle}, {end}");
                    send_at(&console, 1, "\r", last + Duration::from_millis(599));
                }
                console.wake.send(Received::Closed).unwrap();
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Enter)))
                );
            }
        }

        #[test]
        fn turn_keys_frame_native_stray_prefix() {
            let mut console = console();
            console.history_frame().unwrap();
            let at = Instant::now() + READ_GAP;
            send_at(&console, 1, "\x1b[", at);
            send_at(&console, 1, "\r", at + READ_GAP);
            console.wake.send(Received::Wake).unwrap();
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Enter)))
            );
        }

        #[test]
        fn turn_keys_frame_native_timeout() {
            let mut console = console();
            console.history_frame().unwrap();
            let at = Instant::now() - READ_GAP;
            console.history_ready = Some(at);
            send_at(&console, 1, "\x1b[", at);
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            assert!(!console.parser.holding());
            send_at(&console, 1, "200~", at + READ_GAP);
            send_at(&console, 1, "\r", at + READ_GAP * 2);
            send_at(&console, 1, "\x1b[201~", at + READ_GAP * 3);
            console.wake.send(Received::Wake).unwrap();
            assert_eq!(console.next(None).unwrap(), None);
        }

        #[test]
        fn turn_keys_frame_native_launch_focus() {
            let mut console = console();
            let frame = Instant::now();
            console.history_frame_time = Some(frame);
            let at = frame + READ_GAP;
            send_at(&console, 1, "\x1b[A", at);
            send_at(&console, 1, "\x1b[B\r", at + READ_GAP);
            console.wake.send(Received::Closed).unwrap();
            let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
            let answer = ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal);
            assert!(answer.is_err());
            assert!(format!("{:?}", terminal.backend().buffer()).contains("❯ Yes"));
        }

        fn launch_key_reads(opener: &str, dropped: &[&str], arrow: &[&str]) {
            // Stop after each dropped read to inspect the last rendered focus.
            for end in 1..=dropped.len() + 1 {
                let mut launch = console();
                deliver(&launch, opener);
                let mut at = Instant::now() + READ_GAP;
                for text in dropped.iter().take(end) {
                    send_at(&launch, 1, text, at);
                    at += READ_GAP;
                }
                // A rejected read starts the full quiet period again.
                send_at(&launch, 1, "\r", at - Duration::from_millis(101));
                if end > dropped.len() {
                    at += READ_GAP;
                    for text in arrow {
                        send_at(&launch, 1, text, at);
                    }
                    send_at(&launch, 1, "\r", at + READ_GAP);
                }
                launch.wake.send(Received::Closed).unwrap();
                let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
                let answer = ask_on(&mut launch, &Dialog::Transfer("openai"), &mut terminal);
                if end > dropped.len() {
                    assert!(matches!(answer, Ok(Answer::Proceed)));
                } else {
                    assert!(answer.is_err());
                    assert!(format!("{:?}", terminal.backend().buffer()).contains("❯ No"));
                }
            }
        }

        fn single_key_reads(opener: &str, dropped: &[&str]) {
            for arrow in [&["\x1b[A"][..], &["\x1b[", "A"]] {
                launch_key_reads(opener, dropped, arrow);
                for panel in ["transfer", "account", "switch"] {
                    let mut console = console();
                    let mut boot = Boot::default();
                    let (mut shell, recipient) = history_shell(&mut boot, panel == "transfer");
                    let line = match panel {
                        "transfer" => "send\r",
                        "switch" => "/model openai::openai-default\r",
                        "account" => {
                            shell.conversation.ask_about_saved_account();
                            ""
                        }
                        _ => unreachable!(),
                    };
                    let mut screen = drawing(40);
                    deliver(&console, &format!("{line}{opener}"));
                    for _ in line.chars() {
                        step(&mut shell, &mut console, &mut screen);
                    }
                    console.wake.send(Received::Wake).unwrap();
                    step(&mut shell, &mut console, &mut screen);
                    let (initial, moved) = if panel == "switch" {
                        ("❯ 1. Yes", "❯ 2. No")
                    } else {
                        ("❯ No", "❯ Yes")
                    };
                    let focused = |shell: &Shell<'_>, focus| {
                        shell
                            .conversation
                            .panel_at(120, 40)
                            .unwrap()
                            .iter()
                            .any(|row| row.contains(focus))
                    };
                    let mut at = Instant::now() + READ_GAP;
                    for text in dropped {
                        send_at(&console, console.frame, text, at);
                        console.wake.send(Received::Wake).unwrap();
                        let event = shell
                            .read_effects(&mut console, &mut screen, &mut false)
                            .unwrap();
                        assert!(focused(&shell, initial), "{panel}: {text:?}");
                        assert!(event.is_none(), "{panel}: {text:?}");
                        at += READ_GAP;
                    }
                    send_at(
                        &console,
                        console.frame,
                        "\r",
                        at - Duration::from_millis(101),
                    );
                    console.wake.send(Received::Wake).unwrap();
                    assert!(shell
                        .read_effects(&mut console, &mut screen, &mut false)
                        .unwrap()
                        .is_none());
                    assert!(focused(&shell, initial));
                    at += READ_GAP;
                    for text in arrow {
                        send_at(&console, console.frame, text, at);
                    }
                    console.wake.send(Received::Wake).unwrap();
                    step(&mut shell, &mut console, &mut screen);
                    assert!(focused(&shell, moved));
                    step(&mut shell, &mut console, &mut screen);
                    // Keep checking whole reads after a valid key has moved the focus.
                    send_at(&console, console.frame, "\x1b[A\r", at + READ_GAP);
                    console.wake.send(Received::Wake).unwrap();
                    assert!(shell
                        .read_effects(&mut console, &mut screen, &mut false)
                        .unwrap()
                        .is_none());
                    assert!(focused(&shell, moved));
                    send_at(&console, console.frame, "\r", at + READ_GAP * 2);
                    console.wake.send(Received::Closed).unwrap();
                    step(&mut shell, &mut console, &mut screen);
                    assert!(!shell.conversation.modal());
                    match panel {
                        "transfer" => {
                            shell.take_until(|s| !s.conversation.busy());
                            assert_eq!(
                                recipient.requests()[0].messages,
                                [user("previous"), user("send")]
                            );
                        }
                        "account" => {
                            assert_eq!(shell.conversation.selected_account("openai"), Some("work"))
                        }
                        _ => assert!(shell
                            .conversation
                            .model_label()
                            .unwrap()
                            .contains("anthropic-default")),
                    }
                }
            }
        }

        #[test]
        fn turn_keys_frame_paste() {
            let mut answered = Vec::new();
            for delay in [400, 2000] {
                for panel in ["transfer", "account", "switch", "launch"] {
                    let mut console = console();
                    let mut boot = Boot::default();
                    let (mut shell, _) = history_shell(&mut boot, panel == "transfer");
                    let line = match panel {
                        "transfer" => "send\r",
                        "switch" => "/model openai::openai-default\r",
                        "account" => {
                            shell.conversation.ask_about_saved_account();
                            ""
                        }
                        _ => "",
                    };
                    deliver(&console, &format!("{line}\x1b[200~before"));
                    let mut screen = drawing(40);
                    for _ in line.chars() {
                        step(&mut shell, &mut console, &mut screen);
                    }
                    let tail = if panel == "switch" { "\r" } else { "\x1b[A\r" };
                    let at = Instant::now() + Duration::from_millis(delay);
                    send_at(&console, 1, &format!("{tail}\x1b[20"), at);
                    send_at(&console, 1, "1~", at + Duration::from_millis(400));
                    send_at(&console, 1, tail, at + Duration::from_millis(600));
                    if panel == "launch" {
                        send_at(&console, 1, "\r", at + Duration::from_secs(1));
                        console.wake.send(Received::Closed).unwrap();
                        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
                        if !matches!(
                            ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal),
                            Ok(Answer::Erase(_))
                        ) {
                            answered.push((panel, delay));
                        }
                    } else {
                        console.wake.send(Received::Wake).unwrap();
                        while shell
                            .read_effects(&mut console, &mut screen, &mut false)
                            .unwrap()
                            .is_some()
                        {
                            if !shell.conversation.modal() {
                                answered.push((panel, delay));
                                break;
                            }
                        }
                        assert_eq!(shell.composer.draft().text(), "");
                    }
                }
            }
            assert!(answered.is_empty(), "{answered:?}");
        }

        #[test]
        fn turn_keys_frame_split_opener() {
            let opener = "\x1b[200~";
            for split in 1..opener.len() {
                let mut console = console();
                deliver(&console, &opener[..split]);
                console.history_frame().unwrap();
                let at = Instant::now() + Duration::from_secs(2);
                send_at(&console, console.frame, &opener[split..], at);
                let at = at + HISTORY_QUIET;
                send_at(&console, console.frame, "\r", at);
                send_at(&console, console.frame, "\x1b[A\r\x1b[201~", at);
                console.wake.send(Received::Wake).unwrap();
                if split == 1 {
                    // A lone Escape expired before the rest of the opener arrived.
                    assert_eq!(
                        console.next(None).unwrap(),
                        Some(Event::Input(Input::Key(Key::Esc)))
                    );
                }
                assert_eq!(console.next(None).unwrap(), None, "split at {split}");
                send_at(&console, console.frame, "\r", at + HISTORY_QUIET);
                console.wake.send(Received::Closed).unwrap();
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Enter))),
                    "split at {split}"
                );
                assert!(!console.queued());
            }
        }

        #[test]
        fn turn_keys_frame_abandoned_paste() {
            let mut console = console();
            deliver(&console, "\x1b[200~before");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.history_frame().unwrap();
            let at = Instant::now() + PASTE_IDLE * 2;
            send_at(&console, 1, "\x03", at);
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::CtrlC)))
            );
            send_at(&console, 1, "\r", at + Duration::from_millis(299));
            send_at(&console, 1, "\x1b[B", at + Duration::from_millis(599));
            send_at(&console, 1, "\r", at + Duration::from_millis(900));
            console.wake.send(Received::Closed).unwrap();
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Down)))
            );
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Enter)))
            );
        }

        #[test]
        fn turn_keys_frame_narrow() {
            let mut boot = Boot::default();
            let (mut shell, _) = history_shell(&mut boot, false);
            shell.conversation.ask_about_saved_account();
            let mut screen = drawing(40);
            let Screen::Fullscreen(terminal) = &mut screen.screen else {
                unreachable!()
            };
            terminal.backend_mut().resize(8, 40);
            let mut console = console();
            console.wake.send(Received::Wake).unwrap();
            step(&mut shell, &mut console, &mut screen);
            assert!(shell.conversation.undrawn_prompt());
        }

        #[test]
        fn turn_keys_frame_refuse_clipped() {
            let mut boot = Boot::default();
            let (mut shell, recipient) = history_shell(&mut boot, false);
            shell.conversation.ask_about_saved_account();
            let mut console = console();
            let mut screen = drawing(2);
            console.wake.send(Received::Wake).unwrap();
            step(&mut shell, &mut console, &mut screen);
            deliver(&console, "\r1");
            console.wake.send(Received::Wake).unwrap();
            step(&mut shell, &mut console, &mut screen);
            assert!(shell.conversation.modal());
            let at = Instant::now() + HISTORY_QUIET;
            for key in ["\x1b[A", "\r", "\x1b"] {
                send_at(&console, console.frame, key, at);
            }
            close_later(&console);
            for _ in 0..2 {
                step(&mut shell, &mut console, &mut screen);
                assert!(shell.conversation.modal());
            }
            step(&mut shell, &mut console, &mut screen);
            assert!(!shell.conversation.modal());
            assert_ne!(recipient.logins().last().unwrap(), "synthetic");
        }

        /// The size changes between drawing and acting, without a Resize event.
        struct Resizing(Size, Size);

        impl Backend for Resizing {
            fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
            where
                I: Iterator<Item = (u16, u16, &'a Cell)>,
            {
                if content.count() != 0 {
                    self.0 = self.1;
                }
                Ok(())
            }
            fn hide_cursor(&mut self) -> io::Result<()> {
                Ok(())
            }
            fn show_cursor(&mut self) -> io::Result<()> {
                Ok(())
            }
            fn get_cursor_position(&mut self) -> io::Result<Position> {
                Ok(Position::default())
            }
            fn set_cursor_position<P: Into<Position>>(&mut self, _: P) -> io::Result<()> {
                Ok(())
            }
            fn clear(&mut self) -> io::Result<()> {
                Ok(())
            }
            fn clear_region(&mut self, _: ratatui::backend::ClearType) -> io::Result<()> {
                Ok(())
            }
            fn size(&self) -> io::Result<Size> {
                Ok(self.0)
            }
            fn window_size(&mut self) -> io::Result<WindowSize> {
                Ok(WindowSize {
                    columns_rows: self.0,
                    pixels: Size::default(),
                })
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        #[test]
        fn turn_keys_frame_size_at_key() {
            for after in [Size::new(120, 2), Size::new(119, 40), Size::new(120, 40)] {
                let mut boot = Boot::default();
                let (mut shell, _) = history_shell(&mut boot, false);
                shell.conversation.ask_about_saved_account();
                let mut console = console();
                let terminal = Terminal::new(Resizing(Size::new(120, 40), after)).unwrap();
                let mut screen = Drawing {
                    screen: Screen::Fullscreen(Box::new(terminal)),
                    shown: None,
                    message: None,
                    printed: 0,
                };
                if after == Size::new(120, 40) {
                    // A transient resize, already restored when the shell looks.
                    console.wake.send(Received::Resize).unwrap();
                    step(&mut shell, &mut console, &mut screen);
                }
                send_at(&console, 1, "\r", Instant::now() + Duration::from_secs(1));
                console.wake.send(Received::Wake).unwrap();
                step(&mut shell, &mut console, &mut screen);
                assert!(shell.conversation.modal(), "{after:?}");
                console.wake.send(Received::Wake).unwrap();
                step(&mut shell, &mut console, &mut screen);
                assert_eq!(console.frame, 2);
            }
        }

        // Allow a lone Escape to expire, but bound the wait if it goes missing.
        fn close_later(console: &Console) {
            let wake = console.wake.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(2));
                let _ = wake.send(Received::Closed);
            });
        }

        #[test]
        fn turn_keys_frame_launch_grow() {
            let mut console = console();
            let reader = console.reader.clone();
            let wake = console.wake.clone();
            // Only the idle poll can publish the second frame. Send no input until then.
            let keys = std::thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(2);
                while reader.lock().unwrap().frame < 2 {
                    if Instant::now() >= deadline {
                        wake.send(Received::Closed).unwrap();
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                std::thread::sleep(HISTORY_QUIET);
                for key in ["\x1b[A", "\r"] {
                    let mut units = key.encode_utf16().collect();
                    assert!(reader::send_text(&mut units, &wake, 2, 0));
                }
                let _ = wake.send(Received::Closed);
            });
            let mut terminal = Terminal::with_options(
                Resizing(Size::new(8, 2), Size::new(120, 40)),
                TerminalOptions {
                    viewport: Viewport::Inline(6),
                },
            )
            .unwrap();
            assert!(matches!(
                ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal).unwrap(),
                Answer::Proceed
            ));
            keys.join().unwrap();
            assert_eq!(console.frame, 2);
        }

        #[test]
        fn turn_keys_frame_launch_resize() {
            let mut console = console();
            let now = Instant::now();
            console.wake.send(Received::Resize).unwrap();
            send_at(&console, 1, "\x1b[A", now + Duration::from_millis(500));
            send_at(&console, 1, "\r", now + Duration::from_millis(500));
            console.wake.send(Received::Resize).unwrap();
            send_at(&console, 3, "\r", now + Duration::from_secs(1));
            console.wake.send(Received::Closed).unwrap();
            let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
            assert!(matches!(
                ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal),
                Ok(Answer::Erase(_))
            ));
        }

        #[test]
        fn turn_keys_frame_launch_early_interrupt_expires_before_escape() {
            let mut console = console();
            let now = Instant::now();
            send_at(&console, 0, "\x03", now - Duration::from_secs(1));
            console.wake.send(Received::Wake).unwrap();
            send_at(&console, 0, "\x1b\0", now);
            console.wake.send(Received::Closed).unwrap();
            let mut hints = Vec::new();
            let dialog = Dialog::ProjectMcp("example");
            let answer = ask_with(&mut console, &Boot::default(), &dialog, |rows| {
                hints.push(rows.last().unwrap().trim().to_owned());
                Ok(())
            })
            .unwrap();
            assert!(matches!(answer, Answer::Mcp(_)));
            let normal = "Enter to confirm · Esc to reject";
            assert_eq!(hints, [normal, "Press Ctrl-C again to exit", normal]);
        }

        #[test]
        fn turn_keys_frame_launch_clipped() {
            for (width, height) in [(8, 40), (120, 2)] {
                let mut console = console();
                let at = Instant::now() + Duration::from_millis(500);
                for key in ["\x1b[A", "\r", "\x03", "\x03"] {
                    send_at(&console, 1, key, at);
                }
                close_later(&console);
                let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
                assert!(matches!(
                    ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal),
                    Ok(Answer::Erase(ending)) if ending.code == 1
                ));
            }
        }

        #[test]
        fn turn_keys_frame_clipped() {
            let mut boot = Boot::default();
            let (mut shell, recipient) = history_shell(&mut boot, true);
            let mut console = console();
            let mut screen = drawing(2);
            deliver(&console, "send\r");
            for _ in "send\r".chars() {
                step(&mut shell, &mut console, &mut screen);
            }
            assert_eq!(console.frame, 0);
            for round in 1..=2 {
                let Screen::Fullscreen(terminal) = &mut screen.screen else {
                    unreachable!()
                };
                terminal.backend_mut().resize(120, 2);
                console.wake.send(Received::Wake).unwrap();
                step(&mut shell, &mut console, &mut screen);
                assert!(shell.conversation.undrawn_prompt());
                assert!(recipient.requests().is_empty());
                let clipped = console.frame;
                send_at(&console, clipped, "\x1b[A", Instant::now() + HISTORY_QUIET);
                send_at(&console, clipped, "\r", Instant::now() + HISTORY_QUIET);
                console.wake.send(Received::Wake).unwrap();
                step(&mut shell, &mut console, &mut screen);
                step(&mut shell, &mut console, &mut screen);
                assert!(shell.conversation.undrawn_prompt());
                let Screen::Fullscreen(terminal) = &mut screen.screen else {
                    unreachable!()
                };
                terminal.backend_mut().resize(120, 40);
                deliver(&console, "\x1b[A\r");
                step(&mut shell, &mut console, &mut screen);
                assert_eq!(console.frame, clipped + 1);
                assert_eq!(console.frame, round * 2);
                assert_eq!(
                    shell.conversation.history_frame(),
                    Some(PromptFrame::Visible)
                );
                deliver(&console, "\x1b[A\r");
                console.wake.send(Received::Wake).unwrap();
                step(&mut shell, &mut console, &mut screen);
                assert!(shell.conversation.modal());
                assert!(recipient.requests().is_empty());
            }
        }

        #[test]
        fn turn_keys_frame_launch() {
            let mut console = console();
            let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
            deliver(&console, "\x1bO");
            let now = Instant::now();
            send_at(&console, 1, "\x1b[200~\x1b[A\r\x1b[201~", now);
            send_at(&console, 1, "\x1b[B\r", now + Duration::from_millis(150));
            send_at(&console, 1, "\r", now + Duration::from_millis(500));
            console.wake.send(Received::Closed).unwrap();
            assert!(matches!(
                ask_on(&mut console, &Dialog::Transfer("openai"), &mut terminal).unwrap(),
                Answer::Erase(_)
            ));
        }

        #[test]
        fn turn_keys_frame_picker_down() {
            for (prefix, tail) in [("\x1b[", "B"), ("\x1b[1;", "2B"), ("\x1b[1;", "2C")] {
                let mut console = console();
                deliver(&console, &format!("\r{prefix}"));
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Enter)))
                );
                console.first_frame().unwrap();
                deliver(&console, &format!("{tail}x"));
                assert_eq!(
                    console.next(Some(Instant::now())).unwrap(),
                    Some(Event::Input(Input::Key(Key::Char('x'))))
                );
            }
        }

        #[test]
        fn turn_keys_frame_startup_digit() {
            let mut console = console();
            deliver(&console, "\x1b[");
            console.first_frame().unwrap();
            deliver(&console, "13u2");
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('2'))))
            );
        }

        #[test]
        fn turn_keys_frame_picker_paste() {
            let mut console = console();
            deliver(&console, "\x1bO");
            console.first_frame().unwrap();
            deliver(&console, "\x1b[200~a\rb\x1b[201~");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Paste("a\rb".into())))
            );
        }

        #[test]
        fn turn_keys_frame_picker_invalid() {
            for prefix in ["\x1b[1;", "\x1bO", "\x1b"] {
                for (text, key) in [
                    ("é", Key::Char('é')),
                    ("\x1b[B\r", Key::Down),
                    ("\x03", Key::CtrlC),
                ] {
                    let mut console = console();
                    deliver(&console, prefix);
                    console.first_frame().unwrap();
                    deliver(&console, text);
                    assert_eq!(
                        console.next(Some(Instant::now())).unwrap(),
                        Some(Event::Input(Input::Key(key))),
                        "{prefix:?} followed by {text:?}"
                    );
                    if key == Key::Down {
                        assert_eq!(
                            console.next(Some(Instant::now())).unwrap(),
                            Some(Event::Input(Input::Key(Key::Enter)))
                        );
                        assert!(!console.before_prompt());
                    }
                }
            }
        }

        #[test]
        fn turn_keys_frame_picker_expiry() {
            for prefix in ["\x1b", "\x1b[1;", "\x1bO", "\x1b[20"] {
                for queued in [false, true] {
                    let mut console = console();
                    send_at(&console, 0, prefix, Instant::now() - ESCAPE_HOLD * 2);
                    if !queued {
                        assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
                    }
                    console.first_frame().unwrap();
                    console.first_frame().unwrap();
                    deliver(&console, "x");
                    if prefix == "\x1b" {
                        assert_eq!(
                            console.next(None).unwrap(),
                            Some(Event::Input(Input::Key(Key::Esc)))
                        );
                    }
                    assert_eq!(
                        console.next(Some(Instant::now())).unwrap(),
                        Some(Event::Input(Input::Key(Key::Char('x')))),
                        "{prefix:?} queued={queued}"
                    );
                }
            }
        }

        fn across_question(prefix: &str) -> Console {
            let mut console = console();
            deliver(&console, prefix);
            assert!(!console.draw_prompt(|| panic!("early")).unwrap());
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.prompt_deadline = Some(Instant::now());
            assert!(console.draw_prompt(|| Ok(())).unwrap());
            console
        }

        #[test]
        fn turn_keys_frame_question_fresh() {
            for (prefix, text, input) in [
                ("\x1b[1;", "\x1b[B\r", Input::Key(Key::Down)),
                ("\x1b[1;", "\x03", Input::Key(Key::CtrlC)),
                ("\x1bO", "\x1b", Input::Key(Key::Esc)),
                (
                    "\x1bO",
                    "\x1b[200~a\rb\x1b[201~",
                    Input::Paste("a\rb".into()),
                ),
                ("\x1b[1;", "é", Input::Key(Key::Char('é'))),
            ] {
                let mut console = across_question(prefix);
                deliver(&console, text);
                let until = Instant::now() + ESCAPE_HOLD * 2;
                assert_eq!(
                    console.next(Some(until)).unwrap(),
                    Some(Event::Input(input))
                );
                assert!(!console.before_prompt());
                if text.ends_with('\r') {
                    assert_eq!(
                        console.next(Some(until)).unwrap(),
                        Some(Event::Input(Input::Key(Key::Enter)))
                    );
                    assert!(!console.before_prompt());
                }
            }
        }

        #[test]
        fn turn_keys_frame_question_unicode() {
            let mut console = across_question("\x1b[1;");
            let mut units = vec![0xd83d];
            assert!(reader::send_text(&mut units, &console.wake, 1, 0));
            units.push(0xde00);
            assert!(reader::send_text(&mut units, &console.wake, 1, 1));
            assert_eq!(
                console.next(Some(Instant::now() + ESCAPE_HOLD)).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('😀'))))
            );
            assert!(!console.before_prompt());
        }

        #[test]
        fn turn_keys_frame_question_expiry() {
            let mut console = across_question("\x1b[1;");
            assert_eq!(
                console
                    .next(Some(Instant::now() + ESCAPE_HOLD * 2))
                    .unwrap(),
                None
            );
            deliver(&console, "x");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('x'))))
            );
            assert!(!console.before_prompt());
        }

        #[test]
        fn turn_keys_frame_permission_digit() {
            use crate::adapters::input::tui::tests::recorded_permission;
            let mut boot = Boot::default();
            let (mut shell, record) = recorded_permission(&mut boot);
            let mut console = console();
            let mut screen = drawing(40);
            deliver(&console, "\x1b[1;");
            shell.draw_prompt(&mut console, &mut screen).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.prompt_deadline = Some(Instant::now());
            shell.draw_prompt(&mut console, &mut screen).unwrap();
            // Complete the old sequence within its hold, then choose Yes once.
            deliver(&console, "1Bx\r");
            take(&mut console, &mut shell);
            assert!(!console.before_prompt());
            assert!(shell.conversation.modal());
            take(&mut console, &mut shell);
            assert!(!shell.conversation.modal());
            shell.take_until(|s| !s.conversation.busy());
            assert_eq!(record.ran(), ["ping -n 1 127.0.0.1"]);
            assert!(record.rules().is_empty());
        }

        #[test]
        fn turn_keys_boundary_partial_interrupt() {
            let mut console = console();
            let mut units: Vec<_> = "\x1b[200~a".encode_utf16().collect();
            units.push(0xd83d);
            assert!(reader::send_text(&mut units, &console.wake, 0, 0));
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= PASTE_IDLE;
            units.push(3);
            assert!(reader::send_text(&mut units, &console.wake, 0, 1));
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::CtrlC)))
            );
        }

        #[test]
        fn turn_keys_boundary_literal_interrupt() {
            let mut console = console();
            deliver(&console, "\x1b[200~a\x03b\x1b[201~");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Paste("a\x03b".into())))
            );
        }

        #[test]
        fn turn_keys_boundary_idle_paste() {
            let mut console = console();
            deliver(&console, "\x1b[200~before");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.prompt_deadline = Some(Instant::now());
            assert!(console.draw_prompt(|| Ok(())).unwrap());
            console.last_read -= PASTE_IDLE * 2;
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            deliver(&console, "1\r\x03\x1b[20");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= PASTE_IDLE;
            deliver(&console, "1~2");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Paste("before1\r\x03".into())))
            );
            assert!(console.before_prompt());
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('2'))))
            );
            assert!(!console.before_prompt());
        }

        #[test]
        fn turn_keys_boundary_picker_paste() {
            let mut console = console();
            deliver(&console, "\x1b[200~before");
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.cutoff(|| Ok(0)).unwrap();
            console.last_read -= PASTE_IDLE;
            deliver(&console, "\r\x1b[201~x");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('x'))))
            );
        }

        #[test]
        fn turn_keys_boundary_refocus() {
            use crate::adapters::input::tui::{tests::*, Boot};
            for make_shell in [permission_shell, question_shell] {
                let mut boot = Boot::default();
                let mut shell = make_shell(&mut boot);
                let mut console = console();
                let send = console.wake.clone();
                let command = "/permissions\r";
                assert!(console
                    .draw_prompt(|| {
                        send.send(Received::Text(0, command.into(), Read::new(false, false)))
                            .unwrap();
                        Ok(())
                    })
                    .unwrap());
                shell.conversation.drawn();
                for _ in command.chars() {
                    take(&mut console, &mut shell);
                }
                assert!(shell
                    .conversation
                    .panel_at(120, 40)
                    .unwrap()
                    .iter()
                    .any(|r| r.contains("Permissions")));
                // Close the panel and press Enter in the same batch.
                console.input_frame = console.frame;
                console
                    .inputs
                    .extend([Input::Key(Key::Esc), Input::Key(Key::Enter)]);
                take(&mut console, &mut shell);
                shell.conversation.show_waiting_prompt();
                assert!(shell.conversation.undrawn_prompt());
                assert!(!console.draw_prompt(|| panic!("queued Enter")).unwrap());
                take(&mut console, &mut shell);
                shell.conversation.show_waiting_prompt();
                assert!(shell.conversation.undrawn_prompt());
                assert!(console.draw_prompt(|| Ok(())).unwrap());
                shell.conversation.drawn();
                deliver(&console, "\r");
                take(&mut console, &mut shell);
                assert!(!shell.conversation.modal());
            }
        }

        #[test]
        fn turn_keys_renderer_switch() {
            use crate::adapters::input::tui::{tests::*, Boot, Renderer};
            for make_shell in [permission_shell, question_shell] {
                for (from, command, to) in [
                    (Renderer::Fullscreen, "/tui classic", Renderer::Classic),
                    (Renderer::Classic, "/tui fullscreen", Renderer::Fullscreen),
                ] {
                    let mut boot = Boot::default();
                    let mut shell = make_shell(&mut boot);
                    shell.composer.set_renderer(from);
                    let mut console = console();
                    deliver(&console, &format!("{command}\r"));
                    console.publish(|| Ok(0), false).unwrap();
                    shell.conversation.drawn();
                    for _ in command.chars() {
                        take(&mut console, &mut shell);
                    }
                    assert!(take(&mut console, &mut shell)
                        .contains(&Effect::Switch(to, command.into())));
                    // Enter was read after the old frame, before its replacement.
                    deliver(&console, "\r");
                    take(&mut console, &mut shell);
                    shell.conversation.show_waiting_prompt();
                    assert!(shell.conversation.undrawn_prompt());
                    // A key pending at publication still belongs to the composer.
                    console.available = || Ok(1);
                    assert!(console.draw_prompt(|| Ok(())).unwrap());
                    shell.conversation.drawn();
                    deliver(&console, "1\r");
                    take(&mut console, &mut shell);
                    assert_eq!(shell.composer.draft().text(), "1");
                    take(&mut console, &mut shell);
                    assert!(!shell.conversation.modal());
                }
            }
        }

        #[test]
        fn turn_keys_boundary_pending() {
            use crate::adapters::input::tui::{tests::*, Boot};
            for make_shell in [permission_shell, question_shell] {
                let mut boot = Boot::default();
                let mut shell = make_shell(&mut boot);
                let mut console = console();
                console.available = || Ok(1);
                assert!(console.draw_prompt(|| Ok(())).unwrap());
                shell.conversation.drawn();
                // The OS held the first record at publication. Read both together.
                deliver(&console, "1\r");
                take(&mut console, &mut shell);
                assert_eq!(shell.composer.draft().text(), "1");
                assert!(console.before_prompt());
                take(&mut console, &mut shell);
                assert!(!console.before_prompt());
                assert!(!shell.conversation.modal());
            }
        }

        #[test]
        fn waiting_usage_during_draw() {
            use crate::adapters::input::tui::{tests::permission_shell, Boot};
            let mut boot = Boot::default();
            let mut shell = permission_shell(&mut boot);
            shell.conversation.defer_prompt();
            let snapshot = shell.conversation.status_snapshot(
                &shell.workspace,
                &shell.session,
                None,
                Instant::now(),
            );
            shell.conversation.show_usage(snapshot, false);
            let mut console = console();
            let send = console.wake.clone();
            assert!(console
                .draw_prompt(|| {
                    send.send(Received::Text(0, "\r1".into(), Read::new(false, false)))
                        .unwrap();
                    Ok(())
                })
                .unwrap());
            shell.conversation.drawn();
            take(&mut console, &mut shell);
            take(&mut console, &mut shell);
            assert!(shell.conversation.usage_open());
            assert!(shell.composer.draft().is_empty());
            let first = console.frame;
            let top = shell.conversation.panel_at(80, 10).unwrap();
            send_at(&console, first, "\x1b[<65;2;1M", Instant::now());
            console.progress_drawn().unwrap();
            console.progress_drawn().unwrap();
            let Some(Event::Input(wheel)) = console.next(None).unwrap() else {
                panic!("missing wheel");
            };
            shell.console_input(&console, wheel, Instant::now(), 80, 10);
            let scrolled = shell.conversation.panel_at(80, 10).unwrap();
            assert_eq!(scrolled[1], top[1]);
            assert_ne!(scrolled[3], top[3]);
            send_at(&console, first, "\x1b", Instant::now());
            console.progress_drawn().unwrap();
            close_later(&console);
            take(&mut console, &mut shell);
            assert!(!shell.conversation.usage_open());
        }

        #[test]
        fn interrupt_read_before_deadline_exits_even_after_late_dispatch() {
            let mut boot = Boot::default();
            let (mut shell, _) = history_shell(&mut boot, false);
            let mut console = console();
            let at = Instant::now() - Duration::from_secs(2);
            send_at(&console, 0, "\x03", at);
            assert!(take(&mut console, &mut shell).is_empty());
            shell.composer.expire(Instant::now());
            shell.conversation.show_rewind();
            send_at(&console, 0, "\x03", at + READ_GAP);
            assert_eq!(take(&mut console, &mut shell), [Effect::Exit]);

            // Dispatch back to back, but the actual reads missed the window.
            send_at(&console, 0, "\x03", at);
            send_at(&console, 0, "\x03", at + Duration::from_millis(801));
            assert!(take(&mut console, &mut shell).is_empty());
            assert!(take(&mut console, &mut shell).is_empty());
        }

        #[test]
        fn rewind_and_history_accept_only_early_cancellation() {
            for rewind in [true, false] {
                for key in ["\x1b", "\x03"] {
                    let mut boot = Boot::default();
                    let (mut shell, recipient) = history_shell(&mut boot, false);
                    let mut console = console();
                    if rewind {
                        shell.conversation.show_rewind();
                    } else {
                        shell.conversation.ask_about_saved_account();
                    }
                    for input in [Key::Enter, Key::Char('1')] {
                        shell.console_input(&console, Input::Key(input), Instant::now(), 120, 40);
                        assert!(shell.conversation.modal());
                    }
                    send_at(&console, 0, key, Instant::now());
                    if !rewind {
                        console.history_frame().unwrap();
                    }
                    close_later(&console);
                    take(&mut console, &mut shell);
                    assert!(!shell.conversation.modal());
                    assert!(recipient.requests().is_empty());
                }
            }
        }

        #[test]
        fn turn_keys_permission_batch() {
            use crate::adapters::input::tui::{tests::permission_shell, Boot};
            let mut boot = Boot::default();
            let mut shell = permission_shell(&mut boot);
            let mut console = console();
            let send = console.wake.clone();
            assert!(console
                .draw_prompt(|| {
                    send.send(Received::Text(0, "1".into(), Read::new(false, false)))
                        .unwrap();
                    Ok(())
                })
                .unwrap());
            shell.conversation.drawn();
            deliver(&console, "\x031\r");
            take(&mut console, &mut shell);
            assert_eq!(shell.composer.draft().text(), "1");
            take(&mut console, &mut shell);
            assert!(!shell.conversation.modal());
            take(&mut console, &mut shell);
            assert_eq!(shell.composer.draft().text(), "11");
            assert_eq!(
                take(&mut console, &mut shell),
                [Effect::History("11".into())]
            );
        }

        #[test]
        fn turn_keys_during_draw() {
            use crate::adapters::input::tui::{tests::question_shell, Boot};
            let mut boot = Boot::default();
            let mut shell = question_shell(&mut boot);
            let mut console = console();
            let send = console.wake.clone();
            assert!(console
                .draw_prompt(|| {
                    for text in ["1", "2"] {
                        send.send(Received::Text(0, text.into(), Read::new(false, false)))
                            .unwrap();
                    }
                    Ok(())
                })
                .unwrap());
            shell.conversation.drawn();
            deliver(&console, "\r");
            for expected in ["1", "12"] {
                take(&mut console, &mut shell);
                assert_eq!(shell.composer.draft().text(), expected);
            }
            take(&mut console, &mut shell);
            assert!(!shell.conversation.modal());
        }

        #[test]
        fn turn_keys_paste_partial_char() {
            let mut console = console();
            deliver(&console, "\x1b[200~");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            let mut units = vec![97, 0xd83d];
            assert!(reader::send_text(&mut units, &console.wake, 0, 0));
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            assert!(console.partial_char);
            console.prompt_deadline = Some(Instant::now());
            console.draw_prompt(|| Ok(())).unwrap();
            units.push(0xde00);
            units.extend("\x1b[201~1".encode_utf16());
            let frame = console.reader.lock().unwrap().frame;
            assert!(reader::send_text(&mut units, &console.wake, frame, 1));
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Paste("a😀".into())))
            );
            assert!(console.before_prompt());
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('1'))))
            );
        }

        #[test]
        fn turn_keys_interrupt_at_timeout() {
            let mut console = console();
            deliver(&console, "\x1b[200~a");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= PASTE_IDLE;
            deliver(&console, "\x03");
            console.prompt_deadline = Some(Instant::now());
            console.draw_prompt(|| Ok(())).unwrap();
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::CtrlC)))
            );
            assert!(console.before_prompt());
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            deliver(&console, "1\x1b[201~");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('1'))))
            );
            assert!(!console.before_prompt());
        }

        #[test]
        fn turn_keys_finite_reads() {
            let mut console = console();
            deliver(&console, "a");
            deliver(&console, "b");
            for key in ['a', 'b'] {
                console.draw_prompt(|| panic!("early")).unwrap();
                deliver(&console, "z");
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Char(key))))
                );
            }
            let mut drawn = false;
            console
                .draw_prompt(|| {
                    drawn = true;
                    Ok(())
                })
                .unwrap();
            assert!(drawn);
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('z'))))
            );
        }

        #[test]
        fn turn_keys_paste_timeout() {
            let mut console = console();
            deliver(&console, "\x1b[200~unfinished");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            std::thread::sleep(ESCAPE_HOLD * 2);
            let mut drawn = false;
            console
                .draw_prompt(|| {
                    drawn = true;
                    Ok(())
                })
                .unwrap();
            assert!(drawn);
            console.last_read -= PASTE_IDLE;
            deliver(&console, "\x03\r");
            // Keep the early paste on the composer side (fixtures/authorization/
            // turn-keys-120x40.json, k-early-paste), including the embedded Enter.
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            deliver(&console, "\x1b[201~");
            assert_eq!(
                console.next(Some(Instant::now())).unwrap(),
                Some(Event::Input(Input::Paste("unfinished\x03\r".into())))
            );
            assert!(console.before_prompt());
        }

        #[test]
        fn turn_keys_paste_interrupt() {
            let mut console = console();
            deliver(&console, "\x1b[200~unfinished");
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.last_read -= PASTE_IDLE;
            deliver(&console, "\x03");
            assert_eq!(
                console.next(Some(Instant::now() + ESCAPE_HOLD)).unwrap(),
                Some(Event::Input(Input::Key(Key::CtrlC)))
            );
        }

        #[test]
        fn turn_keys_multiple_partial_reads() {
            let mut console = console();
            // A UTF-8 character can need more than one continuation read.
            let send = console.wake.clone();
            send.send(Received::Text(0, String::new(), Read::new(true, false)))
                .unwrap();
            console.draw_prompt(|| panic!("early")).unwrap();
            send.send(Received::Text(0, String::new(), Read::new(true, false)))
                .unwrap();
            send.send(Received::Text(0, "😀1".into(), Read::new(false, false)))
                .unwrap();
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('😀'))))
            );
        }

        #[test]
        fn turn_keys_late_character() {
            let mut console = console();
            let mut units = vec![0xd83d];
            assert!(reader::send_text(&mut units, &console.wake, 0, 0));
            console.draw_prompt(|| panic!("early")).unwrap();
            assert_eq!(console.next(None).unwrap(), None);
            let mut drawn = false;
            console
                .draw_prompt(|| {
                    drawn = true;
                    Ok(())
                })
                .unwrap();
            assert!(drawn);
            units.extend([0xde00, 49]);
            assert!(reader::send_text(
                &mut units,
                &console.wake,
                console.frame,
                1
            ));
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('😀'))))
            );
            assert!(console.before_prompt());
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('1'))))
            );
            assert!(!console.before_prompt());
        }

        #[test]
        fn turn_keys_split_character() {
            let mut console = console();
            let mut units = vec![0xd83d];
            assert!(reader::send_text(&mut units, &console.wake, 0, 0));
            console
                .draw_prompt(|| panic!("high surrogate belongs to the composer"))
                .unwrap();
            units.extend([0xde00, 49]);
            assert!(reader::send_text(&mut units, &console.wake, 0, 1));
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('😀'))))
            );
            let mut drawn = false;
            console
                .draw_prompt(|| {
                    drawn = true;
                    Ok(())
                })
                .unwrap();
            assert!(drawn);
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('1'))))
            );
        }

        #[test]
        fn turn_keys_wait_for_already_read_input_before_drawing() {
            let mut console = console();
            deliver(&console, "1");
            deliver(&console, "\x1b[200~2");
            let too_early = || panic!("input still waiting");
            console.draw_prompt(too_early).unwrap();
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('1'))))
            );
            console.draw_prompt(too_early).unwrap();
            assert_eq!(console.next(Some(Instant::now())).unwrap(), None);
            console.draw_prompt(too_early).unwrap();
            deliver(&console, "\x1b[201~");
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Paste("2".into())))
            );
            let mut drawn = false;
            console
                .draw_prompt(|| {
                    drawn = true;
                    Ok(())
                })
                .unwrap();
            assert!(drawn);
            deliver(&console, "\r");
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Enter)))
            );
        }

        #[test]
        fn picker_delayed_reader_batch_cannot_answer() {
            let mut console = console();
            let mut pending: Vec<_> = "\x1b[B\r".encode_utf16().collect();
            let (frame, _) = console.reader.lock().unwrap().batch(pending.len());
            // Two further records are still in the console at draw time.
            console.cutoff(|| Ok(2)).unwrap();
            assert!(reader::send_text(&mut pending, &console.wake, frame, 0));
            deliver(&console, "a\rx\r");
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Char('x'))))
            );
            assert_eq!(
                console.next(None).unwrap(),
                Some(Event::Input(Input::Key(Key::Enter)))
            );
        }

        #[test]
        fn picker_split_paste_cannot_answer() {
            let paste = "\x1b[200~before\rrest\x1b[201~";
            for split in 1..paste.len() {
                let mut console = console();
                deliver(&console, &format!("\r{}", &paste[..split]));
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Enter)))
                );
                console.cutoff(|| Ok(0)).unwrap();
                deliver(&console, &format!("{}x\r", &paste[split..]));
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Char('x'))))
                );
                assert_eq!(
                    console.next(None).unwrap(),
                    Some(Event::Input(Input::Key(Key::Enter)))
                );
            }
        }
    }
}

#[cfg(not(windows))]
mod mode {
    use std::io;

    pub struct Saved;

    pub use crossterm::terminal::enable_raw_mode as resume_raw;

    impl Saved {
        pub fn raw() -> io::Result<Saved> {
            crossterm::terminal::enable_raw_mode()?;
            Ok(Saved)
        }

        pub fn cooked(&self) {
            let _ = crossterm::terminal::disable_raw_mode();
        }

        pub fn restore(&mut self) {}
    }
}
