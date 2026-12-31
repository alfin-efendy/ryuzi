//! Collect single- or multi-choice answers for a pending AskUserQuestion call.
use super::composer::{editor_name, normalize_paste};
use super::conversation::web_permission_text;
use super::glyphs::glyphs;
use super::keybindings::{self, Binding, Chords, Context, Resolved};
use super::keys::{Key, Name};
use super::markdown;
use super::option_clicks::Options;
use super::view::{Entries, Entry};
use super::wrap;
use super::yes_no::{Press, Prompt, WINDOW};
use crate::application::tools::{
    question::{self, Item},
    Answer, Report,
};
use crate::domain::action::Image;
use std::cell::Cell;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
struct State {
    focus: usize,
    /// For single-select: chosen option index, or `Some(options.len())` for Other.
    single: Option<usize>,
    /// For multi-select: chosen option indices in toggle order.
    selected: Vec<usize>,
    /// For multi-select: whether the Other row checkbox is checked.
    other_selected: bool,
    other: String,
    /// Byte offset of the Other input's cursor on this visit to the page.
    other_cursor: usize,
    /// The notes of a question in the preview layout (chunk-7efwbsvy.js, `Pde`).
    notes: String,
    /// Whether the notes field has the focus.
    noting: bool,
    /// Whether the focus moved since the page opened: Enter in the notes field then chooses the
    /// focused option.
    moved: bool,
    /// Whether the question was answered from the notes field with no option chosen.
    notes_only: bool,
    /// The images pasted into the Other input, in the order pasted, each with the number its
    /// chip shows (chunk-mj5w9p1s.js `svt`, `pastedContents`).
    images: Vec<(usize, Image)>,
    /// The number of the first image ever pasted into this question: the dialog sends the
    /// questions' images in that order (chunk-7efwbsvy.js, `Object.values(vo)`).
    first_paste: Option<usize>,
}

/// The actions of the option list's Select keys (chunk-mj5w9p1s.js `bt`) that Ryuzi's list has;
/// the Other input has only `select:cancel`. The page keys keep their own routes.
const SELECT: [&str; 6] = [
    "select:next",
    "select:previous",
    "select:first",
    "select:last",
    "select:accept",
    "select:cancel",
];
/// The Attachments actions while an image is selected (chunk-mj5w9p1s.js `svt`).
const ATTACHMENTS: [&str; 4] = [
    "attachments:next",
    "attachments:previous",
    "attachments:remove",
    "attachments:exit",
];

/// The route of an action a handler of the dialog takes.
fn route(action: &str, focus: &mut usize, count: usize) -> Route {
    match action {
        "select:next" => Route::Key(Key::Down),
        "select:previous" => Route::Key(Key::Up),
        // The list ends at Other. 'Chat about this' is outside it (chunk-7efwbsvy.js Hde).
        "select:first" | "select:last" => {
            *focus = if action == "select:first" { 0 } else { count };
            Route::Spent
        }
        "select:accept" => Route::Key(Key::Enter),
        "select:cancel" => Route::Key(Key::Esc),
        "chat:imagePaste" => Route::Paste,
        action => ATTACHMENTS
            .into_iter()
            .find(|name| *name == action)
            .map_or(Route::Spent, Route::Attachments),
    }
}

/// The names the dialog's hints give its keys, as the bindings profile binds them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Names {
    accept: String,
    previous: String,
    next: String,
    cancel: String,
    /// next, previous, remove and exit of the Attachments context.
    attachments: [String; 4],
}

impl Names {
    fn of(table: &[Binding]) -> Names {
        // chunk-mebsga3e.js `Qq`: the default's name while one of the action's keys has it, else
        // the last key's, else none.
        let select = |action: &str, default: &str| {
            let mut names = keybindings::names(table, action, Context::Select);
            match names.iter().any(|name| name == default) {
                true => default.to_owned(),
                false => names.pop().unwrap_or_default(),
            }
        };
        // chunk-4xa5jtnk.js `il`, with the fallbacks `svt` gives.
        let attachments =
            [("→", 0), ("←", 1), ("backspace", 2), ("esc", 3)].map(|(fallback, at)| {
                keybindings::named(table, ATTACHMENTS[at], Context::Attachments)
                    .unwrap_or_else(|| fallback.to_owned())
            });
        Names {
            accept: select("select:accept", "Enter"),
            previous: select("select:previous", "↑"),
            next: select("select:next", "↓"),
            cancel: select("select:cancel", "Esc"),
            attachments,
        }
    }
}

/// `name to what`, or nothing for a key with no name (chunk-nxhd1es2.js `tt`).
fn hint(name: &str, what: &str) -> Option<String> {
    (!name.is_empty()).then(|| format!("{name} to {what}"))
}
/// The chip of image `number`, as the draft shows it.
fn chip(number: usize) -> String {
    format!("[Image #{number}]")
}
/// The cell where the image row's first chip starts (`svt`, paddingLeft).
const IMAGE_ROW_INDENT: usize = 5;
/// What the answer says of a question's images (chunk-7efwbsvy.js, `Hs`).
const IMAGE_ATTACHED: &str = "(Image attached)";

/// The columns of the option list beside a preview, with the gap after it (`Pde`: width 30 and
/// gap 4).
const LIST: usize = 34;

// chunk-3ng23a62.js, A_s, and chunk-7efwbsvy.js, qWt and gje. Only a full
// preview can be included in the answer. JavaScript measures length in UTF-16.
enum Preview<'a> {
    Missing,
    Withheld,
    Full(&'a str),
}

impl<'a> Preview<'a> {
    fn of(text: &'a str) -> Self {
        if text.encode_utf16().nth(2000).is_some() {
            Self::Withheld
        } else if text.trim().is_empty() {
            Self::Missing
        } else {
            Self::Full(text)
        }
    }

    fn full(self) -> Option<&'a str> {
        match self {
            Self::Full(text) => Some(text),
            _ => None,
        }
    }
}

/// What a key does in the dialog once the bindings profile has read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// The key acts in the dialog as this key.
    Key(Key),
    /// The key is spent.
    Spent,
    /// The Other input's image paste.
    Paste,
    /// An Attachments action on the Other input's images.
    Attachments(&'static str),
}

pub(super) struct Dialog {
    items: Vec<Item>,
    states: Vec<State>,
    page: usize,
    review_focus: usize,
    /// High-water row count for the current width (chunk-668jnpr0.js, `e1`).
    min_height: Cell<(usize, usize)>,
    pub drawn: bool,
    /// Set once the dialog changes page so keys read before that page's frame is published are
    /// dropped instead of deferred to the composer. Ryuzi's own rule until the comparator is
    /// measured for cross-page keys.
    pub page_changed: bool,
    /// The image selected in the focused Other input, while its images are selected
    /// (chunk-mj5w9p1s.js `svt`, `imagesSelected` and `selectedImageIndex`).
    selected_image: Option<usize>,
    /// The last paste number the dialog gave an image or a transcript chip; the composer's next
    /// paste comes after it (question-attachments-120x40.json, after-composer and after-dialog).
    numbered: usize,
    /// The chord the Other input's or the options' keys wait on (chunk-b91r404j.js).
    chords: Chords,
    /// The names the hints give the keys, as the bindings profile binds them.
    names: Names,
    reply: Sender<Answer>,
    /// The screen-reader mode draws the dialog, which then reads its pages as flat lines.
    pub reader: Cell<bool>,
    reading: Reading,
}

/// What the screen-reader mode keeps for the open page: the typed answer, whether Other's input
/// is open, and the message above the answer line; and the review's own prompt (chunk-yvcsrpsf.js,
/// `L$e` for the choices and `U4i` for the review; fixtures/terminal/screen-reader-questions-and-groups-120x40.json).
#[derive(Default)]
struct Reading {
    text: String,
    /// While Other is open, the numbers restored by Escape (empty for single choice).
    other: Option<String>,
    message: Option<String>,
    review: Prompt,
}

fn shown(text: &str) -> std::borrow::Cow<'_, str> {
    web_permission_text(text, false)
}

fn toggle(selected: &mut Vec<usize>, index: usize) {
    if let Some(pos) = selected.iter().position(|&item| item == index) {
        selected.remove(pos);
    } else {
        selected.push(index);
    }
}

impl Dialog {
    pub fn new(items: &[Item], reply: Sender<Answer>) -> Self {
        Self {
            items: items.to_vec(),
            states: vec![State::default(); items.len()],
            page: 0,
            review_focus: 0,
            min_height: Cell::new((0, 0)),
            drawn: false,
            page_changed: false,
            selected_image: None,
            numbered: 0,
            chords: Chords::default(),
            names: Names::of(keybindings::table()),
            reply,
            reader: Cell::new(false),
            reading: Reading::default(),
        }
    }

    /// Whether the focus is on the Other input of a single-choice question that is not in the
    /// preview layout, the input that takes images (chunk-7efwbsvy.js `Hde` gives `svt` the
    /// paste; `Pde`'s notes field takes none).
    fn on_image_input(&self) -> bool {
        self.drawn
            && !self.on_review()
            && !self.previewed(self.page)
            && !self.items[self.page].multi_select
            && self.states[self.page].focus == self.items[self.page].options.len()
    }

    /// What the bindings `table` make of `key`, read at `at`, on a single-choice page whose
    /// options or Other input have the focus (chunk-mj5w9p1s.js `bt` and `svt`;
    /// chunk-b91r404j.js; fixtures/terminal/question-bindings-120x40.json). The options move,
    /// choose and cancel only by the Select context's keys. The Other input reads its arrows,
    /// Ctrl+N and Ctrl+P itself and takes Select's cancel key, Chat's image paste key and, with
    /// images, the Attachments keys, each handler reading the key in its own context, Select's
    /// first. 'Chat about this' reads Ctrl+P as Up. A key of a chord is spent, and Esc that ends a
    /// chord also cancels when it is Select's cancel key. `None`: the key goes on as it is.
    pub fn input_action(&mut self, table: &[Binding], key: Key, at: Instant) -> Option<Route> {
        let page = self
            .items
            .get(self.page)
            .filter(|item| self.drawn && !item.multi_select && !self.previewed(self.page));
        let count = page.map_or(0, |item| item.options.len());
        let focus = self
            .states
            .get(self.page)
            .map_or(usize::MAX, |state| state.focus);
        if page.is_none() || focus > count {
            self.chords.cancel();
            let chat = page.is_some() && focus == count + 1;
            return (chat && key == Key::CtrlP).then_some(Route::Key(Key::Up));
        }
        let decoded = key.decoded()?;
        let on_input = focus == count;
        let selected = self.selected_image.is_some();
        let state = &mut self.states[self.page];
        let (empty, images) = (state.other.is_empty(), !state.images.is_empty());
        let attachments: &[&str] = match (selected, on_input && empty && images) {
            (true, _) => &ATTACHMENTS,
            (false, true) => &["attachments:remove"],
            (false, false) => &[],
        };
        let select: &[&str] = if on_input {
            &["select:cancel"]
        } else {
            &SELECT
        };
        let chat: &[&str] = if on_input { &["chat:imagePaste"] } else { &[] };
        let handlers = [
            (Context::Select, select),
            (Context::Attachments, attachments),
            (Context::Chat, chat),
        ];
        let focused: Vec<Context> = (handlers.iter())
            .filter(|(_, actions)| !actions.is_empty())
            .map(|(context, _)| *context)
            .collect();
        let waiting = self.chords.waiting_at(at);
        match self.chords.press(table, &focused, decoded, at) {
            Resolved::Started => return Some(Route::Spent),
            // Esc ends the chord, and runs the dialog's cancel when that is Esc's binding
            // (chunk-b91r404j.js, the preemptive Escape handlers; both-chord3, reb-chord).
            Resolved::Cancelled if waiting => {
                let cancel = keybindings::lookup(table, &[Context::Select], decoded)
                    == Some("select:cancel");
                return Some(match key == Key::Esc && cancel {
                    true => Route::Key(Key::Esc),
                    false => Route::Spent,
                });
            }
            Resolved::Action {
                action,
                chord: true,
            } => {
                let taken = handlers
                    .iter()
                    .any(|(_, actions)| actions.contains(&action));
                return Some(match taken {
                    true => route(action, &mut state.focus, count),
                    false => Route::Spent,
                });
            }
            _ => {}
        }
        // The question's option list enables printable bindings (chunk-7efwbsvy.js Hde,
        // chunk-mj5w9p1s.js Mi). In Other, j and k stay letters.
        let printable = matches!(decoded.name, Name::Char(_) | Name::Space)
            && !decoded.ctrl
            && !decoded.meta
            && !decoded.super_key;
        for (context, actions) in handlers {
            if on_input && printable && context == Context::Select {
                continue;
            }
            let action = keybindings::lookup(table, &[context], decoded);
            if let Some(action) = action.filter(|action| actions.contains(action)) {
                return Some(route(action, &mut state.focus, count));
            }
        }
        match key {
            // A key the profile took from the options does nothing there; Esc, unless it is
            // Select's cancel key, does nothing anywhere here.
            Key::Up | Key::Down | Key::Enter | Key::CtrlN | Key::CtrlP if !on_input => {
                Some(Route::Spent)
            }
            Key::Esc => Some(Route::Spent),
            // The Other input reads Ctrl+N and Ctrl+P as its arrows, but not while an image is
            // selected, and Ctrl+N passes its images by (def3, ctrln-input; reb-ctrlu2).
            Key::CtrlN | Key::CtrlP if selected => Some(Route::Spent),
            Key::CtrlN if images => {
                state.other_cursor = state.other.len();
                state.focus += 1;
                Some(Route::Spent)
            }
            Key::CtrlN => Some(Route::Key(Key::Down)),
            Key::CtrlP => Some(Route::Key(Key::Up)),
            _ => None,
        }
    }

    /// Gives the dialog's hints the keys `table` binds.
    pub fn set_bindings(&mut self, table: &[Binding]) {
        self.names = Names::of(table);
    }

    /// Adds a pasted image, numbered `number`, to the focused Other input; a selection stays as
    /// it is (question-attachments-120x40.json, two, paste-selected).
    pub fn paste_image(&mut self, number: usize, image: Image) {
        if !self.on_image_input() {
            return;
        }
        let state = &mut self.states[self.page];
        state.first_paste.get_or_insert(number);
        state.images.push((number, image));
        self.numbered = self.numbered.max(number);
    }

    /// Runs an Attachments action in the focused Other input (chunk-mj5w9p1s.js `svt`): next and
    /// previous wrap through two images or more; remove takes the selected image and selects the
    /// one at its place, or the one before when it was the last, and leaves the selection after
    /// the only one; outside the selection it takes the last image; exit leaves the selection. A
    /// dialog that cannot take an answer yet refuses the removal, and the selection stays.
    pub fn attachments(&mut self, action: &str) {
        if !self.on_image_input() {
            return;
        }
        let images = &mut self.states[self.page].images;
        let count = images.len();
        match (action, self.selected_image) {
            ("attachments:next", Some(at)) if count > 1 => {
                self.selected_image = Some((at + 1) % count)
            }
            ("attachments:previous", Some(at)) if count > 1 => {
                self.selected_image = Some((at + count - 1) % count);
            }
            ("attachments:remove", Some(at)) if at < count => {
                images.remove(at);
                self.selected_image = (count > 1).then(|| at.min(count - 2));
            }
            ("attachments:remove", None) => {
                images.pop();
            }
            ("attachments:exit", _) => self.selected_image = None,
            _ => {}
        }
    }

    /// The last paste number the dialog used.
    pub fn numbered(&self) -> usize {
        self.numbered
    }

    /// The cells of the selected image's chip, drawn in inverse video, as its row from the
    /// dialog's first, its first column and their number (question-attachments-120x40.json).
    pub fn chip_inverse(&self, planning: bool) -> Option<(usize, usize, usize)> {
        let at = self.selected_image?;
        if !self.on_image_input() {
            return None;
        }
        let images = &self.states[self.page].images;
        let column = IMAGE_ROW_INDENT
            + (images[..at].iter())
                .map(|(number, _)| chip(*number).len() + 1)
                .sum::<usize>();
        let row = 6 + self.items[self.page].options.len() * 2 + 2 * usize::from(planning);
        Some((row, column, chip(images[at].0).len()))
    }

    /// The row under the Other input of the page's images: their chips, then the hint of the
    /// selection or, with the focus on the input, of the key that selects
    /// (chunk-mj5w9p1s.js `svt`; question-attachments-120x40.json).
    fn image_row(&self) -> Option<String> {
        let state = &self.states[self.page];
        if state.images.is_empty() {
            return None;
        }
        let chips: Vec<String> = state
            .images
            .iter()
            .map(|(number, _)| chip(*number))
            .collect();
        let mut row = format!("{}{}", " ".repeat(IMAGE_ROW_INDENT), chips.join(" "));
        match self.selected_image {
            // The Attachments hints (chunk-mj5w9p1s.js `svt`; question-attachments-120x40.json,
            // question-bindings-120x40.json): next and prev only for two images or more, with no
            // separator between them.
            Some(_) => {
                let [next, previous, remove, exit] = &self.names.attachments;
                let browse: String = [hint(next, "next"), hint(previous, "prev")]
                    .into_iter()
                    .flatten()
                    .collect();
                let hints: Vec<String> = (state.images.len() > 1 && !browse.is_empty())
                    .then_some(browse)
                    .into_iter()
                    .chain(hint(remove, "remove"))
                    .chain(hint(exit, "cancel"))
                    .collect();
                row.push(' ');
                row.push_str(&hints.join(" · "));
            }
            None if state.focus == self.items[self.page].options.len() => {
                row.push_str(" (↓ to select)");
            }
            None => {}
        }
        Some(row)
    }

    /// The keys row under a page of options (chunk-7efwbsvy.js; question-bindings-120x40.json):
    /// on a single choice's options the Select keys are named as the profile binds them; the
    /// Other input and 'Chat about this' read their own arrows and Enter, and 'Chat about this'
    /// its own Esc, so those keep the defaults' names, as a multi-select page does.
    fn footer(&self, count: usize) -> String {
        let multi = self.items[self.page].multi_select;
        let focus = self.states[self.page].focus;
        let names = &self.names;
        let listed = !multi && focus < count;
        let pick = |name: &str, default: &'static str| match listed {
            true => name.to_owned(),
            false => default.to_owned(),
        };
        let navigate = match self.items.len() {
            1 => {
                let keys: Vec<String> = [pick(&names.previous, "↑"), pick(&names.next, "↓")]
                    .into_iter()
                    .filter(|name| !name.is_empty())
                    .collect();
                hint(&keys.join("/"), "navigate")
            }
            _ => Some("Tab/Arrow keys to navigate".into()),
        };
        let cancel = match multi || focus > count {
            true => "Esc",
            false => names.cancel.as_str(),
        };
        let edit = (focus >= count).then(|| format!("ctrl+g to edit in {}", editor_name()));
        [
            hint(&pick(&names.accept, "Enter"), "select"),
            navigate,
            edit,
            hint(cancel, "cancel"),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
    }

    /// The images the answer sends: each question's in the order pasted, the questions in the
    /// order their first image was pasted (chunk-7efwbsvy.js, `Object.values(vo)`).
    fn sent_images(&self) -> Vec<Image> {
        let mut questions: Vec<&State> = self
            .states
            .iter()
            .filter(|s| s.first_paste.is_some())
            .collect();
        questions.sort_by_key(|state| state.first_paste);
        (questions.into_iter())
            .flat_map(|state| state.images.iter().map(|(_, image)| image.clone()))
            .collect()
    }

    fn has_submit_tab(&self) -> bool {
        self.items.len() > 1 || self.items.first().is_some_and(|item| item.multi_select)
    }

    /// Whether "Chat about this" has the focus: the page's options take no pointer then
    /// (fixtures/terminal/option-hover-120x40.json, the chat cases).
    pub fn on_chat(&self) -> bool {
        !self.on_review()
            && !self.previewed(self.page)
            && self.states[self.page].focus > self.last_option()
    }

    /// Whether `option` is the button that ends a page of several choices.
    pub fn is_submit(&self, option: usize) -> bool {
        !self.on_review() && self.items[self.page].multi_select && option == self.last_option()
    }

    /// The last option before "Chat about this", counted as the focus counts them.
    fn last_option(&self) -> usize {
        let item = &self.items[self.page];
        item.options.len() + usize::from(item.multi_select)
    }

    fn on_review(&self) -> bool {
        self.page == self.items.len()
    }

    /// Whether question `index` takes the preview layout: a single choice with an option
    /// preview (chunk-7efwbsvy.js, `Hde`).
    fn previewed(&self, index: usize) -> bool {
        // Hde skips the preview layout and _F omits its annotations in screen-reader mode.
        !self.reader.get()
            && self.items.get(index).is_some_and(|item| {
                !item.multi_select
                    && item
                        .previews
                        .iter()
                        .flatten()
                        .any(|text| !matches!(Preview::of(text), Preview::Missing))
            })
    }

    /// What the dialog adds to the answers of the questions in the preview layout: the chosen
    /// option's preview and the notes.
    fn notes(&self) -> Vec<(String, question::Note)> {
        (0..self.items.len())
            .filter(|&i| self.previewed(i))
            .filter_map(|i| {
                let (item, state) = (&self.items[i], &self.states[i]);
                let preview = state
                    .single
                    .and_then(|o| item.previews.get(o)?.as_deref())
                    .and_then(|text| Preview::of(text).full())
                    .map(str::to_owned);
                let notes = state.notes.trim();
                let notes = (!notes.is_empty()).then(|| notes.to_owned());
                (preview.is_some() || notes.is_some())
                    .then(|| (item.question.clone(), question::Note { preview, notes }))
            })
            .collect()
    }

    fn selection(&self) -> Answer {
        match self.notes() {
            notes if notes.is_empty() => Answer::Selected(self.all_answers()),
            notes => Answer::Annotated(self.all_answers(), notes),
        }
    }

    fn answer_values(&self, index: usize) -> Vec<String> {
        let item = &self.items[index];
        let state = &self.states[index];
        if item.multi_select {
            let mut values: Vec<String> = state
                .selected
                .iter()
                .filter_map(|&i| item.options.get(i).map(|(label, _)| label.clone()))
                .collect();
            if state.other_selected && !state.other.is_empty() {
                values.push(state.other.clone());
            }
            values
        } else {
            match state.single {
                Some(i) if i < item.options.len() => vec![item.options[i].0.clone()],
                // chunk-7efwbsvy.js, `Hs`: the text, and what it says of the question's images.
                Some(_) if !state.images.is_empty() && state.other.is_empty() => {
                    vec![IMAGE_ATTACHED.into()]
                }
                Some(_) if !state.images.is_empty() => {
                    vec![format!("{} {IMAGE_ATTACHED}", state.other)]
                }
                Some(_) if !state.other.trim().is_empty() => vec![state.other.clone()],
                _ if state.notes_only => vec![question::NOTES_ONLY.into()],
                _ => Vec::new(),
            }
        }
    }

    fn answered(&self, index: usize) -> bool {
        !self.answer_values(index).is_empty()
    }

    fn all_answers(&self) -> Vec<(String, Vec<String>)> {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                let values = self.answer_values(i);
                (!values.is_empty()).then(|| (item.question.clone(), values))
            })
            .collect()
    }

    /// The page's frame was written at `now`: it takes keys from then on, and the review's prompt
    /// starts the time in which it refuses them with its first frame. The dialog names none of its
    /// own (chunk-7efwbsvy.js `jde`, chunk-5evxgd5d.js `Ts`).
    pub fn drawn_at(&mut self, now: Instant) {
        self.drawn = true;
        if self.on_review() && self.reading.review.undrawn() {
            self.reading.review = Prompt::drawn(now, WINDOW);
        }
    }

    fn move_to(&mut self, page: usize) {
        self.page = page;
        // Every page change clears the drawn mark so keys read before the new page's frame is
        // written and published are dropped. Ryuzi's own rule until the comparator is measured.
        self.drawn = false;
        self.page_changed = true;
        self.selected_image = None;
        self.reading = Reading::default();
        if let Some(state) = self.states.get_mut(page) {
            state.noting = false;
            state.moved = false;
            state.other_cursor = state.other.len();
        }
        if self.on_review() {
            self.review_focus = 0;
        } else if self.items[page].multi_select {
            self.states[page].focus = 0;
        } else {
            // tests/fixtures/terminal/question-paging-120x40.json: a page answered with free text
            // opens on option 1.
            let count = self.items[page].options.len();
            self.states[page].focus = self.states[page].single.filter(|&i| i < count).unwrap_or(0);
        }
    }

    // chunk-7efwbsvy.js Hde (takesPasteFromOtherRows + onPaste), chunk-mj5w9p1s.js HNo/wTn/bt/svt,
    // chunk-vd2jpngb.js nJn/NI (no length limit or placeholder), chunk-w66j2zem.js IJ/Ve
    // (multi-select), chunk-7efwbsvy.js jde / chunk-5evxgd5d.js Ts (review ignores paste).
    pub fn paste(&mut self, text: &str) {
        if !self.drawn {
            return;
        }
        if self.on_review() {
            if self.reader.get() {
                self.reading.review.paste(Instant::now(), Duration::ZERO);
            }
            return;
        }
        let pasted = normalize_paste(text, false);
        if pasted.is_empty() {
            return;
        }
        if self.reader.get() {
            if self.reading.other.is_some() {
                self.reading.text.push_str(&pasted);
            }
            return;
        }
        // A page in the preview layout has no Other row: only its open notes field takes text.
        if self.previewed(self.page) {
            let state = &mut self.states[self.page];
            if state.noting {
                state.notes.push_str(&pasted);
            }
            return;
        }
        let item = &self.items[self.page];
        let state = &mut self.states[self.page];
        state.focus = item.options.len();
        state.other.insert_str(state.other_cursor, &pasted);
        state.other_cursor += pasted.len();
        if item.multi_select {
            state.other_selected = true;
        }
    }

    fn focus_visible(&self, width: usize, height: usize) -> bool {
        // Review and multi-select keep a fixed pointer except on "Chat about this".
        let pointer = if self.on_review()
            || (self.items[self.page].multi_select
                && self.states[self.page].focus != self.items[self.page].options.len() + 2)
        {
            "❯"
        } else {
            glyphs().pointer
        };
        width > 0
            && super::view::fitted(self.rows(width, None), height)
                .0
                .iter()
                .any(|row| row.starts_with(pointer))
    }

    /// Whether the Other input or, in the preview layout, the notes field has the focus.
    pub fn on_other(&self) -> bool {
        self.drawn
            && !self.on_review()
            && match self.previewed(self.page) {
                true => self.states[self.page].noting,
                false => self.states[self.page].focus == self.items[self.page].options.len(),
            }
    }

    /// Whether `key` answers the page: Enter, or an option's number outside a text field. The
    /// screen-reader mode reads a number as text until Enter. The review's Cancel answers nothing.
    pub fn answers(&self, key: Key) -> bool {
        match key.folded_digit() {
            Key::Enter => !self.on_review() || self.review_focus == 0,
            Key::Char('2') if self.on_review() => false,
            Key::Char('0'..='9') => !self.reader.get() && !self.on_other(),
            _ => false,
        }
    }

    pub fn edit_other(&mut self, console: &mut super::Console) {
        let state = &mut self.states[self.page];
        if state.noting {
            // chunk-7efwbsvy.js, `Pde`: chat:externalEditor edits the notes.
            if let Ok(text) = super::editor::edit_draft(console, &state.notes) {
                state.notes = normalize_paste(&text, false);
            }
            return;
        }
        if let Ok(text) = super::editor::edit_draft(console, &state.other) {
            let edited = normalize_paste(&text, false);
            if edited != state.other {
                state.other = edited;
                state.other_cursor = state.other.len();
                state.other_selected = !state.other.is_empty();
            }
        }
    }

    /// A click on the page's option at `option`, counted as the focus counts them (R65): Other's
    /// input takes the focus, and any other is chosen as Enter on it chooses it. Whether the
    /// dialog ends.
    pub fn click(&mut self, option: usize, width: usize, transcript: &mut Entries) -> bool {
        if self.on_review() {
            self.review_focus = option;
        } else {
            let item = &self.items[self.page];
            let (count, multi) = (item.options.len(), item.multi_select);
            let state = &mut self.states[self.page];
            // A choice of several is taken or left where the focus stays.
            if multi && option < count {
                toggle(&mut state.selected, option);
                return false;
            }
            state.focus = option;
            self.selected_image = None;
            if option == count {
                return false;
            }
        }
        // The option was drawn under the click, also when a dialog scrolled up shows it and its
        // end, which `focus_visible` looks at, does not.
        let whole = (width, usize::from(u16::MAX));
        self.key(Key::Enter, whole, transcript)
    }

    /// [`Self::press`] for a key read now that nothing of its write follows.
    pub fn key(&mut self, key: Key, size: (usize, usize), transcript: &mut Entries) -> bool {
        let press = Press {
            read: Instant::now(),
            late: Duration::ZERO,
            more: false,
        };
        self.press(key, press, size, transcript)
    }

    #[expect(
        clippy::cognitive_complexity,
        reason = "What a key does in a question dialog depends on the page, the focused row, the Other input and a selected image."
    )]
    pub fn press(
        &mut self,
        key: Key,
        press: Press,
        (width, height): (usize, usize),
        transcript: &mut Entries,
    ) -> bool {
        if self.reader.get() && self.drawn {
            return self.reader_key(key, press, transcript);
        }
        // chunk-7efwbsvy.js, `Pde`: Esc in the notes field closes it.
        if key == Key::Esc && self.drawn && self.on_other() && self.previewed(self.page) {
            self.states[self.page].noting = false;
            return false;
        }
        if matches!(key, Key::Esc | Key::CtrlC) {
            return self.finish(Answer::No, transcript);
        }
        if !self.drawn {
            return false;
        }
        if !self.on_review() && self.previewed(self.page) {
            return self.preview_key(key, transcript);
        }
        if self.on_review() {
            let key = match key.folded_digit() {
                Key::Char(c @ ('1' | '2')) => {
                    self.review_focus = c as usize - '1' as usize;
                    Key::Enter
                }
                _ => key,
            };
            match key {
                Key::Down => self.review_focus = (self.review_focus + 1).min(1),
                Key::Up => self.review_focus = self.review_focus.saturating_sub(1),
                Key::Left | Key::BackTab if self.page > 0 => self.move_to(self.page - 1),
                Key::Enter if !self.focus_visible(width, height) => {}
                Key::Enter if self.review_focus == 0 => {
                    return self.finish(self.selection(), transcript);
                }
                Key::Enter => return self.finish(Answer::No, transcript),
                _ => {}
            }
            return false;
        }
        // chunk-mj5w9p1s.js, the option list's key handler on the Other input: while an image is
        // selected Up leaves the selection and the input, which has no focus, takes no other key;
        // Down with images selects the last one (question-attachments-120x40.json).
        if self.on_image_input() {
            let images = self.states[self.page].images.len();
            if self.selected_image.is_some() {
                if key == Key::Up {
                    self.selected_image = None;
                }
                return false;
            }
            if key == Key::Down && images > 0 {
                self.selected_image = Some(images - 1);
                return false;
            }
        }
        let count = self.items[self.page].options.len();
        let multi = self.items[self.page].multi_select;
        let max_focus = if multi { count + 2 } else { count + 1 };
        // Other's input takes a full-width digit as typed; anywhere else it numbers a row.
        let key = if self.on_other() {
            key
        } else {
            key.folded_digit()
        };
        let key = match key {
            // chunk-w66j2zem.js `Ve`: on a choice of several, a digit takes or leaves the box of
            // its number, Other's too, and the focus stays. Its list is off on 'Chat about this',
            // where only that row's number acts (chunk-7efwbsvy.js `Hde`), as it does on an
            // option; the submit row still holds Other's input, which takes no digit
            // (question-digit-toggles-120x40.json).
            Key::Char(c @ '0'..='9') if multi && !self.on_other() => {
                let number = usize::from(c as u8 - b'0');
                let focus = self.states[self.page].focus;
                if number == count + 2 && focus != count + 1 {
                    self.states[self.page].focus = max_focus;
                    Key::Enter
                } else {
                    let state = &mut self.states[self.page];
                    if focus < count && (1..=count).contains(&number) {
                        toggle(&mut state.selected, number - 1);
                    } else if focus < count && number == count + 1 {
                        state.other_selected = !state.other_selected;
                    }
                    return false;
                }
            }
            // Of one choice, a number acts like Enter. Other just takes focus, then digits are text.
            Key::Char(c @ '1'..='9') if !multi && !self.on_other() => {
                let index = c as usize - '1' as usize;
                if index > max_focus {
                    return false;
                }
                self.states[self.page].focus = index;
                if index == count {
                    return false;
                }
                Key::Enter
            }
            _ => key,
        };
        let focus = self.states[self.page].focus;
        let in_other = focus == count;
        // Leaving Other with Up or Down moves its cursor to that end of the text.
        // Returning from another option keeps it there (question-attachments-120x40.json,
        // revisit down-other and none up-text; of several choices,
        // prompt-option-clicks-120x40.json, multi-other-typed-keys). Leaving image selection
        // above does neither.
        if in_other {
            let state = &mut self.states[self.page];
            match key {
                Key::Up => state.other_cursor = 0,
                Key::Down => state.other_cursor = state.other.len(),
                _ => {}
            }
        }
        match key {
            Key::Down if focus < max_focus => self.states[self.page].focus += 1,
            // question-paging-120x40.json, paging-up-top: Up on option 1 focuses the free-text row.
            Key::Up if focus == 0 && self.items.len() > 1 => self.states[self.page].focus = count,
            Key::Up => self.states[self.page].focus = focus.saturating_sub(1),
            Key::Tab if multi && in_other => self.states[self.page].focus += 1,
            Key::BackTab if multi && in_other => self.states[self.page].focus -= 1,
            Key::Left | Key::BackTab if !in_other && self.has_submit_tab() && self.page > 0 => {
                self.move_to(self.page - 1);
            }
            Key::Right | Key::Tab
                if !in_other && self.has_submit_tab() && self.page < self.items.len() =>
            {
                self.move_to(self.page + 1);
            }
            Key::Meta('b') if in_other => {
                let state = &mut self.states[self.page];
                state.other_cursor =
                    super::draft::previous_word_start(&state.other[..state.other_cursor]);
            }
            Key::Meta('f') if in_other => {
                let state = &mut self.states[self.page];
                state.other_cursor +=
                    super::draft::next_word_end(&state.other[state.other_cursor..]);
            }
            Key::Char(c) if in_other => {
                let state = &mut self.states[self.page];
                state.other.insert(state.other_cursor, c);
                state.other_cursor += c.len_utf8();
                if multi {
                    state.other_selected = !state.other.is_empty();
                }
            }
            Key::Backspace if in_other => {
                let state = &mut self.states[self.page];
                if let Some(c) = state.other[..state.other_cursor].chars().next_back() {
                    state.other_cursor -= c.len_utf8();
                    state.other.remove(state.other_cursor);
                }
                if multi {
                    state.other_selected = !state.other.is_empty();
                } else if state.single == Some(count) && state.other.trim().is_empty() {
                    state.single = None;
                }
            }
            Key::Char(' ') if multi && focus < count => {
                toggle(&mut self.states[self.page].selected, focus);
            }
            Key::Enter if !self.focus_visible(width, height) => {}
            Key::Enter if focus == max_focus => {
                return self.finish(Answer::Chat(self.all_answers()), transcript);
            }
            Key::Enter if multi => {
                if focus < count {
                    toggle(&mut self.states[self.page].selected, focus);
                } else if in_other {
                    // chunk-w66j2zem.js, Ve (handleKeyDown -> se): Enter on the input row bubbles
                    // past svt/lOr (onSubmit is Wt no-op, preventDefault only) and toggles
                    // "__other__" in selectedValues; Hde omits unchecked or empty Other text.
                    let state = &mut self.states[self.page];
                    state.other_selected = !state.other_selected;
                } else {
                    self.move_to(self.page + 1);
                }
            }
            Key::Enter
                if in_other
                    && self.states[self.page].other.trim().is_empty()
                    && self.states[self.page].images.is_empty() => {}
            Key::Enter => {
                self.states[self.page].single = Some(focus);
                if !self.has_submit_tab() {
                    return self.finish(Answer::Selected(self.all_answers()), transcript);
                }
                self.move_to(self.page + 1);
            }
            _ => {}
        }
        false
    }

    /// A key on a page in the preview layout (chunk-7efwbsvy.js, `Pde`, its `onKeyDown` and the
    /// notes field's `onSubmit`; tests/fixtures/terminal/question-preview-format-120x40.json):
    /// Up and Down move between the options and "Chat about this", a digit focuses its option,
    /// Enter chooses the focused one and n opens the notes field. Enter in the notes field closes
    /// it and chooses the focused option when the focus moved, else answers again with the chosen
    /// one, else answers with the notes alone.
    fn preview_key(&mut self, key: Key, transcript: &mut Entries) -> bool {
        let count = self.items[self.page].options.len();
        let tabs = self.has_submit_tab();
        let state = &mut self.states[self.page];
        let focus = state.focus;
        if state.noting {
            match key {
                Key::Enter => {
                    state.noting = false;
                    let noted = !state.notes.trim().is_empty();
                    if noted && state.moved {
                        return self.choose(focus, transcript);
                    }
                    if let Some(chosen) = state.single {
                        return self.choose(chosen, transcript);
                    }
                    if noted {
                        state.notes_only = true;
                        return self.advance(transcript);
                    }
                }
                Key::Char(c) => state.notes.push(c),
                Key::Backspace => {
                    state.notes.pop();
                }
                _ => {}
            }
            return false;
        }
        if focus == count {
            match key {
                Key::Up | Key::CtrlP => state.focus = count - 1,
                Key::Enter => return self.finish(Answer::Chat(self.all_answers()), transcript),
                _ => {}
            }
            return false;
        }
        match key.folded_digit() {
            Key::Up | Key::CtrlP if focus > 0 => {
                state.focus -= 1;
                state.moved = true;
            }
            Key::Down | Key::CtrlN if focus + 1 == count => state.focus = count,
            Key::Down | Key::CtrlN => {
                state.focus += 1;
                state.moved = true;
            }
            Key::Enter => return self.choose(focus, transcript),
            Key::Char('n') => state.noting = true,
            Key::Char(c @ '1'..='9') => {
                let index = c as usize - '1' as usize;
                if index < count {
                    state.moved |= index != focus;
                    state.focus = index;
                }
            }
            Key::Left | Key::BackTab if tabs && self.page > 0 => self.move_to(self.page - 1),
            Key::Right | Key::Tab if tabs && self.page < self.items.len() => {
                self.move_to(self.page + 1);
            }
            _ => {}
        }
        false
    }

    /// The flat lines of the open page in the screen-reader mode, and the caret's column on the
    /// last of them: the questions' headers
    /// with the answered ones marked, the question quoted, each choice with its number and
    /// description, Other and "Chat about this", any message, then the answer line with what was
    /// typed; the review reads each answer and asks y or n (chunk-7efwbsvy.js, `Hde`'s heading;
    /// chunk-yvcsrpsf.js, `L$e` and `U4i`; screen-reader-questions-and-groups-120x40.json).
    pub fn reader_lines(&self) -> (Vec<String>, usize) {
        let headers: Vec<String> = (self.items.iter().enumerate())
            .map(|(index, item)| {
                let header = match item.header.is_empty() {
                    true => format!("Q{}", index + 1),
                    false
                        if item.header.contains(',')
                            || item.header.to_ascii_lowercase().contains("answered") =>
                    {
                        serde_json::to_string(&shown(&item.header)).unwrap()
                    }
                    false => shown(&item.header).into_owned(),
                };
                match self.answered(index) {
                    true => format!("{header} (answered)"),
                    false => header,
                }
            })
            .collect();
        let heading = match self.items.len() {
            1 => "Question",
            _ => "Questions",
        };
        let mut lines = vec![format!("{heading}: {}", headers.join(", "))];
        let quoted = |text: &str| -> Vec<String> {
            shown(text)
                .lines()
                .map(|line| format!("> {line}"))
                .collect()
        };
        let answer = if self.on_review() {
            lines.push("Review your answers".into());
            for (index, item) in self.items.iter().enumerate() {
                let values = self.answer_values(index);
                if !values.is_empty() {
                    lines.extend(quoted(&item.question));
                    let value = question::format_answer(item, &values);
                    lines.push(format!("→ {}", shown(&value)));
                }
            }
            let (asked, caret) = self.reading.review.lines("Submit answers", "Cancel");
            lines.extend(asked);
            return (lines, caret);
        } else {
            let item = &self.items[self.page];
            lines.extend(quoted(&item.question));
            for (index, (label, description)) in item.options.iter().enumerate() {
                lines.push(match description.trim().is_empty() {
                    true => format!("{}. {}", index + 1, shown(label)),
                    false => format!("{}. {} — {}", index + 1, shown(label), shown(description)),
                });
            }
            let count = item.options.len();
            lines.push(format!("{}. Other", count + 1));
            if !item.multi_select {
                lines.push(format!("{}. Chat about this", count + 2));
            }
            match self.reading.other {
                Some(_) => format!(
                    "Enter text for option {} (Other), or Escape for the list: ",
                    count + 1
                ),
                None if item.multi_select => {
                    let action = if self.page + 1 == self.items.len() {
                        "Submit"
                    } else {
                        "Next"
                    };
                    format!(
                        "Select with numbers [1-{}] (comma- or space-separated for several). Then Enter to {action} or Escape to cancel: ",
                        count + 1
                    )
                }
                None => format!(
                    "Select with numbers [1-{}]. Then Enter to submit or Escape to cancel: ",
                    count + 2
                ),
            }
        };
        lines.extend(self.reading.message.clone());
        let caret = wrap::cells(&answer) + wrap::cells(&self.reading.text);
        lines.push(
            format!("{answer}{}", self.reading.text)
                .trim_end()
                .to_owned(),
        );
        (lines, caret)
    }

    /// A key on a page read as flat lines. On the choices digits gather on the answer line until
    /// Enter, which chooses that number or names it as no option; other characters and an empty
    /// Enter do nothing, and a digit takes the message away. Other's number opens its input,
    /// which takes any character, asks for text on an empty Enter and returns to the list on
    /// Escape; Escape on the list declines. The review takes any characters and answers y or n
    /// (chunk-yvcsrpsf.js, `L$e` and `U4i`; screen-reader-questions-and-groups-120x40.json).
    fn reader_key(&mut self, key: Key, press: Press, transcript: &mut Entries) -> bool {
        let reading = &mut self.reading;
        if self.page == self.items.len() {
            let answer = match key {
                Key::CtrlC => Some(false),
                // Nothing read before the page was on the screen answers it.
                _ if reading.review.unseen_at(press.read) => None,
                key => reading.review.key(key, press),
            };
            return match answer {
                Some(true) => self.finish(self.selection(), transcript),
                Some(false) => self.finish(Answer::No, transcript),
                None => false,
            };
        }
        let count = self.items[self.page].options.len();
        let multi = self.items[self.page].multi_select;
        let total = count + 2;
        // The answer line takes the folded digit (chunk-yvcsrpsf.js), Other's input the typed one.
        let key = match reading.other {
            None => key.folded_digit(),
            Some(_) => key,
        };
        match key {
            Key::Esc | Key::CtrlC if reading.other.is_some() => {
                reading.text = reading.other.take().unwrap();
            }
            Key::Esc | Key::CtrlC => return self.finish(Answer::No, transcript),
            Key::Backspace | Key::Delete => {
                reading.text.pop();
            }
            Key::Char(c) if reading.other.is_some() => reading.text.push(c),
            Key::Char(c) if c.is_ascii_digit() || multi && matches!(c, ',' | ' ') => {
                reading.message = None;
                reading.text.push(c);
            }
            Key::Enter if reading.other.is_some() && reading.text.is_empty() => {
                reading.message = Some("Enter some text, or Escape for the list.".into());
            }
            Key::Enter if multi => return self.reader_multi(count, transcript),
            Key::Enter if reading.other.is_some() => {
                self.states[self.page].other = std::mem::take(&mut reading.text);
                return self.choose(count, transcript);
            }
            Key::Enter if reading.text.is_empty() => {}
            Key::Enter => {
                let text = std::mem::take(&mut reading.text);
                match text.parse::<usize>() {
                    Ok(number) if (1..=count).contains(&number) => {
                        return self.choose(number - 1, transcript);
                    }
                    Ok(number) if number == count + 1 => {
                        reading.other = Some(String::new());
                        self.states[self.page].other.clear();
                    }
                    Ok(number) if number == total => {
                        return self.finish(Answer::Chat(self.all_answers()), transcript);
                    }
                    _ => {
                        reading.message = Some(format!(
                            "\"{text}\" isn't an option. Enter a number between 1 and {total}."
                        ));
                    }
                }
            }
            _ => {}
        }
        false
    }

    /// YHs (chunk-yvcsrpsf.js) keeps the first occurrence of each number, then
    /// appends Other's text. Escape in Other restores the uncommitted list.
    fn reader_multi(&mut self, count: usize, transcript: &mut Entries) -> bool {
        let reading = &mut self.reading;
        let text = std::mem::take(&mut reading.text);
        let numbers = reading.other.as_deref().unwrap_or(&text).trim();
        let mut selected = Vec::new();
        let mut other = false;
        for token in numbers.split([',', ' ']).filter(|s| !s.is_empty()) {
            match token.parse::<usize>() {
                Ok(n) if n == count + 1 => other = true,
                Ok(n) if (1..=count).contains(&n) => {
                    if !selected.contains(&(n - 1)) {
                        selected.push(n - 1);
                    }
                }
                _ => {
                    reading.message = Some(format!(
                        "\"{token}\" isn't an option. Enter numbers between 1 and {}, comma- or space-separated.",
                        count + 1
                    ));
                    return false;
                }
            }
        }
        if other && reading.other.is_none() {
            reading.other = Some(numbers.to_owned());
            return false;
        }
        let state = &mut self.states[self.page];
        state.selected = selected;
        state.other_selected = other;
        if other {
            state.other = text;
        }
        self.advance(transcript)
    }

    fn choose(&mut self, option: usize, transcript: &mut Entries) -> bool {
        self.states[self.page].single = Some(option);
        self.advance(transcript)
    }

    /// Takes the page's answer: the dialog ends when it has no Submit tab, else the next page
    /// opens.
    fn advance(&mut self, transcript: &mut Entries) -> bool {
        if !self.has_submit_tab() {
            return self.finish(self.selection(), transcript);
        }
        self.move_to(self.page + 1);
        false
    }

    fn finish(&mut self, answer: Answer, transcript: &mut Entries) -> bool {
        let images = match &answer {
            Answer::Selected(_) | Answer::Annotated(..) => self.sent_images(),
            _ => Vec::new(),
        };
        match &answer {
            Answer::Selected(answers) | Answer::Annotated(answers, _) => {
                // Each sent image's chip, numbered on from the Session's pastes
                // (question-attachments-120x40.json, keep2 and after-dialog).
                let first = self.numbered + 1;
                self.numbered += images.len();
                let chips = (first..=self.numbered).map(chip).collect();
                transcript.extend(answered(&self.items, chips, |item| {
                    let (_, values) =
                        (answers.iter()).find(|(q, v)| q == &item.question && !v.is_empty())?;
                    Some(question::format_answer(item, values))
                }));
            }
            _ => transcript.push(declined(&self.items)),
        }
        let answer = match images.is_empty() {
            true => answer,
            false => Answer::Pasted(Box::new(answer), images),
        };
        let _ = self.reply.send(answer);
        true
    }

    /// The questions, their options and the options' previews, as they were asked.
    pub fn texts(&self) -> impl Iterator<Item = String> + '_ {
        self.items.iter().flat_map(|item| {
            let options = item
                .options
                .iter()
                .flat_map(|(label, about)| [label, about]);
            std::iter::once(&item.question)
                .chain(options)
                .chain(item.previews.iter().flatten())
                .cloned()
        })
    }

    pub fn cursor(&self, width: usize, planning: bool) -> Option<(usize, usize)> {
        if self.on_review() {
            return None;
        }
        let item = &self.items[self.page];
        let state = &self.states[self.page];
        if self.previewed(self.page) {
            // After the notes, on the row below the preview's box and a blank one.
            return state.noting.then(|| {
                let notes = LIST + "Notes: ".len() + wrap::cells(&shown(&state.notes));
                (6 + self.preview_box(width).len() + 1, notes)
            });
        }
        let count = item.options.len();
        if self.selected_image.is_some() && state.other.is_empty() {
            return None;
        }
        (state.focus == count).then(|| {
            let prefix = if item.multi_select { 9 } else { 5 };
            (
                5 + count * 2 + 2 * usize::from(planning),
                prefix + wrap::cells(&shown(&state.other[..state.other_cursor])),
            )
        })
    }

    fn tab_bar(&self) -> String {
        if !self.has_submit_tab() {
            return format!(
                " {} {}",
                glyphs().checkbox_off,
                shown(&self.items[0].header)
            );
        }
        let mut bar = String::from("← ");
        for (i, item) in self.items.iter().enumerate() {
            let mark = match self.answered(i) {
                true => glyphs().checkbox_on,
                false => glyphs().checkbox_off,
            };
            let header = shown(&item.header);
            if header.is_empty() {
                bar.push_str(&format!(" {mark} Q{} ", i + 1));
            } else {
                bar.push_str(&format!(" {mark} {header} "));
            }
        }
        bar.push_str(&format!(" {} Submit  →", glyphs().tick));
        bar
    }

    /// The box of the focused option's preview, or of the last option's while "Chat about this"
    /// has the focus (chunk-7efwbsvy.js, `Pde` and `vje`): as wide as the widest line of every
    /// preview in the dialog, 40 cells at least, and the room right of the option list at most,
    /// where a longer line wraps.
    fn preview_box(&self, width: usize) -> Vec<String> {
        let item = &self.items[self.page];
        let focus = self.states[self.page].focus.min(item.options.len() - 1);
        let room = width.saturating_sub(LIST);
        let preview = item.previews.get(focus).and_then(Option::as_deref);
        let lines = match preview.map_or(Preview::Missing, Preview::of) {
            Preview::Full(text) => markdown::preview(text),
            Preview::Withheld => vec![
                "(can't show the full preview · compare the labels and descriptions instead)"
                    .to_owned(),
            ],
            Preview::Missing => vec!["No preview available".to_owned()],
        };
        let lines: Vec<String> = lines
            .into_iter()
            .flat_map(
                |line| match wrap::cells(&line) > room.saturating_sub(4).max(1) {
                    true => wrap::graphemes(&line, room.saturating_sub(4).max(1)),
                    false => vec![line],
                },
            )
            .collect();
        let widest = (self.items.iter())
            .flat_map(|item| item.previews.iter().flatten())
            .filter_map(|text| Preview::of(text).full())
            .flat_map(markdown::preview)
            .chain(lines.iter().cloned())
            .map(|line| wrap::cells(&line))
            .fold(40, usize::max);
        let outer = (widest + 4).min(room).max(4);
        let rule = "─".repeat(outer - 2);
        let mut rows = vec![format!("┌{rule}┐")];
        for line in lines {
            let pad = (outer - 4).saturating_sub(wrap::cells(&line));
            rows.push(format!("│ {line}{} │", " ".repeat(pad)));
        }
        rows.push(format!("└{rule}┘"));
        rows
    }

    /// A page in the preview layout (chunk-7efwbsvy.js, `Pde`;
    /// tests/fixtures/terminal/question-preview-format-120x40.json): the options' labels with
    /// the focused option's preview and the notes beside them, then "Chat about this" without a
    /// number and the hint.
    fn preview_rows(&self, width: usize) -> Vec<String> {
        let item = &self.items[self.page];
        let state = &self.states[self.page];
        let count = item.options.len();
        let rule = "─".repeat(width);
        // `Pde` starts with a blank row (marginTop: 1).
        let mut rows = vec![
            String::new(),
            rule.clone(),
            self.tab_bar(),
            String::new(),
            shown(&item.question).into_owned(),
            String::new(),
        ];
        let list: Vec<String> = (item.options.iter().enumerate())
            .map(|(i, (label, _))| {
                let pointer = focused_mark(i == state.focus, glyphs().pointer);
                let tick = match state.single == Some(i) {
                    true => format!(" {}", glyphs().tick),
                    false => String::new(),
                };
                format!("{pointer} {}. {}{tick}", i + 1, shown(label))
            })
            .collect();
        let notes = match (state.noting, state.notes.is_empty()) {
            (true, true) => "Add notes on this design…",
            (false, true) => "press n to add notes",
            _ => &state.notes,
        };
        let mut beside = self.preview_box(width);
        beside.push(String::new());
        beside.push(format!("Notes: {}", shown(notes)));
        for at in 0..list.len().max(beside.len()) {
            let left = list.get(at).map_or("", String::as_str);
            rows.push(match beside.get(at).filter(|row| !row.is_empty()) {
                Some(right) => {
                    let pad = LIST.saturating_sub(wrap::cells(left));
                    format!("{left}{}{right}", " ".repeat(pad))
                }
                None => left.to_owned(),
            });
        }
        rows.push(String::new());
        rows.push(rule);
        let pointer = focused_mark(state.focus == count, glyphs().pointer);
        rows.push(format!("{pointer} Chat about this"));
        rows.push(String::new());
        let mut hint = "Enter to select · ↑/↓ to navigate · n to add notes".to_owned();
        if self.items.len() > 1 {
            hint.push_str(" · Tab to switch questions");
        }
        if state.noting {
            hint.push_str(&format!(" · ctrl+g to edit in {}", editor_name()));
        }
        rows.push(format!("{hint} · Esc to cancel"));
        rows
    }

    pub fn rows(&self, width: usize, plan: Option<&std::path::Path>) -> Vec<String> {
        self.rows_in(width, plan, None, &mut Options::default())
    }

    /// The rows as [`Dialog::rows`] draws them, in a pane of `pane` rows when the frame is the
    /// fullscreen one, and the cells of each option in `options`.
    #[expect(
        clippy::cognitive_complexity,
        reason = "Draws the review, preview or option page, notes the clickable cells of the review and option pages, and keeps the height of the pages before it."
    )]
    pub fn rows_in(
        &self,
        width: usize,
        plan: Option<&std::path::Path>,
        pane: Option<usize>,
        options: &mut Options,
    ) -> Vec<String> {
        // The row pushed next.
        let next = |rows: &[String]| rows.len()..rows.len() + 1;
        let rule = "─".repeat(width);
        let mut rows = Vec::new();
        if self.on_review() {
            // chunk-7efwbsvy.js, jde: marginTop: 1 above the review border.
            rows.push(String::new());
            rows.push(rule);
            rows.push(self.tab_bar());
            rows.push(String::new());
            rows.push("Review your answers".into());
            rows.push(String::new());
            if !(0..self.items.len()).all(|i| self.answered(i)) {
                rows.push("⚠ Some questions are unanswered".into());
                rows.push(String::new());
            }
            let mut any = false;
            for (i, item) in self.items.iter().enumerate() {
                let values = self.answer_values(i);
                if !values.is_empty() {
                    any = true;
                    let text = question::format_answer(item, &values);
                    rows.push(format!(" ● {}", shown(&item.question)));
                    rows.push(format!("   → {}", shown(&text)));
                }
            }
            if any {
                rows.push(String::new());
            }
            let p0 = if self.review_focus == 0 { '❯' } else { ' ' };
            let p1 = if self.review_focus == 1 { '❯' } else { ' ' };
            let list = rows.len();
            options.add(next(&rows), 0..width, 0);
            rows.push(format!("{p0} 1. Submit answers"));
            options.add(next(&rows), 0..width, 1);
            rows.push(format!("{p1} 2. Cancel"));
            options.end_with(&rows[list..]);
        } else if self.previewed(self.page) {
            // No click reaches the options beside a preview.
            rows.extend(self.preview_rows(width));
        } else {
            let item = &self.items[self.page];
            let state = &self.states[self.page];
            if let Some(path) = plan {
                rows.push(rule.clone());
                rows.push(format!("Planning: {}", shown(&path.to_string_lossy())));
            }
            rows.extend([
                rule.clone(),
                self.tab_bar(),
                String::new(),
                shown(&item.question).into_owned(),
                String::new(),
            ]);
            let count = item.options.len();
            let list = rows.len();
            if item.multi_select {
                for (i, (label, description)) in item.options.iter().enumerate() {
                    let pointer = if i == state.focus { '❯' } else { ' ' };
                    let mark = if state.selected.contains(&i) {
                        '✔'
                    } else {
                        ' '
                    };
                    // Unlike an option of a one-choice question, it takes clicks on its
                    // description too.
                    options.add(rows.len()..rows.len() + 2, 0..width, i);
                    rows.push(format!("{pointer} {}. [{mark}] {}", i + 1, shown(label)));
                    rows.push(format!("         {}", shown(description)));
                }
                let pointer = if count == state.focus { '❯' } else { ' ' };
                let mark = if state.other_selected { '✔' } else { ' ' };
                let other = if state.other.is_empty() {
                    "Type something"
                } else {
                    &state.other
                };
                options.add(next(&rows), 0..width, count);
                rows.push(format!(
                    "{pointer} {}. [{mark}] {}",
                    count + 1,
                    shown(other)
                ));
                let pointer = if count + 1 == state.focus { '❯' } else { ' ' };
                let button = if self.page + 1 == self.items.len() {
                    "Submit"
                } else {
                    "Next"
                };
                options.add(next(&rows), 0..width, count + 1);
                rows.push(format!("{pointer}    {button}"));
                options.end_with(&rows[list..]);
                rows.push(rule);
                // No click reaches "Chat about this".
                let pointer = focused_mark(count + 2 == state.focus, glyphs().pointer);
                rows.push(format!("{pointer} {}. Chat about this", count + 2));
            } else {
                for (i, (label, description)) in item.options.iter().enumerate() {
                    let pointer = focused_mark(i == state.focus, glyphs().pointer);
                    let tick = match state.single == Some(i) {
                        true => format!(" {}", glyphs().tick),
                        false => String::new(),
                    };
                    options.add(next(&rows), 0..width, i);
                    rows.push(format!("{pointer} {}. {}{tick}", i + 1, shown(label)));
                    rows.push(format!("     {}", shown(description)));
                }
                let pointer = focused_mark(count == state.focus, glyphs().pointer);
                let tick = match state.single == Some(count) && !state.other.trim().is_empty() {
                    // question-attachments-120x40.json, revisit2 back-other: the focused input
                    // draws its cursor cell after the text.
                    true if count == state.focus => format!("  {}", glyphs().tick),
                    true => format!(" {}", glyphs().tick),
                    false => String::new(),
                };
                let other = if state.other.is_empty() {
                    "Type something."
                } else {
                    &state.other
                };
                options.add(next(&rows), 0..width, count);
                rows.push(format!("{pointer} {}. {}{tick}", count + 1, shown(other)));
                rows.extend(self.image_row());
                options.end_with(&rows[list..]);
                rows.push(rule);
                let pointer = focused_mark(count + 1 == state.focus, glyphs().pointer);
                rows.push(format!("{pointer} {}. Chat about this", count + 2));
            }
            rows.push(String::new());
            rows.push(self.footer(count));
        }
        let (last_width, prev) = self.min_height.get();
        let min_height = if last_width == width {
            prev.max(rows.len())
        } else {
            rows.len()
        };
        self.min_height.set((width, min_height));
        // chunk-668jnpr0.js, `e1` with `maxRows` one less than the rows the dialog's pane has
        // (chunk-7efwbsvy.js, `Mqe`, `Zd`): the fullscreen pane is half the screen
        // (fixtures/terminal/tall-draft-footer.json), so a page after a taller one keeps at most
        // that many rows (question-preview-format-120x40.json, revisit, plain after grid).
        let floor = match pane {
            Some(pane) => min_height.min(pane.saturating_sub(1)),
            None => min_height,
        };
        rows.resize(rows.len().max(floor), String::new());
        rows
    }
}

/// What the questions `items` leave once the user answered them, each with its `answer`, with the
/// `chips` of the images he pasted; none when he gave neither.
pub(super) fn answered(
    items: &[Item],
    chips: Vec<String>,
    answer: impl Fn(&Item) -> Option<String>,
) -> Option<Entry> {
    let row = |item: &Item| {
        Some(format!(
            "· {} → {}",
            shown(&item.question),
            shown(&answer(item)?)
        ))
    };
    let result: Vec<String> = items.iter().filter_map(row).chain(chips).collect();
    (!result.is_empty()).then(|| Entry::Answered {
        row: "● Answered Ryuzi's questions:".into(),
        result,
    })
}

/// What the questions `items` leave once the user declined to answer them.
pub(super) fn declined(items: &[Item]) -> Entry {
    let row = |item: &Item| {
        let labels = item.options.iter().map(|(label, _)| shown(label));
        let labels = labels.collect::<Vec<_>>().join(" / ");
        format!("· {} ({labels})", shown(&item.question))
    };
    Entry::Answered {
        row: "● Declined to answer Ryuzi's questions:".into(),
        result: items.iter().map(row).collect(),
    }
}

pub(super) fn error(report: &Report, content: &str, transcript: &mut Entries) {
    let reason = match report {
        // chunk-kg3gryd5.js, `yE`: a refusal that is no input validation error shows its text,
        // as an HTML preview that is no fragment does (question-preview-format-120x40.json).
        Report::Refused => {
            let text = content.trim_start_matches("<tool_use_error>");
            let text = text.trim_end_matches("</tool_use_error>").trim();
            match text.starts_with("InputValidationError: ") {
                true => "Invalid tool parameters".into(),
                false => format!("Error: {text}"),
            }
        }
        Report::Denied => format!("Error: {}.", content.split('.').next().unwrap_or(content)),
        _ => return,
    };
    transcript.push(Entry::Refusal(reason));
}

/// `glyph` on the focused row, a space of the same width on the others.
fn focused_mark(focused: bool, glyph: &'static str) -> &'static str {
    match focused {
        true => glyph,
        false => " ",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn sample_items() -> Vec<Item> {
        vec![
            Item {
                header: "Color".into(),
                question: "Which color?".into(),
                options: vec![
                    ("Red".into(), "Red option".into()),
                    ("Blue".into(), "Blue option".into()),
                ],
                previews: Vec::new(),
                multi_select: false,
            },
            Item {
                header: "Parts".into(),
                question: "Which parts?".into(),
                options: vec![
                    ("A".into(), "A option".into()),
                    ("B".into(), "B option".into()),
                    ("C".into(), "C option".into()),
                ],
                previews: Vec::new(),
                multi_select: true,
            },
            Item {
                header: "Size".into(),
                question: "Which size?".into(),
                options: vec![
                    ("Small".into(), "Small option".into()),
                    ("Large".into(), "Large option".into()),
                ],
                previews: Vec::new(),
                multi_select: false,
            },
        ]
    }

    /// A dialog the screen-reader mode drew, with `items`.
    fn read_dialog(items: Vec<Item>) -> (Dialog, mpsc::Receiver<Answer>) {
        let (tx, rx) = mpsc::channel();
        let dialog = Dialog::new(&items, tx);
        dialog.reader.set(true);
        (dialog, rx)
    }

    /// The flat lines' last line, the answer line, and the caret's column on it.
    fn answer_line(dialog: &Dialog) -> (String, usize) {
        let (lines, caret) = dialog.reader_lines();
        (lines.last().unwrap().clone(), caret)
    }

    const SELECT: &str = "Select with numbers [1-4]. Then Enter to submit or Escape to cancel:";

    /// fixtures/terminal/screen-reader-questions-and-groups-120x40.json, question and refusals:
    /// the flat question takes digits on its answer line until Enter, answers nothing on the
    /// first digit, names a refused number until the next digit, and ignores a stray letter and
    /// an empty Enter.
    #[test]
    fn the_screen_reader_mode_gathers_digits_until_enter() {
        let (mut dialog, rx) = read_dialog(vec![sample_items().remove(0)]);
        let mut transcript = Entries::default();
        // Keys before the first frame take no answer.
        assert!(!dialog.key(Key::Char('1'), (120, 40), &mut transcript));
        assert_eq!(answer_line(&dialog), (SELECT.to_owned(), 69));
        dialog.drawn = true;
        assert_eq!(
            dialog.reader_lines().0,
            [
                "Question: Color",
                "> Which color?",
                "1. Red — Red option",
                "2. Blue — Blue option",
                "3. Other",
                "4. Chat about this",
                SELECT,
            ]
        );
        let mut key = |dialog: &mut Dialog, key| dialog.key(key, (120, 40), &mut transcript);
        assert!(!key(&mut dialog, Key::Char('1')));
        assert!(rx.try_recv().is_err(), "the first digit answers nothing");
        assert_eq!(answer_line(&dialog), (format!("{SELECT} 1"), 70));
        assert!(!key(&mut dialog, Key::Backspace));
        assert_eq!(answer_line(&dialog), (SELECT.to_owned(), 69));
        for stray in [Key::Enter, Key::Char('a'), Key::Enter, Key::Down] {
            assert!(!key(&mut dialog, stray));
        }
        assert_eq!(dialog.reader_lines().0.len(), 7);
        for refused in ["9", "0", "12"] {
            for digit in refused.chars() {
                assert!(!key(&mut dialog, Key::Char(digit)));
            }
            assert_eq!(
                dialog.reader_lines().0.len(),
                7,
                "a digit takes the message away"
            );
            assert!(!key(&mut dialog, Key::Enter));
            let (lines, caret) = dialog.reader_lines();
            assert_eq!(
                lines[6..],
                [
                    format!("\"{refused}\" isn't an option. Enter a number between 1 and 4."),
                    SELECT.to_owned()
                ]
            );
            assert_eq!(caret, 69);
        }
        assert!(rx.try_recv().is_err());
        assert!(!key(&mut dialog, Key::Char('2')));
        assert!(key(&mut dialog, Key::Enter));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![("Which color?".into(), vec!["Blue".into()])])
        );
    }

    /// Other's number opens its input, which takes digits as text, asks for text on an empty
    /// Enter and returns to the list on Escape; Escape on the list declines (other, other-esc
    /// and escape).
    #[test]
    fn the_screen_reader_mode_reads_other_as_free_text() {
        let (mut dialog, rx) = read_dialog(vec![sample_items().remove(0)]);
        dialog.drawn = true;
        let mut transcript = Entries::default();
        let mut key = |dialog: &mut Dialog, key| dialog.key(key, (120, 40), &mut transcript);
        let input = "Enter text for option 3 (Other), or Escape for the list:";
        key(&mut dialog, Key::Char('3'));
        key(&mut dialog, Key::Enter);
        assert_eq!(answer_line(&dialog), (input.to_owned(), 57));
        key(&mut dialog, Key::Enter);
        let lines = dialog.reader_lines().0;
        assert_eq!(lines[6], "Enter some text, or Escape for the list.");
        for c in "ab".chars() {
            key(&mut dialog, Key::Char(c));
        }
        key(&mut dialog, Key::Backspace);
        assert_eq!(answer_line(&dialog), (format!("{input} a"), 58));
        assert!(!key(&mut dialog, Key::Esc), "Escape returns to the list");
        let (lines, caret) = dialog.reader_lines();
        assert_eq!(
            lines[6..],
            ["Enter some text, or Escape for the list.", SELECT]
        );
        assert_eq!(caret, 69);
        key(&mut dialog, Key::Char('3'));
        key(&mut dialog, Key::Enter);
        key(&mut dialog, Key::Char('5'));
        key(&mut dialog, Key::Char('x'));
        assert!(key(&mut dialog, Key::Enter));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![("Which color?".into(), vec!["5x".into()])])
        );

        let (mut dialog, rx) = read_dialog(vec![sample_items().remove(0)]);
        dialog.drawn = true;
        dialog.key(Key::Char('1'), (120, 40), &mut transcript);
        assert!(dialog.key(Key::Esc, (120, 40), &mut transcript));
        assert_eq!(rx.recv().unwrap(), Answer::No);
    }

    /// Each page starts with an empty answer line and the heading marks the answered questions;
    /// the review reads the answers and takes y or n (review and review-y).
    #[test]
    fn the_screen_reader_mode_reviews_with_y_or_n() {
        let items = vec![sample_items().remove(0), sample_items().remove(2)];
        let (mut dialog, rx) = read_dialog(items.clone());
        let mut transcript = Entries::default();
        dialog.drawn = true;
        dialog.key(Key::Char('2'), (120, 40), &mut transcript);
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        // The next page takes keys once it is drawn.
        assert!(!dialog.key(Key::Char('1'), (120, 40), &mut transcript));
        dialog.drawn = true;
        let (lines, caret) = dialog.reader_lines();
        assert_eq!(
            lines[..2],
            ["Questions: Color (answered), Size", "> Which size?"]
        );
        assert_eq!((lines.last().unwrap().as_str(), caret), (SELECT, 69));
        dialog.key(Key::Char('1'), (120, 40), &mut transcript);
        dialog.key(Key::Enter, (120, 40), &mut transcript);
        dialog.drawn = true;
        assert_eq!(
            dialog.reader_lines(),
            (
                [
                    "Questions: Color (answered), Size (answered)",
                    "Review your answers",
                    "> Which color?",
                    "→ Blue",
                    "> Which size?",
                    "→ Small",
                    "y. Submit answers",
                    "n. Cancel",
                    "Enter y/n:",
                ]
                .map(str::to_owned)
                .to_vec(),
                11
            )
        );
        dialog.key(Key::Char('1'), (120, 40), &mut transcript);
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        let lines = dialog.reader_lines().0;
        assert_eq!(lines[8..], ["Answer y or n.", "Enter y/n:"]);
        dialog.key(Key::Char('y'), (120, 40), &mut transcript);
        assert_eq!(dialog.reader_lines().0[8..], ["Enter y/n: y"]);
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![
                ("Which color?".into(), vec!["Blue".into()]),
                ("Which size?".into(), vec!["Small".into()]),
            ])
        );

        let (mut dialog, rx) = read_dialog(items);
        for _ in 0..2 {
            dialog.drawn = true;
            dialog.key(Key::Char('1'), (120, 40), &mut transcript);
            dialog.key(Key::Enter, (120, 40), &mut transcript);
        }
        dialog.drawn = true;
        dialog.key(Key::Char('n'), (120, 40), &mut transcript);
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(rx.recv().unwrap(), Answer::No);
    }

    #[test]
    fn reader_quotes_headers_that_could_be_mistaken_for_status_or_another_page() {
        let mut items = sample_items();
        items[0].header = "A, B".into();
        items[1].header = "Answered?".into();
        let (dialog, _) = read_dialog(items);
        assert_eq!(
            dialog.reader_lines().0[0],
            r#"Questions: "A, B", "Answered?", Size"#
        );
    }

    /// screen-reader-yes-no-120x40.json, review-paste: a paste on the review page clears the typed
    /// answer and answers nothing, nor do the words of one write that come without a paste's
    /// marks.
    #[test]
    fn a_paste_on_the_review_page_clears_the_typed_answer() {
        let recording: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/screen-reader-yes-no-120x40.json"
        ))
        .unwrap();
        let launches = recording["launches"].as_array().unwrap();
        let launch = launches.iter().find(|l| l["name"] == "review-paste");
        // The recorded lines from the questions' headers down, below the prompt that asked them.
        let recorded = |label: &str| -> Vec<String> {
            let snapshots = launch.unwrap()["snapshots"].as_array().unwrap();
            let snapshot = snapshots.iter().find(|s| s["label"] == label).unwrap();
            let rows = snapshot["rows"].as_object().unwrap();
            let mut rows: Vec<(usize, String)> = (rows.iter())
                .map(|(row, text)| (row.parse().unwrap(), text.as_str().unwrap().to_owned()))
                .collect();
            rows.sort_unstable();
            let lines = rows.into_iter().map(|(_, text)| text);
            lines
                .skip_while(|line| !line.starts_with("Questions: "))
                .collect()
        };
        let items = vec![sample_items().remove(0), sample_items().remove(2)];
        let (mut dialog, rx) = read_dialog(items);
        let mut transcript = Entries::default();
        for _ in 0..2 {
            dialog.drawn = true;
            dialog.key(Key::Char('1'), (120, 40), &mut transcript);
            dialog.key(Key::Enter, (120, 40), &mut transcript);
        }
        dialog.drawn = true;
        assert_eq!(dialog.reader_lines().0, recorded("ask"));
        dialog.key(Key::Char('y'), (120, 40), &mut transcript);
        assert_eq!(dialog.reader_lines().0, recorded("y"));
        dialog.paste("es");
        assert_eq!(dialog.reader_lines().0, recorded("paste"));
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(dialog.reader_lines().0, recorded("enter"));
        let mut press = |key, more, after| {
            let read = Instant::now() + std::time::Duration::from_secs(after);
            dialog.press(
                key,
                Press {
                    read,
                    late: Duration::ZERO,
                    more,
                },
                (120, 40),
                &mut transcript,
            )
        };
        for (key, more) in [('y', true), ('e', true), ('s', false)] {
            press(Key::Char(key), more, 1);
        }
        assert!(!press(Key::Enter, false, 1));
        press(Key::Char('y'), false, 2);
        assert!(press(Key::Enter, false, 2));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![
                ("Which color?".into(), vec!["Red".into()]),
                ("Which size?".into(), vec!["Small".into()]),
            ])
        );
    }

    #[test]
    fn reader_delete_erases_a_digit_and_other_text() {
        let (mut dialog, rx) = read_dialog(vec![sample_items().remove(0)]);
        dialog.drawn = true;
        let mut transcript = Entries::default();
        for key in [Key::Char('1'), Key::Delete] {
            dialog.key(key, (120, 40), &mut transcript);
        }
        assert_eq!(answer_line(&dialog).0, SELECT);
        for key in [
            Key::Char('3'),
            Key::Enter,
            Key::Char('x'),
            Key::Char('1'),
            Key::Delete,
        ] {
            dialog.key(key, (120, 40), &mut transcript);
        }
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(
            rx.try_recv().unwrap(),
            Answer::Selected(vec![("Which color?".into(), vec!["x".into()])])
        );
    }

    #[test]
    fn reader_other_accepts_pasted_digits_as_text() {
        let (mut dialog, rx) = read_dialog(vec![sample_items().remove(0)]);
        dialog.drawn = true;
        let mut transcript = Entries::default();
        dialog.key(Key::Char('3'), (120, 40), &mut transcript);
        dialog.key(Key::Enter, (120, 40), &mut transcript);
        dialog.paste("21");
        assert!(answer_line(&dialog).0.ends_with(": 21"));
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(
            rx.try_recv().unwrap(),
            Answer::Selected(vec![("Which color?".into(), vec!["21".into()])])
        );
    }

    #[test]
    fn reader_buffers_choices_with_previews_and_sends_no_hidden_annotation() {
        let (mut dialog, rx) = preview_dialog("## Red".into());
        dialog.reader.set(true);
        let mut transcript = Entries::default();
        assert!(!dialog.key(Key::Char('1'), (120, 40), &mut transcript));
        assert_eq!(dialog.reader_lines().0.pop(), Some(format!("{SELECT} 1")));
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(
            rx.try_recv().unwrap(),
            Answer::Selected(vec![("Which color?".into(), vec!["Red".into()])])
        );
    }

    #[test]
    fn reader_multi_select_buffers_numbers_and_restores_them_on_escape_from_other() {
        let (mut dialog, rx) = read_dialog(vec![sample_items().remove(1)]);
        dialog.drawn = true;
        let mut transcript = Entries::default();
        let mut press = |dialog: &mut Dialog, key| dialog.key(key, (120, 40), &mut transcript);
        for c in "2,1 2,4".chars() {
            assert!(!press(&mut dialog, Key::Char(c)));
        }
        let prompt = "Select with numbers [1-4] (comma- or space-separated for several). Then Enter to Submit or Escape to cancel:";
        assert_eq!(
            dialog.reader_lines().0.pop(),
            Some(format!("{prompt} 2,1 2,4"))
        );
        assert!(!press(&mut dialog, Key::Enter));
        assert!(answer_line(&dialog)
            .0
            .starts_with("Enter text for option 4 (Other)"));
        assert!(!press(&mut dialog, Key::Esc));
        assert_eq!(answer_line(&dialog).0, format!("{prompt} 2,1 2,4"));
        for key in [Key::Enter, Key::Char('9'), Key::Enter] {
            assert!(!press(&mut dialog, key));
        }
        dialog.drawn = true;
        assert_eq!(answer_line(&dialog).0, "Enter y/n:");
        for key in [Key::Char('n'), Key::Delete, Key::Char('y')] {
            press(&mut dialog, key);
        }
        assert!(press(&mut dialog, Key::Enter));
        assert_eq!(
            rx.try_recv().unwrap(),
            Answer::Selected(vec![(
                "Which parts?".into(),
                vec!["B".into(), "A".into(), "9".into()]
            )])
        );
    }

    /// Without the screen-reader mode a digit still chooses at once.
    #[test]
    fn the_decorated_dialog_still_answers_on_a_digit() {
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&[sample_items().remove(0)], tx);
        dialog.drawn = true;
        assert!(dialog.key(Key::Char('1'), (120, 40), &mut Entries::default()));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![("Which color?".into(), vec!["Red".into()])])
        );
    }

    /// `Nq` (chunk-wpg1dt0m.js) makes U+FF10 to U+FF19 the ASCII digits before a numbered
    /// list reads them, and Other's input keeps them as typed. Built from the source, not
    /// recorded.
    #[test]
    fn full_width_digits_choose_and_toggle_and_stay_text_in_other() {
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&[sample_items().remove(0)], tx);
        dialog.drawn = true;
        assert!(dialog.key(Key::Char('２'), (120, 40), &mut Entries::default()));
        let blue = Answer::Selected(vec![("Which color?".into(), vec!["Blue".into()])]);
        assert_eq!(rx.try_recv(), Ok(blue.clone()));

        // Several choices: a digit toggles, Other takes it as text, and the review takes it.
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&[sample_items().remove(1)], tx);
        let mut transcript = Entries::default();
        let mut key = |dialog: &mut Dialog, key| {
            dialog.drawn = true;
            dialog.key(key, (120, 40), &mut transcript)
        };
        for next in [Key::Char('２'), Key::Down, Key::Down, Key::Down] {
            assert!(!key(&mut dialog, next));
        }
        assert!(!key(&mut dialog, Key::Char('１')));
        assert!(!key(&mut dialog, Key::Down));
        assert!(!key(&mut dialog, Key::Enter));
        assert!(dialog.on_review());
        assert!(key(&mut dialog, Key::Char('１')));
        let both = vec!["B".into(), "１".into()];
        assert_eq!(
            rx.try_recv(),
            Ok(Answer::Selected(vec![("Which parts?".into(), both)]))
        );

        // The screen-reader mode's answer line, then Other's input there.
        for (keys, answer) in [(&['２'][..], "Blue"), (&['３', '\r', '１'][..], "１")] {
            let (mut dialog, rx) = read_dialog(vec![sample_items().remove(0)]);
            dialog.drawn = true;
            for &c in keys {
                let next = if c == '\r' { Key::Enter } else { Key::Char(c) };
                assert!(!dialog.key(next, (120, 40), &mut Entries::default()));
            }
            assert!(
                dialog.key(Key::Enter, (120, 40), &mut Entries::default()),
                "{keys:?}"
            );
            let answer = vec![("Which color?".into(), vec![answer.into()])];
            assert_eq!(rx.try_recv(), Ok(Answer::Selected(answer)));
        }
    }

    #[test]
    fn single_multi_select_shows_submit_tab_and_review() {
        let items = vec![sample_items().remove(1)];
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&items, tx);
        let mut transcript = Entries::default();
        // Before the first frame is drawn, keys do not act on the dialog.
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        let rows = dialog.rows(120, None);
        assert!(rows.iter().any(|r| r == "❯ 1. [ ] A"));
        dialog.drawn = true;
        assert_eq!(rows[1], "←  ☐ Parts  ✔ Submit  →");
        assert!(rows.iter().any(|r| r == "     Submit"));
        assert_eq!(
            rows.last().unwrap(),
            "Enter to select · ↑/↓ to navigate · Esc to cancel"
        );
        // Toggle A with Enter, move to Other, type "D E" (Space inserts literal space), submit via Submit button.
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        for _ in 0..3 {
            assert!(!dialog.key(Key::Down, (120, 40), &mut transcript));
        }
        assert_eq!(dialog.cursor(120, false), Some((11, 9)));
        for c in "D E".chars() {
            assert!(!dialog.key(Key::Char(c), (120, 40), &mut transcript));
        }
        assert_eq!(dialog.cursor(120, false), Some((11, 12)));
        // Left/Right inside Other do not switch tabs.
        assert!(!dialog.key(Key::Right, (120, 40), &mut transcript));
        assert!(!dialog.on_review());
        // Move to Submit button and press Enter -> Review page without unanswered warning.
        assert!(!dialog.key(Key::Down, (120, 40), &mut transcript));
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert!(!dialog.drawn);
        // Enter before Review is drawn is dropped.
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        let review = dialog.rows(120, None);
        dialog.drawn = true;
        assert!(review.iter().any(|r| r == "Review your answers"));
        assert!(!review
            .iter()
            .any(|r| r == "⚠ Some questions are unanswered"));
        assert!(review.iter().any(|r| r == "   → A, D E"));
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![(
                "Which parts?".into(),
                vec!["A".into(), "D E".into()]
            )])
        );
    }

    #[test]
    fn fallback_enter_selects_and_submits_a_multi_select_answer() {
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&[sample_items().remove(1)], tx);
        let mut transcript = Entries::default();
        super::super::glyphs::with_fallback(|| {
            dialog.drawn = true;
            assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
            assert!(dialog.rows(120, None).iter().any(|r| r == "❯ 1. [✔] A"));
            for _ in 0..4 {
                assert!(!dialog.key(Key::Down, (120, 40), &mut transcript));
            }
            assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
            assert!(dialog.on_review());
            dialog.drawn = true;
            assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
            assert_eq!(
                rx.try_recv().unwrap(),
                Answer::Selected(vec![("Which parts?".into(), vec!["A".into()])])
            );
        });
    }

    /// chunk-7efwbsvy.js, the question dialog's We uses: the tabs' checkboxOn and checkboxOff,
    /// the Submit tab's tick, an option's pointer and the tick after the chosen one, and the
    /// pointer of "Chat about this"; without a Unicode marker each takes its fallback.
    #[test]
    fn without_a_unicode_marker_the_dialog_takes_the_fallback_glyphs() {
        let items = sample_items();
        let (tx, _rx) = mpsc::channel();
        let mut dialog = Dialog::new(&items, tx);
        let mut transcript = Entries::default();
        dialog.drawn = true;
        super::super::glyphs::with_fallback(|| {
            let rows = dialog.rows(120, None);
            assert_eq!(rows[1], "←  [ ] Color  [ ] Parts  [ ] Size  √ Submit  →");
            assert!(rows.iter().any(|r| r == "> 1. Red"), "{rows:#?}");
            assert!(dialog.focus_visible(120, 40));
            assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
            assert_eq!(
                dialog.rows(120, None)[1],
                "←  [×] Color  [ ] Parts  [ ] Size  √ Submit  →"
            );
            dialog.drawn = true;
            assert!(!dialog.key(Key::BackTab, (120, 40), &mut transcript));
            dialog.drawn = true;
            assert!(dialog.rows(120, None).iter().any(|r| r == "> 1. Red √"));
            for _ in 0..3 {
                assert!(!dialog.key(Key::Down, (120, 40), &mut transcript));
            }
            let rows = dialog.rows(120, None);
            assert!(
                rows.iter().any(|r| r == "> 4. Chat about this"),
                "{rows:#?}"
            );
            assert!(dialog.focus_visible(120, 40));
        });
        let single = Dialog::new(&[sample_items().remove(1)], mpsc::channel().0);
        let tab = super::super::glyphs::with_fallback(|| single.rows(120, None)[1].clone());
        assert_eq!(tab, "←  [ ] Parts  √ Submit  →");
        let lone = Dialog::new(&[sample_items().remove(0)], mpsc::channel().0);
        let tab = super::super::glyphs::with_fallback(|| lone.rows(120, None)[1].clone());
        assert_eq!(tab, " [ ] Color");
    }

    #[test]
    fn revisit_change_untoggle_and_review_cancel() {
        let items = sample_items();
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&items, tx);
        let mut transcript = Entries::default();
        dialog.drawn = true;
        // Pick Red on Q1 -> moves to Q2 and clears drawn.
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert!(!dialog.drawn);
        dialog.drawn = true;
        // Toggle A then untoggle A -> Parts tab returns to ☐.
        assert!(!dialog.key(Key::Char(' '), (120, 40), &mut transcript));
        assert!(dialog.rows(120, None)[1].contains("☒ Parts"));
        assert!(!dialog.key(Key::Char(' '), (120, 40), &mut transcript));
        assert!(dialog.rows(120, None)[1].contains("☐ Parts"));
        // BackTab returns to Q1 with Red focused and marked ✔, clearing drawn.
        assert!(!dialog.key(Key::BackTab, (120, 40), &mut transcript));
        assert!(!dialog.drawn);
        assert!(dialog.rows(120, None).iter().any(|r| r == "❯ 1. Red ✔"));
        dialog.drawn = true;
        // Tab through to Review and cancel directly.
        for _ in 0..3 {
            assert!(!dialog.key(Key::Tab, (120, 40), &mut transcript));
            assert!(!dialog.drawn);
            dialog.drawn = true;
        }
        assert!(dialog.key(Key::CtrlC, (120, 40), &mut transcript));
        assert_eq!(rx.recv().unwrap(), Answer::No);
        assert!(matches!(
            transcript.last(),
            Some(Entry::Answered { row, result })
                if row == "● Declined to answer Ryuzi's questions:" && result.len() == 3
        ));
    }

    #[test]
    fn up_on_the_first_option_stays_put_in_one_question_dialogs() {
        for item in sample_items().into_iter().take(2) {
            let (tx, _rx) = mpsc::channel();
            let mut dialog = Dialog::new(&[item], tx);
            dialog.drawn = true;
            let before = dialog.rows(120, None);
            assert!(!dialog.key(Key::Up, (120, 40), &mut Entries::default()));
            assert_eq!(dialog.rows(120, None), before);
        }
    }

    #[test]
    fn return_visits_and_up_on_option_one_follow_the_paging_recording() {
        // tests/fixtures/terminal/question-paging-120x40.json, paging-up-top and paging-submit.
        let items = sample_items();
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&items, tx);
        let mut transcript = Entries::default();
        let shows = |dialog: &Dialog, row: &str| dialog.rows(120, None).iter().any(|r| r == row);
        let mut press = |dialog: &mut Dialog, key: Key| {
            dialog.drawn = true;
            assert!(!dialog.key(key, (120, 40), &mut transcript));
        };
        // Up on option 1 focuses the free-text row, then the last option.
        press(&mut dialog, Key::Up);
        assert!(shows(&dialog, "❯ 3. Type something."));
        press(&mut dialog, Key::Up);
        assert!(shows(&dialog, "❯ 2. Blue"));
        press(&mut dialog, Key::Enter);
        press(&mut dialog, Key::Up);
        assert!(shows(&dialog, "❯ 4. [ ] Type something"));
        press(&mut dialog, Key::Up);
        press(&mut dialog, Key::Char(' '));
        assert!(shows(&dialog, "❯ 3. [✔] C"));
        press(&mut dialog, Key::Right);
        press(&mut dialog, Key::Down);
        press(&mut dialog, Key::Down);
        for c in "Medium".chars() {
            press(&mut dialog, Key::Char(c));
        }
        press(&mut dialog, Key::Enter);
        assert!(dialog.on_review());
        // A free-text answer keeps its tick, and the page opens on option 1.
        press(&mut dialog, Key::Left);
        assert!(shows(&dialog, "❯ 1. Small"));
        assert!(shows(&dialog, "  3. Medium ✔"));
        // A multi-select page opens on option 1 with its ticks.
        press(&mut dialog, Key::BackTab);
        assert!(shows(&dialog, "❯ 1. [ ] A"));
        assert!(shows(&dialog, "  3. [✔] C"));
        // A single-select page opens on its chosen option.
        press(&mut dialog, Key::Left);
        assert!(shows(&dialog, "❯ 2. Blue ✔"));
        press(&mut dialog, Key::Up);
        press(&mut dialog, Key::Enter);
        press(&mut dialog, Key::Tab);
        press(&mut dialog, Key::Tab);
        dialog.drawn = true;
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![
                ("Which color?".into(), vec!["Red".into()]),
                ("Which parts?".into(), vec!["C".into()]),
                ("Which size?".into(), vec!["Medium".into()]),
            ])
        );
    }

    #[test]
    fn empty_submit_leaves_no_answered_transcript_entry() {
        let items = sample_items();
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&items, tx);
        let mut transcript = Entries::default();
        dialog.drawn = true;
        for _ in 0..3 {
            assert!(!dialog.key(Key::Right, (120, 40), &mut transcript));
            assert!(!dialog.drawn);
            dialog.drawn = true;
        }
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(rx.recv().unwrap(), Answer::Selected(Vec::new()));
        assert!(transcript.is_empty());
    }

    #[test]
    fn paste_routes_to_other_on_choice_and_multi_and_is_ignored_on_review() {
        // Single-choice: paste on option 0 focuses Other (Hde/HNo/bt); empty paste does not.
        let single = vec![sample_items().remove(0)];
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&single, tx);
        let mut transcript = Entries::default();
        dialog.drawn = true;
        dialog.paste("");
        assert!(dialog.rows(120, None).iter().any(|r| r == "❯ 1. Red"));
        dialog.paste("Gr");
        assert!(dialog.rows(120, None).iter().any(|r| r == "❯ 3. Gr"));
        // Move to "Chat about this" (Down) and paste again -> returns focus to Other and appends.
        assert!(!dialog.key(Key::Down, (120, 40), &mut transcript));
        assert!(dialog
            .rows(120, None)
            .iter()
            .any(|r| r == "❯ 4. Chat about this"));
        dialog.paste("een");
        assert!(dialog.rows(120, None).iter().any(|r| r == "❯ 3. Green"));
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![("Which color?".into(), vec!["Green".into()])])
        );

        // Multi-select + Review: Q1 Enter, paste "Custom" on Q2's A (Hde/HNo/Ve), Up, Right,
        // Right, paste on Review (ignored by jde/Ts), Enter submits Red + Custom.
        let items = sample_items();
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&items, tx);
        let mut transcript = Entries::default();
        dialog.drawn = true;
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        dialog.drawn = true;
        dialog.paste("Custom");
        assert!(dialog
            .rows(120, None)
            .iter()
            .any(|r| r == "❯ 4. [✔] Custom"));
        // Up leaves Other for C so Right advances to Q3, then Right to Review.
        assert!(!dialog.key(Key::Up, (120, 40), &mut transcript));
        assert!(!dialog.key(Key::Right, (120, 40), &mut transcript));
        dialog.drawn = true;
        assert!(!dialog.key(Key::Right, (120, 40), &mut transcript));
        dialog.drawn = true;
        let review_before = dialog.rows(120, None);
        dialog.paste("ignored");
        assert_eq!(dialog.rows(120, None), review_before);
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![
                ("Which color?".into(), vec!["Red".into()]),
                ("Which parts?".into(), vec!["Custom".into()]),
            ])
        );
    }

    #[test]
    fn multi_select_other_enter_toggles_selection_like_ve() {
        // chunk-w66j2zem.js Ve (handleKeyDown -> se): Enter on Other bubbles past svt/lOr
        // (onSubmit is Wt no-op, preventDefault only) and toggles "__other__" in selectedValues.
        let items = vec![sample_items().remove(1)];
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&items, tx);
        let mut transcript = Entries::default();
        dialog.drawn = true;
        // Move to Other (row 4).
        for _ in 0..3 {
            assert!(!dialog.key(Key::Down, (120, 40), &mut transcript));
        }
        // Enter on empty Other toggles checkbox on without marking the question answered.
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        let rows = dialog.rows(120, None);
        assert!(
            rows.iter().any(|r| r == "❯ 4. [✔] Type something"),
            "{rows:?}"
        );
        assert!(rows[1].contains("☐ Parts"), "{rows:?}");

        // Typing "D E" keeps Other checked; Enter toggles it off (keeping text) and submitting
        // while unchecked drops "D E".
        for c in "D E".chars() {
            assert!(!dialog.key(Key::Char(c), (120, 40), &mut transcript));
        }
        assert!(dialog.rows(120, None).iter().any(|r| r == "❯ 4. [✔] D E"));
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        let rows = dialog.rows(120, None);
        assert!(rows.iter().any(|r| r == "❯ 4. [ ] D E"), "{rows:?}");
        assert!(rows[1].contains("☐ Parts"), "{rows:?}");
        // Submit while unchecked -> drops "D E" (empty submission).
        assert!(!dialog.key(Key::Down, (120, 40), &mut transcript));
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        dialog.drawn = true;
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(rx.recv().unwrap(), Answer::Selected(Vec::new()));

        // A second Enter on unchecked Other with text toggles it back on and submits "D E".
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&items, tx);
        dialog.drawn = true;
        for _ in 0..3 {
            assert!(!dialog.key(Key::Down, (120, 40), &mut transcript));
        }
        for c in "D E".chars() {
            assert!(!dialog.key(Key::Char(c), (120, 40), &mut transcript));
        }
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert!(dialog.rows(120, None).iter().any(|r| r == "❯ 4. [✔] D E"));
        assert!(!dialog.key(Key::Down, (120, 40), &mut transcript));
        assert!(!dialog.key(Key::Enter, (120, 40), &mut transcript));
        dialog.drawn = true;
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![("Which parts?".into(), vec!["D E".into()])])
        );
    }

    #[test]
    fn paste_normalizes_controls_like_composer_and_has_no_length_limit() {
        // Reference: chunk-jejvrp4j.js eW, chunk-7efwbsvy.js NC (tab -> 4 spaces, ANSI/controls
        // stripped), chunk-mj5w9p1s.js svt / chunk-vd2jpngb.js nJn (no length limit in dialog).
        let single = vec![sample_items().remove(0)];
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&single, tx);
        let mut transcript = Entries::default();
        dialog.drawn = true;

        // Control-only paste does not focus Other.
        dialog.paste("\r\n\x1b[31m\x07\x03\0");
        assert!(dialog.rows(120, None).iter().any(|r| r == "❯ 1. Red"));

        // Controls are stripped and tab expands to 4 spaces before storing and sending.
        dialog.paste("a\tb\x1b[31mc\x1bd\x07e\x03f\0g\r\nh");
        assert!(dialog
            .rows(120, None)
            .iter()
            .any(|r| r == "❯ 3. a    bcdefgh"));
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![("Which color?".into(), vec!["a    bcdefgh".into()])])
        );

        // Long pastes have no length limit or placeholder in svt (chunk-mj5w9p1s.js).
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&single, tx);
        dialog.drawn = true;
        let long = "x".repeat(2000);
        dialog.paste(&long);
        assert!(dialog.key(Key::Enter, (120, 40), &mut transcript));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![("Which color?".into(), vec![long])])
        );
    }

    // Source-only edges of the recorded flow, chunk-7efwbsvy.js (Pde, _F) and
    // chunk-3ng23a62.js (A_s).
    fn preview_dialog(preview: String) -> (Dialog, mpsc::Receiver<Answer>) {
        let mut item = sample_items().remove(0);
        item.previews = vec![Some(preview), Some("## Blue".into())];
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&[item], tx);
        dialog.drawn = true;
        (dialog, rx)
    }

    #[test]
    fn preview_navigation_accepts_ctrl_n_and_ctrl_p() {
        let (mut dialog, _rx) = preview_dialog("## Red".into());
        for (key, focus) in [
            (Key::CtrlN, "❯ 2. Blue"),
            (Key::CtrlN, "❯ Chat about this"),
            (Key::CtrlP, "❯ 2. Blue"),
            (Key::CtrlP, "❯ 1. Red"),
        ] {
            assert!(!dialog.key(key, (120, 40), &mut Entries::default()));
            assert!(
                dialog.rows(120, None).iter().any(|r| r.starts_with(focus)),
                "{focus}"
            );
        }
    }

    #[test]
    fn preview_submission_trims_only_the_ends_of_the_note() {
        let (mut dialog, rx) = preview_dialog("## Red".into());
        assert!(!dialog.key(Key::Down, (120, 40), &mut Entries::default()));
        for c in "n  use  blue  ".chars() {
            assert!(!dialog.key(Key::Char(c), (120, 40), &mut Entries::default()));
        }
        assert!(dialog.key(Key::Enter, (120, 40), &mut Entries::default()));
        let Answer::Annotated(_, notes) = rx.recv().unwrap() else {
            panic!("missing notes")
        };
        assert_eq!(notes[0].1.notes.as_deref(), Some("use  blue"));
    }

    #[test]
    fn preview_blank_content_is_unavailable() {
        let (mut dialog, rx) = preview_dialog("  ".into());
        assert!(dialog
            .rows(120, None)
            .iter()
            .any(|r| r.contains("No preview available")));
        assert!(dialog.key(Key::Enter, (120, 40), &mut Entries::default()));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![("Which color?".into(), vec!["Red".into()])])
        );
    }

    #[test]
    fn preview_larger_than_2000_utf16_units_is_withheld() {
        let limit = "🟢".repeat(1000);
        let (mut dialog, rx) = preview_dialog(format!("{limit}x"));
        assert!(dialog
            .rows(120, None)
            .iter()
            .any(|r| r.contains("can't show the full preview")));
        assert!(dialog.key(Key::Enter, (120, 40), &mut Entries::default()));
        assert_eq!(
            rx.recv().unwrap(),
            Answer::Selected(vec![("Which color?".into(), vec!["Red".into()])])
        );
        let (mut dialog, rx) = preview_dialog(limit.clone());
        assert!(dialog.key(Key::Enter, (120, 40), &mut Entries::default()));
        let Answer::Annotated(_, notes) = rx.recv().unwrap() else {
            panic!("preview at the limit was withheld")
        };
        assert_eq!(notes[0].1.preview.as_ref(), Some(&limit));
    }

    /// tests/fixtures/terminal/question-preview-format-120x40.json: the dialog's rows and drawn
    /// cursor after every recorded key, and the answer with its preview and notes.
    #[test]
    fn previews_and_notes_follow_the_format_recording() {
        use serde_json::Value;
        let data: Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/question-preview-format-120x40.json"
        ))
        .unwrap();
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        for name in ["unset", "html-tags", "revisit"] {
            let case = data["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["name"] == name)
                .unwrap();
            let questions = &case["scriptedReplies"][0]["toolUse"]["input"]["questions"];
            let items: Vec<Item> = (questions.as_array().unwrap().iter())
                .map(|q| {
                    let options = q["options"].as_array().unwrap();
                    Item {
                        header: text(&q["header"]),
                        question: text(&q["question"]),
                        options: (options.iter())
                            .map(|o| (text(&o["label"]), text(&o["description"])))
                            .collect(),
                        previews: (options.iter())
                            .map(|o| o["preview"].as_str().map(str::to_owned))
                            .collect(),
                        multi_select: q["multiSelect"].as_bool().unwrap(),
                    }
                })
                .collect();
            let (tx, rx) = mpsc::channel();
            let mut dialog = Dialog::new(&items, tx);
            let mut transcript = Entries::default();
            let steps = case["observed"]["launches"][0]["steps"].as_array().unwrap();
            let mut finished = false;
            for step in &steps[1..] {
                let label = step["label"].as_str().unwrap();
                if label != "p-dialog" {
                    for input in step["input"].as_array().unwrap() {
                        let keys: Vec<Key> = match input["text"].as_str() {
                            Some(words) => words.chars().map(Key::Char).collect(),
                            None => vec![match input["keys"][0].as_str().unwrap() {
                                "Down" => Key::Down,
                                "Left" => Key::Left,
                                "Enter" => Key::Enter,
                                "n" => Key::Char('n'),
                                other => panic!("{other}"),
                            }],
                        };
                        for key in keys {
                            dialog.drawn = true;
                            finished |= dialog.key(key, (120, 40), &mut transcript);
                        }
                    }
                }
                if finished {
                    break;
                }
                let rows: Vec<String> = step["rows"].as_array().unwrap().iter().map(text).collect();
                let top = (7..rows.len())
                    .find(|&i| rows[i] == "─".repeat(120))
                    .unwrap();
                let mut drawn = dialog.rows(120, None);
                while drawn.last().is_some_and(String::is_empty) {
                    drawn.pop();
                }
                // A page in the preview layout and the review page start with a blank row above
                // their rule.
                let lead = usize::from(drawn.first().is_some_and(String::is_empty));
                drawn.drain(..lead);
                let want: Vec<String> = rows[top..]
                    .iter()
                    .map(|row| row.replace("Notepad", &editor_name()))
                    .collect();
                assert_eq!(drawn, want, "{name} {label}");
                let cursor = (step["styles"].as_array().unwrap().iter())
                    .map(|run| {
                        (
                            run[0].as_u64().unwrap() as usize,
                            run[1].as_u64().unwrap() as usize,
                        )
                    })
                    .find(|&(row, _)| row >= top)
                    .map(|(row, col)| (row - top + lead, col));
                assert_eq!(dialog.cursor(120, false), cursor, "{name} {label} cursor");
            }
            assert!(finished, "{name}");
            let observed = &case["observed"];
            let answers = (items.iter())
                .map(|item| {
                    let value = &observed["answers"][&item.question];
                    (item.question.clone(), vec![text(value)])
                })
                .collect();
            let notes = (items.iter())
                .filter_map(|item| {
                    let note = observed["annotations"].get(&item.question)?;
                    let preview = note["preview"].as_str().map(str::to_owned);
                    let notes = note["notes"].as_str().map(str::to_owned);
                    Some((item.question.clone(), question::Note { preview, notes }))
                })
                .collect();
            assert_eq!(
                rx.recv().unwrap(),
                Answer::Annotated(answers, notes),
                "{name}"
            );
        }
    }

    /// The items of a question of question-attachments-120x40.json.
    fn attachment_items(questions: &serde_json::Value) -> Vec<Item> {
        let text = |v: &serde_json::Value| v.as_str().unwrap().to_owned();
        (questions["questions"].as_array().unwrap().iter())
            .map(|q| Item {
                header: text(&q["header"]),
                question: text(&q["question"]),
                options: (q["options"].as_array().unwrap().iter())
                    .map(|o| (text(&o["label"]), text(&o["description"])))
                    .collect(),
                previews: (q["options"].as_array().unwrap().iter())
                    .map(|o| o["preview"].as_str().map(str::to_owned))
                    .collect(),
                multi_select: q["multiSelect"].as_bool().unwrap(),
            })
            .collect()
    }

    /// The pairs `"question"="answer"` of a recorded tool result's text.
    fn answered_pairs(content: &str) -> Vec<(String, Vec<String>)> {
        let mut pairs = Vec::new();
        let mut rest = content;
        while let Some(at) = rest.find("\"=\"") {
            let question = rest[..at].rsplit('"').next().unwrap().to_owned();
            let after = &rest[at + 3..];
            let end = after.find('"').unwrap();
            pairs.push((question, vec![after[..end].to_owned()]));
            rest = &after[end..];
        }
        pairs
    }

    /// Replays the recorded keys of question-attachments-120x40.json on the dialog, routed as the
    /// shell routes them: a key the key table gives an action in the Other input runs it (the
    /// image paste key pastes the stand-in's next image, numbered as the next paste), any other
    /// goes to the dialog. After each key the dialog's rows and inverse cells are the recorded
    /// ones; at the end the transcript entry and the answer with its images are.
    #[test]
    fn the_other_input_takes_browses_and_removes_images_as_recorded() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/question-attachments-120x40.json"
        ))
        .unwrap();
        for name in [
            "none", "one", "two", "revisit", "revisit2", "keep2", "esc", "tab",
        ] {
            replay_recorded(&fixture, name, keybindings::table(), false);
        }
    }

    /// Replays question-bindings-120x40.json with each case's keybindings.json read as the shell
    /// reads it: the Select keys of the options, the Other input's own keys, the paste key and
    /// its chord, the Attachments keys and the hints all follow the profile, from the first frame.
    #[test]
    fn the_dialog_reads_its_keys_and_hints_through_the_profile_as_recorded() {
        use crate::adapters::output::profile::tests::Scratch;
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/question-bindings-120x40.json"
        ))
        .unwrap();
        let dir = Scratch::new("question-bindings");
        let path = dir.0.join("keybindings.json");
        for name in [
            "reb",
            "reb-esc",
            "reb-chord",
            "reb-ctrlu",
            "reb-ctrlu2",
            "def3",
            "both-chord3",
        ] {
            let case = &fixture["expected"]["cases"][name];
            let _ = std::fs::remove_file(&path);
            if let Some(profile) = case["profile"].as_str() {
                let keys = fixture["profiles"][profile].to_string();
                let keys = if matches!(
                    keybindings::Platform::current(),
                    keybindings::Platform::MacOs | keybindings::Platform::Other
                ) {
                    keys.replace("alt+v", "ctrl+v")
                } else {
                    keys
                };
                std::fs::write(&path, keys).unwrap();
            }
            let file = keybindings::file::Profile::open(path.clone());
            replay_recorded(&fixture, name, file.bindings(), true);
        }
    }

    /// The key a fixture names, as the console reads it.
    fn recorded_key(name: &str) -> Key {
        match name {
            "Down" => Key::Down,
            "Up" => Key::Up,
            "Left" => Key::Left,
            "Right" => Key::Right,
            "Enter" => Key::Enter,
            "Escape" => Key::Esc,
            "Tab" => Key::Tab,
            "Backspace" => Key::Backspace,
            "Delete" => Key::Delete,
            "Alt+v"
                if matches!(
                    keybindings::Platform::current(),
                    keybindings::Platform::MacOs | keybindings::Platform::Other
                ) =>
            {
                Key::Other(super::super::keys::Decoded {
                    name: Name::Char('v'),
                    ctrl: true,
                    shift: false,
                    meta: false,
                    super_key: false,
                })
            }
            "Alt+v" => Key::Meta('v'),
            "Ctrl+E" => Key::CtrlE,
            "Ctrl+K" => Key::CtrlK,
            "Ctrl+N" => Key::CtrlN,
            "Ctrl+P" => Key::CtrlP,
            "Ctrl+U" => Key::CtrlU,
            "Ctrl+W" => Key::CtrlW,
            other => match other.parse::<u8>() {
                Ok(digit @ 0..=9) => Key::Char(char::from(b'0' + digit)),
                _ => panic!("{other}"),
            },
        }
    }

    /// Replays case `name` of a recording on a dialog whose keys `table` binds, routed as the
    /// shell routes them; `first` also compares the dialog's first frame.
    fn replay_recorded(fixture: &serde_json::Value, name: &str, table: &[Binding], first: bool) {
        let png = |name: &str| Image {
            media_type: "image/png".into(),
            data: fixture["images"][name]["pngBase64"]
                .as_str()
                .unwrap()
                .into(),
        };
        let case = &fixture["expected"]["cases"][name];
        let questions = &fixture["questions"][case["questions"].as_str().unwrap()];
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&attachment_items(questions), tx);
        dialog.set_bindings(table);
        dialog.drawn = true;
        let mut transcript = Entries::default();
        let (mut reads, mut pastes, mut finished, mut declined) = (0, 0, false, false);
        // The recording's keys came 600 ms or more apart; a pause is its own.
        let mut at = Instant::now();
        for step in case["steps"].as_array().unwrap() {
            let label = step["label"].as_str().unwrap();
            if (label == "q-dialog" && !first) || finished {
                continue;
            }
            for input in step["input"].as_array().unwrap() {
                if label == "q-dialog" {
                    break;
                }
                if let Some(pause) = input["sleepMs"].as_u64() {
                    at += std::time::Duration::from_millis(pause);
                    continue;
                }
                let keys: Vec<Key> = match input["text"].as_str() {
                    Some(words) => words.chars().map(Key::Char).collect(),
                    None => vec![recorded_key(input["keys"][0].as_str().unwrap())],
                };
                for key in keys {
                    at += std::time::Duration::from_millis(600);
                    let route = dialog.input_action(table, key, at);
                    let mut press = |key| dialog.key(key, (120, 40), &mut transcript);
                    match route {
                        None => finished |= press(key),
                        Some(Route::Key(key)) => finished |= press(key),
                        Some(Route::Spent) => {}
                        Some(Route::Paste) => {
                            let image = png(if reads == 0 { "first" } else { "second" });
                            reads += 1;
                            pastes += 1;
                            dialog.paste_image(pastes, image);
                        }
                        Some(Route::Attachments(action)) => dialog.attachments(action),
                    }
                    dialog.drawn = true;
                }
            }
            if finished {
                let want: Vec<String> = (step["transcript"].as_array().unwrap().iter())
                    .map(|row| row.as_str().unwrap().replace("Claude's", "Ryuzi's"))
                    .map(|row| row.replace('\u{a0}', " "))
                    .take_while(|row| !row.is_empty())
                    .collect();
                declined = want[0].starts_with("● Declined");
                let drawn: Vec<String> = (transcript.last().unwrap().rows(120).iter())
                    .map(|row| row.replace('\u{a0}', " "))
                    .collect();
                assert_eq!(drawn, want, "{name} {label} transcript");
                continue;
            }
            let recorded = step["dialog"].as_object().unwrap();
            let top: usize = recorded.keys().map(|k| k.parse().unwrap()).min().unwrap();
            let mut want: Vec<String> = (top..top + recorded.len())
                .map(|row| recorded[&row.to_string()].as_str().unwrap())
                .map(|row| row.replace("Notepad", &editor_name()))
                .collect();
            let mut drawn = dialog.rows(120, None);
            let lead = drawn.iter().take_while(|row| row.is_empty()).count();
            drawn.drain(..lead);
            for rows in [&mut want, &mut drawn] {
                while rows.last().is_some_and(String::is_empty) {
                    rows.pop();
                }
            }
            assert_eq!(drawn, want, "{name} {label}");
            let mut cells: Vec<[usize; 3]> = (step["inverse"].as_array().unwrap().iter())
                .map(|span| serde_json::from_value(span.clone()).unwrap())
                .collect();
            cells.sort();
            let mut seen: Vec<[usize; 3]> = Vec::new();
            if let Some((row, col)) = dialog.cursor(120, false) {
                seen.push([top + row - lead, col, col + 1]);
            }
            if let Some((row, col, len)) = dialog.chip_inverse(false) {
                seen.push([top + row - lead, col, col + len]);
            }
            seen.sort();
            assert_eq!(seen, cells, "{name} {label} inverse");
        }
        let sent = &case["request"]["afterDialog"];
        // The values a recording lists apart, for an answer of several choices.
        if let Ok(answers) = serde_json::from_value(case["request"]["answers"].clone()) {
            let answer = match case["request"]["chat"] == true {
                true => Answer::Chat(answers),
                false => Answer::Selected(answers),
            };
            assert!(finished, "{name}");
            assert_eq!(rx.recv().unwrap(), answer, "{name}");
            return;
        }
        if sent.is_null() || declined {
            if finished {
                assert_eq!(rx.recv().unwrap(), Answer::No, "{name}");
            }
            return;
        }
        let blocks = sent["blocks"].as_array().unwrap();
        let answers = answered_pairs(blocks[0]["content"].as_str().unwrap());
        let images: Vec<Image> = (blocks[1..].iter())
            .map(|block| block["source"]["data"].as_str().unwrap())
            .map(|data| png(data.trim_matches(['{', '}'])))
            .collect();
        let answer = match images.is_empty() {
            true => Answer::Selected(answers),
            false => Answer::Pasted(Box::new(Answer::Selected(answers)), images),
        };
        assert_eq!(rx.recv().unwrap(), answer, "{name}");
    }

    /// Replays question-digit-toggles-120x40.json: in a question of several choices a digit
    /// toggles the option with that number and leaves the focus, the chat row's number chooses
    /// it, and in Other's input a digit is text. Every frame and the answer are the recorded ones.
    #[test]
    fn a_digit_toggles_an_option_of_several_choices_as_recorded() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/question-digit-toggles-120x40.json"
        ))
        .unwrap();
        let cases = fixture["expected"]["cases"].as_object().unwrap();
        assert_eq!(cases.len(), 10);
        for name in cases.keys() {
            replay_recorded(&fixture, name, keybindings::table(), true);
        }
    }

    #[test]
    fn word_keys_move_within_the_other_answer() {
        use super::super::keys::{Input, Parser};

        let (tx, _rx) = mpsc::channel();
        let mut dialog = Dialog::new(&sample_items(), tx);
        dialog.drawn = true;
        dialog.paste("alpha beta gamma delta");
        let mut transcript = Entries::default();
        for (sequence, column) in [
            ("\x1b[1;5D", 22),
            ("\x1b[1;3D", 16),
            ("\x1b[1;5C", 21),
            ("\x1b[1;3C", 27),
        ] {
            let [Input::Key(key)] = Parser::default().push(sequence)[..] else {
                panic!("{sequence:?}");
            };
            assert!(!dialog.key(key.unbound(), (120, 40), &mut transcript));
            assert_eq!(dialog.cursor(120, false), Some((9, column)));
        }
    }

    /// After revisit down-other, edits use the displayed cursor (svt's cursorOffset).
    #[test]
    fn edits_at_the_returned_other_cursor_keep_the_text_after_it() {
        let (tx, _rx) = mpsc::channel();
        let mut dialog = Dialog::new(&sample_items(), tx);
        dialog.drawn = true;
        let mut transcript = Entries::default();
        dialog.paste("Green");
        for key in [Key::Up, Key::Down, Key::Backspace, Key::Char('é')] {
            dialog.key(key, (120, 40), &mut transcript);
        }
        assert!(dialog.rows(120, None).iter().any(|r| r.ends_with("éGreen")));
        dialog.key(Key::Backspace, (120, 40), &mut transcript);
        dialog.paste("Dark ");
        assert!(dialog
            .rows(120, None)
            .iter()
            .any(|r| r.ends_with("Dark Green")));
        assert_eq!(dialog.cursor(120, false), Some((9, 10)));
    }

    /// Presses `key` on `dialog` as the shell routes it through `table`.
    fn press_routed(dialog: &mut Dialog, table: &[Binding], key: Key, at: Instant) -> bool {
        let mut transcript = Entries::default();
        let done = match dialog.input_action(table, key, at) {
            None => dialog.key(key, (120, 40), &mut transcript),
            Some(Route::Key(key)) => dialog.key(key, (120, 40), &mut transcript),
            Some(Route::Attachments(action)) => {
                dialog.attachments(action);
                false
            }
            Some(Route::Paste | Route::Spent) => false,
        };
        dialog.drawn = true;
        done
    }

    /// A dialog over the profile `keys` writes. `name` is the caller's own: a scratch folder is
    /// one per process and name, and the tests of one process run side by side.
    fn profile_dialog(name: &str, keys: &str) -> (Dialog, keybindings::file::Profile) {
        use crate::adapters::output::profile::tests::Scratch;
        let dir = Scratch::new(name);
        let path = dir.0.join("keybindings.json");
        std::fs::write(&path, keys).unwrap();
        let profile = keybindings::file::Profile::open(path);
        let mut dialog = Dialog::new(&sample_items()[..1], mpsc::channel().0);
        dialog.set_bindings(profile.bindings());
        dialog.drawn = true;
        (dialog, profile)
    }

    #[test]
    fn select_profile_letters_move_on_options_and_type_in_other() {
        let (mut dialog, profile) = profile_dialog(
            "question-select-letters",
            r#"{"bindings":[{"context":"Select","bindings":{"down":null,"x":"select:next"}}]}"#,
        );
        let at = Instant::now();
        let table = profile.bindings();
        assert!(dialog.footer(2).contains("↑/x to navigate"));
        for (letter, focus) in [('x', 1), ('k', 0), ('j', 1), ('x', 2), ('k', 2)] {
            assert!(!press_routed(&mut dialog, table, Key::Char(letter), at));
            assert_eq!(dialog.states[0].focus, focus, "{letter}");
        }
        assert_eq!(dialog.states[0].other, "k");
    }

    #[test]
    fn select_profile_first_and_last_reach_the_ends_of_the_list() {
        let (mut dialog, profile) = profile_dialog(
            "question-select-ends",
            r#"{"bindings":[{"context":"Select","bindings":{
                "home":null,"end":null,"ctrl+p":"select:first","ctrl+k ctrl+e":"select:last"
            }}]}"#,
        );
        let table = profile.bindings();
        let at = Instant::now();
        for (key, focus) in [
            (Key::Down, 1),
            (Key::Home, 1),
            (Key::CtrlP, 0),
            (Key::End, 0),
            (Key::CtrlK, 0),
            (Key::CtrlE, 2),
        ] {
            assert!(!press_routed(&mut dialog, table, key, at));
            assert_eq!(dialog.states[0].focus, focus, "{key:?}");
        }
        assert!(dialog.on_other());
    }

    /// A hint whose action has no key left is left out with its separator, and a pair of keys
    /// keeps the one that is left (chunk-nxhd1es2.js `tt` draws nothing for an empty name;
    /// chunk-mebsga3e.js `Qq`; chunk-4xa5jtnk.js `il`). No recording shows it.
    #[test]
    fn a_hint_without_a_key_is_left_out() {
        let mut table = keybindings::table().to_vec();
        for binding in table.iter_mut().filter(|binding| {
            matches!(
                binding.action.as_deref(),
                Some(
                    "select:cancel" | "select:previous" | "attachments:next" | "attachments:remove"
                )
            )
        }) {
            binding.action = None;
        }
        let (tx, _rx) = mpsc::channel();
        let mut dialog = Dialog::new(&sample_items()[..1], tx);
        dialog.set_bindings(&table);
        dialog.drawn = true;
        let at = Instant::now();
        let footer = |dialog: &Dialog| dialog.rows(120, None).last().cloned().unwrap();
        assert_eq!(footer(&dialog), "Enter to select · ↓ to navigate");
        for _ in 0..2 {
            press_routed(&mut dialog, &table, Key::Down, at);
        }
        assert_eq!(
            footer(&dialog),
            format!(
                "Enter to select · ↑/↓ to navigate · ctrl+g to edit in {}",
                editor_name()
            )
        );
        let image = Image {
            media_type: "image/png".into(),
            data: "AA==".into(),
        };
        dialog.paste_image(1, image.clone());
        dialog.paste_image(2, image);
        press_routed(&mut dialog, &table, Key::Down, at);
        let rows = dialog.rows(120, None);
        assert!(
            rows.contains(&"     [Image #1] [Image #2] ← to prev · Esc to cancel".to_owned()),
            "{rows:#?}"
        );
        // Esc, bound to nothing in Select, is attachments:exit here.
        assert!(!press_routed(&mut dialog, &table, Key::Esc, at));
        assert!(dialog
            .rows(120, None)
            .contains(&"     [Image #1] [Image #2] (↓ to select)".to_owned()));
    }

    /// A completed chord of a context the focused row has no use for is spent: it neither acts
    /// nor reaches the row (chunk-b91r404j.js, a completed chord with no handler is consumed).
    #[test]
    fn a_chord_the_row_has_no_use_for_is_spent() {
        let mut table = keybindings::table().to_vec();
        table.push(Binding {
            context: Context::Chat,
            keys: "ctrl+k ctrl+e".into(),
            action: Some("chat:stash".into()),
        });
        let (tx, _rx) = mpsc::channel();
        let mut dialog = Dialog::new(&sample_items()[..1], tx);
        dialog.set_bindings(&table);
        dialog.drawn = true;
        let at = Instant::now();
        for _ in 0..2 {
            press_routed(&mut dialog, &table, Key::Down, at);
        }
        let before = dialog.rows(120, None);
        assert_eq!(
            dialog.input_action(&table, Key::CtrlK, at),
            Some(Route::Spent)
        );
        assert_eq!(
            dialog.input_action(&table, Key::CtrlE, at),
            Some(Route::Spent)
        );
        assert_eq!(dialog.rows(120, None), before);
        // On an option the Chat context has no handler, so Ctrl+K starts no chord.
        press_routed(&mut dialog, &table, Key::Up, at);
        assert_eq!(dialog.input_action(&table, Key::CtrlK, at), None);
    }

    /// A dialog that cannot take an answer yet refuses a removal: the image and the selection
    /// stay (chunk-7efwbsvy.js, the removal returns false when `wouldTakeAnswer` refuses;
    /// chunk-mj5w9p1s.js `svt` then returns before it changes the selection).
    #[test]
    fn a_refused_removal_keeps_the_image_and_the_selection() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/question-attachments-120x40.json"
        ))
        .unwrap();
        let image = Image {
            media_type: "image/png".into(),
            data: fixture["images"]["first"]["pngBase64"]
                .as_str()
                .unwrap()
                .into(),
        };
        let (tx, _rx) = mpsc::channel();
        let mut dialog = Dialog::new(&attachment_items(&fixture["questions"]["color"]), tx);
        dialog.drawn = true;
        let mut transcript = Entries::default();
        for key in [Key::Down, Key::Down] {
            dialog.key(key, (120, 40), &mut transcript);
        }
        dialog.paste_image(1, image.clone());
        dialog.paste_image(2, image);
        dialog.key(Key::Down, (120, 40), &mut transcript);
        let selected = dialog.rows(120, None);
        assert_eq!(dialog.chip_inverse(false), Some((10, 16, 10)));
        dialog.drawn = false;
        for action in ["attachments:remove", "attachments:next", "attachments:exit"] {
            dialog.attachments(action);
        }
        dialog.drawn = true;
        assert_eq!(dialog.rows(120, None), selected);
        assert_eq!(dialog.chip_inverse(false), Some((10, 16, 10)));
    }
}
