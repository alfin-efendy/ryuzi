//! A plugin whose marketplace entry installs it by running a command: what the entry may say, what
//! a person is shown and accepts before the command runs, and how what the command printed is read
//! (fixtures/extensions/plugin-install-options-print.json, command-*, and
//! plugin-install-question-120x40.json). What no case measured is a static reading of the
//! reference (chunk-apeq4vjx.js `mZr`, `gZr`; chunk-mb9yjeh5.js `ie`, `W`, `Q`, `X`).

use serde_json::{json, Map, Value};

use super::{name, shown};
use crate::domain::plugin::market::received;

/// The seconds a command may take when its entry does not say, and the most an entry may allow.
const DEFAULT_TIMEOUT: u64 = 60;
const LONGEST_TIMEOUT: u64 = 600;
/// The longest command an entry may name.
const LONGEST_COMMAND: usize = 500;
/// The most a command may print on stdout.
pub const STDOUT_LIMIT: usize = 64 * 1024;
/// How much of what the command says on stderr is told.
const STDERR_SHOWN: usize = 500;
/// How much of a command, a name or a path a sentence shows.
const PART_SHOWN: usize = 200;

/// An entry's `source` of kind `command`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSource {
    pub command: String,
    /// The printed folder would be linked, not copied.
    pub link: bool,
    /// How long the command may take, in seconds.
    pub timeout: u64,
}

impl CommandSource {
    /// Reads an entry's `source`, or says what the schema refuses in it.
    pub fn read(source: &Map<String, Value>) -> Result<CommandSource, String> {
        let mut issues = Vec::new();
        let mut issue =
            |member: &str, words: &str| issues.push(format!("source.{member}: {words}"));
        let kind = |found: Option<&Value>| found.map_or("undefined", received);
        let command = match source.get("command") {
            Some(Value::String(command)) => {
                if command.is_empty() {
                    issue(
                        "command",
                        "Too small: expected string to have >=1 characters",
                    );
                }
                if command.encode_utf16().count() > LONGEST_COMMAND {
                    issue(
                        "command",
                        "command must not be longer than the install consent UI can display",
                    );
                }
                let printable = command.chars().all(|c| matches!(c, ' '..='~'));
                if !printable || command.contains("    ") {
                    issue(
                        "command",
                        "command must be printable ASCII (letters, digits, punctuation, single \
                         spaces) with no runs of 4 or more spaces",
                    );
                }
                command.clone()
            }
            found => {
                let received = kind(found);
                issue(
                    "command",
                    &format!("Invalid input: expected string, received {received}"),
                );
                String::new()
            }
        };
        let link = match source.get("mode").map(Value::as_str) {
            None | Some(Some("copy")) => false,
            Some(Some("link")) => true,
            Some(_) => {
                issue("mode", "Invalid option: expected one of \"copy\"|\"link\"");
                false
            }
        };
        let mut timeout = DEFAULT_TIMEOUT;
        match source.get("timeout") {
            None => {}
            Some(Value::Number(seconds)) => {
                let seconds = seconds.as_f64().unwrap_or_default();
                if seconds.fract() != 0.0 {
                    issue("timeout", "Invalid input: expected int, received number");
                } else if seconds <= 0.0 {
                    issue("timeout", "Too small: expected number to be >0");
                } else if seconds > LONGEST_TIMEOUT as f64 {
                    issue("timeout", "Too big: expected number to be <=600");
                } else {
                    timeout = seconds as u64;
                }
            }
            found => {
                let received = kind(found);
                issue(
                    "timeout",
                    &format!("Invalid input: expected number, received {received}"),
                );
            }
        }
        match issues.is_empty() {
            true => Ok(CommandSource {
                command,
                link,
                timeout,
            }),
            false => Err(issues.join(", ")),
        }
    }
}

/// Why no folder came of an entry's command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouble {
    pub words: String,
    /// The command was not run, or named a place that no plugin may come from.
    pub refused: bool,
    /// The command itself failed: its exit status, its time or a signal.
    pub failed: bool,
}

impl Trouble {
    fn refused(words: String) -> Trouble {
        Trouble {
            words,
            refused: true,
            failed: false,
        }
    }

    /// What went wrong once the command was run.
    pub fn after(words: String) -> Trouble {
        Trouble {
            words,
            refused: false,
            failed: false,
        }
    }

    fn of_command(words: String) -> Trouble {
        Trouble {
            words,
            refused: false,
            failed: true,
        }
    }
}

/// The command printed `folder`, which holds the folder the work goes on in.
pub fn holds_the_work(folder: &str) -> Trouble {
    Trouble::refused(format!(
        "Plugin source command printed the working directory or one of its parents ({}); refusing \
         to use it as a plugin.",
        shown(folder, PART_SHOWN)
    ))
}

/// An entry's command that is not run: the installs link nothing.
pub fn link_refused() -> Trouble {
    Trouble::refused(
        "This plugin source uses mode \"link\", which is not supported on Windows yet; the \
         marketplace can use mode \"copy\" instead."
            .to_owned(),
    )
}

/// `run `ryuzi plugin {verb} {key}{extra}``, which a message advises, or `otherwise` for a key that
/// cannot be typed into a shell.
fn run(verb: &str, key: &str, extra: &str, otherwise: &str) -> String {
    match name::is_typable(key) {
        true => format!("run `ryuzi plugin {verb} {key}{extra}`"),
        false => otherwise.to_owned(),
    }
}

/// How the install records stand to the command of an entry that is not run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unaccepted<'a> {
    /// No install of the plugin is recorded.
    New,
    /// An install accepted another command, or none.
    Recorded { other: bool },
    /// This command was shown before, and the entry has another one by now.
    Shown(&'a str),
}

/// The refusal of the command of the plugin `key`, which nobody accepted.
pub fn unaccepted(key: &str, command: &str, state: &Unaccepted) -> Trouble {
    let command = shown(command, PART_SHOWN);
    let plugin = shown(key, PART_SHOWN);
    let update = |otherwise: &str| {
        let typed = run("update", key, "", "");
        match typed.is_empty() {
            true => otherwise.to_owned(),
            false => format!("{typed} in a terminal (add `--scope` for a project/local install)"),
        }
    };
    let update = update("an explicit plugin update in a terminal reviews it");
    Trouble::refused(match state {
        Unaccepted::New => format!(
            "{plugin} is installed by running a command on this machine (`{command}`) that has \
             not been reviewed yet, so it was not run. Review and accept it from its /plugin \
             details pane, or in a terminal: {}.",
            run("install", key, "", "an explicit plugin install reviews it")
        ),
        Unaccepted::Recorded { other: true } => format!(
            "{plugin}'s marketplace changed the command that installs it, or how its output is \
             used (now `{command}`), since it was accepted, so it was not run. Review and accept \
             the new command: {update}."
        ),
        Unaccepted::Recorded { other: false } => format!(
            "{plugin}'s marketplace entry now installs it by running a command on this machine \
             (`{command}`) that has not been reviewed yet, so it was not run. Review and accept \
             it: {update}."
        ),
        Unaccepted::Shown(_) => format!(
            "{plugin}'s marketplace entry changed while it was being installed (it now declares \
             `{command}`, not the command that was shown), so nothing was run. Re-run the \
             install/update to review the current command."
        ),
    })
}

/// The line an install of the installed plugin `key` prints first when its entry now names a
/// command that was not accepted; `other` when it was installed by another one. `scope` is the
/// option that names the scope.
pub fn changed_since(key: &str, other: bool, scope: &str) -> String {
    let (plugin, _) = key.rsplit_once('@').unwrap_or((key, ""));
    let what = match other {
        true => "has since changed the command that installs it (or how its output is used).",
        false => {
            "entry now installs it by running a command on this machine that has not been reviewed \
             yet."
        }
    };
    format!(
        "\"{}\" is already installed, and its marketplace {what} Review and accept it: {}.\n",
        shown(plugin, PART_SHOWN),
        run("update", key, scope, "an explicit plugin update reviews it")
    )
}

/// What a person accepts: the command of an entry, as the marketplace has it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub key: String,
    pub command: String,
    /// The state of the marketplace: `git:` and its commit, or `sha256:` and what its files hold.
    pub revision: String,
}

const KIND: &str = "command_source";
const MODE: &str = "copy";

impl Offer {
    /// What `--accept-command` names it by, before it is hashed.
    pub fn text(&self) -> String {
        json!([KIND, self.key, self.command, MODE, self.revision]).to_string()
    }

    /// The members of the result line's `shownCommand`. `sha256` is the hash of `text`, `matched`
    /// whether `--accept-command` named it, and `changed` whether an install accepted another.
    pub fn record(&self, sha256: &str, matched: Option<bool>, changed: bool) -> Value {
        let mut record = json!({
            "kind": KIND,
            "pluginId": self.key,
            "command": self.command,
            "mode": MODE,
            "catalogRevision": self.revision,
        });
        if let Some(matched) = matched {
            record["acceptCommandMatched"] = matched.into();
        }
        if changed {
            record["previousAcceptance"] = "changed".into();
        }
        record["sha256"] = sha256.into();
        record
    }

    /// What is shown before the command is accepted; `changed` when an install accepted another.
    pub fn disclosure(&self, changed: bool) -> String {
        let (plugin, market) = self.key.rsplit_once('@').unwrap_or((&self.key, ""));
        let changed = match changed {
            true => " — and that command (or how its output is used) CHANGED since you accepted it",
            false => "",
        };
        format!(
            "\"{}\" is installed by running a command from marketplace \"{}\" on this machine\
             {changed}:\n  {}\n  (mode \"copy\": its output directory is copied into the plugin \
             cache)\n",
            shown(plugin, PART_SHOWN),
            shown(market, PART_SHOWN),
            self.command
        )
    }
}

/// What the files of a marketplace hold, as `Offer::revision` hashes it: its manifest and its
/// `package.json`, with the members of every object in one order.
pub fn revision_text(manifest: &Value, package: Option<&Value>) -> String {
    json!([flat(manifest), package.map_or(Value::Null, flat)]).to_string()
}

fn flat(value: &Value) -> Value {
    match value {
        Value::Array(items) => [Value::from("[")]
            .into_iter()
            .chain(items.iter().map(flat))
            .collect(),
        Value::Object(members) => {
            let mut keys: Vec<&String> = members.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            [Value::from("{")]
                .into_iter()
                .chain(
                    keys.into_iter()
                        .map(|key| json!([key, flat(&members[key])])),
                )
                .collect()
        }
        // JavaScript writes a whole number without a fraction.
        Value::Number(number) => match number.as_f64() {
            Some(whole) if !number.is_i64() && whole.fract() == 0.0 && whole.abs() < 9e15 => {
                Value::from(whole as i64)
            }
            _ => value.clone(),
        },
        _ => value.clone(),
    }
}

/// How the run of a command ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    Exited(i32),
    /// It was killed by the signal of this name.
    Killed(String),
    TimedOut,
    /// It printed more than `STDOUT_LIMIT` on stdout.
    Overflowed,
    /// It could not be started: why.
    NotStarted(String),
}

/// What the command said on stderr, on one line and cut.
pub fn excerpt(stderr: &str) -> String {
    let words: Vec<&str> = stderr.split_whitespace().collect();
    shown(&words.join(" "), STDERR_SHOWN)
}

/// The path the command of `source` printed on `stdout`, when it ended as it should and printed one
/// absolute path. `is_absolute` and `is_network` tell what a path is on this system.
pub fn printed_path(
    source: &CommandSource,
    ended: &Ended,
    (stdout, stderr): (&str, &str),
    is_absolute: impl Fn(&str) -> bool,
    is_network: impl Fn(&str) -> bool,
) -> Result<String, Trouble> {
    let command = shown(&source.command, PART_SHOWN);
    let said = excerpt(stderr);
    let also = match said.is_empty() {
        true => String::new(),
        false => format!(" (stderr: {said})"),
    };
    let start = format!("Plugin source command `{command}`");
    match ended {
        Ended::Exited(0) => {}
        Ended::Exited(code) => {
            let why = match said.is_empty() {
                true => " and no error output.".to_owned(),
                false => format!(": {said}"),
            };
            let words = format!("{start} exited with code {code}{why}");
            return Err(Trouble::of_command(words));
        }
        Ended::Killed(signal) => {
            let words = format!("{start} was killed by {signal} before it finished.{also}");
            return Err(Trouble::of_command(words));
        }
        Ended::TimedOut => {
            return Err(Trouble::of_command(format!(
                "{start} did not finish within {}s and was stopped.{also}",
                source.timeout
            )))
        }
        Ended::Overflowed => {
            return Err(Trouble::after(format!(
                "{start} printed more than {} KB and was stopped; it must print a single absolute \
                 path.",
                STDOUT_LIMIT / 1024
            )))
        }
        Ended::NotStarted(why) => {
            return Err(Trouble::after(format!(
                "{start} could not be started: {}",
                shown(why, STDERR_SHOWN)
            )))
        }
    }
    let mut lines = stdout
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let Some(path) = lines.next() else {
        return Err(Trouble::after(format!(
            "{start} printed nothing; it must print the absolute path of the plugin directory."
        )));
    };
    let more = lines.count();
    if more > 0 {
        return Err(Trouble::after(format!(
            "{start} printed {} lines; it must print exactly one absolute path.",
            more + 1
        )));
    }
    let printed = shown(path, PART_SHOWN);
    if !is_absolute(path) {
        return Err(Trouble::after(format!(
            "{start} printed `{printed}`, which is not an absolute path."
        )));
    }
    if is_network(path) {
        return Err(Trouble::refused(format!(
            "{start} printed `{printed}`, a network path (UNC or automount), which is not \
             supported as a plugin directory."
        )));
    }
    Ok(path.to_owned())
}

/// Why the folder at `path`, which the command of `source` printed, cannot be the plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoFolder {
    /// The path leads to nothing: the system's code.
    Unresolved(&'static str),
    /// The path resolves to a network path.
    Network,
    NotFolder,
    /// The folder could not be read: the system's code.
    Unreadable(&'static str),
    /// Nothing a plugin has is in it.
    Empty,
}

pub fn no_folder(source: &CommandSource, path: &str, why: &NoFolder) -> Trouble {
    let start = format!(
        "Plugin source command `{}` printed",
        shown(&source.command, PART_SHOWN)
    );
    let path = shown(path, PART_SHOWN);
    Trouble::after(match why {
        NoFolder::Unresolved(code) => {
            format!("{start} `{path}`, but that path could not be resolved ({code}).")
        }
        NoFolder::Network => {
            return Trouble::refused(format!(
                "{start} a path that resolves to a network location, which is not supported as a \
                 plugin directory."
            ))
        }
        NoFolder::NotFolder => format!("{start} `{path}`, which is not a directory."),
        NoFolder::Unreadable(code) => {
            format!("{start} `{path}`, which could not be read as a directory ({code}).")
        }
        NoFolder::Empty => format!(
            "{start} `{path}`, but that directory has no plugin content (expected .ryuzi-plugin/ \
             or a commands/, skills/, agents/, hooks/, themes/, output-styles/, monitors/, \
             workflows/, SKILL.md, .mcp.json, or .lsp.json at the top level). Nothing was \
             installed."
        ),
    })
}

/// What a folder has at its top level when it is a plugin's.
pub const CONTENT: [&str; 13] = [
    ".ryuzi-plugin",
    ".claude-plugin",
    "commands",
    "skills",
    "agents",
    "hooks",
    "themes",
    "output-styles",
    "monitors",
    "workflows",
    "SKILL.md",
    ".mcp.json",
    ".lsp.json",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn read(source: Value) -> Result<CommandSource, String> {
        CommandSource::read(source.as_object().expect("an object"))
    }

    fn source(command: &str) -> CommandSource {
        read(json!({"source": "command", "command": command})).expect("a command")
    }

    #[test]
    fn an_entry_says_how_long_its_command_may_take() {
        assert_eq!(source("x").timeout, 60);
        let long = read(json!({"command": "x", "timeout": 600.0})).expect("a command");
        assert_eq!(long.timeout, 600);
        let two = read(json!({"timeout": 601, "mode": "x"})).unwrap_err();
        assert_eq!(
            two,
            "source.command: Invalid input: expected string, received undefined, source.mode: \
             Invalid option: expected one of \"copy\"|\"link\", source.timeout: Too big: expected \
             number to be <=600"
        );
    }

    /// The hash of `text` is the `sha256` the recording's command-json shows.
    #[test]
    fn an_offer_is_named_by_its_plugin_command_and_marketplace() {
        let offer = Offer {
            key: "c10-plugin@c10-market".into(),
            command: "echo %CD%\\made".into(),
            revision: "sha256:f2".into(),
        };
        assert_eq!(
            offer.text(),
            r#"["command_source","c10-plugin@c10-market","echo %CD%\\made","copy","sha256:f2"]"#
        );
        assert!(offer
            .disclosure(true)
            .contains("CHANGED since you accepted it:\n  echo"));
    }

    #[test]
    fn a_revision_does_not_depend_on_the_order_or_the_spelling_of_numbers() {
        let one = revision_text(&json!({"b": [1.0, {}], "a": null}), None);
        assert_eq!(one, r#"[["{",["a",null],["b",["[",1,["{"]]]],null]"#);
        assert_eq!(one, revision_text(&json!({"a": null, "b": [1, {}]}), None));
        assert_ne!(one, revision_text(&json!({}), Some(&json!({}))));
    }

    #[test]
    fn a_command_that_ends_early_says_what_it_said() {
        let run = |ended: Ended, stderr: &str| {
            printed_path(
                &source("make it"),
                &ended,
                ("", stderr),
                |_| true,
                |_| false,
            )
            .unwrap_err()
        };
        let killed = run(Ended::Killed("SIGKILL".into()), " a\r\n b ");
        assert_eq!(
            killed.words,
            "Plugin source command `make it` was killed by SIGKILL before it finished. (stderr: a \
             b)"
        );
        assert!(killed.failed && !killed.refused);
        let started = run(Ended::NotStarted("gone".into()), "");
        assert_eq!(
            started.words,
            "Plugin source command `make it` could not be started: gone"
        );
        assert!(!started.failed && !started.refused);
    }

    #[test]
    fn a_key_that_cannot_be_typed_gets_no_command_to_run() {
        let words = |key, state| unaccepted(key, "x", &state).words;
        assert!(words("p@a b", Unaccepted::New).ends_with("an explicit plugin install reviews it."));
        assert!(words("p@a b", Unaccepted::Recorded { other: false })
            .ends_with("an explicit plugin update in a terminal reviews it."));
        assert!(words("p@m", Unaccepted::Recorded { other: false }).contains(
            "entry now installs it by running a command on this machine (`x`) that has not been \
             reviewed yet"
        ));
        assert!(words("p@m", Unaccepted::Shown("y")).contains("(it now declares `x`, not"));
        assert!(changed_since("p@m", false, " --scope local")
            .ends_with("Review and accept it: run `ryuzi plugin update p@m --scope local`.\n"));
    }
}
