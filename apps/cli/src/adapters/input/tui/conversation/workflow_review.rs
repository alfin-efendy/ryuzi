//! The review of a Workflow call that needs approval (F12 R66; ticket 53): its script's
//! description and phases or the script itself, its arguments, and the choices that answer it
//! (fixtures/background/workflow-shell-120x40.json, the r- cases; chunk-9sxvdk0x.js `kn`).

use super::*;
use crate::application::workflow::outline::{self, Group, Kind};
use crate::application::workflow::validation;

#[cfg(test)]
use super::permission_rows::permission_rows;

#[cfg(test)]
mod tests;

const WARNING: &str = "Dynamic workflows can use a lot of tokens quickly by running many \
                       subagents in parallel — which counts against your usage limit. Stop a \
                       running workflow at any time with /workflows, or disable dynamic workflows \
                       in /config.";
const EMPTIED: &str = "(the edited script is empty — approval is unavailable; edit it again, deny \
                       or send feedback)";
const ARGS_WITHHELD: &str = "(value cannot be shown in full — approval withheld; one-time options \
                             only)";
const EDIT_HINT: &str = "  ctrl+g to edit script in $EDITOR";
/// The cells before a choice's label.
const INDENT: usize = 7;
/// The characters of a prompt a phase shows, the last of a longer one an ellipsis.
const SHOWN: usize = 60;
/// The most UTF-16 code units of a script and of its arguments the review shows in full: a longer
/// script cannot be approved (`de`), and longer arguments save no rule (chunk-3ng23a62.js `pD`).
const FULL: usize = 200_000;
/// The cells of a description or of arguments that need no gutter (chunk-3ng23a62.js `eO`).
const PLAIN: usize = 80;

/// What the review dialog holds of its call.
pub(super) struct Review {
    /// The script that runs if the call is allowed.
    script: String,
    args: Option<String>,
    /// The rule the second choice saves, for a call by name whose arguments show in full.
    rule: Option<Rule>,
    workspace: String,
    description: Option<String>,
    /// Empty when the script names no phase and makes no call: the script itself shows.
    phases: Vec<Phase>,
    /// The script shows in place of its phases.
    raw: bool,
    edited: bool,
}

struct Phase {
    title: String,
    detail: Option<String>,
    /// Its calls' prompts, as its second row shows them.
    prompts: String,
}

/// What a choice of the dialog does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    Yes,
    /// Yes, and save the rule for the workflow's name.
    Save,
    /// Show the script, or go back to its phases.
    Toggle,
    No,
}

impl Review {
    /// The review of the call `question` is about, when it is a Workflow call's: its script and
    /// arguments, the rule it offers, and the folder of `places` a saved rule holds in.
    pub(super) fn of(question: &Question, places: Option<&Places>) -> Option<Box<Self>> {
        let review = question.workflow.as_deref()?;
        let rule = match &question.offer {
            Offer::Rule(rule) => Some(rule.clone()),
            _ => None,
        };
        // A string shows as it is, any other value as compact JSON.
        let args = review.args.as_ref().map(|args| match args {
            serde_json::Value::String(text) => text.clone(),
            other => other.to_string(),
        });
        let folder = places.and_then(Places::root);
        let folder = folder.map_or_else(String::new, |root| root.display().to_string());
        Some(Box::new(Self::new(
            review.script.clone(),
            args,
            rule,
            folder,
        )))
    }

    fn new(script: String, args: Option<String>, rule: Option<Rule>, workspace: String) -> Self {
        let withheld = args.as_ref().is_some_and(|args| units(args) > FULL);
        let mut review = Review {
            script,
            args: match withheld {
                true => Some(ARGS_WITHHELD.to_owned()),
                false => args,
            },
            rule: rule.filter(|_| !withheld),
            workspace,
            description: None,
            phases: Vec::new(),
            raw: false,
            edited: false,
        };
        review.read();
        review
    }

    /// Reads the script's description and phases: those of its `meta`, each with the calls that
    /// stand where it does, then the calls left over, or the calls alone. A script that cannot
    /// be approved shows neither.
    fn read(&mut self) {
        if self.unapprovable().is_some() {
            (self.description, self.phases) = (None, Vec::new());
            return;
        }
        let parts = validation::parts(&self.script);
        let (meta, body) = match &parts {
            Some((meta, body)) => (Some(meta), *body),
            None => (None, self.script.as_str()),
        };
        let mut groups = outline::groups(body).into_iter();
        let declared = meta.and_then(|meta| meta.phases.as_deref()).unwrap_or(&[]);
        let mut phases: Vec<Phase> = declared
            .iter()
            .map(|phase| Phase {
                title: one_line(&phase.title),
                detail: phase.detail.as_deref().map(one_line),
                prompts: groups.next().map_or_else(String::new, |g| preview(&g)),
            })
            .collect();
        phases.extend(groups.map(|group| {
            let title = match &group.kind {
                Kind::Step => "step".to_owned(),
                Kind::Parallel => "parallel × N".to_owned(),
                Kind::Loop(Some(condition)) if !condition.is_empty() => {
                    format!("loop {}", one_line(condition))
                }
                Kind::Loop(_) => "loop".to_owned(),
            };
            Phase {
                title,
                detail: None,
                prompts: preview(&group),
            }
        }));
        self.description = meta.map(|meta| visible(&meta.description, true));
        self.phases = phases;
    }

    pub(super) fn toggle(&mut self) {
        self.raw = !self.raw;
    }

    /// Takes what the editor saved, when it differs from the script shown.
    pub(super) fn edit(&mut self, script: &str) {
        let script = script.replace("\r\n", "\n");
        if script.trim_end_matches('\n') != self.script.trim_end_matches('\n') {
            self.script = script;
            self.raw = false;
            self.edited = true;
            self.read();
        }
    }

    pub(super) fn script(&self) -> &str {
        &self.script
    }

    /// The script, when the user edited it: what an answer that allows the call carries.
    pub(super) fn edited_script(&self) -> Option<String> {
        self.edited.then(|| self.script.clone())
    }

    /// Why the script cannot be approved: it is empty, or too long to be shown in full.
    fn unapprovable(&self) -> Option<String> {
        if self.script.trim().is_empty() {
            return Some(EMPTIED.to_owned());
        }
        let units = units(&self.script);
        (units > FULL).then(|| {
            format!(
                "(script of {} characters cannot be shown in full — approval is unavailable; deny \
                 or send feedback)",
                grouped(units)
            )
        })
    }

    /// The choices and their labels. A script that cannot be approved leaves No alone.
    pub(super) fn choices(&self) -> Vec<(Choice, String)> {
        let mut choices = Vec::new();
        if self.unapprovable().is_none() {
            choices.push((Choice::Yes, "Yes, run it".to_owned()));
            if let Some(name) = self.rule.as_ref().and_then(|rule| rule.content.as_deref()) {
                let name = one_line(name);
                let folder = visible(&self.workspace, false);
                let label = format!("Yes, and don't ask again for {name} in {folder}");
                choices.push((Choice::Save, label));
            }
            if !self.phases.is_empty() {
                let label = match self.raw {
                    true => "View workflow summary",
                    false => "View raw script",
                };
                choices.push((Choice::Toggle, label.to_owned()));
            }
        }
        choices.push((Choice::No, "No".to_owned()));
        choices
    }

    pub(super) fn choice(&self, index: usize) -> Option<Choice> {
        self.choices().get(index).map(|(choice, _)| *choice)
    }

    /// The script between two dashed rules, its lines numbered, each broken by cell, its tabs
    /// taken to the next eighth column.
    fn code(&self, width: usize) -> Vec<String> {
        let rule = format!("  {}", "╌".repeat(width.saturating_sub(4)));
        let script = self.script.strip_suffix('\n').unwrap_or(&self.script);
        let digits = script.split('\n').count().to_string().len();
        let room = width.saturating_sub(10 + digits).max(1);
        let mut rows = vec![rule.clone()];
        for (index, line) in script.split('\n').enumerate() {
            let mut expanded = String::new();
            for (n, part) in line.split('\t').enumerate() {
                if n > 0 {
                    let used = wrap::cells(&expanded);
                    expanded.push_str(&" ".repeat(8 - used % 8));
                }
                expanded.push_str(part);
            }
            let shown = visible(&expanded, false);
            for (n, piece) in wrap::graphemes(&shown, room).into_iter().enumerate() {
                rows.push(match n {
                    0 => format!("    {:>digits$} {piece}", index + 1),
                    _ => format!("{}{piece}", " ".repeat(5 + digits)),
                });
            }
        }
        rows.push(rule);
        rows
    }

    /// The phases, each with its number and, under it, its calls' prompts.
    fn summary(&self, width: usize) -> Vec<String> {
        let mut rows = vec!["  Phases:".to_owned()];
        let room = width.saturating_sub(4);
        for (index, phase) in self.phases.iter().enumerate() {
            let detail = (phase.detail.as_ref()).map_or_else(String::new, |d| format!(" — {d}"));
            let title = format!("  {}. {}{detail}", index + 1, phase.title);
            rows.extend(indented(&title, room));
            if !phase.prompts.is_empty() {
                rows.extend(indented(&format!("     {}", phase.prompts), room));
            }
        }
        rows
    }

    /// The dialog's rows above its choices.
    fn head(&self, width: usize) -> Vec<String> {
        let room = width.saturating_sub(4);
        let mut rows = vec![
            String::new(),
            "─".repeat(width),
            " Run a dynamic workflow?".to_owned(),
            String::new(),
        ];
        if let Some(description) = &self.description {
            rows.extend(guttered(description, description, room));
            rows.push(String::new());
        }
        if let Some(why) = self.unapprovable() {
            rows.extend(indented(&why, room));
        } else if self.phases.is_empty() || self.raw {
            rows.extend(self.code(width));
        } else {
            rows.extend(self.summary(width));
        }
        if let Some(args) = &self.args {
            rows.push(String::new());
            let args = visible(args, true);
            rows.extend(guttered(&format!("args: {args}"), &args, room));
        }
        rows.push(String::new());
        rows.extend(indented(WARNING, room));
        rows.push(String::new());
        rows
    }
}

/// `text` with each control, format character and character that draws nothing shown by its code,
/// so that nothing of what the user approves is hidden; line feeds stay in a `multiline` text. An
/// emoji sequence keeps the selector, joiners and tags it is made of (chunk-sgwgm3b0.js `Iae`,
/// `pf`; chunk-9w54w8k8.js `uBi`).
fn visible(text: &str, multiline: bool) -> String {
    static HIDDEN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        // A keycap, a flag of two letters or of a nation the reference keeps, or emoji joined.
        let one = r"(?:\p{Emoji_Modifier_Base}\p{Emoji_Modifier}|[\p{Emoji}--[0-9\#*]]\u{FE0F}|\p{Emoji_Presentation})";
        let nation = r"\u{E0067}\u{E0062}(?:\u{E0065}\u{E006E}\u{E0067}|\u{E0073}\u{E0063}\u{E0074}|\u{E0077}\u{E006C}\u{E0073})\u{E007F}";
        let emoji = format!(
            r"[0-9\#*]\u{{FE0F}}\u{{20E3}}|\p{{Regional_Indicator}}{{2}}|\u{{1F3F4}}{nation}|{one}(?:\u{{200D}}{one})*"
        );
        let hidden = r"[\p{Cc}\p{Cf}\p{Cn}\p{Zl}\p{Zp}\p{Default_Ignorable_Code_Point}\u{2800}\u{1107F}\u{16FE4}\u{10EEEE}]";
        regex::Regex::new(&format!(r"(?<emoji>{emoji})|\r\n|{hidden}")).expect("a fixed pattern")
    });
    let shown = |found: &regex::Captures<'_>| match &found[0] {
        "\r\n" | "\n" if multiline => "\n".to_owned(),
        emoji if found.name("emoji").is_some() => emoji.to_owned(),
        hidden => hidden.chars().flat_map(char::escape_default).collect(),
    };
    HIDDEN.replace_all(text, shown).into_owned()
}

/// `text` as one row's worth of words: white space runs as one space, and controls and format
/// characters shown as text.
pub(super) fn one_line(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    visible(&text, false)
}

/// `text` wrapped in `room` cells, each row two cells in.
fn indented(text: &str, room: usize) -> Vec<String> {
    wrap::hard(text, room)
        .into_iter()
        .map(|line| format!("  {line}"))
        .collect()
}

/// `text` as [`indented`] wraps it, behind a gutter when `value`, what it shows, has more than one
/// line or [`PLAIN`] cells.
fn guttered(text: &str, value: &str, room: usize) -> Vec<String> {
    if !value.contains('\n') && wrap::cells(value) <= PLAIN {
        return indented(text, room);
    }
    wrap::hard(text, room.saturating_sub(2))
        .into_iter()
        .map(|line| format!("  │ {line}"))
        .collect()
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `count` with a comma before each group of three digits.
fn grouped(count: usize) -> String {
    let digits = count.to_string();
    let mut shown = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            shown.push(',');
        }
        shown.push(digit);
    }
    shown
}

/// The first two different prompts of `group`, each cut, and how many more there are.
fn preview(group: &Group) -> String {
    let mut prompts: Vec<&str> = Vec::new();
    for prompt in &group.prompts {
        if !prompt.is_empty() && !prompts.contains(&prompt.as_str()) {
            prompts.push(prompt);
        }
    }
    let shown: Vec<String> = prompts
        .iter()
        .take(2)
        .map(|prompt| {
            let prompt = one_line(prompt);
            let mut units = 0;
            let kept: String = prompt
                .chars()
                .take_while(|c| {
                    units += c.len_utf16();
                    units < SHOWN
                })
                .collect();
            match prompt.encode_utf16().count() > SHOWN {
                true => format!("· \"{kept}…\""),
                false => format!("· \"{prompt}\""),
            }
        })
        .collect();
    let mut shown = shown.join("  ");
    if prompts.len() > 2 {
        shown.push_str(&format!("  +{} more", prompts.len() - 2));
    }
    shown
}

/// The rows of choice `index`, labelled `label`, and the cursor cell of its input, as its row
/// from the first of them and its column.
fn choice_rows(
    prompt: &Prompt,
    index: usize,
    label: &str,
    width: usize,
) -> (Vec<String>, Option<(usize, usize)>) {
    let focused = index == prompt.focus;
    let marker = if focused { '❯' } else { ' ' };
    let room = width.saturating_sub(INDENT + 2).max(1);
    let (label, before) = match prompt.input(index) {
        Some(input) => {
            let (label, before) = prompt.amend_label(index, &input.words);
            let to_cursor = label[..before + input.byte()].to_owned();
            (label, focused.then_some(to_cursor))
        }
        None => (label.to_owned(), None),
    };
    let rows = wrap::hard(&label, room)
        .iter()
        .enumerate()
        .map(|(at, line)| match at {
            0 => format!("  {marker} {}. {}", index + 1, line.trim_end_matches(' ')),
            _ => format!("{}{}", " ".repeat(INDENT), line.trim_end_matches(' ')),
        })
        .collect();
    let cursor = before.map(|to_cursor| {
        let lines = wrap::hard(&to_cursor, room);
        let last = lines.len() - 1;
        (last, INDENT + wrap::cells(&lines[last]))
    });
    (rows, cursor)
}

/// The dialog of `review` on a screen `width` columns wide and `height` rows high, and the cells
/// of each choice in `options`. One taller than the screen shows its end, and how many rows are
/// above it.
pub(super) fn rows(
    prompt: &Prompt,
    review: &Review,
    width: usize,
    height: usize,
    options: &mut Options,
) -> Vec<String> {
    let mut rows = review.head(width);
    for (index, (_, label)) in review.choices().iter().enumerate() {
        let from = rows.len();
        rows.extend(choice_rows(prompt, index, label, width).0);
        options.add_choice(from..rows.len(), width, index);
    }
    rows.extend([
        String::new(),
        format!(" {}", prompt.hint()),
        EDIT_HINT.to_owned(),
    ]);
    let (rows, hidden) = view::fitted(rows, height);
    options.cut(hidden);
    rows
}

/// The cursor cell of the focused choice's input, as its row from the dialog's first and its
/// column.
pub(super) fn cursor(
    prompt: &Prompt,
    review: &Review,
    width: usize,
    height: usize,
) -> Option<(usize, usize)> {
    let choices = review.choices();
    let (_, label) = choices.get(prompt.focus)?;
    let (row, column) = choice_rows(prompt, prompt.focus, label, width).1?;
    let first = format!("  ❯ {}. ", prompt.focus + 1);
    let at = rows(prompt, review, width, height, &mut Options::default())
        .iter()
        .position(|shown| shown.starts_with(&first))?;
    Some((at + row, column))
}

impl Conversation {
    /// The script of the open Workflow review, which ctrl+g edits.
    pub(in super::super) fn reviewed_script(&self) -> Option<&str> {
        match &self.panel {
            Some(Panel::Permission(prompt)) => prompt.workflow.as_deref().map(Review::script),
            _ => None,
        }
    }

    /// Puts what the editor saved in the open review.
    pub(in super::super) fn script_edited(&mut self, script: &str) {
        if let Some(Panel::Permission(prompt)) = &mut self.panel {
            if let Some(review) = &mut prompt.workflow {
                review.edit(script);
                prompt.focus = 0;
            }
        }
    }
}
