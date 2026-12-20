//! `auth status` and `auth logout` with piped EOF in fresh directories (seam S1), after
//! fixtures/access/auth-status-no-key.json, auth-status-env-key.json, auth-status-text.json and
//! auth-logout-no-credential.json. Ryuzi reports access per Provider of the build, Anthropic then
//! OpenAI (ADR 0001, ADR 0014): the comparator's single account becomes one entry per Provider,
//! its account-type fields (`apiProvider`, `consoleProfileSignInOffered`, `projectsDirectory`)
//! are left out, and the text form has no proxy line, since Ryuzi's client uses no proxy. Each
//! Provider's environment key is reported as the comparator reports its own. A bare `auth logout`
//! disconnects the active Provider only (ADR 0035). Neither command writes a file or sends a
//! request (ADR 0021).

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::{Output, Stdio};

use common::{FreshDirs, OBSERVED};

const KEY: &str = "sk-ant-api03-p07-dummy-key-0000-NOT-REAL-abcdefghijklmnop0123456789";
const OPENAI_KEY: &str = "sk-p09-openai-cli-key-NOT-REAL-0123456789abcdefghij";

/// Runs the packaged binary with `args` and `extra` variables in fresh directories, and checks
/// that none of them gained an entry.
fn run(args: &[&str], extra: &[(&str, &str)]) -> (Output, String) {
    let dirs = FreshDirs::new();
    let data = dirs.dir("home").join(".ryuzi");
    let output = dirs
        .command(args)
        .envs(extra.iter().copied())
        .stdin(Stdio::piped())
        .output()
        .expect("launch the packaged binary with piped EOF");
    dirs.assert_untouched();
    let data = data.to_string_lossy().replace('\\', "\\\\");
    (output, data)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// One Provider's entry in `auth status`'s JSON, indented as it is inside `providers`: logged in
/// with an API key from `source`, or logged out.
fn entry(id: &str, name: &str, source: Option<&str>) -> String {
    let (logged_in, method) = match source {
        Some(_) => ("true", "api_key"),
        None => ("false", "none"),
    };
    let source = source
        .map(|source| format!(",\n      \"apiKeySource\": \"{source}\""))
        .unwrap_or_default();
    format!(
        "    {{\n      \"id\": \"{id}\",\n      \"name\": \"{name}\",\n      \"loggedIn\": \
         {logged_in},\n      \"authMethod\": \"{method}\",\n      \"loginExpiresAt\": \
         null{source}\n    }}"
    )
}

/// `auth status`'s JSON with the data directory `data` and the Providers' `entries` in order.
fn status(logged_in: bool, data: &str, entries: &[String]) -> String {
    format!(
        "{{\n  \"loggedIn\": {logged_in},\n  \"analyticsDisabled\": true,\n  \"configDirectory\": \
         \"{data}\",\n  \"providers\": [\n{}\n  ]\n}}\n",
        entries.join(",\n")
    )
}

#[test]
fn auth_status_without_a_credential_reports_each_provider_logged_out() {
    let (output, data) = run(&["auth", "status"], &[]);
    let expected = status(
        false,
        &data,
        &[
            entry("anthropic", "Anthropic", None),
            entry("openai", "OpenAI", None),
            entry("antigravity", "Antigravity", None),
            entry("opencode-go", "OpenCode Go", None),
        ],
    );
    assert_eq!(text(&output.stdout), expected);
    assert_eq!(text(&output.stderr), "");
    assert_eq!(output.status.code(), Some(1));
    // `--json` asks for the same form; each run has its own directories.
    let (json, other) = run(&["auth", "status", "--json"], &[]);
    assert_eq!(text(&json.stdout), expected.replace(&data, &other));
}

#[test]
fn auth_status_with_an_environment_key_names_its_source_and_never_the_key() {
    let (output, data) = run(&["auth", "status"], &[("ANTHROPIC_API_KEY", KEY)]);
    let expected = status(
        true,
        &data,
        &[
            entry("anthropic", "Anthropic", Some("ANTHROPIC_API_KEY")),
            entry("openai", "OpenAI", None),
            entry("antigravity", "Antigravity", None),
            entry("opencode-go", "OpenCode Go", None),
        ],
    );
    assert_eq!(text(&output.stdout), expected);
    assert_eq!(text(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
}

/// The OpenAI Provider's key from `OPENAI_API_KEY` (ADR 0004) gives it access, as print mode uses
/// it: `auth status` names the variable, never the key, and exits 0 with no other Provider
/// logged in. With both keys, both Providers are logged in.
#[test]
fn auth_status_reports_the_openai_providers_environment_key() {
    let (output, data) = run(&["auth", "status"], &[("OPENAI_API_KEY", OPENAI_KEY)]);
    let expected = status(
        true,
        &data,
        &[
            entry("anthropic", "Anthropic", None),
            entry("openai", "OpenAI", Some("OPENAI_API_KEY")),
            entry("antigravity", "Antigravity", None),
            entry("opencode-go", "OpenCode Go", None),
        ],
    );
    assert_eq!(text(&output.stdout), expected);
    assert!(!text(&output.stdout).contains(OPENAI_KEY));
    assert_eq!(text(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));

    let both = [("ANTHROPIC_API_KEY", KEY), ("OPENAI_API_KEY", OPENAI_KEY)];
    let (output, data) = run(&["auth", "status"], &both);
    let expected = status(
        true,
        &data,
        &[
            entry("anthropic", "Anthropic", Some("ANTHROPIC_API_KEY")),
            entry("openai", "OpenAI", Some("OPENAI_API_KEY")),
            entry("antigravity", "Antigravity", None),
            entry("opencode-go", "OpenCode Go", None),
        ],
    );
    assert_eq!(text(&output.stdout), expected);
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn go_key_requires_ryuzi_access_even_with_environment_and_foreign_profile() {
    let output = run_seeded(
        &["auth", "status"],
        &[
            ("OPENCODE_API_KEY", "test-go-key-environment"),
            ("RYUZI_LIVE_OPENCODE_GO_KEY", "test-go-key-live-only"),
        ],
        |_| {
            vec![(
                "home/.local/share/opencode/auth.json",
                r#"{"opencode-go":{"type":"api","key":"test-go-key-foreign"}}"#.into(),
            )]
        },
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stderr.is_empty());
    let status = text(&output.stdout);
    assert!(status.contains(&entry("opencode-go", "OpenCode Go", None)));
    assert!(!status.contains("test-go-key"));
}

#[cfg(windows)]
#[test]
fn go_key_account_commands_reopen_only_the_saved_label() {
    use std::io::Write;
    let dirs = FreshDirs::new();
    let mut setup = dirs
        .command(&["auth", "setup"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    setup
        .stdin
        .take()
        .unwrap()
        .write_all(b"opencode-go\nwork\ntest-go-key-for-work\n")
        .unwrap();
    let saved = setup.wait_with_output().unwrap();
    assert!(saved.status.success());
    assert!(saved.stderr.is_empty());
    let listed = dirs
        .command(&["auth", "accounts", "opencode-go"])
        .output()
        .unwrap();
    assert!(listed.status.success());
    assert_eq!(listed.stdout, saved.stdout);
    assert!(text(&listed.stdout).starts_with("* work  opencode-go  api_key  "));
    assert!(!text(&listed.stdout).contains("test-go-key"));
}

#[test]
fn auth_status_as_text() {
    let (output, _) = run(&["auth", "status", "--text"], &[]);
    assert_eq!(
        text(&output.stdout),
        "Not logged in. Run /login in ryuzi to authenticate.\n"
    );
    assert_eq!(text(&output.stderr), "");
    assert_eq!(output.status.code(), Some(1));
    let (output, _) = run(&["auth", "status", "--text"], &[("ANTHROPIC_API_KEY", KEY)]);
    assert_eq!(
        text(&output.stdout),
        "Anthropic API key: ANTHROPIC_API_KEY\n"
    );
    assert_eq!(text(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
    let (output, _) = run(
        &["auth", "status", "--text"],
        &[("OPENAI_API_KEY", OPENAI_KEY)],
    );
    assert_eq!(text(&output.stdout), "OpenAI API key: OPENAI_API_KEY\n");
    assert_eq!(text(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
    let (output, _) = run(
        &["auth", "status", "--text"],
        &[("ANTHROPIC_API_KEY", KEY), ("OPENAI_API_KEY", OPENAI_KEY)],
    );
    assert_eq!(
        text(&output.stdout),
        "Anthropic API key: ANTHROPIC_API_KEY\nOpenAI API key: OPENAI_API_KEY\n"
    );
    assert_eq!(output.status.code(), Some(0));
}

const ANTHROPIC_LINE: &str = "Successfully logged out from your Anthropic account.\n";
const OPENAI_LINE: &str = "Successfully logged out from your OpenAI account.\n";
const ANTHROPIC_JSON: &str =
    "{\"message\":\"Successfully logged out from your Anthropic account.\"}\n";
const OPENAI_JSON: &str = "{\"message\":\"Successfully logged out from your OpenAI account.\"}\n";
/// Both Providers' environment keys: both connected.
const BOTH_KEYS: [(&str, &str); 2] = [("ANTHROPIC_API_KEY", KEY), ("OPENAI_API_KEY", OPENAI_KEY)];

/// Runs the packaged binary with `args` and `extra` variables in fresh directories, after `seed`
/// has written its files there (each a path under an observed directory, such as
/// `home/.ryuzi.json`, and its text), and checks that the observed directories still hold exactly
/// those files, unchanged.
fn run_seeded(
    args: &[&str],
    extra: &[(&str, &str)],
    seed: impl Fn(&FreshDirs) -> Vec<(&'static str, String)>,
) -> Output {
    let dirs = FreshDirs::new();
    let files: Vec<(PathBuf, String)> = seed(&dirs)
        .into_iter()
        .map(|(path, text)| {
            let (dir, relative) = path.split_once('/').unwrap();
            (dirs.dir(dir).join(relative), text)
        })
        .collect();
    for (file, text) in &files {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    let entries = || OBSERVED.map(|name| dirs.entries(name));
    let before = entries();
    let output = dirs
        .command(args)
        .envs(extra.iter().copied())
        .stdin(Stdio::piped())
        .output()
        .expect("launch the packaged binary with piped EOF");
    assert_eq!(entries(), before);
    for (file, text) in &files {
        assert_eq!(&fs::read_to_string(file).unwrap(), text, "{file:?} changed");
    }
    output
}

/// The fixture's seeded profile in Ryuzi's layout (ADR 0004): a global state file with
/// onboarding completed, the dummy key's last 20 characters approved and the workspace trusted,
/// and a user settings file with CRLF line endings that sets no Model.
fn seeded_profile(dirs: &FreshDirs) -> Vec<(&'static str, String)> {
    let tail = &KEY[KEY.len() - 20..];
    let workspace = dirs.workspace.to_string_lossy().replace('\\', "/");
    let state = format!(
        "{{\n  \"hasCompletedOnboarding\": true,\n  \"customApiKeyResponses\": {{\n    \
         \"approved\": [\n      \"{tail}\"\n    ],\n    \"rejected\": []\n  }},\n  \"projects\": \
         {{\n    \"{workspace}\": {{\n      \"hasTrustDialogAccepted\": true\n    }}\n  }}\n}}\n"
    );
    vec![
        ("home/.ryuzi.json", state),
        (
            "home/.ryuzi/settings.json",
            "{\r\n  \"theme\": \"auto\"\r\n}\r\n".to_owned(),
        ),
    ]
}

/// A settings file that names the OpenAI Model `openai::gpt-mock`: `path` under an observed
/// directory.
fn openai_model_in(path: &'static str) -> impl Fn(&FreshDirs) -> Vec<(&'static str, String)> {
    move |_| vec![(path, "{\n  \"model\": \"openai::gpt-mock\"\n}\n".to_owned())]
}

/// Checks a logout's answer: `stdout`, empty stderr and exit 0.
fn assert_logged_out(output: &Output, stdout: &str) {
    assert_eq!(text(&output.stdout), stdout);
    assert_eq!(text(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
}

/// fixtures/access/auth-logout-no-credential.json: the comparator's line for its one account,
/// byte for byte, with nothing stored, with the environment key and with a seeded profile, and
/// with `--json` its one-sentence object. With no Model configured and no Provider but Anthropic
/// connected, a bare logout disconnects the Anthropic Provider alone, as ADR 0035 keeps the
/// measured case. With an argument Ryuzi logs out of the Provider it names (ADR 0035): for
/// Anthropic the same bytes.
#[test]
fn auth_logout_with_no_credential_still_succeeds() {
    for extra in [&[][..], &[("ANTHROPIC_API_KEY", KEY)][..]] {
        for args in [&["auth", "logout"][..], &["auth", "logout", "anthropic"]] {
            let (output, _) = run(args, extra);
            assert_logged_out(&output, ANTHROPIC_LINE);
        }
    }
    let output = run_seeded(&["auth", "logout"], &[], seeded_profile);
    assert_logged_out(&output, ANTHROPIC_LINE);
    for args in [
        &["auth", "logout", "--json"][..],
        &["auth", "logout", "anthropic", "--json"],
    ] {
        let (output, _) = run(args, &[]);
        assert_logged_out(&output, ANTHROPIC_JSON);
    }
    let (output, _) = run(&["auth", "logout", "nowhere"], &[]);
    assert_eq!(text(&output.stdout), "");
    assert_eq!(text(&output.stderr), "Unknown provider: nowhere\n");
    assert_eq!(output.status.code(), Some(1));
}

/// ADR 0035: bare `auth logout` disconnects the active Provider, the one of the Model a launch
/// would select. A configured Model that only the Anthropic Provider lists, with or without its
/// key, keeps the measured line; a Model of the OpenAI Provider names that Provider
/// (`a_bare_logout_disconnects_the_active_provider_only`).
#[test]
fn a_bare_auth_logout_keeps_the_measured_bytes_for_an_anthropic_model() {
    let cases: [&[(&str, &str)]; 3] = [
        &[("ANTHROPIC_MODEL", "claude-sonnet-4-6")],
        &[("ANTHROPIC_MODEL", "anthropic::claude-sonnet-4-6")],
        &[
            ("ANTHROPIC_MODEL", "claude-sonnet-4-6"),
            ("ANTHROPIC_API_KEY", KEY),
        ],
    ];
    for extra in cases {
        for (args, expected) in [
            (
                &["auth", "logout"][..],
                "Successfully logged out from your Anthropic account.\n",
            ),
            (
                &["auth", "logout", "--json"][..],
                "{\"message\":\"Successfully logged out from your Anthropic account.\"}\n",
            ),
        ] {
            let (output, _) = run(args, extra);
            assert_eq!(text(&output.stdout), expected, "{extra:?}");
            assert_eq!(text(&output.stderr), "", "{extra:?}");
            assert_eq!(output.status.code(), Some(0), "{extra:?}");
        }
    }
}
/// `auth logout openai` logs out of the OpenAI Provider, with or without its environment key,
/// which is never stored and so is not removed: one line naming it (ADR 0035), exit 0.
#[test]
fn auth_logout_openai_names_the_openai_provider() {
    for extra in [&[][..], &[("OPENAI_API_KEY", OPENAI_KEY)][..]] {
        let (output, _) = run(&["auth", "logout", "openai"], extra);
        assert_logged_out(&output, OPENAI_LINE);
    }
    let (output, _) = run(&["auth", "logout", "openai", "--json"], &[]);
    assert_logged_out(&output, OPENAI_JSON);
}

/// ADR 0035: a bare logout disconnects the active Provider only, the Provider of the Model a
/// launch with the same settings and environment configures (`ANTHROPIC_MODEL`, then the local,
/// project and user settings files), with or without access to it, and prints one line naming
/// it.
#[test]
fn a_bare_logout_disconnects_the_active_provider_only() {
    let openai_model = ("ANTHROPIC_MODEL", "openai::gpt-mock");
    let [anthropic_key, openai_key] = BOTH_KEYS;
    let cases: [(&[(&str, &str)], &str); 5] = [
        (&[openai_model], OPENAI_LINE),
        (&[openai_model, anthropic_key, openai_key], OPENAI_LINE),
        (&[openai_model, anthropic_key], OPENAI_LINE),
        (
            &[
                ("ANTHROPIC_MODEL", "claude-mock"),
                anthropic_key,
                openai_key,
            ],
            ANTHROPIC_LINE,
        ),
        (
            &[("ANTHROPIC_MODEL", "anthropic::claude-mock"), openai_key],
            ANTHROPIC_LINE,
        ),
    ];
    for (extra, line) in cases {
        let (output, _) = run(&["auth", "logout"], extra);
        assert_logged_out(&output, line);
    }
    for file in [
        "workspace/.ryuzi/settings.local.json",
        "workspace/.ryuzi/settings.json",
        "home/.ryuzi/settings.json",
    ] {
        let output = run_seeded(&["auth", "logout"], &BOTH_KEYS, openai_model_in(file));
        assert_logged_out(&output, OPENAI_LINE);
    }
    let project = "workspace/.ryuzi/settings.json";
    let output = run_seeded(
        &["auth", "logout", "--json"],
        &BOTH_KEYS,
        openai_model_in(project),
    );
    assert_logged_out(&output, OPENAI_JSON);
    // ANTHROPIC_MODEL comes before the settings files, as at launch.
    let output = run_seeded(
        &["auth", "logout"],
        &[
            ("ANTHROPIC_MODEL", "claude-mock"),
            anthropic_key,
            openai_key,
        ],
        openai_model_in(project),
    );
    assert_logged_out(&output, ANTHROPIC_LINE);
}

/// ADR 0035 as the owner edited it: with several Providers connected and none active (no Model
/// configured, or a configuration that names no Model), a bare logout disconnects nothing. It
/// lists the connected Providers, each with its ID, says how to name one, and exits 1, in the
/// words of the sign-in clearance, which the owner edit leaves to word.
#[test]
fn a_bare_logout_with_several_providers_connected_and_none_active_lists_them() {
    let listed = "Several providers are connected and none is active, so none was logged out:\n  \
                  Anthropic (anthropic)\n  OpenAI (openai)\nUse ryuzi auth logout \
                  <provider-id> or /logout <provider-id> to log out of one.\n";
    let [anthropic_key, openai_key] = BOTH_KEYS;
    let unnamed = [("ANTHROPIC_MODEL", "nowhere::m"), anthropic_key, openai_key];
    for (args, extra) in [
        (&["auth", "logout"][..], &BOTH_KEYS[..]),
        (&["auth", "logout", "--json"], &BOTH_KEYS),
        (&["auth", "logout"], &unnamed),
    ] {
        let (output, _) = run(args, extra);
        assert_eq!(text(&output.stdout), "");
        assert_eq!(text(&output.stderr), listed);
        assert_eq!(output.status.code(), Some(1));
    }
}

/// With no Model configured and only the OpenAI Provider connected, a bare logout disconnects it,
/// the one access in use. ADR 0035 leaves this case to a ruling; Anthropic connected alone is the
/// measured case above, and with no Provider connected the measured line stays.
#[test]
fn a_bare_logout_with_one_provider_connected_disconnects_it() {
    let (output, _) = run(&["auth", "logout"], &[("OPENAI_API_KEY", OPENAI_KEY)]);
    assert_logged_out(&output, OPENAI_LINE);
    assert!(!text(&output.stdout).contains(OPENAI_KEY));
    let (output, _) = run(
        &["auth", "logout", "--json"],
        &[("OPENAI_API_KEY", OPENAI_KEY)],
    );
    assert_logged_out(&output, OPENAI_JSON);
}

/// A logout takes no `--revoke` option for any Provider: a subscription sign-in is revoked
/// without one. The spelling is refused before anything is read, written or removed.
#[test]
fn auth_logout_has_no_revoke_option() {
    for provider in ["openai", "anthropic"] {
        let args = ["auth", "logout", provider, "--account", "work", "--revoke"];
        let (output, _) = run(&args, &[]);
        assert_eq!(text(&output.stdout), "", "{provider}");
        assert_eq!(
            text(&output.stderr),
            "ryuzi: unsupported invocation\n",
            "{provider}"
        );
        assert_eq!(output.status.code(), Some(1), "{provider}");
    }
}
