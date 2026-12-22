//! The runner behind the application port (ADR 0088), with stub host functions and a short
//! stretch for tests that intentionally exhaust it.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::QuickJs;
use crate::application::workflow::{
    Answer, Bound, Bounds, Host, HostFunction, Outcome, Refusal, Returns, Runner, Script, Stop,
    BOUNDS, SCRIPT_BYTES,
};

/// Allow normal runs the full stretch even on a busy builder.
const TEST: Bounds = Bounds {
    memory: 32 << 20,
    ..BOUNDS
};

const SHORT: Bounds = Bounds {
    stretch: Duration::from_secs(1),
    ..TEST
};

// A limit independent of the script clock, including when a run never gets an answer.
const WATCHDOG: Duration = Duration::from_secs(90);

struct TestRunner(Arc<QuickJs>);

impl TestRunner {
    fn run(&self, script: &Script, host: Box<dyn Host>, stop: &Stop) -> Outcome {
        let runner = self.0.clone();
        let script = script.clone();
        let signal = stop.clone();
        let (send, done) = mpsc::channel();
        let worker = thread::spawn(move || {
            let outcome = runner.run(&script, host, &signal);
            let _ = send.send(outcome);
        });
        let result = done.recv_timeout(WATCHDOG);
        if let Err(mpsc::RecvTimeoutError::Timeout) = result {
            stop.stop();
            panic!("workflow did not finish within {WATCHDOG:?}");
        }
        worker.join().unwrap();
        result.unwrap()
    }
}

type Calls = Arc<Mutex<Vec<(String, Vec<Value>)>>>;

// The run has its own thread. Advance its clock for simulated work and waits. Release a
// delayed answer only once the runner waits, regardless of when the OS schedules the host.
type Delayed = (Duration, Box<dyn FnOnce() + Send>);
thread_local! {
    static OFFSET: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    static DELAYED: RefCell<VecDeque<Delayed>> = const { RefCell::new(VecDeque::new()) };
}

pub(super) fn offset() -> Duration {
    OFFSET.get()
}

impl QuickJs {
    /// Simulate work inside a host callback on the current run's thread.
    pub(crate) fn advance(by: Duration) {
        OFFSET.set(offset() + by);
    }
}

pub(super) fn on_wait() {
    if let Some((delay, give)) = DELAYED.with_borrow_mut(VecDeque::pop_front) {
        OFFSET.set(offset() + delay);
        thread::spawn(give).join().unwrap();
    }
}

/// A host of stub functions, each recorded in `calls`:
///
/// - `echo(value)` fulfils its promise with `value` during the call, `later(value, ms)` from
///   another thread after `ms` (50 by default), and `never()` not at all;
/// - `fail(message)` rejects its promise during the call, `failLater(message)` after 50 ms;
/// - `value(value)` returns `value`, `throws(message)` throws, `silent()` returns nothing;
/// - `work(ms)` advances the clock on the run's thread, `elapsed()` reports the advance in ms,
///   and `cancel()` sets the run's stop signal from another thread;
/// - `agent(prompt)` fulfils its promise with the prompt after 20 ms, and `log(text)` returns.
struct Stub {
    calls: Calls,
    stop: Option<Stop>,
}

impl Stub {
    fn host() -> (Box<dyn Host>, Calls) {
        let calls = Calls::default();
        (
            Box::new(Stub {
                calls: calls.clone(),
                stop: None,
            }),
            calls,
        )
    }
}

impl Host for Stub {
    fn functions(&self) -> Vec<HostFunction> {
        let promise = ["echo", "later", "never", "fail", "failLater", "agent"];
        let value = [
            "value", "throws", "silent", "work", "log", "cancel", "elapsed",
        ];
        let offer = |names: &[&str], returns| {
            names
                .iter()
                .map(|name| HostFunction {
                    name: (*name).into(),
                    returns,
                })
                .collect::<Vec<_>>()
        };
        [
            offer(&promise, Returns::Promise),
            offer(&value, Returns::Value),
        ]
        .concat()
    }

    fn call(&mut self, name: &str, arguments: Vec<Value>, answer: Answer) {
        self.calls
            .lock()
            .unwrap()
            .push((name.into(), arguments.clone()));
        let first = arguments.first().cloned();
        let message = first
            .as_ref()
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let ms = |at: usize, default| arguments.get(at).and_then(Value::as_u64).unwrap_or(default);
        match name {
            "elapsed" => answer.value(Some(json!(offset().as_millis()))),
            "cancel" => {
                let stop = self.stop.clone().unwrap();
                thread::spawn(move || stop.stop()).join().unwrap();
            }
            "never" if self.stop.is_some() => {
                let stop = self.stop.clone().unwrap();
                after(0, answer, move |_| stop.stop());
            }
            "echo" | "value" => answer.value(first),
            "later" => after(ms(1, 50), answer, move |answer| answer.value(first)),
            "agent" => after(20, answer, move |answer| answer.value(first)),
            "fail" | "throws" => answer.error(message),
            "failLater" => after(50, answer, move |answer| answer.error(message)),
            "work" => {
                OFFSET.set(offset() + Duration::from_millis(ms(0, 0)));
                answer.value(None);
            }
            "log" => answer.value(None),
            _ => drop(answer),
        }
    }
}

/// Gives `answer` from another thread after `ms`.
fn after(ms: u64, answer: Answer, give: impl FnOnce(Answer) + Send + 'static) {
    DELAYED.with_borrow_mut(|queue| {
        queue.push_back((Duration::from_millis(ms), Box::new(move || give(answer))));
    });
}

fn runner() -> TestRunner {
    TestRunner(Arc::new(QuickJs::new(TEST)))
}

fn short() -> TestRunner {
    TestRunner(Arc::new(QuickJs::new(SHORT)))
}

fn script(body: &str) -> Script {
    Script {
        body: body.into(),
        args: None,
    }
}

fn run(body: &str) -> Outcome {
    runner().run(&script(body), Stub::host().0, &Stop::default())
}

/// The JSON of what `body` returned.
fn returned(body: &str) -> Value {
    match run(body) {
        Outcome::Returned(Some(value)) => value,
        other => panic!("expected a returned value, got {other:?}"),
    }
}

/// What `body` threw, as text.
fn threw(body: &str) -> String {
    match run(body) {
        Outcome::Threw { error, .. } => error,
        other => panic!("expected an error, got {other:?}"),
    }
}

/// How each attempt of `attempts`, an object of functions, ended: `ran`, or the error it threw.
fn attempts(attempts: &str) -> serde_json::Map<String, Value> {
    let body = format!(
        "const attempts = {attempts};
         const results = {{}};
         for (const [name, attempt] of Object.entries(attempts)) {{
           try {{ await attempt(); results[name] = 'ran'; }}
           catch (error) {{ results[name] = `${{error.name}}: ${{error.message}}`; }}
         }}
         return results;"
    );
    match returned(&body) {
        Value::Object(results) => results,
        other => panic!("expected an object, got {other}"),
    }
}

// AC1: values, rejection, a delayed callback and a clean context for every run.

#[test]
fn a_body_awaits_a_stub_and_returns_its_arguments() {
    let script = Script {
        body: "const echoed = await later(args, 100); return { args, echoed };".into(),
        args: Some(json!({"topic": "parity", "angles": ["speed", 2, null, {"deep": [true]}]})),
    };
    let (host, calls) = Stub::host();
    let outcome = runner().run(&script, host, &Stop::default());
    let args = script.args.unwrap();
    assert_eq!(
        outcome,
        Outcome::Returned(Some(json!({"args": args, "echoed": args})))
    );
    assert_eq!(
        *calls.lock().unwrap(),
        [("later".to_string(), vec![args, json!(100)])]
    );
}

#[test]
fn a_second_run_starts_in_a_clean_context() {
    let runner = runner();
    let first = "globalThis.leaked = 1; Object.prototype.polluted = true;
                 Array.prototype.map = null; Math.random = () => 4; return 'changed';";
    let outcome = runner.run(&script(first), Stub::host().0, &Stop::default());
    assert_eq!(outcome, Outcome::Returned(Some(json!("changed"))));
    let second = "let random;
                  try { random = Math.random(); } catch (error) { random = 'refused'; }
                  return { leaked: typeof leaked, polluted: typeof ({}).polluted,
                           map: typeof [].map, random };";
    let outcome = runner.run(&script(second), Stub::host().0, &Stop::default());
    assert_eq!(
        outcome,
        Outcome::Returned(Some(json!({
            "leaked": "undefined", "polluted": "undefined", "map": "function", "random": "refused"
        })))
    );
}

#[test]
fn the_returned_value_crosses_as_json() {
    assert_eq!(
        returned("return { b: 1, a: [1.5, 'two', null, true, { c: undefined }], d: -0 };"),
        json!({"b": 1, "a": [1.5, "two", null, true, {}], "d": 0})
    );
}

#[test]
fn a_value_json_cannot_hold_returns_nothing() {
    for body in ["return;", "return undefined;", "return () => 1;", ""] {
        assert_eq!(run(body), Outcome::Returned(None), "{body}");
    }
}

#[test]
fn the_body_runs_in_strict_mode_with_top_level_await_and_return() {
    assert_eq!(
        returned(
            "const value = await echo(41);
             if (value === 41) return [(function () { return this; })() === undefined, value + 1];
             return 'not reached';"
        ),
        json!([true, 42])
    );
    assert!(threw("undeclared = 1;").starts_with("ReferenceError: "));
}

#[test]
fn a_rejection_ends_the_run_with_the_error() {
    let outcome = run("await later(1, 20);\n\nawait Promise.reject(new TypeError('no answer'));");
    let Outcome::Threw { error, stack } = outcome else {
        panic!("expected an error, got {outcome:?}");
    };
    assert_eq!(error, "TypeError: no answer");
    // The body's third line is the file's fifth: the reference's wrapper takes two.
    assert!(stack.is_some_and(|stack| stack.contains("workflow.js:5")));
}

#[test]
fn a_thrown_value_ends_the_run() {
    assert_eq!(
        run("throw 42;"),
        Outcome::Threw {
            error: "42".into(),
            stack: None
        }
    );
}

#[test]
fn a_host_error_rejects_the_promise_and_the_script_may_catch_it() {
    assert_eq!(
        threw("await failLater('the agent failed');"),
        "Error: the agent failed"
    );
    assert_eq!(threw("await fail('at once');"), "Error: at once");
    assert_eq!(
        returned("try { await failLater('late'); } catch (error) { return [error instanceof Error, error.message]; }"),
        json!([true, "late"])
    );
}

#[test]
fn host_functions_answer_with_values_or_promises() {
    assert_eq!(
        returned(
            "let thrown;
             try { throws('refused'); } catch (error) { thrown = error.message; }
             return [value({ n: 1 }), typeof silent(), thrown, echo(1) instanceof Promise,
                     typeof value(1).then];"
        ),
        json!([{"n": 1}, "undefined", "refused", true, "undefined"])
    );
}

#[test]
fn host_arguments_cross_as_json() {
    let (host, calls) = Stub::host();
    let body = "log(1, 'a', { b: [true] }, undefined, () => 1);
                const cycle = {}; cycle.self = cycle;
                try { log(cycle); } catch (error) { return error.name; }";
    let outcome = runner().run(&script(body), host, &Stop::default());
    assert_eq!(outcome, Outcome::Returned(Some(json!("TypeError"))));
    assert_eq!(
        *calls.lock().unwrap(),
        [(
            "log".to_string(),
            vec![
                json!(1),
                json!("a"),
                json!({"b": [true]}),
                Value::Null,
                Value::Null
            ]
        )]
    );
}

#[test]
fn a_body_that_is_not_one_function_body_is_refused() {
    let bodies = [
        // closes the arrow function early: an expression may follow it, a statement may not
        "}, globalThis.escaped = 1, async () => {",
        // closes the function declaration early: a statement may follow it, an expression not
        "} globalThis.escaped = 1; async function next() {",
        "}); (async () => {",
        "import fs from 'fs';",
        "return );",
    ];
    for body in bodies {
        let outcome = run(body);
        assert!(
            matches!(&outcome, Outcome::Refused(Refusal::Syntax(error)) if error.starts_with("SyntaxError: ")),
            "{body}: {outcome:?}"
        );
    }
}

#[test]
fn a_reference_style_script_runs_unchanged() {
    let body = r#"
const { topic, angles } = args;
log(`Researching ${topic}`);
class Tally {
  #count = 0;
  add(n = 1) { this.#count += n; return this; }
  get count() { return this.#count; }
}
const tally = new Tally();
const findings = await Promise.all(angles.map(async (angle, index) => {
  const reply = await agent(`${angle} of ${topic}`, { label: `angle ${index}` });
  tally.add();
  return { angle, reply: reply?.text ?? reply };
}));
const seen = new Set();
const unique = findings.filter(({ reply }) => !seen.has(reply) && seen.add(reply));
async function* checks(items) {
  for (const item of items) yield await agent(`check ${item.angle}`);
}
const checked = [];
for await (const check of checks(unique)) checked.push(check);
const summary = unique.map((f) => f.angle.toUpperCase()).join(', ').replace(/,\s/g, ' | ');
let pairs = 0;
outer: for (const a of [1, 2]) {
  for (const b of [1, 2]) {
    if (b === 2) continue outer;
    pairs += a * b;
  }
}
const index = new Map(findings.map((f, i) => [f.angle, i]));
return { summary, count: tally.count, checked, pairs, cost: index.get('cost'),
         when: new Date(Date.UTC(2026, 11, 21)).toISOString(), copy: JSON.parse(JSON.stringify(args)) };
"#;
    let script = Script {
        body: body.into(),
        args: Some(json!({"topic": "parity", "angles": ["speed", "cost", "speed"]})),
    };
    let (host, calls) = Stub::host();
    let outcome = runner().run(&script, host, &Stop::default());
    assert_eq!(
        outcome,
        Outcome::Returned(Some(json!({
            "summary": "SPEED | COST",
            "count": 3,
            "checked": ["check speed", "check cost"],
            "pairs": 3,
            "cost": 1,
            "when": "2026-12-21T00:00:00.000Z",
            "copy": script.args.clone().unwrap()
        })))
    );
    assert_eq!(
        calls.lock().unwrap()[0],
        ("log".into(), vec![json!("Researching parity")])
    );
}

// AC2: nothing to load, no code from strings, no clock and no random numbers.

#[test]
fn no_module_loader_files_processes_or_network() {
    assert_eq!(
        returned(
            "const names = ['require', 'process', 'fetch', 'fs', 'module', 'exports', 'std', 'os',
                            'WebAssembly', 'Deno', 'Bun'];
             const present = names.filter((name) => typeof globalThis[name] !== 'undefined');
             let imported;
             try { await import('fs'); imported = 'loaded'; } catch (error) { imported = 'failed'; }
             return { present, imported };"
        ),
        json!({"present": [], "imported": "failed"})
    );
}

/// What the code generation refusal says, compared by its facts: an `EvalError` saying that a
/// workflow script cannot compile code from a string.
fn code_refusal(result: &Value) -> bool {
    result.as_str().is_some_and(|text| {
        text.starts_with("EvalError: ")
            && text.contains("workflow script")
            && text.contains("string")
    })
}

#[test]
fn code_from_strings_is_refused_however_it_is_reached() {
    let results = attempts(
        "{
          direct: () => eval('1 + 1'),
          indirect: () => (0, eval)('1 + 1'),
          named: () => globalThis['ev' + 'al']('1 + 1'),
          call: () => Function('return 1')(),
          construct: () => new Function('return 1')(),
          ofAFunction: () => (function () {}).constructor('return 1')(),
          ofAnArray: () => [].constructor.constructor('return 1')(),
          reflect: () => Reflect.construct(Function, ['return 1'])(),
          apply: () => Reflect.apply(Function.prototype.constructor, null, ['return 1'])(),
          bound: () => Function.bind(null, 'return 1')()(),
          asyncFunction: () => (async function () {}).constructor('return 1')(),
          asyncArrow: () => (async () => {}).constructor('return 1')(),
          generator: () => (function* () {}).constructor('yield 1')().next(),
          asyncGenerator: () => (async function* () {}).constructor('yield 1')().next(),
          prototype: () => Object.getPrototypeOf(async function () {}).constructor('return 1')(),
        }",
    );
    assert_eq!(results.len(), 15);
    for (name, result) in &results {
        assert!(code_refusal(result), "{name}: {result}");
    }
}

#[test]
fn webassembly_is_absent() {
    assert_eq!(returned("return typeof WebAssembly;"), json!("undefined"));
}

#[test]
fn errors_cannot_capture_stack_traces() {
    // The reference deletes it from a workflow's context (chunk-t2cfn2f4.js `i5n`).
    assert_eq!(
        returned("return [typeof Error.captureStackTrace, typeof new Error('kept').stack];"),
        json!(["undefined", "string"])
    );
}

#[test]
fn a_script_queues_no_job_outside_its_promises() {
    // The reference deletes both from a workflow's context (chunk-t2cfn2f4.js `uFi`).
    assert_eq!(
        returned("return [typeof queueMicrotask, typeof FinalizationRegistry];"),
        json!(["undefined", "undefined"])
    );
}

/// What the random number refusal says, compared by its facts: it names `Math.random()`, says a
/// resumed run would differ, and offers an index in the agent's label or prompt instead.
fn random_refusal(result: &Value) -> bool {
    result.as_str().is_some_and(|text| {
        text.starts_with("Error: ")
            && text.contains("Math.random()")
            && text.contains("resumed")
            && text.contains("index")
    })
}

#[test]
fn math_random_is_refused_however_it_is_reached() {
    let results = attempts(
        "{
          direct: () => Math.random(),
          call: () => Math.random.call(Math),
          reflect: () => Reflect.apply(Math.random, Math, []),
          destructured: () => { const { random } = Math; return random(); },
          named: () => Math['ran' + 'dom'](),
        }",
    );
    assert_eq!(results.len(), 5);
    for (name, result) in &results {
        assert!(random_refusal(result), "{name}: {result}");
    }
}

/// What the clock refusal says, compared by its facts: it names `Date.now()`, says a resumed run
/// would differ, and offers timestamps through `args` instead.
fn clock_refusal(result: &Value) -> bool {
    result.as_str().is_some_and(|text| {
        text.starts_with("Error: ")
            && text.contains("Date.now()")
            && text.contains("resumed")
            && text.contains("args")
    })
}

#[test]
fn the_clock_is_refused_however_it_is_reached() {
    let results = attempts(
        "{
          now: () => Date.now(),
          call: () => Date(),
          callWithAValue: () => Date(0),
          construct: () => new Date(),
          spread: () => new Date(...[]),
          reflect: () => Reflect.construct(Date, []),
          ofADate: () => new (new Date(0).constructor)(),
          nowOfADate: () => new Date(0).constructor.now(),
          destructured: () => { const { now } = Date; return now(); },
          prototype: () => Object.getPrototypeOf(new Date(0)).constructor.now(),
          subclass: () => new (class extends Date {})(),
        }",
    );
    assert_eq!(results.len(), 11);
    for (name, result) in &results {
        assert!(clock_refusal(result), "{name}: {result}");
    }
}

#[test]
fn a_date_from_an_explicit_value_is_deterministic() {
    assert_eq!(
        returned(
            "return {
               epoch: new Date(0).toISOString(),
               parsed: new Date('2026-12-21T07:30:00Z').getTime(),
               utc: Date.UTC(2026, 11, 21),
               parse: Date.parse('2026-12-21T00:00:00Z'),
               fields: new Date(2026, 11, 21, 7, 30).getMinutes(),
               copy: new Date(new Date(86400000)).toISOString(),
               instance: new Date(0) instanceof Date,
               subclass: new (class extends Date {})(5).getTime(),
             };"
        ),
        json!({
            "epoch": "1970-01-01T00:00:00.000Z",
            "parsed": 1_797_838_200_000_u64,
            "utc": 1_797_811_200_000_u64,
            "parse": 1_797_811_200_000_u64,
            "fields": 30,
            "copy": "1970-01-02T00:00:00.000Z",
            "instance": true,
            "subclass": 5
        })
    );
}

// AC3: time, memory and stack bounds, a stop, and the runner after a failure.

#[test]
fn the_default_runner_uses_the_recorded_bounds() {
    assert_eq!(SCRIPT_BYTES, 524_288);
    assert_eq!(BOUNDS.stretch, Duration::from_secs(30));
    assert_eq!(BOUNDS.memory, 256 << 20);
    assert_eq!(BOUNDS.stack, 4 << 20);
    let runner = TestRunner(Arc::new(QuickJs::default()));
    let check = |body| runner.run(&script(body), Stub::host().0, &Stop::default());
    assert_eq!(
        check("return new ArrayBuffer(33 << 20).byteLength;"),
        Outcome::Returned(Some(json!(33 << 20)))
    );
    assert_eq!(
        check("return new ArrayBuffer(256 << 20).byteLength;"),
        Outcome::Exhausted(Bound::Memory)
    );
    assert_eq!(check("work(30000);"), Outcome::Exhausted(Bound::Time));
    assert_eq!(
        check("return 'again';"),
        Outcome::Returned(Some(json!("again")))
    );
}

#[test]
fn a_run_stopped_before_it_starts_makes_no_host_call() {
    let stop = Stop::default();
    stop.stop();
    let (host, calls) = Stub::host();
    let outcome = runner().run(&script("log('too late');"), host, &stop);
    assert_eq!(outcome, Outcome::Stopped);
    assert_eq!(*calls.lock().unwrap(), []);
}

#[test]
fn stopping_during_a_call_prevents_the_next_host_call() {
    let stop = Stop::default();
    let calls = Calls::default();
    let host = Stub {
        calls: calls.clone(),
        stop: Some(stop.clone()),
    };
    let outcome = runner().run(&script("cancel(); log('too late');"), Box::new(host), &stop);
    assert_eq!(outcome, Outcome::Stopped);
    assert_eq!(*calls.lock().unwrap(), [("cancel".into(), vec![])]);
}

#[test]
fn a_busy_loop_ends_after_one_stretch() {
    let started = Instant::now();
    assert_eq!(
        short().run(&script("while (true) {}"), Stub::host().0, &Stop::default()),
        Outcome::Exhausted(Bound::Time)
    );
    let took = started.elapsed();
    assert!(took >= SHORT.stretch, "{took:?}");
}

#[test]
fn a_busy_loop_after_an_answer_ends_after_one_stretch() {
    let (host, calls) = Stub::host();
    assert_eq!(
        short().run(
            &script("await later(1, 20); try { while (true) {} } catch { log('recovered'); }"),
            host,
            &Stop::default(),
        ),
        Outcome::Exhausted(Bound::Time)
    );
    assert_eq!(
        *calls.lock().unwrap(),
        [("later".into(), vec![json!(1), json!(20)])]
    );
}

#[test]
fn settled_awaits_do_not_end_a_stretch() {
    assert_eq!(
        short().run(
            &script("for (;;) await null;"),
            Stub::host().0,
            &Stop::default(),
        ),
        Outcome::Exhausted(Bound::Time)
    );
}

#[test]
fn waiting_for_an_answer_does_not_spend_the_stretch() {
    assert_eq!(
        run("const reply = await later('answered', 75000); return [reply, elapsed()];"),
        Outcome::Returned(Some(json!(["answered", 75000])))
    );
}

#[test]
fn a_script_that_waits_between_stretches_runs_longer_than_one() {
    assert_eq!(
        run("for (let i = 0; i < 8; i++) { work(6000); await later(i, 1); } return ['done', elapsed()];"),
        Outcome::Returned(Some(json!(["done", 48008])))
    );
}

#[test]
fn work_on_the_host_counts_toward_the_stretch() {
    let (host, calls) = Stub::host();
    assert_eq!(
        runner().run(
            &script("for (let i = 0; i < 8; i++) work(6000); log('too late'); return 'done';"),
            host,
            &Stop::default(),
        ),
        Outcome::Exhausted(Bound::Time)
    );
    let calls = calls.lock().unwrap();
    assert!((1..=5).contains(&calls.len()), "{calls:?}");
    assert!(calls.iter().all(|(name, _)| name == "work"));
}

#[test]
fn excessive_allocation_ends_the_run() {
    assert_eq!(
        run("const kept = []; while (kept.length < 80) kept.push(new Array(1 << 16).fill(kept.length));"),
        Outcome::Exhausted(Bound::Memory)
    );
}

#[test]
fn a_caught_refusal_still_ends_the_run() {
    let (host, calls) = Stub::host();
    assert_eq!(
        runner().run(
            &script("try { const kept = []; while (kept.length < 80) kept.push(new Array(1 << 16).fill(0)); }
                     catch (error) { log('too late'); return String(error); }"),
            host,
            &Stop::default(),
        ),
        Outcome::Exhausted(Bound::Memory)
    );
    assert_eq!(*calls.lock().unwrap(), []);
}

#[test]
fn deep_recursion_throws_a_range_error_the_script_may_catch() {
    let down = "function down(n) { return down(n + 1) + 1; }";
    assert!(threw(&format!("{down} return down(0);"))
        .starts_with("RangeError: Maximum call stack size exceeded"));
    assert_eq!(
        returned(&format!(
            "{down} try {{ down(0); }} catch (error) {{ return error instanceof RangeError; }}"
        )),
        json!(true)
    );
}

#[test]
fn five_hundred_levels_of_recursion_fit_the_stack_bound() {
    // On a test thread of 2 MiB: the run has a thread of its own, with room for the bound.
    assert_eq!(
        returned("function down(n) { return n === 0 ? 0 : 1 + down(n - 1); } return down(500);"),
        json!(500)
    );
}

/// Stop from another thread once the body is running or waiting. Reuse the same adapter
/// immediately and check that neither a global nor a promise of the first run survives.
fn stopped(body: &str) {
    // A missing stop check must fail the test before the script's own timeout can mask it.
    let runner = TestRunner(Arc::new(QuickJs::new(Bounds {
        stretch: WATCHDOG * 2,
        ..TEST
    })));
    let stop = Stop::default();
    let host = Stub {
        calls: Calls::default(),
        stop: Some(stop.clone()),
    };
    let first = script(&format!("globalThis.leaked = 1; {body}"));
    assert_eq!(runner.run(&first, Box::new(host), &stop), Outcome::Stopped);
    assert_eq!(
        runner.run(
            &script("return await later(typeof leaked);"),
            Stub::host().0,
            &Stop::default(),
        ),
        Outcome::Returned(Some(json!("undefined")))
    );
}

#[test]
fn a_stop_ends_a_waiting_run() {
    stopped("await never();");
}

#[test]
fn a_stop_ends_a_busy_run() {
    stopped("cancel(); for (;;) {}");
}

#[test]
fn the_runner_runs_again_after_each_failure() {
    let runner = short();
    let again = || {
        runner.run(
            &script("return typeof leaked;"),
            Stub::host().0,
            &Stop::default(),
        )
    };
    let failures = [
        ("while (true) {}", Outcome::Exhausted(Bound::Time)),
        (
            "const kept = []; while (kept.length < 80) kept.push(new Array(1 << 16).fill(0));",
            Outcome::Exhausted(Bound::Memory),
        ),
        (
            "throw 1;",
            Outcome::Threw {
                error: "1".into(),
                stack: None,
            },
        ),
    ];
    for (body, failure) in failures {
        assert_eq!(
            runner.run(
                &script(&format!("globalThis.leaked = 1; {body}")),
                Stub::host().0,
                &Stop::default(),
            ),
            failure
        );
        assert_eq!(
            again(),
            Outcome::Returned(Some(json!("undefined"))),
            "after {body}"
        );
    }
    let stop = Stop::default();
    stop.stop();
    assert_eq!(
        runner.run(&script("await never();"), Stub::host().0, &stop),
        Outcome::Stopped
    );
    assert_eq!(again(), Outcome::Returned(Some(json!("undefined"))));
}

#[test]
fn a_body_up_to_the_script_bound_runs_and_a_longer_one_is_refused() {
    let start = "return 1; //";
    let longest = format!("{start}{}", "x".repeat(SCRIPT_BYTES - start.len()));
    assert_eq!(longest.len(), SCRIPT_BYTES);
    assert_eq!(run(&longest), Outcome::Returned(Some(json!(1))));
    assert_eq!(
        run(&format!("{longest}x")),
        Outcome::Refused(Refusal::TooLarge {
            units: SCRIPT_BYTES + 1
        })
    );
}

#[test]
fn the_runner_counts_utf16_code_units_for_a_non_ascii_body() {
    let start = "return 1; //";
    // Each é uses one UTF-16 code unit, and the final character uses two.
    let longest = format!("{start}{}\u{1f600}", "é".repeat(524_288 - start.len() - 2));
    assert_eq!(run(&longest), Outcome::Returned(Some(json!(1))));

    let longer = format!("{longest}é");
    assert_eq!(
        run(&longer),
        Outcome::Refused(Refusal::TooLarge {
            units: SCRIPT_BYTES + 1
        })
    );
}

// AC4: the application layer does not name the engine.

#[test]
fn only_the_adapter_names_the_engine() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut named = Vec::new();
    for layer in ["application", "domain"] {
        let walk = ignore::WalkBuilder::new(source.join(layer))
            .add(source.join(format!("{layer}.rs")))
            .standard_filters(false)
            .build();
        for entry in walk {
            let entry = entry.unwrap();
            if entry.path().extension().is_some_and(|ext| ext == "rs")
                && std::fs::read_to_string(entry.path())
                    .unwrap()
                    .contains("rquickjs")
            {
                named.push(entry.path().display().to_string());
            }
        }
    }
    assert!(named.is_empty(), "{named:?}");
}

/// The costs ADR 0088 records. A measurement, not a check: run it alone with
/// `-- --ignored --nocapture adapters::output::workflow::tests::costs`.
#[test]
#[ignore = "a measurement for ADR 0088"]
fn costs() {
    fn median(mut samples: Vec<Duration>) -> Duration {
        samples.sort();
        samples[samples.len() / 2]
    }
    fn timed(body: &str, runs: usize) -> (Duration, Duration, usize) {
        let runner = QuickJs::default();
        let mut samples = Vec::new();
        for _ in 0..runs {
            let started = Instant::now();
            let outcome = runner.run(&script(body), Stub::host().0, &Stop::default());
            samples.push(started.elapsed());
            assert!(matches!(outcome, Outcome::Returned(_)), "{outcome:?}");
        }
        (
            samples[0],
            median(samples),
            super::PEAK.load(std::sync::atomic::Ordering::SeqCst),
        )
    }
    let (first, empty, peak) = timed("", 21);
    println!("empty body: first {first:?}, median of 21 {empty:?}, engine peak {peak} bytes");
    let (_, calls, _) = timed("for (let i = 0; i < 1000; i++) await echo(i);", 11);
    println!("1000 answered host calls: median of 11 {calls:?}");
    let start = "return 1; //";
    let longest = format!("{start}{}", "x".repeat(SCRIPT_BYTES - start.len()));
    let (_, longest, peak) = timed(&longest, 11);
    println!("a body of {SCRIPT_BYTES} bytes: median of 11 {longest:?}, engine peak {peak} bytes");
    // Hold two sets of 1,000 distinct strings. The padding needs two bytes per code unit.
    let (_, _, peak) = timed(
        "const held = Array.from({length: 2000}, (_, i) => String(i).padStart(64000, 'Ā'));
         return held.length;",
        1,
    );
    println!("two sets of 1,000 results of 64,000 UTF-16 units: engine peak {peak} bytes");
    for stack in [512 << 10, 1 << 20, BOUNDS.stack, 16 << 20] {
        let depth = QuickJs::new(Bounds { stack, ..BOUNDS }).run(
            &script(
                "let depth = 0;
                 function down() { depth++; down(); }
                 try { down(); } catch (error) {}
                 return depth;",
            ),
            Stub::host().0,
            &Stop::default(),
        );
        println!("recursion depth at a {stack} byte stack bound: {depth:?}");
    }
}
