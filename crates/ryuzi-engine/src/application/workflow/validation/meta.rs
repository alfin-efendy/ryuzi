//! Reading a workflow script's `meta` statement as text, without running anything: the
//! reference's literal reader (chunk-619fhr2y.js `z`, `T`, `x`, `N`, `P`, `S`, `W`, `L` and `v`)
//! and its rules for what the literal declares (`M` and `X`). Where the reference's parser names
//! why a value is not a literal (`I`, `G` and `K`), the reader names the same rule at the place it
//! stopped.
//!
//! The reader accepts what the reference's reader accepts: quoted strings and templates without
//! `${…}`, decimal numbers with an optional minus sign, `true`, `false`, `null`, and arrays and
//! objects of these, with whitespace and comments anywhere between them. Keys are ASCII names or
//! quoted text. Ryuzi has no parser, so a literal only the reference's parser accepts (a key in
//! other letters or digits, a number in hexadecimal, a value in parentheses) is refused.

use std::ops::Range;

/// What the `meta` statement declares, after the reference's filter (chunk-619fhr2y.js `M`, `X`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meta {
    pub name: String,
    pub description: String,
    /// A non-empty string only.
    pub title: Option<String>,
    /// Any string, an empty one too.
    pub when_to_use: Option<String>,
    /// The phases that have a string title, or `None` when none has one.
    pub phases: Option<Vec<Phase>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phase {
    pub title: String,
    pub detail: Option<String>,
    pub model: Option<String>,
}

/// The rule a script's `meta` statement breaks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule {
    /// The script does not begin with `export const meta = {`.
    First,
    /// A value calls a function.
    Call,
    /// A template holds `${…}`.
    Interpolation,
    /// A method, getter, setter or generator stands where a key and its value belong.
    Method,
    /// A spread (`...`).
    Spread,
    /// An array leaves a hole.
    Hole,
    /// A key in brackets.
    Computed,
    /// A key the reference reserves: `__proto__`, `constructor` or `prototype`.
    Reserved(String),
    /// A key that is neither an ASCII name nor quoted text.
    Key,
    /// A value that is not a literal: a name, an expression, a function, a regular expression or a
    /// number not written in decimal.
    Value,
    /// An escape a meta string may not hold: `\1` to `\9`, `\0` before a digit, or `\x` or `\u`
    /// without its hexadecimal digits.
    Escape,
    /// A comma, colon, quote or bracket is missing.
    Unfinished,
    /// What follows the closing brace may continue the statement.
    Continues,
    /// `name` is missing or not a non-empty string.
    Name,
    /// `description` is missing or not a non-empty string.
    Description,
}

/// Where a `meta` statement breaks a rule, as a byte offset in the script.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    pub rule: Rule,
    pub at: usize,
}

/// A script's `meta`, the bytes of the script that hold the value of its `name`, and the byte
/// offset where its body starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub meta: Meta,
    pub name: Range<usize>,
    pub body: usize,
}

/// Reads `meta` from the start of `script` and finds where the body starts (chunk-619fhr2y.js
/// `z` and `_`).
pub fn read(script: &str) -> Result<Read, Broken> {
    let mut reader = Reader {
        text: script,
        at: 0,
        name: 0..0,
    };
    let open = reader.header()?;
    reader.at = open;
    let literal = reader.literal()?;
    let end = reader.statement_end()?;
    let meta = filter(&literal).map_err(|rule| Broken { rule, at: open })?;
    Ok(Read {
        meta,
        name: reader.name,
        body: body_start(script, end),
    })
}

/// JavaScript's whitespace and line terminators: what a regular expression's `\s` matches.
pub(super) fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// JavaScript's line terminators.
pub(super) fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// A value of the literal: only strings, arrays and objects matter to the filter.
#[derive(Debug)]
enum Literal {
    Text(String),
    List(Vec<Literal>),
    Object(Vec<(String, Literal)>),
    Other,
}

impl Literal {
    /// The value of `key`; the last one when the key repeats, as in the object made of them.
    fn get(&self, key: &str) -> Option<&Literal> {
        match self {
            Literal::Object(entries) => entries
                .iter()
                .rev()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    fn text(&self, key: &str) -> Option<String> {
        match self.get(key) {
            Some(Literal::Text(text)) => Some(text.clone()),
            _ => None,
        }
    }
}

/// The declared fields (chunk-619fhr2y.js `M` and `X`).
fn filter(meta: &Literal) -> Result<Meta, Rule> {
    let name = meta
        .text("name")
        .filter(|name| !name.is_empty())
        .ok_or(Rule::Name)?;
    let description = meta
        .text("description")
        .filter(|description| !description.is_empty())
        .ok_or(Rule::Description)?;
    let phases = match meta.get("phases") {
        Some(Literal::List(phases)) => {
            let kept: Vec<Phase> = phases
                .iter()
                .filter_map(|phase| {
                    Some(Phase {
                        title: phase.text("title")?,
                        detail: phase.text("detail"),
                        model: phase.text("model"),
                    })
                })
                .collect();
            (!kept.is_empty()).then_some(kept)
        }
        _ => None,
    };
    Ok(Meta {
        name,
        description,
        title: meta.text("title").filter(|title| !title.is_empty()),
        when_to_use: meta.text("whenToUse"),
        phases,
    })
}

/// A character of an ASCII name after its first (`[\w$]`).
fn is_name_part(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// How many bytes of whitespace `text` starts with.
fn spaces(text: &str) -> usize {
    text.len() - text.trim_start_matches(is_space).len()
}

fn push(units: &mut Vec<u16>, c: char) {
    let mut buffer = [0u16; 2];
    units.extend_from_slice(c.encode_utf16(&mut buffer));
}

/// Where the body starts after the statement that ends at `end`: past semicolons and whitespace
/// up to the last line feed among them, then past the leading whitespace (chunk-619fhr2y.js `_`).
fn body_start(script: &str, end: usize) -> usize {
    let rest = &script[end..];
    let run = rest
        .find(|c: char| c != ';' && !is_space(c))
        .unwrap_or(rest.len());
    let from = rest[..run].rfind('\n').map_or(0, |line| line + 1);
    end + from + spaces(&rest[from..])
}

/// How many levels of arrays and objects are kept: the `meta` object, its `phases` and a phase.
const KEPT: usize = 3;

/// An open array or object, with the key whose value is read.
enum Open {
    List(Vec<Literal>),
    Object(Vec<(String, Literal)>, String),
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
    /// Where the last text under the outermost object's key `name` stands.
    name: Range<usize>,
}

type Step<T> = Result<T, Broken>;

impl<'a> Reader<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn peek_at(&self, at: usize) -> Option<char> {
        self.text.get(at..).and_then(|rest| rest.chars().next())
    }

    fn broken<T>(&self, rule: Rule) -> Step<T> {
        Err(Broken { rule, at: self.at })
    }

    /// Past whitespace and comments from `at`; an unclosed block comment stays (chunk-619fhr2y.js
    /// `c`).
    fn skipped(&self, mut at: usize) -> usize {
        loop {
            let rest = &self.text[at..];
            if let Some(c) = rest.chars().next().filter(|c| is_space(*c)) {
                at += c.len_utf8();
            } else if let Some(comment) = rest.strip_prefix("//") {
                at += 2 + comment.find(is_line_end).unwrap_or(comment.len());
            } else if let Some(end) = rest.strip_prefix("/*").and_then(|c| c.find("*/")) {
                at += 2 + end + 2;
            } else {
                return at;
            }
        }
    }

    fn skip(&mut self) {
        self.at = self.skipped(self.at);
    }

    /// The offset of the opening brace after `export const meta =`, with only whitespace and
    /// comments before it and only whitespace between its words (chunk-619fhr2y.js `C`).
    fn header(&mut self) -> Step<usize> {
        self.skip();
        let start = self.at;
        let first = Broken {
            rule: Rule::First,
            at: start,
        };
        let mut at = start;
        for (word, spaced) in [
            ("export", true),
            ("const", true),
            ("meta", false),
            ("=", false),
        ] {
            if !self.text[at..].starts_with(word) {
                return Err(first);
            }
            at += word.len();
            let space = spaces(&self.text[at..]);
            if spaced && space == 0 {
                return Err(first);
            }
            at += space;
        }
        if self.peek_at(at) == Some('{') {
            Ok(at)
        } else {
            Err(first)
        }
    }

    /// One value, read without recursion so that no depth of nesting exhausts the stack.
    fn literal(&mut self) -> Step<Literal> {
        let mut open: Vec<Open> = Vec::new();
        'value: loop {
            let mut value = match self.peek() {
                Some('{') => {
                    self.at += 1;
                    match self.key()? {
                        Some(key) => {
                            open.push(Open::Object(Vec::new(), key));
                            continue 'value;
                        }
                        None => Literal::Object(Vec::new()),
                    }
                }
                Some('[') => {
                    self.at += 1;
                    self.skip();
                    if self.peek() == Some(']') {
                        self.at += 1;
                        Literal::List(Vec::new())
                    } else {
                        open.push(Open::List(Vec::new()));
                        continue 'value;
                    }
                }
                _ => {
                    let start = self.at;
                    let value = self.scalar(matches!(open.last(), Some(Open::List(_))))?;
                    if matches!(&open[..], [Open::Object(_, key)] if key == "name") {
                        self.name = start..self.at;
                    }
                    value
                }
            };
            // Close every container the value ends.
            loop {
                let Some(top) = open.last_mut() else {
                    return Ok(value);
                };
                self.skip();
                match top {
                    Open::List(items) => {
                        items.push(value);
                        match self.peek() {
                            Some(',') => {
                                self.at += 1;
                                self.skip();
                                if self.peek() != Some(']') {
                                    continue 'value;
                                }
                                self.at += 1;
                            }
                            Some(']') => self.at += 1,
                            _ => return self.broken(Rule::Unfinished),
                        }
                    }
                    Open::Object(entries, key) => {
                        entries.push((std::mem::take(key), value));
                        match self.peek() {
                            Some(',') => {
                                self.at += 1;
                                if let Some(next) = self.key()? {
                                    *key = next;
                                    continue 'value;
                                }
                            }
                            Some('}') => self.at += 1,
                            _ => return self.broken(Rule::Unfinished),
                        }
                    }
                }
                let closed = open.pop();
                value = match closed {
                    // The filter looks no deeper than a phase's fields. A deeper array or object
                    // is checked but not kept, so that dropping it does not recurse.
                    Some(_) if open.len() >= KEPT => Literal::Other,
                    Some(Open::List(items)) => Literal::List(items),
                    Some(Open::Object(entries, _)) => Literal::Object(entries),
                    None => unreachable!("a container was open"),
                };
            }
        }
    }

    /// The next key of an object and the colon after it, or `None` past the closing brace
    /// (chunk-619fhr2y.js `N`; the rules of `G` and `K`). The reader stops at the value.
    fn key(&mut self) -> Step<Option<String>> {
        self.skip();
        let start = self.at;
        let key = match self.peek() {
            Some('}') => {
                self.at += 1;
                return Ok(None);
            }
            Some('\'' | '"') => self.string()?,
            Some('[') => return self.broken(Rule::Computed),
            Some('*') => return self.broken(Rule::Method),
            Some('.') if self.rest().starts_with("...") => return self.broken(Rule::Spread),
            _ => {
                let Some(name) = self.name(self.at) else {
                    return self.broken(Rule::Key);
                };
                let next = self.peek_at(self.skipped(self.at + name.len()));
                let accessor = matches!(name, "get" | "set" | "async")
                    && next.is_some_and(|c| matches!(c, '[' | '\'' | '"' | '*') || is_name_part(c));
                if accessor {
                    return self.broken(Rule::Method);
                }
                if matches!(next, Some(',' | '}')) {
                    // A name alone stands for the variable of that name.
                    return self.broken(Rule::Value);
                }
                self.at += name.len();
                name.to_owned()
            }
        };
        self.skip();
        if self.peek() == Some('(') {
            return Err(Broken {
                rule: Rule::Method,
                at: start,
            });
        }
        if matches!(key.as_str(), "__proto__" | "constructor" | "prototype") {
            return Err(Broken {
                rule: Rule::Reserved(key),
                at: start,
            });
        }
        if self.peek() != Some(':') {
            return self.broken(Rule::Unfinished);
        }
        self.at += 1;
        self.skip();
        Ok(Some(key))
    }

    /// The ASCII name at `at`, when no other name character follows it (chunk-619fhr2y.js `g`
    /// and `R`).
    fn name(&self, at: usize) -> Option<&'a str> {
        let rest = &self.text[at..];
        let first = rest.chars().next()?;
        if !(first.is_ascii_alphabetic() || first == '_' || first == '$') {
            return None;
        }
        let end = rest.find(|c| !is_name_part(c)).unwrap_or(rest.len());
        let follows = rest[end..].chars().next();
        if follows.is_some_and(|c| c == '\\' || !c.is_ascii()) {
            return None;
        }
        Some(&rest[..end])
    }

    /// A value that is not an array or an object (chunk-619fhr2y.js `T`; the rules of `I`).
    fn scalar(&mut self, in_list: bool) -> Step<Literal> {
        match self.peek() {
            Some('\'' | '"' | '`') => return self.string().map(Literal::Text),
            Some('-') => {
                let start = self.at;
                let number = self.skipped(start + 1);
                return match self.number(number) {
                    Some(end) => {
                        self.at = end;
                        Ok(Literal::Other)
                    }
                    None => self.broken(Rule::Value),
                };
            }
            Some(',') if in_list => return self.broken(Rule::Hole),
            Some('.') if self.rest().starts_with("...") => return self.broken(Rule::Spread),
            None => return self.broken(Rule::Unfinished),
            _ => {}
        }
        if let Some(end) = self.number(self.at) {
            self.at = end;
            return Ok(Literal::Other);
        }
        let Some(name) = self.name(self.at) else {
            return self.broken(Rule::Value);
        };
        if matches!(name, "true" | "false" | "null") {
            self.at += name.len();
            return Ok(Literal::Other);
        }
        let keyword = matches!(
            name,
            "function"
                | "async"
                | "class"
                | "new"
                | "typeof"
                | "void"
                | "delete"
                | "await"
                | "yield"
        );
        // A name, maybe of a member, then a call or not.
        let mut after = self.skipped(self.at + name.len());
        loop {
            let dot = match &self.text.as_bytes()[after..] {
                [b'?', b'.', ..] => 2,
                [b'.', ..] => 1,
                _ => break,
            };
            let property = self.skipped(after + dot);
            match self.name(property) {
                Some(next) => after = self.skipped(property + next.len()),
                None => break,
            }
        }
        if !keyword && self.peek_at(after) == Some('(') {
            self.broken(Rule::Call)
        } else {
            self.broken(Rule::Value)
        }
    }

    /// The end of the decimal number at `start`, if one is there (chunk-619fhr2y.js `S` and `k`).
    fn number(&self, start: usize) -> Option<usize> {
        let bytes = self.text.as_bytes();
        let digits = |mut at: usize| {
            while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            at
        };
        let mut at = match bytes.get(start) {
            Some(b'0') => start + 1,
            Some(b'1'..=b'9') => digits(start + 1),
            Some(b'.') if bytes.get(start + 1).is_some_and(u8::is_ascii_digit) => digits(start + 1),
            _ => return None,
        };
        if bytes[start] != b'.' && bytes.get(at) == Some(&b'.') {
            at = digits(at + 1);
        }
        if matches!(bytes.get(at), Some(b'e' | b'E')) {
            let sign = usize::from(matches!(bytes.get(at + 1), Some(b'+' | b'-')));
            if bytes.get(at + 1 + sign).is_some_and(u8::is_ascii_digit) {
                at = digits(at + 1 + sign);
            }
        }
        let follows = self.peek_at(at);
        if follows.is_some_and(|c| c == '.' || c == '\\' || is_name_part(c) || !c.is_ascii()) {
            return None;
        }
        Some(at)
    }

    /// A quoted string or a template without `${…}`, unescaped (chunk-619fhr2y.js `W`).
    fn string(&mut self) -> Step<String> {
        let quote = self.peek().unwrap_or('"');
        let template = quote == '`';
        let mut units: Vec<u16> = Vec::new();
        self.at += 1;
        loop {
            let Some(c) = self.peek() else {
                return self.broken(Rule::Unfinished);
            };
            if c == quote {
                self.at += 1;
                return Ok(String::from_utf16_lossy(&units));
            }
            match c {
                '\\' => self.escape(&mut units)?,
                '$' if template && self.rest().starts_with("${") => {
                    return self.broken(Rule::Interpolation)
                }
                '\n' | '\r' if !template => return self.broken(Rule::Unfinished),
                '\r' => {
                    self.at += if self.rest().starts_with("\r\n") {
                        2
                    } else {
                        1
                    };
                    units.push(u16::from(b'\n'));
                }
                _ => {
                    self.at += c.len_utf8();
                    push(&mut units, c);
                }
            }
        }
    }

    /// The escape at the reader's place, added to `units` (chunk-619fhr2y.js `L`).
    fn escape(&mut self, units: &mut Vec<u16>) -> Step<()> {
        let start = self.at;
        let Some(c) = self.peek_at(start + 1) else {
            return self.broken(Rule::Unfinished);
        };
        let simple = match c {
            'n' => Some('\n'),
            'r' => Some('\r'),
            't' => Some('\t'),
            'b' => Some('\u{8}'),
            'f' => Some('\u{c}'),
            'v' => Some('\u{b}'),
            '0' if !self.peek_at(start + 2).is_some_and(|c| c.is_ascii_digit()) => Some('\0'),
            _ => None,
        };
        if let Some(simple) = simple {
            push(units, simple);
            self.at = start + 2;
            return Ok(());
        }
        match c {
            '0'..='9' => self.broken(Rule::Escape),
            'x' | 'u' => {
                let (code, end) = self.code_point(start + 1).ok_or(Broken {
                    rule: Rule::Escape,
                    at: start,
                })?;
                match char::from_u32(code) {
                    Some(c) => push(units, c),
                    // A surrogate is kept as it is: two of them may make one character.
                    None => units.push(code as u16),
                }
                self.at = end;
                Ok(())
            }
            '\r' => {
                self.at = start
                    + if self.text[start..].starts_with("\\\r\n") {
                        3
                    } else {
                        2
                    };
                Ok(())
            }
            _ => {
                if !is_line_end(c) {
                    push(units, c);
                }
                self.at = start + 1 + c.len_utf8();
                Ok(())
            }
        }
    }

    /// The code point of `xHH`, `uHHHH` or `u{H…}` at `at`, and where it ends (chunk-619fhr2y.js
    /// `p`).
    fn code_point(&self, at: usize) -> Option<(u32, usize)> {
        let rest = &self.text[at..];
        let fixed = |count: usize| {
            let digits = rest.get(1..1 + count)?;
            if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            let code = u32::from_str_radix(digits, 16).ok()?;
            Some((code, at + 1 + count))
        };
        if rest.starts_with('x') {
            return fixed(2);
        }
        let Some(braced) = rest.strip_prefix("u{") else {
            return fixed(4);
        };
        let end = braced
            .find(|c: char| !c.is_ascii_hexdigit())
            .unwrap_or(braced.len());
        if end == 0 || !braced[end..].starts_with('}') {
            return None;
        }
        let digits = braced[..end].trim_start_matches('0');
        let code = match digits.len() {
            0 => 0,
            1..=6 => u32::from_str_radix(digits, 16).ok()?,
            _ => return None,
        };
        (code <= 0x10_ffff).then_some((code, at + 2 + end + 1))
    }

    /// Where the `meta` statement ends after its closing brace, at the reader's place: past a
    /// semicolon, at the brace when a line break and a name follow it, or at the end of the
    /// script (chunk-619fhr2y.js `v`).
    fn statement_end(&self) -> Step<usize> {
        let close = self.at;
        let next = self.skipped(close);
        if self.text[next..].starts_with(';') {
            return Ok(next + 1);
        }
        if next >= self.text.len() {
            return Ok(close);
        }
        let continues = Err(Broken {
            rule: Rule::Continues,
            at: next,
        });
        if !self.text[close..next].contains(is_line_end) {
            return continues;
        }
        match self.name(next) {
            Some("in" | "instanceof") | None => continues,
            Some(_) => Ok(close),
        }
    }
}
