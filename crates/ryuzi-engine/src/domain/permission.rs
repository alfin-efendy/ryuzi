//! Whether an Action may run (the original product design "Action and permission"; ADR 0025): the
//! permission mode, the rules from the command line and the settings files, and the decision for
//! one call, made before any effect. Rules keep the comparator's syntax: a tool name alone, or a
//! tool name with its content in parentheses, such as `Bash(git *)` or `Edit(src/**)`
//! (fixtures/settings/permission-rule-forms-print.json).

mod certain;
mod operands;
mod outside;
mod places;
mod policy;
mod types;
pub(crate) use operands::action as bash_action;
mod wrappers;

pub use places::Places;
pub use policy::{supported_host_name, Policy};
use std::path::{Component, Path, PathBuf};
pub use types::{
    Ask, Call, Decision, Denial, Grant, HookBlock, Kind, Launch, McpServer, Mode, Rule, Source,
    SourceSettings,
};

#[derive(Clone, Copy)]
enum Protected {
    Settings,
    Sensitive,
    Private,
}

const PROTECTED_NAMES: &[(&str, Protected)] = &[
    // Treating .ryuzi like .claude is Ryuzi's own choice.
    (".ryuzi", Protected::Settings),
    (".claude", Protected::Settings),
    (".git", Protected::Sensitive),
    (".vscode", Protected::Sensitive),
    (".idea", Protected::Sensitive),
    (".mcp.json", Protected::Sensitive),
    (".env", Protected::Private),
    (".ssh", Protected::Private),
];

fn protected_name(name: &str) -> Option<Protected> {
    if !name.starts_with('.') {
        return None;
    }
    let name = name.trim_end_matches(['.', ' ']);
    PROTECTED_NAMES
        .iter()
        .find_map(|&(key, kind)| key.eq_ignore_ascii_case(name).then_some(kind))
}

fn protected_pattern(read: &[(char, Read)]) -> bool {
    hook_text_words(read).any(|word| {
        if !word
            .iter()
            .any(|item| matches!(item, ('*' | '?' | '[', Read::Bare)))
        {
            return false;
        }
        // Quoted metacharacters are literal and cannot occur in a protected name.
        let text: String = word
            .iter()
            .filter(|(_, k)| *k != Read::Mark)
            .map(|&(c, k)| match (c, k) {
                ('*' | '?' | '[' | ']', Read::Literal | Read::Double) => '_',
                _ => c,
            })
            .collect();
        let value = hook_option_value(&text).unwrap_or(&text);
        value.split(['/', '\\', '=']).any(|part| {
            if !part.starts_with('.') || !part.contains(['*', '?', '[']) {
                return false;
            }
            let mut builder = ignore::overrides::OverrideBuilder::new("");
            let Ok(glob) = builder
                .add(&part.to_ascii_lowercase())
                .and_then(|b| b.build())
            else {
                return false;
            };
            PROTECTED_NAMES
                .iter()
                .any(|(name, _)| glob.matched(name, false).is_whitelist())
        })
    })
}

fn mentions_protected_name(text: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || "/\\'\"=;:|&<>(){}`,+%!#".contains(c))
        .any(|part| protected_name(part.strip_prefix('@').unwrap_or(part)).is_some())
}

/// Commands that create, change or remove files: in acceptEdits they run when every path they
/// name lies in a working directory, and otherwise the approval names the path
/// (fixtures/authorization/bash-default-deny-print.json for `mkdir`; the others, and paths outside,
/// observed in probe evidence e55720c8-0424-42ce-83e0-e30a2cce3910). The comparator's list
/// also holds `sed`, which this build asks about.
const FILE_COMMANDS: [&str; 6] = ["mkdir", "touch", "rm", "rmdir", "mv", "cp"];

#[derive(Debug, Clone, PartialEq, Eq)]
enum HookShell {
    Measured(String),
    Wildcard { incoming: bool },
}

/// How the shell reads one character of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Read {
    /// Outside quotes, where operators, expansions and redirections act.
    Bare,
    /// A quote that opens or closes a quoted span, or a backslash that escapes the next character.
    Mark,
    /// Inside single quotes, or escaped: taken as written.
    Literal,
    /// Inside double quotes, where `$` and backquotes still expand.
    Double,
}

/// Each character of `command` with how the shell reads it, and whether every quote was closed.
fn lex(command: &str) -> (Vec<(char, Read)>, bool) {
    let mut read = Vec::new();
    let mut quote: Option<char> = None;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        let kind = match (quote, c) {
            (Some(open), c) if c == open => {
                quote = None;
                Read::Mark
            }
            (Some('\''), _) => Read::Literal,
            (Some(_), '\\') if matches!(chars.peek(), Some('$' | '`' | '"' | '\\' | '\n')) => {
                read.push((c, Read::Mark));
                let escaped = chars.next().expect("a peeked character");
                read.push((escaped, Read::Literal));
                continue;
            }
            (Some(_), _) => Read::Double,
            (None, '\'' | '"') => {
                quote = Some(c);
                Read::Mark
            }
            (None, '\\') => {
                read.push((c, Read::Mark));
                if let Some(escaped) = chars.next() {
                    read.push((escaped, Read::Literal));
                }
                continue;
            }
            (None, _) => Read::Bare,
        };
        read.push((c, kind));
    }
    (read, quote.is_none())
}

/// How many readings of one command are decided; a command with more is asked about.
const MOST_READINGS: usize = 256;

/// The other readings of a command: every text that the changes below make of it, each alone
/// and one after another in any order, without the command itself; none when there are more
/// than `most`. Each change is one way the shell reads a command and the reader does not
/// (measured on 2026-12-14, ticket 34). No single order of the changes is the shell's: it joins
/// lines before it reads a comment, and it ends a comment at its line break whatever stands
/// before that, so `echo a \` with `#'` on the next line needs the lines joined first, and
/// `echo a # note \` needs the comment removed first. Four more changes let the rules see a
/// command the reader hides: behind a dollar-quoted string or a substitution inside double
/// quotes (where the reader's quote ends elsewhere than the shell's), inside a group, a
/// substitution or after a reserved word, and under a quoted command name. The comparator
/// denies each of these beside a deny rule for the command (evidence
/// cd401afb-51a7-4f96-8bbd-8adcfd54732a, group 1).
fn bash_readings(command: &str, most: usize) -> Option<Vec<String>> {
    readings_with(
        command,
        most,
        &[
            dollar_quotes,
            unquoted_substitutions,
            opened_groups,
            plain_command_words,
        ],
    )
}

fn readings_with(command: &str, most: usize, extra: &[fn(&str) -> String]) -> Option<Vec<String>> {
    let changes = [
        without_comments as fn(&str) -> String,
        without_comments_after_parentheses,
        joined_lines,
        without_redirections,
        without_carriage_returns,
        shell_blanks,
        dash_paths,
    ];
    let mut texts = vec![command.to_owned()];
    let mut at = 0;
    while at < texts.len() {
        for change in changes.iter().chain(extra) {
            let text = change(&texts[at]);
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
        if texts.len() - 1 > most {
            return None;
        }
        at += 1;
    }
    texts.remove(0);
    Some(texts)
}

/// In a dollar-quoted string a backslash takes even a quote with it (Git Bash,
/// 2026-12-14, ticket 34). Keep the boundaries without interpreting the escapes.
fn dollar_quotes(command: &str) -> String {
    if !command.contains("$'") {
        return command.to_owned();
    }
    let mut text = String::new();
    let mut chars = command.chars().peekable();
    let mut quote = None;
    while let Some(c) = chars.next() {
        if quote.is_none() && c == '$' && chars.next_if_eq(&'\'').is_some() {
            text.push('\'');
            while let Some(c) = chars.next() {
                match c {
                    '\'' => {
                        text.push(c);
                        break;
                    }
                    '\\' => {
                        text.push('\u{fffd}');
                        if chars.next().is_some() {
                            text.push('\u{fffd}');
                        }
                    }
                    _ => text.push(c),
                }
            }
            continue;
        }
        text.push(c);
        match (quote, c) {
            (Some(open), _) if open == c => quote = None,
            (None, '\'' | '"') => quote = Some(c),
            (None | Some('"'), '\\') => text.extend(chars.next()),
            _ => {}
        }
    }
    text
}

/// A substitution has its own quotes even inside double quotes (Git Bash, 2026-12-14,
/// ticket 34). Save the surrounding quote at each parenthesis instead of recursing.
/// Only commit the inserted quotes once the outer substitution closes.
fn unquoted_substitutions(command: &str) -> String {
    if !command.contains('"') || !(command.contains("$(") || command.contains('`')) {
        return command.to_owned();
    }
    let mut chars = command.char_indices().peekable();
    let mut double = false;
    let mut stack = Vec::new();
    let mut quotes = Vec::new();
    let mut complete = 0;
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '\'' if !double => {
                chars.find(|&(_, c)| c == '\'');
            }
            '"' => double = !double,
            '`' => {
                while let Some((end, c)) = chars.next() {
                    if c == '\\' {
                        chars.next();
                    } else if c == '`' {
                        if double {
                            quotes.extend([at, end + 1]);
                        }
                        break;
                    }
                }
            }
            '$' if double && chars.next_if(|&(_, c)| c == '(').is_some() => {
                quotes.push(at);
                stack.push(true);
                double = false;
            }
            '(' if !double && !stack.is_empty() => stack.push(false),
            ')' if !double && !stack.is_empty() => {
                double = stack.pop().unwrap();
                if double {
                    quotes.push(at + 1);
                }
            }
            _ => {}
        }
        if stack.is_empty() {
            complete = quotes.len();
        }
    }
    let mut text = String::with_capacity(command.len() + complete);
    let mut start = 0;
    for &at in &quotes[..complete] {
        text.push_str(&command[start..at]);
        text.push('"');
        start = at;
    }
    text.push_str(&command[start..]);
    text
}

/// Rewrite the parts the rule matcher will see, keeping their original separators.
fn rewrite_parts(command: &str, change: impl Fn(&str) -> String) -> String {
    let mut text = String::new();
    let mut rest = command;
    for part in split_command(command) {
        let Some((before, after)) = rest.split_once(&part) else {
            return command.to_owned();
        };
        text.push_str(before);
        text.push_str(&change(&part));
        rest = after;
    }
    text.push_str(rest);
    text
}

/// A group or a substitution can start another command, as can a leading reserved
/// word (Git Bash, 2026-12-14, ticket 34). Leave a part's comment alone.
fn opened_groups(command: &str) -> String {
    let opened = if command.contains(['(', ')', '`', '{', '}']) {
        rewrite_parts(command, |part| {
            let read = lex(part).0;
            let judged = before_comment(&read);
            let boundary = |at: usize| match read.get(at) {
                None => true,
                Some((c, Read::Bare)) => {
                    c.is_whitespace() || matches!(c, '(' | ')' | '<' | '>' | '`')
                }
                _ => false,
            };
            let mut text = String::new();
            // The parentheses of an array assignment hold words, not commands: the comparator
            // does not deny `a=(mkdir y)` beside a deny rule for mkdir (measured on 2026-12-14,
            // ticket 34).
            let mut array = false;
            for (at, &(c, kind)) in read.iter().enumerate() {
                let bare = at < judged.len() && kind == Read::Bare;
                let opens = c == '(' && at > 0 && read[at - 1] == ('=', Read::Bare);
                if bare && (opens || (array && c == ')')) {
                    array = opens;
                    text.push(c);
                    continue;
                }
                let group = matches!(c, '(' | ')' | '`')
                    || (matches!(c, '{' | '}')
                        && (at == 0 || boundary(at - 1))
                        && boundary(at + 1));
                if at < judged.len() && kind == Read::Bare && group {
                    text.push_str(" ; ");
                } else {
                    text.push(c);
                }
            }
            text
        })
    } else {
        command.to_owned()
    };
    rewrite_parts(&opened, |mut part| {
        while let Some(word) = part.split_whitespace().next() {
            if !matches!(
                word,
                "!" | "time" | "if" | "then" | "elif" | "else" | "while" | "until" | "do"
            ) {
                break;
            }
            part = part[word.len()..].trim_start();
        }
        part.to_owned()
    })
}

/// Quotes and escapes can spell an ordinary command name (Git Bash, 2026-12-14,
/// ticket 34). Leave arguments and names with shell syntax as written.
fn plain_command_words(command: &str) -> String {
    if !command.contains(['\'', '"', '\\']) {
        return command.to_owned();
    }
    rewrite_parts(command, |part| {
        let read = lex(part).0;
        let first = read.split(word_space).next().unwrap();
        if !first.iter().any(|(_, kind)| *kind == Read::Mark) {
            return part.to_owned();
        }
        let mut word = word_text(first);
        if word.is_empty()
            || !word
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/'))
        {
            return part.to_owned();
        }
        word.extend(read[first.len()..].iter().map(|(c, _)| c));
        word
    })
}

fn joined_lines(command: &str) -> String {
    if !command.contains("\\\n") {
        return command.to_owned();
    }
    let mut text = String::new();
    let mut chars = lex(command).0.into_iter().peekable();
    while let Some((c, kind)) = chars.next() {
        if (c, kind) == ('\\', Read::Mark) && chars.peek() == Some(&('\n', Read::Literal)) {
            chars.next();
        } else {
            text.push(c);
        }
    }
    text
}

/// The lines of a command with a here-document, each a reading of its own: the body may hold a
/// quote that hides the lines after it from the reader, and with them the command a deny or an
/// ask rule names. The comparator refuses `cat <<E`, `'`, `E`, `mkdir y`, `#'`, a line each,
/// beside the allow rule `Bash` and the deny rule `Bash(mkdir *)` (measured on 2026-12-14,
/// ticket 34). They are not counted in [`MOST_READINGS`]: a long body is no reason to ask.
fn here_document_lines<'a>(
    command: &'a str,
    readings: &'a [String],
) -> std::collections::BTreeSet<&'a str> {
    std::iter::once(command)
        .chain(readings.iter().map(String::as_str))
        .filter(|text| text.contains('\n') && has_here_document(text))
        .flat_map(str::lines)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect()
}

/// The command without its comments: a `#` that starts a word, up to the line break. The
/// comment is skipped before any quote in it is read; the lexer deliberately keeps seeing those
/// quotes in the written command.
fn without_comments(command: &str) -> String {
    comments_removed(command, false)
}

/// The same, with a word also starting right after a parenthesis. It does after one that groups
/// commands, `(echo a)#'`, and does not after one that closes a substitution,
/// `echo $(echo a)#'` (Git Bash, 2026-12-14), so both are readings.
fn without_comments_after_parentheses(command: &str) -> String {
    comments_removed(command, true)
}

fn comments_removed(command: &str, after_parentheses: bool) -> String {
    let mut text = String::new();
    let mut chars = command.chars().peekable();
    let mut quote = None;
    let mut starts_word = true;
    while let Some(c) = chars.next() {
        if c == '#' && quote.is_none() && starts_word {
            while chars.next_if(|c| *c != '\n').is_some() {}
            continue;
        }
        text.push(c);
        starts_word = quote.is_none()
            && (matches!(c, ' ' | '\t' | '\n' | ';' | '&' | '|')
                || (after_parentheses && matches!(c, '(' | ')')));
        match (quote, c) {
            (Some(open), _) if open == c => quote = None,
            (None, '\'' | '"') => quote = Some(c),
            (None | Some('"'), '\\') => text.extend(chars.next()),
            _ => {}
        }
    }
    text
}

/// The command without its carriage returns: Git Bash drops each one, inside a word and inside
/// quotes too, so `.` and `./x` with one between them name `../x` (Git Bash, 2026-12-14). A
/// shell that keeps them has them inside the word, which is the reading of [`shell_blanks`].
fn without_carriage_returns(command: &str) -> String {
    command.replace('\r', "")
}

/// The command with every blank the shell does not split at, and every control character,
/// inside its word: the reader splits at any whitespace, the shell at a space, a tab and a line
/// break only. Each stands as the replacement character, so that a path shown in a question
/// does not read as a name without it.
fn shell_blanks(command: &str) -> String {
    command.replace(
        |c: char| !matches!(c, ' ' | '\t' | '\n') && (c.is_whitespace() || c.is_control()),
        "\u{fffd}",
    )
}

/// What the checks for parentheses and for a file command's path patterns read of a part: the
/// part up to a `#` that starts a word, which the shell reads as a comment when nothing before
/// it opens an expansion, a substitution, a group, a subscript or braces. With one of those
/// before it the whole part is read.
fn before_comment(read: &[(char, Read)]) -> &[(char, Read)] {
    let start = (0..read.len()).find(|&at| {
        read[at] == ('#', Read::Bare)
            && (at == 0 || matches!(read[at - 1], (' ' | '\t', Read::Bare)))
    });
    match start {
        Some(at)
            if !read[..at]
                .iter()
                .any(|(c, _)| matches!(c, '$' | '`' | '(' | ')' | '[' | ']' | '{' | '}')) =>
        {
            &read[..at]
        }
        _ => read,
    }
}

fn word_text(word: &[(char, Read)]) -> String {
    word.iter()
        .filter(|(_, kind)| *kind != Read::Mark)
        .map(|(c, _)| c)
        .collect()
}

fn redirection_path(read: &[(char, Read)], word: &str, places: &Places) -> PathBuf {
    if read.first() == Some(&('~', Read::Bare)) {
        return places.directory(word);
    }
    let first = read.iter().find(|(_, kind)| *kind != Read::Mark);
    if matches!(first, Some(('$', Read::Bare | Read::Double))) {
        for name in ["$HOME", "${HOME}"] {
            if let Some(rest) = word.strip_prefix(name) {
                if rest.is_empty() || rest.starts_with('/') {
                    return places.directory(&format!("~{rest}"));
                }
            }
        }
    }
    shell_path(word, places)
}

/// Return the end of a descriptor copy, close, or null device redirection.
/// Stop at a shell separator so adjacent operators remain available to the reader.
fn redirection_end(read: &[(char, Read)], at: usize) -> Option<usize> {
    let bare = |i, c| read.get(i) == Some(&(c, Read::Bare));
    let both = bare(at, '&') && bare(at + 1, '>');
    let operator = at + usize::from(both);
    if !bare(operator, '>') && !bare(operator, '<') {
        return None;
    }
    let mut next = operator + 1;
    let descriptor = !both && bare(next, '&');
    if descriptor || (bare(operator, '>') && (bare(next, '>') || bare(next, '|'))) {
        next += 1;
    }
    while bare(next, ' ') || bare(next, '\t') {
        next += 1;
    }
    let start = next;
    while let Some(&(c, kind)) = read.get(next) {
        if kind == Read::Bare && matches!(c, ' ' | '\t' | '\n' | ';' | '&' | '|' | '<' | '>') {
            break;
        }
        next += 1;
    }
    let target = word_text(&read[start..next]);
    let copy = descriptor
        && !target.is_empty()
        && (target == "-" || target.bytes().all(|c| c.is_ascii_digit()));
    (copy || target == "/dev/null").then_some(next)
}

/// The command without its redirections that only copy or close a descriptor or go to the null
/// device, so that the word one is glued to is judged: `cp a.txt ..>&2` copies into `..`. A
/// redirection to a file stays: a part that has one is asked about as it is.
fn without_redirections(command: &str) -> String {
    if !command.contains(['<', '>']) {
        return command.to_owned();
    }
    let read = lex(command).0;
    let mut text = String::new();
    let mut at = 0;
    while at < read.len() {
        // Only a separate run of digits can be a descriptor. Keep the 2 in x2>&1.
        let mut operator = at;
        if at == 0 || matches!(read[at - 1], (' ' | '\t' | '\n', Read::Bare)) {
            while matches!(read.get(operator), Some((c, Read::Bare)) if c.is_ascii_digit()) {
                operator += 1;
            }
        }
        if let Some(end) = redirection_end(&read, operator) {
            at = end;
        } else {
            text.push(read[at].0);
            at += 1;
        }
    }
    text
}

fn word_space(&(c, kind): &(char, Read)) -> bool {
    kind == Read::Bare && c.is_whitespace()
}

/// Keep separators and quoting intact so the original rule matcher can read the result. The
/// `--` counts in quotes and with a backslash too: the shell hands the command the same word.
fn dash_paths(command: &str) -> String {
    if !command.contains('-') {
        return command.to_owned();
    }
    let mut text = String::new();
    let mut rest = command;
    for part in split_command(command) {
        // A part the command does not hold as written: no reading is made of it.
        let Some((before, after)) = rest.split_once(&part) else {
            return command.to_owned();
        };
        text.push_str(before);
        rest = after;
        let read = lex(&part).0;
        let mut words = read.chunk_by(|a, b| word_space(a) == word_space(b));
        let Some(first) = words.next() else {
            text.push_str(&part);
            continue;
        };
        if !FILE_COMMANDS.contains(&word_text(first).as_str()) {
            text.push_str(&part);
            continue;
        }
        text.extend(first.iter().map(|(c, _)| c));
        let mut paths = false;
        for word in words {
            if paths && !word_space(&word[0]) && word_text(word).starts_with('-') {
                text.push_str("./");
            }
            text.extend(word.iter().map(|(c, _)| c));
            paths |= word_text(word) == "--";
        }
    }
    text.push_str(rest);
    text
}

/// A here-document body may unbalance quotes across several parts. A here-string
/// has three signs instead (measured on 2026-12-14, ticket 34).
fn has_here_document(part: &str) -> bool {
    if !part.contains("<<") {
        return false;
    }
    lex(part)
        .0
        .split(|entry| *entry != ('<', Read::Bare))
        .any(|run| run.len() == 2)
}

/// Patterns and a parent after a directory name require approval even under a rule
/// for the part's text (measured on 2026-12-14, ticket 34).
fn path_needs_approval(read: &[(char, Read)]) -> bool {
    let mut words = read.split(word_space).filter(|word| !word.is_empty());
    let Some(first) = words.next() else {
        return false;
    };
    if !FILE_COMMANDS.contains(&word_text(first).as_str()) {
        return false;
    }
    words.any(|word| {
        let path = word_text(word);
        if path.starts_with('-') {
            return false;
        }
        if word
            .iter()
            .any(|(c, kind)| *kind == Read::Bare && matches!(c, '*' | '?' | '['))
        {
            return true;
        }
        let mut named = false;
        for segment in path.split(['/', '\\']) {
            match segment {
                ".." if named => return true,
                "" | "." | ".." => {}
                _ => named = true,
            }
        }
        false
    })
}

/// The parts of a compound command, split at `&&`, `||`, `;`, `|`, a lone `&` and line breaks
/// that the shell reads as operators (outside quotes and not escaped), each trimmed; empty parts
/// are left out. The `&` of a redirection (`2>&1`, `&>file`) does not split.
pub fn split_command(command: &str) -> Vec<String> {
    command_parts(command)
        .into_iter()
        .map(|(part, _)| part)
        .collect()
}

/// Whether each part has a pipe on either side, excluding logical OR.
fn command_parts(command: &str) -> Vec<(String, bool)> {
    let (read, _) = lex(command);
    let mut parts = Vec::new();
    let mut piped = false;
    let mut current = String::new();
    let mut at = 0;
    while at < read.len() {
        let (c, kind) = read[at];
        let next = read.get(at + 1).copied();
        let bare = |entry: Option<(char, Read)>, wanted: char| entry == Some((wanted, Read::Bare));
        let previous = at.checked_sub(1).map(|before| read[before]);
        let operator = match (kind, c) {
            (Read::Bare, '&') if bare(next, '&') => Some(2),
            (Read::Bare, '&') if bare(next, '>') => None,
            (Read::Bare, '&') if bare(previous, '>') || bare(previous, '<') => None,
            (Read::Bare, '&') => Some(1),
            (Read::Bare, '|') if bare(next, '|') || bare(next, '&') => Some(2),
            (Read::Bare, '|' | ';' | '\n') => Some(1),
            _ => None,
        };
        match operator {
            Some(width) => {
                let pipe = c == '|' && !bare(next, '|');
                parts.push((std::mem::take(&mut current), piped || pipe));
                piped = pipe;
                at += width;
            }
            None => {
                current.push(c);
                at += 1;
            }
        }
    }
    parts.push((current, piped));
    parts
        .into_iter()
        .map(|(part, pipe)| (part.trim().to_owned(), pipe))
        .filter(|(part, _)| !part.is_empty())
        .collect()
}

/// Only an expanding dollar followed by a single opening parenthesis starts
/// command substitution. Arithmetic expansion has two opening parentheses.
pub fn command_substitution(part: &str) -> bool {
    let (read, _) = lex(&without_comments(&joined_lines(part)));
    read.iter().enumerate().any(|(i, &(c, kind))| {
        c == '$'
            && matches!(kind, Read::Bare | Read::Double)
            && read.get(i + 1) == Some(&('(', kind))
            && read.get(i + 2) != Some(&('(', kind))
    })
}

/// Whether one part of a command does something its text does not show, so that no wildcard rule
/// and no mode may allow it: a `$` expansion or a backquote outside single quotes, a redirection to
/// or from a file other than `/dev/null` (a descriptor copy such as `2>&1` is not one), a brace,
/// a word that starts with `~` (the home directory), or a quote left open. The comparator parses
/// commands and asks about those it cannot check (static reading, chunk-apeq4vjx.js: "Command
/// contains unquoted variable expansion"; chunk-10hp9tet.js, command substitution as too complex).
pub fn hidden(part: &str) -> bool {
    let (read, closed) = lex(part);
    if !closed {
        return true;
    }
    for (at, &(c, kind)) in read.iter().enumerate() {
        let expanding = matches!(kind, Read::Bare | Read::Double);
        let next = read.get(at + 1).map(|(c, _)| *c);
        match c {
            '$' if expanding && next.is_some_and(|next| !next.is_whitespace()) => return true,
            '`' if expanding => return true,
            '{' | '}' if kind == Read::Bare => return true,
            '~' if kind == Read::Bare => {
                let starts = match at.checked_sub(1).map(|before| read[before]) {
                    None => true,
                    Some((before, Read::Bare)) => {
                        before.is_whitespace() || matches!(before, '=' | ':')
                    }
                    Some(_) => false,
                };
                if starts {
                    return true;
                }
            }
            '<' | '>' if kind == Read::Bare && !harmless_redirection(&read, at) => return true,
            _ => {}
        }
    }
    false
}

/// Whether the redirection whose operator starts at `at` copies or closes a descriptor
/// (`>&2`, `2<&0`, `>&-`) or targets `/dev/null`, so that it touches no file.
fn harmless_redirection(read: &[(char, Read)], at: usize) -> bool {
    let mut next = at + 1;
    // `>>` and `>|`, and the second character of `&>`.
    while read
        .get(next)
        .is_some_and(|&(c, kind)| kind == Read::Bare && matches!(c, '>' | '|'))
    {
        next += 1;
    }
    if read.get(next) == Some(&('&', Read::Bare)) {
        let target: String = read[next + 1..]
            .iter()
            .take_while(|(c, _)| !c.is_whitespace())
            .map(|(c, _)| *c)
            .collect();
        return !target.is_empty() && (target == "-" || target.chars().all(|c| c.is_ascii_digit()));
    }
    let target: String = read[next..]
        .iter()
        .skip_while(|(c, _)| *c == ' ' || *c == '\t')
        .take_while(|(c, kind)| !(c.is_whitespace() && *kind == Read::Bare))
        .filter(|(_, kind)| *kind != Read::Mark)
        .map(|(c, _)| *c)
        .collect();
    target == "/dev/null"
}

/// Unicode whitespace checked by ZOt (cd401afb-51a7-4f96-8bbd-8adcfd54732a, group 5).
fn unicode_blank(c: char) -> bool {
    matches!(
        c,
        '\u{2000}'
            ..='\u{200b}'
                | '\u{a0}'
                | '\u{1680}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// split_command trims both ends. Include any blanks it trimmed, stopping at
/// separators so a blank in one part cannot mark another. A part that is not found as written
/// in what remains of the reading, which holds such a blank, is marked.
fn part_has_unicode_blank(remaining: &mut &str, part: &str) -> bool {
    let Some((before, after)) = remaining.split_once(part) else {
        return true;
    };
    *remaining = after;
    let padding = |c: &char| *c != '\n' && c.is_whitespace();
    part.contains(unicode_blank)
        || before.chars().rev().take_while(padding).any(unicode_blank)
        || after.chars().take_while(padding).any(unicode_blank)
}

/// A single digit before &> or multiple digits before a descriptor operator
/// (cd401afb-51a7-4f96-8bbd-8adcfd54732a, group 3, chunk-pec0gqd9.js, Zt).
fn digits_before_redirect(part: &str) -> bool {
    if !part.contains(['<', '>']) {
        return false;
    }
    let read = lex(part).0;
    before_comment(&read).split(word_space).any(|word| {
        let n = word
            .iter()
            .take_while(|(c, kind)| *kind == Read::Bare && c.is_ascii_digit())
            .count();
        match &word[n..] {
            [('&', Read::Bare), ('>', Read::Bare), ..] => n == 1,
            [('>' | '<', Read::Bare), rest @ ..] => {
                n > 1 && !rest.starts_with(&[('(', Read::Bare)])
            }
            _ => false,
        }
    })
}

/// Whether a Bash rule's content has a wildcard, so that it may match text it does not spell out.
fn has_wildcard(pattern: &str) -> bool {
    pattern.contains('*')
}

/// Whether a Bash rule's content matches one part of a command. `*` matches any text; a trailing
/// ` *` also matches the words before it alone, so `mk *` does not match `mkdir x`; a trailing
/// `:*` is the legacy prefix form.
fn bash_matches(pattern: &str, part: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix(":*") {
        return part.starts_with(prefix);
    }
    if let Some(words) = pattern.strip_suffix(" *") {
        if wildcard(words, part) {
            return true;
        }
    }
    wildcard(pattern, part)
}

/// Whether `text` matches `pattern`, where `*` matches any run of characters.
fn wildcard(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut p, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, t));
            p += 1;
        } else if p < pattern.len() && pattern[p] == text[t] {
            p += 1;
            t += 1;
        } else if let Some((at, matched)) = star {
            p = at + 1;
            t = matched + 1;
            star = Some((at, matched + 1));
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

/// Whether a command part that hides nothing only waits or prints its own words: `sleep N`, or
/// `echo`. It needs no rule, as the comparator runs 'sleep 8; echo c08-late' in print mode without
/// one (fixtures/authorization/bash-process-control-print.json, the clamped timeout). Other
/// commands the comparator reads as read-only are not measured.
fn read_free(part: &str) -> bool {
    let mut words = part.split_whitespace();
    match words.next() {
        Some("echo") => true,
        Some("sleep") => {
            let number = |word: &str| {
                word.starts_with(|c: char| c.is_ascii_digit())
                    && word.chars().all(|c| c.is_ascii_digit() || c == '.')
                    && word.matches('.').count() <= 1
            };
            words.next().is_some_and(number) && words.next().is_none()
        }
        _ => false,
    }
}

// Only horizontal shell blanks separate these tokens. Newlines must never be folded.
fn tokens(command: &str) -> Vec<&str> {
    command
        .split([' ', '\t'])
        .filter(|s| !s.is_empty())
        .collect()
}

fn decimal(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit())
}

/// The unquoted expansion whose Workspace grant depends on the child's HOME.
pub fn echoes_home(command: &str) -> bool {
    tokens(command) == ["echo", "$HOME"]
}

/// Two plain workspace children, one directory and one text output. The application
/// checks for links and other non-regular entries without following them.
pub fn mkdir_output(command: &str) -> Option<(&str, &str)> {
    let words = tokens(command);
    let ["mkdir", dir, ">", file] = words.as_slice() else {
        return None;
    };
    for name in [*dir, file.strip_suffix(".txt")?] {
        if !name.starts_with(|c: char| c.is_ascii_alphabetic())
            || !name.bytes().all(|b| b.is_ascii_alphanumeric())
            || matches!(
                name.to_ascii_lowercase()
                    .trim_end_matches(|c: char| c.is_ascii_digit()),
                "con" | "prn" | "aux" | "nul" | "com" | "lpt"
            )
        {
            return None;
        }
    }
    Some((dir, file))
}

/// The name of a `cp` or `mv` that has an option, any argument that starts with `-`: an option
/// such as `--target-directory=…` names a path the path check does not read, so the comparator
/// asks about every such command (static reading, chunk-apeq4vjx.js: "with flags requires manual
/// approval to ensure path safety"; comparator runs of 2026-12-14).
fn flagged(part: &str) -> Option<String> {
    let words = shell_words(part);
    let (name, arguments) = words.split_first()?;
    let option = arguments.iter().any(|argument| argument.starts_with('-'));
    (matches!(name.as_str(), "cp" | "mv") && option).then(|| name.clone())
}

/// Stands for the home directory at the start of a word (see [`mark_home`]).
const HOME_MARK: char = '\u{e000}';

/// `part` with [`HOME_MARK`] in place of the home directory a word starts with: a bare `~`, or
/// `$HOME` bare or in double quotes, alone or before a `/`. None when no word starts so, or when
/// the part already holds the mark.
fn mark_home(part: &str) -> Option<String> {
    if part.contains(HOME_MARK) {
        return None;
    }
    let (read, _) = lex(part);
    let mut marked = String::new();
    let mut found = false;
    let mut at = 0;
    while at < read.len() {
        let (c, kind) = read[at];
        let previous = at.checked_sub(1).map(|before| read[before]);
        let quoted = previous == Some(('"', Read::Mark));
        let before = at
            .checked_sub(1 + usize::from(quoted))
            .map(|before| read[before]);
        let starts = before.is_none_or(|(c, kind)| kind == Read::Bare && c.is_whitespace());
        // What follows the home directory: the word's end, a `/`, or the quote that closes it.
        let ends = |next: Option<&(char, Read)>| match next {
            None => true,
            Some(&(c, Read::Bare)) => c.is_whitespace() || c == '/',
            Some(&(c, Read::Double)) => c == '/',
            Some(&(c, Read::Mark)) => quoted && c == '"',
            Some(_) => false,
        };
        let variable = "$HOME".chars().count();
        let named = read.get(at..at + variable).is_some_and(|run| {
            run.iter().map(|(c, _)| *c).eq("$HOME".chars())
                && run.iter().all(|(_, kind)| match quoted {
                    true => *kind == Read::Double,
                    false => *kind == Read::Bare,
                })
        });
        let width = match (c, kind) {
            ('~', Read::Bare) if starts && !quoted && ends(read.get(at + 1)) => 1,
            ('$', _) if starts && named && ends(read.get(at + variable)) => variable,
            _ => 0,
        };
        match width {
            0 => {
                marked.push(c);
                at += 1;
            }
            width => {
                marked.push(HOME_MARK);
                found = true;
                at += width;
            }
        }
    }
    found.then_some(marked)
}

/// The working directory, or the ancestor of it, that `command` removes as a whole, if it does.
/// Such a removal is refused before it runs, in every mode and whatever an allow rule or a
/// PreToolUse hook's allow says (fixtures/authorization/default-mode-workspace-removal-print.json,
/// fixtures/extensions/pretooluse-allow-workspace-removal-print.json: `rm -rf .`, `rm -rf ..` and
/// `rm -rf ../ws`). Only those spellings are recorded, so the rule stays narrow: one simple
/// command named `rm`, recursive and forced, with no option but `-r`, `-R`, `-f`, `-v` and their
/// long forms, and a literal operand that names the project root or one of its ancestors once it
/// is made absolute against the project root and normalised, as the outside check does. A
/// command the shell would expand, redirect or chain, any other option and any other command
/// keep their ordinary answer.
fn dangerous_removal(command: &str, places: &Places) -> Option<PathBuf> {
    let root = places.root()?;
    // The word splitter takes every Unicode space for a separator and the shell does not, so a
    // command with one keeps its ordinary answer.
    let unread = |c: char| {
        "$`*?[{~<>#;&|()".contains(c)
            || c.is_control() && c != '\t'
            || c.is_whitespace() && !matches!(c, ' ' | '\t')
    };
    if command.contains(unread) || !lex(command).1 {
        return None;
    }
    let words = shell_words(command);
    let (name, args) = words.split_first()?;
    if name != "rm" {
        return None;
    }
    let (mut recursive, mut force, mut options) = (false, false, true);
    let mut operands = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--" if options => options = false,
            "--recursive" if options => recursive = true,
            "--force" if options => force = true,
            "--verbose" if options => {}
            long if options && long.starts_with("--") => return None,
            short if options && short.len() > 1 && short.starts_with('-') => {
                for letter in short[1..].chars() {
                    match letter {
                        'r' | 'R' => recursive = true,
                        'f' => force = true,
                        'v' => {}
                        _ => return None,
                    }
                }
            }
            operand => operands.push(operand),
        }
    }
    if !(recursive && force) {
        return None;
    }
    // An empty word and a network path name no folder of the project root's.
    operands.into_iter().find_map(|word| {
        // A drive letter with no separator after it (`D:..`) is relative to that drive's own
        // current folder, which is not known here.
        let bytes = word.as_bytes();
        let drive_relative = bytes.len() >= 2
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && !matches!(bytes.get(2), Some(b'/' | b'\\'));
        if word.is_empty() || word.starts_with("//") || word.starts_with(r"\\") || drive_relative {
            return None;
        }
        let path = if word.starts_with('/') && cfg!(windows) {
            shell_path(word, places)
        } else {
            normalize(&root.join(word))
        };
        inside(root, &path).then_some(path)
    })
}

fn outside_question(name: &str, paths: &[(PathBuf, String)], places: &Places) -> Option<Ask> {
    let (path, shown) = paths.iter().find(|(path, _)| {
        path.to_str().is_some_and(|s| s.starts_with('/')) || places.holding(path).is_none()
    })?;
    Some(Ask::ShellOutside {
        command: name.to_owned(),
        path: path.clone(),
        shown: shown.clone(),
        working: places.working.clone(),
    })
}

/// The name of a file command and the paths it names, when `part` is one, names at least one
/// path and hides none of them (see [`hidden`]): each as judged (see [`shell_path`]) and as an
/// approval shows it, as written when it is absolute and otherwise resolved (probe evidence
/// e55720c8-0424-42ce-83e0-e30a2cce3910, q16; fixtures/settings/add-dir-120x40-and-print.json,
/// print-default-mode). An option, with a value or without, is passed over. A word that starts
/// with the home directory (see [`mark_home`]) names the path under it and is shown as that
/// directory and the rest as written (comparator runs of 2026-12-14, ticket 34's second comment
/// of that date). An `rm` or `rmdir` of the home directory itself is left as a part that hides
/// what it does: the comparator refuses it with a text of its own.
fn file_command(
    part: &str,
    read: &[(char, Read)],
    places: &Places,
) -> Option<(String, Vec<(PathBuf, String)>)> {
    let home = places.home.as_deref();
    let marked = home.and_then(|_| mark_home(part));
    let home = home.filter(|_| marked.is_some());
    let part = marked.as_deref().unwrap_or(part);
    if hidden(part) {
        return None;
    }
    let words = shell_words(part);
    let (name, arguments) = words.split_first()?;
    if !FILE_COMMANDS.contains(&name.as_str()) {
        return None;
    }
    let removes = matches!(name.as_str(), "rm" | "rmdir");
    let mut paths = Vec::new();
    // The first argument follows the command name. Keep the preceding word's quoting
    // so a literal '>' does not turn a path argument into a redirection target.
    let mut preceding = read.split(word_space).filter(|word| !word.is_empty());
    for argument in arguments {
        let previous = preceding.next().and_then(|word| word.last());
        if argument.starts_with('-') {
            continue;
        }
        let under_home = home.and_then(|home| Some((home, argument.strip_prefix(HOME_MARK)?)));
        let Some((home, rest)) = under_home else {
            // Keep the written reading's old resolution of a separate null target.
            // Only a path argument gets the new check for an absolute path without a drive.
            let null_target =
                argument == "/dev/null" && matches!(previous, Some(('<' | '>', Read::Bare)));
            let path = if null_target {
                places.resolve(Path::new(argument))
            } else {
                shell_path(argument, places)
            };
            let shown = match written_absolute(argument) {
                true => argument.clone(),
                false => path.display().to_string(),
            };
            paths.push((path, shown));
            continue;
        };
        // `"$HOME"x` names another folder, beside the home directory.
        if !rest.is_empty() && !rest.starts_with('/') {
            return None;
        }
        // `~/D:/x` and `~/'\x'` name folders under the home directory in the shell, while joined
        // as a path the rest would replace the home directory, or all of it but its drive. Such
        // a word stays one that hides what it names.
        let below = Path::new(rest.trim_start_matches('/'));
        if below.has_root() || matches!(below.components().next(), Some(Component::Prefix(_))) {
            return None;
        }
        let path = normalize(&home.join(below));
        if removes && same_path(&path, home) {
            return None;
        }
        paths.push((path, format!("{}{rest}", home.display())));
    }
    (!paths.is_empty()).then(|| (name.clone(), paths))
}

// A wildcard must also stop at paths the ordinary operand reader skips:
// attached file options and paths of unlisted commands such as chmod.
fn unchecked_operand(
    command: &str,
    places: &Places,
    resolve: &impl Fn(&Path, bool) -> Option<PathBuf>,
) -> Option<Ask> {
    for part in split_command(&joined_lines(command)) {
        let Some(cmd) = wrappers::unwrapped(&shell_words(&part), false) else {
            continue;
        };
        let mut options = true;
        for arg in &cmd.args {
            if options && arg == "--" {
                options = false;
                continue;
            }
            let word = if options && arg.starts_with('-') {
                hook_option_value(arg).or_else(|| arg.get(2..).filter(|_| !arg.starts_with("--")))
            } else if operands::action(&cmd.name).is_none() {
                Some(arg.as_str())
            } else {
                None
            };
            let Some(word) = word.filter(|s| !s.is_empty()) else {
                continue;
            };
            if !word.contains(['/', '\\', ':'])
                && word != ".."
                && !matches!(cmd.name.as_str(), "chmod" | "touch")
            {
                continue;
            }
            let path = if word.starts_with("~/") {
                places.directory(word)
            } else {
                shell_path(word, places)
            };
            let Some(root) = places.holding(&path) else {
                return outside_question(&cmd.name, &[(path, word.to_owned())], places);
            };
            if places.hook_target(&path, false).is_err()
                || !resolve(root, true)
                    .zip(resolve(&path, false))
                    .is_some_and(|(root, target)| {
                        target.starts_with(root) && places.hook_target(&target, false).is_ok()
                    })
            {
                return Some(Ask::Command(part));
            }
        }
    }
    None
}

fn hook_supported(name: &str) -> bool {
    FILE_COMMANDS.contains(&name) || matches!(name, "cat" | "ls" | "echo" | "chmod")
}

fn tree_command(name: &str) -> bool {
    matches!(name, "rm" | "rmdir" | "cp" | "mv")
}

fn hook_text_words(read: &[(char, Read)]) -> impl Iterator<Item = &[(char, Read)]> {
    read.split(|&(c, kind)| kind == Read::Bare && (c.is_whitespace() || ";|&<>()`".contains(c)))
        .filter(|word| !word.is_empty())
}

// Look across parts and inside quoted command text, even when a wrapper
// separates the tree command from the word that supplies its operand.
fn tree_word_and_root(
    read: &[(char, Read)],
    plain: &str,
    places: &Places,
    roots: &Places,
    resolve: &impl Fn(&Path, bool) -> Option<PathBuf>,
) -> bool {
    let separator = |c: char| c.is_whitespace() || ";|&<>()`'\"".contains(c);
    let mut words = plain.split(separator).filter(|s| !s.is_empty());
    if !words.clone().any(|word| tree_command(wrappers::name(word))) {
        return false;
    }
    let names_root = |word: &str| {
        let word = hook_option_value(word).unwrap_or(word);
        if matches!(word, "~" | "$HOME" | "${HOME}" | "/") {
            return true;
        }
        let home = ["~/", "$HOME/", "${HOME}/"]
            .iter()
            .find_map(|prefix| word.strip_prefix(prefix));
        let path = if let Some(rest) = home {
            let Some(home) = &places.home else {
                return true;
            };
            normalize(&home.join(rest))
        } else {
            shell_path(word, places)
        };
        if word.starts_with("//") || word.starts_with('\\') {
            return true;
        }
        places.contains_root(&path)
            || resolve(&path, false).is_some_and(|target| roots.contains_root(&target))
    };
    // Also keep each quoted path intact when a directory contains spaces.
    words.any(names_root)
        || hook_text_words(read)
            .map(word_text)
            .any(|word| word.contains(separator) && names_root(&word))
}

fn tree_names_root(command: &str, inspect_quotes: bool) -> bool {
    split_command(command).iter().any(|part| {
        let part = part.trim_matches(['(', ')']);
        let read = lex(part).0;
        let words = hook_words(&read, &mut [false; 2], true)
            .map_or_else(|| shell_words(part), |(words, _)| words);
        [false, true].into_iter().any(|wide| {
            let Some(cmd) = wrappers::unwrapped(&words, wide) else {
                return false;
            };
            if tree_command(&cmd.name) {
                return true;
            }
            if !inspect_quotes
                || !matches!(cmd.name.as_str(), "sh" | "bash" | "zsh" | "dash" | "eval")
            {
                return false;
            }
            hook_text_words(&read)
                .filter(|word| {
                    word.iter()
                        .any(|item| matches!(item, ('\'' | '"', Read::Mark)))
                })
                .map(word_text)
                .any(|text| cmd.args.contains(&text) && tree_names_root(&text, false))
        })
    })
}

fn hook_option_value(word: &str) -> Option<&str> {
    if let Some(long) = word.strip_prefix("--") {
        return long.split_once('=').map(|(_, value)| value);
    }
    let short = word.strip_prefix('-')?;
    let value = short.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    if value.len() == short.len() {
        return None;
    }
    if value.starts_with(['.', '/', '~']) {
        return Some(value);
    }
    if let Some(file) = short[1..].strip_prefix('@') {
        return Some(file);
    }
    short[1..].contains(['/', '\\']).then_some(&short[1..])
}

fn hook_option_path(
    value: &str,
    places: &Places,
    home: Option<&Path>,
) -> Result<PathBuf, HookBlock> {
    if let Some(rest) = value.strip_prefix('~') {
        if !rest.starts_with('/') {
            return Err(HookBlock::Ordinary);
        }
        return hook_operand(&format!("{HOME_MARK}{rest}"), places, home, false);
    }
    hook_path(value, places, home, false)
}

fn shell_targets_allowed(
    command: &str,
    places: &Places,
    home: Option<&Path>,
    mut allowed: impl FnMut(bool, &Path) -> bool,
) -> bool {
    split_command(&opened_groups(command)).iter().all(|part| {
        let marked = mark_home(part);
        let (read, closed) = lex(marked.as_deref().unwrap_or(part));
        let Some((words, targets)) = hook_words(&read, &mut [false; 2], true) else {
            return false;
        };
        let Some((first, args)) = words.split_first() else {
            return false;
        };
        // A later relative path may no longer name a target under the starting directory.
        if !closed || matches!(first.as_str(), "cd" | "pushd" | "popd") {
            return false;
        }
        let tree = tree_command(first);
        let strict = !hook_supported(first) || tree;
        let mut options = true;
        for word in args {
            if options && word == "--" {
                options = false;
                continue;
            }
            // hc-in-h names a Git revision, not a file alias.
            if options && first == "git" && word.strip_prefix("HEAD~").is_some_and(decimal) {
                continue;
            }
            let (path, check_root) = if options && word.starts_with('-') {
                let Some(value) = hook_option_value(word) else {
                    continue;
                };
                (hook_option_path(value, places, home), true)
            } else {
                (hook_operand(word, places, home, hook_pattern(first)), tree)
            };
            if !path.is_ok_and(|path| allowed(check_root, &path)) {
                return false;
            }
        }
        targets.iter().all(|word| {
            hook_operand(word, places, home, false).is_ok_and(|path| allowed(strict, &path))
        })
    })
}

/// Read one part while the lexer still distinguishes operators from quoted text.
/// The stdout and stderr limits apply across the whole command.
fn hook_words(
    part: &[(char, Read)],
    redirected: &mut [bool; 2],
    wildcard: bool,
) -> Option<(Vec<String>, Vec<String>)> {
    let mut words = Vec::new();
    let mut targets = Vec::new();
    let mut at = 0;
    let bare = |i, c| part.get(i) == Some(&(c, Read::Bare));
    while at < part.len() {
        if word_space(&part[at]) {
            at += 1;
            continue;
        }
        let stderr = bare(at, '2') && bare(at + 1, '>');
        let extra = wildcard && (bare(at, '1') || bare(at, '&')) && bare(at + 1, '>');
        let output = stderr || extra || bare(at, '>');
        if output {
            let slot = &mut redirected[usize::from(stderr)];
            if *slot {
                return None;
            }
            *slot = true;
            at += 1 + usize::from(stderr || extra);
            if stderr && bare(at, '&') && bare(at + 1, '1') {
                at += 2;
                if part.get(at).is_some_and(|item| !word_space(item)) {
                    return None;
                }
                continue;
            }
            if !stderr && (bare(at, '>') || wildcard && bare(at, '&')) {
                at += 1;
            }
            while part.get(at).is_some_and(word_space) {
                at += 1;
            }
        }
        let start = at;
        let mut home = false;
        while at < part.len()
            && !word_space(&part[at])
            && !bare(at, '>')
            && !(wildcard && bare(at, '&') && bare(at + 1, '>'))
        {
            match part[at] {
                ('?' | '[', Read::Bare) if wildcard => {}
                ('~', Read::Bare) if wildcard && at > start => {}
                ('~', Read::Bare)
                    if at == start
                        && (bare(at + 1, '/') || part.get(at + 1).is_none_or(word_space)) =>
                {
                    home = true
                }
                ('$', Read::Bare)
                    if at == start
                        && part[at..]
                            .iter()
                            .take(6)
                            .map(|&(c, _)| c)
                            .eq("$HOME/".chars()) =>
                {
                    home = true
                }
                ('$' | '`', Read::Bare | Read::Double)
                | ('<' | '&' | '(' | ')' | '{' | '}' | '?' | '[' | '#' | '~', Read::Bare) => {
                    return None
                }
                _ => {}
            }
            at += 1;
        }
        let mut word = word_text(&part[start..at]);
        if word.is_empty() || bare(at, '>') && decimal(&word) {
            return None;
        }
        if home {
            word.replace_range(
                ..word.find('/').unwrap_or(word.len()),
                &HOME_MARK.to_string(),
            );
        }
        if output {
            targets.push(word);
        } else {
            words.push(word);
        }
    }
    Some((words, targets))
}

/// A rejected path must not fall back to a wildcard. Only unread syntax and
/// unmeasured combinations still need the ordinary Bash path checks.
fn check_hook_paths(
    command: &str,
    read: &[(char, Read)],
    places: &Places,
    roots: &Places,
    home: Option<&Path>,
    resolve: &impl Fn(&Path, bool) -> Option<PathBuf>,
) -> Result<Option<HookShell>, HookBlock> {
    use HookBlock::Ordinary;
    let wildcard = Some(HookShell::Wildcard { incoming: false });
    if command.contains(['\r', '\n']) || command.contains(unicode_blank) {
        return Ok(wildcard);
    }
    let mut rest = match read {
        [('(', Read::Bare), inner @ .., (')', Read::Bare)] => inner,
        other => other,
    };
    let mut measured = true;
    let mut incoming = false;
    let mut outside = false;
    let mut redirected = [false; 2];
    loop {
        let end = rest
            .iter()
            .enumerate()
            .position(|(i, &(c, k))| {
                k == Read::Bare
                    && (matches!(c, '|' | ';')
                        || c == '&' && (i == 0 || rest[i - 1] != ('>', Read::Bare)))
            })
            .unwrap_or(rest.len());
        let (part, tail) = rest.split_at(end);
        let Some((words, targets)) = hook_words(part, &mut redirected, false) else {
            return Ok(wildcard);
        };
        let (name, args) = words.split_first().ok_or(Ordinary)?;
        let name = name.as_str();
        if matches!(name, "cd" | "pushd" | "popd") {
            return Err(Ordinary);
        }
        let supported = hook_supported(name);
        measured &= supported;
        if !supported && name.contains(['/', '\\', ':']) {
            return Ok(wildcard);
        }
        let tree = tree_command(name);
        let mut check = |path: &Path, measured_write: bool, check_root: bool| {
            let resolved = resolve(path, false).ok_or(Ordinary)?;
            if check_root && (places.contains_root(path) || roots.contains_root(&resolved)) {
                return Err(Ordinary);
            }
            for operand in [path, &resolved] {
                if let Err(block) = places.check_hook_target(operand, false, true) {
                    return Err(if measured_write { block } else { Ordinary });
                }
            }
            let inside = places.holding(path).is_some();
            let target_inside = roots.holding(&resolved).is_some();
            if inside && !target_inside {
                return Err(HookBlock::Symlink {
                    path: path.to_owned(),
                    target: resolved,
                });
            }
            incoming |= !inside && target_inside;
            outside |= !inside;
            Ok(())
        };
        // If a read and a redirection name the same file, the write determines
        // the refusal text.
        for word in targets {
            check(
                &hook_operand(&word, places, home, false)?,
                supported && name != "chmod",
                !supported || tree,
            )?;
        }
        let mut paths = Vec::new();
        let mut options = true;
        for (index, word) in args.iter().enumerate() {
            // hc-out-a names an octal mode. Never skip a path after the mode.
            if name == "chmod" && index == 0 {
                if matches!(word.len(), 3 | 4) && word.bytes().all(|b| matches!(b, b'0'..=b'7')) {
                    continue;
                }
                measured = false;
            }
            if options && word == "--" {
                options = false;
                measured = false;
                continue;
            }
            if options && word.starts_with('-') {
                if matches!(
                    (name, word.as_str()),
                    ("mkdir", "-p" | "-v") | ("rm", "-rf") | ("cp", "-r") | ("mv", "-f")
                ) {
                    continue;
                }
                if name == "touch" {
                    if let Some(file) = word
                        .strip_prefix("--reference=")
                        .or_else(|| word.strip_prefix("-r"))
                    {
                        check(&hook_operand(file, places, home, false)?, false, true)?;
                        continue;
                    }
                }
                if !supported {
                    if let Some(value) = hook_option_value(word) {
                        check(&hook_option_path(value, places, home)?, false, true)?;
                        continue;
                    }
                }
                if supported || word.contains(['/', '\\', ':', '=']) {
                    return Ok(wildcard);
                }
                continue;
            }
            // Opaque command text (ha-unread-a) is not a file operand.
            if !supported && word.contains(['"', '<', '>']) && !written_absolute(word) {
                continue;
            }
            if word.contains('*')
                && word
                    .rsplit(['/', '\\'])
                    .next()
                    .is_some_and(|f| f.starts_with('.'))
            {
                measured = false;
            }
            let path = hook_operand(word, places, home, hook_pattern(name))?;
            // The home expansions in n101 grant ordinary files only. A
            // protected home path keeps the no-hook question.
            check(
                &path,
                FILE_COMMANDS.contains(&name) && !word.starts_with(HOME_MARK),
                tree,
            )?;
            paths.push(path);
        }
        if matches!(name, "cp" | "mv") {
            let (dest, sources) = paths.split_last().ok_or(Ordinary)?;
            if sources.is_empty() {
                return Err(Ordinary);
            }
            // Into a directory, each source supplies an implicit basename.
            if resolve(dest, true).is_some() {
                for source in sources {
                    check(&dest.join(source.file_name().ok_or(Ordinary)?), true, tree)?;
                }
            }
        }
        rest = match tail {
            [] => break,
            [('&', Read::Bare), ('&', Read::Bare), more @ ..]
            | [('|', Read::Bare), ('|', Read::Bare), more @ ..]
            | [('|' | ';', Read::Bare), more @ ..] => more,
            _ => return Ok(wildcard),
        };
    }
    Ok(if measured && !incoming {
        Some(HookShell::Measured(command.to_owned()))
    } else if outside {
        Some(HookShell::Wildcard { incoming })
    } else {
        None
    })
}

fn hook_pattern(name: &str) -> bool {
    // hc-out-k and hc-in-d check the directory only. A link among the
    // matches is not resolved. ls leaves it alone, touch changes its target's time.
    !hook_supported(name) || matches!(name, "touch" | "ls")
}

fn hook_operand(
    word: &str,
    places: &Places,
    home: Option<&Path>,
    pattern: bool,
) -> Result<PathBuf, HookBlock> {
    let path = hook_path(word, places, home, pattern)?;
    if word.starts_with('/') && !path.is_absolute() {
        return Err(HookBlock::Ordinary);
    }
    Ok(path)
}

fn hook_path(
    word: &str,
    places: &Places,
    home: Option<&Path>,
    pattern: bool,
) -> Result<PathBuf, HookBlock> {
    use HookBlock::Ordinary;
    if word.is_empty()
        || word.starts_with("//")
        || word.starts_with('\\')
        || word.as_bytes().get(1) == Some(&b':') && !written_absolute(word)
        || cfg!(windows) && word.contains('%')
    {
        return Err(Ordinary);
    }
    // Collapsing a named directory followed by .. would skip resolving a link.
    // hc-out-d covers only leading parent components.
    let below_home = word.strip_prefix(HOME_MARK);
    let mut named = false;
    for part in below_home.unwrap_or(word).split(['/', '\\']) {
        match part {
            ".." if named => return Err(Ordinary),
            "" | "." | ".." => {}
            _ => named = true,
        }
    }
    let mut path = if let Some(rest) = below_home {
        let below = Path::new(rest.trim_start_matches('/'));
        if below.as_os_str().is_empty()
            || below.has_root()
            || matches!(below.components().next(), Some(Component::Prefix(_)))
        {
            return Err(Ordinary);
        }
        let home = home.ok_or(Ordinary)?;
        let path = normalize(&home.join(below));
        if same_path(&path, home) {
            return Err(Ordinary);
        }
        path
    } else {
        normalize(&shell_path(word, places))
    };
    if word.contains('*') || pattern && word.contains(['?', '[']) {
        let file = word.rsplit(['/', '\\']).next().ok_or(Ordinary)?;
        if !pattern || word[..word.len() - file.len()].contains(['*', '?', '[']) || !path.pop() {
            return Err(Ordinary);
        }
    }
    Ok(path)
}

/// The path a shell word names: Git Bash's drive form, `/d/…` or `/d`, names that drive's folder,
/// as the comparator judges a file command's path (fixtures/settings/add-dir-120x40-and-print.json,
/// print-accept-edits). Keep a slash path with no drive as written, outside every working
/// directory. Git Bash roots it at its installation (measured on 2026-12-14, ticket 34).
fn shell_path(word: &str, places: &Places) -> PathBuf {
    let bytes = word.as_bytes();
    let drive = bytes.len() >= 2
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes.get(2).is_none_or(|c| *c == b'/');
    match drive {
        true => {
            let letter = char::from(bytes[1]).to_ascii_uppercase();
            let rest = word.get(3..).unwrap_or("").replace('/', "\\");
            normalize(Path::new(&format!("{letter}:\\{rest}")))
        }
        false if word.starts_with('/') => PathBuf::from(word),
        false => places.resolve(Path::new(word)),
    }
}

/// Whether Windows reads `word` as an absolute path: one that starts with a slash or a
/// backslash, or a drive and one of them.
fn written_absolute(word: &str) -> bool {
    let bytes = word.as_bytes();
    let separator = |c: Option<&u8>| matches!(c, Some(b'/' | b'\\'));
    separator(bytes.first())
        || (bytes.len() >= 2
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && separator(bytes.get(2)))
}

/// The words of a simple command, split at whitespace the shell reads as a separator, the quotes
/// and escaping backslashes removed.
fn shell_words(part: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current: Option<String> = None;
    for (c, kind) in lex(part).0 {
        match kind {
            Read::Bare if c.is_whitespace() => words.extend(current.take()),
            Read::Mark => {
                current.get_or_insert_with(String::new);
            }
            _ => current.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(current);
    words
}

/// `path` in the POSIX form a rule writes an absolute path in, `/d/…` for `D:\…`, as the Read
/// prompt's session choice names a folder (fixtures/authorization/read-outside-prompt-120x40.json:
/// '{rootPosix}/outside', the drive 'D:' as '/d').
pub fn posix_path(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let bytes = text.as_bytes();
    match bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        true => format!(
            "/{}{}",
            char::from(bytes[0]).to_ascii_lowercase(),
            text[2..].trim_end_matches('/')
        ),
        false => text,
    }
}

/// The session rule the Read prompt's second choice adds for `folder`: a Read rule for anything
/// in it, written with its POSIX form after `/`, as the comparator writes it (static reading of
/// its bundle, chunk-7efwbsvy.js, which renders the rule as 'allow reading from {folder}').
pub fn read_folder_rule(folder: &Path) -> Rule {
    Rule {
        tool: "Read".to_owned(),
        content: Some(format!("/{}/**", posix_path(folder))),
    }
}

/// Whether a path rule's gitignore-style pattern matches `path`: `//d/…` is an absolute POSIX
/// path (a drive letter after `//`; `//D:/…` never matches), `~/` the home directory, `D:/…` an
/// absolute drive path, `/` and `./` the project root, and any other pattern is relative to the
/// project root, matching at any depth when it holds no `/`. `**` matches any number of folders
/// and `*` any text within one. Case is ignored, as Windows paths are.
fn path_matches(pattern: &str, path: &Path, places: &Places) -> bool {
    let forward = |path: &Path| path.to_string_lossy().replace('\\', "/");
    let pattern = pattern.replace('\\', "/");
    let root = places.working.first().map(|root| forward(root));
    let anchored = if let Some(rest) = pattern.strip_prefix("//") {
        let (drive, rest) = rest.split_once('/').unwrap_or((rest, ""));
        let mut letters = drive.chars();
        match (letters.next(), letters.next()) {
            (Some(letter), None) if letter.is_ascii_alphabetic() => format!("{letter}:/{rest}"),
            _ => return false,
        }
    } else if let Some(rest) = pattern.strip_prefix("~/") {
        let Some(home) = &places.home else {
            return false;
        };
        format!("{}/{rest}", forward(home))
    } else if is_drive_path(&pattern) {
        pattern
    } else {
        let Some(root) = root else {
            return false;
        };
        let rest = pattern
            .strip_prefix('/')
            .or_else(|| pattern.strip_prefix("./"));
        match rest {
            Some(rest) => format!("{root}/{rest}"),
            None if pattern.trim_end_matches('/').contains('/') => format!("{root}/{pattern}"),
            None => format!("{root}/**/{pattern}"),
        }
    };
    let lower = |text: &str| text.to_lowercase();
    let pattern = lower(&anchored);
    let target = lower(&forward(&normalize(path)));
    let pattern: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let target: Vec<&str> = target.split('/').filter(|s| !s.is_empty()).collect();
    segments_match(&pattern, &target)
}

fn is_drive_path(pattern: &str) -> bool {
    let bytes = pattern.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'/'
}

/// Whether path segments match pattern segments, `**` standing for any number of segments.
fn segments_match(pattern: &[&str], target: &[&str]) -> bool {
    match pattern.split_first() {
        None => target.is_empty(),
        Some((&"**", rest)) => (0..=target.len()).any(|at| segments_match(rest, &target[at..])),
        Some((segment, rest)) => target.split_first().is_some_and(|(first, others)| {
            segment_matches(segment, first) && segments_match(rest, others)
        }),
    }
}

/// Whether one path segment matches a pattern segment, where `*` matches any text and `?` one
/// character.
fn segment_matches(pattern: &str, segment: &str) -> bool {
    if !pattern.contains('?') {
        return wildcard(pattern, segment);
    }
    let pattern: Vec<char> = pattern.chars().collect();
    let segment: Vec<char> = segment.chars().collect();
    fn walk(p: &[char], s: &[char]) -> bool {
        match p.split_first() {
            None => s.is_empty(),
            Some(('*', rest)) => (0..=s.len()).any(|at| walk(rest, &s[at..])),
            Some(('?', rest)) => !s.is_empty() && walk(rest, &s[1..]),
            Some((c, rest)) => s.first() == Some(c) && walk(rest, &s[1..]),
        }
    }
    walk(&pattern, &segment)
}

/// Whether `path` lies in `dir`, ignoring case. An empty `dir` holds nothing.
fn inside(path: &Path, dir: &Path) -> bool {
    let parts = |path: &Path| -> Vec<String> {
        normalize(path)
            .components()
            .map(|part| part.as_os_str().to_string_lossy().to_lowercase())
            .collect()
    };
    let (path, dir) = (parts(path), parts(dir));
    !dir.is_empty() && path.len() >= dir.len() && path[..dir.len()] == dir[..]
}

/// Whether two paths name the same file, ignoring case as Windows does.
pub fn same_path(one: &Path, other: &Path) -> bool {
    let key = |path: &Path| normalize(path).to_string_lossy().to_lowercase();
    key(one) == key(other)
}

/// `path` with `.` removed and `..` taken back, without touching the filesystem.
fn normalize(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            other => normal.push(other.as_os_str()),
        }
    }
    normal
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn rule(text: &str) -> Rule {
        Rule::parse(text).unwrap()
    }

    pub(super) fn places() -> Places {
        Places {
            working: vec![PathBuf::from(r"D:\p\ws")],
            home: Some(PathBuf::from(r"D:\p")),
        }
    }

    #[test]
    fn bash_readings_respect_quote_boundaries() {
        assert_eq!(
            dollar_quotes(r#"echo $'a\'b\\' "$'x'" 'a$' "#),
            "echo 'a\u{fffd}\u{fffd}b\u{fffd}\u{fffd}' \"$'x'\" 'a$' "
        );
        assert_eq!(
            unquoted_substitutions(r#"echo "a $(echo ')' \) "$(date)") c""#),
            r#"echo "a "$(echo ')' \) ""$(date)"")" c""#
        );
        assert_eq!(
            unquoted_substitutions(r#"echo "a `echo \`` b $(open""#),
            r#"echo "a "`echo \``" b $(open""#
        );
        for command in [
            r#"echo "\$(date)""#,
            r#"echo "a $(echo "$(date)"""#,
            r#"echo "a `date""#,
            r#"echo '$(' "text" '`date`'"#,
        ] {
            assert_eq!(unquoted_substitutions(command), command);
        }
    }

    /// A command with more readings than the limit has none, and is asked about.
    #[test]
    fn bash_readings_end_at_the_limit() {
        assert_eq!(bash_readings("mkdir x", 0), Some(Vec::new()));
        assert_eq!(
            bash_readings("mkdir x # note", 1),
            Some(vec!["mkdir x ".to_owned()])
        );
        assert_eq!(bash_readings("mkdir x # note", 0), None);
    }

    /// fixtures/settings/permission-rule-forms-print.json, the Bash wildcard group.
    #[test]
    fn bash_rules_match_words_prefixes_and_the_legacy_form() {
        assert!(bash_matches("mkdir *", "mkdir c09-marker"));
        assert!(bash_matches("mkdir *", "mkdir"));
        assert!(!bash_matches("mk *", "mkdir c09-marker"));
        assert!(bash_matches("mkdir*", "mkdir c09-marker"));
        assert!(bash_matches("mkdir:*", "mkdir c09-marker"));
        assert!(bash_matches("git *", "git --version"));
        assert!(bash_matches("mkdir marker", "mkdir marker"));
        assert!(!bash_matches("mkdir marker", "mkdir marker2"));
        assert!(bash_matches("npm run *:test", "npm run unit:test"));
    }

    #[test]
    fn commands_split_at_operators_outside_quotes() {
        assert_eq!(
            split_command("mkdir c09-a && mkdir c09-b"),
            ["mkdir c09-a", "mkdir c09-b"]
        );
        assert_eq!(split_command("a || b; c | d"), ["a", "b", "c", "d"]);
        assert_eq!(split_command("echo 'a && b'"), ["echo 'a && b'"]);
        assert_eq!(
            shell_words("mkdir \"a b\" -p c"),
            ["mkdir", "a b", "-p", "c"]
        );
    }

    /// fixtures/settings/permission-rule-forms-print.json, the Edit and Read groups.
    #[test]
    fn path_rules_are_gitignore_globs_from_the_project_root() {
        let places = places();
        let file = PathBuf::from(r"D:\p\ws\src\a.txt");
        let matches = |pattern: &str| path_matches(pattern, &file, &places);
        assert!(matches("src/**"));
        assert!(matches("/src/**"));
        assert!(matches("./src/**"));
        assert!(matches("src/*.txt"));
        assert!(matches("**/*.txt"));
        assert!(matches("*.txt"));
        assert!(!matches("*.md"));
        assert!(matches("~/ws/src/**"));
        assert!(matches("D:/p/ws/src/**"));
        assert!(matches("//d/p/ws/src/**"));
        assert!(!matches("//D:/p/ws/src/**"));
        assert!(matches("SRC/A.TXT"));
        assert!(!matches("secret/**"));
    }

    /// A lone `&` runs what follows as a command of its own, so it splits like `;`; the `&` of a
    /// redirection does not, and an escaped or quoted operator is an argument.
    #[test]
    fn a_background_ampersand_splits_and_escapes_do_not() {
        assert_eq!(
            split_command("mkdir x & python evil.py"),
            ["mkdir x", "python evil.py"]
        );
        assert_eq!(
            split_command("git status 2>&1 | cat"),
            ["git status 2>&1", "cat"]
        );
        assert_eq!(split_command("make &> log.txt"), ["make &> log.txt"]);
        assert_eq!(
            split_command(r"git log \' ; rm -rf x ; echo \'"),
            [r"git log \'", "rm -rf x", r"echo \'"]
        );
        assert_eq!(split_command(r"echo a\;b"), [r"echo a\;b"]);
        assert_eq!(
            shell_words(r#"mkdir a\ b "c d" 'e'"#),
            ["mkdir", "a b", "c d", "e"]
        );
    }

    #[test]
    fn expansions_substitutions_redirections_and_home_words_are_hidden() {
        for part in [
            "rm -rf ~",
            "rm -rf ~/x",
            "cp a HOME=~",
            "rm -rf $HOME",
            "rm -rf \"$HOME\"",
            "rm -rf ${HOME}",
            "touch $(curl example.invalid)",
            "git log `rm -rf x`",
            "git log \"$(rm -rf x)\"",
            "git status > ~/.bashrc",
            "git status >> log.txt",
            "cat < /etc/passwd",
            "cat <<EOF",
            "diff <(ls a) <(ls b)",
            "rm -rf {.,..}/x",
            "echo 'open",
            "echo $'\\x41'",
        ] {
            assert!(hidden(part), "{part}");
        }
        for part in [
            "git status",
            "git log HEAD~1",
            "echo '$HOME'",
            "echo 'a > b'",
            r"echo \$HOME",
            "echo c08-err >&2",
            "git status 2>&1",
            "git status 2>/dev/null",
            "echo cost $",
            "mkdir -p marker",
        ] {
            assert!(!hidden(part), "{part}");
        }
    }

    pub(super) fn removal_places() -> Places {
        Places {
            working: vec![PathBuf::from(r"D:\p\outer\ws")],
            home: Some(PathBuf::from(r"D:\p")),
        }
    }

    #[test]
    fn dangerous_removal_spellings() {
        let ws = PathBuf::from(r"D:\p\outer\ws");
        let outer = PathBuf::from(r"D:\p\outer");
        let drive = PathBuf::from(r"D:\");
        for (command, path) in [
            ("rm -rf .", &ws),
            ("rm -rf ./", &ws),
            ("rm -rf ../ws", &ws),
            ("rm -rf ../ws/", &ws),
            ("rm -rf ../WS", &PathBuf::from(r"D:\p\outer\WS")),
            ("rm -rf ..", &outer),
            ("rm -rf ../", &outer),
            ("rm -rf sub/../..", &outer),
            ("rm -fr .", &ws),
            ("rm -Rf .", &ws),
            ("rm -r -f .", &ws),
            ("rm -f -r ..", &outer),
            ("rm -rfv .", &ws),
            ("rm --recursive --force .", &ws),
            ("rm -r --force ..", &outer),
            ("rm -rf -- .", &ws),
            ("rm . -rf", &ws),
            ("rm -rf keep.txt ..", &outer),
            ("rm -rf \".\"", &ws),
            ("rm -rf '../ws'", &ws),
            ("\\rm -rf .", &ws),
            ("rm\t-rf\t.", &ws),
            ("rm -rf D:/p/outer/ws", &ws),
            ("rm -rf 'D:\\p\\outer\\ws'", &ws),
            ("rm -rf /d/p/outer", &outer),
            ("rm -rf D:/p", &PathBuf::from(r"D:\p")),
            ("rm -rf /d", &drive),
            ("rm -rf ../../../../..", &drive),
        ] {
            assert_eq!(
                dangerous_removal(command, &removal_places()).as_ref(),
                Some(path),
                "{command}"
            );
        }
    }

    #[test]
    fn dangerous_removal_near_cases() {
        for command in [
            // Not a recursive forced removal.
            "rm .",
            "rm -r .",
            "rm -f ..",
            "rm -ri .",
            "rm -rf --interactive=never .",
            "rm -rf --no-preserve-root ..",
            "rmdir ..",
            "rmdir ../ws",
            "mv . ../moved",
            "cp -r . ../copy",
            // A child, a sibling, and paths that merely contain the folder's name.
            "rm -rf sub",
            "rm -rf ./sub/deep",
            "rm -rf ../ws_sibling",
            "rm -rf ../ws2",
            "rm -rf ../w",
            "rm -rf D:/p/outer/ws_old",
            "rm -rf D:/p/other/ws",
            "rm -rf D:/p/outer/ws/sub",
            "rm -rf -- -x/../../victim",
            // Another command name, a wrapper, a chain, a pipe, a comment or a redirection.
            "RM -rf .",
            "/bin/rm -rf .",
            "command rm -rf .",
            "env rm -rf .",
            "sudo rm -rf .",
            "X=1 rm -rf .",
            "cd .. && rm -rf ws",
            "rm -rf . && echo done",
            "echo . | xargs rm -rf",
            "rm -rf .; echo done",
            "rm -rf . # clean",
            "rm -rf . > log",
            "(rm -rf .)",
            "sh -c 'rm -rf .'",
            // A variable, a substitution, a glob, braces, the home folder or an open quote.
            "rm -rf $PWD",
            "rm -rf \"$(pwd)\"",
            "rm -rf `pwd`",
            "rm -rf *",
            "rm -rf ../w?",
            "rm -rf {.,..}",
            "rm -rf ~",
            "rm -rf 'open",
            "rm -rf .\r./victim",
            "rm -rf \\\n..",
            // A space the shell does not split at, and a path relative to a drive's own folder.
            "rm -rf .\u{a0}tmp",
            "rm -rf .\u{2003}..",
            "rm -rf D:..",
            "rm -rf D:",
            "rm -rf D:ws",
            // Not a folder of the working directory's drive, or no folder at all.
            "rm -rf /",
            "rm -rf //server/share",
            "rm -rf ''",
            // PowerShell and cmd spellings.
            "Remove-Item -Recurse -Force .",
            "rd /s /q .",
        ] {
            assert_eq!(
                dangerous_removal(command, &removal_places()),
                None,
                "{command}"
            );
        }
        assert_eq!(dangerous_removal("rm -rf .", &Places::default()), None);
    }
}
