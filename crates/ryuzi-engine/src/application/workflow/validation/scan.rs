//! A token scan of a workflow script's body. The reference walks the syntax tree of its parser to
//! find what an inline script must not read (chunk-gwsjqgy4.js `ZUr`) and what no workflow script
//! may use (chunk-dy1shxyf.js `Ti`). Ryuzi has no parser: it splits the body into tokens the way
//! the engine reads them (names, strings, templates, regular expressions, comments and
//! punctuators) and matches the same nodes by the tokens around them. Nothing is rewritten.
//!
//! Without a syntax tree, whether a `/` starts a regular expression is decided by the token before
//! it, and a `}` is taken to end a block. Code the engine reads otherwise is scanned as the scan
//! reads it, up to the end of that line; the engine's own reading decides what runs.

use super::meta::{is_line_end, is_space};

/// The prefix of the names the reference reserves for its rewrite (chunk-dy1shxyf.js `ne`).
pub const RESERVED: &str = "__wRg$";

/// A construct no workflow script may use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Construct {
    /// `import(…)`.
    Import,
    /// An `await using` declaration.
    AwaitUsing,
    /// A name that starts with [`RESERVED`].
    Reserved(String),
}

/// The first finding of each check, with byte offsets in the body.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Found {
    /// A direct, uncomputed read of `Date.now` or `Math.random`, or `new Date` without arguments.
    pub clock: Option<usize>,
    pub refused: Option<(usize, Construct)>,
}

pub(super) fn scan(body: &str) -> Found {
    let tokens = Lexer::tokens(body);
    let closes = closing_parens(&tokens);
    let mut found = Found::default();
    // Ti checks declarations in a second walk, after imports and reserved names.
    let mut declaration = None;
    for (i, token) in tokens.iter().enumerate() {
        let refused = match &token.kind {
            Kind::Name { name, .. } | Kind::Private(name) if name.starts_with(RESERVED) => {
                Some(Construct::Reserved(name.clone()))
            }
            Kind::Name { name, escaped } if !token.property => match (name.as_str(), *escaped) {
                ("Date", _) if member(&tokens, i, "now") => {
                    found.clock.get_or_insert(token.start);
                    None
                }
                ("Math", _) if member(&tokens, i, "random") => {
                    found.clock.get_or_insert(token.start);
                    None
                }
                ("new", false) if new_date(&tokens, i) => {
                    found.clock.get_or_insert(token.start);
                    None
                }
                ("import", false) if dynamic_import(&tokens, &closes, i) => Some(Construct::Import),
                ("await", false) if await_using(&tokens, i) => {
                    declaration.get_or_insert((token.start, Construct::AwaitUsing));
                    None
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(construct) = refused {
            found.refused.get_or_insert((token.start, construct));
        }
    }
    found.refused = found.refused.or(declaration);
    found
}

/// Whether the name at `i` is the object of a read of `property`: `Date.now`, `Date?.now` or
/// `(Date).now`, with any whitespace and comments between.
fn member(tokens: &[Token], i: usize, property: &str) -> bool {
    let opens = tokens[..i]
        .iter()
        .rev()
        .take_while(|token| token.kind == Kind::Open('(') && token.grouping)
        .count();
    let mut k = i + 1;
    while k - i - 1 < opens && kind(tokens, k) == Some(&Kind::Close(')')) {
        k += 1;
    }
    kind(tokens, k) == Some(&Kind::Dot) && is_name(tokens, k + 1, property)
}

/// Whether `new` at `i` makes a `Date` without arguments: `new Date`, `new Date()` or
/// `new (Date)()`, but not `new Date(value)`, `new Date.UTC()` or `` new Date`…` ``.
fn new_date(tokens: &[Token], i: usize) -> bool {
    let mut k = i + 1;
    let mut opens = 0;
    while kind(tokens, k) == Some(&Kind::Open('(')) {
        opens += 1;
        k += 1;
    }
    if !is_name(tokens, k, "Date") {
        return false;
    }
    k += 1;
    for _ in 0..opens {
        if kind(tokens, k) != Some(&Kind::Close(')')) {
            return false;
        }
        k += 1;
    }
    match kind(tokens, k) {
        Some(Kind::Dot | Kind::Open('[') | Kind::Template(_)) => false,
        Some(Kind::Open('(')) => kind(tokens, k + 1) == Some(&Kind::Close(')')),
        _ => true,
    }
}

/// Whether `import` at `i` is called, `import(…)`, rather than a method named `import`, which a
/// block follows.
fn dynamic_import(tokens: &[Token], closes: &[Option<usize>], i: usize) -> bool {
    if kind(tokens, i + 1) != Some(&Kind::Open('(')) {
        return false;
    }
    match closes[i + 1] {
        Some(close) => kind(tokens, close + 1) != Some(&Kind::Open('{')),
        None => true,
    }
}

/// For each opening parenthesis, the index of the one that closes it, found in one pass so that
/// no `import` scans its arguments again.
fn closing_parens(tokens: &[Token]) -> Vec<Option<usize>> {
    let mut closes = vec![None; tokens.len()];
    let mut open = Vec::new();
    for (k, token) in tokens.iter().enumerate() {
        match token.kind {
            Kind::Open('(') => open.push(k),
            Kind::Close(')') => {
                if let Some(start) = open.pop() {
                    closes[start] = Some(k);
                }
            }
            _ => {}
        }
    }
    closes
}

/// Whether `await` at `i` begins an `await using` declaration: `using` and a name follow on the
/// same line.
fn await_using(tokens: &[Token], i: usize) -> bool {
    let same_line = |k: usize| tokens.get(k).is_some_and(|token| !token.line_before);
    let binding = match kind(tokens, i + 2) {
        Some(Kind::Name { name, .. }) => !matches!(name.as_str(), "in" | "instanceof"),
        _ => false,
    };
    matches!(kind(tokens, i + 1), Some(Kind::Name { name, escaped: false }) if name == "using")
        && same_line(i + 1)
        && same_line(i + 2)
        && binding
}

fn kind(tokens: &[Token], k: usize) -> Option<&Kind> {
    tokens.get(k).map(|token| &token.kind)
}

fn is_name(tokens: &[Token], k: usize, wanted: &str) -> bool {
    matches!(kind(tokens, k), Some(Kind::Name { name, .. }) if name == wanted)
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    /// A name or keyword, its escapes decoded.
    Name {
        name: String,
        escaped: bool,
    },
    /// `#name`.
    Private(String),
    /// A number, a string, a regular expression or the end of a template.
    Operand,
    /// The first part of a template: `true` when a substitution follows it.
    Template(bool),
    /// A middle part of a template, between two substitutions.
    Substitution,
    /// `.` or `?.`.
    Dot,
    Open(char),
    Close(char),
    /// `++` or `--`.
    Step,
    /// Any other punctuator.
    Other,
}

#[derive(Clone, Debug)]
struct Token {
    kind: Kind,
    start: usize,
    /// A line terminator stands between the previous token and this one.
    line_before: bool,
    /// The token follows `.` or `?.`: a property's name.
    property: bool,
    /// An opening parenthesis where an expression starts: a grouping, not a call's arguments.
    grouping: bool,
}

/// The keywords after which an expression starts, so that a `/` begins a regular expression.
const BEFORE_EXPRESSION: [&str; 15] = [
    "return",
    "typeof",
    "instanceof",
    "in",
    "of",
    "new",
    "delete",
    "void",
    "throw",
    "case",
    "do",
    "else",
    "yield",
    "await",
    "extends",
];

/// The keywords whose parenthesis a statement follows: `if (…) /re/.test(x)`.
const BEFORE_STATEMENT: [&str; 4] = ["if", "while", "for", "with"];

struct Lexer<'a> {
    text: &'a str,
    at: usize,
    tokens: Vec<Token>,
    line_before: bool,
    /// For each open parenthesis, whether a statement follows its closing one.
    parens: Vec<bool>,
    /// For each open brace, whether it opened a template's substitution.
    braces: Vec<bool>,
    /// Whether the last closing parenthesis closed one a statement follows.
    statement_follows: bool,
}

impl<'a> Lexer<'a> {
    fn tokens(text: &'a str) -> Vec<Token> {
        let mut lexer = Lexer {
            text,
            at: 0,
            tokens: Vec::new(),
            // The body starts a line of the function that holds it.
            line_before: true,
            parens: Vec::new(),
            braces: Vec::new(),
            statement_follows: false,
        };
        lexer.run();
        lexer.tokens
    }

    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    /// Whether an expression may start here, so that a `/` begins a regular expression and a `(`
    /// groups.
    fn expression_starts(&self) -> bool {
        let Some(last) = self.tokens.last() else {
            return true;
        };
        match &last.kind {
            Kind::Name { name, escaped } => {
                !last.property && !escaped && BEFORE_EXPRESSION.contains(&name.as_str())
            }
            Kind::Private(_) | Kind::Operand | Kind::Dot | Kind::Step => false,
            Kind::Template(open) => *open,
            Kind::Substitution | Kind::Open(_) | Kind::Other => true,
            Kind::Close(')') => self.statement_follows,
            Kind::Close(_) => last.kind == Kind::Close('}'),
        }
    }

    fn push(&mut self, kind: Kind, start: usize) {
        let property = self
            .tokens
            .last()
            .is_some_and(|last| last.kind == Kind::Dot);
        let grouping = kind == Kind::Open('(') && self.expression_starts();
        self.tokens.push(Token {
            kind,
            start,
            line_before: std::mem::take(&mut self.line_before),
            property,
            grouping,
        });
    }

    fn run(&mut self) {
        while let Some(c) = self.peek() {
            let start = self.at;
            let rest = self.rest();
            if is_line_end(c) {
                self.line_before = true;
                self.at += c.len_utf8();
            } else if is_space(c) {
                self.at += c.len_utf8();
            } else if rest.starts_with("//")
                || rest.starts_with("<!--")
                || (rest.starts_with("-->") && self.line_before)
            {
                // A line comment; the engine reads `<!--` and a `-->` that starts a line as one.
                self.at += rest.find(is_line_end).unwrap_or(rest.len());
            } else if let Some(comment) = rest.strip_prefix("/*") {
                let length = comment.find("*/").map_or(rest.len(), |end| end + 4);
                if rest[..length].contains(is_line_end) {
                    self.line_before = true;
                }
                self.at += length;
            } else if c == '/' && self.expression_starts() {
                self.regex();
                self.push(Kind::Operand, start);
            } else if c == '\'' || c == '"' {
                self.string(c);
                self.push(Kind::Operand, start);
            } else if c == '`' {
                self.at += 1;
                let open = self.template();
                self.push(Kind::Template(open), start);
            } else if c == '}' && self.braces.last() == Some(&true) {
                self.braces.pop();
                self.at += 1;
                let open = self.template();
                let kind = if open {
                    Kind::Substitution
                } else {
                    Kind::Operand
                };
                self.push(kind, start);
            } else if c.is_ascii_digit()
                || (c == '.' && rest[1..].starts_with(|c: char| c.is_ascii_digit()))
            {
                self.number();
                self.push(Kind::Operand, start);
            } else if c == '#' {
                self.at += 1;
                match self.name() {
                    Some((name, _)) => self.push(Kind::Private(name), start),
                    None => self.push(Kind::Other, start),
                }
            } else if let Some((name, escaped)) = self.name() {
                self.push(Kind::Name { name, escaped }, start);
            } else {
                self.punctuator(c, start);
            }
        }
    }

    fn punctuator(&mut self, c: char, start: usize) {
        let rest = self.rest();
        let (kind, length) = match c {
            '.' if rest.starts_with("...") => (Kind::Other, 3),
            '.' => (Kind::Dot, 1),
            '?' if rest.starts_with("?.")
                && !rest[2..].starts_with(|c: char| c.is_ascii_digit()) =>
            {
                (Kind::Dot, 2)
            }
            '+' if rest.starts_with("++") => (Kind::Step, 2),
            '-' if rest.starts_with("--") => (Kind::Step, 2),
            '(' => {
                let statement = matches!(
                    self.tokens.last(),
                    Some(Token { kind: Kind::Name { name, escaped: false }, property: false, .. })
                        if BEFORE_STATEMENT.contains(&name.as_str())
                );
                self.parens.push(statement);
                (Kind::Open('('), 1)
            }
            '{' => {
                self.braces.push(false);
                (Kind::Open('{'), 1)
            }
            '[' => (Kind::Open('['), 1),
            ')' => {
                self.statement_follows = self.parens.pop().unwrap_or(false);
                (Kind::Close(')'), 1)
            }
            '}' => {
                self.braces.pop();
                (Kind::Close('}'), 1)
            }
            ']' => (Kind::Close(']'), 1),
            _ => (Kind::Other, c.len_utf8()),
        };
        self.push(kind, start);
        self.at += length;
    }

    /// Past a string that starts at the quote; an unclosed one ends at the line's end.
    fn string(&mut self, quote: char) {
        self.at += 1;
        while let Some(c) = self.peek() {
            match c {
                '\\' => self.escaped(),
                '\n' | '\r' => return,
                _ => {
                    self.at += c.len_utf8();
                    if c == quote {
                        return;
                    }
                }
            }
        }
    }

    /// Past a backslash and the character it escapes, a CRLF as one.
    fn escaped(&mut self) {
        self.at += 1;
        if self.rest().starts_with("\r\n") {
            self.at += 2;
        } else if let Some(c) = self.peek() {
            self.at += c.len_utf8();
        }
    }

    /// Past a template's text from the reader's place, up to its end or a substitution: `true`
    /// when a substitution opens, which the brace that ends it closes.
    fn template(&mut self) -> bool {
        while let Some(c) = self.peek() {
            if c == '\\' {
                self.escaped();
            } else if c == '`' {
                self.at += 1;
                return false;
            } else if self.rest().starts_with("${") {
                self.at += 2;
                self.braces.push(true);
                return true;
            } else {
                self.at += c.len_utf8();
            }
        }
        false
    }

    /// Past a regular expression and its flags; an unclosed one ends at the line's end.
    fn regex(&mut self) {
        self.at += 1;
        let mut class = false;
        while let Some(c) = self.peek() {
            if is_line_end(c) {
                return;
            }
            self.at += c.len_utf8();
            match c {
                '\\' => {
                    if let Some(escaped) = self.peek().filter(|c| !is_line_end(*c)) {
                        self.at += escaped.len_utf8();
                    }
                }
                '[' => class = true,
                ']' => class = false,
                '/' if !class => {
                    self.name();
                    return;
                }
                _ => {}
            }
        }
    }

    /// Past a number with at most one point, a BigInt suffix and any name characters stuck to
    /// it; a second point begins a member, as in `1.5.toFixed()`.
    fn number(&mut self) {
        let bytes = self.text.as_bytes();
        let based = bytes[self.at] == b'0'
            && matches!(
                bytes.get(self.at + 1),
                Some(b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
            );
        let mut point = false;
        let mut previous = 0u8;
        while let Some(&b) = bytes.get(self.at) {
            let sign = matches!(b, b'+' | b'-') && matches!(previous, b'e' | b'E') && !based;
            let first_point = b == b'.' && !based && !point;
            if !(b.is_ascii_alphanumeric() || b == b'_' || first_point || sign) {
                break;
            }
            point |= first_point;
            previous = b;
            self.at += 1;
        }
    }

    /// A name at the reader's place, its `\u` escapes decoded, and whether it held one.
    fn name(&mut self) -> Option<(String, bool)> {
        let mut name = String::new();
        let mut escaped = false;
        while let Some(c) = self.peek() {
            if c == '\\' {
                let Some((decoded, length)) = unicode_escape(&self.rest()[1..]) else {
                    break;
                };
                name.push(decoded);
                escaped = true;
                self.at += 1 + length;
            } else if c.is_ascii_alphanumeric() || c == '$' || c == '_' {
                if name.is_empty() && c.is_ascii_digit() {
                    break;
                }
                name.push(c);
                self.at += 1;
            } else if !c.is_ascii() && !is_space(c) && !is_line_end(c) {
                name.push(c);
                self.at += c.len_utf8();
            } else {
                break;
            }
        }
        (!name.is_empty()).then_some((name, escaped))
    }
}

/// The character of `uHHHH` or `u{H…}` at the start of `text` and the escape's length.
fn unicode_escape(text: &str) -> Option<(char, usize)> {
    let rest = text.strip_prefix('u')?;
    let (digits, length) = match rest.strip_prefix('{') {
        Some(braced) => {
            // Only to the first character that is not a digit, so that an escape without its
            // closing brace does not search the rest of the body.
            let end = braced
                .find(|c: char| !c.is_ascii_hexdigit())
                .unwrap_or(braced.len());
            if !braced[end..].starts_with('}') {
                return None;
            }
            (&braced[..end], 1 + 1 + end + 1)
        }
        None => (rest.get(..4)?, 1 + 4),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let code = u32::from_str_radix(digits, 16).ok()?;
    Some((char::from_u32(code)?, length))
}
