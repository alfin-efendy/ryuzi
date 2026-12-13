//! The files that actually contributed instructions at Session start (ADR 0026).
//! The panel never walks the filesystem or adds a new source.
use std::path::Path;

use super::{view, wrap};
use crate::adapters::output::profile;
use crate::domain::context::Instruction;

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
                        view::shown_workspace(path, home.as_deref()).replace('\\', "/"),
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
                    label: format!("{title}{path}"),
                    path,
                    text: file.text,
                }
            })
            .collect();
        Self { files }
    }

    pub fn usage(&self, counts: crate::application::chat::Counts, all: bool) -> Vec<String> {
        let memory = counts.files.iter().copied().fold(0u64, u64::saturating_add);
        let mut rows = vec![
            if counts.estimated {
                "Context usage (local estimate)".into()
            } else {
                "Context usage".into()
            },
            format!("System prompt: {} tokens", counts.system),
            format!("Memory files: {memory} tokens"),
            format!("Tools: {} tokens", counts.tools),
            format!("Messages: {} tokens", counts.messages),
        ];
        if all {
            if !counts.deferred.is_empty() {
                rows.push("Deferred tools".into());
                rows.extend(
                    counts
                        .deferred
                        .iter()
                        .map(|(name, n)| format!("{name}: {n} tokens")),
                );
            }
            rows.push("Memory files · /memory".into());
            for (file, tokens) in self.files.iter().zip(counts.files) {
                rows.push(format!(
                    "{}: {tokens} tokens",
                    file.path.trim_start_matches("./")
                ));
            }
        } else {
            rows.push("/context all to expand".into());
        }
        rows
    }

    pub fn rows(&self, width: usize, focus: usize, reading: bool) -> Vec<String> {
        let mut rows = vec!["▔".repeat(width), "  Memory".into(), String::new()];
        if reading {
            rows.push(format!("  {}", self.files[focus].label));
            rows.extend(self.files[focus].text.lines().flat_map(|line| {
                wrap::hard(line, width.saturating_sub(2))
                    .into_iter()
                    .map(|line| format!("  {line}"))
            }));
            rows.push("  Esc to go back".into());
            return rows;
        }
        if self.files.is_empty() {
            rows.push("  No instruction files loaded.".into());
        }
        for (i, file) in self.files.iter().enumerate() {
            let pointer = if i == focus { "❯" } else { " " };
            rows.push(format!("  {pointer} {}", file.label));
        }
        rows.push(String::new());
        rows.push("  ↑/↓ to navigate · Enter to inspect · Esc to close".into());
        rows
    }
}
