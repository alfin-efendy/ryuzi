//! The runner's compile-only entry at the port, beside a run of the same bodies.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};

use crate::adapters::output::workflow::QuickJs;
use crate::application::workflow::{
    Answer, Bounds, Diagnostic, Host, HostFunction, Outcome, Refusal, Runner, Script, Stop, BOUNDS,
};

/// A host that offers nothing.
struct Nothing;

impl Host for Nothing {
    fn functions(&self) -> Vec<HostFunction> {
        Vec::new()
    }

    fn call(&mut self, _: &str, _: Vec<Value>, _: Answer) {}
}

fn runner() -> QuickJs {
    QuickJs::new(Bounds {
        memory: 32 << 20,
        ..BOUNDS
    })
}

/// Runs `job` on a thread of its own and fails when it takes longer than a minute: a check that
/// ran a looping body would never end.
fn within<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, done) = mpsc::channel();
    thread::spawn(move || {
        let _ = send.send(job());
    });
    done.recv_timeout(Duration::from_secs(60))
        .expect("the call did not end within a minute")
}

fn check(body: &str) -> Result<(), Diagnostic> {
    let body = body.to_owned();
    within(move || runner().check(&body))
}

fn run(body: &str) -> Outcome {
    let script = Script {
        body: body.into(),
        args: None,
    };
    within(move || runner().run(&script, Box::new(Nothing), &Stop::default()))
}

#[test]
fn a_body_is_compiled_without_running_it() {
    for body in [
        "throw new Error('ran');",
        "while (true) {}",
        "await new Promise(() => {});",
        "const reply = await agent('x');\nif (!reply) return null;\nreturn reply;",
    ] {
        assert_eq!(check(body), Ok(()), "{body}");
    }
}

#[test]
fn the_check_refuses_what_a_run_refuses_with_the_same_message() {
    let bodies = [
        "return 1;",
        "await 1;\nreturn 2;",
        "}, globalThis.escaped = 1, async () => {",
        "} globalThis.escaped = 1; async function next() {",
        "}); (async () => {",
        "import fs from 'fs';",
        "return );",
        "const total: number = 1;",
        "with (Math) {}",
    ];
    let mut refused = 0;
    for body in bodies {
        let checked = check(body).err().map(|diagnostic| diagnostic.message);
        let ran = match run(body) {
            Outcome::Refused(Refusal::Syntax(message)) => Some(message),
            _ => None,
        };
        assert_eq!(checked, ran, "{body}");
        refused += usize::from(checked.is_some());
    }
    assert_eq!(refused, 7);
}

#[test]
fn a_diagnostic_points_at_the_byte_of_the_body() {
    let cases = [
        ("let a = 1;\nlet b = ;", 19),
        ("let é = 1;\nlet b = ;", 20),
        ("let a = 1;\r\nlet b = ;", 20),
        ("const s = 'é'; let t = ;", 24),
        // Only the arrow function a run calls refuses this body.
        ("} globalThis.escaped = 1; async function next() {", 2),
    ];
    for (body, at) in cases {
        let diagnostic = check(body).expect_err(body);
        assert!(
            diagnostic.message.starts_with("SyntaxError: "),
            "{body}: {diagnostic:?}"
        );
        assert_eq!(diagnostic.at, Some(at), "{body}: {diagnostic:?}");
    }
}

#[test]
fn a_body_nested_past_the_stack_bound_is_refused_as_a_run_refuses_it() {
    let depth = 200_000;
    let body = format!("return {}{};", "[".repeat(depth), "]".repeat(depth));
    let checked = check(&body).expect_err("too deep to compile");
    assert_eq!(
        run(&body),
        Outcome::Refused(Refusal::Syntax(checked.message.clone()))
    );
}

// AC4: the reference refuses these when its parser reads the script; Ryuzi leaves them to
// QuickJS, which compiles and runs each.

#[test]
fn functions_of_more_than_a_thousand_parameters_compile_and_run() {
    for count in [1000, 1001] {
        let names: Vec<String> = (0..count).map(|i| format!("p{i}")).collect();
        let body = format!(
            "function f({}) {{ return arguments.length; }}\nreturn [f.length, f(...Array({count}).fill(0))];",
            names.join(", ")
        );
        assert_eq!(check(&body), Ok(()), "{count}");
        assert_eq!(run(&body), Outcome::Returned(Some(json!([count, count]))));
    }
}

#[test]
fn a_write_to_a_super_member_compiles_and_runs() {
    let body = "const base = { set level(v) { this.seen = v; } };\n\
                const child = { __proto__: base, raise() { super.level = 3; return this.seen; } };\n\
                return child.raise();";
    assert_eq!(check(body), Ok(()));
    assert_eq!(run(body), Outcome::Returned(Some(json!(3))));
}

#[test]
fn both_readings_of_a_slash_compile_and_run_as_the_engine_reads_them() {
    // After a name on the line before, `/` divides: (8 / 2) / 2.
    let division = "const a = 8, b = 2, g = 2;\nconst x = a\n/b/g;\nreturn x;";
    // After the parenthesis of an `if`, `/` starts a regular expression.
    let regex = "let n = 0;\nif (true) /b/g.test('b') && n++;\nreturn n;";
    for (body, value) in [(division, 2), (regex, 1)] {
        assert_eq!(check(body), Ok(()), "{body}");
        assert_eq!(run(body), Outcome::Returned(Some(json!(value))), "{body}");
    }
}
