//! The files that actually contributed instructions at Session start (ADR 0026).
//! The panel never walks the filesystem or adds a new source.
use std::cell::{Ref, RefCell};
use std::path::Path;

use super::{keys::Key, view, wrap};
use crate::adapters::output::{profile, safe_mode};
use crate::application::chat::Counts;
use crate::domain::context::Instruction;
use crate::domain::model::ModelRef;

#[derive(Default)]
pub(super) struct Memory {
    pub files: Vec<Source>,
}

pub(super) struct Source {
    pub text: String,
    path: String,
    label: String,
}

impl Memory {
    pub fn new(workspace: &Path, files: Vec<Instruction>) -> Self {
        let home = profile::home_dir();
        let user = profile::data_dir().map(|dir| dir.join("AGENTS.md"));
        let project = workspace.join("AGENTS.md");
        let files = files
            .into_iter()
            .map(|file| {
                let path = &file.path;
                let (path, title) = if Some(path) == user.as_ref() {
                    (
                        view::shown_workspace(path, home.as_deref()),
                        "User instructions      Saved in ",
                    )
                } else if *path == project {
                    ("./AGENTS.md".to_owned(), "Project instructions   Saved in ")
                } else if let Ok(relative) = path.strip_prefix(workspace) {
                    (relative.display().to_string(), "")
                } else {
                    (view::shown_workspace(path, home.as_deref()), "")
                };
                Source {
                    label: if Some(&file.path) == user.as_ref() {
                        format!("{title}{}", path.replace('\\', "/"))
                    } else {
                        format!("{title}{path}")
                    },
                    path,
                    text: file.text,
                }
            })
            .collect();
        Self { files }
    }

    pub fn usage(
        &self,
        counts: Counts,
        all: bool,
        model: Option<&ModelRef>,
        skills: usize,
    ) -> Vec<String> {
        let memory = counts.files.iter().copied().fold(0u64, u64::saturating_add);
        let categories = [
            ("System prompt", counts.system),
            ("Memory files", memory),
            ("Tools", counts.tools),
            ("Messages", counts.messages),
        ];
        let total = categories
            .iter()
            .fold(0u64, |sum, (_, n)| sum.saturating_add(*n));
        let mut rows = vec![if counts.estimated {
            "Context usage (local estimate)".into()
        } else {
            "Context usage".into()
        }];
        let id = model.map_or("No model selected", |m| m.id.as_str());
        // This is the measured display scale, not a limit enforced by the Provider.
        // No automatic compaction budget is reserved (ADR 0055).
        if model.is_some_and(|m| m.provider == "anthropic" && id == "claude-opus-5-5") {
            let mut labels = vec![
                "Opus 5.5".into(),
                id.into(),
                format!("{}/400k tokens ({})", number(total), share(total)),
                String::new(),
                "Estimated tokens by category".into(),
            ];
            let mut used = 0;
            for (name, n) in categories {
                if n > 0 {
                    used += n.div_ceil(WINDOW / 100);
                    labels.push(format!("⛁ {name}: {} ({})", number(n), share(n)));
                }
            }
            let free = WINDOW.saturating_sub(total);
            labels.push(format!("⛶ Free space: {} ({})", number(free), share(free)));
            for i in 0..10 {
                let grid = (0..10)
                    .map(|j| if i * 10 + j < used { "⛀" } else { "⛶" })
                    .collect::<Vec<_>>()
                    .join(" ");
                rows.push(match labels.get(i as usize).filter(|s| !s.is_empty()) {
                    Some(label) => format!("{grid}   {label}"),
                    None => grid,
                });
            }
            rows.push(String::new());
            rows.push("Reference window: 400k tokens".into());
        } else {
            rows.push(id.into());
            if let Some(window) = counts.limits.context_window {
                rows.push(format!("{total}/{window} tokens"));
                rows.push(format!(
                    "Free space: {} tokens",
                    window.saturating_sub(total)
                ));
            } else {
                rows.push(format!("{total} tokens"));
            }
            if let Some(output) = counts.limits.max_output_tokens {
                rows.push(format!("Maximum output: {output} tokens"));
            }
            rows.push("Estimated tokens by category".into());
            rows.extend(categories.map(|(name, n)| format!("⛁ {name}: {n} tokens")));
        }
        rows.push(String::new());
        if all {
            rows.push("Memory files · /memory".into());
            for (i, (file, tokens)) in self.files.iter().zip(counts.files).enumerate() {
                let branch = if i + 1 == self.files.len() {
                    "└"
                } else {
                    "├"
                };
                rows.push(format!(
                    "{branch} {}: {tokens} tokens",
                    file.path.trim_start_matches("./")
                ));
            }
        }
        let n = self.files.len();
        rows.push(format!(
            "{n} memory file{} · {skills} skill{}",
            if n == 1 { "" } else { "s" },
            if skills == 1 { "" } else { "s" }
        ));
        if !all {
            rows.push("/context all to expand".into());
        }
        rows
    }
}

const WINDOW: u64 = 400_000;

fn number(n: u64) -> String {
    if n < 1000 {
        return n.to_string();
    }
    let k = format!("{:.1}", n as f64 / 1000.0);
    format!("{}k", k.trim_end_matches(".0"))
}

fn share(n: u64) -> String {
    let pct = n as f64 * 100.0 / WINDOW as f64;
    match pct {
        0.0 => "0%".into(),
        p if p < 0.1 => "<0.1%".into(),
        p if p < 1.0 => format!("{p:.1}%"),
        p => format!("{p:.0}%"),
    }
}

/// The selector and its read-only viewer share the same launch-time sources.
#[derive(Default)]
pub(super) struct Browser {
    focus: usize,
    offset: Option<usize>,
    // Only the selected file is wrapped. Keep it between draws until selection or width changes.
    layout: RefCell<(usize, Vec<String>)>,
}

impl Browser {
    pub(super) fn on_list(&self) -> bool {
        self.offset.is_none()
    }

    fn lines(&self, file: &Source, width: usize) -> Ref<'_, [String]> {
        let width = width.saturating_sub(2).max(1);
        if self.layout.borrow().0 != width {
            let lines = file
                .text
                .lines()
                .flat_map(|s| wrap::hard(s, width))
                .collect();
            self.layout.replace((width, lines));
        }
        Ref::map(self.layout.borrow(), |(_, lines)| lines.as_slice())
    }

    /// True when the entire panel should close.
    pub fn key(&mut self, key: Key, files: &[Source], (width, height): (usize, usize)) -> bool {
        let page = height.saturating_sub(5).max(1);
        if let Some(offset) = self.offset {
            if key == Key::Esc {
                self.offset = None;
                self.layout.take();
                return false;
            }
            let last = self
                .lines(&files[self.focus], width)
                .len()
                .saturating_sub(page);
            self.offset = Some(moved(key, offset.min(last), page, last));
        } else {
            let last = files.len().saturating_sub(1);
            self.focus = moved(key, self.focus, page, last);
            match key {
                Key::Enter if !files.is_empty() => self.offset = Some(0),
                Key::Esc => return true,
                _ => {}
            }
        }
        key == Key::CtrlC
    }

    pub fn rows(&self, files: &[Source], width: usize, height: usize) -> Vec<String> {
        let mut rows = vec!["▔".repeat(width), "  Memory".into(), String::new()];
        let page = height.saturating_sub(5).max(1);
        if let Some(offset) = self.offset {
            let file = &files[self.focus];
            rows.push(format!("  {}", file.label));
            let lines = self.lines(file, width);
            let start = offset.min(lines.len().saturating_sub(page));
            rows.extend(
                lines
                    .iter()
                    .skip(start)
                    .take(page)
                    .map(|s| format!("  {s}")),
            );
            rows.push("  ↑/↓ to scroll · PgUp/PgDn · Home/End · Esc to go back".into());
        } else {
            if let Some(by) = safe_mode::by() {
                rows.extend(safe_mode_rows(by).map(|row| view::cut(&row, width)));
                rows.push(String::new());
            }
            if files.is_empty() {
                rows.push("  No instruction files loaded.".into());
            }
            let start = (self.focus + 1).saturating_sub(page);
            for (i, file) in files.iter().enumerate().skip(start).take(page) {
                let pointer = if i == self.focus { "❯" } else { " " };
                rows.push(format!("  {pointer} {}", file.label));
            }
            rows.push(String::new());
            rows.push("  ↑/↓ to navigate · Enter to select · Esc to close".into());
        }
        if rows.len() > height {
            rows.drain(..rows.len() - height);
        }
        rows
    }
}

/// Why no file is loaded in safe mode (fixtures/settings/safe-mode-120x40.json, memory).
fn safe_mode_rows(by: safe_mode::By) -> [String; 2] {
    [
        "  ℹ Safe mode: AGENTS.md files aren't loaded into this session.".into(),
        format!(
            "    You can still edit them. Changes take effect after you {}.",
            by.way_out()
        ),
    ]
}

/// Where `key` moves the first row shown from `at`, of a text that ends in sight from row `last`
/// on in a view of `page` rows.
pub(super) fn moved(key: Key, at: usize, page: usize, last: usize) -> usize {
    match key {
        Key::Home => 0,
        Key::End => last,
        Key::WheelUp => at.saturating_sub(3),
        Key::WheelDown => (at + 3).min(last),
        Key::PageUp => at.saturating_sub(page),
        Key::PageDown => at.saturating_add(page).min(last),
        Key::Up => at.saturating_sub(1),
        Key::Down => (at + 1).min(last),
        _ => at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_viewport_tracks_the_selected_source_and_wraps_again_on_resize() {
        let files = (0..50)
            .map(|i| Source {
                text: format!("{i} {}\nEnd of {i}", "word ".repeat(64)),
                path: format!("{i}.md"),
                label: format!("File {i}"),
            })
            .collect::<Vec<_>>();
        let mut panel = Browser::default();
        panel.key(Key::End, &files, (40, 10));
        let rows = panel.rows(&files, 40, 10);
        assert_eq!(rows.len(), 10);
        assert_eq!(rows[7], "  ❯ File 49");
        panel.key(Key::Enter, &files, (40, 10));
        panel.key(Key::End, &files, (40, 10));
        assert_eq!(panel.rows(&files, 40, 10)[8], "  End of 49");
        let large = panel.rows(&files, 120, 40);
        assert!(large.iter().any(|s| s == "  End of 49"));
        panel.key(Key::Home, &files, (120, 40));
        assert!(panel.rows(&files, 80, 24)[4].starts_with("  49 word"));
        assert!(!panel.key(Key::Esc, &files, (80, 24)));
        assert!(panel
            .rows(&files, 80, 24)
            .iter()
            .any(|s| s == "  ❯ File 49"));
        assert!(panel.key(Key::Esc, &files, (80, 24)));
    }

    #[test]
    fn catalog_window_and_output_are_separate_in_context_usage() {
        let rows = Memory::default().usage(
            Counts {
                limits: crate::domain::turn::ModelLimits {
                    context_window: Some(64000),
                    max_output_tokens: Some(2048),
                },
                estimated: true,
                system: 21,
                tools: 3,
                messages: 7,
                files: Vec::new(),
            },
            false,
            Some(&ModelRef {
                provider: "openai".into(),
                id: "shared".into(),
            }),
            0,
        );
        assert_eq!(rows[2], "31/64000 tokens");
        assert_eq!(rows[3], "Free space: 63969 tokens");
        assert_eq!(rows[4], "Maximum output: 2048 tokens");
    }

    #[test]
    fn unknown_windows_do_not_claim_free_space_or_an_automatic_budget() {
        let rows = Memory::default().usage(
            Counts {
                limits: Default::default(),
                estimated: true,
                system: 21,
                tools: 3,
                messages: 7,
                files: Vec::new(),
            },
            false,
            None,
            0,
        );
        assert_eq!(rows[0], "Context usage (local estimate)");
        assert_eq!(rows[2], "31 tokens");
        assert!(!rows.join("\n").contains("400k"));
    }
}
