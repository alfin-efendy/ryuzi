//! Source-derived checks for Registry in chunk-zy0nrb0r.js (2.1.337).
use super::*;
use runtime::{Charged, Reason};

// Inspect the actual factories before highlight.js compiles their modes. Several replacements
// change backtracking without changing the matched string (notably Python and Markdown).
fn check(case: &str) {
    let engine = rquickjs::Runtime::new().unwrap();
    let context = rquickjs::Context::full(&engine).unwrap();
    context.with(|ctx| {
        use rquickjs::{CatchResultExt, Function};
        let core = runtime::module_default(&ctx, "core", grammars::CORE).unwrap();
        let test: Function = ctx
            .eval(concat!(
                "((adapt, work) => ",
                include_str!("checks.js"),
                ")(",
                include_str!("patterns.js"),
                ",",
                include_str!("work.js"),
                ")"
            ))
            .catch(&ctx)
            .unwrap();
        let grammar = grammars::script(case)
            .map(|script| runtime::module_default(&ctx, case, script).unwrap());
        test.call::<_, ()>((case, core, grammar))
            .catch(&ctx)
            .unwrap();
    });
}

mod substitutions_before_compilation {
    #[test]
    fn arduino() {
        super::check("arduino");
    }

    #[test]
    fn c() {
        super::check("c");
    }

    #[test]
    fn cpp() {
        super::check("cpp");
    }

    #[test]
    fn csharp() {
        super::check("csharp");
    }

    #[test]
    fn css() {
        super::check("css");
    }

    #[test]
    fn handlebars() {
        super::check("handlebars");
    }

    #[test]
    fn ini() {
        super::check("ini");
    }

    #[test]
    fn markdown() {
        super::check("markdown");
    }

    #[test]
    fn perl() {
        super::check("perl");
    }

    #[test]
    fn python() {
        super::check("python");
    }

    #[test]
    fn ruby() {
        super::check("ruby");
    }

    #[test]
    fn rust() {
        super::check("rust");
    }

    #[test]
    fn fields() {
        super::check("fields");
    }
}

#[test]
fn toml_uses_the_shorter_ini_key() {
    let key = "a.".repeat(17) + "b";
    let tokens = bounded(resolve("toml").unwrap(), &format!("{key} = 1")).tokens;
    let Tokens::Tree(tree) = tokens else {
        panic!("{tokens:?}")
    };
    assert!(
        tree.leaves().contains(&(&key[2..], vec!["attr"])),
        "{tree:?}"
    );
}

fn tree(name: &str, input: &str) -> usize {
    let (result, _) = runtime::tests::in_time(|| bounded(name, input));
    let Tokens::Tree(_) = result.tokens else {
        panic!("expected a tree for {name}")
    };
    result.spent
}

fn thrown(name: &str, input: &str, error: &str) -> usize {
    let result = bounded(name, input);
    assert!(
        matches!(result.tokens, Tokens::Plain {ref text, reason: Reason::Error(ref why)}
        if text == input && why.contains(error)),
        "{name}: expected {error}"
    );
    result.spent
}

#[test]
fn grammar_ceilings_count_utf16_units() {
    for (name, limit) in [
        ("http", 8000),
        ("nestedtext", 8000),
        ("asciidoc", 16000),
        ("gcode", 20000),
        ("sas", 20000),
        ("wren", 20000),
        ("plaintext", 50000),
    ] {
        let input = "a\n".repeat(limit / 2 - 1) + "😀";
        // Not in the shell's time bound: `nestedtext` takes about all of it in a debug build on a
        // slow computer, and this compares how the text is counted.
        let tokens = bounded(name, &input).tokens;
        assert!(matches!(tokens, Tokens::Tree(_)), "{name}: {tokens:?}");
        assert_eq!(thrown(name, &(input + "a"), "HighlightLimitError"), 0);
    }
}

/// Cedar is none of the charged grammars (Registry `E`): a run past 4,000 units costs it no work,
/// and its text is refused only past the default ceiling of 50,000 UTF-16 units.
#[test]
fn cedar_takes_the_default_ceiling_and_no_run_charge() {
    tree("cedar", &"a".repeat(4001));
    let input = "a\n".repeat(24_999) + "😀";
    tree("cedar", &input);
    assert_eq!(thrown("cedar", &(input + "a"), "HighlightLimitError"), 0);
}

#[test]
fn fast_path_and_reachable_grammars() {
    check("reach");
}

#[test]
fn edit_cost_counts_long_runs_and_the_final_newline() {
    assert_eq!(line_cost("rust", &"x".repeat(256)), 0);
    assert_eq!(line_cost("rust", &" ".repeat(256)), 257 * 257);
    assert_eq!(line_cost("rust", &("x".repeat(255) + "😀")), 257 * 257);
    assert_eq!(
        line_cost("rust", &(" ".repeat(257) + &"a".repeat(258))),
        257 * 257 + 258 * 258
    );
    assert_eq!(line_cost("plaintext", &"a".repeat(8000)), 0);
    assert_eq!(
        line_cost("markdown", &("~`<".to_string() + &"a".repeat(257))),
        260 * 3
    );
    for opener in ["<SCRIPT>", "<Style ", "<ſcript\t"] {
        let text = opener.to_owned() + &"a".repeat(256);
        assert_eq!(
            line_cost("markdown", &text),
            text.encode_utf16().count().pow(2)
        );
    }
    assert_eq!(
        line_cost("markdown", &("<stylex>".to_owned() + &"a".repeat(256))),
        264
    );
}

// Registry K is the string "[`~<", which X searches with `includes`: an opening bracket is a
// marker as well as a backtick, a tilde and `<`.
#[test]
fn markdown_counts_the_opening_bracket_as_a_marker() {
    let line = "[".to_owned() + &"a".repeat(256) + "~";
    assert_eq!(line_cost("markdown", &line), 258 * 2);
    // 8,000 units with 4,000 brackets cost 32,000,000.
    assert_eq!(
        thrown("markdown", &"[a".repeat(4000), "HighlightLimitError"),
        0
    );
}

#[test]
fn work_at_and_above_sixteen_million() {
    tree("rust", &"a".repeat(4000));
    assert_eq!(thrown("rust", &"a".repeat(4001), "HighlightLimitError"), 0);
    let line = "~a".repeat(2500) + &"a".repeat(1400);
    assert_eq!(line_cost("markdown", &line), 16_000_000);
    tree("markdown", &line);
    assert_eq!(thrown("markdown", &(line + "x"), "HighlightLimitError"), 0);
    tree("plaintext", &"a".repeat(4001));
}

#[test]
fn tree_allowance_caps_sublanguage_choices() {
    check("width");
}

/// xe.core registers Cedar when the core starts, so a guess among all loaded grammars, the body
/// of an http block, tries it: `permit` is Cedar's keyword. Loading Rust adds one more guess,
/// charged a tree (16), its text (6) and its finish (6), and one more choice to the allowance
/// (V), whose cap counts Cedar once among the loaded grammars: a body whose Rust guess nests
/// past 32 levels spends all of 4,096 + length × (24 + 3 × loaded).
#[test]
fn the_http_guess_tries_cedar_and_the_allowance_counts_it_once() {
    let request = "GET / HTTP/1.1\n\npermit";
    let guessed = |result: &Charged| {
        let Tokens::Tree(tree) = &result.tokens else {
            panic!("{:?}", result.tokens)
        };
        assert!(
            tree.leaves()
                .contains(&("permit", vec!["language:cedar", "keyword"])),
            "{tree:?}"
        );
        result.spent
    };
    let before = guessed(&bounded("http", request));
    tree("rust", "x");
    assert_eq!(guessed(&bounded("http", request)), before + 16 + 6 + 6);

    let deep = format!("GET / HTTP/1.1\n\n{}{}", "/*".repeat(33), "*/".repeat(33));
    let units = deep.len();
    // cedar, http and rust.
    assert_eq!(
        thrown("http", &deep, "HighlightBoundError"),
        4096 + units * (24 + 3 * 3)
    );
    tree("go", "x");
    assert_eq!(
        thrown("http", &deep, "HighlightBoundError"),
        4096 + units * (24 + 3 * 4)
    );
}

#[test]
fn tree_grafts_at_the_last_unit() {
    check("tree");
}

#[test]
fn tree_height_and_line_break_charges() {
    assert_eq!(tree("rust", "fn "), 16 + 2 * (1 + 3));
    let nested = |n| "/*".repeat(n) + &"*/".repeat(n);
    assert_eq!(tree("rust", &nested(32)), 16 + 2 * (32 + 128));
    assert_eq!(
        thrown("rust", &nested(33), "HighlightBoundError"),
        4096 + 132 * 24
    );
    let deep = "/*".repeat(32) + &"\n".repeat(10) + &"*/".repeat(32);
    assert_eq!(
        thrown("rust", &deep, "HighlightBoundError"),
        4096 + 138 * 24
    );
    assert_eq!(tree("rust", ""), 16);
}

/// `1c` is a grammar neither Ryuzi nor the reference carries (ADR 0085): the call is skipped.
#[test]
fn unavailable_grammar_and_script_exception_are_distinct() {
    assert!(
        matches!(bounded("1c","x").tokens, Tokens::Plain { text, reason: Reason::Skipped } if text=="x")
    );
    thrown("lsl", "lsl", "too many captures");
}
