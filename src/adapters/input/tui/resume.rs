//! Session picker (fixtures/sessions/resume-picker-and-continue-120x40.json).
//! Listing and previewing take no writer lock. Only the caller opens the chosen Session.

use super::{backend, conversation, process, profile, settings, terminal, view, wrap};
use super::{
    Chat, Console, Entry, Event, Input, Key, Line, ModelSources, Models, Paragraph, Terminal,
};
use crate::adapters::output::journal::Projects;
use crate::application::chat::Billing;
use crate::application::session::{Choice, Saved, Store};
use crate::domain::action::Content;
use crate::domain::journal::{Record, Reopened};
use crate::domain::session::Message;
use std::io;
use std::path::Path;
use std::time::Instant;

pub(super) fn pick(
    console: &mut Console,
    workspace: &Path,
    models: &Models,
    chat: &Chat,
    store: Option<&Projects>,
) -> io::Result<Option<Saved>> {
    let mut pages = store.into_iter().flat_map(Projects::picker_pages);
    let mut items = pages.next().unwrap_or_default();
    let project = workspace.file_name().unwrap_or_default().to_string_lossy();
    let shown = view::shown_workspace(workspace, profile::home_dir().as_deref());
    let sources = ModelSources {
        option: models.option.clone(),
        environment: models.environment.clone(),
        settings: settings::model_settings(workspace),
    };
    let mut focus = 0;
    let mut search = false;
    let mut preview: Option<Reopened> = None;
    let mut scroll: usize = 0;
    let mut exits = [None, None];
    let mut pending = None;
    console.enter_alternate()?;
    terminal::write(&format!("\x1b]0;{} · resume\x07", view::COMMAND))?;
    let mut terminal = Terminal::new(backend())?;
    let selected = loop {
        terminal.draw(|frame| {
            let area = frame.area();
            let width = usize::from(area.width);
            let mut rows = if let Some(ref saved) = preview {
                let model = preview_model(chat, &sources, saved);
                let header =
                    view::classic_header(width, &shown, None, model.as_deref(), None, None);
                preview_rows(
                    header,
                    saved,
                    &items[focus],
                    width,
                    area.height.into(),
                    &mut scroll,
                )
            } else {
                list_rows(&items, focus, search, &project, width, area.height.into())
            };
            if let Some((_, hint)) = pending {
                if let Some(last) = rows.last_mut() {
                    *last = format!("  Press {hint} again to exit");
                }
            }
            let lines: Vec<Line> = rows.into_iter().map(Line::raw).collect();
            frame.render_widget(Paragraph::new(lines), area);
        })?;
        let event = console.next(pending.map(|(until, _)| until))?;
        let now = Instant::now();
        if pending.is_some_and(|(until, _)| now >= until) {
            pending = None;
        }
        let Some(Event::Input(Input::Key(key))) = event else {
            continue;
        };
        // E0o delegates Ctrl+C/D to independent double presses (Ke, wJn, Yle).
        match key {
            Key::CtrlC | Key::CtrlD => {
                let index = usize::from(key == Key::CtrlD);
                if exits[index].is_some_and(|until| now <= until) {
                    break None;
                }
                let until = now + super::EXIT_WINDOW;
                exits[index] = Some(until);
                pending = Some((until, ["Ctrl-C", "Ctrl-D"][index]));
            }
            Key::Esc if preview.is_some() => preview = None,
            Key::Esc if search => search = false,
            Key::Esc => break None,
            Key::Down if search => search = false,
            _ if search => {}
            Key::Up | Key::Down | Key::Enter if items.is_empty() => search = true,
            Key::Enter => break Some(items[focus].saved.clone()),
            Key::Up if preview.is_some() => scroll = scroll.saturating_sub(1),
            Key::Down if preview.is_some() => scroll += 1,
            _ if preview.is_some() => {}
            Key::Up if focus == 0 => search = true,
            Key::Up => focus -= 1,
            Key::Down => {
                if focus + 1 == items.len() {
                    items.extend(pages.next().unwrap_or_default());
                }
                focus = (focus + 1) % items.len();
            }
            Key::Char(' ') if let Some(item) = items.get(focus) => {
                preview = store.map(|s| s.read(&item.saved));
                scroll = 0;
            }
            _ => {}
        }
    };
    drop(terminal);
    console.leave_alternate()?;
    Ok(selected)
}

fn list_rows(
    items: &[Choice],
    focus: usize,
    search: bool,
    project: &str,
    width: usize,
    height: usize,
) -> Vec<String> {
    let mut rows = vec![
        String::new(),
        "─".repeat(width),
        "  Resume session".into(),
        String::new(),
        "  ⌕ type to search".into(),
    ];
    if !search {
        rows.push(format!("    {project}"));
    }
    rows.push(String::new());
    let shortcuts = "ctrl+a to show all projects · ctrl+b to only show current branch";
    let hint = if search {
        "↓ to navigate · Esc to go back".to_owned()
    } else if items.is_empty() {
        format!("{shortcuts} · Esc to close")
    } else {
        format!(
            "Space to preview · Enter to resume · {shortcuts} · ctrl+r to rename · Esc to close"
        )
    };
    let footer = wrap::words(&hint, width.saturating_sub(4));
    if items.is_empty() && !search {
        rows.extend(["  No sessions in this project yet".into(), String::new()]);
    }
    let visible = (height.saturating_sub(rows.len() + footer.len()) / 3).max(1);
    let first = (focus + 1).saturating_sub(visible);
    for (i, item) in items.iter().enumerate().skip(first).take(visible) {
        let marker = if i == focus { '❯' } else { ' ' };
        let name = item.name.split_whitespace().collect::<Vec<_>>().join(" ");
        rows.push(format!(
            "  {marker} {}",
            view::cut(&name, width.saturating_sub(4))
        ));
        rows.push(format!(
            "    {} · HEAD · {}",
            age(item, false),
            size(item.saved.bytes)
        ));
        rows.push(String::new());
    }
    rows.extend(footer.into_iter().map(|line| format!("  {line}")));
    rows
}

fn model_id(name: &str) -> &str {
    name.split_once("::").map_or(name, |(_, id)| id)
}

fn preview_model(chat: &Chat, sources: &ModelSources, saved: &Reopened) -> Option<String> {
    let name = saved
        .route
        .clone()
        .or_else(|| sources.pick().map(|(name, _)| name))?;
    let billing = view::billing(match name.split_once("::") {
        Some((provider, _)) => chat.provider_billing(provider),
        None => chat.resolve(&name).map_or(Billing::ApiUsage, |model| {
            chat.provider_billing(&model.provider)
        }),
    });
    Some(view::model_label(model_id(&name), billing))
}

// Gn shows the saved count from Gdt (vAr and CAr), before rendering content blocks.
fn counted(record: &Record) -> bool {
    let message = match record {
        Record::Prompt { message, .. } | Record::Message(message) => message,
        Record::NoResponse => return true,
        _ => return false,
    };
    match message {
        Message::User(text) | Message::Assistant(text) => !text.trim().is_empty(),
        Message::ExpandedPrompt { .. } => true,
        Message::UserBlocks(blocks) => blocks.iter().any(|b| matches!(b, Content::Text(_))),
        Message::AssistantBlocks(blocks) => blocks
            .iter()
            .any(|b| matches!(b, Content::Text(text) if !text.trim().is_empty())),
        Message::Summary(_) | Message::Attached(_) | Message::System(_) => false,
    }
}

fn preview_rows(
    mut rows: Vec<String>,
    saved: &Reopened,
    item: &Choice,
    width: usize,
    height: usize,
    scroll: &mut usize,
) -> Vec<String> {
    let count = saved
        .records
        .iter()
        .filter(|record| counted(record))
        .count();
    for turn in saved
        .records
        .split_inclusive(|r| matches!(r, Record::TurnEnded { .. }))
    {
        let model = turn.iter().find_map(|r| match r {
            Record::Prompt { model, .. } => Some(model_id(model)),
            _ => None,
        });
        for entry in conversation::preview(turn) {
            if matches!(entry, Entry::Summary(_) | Entry::ToolError(_)) {
                continue;
            }
            if rows.last().is_some_and(|line| !line.is_empty()) {
                rows.push(String::new());
            }
            if let (Entry::Reply(_), Some(Record::TurnEnded { clock, .. }), Some(id)) =
                (&entry, turn.last(), model)
            {
                let label = format!("{clock:0>8} {id}");
                let padding = width.saturating_sub(1 + wrap::cells(&label));
                rows.push(format!("{}{label}", " ".repeat(padding)));
            }
            rows.extend(entry.rows(width));
        }
    }
    let room = height.saturating_sub(3);
    *scroll = (*scroll).min(rows.len().saturating_sub(room));
    rows.drain(..*scroll);
    rows.truncate(room);
    let noun = if count == 1 { "message" } else { "messages" };
    rows.extend([
        "─".repeat(width),
        format!("  {} · {count} {noun} · HEAD", age(item, true)),
        "  ↑/↓ to scroll · Enter to resume · Esc to go back".into(),
    ]);
    rows
}

// chunk-k1v8mcjf.js, iye and Ik: whole units, compact in the preview.
fn age(item: &Choice, compact: bool) -> String {
    let seconds = process::now_ms().saturating_sub(item.saved.modified_ms) / 1000;
    let units = [
        (31536000, "year", "y"),
        (2592000, "month", "mo"),
        (604800, "week", "w"),
        (86400, "day", "d"),
        (3600, "hour", "h"),
        (60, "minute", "m"),
    ];
    let (unit, long, short) = units
        .into_iter()
        .find(|(unit, _, _)| seconds >= *unit)
        .unwrap_or((1, "second", "s"));
    let n = seconds / unit;
    if compact {
        format!("{n}{short} ago")
    } else if n == 0 {
        "now".into()
    } else {
        format!("{n} {long}{} ago", if n == 1 { "" } else { "s" })
    }
}

fn size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} bytes");
    }
    let mut value = bytes as f64;
    for unit in ["KB", "MB", "GB"] {
        value /= 1024.0;
        let rounded = (value * 10.0).round() / 10.0;
        if rounded < 1024.0 || unit == "GB" {
            return format!("{rounded}{unit}");
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::credentials::Memory;
    use crate::adapters::output::recording::Recording;
    use crate::application::chat::Credential;
    use crate::domain::journal::reopen;

    fn saved() -> Reopened {
        reopen(vec![
            Record::Prompt {
                message: Message::User("Question".into()),
                model: "anthropic::example".into(),
            },
            Record::Message(Message::AssistantBlocks(vec![
                Content::Text("Part one".into()),
                Content::Text("Part two".into()),
            ])),
        ])
    }

    #[test]
    fn picker_preview_bills_the_saved_route_without_selecting_it() {
        let plan = Credential::oauth(
            serde_json::json!({"plan_provider":"anthropic","access_token":"dummy"}),
            Some("plan".into()),
        )
        .unwrap();
        let store = Memory::default().with("anthropic", plan);
        let provider = Recording::new("anthropic", "Anthropic", &["example"], None);
        let mut chat = Chat::new(vec![provider.shared()], Box::new(store));
        chat.login("anthropic").unwrap();
        let sources = ModelSources {
            option: None,
            environment: None,
            settings: [None, None, None],
        };
        assert_eq!(
            preview_model(&chat, &sources, &saved()).as_deref(),
            Some("example · Claude subscription")
        );
        assert!(chat.active().is_none());
    }

    #[test]
    fn picker_preview_counts_one_saved_reply_with_two_blocks() {
        let item = Choice {
            name: "Question".into(),
            saved: Saved {
                id: "one".into(),
                location: "one.jsonl".into(),
                modified_ms: 0,
                bytes: 0,
            },
        };
        let rows = preview_rows(Vec::new(), &saved(), &item, 120, 40, &mut 0);
        assert!(rows[rows.len() - 2].ends_with(" · 2 messages · HEAD"));
    }
}
