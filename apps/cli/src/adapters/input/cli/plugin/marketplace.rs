//! `plugin marketplace add`, `list`, `update` and `remove`: their options, and the words the last
//! three print (fixtures/extensions/plugin-marketplace-list-remove-update-print.json), with Ryuzi's
//! names for the comparator's. The comparator's lines for its vendor's built-in directory have no
//! counterpart.

use std::path::Path;
use std::process::ExitCode;

use serde_json::{json, Map, Value};

use super::super::{answer, refuse, suggest, Invocation, UsageError};
use super::{failure_code, marketplace_add, reason, AddForm, Figures, Reply};
use crate::adapters::output::plugins::marketplaces::{self as store, AllUpdated, Listed, Updated};
use crate::adapters::output::plugins::Refusal;
use crate::adapters::output::process;
use crate::application::retry::Interrupt;
use crate::domain::plugin::market_address::masked;
use crate::domain::plugin::shown;

/// One of the four forms, as parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Form {
    Add(AddForm),
    List {
        json: bool,
    },
    /// Without a name, every marketplace.
    Update {
        name: Option<String>,
        json: bool,
    },
    Remove {
        name: String,
        /// `--scope` as given.
        scope: Option<String>,
        json: bool,
    },
}

/// The words after the verb.
#[derive(Default)]
struct Words {
    operand: Option<String>,
    flags: Vec<&'static str>,
    scope: Option<String>,
    sparse: Vec<String>,
}

/// The words after the verb of the form that takes `options`. A word after the operand is left
/// out, and `--` ends the options.
fn words(options: &[&'static str], rest: &[&str]) -> Result<Words, UsageError> {
    let mut found = Words::default();
    let mut unknown = None;
    let mut rest = rest.iter().copied();
    let mut sparse = false;
    let mut operands_only = false;
    let is_option = |word: &str| word.len() > 1 && word.starts_with('-');
    while let Some(word) = rest.next() {
        if operands_only || !is_option(word) {
            match sparse && !operands_only {
                true => found.sparse.push(word.to_owned()),
                false => _ = found.operand.get_or_insert_with(|| word.to_owned()),
            }
            continue;
        }
        sparse = false;
        let (name, attached) = match word.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (word, None),
        };
        match options.iter().find(|&&option| option == name) {
            _ if word == "--" => operands_only = true,
            // The next word is the value, whatever it reads like.
            Some(&"--scope") => {
                let value = attached.or_else(|| rest.next().map(str::to_owned));
                let missing = UsageError::MissingValue("--scope <scope>");
                found.scope = Some(value.ok_or(missing)?);
            }
            // So is this one, and those up to the next option.
            Some(&"--sparse") => {
                sparse = attached.is_none();
                let value = attached.or_else(|| rest.next().map(str::to_owned));
                let missing = UsageError::MissingValue("--sparse <paths...>");
                found.sparse.push(value.ok_or(missing)?);
            }
            Some(&flag) if attached.is_none() => found.flags.push(flag),
            _ => _ = unknown.get_or_insert(word),
        }
    }
    match unknown {
        None => Ok(found),
        Some(option) => Err(UsageError::UnknownOption {
            option: option.to_owned(),
            suggestions: suggest::closest(option, options.iter().copied()),
        }),
    }
}

/// `plugin marketplace` with a form's name and the words after it. The help and the options of the
/// vendor's account are not answered.
pub fn parse(verb: &str, rest: &[&str]) -> Invocation {
    let before = rest.split(|word| *word == "--").next().unwrap_or_default();
    let unanswered = ["-h", "--help", "--cowork", "--claudeai"];
    if before.iter().any(|word| unanswered.contains(word)) {
        return Invocation::Unsupported;
    }
    let required = |operand: Option<String>, what: &str| {
        operand.ok_or_else(|| format!("error: missing required argument '{what}'"))
    };
    let form = match verb {
        "add" => {
            let options = [
                "--scope",
                "--sparse",
                "--json",
                "--from-link",
                "--resolve-only",
            ];
            words(&options, rest)
                .map_err(|e| e.to_string())
                .and_then(|words| {
                    let has = |flag| words.flags.contains(&flag);
                    Ok(Form::Add(AddForm {
                        json: has("--json"),
                        from_link: has("--from-link"),
                        resolve_only: has("--resolve-only"),
                        source: required(words.operand, "source")?,
                        scope: words.scope,
                        sparse: words.sparse,
                    }))
                })
        }
        "list" => words(&["--json"], rest)
            .map(|words| Form::List {
                json: !words.flags.is_empty(),
            })
            .map_err(|e| e.to_string()),
        "update" => words(&["--json"], rest)
            .map(|words| Form::Update {
                json: !words.flags.is_empty(),
                name: words.operand,
            })
            .map_err(|e| e.to_string()),
        "remove" | "rm" => words(&["--scope", "--json"], rest)
            .map_err(|e| e.to_string())
            .and_then(|words| {
                Ok(Form::Remove {
                    json: !words.flags.is_empty(),
                    name: required(words.operand, "name")?,
                    scope: words.scope,
                })
            }),
        _ => return Invocation::Unsupported,
    };
    match form {
        Ok(form) => Invocation::Marketplace(form),
        Err(message) => Invocation::Refused {
            message,
            status: 1,
            set_up: false,
        },
    }
}

impl Form {
    /// Does it in `workspace` and prints what it did. What would end the process ends its git and
    /// its download first, so that nothing half fetched is left.
    pub fn run(&self, workspace: &Path, figures: Figures) -> ExitCode {
        let stop = Interrupt::default();
        if !matches!(self, Form::List { .. }) {
            process::end_through(stop.clone());
        }
        let reply = match self {
            Form::Add(form) => marketplace_add(workspace, form, figures, &stop),
            Form::List { json } => list(*json, figures),
            Form::Update { name: None, json } => update_all(*json, figures, &stop),
            Form::Update {
                name: Some(name),
                json,
            } => update(name, *json, figures, &stop),
            Form::Remove { name, scope, json } => {
                remove(workspace, name, scope.as_deref(), *json, figures)
            }
        };
        match reply.refused {
            Some(_) if stop.is_set() => ExitCode::from(130),
            Some(reason) => {
                let _ = answer(&reply.stdout);
                match reason.is_empty() {
                    true => ExitCode::FAILURE,
                    false => refuse(&reason, 1),
                }
            }
            None => answer(&reply.stdout),
        }
    }
}

/// The result line `--json` ends stdout with.
fn succeeded(command: &str, name: &str, message: &str) -> String {
    let line = json!({
        "command": command,
        "outcome": "ok",
        "marketplace": name,
        "message": message,
    });
    format!("{line}\n")
}

/// What a form `command` that failed writes: on stdout `progress` or, with `json`, the result line,
/// and on stderr what it failed to `what`. An unknown scope is told as it is.
fn failed(
    (command, what): (&str, &str),
    name: &str,
    refusal: &Refusal,
    progress: String,
    json: bool,
    cross: &str,
) -> Reply {
    let why = reason(refusal);
    if matches!(refusal, Refusal::UnknownScope(_)) {
        return Reply {
            stdout: String::new(),
            refused: Some(format!("{cross} {why}")),
        };
    }
    let result = json!({
        "command": command,
        "marketplace": name,
        "outcome": "failed",
        "message": why,
        "failureCode": failure_code(refusal),
    });
    Reply {
        stdout: match json {
            true => format!("{result}\n"),
            false => progress,
        },
        refused: Some(format!("{cross} Failed to {what}: {why}")),
    }
}

fn answered(stdout: String) -> Reply {
    Reply {
        stdout,
        refused: None,
    }
}

fn list(json: bool, figures: Figures) -> Reply {
    match store::list() {
        Ok(listed) if json => answered(listed_json(listed)),
        Ok(listed) => answered(listed_lines(&listed)),
        Err(refusal) => Reply {
            stdout: String::new(),
            refused: Some(format!(
                "{} Failed to list marketplaces: {}",
                figures.cross,
                reason(&refusal)
            )),
        },
    }
}

/// The marketplaces by name, each with the members of its source that say where it comes from.
fn listed_json(mut listed: Vec<Listed>) -> String {
    listed.sort_by(|one, other| one.name.encode_utf16().cmp(other.name.encode_utf16()));
    let entries = listed.into_iter().map(|entry| {
        let source = &entry.source;
        let mut members = Map::new();
        members.insert("name".into(), entry.name.into());
        let keys: &[&str] = match source["source"].as_str() {
            Some("github") => &["source", "repo", "ref"],
            Some("git") => &["source", "url", "ref"],
            Some("url") => &["source", "url"],
            Some("directory" | "file") => &["source", "path"],
            _ => &["source"],
        };
        for key in keys {
            if let Some(value) = source.get(key) {
                members.insert((*key).into(), value.clone());
            }
        }
        if !entry.install_location.is_null() {
            members.insert("installLocation".into(), entry.install_location);
        }
        Value::Object(members)
    });
    format!("{:#}\n", Value::Array(entries.collect()))
}

/// The marketplaces in the order they were added in. A name or a source with a character that a
/// terminal or a reader could take for something else is shown in quotes.
fn listed_lines(listed: &[Listed]) -> String {
    if listed.is_empty() {
        return "No marketplaces configured\n".to_owned();
    }
    let mut text = String::from("Configured marketplaces:\n\n");
    for entry in listed {
        let name = match entry.name.bytes().all(|b| b.is_ascii_graphic()) && !entry.name.is_empty()
        {
            true => entry.name.clone(),
            false => format!("\u{201C}{}\u{201D}", shown(&entry.name, 64)),
        };
        text += &format!("  > {name}\n");
        let member = |key: &str| entry.source.get(key).and_then(Value::as_str);
        let reference = member("ref").map_or_else(String::new, |r| format!("@{}", plain(r, "")));
        let address = |key: &str| plain(member(key).unwrap_or_default(), "@%+=&?,*");
        let source = match member("source") {
            Some("github") => {
                let repo = plain(member("repo").unwrap_or_default(), "");
                format!("GitHub ({repo}{reference})")
            }
            Some("git") => format!("Git ({}{reference})", address("url")),
            Some("url") => format!("URL ({})", address("url")),
            Some("directory") => format!("Folder ({})", plain(member("path").unwrap_or(""), "")),
            Some("file") => format!("File ({})", plain(member("path").unwrap_or(""), "")),
            _ => String::new(),
        };
        if !source.is_empty() {
            text += &format!("    Source: {source}\n");
        }
        text.push('\n');
    }
    text
}

/// `text` as it is when each of its characters is plain or in `also`, else without what is odd in
/// it, in quotes and with a long one's middle left out.
fn plain(text: &str, also: &str) -> String {
    let is_plain =
        |c: char| c.is_ascii_alphanumeric() || "._/\\:~-".contains(c) || also.contains(c);
    if (1..=200).contains(&text.len()) && text.chars().all(is_plain) {
        return text.to_owned();
    }
    let text: Vec<char> = shown(text, 4096).chars().collect();
    let text: String = match text.len() > 200 {
        true => {
            let (head, tail) = (&text[..120], &text[text.len() - 79..]);
            head.iter().chain(&['\u{2026}']).chain(tail).collect()
        }
        false => text.into_iter().collect(),
    };
    format!("\u{201C}{text}\u{201D}")
}

const UPDATE: (&str, &str) = ("marketplace-update", "update marketplace(s)");

fn update(name: &str, json: bool, figures: Figures, stop: &Interrupt) -> Reply {
    let begins = format!("Updating marketplace: {name}...");
    let updated = match store::update(name, stop) {
        Ok(updated) => updated,
        Err(refusal) => {
            let progress = begins + "\n";
            return failed(UPDATE, name, &refusal, progress, json, figures.cross);
        }
    };
    let Updated { mut progress, kept } = updated;
    let (figure, last) = match kept {
        true => (
            figures.warning,
            format!(
                "Marketplace {name} was not updated: its remote could not be reached, so its \
                 saved copy stays in use"
            ),
        ),
        false => (
            figures.tick,
            format!("Successfully updated marketplace: {name}"),
        ),
    };
    answered(match json {
        true => {
            progress.push(last);
            succeeded(UPDATE.0, name, &progress.join("\n"))
        }
        false => {
            progress.push(format!("{figure} {last}\n"));
            begins + &progress.join("\n")
        }
    })
}

fn update_all(json: bool, figures: Figures, stop: &Interrupt) -> Reply {
    if json {
        return Reply {
            stdout: String::new(),
            refused: Some(format!(
                "{} --json needs a marketplace name, for example: ryuzi plugin marketplace update \
                 <name> --json",
                figures.cross
            )),
        };
    }
    let begins = "Updating marketplaces...";
    match store::update_all(stop) {
        Ok(None) => answered(format!("{begins}No marketplaces configured\n")),
        Ok(Some(all)) => {
            let text = format!("{begins}{}", all_updated(&all, figures));
            match all.failed.is_empty() {
                true => answered(text),
                // The line that says so is on stdout.
                false => Reply {
                    stdout: text,
                    refused: Some(String::new()),
                },
            }
        }
        Err(refusal) => failed(
            UPDATE,
            "",
            &refusal,
            format!("{begins}\n"),
            false,
            figures.cross,
        ),
    }
}

fn marketplaces(count: usize) -> String {
    match count {
        1 => "1 marketplace".to_owned(),
        count => format!("{count} marketplaces"),
    }
}

fn all_updated(all: &AllUpdated, figures: Figures) -> String {
    let updated = marketplaces(all.updated);
    let skipped = match all.skipped {
        0 => String::new(),
        count => format!(
            "{} skipped (nothing to refresh: declared in settings, managed, or not allowed)\n",
            marketplaces(count)
        ),
    };
    if all.failed.is_empty() {
        return skipped
            + &match all.updated {
                0 if all.skipped > 0 => "No marketplaces needed updating\n".to_owned(),
                _ => format!("{} Successfully updated {updated}\n", figures.tick),
            };
    }
    let failed = format!(
        "{} could not be refreshed (see --debug): {}\n",
        marketplaces(all.failed.len()),
        all.failed.join(", ")
    );
    failed
        + &match all.updated {
            0 => format!("{} No marketplaces were updated\n", figures.cross),
            _ => format!("{} Updated {updated}, but not all\n", figures.cross),
        }
}

const REMOVE: (&str, &str) = ("marketplace-remove", "remove marketplace");

fn remove(
    workspace: &Path,
    name: &str,
    scope: Option<&str>,
    json: bool,
    figures: Figures,
) -> Reply {
    let removed = match store::remove(workspace, name, scope) {
        Ok(removed) => removed,
        Err(refusal) => {
            return failed(REMOVE, name, &refusal, String::new(), json, figures.cross);
        }
    };
    let mut message = format!("Successfully removed marketplace: {name}");
    if let Some(scope) = scope {
        message += &format!(" (from {scope} settings)");
    }
    let plugins = removed.plugins;
    if !plugins.is_empty() {
        message += &format!(
            "\nAlso uninstalled {} plugin{} from this marketplace:",
            plugins.len(),
            if plugins.len() == 1 { "" } else { "s" }
        );
        for key in &plugins {
            message += &format!("\n  {key}");
        }
        message += "\nThe removal also deletes their saved options, secrets and data where it \
                    can.\nTo use a plugin again, add the marketplace back and reinstall the plugin.";
    }
    answered(match json {
        true => succeeded(REMOVE.0, name, &message),
        false => format!("{} {message}\n", figures.tick),
    })
}

/// The address of a marketplace's source as a refusal names it.
pub(super) fn address(text: &str) -> String {
    plain(&masked(text), "@%+=&?,*")
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIGURES: Figures = Figures {
        tick: "√",
        cross: "×",
        warning: "‼",
    };

    fn parsed(verb: &str, rest: &[&str]) -> Form {
        match parse(verb, rest) {
            Invocation::Marketplace(form) => form,
            _ => panic!("{verb} {rest:?} is no form"),
        }
    }

    #[test]
    fn sparse_takes_the_words_up_to_the_next_option() {
        let add = |rest: &[&str]| match parsed("add", rest) {
            Form::Add(form) => (form.source, form.sparse, form.json),
            other => panic!("{other:?}"),
        };
        let strings = |words: &[&str]| words.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            add(&["a/b", "--sparse", "x", "y", "--json"]),
            ("a/b".into(), strings(&["x", "y"]), true)
        );
        assert_eq!(
            add(&["--sparse=x", "a/b"]),
            ("a/b".into(), strings(&["x"]), false)
        );
        assert_eq!(
            add(&["--sparse", "--json", "--", "a/b"]),
            ("a/b".into(), strings(&["--json"]), false)
        );
    }

    #[test]
    fn a_wrong_word_is_refused_with_the_comparators_message() {
        let refused = |verb: &str, rest: &[&str]| match parse(verb, rest) {
            Invocation::Refused {
                message, status: 1, ..
            } => message,
            _ => panic!("{verb} {rest:?} is not refused"),
        };
        assert_eq!(
            refused("add", &["--json=1", "./m"]),
            "error: unknown option '--json=1'\n(Did you mean --json?)"
        );
        assert_eq!(
            refused("update", &["m", "--scope", "user"]),
            "error: unknown option '--scope'"
        );
        assert_eq!(
            refused("rm", &["--json"]),
            "error: missing required argument 'name'"
        );
        assert_eq!(
            refused("remove", &["m", "--scope"]),
            "error: option '--scope <scope>' argument missing"
        );
        for rest in [&["--help"][..], &["m", "--cowork"]] {
            assert!(matches!(parse("list", rest), Invocation::Unsupported));
        }
    }

    /// The comparator's words for some marketplaces refreshed and others not come from its source.
    #[test]
    fn an_update_of_all_names_those_that_failed() {
        let all = |updated, failed: &[&str]| {
            let failed = failed.iter().map(|name| (*name).to_owned()).collect();
            let all = AllUpdated {
                updated,
                skipped: 0,
                failed,
            };
            all_updated(&all, FIGURES)
        };
        assert_eq!(all(2, &[]), "√ Successfully updated 2 marketplaces\n");
        assert_eq!(
            all(1, &["a", "b"]),
            "2 marketplaces could not be refreshed (see --debug): a, b\n\
             × Updated 1 marketplace, but not all\n"
        );
    }
}
