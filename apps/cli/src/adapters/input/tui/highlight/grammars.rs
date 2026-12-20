//! The scripts the highlighter runs, compiled into the executable unchanged from
//! `@highlightjs/cdn-assets` 11.11.2 (`apps/cli/vendor/highlight.js/README.md`): the core and the
//! 186 grammars the reference also carries. The reference's own `cedar` has no upstream script:
//! Ryuzi's is its own, outside this table (registry/cedar.js, registered by the runtime).

/// The published core, an ES module whose default export is the highlighter.
pub(super) const CORE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/vendor/highlight.js/es/core.min.js"
));

macro_rules! grammars {
    ($($name:literal)*) => {
        /// Each grammar's canonical name with its published script, an ES module whose default
        /// export is the grammar's definition function, in byte order of the names.
        pub(super) const GRAMMARS: &[(&str, &str)] = &[$((
            $name,
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/vendor/highlight.js/es/languages/",
                $name,
                ".min.js"
            )),
        )),*];
    };
}

grammars![
    "abnf" "accesslog" "actionscript" "ada" "angelscript" "apache" "applescript" "arcade" "arduino"
    "armasm" "asciidoc" "aspectj" "autohotkey" "autoit" "avrasm" "awk" "axapta" "bash" "basic"
    "bnf" "brainfuck" "c" "cal" "capnproto" "ceylon" "clean" "clojure" "clojure-repl" "cmake"
    "coffeescript" "coq" "cos" "cpp" "crmsh" "crystal" "csharp" "csp" "css" "d" "dart" "delphi"
    "diff" "django" "dns" "dockerfile" "dos" "dsconfig" "dts" "dust" "ebnf" "elixir" "elm" "erb"
    "erlang" "erlang-repl" "excel" "fix" "flix" "fortran" "fsharp" "gams" "gauss" "gcode"
    "gherkin" "glsl" "go" "golo" "gradle" "graphql" "groovy" "haml" "handlebars" "haskell" "haxe"
    "hsp" "http" "hy" "inform7" "ini" "irpf90" "java" "javascript" "jboss-cli" "json" "julia"
    "julia-repl" "kotlin" "lasso" "latex" "ldif" "leaf" "less" "lisp" "livecodeserver"
    "livescript" "llvm" "lsl" "lua" "makefile" "markdown" "matlab" "mel" "mercury" "mipsasm"
    "mizar" "mojolicious" "monkey" "moonscript" "n1ql" "nestedtext" "nginx" "nim" "nix"
    "node-repl" "nsis" "objectivec" "ocaml" "openscad" "oxygene" "parser3" "perl" "pf" "pgsql"
    "php" "php-template" "plaintext" "pony" "powershell" "processing" "profile" "prolog"
    "properties" "protobuf" "puppet" "purebasic" "python" "python-repl" "q" "qml" "r" "reasonml"
    "rib" "roboconf" "routeros" "rsl" "ruby" "ruleslanguage" "rust" "sas" "scala" "scheme"
    "scilab" "scss" "shell" "smali" "smalltalk" "sml" "sql" "stan" "stata" "step21" "stylus"
    "subunit" "swift" "taggerscript" "tap" "tcl" "thrift" "tp" "twig" "typescript" "vala" "vbnet"
    "vbscript" "vbscript-html" "verilog" "vhdl" "vim" "wasm" "wren" "x86asm" "xl" "xml" "xquery"
    "yaml" "zephir"
];

/// The published script of the grammar named `name`, if Ryuzi carries one.
pub(super) fn script(name: &str) -> Option<&'static str> {
    GRAMMARS
        .binary_search_by(|(known, _)| known.cmp(&name))
        .ok()
        .map(|at| GRAMMARS[at].1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    /// The upstream grammars ADR 0085 leaves out: the reference does not carry them.
    const LEFT_OUT: [&str; 6] = ["1c", "gml", "isbl", "mathematica", "maxima", "sqf"];

    fn vendored() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/highlight.js")
    }

    /// The table names every script of the vendored folder once, in byte order, and no other: 186
    /// grammars, none of those ADR 0085 leaves out.
    #[test]
    fn the_table_is_the_vendored_folder() {
        let mut files: Vec<String> = fs::read_dir(vendored().join("es/languages"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .map(|file| file.strip_suffix(".min.js").unwrap().to_owned())
            .collect();
        files.sort();
        let names: Vec<&str> = GRAMMARS.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, files);
        assert_eq!(GRAMMARS.len(), 186);
        assert!(GRAMMARS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for name in LEFT_OUT {
            assert_eq!(script(name), None, "{name}");
        }
        assert_eq!(script("cedar"), None);
        assert!(script("rust")
            .unwrap()
            .contains("grammar compiled for Highlight.js 11.11.2"));
    }

    /// Every script is the 11.11.2 release's: the core's header and each grammar's first line
    /// name it, so no script of another release is mixed in.
    #[test]
    fn every_script_is_of_release_11_11_2() {
        assert!(CORE.starts_with("/*!\n  Highlight.js v11.11.2 (git: f273f007f8)\n"));
        for (name, script) in GRAMMARS {
            let first = script.lines().next().unwrap();
            assert_eq!(
                first,
                format!("/*! `{name}` grammar compiled for Highlight.js 11.11.2 */"),
            );
        }
    }

    /// The folder holds the upstream licence, the core, the grammars and Ryuzi's own README and
    /// `.gitattributes`, nothing else; the wrapper is outside it (bridge.js).
    #[test]
    fn the_vendored_folder_holds_only_the_published_files_and_its_notes() {
        let mut top: Vec<String> = fs::read_dir(vendored())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        top.sort();
        assert_eq!(top, [".gitattributes", "LICENSE", "README.md", "es"]);
        let mut es: Vec<String> = fs::read_dir(vendored().join("es"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        es.sort();
        assert_eq!(es, ["core.min.js", "languages"]);
        let licence = fs::read_to_string(vendored().join("LICENSE")).unwrap();
        assert!(licence.starts_with("BSD 3-Clause License\n\nCopyright (c) 2006, Ivan Sagalaev."));
    }
}
