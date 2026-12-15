//! Bash path operands and verbs from chunk-apeq4vjx.js (p0, LBr).
//! These describe files to check. They never grant permission to run a command.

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

#[cfg(test)]
mod tests {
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
}
