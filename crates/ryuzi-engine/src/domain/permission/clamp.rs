//! The clamp a workflow script's agent() call puts on its agent's Bash commands (F12 R66;
//! ticket 49): `Bash(…)` rules that every part of each command must match, before the Session's
//! rules judge the command (chunk-apeq4vjx.js `kjr` and `yUr`;
//! fixtures/background/workflow-agent-clamp-print.json). A clamp grants nothing. Ryuzi cannot
//! read every structure the comparator's parser reads, so it refuses a few commands more.

mod matching;

use matching::{admits, readable, unverifiable, without_targets};

use super::{bash_readings, split_command, MOST_READINGS};

/// The rules a clamped agent's commands must match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clamp {
    /// The rules as the call gave them, each once, in order.
    rules: Vec<String>,
    /// Each rule's content: the command or prefix it names.
    contents: Vec<String>,
}

/// An entry that is no `Bash(<command or prefix>)` rule: the entry, the tool it parses to and its
/// rule content, `None` without any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadEntry {
    pub entry: String,
    pub tool: String,
    pub content: Option<String>,
}

/// Why a clamp refuses a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outside {
    /// Its structure cannot be checked, or it holds no command.
    Unverifiable,
    /// This part of it matches no rule.
    Part(String),
}

impl Clamp {
    /// The clamp the entries give, each once, in order. Or the first of them in that order that
    /// is no `Bash(<command or prefix>)` rule, with no blank at either end of its content.
    pub fn parse(mut entries: Vec<String>) -> Result<Clamp, BadEntry> {
        entries.sort();
        entries.dedup();
        let mut contents = Vec::with_capacity(entries.len());
        for entry in &entries {
            match parsed(entry) {
                ("Bash", Some(content)) if !content.is_empty() && content == content.trim() => {
                    contents.push(content);
                }
                (tool, content) => {
                    return Err(BadEntry {
                        entry: entry.clone(),
                        tool: tool.to_owned(),
                        content,
                    })
                }
            }
        }
        Ok(Clamp {
            rules: entries,
            contents,
        })
    }

    /// The rules, each once, in order.
    pub fn rules(&self) -> &[String] {
        &self.rules
    }

    /// Why `command` is outside the clamp, or `None` when every part of it matches a rule. Every
    /// other reading of the command must match and be checked too, as for a deny rule.
    pub fn refuses(&self, command: &str) -> Option<Outside> {
        let text = readable(command);
        let readings = text
            .as_deref()
            .map(|text| bash_readings(text, MOST_READINGS));
        let (Some(text), Some(Some(readings))) = (&text, readings) else {
            return Some(Outside::Unverifiable);
        };
        let mut judged = false;
        for text in std::iter::once(text).chain(&readings) {
            if unverifiable(text) {
                return Some(Outside::Unverifiable);
            }
            for part in split_command(text) {
                judged = true;
                // `!` turns the exit status of the command after it around.
                let words = part.trim_start_matches("! ").trim_start();
                let Some(alone) = without_targets(words) else {
                    return Some(Outside::Unverifiable);
                };
                if !(self.contents.iter()).any(|content| admits(content, words, &alone)) {
                    return Some(Outside::Part(alone));
                }
            }
        }
        (!judged).then_some(Outside::Unverifiable)
    }
}

/// The name a tool has now, of an older one an entry may give (chunk-p9y6rpay.js `vYn`), for the
/// tools Ryuzi has.
fn current(name: &str) -> &str {
    match name {
        "Task" => "Agent",
        "KillShell" | "KillBash" => "TaskStop",
        _ => name,
    }
}

/// `entry` as the comparator reads a permission rule (chunk-p9y6rpay.js `ar` and `mH`): the
/// tool's name, and the content between the parentheses, none for a bare name, for `()` or `(*)`
/// and for a text that is no `name(content)`.
pub fn parsed(entry: &str) -> (&str, Option<String>) {
    let unescaped = |at: usize| {
        let backslashes = entry[..at].chars().rev().take_while(|c| *c == '\\');
        backslashes.count() % 2 == 0
    };
    let open = entry
        .match_indices('(')
        .map(|(at, _)| at)
        .find(|at| unescaped(*at));
    let close = entry
        .rmatch_indices(')')
        .map(|(at, _)| at)
        .find(|at| unescaped(*at));
    let (Some(open), Some(close)) = (open, close) else {
        return (current(entry), None);
    };
    let name = &entry[..open];
    if close <= open || close + 1 != entry.len() || name.is_empty() || name.contains([')', '(']) {
        return (current(entry), None);
    }
    let name = current(name);
    let content = &entry[open + 1..close];
    if content.is_empty() || content == "*" {
        return (name, None);
    }
    let content = content.replace("\\(", "(").replace("\\)", ")");
    (name, Some(content.replace("\\\\", "\\")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clamp(rules: &[&str]) -> Clamp {
        Clamp::parse(rules.iter().map(|rule| (*rule).to_owned()).collect()).unwrap()
    }

    fn part(text: &str) -> Option<Outside> {
        Some(Outside::Part(text.to_owned()))
    }

    /// `text:*` admits the words alone and followed by more, never a longer word.
    #[test]
    fn a_prefix_rule_ends_at_a_word() {
        let clamp = clamp(&["Bash(echo:*)"]);
        for command in ["echo", "echo hi", "  echo hi  "] {
            assert_eq!(clamp.refuses(command), None, "{command}");
        }
        assert_eq!(clamp.refuses("echoes x"), part("echoes x"));
        assert_eq!(clamp.refuses("ls"), part("ls"));
    }

    #[test]
    fn an_exact_rule_and_a_wildcard_rule_admit_what_they_name() {
        let clamp = clamp(&["Bash(git --version)", "Bash(printf *)"]);
        for command in ["git --version", "git --version 2>&1", "printf", "printf a"] {
            assert_eq!(clamp.refuses(command), None, "{command}");
        }
        for command in ["git --version --build-options", "printfx"] {
            assert_eq!(clamp.refuses(command), part(command), "{command}");
        }
    }

    #[test]
    fn every_part_of_a_compound_command_must_match() {
        let clamp = clamp(&["Bash(echo:*)"]);
        for command in [
            "echo a; echo b",
            "echo 'a && ls'",
            "echo bg &",
            "echo a\necho b",
        ] {
            assert_eq!(clamp.refuses(command), None, "{command}");
        }
        for (command, outside) in [
            ("echo a && ls", "ls"),
            ("echo a || ls", "ls"),
            ("echo a | grep a", "grep a"),
            ("echo a & ls", "ls"),
            ("echo a\nls", "ls"),
        ] {
            assert_eq!(clamp.refuses(command), part(outside), "{command}");
        }
    }

    /// A comment runs nothing; a line break that a comment ends does, even after a backslash.
    #[test]
    fn a_comment_hides_no_command() {
        let clamp = clamp(&["Bash(echo:*)"]);
        assert_eq!(clamp.refuses("echo a # ls"), None);
        assert_eq!(clamp.refuses("# first\necho a"), None);
        assert_eq!(clamp.refuses("echo a # \\\nls"), part("ls"));
        assert_eq!(clamp.refuses("# nothing"), Some(Outside::Unverifiable));
        assert_eq!(clamp.refuses("   "), Some(Outside::Unverifiable));
    }

    /// A quote inside a comment hides no line after it: what the shell runs there is checked for
    /// its structure too.
    #[test]
    fn a_comment_hides_no_structure() {
        let clamp = clamp(&["Bash(echo:*)"]);
        for command in [
            "echo a # '\necho $(ls)\n#'",
            "echo a # '\necho `ls`\n#'",
            "# '\necho $(ls)\n#'",
        ] {
            assert_eq!(
                clamp.refuses(command),
                Some(Outside::Unverifiable),
                "{command}"
            );
        }
        assert_eq!(clamp.refuses("echo a # it's\nls\n# '"), part("ls"));
    }

    #[test]
    fn a_structure_that_cannot_be_checked_is_refused() {
        let clamp = clamp(&["Bash(echo:*)", "Bash(cat:*)", "Bash(do:*)", "Bash(for:*)"]);
        for command in [
            "echo $(ls)",
            "echo \"$(ls)\"",
            "echo `ls`",
            "echo $HOMES",
            "echo \"${HOME}\"",
            "(echo a)",
            "{ echo a; }",
            "cat <(ls)",
            "cat <<E\nx\nE",
            "echo a$ b",
            "echo 'open",
            "for x in a; do echo b; done",
            "do echo b",
        ] {
            assert_eq!(
                clamp.refuses(command),
                Some(Outside::Unverifiable),
                "{command}"
            );
        }
        for command in [
            "echo '$HOME'",
            "echo \"a (b) {c}\"",
            "echo $HOME",
            "echo \\$x",
        ] {
            assert_eq!(clamp.refuses(command), None, "{command}");
        }
    }

    /// Recorded commands the clamp admits although the comparator cannot verify them. Bash refuses
    /// the first five itself, the next has a comment after its redirection, and the last names
    /// `gith1`, which its rule admits.
    const ADMITTED: [&str; 7] = [
        ";echo a",
        "&& echo a",
        "echo a &&",
        "echo a; ; echo b",
        "echo a &;",
        "echo a > f.txt # c",
        "gith$((1)) x",
    ];

    /// Recorded commands the clamp refuses although the comparator admits them: it cannot read an
    /// open quote, a lone brace or `>|` for certain, nor a here-document after a quote in a
    /// comment or with a delimiter of two lines.
    const REFUSED: [&str; 10] = [
        "echo 'open",
        "echo a >| f.txt",
        "echo { a }",
        "echo { a",
        "# it's\ncat <<'E'\nx\nE",
        "cat <<'E\nx\nE'\nx",
        "TERM=. echo a",
        "TERM=a/ echo a",
        "time -- echo a",
        "echo a >'$(ls)'",
    ];

    /// What the comparator admits and refuses, for each recorded clamp and command
    /// (fixtures/background/workflow-agent-clamp-print.json), but for the differences above.
    #[test]
    fn a_clamp_admits_the_commands_the_recording_admits() {
        let recorded: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/background/workflow-agent-clamp-print.json"
        ))
        .unwrap();
        let mut admitted = Vec::new();
        let mut refused = Vec::new();
        let mut parts = Vec::new();
        for group in recorded["groups"].as_array().unwrap() {
            let rules = group["clamp"].as_array().unwrap().iter();
            let rules: Vec<&str> = rules.map(|rule| rule.as_str().unwrap()).collect();
            let clamp = clamp(&rules);
            for entry in group["commands"].as_array().unwrap() {
                let command = entry["command"].as_str().unwrap();
                match (clamp.refuses(command), entry["admitted"].as_bool().unwrap()) {
                    (None, false) => admitted.push(command),
                    (Some(_), true) => refused.push(command),
                    // The comparator names the part with the home folder in the place of its
                    // variable, and with its lines as they were.
                    (Some(Outside::Part(part)), false) => {
                        let theirs = entry["part"].as_str().unwrap_or(&part);
                        let differs = theirs.contains("{home}") || theirs.contains('\n');
                        if !differs && theirs != part {
                            parts.push((command, part));
                        }
                    }
                    _ => {}
                }
            }
        }
        assert_eq!(admitted, ADMITTED);
        assert_eq!(refused, REFUSED);
        assert_eq!(parts, []);
    }

    /// Forms a run cannot record, as the Bash tool refuses their control characters, or that only
    /// the shell's own reading shows.
    #[test]
    fn a_here_document_hides_no_command() {
        let clamp = clamp(&["Bash(cat:*)"]);
        assert_eq!(
            clamp.refuses("cat <<'E\r'\nx\nE\nls"),
            Some(Outside::Unverifiable)
        );
        // After `<<-` Bash ends the body at a line with the delimiter's own tab too.
        assert_eq!(
            clamp.refuses("cat <<-'\tE'\nx\n\tE\nls"),
            Some(Outside::Unverifiable)
        );
        for command in [
            "cat <<'E'\nx\nE\nls",
            "cat <<-'E'\n\tx\n\tE\nls",
            "cat <<'0'\n$((1))\ncat <<'Z'\n0\nls\nZ",
        ] {
            assert_eq!(clamp.refuses(command), part("ls"), "{command}");
        }
    }

    #[test]
    fn a_substitution_in_the_shape_of_arithmetic_is_refused() {
        let clamp = clamp(&["Bash(echo:*)"]);
        for command in [
            "echo $((1/2)||(0))",
            "echo $((*/*)|(1))",
            "echo \"a $((1/2)||(0))\"",
        ] {
            assert_eq!(
                clamp.refuses(command),
                Some(Outside::Unverifiable),
                "{command}"
            );
        }
        for command in ["echo $(((1+2)*3))", "echo $(((1)+(2)))", "echo $((1+2))"] {
            assert_eq!(clamp.refuses(command), None, "{command}");
        }
    }

    /// The folder above behind a quoted blank is part of the command's name.
    #[test]
    fn a_quoted_blank_does_not_end_a_name() {
        let clamp = clamp(&["Bash(./bin/*)"]);
        for command in [
            "./bin/\"a b\"/../../x",
            "./bin/' '/../../x",
            "xargs ./bin/\"a b\"/../../x",
        ] {
            assert_eq!(clamp.refuses(command), part(command), "{command}");
        }
        assert_eq!(clamp.refuses("./bin/x \"a b\"/../../x"), None);
    }

    /// A wildcard in a command's name takes no assignment before another command, as recorded for
    /// `gith=1 ls`; nor one that a rule also admits its command behind, such as `LANG=C`
    /// (chunk-apeq4vjx.js `gUr`).
    #[test]
    fn a_wildcard_in_a_name_takes_no_assignment() {
        for (rule, command) in [
            ("Bash(TERM*)", "TERM=x ls"),
            ("Bash(L*)", "LANG=C ls"),
            ("Bash(LANG=C TERM*)", "LANG=C TERM=x ls"),
        ] {
            assert_eq!(clamp(&[rule]).refuses(command), part(command), "{command}");
        }
        for (rule, command) in [
            ("Bash(TERM*)", "TERMINAL a"),
            ("Bash(L*)", "LANG=C Ls"),
            ("Bash(TERM=*)", "TERM=x ls"),
            ("Bash(echo TERM*)", "echo TERM=x ls"),
        ] {
            assert_eq!(clamp(&[rule]).refuses(command), None, "{command}");
        }
    }

    /// `{name}>` gives the variable the descriptor's number, so `{PATH}>` moves where the
    /// commands after it are found (chunk-10hp9tet.js `Sn` and `$n`, which also takes blanks
    /// before the sign).
    #[test]
    fn a_redirection_that_sets_a_variable_is_refused() {
        let clamp = clamp(&["Bash(echo:*)", "Bash(cat:*)"]);
        for command in [
            "echo a {PATH}>f; cat",
            "echo a {x}<f",
            "echo a {x}>&2",
            "echo {x[1]}>f",
            "echo {x} >f",
        ] {
            assert_eq!(
                clamp.refuses(command),
                Some(Outside::Unverifiable),
                "{command}"
            );
        }
        for command in ["echo a{x}>f", "echo {x[1]} >f", "echo {x} a >f"] {
            assert_eq!(clamp.refuses(command), None, "{command}");
        }
    }

    #[test]
    fn a_clamp_keeps_each_rule_once_in_order() {
        let clamp = clamp(&["Bash(touch:*)", "Bash(echo:*)", "Bash(touch:*)"]);
        assert_eq!(clamp.rules(), ["Bash(echo:*)", "Bash(touch:*)"]);
    }

    /// The entries the recording refuses, with the tool and the content each parses to
    /// (fixtures/background/workflow-agent-types-print.json, options-bad).
    #[test]
    fn an_entry_that_is_no_bash_rule_is_named_with_what_it_parses_to() {
        for (entry, tool, content) in [
            ("Read(x)", "Read", Some("x")),
            ("Bash", "Bash", None),
            ("Bash()", "Bash", None),
            ("Bash(*)", "Bash", None),
            ("Bash( ls )", "Bash", Some(" ls ")),
            ("bash(ls)", "bash", Some("ls")),
            ("Bash(ls", "Bash(ls", None),
            ("Bash (ls)", "Bash ", Some("ls")),
        ] {
            let bad = Clamp::parse(vec![entry.to_owned()]).unwrap_err();
            let expected = BadEntry {
                entry: entry.to_owned(),
                tool: tool.to_owned(),
                content: content.map(str::to_owned),
            };
            assert_eq!(bad, expected, "{entry}");
        }
        // The first entry in order is the one named.
        let bad = Clamp::parse(vec!["Write(y)".to_owned(), "Bash(ls)".to_owned()]).unwrap_err();
        assert_eq!(bad.entry, "Write(y)");
    }
}
