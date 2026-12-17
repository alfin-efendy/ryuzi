//! Root help as Ryuzi prints it: the comparator's rows from the C01 fixtures, with ADR 0003's
//! wording in place of each span that `fixtures/cli/root-help.json` lists under
//! `identity.undecided`, then the section of Ryuzi's own commands.

/// The term column of the root help layout rule, which every identity row's term fits.
const TERM_WIDTH: usize = 36;
/// Where a row's description starts: the two-space indent, the term column and a two-space gap.
const DESCRIPTION_COLUMN: usize = TERM_WIDTH + 4;
/// Below this many cells beside the term column, a term stands alone on its row.
const MIN_DESCRIPTION_WIDTH: usize = 30;
/// Where the description of a term that stands alone starts.
const ALONE_COLUMN: usize = 6;

/// Ryuzi's wording for each identity span, as the ADR 0003 table maps it. This is Ryuzi's own
/// text; only the rows around it and the layout rule are parity.
const WORDING: &[(&str, &str)] = &[
    ("CLAUDE_CODE_SIMPLE=1", "RYUZI_SIMPLE=1"),
    (
        "Anthropic auth is strictly ANTHROPIC_API_KEY or apiKeyHelper via --settings (OAuth and keychain are never read). Third-party providers (Bedrock/Vertex/Foundry) use their own credentials.",
        "Provider credentials come only from environment variables or apiKeyHelper via --settings (Ryuzi's saved credential store is never read).",
    ),
    ("Claude in Chrome", "browser integration"),
    ("claude.ai/code URL", "hosted session URL"),
    ("Claude Desktop app", "desktop app"),
    ("(ccpool_...)", "(hosted environment ID)"),
    (
        "Use an alias for the latest model (e.g. 'fable', 'opus', or 'sonnet') or a model's full name.",
        "Use a provider catalog model ID or provider::model-id.",
    ),
    ("CLAUDE_CODE_SAFE_MODE=1", "RYUZI_SAFE_MODE=1"),
    ("~/.claude.json", "~/.ryuzi.json"),
    ("Claude subscription", "an account plan"),
];

/// Rows a decision changes beyond identity: the row's term, the span and what replaces it.
/// ADR 0025: `--permission-mode` drops `auto`, which Ryuzi does not offer, and the row re-wraps.
const DECIDED: &[(&str, &str, &str)] = &[("--permission-mode <mode>", "\"auto\", ", "")];

/// The commands Ryuzi has and the comparator lacks, which root help lists after the recorded
/// text and one blank line, under this title. Ryuzi's own text, laid out by the recorded rule.
const OWN_TITLE: &str = "Ryuzi commands:";
const OWN_COMMANDS: &[(&str, &str)] = &[
    ("combo", "List, set or delete Combos"),
    (
        "usage",
        "Show the quota of the signed-in subscription accounts",
    ),
];

/// Help lines that the comparator laid out `columns` wide, with each identity span replaced by
/// Ryuzi's wording and every row holding one re-wrapped by the same rule: from 70 columns the
/// description sits beside the term and wraps greedily at spaces to `columns` minus the
/// description column; below that the term stands alone and the description follows at indent 6,
/// wrapped to `columns` minus 6. Every other line is kept.
pub fn with_ryuzi_identity(lines: &[String], columns: usize) -> Vec<String> {
    let root_help = super::fixture("cli/root-help.json");
    let spans: Vec<(String, String)> = root_help["identity"]["undecided"]
        .array()
        .iter()
        .map(|entry| {
            (
                entry["row"].str().to_owned(),
                entry["span"].str().to_owned(),
            )
        })
        .collect();
    for (span, _) in WORDING {
        assert!(
            spans.iter().any(|(_, listed)| listed == span),
            "{span:?} is not an identity span"
        );
    }

    let beside = beside(columns);
    let column = if beside {
        DESCRIPTION_COLUMN
    } else {
        ALONE_COLUMN
    };
    let continuation = " ".repeat(column);
    let mut replaced = 0;
    let mut decided = 0;
    let mut out = Vec::new();
    let mut lines = lines.iter().peekable();
    while let Some(line) = lines.next() {
        let starts = |row: &str| match beside {
            true => line.starts_with(&format!("  {row:<TERM_WIDTH$}  ")),
            false => *line == format!("  {row}"),
        };
        let row_spans: Vec<&str> = spans
            .iter()
            .filter(|(row, _)| starts(row))
            .map(|(_, span)| span.as_str())
            .collect();
        let row_decided: Vec<(&str, &str)> = DECIDED
            .iter()
            .filter(|(row, _, _)| starts(row))
            .map(|(_, span, with)| (*span, *with))
            .collect();
        let add_yolo = starts("--dangerously-skip-permissions");
        if row_spans.is_empty() && row_decided.is_empty() && !add_yolo {
            out.push(line.clone());
            continue;
        }
        let (term, first) = line.split_at(if beside { column } else { line.len() });
        let mut description = first.to_owned();
        while let Some(next) = lines.next_if(|next| next.starts_with(&continuation)) {
            if !description.is_empty() {
                description.push(' ');
            }
            description.push_str(&next[column..]);
        }
        for span in row_spans {
            assert!(description.contains(span), "{span:?} is not in {term:?}");
            description = description.replacen(span, wording(span), 1);
            replaced += 1;
        }
        for (span, with) in row_decided {
            assert!(description.contains(span), "{span:?} is not in {term:?}");
            description = description.replacen(span, with, 1);
            decided += 1;
        }
        let mut wrapped = wrap(&description, columns - column).into_iter();
        match beside {
            true => out.push(format!("{term}{}", wrapped.next().unwrap())),
            false => out.push(term.to_owned()),
        }
        out.extend(wrapped.map(|line| format!("{continuation}{line}")));
        if add_yolo {
            push_row(
                &mut out,
                columns,
                "--yolo",
                "Same as --dangerously-skip-permissions.",
            );
        }
    }
    assert_eq!(replaced, spans.len(), "identity spans replaced");
    assert_eq!(decided, DECIDED.len(), "decided rows replaced");
    out
}

/// Root help as Ryuzi prints it `columns` wide: the recorded `lines` with Ryuzi's identity
/// (`with_ryuzi_identity`), then the own section.
pub fn with_own_section(lines: &[String], columns: usize) -> Vec<String> {
    let mut out = with_ryuzi_identity(lines, columns);
    out.extend(own_section(columns));
    out
}

/// The section of Ryuzi's own commands `columns` wide, led by its blank line, each row laid out
/// by the recorded rule. No line is wider than `columns`, so each takes one terminal row.
pub fn own_section(columns: usize) -> Vec<String> {
    let mut out = vec![String::new(), OWN_TITLE.to_owned()];
    for (term, description) in OWN_COMMANDS {
        push_row(&mut out, columns, term, description);
    }
    let widest = out.iter().map(|line| line.chars().count()).max();
    assert!(widest <= Some(columns), "a line is wider than {columns}");
    out
}

fn push_row(out: &mut Vec<String>, columns: usize, term: &str, description: &str) {
    let beside = beside(columns);
    let column = if beside {
        DESCRIPTION_COLUMN
    } else {
        ALONE_COLUMN
    };
    let continuation = " ".repeat(column);
    let mut wrapped = wrap(description, columns - column).into_iter();
    let first = wrapped.next().unwrap();
    match beside {
        true => out.push(format!("  {term:<TERM_WIDTH$}  {first}")),
        false => out.extend([format!("  {term}"), format!("{continuation}{first}")]),
    }
    out.extend(wrapped.map(|line| format!("{continuation}{line}")));
}

/// The rows root help leaves at the bottom of a console `columns` wide, from the `recorded` rows
/// a fixture lists there for the recorded help, and the cursor's row. Help ends with the own
/// section, which takes the section's height in rows just above the cursor's row: each recorded
/// row above the cursor's row is shifted up by that height, and the cursor's row stays.
pub fn bottom_rows(
    recorded: &[(usize, String)],
    cursor_row: usize,
    columns: usize,
) -> Vec<(usize, String)> {
    let section = own_section(columns);
    let height = section.len();
    let mut rows: Vec<(usize, String)> = recorded
        .iter()
        .map(|(row, text)| {
            let row = if *row < cursor_row {
                *row - height
            } else {
                *row
            };
            (row, text.clone())
        })
        .collect();
    rows.extend((cursor_row - height..).zip(section));
    rows
}

/// Whether descriptions sit beside their terms `columns` wide.
fn beside(columns: usize) -> bool {
    columns >= DESCRIPTION_COLUMN + MIN_DESCRIPTION_WIDTH
}

fn wording(span: &str) -> &'static str {
    WORDING
        .iter()
        .find(|(listed, _)| *listed == span)
        .map(|(_, wording)| *wording)
        .unwrap_or_else(|| panic!("no Ryuzi wording for {span:?}"))
}

/// Greedy wrapping at spaces; a word wider than `limit` keeps a line to itself.
fn wrap(text: &str, limit: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let line = lines.last_mut().unwrap();
        if line.is_empty() {
            line.push_str(word);
        } else if line.chars().count() + 1 + word.chars().count() <= limit {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(word.to_owned());
        }
    }
    lines
}
