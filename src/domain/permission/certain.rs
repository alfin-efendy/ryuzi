//! The subset of Bash for which comments, continuations and literal input can be
//! removed without guessing. Groups 2, 3, 4 and 7 of cd401afb-51a7-4f96-8bbd-8adcfd54732a.

/// A single literal input to cat. Require the terminator to end the entire command.
pub(super) fn literal_cat(input: &str) -> Option<()> {
    let rest = input.strip_prefix("cat")?.strip_prefix([' ', '\t'])?;
    let (end, rest) = delimiter(rest.trim_start_matches([' ', '\t']).strip_prefix("<<")?)?;
    let (message, tail) = body(rest.strip_prefix('\n')?, end)?;
    let line = message.strip_suffix('\n')?;
    (tail.is_empty()
        && !line.is_empty()
        && line.bytes().all(|b| b.is_ascii_alphanumeric() || b == b' '))
    .then_some(())
}

/// The text the shell certainly runs for `input`, or none for anything outside the grammar.
/// Keep ordinary words and separators verbatim, including spacing in exact rules.
/// A pending here-document starts only after the rest of its command line.
pub(super) fn certain_reading(mut input: &str) -> Option<String> {
    if input
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\t' | '\n'))
    {
        return None;
    }
    let mut text = String::with_capacity(input.len());
    let mut pending = None;
    let mut line_or_blank = true;
    while !input.is_empty() {
        let start = input;
        match input.as_bytes()[0] {
            b' ' | b'\t' => {
                line_or_blank = true;
                input = &input[1..];
            }
            b'\n' => {
                text.push('\n');
                input = &input[1..];
                if let Some(delimiter) = pending.take() {
                    (_, input) = body(input, delimiter)?;
                }
                line_or_blank = true;
                continue;
            }
            b'#' => {
                input = input.trim_start_matches(|c| c != '\n');
                continue;
            }
            b'\\' if line_or_blank => {
                input = input.strip_prefix("\\\n")?;
                continue;
            }
            b'&' if input.starts_with("&&") => {
                line_or_blank = false;
                input = &input[2..];
            }
            b'|' | b';' => {
                if input.starts_with("|&") {
                    return None;
                }
                line_or_blank = false;
                input = input.strip_prefix("||").unwrap_or(&input[1..]);
            }
            _ => {
                if line_or_blank {
                    if let Some(rest) = input.strip_prefix("<<") {
                        if pending.is_some() {
                            return None;
                        }
                        let (end, rest) = delimiter(rest)?;
                        pending = Some(end);
                        input = boundary(rest)?;
                        line_or_blank = false;
                        continue;
                    }
                    if let Some(rest) = redirect(input) {
                        input = boundary(rest)?;
                        line_or_blank = false;
                        continue;
                    }
                }
                line_or_blank = false;
                if let Some(rest) = input.strip_prefix("\"$(cat <<'") {
                    if pending.is_some() {
                        return None;
                    }
                    let (end, rest) = rest.split_once("'\n")?;
                    let (message, rest) = body(rest, valid_delimiter(end)?)?;
                    if message.starts_with('-') {
                        return None;
                    }
                    text.push('"');
                    text.extend(message.trim_end_matches('\n').chars().map(|c| match c {
                        '\n' => ' ',
                        c if c.is_alphanumeric() || " .,:_/-".contains(c) => c,
                        _ => '\u{fffd}',
                    }));
                    text.push('"');
                    input = boundary(rest.strip_prefix(")\"")?)?;
                    continue;
                }
                input = word(input)?;
            }
        }
        text.push_str(&start[..start.len() - input.len()]);
    }
    pending.is_none().then_some(text)
}

fn boundary(rest: &str) -> Option<&str> {
    (rest.is_empty() || rest.starts_with([' ', '\t', '\n', ';', '&', '|'])).then_some(rest)
}

fn word(mut input: &str) -> Option<&str> {
    let start = input;
    while let Some(&byte) = input.as_bytes().first() {
        match byte {
            b'\'' | b'"' => {
                let (quoted, rest) = input[1..].split_once(char::from(byte))?;
                if quoted.contains('\n') || (byte == b'"' && quoted.contains(['$', '`', '\\'])) {
                    return None;
                }
                input = rest;
            }
            c if c.is_ascii_alphanumeric() || b"_-./:=,@%+#".contains(&c) => input = &input[1..],
            _ => break,
        }
    }
    if start == input {
        return None;
    }
    boundary(input)
}

fn redirect(input: &str) -> Option<&str> {
    let rest = input
        .strip_prefix(|c: char| c.is_ascii_digit())
        .unwrap_or(input);
    if let Some(target) = rest.strip_prefix(">&") {
        return target.strip_prefix(|c: char| c.is_ascii_digit() || c == '-');
    }
    if let Some(target) = rest.strip_prefix("<&") {
        return target.strip_prefix(|c: char| c.is_ascii_digit());
    }
    let target = rest
        .strip_prefix(">>")
        .or_else(|| rest.strip_prefix('>'))
        .or_else(|| input.strip_prefix("&>>"))
        .or_else(|| input.strip_prefix("&>"))
        .or_else(|| input.strip_prefix('<'))?;
    target
        .trim_start_matches([' ', '\t'])
        .strip_prefix("/dev/null")
}

fn valid_delimiter(word: &str) -> Option<&str> {
    (!word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        .then_some(word)
}

fn delimiter(input: &str) -> Option<(&str, &str)> {
    let quote = input.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let (word, rest) = input[1..].split_once(quote)?;
    Some((valid_delimiter(word)?, rest))
}

/// Keep file redirections but omit literal input. Quotes in a body must not
/// hide a redirection on a later command line from the deny rules.
pub(super) fn without_literal_bodies(mut input: &str) -> String {
    use super::{lex, without_comments, Read};

    let mut text = String::new();
    while let Some((line, rest)) = input.split_once('\n') {
        text.push_str(line);
        text.push('\n');
        input = rest;
        if !line.contains("<<") {
            continue;
        }
        let line = without_comments(line);
        let (read, closed) = lex(&line);
        if !closed {
            continue;
        }
        for ((at, _), pair) in line.char_indices().zip(read.windows(2)) {
            if pair != [('<', Read::Bare); 2] || line[..at].ends_with('<') {
                continue;
            }
            let target = line[at + 2..].trim_start_matches([' ', '\t']);
            let Some((end, _)) = delimiter(target).filter(|(_, tail)| boundary(tail).is_some())
            else {
                continue;
            };
            if let Some((_, after)) = body(input, end) {
                input = after;
            }
        }
    }
    text.push_str(input);
    text
}

/// Stop at the first exact closing line. The body is never parsed as shell text. A body line
/// that only starts with the delimiter is outside the grammar: inside a substitution Bash ends
/// the here-document at such a line when a closing parenthesis follows on it, and reads the rest
/// of the line as commands (Git Bash 5.2.37 on 2026-12-14: after `"$(cat <<'EOF'`, the body line
/// `EOF) $(touch x) "` ran the touch).
fn body<'a>(input: &'a str, delimiter: &str) -> Option<(&'a str, &'a str)> {
    let mut rest = input;
    for line in input.split_inclusive('\n') {
        let after = &rest[line.len()..];
        if line.strip_suffix('\n').unwrap_or(line) == delimiter {
            return Some((&input[..input.len() - rest.len()], after));
        }
        if line.starts_with(delimiter) {
            return None;
        }
        rest = after;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn certain_reading_preserves_words_and_operators() {
        for text in [
            "A_0=x foo-bar ./a:b,c@d%+ #end",
            "echo a#b '# $ * \\' \"# 日本語\"x;cmd&&echo a||b|c\n\tlast #end",
            "echo  x''y\"z\" #end",
        ] {
            assert_eq!(certain_reading(text).as_deref(), text.strip_suffix("#end"));
        }
        for op in ["", " ", "\t", ";", "&&", "||", "|"] {
            let text = format!("{op}# $(); ' \\\necho hi");
            assert_eq!(certain_reading(&text).unwrap(), format!("{op}\necho hi"));
        }
        assert_eq!(certain_reading("\\\necho \\\nx\t\\\n").unwrap(), "echo x\t");
    }

    #[test]
    fn certain_reading_removes_only_whole_redirections() {
        for redirect in [
            ">&1",
            "2>&1",
            "<&3",
            "0<&4",
            ">&-",
            "9>&-",
            ">/dev/null",
            ">> /dev/null",
            "2>\t/dev/null",
            "1>>/dev/null",
            "&>/dev/null",
            "&>> /dev/null",
            "< /dev/null",
        ] {
            let text = format!("echo  {redirect}|head");
            assert_eq!(certain_reading(&text).unwrap(), "echo  |head", "{redirect}");
        }
        assert_eq!(
            certain_reading(">/dev/null echo '>&2'").unwrap(),
            " echo '>&2'"
        );
    }

    #[test]
    fn certain_reading_skips_literal_bodies_and_resumes_after_the_delimiter() {
        for quote in ['\'', '"'] {
            let command = format!("cat <<{quote}A_1{quote} | echo hi\n' $(z)\nA_1\ntouch y");
            assert_eq!(
                certain_reading(&command).unwrap(),
                "cat  | echo hi\ntouch y"
            );
        }
        assert_eq!(certain_reading("cat <<'A'\nA").unwrap().trim(), "cat");
        assert_eq!(
            certain_reading("echo \"$(cat <<'A'\nfix: /a-b_.,\n$(x)\nA\n)\" ok # text").unwrap(),
            "echo \"fix: /a-b_., ��x�\" ok "
        );
        assert_eq!(
            certain_reading("echo \"$(cat <<'A'\nA\n)\"").unwrap(),
            "echo \"\""
        );
    }

    #[test]
    fn certain_reading_refuses_other_syntax() {
        for command in [
            "echo $x # c",
            "echo `x` # c",
            "echo (a) # c",
            "echo a > f # c",
            "echo a\\ b # c",
            "mkdir x 2&>/dev/null",
            "echo x2>&1",
            "cat <<EOF",
            "cat <<-'EOF'",
            "cat <<'EOF'\nbody",
            "cat <<'EOF'\nbody\nEOF ",
            "echo 'a\nb' # c",
            "echo a & echo b # c",
            "echo ~ # c",
            "echo * # c",
            "echo ? # c",
            "echo !",
            "echo {a,b}",
            "echo [x]",
            "echo a|&cat",
            "echo a\\\nb",
            "echo é",
            "echo \x01",
            "echo \"$x\"",
            "echo \"`x`\"",
            "echo \"a\\b\"",
            "echo 'x",
            "echo \"x",
            "echo \"a\nb\"",
            "echo 10>&1",
            "echo >&22",
            "echo >&2x",
            "echo >/dev/null#x",
            "echo <&-",
            "echo 2</dev/null",
            "echo >& 2",
            "echo x>/dev/null",
            "echo;>/dev/null",
            "echo >|/dev/null",
            "echo >/dev/null&>/dev/null",
            "cat <<< x",
            "cat <<'A' <<'B'\nA\nB",
            "cat <<'A-'\nA-",
            "cat <<''\n",
            "cat<<'EOF'\nEOF",
            "cat <<'EOF'x\nEOF",
            "cat <<'EOF' > h1.txt\nhello\nEOF",
            "echo \"$(cat <<'E'\n-x\nE\n)\"",
            "echo \"x$(cat <<'E'\nx\nE\n)\"",
            "echo \"$(cat <<'E'\nx\nE\n) \"",
            "echo \"$(cat <<'E'\nx\nE\n)\"x",
            "echo \"$(cat <<E\nx\nE\n)\"",
            "echo \"$(cat <<'E' \nx\nE\n)\"",
            "echo x\"$(cat <<'E'\nx\nE\n)\"",
            "echo \"$(cat <<'E'\nx\nE\n",
            // Bash ends these bodies at the line that starts with the delimiter.
            "echo \"$(cat <<'E'\nE) $(touch x) \"\nE\n)\"",
            "echo \"$(cat <<'E'\nx\nE)\" ; touch x ; echo \"\nE\n)\"",
            "cat <<'E'\nEx\nE",
        ] {
            assert_eq!(certain_reading(command), None, "{command:?}");
        }
    }
}
