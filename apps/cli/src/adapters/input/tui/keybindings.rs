//! The key action table: the reference's default bindings of the contexts the shell has
//! (chunk-z0vtgbmd.js `g8`), the lookup that gives a decoded key at most one action of the
//! focused contexts, and the chords that wait for their next key (chunk-xp3vtj82.js `Mse`,
//! chunk-b91r404j.js). A binding is written as the reference writes it: a key pattern such as
//! `ctrl+x ctrl+k` (a space between the keys of a chord) and an action `<context>:<action>`.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use super::keys::{Decoded, Name};

/// How long a chord waits for its next key (chunk-b91r404j.js, `Ue` is 3000).
pub const CHORD_TIMEOUT: Duration = Duration::from_secs(3);

/// A context of the action table. The reference names 32 (chunk-z0vtgbmd.js `R8t`); these are
/// the ones whose default keys this table holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Context {
    Global,
    Chat,
    Autocomplete,
    HistorySearch,
    Attachments,
    Task,
}

impl Context {
    /// The order in which the focused contexts are tried: a later one only when no earlier one
    /// binds the key.
    pub const ORDER: [Context; 6] = [
        Context::Autocomplete,
        Context::HistorySearch,
        Context::Attachments,
        Context::Task,
        Context::Chat,
        Context::Global,
    ];
}

/// The system the default keys are for: the image paste key differs (chunk-z0vtgbmd.js `b`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Wsl,
    Other,
}

impl Platform {
    pub fn current() -> Platform {
        if cfg!(windows) {
            Platform::Windows
        } else if std::env::var_os("WSL_DISTRO_NAME").is_some() {
            Platform::Wsl
        } else {
            Platform::Other
        }
    }
}

/// One default binding: its context, its key pattern and its action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub context: Context,
    pub keys: &'static str,
    pub action: &'static str,
}

/// The default bindings of the six contexts, in the reference's order. `voice:pushToTalk` on
/// `space` (R68) and `app:openArtifact` on `ctrl+]` (R69) are left out: a Space types a space
/// and Ctrl+] does nothing. `chat:cycleMode` is `shift+tab`, as on a terminal with VT input.
pub fn defaults(platform: Platform) -> Vec<Binding> {
    use Context::*;
    let image_paste = match platform {
        Platform::Windows | Platform::Wsl => "alt+v",
        Platform::Other => "ctrl+v",
    };
    let mut chat = vec![
        ("escape", "chat:cancel"),
        ("ctrl+l", "chat:clearInput"),
        ("cmd+k", "chat:clearScreen"),
        ("ctrl+x ctrl+k", "chat:killAgents"),
        ("shift+tab", "chat:cycleMode"),
        ("meta+p", "chat:modelPicker"),
        ("ctrl+x ctrl+=", "chat:increaseEffort"),
        ("ctrl+x ctrl+-", "chat:decreaseEffort"),
        ("ctrl+x ctrl+_", "chat:decreaseEffort"),
        ("ctrl+x =", "chat:increaseEffort"),
        ("ctrl+x -", "chat:decreaseEffort"),
        ("shift+up", "chat:increaseEffort"),
        ("shift+down", "chat:decreaseEffort"),
        ("meta+o", "chat:fastMode"),
        ("ctrl+y", "chat:defaultToNewerModel"),
        ("meta+t", "chat:thinkingToggle"),
        ("meta+w", "chat:workflowKeywordToggle"),
        ("enter", "chat:submit"),
        ("ctrl+x enter", "chat:queueSubmit"),
        ("ctrl+x ctrl+s", "chat:sendNow"),
        ("ctrl+enter", "chat:sendNow"),
        ("ctrl+j", "chat:newline"),
        ("up", "history:previous"),
        ("down", "history:next"),
        ("ctrl+_", "chat:undo"),
        ("ctrl+-", "chat:undo"),
        ("ctrl+shift+-", "chat:undo"),
        ("ctrl+shift+_", "chat:undo"),
        ("ctrl+x ctrl+e", "chat:externalEditor"),
        ("ctrl+x ctrl+a", "abovePrompt:toggle"),
        ("ctrl+x tab", "abovePrompt:focus"),
        ("ctrl+g", "chat:externalEditor"),
        ("ctrl+s", "chat:stash"),
        (image_paste, "chat:imagePaste"),
    ];
    if platform == Platform::Wsl {
        chat.push(("ctrl+v", "chat:imagePaste"));
    }
    let blocks: [(Context, Vec<(&'static str, &'static str)>); 6] = [
        (
            Global,
            vec![
                ("ctrl+c", "app:interrupt"),
                ("ctrl+d", "app:exit"),
                ("ctrl+t", "app:toggleTodos"),
                ("ctrl+o", "app:toggleTranscript"),
                ("ctrl+shift+b", "app:toggleBrief"),
                ("ctrl+r", "history:search"),
                ("ctrl+up", "app:diffFileListUp"),
                ("ctrl+down", "app:diffFileListDown"),
                ("meta+up", "app:diffFileListUp"),
                ("meta+down", "app:diffFileListDown"),
            ],
        ),
        (Chat, chat),
        (
            Autocomplete,
            vec![
                ("tab", "autocomplete:accept"),
                ("escape", "autocomplete:dismiss"),
                ("up", "autocomplete:previous"),
                ("down", "autocomplete:next"),
            ],
        ),
        (
            HistorySearch,
            vec![
                ("ctrl+r", "historySearch:next"),
                ("escape", "historySearch:accept"),
                ("tab", "historySearch:accept"),
                ("ctrl+c", "historySearch:cancel"),
                ("enter", "historySearch:execute"),
                ("ctrl+s", "historySearch:cycleScope"),
            ],
        ),
        (
            Task,
            vec![
                ("ctrl+x ctrl+b", "task:background"),
                ("ctrl+b", "task:background"),
            ],
        ),
        (
            Attachments,
            vec![
                ("right", "attachments:next"),
                ("left", "attachments:previous"),
                ("backspace", "attachments:remove"),
                ("delete", "attachments:remove"),
                ("down", "attachments:exit"),
                ("escape", "attachments:exit"),
            ],
        ),
    ];
    blocks
        .into_iter()
        .flat_map(|(context, bindings)| {
            bindings.into_iter().map(move |(keys, action)| Binding {
                context,
                keys,
                action,
            })
        })
        .collect()
}

/// The default bindings for the system the shell runs on.
pub fn table() -> &'static [Binding] {
    static TABLE: OnceLock<Vec<Binding>> = OnceLock::new();
    TABLE.get_or_init(|| defaults(Platform::current()))
}

/// One key of a pattern, or a decoded key as the table reads it: Alt and Meta are one modifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stroke {
    name: Name,
    ctrl: bool,
    meta: bool,
    shift: bool,
    super_key: bool,
}

impl Stroke {
    fn of(key: Decoded) -> Stroke {
        // A newline is Ctrl+J, as the console host sends it.
        let (name, ctrl) = match key.name {
            Name::Enter => (Name::Char('j'), true),
            name => (name, key.ctrl),
        };
        Stroke {
            name,
            ctrl,
            meta: key.meta,
            shift: key.shift,
            super_key: key.super_key,
        }
    }

    /// One key of a pattern, such as `ctrl+shift+-`, `meta+p`, `shift+tab` or `=`.
    fn parse(text: &str) -> Option<Stroke> {
        let mut stroke = Stroke {
            name: Name::Space,
            ctrl: false,
            meta: false,
            shift: false,
            super_key: false,
        };
        let (modifiers, key) = match text.rsplit_once('+') {
            Some((modifiers, "")) => (modifiers.strip_suffix('+')?, "+"),
            Some((modifiers, key)) => (modifiers, key),
            None => ("", text),
        };
        for modifier in modifiers.split('+').filter(|m| !m.is_empty()) {
            match modifier {
                "ctrl" | "control" => stroke.ctrl = true,
                "shift" => stroke.shift = true,
                "meta" | "alt" | "opt" | "option" => stroke.meta = true,
                "cmd" | "command" | "super" | "win" => stroke.super_key = true,
                _ => return None,
            }
        }
        stroke.name = match key {
            "escape" | "esc" => Name::Escape,
            "enter" | "return" => Name::Return,
            "tab" => Name::Tab,
            "space" => Name::Space,
            "backspace" => Name::Backspace,
            "delete" => Name::Delete,
            "up" => Name::Up,
            "down" => Name::Down,
            "left" => Name::Left,
            "right" => Name::Right,
            "home" => Name::Home,
            "end" => Name::End,
            "pageup" => Name::PageUp,
            "pagedown" => Name::PageDown,
            _ => {
                let mut chars = key.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => Name::Char(c.to_ascii_lowercase()),
                    _ => return None,
                }
            }
        };
        Some(stroke)
    }
}

impl Binding {
    fn chord(&self) -> Vec<Stroke> {
        self.keys.split(' ').filter_map(Stroke::parse).collect()
    }
}

/// The action the focused contexts bind `key` to, from the first context in [`Context::ORDER`]
/// that binds it. Chords are left to [`Chords`].
pub fn lookup(table: &[Binding], focused: &[Context], key: Decoded) -> Option<&'static str> {
    exact(table, focused, &[Stroke::of(key)])
}

fn exact(table: &[Binding], focused: &[Context], typed: &[Stroke]) -> Option<&'static str> {
    Context::ORDER
        .into_iter()
        .filter(|context| focused.contains(context))
        .find_map(|context| {
            table
                .iter()
                .find(|binding| binding.context == context && binding.chord() == typed)
                .map(|binding| binding.action)
        })
}

/// What a key does once the table has read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolved {
    /// No binding of the focused contexts: the key goes to its own handler.
    Unbound,
    /// The key starts a chord, which now waits for its next key.
    Started,
    /// The key ended a waiting chord without completing it, and does nothing else.
    Cancelled,
    /// The key is bound to `action`; `chord` when it completed a chord.
    Action { action: &'static str, chord: bool },
}

/// The keys of a chord typed so far and when its first key was read.
#[derive(Debug, Default)]
pub struct Chords {
    pending: Option<(Vec<Stroke>, String, Instant)>,
}

impl Chords {
    /// Reads `key`, read at `at`, against the bindings of the focused contexts. A chord that
    /// waited [`CHORD_TIMEOUT`] or longer is over before `key` is read ([`Chords::expire`]).
    pub fn press(
        &mut self,
        table: &[Binding],
        focused: &[Context],
        key: Decoded,
        at: Instant,
    ) -> Resolved {
        let pending = self.pending.take();
        // Escape ends a waiting chord (Mse).
        if key.name == Name::Escape && pending.is_some() {
            return Resolved::Cancelled;
        }
        let mut typed = pending
            .as_ref()
            .map_or_else(Vec::new, |(typed, ..)| typed.clone());
        typed.push(Stroke::of(key));
        let longer = table.iter().find(|binding| {
            let chord = binding.chord();
            focused.contains(&binding.context)
                && chord.len() > typed.len()
                && chord.starts_with(&typed)
        });
        if let Some(binding) = longer {
            let shown: Vec<&str> = binding.keys.split(' ').take(typed.len()).collect();
            self.pending = Some((typed, shown.join(" "), at));
            return Resolved::Started;
        }
        let bound = match pending {
            None => lookup(table, focused, key),
            Some(_) => exact(table, focused, &typed),
        };
        match bound {
            Some(action) => Resolved::Action {
                action,
                chord: pending.is_some(),
            },
            None if pending.is_some() => Resolved::Cancelled,
            None => Resolved::Unbound,
        }
    }

    /// When the waiting chord is over.
    pub fn deadline(&self) -> Option<Instant> {
        self.pending.as_ref().map(|(.., at)| *at + CHORD_TIMEOUT)
    }

    /// Ends a chord that has waited [`CHORD_TIMEOUT`] by `now`, and returns its keys as the
    /// reference shows them (`ctrl+x`).
    pub fn expire(&mut self, now: Instant) -> Option<String> {
        if self.deadline().is_some_and(|end| now >= end) {
            return self.pending.take().map(|(_, shown, _)| shown);
        }
        None
    }

    /// Ends a waiting chord without a notice, as a paste does.
    pub fn cancel(&mut self) {
        self.pending = None;
    }
}

/// The notice of a chord that waited for its next key in vain (chunk-b91r404j.js).
pub fn timeout_notice(shown: &str) -> String {
    format!(
        "{shown} cancelled · no next key within {}s",
        CHORD_TIMEOUT.as_secs()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(pattern: &str) -> Decoded {
        let stroke = Stroke::parse(pattern).unwrap();
        Decoded {
            name: stroke.name,
            ctrl: stroke.ctrl,
            meta: stroke.meta,
            shift: stroke.shift,
            super_key: stroke.super_key,
        }
    }

    /// The context's name in the reference's binding blocks.
    fn name(context: Context) -> &'static str {
        match context {
            Context::Global => "Global",
            Context::Chat => "Chat",
            Context::Autocomplete => "Autocomplete",
            Context::HistorySearch => "HistorySearch",
            Context::Attachments => "Attachments",
            Context::Task => "Task",
        }
    }

    fn entries(platform: Platform) -> Vec<(&'static str, &'static str, &'static str)> {
        defaults(platform)
            .into_iter()
            .map(|binding| (name(binding.context), binding.keys, binding.action))
            .collect()
    }

    /// The default bindings of the six contexts, each context's list as chunk-z0vtgbmd.js `g8`
    /// holds it, on Windows.
    const WINDOWS: &[(&str, &str, &str)] = &[
        ("Global", "ctrl+c", "app:interrupt"),
        ("Global", "ctrl+d", "app:exit"),
        ("Global", "ctrl+t", "app:toggleTodos"),
        ("Global", "ctrl+o", "app:toggleTranscript"),
        ("Global", "ctrl+shift+b", "app:toggleBrief"),
        ("Global", "ctrl+r", "history:search"),
        ("Global", "ctrl+up", "app:diffFileListUp"),
        ("Global", "ctrl+down", "app:diffFileListDown"),
        ("Global", "meta+up", "app:diffFileListUp"),
        ("Global", "meta+down", "app:diffFileListDown"),
        ("Chat", "escape", "chat:cancel"),
        ("Chat", "ctrl+l", "chat:clearInput"),
        ("Chat", "cmd+k", "chat:clearScreen"),
        ("Chat", "ctrl+x ctrl+k", "chat:killAgents"),
        ("Chat", "shift+tab", "chat:cycleMode"),
        ("Chat", "meta+p", "chat:modelPicker"),
        ("Chat", "ctrl+x ctrl+=", "chat:increaseEffort"),
        ("Chat", "ctrl+x ctrl+-", "chat:decreaseEffort"),
        ("Chat", "ctrl+x ctrl+_", "chat:decreaseEffort"),
        ("Chat", "ctrl+x =", "chat:increaseEffort"),
        ("Chat", "ctrl+x -", "chat:decreaseEffort"),
        ("Chat", "shift+up", "chat:increaseEffort"),
        ("Chat", "shift+down", "chat:decreaseEffort"),
        ("Chat", "meta+o", "chat:fastMode"),
        ("Chat", "ctrl+y", "chat:defaultToNewerModel"),
        ("Chat", "meta+t", "chat:thinkingToggle"),
        ("Chat", "meta+w", "chat:workflowKeywordToggle"),
        ("Chat", "enter", "chat:submit"),
        ("Chat", "ctrl+x enter", "chat:queueSubmit"),
        ("Chat", "ctrl+x ctrl+s", "chat:sendNow"),
        ("Chat", "ctrl+enter", "chat:sendNow"),
        ("Chat", "ctrl+j", "chat:newline"),
        ("Chat", "up", "history:previous"),
        ("Chat", "down", "history:next"),
        ("Chat", "ctrl+_", "chat:undo"),
        ("Chat", "ctrl+-", "chat:undo"),
        ("Chat", "ctrl+shift+-", "chat:undo"),
        ("Chat", "ctrl+shift+_", "chat:undo"),
        ("Chat", "ctrl+x ctrl+e", "chat:externalEditor"),
        ("Chat", "ctrl+x ctrl+a", "abovePrompt:toggle"),
        ("Chat", "ctrl+x tab", "abovePrompt:focus"),
        ("Chat", "ctrl+g", "chat:externalEditor"),
        ("Chat", "ctrl+s", "chat:stash"),
        ("Chat", "alt+v", "chat:imagePaste"),
        ("Autocomplete", "tab", "autocomplete:accept"),
        ("Autocomplete", "escape", "autocomplete:dismiss"),
        ("Autocomplete", "up", "autocomplete:previous"),
        ("Autocomplete", "down", "autocomplete:next"),
        ("HistorySearch", "ctrl+r", "historySearch:next"),
        ("HistorySearch", "escape", "historySearch:accept"),
        ("HistorySearch", "tab", "historySearch:accept"),
        ("HistorySearch", "ctrl+c", "historySearch:cancel"),
        ("HistorySearch", "enter", "historySearch:execute"),
        ("HistorySearch", "ctrl+s", "historySearch:cycleScope"),
        ("Task", "ctrl+x ctrl+b", "task:background"),
        ("Task", "ctrl+b", "task:background"),
        ("Attachments", "right", "attachments:next"),
        ("Attachments", "left", "attachments:previous"),
        ("Attachments", "backspace", "attachments:remove"),
        ("Attachments", "delete", "attachments:remove"),
        ("Attachments", "down", "attachments:exit"),
        ("Attachments", "escape", "attachments:exit"),
    ];

    #[test]
    fn every_context_holds_exactly_the_reference_bindings() {
        assert_eq!(entries(Platform::Windows), WINDOWS);
        // The image paste key: Alt+V on Windows and WSL, Ctrl+V elsewhere, and Ctrl+V too on WSL.
        let paste = |platform| -> Vec<&str> {
            entries(platform)
                .into_iter()
                .filter(|(.., action)| *action == "chat:imagePaste")
                .map(|(_, keys, _)| keys)
                .collect()
        };
        assert_eq!(paste(Platform::Windows), ["alt+v"]);
        assert_eq!(paste(Platform::Wsl), ["alt+v", "ctrl+v"]);
        assert_eq!(paste(Platform::Other), ["ctrl+v"]);
        // Space and Ctrl+] are bound to nothing (R68, R69).
        for platform in [Platform::Windows, Platform::Wsl, Platform::Other] {
            assert!(entries(platform)
                .iter()
                .all(|(_, keys, _)| *keys != "space" && *keys != "ctrl+]"));
        }
        // Every pattern reads as keys.
        for binding in defaults(Platform::Wsl) {
            assert_eq!(
                binding.chord().len(),
                binding.keys.split(' ').count(),
                "{}",
                binding.keys
            );
        }
    }

    #[test]
    fn the_first_focused_context_that_binds_a_key_wins() {
        let table = defaults(Platform::Windows);
        use Context::*;
        // The focused menu takes Esc from Chat.
        assert_eq!(
            lookup(&table, &[Chat, Autocomplete], key("escape")),
            Some("autocomplete:dismiss")
        );
        assert_eq!(lookup(&table, &[Chat], key("escape")), Some("chat:cancel"));
        // HistorySearch takes Ctrl+R from Global.
        assert_eq!(
            lookup(&table, &[Global, HistorySearch], key("ctrl+r")),
            Some("historySearch:next")
        );
        assert_eq!(
            lookup(&table, &[Global], key("ctrl+r")),
            Some("history:search")
        );
        // HistorySearch before Chat for Enter, Chat before Global for nothing they share.
        assert_eq!(
            lookup(&table, &[Global, Chat, HistorySearch], key("enter")),
            Some("historySearch:execute")
        );
        assert_eq!(
            lookup(&table, &[Global, Chat, HistorySearch], key("ctrl+c")),
            Some("historySearch:cancel")
        );
        assert_eq!(
            lookup(&table, &[Global, Chat], key("ctrl+c")),
            Some("app:interrupt")
        );
        // Attachments before Chat for Down; Autocomplete before Attachments.
        assert_eq!(
            lookup(&table, &[Chat, Attachments], key("down")),
            Some("attachments:exit")
        );
        assert_eq!(
            lookup(&table, &[Chat, Attachments, Autocomplete], key("down")),
            Some("autocomplete:next")
        );
        // A context that is not focused binds nothing.
        assert_eq!(lookup(&table, &[Global], key("escape")), None);
        assert_eq!(lookup(&table, &[Chat, Global], key("space")), None);
        assert_eq!(lookup(&table, &[Chat, Global], key("ctrl+]")), None);
        // A modifier is part of the key: Meta+Shift+P is not Meta+P, Alt is Meta.
        assert_eq!(
            lookup(&table, &[Chat], key("meta+p")),
            Some("chat:modelPicker")
        );
        assert_eq!(
            lookup(&table, &[Chat], key("alt+p")),
            Some("chat:modelPicker")
        );
        assert_eq!(lookup(&table, &[Chat], key("meta+shift+p")), None);
        // Cmd reaches the table.
        assert_eq!(
            lookup(&table, &[Chat], key("cmd+k")),
            Some("chat:clearScreen")
        );
        assert_eq!(lookup(&table, &[Chat], key("ctrl+k")), None);
    }

    #[test]
    fn a_key_bound_by_every_focused_context_gives_one_action() {
        let table = defaults(Platform::Windows);
        let all = Context::ORDER;
        for binding in &table {
            let Some(first) = binding.chord().first().copied() else {
                continue;
            };
            let decoded = Decoded {
                name: first.name,
                ctrl: first.ctrl,
                meta: first.meta,
                shift: first.shift,
                super_key: first.super_key,
            };
            let found = lookup(&table, &all, decoded);
            let candidates: Vec<_> = Context::ORDER
                .into_iter()
                .filter_map(|context| {
                    table
                        .iter()
                        .find(|b| b.context == context && b.chord() == [first])
                        .map(|b| b.action)
                })
                .collect();
            assert_eq!(found, candidates.first().copied(), "{}", binding.keys);
        }
    }

    fn chords_at(keys: &[(&str, u64)], focused: &[Context]) -> Vec<Resolved> {
        let table = defaults(Platform::Windows);
        let start = Instant::now();
        let mut chords = Chords::default();
        keys.iter()
            .map(|(pattern, ms)| {
                let at = start + Duration::from_millis(*ms);
                chords.expire(at);
                chords.press(&table, focused, key(pattern), at)
            })
            .collect()
    }

    #[test]
    fn a_chord_waits_for_its_next_key() {
        use Context::*;
        use Resolved::*;
        let chat = [Chat, Global];
        let action = |action| Action {
            action,
            chord: true,
        };
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+k", 300)], &chat),
            [Started, action("chat:killAgents")]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+s", 2999)], &chat),
            [Started, action("chat:sendNow")]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("=", 10)], &chat),
            [Started, action("chat:increaseEffort")]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("enter", 10)], &chat),
            [Started, action("chat:queueSubmit")]
        );
        // Task's chord only while Task is focused.
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+b", 100)], &chat),
            [Started, Cancelled]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+b", 100)], &[Task, Chat, Global]),
            [Started, action("task:background")]
        );
        // Without Chat focused, Ctrl+X starts nothing.
        assert_eq!(chords_at(&[("ctrl+x", 0)], &[Global]), [Unbound]);
    }

    #[test]
    fn waiting_chord_clears_on_escape_or_timeout() {
        use Context::*;
        use Resolved::*;
        let chat = [Chat, Global];
        // A key no chord uses ends it and does nothing else (fixtures/terminal/key-chords-120x40.json).
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("z", 300), ("z", 600)], &chat),
            [Started, Cancelled, Unbound]
        );
        // Esc and Ctrl+C end a waiting chord at once, and do nothing else.
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("escape", 300), ("escape", 400)], &chat),
            [
                Started,
                Cancelled,
                Action {
                    action: "chat:cancel",
                    chord: false
                }
            ]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+c", 300), ("ctrl+c", 400)], &chat),
            [
                Started,
                Cancelled,
                Action {
                    action: "app:interrupt",
                    chord: false
                }
            ]
        );
        // A second Ctrl+X cancels and starts no other chord.
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+x", 300), ("ctrl+k", 600)], &chat),
            [Started, Cancelled, Unbound]
        );
        // A chord completed at 3 s or later does not run: its next key is a key of its own.
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+k", 3000)], &chat),
            [Started, Unbound]
        );
        assert_eq!(
            chords_at(&[("ctrl+x", 0), ("ctrl+s", 3500)], &chat),
            [
                Started,
                Action {
                    action: "chat:stash",
                    chord: false
                }
            ]
        );
    }

    #[test]
    fn a_chord_left_waiting_ends_after_three_seconds_with_its_keys() {
        let table = defaults(Platform::Windows);
        let start = Instant::now();
        let mut chords = Chords::default();
        let focused = [Context::Chat, Context::Global];
        assert_eq!(
            chords.press(&table, &focused, key("ctrl+x"), start),
            Resolved::Started
        );
        assert_eq!(chords.deadline(), Some(start + CHORD_TIMEOUT));
        assert_eq!(chords.expire(start + Duration::from_millis(2999)), None);
        assert_eq!(
            chords.expire(start + CHORD_TIMEOUT).as_deref(),
            Some("ctrl+x")
        );
        assert_eq!(chords.deadline(), None);
        assert_eq!(
            timeout_notice("ctrl+x"),
            "ctrl+x cancelled · no next key within 3s"
        );
        // A paste ends the chord without a notice.
        chords.press(&table, &focused, key("ctrl+x"), start);
        chords.cancel();
        assert_eq!(chords.expire(start + CHORD_TIMEOUT), None);
    }
}
