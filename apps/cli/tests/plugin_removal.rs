//! `plugin uninstall`, `plugin prune` and `plugin restore-set-aside` (f10/R59), replayed with the
//! packaged binary (seam AS1) against plugin-uninstall-print.json, plugin-prune-print.json and
//! plugin-restore-set-aside-print.json: each case's files are seeded, its command runs over pipes,
//! and stdout, stderr, the exit status and the plugin and settings files must be the recorded ones
//! under Ryuzi's names (ADR 0003, ADR 0004, ADR 0046).

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, MAIN_SEPARATOR_STR};
use std::process::Stdio;

use common::FreshDirs;
use serde_json::Value;

const UNINSTALL: &str = "plugin-uninstall-print";
const PRUNE: &str = "plugin-prune-print";
const RESTORE: &str = "plugin-restore-set-aside-print";

/// The files and empty folders of a run, by their fixture path.
type Files = BTreeMap<String, String>;

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/extensions")
        .join(format!("{name}.json"));
    let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {path:?}: {error}"));
    serde_json::from_str(&text).unwrap()
}

/// The comparator's names in Ryuzi's.
fn ryuzi(text: &str) -> String {
    text.replace("claude plugin", "ryuzi plugin")
        .replace(".claude-plugin", ".ryuzi-plugin")
        .replace(".claude/", ".ryuzi/")
        .replace(".claude{/}", ".ryuzi{/}")
}

/// `text` of the fixture for this run: Ryuzi's names, and the run's folders for the placeholders,
/// as a JSON text holds them when `json`.
fn placed(text: &str, dirs: &FreshDirs, json: bool) -> String {
    let shown = |path: &str| match json {
        true => path.replace('\\', "\\\\"),
        false => path.to_owned(),
    };
    let folder = |path: &Path| shown(&path.to_string_lossy());
    ryuzi(text)
        .replace("{ws}", &folder(&dirs.workspace))
        .replace("{profile}", &folder(dirs.dir("config")))
        .replace("{/}", &shown(MAIN_SEPARATOR_STR))
}

fn members(value: &Value) -> Files {
    value
        .as_object()
        .unwrap()
        .iter()
        .map(|(path, text)| (ryuzi(path), text.as_str().unwrap_or_default().to_owned()))
        .collect()
}

fn location(dirs: &FreshDirs, path: &str) -> std::path::PathBuf {
    match path.split_once('/') {
        Some(("ws", rest)) => dirs.workspace.join(rest),
        Some(("profile", rest)) => dirs.dir("config").join(rest),
        _ => panic!("no folder for {path}"),
    }
}

/// The settings and plugin files of the run, and its empty folders, as the fixture names them.
fn found(dirs: &FreshDirs) -> Files {
    let mut files = Files::new();
    for (root, folder) in [
        ("ws", dirs.workspace.as_path()),
        ("profile", dirs.dir("config")),
    ] {
        let mut folders = vec![folder.to_path_buf()];
        while let Some(current) = folders.pop() {
            let relative = current.strip_prefix(folder).unwrap();
            let relative = relative.to_string_lossy().replace('\\', "/");
            let base = match relative.as_str() {
                "" => root.to_owned(),
                _ => format!("{root}/{relative}"),
            };
            let entries: Vec<_> = fs::read_dir(&current)
                .unwrap()
                .map(Result::unwrap)
                .collect();
            if entries.is_empty() && !relative.is_empty() {
                files.insert(format!("{base}/"), String::new());
            }
            for entry in entries {
                if entry.file_type().unwrap().is_dir() {
                    folders.push(entry.path());
                    continue;
                }
                let path = format!("{base}/{}", entry.file_name().to_string_lossy());
                let text = String::from_utf8_lossy(&fs::read(entry.path()).unwrap()).into();
                files.insert(path, text);
            }
        }
    }
    // The rest of the profile is the program's own.
    files.retain(|path, _| {
        path.starts_with("ws/")
            || path == "profile/settings.json"
            || path.starts_with("profile/plugins/")
    });
    files
}

/// Replays one case of `fixture` and says how it differs from the recording.
fn replay(fixture: &Value, name: &str) -> Result<(), String> {
    let case = fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["name"] == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let dirs = FreshDirs::new();
    let mut seed = members(&fixture["contributions"]["market"]);
    seed.extend(members(&case["seed"]));
    for (path, text) in &seed {
        let file = location(&dirs, path);
        if path.ends_with('/') {
            fs::create_dir_all(file).unwrap();
            continue;
        }
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, placed(text, &dirs, path.ends_with(".json"))).unwrap();
    }

    let argv: Vec<&str> = case["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let output = dirs
        .command(&argv)
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .envs(dirs.git_guard())
        .stdin(Stdio::null())
        .output()
        .expect("run the packaged binary");

    let expect = &case["expect"];
    let mut wrong = Vec::new();
    let mut check = |what: &str, expected: String, actual: String| {
        if expected != actual {
            wrong.push(format!(
                "{what}:\n  recorded {expected:?}\n  ryuzi    {actual:?}"
            ));
        }
    };
    for (stream, bytes) in [("stdoutUtf8", output.stdout), ("stderrUtf8", output.stderr)] {
        let text = expect[stream].as_str().unwrap();
        let expected = placed(text, &dirs, text.starts_with('{'));
        check(
            stream,
            expected,
            String::from_utf8_lossy(&bytes).into_owned(),
        );
    }
    check(
        "exit status",
        expect["exitCode"].to_string(),
        output
            .status
            .code()
            .map_or("none".into(), |code| code.to_string()),
    );

    let mut expected = seed.clone();
    for (path, text) in expect["changed"].as_object().unwrap() {
        match text.as_str() {
            Some(text) => expected.insert(ryuzi(path), text.to_owned()),
            None => expected.remove(&ryuzi(path)),
        };
    }
    let actual = found(&dirs);
    let paths: BTreeSet<&String> = expected.keys().chain(actual.keys()).collect();
    for path in paths {
        let expected = expected
            .get(path)
            .map(|text| placed(text, &dirs, path.ends_with(".json")));
        let mut actual = actual.get(path).cloned();
        // The mark holds the time it was made.
        if expected.as_deref() == Some("{now}") {
            actual = actual.map(|text| match text.parse::<u64>() {
                Ok(_) => "{now}".to_owned(),
                Err(_) => text,
            });
        }
        // The records are compared as values: the comparator also reorders a record's keys.
        let same = match (&expected, &actual) {
            (Some(expected), Some(actual)) if path.ends_with("installed_plugins.json") => {
                match (
                    serde_json::from_str::<Value>(expected),
                    serde_json::from_str::<Value>(actual),
                ) {
                    (Ok(expected), Ok(actual)) => expected == actual,
                    _ => expected == actual,
                }
            }
            _ => expected == actual,
        };
        if !same {
            check(path, format!("{expected:?}"), format!("{actual:?}"));
        }
    }
    match wrong.is_empty() {
        true => Ok(()),
        false => Err(format!("case {name}\n{}", wrong.join("\n"))),
    }
}

fn replay_all(fixture_name: &str, names: &[&str]) {
    let fixture = fixture(fixture_name);
    let failures: Vec<String> = names
        .iter()
        .filter_map(|name| replay(&fixture, name).err())
        .collect();
    assert!(
        failures.is_empty(),
        "{} of {} cases differ\n{}",
        failures.len(),
        names.len(),
        failures.join("\n\n")
    );
}

/// The user, project and local scopes: the install record, the settings entry, the saved options,
/// the data folder and the mark on the cache copy.
const SCOPES: &[&str] = &[
    "u-user",
    "u-keep",
    "u-yes",
    "u-project",
    "u-local",
    "u-both-user",
    "u-both-project",
    "u-disabled",
    "u-enabled-project",
    "scopes/n-user",
    "scopes/n-project",
    "scopes/s-server-key",
    "scopes/s-configs-only",
    "edge/u-user-and-other-folder",
    "edge/u-market-unknown",
    "edge/u-no-cache",
    "r-uninstall",
];

/// The spellings of the command, its options and the plugin's name.
const FORMS: &[&str] = &[
    "u-remove",
    "u-rm",
    "u-bare",
    "u-scope-eq",
    "u-badscope",
    "u-noarg",
    "edge/u-two-markets",
    "edge/u-bare-unknown",
    "edge/u-case",
    "edge/u-two-operands",
    "edge/u-unknown-option",
    "json/o-scope-twice",
    "json/o-s-attached",
    "json/j-prune-bogus",
    "scopes/n-user-bare",
    "order/t-bare-case",
    "order/t-bare-at-project",
    "more/o-scope-missing",
    "more/o-near-option",
    "more/o-end-of-options",
    "more/o-scope-first",
];

/// A plugin that is not installed, or not at the scope asked for.
const REFUSALS: &[&str] = &[
    "u-at-project",
    "u-at-local",
    "u-at-user",
    "u-unknown",
    "u-nothing",
    "u-only-enabled",
    "edge/u-other-folder",
    "edge/u-default-project-and-local",
    "edge/u-bare-project",
    "edge/u-bare-local",
    "scopes/n-project-default",
    "scopes/s-two-no-enabled",
    "scopes/s-two-no-enabled-rev",
    "scopes/s-two-project-on",
    "scopes/s-project-local-on",
    "scopes/s-project-off",
    "scopes/s-local-ask-project",
    "scopes/s-user-ask-local",
    "scopes/s-project-on-ask-local",
    "order/t-user-local-ask-project",
    "order/t-local-user-ask-project",
    "order/t-user-project-ask-local",
    "order/t-user-project-on-ask-local",
    "order/t-other-folder-off",
    "order/t-other-folder-local",
    "order/t-other-folder-ask-user-local",
    "order/t-enabled-project-not-installed",
    "order/t-enabled-project-ask-local",
    "order/t-enabled-off-not-installed",
    "order/t-enabled-user-ask-project",
    "order/t-user-installed-project-on-ask-project",
    "order/t-bare-project-no-enabled",
    "order/t-bare-enabled-not-installed",
    "load/m-bare-enabled-elsewhere",
    "load/m-not-in-market-not-installed",
];

const JSON: &[&str] = &[
    "u-json",
    "u-json-keep",
    "u-json-both",
    "u-json-unknown",
    "u-json-at-project",
    "u-json-prune",
    "u-json-main",
    "deps/u-json-dep",
    "json/j-at-user",
    "json/j-at-local",
    "json/j-only-enabled",
    "json/j-bare-project",
    "json/j-other-folder",
    "json/j-bad-settings",
    "json/j-badscope",
    "scopes/s-other-folder-only",
];

/// Dependencies: the warning, the hint and `--prune`.
const DEPENDENCIES: &[&str] = &[
    "u-main",
    "u-main-prune-yes",
    "u-main-prune",
    "u-alone-prune",
    "u-dep",
    "edge/u-dep-two",
    "edge/u-dep-disabled-parent",
    "edge/u-dep-manual",
    "edge/u-hint-two",
    "edge/u-prune-two",
    "edge/u-hint-project",
    "edge/u-prune-project",
    "edge/u-prune-keep",
    "edge/u-other-orphan",
    "deps/u-hint-unloadable",
    "deps/u-prune-unloadable",
    "deps/u-prune-earlier-orphan",
    "deps/u-dep-other-scope",
    "deps/u-dep-enabled-only",
    "deps/u-dep-both",
    "json/d-transitive",
    "json/d-optional-warn",
    "scopes/v-six",
    "load/m-market-unknown-dep",
];

/// A settings file or the install records that do not read.
const DAMAGED: &[&str] = &[
    "edge/u-bad-records",
    "edge/u-bad-settings",
    "edge/u-bad-project-settings",
    "scopes/b-project-broken-user-ask",
    "scopes/b-user-broken-project-ask",
];

const PRUNE_DRY_RUN: &[&str] = &[
    "p-dry",
    "p-dry-yes",
    "p-local",
    "p-two-dry",
    "scopes/v-unknown",
];

const PRUNE_YES: &[&str] = &[
    "p-yes",
    "p-y",
    "p-project",
    "p-two",
    "deps/p-transitive-orphans",
    "load/m-two-orphan-scopes",
];

const PRUNE_PIPED: &[&str] = &["p-refused"];

/// Which records are unused: nothing auto-installed, all still needed, and what keeps them.
const PRUNE_NEEDED: &[&str] = &[
    "p-nothing",
    "p-manual",
    "p-needed",
    "p-other-scope",
    "p-disabled-parent",
    "edge/p-project-parent",
    "edge/p-enabled-only-parent",
    "edge/p-local-project-parent",
    "edge/p-project-user-parent",
    "deps/p-transitive",
    "deps/p-object-dep",
    "deps/p-full-dep",
    "deps/p-other-market-dep",
    "deps/p-entry-dep",
    "deps/p-missing-dep",
    "deps/p-enabled-in-project",
    "deps/p-disabled-orphan",
    "deps/p-root-not-found",
    "json/d-optional",
    "json/o-help",
    "load/m-market-unknown-prune",
    "more/d-versioned",
    "more/d-versioned-market",
    "more/d-object-market",
];

/// A plugin that does not load, a damaged file and a wrong scope.
const PRUNE_SKIPPED: &[&str] = &[
    "p-broken",
    "edge/p-transitive",
    "edge/p-transitive-orphans",
    "edge/p-object-dep",
    "edge/p-full-dep",
    "edge/p-no-enabled",
    "edge/p-missing-dep",
    "edge/p-broken-no-orphans",
    "edge/p-broken-other-scope",
    "edge/p-no-cache",
    "edge/p-bad-records",
    "edge/p-badscope",
    "deps/p-manual-not-enabled",
    "scopes/b-prune-broken",
    "load/m-corrupt-manifest",
    "more/o-prune-option",
];

const RESTORE_NOTHING: &[&str] = &[
    "r-none",
    "r-unknown",
    "r-none-discard",
    "r-bare",
    "r-project-file",
    "edge/r-other-only",
];

const RESTORE_RESTORES: &[&str] = &[
    "r-restore",
    "r-only",
    "edge/r-server-key",
    "more/r-servers",
    "more/r-holders-only",
];

const RESTORE_DISCARDS: &[&str] = &["r-discard", "more/o-discard-first"];

const RESTORE_REFUSES: &[&str] = &[
    "edge/r-noarg",
    "edge/r-bad-settings",
    "more/o-restore-option",
];

#[test]
fn uninstall_leaves_the_recorded_files_at_each_scope() {
    replay_all(UNINSTALL, SCOPES);
}

#[test]
fn uninstall_takes_the_recorded_spellings() {
    replay_all(UNINSTALL, FORMS);
}

#[test]
fn uninstall_refuses_a_plugin_that_is_not_at_the_scope() {
    replay_all(UNINSTALL, REFUSALS);
}

#[test]
fn uninstall_answers_as_json() {
    replay_all(UNINSTALL, JSON);
}

#[test]
fn uninstall_warns_and_prunes_by_the_dependencies() {
    replay_all(UNINSTALL, DEPENDENCIES);
}

#[test]
fn uninstall_keeps_the_plugin_when_its_settings_do_not_read() {
    replay_all(UNINSTALL, DAMAGED);
}

#[test]
fn prune_dry_run_lists_the_unused_plugins_and_removes_nothing() {
    replay_all(PRUNE, PRUNE_DRY_RUN);
}

#[test]
fn prune_yes_removes_the_unused_plugins() {
    replay_all(PRUNE, PRUNE_YES);
}

#[test]
fn prune_without_yes_over_pipes_removes_nothing() {
    replay_all(PRUNE, PRUNE_PIPED);
}

#[test]
fn prune_keeps_what_is_needed() {
    replay_all(PRUNE, PRUNE_NEEDED);
}

#[test]
fn prune_skips_when_a_plugin_does_not_load() {
    replay_all(PRUNE, PRUNE_SKIPPED);
}

#[test]
fn restore_set_aside_says_when_nothing_is_set_aside() {
    replay_all(RESTORE, RESTORE_NOTHING);
}

#[test]
fn restore_set_aside_gives_the_options_back() {
    replay_all(RESTORE, RESTORE_RESTORES);
}

#[test]
fn restore_set_aside_discard_deletes_them() {
    replay_all(RESTORE, RESTORE_DISCARDS);
}

#[test]
fn restore_set_aside_refuses_without_a_plugin_or_readable_settings() {
    replay_all(RESTORE, RESTORE_REFUSES);
}

/// Every recorded case is replayed by one of the tests above.
#[test]
fn every_recorded_case_is_replayed() {
    let lists: [(&str, &[&[&str]]); 3] = [
        (
            UNINSTALL,
            &[SCOPES, FORMS, REFUSALS, JSON, DEPENDENCIES, DAMAGED],
        ),
        (
            PRUNE,
            &[
                PRUNE_DRY_RUN,
                PRUNE_YES,
                PRUNE_PIPED,
                PRUNE_NEEDED,
                PRUNE_SKIPPED,
            ],
        ),
        (
            RESTORE,
            &[
                RESTORE_NOTHING,
                RESTORE_RESTORES,
                RESTORE_DISCARDS,
                RESTORE_REFUSES,
            ],
        ),
    ];
    for (name, groups) in lists {
        let listed: BTreeSet<&str> = groups.concat().into_iter().collect();
        let fixture = fixture(name);
        let recorded: BTreeSet<&str> = fixture["cases"]
            .as_array()
            .unwrap()
            .iter()
            .map(|case| case["name"].as_str().unwrap())
            .collect();
        assert_eq!(listed, recorded, "{name}");
    }
}
