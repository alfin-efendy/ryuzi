//! `plugin marketplace add` against its recordings (f10-extensions-and-hooks R55): each case
//! seeds a fresh profile and workspace as the comparator's run was seeded, launches the packaged
//! binary with the recorded arguments and compares stdout, stderr, the exit status and the files
//! left, with the comparator's names in Ryuzi's (ADR 0003, ADR 0004, ADR 0005, ADR 0046).

#![cfg(windows)]

mod common;

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime};

use common::json::{quote, Json};
use common::plugin::ryuzi_names;
use common::FreshDirs;

/// Fresh directories whose workspace is trusted.
fn trusted() -> FreshDirs {
    let dirs = FreshDirs::new();
    let key = dirs.workspace.to_string_lossy().replace('\\', "/");
    fs::write(
        dirs.dir("config").join(".ryuzi.json"),
        format!(
            "{{\"projects\": {{{}: {{\"hasTrustDialogAccepted\": true}}}}}}",
            quote(&key)
        ),
    )
    .unwrap();
    dirs
}

/// What a launch with `argv` printed: stdout, stderr and the exit status. As in the recordings,
/// no `XDG_CONFIG_HOME` names another place for the git ignore file, stdin is closed at once and
/// no variable says the terminal shows Unicode.
fn launch(dirs: &FreshDirs, argv: &[String]) -> (String, String, i64) {
    let mut command = dirs.command(argv);
    command
        .env_remove("XDG_CONFIG_HOME")
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .envs(dirs.git_guard())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("launch the packaged binary");
    let _ = child.stdin.take().unwrap().write_all(b"");
    let output = child.wait_with_output().unwrap();
    (
        shown(dirs, &String::from_utf8(output.stdout).unwrap()),
        shown(dirs, &String::from_utf8(output.stderr).unwrap()),
        output.status.code().expect("an exit status").into(),
    )
}

/// The paths of a run that the recordings name by a placeholder.
fn places(dirs: &FreshDirs) -> [(&'static str, PathBuf); 3] {
    [
        ("{ws}", dirs.workspace.clone()),
        ("{profileDir}", dirs.dir("config").to_path_buf()),
        ("{home}", dirs.harness().to_path_buf()),
    ]
}

/// A run's text with its paths as placeholders, and each time as `{isoTime}`.
fn shown(dirs: &FreshDirs, text: &str) -> String {
    let mut text = text.to_owned();
    for (name, path) in places(dirs) {
        let path = path.to_string_lossy();
        text = text
            .replace(&path.replace('\\', "\\\\"), name)
            .replace(&*path, name);
    }
    // 2026-01-01T00:00:00.000Z
    let shape = |at: &str| {
        at.len() == 24
            && at.bytes().enumerate().all(|(i, byte)| match i {
                4 | 7 => byte == b'-',
                10 => byte == b'T',
                13 | 16 => byte == b':',
                19 => byte == b'.',
                23 => byte == b'Z',
                _ => byte.is_ascii_digit(),
            })
    };
    let mut at = 0;
    while at < text.len() {
        if text.get(at..at + 24).is_some_and(shape) {
            text.replace_range(at..at + 24, "{isoTime}");
        }
        at += 1;
    }
    text
}

/// A recording's seed or argument with this run's paths; a path inside a JSON string, which the
/// recording follows with an escaped backslash, is escaped.
fn placed(dirs: &FreshDirs, text: &str) -> String {
    let mut text = ryuzi_names(text).replace("{isoTime}", "2026-01-01T00:00:00.000Z");
    text = text.replace("{seedTime}", "2026-01-01T00:00:00.000Z");
    let forward = dirs.workspace.to_string_lossy().replace('\\', "/");
    text = text.replace("{wsFwd}", &forward);
    for (name, path) in places(dirs) {
        let path = path.to_string_lossy();
        text = text
            .replace(
                &format!("{name}\\\\"),
                &format!("{}\\\\", path.replace('\\', "\\\\")),
            )
            .replace(name, &path);
    }
    text
}

/// The comparator's words with Ryuzi's names.
fn ryuzis(text: &str) -> String {
    ryuzi_names(text)
        .replace(".claude/", ".ryuzi/")
        .replace(".claude\\", ".ryuzi\\")
        .replace("Claude Code", "Ryuzi")
        .replace("claude plugin ", "ryuzi plugin ")
        .replace("claude.ai account", "hosted account")
}

/// Where the recording's file `name` is in this run.
fn path_of(dirs: &FreshDirs, name: &str) -> PathBuf {
    let name = ryuzi_names(name);
    let (top, rest) = name.split_once('/').unwrap();
    match top {
        "ws" => dirs.workspace.join(rest.replace(".claude/", ".ryuzi/")),
        "profile" => dirs.dir("config").join(rest),
        ".config" => dirs.dir("home").join(".config").join(rest),
        _ => panic!("unknown place {name}"),
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Every file of the run's workspace, profile and `.config`, but the trust record.
fn files(dirs: &FreshDirs) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for root in [
        dirs.workspace.clone(),
        dirs.dir("config").to_path_buf(),
        dirs.dir("home").join(".config"),
    ] {
        if !root.is_dir() {
            continue;
        }
        for entry in common::entries_of(&root) {
            let path = root.join(&entry);
            if path.is_file() && entry != ".ryuzi.json" {
                let bytes = fs::read(&path).unwrap();
                found.push((path, String::from_utf8_lossy(&bytes).into_owned()));
            }
        }
    }
    found
}

/// Writes the directory marketplace of the project-install recording into `workspace/folder`.
fn market(dirs: &FreshDirs, folder: &str) {
    let fixture = common::fixture("extensions/plugin-marketplace-project-install-bytes-print.json");
    let Json::Object(files) = &fixture["contributions"]["market"] else {
        panic!("no market")
    };
    for (name, text) in files {
        let relative = ryuzi_names(name.strip_prefix("market/").unwrap());
        write(&dirs.workspace.join(folder).join(relative), text.str());
    }
}

/// The text a recording gives as `value`: itself, or `as in fixtures/{file}#{pointer}`.
fn referred(value: &Json) -> String {
    let text = value.str();
    let Some(reference) = text.strip_prefix("as in fixtures/") else {
        return text.to_owned();
    };
    let (file, pointer) = reference.split_once('#').unwrap();
    let fixture = common::fixture(file);
    let found = pointer
        .split('/')
        .skip(1)
        .fold(&fixture, |found, part| match found {
            Json::Array(items) => &items[part.parse::<usize>().unwrap()],
            _ => &found[part],
        });
    found.str().to_owned()
}

/// `value` as a number of characters.
fn count(value: &Json) -> usize {
    value.integer().try_into().unwrap()
}

/// The characters of `line` in the recording's half-open `offset`, moved left by `shift`.
fn at(line: &str, offset: &Json, shift: usize) -> String {
    let (from, to) = (count(&offset[0]) - shift, count(&offset[1]) - shift);
    line.chars().skip(from).take(to - from).collect()
}

/// What the recording's `{prefix, omitted: {length, markers}}` says of `text`: it starts with the
/// prefix, and as much again as was omitted follows, with the markers. `renamed` is how many
/// characters Ryuzi's names are shorter in the omitted part.
fn assert_omitted(text: &str, expect: &Json, renamed: usize) {
    let prefix = ryuzis(expect["prefix"].str());
    let rest = text
        .strip_prefix(&prefix)
        .unwrap_or_else(|| panic!("{text:?} does not start with {prefix:?}"));
    let omitted = &expect["omitted"];
    assert_eq!(
        rest.chars().count(),
        count(&omitted["length"]) - renamed,
        "{rest:?}"
    );
    for marker in omitted["markers"].strings() {
        assert!(rest.contains(&ryuzis(&marker)), "{marker:?} in {rest:?}");
    }
}

/// The guidance that ends the warning of a settings file that does not load, in Ryuzi's words.
/// The four recordings give its length and one marker; the options recording gives it whole.
fn guidance(expect: &Json) -> String {
    let options = common::fixture("extensions/plugin-marketplace-add-options-print.json");
    let case = options["cases"]
        .array()
        .iter()
        .find(|case| case["name"].str() == "more-project-array-again")
        .unwrap();
    let stdout = case["launches"][0]["stdoutUtf8"].str();
    let (_, guidance) = stdout
        .split_once("(it is not a JSON object)")
        .expect("the warning");
    let guidance = guidance.strip_suffix('\n').unwrap();
    assert_eq!(guidance.chars().count(), count(&expect["length"]));
    assert_eq!(
        count(&expect["offset"][1]) - count(&expect["offset"][0]),
        count(&expect["length"])
    );
    for marker in expect["markers"].strings() {
        assert!(guidance.contains(&marker));
    }
    ryuzis(guidance)
}

/// Compares stdout with the recording's first line and, if it has one, its warning.
fn assert_stdout(stdout: &str, expect: &Json) {
    let lines: Vec<&str> = stdout.split_inclusive('\n').collect();
    let mut expected = 0;
    if let Some(first) = expect.get("stdoutUtf8") {
        assert_eq!(lines[0], ryuzis(&referred(first)));
        expected = 1;
    }
    if let Some(warning) = expect.get("warning") {
        assert_eq!(count(&warning["line"]), 2);
        assert_eq!(
            lines[1],
            format!(
                "{}{}\n",
                ryuzis(warning["prefix"].str()),
                guidance(&warning["guidance"])
            )
        );
        expected = 2;
    }
    assert_eq!(lines.len(), expected, "{stdout:?}");
}

/// What a case's launches did: the streams and exit status of each, the files they created or
/// changed, those they removed, and which of the plugin folders are there.
#[derive(Debug, PartialEq)]
struct Outcome {
    launches: Vec<(String, String, i64)>,
    written: Vec<(PathBuf, String)>,
    removed: Vec<PathBuf>,
    folders: Vec<String>,
}

/// Seeds a fresh profile and workspace as `case` of `fixture` was seeded and runs its launches:
/// what Ryuzi did, and what the recording says in Ryuzi's names.
fn replay(fixture: &Json, case: &Json) -> (Outcome, Outcome) {
    let dirs = trusted();
    let wide = case.get("seedEncoding").map(Json::str) == Some("utf-16le");
    for (source, wide) in [
        (&fixture["contributions"]["markets"], false),
        (&case["seed"], wide),
    ] {
        let Json::Object(seed) = source else {
            panic!("no files")
        };
        for (file, text) in seed {
            let (path, text) = (path_of(&dirs, file), placed(&dirs, text.str()));
            write(&path, &text);
            if wide {
                let units = text.encode_utf16();
                fs::write(&path, units.flat_map(u16::to_le_bytes).collect::<Vec<u8>>()).unwrap();
            }
        }
    }
    // The recorded runs' "nothing", "empty" and "note.txt" are not all seeded files.
    if case["name"].str() == "more-json-empty" {
        fs::create_dir(dirs.workspace.join("empty")).unwrap();
    }
    let before = files(&dirs);
    let (mut did, mut recorded) = (Vec::new(), Vec::new());
    for expect in case["launches"].array() {
        let argv: Vec<String> = expect["argv"]
            .strings()
            .iter()
            .map(|word| placed(&dirs, word))
            .collect();
        did.push(launch(&dirs, &argv));
        recorded.push((
            ryuzis(expect["stdoutUtf8"].str()),
            ryuzis(expect["stderrUtf8"].str()),
            expect["exitCode"].integer(),
        ));
    }
    let expect = &case["expect"];
    let Json::Object(written) = &expect["written"] else {
        panic!("no files")
    };
    let mut changed: Vec<(PathBuf, String)> = files(&dirs)
        .into_iter()
        .filter(|file| !before.contains(file))
        .map(|(path, text)| (path, shown(&dirs, &text)))
        .collect();
    let mut written: Vec<(PathBuf, String)> = written
        .iter()
        .map(|(file, text)| (path_of(&dirs, file), ryuzis(text.str())))
        .collect();
    changed.sort();
    written.sort();
    let known = before.iter().map(|(path, _)| path.clone());
    let folders = ["profile/plugins", "profile/plugins/marketplaces"];
    let there = |folder: &&str| path_of(&dirs, folder).is_dir();
    let did = Outcome {
        launches: did,
        written: changed,
        removed: known.filter(|path| !path.is_file()).collect(),
        folders: folders.into_iter().filter(there).map(Into::into).collect(),
    };
    let removed = expect["removed"].strings();
    let recorded = Outcome {
        launches: recorded,
        written,
        removed: removed.iter().map(|file| path_of(&dirs, file)).collect(),
        folders: expect["folders"].strings(),
    };
    (did, recorded)
}

/// The options recording's cases of `group`, each compared whole.
fn assert_options(group: &str, cases: usize) {
    let fixture = common::fixture("extensions/plugin-marketplace-add-options-print.json");
    let mut compared = 0;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        if group_of(name) != group {
            continue;
        }
        compared += 1;
        let (did, mut recorded) = replay(&fixture, case);
        // Ryuzi fetches nothing (f10-extensions-and-hooks R56), so a source it would have to
        // fetch is refused in its own words; the recording's are a failed fetch's.
        if name == "link-unreachable" {
            recorded.launches[0].1 =
                "× Failed to add marketplace: Ryuzi does not fetch a marketplace from an \
                 address; it adds one only from a folder\n"
                    .to_owned();
        }
        assert_eq!(did, recorded, "{name}");
    }
    assert_eq!(compared, cases, "{group}");
}

/// The cases of plugin-marketplace-add-forms-print.json that Ryuzi answers otherwise. The gap of
/// f10-extensions-and-hooks R55 in the ledger names them.
const OTHERWISE: [&str; 15] = [
    // A marketplace from a file (R56).
    "form-manifest-file",
    // Words the form does not take are an unsupported invocation.
    "form-empty",
    "form-two",
    "form-none",
    "form-dashes",
    "form-bogus",
    "form-json-value",
    "resolve-empty",
    "resolve-dash-owner",
    // `additionalMarketplaces` is not read as `extraKnownMarketplaces`.
    "user-alias",
    "user-both",
    // The vendor's own marketplaces (R69, withdrawn).
    "resolve-official",
    // Another marketplace's unknown keys stay; the comparator drops them.
    "add-marketplaces",
    // A hook's keys keep their order, and `permissions` is not checked against the schema.
    "add-hooks",
    "add-permissions-invalid",
];

/// plugin-marketplace-add-forms-print.json: spellings of the source, settings files of other
/// encodings and shapes, the order of their keys below the top level, and link sources the
/// options recording leaves out.
#[test]
fn the_forms_recording_matches_but_for_the_named_cases() {
    let fixture = common::fixture("extensions/plugin-marketplace-add-forms-print.json");
    let mut wrong = Vec::new();
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let (did, recorded) = replay(&fixture, case);
        if (did == recorded) == OTHERWISE.contains(&name) {
            wrong.push(format!("{name}\n   did {did:?}\n  want {recorded:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(fixture["cases"].array().len(), 67);
}

/// Which test compares the options recording's case `name`.
fn group_of(name: &str) -> &'static str {
    let scope_refused = ["scope-case", "scope-empty", "scope-missing"];
    let user = [
        "scope-user",
        "scope-project-then-user",
        "scope-project-moved-user",
        "more-plain-missing",
        "more-plain-bare",
    ];
    if name.contains("resolve") {
        "resolve"
    } else if name.contains("link") {
        "link"
    } else if name.contains("json") {
        "json"
    } else if name.contains("unknown") || scope_refused.contains(&name) {
        "scope-refused"
    } else if name.contains("local") {
        "local"
    } else if user.contains(&name) {
        "user"
    } else {
        "project"
    }
}

#[test]
fn scope_user_declares_in_the_user_settings() {
    assert_options("user", 5);
}

#[test]
fn scope_project_declares_in_the_project_settings() {
    assert_options("project", 14);
}

#[test]
fn scope_local_declares_in_the_local_settings() {
    assert_options("local", 5);
}

#[test]
fn an_unknown_scope_is_refused() {
    assert_options("scope-refused", 5);
}

#[test]
fn json_ends_with_the_result_line() {
    assert_options("json", 22);
}

#[test]
fn from_link_prints_one_line_for_an_added_marketplace() {
    assert_options("link", 13);
}

#[test]
fn resolve_only_names_the_marketplace_a_link_would_reuse() {
    assert_options("resolve", 30);
}

/// plugin-marketplace-schema-print.json: all 18 names and manifests the schema and the add
/// refuse, each with its progress line, its issues and nothing written but the empty
/// marketplaces folder.
#[test]
fn every_case_of_the_schema_recording_matches() {
    let fixture = common::fixture("extensions/plugin-marketplace-schema-print.json");
    let mut compared = 0;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let dirs = trusted();
        market(&dirs, "market");
        let manifest = dirs
            .workspace
            .join("market")
            .join(".ryuzi-plugin")
            .join("marketplace.json");
        let text = match (
            case["contributions"].get("manifest"),
            case["contributions"].get("name"),
        ) {
            (Some(manifest), _) => manifest.to_text(),
            (None, Some(market)) => fs::read_to_string(&manifest).unwrap().replacen(
                "\"c10-market\"",
                &market.to_text(),
                1,
            ),
            (None, None) => panic!("{name}: no contribution"),
        };
        fs::write(&manifest, text).unwrap();
        let settings = dirs.dir("config").join("settings.json");
        let seeded = fixture["contributions"]["userSettings"].str();
        fs::write(&settings, seeded).unwrap();

        let argv = fixture["argv"].strings();
        let (stdout, stderr, code) = launch(&dirs, &argv);
        let expect = &case["expect"];
        assert_eq!(stdout, expect["stdoutUtf8"].str(), "{name}");
        assert_eq!(code, expect["exitCode"].integer(), "{name}");
        match expect.get("stderrUtf8") {
            Some(whole) => assert_eq!(stderr, ryuzis(whole.str()), "{name}"),
            None => {
                let line = stderr.strip_suffix('\n').unwrap();
                assert!(!line.contains('\n'), "{name}: {line}");
                let issues = expect["issues"].array();
                if issues.is_empty() {
                    assert_omitted(line, &expect["stderr"], 0);
                } else {
                    let prefix = ryuzis(expect["stderr"]["prefix"].str());
                    let rest = line
                        .strip_prefix(&prefix)
                        .unwrap_or_else(|| panic!("{name}: {line}"));
                    assert_issues(rest, issues, name);
                }
            }
        }
        assert_eq!(fs::read_to_string(&settings).unwrap(), seeded, "{name}");
        let plugins: Vec<String> = dirs
            .entries("config")
            .into_iter()
            .filter(|entry| entry.starts_with("plugins/"))
            .collect();
        assert_eq!(plugins, ["plugins/", "plugins/marketplaces/"], "{name}");
        compared += 1;
    }
    assert_eq!(compared, 18);
}

/// The schema's issues after the refusal's prefix: in the recorded order, each with its member,
/// separated by a comma and a space.
fn assert_issues(mut rest: &str, issues: &[Json], name: &str) {
    for (index, issue) in issues.iter().enumerate() {
        if index > 0 {
            rest = rest
                .strip_prefix(", ")
                .unwrap_or_else(|| panic!("{name}: {rest}"));
        }
        rest = rest
            .strip_prefix(&format!("{}: ", issue["member"].str()))
            .unwrap_or_else(|| panic!("{name}: {rest}"));
        rest = match issue.get("text") {
            Some(text) => rest
                .strip_prefix(&ryuzis(text.str()))
                .unwrap_or_else(|| panic!("{name}: {rest}")),
            None => {
                let prefix = issue["prefix"].str();
                let length = prefix.len() + count(&issue["omitted"]["length"]);
                let (text, after) = rest.split_at(length);
                assert!(text.starts_with(prefix), "{name}: {text}");
                for marker in issue["omitted"]["markers"].strings() {
                    assert!(text.contains(&marker), "{name}: {text}");
                }
                after
            }
        };
    }
    assert_eq!(rest, "", "{name}");
}

/// The bytes and modification time of a file, if it is there.
fn state(path: &Path) -> Option<(Vec<u8>, SystemTime)> {
    let bytes = fs::read(path).ok()?;
    Some((bytes, fs::metadata(path).unwrap().modified().unwrap()))
}

/// Moves every file's modification time into the past, so that a write shows.
fn age(dirs: &FreshDirs) {
    let past = SystemTime::now() - Duration::from_secs(3600);
    for (path, _) in files(dirs) {
        let file = File::options().write(true).open(path).unwrap();
        file.set_modified(past).unwrap();
    }
}

/// A JSON file of the run.
fn json_of(path: &Path) -> Json {
    Json::parse(&fs::read_to_string(path).unwrap())
}

fn keys(value: &Json) -> Vec<String> {
    match value {
        Json::Object(members) => members.iter().map(|(name, _)| name.clone()).collect(),
        other => panic!("not an object: {other:?}"),
    }
}

/// The record `known_marketplaces.json` has for c10-market: its path and install folder.
fn assert_known(dirs: &FreshDirs, path: &str, install: &str) -> String {
    let known = json_of(&dirs.dir("config").join("plugins/known_marketplaces.json"));
    assert_eq!(keys(&known), ["c10-market"]);
    let entry = &known["c10-market"];
    assert_eq!(keys(entry), ["source", "installLocation", "lastUpdated"]);
    assert_eq!(keys(&entry["source"]), ["source", "path"]);
    assert_eq!(entry["source"]["source"].str(), "directory");
    assert_eq!(entry["source"]["path"].str(), placed(dirs, path));
    assert_eq!(entry["installLocation"].str(), placed(dirs, install));
    entry["lastUpdated"].str().to_owned()
}

/// plugin-marketplace-add-rewrites-print.json: an add over user settings of other forms, and the
/// same marketplace added from another folder and again. The watcher events the recording lists
/// are the comparator's locks and temporary files; of them only the order of the two files is
/// compared.
#[test]
fn every_case_of_the_rewrites_recording_matches() {
    let fixture = common::fixture("extensions/plugin-marketplace-add-rewrites-print.json");
    let mut compared = 0;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let dirs = trusted();
        market(&dirs, "market");
        let settings = dirs.dir("config").join("settings.json");
        fs::write(&settings, case["userSettings"].str()).unwrap();
        compared += 1;
        if let Some(expect) = case.get("expect") {
            age(&dirs);
            let before = state(&settings).unwrap();
            let (stdout, stderr, code) = launch(&dirs, &case["argv"].strings());
            let after = state(&settings).unwrap();
            assert_stdout(&stdout, expect);
            assert_eq!(stderr, ryuzis(expect["stderrUtf8"].str()), "{name}");
            assert_eq!(code, expect["exitCode"].integer(), "{name}");
            let files = &expect["files"];
            assert_eq!(
                shown(&dirs, std::str::from_utf8(&after.0).unwrap()),
                files["userSettings"].str(),
                "{name}"
            );
            assert_eq!(before.0 != after.0, files["bytesChanged"].bool(), "{name}");
            assert_eq!(before.1 != after.1, files["mtimeChanged"].bool(), "{name}");
            assert_known(&dirs, r"{ws}\market", r"{ws}\market");
            let known = state(&dirs.dir("config").join("plugins/known_marketplaces.json"));
            if files["mtimeChanged"].bool() {
                assert!(
                    known.unwrap().1 <= after.1,
                    "{name}: the record comes first"
                );
            }
            continue;
        }
        market(&dirs, "second");
        let known = dirs.dir("config").join("plugins/known_marketplaces.json");
        let mut times: Vec<(String, String)> = Vec::new();
        for recorded in case["launches"].array() {
            age(&dirs);
            let (settings_before, known_before) = (state(&settings), state(&known));
            let argv: Vec<String> = recorded["argv"]
                .strings()
                .iter()
                .map(|word| placed(&dirs, word))
                .collect();
            let (stdout, stderr, code) = launch(&dirs, &argv);
            assert_eq!(stderr, "", "{name}: {argv:?}");
            assert_eq!(code, recorded["exitCode"].integer(), "{name}: {argv:?}");
            let lines: Vec<&str> = stdout.lines().collect();
            assert_eq!(lines[0], referred(&recorded["stdoutUtf8"]).trim_end());
            match recorded.get("stdout") {
                Some(more) => {
                    assert_eq!(lines.len(), 3);
                    assert_eq!(lines[1], more[0]["text"].str());
                    assert_eq!(lines[2].chars().count(), count(&more[1]["length"]));
                    for marker in more[1]["omitted"]["markers"].strings() {
                        assert!(lines[2].contains(&marker));
                    }
                }
                None => assert_eq!(lines.len(), 1),
            }
            if let Some(again) = recorded.get("alreadyOnDisk") {
                assert_eq!(lines[0].chars().count(), count(&again["length"]));
                assert_eq!(at(lines[0], &again["offset"], 0), "already on disk");
            }
            let files = &recorded["files"];
            let updated = assert_known(
                &dirs,
                files["sourcePath"].str(),
                files["installLocation"].str(),
            );
            times.push((files["lastUpdated"].str().to_owned(), updated));
            let user = json_of(&settings);
            assert_eq!(keys(&user), files["userSettingsKeys"].strings());
            assert_eq!(
                user["extraKnownMarketplaces"]["c10-market"]["source"]["path"].str(),
                placed(&dirs, files["settingsSourcePath"].str())
            );
            let (settings_after, known_after) = (state(&settings), state(&known));
            let bytes = |state: &Option<(Vec<u8>, SystemTime)>| {
                state.as_ref().map(|(bytes, _)| bytes.clone())
            };
            let time = |state: &Option<(Vec<u8>, SystemTime)>| state.as_ref().map(|s| s.1);
            for (changed, expected) in [
                (
                    bytes(&settings_before) != bytes(&settings_after),
                    "settingsBytesChanged",
                ),
                (
                    time(&settings_before) != time(&settings_after),
                    "settingsMtimeChanged",
                ),
                (
                    bytes(&known_before) != bytes(&known_after),
                    "knownBytesChanged",
                ),
                (
                    time(&known_before) != time(&known_after),
                    "knownMtimeChanged",
                ),
            ] {
                assert_eq!(changed, files[expected].bool(), "{argv:?}: {expected}");
            }
        }
        // {isoTime1} and {isoTime2} differ, and a reuse is the same time.
        for (label, time) in &times {
            for (other_label, other_time) in &times {
                assert_eq!(label == other_label, time == other_time, "{times:?}");
            }
        }
    }
    assert_eq!(compared, 5);
}

/// The marketplace c10-market as added before: `known_marketplaces.json` and the user settings
/// of plugin-cache-name-forms-print.json.
fn seed_known(dirs: &FreshDirs, with_settings: bool) {
    let fixture = common::fixture("extensions/plugin-cache-name-forms-print.json");
    let known = &fixture["contributions"]["known"];
    write(
        &dirs.dir("config").join("plugins/known_marketplaces.json"),
        &placed(dirs, known["plugins/known_marketplaces.json"].str()),
    );
    if with_settings {
        write(
            &dirs.dir("config").join("settings.json"),
            &placed(dirs, known["settings.json"].str()),
        );
    }
}

/// The install record of c10-plugin 1.0.0 and its copy in the cache.
fn assert_installed(dirs: &FreshDirs, scope: &str) {
    let installed = json_of(&dirs.dir("config").join("plugins/installed_plugins.json"));
    assert_eq!(installed["version"].integer(), 2);
    let record = &installed["plugins"]["c10-plugin@c10-market"][0];
    assert_eq!(record["scope"].str(), scope);
    assert_eq!(record["version"].str(), "1.0.0");
    let cache = dirs
        .dir("config")
        .join("plugins")
        .join("cache")
        .join("c10-market")
        .join("c10-plugin")
        .join("1.0.0");
    assert_eq!(record["installPath"].str(), cache.to_string_lossy());
    assert!(cache.join(".ryuzi-plugin/plugin.json").is_file());
}

/// plugin-marketplace-basic-refusals-print.json: a repeated install, the refusals of an unknown
/// plugin or marketplace, a folder without a marketplace and broken settings, and an install over
/// user settings that are an array.
#[test]
fn every_case_of_the_basic_refusals_recording_matches() {
    let fixture = common::fixture("extensions/plugin-marketplace-basic-refusals-print.json");
    let mut compared = 0;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let dirs = trusted();
        let settings = dirs.dir("config").join("settings.json");
        let known = dirs.dir("config").join("plugins/known_marketplaces.json");
        let project = dirs.workspace.join(".ryuzi/settings.json");
        let local = dirs.workspace.join(".ryuzi/settings.local.json");
        if name == "basic-no-market-dir" {
            fs::create_dir(dirs.workspace.join("no-market")).unwrap();
        } else {
            market(&dirs, "market");
            seed_known(&dirs, true);
        }
        if let Some(text) = case.get("userSettings") {
            write(&settings, text.str());
        }
        if let Some(text) = case.get("projectSettings") {
            write(&project, text.str());
        }
        compared += 1;
        if let Some(launches) = case.get("launches") {
            let launches = launches.array();
            let (stdout, stderr, code) = launch(&dirs, &launches[0]["argv"].strings());
            assert_eq!(stdout, referred(&launches[0]["stdoutUtf8"]));
            assert_eq!((stderr.as_str(), code), ("", 0));
            let user = json_of(&settings);
            let expected = &launches[0]["files"]["userSettings"];
            assert_eq!(keys(&user), expected["rootKeys"].strings());
            assert_eq!(user["enabledPlugins"], expected["enabledPlugins"]);
            assert_installed(&dirs, "user");
            assert!(!project.exists() && !local.exists());

            age(&dirs);
            let before = files(&dirs);
            let times: Vec<_> = before.iter().map(|(path, _)| state(path)).collect();
            let (stdout, stderr, code) = launch(&dirs, &launches[1]["argv"].strings());
            assert_eq!((stderr.as_str(), code), ("", 0));
            let line = stdout.strip_suffix('\n').unwrap();
            let recorded = &launches[1]["stdout"];
            assert_omitted(line, recorded, 0);
            assert_eq!(
                at(line, &recorded["alreadyInstalled"], 0),
                "already installed"
            );
            assert_eq!(files(&dirs), before);
            let after: Vec<_> = before.iter().map(|(path, _)| state(path)).collect();
            assert_eq!(after, times, "{name}: a file was written again");
            continue;
        }
        let expect = &case["expect"];
        let before = files(&dirs);
        let (stdout, stderr, code) = launch(&dirs, &case["argv"].strings());
        assert_eq!(code, expect["exitCode"].integer(), "{name}");
        if name == "basic-user-array-settings" {
            assert_eq!(stderr, "");
            assert_stdout(&stdout, expect);
            assert_eq!(fs::read_to_string(&settings).unwrap(), "[]\n");
            assert_installed(&dirs, "user");
            assert!(!dirs.workspace.join(".ryuzi").exists());
            continue;
        }
        assert_eq!(stdout, expect["stdoutUtf8"].str(), "{name}");
        match expect.get("stderrUtf8") {
            Some(whole) => assert_eq!(stderr, ryuzis(whole.str()), "{name}"),
            None => {
                // "claude plugin …" is one character longer than Ryuzi's command.
                let line = stderr.strip_suffix('\n').unwrap();
                let recorded = &expect["stderr"];
                assert_eq!(line.chars().count(), count(&recorded["length"]) - 1);
                assert_omitted(line, recorded, 1);
                assert_eq!(at(line, &recorded["update"], 1), "update");
            }
        }
        assert_eq!(files(&dirs), before, "{name}: a file changed");
        assert!(!local.exists());
        assert_eq!(project.exists(), case.get("projectSettings").is_some());
        if name == "basic-no-market-dir" {
            assert!(!dirs.workspace.join(".ryuzi").exists());
            assert!(!known.exists());
            assert!(
                common::entries_of(&dirs.dir("config").join("plugins/marketplaces")).is_empty()
            );
            assert!(dirs.dir("config").join("plugins/marketplaces").is_dir());
        }
    }
    assert_eq!(compared, 6);
}

/// plugin-marketplace-repeated-writes-print.json: the same add and the same install again, and
/// which of their files change.
#[test]
fn every_case_of_the_repeated_writes_recording_matches() {
    let fixture = common::fixture("extensions/plugin-marketplace-repeated-writes-print.json");
    let mut compared = 0;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let dirs = trusted();
        market(&dirs, "market");
        let settings = dirs.dir("config").join("settings.json");
        write(&settings, fixture["contributions"]["userSettings"].str());
        for prep in case["prep"].array() {
            let (stdout, stderr, code) = launch(&dirs, &prep["argv"].strings());
            assert_eq!(stdout, referred(&prep["stdoutUtf8"]), "{name}");
            assert_eq!((stderr.as_str(), code), ("", 0), "{name}");
        }
        if let Some(text) = case.get("userSettings") {
            write(&settings, &placed(&dirs, text.str()));
        }
        age(&dirs);
        let plugins = dirs.dir("config").join("plugins");
        let cache = plugins.join("cache");
        let cached = cache.join("c10-market/c10-plugin/1.0.0/.ryuzi-plugin/plugin.json");
        let watched = [
            ("userSettings", settings.clone()),
            (
                "plugins/known_marketplaces.json",
                plugins.join("known_marketplaces.json"),
            ),
            (
                "plugins/installed_plugins.json",
                plugins.join("installed_plugins.json"),
            ),
        ];
        let before: Vec<_> = watched.iter().map(|(_, path)| state(path)).collect();
        let entries = || match cache.is_dir() {
            true => common::entries_of(&cache),
            false => Vec::new(),
        };
        let (tree, file) = (entries(), state(&cached));

        let (stdout, stderr, code) = launch(&dirs, &case["argv"].strings());
        let expect = &case["expect"];
        assert_eq!(stderr, "", "{name}");
        assert_eq!(code, expect["exitCode"].integer(), "{name}");
        let line = stdout.strip_suffix('\n').unwrap();
        match expect.get("stdoutUtf8") {
            Some(whole) => {
                assert_eq!(stdout, whole.str(), "{name}");
                let again = &expect["alreadyOnDisk"];
                assert_eq!(line.chars().count(), count(&again["length"]));
                assert_eq!(at(line, &again["offset"], 0), "already on disk");
            }
            None => {
                let recorded = &expect["stdout"];
                assert_omitted(line, recorded, 0);
                assert_eq!(
                    at(line, &recorded["alreadyInstalled"], 0),
                    "already installed"
                );
            }
        }
        let files = &expect["files"];
        for ((key, path), before) in watched.iter().zip(before) {
            let expected = &files[*key];
            let after = state(path);
            if let Json::String(absent) = expected {
                assert_eq!(absent, "absent before and after");
                assert!(before.is_none() && after.is_none(), "{name}: {key}");
                continue;
            }
            let (before, after) = (before.unwrap(), after.unwrap());
            assert_eq!(
                before.0 != after.0,
                expected["bytesChanged"].bool(),
                "{name}: {key}"
            );
            assert_eq!(
                before.1 != after.1,
                expected["mtimeChanged"].bool(),
                "{name}: {key}"
            );
            let root = |bytes: &[u8]| keys(&Json::parse(std::str::from_utf8(bytes).unwrap()));
            assert_eq!(
                root(&before.0),
                expected["rootKeysBefore"].strings(),
                "{name}"
            );
            assert_eq!(
                root(&after.0),
                expected["rootKeysAfter"].strings(),
                "{name}"
            );
            if expected.get("record").is_some() {
                assert_installed(&dirs, "user");
            }
        }
        match &files["plugins/cache/"] {
            Json::String(absent) => {
                assert_eq!(absent, "absent before and after");
                assert!(!cache.exists(), "{name}");
            }
            expected => {
                assert_eq!(entries() != tree, expected["treeChanged"].bool());
                let (before, after) = (file.unwrap(), state(&cached).unwrap());
                assert_eq!(before.0 != after.0, expected["fileBytesChanged"].bool());
                assert_eq!(before.1 != after.1, expected["fileMtimeChanged"].bool());
            }
        }
        compared += 1;
    }
    assert_eq!(compared, 3);
}

/// plugin-settings-key-order-print.json: the order a `plugin` form writes a settings file's keys
/// in, and the file it keeps as it was read, with a warning, when it does not load.
#[test]
fn every_case_of_the_key_order_recording_matches() {
    let fixture = common::fixture("extensions/plugin-settings-key-order-print.json");
    let project_install =
        common::fixture("extensions/plugin-marketplace-project-install-bytes-print.json");
    let mut compared = 0;
    for case in fixture["cases"].array() {
        let name = case["name"].str();
        let dirs = trusted();
        market(&dirs, "market");
        let user = dirs.dir("config").join("settings.json");
        let project = dirs.workspace.join(".ryuzi").join("settings.json");
        let argv = case["argv"].strings();
        if argv[1] == "install" {
            seed_known(&dirs, false);
        }
        if let Some(text) = case.get("userSettings") {
            write(&user, &placed(&dirs, text.str()));
        }
        if let Some(text) = case.get("projectSettings") {
            write(&project, text.str());
        }
        let expect = &case["expect"];
        let files = &expect["files"];
        let file = match case.get("projectSettings") {
            Some(_) => &project,
            None => &user,
        };
        assert_eq!(
            shown(&dirs, &file.to_string_lossy()),
            ryuzis(files["settings"].str()),
            "{name}"
        );
        assert_order(&json_of(file), &files["before"], name);
        let user_before = state(&user);

        let (stdout, stderr, code) = launch(&dirs, &argv);
        assert_eq!(stderr, "", "{name}");
        assert_eq!(code, expect["exitCode"].integer(), "{name}");
        assert_stdout(&stdout, expect);
        if let Some(scope) = expect.get("scopeProject") {
            let scope = referred_value(scope, &project_install);
            let line = stdout.lines().next().unwrap();
            assert_eq!(line.chars().count(), count(&scope["length"]));
            assert_eq!(at(line, &scope["offset"], 0), scope["text"].str());
        }
        let written = fs::read_to_string(file).unwrap();
        assert!(
            written.ends_with("}\n") && !written.contains('\r'),
            "{name}"
        );
        assert!(written.starts_with("{\n  \""), "{name}: two spaces");
        let value = json_of(file);
        assert_order(&value, &files["after"], name);
        for added in files["addedRootKeys"].array() {
            assert_eq!(
                keys(&value)[count(&added["index"])],
                added["key"].str(),
                "{name}"
            );
        }
        match value.get("enabledPlugins") {
            Some(enabled) => assert_eq!(enabled, &files["enabledPlugins"], "{name}"),
            None => assert_eq!(files["enabledPlugins"], Json::Object(Vec::new()), "{name}"),
        }
        if files.get("userSettings").is_some() {
            assert_eq!(state(&user), user_before, "{name}: the user settings");
        }
        compared += 1;
    }
    assert_eq!(compared, 6);
}

/// The recorded `value`, following `as in {file}#/cases/0/launches/1/scopeProject`.
fn referred_value(value: &Json, project_install: &Json) -> Json {
    assert!(value.str().ends_with(
        "plugin-marketplace-project-install-bytes-print.json#/cases/0/launches/1/scopeProject"
    ));
    project_install["cases"][0]["launches"][1]["scopeProject"].clone()
}

/// The order of a settings file's root keys, of `permissions`' and of the marketplace's source.
fn assert_order(settings: &Json, expect: &Json, name: &str) {
    assert_eq!(keys(settings), expect["root"].strings(), "{name}");
    assert_eq!(
        keys(&settings["permissions"]),
        expect["permissions"].strings(),
        "{name}"
    );
    let source = settings
        .get("extraKnownMarketplaces")
        .map(|known| keys(&known["c10-market"]["source"]));
    match &expect["marketplaceSource"] {
        Json::String(absent) => {
            assert_eq!(absent, "absent");
            assert_eq!(source, None, "{name}");
        }
        order => assert_eq!(source, Some(order.strings()), "{name}"),
    }
}
