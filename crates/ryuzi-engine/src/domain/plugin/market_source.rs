//! The source `plugin marketplace add` is given: how it is read, what an install link may name,
//! and which added marketplace it stands for
//! (fixtures/extensions/plugin-marketplace-add-options-print.json).

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{json, Map, Value};

/// How `add` reads a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Form {
    /// A path: `./`, `../`, `.\`, `..\`, `/`, `~` or a drive.
    Path,
    /// A repository or a web address, as `known_marketplaces.json` records it.
    Fetched(Value),
    /// A word with a '/' that is not an `owner/repo`.
    NotShorthand,
    /// None of these: `add` refuses it.
    Neither,
}

/// A source `user@host:path`, with its ref.
static SCP: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"^([a-zA-Z0-9._-]+@[^:]+:.+?(?:\.git)?)(?:#(.+))?$"));

static PATH: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:~|\.\.?[/\\]|/|[a-zA-Z]:[/\\])"));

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

/// How `add` reads `source`, which has no white space around it
/// (fixtures/extensions/plugin-marketplace-git-sources-print.json).
pub fn form(source: &str) -> Form {
    if let Some(parts) = SCP.captures(source) {
        let reference = parts.get(2).map(|reference| reference.as_str());
        return Form::Fetched(pinned(
            json!({"source": "git", "url": &parts[1]}),
            reference,
        ));
    }
    if source.starts_with("http://") || source.starts_with("https://") {
        let (address, reference) = match source.split_once('#') {
            Some((address, reference)) => (address, Some(reference).filter(|r| !r.is_empty())),
            None => (source, None),
        };
        return Form::Fetched(web(address, reference));
    }
    if PATH.is_match(source) {
        return Form::Path;
    }
    if !source.contains('/') || source.starts_with('@') || source.contains(':') {
        return Form::Neither;
    }
    let (repo, reference) = match source.split_once(['#', '@']) {
        Some((repo, reference)) if !reference.is_empty() => (repo, Some(reference)),
        Some(_) => return Form::NotShorthand,
        None => (source, None),
    };
    match SHORTHAND.is_match(repo) {
        true => Form::Fetched(pinned(json!({"source": "github", "repo": repo}), reference)),
        false => Form::NotShorthand,
    }
}

/// `record` with its `ref`, if it has one.
fn pinned(mut record: Value, reference: Option<&str>) -> Value {
    if let Some(reference) = reference {
        record["ref"] = Value::from(reference);
    }
    record
}

/// The source of a web address: a git repository when it ends in `.git`, has the `/_git/` of
/// Azure DevOps or is a repository's page on a host known for them, else a file to download.
fn web(address: &str, reference: Option<&str>) -> Value {
    let git = |url: &str| pinned(json!({"source": "git", "url": url}), reference);
    if address.ends_with(".git") || address.contains("/_git/") {
        return git(address);
    }
    match page(address) {
        Some(repository) => git(&repository),
        None => json!({"source": "url", "url": address}),
    }
}

/// The repository whose page `address` is. On `gitlab.com` a path with `-` in it is a page inside
/// a repository, and one that starts with `api` is none.
fn page(address: &str) -> Option<String> {
    let parsed = url::Url::parse(address).ok()?;
    let host = parsed.host_str()?;
    let is = |name: &str| host == name || host.strip_prefix("www.") == Some(name);
    let path = address.split_once("://")?.1;
    if path.split('/').next()?.contains('\\') {
        return None;
    }
    let plain = address.split('?').next()?.trim_end_matches('/');
    if is("github.com") {
        let mut parts = parsed.path().trim_start_matches('/').split('/');
        let (owner, repo) = (parts.next()?, parts.next()?);
        return (!owner.is_empty() && !repo.is_empty()).then(|| format!("{plain}.git"));
    }
    let parts: Vec<&str> = parsed.path().split('/').filter(|p| !p.is_empty()).collect();
    let project = is("gitlab.com")
        && parts.len() >= 2
        && !address.contains('?')
        && !address.contains('%')
        && parts[0] != "api"
        && !parts.contains(&"-");
    project.then(|| format!("{plain}.git"))
}

/// The `owner/repo` a `github` source names, and its two addresses: over SSH and over HTTPS.
pub fn github_addresses(repo: &str) -> [String; 2] {
    [
        format!("git@github.com:{repo}.git"),
        format!("https://github.com/{repo}.git"),
    ]
}

/// Whether `source` is a folder or a file of this computer, which nothing has to fetch.
pub fn is_local(source: &Value) -> bool {
    matches!(
        source.get("source").and_then(Value::as_str),
        Some("directory" | "file")
    )
}

/// Whether two sources are the same: a repository of the public host in any case, the rest as
/// written.
pub fn same(one: &Value, other: &Value) -> bool {
    let plain = |source: &Value| {
        let mut source = source.clone();
        if source.get("source").and_then(Value::as_str) == Some("github") {
            if let Some(repo) = source.get("repo").and_then(Value::as_str) {
                source["repo"] = Value::from(repo.to_lowercase());
            }
        }
        source
    };
    plain(one) == plain(other)
}

/// Whether the vendor of the reserved names publishes `source`.
pub fn is_official(source: &Value) -> bool {
    let text = |key: &str| source.get(key).and_then(Value::as_str);
    text("repo")
        .or_else(|| text("url"))
        .and_then(github_repo)
        .is_some_and(|repo| repo.starts_with("anthropics/"))
}

/// Whether two sources are at the same address, whatever they fetch of it.
pub fn same_address(one: &Value, other: &Value) -> bool {
    comparable(one) == comparable(other)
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

    /// What the recordings show only through `add`: the forms of a source.
    #[test]
    fn a_source_is_a_path_a_fetched_source_or_neither() {
        for path in ["./m", "../m", r".\m", r"..\m", "/m", r"D:\m", "d:/m", "~/m"] {
            assert_eq!(form(path), Form::Path, "{path}");
        }
        let git = |url: &str| json!({"source": "git", "url": url});
        for (source, record) in [
            (
                "owner/repo",
                json!({"source": "github", "repo": "owner/repo"}),
            ),
            (
                "o/r#v1",
                json!({"source": "github", "repo": "o/r", "ref": "v1"}),
            ),
            (
                "o/r@a/b",
                json!({"source": "github", "repo": "o/r", "ref": "a/b"}),
            ),
            (
                "https://example.test/m.json#x",
                json!({"source": "url", "url": "https://example.test/m.json"}),
            ),
            (
                "https://example.test/r.git#dev",
                json!({"source": "git", "url": "https://example.test/r.git", "ref": "dev"}),
            ),
            (
                "https://dev.example.test/o/_git/r",
                git("https://dev.example.test/o/_git/r"),
            ),
            ("https://github.com/o/r/", git("https://github.com/o/r.git")),
            (
                "https://gitlab.com/g/s/r",
                git("https://gitlab.com/g/s/r.git"),
            ),
            (
                "https://gitlab.com/g/r/-/raw/m.json",
                json!({"source": "url", "url": "https://gitlab.com/g/r/-/raw/m.json"}),
            ),
            (
                "https://github.com/only",
                json!({"source": "url", "url": "https://github.com/only"}),
            ),
            ("git@example.test:o/r.git", git("git@example.test:o/r.git")),
            (
                "git@example.test:o/r.git#v1",
                json!({"source": "git", "url": "git@example.test:o/r.git", "ref": "v1"}),
            ),
        ] {
            assert_eq!(form(source), Form::Fetched(record), "{source}");
        }
        for shorthand in ["sub/folder/deep", "o/r#", "-o/r"] {
            assert_eq!(form(shorthand), Form::NotShorthand, "{shorthand}");
        }
        for neither in ["market", "nonsense", ".", "a:b/c", "@o/r", "file:///x/y"] {
            assert_eq!(form(neither), Form::Neither, "{neither}");
        }
    }

    #[test]
    fn a_source_keeps_its_address_in_another_spelling() {
        let github = json!({"source": "github", "repo": "Acme/Tools", "ref": "v1"});
        assert!(same(
            &github,
            &json!({"source": "github", "repo": "acme/tools", "ref": "v1"})
        ));
        assert!(!same(
            &github,
            &json!({"source": "github", "repo": "acme/tools"})
        ));
        assert!(same_address(
            &json!({"source": "git", "url": "https://github.com/acme/tools.git"}),
            &json!({"source": "github", "repo": "acme/tools", "sparsePaths": ["a"]})
        ));
        assert!(is_official(
            &json!({"source": "github", "repo": "anthropics/x"})
        ));
        assert!(!is_official(
            &json!({"source": "git", "url": "https://example.test/anthropics/x"})
        ));
    }
}
