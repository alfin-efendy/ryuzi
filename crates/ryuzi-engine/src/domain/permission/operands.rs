//! Bash path operands and verbs from chunk-apeq4vjx.js (p0, LBr).
//! These describe files to check. They never grant permission to run a command.

use super::{
    hidden, hook_option_value, inside, joined_lines, lex, mark_home, normalize, operands,
    same_path, shell_path, shell_words, split_command, tokens, word_space, word_text, wrappers,
    written_absolute, Ask, Places, Read, HOME_MARK,
};
use std::path::{Component, Path, PathBuf};

pub(crate) fn action(name: &str) -> Option<&'static str> {
    Some(match name {
        "cd" => "change directories to",
        "ls" => "list files in",
        "find" => "search files in",
        "mkdir" => "create directories in",
        "touch" => "create or modify files in",
        "rm" => "remove files from",
        "rmdir" => "remove directories from",
        "mv" => "move files to/from",
        "cp" => "copy files to/from",
        "cat" => "concatenate files from",
        "head" => "read the beginning of files from",
        "tail" => "read the end of files from",
        "sort" => "sort contents of files from",
        "uniq" => "filter duplicate lines from files in",
        "wc" => "count lines/words/bytes in files from",
        "cut" => "extract columns from files in",
        "paste" => "merge files from",
        "column" => "format files from",
        "tr" => "transform text from files in",
        "file" => "examine file types in",
        "stat" => "read file stats from",
        "diff" => "compare files from",
        "awk" => "process text from files in",
        "gawk" => "process text from files in",
        "mawk" => "process text from files in",
        "nawk" => "process text from files in",
        "strings" => "extract strings from files in",
        "hexdump" => "display hex dump of files from",
        "od" => "display octal dump of files from",
        "base64" => "encode/decode files from",
        "nl" => "number lines in files from",
        "tac" => "read files (reversed) from",
        "man" => "read manual page files from",
        "rev" => "read files (reversed lines) from",
        "fold" => "wrap lines of files from",
        "expand" => "convert tabs in files from",
        "unexpand" => "convert spaces in files from",
        "fmt" => "reformat files from",
        "comm" => "compare files from",
        "cmp" => "compare files from",
        "pr" => "paginate files from",
        "numfmt" => "reformat numbers in files from",
        "tsort" => "sort files from",
        "grep" => "search for patterns in files from",
        "egrep" => "search for patterns in files from",
        "fgrep" => "search for patterns in files from",
        "rg" => "search for patterns in files from",
        "sed" => "edit files in",
        "git" => "access files with git from",
        "jq" => "process JSON from files in",
        "sha256sum" => "compute SHA-256 checksums for files in",
        "sha1sum" => "compute SHA-1 checksums for files in",
        "md5sum" => "compute MD5 checksums for files in",
        "tee" => "write to files in",
        "Input redirection" => "read files in",
        _ => return None,
    })
}

// II. Long switches and options with optional attached arguments both
// leave the next word alone. An unknown flag ends value skipping.
struct Options {
    switches: &'static str,
    valued: &'static str,
    attached: &'static str,
    long: &'static str,
    long_valued: &'static str,
}

fn options(name: &str) -> Option<Options> {
    Some(match name {
        "cut" => Options {
            switches: "nswz",
            valued: "bcdf",
            attached: "",
            long: "--complement --only-delimited --zero-terminated",
            long_valued: "--bytes --characters --delimiter --fields --output-delimiter",
        },
        "paste" => Options {
            switches: "sz",
            valued: "d",
            attached: "",
            long: "--serial --zero-terminated",
            long_valued: "--delimiters",
        },
        "column" => Options {
            switches: "txdemLJhV",
            valued: "cosNOClEHRTWrip",
            attached: "",
            long: "--table --fillrows --table-noheadings --table-header-repeat --table-maxout --keep-empty-lines --json",
            long_valued: "--separator --output-separator --output-width --table-name --table-order --table-column --table-columns --table-columns-limit --table-noextreme --table-hide --table-right --table-truncate --table-wrap --tree --tree-id --tree-parent",
        },
        "tac" => Options {
            switches: "br",
            valued: "s",
            attached: "",
            long: "--before --regex",
            long_valued: "--separator",
        },
        "fold" => Options {
            switches: "bs",
            valued: "w",
            attached: "",
            long: "--bytes --spaces",
            long_valued: "--width",
        },
        "expand" => Options {
            switches: "i",
            valued: "t",
            attached: "",
            long: "--initial",
            long_valued: "--tabs",
        },
        "unexpand" => Options {
            switches: "af",
            valued: "t",
            attached: "",
            long: "--all --first-only",
            long_valued: "--tabs",
        },
        "fmt" => Options {
            switches: "csumn",
            valued: "wgdl",
            attached: "",
            long: "--crown-margin --split-only --tagged-paragraph --uniform-spacing",
            long_valued: "--width --goal --prefix",
        },
        "comm" => Options {
            switches: "123iz",
            valued: "",
            attached: "",
            long: "--check-order --nocheck-order --total --zero-terminated",
            long_valued: "--output-delimiter",
        },
        "cmp" => Options {
            switches: "blsvxzh",
            valued: "",
            attached: "",
            long: "--print-bytes --verbose --quiet --silent",
            long_valued: "--ignore-initial --bytes",
        },
        "pr" => Options {
            switches: "acdFfJmprtTv",
            valued: "hlwWoND",
            attached: "einsS",
            long: "--across --show-control-chars --double-space --form-feed --join-lines --merge --no-file-warnings --omit-header --omit-pagination --show-nonprinting --expand-tabs --output-tabs --number-lines --separator --sep-string",
            long_valued: "--header --length --width --page-width --indent --first-line-number --date-format --columns",
        },
        "numfmt" => Options {
            switches: "z",
            valued: "d",
            attached: "",
            long: "--grouping --zero-terminated --debug --header",
            long_valued: "--from --to --from-unit --to-unit --format --padding --delimiter --field --round --suffix --invalid",
        },
        _ => return None,
    })
}

fn listed(list: &str, word: &str) -> bool {
    list.split_ascii_whitespace().any(|s| s == word)
}

impl Options {
    fn takes_value(&self, flag: &str) -> Option<bool> {
        if flag.starts_with("--") {
            if flag.contains('=') || listed(self.long, flag) {
                return Some(false);
            }
            return listed(self.long_valued, flag).then_some(true);
        }
        if super::decimal(&flag[1..]) {
            return Some(false);
        }
        let mut letters = flag[1..].chars();
        while let Some(c) = letters.next() {
            if self.switches.contains(c) {
                continue;
            }
            if self.attached.contains(c) {
                return Some(false);
            }
            return self
                .valued
                .contains(c)
                .then_some(letters.as_str().is_empty());
        }
        Some(false)
    }
}

// LS and II stop interpreting options at the first operand.
fn positional<'a>(name: &str, args: &'a [String]) -> &'a [String] {
    let mut spec = options(name);
    let mut start = 0;
    while let Some(arg) = args.get(start) {
        if !arg.starts_with('-') || arg == "-" {
            break;
        }
        start += 1;
        if arg == "--" {
            break;
        }
        match spec.as_ref().and_then(|flags| flags.takes_value(arg)) {
            Some(true) => start += 1,
            None => spec = None,
            _ => {}
        }
    }
    args.get(start..).unwrap_or_default()
}

pub(super) fn paths(name: &str, args: &[String]) -> Vec<String> {
    let ordinary = || positional(name, args);
    match name {
        "ls" if ordinary().is_empty() => vec![".".into()],
        "cd" => vec![ordinary().first().cloned().unwrap_or_else(|| {
            if args.last().is_some_and(|a| a == "-") {
                "-".into()
            } else {
                super::HOME_MARK.to_string()
            }
        })],
        "grep" | "egrep" | "fgrep" | "rg" | "awk" | "mawk" | "nawk" | "gawk" | "sed" | "jq" => {
            program(name, args)
        }
        "git" => git(args),
        "find" => find(args),
        // Deliberately stricter than MEASURED/outside-gaps.md (sort-o-attached).
        // Judge both attached outputs like sort-o-spaced, retaining all ordinary paths.
        "sort" => args
            .iter()
            .take_while(|arg| *arg != "--")
            .filter_map(|arg| {
                arg.strip_prefix("-o")
                    .or_else(|| arg.strip_prefix("--output="))
            })
            .filter(|file| !file.is_empty())
            .map(str::to_owned)
            .chain(ordinary().iter().cloned())
            .collect(),
        "man" => manual(args),
        "tee" => ordinary()
            .iter()
            .filter(|s| {
                !matches!(
                    s.as_str(),
                    "/dev/null" | "/dev/stdout" | "/dev/stderr" | "/dev/tty"
                )
            })
            .cloned()
            .collect(),
        "tr" => {
            let delete = args
                .iter()
                .any(|arg| arg.starts_with('-') && arg.contains('d'));
            ordinary()
                .iter()
                .skip(if delete { 1 } else { 2 })
                .cloned()
                .collect()
        }
        _ => ordinary().to_vec(),
    }
}

// _gt, dgt, EFe, sed and jq. A program supplied by a flag makes the
// first positional word a file. Some flags themselves name input files.
fn program(name: &str, args: &[String]) -> Vec<String> {
    let values = match name {
        "git" => "-A --after-context -B --before-context -C --context -m --max-count --max-depth --threads",
        "rg" => "-t --type -T --type-not -g --glob -m --max-count --max-depth -r --replace -A --after-context -B --before-context -C --context",
        "jq" => "--arg --argjson --args --jsonargs -L --library-path --indent --tab",
        "sed" => "",
        _ if name.ends_with("awk") => "-F --field-separator -v --assign",
        _ => "--exclude --include --exclude-dir --include-dir -m --max-count -A --after-context -B --before-context -C --context",
    };
    let (expressions, files) = match name {
        "jq" => ("-e --expression", "-f --from-file"),
        "sed" => ("-e --expression", "-f --file"),
        _ if name.ends_with("awk") => ("-e --source", "-f --file -E --exec"),
        _ => ("-e --regexp", "-f --file"),
    };
    let grep = expressions.ends_with("regexp");
    let mut paths = Vec::new();
    let mut supplied = false;
    let mut options = true;
    let mut positional = false;
    let mut args_iter = args.iter();
    while let Some(arg) = args_iter.next() {
        if options && arg == "--" {
            options = false;
            continue;
        }
        if options && arg.starts_with('-') && (arg != "-" || name == "jq") {
            let (flag, value) = arg
                .split_once('=')
                .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
            let pattern_file = listed(files, flag)
                || grep
                    && value.is_none()
                    && flag.ends_with('f')
                    && flag[1..].bytes().all(|c| c.is_ascii_alphabetic());
            if pattern_file
                || grep && matches!(flag, "--exclude-from" | "--include-from" | "--ignore-file")
            {
                supplied |= pattern_file;
                if let Some(file) = value.or_else(|| args_iter.next().map(String::as_str)) {
                    paths.push(file.to_owned());
                }
            } else if name == "jq" && matches!(flag, "--slurpfile" | "--rawfile") {
                paths.extend(args_iter.nth(1).cloned());
            } else if listed(expressions, flag) || listed(values, flag) {
                supplied |= listed(expressions, flag);
                if value.is_none() {
                    args_iter.next();
                }
            } else if let Some(file) = arg.strip_prefix("-f").filter(|s| !s.is_empty()) {
                supplied = true;
                paths.push(file.into());
            } else if name == "sed" && arg.contains(['e', 'f']) || grep && arg.starts_with("-e") {
                supplied = true;
            }
            continue;
        }
        if positional && name != "sed" {
            for key in files.split_ascii_whitespace() {
                if let Some(rest) = arg.strip_prefix(key) {
                    if let Some(file) = rest
                        .strip_prefix('=')
                        .or_else(|| (key.len() == 2 && !rest.is_empty()).then_some(rest))
                    {
                        paths.push(file.into());
                    }
                }
            }
        }
        if options && name != "jq" {
            positional = true;
            options = false;
        }
        if supplied {
            paths.push(arg.clone());
        }
        supplied = true;
    }
    if paths.is_empty()
        && (name == "rg"
            || grep
                && args
                    .iter()
                    .any(|a| matches!(a.as_str(), "-r" | "-R" | "--recursive")))
    {
        paths.push(".".into());
    }
    paths
}

// wCn, Xvn and the git entry of p0.
fn git(args: &[String]) -> Vec<String> {
    fn join(base: &str, path: &str) -> String {
        if base.is_empty()
            || super::written_absolute(path)
            || path.starts_with(['~', super::HOME_MARK])
        {
            path.into()
        } else {
            format!("{}/{path}", base.trim_end_matches('/'))
        }
    }
    let mut base = String::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if !arg.starts_with('-') {
            let mut paths = match arg.as_str() {
                "grep" => program("git", args.as_slice()),
                "diff" => {
                    let mut after = false;
                    args.filter(|s| {
                        if after {
                            return true;
                        }
                        after = *s == "--";
                        *s == "-" || !s.starts_with('-')
                    })
                    .cloned()
                    .collect()
                }
                _ => return vec![],
            };
            if arg == "grep" && paths.is_empty() {
                return vec![if base.is_empty() { ".".into() } else { base }];
            }
            for path in &mut paths {
                *path = join(&base, path);
            }
            if arg == "diff" {
                paths.retain(|s| !device(s));
            }
            return paths;
        }
        if let Some(dir) = arg.strip_prefix("--work-tree=") {
            base = join(&base, dir);
        } else if listed("-C -c --git-dir --work-tree --namespace --super-prefix --config-env --attr-source --shallow-file", arg) {
            if let Some(dir) = args.next() {
                if matches!(arg.as_str(), "-C" | "--work-tree") {
                    base = join(&base, dir);
                }
            }
        }
    }
    vec![]
}

fn device(path: &str) -> bool {
    matches!(
        path,
        "/dev/null"
            | "/dev/stdin"
            | "/dev/stdout"
            | "/dev/stderr"
            | "/dev/tty"
            | "/proc/self/fd/0"
            | "/proc/self/fd/1"
            | "/proc/self/fd/2"
    ) || path.strip_prefix("/dev/fd/").is_some_and(super::decimal)
}

fn manual(args: &[String]) -> Vec<String> {
    let local = args.iter().any(|arg| {
        arg == "--local-file" || arg.starts_with('-') && !arg.starts_with("--") && arg.contains('l')
    });
    let mut paths = Vec::new();
    let mut config = false;
    for arg in args {
        if config {
            paths.push(arg.clone());
            config = false;
            continue;
        }
        config = matches!(arg.as_str(), "-C" | "--config-file");
        let mut add = |s: &str| {
            if !s.is_empty()
                && (local || s.contains(['/', '\\']) || s.starts_with(['~', '.', super::HOME_MARK]))
            {
                paths.push(s.to_owned());
            }
        };
        if !arg.starts_with('-') {
            add(arg);
        } else {
            if let Some((_, value)) = arg.split_once('=') {
                add(value);
            }
            if !arg.starts_with("--") {
                if let Some(value) = arg.get(2..) {
                    add(value);
                }
            }
            if let Some(i) = arg.find(['/', '\\', '~', super::HOME_MARK]) {
                add(&arg[i..]);
            }
        }
    }
    paths
}

// Qce and Bjn in chunk-10hp9tet.js. A predicate's argument can spell
// an action literally, as in "find . -name -delete".
pub(super) fn find_action(args: &[String]) -> Option<&str> {
    let mut words = args.iter().map(String::as_str);
    while let Some(arg) = words.next() {
        if listed(
            "-exec -execdir -ok -okdir -delete -rm -fprint -fprint0 -fprintf -fls -files0-from",
            arg,
        ) {
            return Some(arg);
        }
        if listed(
            "-name -iname -path -ipath -lname -ilname -regex -iregex -wholename -iwholename \
             -samefile -newer -anewer -cnewer -mnewer -perm -user -group -uid -gid -size -type \
             -xtype -fstype -inum -links -used -context -amin -cmin -mmin -atime -ctime -mtime \
             -mindepth -maxdepth -printf -regextype -flags -Bnewer -Btime -Bmin -xattrname",
            arg,
        ) || arg.strip_prefix("-newer").is_some_and(|s| {
            s.len() == 2
                && s.starts_with(['a', 'B', 'c', 'm'])
                && s.ends_with(['a', 'B', 'c', 'm', 't'])
        }) {
            words.next();
        }
    }
    None
}

// p0.find has two passes. The first collects ordinary starting points
// and path predicates. The second also recognizes BSD starting points
// and skips predicate values and the commands supplied to -exec.
fn find(args: &[String]) -> Vec<String> {
    fn predicate(arg: &str) -> bool {
        listed("-newer -anewer -cnewer -mnewer -samefile -path -wholename -ilname -lname -ipath -iwholename", arg)
            || arg.strip_prefix("-newer").is_some_and(|s| {
                s.len() == 2 && s.starts_with(['a','c','m','B','t']) && s.ends_with(['a','c','m','t','B'])
            })
    }
    let mut roots = Vec::new();
    let mut expression = false;
    let mut words = args.iter();
    while let Some(arg) = words.next() {
        if arg == "--" {
            roots.extend(words.cloned());
            break;
        }
        if arg.starts_with('-') {
            if !matches!(arg.as_str(), "-H" | "-L" | "-P") {
                expression = true;
                if predicate(arg) {
                    roots.extend(words.next().cloned());
                }
            }
        } else if !expression && !arg.is_empty() {
            roots.push(arg.clone());
        }
    }
    if roots.is_empty() {
        roots.push(".".into());
    }

    let mut add = |arg: &str| {
        if !arg.is_empty() && !roots.iter().any(|s| s == arg) {
            roots.push(arg.into());
        }
    };
    let mut leading = true;
    let mut flags = true;
    let mut words = args.iter().map(String::as_str).peekable();
    while let Some(arg) = words.next() {
        let option = arg
            .strip_prefix('-')
            .map(|s| s.trim_start_matches(['E', 'H', 'L', 'P', 'X', 'd', 's', 'x']));
        flags &= leading && option.is_some();
        let attached = option
            .and_then(|s| s.strip_prefix('f'))
            .filter(|s| flags && !s.is_empty());
        if let Some(file) = attached {
            add(file);
            add(words.peek().copied().unwrap_or_default());
        }
        leading &= match option {
            Some(suffix) => suffix.is_empty() || suffix.starts_with(['D', 'O', 'f']),
            None => !arg.starts_with(['(', '!']),
        };
        let number = words
            .peek()
            .is_some_and(|s| super::decimal(s.trim_start_matches(['-', '+'])));
        if listed("-exec -execdir -ok -okdir", arg) {
            let mut placeholder = false;
            for word in words.by_ref() {
                if word == ";" || word == "+" && placeholder {
                    break;
                }
                placeholder = word.contains("{}");
            }
        } else if predicate(arg) || listed("-files0-from -Bnewer", arg) || option == Some("f") {
            add(words.next().unwrap_or_default());
        } else if arg == "-fprintf" {
            let value = words.nth(1).unwrap_or_default();
            if attached.is_some() {
                add(value);
            }
        } else if option == Some("D") || listed(
            "-name -iname -regex -iregex -perm -user -group -uid -gid -size -type -xtype -fstype \
             -inum -links -used -context -amin -cmin -mmin -atime -ctime -mtime -mindepth -maxdepth \
             -printf -regextype -flags -Btime -Bmin -xattrname -fls -fprint -fprint0 -limit -since \
             -asince -Bsince -csince -msince -S", arg)
            || number && matches!(arg, "-depth" | "-exit") {
            words.next();
        } else if (option.is_none() || arg == "-") && !matches!(arg, "(" | "!") && (leading || !matches!(arg, ")" | ",")) {
            add(arg);
        }
    }
    roots
}

/// Commands that create, change or remove files: in acceptEdits they run when every path they
/// name lies in a working directory, and otherwise the approval names the path
/// (fixtures/authorization/bash-default-deny-print.json for `mkdir`; the others, and paths outside,
/// observed in probe evidence e55720c8-0424-42ce-83e0-e30a2cce3910). The comparator's list
/// also holds `sed`, which this build asks about.
pub(super) const FILE_COMMANDS: [&str; 6] = ["mkdir", "touch", "rm", "rmdir", "mv", "cp"];

pub(super) fn redirection_path(read: &[(char, Read)], word: &str, places: &Places) -> PathBuf {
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

/// Patterns and a parent after a directory name require approval even under a rule
/// for the part's text (measured on 2026-12-14, ticket 34).
pub(super) fn path_needs_approval(read: &[(char, Read)]) -> bool {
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

/// Whether a command part that hides nothing only waits or prints its own words: `sleep N`, or
/// `echo`. It needs no rule, as the comparator runs 'sleep 8; echo c08-late' in print mode without
/// one (fixtures/authorization/bash-process-control-print.json, the clamped timeout). Other
/// commands the comparator reads as read-only are not measured.
pub(super) fn read_free(part: &str) -> bool {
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
pub(super) fn flagged(part: &str) -> Option<String> {
    let words = shell_words(part);
    let (name, arguments) = words.split_first()?;
    let option = arguments.iter().any(|argument| argument.starts_with('-'));
    (matches!(name.as_str(), "cp" | "mv") && option).then(|| name.clone())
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
pub(super) fn dangerous_removal(command: &str, places: &Places) -> Option<PathBuf> {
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

pub(super) fn outside_question(
    name: &str,
    paths: &[(PathBuf, String)],
    places: &Places,
) -> Option<Ask> {
    let (path, shown) = paths.iter().find(|(path, _)| {
        (cfg!(windows) && path.to_str().is_some_and(|s| s.starts_with('/')))
            || places.holding(path).is_none()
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
pub(super) fn file_command(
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
pub(super) fn unchecked_operand(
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

#[cfg(test)]
mod tests {
    use super::super::tests::removal_places;
    use super::*;

    #[test]
    fn bash_outside_option_values_and_patterns_are_not_files() {
        for (command, expected) in [
            ("grep -C 2 --regexp ../pattern ./input", "./input"),
            ("rg -g ../pattern term input", "input"),
            ("awk -v k=../val -F : ../script input", "input"),
            ("sed -e ../script input", "input"),
            ("cut -nd ../separator -- -file", "-file"),
            ("fold --width 8 input --width 9", "input --width 9"),
            ("pr -n -h ../header input", "input"),
            ("paste -s -d ../separator input", "input"),
            ("man printf", ""),
            ("git diff rev -- -file /dev/null", "rev -file"),
            ("find . -name ../pattern -exec echo ../arg ;", "."),
            ("find -Hf ../start -name a", ". ../start"),
            ("find -D tree ../start -name a", ". ../start"),
            ("tr -d ../set input", "input"),
            ("tee /dev/stdout input", "input"),
        ] {
            let words = super::super::shell_words(command);
            assert_eq!(
                paths(&words[0], &words[1..]).join(" "),
                expected,
                "{command}"
            );
        }
    }

    #[test]
    fn dangerous_removal_spellings() {
        let ws = PathBuf::from(fixture_path!("outer", "ws"));
        let outer = PathBuf::from(fixture_path!("outer"));
        let drive = PathBuf::from(if cfg!(windows) { r"D:\" } else { "/" });
        for (command, path) in [
            ("rm -rf .", &ws),
            ("rm -rf ./", &ws),
            ("rm -rf ../ws", &ws),
            ("rm -rf ../ws/", &ws),
            ("rm -rf ../WS", &PathBuf::from(fixture_path!("outer", "WS"))),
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
            #[cfg(windows)]
            ("rm -rf D:/p/outer/ws", &ws),
            #[cfg(windows)]
            ("rm -rf 'D:\\p\\outer\\ws'", &ws),
            ("rm -rf /d/p/outer", &outer),
            (
                if cfg!(windows) {
                    "rm -rf D:/p"
                } else {
                    "rm -rf /d/p"
                },
                &PathBuf::from(fixture_path!()),
            ),
            (
                "rm -rf /d",
                &PathBuf::from(if cfg!(windows) { r"D:\" } else { "/d" }),
            ),
            #[cfg(unix)]
            ("rm -rf /", &drive),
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
            #[cfg(windows)]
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
