//! The address of a marketplace that is fetched: which ones git may be given, how one is shown
//! without what it keeps secret, and what a failed clone is told as
//! (fixtures/extensions/plugin-marketplace-git-sources-print.json).

use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use serde_json::Value;
use url::{Host, Url};

use super::shown;

/// An address that cannot be shown without what it may keep secret.
const REDACTED: &str = "[redacted URL]";

/// What git may be given.
const SUPPORTED: &str = "https, http, ssh (also written git+ssh or ssh+git), user@host:path, or a \
                         local file:// address with no host. git:// isn't supported because it \
                         isn't encrypted.";

/// `user@host:path`, with a user and a host that no program can read as an option.
static SCP: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"^[A-Za-z0-9._][A-Za-z0-9._-]*@(?:[A-Za-z0-9._][A-Za-z0-9._-]*|\[[0-9A-Fa-f:.]+\]):(?:[^/]|/[^/]|/$)",
    )
});

/// The host of an ssh address, with its user and port.
static SSH_AUTHORITY: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"^(?:[A-Za-z0-9._][A-Za-z0-9._-]*@)?",
        r"(?:[A-Za-z0-9._][A-Za-z0-9._-]*|\[[0-9A-Fa-f:.]+\])(?::[0-9]{1,5})?$"
    ))
});

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("a valid pattern")
}

/// An address as a message quotes it.
fn quoted(url: &str) -> String {
    let before = url.rsplit_once('@').map_or("", |(before, _)| before);
    let user = before.split_once("://").map_or(before, |(_, user)| user);
    if user.contains(':') || user.contains('\\') || user.contains('%') {
        return REDACTED.to_owned();
    }
    format!("\u{201C}{}\u{201D}", shown(&printed(url), 200))
}

/// Why git may not be given `url`, in the comparator's words; `None` when it may. An address that
/// begins with `-`, or whose host does, never reaches git, which would hand it to a program that
/// reads it as an option.
pub fn refusal(url: &str) -> Option<String> {
    let invalid = |why: &str| Some(format!("Invalid git URL: {}{why}", quoted(url)));
    if url.chars().any(|c| c.is_ascii_control()) {
        return invalid(" — control characters are not allowed");
    }
    if url.contains("%00") {
        return invalid(
            " — \"%00\" in a git address means different things to different versions of git, so \
             it is not allowed. Remove it.",
        );
    }
    if bracketed(url) {
        return invalid(
            " — git can read a square bracket (also written %5B or %5D) as marking a server name \
             or where a local path starts, so it could connect to a different server or open a \
             different folder than this address names. In a server address, brackets may only \
             surround an IPv6 address, as in git@[2001:db8::1]:repo.git. Remove them, or rename \
             the folder whose name has them.",
        );
    }
    if SCP.is_match(url) {
        return url.contains("://").then(|| {
            "Invalid git URL: an address written as user@host:path can't contain \"://\", because \
             git then reads the text before \"://\" as a protocol name, as in https://. Remove \
             the \"://\"."
                .to_owned()
        });
    }
    let unread = format!(" (it could not be read as a URL). Supported: {SUPPORTED}");
    let Some((scheme, rest)) = url.split_once("://") else {
        return invalid(&unread);
    };
    let authority = rest.split('/').next().unwrap_or_default();
    match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" => {
            if authority.contains('\\') {
                return invalid(
                    " — a backslash before the first \"/\" can make git connect to a different \
                     server than this address names. Remove it, or write it as %5C if it is part \
                     of a user name.",
                );
            }
            match Url::parse(url) {
                Ok(parsed) if parsed.has_host() => None,
                _ => invalid(&unread),
            }
        }
        "ssh" | "git+ssh" | "ssh+git" => {
            if SSH_AUTHORITY.is_match(authority) && !url.contains(['?', '#']) {
                return None;
            }
            Some(format!(
                "Invalid ssh git URL: the host must be a hostname or bracketed IPv6 literal \
                 (optionally :port), the user a plain name, and the URL may not carry ? or # ({})",
                quoted(url)
            ))
        }
        "file" => {
            // file:///path, with no host and no path that Windows reads as one.
            let path = rest.strip_prefix('/');
            let local = path.is_some_and(|path| !path.starts_with(['/', '\\']));
            (!local).then(|| {
                format!(
                    "Refusing git URL {}: a file: URL must name a local path (no host, no \
                     network-shaped path).",
                    quoted(url)
                )
            })
        }
        _ => Some(format!(
            "Invalid git URL protocol: {}. Supported: {SUPPORTED}",
            shown(&format!("{scheme}:"), 40)
        )),
    }
}

/// Whether `url` has a square bracket other than around the IPv6 address of its host.
fn bracketed(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    if !lower.contains(['[', ']']) && !lower.contains("%5b") && !lower.contains("%5d") {
        return false;
    }
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.rsplit_once("@[").map_or_else(
        || rest.strip_prefix('['),
        |(user, host)| (!user.contains('/')).then_some(host),
    );
    let Some((address, after)) = host.and_then(|host| host.split_once(']')) else {
        return true;
    };
    let after = after.to_ascii_lowercase();
    !address
        .chars()
        .all(|c| c.is_ascii_hexdigit() || ".:".contains(c))
        || !(after.is_empty() || after.starts_with([':', '/']))
        || after.contains(['[', ']'])
        || after.contains("%5b")
        || after.contains("%5d")
}

/// `url` without its user, password, query and fragment, as progress lines and errors name it.
pub fn printed(url: &str) -> String {
    let masked = masked(url);
    match masked.split_once('?') {
        Some((before, _)) => before.to_owned(),
        None => masked,
    }
}

/// The query keys whose plain values a masked address keeps.
const PLAIN_KEYS: [&str; 8] = [
    "ref",
    "branch",
    "tag",
    "path",
    "file",
    "file_path",
    "version",
    "format",
];

/// `url` without its user and password, with the values of its query hidden but for the few that
/// say what to fetch, as `plugin marketplace list` shows it. An address of another form that can
/// hold a password is not shown.
pub fn masked(url: &str) -> String {
    let mut parsed = match Url::parse(url) {
        Ok(parsed) if parsed.has_host() => parsed,
        _ => {
            let hides = url
                .rsplit_once('@')
                .is_some_and(|(before, _)| before.contains([':', '@']));
            return if hides { REDACTED.into() } else { url.into() };
        }
    };
    let _ = parsed.set_username("");
    let _ = parsed.set_password(None);
    parsed.set_fragment(None);
    let query = parsed.query().map(|query| {
        let hidden = |part: &str| match part.split_once('=') {
            _ if part.is_empty() => String::new(),
            Some((key, value))
                if PLAIN_KEYS.contains(&key.to_ascii_lowercase().as_str())
                    && value
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "_.~/-".contains(c)) =>
            {
                part.to_owned()
            }
            _ => "***".to_owned(),
        };
        query.split('&').map(hidden).collect::<Vec<_>>().join("&")
    });
    parsed.set_query(None);
    let mut text = parsed.to_string();
    let path = url.split(['?', '#']).next().unwrap_or_default();
    if !path.ends_with('/') && text.ends_with('/') {
        text.pop();
    }
    match query {
        Some(query) if !query.is_empty() => format!("{text}?{query}"),
        _ => text,
    }
}

/// `text`, which a program said about `url`, without the user, the password and the query of it.
pub fn scrubbed(text: &str, url: &str) -> String {
    let mut text = text.replace(url, &printed(url));
    let Ok(parsed) = Url::parse(url) else {
        return text;
    };
    let authority = url.split_once("://").map_or("", |(_, rest)| rest);
    let authority = authority.split(['/', '?', '#']).next().unwrap_or_default();
    if let Some((user, _)) = authority.rsplit_once('@') {
        if parsed.scheme() != "ssh" {
            text = text.replace(&format!("{user}@"), "");
        }
    }
    let secrets = [parsed.password(), parsed.query()].into_iter().flatten();
    for secret in secrets.filter(|secret| secret.len() > 3) {
        text = text.replace(secret, "***");
    }
    text
}

/// The host `url` names, without its user and port.
pub fn host(url: &str) -> Option<String> {
    if let Ok(parsed) = Url::parse(url) {
        if let Some(host) = parsed.host_str() {
            return Some(host.to_owned());
        }
    }
    let (before, _) = url.split_once(':')?;
    let host = before.rsplit_once('@').map_or(before, |(_, host)| host);
    (!host.is_empty()).then(|| host.to_owned())
}

/// Names of this computer and of the services that tell a cloud machine its own secrets.
const INNER_HOSTS: [&str; 13] = [
    "localhost",
    "localhost.localdomain",
    "localhost4",
    "localhost4.localdomain4",
    "localhost6",
    "localhost6.localdomain6",
    "ip6-localhost",
    "ip6-loopback",
    "metadata",
    "metadata.goog",
    "metadata.google.internal",
    "instance-data",
    "instance-data.ec2.internal",
];

/// Whether a download that began at `first` may follow a redirect to `next`: on the server it
/// began at, or over HTTPS to one that is neither this computer nor its link nor a cloud's
/// metadata service (fixtures/extensions/plugin-marketplace-edges-print.json, url-far-*).
pub fn may_lead_to(first: &Url, next: &Url) -> bool {
    if first.origin() == next.origin() {
        return true;
    }
    next.scheme() == "https"
        && match next.host() {
            None => false,
            Some(Host::Domain(name)) => {
                let name = name.trim_end_matches('.');
                !(name.is_empty()
                    || INNER_HOSTS.contains(&name)
                    || name.ends_with(".localhost")
                    || name.starts_with("instance-data.") && name.ends_with(".compute.internal"))
            }
            Some(Host::Ipv4(address)) => !is_inner_v4(address),
            Some(Host::Ipv6(address)) => !is_inner_v6(address),
        }
}

fn is_inner_v4(address: Ipv4Addr) -> bool {
    // The metadata services outside the link-local block.
    let metadata = [[100, 100, 100, 200], [168, 63, 129, 16], [192, 0, 0, 192]];
    address.is_loopback()
        || address.is_link_local()
        || address.octets()[0] == 0
        || metadata.contains(&address.octets())
}

fn is_inner_v6(address: Ipv6Addr) -> bool {
    let parts = address.segments();
    let v4 = |high: u16, low: u16| Ipv4Addr::from(u32::from(high) << 16 | u32::from(low));
    // An address that stands for an IPv4 one: mapped or compatible, NAT64 and 6to4.
    let within = match parts {
        [0, 0, 0, 0, 0, 0 | 0xffff, high, low] | [0x64, 0xff9b, 0, 0, 0, 0, high, low] => {
            Some(v4(high, low))
        }
        [0x2002, high, low, ..] => Some(v4(high, low)),
        _ => None,
    };
    let metadata = [
        [0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x254],
        [0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x23],
        [0xfd20, 0xce, 0, 0, 0, 0, 0, 0x254],
        [0xfd00, 0xc1, 0, 0, 0, 0, 0xa9fe, 0xa9fe],
        [0xfd00, 0xa9fe, 0xa9fe, 0, 0, 0, 0, 1],
    ];
    // `::` and `::1` stand for an IPv4 address of the block 0.
    within.is_some_and(is_inner_v4) || address.is_unicast_link_local() || metadata.contains(&parts)
}

/// Why a clone failed: what to tell, and whether it ran out of time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloneFailure {
    pub words: String,
    pub code: Option<&'static str>,
}

/// The words for a clone of `url` that git gave up, from what it said: one of the ways a sign-in
/// or a connection fails is named with what to do about it. `status` is git's exit status.
pub fn clone_failure(url: &str, said: &str, status: Option<i32>) -> CloneFailure {
    let said = scrubbed(said, url);
    // Only when git says more than that it began is the beginning left in.
    let bare = match said.split_once('\n') {
        Some((first, rest)) if first.starts_with("Cloning into ") => rest.trim().to_owned(),
        _ => said.trim().to_owned(),
    };
    let has = |words: &[&str]| words.iter().any(|word| said.contains(word));
    // The status a server or a proxy answered, as a word of its own: a path can hold the number.
    let refused = said
        .split_whitespace()
        .any(|word| matches!(word.trim_end_matches(['.', ',', ':']), "401" | "403"));
    let host = host(url);
    let server = host.as_deref().unwrap_or("<host>");
    let public = host
        .as_deref()
        .is_some_and(|host| host.eq_ignore_ascii_case("github.com"));
    let advice = if has(&["REMOTE HOST IDENTIFICATION HAS CHANGED"]) {
        format!(
            "SSH host key has changed (server key rotation or possible MITM). Remove the stale \
             known_hosts entry:\n  ssh-keygen -R {server}\nThen connect once manually to verify \
             and accept the new key."
        )
    } else if has(&["Host key verification failed"]) {
        format!(
            "SSH host key is not in your known_hosts file. To add it, connect once manually (this \
             will show the fingerprint for you to verify):\n  ssh -T git@{server}\n\nOr use an \
             HTTPS URL instead (recommended for public repos)."
        )
    } else if has(&[
        "Permission denied (publickey",
        "Could not read from remote repository",
    ]) {
        format!(
            "SSH authentication failed. Please ensure your SSH keys are configured for {}, or use \
             an HTTPS URL instead.",
            if public { "GitHub" } else { server }
        )
    } else if has(&[
        "Authentication failed",
        "could not read Username",
        "could not read Password",
        "unable to get password from user",
        "terminal prompts disabled",
    ]) || refused
    {
        let helper = match public {
            true => "your credential helper is configured (e.g., gh auth login)".to_owned(),
            false => format!(
                "your git credential helper has valid credentials for {server} (e.g., a personal \
                 access token)"
            ),
        };
        format!(
            "HTTPS authentication failed. Please ensure {helper}. Ryuzi runs this clone with \
             terminal prompts and askpass programs turned off and tells credential helpers not to \
             prompt, so git needs a credential it can get without asking you, such as one a \
             credential helper already holds."
        )
    } else if has(&["timed out", "timeout", "Could not resolve host"]) {
        "Network error or timeout while cloning repository. Please check your internet connection \
         and try again."
            .to_owned()
    } else {
        let words = match (bare.is_empty(), status) {
            (false, _) => bare,
            (true, status) => format!(
                "git clone exited with code {} (no stderr output). Run with --debug to see the \
                 full command.",
                status.unwrap_or(1)
            ),
        };
        return failed(words, None);
    };
    failed(
        format!("{advice}\n\nOriginal error: {}", said.trim_end()),
        None,
    )
}

/// The words for a clone of `url` that was ended after `limit`, having said `said`.
pub fn clone_timed_out(url: &str, said: &str, limit: Duration) -> CloneFailure {
    failed(
        format!(
            "Git clone timed out after {}s. The repository may be too large for the current \
             timeout. Set RYUZI_PLUGIN_GIT_TIMEOUT_MS to increase it (e.g., 300000 for 5 \
             minutes).\n\nOriginal error: {}",
            seconds(limit),
            scrubbed(said, url).trim_end()
        ),
        Some("clone_timed_out"),
    )
}

/// The words for a clone where there is no git.
pub fn no_git() -> CloneFailure {
    failed(
        "git is not installed or not on PATH. Install git and try again.".into(),
        Some("git_missing"),
    )
}

pub fn failed(words: String, code: Option<&'static str>) -> CloneFailure {
    CloneFailure {
        words: format!("Failed to clone marketplace repository: {words}"),
        code,
    }
}

/// A time limit in whole seconds, as the progress lines name it.
pub fn seconds(limit: Duration) -> u128 {
    (limit.as_millis() + 500) / 1000
}

/// How long a clone may take, from the value of `RYUZI_PLUGIN_GIT_TIMEOUT_MS`: 120 seconds unless
/// it is a number of milliseconds above 0.
pub fn time_limit(value: Option<&str>) -> Duration {
    let digits = value.map(str::trim).unwrap_or_default();
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    match digits[..end].parse::<u64>() {
        Ok(limit) if limit > 0 => Duration::from_millis(limit),
        _ => Duration::from_secs(120),
    }
}

/// The source `record` of `known_marketplaces.json` as the line about a moved marketplace names
/// it.
pub fn described(record: &Value) -> String {
    let text = |key: &str| record.get(key).and_then(Value::as_str).unwrap_or_default();
    let pinned = match text("ref") {
        "" => String::new(),
        reference => format!("@{reference}"),
    };
    match text("source") {
        "github" => format!("github:{}{pinned}", text("repo")),
        "git" => format!("git:{}{pinned}", masked(text("url"))),
        "url" => masked(text("url")),
        "npm" => format!("npm:{}", text("package")),
        "file" => format!("file:{}", text("path")),
        "directory" => format!("dir:{}", text("path")),
        _ => "unknown source".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the recordings show of an address, and what must not reach git at all.
    #[test]
    fn git_is_given_no_address_that_reads_as_an_option_or_names_another_server() {
        for fine in [
            "https://git.example.test/acme/tools.git",
            "http://person:word@127.0.0.1:8080/acme/tools.git",
            "git@git.example.test:acme/tools.git",
            "git@[2001:db8::1]:repo.git",
            "ssh://git@git.example.test:22/acme/tools.git",
            "https://[2001:db8::1]/repo.git",
            "file:///C:/repos/tools.git",
        ] {
            assert_eq!(refusal(fine), None, "{fine}");
        }
        for wrong in [
            "-u@git.example.test:acme/tools.git",
            "git@-oProxyCommand=x:acme/tools.git",
            "ssh://-oProxyCommand=x/acme/tools.git",
            "ssh://-l@git.example.test/acme/tools.git",
            "--upload-pack=x",
            "ext::sh -c x",
            "git://git.example.test/acme/tools.git",
            "file://server/share/tools.git",
            "file:////server/share/tools.git",
            "https://git.example.test/a\nb.git",
            "https://git.example.test/%00/b.git",
            "https://git.example.test/[x]/b.git",
            "https://git.example.test\\@other/b.git",
            "https://",
        ] {
            assert!(refusal(wrong).is_some(), "{wrong}");
        }
    }

    #[test]
    fn an_address_is_shown_without_what_it_keeps_secret() {
        let secret = "https://person:s3cr3t-word@git.example.test/a/b.git?token=t0ken-word&ref=v1";
        assert_eq!(printed(secret), "https://git.example.test/a/b.git");
        assert_eq!(
            masked(secret),
            "https://git.example.test/a/b.git?***&ref=v1"
        );
        assert_eq!(masked("git@host:a/b.git"), "git@host:a/b.git");
        assert_eq!(masked("person:word@host:a/b.git"), REDACTED);
        assert_eq!(masked("https://example.test"), "https://example.test");
        let said = format!("fatal: cannot read '{secret}': s3cr3t-word, token=t0ken-word&ref=v1");
        let scrubbed = scrubbed(&said, secret);
        assert!(
            !scrubbed.contains("s3cr3t")
                && !scrubbed.contains("t0ken")
                && !scrubbed.contains("person"),
            "{scrubbed}"
        );
        assert!(!refusal("ftp://person:s3cr3t-word@host/x")
            .unwrap()
            .contains("s3cr3t"));
        assert!(!refusal("https://person:s3cr3t-word@host\\x/y")
            .unwrap()
            .contains("s3cr3t"));
    }

    #[test]
    fn a_failed_clone_says_what_to_do() {
        let url = "https://git.example.test/a/b.git";
        let words = |said: &str| clone_failure(url, said, Some(128)).words;
        assert!(words(
            "@ REMOTE HOST IDENTIFICATION HAS CHANGED! @\nHost key verification failed."
        )
        .contains("Remove the stale known_hosts entry:\n  ssh-keygen -R git.example.test\n"));
        assert!(
            words("fatal: could not read Username for 'https://git.example.test': terminal prompts disabled")
                .contains("HTTPS authentication failed. Please ensure your git credential helper has valid credentials for git.example.test")
        );
        assert!(words("fatal: Could not resolve host: git.example.test")
            .contains("Network error or timeout while cloning repository."));
        assert_eq!(
            words("Cloning into 'x'...\nfatal: Remote branch nope not found in upstream origin\n"),
            "Failed to clone marketplace repository: fatal: Remote branch nope not found in \
             upstream origin"
        );
        // A status is only one where git says the server answered it, not in a name.
        assert!(
            words("fatal: The requested URL returned error: 403").contains("HTTPS authentication")
        );
        assert!(words("fatal: CONNECT tunnel failed, response 403")
            .contains("HTTPS authentication failed."));
        assert_eq!(
            words(
                "Cloning into 'x'...
fatal: 'D:/run-4032/a.git' is no repository
"
            ),
            "Failed to clone marketplace repository: fatal: 'D:/run-4032/a.git' is no repository"
        );
        assert_eq!(
            words(""),
            "Failed to clone marketplace repository: git clone exited with code 128 (no stderr \
             output). Run with --debug to see the full command."
        );
    }

    /// What the recording cannot show without asking a name server.
    #[test]
    fn a_redirect_leads_to_the_same_server_or_over_https_to_one_outside() {
        let may = |first: &str, next: &str| {
            let read = |url: &str| Url::parse(url).unwrap();
            may_lead_to(&read(first), &read(next))
        };
        for next in ["http://127.0.0.1:80/b", "http://person@127.0.0.1/b"] {
            assert!(may("http://127.0.0.1/a", next), "{next}");
        }
        for next in [
            "https://market.example.test/m.json",
            "https://10.0.0.7/m.json",
            "https://[2001:db8::1]/m.json",
            "https://[::ffff:203.0.113.7]/m.json",
            "https://metadata.example.test/m.json",
        ] {
            assert!(may("https://example.test/a", next), "{next}");
        }
        for next in [
            "http://market.example.test/m.json",
            "http://example.test/a",
            "https://LOCALHOST/",
            "https://a.localhost./",
            "https://localhost.localdomain/",
            "https://127.1/",
            "https://2130706433/",
            "https://0.0.0.0/",
            "https://169.254.169.254/",
            "https://100.100.100.200/",
            "https://168.63.129.16/",
            "https://metadata.google.internal/",
            "https://instance-data.eu-west-1.compute.internal/",
            "https://[::1]/",
            "https://[::]/",
            "https://[fe80::1]/",
            "https://[fd00:ec2::254]/",
            "https://[::ffff:127.0.0.1]/",
            "https://[64:ff9b::a9fe:a9fe]/",
            "https://[2002:7f00:1::]/",
            "file:///C:/none/m.json",
        ] {
            assert!(!may("https://example.test/a", next), "{next}");
        }
    }

    #[test]
    fn the_time_limit_is_a_number_of_milliseconds_or_two_minutes() {
        assert_eq!(time_limit(None), Duration::from_secs(120));
        assert_eq!(time_limit(Some("0")), Duration::from_secs(120));
        assert_eq!(time_limit(Some("soon")), Duration::from_secs(120));
        assert_eq!(seconds(time_limit(Some("61499"))), 61);
        assert_eq!(seconds(time_limit(Some("61500"))), 62);
    }
}
