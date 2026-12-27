//! A prompt that an option of several values took as one more of them: `ryuzi --bg --add-dir lib
//! "fix the bug"` gives none. What reads as a prompt follows chunk-ahzt3rz5.js, and the words the
//! `sentence` cases of fixtures/background/bg-launch-values-piped.json.

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

use crate::adapters::input::print;
use crate::application::tools::TOOLS;
use crate::domain::background::shown;
use crate::domain::permission::parsed_entry;

/// The options whose values are tools to allow.
const TOOL_LISTS: [&str; 2] = ["--allowedTools", "--allowed-tools"];
/// How many cells of a prompt are quoted.
const QUOTED: usize = 40;

/// The prompt `text` that `option` took as a value.
#[derive(Debug, PartialEq, Eq)]
pub struct Misread {
    option: String,
    text: String,
}

impl Misread {
    /// The prompt among `values`, which one `option` took: the last one when it is a sentence. In
    /// a list of tools it is the last value that is none, the first included, or else the words
    /// after the first together, when one of them names no tool.
    pub(super) fn among(option: &str, values: &[&str]) -> Option<Misread> {
        if values.len() < 2 {
            return None;
        }
        let rest = &values[1..];
        let tools = TOOL_LISTS.contains(&option);
        let prompt = match tools {
            true => values.iter().rfind(|value| is_no_list(value)),
            false => rest.last().filter(|value| is_sentence(value)),
        };
        let loose = |word| !is_tool(word) && !is_tool_like(word);
        let mut words = rest.iter().flat_map(|value| parts(value, true));
        let text = match prompt {
            Some(prompt) => (*prompt).to_owned(),
            None if tools && rest.len() > 1 && words.any(loose) => rest.join(" "),
            None => return None,
        };
        Some(Misread {
            option: option.to_owned(),
            text: shown(&text),
        })
    }

    /// Whether the prompt's words would be allowed as tools.
    pub fn grants(&self) -> bool {
        TOOL_LISTS.contains(&self.option.as_str())
    }

    /// What a launch says of it that ends.
    pub fn problem(&self) -> String {
        let option = &self.option;
        format!("{self} · put a prompt before {option} or after --")
    }

    /// What ends a launch that would allow tools by its prompt.
    pub fn refusal(&self) -> String {
        let (problem, option) = (self.problem(), &self.option);
        format!("{problem}\nRyuzi stopped before granting tools · for a tool list, use one value, such as {option} \"Read,Grep\"")
    }

    /// What a launch says that goes on without the prompt.
    pub fn note(&self) -> String {
        let option = &self.option;
        format!("{self}, so the session starts with no prompt: put a prompt before {option} or after --")
    }
}

impl fmt::Display for Misread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (text, option) = (print::cut(&self.text, QUOTED), &self.option);
        write!(
            f,
            "\"{text}\" was read as a value of {option}, not as a prompt"
        )
    }
}

/// The parts of `value` between white space, and between commas with `commas`, outside
/// parentheses.
fn parts(value: &str, commas: bool) -> Vec<&str> {
    let mut depth = 0usize;
    (value.split(|c: char| {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0 && (c.is_whitespace() || (commas && c == ','))
    }))
    .filter(|part| !part.is_empty())
    .collect()
}

/// Whether a value of a list of tools is none: it has several words or reads as a sentence, and
/// not each of its entries is a tool Ryuzi has.
fn is_no_list(value: &str) -> bool {
    !parts(value, true).into_iter().all(is_tool)
        && (parts(value, false).len() > 1 || is_sentence(value))
}

/// Whether `entry` is a rule for a tool Ryuzi has or for one of an MCP server.
fn is_tool(entry: &str) -> bool {
    let (name, _) = parsed_entry(entry);
    name.starts_with("mcp__") || TOOLS.iter().any(|tool| tool.name == name)
}

/// Whether `entry` is written like a rule for a tool, which Ryuzi may not have.
fn is_tool_like(entry: &str) -> bool {
    static RULE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)^(?:[A-Z]\w*|\w*_\w*|\*)(?:\*|\(.*\))?$").unwrap());
    RULE.is_match(entry)
}

/// Whether `value` is a sentence, and not a path, an address or JSON: it has white space or a
/// letter outside ASCII, and a word that does not start as a tool's name does.
fn is_sentence(value: &str) -> bool {
    static PLACE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(?:[.~{\\]|/\S*/|\w+:\S)").unwrap());
    let value = value.trim();
    let named = |word: &str| {
        word.starts_with(|c: char| c.is_ascii_uppercase() || c == '(') || word.starts_with("mcp__")
    };
    value.contains(|c: char| c.is_whitespace() || !c.is_ascii())
        && !PLACE.is_match(value)
        && !parts(value, true).into_iter().all(named)
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    const VALUES: &str =
        include_str!("../../../../../../../tests/fixtures/background/bg-launch-values-piped.json");

    /// What a launch with `argv` says of a prompt that an option took.
    fn said(argv: &[&str]) -> Option<String> {
        let Some(Ok(super::super::Invocation::Background { misread, .. })) =
            super::super::parse(argv)
        else {
            panic!("{argv:?} is no background launch");
        };
        let grants = misread.iter().find(|misread| misread.grants());
        (grants.map(Misread::refusal)).or(misread.first().map(Misread::note))
    }

    /// The launches of the `sentence` cases and `beside`: which of them say that a prompt was read
    /// as a value, and in which words.
    #[test]
    fn a_prompt_among_an_options_values_is_named_as_recorded() {
        let fixture: Value = serde_json::from_str(VALUES).unwrap();
        let mut compared = (0, 0);
        for launch in fixture["expected"]["launches"].as_array().unwrap() {
            let case = launch["case"].as_str().unwrap();
            let recorded = launch["stderrUtf8"].as_str().unwrap();
            if !(case.starts_with("sentence") || case == "beside") {
                continue;
            }
            let argv: Vec<String> = (launch["argv"].as_array().unwrap().iter())
                .map(|word| word.as_str().unwrap().replace("{run}", r"D:\run"))
                .collect();
            let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
            let want = (recorded.contains("not as a prompt")).then(|| {
                let words = recorded.replace("Starting background service…\n", "");
                words.trim_end().replace("Claude Code", "Ryuzi")
            });
            compared.0 += 1;
            compared.1 += usize::from(want.is_some());
            assert_eq!(said(&argv), want, "{argv:?}");
        }
        assert_eq!(compared, (43, 18));
    }

    /// The forms no recording has: rules for tools Ryuzi does not have, brackets, commas and
    /// commands of a skill, which are values, and the places a folder can be named by.
    #[test]
    fn a_value_that_names_tools_or_a_place_is_no_prompt() {
        for (option, values) in [
            ("--allowedTools", &["Read", "PowerShell(git status:*)"][..]),
            ("--allowedTools", &["Read", "Grep", "PowerShell"]),
            (
                "--allowedTools",
                &["Read", "Bash(git log:*),PowerShell(git log:*)"],
            ),
            ("--allowedTools", &["Read", "Bash(echo (a) b), Task"]),
            ("--allowedTools", &["Read", ""]),
            ("--allowedTools", &["mcp__server", "mcp__server__*"]),
            ("--add-dir", &["a", "~/my folder"]),
            ("--add-dir", &["a", r"\\host\my share"]),
            ("--add-dir", &["a", "/d/my folder"]),
            ("--add-dir", &["a", "Program Files (x86)"]),
            ("--mcp-config", &["a.json", r#"{"mcpServers": {}}"#]),
            ("--add-dir", &["look at this folder"]),
        ] {
            assert_eq!(Misread::among(option, values), None, "{values:?}");
        }
    }
}
