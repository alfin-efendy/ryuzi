//! Running the body of a workflow script (ADR 0088): the port a runner implements, what a run is
//! given, and what it gives back. The Workflow tool hands a runner the body that follows the
//! script's `meta` statement and its arguments; the runner runs the body in a context of its own,
//! bounded in time, memory and stack, and calls the host for each function the host offers. No
//! Provider is involved: the host decides what a function does, now or later.
//!
//! A body is plain JavaScript run as the body of an async function in strict mode, so it may
//! `await` and `return` at its top level (chunk-dy1shxyf.js `vBt`). Its arguments are the global
//! `args`, a copy made from their JSON. What it returns, and what it hands a host function, crosses
//! as JSON too, so nothing of the context reaches the host and nothing of the host the context.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde_json::Value;

pub mod bundled;
pub mod globals;
pub mod journal;
pub mod lookup;
pub mod outline;
pub mod scripts;
pub mod validation;

/// The script limit (chunk-xs8qwraz.js `qP`), in bytes for a file and UTF-16 code units for text.
pub const SCRIPT_BYTES: usize = 524_288;

/// The length in UTF-16 code units if the inline script or the runner's body is too long.
pub(crate) fn overlong_script(text: &str) -> Option<usize> {
    let units = text.encode_utf16().count();
    (units > SCRIPT_BYTES).then_some(units)
}

/// The most JSON text one crossing value may have on the host: the arguments of one host call,
/// or what a run returns. The reference runs its scripts in its own process and has no such
/// bound; this one is Ryuzi's (the orchestrator's ruling of 2026-12-21 on ticket 43, ADR 0088).
pub const VALUE_BYTES: usize = 4 << 20;

/// The most JSON text the host may hold at once, in sum, for the calls of one top-level run and
/// its child workflows that wait for an answer (Ryuzi's own bound, as [`VALUE_BYTES`] is).
pub const HELD_BYTES: usize = 64 << 20;

/// The JSON text the host holds for calls that wait for an answer, counted for one top-level
/// run and shared by its child workflows. A call takes its bytes before its text is parsed and
/// gives them back once it is answered, or when its run ends.
#[derive(Debug, Default)]
pub struct Copies(AtomicUsize);

impl Copies {
    /// Takes `bytes` more, or nothing when the sum would pass [`HELD_BYTES`].
    pub(crate) fn take(self: &Arc<Self>, bytes: usize) -> Option<Held> {
        let mut held = self.0.load(Ordering::SeqCst);
        loop {
            let more = held.checked_add(bytes).filter(|more| *more <= HELD_BYTES)?;
            match (self.0).compare_exchange(held, more, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => {
                    return Some(Held {
                        copies: self.clone(),
                        bytes: Arc::new(AtomicUsize::new(bytes)),
                    })
                }
                Err(now) => held = now,
            }
        }
    }

    /// The bytes held now.
    #[cfg(test)]
    fn held(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

/// The answer and the waiting promise each hold a handle. Whichever ends first releases
/// the charge, even if a timer is cancelled or a late reply outlives the run.
#[derive(Clone)]
pub(crate) struct Held {
    copies: Arc<Copies>,
    bytes: Arc<AtomicUsize>,
}

impl Drop for Held {
    fn drop(&mut self) {
        let bytes = self.bytes.swap(0, Ordering::SeqCst);
        if bytes != 0 {
            self.copies.0.fetch_sub(bytes, Ordering::SeqCst);
        }
    }
}

/// What a script is told when a value it hands the host is too large: Ryuzi's words, naming
/// the bound.
pub fn too_large(bytes: usize) -> String {
    format!(
        "a value handed to the host is {bytes} bytes of JSON text, over the limit of {VALUE_BYTES}"
    )
}

/// What a script is told when the host already holds too much for calls that wait.
pub fn too_much_held(bytes: usize) -> String {
    format!(
        "the host cannot hold {bytes} more bytes of JSON text for this call: the calls of this \
         run that wait for an answer may hold at most {HELD_BYTES} in sum"
    )
}

/// The bounds of every run outside tests. The time is the reference's: a script that runs this
/// long without waiting for the host is stopped (chunk-dy1shxyf.js `co`). The memory and the stack
/// are Ryuzi's own, chosen in ADR 0088.
pub const BOUNDS: Bounds = Bounds {
    stretch: Duration::from_secs(30),
    memory: 256 << 20,
    stack: 4 << 20,
};

/// How far a run may go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// How long the script may run without waiting for a host function's answer. The time it
    /// waits is not counted, and every answer that arrives starts a new stretch.
    pub stretch: Duration,
    /// How many bytes the run's engine may hold.
    pub memory: usize,
    /// How many bytes of stack the script may use; a deeper recursion throws a `RangeError` the
    /// script may catch.
    pub stack: usize,
}

/// One run: a body and its arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    /// The script after its `meta` statement.
    pub body: String,
    /// The value of the global `args`; without arguments `args` is `undefined`.
    pub args: Option<Value>,
}

/// A function the host offers the script, as a global of that name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostFunction {
    pub name: String,
    pub returns: Returns,
}

/// What a host function gives the script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Returns {
    /// The value the host answers during the call, or `undefined` when it answers nothing then;
    /// an error answer is thrown. A later answer is dropped.
    Value,
    /// A promise that settles with the host's answer, given during the call or later: it is
    /// fulfilled with the value, or rejected with an `Error` of the message.
    Promise,
    /// Like `Promise`, but even an immediate answer starts a new stretch after queued jobs.
    Deferred,
}

/// The host side of a run: the functions it offers and what each call does. A runner calls it on
/// the thread the run is on, which may be one of its own.
pub trait Host: Send {
    /// The functions the script sees, installed after the context's own globals.
    fn functions(&self) -> Vec<HostFunction>;

    /// The script called `name` with `arguments`, each the JSON of one argument (`null` for one
    /// JSON cannot hold). Answer through `answer`, during the call or later from any thread; an
    /// answer never given leaves a promise pending until the run is stopped.
    fn call(&mut self, name: &str, arguments: Vec<Value>, answer: Answer);

    /// A script of the host's own, run as a script in the context once the body compiled and
    /// right before the body runs; it sees the host's functions and may build globals on them.
    /// When it evaluates to a function, the runner calls that with each promise the context makes
    /// from then on: `(promise, parent, false)` as it is made, `parent` being the promise whose
    /// `then()` made it or `undefined`, and `(promise, undefined, true)` right before the job
    /// that runs the `then()` of what `promise` was resolved with. What it throws is dropped.
    fn prelude(&self) -> Option<&str> {
        None
    }

    /// The count of the JSON text held for calls that wait, when the host bounds its sum; the
    /// runner takes and gives back each waiting call's bytes there.
    fn copies(&self) -> Option<Arc<Copies>> {
        None
    }
}

/// How a host function's call ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Settlement {
    /// A copy of the value made from its JSON, or `undefined` for `None`.
    Value(Option<Value>),
    /// An `Error` with this message.
    Error(String),
    /// An `Error` with this `name` and message.
    Named(&'static str, String),
}

/// The answer to one host function call. It can be moved to another thread.
pub struct Answer {
    id: u64,
    slot: Arc<Mutex<Slot>>,
    pub(crate) held: Option<Held>,
}

/// Where an answer goes: kept for the runner while the call lasts, sent to the run once the call
/// returned without one, or dropped.
enum Slot {
    During(Option<Settlement>),
    After(Sender<(u64, Settlement)>),
    Dropped,
}

impl Answer {
    /// Fulfils the call with a copy of `value`, or with `undefined` for `None`.
    pub fn value(self, value: Option<Value>) {
        self.settle(Settlement::Value(value));
    }

    /// Fails the call with an `Error` whose message is `message`.
    pub fn error(self, message: impl Into<String>) {
        self.settle(Settlement::Error(message.into()));
    }

    /// Ends the call as `settlement` says.
    pub(crate) fn settle(self, settlement: Settlement) {
        drop(self.held);
        let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        match &mut *slot {
            Slot::During(during) => *during = Some(settlement),
            // The run may have ended; then nobody waits for the answer.
            Slot::After(run) => drop(run.send((self.id, settlement))),
            Slot::Dropped => {}
        }
    }
}

/// The runner's side of one call's [`Answer`].
pub(crate) struct Call {
    slot: Arc<Mutex<Slot>>,
}

impl Call {
    /// A call numbered `id` and the answer to hand the host.
    pub(crate) fn new(id: u64) -> (Call, Answer) {
        let slot = Arc::new(Mutex::new(Slot::During(None)));
        let answer = Answer {
            id,
            slot: slot.clone(),
            held: None,
        };
        (Call { slot }, answer)
    }

    /// Once the host's `call` returned: the answer it gave during the call, if any. Otherwise a
    /// later answer goes to `later` with the call's number, or nowhere without one.
    pub(crate) fn returned(self, later: Option<&Sender<(u64, Settlement)>>) -> Option<Settlement> {
        let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        match std::mem::replace(&mut *slot, Slot::Dropped) {
            Slot::During(Some(settlement)) => Some(settlement),
            _ => {
                if let Some(run) = later {
                    *slot = Slot::After(run.clone());
                }
                None
            }
        }
    }
}

/// Stops a run from another thread: a running script at its next check, a waiting run at once.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn stop(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_stopped(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The body returned: the JSON of its value, or `None` for a value JSON cannot hold, such as
    /// `undefined`.
    Returned(Option<Value>),
    /// The body threw, or its promise was rejected: the value as text (`Error: message` for an
    /// error) and an error's stack.
    Threw {
        error: String,
        stack: Option<String>,
    },
    /// Nothing ran.
    Refused(Refusal),
    /// A bound of [`Bounds`] ended the run.
    Exhausted(Bound),
    /// [`Stop`] ended the run.
    Stopped,
}

/// Why a body was not run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The body exceeds the limit of [`SCRIPT_BYTES`] UTF-16 code units: its length in them.
    TooLarge { units: usize },
    /// The body is not the body of one async function: the engine's `SyntaxError`.
    Syntax(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    Time,
    Memory,
}

/// Why the engine would not start a body: its own message, such as `SyntaxError: …`, and the
/// byte offset in the body it points at, when it points at one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub message: String,
    pub at: Option<usize>,
}

/// The port: runs a body in a context of its own.
pub trait Runner {
    /// Starts a background script on its engine thread. The Session owns the handle
    /// and joins it after the outcome arrives or it stops the run.
    fn start(
        &self,
        script: Script,
        host: Box<dyn Host>,
        stop: Stop,
        ended: Box<dyn FnOnce(Outcome) + Send>,
    ) -> std::io::Result<std::thread::JoinHandle<()>>;

    /// Runs `script` until its body settles, a bound ends it or `stop` is set, and holds the
    /// calling thread until then.
    fn run(&self, script: &Script, host: Box<dyn Host>, stop: &Stop) -> Outcome;

    /// Compiles `body` as [`Runner::run`] compiles it before it starts, and runs none of it:
    /// `Ok` when a run would start the body, else the engine's diagnostic. It does not bound the
    /// body's length; the caller does.
    fn check(&self, body: &str) -> Result<(), Diagnostic>;
}
