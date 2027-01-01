//! Session picker (fixtures/sessions/resume-picker-and-continue-120x40.json).
//! Listing and previewing take no writer lock. Saving a title locks just that Session.

use super::cancellation::{Action, Cancellation, Dismiss};
use super::draft::Draft;
use super::grouped;
use super::joined::draw_frame;
use super::keybindings::{self, file::Profile, Chords, Context, Resolved};
use super::shell::backend;
use super::{conversation, printable, process, profile, settings, terminal, view, wrap};
use super::{
    Chat, Console, Entry, Event, Input, Key, Line, ModelSources, Models, Paragraph, Terminal,
};
use crate::adapters::output::{git, journal::Projects};
use crate::application::chat::{Billing, CredentialMask};
use crate::application::session::{self, Choice, Saved};
use crate::domain::action::Content;
use crate::domain::journal::{Record, Reopened};
use crate::domain::session::Message;
use std::io;
use std::path::Path;
use std::time::{Instant, SystemTime};

pub(super) fn pick(
    console: &mut Console,
    workspace: &Path,
    models: &Models,
    chat: &Chat,
    store: Option<&Projects>,
    query: Option<&str>,
) -> io::Result<Option<Saved>> {
    let sources = ModelSources {
        option: models.option.clone(),
        environment: models.environment.clone(),
        settings: settings::model_settings(workspace),
    };
    console.enter_alternate()?;
    terminal::write(&terminal::title(&format!("{} · resume", view::COMMAND)))?;
    let mut terminal = Terminal::new(backend())?;
    let selected = choose_masked(
        console,
        Picker {
            boot: &super::Boot::default(),
            workspace,
            project: store.map(|store| (store, chat.credential_mask())),
            current: None,
            keybindings: Profile::in_profile().as_mut(),
            query,
        },
        |saved| preview_model(chat, Some(&sources), saved),
        |rows, _| {
            draw_frame(&mut terminal, |frame| {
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
    shell: &super::shell::Shell,
    drawing: &mut super::shell::Drawing,
    rows: Vec<String>,
    cursor: Option<(usize, usize)>,
) -> io::Result<()> {
    let (Some(cursor), super::shell::Screen::Fullscreen(terminal)) = (cursor, &mut drawing.screen)
    else {
        return shell.resume_panel(drawing, rows);
    };
    draw_frame(terminal, |area| {
        let rect = area.area();
        let (_, mut frame) = shell.frame(drawing.message, rect.width.into(), rect.height.into());
        frame.panel = Some(rows);
        frame.panel_cursor = Some(cursor);
        area.render_widget(&frame, rect);
    })?;
    Ok(())
}

#[cfg(test)]
pub(super) fn choose(
    console: &mut Console,
    boot: &super::Boot,
    workspace: &Path,
    store: Option<&Projects>,
    current: Option<&str>,
    model: impl Fn(&Reopened) -> Option<String>,
    draw: impl FnMut(Vec<String>, Option<(usize, usize)>) -> io::Result<()>,
) -> io::Result<Option<Saved>> {
    let mask = CredentialMask::default();
    choose_masked(
        console,
        Picker {
            boot,
            workspace,
            project: store.map(|s| (s, &mask)),
            current,
            keybindings: None,
            query: None,
        },
        model,
        draw,
    )
}

/// What the Session picker is opened with.
pub(super) struct Picker<'a> {
    pub(super) boot: &'a super::Boot,
    pub(super) workspace: &'a Path,
    /// The project's saved Sessions and the mask of its credentials.
    pub(super) project: Option<(&'a Projects, &'a CredentialMask)>,
    /// The Session the shell is in, when the picker opens inside one.
    pub(super) current: Option<&'a str>,
    pub(super) keybindings: Option<&'a mut Profile>,
    /// The text a launch searches for.
    pub(super) query: Option<&'a str>,
}

#[expect(
    clippy::cognitive_complexity,
    reason = "The picker's own loop: its search, rename and preview state lasts from one key to the next and changes what is drawn."
)]
pub(super) fn choose_masked(
    console: &mut Console,
    picker: Picker,
    model: impl Fn(&Reopened) -> Option<String>,
    mut draw: impl FnMut(Vec<String>, Option<(usize, usize)>) -> io::Result<()>,
) -> io::Result<Option<Saved>> {
    let Picker {
        boot,
        workspace,
        project,
        current,
        mut keybindings,
        query,
    } = picker;
    let store = project.map(|(store, _)| store);
    let pages = store.into_iter().flat_map(Projects::picker_pages);
    let mut pages = session::picker_pages(pages, current);
    let mut loaded = pages.next().unwrap_or_default();
    let mut scope = Scope {
        workspace,
        all: false,
        branch: None,
    };
    let mut loaded_all = false;
    let shown = view::shown_workspace(workspace, profile::home_dir().as_deref());
    let mut focus = 0;
    let mut search = Search::default();
    // A launch that searches opens in the search field with its text (chunk-a0n7jvjg.js,
    // `initialSearchQuery`).
    if let Some(query) = query {
        search.editing = true;
        search.draft.set(query, true);
    }
    let mut rename: Option<Draft> = None;
    let mut clear_hint_until = None;
    let mut error = None;
    let mut preview = None;
    let mut scroll: usize = 0;
    let mut cancellation = Cancellation::default();
    let mut chords = Chords::default();
    let mut first = true;
    loop {
        if let Some(file) = keybindings.as_deref_mut() {
            file.refresh(SystemTime::now());
        }
        let table = match keybindings.as_deref() {
            Some(file) => file.bindings(),
            None => keybindings::table(),
        };
        let query = search.draft.text().to_lowercase();
        if !query.is_empty() || scope.all || scope.branch.is_some() {
            loaded.extend(pages.by_ref().flatten());
        }
        if scope.all && !loaded_all {
            loaded.extend(store.into_iter().flat_map(Projects::other_projects));
            loaded.sort_by_key(|item| std::cmp::Reverse(item.saved.modified_ms));
            loaded_all = true;
        }
        let items: Vec<_> = loaded
            .iter()
            .filter(|item| scope.all || item.other_project.is_none())
            .filter(|item| {
                scope
                    .branch
                    .as_ref()
                    .is_none_or(|branch| branch == &item.branch)
            })
            .filter(|item| {
                query.is_empty()
                    || item.name.to_lowercase().contains(&query)
                    || item.branch.to_lowercase().contains(&query)
            })
            .collect();
        let (width, height) = super::shell::size()?;
        let mut rows = if let Some((saved, model)) = &preview {
            let header = view::classic_header(
                width,
                &shown,
                None,
                Option::as_deref(model),
                None,
                None,
                None,
            );
            let back = keybindings::hint_keys(table, "confirm:no", Context::Confirmation)
                .unwrap_or_else(|| "Esc".into());
            preview_rows(
                header,
                saved,
                items[focus],
                width,
                height,
                &mut scroll,
                &back,
            )
        } else {
            let keys = ListKeys {
                accept: keybindings::hint_keys(table, "select:accept", Context::Select),
                close: keybindings::hint_keys(table, "select:cancel", Context::Select),
            };
            let list = List {
                items: &items,
                focus,
                search: &search,
                scope: &scope,
                in_shell: current.is_some(),
                keys: &keys,
            };
            list_rows(&list, width, height)
        };
        if let Some(draft) = &rename {
            // Only the fullscreen /resume rule carries the nonempty field's Esc hint
            // (list-bindings-120x40.json, key-rc-rn-01-escape and key-rc-rn2-01-escape).
            if clear_hint_until.is_some() {
                let tail = " esc again to clear ▔";
                rows[1] = format!(
                    "{}{tail}",
                    "▔".repeat(width.saturating_sub(wrap::cells(tail)))
                );
            }
            // The field starts empty with the Session's name as its placeholder
            // (chunk-a0n7jvjg.js E0o: Ctrl+R sets the value to ""; list-bindings-120x40.json).
            let shown = if draft.is_empty() {
                items[focus].name.clone()
            } else {
                draft.text()
            };
            let cancel = keybindings::hint_keys(table, "confirm:no", Context::Settings)
                .map_or_else(String::new, |keys| format!(" · {keys} to cancel"));
            rows.truncate(5);
            rows.extend([
                String::new(),
                "  New session name".into(),
                format!("  > {}", view::cut(&shown, width.saturating_sub(4))),
                String::new(),
                error
                    .take()
                    .unwrap_or_else(|| format!("  Enter to save{cancel}")),
            ]);
        }
        let dialog = if current.is_some() && preview.is_none() {
            Dismiss::Close
        } else {
            Dismiss::Exit
        };
        if let Some(hint) = cancellation.hint(dialog) {
            // The list's guide can wrap onto a second line.
            if rename.is_none() && preview.is_none() {
                if let Some(blank) = rows.iter().rposition(String::is_empty) {
                    rows.truncate(blank + 1);
                }
            } else {
                rows.pop();
            }
            rows.push(hint.into());
        }
        let cursor = rename
            .as_ref()
            .map(|draft| (7, draft))
            .or_else(|| search.editing.then_some((4, &search.draft)))
            .map(|(row, draft)| {
                let before: String = draft.chars()[..draft.cursor()].iter().collect();
                (row, 4 + wrap::cells(&before))
            });
        // The names, branches and Model ids of the saved Sessions come from their journals.
        rows.iter_mut().for_each(printable::row);
        if first {
            console.begin_prompt()?;
        }
        draw(rows, cursor)?;
        if first {
            console.first_frame_shown()?;
            first = false;
        }
        let deadline = cancellation
            .deadline()
            .into_iter()
            .chain(clear_hint_until)
            .min();
        let event = boot.next(console, deadline)?;
        let now = Instant::now();
        if clear_hint_until.is_some_and(|end| now >= end) {
            clear_hint_until = None;
        }
        let Some(Event::Input(input)) = event else {
            cancellation.expire(now);
            continue;
        };
        // A change to the bindings file is read at the next key, as the composer reads it.
        if let Some(file) = keybindings.as_deref_mut() {
            file.refresh(SystemTime::now());
        }
        let table = match keybindings.as_deref() {
            Some(file) => file.bindings(),
            None => keybindings::table(),
        };
        let key = match input {
            Input::Key(key) => {
                // Each view reads the context it registers (chunk-a0n7jvjg.js): the list is a
                // Select (`dn` renders `bt`), the rename field takes `confirm:no` of Settings
                // (`E0o`) and the preview the Confirmation keys (`Gn`). The search field reads
                // its keys by name (`vx`). Every view has the Global keys.
                let focused: &[Context] = if rename.is_some() {
                    &[Context::Global, Context::Settings]
                } else if preview.is_some() {
                    &[Context::Global, Context::Confirmation]
                } else if search.editing {
                    &[Context::Global]
                } else {
                    &[Context::Global, Context::Select]
                };
                let waiting = chords.waiting_at(console.last_read);
                let resolved = key.decoded().map_or(Resolved::Unbound, |decoded| {
                    chords.press(table, focused, decoded, console.last_read)
                });
                if key == Key::Esc
                    && !waiting
                    && matches!(resolved, Resolved::Cancelled | Resolved::Unbound)
                    && current.is_some()
                    && console.alternate
                    && rename.as_ref().is_some_and(|draft| !draft.is_empty())
                {
                    clear_hint_until = Some(now + super::composer::ESC_WINDOW);
                    continue;
                }
                let action = match resolved {
                    Resolved::Started | Resolved::Cancelled => continue,
                    Resolved::Action { action, .. } => Some(action),
                    Resolved::Unbound => None,
                };
                if let Some(action @ (Action::Interrupt | Action::Exit)) =
                    action.and_then(Action::from_binding)
                {
                    if cancellation
                        .resolve(dialog, action, console.last_read)
                        .is_some()
                    {
                        return Ok(None);
                    }
                    continue;
                }
                let bound = match (focused.get(1), action) {
                    (Some(Context::Settings | Context::Confirmation), Some("confirm:no"))
                    | (Some(Context::Select), Some("select:cancel")) => Some(Key::Esc),
                    (Some(Context::Confirmation), Some("confirm:yes"))
                    | (Some(Context::Select), Some("select:accept")) => Some(Key::Enter),
                    (Some(Context::Select), Some("select:previous")) => Some(Key::Up),
                    (Some(Context::Select), Some("select:next")) => Some(Key::Down),
                    (Some(Context::Select), Some("select:first")) => Some(Key::Home),
                    (Some(Context::Select), Some("select:last")) => Some(Key::End),
                    _ => None,
                };
                match bound {
                    Some(Key::Esc) => {
                        cancellation = Cancellation::default();
                        Key::Esc
                    }
                    Some(key) => key,
                    None if matches!(key, Key::Other(_)) => continue,
                    None if search.editing => key.search_key(),
                    // Outside the search field these keys act only through their bindings; the
                    // rename field edits with every other key.
                    None => match key.unbound() {
                        Key::Esc => continue,
                        key if rename.is_some() => key,
                        Key::Enter if !items.is_empty() => continue,
                        Key::Up | Key::Down | Key::Home | Key::End
                            if preview.is_none() && !items.is_empty() =>
                        {
                            continue
                        }
                        key => key,
                    },
                }
            }
            Input::Paste(text) => {
                let line = text.split(['\r', '\n']).next().unwrap_or_default();
                if let Some(draft) = &mut rename {
                    draft.insert(line);
                } else if search.editing {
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
        if let Some(draft) = &mut rename {
            clear_hint_until = None;
            match key {
                Key::Esc => rename = None,
                Key::CtrlU => {
                    draft.kill_to_row_start(usize::MAX);
                }
                Key::Enter => {
                    let name = draft.text().trim().to_owned();
                    if name.is_empty() {
                        continue;
                    }
                    let saved = items[focus].saved.clone();
                    let Some((store, mask)) = project else {
                        continue;
                    };
                    let name = mask.redact(&name);
                    if let Err(why) = store.rename(&saved, &name) {
                        error = Some(format!("  {why}"));
                        continue;
                    }
                    if let Some(item) = loaded
                        .iter_mut()
                        .find(|item| item.saved.location == saved.location)
                    {
                        item.name = name;
                        if let Ok(info) = std::fs::metadata(&saved.location) {
                            item.saved.bytes = info.len();
                        }
                    }
                    rename = None;
                    if !query.is_empty() {
                        search.draft.clear();
                        focus = 0;
                    }
                }
                _ => edit_text(draft, key),
            }
            continue;
        }
        if console.alternate {
            if let Some(next) = key.scroll(scroll, height.saturating_sub(3), usize::MAX) {
                if preview.is_some() {
                    scroll = next;
                } else if !items.is_empty() && !search.editing {
                    // The picker uses three rows per session.
                    let step = match key {
                        Key::WheelUp | Key::WheelDown => 1,
                        _ => (height / 6).max(1),
                    };
                    if matches!(key, Key::WheelUp | Key::PageUp) {
                        focus = focus.saturating_sub(step);
                    } else {
                        let mut count = items.len();
                        if focus + step >= count
                            && query.is_empty()
                            && !loaded_all
                            && scope.branch.is_none()
                        {
                            loaded.extend(pages.next().unwrap_or_default());
                            count = loaded.len();
                        }
                        focus = (focus + step).min(count - 1);
                    }
                }
                continue;
            }
        }
        match key {
            Key::Esc if preview.is_some() => preview = None,
            Key::CtrlA if preview.is_none() => {
                scope.all = !scope.all;
                focus = 0;
            }
            Key::CtrlB if preview.is_none() => {
                scope.branch = if scope.branch.is_none() {
                    Some(git::branch(workspace).unwrap_or_else(|| "HEAD".into()))
                } else {
                    None
                };
                focus = 0;
            }
            _ if search.editing => {
                search.edit(key);
                focus = 0;
            }
            Key::Esc => return Ok(None),
            Key::Up | Key::Down | Key::Enter if items.is_empty() => search.editing = true,
            Key::Enter if items[focus].other_project.is_some() => {}
            Key::Enter => return Ok(Some(items[focus].saved.clone())),
            Key::Up if preview.is_some() => scroll = scroll.saturating_sub(1),
            Key::Down if preview.is_some() => scroll += 1,
            _ if preview.is_some() => {}
            Key::CtrlR
                if items
                    .get(focus)
                    .is_some_and(|item| item.other_project.is_none()) =>
            {
                rename = Some(Draft::default());
            }
            Key::Home => focus = 0,
            Key::End => focus = items.len().saturating_sub(1),
            Key::Up if focus == 0 => search.editing = true,
            Key::Up => focus -= 1,
            Key::Down => {
                let mut count = items.len();
                if focus + 1 == count && query.is_empty() && !loaded_all && scope.branch.is_none() {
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
            Key::Esc if self.draft.is_empty() => self.editing = false,
            Key::Esc => self.draft.clear(),
            _ => edit_text(&mut self.draft, key),
        }
    }
}

fn edit_text(draft: &mut Draft, key: Key) {
    match key {
        Key::Char(c) => draft.insert(&c.to_string()),
        Key::Backspace => draft.backspace(),
        Key::Delete => draft.delete(),
        Key::Left => draft.left(),
        Key::Right => draft.right(),
        Key::Home => draft.home(usize::MAX),
        Key::End => draft.end(usize::MAX),
        Key::MetaBackspace => {
            draft.delete_word_before();
        }
        _ => {}
    }
}

struct Scope<'a> {
    workspace: &'a Path,
    all: bool,
    branch: Option<String>,
}

/// The keys the list's hint names for its accept and close actions (chunk-a0n7jvjg.js `E0o`:
/// `Do` and `Qq("select:cancel")`), from the bindings profile.
struct ListKeys {
    accept: Option<String>,
    close: Option<String>,
}

/// What the list of Sessions shows, whatever the screen's size.
struct List<'a> {
    items: &'a [&'a Choice],
    focus: usize,
    search: &'a Search,
    scope: &'a Scope<'a>,
    /// The picker was opened inside a Session.
    in_shell: bool,
    keys: &'a ListKeys,
}

fn list_rows(list: &List, width: usize, height: usize) -> Vec<String> {
    let &List {
        items,
        focus,
        search,
        scope,
        in_shell,
        keys,
    } = list;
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
        if let Some(branch) = &scope.branch {
            rows.push(format!("    {branch}"));
        } else if !scope.all {
            let project = scope
                .workspace
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            rows.push(format!("    {project}"));
        }
    }
    rows.push(String::new());
    let projects = if scope.all {
        "only show current repo"
    } else {
        "show all projects"
    };
    let branches = if scope.branch.is_some() {
        "show all branches"
    } else {
        "only show current branch"
    };
    let shortcuts = format!("ctrl+a to {projects} · ctrl+b to {branches}");
    let close = keys
        .close
        .as_ref()
        .map_or_else(String::new, |keys| format!(" · {keys} to close"));
    let hint = if in_shell && search.editing && items.is_empty() && !search.draft.is_empty() {
        "Esc to clear".to_owned()
    } else if search.editing && !search.draft.is_empty() {
        "↓ to navigate · Esc to clear".to_owned()
    } else if search.editing {
        "↓ to navigate · Esc to go back".to_owned()
    } else if items.is_empty() {
        format!("{shortcuts}{close}")
    } else {
        let accept = keys
            .accept
            .as_ref()
            .map_or_else(String::new, |keys| format!(" · {keys} to resume"));
        format!("Space to preview{accept} · {shortcuts} · ctrl+r to rename{close}")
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
        let name = printable::line(item.name.clone());
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        rows.push(format!(
            "  {marker} {}",
            view::cut(&name, width.saturating_sub(4))
        ));
        let size = size(item.saved.bytes);
        let mut detail = format!("    {} · {} · {size}", age(item, false), item.branch);
        if scope.all {
            let project = item.other_project.as_deref().unwrap_or(scope.workspace);
            // Reserve 15 cells for age and 13 for indentation and separators.
            // picker-project-and-branch keeps the final 56 cells at 120 columns.
            let room = width.saturating_sub(28 + wrap::cells(&item.branch) + wrap::cells(&size));
            let path = view::cut_path(
                &project.to_string_lossy(),
                room,
                room.saturating_sub(57).max(room / 4),
            );
            detail.push_str(&format!(" · {path}"));
        }
        rows.push(detail);
        rows.push(String::new());
    }
    rows.extend(footer.into_iter().map(|line| format!("  {line}")));
    rows
}

pub(super) fn model_id(name: &str) -> &str {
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
    back: &str,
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
        for entry in conversation::previewed(turn, &saved.results) {
            if matches!(
                entry,
                Entry::Summary(_) | Entry::Summarized(_) | Entry::ToolError(_)
            ) || matches!(&entry, Entry::Group(members) if grouped::silent(members))
            {
                continue;
            }
            if !matches!(entry, Entry::CallError { .. })
                && rows.last().is_some_and(|line| !line.is_empty())
            {
                rows.push(String::new());
            }
            if let Entry::Reply {
                label: Some(label), ..
            } = &entry
            {
                let padding = width.saturating_sub(1 + wrap::cells(label));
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
        format!("  {} · {count} {noun} · {}", age(item, true), item.branch),
        format!("  ↑/↓ to scroll · Enter to resume · {back} to go back"),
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
    use std::fs;

    // picker-project-and-branch-120x40.json and picker-search-and-rename-120x40.json.
    // Use real journals, with fixed modification times to make the order repeatable.
    fn picker_keys(keys: &str, inline: bool) -> Vec<Vec<String>> {
        use crate::adapters::output::journal::Entrypoint;
        use crate::adapters::output::profile::tests::Scratch;
        let scratch = Scratch::new(&format!("keys-{:?}", std::thread::current().id()));
        let home = scratch
            .0
            .join("p".repeat(74usize.saturating_sub(scratch.0.as_os_str().len()).max(25)));
        let store = Projects {
            data: scratch.0.join("profile"),
            workspace: home.join("ws"),
            entrypoint: Entrypoint::Shell,
            recipient: None,
        };
        let other = Projects {
            data: store.data.clone(),
            workspace: home.join("ws-other"),
            entrypoint: Entrypoint::Shell,
            recipient: None,
        };
        let seed = |project: &Projects, name: &str, branch: &str, seconds: u64, bytes: u64| {
            if !branch.is_empty() {
                let git = project.workspace.join(".git");
                fs::create_dir_all(&git).unwrap();
                fs::write(git.join("HEAD"), format!("ref: refs/heads/{branch}\n")).unwrap();
            }
            project
                .create(name)
                .append(&Record::Message(Message::User(name.into())))
                .unwrap();
            let path = project.find(name).unwrap().location;
            let file = fs::File::options().write(true).open(path).unwrap();
            file.set_len(bytes).unwrap();
            file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
                .unwrap();
        };
        if inline {
            seed(&store, "PICK_ALPHA", "", 10, 171_200);
            seed(&store, "PICK_MANUAL", "", 20, 173_568);
        } else {
            seed(&store, "BRANCH_SIDE", "probe-side", 30, 1638);
            seed(&store, "BRANCH_MAIN", "probe-main", 10, 1638);
            seed(&other, "BRANCH_OTHER", "probe-other", 20, 1638);
        }
        let foreign = other
            .list()
            .into_iter()
            .map(|saved| {
                let bytes = fs::read(&saved.location).unwrap();
                (saved.location, bytes)
            })
            .collect::<Vec<_>>();
        let mut frames = Vec::new();
        let selected = choose(
            &mut terminal::scripted(&format!("{keys}\x1b\x1b\x1b")),
            &super::super::Boot::default(),
            &store.workspace,
            Some(&store),
            inline.then_some("current"),
            |_| None,
            |mut rows, cursor| {
                if inline {
                    rows = view::tests::drawn(
                        &view::Frame {
                            panel: Some(rows),
                            panel_cursor: cursor,
                            ..Default::default()
                        },
                        120,
                        40,
                    )
                    .0;
                }
                for row in &mut rows {
                    if let Some((_, details)) = row.split_once(" ago · ") {
                        *row = format!("    {{age}} · {details}");
                    }
                }
                frames.push(rows);
                Ok(())
            },
        )
        .unwrap();
        assert!(selected.is_none());
        for (path, bytes) in foreign {
            assert_eq!(fs::read(&path).unwrap(), bytes);
            assert!(!path.with_extension("lock").exists());
        }
        let home = home.to_string_lossy();
        for rows in &mut frames {
            for row in rows {
                for (prefix, folder) in [(20, "ws"), (19, "ws-other")] {
                    let path = Path::new(home.as_ref()).join(folder);
                    let path = path.to_string_lossy();
                    let head: String = home.chars().take(prefix).collect();
                    let tail: String = path.chars().skip(path.chars().count() - 56).collect();
                    let shortened = format!("{head}…{tail}");
                    *row = row.replace(&shortened, &format!("{{path}}/{folder}"));
                }
            }
        }
        frames
    }

    #[test]
    fn dialog_cancellation_in_resume_and_rename() {
        for prefix in ["", "\x12"] {
            let frames = picker_keys(&format!("{prefix}\x03\x03"), true);
            assert_eq!(frames.last().unwrap()[39], "  Press Ctrl-C again to close");
            assert_eq!(frames.len(), prefix.len() + 2);
            if !prefix.is_empty() {
                assert!(frames[2].iter().any(|s| s.contains("New session name")));
            }
        }
        let frames = picker_keys("\x03\x03", false);
        assert_eq!(frames[1].last().unwrap(), "  Press Ctrl-C again to exit");
    }

    #[test]
    fn windows_terminal_return_leaves_search_without_selecting() {
        for key in ["\x1b[13;2u", "\x1b[13;3u", "\x1b[13;5u", "\x1b[13;6u"] {
            let frames = picker_keys(&format!("B{key}{key}"), false);
            assert_ne!(frames[1], frames[2], "{key:?}");
            assert_eq!(frames[2], frames[3], "{key:?}");
        }
    }

    #[test]
    fn picker_keys_default_project() {
        let rows = &picker_keys("", false)[0];
        assert_eq!(rows[1], "─".repeat(120));
        assert_eq!(rows[2], "  Resume session");
        assert_eq!(rows[4], "  ⌕ type to search");
        assert_eq!(rows[5], "    ws");
        assert_eq!(rows[7], "  ❯ BRANCH_SIDE");
        assert_eq!(rows[8], "    {age} · probe-side · 1.6KB");
        assert_eq!(rows[10], "    BRANCH_MAIN");
        assert_eq!(rows[11], "    {age} · probe-main · 1.6KB");
        assert_eq!(rows[13], "  Space to preview · Enter to resume · ctrl+a to show all projects · ctrl+b to only show current branch · ctrl+r to");
        assert_eq!(rows[14], "  rename · Esc to close");
    }

    #[test]
    fn picker_keys_all_projects() {
        let rows = &picker_keys("\x01", false)[1];
        assert_eq!(rows[6], "  ❯ BRANCH_SIDE");
        assert_eq!(rows[7], "    {age} · probe-side · 1.6KB · {path}/ws");
        assert_eq!(rows[9], "    BRANCH_OTHER");
        assert_eq!(
            rows[10],
            "    {age} · probe-other · 1.6KB · {path}/ws-other"
        );
        assert_eq!(rows[12], "    BRANCH_MAIN");
        assert_eq!(rows[13], "    {age} · probe-main · 1.6KB · {path}/ws");
        assert_eq!(rows[15], "  Space to preview · Enter to resume · ctrl+a to only show current repo · ctrl+b to only show current branch · ctrl+r");
        assert_eq!(rows[16], "  to rename · Esc to close");
    }

    #[test]
    fn picker_keys_branch_only() {
        let rows = &picker_keys("\x01\x02", false)[2];
        assert_eq!(rows[5], "    probe-main");
        assert_eq!(rows[7], "  ❯ BRANCH_MAIN");
        assert_eq!(rows[8], "    {age} · probe-main · 1.6KB · {path}/ws");
        assert_eq!(rows[10], "  Space to preview · Enter to resume · ctrl+a to only show current repo · ctrl+b to show all branches · ctrl+r to");
        assert_eq!(rows[11], "  rename · Esc to close");
    }

    #[test]
    fn picker_keys_projects_twice() {
        let frames = picker_keys("\x01\x01", false);
        assert_ne!(frames[0], frames[1]);
        assert_eq!(frames[0], frames[2]);
    }

    #[test]
    fn picker_keys_branch_twice() {
        let frames = picker_keys("\x02\x02", false);
        assert_eq!(frames[1][5], "    probe-main");
        assert_eq!(frames[0], frames[2]);
    }

    #[test]
    fn picker_keys_foreign_enter_stays() {
        let frames = picker_keys("\x01\x1b[B\r", false);
        assert_eq!(frames[2][9], "  ❯ BRANCH_OTHER");
        assert_eq!(frames[2], frames[3]);
    }

    #[test]
    fn picker_keys_filtered_inline() {
        let frames = picker_keys("\x1b[APICK_ALPHA", true);
        let rows = &frames[11];
        assert_eq!(rows[31], "▔".repeat(120));
        assert_eq!(rows[32], "  Resume session");
        assert_eq!(rows[34], "  ⌕ PICK_ALPHA");
        assert_eq!(rows[36], "  ❯ PICK_ALPHA");
        assert_eq!(rows[37], "    {age} · HEAD · 167.2KB");
        // permissions-panel-flows-120x40.json, screens.searchTyped.rows[39].
        assert_eq!(rows[39], "  ↓ to navigate · Esc to clear");
        assert_eq!(frames[12][39], "  ↓ to navigate · Esc to go back");
    }

    #[test]
    fn picker_keys_filtered_standalone() {
        let frames = picker_keys("B", false);
        assert_eq!(frames[1].last().unwrap(), "  ↓ to navigate · Esc to clear");
    }

    #[test]
    fn picker_keys_no_match_standalone() {
        let frames = picker_keys("z", false);
        assert_eq!(frames[1].last().unwrap(), "  ↓ to navigate · Esc to clear");
    }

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
            "../../../../../../tests/fixtures/terminal/esc-in-pickers-120x40.json"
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
            branch: "HEAD".into(),
            other_project: None,
            saved: Saved {
                id: "one".into(),
                location: "one.jsonl".into(),
                modified_ms: 0,
                bytes: 0,
            },
        };
        let rows = preview_rows(Vec::new(), &saved(), &item, 120, 40, &mut 0, "Esc");
        assert!(rows[rows.len() - 2].ends_with(" · 2 messages · HEAD"));
    }

    /// list-bindings-120x40.json: the recorded profile `name`.
    fn profile_text(name: &str) -> String {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/list-bindings-120x40.json"
        ))
        .unwrap();
        fixture["profiles"][name].to_string()
    }

    /// Writes `text` as `path`, saved a second ago, so the next read takes it.
    fn save_profile(path: &Path, text: &str) {
        fs::write(path, text).unwrap();
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(1))
            .unwrap();
    }

    /// The picker over ALPHA, BRAVO and CHARLIE (newest), with the keybindings file `profile`
    /// (none when `None`); `between(frame, path)` runs after frame `frame` is drawn. The frames'
    /// rows and the chosen Session's first record.
    fn bound_picker(
        keys: &str,
        profile: Option<&str>,
        mut between: impl FnMut(usize, &Path),
    ) -> (Vec<Vec<String>>, Option<String>) {
        use crate::adapters::output::journal::Entrypoint;
        use crate::adapters::output::profile::tests::Scratch;
        let scratch = Scratch::new(&format!("bound-{:?}", std::thread::current().id()));
        let store = Projects {
            data: scratch.0.join("profile"),
            workspace: scratch.0.join("ws"),
            entrypoint: Entrypoint::Shell,
            recipient: None,
        };
        for (seconds, name) in [(10, "ALPHA"), (20, "BRAVO"), (30, "CHARLIE")] {
            store
                .create(name)
                .append(&Record::Message(Message::User(name.into())))
                .unwrap();
            let path = store.find(name).unwrap().location;
            let file = fs::File::options().write(true).open(path).unwrap();
            file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
                .unwrap();
        }
        let path = scratch.0.join("keybindings.json");
        if let Some(text) = profile {
            save_profile(&path, text);
        }
        let mut file = Profile::open(path.clone());
        let mask = CredentialMask::default();
        let mut frames = Vec::new();
        let selected = choose_masked(
            &mut terminal::scripted(keys),
            Picker {
                boot: &super::super::Boot::default(),
                workspace: &store.workspace,
                project: Some((&store, &mask)),
                current: None,
                keybindings: Some(&mut file),
                query: None,
            },
            |_| None,
            |rows, _| {
                frames.push(rows);
                between(frames.len() - 1, &path);
                Ok(())
            },
        )
        .unwrap();
        let first = selected.map(|saved| {
            let reopened = store.preview(&saved).unwrap();
            format!("{:?}", reopened.records.first())
        });
        (frames, first)
    }

    /// A Session's title, its branch and its first prompt come from its journal. The classic
    /// renderer prints the picker's rows as they are, and so does a Paragraph's backend.
    #[test]
    fn no_control_character_of_a_saved_session_reaches_the_picker() {
        use crate::adapters::output::journal::Entrypoint;
        use crate::adapters::output::profile::tests::Scratch;
        let scratch = Scratch::new("picker-controls");
        let store = Projects {
            data: scratch.0.join("profile"),
            workspace: scratch.0.join("ws"),
            entrypoint: Entrypoint::Shell,
            recipient: None,
        };
        let hostile = |name: &str| format!("{name}[\x1b]52;c;cnl1emk=\x07\x1b[7C\u{9b}\u{202e}]");
        let mut titled = store.create("titled");
        titled
            .append(&Record::Message(Message::User(hostile("PROMPT"))))
            .unwrap();
        titled.append(&Record::Title(hostile("TITLE"))).unwrap();
        store
            .create("untitled")
            .append(&Record::Message(Message::User(hostile("PROMPT"))))
            .unwrap();
        let mut frames = Vec::new();
        // Down, the preview and back, and the rename field, which shows the name.
        choose(
            &mut terminal::scripted("\x1b[B \x1b\0\x12\x1b\0\x03\x03"),
            &super::super::Boot::default(),
            &store.workspace,
            Some(&store),
            None,
            |_| Some(hostile("MODEL")),
            |rows, _| {
                frames.push(rows);
                Ok(())
            },
        )
        .unwrap();
        for shown in ["TITLE[\u{fffd}]", "PROMPT[\u{fffd}]", "MODEL[\u{fffd}]"] {
            let drawn = |rows: &Vec<String>| rows.iter().any(|row| row.contains(shown));
            assert!(frames.iter().any(drawn), "{shown}: {frames:#?}");
        }
        for row in frames.iter().flatten() {
            let found = row.chars().find(|c| c.is_control() || *c == '\u{202e}');
            assert_eq!(found, None, "{row:?}");
        }
    }

    fn focused(rows: &[String]) -> &str {
        rows.iter()
            .find_map(|row| row.strip_prefix("  ❯ "))
            .unwrap_or("")
    }

    /// The frames without a frame equal to the one before it.
    fn distinct(frames: &[Vec<String>]) -> Vec<Vec<String>> {
        let mut out: Vec<Vec<String>> = Vec::new();
        for rows in frames {
            if out.last() != Some(rows) {
                out.push(rows.clone());
            }
        }
        out
    }

    fn holding<'a>(rows: &'a [String], words: &str) -> Vec<&'a str> {
        rows.iter()
            .filter(|row| row.contains(words))
            .map(String::as_str)
            .collect()
    }

    // list-bindings-120x40.json, resume-select: Down unbound does nothing, Ctrl+N (select:previous)
    // on the first row opens the search and the search field's Ctrl+N leaves it, Ctrl+P does
    // nothing in the search and moves down in the list (select:next), and Ctrl+K Ctrl+E resumes
    // the focused Session.
    #[test]
    fn select_profile_moves_and_accepts_the_list() {
        let keys = "\x1b[B\x0e\x10\x0e\x10\x0b\x05";
        let (frames, chosen) = bound_picker(keys, Some(&profile_text("select")), |_, _| {});
        let frames = distinct(&frames);
        assert_eq!(frames.len(), 4, "{frames:#?}");
        assert_eq!(focused(&frames[0]), "CHARLIE");
        assert_eq!(holding(&frames[1], "Esc to go back").len(), 1);
        assert_eq!(frames[2], frames[0]);
        assert_eq!(focused(&frames[3]), "BRAVO");
        assert_eq!(
            holding(&frames[3], "to resume"),
            ["  Space to preview · ctrl+k ctrl+e to resume · ctrl+a to show all projects · ctrl+b to only show current branch ·"]
        );
        assert!(chosen.unwrap().contains("BRAVO"));
    }

    // list-bindings-120x40.json, resumekeys-default: j, k, Home, End, Ctrl+N and Ctrl+P read the
    // Select bindings.
    #[test]
    fn default_profile_moves_with_every_select_key() {
        let keys = "jk\x1b[F\x1b[H\x0e\x10\x1b\0";
        let (frames, _) = bound_picker(keys, None, |_, _| {});
        let shown: Vec<&str> = frames[1..7].iter().map(|rows| focused(rows)).collect();
        assert_eq!(
            shown,
            ["BRAVO", "CHARLIE", "ALPHA", "CHARLIE", "BRAVO", "CHARLIE"]
        );
    }

    // list-bindings-120x40.json, resume-confirm: rename reads confirm:no of Settings and starts
    // empty with the name as placeholder; Esc unbound does nothing and Ctrl+U deletes the typed
    // text there. The preview reads the Confirmation keys: Esc and Ctrl+E do nothing, Ctrl+U goes
    // back and Ctrl+K Ctrl+E resumes.
    #[test]
    fn rename_and_preview_read_settings_and_confirmation() {
        let keys = "\x12_X\x1b\0\x15\x05 \x1b\0\x05\x15 \x0b\x05";
        let (frames, chosen) = bound_picker(keys, Some(&profile_text("confirm")), |_, _| {});
        let frames = distinct(&frames);
        assert_eq!(frames.len(), 9, "{frames:#?}");
        assert_eq!(holding(&frames[1], "> "), ["  > CHARLIE"]);
        assert_eq!(
            holding(&frames[1], "Enter to save"),
            ["  Enter to save · ctrl+e to cancel"]
        );
        assert_eq!(holding(&frames[2], "> "), ["  > _"]);
        assert_eq!(holding(&frames[3], "> "), ["  > _X"]);
        assert_eq!(frames[4], frames[1]);
        assert_eq!(frames[5], frames[0]);
        let back = ["  ↑/↓ to scroll · Enter to resume · ctrl+u to go back"];
        assert_eq!(holding(&frames[6], "to go back"), back);
        assert_eq!(frames[7], frames[0]);
        assert_eq!(holding(&frames[8], "to go back"), back);
        assert!(chosen.unwrap().contains("CHARLIE"));
    }

    // AC4: a profile saved while the picker is open is read at the next key, and its deletion
    // brings the defaults back at the key after it.
    #[test]
    fn live_profile_change_then_deletion() {
        let select = profile_text("select");
        let keys = "\x1b[B\x1b[B\x10\x1b[B\x1b\0";
        let (frames, _) = bound_picker(keys, None, |frame, path| match frame {
            1 => save_profile(path, &select),
            3 => fs::remove_file(path).unwrap(),
            _ => {}
        });
        let shown: Vec<&str> = frames[1..5].iter().map(|rows| focused(rows)).collect();
        assert_eq!(shown, ["BRAVO", "BRAVO", "ALPHA", "CHARLIE"]);
    }

    // list-bindings-120x40.json, resume-interrupt: Global app:interrupt on Ctrl+Q arms and confirms
    // the exit as Ctrl+C does.
    #[test]
    fn ctrl_q_pair_cancels_with_the_interrupt_profile() {
        let (frames, chosen) =
            bound_picker("\x11\x11", Some(&profile_text("interrupt")), |_, _| {});
        assert_eq!(frames[1].last().unwrap(), "  Press Ctrl-C again to exit");
        assert_eq!(frames.len(), 2);
        assert!(chosen.is_none());
    }

    // The rename field keeps its editing keys although Settings binds them to Select actions:
    // j and k type, Home moves to the start, Enter saves.
    #[test]
    fn rename_edits_with_the_keys_settings_binds() {
        let keys = "\x12jk\x1b[Hx\r\x1b\0";
        let (frames, _) = bound_picker(keys, None, |_, _| {});
        let frames = distinct(&frames);
        assert_eq!(holding(&frames[3], "> "), ["  > jk"]);
        assert_eq!(holding(&frames[4], "> "), ["  > xjk"]);
        assert_eq!(focused(&frames[5]), "xjk");
    }
}
