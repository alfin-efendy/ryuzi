//! What a Bash command does, as the grouped tool row counts it: a search, a read or a listing
//! (f02-terminal-interaction R79, decision D26: a classification for display, which decides
//! nothing about running the command). It follows the reference's `isSearchOrReadCommand`
//! (chunk-apeq4vjx.js `U9i`), with the shell lexer standing in for the reference's parser.

use super::operands::read_free;
use super::shell_lexing::{joined_lines, lex, shell_words, split_command, without_comments, Read};

/// Whether a command searches, reads or lists. A command that does none of these counts as a
/// plain shell command.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CommandClass {
    pub search: bool,
    pub read: bool,
    pub list: bool,
}

/// The commands that search (`Sor`).
const SEARCH: [&str; 8] = [
    "find", "grep", "rg", "ag", "ack", "locate", "which", "whereis",
];
/// The commands that read (`kor`).
const READ: [&str; 15] = [
    "cat", "head", "tail", "less", "more", "wc", "stat", "file", "strings", "jq", "awk", "cut",
    "sort", "uniq", "tr",
];
/// The commands that list (`wor`).
const LIST: [&str; 3] = ["ls", "tree", "du"];
/// The commands a classified command may hold that supply no class of their own (`bor`).
const NEUTRAL: [&str; 5] = ["echo", "printf", "true", "false", ":"];
/// The `find` actions that run or write something (`Bjn`, with the `-rm` gate on).
const FIND_ACTIONS: [&str; 11] = [
    "-exec",
    "-execdir",
    "-ok",
    "-okdir",
    "-delete",
    "-rm",
    "-fprint",
    "-fprint0",
    "-fprintf",
    "-fls",
    "-files0-from",
];

fn known(word: &str) -> bool {
    SEARCH.contains(&word)
        || READ.contains(&word)
        || LIST.contains(&word)
        || NEUTRAL.contains(&word)
}

/// Whether `command` surely changes no file: each part of it searches, reads, lists, prints its own
/// words, waits or asks git what it knows, without a redirection to a file or a command inside
/// another. It saves comparing the files around it, so what is not sure is no such command.
pub fn only_reads(command: &str) -> bool {
    let command = without_quiet_output(&without_comments(&joined_lines(command)));
    let (read, closed) = lex(&command);
    let acts = |(c, kind): &(char, Read)| match kind {
        Read::Bare => "><($`".contains(*c),
        Read::Double => "$`".contains(*c),
        Read::Mark | Read::Literal => false,
    };
    let parts = split_command(&command);
    closed && !read.iter().any(acts) && !parts.is_empty() && parts.iter().all(|p| part_reads(p))
}

/// `command` without what sends its output to nowhere or its errors to its output.
fn without_quiet_output(command: &str) -> String {
    const QUIET: [&str; 5] = [
        "2>&1",
        "2>/dev/null",
        "2> /dev/null",
        ">/dev/null",
        "> /dev/null",
    ];
    let mut text = command.to_owned();
    for quiet in QUIET {
        let mut from = 0;
        while let Some(at) = text[from..].find(quiet).map(|at| from + at) {
            let end = at + quiet.len();
            let next = text[end..].chars().next();
            if next.is_none_or(|c| c.is_whitespace() || ";|&".contains(c)) {
                text.replace_range(at..end, " ");
            }
            from = at + 1;
        }
    }
    text
}

fn part_reads(part: &str) -> bool {
    /// The programs asked for their version alone.
    const VERSIONED: [&str; 12] = [
        "bun", "cargo", "deno", "gh", "go", "node", "npm", "pnpm", "python", "python3", "rustc",
        "yarn",
    ];
    let words = shell_words(part);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let Some((name, words)) = words.split_first() else {
        return false;
    };
    let has = |options: &[&str]| {
        let mut starts = words
            .iter()
            .flat_map(|word| options.iter().map(move |o| (word, o)));
        starts.any(|(word, option)| word.starts_with(option))
    };
    match *name {
        ":" | "cd" | "echo" | "false" | "printf" | "pwd" | "true" => true,
        "sleep" => read_free(part),
        "git" => git_reads(words),
        // The lines of a file by their numbers.
        "sed" => match words {
            ["-n", lines, files @ ..] => {
                let lines = lines.strip_suffix('p').unwrap_or_default();
                let numbers = |c: char| c.is_ascii_digit() || c == ',' || c == '$';
                !lines.is_empty()
                    && lines.chars().all(numbers)
                    && !files.iter().any(|word| word.starts_with('-'))
            }
            _ => false,
        },
        // A program can write files and start others.
        "awk" => {
            let acts = |word: &&str| {
                [">", "|", "@", "system"]
                    .iter()
                    .any(|act| word.contains(act))
                    || word.starts_with('-') && !word.starts_with("-F")
            };
            !words.iter().any(acts)
        }
        // A second file is the one it writes.
        "uniq" => words.iter().filter(|word| !word.starts_with('-')).count() < 2,
        "less" | "more" | "tree" if has(&["-o", "-O", "--log-file", "--LOG-FILE"]) => false,
        "file" if has(&["-C", "--compile"]) => false,
        "rg" if has(&["--pre"]) => false,
        "sort" if has(&["--compress-program"]) => false,
        name if VERSIONED.contains(&name) => matches!(words, ["--version" | "-V" | "-v"]),
        _ => {
            let class = command_class(part);
            class.search || class.read || class.list
        }
    }
}

/// Whether git, given `words`, leaves the files as they are: it tells what it knows, or changes the
/// index or a name of its own alone.
fn git_reads(words: &[&str]) -> bool {
    const READING: [&str; 25] = [
        "--version",
        "add",
        "blame",
        "branch",
        "cat-file",
        "check-ignore",
        "count-objects",
        "describe",
        "diff",
        "diff-index",
        "diff-tree",
        "for-each-ref",
        "grep",
        "log",
        "ls-files",
        "ls-tree",
        "merge-base",
        "name-rev",
        "remote",
        "rev-list",
        "rev-parse",
        "shortlog",
        "show",
        "show-ref",
        "status",
    ];
    /// What writes to a file or starts a program.
    const WRITING: [&str; 5] = ["--output", "--ext-diff", "--textconv", "-O", "--open-files"];
    let mut words = words.iter();
    let command = loop {
        match words.next() {
            Some(&"-C") => _ = words.next(),
            Some(&("--no-pager" | "-P")) => {}
            Some(command) => break *command,
            None => return false,
        }
    };
    let mut rest = words.clone();
    if rest.any(|word| WRITING.iter().any(|option| word.starts_with(option))) {
        return false;
    }
    match command {
        "stash" => matches!(words.next(), Some(&("list" | "show"))),
        "worktree" => matches!(words.next(), Some(&"list")),
        command => READING.contains(&command),
    }
}

/// The class of `command`. Every part must be a search, read, list or neutral command and at
/// least one must not be neutral; a redirection to anything but `/dev/null`, a cat here-document,
/// `sort` writing a file and a `find` action that runs or writes something leave it unclassified.
pub fn command_class(command: &str) -> CommandClass {
    let none = CommandClass::default();
    // The input check refuses a control character other than a tab and a line feed.
    if command
        .chars()
        .any(|c| (c < ' ' && c != '\t' && c != '\n') || ('\u{7f}'..='\u{9f}').contains(&c))
    {
        return none;
    }
    if !first_word(command).is_some_and(known) {
        return none;
    }
    // Above the parser limit (chunk-36wx91gt.js, VP), IE returns the original string
    // as one segment and Sie reports no redirections. JS lengths count UTF-16 units.
    let long = command.encode_utf16().count() > 10_000;
    let segments = if long {
        vec![command.trim().to_owned()]
    } else {
        let (text, substitutions) = without_here_document_bodies(&joined_lines(command));
        // Sie reads the command after s2t, and finds no redirection above the parser limit.
        if command.contains('>') && spelled_length(command) <= 10_000 {
            let mut checked = text.clone();
            for substitution in &substitutions {
                checked.push('\n');
                checked.push_str(substitution);
            }
            if !only_null_output(
                &without_comments(&checked),
                !command.contains(['<', '$', '`']),
            ) {
                return none;
            }
        }
        split_command(&without_forced_pipes(&without_comments(&text)))
    };
    let mut class = none;
    let mut counted = false;
    for part in segments {
        let words: Vec<&str> = part.split_whitespace().collect();
        // The name ends where a redirection starts, which is no part of the command.
        let name = if long {
            words.first().copied().unwrap_or_default()
        } else {
            first_word(&part).unwrap_or_default()
        };
        if NEUTRAL.contains(&name) {
            continue;
        }
        if !known(name) || (cat_alone(&part) && command.contains("<<")) {
            return none;
        }
        let writes = match name {
            "sort" => words.iter().any(|word| sort_output(word)),
            "find" => words.iter().enumerate().any(|(at, word)| {
                FIND_ACTIONS.contains(word)
                    && !((word.starts_with("-exec") || word.starts_with("-ok"))
                        && words.get(at + 1).is_some_and(|next| known(next)))
            }),
            _ => false,
        };
        if writes {
            return none;
        }
        counted = true;
        class.search |= SEARCH.contains(&name);
        class.read |= READ.contains(&name);
        class.list |= LIST.contains(&name);
    }
    if counted {
        class
    } else {
        none
    }
}

/// The first word of the command after any comment lines and escaped line breaks (`H9i`): the
/// characters up to a blank or one of `|&;<>()`.
fn first_word(command: &str) -> Option<&str> {
    let mut rest = command.trim_start();
    loop {
        let skipped = if rest.starts_with('#') {
            rest.find('\n').map(|end| &rest[end + 1..])
        } else {
            rest.strip_prefix("\\\n")
        };
        match skipped {
            Some(after) => rest = after.trim_start(),
            None => break,
        }
    }
    let end = rest
        .find(|c: char| c.is_whitespace() || "|&;<>()".contains(c))
        .unwrap_or(rest.len());
    Some(&rest[..end]).filter(|word| !word.is_empty())
}

/// The command without the lines of each here-document's body and its closing delimiter, and the
/// commands of the substitutions in each closed body whose delimiter is not quoted, which the
/// parser reads (chunk-pec0gqd9.js, `jn`).
fn without_here_document_bodies(command: &str) -> (String, Vec<String>) {
    let mut kept = Vec::new();
    let mut substitutions = Vec::new();
    let mut body = String::new();
    let mut ends: Vec<(String, bool, bool)> = Vec::new();
    for line in command.split('\n') {
        if let Some((end, tabs, quoted)) = ends.first() {
            let closing = if *tabs {
                line.trim_start_matches('\t')
            } else {
                line
            };
            if closing == end {
                if !quoted {
                    substitutions.extend(body_substitutions(&body));
                }
                body.clear();
                ends.remove(0);
            } else {
                body.push_str(line);
                body.push('\n');
            }
            continue;
        }
        kept.push(line);
        ends.extend(here_document_ends(line));
    }
    (kept.join("\n"), substitutions)
}

/// The commands of the `$(…)` and backquoted substitutions in a here-document body. A backslash
/// takes the character after it, and `$((` starts arithmetic, not a command.
fn body_substitutions(body: &str) -> Vec<String> {
    let chars: Vec<char> = body.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '\\' => at += 2,
            '$' if chars.get(at + 1) == Some(&'(') && chars.get(at + 2) != Some(&'(') => {
                let inner: String = chars[at + 2..].iter().collect();
                let read = lex(&inner).0;
                let mut depth = 0;
                let mut end = read.len();
                for (i, &(c, kind)) in read.iter().enumerate() {
                    match (c, kind) {
                        ('(', Read::Bare) => depth += 1,
                        (')', Read::Bare) if depth == 0 => {
                            end = i;
                            break;
                        }
                        (')', Read::Bare) => depth -= 1,
                        _ => {}
                    }
                }
                found.push(read[..end].iter().map(|(c, _)| c).collect());
                at += end + 3;
            }
            '`' => {
                let rest = &chars[at + 1..];
                let end = (0..rest.len())
                    .find(|&i| rest[i] == '`' && (i == 0 || rest[i - 1] != '\\'))
                    .unwrap_or(rest.len());
                found.push(rest[..end].iter().collect());
                at += end + 2;
            }
            _ => at += 1,
        }
    }
    found
}

/// The command without the pipe of each forced output redirection (`>|`), which separates no
/// commands.
fn without_forced_pipes(command: &str) -> String {
    let read = lex(command).0;
    read.iter()
        .enumerate()
        .filter(|&(at, entry)| {
            !(*entry == ('|', Read::Bare) && at > 0 && read[at - 1] == ('>', Read::Bare))
        })
        .map(|(_, (c, _))| c)
        .collect()
}

/// The length in UTF-16 units of the command `Sie` reads: `s2t` spells each `NUL` an output
/// redirection names as `/dev/null` (chunk-19h2agpx.js, `aB`) unless the command holds `<`, `$`
/// or a backquote.
fn spelled_length(command: &str) -> usize {
    let length = command.encode_utf16().count();
    if command.contains(['<', '$', '`']) {
        return length;
    }
    let spelled = command
        .to_ascii_lowercase()
        .match_indices("nul")
        .filter(|&(at, _)| {
            command[at + 3..]
                .chars()
                .next()
                .is_none_or(|c| c.is_whitespace() || "|&;)".contains(c))
                && command[..at].trim_end_matches([' ', '\t']).ends_with('>')
        })
        .count();
    length + spelled * ("/dev/null".len() - "nul".len())
}

/// The delimiters of the here-documents a line opens, whether each strips leading tabs, and
/// whether it is quoted: a delimiter that starts with a quote or a backslash takes its body as
/// written.
fn here_document_ends(line: &str) -> Vec<(String, bool, bool)> {
    let read = lex(line).0;
    let mut ends = Vec::new();
    let mut at = 0;
    while at + 1 < read.len() {
        let opens = read[at] == ('<', Read::Bare)
            && read[at + 1] == ('<', Read::Bare)
            && read.get(at + 2) != Some(&('<', Read::Bare))
            && (at == 0 || read[at - 1] != ('<', Read::Bare));
        if !opens {
            at += 1;
            continue;
        }
        at += 2;
        let tabs = read.get(at) == Some(&('-', Read::Bare));
        if tabs {
            at += 1;
        }
        while read.get(at).is_some_and(|(c, _)| *c == ' ' || *c == '\t') {
            at += 1;
        }
        let start = at;
        while read
            .get(at)
            .is_some_and(|&(c, kind)| kind != Read::Bare || !word_end(c))
        {
            at += 1;
        }
        let end: String = read[start..at]
            .iter()
            .filter(|(_, kind)| *kind != Read::Mark)
            .map(|(c, _)| c)
            .collect();
        if !end.is_empty() {
            let quoted = read.get(start).is_some_and(|(_, kind)| *kind == Read::Mark);
            ends.push((end, tabs, quoted));
        }
    }
    ends
}

fn word_end(c: char) -> bool {
    c.is_whitespace() || "|&;<>()".contains(c)
}

/// `cat` with nothing but options before the end or a redirection (`B9i`).
fn cat_alone(part: &str) -> bool {
    let Some(rest) = part.strip_prefix("cat") else {
        return false;
    };
    let mut rest = rest;
    loop {
        let trimmed = rest.trim_start();
        if trimmed.len() < rest.len() && trimmed.starts_with('-') {
            let end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
            rest = &trimmed[end..];
        } else {
            break;
        }
    }
    let rest = rest.trim_start();
    rest.is_empty() || rest.starts_with(['<', '>'])
}

/// A `sort` option that names an output file (`F9i`): `--output`, or `-` and letters with an `o`
/// among them.
fn sort_output(word: &str) -> bool {
    word.starts_with("--output")
        || word.strip_prefix('-').is_some_and(|flags| {
            flags
                .chars()
                .take_while(char::is_ascii_alphabetic)
                .any(|c| c == 'o')
        })
}

/// Whether every output redirection of the command goes to `/dev/null` (`Sie` after `s2t`): a
/// descriptor copy or close is none, `NUL` stands for `/dev/null` when the command holds no `<`,
/// `$` or backquote, and a target the parser cannot read plainly (an expansion, a quote joined to
/// other text, a leading `~`, `!` or `=`, a wildcard, a network device) is not allowed.
fn only_null_output(command: &str, nul_is_null: bool) -> bool {
    let read = lex(command).0;
    let mut at = 0;
    while at < read.len() {
        let (c, kind) = read[at];
        if kind != Read::Bare || !matches!(c, '>' | '<') {
            at += 1;
            continue;
        }
        if c == '<' {
            // A here-document or here-string is no file redirection; `<&` copies a descriptor.
            let mut next = at + 1;
            if matches!(read.get(next), Some(('<' | '&', Read::Bare))) {
                while matches!(read.get(next), Some(('<' | '&' | '-', Read::Bare))) {
                    next += 1;
                }
                at = next;
                continue;
            }
            let (target, after) = target(&read, next);
            if network(&target.text) {
                return false;
            }
            at = after;
            continue;
        }
        // A process substitution is no redirection.
        if read.get(at + 1) == Some(&('(', Read::Bare)) {
            at += 1;
            continue;
        }
        let mut next = at + 1;
        while read.get(next) == Some(&('>', Read::Bare)) {
            next += 1;
        }
        let copy = read.get(next) == Some(&('&', Read::Bare));
        let force = read.get(next) == Some(&('|', Read::Bare));
        if copy || force {
            next += 1;
        }
        if copy && read.get(next) == Some(&('-', Read::Bare)) {
            // A close takes no target; anything joined to it is read as one.
            if read
                .get(next + 1)
                .is_some_and(|&(c, kind)| kind != Read::Bare || !word_end(c))
            {
                return false;
            }
            at = next + 1;
            continue;
        }
        let (target, after) = target(&read, next);
        at = after;
        if target.text.is_empty() && !target.quoted {
            continue;
        }
        if target.mixed || target.expands {
            return false;
        }
        let text = target.text;
        if copy && text.starts_with('-') {
            return false;
        }
        if copy && !target.quoted && text.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if text.starts_with(['~', '!', '='])
            || text.contains(['*', '?', '['])
            || (copy
                && !text
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "./_-".contains(c)))
            || network(&text)
        {
            return false;
        }
        let null = text == "/dev/null"
            || (nul_is_null
                && !copy
                && !force
                && !target.quoted
                && text.eq_ignore_ascii_case("nul"));
        if !null {
            return false;
        }
    }
    true
}

fn network(target: &str) -> bool {
    target.starts_with("/dev/tcp/") || target.starts_with("/dev/udp/")
}

/// A redirection's target word.
struct Target {
    /// The word as the shell hands it on, without its quotes.
    text: String,
    /// It is a quoted string.
    quoted: bool,
    /// It joins quoted and unquoted text, or a backslash escape.
    mixed: bool,
    /// It holds a `$` or a backquote outside single quotes.
    expands: bool,
}

/// The target word that starts at `from` after any blanks, and where it ends.
fn target(read: &[(char, Read)], from: usize) -> (Target, usize) {
    let mut at = from;
    while read
        .get(at)
        .is_some_and(|&(c, kind)| kind == Read::Bare && (c == ' ' || c == '\t'))
    {
        at += 1;
    }
    let start = at;
    while read
        .get(at)
        .is_some_and(|&(c, kind)| kind != Read::Bare || !word_end(c))
    {
        at += 1;
    }
    let word = &read[start..at];
    let bare = word.iter().any(|(_, kind)| *kind == Read::Bare);
    let quoted_parts = word.iter().filter(|(_, kind)| *kind == Read::Mark).count();
    let whole_quote = !bare
        && quoted_parts == 2
        && matches!(word.first(), Some(('\'' | '"', Read::Mark)))
        && word.last().map(|(c, _)| *c) == word.first().map(|(c, _)| *c);
    let target = Target {
        text: word
            .iter()
            .filter(|(_, kind)| *kind != Read::Mark)
            .map(|(c, _)| c)
            .collect(),
        quoted: whole_quote,
        mixed: quoted_parts > 0 && !whole_quote,
        expands: word
            .iter()
            .any(|&(c, kind)| matches!(c, '$' | '`') && matches!(kind, Read::Bare | Read::Double)),
    };
    (target, at)
}

#[cfg(test)]
mod tests {
    use super::{command_class, only_reads, CommandClass};

    fn class(command: &str) -> (bool, bool, bool) {
        let CommandClass { search, read, list } = command_class(command);
        (search, read, list)
    }

    const NONE: (bool, bool, bool) = (false, false, false);
    const SEARCH: (bool, bool, bool) = (true, false, false);
    const READ: (bool, bool, bool) = (false, true, false);
    const LIST: (bool, bool, bool) = (false, false, true);

    #[test]
    fn each_set_supplies_its_class_and_a_nonmember_none() {
        for name in [
            "find", "grep", "rg", "ag", "ack", "locate", "which", "whereis",
        ] {
            assert_eq!(class(&format!("{name} x")), SEARCH, "{name}");
        }
        for name in [
            "cat", "head", "tail", "less", "more", "wc", "stat", "file", "strings", "jq", "awk",
            "cut", "sort", "uniq", "tr",
        ] {
            assert_eq!(class(&format!("{name} x")), READ, "{name}");
        }
        for name in ["ls", "tree", "du"] {
            assert_eq!(class(&format!("{name} x")), LIST, "{name}");
        }
        for command in [
            "mkdir made",
            "rm x",
            "git status",
            "python x.py",
            "Cat x",
            "cat2 x",
        ] {
            assert_eq!(class(command), NONE, "{command}");
        }
    }

    #[test]
    fn neutral_commands_alone_supply_no_class() {
        for command in [
            "echo hi",
            "printf hello",
            "true",
            "false",
            ":",
            "echo a && printf b",
        ] {
            assert_eq!(class(command), NONE, "{command}");
        }
        assert_eq!(class("echo start; cat x"), READ);
        assert_eq!(class("cat x; echo done"), READ);
    }

    #[test]
    fn mixtures_take_every_class_and_an_unknown_part_none() {
        assert_eq!(class("cat sample.txt | grep needle"), (true, true, false));
        assert_eq!(class("ls && cat x || grep y z"), (true, true, true));
        assert_eq!(class("cat sample.txt && mkdir made"), NONE);
        assert_eq!(class("ls\nrm x"), NONE);
        assert_eq!(class("ls & cat x"), (false, true, true));
        assert_eq!(class("(cat x)"), NONE);
        assert_eq!(class("{ cat x; }"), NONE);
        assert_eq!(class("FOO=1 cat x"), NONE);
    }

    #[test]
    fn skipped_segments_comments_and_continuations() {
        assert_eq!(class("# show it\ncat x"), READ);
        assert_eq!(class("cat x # rm y"), READ);
        assert_eq!(class("\\\ncat x"), READ);
        assert_eq!(class("cat a \\\n  b"), READ);
        assert_eq!(class("ls ; ; "), LIST);
    }

    #[test]
    fn the_first_command_decides_before_anything_else() {
        assert_eq!(class(""), NONE);
        assert_eq!(class("   "), NONE);
        assert_eq!(class("# only a comment"), NONE);
        assert_eq!(class("mkdir x && cat x"), NONE);
        assert_eq!(class("  cat x"), READ);
        assert_eq!(class("cat|grep x"), (true, true, false));
        assert_eq!(class("ls>/dev/null"), LIST);
        assert_eq!(class("echo a; ls>/dev/null"), LIST);
    }

    #[test]
    fn invalid_input_is_no_class() {
        assert_eq!(class("cat x\r"), NONE);
        assert_eq!(class("cat \u{7}x"), NONE);
        assert_eq!(class("cat \u{85}x"), NONE);
        assert_eq!(class("cat\tx"), READ);
    }

    #[test]
    fn output_in_a_comment_or_here_document_is_not_redirected() {
        assert_eq!(class("cat x # > out.txt"), READ);
        assert_eq!(class("grep x <<EOF\nx > out.txt\nEOF"), SEARCH);
    }

    #[test]
    fn output_in_a_here_document_substitution_is_redirected() {
        // The parser reads `$(…)` and backquotes in a body whose delimiter is not quoted
        // (chunk-pec0gqd9.js, jn), and Sie walks into them.
        assert_eq!(class("grep x <<EOF\n$(echo > out.txt)\nEOF"), NONE);
        assert_eq!(class("grep x <<EOF\na `echo > out.txt` b\nEOF"), NONE);
        assert_eq!(class("grep x <<EOF\n$(echo\n> out.txt)\nEOF"), NONE);
        assert_eq!(class("grep x <<EOF\n$(echo > /dev/null)\nEOF"), SEARCH);
        assert_eq!(class("grep x <<EOF\n\\$(echo > out.txt)\nEOF"), SEARCH);
        assert_eq!(class("grep x <<'EOF'\n$(echo > out.txt)\nEOF"), SEARCH);
        assert_eq!(class("grep x <<\\EOF\n$(echo > out.txt)\nEOF"), SEARCH);
    }

    #[test]
    fn a_forced_null_redirection_does_not_start_a_pipeline() {
        assert_eq!(class("cat x >|/dev/null"), READ);
        assert_eq!(class("cat x >|NUL"), NONE);
        // An escaped `>` is a word, and the pipe after it separates two commands.
        assert_eq!(class("grep x \\>| cat y"), (true, true, false));
    }

    #[test]
    fn long_commands_use_the_unsplit_text_like_the_parser_fallback() {
        let line = format!("cat {} && mkdir x", "a".repeat(9985));
        assert_eq!(line.len(), 10000);
        assert_eq!(class(&line), NONE);
        assert_eq!(class(&format!("{line} ")), READ);
        // IE's one segment is trimmed before B9i reads it.
        assert_eq!(
            class(&format!("  cat <<EOF\n{}\nEOF", "a".repeat(10_000))),
            NONE
        );
    }

    #[test]
    fn sie_reads_the_command_with_nul_spelled_out() {
        // s2t spells `NUL` as `/dev/null`, six units longer, before Sie meets the parser limit.
        let line = |pad: usize| format!("cat {} > out.txt > NUL", "a".repeat(pad));
        assert_eq!(line(9974).len(), 9994);
        assert_eq!(class(&line(9974)), NONE);
        assert_eq!(class(&line(9975)), READ);
    }

    #[test]
    fn output_redirections_allow_only_the_null_device() {
        assert_eq!(class("grep x y > /dev/null"), SEARCH);
        assert_eq!(class("grep x y 2>/dev/null"), SEARCH);
        assert_eq!(class("grep x y &>/dev/null"), SEARCH);
        assert_eq!(class("grep x y >> /dev/null"), SEARCH);
        assert_eq!(class("grep x y 2>&1"), SEARCH);
        assert_eq!(class("grep x y >&2"), SEARCH);
        assert_eq!(class("grep x y 2>&-"), SEARCH);
        assert_eq!(class("grep x y > NUL"), SEARCH);
        assert_eq!(class("grep x y 2>nul"), SEARCH);
        assert_eq!(class("grep x y > out.txt"), NONE);
        assert_eq!(class("grep x y >> out.txt"), NONE);
        assert_eq!(class("grep x y >| out.txt"), NONE);
        assert_eq!(class("grep x y >&out.txt"), NONE);
        assert_eq!(class("grep x y > \"/dev/null\""), SEARCH);
        assert_eq!(class("grep x y > '/dev/null'"), SEARCH);
        assert_eq!(class("grep x y > $OUT"), NONE);
        assert_eq!(class("grep x y > /dev/\"null\""), NONE);
        assert_eq!(class("grep x y > ~/null"), NONE);
        assert_eq!(class("grep x y > *.txt"), NONE);
        assert_eq!(class("grep x y > /dev/tcp/127.0.0.1/9"), NONE);
        assert_eq!(class("grep x y >&-1"), NONE);
        assert_eq!(class("grep x y >&a+b"), NONE);
        assert_eq!(class("grep x y 2>/dev/null > out.txt"), NONE);
        // NUL stands for the null device only where the command holds no '<', '$' or '`'.
        assert_eq!(class("grep x $Y > NUL"), NONE);
        assert_eq!(class("grep 'a>b' y"), SEARCH);
        assert_eq!(class("cat x < /dev/tcp/127.0.0.1/9 > /dev/null"), NONE);
        assert_eq!(class("cat < in.txt"), READ);
    }

    #[test]
    fn a_cat_here_document_is_no_read() {
        assert_eq!(class("cat <<EOF\nhello\nEOF"), NONE);
        assert_eq!(class("cat -n <<'EOF'\nhello\nEOF"), NONE);
        assert_eq!(class("cat <<EOF > out.txt\nhello\nEOF"), NONE);
        assert_eq!(class("grep hello <<EOF\nhello there\nEOF"), SEARCH);
        assert_eq!(class("cat -n x"), READ);
        assert_eq!(class("cat x <<< y"), READ);
    }

    #[test]
    fn sort_writing_a_file_is_no_read() {
        assert_eq!(class("sort x"), READ);
        assert_eq!(class("sort -r x"), READ);
        assert_eq!(class("sort -o out x"), NONE);
        assert_eq!(class("sort -ro out x"), NONE);
        assert_eq!(class("sort --output=out x"), NONE);
        assert_eq!(class("sort -n -k2 x"), READ);
    }

    #[test]
    fn find_actions_that_run_or_write_are_no_search() {
        assert_eq!(class("find . -name '*.rs'"), SEARCH);
        assert_eq!(class("find . -delete"), NONE);
        assert_eq!(class("find . -fprint out"), NONE);
        assert_eq!(class(r"find . -exec rm {} \;"), NONE);
        assert_eq!(class(r"find . -exec grep x {} \;"), SEARCH);
        assert_eq!(class(r"find . -execdir cat {} \;"), SEARCH);
        assert_eq!(class(r"find . -okdir wc {} \;"), SEARCH);
        assert_eq!(class("find . -rm"), NONE);
        assert_eq!(class("find . -fls out"), NONE);
    }

    #[test]
    fn a_command_only_reads_when_that_is_sure() {
        for command in [
            "cat a | grep x",
            "ls; echo hi",
            "sleep 1",
            "true",
            "cd sub && pwd",
            "git status",
            "git -C sub --no-pager log --oneline -5 2>&1 | head -20",
            "git diff HEAD~1 -- a 2>/dev/null",
            "git add -A && git status --short",
            "git stash list",
            "cargo --version",
            "sed -n '10,$p' a",
            "awk -F: '{ print $1 }' a",
            "grep -rn '->' src >/dev/null 2>&1",
            "grep 'a$' b # touch a",
            "sort a | uniq -c",
        ] {
            assert!(only_reads(command), "{command}");
        }
        for command in [
            "echo x > a",
            "echo $(touch a)",
            "echo `touch a`",
            "ls && touch a",
            "awk '{ print > \"b\" }' a",
            "awk -f program a",
            "awk 'BEGIN { system(\"touch a\") }'",
            "git commit -m x",
            "git checkout a",
            "git stash",
            "git log --output=a",
            "git -c alias.x='!touch a' x",
            "git",
            "sed -i 's/a/b/' a",
            "sed -n 'w b' a",
            "sed -n 1p -i a",
            "uniq a b",
            "tree -o a",
            "cat <(touch a)",
            "cat <<EOF\ntext\nEOF\ntouch a",
            "cat \"$(touch a)\"",
            "grep x a 2>&1b",
            "ls >/dev/nullx",
            "cargo build",
            "./cargo --version",
            "(touch a)",
            "ls 'a",
            "sort -o a a",
            "find . -delete",
            "make",
            "",
        ] {
            assert!(!only_reads(command), "{command}");
        }
    }
}
