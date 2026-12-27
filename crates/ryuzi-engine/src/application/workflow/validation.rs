//! Checking a workflow script before it runs, in the reference's two stages (chunk-8d7sd4x9.js):
//!
//! - validation, the tool's `validateInput`: the script's length, its `meta` statement read as a
//!   literal (chunk-619fhr2y.js `UP`), the body compiled by the runner without running it, and for
//!   an inline script the clock and random reads (chunk-gwsjqgy4.js `ZUr`). A failure is an
//!   `Invalid workflow script: …` result, or a determinism result.
//! - compilation, at launch (chunk-dy1shxyf.js `vBt` and `Ti`): the constructs no workflow script
//!   may use. A failure means the script was not launched.
//!
//! Discovery reads only the `meta` statement: it neither runs the body nor needs it to be valid.
//! Ryuzi reads `meta` and scans the body as text and compiles the body with the runner's engine;
//! it has no JavaScript parser and rewrites nothing (ADR 0088, amended on 2026-12-21).

mod meta;
mod scan;

use std::fmt;

pub use meta::{Meta, Phase, Rule};
pub use scan::{Construct, RESERVED};

use super::scripts::slug;
use super::{overlong_script, Runner, SCRIPT_BYTES};

/// The start of every validation failure's text, which callers parse.
pub const INVALID: &str = "Invalid workflow script: ";

/// Where a script came from: inline scripts alone are checked for clock and random reads, as in
/// the reference (chunk-8d7sd4x9.js `r.script&&ZUr(…)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The tool's `script` input.
    Inline,
    /// A named workflow's file or a script path.
    Stored,
}

/// The stage a script failed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Validation,
    Compilation,
}

/// A place in a script: its line and its column in UTF-16 code units, both from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// A script that passed validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Validated {
    pub meta: Meta,
    /// The script after its `meta` statement: what a runner runs.
    pub body: String,
    /// Where the body starts in the script.
    pub start: Position,
}

/// Why a script failed; [`Failure::stage`] tells the stage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The script is longer than [`SCRIPT_BYTES`] UTF-16 code units.
    TooLarge { units: usize },
    /// The `meta` statement breaks `rule`.
    Meta { rule: Rule, at: Position },
    /// The runner's engine does not compile the body: its message, and the line of the script it
    /// points at.
    Syntax {
        message: String,
        at: Option<Position>,
        line: String,
    },
    /// An inline script reads the clock or random numbers.
    Nondeterministic { at: Position },
    /// The body uses a construct no workflow script may use.
    Refused { construct: Construct, at: Position },
}

impl Failure {
    pub fn stage(&self) -> Stage {
        match self {
            Failure::Refused { .. } => Stage::Compilation,
            _ => Stage::Validation,
        }
    }
}

/// Whether a script file of `bytes` bytes may be read: the bound counts a file's bytes
/// (chunk-b9n4x7ks.js `oen`) and an inline script's UTF-16 code units.
pub fn file_fits(bytes: u64) -> bool {
    bytes <= SCRIPT_BYTES as u64
}

/// What discovery reads: the `meta` of a script that is not too long. The body is not looked at.
pub fn read(script: &str) -> Result<Meta, Failure> {
    split(script).map(|(meta, _)| meta)
}

/// The `meta` of a script that is not too long, and the body after it.
pub fn parts(script: &str) -> Option<(Meta, &str)> {
    let (meta, body) = split(script).ok()?;
    Some((meta, &script[body..]))
}

/// `script` as a person saves it under `name` (chunk-s7w16ns0.js; workflow-panel-actions-120x40.json,
/// wa-save-names and wa-save-odd): its meta takes the name's slug, or the name itself where no
/// letter or digit of it is ASCII and nothing in it, white space or an `@`, keeps it from being a
/// command's. A script saved under its own name stays as it is.
pub fn renamed(script: &str, name: &str) -> String {
    let read = match meta::read(script) {
        Ok(read) if read.meta.name != name => read,
        _ => return script.to_owned(),
    };
    let slugged = |c: char| c.is_ascii_alphanumeric() || c.is_whitespace() || c == '@';
    let name = match name.contains(slugged) {
        true => slug(name),
        false => name.to_owned(),
    };
    let mut renamed = script.to_owned();
    renamed.replace_range(read.name, &serde_json::Value::from(name).to_string());
    renamed
}

/// Validates `script` and splits off its body. Nothing of the script runs.
pub fn validate(script: &str, origin: Origin, runner: &dyn Runner) -> Result<Validated, Failure> {
    let (meta, start) = split(script)?;
    let body = &script[start..];
    if let Err(diagnostic) = runner.check(body) {
        let at = diagnostic.at.map(|at| (start + at).min(script.len()));
        return Err(Failure::Syntax {
            message: diagnostic.message,
            at: at.map(|at| position(script, at)),
            line: at.map(|at| line_of(script, at)).unwrap_or_default(),
        });
    }
    if origin == Origin::Inline {
        if let Some(at) = scan::scan(body).clock {
            return Err(Failure::Nondeterministic {
                at: position(script, start + at),
            });
        }
    }
    Ok(Validated {
        meta,
        body: body.to_owned(),
        start: position(script, start),
    })
}

/// Compiles a validated script for launch: the constructs no workflow script may use, which the
/// reference refuses when it compiles the body (chunk-dy1shxyf.js `Ti`).
pub fn compile(validated: &Validated) -> Result<(), Failure> {
    match scan::scan(&validated.body).refused {
        None => Ok(()),
        Some((at, construct)) => {
            let inner = position(&validated.body, at);
            let start = validated.start;
            let at = if inner.line == 1 {
                Position {
                    line: start.line,
                    column: start.column + inner.column - 1,
                }
            } else {
                Position {
                    line: start.line + inner.line - 1,
                    column: inner.column,
                }
            };
            Err(Failure::Refused { construct, at })
        }
    }
}

/// The script's `meta` and the byte offset of its body.
fn split(script: &str) -> Result<(Meta, usize), Failure> {
    if let Some(units) = overlong_script(script) {
        return Err(Failure::TooLarge { units });
    }
    let read = meta::read(script).map_err(|broken| Failure::Meta {
        rule: broken.rule,
        at: position(script, broken.at),
    })?;
    Ok((read.meta, read.body))
}

/// The position of byte `at` of `text`; a CRLF ends one line.
fn position(text: &str, at: usize) -> Position {
    let before = &text[..at];
    let mut line = 1;
    let mut start = 0;
    let mut chars = before.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if meta::is_line_end(c) {
            start = i + c.len_utf8();
            if c == '\r' && chars.next_if(|(_, next)| *next == '\n').is_some() {
                start += 1;
            }
            line += 1;
        }
    }
    Position {
        line,
        column: before[start..].encode_utf16().count() + 1,
    }
}

/// The line of `text` that holds byte `at`, without its terminator.
fn line_of(text: &str, at: usize) -> String {
    let start = text[..at]
        .char_indices()
        .rfind(|(_, c)| meta::is_line_end(*c))
        .map_or(0, |(end, c)| end + c.len_utf8());
    let end = text[at..]
        .find(meta::is_line_end)
        .map_or(text.len(), |end| at + end);
    text[start..end].to_owned()
}

/// At most this many characters of a line are shown, around the column (chunk-619fhr2y.js `w`).
const EXCERPT: usize = 80;

/// The part of `line` around `column` and a caret under the column.
fn excerpt(line: &str, column: usize) -> (String, String) {
    let chars: Vec<char> = line.chars().collect();
    let mut units = 0;
    let at = chars
        .iter()
        .position(|c| {
            units += c.len_utf16();
            units >= column
        })
        .unwrap_or(chars.len());
    let first = at
        .saturating_sub(EXCERPT / 2)
        .min(chars.len().saturating_sub(EXCERPT));
    let shown: String = chars[first..chars.len().min(first + EXCERPT)]
        .iter()
        .collect();
    (shown, format!("{}^", " ".repeat(at - first)))
}

impl Rule {
    fn says(&self) -> String {
        let literal = "meta must be a plain literal";
        match self {
            Rule::First => "a workflow script must begin with `export const meta = { name, description, ... }`: \
                            only comments and whitespace may come before it, only whitespace between its words, \
                            and it takes no type annotation"
                .into(),
            Rule::Call => format!("{literal}, and this value calls a function"),
            Rule::Interpolation => format!("{literal}, and this template substitutes a value with `${{…}}`"),
            Rule::Method => format!("{literal}, and this is a method or an accessor, not a key with a value"),
            Rule::Spread => format!("{literal}, and this spreads values with `...`"),
            Rule::Hole => format!("{literal}, and this array leaves a hole between two commas"),
            Rule::Computed => format!("{literal}, and this key is computed in brackets"),
            Rule::Reserved(key) => format!(
                "meta cannot use the key `{key}`: `__proto__`, `constructor` and `prototype` are reserved"
            ),
            Rule::Key => "a key in meta must be an ASCII name or quoted text".into(),
            Rule::Value => format!(
                "{literal}: strings, decimal numbers such as 3, -2 or 0.5, true, false, null, \
                 and arrays or objects of these"
            ),
            Rule::Escape => "a string in meta cannot hold this escape: `\\1` to `\\9` and `\\0` before a digit \
                             are refused, and `\\x` and `\\u` need hexadecimal digits"
                .into(),
            Rule::Unfinished => {
                "meta's literal is incomplete here: check its commas, colons, quotes and brackets".into()
            }
            Rule::Continues => "the code after meta's closing brace could continue the meta statement: \
                                put a semicolon right after the brace"
                .into(),
            Rule::Name => "meta needs a name that is a non-empty string".into(),
            Rule::Description => "meta needs a description that is a non-empty string".into(),
        }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::TooLarge { units } => write!(
                f,
                "{INVALID}the script is {units} UTF-16 code units long, over the limit of {SCRIPT_BYTES}."
            ),
            Failure::Meta { rule, at } => write!(
                f,
                "{INVALID}line {}, column {}: {}.",
                at.line,
                at.column,
                rule.says()
            ),
            Failure::Syntax { message, at, line } => {
                f.write_str(INVALID)?;
                if let Some(at) = at {
                    write!(f, "line {}, column {}: ", at.line, at.column)?;
                }
                f.write_str(message)?;
                if let Some(at) = at.filter(|_| !line.trim().is_empty()) {
                    let (shown, caret) = excerpt(line, at.column);
                    write!(f, "\n\n{shown}\n{caret}")?;
                }
                f.write_str(
                    "\n\nWrite the script in plain JavaScript: the usual causes are TypeScript syntax \
                     (type annotations, interfaces, generics) and strings with broken quotes or escapes.",
                )
            }
            Failure::Nondeterministic { at } => write!(
                f,
                "Workflow scripts must be deterministic: a resumed run must repeat its steps. \
                 Inline scripts cannot use Date.now(), Math.random() or new Date() without arguments \
                 (line {}, column {}). Add timestamps after the workflow returns, or pass them in args.",
                at.line, at.column
            ),
            Failure::Refused { construct, at } => {
                let says = match construct {
                    Construct::Import => "a workflow script cannot load modules with import()".into(),
                    Construct::AwaitUsing => "a workflow script cannot declare `await using`".into(),
                    Construct::Reserved(name) => format!(
                        "`{name}` is reserved: a workflow script cannot use names that start with `{RESERVED}`"
                    ),
                };
                write!(
                    f,
                    "SyntaxError: {says} (line {}, column {}).",
                    at.line, at.column
                )
            }
        }
    }
}

#[cfg(test)]
mod tests;
