//! A small JSON reader for the project's fixtures and harness records, and a string quoter for
//! the scenarios the tests write.

use std::ops::Index;

/// A parsed JSON value. Object members keep their file order.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    /// Parses a whole document; panics with the byte offset of the first error.
    pub fn parse(text: &str) -> Json {
        let mut parser = Parser { text, at: 0 };
        let value = parser.value();
        parser.skip_space();
        assert_eq!(parser.at, text.len(), "trailing text at byte {}", parser.at);
        value
    }

    /// The value stored under `key`, which must occur exactly once in the whole document.
    pub fn find(&self, key: &str) -> &Json {
        let mut found = Vec::new();
        self.collect(key, &mut found);
        match found.as_slice() {
            [value] => value,
            [] => panic!("no {key}"),
            _ => panic!("{key} occurs {} times", found.len()),
        }
    }

    fn collect<'a>(&'a self, key: &str, found: &mut Vec<&'a Json>) {
        match self {
            Json::Array(items) => items.iter().for_each(|item| item.collect(key, found)),
            Json::Object(members) => {
                for (name, value) in members {
                    if name == key {
                        found.push(value);
                    }
                    value.collect(key, found);
                }
            }
            _ => {}
        }
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(members) => members.iter().find(|(name, _)| name == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn str(&self) -> &str {
        match self {
            Json::String(text) => text,
            other => panic!("not a string: {other:?}"),
        }
    }

    pub fn array(&self) -> &[Json] {
        match self {
            Json::Array(items) => items,
            other => panic!("not an array: {other:?}"),
        }
    }

    pub fn strings(&self) -> Vec<String> {
        self.array()
            .iter()
            .map(|item| item.str().to_owned())
            .collect()
    }

    pub fn integer(&self) -> i64 {
        match self {
            Json::Number(n) if n.fract() == 0.0 => *n as i64,
            other => panic!("not an integer: {other:?}"),
        }
    }

    /// The value as compact JSON text.
    pub fn to_text(&self) -> String {
        match self {
            Json::Null => "null".into(),
            Json::Bool(b) => b.to_string(),
            Json::Number(n) if n.fract() == 0.0 && n.abs() < 9.0e15 => (*n as i64).to_string(),
            Json::Number(n) => n.to_string(),
            Json::String(text) => quote(text),
            Json::Array(items) => {
                let items: Vec<String> = items.iter().map(Json::to_text).collect();
                format!("[{}]", items.join(","))
            }
            Json::Object(members) => {
                let members: Vec<String> = members
                    .iter()
                    .map(|(name, value)| format!("{}:{}", quote(name), value.to_text()))
                    .collect();
                format!("{{{}}}", members.join(","))
            }
        }
    }

    pub fn bool(&self) -> bool {
        match self {
            Json::Bool(b) => *b,
            other => panic!("not a boolean: {other:?}"),
        }
    }
}

impl Index<&str> for Json {
    type Output = Json;

    fn index(&self, key: &str) -> &Json {
        self.get(key).unwrap_or_else(|| panic!("no member {key}"))
    }
}

impl Index<usize> for Json {
    type Output = Json;

    fn index(&self, index: usize) -> &Json {
        &self.array()[index]
    }
}

/// Writes `text` as a JSON string literal.
pub fn quote(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Parser<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn skip_space(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start_matches([' ', '\t', '\r', '\n']).len();
    }

    fn eat(&mut self, token: &str) -> bool {
        self.skip_space();
        let found = self.rest().starts_with(token);
        if found {
            self.at += token.len();
        }
        found
    }

    fn expect(&mut self, token: &str) {
        assert!(self.eat(token), "expected {token} at byte {}", self.at);
    }

    fn value(&mut self) -> Json {
        self.skip_space();
        if self.eat("null") {
            Json::Null
        } else if self.eat("true") {
            Json::Bool(true)
        } else if self.eat("false") {
            Json::Bool(false)
        } else if self.rest().starts_with('"') {
            Json::String(self.string())
        } else if self.eat("[") {
            let mut items = Vec::new();
            if !self.eat("]") {
                loop {
                    items.push(self.value());
                    if self.eat("]") {
                        break;
                    }
                    self.expect(",");
                }
            }
            Json::Array(items)
        } else if self.eat("{") {
            let mut members = Vec::new();
            if !self.eat("}") {
                loop {
                    self.skip_space();
                    let name = self.string();
                    self.expect(":");
                    members.push((name, self.value()));
                    if self.eat("}") {
                        break;
                    }
                    self.expect(",");
                }
            }
            Json::Object(members)
        } else {
            self.number()
        }
    }

    fn number(&mut self) -> Json {
        let rest = self.rest();
        let len = rest
            .find(|c: char| !matches!(c, '0'..='9' | '-' | '+' | '.' | 'e' | 'E'))
            .unwrap_or(rest.len());
        let number = rest[..len]
            .parse()
            .unwrap_or_else(|_| panic!("expected a value at byte {}", self.at));
        self.at += len;
        Json::Number(number)
    }

    fn string(&mut self) -> String {
        assert!(
            self.rest().starts_with('"'),
            "expected a string at byte {}",
            self.at
        );
        self.at += 1;
        let mut out = String::new();
        loop {
            let c = self.rest().chars().next().expect("unterminated string");
            self.at += c.len_utf8();
            match c {
                '"' => return out,
                '\\' => {
                    let escape = self.rest().chars().next().expect("unterminated escape");
                    self.at += 1;
                    match escape {
                        '"' | '\\' | '/' => out.push(escape),
                        'b' => out.push('\u{8}'),
                        'f' => out.push('\u{c}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let mut unit = self.hex4();
                            if (0xD800..0xDC00).contains(&unit) {
                                self.expect("\\u");
                                let low = self.hex4();
                                unit = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
                            }
                            out.push(char::from_u32(unit).expect("a scalar value"));
                        }
                        other => panic!("unknown escape \\{other} at byte {}", self.at),
                    }
                }
                c => out.push(c),
            }
        }
    }

    fn hex4(&mut self) -> u32 {
        let digits = &self.rest()[..4];
        self.at += 4;
        u32::from_str_radix(digits, 16).expect("four hex digits")
    }
}
