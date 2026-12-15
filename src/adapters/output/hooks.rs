//! Print mode's user settings command hooks (ADRs 0046 and 0052).
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::process::{Child, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{journal::Entrypoint, settings, tools};
use crate::application::hooks::{Blocked, Context, Hook, Input, Outcome, Progress, PromptHooks};
use crate::application::retry::Interrupt;

struct Handler {
    command: String,
    timeout: Duration,
}

#[derive(Default)]
pub struct Commands {
    startup: Vec<Handler>,
    prompt: Vec<Handler>,
    bash: Option<std::path::PathBuf>,
}

impl Commands {
    /// Never use merged settings here. Only the user's own file can start a process.
    pub fn user() -> Self {
        settings::user_settings_file()
            .and_then(|file| fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .map_or_else(Self::default, |settings| Self::from_settings(&settings))
    }

    fn from_settings(settings: &Value) -> Self {
        if settings["disableAllHooks"] == true {
            return Self::default();
        }
        let startup = handlers(&settings["hooks"]["SessionStart"], true);
        let prompt = handlers(&settings["hooks"]["UserPromptSubmit"], false);
        let bash = if startup.is_empty() && prompt.is_empty() {
            None
        } else {
            tools::find_bash(|key| env::var(key).ok())
        };
        Self {
            startup,
            prompt,
            bash,
        }
    }
}

fn handlers(groups: &Value, startup: bool) -> Vec<Handler> {
    let mut commands = Vec::new();
    for group in groups.as_array().into_iter().flatten() {
        if startup
            && group
                .get("matcher")
                .is_some_and(|m| !matches!(m.as_str(), Some("" | "*" | "startup")))
        {
            continue;
        }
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
    commands
}

impl PromptHooks for Commands {
    fn run(
        &mut self,
        input: &Input<'_>,
        interrupt: &Interrupt,
        report: &mut dyn FnMut(Progress<'_>),
    ) -> Result<Vec<Context>, Blocked> {
        let mut contexts = Vec::new();
        let startup = matches!(input.hook, Hook::SessionStart);
        let handlers = if startup { &self.startup } else { &self.prompt };
        if handlers.is_empty() || interrupt.is_set() {
            return Ok(contexts);
        }
        let Some(bash) = &self.bash else {
            // Shell discovery is shared by both events and every Turn of this run.
            self.startup.clear();
            self.prompt.clear();
            report(Progress::NoShell);
            return Ok(contexts);
        };
        let mut stdin = json!({
            "session_id":input.session_id,
            "transcript_path":input.transcript_path.to_string_lossy(),
            "cwd":input.cwd.to_string_lossy()
        });
        let env_dir = match input.hook {
            Hook::SessionStart => {
                stdin["hook_event_name"] = json!("SessionStart");
                stdin["source"] = json!("startup");
                let dir = input.profile.join("session-env").join(input.session_id);
                let _ = fs::create_dir_all(&dir);
                Some(dir)
            }
            Hook::UserPromptSubmit {
                prompt_id,
                mode,
                prompt,
            } => {
                stdin["prompt_id"] = json!(prompt_id);
                stdin["permission_mode"] = json!(mode.name());
                stdin["hook_event_name"] = json!("UserPromptSubmit");
                stdin["prompt"] = json!(prompt);
                None
            }
        };
        let stdin = format!("{stdin}\n");
        for (index, handler) in handlers.iter().enumerate() {
            if interrupt.is_set() {
                break;
            }
            let mut command = tools::child_command(bash, None);
            command
                .args(["-c", &handler.command])
                .current_dir(input.cwd)
                .env("RYUZI", "1")
                .env("RYUZI_ENTRYPOINT", Entrypoint::Print.name())
                .env(
                    "RYUZI_PROJECT_DIR",
                    input.cwd.to_string_lossy().replace('\\', "/"),
                )
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            if let Some(dir) = &env_dir {
                command.env(
                    "RYUZI_ENV_FILE",
                    dir.join(format!("sessionstart-hook-{index}.sh")),
                );
            }
            report(Progress::Started);
            let output = match invoke(command, stdin.as_bytes(), handler.timeout, interrupt) {
                Ok(output) => output,
                Err(error) => {
                    let outcome = if error.kind() == io::ErrorKind::Interrupted {
                        Outcome::Cancelled
                    } else {
                        Outcome::Error
                    };
                    report(Progress::Finished {
                        stdout: "",
                        stderr: "",
                        exit_code: 1,
                        outcome,
                    });
                    continue;
                }
            };
            let exit_code = output.status.code().unwrap_or(1);
            let stderr = String::from_utf8_lossy(&output.stderr);
            report(Progress::Finished {
                stdout: &String::from_utf8_lossy(&output.stdout),
                stderr: &stderr,
                exit_code,
                outcome: if exit_code == 0 {
                    Outcome::Success
                } else {
                    Outcome::Error
                },
            });
            match exit_code {
                0 => contexts.extend(
                    std::str::from_utf8(&output.stdout)
                        .ok()
                        .and_then(|text| context(text, startup)),
                ),
                2 if !startup => {
                    return Err(Blocked {
                        command: handler.command.clone(),
                        stderr: stderr.into_owned(),
                    })
                }
                _ => {}
            }
        }
        Ok(contexts)
    }
}

fn context(output: &str, startup: bool) -> Option<Context> {
    let text = output.trim();
    if text.is_empty() {
        return None;
    }
    if text.starts_with(['{', '[']) {
        if startup {
            return None;
        }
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
        .unwrap_or(output);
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
        assert_eq!(commands.prompt.len(), 2);
        assert_eq!(commands.prompt[0].timeout, Duration::from_secs(600));
        assert_eq!(commands.prompt[1].timeout, Duration::from_secs(2));
    }

    #[test]
    fn hook_no_shell_only_once_for_runnable_commands() {
        let scratch = Scratch::new("hook-no-shell");
        let mut commands = Commands::from_settings(&json!({"hooks":{
            "SessionStart":[{"hooks":[{"type":"command","command":"unused"}]}],
            "UserPromptSubmit":[{"hooks":[{"type":"command","command":"unused"}]}]
        }}));
        commands.bash = None;
        let mut notices = 0;
        let prompt = Hook::UserPromptSubmit {
            prompt_id: "p",
            mode: Mode::Default,
            prompt: "test",
        };
        for hook in [Hook::SessionStart, prompt, prompt] {
            let input = Input {
                hook,
                session_id: "s",
                cwd: &scratch.0,
                profile: &scratch.0,
                transcript_path: &scratch.0.join("s.jsonl"),
            };
            let mut report = |progress: Progress<'_>| {
                assert!(matches!(progress, Progress::NoShell));
                notices += 1;
            };
            commands
                .run(&input, &Interrupt::default(), &mut report)
                .unwrap();
            Commands::default()
                .run(&input, &Interrupt::default(), &mut report)
                .unwrap();
        }
        assert_eq!(notices, 1);
        assert!(!scratch.0.join("session-env").exists());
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
        let mut commands = Commands::from_settings(&json!({"hooks":{"UserPromptSubmit":[{"hooks":[
            {"type":"command","command":"bash hook.sh","timeout":10}
        ]}]}}));
        let event = Input {
            session_id: "s",
            transcript_path: &cwd.join("s.jsonl"),
            cwd,
            profile: cwd,
            hook: Hook::UserPromptSubmit {
                prompt_id: "p",
                mode: Mode::Default,
                prompt: "hello",
            },
        };
        let interrupt = Interrupt::default();
        let start = Instant::now();
        thread::scope(|s| {
            let hook = s.spawn(|| commands.run(&event, &interrupt, &mut |_| {}));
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
