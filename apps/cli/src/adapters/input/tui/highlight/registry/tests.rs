//! The registry at its boundary: every name of the reference's inventory, the grammars a first
//! request registers on the shell's thread, every grammar's first use, and the scope paths of case
//! (f) against the upstream walk committed beside this file.

use super::super::grammars;
use super::super::runtime::{self, Reason, Tokens};
use super::*;

/// The reference's grammars with the aliases each declares, as research/highlighting-engine.md
/// "The grammars" lists them: the 186 Ryuzi carries and the reference's own `cedar`. Two aliases
/// are declared twice, `ls` (lasso, livescript) and `ml` (ocaml, sml).
const INVENTORY: [(&str, &[&str]); 187] = [
    ("abnf", &[]),
    ("accesslog", &[]),
    ("actionscript", &["as"]),
    ("ada", &[]),
    ("angelscript", &["asc"]),
    ("apache", &["apacheconf"]),
    ("applescript", &["osascript"]),
    ("arcade", &[]),
    ("arduino", &["ino"]),
    ("armasm", &["arm"]),
    ("asciidoc", &["adoc"]),
    ("aspectj", &[]),
    ("autohotkey", &["ahk"]),
    ("autoit", &[]),
    ("avrasm", &[]),
    ("awk", &[]),
    ("axapta", &["x++"]),
    ("bash", &["sh", "zsh"]),
    ("basic", &[]),
    ("bnf", &[]),
    ("brainfuck", &["bf"]),
    ("c", &["h"]),
    ("cal", &[]),
    ("capnproto", &["capnp"]),
    ("ceylon", &[]),
    ("clean", &["icl", "dcl"]),
    ("clojure", &["clj", "edn"]),
    ("clojure-repl", &[]),
    ("cmake", &["cmake.in"]),
    ("coffeescript", &["coffee", "cson", "iced"]),
    ("coq", &[]),
    ("cos", &["cls"]),
    ("cpp", &["cc", "c++", "h++", "hpp", "hh", "hxx", "cxx"]),
    ("crmsh", &["crm", "pcmk"]),
    ("crystal", &["cr"]),
    ("csharp", &["cs", "c#"]),
    ("csp", &[]),
    ("css", &[]),
    ("d", &[]),
    ("dart", &[]),
    (
        "delphi",
        &[
            "dpr",
            "dfm",
            "pas",
            "pascal",
            "freepascal",
            "lazarus",
            "lpr",
            "lfm",
        ],
    ),
    ("diff", &["patch"]),
    ("django", &["jinja"]),
    ("dns", &["bind", "zone"]),
    ("dockerfile", &["docker"]),
    ("dos", &["bat", "cmd"]),
    ("dsconfig", &[]),
    ("dts", &[]),
    ("dust", &["dst"]),
    ("ebnf", &[]),
    ("elixir", &["ex", "exs"]),
    ("elm", &[]),
    ("erb", &[]),
    ("erlang", &["erl"]),
    ("erlang-repl", &[]),
    ("excel", &["xlsx", "xls"]),
    ("fix", &[]),
    ("flix", &[]),
    ("fortran", &["f90", "f95"]),
    ("fsharp", &["fs", "f#"]),
    ("gams", &["gms"]),
    ("gauss", &["gss"]),
    ("gcode", &["nc"]),
    ("gherkin", &["feature"]),
    ("glsl", &[]),
    ("go", &["golang"]),
    ("golo", &[]),
    ("gradle", &[]),
    ("graphql", &["gql"]),
    ("groovy", &[]),
    ("haml", &[]),
    (
        "handlebars",
        &["hbs", "html.hbs", "html.handlebars", "htmlbars"],
    ),
    ("haskell", &["hs"]),
    ("haxe", &["hx"]),
    ("hsp", &[]),
    ("http", &["https"]),
    ("hy", &["hylang"]),
    ("inform7", &["i7"]),
    ("ini", &["toml"]),
    ("irpf90", &[]),
    ("java", &["jsp"]),
    ("javascript", &["js", "jsx", "mjs", "cjs"]),
    ("jboss-cli", &["wildfly-cli"]),
    ("json", &["jsonc"]),
    ("julia", &[]),
    ("julia-repl", &["jldoctest"]),
    ("kotlin", &["kt", "kts"]),
    ("lasso", &["ls", "lassoscript"]),
    ("latex", &["tex"]),
    ("ldif", &[]),
    ("leaf", &[]),
    ("less", &[]),
    ("lisp", &[]),
    ("livecodeserver", &[]),
    ("livescript", &["ls"]),
    ("llvm", &[]),
    ("lsl", &[]),
    ("lua", &["pluto"]),
    ("makefile", &["mk", "mak", "make"]),
    ("markdown", &["md", "mkdown", "mkd"]),
    ("matlab", &[]),
    ("mel", &[]),
    ("mercury", &["m", "moo"]),
    ("mipsasm", &["mips"]),
    ("mizar", &[]),
    ("mojolicious", &[]),
    ("monkey", &[]),
    ("moonscript", &["moon"]),
    ("n1ql", &[]),
    ("nestedtext", &["nt"]),
    ("nginx", &["nginxconf"]),
    ("nim", &[]),
    ("nix", &["nixos"]),
    ("node-repl", &[]),
    ("nsis", &[]),
    (
        "objectivec",
        &["mm", "objc", "obj-c", "obj-c++", "objective-c++"],
    ),
    ("ocaml", &["ml"]),
    ("openscad", &["scad"]),
    ("oxygene", &[]),
    ("parser3", &[]),
    ("perl", &["pl", "pm"]),
    ("pf", &["pf.conf"]),
    ("pgsql", &["postgres", "postgresql"]),
    ("php", &["php3", "php4", "php5", "php6", "php7", "php8"]),
    ("php-template", &[]),
    ("plaintext", &["text", "txt"]),
    ("pony", &[]),
    ("powershell", &["pwsh", "ps", "ps1"]),
    ("processing", &["pde"]),
    ("profile", &[]),
    ("prolog", &[]),
    ("properties", &[]),
    ("protobuf", &["proto"]),
    ("puppet", &["pp"]),
    ("purebasic", &["pb", "pbi"]),
    ("python", &["py", "gyp", "ipython"]),
    ("python-repl", &["pycon"]),
    ("q", &["k", "kdb"]),
    ("qml", &["qt"]),
    ("r", &[]),
    ("reasonml", &["re"]),
    ("rib", &[]),
    ("roboconf", &["graph", "instances"]),
    ("routeros", &["mikrotik"]),
    ("rsl", &[]),
    ("ruby", &["rb", "gemspec", "podspec", "thor", "irb"]),
    ("ruleslanguage", &[]),
    ("rust", &["rs"]),
    ("sas", &[]),
    ("scala", &[]),
    ("scheme", &["scm"]),
    ("scilab", &["sci"]),
    ("scss", &[]),
    ("shell", &["console", "shellsession"]),
    ("smali", &[]),
    ("smalltalk", &["st"]),
    ("sml", &["ml"]),
    ("sql", &["mysql", "oracle"]),
    ("stan", &["stanfuncs"]),
    ("stata", &["do", "ado"]),
    ("step21", &["p21", "step", "stp"]),
    ("stylus", &["styl"]),
    ("subunit", &[]),
    ("swift", &[]),
    ("taggerscript", &[]),
    ("tap", &[]),
    ("tcl", &["tk"]),
    ("thrift", &[]),
    ("tp", &[]),
    ("twig", &["craftcms"]),
    ("typescript", &["ts", "tsx", "mts", "cts"]),
    ("vala", &[]),
    ("vbnet", &["vb"]),
    ("vbscript", &["vbs"]),
    ("vbscript-html", &[]),
    ("verilog", &["v", "sv", "svh"]),
    ("vhdl", &[]),
    ("vim", &[]),
    ("wasm", &[]),
    ("wren", &[]),
    ("x86asm", &[]),
    ("xl", &["tao"]),
    (
        "xml",
        &[
            "html", "xhtml", "rss", "atom", "xjb", "xsd", "xsl", "plist", "wsf", "svg",
        ],
    ),
    ("xquery", &["xpath", "xq", "xqm"]),
    ("yaml", &["yml"]),
    ("zephir", &["zep"]),
    ("cedar", &["cedarpolicy"]),
];

/// Case (f) of fixtures/terminal/custom-themes-and-highlighting-120x40.json.
const FIXTURE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json"
));

/// The blocks' leaves as upstream highlight.js gives them, walked outside Ryuzi
/// (`tools/highlight-case-f/walk.mjs`).
const UPSTREAM: &str = include_str!("case-f-upstream.json");

/// The code of case (f)'s blocks, with their fence labels, in the recording's order.
fn blocks() -> Vec<(String, String)> {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    fixture["codeHighlighting"]["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|block| {
            (
                block["language"].as_str().unwrap().to_owned(),
                block["code"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn block(language: &str) -> String {
    blocks()
        .into_iter()
        .find(|(label, _)| label == language)
        .unwrap()
        .1
}

/// The leaves of a tree, owned, or the panic that says why there is none.
fn leaves(tokens: &Tokens) -> Vec<(String, Vec<String>)> {
    match tokens {
        Tokens::Tree(node) => node
            .leaves()
            .into_iter()
            .map(|(text, path)| {
                (
                    text.to_owned(),
                    path.into_iter().map(str::to_owned).collect(),
                )
            })
            .collect(),
        Tokens::Plain { reason, .. } => panic!("plain: {reason:?}"),
    }
}

fn text(tokens: &Tokens) -> String {
    leaves(tokens).into_iter().map(|(text, _)| text).collect()
}

/// Every grammar of the inventory resolves to itself and every alias declared once to its
/// grammar: 187 grammars, 190 spellings of aliases. The grammars are those Ryuzi carries, with
/// `cedar`.
#[test]
fn every_name_of_the_inventory_resolves_to_its_grammar() {
    let mut names: Vec<&str> = grammars::GRAMMARS.iter().map(|(name, _)| *name).collect();
    names.push("cedar");
    names.sort();
    let mut listed: Vec<&str> = INVENTORY.iter().map(|(name, _)| *name).collect();
    listed.sort();
    assert_eq!(listed, names);

    let declared: Vec<&str> = INVENTORY
        .iter()
        .flat_map(|(_, aliases)| aliases.iter().copied())
        .collect();
    let twice = |alias: &str| declared.iter().filter(|known| **known == alias).count() > 1;
    let mut spellings = declared.clone();
    spellings.sort();
    spellings.dedup();
    assert_eq!(spellings.len(), 190);

    for (grammar, aliases) in INVENTORY {
        assert_eq!(resolve(grammar), Some(grammar), "{grammar}");
        for alias in aliases.iter().filter(|alias| !twice(alias)) {
            assert_eq!(resolve(alias), Some(grammar), "{alias}");
        }
    }
}

/// The registry's tables are in byte order, which their lookups need, and name only grammars Ryuzi
/// carries.
#[test]
fn the_tables_are_in_byte_order_and_name_carried_grammars() {
    assert!(ALIASES.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert!(DEPENDENCIES.windows(2).all(|pair| pair[0].0 < pair[1].0));
    let carried = |name: &str| grammars::script(name).is_some();
    assert!(ALIASES.iter().all(|(_, grammar)| carried(grammar)));
    for (grammar, dependencies) in DEPENDENCIES {
        assert!(carried(grammar), "{grammar}");
        assert!(dependencies.iter().all(|name| carried(name)), "{grammar}");
    }
}

/// An alias two grammars declare goes where the reference's alias table sends it: `ls` to
/// livescript, not lasso, and `ml` to sml, not ocaml. The case (f) labels `toml` and `html` go to
/// ini and xml.
#[test]
fn aliases_follow_the_reference_where_grammars_collide() {
    assert_eq!(resolve("ls"), Some("livescript"));
    assert_eq!(resolve("ml"), Some("sml"));
    assert_eq!(resolve("lasso"), Some("lasso"));
    assert_eq!(resolve("ocaml"), Some("ocaml"));
    assert_eq!(resolve("toml"), Some("ini"));
    assert_eq!(resolve("html"), Some("xml"));
}

/// A name is lowercased before it is looked up, and a canonical name is looked up before the
/// aliases; no alias is spelled as a grammar, so either finds the grammar itself.
#[test]
fn names_are_lowercased_and_canonical_names_come_first() {
    assert_eq!(resolve("TypeScript"), Some("typescript"));
    assert_eq!(resolve("TS"), Some("typescript"));
    assert_eq!(resolve("HTML"), Some("xml"));
    assert_eq!(resolve("C#"), Some("csharp"));
    assert_eq!(resolve("Objective-C++"), Some("objectivec"));
    for (grammar, aliases) in INVENTORY {
        for alias in aliases {
            assert!(
                INVENTORY.iter().all(|(other, _)| other != alias),
                "{alias} of {grammar} is also a grammar"
            );
        }
    }
}

/// The Cedar policy of fixtures/terminal/cedar-highlighting-120x40.json.
const CEDAR: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/fixtures/terminal/cedar-highlighting-120x40.json"
));

fn policy() -> String {
    let fixture: serde_json::Value = serde_json::from_str(CEDAR).unwrap();
    fixture["codeHighlighting"]["blocks"][0]["code"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The text of a tree in runs of the same scope path, outermost first: adjacent leaves of one
/// path are joined, so the runs show where each class starts and ends.
fn runs(tokens: &Tokens) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for (text, path) in leaves(tokens) {
        match out.last_mut() {
            Some((run, last)) if *last == path => run.push_str(&text),
            _ => out.push((text, path)),
        }
    }
    out
}

/// `(text, scope)` pairs as runs: a scope of `""` is no scope, and `a>b` is `b` inside `a`.
fn expected(pairs: &[(&str, &str)]) -> Vec<(String, Vec<String>)> {
    pairs
        .iter()
        .map(|(text, scope)| {
            let path = scope
                .split('>')
                .filter(|scope| !scope.is_empty())
                .map(str::to_owned)
                .collect();
            ((*text).to_owned(), path)
        })
        .collect()
}

/// The reference's own `cedar` and its alias resolve to Ryuzi's original Cedar grammar. A first
/// Cedar request starts one engine, whose core registers Cedar as it starts (chunk-zy0nrb0r.js
/// `xe.core`), so no load follows the core's; a repeat through `cedarpolicy` registers nothing
/// and gives the same tree, and a later grammar registers only itself: Cedar is registered once.
#[test]
fn a_first_cedar_call_registers_it_with_the_core_and_its_alias_none() {
    assert_eq!(resolve("cedar"), Some("cedar"));
    assert_eq!(resolve("cedarpolicy"), Some("cedar"));
    assert_eq!(resolve("CedarPolicy"), Some("cedar"));
    let policy = policy();
    let first = highlight("cedar", &policy);
    assert_eq!(text(&first), policy);
    assert_eq!(runtime::starts(), 1);
    assert_eq!(runtime::loads(), ["core"]);

    let again = highlight(resolve("cedarpolicy").unwrap(), &policy);
    assert_eq!(again, first);
    assert_eq!(runtime::loads(), ["core"]);

    assert_eq!(text(&highlight("rust", "fn a() {}")), "fn a() {}");
    assert_eq!(runtime::loads(), ["core", "rust"]);
    assert_eq!(runtime::starts(), 1);
}

/// The recorded policy in Cedar's classes, as chunk-48dbct1s.js `sM` draws them: keywords, the
/// built-ins, the booleans, the annotation, qualified types up to the `::` before a string,
/// double-quoted strings, the number and the line comment; identifiers, operators and
/// punctuation take no scope.
#[test]
fn the_recorded_policy_takes_each_class_of_the_cedar_grammar() {
    let tokens = highlight("cedar", &policy());
    assert_eq!(
        runs(&tokens),
        expected(&[
            ("// docs policy", "comment"),
            ("\n", ""),
            ("@id", "meta"),
            ("(", ""),
            ("\"docs-read\"", "string"),
            (")\n", ""),
            ("permit", "keyword"),
            ("(", ""),
            ("principal", "built_in"),
            (" ", ""),
            ("in", "keyword"),
            (" ", ""),
            ("MyApp::Group", "type"),
            ("::", ""),
            ("\"eng\"", "string"),
            (", ", ""),
            ("action", "built_in"),
            (" == ", ""),
            ("Action", "type"),
            ("::", ""),
            ("\"read\"", "string"),
            (", ", ""),
            ("resource", "built_in"),
            (")\n", ""),
            ("when", "keyword"),
            (" { ", ""),
            ("resource", "built_in"),
            (".public == ", ""),
            ("true", "literal"),
            (" && ", ""),
            ("context", "built_in"),
            (".level >= ", ""),
            ("3", "number"),
            (" };\n", ""),
            ("forbid", "keyword"),
            ("(", ""),
            ("principal", "built_in"),
            (", ", ""),
            ("action", "built_in"),
            (", ", ""),
            ("resource", "built_in"),
            (")\n", ""),
            ("unless", "keyword"),
            (" { ", ""),
            ("context", "built_in"),
            (".tags.", ""),
            ("containsAny", "built_in"),
            ("([", ""),
            ("\"ok\"", "string"),
            ("]) || ", ""),
            ("false", "literal"),
            (" };", ""),
        ])
    );
}

/// Near misses of each class: words are whole and case-sensitive (`permits`, `containsall`,
/// `_true` and `ipv4` are plain; a capitalised word is a type, `Permit` and `TRUE` too); a type
/// takes each `::` followed by a capital and stops before one that is not; `@` needs a word
/// character; strings are double-quoted only, an escaped quote inside; numbers take C's forms; `/*` and `#`
/// start no comment, `//` does to the line's end; the remaining punctuation is plain.
#[test]
fn near_misses_of_each_cedar_class() {
    let cases: [(&str, &[(&str, &str)]); 12] = [
        ("permits permit", &[("permits ", ""), ("permit", "keyword")]),
        (
            "Permit TRUE",
            &[("Permit", "type"), (" ", ""), ("TRUE", "type")],
        ),
        (
            "containsall containsAll ipv4 ip",
            &[
                ("containsall ", ""),
                ("containsAll", "built_in"),
                (" ipv4 ", ""),
                ("ip", "built_in"),
            ],
        ),
        ("_true true1 is", &[("_true true1 ", ""), ("is", "keyword")]),
        ("A::B::C::d", &[("A::B::C", "type"), ("::d", "")]),
        ("x::Y", &[("x::", ""), ("Y", "type")]),
        ("@ @1x", &[("@ ", ""), ("@1x", "meta")]),
        ("'a' \"b\\\"c\"", &[("'a' ", ""), ("\"b\\\"c\"", "string")]),
        (
            "0x1F 1.5e3 .5 -2",
            &[
                ("0x1F", "number"),
                (" ", ""),
                ("1.5e3", "number"),
                (" ", ""),
                (".5", "number"),
                (" ", ""),
                ("-2", "number"),
            ],
        ),
        ("/* c */ # c", &[("/* c */ # c", "")]),
        ("a // b\nc", &[("a ", ""), ("// b", "comment"), ("\nc", "")]),
        ("(){}[];,.=<>&|!+", &[("(){}[];,.=<>&|!+", "")]),
    ];
    for (text, pairs) in cases {
        assert_eq!(runs(&highlight("cedar", text)), expected(pairs), "{text:?}");
    }
}

/// The grammars ADR 0085 leaves out, their upstream aliases, and names the reference does not
/// know resolve to nothing, as do near misses and the names every JavaScript object has.
#[test]
fn excluded_and_unknown_names_resolve_to_nothing() {
    for name in [
        "1c",
        "gml",
        "isbl",
        "mathematica",
        "mma",
        "wl",
        "maxima",
        "sqf",
        "",
        "cobol",
        "rust ",
        " rust",
        "rust.",
        "c#x",
        "typescript-react",
        "constructor",
        "__proto__",
        "toString",
        "hasOwnProperty",
    ] {
        assert_eq!(resolve(name), None, "{name:?}");
    }
}

/// A first TypeScript request starts one engine and registers typescript and its dependencies in
/// the reference's order, each once, though xml and handlebars depend on each other. A repeat
/// through the alias `ts` registers nothing and gives the same tree.
#[test]
fn a_first_typescript_call_registers_its_dependencies_and_a_repeat_through_an_alias_none() {
    let typescript = block("typescript");
    let first = highlight("typescript", &typescript);
    assert_eq!(text(&first), typescript);
    assert_eq!(runtime::starts(), 1);
    assert_eq!(
        runtime::loads(),
        [
            "core",
            "typescript",
            "css",
            "graphql",
            "xml",
            "handlebars",
            "javascript"
        ]
    );

    let again = highlight(resolve("ts").unwrap(), &typescript);
    assert_eq!(again, first);
    assert_eq!(runtime::starts(), 1);
    assert_eq!(
        runtime::loads(),
        [
            "core",
            "typescript",
            "css",
            "graphql",
            "xml",
            "handlebars",
            "javascript"
        ]
    );
}

/// perl and mojolicious depend on each other: a first Perl request registers each once. A later
/// PostgreSQL request registers those of its dependencies not yet loaded.
#[test]
fn a_dependency_cycle_registers_each_grammar_once() {
    let perl = highlight("perl", "perl\n");
    assert_eq!(text(&perl), "perl\n");
    assert_eq!(
        runtime::loads(),
        [
            "core",
            "perl",
            "mojolicious",
            "xml",
            "css",
            "handlebars",
            "javascript",
            "graphql"
        ]
    );

    let pgsql = highlight("pgsql", "pgsql\n");
    assert_eq!(text(&pgsql), "pgsql\n");
    assert_eq!(
        runtime::loads(),
        [
            "core",
            "perl",
            "mojolicious",
            "xml",
            "css",
            "handlebars",
            "javascript",
            "graphql",
            "pgsql",
            "bash",
            "java",
            "json",
            "lua",
            "php",
            "python",
            "r",
            "ruby",
            "scheme",
            "tcl",
        ]
    );
    assert_eq!(runtime::starts(), 1);
}

/// Every grammar Ryuzi carries highlights its own name and a line end, in sorted order on the
/// shell's engine, as in measurements section 3. Each registers once; only `lsl` gives its text
/// back plain, with QuickJS's "too many captures", and the Rust call after the last succeeds.
#[test]
fn every_grammar_highlights_its_name_and_only_lsl_falls_back() {
    let mut names: Vec<&str> = grammars::GRAMMARS.iter().map(|(name, _)| *name).collect();
    names.sort();
    for name in &names {
        let line = format!("{name}\n");
        match highlight(name, &line) {
            Tokens::Plain {
                text: back,
                reason: Reason::Error(message),
            } if *name == "lsl" => {
                assert_eq!(back, line);
                assert!(message.contains("too many captures"), "{message}");
            }
            tokens if *name == "lsl" => panic!("expected lsl to fall back, got {tokens:?}"),
            tokens => assert_eq!(text(&tokens), line, "{name}"),
        }
    }
    let mut loaded = runtime::loads();
    assert_eq!(loaded.len(), 1 + names.len());
    loaded.sort();
    loaded.dedup();
    assert_eq!(loaded.len(), 1 + names.len());

    let rust = block("rust");
    assert_eq!(text(&highlight("rust", &rust)), rust);
    assert_eq!(runtime::starts(), 1);
}

/// A block of the committed upstream walk: its fence label, its grammar and its leaves.
type Walked = (String, String, Vec<(String, Vec<String>)>);

fn upstream() -> Vec<Walked> {
    let data: serde_json::Value = serde_json::from_str(UPSTREAM).unwrap();
    data.as_array()
        .unwrap()
        .iter()
        .map(|block| {
            let leaves = block["leaves"]
                .as_array()
                .unwrap()
                .iter()
                .map(|leaf| {
                    let path = leaf[1].as_array().unwrap();
                    (
                        leaf[0].as_str().unwrap().to_owned(),
                        path.iter()
                            .map(|scope| scope.as_str().unwrap().to_owned())
                            .collect(),
                    )
                })
                .collect();
            (
                block["language"].as_str().unwrap().to_owned(),
                block["canonical"].as_str().unwrap().to_owned(),
                leaves,
            )
        })
        .collect()
}

/// Each block of case (f), resolved from its fence label and highlighted on the shell's engine in
/// the recording's order, gives the upstream walk's leaves, unmerged, with their outer-to-inner
/// scope paths, and the leaves give back the block's text.
#[test]
fn the_case_f_blocks_give_the_upstream_scope_paths() {
    let blocks = blocks();
    let upstream = upstream();
    assert_eq!(upstream.len(), 12);
    assert_eq!(blocks.len(), 12);
    for ((label, code), (language, canonical, expected)) in blocks.iter().zip(&upstream) {
        assert_eq!(label, language);
        assert_eq!(resolve(label), Some(canonical.as_str()), "{label}");
        let tokens = highlight(canonical, code);
        assert_eq!(leaves(&tokens), *expected, "{label}");
        assert_eq!(text(&tokens), *code, "{label}");
    }
}
