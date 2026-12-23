//! The agent() calls of a workflow script as its review lists them before it runs (F12 R66;
//! ticket 53): a tolerant scan of the body's text, not a parse, as the reference's review makes
//! one (chunk-9sxvdk0x.js `Vt`). Nothing of it decides what may run.

#[cfg(test)]
mod tests;

/// The most characters the scan looks ahead for the end of a prompt, a condition or a loop's
/// statement (`ae`).
const WINDOW: usize = 5000;
/// The most characters of a prompt kept (`rs`), and of a loop's condition.
const PROMPT: usize = 100;
const CONDITION: usize = 40;

/// How the calls of a group are made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// One after another.
    Step,
    /// Inside a parallel() call.
    Parallel,
    /// Inside a loop, with its condition when one was read.
    Loop(Option<String>),
}

/// Calls of one kind that stand together, with their prompts in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub kind: Kind,
    pub prompts: Vec<String>,
}

/// The groups of the calls of `body`, the script after its `meta` statement.
pub fn groups(body: &str) -> Vec<Group> {
    let text = Text(body.chars().collect());
    let end = text.0.len();
    let mut groups: Vec<Group> = Vec::new();
    let (mut braces, mut parens) = (0i64, 0i64);
    // A loop whose head was read and whose body did not open yet: its condition, and where its
    // one statement ends when it has no block.
    let mut head: Option<Option<String>> = None;
    let mut statement: Option<usize> = None;
    // The open loop blocks, by their brace depth, and the open parallel() calls, by the depth of
    // their parenthesis.
    let mut loops: Vec<(i64, Option<String>)> = Vec::new();
    let mut parallels: Vec<i64> = Vec::new();
    let mut at = 0;
    while at < end {
        if statement.is_some_and(|last| at >= last) {
            (head, statement) = (None, None);
        }
        let c = text.0[at];
        match c {
            '/' if text.at(at + 1) == Some('/') => {
                while at < end && text.0[at] != '\n' {
                    at += 1;
                }
            }
            '/' if text.at(at + 1) == Some('*') => {
                at += 2;
                while at < end && !(text.0[at] == '*' && text.at(at + 1) == Some('/')) {
                    at += 1;
                }
                at += 1;
            }
            '"' | '\'' | '`' => at = text.close(at),
            '{' => {
                braces += 1;
                if parens == 0 {
                    if let Some(condition) = head.take() {
                        loops.push((braces, condition));
                        statement = None;
                    }
                }
            }
            '}' => {
                if loops.last().is_some_and(|(depth, _)| *depth == braces) {
                    loops.pop();
                }
                braces -= 1;
            }
            '(' => parens += 1,
            ')' => {
                if parallels.last() == Some(&parens) {
                    parallels.pop();
                }
                parens -= 1;
                if head.is_some() && parens == 0 && statement.is_none() {
                    let limit = end.min(at + 1 + WINDOW);
                    let next = text.after_space(at + 1, limit);
                    if text.at(next) != Some('{') {
                        statement = text.statement_end(next, end.min(next + WINDOW));
                    }
                }
            }
            'w' | 'f' if parens == 0 => {
                let (word, first_part) = match c {
                    'w' => ("while", false),
                    _ => ("for", true),
                };
                if text.word(at, word) && !text.ident(at + word.len()) {
                    let open = (at..end).find(|&i| text.0[i] == '(');
                    if let Some(open) = open.filter(|open| open - at <= WINDOW) {
                        head = Some(text.condition(open, first_part));
                        statement = None;
                    }
                }
            }
            'p' if text.word(at, "parallel(") => {
                parallels.push(parens + 1);
                at += 7;
            }
            'a' if text.word(at, "agent") => {
                let open = text.after_space(at + 5, end);
                if text.at(open) == Some('(') {
                    let kind = match (&head, loops.last()) {
                        _ if !parallels.is_empty() => Kind::Parallel,
                        (Some(condition), _) => Kind::Loop(condition.clone()),
                        (None, Some((_, condition))) => Kind::Loop(condition.clone()),
                        (None, None) => Kind::Step,
                    };
                    let prompt = text.prompt(open + 1);
                    match groups.last_mut().filter(|group| group.kind == kind) {
                        Some(group) => group.prompts.push(prompt),
                        None => groups.push(Group {
                            kind,
                            prompts: vec![prompt],
                        }),
                    }
                }
            }
            _ => {}
        }
        at += 1;
    }
    groups
}

/// The characters of a body.
struct Text(Vec<char>);

impl Text {
    fn at(&self, at: usize) -> Option<char> {
        self.0.get(at).copied()
    }

    /// Whether `word` starts at `at` and no identifier runs into it.
    fn word(&self, at: usize, word: &str) -> bool {
        let starts = word
            .chars()
            .enumerate()
            .all(|(n, c)| self.at(at + n) == Some(c));
        starts && (at == 0 || !self.ident(at - 1))
    }

    fn ident(&self, at: usize) -> bool {
        self.at(at)
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
    }

    /// The first place from `at`, before `limit`, that is not white space.
    fn after_space(&self, mut at: usize, limit: usize) -> usize {
        while at < limit && self.0[at].is_whitespace() {
            at += 1;
        }
        at
    }

    /// Where the string that opens at `open` closes, or the end.
    fn close(&self, open: usize) -> usize {
        let quote = self.0[open];
        let mut at = open + 1;
        while at < self.0.len() && self.0[at] != quote {
            if self.0[at] == '\\' {
                at += 1;
            }
            at += 1;
        }
        at
    }

    /// What stands in the parentheses that open at `open`: a `while` loop's condition, or with
    /// `first_part` a `for` loop's up to its first `;`, cut at [`CONDITION`] characters.
    fn condition(&self, open: usize, first_part: bool) -> Option<String> {
        let limit = self.0.len().min(open + WINDOW);
        let mut depth = 0;
        for at in open..limit {
            let ends = match self.0[at] {
                '(' => {
                    depth += 1;
                    false
                }
                ')' => {
                    depth -= 1;
                    depth == 0
                }
                ';' => first_part && depth == 1,
                _ => false,
            };
            if ends {
                let inner: String = self.0[open + 1..at].iter().collect();
                let cut = inner.trim().chars().take(CONDITION).collect();
                return Some(cut);
            }
        }
        None
    }

    /// Where the one statement that starts at `from` ends, for a loop without a block: after its
    /// `;`, at the bracket that closes around it, or at a line that opens no block.
    fn statement_end(&self, from: usize, limit: usize) -> Option<usize> {
        let mut depth = 0;
        for at in from..limit {
            match self.0[at] {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => {
                    if depth == 0 {
                        return Some(at);
                    }
                    depth -= 1;
                }
                ';' if depth == 0 => return Some(at + 1),
                '\n' if depth == 0 && self.at(self.after_space(at + 1, limit)) != Some('{') => {
                    return Some(at + 1);
                }
                _ => {}
            }
        }
        None
    }

    /// The first argument of the call whose parenthesis ends before `from`: a string literal's
    /// text, a template's substitutions written `${…}` and its white space runs as one space, or
    /// else the source of the expression (`rn`).
    fn prompt(&self, from: usize) -> String {
        let end = self.0.len();
        let start = self.after_space(from, end);
        let quote = self.at(start);
        if !matches!(quote, Some('"' | '\'' | '`')) {
            let limit = end.min(start + WINDOW);
            let (mut at, mut depth) = (start, 0);
            while at < limit {
                match self.0[at] {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' if depth == 0 => break,
                    ')' | ']' | '}' => depth -= 1,
                    ',' if depth == 0 => break,
                    '"' | '\'' | '`' => at = self.close(at),
                    _ => {}
                }
                at += 1;
            }
            let source: String = self.0[start..at.min(end)].iter().collect();
            return cut(source.trim());
        }
        let mut literal = String::new();
        let mut at = start + 1;
        while at < end {
            let c = self.0[at];
            if c == '\\' {
                literal.extend(self.at(at + 1));
                at += 2;
            } else if Some(c) == quote {
                break;
            } else if quote == Some('`') && c == '$' && self.at(at + 1) == Some('{') {
                literal.push_str("${…}");
                let mut open = 1;
                at += 2;
                while at < end && open > 0 {
                    match self.0[at] {
                        '{' => open += 1,
                        '}' => open -= 1,
                        _ => {}
                    }
                    at += 1;
                }
            } else {
                literal.push(c);
                at += 1;
            }
        }
        cut(&literal.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}

/// `prompt` cut after [`PROMPT`] characters, its last one an ellipsis.
fn cut(prompt: &str) -> String {
    match prompt.chars().nth(PROMPT) {
        None => prompt.to_owned(),
        Some(_) => prompt.chars().take(PROMPT - 1).chain(['…']).collect(),
    }
}
