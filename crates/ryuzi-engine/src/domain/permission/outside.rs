//! Workspace check for Bash in default and acceptEdits. The existing
//! evaluator still owns grants, explicit questions and denials.

use super::{
    before_comment, command_parts, joined_lines, lex, mark_home, normalize, operands,
    redirection_end, shell_path, word_text, wrappers, Ask, Decision, Places, Read, FILE_COMMANDS,
    HOME_MARK,
};
use std::path::{Path, PathBuf};

pub(super) fn check(
    policy: &super::Policy,
    command: &str,
    prior: &Decision,
    places: &Places,
    resolve: &impl Fn(&Path, bool) -> Option<PathBuf>,
    exact_compound: bool,
) -> Option<Ask> {
    // Preserve the existing write evaluator's questions about hidden syntax
    // and outside targets. A pipeline names the part requiring approval.
    match prior {
        Decision::Allow(_) | Decision::Ask(Ask::ShellPath { .. }) => {}
        Decision::Ask(Ask::ShellOutside { .. }) if command.contains('|') => {}
        Decision::Ask(Ask::Command(part)) => {
            if FILE_COMMANDS.contains(&part.split_whitespace().next().unwrap_or_default())
                || part.contains('>') && mark_home(part).is_some()
            {
                return None;
            }
        }
        _ => return None,
    }
    let roots = std::cell::LazyCell::new(|| {
        places
            .working
            .iter()
            .map(|dir| {
                dir.to_str()?;
                resolve(dir, true).filter(|p| p.to_str().is_some() && !p.as_os_str().is_empty())
            })
            .collect::<Option<Vec<_>>>()
    });
    let command = joined_lines(command);
    for (part, pipe) in command_parts(&command) {
        let marked = mark_home(&part);
        let (read, _) = lex(marked.as_deref().unwrap_or(&part));
        let (words, redirects, globs) = arguments(before_comment(&read));
        let check_path = |name: &str, word: &str| {
            // i6 rejects network paths and runtime-dependent path syntax
            // before attempting any filesystem access.
            if word.starts_with("//")
                || word.starts_with(r"\\")
                || word.starts_with(['~', '='])
                || word.contains(['$', '`'])
                || cfg!(windows) && word.contains('%')
                || name == "cd" && word == "-"
            {
                return Some(Ask::Command(part.clone()));
            }
            let roots = roots.as_deref().unwrap_or_default();
            let home = marked.is_some() || name == "cd" && word.starts_with(HOME_MARK);
            let glob = globs
                .iter()
                .any(|s| s == word || s.ends_with(word) && word.contains(['*', '?', '[']));
            // bash-whole-line-print.json: an explicit relative parent in the
            // exact line is covered. A link to a different target is not.
            if exact_compound && !glob && !home && word.split('/').any(|s| s == "..") {
                if let Some(root) = roots.first().filter(|_| Path::new(word).is_relative()) {
                    let path = normalize(&root.join(word));
                    if resolve(&path, false).as_ref() == Some(&path) {
                        return None;
                    }
                }
            }
            let ask = outside(name, word, home, glob, places, roots, resolve)?;
            Some(if pipe {
                Ask::OutsidePipe(part.clone())
            } else {
                ask
            })
        };
        for (name, word) in redirects {
            if let Some(ask) = check_path(name, &word) {
                return Some(ask);
            }
        }
        let Some(wrappers::Command {
            name,
            args,
            env_chdir,
        }) = wrappers::unwrapped(&words, false)
        else {
            continue;
        };
        if let Some(option) = env_chdir {
            return Some(Ask::EnvChdir(option));
        }
        if name == "find"
            && policy
                .find(super::Kind::Allow, "Bash", |pattern| {
                    super::has_wildcard(pattern) && super::bash_matches(pattern, &part)
                })
                .is_some()
        {
            if let Some(option) = operands::find_action(&args) {
                return Some(Ask::FindAction(option.into()));
            }
        }
        if operands::action(&name).is_none() {
            continue;
        }
        let paths = operands::paths(&name, &args);
        // wgt: an unquoted glob can expand even in an argument the
        // command's option parser would otherwise discard.
        for word in paths
            .iter()
            .chain(globs.iter().filter(|s| !paths.contains(s)))
        {
            if let Some(ask) = check_path(&name, word) {
                return Some(ask);
            }
        }
    }
    None
}

fn outside(
    name: &str,
    word: &str,
    home: bool,
    glob: bool,
    places: &Places,
    roots: &[PathBuf],
    resolve: &impl Fn(&Path, bool) -> Option<PathBuf>,
) -> Option<Ask> {
    let mut named = false;
    for segment in word.split(['/', '\\']) {
        match segment {
            ".." if named => return Some(Ask::ShellTraversal),
            "" | "." | ".." => {}
            _ => named = true,
        }
    }
    let word = if glob {
        let prefix = word.split(['*', '?', '[']).next().unwrap_or_default();
        match prefix.rsplit_once(['/', '\\']) {
            Some(("", _)) => "/",
            Some((dir, _)) => dir,
            None => ".",
        }
    } else {
        word
    };
    let under_home = word.strip_prefix(HOME_MARK).filter(|_| home);
    let root = roots.first().or_else(|| places.working.first());
    let path = if let Some(rest) = under_home {
        let Some(home) = &places.home else {
            return Some(Ask::Command(name.into()));
        };
        normalize(&home.join(rest.trim_start_matches('/')))
    } else if word.starts_with('/') && cfg!(windows) {
        shell_path(word, places)
    } else {
        normalize(&root.map_or_else(|| PathBuf::from(word), |base| base.join(word)))
    };
    let target = path.to_str().and_then(|_| resolve(&path, false));
    if let Some(target) = &target {
        if target.to_str().is_some() && roots.iter().any(|dir| target.starts_with(dir)) {
            return None;
        }
    }
    let target = target.unwrap_or_else(|| path.clone());
    let shown = if target != path {
        target.display().to_string()
    } else if let (Some(rest), Some(home)) = (under_home, &places.home) {
        format!("{}{rest}", home.display())
    } else if word.starts_with('/')
        || super::FILE_COMMANDS.contains(&name) && super::written_absolute(word)
    {
        word.to_owned()
    } else {
        target.display().to_string()
    };
    Some(Ask::ShellOutside {
        command: name.to_owned(),
        path: target,
        shown,
        working: places.working.clone(),
    })
}

type Redirect = (&'static str, String);

// Keep quoting through the operator scan. A quoted '<' is a word, and a
// descriptor copy, null device or here document has no file to check.
fn arguments(read: &[(char, Read)]) -> (Vec<String>, Vec<Redirect>, Vec<String>) {
    let mut words = Vec::new();
    let mut redirects = Vec::new();
    let mut globs = Vec::new();
    let mut at = 0;
    let bare = |i, c| read.get(i) == Some(&(c, Read::Bare));
    let mut destination = None;
    while at < read.len() {
        if bare(at, ' ') || bare(at, '\t') {
            at += 1;
            continue;
        }
        if bare(at, '&') && bare(at + 1, '>') {
            at += 1;
        }
        if bare(at, '<') || bare(at, '>') {
            if let Some(end) = redirection_end(read, at) {
                at = end;
                continue;
            }
            let input = bare(at, '<');
            if input && bare(at + 1, '<') {
                destination = Some("");
                at += 2 + usize::from(bare(at + 2, '<'));
                continue;
            }
            destination = Some(if input && !bare(at + 1, '>') {
                "Input redirection"
            } else {
                "Output redirection"
            });
            at += 1;
            if bare(at, '>') || bare(at, '&') || bare(at, '|') {
                at += 1;
            }
            continue;
        }
        let start = at;
        while at < read.len()
            && !matches!(read[at], (' ' | '\t' | '>' | '<', Read::Bare))
            && !(bare(at, '&') && bare(at + 1, '>'))
        {
            at += 1;
        }
        let raw = &read[start..at];
        let text = word_text(raw);
        if raw
            .iter()
            .any(|(c, kind)| *kind == Read::Bare && matches!(c, '*' | '?' | '['))
        {
            globs.push(text.clone());
        }
        match destination.take() {
            Some("") => {}
            Some(name) => redirects.push((name, text)),
            None if (bare(at, '<') || bare(at, '>')) && super::decimal(&text) => {}
            None => words.push(text),
        }
    }
    (words, redirects, globs)
}
