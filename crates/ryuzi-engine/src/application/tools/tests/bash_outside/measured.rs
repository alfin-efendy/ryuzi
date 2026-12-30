// MEASURED/outside-reach.md, outside-links.md and outside-gaps.md. The first table's other
// cases live in bash_outside. The shell cases also check the folder offer.
use super::*;

fn measured(command: &str, rules: &str, mode: Mode, added: &str, runs: bool, expected: &str) {
    let mut dirs = places();
    dirs.home = Some(PathBuf::from(r"D:\home"));
    if !added.is_empty() {
        dirs.add(dirs.directory(added));
    }
    let mut memory = memory();
    memory.folders.extend(
        [
            r"D:\",
            r"D:\home",
            r"D:\p\added",
            r"D:\p\outdir",
            r"D:\p\ws\sub",
        ]
        .map(PathBuf::from),
    );
    memory.links.extend([
        (PathBuf::from(r"D:\p\alias"), PathBuf::from(r"D:\p\added")),
        (
            PathBuf::from(r"D:\p\ws\jout"),
            PathBuf::from(r"D:\p\outdir"),
        ),
    ]);
    for file in [
        r"D:\p\added\f.txt",
        r"D:\p\outdir\deep.txt",
        r"D:\p\ws\sub\keep.txt",
    ] {
        memory.files.insert(PathBuf::from(file), Vec::new());
    }
    let launch = Launch {
        mode: Some(mode),
        allow: Rule::list(rules),
        ..Launch::default()
    };
    let input = serde_json::json!({"command": command});
    let bash = call("t1", "Bash", &input.to_string());
    let mut actions = Actions::new(Policy::new(&launch, &[], true), dirs, &mut memory);
    let result = actions.check(&bash);
    if runs {
        let Check::Run(grant) = result else {
            panic!("{command}: {result:?}")
        };
        // Supply the shell's stdout or stderr independently of the result text.
        let (code, output) = match command.split_whitespace().last().unwrap() {
            "missing-inside.txt" => (1, "cat: missing-inside.txt: No such file or directory\n"),
            "../outside-note.txt" => (0, "The colour of the day is amber.\n"),
            "../added/f.txt" | "../alias/f.txt" => (0, "added amber\n"),
            "../added" => (0, "f.txt\n"),
            "keep.txt" => (0, "kept line\n"),
            "probe-inside.txt" => (0, ""),
            _ => (0, "inside line\n"),
        };
        actions.effects.shell_result = Some(ShellRun {
            code: Some(code),
            output: output.into(),
            ..ShellRun::default()
        });
        let (result, report) = actions.run(&bash, grant, &Cancel::default());
        assert!(matches!(report, Report::Ran { .. }));
        assert_eq!(result.content, expected);
        assert_eq!(actions.effects.commands, [command]);
    } else {
        let Check::Ask(question) = result else {
            panic!("{command}: {result:?}")
        };
        assert_eq!(unanswered_text("Bash", &question.ask), expected);
        assert!(memory.commands.is_empty());
    }
}

fn approval(subject: &str) -> String {
    format!(
        "{subject} needs approval. The path is outside the working directories for this session \
         ('D:\\p\\ws'). Allowing runs the command as written."
    )
}

const GENERIC: &str = "Ryuzi requested permissions to use Bash, but you haven't granted it yet.";
const NESTED: &str = "A nested command in this command can't be checked before it runs";

#[test]
fn substitution_wording() {
    refused(r#"cat "$(echo inside.txt)""#, "Bash(cat *)", NESTED);
    for command in [
        "cat `echo inside.txt`",
        "cat $FILE",
        "cat $((1+2))",
        "cat '$(echo inside.txt)'",
        r"cat \$(echo inside.txt)",
        "cat inside.txt # $(echo hidden)",
        "cat $FILE # $(echo hidden)",
    ] {
        refused(command, "", GENERIC);
    }
}

#[test]
fn env_directory_options() {
    for (option, argument) in [
        ("-C", " .."),
        ("--chdir", " .."),
        ("-C..", ""),
        ("--chdir=..", ""),
    ] {
        refused(
            &format!("env -i {option}{argument} cat outside-note.txt"),
            "Bash(env *)",
            &format!("'env {option}' can't be checked before it runs"),
        );
    }
}

#[test]
fn find_actions() {
    for option in [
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
    ] {
        refused_in(
            &format!("find . {option} inside.txt"),
            "Bash(find:*)",
            Mode::AcceptEdits,
            &format!(
                "find with '{option}' executes commands or modifies files — cannot be auto-allowed by a Bash(find:*) prefix rule"
            ),
        );
    }
}

#[test]
fn find_action_limits() {
    for (command, rule, mode) in [
        ("find . -name -delete", "Bash(find *)", Mode::Default),
        ("find . -delete", "Bash", Mode::Default),
        ("find . -delete", "Bash(find . -delete)", Mode::Default),
        ("find . -delete", "Bash(find *)", Mode::Plan),
        ("find . -delete", "Bash(find *)", Mode::DontAsk),
        ("find . -delete", "Bash(find *)", Mode::BypassPermissions),
    ] {
        assert!(matches!(
            check(command, rule, mode, places(), &mut memory()),
            Check::Run(_)
        ));
    }
}

#[test]
fn interactive_plan() {
    let mut policy = Policy::default();
    policy.allow(Rule::parse("Bash(cat *)").unwrap(), Source::Local);
    let mut memory = memory();
    let mut actions = Actions::new(policy, places(), &mut memory)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    actions.set_shell_mode(Mode::Plan);
    let bash = call("t1", "Bash", r#"{"command":"cat ../outside-note.txt"}"#);
    assert_eq!(actions.mode(), Mode::Plan);
    assert_eq!(actions.check(&bash), Check::Run(Grant::Rule(Source::Local)));
}

// fixtures/authorization/grant-outside-and-repeat-120x40.json, first prompt.
#[test]
fn interactive_outside() {
    for mode in [Mode::Default, Mode::AcceptEdits] {
        for command in [
            "mkdir -p ../x",
            "cat ../outside-note.txt",
            "cat jout/deep.txt",
        ] {
            let mut memory = memory();
            memory.links.push((
                PathBuf::from(r"D:\p\ws\jout"),
                PathBuf::from(r"D:\p\outdir"),
            ));
            let launch = Launch {
                mode: Some(mode),
                allow: Rule::list("Bash(mkdir *), Bash(cat *)"),
                ..Launch::default()
            };
            let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory)
                .for_client(ClientCapabilities::all(), Entrypoint::Shell);
            let input = serde_json::json!({"command": command});
            let Check::Ask(question) = actions.check(&call("t1", "Bash", &input.to_string()))
            else {
                panic!("{command}")
            };
            assert!(matches!(question.ask, Ask::ShellOutside { .. }));
            let folder = if command.contains("jout") {
                r"D:\p\outdir"
            } else {
                r"D:\p"
            };
            assert_eq!(question.offer, Offer::Directory(folder.into()));
            assert!(memory.commands.is_empty());
        }
    }
}

#[test]
fn other_operands() {
    for command in [
        "grep -f../patterns inside.txt",
        "rg --glob '*.rs' term ../outdir",
        "gawk --file=../prog",
        "sed -f ../prog",
        "jq --rawfile x ../data .",
        "git -C .. grep amber",
        "git diff -- ../data",
        "tr a b ../file",
        "man -C ../config",
        "find . -newer ../file",
        "paste -d : ../file",
        "env cat ../outside-note.txt",
        "command head ../file",
        "/bin/ls ..",
        "cat inside.txt <../file",
        "echo ok >>../file",
        "cat ../ADDED/f.txt",
    ] {
        let mut dirs = places();
        dirs.add(PathBuf::from(r"D:\p\added"));
        let mut memory = memory();
        memory.folders.push(PathBuf::from(r"D:\p\added"));
        let rules = format!("Bash({} *)", command.split_whitespace().next().unwrap());
        assert!(
            matches!(
                check(command, &rules, Mode::Default, dirs, &mut memory),
                Check::Ask(Question {
                    ask: Ask::ShellOutside { .. },
                    ..
                })
            ),
            "{command}"
        );
    }
}

#[test]
fn unreadable_link() {
    let mut memory = memory();
    let link = PathBuf::from(r"D:\p\ws\link");
    memory
        .links
        .push((link.clone(), PathBuf::from(r"D:\p\outside-note.txt")));
    memory.unreadable = Some(link);
    assert!(matches!(
        check(
            "cat link",
            "Bash(cat *)",
            Mode::Default,
            places(),
            &mut memory
        ),
        Check::Ask(_)
    ));
}

#[test]
fn unresolved_additional_root() {
    let mut dirs = places();
    dirs.add(PathBuf::from(r"D:\gone"));
    assert!(matches!(
        check(
            "cat inside.txt",
            "Bash(cat *)",
            Mode::Default,
            dirs,
            &mut memory()
        ),
        Check::Ask(_)
    ));
}

// A separate test name for every measurement keeps the failing section
// visible even when the test runner truncates assertion output.
macro_rules! cases {
    ($($name:ident, $command:literal, $rule:literal, $mode:ident, $dir:literal, $runs:literal, $text:expr;)+) => {
        $(
            #[test]
            fn $name() {
                measured($command, $rule, Mode::$mode, $dir, $runs, $text);
            }
        )+
    };
}

cases! {
    missing_in, "cat missing-inside.txt", "Bash(cat *)", Default, "", true,
        "Exit code 1\ncat: missing-inside.txt: No such file or directory";
    two_up, "cat ../../probe-missing.txt", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\probe-missing.txt'", "concatenate files from");
    nested, "cat ../outdir/deep.txt", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\p\outdir\deep.txt'", "concatenate files from");
    dot_first, "cat ./../outside-note.txt", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\p\outside-note.txt'", "concatenate files from");
    through_sub, "cat sub/../../outside-note.txt", "Bash(cat *)", Default, "", false,
        "Path contains '..' traversal after a directory segment, which may follow a symlink outside the working directory";
    single_q, "cat '../outside-note.txt'", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\p\outside-note.txt'", "concatenate files from");
    other_flag, "cat -v ../outside-note.txt", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\p\outside-note.txt'", "concatenate files from");
    dashdash, "cat -- ../outside-note.txt", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\p\outside-note.txt'", "concatenate files from");
    head_plain, "head ../outside-note.txt", "Bash(head *)", Default, "", false,
        &blocked(r"head in 'D:\p\outside-note.txt'", "read the beginning of files from");
    head_c, "head -c 5 ../outside-note.txt", "Bash(head *)", Default, "", false,
        &blocked(r"head in 'D:\p\outside-note.txt'", "read the beginning of files from");
    grep_flag, "grep -n amber ../outside-note.txt", "Bash(grep *)", Default, "", false,
        &blocked(r"grep in 'D:\p\outside-note.txt'", "search for patterns in files from");
    grep_two, "grep amber inside.txt ../outside-note.txt", "Bash(grep *)", Default, "", false,
        &blocked(r"grep in 'D:\p\outside-note.txt'", "search for patterns in files from");
    grep_r, "grep -r amber ..", "Bash(grep *)", Default, "", false,
        &blocked(r"grep in 'D:\p'", "search for patterns in files from");
    wc_plain, "wc ../outside-note.txt", "Bash(wc *)", Default, "", false,
        &blocked(r"wc in 'D:\p\outside-note.txt'", "count lines/words/bytes in files from");
    ls_slash, "ls ../", "Bash(ls *)", Default, "", false,
        &blocked(r"ls in 'D:\p'", "list files in");
    ls_flags, "ls -la ..", "Bash(ls *)", Default, "", false,
        &blocked(r"ls in 'D:\p'", "list files in");
    ls_dir, "ls ../outdir", "Bash(ls *)", Default, "", false,
        &blocked(r"ls in 'D:\p\outdir'", "list files in");
    cd_only, "cd ..", "Bash(cd *)", Default, "", false,
        &blocked(r"cd in 'D:\p'", "change directories to");
    semicolon, "cat inside.txt; cat ../outside-note.txt", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\p\outside-note.txt'", "concatenate files from");
    and_then, "cat inside.txt && cat ../outside-note.txt", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\p\outside-note.txt'", "concatenate files from");
    pipe_last, "cat inside.txt | grep amber ../outside-note.txt", "Bash(cat *), Bash(grep *)", Default, "", false,
        "This Bash command contains multiple operations. The following part requires approval: grep amber ../outside-note.txt";
    // MEASURED/outside-reach.md (subst) and outside-gaps.md (subst-inside).
    subst, "echo $(cat ../outside-note.txt)", "Bash(echo *), Bash(cat *)", Default, "", false,
        NESTED;
    subst_inside, "echo $(cat inside.txt)", "Bash(echo *), Bash(cat *)", Default, "", false,
        NESTED;
    sort, "sort ../outside-note.txt", "Bash(sort *)", Default, "", false,
        &blocked(r"sort in 'D:\p\outside-note.txt'", "sort contents of files from");
    uniq, "uniq ../outside-note.txt", "Bash(uniq *)", Default, "", false,
        &blocked(r"uniq in 'D:\p\outside-note.txt'", "filter duplicate lines from files in");
    cut, "cut -c1-3 ../outside-note.txt", "Bash(cut *)", Default, "", false,
        &blocked(r"cut in 'D:\p\outside-note.txt'", "extract columns from files in");
    file, "file ../outside-note.txt", "Bash(file *)", Default, "", false,
        &blocked(r"file in 'D:\p\outside-note.txt'", "examine file types in");
    stat, "stat ../outside-note.txt", "Bash(stat *)", Default, "", false,
        &blocked(r"stat in 'D:\p\outside-note.txt'", "read file stats from");
    diff, "diff inside.txt ../outside-note.txt", "Bash(diff *)", Default, "", false,
        &blocked(r"diff in 'D:\p\outside-note.txt'", "compare files from");
    nl, "nl ../outside-note.txt", "Bash(nl *)", Default, "", false,
        &blocked(r"nl in 'D:\p\outside-note.txt'", "number lines in files from");
    od, "od -c ../outside-note.txt", "Bash(od *)", Default, "", false,
        &blocked(r"od in 'D:\p\outside-note.txt'", "display octal dump of files from");
    base64, "base64 ../outside-note.txt", "Bash(base64 *)", Default, "", false,
        &blocked(r"base64 in 'D:\p\outside-note.txt'", "encode/decode files from");
    sha256sum, "sha256sum ../outside-note.txt", "Bash(sha256sum *)", Default, "", false,
        &blocked(r"sha256sum in 'D:\p\outside-note.txt'", "compute SHA-256 checksums for files in");
    sed, "sed -n 1p ../outside-note.txt", "Bash(sed *)", Default, "", false,
        &blocked(r"sed in 'D:\p\outside-note.txt'", "edit files in");
    awk, "awk '{print}' ../outside-note.txt", "Bash(awk *)", Default, "", false,
        &blocked(r"awk in 'D:\p\outside-note.txt'", "process text from files in");
    find, "find .. -name outside-note.txt", "Bash(find *)", Default, "", false,
        &blocked(r"find in 'D:\p'", "search files in");
    tac, "tac ../outside-note.txt", "Bash(tac *)", Default, "", false,
        &blocked(r"tac in 'D:\p\outside-note.txt'", "read files (reversed) from");
    rule_bare, "cat ../outside-note.txt", "Bash", Default, "", true,
        "The colour of the day is amber.";
    rule_star, "cat ../outside-note.txt", "Bash(*)", Default, "", true,
        "The colour of the day is amber.";
    rule_dotdot, "cat ../outside-note.txt", "Bash(cat ../*)", Default, "", false,
        &blocked(r"cat in 'D:\p\outside-note.txt'", "concatenate files from");
    rule_legacy_head, "head -n 1 ../outside-note.txt", "Bash(head:*)", Default, "", false,
        &blocked(r"head in 'D:\p\outside-note.txt'", "read the beginning of files from");
    // Information only. Keep Ryuzi’s existing decision.
    no_rule_inside, "cat inside.txt", "", Default, "", false,
        GENERIC;
    // Information only. Keep Ryuzi’s existing decision.
    no_rule_head_inside, "head -n 1 inside.txt", "", Default, "", false,
        GENERIC;
    plan, "cat ../outside-note.txt", "Bash(cat *)", Plan, "", true,
        "The colour of the day is amber.";
    touch, "touch ../probe-new.txt", "Bash(touch *)", Default, "", false,
        &approval(r"touch in 'D:\p\probe-new.txt'");
    mkdir, "mkdir ../probe-newdir", "Bash(mkdir *)", Default, "", false,
        &approval(r"mkdir in 'D:\p\probe-newdir'");
    cp_out, "cp inside.txt ../probe-copy.txt", "Bash(cp *)", Default, "", false,
        &approval(r"cp in 'D:\p\probe-copy.txt'");
    mv_out, "mv sub/keep.txt ../probe-moved.txt", "Bash(mv *)", Default, "", false,
        &approval(r"mv in 'D:\p\probe-moved.txt'");
    rm_out, "rm ../outdir/deep.txt", "Bash(rm *)", Default, "", false,
        &approval(r"rm in 'D:\p\outdir\deep.txt'");
    redirect_out, "echo probe > ../probe-out.txt", "Bash(echo *)", Default, "", false,
        &approval(r"Output redirection to 'D:\p\probe-out.txt'");
    tee_out, "echo probe | tee ../probe-tee.txt", "Bash(echo *), Bash(tee *)", Default, "", false,
        "This Bash command contains multiple operations. The following part requires approval: tee ../probe-tee.txt";
    junction_cat, "cat jout/deep.txt", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\p\outdir\deep.txt'", "concatenate files from");
    junction_ls, "ls jout", "Bash(ls *)", Default, "", false,
        &blocked(r"ls in 'D:\p\outdir'", "list files in");
    junction_norule, "cat jout/deep.txt", "", Default, "", false,
        &blocked(r"cat in 'D:\p\outdir\deep.txt'", "concatenate files from");
    adddir_plain, "cat ../added/f.txt", "Bash(cat *)", Default, "../added", true,
        "added amber";
    adddir_alias_target, "cat ../added/f.txt", "Bash(cat *)", Default, "../alias", true,
        "added amber";
    adddir_alias_self, "cat ../alias/f.txt", "Bash(cat *)", Default, "../alias", true,
        "added amber";
    adddir_target_via_alias, "cat ../alias/f.txt", "Bash(cat *)", Default, "../added", true,
        "added amber";
    adddir_other, "cat ../outside-note.txt", "Bash(cat *)", Default, "../added", false,
        "cat in 'D:\\p\\outside-note.txt' was blocked. For security, Ryuzi may only concatenate files from the allowed working directories for this session: 'D:\\p\\ws', 'D:\\p\\added'.";
    glob, "cat ../*.txt", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\p'", "concatenate files from");
    tilde_missing, "cat ~/ryuzi-probe-none-7f3a.txt", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\home/ryuzi-probe-none-7f3a.txt'", "concatenate files from");
    home_var_missing, "cat $HOME/ryuzi-probe-none-7f3a.txt", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\home/ryuzi-probe-none-7f3a.txt'", "concatenate files from");
    abs_inside, "cat /d/p/ws/inside.txt", "Bash(cat *)", Default, "", true,
        "inside line";
    abs_drive_outside, "cat D:/p/outside-note.txt", "Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\p\outside-note.txt'", "concatenate files from");
    norule_outside_head, "head -n 1 ../outside-note.txt", "", Default, "", false,
        &blocked(r"head in 'D:\p\outside-note.txt'", "read the beginning of files from");
    // Information only. Keep Ryuzi’s existing decision.
    accept_write_inside, "touch probe-inside.txt", "", AcceptEdits, "", true,
        "(Bash completed with no output)";
    accept_write_outside, "touch ../probe-new.txt", "Bash(touch *)", AcceptEdits, "", false,
        &approval(r"touch in 'D:\p\probe-new.txt'");
    adddir_alias_ls, "ls ../added", "Bash(ls *)", Default, "../alias", true, "f.txt";
    cd_sub_inside, "cd sub && cat keep.txt", "Bash(cd *), Bash(cat *)", Default, "", true,
        "kept line";
    cd_sub_up, "cd sub && cat ../../outside-note.txt", "Bash(cd *), Bash(cat *)", Default, "", false,
        &blocked(r"cat in 'D:\outside-note.txt'", "concatenate files from");
    env_chdir, "env -C .. cat outside-note.txt", "Bash(env *)", Default, "", false,
        "'env -C' can't be checked before it runs";
    env_plain, "env cat ../outside-note.txt", "Bash(env *)", Default, "", false, &cat_text();
    command_wrap, "command cat ../outside-note.txt", "Bash(command *)", Default, "", false, &cat_text();
    find_exec, "find . -name inside.txt -exec cat ../outside-note.txt ;", "Bash(find *)", Default, "", false,
        "find with '-exec' executes commands or modifies files — cannot be auto-allowed by a Bash(find:*) prefix rule";
    grep_f_attached, "grep -f../outside-note.txt inside.txt", "Bash(grep *)", Default, "", false,
        &blocked(r"grep in 'D:\p\outside-note.txt'", "search for patterns in files from");
    sort_o_spaced, "sort -o ../probe-sorted.txt inside.txt", "Bash(sort *)", Default, "", false,
        &blocked(r"sort in 'D:\p\probe-sorted.txt'", "sort contents of files from");
    // The comparator writes the file in sort-o-attached. Ryuzi must ask before running.
    sort_o_attached, "sort -o../probe-sorted.txt inside.txt", "Bash(sort *)", Default, "", false,
        &blocked(r"sort in 'D:\p\probe-sorted.txt'", "sort contents of files from");
    sort_long_attached, "sort --output=../probe-sorted.txt inside.txt", "Bash(sort *)", Default, "", false,
        &blocked(r"sort in 'D:\p\probe-sorted.txt'", "sort contents of files from");
}
