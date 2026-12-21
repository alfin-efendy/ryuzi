//! The globals of a workflow script at the application host interface, run by the QuickJS
//! runner. The test is the application: it answers the agents when it chooses, resolves the
//! child workflows, sets the spend, and moves the clock the timers follow.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{
    AgentCall, Callbacks, ChildScript, Clock, Globals, Helper, Progress, Reference, Timer, Wall,
};
use crate::adapters::output::workflow::QuickJs;
use crate::application::workflow::{
    Answer, Bound, Bounds, Call, Outcome, Runner, Script, Stop, BOUNDS,
};

const TEST: Bounds = Bounds {
    memory: 32 << 20,
    ..BOUNDS
};

const SHORT: Bounds = Bounds {
    stretch: Duration::from_secs(1),
    ..TEST
};

/// A bound for a test that never gets what it waits for, not a measure of anything.
const WATCHDOG: Duration = Duration::from_secs(90);

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// What the application saw, in order.
#[derive(Clone, Debug, PartialEq)]
enum Seen {
    Agent(AgentCall),
    Child(Reference),
    Progress(Progress),
}

/// When the test's application stops the run: at the call of the agent with this prompt, or at
/// a read of the spend.
enum Trigger {
    Agent(String),
    Spent,
}

#[derive(Default)]
struct State {
    seen: Vec<Seen>,
    /// The agents still running: their prompts and answers.
    running: Vec<(String, Answer)>,
    outcome: Option<Outcome>,
}

/// The application of a test.
#[derive(Default)]
struct Recorder {
    state: Mutex<State>,
    changed: Condvar,
    /// Agents answered during the call, by prompt; the others run until the test answers.
    replies: Mutex<HashMap<String, Result<Value, String>>>,
    /// Every agent without a reply is answered with its prompt.
    echo: bool,
    children: Mutex<HashMap<Reference, Result<ChildScript, String>>>,
    spent: AtomicU64,
    spent_reads: AtomicUsize,
    stop: Mutex<Option<(Trigger, Stop)>>,
}

impl Recorder {
    fn new() -> Arc<Recorder> {
        Arc::new(Recorder::default())
    }

    fn echoing() -> Arc<Recorder> {
        Arc::new(Recorder {
            echo: true,
            ..Recorder::default()
        })
    }

    fn reply(self: &Arc<Self>, prompt: &str, reply: Result<Value, &str>) -> Arc<Self> {
        self.replies
            .lock()
            .unwrap()
            .insert(prompt.into(), reply.map_err(str::to_owned));
        self.clone()
    }

    fn child(self: &Arc<Self>, reference: Reference, name: &str, body: &str) -> Arc<Self> {
        let script = ChildScript {
            name: name.into(),
            body: body.into(),
        };
        self.children.lock().unwrap().insert(reference, Ok(script));
        self.clone()
    }

    fn stop_at(&self, trigger: Trigger, stop: &Stop) {
        *self.stop.lock().unwrap() = Some((trigger, stop.clone()));
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn see(&self, seen: Seen) {
        self.lock().seen.push(seen);
        self.changed.notify_all();
    }

    fn finish(&self, outcome: Outcome) {
        self.lock().outcome = Some(outcome);
        self.changed.notify_all();
    }

    /// Waits until `take` finds `what`; fails at once when the run ended without it.
    fn wait<T>(&self, what: &str, mut take: impl FnMut(&mut State) -> Option<T>) -> T {
        let deadline = Instant::now() + WATCHDOG;
        let mut state = self.lock();
        loop {
            if let Some(found) = take(&mut state) {
                return found;
            }
            if let Some(outcome) = &state.outcome {
                panic!(
                    "the run ended with {outcome:?} before {what}; saw {:?}",
                    state.seen
                );
            }
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(
                !left.is_zero(),
                "waited {WATCHDOG:?} for {what}; saw {:?}",
                state.seen
            );
            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// The answer of the agent with `prompt`, once it runs.
    fn answer(&self, prompt: &str) -> Answer {
        self.wait(&format!("agent {prompt:?}"), |state| {
            let at = state.running.iter().position(|(p, _)| p == prompt)?;
            Some(state.running.remove(at).1)
        })
    }

    /// Waits until each agent of `prompts` runs.
    fn until_running(&self, prompts: &[&str]) {
        self.wait(&format!("agents {prompts:?}"), |state| {
            prompts
                .iter()
                .all(|prompt| state.running.iter().any(|(p, _)| p == prompt))
                .then_some(())
        });
    }

    fn until_logged(&self, line: &str) {
        let wanted = Seen::Progress(Progress::Log(line.into()));
        self.wait(&format!("the log line {line:?}"), |state| {
            state.seen.contains(&wanted).then_some(())
        });
    }

    fn running(&self) -> Vec<String> {
        let state = self.lock();
        state.running.iter().map(|(p, _)| p.clone()).collect()
    }

    fn seen(&self) -> Vec<Seen> {
        self.lock().seen.clone()
    }

    fn logs(&self) -> Vec<String> {
        self.seen()
            .into_iter()
            .filter_map(|seen| match seen {
                Seen::Progress(Progress::Log(line)) => Some(line),
                _ => None,
            })
            .collect()
    }

    fn agents(&self) -> Vec<AgentCall> {
        self.seen()
            .into_iter()
            .filter_map(|seen| match seen {
                Seen::Agent(call) => Some(call),
                _ => None,
            })
            .collect()
    }

    fn outcome(&self) -> Option<Outcome> {
        self.lock().outcome.clone()
    }

    /// Stops the run if the test asked for it at the call of the agent `prompt`, or at a read
    /// of the spend for `None`.
    fn stop_if(&self, prompt: Option<&str>) {
        if let Some((trigger, stop)) = &*self.stop.lock().unwrap() {
            let hit = match trigger {
                Trigger::Agent(wanted) => prompt == Some(wanted.as_str()),
                Trigger::Spent => prompt.is_none(),
            };
            if hit {
                stop.stop();
            }
        }
    }
}

impl Callbacks for Recorder {
    fn agent(&self, call: AgentCall, answer: Answer) {
        let reply = self.replies.lock().unwrap().get(&call.prompt).cloned();
        let reply = reply.or_else(|| self.echo.then(|| Ok(json!(call.prompt))));
        let prompt = call.prompt.clone();
        let answer = {
            let mut state = self.lock();
            state.seen.push(Seen::Agent(call));
            match reply {
                Some(_) => Some(answer),
                None => {
                    state.running.push((prompt.clone(), answer));
                    None
                }
            }
        };
        self.changed.notify_all();
        self.stop_if(Some(&prompt));
        match (reply, answer) {
            (Some(Ok(value)), Some(answer)) => answer.value(Some(value)),
            (Some(Err(message)), Some(answer)) => answer.error(message),
            _ => {}
        }
    }

    fn child(&self, reference: &Reference) -> Result<ChildScript, String> {
        self.see(Seen::Child(reference.clone()));
        self.children
            .lock()
            .unwrap()
            .get(reference)
            .cloned()
            .unwrap_or_else(|| Err(format!("no workflow {reference:?}")))
    }

    fn progress(&self, event: Progress) {
        self.see(Seen::Progress(event));
    }

    fn spent(&self) -> u64 {
        self.spent_reads.fetch_add(1, Ordering::SeqCst);
        self.stop_if(None);
        self.spent.load(Ordering::SeqCst)
    }
}

/// A clock the test moves.
#[derive(Clone, Default)]
struct Manual(Arc<Mutex<Ticking>>);

#[derive(Default)]
struct Ticking {
    now: Duration,
    timers: BTreeMap<(Duration, u64), Answer>,
    next: u64,
    /// Every delay a timer asked for, in order.
    asked: Vec<Duration>,
}

/// A timer of the [`Manual`] clock; dropping it releases the timer.
struct Held(Arc<Mutex<Ticking>>, (Duration, u64));

impl Drop for Held {
    fn drop(&mut self) {
        let released = self.0.lock().unwrap().timers.remove(&self.1);
        drop(released);
    }
}

impl Clock for Manual {
    fn after(&self, delay: Duration, answer: Answer) -> Timer {
        let mut ticking = self.0.lock().unwrap();
        let key = (ticking.now + delay, ticking.next);
        ticking.next += 1;
        ticking.timers.insert(key, answer);
        ticking.asked.push(delay);
        Box::new(Held(self.0.clone(), key))
    }
}

impl Manual {
    /// Moves the clock on by `by` and gives every timer due by then its answer, in order.
    fn advance(&self, by: Duration) {
        let due = {
            let mut ticking = self.0.lock().unwrap();
            ticking.now += by;
            let after = (ticking.now + Duration::from_nanos(1), 0);
            let later = ticking.timers.split_off(&after);
            std::mem::replace(&mut ticking.timers, later)
        };
        for answer in due.into_values() {
            answer.value(None);
        }
    }

    fn pending(&self) -> usize {
        self.0.lock().unwrap().timers.len()
    }

    fn asked(&self) -> Vec<Duration> {
        self.0.lock().unwrap().asked.clone()
    }
}

/// A run on a thread of its own, stopped and waited for when the test lets it go.
struct Run {
    recorder: Arc<Recorder>,
    clock: Manual,
    stop: Stop,
    worker: Option<JoinHandle<()>>,
}

impl Run {
    fn start(recorder: &Arc<Recorder>, body: &str) -> Run {
        Run::launch(recorder, body, None, TEST, Stop::default())
    }

    fn launch(
        recorder: &Arc<Recorder>,
        body: &str,
        total: Option<u64>,
        bounds: Bounds,
        stop: Stop,
    ) -> Run {
        let clock = Manual::default();
        let globals = Globals::new(
            recorder.clone(),
            Arc::new(QuickJs::new(bounds)),
            Arc::new(clock.clone()),
            total,
        );
        let script = Script {
            body: body.into(),
            args: None,
        };
        let worker = {
            let (recorder, stop) = (recorder.clone(), stop.clone());
            thread::spawn(move || {
                let outcome = QuickJs::new(bounds).run(&script, Box::new(globals), &stop);
                recorder.finish(outcome);
            })
        };
        Run {
            recorder: recorder.clone(),
            clock,
            stop,
            worker: Some(worker),
        }
    }

    /// How the run ended; it has returned once this does.
    fn outcome(&mut self) -> Outcome {
        let outcome = self
            .recorder
            .wait("the run's end", |state| state.outcome.clone());
        self.worker.take().unwrap().join().unwrap();
        outcome
    }

    /// What the run returned, as JSON.
    fn returned(&mut self) -> Value {
        match self.outcome() {
            Outcome::Returned(Some(value)) => value,
            other => panic!("expected a returned value, got {other:?}"),
        }
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.stop.stop();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// What `body` returned with the application `recorder`.
fn returned(recorder: &Arc<Recorder>, body: &str) -> Value {
    Run::start(recorder, body).returned()
}

/// How each attempt of `attempts`, an object of functions, ended: `ran`, or the error it threw.
fn attempts(recorder: &Arc<Recorder>, attempts: &str) -> serde_json::Map<String, Value> {
    let body = format!(
        "const attempts = {attempts};
         const results = {{}};
         for (const [name, attempt] of Object.entries(attempts)) {{
           try {{ results[name] = ['ran', await attempt()]; }}
           catch (error) {{ results[name] = `${{error.name}}: ${{error.message}}`; }}
         }}
         return results;"
    );
    match returned(recorder, &body) {
        Value::Object(results) => results,
        other => panic!("expected an object, got {other}"),
    }
}

fn call(prompt: &str, options: Option<Value>, phase: Option<&str>) -> AgentCall {
    AgentCall {
        prompt: prompt.into(),
        options,
        phase: phase.map(str::to_owned),
    }
}

fn log(line: &str) -> Seen {
    Seen::Progress(Progress::Log(line.into()))
}

fn named(name: &str) -> Reference {
    Reference::Name(name.into())
}

// AC1: args, agent(), workflow() and the nesting bound.

#[test]
fn agent_promises_text_a_structured_result_or_null() {
    let recorder = Recorder::new()
        .reply("text", Ok(json!("the report")))
        .reply("object", Ok(json!({"score": 3, "notes": ["a"]})))
        .reply("nothing", Ok(Value::Null));
    let value = returned(
        &recorder,
        "const text = await agent('text');
         const object = await agent('object', { schema: { type: 'object' }, label: 'scored' });
         const nothing = await agent('nothing');
         return [text, object, nothing, agent('text') instanceof Promise];",
    );
    assert_eq!(
        value,
        json!(["the report", {"score": 3, "notes": ["a"]}, null, true])
    );
    assert_eq!(
        recorder.agents(),
        [
            call("text", None, None),
            call(
                "object",
                Some(json!({"schema": {"type": "object"}, "label": "scored"})),
                None
            ),
            call("nothing", None, None),
            call("text", None, None),
        ]
    );
}

#[test]
fn agent_takes_its_prompt_as_text() {
    let recorder = Recorder::echoing();
    let value = returned(
        &recorder,
        "return [await agent(42), await agent(null), await agent(), await agent({ a: 1 }),
                 await agent(() => 1), await agent(['x']), await agent(true)];",
    );
    let prompts = json!([
        "42",
        "null",
        "undefined",
        "[object]",
        "[function]",
        "[object]",
        "true"
    ]);
    assert_eq!(value, prompts);
}

#[test]
fn an_agent_error_rejects_its_promise() {
    let recorder = Recorder::new().reply("fails", Err("the agent stopped early"));
    assert_eq!(
        returned(
            &recorder,
            "try { await agent('fails'); return 'not reached'; }
             catch (error) { return [error instanceof Error, error.message]; }"
        ),
        json!([true, "the agent stopped early"])
    );
}

#[test]
fn workflow_hands_the_resolver_a_name_or_a_script_path() {
    let recorder = Recorder::new()
        .child(named("review"), "review", "return ['review', args];")
        .child(
            Reference::ScriptPath("D:/work/fix.js".into()),
            "fix",
            "return 'fixed';",
        );
    let value = returned(
        &recorder,
        "return [await workflow('review', { files: 2 }),
                 await workflow({ scriptPath: 'D:/work/fix.js' })];",
    );
    assert_eq!(value, json!([["review", {"files": 2}], "fixed"]));
    let references: Vec<_> = recorder
        .seen()
        .into_iter()
        .filter_map(|seen| match seen {
            Seen::Child(reference) => Some(reference),
            _ => None,
        })
        .collect();
    assert_eq!(
        references,
        [
            named("review"),
            Reference::ScriptPath("D:/work/fix.js".into())
        ]
    );
}

/// What the refusal of a bad reference says, compared by its facts: a `TypeError` that names
/// `workflow()` and both forms it takes, a name and `scriptPath`.
fn reference_refusal(result: &Value) -> bool {
    result.as_str().is_some_and(|text| {
        text.starts_with("TypeError: ")
            && text.contains("workflow()")
            && text.contains("name")
            && text.contains("scriptPath")
    })
}

#[test]
fn workflow_refuses_a_reference_that_is_neither() {
    let recorder = Recorder::new();
    let results = attempts(
        &recorder,
        "{
          number: () => workflow(42),
          none: () => workflow(null),
          missing: () => workflow(),
          empty: () => workflow({}),
          numberPath: () => workflow({ scriptPath: 7 }),
          list: () => workflow(['review']),
        }",
    );
    assert_eq!(results.len(), 6);
    for (name, result) in &results {
        assert!(reference_refusal(result), "{name}: {result}");
    }
    assert!(!recorder
        .seen()
        .iter()
        .any(|seen| matches!(seen, Seen::Child(_))));
}

#[test]
fn a_child_gets_a_private_copy_of_its_arguments_and_none_without_them() {
    let recorder = Recorder::new().child(
        named("mutate"),
        "mutate",
        "const before = typeof args;
         if (args) { args.n += 1; args.list.push('child'); }
         return { before, args: args === undefined ? 'none' : args };",
    );
    let value = returned(
        &recorder,
        "const mine = { n: 1, list: ['parent'] };
         const changed = await workflow('mutate', mine);
         const missing = await workflow('mutate');
         const empty = await workflow('mutate', null);
         return { mine, changed, missing, empty };",
    );
    assert_eq!(
        value,
        json!({
            "mine": {"n": 1, "list": ["parent"]},
            "changed": {"before": "object", "args": {"n": 2, "list": ["parent", "child"]}},
            "missing": {"before": "undefined", "args": "none"},
            "empty": {"before": "object", "args": null},
        })
    );
}

#[test]
fn a_child_reports_under_its_label_and_its_agents_run_in_its_phase() {
    let recorder = Recorder::new()
        .reply("child agent", Ok(json!("from the child")))
        .reply("after", Ok(json!("from the parent")))
        .child(
            named("probe"),
            "probe",
            "log('inside');
             console.warn('careful');
             phase('ignored');
             return await agent('child agent', { phase: 'own', label: 'L' });",
        );
    let value = returned(
        &recorder,
        "phase('outer');
         const first = await workflow('probe');
         const second = await workflow('probe');
         return [first, second, await agent('after')];",
    );
    assert_eq!(
        value,
        json!(["from the child", "from the child", "from the parent"])
    );
    let child = |label: &str| {
        vec![
            Seen::Child(named("probe")),
            Seen::Progress(Progress::ChildStarted {
                label: label.into(),
                name: "probe".into(),
            }),
            log("[probe] inside"),
            log("[probe] [warn] careful"),
            Seen::Agent(call(
                "child agent",
                Some(json!({"phase": label, "label": "L"})),
                Some("outer"),
            )),
            Seen::Progress(Progress::ChildDone {
                label: label.into(),
                name: "probe".into(),
            }),
        ]
    };
    let expected = [
        vec![Seen::Progress(Progress::Phase("outer".into()))],
        child("▸ probe"),
        child("▸ probe #2"),
        vec![Seen::Agent(call("after", None, Some("outer")))],
    ]
    .concat();
    assert_eq!(recorder.seen(), expected);
}

#[test]
fn a_failing_child_rejects_the_call_with_its_error() {
    let recorder = Recorder::new()
        .child(named("bad"), "bad", "throw new TypeError('no input');")
        .child(named("plain"), "plain", "throw 'just text';");
    let value = returned(
        &recorder,
        "const caught = [];
         for (const name of ['bad', 'plain']) {
           try { await workflow(name); }
           catch (error) { caught.push([error instanceof Error, error.name, error.message, String(error)]); }
         }
         return caught;",
    );
    assert_eq!(
        value,
        json!([
            [true, "TypeError", "no input", "TypeError: no input"],
            [true, "Error", "just text", "Error: just text"]
        ])
    );
    let failures: Vec<_> = recorder
        .seen()
        .into_iter()
        .filter_map(|seen| match seen {
            Seen::Progress(failed @ Progress::ChildFailed { .. }) => Some(failed),
            _ => None,
        })
        .collect();
    assert_eq!(
        failures,
        [
            Progress::ChildFailed {
                label: "▸ bad".into(),
                name: "bad".into(),
                error: "TypeError: no input".into()
            },
            Progress::ChildFailed {
                label: "▸ plain".into(),
                name: "plain".into(),
                error: "Error: just text".into()
            }
        ]
    );
}

#[test]
fn a_resolver_refusal_rejects_the_call_and_starts_nothing() {
    let recorder = Recorder::new();
    recorder.children.lock().unwrap().insert(
        named("missing"),
        Err("no workflow named missing; there are none".into()),
    );
    assert_eq!(
        returned(
            &recorder,
            "try { await workflow('missing'); } catch (error) { return [error.name, error.message]; }"
        ),
        json!(["Error", "no workflow named missing; there are none"])
    );
    assert_eq!(recorder.seen(), [Seen::Child(named("missing"))]);
}

#[test]
fn a_child_that_does_not_compile_is_refused_before_it_starts() {
    let recorder = Recorder::new().child(named("broken"), "broken", "log('never'); return );");
    let value = returned(
        &recorder,
        "try { await workflow('broken'); } catch (error) { return [error.name, error.message]; }",
    );
    // Compared by its facts: it names the child and carries the engine's SyntaxError.
    let message = value[1].as_str().unwrap();
    assert_eq!(value[0], "Error");
    assert!(message.contains("broken"), "{message}");
    assert!(message.contains("SyntaxError"), "{message}");
    assert_eq!(recorder.seen(), [Seen::Child(named("broken"))]);
}

/// What the nesting refusal says, compared by its facts: an `Error` that names `workflow()` and
/// says workflows nest one level deep.
fn nesting_refusal(result: &Value) -> bool {
    result.as_str().is_some_and(|text| {
        text.starts_with("Error: ") && text.contains("workflow()") && text.contains("one level")
    })
}

#[test]
fn a_child_cannot_start_a_workflow_of_its_own() {
    let recorder = Recorder::new()
        .child(
            named("outer"),
            "outer",
            "try { await workflow('inner'); return 'nested'; }
             catch (error) { return `${error.name}: ${error.message}`; }",
        )
        .child(
            named("uncaught"),
            "uncaught",
            "return await workflow({ scriptPath: 'inner.js' });",
        )
        .child(named("inner"), "inner", "return 'inner ran';");
    let value = returned(
        &recorder,
        "let uncaught;
         try { await workflow('uncaught'); } catch (error) { uncaught = `${error.name}: ${error.message}`; }
         return [await workflow('outer'), uncaught];",
    );
    assert!(nesting_refusal(&value[0]), "{value}");
    assert!(nesting_refusal(&value[1]), "{value}");
    let references: Vec<_> = recorder
        .seen()
        .into_iter()
        .filter_map(|seen| match seen {
            Seen::Child(reference) => Some(reference),
            _ => None,
        })
        .collect();
    assert_eq!(references, [named("uncaught"), named("outer")]);
}

// AC2: parallel() and pipeline().

#[test]
fn parallel_starts_every_slot_together_and_keeps_their_order() {
    let recorder = Recorder::new();
    let mut run = Run::start(
        &recorder,
        "const pending = parallel([() => agent('a'), () => agent('b'), () => agent('c')]);
         log('called');
         return await pending;",
    );
    recorder.until_running(&["a", "b", "c"]);
    // Every slot started before any settled, and after the caller went on (`dn`, `W(0)`).
    assert_eq!(
        recorder.seen(),
        [
            log("called"),
            Seen::Agent(call("a", None, None)),
            Seen::Agent(call("b", None, None)),
            Seen::Agent(call("c", None, None)),
        ]
    );
    for prompt in ["c", "b", "a"] {
        recorder
            .answer(prompt)
            .value(Some(json!(prompt.to_uppercase())));
    }
    assert_eq!(run.returned(), json!(["A", "B", "C"]));
}

#[test]
fn a_failed_slot_holds_null_and_is_reported() {
    let recorder = Recorder::new()
        .reply("ok", Ok(json!("fine")))
        .reply("bad", Err("agent failed"));
    let value = returned(
        &recorder,
        "return await parallel([
           () => agent('ok'),
           () => agent('bad'),
           () => { throw new RangeError('thrown at once'); },
           async () => null,
           () => 'plain',
           () => Promise.reject('just text'),
         ]);",
    );
    assert_eq!(value, json!(["fine", null, null, null, "plain", null]));
    let failed = |index, error: &str| {
        Seen::Progress(Progress::SlotFailed {
            helper: Helper::Parallel,
            index,
            error: error.into(),
        })
    };
    let reported: Vec<_> = recorder
        .seen()
        .into_iter()
        .filter(|seen| matches!(seen, Seen::Progress(Progress::SlotFailed { .. })))
        .collect();
    assert_eq!(
        reported,
        [
            failed(1, "agent failed"),
            failed(2, "thrown at once"),
            failed(5, "just text")
        ]
    );
}

/// What a helper's refusal of its list says, compared by its facts: a `TypeError` naming the
/// helper and that it takes functions.
fn functions_refusal(result: &Value, helper: &str) -> bool {
    result.as_str().is_some_and(|text| {
        text.starts_with("TypeError: ") && text.contains(helper) && text.contains("function")
    })
}

#[test]
fn parallel_takes_only_a_list_of_functions() {
    let recorder = Recorder::new();
    let results = attempts(
        &recorder,
        "{
          text: () => parallel('a'),
          like: () => parallel({ length: 1, 0: () => 1 }),
          promise: () => parallel([Promise.resolve(1)]),
          mixed: () => parallel([() => log('started'), 2]),
          empty: () => parallel([]),
        }",
    );
    for name in ["text", "like", "promise", "mixed"] {
        assert!(
            functions_refusal(&results[name], "parallel()"),
            "{name}: {}",
            results[name]
        );
    }
    assert_eq!(results["empty"], json!(["ran", []]));
    assert_eq!(recorder.seen(), []);
}

#[test]
fn pipeline_stages_take_the_previous_value_the_item_and_its_index() {
    let recorder = Recorder::new();
    let value = returned(
        &recorder,
        "const staged = await pipeline(['a', 'b'],
           (prev, item, index) => [prev, item, index],
           (prev, item, index) => ({ prev, item, index }));
         const awaited = await pipeline([Promise.resolve('p')],
           (prev, item) => [prev, typeof item.then]);
         return { staged, awaited };",
    );
    assert_eq!(
        value,
        json!({
            "staged": [
                {"prev": ["a", "a", 0], "item": "a", "index": 0},
                {"prev": ["b", "b", 1], "item": "b", "index": 1}
            ],
            "awaited": [["p", "function"]]
        })
    );
}

#[test]
fn a_held_pipeline_item_does_not_hold_its_siblings() {
    let recorder = Recorder::new();
    let mut run = Run::start(
        &recorder,
        "return await pipeline(['x', 'y'],
           (item) => agent(`draft ${item}`),
           (draft, item) => agent(`review ${item} of ${draft}`));",
    );
    recorder.until_running(&["draft x", "draft y"]);
    recorder.answer("draft y").value(Some(json!("dy")));
    // The sibling reaches its next stage while the first item is still held.
    recorder.until_running(&["review y of dy"]);
    assert_eq!(recorder.running(), ["draft x", "review y of dy"]);
    recorder.answer("review y of dy").value(Some(json!("ry")));
    recorder.answer("draft x").value(Some(json!("dx")));
    recorder.answer("review x of dx").value(Some(json!("rx")));
    assert_eq!(run.returned(), json!(["rx", "ry"]));
}

#[test]
fn null_stops_its_slot_and_only_its_slot() {
    let recorder = Recorder::new();
    let value = returned(
        &recorder,
        "const calls = [];
         const result = await pipeline([1, null, 2, 3],
           (prev, item) => { calls.push(`one ${item}`); return item === 2 ? null : prev * 10; },
           (prev, item) => { calls.push(`two ${item}`); return prev + 1; });
         return { result, calls: calls.sort() };",
    );
    assert_eq!(
        value,
        json!({
            "result": [11, null, null, 31],
            "calls": ["one 1", "one 2", "one 3", "two 1", "two 3"]
        })
    );
}

#[test]
fn pipeline_takes_a_list_and_stages_and_reports_a_failed_slot() {
    let recorder = Recorder::new();
    let results = attempts(
        &recorder,
        "{
          text: () => pipeline('x', (item) => item),
          stage: () => pipeline([1], 'stage'),
          noItems: () => pipeline([], 'stage'),
          failing: () => pipeline([1, 2], (n) => { if (n === 2) throw new Error('two failed'); return n; }),
        }",
    );
    assert!(
        results["text"]
            .as_str()
            .is_some_and(|text| text.starts_with("TypeError: ") && text.contains("pipeline()")),
        "{}",
        results["text"]
    );
    assert!(
        functions_refusal(&results["stage"], "pipeline()"),
        "{}",
        results["stage"]
    );
    assert_eq!(results["noItems"], json!(["ran", []]));
    assert_eq!(results["failing"], json!(["ran", [1, null]]));
    assert_eq!(
        recorder.seen(),
        [Seen::Progress(Progress::SlotFailed {
            helper: Helper::Pipeline,
            index: 1,
            error: "two failed".into()
        })]
    );
}

/// What the refusal of a long list says, compared by its facts: an `Error` naming the helper,
/// the bound of 4096 items and the list's length.
fn length_refusal(result: &Value, helper: &str, length: &str) -> bool {
    result.as_str().is_some_and(|text| {
        text.starts_with("Error: ")
            && text.contains(helper)
            && text.contains("4096")
            && text.contains(length)
    })
}

#[test]
fn each_helper_takes_at_most_4096_items() {
    let recorder = Recorder::new();
    let value = returned(
        &recorder,
        "const thunks = (n) => Array.from({ length: n }, (_, i) => () => i);
         const items = (n) => Array.from({ length: n }, (_, i) => i);
         const refused = async (run) => {
           try { await run(); return 'ran'; } catch (error) { return `${error.name}: ${error.message}`; }
         };
         const all = await parallel(thunks(4096));
         const piped = await pipeline(items(4096), (n) => n + 1);
         return {
           parallel: [all.length, all[4095]],
           pipeline: [piped.length, piped[4095]],
           parallelOver: await refused(() => parallel(thunks(4097))),
           pipelineOver: await refused(() => pipeline(items(4097), (n) => n)),
         };",
    );
    assert_eq!(value["parallel"], json!([4096, 4095]));
    assert_eq!(value["pipeline"], json!([4096, 4096]));
    assert!(
        length_refusal(&value["parallelOver"], "parallel()", "4097"),
        "{value}"
    );
    assert!(
        length_refusal(&value["pipelineOver"], "pipeline()", "4097"),
        "{value}"
    );
}

// AC3: log(), phase(), console and the timers.

#[test]
fn log_and_phase_report_progress_and_the_phase_reaches_later_agents() {
    let recorder = Recorder::echoing();
    returned(
        &recorder,
        "log('starting'); log(42); log({ a: 1 }); log();
         await agent('before');
         phase('Research');
         await agent('during', { label: 'x' });
         phase(7);
         await agent('after');
         return 'done';",
    );
    assert_eq!(
        recorder.seen(),
        [
            log("starting"),
            log("42"),
            log("[object]"),
            log("undefined"),
            Seen::Agent(call("before", None, None)),
            Seen::Progress(Progress::Phase("Research".into())),
            Seen::Agent(call(
                "during",
                Some(json!({"label": "x"})),
                Some("Research")
            )),
            Seen::Progress(Progress::Phase("7".into())),
            Seen::Agent(call("after", None, Some("7"))),
        ]
    );
}

#[test]
fn console_methods_write_their_values_as_one_line() {
    let recorder = Recorder::new();
    returned(
        &recorder,
        "console.log('text', 1, true, null, undefined, { a: [1, 'b'] }, [1, 2]);
         console.info('info');
         console.debug('debug');
         console.error('broke', new TypeError('bad input'));
         console.warn('careful', {});
         console.log(10n, Symbol('s'), NaN, new Map([[1, 2]]), { when: new Date(0) });
         const cycle = {}; cycle.self = cycle;
         console.log(cycle, () => 1);
         console.log(Array.from({ length: 4097 }, () => 0));
         return 'done';",
    );
    let logs = recorder.logs();
    assert_eq!(
        logs[..7],
        [
            r#"text 1 true null  {"a":[1,"b"]} [1,2]"#,
            "info",
            "debug",
            "[error] broke TypeError: bad input",
            "[warn] careful {}",
            r#"[bigint]  null [object Map] {"when":{}}"#,
            "[object] () => 1",
        ]
    );
    // Compared by its facts: the value's type and the bound of 4096 items.
    assert!(
        logs[7].starts_with("[object: ") && logs[7].contains("4096"),
        "{}",
        logs[7]
    );
    assert_eq!(logs.len(), 8);
}

#[test]
fn a_timer_calls_back_once_the_clock_reaches_it() {
    let recorder = Recorder::new();
    let mut run = Run::start(
        &recorder,
        "setTimeout(() => log('fifty'), 50);
         setTimeout(() => log('twenty'), 20);
         const waited = new Promise((resolve) => setTimeout(resolve, 100));
         log('set');
         await waited;
         log('waited');
         return 'done';",
    );
    recorder.until_logged("set");
    assert_eq!(run.clock.pending(), 3);
    run.clock.advance(ms(20));
    recorder.until_logged("twenty");
    run.clock.advance(ms(30));
    recorder.until_logged("fifty");
    run.clock.advance(ms(49));
    // Nothing was due: the promise waits for the clock.
    assert_eq!(recorder.outcome(), None);
    assert_eq!(recorder.logs(), ["set", "twenty", "fifty"]);
    run.clock.advance(ms(1));
    assert_eq!(run.returned(), json!("done"));
    assert_eq!(recorder.logs(), ["set", "twenty", "fifty", "waited"]);
    assert_eq!(run.clock.pending(), 0);
}

#[test]
fn clear_timeout_cancels_a_timer_and_releases_it() {
    let recorder = Recorder::new();
    let mut run = Run::start(
        &recorder,
        "const kept = setTimeout(() => log('kept'), 10);
         const cleared = setTimeout(() => log('cleared'), 10);
         const byText = setTimeout(() => log('cleared by text'), 10);
         clearTimeout(cleared);
         clearTimeout(String(byText));
         clearTimeout({}); clearTimeout(undefined); clearTimeout(kept + 100);
         const waited = new Promise((resolve) => setTimeout(resolve, 20));
         log(`set ${typeof kept} ${kept !== cleared}`);
         await waited;
         return 'done';",
    );
    recorder.until_logged("set number true");
    assert_eq!(run.clock.pending(), 2);
    run.clock.advance(ms(20));
    assert_eq!(run.returned(), json!("done"));
    assert_eq!(recorder.logs(), ["set number true", "kept"]);
}

#[test]
fn timer_delays_are_read_as_the_reference_reads_them() {
    let recorder = Recorder::new();
    let mut run = Run::start(
        &recorder,
        "for (const delay of [30, '40', '', 'soon', -5, NaN, undefined, true, 1.5, Infinity, 2147483648])
           setTimeout(() => {}, delay);
         return 'set';",
    );
    assert_eq!(run.returned(), json!("set"));
    let longest = ms(2_147_483_647);
    assert_eq!(
        run.clock.asked(),
        [
            ms(30),
            ms(40),
            ms(0),
            ms(0),
            ms(1),
            ms(1),
            ms(0),
            ms(0),
            Duration::from_micros(1500),
            longest,
            longest
        ]
    );
}

#[test]
fn a_callback_that_throws_or_is_no_function_does_not_end_the_run() {
    let recorder = Recorder::new();
    let mut run = Run::start(
        &recorder,
        "setTimeout(() => { throw new Error('ignored'); }, 5);
         setTimeout('not a function', 5);
         const waited = new Promise((resolve) => setTimeout(resolve, 10));
         log('set');
         await waited;
         return 'still running';",
    );
    recorder.until_logged("set");
    run.clock.advance(ms(10));
    assert_eq!(run.returned(), json!("still running"));
}

#[test]
fn a_run_that_returns_releases_its_timers() {
    let recorder = Recorder::new();
    let mut run = Run::start(
        &recorder,
        "setTimeout(() => log('late'), 1000); return 'early';",
    );
    assert_eq!(run.returned(), json!("early"));
    assert_eq!(run.clock.pending(), 0);
    run.clock.advance(ms(2000));
    assert_eq!(recorder.logs(), Vec::<String>::new());
}

#[test]
fn the_wall_clock_answers_in_order_and_never_answers_a_released_timer() {
    let (later, answers) = mpsc::channel();
    let answer = |id| {
        let (call, answer) = Call::new(id);
        assert!(call.returned(Some(&later)).is_none());
        answer
    };
    let wall = Wall::default();
    let released = wall.after(ms(5), answer(1));
    let _last = wall.after(ms(40), answer(2));
    let _first = wall.after(ms(20), answer(3));
    drop(released);
    let order: Vec<_> = (0..2)
        .map(|_| answers.recv_timeout(WATCHDOG).unwrap().0)
        .collect();
    assert_eq!(order, [3, 2]);
}

#[test]
fn a_script_waits_on_the_wall_clock() {
    let recorder = Recorder::new();
    let globals = Globals::new(
        recorder.clone(),
        Arc::new(QuickJs::new(TEST)),
        Arc::new(Wall::default()),
        None,
    );
    let script = Script {
        body: "await new Promise((resolve) => setTimeout(resolve, 5)); return 'woke';".into(),
        args: None,
    };
    let outcome = QuickJs::new(TEST).run(&script, Box::new(globals), &Stop::default());
    assert_eq!(outcome, Outcome::Returned(Some(json!("woke"))));
}

// AC4: the budget.

#[test]
fn the_budget_without_a_target_is_unbounded() {
    let recorder = Recorder::new();
    assert_eq!(
        returned(
            &recorder,
            "return [budget.total, budget.spent(), budget.remaining() === Infinity,
                     Object.isFrozen(budget), Object.getPrototypeOf(budget)];"
        ),
        json!([null, 0, true, true, null])
    );
}

#[test]
fn the_budget_with_a_target_follows_the_spend_and_stops_at_zero() {
    let recorder = Recorder::new();
    recorder.spent.store(300, Ordering::SeqCst);
    let mut run = Run::launch(
        &recorder,
        "const first = [budget.total, budget.spent(), budget.remaining()];
         await agent('spend');
         const second = [budget.spent(), budget.remaining()];
         await agent('spend more');
         return [first, second, [budget.spent(), budget.remaining()]];",
        Some(1000),
        TEST,
        Stop::default(),
    );
    let spend = recorder.answer("spend");
    recorder.spent.store(950, Ordering::SeqCst);
    spend.value(None);
    let spend = recorder.answer("spend more");
    recorder.spent.store(1200, Ordering::SeqCst);
    spend.value(None);
    assert_eq!(
        run.returned(),
        json!([[1000, 300, 700], [950, 50], [1200, 0]])
    );
}

// Each kind of binding after a stop or a timeout: nothing reaches the application.

#[test]
fn object_members_reach_nothing_once_the_run_is_stopped() {
    let recorder = Recorder::new();
    let stop = Stop::default();
    recorder.stop_at(Trigger::Spent, &stop);
    let mut run = Run::launch(
        &recorder,
        "budget.spent();
         console.log('too late'); console.error('too late'); log('too late'); phase('too late');
         budget.remaining(); budget.spent();
         await agent('too late');",
        Some(10),
        TEST,
        stop,
    );
    assert_eq!(run.outcome(), Outcome::Stopped);
    assert_eq!(recorder.seen(), []);
    assert_eq!(recorder.spent_reads.load(Ordering::SeqCst), 1);
}

#[test]
fn a_helper_starts_no_slot_once_the_run_is_stopped() {
    for body in [
        "await parallel([() => agent('one'), () => agent('two'), () => log('three')]);",
        "await pipeline([1, 2], (n) => agent(`one ${n}`)); log('after');",
    ] {
        let recorder = Recorder::new();
        let stop = Stop::default();
        let first = if body.contains("parallel") {
            "one"
        } else {
            "one 1"
        };
        recorder.stop_at(Trigger::Agent(first.into()), &stop);
        let mut run = Run::launch(&recorder, body, None, TEST, stop);
        assert_eq!(run.outcome(), Outcome::Stopped);
        assert_eq!(
            recorder.seen(),
            [Seen::Agent(call(first, None, None))],
            "{body}"
        );
    }
}

#[test]
fn a_stop_releases_the_timers_and_their_callbacks_never_run() {
    let recorder = Recorder::new();
    let mut run = Run::start(
        &recorder,
        "setTimeout(() => { console.log('fired'); agent('from a timer'); }, 10);
         setTimeout(() => log('fired too'), 20);
         log('set');
         await new Promise(() => {});",
    );
    recorder.until_logged("set");
    assert_eq!(run.clock.pending(), 2);
    run.stop.stop();
    assert_eq!(run.outcome(), Outcome::Stopped);
    assert_eq!(run.clock.pending(), 0);
    run.clock.advance(ms(30));
    assert_eq!(recorder.seen(), [log("set")]);
}

/// A child that sets a timer and waits for its agent.
const WAITING: &str =
    "setTimeout(() => log('child timer'), 10); await agent('in the child'); log('child resumed'); return 1;";

#[test]
fn a_stop_ends_a_running_child_and_releases_its_timers() {
    let recorder = Recorder::new().child(named("waiting"), "waiting", WAITING);
    let mut run = Run::start(
        &recorder,
        "const result = await workflow('waiting'); log('parent resumed'); return result;",
    );
    recorder.until_running(&["in the child"]);
    assert_eq!(run.clock.pending(), 1);
    run.stop.stop();
    assert_eq!(run.outcome(), Outcome::Stopped);
    // The child's run ended before the parent's returned: its timer is released.
    assert_eq!(run.clock.pending(), 0);
    let seen = recorder.seen();
    recorder.answer("in the child").value(Some(json!("late")));
    run.clock.advance(ms(10));
    assert_eq!(recorder.seen(), seen);
    assert!(!seen.iter().any(|seen| matches!(
        seen,
        Seen::Progress(Progress::ChildDone { .. } | Progress::ChildFailed { .. })
    )));
}

#[test]
fn a_run_out_of_time_ends_its_child_and_releases_every_timer() {
    let recorder = Recorder::new().child(named("waiting"), "waiting", WAITING);
    let mut run = Run::launch(
        &recorder,
        "setTimeout(() => log('parent timer'), 10);
         workflow('waiting');
         parallel([() => agent('slot')]);
         await agent('ready');
         while (true) {}",
        None,
        SHORT,
        Stop::default(),
    );
    recorder.until_running(&["in the child", "slot"]);
    recorder.answer("ready").value(None);
    assert_eq!(run.outcome(), Outcome::Exhausted(Bound::Time));
    assert_eq!(run.clock.pending(), 0);
    let seen = recorder.seen();
    recorder.answer("in the child").value(None);
    recorder.answer("slot").error("late failure");
    run.clock.advance(ms(10));
    assert_eq!(recorder.seen(), seen);
}
