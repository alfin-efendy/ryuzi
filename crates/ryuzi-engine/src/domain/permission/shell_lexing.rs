use super::FILE_COMMANDS;

/// How the shell reads one character of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Read {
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
pub(super) fn lex(command: &str) -> (Vec<(char, Read)>, bool) {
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
pub(super) const MOST_READINGS: usize = 256;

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
pub(super) fn bash_readings(command: &str, most: usize) -> Option<Vec<String>> {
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

pub(super) fn readings_with(
    command: &str,
    most: usize,
    extra: &[fn(&str) -> String],
) -> Option<Vec<String>> {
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
pub(super) fn unquoted_substitutions(command: &str) -> String {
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
pub(super) fn opened_groups(command: &str) -> String {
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
pub(super) fn plain_command_words(command: &str) -> String {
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

pub(super) fn joined_lines(command: &str) -> String {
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
pub(super) fn here_document_lines<'a>(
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
pub(super) fn without_comments(command: &str) -> String {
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
pub(super) fn shell_blanks(command: &str) -> String {
    command.replace(
        |c: char| !matches!(c, ' ' | '\t' | '\n') && (c.is_whitespace() || c.is_control()),
        "\u{fffd}",
    )
}

/// What the checks for parentheses and for a file command's path patterns read of a part: the
/// part up to a `#` that starts a word, which the shell reads as a comment when nothing before
/// it opens an expansion, a substitution, a group, a subscript or braces. With one of those
/// before it the whole part is read.
pub(super) fn before_comment(read: &[(char, Read)]) -> &[(char, Read)] {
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

pub(super) fn word_text(word: &[(char, Read)]) -> String {
    word.iter()
        .filter(|(_, kind)| *kind != Read::Mark)
        .map(|(c, _)| c)
        .collect()
}

/// Return the end of a descriptor copy, close, or null device redirection.
/// Stop at a shell separator so adjacent operators remain available to the reader.
pub(super) fn redirection_end(read: &[(char, Read)], at: usize) -> Option<usize> {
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

pub(super) fn word_space(&(c, kind): &(char, Read)) -> bool {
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
pub(super) fn has_here_document(part: &str) -> bool {
    if !part.contains("<<") {
        return false;
    }
    lex(part)
        .0
        .split(|entry| *entry != ('<', Read::Bare))
        .any(|run| run.len() == 2)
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
pub(crate) fn command_parts(command: &str) -> Vec<(String, bool)> {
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

/// `part` split where its command starts: the variable assignments it begins with as written
/// (`NAME=value`, `NAME+=value` or `NAME[index]=value`, each one word as the shell splits words,
/// its quotes kept), with the blanks after them, and the command after them, empty when there is
/// none. These are the words the comparator keeps as the command's assignments
/// (chunk-10hp9tet.js `dr`: the `variable_assignment` nodes before the command's name).
pub fn leading_assignments(part: &str) -> (&str, &str) {
    let assignment = |word: &str| {
        let name = word.trim_start_matches(|c: char| c == '_' || c.is_ascii_alphanumeric());
        let after = match name.strip_prefix('[') {
            Some(index) => index.split_once(']').map_or("", |(_, after)| after),
            None => name,
        };
        word.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
            && (after.starts_with('=') || after.starts_with("+="))
    };
    let mut start = None;
    for ((at, _), entry) in part.char_indices().zip(lex(part).0) {
        match (word_space(&entry), start) {
            (true, Some(from)) if assignment(&part[from..at]) => start = None,
            (true, Some(from)) => return part.split_at(from),
            (false, None) => start = Some(at),
            _ => {}
        }
    }
    match start {
        Some(from) if !assignment(&part[from..]) => part.split_at(from),
        _ => (part, ""),
    }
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
pub(super) fn unicode_blank(c: char) -> bool {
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
pub(super) fn part_has_unicode_blank(remaining: &mut &str, part: &str) -> bool {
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
pub(super) fn digits_before_redirect(part: &str) -> bool {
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

// Only horizontal shell blanks separate these tokens. Newlines must never be folded.
pub(super) fn tokens(command: &str) -> Vec<&str> {
    command
        .split([' ', '\t'])
        .filter(|s| !s.is_empty())
        .collect()
}

pub(super) fn decimal(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit())
}

/// Stands for the home directory at the start of a word (see [`mark_home`]).
pub(super) const HOME_MARK: char = '\u{e000}';

/// `part` with [`HOME_MARK`] in place of the home directory a word starts with: a bare `~`, or
/// `$HOME` bare or in double quotes, alone or before a `/`. None when no word starts so, or when
/// the part already holds the mark.
pub(super) fn mark_home(part: &str) -> Option<String> {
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

/// The words of a simple command, split at whitespace the shell reads as a separator, the quotes
/// and escaping backslashes removed.
pub(super) fn shell_words(part: &str) -> Vec<String> {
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
