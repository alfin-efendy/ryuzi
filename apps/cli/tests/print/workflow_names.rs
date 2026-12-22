//! The Workflow tool's `name` in print mode, with the packaged binary against the mock Provider:
//! the replay of fixtures/background/workflow-names-print.json (F12 R66, ticket 45). Which
//! workflow files a name finds from the working directory, its ancestors up to the repository
//! root, the profile and a linked worktree (AC1), which folders above the working directory are
//! not read because no record trusts them (AC2), a script's one level of `workflow()` calls (AC3)
//! and the permission rules for `Workflow(<name>)` (AC4).
//!
//! Each case's files are written in a layout of its own folders, with `.claude` read as `.ryuzi`
//! and the profile as `RYUZI_CONFIG_DIR` (ADR 0004 and 0005): the recording's run folder `{run}`
//! is the fresh workspace folder, its `{ws}` a folder `ws` inside it where Ryuzi runs, and `{case}`
//! the fresh folders' own root above it. The comparator's built-in `deep-research` is ticket 55's
//! and is not among Ryuzi's names. A run's end that arrives while the Turn still calls tools is
//! told in that Turn, any other in a Turn of its own: which of the two depends on how fast the run
//! is, so the tool results and the notifications are compared by their call, and the request that
//! told an end only by what holds however fast it came ([`assert_told`]).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::monitor::{bodies, provider};
use super::worktree::{git_environment, path_with_git};
use super::{feed, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use crate::common::FreshDirs;
use serde_json::{json, Value};

/// The names the comparator has built in, which Ryuzi does not have yet (ticket 55).
const BUILT_IN: [&str; 1] = ["deep-research"];

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/workflow-names-print.json"
    ))
    .unwrap()
}

fn case(name: &str) -> Value {
    let cases = recorded()["cases"].as_array().unwrap().clone();
    let found = cases.into_iter().find(|case| case["case"] == name);
    found.unwrap_or_else(|| panic!("no case {name}"))
}

/// The folders of one replay: `{run}`, `{ws}`, `{case}` and the profile.
struct Layout {
    dirs: FreshDirs,
    run: PathBuf,
    ws: PathBuf,
    profile: PathBuf,
}

impl Layout {
    fn new(case: &Value) -> Layout {
        let dirs = FreshDirs::new();
        let run = dirs.workspace.clone();
        let ws = run.join("ws");
        fs::create_dir_all(&ws).unwrap();
        let profile = match case["environment"]["CLAUDE_CONFIG_DIR"].as_str() {
            Some("{profile}") | None => dirs.dir("config").to_path_buf(),
            Some(other) => self_path(other, &run, &ws, dirs.harness(), dirs.dir("config")),
        };
        fs::create_dir_all(&profile).unwrap();
        Layout {
            run,
            ws,
            profile,
            dirs,
        }
    }

    /// A recorded path in this layout, with `.claude` as `.ryuzi`.
    fn path(&self, recorded: &str) -> PathBuf {
        self_path(
            recorded,
            &self.run,
            &self.ws,
            self.dirs.harness(),
            &self.profile,
        )
    }

    /// The home folder the case sets.
    fn home(&self, case: &Value) -> PathBuf {
        self.path(case["environment"]["HOME"].as_str().unwrap())
    }
}

/// `recorded` with its placeholders replaced by these folders and `.claude` by `.ryuzi`.
fn self_path(recorded: &str, run: &Path, ws: &Path, case: &Path, profile: &Path) -> PathBuf {
    let text = recorded.replace(".claude", ".ryuzi");
    let (head, rest) = text.split_once('}').unwrap();
    let base = match head {
        "{ws" => ws,
        "{run" => run,
        "{case" => case,
        "{profile" => profile,
        other => panic!("no folder {other}"),
    };
    let rest = rest.trim_start_matches('\\');
    match rest.is_empty() {
        true => base.to_path_buf(),
        false => base.join(rest),
    }
}

fn forward(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Writes the case's repositories, workflow files, trust records and local settings.
fn seed(case: &Value, layout: &Layout) {
    for repository in case["repositories"].as_array().unwrap() {
        let repository = repository.as_str().unwrap();
        let (path, kind) = repository.rsplit_once(" (").unwrap();
        let git = layout.path(path);
        if kind == "folder)" {
            for folder in ["objects", "refs/heads"] {
                fs::create_dir_all(git.join(folder)).unwrap();
            }
            fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
            let config = "[core]\n\trepositoryformatversion = 0\n\tbare = false\n";
            fs::write(git.join("config"), config).unwrap();
            let admin = git.join("worktrees").join("wt");
            fs::create_dir_all(&admin).unwrap();
            fs::write(admin.join("HEAD"), "ref: refs/heads/wt\n").unwrap();
            fs::write(admin.join("commondir"), "../..\n").unwrap();
        } else {
            let main = layout
                .run
                .join("main")
                .join(".git")
                .join("worktrees")
                .join("wt");
            fs::write(&git, format!("gitdir: {}\n", forward(&main))).unwrap();
        }
    }
    for file in case["files"].as_array().unwrap() {
        let path = layout.path(file["path"].as_str().unwrap());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file["text"].as_str().unwrap()).unwrap();
    }
    let projects: serde_json::Map<String, Value> = case["trustRecords"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| {
            let folder = layout.path(key.as_str().unwrap());
            (forward(&folder), json!({"hasTrustDialogAccepted": true}))
        })
        .collect();
    let state = json!({ "projects": projects });
    fs::write(layout.profile.join(".ryuzi.json"), state.to_string()).unwrap();
    let settings = layout.ws.join(".ryuzi");
    fs::create_dir_all(&settings).unwrap();
    let local = match &case["localSettings"] {
        Value::Null => json!({}),
        settings => settings.clone(),
    };
    fs::write(settings.join("settings.local.json"), local.to_string()).unwrap();
}

/// One replay: the stream's records and what the requests carried, by call.
struct Replayed {
    records: Vec<Value>,
    /// Each tool result by its call: whether it is an error, and its text.
    results: BTreeMap<String, (bool, String)>,
    /// Each run's notification by its call: its status, its summary and its result.
    notes: BTreeMap<String, (String, String, Option<String>)>,
    /// The request that carried each call's result first.
    answered: BTreeMap<String, usize>,
    /// The request that told each run's end first, by its call, and the role of the message.
    told: BTreeMap<String, (usize, String)>,
}

/// The text between `<name>` and `</name>` in `text`.
fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(&format!("<{name}>"))?;
    rest.split_once(&format!("</{name}>"))
        .map(|(inner, _)| inner)
}

/// The recorded case `case` run by Ryuzi in its layout.
fn replay_case(case: &Value) -> Replayed {
    let layout = Layout::new(case);
    seed(case, &layout);
    let mut queue = Vec::new();
    for (n, call) in case["queuedToolUses"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        queue.push(tool_use_script(
            &format!("msg_wf45_{n}"),
            call["id"].as_str().unwrap(),
            "Workflow",
            &call["input"].to_string(),
        ));
    }
    for (n, text) in case["queuedTexts"].as_array().unwrap().iter().enumerate() {
        queue.push(text_script(
            &format!("msg_wf45_text_{n}"),
            text.as_str().unwrap(),
        ));
    }
    let mock = provider(&layout.dirs, &[], &queue);
    let argv: Vec<&str> = (case["argv"].as_array().unwrap().iter())
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let home = layout.home(case);
    fs::create_dir_all(&home).unwrap();
    let mut command = layout.dirs.command(&argv);
    command
        .current_dir(&layout.ws)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("RYUZI_CONFIG_DIR", &layout.profile)
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        // The recording's PATH holds Git's cmd folder: whether the local settings file is
        // tracked decides whether its rules apply in a Workspace print mode does not trust.
        .env("PATH", path_with_git())
        .envs(git_environment(&layout.dirs));
    let output = feed(&mut command, "");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "",
        "{}",
        case["case"]
    );
    assert_eq!(output.status.code(), Some(0));
    let records = (std::str::from_utf8(&output.stdout).unwrap().lines())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let mut results = BTreeMap::new();
    let mut notes = BTreeMap::new();
    let mut answered = BTreeMap::new();
    let mut told = BTreeMap::new();
    for (request, body) in bodies(mock).iter().enumerate() {
        for message in body["messages"].as_array().unwrap() {
            let blocks = match &message["content"] {
                Value::Array(blocks) => blocks.clone(),
                Value::String(text) => vec![json!({"type": "text", "text": text})],
                _ => Vec::new(),
            };
            for block in blocks {
                if block["type"] == "tool_result" {
                    let text = match &block["content"] {
                        Value::String(text) => text.clone(),
                        Value::Array(parts) => (parts.iter())
                            .filter_map(|part| part["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n"),
                        _ => String::new(),
                    };
                    let error = block["is_error"].as_bool().unwrap_or(false);
                    let id = block["tool_use_id"].as_str().unwrap().to_owned();
                    answered.entry(id.clone()).or_insert(request);
                    results.insert(id, (error, text));
                }
                let Some(text) = block["text"].as_str() else {
                    continue;
                };
                for note in text.split("<task-notification>").skip(1) {
                    let id = tag(note, "tool-use-id").unwrap().to_owned();
                    let said = |name| tag(note, name).unwrap_or_default().to_owned();
                    let result = tag(note, "result").map(str::to_owned);
                    let role = message["role"].as_str().unwrap().to_owned();
                    told.entry(id.clone()).or_insert((request, role));
                    notes.insert(id, (said("status"), said("summary"), result));
                }
            }
        }
    }
    Replayed {
        records,
        results,
        notes,
        answered,
        told,
    }
}

/// The recorded tool results, by call.
fn recorded_results(case: &Value) -> BTreeMap<String, (bool, String)> {
    let results = case["expect"]["toolResults"].as_array().unwrap();
    (results.iter())
        .map(|result| {
            let id = result["tool_use_id"].as_str().unwrap().to_owned();
            let text = result["content"].as_str().unwrap().to_owned();
            (id, (result["is_error"].as_bool().unwrap(), text))
        })
        .collect()
}

/// The recorded notifications, by call.
fn recorded_notes(case: &Value) -> BTreeMap<String, (String, String, Option<String>)> {
    let notes = case["expect"]["notifications"].as_array().unwrap();
    (notes.iter())
        .map(|note| {
            let said = |name: &str| note[name].as_str().unwrap_or_default().to_owned();
            let result = note["result"].as_str().map(str::to_owned);
            (
                said("tool-use-id"),
                (said("status"), said("summary"), result),
            )
        })
        .collect()
}

/// A recorded list of available names without the comparator's built-in ones.
fn without_built_in(text: &str) -> String {
    let mut text = text.to_owned();
    for name in BUILT_IN {
        text = text.replace(&format!("{name}, "), "").replace(name, "");
    }
    text
}

/// The result's text a launch gives names its summary; a refusal's text is compared by what it
/// is: the recorded not-found text with the names there are, the recorded review and rule texts
/// exactly, and the first sentence of a file's control character, of an invalid script and of a
/// clock read.
fn assert_result(name: &str, id: &str, recorded: &(bool, String), got: &(bool, String)) {
    assert_eq!(got.0, recorded.0, "{name} {id}: is_error; got {}", got.1);
    let (recorded, got) = (&recorded.1, &got.1);
    if let Some(summary) = recorded
        .strip_prefix("Workflow launched in background. Task ID: ")
        .and_then(|rest| rest.lines().nth(1))
    {
        let summary = summary.strip_prefix("Summary: ").unwrap();
        assert!(got.contains(summary), "{name} {id}: {summary:?} in {got}");
        return;
    }
    let exact = [
        "Workflow \"",
        "Review dynamic workflow",
        "Workflow marker blocked",
    ];
    let first_sentences = [
        "<tool_use_error>The file of workflow \"ctl\" contains a control character that an \
         approval prompt cannot show",
        "<tool_use_error>Invalid workflow script: ",
        "<tool_use_error>Workflow scripts must be deterministic: ",
    ];
    let unmarked = recorded.trim_start_matches("<tool_use_error>");
    if exact.iter().any(|start| unmarked.starts_with(start)) {
        assert_eq!(*got, without_built_in(recorded), "{name} {id}");
    } else if let Some(start) = first_sentences.iter().find(|s| recorded.starts_with(**s)) {
        assert!(got.starts_with(start), "{name} {id}: {got}");
        assert!(got.ends_with("</tool_use_error>"), "{name} {id}: {got}");
    } else {
        panic!("{name} {id}: no rule for {recorded}");
    }
}

/// The recorded notifications of `case` against Ryuzi's: the same calls, statuses and results;
/// a completed run's summary as recorded, a failed one's up to its cause.
fn assert_notes(name: &str, recorded: &Value, replayed: &Replayed) {
    let expected = recorded_notes(recorded);
    let calls: Vec<&String> = replayed.notes.keys().collect();
    assert_eq!(calls, expected.keys().collect::<Vec<_>>(), "{name}");
    for (id, (status, summary, result)) in &expected {
        let got = &replayed.notes[id];
        assert_eq!(&got.0, status, "{name} {id}");
        assert_eq!(&got.2, result, "{name} {id}");
        match summary.split_once(" failed: ") {
            Some((head, _)) => {
                assert!(
                    got.1.starts_with(&format!("{head} failed: ")),
                    "{name} {id}: {}",
                    got.1
                )
            }
            None => assert_eq!(&got.1, summary, "{name} {id}"),
        }
    }
}

/// When each run's end was told, as far as the recording gives it for a run of any speed: after the
/// request with its launch's result, in a message of role system within the Turn, and in a Turn of
/// its own, as a user message, for the run the Turn's last call launched.
fn assert_told(name: &str, replayed: &Replayed) {
    let last = replayed.answered.values().max();
    for (id, (request, role)) in &replayed.told {
        let answered = &replayed.answered[id];
        assert!(request > answered, "{name} {id}: told with its launch");
        let expected = match Some(request) > last {
            true => "user",
            false => "system",
        };
        assert_eq!(role, expected, "{name} {id}");
    }
}

/// The permission denials of the stream's result records, as recorded.
fn assert_denials(name: &str, recorded: &Value, replayed: &Replayed) {
    let denials = |results: Vec<&Value>| -> Vec<Value> {
        (results.into_iter())
            .flat_map(|result| {
                result["permission_denials"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
            })
            .collect()
    };
    // The recorded result records keep their members, not their type.
    let results = (replayed.records.iter()).filter(|record| record["type"] == "result");
    let expected = recorded["expect"]["resultRecords"].as_array().unwrap();
    assert_eq!(
        denials(results.collect()),
        denials(expected.iter().collect()),
        "{name}"
    );
}

/// The recorded case `name` replayed and compared in full: its tool results, notifications and
/// denials.
fn matches_recording(name: &str) -> Replayed {
    let recorded = case(name);
    let replayed = replay_case(&recorded);
    let expected = recorded_results(&recorded);
    let calls: Vec<&String> = replayed.results.keys().collect();
    assert_eq!(calls, expected.keys().collect::<Vec<_>>(), "{name}");
    for (id, result) in &expected {
        assert_result(name, id, result, &replayed.results[id]);
    }
    assert_notes(name, &recorded, &replayed);
    assert_told(name, &replayed);
    assert_denials(name, &recorded, &replayed);
    replayed
}

// AC1: which files a name finds, and which one wins.

/// n-repo-trusted: the nearest project's file wins over the repository root's and the user's; a
/// nearer copy whose body does not parse leaves the farther one; a project's file wins over the
/// user's; a file whose meta is not first or has no name, a nested file, .mjs, .cjs and .ts
/// files and the folder above the repository root hold none, as the unknown name's list shows;
/// a malformed body is refused when it is called, a control character in a named file with
/// code 17's first sentence, and a named script that calls Math.random() launches and fails as
/// it runs.
#[test]
fn the_nearest_valid_file_of_a_name_runs() {
    matches_recording("n-repo-trusted");
}

/// n-worktree: a linked worktree is a repository root of its own, and its main checkout's
/// workflows are not read.
#[test]
fn a_linked_worktree_does_not_read_its_main_checkout() {
    matches_recording("n-worktree");
}

/// n-home: the home folder's own workflows are not read, however near.
#[test]
fn the_home_folder_is_not_read() {
    matches_recording("n-home");
}

// AC2: the folders above the working directory that no record trusts.

/// n-repo-untrusted: the repository root above the trusted working directory has no record of
/// its own: its workflows are not read, those of the working directory and the user are.
#[test]
fn an_untrusted_repository_root_is_not_read() {
    matches_recording("n-repo-untrusted");
}

/// n-folders-untrusted: outside a repository, every untrusted folder above the working
/// directory is skipped.
#[test]
fn untrusted_folders_above_the_working_directory_are_not_read() {
    matches_recording("n-folders-untrusted");
}

/// n-profile-ancestor: the profile in an untrusted folder's `.ryuzi` is still read, as the
/// user's.
#[test]
fn the_profile_is_read_even_in_an_untrusted_folder() {
    matches_recording("n-profile-ancestor");
}

// AC3: one level of child workflows.

/// c-child: an inline script's `workflow('child-a', args)` returns the child's value; an
/// unknown child's name rejects with the recorded text and the names there are; a child's own
/// `workflow()` call rejects, caught in the child or passed on as its error, in Ryuzi's words
/// carrying the facts of the recorded ones (workflow(), a child workflow, one level); a named
/// workflow run at the top level calls its child.
#[test]
fn a_script_calls_named_children_one_level_deep() {
    let recorded = case("c-child");
    let replayed = replay_case(&recorded);
    let expected = recorded_notes(&recorded);
    assert_eq!(
        replayed.notes.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>()
    );
    let named = &replayed.notes["toolu_wf45_2"];
    assert_eq!(named, &expected["toolu_wf45_2"]);
    let parent = &replayed.notes["toolu_wf45_1"];
    let (status, summary, result) = &expected["toolu_wf45_1"];
    assert_eq!((&parent.0, &parent.1), (status, summary));
    let value = |text: &Option<String>| -> Value {
        serde_json::from_str(text.as_deref().unwrap()).unwrap()
    };
    let (got, want) = (value(&parent.2), value(result));
    assert_eq!(got["a"], want["a"]);
    assert_eq!(
        got["unknown"].as_str().unwrap(),
        without_built_in(want["unknown"].as_str().unwrap())
    );
    for (key, start) in [("deep", "nested-refused: "), ("deepThrow", "threw: ")] {
        let text = got[key].as_str().unwrap();
        assert!(want[key].as_str().unwrap().starts_with(start));
        assert!(text.starts_with(start), "{key}: {text}");
        for fact in ["workflow()", "child workflow", "one level"] {
            assert!(text.contains(fact), "{key}: {fact:?} in {text}");
        }
    }
}

// AC4: the permission rules for a name.

/// The permission cases: allow, ask and deny rules for `Workflow(<name>)`, no rule, a rule for
/// another name, rules for the name beside an allow rule for the whole tool, a name beside an
/// inline script of another name (its file's script runs) and an unknown name under an allow
/// rule for it (the not-found text, no denial). Each refusal lists one denial and starts no run.
#[test]
fn the_rules_for_a_name_decide_its_call_as_recorded() {
    for name in [
        "p-name-none",
        "p-name-allow",
        "p-name-ask",
        "p-name-deny",
        "p-name-other",
        "p-deny-whole-allow",
        "p-ask-whole-allow",
        "p-mismatch-rule",
        "p-mismatch-whole",
        "p-unknown-allow",
    ] {
        matches_recording(name);
    }
}
