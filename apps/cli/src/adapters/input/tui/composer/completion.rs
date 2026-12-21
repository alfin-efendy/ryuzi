//! The lists the composer offers: the command menu, a command's choices and the @ list, the
//! keys an open list takes, and what Tab and Enter complete from it.

use super::*;

impl Composer {
    /// The menu owns Esc even when there is a running Turn behind it.
    pub(in super::super) fn dismiss_list(&mut self, read: Instant, now: Instant) {
        self.list = None;
        self.dismissed = true;
        if self.redrawn_clearing {
            self.redrawn_clearing = false;
            self.last_esc = Some(read);
            self.esc = Some(now);
        }
    }

    /// The keys an open list takes: Up and Down, and Ctrl+P and Ctrl+N as they do, move its
    /// selection and wrap, Tab completes, Enter chooses and Esc closes it. Returns the effects,
    /// and whether the list is to be made again from the draft; `None` when the list does not
    /// take the key. The no-match row takes no key: Esc there arms and clears as with the list
    /// closed, and the row stays; Ctrl+P there recalls the history as Up does (chunk-7efwbsvy.js
    /// `Ni`, `Wi`; fixtures/terminal/suggestion-queue-keys-120x40.json, lists).
    pub(super) fn list_key(
        &mut self,
        key: Key,
        read: Instant,
        now: Instant,
    ) -> Option<(Vec<Effect>, bool)> {
        let key = match key {
            Key::CtrlP => Key::Up,
            Key::CtrlN => Key::Down,
            key => key,
        };
        let narrowed = matches!(
            self.list.as_ref(),
            Some(List::Choices { narrowed: true, .. })
        );
        if narrowed && key != Key::Esc {
            return None;
        }
        let down = key == Key::Down;
        match (key, self.list.as_mut()?) {
            (_, List::NoMatch) => None,
            // No recording shows Esc on an argument list; a closed list follows the command
            // menu's recorded Esc (fixtures/discovery/esc-in-filtered-menu.json). A list an edit
            // redrew after ending armed clearing arms it again here, as an ordinary first Esc does.
            (Key::Esc, _) => {
                self.dismiss_list(read, now);
                Some((Vec::new(), false))
            }
            (
                Key::Up | Key::Down,
                List::Emoji {
                    matches, selected, ..
                },
            ) => {
                *selected = step(Some(*selected), matches.len(), down);
                Some((Vec::new(), false))
            }
            (
                Key::Tab | Key::Enter,
                List::Emoji {
                    start,
                    matches,
                    selected,
                },
            ) => {
                self.draft
                    .replace_before_cursor(*start, &format!("{} ", matches[*selected].1));
                Some((Vec::new(), true))
            }
            (Key::Up | Key::Down, List::Commands { found, selected }) => {
                *selected = Some(step(*selected, found.len(), down));
                Some((Vec::new(), false))
            }
            (
                Key::Up | Key::Down,
                List::Mentions {
                    suggestions,
                    selected,
                    ..
                },
            ) => {
                *selected = Some(step(*selected, suggestions.len(), down));
                Some((Vec::new(), false))
            }
            (
                Key::Up | Key::Down,
                List::Choices {
                    choices, selected, ..
                },
            ) => {
                *selected = Some(step(*selected, choices.len(), down));
                Some((Vec::new(), false))
            }
            // Tab inserts the selected choice, or the first, with no space after it.
            (
                Key::Tab,
                List::Choices {
                    choices, selected, ..
                },
            ) => {
                let choice = choices[selected.unwrap_or(0)];
                self.draft.insert(choice);
                Some((Vec::new(), true))
            }
            // Tab completes the first result when neither a row nor a draft completion is held.
            (Key::Tab, List::Commands { found, selected }) => {
                if let Some(prompt) = self.completed_prompt.as_ref().filter(|prompt| {
                    selected.is_none() && self.draft.text().strip_prefix('/') == Some(&prompt.typed)
                }) {
                    self.draft.set(&format!("/{} ", prompt.typed), true);
                    return Some((Vec::new(), true));
                }
                let found = found[selected.unwrap_or(0)].clone();
                let typed = self.typed(&found);
                self.draft.clear();
                self.draft.insert(&format!("/{typed} "));
                let command = self.catalog.get(found.index);
                self.completed_prompt = command.file.as_ref().map(|_| CompletedPrompt {
                    typed,
                    command: command.clone(),
                });
                Some((Vec::new(), true))
            }
            (
                Key::Enter,
                List::Commands {
                    found,
                    selected: Some(at),
                },
            ) => {
                let found = found[*at].clone();
                Some((self.choose(found, now), false))
            }
            (Key::Tab, List::Mentions { .. }) => Some(self.complete_mention(true)),
            (Key::Enter, List::Mentions { selected, .. }) if selected.is_some() => {
                Some(self.complete_mention(false))
            }
            _ => None,
        }
    }

    /// Enter on a menu entry: runs the command, or, for one Ryuzi does not run yet, leaves its
    /// name in the draft with the menu closed.
    fn choose(&mut self, found: Found, now: Instant) -> Vec<Effect> {
        let command = self.catalog.get(found.index).clone();
        // The /plugin menu offers "plugins" even on an exact match. Keep
        // the submitted spelling for history and the Session echo.
        if command.name == "plugin"
            && command.file.is_none()
            && command_query(&self.draft.text())
                .is_some_and(|name| self.command_for_draft(name) == Some(&command))
        {
            return self.enter(now);
        }
        let typed = self.typed(&found);
        let history = vec![Effect::History(format!("/{typed}").as_str().into())];
        if let Some(effects) = self.run(&command, &typed, "", history) {
            return effects;
        }
        self.draft.clear();
        self.draft.insert(&format!("/{}", command.name));
        self.list = None;
        self.dismissed = true;
        Vec::new()
    }

    /// What Tab completes and Enter runs for a menu entry: the alias it shows (evidence 72a1d676,
    /// atab120), unless a user or project command has that name, and its command's name
    /// otherwise. The exception keeps the draft naming the entry's command; it was read from the
    /// reference and is not measured.
    pub(super) fn typed(&self, found: &Found) -> String {
        let command = self.catalog.get(found.index);
        match &found.alias {
            Some(alias) if self.catalog.find(alias) == Some(command) => alias.clone(),
            _ => command.name.clone(),
        }
    }

    /// Tab or Enter in the @ list. Tab replaces the query with the suggestions' longest common
    /// prefix when that is longer, and keeps the list; otherwise the selected suggestion, or the
    /// first, replaces the query, followed by a space: a path, or an agent's label in quotes.
    fn complete_mention(&mut self, tab: bool) -> (Vec<Effect>, bool) {
        let Some(List::Mentions {
            token,
            suggestions,
            selected,
        }) = self.list.take()
        else {
            return (Vec::new(), false);
        };
        let prefix = mentions::common_prefix(&suggestions);
        if tab && prefix.chars().count() > token.query.chars().count() {
            let text = match token.quoted {
                true => prefix,
                false => mentions::replacement(&prefix, false),
            };
            self.draft.replace_before_cursor(token.start, &text);
            let (chars, cursor) = (self.draft.chars(), self.draft.cursor());
            self.list = mentions::token(chars, cursor)
                .or_else(|| mentions::continued(chars, cursor))
                .map(|token| List::Mentions {
                    token,
                    suggestions,
                    selected,
                });
            return (Vec::new(), false);
        }
        let chosen = suggestions[selected.unwrap_or(0)].text();
        let text = match token.quoted {
            true => format!("{chosen}\" "),
            false => mentions::replacement(&chosen, true),
        };
        self.draft.replace_before_cursor(token.start, &text);
        (Vec::new(), true)
    }

    /// Makes the list again from the draft: the command menu while the draft is '/' and a word,
    /// a command's choices while it is the command's name and a space, the @ list while the
    /// cursor ends an @ token, or, while the @ list is open, a word it goes on listing for. A
    /// selection is kept when the list is the same, unless the text was `edited`. `now` is when.
    pub(super) fn refresh(&mut self, edited: bool, now: Instant) {
        let old = self.list.take();
        // A shell draft opens no list (fixtures/terminal/composer-shell-completion-120x40.json,
        // the lone @).
        if self.dismissed || self.shell {
            return;
        }
        let text = self.draft.text();
        if !self.emoji_disabled && text.contains(':') {
            if let Some(list) = emoji::suggestions(&self.draft, old.as_ref()) {
                self.list = Some(list);
                return;
            }
        }
        let open = matches!(old, Some(List::Mentions { .. }));
        // A trailing space keeps a partial name's matches (/he ), but an
        // exact command owns the space for its choices or argument hint.
        let query = command_query(&text).or_else(|| {
            let name = command_query(text.strip_suffix(' ')?)?;
            (!name.is_empty() && self.command_for_draft(name).is_none()).then_some(name)
        });
        let list = match query {
            Some(query) => self.commands(query),
            None => match self.choices(&text) {
                Some(choices) => Some(choices),
                None => match mentions::token(self.draft.chars(), self.draft.cursor()) {
                    Some(token) => self.mentions(token, now),
                    // An empty word, as after a bare '@', closes the list.
                    None if open => {
                        match mentions::continued(self.draft.chars(), self.draft.cursor()) {
                            Some(token) if !token.query.is_empty() => self.mentions(token, now),
                            _ => None,
                        }
                    }
                    None => None,
                },
            },
        };
        self.list = match (list, old) {
            (
                Some(List::Commands { found, .. }),
                Some(List::Commands {
                    found: was,
                    selected,
                }),
            ) if !edited && found == was => Some(List::Commands { found, selected }),
            (
                Some(List::Mentions {
                    token, suggestions, ..
                }),
                Some(List::Mentions {
                    suggestions: was,
                    selected,
                    ..
                }),
            ) if !edited => {
                let selected =
                    selected.and_then(|at| suggestions.iter().position(|s| *s == was[at]));
                Some(List::Mentions {
                    token,
                    suggestions,
                    selected,
                })
            }
            (
                Some(List::Choices {
                    choices,
                    described,
                    narrowed,
                    selected: _,
                }),
                Some(List::Choices {
                    choices: was,
                    selected,
                    ..
                }),
            ) if !edited && choices == was => Some(List::Choices {
                choices,
                described,
                narrowed,
                selected,
            }),
            (list, _) => list,
        };
    }

    /// The command menu for `query`, which is to be a name: the first match is selected when the
    /// query leads it, and nothing otherwise.
    fn commands(&self, query: &str) -> Option<List> {
        if !command::is_name(query) {
            return None;
        }
        let found = match query.is_empty() {
            true => self.catalog.listed(),
            false => self.catalog.search(query),
        };
        match found.first() {
            Some(first) => {
                let selected = if self.replaced_prompt.is_some() {
                    None
                } else if let Some(prompt) = self
                    .completed_prompt
                    .as_ref()
                    .filter(|prompt| prompt.typed == query)
                {
                    self.row_for(&found, prompt)
                } else {
                    command::leads(self.catalog.get(first.index), query).then_some(0)
                };
                Some(List::Commands { selected, found })
            }
            None => (!query.is_empty()).then_some(List::NoMatch),
        }
    }

    /// The choices of the command the draft names, narrowed by the start of an argument word,
    /// with the cursor at the end of the draft.
    pub(super) fn choices(&self, text: &str) -> Option<List> {
        if self.draft.cursor() != text.chars().count() {
            return None;
        }
        let rest = text.strip_prefix('/')?;
        let (name, query) = rest.split_once(' ')?;
        if name.is_empty() || query.contains(char::is_whitespace) {
            return None;
        }
        let command = self.command_for_draft(name)?;
        let available = command.choices_for(&self.effort_levels);
        if available.contains(&query) {
            return None;
        }
        let choices: Vec<&'static str> = available
            .into_iter()
            .filter(|choice| choice.starts_with(query))
            .collect();
        if choices.is_empty() {
            return None;
        }
        let described = choices
            .iter()
            .any(|choice| command.choice_description(choice).is_some());
        Some(List::Choices {
            choices,
            described,
            narrowed: !query.is_empty(),
            selected: None,
        })
    }

    /// The @ list for `token`: a bare '@' lists the launch folder's entries and the agents, a
    /// query the paths of the index and the agents that match it. The first '@' starts reading
    /// the index at `now`.
    fn mentions(&mut self, token: Token, now: Instant) -> Option<List> {
        let files = self.files.as_mut()?;
        files.start(now);
        if files.poll(now) == Look::Failed {
            self.notices.push(Entry::Notice(INDEX_FAILED.into()));
        }
        let files = self.files.as_ref()?;
        let suggestions = match (token.query.is_empty(), &files.index) {
            (true, _) => mention::listing(files.source.top_level(), &self.agents),
            (false, Reading::Done(index)) => {
                mention::suggestions(index, &self.agents, &token.query)
            }
            (false, _) => {
                mention::suggestions(&mention::Index::default(), &self.agents, &token.query)
            }
        };
        (!suggestions.is_empty()).then_some(List::Mentions {
            token,
            suggestions,
            selected: None,
        })
    }
}

/// The description column of the command menu, from the names `catalog` lists unfiltered.
pub(super) fn listed_column(catalog: &Catalog) -> usize {
    let labels: Vec<String> = catalog
        .listed()
        .iter()
        .map(|found| format!("/{}", catalog.get(found.index).name))
        .collect();
    menu::column(labels.iter().map(String::as_str))
}

/// The query of the command menu: what follows a leading '/' in a draft without whitespace.
fn command_query(text: &str) -> Option<&str> {
    let query = text.strip_prefix('/')?;
    (!query.contains(char::is_whitespace)).then_some(query)
}

/// The next or previous of `count` entries after `at`, wrapping at either end; with nothing
/// selected, the first or the last.
fn step(at: Option<usize>, count: usize, down: bool) -> usize {
    match (at, down) {
        (Some(at), true) => (at + 1) % count,
        (Some(at), false) => (at + count - 1) % count,
        (None, true) => 0,
        (None, false) => count - 1,
    }
}
