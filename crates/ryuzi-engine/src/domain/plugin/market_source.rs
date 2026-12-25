//! The source `plugin marketplace add` is given: how it is read, what an install link may name,
//! and which added marketplace it stands for
//! (fixtures/extensions/plugin-marketplace-add-options-print.json).

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{json, Map, Value};

/// How `add` reads a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// A path: `./`, `../`, `.\`, `..\`, `/` or a drive.
    Path,
    /// A repository, a web address or a `~` path. Ryuzi fetches nothing and expands no `~`, so
    /// `add` reads it as a folder.
    Other,
    /// None of these: `add` refuses it.
    Neither,
}

/// A source that is a repository or a web address, rather than a path or a bare word.
static OTHER: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^(?:~|[a-zA-Z0-9._-]+@[^:]+:.|https?://|[^@:/][^:]*/[^:]*$)"));

static PATH: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:\.\.?[/\\]|/|[a-zA-Z]:[/\\])"));

/// An `owner/repo` shorthand.
static SHORTHAND: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?/[A-Za-z0-9._-]+$"));

/// An `https://` URL or an SSH address, as an install link may give one.
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"^(?:https://[A-Za-z0-9_][A-Za-z0-9_.-]*(?::[0-9]{1,5})?(?:/[A-Za-z0-9_.~:/+-]*)?",
        r"|[A-Za-z0-9_][A-Za-z0-9_-]{0,63}@[A-Za-z0-9_][A-Za-z0-9_.-]*:[A-Za-z0-9_.~:/+-]+)$"
    ))
});

/// A `.` or `..` segment.
static DOT_SEGMENT: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?:^|[/:])\.\.?(?:[/:]|$)"));

/// A git ref an install link may name.
static REF: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[A-Za-z0-9_][A-Za-z0-9_./-]{0,127}$"));

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("a valid pattern")
}

/// How `add` reads `source`.
pub fn form(source: &str) -> Form {
    if PATH.is_match(source) {
        Form::Path
    } else if OTHER.is_match(source) {
        Form::Other
    } else {
        Form::Neither
    }
}

/// Why an install link may not name a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkRefusal {
    /// It is longer than a link may be: its length.
    Long(usize),
    /// It holds a percent-encoded character.
    Encoded,
    /// It is not an `owner/repo`, an `https://` URL or an SSH address.
    NotAnAddress,
    /// It has a `.`, `..` or empty path segment.
    Segments,
    /// The git ref after '#' or '@' has a character a ref may not have.
    Ref,
}

/// The marketplace source an install link's `source` names, as `known_marketplaces.json` records
/// one. White space around it is not left out
/// (fixtures/extensions/plugin-marketplace-add-forms-print.json, link-padded).
pub fn link(source: &str) -> Result<Value, LinkRefusal> {
    let length = source.encode_utf16().count();
    if length > 256 {
        return Err(LinkRefusal::Long(length));
    }
    let (address, reference) = match source.split_once('#') {
        Some((address, reference)) => (address, Some(reference)),
        // Without a ':', which an address has, '@' starts the ref.
        None => match source.split_once('@').filter(|_| !source.contains(':')) {
            Some((address, reference)) => (address, Some(reference)),
            None => (source, None),
        },
    };
    if address.contains('%') {
        return Err(LinkRefusal::Encoded);
    }
    let shorthand = SHORTHAND.is_match(address);
    if !shorthand && !ADDRESS.is_match(address) {
        return Err(LinkRefusal::NotAnAddress);
    }
    let path = address.strip_prefix("https://").unwrap_or(address);
    if DOT_SEGMENT.is_match(address) || path.contains("//") {
        return Err(LinkRefusal::Segments);
    }
    if reference.is_some_and(|reference| !REF.is_match(reference)) {
        return Err(LinkRefusal::Ref);
    }
    let mut record = match address.strip_prefix("https://") {
        _ if shorthand => json!({"source": "github", "repo": address}),
        None => json!({"source": "git", "url": address}),
        Some(_) if address.ends_with(".git") || address.contains("/_git/") => {
            json!({"source": "git", "url": address})
        }
        // A repository's page on the public host is the repository.
        Some(_) if github_repo(address).is_some() => {
            json!({"source": "git", "url": format!("{}.git", address.trim_end_matches('/'))})
        }
        Some(_) => return Ok(json!({"source": "url", "url": address})),
    };
    if let Some(reference) = reference {
        record["ref"] = Value::from(reference);
    }
    Ok(record)
}

/// The name of the first marketplace of `known_marketplaces.json`'s entries `known` whose source
/// is the one `link` names.
pub fn known_as(known: &Map<String, Value>, link: &Value) -> Option<String> {
    let wanted = comparable(link);
    known
        .iter()
        .find(|(_, entry)| entry.get("source").map(comparable) == Some(wanted.clone()))
        .map(|(name, _)| name.clone())
}

/// A source as two of them are compared: without the members that only say how to fetch it, a
/// repository of the public host by its `owner/repo` in lower case, and a URL without its user.
fn comparable(source: &Value) -> Value {
    let mut source = source.clone();
    let Some(members) = source.as_object_mut() else {
        return source;
    };
    for key in ["sparsePaths", "skipLfs", "headers", "headersHelper"] {
        members.remove(key);
    }
    let text = |members: &Map<String, Value>, key: &str| {
        members.get(key).and_then(Value::as_str).map(str::to_owned)
    };
    let kind = text(members, "source").unwrap_or_default();
    let repo = match kind.as_str() {
        "github" => text(members, "repo"),
        "git" => text(members, "url"),
        _ => None,
    };
    if let Some(repo) = repo.and_then(|repo| github_repo(&repo)) {
        members.remove("url");
        members.insert("source".into(), "github".into());
        members.insert("repo".into(), repo.into());
    } else if let Some(url) = text(members, "url") {
        members.insert("url".into(), without_user(&url).into());
    }
    source
}

/// `url` without the user an `http` or `https` URL names before its host.
fn without_user(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let web = scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https");
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    match authority.rsplit_once('@').filter(|_| web) {
        Some((user, _)) => format!("{scheme}://{}", &rest[user.len() + 1..]),
        None => url.to_owned(),
    }
}

/// The `owner/repo`, in lower case, that `text` names on the public host `github.com`: itself, a
/// URL or an SSH address.
fn github_repo(text: &str) -> Option<String> {
    let public = |host: &str| {
        ["github.com", "www.github.com"]
            .iter()
            .any(|name| host.eq_ignore_ascii_case(name))
    };
    // The host's other name for SSH.
    let over_ssh = |host: &str| public(host) || host.eq_ignore_ascii_case("ssh.github.com");
    let path = if let Some((scheme, rest)) = text.split_once("://") {
        let ssh = matches!(scheme, "ssh" | "git+ssh");
        if !ssh && !matches!(scheme, "http" | "https" | "git" | "git+http" | "git+https") {
            return None;
        }
        let (authority, path) = rest.split_once('/')?;
        let host = authority.rsplit('@').next()?;
        let host = host.split(':').next()?;
        if !(public(host) || ssh && over_ssh(host)) {
            return None;
        }
        path.split(['?', '#']).next()?
    } else if let Some((before, path)) = text.split_once(':') {
        let host = before.split_once('@').map_or(before, |(_, host)| host);
        if before.contains('/') || !over_ssh(host) {
            return None;
        }
        path.strip_prefix('/').unwrap_or(path)
    } else {
        text
    };
    let path = path.strip_suffix('/').unwrap_or(path);
    let path = match path.len().checked_sub(4).and_then(|at| path.get(at..)) {
        Some(end) if end.eq_ignore_ascii_case(".git") => &path[..path.len() - 4],
        _ => path,
    };
    (SHORTHAND.is_match(path) && !path.ends_with("/.") && !path.ends_with("/.."))
        .then(|| path.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the recording shows only through `add`: the forms of a source.
    #[test]
    fn a_source_is_a_path_another_source_or_neither() {
        for path in ["./m", "../m", r".\m", r"..\m", "/m", r"D:\m", "d:/m"] {
            assert_eq!(form(path), Form::Path, "{path}");
        }
        for other in [
            "owner/repo",
            "sub/folder",
            "https://example.test/m.json",
            "http://example.test/m.json",
            "git@example.test:o/r.git",
            "~/m",
        ] {
            assert_eq!(form(other), Form::Other, "{other}");
        }
        for neither in ["market", "nonsense", ".", "a:b/c", "@o/r"] {
            assert_eq!(form(neither), Form::Neither, "{neither}");
        }
    }
}
