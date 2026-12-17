//! The front matter of a command or agent file: 'key: value' lines between '---' fences at the
//! start of the file, as the comparator reads them (fixtures/discovery/user-commands-120x40.json,
//! contributed-commands-120x40.json, agent-mentions-120x40.json, front-matter-nesting-120x40.json).
//! A value that opens a quote and does not close it makes the whole front matter fail, so the
//! file has no fields (bad-quote.md); other text, such as '[unclosed', is kept as it is
//! (bad-front.md). Only top-level keys are fields: the keys of the first line's indentation,
//! a leading tab counting as two spaces, as the comparator's second reading of a block it could
//! not parse turns it. A line indented further belongs to a key with no value, or continues a
//! plain value; under any other value, it makes the whole front matter fail.

use crate::domain::permission::Rule;

#[derive(Debug, PartialEq, Eq)]
struct Field<'a> {
    key: &'a str,
    value: String,
    block: Vec<&'a str>,
}

/// The fields of a file's front matter and the body after it.
#[derive(Debug, PartialEq, Eq)]
pub struct FrontMatter<'a> {
    fields: Vec<Field<'a>>,
    pub body: &'a str,
}

impl FrontMatter<'_> {
    /// The value of `key`, without its quotes; `None` when the front matter has no such key.
    pub fn get(&self, key: &str) -> Option<&str> {
        let mut fields = self.fields.iter().filter(|field| field.key == key);
        // descriptions-yaml-120x40.json: the last description wins.
        let field = if key == "description" {
            fields.next_back()
        } else {
            fields.next()
        }?;
        Some(&field.value)
    }

    /// Only an absent key means no declaration. A malformed entry invalidates the whole list.
    pub fn tool_list(&self, key: &str) -> Option<Vec<String>> {
        let field = self.fields.iter().find(|field| field.key == key)?;
        let tools: Option<Vec<String>> = entries(field)
            .into_iter()
            .map(|entry| tool(entry?))
            .collect();
        Some(tools.unwrap_or_default())
    }

    /// Agent lists keep readable names even in a broken list. Only a complete list can
    /// declare a wildcard. Preserve an unreadable declaration for the zero-tools refusal.
    pub fn agent_list(&self, key: &str) -> Option<Result<Vec<String>, String>> {
        let field = self.fields.iter().find(|field| field.key == key)?;
        let mut valid = true;
        let items = if field.value.is_empty() {
            entries(field)
        } else {
            let value = field.value.trim();
            let inner = match value.strip_prefix('[') {
                Some(list) => list.strip_suffix(']').unwrap_or_else(|| {
                    valid = false;
                    list
                }),
                None => value,
            };
            agent_entries(inner)
        };
        let mut names = Vec::new();
        for item in items {
            let name = item.and_then(|item| match item.trim() {
                "*" | "'*'" | "\"*\"" => Some("*".to_owned()),
                entry => tool(entry).filter(|name| balanced(name)),
            });
            match name {
                Some(name) => names.push(name),
                None => valid = false,
            }
        }
        if !valid {
            names.retain(|name| name != "*");
            if names.is_empty() {
                return Some(Err(if field.value.is_empty() {
                    field.block.join(", ")
                } else {
                    field.value.clone()
                }));
            }
        }
        Some(Ok(names))
    }
}

/// Rule::parse only checks for a final ')'. Check the whole entry in both list forms
/// before letting a wildcard elsewhere in the list take effect.
fn balanced(entry: &str) -> bool {
    let mut depth = 0usize;
    for c in entry.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return false,
            ')' => depth -= 1,
            _ => {}
        }
    }
    depth == 0
}

/// Keep commas inside rules, quotes and nested collections. A nested collection is
/// rejected as one entry, including any tool names inside it.
fn agent_entries(inner: &str) -> Vec<Option<&str>> {
    if inner.trim().is_empty() {
        return Vec::new();
    }
    let mut depth = 0usize;
    let mut nested = 0usize;
    let mut quote = None;
    inner
        .split(|c| {
            match (quote, c) {
                (Some(end), _) if c == end => quote = None,
                (Some(_), _) => {}
                (_, '"' | '\'') if depth == 0 => quote = Some(c),
                (_, '(') => depth += 1,
                (_, ')') => depth = depth.saturating_sub(1),
                (_, '[' | '{') if depth == 0 => nested += 1,
                (_, ']' | '}') if depth == 0 => nested = nested.saturating_sub(1),
                _ => {}
            }
            c == ',' && depth == 0 && nested == 0 && quote.is_none()
        })
        .map(Some)
        .collect()
}

/// The entries of a list as written: a block of `- ` lines, or one line of entries separated by
/// commas, in brackets or not. A block line that is no entry gives `None`.
fn entries<'a>(field: &'a Field<'_>) -> Vec<Option<&'a str>> {
    if field.value.is_empty() {
        return field
            .block
            .iter()
            .map(|line| line.strip_prefix("- "))
            .collect();
    }
    let value = field.value.trim();
    let items = value
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(value);
    items.split(',').map(Some).collect()
}

/// Keep skill rules such as Bash(mkdir *) intact. A mapping or a non-string scalar
/// cannot name a tool.
fn tool(item: &str) -> Option<String> {
    let item = item.trim();
    if matches!(
        item.to_ascii_lowercase().as_str(),
        "null" | "true" | "false"
    ) || item.parse::<f64>().is_ok()
    {
        return None;
    }
    let name = unquote(item)?;
    Rule::parse(&name)?;
    Some(name)
}

/// The front matter of `text`, whose lines end with '\n'.
pub fn parse(text: &str) -> FrontMatter<'_> {
    let none = |body| FrontMatter {
        fields: Vec::new(),
        body,
    };
    let Some(rest) = text.strip_prefix("---\n") else {
        return none(text);
    };
    let Some(end) = rest.find("\n---") else {
        return none(text);
    };
    let body = rest[end + 4..].trim_start_matches(['-']);
    match fields(&rest[..end]) {
        Some(fields) => FrontMatter { fields, body },
        None => none(body),
    }
}

/// What the last top-level key holds, which decides what a line indented under it means.
enum Last {
    /// No value: a nested block, whose lines are not fields.
    Open(usize),
    /// The plain value of field `index`, which a further-indented line without a key continues.
    Plain(usize),
    /// A quoted value, which nothing may follow at a deeper indentation.
    Quoted,
}

/// The top-level fields of a front matter `block`; `None` when it does not parse.
fn fields(block: &str) -> Option<Vec<Field<'_>>> {
    let mut fields: Vec<Field<'_>> = Vec::new();
    let mut base = None;
    let mut last = None;
    for line in block.lines() {
        let content = line.trim_start_matches([' ', '\t']);
        if content.trim().is_empty() {
            continue;
        }
        let indent: usize = line[..line.len() - content.len()]
            .chars()
            .map(|c| if c == '\t' { 2 } else { 1 })
            .sum();
        let base = *base.get_or_insert(indent);
        if indent < base {
            return None;
        }
        if indent > base || (matches!(last, Some(Last::Open(_))) && content.starts_with("- ")) {
            match last {
                Some(Last::Open(index)) => {
                    fields[index].block.push(content.trim_end());
                    continue;
                }
                Some(Last::Plain(index)) if !is_key(content) => {
                    let value = &mut fields[index].value;
                    value.push(' ');
                    value.push_str(content.trim_end());
                    continue;
                }
                _ => return None,
            }
        }
        let Some((key, value)) = content.split_once(':') else {
            last = None;
            continue;
        };
        let value = value.trim();
        // A hash in a quoted description or inside a word is literal.
        let value = if key.trim() == "description" && !value.starts_with(['"', '\'']) {
            value
                .split_once(" #")
                .map_or(value, |(text, _)| text.trim_end())
        } else {
            value
        };
        let unquoted = unquote(value)?;
        last = Some(match value {
            "" => Last::Open(fields.len()),
            _ if unquoted.as_str() == value => Last::Plain(fields.len()),
            _ => Last::Quoted,
        });
        fields.push(Field {
            key: key.trim(),
            value: unquoted,
            block: Vec::new(),
        });
    }
    Some(fields)
}

/// Whether a line's text starts a key: a colon followed by a space or ending the line.
fn is_key(content: &str) -> bool {
    content.trim_end().ends_with(':') || content.contains(": ")
}

/// `value` without the quotes around it; `None` when it opens a quote it does not close.
fn unquote(value: &str) -> Option<String> {
    for quote in ['"', '\''] {
        if let Some(inner) = value.strip_prefix(quote) {
            return inner.strip_suffix(quote).map(str::to_owned);
        }
    }
    Some(value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_and_agent_tool_lists_use_the_same_forms_and_only_top_level_keys() {
        for key in ["allowed-tools", "tools"] {
            for value in [" Read, Grep", " [Read, Grep]", "\n- Read\n- Grep"] {
                let text = format!("---\n{key}:{value}\ndescription: Demo\n---\n");
                assert_eq!(parse(&text).tool_list(key).unwrap(), ["Read", "Grep"]);
            }
            let nested = format!("---\nmetadata:\n  {key}: Read\n---\n");
            assert_eq!(parse(&nested).tool_list(key), None);
        }
        let skill = parse("---\nallowed-tools: Bash(mkdir *)\n---\n");
        assert_eq!(skill.tool_list("allowed-tools").unwrap(), ["Bash(mkdir *)"]);
        assert_eq!(skill.agent_list("tools"), None);
    }

    #[test]
    fn a_list_holds_an_entry_in_each_of_its_forms() {
        for value in [
            " \"*\"",
            " Read, '*'",
            " [Read, \"*\"]",
            "\n- Read\n- \"*\"",
        ] {
            let text = format!("---\ntools:{value}\n---\n");
            let tools = parse(&text).agent_list("tools").unwrap().unwrap();
            assert!(tools.iter().any(|tool| tool == "*"), "{value}");
            assert_eq!(parse(&text).agent_list("allowed-tools"), None);
        }
    }

    #[test]
    fn fields_lose_their_quotes_and_the_body_follows_the_fence() {
        let front = parse("---\ndescription: Deploy it\nargument-hint: \"[env]\"\n---\nBody.\n");
        assert_eq!(front.get("description"), Some("Deploy it"));
        assert_eq!(front.get("argument-hint"), Some("[env]"));
        assert_eq!(front.get("name"), None);
        assert_eq!(front.body, "\nBody.\n");
        let plain = parse("No front matter.\n");
        assert_eq!(
            (plain.get("description"), plain.body),
            (None, "No front matter.\n")
        );
    }

    #[test]
    fn an_unclosed_quote_fails_the_whole_front_matter() {
        // contributed-commands-120x40.json: bad-quote.md loses its hint too, bad-front.md
        // keeps both.
        let bad = "---\ndescription: \"unterminated quote\nargument-hint: <y>\n---\nBody line.\n";
        let front = parse(bad);
        assert_eq!(front.get("description"), None);
        assert_eq!(front.get("argument-hint"), None);
        assert_eq!(front.body, "\nBody line.\n");
        let kept = parse("---\ndescription: [unclosed\nargument-hint: <x>\n---\nBody.\n");
        assert_eq!(kept.get("description"), Some("[unclosed"));
        assert_eq!(kept.get("argument-hint"), Some("<x>"));
    }

    #[test]
    fn only_top_level_keys_are_read_and_a_key_indented_under_a_value_fails_the_parse() {
        // fixtures/discovery/front-matter-nesting-120x40.json, the command and agent files.
        let read = |text: &str, key: &str| parse(text).get(key).map(str::to_owned);
        let nested = "---\nmetadata:\n  description: Nested command description\n---\nBody.\n";
        assert_eq!(read(nested, "description"), None);
        let indented = "---\n  description: Indented command description\n---\nBody.\n";
        assert_eq!(
            read(indented, "description").as_deref(),
            Some("Indented command description")
        );
        let mixed =
            "---\nargument-hint: '[x]'\n  description: Mixed indent command description\n---\nB.\n";
        assert_eq!(read(mixed, "description"), None);
        assert_eq!(read(mixed, "argument-hint"), None);
        let after = "---\ndescription: Top command description\n  argument-hint: '[x]'\n---\nB.\n";
        assert_eq!(read(after, "description"), None);
        let both = "---\ndescription: Top-level command description\nmetadata:\n  description: \
                    Nested command description too\n---\nB.\n";
        assert_eq!(
            read(both, "description").as_deref(),
            Some("Top-level command description")
        );
        let tab = "---\n\tdescription: Tab indented command description\n---\nB.\n";
        assert_eq!(
            read(tab, "description").as_deref(),
            Some("Tab indented command description")
        );
        let all =
            "---\n  name: fma-allindented\n  description: All-indented agent description\n---\n";
        assert_eq!(read(all, "name").as_deref(), Some("fma-allindented"));
        assert_eq!(
            read(all, "description").as_deref(),
            Some("All-indented agent description")
        );
        let tabbed = "---\nname: fma-tab\n\tdescription: Tab indented agent description\n---\n";
        assert_eq!(read(tabbed, "name"), None);
        let agent = "---\nname: fma-indented\n  description: Indented agent description\n---\n";
        assert_eq!(read(agent, "name"), None);
        // The body still follows the fence when the front matter fails.
        assert_eq!(parse(mixed).body, "\nB.\n");
    }
}
