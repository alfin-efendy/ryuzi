//! The highlighter's engine in the shell's Session (R4, ADR 0084): a Session that shows no code
//! starts none; the shell's thread starts it on its first request and keeps it.
use super::super::highlight::runtime::{self, Reason, Tokens};
use super::*;

/// The Rust block of fixtures/terminal/custom-themes-and-highlighting-120x40.json, case (f).
const RUST: &str = "use std::fmt;\n// greet the user\nfn greet(name: &str) -> String {\n    let n: u32 = 42;\n    format!(\"Hello, {}! {}\", name, n)\n}";

/// A Session whose reply has no code draws it and starts no engine. The first Rust request
/// starts one and loads the core and the Rust grammar; a repeat loads nothing. A request that
/// fails, `lsl` with QuickJS's "too many captures" (ADR 0084), gives its text back plain and
/// keeps the engine, so the next Rust request starts nothing either.
#[test]
fn a_session_without_code_starts_no_engine_and_the_first_rust_request_starts_one() {
    let mut boot = Boot::default();
    let mut shell = answering(&mut boot, &["Nothing to highlight here."]);
    shell.prompt("Say something.");
    assert!(
        shell
            .screen()
            .contains(&"● Nothing to highlight here.".to_owned()),
        "{:#?}",
        shell.screen()
    );
    assert_eq!(runtime::starts(), 0);
    assert!(runtime::loads().is_empty());

    let first = runtime::tokenize(RUST, "rust", &["rust"]);
    let Tokens::Tree(tree) = &first else {
        panic!("{first:?}");
    };
    let leaves = tree.leaves();
    assert!(leaves.contains(&("fn", vec!["keyword"])), "{leaves:?}");
    assert!(
        leaves.contains(&("greet", vec!["title.function"])),
        "{leaves:?}"
    );
    assert_eq!(
        leaves.iter().map(|(text, _)| *text).collect::<String>(),
        RUST
    );
    assert_eq!(runtime::starts(), 1);
    assert_eq!(runtime::loads(), ["core", "rust"]);

    assert_eq!(runtime::tokenize(RUST, "rust", &["rust"]), first);
    assert_eq!(runtime::starts(), 1);
    assert_eq!(runtime::loads(), ["core", "rust"]);

    let failed = runtime::tokenize("lsl\n", "lsl", &["lsl"]);
    assert!(
        matches!(&failed, Tokens::Plain { text, reason: Reason::Error(message) }
            if text == "lsl\n" && message.contains("too many captures")),
        "{failed:?}"
    );
    assert_eq!(runtime::tokenize(RUST, "rust", &["rust"]), first);
    assert_eq!(runtime::starts(), 1);
    assert_eq!(runtime::loads(), ["core", "rust", "lsl"]);
}
