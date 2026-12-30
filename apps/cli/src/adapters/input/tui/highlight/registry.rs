//! The grammar names a caller can ask for, and the grammars a first request registers (R4).
//!
//! A name resolves as the reference's Registry `ept` resolves it: lowercased, then looked up among
//! the canonical names of the grammars (Names `q5t`, the 186 Ryuzi carries), then among the
//! aliases of the reference's alias table (Names `kVn`). That table settles the two aliases two
//! grammars declare: `ls` is livescript's, not lasso's, and `ml` sml's, not ocaml's. The
//! reference's own grammar `cedar` and its alias `cedarpolicy` resolve too: they take Ryuzi's own
//! Cedar grammar (registry/cedar.js), which the engine's core registers as it starts, as the
//! reference's does (chunk-zy0nrb0r.js `xe.core`).
//!
//! [`highlight`] asks the tokenizer for the grammar with the grammars its sub-languages need
//! (Names `VXd`), each once, in the order of Registry `ensureLanguage`: the grammar, then each of
//! its dependencies with their own, depth first. The tokenizer loads those its engine lacks, so a
//! grammar registers on its first request and a repeat registers nothing.

use super::grammars;
#[cfg(test)]
use super::runtime::Tokens;
use super::runtime::{self, Charged};

/// Each alias of the reference's alias table with its grammar, in byte order of the aliases.
const ALIASES: &[(&str, &str)] = &[
    ("ado", "stata"),
    ("adoc", "asciidoc"),
    ("ahk", "autohotkey"),
    ("apacheconf", "apache"),
    ("arm", "armasm"),
    ("as", "actionscript"),
    ("asc", "angelscript"),
    ("atom", "xml"),
    ("bat", "dos"),
    ("bf", "brainfuck"),
    ("bind", "dns"),
    ("c#", "csharp"),
    ("c++", "cpp"),
    ("capnp", "capnproto"),
    ("cc", "cpp"),
    ("cjs", "javascript"),
    ("clj", "clojure"),
    ("cls", "cos"),
    ("cmake.in", "cmake"),
    ("cmd", "dos"),
    ("coffee", "coffeescript"),
    ("console", "shell"),
    ("cr", "crystal"),
    ("craftcms", "twig"),
    ("crm", "crmsh"),
    ("cs", "csharp"),
    ("cson", "coffeescript"),
    ("cts", "typescript"),
    ("cxx", "cpp"),
    ("dcl", "clean"),
    ("dfm", "delphi"),
    ("do", "stata"),
    ("docker", "dockerfile"),
    ("dpr", "delphi"),
    ("dst", "dust"),
    ("edn", "clojure"),
    ("erl", "erlang"),
    ("ex", "elixir"),
    ("exs", "elixir"),
    ("f#", "fsharp"),
    ("f90", "fortran"),
    ("f95", "fortran"),
    ("feature", "gherkin"),
    ("freepascal", "delphi"),
    ("fs", "fsharp"),
    ("gemspec", "ruby"),
    ("gms", "gams"),
    ("golang", "go"),
    ("gql", "graphql"),
    ("graph", "roboconf"),
    ("gss", "gauss"),
    ("gyp", "python"),
    ("h", "c"),
    ("h++", "cpp"),
    ("hbs", "handlebars"),
    ("hh", "cpp"),
    ("hpp", "cpp"),
    ("hs", "haskell"),
    ("html", "xml"),
    ("html.handlebars", "handlebars"),
    ("html.hbs", "handlebars"),
    ("htmlbars", "handlebars"),
    ("https", "http"),
    ("hx", "haxe"),
    ("hxx", "cpp"),
    ("hylang", "hy"),
    ("i7", "inform7"),
    ("iced", "coffeescript"),
    ("icl", "clean"),
    ("ino", "arduino"),
    ("instances", "roboconf"),
    ("ipython", "python"),
    ("irb", "ruby"),
    ("jinja", "django"),
    ("jldoctest", "julia-repl"),
    ("js", "javascript"),
    ("jsonc", "json"),
    ("jsp", "java"),
    ("jsx", "javascript"),
    ("k", "q"),
    ("kdb", "q"),
    ("kt", "kotlin"),
    ("kts", "kotlin"),
    ("lassoscript", "lasso"),
    ("lazarus", "delphi"),
    ("lfm", "delphi"),
    ("lpr", "delphi"),
    ("ls", "livescript"),
    ("m", "mercury"),
    ("mak", "makefile"),
    ("make", "makefile"),
    ("md", "markdown"),
    ("mikrotik", "routeros"),
    ("mips", "mipsasm"),
    ("mjs", "javascript"),
    ("mk", "makefile"),
    ("mkd", "markdown"),
    ("mkdown", "markdown"),
    ("ml", "sml"),
    ("mm", "objectivec"),
    ("moo", "mercury"),
    ("moon", "moonscript"),
    ("mts", "typescript"),
    ("mysql", "sql"),
    ("nc", "gcode"),
    ("nginxconf", "nginx"),
    ("nixos", "nix"),
    ("nt", "nestedtext"),
    ("obj-c", "objectivec"),
    ("obj-c++", "objectivec"),
    ("objc", "objectivec"),
    ("objective-c++", "objectivec"),
    ("oracle", "sql"),
    ("osascript", "applescript"),
    ("p21", "step21"),
    ("pas", "delphi"),
    ("pascal", "delphi"),
    ("patch", "diff"),
    ("pb", "purebasic"),
    ("pbi", "purebasic"),
    ("pcmk", "crmsh"),
    ("pde", "processing"),
    ("pf.conf", "pf"),
    ("php3", "php"),
    ("php4", "php"),
    ("php5", "php"),
    ("php6", "php"),
    ("php7", "php"),
    ("php8", "php"),
    ("pl", "perl"),
    ("plist", "xml"),
    ("pluto", "lua"),
    ("pm", "perl"),
    ("podspec", "ruby"),
    ("postgres", "pgsql"),
    ("postgresql", "pgsql"),
    ("pp", "puppet"),
    ("proto", "protobuf"),
    ("ps", "powershell"),
    ("ps1", "powershell"),
    ("pwsh", "powershell"),
    ("py", "python"),
    ("pycon", "python-repl"),
    ("qt", "qml"),
    ("rb", "ruby"),
    ("re", "reasonml"),
    ("rs", "rust"),
    ("rss", "xml"),
    ("scad", "openscad"),
    ("sci", "scilab"),
    ("scm", "scheme"),
    ("sh", "bash"),
    ("shellsession", "shell"),
    ("st", "smalltalk"),
    ("stanfuncs", "stan"),
    ("step", "step21"),
    ("stp", "step21"),
    ("styl", "stylus"),
    ("sv", "verilog"),
    ("svg", "xml"),
    ("svh", "verilog"),
    ("tao", "xl"),
    ("tex", "latex"),
    ("text", "plaintext"),
    ("thor", "ruby"),
    ("tk", "tcl"),
    ("toml", "ini"),
    ("ts", "typescript"),
    ("tsx", "typescript"),
    ("txt", "plaintext"),
    ("v", "verilog"),
    ("vb", "vbnet"),
    ("vbs", "vbscript"),
    ("wildfly-cli", "jboss-cli"),
    ("wsf", "xml"),
    ("x++", "axapta"),
    ("xhtml", "xml"),
    ("xjb", "xml"),
    ("xls", "excel"),
    ("xlsx", "excel"),
    ("xpath", "xquery"),
    ("xq", "xquery"),
    ("xqm", "xquery"),
    ("xsd", "xml"),
    ("xsl", "xml"),
    ("yml", "yaml"),
    ("zep", "zephir"),
    ("zone", "dns"),
    ("zsh", "bash"),
];

/// The grammars each grammar's sub-languages need, in byte order of the grammars.
const DEPENDENCIES: &[(&str, &[&str])] = &[
    ("asciidoc", &["xml"]),
    ("clojure-repl", &["clojure"]),
    ("coffeescript", &["javascript"]),
    ("cos", &["javascript", "sql", "xml"]),
    ("dart", &["markdown"]),
    ("django", &["xml"]),
    ("dockerfile", &["bash"]),
    ("dust", &["xml"]),
    ("erb", &["ruby", "xml"]),
    ("haml", &["ruby"]),
    ("handlebars", &["xml"]),
    ("javascript", &["css", "graphql", "xml"]),
    ("julia-repl", &["julia"]),
    ("livescript", &["javascript"]),
    ("markdown", &["xml"]),
    ("mojolicious", &["perl", "xml"]),
    ("nix", &["markdown"]),
    ("node-repl", &["javascript"]),
    ("parser3", &["xml"]),
    ("perl", &["mojolicious"]),
    (
        "pgsql",
        &[
            "bash", "java", "json", "lua", "perl", "php", "python", "r", "ruby", "scheme", "tcl",
            "xml",
        ],
    ),
    ("php-template", &["php", "xml"]),
    ("python-repl", &["python"]),
    ("qml", &["xml"]),
    ("shell", &["bash"]),
    ("tap", &["yaml"]),
    ("twig", &["xml"]),
    ("typescript", &["css", "graphql", "xml"]),
    ("vbscript-html", &["vbscript", "xml"]),
    ("xml", &["css", "handlebars", "javascript"]),
    ("xquery", &["xml"]),
    ("yaml", &["ruby"]),
];

/// The canonical grammar `name` stands for, or `None` for a name the reference does not know.
pub(crate) fn resolve(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase();
    if let Ok(at) = grammars::GRAMMARS.binary_search_by(|(known, _)| known.cmp(&name.as_str())) {
        return Some(grammars::GRAMMARS[at].0);
    }
    if let Ok(at) = ALIASES.binary_search_by(|(alias, _)| alias.cmp(&name.as_str())) {
        return Some(ALIASES[at].1);
    }
    match name.as_str() {
        "cedar" | "cedarpolicy" => Some("cedar"),
        _ => None,
    }
}

/// Highlights `text` with the grammar `canonical`, registering it and the grammars it depends on
/// the first time a call asks for them. The scope tree keeps the core's nodes and its leaves
/// unmerged; a grammar Ryuzi does not carry, such as `1c`, gives the text back plain.
#[cfg(test)]
pub(crate) fn highlight(canonical: &str, text: &str) -> Tokens {
    runtime::tokenize(text, canonical, &registrations(canonical))
}

/// `canonical` and the grammars it depends on, each once, in the order the reference registers
/// them.
fn registrations(canonical: &str) -> Vec<&str> {
    fn visit<'a>(name: &'a str, order: &mut Vec<&'a str>) {
        if order.contains(&name) {
            return;
        }
        order.push(name);
        let dependencies = DEPENDENCIES
            .binary_search_by(|(known, _)| known.cmp(&name))
            .map_or(&[][..], |at| DEPENDENCIES[at].1);
        for dependency in dependencies {
            visit(dependency, order);
        }
    }
    let mut order = Vec::new();
    visit(canonical, &mut order);
    order
}

/// Apply the reference substitutions and return Registry ee's charge, including on fallback.
pub(crate) fn bounded(canonical: &str, text: &str) -> Charged {
    runtime::bounded(text, canonical, &registrations(canonical))
}

/// Edit ge supplies the line without its trailing LF. Count that LF in Registry dPa.
pub(crate) fn line_cost(canonical: &str, text: &str) -> usize {
    // The byte length is an upper bound on UTF-16 units, before the appended LF.
    if text.len() < 256 {
        return 0;
    }
    runtime::line_cost(text, canonical, &registrations(canonical))
}

#[cfg(test)]
mod limits;
#[cfg(test)]
mod tests;
