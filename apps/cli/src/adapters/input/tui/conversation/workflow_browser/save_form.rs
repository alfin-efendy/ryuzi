//! The form that s opens in the /workflows panel: the name a run's script is saved under and the
//! folder it goes to (fixtures/background/workflow-panel-actions-120x40.json, the save cases).

use super::super::super::draft::Draft;
use super::super::key_handling::home_shown;
use super::*;
use crate::adapters::output::workflows;
use crate::application::workflow::scripts::{slug, Scope};

/// What a key in the form asks of the panel.
pub(super) enum Step {
    Stay,
    Back,
    Save(Saving),
}

pub(super) struct SaveForm {
    script: String,
    name: Draft,
    scope: Scope,
    /// Why Enter did not save, until the name or the scope changes.
    unsaved: Option<Unsaved>,
}

impl SaveForm {
    pub(super) fn new(run: &Seen) -> SaveForm {
        SaveForm {
            script: run.script.to_string(),
            name: run.name.as_str().into(),
            scope: Scope::Project,
            unsaved: None,
        }
    }

    pub(super) fn paste(&mut self, text: &str) {
        self.name.insert(&text.replace(['\r', '\n'], ""));
        self.unsaved = None;
    }

    pub(super) fn unsaved(&mut self, why: Unsaved) {
        self.unsaved = Some(why);
    }

    pub(super) fn key(&mut self, key: Key) -> Step {
        match key {
            Key::Esc | Key::CtrlC => return Step::Back,
            Key::Enter => {
                let name = self.name.text();
                let name = name.trim();
                if name.is_empty() {
                    return Step::Stay;
                }
                return Step::Save(Saving {
                    name: name.to_owned(),
                    scope: self.scope,
                    script: self.script.clone(),
                    overwrite: matches!(self.unsaved, Some(Unsaved::Exists(_))),
                });
            }
            Key::Tab | Key::BackTab => {
                self.scope = match self.scope {
                    Scope::Project => Scope::User,
                    Scope::User => Scope::Project,
                }
            }
            Key::Char(c) => self.name.insert(c.encode_utf8(&mut [0; 4])),
            Key::Backspace => self.name.backspace(),
            Key::Delete => self.name.delete(),
            // The cursor alone changes no name.
            Key::Left => return self.moved(Draft::left),
            Key::Right => return self.moved(Draft::right),
            Key::Home => return self.moved(|name| name.home(usize::MAX / 2)),
            Key::End => return self.moved(|name| name.end(usize::MAX / 2)),
            _ => return Step::Stay,
        }
        self.unsaved = None;
        Step::Stay
    }

    fn moved(&mut self, to: impl FnOnce(&mut Draft)) -> Step {
        to(&mut self.name);
        Step::Stay
    }

    /// The form's rows, and the cell of the name's cursor.
    pub(super) fn rows(&self, width: usize) -> (Vec<String>, (usize, usize)) {
        let file = format!("{}.js", slug(&self.name.text()));
        let place = match self.scope {
            Scope::Project => format!("Project scope · .ryuzi/workflows/{file}"),
            Scope::User => {
                let folder = workflows::user_folder().unwrap_or_default();
                format!("User scope · {}", home_shown(&folder.join(file)))
            }
        };
        let mut rows = vec![
            "▔".repeat(width),
            "  Save dynamic workflow".into(),
            view::cut(&format!("  {place}"), width.saturating_sub(2)),
            String::new(),
            "  Workflow name".into(),
        ];
        let lines = self.name.rows(width.saturating_sub(6).max(1));
        let (row, column) = self.name.drawn_position(&lines);
        let cursor = (rows.len() + row, 4 + column);
        for (at, line) in lines.into_iter().enumerate() {
            let pointer = if at == 0 { ">" } else { " " };
            rows.push(format!("  {pointer} {}", self.name.row_text(line)));
        }
        let why = match &self.unsaved {
            None => None,
            Some(Unsaved::Exists(path)) => Some((
                glyphs().warning,
                format!(
                    "{} already exists. Press Enter again to overwrite, or change the name.",
                    path.display()
                ),
            )),
            Some(Unsaved::Failed(why)) => Some((glyphs().cross, one_line(why))),
        };
        if let Some((mark, why)) = why {
            for (at, row) in wrap::words(&why, width.saturating_sub(6))
                .iter()
                .enumerate()
            {
                let mark = if at == 0 { mark } else { " " };
                rows.push(format!("  {mark} {row}"));
            }
        }
        rows.push(String::new());
        let enter = match self.unsaved {
            Some(Unsaved::Exists(_)) => "overwrite",
            _ => "save",
        };
        rows.push(format!(
            "  Tab to switch scope · Enter to {enter} · Esc to cancel"
        ));
        (rows, cursor)
    }
}
