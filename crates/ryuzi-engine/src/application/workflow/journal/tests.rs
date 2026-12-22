//! The replay keys and chain values against the recorded ones, the journal's lines, and what a
//! journal read back gives a later run (fixtures/background/workflow-journal-print.json;
//! chunk-dy1shxyf.js `yKs` and the use `agent()` makes of it). What a journal read back gives is
//! read from source and unmeasured: the harness can seed neither an interrupted run nor a
//! malformed journal.

use serde_json::{json, Value};

use super::*;

fn recorded() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/background/workflow-journal-print.json"
    ))
    .unwrap()
}

/// The journal the recorded case `name` left.
fn journal(name: &str) -> Vec<Value> {
    let recorded = recorded();
    let cases = recorded["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["case"] == name).unwrap();
    case["expect"]["journal"].as_array().unwrap().clone()
}

/// The keys of the recorded case `name`'s started entries with the label `label`, sorted.
fn keys_labelled(name: &str, label: &str) -> Vec<String> {
    let mut keys: Vec<String> = journal(name)
        .iter()
        .filter(|entry| entry["type"] == "started" && entry["label"] == label)
        .map(|entry| entry["key"].as_str().unwrap().to_owned())
        .collect();
    keys.sort();
    keys
}

fn one(name: &str, label: &str) -> String {
    let keys = keys_labelled(name, label);
    assert_eq!(keys.len(), 1, "{label}: {keys:?}");
    keys[0].clone()
}

#[test]
fn a_call_extends_the_key_before_it_with_its_prompt_and_options() {
    let first = key("", "MARKER-ONE: answer with the word ALPHA.", "{}");
    assert_eq!(first, one("ok", "MARKER-ONE: answer with the word ALPHA."));
    // The second call's label and phase are not part of its key.
    let second = key(
        &first,
        "MARKER-TWO: read note.txt after ALPHA-FORTY-SEVEN.",
        "{}",
    );
    assert_eq!(second, one("ok", "second one"));
}

/// The recorded `chain` case: one call, then a two-item pipeline whose second stage runs two
/// calls in parallel(), a call between the fork and the join, one after it, an empty parallel()
/// and a last call.
#[test]
fn parallel_and_pipeline_fork_their_slots_chains_and_join_them() {
    let before = key("", "CHAIN-BEFORE", "{}");
    assert_eq!(before, one("chain", "CHAIN-BEFORE"));
    let mut chain = link(&before, "pipeline", Link::Fork);
    chain = key(&chain, "CHAIN-MID", "{}");
    assert_eq!(chain, one("chain", "CHAIN-MID"));
    let mut ends = Vec::new();
    for (index, item) in [(0, "red"), (1, "blue")] {
        let slot = link(&before, "pipeline", Link::Slot(index));
        let first = key(&slot, &format!("CHAIN-S1 {item}"), "{}");
        assert_eq!(first, one("chain", &format!("CHAIN-S1 {item}")));
        let inner = link(&first, "parallel", Link::Fork);
        let calls: Vec<String> = (0..2)
            .map(|slot| {
                let start = link(&first, "parallel", Link::Slot(slot));
                key(&start, &format!("CHAIN-S2A {item}"), "{}")
            })
            .collect();
        let mut sorted = calls.clone();
        sorted.sort();
        assert_eq!(sorted, keys_labelled("chain", &format!("CHAIN-S2A {item}")));
        ends.push(link(&inner, "parallel", Link::Join(&calls)));
    }
    chain = link(&chain, "pipeline", Link::Join(&ends));
    chain = key(&chain, "CHAIN-AFTER", "{}");
    assert_eq!(chain, one("chain", "CHAIN-AFTER"));
    // parallel([]) forks the chain and never joins it.
    chain = link(&chain, "parallel", Link::Fork);
    assert_eq!(key(&chain, "CHAIN-LAST", "{}"), one("chain", "CHAIN-LAST"));
}

#[test]
fn each_line_is_the_recorded_entry_member_for_member() {
    let tools = vec!["Read".to_owned()];
    let result = json!("BETA-FORTY-SEVEN");
    for (entry, expected) in [
        (Entry::Launched, r#"{"type":"launched"}"#),
        (
            Entry::Started {
                key: "v2:ab",
                agent: "a1",
                label: "second one",
                phase: Some("Read"),
            },
            r#"{"type":"started","key":"v2:ab","agentId":"a1","label":"second one","phase":"Read"}"#,
        ),
        (
            Entry::Started {
                key: "v2:ab",
                agent: "a1",
                label: "",
                phase: None,
            },
            r#"{"type":"started","key":"v2:ab","agentId":"a1"}"#,
        ),
        (
            Entry::Result {
                key: "v2:ab",
                agent: "a1",
                result: &result,
                tools: &tools,
                session: "s1",
            },
            r#"{"type":"result","key":"v2:ab","agentId":"a1","result":"BETA-FORTY-SEVEN","remoteControlDeviceReport":false,"toolsUsed":["Read"],"sessionId":"s1"}"#,
        ),
        (
            Entry::Result {
                key: "v2:ab",
                agent: "a1",
                result: &result,
                tools: &[],
                session: "s1",
            },
            r#"{"type":"result","key":"v2:ab","agentId":"a1","result":"BETA-FORTY-SEVEN","remoteControlDeviceReport":false,"sessionId":"s1"}"#,
        ),
        (
            Entry::Failed {
                key: "v2:ab",
                agent: "",
            },
            r#"{"type":"failed","key":"v2:ab","agentId":""}"#,
        ),
    ] {
        assert_eq!(entry.line(), expected);
    }
}

fn started(key: &str) -> String {
    format!(r#"{{"type":"started","key":"{key}","agentId":"a1"}}"#)
}

fn result(key: &str, value: &str) -> String {
    format!(r#"{{"type":"result","key":"{key}","agentId":"a1","result":"{value}"}}"#)
}

fn failed(key: &str) -> String {
    format!(r#"{{"type":"failed","key":"{key}","agentId":"a1"}}"#)
}

fn replay(lines: &[String]) -> Replay {
    let mut journal = String::from("{\"type\":\"launched\"}\n");
    for line in lines {
        journal.push_str(line);
        journal.push('\n');
    }
    Replay::read(&journal)
}

/// What each of `keys`, asked in this order, gets from `replay`.
fn hits(replay: &mut Replay, keys: &[&str]) -> Vec<Option<String>> {
    keys.iter()
        .map(|key| {
            let hit = replay.hit(key);
            hit.map(|value| value.as_str().unwrap().to_owned())
        })
        .collect()
}

fn some(value: &str) -> Option<String> {
    Some(value.to_owned())
}

/// Every call with a saved result gives it again.
#[test]
fn saved_results_are_given_again() {
    let mut replay = replay(&[
        started("one"),
        result("one", "1"),
        started("two"),
        result("two", "2"),
    ]);
    assert_eq!(hits(&mut replay, &["one", "two"]), [some("1"), some("2")]);
}

/// A call that only started, one the earlier run never finished, runs anew, and the calls after
/// it still give their saved results.
#[test]
fn a_call_that_only_started_runs_anew_and_later_results_are_still_given() {
    let mut replay = replay(&[started("one"), started("two"), result("two", "2")]);
    assert_eq!(hits(&mut replay, &["one", "two"]), [None, some("2")]);
}

/// A call that failed, one that never started and one that started again after its result was
/// saved end the reuse: they and every call after them run anew.
#[test]
fn a_failed_unknown_or_restarted_call_ends_the_reuse() {
    let saved = [started("two"), result("two", "2")];
    for ended in [
        vec![started("one"), failed("one")],
        vec![],
        vec![started("one"), result("one", "1"), started("one")],
        vec![result("one", "1"), failed("one")],
    ] {
        let mut lines = saved.to_vec();
        lines.extend(ended.clone());
        let mut replay = replay(&lines);
        assert_eq!(
            hits(&mut replay, &["two", "one", "two"]),
            [some("2"), None, None],
            "{ended:?}"
        );
    }
}

/// A result saved again after a failure or a restart is the one given.
#[test]
fn the_last_saved_result_of_a_call_wins() {
    let mut replay = replay(&[
        started("one"),
        failed("one"),
        started("one"),
        result("one", "again"),
    ]);
    assert_eq!(hits(&mut replay, &["one"]), [some("again")]);
}

/// A line that does not parse, the marker a torn tail leaves and a line that is no entry are
/// skipped; the entries around them count.
#[test]
fn unreadable_lines_are_skipped() {
    let torn = r#"{"type":"result","key":"two","agen"#;
    let mut replay = replay(&[
        started("one"),
        result("one", "1"),
        torn.to_owned(),
        r#"{"type":"resumed"}"#.to_owned(),
        "not JSON".to_owned(),
        "null".to_owned(),
        r#"{"type":"result","result":"no key"}"#.to_owned(),
        String::new(),
        started("three"),
        result("three", "3"),
    ]);
    assert_eq!(
        hits(&mut replay, &["one", "three", "two"]),
        [some("1"), some("3"), None]
    );
}

/// An empty or missing journal gives nothing.
#[test]
fn an_empty_journal_gives_nothing() {
    let mut replay = Replay::read("");
    assert_eq!(hits(&mut replay, &["one"]), [None]);
}
