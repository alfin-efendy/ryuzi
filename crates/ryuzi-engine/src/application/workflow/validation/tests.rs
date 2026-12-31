//! Validation and compilation of workflow scripts at their public functions, with the QuickJS
//! runner as the compile-only engine. No Provider and no comparator.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::*;
use crate::adapters::output::workflow::QuickJs;
use crate::application::workflow::{
    Answer, Host, HostFunction, Outcome, Runner, Script, Stop, SCRIPT_BYTES,
};

/// The `meta` statement of most tests: line 1, so a body starts on line 2.
const HEAD: &str = "export const meta = { name: 'n', description: 'd' };\n";

fn at(line: usize, column: usize) -> Position {
    Position { line, column }
}

/// Runs `job` on a thread of its own and fails when it takes longer than a minute: a check that
/// ran a looping body would never end.
fn within<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, done) = mpsc::channel();
    thread::spawn(move || {
        let _ = send.send(job());
    });
    done.recv_timeout(Duration::from_secs(60))
        .expect("the check did not end within a minute")
}

fn validated(script: &str, origin: Origin) -> Result<Validated, Failure> {
    let script = script.to_owned();
    within(move || validate(&script, origin, &QuickJs::default()))
}

/// `body` after [`HEAD`], validated as an inline script.
fn inline(body: &str) -> Result<Validated, Failure> {
    validated(&format!("{HEAD}{body}"), Origin::Inline)
}

fn meta(script: &str) -> Meta {
    read(script).unwrap_or_else(|failure| panic!("{script}: {failure}"))
}

/// The rule `script`'s meta breaks and where.
fn broken(script: &str) -> (Rule, Position) {
    match read(script) {
        Err(Failure::Meta { rule, at }) => (rule, at),
        other => panic!("{script}: expected a broken rule, got {other:?}"),
    }
}

/// The column, from 1, of `needle` in a one-line ASCII `body`.
fn column(body: &str, needle: &str) -> usize {
    body.find(needle).expect("the needle is in the body") + 1
}

fn named(name: &str, description: &str) -> Meta {
    Meta {
        name: name.into(),
        description: description.into(),
        title: None,
        when_to_use: None,
        phases: None,
    }
}

// AC1: the literal `meta` statement, its fields and the body after it.

#[test]
fn the_meta_literal_is_read_and_the_body_split_off() {
    let script = "// a workflow\n\
                  /* by the team */\n\
                  export const meta = {\n\
                  \x20 name: 'review',\n\
                  \x20 description: \"Review a change\",\n\
                  \x20 title: `Review`,\n\
                  \x20 whenToUse: 'when asked',\n\
                  \x20 phases: [{ title: 'Read', detail: 'the diff', model: 'small' }, { title: 'Judge' }],\n\
                  };\n\
                  \n\
                  const x = await agent('a');\n\
                  return x;\n";
    let validated = validated(script, Origin::Inline).unwrap();
    assert_eq!(
        validated.meta,
        Meta {
            name: "review".into(),
            description: "Review a change".into(),
            title: Some("Review".into()),
            when_to_use: Some("when asked".into()),
            phases: Some(vec![
                Phase {
                    title: "Read".into(),
                    detail: Some("the diff".into()),
                    model: Some("small".into()),
                },
                Phase {
                    title: "Judge".into(),
                    detail: None,
                    model: None,
                },
            ]),
        }
    );
    assert_eq!(validated.body, "const x = await agent('a');\nreturn x;\n");
    assert_eq!(validated.start, at(11, 1));
}

#[test]
fn comments_and_whitespace_may_stand_around_the_tokens() {
    let script =
        "\u{feff}  /* lead */ // line\n\texport  const\nmeta\t=\n { /* k */ name /* c */ : \
                  /* v */ 'n' , // after\n description:'d' /* end */ }   ;  // tail\nreturn 1;";
    let validated = validated(script, Origin::Inline).unwrap();
    assert_eq!(validated.meta, named("n", "d"));
    assert_eq!(validated.body, "// tail\nreturn 1;");
    assert_eq!(validated.start, at(5, 35));
}

#[test]
fn values_may_be_strings_numbers_booleans_null_arrays_and_objects() {
    let script = "export const meta = { name: 'n', description: 'd',
        numbers: [0, 1.5, .5, 5., -2, - /* c */ 3e-2, 1E+3, -0],
        others: [true, false, null, '', \"\", ``],
        nested: { deep: [[], {}, [{ a: [1, ] }, ], ], 'quoted key': 1, \"dq\": 2, $x: 3, _y: 4,
                  if: 5, get: 6, set: 7, async: 8, },
        trailing: 'comma', };";
    assert_eq!(meta(script), named("n", "d"));
}

#[test]
fn escaped_strings_are_unescaped() {
    let script = "export const meta = { name: 'n', description: \
                  'a\\'b\\\"c\\\\d\\n\\t\\r\\b\\f\\v\\0\\x41\\u0042\\u{1F600}\\uD83D\\uDE00\\q\\\nend\\\r\nok' };";
    assert_eq!(
        meta(script).description,
        "a'b\"c\\d\n\t\r\u{8}\u{c}\u{b}\u{0}AB\u{1F600}\u{1F600}qendok"
    );
}

#[test]
fn meta_keeps_the_text_on_either_side_of_a_lone_surrogate() {
    let script = r"export const meta = { name: 'n', description: 'a\uD800b\uDC00c' };";
    assert_eq!(meta(script), named("n", "a\u{fffd}b\u{fffd}c"));
}

#[test]
fn unfinished_meta_reports_the_end_of_the_input() {
    let script = "\u{feff}export const meta = {\r\n  name: 'n',\r\n  description: 'end";
    assert_eq!(broken(script), (Rule::Unfinished, at(3, 20)));
}

#[test]
fn plain_templates_are_text() {
    let script = "export const meta = { name: 'n', description: 'd', \
                  title: `line one\r\nline two\rthree $ {x} \\${y} $`};";
    assert_eq!(
        meta(script).title.as_deref(),
        Some("line one\nline two\nthree $ {x} ${y} $")
    );
}

#[test]
fn optional_fields_are_kept_only_in_their_forms() {
    let read = meta(
        "export const meta = { name: 'first', description: 'd', name: 'second',
           title: '', whenToUse: '',
           phases: [{ title: 'a', detail: 1, model: 'm' }, { detail: 'untitled' }, { title: 2 },
                    'text', null, ['x'], { title: 'b', detail: 'd', extra: true }] };",
    );
    assert_eq!(
        read,
        Meta {
            name: "second".into(),
            description: "d".into(),
            title: None,
            when_to_use: Some(String::new()),
            phases: Some(vec![
                Phase {
                    title: "a".into(),
                    detail: None,
                    model: Some("m".into()),
                },
                Phase {
                    title: "b".into(),
                    detail: Some("d".into()),
                    model: None,
                },
            ]),
        }
    );
    let others = [
        "title: 5, whenToUse: true, phases: []",
        "title: null, whenToUse: 1, phases: [{ title: 1 }]",
        "title: ['t'], whenToUse: {}, phases: 'Read'",
    ];
    for others in others {
        let read = meta(&format!(
            "export const meta = {{ name: 'n', description: 'd', {others} }};"
        ));
        assert_eq!(read, named("n", "d"), "{others}");
    }
}

#[test]
fn a_name_and_a_description_are_required() {
    let cases = [
        ("{ description: 'd' }", Rule::Name),
        ("{ name: '', description: 'd' }", Rule::Name),
        ("{ name: 1, description: 'd' }", Rule::Name),
        ("{ name: ['n'], description: 'd' }", Rule::Name),
        ("{}", Rule::Name),
        ("{ name: 'n' }", Rule::Description),
        ("{ name: 'n', description: `` }", Rule::Description),
        ("{ name: 'n', description: null }", Rule::Description),
    ];
    for (literal, rule) in cases {
        let script = format!("export const meta = {literal};");
        assert_eq!(broken(&script), (rule, at(1, 21)), "{literal}");
    }
}

#[test]
fn meta_must_come_first_as_one_literal_object() {
    let literal = "{ name: 'n', description: 'd' }";
    let first = [
        (
            format!("const x = 1;\nexport const meta = {literal};"),
            at(1, 1),
        ),
        ("export const meta = make();".into(), at(1, 1)),
        (
            format!("export const meta = Object.freeze({literal});"),
            at(1, 1),
        ),
        (format!("export let meta = {literal};"), at(1, 1)),
        (format!("export const meta: Meta = {literal};"), at(1, 1)),
        (format!("export /* c */ const meta = {literal};"), at(1, 1)),
        (format!("export const meta = /* c */ {literal};"), at(1, 1)),
        (format!("export const metadata = {literal};"), at(1, 1)),
        (
            format!("\n\n  import x from 'y';\nexport const meta = {literal};"),
            at(3, 3),
        ),
        (String::new(), at(1, 1)),
    ];
    for (script, place) in first {
        assert_eq!(broken(&script), (Rule::First, place), "{script}");
    }
    let continued = [
        (
            format!("export const meta = {literal}, other = 1;"),
            at(1, 52),
        ),
        (format!("export const meta = {literal}.name;"), at(1, 52)),
        (
            format!("export const meta = {literal} in other;"),
            at(1, 53),
        ),
        (
            format!("export const meta = {literal}\n(async () => {{}})();"),
            at(2, 1),
        ),
        (
            format!("export const meta = {literal}\n[1].map(f);"),
            at(2, 1),
        ),
        (
            format!("export const meta = {literal}\ninstanceof X;"),
            at(2, 1),
        ),
        (
            format!("export const meta = {literal}\n'use strict';"),
            at(2, 1),
        ),
    ];
    for (script, place) in continued {
        assert_eq!(broken(&script), (Rule::Continues, place), "{script}");
    }
    let ended = [
        (
            format!("export const meta = {literal}\nreturn 1;"),
            "return 1;",
        ),
        // Only semicolons and whitespace up to a line feed are dropped; a comment stays.
        (
            format!("export const meta = {literal} // done\nreturn 1;"),
            "// done\nreturn 1;",
        ),
        (
            format!("export const meta = {literal};;\n;return 1;"),
            ";return 1;",
        ),
        (format!("export const meta = {literal}"), ""),
    ];
    for (script, body) in ended {
        let validated = validated(&script, Origin::Inline).unwrap();
        assert_eq!(validated.body, body, "{script}");
    }
}

#[test]
fn values_that_are_not_literals_are_refused_with_their_rule_and_place() {
    // The value starts at column 55 of line 1.
    let cases = [
        ("make()", Rule::Call, 0),
        ("config.load()", Rule::Call, 0),
        ("(() => { while (true) {} })()", Rule::Value, 0),
        ("`a${b}`", Rule::Interpolation, 2),
        ("{ get y() { while (true) {} } }", Rule::Method, 2),
        ("{ m() {} }", Rule::Method, 2),
        ("{ 'next step' /* label */ () {} }", Rule::Method, 2),
        ("{ async m() {} }", Rule::Method, 2),
        ("{ *g() {} }", Rule::Method, 2),
        ("{ ...base }", Rule::Spread, 2),
        ("[...list]", Rule::Spread, 1),
        ("[1, , 2]", Rule::Hole, 4),
        ("[, 1]", Rule::Hole, 1),
        ("{ [key]: 1 }", Rule::Computed, 2),
        ("{ __proto__: null }", Rule::Reserved("__proto__".into()), 2),
        (
            "{ 'constructor': 1 }",
            Rule::Reserved("constructor".into()),
            2,
        ),
        ("{ prototype: 1 }", Rule::Reserved("prototype".into()), 2),
        ("{ 1: 'a' }", Rule::Key, 2),
        ("{ ñ: 1 }", Rule::Key, 2),
        ("{ y }", Rule::Value, 2),
        ("undefined", Rule::Value, 0),
        ("Infinity", Rule::Value, 0),
        ("0x10", Rule::Value, 0),
        ("1_000", Rule::Value, 0),
        ("+1", Rule::Value, 0),
        ("-'1'", Rule::Value, 0),
        ("(1)", Rule::Value, 0),
        ("/re/", Rule::Value, 0),
        ("function () {}", Rule::Value, 0),
        ("new Date(0)", Rule::Value, 0),
        ("'a' + 'b'", Rule::Unfinished, 4),
        ("[1, 2", Rule::Unfinished, 6),
        ("'abc", Rule::Unfinished, 7),
        ("'\\1'", Rule::Escape, 1),
        ("'\\08'", Rule::Escape, 1),
        ("'\\x4'", Rule::Escape, 1),
        ("'\\u12'", Rule::Escape, 1),
        ("'\\u{110000}'", Rule::Escape, 1),
    ];
    for (value, rule, offset) in cases {
        let script = format!(
            "export const meta = {{ name: 'n', description: 'd', x: {value} }};\nreturn 1;"
        );
        assert_eq!(broken(&script), (rule, at(1, 55 + offset)), "{value}");
    }
}

#[test]
fn a_deeply_nested_meta_is_read_without_exhausting_the_stack() {
    let depth = 200_000;
    let script = format!(
        "export const meta = {{ name: 'n', description: 'd', x: {}{} }};",
        "[".repeat(depth),
        "]".repeat(depth)
    );
    let read = within(move || read(&script));
    assert_eq!(read, Ok(named("n", "d")));
}

#[test]
fn discovery_reads_meta_without_running_or_checking_the_body() {
    for body in [
        "throw new Error('ran');",
        "while (true) {}",
        "const total: number = ;",
        "return Date.now();",
        "await import('x');",
    ] {
        let script = format!("{HEAD}{body}");
        let read = within(move || read(&script));
        assert_eq!(read, Ok(named("n", "d")), "{body}");
    }
    assert!(matches!(
        inline("const total: number = ;"),
        Err(Failure::Syntax { .. })
    ));
}

// AC2: the bounds and the compile-only check.

#[test]
fn an_inline_script_is_bounded_in_utf16_code_units() {
    let head = format!("{HEAD}//");
    let pad = SCRIPT_BYTES - head.len();
    let longest = format!("{head}{}", "é".repeat(pad));
    assert_eq!(longest.encode_utf16().count(), SCRIPT_BYTES);
    assert!(longest.len() > SCRIPT_BYTES, "two bytes for each é");
    assert_eq!(
        validated(&longest, Origin::Inline).map(|validated| validated.meta),
        Ok(named("n", "d"))
    );
    assert_eq!(
        read(&format!("{longest}é")),
        Err(Failure::TooLarge {
            units: SCRIPT_BYTES + 1
        })
    );
    // A character beyond the Basic Multilingual Plane counts two units.
    let astral = format!("{head}{}\u{1F600}", "é".repeat(pad - 1));
    assert_eq!(astral.chars().count(), SCRIPT_BYTES);
    assert_eq!(
        read(&astral),
        Err(Failure::TooLarge {
            units: SCRIPT_BYTES + 1
        })
    );
}

#[test]
fn a_script_file_is_bounded_in_bytes() {
    assert!(file_fits(SCRIPT_BYTES as u64));
    assert!(!file_fits(SCRIPT_BYTES as u64 + 1));
    let text = "é".repeat(SCRIPT_BYTES / 2 + 1);
    assert!(text.encode_utf16().count() < SCRIPT_BYTES);
    assert!(!file_fits(text.len() as u64));
}

/// The rule and the place of a body the engine does not compile.
fn syntax(body: &str) -> (String, Position) {
    match inline(body) {
        Err(Failure::Syntax {
            message,
            at: Some(at),
            ..
        }) => (message, at),
        other => panic!("{body}: expected a syntax error with a place, got {other:?}"),
    }
}

#[test]
fn malformed_syntax_and_typescript_are_refused_with_their_place() {
    let cases = [
        ("const total: number = 1;", at(2, 12)),
        (
            "function first<T>(items: T[]) { return items[0]; }",
            at(2, 15),
        ),
        ("const quoted = 'unclosed;\nreturn quoted;", at(2, 16)),
        ("if (ready {\n  return 1;\n}", at(2, 11)),
        ("return );", at(2, 8)),
        ("const a = 1;\nconst b: string = 'x';", at(3, 8)),
        ("const é: number = 1;", at(2, 8)),
        ("const s = '\u{1F600}'; let t: number;", at(2, 22)),
        // The engine ends a line at U+2028 too.
        ("const a = 1;\u{2028}let b = ;", at(3, 9)),
    ];
    for (body, place) in cases {
        let (message, found) = syntax(body);
        assert!(message.starts_with("SyntaxError: "), "{body}: {message}");
        assert_eq!(found, place, "{body}: {message}");
    }
}

#[test]
fn a_syntax_failure_says_the_rule_the_place_and_the_line() {
    let failure = inline("const total: number = 1;").unwrap_err();
    let Failure::Syntax { message, .. } = &failure else {
        panic!("expected a syntax error, got {failure:?}");
    };
    let text = failure.to_string();
    let expected_start = format!(
        "Invalid workflow script: line 2, column 12: {message}\n\n\
         const total: number = 1;\n           ^\n\n"
    );
    assert!(text.starts_with(&expected_start), "{text}");
    // The facts of the reference's hint (chunk-619fhr2y.js `V`): plain JavaScript only, with
    // TypeScript syntax and broken quoting or escaping as the common causes.
    let hint = &text[expected_start.len()..];
    for fact in [
        "plain JavaScript",
        "TypeScript",
        "type annotations",
        "interfaces",
        "generics",
    ] {
        assert!(hint.contains(fact), "{fact}: {hint}");
    }
    assert!(
        hint.contains("quotes") && hint.contains("escapes"),
        "{hint}"
    );
}

#[test]
fn a_long_line_is_shown_around_the_place() {
    let body = format!(
        "const {} = 1; let b: number; // {}",
        "a".repeat(100),
        "z".repeat(60)
    );
    let failure = inline(&body).unwrap_err();
    let text = failure.to_string();
    // The colon is the 118th character: the forty before it and the forty from it are shown.
    assert_eq!(body.find(':'), Some(117));
    let shown = &body[77..157];
    assert!(
        text.contains(&format!("\n\n{shown}\n{}^\n\n", " ".repeat(40))),
        "{text}"
    );
}

#[test]
fn top_level_await_and_return_are_kept() {
    let body = "const reply = await agent('x');\nif (!reply) return null;\nreturn reply;";
    assert_eq!(
        inline(body).map(|validated| validated.body),
        Ok(body.into())
    );
}

#[test]
fn validation_runs_nothing_of_the_body() {
    for body in [
        "throw new Error('ran');",
        "while (true) {}",
        "await new Promise(() => {});",
        "globalThis.called = agent('call');",
    ] {
        assert!(inline(body).is_ok(), "{body}");
    }
}

// AC3: the token scan.

#[test]
fn inline_clock_and_random_reads_are_refused_at_validation() {
    let one_line = [
        ("return Date.now();", "Date"),
        ("return Math.random();", "Math"),
        ("return new Date();", "new"),
        ("return new Date;", "new"),
        ("return new Date().getTime();", "new"),
        ("const d = new Date(/* none */);", "new"),
        ("const d = new (Date)();", "new"),
        ("const at = Date . now();", "Date"),
        ("const at = Date /* when */ .now();", "Date"),
        ("const at = Date?.now();", "Date"),
        ("const now = Date.now;", "Date"),
        ("const at = (Date).now();", "Date"),
        ("const at = D\\u0061te.now();", "D\\u0061te"),
        ("const at = Date.n\\u006fw();", "Date"),
        ("return `at ${Date.now()}`;", "Date"),
        (
            "return `outer ${`inner ${M\\u{61}th?.random()}`}`;",
            "M\\u{61}th",
        ),
        (
            "const pick = (list) => list[Math.floor(Math.random() * list.length)];",
            "Math.random",
        ),
        ("const rolls = [1, 2].map(() => Math.random());", "Math"),
    ];
    for (body, needle) in one_line {
        let failure = inline(body).unwrap_err();
        assert_eq!(
            failure,
            Failure::Nondeterministic {
                at: at(2, column(body, needle))
            },
            "{body}"
        );
        assert_eq!(failure.stage(), Stage::Validation);
    }
    let lines = [
        ("const at = Date\n  .now();", at(2, 12)),
        ("return Math /* pick\r\n */ ?.\n random();", at(2, 8)),
        // `/` after a name divides: `a / Date.now / g`.
        ("const a = 4, g = 2;\nconst x = a\n/Date.now/g;", at(4, 2)),
        ("<!-- an old comment\nreturn Date.now();", at(3, 8)),
    ];
    for (body, place) in lines {
        assert_eq!(
            inline(body).unwrap_err(),
            Failure::Nondeterministic { at: place },
            "{body}"
        );
    }
}

#[test]
fn stored_scripts_are_not_checked_for_clock_reads() {
    let script = format!("{HEAD}return Date.now() + Math.random();");
    assert!(validated(&script, Origin::Stored).is_ok());
}

#[test]
fn lookalikes_and_inert_text_are_not_clock_reads() {
    for body in [
        "return Date['now']();",
        "return Date();",
        "return new Date(0).toISOString();",
        "return new Date(...[0]).getTime();",
        "return new Date.UTC(2026, 0);",
        "return new Date`x`;",
        "const clock = { Date: { now: () => 1 } };\nreturn clock.Date.now();",
        "const myDate = { now: 1 };\nreturn myDate.now;",
        "const Dates = { now: 1 };\nreturn Dates.now;",
        "return [Date.nowish, Math.randomize, Date.UTC(2026, 0)];",
        "return globalThis.Math.random;",
        "return 'Date.now()' + \"Math.random()\" + 'new Date()';",
        "// Date.now()\n/* new Date() */\nreturn 1;",
        "return `Date.now() and new Date() and ${'Math.random()'}`;",
        "return `outer ${`inner Date.now() ${'Math.random()'}`}`;",
        "return /Date.now|Math.random|new Date()/.test('x');",
        "if (true) /Date.now/.test('x');\nreturn 1;",
        "class Clock { #now = 0; now() { return this.#now; } }\nreturn new Clock().now();",
        "const time = { Math: { random: 1 } };\nreturn time.Math?.random;",
    ] {
        assert!(inline(body).is_ok(), "{body}: {:?}", inline(body));
    }
}

/// A host that offers nothing.
struct Nothing;

impl Host for Nothing {
    fn functions(&self) -> Vec<HostFunction> {
        Vec::new()
    }

    fn call(&mut self, _: &str, _: Vec<serde_json::Value>, _: Answer) {}
}

#[test]
fn computed_reads_and_bare_date_calls_are_left_to_the_runtime_guards() {
    for body in [
        "return Date['now']();",
        "return Math['random']();",
        "return Date();",
        "return new Date(...[]);",
    ] {
        let validated = inline(body).unwrap();
        let script = Script {
            body: validated.body,
            args: None,
        };
        let outcome =
            within(move || QuickJs::default().run(&script, Box::new(Nothing), &Stop::default()));
        assert!(
            matches!(&outcome, Outcome::Threw { error, .. }
                if error.starts_with("Error: ") && error.contains("resumed")),
            "{body}: {outcome:?}"
        );
    }
}

/// How `body` fails to compile after it passed validation.
fn refused(body: &str) -> Failure {
    let validated = inline(body).unwrap_or_else(|failure| panic!("{body}: {failure}"));
    compile(&validated).expect_err(body)
}

#[test]
fn refused_constructs_pass_validation_and_fail_compilation() {
    let reserved = |name: &str| Construct::Reserved(name.into());
    let cases = [
        ("await import('./tool.js');", Construct::Import, "import"),
        (
            "const tool = await import ( './tool.js' );",
            Construct::Import,
            "import",
        ),
        (
            "const tool = await import /* load */ ('./tool.js');",
            Construct::Import,
            "import",
        ),
        (
            "return `${await import('x')}`;",
            Construct::Import,
            "import",
        ),
        (
            "await using handle = open();",
            Construct::AwaitUsing,
            "await",
        ),
        (
            "for (await using handle of handles) {}",
            Construct::AwaitUsing,
            "await",
        ),
        (
            "await /* now */ using handle = open();",
            Construct::AwaitUsing,
            "await",
        ),
        ("const __wRg$total = 1;", reserved("__wRg$total"), "__wRg$"),
        (
            "return config.__wRg$value;",
            reserved("__wRg$value"),
            "__wRg$",
        ),
        ("return { __wRg$key: 1 };", reserved("__wRg$key"), "__wRg$"),
        (
            "const \\u005f_wRg$escaped = 1;",
            reserved("__wRg$escaped"),
            "\\u005f",
        ),
        (
            "return `${__wRg$inside}`;",
            reserved("__wRg$inside"),
            "__wRg$",
        ),
        (
            "class Store { #__wRg$field = 1; }",
            reserved("__wRg$field"),
            "#__wRg$",
        ),
    ];
    for (body, construct, needle) in cases {
        let failure = refused(body);
        assert_eq!(
            failure,
            Failure::Refused {
                construct,
                at: at(2, column(body, needle))
            },
            "{body}"
        );
        assert_eq!(failure.stage(), Stage::Compilation);
    }
    // A place on a later line, and on the line the body starts on after the meta statement.
    assert_eq!(
        refused("const a = 1;\n  await import('x');"),
        Failure::Refused {
            construct: Construct::Import,
            at: at(3, 9)
        }
    );
    let script = "export const meta = { name: 'n', description: 'd' }; await import('x');";
    let validated = validated(script, Origin::Inline).unwrap();
    assert_eq!(
        compile(&validated),
        Err(Failure::Refused {
            construct: Construct::Import,
            at: at(1, 60)
        })
    );
}

#[test]
fn imports_and_reserved_names_are_checked_before_await_using() {
    // Ti visits imports and reserved names in its full walk before it checks declarations.
    for (statement, construct) in [
        ("import('helper');", Construct::Import),
        ("__wRg$item;", Construct::Reserved("__wRg$item".into())),
    ] {
        assert_eq!(
            refused(&format!("await using handle = open();\n{statement}")),
            Failure::Refused {
                construct,
                at: at(3, 1)
            }
        );
    }
}

#[test]
fn lookalikes_of_refused_constructs_compile() {
    for body in [
        "const loader = { import(path) { return path; } };\nreturn loader.import('x');",
        "class Loader { static import() { return 1; } }\nreturn Loader.import();",
        "return 'import(\"x\")' + `import('y')`;",
        "// await import('x')\n/* await using y = z; */\nreturn /import\\(/.test('import(');",
        "const using = 1;\nreturn await using;",
        "const using = [1];\nreturn await using[0];",
        "using handle = null;\nreturn 1;",
        "const __wRg = 1, x__wRg$ = 2;\nreturn __wRg + x__wRg$ + config['__wRg$key'];",
        "return '__wRg$' + `__wRg$` + /__wRg\\$/.source;",
    ] {
        let validated = inline(body).unwrap_or_else(|failure| panic!("{body}: {failure}"));
        assert_eq!(compile(&validated), Ok(()), "{body}");
    }
}

#[test]
fn a_with_statement_is_refused_at_validation() {
    for (body, place) in [
        ("with (Math) { return max(1, 2); }", at(2, 1)),
        ("with/* scope */(Math) {}", at(2, 1)),
        ("if (true) with (Math) {}", at(2, 11)),
    ] {
        let (message, found) = syntax(body);
        assert_eq!(found, place, "{body}: {message}");
        assert!(message.contains("with"), "{body}: {message}");
    }
    for body in [
        "return [1, 2].with(0, 3);",
        "const scope = { with() { return 1; } };\nreturn scope.with();",
        "return 'with (x)' + `with (y)`; // with (z)",
    ] {
        assert!(inline(body).is_ok(), "{body}");
    }
}

#[test]
fn validation_and_compilation_failures_are_kept_apart() {
    let body = "await import('x');\nreturn Date.now();";
    assert_eq!(
        inline(body),
        Err(Failure::Nondeterministic { at: at(3, 8) })
    );
    let stored = validated(&format!("{HEAD}{body}"), Origin::Stored).unwrap();
    let failure = compile(&stored).unwrap_err();
    assert_eq!(failure.stage(), Stage::Compilation);
    let validation = [
        Failure::TooLarge { units: 1 },
        Failure::Meta {
            rule: Rule::First,
            at: at(1, 1),
        },
        Failure::Syntax {
            message: String::new(),
            at: None,
            line: String::new(),
        },
        Failure::Nondeterministic { at: at(1, 1) },
    ];
    for failure in validation {
        assert_eq!(failure.stage(), Stage::Validation, "{failure:?}");
    }
}

#[test]
fn each_failure_says_its_facts_in_ryuzis_words() {
    let too_large = Failure::TooLarge {
        units: SCRIPT_BYTES + 1,
    }
    .to_string();
    assert!(
        too_large.starts_with(INVALID) && too_large.contains("524288"),
        "{too_large}"
    );
    let first = broken("const x = 1;\nexport const meta = {};").0;
    let text = Failure::Meta {
        rule: first,
        at: at(1, 1),
    }
    .to_string();
    assert!(
        text.starts_with("Invalid workflow script: line 1, column 1: "),
        "{text}"
    );
    assert!(
        text.contains("export const meta = {") && text.contains("comments"),
        "{text}"
    );
    let text = inline("return Math.random();").unwrap_err().to_string();
    assert!(
        text.starts_with("Workflow scripts must be deterministic: "),
        "{text}"
    );
    for fact in [
        "Date.now()",
        "Math.random()",
        "new Date()",
        "resumed",
        "args",
        "line 2, column 8",
    ] {
        assert!(text.contains(fact), "{fact}: {text}");
    }
    let text = refused("await import('x');").to_string();
    assert!(
        text.starts_with("SyntaxError: ") && text.contains("import()"),
        "{text}"
    );
    assert!(text.contains("line 2, column 7"), "{text}");
    let text = refused("const __wRg$a = 1;").to_string();
    assert!(
        text.contains("`__wRg$a`") && text.contains("reserved"),
        "{text}"
    );
    let text = refused("await using a = b;").to_string();
    assert!(text.contains("await using"), "{text}");
}

// AC4: what the reference refuses from its parser alone is left to the engine.

#[test]
fn the_reference_parser_refusals_pass_validation_and_compilation() {
    let parameters = |count: usize| {
        let names: Vec<String> = (0..count).map(|i| format!("p{i}")).collect();
        format!(
            "function f({}) {{ return arguments.length; }}\nreturn f.length;",
            names.join(", ")
        )
    };
    for body in [
        parameters(1000),
        parameters(1001),
        "const base = { set level(v) { this.seen = v; } };\n\
         const child = { __proto__: base, raise() { super.level = 3; return this.seen; } };\n\
         return child.raise();"
            .into(),
        "const a = 8, b = 2, g = 2;\nconst x = a\n/b/g;\nreturn x;".into(),
        "let n = 0;\nif (true) /b/g.test('b') && n++;\nreturn n;".into(),
    ] {
        let validated = inline(&body).unwrap_or_else(|failure| panic!("{failure}"));
        assert_eq!(compile(&validated), Ok(()));
    }
}

// The reader and the scan are total: any text within the bound ends with a value or a refusal,
// without a panic, a stack overflow or work that grows faster than the text.

/// Reads `text` as a script and scans it as a body, and checks that every offset they give is a
/// place in `text`.
fn read_and_scan(text: &str) {
    if let Ok(read) = meta::read(text) {
        assert!(text.is_char_boundary(read.body), "{text:?}");
    }
    let _ = read(text);
    let found = scan::scan(text);
    for at in found
        .clock
        .into_iter()
        .chain(found.refused.map(|(at, _)| at))
    {
        assert!(at < text.len() && text.is_char_boundary(at), "{text:?}");
        position(text, at);
    }
}

/// `unit` repeated to fill `bytes`, between `head` and `tail`.
fn filled(head: &str, unit: &str, tail: &str, bytes: usize) -> String {
    let count = (bytes - head.len() - tail.len()) / unit.len();
    format!("{head}{}{tail}", unit.repeat(count))
}

/// The time this thread has spent on the processor, which what runs beside it does not add to.
#[cfg(unix)]
fn spent() -> Duration {
    let mut spent = std::mem::MaybeUninit::<libc::timespec>::uninit();
    // SAFETY: `spent` is valid for one structure, which the call fills when it succeeds.
    let spent = unsafe {
        let read = libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, spent.as_mut_ptr());
        assert_eq!(read, 0, "{}", std::io::Error::last_os_error());
        spent.assume_init()
    };
    Duration::new(spent.tv_sec as u64, spent.tv_nsec as u32)
}

/// The time on the clock: what Windows tells of a thread's processor time comes in steps too long
/// for these texts.
#[cfg(not(unix))]
fn spent() -> Duration {
    static BEGAN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    BEGAN.get_or_init(std::time::Instant::now).elapsed()
}

/// Fails when `job` takes more than 24 times as long on a text near the bound as on one an eighth
/// as long: linear work takes about 8 times as long, quadratic work about 64 times. The larger
/// text gets three tries, since other work shares the machine.
fn grows_linearly(what: &str, make: impl Fn(usize) -> String, job: fn(&str)) {
    let time = |text: &str| {
        let start = spent();
        job(text);
        spent() - start
    };
    let small = make(SCRIPT_BYTES / 8);
    let small = (0..3).map(|_| time(&small)).min().expect("three runs");
    let bound = small * 24 + Duration::from_millis(50);
    let large = make(SCRIPT_BYTES - 64);
    let mut taken = Vec::new();
    for _ in 0..3 {
        taken.push(time(&large));
        if taken.last().is_some_and(|large| *large < bound) {
            return;
        }
    }
    panic!("{what}: {small:?} for an eighth of the bound, then {taken:?} near the bound");
}

const SAMPLE_SCRIPTS: [&str; 3] = [
    "/* a workflow */\nexport const meta = {\n  name: 'review', description: \"d\\u{1F600}\\x41\\n\",\n  \
     title: `T`, whenToUse: '', phases: [{ title: 'one', detail: 'é', model: null }, { x: [1, -2.5e+3, true] }],\n\
     // a comment\n  extra: { deep: [[{}], []] },\n};\nconst a = `x${`y${1}`}z`;\n\
     return /re[/]x/g.test(a) ? Date.now() : 1;\n",
    "export const meta = { name: 'n', description: 'd' }\nawait using handle = open();\n\
     const v = import('x') + new (Date)() + Math?.random() + #p + __wRg$name;\n<!-- old\n--> also old\n\
     return v / 2 / 1;",
    "export const meta = {'name':'n','description':'d','phases':[{'title':'t\\\r\n'}]};\r\n\
     if (a) /x/.test(b);\r\nlet s = 'it\\'s', t = \"\\u0041\";\r\n\
     label: for (;;) { break label; }\u{2028}x\u{2029}y\u{feff}",
];

#[test]
fn every_cut_of_a_sample_script_ends_with_a_value_or_a_refusal() {
    within(|| {
        for script in SAMPLE_SCRIPTS {
            for (at, _) in script.char_indices() {
                read_and_scan(&script[..at]);
                read_and_scan(&script[at..]);
            }
        }
    });
}

#[test]
fn deep_nesting_in_meta_ends_with_a_value_or_a_refusal() {
    let head = "export const meta = { name: 'n', description: 'd', x: ";
    let closed = |open: &str, close: &str| {
        let depth = (SCRIPT_BYTES - head.len() - 8) / (open.len() + close.len());
        format!("{head}{}0{} }};", open.repeat(depth), close.repeat(depth))
    };
    let unclosed = |unit: &str, tail: &str| filled(head, unit, tail, SCRIPT_BYTES);
    for (script, expected) in [
        (closed("{a:", "}"), Ok(named("n", "d"))),
        (closed("[{a:", "}]"), Ok(named("n", "d"))),
        (closed("[", "]"), Ok(named("n", "d"))),
        (unclosed("[", ""), Err(Rule::Unfinished)),
        (unclosed("{a:", ""), Err(Rule::Unfinished)),
        (unclosed("[{'a':", "x"), Err(Rule::Value)),
        (unclosed("[", "/* never closed"), Err(Rule::Value)),
        (unclosed("[", "'never closed"), Err(Rule::Unfinished)),
        (unclosed("[", "`never closed"), Err(Rule::Unfinished)),
        (unclosed("[", "[1,,"), Err(Rule::Hole)),
    ] {
        let shown = script[script.len() - 20..].to_owned();
        let read = within(move || {
            read(&script).map_err(|failure| match failure {
                Failure::Meta { rule, .. } => rule,
                other => panic!("{other:?}"),
            })
        });
        assert_eq!(read, expected, "{shown}");
    }
}

#[test]
fn deep_nesting_and_unclosed_tokens_in_a_body_end_the_scan() {
    for (head, unit, tail) in [
        ("const t = ", "`${", ""),
        ("const t = ", "`${", "Date.now()"),
        ("", "(", "Date).now"),
        ("", "[", ""),
        ("", "{", ""),
        ("", "}", ""),
        ("", ")", ""),
        ("x = ", "/", ""),
        ("/*", "*", ""),
        ("'", "a", ""),
        ("`", "a", ""),
        ("x = /", "[", ""),
        ("", "\\", ""),
        ("", "\\u{", ""),
        ("", "import(", ""),
        ("", "new (", "Date"),
        ("", "a.", ""),
        ("", "#", ""),
        ("", "\n-->", ""),
        ("", "1.", ""),
        ("", "é", ""),
    ] {
        let body = filled(head, unit, tail, SCRIPT_BYTES);
        within(move || read_and_scan(&body));
    }
}

/// A small generator of token soup, seeded so that a failure repeats.
struct Soup(u64);

impl Soup {
    /// The next number of an xorshift sequence.
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn text(&mut self) -> String {
        const PIECES: &[&str] = &[
            "{",
            "}",
            "[",
            "]",
            "(",
            ")",
            "'",
            "\"",
            "`",
            "${",
            "/",
            "*",
            "//",
            "/*",
            "*/",
            "\\",
            "\\u",
            "\\u{",
            "\\x",
            "\\0",
            "\\1",
            "0x",
            "1.5e+",
            "-",
            ".",
            "?.",
            "...",
            ",",
            ":",
            ";",
            "\n",
            "\r",
            "\r\n",
            " ",
            "é",
            "\u{1F600}",
            "\u{2028}",
            "\u{a0}",
            "import",
            "new",
            "Date",
            "Math",
            "now",
            "random",
            "await",
            "using",
            "__wRg$",
            "a",
            "get",
            "__proto__",
            "export const meta = ",
            "name: 'n'",
            "description: 'd'",
            "#",
            "<!--",
            "-->",
            "++",
            "--",
            "in",
            "return",
            "if",
            "1",
            "0",
            "f9}",
        ];
        let count = self.next() % 120;
        (0..count)
            .map(|_| PIECES[(self.next() % PIECES.len() as u64) as usize])
            .collect()
    }
}

#[test]
fn generated_token_soup_ends_with_a_value_or_a_refusal() {
    within(|| {
        let mut soup = Soup(0x5eed_f124);
        for _ in 0..3000 {
            let text = soup.text();
            read_and_scan(&text);
            read_and_scan(&format!("export const meta = {text}"));
            read_and_scan(&format!(
                "export const meta = {{ name: 'n', description: 'd', x: {text}"
            ));
        }
    });
}

#[test]
fn the_reader_takes_time_in_proportion_to_the_script() {
    let job = |text: &str| {
        let _ = read(text);
    };
    let head = "export const meta = { name: 'n', description: 'd', x: ";
    for (what, open, unit, tail) in [
        ("nested arrays", "", "[", ""),
        ("nested objects", "", "{a:", ""),
        ("a long list", "[", "1, ", "]}"),
        ("comments", "", "/**/ // c\n", "1}"),
        ("escapes in a string", "'", "\\u{41}\\x41\\n", "'}"),
        ("a member chain", "", "a.", ""),
    ] {
        let head = format!("{head}{open}");
        grows_linearly(what, |bytes| filled(&head, unit, tail, bytes), job);
    }
}

#[test]
fn the_scan_takes_time_in_proportion_to_the_body() {
    let job = |text: &str| {
        scan::scan(text);
    };
    for (what, unit) in [
        ("unclosed import calls", "import("),
        ("unfinished name escapes", "\\u{"),
        ("templates in templates", "`${"),
        ("groupings before Date", "((Date"),
        ("new with groupings", "new (("),
        ("divisions and expressions", "a / b /re/ "),
        ("strings and comments", "'s' /* c */ // c\n"),
        ("names", "a "),
    ] {
        grows_linearly(what, |bytes| filled("", unit, "", bytes), job);
    }
    for (what, close) in [
        ("nested import calls", ")"),
        ("nested import methods", "){"),
    ] {
        grows_linearly(
            what,
            |bytes| {
                let depth = bytes / ("import(".len() + close.len());
                format!("{}{}", "import(".repeat(depth), close.repeat(depth))
            },
            job,
        );
    }
}

/// workflow-panel-actions-120x40.json, wa-save-names and wa-save-odd: only the name of the meta
/// changes, to the slug of the name the person typed, or to that name itself where no letter or
/// digit of it is ASCII and a command can have it.
#[test]
fn a_script_saved_under_another_name_takes_it_in_its_meta() {
    let script = "export const meta = {\n  title: 'quick',\n  phases: [{ name: 'quick' }],\n  \
                  name: `quick`, // quick\n  description: 'quick',\n};\nreturn 'quick';\n";
    for (typed, name) in [
        ("quick", "`quick`"),
        ("My new_flow", "\"my-new-flow\""),
        ("\u{4e2d} \"x\"", "\"x\""),
        ("\u{4e2d}\u{6587}", "\"\u{4e2d}\u{6587}\""),
        ("\u{4e2d} \u{6587}", "\"workflow\""),
        ("\u{4e2d}@\u{6587}", "\"workflow\""),
        ("!!\"", "\"!!\\\"\""),
    ] {
        let expected = script.replace("name: `quick`", &format!("name: {name}"));
        let saved = renamed(script, typed);
        assert_eq!(saved, expected, "{typed}");
        read(&saved).unwrap();
    }
    // Of two names the last one counts.
    let twice = "export const meta = { name: 'a', name: 'b', description: 'd' };";
    assert_eq!(
        renamed(twice, "c"),
        "export const meta = { name: 'a', name: \"c\", description: 'd' };"
    );
}
