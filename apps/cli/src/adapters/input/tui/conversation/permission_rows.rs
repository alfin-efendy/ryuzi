use super::super::printable;
use super::*;

/// The cells before a permission prompt's choice label, ' ❯ 2. ', which its further rows are
/// indented by.
pub(super) const CHOICE_INDENT: usize = 6;

/// The fewest rows a screen has for the Read prompt to keep its blank rows around the call
/// (authorization/read-prompt-root-lengths-120x40-80x24.json, blankRows, and its static reading).
const ROOMY_ROWS: usize = 28;

/// The input keys a permission prompt's summary of a call names first, in this order; the others
/// follow in the input's order (static reading of the comparator's permission dialog).
const SUMMARY_KEYS: [&str; 19] = [
    "file_path",
    "notebook_path",
    "path",
    "pattern",
    "glob",
    "type",
    "pages",
    "offset",
    "limit",
    "output_mode",
    "head_limit",
    "multiline",
    "context",
    "-A",
    "-B",
    "-C",
    "-i",
    "-n",
    "-o",
];

/// A call's input in one line, as the comparator sums it up in a permission prompt: each key as
/// '{key}: {value}', joined by ', ', [`SUMMARY_KEYS`] first. A string is in double quotes, a quote
/// in it and the backslashes before a quote escaped; a list or an object is '(value not shown)';
/// any other value is as JSON writes it. A key that is not a name (an optional '-', a letter, then
/// up to 39 letters, digits or underscores) is counted in a last '+{n} field(s) not shown'.
fn input_summary(input: &serde_json::Map<String, serde_json::Value>) -> String {
    use serde_json::Value;
    let named = |key: &str| {
        let key = key.strip_prefix('-').unwrap_or(key);
        key.starts_with(|first: char| first.is_ascii_alphabetic())
            && key.len() <= 40
            && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    let first = SUMMARY_KEYS
        .iter()
        .filter_map(|key| input.get_key_value(*key));
    let (rest, hidden): (Vec<_>, Vec<_>) = input
        .iter()
        .filter(|(key, _)| !SUMMARY_KEYS.contains(&key.as_str()))
        .partition(|(key, _)| named(key));
    let mut fields: Vec<String> = first
        .chain(rest)
        .map(|(key, value)| match value {
            Value::String(text) => format!("{key}: {}", quoted(text)),
            Value::Array(_) | Value::Object(_) => format!("{key}: (value not shown)"),
            value => format!("{key}: {value}"),
        })
        .collect();
    match hidden.len() {
        0 => {}
        1 => fields.push("+1 field not shown".to_owned()),
        count => fields.push(format!("+{count} fields not shown")),
    }
    fields.join(", ")
}

/// `text` in double quotes, as the comparator quotes a value in a summary: a quote in it is
/// escaped, and a run of backslashes before a quote, the closing one included, is doubled.
pub(super) fn quoted(text: &str) -> String {
    let mut out = String::from('"');
    let mut slashes = 0;
    for c in text.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(slashes * 2));
                out.push_str("\\\"");
                slashes = 0;
            }
            c => {
                out.push_str(&"\\".repeat(slashes));
                out.push(c);
                slashes = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

/// The Read prompt's rows for the call: ' Read({line})', its text after the leading space broken
/// every width less 2 cells, each further row one space in (authorization/read-prompt-root-
/// lengths-120x40-80x24.json, readRow). The line is the Read renderer's when it draws the input,
/// one with file_path, offset and limit as numbers, and pages, beside one other key at most:
/// the path, then ' · pages {pages}', or with an offset or a limit ' · lines {a}-{b}' or
/// ' · from line {a}', a being the offset and at least 1. Any other input shows its `summary`
/// (static reading of the comparator's Read renderer and permission dialog).
fn read_rows(
    input: &serde_json::Map<String, serde_json::Value>,
    summary: &str,
    width: usize,
) -> Vec<String> {
    let drawn = input.iter().all(|(key, value)| match key.as_str() {
        "file_path" | "pages" => value
            .as_str()
            .is_some_and(|text| !text.contains(char::is_control)),
        "offset" | "limit" => value.is_number(),
        _ => false,
    }) && (!input.contains_key("pages") || input.len() <= 2);
    let path = input.get("file_path").and_then(|path| path.as_str());
    let line = match path {
        Some(path) if drawn && !path.is_empty() => {
            let number = |key| {
                input
                    .get(key)
                    .and_then(serde_json::Value::as_f64)
                    .filter(|n| *n != 0.0)
            };
            let pages = input.get("pages").and_then(|pages| pages.as_str());
            match (pages, number("offset"), number("limit")) {
                (Some(pages), ..) if !pages.is_empty() => format!("{path} · pages {pages}"),
                (_, None, None) => path.to_owned(),
                (_, offset, limit) => {
                    let first = offset.unwrap_or(1.0).max(1.0);
                    match limit {
                        Some(limit) => format!("{path} · lines {first}-{}", first + limit - 1.0),
                        None => format!("{path} · from line {first}"),
                    }
                }
            }
        }
        _ => summary.to_owned(),
    };
    wrap::hard(&format!("Read({line})"), width.saturating_sub(2))
        .into_iter()
        .map(|row| format!(" {row}"))
        .collect()
}

/// The cells a file change's lines are drawn in under its row in the transcript
/// (fixtures/authorization/write-over-and-edit-failures-120x40.json: '      1 -old line').
pub(in super::super) const DIFF_INDENT: usize = 5;

/// How many lines a change added and removed, as its row under the call says it: 'Added 1 line,
/// removed 1 line' (fixtures/authorization/write-over-and-edit-failures-120x40.json), one of
/// them alone when the other is none, or nothing when both are
/// (fixtures/terminal/reopened-agents-and-writes-120x100.json, writes).
pub(super) fn changed_lines(added: usize, removed: usize) -> String {
    let lines = |count: usize| if count == 1 { "line" } else { "lines" };
    match (added, removed) {
        (0, 0) => String::new(),
        (0, removed) => format!("Removed {removed} {}", lines(removed)),
        (added, 0) => format!("Added {added} {}", lines(added)),
        (added, removed) => format!(
            "Added {added} {}, removed {removed} {}",
            lines(added),
            lines(removed)
        ),
    }
}

/// A diff's gutter for `number` in a hunk whose widest number has `digits` digits: the number
/// right-aligned in one more cell than that, and a space.
pub(in super::super) fn gutter(number: Option<usize>, digits: usize) -> String {
    match number {
        Some(number) => format!("{number:>width$} ", width = digits + 1),
        None => " ".repeat(digits + 2),
    }
}

/// The rows of `hunks`, `indent` cells in, as the comparator's diff draws them
/// (fixtures/authorization/write-over-and-edit-failures-120x40.json): each line's gutter, '-' for
/// a removed line, '+' for an added one or a space, then the line. Within a run of changes the
/// removed lines are numbered from the run's first old line and the added lines from the same
/// line on. A line longer than `width` less the gutter and two cells wraps, its further rows with
/// an empty gutter and the sign again; hunks are parted by a '...' row (static reading of the
/// comparator's bundle).
pub(in super::super) fn diff_rows(
    hunks: &[Hunk],
    indent: usize,
    width: Option<usize>,
) -> Vec<String> {
    let mut rows = Vec::new();
    for (index, hunk) in hunks.iter().enumerate() {
        if index > 0 {
            rows.push(format!("{}...", " ".repeat(indent)));
        }
        let mut numbered = Vec::new();
        let mut number = hunk.old_start;
        let mut at = 0;
        while at < hunk.lines.len() {
            let first = number;
            while at < hunk.lines.len() && hunk.lines[at].kind == Kind::Removed {
                numbered.push((number, &hunk.lines[at]));
                number += 1;
                at += 1;
            }
            if number != first {
                number = first;
                continue;
            }
            numbered.push((number, &hunk.lines[at]));
            number += 1;
            at += 1;
        }
        let digits = numbered
            .iter()
            .map(|(number, _)| number.to_string().len())
            .max()
            .unwrap_or(1);
        for (number, line) in numbered {
            let sign = match line.kind {
                Kind::Removed => '-',
                Kind::Added => '+',
                Kind::Context => ' ',
            };
            // Only a permission prompt has a width: it wraps and shows control characters.
            let parts = match width {
                Some(_) => prompt_line(&line.text, line.kind == Kind::Added),
                None => vec![printable::tabbed(&line.text).into_owned()],
            };
            for part in parts {
                let pieces = match width {
                    Some(width) => wrap::hard(&part, width.saturating_sub(digits + 4).max(1)),
                    None => vec![part],
                };
                for (at, piece) in pieces.iter().enumerate() {
                    let number = (at == 0).then_some(number);
                    rows.push(format!(
                        "{}{}{sign}{piece}",
                        " ".repeat(indent),
                        gutter(number, digits)
                    ));
                }
            }
        }
    }
    rows
}

/// The rows of `hunks` as [`diff_rows`] draws them in the transcript, but without numbers.
pub(super) fn unnumbered_rows(hunks: &[Hunk], indent: usize) -> Vec<String> {
    let row = |line: &patch::Line| {
        let sign = match line.kind {
            Kind::Removed => '-',
            Kind::Added => '+',
            Kind::Context => ' ',
        };
        let text = printable::tabbed(&line.text);
        format!("{}{sign}{text}", " ".repeat(indent))
    };
    let mut rows = Vec::new();
    for hunk in hunks {
        if !rows.is_empty() {
            rows.push(format!("{}...", " ".repeat(indent)));
        }
        rows.extend(hunk.lines.iter().map(row));
    }
    rows
}

/// How many lines of a Write's content its rows in the transcript show.
pub(super) const WRITTEN_LINES: usize = 10;

/// The rows of the content a Write made or would have made, under its call's row: its first
/// [`WRITTEN_LINES`] lines numbered as [`content_rows`] numbers them, then '… +{n} lines' five
/// cells in for the rest (evidence a703ae8a-1015-41a4-8a0f-2d7f964fc76e, cases long-yes and
/// long-no: 'Wrote 60 lines to long.txt' and 'Rejected write to long.txt', each followed by lines
/// 1-10 and '     … +50 lines').
pub(super) fn written_rows(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let shown: String = lines.iter().take(WRITTEN_LINES).copied().collect();
    let mut rows = content_rows(&shown, DIFF_INDENT);
    let rest = lines.len().saturating_sub(WRITTEN_LINES);
    if rest > 0 {
        let noun = if rest == 1 { "line" } else { "lines" };
        rows.push(format!("{}… +{rest} {noun}", " ".repeat(DIFF_INDENT)));
    }
    rows
}

/// The rows of a file's `text`, `indent` cells in, each line numbered with the diff's gutter and
/// no sign (fixtures/authorization/edit-write-remaining-120x40.json: '  1 outside note'), its
/// tabs counted from its own start.
pub(super) fn content_rows(text: &str, indent: usize) -> Vec<String> {
    numbered_rows(text, indent, |line| {
        vec![printable::tabbed(line.trim_end_matches('\r')).into_owned()]
    })
}

/// [`content_rows`] for a permission prompt, which shows every line and its control characters. In
/// text the call has `added`, the further rows of a broken line stand under the same number.
fn prompt_rows(text: &str, indent: usize, added: bool) -> Vec<String> {
    numbered_rows(text, indent, |line| prompt_line(line, added))
}

/// A line of a file as a permission prompt shows it, without the carriage return of its end: only
/// one that is `added` is broken (chunk-cmf2dtz3.js `hZt`).
fn prompt_line(line: &str, added: bool) -> Vec<String> {
    let line = line.strip_suffix('\r').unwrap_or(line);
    match added {
        true => printable::consent_rows(line),
        false => vec![printable::consent(line)],
    }
}

fn numbered_rows(text: &str, indent: usize, parts: impl Fn(&str) -> Vec<String>) -> Vec<String> {
    let lines: Vec<&str> = text
        .split_inclusive('\n')
        .map(|line| line.trim_end_matches('\n'))
        .collect();
    let digits = lines.len().max(1).to_string().len();
    lines
        .iter()
        .enumerate()
        .flat_map(|(at, line)| {
            let gutter = gutter(Some(at + 1), digits);
            (parts(line).into_iter())
                .map(move |part| format!("{}{gutter}{part}", " ".repeat(indent)))
        })
        .collect()
}

/// A file as a file prompt's header names it: from the project root, with '..' for each folder
/// it climbs out of (fixtures/authorization/edit-write-remaining-120x40.json:
/// '..\outside\new.txt'), and in full on another drive.
pub(super) fn from_root(path: &str, places: Option<&Places>) -> String {
    let Some((places, root)) = places.and_then(|places| Some((places, places.root()?))) else {
        return path.to_owned();
    };
    let resolved = places.resolve(std::path::Path::new(path));
    let key = |part: std::path::Component| part.as_os_str().to_string_lossy().to_lowercase();
    let base: Vec<String> = root.components().map(key).collect();
    let parts: Vec<std::path::Component> = resolved.components().collect();
    let shared = base
        .iter()
        .zip(&parts)
        .take_while(|(base, part)| **base == key(**part))
        .count();
    if shared == 0 {
        return resolved.display().to_string();
    }
    let mut named: Vec<String> = vec!["..".to_owned(); base.len() - shared];
    named.extend(
        parts[shared..]
            .iter()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    named.join(std::path::MAIN_SEPARATOR_STR)
}

/// The line diff the prompt of the Write or Edit `call` previews for its `change`: the file's text
/// before against after, or none for a new file a Write makes, whose lines are drawn instead.
pub(super) fn preview_hunks(call: &ToolUse, change: Option<&tools::Change>) -> Vec<Hunk> {
    if let Some(cell) = change.and_then(|change| change.cell.as_ref()) {
        return match cell.operation {
            notebook::Operation::Replace => patch::hunks(&cell.old_source, &cell.new_source),
            _ => Vec::new(),
        };
    }
    match (call.name.as_str(), change) {
        ("Write", Some(tools::Change { before: None, .. })) | (_, None) => Vec::new(),
        (_, Some(change)) => {
            let before = change.before.as_deref().unwrap_or_default();
            patch::hunks(
                &String::from_utf8_lossy(before),
                &String::from_utf8_lossy(&change.after),
            )
        }
    }
}

/// A file prompt's title, preview and question for the change `change` of the Write or Edit
/// `call`, whose line diff is `hunks` ([`preview_hunks`])
/// (fixtures/authorization/write-over-and-edit-failures-120x40.json,
/// edit-write-remaining-120x40.json): ' Overwrite file' and the line diff against the file on disk
/// for a Write over an existing file, ' Create file' and its numbered lines for a new one, each
/// one cell in; ' Edit file' and the Edit's diff at the left edge.
fn change_rows(
    call: &ToolUse,
    change: &tools::Change,
    hunks: &[Hunk],
    width: usize,
) -> (String, Vec<String>, String) {
    let name = std::path::Path::new(call.text("file_path").unwrap_or_default())
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    match (call.name.as_str(), &change.before) {
        ("Write", Some(_)) => (
            " Overwrite file".to_owned(),
            diff_rows(hunks, 1, Some(width.saturating_sub(2))),
            format!("Do you want to overwrite {name}?"),
        ),
        ("Write", None) => (
            " Create file".to_owned(),
            prompt_rows(&String::from_utf8_lossy(&change.after), 1, true),
            format!("Do you want to create {name}?"),
        ),
        _ => (
            " Edit file".to_owned(),
            diff_rows(hunks, 0, Some(width)),
            format!("Do you want to make this edit to {name}?"),
        ),
    }
}

/// Grep and Glob share the verbose Search renderer (chunk-apeq4vjx.js, JUe and P4r).
pub(super) fn search_summary(call: &ToolUse, pattern: &str) -> String {
    let mut summary = format!("pattern: {}", quoted(pattern));
    if let Some(path) = call.text("path").filter(|path| !path.is_empty()) {
        summary.push_str(", path: ");
        summary.push_str(&quoted(&web_permission_text(path, false)));
    }
    summary
}

static CONTROLS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"\r\n|[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]").expect("valid Unicode categories")
});

/// A Bash call's result and a tool's error: the control characters and direction marks stay for
/// the entry's filter ([`printable`]), and every other format character, which no recording
/// shows, stays visible as in a consent panel.
pub(super) fn result_text(text: &str) -> std::borrow::Cow<'_, str> {
    CONTROLS.replace_all(text, |capture: &regex::Captures<'_>| {
        let found = &capture[0];
        match found
            .chars()
            .all(|c| c.is_control() || printable::direction(c))
        {
            true => found.to_owned(),
            false => found.chars().flat_map(char::escape_default).collect(),
        }
    })
}

/// Keep controls and Unicode format characters visible in consent panels.
pub(in super::super) fn web_permission_text(
    text: &str,
    multiline: bool,
) -> std::borrow::Cow<'_, str> {
    CONTROLS.replace_all(text, |capture: &regex::Captures<'_>| {
        let control = &capture[0];
        if multiline && matches!(control, "\r\n" | "\n") {
            "\n".to_owned()
        } else {
            control.chars().flat_map(char::escape_default).collect()
        }
    })
}

/// The permission prompt's rows, in the comparator's layout
/// (fixtures/authorization/bash-prompt-deny-120x40.json, bash-repeat-approval-120x40.json): a
/// rule, the tool's title and the call's description, the command between dashed rules, the
/// question, the numbered choices with the focused one marked ([`choice_layout`]), and the key
/// hint, which offers Tab to amend while Yes or No has focus. Ryuzi has no auto-mode choice, so No
/// is choice 3 (ADR 0025). A file change shows its file from the project root, then its preview
/// between dashed rules ([`change_rows`]). A Read shows the call between dashed rules with no
/// description row
/// (fixtures/authorization/read-outside-prompt-120x40.json). Two blank rows come first: the
/// comparator's transcript keeps one blank row above its prompt's rule and scrolls up when it
/// would reach it (differential, evidence 61488211-c61f-4abc-af5f-506be06e21b6,
/// bash-repeat-approval-120x40's third prompt), and the row of the auto-mode choice Ryuzi leaves
/// out stays blank above the prompt, so the transcript keeps the comparator's rows (ADR 0025).
/// The Read prompt and a file change's have no auto-mode choice to leave out, so one blank row
/// comes first (fixtures/authorization/write-over-and-edit-failures-120x40.json: the Edit
/// prompt's rule two rows under its call's row). A choice wider than its column breaks at words
/// (fixtures/background/bg-worktree-permission.json, choice2Wrap;
/// settings/webfetch-read-ask-prompt-120x40.json, readOutsidePrompt.rootLength;
/// authorization/prompt-choice-wrap-120x40-80x24.json).
pub(super) fn permission_rows(prompt: &Prompt, width: usize, height: usize) -> Vec<String> {
    permission_rows_from(prompt, width, height, None, &mut Options::default())
}

/// [`permission_rows`], under the name of the agent the question is `from`, and the cells of each
/// choice in `options`.
#[expect(
    clippy::cognitive_complexity,
    reason = "One permission question for every tool that asks: title, body, question and choices differ from tool to tool."
)]
pub(super) fn permission_rows_from(
    prompt: &Prompt,
    width: usize,
    height: usize,
    from: Option<&str>,
    options: &mut Options,
) -> Vec<String> {
    let call = &prompt.call;
    if call.name == tools::plan::ENTER.name {
        let rows = super::super::plan::enter_rows(prompt.focus, width);
        let first = rows.len() - super::super::plan::ENTER_CHOICES.len();
        for (option, row) in (first..rows.len()).enumerate() {
            options.add_choice(row..row + 1, width, option);
        }
        return rows;
    }
    if let Some(review) = &prompt.workflow {
        return super::workflow_review::rows(prompt, review, width, height, options);
    }
    let text = |key: &str| call.text(key).unwrap_or_default();
    let name = |path: &str| {
        std::path::Path::new(path)
            .file_name()
            .map_or(path.to_owned(), |name| name.to_string_lossy().into_owned())
    };
    let tool = match prompt.search {
        Some(_) => "Read",
        None => call.name.as_str(),
    };
    let mut rows = match tool {
        "Read" | "Write" | "Edit" | "NotebookEdit" => vec![String::new(), "─".repeat(width)],
        _ => vec![String::new(), String::new(), "─".repeat(width)],
    };
    let heading = rows.len();
    let mut margin = true;
    let question = match tool {
        _ if let Some(mcp) = &prompt.mcp => {
            use std::io::Write;
            // Bound formatting before wrapping, including JSON strings and nested values.
            // The usual panel fitter below keeps the question and its controls together.
            let mut buffer = vec![0; width.saturating_mul(height)];
            let mut preview = |text: std::fmt::Arguments<'_>| {
                let mut out = buffer.as_mut_slice();
                let clipped = out.write_fmt(text).is_err();
                let left = out.len();
                let text = String::from_utf8_lossy(&buffer[..buffer.len() - left]);
                let mut text = web_permission_text(&text, false).into_owned();
                if clipped {
                    text.push('…');
                }
                wrap::hard(&text, width)
            };
            rows.push(" Tool use".into());
            let title = mcp.heading(width.saturating_sub(8));
            rows.push(format!(" {title}: (MCP)"));
            rows.push("╌".repeat(width));
            // Reserve the separator, two description rows, gap, question,
            // up to three choices, gap and hint below the input preview.
            let limit = height.saturating_sub(10).max(rows.len() + 1);
            for (key, value) in &call.input {
                rows.extend(preview(format_args!(" {key}: {value}")));
                if rows.len() > limit {
                    rows.truncate(limit - 1);
                    rows.push(" …".into());
                    break;
                }
            }
            rows.push("╌".repeat(width));
            let room = width.saturating_sub(12);
            let title = match &mcp.title {
                Some(title) => mcp.pair(title, room),
                None => mcp.heading(room),
            };
            rows.push(format!(" About the {title}:"));
            rows.push(format!(
                " │ {}",
                view::cut(&mcp.description, width.saturating_sub(3))
            ));
            "Do you want to proceed?".to_owned()
        }
        "Skill" => {
            let Ask::Skill {
                description,
                workflow,
                ..
            } = &prompt.question.ask
            else {
                unreachable!("a Skill approval needs its description");
            };
            let skill = web_permission_text(text("skill"), false);
            rows.extend(wrap::hard(&format!(" Use skill \"{skill}\"?"), width));
            rows.extend(wrap::hard(
                " Ryuzi may use instructions, code, or files from this Skill.",
                width,
            ));
            rows.extend([String::new(), "╌".repeat(width)]);
            let description = web_permission_text(description, false);
            // A workflow's description is drawn behind a rule (fixtures/background/
            // workflow-commands-120x40.json, t-skill); a skill's is not.
            match workflow {
                true => rows.extend(
                    wrap::words(&description, width.saturating_sub(3))
                        .into_iter()
                        .map(|row| format!(" │ {row}")),
                ),
                false => rows.extend(wrap::hard(&format!(" {description}"), width)),
            }
            rows.push("╌".repeat(width));
            "Do you want to proceed?".to_owned()
        }
        "ToolSearch" => {
            let Ask::ToolSearch { rule, source, .. } = &prompt.question.ask else {
                unreachable!("ToolSearch asks only under a rule");
            };
            rows.push(" Tool use".into());
            rows.extend(wrap::hard(
                " │ Fetches full schema definitions for deferred tools so they can be called.",
                width,
            ));
            let description = " │ Deferred tools appear by name in <system-reminder> messages. Until fetched, only the name is known — there is no";
            if prompt.description_expanded {
                rows.extend(wrap::hard(
                    &format!("{description} schema in the conversation."),
                    width,
                ));
                rows.extend(wrap::hard(
                    " │ Use select:<name> to request a definition or keywords to search.",
                    width,
                ));
                rows.push(" (ctrl+o to collapse description)".into());
            } else {
                rows.extend(wrap::hard(&format!("{description}…"), width));
                rows.push(" (ctrl+o to expand description)".into());
            }
            rows.extend(["╌".repeat(width), " ToolSearch".into(), "╌".repeat(width)]);
            // A question that offers no rule is a hook's ask: the rule that formed it is the
            // hook's for this one call, and no rule the user could find and update.
            if prompt.question.offer != Offer::Nothing {
                rows.extend(ask_rule_rows(rule, *source));
            }
            "Do you want to proceed?".to_owned()
        }
        "WebSearch" => {
            margin = false;
            let query = web_permission_text(text("query"), false);
            rows.push(" Tool use".to_owned());
            rows.extend(wrap::hard(
                &format!(" │ Ryuzi wants to search the web for: {query}"),
                width,
            ));
            rows.push("╌".repeat(width));
            rows.extend(wrap::hard(&format!(" Web Search(\"{query}\")"), width));
            if let Some(filter) = tools::web_search::Search::parse(call).and_then(|s| s.domains) {
                use tools::web_search::Domains;
                let (label, domains) = match filter {
                    Domains::Blocked(names) => ("Blocked", names),
                    Domains::Allowed(names) => ("Allowed", names),
                };
                let domains = domains.join(", ");
                let domains = web_permission_text(&domains, false);
                rows.extend(wrap::hard(&format!(" {label} domains: {domains}"), width));
            }
            rows.extend(wrap::hard(
                &format!(" Send query to {}", tools::web_search::DESTINATION),
                width,
            ));
            rows.push("╌".repeat(width));
            "Do you want to proceed?".to_owned()
        }
        "WebFetch" => {
            let Ask::WebFetch { host, .. } = &prompt.question.ask else {
                unreachable!("a WebFetch approval needs a host");
            };
            rows.push(" Fetch".to_owned());
            rows.extend(wrap::hard(
                &format!(" Ryuzi wants to fetch content from {host}"),
                width,
            ));
            rows.extend([String::new(), "╌".repeat(width)]);
            let url = web_permission_text(text("url"), false);
            rows.extend(wrap::hard(&format!(" url: {url}"), width));
            let shown = web_permission_text(text("prompt"), true);
            rows.extend(wrap::hard(&format!(" prompt: {shown}"), width));
            rows.push("╌".repeat(width));
            if let Ask::WebFetch {
                rule: Some((rule, source)),
                ..
            } = &prompt.question.ask
            {
                rows.push(String::new());
                rows.extend(ask_rule_rows(rule, *source));
            }
            "Do you want to allow Ryuzi to fetch this content?".to_owned()
        }
        "Read" => {
            // The blank rows around the call are left out once the input's summary is as long as
            // the width less 20, counted as the comparator counts a string's length, and on a
            // screen of fewer than 28 rows (settings/webfetch-read-ask-prompt-120x40.json,
            // readOutsidePrompt.rootLength rule (2); authorization/read-prompt-root-lengths-
            // 120x40-80x24.json, blankRows, and their static reading).
            let summary = input_summary(&call.input);
            margin =
                summary.encode_utf16().count() < width.saturating_sub(20) && height >= ROOMY_ROWS;
            rows.push(" Read file".to_owned());
            rows.extend(margin.then(String::new));
            rows.push("╌".repeat(width));
            match &prompt.search {
                Some(search) => rows.extend(wrap::hard(&format!(" │ Search({search})"), width)),
                None => rows.extend(read_rows(&call.input, &summary, width)),
            }
            rows.push("╌".repeat(width));
            "Do you want to proceed?".to_owned()
        }
        "Bash" => {
            rows.push(" Bash command".to_owned());
            rows.extend(
                call.text("description")
                    .map(|description| format!(" {description}")),
            );
            rows.push(String::new());
            rows.push("╌".repeat(width));
            let command = printable::consent(text("command"));
            rows.extend(command_rows(&command, width));
            rows.push("╌".repeat(width));
            let reason = match &prompt.question.ask {
                Ask::UnclearArithmetic => Some(format!(
                    "{} Read the command, and don't go ahead if you can't tell what it does.",
                    tools::UNCLEAR_ARITHMETIC
                )),
                ask @ Ask::SuspiciousPath(_) => Some(tools::unanswered_text("Bash", ask)),
                _ => None,
            };
            if let Some(reason) = reason {
                rows.push(String::new());
                rows.extend(
                    wrap::words(&reason, width.saturating_sub(4).max(1))
                        .into_iter()
                        .map(|line| format!(" │ {line}")),
                );
            }
            "Do you want to proceed?".to_owned()
        }
        // fixtures/authorization/notebook-edit-120x40.json, steps 0 and 3. Only the
        // selected cell's source belongs between the rules: the lines a replace changes, the
        // new cell of an insert, the cell a delete removes. The cell type follows the cell when
        // the call names one, and a call that names no cell leaves its place empty
        // (notebook-edit-more-120x40.json, cases delete, insert and typed-replace).
        "NotebookEdit" => {
            let path = text("notebook_path");
            let file = name(path);
            let cell = prompt.question.change.as_ref();
            let cell = cell.and_then(|change| change.cell.as_deref());
            let (operation, preview, question) = match text("edit_mode") {
                "insert" => (
                    "Insert new cell",
                    prompt_rows(text("new_source"), 1, true),
                    format!("Do you want to insert this cell into {file}?"),
                ),
                "delete" => (
                    "Delete cell",
                    prompt_rows(cell.map_or("", |cell| &cell.old_source), 1, false),
                    format!("Do you want to delete this cell from {file}?"),
                ),
                _ => (
                    "Replace cell contents",
                    diff_rows(&prompt.hunks, 1, Some(width.saturating_sub(2))),
                    format!("Do you want to make this edit to {file}?"),
                ),
            };
            let kind = call
                .text("cell_type")
                .map_or_else(String::new, |kind| format!(" ({kind})"));
            rows.extend([
                " Edit notebook".to_owned(),
                format!(" {path}"),
                format!(" {operation} for cell {}{kind}", text("cell_id")),
                String::new(),
                "╌".repeat(width),
            ]);
            rows.extend(preview);
            rows.push("╌".repeat(width));
            question
        }
        "Write" | "Edit" => match &prompt.question.change {
            Some(change) => {
                let (title, preview, question) = change_rows(call, change, &prompt.hunks, width);
                rows.extend([title, format!(" {}", prompt.file), String::new()]);
                rows.push("╌".repeat(width));
                rows.extend(preview);
                rows.push("╌".repeat(width));
                question
            }
            None => {
                let file = name(text("file_path"));
                let title = match call.name.as_str() {
                    "Write" => " Create file",
                    _ => " Edit file",
                };
                rows.extend([title.to_owned(), format!(" {file}")]);
                format!("Do you want to make this edit to {file}?")
            }
        },
        // worktree-shell-120x40.json, path-registered and rows: what the call does and why it
        // asks, or what the removal would discard, which is the question.
        "EnterWorktree" | "ExitWorktree"
            if matches!(prompt.question.ask, Ask::Worktree(_) | Ask::Rule) =>
        {
            margin = false;
            let gutter = |text: &str| {
                let text = web_permission_text(text, false);
                let lines = wrap::words(&text, width.saturating_sub(4).max(1)).into_iter();
                lines.map(|line| format!(" │ {line}")).collect::<Vec<_>>()
            };
            let rule = "╌".repeat(width);
            match &prompt.question.ask {
                Ask::Worktree(at_stake) if call.name == "ExitWorktree" => {
                    rows.push(" Remove this worktree?".to_owned());
                    rows.push(rule.clone());
                    rows.extend(gutter(at_stake));
                    rows.push(rule);
                    String::new()
                }
                ask => {
                    rows.push(" Tool use".to_owned());
                    rows.extend(gutter(tools::worktree::about(&call.name)));
                    rows.push(rule.clone());
                    rows.extend(gutter(&tools::worktree::call_title(call)));
                    rows.push(rule);
                    if let Ask::Worktree(asked) = ask {
                        let reason = tools::worktree::denial_reason(&call.name, asked);
                        rows.extend(reason.map_or_else(Vec::new, |(_, why)| gutter(&why)));
                    }
                    rows.push(String::new());
                    "Do you want to proceed?".to_owned()
                }
            }
        }
        tool => {
            rows.push(format!(" {tool}"));
            rows.extend(call.file_path().map(|path| format!(" {path}")));
            "Do you want to proceed?".to_owned()
        }
    };
    // Whose the question is, after its title.
    if let (Some(from), Some(title)) = (from, rows.get_mut(heading)) {
        let from = web_permission_text(from, false);
        title.push_str(&format!(" · {from}"));
    }
    rows.extend(margin.then(String::new));
    if !question.is_empty() {
        rows.push(format!(" {question}"));
    }
    for (index, label) in prompt.choices().iter().enumerate() {
        let from = rows.len();
        rows.extend(choice_layout(prompt, index, label, width).0);
        options.add_choice(from..rows.len(), width, index);
    }
    if call.name != "WebFetch" {
        rows.extend([String::new(), prompt.hint().to_owned()]);
    }
    if prompt.mcp.is_some() {
        let (rows, hidden) = view::fitted(rows, height);
        options.cut(hidden);
        return rows;
    }
    rows
}

/// The Bash prompt's command rows on a screen `width` columns wide. A one-line command of at
/// most 80 cells is drawn after one space; a longer or multiline command is drawn after the
/// gutter ' │ ' on every row, each of its lines wrapped at words in `width - 4` cells
/// (fixtures/authorization/command-gutter-120x40.json: 12 and 50 cells have no gutter, 89, 94 and
/// 96 cells have one, and a 131-cell command and two lines have it on every row; 80x24 records
/// 50 cells without and a 106-cell wrapped command with it). The exact single-line threshold
/// between 50 and 89 cells and other widths are not measured; 80 cells fits every recorded case.
pub(in super::super) fn command_rows(command: &str, width: usize) -> Vec<String> {
    let lines: Vec<&str> = command.split('\n').collect();
    let wide = lines.len() > 1
        || lines
            .iter()
            .map(|line| wrap::cells(line))
            .max()
            .unwrap_or(0)
            > 80;
    if !wide {
        return vec![format!(" {command}")];
    }
    let room = width.saturating_sub(4).max(1);
    lines
        .into_iter()
        .flat_map(|line| wrap::hard(line, room))
        .map(|row| format!(" │ {row}"))
        .collect()
}

fn rule_source(source: permission::Source) -> &'static str {
    match source {
        permission::Source::CliArg => "the command line",
        permission::Source::User => "user settings",
        permission::Source::Project => "project settings",
        permission::Source::Local => "project local settings",
        permission::Source::Session => "the Session",
        permission::Source::Command => "the running command",
    }
}

/// The rows under a call that a rule or a hook denied: 'Not run · permission denied', with the
/// source of the rule when a rule denied it, and the reason its result `content` gives
/// ([`tool_hooks::reason`]).
pub(super) fn denied_rows(source: Option<permission::Source>, content: &str) -> Vec<String> {
    let mut row = "  ⎿ \u{a0}Not run · permission denied".to_owned();
    if let Some(source) = source {
        row.push_str(&format!(" · rule from {}", rule_source(source)));
    }
    let mut rows = vec![row];
    rows.extend(tool_hooks::reason(content).map(|reason| format!("     │ Reason: {reason}")));
    rows
}

fn ask_rule_rows(rule: &Rule, source: permission::Source) -> [String; 2] {
    let source = rule_source(source);
    let text = rule.text();
    let rule = web_permission_text(&text, false);
    [
        format!(" Rule {rule} from {source} says to ask."),
        " /permissions to update rules".into(),
    ]
}

/// The rule input's words: what follows 'Yes, and don’t ask again for: '.
const RULE_LABEL: &str = "Yes, and don\u{2019}t ask again for: ";

/// The rows of choice `index`, whose label is `label`, on a screen `width` columns wide, and the
/// cursor cell it draws, as a row counted from its first and a column. A label wraps at words in
/// the label column, from [`CHOICE_INDENT`] cells in to one before the edge, its further rows
/// [`CHOICE_INDENT`] cells in, a word longer than the column broken at its edge; a focused Yes or
/// No that Tab made an input shows the words typed or its placeholder, with the cursor cell after
/// the words or on the placeholder's first cell. The focused rule choice is an input laid out
/// from the column after [`RULE_LABEL`] to the edge, wrapped there, its further rows starting in
/// that column, with the cursor cell after the text; a text that exactly fills its last row ends
/// in '…' there, with no cursor cell
/// (fixtures/authorization/prompt-choice-wrap-120x40-80x24.json, bash-prompt-amend-120x40.json).
fn choice_layout(
    prompt: &Prompt,
    index: usize,
    label: &str,
    width: usize,
) -> (Vec<String>, Option<(usize, usize)>) {
    let focused = index == prompt.focus;
    let marker = if focused { '❯' } else { ' ' };
    let first = format!(" {marker} {}. ", index + 1);
    let rule = match &prompt.question.offer {
        Offer::Rule(rule) if focused && prompt.is_rule(index) => rule.content.as_deref(),
        _ => None,
    };
    if let Some(rule) = rule {
        let column = CHOICE_INDENT + wrap::cells(RULE_LABEL);
        if rule.is_empty() {
            return (
                vec![format!(
                    "{first}{RULE_LABEL}command prefix (e.g., npm run *)"
                )],
                Some((0, column)),
            );
        }
        let room = width.saturating_sub(column).max(1);
        let mut lines: Vec<String> = wrap::hard(rule, room)
            .into_iter()
            .map(|line| line.trim_end_matches(' ').to_owned())
            .collect();
        let last = lines.len() - 1;
        let full = wrap::cells(&lines[last]) >= room;
        if full {
            let kept: String = {
                let mut graphemes: Vec<&str> =
                    unicode_segmentation::UnicodeSegmentation::graphemes(
                        lines[last].as_str(),
                        true,
                    )
                    .collect();
                graphemes.pop();
                graphemes.concat()
            };
            lines[last] = format!("{kept}…");
        }
        let cursor = (!full).then(|| (last, column + wrap::cells(&lines[last])));
        let rows = lines
            .iter()
            .enumerate()
            .map(|(at, line)| match at {
                0 => format!("{first}{RULE_LABEL}{line}"),
                _ => format!("{}{line}", " ".repeat(column)),
            })
            .collect();
        return (rows, cursor);
    }
    // An input keeps its words on its row while another choice has the focus; only the focused
    // one draws a cursor cell (the comparator measured on the Bash prompt, 2026-12-14, ticket 34).
    let room = width.saturating_sub(CHOICE_INDENT + 1);
    let (label, before) = match prompt.input(index) {
        Some(input) => {
            let (label, before) = prompt.amend_label(index, &input.words);
            // What the label holds up to the cursor: its word, the comma and the words before it.
            let to_cursor = label[..before + input.byte()].to_owned();
            (label, focused.then_some(to_cursor))
        }
        None => (label.to_owned(), None),
    };
    if let Some(mcp) = &prompt.mcp {
        if index == 1 && matches!(prompt.question.offer, Offer::Rule(_)) {
            return (mcp.remember(&first, &label, room), None);
        }
        let label = view::cut(&label, room);
        let cursor = before.map(|text| (0, CHOICE_INDENT + wrap::cells(&text).min(room)));
        return (vec![format!("{first}{label}")], cursor);
    }
    let lines = wrap::hard(&label, room);
    let rows: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(at, line)| {
            let line = line.trim_end_matches(' ');
            match at {
                0 => format!("{first}{line}"),
                _ => format!("{}{line}", " ".repeat(CHOICE_INDENT)),
            }
        })
        .collect();
    // The cursor cell follows the typed text, a space at its end included, which the drawn row
    // leaves out (parity check, evidence c4a9bb08-d078-443d-b1be-6eef96efc524, amend-yes).
    // It is on the placeholder's first cell while nothing is typed, and on the words' first
    // character after an Up.
    let cursor = before.map(|to_cursor| {
        let lines = wrap::hard(&to_cursor, room);
        (
            lines.len() - 1,
            CHOICE_INDENT + wrap::cells(&lines[lines.len() - 1]),
        )
    });
    (rows, cursor)
}

/// The cursor cell the permission prompt draws on a screen `width` columns wide and `height` rows
/// high, as its row from the prompt's first and its column: in its focused input, if it has one.
pub(super) fn prompt_cursor(
    prompt: &Prompt,
    width: usize,
    height: usize,
) -> Option<(usize, usize)> {
    if let Some(review) = &prompt.workflow {
        return super::workflow_review::cursor(prompt, review, width, height);
    }
    let choices = prompt.choices();
    let label = choices.get(prompt.focus)?;
    let (_, cursor) = choice_layout(prompt, prompt.focus, label, width);
    let (row, column) = cursor?;
    let first = format!(" ❯ {}. ", prompt.focus + 1);
    let rows = permission_rows(prompt, width, height);
    let at = rows.iter().position(|shown| shown.starts_with(&first))?;
    Some((at + row, column))
}

/// A command's control characters stand on its own rows, and only what a call would add to a file
/// is broken at them (chunk-3ng23a62.js `gg`, chunk-cmf2dtz3.js `hZt` and `m`).
#[test]
fn only_added_lines_break_at_a_control_character() {
    let hostile = "a\rb\u{85}c\u{2028}d\u{200b}e\x0c";
    let shown = "a\u{fffd}b\u{fffd}c<U+2028>d<U+200B>e\u{fffd}";
    let broken = [
        "a\u{fffd}",
        "[line break] b\u{fffd}",
        "[line break] c<U+2028>",
        "[line break] d<U+200B>e\u{fffd}",
    ];
    assert_eq!(
        command_rows(&printable::consent(&format!("{hostile}\n\tx")), 60),
        [format!(" │ {shown}"), " │         x".to_owned()]
    );
    assert_eq!(prompt_rows(hostile, 0, false), [format!(" 1 {shown}")]);
    assert_eq!(
        prompt_rows(hostile, 0, true),
        broken.map(|row| format!(" 1 {row}"))
    );
    let line = |kind| patch::Line {
        kind,
        text: hostile.to_owned(),
    };
    let hunk = Hunk {
        old_start: 1,
        lines: vec![line(Kind::Removed), line(Kind::Added), line(Kind::Context)],
    };
    let mut drawn = vec![format!(" 1 -{shown}")];
    drawn.extend(broken.map(|row| format!(" 1 +{row}")));
    drawn.push(format!(" 2  {shown}"));
    assert_eq!(diff_rows(&[hunk], 0, Some(60)), drawn);
    // A line that starts as a broken one's further row does is told apart from it.
    assert_eq!(
        prompt_rows("\u{200b}[line break] x\n[line break] y\r\n", 0, true),
        [
            " 1 <U+200B>\u{fffd}line break] x",
            " 2 \u{fffd}line break] y"
        ]
    );
}

#[test]
fn webfetch_permission_rows_wrap_and_show_prompt_controls_as_text() {
    let url = format!("https://example.invalid/{}", "x".repeat(120));
    let prompt = Prompt {
        mcp: None,
        search: None,
        call: ToolUse {
            id: "toolu_fetch".into(),
            name: "WebFetch".into(),
            input: serde_json::json!({"url": url, "prompt": "First line\r\nSecond\tline\u{1b}."})
                .as_object()
                .unwrap()
                .clone(),
        },
        question: Question {
            mode_revision: 0,
            ask: Ask::WebFetch {
                host: "example.invalid".into(),
                rule: None,
            },
            offer: Offer::Nothing,
            change: None,
            workflow: None,
        },
        file: String::new(),
        hunks: Vec::new(),
        focus: 0,
        past: 0,
        drawn: false,
        description_expanded: false,
        amend: [None, None],
        workflow: None,
        reply: std::sync::mpsc::channel().0,
    };
    let rows = permission_rows(&prompt, 56, 40);
    assert!(rows.iter().all(|row| wrap::cells(row) <= 56), "{rows:?}");
    assert!(
        rows.iter().all(|row| !row.chars().any(char::is_control)),
        "{rows:?}"
    );
    assert!(rows.iter().any(|row| row == " prompt: First line"));
    assert!(rows.iter().any(|row| row == r"Second\tline\u{1b}."));
}

#[test]
fn webfetch_permission_rows_show_format_characters_in_the_url_and_prompt() {
    let prompt = Prompt {
        mcp: None,
        search: None,
        call: ToolUse {
            id: "toolu_fetch".into(),
            name: "WebFetch".into(),
            input: serde_json::json!({
                "url": "https://example.invalid/files/\u{202e}txt.exe\u{202c}",
                "prompt": "Read \u{2066}the\u{2069} café menu\u{200b}."
            })
            .as_object()
            .unwrap()
            .clone(),
        },
        question: Question {
            mode_revision: 0,
            ask: Ask::WebFetch {
                host: "example.invalid".into(),
                rule: Some((
                    Rule::parse("WebFetch(domain:ex\u{ad}ample.invalid)").unwrap(),
                    permission::Source::User,
                )),
            },
            offer: Offer::Nothing,
            change: None,
            workflow: None,
        },
        file: String::new(),
        hunks: Vec::new(),
        focus: 0,
        past: 0,
        drawn: false,
        description_expanded: false,
        amend: [None, None],
        workflow: None,
        reply: std::sync::mpsc::channel().0,
    };
    let rows = permission_rows(&prompt, 120, 40);
    for expected in [
        r" url: https://example.invalid/files/\u{202e}txt.exe\u{202c}",
        r" prompt: Read \u{2066}the\u{2069} café menu\u{200b}.",
        r" Rule WebFetch(domain:ex\u{ad}ample.invalid) from user settings says to ask.",
    ] {
        assert!(rows.iter().any(|row| row == expected), "{rows:?}");
    }
}

#[test]
fn websearch_permission_rows_show_format_characters_in_the_query_and_filter() {
    let prompt = Prompt {
        mcp: None,
        search: None,
        call: ToolUse {
            id: "toolu_search".into(),
            name: "WebSearch".into(),
            input: serde_json::json!({
                "query": "café \u{202e}menu\u{202c}",
                "allowed_domains": ["exam\u{2066}ple.invalid\u{2069}"]
            })
            .as_object()
            .unwrap()
            .clone(),
        },
        question: Question {
            mode_revision: 0,
            ask: Ask::WebSearch(std::path::PathBuf::from("Work\u{202e}space")),
            offer: Offer::Rule(Rule::parse("WebSearch").unwrap()),
            change: None,
            workflow: None,
        },
        file: String::new(),
        hunks: Vec::new(),
        focus: 0,
        past: 0,
        drawn: false,
        description_expanded: false,
        amend: [None, None],
        workflow: None,
        reply: std::sync::mpsc::channel().0,
    };
    let rows = permission_rows(&prompt, 120, 40);
    for expected in [
        r" │ Ryuzi wants to search the web for: café \u{202e}menu\u{202c}",
        r#" Web Search("café \u{202e}menu\u{202c}")"#,
        r" Allowed domains: exam\u{2066}ple.invalid\u{2069}",
        r"   2. Yes, and don't ask again for Web Search commands in Work\u{202e}space",
    ] {
        assert!(rows.iter().any(|row| row == expected), "{rows:?}");
    }
}
