//! `plugin install` against its recordings (f10-extensions-and-hooks R58): its scopes, its options,
//! an entry installed by running a command, `--marketplace` for each kind of source, and the four
//! cache variables. Each case is replayed as `plugin_marketplaces` replays its own.

#![cfg(windows)]

mod common;
#[path = "plugin_install/earlier.rs"]
mod earlier;
#[path = "plugin_marketplaces/replay.rs"]
mod replay;
#[path = "plugin_marketplace_add/run.rs"]
#[allow(dead_code)]
mod run;

use replay::Outcome;

const OPTIONS: &str = "plugin-install-options-print.json";
const VARIABLES: &str = "plugin-cache-variables-print.json";
const EDGES: &str = "plugin-install-edges-print.json";

/// Changes what the recording of the case `name` says to what Ryuzi does on purpose. The gap of
/// f10-extensions-and-hooks R58 in the ledger names them.
fn deviate(name: &str, recorded: &mut Outcome) {
    let last = recorded.launches.last_mut().expect("a launch");
    match name {
        // The vendor's built-in directory has no counterpart, so it is not asked and not named.
        "json-not-anywhere" => {
            let directory = " (The Anthropic Directory could not be checked: it could not be \
                             reached; check your network connection)";
            assert!(last.0.contains(directory) && last.1.contains(directory));
            last.0 = last.0.replace(directory, "");
            last.0 = last.0.replace("directory_unavailable", "not_found");
            last.1 = last.1.replace(directory, "");
        }
        // The install that was refused before left the member there (below).
        "command-accept" | "command-accept-json" => {
            let settings = recorded.files.get_mut("profile/settings.json");
            let settings = settings.expect("the user's settings");
            let member = "  \"enabledPlugins\": {\n    \"c10-plugin@c10-market\": true\n  }";
            assert!(settings.contains(&format!("{{\n{member},\n")));
            *settings = settings.replace(&format!("{member},\n"), "");
            *settings = settings.replace("\n  }\n}\n", &format!("\n  }},\n{member}\n}}\n"));
        }
        "seed-list" => {
            assert_eq!(last.0, "Configured marketplaces:\n\n");
            last.0 = "No marketplaces configured\n".into();
        }
        // The comparator also copies the version offered now, which no record names.
        "refresh-github-installed" => {
            let copy =
                "profile/plugins/cache/c10-market/c10-plugin/1.1.0/.ryuzi-plugin/plugin.json";
            assert!(recorded.files.remove(copy).is_some());
        }
        // The comparator fetches a marketplace without a manifest once more to look the plugin up,
        // and keeps nothing of it.
        "refresh-github-no-manifest" | "refresh-github-no-manifest-json" => {
            assert_eq!(recorded.git.len(), 4);
            recorded.git.pop();
        }
        // The comparator's session also gives the record the scope whose settings enable the
        // plugin, which Ryuzi's does not yet (f10-extensions-and-hooks R54).
        "load-managed" => {
            let records = recorded
                .files
                .get_mut("profile/plugins/installed_plugins.json");
            let records = records.expect("the records");
            assert!(records.contains("\"scope\": \"user\""));
            *records = records.replace("\"scope\": \"user\"", "\"scope\": \"managed\"");
        }
        _ => {}
    }
    // An install that is refused writes nothing; the comparator leaves an empty member.
    if last.2 != 0 {
        recorded
            .files
            .retain(|_, text| text != "{\n  \"enabledPlugins\": {}\n}\n");
        if let Some(settings) = recorded.files.get_mut("profile/settings.json") {
            *settings = settings.replace("  \"enabledPlugins\": {},\n", "");
        }
    }
}

fn assert_options(group: &str, count: usize) {
    replay::assert_cases(OPTIONS, count, |name| name.starts_with(group), deviate);
}

fn assert_variables(group: &str, count: usize) {
    replay::assert_cases(VARIABLES, count, |name| name.starts_with(group), deviate);
}

fn assert_edges(group: &str, count: usize) {
    replay::assert_cases(EDGES, count, |name| name.starts_with(group), deviate);
}

#[test]
fn an_install_takes_each_scope() {
    assert_options("scope-", 13);
}

#[test]
fn the_words_of_an_install_are_read_as_recorded() {
    assert_options("words-", 6);
}

#[test]
fn json_answers_with_one_result_line() {
    assert_options("json-", 14);
}

#[test]
fn an_entrys_command_runs_only_when_it_is_accepted() {
    let asks = [
        "command-piped",
        "command-json",
        "command-yes",
        "command-accept",
    ];
    let chosen = |name: &str| asks.iter().any(|ask| name.starts_with(ask));
    replay::assert_cases(OPTIONS, 24, chosen, deviate);
}

#[test]
fn an_entrys_command_has_to_print_a_plugin_folder() {
    let runs = [
        "copy",
        "version",
        "no-manifest",
        "exit",
        "exit-json",
        "exit-quiet",
        "nothing",
        "two-lines",
        "relative",
        "missing-folder",
        "file",
        "no-content",
        "network",
        "timeout",
        "message",
        "message-json",
        "message-piped",
        "big",
        "missing-program",
        "long-error",
    ];
    let chosen = |name: &str| {
        let what = name.strip_prefix("command-");
        what.is_some_and(|what| runs.contains(&what))
    };
    replay::assert_cases(OPTIONS, runs.len(), chosen, deviate);
}

#[test]
fn an_odd_command_entry_is_refused() {
    let odd = [
        "command-link",
        "command-link-json",
        "command-mode-unknown",
        "command-odd",
        "command-long",
        "command-empty",
        "command-padded",
        "command-timeout-odd",
        "command-timeout-half",
        "command-timeout-zero",
        "command-timeout-word",
        "command-number",
    ];
    replay::assert_cases(OPTIONS, odd.len(), |name| odd.contains(&name), deviate);
}

#[test]
fn a_plugin_without_a_version_has_its_commit() {
    assert_options("version-git", 3);
}

#[test]
fn an_installed_plugin_says_what_its_marketplace_offers_now() {
    assert_options("again-github", 2);
}

#[test]
fn replace_needs_a_full_id() {
    assert_options("replace-", 6);
}

#[test]
fn marketplace_adds_the_source_first() {
    let sources = ["folder", "file", "github", "git", "url", "added"];
    let chosen = |name: &str| {
        let what = name.strip_prefix("market-");
        what.is_some_and(|what| sources.iter().any(|source| what.starts_with(source)))
    };
    replay::assert_cases(OPTIONS, 19, chosen, deviate);
}

#[test]
fn marketplace_refuses_what_it_cannot_add_or_find() {
    let refused = [
        "equals",
        "first",
        "missing-value",
        "empty",
        "option",
        "no-plugin",
        "two-plugins",
        "full-id",
        "odd-plugin",
        "neither",
        "neither-json",
        "no-path",
        "no-path-json",
        "no-manifest",
        "zip",
        "scope-unknown",
        "not-offered",
        "not-offered-json",
        "name-taken",
        "name-taken-json",
        "reserved",
        "broken-settings",
    ];
    let chosen = |name: &str| {
        let what = name.strip_prefix("market-");
        what.is_some_and(|what| refused.contains(&what))
    };
    replay::assert_cases(OPTIONS, refused.len(), chosen, deviate);
}

#[test]
fn cache_dir_moves_the_plugins_folder() {
    assert_variables("cache-dir", 8);
}

#[test]
fn use_zip_cache_keeps_the_copy_as_a_zip_file() {
    assert_variables("zip-", 11);
}

#[test]
fn seed_dir_gives_a_session_its_marketplaces_and_plugins() {
    assert_variables("seed-", 24);
}

#[test]
fn mcpb_dir_holds_the_unpacked_bundles() {
    assert_variables("bundle-", 6);
}

#[test]
fn a_session_loads_a_fetched_plugin_from_its_copy() {
    replay::assert_cases(
        VARIABLES,
        2,
        |name| name.ends_with("-loads") && !name.starts_with("seed-"),
        deviate,
    );
}

#[test]
fn a_marketplace_is_refreshed_before_an_install_from_it() {
    assert_edges("refresh-", 24);
}

#[test]
fn a_command_may_not_name_a_folder_the_work_is_in() {
    let named = ["command-parent", "command-workspace", "command-below"];
    let chosen = |name: &str| named.iter().any(|named| name.starts_with(named));
    replay::assert_cases(EDGES, 4, chosen, deviate);
}

#[test]
fn the_copy_of_a_plugin_holds_nothing_from_outside() {
    let copies = [
        "command-holds-cache",
        "command-links",
        "command-git",
        "folder-links",
        "folder-links-zip",
        "fetched-links",
    ];
    replay::assert_cases(EDGES, copies.len(), |name| copies.contains(&name), deviate);
}

#[test]
fn an_acceptance_the_workspace_could_hold_does_not_count() {
    assert_edges("command-again-in-workspace", 2);
}

#[test]
fn json_says_that_an_accepted_command_changed() {
    assert_edges("command-changed", 1);
}

#[test]
fn a_session_does_not_accept_a_command_for_a_person() {
    assert_edges("session-", 5);
}

#[test]
fn a_session_loads_the_first_install_that_is_of_its_workspace() {
    assert_edges("load-", 12);
}
