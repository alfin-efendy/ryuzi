//! Collect single- or multi-choice answers for a pending AskUserQuestion call.
use super::composer::{editor_name, normalize_paste};
use super::conversation::web_permission_text;
use super::glyphs::glyphs;
use super::keys::Key;
use super::view::Entry;
use super::wrap;
use crate::application::tools::{
    question::{self, Item},
    Answer, Report,
};
use std::cell::Cell;
use std::sync::mpsc::Sender;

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
    reply: Sender<Answer>,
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
            reply,
        }
    }

    fn has_submit_tab(&self) -> bool {
        self.items.len() > 1 || self.items.first().is_some_and(|item| item.multi_select)
    }

    fn on_review(&self) -> bool {
        self.page == self.items.len()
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
                Some(_) if !state.other.trim().is_empty() => vec![state.other.clone()],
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

    fn move_to(&mut self, page: usize) {
        self.page = page;
        // Every page change clears the drawn mark so keys read before the new page's frame is
        // written and published are dropped. Ryuzi's own rule until the comparator is measured.
        self.drawn = false;
        self.page_changed = true;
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
        if !self.drawn || self.on_review() {
            return;
        }
        let pasted = normalize_paste(text, false);
        if pasted.is_empty() {
            return;
        }
        let item = &self.items[self.page];
        let state = &mut self.states[self.page];
        state.focus = item.options.len();
        state.other.push_str(&pasted);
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

    pub fn on_other(&self) -> bool {
        self.drawn
            && !self.on_review()
            && self.states[self.page].focus == self.items[self.page].options.len()
    }

    pub fn edit_other(&mut self, console: &mut super::Console) {
        let state = &mut self.states[self.page];
        if let Ok(text) = super::editor::edit_draft(console, &state.other) {
            let edited = normalize_paste(&text, false);
            if edited != state.other {
                state.other = edited;
                state.other_selected = !state.other.is_empty();
            }
        }
    }

    pub fn key(
        &mut self,
        key: Key,
        (width, height): (usize, usize),
        transcript: &mut Vec<Entry>,
    ) -> bool {
        if matches!(key, Key::Esc | Key::CtrlC) {
            return self.finish(Answer::No, transcript);
        }
        if !self.drawn {
            return false;
        }
        if self.on_review() {
            let key = match key {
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
                    return self.finish(Answer::Selected(self.all_answers()), transcript);
                }
                Key::Enter => return self.finish(Answer::No, transcript),
                _ => {}
            }
            return false;
        }
        let count = self.items[self.page].options.len();
        let multi = self.items[self.page].multi_select;
        let max_focus = if multi { count + 2 } else { count + 1 };
        // Numbered choices act like Enter. Other just takes focus, then digits are text.
        let key = match key {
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
            Key::Char(c) if in_other => {
                let state = &mut self.states[self.page];
                state.other.push(c);
                if multi {
                    state.other_selected = !state.other.is_empty();
                }
            }
            Key::Backspace if in_other => {
                let state = &mut self.states[self.page];
                state.other.pop();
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
            Key::Enter if in_other && self.states[self.page].other.trim().is_empty() => {}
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

    fn finish(&self, answer: Answer, transcript: &mut Vec<Entry>) -> bool {
        let entry = match &answer {
            Answer::Selected(answers) => {
                let result: Vec<String> = self
                    .items
                    .iter()
                    .filter_map(|item| {
                        let (_, values) = answers
                            .iter()
                            .find(|(q, v)| q == &item.question && !v.is_empty())?;
                        let value = question::format_answer(item, values);
                        Some(format!("· {} → {}", shown(&item.question), shown(&value)))
                    })
                    .collect();
                (!result.is_empty()).then(|| Entry::Answered {
                    row: "● Answered Ryuzi's questions:".into(),
                    result,
                })
            }
            _ => {
                let result = self
                    .items
                    .iter()
                    .map(|item| {
                        let labels = item
                            .options
                            .iter()
                            .map(|(l, _)| shown(l))
                            .collect::<Vec<_>>();
                        format!("· {} ({})", shown(&item.question), labels.join(" / "))
                    })
                    .collect();
                Some(Entry::Answered {
                    row: "● Declined to answer Ryuzi's questions:".into(),
                    result,
                })
            }
        };
        if let Some(entry) = entry {
            transcript.push(entry);
        }
        let _ = self.reply.send(answer);
        true
    }

    pub fn cursor(&self, planning: bool) -> Option<(usize, usize)> {
        if self.on_review() {
            return None;
        }
        let item = &self.items[self.page];
        let state = &self.states[self.page];
        let count = item.options.len();
        (state.focus == count).then(|| {
            let prefix = if item.multi_select { 9 } else { 5 };
            (
                5 + count * 2 + 2 * usize::from(planning),
                prefix + wrap::cells(&shown(&state.other)),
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

    pub fn rows(&self, width: usize, plan: Option<&std::path::Path>) -> Vec<String> {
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
            rows.push(format!("{p0} 1. Submit answers"));
            rows.push(format!("{p1} 2. Cancel"));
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
            if item.multi_select {
                for (i, (label, description)) in item.options.iter().enumerate() {
                    let pointer = if i == state.focus { '❯' } else { ' ' };
                    let mark = if state.selected.contains(&i) {
                        '✔'
                    } else {
                        ' '
                    };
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
                rows.push(format!("{pointer}    {button}"));
                rows.push(rule);
                let pointer = focused_mark(count + 2 == state.focus, glyphs().pointer);
                rows.push(format!("{pointer} {}. Chat about this", count + 2));
            } else {
                for (i, (label, description)) in item.options.iter().enumerate() {
                    let pointer = focused_mark(i == state.focus, glyphs().pointer);
                    let tick = match state.single == Some(i) {
                        true => format!(" {}", glyphs().tick),
                        false => String::new(),
                    };
                    rows.push(format!("{pointer} {}. {}{tick}", i + 1, shown(label)));
                    rows.push(format!("     {}", shown(description)));
                }
                let pointer = focused_mark(count == state.focus, glyphs().pointer);
                let tick = match state.single == Some(count) && !state.other.trim().is_empty() {
                    true => format!(" {}", glyphs().tick),
                    false => String::new(),
                };
                let other = if state.other.is_empty() {
                    "Type something."
                } else {
                    &state.other
                };
                rows.push(format!("{pointer} {}. {}{tick}", count + 1, shown(other)));
                rows.push(rule);
                let pointer = focused_mark(count + 1 == state.focus, glyphs().pointer);
                rows.push(format!("{pointer} {}. Chat about this", count + 2));
            }
            rows.push(String::new());
            let nav = if self.items.len() == 1 {
                "↑/↓ to navigate"
            } else {
                "Tab/Arrow keys to navigate"
            };
            let mut hint = format!("Enter to select · {nav}");
            if state.focus >= count {
                hint.push_str(&format!(" · ctrl+g to edit in {}", editor_name()));
            }
            rows.push(format!("{hint} · Esc to cancel"));
        }
        let (last_width, prev) = self.min_height.get();
        let min_height = if last_width == width {
            prev.max(rows.len())
        } else {
            rows.len()
        };
        self.min_height.set((width, min_height));
        rows.resize(min_height, String::new());
        rows
    }
}

pub(super) fn error(report: &Report, content: &str, transcript: &mut Vec<Entry>) {
    let reason = match report {
        Report::Refused => "Invalid tool parameters".into(),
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
                multi_select: true,
            },
            Item {
                header: "Size".into(),
                question: "Which size?".into(),
                options: vec![
                    ("Small".into(), "Small option".into()),
                    ("Large".into(), "Large option".into()),
                ],
                multi_select: false,
            },
        ]
    }

    #[test]
    fn single_multi_select_shows_submit_tab_and_review() {
        let items = vec![sample_items().remove(1)];
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&items, tx);
        let mut transcript = Vec::new();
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
        assert_eq!(dialog.cursor(false), Some((11, 9)));
        for c in "D E".chars() {
            assert!(!dialog.key(Key::Char(c), (120, 40), &mut transcript));
        }
        assert_eq!(dialog.cursor(false), Some((11, 12)));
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
        let mut transcript = Vec::new();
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
        let mut transcript = Vec::new();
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
        let mut transcript = Vec::new();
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
            assert!(!dialog.key(Key::Up, (120, 40), &mut Vec::new()));
            assert_eq!(dialog.rows(120, None), before);
        }
    }

    #[test]
    fn return_visits_and_up_on_option_one_follow_the_paging_recording() {
        // tests/fixtures/terminal/question-paging-120x40.json, paging-up-top and paging-submit.
        let items = sample_items();
        let (tx, rx) = mpsc::channel();
        let mut dialog = Dialog::new(&items, tx);
        let mut transcript = Vec::new();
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
        let mut transcript = Vec::new();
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
        let mut transcript = Vec::new();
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
        let mut transcript = Vec::new();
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
        let mut transcript = Vec::new();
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
        let mut transcript = Vec::new();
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
}
