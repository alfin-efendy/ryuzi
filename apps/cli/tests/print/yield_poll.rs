//! Yield and Poll in print mode, with the packaged binary against the mock Provider: the replay of
//! fixtures/background/bg-yield-poll-offer-print.json. Offline the comparator offers neither tool,
//! with `CLAUDE_CODE_POLL_EVENTS` unset or set to 1 (read here as `RYUZI_POLL_EVENTS`, ADR 0004):
//! Yield waits for a vendor flag and Poll for a remote Session (the recording's `static`), so the
//! Yield wait and a Poll delivery are not recorded and not built.

use super::{state_file, trust_record, FreshDirs, MockProvider, DUMMY_KEY};
use crate::common::mock::{text_script, tool_use_script};
use crate::common::{ANNOUNCEMENT, OFFERED};
use serde_json::Value;
use std::fs;
use std::process::Stdio;

const WAITING: [&str; 2] = ["Yield", "Poll"];

fn recording() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/background/bg-yield-poll-offer-print.json"
    ))
    .unwrap()
}

/// A recorded variable under the name Ryuzi reads (ADR 0004).
fn ryuzi_name(name: &str) -> String {
    let rest = name.strip_prefix("CLAUDE_CODE_").expect(name);
    format!("RYUZI_{rest}")
}

/// One finished run of the recorded case: the bodies of its main requests and its stream records.
struct Run {
    bodies: Vec<Value>,
    records: Vec<Value>,
}

impl Run {
    /// The tool names request `index` (from 0) offers, in order.
    fn offered(&self, index: usize) -> Vec<String> {
        let tools = self.bodies[index]["tools"].as_array().unwrap();
        tools
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    }

    /// The tool_result block for the call `id` in request `index` (from 0).
    fn result(&self, index: usize, id: &str) -> Value {
        let messages = self.bodies[index]["messages"].as_array().unwrap();
        let mut blocks = messages
            .iter()
            .filter_map(|message| message["content"].as_array())
            .flatten();
        blocks
            .find(|block| block["type"] == "tool_result" && block["tool_use_id"] == id)
            .unwrap_or_else(|| panic!("no result for {id} in request {index}"))
            .clone()
    }

    /// The text of the environment message of request `index` (from 0).
    fn environment(&self, index: usize) -> String {
        let message = &self.bodies[index]["messages"][1];
        assert_eq!(message["role"], "system");
        let content = &message["content"];
        let text = content.as_str().or_else(|| content[0]["text"].as_str());
        text.unwrap().to_owned()
    }
}

/// Each of `records` as `type` or `type/subtype`.
fn sequence(records: &[Value]) -> Vec<String> {
    let records = records.iter();
    records
        .map(|record| match record["subtype"].as_str() {
            Some(subtype) => format!("{}/{subtype}", record["type"].as_str().unwrap()),
            None => record["type"].as_str().unwrap().to_owned(),
        })
        .collect()
}

/// Runs the recorded case `name`: its argv, its variables under Ryuzi's names, its seeded local
/// settings in `.ryuzi` (ADR 0005) and its queue, against a mock that answers the recorded Model.
fn replay(name: &str) -> Run {
    let recorded = recording();
    let case = &recorded["cases"][name];
    let model = recorded["provider"]["targetModel"].as_str().unwrap();
    let dirs = FreshDirs::new();
    fs::write(state_file(&dirs), trust_record(&dirs)).unwrap();
    let seeded = &recorded["seededFiles"]["{ws}\\.claude\\settings.local.json"];
    let folder = dirs.workspace.join(".ryuzi");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("settings.local.json"), seeded.as_str().unwrap()).unwrap();
    let mut args = vec!["--target-model".to_owned(), model.to_owned()];
    let events = case["queueEvents"].as_array().unwrap();
    for (n, event) in events.iter().enumerate() {
        let message = format!("msg_yield_poll_{n}");
        let script = match event.get("queuedToolUse") {
            Some(call) => tool_use_script(
                &message,
                call["id"].as_str().unwrap(),
                call["name"].as_str().unwrap(),
                &call["input"].to_string(),
            ),
            None => text_script(&message, event["text"].as_str().unwrap()),
        };
        let file = dirs.harness().join(format!("queue-{}.sse", n + 1));
        fs::write(&file, script).unwrap();
        args.extend(["--queue-events".to_owned(), file.display().to_string()]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mock = MockProvider::start_with(dirs.harness(), &args);
    let argv: Vec<&str> = case["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap())
        .collect();
    let mut command = dirs.command(&argv);
    command
        .env("RYUZI_CONFIG_DIR", dirs.dir("config"))
        .env("ANTHROPIC_API_KEY", DUMMY_KEY)
        .env("ANTHROPIC_BASE_URL", mock.base_url())
        .envs(dirs.git_guard());
    for (variable, value) in case["env"].as_object().unwrap() {
        command.env(ryuzi_name(variable), value.as_str().unwrap());
    }
    let output = command.stdin(Stdio::null()).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{name}");
    assert_eq!(output.status.code(), Some(0), "{name}");
    let bodies = mock
        .finish()
        .into_iter()
        .filter(|request| request["path"].str() == "/v1/messages")
        .map(|request| serde_json::from_str::<Value>(request["bodyUtf8"].str()).unwrap())
        .filter(|body| body["model"] == model)
        .collect();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let records = stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    Run { bodies, records }
}

/// The names of the definitions a ToolSearch result's text carries; none for a miss.
fn found(content: &Value) -> Vec<String> {
    let lines = content.as_str().unwrap().lines();
    lines
        .filter_map(|line| line.strip_prefix("<function>"))
        .map(|line| {
            let definition = line.strip_suffix("</function>").unwrap();
            let definition: Value = serde_json::from_str(definition).unwrap();
            definition["name"].as_str().unwrap().to_owned()
        })
        .collect()
}

/// AC1: with the variable unset and set to 1, no request offers Yield or Poll, the announcement
/// lists neither, `select:Yield,Poll` finds nothing with the recorded text, and the search by
/// Yield's words finds neither; the variable changes no offer and no result.
#[test]
fn print_offers_neither_yield_nor_poll_with_or_without_the_poll_variable() {
    let recorded = recording();
    let mut runs = Vec::new();
    for name in ["offer-unset", "offer-poll-1"] {
        let case = &recorded["cases"][name];
        let expected = &case["expected"];
        let requests = expected["requests"].as_array().unwrap();
        let run = replay(name);
        let count = expected["providerRequests"].as_u64().unwrap();
        assert_eq!(run.bodies.len() as u64, count, "{name}");
        for (index, request) in requests.iter().enumerate() {
            let names = request["tools"].as_array().unwrap().iter();
            let names: Vec<&str> = names
                .map(|n| n.as_str().unwrap().trim_end_matches(" (defer_loading)"))
                .collect();
            let deferred = request["deferredTools"].as_array().unwrap();
            for tool in WAITING {
                assert!(!names.contains(&tool));
                assert!(!deferred.iter().any(|n| n == tool));
                assert!(
                    !run.offered(index).iter().any(|n| n == tool),
                    "{name} {index}"
                );
            }
            let environment = run.environment(index);
            assert!(environment.ends_with(ANNOUNCEMENT), "{name} {index}");
        }
        assert_eq!(run.offered(0), OFFERED, "{name}");
        assert_eq!(run.offered(1), OFFERED, "{name}");
        let init = &expected["records"][0];
        assert_eq!(init["subtype"], "init");
        let ours = &run.records[0];
        assert_eq!(ours["subtype"], "init");
        for tool in WAITING {
            assert!(!init["tools"].as_array().unwrap().iter().any(|n| n == tool));
            let tools = ours["tools"].as_array().unwrap();
            assert!(!tools.iter().any(|n| n == tool), "{name}");
        }

        // The recorded result of select:Yield,Poll, word for word and without is_error.
        let events = case["queueEvents"].as_array().unwrap();
        let select = events[0]["queuedToolUse"]["id"].as_str().unwrap();
        let want = &requests[1]["newMessages"][1]["content"][0];
        assert_eq!(want["tool_use_id"], select);
        assert_eq!(want["is_error"], "no is_error member");
        let got = run.result(1, select);
        assert_eq!(got["content"], want["content"], "{name}");
        assert!(got.get("is_error").is_none(), "{name}");

        // The search by Yield's words finds neither.
        let words = events[1]["queuedToolUse"]["id"].as_str().unwrap();
        let hits = found(&run.result(2, words)["content"]);
        for tool in WAITING {
            assert!(!hits.iter().any(|hit| hit == tool), "{name}: {hits:?}");
        }

        let records = expected["records"].as_array().unwrap();
        assert_eq!(sequence(&run.records), sequence(records), "{name}");
        let last = run.records.last().unwrap();
        let want = records.last().unwrap();
        for member in ["is_error", "num_turns", "result"] {
            assert_eq!(last[member], want[member], "{name} {member}");
        }
        runs.push((run, [select.to_owned(), words.to_owned()]));
    }
    // The variable changes nothing: the same offers and the same results in every request.
    let (unset, unset_ids) = &runs[0];
    let (set, set_ids) = &runs[1];
    for index in 0..unset.bodies.len() {
        assert_eq!(unset.offered(index), set.offered(index), "{index}");
    }
    for (a, b) in unset_ids.iter().zip(set_ids) {
        assert_eq!(unset.result(2, a)["content"], set.result(2, b)["content"]);
    }
}
