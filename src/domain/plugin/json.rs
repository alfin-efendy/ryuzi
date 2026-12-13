//! JSON as the comparator's runtime parses a plugin's files (JavaScriptCore's `JSON.parse`): what
//! it accepts, and its words for why a text is not JSON. Measured for 84 manifests in evidence
//! 2d8470be-a9e6-41ba-8299-52f8784963d2 (batch A), whose two runs agreed. Where the words would
//! hold a lone UTF-16 surrogate, they leave it out, as the comparator's display of an error does.

use serde_json::{Map, Number, Value};

/// The longest identifier an error quotes whole; a longer one is cut and ends with "...".
const QUOTED_IDENTIFIER: usize = 200;

/// The value of `text`, or the engine's words for the first place it is not JSON.
pub fn parse(text: &str) -> Result<Value, String> {
    let mut lexer = Lexer {
        text: text.chars().collect(),
        at: 0,
    };
    let mut open: Vec<Open> = Vec::new();
    let mut token = lexer.next()?;
    'value: loop {
        let mut value = match token {
            Token::LBrace => match lexer.next()? {
                Token::RBrace => Value::Object(Map::new()),
                Token::String(key) => {
                    token = colon_then_next(&mut lexer)?;
                    open.push(Open::Object(Map::new(), key));
                    continue 'value;
                }
                _ => return Err("Expected '}'".into()),
            },
            Token::LBracket => {
                token = lexer.next()?;
                if token == Token::RBracket {
                    Value::Array(Vec::new())
                } else {
                    open.push(Open::Array(Vec::new()));
                    continue 'value;
                }
            }
            Token::String(text) => Value::String(text),
            Token::Number(number) => number,
            Token::True => Value::Bool(true),
            Token::False => Value::Bool(false),
            Token::Null => Value::Null,
            Token::Identifier(name) => return Err(unexpected_identifier(&name)),
            Token::End => return Err("Unexpected EOF".into()),
            Token::Punctuation(mark) => return Err(format!("Unexpected token '{mark}'")),
            Token::RBrace => return Err("Unexpected token '}'".into()),
            Token::RBracket => return Err("Unexpected token ']'".into()),
            Token::Colon => return Err("Unexpected token ':'".into()),
            Token::Comma => return Err("Unexpected token ','".into()),
        };
        token = lexer.next()?;
        // Hand the finished value to the object or array that holds it, closing those it ends.
        loop {
            match open.last_mut() {
                None if token == Token::End => return Ok(value),
                None => return Err("Unable to parse JSON string".into()),
                Some(Open::Object(members, key)) => {
                    members.insert(std::mem::take(key), value);
                    match token {
                        Token::Comma => {
                            let Token::String(next) = lexer.next()? else {
                                return Err("Property name must be a string literal".into());
                            };
                            *key = next;
                            token = colon_then_next(&mut lexer)?;
                            continue 'value;
                        }
                        Token::RBrace => {}
                        _ => return Err("Expected '}'".into()),
                    }
                }
                Some(Open::Array(items)) => {
                    items.push(value);
                    match token {
                        Token::Comma => {
                            token = lexer.next()?;
                            if token == Token::RBracket {
                                return Err(
                                    "Unexpected comma at the end of array expression".into()
                                );
                            }
                            continue 'value;
                        }
                        Token::RBracket => {}
                        _ => return Err("Expected ']'".into()),
                    }
                }
            }
            value = match open.pop() {
                Some(Open::Object(members, _)) => Value::Object(members),
                Some(Open::Array(items)) => Value::Array(items),
                None => unreachable!("a closing token closes an open value"),
            };
            token = lexer.next()?;
        }
    }
}

/// An object or array still open, with what it holds so far; an object also holds the name of
/// the member whose value comes next.
enum Open {
    Object(Map<String, Value>, String),
    Array(Vec<Value>),
}

/// After a member's name: the colon, then the token that starts its value.
fn colon_then_next(lexer: &mut Lexer) -> Result<Token, String> {
    if lexer.next()? != Token::Colon {
        return Err("Expected ':' before value in object property definition".into());
    }
    lexer.next()
}

fn unexpected_identifier(name: &str) -> String {
    match name.get(..QUOTED_IDENTIFIER) {
        Some(head) if name.len() > QUOTED_IDENTIFIER => {
            format!("Unexpected identifier \"{head}...\"")
        }
        _ => format!("Unexpected identifier \"{name}\""),
    }
}

#[derive(Debug, PartialEq)]
enum Token {
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Colon,
    Comma,
    /// `(`, `)`, `.`, `=` or `;`: tokens of the engine's other grammar, never JSON.
    Punctuation(char),
    String(String),
    Number(Value),
    True,
    False,
    Null,
    /// Letters, digits, `_` and `$`, starting with a letter, `_` or `$`.
    Identifier(String),
    End,
}

struct Lexer {
    text: Vec<char>,
    at: usize,
}

impl Lexer {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.text.get(self.at + ahead).copied()
    }

    /// The next token after JSON whitespace, or the engine's words for one that is not a token.
    fn next(&mut self) -> Result<Token, String> {
        while matches!(self.peek(0), Some(' ' | '\t' | '\n' | '\r')) {
            self.at += 1;
        }
        let Some(c) = self.peek(0) else {
            return Ok(Token::End);
        };
        let single = match c {
            '{' => Some(Token::LBrace),
            '}' => Some(Token::RBrace),
            '[' => Some(Token::LBracket),
            ']' => Some(Token::RBracket),
            ':' => Some(Token::Colon),
            ',' => Some(Token::Comma),
            '(' | ')' | '.' | '=' | ';' => Some(Token::Punctuation(c)),
            _ => None,
        };
        if let Some(token) = single {
            self.at += 1;
            return Ok(token);
        }
        match c {
            '"' => self.string(),
            '\'' => Err("Single quotes (') are not allowed in JSON".into()),
            '-' | '0'..='9' => self.number(),
            'a'..='z' | 'A'..='Z' | '_' | '$' => Ok(self.word()),
            _ => Err(format!("Unrecognized token '{}'", bmp(c))),
        }
    }

    /// `true`, `false` or `null` where their letters stand, even when more letters follow;
    /// otherwise an identifier.
    fn word(&mut self) -> Token {
        for (word, token) in [
            ("true", Token::True),
            ("false", Token::False),
            ("null", Token::Null),
        ] {
            let len = word.len();
            if self.text.len() >= self.at + len
                && self.text[self.at..self.at + len]
                    .iter()
                    .copied()
                    .eq(word.chars())
            {
                self.at += len;
                return token;
            }
        }
        let start = self.at;
        while matches!(self.peek(0), Some(c) if c.is_ascii_alphanumeric() || c == '_' || c == '$') {
            self.at += 1;
        }
        Token::Identifier(self.text[start..self.at].iter().collect())
    }

    /// A number: `-`, then `0` or digits, then a fraction, then an exponent. An exponent marker
    /// without digits after it is not part of the number (measured: `1e}` and `1E+}` fail at the
    /// marker, not in the number).
    fn number(&mut self) -> Result<Token, String> {
        let start = self.at;
        if self.peek(0) == Some('-') {
            self.at += 1;
        }
        match self.peek(0) {
            Some('0') => self.at += 1,
            Some('1'..='9') => self.digits(),
            _ => return Err("Invalid number".into()),
        }
        if self.peek(0) == Some('.') {
            self.at += 1;
            if !matches!(self.peek(0), Some('0'..='9')) {
                return Err("Invalid digits after decimal point".into());
            }
            self.digits();
        }
        if matches!(self.peek(0), Some('e' | 'E')) {
            let sign = usize::from(matches!(self.peek(1), Some('+' | '-')));
            if matches!(self.peek(1 + sign), Some('0'..='9')) {
                self.at += 1 + sign;
                self.digits();
            }
        }
        let text: String = self.text[start..self.at].iter().collect();
        let number = text
            .parse::<i64>()
            .ok()
            .map(Number::from)
            .or_else(|| text.parse::<f64>().ok().and_then(Number::from_f64));
        // A number beyond the double range is Infinity to the engine, which JSON has no value for.
        Ok(Token::Number(number.map_or(Value::Null, Value::Number)))
    }

    fn digits(&mut self) {
        while matches!(self.peek(0), Some('0'..='9')) {
            self.at += 1;
        }
    }

    /// A string after its opening quote. Escaped UTF-16 units are joined as the engine joins
    /// them; a lone surrogate becomes U+FFFD.
    fn string(&mut self) -> Result<Token, String> {
        self.at += 1;
        let mut units: Vec<u16> = Vec::new();
        loop {
            let Some(c) = self.peek(0) else {
                return Err("Unterminated string".into());
            };
            self.at += 1;
            match c {
                '"' => return Ok(Token::String(String::from_utf16_lossy(&units))),
                '\\' => {
                    let Some(escape) = self.peek(0) else {
                        return Err("Unterminated string".into());
                    };
                    let unit = match escape {
                        '"' | '\\' | '/' => escape as u16,
                        'b' => 0x08,
                        'f' => 0x0C,
                        'n' => 0x0A,
                        'r' => 0x0D,
                        't' => 0x09,
                        'u' => self.unicode_escape()?,
                        _ => return Err(format!("Invalid escape character {}", bmp(escape))),
                    };
                    if escape != 'u' {
                        self.at += 1;
                    }
                    units.push(unit);
                }
                c if c < ' ' => return Err("Unterminated string".into()),
                c => units.extend(c.encode_utf16(&mut [0; 2]).iter()),
            }
        }
    }

    /// The unit of a `\uXXXX` escape whose `u` is next. The engine counts and quotes UTF-16
    /// units: it needs five from the `u` on, and quotes those five when they are not hex digits.
    fn unicode_escape(&mut self) -> Result<u16, String> {
        let mut window = String::new();
        let mut units = 0;
        for c in &self.text[self.at..] {
            if units == 5 {
                break;
            }
            let len = c.len_utf16();
            if units + len <= 5 {
                window.push(*c);
            }
            units += len;
        }
        if units < 5 {
            return Err("\\u must be followed by 4 hex digits".into());
        }
        let digits: String = window.chars().skip(1).collect();
        match u16::from_str_radix(&digits, 16) {
            Ok(unit) if digits.len() == 4 && digits.chars().all(|c| c.is_ascii_hexdigit()) => {
                self.at += 5;
                Ok(unit)
            }
            _ => Err(format!("\"\\{window}\" is not a valid unicode escape")),
        }
    }
}

/// `c` as the engine's words show it: a character outside the BMP is a lone high surrogate
/// there, which the comparator's display leaves out.
fn bmp(c: char) -> String {
    if c.len_utf16() == 1 {
        c.to_string()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(text: &str) -> String {
        parse(text).expect_err(text)
    }

    /// Batch A of evidence 2d8470be-a9e6-41ba-8299-52f8784963d2: each manifest and the words of
    /// the comparator's plugin_errors, before its display rule.
    #[test]
    fn the_measured_manifests_fail_with_the_engines_words() {
        let identifier = "a".repeat(201);
        let cut = format!("Unexpected identifier \"{}...\"", "a".repeat(200));
        let whole = format!("Unexpected identifier \"{}\"", "a".repeat(200));
        let cases: Vec<(&str, &str)> = vec![
            ("{\n  ", "Expected '}'"),
            ("{", "Expected '}'"),
            ("", "Unexpected EOF"),
            ("{ \"name\": \"c10-plugin\"", "Expected '}'"),
            (
                "{ \"name\" ",
                "Expected ':' before value in object property definition",
            ),
            ("{ \"name\": ", "Unexpected EOF"),
            ("x", "Unexpected identifier \"x\""),
            (
                "{ \"name\": \"c10-plugin\", }",
                "Property name must be a string literal",
            ),
            ("[", "Unexpected EOF"),
            ("{\"name\": tru}", "Unexpected identifier \"tru\""),
            ("{\"name\": \"c10-plugin\"}}", "Unable to parse JSON string"),
            (
                "{ \"name\": \"c10-plugin\", \n",
                "Property name must be a string literal",
            ),
            (
                "{\n  \"name\": \"c10-plugin\"\n  \"version\": \"0.0.1\"\n}\n",
                "Expected '}'",
            ),
            (
                "{\"name\": \"c10-plugin\", \"version\" \"0.0.1\"}",
                "Expected ':' before value in object property definition",
            ),
            (
                "{\"name\": \"c10-plugin\", 1: 2}",
                "Property name must be a string literal",
            ),
            ("[1, 2", "Expected ']'"),
            ("[1,]", "Unexpected comma at the end of array expression"),
            ("[1 2]", "Expected ']'"),
            ("]", "Unexpected token ']'"),
            ("}", "Unexpected token '}'"),
            (":", "Unexpected token ':'"),
            (",", "Unexpected token ','"),
            ("(", "Unexpected token '('"),
            (")", "Unexpected token ')'"),
            (".", "Unexpected token '.'"),
            ("=", "Unexpected token '='"),
            (";", "Unexpected token ';'"),
            ("#", "Unrecognized token '#'"),
            (
                "{'name': 'c10-plugin'}",
                "Single quotes (') are not allowed in JSON",
            ),
            ("{\"name\": \"c10\u{1}plugin\"}", "Unterminated string"),
            ("{\"name\": \"c10-plugin", "Unterminated string"),
            ("{\"name\": \"c10\\qplugin\"}", "Invalid escape character q"),
            ("\"\\u12\"", "\\u must be followed by 4 hex digits"),
            (
                "{\"name\": \"\\u12\"}",
                "\"\\u12\"}\" is not a valid unicode escape",
            ),
            ("{\"version\": -}", "Invalid number"),
            ("{\"version\": 1.}", "Invalid digits after decimal point"),
            ("{\"version\": 1e}", "Expected '}'"),
            ("{\"version\": 1E+}", "Expected '}'"),
            ("{\"version\": 01}", "Expected '}'"),
            ("01", "Unable to parse JSON string"),
            (
                "{\"name\": \"c10-plugin\"} x",
                "Unable to parse JSON string",
            ),
            ("{\"name\": \"c10-plugin\"} #", "Unrecognized token '#'"),
            ("nul", "Unexpected identifier \"nul\""),
            ("True", "Unexpected identifier \"True\""),
            ("\u{E9}", "Unrecognized token '\u{E9}'"),
            ("\u{FEFF}{}", "Unrecognized token '\u{FEFF}'"),
            ("{\"version\": NaN}", "Unexpected identifier \"NaN\""),
            ("  \n", "Unexpected EOF"),
            (
                "{\"name\": \"c10-plugin\",,}",
                "Property name must be a string literal",
            ),
            (
                "{\"name\"; \"c10-plugin\"}",
                "Expected ':' before value in object property definition",
            ),
            ("{\"name\": [\"a\", \"b\"}", "Expected ']'"),
            ("\u{C}{}", "Unrecognized token '\u{C}'"),
            ("\u{A0}{}", "Unrecognized token '\u{A0}'"),
            ("{\"version\": .5}", "Unexpected token '.'"),
            ("{\"version\": +1}", "Unrecognized token '+'"),
            ("{\"name\": \"\\x41\"}", "Invalid escape character x"),
            ("{\"name\": \"c10-plugin\"}{", "Unable to parse JSON string"),
            ("nulll", "Unable to parse JSON string"),
            ("{\"name\": truex}", "Expected '}'"),
            ("{\"name\": 1 #}", "Unrecognized token '#'"),
            (&identifier, &cut),
            (&identifier[1..], &whole),
            ("\u{1F600}", "Unrecognized token ''"),
            ("{name: \"c10-plugin\"}", "Expected '}'"),
            (
                "{\"name\": \"c10-plugin\", version: \"0.0.1\"}",
                "Property name must be a string literal",
            ),
            ("[,]", "Unexpected token ','"),
            ("[1,", "Unexpected EOF"),
            ("{\"a\": {\"b\": 1}", "Expected '}'"),
            (
                "\"\\u\u{1B}[0m\"",
                "\"\\u\u{1B}[0m\" is not a valid unicode escape",
            ),
            ("{\"name\": \"\\ \"}", "Invalid escape character  "),
            ("\"abc\\", "Unterminated string"),
            ("1e", "Unable to parse JSON string"),
            ("{\"version\": 1e-}", "Expected '}'"),
            ("{\"version\": 1.5e}", "Expected '}'"),
            (
                "{\"name\": \"c10-plugin\", \"version\": \"0.0.1\"};",
                "Unable to parse JSON string",
            ),
            ("x$y_z9-", "Unexpected identifier \"x$y_z9\""),
            ("?", "Unrecognized token '?'"),
            ("$", "Unexpected identifier \"$\""),
            ("\"\\\u{1F600}\"", "Invalid escape character "),
            ("{\"name\": \"c10\tplugin\"}", "Unterminated string"),
        ];
        for (text, expected) in cases {
            assert_eq!(error(text), expected, "{text:?}");
        }
    }

    /// The manifests of the same batch that the engine accepts, Ryuzi's JSON reader not: a lone
    /// surrogate escape, a number beyond the double range, and deep nesting.
    #[test]
    fn what_the_engine_accepts_parses() {
        let deep = format!(
            "{{\"name\": \"c10-plugin\", \"version\": \"0.0.1\", \"x\": {}{}}}",
            "[".repeat(200),
            "]".repeat(200)
        );
        for text in [
            "{\"name\": \"c10-plugin\", \"version\": \"0.0.1\", \"description\": \"\\ud800\"}",
            "{\"name\": \"c10-plugin\", \"version\": \"0.0.1\", \"x\": 1e400}",
            "{\"name\": \"c10-plugin\", \"version\": \"0.0.1\", \"x\": 1e+5}",
            "\t{\"name\": \"c10-plugin\", \"version\": \"0.0.1\"}",
            "{\"name\": \"c10\u{7F}plugin\", \"version\": \"0.0.1\"}",
            &deep,
        ] {
            let value = parse(text).unwrap_or_else(|error| panic!("{text:?}: {error}"));
            assert_eq!(value["version"], "0.0.1", "{text:?}");
        }
        let escaped = parse("[\"\\ud83d\\ude00\\u0041\\n\", -0.5, 12, true, false, null, {}]");
        assert_eq!(
            escaped.unwrap(),
            serde_json::json!(["\u{1F600}A\n", -0.5, 12, true, false, null, {}])
        );
        assert_eq!(
            parse("{\"a\": 1, \"a\": 2}").unwrap(),
            serde_json::json!({"a": 2})
        );
    }
}
