//! The debug log that `-d`/`--debug [filter]`, `--debug-file <path>`, `-d2e`/`--debug-to-stderr`
//! and the debug variables turn on (fixtures/print/debug-filter-and-file.json,
//! debug-to-stderr.json). Each line is `<ISO time>Z [<LEVEL>] <message>` and LF. The lines go to
//! the `--debug-file` path, else to `RYUZI_DEBUG_LOGS_DIR`, else to `<profile>/debug/<Session
//! ID>.txt`, or to stderr with `-d2e`; never to stdout. A `--debug=<filter>` keeps the messages
//! whose categories it names, and the file is made with the first line kept once the run passed
//! its input checks, with a `latest` link beside it ([`debug_log`] writes them).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, TryLockError};

use regex::Regex;

use crate::adapters::output::debug_log::{self, Sink};
use crate::adapters::output::{process, profile};

pub mod command;

/// What the command line asked of the debug log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// `-d` or `--debug`, with or without a value.
    pub on: bool,
    /// The value of `--debug=<filter>`, the only form that sets a filter.
    pub filter: Option<String>,
    /// `--debug-file <path>`, which turns debug on too.
    pub file: Option<String>,
    /// `-d2e` or `--debug-to-stderr`.
    pub to_stderr: bool,
}

/// A line's level, lowest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    fn name(self) -> &'static str {
        match self {
            Level::Debug => "DEBUG",
            Level::Info => "INFO",
            Level::Warn => "WARN",
            Level::Error => "ERROR",
        }
    }

    fn parse(text: &str) -> Option<Level> {
        match text.trim().to_ascii_lowercase().as_str() {
            "debug" => Some(Level::Debug),
            "info" => Some(Level::Info),
            "warn" => Some(Level::Warn),
            "error" => Some(Level::Error),
            _ => None,
        }
    }
}

/// A category filter: the names it includes, or those it excludes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    names: Vec<String>,
    exclusive: bool,
}

/// The filter of `--debug=<text>`: its comma-separated parts, trimmed, the empty ones dropped.
/// All parts starting with `!` exclude those names; none starting with `!` include them. Both
/// kinds, or no part at all, set no filter.
pub fn parse_filter(text: &str) -> Option<Filter> {
    let parts: Vec<&str> = text
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    let excluded = parts.iter().filter(|part| part.starts_with('!')).count();
    if parts.is_empty() || (excluded != 0 && excluded != parts.len()) {
        return None;
    }
    Some(Filter {
        names: parts
            .iter()
            .map(|part| part.strip_prefix('!').unwrap_or(part).to_lowercase())
            .collect(),
        exclusive: excluded != 0,
    })
}

/// The categories of a message's text, in lower case and without duplicates: an MCP server's
/// `mcp` and name, or the text before a first colon; a leading `[tag]`; `1p` for a 1p event; and
/// a short word between colons.
pub fn categories(message: &str) -> Vec<String> {
    static PATTERNS: OnceLock<[Regex; 4]> = OnceLock::new();
    let [server, prefix, tag, between] = PATTERNS.get_or_init(|| {
        [
            Regex::new(r#"^MCP server ["']([^"']+)["']"#).unwrap(),
            Regex::new(r"^([^:\[]+):").unwrap(),
            Regex::new(r"^\[([^\]]+)]").unwrap(),
            Regex::new(r":\s*([^:]+?)(?:\s+(?:type|mode|status|event))?:").unwrap(),
        ]
    });
    let mut found: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        let name = name.to_lowercase();
        if !found.contains(&name) {
            found.push(name);
        }
    };
    if let Some(name) = server.captures(message) {
        add("mcp");
        add(&name[1]);
    } else if let Some(text) = prefix.captures(message) {
        add(text[1].trim());
    }
    if let Some(name) = tag.captures(message) {
        add(name[1].trim());
    }
    if message.to_lowercase().contains("1p event:") {
        add("1p");
    }
    if let Some(word) = between.captures(message) {
        let word = word[1].trim().to_lowercase();
        if word.encode_utf16().count() < 30 && !word.contains(' ') {
            add(&word);
        }
    }
    found
}

/// Whether `filter` keeps `message`: every message without a filter; with one, a message without
/// a category never; an inclusive filter one category it names, an exclusive one no category it
/// names.
pub fn keeps(filter: Option<&Filter>, message: &str) -> bool {
    let Some(filter) = filter else {
        return true;
    };
    let found = categories(message);
    if found.is_empty() {
        return false;
    }
    let named = found.iter().any(|name| filter.names.contains(name));
    named != filter.exclusive
}

/// Whether a variable's value turns something on.
pub(super) fn truthy(value: Option<String>) -> bool {
    value.is_some_and(|value| super::variable::yes_or_no(&value) == Some(true))
}

/// Which lines the log keeps: those its filter keeps, at its lowest level or above.
struct Rules {
    filter: Option<Filter>,
    lowest: Level,
}

/// The rules of the log that is on.
static RULES: Mutex<Option<Rules>> = Mutex::new(None);

/// The Turns started in this process.
static TURNS: AtomicUsize = AtomicUsize::new(0);

/// Ends the debug log when dropped: lines still held for a Session that never opened go to a
/// file of their own when the run passed its input checks, and are dropped when it did not.
pub struct Started;

impl Drop for Started {
    fn drop(&mut self) {
        *RULES.lock().unwrap_or_else(|e| e.into_inner()) = None;
        debug_log::end();
    }
}

/// Turns the debug log on when `options` or the variables `var` reads ask for it: `DEBUG` or
/// `DEBUG_SDK` turn it on, `RYUZI_DEBUG_LOG_LEVEL` sets the lowest level written and
/// `RYUZI_DEBUG_LOGS_DIR` names the file without `--debug-file` (ADR 0004).
pub fn start(options: &Options, var: impl Fn(&str) -> Option<String>) -> Started {
    let on = options.on
        || options.file.is_some()
        || options.to_stderr
        || truthy(var("DEBUG"))
        || truthy(var("DEBUG_SDK"));
    if !on {
        return Started;
    }
    let sink = match (
        options.to_stderr,
        &options.file,
        var("RYUZI_DEBUG_LOGS_DIR"),
    ) {
        (true, _, _) => Sink::Stderr,
        (_, Some(path), _) => Sink::Path(path.into()),
        (_, None, Some(path)) if !path.is_empty() => Sink::Path(path.into()),
        _ => match profile::data_dir() {
            Some(dir) => Sink::Session(dir.join("debug")),
            None => return Started,
        },
    };
    let rules = Rules {
        filter: options.filter.as_deref().and_then(parse_filter),
        lowest: var("RYUZI_DEBUG_LOG_LEVEL")
            .as_deref()
            .and_then(Level::parse)
            .unwrap_or(Level::Debug),
    };
    *RULES.lock().unwrap_or_else(|e| e.into_inner()) = Some(rules);
    debug_log::start(sink);
    Started
}

/// The run passed its input checks: the held lines and the next ones may go to their file.
pub fn proceed() {
    debug_log::proceed();
}

/// Names the Session whose file the held lines and the next ones go to.
pub fn session(id: &str) {
    debug_log::session(id);
}

/// Writes the start of the run's next Turn, and gives its number for [`turn_end`].
pub fn turn_start() -> usize {
    let turn = TURNS.fetch_add(1, Ordering::Relaxed) + 1;
    log(Level::Debug, &format!("[engine] turn {turn} start"));
    turn
}

/// Writes the end of Turn `turn`.
pub fn turn_end(turn: usize) {
    log(Level::Debug, &format!("[engine] turn {turn} end"));
}

/// Writes `message` at `level` when the log is on, the level is not below the lowest and the
/// filter keeps it.
pub fn log(level: Level, message: &str) {
    let rules = RULES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(line) = line(rules, level, message) {
        debug_log::write(line);
    }
}

/// Like [`log`], without waiting for the log: a panic hook may run on the thread that holds it,
/// so the message is dropped when the log is busy.
pub fn try_log(level: Level, message: &str) {
    let rules = match RULES.try_lock() {
        Ok(rules) => rules,
        Err(TryLockError::Poisoned(e)) => e.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    if let Some(line) = line(rules, level, message) {
        debug_log::try_write(line);
    }
}

/// The line of `message` at `level` when the log is on, the level is not below the lowest and
/// the filter keeps it.
fn line(rules: MutexGuard<'_, Option<Rules>>, level: Level, message: &str) -> Option<String> {
    let rules = rules.as_ref()?;
    if level < rules.lowest || !keeps(rules.filter.as_ref(), message) {
        return None;
    }
    let time = process::iso_time(process::now_ms());
    Some(format!("{time} [{}] {message}\n", level.name()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    const RECORDED: &str =
        include_str!("../../../../../tests/fixtures/print/debug-filter-and-file.json");

    /// The 188 recorded lines of an unfiltered run, and each one's message without its time and
    /// level. The message has `{run}` back as a path on a drive, as the comparator wrote it: the
    /// drive's colon is the end of a category in a line such as `Renaming {run}\...`.
    fn unfiltered() -> Vec<(String, String)> {
        let fixture: Value = serde_json::from_str(RECORDED).unwrap();
        fixture["unfilteredLines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| {
                let line = line.as_str().unwrap().to_owned();
                let message = line
                    .strip_prefix("{timestamp} [")
                    .and_then(|rest| rest.split_once("] "))
                    .map(|(_, message)| message.replace("{run}", r"D:\probe"))
                    .unwrap();
                (line, message)
            })
            .collect()
    }

    fn case<'a>(fixture: &'a Value, name: &str) -> &'a Value {
        fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["name"] == name)
            .unwrap_or_else(|| panic!("no case {name}"))
    }

    /// Each recorded `--debug=<filter>` keeps exactly the lines of its recorded log, in order:
    /// the recorded lines themselves, the unfiltered lines but those the log did not hold, or,
    /// for a filter that sets none, every unfiltered line.
    #[test]
    fn the_filters_keep_the_recorded_lines() {
        let fixture: Value = serde_json::from_str(RECORDED).unwrap();
        let lines = unfiltered();
        assert_eq!(lines.len(), 188);
        let all: Vec<&str> = lines.iter().map(|(line, _)| line.as_str()).collect();
        for name in [
            "debug-cat-startup-eq",
            "eq-not-startup",
            "eq-startup-not-mcp",
            "eq-startup-engine",
            "debug-filter-api",
        ] {
            let case = case(&fixture, name);
            let filter = parse_filter(case["filter"].as_str().unwrap());
            let kept: Vec<&str> = lines
                .iter()
                .filter(|(_, message)| keeps(filter.as_ref(), message))
                .map(|(line, _)| line.as_str())
                .collect();
            let expect = &case["expect"];
            let recorded: Vec<&str> = if let Some(recorded) = expect["linesNormalized"].as_array() {
                recorded.iter().map(|l| l.as_str().unwrap()).collect()
            } else if let Some(dropped) = expect["droppedUnfilteredIndices"].as_array() {
                let dropped: Vec<usize> = dropped
                    .iter()
                    .map(|i| i.as_u64().unwrap() as usize)
                    .collect();
                (0..all.len())
                    .filter(|i| !dropped.contains(i))
                    .map(|i| all[i])
                    .collect()
            } else if expect["lines"] == 188 {
                assert_eq!(filter, None, "{name} sets no filter");
                all.clone()
            } else {
                assert_eq!(expect["lines"], 0, "{name} records which lines it kept");
                Vec::new()
            };
            assert_eq!(
                recorded.len() as u64,
                expect["lines"].as_u64().unwrap(),
                "{name}"
            );
            assert_eq!(kept, recorded, "{name}");
        }
    }

    /// `!STARTUP` drops the 6 `[STARTUP]` lines and the 33 lines without a category.
    #[test]
    fn an_exclusive_filter_drops_the_messages_without_a_category() {
        let lines = unfiltered();
        let none = lines
            .iter()
            .filter(|(_, message)| categories(message).is_empty())
            .count();
        assert_eq!(none, 33);
        let startup = lines
            .iter()
            .filter(|(_, message)| categories(message).contains(&"startup".to_owned()))
            .count();
        assert_eq!(startup, 6);
    }

    #[test]
    fn filters_parse_as_recorded() {
        let names = |filter: Option<Filter>| filter.map(|f| (f.names, f.exclusive));
        assert_eq!(
            names(parse_filter(" STARTUP, ,engine ")),
            Some((vec!["startup".into(), "engine".into()], false))
        );
        assert_eq!(
            names(parse_filter("!hooks,!MCP")),
            Some((vec!["hooks".into(), "mcp".into()], true))
        );
        assert_eq!(parse_filter("STARTUP,!mcp"), None);
        assert_eq!(parse_filter(" , "), None);
        assert_eq!(parse_filter(""), None);
    }

    #[test]
    fn categories_of_each_form() {
        let of = |message: &str| categories(message);
        assert_eq!(of(r#"MCP server "Files": connected"#), ["mcp", "files"]);
        assert_eq!(of("MCP server 'db' failed"), ["mcp", "db"]);
        assert_eq!(
            of("CA certs: Loaded 117 bundled root certificates"),
            ["ca certs"]
        );
        assert_eq!(of("[API:timing] first byte after 9ms"), ["api:timing"]);
        assert_eq!(of("[API REQUEST] /v1/messages source=sdk"), ["api request"]);
        assert_eq!(of("Sent 1p event: x"), ["sent 1p event", "1p"]);
        assert_eq!(of("Hook: PreToolUse type: x"), ["hook", "pretooluse"]);
        assert!(of("MDM settings load completed in 3ms").is_empty());
    }

    #[test]
    fn category_case_whitespace_and_length_match_the_comparator() {
        let messages = [
            "Sent 1P Event: x".to_owned(),
            r#"MCP server " Files ": connected"#.to_owned(),
            format!("Hook: {}: x", "😀".repeat(15)),
        ];
        let actual: Vec<Vec<String>> = messages.iter().map(|message| categories(message)).collect();
        assert_eq!(
            actual,
            [
                vec!["sent 1p event", "1p"],
                vec!["mcp", " files "],
                vec!["hook"],
            ]
        );
    }

    #[test]
    fn truthy_is_a_yes_of_the_shared_table() {
        for &(value, expected) in crate::adapters::input::variable::CASES {
            let owned = value.map(str::to_owned);
            assert_eq!(truthy(owned), expected == Some(true), "{value:?}");
        }
    }

    #[test]
    fn variables_are_truthy_by_value() {
        for value in ["1", "true", "YES", " on "] {
            assert!(truthy(Some(value.into())), "{value}");
        }
        for value in ["0", "", "false", "no"] {
            assert!(!truthy(Some(value.into())), "{value}");
        }
        assert!(!truthy(None));
    }
}
