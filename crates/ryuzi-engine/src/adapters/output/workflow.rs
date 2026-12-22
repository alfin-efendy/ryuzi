//! The workflow runner: a script's body run in QuickJS through `rquickjs` (ADR 0088), apart from
//! the shell's highlighter, which keeps its own engine (ADR 0085).
//!
//! Each run gets a runtime and a context of its own, dropped when the run ends, so nothing a body
//! does reaches the next one. The context has the ECMAScript built-ins but no module loader, and no
//! file, process, network or timer objects: no `require`, `process`, `fetch`, `import()` that
//! loads anything, and no WebAssembly. Before the body runs, Ryuzi's own script closes what would
//! make a run differ when it is repeated, as the reference closes it (chunk-dy1shxyf.js, its date
//! guards and `codeGeneration`): `eval` and every function constructor throw an `EvalError`
//! instead of compiling a string, and `Math.random()`, `Date.now()`, `Date()` and `new Date()`
//! without an argument throw an `Error`. A date made from an explicit value works.
//!
//! The body is compiled twice: once as the body of an async function declaration and once as the
//! body of the async arrow function that runs it. A body that closes either function early fits
//! only one of the two, so it is refused before anything runs, as the reference checks it
//! (chunk-d3v31s2z.js `Y1o` and `i$r`).
//!
//! A run is a loop on a thread of its own, which the caller waits for. The engine runs the body
//! until it waits, then every job its promises queued; while the body's promise is pending the
//! loop waits for a host answer or for [`Stop`], and the answer's promise settles at the start of
//! the next stretch. Three things end a run besides its body, each checked by the interrupt
//! handler, which QuickJS calls every 10,000 polls of its interpreter and of its regular
//! expression matcher, and again whenever the job queue is empty:
//!
//! - time: a stretch that runs [`Bounds::stretch`] without waiting for an answer. Awaiting an
//!   answer ends a stretch; awaiting a settled promise does not, as in the reference, where only
//!   the event loop's turn resets its clock.
//! - memory: the engine's allocator refuses an allocation past [`Bounds::memory`]. The run ends
//!   even if the script caught the `InternalError` the refusal raised.
//! - [`Stop`], from another thread.
//!
//! The stack is bounded by QuickJS itself: a recursion past [`Bounds::stack`] throws a
//! `RangeError` the script may catch, as a recursion past the reference's stack does.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use std::{panic, ptr};

use rquickjs::allocator::{Allocator, RustAllocator};
use rquickjs::context::intrinsic::{
    Date, Eval, Json, MapSet, Promise as Promises, Proxy, RegExp, RegExpCompiler, TypedArrays,
    WeakRef,
};
use rquickjs::context::EvalOptions;
use rquickjs::function::Rest;
use rquickjs::object::Property;
use rquickjs::promise::{PromiseHookType, PromiseState};
use rquickjs::{Coerced, Context, Ctx, Exception, FromJs, Function, Persistent, Runtime, Value};

use crate::application::workflow::{
    overlong_script, too_large, too_much_held, Bound, Bounds, Call, Copies, Held, Host, Outcome,
    Refusal, Returns, Runner, Script, Settlement, Stop, BOUNDS, VALUE_BYTES,
};

/// The built-ins of a run's context. `Eval` lets the runner compile the body; the script itself
/// cannot reach the compiler once [`LOCKDOWN`] ran.
type Intrinsics = (
    Date,
    Eval,
    RegExpCompiler,
    RegExp,
    Json,
    Proxy,
    MapSet,
    TypedArrays,
    Promises,
    WeakRef,
);

/// Ryuzi's script that closes code generation, the random numbers and the clock.
const LOCKDOWN: &str = include_str!("workflow/lockdown.js");

/// The file name errors name, as in the reference.
const FILE: &str = "workflow.js";

/// How often a waiting run looks whether it was stopped.
const POLL: Duration = Duration::from_millis(20);

/// The most the engine of the last run held, for the measurements of ADR 0088.
#[cfg(test)]
static PEAK: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The QuickJS runner.
pub struct QuickJs {
    bounds: Bounds,
}

impl QuickJs {
    pub fn new(bounds: Bounds) -> Self {
        QuickJs { bounds }
    }
}

impl Default for QuickJs {
    fn default() -> Self {
        QuickJs::new(BOUNDS)
    }
}

impl Runner for QuickJs {
    fn start(
        &self,
        script: Script,
        host: Box<dyn Host>,
        stop: Stop,
        ended: Box<dyn FnOnce(Outcome) + Send>,
    ) -> std::io::Result<thread::JoinHandle<()>> {
        let bounds = self.bounds;
        thread::Builder::new()
            .name("workflow".into())
            .stack_size(2 * bounds.stack)
            .spawn(move || ended(run(bounds, &script, host, &stop)))
    }

    /// Runs the body on a thread of its own, whose stack is twice the stack bound: QuickJS
    /// counts its bound from where the runtime starts, and the host functions the deepest call
    /// reaches still need room below it.
    fn run(&self, script: &Script, host: Box<dyn Host>, stop: &Stop) -> Outcome {
        let bounds = self.bounds;
        thread::scope(|scope| {
            let running = thread::Builder::new()
                .name("workflow".into())
                .stack_size(2 * bounds.stack)
                .spawn_scoped(scope, || run(bounds, script, host, stop));
            // A thread the system cannot give its stack to is a run without memory.
            running.map_or(Outcome::Exhausted(Bound::Memory), |running| {
                running
                    .join()
                    .unwrap_or_else(|panic| panic::resume_unwind(panic))
            })
        })
    }

    fn check(&self, body: &str) -> Result<(), crate::application::workflow::Diagnostic> {
        check::compile_only(self.bounds, body)
    }
}

/// One run on the calling thread.
fn run(bounds: Bounds, script: &Script, host: Box<dyn Host>, stop: &Stop) -> Outcome {
    if let Some(units) = overlong_script(&script.body) {
        return Outcome::Refused(Refusal::TooLarge { units });
    }
    let ends = Rc::new(Ends {
        meter: Meter::new(bounds.memory),
        clock: Clock::new(bounds.stretch),
        stop: stop.clone(),
    });
    let Ok(runtime) = Runtime::new_with_alloc(Metered(ends.clone())) else {
        return Outcome::Exhausted(Bound::Memory);
    };
    runtime.set_max_stack_size(bounds.stack);
    let interrupt = ends.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || interrupt.reached().is_some())));
    let watcher = Rc::new(Watcher::default());
    let told = watcher.clone();
    runtime.set_promise_hook(Some(Box::new(move |ctx, event, promise, parent| {
        told.tell(&ctx, event, promise, parent);
    })));
    let Ok(context) = Context::custom::<Intrinsics>(&runtime) else {
        return Outcome::Exhausted(Bound::Memory);
    };
    let outcome = context.with(|ctx| Run::new(&ctx, ends.clone(), watcher, host).outcome(script));
    // The context goes before the runtime it belongs to.
    drop(context);
    drop(runtime);
    #[cfg(test)]
    PEAK.store(ends.meter.peak.get(), std::sync::atomic::Ordering::SeqCst);
    outcome
}

/// What ends a run besides its body: the meter, the clock and the caller's [`Stop`].
struct Ends {
    meter: Meter,
    clock: Clock,
    stop: Stop,
}

impl Ends {
    /// The outcome of a run that something other than its body ended.
    fn reached(&self) -> Option<Outcome> {
        if self.stop.is_stopped() {
            Some(Outcome::Stopped)
        } else if self.meter.refused.get() {
            Some(Outcome::Exhausted(Bound::Memory))
        } else if self.clock.expired() {
            Some(Outcome::Exhausted(Bound::Time))
        } else {
            None
        }
    }
}

/// The function the host's prelude gave to be told of the context's promises, if it gave one
/// ([`Host::prelude`]).
#[derive(Default)]
struct Watcher {
    function: RefCell<Option<Persistent<Function<'static>>>>,
    /// The function runs: the promises it makes are its own and not told.
    running: Cell<bool>,
}

impl Watcher {
    fn tell<'js>(
        &self,
        ctx: &Ctx<'js>,
        event: PromiseHookType,
        promise: Value<'js>,
        parent: Value<'js>,
    ) {
        let runs = match event {
            PromiseHookType::Init => false,
            PromiseHookType::Before => true,
            PromiseHookType::After | PromiseHookType::Resolve => return,
        };
        if self.running.get() {
            return;
        }
        let Some(function) = self.function.borrow().clone() else {
            return;
        };
        self.running.set(true);
        let told = function
            .restore(ctx)
            .and_then(|function| function.call::<_, ()>((promise, parent, runs)));
        self.running.set(false);
        if told.is_err() {
            // The engine goes on with what it was doing. A bound or a stop that ended the
            // function ends the run at the next check.
            ctx.catch();
        }
    }
}

/// The run's memory: what the engine holds, the most it may hold, and whether it was refused.
struct Meter {
    used: Cell<usize>,
    limit: usize,
    refused: Cell<bool>,
    #[cfg(test)]
    peak: Cell<usize>,
}

impl Meter {
    fn new(limit: usize) -> Self {
        Meter {
            used: Cell::new(0),
            limit,
            refused: Cell::new(false),
            #[cfg(test)]
            peak: Cell::new(0),
        }
    }

    fn admits(&self, more: usize) -> bool {
        let admitted = self.used.get().saturating_add(more) <= self.limit;
        if !admitted {
            self.refused.set(true);
        }
        admitted
    }

    fn add(&self, size: usize) {
        self.used.set(self.used.get() + size);
        #[cfg(test)]
        self.peak.set(self.peak.get().max(self.used.get()));
    }

    fn remove(&self, size: usize) {
        self.used.set(self.used.get() - size);
    }
}

/// The engine's allocator: Rust's, counted by the run's [`Meter`], which refuses what is past the
/// run's memory bound.
struct Metered(Rc<Ends>);

// SAFETY: every pointer comes from and goes back to `RustAllocator`, which keeps the trait's
// rules; the meter only adds a check before an allocation and counts the sizes it reports.
unsafe impl Allocator for Metered {
    fn alloc(&mut self, size: usize) -> *mut u8 {
        let meter = &self.0.meter;
        if !meter.admits(size) {
            return ptr::null_mut();
        }
        let allocated = RustAllocator.alloc(size);
        if !allocated.is_null() {
            // SAFETY: `allocated` was just allocated by `RustAllocator`.
            meter.add(unsafe { RustAllocator::usable_size(allocated) });
        }
        allocated
    }

    fn calloc(&mut self, count: usize, size: usize) -> *mut u8 {
        let meter = &self.0.meter;
        let Some(total) = count.checked_mul(size) else {
            return ptr::null_mut();
        };
        if !meter.admits(total) {
            return ptr::null_mut();
        }
        let allocated = RustAllocator.calloc(count, size);
        if !allocated.is_null() {
            // SAFETY: `allocated` was just allocated by `RustAllocator`.
            meter.add(unsafe { RustAllocator::usable_size(allocated) });
        }
        allocated
    }

    unsafe fn dealloc(&mut self, allocated: *mut u8) {
        self.0.meter.remove(RustAllocator::usable_size(allocated));
        RustAllocator.dealloc(allocated);
    }

    unsafe fn realloc(&mut self, allocated: *mut u8, new_size: usize) -> *mut u8 {
        if allocated.is_null() {
            return self.alloc(new_size);
        }
        let meter = &self.0.meter;
        let old_size = RustAllocator::usable_size(allocated);
        if new_size > old_size && !meter.admits(new_size - old_size) {
            return ptr::null_mut();
        }
        let moved = RustAllocator.realloc(allocated, new_size);
        if !moved.is_null() {
            meter.remove(old_size);
            meter.add(RustAllocator::usable_size(moved));
        }
        moved
    }

    unsafe fn usable_size(allocated: *mut u8) -> usize {
        RustAllocator::usable_size(allocated)
    }
}

/// When the running stretch must end, and whether one ran out.
struct Clock {
    stretch: Duration,
    end: Cell<Option<Instant>>,
    expired: Cell<bool>,
}

impl Clock {
    fn now() -> Instant {
        let now = Instant::now();
        #[cfg(test)]
        let now = now + tests::offset();
        now
    }

    fn new(stretch: Duration) -> Self {
        Clock {
            stretch,
            end: Cell::new(None),
            expired: Cell::new(false),
        }
    }

    /// The script starts to run: a new stretch.
    fn start(&self) {
        self.end.set(Some(Self::now() + self.stretch));
    }

    /// The script waits for the host: the stretch ends, unless it ran out before.
    fn pause(&self) {
        self.expired();
        self.end.set(None);
    }

    fn expired(&self) -> bool {
        if self.end.get().is_some_and(|end| Self::now() >= end) {
            self.expired.set(true);
        }
        self.expired.get()
    }
}

/// The host's side of a run: the host, the next call's number and the promises waiting for an
/// answer, each with its resolving functions, and the bytes of JSON text each of those holds in
/// the host's count of its copies, when it keeps one.
struct Calls<'js> {
    host: Box<dyn Host>,
    next: u64,
    waiting: HashMap<u64, (Function<'js>, Function<'js>, Option<Held>)>,
    copies: Option<Arc<Copies>>,
}

/// One run in its context.
struct Run<'a, 'js> {
    ctx: &'a Ctx<'js>,
    ends: Rc<Ends>,
    watcher: Rc<Watcher>,
    calls: Rc<RefCell<Calls<'js>>>,
    /// Where a host function's later answer goes, and where the run waits for it.
    later: Sender<(u64, Settlement)>,
    answers: Receiver<(u64, Settlement)>,
}

impl<'a, 'js> Run<'a, 'js> {
    fn new(ctx: &'a Ctx<'js>, ends: Rc<Ends>, watcher: Rc<Watcher>, host: Box<dyn Host>) -> Self {
        let (later, answers) = mpsc::channel();
        let copies = host.copies();
        Run {
            ctx,
            ends,
            watcher,
            calls: Rc::new(RefCell::new(Calls {
                host,
                next: 0,
                waiting: HashMap::new(),
                copies,
            })),
            later,
            answers,
        }
    }

    fn outcome(self, script: &Script) -> Outcome {
        self.ends.clock.start();
        let outcome = self.prepare(script).and_then(|main| self.drive(main));
        // A waiting promise's resolving functions belong to the context, which ends with the run:
        // release them here, while it lives, and the text their calls held with them. The
        // prelude's function belongs to it too.
        self.calls.borrow_mut().waiting.clear();
        self.watcher.function.take();
        outcome.unwrap_or_else(|outcome| outcome)
    }

    /// The context's globals and the body's function, or the outcome of a run that ended before.
    fn prepare(&self, script: &Script) -> Result<Function<'js>, Outcome> {
        let ctx = self.ctx;
        ctx.eval::<(), _>(LOCKDOWN)
            .map_err(|error| self.failed(error))?;
        let globals = ctx.globals();
        let args = match &script.args {
            Some(args) => ctx.json_parse(args.to_string()),
            None => Ok(Value::new_undefined(ctx.clone())),
        };
        args.and_then(|args| globals.set("args", args))
            .map_err(|error| self.failed(error))?;
        let functions = self.calls.borrow().host.functions();
        for function in functions {
            self.offer(&function.name, function.returns)
                .and_then(|offered| globals.set(function.name.as_str(), offered))
                .map_err(|error| self.failed(error))?;
        }
        let body = &script.body;
        self.compile::<Value>(format!(
            "(function () {{ async function _check() {{'use strict';\n{body}\n}} }})"
        ))?;
        self.compile(format!("(async () => {{'use strict';\n\n{body}\n}})"))
    }

    /// Evaluates `source`, a function expression: nothing in it runs.
    fn compile<T: FromJs<'js>>(&self, source: String) -> Result<T, Outcome> {
        let mut options = EvalOptions::default();
        options.filename = Some(FILE.into());
        self.ctx
            .eval_with_options::<T, _>(source, options)
            .map_err(|error| match self.failed(error) {
                Outcome::Threw { error, .. } => Outcome::Refused(Refusal::Syntax(error)),
                ended => ended,
            })
    }

    /// A global function that hands the host its calls.
    fn offer(&self, name: &str, returns: Returns) -> rquickjs::Result<Function<'js>> {
        let calls = self.calls.clone();
        let ends = self.ends.clone();
        let later = self.later.clone();
        let named = name.to_owned();
        let call = move |ctx: Ctx<'js>, Rest(arguments): Rest<Value<'js>>| {
            let crossing = json_text(&ctx, arguments)?;
            // Converting arguments can run script too. A stop or bound between interpreter
            // polls must prevent the next host action. The run reports the latched outcome.
            if ends.reached().is_some() {
                return Ok(Value::new_undefined(ctx));
            }
            // A call that waits holds its text until its answer: the host's count takes it
            // before the text is parsed, or the call is refused.
            let copies = calls.borrow().copies.clone();
            let held = match (&crossing, returns, &copies) {
                (Crossing::Text(text), Returns::Promise | Returns::Deferred, Some(copies)) => {
                    let Some(held) = copies.take(text.len()) else {
                        let message = too_much_held(text.len());
                        return Err(Exception::from_message(ctx.clone(), &message)?.throw());
                    };
                    Some(held)
                }
                _ => None,
            };
            let arguments = crossing
                .parse()
                .map_err(|error| Exception::throw_type(&ctx, &error.to_string()))?;
            let (id, call) = {
                let mut calls = calls.borrow_mut();
                let id = calls.next;
                calls.next += 1;
                let (call, mut answer) = Call::new(id);
                answer.held = held.clone();
                calls.host.call(&named, arguments, answer);
                (id, call)
            };
            match returns {
                Returns::Value => match call.returned(None) {
                    None => Ok(Value::new_undefined(ctx.clone())),
                    Some(Settlement::Value(value)) => from_json(&ctx, value),
                    Some(Settlement::Error(message)) => {
                        Err(Exception::from_message(ctx.clone(), &message)?.throw())
                    }
                    Some(Settlement::Named(name, message)) => {
                        Err(renamed(&ctx, name, &message)?.throw())
                    }
                },
                Returns::Promise | Returns::Deferred => {
                    let (promise, resolve, reject) = ctx.promise()?;
                    match call.returned(Some(&later)) {
                        Some(settlement) if returns == Returns::Promise => {
                            settle(&ctx, &resolve, &reject, settlement)?;
                        }
                        answer => {
                            calls
                                .borrow_mut()
                                .waiting
                                .insert(id, (resolve, reject, held));
                            if let Some(settlement) = answer {
                                // The run owns the receiver until it finishes driving this body.
                                let _ = later.send((id, settlement));
                            }
                        }
                    }
                    Ok(promise.into_value())
                }
            }
        };
        Function::new(self.ctx.clone(), call)?.with_name(name)
    }

    /// Runs the body and its jobs, stretch after stretch, until its promise settles or the run
    /// ends otherwise.
    fn drive(&self, main: Function<'js>) -> Result<Outcome, Outcome> {
        self.introduce()?;
        let promise = main
            .call::<_, rquickjs::Promise>(())
            .map_err(|error| self.failed(error))?;
        loop {
            if let Err(job) = self.ctx.drain_jobs() {
                let error = job.into_value(self.ctx);
                return Err(self.ends.reached().unwrap_or_else(|| match error {
                    Ok(value) => thrown(self.ctx, value),
                    Err(error) => self.failed(error),
                }));
            }
            if let Some(ended) = self.ends.reached() {
                return Err(ended);
            }
            match promise.state() {
                PromiseState::Resolved => return Ok(self.returned(&promise)),
                PromiseState::Rejected => {
                    let error = match promise.result::<Value>() {
                        Some(Err(error)) => error,
                        _ => rquickjs::Error::Exception,
                    };
                    return Ok(self.failed(error));
                }
                PromiseState::Pending => {}
            }
            self.ends.clock.pause();
            if let Some(ended) = self.ends.reached() {
                return Err(ended);
            }
            let (id, settlement) = self.answer()?;
            self.ends.clock.start();
            let waiting = self.calls.borrow_mut().waiting.remove(&id);
            if let Some((resolve, reject, _)) = waiting {
                settle(self.ctx, &resolve, &reject, settlement)
                    .map_err(|error| self.failed(error))?;
            }
        }
    }

    /// Runs the host's prelude, if it has one, once the body compiled and before it runs, and
    /// keeps the function it gives to be told of the promises made from then on.
    fn introduce(&self) -> Result<(), Outcome> {
        // The prelude calls the host: the borrow ends before it runs.
        let prelude = self.calls.borrow().host.prelude().map(str::to_owned);
        match prelude {
            Some(prelude) => {
                let given = self.ctx.eval::<Value, _>(prelude);
                let given = given.map_err(|error| self.failed(error))?;
                if let Some(function) = given.into_function() {
                    let kept = Persistent::save(self.ctx, function);
                    self.watcher.function.replace(Some(kept));
                }
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// The next host answer, or the outcome of a run stopped while it waited.
    fn answer(&self) -> Result<(u64, Settlement), Outcome> {
        #[cfg(test)]
        tests::on_wait();
        loop {
            match self.answers.recv_timeout(POLL) {
                Ok(answer) => return Ok(answer),
                Err(RecvTimeoutError::Timeout) if !self.ends.stop.is_stopped() => {}
                // The run holds a sender, so only a stop ends the wait.
                Err(_) => return Err(Outcome::Stopped),
            }
        }
    }

    /// The outcome of a body whose promise was fulfilled.
    fn returned(&self, promise: &rquickjs::Promise<'js>) -> Outcome {
        let json = promise
            .result::<Value>()
            .unwrap_or_else(|| Ok(Value::new_undefined(self.ctx.clone())))
            .and_then(|value| self.ctx.json_stringify(value))
            .and_then(|json| json.map(|json| json.to_string()).transpose());
        let outcome = match json {
            Ok(None) => Outcome::Returned(None),
            // The host copies no result of more than its bound for one value; the run fails.
            Ok(Some(json)) if json.len() > VALUE_BYTES => Outcome::Threw {
                error: format!("Error: {}", too_large(json.len())),
                stack: None,
            },
            Ok(Some(json)) => match serde_json::from_str(&json) {
                Ok(value) => Outcome::Returned(Some(value)),
                Err(error) => Outcome::Threw {
                    error: error.to_string(),
                    stack: None,
                },
            },
            Err(error) => self.failed(error),
        };
        self.ends.reached().unwrap_or(outcome)
    }

    /// The outcome of a failed engine call: a bound or a stop if one was reached, else what the
    /// script threw.
    fn failed(&self, error: rquickjs::Error) -> Outcome {
        if let Some(ended) = self.ends.reached() {
            return ended;
        }
        let outcome = match error {
            rquickjs::Error::Exception => thrown(self.ctx, self.ctx.catch()),
            error => Outcome::Threw {
                error: error.to_string(),
                stack: None,
            },
        };
        self.ends.reached().unwrap_or(outcome)
    }
}

/// The value as the script would print it, and its stack if it is an error.
fn thrown<'js>(ctx: &Ctx<'js>, value: Value<'js>) -> Outcome {
    let stack = value
        .as_object()
        .and_then(|object| Exception::from_object(object.clone()))
        .and_then(|exception| exception.stack());
    let error = Coerced::<String>::from_js(ctx, value.clone())
        .map(|text| text.0)
        .unwrap_or_else(|_| {
            ctx.catch();
            value.type_name().to_owned()
        });
    Outcome::Threw { error, stack }
}

/// The arguments of a host function call as they cross: a lone numeric handle as it is, or the
/// JSON text of the arguments, not parsed yet.
enum Crossing {
    Handle(i64),
    Text(String),
    Nothing,
}

impl Crossing {
    /// The JSON of each argument; an argument JSON cannot hold is `null`.
    fn parse(self) -> serde_json::Result<Vec<serde_json::Value>> {
        match self {
            Crossing::Handle(number) => Ok(vec![serde_json::Value::from(number)]),
            Crossing::Text(text) => serde_json::from_str(&text),
            Crossing::Nothing => Ok(Vec::new()),
        }
    }
}

/// What the arguments of a host function call cross as; a text over [`VALUE_BYTES`] is refused
/// with an `Error` the script can catch, before it is parsed.
fn json_text<'js>(ctx: &Ctx<'js>, arguments: Vec<Value<'js>>) -> rquickjs::Result<Crossing> {
    // A single numeric handle can be released even when the script has made writes to
    // array indices throw. Do not build a script array for this scalar.
    if let [value] = arguments.as_slice() {
        if let Some(number) = value.as_number() {
            if number.fract() == 0.0 && number.abs() < (1_u64 << 53) as f64 {
                return Ok(Crossing::Handle(number as i64));
            }
        }
    }
    let Some(json) = ctx.json_stringify(arguments)? else {
        return Ok(Crossing::Nothing);
    };
    let text = json.to_string()?;
    if text.len() > VALUE_BYTES {
        return Err(Exception::from_message(ctx.clone(), &too_large(text.len()))?.throw());
    }
    Ok(Crossing::Text(text))
}

/// A copy of `value` in the context, made from its JSON; `undefined` for `None`.
fn from_json<'js>(
    ctx: &Ctx<'js>,
    value: Option<serde_json::Value>,
) -> rquickjs::Result<Value<'js>> {
    match value {
        Some(value) => ctx.json_parse(value.to_string()),
        None => Ok(Value::new_undefined(ctx.clone())),
    }
}

/// Settles a waiting promise with the host's answer.
fn settle<'js>(
    ctx: &Ctx<'js>,
    resolve: &Function<'js>,
    reject: &Function<'js>,
    settlement: Settlement,
) -> rquickjs::Result<()> {
    match settlement {
        Settlement::Value(value) => resolve.call((from_json(ctx, value)?,)),
        Settlement::Error(message) => {
            reject.call((Exception::from_message(ctx.clone(), &message)?,))
        }
        Settlement::Named(name, message) => reject.call((renamed(ctx, name, &message)?,)),
    }
}

/// An `Error` with `name` in place of its class's, as the script reads `error.name`.
fn renamed<'js>(ctx: &Ctx<'js>, name: &str, message: &str) -> rquickjs::Result<Exception<'js>> {
    let error = Exception::from_message(ctx.clone(), message)?;
    let name = Property::from(name).writable().configurable();
    error.as_object().prop("name", name)?;
    Ok(error)
}

mod check;
pub mod records;
#[cfg(test)]
mod tests;
