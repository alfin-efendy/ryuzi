//! Marketplaces from GitHub, git, web addresses and files, and `plugin marketplace list`, `remove`
//! and `update`, against their recordings (f10-extensions-and-hooks R56, R57): each case is seeded
//! as the comparator's run was, launches the packaged binary with the recorded arguments and
//! compares the streams, the exit status, the files and folders left, the git commands, the web
//! requests and what the stand-in ssh was asked, with the comparator's names in Ryuzi's.

#![cfg(windows)]

mod common;
#[path = "plugin_marketplaces/replay.rs"]
mod replay;
#[path = "plugin_marketplaces/unattended.rs"]
mod unattended;

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::thread;

use serde_json::Value;

use replay::{text, Outcome, Run};

/// How many cases of a test run at the same time.
const AT_ONCE: usize = 3;

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/extensions")
        .join(name);
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// Changes what the recording of the case `name` says to what Ryuzi does on purpose. The gaps of
/// f10-extensions-and-hooks R56 and R57 in the ledger name them.
fn deviate(name: &str, recorded: &mut Outcome) {
    let mut say = |launch: usize, from: &str, to: &str| {
        let (stdout, stderr, _) = &mut recorded.launches[launch];
        assert!(
            stdout.contains(from) || stderr.contains(from),
            "{name}: {from}"
        );
        *stdout = stdout.replace(from, to);
        *stderr = stderr.replace(from, to);
    };
    match name {
        // Without the vendor's built-in directory there is nothing to list or to refresh.
        "list-none" => say(
            0,
            "Configured marketplaces:

",
            "No marketplaces configured
",
        ),
        "update-none" => {
            say(
                0,
                "No marketplaces needed updating",
                "No marketplaces configured",
            );
            // The lock the comparator takes makes this folder.
            recorded.folders.clear();
        }
        // The comparator prints the user, the password and every query value of an address.
        "list-all" => {
            say(1, "token=s3cr3t-word", "***");
            say(1, "person:s3cr3t-word@", "");
        }
        "url-user" => say(2, "person:s3cr3t-word@", ""),
        // An install that is refused writes nothing; the comparator leaves an empty member.
        "url-install" | "file-elsewhere" => {
            let settings = recorded.files.get_mut("profile/settings.json").unwrap();
            assert!(
                settings.contains(
                    "  \"enabledPlugins\": {},
"
                ),
                "{name}"
            );
            *settings = settings.replace(
                "  \"enabledPlugins\": {},
",
                "",
            );
        }
        // The comparator keeps a copy of the version a plugin has in its moved marketplace, which
        // no install names. Ryuzi loads the plugin from the marketplace's folder.
        "move-project-user-installed" => {
            let copy = "profile/plugins/cache/c10-market/c10-plugin/3.0.0/";
            let files = recorded.files.len();
            recorded.files.retain(|file, _| !file.starts_with(copy));
            assert_eq!(recorded.files.len(), files - 1);
        }
        // The comparator adds this when GIT_ALLOW_PROTOCOL keeps git from fetching what a part of
        // the checkout needs, which only the recording's conditions do.
        "sparse-outside" => say(
            0,
            "
No lazy fetch from the promisor remote was attempted: GIT_ALLOW_PROTOCOL admits \
             neither https nor ssh.
",
            "
",
        ),
        _ => {}
    }
}

/// The parts of two outcomes that differ.
fn differences(did: &Outcome, recorded: &Outcome) -> Vec<String> {
    let mut found = Vec::new();
    let mut compare = |what: String, did: String, recorded: String| {
        if did != recorded {
            // From a little before the first character that differs.
            let same = did
                .chars()
                .zip(recorded.chars())
                .take_while(|(a, b)| a == b);
            let from = same.count().saturating_sub(40);
            let part = |text: &str| text.chars().skip(from).take(300).collect::<String>();
            let (did, recorded) = (part(&did), part(&recorded));
            found.push(format!("  {what}\n     did {did}\n    want {recorded}"));
        }
    };
    let launches = did.launches.len().max(recorded.launches.len());
    for index in 0..launches {
        let shown = |outcome: &Outcome| format!("{:?}", outcome.launches.get(index));
        compare(format!("launch {index}"), shown(did), shown(recorded));
    }
    let names = did.files.keys().chain(recorded.files.keys());
    for name in names.collect::<std::collections::BTreeSet<_>>() {
        let shown = |outcome: &Outcome| format!("{:?}", outcome.files.get(name));
        compare(name.clone(), shown(did), shown(recorded));
    }
    let shown = |lines: &[String]| format!("{lines:?}");
    compare(
        "folders".into(),
        shown(&did.folders),
        shown(&recorded.folders),
    );
    compare("git".into(), shown(&did.git), shown(&recorded.git));
    compare("ssh".into(), shown(&did.ssh), shown(&recorded.ssh));
    let (asked, wanted) = (&did.requests, &recorded.requests);
    compare(
        "requests".into(),
        format!("{asked:?}"),
        format!("{wanted:?}"),
    );
    found
}

/// Replays the cases of the recording `file` that `chosen` takes, `count` of them.
fn assert_cases(file: &str, count: usize, chosen: impl Fn(&str) -> bool) {
    let fixture = fixture(file);
    let cases = fixture["cases"].as_array().unwrap();
    let left: Vec<&Value> = cases
        .iter()
        .filter(|case| chosen(text(case, "name")))
        .collect();
    assert_eq!(left.len(), count, "cases");
    let (left, wrong) = (Mutex::new(left), Mutex::new(Vec::new()));
    thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| loop {
                let Some(case) = left.lock().unwrap().pop() else {
                    break;
                };
                let name = text(case, "name");
                let run = Run::new(&fixture, case);
                let did = run.left(run.launch_all());
                run.assert_nobody_waits();
                let mut recorded = run.recorded();
                deviate(name, &mut recorded);
                let differ = differences(&did, &recorded);
                if !differ.is_empty() {
                    wrong
                        .lock()
                        .unwrap()
                        .push(format!("{name}\n{}", differ.join("\n")));
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(
        wrong.is_empty(),
        "{} differ\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

const GIT: &str = "plugin-marketplace-git-sources-print.json";
const FILES: &str = "plugin-marketplace-url-and-file-sources-print.json";
const AUTO: &str = "plugin-autoupdate-print.json";
const MANAGE: &str = "plugin-marketplace-list-remove-update-print.json";
const EDGES: &str = "plugin-marketplace-edges-print.json";

/// Which test compares the git recording's case `name`.
fn group_of(name: &str) -> &'static str {
    let first = name.split('-').next().unwrap();
    if name.contains("prefer-https") {
        "prefer-https"
    } else if name.contains("no-answer") || first == "timeout" {
        "timeout"
    } else {
        match first {
            "github" | "proxy" => "github",
            "ssh" | "http" => "sign-in",
            "git" | "json" | "again" | "scope" | "bad" | "temp" => "git",
            "sparse" => "sparse",
            "move" => "move",
            "odd" => "odd",
            "ref" => "ref",
            "link" => "link",
            _ => panic!("no group for {name}"),
        }
    }
}

fn assert_git(group: &str, count: usize) {
    assert_cases(GIT, count, |name| group_of(name) == group);
}

#[test]
fn a_github_marketplace_is_cloned() {
    assert_git("github", 10);
}

#[test]
fn a_git_marketplace_is_cloned() {
    assert_git("git", 16);
}

#[test]
fn a_refused_sign_in_ends_the_clone() {
    assert_git("sign-in", 10);
}

#[test]
fn prefer_https_leaves_ssh_out() {
    assert_git("prefer-https", 3);
}

#[test]
fn a_clone_ends_at_its_time_limit() {
    assert_git("timeout", 6);
}

#[test]
fn sparse_checks_out_the_named_folders() {
    assert_git("sparse", 8);
}

#[test]
fn a_marketplace_moves_to_another_source() {
    assert_git("move", 9);
}

#[test]
fn an_odd_address_does_not_reach_git() {
    assert_git("odd", 9);
}

#[test]
fn a_ref_stays_a_ref() {
    assert_git("ref", 5);
}

#[test]
fn an_install_link_adds_a_repository() {
    assert_git("link", 3);
}

#[test]
fn a_web_address_is_downloaded() {
    assert_cases(FILES, 18, |name| name.contains("url"));
}

#[test]
fn a_marketplace_file_is_added() {
    assert_cases(FILES, 3, |name| name.starts_with("file"));
}

#[test]
fn a_zip_file_and_an_npm_package_are_refused() {
    assert_cases(FILES, 3, |name| {
        name == "zip-path" || name.starts_with("npm")
    });
}

#[test]
fn list_shows_each_marketplace() {
    assert_cases(MANAGE, 5, |name| name.starts_with("list"));
}

#[test]
fn remove_takes_a_marketplace_and_its_plugins() {
    assert_cases(MANAGE, 18, |name| name.starts_with("remove"));
}

#[test]
fn update_refreshes_one_marketplace_or_all() {
    let keeps = |name: &str| name.contains("keep");
    assert_cases(MANAGE, 23, |name| name.contains("update") && !keeps(name));
}

/// The pass that updates plugins by itself waits up to ten minutes and ends with the run: the two
/// short runs end before it, and the two long ones, whose reply is held until it is through, differ
/// by `FORCE_AUTOUPDATE_PLUGINS` alone.
#[test]
fn force_autoupdate_plugins_updates_a_plugin_when_updates_are_off() {
    assert_cases(AUTO, 4, |_| true);
}

/// The automatic update is for the user's plugins and those of the project it runs in, and
/// `RYUZI_DISABLE_NONESSENTIAL_TRAFFIC` alone turns it off.
#[test]
fn an_automatic_update_leaves_other_projects_alone() {
    assert_cases(EDGES, 2, |name| name.starts_with("auto"));
}

#[test]
fn keep_on_failure_leaves_the_copy_in_use() {
    assert_cases(MANAGE, 4, |name| name.contains("keep"));
}

/// An install link adds nothing under a name that a marketplace has or that the settings give to
/// another source, and its first line says which.
#[test]
fn an_install_link_takes_no_name_that_is_taken() {
    assert_cases(EDGES, 11, |name| name.starts_with("link"));
}

#[test]
fn an_add_of_a_name_or_source_in_another_case_is_told_apart() {
    assert_cases(EDGES, 3, |name| {
        name.contains("collides") && !name.starts_with("link") || name == "again-case"
    });
}

#[test]
fn an_add_that_cannot_be_declared_stays_added() {
    assert_cases(EDGES, 1, |name| name == "add-broken-settings");
}

/// The comparator says of a marketplace whose folder is gone that it is already on disk, and leaves
/// it so. Ryuzi fetches it again.
#[test]
fn an_add_fetches_what_is_gone_from_the_disk() {
    let fixture = fixture(EDGES);
    let mut cases = fixture["cases"].as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == "again-folder-gone");
    let run = Run::new(&fixture, case.unwrap());
    let did = run.left(run.launch_all());
    let recorded = run.recorded();
    assert_eq!(did.launches[0], recorded.launches[0]);
    assert!(recorded.launches[1].0.contains("already on disk"));
    assert_eq!(did.launches[1], did.launches[0]);
    assert_eq!(did.git, [&recorded.git[..], &recorded.git[..]].concat());
    let manifest = "profile/plugins/marketplaces/c10-market/.ryuzi-plugin/marketplace.json";
    assert!(did.files.contains_key(manifest));
    for file in [
        "profile/settings.json",
        "profile/plugins/known_marketplaces.json",
    ] {
        assert_eq!(did.files[file], recorded.files[file], "{file}");
    }
}

/// A refresh takes the other address when the first fails, and keeps a copy only when there is one.
#[test]
fn update_takes_the_other_address_and_keeps_only_what_is_there() {
    assert_cases(EDGES, 6, |name| name.starts_with("update"));
}

#[test]
fn remove_goes_on_beside_a_file_that_does_not_parse() {
    assert_cases(EDGES, 8, |name| name.starts_with("remove"));
}

/// A server may send the download on to its own origin or to an https address of the web, and to
/// nothing else; the user and password of the address go with the first request only.
#[test]
fn a_redirect_may_not_lead_to_this_computer_or_its_network() {
    assert_cases(EDGES, 13, |name| name.starts_with("url"));
}
