//! A tool server's result that is too large, or holds a picture, as the comparator treats it
//! (fixtures/protocols/mcp-result-limit-print.json, mcp-result-forms-print.json and
//! mcp-result-image-print.json): what the peer of a recorded case answers, and the check of a
//! finished run against what the case records. `tool_loop` runs the stdio cases and `mcp_http`
//! those of a Streamable HTTP server.

use ryuzi_engine::application::tools::mcp::{Engine, STANDARD};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const FIXTURES: [&str; 3] = [
    include_str!("../../../../tests/fixtures/protocols/mcp-result-limit-print.json"),
    include_str!("../../../../tests/fixtures/protocols/mcp-result-forms-print.json"),
    include_str!("../../../../tests/fixtures/protocols/mcp-result-image-print.json"),
];
/// The peer's picture: a PNG of one pixel.
const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
const PERSISTED: &str = "<persisted-output>\nOutput too large (";

/// The recorded cases of a server reached over `transport`.
pub fn cases(transport: &str) -> Vec<Value> {
    let mut cases = Vec::new();
    for fixture in FIXTURES {
        let fixture: Value = serde_json::from_str(fixture).unwrap();
        cases.extend(fixture["cases"].as_array().unwrap().iter().cloned());
    }
    cases.retain(|case| case["transport"] == transport);
    cases
}

/// The recorded cases `names`, in that order.
pub fn named(transport: &str, names: &[&str]) -> Vec<Value> {
    let cases = cases(transport);
    let find = |name: &&str| cases.iter().find(|case| case["name"] == **name);
    names
        .iter()
        .map(|name| {
            find(name)
                .unwrap_or_else(|| panic!("no case {name}"))
                .clone()
        })
        .collect()
}

/// The ID of the case's call, as its recording gave it.
pub fn id(case: &Value) -> String {
    let name = case["name"].as_str().unwrap();
    format!("toolu_f11_{}", name.replace('-', "_"))
}

/// The name of the case's tool at its server.
pub fn tool(case: &Value) -> &str {
    let name = case["peerCall"]["tool"].as_str().unwrap();
    name.strip_prefix("mcp__probe__").unwrap()
}

/// `chars` characters of the peer's text: the 20 characters MARK_nnnnnn_XXXXXXXX, counted up.
fn unit(chars: usize) -> String {
    let mut text: String = (0..chars.div_ceil(20))
        .map(|n| format!("MARK_{n:06}_XXXXXXXX"))
        .collect();
    text.truncate(chars);
    text
}

/// The result the peer answers the case's call with.
pub fn answer(case: &Value) -> Value {
    let size = |key: &str| case["peerCall"]["input"][key].as_u64().unwrap() as usize;
    let text = |text: String| json!({"type":"text","text":text});
    match tool(case) {
        "text" => json!({"content":[text(unit(size("chars")))]}),
        "two" => json!({"content":[text(unit(size("first"))), text(unit(size("second")))]}),
        "err" => json!({"content":[text(unit(size("chars")))],"isError":true}),
        "image" => json!({"content":[text(unit(size("chars"))),
            {"type":"image","data":PNG,"mimeType":"image/png"}]}),
        "lines" => {
            let whole = unit(size("chars"));
            let lines: Vec<_> = (0..whole.len())
                .step_by(99)
                .map(|at| &whole[at..whole.len().min(at + 99)])
                .collect();
            json!({"content":[text(lines.join("\n")[..whole.len()].to_owned())]})
        }
        other => panic!("no peer tool {other}"),
    }
}

/// Checks a run of `case`, whose requests to the Provider were `requests`, each a path and a
/// body, and whose profile is `config`: the count requests, what the Model got for the call, the
/// files kept and, where the case has it, the journal's record. The text the Model got comes back
/// with what the fixture masks masked.
pub fn check(case: &Value, requests: &[(String, Value)], config: &Path) -> String {
    let name = case["name"].as_str().unwrap();
    let is_count = |path: &str| path == "/v1/messages/count_tokens";
    let order: Vec<_> = requests
        .iter()
        .map(|(path, _)| match path.as_str() {
            path if is_count(path) => "count_tokens",
            "/v1/messages" => "main",
            other => other,
        })
        .collect();
    assert_eq!(json!(order), case["requestsInOrder"], "{name}");
    let sent = &answer(case)["content"];
    let counts = requests.iter().filter(|(path, _)| is_count(path));
    for ((_, count), recorded) in counts.zip(case["countTokens"].as_array().unwrap()) {
        check_count(name, count, recorded, sent);
        assert_eq!(count["model"], requests[0].1["model"], "{name}");
    }

    let files = files(config);
    let names: Vec<_> = files.iter().map(|file| masked_name(file)).collect();
    let saved = case["savedFiles"].as_array().unwrap();
    let wanted: Vec<_> = saved.iter().map(|file| file["name"].clone()).collect();
    assert_eq!(json!(names), json!(wanted), "{name}");
    let last = &requests.last().unwrap().1;
    let id = id(case);
    let results: Vec<_> = last["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|message| message["content"].as_array())
        .flatten()
        .filter(|block| block["type"] == "tool_result" && block["tool_use_id"] == json!(id))
        .collect();
    assert_eq!(results.len(), 1, "{name}: {last}");
    let recorded = &case["toolResult"][0];
    let is_error = results[0].get("is_error").unwrap_or(&Value::Null);
    assert_eq!(is_error, &recorded["is_error"], "{name}");
    let told = check_result(case, &results[0]["content"], recorded, &files);

    for (file, wanted) in files.iter().zip(saved) {
        check_file(name, file, wanted, sent);
    }
    if case.get("toolUseResult").is_some() {
        let record = journal_record(config, &id);
        let content = &record["message"]["content"][0]["content"];
        let got = &results[0]["content"];
        check_record(case, content, &record["toolUseResult"], got, config);
    }
    told
}

/// The journal's record of the result of the call `id`.
fn journal_record(config: &Path, id: &str) -> Value {
    let entries = crate::common::entries_of(config);
    let journal = entries.iter().find(|entry| entry.ends_with(".jsonl"));
    let text = fs::read_to_string(config.join(journal.unwrap())).unwrap();
    text.lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|record| record["message"]["content"][0]["tool_use_id"] == json!(id))
        .unwrap()
}

/// A record of the case's call, whose result the Model got as `got`: `used`, its tool use result,
/// has the form recorded from the comparator's journal, and `content`, the result in its message,
/// holds blocks only where the Model got them, so never more than the Model.
pub fn check_record(case: &Value, content: &Value, used: &Value, got: &Value, config: &Path) {
    let name = case["name"].as_str().unwrap();
    let wanted = &case["toolUseResult"];
    if wanted["content"] == "blocks" {
        assert!(used.is_array(), "{name}: the record holds no blocks");
        check_result(case, used, wanted, &files(config));
    } else {
        let text = used
            .as_str()
            .unwrap_or_else(|| panic!("{name}: the record holds blocks, wanted {wanted}"));
        match wanted["kind"].as_str().unwrap() {
            "as-the-model-got-it" => assert_eq!(used, got, "{name}"),
            "error-text" => {
                let error = text.strip_prefix(wanted["startsWith"].as_str().unwrap());
                let got = got.as_str().unwrap();
                assert!(got.starts_with(error.unwrap()), "{name}: another text");
                assert_eq!(json!(text.len()), wanted["characters"], "{name}");
            }
            other => panic!("{name}: no check of {other}"),
        }
    }
    let held = match case["toolResult"][0]["content"] == "blocks" {
        true => used,
        false => got,
    };
    assert!(content == held, "{name}: the message holds another result");
}

/// One count request: the result's blocks as they are, as the one message, and no tools.
fn check_count(name: &str, count: &Value, recorded: &Value, sent: &Value) {
    let messages = count["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1, "{name}");
    assert_eq!(messages[0]["role"], recorded["role"], "{name}");
    assert!(
        count["tools"].as_array().is_none_or(Vec::is_empty),
        "{name}"
    );
    let blocks = messages[0]["content"].as_array().unwrap();
    let wanted = recorded["blocks"].as_array().unwrap();
    assert_eq!(blocks.len(), wanted.len(), "{name}");
    for (block, wanted) in blocks.iter().zip(wanted) {
        assert_eq!(block["type"], wanted["type"], "{name}");
        // The line that names a picture's file is as long as the run's folder makes it.
        match block["text"].as_str() {
            Some(text) if text.starts_with("[Image: source: ") => {}
            Some(text) => assert_eq!(json!(text.len()), wanted["characters"], "{name}"),
            None => assert_eq!(wanted["characters"], Value::Null, "{name}"),
        }
    }
    let text = blocks[0]["text"].as_str().unwrap();
    assert!(text == sent[0]["text"], "{name}: another text is counted");
}

/// What the Model got for the call: `recorded` says its form.
fn check_result(case: &Value, content: &Value, recorded: &Value, files: &[PathBuf]) -> String {
    let name = case["name"].as_str().unwrap();
    let sent = &answer(case)["content"];
    if recorded["content"] == "blocks" {
        // The Messages adapter sends a result of one text block as its string.
        let content = match content.as_str() {
            Some(text) => json!([{"type":"text","text":text}]),
            None => content.clone(),
        };
        let blocks = content.as_array().unwrap();
        let wanted = recorded["blocks"].as_array().unwrap();
        assert_eq!(blocks.len(), wanted.len(), "{name}");
        for (block, wanted) in blocks.iter().zip(wanted) {
            check_block(name, block, wanted, sent, files);
        }
        return String::new();
    }
    let text = content
        .as_str()
        .unwrap_or_else(|| panic!("{name}: the Model got blocks"));
    let peer = sent[0]["text"].as_str().unwrap();
    match recorded["kind"].as_str().unwrap() {
        "persisted-output" => {
            let file = files.last().unwrap();
            let whole = fs::read_to_string(file).unwrap();
            // A result that was cut holds a notice of Ryuzi's own words, so its size is its own.
            let size = match whole.contains("OUTPUT TRUNCATED") {
                true => format!("{:.1}KB", whole.len() as f64 / 1024.0),
                false => recorded["sizeText"].as_str().unwrap().to_owned(),
            };
            let preview = &whole[..recorded["previewCharacters"].as_u64().unwrap() as usize];
            let wanted = format!(
                "{PERSISTED}{size}). Full output saved to: {}\n\nPreview (first 2KB):\n{preview}\
                 \n...\n</persisted-output>",
                file.display()
            );
            assert_eq!(text, wanted, "{name}");
            String::new()
        }
        "saved-with-guidance" => check_guidance(name, text, recorded, files),
        "plain" => {
            check_hint(name, case, text.strip_prefix(peer).unwrap());
            String::new()
        }
        "cut-in-the-middle" => {
            let size = |key: &str| recorded[key].as_u64().unwrap() as usize;
            let cut = recorded["cutLine"].as_str().unwrap();
            let cut = cut.replace("{n}", &size("omitted").to_string());
            let (head, tail) = (&peer[..size("head")], &peer[peer.len() - size("tail")..]);
            let rest = text
                .strip_prefix(&format!("{head}\n\n{cut}\n\n{tail}"))
                .unwrap_or_else(|| {
                    panic!("{name}: not cut in the middle: {} characters", text.len())
                });
            check_hint(name, case, rest);
            String::new()
        }
        other => panic!("{name}: no check of {other}"),
    }
}

/// What follows a failed call's text: that the tool's schema was not loaded, in Ryuzi's words.
fn check_hint(name: &str, case: &Value, hint: &str) {
    let tool = case["peerCall"]["tool"].as_str().unwrap();
    assert!(hint.starts_with("\n\n"), "{name}: {hint:?}");
    assert!(hint.contains("input schema"), "{name}: {hint:?}");
    assert!(hint.contains(&format!("select:{tool}")), "{name}: {hint:?}");
}

fn check_block(name: &str, block: &Value, wanted: &Value, sent: &Value, files: &[PathBuf]) {
    assert_eq!(block["type"], wanted["type"], "{name}");
    if block["type"] == "image" {
        let source = &block["source"];
        assert_eq!(source["type"], wanted["source"], "{name}");
        assert_eq!(source["media_type"], wanted["media_type"], "{name}");
        assert_eq!(source["data"], sent[1]["data"], "{name}");
        return;
    }
    let text = block["text"].as_str().unwrap();
    match wanted["role"].as_str().unwrap() {
        "peer text" => {
            let size = wanted["characters"].as_u64().unwrap() as usize;
            assert_eq!(text.len(), size, "{name}");
            assert!(
                sent[0]["text"].as_str().unwrap().starts_with(text),
                "{name}"
            );
        }
        "image source line" => {
            let line = wanted["template"].as_str().unwrap();
            let file = files[0].display().to_string();
            assert_eq!(text, line.replace("{savedPath}", &file), "{name}");
        }
        "image left out" => assert_eq!(text, wanted["text"], "{name}"),
        "cut notice" => {
            let limit = wanted["limit"].to_string();
            let start = wanted["startsWith"].as_str().unwrap();
            let start = start.replace("{limit}", &limit);
            let words = text
                .strip_prefix(&start)
                .unwrap_or_else(|| panic!("{name}: {text:?}"));
            assert!(!words.trim().is_empty(), "{name}");
            // The words after the marker are Ryuzi's own (ADR 0025).
            assert_ne!(json!(text.len()), wanted["characters"], "{name}");
            let masked = text.replace(&format!("exceeded {limit} "), "exceeded {limit} ");
            assert_ne!(
                json!(digest(&masked)),
                wanted["digestWithLimitMasked"],
                "{name}"
            );
        }
        other => panic!("{name}: no check of {other}"),
    }
}

/// The facts of a text that tells the Model its result was saved: the size, the path and the
/// format, as recorded. The words around them are Ryuzi's own (ADR 0025): the fixture holds the
/// length of each of the reference's lines and a digest of them all, so no line may have a
/// length the reference's lines have, which rules out that one of them is a copy.
fn check_guidance(name: &str, text: &str, recorded: &Value, files: &[PathBuf]) -> String {
    let [path, size, format] = [
        files[0].display().to_string(),
        recorded["sizeText"].as_str().unwrap().to_owned(),
        recorded["format"].as_str().unwrap().to_owned(),
    ];
    for fact in [&path, &size, &format] {
        assert!(text.contains(fact), "{name}: no {fact:?} in {text:?}");
    }
    assert!(!text.contains("<persisted-output>"), "{name}");
    // As the fixture masks: the path, the format's name, and the number of characters.
    let masked = text.replace(&path, "{path}").replace(&format, "{size}");
    let characters = size.split(' ').next().unwrap();
    let masked = masked.replace(&format!("{characters} characters"), "{n} characters");
    let lengths = recorded["lineLengths"].as_array().unwrap();
    for line in masked.lines().filter(|line| !line.is_empty()) {
        assert!(!lengths.contains(&json!(line.len())), "{name}: {line:?}");
    }
    assert_ne!(json!(digest(&masked)), recorded["maskedDigest"], "{name}");
    masked
}

/// A file kept with the Session's results: the size recorded, and what the server sent in it.
fn check_file(name: &str, file: &Path, wanted: &Value, sent: &Value) {
    let bytes = fs::read(file).unwrap();
    if wanted["extension"] == ".png" {
        assert_eq!(bytes, STANDARD.decode(PNG).unwrap(), "{name}");
        return;
    }
    let text = String::from_utf8(bytes).unwrap();
    let Some(blocks) = wanted["blocks"].as_array() else {
        assert_eq!(json!(text.len()), wanted["bytes"], "{name}");
        assert!(text == sent[0]["text"], "{name}: another text is saved");
        return;
    };
    let saved: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        serde_json::to_string_pretty(&saved).unwrap(),
        text,
        "{name}"
    );
    let saved = saved.as_array().unwrap();
    assert_eq!(saved.len(), blocks.len(), "{name}");
    let cut = |block: &&Value| block["text"].as_str().unwrap().contains("OUTPUT TRUNCATED");
    match saved.iter().find(cut) {
        None => {
            assert_eq!(json!(text.len()), wanted["bytes"], "{name}");
            assert_eq!(saved, sent.as_array().unwrap(), "{name}");
        }
        // The cut result's own blocks: only the notice is as long as Ryuzi's words make it.
        Some(_) => {
            for (block, wanted) in saved.iter().zip(blocks).take(blocks.len() - 1) {
                let size = block["text"].as_str().unwrap().len();
                assert_eq!(json!(size), wanted["characters"], "{name}");
            }
        }
    }
}

/// The files kept with the results of the Session whose profile is `config`, by name.
fn files(config: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in crate::common::entries_of(config) {
        if entry.contains("/tool-results/") && !entry.ends_with('/') {
            files.push(config.join(entry.replace('/', std::path::MAIN_SEPARATOR_STR)));
        }
    }
    files
}

/// A saved file's name with its millisecond clock and random part masked as the fixture does.
fn masked_name(file: &Path) -> String {
    let name = file.file_name().unwrap().to_str().unwrap();
    let (stem, extension) = name.rsplit_once('.').unwrap();
    if !name.starts_with("mcp-") {
        return name.to_owned();
    }
    let parts: Vec<_> = stem.rsplitn(3, '-').collect();
    let [random, clock, start] = parts[..] else {
        panic!("{name}")
    };
    assert!(
        clock.len() == 13 && clock.bytes().all(|c| c.is_ascii_digit()),
        "{name}"
    );
    let plain = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    assert!(random.len() == 6 && random.bytes().all(plain), "{name}");
    format!("{start}-{{ms}}-{{rand}}.{extension}")
}

/// The digest the fixtures give: the first 16 hexadecimal digits of the text's SHA-256.
fn digest(text: &str) -> String {
    let whole = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
    let start: String = whole.as_ref()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256:{start}")
}
