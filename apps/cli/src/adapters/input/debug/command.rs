//! The prompt `/debug` starts (fixtures/terminal/debug-command-120x40.json). The comparator's text
//! is its bundled skill's prose, so the words here are Ryuzi's own and carry the facts the
//! recording lists (ADR 0025): whether logging was just turned on, the log's path, its size and
//! last lines or that it has no file yet, the issue, and the settings files. It leaves out the
//! comparator's advice to restart with `--debug`, since Ryuzi's shell has no such launch option
//! (the fixture's notes), as it leaves out the daemon and the documentation subagent.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::adapters::output::profile;

/// Dropping this guard closes the writer when the shell changes Sessions.
pub struct SessionLog {
    pub path: PathBuf,
    _started: super::Started,
}

impl SessionLog {
    pub fn start(id: &str) -> Option<Self> {
        let path = profile::data_dir()?.join("debug").join(format!("{id}.txt"));
        let options = super::Options {
            on: true,
            ..Default::default()
        };
        let started = super::start(&options, |_| None);
        super::session(id);
        super::proceed();
        Some(Self {
            path,
            _started: started,
        })
    }

    pub fn notice(&self) -> String {
        let path = shown(&self.path, profile::home_dir().as_deref());
        format!("Logging to {path}")
    }
}

/// What the prompt of one `/debug` says.
pub struct Prompt<'a> {
    /// Debug logging was off until this `/debug`.
    pub just_enabled: bool,
    /// The Session's debug log.
    pub log: &'a Path,
    /// The arguments typed after `/debug`.
    pub issue: &'a str,
    /// The user, project and local settings files.
    pub settings: [Option<PathBuf>; 3],
}

/// The lines of the log the prompt shows.
const LAST_LINES: usize = 20;

/// The most of the log's end that is read for its last lines.
const TAIL_BYTES: u64 = 64 * 1024;

/// The issue when `/debug` is typed without one.
const DEFAULT_ISSUE: &str = "The user named no specific problem. Read the debug log and \
                             summarize the errors, warnings and anything else notable in it.";

/// The text of `prompt`.
pub fn text(prompt: &Prompt<'_>) -> String {
    let log = prompt.log.display();
    let mut text = String::from(
        "# Debugging this session\n\nHelp the user find the cause of a problem they meet in \
         this Ryuzi session.\n",
    );
    if prompt.just_enabled {
        text.push_str(&format!(
            "\n## Debug logging turned on now\n\nDebug logging was off in this session until \
             this /debug, so nothing that happened before it is in the log.\n\nTell the user \
             that debug logging now writes to `{log}`, ask them to make the problem happen \
             again, then read the log once more.\n"
        ));
    }
    text.push_str(&format!(
        "\n## The debug log\n\nThis session's debug log is `{log}`.\n\n{}\n\nFor more context, \
         search the whole file for [ERROR] and [WARN] lines.\n",
        log_state(prompt.log)
    ));
    let issue = match prompt.issue.trim() {
        "" => DEFAULT_ISSUE,
        issue => issue,
    };
    text.push_str(&format!("\n## The problem\n\n{issue}\n"));
    text.push_str("\n## Settings files\n\n");
    for (scope, file) in ["user", "project", "local"].iter().zip(&prompt.settings) {
        if let Some(file) = file {
            text.push_str(&format!("* {scope}: {}\n", file.display()));
        }
    }
    text.push_str(&format!(
        "\n## Steps\n\n1. Review the reported problem.\n2. Use Read to inspect the log and its \
         last {LAST_LINES} lines. Use Grep to find [ERROR] and [WARN] entries, stack traces \
         and repeated failures.\n3. Use Glob to locate related files and check relevant \
         settings with Read.\n4. Explain what you found in plain words.\n5. Propose concrete \
         fixes or next steps.\n"
    ));
    text
}

/// What the prompt says of the log at `path`: that it has no file yet, or its size and its last
/// [`LAST_LINES`] parts split at LF, read from its last [`TAIL_BYTES`], angle brackets escaped,
/// in a fence; or why they could not be read.
fn log_state(path: &Path) -> String {
    match tail(path) {
        Ok((size, content)) => {
            let parts: Vec<&str> = content.split('\n').collect();
            let last = parts[parts.len().saturating_sub(LAST_LINES)..]
                .join("\n")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            format!(
                "Log size: {}\n\n### Last {LAST_LINES} lines\n\nAngle brackets in these lines \
                 are written as &lt; and &gt;.\n\n```\n{last}\n```",
                size_text(size)
            )
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => "No log file exists yet.".into(),
        Err(error) => format!("The last {LAST_LINES} lines could not be read: {error}"),
    }
}

/// The size of the file at `path` and the text of its last [`TAIL_BYTES`].
fn tail(path: &Path) -> io::Result<(u64, String)> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(TAIL_BYTES)))?;
    let mut bytes = Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut bytes)?;
    Ok((size, String::from_utf8_lossy(&bytes).into_owned()))
}

/// A size as the comparator writes it: bytes under 1 KiB, else kilobytes, megabytes or
/// gigabytes with one decimal and a trailing '.0' dropped. A value halfway between two tenths
/// rounds up, as the comparator's `toFixed(1)` does, where `{:.1}` would round it to even; the
/// value is a whole number over a power of two, so times ten it is exact.
fn size_text(bytes: u64) -> String {
    let one_decimal = |value: f64| {
        let text = format!("{:.1}", (value * 10.0).round() / 10.0);
        text.trim_end_matches(".0").to_owned()
    };
    let kb = bytes as f64 / 1024.0;
    if kb < 1.0 {
        return format!("{bytes} bytes");
    }
    let mut value = kb;
    for unit in ["KB", "MB"] {
        if one_decimal(value).parse::<f64>().unwrap_or(value) < 1024.0 {
            return format!("{}{unit}", one_decimal(value));
        }
        value /= 1024.0;
    }
    format!("{}GB", one_decimal(value))
}

/// `path` with the home directory `home` written as '~', as the notice shows it.
fn shown(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if !rest.as_os_str().is_empty() => {
            format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display())
        }
        _ => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ryuzi-debug-command-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The recorded sizes: 594 bytes and 7.1KB; and both sides of 1 KiB and 1 MiB, where a value
    /// that rounds to 1024 takes the next unit, as the comparator's size text does
    /// (chunk-6nn04yv7.js).
    #[test]
    fn sizes_are_written_as_recorded() {
        assert_eq!(size_text(594), "594 bytes");
        assert_eq!(size_text(1023), "1023 bytes");
        assert_eq!(size_text(1024), "1KB");
        assert_eq!(size_text(7270), "7.1KB");
        assert_eq!(size_text(1024 * 1024 - 52), "1023.9KB");
        assert_eq!(size_text(1024 * 1024 - 1), "1MB");
        assert_eq!(size_text(1024 * 1024), "1MB");
    }

    /// A size exactly halfway between two tenths rounds up, as the comparator's `toFixed(1)`
    /// does: 1280 bytes is 1.25 KiB and 1310720 bytes is 1.25 MiB.
    #[test]
    fn a_size_halfway_between_two_tenths_rounds_up() {
        assert_eq!(size_text(1280), "1.3KB");
        assert_eq!(size_text(6400), "6.3KB");
        assert_eq!(size_text(1_310_720), "1.3MB");
    }

    #[test]
    #[cfg(windows)]
    fn the_notice_writes_the_home_as_a_tilde() {
        let home = Path::new(r"C:\h");
        assert_eq!(
            shown(Path::new(r"C:\h\profile\debug\s.txt"), Some(home)),
            r"~\profile\debug\s.txt"
        );
        assert_eq!(
            shown(Path::new(r"D:\p\debug\s.txt"), Some(home)),
            r"D:\p\debug\s.txt"
        );
        assert_eq!(shown(Path::new(r"D:\p\s.txt"), None), r"D:\p\s.txt");
    }

    #[test]
    fn a_missing_log_has_no_file_yet() {
        let dir = scratch("missing");
        assert_eq!(log_state(&dir.join("none.txt")), "No log file exists yet.");
        fs::remove_dir_all(dir).unwrap();
    }

    /// A log ending in LF: its last 19 lines and the empty part after the final LF, angle
    /// brackets escaped, in a fence, after the size.
    #[test]
    fn the_last_twenty_parts_are_escaped_in_a_fence() {
        let dir = scratch("tail");
        let log = dir.join("log.txt");
        let lines: Vec<String> = (1..=25).map(|n| format!("line {n} <tag>")).collect();
        let text = format!("{}\n", lines.join("\n"));
        fs::write(&log, &text).unwrap();
        let last: Vec<String> = (7..=25).map(|n| format!("line {n} &lt;tag&gt;")).collect();
        assert_eq!(
            log_state(&log),
            format!(
                "Log size: {} bytes\n\n### Last 20 lines\n\nAngle brackets in these lines are written as &lt; and &gt;.\n\n```\n{}\n\n```",
                text.len(),
                last.join("\n")
            )
        );
        fs::remove_dir_all(dir).unwrap();
    }

    fn prompt(just_enabled: bool, issue: &str) -> String {
        text(&Prompt {
            just_enabled,
            log: Path::new(r"D:\p\debug\s.txt"),
            issue,
            settings: [
                Some(PathBuf::from(r"D:\p\settings.json")),
                Some(PathBuf::from(r"D:\w\.ryuzi\settings.json")),
                Some(PathBuf::from(r"D:\w\.ryuzi\settings.local.json")),
            ],
        })
    }

    #[test]
    fn logging_just_turned_on_has_its_section() {
        let on = prompt(true, "");
        assert!(on.contains("## Debug logging turned on now"), "{on}");
        assert!(on.contains("`D:\\p\\debug\\s.txt`"), "{on}");
        let already = prompt(false, "");
        assert!(
            !already.contains("## Debug logging turned on now"),
            "{already}"
        );
        assert!(already.contains("`D:\\p\\debug\\s.txt`"), "{already}");
    }

    #[test]
    fn the_issue_is_the_arguments_or_the_default() {
        let typed = prompt(false, "the tool call hangs");
        assert!(typed.contains("\nthe tool call hangs\n"), "{typed}");
        assert!(!typed.contains("The user named no specific problem."));
        let default = prompt(false, "");
        assert!(
            default.contains("The user named no specific problem."),
            "{default}"
        );
    }

    #[test]
    fn the_settings_files_are_named() {
        let text = prompt(false, "");
        for file in [
            r"D:\p\settings.json",
            r"D:\w\.ryuzi\settings.json",
            r"D:\w\.ryuzi\settings.local.json",
        ] {
            assert!(text.contains(file), "{text}");
        }
    }

    /// Each `ryuzi …` command line the prompt has the Model suggest is one Ryuzi runs: the shell
    /// has no launch option that turns debug logging on.
    #[test]
    fn the_prompt_suggests_no_command_line_ryuzi_refuses() {
        use crate::adapters::input::cli::{self, Invocation};
        use std::ffi::OsString;
        let text = prompt(true, "");
        for line in text.split('`').filter(|part| part.starts_with("ryuzi ")) {
            let args: Vec<OsString> = line.split_whitespace().skip(1).map(Into::into).collect();
            assert!(
                !matches!(cli::parse(&args), Ok(Invocation::Unsupported)),
                "`{line}` is refused, in {text}"
            );
        }
    }
}
