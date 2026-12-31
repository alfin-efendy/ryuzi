//! The tokenizer: upstream highlight.js run in QuickJS through `rquickjs` (ADR 0085).
//!
//! Nothing starts before the first call. The first [`tokenize`] on the shell's thread starts the
//! engine: a runtime, a context, Ryuzi's wrapper (bridge.js) and the published core. A grammar is
//! loaded the first time a call names it among its registrations, and stays loaded. A Session
//! that shows no code starts no engine.
//!
//! The scripts reach nothing outside the engine. The context has only the ECMAScript built-ins
//! the scripts use: the base objects, `eval` to compile them, regular expressions, JSON, `Map`
//! and `Set`, and promises, which module evaluation needs. The runtime has no module loader, so a
//! module can import nothing, and no file, process or network objects. The wrapper adds a
//! `console` that drops what the core logs. The text goes to `highlight` as a value, with
//! `ignoreIllegals` true, and is never evaluated.
//!
//! Each call runs within [`Bounds`], from its start, through the engine's start and the grammar
//! loads it needs, to reading back the tree. Time is checked at the end of the call and by the
//! interrupt handler. QuickJS calls it every 10,000 polls in the interpreter or the regular
//! expression matcher (`js_poll_interrupts` and `lre_poll_timeout`). Memory is checked by the
//! engine's allocator, which refuses any allocation past the call's allowance. A call that
//! exhausts a bound, or whose script throws, returns its text plain with the reason. A bound also
//! ends the engine, whose state the stopped script may have left half changed; the next call
//! starts a new one. An error keeps the engine.
//!
//! [`BOUNDS`] gives every call of the shell 2 seconds and 64 MiB more than its engine held when
//! it began; [`STACK`] keeps the scripts' recursion within the shell's stack. The ordinary work
//! fits them by a wide margin (`every_grammar_and_every_case_f_block_fits_the_bounds`, run on a
//! 1 MiB stack, with QuickJS optimised as in the release build). These are the numbers of
//! 2026-12-20, on the machine of ADR 0085's measurements, which other builds shared:
//!
//! - Every grammar Ryuzi carries, loaded into one engine and given its own name: no call took
//!   more than 11 ms, and the engine held 30 MiB after the last.
//! - Each block of case (f), given to a new engine that starts and loads its grammars in the same
//!   call: at most 12 ms. The engine then held at most 1.2 MiB.
//! - Each block repeated to nearly 50,000 UTF-16 units, the reference's longest highlighted
//!   text: at most 460 ms (JSON), adding at most 7 MiB.

use std::cell::{Cell, RefCell};
use std::ptr;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rquickjs::allocator::{Allocator, RustAllocator};
use rquickjs::context::intrinsic::{Eval, Json, MapSet, Promise, RegExp, RegExpCompiler};
use rquickjs::{
    CatchResultExt, Context, Ctx, Function, Module, Object, Persistent, Runtime, Value,
};

use super::grammars;

/// Ryuzi's wrapper around the published scripts.
const BRIDGE: &str = concat!(
    include_str!("bridge.js"),
    "(",
    include_str!("registry/patterns.js"),
    ",",
    include_str!("registry/work.js"),
    ")"
);

/// Ryuzi's own Cedar grammar (registry/cedar.js) and the name each engine's core registers it
/// under as it starts, before any other grammar (chunk-zy0nrb0r.js `xe.core`). It is no published
/// script, so [`grammars::script`] does not name it.
const CEDAR: (&str, &str) = ("cedar", include_str!("registry/cedar.js"));

/// How long one call may run and how much memory it may add to its engine.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bounds {
    pub(crate) time: Duration,
    pub(crate) memory: usize,
}

/// The bounds of every call the shell makes.
pub(crate) const BOUNDS: Bounds = Bounds {
    time: Duration::from_secs(2),
    memory: 64 << 20,
};

/// The bounds of the shell's own engines.
#[cfg(not(test))]
const OWN: Bounds = BOUNDS;
/// In the unit tests, which run beside other work, a call's time only ends one that hangs: what a
/// call may take is compared with the processor time its thread spent (`tests::processor_time`).
#[cfg(test)]
const OWN: Bounds = Bounds {
    time: Duration::from_secs(60),
    ..BOUNDS
};

/// The stack the engine's scripts may use below the point where the engine started. The shell
/// draws on the main thread, whose stack is 1 MiB: past this, a script's recursion throws a
/// `RangeError` instead of overflowing the shell's stack.
const STACK: usize = 512 << 10;

/// A node of the scope tree the core builds: its scope, if any, and its children in text order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) scope: Option<String>,
    pub(crate) children: Vec<Child>,
}

/// A text leaf, as the core emitted it (adjacent leaves are not merged), or a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Child {
    Text(String),
    Node(Node),
}

impl Node {
    /// The text leaves in text order, each with the scopes of the nodes it is in, outermost
    /// first.
    pub(crate) fn leaves(&self) -> Vec<(&str, Vec<&str>)> {
        fn visit<'a>(
            node: &'a Node,
            path: &mut Vec<&'a str>,
            out: &mut Vec<(&'a str, Vec<&'a str>)>,
        ) {
            let scoped = node
                .scope
                .as_deref()
                .inspect(|scope| path.push(scope))
                .is_some();
            for child in &node.children {
                match child {
                    Child::Text(text) => out.push((text, path.clone())),
                    Child::Node(node) => visit(node, path, out),
                }
            }
            if scoped {
                path.pop();
            }
        }
        let mut out = Vec::new();
        visit(self, &mut Vec::new(), &mut out);
        out
    }

    /// The node the core's JSON describes: `scope`, if a string, and `children`, each a text
    /// leaf or a node.
    fn read(value: &serde_json::Value) -> Option<Node> {
        let scope = match value.get("scope") {
            None | Some(serde_json::Value::Null) => None,
            Some(scope) => Some(scope.as_str()?.to_owned()),
        };
        let children = value
            .get("children")?
            .as_array()?
            .iter()
            .map(|child| match child {
                serde_json::Value::String(text) => Some(Child::Text(text.clone())),
                node => Node::read(node).map(Child::Node),
            })
            .collect::<Option<_>>()?;
        Some(Node { scope, children })
    }
}

/// What a call returns: the scope tree, or the original text to draw plain and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Tokens {
    Tree(Node),
    Plain { text: String, reason: Reason },
}

/// Why a call returned its text plain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    /// No grammar is available. No call threw and no work was charged.
    Skipped,
    /// A script threw, a grammar was asked for that Ryuzi does not carry, or the scope tree did
    /// not read back as the text.
    Error(String),
    /// The call ran out of one of its [`Bounds`].
    Exhausted(Bound),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bound {
    Time,
    Memory,
}

#[cfg(test)]
thread_local! {
    // Each shell draws on its own thread; its engine starts on the first call made there.
    static SHELL: RefCell<Tokenizer> = RefCell::new(Tokenizer::new(OWN, grammars::script));
}

thread_local! {
    // Keep compiled modes separate from the upstream span checks.
    static BOUNDED: RefCell<Tokenizer> = RefCell::new(Tokenizer {
        reference: true,
        ..Tokenizer::new(OWN, grammars::script)
    });
}

#[derive(Debug)]
pub(crate) struct Charged {
    pub(crate) tokens: Tokens,
    pub(crate) spent: usize,
}

pub(super) fn bounded(text: &str, canonical: &str, registrations: &[&str]) -> Charged {
    BOUNDED.with_borrow_mut(|tokenizer| tokenizer.measured(text, canonical, registrations))
}

pub(super) fn line_cost(text: &str, canonical: &str, registrations: &[&str]) -> usize {
    BOUNDED.with_borrow_mut(|tokenizer| {
        tokenizer
            .call(registrations, |engine| engine.line_cost(text, canonical))
            .unwrap_or_default()
    })
}

/// Highlights `text` with the grammar `canonical`, after loading each grammar of
/// `registrations` the shell's engine has not loaded yet, in their order.
#[cfg(test)]
pub(crate) fn tokenize(text: &str, canonical: &str, registrations: &[&str]) -> Tokens {
    SHELL.with_borrow_mut(|tokenizer| tokenizer.tokenize(text, canonical, registrations))
}

/// The engines the shell's thread has started.
#[cfg(test)]
pub(crate) fn starts() -> usize {
    SHELL.with_borrow(|tokenizer| tokenizer.starts)
}

/// The engines of [`bounded`] calls the shell's thread has started.
#[cfg(test)]
pub(crate) fn bounded_starts() -> usize {
    BOUNDED.with_borrow(|tokenizer| tokenizer.starts)
}

/// The scripts the shell's thread has loaded, in order: `core` for each engine's core with the
/// Cedar grammar it registers as it starts, and each other grammar by its name.
#[cfg(test)]
pub(crate) fn loads() -> Vec<String> {
    SHELL.with_borrow(|tokenizer| tokenizer.loads.clone())
}

/// The engine's memory in use, and the most the running call may bring it to.
struct Meter {
    used: Cell<usize>,
    limit: Cell<usize>,
    refused: Cell<bool>,
    /// The most the engine held since the running call started.
    #[cfg(test)]
    peak: Cell<usize>,
}

impl Meter {
    fn new() -> Self {
        Meter {
            used: Cell::new(0),
            limit: Cell::new(usize::MAX),
            refused: Cell::new(false),
            #[cfg(test)]
            peak: Cell::new(0),
        }
    }

    /// Lets the call that starts now add `allowance` bytes to what the engine holds.
    fn arm(&self, allowance: usize) {
        self.limit.set(self.used.get().saturating_add(allowance));
        self.refused.set(false);
        #[cfg(test)]
        self.peak.set(self.used.get());
    }

    /// Ends the call's allowance, and says whether the call ran out of it.
    fn disarm(&self) -> bool {
        self.limit.set(usize::MAX);
        self.refused.replace(false)
    }

    fn admits(&self, more: usize) -> bool {
        let admitted = self.used.get().saturating_add(more) <= self.limit.get();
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

/// The engine's allocator: Rust's, counted by the [`Meter`], which refuses what is past the
/// running call's allowance.
struct Metered(Rc<Meter>);

// SAFETY: every pointer comes from and goes back to `RustAllocator`, which keeps the trait's
// rules; the meter only adds a check before an allocation and counts the sizes it reports.
unsafe impl Allocator for Metered {
    fn alloc(&mut self, size: usize) -> *mut u8 {
        if !self.0.admits(size) {
            return ptr::null_mut();
        }
        let allocated = RustAllocator.alloc(size);
        if !allocated.is_null() {
            // SAFETY: `allocated` was just allocated by `RustAllocator`.
            self.0.add(unsafe { RustAllocator::usable_size(allocated) });
        }
        allocated
    }

    fn calloc(&mut self, count: usize, size: usize) -> *mut u8 {
        let Some(total) = count.checked_mul(size) else {
            return ptr::null_mut();
        };
        if !self.0.admits(total) {
            return ptr::null_mut();
        }
        let allocated = RustAllocator.calloc(count, size);
        if !allocated.is_null() {
            // SAFETY: `allocated` was just allocated by `RustAllocator`.
            self.0.add(unsafe { RustAllocator::usable_size(allocated) });
        }
        allocated
    }

    unsafe fn dealloc(&mut self, allocated: *mut u8) {
        self.0.remove(RustAllocator::usable_size(allocated));
        RustAllocator.dealloc(allocated);
    }

    unsafe fn realloc(&mut self, allocated: *mut u8, new_size: usize) -> *mut u8 {
        if allocated.is_null() {
            return self.alloc(new_size);
        }
        let old_size = RustAllocator::usable_size(allocated);
        if new_size > old_size && !self.0.admits(new_size - old_size) {
            return ptr::null_mut();
        }
        let moved = RustAllocator.realloc(allocated, new_size);
        if !moved.is_null() {
            self.0.remove(old_size);
            self.0.add(RustAllocator::usable_size(moved));
        }
        moved
    }

    unsafe fn usable_size(allocated: *mut u8) -> usize {
        RustAllocator::usable_size(allocated)
    }
}

/// When the running call must stop.
#[derive(Default)]
struct Clock {
    deadline: Cell<Option<Instant>>,
}

impl Clock {
    fn arm(&self, deadline: Instant) {
        self.deadline.set(Some(deadline));
    }

    /// Check even when the call finished between two QuickJS interrupts.
    fn disarm(&self) -> bool {
        let expired = self.stops();
        self.deadline.set(None);
        expired
    }

    /// The interrupt handler's answer: stop once the deadline has passed.
    fn stops(&self) -> bool {
        self.deadline
            .get()
            .is_some_and(|deadline| Instant::now() >= deadline)
    }
}

/// The shell's tokenizer: its bounds, the scripts it can load, and its engine once one started.
struct Tokenizer {
    reference: bool,
    bounds: Bounds,
    scripts: fn(&str) -> Option<&'static str>,
    meter: Rc<Meter>,
    clock: Rc<Clock>,
    engine: Option<Engine>,
    #[cfg(test)]
    starts: usize,
    #[cfg(test)]
    loads: Vec<String>,
}

impl Tokenizer {
    fn new(bounds: Bounds, scripts: fn(&str) -> Option<&'static str>) -> Self {
        Tokenizer {
            reference: false,
            bounds,
            scripts,
            meter: Rc::new(Meter::new()),
            clock: Rc::default(),
            engine: None,
            #[cfg(test)]
            starts: 0,
            #[cfg(test)]
            loads: Vec::new(),
        }
    }

    #[cfg(test)]
    fn tokenize(&mut self, text: &str, canonical: &str, registrations: &[&str]) -> Tokens {
        self.measured(text, canonical, registrations).tokens
    }

    fn measured(&mut self, text: &str, canonical: &str, registrations: &[&str]) -> Charged {
        let plain = |reason| Tokens::Plain {
            text: text.to_owned(),
            reason,
        };
        let reference = self.reference;
        let mut spent = 0;
        let result = self.call(registrations, |engine| {
            let json = engine.tokenize(text, canonical, reference)?;
            let result: serde_json::Value =
                serde_json::from_str(&json).map_err(|error| error.to_string())?;
            spent = result["spent"].as_u64().ok_or("missing work charge")? as usize;
            if let Some(error) = result["error"].as_str() {
                return Err(error.to_owned());
            }
            let tree = Node::read(&result["tree"]).ok_or("the scope tree could not be read")?;
            let back: String = tree.leaves().into_iter().map(|(leaf, _)| leaf).collect();
            if back != text {
                return Err("the scope tree lost text".into());
            }
            Ok(Tokens::Tree(tree))
        });
        Charged {
            tokens: result.unwrap_or_else(plain),
            spent,
        }
    }

    fn call<T>(
        &mut self,
        registrations: &[&str],
        action: impl FnOnce(&Engine) -> Result<T, String>,
    ) -> Result<T, Reason> {
        if let Some(name) = registrations
            .iter()
            .find(|name| **name != CEDAR.0 && (self.scripts)(name).is_none())
        {
            return Err(if self.reference {
                Reason::Skipped
            } else {
                Reason::Error(format!("Ryuzi has no grammar named {name}"))
            });
        }
        self.clock.arm(Instant::now() + self.bounds.time);
        self.meter.arm(self.bounds.memory);
        let result = self.prepare(registrations).and_then(action);
        let timed_out = self.clock.disarm();
        let refused = self.meter.disarm();
        if timed_out || refused {
            self.engine = None;
            let bound = if timed_out {
                Bound::Time
            } else {
                Bound::Memory
            };
            return Err(Reason::Exhausted(bound));
        }
        result.map_err(Reason::Error)
    }

    /// Starts the engine if none runs and loads the grammars of `registrations` it lacks.
    fn prepare(&mut self, registrations: &[&str]) -> Result<&Engine, String> {
        if self.engine.is_none() {
            self.engine = Some(Engine::start(&self.meter, &self.clock)?);
            #[cfg(test)]
            {
                self.starts += 1;
                self.loads.push("core".into());
            }
        }
        let engine = self.engine.as_mut().expect("started above");
        for name in registrations {
            if !engine
                .registered
                .iter()
                .any(|known| known.as_str() == *name)
            {
                let script = (self.scripts)(name).expect("checked before the call");
                engine.register(name, script, self.reference)?;
                #[cfg(test)]
                self.loads.push((*name).to_owned());
            }
        }
        Ok(engine)
    }

    /// Evaluates `source` as a script in the engine, started if it has not been, and returns its
    /// value as a string or the message of what it threw.
    #[cfg(test)]
    fn evaluate(&mut self, source: &str) -> String {
        if self.engine.is_none() {
            self.engine = Some(Engine::start(&self.meter, &self.clock).unwrap());
        }
        let engine = self.engine.as_ref().unwrap();
        engine.context.with(|ctx| {
            ctx.eval::<rquickjs::Coerced<String>, _>(source)
                .catch(&ctx)
                .map_or_else(|error| error.to_string(), |value| value.0)
        })
    }

    /// Evaluates `source` as a module in the engine and returns the message of what it threw.
    #[cfg(test)]
    fn evaluate_module(&mut self, source: &str) -> Option<String> {
        if self.engine.is_none() {
            self.engine = Some(Engine::start(&self.meter, &self.clock).unwrap());
        }
        let engine = self.engine.as_ref().unwrap();
        engine.context.with(|ctx| {
            module_default(&ctx, source, source)
                .catch(&ctx)
                .err()
                .map(|error| error.to_string())
        })
    }
}

/// A started engine. The wrapper's object comes first, so that it is released before the context
/// and the runtime it belongs to.
struct Engine {
    bridge: Persistent<Object<'static>>,
    registered: Vec<String>,
    context: Context,
    _runtime: Runtime,
}

impl Engine {
    /// A runtime whose allocations `meter` counts and whose running scripts `clock` stops, a
    /// context with the built-ins the scripts use, the wrapper, and the core with Cedar.
    fn start(meter: &Rc<Meter>, clock: &Rc<Clock>) -> Result<Engine, String> {
        let runtime =
            Runtime::new_with_alloc(Metered(meter.clone())).map_err(|error| error.to_string())?;
        let clock = clock.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || clock.stops())));
        runtime.set_max_stack_size(STACK);
        let context =
            Context::custom::<(Eval, RegExpCompiler, RegExp, Json, MapSet, Promise)>(&runtime)
                .map_err(|error| error.to_string())?;
        let bridge = context.with(|ctx| {
            let started = || -> rquickjs::Result<Persistent<Object<'static>>> {
                let bridge: Object = ctx.eval(BRIDGE)?;
                let core = module_default(&ctx, "highlight.js/es/core.min.js", grammars::CORE)?;
                bridge.get::<_, Function>("core")?.call::<_, ()>((core,))?;
                let (name, script) = CEDAR;
                let cedar = module_default(&ctx, "cedar.js", script)?;
                bridge
                    .get::<_, Function>("register")?
                    .call::<_, ()>((name, cedar, false))?;
                Ok(Persistent::save(&ctx, bridge))
            };
            started().catch(&ctx).map_err(|error| error.to_string())
        })?;
        Ok(Engine {
            bridge,
            registered: vec![CEDAR.0.to_owned()],
            context,
            _runtime: runtime,
        })
    }

    /// Evaluates the grammar `name`'s script and registers its definition under `name`.
    fn register(&mut self, name: &str, script: &str, reference: bool) -> Result<(), String> {
        self.context.with(|ctx| {
            let registered = || -> rquickjs::Result<()> {
                let file = format!("highlight.js/es/languages/{name}.min.js");
                let definition = module_default(&ctx, file, script)?;
                let bridge = self.bridge.clone().restore(&ctx)?;
                bridge
                    .get::<_, Function>("register")?
                    .call::<_, ()>((name, definition, reference))
            };
            registered().catch(&ctx).map_err(|error| error.to_string())
        })?;
        self.registered.push(name.to_owned());
        Ok(())
    }

    fn line_cost(&self, text: &str, canonical: &str) -> Result<usize, String> {
        self.context.with(|ctx| {
            let cost = || -> rquickjs::Result<f64> {
                let bridge = self.bridge.clone().restore(&ctx)?;
                bridge
                    .get::<_, Function>("lineCost")?
                    .call((canonical, text))
            };
            cost()
                .catch(&ctx)
                .map(|n| n as usize)
                .map_err(|error| error.to_string())
        })
    }

    /// The JSON of `text`'s scope tree or error and the work charged.
    fn tokenize(&self, text: &str, canonical: &str, reference: bool) -> Result<String, String> {
        self.context.with(|ctx| {
            let tokenized = || -> rquickjs::Result<String> {
                let bridge = self.bridge.clone().restore(&ctx)?;
                bridge
                    .get::<_, Function>("tokenize")?
                    .call((text, canonical, reference))
            };
            tokenized().catch(&ctx).map_err(|error| error.to_string())
        })
    }
}

/// Evaluates `source` as the module `name` and returns its default export. With no loader in
/// the runtime, an import fails.
pub(super) fn module_default<'js>(
    ctx: &Ctx<'js>,
    name: impl Into<Vec<u8>>,
    source: &str,
) -> rquickjs::Result<Value<'js>> {
    let (module, evaluated) = Module::declare(ctx.clone(), name, source)?.eval()?;
    evaluated.finish::<()>()?;
    module.get("default")
}

#[cfg(test)]
pub(in crate::adapters::input::tui) mod tests;
