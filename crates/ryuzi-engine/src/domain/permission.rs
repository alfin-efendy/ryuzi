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
mod shell_lexing;
mod types;
pub(crate) use operands::action as bash_action;
use operands::{
    dangerous_removal, file_command, flagged, outside_question, path_needs_approval, read_free,
    redirection_path, unchecked_operand, FILE_COMMANDS,
};
pub use operands::{echoes_home, mkdir_output};
#[cfg(test)]
use shell_lexing::plain_command_words;
use shell_lexing::{
    bash_readings, before_comment, command_parts, decimal, digits_before_redirect,
    has_here_document, here_document_lines, joined_lines, lex, mark_home, opened_groups,
    part_has_unicode_blank, readings_with, redirection_end, shell_blanks, shell_words, tokens,
    unicode_blank, unquoted_substitutions, without_comments, word_space, word_text, Read,
    HOME_MARK, MOST_READINGS,
};
pub use shell_lexing::{command_substitution, hidden, split_command};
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

#[derive(Debug, Clone, PartialEq, Eq)]
enum HookShell {
    Measured(String),
    Wildcard { incoming: bool },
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

    pub(super) fn removal_places() -> Places {
        Places {
            working: vec![PathBuf::from(r"D:\p\outer\ws")],
            home: Some(PathBuf::from(r"D:\p")),
        }
    }
}
