//! `auth status` and `auth logout` with piped EOF in fresh directories (seam S1), after
//! fixtures/access/auth-status-no-key.json, auth-status-env-key.json, auth-status-text.json and
//! auth-logout-no-credential.json. Ryuzi reports access per Provider of the build, Anthropic then
//! OpenAI (ADR 0001, ADR 0014): the comparator's single account becomes one entry per Provider,
//! its account-type fields (`apiProvider`, `consoleProfileSignInOffered`, `projectsDirectory`)
//! are left out, and the text form has no proxy line, since Ryuzi's client uses no proxy. Each
//! Provider's environment key is reported as the comparator reports its own. Neither command
//! writes a file or sends a request (ADR 0021).

mod common;

use std::process::{Output, Stdio};

use common::FreshDirs;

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
    let expected = format!(
        "{{\n  \"loggedIn\": false,\n  \"analyticsDisabled\": true,\n  \"configDirectory\": \
         \"{data}\",\n  \"providers\": [\n    {{\n      \"id\": \"anthropic\",\n      \"name\": \
         \"Anthropic\",\n      \"loggedIn\": false,\n      \"authMethod\": \"none\",\n      \
         \"loginExpiresAt\": null\n    }},\n    {{\n      \"id\": \"openai\",\n      \"name\": \
         \"OpenAI\",\n      \"loggedIn\": false,\n      \"authMethod\": \"none\",\n      \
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
         \"loginExpiresAt\": null,\n      \"apiKeySource\": \"ANTHROPIC_API_KEY\"\n    }},\n    \
         {{\n      \"id\": \"openai\",\n      \"name\": \"OpenAI\",\n      \"loggedIn\": false,\n      \
         \"authMethod\": \"none\",\n      \"loginExpiresAt\": null\n    }}\n  ]\n}}\n"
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
        ],
    );
    assert_eq!(text(&output.stdout), expected);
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

/// The comparator's line for its one account, with nothing stored. With an argument Ryuzi logs
/// out of the Provider it names, in the comparator's words with that Provider's name (ADR 0035):
/// for Anthropic the measured bytes. Without one it still logs out of every Provider of the build
/// (P07's integrated rule), now a line each for Anthropic and OpenAI: ADR 0035's active Provider
/// is P07's next cycle, and a bare logout with no Provider connected in a build with several is a
/// case ADR 0035 leaves unruled.
#[test]
fn auth_logout_with_no_credential_still_succeeds() {
    let both = "Successfully logged out from your Anthropic account.\nSuccessfully logged out \
                from your OpenAI account.\n";
    for extra in [&[][..], &[("ANTHROPIC_API_KEY", KEY)][..]] {
        let (output, _) = run(&["auth", "logout"], extra);
        assert_eq!(text(&output.stdout), both);
        assert_eq!(text(&output.stderr), "");
        assert_eq!(output.status.code(), Some(0));
    }
    let (output, _) = run(&["auth", "logout", "--json"], &[]);
    assert_eq!(
        text(&output.stdout),
        "{\"message\":\"Successfully logged out from your Anthropic account. Successfully logged \
         out from your OpenAI account.\"}\n"
    );
    assert_eq!(output.status.code(), Some(0));
    for extra in [&[][..], &[("ANTHROPIC_API_KEY", KEY)][..]] {
        let (output, _) = run(&["auth", "logout", "anthropic"], extra);
        assert_eq!(
            text(&output.stdout),
            "Successfully logged out from your Anthropic account.\n"
        );
        assert_eq!(text(&output.stderr), "");
        assert_eq!(output.status.code(), Some(0));
    }
    let (output, _) = run(&["auth", "logout", "anthropic", "--json"], &[]);
    assert_eq!(
        text(&output.stdout),
        "{\"message\":\"Successfully logged out from your Anthropic account.\"}\n"
    );
    assert_eq!(output.status.code(), Some(0));
    let (output, _) = run(&["auth", "logout", "nowhere"], &[]);
    assert_eq!(text(&output.stdout), "");
    assert_eq!(text(&output.stderr), "Unknown provider: nowhere\n");
    assert_eq!(output.status.code(), Some(1));
}

/// `auth logout openai` logs out of the OpenAI Provider, with or without its environment key,
/// which is never stored and so is not removed: one line naming it (ADR 0035), exit 0.
#[test]
fn auth_logout_openai_names_the_openai_provider() {
    let line = "Successfully logged out from your OpenAI account.\n";
    for extra in [&[][..], &[("OPENAI_API_KEY", OPENAI_KEY)][..]] {
        let (output, _) = run(&["auth", "logout", "openai"], extra);
        assert_eq!(text(&output.stdout), line);
        assert_eq!(text(&output.stderr), "");
        assert_eq!(output.status.code(), Some(0));
    }
    let (output, _) = run(&["auth", "logout", "openai", "--json"], &[]);
    assert_eq!(
        text(&output.stdout),
        "{\"message\":\"Successfully logged out from your OpenAI account.\"}\n"
    );
    assert_eq!(output.status.code(), Some(0));
}
