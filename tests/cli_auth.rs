//! `auth status` and `auth logout` with piped EOF in fresh directories (seam S1), after
//! fixtures/access/auth-status-no-key.json, auth-status-env-key.json, auth-status-text.json and
//! auth-logout-no-credential.json. Ryuzi reports access per Provider (ADR 0001, ADR 0014): the
//! comparator's single account becomes one entry per Provider, its account-type fields
//! (`apiProvider`, `consoleProfileSignInOffered`, `projectsDirectory`) are left out, and the text
//! form has no proxy line, since Ryuzi's client uses no proxy. Neither command writes a file or
//! sends a request (ADR 0021).

mod common;

use std::process::{Output, Stdio};

use common::FreshDirs;

const KEY: &str = "sk-ant-api03-p07-dummy-key-0000-NOT-REAL-abcdefghijklmnop0123456789";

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

#[test]
fn auth_status_without_a_credential_reports_each_provider_logged_out() {
    let (output, data) = run(&["auth", "status"], &[]);
    let expected = format!(
        "{{\n  \"loggedIn\": false,\n  \"analyticsDisabled\": true,\n  \"configDirectory\": \
         \"{data}\",\n  \"providers\": [\n    {{\n      \"id\": \"anthropic\",\n      \"name\": \
         \"Anthropic\",\n      \"loggedIn\": false,\n      \"authMethod\": \"none\",\n      \
         \"loginExpiresAt\": null\n    }}\n  ]\n}}\n"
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
    let expected = format!(
        "{{\n  \"loggedIn\": true,\n  \"analyticsDisabled\": true,\n  \"configDirectory\": \
         \"{data}\",\n  \"providers\": [\n    {{\n      \"id\": \"anthropic\",\n      \"name\": \
         \"Anthropic\",\n      \"loggedIn\": true,\n      \"authMethod\": \"api_key\",\n      \
         \"loginExpiresAt\": null,\n      \"apiKeySource\": \"ANTHROPIC_API_KEY\"\n    }}\n  \
         ]\n}}\n"
    );
    assert_eq!(text(&output.stdout), expected);
    assert_eq!(text(&output.stderr), "");
    assert_eq!(output.status.code(), Some(0));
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
}

#[test]
fn auth_logout_with_no_credential_still_succeeds() {
    for extra in [&[][..], &[("ANTHROPIC_API_KEY", KEY)][..]] {
        let (output, _) = run(&["auth", "logout"], extra);
        assert_eq!(
            text(&output.stdout),
            "Successfully logged out from your Anthropic account.\n"
        );
        assert_eq!(text(&output.stderr), "");
        assert_eq!(output.status.code(), Some(0));
    }
    let (output, _) = run(&["auth", "logout", "--json"], &[]);
    assert_eq!(
        text(&output.stdout),
        "{\"message\":\"Successfully logged out from your Anthropic account.\"}\n"
    );
    assert_eq!(output.status.code(), Some(0));
    let (output, _) = run(&["auth", "logout", "anthropic"], &[]);
    assert_eq!(
        text(&output.stdout),
        "Successfully logged out from your Anthropic account.\n"
    );
    assert_eq!(output.status.code(), Some(0));
    let (output, _) = run(&["auth", "logout", "nowhere"], &[]);
    assert_eq!(text(&output.stdout), "");
    assert_eq!(text(&output.stderr), "Unknown provider: nowhere\n");
    assert_eq!(output.status.code(), Some(1));
}

/// ADR 0035: bare `auth logout` disconnects the active Provider, the one of the Model a launch
/// would select. This build has one Provider, which counts as active even with no Model, so the
/// measured line holds whether the configured Model resolves, names another Provider or is unset.
#[test]
fn a_bare_auth_logout_keeps_the_measured_bytes_whatever_model_is_configured() {
    let cases: [&[(&str, &str)]; 4] = [
        &[("ANTHROPIC_MODEL", "claude-sonnet-4-6")],
        &[("ANTHROPIC_MODEL", "anthropic::claude-sonnet-4-6")],
        &[("ANTHROPIC_MODEL", "openai::gpt-5")],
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
