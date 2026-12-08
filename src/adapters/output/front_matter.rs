//! The front matter of a command or agent file: 'key: value' lines between '---' fences at the
//! start of the file, as the comparator reads them (fixtures/discovery/user-commands-120x40.json,
//! contributed-commands-120x40.json, agent-mentions-120x40.json). A value that opens a quote and
//! does not close it makes the whole front matter fail, so the file has no fields (bad-quote.md);
//! other text, such as '[unclosed', is kept as it is (bad-front.md).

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
    let mut fields = Vec::new();
    for line in rest[..end].lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        match unquote(value.trim()) {
            Some(value) => fields.push((key.trim(), value)),
            None => return none(body),
        }
    }
    FrontMatter { fields, body }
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
}
