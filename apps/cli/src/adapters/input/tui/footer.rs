//! Trusted footer links. A badge is a terminal hyperlink, never a keyboard selection.
use std::io;
use std::sync::LazyLock;

use ratatui::{buffer::Buffer, style::Color};
use regex::{Captures, Regex};
use url::Url;

use super::{terminal, view, wrap};
use crate::adapters::{input::debug, output::settings};
use crate::domain::{action::Content, session::Message};

#[derive(Default)]
pub(super) struct Footer {
    indicator: String,
    rules: Vec<Rule>,
    links: Vec<Link>,
}

struct Rule {
    pattern: Regex,
    template: String,
    origin: url::Origin,
    label: Option<String>,
}

struct Link {
    url: String,
    label: String,
}

fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(28)
        .collect()
}

fn fill(template: &str, captures: &Captures<'_>, encode: bool) -> String {
    static FIELD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{([^{}]+)\}").unwrap());
    FIELD
        .replace_all(template, |field: &Captures<'_>| {
            let value = captures.name(&field[1]).map_or("", |m| m.as_str());
            if encode {
                form_urlencoded::byte_serialize(value.as_bytes())
                    .collect::<String>()
                    .replace('+', "%20")
            } else {
                value.to_owned()
            }
        })
        .into_owned()
}

impl Rule {
    fn parse(entry: &serde_json::Value) -> Option<Self> {
        if entry["type"] != "regex" {
            return None;
        }
        let template = entry["url"].as_str()?;
        let url = Url::parse(template).ok()?;
        if !matches!(url.scheme(), "https" | "http") || !url.has_host() {
            return None;
        }
        let pattern = Regex::new(entry["pattern"].as_str()?)
            .map_err(|_| {
                debug::log(
                    debug::Level::Warn,
                    "Ignoring invalid footerLinksRegexes pattern",
                );
            })
            .ok()?;
        Some(Self {
            pattern,
            template: template.to_owned(),
            origin: url.origin(),
            label: entry["label"].as_str().map(str::to_owned),
        })
    }

    fn link(&self, captures: &Captures<'_>) -> Option<Link> {
        let url = fill(&self.template, captures, true);
        // Check before parsing, since URL normalization removes dot segments.
        let path = url.split(['?', '#']).next()?;
        if url.len() > 2048
            || url.chars().any(char::is_control)
            || path.split(['/', '\\']).any(|s| {
                matches!(
                    s.to_ascii_lowercase().replace("%2e", ".").as_str(),
                    "." | ".."
                )
            })
            || Url::parse(&url).ok()?.origin() != self.origin
        {
            return None;
        }
        let label = match &self.label {
            Some(template) => clean(&fill(template, captures, false)),
            None => clean(&captures[0]),
        };
        (!label.is_empty()).then_some(Link { url, label })
    }
}

impl Footer {
    pub fn load() -> Self {
        Self {
            indicator: clean(&std::env::var("RYUZI_FOOTER_INDICATOR").unwrap_or_default()),
            rules: settings::footer_links()
                .iter()
                .filter_map(Rule::parse)
                .collect(),
            links: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.links.clear();
    }

    pub fn has_links(&self) -> bool {
        !self.links.is_empty()
    }

    pub fn scan(&mut self, history: &[Message]) {
        if self.rules.is_empty() {
            return;
        }
        let start = history
            .iter()
            .rposition(|m| match m {
                Message::User(_) | Message::ExpandedPrompt { .. } => true,
                Message::UserBlocks(blocks) => {
                    !blocks.iter().any(|b| matches!(b, Content::ToolResult(_)))
                }
                _ => false,
            })
            .map_or(0, |i| i + 1);
        for message in &history[start..] {
            match message {
                Message::Assistant(text) => self.scan_text(text),
                Message::AssistantBlocks(blocks) | Message::UserBlocks(blocks) => {
                    for block in blocks {
                        match (message, block) {
                            (Message::AssistantBlocks(_), Content::Text(text)) => {
                                self.scan_text(text)
                            }
                            (Message::UserBlocks(_), Content::ToolResult(result)) => {
                                self.scan_text(&result.content)
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn scan_text(&mut self, text: &str) {
        for rule in &self.rules {
            for captures in rule.pattern.captures_iter(text) {
                if let Some(link) = rule.link(&captures) {
                    if !self.links.iter().any(|old| old.url == link.url) {
                        self.links.insert(0, link);
                        self.links.truncate(5);
                    }
                }
            }
        }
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
