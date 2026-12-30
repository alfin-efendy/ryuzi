//! A trusted workspace, mock Provider and Session journal shared by print mode tests.

use super::{state_file, trust_record, FreshDirs, MockProvider};
use serde_json::{json, Value};
use std::fs;

/// A trusted workspace whose local settings hold `permissions`.
pub(super) fn workspace(permissions: Value) -> FreshDirs {
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let folder = dirs.workspace.join(".ryuzi");
    fs::create_dir_all(&folder).unwrap();
    let settings = json!({ "permissions": permissions });
    fs::write(folder.join("settings.local.json"), settings.to_string()).unwrap();
    dirs
}

/// Starts the mock with the options `mock`, answering with `queue` in order.
pub(super) fn provider(dirs: &FreshDirs, mock: &[&str], queue: &[String]) -> MockProvider {
    let mut args: Vec<String> = mock.iter().map(|arg| arg.to_string()).collect();
    for (n, script) in queue.iter().enumerate() {
        let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
        fs::write(&file, script).unwrap();
        args.push("--queue-events".to_owned());
        args.push(file.to_string_lossy().into_owned());
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    MockProvider::start_with(dirs.harness(), &args)
}

/// Stops `mock`: the bodies of the requests it got, in order.
pub(super) fn bodies(mock: MockProvider) -> Vec<Value> {
    let requests = mock.finish();
    let bodies = requests.iter();
    bodies
        .map(|request| serde_json::from_str(request["bodyUtf8"].str()).unwrap())
        .collect()
}

/// The toolUseResult the Session's journal keeps for the call `id`.
pub(super) fn journaled(dirs: &FreshDirs, id: &str) -> Value {
    let mut entries = dirs.entries("config").into_iter();
    let journal = entries.find(|entry| entry.ends_with(".jsonl"));
    let text = fs::read_to_string(dirs.dir("config").join(journal.expect("a journal"))).unwrap();
    let mut records = text
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap());
    let record = records.find(|record| record["message"]["content"][0]["tool_use_id"] == id);
    record.expect("the call's result")["toolUseResult"].clone()
}
