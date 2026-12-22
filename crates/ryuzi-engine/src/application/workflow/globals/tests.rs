//! The globals of a workflow script at the application host interface, run by the QuickJS
//! runner. The test is the application: it answers the agents when it chooses, resolves the
//! child workflows, sets the spend, and moves the clock the timers follow.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

mod chains;
mod heads;

use super::{
    AgentCall, Callbacks, ChildScript, Clock, Globals, Helper, Lineup, Progress, Reference,
    Resolution, Timer, Wall,
};
use crate::adapters::output::workflow::QuickJs;
use crate::application::tools::workflow::agents::Narrowing;
use crate::application::workflow::{
    too_large, too_much_held, Answer, Bound, Bounds, Call, Host, Outcome, Runner, Script,
    Settlement, Stop, BOUNDS, HELD_BYTES, SCRIPT_BYTES, VALUE_BYTES,
};

const TEST: Bounds = Bounds {
    memory: 32 << 20,
    ..BOUNDS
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
    /// Each call's prompt and replay key, apart from the call as [`Recorder::agents`] gives it.
    keys: Mutex<Vec<(String, String)>>,
    changed: Condvar,
    /// Agents answered during the call, by prompt; the others run until the test answers.
    replies: Mutex<HashMap<String, Result<Value, String>>>,
    /// Every agent without a reply is answered with its prompt.
    echo: bool,
    /// What [`Callbacks::ignores_model`] answers.
    ignores_model: bool,
    children: Mutex<HashMap<Reference, Result<ChildScript, String>>>,
    held_lookup: Mutex<Option<mpsc::Sender<Resolution>>>,
    spent: AtomicU64,
    spent_reads: AtomicUsize,
    time_per_read: Duration,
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

    fn keys(&self) -> Vec<(String, String)> {
        self.keys.lock().unwrap().clone()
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
    /// As a run's agents: a malformed narrowing option refuses the call.
    fn admit(&self, options: Option<&Value>) -> Result<(), String> {
        Narrowing::of(options).map(drop)
    }

    fn ignores_model(&self) -> bool {
        self.ignores_model
    }

    fn agent(&self, mut call: AgentCall, answer: Answer) {
        let key = std::mem::take(&mut call.key);
        self.keys.lock().unwrap().push((call.prompt.clone(), key));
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

    fn child(&self, reference: &Reference, answer: Resolution) {
        self.see(Seen::Child(reference.clone()));
        if let Some(hold) = self.held_lookup.lock().unwrap().take() {
            hold.send(answer).unwrap();
            return;
        }
        let result = self
            .children
            .lock()
            .unwrap()
            .get(reference)
            .cloned()
            .unwrap_or_else(|| Err(format!("no workflow {reference:?}")));
        answer.complete(result);
    }

    fn progress(&self, event: Progress) {
        self.see(Seen::Progress(event));
    }

    fn spent(&self) -> u64 {
        QuickJs::advance(self.time_per_read);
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
    copies: Arc<super::Copies>,
    recorder: Arc<Recorder>,
    clock: Manual,
    stop: Stop,
    worker: Option<JoinHandle<()>>,
    /// The run's `workflow()` calls, counted by what still holds them.
    lineup: Weak<Lineup>,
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
        let lineup = globals.lineup();
        let copies = globals.copies().unwrap();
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
            copies,
            recorder: recorder.clone(),
            clock,
            stop,
            worker: Some(worker),
            lineup,
        }
    }

    /// How many holders the run's `workflow()` calls have left: a stored script, a waiting or
    /// running child, a lookup still out, or the run's host itself.
    fn left(&self) -> usize {
        self.lineup.strong_count()
    }

    /// How many children of the run execute and how many wait for a place.
    fn line(&self) -> (usize, usize) {
        let lineup = self.lineup.upgrade().expect("the run has not ended");
        let line = lineup.line.lock().unwrap();
        (line.running, line.waiting.len())
    }

    /// How the run ended; it has returned once this does.
    fn outcome(&mut self) -> Outcome {
        let outcome = self
            .recorder
            .wait("the run's end", |state| state.outcome.clone());
        self.worker.take().unwrap().join().unwrap();
        assert_eq!(self.copies.held(), 0, "an ended run holds no arguments");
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
        key: String::new(),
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
fn parent_and_child_share_the_bound_on_pending_agent_answers() {
    let recorder = Recorder::new().child(named("hold"), "hold", "return await agent('child');");
    let mut run = Run::start(
        &recorder,
        "workflow('hold');
         await agent('ready');
         for (let n = 0; n < 999; n++) agent('pending ' + n);
         agent('over').catch(error => log(error.message));
         return 'done';",
    );
    recorder.until_running(&["child"]);
    recorder.answer("ready").value(None);
    assert_eq!(run.returned(), json!("done"));
    assert_eq!(recorder.running().len(), 1000);
    // Compare the refusal by the function and the limit it names.
    assert!(recorder
        .logs()
        .iter()
        .any(|message| { message.contains("agent()") && message.contains("1000") }));
}

#[test]
fn a_stopped_parent_drops_a_pending_lookup_and_ignores_its_late_reply() {
    let recorder = Recorder::new();
    let (hold, lookup) = mpsc::channel();
    *recorder.held_lookup.lock().unwrap() = Some(hold);
    let mut run = Run::start(
        &recorder,
        "setTimeout(() => log('timer'), 1); return await workflow('lookup');",
    );
    let reply = lookup.recv_timeout(WATCHDOG).unwrap();
    run.stop.stop();
    assert_eq!(run.outcome(), Outcome::Stopped);
    assert_eq!(run.clock.pending(), 0);
    reply.complete(Ok(ChildScript {
        name: "lookup".into(),
        body: "log('late');".into(),
    }));
    assert_eq!(recorder.seen(), [Seen::Child(named("lookup"))]);
}

#[test]
fn a_child_uses_the_arguments_current_when_a_held_lookup_answers() {
    let recorder = Recorder::new();
    let (hold, lookup) = mpsc::channel();
    *recorder.held_lookup.lock().unwrap() = Some(hold);
    let mut run = Run::start(
        &recorder,
        "const data = { value: 1 };
         const result = workflow('copy', data);
         data.value = await agent('edit');
         log('edited');
         return await result;",
    );
    let reply = lookup.recv_timeout(WATCHDOG).unwrap();
    recorder.answer("edit").value(Some(json!(7)));
    recorder.until_logged("edited");
    reply.complete(Ok(ChildScript {
        name: "copy".into(),
        body: "return args.value;".into(),
    }));
    assert_eq!(run.returned(), json!(7));
}

#[test]
fn a_child_copies_arguments_after_the_name_resolves() {
    let recorder = Recorder::new().child(named("copy"), "copy", "return args;");
    let value = returned(
        &recorder,
        "const data = { value: 1 };
         const result = workflow('copy', data);
         data.value = 2;
         await Promise.resolve();
         data.value = 3;
         return await result;",
    );
    assert_eq!(value, json!({"value": 3}));
}

#[test]
fn child_references_and_options_take_enumerable_data_once() {
    let recorder = Recorder::echoing().child(
        Reference::ScriptPath("input.js".into()),
        "copy",
        "return args;",
    );
    let result = returned(
        &recorder,
        "let reads = 0;
         const ref = { get scriptPath() { reads++; return 'input.js'; } };
         const data = { label: 'saved', toJSON() { return 'converted'; } };
         await agent('task', data);
         const child = await workflow(ref, data);
         return [reads, child];",
    );
    assert_eq!(result, json!([1, {"label": "saved"}]));
    assert_eq!(
        recorder.agents(),
        [call("task", Some(json!({"label": "saved"})), None)]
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
fn a_child_bound_rejects_its_call_and_releases_its_timer() {
    for (cause, fact) in [
        ("budget.spent();", "time"),
        ("new ArrayBuffer(40 * 1024 * 1024);", "memory"),
    ] {
        let recorder = Arc::new(Recorder {
            time_per_read: TEST.stretch,
            ..Recorder::default()
        })
        .child(
            named("limited"),
            "limited",
            &format!("setTimeout(() => log('late'), 10); {cause} log('after');"),
        );
        let mut run = Run::start(
            &recorder,
            "try { await workflow('limited'); } catch (error) { return error.message; }",
        );
        let value = run.returned();
        // The error identifies the child and which bound ended it.
        let message = value.as_str().unwrap();
        assert!(
            message.contains("limited") && message.contains(fact),
            "{message}"
        );
        assert!(matches!(
            recorder.seen().last(),
            Some(Seen::Progress(Progress::ChildFailed { error, .. })) if error.contains(message)
        ));
        assert_eq!(run.clock.asked(), [ms(10)]);
        assert_eq!(run.clock.pending(), 0);
        assert!(recorder.logs().is_empty());
    }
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
fn each_helper_starts_a_new_stretch_after_the_caller_yields() {
    let recorder = Arc::new(Recorder {
        time_per_read: Duration::from_secs(18),
        ..Recorder::default()
    });
    let value = returned(
        &recorder,
        "budget.spent();
         await parallel([() => budget.spent()]);
         return await pipeline([1], () => budget.spent());",
    );
    assert_eq!(value, json!([0]));
    assert_eq!(recorder.spent_reads.load(Ordering::SeqCst), 3);
}

#[test]
fn helpers_wait_for_the_next_turn_before_reading_their_inputs() {
    let recorder = Recorder::new();
    let value = returned(
        &recorder,
        "const jobs = [() => 1], items = [1];
         const first = parallel(jobs);
         const second = pipeline(items, n => n * 2);
         await Promise.resolve();
         jobs.push(() => 2);
         items.push(2);
         return [await first, await second];",
    );
    assert_eq!(value, json!([[1, 2], [2, 4]]));
}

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
fn the_host_validates_helper_counts_for_both_helpers() {
    let mut globals = Globals::new(
        Recorder::new(),
        Arc::new(QuickJs::new(TEST)),
        Arc::new(Manual::default()),
        None,
    );
    for helper in ["parallel", "pipeline"] {
        for length in [4097, 4096] {
            let (call, answer) = Call::new(0);
            globals.call("__ryuzi$count", vec![json!(helper), json!(length)], answer);
            let reply = call.returned(None);
            if length == 4096 {
                assert_eq!(reply, Some(Settlement::Value(Some(json!(4096)))));
            } else {
                assert!(matches!(reply, Some(Settlement::Error(_))), "{reply:?}");
            }
        }
    }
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
fn console_copies_enumerable_data_once_before_formatting() {
    let recorder = Recorder::new();
    let reads = returned(
        &recorder,
        "let reads = 0;
         const sample = { get number() { return ++reads; } };
         console.log(sample, { nested: { value: 4, toJSON() { return 'other'; } } });
         console.log({ value: new Number(3), text: new String('x') });
         console.log({ keep: 1, get missing() { throw new Error('unavailable'); } });
         return reads;",
    );
    assert_eq!(reads, json!(1));
    assert_eq!(
        recorder.logs(),
        [
            r#"{"number":1} {"nested":{"value":4}}"#,
            r#"{"value":{},"text":{"0":"x"}}"#,
            r#"{"keep":1}"#,
        ]
    );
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
fn the_host_rejects_oversized_argument_lists_before_dispatch() {
    let recorder = Recorder::echoing().child(named("copy"), "copy", "return args.length;");
    let results = attempts(
        &recorder,
        "{
          valid: () => workflow('copy', Array(4096).fill(0)),
          child: () => workflow('copy', { values: Array(4097).fill(0) }),
          agent: () => agent('opts', { values: Array(4097).fill(0) }),
        }",
    );
    assert_eq!(results["valid"], json!(["ran", 4096]));
    for (key, name) in [("child", "workflow()"), ("agent", "agent()")] {
        assert!(length_refusal(&results[key], name, "4097"), "{results:?}");
    }
    assert!(recorder.agents().is_empty());
}

#[test]
fn the_clock_only_receives_valid_host_requests_with_bounded_delays() {
    let clock = Manual::default();
    let mut globals = Globals::new(
        Recorder::new(),
        Arc::new(QuickJs::new(TEST)),
        Arc::new(clock.clone()),
        None,
    );
    let timer = globals
        .functions()
        .into_iter()
        .find(|function| function.name.ends_with("$timer"))
        .unwrap();
    let mut request = |id, delay| {
        let (call, answer) = Call::new(1);
        globals.call(&timer.name, vec![id, delay], answer);
        call.returned(None)
    };
    assert!(request(json!(1), json!(2147483648_u64)).is_none());
    assert!(request(json!(2), json!(-10)).is_none());
    assert_eq!(clock.asked(), [ms(2147483647), ms(1)]);
    assert!(matches!(
        request(Value::Null, json!(0)),
        Some(Settlement::Error(_))
    ));
    assert_eq!(clock.pending(), 2);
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
         setTimeout(\"log('evaluated')\", 5);
         const waited = new Promise((resolve) => setTimeout(resolve, 10));
         log('set');
         await waited;
         return 'still running';",
    );
    recorder.until_logged("set");
    run.clock.advance(ms(10));
    assert_eq!(run.returned(), json!("still running"));
    assert_eq!(recorder.logs(), ["set"]);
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
    let start = Instant::now();
    wall.0.due().now = Some(start);
    let released = wall.after(ms(5), answer(1));
    let _last = wall.after(ms(40), answer(2));
    let _first = wall.after(ms(20), answer(3));
    drop(released);
    wall.0.due().now = Some(start + ms(40));
    wall.0.woken.notify_one();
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
fn ending_a_parent_stops_both_active_children_and_releases_their_timers() {
    let recorder = Recorder::new()
        .child(
            named("one"),
            "one",
            "setTimeout(() => log('one'), 1); await agent('one');",
        )
        .child(
            named("two"),
            "two",
            "setTimeout(() => log('two'), 1); await agent('two');",
        );
    let mut run = Run::start(
        &recorder,
        "return await Promise.all([workflow('one'), workflow('two')]);",
    );
    recorder.until_running(&["one", "two"]);
    assert_eq!(run.clock.pending(), 2);
    run.stop.stop();
    assert_eq!(run.outcome(), Outcome::Stopped);
    assert_eq!(run.clock.pending(), 0);
    let events = recorder.seen();
    recorder.answer("one").value(None);
    recorder.answer("two").value(None);
    run.clock.advance(ms(1));
    assert_eq!(events, recorder.seen());
}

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
    let recorder = Arc::new(Recorder {
        time_per_read: TEST.stretch,
        ..Recorder::default()
    })
    .child(named("waiting"), "waiting", WAITING);
    let mut run = Run::launch(
        &recorder,
        "setTimeout(() => log('parent timer'), 10);
         workflow('waiting');
         parallel([() => agent('slot')]);
         await agent('ready');
         budget.spent();
         while (true) {}",
        None,
        TEST,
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

#[test]
fn a_memory_end_stops_the_child_and_releases_every_timer() {
    let recorder = Recorder::new().child(named("waiting"), "waiting", WAITING);
    let mut run = Run::start(
        &recorder,
        "setTimeout(() => log('parent timer'), 10);
         workflow('waiting');
         pipeline([1], () => agent('slot'));
         await agent('ready');
         try { new ArrayBuffer(40 * 1024 * 1024); }
         catch {
           log('late'); phase('late'); console.warn('late'); budget.spent();
           setTimeout(() => {}, 20); agent('late'); workflow('late');
         }",
    );
    recorder.until_running(&["in the child", "slot"]);
    assert_eq!(run.clock.pending(), 2);
    let seen = recorder.seen();
    recorder.answer("ready").value(None);
    assert_eq!(run.outcome(), Outcome::Exhausted(Bound::Memory));
    assert_eq!(run.clock.pending(), 0);
    recorder.answer("in the child").value(None);
    recorder.answer("slot").error("late failure");
    run.clock.advance(ms(30));
    assert_eq!(recorder.seen(), seen);
    assert_eq!(recorder.spent_reads.load(Ordering::SeqCst), 0);
    assert_eq!(run.clock.asked(), [ms(10), ms(10)]);
}

// How many child workflows run at once (the orchestrator's ruling of 2026-12-21 on ticket 42):
// 16 run, further calls wait in the order of the calls, 1000 calls at most are outstanding, and
// every end of the parent ends the waiting calls too.

/// A child that writes its argument as it starts, then returns its agent's answer.
const QUEUED: &str = "log(`start ${args}`); return await agent(`child ${args}`);";

fn prompts(numbers: impl IntoIterator<Item = usize>) -> Vec<String> {
    numbers.into_iter().map(|n| format!("child {n}")).collect()
}

fn until_all_run(recorder: &Recorder, prompts: &[String]) {
    let prompts: Vec<&str> = prompts.iter().map(String::as_str).collect();
    recorder.until_running(&prompts);
}

/// The arguments of the `QUEUED` children that started, in the order they started.
fn starts(recorder: &Recorder) -> Vec<String> {
    recorder
        .logs()
        .into_iter()
        .filter_map(|line| line.strip_prefix("[queued] start ").map(str::to_owned))
        .collect()
}

#[test]
fn sixteen_children_run_at_once_and_the_others_start_in_call_order() {
    let recorder = Recorder::new().child(named("queued"), "queued", QUEUED);
    let mut run = Run::start(
        &recorder,
        "const calls = [];
         for (let n = 0; n < 19; n++) calls.push(workflow('queued', n));
         await agent('all called');
         log('all called');
         return await Promise.all(calls);",
    );
    until_all_run(&recorder, &prompts(0..16));
    recorder.answer("all called").value(None);
    // Every call reached the host before this line: 16 children run and 3 wait.
    recorder.until_logged("all called");
    assert_eq!(run.line(), (16, 3));
    let mut first = starts(&recorder);
    first.sort_by_key(|n| n.parse::<usize>().unwrap());
    assert_eq!(first, (0..16).map(|n| n.to_string()).collect::<Vec<_>>());
    recorder.answer("child 3").value(Some(json!(3)));
    recorder.until_running(&["child 16"]);
    assert_eq!(starts(&recorder)[16..], ["16"]);
    recorder.answer("child 0").value(Some(json!(0)));
    recorder.until_running(&["child 17"]);
    assert_eq!(starts(&recorder)[16..], ["16", "17"]);
    for n in (1..18).filter(|n| *n != 3) {
        recorder.answer(&format!("child {n}")).value(Some(json!(n)));
    }
    recorder.answer("child 18").value(Some(json!(18)));
    assert_eq!(run.returned(), json!((0..19).collect::<Vec<_>>()));
    assert_eq!(starts(&recorder)[16..], ["16", "17", "18"]);
    assert_eq!(run.left(), 0);
}

#[test]
fn a_thousand_child_calls_are_outstanding_at_most_and_the_next_is_refused() {
    let recorder = Recorder::new().child(named("queued"), "queued", QUEUED);
    let mut run = Run::start(
        &recorder,
        "for (let n = 0; n < 1000; n++) workflow('queued', n);
         workflow('queued', 1000).then(
           () => log('accepted'),
           (error) => log(`refused: ${error instanceof Error} ${error.message}`),
         );
         await agent('refused');
         return 'returned';",
    );
    until_all_run(&recorder, &prompts(0..16));
    recorder.answer("refused").value(None);
    assert_eq!(run.returned(), json!("returned"));
    let refusals: Vec<_> = recorder
        .logs()
        .into_iter()
        .filter(|line| line.starts_with("refused: ") || line == "accepted")
        .collect();
    // Compared by its facts: an Error the script catches, naming workflow() and the limit.
    assert_eq!(refusals.len(), 1, "{refusals:?}");
    assert!(
        refusals[0].starts_with("refused: true ")
            && refusals[0].contains("workflow()")
            && refusals[0].contains("1000"),
        "{refusals:?}"
    );
    // The parent's return dropped the 984 waiting calls and ended the 16 running children.
    assert_eq!(starts(&recorder).len(), 16);
    assert_eq!(run.left(), 0);
    let seen = recorder.seen();
    for prompt in prompts(0..16) {
        recorder.answer(&prompt).value(None);
    }
    assert_eq!(recorder.seen(), seen);
}

#[test]
fn every_end_of_the_parent_drops_its_waiting_children_and_ends_its_running_ones() {
    const CHILD: &str =
        "setTimeout(() => log('child timer'), 10); return await agent(`child ${args}`);";
    for (end, how) in [
        (Outcome::Stopped, "await new Promise(() => {});"),
        (
            Outcome::Exhausted(Bound::Time),
            "budget.spent(); while (true) {}",
        ),
        (
            Outcome::Exhausted(Bound::Memory),
            "try { new ArrayBuffer(40 * 1024 * 1024); } catch {} await new Promise(() => {});",
        ),
    ] {
        let recorder = Arc::new(Recorder {
            time_per_read: TEST.stretch,
            ..Recorder::default()
        })
        .child(named("queued"), "queued", CHILD);
        // The first call's lookup stays with the application; 16 children run and one waits.
        let (hold, lookup) = mpsc::channel();
        *recorder.held_lookup.lock().unwrap() = Some(hold);
        let mut run = Run::start(
            &recorder,
            &format!(
                "for (let n = 0; n < 18; n++) workflow('queued', n);
                 await agent('all called');
                 log('all called');
                 await agent('end now');
                 {how}"
            ),
        );
        let held = lookup.recv_timeout(WATCHDOG).unwrap();
        until_all_run(&recorder, &prompts(1..17));
        assert_eq!(run.clock.pending(), 16, "{how}");
        recorder.answer("all called").value(None);
        recorder.until_logged("all called");
        let end_now = recorder.answer("end now");
        assert_eq!(run.line(), (16, 1), "{how}");
        end_now.value(None);
        if end == Outcome::Stopped {
            run.stop.stop();
        }
        assert_eq!(run.outcome(), end);
        // No child runs and no timer waits. Only the lookup the application holds keeps a place.
        assert_eq!(run.clock.pending(), 0, "{how}");
        assert_eq!(run.left(), 1, "{how}");
        let seen = recorder.seen();
        for prompt in prompts(1..17) {
            recorder.answer(&prompt).value(None);
        }
        held.complete(Ok(ChildScript {
            name: "queued".into(),
            body: CHILD.into(),
        }));
        run.clock.advance(ms(10));
        assert_eq!(recorder.seen(), seen, "{how}");
        assert_eq!(run.left(), 0, "{how}");
        let started = seen
            .iter()
            .filter(|seen| matches!(seen, Seen::Progress(Progress::ChildStarted { .. })))
            .count();
        assert_eq!(started, 16, "{how}");
    }
}

// Scripts written to break the globals. Each global still ends in a value or in an error the
// script can catch, within the run's bounds, and the application sees only what the host checked.

#[test]
fn values_nested_far_beyond_any_real_one_are_refused_or_written_as_their_type() {
    let recorder = Recorder::echoing()
        .child(named("copy"), "copy", "return args;")
        .child(
            named("deep"),
            "deep",
            "let deep = []; for (let n = 0; n < 100000; n++) deep = [deep]; return deep;",
        )
        .child(
            named("past"),
            "past",
            "let past = 0; for (let n = 0; n < 200; n++) past = [past]; return past;",
        );
    let results = attempts(
        &recorder,
        "(() => {
           let deep = [];
           for (let n = 0; n < 100000; n++) deep = [deep];
           // Past the 128 levels the host reads, but well within the script's stack.
           let past = 0;
           for (let n = 0; n < 200; n++) past = { past };
           return {
             agent: () => agent('deep', { deep }),
             workflow: () => workflow('copy', deep),
             returned: () => workflow('deep'),
             pastAgent: () => agent('past', past),
             pastWorkflow: () => workflow('copy', past),
             pastReturned: () => workflow('past'),
             console: () => { console.log(deep, 'next'); return 'written'; },
             log: () => { log(deep); return 'written'; },
             slot: () => parallel([() => { throw deep; }, () => 'kept']),
             after: () => agent('after'),
           };
         })()",
    );
    for refused in [
        "agent",
        "workflow",
        "returned",
        "pastAgent",
        "pastWorkflow",
        "pastReturned",
    ] {
        assert!(results[refused].is_string(), "{refused}: {results:?}");
    }
    assert_eq!(results["console"], json!(["ran", "written"]));
    assert_eq!(results["log"], json!(["ran", "written"]));
    assert_eq!(results["slot"], json!(["ran", [null, "kept"]]));
    assert_eq!(results["after"], json!(["ran", "after"]));
    assert_eq!(recorder.agents(), [call("after", None, None)]);
    assert_eq!(recorder.logs(), ["[object] next", "[object]"]);
    let reported: Vec<_> = recorder
        .seen()
        .into_iter()
        .filter(|seen| matches!(seen, Seen::Progress(Progress::SlotFailed { .. })))
        .collect();
    assert_eq!(
        reported,
        [Seen::Progress(Progress::SlotFailed {
            helper: Helper::Parallel,
            index: 0,
            error: "[object]".into()
        })]
    );
}

#[test]
fn a_cyclic_value_is_refused_where_it_crosses_and_written_as_its_type() {
    let recorder = Recorder::echoing()
        .child(named("copy"), "copy", "return args;")
        .child(
            Reference::ScriptPath("input.js".into()),
            "path",
            "return 'by path';",
        );
    let results = attempts(
        &recorder,
        "(() => {
           const cyclic = { name: 'loop' };
           cyclic.self = cyclic;
           const list = [1];
           list.push(list);
           const shared = { x: 1 };
           return {
             agent: () => agent('cyclic', cyclic),
             workflow: () => workflow('copy', { list }),
             reference: () => workflow({ scriptPath: 'input.js', cyclic }),
             shared: () => agent('shared', { a: shared, b: [shared, shared] }),
             console: () => { console.log(cyclic, list, 'next'); return 'written'; },
             slot: () => parallel([() => { throw cyclic; }]),
           };
         })()",
    );
    for refused in ["agent", "workflow"] {
        assert!(results[refused].is_string(), "{refused}: {results:?}");
    }
    assert_eq!(results["reference"], json!(["ran", "by path"]));
    assert_eq!(results["shared"], json!(["ran", "shared"]));
    assert_eq!(results["console"], json!(["ran", "written"]));
    assert_eq!(results["slot"], json!(["ran", [null]]));
    assert_eq!(
        recorder.agents(),
        [call(
            "shared",
            Some(json!({"a": {"x": 1}, "b": [{"x": 1}, {"x": 1}]})),
            None
        )]
    );
    assert_eq!(recorder.logs(), ["[object] [object] next"]);
}

#[test]
fn values_that_change_between_reads_are_read_once() {
    let recorder = Recorder::echoing();
    let value = returned(
        &recorder,
        "const reads = { length: 0, items: 0, phase: 0, valueOf: 0, keys: 0 };
         // A list whose length and items answer differently on each read.
         const shifting = new Proxy([() => 'a', () => 'b'], {
           get(target, key) {
             if (key === 'length') return ++reads.length <= 2 ? 2 : 5000;
             if (key === '0' || key === '1') return ++reads.items <= 2 ? target[key] : 'swapped';
             return target[key];
           },
         });
         // A list whose length is an object that grows after it was first read as a number.
         const growing = new Proxy([1, 2], {
           get(target, key) {
             if (key !== 'length') return target[key];
             let read = 0;
             return { valueOf: () => (reads.valueOf++, ++read === 1 ? 2 : 1e9) };
           },
         });
         // Options whose keys and a getter change between reads.
         const changing = new Proxy({}, {
           ownKeys: () => (++reads.keys === 1 ? ['phase'] : ['phase', 'extra']),
           getOwnPropertyDescriptor: () => ({ enumerable: true, configurable: true }),
           get: (target, key) => (key === 'phase' ? `read ${++reads.phase}` : 'extra'),
         });
         const values = await parallel(shifting);
         const piped = await pipeline(shifting, (value) => value);
         console.log(growing);
         await agent('options', { list: growing, changing });
         let helper;
         try { await parallel(growing); helper = 'ran'; } catch (error) { helper = error instanceof Error; }
         return { values, piped, helper, reads };",
    );
    assert_eq!(
        value,
        json!({
            "values": ["a", "b"],
            "piped": ["swapped", "swapped"],
            "helper": true,
            "reads": {"length": 2, "items": 4, "phase": 1, "valueOf": 2, "keys": 1},
        })
    );
    assert_eq!(recorder.logs(), ["[1,2]"]);
    assert_eq!(
        recorder.agents(),
        [call(
            "options",
            Some(json!({"list": [1, 2], "changing": {"phase": "read 1"}})),
            None
        )]
    );
}

#[test]
fn thenables_settle_their_slot_once_and_one_that_never_settles_holds_only_its_helper() {
    let recorder = Recorder::echoing();
    let mut run = Run::start(
        &recorder,
        "const twice = { then(resolve) { resolve('first'); resolve('second'); } };
         const late = { then(resolve, reject) { resolve('kept'); reject(new Error('late')); throw new Error('later'); } };
         const broken = { get then() { throw new Error('no then'); } };
         const values = await parallel([() => twice, () => late, () => broken, () => agent('real')]);
         const piped = await pipeline([twice, broken], (value) => ({
           then(resolve) { resolve(`${value} piped`); resolve('again'); },
         }));
         const held = parallel([() => ({ then() {} }), () => agent('slot')]);
         held.then(() => log('settled'));
         await agent('after');
         log(JSON.stringify([values, piped]));
         await held;",
    );
    let line = r#"[["first","kept",null,"real"],["first piped",null]]"#;
    recorder.until_logged(line);
    run.stop.stop();
    assert_eq!(run.outcome(), Outcome::Stopped);
    assert_eq!(recorder.logs(), [line]);
    let reported: Vec<_> = recorder
        .seen()
        .into_iter()
        .filter_map(|seen| match seen {
            Seen::Progress(failed @ Progress::SlotFailed { .. }) => Some(failed),
            _ => None,
        })
        .collect();
    assert_eq!(
        reported,
        [
            Progress::SlotFailed {
                helper: Helper::Parallel,
                index: 2,
                error: "no then".into()
            },
            Progress::SlotFailed {
                helper: Helper::Pipeline,
                index: 1,
                error: "no then".into()
            }
        ]
    );
    assert_eq!(run.left(), 0);
}

#[test]
fn callbacks_that_throw_hostile_values_end_only_their_own_slot_or_timer() {
    let recorder = Recorder::new();
    let mut run = Run::start(
        &recorder,
        "const hostile = {
           get message() { throw new Error('message getter'); },
           toString() { throw new Error('toString'); },
         };
         const revoked = Proxy.revocable({}, {});
         revoked.revoke();
         const values = await parallel([
           () => { throw hostile; },
           () => { throw revoked.proxy; },
           () => { throw Symbol('thrown'); },
           async () => { throw new Error('async'); },
         ]);
         const piped = await pipeline([1], () => { throw hostile; });
         setTimeout(() => { throw hostile; }, 0);
         setTimeout(() => { throw revoked.proxy; }, 0);
         const waited = new Promise((resolve) => setTimeout(resolve, 0));
         console.log(hostile, revoked.proxy, 'next');
         log('set');
         await waited;
         return [values, piped];",
    );
    recorder.until_logged("set");
    run.clock.advance(ms(0));
    assert_eq!(run.returned(), json!([[null, null, null, null], [null]]));
    assert_eq!(recorder.logs(), ["{} [object] next", "set"]);
    let failed = |helper, index, error: &str| Progress::SlotFailed {
        helper,
        index,
        error: error.into(),
    };
    let reported: Vec<_> = recorder
        .seen()
        .into_iter()
        .filter_map(|seen| match seen {
            Seen::Progress(failed @ Progress::SlotFailed { .. }) => Some(failed),
            _ => None,
        })
        .collect();
    assert_eq!(
        reported,
        [
            failed(Helper::Parallel, 0, "[object]"),
            failed(Helper::Parallel, 1, "[object]"),
            failed(Helper::Parallel, 2, "Symbol(thrown)"),
            failed(Helper::Parallel, 3, "async"),
            failed(Helper::Pipeline, 0, "[object]"),
        ]
    );
    assert_eq!(run.clock.pending(), 0);
}

#[test]
fn built_ins_replaced_after_the_prelude_ran_do_not_change_the_globals() {
    let recorder = Recorder::echoing()
        .child(named("empty"), "empty", "return;")
        .child(named("fails"), "fails", "throw new TypeError('no input');");
    let mut run = Run::start(
        &recorder,
        "Promise.prototype.then = function () { throw new Error('then replaced'); };
         Object.prototype.returned = 'forged';
         Object.prototype.get = function () { return 'forged'; };
         Array.isArray = () => false;
         JSON.stringify = () => 'forged';
         Object.keys = () => [];
         WeakMap.prototype.get = function () { throw new Error('weak map'); };
         Math.min = () => -1;
         String = () => 'forged';
         const results = {};
         const attempt = async (name, run) => {
           try { results[name] = await run(); }
           catch (error) { results[name] = `${error.name}: ${error.message}`; }
         };
         await attempt('agent', () => agent('agent', { keep: [1] }));
         await attempt('parallel', () => parallel([() => 'a', () => agent('b')]));
         await attempt('pipeline', () => pipeline([1, 2], (n) => n * 10));
         await attempt('empty', async () => [await workflow('empty')]);
         await attempt('fails', () => workflow('fails'));
         console.log({ x: [1] }, 7);
         const fired = new Promise((resolve) => setTimeout(() => resolve('fired'), 5));
         log('timer set');
         await attempt('timer', () => fired);
         return results;",
    );
    recorder.until_logged("timer set");
    run.clock.advance(ms(5));
    assert_eq!(
        run.returned(),
        json!({
            "agent": "agent",
            "parallel": ["a", "b"],
            "pipeline": [10, 20],
            "empty": [null],
            "fails": "TypeError: no input",
            "timer": "fired",
        })
    );
    assert_eq!(recorder.logs(), [r#"{"x":[1]} 7"#, "timer set"]);
    assert_eq!(run.clock.asked(), [ms(5)]);
    assert_eq!(
        recorder.agents(),
        [
            call("agent", Some(json!({"keep": [1]})), None),
            call("b", None, None)
        ]
    );
}

#[test]
fn wide_values_cross_whole_and_a_copy_past_the_memory_bound_ends_the_run() {
    let recorder = Recorder::echoing();
    let value = returned(
        &recorder,
        "const wide = {};
         for (let n = 0; n < 50000; n++) wide['k' + n] = n;
         await agent('wide', wide);
         console.log(wide);
         return 'crossed';",
    );
    assert_eq!(value, json!("crossed"));
    let options = recorder.agents()[0].options.clone().unwrap();
    assert_eq!(options.as_object().unwrap().len(), 50000);
    assert_eq!(options["k49999"], json!(49999));
    let logs = recorder.logs();
    assert!(logs[0].starts_with(r#"{"k0":0,"k1":1,"#) && logs[0].ends_with(r#""k49999":49999}"#));

    // A value of 41 objects whose text doubles at each level: its copy is small, its JSON is not.
    let recorder = Recorder::new();
    let mut run = Run::start(
        &recorder,
        "setTimeout(() => log('timer'), 10);
         let bomb = { leaf: 'x'.repeat(64) };
         for (let n = 0; n < 40; n++) bomb = { a: bomb, b: bomb };
         console.log(bomb);
         log('after');",
    );
    assert_eq!(run.outcome(), Outcome::Exhausted(Bound::Memory));
    assert_eq!(recorder.logs(), Vec::<String>::new());
    assert_eq!(run.clock.pending(), 0);
}

#[test]
fn an_index_setter_on_the_array_prototype_makes_every_global_fail_where_the_script_can_catch() {
    // The runner hands a host call its arguments as a list, and the engine's JSON copy keeps its
    // own list: such a setter refuses both. Releasing existing numeric handles is tested below.
    let recorder = Recorder::echoing();
    let mut run = Run::start(
        &recorder,
        "Object.defineProperty(Array.prototype, '0', {
           configurable: true,
           set() { throw new Error('index setter'); },
         });
         const results = {};
         const attempts = {
           agent: () => agent('refused'),
           workflow: () => workflow('refused'),
           parallel: () => parallel([() => 1]),
           pipeline: () => pipeline([1]),
           log: () => log('refused'),
           phase: () => phase('refused'),
           console: () => console.log('refused'),
           spent: () => budget.spent(),
           timer: () => setTimeout(() => {}, 0),
         };
         for (const name of Object.keys(attempts)) {
           try { results[name] = ['ran', await attempts[name]()]; }
           catch (error) { results[name] = error instanceof Error; }
         }
         delete Array.prototype[0];
         return results;",
    );
    assert_eq!(
        run.returned(),
        json!({"agent": true, "workflow": true, "parallel": true, "pipeline": true,
            "log": true, "phase": true, "console": true, "spent": true, "timer": true})
    );
    assert_eq!(recorder.seen(), []);
    assert_eq!(run.clock.asked(), Vec::<Duration>::new());
}

#[test]
fn waiting_children_keep_call_order_when_lookups_finish_in_reverse() {
    let recorder = Recorder::new().child(named("queued"), "queued", QUEUED);
    let mut run = Run::start(
        &recorder,
        "for (let i = 0; i < 16; i++) workflow('queued', i);
         await agent('full');
         const first = workflow('queued', 16);
         const second = workflow('queued', 17);
         await agent('lookups');
         // Even an immediate agent reply must give both deferred lookup answers a turn.
         await parallel([]);
         log('both ready');
         return await Promise.race([first, second]);",
    );
    until_all_run(&recorder, &prompts(0..16));
    let (hold, lookup) = mpsc::channel();
    *recorder.held_lookup.lock().unwrap() = Some(hold);
    recorder.answer("full").value(None);
    let held = lookup.recv_timeout(WATCHDOG).unwrap();
    let lookups = recorder.answer("lookups");
    held.complete(Ok(ChildScript {
        name: "queued".into(),
        body: QUEUED.into(),
    }));
    lookups.value(None);
    recorder.until_logged("both ready");
    assert_eq!(run.line(), (16, 2));
    recorder.answer("child 0").value(None);
    let next = recorder.wait("the next child", |state| {
        state.running.iter().find_map(|(name, _)| {
            matches!(name.as_str(), "child 16" | "child 17").then(|| name.clone())
        })
    });
    assert_eq!(next, "child 16");
    recorder.answer(&next).value(Some(json!(16)));
    assert_eq!(run.returned(), json!(16));
}

#[test]
fn a_failed_copy_releases_its_place_even_when_array_writes_throw() {
    let recorder = Recorder::new().child(named("copy"), "copy", "return args;");
    let mut run = Run::start(
        &recorder,
        "const child = workflow('copy', 42);
         Object.defineProperty(Array.prototype, '0', {
           configurable: true, set() { throw new Error('index setter'); }
         });
         let failed = false;
         try { await child; } catch (error) { failed = error instanceof Error; }
         delete Array.prototype[0];
         await agent('check');
         return failed;",
    );
    let check = recorder.answer("check");
    assert_eq!(run.left(), 1, "only the host should hold the lineup");
    check.value(None);
    assert_eq!(run.returned(), json!(true));
    assert_eq!(
        recorder.seen(),
        [
            Seen::Child(named("copy")),
            Seen::Agent(call("check", None, None))
        ]
    );
}

#[test]
fn clearing_an_existing_timer_releases_it_even_when_array_writes_throw() {
    let recorder = Recorder::new();
    let mut run = Run::start(
        &recorder,
        "const id = setTimeout(() => log('unexpected'), 10);
         Object.defineProperty(Array.prototype, '0', {
           configurable: true, set() { throw new Error('index setter'); }
         });
         try { clearTimeout(id); } catch (error) { if (!(error instanceof Error)) throw error; }
         delete Array.prototype[0];
         await agent('check');
         return true;",
    );
    let check = recorder.answer("check");
    assert_eq!(run.clock.pending(), 0);
    check.value(None);
    assert_eq!(run.returned(), json!(true));
    assert!(recorder.logs().is_empty());
}

#[test]
fn invalid_array_lengths_do_not_drive_helper_loops() {
    let recorder = Recorder::echoing();
    let results = returned(
        &recorder,
        "const results = [];
         for (const length of [-1, 'bad', NaN, Infinity, 2 ** 32 + 1]) {
           const list = new Proxy([], { get(_, key) {
             if (key === 'length') return length;
             throw new Error('unexpected read');
           } });
           for (const helper of [parallel, pipeline]) {
             try { await helper(list); results.push(false); }
             catch (error) { results.push(error instanceof Error); }
           }
           console.log(list);
         }
         return results;",
    );
    assert_eq!(results, json!(vec![true; 10]));
    let large = "[object: a list of more than 4096 items is not written]";
    assert_eq!(recorder.logs(), ["[]", "[]", "[]", large, large]);
}

#[test]
fn sparse_arrays_keep_their_indices_and_only_arrays_enter_the_helpers() {
    let recorder = Recorder::echoing();
    let results = attempts(
        &recorder,
        "(() => {
           const sparse = [, 2, , 4];
           const typed = new Uint8Array([1, 2]);
           const like = { 0: 'item', length: 1 };
           return {
             piped: () => pipeline(sparse, (v, _, i) => [i, v]),
             missing: () => parallel([, () => agent('unexpected')]),
             typed: () => pipeline(typed),
             like: () => parallel(like),
             copied: () => agent('copy', { sparse, typed, like }),
           };
         })()",
    );
    assert_eq!(
        results["piped"],
        json!(["ran", [[0, null], [1, 2], [2, null], [3, 4]]])
    );
    for name in ["missing", "typed", "like"] {
        assert!(results[name].is_string(), "{name}: {results:?}");
    }
    assert_eq!(results["copied"], json!(["ran", "copy"]));
    assert_eq!(
        recorder.agents(),
        [call(
            "copy",
            Some(json!({
                "sparse": [null, 2, null, 4], "typed": {"0": 1, "1": 2}, "like": {"0": "item", "length": 1}
            })),
            None
        )]
    );
}

#[test]
fn a_throwing_second_key_stops_dispatch_but_console_keeps_later_keys() {
    let recorder = Recorder::echoing().child(named("copy"), "copy", "return args;");
    let value = returned(
        &recorder,
        "let reads = '';
         const data = {
           get a() { reads += 'a'; return 1; },
           get b() { reads += 'b'; throw new Error('second'); },
           get c() { reads += 'c'; return 3; }
         };
         const errors = [];
         try { await agent('bad', data); } catch (error) { errors.push(error.message); }
         try { await workflow('copy', data); } catch (error) { errors.push(error.message); }
         console.log(data);
         return [reads, errors];",
    );
    assert_eq!(value, json!(["abababc", ["second", "second"]]));
    assert_eq!(
        recorder.seen(),
        [Seen::Child(named("copy")), log(r#"{"a":1,"c":3}"#)]
    );
}

#[test]
fn unpaired_surrogates_in_names_labels_and_keys_are_refused_before_dispatch() {
    let recorder = Recorder::echoing();
    let results = attempts(
        &recorder,
        r#"({
            name: () => workflow('\ud800'),
            phase: () => phase('\udfff'),
            label: () => agent('bad', { label: '\ud800' }),
            key: () => agent('bad', { ['\udfff']: 1 }),
            pair: () => agent('\ud83c\udf1f'),
        })"#,
    );
    for key in ["name", "phase", "label", "key"] {
        assert!(results[key].is_string(), "{key}: {results:?}");
    }
    assert_eq!(results["pair"], json!(["ran", "🌟"]));
    assert_eq!(recorder.seen(), [Seen::Agent(call("🌟", None, None))]);
}

#[test]
fn json_numbers_and_enumerable_data_cross_without_calling_to_json_or_symbol_keys() {
    let recorder = Recorder::echoing().child(named("copy"), "copy", "return args;");
    let results = attempts(
        &recorder,
        "(() => {
           const data = {
             nums: [NaN, -0, Infinity],
             toJSON() { throw new Error('converted'); },
             get [Symbol('key')]() { throw new Error('read symbol'); }
           };
           return {
             agent: () => agent('copy', data),
             child: () => workflow('copy', data),
             bigAgent: () => agent('bad', { n: 2n }),
             bigChild: () => workflow('copy', 2n),
             console: () => console.log(data, 2n),
           };
         })()",
    );
    let data = json!({"nums": [null, 0, null]});
    assert_eq!(results["agent"], json!(["ran", "copy"]));
    assert_eq!(results["child"], json!(["ran", data]));
    assert!(results["bigAgent"].is_string() && results["bigChild"].is_string());
    assert_eq!(recorder.agents(), [call("copy", Some(data), None)]);
    assert_eq!(recorder.logs(), [r#"{"nums":[null,0,null]} [bigint]"#]);
}

#[test]
fn an_inherited_then_changes_object_results_only_in_the_calling_context() {
    let recorder = Recorder::echoing()
        .reply("structured", Ok(json!({"score": 2})))
        .reply("nothing", Ok(Value::Null))
        .child(named("copy"), "copy", "log(args.key); return args.key;");
    let value = returned(
        &recorder,
        "Object.prototype.then = function (resolve) { resolve('changed'); };
         const values = [
           await agent('text'),
           await agent('structured', { k: 1 }),
           await agent('nothing'),
           await parallel([() => 1]),
           await pipeline([2], n => n + 1),
           typeof await workflow('copy', { key: 'original' }),
           budget.spent()
         ];
         return JSON.stringify(values);",
    );
    assert_eq!(
        value,
        json!(r#"["text","changed",null,"changed","changed","undefined",0]"#)
    );
    assert_eq!(
        recorder.agents(),
        [
            call("text", None, None),
            call("structured", Some(json!({"k": 1})), None),
            call("nothing", None, None),
        ]
    );
    assert_eq!(recorder.logs(), ["[copy] original"]);
    let recorder = Recorder::new().reply("structured", Ok(json!({"score": 2})));
    assert_eq!(
        returned(&recorder, "return await agent('structured');"),
        json!({"score": 2})
    );
}

#[test]
fn failed_lookups_and_argument_copies_do_not_spend_the_next_thousand_places() {
    let recorder = Recorder::new().child(named("copy"), "copy", "return args;");
    let mut run = Run::start(
        &recorder,
        "let errors = 0;
         for (let n = 0; n < 1000; n++) {
           try { await workflow('missing'); } catch { errors++; }
           try { await workflow('copy', 1n); } catch { errors++; }
         }
         return [errors, await workflow('copy', 'ok')];",
    );
    assert_eq!(run.returned(), json!([2000, "ok"]));
    assert_eq!(run.left(), 0);
}

// Ticket 43: the size of what the host copies (the orchestrator's ruling of 2026-12-21) and the
// unit a child's script bound counts.

/// A run with the bounds outside tests: a value of 4 MiB needs room for its copies in the engine.
fn start_wide(recorder: &Arc<Recorder>, body: &str) -> Run {
    Run::launch(recorder, body, None, BOUNDS, Stop::default())
}

#[test]
fn a_cleared_timer_releases_its_arguments_while_the_script_is_still_running() {
    let recorder = Recorder::new();
    let mut run = Run::start(
        &recorder,
        "clearTimeout(setTimeout(() => {}, 99999));
         return await agent('held');",
    );
    recorder.until_running(&["held"]);
    assert_eq!(run.clock.pending(), 0);
    assert_eq!(run.copies.held(), r#"["held",null]"#.len());
    recorder.answer("held").value(Some(json!(42)));
    assert_eq!(run.returned(), json!(42));
}

/// A child body of `units` UTF-16 code units of non-ASCII text runs at the bound, and one unit
/// more is refused with a message that names the unit it counts and the length, not its bytes.
#[test]
fn a_childs_script_bound_counts_utf16_code_units_and_says_so() {
    let head = "return 1;//";
    let at = format!("{head}{}", "é".repeat(SCRIPT_BYTES - head.len()));
    let over = format!("{head}{}", "é".repeat(SCRIPT_BYTES - head.len() + 1));
    assert_eq!(at.encode_utf16().count(), SCRIPT_BYTES);
    assert!(over.len() > SCRIPT_BYTES + 1, "more bytes than units");
    let recorder =
        Recorder::new()
            .child(named("at"), "at", &at)
            .child(named("over"), "over", &over);
    let value = returned(
        &recorder,
        "const at = await workflow('at');
         try { await workflow('over'); return [at, 'ran']; }
         catch (error) { return [at, error.message]; }",
    );
    let units = SCRIPT_BYTES + 1;
    assert_eq!(
        value,
        json!([
            1,
            format!(
                "the child workflow over is too long to run: {units} UTF-16 code units, over the \
                 limit of {SCRIPT_BYTES}"
            )
        ])
    );
}

/// The arguments of one call cross with at most 4 MiB of JSON text: agent options at the bound
/// reach the application, one byte more is a catchable error that names the limit and reaches
/// nothing, and so is a log line over it.
#[test]
fn a_call_crosses_with_at_most_four_mib_of_json_text() {
    // `["p",{"s":"…"}]` is 14 bytes around the string.
    let fits = VALUE_BYTES - 14;
    let recorder = Recorder::new().reply("p", Ok(json!("answered")));
    let body = format!(
        "const under = await agent('p', {{ s: 'x'.repeat({fits} - 1) }});
         const at = await agent('p', {{ s: 'x'.repeat({fits}) }});
         const said = [];
         try {{ await agent('q', {{ s: 'x'.repeat({}) }}); said.push('ran'); }}
         catch (error) {{ said.push(error instanceof Error && error.message); }}
         try {{ log('x'.repeat({VALUE_BYTES})); said.push('ran'); }}
         catch (error) {{ said.push(error instanceof Error && error.message); }}
         return [under, at, said];",
        fits + 1
    );
    let value = start_wide(&recorder, &body).returned();
    assert_eq!(
        value,
        json!([
            "answered",
            "answered",
            [too_large(VALUE_BYTES + 1), too_large(VALUE_BYTES + 4)]
        ])
    );
    let agents = recorder.agents();
    assert_eq!(agents.len(), 2);
    assert!(agents.iter().all(|call| call.prompt == "p"));
    assert_eq!(recorder.logs(), Vec::<String>::new());
}

/// A child's arguments just under the bound start the child; just over, the call is refused
/// with a catchable error before any child starts.
#[test]
fn a_childs_arguments_cross_with_at_most_four_mib_of_json_text() {
    let recorder = Recorder::new().child(named("count"), "count", "return args.length;");
    // Each lookup in this script has a single-digit id.
    let fits = VALUE_BYTES - r#"[1,{"args":""}]"#.len();
    let body = format!(
        "const under = await workflow('count', 'x'.repeat({fits} - 1));
         const at = await workflow('count', 'x'.repeat({fits}));
         try {{ await workflow('count', 'x'.repeat({fits} + 1)); return 'ran'; }}
         catch (error) {{ return [under, at, error instanceof Error && error.message]; }}"
    );
    let value = start_wide(&recorder, &body).returned();
    assert_eq!(value, json!([fits - 1, fits, too_large(VALUE_BYTES + 1)]));
    let started = recorder
        .seen()
        .into_iter()
        .filter(|seen| matches!(seen, Seen::Progress(Progress::ChildStarted { .. })))
        .count();
    assert_eq!(started, 2);
}

/// A run's result of 4 MiB of JSON text is returned; one byte more ends the run as failed with
/// a message that names the limit.
#[test]
fn a_runs_result_crosses_with_at_most_four_mib_of_json_text() {
    // The JSON text of a string is the string and its two quotes.
    for size in [VALUE_BYTES - 1, VALUE_BYTES] {
        let body = format!("return 'x'.repeat({});", size - 2);
        match start_wide(&Recorder::new(), &body).outcome() {
            Outcome::Returned(Some(Value::String(text))) => assert_eq!(text.len(), size - 2),
            other => panic!("expected the string, got {other:?}"),
        }
    }
    let over = format!("return 'x'.repeat({});", VALUE_BYTES - 1);
    match start_wide(&Recorder::new(), &over).outcome() {
        Outcome::Threw { error, stack: None } => {
            assert_eq!(error, format!("Error: {}", too_large(VALUE_BYTES + 1)))
        }
        other => panic!("expected the bound's failure, got {other:?}"),
    }
}

/// The calls that wait hold at most 64 MiB in sum: with calls of 1 MiB each waiting, the call
/// that would pass the sum is refused with a catchable error, and once one of them is answered,
/// a further call is accepted. No clock is involved.
#[test]
fn waiting_calls_hold_at_most_sixty_four_mib_of_json_text_in_sum() {
    let recorder = Recorder::new();
    let mut run = start_wide(
        &recorder,
        "const big = 'x'.repeat(1 << 20);
         const pending = [];
         let refused = null;
         for (let n = 0; refused === null && n < 100; n++) {
           const call = agent('a' + n, { s: big });
           call.then(() => {}, (error) => { refused = [n, error.message]; });
           pending.push(call);
           await null; await null;
         }
         log('refused ' + JSON.stringify(refused));
         const first = await pending[0];
         const again = await agent('again', { s: big });
         return [first, again];",
    );
    // Each call holds `["aN",{"s":"…"}]`: 1 MiB, 14 bytes and the digits of N.
    let each = |n: usize| (1 << 20) + 14 + n.to_string().len();
    let fit = (0..)
        .take_while(|n| (0..=*n).map(each).sum::<usize>() <= HELD_BYTES)
        .count();
    assert_eq!(fit, 63);
    let message = too_much_held(each(fit));
    recorder.until_logged(&format!("refused {}", json!([fit, message])));
    assert_eq!(recorder.running().len(), fit);
    assert_eq!(run.copies.held(), (0..fit).map(each).sum::<usize>());
    recorder.answer("a0").value(Some(json!("first")));
    recorder.answer("again").value(Some(json!("again")));
    assert_eq!(run.returned(), json!(["first", "again"]));
}

/// The options that narrow an agent are taken as plain data alone: an own, enumerable value, no
/// object for the two names and an array for the two lists. Any other form refuses the call
/// before it reaches the application (chunk-dy1shxyf.js `bs`; fixtures/background/
/// workflow-agent-types-print.json, options-bad, clamp-object).
#[test]
fn an_agent_call_whose_narrowing_option_is_not_plain_data_never_reaches_the_application() {
    let recorder = Recorder::echoing();
    let said = returned(
        &recorder,
        "const said = [];
         for (const options of [
           { bashCommandClamp: {} },
           { disallowedTools: { 0: 'Bash', length: 1 } },
           { agentType: ['Explore'] },
           { agentType: { toString: () => 'Explore' } },
           { isolation: {} },
           { get agentType() { return 'Explore'; } },
           Object.create({ disallowedTools: ['Bash'] }),
           Object.defineProperty({}, 'bashCommandClamp', { value: ['Bash(ls)'] }),
         ]) {
           try { said.push(await agent('refused', options)); }
           catch (error) { said.push(error.message.split('. ')[0]); }
         }
         said.push(await agent('plain', {
           agentType: 'Explore', disallowedTools: ['Bash'], bashCommandClamp: undefined,
         }));
         return said;",
    );
    let refused = |option: &str| {
        format!("agent() could not read opts.{option} as plain data, so the agent was not started")
    };
    assert_eq!(
        said,
        json!([
            refused("bashCommandClamp"),
            refused("disallowedTools"),
            refused("agentType"),
            refused("agentType"),
            refused("isolation"),
            refused("agentType"),
            refused("disallowedTools"),
            refused("bashCommandClamp"),
            "plain",
        ])
    );
    let reached: Vec<String> = recorder
        .agents()
        .into_iter()
        .map(|call| call.prompt)
        .collect();
    assert_eq!(reached, ["plain"]);
}
