//! Session picker (fixtures/sessions/resume-picker-and-continue-120x40.json).
//! Listing and previewing take no writer lock. Only the caller opens the chosen Session.

use super::draft::Draft;
use super::{backend, conversation, process, profile, settings, terminal, view, wrap};
use super::{
    Chat, Console, Entry, Event, Input, Key, Line, ModelSources, Models, Paragraph, Terminal,
};
use crate::adapters::output::journal::Projects;
use crate::application::chat::Billing;
use crate::application::session::{self, Choice, Saved};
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
    let sources = ModelSources {
        option: models.option.clone(),
        environment: models.environment.clone(),
        settings: settings::model_settings(workspace),
    };
    console.enter_alternate()?;
    terminal::write(&format!("\x1b]0;{} · resume\x07", view::COMMAND))?;
    let mut terminal = Terminal::new(backend())?;
    let selected = choose(
        console,
        &super::Boot::default(),
        workspace,
        store,
        None,
        |saved| preview_model(chat, Some(&sources), saved),
        |rows, _| {
            terminal.draw(|frame| {
                let lines: Vec<Line> = rows.into_iter().map(Line::raw).collect();
                frame.render_widget(Paragraph::new(lines), frame.area());
            })?;
            Ok(())
        },
    )?;
    drop(terminal);
    console.leave_alternate()?;
    Ok(selected)
}

pub(super) fn draw(
    shell: &super::Shell,
    drawing: &mut super::Drawing,
    rows: Vec<String>,
    cursor: Option<(usize, usize)>,
) -> io::Result<()> {
    let (Some(cursor), super::Screen::Fullscreen(terminal)) = (cursor, &mut drawing.screen) else {
        return shell.resume_panel(drawing, rows);
    };
    terminal.draw(|area| {
        let rect = area.area();
        let (_, mut frame) = shell.frame(drawing.message, rect.width.into(), rect.height.into());
        frame.panel = Some(rows);
        frame.panel_cursor = Some(cursor);
        area.render_widget(&frame, rect);
    })?;
    Ok(())
}

pub(super) fn choose(
    console: &mut Console,
    boot: &super::Boot,
    workspace: &Path,
    store: Option<&Projects>,
    current: Option<&str>,
    model: impl Fn(&Reopened) -> Option<String>,
    mut draw: impl FnMut(Vec<String>, Option<(usize, usize)>) -> io::Result<()>,
) -> io::Result<Option<Saved>> {
    let pages = store.into_iter().flat_map(Projects::picker_pages);
    let mut pages = session::picker_pages(pages, current);
    let mut loaded = pages.next().unwrap_or_default();
    let project = workspace.file_name().unwrap_or_default().to_string_lossy();
    let shown = view::shown_workspace(workspace, profile::home_dir().as_deref());
    let mut focus = 0;
    let mut search = Search::default();
    let mut preview = None;
    let mut scroll: usize = 0;
    let mut exits = [None, None];
    let mut pending = None;
    let mut first = true;
    loop {
        let query = search.draft.text().to_lowercase();
        if !query.is_empty() {
            loaded.extend(pages.by_ref().flatten());
        }
        let items: Vec<_> = loaded
            .iter()
            .filter(|item| {
                query.is_empty()
                    || item.name.to_lowercase().contains(&query)
                    || "head".contains(&query)
            })
            .collect();
        let (width, height) = super::size()?;
        let mut rows = if let Some((saved, model)) = &preview {
            let header =
                view::classic_header(width, &shown, None, Option::as_deref(model), None, None);
            preview_rows(header, saved, items[focus], width, height, &mut scroll)
        } else {
            list_rows(
                &items,
                focus,
                &search,
                &project,
                width,
                height,
                current.is_some(),
            )
        };
        if let Some((_, hint)) = pending {
            if let Some(last) = rows.last_mut() {
                let action = if current.is_some() { "close" } else { "exit" };
                *last = format!("  Press {hint} again to {action}");
            }
        }
        let cursor = search.editing.then(|| {
            let before: String = search.draft.chars()[..search.draft.cursor()]
                .iter()
                .collect();
            (4, 4 + wrap::cells(&before))
        });
        draw(rows, cursor)?;
        if first {
            console.first_frame()?;
            first = false;
        }
        let event = boot.next(console, pending.map(|(until, _)| until))?;
        let now = Instant::now();
        if pending.is_some_and(|(until, _)| now >= until) {
            pending = None;
        }
        let Some(Event::Input(input)) = event else {
            continue;
        };
        let key = match input {
            Input::Key(key) => key,
            Input::Paste(text) => {
                let line = text.split(['\r', '\n']).next().unwrap_or_default();
                if search.editing {
                    search.draft.insert(line);
                    focus = 0;
                } else if preview.is_none() && !items.is_empty() && !line.trim().is_empty() {
                    search.draft.set(line.trim(), true);
                    search.editing = true;
                    focus = 0;
                }
                continue;
            }
        };
        // E0o delegates Ctrl+C/D to independent double presses (Ke, wJn, Yle).
        match key {
            Key::CtrlC | Key::CtrlD => {
                let index = usize::from(key == Key::CtrlD);
                if exits[index].is_some_and(|until| now <= until) {
                    return Ok(None);
                }
                let until = now + super::EXIT_WINDOW;
                exits[index] = Some(until);
                pending = Some((until, ["Ctrl-C", "Ctrl-D"][index]));
            }
            Key::Esc if preview.is_some() => preview = None,
            _ if search.editing => {
                search.edit(key);
                focus = 0;
            }
            Key::Esc => return Ok(None),
            Key::Up | Key::Down | Key::Enter if items.is_empty() => search.editing = true,
            Key::Enter => return Ok(Some(items[focus].saved.clone())),
            Key::Up if preview.is_some() => scroll = scroll.saturating_sub(1),
            Key::Down if preview.is_some() => scroll += 1,
            _ if preview.is_some() => {}
            Key::Up if focus == 0 => search.editing = true,
            Key::Up => focus -= 1,
            Key::Down => {
                let mut count = items.len();
                if focus + 1 == count && query.is_empty() {
                    loaded.extend(pages.next().unwrap_or_default());
                    count = loaded.len();
                }
                focus = (focus + 1) % count;
            }
            Key::Char(' ') => {
                preview = store.zip(items.get(focus)).and_then(|(store, item)| {
                    let saved = store.preview(&item.saved).ok()?;
                    let model = model(&saved);
                    Some((saved, model))
                });
                scroll = 0;
            }
            Key::Char('/') => search.editing = true,
            Key::Char(c) => {
                search.editing = true;
                search.draft.set(&c.to_string(), true);
                focus = 0;
            }
            _ => {}
        }
    }
}

#[derive(Default)]
struct Search {
    editing: bool,
    draft: Draft,
}

// E0o delegates editing to vx. Leaving the field keeps the filter, while
// Escape first clears a nonempty query.
impl Search {
    fn edit(&mut self, key: Key) {
        match key {
            Key::Up | Key::Down | Key::Enter => self.editing = false,
            Key::CtrlN => {
                self.draft.clear();
                self.editing = false;
            }
            Key::Esc | Key::Backspace if self.draft.is_empty() => self.editing = false,
            Key::Esc => self.draft.clear(),
            Key::Char(c) => self.draft.insert(&c.to_string()),
            Key::Backspace => self.draft.backspace(),
            Key::Delete => self.draft.delete(),
            Key::Left => self.draft.left(),
            Key::Right => self.draft.right(),
            Key::Home => self.draft.home(usize::MAX),
            Key::End => self.draft.end(usize::MAX),
            Key::MetaBackspace => self.draft.delete_word_before(),
            _ => {}
        }
    }
}

fn list_rows(
    items: &[&Choice],
    focus: usize,
    search: &Search,
    project: &str,
    width: usize,
    height: usize,
    in_shell: bool,
) -> Vec<String> {
    let mut rows = vec![
        String::new(),
        if in_shell { "▔" } else { "─" }.repeat(width),
        "  Resume session".into(),
        String::new(),
        if search.draft.is_empty() {
            "  ⌕ type to search".into()
        } else {
            format!(
                "  ⌕ {}",
                view::cut(&search.draft.text(), width.saturating_sub(4))
            )
        },
    ];
    if !search.editing {
        rows.push(format!("    {project}"));
    }
    rows.push(String::new());
    let shortcuts = "ctrl+a to show all projects · ctrl+b to only show current branch";
    let hint = if in_shell && search.editing && items.is_empty() && !search.draft.is_empty() {
        "Esc to clear".to_owned()
    } else if search.editing {
        "↓ to navigate · Esc to go back".to_owned()
    } else if items.is_empty() {
        format!("{shortcuts} · Esc to close")
    } else {
        format!(
            "Space to preview · Enter to resume · {shortcuts} · ctrl+r to rename · Esc to close"
        )
    };
    let footer = wrap::words(&hint, width.saturating_sub(4));
    if items.is_empty() && !search.draft.text().trim().is_empty() {
        rows.extend([
            format!("  No sessions match \"{}\".", search.draft.text()),
            String::new(),
        ]);
    } else if items.is_empty() && !search.editing {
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

pub(super) fn preview_model(
    chat: &Chat,
    sources: Option<&ModelSources>,
    saved: &Reopened,
) -> Option<String> {
    let name = saved
        .route
        .clone()
        .or_else(|| sources?.pick().map(|(name, _)| name))
        .or_else(|| chat.model_id().map(str::to_owned))?;
    let billing = view::billing(match name.split_once("::") {
        Some(("combo", id)) => crate::adapters::input::combos::resolve(id)
            .map_or(Billing::ApiUsage, |(combo, keys)| {
                Chat::combo_billing(&combo, &keys)
            }),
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
        Record::Prompt { message, .. }
        | Record::InvalidResultFlags { message, .. }
        | Record::Message(message) => message,
        Record::NoResponse | Record::QueuedRefusal => return true,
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
    use crate::application::session::Store;
    use crate::domain::journal::reopen;

    // fixtures/terminal/esc-in-pickers-120x40.json, expected.resume. The two
    // search snapshots are given in prose. "zz" arrives in one write.
    #[derive(Clone, Copy, Debug)]
    enum Snapshot {
        List,
        Search,
        Miss,
    }

    fn replay(case: &str, keys: &str, expected: &[Snapshot]) {
        use super::super::Boot;
        use crate::adapters::output::journal::Entrypoint;
        use crate::adapters::output::profile::tests::Scratch;
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../fixtures/terminal/esc-in-pickers-120x40.json"
        ))
        .unwrap();
        let picker = &fixture["expected"]["resume"]["picker"]["rows"];
        let scratch = Scratch::new(&format!("resume-esc-{case}"));
        let store = Projects {
            data: scratch.0.clone(),
            workspace: "local".into(),
            entrypoint: Entrypoint::Shell,
            recipient: None,
        };
        store
            .create("saved")
            .append(&Record::Message(Message::User("hello there".into())))
            .unwrap();
        let choice = store.picker_pages().next().unwrap().pop().unwrap();
        let mut frames = Vec::new();
        let selected = choose(
            &mut terminal::scripted(keys),
            &Boot::default(),
            &store.workspace,
            Some(&store),
            Some("current"),
            |_| None,
            |rows, cursor| {
                let frame = view::Frame {
                    panel: Some(rows),
                    panel_cursor: cursor,
                    ..Default::default()
                };
                frames.push(view::tests::drawn(&frame, 120, 40));
                Ok(())
            },
        )
        .unwrap();
        assert!(selected.is_none(), "closing Esc must cancel");
        // The intermediate 'z' has no snapshot in the recording.
        if keys.contains("zz") {
            frames.remove(2);
        }
        assert_eq!(frames.len(), expected.len());
        let mut differences = Vec::new();
        for ((rows, inverse), snapshot) in frames.iter().zip(expected) {
            let mut want = vec![String::new(); 40];
            let cursor = match snapshot {
                Snapshot::List => {
                    for (n, text) in picker.as_object().unwrap() {
                        want[n.parse::<usize>().unwrap()] = text.as_str().unwrap().to_owned();
                    }
                    vec![]
                }
                Snapshot::Search => {
                    want[31] = "{upperRuleFullWidth}".into();
                    want[32] = "  Resume session".into();
                    want[34] = "  ⌕ type to search".into();
                    want[36] = "  ❯ hello there".into();
                    want[37] = "    {age} · HEAD · {size}".into();
                    want[39] = "  ↓ to navigate · Esc to go back".into();
                    vec![(34, 4)]
                }
                Snapshot::Miss => {
                    want[32] = "{upperRuleFullWidth}".into();
                    want[33] = "  Resume session".into();
                    want[35] = "  ⌕ zz".into();
                    want[37] = "  No sessions match \"zz\".".into();
                    want[39] = "  Esc to clear".into();
                    vec![(35, 6)]
                }
            };
            for n in 28..40 {
                let text = want[n]
                    .replace("{upperRuleFullWidth}", &"▔".repeat(120))
                    .replace("{workspaceName}", "local")
                    .replace("{age}", &age(&choice, false))
                    .replace("{size}", &size(choice.saved.bytes));
                if rows[n] != text {
                    differences.push(format!("{snapshot:?} row {n}: {:?} != {text:?}", rows[n]));
                }
            }
            if *inverse != cursor {
                differences.push(format!("{snapshot:?} inverse: {inverse:?} != {cursor:?}"));
            }
        }
        assert!(differences.is_empty(), "{}", differences.join("\n"));
    }

    #[test]
    fn esc_picker() {
        replay("picker", "\x1b", &[Snapshot::List]);
    }

    #[test]
    fn esc_list_focused() {
        replay(
            "listFocused",
            "\x1b[B\x1b",
            &[Snapshot::List, Snapshot::List],
        );
    }

    #[test]
    fn esc_search_focused() {
        use Snapshot::*;
        replay("searchFocused", "\x1b[A\x1b\x1b", &[List, Search, List]);
    }

    #[test]
    fn esc_with_search_text() {
        use Snapshot::*;
        replay(
            "withSearchText",
            "\x1b[Azz\x1b\x1b\x1b",
            &[List, Search, Miss, Search, List],
        );
    }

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
    fn picker_refuses_a_vanished_preview() {
        use crate::adapters::output::journal::Entrypoint;
        use crate::adapters::output::profile::tests::Scratch;
        let scratch = Scratch::new("picker-preview");
        let store = Projects {
            data: scratch.0.clone(),
            workspace: "local".into(),
            entrypoint: Entrypoint::Shell,
            recipient: None,
        };
        store
            .create("gone")
            .append(&Record::Message(Message::User("Topic".into())))
            .unwrap();
        let choice = store.picker_pages().next().unwrap().pop().unwrap();
        std::fs::remove_file(&choice.saved.location).unwrap();
        assert_eq!(
            store.preview(&choice.saved).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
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
            preview_model(&chat, Some(&sources), &saved()).as_deref(),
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
