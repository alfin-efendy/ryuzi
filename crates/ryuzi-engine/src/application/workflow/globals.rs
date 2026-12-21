//! The globals of a workflow script (chunk-dy1shxyf.js `Zs`): `agent`, `parallel`, `pipeline`,
//! `workflow`, `log`, `phase`, `console`, `budget`, `setTimeout` and `clearTimeout`, with `args`
//! from the runner. [`Globals`] is the host of a run: its prelude (`globals.js`) builds the
//! globals on a few private host functions, and it hands what they ask to the application's
//! [`Callbacks`]. Every call of a global reaches the host through the runner, which checks the
//! run's stop and bounds before each one.
//!
//! `parallel()` and `pipeline()` run in the script: they start every slot at once, and a failed
//! slot holds `null` and is reported. `workflow()` runs the child workflow the application
//! resolves in a run of its own, on a thread of its own, with the same callbacks, clock and
//! budget; the child gets no `workflow()`, so workflows nest one level deep, as in the
//! reference. A timer is the [`Clock`]'s. When a run ends, its host is dropped: its timers are
//! released, and its child runs are stopped and waited for, so nothing of the run reaches the
//! callbacks once the runner returned. The agents the application started are its own to end.

use std::collections::{BTreeMap, HashMap};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{json, Map, Value};

use super::{
    Answer, Bound, Host, HostFunction, Outcome, Refusal, Returns, Runner, Script, Slot, Stop,
};

/// The script that builds the globals.
const PRELUDE: &str = include_str!("globals.js");

/// The prefix of the private host functions the prelude takes.
const PRIVATE: &str = "__ryuzi$";

/// The reference's limit on a list crossing the workflow boundary (chunk-w22kd6jb.js Qg).
const ITEMS: u64 = 4096;

/// No more answers can be outstanding than the per-run agent call cap (chunk-8srvyna2.js
/// `$oa`). The launcher separately counts all accepted calls, even ones already answered.
const PENDING_AGENTS: usize = 1000;

/// What the globals of a run ask of the application. The Workflow tool answers them; a run's
/// calls come from the thread the run is on, a child workflow's from the thread of its own run.
/// As for every host call (ADR 0088), return promptly. Hand off work that may wait and give
/// the answer later. The application owns cancellation of that work.
pub trait Callbacks: Send + Sync {
    /// `agent(prompt, opts)`: answer with the agent's text, its structured result or `null`; an
    /// error rejects the script's promise.
    fn agent(&self, call: AgentCall, answer: Answer);

    /// `workflow(nameOrRef)`: the child workflow's name and the body after its `meta` statement,
    /// or why there is none, which rejects the script's promise. The child starts only once
    /// the resolver answers and the parent supplies the arguments.
    fn child(&self, reference: &Reference, answer: Resolution);

    /// What the run reports as it goes.
    fn progress(&self, event: Progress);

    /// The tokens the run spent so far: `budget.spent()`.
    fn spent(&self) -> u64;
}

/// One `agent()` call.
#[derive(Clone, Debug, PartialEq)]
pub struct AgentCall {
    /// The prompt as text.
    pub prompt: String,
    /// `opts` as JSON, `None` without them. In a child workflow its `phase` is the child's label.
    pub options: Option<Value>,
    /// The title of the run's last `phase()`, if it set one.
    pub phase: Option<String>,
}

/// What `workflow()` names.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Reference {
    /// `workflow('name')`.
    Name(String),
    /// `workflow({ scriptPath })`.
    ScriptPath(String),
}

/// A child workflow the application found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildScript {
    /// The name in its `meta` statement.
    pub name: String,
    /// The script after its `meta` statement.
    pub body: String,
}

/// A one-shot answer to a child lookup. The body stays on the host. Only its key goes back
/// to the prelude, so the parent can copy the arguments after the lookup (As in the reference).
pub struct Resolution {
    scripts: Weak<Mutex<HashMap<u64, ChildScript>>>,
    answer: Answer,
}

impl Resolution {
    pub fn complete(self, result: Result<ChildScript, String>) {
        let Some(scripts) = self.scripts.upgrade() else {
            return;
        };
        match result {
            Ok(script) => {
                let id = self.answer.id;
                lock(&scripts).insert(id, script);
                self.answer.value(Some(json!(id)));
            }
            Err(message) => self.answer.error(message),
        }
    }
}

/// What a run reports as it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Progress {
    /// A line of the log: `log(message)` or a `console` method. A child workflow's lines start
    /// with `[<name>] `.
    Log(String),
    /// `phase(title)`: the agents the script starts from now on run in this phase.
    Phase(String),
    /// A slot of `parallel()` or `pipeline()` failed and holds `null`.
    SlotFailed {
        helper: Helper,
        index: usize,
        error: String,
    },
    /// `workflow()` started a child workflow; its agents run in the phase `label`.
    ChildStarted { label: String, name: String },
    /// The child workflow returned.
    ChildDone { label: String, name: String },
    /// The child workflow failed with `error`, as the script would print it.
    ChildFailed {
        label: String,
        name: String,
        error: String,
    },
}

/// The helper a slot belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Helper {
    Parallel,
    Pipeline,
}

/// The clock a run's timers follow.
pub trait Clock: Send + Sync {
    /// Gives `answer` the value `undefined` once `delay` passed. Dropping the returned timer
    /// before then releases it, and the answer is never given.
    fn after(&self, delay: Duration, answer: Answer) -> Timer;
}

/// A timer of a [`Clock`]: dropping it releases the timer.
pub type Timer = Box<dyn Send>;

/// The clock outside tests: while a timer waits, a thread of the clock's own gives each answer
/// when its time comes, and it ends when no timer is left.
#[derive(Clone, Default)]
pub struct Wall(Arc<Queue>);

#[derive(Default)]
struct Queue {
    due: Mutex<Due>,
    woken: Condvar,
}

#[derive(Default)]
struct Due {
    timers: BTreeMap<(Instant, u64), Answer>,
    next: u64,
    /// A thread waits for the earliest timer.
    waiting: bool,
    #[cfg(test)]
    now: Option<Instant>,
}

impl Due {
    fn now(&self) -> Instant {
        #[cfg(test)]
        if let Some(now) = self.now {
            return now;
        }
        Instant::now()
    }
}

impl Queue {
    fn due(&self) -> MutexGuard<'_, Due> {
        self.due.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gives each answer when its time comes, until no timer is left.
    fn wait(&self) {
        let mut due = self.due();
        while let Some(&(at, id)) = due.timers.keys().next() {
            let now = due.now();
            if at <= now {
                let answer = due.timers.remove(&(at, id));
                drop(due);
                if let Some(answer) = answer {
                    answer.value(None);
                }
                due = self.due();
            } else {
                due = self
                    .woken
                    .wait_timeout(due, at - now)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
        }
        due.waiting = false;
    }
}

impl Clock for Wall {
    fn after(&self, delay: Duration, answer: Answer) -> Timer {
        let mut due = self.0.due();
        // A time past what the system counts never comes: the answer is dropped.
        let Some(at) = due.now().checked_add(delay) else {
            return Box::new(());
        };
        let key = (at, due.next);
        due.next += 1;
        due.timers.insert(key, answer);
        if due.waiting {
            self.0.woken.notify_all();
        } else {
            let queue = self.0.clone();
            let started = thread::Builder::new()
                .name("workflow timers".into())
                .spawn(move || queue.wait());
            due.waiting = started.is_ok();
        }
        Box::new(Waiting {
            queue: self.0.clone(),
            key,
        })
    }
}

/// A timer of the [`Wall`] clock.
struct Waiting {
    queue: Arc<Queue>,
    key: (Instant, u64),
}

impl Drop for Waiting {
    fn drop(&mut self) {
        let released = self.queue.due().timers.remove(&self.key);
        self.queue.woken.notify_all();
        drop(released);
    }
}

/// The host of one run: the globals' functions, handed to the [`Callbacks`].
pub struct Globals {
    shared: Arc<Shared>,
    /// The child workflow this run is, if it is one.
    child: Option<Child>,
    /// The script's timers that wait, by the script's id.
    timers: HashMap<u64, Timer>,
    /// A resolved child awaiting the parent's copy of its arguments, by lookup call number.
    scripts: Arc<Mutex<HashMap<u64, ChildScript>>>,
    /// The runs of `workflow()` calls: a stop and the thread each runs on.
    children: Vec<(Stop, JoinHandle<()>)>,
}

/// What a run shares with its child workflows.
struct Shared {
    callbacks: Arc<dyn Callbacks>,
    runner: Arc<dyn Runner + Send + Sync>,
    clock: Arc<dyn Clock>,
    total: Option<u64>,
    /// The title of the last `phase()`.
    phase: Mutex<Option<String>>,
    /// How many child workflows of each name started.
    started: Mutex<HashMap<String, usize>>,
    /// Weak handles count only pending answers, without keeping a completed call alive.
    agents: Mutex<Vec<Weak<Mutex<Slot>>>>,
}

/// A child workflow's run: its name, and its label once it started.
struct Child {
    name: String,
    label: Arc<Mutex<Option<String>>>,
}

impl Globals {
    /// The host of a run whose child workflows run on `runner`, whose timers follow `clock`, and
    /// whose budget is `total` tokens, or unbounded.
    pub fn new(
        callbacks: Arc<dyn Callbacks>,
        runner: Arc<dyn Runner + Send + Sync>,
        clock: Arc<dyn Clock>,
        total: Option<u64>,
    ) -> Self {
        let shared = Shared {
            callbacks,
            runner,
            clock,
            total,
            phase: Mutex::new(None),
            started: Mutex::new(HashMap::new()),
            agents: Mutex::default(),
        };
        Globals::of(Arc::new(shared), None)
    }

    fn of(shared: Arc<Shared>, child: Option<Child>) -> Self {
        Globals {
            shared,
            child,
            timers: HashMap::new(),
            scripts: Arc::default(),
            children: Vec::new(),
        }
    }

    /// The prelude starts: a child workflow takes its label (chunk-dy1shxyf.js `Ii`).
    fn start(&self) -> Value {
        if let Some(child) = &self.child {
            let label = {
                let mut started = lock(&self.shared.started);
                let count = started.entry(child.name.clone()).or_default();
                *count += 1;
                match *count {
                    1 => format!("▸ {}", child.name),
                    count => format!("▸ {} #{count}", child.name),
                }
            };
            *lock(&child.label) = Some(label.clone());
            self.shared.callbacks.progress(Progress::ChildStarted {
                label,
                name: child.name.clone(),
            });
        }
        json!({ "total": self.shared.total, "items": ITEMS })
    }

    fn agent(&self, prompt: Value, options: Value, answer: Answer) {
        if let Err(message) = check_lists("agent", &options) {
            return answer.error(message);
        }
        {
            let mut agents = lock(&self.shared.agents);
            if agents.len() == PENDING_AGENTS {
                agents.retain(|slot| slot.strong_count() > 0);
                if agents.len() == PENDING_AGENTS {
                    return answer.error(format!(
                        "agent() already has {PENDING_AGENTS} pending calls"
                    ));
                }
            }
            agents.push(Arc::downgrade(&answer.slot));
        }
        let mut options = Some(options).filter(|options| !options.is_null());
        if let Some(child) = &self.child {
            // A child's agents run in its phase, whatever their options say (`Oi`).
            let mut own = match options {
                Some(Value::Object(own)) => own,
                _ => Map::new(),
            };
            own.insert("phase".into(), json!(lock(&child.label).clone()));
            options = Some(Value::Object(own));
        }
        let phase = lock(&self.shared.phase).clone();
        let call = AgentCall {
            prompt: text(prompt),
            options,
            phase,
        };
        self.shared.callbacks.agent(call, answer);
    }

    fn log(&self, message: Value) {
        let message = match &self.child {
            Some(child) => format!("[{}] {}", child.name, text(message)),
            None => text(message),
        };
        self.shared.callbacks.progress(Progress::Log(message));
    }

    /// `phase(title)`; a child workflow's does nothing, as in the reference.
    fn phase(&self, title: Value) {
        if self.child.is_none() {
            let title = text(title);
            *lock(&self.shared.phase) = Some(title.clone());
            self.shared.callbacks.progress(Progress::Phase(title));
        }
    }

    fn failed(&self, helper: Value, index: Value, error: Value) {
        let helper = match helper.as_str() {
            Some("pipeline") => Helper::Pipeline,
            _ => Helper::Parallel,
        };
        let index = index.as_u64().map_or(0, |index| index as usize);
        self.shared.callbacks.progress(Progress::SlotFailed {
            helper,
            index,
            error: text(error),
        });
    }

    fn timer(&mut self, id: Value, delay: Value, answer: Answer) {
        let (Some(id), Some(millis)) = (id.as_u64(), delay.as_f64()) else {
            return answer.error("setTimeout() needs a timer number and a delay");
        };
        // The range of sAs in chunk-w22kd6jb.js. Zero and fractional delays are valid.
        let millis = if millis < 0.0 {
            1.0
        } else {
            millis.min(i32::MAX as f64)
        };
        let delay = Duration::from_nanos((millis * 1e6).round() as u64);
        let timer = self.shared.clock.after(delay, answer);
        self.timers.insert(id, timer);
    }

    fn resolve(&self, reference: Value, answer: Answer) {
        let reference = match (reference.get("name"), reference.get("scriptPath")) {
            (Some(Value::String(name)), None) => Reference::Name(name.clone()),
            (None, Some(Value::String(path))) => Reference::ScriptPath(path.clone()),
            _ => return answer.error(format!("not a workflow reference: {reference}")),
        };
        self.shared.callbacks.child(
            &reference,
            Resolution {
                scripts: Arc::downgrade(&self.scripts),
                answer,
            },
        );
    }

    /// `workflow(nameOrRef, args)`: the child runs on a thread of its own, which answers.
    fn workflow(&mut self, id: Value, mut carried: Value, answer: Answer) {
        let Some(script) = id.as_u64().and_then(|id| lock(&self.scripts).remove(&id)) else {
            return answer.error("workflow() needs a resolved child");
        };
        if let Err(message) = check_lists("workflow", &carried) {
            return answer.error(message);
        }
        let args = carried.get_mut("args").map(Value::take);
        self.children.retain(|(_, run)| !run.is_finished());
        let stop = Stop::default();
        let shared = self.shared.clone();
        let (give, take) = mpsc::channel::<Answer>();
        let run = {
            let stop = stop.clone();
            thread::Builder::new()
                .name("workflow child".into())
                .spawn(move || {
                    if let Ok(answer) = take.recv() {
                        run_child(&shared, script, args, answer, &stop);
                    }
                })
        };
        match run {
            Ok(run) => {
                let _ = give.send(answer);
                self.children.push((stop, run));
            }
            Err(error) => answer.error(format!("the child workflow could not start: {error}")),
        }
    }
}

impl Host for Globals {
    fn functions(&self) -> Vec<HostFunction> {
        let mut functions = vec![
            ("start", Returns::Value),
            ("turn", Returns::Deferred),
            ("count", Returns::Value),
            ("agent", Returns::Promise),
            ("log", Returns::Value),
            ("phase", Returns::Value),
            ("failed", Returns::Value),
            ("spent", Returns::Value),
            ("timer", Returns::Deferred),
            ("release", Returns::Value),
        ];
        if self.child.is_none() {
            functions.push(("resolve", Returns::Deferred));
            functions.push(("discard", Returns::Value));
            functions.push(("workflow", Returns::Promise));
        }
        functions
            .into_iter()
            .map(|(name, returns)| HostFunction {
                name: format!("{PRIVATE}{name}"),
                returns,
            })
            .collect()
    }

    fn call(&mut self, name: &str, arguments: Vec<Value>, answer: Answer) {
        let mut arguments = arguments.into_iter();
        let mut next = || arguments.next().unwrap_or(Value::Null);
        match name.strip_prefix(PRIVATE).unwrap_or(name) {
            "start" => answer.value(Some(self.start())),
            "turn" => answer.value(None),
            "count" => {
                let helper = next();
                let length = next();
                match (helper.as_str(), length.as_u64()) {
                    (Some(name @ ("parallel" | "pipeline" | "agent" | "workflow")), Some(n))
                        if n > ITEMS =>
                    {
                        answer.error(too_many(name, n));
                    }
                    (Some("parallel" | "pipeline" | "agent" | "workflow"), Some(_)) => {
                        answer.value(Some(length))
                    }
                    _ => answer.error("a workflow helper needs a list with a valid length"),
                }
            }
            "agent" => self.agent(next(), next(), answer),
            "resolve" | "workflow" if self.child.is_some() => {
                answer.error("workflow() can nest only one level")
            }
            "resolve" => self.resolve(next(), answer),
            "discard" => {
                if let Some(id) = next().as_u64() {
                    lock(&self.scripts).remove(&id);
                }
                answer.value(None);
            }
            "workflow" => self.workflow(next(), next(), answer),
            "timer" => self.timer(next(), next(), answer),
            "spent" => answer.value(Some(json!(self.shared.callbacks.spent()))),
            name => {
                match name {
                    "log" => self.log(next()),
                    "phase" => self.phase(next()),
                    "failed" => self.failed(next(), next(), next()),
                    "release" => drop(next().as_u64().and_then(|id| self.timers.remove(&id))),
                    _ => {}
                }
                answer.value(None);
            }
        }
    }

    fn prelude(&self) -> Option<&str> {
        Some(PRELUDE)
    }
}

impl Drop for Globals {
    /// The run ended: its child runs stop, and the run's host waits for them; its timers are
    /// released with it.
    fn drop(&mut self) {
        for (stop, _) in &self.children {
            stop.stop();
        }
        for (_, run) in self.children.drain(..) {
            let _ = run.join();
        }
    }
}

/// Runs a resolved child workflow, then answers the `workflow()` call with what it
/// returned or threw. A stopped child answers nothing and reports nothing: its parent ended.
fn run_child(
    shared: &Arc<Shared>,
    script: ChildScript,
    args: Option<Value>,
    answer: Answer,
    stop: &Stop,
) {
    if stop.is_stopped() {
        return;
    }
    let label = Arc::new(Mutex::new(None));
    let child = Child {
        name: script.name.clone(),
        label: label.clone(),
    };
    let host = Globals::of(shared.clone(), Some(child));
    let run = Script {
        body: script.body,
        args,
    };
    let outcome = shared.runner.run(&run, Box::new(host), stop);
    if stop.is_stopped() {
        return;
    }
    let name = script.name;
    let label = lock(&label).take();
    let (kind, message) = match outcome {
        Outcome::Returned(value) => {
            if let Some(label) = label {
                shared
                    .callbacks
                    .progress(Progress::ChildDone { label, name });
            }
            return answer.value(Some(match value {
                Some(value) => json!({ "returned": value }),
                None => json!({}),
            }));
        }
        Outcome::Threw { error, stack } => thrown(error, stack.is_some()),
        Outcome::Refused(Refusal::Syntax(error)) => (
            "Error".to_owned(),
            format!("the child workflow {name} does not compile: {error}"),
        ),
        Outcome::Refused(Refusal::TooLarge { bytes }) => (
            "Error".to_owned(),
            format!("the child workflow {name} is too long to run ({bytes} bytes)"),
        ),
        Outcome::Exhausted(Bound::Time) => (
            "Error".to_owned(),
            format!(
                "the child workflow {name} ran for its whole time bound without waiting for an answer"
            ),
        ),
        Outcome::Exhausted(Bound::Memory) => (
            "Error".to_owned(),
            format!("the child workflow {name} ran out of memory"),
        ),
        Outcome::Stopped => (
            "Error".to_owned(),
            format!("the child workflow {name} was stopped"),
        ),
    };
    if let Some(label) = label {
        let error = if message.is_empty() {
            kind.clone()
        } else {
            format!("{kind}: {message}")
        };
        shared
            .callbacks
            .progress(Progress::ChildFailed { label, name, error });
    }
    answer.value(Some(
        json!({ "threw": { "name": kind, "message": message } }),
    ));
}

/// The name and the message of what a child threw: an error's own, or `Error` and the text of
/// another value.
fn thrown(error: String, is_error: bool) -> (String, String) {
    if is_error {
        match error.split_once(": ") {
            Some((kind, message)) => (kind.to_owned(), message.to_owned()),
            None => (error, String::new()),
        }
    } else {
        ("Error".to_owned(), error)
    }
}

fn too_many(name: &str, length: u64) -> String {
    format!("{name}() takes at most {ITEMS} items in a list, and this list has {length}.")
}

/// Options and child arguments can contain lists inside other lists and objects.
fn check_lists(name: &str, value: &Value) -> Result<(), String> {
    match value {
        Value::Array(list) if list.len() as u64 > ITEMS => Err(too_many(name, list.len() as u64)),
        Value::Array(list) => list.iter().try_for_each(|item| check_lists(name, item)),
        Value::Object(map) => map.values().try_for_each(|item| check_lists(name, item)),
        _ => Ok(()),
    }
}

/// The text the prelude gave.
fn text(value: Value) -> String {
    match value {
        Value::String(text) => text,
        other => other.to_string(),
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
