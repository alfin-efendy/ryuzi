//! Adding a member to a JSON file with comments, as the comparator edits an editor's settings and
//! key bindings: the member goes after the container's last one, in compact JSON, and the lines
//! the insertion touches are then formatted again with `tab` spaces a level, their first line's
//! level taken from its leading spaces (fixtures/terminal/terminal-setup-120x40.json, the
//! vscode, vscode-existing and zed-existing cases). The rest of the file stays as it was.

use serde_json::{Map, Value};

/// A step from a container to one of its members.
#[derive(Debug, Clone, Copy)]
pub enum Step<'a> {
    Key(&'a str),
    Index(usize),
}

/// A parsed value with the byte range it takes in the text.
#[derive(Debug, Clone)]
struct Node {
    start: usize,
    end: usize,
    value: Value,
    /// An object's members with their keys, or an array's items.
    members: Vec<(Option<String>, Node)>,
}

/// The value of `text`, read with comments and trailing commas allowed; `None` when it is not
/// one JSON value.
pub fn parse(text: &str) -> Option<Value> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    Parser::new(text).document().map(|node| node.value)
}

/// Add a member at the end of the container, replacing an existing property in place.
/// Return `None` when the document or the path is invalid.
pub fn insert(
    text: &str,
    path: &[Step],
    key: Option<&str>,
    value: &Value,
    tab: usize,
) -> Option<String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut node = &Parser::new(text).document()?;
    for step in path {
        node = match (step, &node.value) {
            (Step::Key(name), Value::Object(_)) => {
                &node
                    .members
                    .iter()
                    .rev()
                    .find(|(member, _)| member.as_deref() == Some(*name))?
                    .1
            }
            (Step::Index(index), Value::Array(_)) => &node.members.get(*index)?.1,
            _ => return None,
        };
    }
    let compact = serde_json::to_string(value).ok()?;
    let member = match (&node.value, key) {
        (Value::Object(_), Some(key)) => {
            if let Some((_, old)) = node
                .members
                .iter()
                .find(|(name, _)| name.as_deref() == Some(key))
            {
                let mut edited = text.to_owned();
                edited.replace_range(old.start..old.end, &compact);
                return Some(edited);
            }
            format!("{}: {compact}", Value::from(key))
        }
        (Value::Array(_), None) => compact,
        _ => return None,
    };
    let (offset, content) = match node.members.last() {
        None => (node.start + 1, member),
        Some((_, last)) => (last.end, format!(",{member}")),
    };
    let mut edited = String::with_capacity(text.len() + content.len());
    edited.push_str(&text[..offset]);
    edited.push_str(&content);
    edited.push_str(&text[offset..]);
    let mut begin = offset;
    while begin > 0 && !is_eol(edited.as_bytes()[begin - 1]) {
        begin -= 1;
    }
    let mut end = offset + content.len();
    while end < edited.len() && !is_eol(edited.as_bytes()[end]) {
        end += 1;
    }
    Some(format_lines(&edited, begin, end, tab))
}

fn is_eol(byte: u8) -> bool {
    byte == b'\n' || byte == b'\r'
}

/// The line end the document uses first, or LF.
fn eol(text: &str) -> &'static str {
    match text.find(['\r', '\n']) {
        Some(at) if text[at..].starts_with("\r\n") => "\r\n",
        Some(at) if text[at..].starts_with('\r') => "\r",
        _ => "\n",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    OpenBrace,
    CloseBrace,
    OpenBracket,
    CloseBracket,
    Comma,
    Colon,
    String,
    Literal,
    LineComment,
    BlockComment,
    Space,
    LineBreak,
    Unknown,
    End,
}

/// Splits text into tokens with their byte ranges.
struct Scanner<'a> {
    text: &'a str,
    at: usize,
}

impl Scanner<'_> {
    fn scan(&mut self) -> (Token, usize, usize) {
        let bytes = self.text.as_bytes();
        let start = self.at;
        let Some(&byte) = bytes.get(start) else {
            return (Token::End, start, start);
        };
        let token = match byte {
            b'{' => Token::OpenBrace,
            b'}' => Token::CloseBrace,
            b'[' => Token::OpenBracket,
            b']' => Token::CloseBracket,
            b',' => Token::Comma,
            b':' => Token::Colon,
            b'\r' if bytes.get(start + 1) == Some(&b'\n') => {
                self.at += 1;
                Token::LineBreak
            }
            b'\r' | b'\n' => Token::LineBreak,
            b' ' | b'\t' => {
                while matches!(bytes.get(self.at + 1), Some(b' ' | b'\t')) {
                    self.at += 1;
                }
                Token::Space
            }
            b'"' => {
                let mut at = start + 1;
                while at < bytes.len() && bytes[at] != b'"' && !is_eol(bytes[at]) {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                if bytes.get(at) != Some(&b'"') {
                    self.at = at.min(bytes.len());
                    return (Token::Unknown, start, self.at);
                }
                self.at = at;
                Token::String
            }
            b'/' if bytes.get(start + 1) == Some(&b'/') => {
                let mut at = start;
                while at < bytes.len() && !is_eol(bytes[at]) {
                    at += 1;
                }
                self.at = at - 1;
                Token::LineComment
            }
            b'/' if bytes.get(start + 1) == Some(&b'*') => {
                match self.text[start + 2..].find("*/") {
                    Some(at) => self.at = start + 2 + at + 1,
                    None => {
                        self.at = bytes.len();
                        return (Token::Unknown, start, self.at);
                    }
                }
                Token::BlockComment
            }
            b'-' | b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' => {
                while matches!(
                    bytes.get(self.at + 1),
                    Some(b'-' | b'+' | b'.' | b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z')
                ) {
                    self.at += 1;
                }
                match &self.text[start..=self.at] {
                    "true" | "false" | "null" => Token::Literal,
                    word if word.parse::<f64>().is_ok() => Token::Literal,
                    _ => Token::Unknown,
                }
            }
            _ => Token::Unknown,
        };
        self.at += 1;
        (token, start, self.at)
    }
}

/// A reader of one JSON value, skipping spaces and comments and allowing trailing commas.
struct Parser<'a> {
    scanner: Scanner<'a>,
    token: (Token, usize, usize),
}

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Parser<'a> {
        let mut parser = Parser {
            scanner: Scanner { text, at: 0 },
            token: (Token::End, 0, 0),
        };
        parser.next();
        parser
    }

    fn next(&mut self) {
        loop {
            self.token = self.scanner.scan();
            if !matches!(
                self.token.0,
                Token::Space | Token::LineBreak | Token::LineComment | Token::BlockComment
            ) {
                return;
            }
        }
    }

    fn document(&mut self) -> Option<Node> {
        let node = self.value()?;
        (self.token.0 == Token::End).then_some(node)
    }

    fn value(&mut self) -> Option<Node> {
        let (token, start, end) = self.token;
        let text = self.scanner.text;
        match token {
            Token::String | Token::Literal => {
                self.next();
                let value = serde_json::from_str(&text[start..end]).ok()?;
                Some(Node {
                    start,
                    end,
                    value,
                    members: Vec::new(),
                })
            }
            Token::OpenBrace => {
                self.next();
                let mut members = Vec::new();
                let mut object = Map::new();
                while self.token.0 != Token::CloseBrace {
                    let (token, key_start, key_end) = self.token;
                    if token != Token::String {
                        return None;
                    }
                    let key: String = serde_json::from_str(&text[key_start..key_end]).ok()?;
                    self.next();
                    if self.token.0 != Token::Colon {
                        return None;
                    }
                    self.next();
                    let value = self.value()?;
                    object.insert(key.clone(), value.value.clone());
                    members.push((Some(key), value));
                    match self.token.0 {
                        Token::Comma => self.next(),
                        Token::CloseBrace => {}
                        _ => return None,
                    }
                }
                let end = self.token.2;
                self.next();
                Some(Node {
                    start,
                    end,
                    value: Value::Object(object),
                    members,
                })
            }
            Token::OpenBracket => {
                self.next();
                let mut members = Vec::new();
                while self.token.0 != Token::CloseBracket {
                    let value = self.value()?;
                    members.push((None, value));
                    match self.token.0 {
                        Token::Comma => self.next(),
                        Token::CloseBracket => {}
                        _ => return None,
                    }
                }
                let end = self.token.2;
                self.next();
                let items = members.iter().map(|(_, node)| node.value.clone()).collect();
                Some(Node {
                    start,
                    end,
                    value: Value::Array(items),
                    members,
                })
            }
            _ => None,
        }
    }
}

/// `text` with the lines from `begin` to `end` formatted: a line break and the level's indent
/// after an opening bracket, a comma and before a closing one, one space after a colon, none
/// before it or a comma, and the first line's own indent rounded down to whole levels.
fn format_lines(text: &str, begin: usize, end: usize, tab: usize) -> String {
    let eol = eol(text);
    let unit = " ".repeat(tab);
    let part = &text[begin..end];
    let leading: usize = part
        .bytes()
        .take_while(|byte| matches!(byte, b' ' | b'\t'))
        .map(|byte| if byte == b'\t' { tab } else { 1 })
        .sum();
    let initial = leading / tab;
    let mut scanner = Scanner { text: part, at: 0 };
    let mut breaks = false;
    let mut scan = |breaks: &mut bool| loop {
        let token = scanner.scan();
        match token.0 {
            Token::Space => {}
            Token::LineBreak => *breaks = true,
            _ => return token,
        }
    };
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut level = 0usize;
    let mut first = scan(&mut breaks);
    if first.0 != Token::End {
        edits.push((0, first.1, unit.repeat(initial)));
    }
    let mut error = false;
    while first.0 != Token::End && !error {
        let mut first_end = first.2;
        breaks = false;
        let mut second = scan(&mut breaks);
        let indent = |level: usize| format!("{eol}{}", unit.repeat(initial + level));
        let mut replace = String::new();
        let mut needs_break = false;
        while !breaks && matches!(second.0, Token::LineComment | Token::BlockComment) {
            edits.push((first_end, second.1, " ".into()));
            first_end = second.2;
            needs_break = second.0 == Token::LineComment;
            replace = if needs_break {
                indent(level)
            } else {
                String::new()
            };
            second = scan(&mut breaks);
        }
        match (second.0, first.0) {
            (Token::CloseBrace, open) | (Token::CloseBracket, open)
                if matches!(open, Token::OpenBrace | Token::OpenBracket)
                    && (second.0 == Token::CloseBrace) == (open == Token::OpenBrace) => {}
            (Token::CloseBrace | Token::CloseBracket, _) => {
                level = level.saturating_sub(1);
                replace = indent(level);
            }
            (_, Token::OpenBrace | Token::OpenBracket) => {
                level += 1;
                replace = indent(level);
            }
            (_, Token::Comma | Token::LineComment) => replace = indent(level),
            (_, Token::BlockComment) if breaks => replace = indent(level),
            (_, Token::BlockComment | Token::Colon) if !needs_break => replace = " ".into(),
            (Token::Colon, Token::String) if !needs_break => replace = String::new(),
            (next, Token::Literal | Token::String | Token::CloseBrace | Token::CloseBracket) => {
                if matches!(next, Token::LineComment | Token::BlockComment) && !needs_break {
                    replace = " ".into();
                } else if first.0 != Token::String && !matches!(next, Token::Comma | Token::End) {
                    error = true;
                }
            }
            (_, Token::Unknown) => error = true,
            _ => {}
        }
        if breaks && matches!(second.0, Token::LineComment | Token::BlockComment) {
            replace = indent(level);
        }
        if second.0 == Token::End {
            replace = String::new();
        }
        if !error {
            edits.push((first_end, second.1, replace));
        }
        first = second;
    }
    let mut formatted = part.to_owned();
    for (start, end, content) in edits.into_iter().rev() {
        if formatted[start..end] != content {
            formatted.replace_range(start..end, &content);
        }
    }
    format!("{}{formatted}{}", &text[..begin], &text[end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binding() -> Value {
        serde_json::json!({
            "key": "shift+enter",
            "command": "workbench.action.terminal.sendSequence",
            "args": { "text": "\u{1b}\r" },
            "when": "terminalFocus"
        })
    }

    #[test]
    fn a_member_added_to_an_empty_container_is_indented_one_level() {
        assert_eq!(
            insert("{}", &[], Some("a"), &Value::from(3), 4).unwrap(),
            "{\n    \"a\": 3\n}"
        );
        assert_eq!(
            insert("[]", &[], None, &binding(), 4).unwrap(),
            "[\n    {\n        \"key\": \"shift+enter\",\n        \"command\": \"workbench.action.terminal.sendSequence\",\n        \"args\": {\n            \"text\": \"\\u001b\\r\"\n        },\n        \"when\": \"terminalFocus\"\n    }\n]"
        );
    }

    #[test]
    fn only_the_lines_of_the_insertion_are_formatted_again() {
        let settings = "{\n  \"editor.fontSize\": 14\n}\n";
        assert_eq!(
            insert(settings, &[], Some("b"), &Value::from("off"), 4).unwrap(),
            "{\n\"editor.fontSize\": 14,\n\"b\": \"off\"\n}\n"
        );
        let four = "{\n    \"a\": 3\n}";
        assert_eq!(
            insert(four, &[], Some("b"), &Value::from("off"), 4).unwrap(),
            "{\n    \"a\": 3,\n    \"b\": \"off\"\n}"
        );
    }

    #[test]
    fn the_formatting_keeps_line_comments_and_the_files_line_ends() {
        let text = "{\r\n  // size\r\n  \"a\": 1 // one\r\n}";
        assert_eq!(
            insert(text, &[], Some("b"), &Value::from(2), 2).unwrap(),
            "{\r\n  // size\r\n  \"a\": 1,\r\n  \"b\": 2 // one\r\n}"
        );
    }

    #[test]
    fn a_path_leads_to_a_nested_container_and_a_wrong_one_to_none() {
        let keymap = "[\n  {\n    \"context\": \"Terminal\",\n    \"bindings\": {}\n  }\n]\n";
        let edited = insert(
            keymap,
            &[Step::Index(0), Step::Key("bindings")],
            Some("shift-enter"),
            &Value::from(1),
            2,
        )
        .unwrap();
        assert_eq!(
            edited,
            "[\n  {\n    \"context\": \"Terminal\",\n    \"bindings\": {\n      \"shift-enter\": 1\n    }\n  }\n]\n"
        );
        assert!(insert(keymap, &[Step::Key("x")], None, &Value::Null, 2).is_none());
        assert!(insert("{\"a\": }", &[], Some("b"), &Value::Null, 2).is_none());
    }

    #[test]
    fn comments_and_trailing_commas_parse() {
        assert_eq!(
            parse("// c\n[1, /* two */ 2,]").unwrap(),
            serde_json::json!([1, 2])
        );
        assert!(parse("[1 2]").is_none());
    }
}
