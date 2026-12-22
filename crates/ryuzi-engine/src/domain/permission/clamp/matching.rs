//! How a clamp reads a command and matches one part of it, as the comparator decides the commands
//! of fixtures/background/workflow-agent-clamp-print.json. A form the clamp cannot read for
//! certain is refused.

use std::sync::LazyLock;

use regex::Regex;

use super::super::shell_lexing::{unicode_blank, word_space, word_text};
use super::super::{bash_matches, has_here_document, has_wildcard, lex, split_command, Read};

/// Words that open or continue a control flow, declare a variable, or change how the words after
/// them are read.
const CONTROL_WORDS: [&str; 25] = [
    "if", "then", "elif", "else", "fi", "for", "while", "until", "do", "done", "case", "esac",
    "function", "select", "coproc", "[[", "{", "}", "declare", "typeset", "export", "readonly",
    "local", "unset", "unsetenv",
];

macro_rules! pattern {
    ($name:ident, $($text:expr),+) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(concat!($($text),+)).expect("a valid pattern"));
    };
}

// A backslash before a blank, before a line break that no blank precedes, or at the end.
pattern!(ESCAPE, r"\\[ \t]|(?:^|[^ \t])\\\n|\\$");

// Arithmetic on numbers alone, but not at the start of a quoted text. The parentheses inside it
// close in their order: Bash runs `$((a)|(b))` as a substitution.
pattern!(
    ARITHMETIC,
    r#"(^|[^"])\$\(\((?:0[xX][0-9a-fA-F]+|[0-9 \t+*/%<>&|^~!,-]"#,
    r"|\((?:0[xX][0-9a-fA-F]+|[0-9 \t+*/%<>&|^~!,-])*\))*\)\)"
);

// A line that ends with a here-document whose delimiter is quoted, so that its body is text. The
// delimiter holds no tab: behind `<<-` two different lines could end the body.
pattern!(
    DOCUMENT,
    r#"^([^#\\]*?)<<(-?)[ \t]*(?:'([^'\n\t]*)'|"([^"$`\\\n\t]*)"|\\([0-9A-Za-z_]+))[ \t]*$"#
);

// The redirections that end a part whose quoted characters stand as `x`; a here-string is input
// and no redirection to a file.
pattern!(
    TARGETS,
    r"^(?:[^<>]|<<<)*?(?P<end>(?:(?:[ \t]*&>>?|(?:[ \t]+[0-9]+|[ \t]*)(?:>[>|&]?|<&?))",
    r"[ \t]*[^ \t<>$&-][^ \t<>$&]*)*[ \t]*)$"
);

// What follows the brace of `{name}>`, a redirection that gives the variable its descriptor's
// number; one without a subscript may stand apart from its sign (chunk-10hp9tet.js `$n`).
pattern!(
    VARIABLE,
    r"^(?:\w|[^\x00-\x7F])+(?:(?:\[(?s:.*)\])?\}|\}[ \t]+)(?:[<>]|&>)"
);

// The variables that only shape what a command prints, with a value that names no path outside
// (chunk-apeq4vjx.js `ayt` and `h0`).
pattern!(
    ASSIGNMENT,
    r"^(?:(?:LANG|LC_ALL|LC_CTYPE)=(?i:C|POSIX|UTF-?8|[0-9A-Z_-]+\.UTF-?8)",
    r"|(?:GOEXPERIMENT|GOOS|GOARCH|CGO_ENABLED|GO111MODULE|RUST_BACKTRACE|RUST_LOG|NODE_ENV",
    r"|PYTHONUNBUFFERED|PYTHONDONTWRITEBYTECODE|PYTEST_DISABLE_PLUGIN_AUTOLOAD|PYTEST_DEBUG",
    r"|ANTHROPIC_API_KEY|LANGUAGE|LC_TIME|CHARSET|TERM|COLORTERM|NO_COLOR|FORCE_COLOR|TZ",
    r"|LS_COLORS|LSCOLORS|GREP_COLORS?|GCC_COLORS|TIME_STYLE|BLOCK_SIZE|BLOCKSIZE|COLUMNS|LINES",
    r"|CLICOLOR|CLICOLOR_FORCE|CI|DEBIAN_FRONTEND|GIT_TERMINAL_PROMPT)",
    r"=[0-9A-Za-z_-]+(?:[/.:][0-9A-Za-z_-]+)*)[ \t]+"
);

// A wrapper that runs the command after it (chunk-apeq4vjx.js `CA`).
pattern!(
    WRAPPER,
    r"^(?:timeout[ \t]+(?:(?:--(?:foreground|preserve-status|verbose)",
    r"|--(?:kill-after|signal)(?:=|[ \t]+)[0-9A-Za-z_.+-]+|-v|-[ks][ \t]*[0-9A-Za-z_.+-]+)[ \t]+)*",
    r"(?:--[ \t]+)?[0-9]+(?:\.[0-9]+)?[smhd]?",
    r"|(?:time|nohup|builtin|noglob|command(?:[ \t]+-p+)*|nice(?:[ \t]+-n[ \t]+-?[0-9]+|[ \t]+-[0-9]+)?",
    r"|stdbuf(?:[ \t]+-[ioe][LN0-9]+)+)(?:[ \t]+--)?)[ \t]+([^- \t](?s:.*))$"
);

// A command's name up to its first folder: nothing in it is a pattern or an assignment.
pattern!(NAME, r"^[\p{L}\p{M}\p{N}_.+:@%,~-]*(?:/|$)");

// A folder above, or a pattern that may stand for one. Git Bash takes a backslash for a slash.
pattern!(ABOVE, r"(?:^|[/\\])\.[.?*\[]");

/// The text of `command` whose parts are matched: without comments and the here-documents whose
/// bodies are text, its continued lines joined, and with a number in the place of arithmetic on
/// numbers. `None` when it holds a blank or a control character that programs read apart, or a
/// backslash that hides a blank.
pub(super) fn readable(command: &str) -> Option<String> {
    let control = |c: char| unicode_blank(c) || (c.is_control() && !matches!(c, '\t' | '\n'));
    if command.contains(control) || ESCAPE.is_match(command) {
        return None;
    }
    let mut text = String::new();
    let mut lines = command.split('\n');
    while let Some(line) = lines.next() {
        let start = DOCUMENT
            .captures(line)
            .filter(|start| !start[1].ends_with('<'));
        let Some(start) = start else {
            text.push_str(line);
            text.push('\n');
            continue;
        };
        // The line must start outside quotes, whatever a comment before it holds.
        let plain = !text.contains(['\'', '"', '\\']);
        if !(plain || lex(&text).1 && !text.contains(['#', '\\'])) || !lex(&start[1]).1 {
            return None;
        }
        text.push_str(&start[1]);
        text.push('\n');
        let end = [3, 4, 5].iter().find_map(|at| start.get(*at))?.as_str();
        lines.find(|line| match &start[2] {
            "-" => line.trim_start_matches('\t') == end,
            _ => *line == end,
        });
    }
    let text = plain_lines(&text);
    Some(ARITHMETIC.replace_all(&text, "${1}0").into_owned())
}

/// `text` without its comments and with its continued lines joined, in one pass as the shell
/// reads it: a backslash joins no line inside a comment or between single quotes, and a comment
/// may start the second of two joined lines.
fn plain_lines(text: &str) -> String {
    let mut plain = String::new();
    let mut quote = None;
    let mut starts_word = true;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '#' && quote.is_none() && starts_word {
            while chars.next_if(|c| *c != '\n').is_some() {}
            continue;
        }
        if c == '\\' && quote != Some('\'') {
            if chars.next_if_eq(&'\n').is_none() {
                plain.push(c);
                plain.extend(chars.next());
                starts_word = false;
            }
            continue;
        }
        plain.push(c);
        starts_word = quote.is_none() && matches!(c, ' ' | '\t' | '\n' | ';' | '&' | '|');
        quote = match (quote, c) {
            (Some(open), _) if open == c => None,
            (None, '\'' | '"') => Some(c),
            _ => quote,
        };
    }
    plain
}

/// Whether `text` does something its parts do not show: an expansion other than `$HOME`, a
/// substitution, a group, a list in braces, a redirection that sets a variable, a here-document, a
/// control word, a declaration or an open quote.
pub(super) fn unverifiable(text: &str) -> bool {
    let (read, closed) = lex(text);
    let structure = read.iter().enumerate().any(|(at, &(c, kind))| {
        let bare = kind == Read::Bare;
        let expanding = bare || kind == Read::Double;
        let after = &read[at + 1..];
        match c {
            '$' => {
                let name = after
                    .iter()
                    .map_while(|&(c, kind)| (kind != Read::Mark && word_character(c)).then_some(c));
                let sign = !bare && matches!(after, [(' ' | '\t', _) | ('"', Read::Mark), ..]);
                expanding && !sign && !name.eq("HOME".chars())
            }
            '`' => expanding,
            '(' | ')' => bare,
            '{' => {
                let word = after.iter().take_while(|entry| !word_space(entry));
                let word: String = word.map(|(c, _)| c).collect();
                let rest = || after.iter().map(|(c, _)| c).collect::<String>();
                let starts_word = at == 0
                    || matches!(
                        read[at - 1],
                        (' ' | '\t' | '\n' | ';' | '&' | '|' | '<' | '>', Read::Bare)
                    );
                bare && (word.contains(',')
                    || word.contains("..")
                    || starts_word && VARIABLE.is_match(&rest()))
            }
            _ => false,
        }
    });
    let control = |part: String| {
        let first = part.split_whitespace().next();
        first.is_some_and(|word| CONTROL_WORDS.contains(&word))
    };
    !closed || structure || has_here_document(text) || split_command(text).into_iter().any(control)
}

fn word_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `part` without the redirections that end it, or `None` when a word follows one, or when one
/// may name its file by an expansion, closes a descriptor or opens a file for reading and writing.
pub(super) fn without_targets(part: &str) -> Option<String> {
    let read = lex(part).0;
    let shape = read.iter().map(|&(c, kind)| match (c, kind) {
        // Bash expands the quoted name of a file once more after `>&`.
        ('$' | '`', _) => '$',
        (_, Read::Bare) if c.is_ascii() => c,
        _ => 'x',
    });
    let shape: String = shape.collect();
    let end = TARGETS.captures(&shape)?.name("end")?.start();
    Some(read[..end].iter().map(|(c, _)| c).collect())
}

/// Whether a rule with `content` admits `part`, which is `command` and the redirections after it:
/// an exact rule with either, a prefix or a wildcard with the command. Each also admits the
/// command behind an assignment or a wrapper that leaves it the same command, and a prefix or a
/// wildcard behind `xargs`.
pub(super) fn admits(content: &str, part: &str, command: &str) -> bool {
    let plain = unwrapped(command);
    if !has_wildcard(content) {
        return [part, command, &plain].contains(&content);
    }
    let forms = [spaced(command), spaced(&plain)];
    let forms = (forms.iter()).flat_map(|form| [Some(form.as_str()), form.strip_prefix(XARGS)]);
    let mut forms = forms.flatten();
    match content.strip_suffix(":*") {
        // The prefix ends at a word (chunk-apeq4vjx.js `p4`).
        Some(prefix) => {
            let prefix = spaced(prefix);
            forms.any(|form| {
                let rest = form.strip_prefix(&prefix);
                rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
            })
        }
        None => {
            let named = same_command(content, &plain);
            named
                && forms.any(|form| {
                    bash_matches(content, form)
                        && before_home(content, form)
                        && !in_assignment(content, form)
                })
        }
    }
}

const XARGS: &str = "xargs ";

/// Whether the text of `content` before its first wildcard ends before a word of `form` that
/// holds `$HOME`, which the comparator reads as one quoted text.
fn before_home(content: &str, form: &str) -> bool {
    let head = content.split('*').next().unwrap_or_default();
    form.find('$').is_none_or(|at| {
        let word = form[..at].rfind(' ').map_or(0, |blank| blank + 1);
        head.len() <= word
    })
}

/// Whether the first wildcard of `content`, when it ends the name of a command, stands in the
/// name of a variable that `form`, which `content` matches, gives a value before its command.
fn in_assignment(content: &str, form: &str) -> bool {
    let head = content.split('*').next().unwrap_or_default();
    let (at, word) = match head.rfind(' ') {
        Some(blank) => (blank + 1, &head[blank + 1..]),
        None => (0, head),
    };
    let name = !word.is_empty() && !word.contains('=') && !unwrapped(head).contains(' ');
    name && (form.get(at..)).is_some_and(|rest| ASSIGNMENT.is_match(rest))
}

/// Whether the first wildcard of `content`, when it ends the name of the command `plain`, leads
/// to no other command: by a folder above, a pattern or an assignment (chunk-apeq4vjx.js `gUr`),
/// or by a quoted blank, behind which one of them may stand. `plain` is the command
/// [`unwrapped`] gives, whose name keeps its quotes only around a blank.
fn same_command(content: &str, plain: &str) -> bool {
    let head = content.split('*').next().unwrap_or_default();
    let start = unwrapped(head);
    let start = start.strip_prefix(XARGS).unwrap_or(&start);
    if head.is_empty() || head.ends_with(' ') || start.contains(' ') {
        return true;
    }
    let plain = spaced(plain);
    let behind = plain.strip_prefix(XARGS).map(named);
    let name = behind.as_deref().unwrap_or(&plain).split(' ').next();
    let name = name.unwrap_or_default();
    let last = start.rfind('/').map_or(0, |slash| slash + 1);
    let read = NAME.is_match(name) && !name.contains(['\'', '"']);
    read && !name.get(last..).is_some_and(|rest| ABOVE.is_match(rest))
}

/// `command` without the assignments and the wrappers before it, its name as the shell reads it.
fn unwrapped(command: &str) -> String {
    let mut rest = command.trim();
    while let Some(found) = ASSIGNMENT.find(rest) {
        rest = &rest[found.end()..];
    }
    let mut text = named(rest);
    while let Some(inner) = WRAPPER.captures(&text).and_then(|found| found.get(1)) {
        text = named(inner.as_str());
    }
    text
}

/// `text` with the quotes and backslashes of its first word taken as the shell takes them.
fn named(text: &str) -> String {
    let (word, rest) = text.split_at(text.find(char::is_whitespace).unwrap_or(text.len()));
    match lex(word) {
        (read, true) => word_text(&read) + rest,
        _ => text.to_owned(),
    }
}

/// `text` with one space between its words.
fn spaced(text: &str) -> String {
    let words = text.split([' ', '\t']).filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join(" ")
}
