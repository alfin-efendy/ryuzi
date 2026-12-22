//! The prefix key, the shared head, the variable and the table of warm prefixes, the table with a
//! clock the test moves (fixtures/background/workflow-stagger-print.json; chunk-dy1shxyf.js
//! `mi`, `Ds`, `Ns`, `Xi`, `Zi`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::*;

const WAIT: Duration = Duration::from_secs(10);

/// How long a test watches a wait that must not end.
const STILL: Duration = Duration::from_millis(150);

fn names(tools: &[&str]) -> Vec<String> {
    tools.iter().map(|tool| (*tool).to_owned()).collect()
}

fn prefix(tools: &[String]) -> Prefix<'_> {
    Prefix {
        model: "anthropic/model-1",
        effort: "medium",
        agent_type: "workflow-subagent",
        tools,
        schema: None,
        cwd: Path::new("D:/ws"),
        head: None,
    }
}

#[test]
fn calls_that_differ_in_nothing_the_key_covers_share_it() {
    let (one, two) = (names(&["Bash", "Read"]), names(&["Bash", "Read"]));
    let schema = json!({"type": "object", "properties": {"answer": {"type": "string"}}});
    let full = |tools| Prefix {
        schema: Some(&schema),
        head: Some("Shared context.\n"),
        ..prefix(tools)
    };
    assert_eq!(full(&one).key(), full(&two).key());
}

#[test]
fn each_component_alone_makes_another_key() {
    let tools = names(&["Bash", "Read"]);
    let more = names(&["Bash", "Read", "StructuredOutput"]);
    let turned = names(&["Read", "Bash"]);
    let object = json!({"type": "object"});
    let array = json!({"type": "array"});
    let base = prefix(&tools);
    let variants = [
        ("nothing", base),
        (
            "Model",
            Prefix {
                model: "anthropic/model-2",
                ..base
            },
        ),
        (
            "effort",
            Prefix {
                effort: "low",
                ..base
            },
        ),
        (
            "agent type",
            Prefix {
                agent_type: "general-purpose",
                ..base
            },
        ),
        (
            "tool names",
            Prefix {
                tools: &more,
                ..base
            },
        ),
        (
            "tool order",
            Prefix {
                tools: &turned,
                ..base
            },
        ),
        (
            "a schema",
            Prefix {
                schema: Some(&object),
                ..base
            },
        ),
        (
            "another schema",
            Prefix {
                schema: Some(&array),
                ..base
            },
        ),
        (
            "working directory",
            Prefix {
                cwd: Path::new("D:/ws/wf-1"),
                ..base
            },
        ),
        (
            "a shared head",
            Prefix {
                head: Some("Shared"),
                ..base
            },
        ),
        (
            "another shared head",
            Prefix {
                head: Some("Other"),
                ..base
            },
        ),
    ];
    for (n, (name, variant)) in variants.iter().enumerate() {
        for (other, earlier) in &variants[..n] {
            assert_ne!(variant.key(), earlier.key(), "{name} against {other}");
        }
    }
}

#[test]
fn a_shared_head_is_the_prompts_first_utf16_units_when_both_parts_say_something() {
    let head = |prompt: &str, length: Value| shared_head(prompt, Some(&length)).map(str::to_owned);
    // The prompts of v-edges, and whether the comparator split each.
    let split = head("First line\nsecond line: answer.", json!(5));
    assert_eq!(split.as_deref(), Some("First"));
    let split = head("Head line\nTail line: answer.", json!(10));
    assert_eq!(split.as_deref(), Some("Head line\n"));
    assert_eq!(head("Head zero: answer.", json!(0)), None);
    assert_eq!(head("Head past the end: answer.", json!(500)), None);
    assert_eq!(head("AB\u{1F600} cut pair: answer.", json!(3)), None);
    assert_eq!(head("   blank head: answer.", json!(3)), None);
    assert_eq!(head("Blank tail.   ", json!(11)), None);
    // Past the pair the units count two.
    let split = head("AB\u{1F600} whole pair.", json!(4));
    assert_eq!(split.as_deref(), Some("AB\u{1F600}"));
    assert_eq!(head("Whole: answer.", json!(14)), None);
    assert_eq!(shared_head("No length given.", None), None);
}

#[test]
fn the_variable_sets_the_hold_as_the_comparator_reads_a_number() {
    let ms = |var: Option<&str>| hold(var).as_millis();
    assert_eq!(ms(None), 5_000);
    for invalid in ["soon", "-1", "", "  ", "x5"] {
        assert_eq!(ms(Some(invalid)), 5_000, "{invalid:?}");
    }
    for (value, expected) in [
        ("0", 0),
        ("1000", 1_000),
        ("7000", 7_000),
        ("1500ms", 1_500),
        (" 2000 ", 2_000),
        ("1e3", 1_000),
        ("1_500", 1_500),
        ("1.5", 1),
    ] {
        assert_eq!(ms(Some(value)), expected, "{value:?}");
    }
}

/// A table with a hold, whose clock the test moves.
struct Timed {
    warmth: Arc<Warmth>,
    passed: Arc<Mutex<Duration>>,
}

impl Timed {
    fn new(hold_ms: u64) -> Timed {
        let base = Instant::now();
        let passed = Arc::new(Mutex::new(Duration::ZERO));
        let read = passed.clone();
        let now = move || base + *read.lock().unwrap();
        let warmth = Arc::new(Warmth::timed(Duration::from_millis(hold_ms), now));
        Timed { warmth, passed }
    }

    fn advance(&self, ms: u64) {
        *self.passed.lock().unwrap() += Duration::from_millis(ms);
        self.warmth.wake();
    }

    /// A first attempt that enters `key` on a thread of its own: what it was given arrives once
    /// its wait ended.
    fn entering(&self, key: &str, stopped: Arc<AtomicBool>) -> Receiver<Entered> {
        let (entered, arrives) = mpsc::channel();
        let (warmth, key) = (self.warmth.clone(), key.to_owned());
        thread::spawn(move || {
            let stopped = move || stopped.load(Ordering::SeqCst);
            let _ = entered.send(warmth.enter(key, &stopped));
        });
        arrives
    }

    /// Enters `key`, which must not wait for anything.
    fn goes(&self, key: &str) -> Entered {
        let arrives = self.entering(key, Arc::default());
        arrives.recv_timeout(WAIT).expect("no wait")
    }

    /// Enters `key`, which must wait: what it is given arrives later.
    fn waits(&self, key: &str) -> Receiver<Entered> {
        self.waits_until(key, Arc::default())
    }

    fn waits_until(&self, key: &str, stopped: Arc<AtomicBool>) -> Receiver<Entered> {
        let before = self.warmth.waiting();
        let arrives = self.entering(key, stopped);
        let started = Instant::now();
        while self.warmth.waiting() == before {
            assert!(started.elapsed() < WAIT, "nobody waits for {key}");
            thread::sleep(Duration::from_millis(5));
        }
        still(&arrives);
        arrives
    }
}

fn still(arrives: &Receiver<Entered>) {
    let early = arrives.recv_timeout(STILL).map(|_| ());
    assert_eq!(early, Err(RecvTimeoutError::Timeout), "the wait ended");
}

fn released(arrives: &Receiver<Entered>) -> Entered {
    arrives.recv_timeout(WAIT).expect("released")
}

#[test]
fn the_first_of_a_prefix_goes_at_once_and_the_next_waits_for_its_reply() {
    let table = Timed::new(5_000);
    let first = table.goes("a");
    let second = table.waits("a");
    // Another prefix waits for nothing.
    table.goes("b");
    first.replied();
    released(&second);
}

#[test]
fn a_waiting_agent_goes_on_once_the_hold_passed_without_a_reply() {
    let table = Timed::new(5_000);
    let _first = table.goes("a");
    let second = table.waits("a");
    table.advance(4_999);
    still(&second);
    table.advance(1);
    released(&second);
}

#[test]
fn a_first_agent_that_ends_without_a_reply_releases_the_waiting_ones_and_the_next_leads() {
    let table = Timed::new(5_000);
    let first = table.goes("a");
    let (second, third) = (table.waits("a"), table.waits("a"));
    drop(first);
    let _both = (released(&second), released(&third));
    // The failed prefix is cold: the next goes first, and the one after it waits for it.
    let fourth = table.goes("a");
    let fifth = table.waits("a");
    fourth.replied();
    released(&fifth);
}

#[test]
fn an_agent_that_went_on_after_the_hold_ends_without_releasing_the_others() {
    let table = Timed::new(5_000);
    let first = table.goes("a");
    let second = table.waits("a");
    table.advance(5_000);
    let second = released(&second);
    let third = table.waits("a");
    drop(second);
    still(&third);
    drop(first);
    released(&third);
}

#[test]
fn a_stopped_agent_stops_waiting() {
    let table = Timed::new(5_000);
    let _first = table.goes("a");
    let stopped = Arc::new(AtomicBool::new(false));
    let second = table.waits_until("a", stopped.clone());
    let third = table.waits("a");
    stopped.store(true, Ordering::SeqCst);
    table.warmth.wake();
    released(&second);
    still(&third);
}

#[test]
fn a_reply_keeps_its_prefix_warm_for_270_seconds() {
    let table = Timed::new(5_000);
    let first = table.goes("a");
    first.replied();
    drop(first);
    table.advance(269_999);
    let second = table.goes("a");
    let third = table.goes("a");
    // A later reply warms the prefix again, from then on.
    second.replied();
    drop((second, third));
    table.advance(269_999);
    table.goes("a");
    table.advance(1);
    let cold = table.goes("a");
    let after = table.waits("a");
    cold.replied();
    released(&after);
}

#[test]
fn a_hold_of_zero_waits_for_nothing() {
    let table = Timed::new(0);
    let _first = table.goes("a");
    table.goes("a");
}

#[test]
fn a_retry_never_waits_and_its_reply_warms_the_prefix() {
    let table = Timed::new(5_000);
    let _first = table.goes("a");
    let second = table.waits("a");
    let retry = table.warmth.follow("a".into());
    still(&second);
    retry.replied();
    released(&second);
    // A retry on a cold prefix makes nobody wait for it.
    let _retry = table.warmth.follow("b".into());
    table.goes("b");
}
