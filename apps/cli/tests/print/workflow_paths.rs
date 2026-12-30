//! A Workflow call's `scriptPath`, `workflow({ scriptPath })`, and the script a launch saves, in
//! print mode with the packaged binary against the mock Provider: the replay of
//! fixtures/background/workflow-paths-print.json (F12 R66, ticket 46). Which script runs when a
//! name or a script stands beside the path (AC2), which files are read and which are refused
//! (AC2), where a launch says its script is and what it saves there (AC1), and the same for a
//! script's child workflow (AC3).
//!
//! Each case's files are made in folders of their own, with `.claude` read as `.ryuzi` and the
//! profile as `RYUZI_CONFIG_DIR` (ADR 0004 and 0005): the recording's run folder `{run}`, which
//! is also the home folder, is the fresh workspace folder, and its `{ws}` a folder `ws` inside it
//! where Ryuzi runs.
//!
//! Every queued reply and its calls are the recorded ones. What a person or a program reads is
//! compared word for word: names, the recorded paths, the saved bytes, the first sentences of
//! the refusals, the denials. Prose the Model is sent is Ryuzi's own (ADR 0025 as amended by
//! ADR 0079) and is compared by the facts listed beside each comparison. A run's end that fails
//! carries the engine's own stack, so its summary is compared up to its cause.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::mock_session::{bodies, provider};
use super::{feed, forward, DUMMY_KEY};
use crate::common::FreshDirs;
use serde_json::{json, Value};

/// The names of the files the cases seed with run IDs in them: compared as they are.
const SEEDED_RUNS: [&str; 2] = ["wf_00000000-000", "wf_11111111-111"];
/// The Session ID the cases that name their Session give.
const SESSION: &str = "46464646-4646-4646-8646-464646464646";

/// The recorded case `name`, with `.claude` read as `.ryuzi` throughout.
fn case(name: &str) -> Value {
    let fixture = include_str!("../../../../tests/fixtures/background/workflow-paths-print.json");
    let recorded: Value = serde_json::from_str(&fixture.replace(".claude", ".ryuzi")).unwrap();
    let cases = recorded["cases"].as_array().unwrap();
    let found = cases.iter().find(|case| case["case"] == name);
    found.unwrap_or_else(|| panic!("no case {name}")).clone()
}

/// The folders of one replay.
struct Layout {
    dirs: FreshDirs,
    run: PathBuf,
    ws: PathBuf,
    profile: PathBuf,
}

impl Layout {
    fn new() -> Layout {
        let dirs = FreshDirs::new();
        let run = dirs.workspace.clone();
        let ws = run.join("ws");
        fs::create_dir_all(&ws).unwrap();
        let profile = dirs.dir("config").to_path_buf();
        Layout {
            run,
            ws,
            profile,
            dirs,
        }
    }

    /// The workspace's key among the profile's projects.
    fn key(&self) -> String {
        (self.ws.to_string_lossy().chars())
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect()
    }

    /// `recorded` with its placeholders replaced by these folders.
    fn filled(&self, recorded: &str) -> String {
        (recorded.replace("{projectKey}", &self.key()))
            .replace("{profile}", &self.profile.to_string_lossy())
            .replace("{run}", &self.run.to_string_lossy())
            .replace("{ws}", &self.ws.to_string_lossy())
    }

    fn filled_value(&self, recorded: &Value) -> Value {
        match recorded {
            Value::String(text) => Value::String(self.filled(text)),
            Value::Array(items) => items.iter().map(|item| self.filled_value(item)).collect(),
            Value::Object(members) => Value::Object(
                (members.iter())
                    .map(|(name, member)| (name.clone(), self.filled_value(member)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// `text` as the recording writes it: these folders as placeholders, and the IDs of this run
    /// named. `session` is the run's own Session ID.
    fn named(&self, text: &str, session: &str) -> String {
        let mut text = text.replace(&self.key(), "{projectKey}");
        for (path, placeholder) in [
            (&self.profile, "{profile}"),
            (&self.ws, "{ws}"),
            (&self.run, "{run}"),
        ] {
            text = text
                .replace(&*path.to_string_lossy(), placeholder)
                .replace(&forward(path), placeholder);
        }
        if session != SESSION {
            text = text.replace(session, "{sessionId}");
        }
        named_runs(&text)
    }

    fn named_value(&self, value: &Value, session: &str) -> Value {
        match value {
            Value::String(text) => Value::String(self.named(text, session)),
            Value::Array(items) => (items.iter())
                .map(|item| self.named_value(item, session))
                .collect(),
            Value::Object(members) => Value::Object(
                (members.iter())
                    .map(|(name, member)| (name.clone(), self.named_value(member, session)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// Makes the case's files, links, junctions and local settings, and trusts the workspace.
    fn seed(&self, case: &Value) {
        let path = |recorded: &Value| PathBuf::from(self.filled(recorded.as_str().unwrap()));
        for file in case["files"].as_array().into_iter().flatten() {
            let at = path(&file["path"]);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, content(file)).unwrap();
        }
        for link in case["hardLinks"].as_array().into_iter().flatten() {
            fs::hard_link(path(&link["file"]), path(&link["link"])).unwrap();
        }
        for junction in case["junctions"].as_array().into_iter().flatten() {
            link_folder(&path(&junction["link"]), &path(&junction["target"]));
        }
        fs::create_dir_all(self.ws.join(".ryuzi")).unwrap();
        if !case["localSettings"].is_null() {
            let settings = self.filled_value(&case["localSettings"]).to_string();
            fs::write(self.ws.join(".ryuzi").join("settings.local.json"), settings).unwrap();
        }
        let trusted =
            json!({"projects": {forward(&self.ws): {"hasTrustDialogAccepted": true}}}).to_string();
        fs::write(self.profile.join(".ryuzi.json"), trusted).unwrap();
    }

    /// The saved and seeded scripts of every Session in the profile, by their recorded names.
    fn scripts(&self, session: &str) -> BTreeMap<String, String> {
        let mut found = BTreeMap::new();
        let projects = self.profile.join("projects");
        let mut folders = vec![projects.clone()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let relative = forward(path.strip_prefix(&projects).unwrap());
                if relative.contains("/workflows/scripts/") {
                    let text = String::from_utf8(fs::read(&path).unwrap()).unwrap();
                    found.insert(self.named(&relative, session), text);
                }
            }
        }
        found
    }
}

/// A junction, which needs no privilege; a symbolic link elsewhere.
fn link_folder(link: &Path, target: &Path) {
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    #[cfg(windows)]
    let linked = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .is_ok_and(|output| output.status.success());
    #[cfg(not(windows))]
    let linked = std::os::unix::fs::symlink(target, link).is_ok();
    assert!(linked, "no link at {}", link.display());
}

/// The bytes of a recorded file: its text, its bytes in hexadecimal, or a marker script made as
/// long as the recorded size.
fn content(file: &Value) -> Vec<u8> {
    if let Some(text) = file["text"].as_str() {
        return text.as_bytes().to_vec();
    }
    if let Some(hex) = file["hex"].as_str() {
        return (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
            .collect();
    }
    let sized = &file["sized"];
    let name = sized["name"].as_str().unwrap();
    let head = format!(
        "export const meta = {{ name: '{name}', description: 'Marker {name}' }};\nreturn \
         '{name}';\n//"
    );
    let head = match sized["crlf"].as_bool().unwrap() {
        true => head.replace('\n', "\r\n"),
        false => head,
    };
    let mut bytes = head.into_bytes();
    bytes.resize(sized["bytes"].as_u64().unwrap() as usize, b'x');
    bytes
}

/// `text` with each run ID but the seeded files' written `{runId}`, and each Task ID that a text
/// names `{taskId}`.
fn named_runs(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("wf_") {
        let (head, tail) = rest.split_at(at);
        out.push_str(head);
        let id = tail.get(..15).filter(|id| {
            let bytes = id.as_bytes();
            let hex = |range: std::ops::Range<usize>| {
                bytes[range]
                    .iter()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
            };
            hex(3..11) && bytes[11] == b'-' && hex(12..15)
        });
        match id {
            Some(id) if !SEEDED_RUNS.contains(&id) => out.push_str("{runId}"),
            Some(id) => out.push_str(id),
            None => out.push_str("wf_"),
        }
        rest = &tail[id.map_or(3, str::len)..];
    }
    out.push_str(rest);
    for head in ["Task ID: ", "background as task "] {
        if let Some((before, after)) = out.split_once(head) {
            let task: String = after
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            if task.len() == 9 {
                out = format!("{before}{head}{{taskId}}{}", &after[9..]);
            }
        }
    }
    out
}

/// A queued mock reply that holds every call of `calls`.
fn calls_script(message: &str, calls: &[Value]) -> String {
    let mut events = vec![json!({"type": "message_start", "message": {
        "id": message, "type": "message", "role": "assistant", "model": "claude-opus-5-5",
        "content": [], "stop_reason": null, "stop_sequence": null,
        "usage": {"input_tokens": 12, "output_tokens": 1}}})];
    for (index, call) in calls.iter().enumerate() {
        events.push(
            json!({"type": "content_block_start", "index": index, "content_block": {
            "type": "tool_use", "id": call["id"], "name": call["name"], "input": {}}}),
        );
        events.push(
            json!({"type": "content_block_delta", "index": index, "delta": {
            "type": "input_json_delta", "partial_json": call["input"].to_string()}}),
        );
        events.push(json!({"type": "content_block_stop", "index": index}));
    }
    events.push(json!({"type": "message_delta",
        "delta": {"stop_reason": "tool_use", "stop_sequence": null},
        "usage": {"output_tokens": 5}}));
    events.push(json!({"type": "message_stop"}));
    (events.iter())
        .map(|data| {
            format!(
                "event: {}\ndata: {data}\n\n",
                data["type"].as_str().unwrap()
            )
        })
        .collect()
}

/// The text between `<name>` and `</name>` in `text`.
fn tag<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(&format!("<{name}>"))?;
    rest.split_once(&format!("</{name}>"))
        .map(|(inner, _)| inner)
}

fn unescaped(text: &str) -> String {
    (text.replace("&lt;", "<"))
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// One call of a replay.
#[derive(Debug, Default)]
struct Got {
    error: Option<bool>,
    content: String,
    record: Value,
    meta: Value,
    note: Option<(String, String, Option<String>)>,
}

struct Replayed {
    layout: Layout,
    session: String,
    calls: BTreeMap<String, Got>,
    denials: Vec<Value>,
}

/// The recorded case `case` run by Ryuzi.
fn replay(case: &Value) -> Replayed {
    let layout = Layout::new();
    layout.seed(case);
    let queue: Vec<String> = (case["queuedToolUses"].as_array().unwrap().iter())
        .enumerate()
        .map(|(n, calls)| {
            let calls = layout.filled_value(calls);
            calls_script(&format!("msg_wf46_{n}"), calls.as_array().unwrap())
        })
        .collect();
    let mock = provider(&layout.dirs, &["--reply", "AFTER-FORTY-SIX"], &queue);
    let argv: Vec<&str> = (case["argv"].as_array().unwrap().iter())
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let mut command = layout.dirs.command(&argv);
    command
        .current_dir(&layout.ws)
        .env("HOME", &layout.run)
        .env("USERPROFILE", &layout.run)
        .env("RYUZI_CONFIG_DIR", &layout.profile)
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(layout.dirs.git_guard());
    let output = feed(&mut command, "");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "",
        "{}",
        case["case"]
    );
    assert_eq!(output.status.code(), Some(0));
    let records: Vec<Value> = (std::str::from_utf8(&output.stdout).unwrap().lines())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let session = records[0]["session_id"].as_str().unwrap().to_owned();
    let mut calls: BTreeMap<String, Got> = BTreeMap::new();
    for body in bodies(mock) {
        for message in body["messages"].as_array().unwrap() {
            let blocks = match &message["content"] {
                Value::Array(blocks) => blocks.clone(),
                Value::String(text) => vec![json!({"type": "text", "text": text})],
                _ => Vec::new(),
            };
            for block in blocks {
                if block["type"] == "tool_result" {
                    let id = block["tool_use_id"].as_str().unwrap().to_owned();
                    let got = calls.entry(id).or_default();
                    got.error = block["is_error"].as_bool();
                    got.content = match &block["content"] {
                        Value::String(text) => text.clone(),
                        Value::Array(parts) => (parts.iter())
                            .filter_map(|part| part["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n"),
                        _ => String::new(),
                    };
                }
                let Some(text) = block["text"].as_str() else {
                    continue;
                };
                for note in text.split("<task-notification>").skip(1) {
                    let id = tag(note, "tool-use-id").unwrap().to_owned();
                    let said = |name| tag(note, name).unwrap_or_default().to_owned();
                    let result = tag(note, "result").map(str::to_owned);
                    calls.entry(id).or_default().note =
                        Some((said("status"), said("summary"), result));
                }
            }
        }
    }
    for record in records.iter().filter(|record| record["type"] == "user") {
        for block in record["message"]["content"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if let Some(id) = block["tool_use_id"].as_str() {
                let got = calls.entry(id.to_owned()).or_default();
                got.record = record["tool_use_result"].clone();
                got.meta = record["tool_result_meta"].clone();
            }
        }
    }
    let denials = (records.iter())
        .find(|record| record["type"] == "result")
        .and_then(|result| result["permission_denials"].as_array().cloned())
        .unwrap_or_default();
    Replayed {
        layout,
        session,
        calls,
        denials,
    }
}

const MARK: &str = "<tool_use_error>";
const PERMISSION: &str = "scriptPath must be a script path this tool returned, or a file you can \
                          already read (the working directory or a directory you have added): ";
const CONTROL_IN_FILE: &str = "contains a control character that an approval prompt cannot show";

/// Ryuzi's refusal `got` against the recorded one, both without the error mark.
///
/// Word for word: the schema's refusals, the review question, a rule's refusal, a missing file, a
/// file that is not regular or too large, a network path. Word for word up to the path: the
/// permission refusal, whose second sentence is Ryuzi's own (without the Read tool no
/// `scriptPath` loads; the script goes in `script`). The recorded first words only: a control
/// character in a file (with the file), an invalid script and a clock read, and a script that
/// did not compile. Where the comparator blames the permission handler for a file's control
/// character beside an inline script, Ryuzi gives the schema's refusal of that script.
fn assert_refusal(at: &str, recorded: &str, got: &str) {
    if let Some(rest) = recorded.strip_prefix(PERMISSION) {
        let path = rest.split('\n').next().unwrap();
        let (first, second) = got.split_once('\n').unwrap_or((got, ""));
        assert_eq!(first, format!("{PERMISSION}{path}"), "{at}");
        assert!(second.contains("Read"), "{at}: {got}");
        assert!(second.contains("`script`"), "{at}: {got}");
        return;
    }
    if let Some((head, _)) = recorded.split_once(CONTROL_IN_FILE) {
        assert!(
            got.starts_with(&format!("{head}{CONTROL_IN_FILE}")),
            "{at}: {got}"
        );
        return;
    }
    if recorded.starts_with("The permission handler returned updatedInput") {
        assert!(got.starts_with("InputValidationError: "), "{at}: {got}");
        let fact = "script contains control characters that would be hidden in the approval dialog";
        assert!(got.contains(fact), "{at}: {got}");
        return;
    }
    for start in [
        "Invalid workflow script: ",
        "Workflow scripts must be deterministic: ",
        "Workflow script has a syntax error and was not launched:\nSyntaxError: ",
    ] {
        if recorded.starts_with(start) {
            assert!(got.starts_with(start), "{at}: {got}");
            return;
        }
    }
    assert_eq!(got, recorded, "{at}");
}

fn unmarked(text: &str) -> &str {
    let text = text.strip_prefix(MARK).unwrap_or(text);
    text.strip_suffix("</tool_use_error>").unwrap_or(text)
}

/// The recorded launch's result, record and meta against Ryuzi's. The result's facts: the
/// summary; the script's file; that the file is edited with Write or Edit and run again through
/// `scriptPath`, without sending the script; the run's ID; the call that resumes the run from
/// the file (ticket 54). The file is named as often as the recording names it.
fn assert_launch(at: &str, recorded: &Value, got: &Got, replayed: &Replayed) {
    let named = |text: &str| replayed.layout.named(text, &replayed.session);
    let said = recorded["result"]["content"].as_str().unwrap();
    let content = named(&got.content);
    let line = |text: &str, head: &str| {
        let mut lines = text.lines();
        lines.find_map(|line| line.strip_prefix(head).map(str::to_owned))
    };
    for head in ["Summary: ", "Script file: ", "Run ID: "] {
        assert_eq!(line(&content, head), line(said, head), "{at}: {content}");
    }
    let file = line(said, "Script file: ").unwrap();
    let named_as_often = said.matches(&file).count();
    assert_eq!(named_as_often, 3, "{at}: {said}");
    assert_eq!(content.matches(&file).count(), 3, "{at}: {content}");
    let run = line(said, "Run ID: ").unwrap();
    let resume = format!("{{scriptPath: \"{file}\", resumeFromRunId: \"{run}\"}}");
    assert!(
        said.contains(&resume) && content.contains(&resume),
        "{at}: {content}"
    );
    for fact in [
        "Write or Edit",
        "scriptPath",
        "script need not be sent again",
    ] {
        assert!(content.contains(fact), "{at}: {fact:?} in {content}");
    }
    let record = replayed.layout.named_value(&got.record, &replayed.session);
    let expected = &recorded["record"];
    let members =
        |value: &Value| -> Vec<String> { value.as_object().unwrap().keys().cloned().collect() };
    assert_eq!(members(&record), members(expected), "{at}");
    for member in [
        "status",
        "taskType",
        "workflowName",
        "summary",
        "transcriptDir",
        "scriptPath",
    ] {
        assert_eq!(record[member], expected[member], "{at}: {member}");
    }
}

/// The recorded `tool_result_meta` against Ryuzi's: the same, but for a call a rule or a file
/// refuses, whose kind Ryuzi names in its own way for every tool, without the decision (the F12
/// register, "Stream-json records of a refused call"). Where the comparator blames its permission
/// handler, Ryuzi's schema refuses the script, which has no meta.
fn assert_meta(at: &str, recorded: &Value, got: &Value) {
    let entry = &recorded[0];
    let handler = entry["permission_decision"]["source"] == "permission_updated_input_invalid";
    let expected = match entry["non_execution_kind"] == "permission-rule" {
        _ if handler => Value::Null,
        true => json!([{"id": entry["id"], "non_execution_kind": "permission-denied"}]),
        false => recorded.clone(),
    };
    assert_eq!(got, &expected, "{at}");
}

/// The recorded notification against Ryuzi's: its status and result; its summary, a failed run's
/// up to its cause.
fn assert_note(at: &str, recorded: &Value, got: &Got) {
    if recorded.is_null() {
        assert_eq!(got.note, None, "{at}");
        return;
    }
    let (status, summary, result) = got.note.clone().unwrap_or_else(|| panic!("{at}: no end"));
    assert_eq!(status, recorded["status"].as_str().unwrap(), "{at}");
    let expected = recorded["summary"].as_str().unwrap();
    match expected.split_once(" failed: ") {
        Some((head, _)) => assert!(
            summary.starts_with(&format!("{head} failed: ")),
            "{at}: {summary}"
        ),
        None => assert_eq!(summary, expected, "{at}"),
    }
    match &recorded["result"] {
        Value::Null => assert_eq!(result, None, "{at}"),
        Value::String(expected) => assert_eq!(result.as_deref(), Some(&**expected), "{at}"),
        _ => {}
    }
}

/// The recorded case `name` replayed and compared: each call's result, record, meta and end, the
/// denials and the scripts left in the profile.
fn matches_recording(name: &str) -> Replayed {
    matches(name, &case(name))
}

/// `case`, recorded as `name`, replayed and compared.
fn matches(name: &str, case: &Value) -> Replayed {
    let replayed = replay(case);
    let expected = &case["expect"];
    for recorded in expected["calls"].as_array().unwrap() {
        let id = recorded["id"].as_str().unwrap();
        let at = format!("{name} {id}");
        let got = replayed
            .calls
            .get(id)
            .unwrap_or_else(|| panic!("{at}: no result"));
        let said = recorded["result"]["content"].as_str().unwrap();
        let named = replayed.layout.named(&got.content, &replayed.session);
        if let Some(error) = recorded["result"]["is_error"].as_bool() {
            assert_eq!(got.error, Some(error), "{at}: {named}");
        }
        assert_meta(&at, &recorded["meta"], &got.meta);
        if said.starts_with("Workflow launched in background. ") {
            assert_launch(&at, recorded, got, &replayed);
        } else if said.starts_with("File created successfully at: ")
            || said.starts_with("The file ")
        {
            assert_eq!(named, said, "{at}");
        } else if said.starts_with("Claude requested permissions to write to ") {
            assert_eq!(named, said.replacen("Claude", "Ryuzi", 1), "{at}");
        } else if said.starts_with("1\t") {
            assert_eq!(named, said, "{at}");
        } else {
            assert_eq!(
                said.starts_with(MARK),
                named.starts_with(MARK),
                "{at}: {named}"
            );
            assert_refusal(&at, unmarked(said), unmarked(&named));
            // The stream's record of a refusal says what the result says, without the mark.
            if recorded["record"].is_string() {
                let plain = unmarked(&got.content);
                let record = match plain.starts_with("InputValidationError") {
                    true => plain.to_owned(),
                    false => format!("Error: {plain}"),
                };
                if recorded["record"]
                    .as_str()
                    .unwrap()
                    .starts_with("InputValidationError: perm")
                {
                    assert!(got
                        .record
                        .as_str()
                        .unwrap()
                        .contains("InputValidationError"));
                } else {
                    assert_eq!(got.record, json!(record), "{at}");
                }
            } else if !recorded["record"].is_null() {
                let members = |value: &Value| -> Vec<String> {
                    value.as_object().unwrap().keys().cloned().collect()
                };
                assert_eq!(members(&got.record), members(&recorded["record"]), "{at}");
            }
        }
        assert_note(&at, &recorded["notification"], got);
    }
    let denials: Vec<Value> = (replayed.denials.iter())
        .map(|denial| replayed.layout.named_value(denial, &replayed.session))
        .collect();
    assert_eq!(json!(denials), expected["permissionDenials"], "{name}");
    let saved = replayed.layout.scripts(&replayed.session);
    let mut expected_names: Vec<String> = (expected["scriptsAfter"].as_array().unwrap().iter())
        .map(|file| file.as_str().unwrap().to_owned())
        .collect();
    expected_names.dedup();
    let names: Vec<&String> = saved.keys().collect();
    assert_eq!(names, expected_names.iter().collect::<Vec<_>>(), "{name}");
    replayed
}

/// Each saved script a launch of `name` reported holds the recorded bytes.
fn assert_saved_bytes(name: &str, replayed: &Replayed) {
    let case = case(name);
    let mut compared = 0;
    for recorded in case["expect"]["calls"].as_array().unwrap() {
        let saved = &recorded["savedScript"];
        if saved.is_null() {
            continue;
        }
        let got = &replayed.calls[recorded["id"].as_str().unwrap()];
        let path = got.record["scriptPath"].as_str().unwrap();
        let text = fs::read(path).unwrap();
        assert_eq!(
            String::from_utf8(text).unwrap(),
            saved["text"].as_str().unwrap(),
            "{name} {}",
            recorded["id"]
        );
        compared += 1;
    }
    assert!(compared > 0, "{name}: no saved script compared");
}

// AC1: what a launch saves, and where it says its script is.

/// persist: an inline script, one whose name is signs alone, a named workflow and one beside an
/// inline script each save the script that runs, a named one's file read with LF, under the slug
/// of its name and its run's ID, and report that file.
#[test]
fn a_launch_saves_the_script_it_runs_under_its_slug_and_run() {
    let replayed = matches_recording("persist");
    assert_saved_bytes("persist", &replayed);
}

/// nolaunch: a script refused by validation saves nothing.
#[test]
fn a_refused_script_is_not_saved() {
    matches_recording("nolaunch");
}

/// files: a scriptPath launch reports the path it was given, resolved against the working
/// directory, and saves nothing; a relative, dotted and absolute path, both spellings, CRLF,
/// arguments, a clock read and both sides of the size limit.
#[test]
fn a_script_file_runs_and_is_reported_by_its_given_path() {
    matches_recording("files");
}

/// nopersist: a Session that is not saved still saves the script.
#[test]
fn a_session_that_is_not_saved_still_saves_the_script() {
    let replayed = matches_recording("nopersist");
    assert_saved_bytes("nopersist", &replayed);
}

/// blocked: where the folder cannot be made, the launch goes on and still names the file.
#[test]
fn a_script_that_cannot_be_saved_does_not_stop_the_launch() {
    matches_recording("blocked");
}

// AC2: which script runs, which files are read and which are refused.

/// refused: a missing file, a directory, a second hard link, both sides of the size limit, an
/// invalid script, control characters in the body and in the path and name, network and NT
/// paths, outside the workspace, junctions out of it and into it, device and stream spellings.
#[test]
fn a_script_file_that_may_not_run_is_refused_without_a_launch() {
    matches_recording("refused");
}

/// conflicts: the file's script runs when a name or a script stands beside the path; an inline
/// script is still validated, and a file that cannot be read or run refuses the call.
#[test]
fn a_script_file_comes_before_name_and_script() {
    matches_recording("conflicts");
}

/// rules: a Read deny or ask rule refuses a script file in every spelling; a Workflow(<name>)
/// rule does not reach a call with a scriptPath.
#[test]
fn read_rules_decide_which_script_files_load() {
    matches_recording("rules");
}

#[test]
fn a_deny_rule_for_read_refuses_every_script_file() {
    matches_recording("bare-read");
}

/// no-read-tool and bash-tool: a Session without the Read tool loads no script file, with Bash
/// or without. Ryuzi has no `--tools` option, so a main agent whose declared tools leave Read
/// out stands in its place.
#[test]
fn without_the_read_tool_no_script_file_loads() {
    for (name, tools) in [
        ("no-read-tool", "Workflow"),
        ("bash-tool", "Workflow, Bash"),
    ] {
        let mut case = case(name);
        let argv = case["argv"].as_array_mut().unwrap();
        assert_eq!(argv[argv.len() - 2], "--tools");
        argv.truncate(argv.len() - 2);
        argv.extend([json!("--agent"), json!("launcher")]);
        let agent = format!(
            "---
name: launcher
description: Launches workflows
tools: {tools}
---
Launch.
"
        );
        case["files"].as_array_mut().unwrap().push(json!({
            "path": r"{ws}\.ryuzi\agents\launcher.md",
            "text": agent,
        }));
        matches(name, &case);
    }
}

#[test]
fn an_added_directory_and_a_read_allow_rule_let_an_outside_file_load() {
    matches_recording("added");
}

#[test]
fn bypass_permissions_lets_an_outside_file_load() {
    matches_recording("bypass");
}

/// p-none, p-ask and p-named: a scriptPath call is asked about like an inline one, its file read
/// first, and a rule for a name does not allow it.
#[test]
fn a_script_file_call_is_reviewed_like_an_inline_one() {
    for name in ["p-none", "p-ask", "p-named"] {
        matches_recording(name);
    }
}

/// p-files: the file's refusals come before the review question, its parse and its control
/// characters after it.
#[test]
fn the_review_comes_after_the_file_is_read_and_before_it_is_parsed() {
    matches_recording("p-files");
}

/// edges: a byte order mark, a trailing separator, a trailing space and a script that does not
/// compile.
#[test]
fn a_script_file_reads_a_byte_order_mark_and_a_trailing_separator() {
    matches_recording("edges");
}

#[test]
fn a_script_file_named_as_windows_reads_it_otherwise_is_refused() {
    matches_recording("names");
}

// AC3: the same for a script's child, and editing what a launch saved.

/// Each row a parent script returned: its label, whether the child ran, and its value or error.
fn rows(result: &Value) -> Vec<(String, String, Value)> {
    (result.as_array().unwrap().iter())
        .map(|row| {
            let text = |at: usize| row[at].as_str().unwrap().to_owned();
            (text(0), text(1), row[2].clone())
        })
        .collect()
}

/// The child cases: each `workflow({ scriptPath })` call runs or fails as recorded. A failure
/// keeps the recorded `workflow({scriptPath: '…'}): ` head and the refusal's recorded words;
/// Ryuzi's own words for the nesting limit (workflow(), a child workflow, one level), for a
/// value that is not a reference (workflow(), scriptPath) and for a clock read as it runs
/// (Date.now()).
fn children_match(name: &str) {
    let recorded = case(name);
    let replayed = replay(&recorded);
    let call = &recorded["expect"]["calls"][0];
    let got = &replayed.calls["t_parent"];
    let (status, _, result) = got.note.clone().expect("the parent's end");
    assert_eq!(status, "completed");
    let result: Value = serde_json::from_str(&unescaped(&result.unwrap())).unwrap();
    let result = replayed.layout.named_value(&result, &replayed.session);
    let (want, have) = (rows(&call["notification"]["result"]), rows(&result));
    assert_eq!(have.len(), want.len(), "{name}");
    for ((label, outcome, expected), have) in want.iter().zip(&have) {
        let at = format!("{name} {label}");
        assert_eq!((&have.0, &have.1), (label, outcome), "{at}: {}", have.2);
        if outcome == "ok" {
            assert_eq!(&have.2, expected, "{at}");
            continue;
        }
        let (expected, text) = (expected.as_str().unwrap(), have.2.as_str().unwrap());
        let facts: &[&str] = match &**label {
            "nest" | "nestname" => &["workflow()", "child workflow", "one level"],
            "number" => &["workflow()", "scriptPath"],
            "clock" => &["Date.now()"],
            _ => &[],
        };
        if !facts.is_empty() {
            for fact in facts {
                assert!(text.contains(fact), "{at}: {fact:?} in {text}");
            }
            continue;
        }
        let (head, cause) = expected.split_once("}): ").unwrap();
        let head = format!("{head}}}): ");
        assert!(text.starts_with(&head), "{at}: {text}");
        let got = &text[head.len()..];
        // A child's invalid script is told without the call's prefix.
        match cause {
            cause if cause.starts_with("meta.") => assert!(got.contains("name"), "{at}: {got}"),
            cause if cause.starts_with('`') => assert!(got.contains("meta"), "{at}: {got}"),
            cause if cause.starts_with("Script parse error") => {
                assert!(got.contains("line 2"), "{at}: {got}")
            }
            cause => assert_refusal(&at, cause, got),
        }
    }
    let saved = replayed.layout.scripts(&replayed.session);
    assert_eq!(saved.len(), 1, "{name}: only the parent is saved");
}

#[test]
fn a_child_runs_a_script_file_under_the_same_checks() {
    children_match("child");
}

#[test]
fn read_rules_decide_which_script_files_a_child_loads() {
    children_match("child-deny");
}

/// own: a script this Session saved runs without a question, a new one is written there without
/// one and runs, an edited one runs its new text; another Session's script of the project runs,
/// one of another project or elsewhere in the profile does not.
#[test]
fn the_sessions_saved_scripts_are_written_edited_and_run_without_a_question() {
    matches_recording("own");
}
