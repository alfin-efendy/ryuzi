//! Job control on a private terminal, with no shell or profile from the caller.
#![cfg(any(target_os = "macos", target_os = "linux"))]

mod common;

use common::FreshDirs;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command};
use std::ptr;
use std::time::{Duration, Instant};

struct Terminal {
    master: File,
    slave: File,
    // Close the terminal before reaping the job, even on a failed assertion.
    job: Job,
}

struct Job(Child);

impl Drop for Job {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Terminal {
    fn launch(dirs: &FreshDirs, mut command: Command, controlling: bool) -> Self {
        let mut size = libc::winsize {
            ws_row: 40,
            ws_col: 120,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        let (mut master, mut slave) = (-1, -1);
        // SAFETY: openpty initializes both descriptors on success. Each File owns one.
        let (master, slave) = unsafe {
            assert_eq!(
                libc::openpty(
                    &mut master,
                    &mut slave,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    &raw mut size
                ),
                0
            );
            for fd in [master, slave] {
                assert_eq!(libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC), 0);
            }
            (File::from_raw_fd(master), File::from_raw_fd(slave))
        };
        std::fs::write(
            dirs.dir("config").join(".ryuzi.json"),
            r#"{"hasCompletedOnboarding":true}"#,
        )
        .unwrap();
        command
            .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
            .env("TERM", "xterm-256color")
            .stdin(slave.try_clone().unwrap())
            .stdout(slave.try_clone().unwrap())
            .stderr(slave.try_clone().unwrap());
        // SAFETY: only async-signal-safe calls before exec. stdin is the private slave.
        unsafe {
            command.pre_exec(move || {
                if libc::setsid() < 0
                    || (controlling && libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0)
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        Self {
            job: Job(command.spawn().unwrap()),
            master,
            slave,
        }
    }

    fn read_until(&mut self, expected: &str) {
        let mut output = Vec::new();
        let mut fd = libc::pollfd {
            fd: self.master.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            // Asked before the read: what the job wrote before it ended is still to be read.
            let ended = self.job.0.try_wait().unwrap().is_some();
            // SAFETY: fd describes one open descriptor.
            if unsafe { libc::poll(&mut fd, 1, 100) } > 0 {
                let mut buffer = [0; 4096];
                let n = self.master.read(&mut buffer).unwrap();
                output.extend_from_slice(&buffer[..n]);
                let text = String::from_utf8_lossy(&output);
                assert!(
                    !text.contains("Interrupted system call"),
                    "fg failed: {text}"
                );
                if text.contains(expected) {
                    return;
                }
                if text.ends_with("\x1b[6n") {
                    self.master.write_all(b"\x1b[1;1R").unwrap();
                }
            } else if ended {
                break;
            }
        }
        panic!(
            "waiting for {expected:?}: {}",
            String::from_utf8_lossy(&output)
        );
    }

    fn modes(&self) -> libc::termios {
        let mut modes = std::mem::MaybeUninit::uninit();
        // SAFETY: tcgetattr initializes modes on success.
        unsafe {
            assert_eq!(
                libc::tcgetattr(self.slave.as_raw_fd(), modes.as_mut_ptr()),
                0
            );
            modes.assume_init()
        }
    }
}

#[test]
fn bash_cannot_open_ryuzis_controlling_terminal() {
    let dirs = FreshDirs::new();
    let script = dirs.harness().join("bash.sse");
    // Redirecting stdin alone still lets an interactive shell take over /dev/tty.
    let input = serde_json::json!({
        "command": "if ( : </dev/tty ) 2>/dev/null; then echo attached; else echo detached; fi > result"
    });
    std::fs::write(
        &script,
        common::mock::tool_use_script("msg_1", "toolu_1", "Bash", &input.to_string()),
    )
    .unwrap();
    let mock = common::mock::MockProvider::start_with(
        dirs.harness(),
        &[
            "--queue-events",
            script.to_str().unwrap(),
            "--reply",
            "finished",
        ],
    );
    let mut cli = dirs.command(&["--yolo", "-p", "Check the terminal."]);
    cli.env("ANTHROPIC_API_KEY", "sk-ant-mock-not-a-real-key")
        .env("ANTHROPIC_MODEL", "claude-opus-5-5")
        .env("ANTHROPIC_BASE_URL", mock.base_url());
    let mut tty = Terminal::launch(&dirs, cli, true);
    tty.read_until("finished");
    assert_eq!(
        std::fs::read_to_string(dirs.workspace.join("result")).unwrap(),
        "detached\n"
    );
}

#[test]
fn continuing_a_dialog_restores_single_key_input() {
    let dirs = FreshDirs::new();
    // Keep the session leader alive to inspect the terminal after Ryuzi exits.
    let mut shell = dirs.command_of(
        "/bin/sh",
        &[
            "-c",
            r#""$RYUZI_EXE" --yolo && echo closed && read -r line"#,
        ],
    );
    shell.env("RYUZI_EXE", env!("CARGO_BIN_EXE_ryuzi"));
    let mut tty = Terminal::launch(&dirs, shell, true);
    tty.read_until("cancel");
    let mut modes = tty.modes();
    let cooked = libc::ICANON | libc::ECHO | libc::ISIG;
    assert_eq!(modes.c_lflag & cooked, 0);
    // Reproduce the shell restoring its line discipline before continuing the job.
    modes.c_lflag |= cooked;
    // SAFETY: modes came from this slave. setsid isolated the child process group.
    unsafe {
        assert_eq!(
            libc::tcsetattr(tty.slave.as_raw_fd(), libc::TCSANOW, &modes),
            0
        );
        assert_eq!(libc::killpg(tty.job.0.id() as _, libc::SIGCONT), 0);
    }
    let end = Instant::now() + Duration::from_secs(5);
    while tty.modes().c_lflag & cooked != 0 {
        assert!(
            Instant::now() < end,
            "terminal still in canonical mode after SIGCONT"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    tty.master.write_all(b"\x1b").unwrap();
    tty.read_until("closed");
    assert_eq!(tty.modes().c_lflag & cooked, cooked);
}

/// A key typed after `fg` can arrive before Ryuzi has the terminal back from the shell's line mode.
/// Whether Ryuzi already waits for input by then is a race, so several launches try it.
#[test]
fn a_key_typed_in_line_mode_reaches_the_dialog_that_continues() {
    for _ in 0..5 {
        let dirs = FreshDirs::new();
        let launch = r#""$RYUZI_EXE" --yolo && echo closed"#;
        let mut shell = dirs.command_of("/bin/sh", &["-c", launch]);
        shell.env("RYUZI_EXE", env!("CARGO_BIN_EXE_ryuzi"));
        let mut tty = Terminal::launch(&dirs, shell, true);
        tty.read_until("cancel");
        let mut modes = tty.modes();
        modes.c_lflag |= libc::ICANON | libc::ECHO | libc::ISIG;
        // SAFETY: modes came from this slave.
        let set = unsafe { libc::tcsetattr(tty.slave.as_raw_fd(), libc::TCSANOW, &modes) };
        assert_eq!(set, 0);
        tty.master.write_all(b"\x1b").unwrap();
        // SAFETY: setsid isolated the child process group.
        assert_eq!(
            unsafe { libc::killpg(tty.job.0.id() as _, libc::SIGCONT) },
            0
        );
        tty.read_until("closed");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn foregrounding_a_background_launch_opens_the_dialog() {
    let dirs = FreshDirs::new();
    let mut shell = dirs.command_of("/bin/zsh", &["-fi"]);
    shell
        .env("RYUZI_EXE", env!("CARGO_BIN_EXE_ryuzi"))
        .env("PS1", "ready> ");
    let mut tty = Terminal::launch(&dirs, shell, true);
    tty.read_until("ready>");
    tty.master.write_all(b"\"$RYUZI_EXE\" --yolo &\r").unwrap();
    tty.read_until("suspended (tty output)");
    tty.master.write_all(b"fg %1\r").unwrap();
    tty.read_until("cancel");
    assert_eq!(tty.modes().c_lflag & (libc::ICANON | libc::ECHO), 0);
    tty.master.write_all(b"\x1b").unwrap();
    tty.read_until("ready>");
}

#[test]
fn continuing_without_a_controlling_terminal_reports_the_error() {
    let dirs = FreshDirs::new();
    let mut tty = Terminal::launch(&dirs, dirs.command(&["--yolo"]), false);
    tty.read_until("cancel");
    // SAFETY: signal only this child. Its stdin is a tty but setsid left
    // the job without a controlling terminal for tcgetpgrp.
    assert_eq!(unsafe { libc::kill(tty.job.0.id() as _, libc::SIGCONT) }, 0);
    tty.read_until(&io::Error::from_raw_os_error(libc::ENOTTY).to_string());
}
