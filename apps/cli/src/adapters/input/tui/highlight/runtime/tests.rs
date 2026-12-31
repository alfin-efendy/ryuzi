//! The tokenizer at its private boundary: the engine's start and loads, the scope tree, what the
//! scripts can reach, and the per-call bounds forced one at a time with controlled limits.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Instant;

use super::*;

/// Case (f) of fixtures/terminal/custom-themes-and-highlighting-120x40.json.
const FIXTURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json"
));

/// The code of case (f)'s block in `language`.
fn block(language: &str) -> String {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    fixture["codeHighlighting"]["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|block| block["language"] == language)
        .unwrap()["code"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The Rust block's leaves as the measurement's own walk of the 11.11.2 tree gave them
/// (research/highlighting-measurements.md section 8, `out/versions/11.11.2/batch-quickjs.jsonl`,
/// line 1).
const RUST_LEAVES: [(&str, &[&str]); 28] = [
    ("use", &["keyword"]),
    (" ", &[]),
    ("std::", &[]),
    ("fmt;\n", &[]),
    ("// greet the user", &["comment"]),
    ("\n", &[]),
    ("fn", &["keyword"]),
    (" ", &[]),
    ("greet", &["title.function"]),
    ("(name: &", &[]),
    ("str", &["type"]),
    (") ", &[]),
    ("->", &["punctuation"]),
    (" ", &[]),
    ("String", &["type"]),
    (" {\n    ", &[]),
    ("let", &["keyword"]),
    (" ", &[]),
    ("n", &["variable"]),
    (": ", &[]),
    ("u32", &["type"]),
    (" = ", &[]),
    ("42", &["number"]),
    (";\n    ", &[]),
    ("format!", &["built_in"]),
    ("(", &[]),
    ("\"Hello, {}! {}\"", &["string"]),
    (", name, n)\n}", &[]),
];

/// The JavaScript block's leaves from the same walk (line 3).
const JAVASCRIPT_LEAVES: [(&str, &[&str]); 33] = [
    ("const", &["keyword"]),
    (" fs ", &[]),
    ("= ", &[]),
    ("require", &["built_in"]),
    ("(", &[]),
    ("\"fs\"", &["string"]),
    (")", &[]),
    (";\n", &[]),
    ("// greet the user", &["comment"]),
    ("\n", &[]),
    ("function", &["keyword"]),
    (" ", &[]),
    ("greet", &["title.function"]),
    ("(", &[]),
    ("name", &["params"]),
    (")", &[]),
    (" ", &[]),
    ("{\n  ", &[]),
    ("let", &["keyword"]),
    (" n ", &[]),
    ("= ", &[]),
    ("42", &["number"]),
    (";\n  ", &[]),
    ("return", &["keyword"]),
    (" ", &[]),
    ("`Hello, ", &["string"]),
    ("${name}", &["string", "subst"]),
    ("!`", &["string"]),
    (" ", &[]),
    ("+ ", &[]),
    ("n", &[]),
    (";\n", &[]),
    ("}", &[]),
];

fn tree(tokens: &Tokens) -> &Node {
    match tokens {
        Tokens::Tree(node) => node,
        Tokens::Plain { reason, .. } => panic!("plain: {reason:?}"),
    }
}

fn leaves(tokens: &Tokens) -> Vec<(&str, Vec<&str>)> {
    tree(tokens).leaves()
}

fn expected(
    leaves: &[(&'static str, &'static [&'static str])],
) -> Vec<(&'static str, Vec<&'static str>)> {
    leaves
        .iter()
        .map(|(text, path)| (*text, path.to_vec()))
        .collect()
}

/// The grammars of the bound tests, with every vendored one.
fn scripts(name: &str) -> Option<&'static str> {
    match name {
        // Backtracks without end on a run of a's that no b ends.
        "runaway" => Some("export default () => ({ contains: [{ scope: 'string', begin: /(a+)+b/ }] });"),
        // Keeps one backtracking state for each a it passes.
        "deep" => Some("export default () => ({ contains: [{ scope: 'string', begin: /(?:a|b)*c/ }] });"),
        // A definition that never returns.
        "spinning" => Some("export default () => { for (;;) {} };"),
        // A definition that keeps every array it makes.
        "hoarding" => Some(
            "export default () => { const kept = []; for (;;) kept.push(new Array(4096).fill(1)); };",
        ),
        // A definition that calls itself without end.
        "recursing" => Some("export default () => { const deeper = (n) => deeper(n + 1) + 1; return deeper(0); };"),
        // A grammar whose match throws.
        "throwing" => Some(
            "export default () => ({ contains: [{ begin: /x/, 'on:begin': () => { throw new Error('thrown on purpose'); } }] });",
        ),
        name => grammars::script(name),
    }
}

/// Runs `test` on a thread of its own and fails it once 60 seconds pass, so a bound that does not
/// hold fails its test instead of stopping the run.
fn with_harness_timeout(test: impl FnOnce() + Send + 'static) {
    let (done, finished) = mpsc::channel();
    let worker = thread::spawn(move || {
        test();
        done.send(()).unwrap();
    });
    match finished.recv_timeout(Duration::from_secs(60)) {
        Ok(()) => worker.join().unwrap(),
        Err(RecvTimeoutError::Disconnected) => {
            if let Err(panic) = worker.join() {
                std::panic::resume_unwind(panic);
            }
        }
        Err(RecvTimeoutError::Timeout) => panic!("the call did not return within 60 seconds"),
    }
}

/// Runs `test` on a thread with the stack of the shell's thread, the main thread's 1 MiB.
fn on_the_main_threads_stack(test: impl FnOnce() + Send + 'static) {
    let main = thread::Builder::new().stack_size(1 << 20);
    if let Err(panic) = main.spawn(test).unwrap().join() {
        std::panic::resume_unwind(panic);
    }
}

/// The processor time this thread has spent: how long a call of it takes on a machine that does
/// nothing else, whatever runs beside it.
#[cfg(windows)]
pub(in crate::adapters::input::tui) fn processor_time() -> Duration {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentThread() -> *mut c_void;
        fn GetThreadTimes(
            thread: *mut c_void,
            creation: *mut u64,
            exit: *mut u64,
            kernel: *mut u64,
            user: *mut u64,
        ) -> i32;
    }
    let (mut creation, mut exit, mut kernel, mut user) = (0, 0, 0, 0);
    // SAFETY: the pseudo handle names this thread, and a FILETIME is as large as each number.
    let read = unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    };
    assert_ne!(read, 0, "{}", std::io::Error::last_os_error());
    // In units of 100 ns.
    Duration::from_nanos((kernel + user) * 100)
}

/// The processor time this thread has spent.
#[cfg(unix)]
pub(in crate::adapters::input::tui) fn processor_time() -> Duration {
    let mut spent = std::mem::MaybeUninit::<libc::timespec>::uninit();
    // SAFETY: `spent` is valid for one structure, which the call fills when it succeeds.
    let spent = unsafe {
        let read = libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, spent.as_mut_ptr());
        assert_eq!(read, 0, "{}", std::io::Error::last_os_error());
        spent.assume_init()
    };
    Duration::new(spent.tv_sec as u64, spent.tv_nsec as u32)
}

/// `call`'s answer, which the shell's time bound lets it give: it spent less of the processor.
pub(in super::super) fn in_time<T>(call: impl FnOnce() -> T) -> (T, Duration) {
    let start = processor_time();
    let answer = call();
    let took = processor_time() - start;
    assert!(took < BOUNDS.time, "a call of {took:?}");
    (answer, took)
}

/// `tokenizer`'s call with `bounds` instead of its own, and the processor time it spent.
fn bounded(
    tokenizer: &mut Tokenizer,
    bounds: Bounds,
    text: &str,
    canonical: &str,
    registrations: &[&str],
) -> (Tokens, Duration) {
    let own = std::mem::replace(&mut tokenizer.bounds, bounds);
    let start = processor_time();
    let tokens = tokenizer.tokenize(text, canonical, registrations);
    let took = processor_time() - start;
    tokenizer.bounds = own;
    (tokens, took)
}

fn exhausted(text: &str, bound: Bound) -> Tokens {
    Tokens::Plain {
        text: text.to_owned(),
        reason: Reason::Exhausted(bound),
    }
}

/// After a bound, the shell's next Rust call starts a new engine and gets its tree.
fn next_rust_call_succeeds(tokenizer: &mut Tokenizer, starts: usize) {
    let rust = block("rust");
    let tokens = tokenizer.tokenize(&rust, "rust", &["rust"]);
    assert_eq!(leaves(&tokens), expected(&RUST_LEAVES));
    assert_eq!(tokenizer.starts, starts);
}

/// Nothing starts with the tokenizer; the first Rust call starts one engine and loads the core
/// and the Rust grammar; a repeat starts and loads nothing and gives the same tree.
#[test]
fn a_first_rust_call_starts_one_engine_and_a_repeat_none() {
    let mut tokenizer = Tokenizer::new(OWN, grammars::script);
    assert_eq!(tokenizer.starts, 0);
    assert!(tokenizer.loads.is_empty());
    let rust = block("rust");

    let start = Instant::now();
    let first = tokenizer.tokenize(&rust, "rust", &["rust"]);
    let first_took = start.elapsed();
    assert_eq!(leaves(&first), expected(&RUST_LEAVES));
    assert_eq!(tokenizer.starts, 1);
    assert_eq!(tokenizer.loads, ["core", "rust"]);

    let start = Instant::now();
    let again = tokenizer.tokenize(&rust, "rust", &["rust"]);
    let again_took = start.elapsed();
    assert_eq!(again, first);
    assert_eq!(tokenizer.starts, 1);
    assert_eq!(tokenizer.loads, ["core", "rust"]);
    eprintln!("first Rust call {first_took:?}, repeated {again_took:?}");
}

/// The tree keeps the core's nodes and its leaves unmerged: in JavaScript the template string is
/// one node holding its text, a `subst` node and more text, and the leaves give back the text.
#[test]
fn the_tree_keeps_its_nodes_and_unmerged_leaves() {
    let mut tokenizer = Tokenizer::new(OWN, grammars::script);
    let javascript = block("javascript");
    let tokens = tokenizer.tokenize(&javascript, "javascript", &["javascript"]);
    assert_eq!(leaves(&tokens), expected(&JAVASCRIPT_LEAVES));
    let root = tree(&tokens);
    assert_eq!(root.scope, None);
    let template = root
        .children
        .iter()
        .find_map(|child| match child {
            Child::Node(node)
                if node.scope.as_deref() == Some("string") && node.children.len() > 1 =>
            {
                Some(node)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(
        template.children,
        [
            Child::Text("`Hello, ".into()),
            Child::Node(Node {
                scope: Some("subst".into()),
                children: vec![Child::Text("${name}".into())],
            }),
            Child::Text("!`".into()),
        ]
    );
    let text: String = root.leaves().into_iter().map(|(text, _)| text).collect();
    assert_eq!(text, javascript);
}

/// Text that reads as a script goes to `highlight` as a value: it comes back whole in the leaves,
/// and nothing of it runs, so a value the engine holds stays as it was.
#[test]
fn script_like_text_is_matched_and_never_run() {
    let mut tokenizer = Tokenizer::new(OWN, grammars::script);
    assert_eq!(
        tokenizer.evaluate("globalThis.sentinel = 'untouched'"),
        "untouched"
    );
    let text = "globalThis.sentinel = 'changed';\n\
                `${globalThis.sentinel = 'templated'}`;\n\
                throw new Error('ran');\n\
                </script><script>globalThis.sentinel = 'tagged'</script>\n";
    let tokens = tokenizer.tokenize(text, "javascript", &["javascript"]);
    let back: String = leaves(&tokens).into_iter().map(|(text, _)| text).collect();
    assert_eq!(back, text);
    assert_eq!(tokenizer.evaluate("globalThis.sentinel"), "untouched");
}

/// The names ECMAScript gives the global object (ECMA-262 2025 section 19 and Annex B, and
/// ECMA-402's `Intl`).
const ECMASCRIPT_GLOBALS: [&str; 65] = [
    "AggregateError",
    "Array",
    "ArrayBuffer",
    "AsyncDisposableStack",
    "Atomics",
    "BigInt",
    "BigInt64Array",
    "BigUint64Array",
    "Boolean",
    "DataView",
    "Date",
    "DisposableStack",
    "Error",
    "EvalError",
    "FinalizationRegistry",
    "Float16Array",
    "Float32Array",
    "Float64Array",
    "Function",
    "Infinity",
    "Int16Array",
    "Int32Array",
    "Int8Array",
    "Intl",
    "Iterator",
    "JSON",
    "Map",
    "Math",
    "NaN",
    "Number",
    "Object",
    "Promise",
    "Proxy",
    "RangeError",
    "ReferenceError",
    "Reflect",
    "RegExp",
    "Set",
    "SharedArrayBuffer",
    "String",
    "SuppressedError",
    "Symbol",
    "SyntaxError",
    "TypeError",
    "URIError",
    "Uint16Array",
    "Uint32Array",
    "Uint8Array",
    "Uint8ClampedArray",
    "WeakMap",
    "WeakRef",
    "WeakSet",
    "decodeURI",
    "decodeURIComponent",
    "encodeURI",
    "encodeURIComponent",
    "escape",
    "eval",
    "globalThis",
    "isFinite",
    "isNaN",
    "parseFloat",
    "parseInt",
    "undefined",
    "unescape",
];

/// What else the engine's global object has: the wrapper's `console`, and QuickJS's own
/// `InternalError` (the class of its "out of memory" and "interrupted" errors) and
/// `queueMicrotask` (which queues a job in the engine's own queue). None reaches the host.
const ENGINE_GLOBALS: [&str; 3] = ["console", "InternalError", "queueMicrotask"];

/// The scripts reach no file, process or network: every global the engine has is ECMAScript's
/// or one of [`ENGINE_GLOBALS`], and a module cannot import anything.
#[test]
fn the_engine_has_no_host_bindings() {
    let mut tokenizer = Tokenizer::new(OWN, grammars::script);
    let names = tokenizer.evaluate("Object.getOwnPropertyNames(globalThis).join(' ')");
    let names: Vec<&str> = names.split(' ').collect();
    assert!(names.contains(&"RegExp"), "{names:?}");
    let foreign: Vec<&&str> = names
        .iter()
        .filter(|name| !ECMASCRIPT_GLOBALS.contains(name) && !ENGINE_GLOBALS.contains(name))
        .collect();
    assert!(foreign.is_empty(), "{foreign:?}");
    assert_eq!(
        tokenizer.evaluate("[console.log('x'), console.error('x')].join()"),
        ","
    );
    for import in [
        "import * as std from 'std';",
        "import * as os from 'os';",
        "import './rust.min.js';",
    ] {
        let thrown = tokenizer.evaluate_module(import).unwrap();
        assert!(
            thrown.contains("could not load module"),
            "{import}: {thrown}"
        );
    }
}

/// A grammar Ryuzi does not carry, such as `1c`, which ADR 0085 leaves out, returns the text
/// plain with an error and starts no engine.
#[test]
fn a_grammar_ryuzi_does_not_carry_is_an_error_before_any_engine() {
    let mut tokenizer = Tokenizer::new(OWN, grammars::script);
    let tokens = tokenizer.tokenize("Сообщить(1);\n", "1c", &["1c"]);
    assert!(
        matches!(&tokens, Tokens::Plain { text, reason: Reason::Error(_) } if text == "Сообщить(1);\n"),
        "{tokens:?}"
    );
    assert_eq!(tokenizer.starts, 0);
}

/// The core registers Ryuzi's Cedar grammar as each engine starts (chunk-zy0nrb0r.js `xe.core`):
/// a Cedar call loads nothing after the core, and once a bound ends the engine, the next engine
/// has Cedar again.
#[test]
fn each_engine_starts_with_cedar() {
    let mut tokenizer = Tokenizer::new(OWN, grammars::script);
    let first = tokenizer.tokenize("permit", "cedar", &["cedar"]);
    assert_eq!(leaves(&first), [("permit", vec!["keyword"])]);
    assert_eq!(tokenizer.loads, ["core"]);
    let expired = Bounds {
        time: Duration::ZERO,
        ..BOUNDS
    };
    let (tokens, _) = bounded(&mut tokenizer, expired, "permit", "cedar", &["cedar"]);
    assert_eq!(tokens, exhausted("permit", Bound::Time));
    assert_eq!(tokenizer.tokenize("permit", "cedar", &["cedar"]), first);
    assert_eq!(tokenizer.starts, 2);
    assert_eq!(tokenizer.loads, ["core", "core"]);
}

/// A warm call can finish between interrupt checks. Its deadline still applies.
#[test]
fn a_short_call_cannot_return_a_tree_after_its_deadline() {
    with_harness_timeout(|| {
        let mut tokenizer = Tokenizer::new(OWN, grammars::script);
        let warm = tokenizer.tokenize("x", "plaintext", &["plaintext"]);
        assert_eq!(leaves(&warm), [("x", vec![])]);
        let expired = Bounds {
            time: Duration::ZERO,
            ..BOUNDS
        };
        let (tokens, _) = bounded(&mut tokenizer, expired, "x", "plaintext", &[]);
        assert_eq!(tokens, exhausted("x", Bound::Time));
        next_rust_call_succeeds(&mut tokenizer, 2);
    });
}

/// A pattern that backtracks without end is stopped by the time bound while it matches: the text
/// comes back plain at once, the same text takes less than the bound in another grammar,
/// and the next Rust call starts a new engine and succeeds.
#[test]
fn a_runaway_pattern_runs_out_of_time_while_matching() {
    with_harness_timeout(|| {
        let mut tokenizer = Tokenizer::new(OWN, scripts);
        let warm = tokenizer.tokenize("ab", "runaway", &["runaway", "plaintext"]);
        assert_eq!(leaves(&warm), [("ab", vec!["string"])]);
        let short = Bounds {
            time: Duration::from_millis(100),
            ..BOUNDS
        };
        let text = "a".repeat(40);
        let (control, took) = bounded(&mut tokenizer, OWN, &text, "plaintext", &[]);
        assert_eq!(leaves(&control), [(text.as_str(), vec![])]);
        assert!(took < short.time, "{took:?}");

        let (tokens, took) = bounded(&mut tokenizer, short, &text, "runaway", &[]);
        assert_eq!(tokens, exhausted(&text, Bound::Time));
        assert!(took < Duration::from_secs(5), "{took:?}");
        next_rust_call_succeeds(&mut tokenizer, 2);
    });
}

/// A definition that never returns is stopped by the time bound while its grammar loads.
#[test]
fn a_definition_that_never_returns_runs_out_of_time_while_loading() {
    with_harness_timeout(|| {
        let mut tokenizer = Tokenizer::new(OWN, scripts);
        next_rust_call_succeeds(&mut tokenizer, 1);
        let short = Bounds {
            time: Duration::from_millis(100),
            ..BOUNDS
        };
        let (tokens, took) = bounded(&mut tokenizer, short, "x\n", "spinning", &["spinning"]);
        assert_eq!(tokens, exhausted("x\n", Bound::Time));
        assert!(took < Duration::from_secs(5), "{took:?}");
        assert_eq!(tokenizer.loads, ["core", "rust"]);
        next_rust_call_succeeds(&mut tokenizer, 2);
    });
}

/// A pattern whose backtracking keeps a state for each character it passes is stopped by the
/// memory bound while it matches, though the same text fits the same bound in another grammar.
#[test]
fn a_pattern_that_fills_memory_runs_out_while_matching() {
    with_harness_timeout(|| {
        let mut tokenizer = Tokenizer::new(OWN, scripts);
        let warm = tokenizer.tokenize("ac", "deep", &["deep", "plaintext"]);
        assert_eq!(leaves(&warm), [("ac", vec!["string"])]);
        let small = Bounds {
            time: Duration::from_secs(20),
            memory: 4 << 20,
        };
        let text = "a".repeat(200_000);
        let (control, _) = bounded(&mut tokenizer, small, &text, "plaintext", &[]);
        assert_eq!(leaves(&control), [(text.as_str(), vec![])]);

        let (tokens, took) = bounded(&mut tokenizer, small, &text, "deep", &[]);
        assert_eq!(tokens, exhausted(&text, Bound::Memory));
        assert!(took < Duration::from_secs(5), "{took:?}");
        next_rust_call_succeeds(&mut tokenizer, 2);
    });
}

/// A definition that keeps what it allocates is stopped by the memory bound while its grammar
/// loads.
#[test]
fn a_definition_that_fills_memory_runs_out_while_loading() {
    with_harness_timeout(|| {
        let mut tokenizer = Tokenizer::new(OWN, scripts);
        next_rust_call_succeeds(&mut tokenizer, 1);
        let small = Bounds {
            time: Duration::from_secs(20),
            memory: 4 << 20,
        };
        let (tokens, took) = bounded(&mut tokenizer, small, "x\n", "hoarding", &["hoarding"]);
        assert_eq!(tokens, exhausted("x\n", Bound::Memory));
        assert!(took < Duration::from_secs(5), "{took:?}");
        next_rust_call_succeeds(&mut tokenizer, 2);
    });
}

/// A script that throws returns the text plain with its error; the engine stays, so the next
/// Rust call starts nothing.
#[test]
fn an_exception_returns_the_text_plain_and_keeps_the_engine() {
    with_harness_timeout(|| {
        let mut tokenizer = Tokenizer::new(OWN, scripts);
        next_rust_call_succeeds(&mut tokenizer, 1);
        let tokens = tokenizer.tokenize("a x b\n", "throwing", &["throwing"]);
        assert!(
            matches!(&tokens, Tokens::Plain { text, reason: Reason::Error(message) }
                if text == "a x b\n" && message.contains("thrown on purpose")),
            "{tokens:?}"
        );
        next_rust_call_succeeds(&mut tokenizer, 1);
    });
}

/// A script that recurses without end throws QuickJS's `RangeError` at [`STACK`], on a stack of
/// the shell's thread's size, instead of overflowing it; its text comes back plain and the next
/// Rust call succeeds.
#[test]
fn a_runaway_recursion_throws_before_the_shells_stack_ends() {
    on_the_main_threads_stack(|| {
        let mut tokenizer = Tokenizer::new(OWN, scripts);
        next_rust_call_succeeds(&mut tokenizer, 1);
        let tokens = tokenizer.tokenize("x\n", "recursing", &["recursing"]);
        assert!(
            matches!(&tokens, Tokens::Plain { text, reason: Reason::Error(message) }
                if text == "x\n" && message.contains("Maximum call stack size exceeded")),
            "{tokens:?}"
        );
        next_rust_call_succeeds(&mut tokenizer, 1);
    });
}

/// The longest text the reference highlights, in UTF-16 code units: the default grammar ceiling
/// of its Registry `x` and `h` (research/highlighting-engine.md, "Limits").
const LONGEST: usize = 50_000;

/// The ordinary work fits the shell's bounds, on a stack of the shell's thread's size: every
/// grammar Ryuzi carries, loaded one after another into one engine and given its own name and a
/// line end (measurements section 3), and every block of case (f), each in a new engine that
/// starts and loads the block's grammars in the same call, then the block repeated to nearly
/// [`LONGEST`] units. The time is the thread's own ([`processor_time`]). Only `lsl` fails, with the error QuickJS gives on its first use (ADR 0085).
#[test]
fn every_grammar_and_every_case_f_block_fits_the_bounds() {
    on_the_main_threads_stack(|| {
        let mut tokenizer = Tokenizer::new(OWN, grammars::script);
        let mut slowest = (Duration::ZERO, "");
        for (name, _) in grammars::GRAMMARS {
            let text = format!("{name}\n");
            let (tokens, took) = in_time(|| tokenizer.tokenize(&text, name, &[name]));
            slowest = slowest.max((took, name));
            match tokens {
                Tokens::Plain {
                    reason: Reason::Error(message),
                    ..
                } if *name == "lsl" => assert!(message.contains("too many captures"), "{message}"),
                Tokens::Tree(node) => {
                    let back: String = node.leaves().into_iter().map(|(text, _)| text).collect();
                    assert_eq!(back, text, "{name}");
                }
                plain => panic!("{name}: {plain:?}"),
            }
        }
        assert_eq!(tokenizer.starts, 1);
        eprintln!(
            "every grammar: slowest call {slowest:?}, {} bytes held after the last",
            tokenizer.meter.used.get()
        );

        let blocks: [(&str, &str, &[&str]); 12] = [
            ("rust", "rust", &["rust"]),
            (
                "typescript",
                "typescript",
                &[
                    "css",
                    "graphql",
                    "xml",
                    "handlebars",
                    "javascript",
                    "typescript",
                ],
            ),
            (
                "javascript",
                "javascript",
                &["css", "graphql", "xml", "handlebars", "javascript"],
            ),
            ("python", "python", &["python"]),
            ("json", "json", &["json"]),
            ("bash", "bash", &["bash"]),
            ("markdown", "markdown", &["xml", "markdown"]),
            ("yaml", "yaml", &["ruby", "yaml"]),
            ("toml", "ini", &["ini"]),
            ("html", "xml", &["css", "handlebars", "javascript", "xml"]),
            ("css", "css", &["css"]),
            ("go", "go", &["go"]),
        ];
        for (language, canonical, registrations) in blocks {
            let mut fresh = Tokenizer::new(OWN, grammars::script);
            let code = block(language);
            let (tokens, took) = in_time(|| fresh.tokenize(&code, canonical, registrations));
            let back: String = leaves(&tokens).into_iter().map(|(text, _)| text).collect();
            assert_eq!(back, code, "{language}");
            eprintln!(
                "first call for {language}: {took:?}, {} bytes held after it",
                fresh.meter.used.get()
            );

            // The block's lines repeated to the longest text the reference highlights.
            let mut long = String::new();
            while long.encode_utf16().count() + code.len() < LONGEST {
                long.push_str(&code);
                long.push('\n');
            }
            let before = fresh.meter.used.get();
            let (tokens, took) = in_time(|| fresh.tokenize(&long, canonical, registrations));
            let back: String = leaves(&tokens).into_iter().map(|(text, _)| text).collect();
            assert_eq!(back, long, "{language}");
            eprintln!(
                "{} units of {language}: {took:?}, {} bytes added at most",
                long.encode_utf16().count(),
                fresh.meter.peak.get() - before
            );
        }
    });
}
