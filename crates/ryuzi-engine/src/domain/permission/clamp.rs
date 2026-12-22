//! The clamp a workflow script's agent() call puts on its agent's Bash commands (F12 R66;
//! ticket 49): `Bash(…)` rules that every part of each command must match, before the Session's
//! rules judge the command (chunk-apeq4vjx.js `kjr` and `yUr`; read from source, not recorded).
//! A clamp grants nothing. Ryuzi cannot read every structure the comparator's parser reads, so
//! it refuses more: a command with a substitution, an expansion, a group, a here-document or a
//! control word is one it cannot check.

use super::shell_lexing::without_redirections;
use super::{bash_matches, bash_readings, has_wildcard, lex, split_command, Read, MOST_READINGS};

/// Words that open or continue a control flow, or change how the words after them are read.
const CONTROL_WORDS: [&str; 17] = [
    "if", "then", "elif", "else", "fi", "for", "while", "until", "do", "done", "case", "esac",
    "function", "select", "coproc", "[[", "!",
];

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
    /// reading of the command must match and be checked too, as for a deny rule, so that a line a
    /// comment or a joined line hides is judged.
    pub fn refuses(&self, command: &str) -> Option<Outside> {
        let Some(readings) = bash_readings(command, MOST_READINGS) else {
            return Some(Outside::Unverifiable);
        };
        let mut judged = false;
        for text in std::iter::once(command).chain(readings.iter().map(String::as_str)) {
            if unverifiable(text) {
                return Some(Outside::Unverifiable);
            }
            for part in split_command(text) {
                if part.starts_with('#') {
                    continue;
                }
                judged = true;
                let plain = without_redirections(&part);
                let admitted = (self.contents.iter())
                    .any(|content| admits(content, &part) || admits(content, plain.trim()));
                if !admitted {
                    return Some(Outside::Part(part));
                }
            }
        }
        (!judged).then_some(Outside::Unverifiable)
    }
}

/// Whether a rule with `content` admits one part of a command: as a Bash rule matches it, but
/// that `prefix:*` ends at a word (chunk-apeq4vjx.js `p4`: the prefix, or the prefix and a
/// space).
fn admits(content: &str, part: &str) -> bool {
    if let Some(prefix) = content.strip_suffix(":*") {
        let rest = part.strip_prefix(prefix);
        return rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(' '));
    }
    match has_wildcard(content) {
        true => bash_matches(content, part),
        false => part == content,
    }
}

/// Whether `command` does something its parts do not show: an expansion, a substitution, a group,
/// a here-document, a control word or an open quote.
fn unverifiable(command: &str) -> bool {
    let (read, closed) = lex(command);
    let structure = read.iter().enumerate().any(|(at, &(c, kind))| {
        let expanding = matches!(kind, Read::Bare | Read::Double);
        let next = read.get(at + 1);
        match c {
            '$' => expanding && next.is_some_and(|&(c, _)| !c.is_whitespace() && c != '"'),
            '`' => expanding,
            '(' | ')' | '{' | '}' => kind == Read::Bare,
            '<' => kind == Read::Bare && next == Some(&('<', Read::Bare)),
            _ => false,
        }
    });
    let control = |part: String| {
        let first = part.split_whitespace().next();
        first.is_some_and(|word| CONTROL_WORDS.contains(&word))
    };
    !closed || structure || split_command(command).into_iter().any(control)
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
            "echo $HOME",
            "echo \"${HOME}\"",
            "(echo a)",
            "{ echo a; }",
            "cat <(ls)",
            "cat <<'E'\nx\nE",
            "cat <<< x",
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
            "echo a$ b",
            "echo \\$x",
        ] {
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
