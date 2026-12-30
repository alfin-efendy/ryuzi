//! Additional spellings for deny and ask rules (cd401afb-51a7-4f96-8bbd-8adcfd54732a,
//! group 1). Keep these out of the readings used to grant permission.

use super::shell_words;

pub(super) fn bare_commands(part: &str) -> Vec<String> {
    let words = shell_words(part);
    let mut commands = Vec::new();
    for wide in [false, true] {
        if let Some(command) = bare(&words, wide) {
            if command != part && !commands.contains(&command) {
                commands.push(command);
            }
        }
    }
    commands
}

// chunk-rxtat9x4.js, oM. Only the extension ignores case.
pub(super) fn name(word: &str) -> &str {
    let file = word.rsplit(['/', '\\']).next().unwrap();
    match file.rsplit_once('.') {
        Some((stem, ext)) if ext.eq_ignore_ascii_case("exe") => stem,
        _ => file,
    }
}

fn assignment(word: &str) -> bool {
    let Some((key, _)) = word.split_once('=') else {
        return false;
    };
    let key = key.strip_suffix('+').unwrap_or(key);
    key.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
        && key.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric())
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

// chunk-apeq4vjx.js, zgt and Tht. A duration is mandatory.
fn timeout(args: &[&str]) -> Option<usize> {
    let value = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_.+-".contains(&c))
    };
    let mut i = 0;
    while let Some(&arg) = args.get(i) {
        match arg {
            "--foreground" | "--preserve-status" | "--verbose" | "-v" => i += 1,
            "--kill-after" | "--signal" | "-k" | "-s" if value(args.get(i + 1)?) => i += 2,
            "--" => {
                i += 1;
                break;
            }
            _ if ["--kill-after=", "--signal=", "-s", "-k"]
                .iter()
                .any(|prefix| arg.strip_prefix(prefix).is_some_and(value)) =>
            {
                i += 1
            }
            _ => break,
        }
    }
    let duration = *args.get(i)?;
    let number = duration
        .strip_suffix(['s', 'm', 'h', 'd'])
        .unwrap_or(duration);
    let valid = match number.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(number),
    };
    valid.then_some(i + 1)
}

// Options taking the next argument, from dUr in chunk-apeq4vjx.js.
fn options(wrapper: &str) -> Option<&'static str> {
    Some(match wrapper {
        "env" => "-u -C --unset --chdir",
        "sudo" => "-u -g -U -C -D -h -p -r -R -t -T --user --group --other-user --close-from \
                   --chdir --host --prompt --role --chroot --type --command-timeout -a --auth-type",
        "doas" => "-a -u -C",
        "pkexec" => "--user",
        "watch" => "-n --interval --equexit",
        "ionice" => "-c -n -p -P -u --class --classdata --pid --pgid --uid",
        "taskset" => "-c --cpu-list",
        "chrt" => "-p --pid -T -P -D --sched-runtime --sched-period --sched-deadline",
        "strace" => "-e -o -p -s -E -P -S -a -b -I -u -X -O -U --output --trace --expr --attach \
                     --string-limit --env --trace-path --columns --user --interruptible --detach-on \
                     --const-print-style --summary-sort-by --summary-syscall-overhead --summary-columns",
        "ltrace" => "-a -A -e -l -n -o -p -s -u -x -D -F --align --config --debug --indent \
                     --library --output --string-max -w --where",
        "flock" => "-w -E --timeout --wait --conflict-exit-code",
        "script" => "-E -T -m -o -O -B -I --echo --log-timing --logging-format --output-limit \
                     --log-out --log-io --log-in",
        "unshare" => "-R -w -S -G --setuid --setgid --root --wd --propagation --setgroups \
                      --monotonic --boottime",
        "nsenter" => "-t -S -G --target --setuid --setgid",
        "sandbox-exec" => "-f -n -p -D",
        "exec" => "-a",
        "setsid" | "command" | "builtin" | "noglob" | "nocorrect" => "",
        _ => return None,
    })
}

fn positional(wrapper: &str, arg: &str) -> bool {
    match wrapper {
        "flock" | "script" => true,
        "chrt" => digits(arg),
        "taskset" => {
            digits(arg)
                || arg
                    .strip_prefix("0x")
                    .or_else(|| arg.strip_prefix("0X"))
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit()))
        }
        _ => false,
    }
}

enum Skip<'a> {
    Words(usize),
    Command(&'a str),
}

fn arguments<'a>(
    wrapper: &str,
    args: &[&'a str],
    wide: bool,
    chdir: &mut Option<String>,
) -> Option<Skip<'a>> {
    let mut i = 0;
    match wrapper {
        "time" | "nohup" => {
            i = usize::from(wrapper == "time" && args.first() == Some(&"-p"));
            if args
                .get(i)
                .is_some_and(|arg| arg.starts_with('-') && *arg != "--")
            {
                return None;
            }
        }
        "timeout" => return timeout(args).map(Skip::Words),
        "nice" => match args {
            ["-n", n, ..] if digits(n.strip_prefix('-').unwrap_or(n)) => i = 2,
            [n, ..] if n.strip_prefix('-').is_some_and(digits) => i = 1,
            _ => {}
        },
        // CA and p4 cover stdbuf and the xargs prefix separately from dUr.
        "stdbuf" => {
            while args.get(i).is_some_and(|arg| {
                matches!(arg.as_bytes(), [b'-', b'i' | b'o' | b'e', _, ..])
                    && arg[2..]
                        .bytes()
                        .all(|c| matches!(c, b'L' | b'N' | b'0'..=b'9'))
            }) {
                i += 1;
            }
            if i == 0 {
                return None;
            }
        }
        "xargs" => return Some(Skip::Words(0)),
        _ => return general_arguments(wrapper, args, wide, chdir),
    }
    Some(Skip::Words(i + usize::from(args.get(i) == Some(&"--"))))
}

// tRt's wide pass also recognizes combined short flags and more assignments.
fn takes_value(flags: &str, arg: &str, wide: bool) -> bool {
    if flags.split_ascii_whitespace().any(|f| f == arg) {
        return true;
    }
    let letters = &arg[1..];
    if !wide || !letters.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    let takes = |c: char| {
        flags
            .split_ascii_whitespace()
            .any(|f| f.len() == 2 && f.ends_with(c))
    };
    letters
        .find(takes)
        .is_some_and(|at| at + 1 == letters.len())
}

fn general_arguments<'a>(
    wrapper: &str,
    args: &[&'a str],
    wide: bool,
    chdir: &mut Option<String>,
) -> Option<Skip<'a>> {
    let flags = options(wrapper)?;
    let embedded: &[&str] = match wrapper {
        "env" => &["-S", "--split-string"],
        "flock" | "script" => &["-c", "--command"],
        _ => &[],
    };
    let mut skipped = false;
    let mut i = 0;
    while let Some(&arg) = args.get(i) {
        if arg == "--" {
            i += 1;
            if !skipped && i + 1 < args.len() && positional(wrapper, args[i]) {
                skipped = true;
                i += 1;
                continue;
            }
            break;
        }
        for &option in embedded {
            let value = if arg == option {
                i += 1;
                Some(*args.get(i)?)
            } else if let Some(rest) = arg.strip_prefix(option) {
                rest.strip_prefix('=')
                    .or_else(|| (option.len() == 2).then_some(rest))
            } else {
                None
            };
            if let Some(text) = value.filter(|s| !s.trim().is_empty()) {
                return Some(Skip::Command(text));
            }
        }
        if arg.starts_with('-')
            && !(arg == "-" && matches!(wrapper, "chrt" | "taskset" | "flock" | "script"))
        {
            let letters = &arg[1..];
            // FBr's directory options. Qce names the option as written.
            // Keep unwrapping for deny and ask rules on the inner command.
            if wrapper == "env"
                && chdir.is_none()
                && (arg == "--chdir" || arg.starts_with("--chdir=") || arg.starts_with("-C"))
            {
                *chdir = Some(arg.into());
            }
            if wrapper == "command"
                && letters.contains(['v', 'V'])
                && letters.chars().all(|c| matches!(c, 'p' | 'v' | 'V'))
            {
                return None;
            }
            i += 1 + usize::from(takes_value(flags, arg, wide));
        } else if (wrapper == "env" && assignment(arg))
            || (wide
                && (wrapper == "env" || wrapper == "sudo" && !arg.starts_with('/'))
                && arg.contains('='))
        {
            i += 1;
        } else if !skipped && i + 1 < args.len() && positional(wrapper, arg) {
            skipped = true;
            i += 1;
        } else {
            break;
        }
    }
    Some(Skip::Words(i))
}

/// Whether a rule for the words of `prefix` ends in a wrapper's own words (`env A=x`,
/// `timeout 5`, `sudo`), so that it allows any command after them. A prompt leaves such a rule
/// out of its offer; this grants nothing.
pub fn ends_in_wrapper(prefix: &str) -> bool {
    let words = shell_words(prefix);
    [false, true].into_iter().any(|wide| {
        unwrapped(&words, wide).is_some_and(|command| {
            options(&command.name).is_some()
                || matches!(
                    command.name.as_str(),
                    "time" | "nohup" | "timeout" | "nice" | "stdbuf" | "xargs"
                )
        })
    })
}

fn bare(words: &[String], wide: bool) -> Option<String> {
    let command = unwrapped(words, wide)?;
    let mut text = command.name;
    for word in command.args {
        text.push(' ');
        text.push_str(&word);
    }
    Some(text)
}

pub(super) struct Command {
    pub name: String,
    pub args: Vec<String>,
    pub env_chdir: Option<String>,
}

/// Keep argument boundaries when checking paths through a wrapper.
pub(super) fn unwrapped(words: &[String], wide: bool) -> Option<Command> {
    let mut argv: Vec<_> = words.iter().map(String::as_str).collect();
    let mut rest = argv.as_slice();
    let mut chdir = None;
    loop {
        let (&first, args) = rest.split_first()?;
        if assignment(first) {
            rest = args;
            continue;
        }
        let command = name(first);
        match arguments(command, args, wide, &mut chdir) {
            Some(Skip::Words(n)) if n < args.len() => rest = &args[n..],
            Some(Skip::Command(text)) => {
                argv = text.split_whitespace().collect();
                rest = &argv;
            }
            _ => {
                return Some(Command {
                    name: command.into(),
                    args: args.iter().map(|s| (*s).to_owned()).collect(),
                    env_chdir: chdir,
                });
            }
        }
    }
}
