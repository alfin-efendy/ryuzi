//! Trusted footer links. A badge is a terminal hyperlink, never a keyboard selection.
use std::collections::VecDeque;
use std::io;
use std::sync::LazyLock;

use ratatui::{buffer::Buffer, style::Color};
use regex::{Captures, Regex};
use unicode_segmentation::UnicodeSegmentation;
use url::Url;

use super::{terminal, view, wrap};
use crate::adapters::{input::debug, output::settings};
use crate::domain::{action::Content, session::Message};

/// The schemes a link may use (`yJa` in chunk-hzjkm5a6.js).
const SCHEMES: [&str; 13] = [
    "https",
    "http",
    "vscode",
    "vscode-insiders",
    "cursor",
    "windsurf",
    "zed",
    "jetbrains",
    "idea",
    "slack",
    "linear",
    "notion",
    "figma",
];
/// The limits of chunk-7efwbsvy.js: badges shown, matches kept and read per entry and scan,
/// label cells, URL length, characters per text and per scan, texts per scan.
const SHOWN: usize = 5;
const KEPT: usize = SHOWN * 4;
const CEILING: usize = KEPT * 10;
const LABEL_CELLS: usize = 28;
const INDICATOR_CELLS: usize = 6;
const URL_LENGTH: usize = 2048;
const TEXT_TAIL: usize = 8192;
const SCAN_TAIL: usize = 65536;
const TEXTS: usize = 256;

static FIELD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{([^{}]+)\}").unwrap());

#[derive(Default)]
pub(super) struct Footer {
    indicator: String,
    rules: Vec<Rule>,
    links: Vec<Link>,
}

struct Rule {
    pattern: Regex,
    template: String,
    origin: String,
    label: Option<String>,
}

struct Link {
    url: String,
    label: String,
}

/// `text` without terminal escapes and control characters, trimmed and cut to `cells` cells,
/// the last of them '…' when it is cut.
fn clean(text: &str, cells: usize) -> String {
    static ESCAPE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)|[@-Z\\-_])").unwrap()
    });
    let text = ESCAPE
        .replace_all(text, "")
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>();
    let text = text.trim();
    if wrap::cells(text) <= cells {
        return text.to_owned();
    }
    let mut cut = String::new();
    let mut used = 0;
    for grapheme in text.graphemes(true) {
        used += wrap::cells(grapheme);
        if used > cells - 1 {
            break;
        }
        cut.push_str(grapheme);
    }
    cut.push('…');
    cut
}

/// What `encodeURIComponent` makes of `value`.
fn component(value: &str) -> String {
    value
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn fill(template: &str, captures: &Captures<'_>, encode: bool) -> String {
    FIELD
        .replace_all(template, |field: &Captures<'_>| {
            let value = captures.name(&field[1]).map_or("", |m| m.as_str());
            if encode {
                component(value)
            } else {
                value.to_owned()
            }
        })
        .into_owned()
}

/// The origin a link is pinned to; a scheme without one gives its scheme and host.
fn origin(url: &Url) -> String {
    match url.origin() {
        origin @ url::Origin::Tuple(..) => origin.ascii_serialization(),
        url::Origin::Opaque(_) => {
            let port = url
                .port()
                .map(|port| format!(":{port}"))
                .unwrap_or_default();
            format!("{}://{}{port}", url.scheme(), url.host_str().unwrap_or(""))
        }
    }
}

impl Rule {
    fn parse(entry: &serde_json::Value) -> Option<Self> {
        if entry["type"] != "regex" {
            return None;
        }
        let label = match entry.get("label") {
            None => None,
            Some(serde_json::Value::String(label)) => Some(label.clone()),
            Some(_) => return None,
        };
        let (Some(pattern), Some(template)) = (entry["pattern"].as_str(), entry["url"].as_str())
        else {
            return None;
        };
        let pattern = Regex::new(pattern)
            .map_err(|_| {
                debug::log(
                    debug::Level::Warn,
                    "Ignoring invalid footerLinksRegexes pattern",
                );
            })
            .ok()?;
        // The template's origin is literal: its placeholders are read as any text.
        let pinned = Url::parse(&FIELD.replace_all(template, "x"))
            .ok()
            .filter(|url| SCHEMES.contains(&url.scheme()));
        let Some(pinned) = pinned else {
            debug::log(
                debug::Level::Warn,
                "Ignoring a footerLinksRegexes url without a literal origin and an allowed scheme",
            );
            return None;
        };
        Some(Self {
            pattern,
            template: template.to_owned(),
            origin: origin(&pinned),
            label,
        })
    }

    fn link(&self, captures: &Captures<'_>) -> Option<Link> {
        let url = fill(&self.template, captures, true);
        // Check before parsing, since URL normalization removes dot segments.
        let path = url.split(['?', '#']).next()?;
        if url.encode_utf16().count() > URL_LENGTH
            || url.chars().any(char::is_control)
            || path.split(['/', '\\']).any(|s| {
                matches!(
                    s.to_ascii_lowercase().replace("%2e", ".").as_str(),
                    "." | ".."
                )
            })
            || origin(&Url::parse(&url).ok()?) != self.origin
        {
            return None;
        }
        let label = match self.label.as_deref() {
            Some(template) if !template.is_empty() => fill(template, captures, false),
            _ => captures[0].to_owned(),
        };
        let label = clean(&label, LABEL_CELLS);
        (!label.is_empty()).then_some(Link { url, label })
    }
}

/// The last `count` characters of `text`.
fn tail(text: &str, count: usize) -> &str {
    let skip = text.chars().count().saturating_sub(count);
    text.char_indices()
        .nth(skip)
        .map_or("", |(start, _)| &text[start..])
}

/// The reply texts and tool results of `messages`, the newest last, as one text (`ant`).
fn readable(messages: &[Message]) -> String {
    let texts: Vec<&str> = messages
        .iter()
        .flat_map(|message| match message {
            Message::Assistant(text) => vec![text.as_str()],
            Message::AssistantBlocks(blocks) => blocks
                .iter()
                .filter_map(|block| match block {
                    Content::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect(),
            Message::UserBlocks(blocks) => blocks
                .iter()
                .filter_map(|block| match block {
                    Content::ToolResult(result) => Some(result.content.as_str()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect();
    let mut kept: Vec<&str> = Vec::new();
    let mut length = 0;
    for text in texts.iter().rev().take(TEXTS) {
        if length >= SCAN_TAIL {
            break;
        }
        let text = tail(text, TEXT_TAIL);
        if !text.is_empty() {
            length += text.chars().count() + 1;
            kept.push(text);
        }
    }
    kept.reverse();
    tail(&kept.join("\n"), SCAN_TAIL).to_owned()
}

/// Whether the person wrote `message`: a tool result or an interruption marker is not a
/// prompt (`iko`).
fn prompted(message: &Message) -> bool {
    match message {
        Message::User(_) | Message::ExpandedPrompt { .. } => true,
        Message::UserBlocks(blocks) => match blocks.first() {
            Some(Content::Text(text)) => !text.starts_with("[Request interrupted by user"),
            _ => !blocks.iter().any(|b| matches!(b, Content::ToolResult(_))),
        },
        _ => false,
    }
}

impl Footer {
    pub fn load() -> Self {
        Self::from(
            &std::env::var("RYUZI_FOOTER_INDICATOR").unwrap_or_default(),
            &settings::footer_links(),
        )
    }

    /// The footer of the indicator variable's value and the trusted entries.
    pub fn from(indicator: &str, entries: &[serde_json::Value]) -> Self {
        Self {
            indicator: clean(indicator, INDICATOR_CELLS),
            rules: entries.iter().filter_map(Rule::parse).collect(),
            links: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.links.clear();
    }

    pub fn has_links(&self) -> bool {
        !self.links.is_empty()
    }

    /// Adds the links of what followed the last prompt in `history`.
    pub fn scan(&mut self, history: &[Message]) {
        if self.rules.is_empty() {
            return;
        }
        let start = history.iter().rposition(prompted).map_or(0, |i| i + 1);
        self.add(&readable(&history[start..]));
    }

    /// The links of a reopened Session's whole `history` (`snt`).
    pub fn rehydrate(&mut self, history: &[Message]) {
        self.links.clear();
        if !self.rules.is_empty() {
            self.add(&readable(history));
        }
    }

    /// The matches in `text` go first, the newest first; a shown link they repeat moves up
    /// (`Qve`, `Yve`).
    fn add(&mut self, text: &str) {
        let mut found = Vec::new();
        for rule in &self.rules {
            let mut kept = VecDeque::new();
            for captures in rule.pattern.captures_iter(text).take(CEILING) {
                kept.push_back(captures);
                if kept.len() > KEPT {
                    kept.pop_front();
                }
            }
            for captures in kept {
                if let Some(link) = rule.link(&captures) {
                    found.push((captures.get(0).map_or(0, |m| m.start()), link));
                }
            }
        }
        found.sort_by_key(|(start, _)| *start);
        let mut fresh: Vec<Link> = Vec::new();
        for (_, link) in found.into_iter().rev() {
            if !fresh.iter().any(|shown| shown.url == link.url) {
                fresh.push(link);
            }
        }
        if fresh.is_empty() {
            return;
        }
        self.links
            .retain(|old| !fresh.iter().any(|link| link.url == old.url));
        fresh.append(&mut self.links);
        fresh.truncate(SHOWN);
        self.links = fresh;
    }

    pub fn mode(&self) -> String {
        let mut row = view::MANUAL_MODE.to_owned();
        if !self.indicator.is_empty() {
            row.push_str(" · ◆ ");
            row.push_str(&self.indicator);
        }
        row
    }

    pub fn append(&self, row: &mut String) {
        for link in &self.links {
            row.push_str(" · ");
            row.push_str(&link.label);
        }
    }

    // Insert OSC only after layout. Counting escape bytes as cells breaks clipping and diffs.
    fn linked(&self, row: &str) -> Option<String> {
        let mut prefix = self.mode();
        let mut rest = row.strip_prefix(&prefix)?;
        for link in &self.links {
            let Some(after) = rest
                .strip_prefix(" · ")
                .and_then(|s| s.strip_prefix(&link.label))
            else {
                break;
            };
            prefix.push_str(&format!(
                " · \x1b]8;;{}\x1b\\{}\x1b]8;;\x1b\\",
                link.url, link.label
            ));
            rest = after;
        }
        prefix.push_str(rest);
        (prefix != row).then_some(prefix)
    }

    pub fn link_inline(&self, rows: &mut [String]) {
        if self.has_links() {
            for row in rows.iter_mut().rev().take(2) {
                if let Some(linked) = self.linked(row) {
                    *row = linked;
                }
            }
        }
    }

    /// Ratatui writes only changed cells. Repaint the visible links together so an
    /// unchanged label also acquires its new target when the list shifts.
    pub fn draw_links(&self, buf: &Buffer) -> io::Result<()> {
        if !self.has_links() || buf.area.width == 0 {
            return Ok(());
        }
        let Some(row) = buf.content.chunks(buf.area.width as usize).next_back() else {
            return Ok(());
        };
        let text = row.iter().map(|c| c.symbol()).collect::<String>();
        let mode = self.mode();
        let Some(mut rest) = text.strip_prefix(&mode) else {
            return Ok(());
        };
        let mut column = wrap::cells(&mode);
        let mut out = String::new();
        for link in &self.links {
            let Some(after) = rest
                .strip_prefix(" · ")
                .and_then(|s| s.strip_prefix(&link.label))
            else {
                break;
            };
            rest = after;
            column += 3;
            let Some(cell) = row.get(column) else { break };
            let style = match cell.fg {
                Color::Rgb(r, g, b) => format!("\x1b[4;38;2;{r};{g};{b}m"),
                Color::Indexed(i) => format!("\x1b[4;38;5;{i}m"),
                _ => String::new(),
            };
            out.push_str(&format!(
                "\x1b[{};{}H{style}\x1b]8;;{}\x1b\\{}\x1b]8;;\x1b\\\x1b[0m",
                buf.area.height,
                column + 1,
                link.url,
                link.label
            ));
            column += wrap::cells(&link.label);
        }
        if !out.is_empty() {
            terminal::write(&format!("\x1b7{out}\x1b8"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::action::{Outcome, ToolResult};
    use serde_json::{json, Value};

    const ISSUE: &str = r"https://example\.test/issue/(?<n>\d+)";

    fn entry(pattern: &str, url: &str, label: Value) -> Value {
        let mut entry = json!({"type": "regex", "pattern": pattern, "url": url});
        if !label.is_null() {
            entry["label"] = label;
        }
        entry
    }

    fn issues() -> Footer {
        Footer::from(
            "",
            &[entry(
                ISSUE,
                "https://example.test/issue/{n}",
                json!("Issue {n}"),
            )],
        )
    }

    fn reply(text: &str) -> Message {
        Message::Assistant(text.to_owned())
    }

    fn prompt(text: &str) -> Message {
        Message::User(text.to_owned())
    }

    fn labels(footer: &Footer) -> Vec<&str> {
        footer.links.iter().map(|l| l.label.as_str()).collect()
    }

    fn urls(footer: &Footer) -> Vec<&str> {
        footer.links.iter().map(|l| l.url.as_str()).collect()
    }

    /// chunk-7efwbsvy.js cuts a label with `Ft(label, 28)`: 27 cells and '…' (chunk-sgwgm3b0.js),
    /// after `Bun.stripANSI` and the control characters.
    #[test]
    fn a_long_label_ends_in_an_ellipsis_at_28_cells() {
        let mut footer = Footer::from(
            "",
            &[entry(
                r"see (?<t>\S+)",
                "https://example.test/{t}",
                json!("\u{1b}[31m{t}\u{1b}[0m"),
            )],
        );
        footer.scan(&[
            prompt("Go"),
            reply("see abcdefghijklmnopqrstuvwxyz0123 and see short"),
        ]);
        assert_eq!(labels(&footer), ["short", "abcdefghijklmnopqrstuvwxyz0…"]);
    }

    /// An empty label template is falsy in the scan: the whole match is the label.
    #[test]
    fn an_empty_label_template_shows_the_match() {
        let mut footer = Footer::from(
            "",
            &[entry(ISSUE, "https://example.test/issue/{n}", json!(""))],
        );
        footer.scan(&[prompt("Go"), reply("https://example.test/issue/4")]);
        assert_eq!(labels(&footer), ["https://example.test/issue/4"]);
    }

    /// An entry whose label is present but not a string is skipped (`Qve`).
    #[test]
    fn a_label_that_is_not_a_string_skips_the_entry() {
        for label in [json!(5), json!(null), json!(["x"])] {
            let mut bad = entry(ISSUE, "https://example.test/issue/{n}", Value::Null);
            bad["label"] = label;
            let mut footer = Footer::from("", &[bad]);
            footer.scan(&[prompt("Go"), reply("https://example.test/issue/4")]);
            assert!(labels(&footer).is_empty());
        }
    }

    /// The indicator is stripped of escapes and controls, trimmed and cut to 6 cells
    /// (`pjs` in chunk-bdpdg51v.js).
    #[test]
    fn the_indicator_is_cut_to_six_cells() {
        let footer = Footer::from(" \u{1b}[1mabcdefghij\u{1b}[0m ", &[]);
        assert_eq!(footer.mode(), format!("{} · ◆ abcde…", view::MANUAL_MODE));
        assert_eq!(
            Footer::from("1", &[]).mode(),
            format!("{} · ◆ 1", view::MANUAL_MODE)
        );
    }

    /// Placeholders are filled with `encodeURIComponent`, which keeps `!'()*~`.
    #[test]
    fn placeholders_are_encoded_as_uri_components() {
        let mut footer = Footer::from(
            "",
            &[entry(
                r"q=(?<q>[^|]+)\|",
                "https://example.test/search?q={q}",
                json!("Search"),
            )],
        );
        footer.scan(&[prompt("Go"), reply("q=a~b!c'(d)*e f+g/h|")]);
        assert_eq!(
            urls(&footer),
            ["https://example.test/search?q=a~b!c'(d)*e%20f%2Bg%2Fh"]
        );
    }

    /// The allowed schemes (`yJa` in chunk-hzjkm5a6.js) include editor and app links; others
    /// are skipped.
    #[test]
    fn editor_and_app_schemes_are_allowed() {
        let mut footer = Footer::from(
            "",
            &[
                entry(r"open (?<p>\w+)", "vscode://file/{p}", json!("Edit {p}")),
                entry(
                    r"open (?<p>\w+)",
                    "ftp://example.test/{p}",
                    json!("Ftp {p}"),
                ),
            ],
        );
        footer.scan(&[prompt("Go"), reply("open main")]);
        assert_eq!(urls(&footer), ["vscode://file/main"]);
        assert_eq!(labels(&footer), ["Edit main"]);
    }

    /// A match of a shown badge's URL moves that badge first (`Yve`).
    #[test]
    fn a_repeated_match_moves_its_badge_first() {
        let mut footer = issues();
        let mut history = vec![prompt("Go 1"), reply("https://example.test/issue/1")];
        footer.scan(&history);
        history.extend([
            prompt("Go 2"),
            reply("https://example.test/issue/2 and https://example.test/issue/1"),
        ]);
        footer.scan(&history);
        assert_eq!(labels(&footer), ["Issue 1", "Issue 2"]);
    }

    /// The matches of all entries are ordered by where they are in the text, newest first.
    #[test]
    fn matches_of_two_entries_follow_the_text() {
        let mut footer = Footer::from(
            "",
            &[
                entry(r"a-(?<n>\d)", "https://example.test/a/{n}", json!("A {n}")),
                entry(r"b-(?<n>\d)", "https://example.test/b/{n}", json!("B {n}")),
            ],
        );
        footer.scan(&[prompt("Go"), reply("b-1 then a-2")]);
        assert_eq!(labels(&footer), ["A 2", "B 1"]);
    }

    /// An interruption marker is not a real user message (`iko`): the reply before it is read.
    #[test]
    fn an_interruption_marker_is_not_a_prompt() {
        let mut footer = issues();
        footer.scan(&[
            prompt("Go"),
            Message::AssistantBlocks(vec![Content::Text("https://example.test/issue/3".into())]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult {
                tool_use_id: "toolu_1".into(),
                content: "https://example.test/issue/9".into(),
                image: None,
                outcome: Outcome::Ran(None),
            })]),
            Message::UserBlocks(vec![Content::Text(
                "[Request interrupted by user for tool use]".into(),
            )]),
        ]);
        assert_eq!(labels(&footer), ["Issue 9", "Issue 3"]);
    }
}
