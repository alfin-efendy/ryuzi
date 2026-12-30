//! Setting the composer up: building it, and what the shell gives or takes from it outside a key.

use std::sync::Arc;

use super::completion::listed_column;
use super::*;

impl Composer {
    /// A composer that offers the commands of `catalog` and the paths of `paths`.
    pub fn new(catalog: Catalog, paths: Option<Box<dyn Paths>>) -> Composer {
        Composer {
            column: listed_column(&catalog),
            catalog,
            files: paths.map(|source| Files {
                source: Arc::from(source),
                index: Reading::Idle,
                folder: Default::default(),
            }),
            ..Composer::default()
        }
    }

    /// The @ list offers `agents` from now on.
    pub fn set_agents(&mut self, agents: Vec<Agent>) {
        self.agents = agents;
    }

    /// The composer, offering `agents` in the @ list too.
    pub fn with_agents(self, agents: Vec<Agent>) -> Composer {
        Composer { agents, ..self }
    }

    /// Offers `/stop`, in this catalog and the ones that replace it: the composer of a
    /// background Session's shell.
    pub fn offer_stop(&mut self) {
        self.background_session = true;
        self.catalog = std::mem::take(&mut self.catalog).in_background_session();
        self.column = listed_column(&self.catalog);
    }

    /// Takes `/workflows` out of this catalog and the ones that replace it, with workflows off
    /// (fixtures/background/workflow-switches-120x40.json).
    pub fn withdraw_workflows(&mut self) {
        self.no_workflows = true;
        self.catalog = std::mem::take(&mut self.catalog).without("workflows");
        self.column = listed_column(&self.catalog);
    }

    /// Takes `/background`, and its alias `/bg`, out of this catalog and the ones that replace
    /// it, with the agent view off (fixtures/background/bg-disabled-120x40.json).
    pub fn withdraw_background(&mut self) {
        self.no_background = true;
        self.catalog = std::mem::take(&mut self.catalog).without("background");
        self.column = listed_column(&self.catalog);
    }

    /// Describes `/terminal-setup` in the menu with `description`, in this catalog and the ones
    /// that replace it.
    pub fn set_terminal_setup(&mut self, description: String) {
        self.catalog.describe("terminal-setup", &description);
        self.terminal_setup = Some(description);
    }

    /// Whether this launch configured any MCP server; without one `/mcp` keeps its old answer.
    pub fn set_mcp_configured(&mut self, configured: bool) {
        self.mcp_configured = configured;
    }

    /// The Active Model's effort levels, which `/effort` offers rows for.
    pub fn set_effort_levels(&mut self, levels: Vec<String>) {
        if self.effort_levels == levels {
            return;
        }
        self.effort_levels = levels;
        self.refresh_effort_choices();
    }

    /// Recomputes an open `/effort` choice list after the Active Model's levels change, keeping
    /// the selected row's value. A closed or dismissed list stays closed; other lists and the
    /// hint stay as they are.
    fn refresh_effort_choices(&mut self) {
        if self.dismissed {
            return;
        }
        let text = self.draft.text();
        let Some((name, _)) = text.strip_prefix('/').and_then(|rest| rest.split_once(' ')) else {
            return;
        };
        if self
            .command_for_draft(name)
            .is_none_or(|command| command.name != "effort")
        {
            return;
        }
        let Some(List::Choices {
            choices: was,
            selected,
            ..
        }) = &self.list
        else {
            return;
        };
        let (was, selected) = (was.clone(), *selected);
        let due = self.choices(&text);
        self.list = match due {
            Some(List::Choices {
                choices,
                described,
                narrowed,
                ..
            }) => {
                let selected = selected.map(|at| {
                    was.get(at)
                        .and_then(|value| choices.iter().position(|choice| *choice == *value))
                        .unwrap_or(0)
                });
                Some(List::Choices {
                    choices,
                    described,
                    narrowed,
                    selected,
                })
            }
            _ => None,
        };
    }

    /// Rebuilds the open menu when disk contributions change. Old rows index the old catalog,
    /// so recover the highlighted contribution before replacing either.
    pub fn set_catalog(&mut self, mut catalog: Catalog, now: Instant) {
        if self.background_session {
            catalog = catalog.in_background_session();
        }
        if self.no_workflows {
            catalog = catalog.without("workflows");
        }
        if self.no_background {
            catalog = catalog.without("background");
        }
        catalog.set_terminal(self.classic, super::super::wheel::jetbrains());
        if let Some(description) = &self.terminal_setup {
            catalog.describe("terminal-setup", description);
        }
        self.column = listed_column(&catalog);
        let selected = match self.list.take() {
            Some(List::Commands { found, selected }) => selected.map(|at| {
                let row = &found[at];
                CompletedPrompt {
                    typed: self.typed(row),
                    command: self.catalog.get(row.index).clone(),
                }
            }),
            Some(List::NoMatch) => None,
            list => {
                self.list = list;
                self.catalog = catalog;
                return;
            }
        };
        self.catalog = catalog;
        self.refresh(true, now);
        if let Some(old) = selected {
            let retained = match &self.list {
                Some(List::Commands { found, .. }) => self.row_for(found, &old),
                _ => None,
            };
            if let Some(List::Commands { selected, .. }) = &mut self.list {
                *selected = retained;
            }
            if retained.is_none() && old.command.file.is_some() {
                self.replaced_prompt = Some(old);
            }
        }
    }

    pub(super) fn row_for(&self, found: &[Found], prompt: &CompletedPrompt) -> Option<usize> {
        found.iter().position(|row| {
            prompt.command.same_entry(self.catalog.get(row.index))
                && prompt.typed == self.typed(row)
        })
    }

    /// Whether a Ctrl+C read at `read` is the second press of the double press, within the
    /// window of a first press that armed it.
    pub(in super::super) fn exit_armed(&self, read: Instant) -> bool {
        self.last_ctrl_c.is_some_and(|at| read < at + EXIT_WINDOW)
    }

    pub(in super::super) fn interrupt(&mut self, read: Instant, modal: bool) -> bool {
        if self.last_ctrl_c.is_some_and(|at| read < at + EXIT_WINDOW) {
            self.last_ctrl_c = None;
            self.last_exit = None;
            self.exit = None;
            return true;
        }
        self.last_ctrl_c = Some(read);
        if modal {
            self.last_exit = Some((ExitKey::CtrlC, read));
            self.exit = Some((ExitKey::CtrlC, read));
        }
        false
    }

    /// The text of `--prefill` as the draft at launch, the cursor at its end, with its notice
    /// under the draft (fixtures/terminal/prefill-at-launch-120x40.json). A second line shows the
    /// editor hint as a typed one does.
    pub fn prefill(&mut self, text: &str, now: Instant) {
        let lines = self.draft.lines();
        self.draft.set(text, true);
        self.prefilled = Some(hints_paste::prefilled(text));
        self.update_hints(lines, now);
    }

    pub fn draft(&self) -> &Draft {
        &self.draft
    }

    /// A click on cell `column` of the draft's `row`, its text wrapped at `width` cells: the
    /// cursor goes to the character there ([`Draft::offset_at`]), and Vim forgets the column it
    /// kept (fixtures/terminal/draft-clicks-120x40.json).
    pub(in super::super) fn click_draft(&mut self, row: usize, column: usize, width: usize) {
        let at = self.draft.offset_at(width, row, column);
        self.draft.set_cursor(at);
        if let Some(vim) = self.vim.as_mut() {
            vim.forget_column();
        }
    }

    /// The shortcuts footer gets first refusal on composer input, even before
    /// Escape can interrupt a running Turn. Other keys keep their usual handling.
    pub(in super::super) fn shortcut_input(&mut self, input: &Input, has_room: bool) -> bool {
        if !has_room && *input == Input::Key(Key::Char('?')) {
            self.shortcuts = false;
            return false;
        }
        if self.shortcuts {
            if *input == Input::Key(Key::Down) {
                return true;
            }
            self.shortcuts = false;
            return matches!(
                input,
                Input::Key(Key::Char('?') | Key::Esc | Key::Backspace | Key::Enter)
            );
        }
        if *input == Input::Key(Key::Char('?')) && self.draft.is_empty() {
            self.empty_esc = None;
            self.last_exit = None;
            self.exit = None;
            self.shortcuts = true;
            return true;
        }
        false
    }

    /// A withdrawn Turn's `prompt` comes back as the draft, the cursor at its end; a draft typed
    /// meanwhile stays instead.
    pub fn restore(&mut self, prompt: impl Into<Draft>, command: Option<Command>) {
        if self.draft.is_empty() {
            self.draft = prompt.into();
            self.completed_prompt = command.and_then(|command| {
                let typed = self
                    .draft
                    .text()
                    .strip_prefix('/')?
                    .split_whitespace()
                    .next()?
                    .to_owned();
                Some(CompletedPrompt { typed, command })
            });
        }
    }

    /// Complete a bare command so its argument hint follows the draft
    /// (rewind-edges-120x40.json, clearrestore).
    pub fn restore_prompt(&mut self, prompt: &str) {
        if prompt
            .strip_prefix('/')
            .and_then(|name| self.catalog.find(name))
            .is_some()
        {
            self.restore(format!("{prompt} ").as_str(), None);
        } else {
            self.restore(prompt, None);
        }
    }

    /// Offers the commands of `renderer` and reports whether the renderer changed.
    pub fn set_renderer(&mut self, renderer: Renderer) -> bool {
        let previous = self.classic;
        self.classic = renderer == Renderer::Classic;
        self.catalog
            .set_terminal(self.classic, super::super::wheel::jetbrains());
        self.column = listed_column(&self.catalog);
        self.list = None;
        self.classic != previous
    }

    /// Whether more characters typed in the same write follow the next key. Text typed in one
    /// write is one change, as the comparator reads it: the list is made again after its last
    /// character, from the list open before the write (evidence
    /// c248d0ad-740f-4286-9035-b8d30907ff42, atopen2120).
    pub fn set_typing(&mut self, more: bool) {
        self.typing = more;
    }

    /// Whether more characters typed in the same write follow the key being read.
    pub fn typing(&self) -> bool {
        self.typing
    }
}
