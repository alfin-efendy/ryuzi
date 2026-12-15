//! Print mode's user settings command hooks (ADRs 0046 and 0052).
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::process::{Child, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{journal::Entrypoint, settings, tools};
use crate::application::hooks::{Blocked, Context, PromptHooks, UserPromptSubmit};
use crate::application::retry::Interrupt;

struct Handler {
    command: String,
    timeout: Duration,
}

pub struct Commands(Vec<Handler>);

impl Commands {
    /// Never use merged settings here. Only the user's own file can start a process.
    pub fn user() -> Self {
        settings::user_settings_file()
            .and_then(|file| fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .map_or_else(
                || Self(Vec::new()),
                |settings| Self::from_settings(&settings),
            )
    }

    fn from_settings(settings: &Value) -> Self {
        let mut commands = Vec::new();
        if settings["disableAllHooks"] != true {
            for group in settings["hooks"]["UserPromptSubmit"]
                .as_array()
                .into_iter()
                .flatten()
            {
                for handler in group["hooks"].as_array().into_iter().flatten() {
                    if handler["type"] != "command" {
                        continue;
                    }
                    if let Some(command) = handler["command"].as_str() {
                        let timeout = handler["timeout"]
                            .as_f64()
                            .and_then(|s| Duration::try_from_secs_f64(s).ok())
                            .unwrap_or(Duration::from_secs(600));
                        commands.push(Handler {
                            command: command.to_owned(),
                            timeout,
                        });
                    }
                }
            }
        }
        Self(commands)
    }
}

impl PromptHooks for Commands {
    fn run(
        &self,
        event: &UserPromptSubmit<'_>,
        interrupt: &Interrupt,
    ) -> Result<Vec<Context>, Blocked> {
        let mut contexts = Vec::new();
        if self.0.is_empty() {
            return Ok(contexts);
        }
        let Some(bash) = tools::find_bash(|key| env::var(key).ok()) else {
            return Ok(contexts);
        };
        let input = json!({
            "session_id":event.session_id,
            "transcript_path":event.transcript_path.to_string_lossy(),
            "cwd":event.cwd.to_string_lossy(),
            "prompt_id":event.prompt_id,
            "permission_mode":event.mode.name(),
            "hook_event_name":"UserPromptSubmit",
            "prompt":event.prompt
        });
        let input = format!("{input}\n");
        for handler in &self.0 {
            if interrupt.is_set() {
                break;
            }
            let mut command = tools::child_command(&bash, None);
            command
                .args(["-c", &handler.command])
                .current_dir(event.cwd)
                .env("RYUZI", "1")
                .env("RYUZI_ENTRYPOINT", Entrypoint::Print.name())
                .env(
                    "RYUZI_PROJECT_DIR",
                    event.cwd.to_string_lossy().replace('\\', "/"),
                )
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            let Ok(output) = invoke(command, input.as_bytes(), handler.timeout, interrupt) else {
                continue;
            };
            match output.status.code() {
                Some(0) => contexts.extend(String::from_utf8(output.stdout).ok().and_then(context)),
                Some(2) => {
                    return Err(Blocked {
                        command: handler.command.clone(),
                        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
                    })
                }
                _ => {}
            }
        }
        Ok(contexts)
    }
}

fn context(output: String) -> Option<Context> {
    let text = output.trim();
    if text.is_empty() {
        return None;
    }
    if text.starts_with(['{', '[']) {
        let json: Value = serde_json::from_str(text).ok()?;
        let specific = &json["hookSpecificOutput"];
        if specific["hookEventName"] != "UserPromptSubmit" {
            return None;
        }
        let additional = specific["additionalContext"].as_str()?;
        return (!additional.is_empty()).then(|| Context::Additional(additional.to_owned()));
    }
    let text = output
        .strip_suffix("\r\n")
        .or_else(|| output.strip_suffix('\n'))
        .unwrap_or(&output);
    Some(Context::Success(text.to_owned()))
}

struct Tree {
    child: Child,
    #[cfg(windows)]
    job: tools::job::Job,
}

impl Tree {
    fn start(mut command: std::process::Command) -> io::Result<Self> {
        #[cfg(windows)]
        let job = {
            // A hook starts only in a job that ends its processes when Ryuzi itself ends.
            let Some(job) = tools::job::Job::strict() else {
                return Err(io::Error::other("no job for the hook's processes"));
            };
            tools::job::suspended_without_window(&mut command);
            job
        };
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        let child = command.spawn()?;
        let tree = Self {
            child,
            #[cfg(windows)]
            job,
        };
        #[cfg(windows)]
        tree.job.start(&tree.child).map_err(io::Error::other)?;
        Ok(tree)
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        // Even a successful shell may have left a child holding one of the pipes.
        #[cfg(windows)]
        self.job.end();
        #[cfg(unix)]
        // SAFETY: process_group(0) made the child's PID its own group ID.
        unsafe {
            libc::killpg(self.child.id() as libc::pid_t, libc::SIGKILL);
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn read(mut pipe: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    pipe.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn invoke(
    command: std::process::Command,
    input: &[u8],
    timeout: Duration,
    interrupt: &Interrupt,
) -> io::Result<Output> {
    #[cfg(unix)]
    let signals = signals::during_hook()?;
    let start = Instant::now();
    let tree = Tree::start(command)?;
    // All three pipes must progress independently. Drop the tree *inside* the
    // scope, before joining even a writer stuck on a hook that never reads.
    thread::scope(move |scope| {
        let mut tree = tree;
        let mut stdin = tree.child.stdin.take().unwrap();
        let stdout = tree.child.stdout.take().unwrap();
        let stderr = tree.child.stderr.take().unwrap();
        thread::Builder::new().spawn_scoped(scope, move || {
            let _ = stdin.write_all(input);
        })?;
        let out = thread::Builder::new().spawn_scoped(scope, move || read(stdout))?;
        let err = thread::Builder::new().spawn_scoped(scope, move || read(stderr))?;
        let status = loop {
            #[cfg(unix)]
            if signals.interrupted() {
                interrupt.set();
            }
            let remaining = timeout.saturating_sub(start.elapsed());
            if interrupt.is_set() || remaining.is_zero() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if let Some(status) = tree.child.try_wait()? {
                break status;
            }
            thread::sleep(remaining.min(Duration::from_millis(10)));
        };
        drop(tree);
        Ok(Output {
            status,
            stdout: out.join().unwrap()?,
            stderr: err.join().unwrap()?,
        })
    })
}

// A separate process group does not receive the terminal's interrupt. While
// the print thread owns a hook, let it reap the group before ending the run.
#[cfg(unix)]
mod signals {
    use std::io;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, OnceLock};

    use signal_hook::flag;

    struct Flags {
        idle: Arc<AtomicBool>,
        interrupted: Arc<AtomicBool>,
    }

    impl Flags {
        fn install() -> io::Result<Self> {
            let idle = Arc::new(AtomicBool::new(true));
            let interrupted = Arc::new(AtomicBool::new(false));
            for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGQUIT] {
                flag::register_conditional_default(signal, idle.clone())?;
                flag::register(signal, interrupted.clone())?;
            }
            Ok(Self { idle, interrupted })
        }
    }

    pub(super) struct Guard(&'static Flags);

    pub(super) fn during_hook() -> io::Result<Guard> {
        static FLAGS: OnceLock<io::Result<Flags>> = OnceLock::new();
        let flags = FLAGS
            .get_or_init(Flags::install)
            .as_ref()
            .map_err(io::Error::other)?;
        flags.interrupted.store(false, Ordering::SeqCst);
        flags.idle.store(false, Ordering::SeqCst);
        Ok(Guard(flags))
    }

    impl Guard {
        pub(super) fn interrupted(&self) -> bool {
            self.0.interrupted.load(Ordering::SeqCst)
        }
    }

    impl Drop for Guard {
        fn drop(&mut self) {
            self.0.idle.store(true, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::domain::permission::Mode;
    use serde_json::json;
    use std::{fs, thread, time::Instant};

    #[test]
    fn prompt_hook_bounds_in_seconds() {
        // pretooluse-hook-bounds-and-json-print.json, sleep660 and sleep8.
        let commands = Commands::from_settings(&json!({"hooks":{"UserPromptSubmit":[{"hooks":[
            {"type":"command","command":"sleep 660"},
            {"type":"command","command":"sleep 8","timeout":2}
        ]}]}}));
        assert_eq!(commands.0.len(), 2);
        assert_eq!(commands.0[0].timeout, Duration::from_secs(600));
        assert_eq!(commands.0[1].timeout, Duration::from_secs(2));
    }

    #[test]
    fn prompt_hook_interrupt_ends_sleeping_child() {
        let scratch = Scratch::new("hook-interrupt");
        let cwd = &scratch.0;
        fs::write(
            cwd.join("hook.sh"),
            "(echo started > child; sleep 2; echo survived > survivor) &\nsleep 8\n",
        )
        .unwrap();
        let commands = Commands(vec![Handler {
            command: "bash hook.sh".into(),
            timeout: Duration::from_secs(10),
        }]);
        let event = UserPromptSubmit {
            session_id: "s",
            transcript_path: &cwd.join("s.jsonl"),
            cwd,
            prompt_id: "p",
            mode: Mode::Default,
            prompt: "hello",
        };
        let interrupt = Interrupt::default();
        let start = Instant::now();
        thread::scope(|s| {
            let hook = s.spawn(|| commands.run(&event, &interrupt));
            while !cwd.join("child").exists()
                && !hook.is_finished()
                && start.elapsed() < Duration::from_secs(4)
            {
                thread::sleep(Duration::from_millis(10));
            }
            interrupt.set();
            assert!(hook.join().unwrap().unwrap().is_empty());
        });
        assert!(cwd.join("child").exists());
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(2200));
        assert!(!cwd.join("survivor").exists());
    }
}
