//! The root options the comparator accepts but leaves out of help
//! (`fixtures/cli/hidden-options.json`), and the checks of the 11 among them that name a hosted
//! service, with ADR 0022's wording. A use that passes those checks would need the hosted service,
//! which Ryuzi does not have, so it is reported unavailable.

use super::{help, Invocation, TeammateOptions, UsageError};
use crate::domain::proactivity::{self, Level};
use crate::domain::teammate;

/// Each hidden option's signature, as its missing-value diagnostic quotes it.
const SIGNATURES: [&str; 76] = [
    "-d2e, --debug-to-stderr",
    "--init",
    "--init-only",
    "--maintenance",
    "--session-mirror",
    "--await-claim",
    "--await-initialize",
    "--thinking <mode>",
    "--thinking-display <display>",
    "--max-thinking-tokens <tokens>",
    "--max-turns <turns>",
    "--task-budget <tokens>",
    "--enable-auth-status",
    "--permission-prompt-tool <tool>",
    "--system-prompt-file <file>",
    "--append-system-prompt-file <file>",
    "--append-subagent-system-prompt <prompt>",
    "--append-subagent-system-prompt-file <file>",
    "--plan-mode-instructions <instructions>",
    "--inherit-permission-mode <mode>",
    "--launch-model-request <request>",
    "--watch-artifact <artifact>",
    "--watch-artifact-no-autoreact <artifact>",
    "--prefill <text>",
    "--deep-link-origin",
    "--deep-link-repo <slug>",
    "--deep-link-last-fetch <ms>",
    "--prefill-b64 <b64>",
    "--deep-link-cwd-b64 <b64>",
    "--resume-session-at <message id>",
    "--resume-drops-turn <message id>",
    "--reply-on-resume",
    "--rewind-files <user-message-id>",
    "--include-unsupported-models",
    "--fast-mode <on|off>",
    "--workload <tag>",
    "--client-data-url <url>",
    "--allow-other-models",
    "--managed-settings <json>",
    "--managed-settings-in-initialize",
    "--host-auth-is-org-sign-in",
    "--project-config-root <dir>",
    "--ignore-persisted-trust",
    "--plugin-dir-no-mcp <path>",
    "--advisor <model>",
    "--enable-auto-mode",
    "--proactivity <level>",
    "--agents-view-if-allowed",
    "--messaging-socket-path <path>",
    "--channels <servers...>",
    "--dangerously-load-development-channels <servers...>",
    "--agent-id <id>",
    "--agent-name <name>",
    "--team-name <name>",
    "--agent-color <color>",
    "--plan-mode-required",
    "--parent-session-id <id>",
    "--lead-verify-key <time.key>",
    "--teammate-mode <mode>",
    "--agent-type <type>",
    "--sdk-url <url>",
    "--runner-declares <names>",
    "--hold-repository-while-parked",
    "--tree-ready-file <file>",
    "--session-began-as-copy <value>",
    "--initialize-fields <names>",
    "--instruction-dirs <json>",
    "--forward-home-settings <true|false>",
    "--remote [description|session_id|url]",
    "--attach-serve <session_id>",
    "--pool <pool_id>",
    "--correlation-id <id>",
    "--metadata <key=value>",
    "--ref <ref>",
    "--on-branch <branch>",
    "--rc [name]",
];

/// Words that name, or may name, a command of the root: those root help lists, `help`, and every
/// name the comparator's bundle registers as a command at any level (static reading). An operand
/// spelled like one may hand the rest of the line to that command's own parser.
const COMMAND_WORDS: &[&str] = &[
    "accept-program",
    "add",
    "add-json",
    "agents",
    "attach",
    "auth",
    "auto-mode",
    "clear",
    "code-review",
    "combo",
    "config",
    "configure",
    "critique",
    "defaults",
    "design-login",
    "details",
    "disable",
    "doctor",
    "edit-chrome-settings",
    "edit-hook",
    "edit-memory-settings",
    "edit-permission-rules",
    "edit-sandbox-settings",
    "edit-skill-overrides",
    "enable",
    "eval",
    "export",
    "find",
    "gateway",
    "get",
    "help",
    "import",
    "import-conversations",
    "init",
    "install",
    "kill",
    "label",
    "list",
    "login",
    "logout",
    "logs",
    "marketplace",
    "mcp",
    "plugin",
    "plugins",
    "project",
    "prune",
    "purge",
    "rc",
    "remote-control",
    "remote-control-only-plugins",
    "remove",
    "reset",
    "reset-project-choices",
    "respawn",
    "restore-set-aside",
    "rm",
    "run",
    "sandbox",
    "serve",
    "setup",
    "setup-token",
    "show",
    "status",
    "stop",
    "tag",
    "test",
    "ultrareview",
    "uninstall",
    "update",
    "upgrade",
    "usage",
    "validate",
    "workspace-trust",
    "worktree-hook",
    "xaa",
];

/// `--remote` alone with stdout not on a terminal (reported as `--cloud`).
pub(super) const CLOUD_NEEDS_TERMINAL: &str = "Error: --cloud requires an interactive terminal.\nNon-interactive runs (piped stdout, --init-only, --sdk-url) run locally and would silently ignore --cloud. Drop --cloud, or run in an interactive terminal.";
/// `--rc` alone with stdout not on a terminal, in a Workspace no trust record trusts.
pub(super) const REMOTE_CONTROL_UNTRUSTED: &str = "--rc starts an interactive session. It stopped here because output isn't going to a terminal and this folder isn't trusted, so no prompt could ask you to trust it. Nothing from this folder ran.\nTo use Remote Control, run this or `ryuzi remote-control` at a terminal and accept the trust prompt. Or, if you trust this folder, add -p and a prompt: -p runs this folder's hooks and settings.";
/// `--pool` with a self-hosted environment ID, stdout not on a terminal, and no prompt.
pub(super) const ENVIRONMENT_NEEDS_PROMPT: &str = "Error: non-interactive --environment requires a prompt (positional or stdin). Run from a TTY for an interactive cloud session.";
/// `--attach-serve` with a session ID, outside the serve-only headless launch.
const ATTACH_SERVE_ONLY: &str = "Error: --attach-serve requires the serve-only headless launch (non-interactive, --input-format stream-json and --output-format stream-json) and an enabled headless cloud client; it never falls back to a plain attach";
/// The status of the `--attach-serve` launch check.
const ATTACH_SERVE_ONLY_STATUS: u8 = 85;
/// `--forward-home-settings` with one of its choices, without a cloud session or environment.
const FORWARD_HOME_SETTINGS: &str = "Error: --forward-home-settings says whether this machine's settings go into a cloud session; pass --cloud (a new session, or one to attach to) or --environment";
/// The values `--forward-home-settings` accepts.
const FORWARD_HOME_SETTINGS_CHOICES: &[&str] = &["true", "false", "1", "0"];
/// `--client-data-url` with a value that is not the address it must be.
const CLIENT_DATA_URL: &str = "Error: --client-data-url: the URL must be the hosted configuration address you were given, exactly as given. Ryuzi does not start without the configuration it was given; to start without it, remove the flag, or remove RYUZI_CLIENT_DATA_URL from your environment or settings.";
/// The prefix of a self-hosted environment ID.
const ENVIRONMENT_PREFIX: &str = "ccpool_";

/// The signature of the hidden option `spelling` names, such as `--max-turns <turns>` for
/// `--max-turns`.
pub(super) fn signature(spelling: &str) -> Option<&'static str> {
    SIGNATURES
        .into_iter()
        .find(|signature| help::names(signature).any(|name| name == spelling))
}

/// Whether `word` names, or may name, a command.
pub(super) fn may_name_command(word: &str) -> bool {
    COMMAND_WORDS.contains(&word)
}

/// The line `Error: <option> is not available in Ryuzi.` that a hosted-service use earns.
pub(super) fn unavailable(option: &str) -> String {
    format!("Error: {option} is not available in Ryuzi.")
}

/// The words of a launch without its `--prefill <text>` and `--prefill-b64 <b64>` options, and the
/// text of the last `--prefill`, when the launch has either option with a value and does not start
/// with a command word. `--prefill-b64` is decoded only with `--deep-link-origin`
/// (f13-host-handoff R7), so here its value is taken out unused. An empty text fills nothing.
pub(super) fn prefill<'a>(args: &[&'a str]) -> Option<(Vec<&'a str>, Option<String>)> {
    if args.first().is_some_and(|word| may_name_command(word)) {
        return None;
    }
    let mut rest = Vec::with_capacity(args.len());
    let mut text = None;
    let mut found = false;
    let mut words = args.iter().copied();
    while let Some(word) = words.next() {
        match word {
            "--" => {
                rest.push(word);
                rest.extend(words.by_ref());
            }
            "--prefill" | "--prefill-b64" => {
                let value = words.next()?;
                found = true;
                if word == "--prefill" {
                    text = Some(value)
                        .filter(|value| !value.is_empty())
                        .map(str::to_owned);
                }
            }
            _ => rest.push(word),
        }
    }
    found.then_some((rest, text))
}

/// The words of a launch without its `--messaging-socket-path <path>` options, and the path of
/// the last, when the launch has one with a value and does not start with a command word. The
/// value is taken whatever it looks like, as the reference's parser takes a required value.
pub(super) fn messaging<'a>(args: &[&'a str]) -> Option<(Vec<&'a str>, String)> {
    const OPTION: &str = "--messaging-socket-path";
    if args.first().is_some_and(|word| may_name_command(word)) {
        return None;
    }
    let mut rest = Vec::with_capacity(args.len());
    let mut path = None;
    let mut words = args.iter().copied();
    while let Some(word) = words.next() {
        match word {
            "--" => {
                rest.push(word);
                rest.extend(words.by_ref());
            }
            "--prefill" | "--prefill-b64" => {
                rest.push(word);
                rest.push(words.next()?);
            }
            OPTION => path = Some(words.next()?.to_owned()),
            _ => match word
                .strip_prefix(OPTION)
                .and_then(|rest| rest.strip_prefix('='))
            {
                Some(value) => path = Some(value.to_owned()),
                None => rest.push(word),
            },
        }
    }
    path.map(|path| (rest, path))
}

/// The teammate options, each with one value.
pub(super) const TEAMMATE_OPTIONS: [&str; 7] = [
    "--teammate-mode",
    "--agent-id",
    "--agent-name",
    "--team-name",
    "--agent-color",
    "--agent-type",
    "--lead-verify-key",
];

/// The words of a launch without the teammate options, and what they give, when the launch has
/// one and does not start with a command word. Each value is taken whatever it looks like, as the
/// reference's parser takes a required value, and every `--teammate-mode` is checked, also with
/// agent teams off (fixtures/background/teammate-mode-print.json), unless the version, which is
/// told as soon as its option is read, comes before the bad one. An operand after a value stays
/// one: where an option before it could take it too, a second print flag, which changes nothing,
/// stands between them. A shell launch has no such word, and is parsed as it is.
pub(super) fn teammate<'a>(
    args: &[&'a str],
) -> Result<Option<(Vec<&'a str>, TeammateOptions)>, UsageError> {
    if args.first().is_some_and(|word| may_name_command(word)) {
        return Ok(None);
    }
    let mut rest = Vec::with_capacity(args.len());
    let mut options = TeammateOptions::default();
    let mut found = false;
    let (mut print, mut apart) = (false, false);
    let mut words = args.iter().copied().peekable();
    let error = loop {
        let Some(word) = words.next() else {
            return Ok((found && (print || !apart)).then_some((rest, options)));
        };
        let (name, joined) = match word.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (word, None),
        };
        let slot = match name {
            "--teammate-mode" => None,
            "--agent-id" => Some(&mut options.agent_id),
            "--agent-name" => Some(&mut options.agent_name),
            "--team-name" => Some(&mut options.team_name),
            "--agent-color" => Some(&mut options.color),
            "--agent-type" => Some(&mut options.agent_type),
            // Taken, and kept nowhere.
            "--lead-verify-key" => Some(&mut None),
            _ => {
                rest.push(word);
                match word {
                    "--" => rest.extend(words.by_ref()),
                    "-p" | "--print" => print = true,
                    // The parser takes the next word as its value whatever it reads like.
                    _ if needs_value(word) => rest.extend(words.next()),
                    _ => {}
                }
                continue;
            }
        };
        found = true;
        let option = signature(name).unwrap_or_default();
        let Some(value) = joined.or_else(|| words.next()) else {
            break UsageError::MissingValue(option);
        };
        match (slot, teammate::Mode::parse(value)) {
            (Some(slot), _) => *slot = Some(value.to_owned()),
            (None, Some(mode)) => options.mode = Some(mode),
            (None, None) => {
                break UsageError::InvalidChoice {
                    option,
                    value: value.to_owned(),
                    choices: &teammate::Mode::NAMES,
                }
            }
        }
        if !rest.is_empty() && words.peek().is_some_and(|next| !next.starts_with('-')) {
            rest.push("-p");
            apart = true;
        }
    };
    match super::parses_version(&rest) {
        true => Ok(Some((rest, options))),
        false => Err(error),
    }
}

/// The option that says how much the Session acts alone.
pub(super) const PROACTIVITY: &str = "--proactivity";

/// The words of a launch without its `--proactivity <level>` options, and the level of the last,
/// when the launch has one and does not start with a command word. Every value is checked, unless
/// the version is told before the bad one (fixtures/background/proactivity-print.json, bogus). An
/// operand after a value stays one, as for [`teammate`].
pub(super) fn proactivity<'a>(
    args: &[&'a str],
) -> Result<Option<(Vec<&'a str>, Level)>, UsageError> {
    const OPTION: &str = PROACTIVITY;
    if args.first().is_some_and(|word| may_name_command(word)) {
        return Ok(None);
    }
    let signature = signature(OPTION).unwrap_or_default();
    let mut rest = Vec::with_capacity(args.len());
    let mut level = None;
    let (mut print, mut apart) = (false, false);
    let mut words = args.iter().copied().peekable();
    let error = loop {
        let Some(word) = words.next() else {
            return Ok(level.filter(|_| print || !apart).map(|level| (rest, level)));
        };
        let joined = word
            .strip_prefix(OPTION)
            .and_then(|rest| rest.strip_prefix('='));
        if word != OPTION && joined.is_none() {
            rest.push(word);
            match word {
                "--" => rest.extend(words.by_ref()),
                "-p" | "--print" => print = true,
                _ if needs_value(word) => rest.extend(words.next()),
                _ => {}
            }
            continue;
        }
        let Some(value) = joined.or_else(|| words.next()) else {
            break UsageError::MissingValue(signature);
        };
        match Level::parse(value) {
            Some(parsed) => level = Some(parsed),
            None => {
                break UsageError::InvalidChoice {
                    option: signature,
                    value: value.to_owned(),
                    choices: &proactivity::NAMES,
                }
            }
        }
        if !rest.is_empty() && words.peek().is_some_and(|next| !next.starts_with('-')) {
            rest.push("-p");
            apart = true;
        }
    };
    match super::parses_version(&rest) {
        true => Ok(level.map(|level| (rest, level))),
        false => Err(error),
    }
}

/// Whether the option `word` takes the word after it as its value whatever that reads like, as
/// the reference's parser does for each option with a required value (chunk-ht86dyvc.js,
/// `parseOptions`).
pub(super) fn needs_value(word: &str) -> bool {
    signature(word)
        .or_else(|| help::term(word))
        .is_some_and(|term| term.contains(" <"))
}

/// Classifies the hidden option `option`, whose signature is `signature`, and the arguments
/// after it. Only the shapes the hidden-option fixture and this cycle's differential measured are
/// answered; every other use is not implemented yet.
pub(super) fn parse(
    option: &str,
    signature: &'static str,
    rest: &[&str],
) -> Result<Invocation, UsageError> {
    match (option, rest) {
        (_, []) if signature.contains(" <") => Err(UsageError::MissingValue(signature)),
        ("--remote", []) => Ok(Invocation::Cloud),
        ("--rc", []) => Ok(Invocation::RemoteControl),
        ("--pool", [value]) if plain(value) => Ok(pool(value, None)),
        ("--pool", [value, prompt]) if plain(value) && !prompt.starts_with('-') => {
            Ok(pool(value, Some(prompt)))
        }
        (_, [value]) if plain(value) => check(option, signature, value),
        _ => Ok(Invocation::Unsupported),
    }
}

/// A value the checks below are cleared for: printable ASCII without spaces, quotes or
/// backslashes, at most 100 characters and not starting with `-`, which the comparator's messages
/// quote unchanged.
fn plain(value: &str) -> bool {
    (1..=100).contains(&value.len())
        && !value.starts_with('-')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b'"' && byte != b'\\')
}

/// `--pool` with `value`: a self-hosted environment ID is checked for a prompt once stdin is
/// known; any other value is not one.
fn pool(value: &str, prompt: Option<&str>) -> Invocation {
    match value.starts_with(ENVIRONMENT_PREFIX) {
        true => Invocation::Environment {
            prompt: prompt.map(str::to_owned),
        },
        false => refused(format!(
            "Error: --environment expects a self-hosted environment id (hosted environment ID), got \"{value}\""
        )),
    }
}

/// The check of a hosted-service option with one plain value.
fn check(option: &str, signature: &'static str, value: &str) -> Result<Invocation, UsageError> {
    Ok(match option {
        "--attach-serve" if value.contains('/') => Invocation::Unsupported,
        "--attach-serve" if is_session_id(value) => Invocation::Refused {
            message: ATTACH_SERVE_ONLY.to_owned(),
            status: ATTACH_SERVE_ONLY_STATUS,
            set_up: false,
        },
        "--attach-serve" => refused(format!(
            "Error: --attach-serve expects a session id (hosted session ID), got \"{value}\""
        )),
        "--correlation-id" | "--metadata" => refused(format!("Error: {option} requires --environment")),
        "--ref" => refused(
            "Error: --ref sets the base branch for a cloud session; pass --cloud or --environment"
                .to_owned(),
        ),
        "--on-branch" => refused(
            "Error: --on-branch resumes work on a branch in a cloud session; pass --cloud or --environment"
                .to_owned(),
        ),
        "--forward-home-settings" if FORWARD_HOME_SETTINGS_CHOICES.contains(&value) => {
            refused(FORWARD_HOME_SETTINGS.to_owned())
        }
        "--forward-home-settings" => {
            return Err(UsageError::InvalidChoice {
                option: signature,
                value: value.to_owned(),
                choices: FORWARD_HOME_SETTINGS_CHOICES,
            })
        }
        "--sdk-url" => sdk_urls(&[value]),
        "--client-data-url" if !starts_with_ignoring_case(value, "https:") => Invocation::Refused {
            message: CLIENT_DATA_URL.to_owned(),
            status: 1,
            set_up: true,
        },
        _ => Invocation::Unsupported,
    })
}

/// The check of every `--sdk-url` value of a launch, in the order given: two different values are
/// refused as conflicting before any value is checked; otherwise the value is checked
/// (fixtures/cli/sdk-url-refusals.json, fixtures/cli/sdk-url-duplicates.json). Only plain values
/// are cleared, and a value the check passes is not implemented yet.
pub(super) fn sdk_urls(values: &[&str]) -> Invocation {
    let [first, rest @ ..] = values else {
        return Invocation::Unsupported;
    };
    if !values.iter().all(|value| plain(value)) {
        return Invocation::Unsupported;
    }
    let reason = match rest.iter().any(|value| value != first) {
        true => Some("conflicting --sdk-url occurrences".to_owned()),
        false => sdk_url_rejection(first),
    };
    match reason {
        Some(reason) => refused(format!(
            "Error: --sdk-url rejected: {reason}. This flag is reserved for Remote Control worker processes connecting to the hosted backend."
        )),
        None => Invocation::Unsupported,
    }
}

/// A check's message on stderr and status 1, before start-up sets anything up.
fn refused(message: String) -> Invocation {
    Invocation::Refused {
        message,
        status: 1,
        set_up: false,
    }
}

/// A session ID: `session_` or `cse_`, then letters, digits and underscores.
fn is_session_id(value: &str) -> bool {
    let id = value
        .strip_prefix("session_")
        .or_else(|| value.strip_prefix("cse_"));
    id.is_some_and(|id| {
        !id.is_empty()
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    })
}

/// Why `--sdk-url` rejects `value`, for the values this cycle clears: a bare word, which is not
/// a URL; a scheme without `//` that is not one of the web's special schemes; and an http, https,
/// ws or wss URL whose host is `localhost` or a dotted IPv4 address, which is not an approved
/// endpoint. `None` for any other value.
fn sdk_url_rejection(value: &str) -> Option<String> {
    let word = |text: &str| {
        !text.is_empty()
            && text
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    };
    if word(value) {
        return Some(format!("could not parse \"{value}\" as a URL"));
    }
    if let Some((scheme, rest)) = value.split_once("://") {
        if !matches!(scheme, "http" | "https" | "ws" | "wss") {
            return None;
        }
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let (host, port) = authority.split_once(':').unwrap_or((authority, "1"));
        let port_ok = !port.is_empty()
            && port.bytes().all(|byte| byte.is_ascii_digit())
            && port.parse::<u32>().is_ok_and(|port| port <= 65535);
        return (port_ok && (host == "localhost" || is_dotted_ipv4(host)))
            .then(|| format!("host \"{host}\" is not an approved hosted endpoint"));
    }
    let (scheme, rest) = value.split_once(':')?;
    let scheme_ok = scheme.starts_with(|first: char| first.is_ascii_lowercase())
        && scheme.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'+' | b'.' | b'-')
        })
        && !matches!(scheme, "http" | "https" | "ws" | "wss" | "ftp" | "file");
    (scheme_ok && word(rest)).then(|| format!("\"{value}\" must begin with https:// or wss://"))
}

/// Four decimal octets from 0 to 255 without leading zeros, as a URL keeps an IPv4 host.
fn is_dotted_ipv4(host: &str) -> bool {
    let octets: Vec<&str> = host.split('.').collect();
    octets.len() == 4
        && octets.iter().all(|octet| {
            (1..=3).contains(&octet.len())
                && octet.bytes().all(|byte| byte.is_ascii_digit())
                && !(octet.len() > 1 && octet.starts_with('0'))
                && octet.parse::<u16>().is_ok_and(|value| value <= 255)
        })
}

fn starts_with_ignoring_case(value: &str, prefix: &str) -> bool {
    value
        .get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_signature_has_one_long_name_and_no_listed_name() {
        for signature in SIGNATURES {
            let long: Vec<_> = help::names(signature)
                .filter(|name| name.starts_with("--"))
                .collect();
            assert_eq!(long.len(), 1, "{signature}");
            assert!(
                help::names(signature).all(|name| !help::lists_option(name)),
                "{signature}"
            );
        }
        let required = SIGNATURES.iter().filter(|s| s.contains(" <")).count();
        assert_eq!(required, 55);
    }

    #[test]
    fn sdk_url_rejections() {
        let host = |host: &str| {
            Some(format!(
                "host \"{host}\" is not an approved hosted endpoint"
            ))
        };
        assert_eq!(sdk_url_rejection("ws://127.0.0.1:9/sdk"), host("127.0.0.1"));
        assert_eq!(sdk_url_rejection("wss://localhost:1/x"), host("localhost"));
        assert_eq!(sdk_url_rejection("http://10.0.0.1"), host("10.0.0.1"));
        assert_eq!(
            sdk_url_rejection("x"),
            Some("could not parse \"x\" as a URL".to_owned())
        );
        assert_eq!(
            sdk_url_rejection("mailto:x"),
            Some("\"mailto:x\" must begin with https:// or wss://".to_owned())
        );
        for pinned in [
            "wss://example.com/x",
            "ws://127.1/x",
            "ws://010.0.0.1/x",
            "ws://127.0.0.1:99999/x",
            "ws://user@127.0.0.1/x",
            "http:x",
            "ftp://127.0.0.1/x",
            "a/b",
        ] {
            assert_eq!(sdk_url_rejection(pinned), None, "{pinned}");
        }
    }

    #[test]
    fn session_ids() {
        assert!(is_session_id("cse_abc"));
        assert!(is_session_id("session_A_1"));
        assert!(!is_session_id("cse_"));
        assert!(!is_session_id("x"));
        assert!(!is_session_id("cse_a-b"));
    }
}
