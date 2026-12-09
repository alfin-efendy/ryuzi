//! The front matter of a command or agent file: 'key: value' lines between '---' fences at the
//! start of the file, as the comparator reads them (fixtures/discovery/user-commands-120x40.json,
//! contributed-commands-120x40.json, agent-mentions-120x40.json, front-matter-nesting-120x40.json).
//! A value that opens a quote and does not close it makes the whole front matter fail, so the
//! file has no fields (bad-quote.md); other text, such as '[unclosed', is kept as it is
//! (bad-front.md). Only top-level keys are fields: the keys of the first line's indentation,
//! a leading tab counting as two spaces, as the comparator's second reading of a block it could
//! not parse turns it. A line indented further belongs to a key with no value, or continues a
//! plain value; under any other value, it makes the whole front matter fail.

/// The fields of a file's front matter and the body after it.
#[derive(Debug, PartialEq, Eq)]
pub struct FrontMatter<'a> {
    fields: Vec<(&'a str, String)>,
    pub body: &'a str,
}

impl FrontMatter<'_> {
    /// The value of `key`, without its quotes; `None` when the front matter has no such key.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value.as_str())
    }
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
    Open,
    /// The plain value of field `index`, which a further-indented line without a key continues.
    Plain(usize),
    /// A quoted value, which nothing may follow at a deeper indentation.
    Quoted,
}

/// The top-level fields of a front matter `block`; `None` when it does not parse.
fn fields(block: &str) -> Option<Vec<(&str, String)>> {
    let mut fields: Vec<(&str, String)> = Vec::new();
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
        if indent > base {
            match last {
                Some(Last::Open) => continue,
                Some(Last::Plain(index)) if !is_key(content) => {
                    let (_, value) = &mut fields[index];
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
        let unquoted = unquote(value)?;
        last = Some(match value {
            "" => Last::Open,
            _ if unquoted.as_str() == value => Last::Plain(fields.len()),
            _ => Last::Quoted,
        });
        fields.push((key.trim(), unquoted));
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
