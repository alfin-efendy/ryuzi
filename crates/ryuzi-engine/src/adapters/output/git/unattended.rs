//! git started so that it asks nobody, for a worktree's fetch and a marketplace's clone: the
//! variables and settings that keep git, a credential manager and ssh from asking a person, and a
//! run that ends git and everything it started when it takes too long or is no longer wanted.

use std::env;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::adapters::output::tools;

/// How long a run goes on at most before it is looked at again.
const MOST_PAUSE: Duration = Duration::from_millis(10);

/// `program` with `args` in `dir`, started so that it asks nobody, as the reference starts the git
/// of a fetch (chunk-61syjq9n.js `_Ee`, which chunk-nxp9v23a.js `d6o` hands to each fetch; by
/// static reading). The shell owns the console and its screen: what git, Git Credential
/// Manager or ssh asks of a console is asked on a console of its own that nobody sees, and
/// what they would ask of a person fails. A credential that git can get without asking still
/// works. The reference gives `GIT_TERMINAL_PROMPT=0` to each git it runs and the rest to its
/// fetches; every call here gets all of them, which a call that never reaches a remote does not
/// notice.
pub(in crate::adapters::output) fn command(program: &Path, dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // An empty askpass program is set, not absent: it also overrides `core.askPass`.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ASKPASS", "")
        .env("GCM_INTERACTIVE", "never");
    // The credential manager's setting too, after the configuration entries already given.
    let count = env::var("GIT_CONFIG_COUNT")
        .ok()
        .and_then(|count| count.trim().parse::<usize>().ok())
        .unwrap_or(0);
    command
        .env("GIT_CONFIG_COUNT", count.saturating_add(1).to_string())
        .env(format!("GIT_CONFIG_KEY_{count}"), "credential.interactive")
        .env(format!("GIT_CONFIG_VALUE_{count}"), "false");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    command
}

/// Why a run has no result of its own.
#[derive(Debug)]
pub(in crate::adapters::output) enum Unfinished {
    /// It was ended after its limit; what it had said on stderr by then.
    TimedOut(String),
    /// It was ended because `stopped` said so.
    Stopped,
    /// It was ended because it wrote more to stdout than [`run_capped`] lets it.
    Overflowed,
    /// It could not be started or waited for.
    Failed(io::Error),
}

/// Runs a [`command`] to its end. It and what it started, such as ssh and git's transport
/// programs, are ended when it has not finished after `limit` or `stopped` says so, and none of
/// them goes on asking a console that nobody sees.
pub(in crate::adapters::output) fn run(
    command: Command,
    limit: Duration,
    stopped: &dyn Fn() -> bool,
) -> Result<Output, Unfinished> {
    run_to_end(command, limit, None, false, stopped)
}

/// Runs `command` as [`run`] does, for one of many short ones in a row. This one runs from its
/// start and joins the job that ends it right after: a process that ends just when it starts
/// another one leaves that one behind, and one that waits to be let run would wait for good.
pub(in crate::adapters::output) fn run_at_once(
    command: Command,
    limit: Duration,
    stopped: &dyn Fn() -> bool,
) -> Result<Output, Unfinished> {
    run_to_end(command, limit, None, true, stopped)
}

/// Runs `command` as [`run`] does, also ends it once it wrote more than `most` bytes to stdout, and
/// ends what it left running when it is done.
pub(in crate::adapters::output) fn run_capped(
    command: Command,
    limit: Duration,
    most: usize,
    stopped: &dyn Fn() -> bool,
) -> Result<Output, Unfinished> {
    run_to_end(command, limit, Some(most), false, stopped)
}

/// Runs `command` as [`run_at_once`] does and also ends it once it wrote more than `most` bytes to
/// stdout: for a git that starts no other program. To look for what a process left running takes as
/// long as such a git, and is left out. One that is stopped by now is not started.
pub(in crate::adapters::output) fn run_alone(
    command: Command,
    limit: Duration,
    most: usize,
    stopped: &dyn Fn() -> bool,
) -> Result<Output, Unfinished> {
    if stopped() {
        return Err(Unfinished::Stopped);
    }
    run_to_end(command, limit, Some(most), true, stopped)
}

fn run_to_end(
    mut command: Command,
    limit: Duration,
    most: Option<usize>,
    at_once: bool,
    stopped: &dyn Fn() -> bool,
) -> Result<Output, Unfinished> {
    // A job on Windows, a process group elsewhere, where every process runs from its start.
    #[cfg(windows)]
    let job = {
        if !at_once {
            tools::job::suspended_without_window(&mut command);
        }
        tools::job::Job::new()
    };
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let _ = at_once;
        command.process_group(0);
    }
    let mut child = command.spawn().map_err(Unfinished::Failed)?;
    #[cfg(windows)]
    {
        let joined = match at_once {
            // One that has ended by now can join no job.
            true => job.join(&child).or_else(|error| match child.try_wait() {
                Ok(Some(_)) => Ok(()),
                _ => Err(error),
            }),
            false => job.start(&child),
        };
        if let Err(error) = joined {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Unfinished::Failed(io::Error::other(error)));
        }
    }
    #[cfg(unix)]
    let group = child.id() as libc::pid_t;
    let end = || {
        #[cfg(windows)]
        job.end();
        #[cfg(unix)]
        let _ = tools::job::end_group(group);
    };
    let overflowed = Arc::new(AtomicBool::new(false));
    let stdout = drain(child.stdout.take(), most, overflowed.clone());
    let stderr = drain(child.stderr.take(), None, Arc::default());
    let started = Instant::now();
    let deadline = started + limit;
    // Looks more often at first, so that a short run is not waited for long after its end.
    let pause = || (started.elapsed() / 16).clamp(Duration::from_millis(1), MOST_PAUSE);
    let status = loop {
        let status = child.try_wait().map_err(Unfinished::Failed)?;
        if let Some(status) = status {
            break status;
        }
        let stop = stopped();
        let over = overflowed.load(Ordering::SeqCst);
        if !stop && !over && Instant::now() < deadline {
            thread::sleep(pause());
            continue;
        }
        end();
        let _ = child.kill();
        let _ = child.wait();
        return Err(match (stop, over) {
            (true, _) => Unfinished::Stopped,
            (false, true) => Unfinished::Overflowed,
            (false, false) => Unfinished::TimedOut(
                String::from_utf8_lossy(&stderr.join().unwrap_or_default()).into_owned(),
            ),
        });
    };
    if most.is_some() && !at_once {
        end();
    }
    let stdout = stdout.join().unwrap_or_default();
    if overflowed.load(Ordering::SeqCst) {
        return Err(Unfinished::Overflowed);
    }
    Ok(Output {
        status,
        stdout,
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// Reads `pipe` to its end on a thread of its own, so that git never waits on a full pipe. Past
/// `most` bytes it sets `overflowed` and keeps nothing more.
fn drain<R: Read + Send + 'static>(
    pipe: Option<R>,
    most: Option<usize>,
    overflowed: Arc<AtomicBool>,
) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let Some(mut pipe) = pipe else {
            return bytes;
        };
        let Some(most) = most else {
            let _ = pipe.read_to_end(&mut bytes);
            return bytes;
        };
        let _ = pipe.by_ref().take(most as u64 + 1).read_to_end(&mut bytes);
        if bytes.len() > most {
            overflowed.store(true, Ordering::SeqCst);
            let _ = io::copy(&mut pipe, &mut io::sink());
        }
        bytes
    })
}

/// The `GIT_SSH_COMMAND` of a fetch whose ssh must not wait for a person, or `None` when ssh is
/// left as it is. It is the command git would run ssh with, and a flag after it: `-o BatchMode=yes`
/// for ssh, `-batch` for plink (unless it has it), nothing for a program that is neither. As the
/// reference composes it (chunk-61syjq9n.js `yic`, `f6n`, `de`, `nn`, `en`; by static reading),
/// the command is the first that is not blank of `command` (`GIT_SSH_COMMAND`), what `configured`
/// reads of `core.sshCommand`, `program` (`GIT_SSH`, as one shell word) and `ssh`; a command that
/// is only blanks, in either variable, leaves ssh as it is. `variant` is `GIT_SSH_VARIANT`. The
/// program is `ssh` as git's own search finds it, where the reference gives the path it found.
pub(in crate::adapters::output) fn unattended_ssh(
    command: Option<&str>,
    program: Option<&str>,
    variant: Option<&str>,
    configured: impl FnOnce() -> Option<String>,
) -> Option<String> {
    let given = match command {
        Some(command) if command.trim().is_empty() => return None,
        Some(command) => Some(command.to_owned()),
        None => match configured() {
            Some(configured) if configured.trim().is_empty() => return None,
            configured => configured,
        },
    };
    let program = program.filter(|program| !program.trim().is_empty());
    let (chosen, named) = match (&given, program) {
        (Some(command), _) => (command.clone(), Some(first_word(command).to_owned())),
        (None, Some(program)) => (shell_word(program), Some(program.to_owned())),
        (None, None) => ("ssh".to_owned(), None),
    };
    // What the program is: GIT_SSH_VARIANT decides when it says something other than `auto`.
    let flag = match named.as_deref() {
        None => Some("-o BatchMode=yes"),
        Some(named) => match variant {
            Some(variant) if variant != "auto" => match variant {
                "plink" => Some("-batch"),
                "putty" | "tortoiseplink" | "simple" => None,
                _ => Some("-o BatchMode=yes"),
            },
            _ => match program_name(named).as_str() {
                "ssh" => Some("-o BatchMode=yes"),
                "plink" => Some("-batch"),
                _ => None,
            },
        },
    }?;
    if flag == "-batch" && has_batch(&chosen) {
        return None;
    }
    Some(format!("{chosen} {flag}"))
}

/// The first word of a command line as the reference reads it (`on`): one in double or single
/// quotes without them, or up to the first blank.
fn first_word(command: &str) -> &str {
    let command = command.trim();
    for quote in ['"', '\''] {
        if let Some((word, _)) = command
            .strip_prefix(quote)
            .and_then(|rest| rest.split_once(quote))
        {
            return word;
        }
    }
    command.split_whitespace().next().unwrap_or_default()
}

/// What a program is called, as the reference tells `ssh` from `plink` (`Ke`): the name of its
/// file in either kind of path, in lower case and without `.exe`.
fn program_name(program: &str) -> String {
    let program = program.trim().replace('\\', "/");
    let name = program
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).to_owned()
}

/// Whether the arguments of a command line, after its program, have `-batch` (`rn`).
fn has_batch(command: &str) -> bool {
    let command = command.trim();
    // The program's end: after its closing quote, or at the first blank.
    let program = ['"', '\'']
        .into_iter()
        .find_map(|quote| Some(command.strip_prefix(quote)?.find(quote)? + 2))
        .unwrap_or_else(|| command.find(char::is_whitespace).unwrap_or(command.len()));
    command[program..]
        .split_whitespace()
        .any(|word| word == "-batch")
}

/// One word for a shell (`Jo`): as it is when it holds only plain characters, else in single
/// quotes.
fn shell_word(word: &str) -> String {
    let plain = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_./:=@+,-".contains(c));
    if plain {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r#"'"'"'"#))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;
    use crate::adapters::output::tools::job::tests::{assert_ended, starting, STARTING};

    #[test]
    fn a_stopped_run_ends_what_it_starts_at_that_moment() {
        let scratch = Scratch::new("unattended-starting");
        let command = command(Path::new("/bin/sh"), &scratch.0, &["-c", STARTING]);
        let stop = AtomicBool::new(false);
        let group = thread::scope(|scope| {
            let group = scope.spawn(|| {
                let group = starting(&scratch.0);
                stop.store(true, Ordering::SeqCst);
                group
            });
            let limit = Duration::from_secs(60);
            let ended = run(command, limit, &|| stop.load(Ordering::SeqCst));
            assert!(matches!(ended, Err(Unfinished::Stopped)), "{ended:?}");
            group.join().unwrap()
        });
        assert_ended(group);
    }
}
