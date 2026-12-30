use super::{
    decimal, lex, mark_home, normalize, opened_groups, same_path, shell_words, split_command,
    unicode_blank, word_space, word_text, wrappers, HookBlock, Places, Read, FILE_COMMANDS,
    HOME_MARK,
};
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy)]
pub(super) enum Protected {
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

pub(super) fn protected_name(name: &str) -> Option<Protected> {
    if !name.starts_with('.') {
        return None;
    }
    let name = name.trim_end_matches(['.', ' ']);
    PROTECTED_NAMES
        .iter()
        .find_map(|&(key, kind)| key.eq_ignore_ascii_case(name).then_some(kind))
}

pub(super) fn protected_pattern(read: &[(char, Read)]) -> bool {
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

pub(super) fn mentions_protected_name(text: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || "/\\'\"=;:|&<>(){}`,+%!#".contains(c))
        .any(|part| protected_name(part.strip_prefix('@').unwrap_or(part)).is_some())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum HookShell {
    Measured(String),
    Wildcard { incoming: bool },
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
pub(super) fn tree_word_and_root(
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

pub(super) fn tree_names_root(command: &str, inspect_quotes: bool) -> bool {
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

pub(super) fn hook_option_value(word: &str) -> Option<&str> {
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

pub(super) fn shell_targets_allowed(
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
pub(super) fn check_hook_paths(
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

/// Resolve shell words natively on Unix. On Windows, Git Bash's drive form, `/d/…` or `/d`, names that drive's folder,
/// as the comparator judges a file command's path (fixtures/settings/add-dir-120x40-and-print.json,
/// print-accept-edits). Keep a slash path with no drive as written, outside every working
/// directory. Git Bash roots it at its installation (measured on 2026-12-14, ticket 34).
pub(super) fn shell_path(word: &str, places: &Places) -> PathBuf {
    if !cfg!(windows) {
        return places.resolve(Path::new(word));
    }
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
pub(super) fn written_absolute(word: &str) -> bool {
    let bytes = word.as_bytes();
    let separator = |c: Option<&u8>| matches!(c, Some(b'/' | b'\\'));
    separator(bytes.first())
        || (bytes.len() >= 2
            && bytes[0].is_ascii_alphabetic()
            && bytes[1] == b':'
            && separator(bytes.get(2)))
}
