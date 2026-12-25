//! The runs of the recordings that say what a launch printed and left by value, length and place:
//! their fresh folders, launches and seeds, and how their words compare with Ryuzi's.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::SystemTime;

use crate::common;
use crate::common::json::{quote, Json};
use crate::common::plugin::ryuzi_names;
use crate::common::FreshDirs;

/// Fresh directories whose workspace is trusted.
pub fn trusted() -> FreshDirs {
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
pub fn launch(dirs: &FreshDirs, argv: &[String]) -> (String, String, i64) {
    launch_with(dirs, argv, &[])
}

/// `launch` with the variables `extra` too.
pub fn launch_with(
    dirs: &FreshDirs,
    argv: &[String],
    extra: &[(&str, String)],
) -> (String, String, i64) {
    let mut command = dirs.command(argv);
    command
        .env_remove("XDG_CONFIG_HOME")
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .envs(dirs.git_guard())
        .envs(extra.iter().map(|(name, value)| (name, value)))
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
pub fn places(dirs: &FreshDirs) -> [(&'static str, PathBuf); 3] {
    [
        ("{ws}", dirs.workspace.clone()),
        ("{profileDir}", dirs.dir("config").to_path_buf()),
        ("{home}", dirs.harness().to_path_buf()),
    ]
}

/// A run's text with its paths as placeholders, and each time as `{isoTime}`.
pub fn shown(dirs: &FreshDirs, text: &str) -> String {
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
pub fn placed(dirs: &FreshDirs, text: &str) -> String {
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
pub fn ryuzis(text: &str) -> String {
    ryuzi_names(text)
        .replace(".claude/", ".ryuzi/")
        .replace(".claude\\", ".ryuzi\\")
        .replace("Claude Code", "Ryuzi")
        .replace("claude plugin ", "ryuzi plugin ")
        .replace("claude.ai account", "hosted account")
}

/// Where the recording's file `name` is in this run.
pub fn path_of(dirs: &FreshDirs, name: &str) -> PathBuf {
    let name = ryuzi_names(name);
    let (top, rest) = name.split_once('/').unwrap();
    match top {
        "ws" => dirs.workspace.join(rest.replace(".claude/", ".ryuzi/")),
        "profile" => dirs.dir("config").join(rest),
        ".config" => dirs.dir("home").join(".config").join(rest),
        _ => panic!("unknown place {name}"),
    }
}

pub fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Every file of the run's workspace, profile and `.config`, but the trust record.
pub fn files(dirs: &FreshDirs) -> Vec<(PathBuf, String)> {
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
pub fn market(dirs: &FreshDirs, folder: &str) {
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
pub fn referred(value: &Json) -> String {
    let text = value.str();
    let reference = text.strip_prefix("as in fixtures/");
    let Some(reference) = reference.or_else(|| text.strip_prefix("As in fixtures/")) else {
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
pub fn count(value: &Json) -> usize {
    value.integer().try_into().unwrap()
}

/// The characters of `line` in the recording's half-open `offset`, moved left by `shift`.
pub fn at(line: &str, offset: &Json, shift: usize) -> String {
    let (from, to) = (count(&offset[0]) - shift, count(&offset[1]) - shift);
    line.chars().skip(from).take(to - from).collect()
}

/// What the recording's `{prefix, omitted: {length, markers}}` says of `text`: it starts with the
/// prefix, and as much again as was omitted follows, with the markers. `renamed` is how many
/// characters Ryuzi's names are shorter in the omitted part.
pub fn assert_omitted(text: &str, expect: &Json, renamed: usize) {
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
pub fn guidance(expect: &Json) -> String {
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
pub fn assert_stdout(stdout: &str, expect: &Json) {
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

/// The bytes and modification time of a file, if it is there.
pub fn state(path: &Path) -> Option<(Vec<u8>, SystemTime)> {
    let bytes = fs::read(path).ok()?;
    Some((bytes, fs::metadata(path).unwrap().modified().unwrap()))
}

/// A JSON file of the run.
pub fn json_of(path: &Path) -> Json {
    Json::parse(&fs::read_to_string(path).unwrap())
}

pub fn keys(value: &Json) -> Vec<String> {
    match value {
        Json::Object(members) => members.iter().map(|(name, _)| name.clone()).collect(),
        other => panic!("not an object: {other:?}"),
    }
}

/// The marketplace c10-market as added before: `known_marketplaces.json` and the user settings
/// of plugin-cache-name-forms-print.json.
pub fn seed_known(dirs: &FreshDirs, with_settings: bool) {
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
