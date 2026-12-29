//! The composer between keys: the draft, the windows in which a second Ctrl+C, Ctrl+D or Esc
//! acts, the timed hints, the command menu, a command's choices and the @ list it offers, and
//! the commands it runs before a Turn exists. Timings follow fixtures/terminal/exit-paths.json,
//! composer-editing-120x40.json and lone-esc-hold-120x40.json; the lists follow
//! fixtures/discovery (slash-menu-120x40.json, filter-and-help.json, aliases.json,
//! esc-in-filtered-menu.json, unknown-command.json, argument-commands.json,
//! mention-list-80x24.json, mention-list-git-commits-120x40.json, menu-keys-120x40.json,
//! mention-keys-120x40.json and agent-mentions-120x40.json). Submitting a draft that is not a
//! command, and the commands Ryuzi does not run yet, wait for M2 (ADR 0007).

mod cleaning;
mod completion;
mod editor_helpers;
mod emoji;
mod enter_run_menu;
mod hints_paste;
mod history_search;
mod keys_history;
mod kill_ring;
mod setup;
mod types;
mod vim;

use std::time::{Duration, Instant};

pub(super) use editor_helpers::{command_name, editor_command, editor_name, normalize_paste};
pub(super) use types::ESC_WINDOW;
pub use types::{Effect, Paths, Resume, EXIT_WINDOW};
use types::{
    ExitKey, Files, List, Look, Reading, CHOICE_COLUMN, CHORD_NOTICE, COMMAND_FORM, EDITOR_HINT,
    EFFORT_NOTICE, INDEX_FAILED, KILL_AGENTS_CONFIRM, KILL_AGENTS_WINDOW, NO_IMAGE_NOTICE,
    PASTE_BREAKS, PASTE_HINT, PASTE_LIMIT, PASTE_ROWS_KEPT,
};
pub(super) use vim::indicated;

use super::draft::{Draft, PastedImage};
use super::keybindings::{self, Chords, Context, Resolved};
use super::keys::{Decoded, Input, Key};
use super::mentions::{self, Token};
use super::menu::{self, Item, Menu};
use super::skills::Invocation;
use super::view::Entry;
use crate::domain::agent::Agent;
use crate::domain::command::{self, Catalog, Command, Found, Listing};
use crate::domain::mention;
use crate::domain::renderer::Renderer;
use crate::domain::secret;

#[derive(Debug, Default)]
pub struct Composer {
    draft: Draft,
    pub(super) shortcuts: bool,
    exit: Option<(ExitKey, Instant)>,
    // A wake can hide a hint while the second key is queued on the reader.
    last_ctrl_c: Option<Instant>,
    last_exit: Option<(ExitKey, Instant)>,
    last_esc: Option<Instant>,
    esc: Option<Instant>,
    empty_esc: Option<Instant>,
    editor_hint: Option<Instant>,
    effort_notice: Option<(Instant, String)>,
    /// What the launch says about its permission mode, until that time.
    mode_notice: Option<(Instant, &'static str)>,
    /// The chord waiting for its next key.
    chords: Chords,
    pub(super) keybindings: Option<keybindings::file::Profile>,
    /// The notice a key posted, such as a chord's timeout, and when it ends.
    key_notice: Option<(Instant, String)>,
    /// When the stop chord last asked for its second press.
    kill_agents: Option<Instant>,
    /// When the console read the key being handled.
    pub(super) key_read: Option<Instant>,
    /// The notice of the text `--prefill` put in the draft, shown until the draft is empty.
    prefilled: Option<String>,
    /// The placeholder of the last long paste, and when it was pasted.
    paste_hint: Option<(usize, Instant)>,
    /// Last number issued this launch, including placeholders since removed or expanded.
    pastes: usize,
    /// The last edit put an image's chip in the draft, so a typed character that is not a space
    /// or closing punctuation comes after a space (chunk-7efwbsvy.js `SA`;
    /// fixtures/terminal/image-paste-120x40.json, follow).
    follows_chip: bool,
    catalog: Catalog,
    /// A background Session's shell, whose catalogs offer `/stop` too.
    background_session: bool,
    /// Workflows are off: no `/workflows`.
    no_workflows: bool,
    /// The agent view is off: no `/background`.
    no_background: bool,
    /// The menu's description of `/terminal-setup` for the terminal the shell runs in.
    terminal_setup: Option<String>,
    /// The launch configured at least one MCP server.
    mcp_configured: bool,
    /// Leave a typed resume target editable when there is no session store.
    pub(super) has_session_store: bool,
    /// The Active Model's effort levels, which `/effort` draws rows for.
    effort_levels: Vec<String>,
    completed_prompt: Option<CompletedPrompt>,
    replaced_prompt: Option<CompletedPrompt>,
    pub(super) classic: bool,
    /// The command menu's description column, from the names the renderer's catalog lists.
    column: usize,
    files: Option<Files>,
    /// Notices for the transcript that the shell has not taken yet.
    notices: Vec<Entry>,
    /// The agents the @ list offers.
    agents: Vec<Agent>,
    list: Option<List>,
    pub(super) emoji_disabled: bool,
    /// Esc closed the list; it stays closed until the draft's text changes.
    dismissed: bool,
    /// An edit ended the armed clearing by drawing an argument list again; Esc closing that list
    /// arms clearing again.
    redrawn_clearing: bool,
    /// The texts this composer added to the history, oldest first: what Up recalls. The same
    /// text as the last is not added again. The lines of earlier launches, which the recorded Up
    /// recalls (draft-interrupt-120x40.json, idle-one-relaunch), are not here.
    history: Vec<Draft>,
    /// When each history entry was added, for the ages the history search shows.
    history_at: Vec<Instant>,
    /// Up and Down skip prompts taken back from the queue. The history file and Ctrl+R
    /// still see the original entries.
    recall_order: Vec<Recall>,
    /// The history search Ctrl+R opened, while it is open.
    search: Option<history_search::Search>,
    /// The draft Ctrl+S stashed, which the next submit brings back.
    stashed: Option<Draft>,
    /// The draft Ctrl+C cleared, and whether it was in shell mode, until Up brings it back or
    /// another clearing or a sent line puts it among what Up recalls.
    cleared: Option<(Draft, bool)>,
    /// The drafts Ctrl+_ goes back to, oldest first, and when the last was kept.
    undo: Vec<Draft>,
    undo_kept: Option<Instant>,
    /// A quick Vim INSERT edit becomes a separate undo step if no edit or undo intervenes.
    undo_pending: Option<(Instant, Draft)>,
    /// The draft before the change being typed, kept as an undo step once the change ends.
    undo_owed: Option<Draft>,
    /// The text the deleting keys kept for Ctrl+Y.
    killed: kill_ring::KillRing,
    /// The history entry shown in place of the draft.
    browsing: Option<Browse>,
    /// The last key's move to the row above or below, which the next such key continues.
    vertical: Option<Vertical>,
    /// More characters typed in the same write follow the next key.
    typing: bool,
    /// The draft's text before the characters of the write being typed, whose list is made
    /// after the last of them.
    owed: Option<String>,
    /// The Vim modes of the draft, with `editorMode` set to `vim`.
    vim: Option<vim::Vim>,
    /// A leading '!' put the draft in shell mode: Enter runs it as a command.
    shell: bool,
    /// The shell commands of the prompt history file for this Workspace, newest first, which a
    /// shell draft is completed from.
    shell_commands: Vec<String>,
}

/// One of the entries Up recalls.
#[derive(Debug)]
enum Recall {
    /// The history's entry `at`. Repeated submissions can share one. Taking one back keeps the
    /// earlier one.
    Line { at: usize, submitted: bool },
    /// A draft Ctrl+C cleared, one of shell mode with its '!'. It is no entry of the history:
    /// neither its file nor Ctrl+R has it.
    Cleared(Draft),
}

/// A history entry shown in place of the draft: its place counted from the newest (1), its
/// text, and the draft to come back to.
#[derive(Debug)]
struct Browse {
    index: usize,
    entry: String,
    saved: Option<Draft>,
    saved_completion: Option<CompletedPrompt>,
}

/// A move to the row above or below: the cell column it aimed for, the draft it left and the
/// width it moved at. The next key's move aims for the same column if the draft is unchanged
/// (chunk-vd2jpngb.js `En` and `Ur`; fixtures/terminal/multiline-history-keys-120x40.json).
#[derive(Debug)]
struct Vertical {
    column: usize,
    landed: Draft,
    width: usize,
}

/// The contribution selected by Tab, kept until the draft's command token changes.
#[derive(Debug)]
struct CompletedPrompt {
    typed: String,
    command: Command,
}

#[cfg(test)]
mod tests {
    use super::editor_helpers::named_editor;
    use super::types::INDEX_POLL;
    use super::*;
    use crate::domain::command::Origin;
    use crate::domain::mention::Suggestion;
    use std::path::PathBuf;
    use std::sync::{Arc, Condvar, Mutex};
    use std::thread;

    const WIDTH: usize = 116;

    fn fresh() -> Composer {
        Composer::new(Catalog::new(Vec::new(), Vec::new(), false), None)
    }
    const ROWS: usize = 40;

    fn press(composer: &mut Composer, key: Key, at: Instant) -> Vec<Effect> {
        composer.handle(Input::Key(key), at, WIDTH, ROWS)
    }

    #[test]
    fn word_keys_follow_the_draft_in_insert_and_normal_mode() {
        use super::super::keys::Parser;

        let mut composer = fresh();
        composer.set_vim(&Default::default());
        let now = Instant::now();
        typed(&mut composer, "alpha beta gamma delta", now);
        for mode in ["INSERT", "NORMAL"] {
            for (sequence, offset) in [
                ("\x1b[1;5D", 17),
                ("\x1b[1;3D", 11),
                ("\x1b[1;5C", 16),
                ("\x1b[1;3C", 22),
            ] {
                let [Input::Key(key)] = Parser::default().push(sequence)[..] else {
                    panic!("{sequence:?}");
                };
                press(&mut composer, key.unbound(), now);
                assert_eq!(composer.vim_mode(), Some(mode));
                assert_eq!(composer.draft.cursor(), offset);
            }
            press(&mut composer, Key::Esc, now);
        }
        // As with other Ctrl keys, the first press in VISUAL returns to NORMAL.
        press(&mut composer, Key::Char('v'), now);
        assert_eq!(composer.vim_mode(), Some("VISUAL"));
        let at = composer.draft.cursor();
        let [Input::Key(key)] = Parser::default().push("\x1b[1;5D")[..] else {
            panic!("missing Ctrl+Left");
        };
        press(&mut composer, key.unbound(), now);
        assert_eq!(composer.vim_mode(), Some("NORMAL"));
        assert_eq!(composer.draft.cursor(), at);
    }

    fn typed(composer: &mut Composer, text: &str, at: Instant) {
        for c in text.chars() {
            press(composer, Key::Char(c), at);
        }
    }

    #[test]
    fn emoji_suffixes_and_inline_replacement() {
        let now = Instant::now();
        for (input, expected) in [
            (":x:", "❌"),
            ("a :+1:", "a 👍"),
            (":-1:", "👎"),
            (":thumbs_up:", "👍"),
            ("a:smile:", "a:smile:"),
            (":Smile:", ":Smile:"),
            (":none_here:", ":none_here:"),
        ] {
            let mut composer = fresh();
            typed(&mut composer, input, now);
            assert_eq!(composer.draft().text(), expected, "{input}");
        }
        for (input, open) in [
            (":s", false),
            (":sm", true),
            ("a :sm", true),
            ("a:sm", false),
            (":Sm", false),
            (":sm.", false),
        ] {
            let mut composer = fresh();
            typed(&mut composer, input, now);
            assert_eq!(composer.menu().is_some(), open, "{input}");
        }
    }

    #[test]
    fn emoji_replacement_needs_a_write_of_name_characters_and_a_colon() {
        // chunk-7efwbsvy.js xTo: the text one write or paste inserts at the cursor is
        // [a-z0-9_+-]*: before TTo looks at the draft.
        let now = Instant::now();
        let mut composer = fresh();
        written(&mut composer, ":smile:", now);
        assert_eq!(composer.draft().text(), ":smile:");
        let mut composer = fresh();
        written(&mut composer, ":", now);
        written(&mut composer, "smile:", now);
        assert_eq!(composer.draft().text(), "😄");
        let mut composer = fresh();
        typed(&mut composer, ":", now);
        composer.handle(Input::Paste("smile:".into()), now, WIDTH, ROWS);
        assert_eq!(composer.draft().text(), "😄");
        assert_eq!(composer.draft().cursor(), 1);
    }

    #[test]
    fn emoji_prefixes_then_shortest_in_table_order_and_twenty_results() {
        let now = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, ":smile", now);
        let rows = composer.menu().unwrap().fullscreen(120);
        assert_eq!(
            rows.iter()
                .map(|row| row.split_whitespace().last().unwrap())
                .collect::<Vec<_>>(),
            [
                ":smile:",
                ":smiley:",
                ":smile_cat:",
                ":smiley_cat:",
                ":sweat_smile:"
            ]
        );
        let mut composer = fresh();
        typed(&mut composer, ":ma", now);
        let first = composer.menu().unwrap();
        for _ in 1..20 {
            press(&mut composer, Key::Down, now);
            assert_ne!(composer.menu().unwrap(), first);
        }
        press(&mut composer, Key::Down, now);
        assert_eq!(composer.menu().unwrap(), first);
    }

    #[test]
    fn emoji_choice_keeps_text_after_the_cursor() {
        let now = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "ok tail", now);
        for _ in 0..4 {
            press(&mut composer, Key::Left, now);
        }
        typed(&mut composer, ":smi", now);
        press(&mut composer, Key::Down, now);
        press(&mut composer, Key::Enter, now);
        assert_eq!(composer.draft().text(), "ok 😏 tail");
        assert_eq!(composer.draft().cursor(), 5);
    }

    #[test]
    fn ctrl_c_clears_the_draft_and_a_second_within_the_window_exits() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "draft", start);
        assert!(press(&mut composer, Key::CtrlC, start).is_empty());
        assert!(composer.draft().is_empty());
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        let later = start + Duration::from_millis(900);
        composer.expire(later);
        assert_eq!(composer.footer(), None);
        assert!(press(&mut composer, Key::CtrlC, later).is_empty());
        let exit = press(
            &mut composer,
            Key::CtrlC,
            later + Duration::from_millis(300),
        );
        assert_eq!(exit, [Effect::Exit]);
    }

    #[test]
    fn ctrl_a_moves_to_the_start_of_the_current_line() {
        let now = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "first", now);
        press(&mut composer, Key::Newline, now);
        typed(&mut composer, "hello world", now);
        for _ in 0..2 {
            press(&mut composer, Key::CtrlA, now);
            assert_eq!(composer.draft().cursor(), 6);
            assert_eq!(composer.draft().text(), "first\nhello world");
        }
    }

    #[test]
    fn ctrl_d_deletes_forward_in_a_draft_and_exits_from_an_empty_one() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "draft", start);
        press(&mut composer, Key::Home, start);
        press(&mut composer, Key::CtrlD, start);
        assert_eq!(composer.draft().text(), "raft");
        assert_eq!(composer.footer(), None);
        press(&mut composer, Key::CtrlC, start);
        press(&mut composer, Key::CtrlD, start);
        assert_eq!(composer.footer(), Some("  Press Ctrl-D again to exit"));
        assert_eq!(press(&mut composer, Key::CtrlD, start), [Effect::Exit]);
    }

    #[test]
    fn esc_twice_clears_the_draft_into_the_history() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "draft text", start);
        assert!(press(&mut composer, Key::Esc, start).is_empty());
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        // A key between the two does not end the window.
        typed(&mut composer, "b", start);
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        let effects = press(&mut composer, Key::Esc, start + Duration::from_millis(500));
        assert_eq!(effects, [Effect::History("draft textb".into())]);
        assert!(composer.draft().is_empty());
    }

    #[test]
    fn esc_does_nothing_in_the_exit_window_or_on_an_empty_draft() {
        let start = Instant::now();
        let mut composer = fresh();
        press(&mut composer, Key::Esc, start);
        assert_eq!(composer.notice(), None);
        press(&mut composer, Key::CtrlC, start);
        press(&mut composer, Key::Esc, start);
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        assert_eq!(press(&mut composer, Key::CtrlC, start), [Effect::Exit]);
    }

    #[test]
    fn ctrl_c_leaves_the_esc_window_to_run_out() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "draft text", start);
        press(&mut composer, Key::Esc, start);
        press(
            &mut composer,
            Key::CtrlC,
            start + Duration::from_millis(400),
        );
        assert!(composer.draft().is_empty());
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        composer.expire(start + Duration::from_millis(810));
        assert_eq!(composer.notice(), None);
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
    }

    #[test]
    fn the_editor_hint_starts_with_a_second_line_and_ends_with_it() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "a", start);
        press(&mut composer, Key::Newline, start);
        assert!(composer.notice().is_some());
        // A further line does not restart it.
        let later = start + Duration::from_secs(3);
        press(&mut composer, Key::Newline, later);
        composer.expire(start + Duration::from_millis(5100));
        assert_eq!(composer.notice(), None);
        // Back to one line and down again, it starts over.
        press(&mut composer, Key::Backspace, later);
        press(&mut composer, Key::Backspace, later);
        press(&mut composer, Key::Newline, later);
        assert!(composer.notice().is_some());
        press(&mut composer, Key::Backspace, later);
        assert_eq!(composer.notice(), None);
    }

    /// The timed effects of fixtures/terminal/composer-editing-120x40.json: the editor hint for
    /// 5.0 s, the paste hint for 8.0 s and the Ctrl-C hint for 0.8 s. The shell wakes to end each.
    #[test]
    fn the_timed_hints_end_after_their_recorded_periods() {
        let start = Instant::now();
        let editor = format!("ctrl+g to edit in {}", editor_name());
        for (key, hint, period) in [
            (Input::Key(Key::Newline), &*editor, 5_000),
            (
                Input::Paste("1\r2\r3\r4\r5".into()),
                "  paste again to expand",
                8_000,
            ),
            (Input::Key(Key::CtrlC), "  Press Ctrl-C again to exit", 800),
        ] {
            let mut composer = fresh();
            typed(&mut composer, "a", start);
            composer.handle(key, start, WIDTH, ROWS);
            let shown = |composer: &Composer| {
                let notice = composer.notice();
                notice.as_deref() == Some(hint) || composer.footer() == Some(hint)
            };
            let end = start + Duration::from_millis(period);
            assert_eq!(composer.deadline(), Some(end), "{hint}");
            composer.expire(end - Duration::from_millis(1));
            assert!(shown(&composer), "{hint}");
            composer.expire(end);
            assert!(!shown(&composer), "{hint}");
        }
    }

    #[test]
    fn a_trailing_backslash_and_enter_insert_a_newline() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "two\\", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::BackslashReturn]
        );
        assert_eq!(composer.draft().text(), "two\n");
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::History("two".into()), Effect::Submit("two".into())]
        );
        assert!(composer.draft().is_empty());
    }

    #[test]
    fn enter_submits_a_nonempty_prompt_to_the_shell() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "  Say hello. ", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("Say hello.".into()),
                Effect::Submit("Say hello.".into())
            ]
        );
        typed(&mut composer, "   ", start);
        assert!(press(&mut composer, Key::Enter, start).is_empty());
    }

    #[test]
    fn commands_run_on_enter_and_are_kept_in_the_history() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/tui classic", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/tui classic".into()),
                Effect::Switch(Renderer::Classic, "/tui classic".into())
            ]
        );
        assert!(composer.draft().is_empty());
        typed(&mut composer, "/exit", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::History("/exit".into()), Effect::Exit]
        );
    }

    #[test]
    fn a_typed_command_keeps_its_line_in_the_history_as_typed() {
        // Evidence ce804774-6b60-4c80-8277-94b3ffea864b, spaces120: with two spaces after the
        // name, the comparator's history.jsonl keeps '/color  mauve' and '/upgrade  now' as typed,
        // as it keeps an unknown name's line, while its transcript shows '❯ /color mauve'. Under
        // its refusal of /upgrade, a command it never lists, it adds the arguments in a second
        // notice.
        let start = Instant::now();
        let mut composer = fresh();
        let enter = |composer: &mut Composer, text: &str| {
            typed(composer, text, start);
            press(composer, Key::Enter, start)
        };
        let notice = |text: &str| Effect::Transcript(Entry::Notice(text.into()));
        assert_eq!(
            enter(&mut composer, "/color  mauve"),
            [
                Effect::History("/color  mauve".into()),
                Effect::Transcript(Entry::Submitted {
                    line: "/color mauve".into(),
                    result: vec!["\"mauve\" isn't an available color. Options: red, blue, green, yellow, purple, orange, pink, cyan, default".into()],
                }),
            ]
        );
        assert_eq!(
            enter(&mut composer, "/upgrade  now"),
            [
                Effect::History("/upgrade  now".into()),
                notice("/upgrade is not available in Ryuzi."),
                notice("Args from /upgrade: now"),
            ]
        );
        assert_eq!(
            enter(&mut composer, "/upgrade"),
            [
                Effect::History("/upgrade".into()),
                notice("/upgrade is not available in Ryuzi."),
            ]
        );
        // A hosted command the comparator lists and runs gives only ADR 0038's line.
        assert_eq!(
            enter(&mut composer, "/radio  extra   spaces"),
            [
                Effect::History("/radio  extra   spaces".into()),
                notice("/radio is not available in Ryuzi."),
            ]
        );
        assert_eq!(
            enter(&mut composer, "/tui  classic"),
            [
                Effect::History("/tui  classic".into()),
                Effect::Switch(Renderer::Classic, "/tui classic".into()),
            ]
        );
        assert!(composer.draft().is_empty());
        // fixtures/discovery/history-line-as-typed-120x40.json: leading spaces stay in the
        // history line, trailing ones do not.
        assert_eq!(
            enter(&mut composer, "  /tui fullscreen  "),
            [
                Effect::History("  /tui fullscreen".into()),
                Effect::Switch(Renderer::Fullscreen, "/tui fullscreen".into()),
            ]
        );
        assert_eq!(
            enter(&mut composer, "  /nosuch  x  "),
            [
                Effect::History("  /nosuch  x".into()),
                notice("Unknown command: /nosuch"),
                notice("Args from unknown skill: x"),
            ]
        );
    }

    /// The comparator's off-for-setup commands besides /logout (fixtures/discovery/
    /// slash-args-row-120x40.json, launches 2 to 5).
    const OFF_FOR_SETUP: [&str; 27] = [
        "advisor",
        "artifact-capabilities",
        "artifact-diagramming",
        "artifacts",
        "autofix-pr",
        "chrome",
        "claude-in-chrome",
        "design",
        "design-login",
        "design-sync",
        "desktop",
        "import",
        "install-github-app",
        "install-slack-app",
        "privacy-settings",
        "rate-limit-options",
        "remote-control",
        "remote-env",
        "schedule",
        "skill-doctor",
        "slides",
        "teleport",
        "ultrareview",
        "upgrade",
        "usage-credits",
        "voice",
        "web-setup",
    ];

    #[test]
    fn each_refusal_names_its_arguments_with_secrets_masked() {
        // slash-args-row-120x40.json: every off-for-setup name typed with an argument is refused
        // (ADR 0038 gives Ryuzi's line in place of the reason) and the arguments follow, ends
        // trimmed and secret-like text replaced. A line that holds a secret is kept out of the
        // history.
        let start = Instant::now();
        let mut composer = fresh();
        let enter = |composer: &mut Composer, text: &str| {
            typed(composer, text, start);
            press(composer, Key::Enter, start)
        };
        let notice = |text: &str| Effect::Transcript(Entry::Notice(text.into()));
        for name in OFF_FOR_SETUP {
            assert_eq!(
                enter(&mut composer, &format!("/{name} x")),
                [
                    Effect::History(format!("/{name} x").as_str().into()),
                    notice(&format!("/{name} is not available in Ryuzi.")),
                    notice(&format!("Args from /{name}: x")),
                ],
                "/{name}"
            );
            assert_eq!(
                enter(&mut composer, &format!("/{name}")),
                [
                    Effect::History(format!("/{name}").as_str().into()),
                    notice(&format!("/{name} is not available in Ryuzi.")),
                ],
                "/{name}"
            );
        }
        let key = ["sk-ant-", "PROBE0FAKE0TOKEN0000"].concat();
        let github = ["ghp_", "PROBE0FAKE0TOKEN0000000000"].concat();
        let aws = ["AKIA", "PROBEFAKE0000000"].concat();
        for (arguments, shown) in [
            (key.clone(), "<token>"),
            ("Bearer PROBE0FAKE0TOKEN00".to_string(), "Bearer <token>"),
            (github, "<token>"),
            (aws, "<token>"),
            (format!("key={key} rest"), "key=<token> rest"),
        ] {
            assert_eq!(
                enter(&mut composer, &format!("/upgrade {arguments}")),
                [
                    notice("/upgrade is not available in Ryuzi."),
                    notice(&format!("Args from /upgrade: {shown}")),
                ],
                "{arguments}"
            );
        }
        assert_eq!(
            enter(&mut composer, "/upgrade sk-short"),
            [
                Effect::History("/upgrade sk-short".into()),
                notice("/upgrade is not available in Ryuzi."),
                notice("Args from /upgrade: sk-short"),
            ]
        );
        assert_eq!(
            enter(&mut composer, &format!("/design {key}")),
            [
                notice("/design is not available in Ryuzi."),
                notice("Args from /design: <token>"),
            ]
        );
        assert_eq!(
            enter(&mut composer, &format!("/nosuch {key}")),
            [
                notice("Unknown command: /nosuch"),
                notice("Args from unknown skill: <token>"),
            ]
        );
        // The name is looked up in its own case, and a hidden name is never suggested.
        assert_eq!(
            enter(&mut composer, "/Upgrade x"),
            [
                Effect::History("/Upgrade x".into()),
                notice("Unknown command: /Upgrade"),
                notice("Args from unknown skill: x"),
            ]
        );
        assert_eq!(
            enter(&mut composer, "/upgrade   a  b  "),
            [
                Effect::History("/upgrade   a  b".into()),
                notice("/upgrade is not available in Ryuzi."),
                notice("Args from /upgrade: a  b"),
            ]
        );
        // A hidden exact-name built-in typed with an argument gets no arguments row.
        let hidden = enter(&mut composer, "/agents now");
        assert!(
            !hidden.iter().any(|effect| matches!(
                effect,
                Effect::Transcript(Entry::Notice(text)) if text.starts_with("Args from")
            )),
            "{hidden:?}"
        );
    }

    #[test]
    fn an_index_worker_that_fails_is_reported_and_the_wait_backs_off() {
        // Wave 8 finding 7: a worker that ends without an index leaves a notice, and while the
        // read is pending the composer looks for it every 10 ms only at first.
        #[derive(Debug)]
        struct Failing;
        impl Paths for Failing {
            fn top_level(&self) -> Vec<String> {
                Vec::new()
            }
            fn index(&self) -> mention::Index {
                panic!("the probe's index fails")
            }
        }
        #[derive(Debug)]
        struct Hung(Arc<(Mutex<bool>, Condvar)>);
        impl Paths for Hung {
            fn top_level(&self) -> Vec<String> {
                Vec::new()
            }
            fn index(&self) -> mention::Index {
                let (lock, released) = &*self.0;
                let mut done = lock.lock().unwrap();
                while !*done {
                    done = released.wait(done).unwrap();
                }
                mention::Index::default()
            }
        }
        let start = Instant::now();
        let catalog = || Catalog::new(Vec::new(), Vec::new(), false);
        let mut composer = Composer::new(catalog(), Some(Box::new(Failing)));
        typed(&mut composer, "@x", start);
        let mut notices = Vec::new();
        for step in 1..200 {
            composer.expire(start + Duration::from_millis(10 * step));
            notices.extend(composer.take_notices());
            if !notices.is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            notices,
            [Entry::Notice(
                "The @ list could not read the Workspace's files.".into()
            )]
        );
        assert_eq!(composer.take_notices(), []);
        assert_eq!(composer.deadline(), None);

        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let mut composer = Composer::new(catalog(), Some(Box::new(Hung(Arc::clone(&gate)))));
        typed(&mut composer, "@x", start);
        composer.expire(start);
        assert_eq!(composer.deadline(), Some(start + INDEX_POLL));
        let later = start + Duration::from_secs(5);
        composer.expire(later);
        let wait = composer.deadline().unwrap() - later;
        assert!(wait > INDEX_POLL, "{wait:?}");
        let (lock, released) = &*gate;
        *lock.lock().unwrap() = true;
        released.notify_all();
    }

    #[test]
    fn long_pastes_become_numbered_placeholders() {
        let start = Instant::now();
        let mut composer = fresh();
        let paste = |composer: &mut Composer, text: &str| {
            composer.handle(Input::Paste(text.into()), start, WIDTH, ROWS);
        };
        paste(&mut composer, &"x".repeat(800));
        assert_eq!(composer.draft().text().len(), 800);
        assert_eq!(composer.footer(), None);
        paste(&mut composer, "a\rb\rc");
        assert!(composer.draft().text().ends_with("a\nb\nc"));
        composer = fresh();
        paste(&mut composer, &"x".repeat(801));
        paste(&mut composer, "1\r2\r3\r4\r5");
        assert_eq!(
            composer.draft().text(),
            "[Pasted text #1][Pasted text #2 +4 lines]"
        );
        assert_eq!(composer.footer(), Some("  paste again to expand"));
        // On a short screen fewer line breaks make a placeholder.
        composer = fresh();
        composer.handle(Input::Paste("a\rb".into()), start, WIDTH, 10);
        assert_eq!(composer.draft().text(), "[Pasted text #1 +1 lines]");
    }

    /// A `/background` prompt is handed to another process, which has no paste to read a
    /// placeholder from.
    #[test]
    fn a_background_prompt_takes_its_pasted_text() {
        let now = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/bg fix ", now);
        composer.handle(Input::Paste("one\r2\r3\r4".into()), now, WIDTH, ROWS);
        let effects = press(&mut composer, Key::Enter, now);
        let prompt = effects.iter().find_map(|effect| match effect {
            Effect::Background { prompt, .. } => Some(prompt.as_str()),
            _ => None,
        });
        assert_eq!(prompt, Some("fix \none\n2\n3\n4"));
    }

    #[test]
    fn paste_numbers_follow_the_launch_and_only_live_spans_have_contents() {
        let now = Instant::now();
        let mut composer = fresh();
        let paste = |c: &mut Composer, s: &str| {
            c.handle(Input::Paste(s.into()), now, WIDTH, ROWS);
        };
        let p = "one\n2\n3\n4";
        let q = "two\n2\n3\n4";
        paste(&mut composer, &p.replace('\n', "\r"));
        paste(&mut composer, q);
        assert_eq!(
            composer.draft().pastes().collect::<Vec<_>>(),
            [(1, p), (2, q)]
        );
        press(&mut composer, Key::Backspace, now);
        assert_eq!(composer.draft().pastes().collect::<Vec<_>>(), [(1, p)]);
        paste(&mut composer, p);
        assert_eq!(
            composer.draft().pastes().collect::<Vec<_>>(),
            [(1, p), (3, p)]
        );
        paste(&mut composer, p);
        assert_eq!(composer.draft().pastes().collect::<Vec<_>>(), [(1, p)]);
        press(&mut composer, Key::CtrlC, now);
        paste(&mut composer, q);
        assert_eq!(composer.draft().pastes().collect::<Vec<_>>(), [(4, q)]);
        press(&mut composer, Key::Home, now);
        paste(&mut composer, "[Pasted text #4 +3 lines]");
        press(&mut composer, Key::Delete, now);
        assert_eq!(composer.draft().pastes().count(), 0);
        assert_eq!(composer.draft().request(), "[Pasted text #4 +3 lines]");
    }

    #[test]
    fn paste_history_down_restores_a_pending_paste_and_edits_follow_it() {
        let now = Instant::now();
        let mut composer = fresh();
        composer.handle(Input::Paste("a\nb\nc\nd".into()), now, WIDTH, ROWS);
        press(&mut composer, Key::Enter, now);
        composer.handle(Input::Paste("1\n2\n3\n4".into()), now, WIDTH, ROWS);
        press(&mut composer, Key::Up, now);
        assert_eq!(composer.draft().pastes().next(), Some((1, "a\nb\nc\nd")));
        press(&mut composer, Key::Down, now);
        assert_eq!(composer.draft().pastes().next(), Some((2, "1\n2\n3\n4")));
        composer.edited(Ok("  x[Pasted text #2 +3 lines]z  ".into()), now);
        let effects = press(&mut composer, Key::Enter, now);
        let [Effect::History(history), Effect::Submit(prompt)] = &effects[..] else {
            panic!("{effects:?}")
        };
        assert_eq!(history.text(), "x[Pasted text #2 +3 lines]z");
        assert_eq!(prompt.echo(), "x\n1\n2\n3\n4\nz");
    }

    #[test]
    fn the_paste_hint_ends_when_its_placeholder_leaves_the_draft() {
        let start = Instant::now();
        let mut composer = fresh();
        composer.handle(Input::Paste("1\r2\r3\r4".into()), start, WIDTH, ROWS);
        typed(&mut composer, " and more", start);
        assert_eq!(composer.footer(), Some("  paste again to expand"));
        // Ctrl+C clears the draft: the exit hint shows, then nothing.
        press(&mut composer, Key::CtrlC, start);
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        composer.expire(start + Duration::from_millis(900));
        assert_eq!(composer.footer(), None);
    }

    fn selected(composer: &Composer) -> Option<String> {
        match composer.menu()? {
            Menu::Commands {
                items, selected, ..
            } => selected.map(|at| items[at].label.clone()),
            Menu::Mentions {
                suggestions,
                selected,
            } => selected.map(|at| suggestions[at].text()),
            Menu::Choices { choices, selected } => selected.map(|at| choices[at].clone()),
            Menu::NoMatch(draft) => Some(format!("no match for {draft}")),
        }
    }

    #[test]
    fn the_description_column_follows_the_listed_names_only() {
        // Four cells, the longest '/name' the unfiltered menu lists, three cells: 23 for the
        // built-in ones ('/auto-mode-setup', slash-menu-120x40.json), 28 with the project command
        // '/frontend:forms:field' (project-commands-120x40.json). A hidden command such as
        // '/workflow-launch-exec' (21 cells) leaves it, also while an exact query lists it
        // (ADR 0038, evidence 72a1d676 hidden120).
        let start = Instant::now();
        let column = |composer: &Composer| match composer.menu() {
            Some(Menu::Commands { column, .. }) => column,
            other => panic!("no command menu: {other:?}"),
        };
        let mut composer = fresh();
        typed(&mut composer, "/", start);
        assert_eq!(column(&composer), 23);
        typed(&mut composer, "workflow-launch-exec", start);
        assert_eq!(
            selected(&composer).as_deref(),
            Some("/workflow-launch-exec")
        );
        assert_eq!(column(&composer), 23);
        let project = Command {
            name: "frontend:forms:field".into(),
            description: "Project".into(),
            aliases: Vec::new(),
            hint: None,
            origin: Origin::Project,
            fullscreen_only: false,
            file: None,
        };
        let catalog = Catalog::new(Vec::new(), vec![project], false);
        let mut composer = Composer::new(catalog, None);
        typed(&mut composer, "/", start);
        assert_eq!(column(&composer), 28);
    }

    #[test]
    fn the_menu_follows_the_draft_and_wraps() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/", start);
        assert_eq!(selected(&composer).as_deref(), Some("/add-dir"));
        press(&mut composer, Key::Up, start);
        assert_eq!(selected(&composer).as_deref(), Some("/team-onboarding"));
        press(&mut composer, Key::Down, start);
        assert_eq!(selected(&composer).as_deref(), Some("/add-dir"));
        typed(&mut composer, "qui", start);
        assert_eq!(selected(&composer).as_deref(), Some("/exit (quit)"));
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::History("/quit".into()), Effect::Exit]
        );
    }

    /// suggestion-queue-keys-120x40.json, lists: Ctrl+P and Ctrl+N move an open list as Up and
    /// Down do, wrapping at both ends, and recall no history; the no-match row takes neither, so
    /// they recall as on a closed list, and the kept draft Down brings back draws no no-match row
    /// until it is typed in (chunk-7efwbsvy.js `Ni`, `Wi`, `q0`).
    #[test]
    fn ctrl_p_and_ctrl_n_move_an_open_list_as_up_and_down_do() {
        let start = Instant::now();
        // A composer whose history holds one prompt, with `text` typed.
        let open = |text: &str| {
            let paths = Listed(vec!["alpha.txt", "bravo.txt", "charlie.txt"]);
            let catalog = Catalog::new(Vec::new(), Vec::new(), false);
            let mut composer = Composer::new(catalog, Some(Box::new(paths)));
            typed(&mut composer, "bravo two", start);
            press(&mut composer, Key::Enter, start);
            typed(&mut composer, text, start);
            composer
        };
        for (up, down) in [(Key::CtrlP, Key::CtrlN), (Key::Up, Key::Down)] {
            for (text, keys, expected) in [
                (
                    "/",
                    [down, up, up, down],
                    [
                        "/auto-mode-setup",
                        "/add-dir",
                        "/team-onboarding",
                        "/add-dir",
                    ],
                ),
                (
                    "@",
                    [down, down, up, up],
                    ["alpha.txt", "bravo.txt", "alpha.txt", "charlie.txt"],
                ),
                (
                    "/color ",
                    [down, up, up, down],
                    ["red", "default", "cyan", "default"],
                ),
            ] {
                let mut composer = open(text);
                for (key, expected) in keys.into_iter().zip(expected) {
                    assert!(press(&mut composer, key, start).is_empty(), "{key:?}");
                    assert_eq!(selected(&composer).as_deref(), Some(expected), "{key:?}");
                    assert_eq!(composer.draft().text(), text, "{key:?} recalled");
                }
            }
            let mut composer = open("/zzzq");
            press(&mut composer, up, start);
            assert_eq!(composer.draft().text(), "bravo two", "{up:?} on no match");
            press(&mut composer, down, start);
            assert_eq!(composer.draft().text(), "/zzzq", "{down:?} on no match");
            assert_eq!(
                composer.menu(),
                None,
                "{down:?} brings no no-match row back"
            );
            press(&mut composer, Key::End, start);
            typed(&mut composer, "x", start);
            assert_eq!(selected(&composer).as_deref(), Some("no match for /zzzqx"));
        }
    }

    #[test]
    fn esc_closes_the_menu_until_the_text_changes() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/he", start);
        press(&mut composer, Key::Left, start);
        assert_eq!(selected(&composer).as_deref(), Some("/help"));
        assert!(press(&mut composer, Key::Esc, start).is_empty());
        assert_eq!(composer.menu(), None);
        assert_eq!(composer.notice(), None);
        press(&mut composer, Key::Right, start);
        assert_eq!(composer.menu(), None);
        typed(&mut composer, "x", start);
        assert_eq!(selected(&composer).as_deref(), Some("no match for /hex"));
    }

    #[test]
    fn esc_on_the_no_match_row_arms_a_clear_that_the_row_hides() {
        // The comparator keeps the row, and a second Esc within the window clears the draft
        // (evidence 53c4d5d6, ma120 and macl120).
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/zzq", start);
        assert!(press(&mut composer, Key::Esc, start).is_empty());
        assert_eq!(composer.menu(), Some(Menu::NoMatch("/zzq".into())));
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        let later = start + Duration::from_millis(150);
        assert_eq!(
            press(&mut composer, Key::Esc, later),
            [Effect::History("/zzq".into())]
        );
        assert!(composer.draft().is_empty());
        assert_eq!(composer.menu(), None);
    }

    #[test]
    fn a_fuzzy_only_match_selects_nothing_until_up_or_down() {
        // No name, alias or part of one starts with the query (evidence 53c4d5d6, mb120 and
        // mbcl120).
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/rene", start);
        let Some(Menu::Commands {
            items,
            selected: first,
            ..
        }) = composer.menu()
        else {
            panic!("no menu for /rene");
        };
        assert_eq!(first, None);
        assert!(items.len() > 1);
        press(&mut composer, Key::Up, start);
        assert_eq!(
            selected(&composer),
            items.last().map(|item| item.label.clone())
        );
        press(&mut composer, Key::Down, start);
        assert_eq!(selected(&composer), Some(items[0].label.clone()));
        composer = fresh();
        typed(&mut composer, "/helx", start);
        assert_eq!(selected(&composer), None);
        press(&mut composer, Key::Tab, start);
        assert_eq!(composer.draft().text(), "/help ");
        // A prefix, an alias and a part still select the first match.
        composer = fresh();
        typed(&mut composer, "/rese", start);
        assert_eq!(selected(&composer).as_deref(), Some("/clear (reset)"));
    }

    #[test]
    fn enter_with_nothing_selected_submits_the_draft_and_suggests_a_name() {
        // '/hel', Down, 'x', Enter in the comparator (evidence c3e1fd9c, dismiss120).
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/hel", start);
        press(&mut composer, Key::Down, start);
        typed(&mut composer, "x", start);
        assert_eq!(selected(&composer), None);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/helx".into()),
                Effect::Transcript(Entry::Notice(
                    "Unknown command: /helx. Did you mean /help?".into()
                ))
            ]
        );
        assert!(composer.draft().is_empty());
    }

    #[test]
    fn a_second_slash_opens_no_menu() {
        // Evidence c3e1fd9c, slash120 and slashcl120, with a user command /deploy.
        let start = Instant::now();
        let deploy = Command {
            name: "deploy".into(),
            description: "Deploy".into(),
            aliases: Vec::new(),
            hint: None,
            origin: Origin::User,
            fullscreen_only: false,
            file: None,
        };
        let catalog = Catalog::new(vec![deploy], Vec::new(), false);
        let mut composer = Composer::new(catalog, None);
        typed(&mut composer, "/dep", start);
        assert_eq!(selected(&composer).as_deref(), Some("/deploy"));
        press(&mut composer, Key::Home, start);
        typed(&mut composer, "/", start);
        assert_eq!(composer.draft().text(), "//dep");
        assert_eq!(composer.menu(), None);
        press(&mut composer, Key::Delete, start);
        press(&mut composer, Key::Right, start);
        typed(&mut composer, "/", start);
        assert_eq!(composer.draft().text(), "/d/ep");
        assert_eq!(composer.menu(), None);
    }

    fn probe_prompt(name: &str, path: &str, skill: bool, origin: Origin) -> Command {
        use crate::domain::command::PromptFile;

        Command {
            name: name.into(),
            description: path.into(),
            aliases: Vec::new(),
            hint: None,
            origin,
            fullscreen_only: false,
            file: Some(PromptFile {
                path: path.into(),
                skill,
                user_invocable: true,
                model_invocable: true,
                workflow: None,
            }),
        }
    }

    #[test]
    fn enter_chooses_the_highlighted_prompt_after_backspacing_a_tab_completion() {
        let start = Instant::now();
        let first = probe_prompt("probe-x", "commands/probe-x.md", false, Origin::Project);
        let next = probe_prompt("probe-xyz", "commands/probe-xyz.md", false, Origin::Project);
        let catalog = Catalog::new(vec![], vec![first, next.clone()], false);
        for key in [Key::Enter, Key::Tab] {
            let mut composer = Composer::new(catalog.clone(), None);
            typed(&mut composer, "/probe-x", start);
            press(&mut composer, Key::Tab, start);
            press(&mut composer, Key::Backspace, start);
            press(&mut composer, Key::Down, start);
            composer.set_catalog(catalog.clone(), start);
            assert_eq!(selected(&composer).as_deref(), Some("/probe-xyz"));

            if key == Key::Tab {
                press(&mut composer, Key::Tab, start);
                assert_eq!(composer.draft().text(), "/probe-xyz ");
            }
            let effects = press(&mut composer, Key::Enter, start);
            assert!(
                effects.iter().any(|effect| matches!(
                    effect, Effect::SubmitCommand(Invocation { command, .. }) if command == &next
                )),
                "{effects:?}"
            );
        }
    }

    #[test]
    fn a_missing_tab_completion_requires_navigation_to_select_its_replacement() {
        let start = Instant::now();
        let command = probe_prompt("probe-x", "commands/probe-x.md", false, Origin::Project);
        let skill = probe_prompt("probe-x", "skills/probe-x/SKILL.md", true, Origin::Project);
        let catalog = |command| Catalog::new(vec![], vec![command], false);
        for navigate in [false, true] {
            let mut composer = Composer::new(catalog(command.clone()), None);
            typed(&mut composer, "/probe-x", start);
            press(&mut composer, Key::Tab, start);
            composer.set_catalog(catalog(skill.clone()), start);
            press(&mut composer, Key::Backspace, start);
            assert_eq!(selected(&composer), None);

            let expected = if navigate {
                press(&mut composer, Key::Down, start);
                &skill
            } else {
                &command
            };
            press(&mut composer, Key::Tab, start);
            let effects = press(&mut composer, Key::Enter, start);
            assert!(
                effects.iter().any(|effect| matches!(
                    effect, Effect::SubmitCommand(Invocation { command, .. }) if command == expected
                )),
                "{effects:?}"
            );
        }
    }

    #[test]
    fn repeated_catalog_refreshes_and_cursor_motion_keep_a_replaced_prompt_unselected() {
        let start = Instant::now();
        let command = probe_prompt("probe-x", "commands/probe-x.md", false, Origin::Project);
        let skill = probe_prompt("probe-x", "skills/probe-x/SKILL.md", true, Origin::Project);
        let catalog = |command| Catalog::new(vec![], vec![command], false);
        let mut composer = Composer::new(catalog(command.clone()), None);
        typed(&mut composer, "/probe-x", start);
        composer.set_catalog(catalog(skill.clone()), start);
        assert_eq!(selected(&composer), None);

        for key in [Key::Left, Key::Home, Key::Right, Key::End] {
            press(&mut composer, key, start);
            composer.set_catalog(catalog(skill.clone()), start);
            assert_eq!(selected(&composer), None, "{key:?}");
        }
        let effects = press(&mut composer, Key::Enter, start);
        assert!(effects.iter().any(|effect| matches!(
            effect, Effect::SubmitCommand(Invocation { command: selected, .. }) if selected == &command
        )), "{effects:?}");
    }

    #[test]
    fn a_catalog_refresh_does_not_choose_a_replacement_for_a_selected_prompt() {
        let start = Instant::now();
        let command = probe_prompt(
            "deploy-prod",
            "commands/deploy-prod.md",
            false,
            Origin::Project,
        );
        let skill = probe_prompt(
            "deploy-prod",
            "skills/deploy-prod/SKILL.md",
            true,
            Origin::Project,
        );
        let catalog = |command| Catalog::new(Vec::new(), vec![command], false);
        let mut composer = Composer::new(catalog(command.clone()), None);
        typed(&mut composer, "/deploy-prod", start);
        assert_eq!(selected(&composer).as_deref(), Some("/deploy-prod"));

        composer.set_catalog(catalog(skill.clone()), start);
        let effects = press(&mut composer, Key::Enter, start);
        assert!(
            effects.iter().any(|effect| matches!(
                effect, Effect::SubmitCommand(Invocation { command: selected, .. }) if selected == &command
            )),
            "{effects:?}"
        );

        typed(&mut composer, "/deploy-prod", start);
        let effects = press(&mut composer, Key::Enter, start);
        assert!(
            effects.iter().any(|effect| matches!(
                effect, Effect::SubmitCommand(Invocation { command: selected, .. }) if selected == &skill
            )),
            "{effects:?}"
        );
    }

    #[test]
    fn wiring_removed_names_receive_the_standard_unknown_command_notices() {
        for (name, operands) in [
            ("account", ["", "openai work", "list"]),
            ("combo", ["", "openai work", "list"]),
            ("models", ["", "openai", "unavailable --test-all"]),
            ("test", ["", "openai work", "list"]),
            ("setup", ["x", "openai work", "list"]),
        ] {
            for args in operands {
                let start = Instant::now();
                let mut composer = fresh();
                let line = format!("/{name} {args}").trim_end().to_owned();
                let mut expected = vec![Effect::History(line.as_str().into())];
                expected.extend(
                    composer
                        .unknown_command(name, args)
                        .into_iter()
                        .map(Effect::Transcript),
                );
                typed(&mut composer, &line, start);
                assert_eq!(press(&mut composer, Key::Enter, start), expected, "{line}");
            }
        }
    }

    #[test]
    fn wiring_led_filters_replay_the_selected_row_and_menu() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/discovery/no-match-row-and-unled-filters-120x40.json"
        ))
        .unwrap();
        let steps = fixture["launches"][1]["steps"].as_array().unwrap();
        let start = Instant::now();
        for (query, sequence) in [("/setup", &steps[..3]), ("/mode-s", &steps[3..6])] {
            let mut composer = fresh();
            let mut rows = [""; 5];
            assert_eq!(sequence[0]["input"]["text"], query);
            written(&mut composer, query, start);
            for step in sequence {
                for key in step["input"]["keys"].as_array().into_iter().flatten() {
                    let key = match key.as_str().unwrap() {
                        "Down" => Key::Down,
                        "Up" => Key::Up,
                        other => panic!("unexpected key {other}"),
                    };
                    press(&mut composer, key, start);
                }
                for (i, row) in rows.iter_mut().enumerate() {
                    if let Some(text) = step["rowsChanged"][(31 + i).to_string()].as_str() {
                        *row = text;
                    }
                }
                // Omit the bundled /doctor skill and move descriptions from column 32 to 23.
                let expected: Vec<_> = rows
                    .iter()
                    .filter(|row| !row.is_empty() && !row.contains("{bundledSkillDescription"))
                    .map(|row| row.replacen(&" ".repeat(32 - 23), "", 1))
                    .collect();
                let focus = step["selected"].as_str().unwrap();
                let mut window = vec![String::new(); 5 - expected.len()];
                window.extend(expected);
                assert_eq!(menu_window(&composer), window, "{query}");
                assert_eq!(selected(&composer).as_deref(), Some(focus));
            }
            let mut exact = fresh();
            written(&mut exact, sequence[0]["selected"].as_str().unwrap(), start);
            assert_eq!(
                press(&mut composer, Key::Enter, start),
                press(&mut exact, Key::Enter, start)
            );
            assert_eq!(composer.draft().text(), exact.draft().text());
        }
    }

    #[test]
    fn wiring_menu_and_help_list_both_local_commands() {
        let mut composer = fresh();
        typed(&mut composer, "/", Instant::now());
        let Some(Menu::Commands { items, .. }) = composer.menu() else {
            panic!()
        };
        let help = menu::help_commands(&composer.catalog);
        let recorded: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/discovery/argument-hints-and-tie-order-120x40.json"
        ))
        .unwrap();
        // The first recorded list walks the unfiltered menu, then starts the aliases at /reset.
        let mut names: Vec<_> = recorded["launches"][0]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|step| step["input"]["text"].as_str().unwrap().trim())
            .take_while(|name| *name != "/reset")
            .collect();
        let config = names.iter().position(|name| *name == "/config").unwrap();
        names.insert(config + 1, "/connect");
        // The bundled /batch and /debug skills, which Ryuzi ships, sort first among the prompt
        // commands (fixtures/background/batch-command-120x40.json,
        // terminal/debug-command-120x40.json).
        let init = names.iter().position(|name| *name == "/init").unwrap();
        names.splice(init..init, ["/batch", "/debug"]);
        // So does /loop, after /insights (fixtures/discovery/menu-window-and-long-names-120x40.json).
        let statusline = names
            .iter()
            .position(|name| *name == "/statusline")
            .unwrap();
        names.insert(statusline, "/loop");
        assert!(items
            .iter()
            .map(|item| item.label.as_str())
            .eq(names.iter().copied()));
        names.sort_unstable();
        assert!(help.iter().map(|row| row.item.label.as_str()).eq(names));
        for (name, description) in [
            ("/connect", "Connect a Provider and manage its accounts"),
            ("/model", "Choose a Model, its effort or a Combo"),
        ] {
            let item = Item {
                label: name.into(),
                description: description.into(),
            };
            assert!(items.contains(&item));
            assert!(help.iter().any(|row| !row.custom && row.item == item));
        }
    }

    #[test]
    fn a_contributed_command_runs_after_dismissing_the_menu() {
        let start = Instant::now();
        let command = probe_prompt("test", "commands/test.md", false, Origin::User);
        let catalog = Catalog::new(vec![command.clone()], Vec::new(), false);
        let mut composer = Composer::new(catalog, None);
        typed(&mut composer, "/test", start);
        press(&mut composer, Key::Esc, start);
        let effects = press(&mut composer, Key::Enter, start);
        assert!(
            effects.iter().any(|effect| matches!(
                effect, Effect::SubmitCommand(Invocation { command: selected, .. }) if selected == &command
            )),
            "{effects:?}"
        );
    }

    #[test]
    fn reset_credit_is_an_unknown_command() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/reset-credit", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/reset-credit".into()),
                Effect::Transcript(Entry::Notice("Unknown command: /reset-credit".into()))
            ]
        );
    }

    #[test]
    fn quota_is_an_unknown_command() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/quota openai x", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/quota openai x".into()),
                Effect::Transcript(Entry::Notice(
                    "Unknown command: /quota. Did you mean /quit?".into()
                )),
                Effect::Transcript(Entry::Notice("Args from unknown skill: openai x".into()))
            ]
        );
    }

    #[test]
    fn an_unknown_command_with_arguments_adds_them_in_a_second_notice() {
        // evidence 53c4d5d6, md120.
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/nosuch foo bar", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/nosuch foo bar".into()),
                Effect::Transcript(Entry::Notice("Unknown command: /nosuch".into())),
                Effect::Transcript(Entry::Notice("Args from unknown skill: foo bar".into()))
            ]
        );
        typed(&mut composer, "/hlep foo", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start)[1..],
            [
                Effect::Transcript(Entry::Notice(
                    "Unknown command: /hlep. Did you mean /help?".into()
                )),
                Effect::Transcript(Entry::Notice("Args from unknown skill: foo".into()))
            ]
        );
    }

    #[test]
    fn the_history_skips_a_draft_equal_to_the_last_one_kept() {
        // The comparator in one session (evidence c3e1fd9c, dup120): '/he' cleared twice,
        // '/xyzzy' submitted twice and '/he' cleared once more keep '/he', '/xyzzy', '/he'.
        let start = Instant::now();
        let mut composer = fresh();
        let mut kept = Vec::new();
        let mut keep = |effects: Vec<Effect>| {
            kept.extend(effects.into_iter().filter_map(|effect| match effect {
                Effect::History(text) => Some(text.text()),
                _ => None,
            }));
        };
        for (text, keys) in [
            ("/he", &[Key::Esc, Key::Esc, Key::Esc][..]),
            ("/he", &[Key::Esc, Key::Esc, Key::Esc]),
            ("/xyzzy", &[Key::Enter]),
            ("/xyzzy", &[Key::Enter]),
            ("/he", &[Key::Esc, Key::Esc, Key::Esc]),
        ] {
            typed(&mut composer, text, start);
            for key in keys {
                keep(press(&mut composer, *key, start));
            }
            assert!(composer.draft().is_empty(), "{text}");
        }
        assert_eq!(kept, ["/he", "/xyzzy", "/he"]);
    }

    #[test]
    fn tab_completes_a_command_and_shows_its_hint() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/he", start);
        press(&mut composer, Key::Tab, start);
        assert_eq!(composer.draft().text(), "/help ");
        assert_eq!(composer.menu(), None);
        assert_eq!(composer.hint().as_deref(), Some("[command]"));
        typed(&mut composer, "x", start);
        assert_eq!(composer.hint(), None);
    }

    #[test]
    fn tab_on_an_entry_shown_with_its_alias_completes_the_alias() {
        // The comparator completes the alias the entry shows, and shows its command's hint
        // (evidence 72a1d676, atab120 and args120).
        let start = Instant::now();
        for (query, draft, hint) in [
            ("/rese", "/reset ", Some("[name]")),
            ("/qu", "/quit ", None),
            ("/bg", "/bg ", Some("[prompt]")),
            ("/plu", "/plugins ", None),
            ("/sett", "/settings ", Some("[key=value]")),
            (
                "/continue",
                "/continue ",
                Some("[session ID or search term]"),
            ),
            ("/he", "/help ", Some("[command]")),
        ] {
            let mut composer = fresh();
            typed(&mut composer, query, start);
            press(&mut composer, Key::Tab, start);
            assert_eq!(composer.draft().text(), draft, "{query}");
            assert_eq!(composer.hint().as_deref(), hint, "{query}");
        }
    }

    #[test]
    fn an_alias_that_names_another_command_completes_the_entrys_own_name() {
        // A user command named 'new' takes that name from /clear's alias, so Tab on
        // '/clear (new)' completes '/clear ', which runs the entry it was on.
        let start = Instant::now();
        let new = Command {
            name: "new".into(),
            description: "Start something new".into(),
            aliases: Vec::new(),
            hint: None,
            origin: Origin::User,
            fullscreen_only: false,
            file: None,
        };
        let catalog = Catalog::new(vec![new], Vec::new(), false);
        let mut composer = Composer::new(catalog, None);
        typed(&mut composer, "/new", start);
        assert_eq!(selected(&composer).as_deref(), Some("/new"));
        press(&mut composer, Key::Down, start);
        assert_eq!(selected(&composer).as_deref(), Some("/clear (new)"));
        press(&mut composer, Key::Tab, start);
        assert_eq!(composer.draft().text(), "/clear ");
    }

    #[test]
    fn a_name_typed_in_other_capitals_with_the_menu_closed_is_unknown() {
        // '/EXIT', Esc and Enter in the comparator (evidence 72a1d676, case120).
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/EXIT", start);
        press(&mut composer, Key::Esc, start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/EXIT".into()),
                Effect::Transcript(Entry::Notice("Unknown command: /EXIT".into()))
            ]
        );
        typed(&mut composer, "/Clera", start);
        press(&mut composer, Key::Esc, start);
        assert_eq!(
            press(&mut composer, Key::Enter, start)[1],
            Effect::Transcript(Entry::Notice(
                "Unknown command: /Clera. Did you mean /clear?".into()
            ))
        );
        // With the menu open the filter ignores case and Enter runs the selected command.
        typed(&mut composer, "/EXIT", start);
        assert_eq!(selected(&composer).as_deref(), Some("/exit"));
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::History("/exit".into()), Effect::Exit]
        );
    }

    #[test]
    fn a_command_run_from_the_menu_closes_it() {
        // '/login', Enter and Esc in the comparator leave an empty composer with no menu
        // (evidence 18f1a5d8, login-menu-cancel).
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/login", start);
        assert_eq!(selected(&composer).as_deref(), Some("/login"));
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/login".into()),
                Effect::Login {
                    provider: String::new(),
                    line: "/login".into()
                }
            ]
        );
        assert_eq!(composer.draft().text(), "");
        assert_eq!(composer.menu(), None);
    }

    #[test]
    fn unknown_commands_and_a_lone_slash_leave_a_notice() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/nosuchcommand", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/nosuchcommand".into()),
                Effect::Transcript(Entry::Notice("Unknown command: /nosuchcommand".into()))
            ]
        );
        typed(&mut composer, "/", start);
        press(&mut composer, Key::Esc, start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/".into()),
                Effect::Transcript(Entry::Row(COMMAND_FORM.into()))
            ]
        );
        // /he now opens Help (fixtures/discovery/filter-and-help.json, step 9), and /the the
        // theme picker. An unimplemented command still leaves its name with the menu closed.
        typed(&mut composer, "/the", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::History("/theme".into()), Effect::Theme]
        );
        typed(&mut composer, "/recap", start);
        assert!(press(&mut composer, Key::Enter, start).is_empty());
        assert_eq!(composer.draft().text(), "/recap");
        assert_eq!(composer.menu(), None);
    }

    /// The comparator's `Nxc` (chunk-7ret7g8y.js): a line whose name no command takes goes to
    /// the Model when the name fails `e8e`, as `/nodir/file.txt` of
    /// fixtures/terminal/wrapped-rows-120x40.json does.
    #[test]
    fn a_line_whose_name_is_no_command_name_is_sent_as_a_prompt() {
        let start = Instant::now();
        for line in [
            "/nodir/file.txt pth01 pth02",
            "/api/users returns 500, fix it",
            "/a.b why",
            "/-x why",
            "/héllo there",
        ] {
            let mut composer = fresh();
            typed(&mut composer, line, start);
            assert_eq!(
                press(&mut composer, Key::Enter, start),
                [Effect::History(line.into()), Effect::Submit(line.into())],
                "{line}"
            );
            assert!(composer.draft().is_empty(), "{line}");
        }
    }

    /// `vln` (chunk-z9jryxrj.js): a '/' or '!' line whose text holds a secret, and any prompt or
    /// cleared draft with a pasted text that holds one, are kept out of the history. The typed
    /// text of an ordinary prompt is recorded.
    #[test]
    fn a_line_that_holds_a_secret_stays_out_of_the_history() {
        let start = Instant::now();
        let key = ["sk-ant-", "PROBE0FAKE0TOKEN0000"].concat();
        let line = format!("/api/users fails with {key}");
        let mut composer = fresh();
        typed(&mut composer, &line, start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::Submit(line.as_str().into())]
        );

        // The secret is in a paste, which the history would keep with the line.
        typed(&mut composer, "/api/users fails: ", start);
        let pasted = format!("one\r2\r3\r{key}");
        composer.handle(Input::Paste(pasted), start, WIDTH, ROWS);
        let effects = press(&mut composer, Key::Enter, start);
        assert!(matches!(&effects[..], [Effect::Submit(_)]), "{effects:?}");

        // A command's paste, an ordinary prompt's paste, a shell line, and cleared drafts.
        let pasted = format!("one\r2\r3\r{key}");
        typed(&mut composer, "/nosuch ", start);
        composer.handle(Input::Paste(pasted.clone()), start, WIDTH, ROWS);
        let effects = press(&mut composer, Key::Enter, start);
        assert!(
            effects.iter().all(|e| matches!(e, Effect::Transcript(_))),
            "{effects:?}"
        );
        typed(&mut composer, "why does this fail: ", start);
        composer.handle(Input::Paste(pasted.clone()), start, WIDTH, ROWS);
        let effects = press(&mut composer, Key::Enter, start);
        assert!(matches!(&effects[..], [Effect::Submit(_)]), "{effects:?}");
        let command = format!("echo {key}");
        typed(&mut composer, &format!("!{command}"), start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [Effect::Shell(command.clone())]
        );
        typed(&mut composer, "a draft: ", start);
        composer.handle(Input::Paste(pasted), start, WIDTH, ROWS);
        assert!(press(&mut composer, Key::Esc, start).is_empty());
        assert!(press(&mut composer, Key::Esc, start).is_empty());
        assert!(composer.draft().is_empty());
        typed(&mut composer, &format!("!{command}"), start);
        assert!(press(&mut composer, Key::Esc, start).is_empty());
        assert!(press(&mut composer, Key::Esc, start).is_empty());
        assert!(composer.draft().is_empty());
        press(&mut composer, Key::Esc, start);
        assert!(composer.history.is_empty(), "{:?}", composer.history);

        let ordinary = format!("the key is {key}");
        typed(&mut composer, &ordinary, start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History(ordinary.as_str().into()),
                Effect::Submit(ordinary.as_str().into())
            ]
        );
    }

    /// A Workspace on a drive whose root holds `made_here` alone.
    #[derive(Debug)]
    struct Root;

    impl Paths for Root {
        fn top_level(&self) -> Vec<String> {
            Vec::new()
        }

        fn index(&self) -> mention::Index {
            mention::Index::default()
        }

        fn exists(&self, path: &str) -> bool {
            path == "/made_here"
        }
    }

    /// The same source: a name that passes `e8e` is a prompt when the path `/name` exists, and an
    /// unknown command when it does not.
    #[test]
    fn a_name_that_is_a_path_is_sent_and_a_missing_one_is_unknown() {
        let start = Instant::now();
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let mut composer = Composer::new(catalog, Some(Box::new(Root)));
        typed(&mut composer, "/made_here is full", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/made_here is full".into()),
                Effect::Submit("/made_here is full".into())
            ]
        );
        typed(&mut composer, "/gone_there is full", start);
        assert_eq!(
            press(&mut composer, Key::Enter, start),
            [
                Effect::History("/gone_there is full".into()),
                Effect::Transcript(Entry::Notice("Unknown command: /gone_there".into())),
                Effect::Transcript(Entry::Notice("Args from unknown skill: is full".into())),
            ]
        );
    }

    #[test]
    fn without_commands_every_name_is_unknown() {
        let start = Instant::now();
        let mut composer = Composer::new(Catalog::default(), None);
        typed(&mut composer, "/", start);
        assert_eq!(composer.menu(), None);
        typed(&mut composer, "exit", start);
        assert_eq!(selected(&composer).as_deref(), Some("no match for /exit"));
        assert_eq!(
            press(&mut composer, Key::Enter, start)[1],
            Effect::Transcript(Entry::Notice("Unknown command: /exit".into()))
        );
    }

    /// Paths for the @ list without a Workspace on disk.
    #[derive(Debug)]
    struct Listed(Vec<&'static str>);

    impl Paths for Listed {
        fn top_level(&self) -> Vec<String> {
            self.0
                .iter()
                .filter(|path| !path.trim_end_matches('\\').contains('/'))
                .map(|path| path.to_string())
                .collect()
        }

        fn index(&self) -> mention::Index {
            mention::Index::new(self.0.iter().map(|path| path.to_string()).collect())
        }
    }

    #[test]
    fn the_mention_list_completes_a_prefix_then_a_path() {
        let start = Instant::now();
        let paths = Listed(vec![
            "src/app\\",
            "src/app/main.rs",
            "src/app/util.rs",
            "src\\",
            "src/lib.rs",
        ]);
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let mut composer = Composer::new(catalog, Some(Box::new(paths)));
        typed(&mut composer, "@", start);
        assert_eq!(
            composer.menu(),
            Some(Menu::Mentions {
                suggestions: vec![Suggestion::Path("src\\".into())],
                selected: None
            })
        );
        indexed(&mut composer);
        press(&mut composer, Key::Backspace, start);
        typed(&mut composer, "look @app", start);
        assert_eq!(selected(&composer), None);
        press(&mut composer, Key::Up, start);
        assert_eq!(selected(&composer).as_deref(), Some("src/app/util.rs"));
        press(&mut composer, Key::Tab, start);
        assert_eq!(composer.draft().text(), "look @src/app");
        assert_eq!(selected(&composer).as_deref(), Some("src/app/util.rs"));
        press(&mut composer, Key::Enter, start);
        assert_eq!(composer.draft().text(), "look @src/app/util.rs ");
        assert_eq!(composer.menu(), None);
    }

    /// Paths whose index waits until the test opens its gate, as reading a large Workspace
    /// takes a while.
    #[derive(Debug)]
    struct Gated(Arc<(Mutex<bool>, Condvar)>);

    impl Paths for Gated {
        fn top_level(&self) -> Vec<String> {
            Vec::new()
        }

        fn index(&self) -> mention::Index {
            let (open, opened) = &*self.0;
            let closed = open.lock().unwrap();
            let wait = Duration::from_secs(5);
            drop(
                opened
                    .wait_timeout_while(closed, wait, |open| !*open)
                    .unwrap(),
            );
            mention::Index::new(vec!["README.md".into()])
        }
    }

    #[test]
    fn the_first_query_does_not_wait_for_the_index() {
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let mut composer = Composer::new(catalog, Some(Box::new(Gated(gate.clone()))));
        let start = Instant::now();
        typed(&mut composer, "@READ", start);
        assert!(
            start.elapsed() < Duration::from_secs(1),
            "the first query waited for the index"
        );
        assert_eq!(composer.menu(), None, "no file rows before the index");
        assert!(
            composer.deadline().is_some(),
            "the composer polls for the index"
        );
        let (open, opened) = &*gate;
        *open.lock().unwrap() = true;
        opened.notify_all();
        let until = Instant::now() + Duration::from_secs(5);
        while composer.menu().is_none() && Instant::now() < until {
            thread::sleep(Duration::from_millis(10));
            composer.expire(Instant::now());
        }
        assert_eq!(
            composer.menu(),
            Some(Menu::Mentions {
                suggestions: vec![Suggestion::Path("README.md".into())],
                selected: None
            })
        );
    }

    /// A folder with a file of its name; the test moves to another.
    #[derive(Debug)]
    struct Moving(Arc<Mutex<PathBuf>>);

    impl Paths for Moving {
        fn folder(&self) -> PathBuf {
            self.0.lock().unwrap().clone()
        }

        fn top_level(&self) -> Vec<String> {
            Vec::new()
        }

        fn index(&self) -> mention::Index {
            mention::Index::new(vec![format!("README-{}.md", self.folder().display())])
        }
    }

    /// fixtures/background/worktree-shell-120x40.json, mention-list: after a move `@` offers the
    /// files of the new folder.
    #[test]
    fn another_folder_has_an_index_of_its_own() {
        let folder = Arc::new(Mutex::new(PathBuf::from("ws")));
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let mut composer = Composer::new(catalog, Some(Box::new(Moving(folder.clone()))));
        for name in ["ws", "worktree", "ws"] {
            *folder.lock().unwrap() = name.into();
            typed(&mut composer, "@READ", Instant::now());
            indexed(&mut composer);
            let offered = Suggestion::Path(format!("README-{name}.md"));
            assert_eq!(
                composer.menu(),
                Some(Menu::Mentions {
                    suggestions: vec![offered],
                    selected: None
                })
            );
            press(&mut composer, Key::CtrlU, Instant::now());
        }
    }

    /// Waits for the index the first '@' started reading.
    fn indexed(composer: &mut Composer) {
        let until = Instant::now() + Duration::from_secs(5);
        while composer.files.as_ref().is_some_and(Files::pending) && Instant::now() < until {
            thread::sleep(Duration::from_millis(1));
            composer.expire(Instant::now());
        }
        assert!(!composer.files.as_ref().is_some_and(Files::pending));
    }

    /// Types `text` in one write: each key but the last is followed by more of the write.
    fn written(composer: &mut Composer, text: &str, at: Instant) {
        let count = text.chars().count();
        for (index, c) in text.chars().enumerate() {
            composer.set_typing(index + 1 < count);
            press(composer, Key::Char(c), at);
        }
    }

    /// A composer over a README.md and src\app\, with its index read and `draft` typed in one
    /// write.
    fn written_over_paths(draft: &str, start: Instant) -> Composer {
        let paths = Listed(vec![
            "README.md",
            "src\\",
            "src\\app\\",
            "src\\app\\main.rs",
        ]);
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let mut composer = Composer::new(catalog, Some(Box::new(paths)));
        typed(&mut composer, "@", start);
        indexed(&mut composer);
        press(&mut composer, Key::Backspace, start);
        written(&mut composer, draft, start);
        composer
    }

    fn readme() -> Option<Menu> {
        Some(Menu::Mentions {
            suggestions: vec![Suggestion::Path("README.md".into())],
            selected: None,
        })
    }

    #[test]
    fn an_at_word_typed_in_one_write_goes_on_listing_while_the_list_is_open() {
        // Evidence c248d0ad-740f-4286-9035-b8d30907ff42, atopen2120 and gitwt120: with the @
        // list open, '@READ' typed in one write lists the paths for 'READ', though its '@'
        // follows a path; typed with no list open it lists nothing.
        let start = Instant::now();
        for open in ["@src\\app\\", "@src"] {
            let mut composer = written_over_paths(open, start);
            assert!(composer.menu().is_some(), "{open}");
            written(&mut composer, "@READ", start);
            assert_eq!(composer.menu(), readme(), "{open}@READ");
            press(&mut composer, Key::Down, start);
            press(&mut composer, Key::Enter, start);
            assert_eq!(composer.draft().text(), format!("{open}@README.md "));
        }
        let composer = written_over_paths("@src\\app\\@READ", start);
        assert_eq!(composer.menu(), None);
        let composer = written_over_paths("x@src", start);
        assert_eq!(composer.menu(), None);
    }

    #[test]
    fn a_bare_at_sign_after_a_path_closes_the_list() {
        // Evidence c248d0ad, atopen2120: '@' typed alone after '@src\app\' closes the list, and
        // so does '@src\app\@' typed in one write; the next key does not open it again.
        let start = Instant::now();
        let mut composer = written_over_paths("@src\\app\\", start);
        written(&mut composer, "@", start);
        assert_eq!(composer.menu(), None);
        written(&mut composer, "R", start);
        assert_eq!(composer.menu(), None);
        let composer = written_over_paths("@src\\app\\@", start);
        assert_eq!(composer.menu(), None);
    }

    #[test]
    fn a_word_typed_in_one_write_after_a_space_lists_without_an_at_sign() {
        // A static reading of the comparator's word rule, not measured: with the list open, a
        // space and a word typed in one write list the paths for the word, and the chosen path
        // replaces the word with no '@'. A space typed alone closes the list.
        let start = Instant::now();
        let mut composer = written_over_paths("@src", start);
        written(&mut composer, " READ", start);
        assert_eq!(composer.menu(), readme());
        press(&mut composer, Key::Down, start);
        press(&mut composer, Key::Enter, start);
        assert_eq!(composer.draft().text(), "@src README.md ");
        let mut composer = written_over_paths("@src", start);
        written(&mut composer, " ", start);
        assert_eq!(composer.menu(), None);
    }

    /// Feeds `text` through the key parser, as the console sends it.
    fn feed(composer: &mut Composer, text: &str, at: Instant) -> Vec<Effect> {
        let inputs = super::super::keys::Parser::default().push(text);
        inputs
            .into_iter()
            .flat_map(|input| composer.handle(input, at, WIDTH, ROWS))
            .collect()
    }

    #[test]
    #[cfg(windows)]
    fn the_editor_is_named_by_the_table_or_its_base_name() {
        // fixtures/terminal/editor-name-hint-120x40.json.
        let name = |visual: Option<&str>, editor: Option<&str>| {
            named_editor(visual.map(Into::into), editor.map(Into::into))
        };
        assert_eq!(name(None, None), "Notepad");
        assert_eq!(name(Some("code"), None), "VS Code");
        assert_eq!(name(None, Some("vim")), "Vim");
        assert_eq!(name(Some("nano"), Some("vim")), "nano");
        assert_eq!(
            name(
                Some(r#""C:\Program Files\Microsoft VS Code\bin\code.cmd" --wait"#),
                None
            ),
            "Program"
        );
        assert_eq!(name(None, Some(r"C:\Tools\Helix\hx.exe")), "Hx.exe");
        assert_eq!(name(Some(""), Some("emacs")), "Emacs");
        assert_eq!(name(Some("  Code  "), None), "VS Code");
        assert_eq!(name(Some(r"C:\bin\subl.exe -w"), None), "Subl.exe");
        assert_eq!(name(Some(r"C:\Tools\HX.EXE"), None), "Hx.exe");
        assert_eq!(name(Some(r"C:\bin\Subl"), None), "Sublime Text");
    }

    #[test]
    fn an_ide_command_is_named_from_the_ide_table_first() {
        // fixtures/terminal/editor-ide-name-hint-120x40.json: the whole command, exactly.
        let name = |visual: Option<&str>, editor: Option<&str>| {
            named_editor(visual.map(Into::into), editor.map(Into::into))
        };
        assert_eq!(name(Some("vscode"), None), "VS Code");
        assert_eq!(name(None, Some("intellij")), "IntelliJ IDEA");
        assert_eq!(name(Some("androidstudio"), None), "Android Studio");
        assert_eq!(name(None, Some("goland")), "GoLand");
        assert_eq!(name(Some("cursor"), None), "Cursor");
        // In other letter case, or with arguments, it is not found there.
        assert_eq!(name(Some("IntelliJ"), None), "Intellij");
        assert_eq!(name(Some("pycharm --wait"), None), "Pycharm");
    }

    #[test]
    fn visual_and_editor_are_trimmed_and_a_blank_one_is_unset() {
        // The comparator trims VISUAL and EDITOR when it reads them, and a blank value is unset
        // (fixtures/terminal/editor-name-trim-and-ide-keys-120x40.json).
        let name = |visual: Option<&str>, editor: Option<&str>| {
            named_editor(visual.map(Into::into), editor.map(Into::into))
        };
        assert_eq!(name(Some("vscode "), None), "VS Code");
        assert_eq!(name(Some(" intellij"), None), "IntelliJ IDEA");
        assert_eq!(name(Some("   "), Some("intellij")), "IntelliJ IDEA");
        assert_eq!(name(None, Some("androidstudio  ")), "Android Studio");
        assert_eq!(name(Some("\t\r\n"), Some(" ")), "Notepad");
        assert_eq!(name(Some(" pycharm --wait "), None), "Pycharm");
        // JavaScript's trim: U+FEFF goes and U+0085 stays.
        assert_eq!(name(Some("\u{feff}vscode\u{3000}"), None), "VS Code");
        assert_eq!(name(Some("vscode\u{85}"), None), "Vscode\u{85}");
        assert_eq!(name(Some("code\u{85}"), None), "Code\u{85}");
    }

    /// The hint row of a two-line draft at 120x40 whose notice is `notice`, as the fullscreen
    /// frame draws it: its text without the blank cells around it, and its first and last drawn
    /// cells.
    fn hint_row(notice: &str) -> (String, usize, usize) {
        use super::super::view::{DraftView, Frame};
        use ratatui::buffer::Buffer;
        use ratatui::layout::Rect;
        use ratatui::widgets::Widget;
        let area = Rect::new(0, 0, 120, 40);
        let mut buffer = Buffer::empty(area);
        let mut text = Draft::default();
        text.insert("a\n");
        let frame = Frame {
            workspace: "w",
            draft: DraftView::new(&text, 120),
            notice: Some(notice.into()),
            ..Default::default()
        };
        (&frame).render(area, &mut buffer);
        let row: String = (0..120u16).map(|x| buffer[(x, 34)].symbol()).collect();
        let drawn: Vec<usize> = (0..120u16)
            .filter(|x| buffer[(*x, 34)].symbol() != " ")
            .map(usize::from)
            .collect();
        (row.trim().to_owned(), drawn[0], drawn[drawn.len() - 1])
    }

    #[test]
    fn every_case_of_the_trim_and_ide_key_fixture() {
        // fixtures/terminal/editor-name-trim-and-ide-keys-120x40.json: each case's variables give
        // its hint, laid out to end at its cells. U+0085 is not trimmed, takes no cell and is not
        // drawn; a VISUAL of U+0085 alone hides EDITOR.
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/terminal/editor-name-trim-and-ide-keys-120x40.json"
        ))
        .unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        let keys = fixture["ideKeys"].as_array().unwrap();
        assert_eq!((cases.len(), keys.len()), (10, 15));
        for case in cases.iter().chain(keys) {
            let variable = |name: &str| {
                case["env"]
                    .get(name)
                    .and_then(|v| v.as_str())
                    .map(String::from)
            };
            let context = format!("{}", case["env"]);
            let name = named_editor(variable("VISUAL"), variable("EDITOR"));
            let (shown, first, last) = hint_row(&format!("ctrl+g to edit in {name}"));
            assert_eq!(shown, case["hint"].as_str().unwrap(), "{context}");
            let cells = case["cells"].as_array().unwrap();
            let cells = (
                cells[0].as_u64().unwrap() as usize,
                cells[1].as_u64().unwrap() as usize,
            );
            assert_eq!((first, last), cells, "{context}");
        }
    }

    #[test]
    fn meta_tab_and_capitals_change_nothing() {
        // fixtures/terminal/esc-key-pairs-more-keys-120x40.json, withinHold.
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "hello world", start);
        for pair in [
            "\x1b\t", "\x1bB", "\x1bD", "\x1bF", "\x1bP", "\x1b5", "\x1bt",
        ] {
            assert!(feed(&mut composer, pair, start).is_empty(), "{pair:?}");
            assert_eq!(composer.draft().text(), "hello world", "{pair:?}");
            assert_eq!(composer.draft().cursor(), 11, "{pair:?}");
            assert_eq!(composer.notice(), None, "{pair:?}");
        }
    }

    #[test]
    fn meta_d_and_meta_backspace_in_the_middle_of_a_draft() {
        // fixtures/terminal/esc-key-pairs-more-keys-120x40.json, kp-mid.
        let start = Instant::now();
        let cases = [
            (9, "\x1bd", "hello bra new world", 9),
            (9, "\x1b\x7f", "hello ve new world", 6),
            (6, "\x1bd", "hello  new world", 6),
            (6, "\x1b\x7f", "brave new world", 0),
            (11, "\x1bd", "hello brave world", 11),
            (11, "\x1b\x7f", "hello  new world", 6),
        ];
        for (rights, pair, text, cursor) in cases {
            let mut composer = fresh();
            typed(&mut composer, "hello brave new world", start);
            press(&mut composer, Key::Home, start);
            for _ in 0..rights {
                press(&mut composer, Key::Right, start);
            }
            feed(&mut composer, pair, start);
            assert_eq!(composer.draft().text(), text, "{rights} {pair:?}");
            assert_eq!(composer.draft().cursor(), cursor, "{rights} {pair:?}");
            assert_eq!(composer.notice(), None, "{rights} {pair:?}");
        }
    }

    #[test]
    fn esc_on_a_draft_typed_after_an_armed_exit_runs_beside_it() {
        // fixtures/terminal/esc-after-armed-exit-120x40.json.
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        for (arm, hint) in [
            (Key::CtrlD, "  Press Ctrl-D again to exit"),
            (Key::CtrlC, "  Press Ctrl-C again to exit"),
        ] {
            let armed = || {
                let mut composer = fresh();
                press(&mut composer, arm, start);
                typed(&mut composer, "abc", at(110));
                assert_eq!(composer.footer(), Some(hint));
                composer
            };
            // esc2: the hint beside the exit hint, then the clear into history.
            let mut composer = armed();
            assert!(press(&mut composer, Key::Esc, at(250)).is_empty());
            assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
            assert_eq!(composer.footer(), Some(hint));
            assert_eq!(composer.draft().text(), "abc");
            let effects = press(&mut composer, Key::Esc, at(500));
            assert_eq!(effects, [Effect::History("abc".into())]);
            assert_eq!(composer.notice(), None);
            assert_eq!(composer.footer(), Some(hint));
            // again: Ctrl+D with the draft deletes nothing; Ctrl+C exits.
            for esc in [true, false] {
                let mut composer = armed();
                if esc {
                    press(&mut composer, Key::Esc, at(250));
                }
                let effects = press(&mut composer, arm, at(500));
                match arm {
                    Key::CtrlC => assert_eq!(effects, [Effect::Exit]),
                    _ => {
                        assert!(effects.is_empty());
                        assert_eq!(composer.draft().text(), "abc");
                    }
                }
            }
            // none: each window ends on its own, the exit hint first.
            let mut composer = armed();
            press(&mut composer, Key::Esc, at(250));
            composer.expire(at(810));
            assert_eq!(composer.footer(), None);
            assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
            composer.expire(at(1060));
            assert_eq!(composer.notice(), None);
            assert_eq!(composer.draft().text(), "abc");
        }
    }

    /// The pastes P, Q and R of second-paste-expand-120x40.json: `count` lines '{prefix} one'
    /// on, with CR breaks.
    fn pasted(prefix: &str, count: usize) -> String {
        let lines: Vec<String> = ["one", "two", "three", "four", "five"][..count]
            .iter()
            .map(|n| format!("{prefix} {n}"))
            .collect();
        lines.join("\r")
    }

    #[test]
    fn a_repeated_paste_expands_the_last_placeholder_in_place() {
        // fixtures/terminal/second-paste-expand-120x40.json, ph2-same.
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let (p, q, r) = (pasted("pasted", 5), pasted("other", 5), pasted("third", 4));
        let mut composer = fresh();
        let paste = |composer: &mut Composer, text: &str, ms| {
            composer.handle(Input::Paste(text.into()), at(ms), WIDTH, ROWS);
        };
        typed(&mut composer, "ab ", start);
        paste(&mut composer, &p, 0);
        assert_eq!(composer.draft().text(), "ab [Pasted text #1 +4 lines]");
        assert_eq!(composer.footer(), Some("  paste again to expand"));
        paste(&mut composer, &p, 700);
        let expanded_p = "ab pasted one\npasted two\npasted three\npasted four\npasted five";
        assert_eq!(composer.draft().text(), expanded_p);
        assert_eq!(composer.draft().cursor(), expanded_p.chars().count());
        assert_eq!(composer.footer(), None);
        paste(&mut composer, &q, 1700);
        assert_eq!(
            composer.draft().text(),
            format!("{expanded_p}[Pasted text #2 +4 lines]")
        );
        assert_eq!(composer.footer(), Some("  paste again to expand"));
        paste(&mut composer, &q, 2200);
        let expanded_q =
            format!("{expanded_p}other one\nother two\nother three\nother four\nother five");
        assert_eq!(composer.draft().text(), expanded_q);
        paste(&mut composer, &r, 2700);
        assert_eq!(
            composer.draft().text(),
            format!("{expanded_q}[Pasted text #3 +3 lines]")
        );
        // The hint ends on its own after 8 s; the placeholder stays.
        composer.expire(at(11_800));
        assert_eq!(composer.footer(), None);
        assert!(composer
            .draft()
            .text()
            .ends_with("[Pasted text #3 +3 lines]"));
        let effects = press(&mut composer, Key::Enter, at(11_900));
        let [Effect::History(history), Effect::Submit(prompt)] = &effects[..] else {
            panic!("{effects:?}")
        };
        let third = "third one\nthird two\nthird three\nthird four";
        assert_eq!(history.pastes().collect::<Vec<_>>(), [(3, third)]);
        assert_eq!(prompt.echo(), format!("{expanded_q}\n{third}"));
        let sent = prompt.request();
        let id = &sent.split_once("<pasted_content id=\"").unwrap().1[..4];
        assert_eq!(sent, format!("{expanded_q}\n\n<pasted_content id=\"{id}\">\n{third}\n</pasted_content id=\"{id}\">\n"));
    }

    #[test]
    fn a_repeat_expands_only_the_last_placeholder_while_it_is_the_highest() {
        // fixtures/terminal/second-paste-expand-120x40.json, ph2-diff and ph2-late.
        let start = Instant::now();
        let (p, q) = (pasted("pasted", 5), pasted("other", 5));
        let paste = |composer: &mut Composer, text: &str, at: Instant| {
            composer.handle(Input::Paste(text.into()), at, WIDTH, ROWS);
        };
        let mut composer = fresh();
        typed(&mut composer, "ab ", start);
        paste(&mut composer, &p, start);
        paste(&mut composer, &q, start);
        // P equals #1's text, but the last placeholder pasted is #2.
        paste(&mut composer, &p, start);
        assert_eq!(
            composer.draft().text(),
            "ab [Pasted text #1 +4 lines][Pasted text #2 +4 lines][Pasted text #3 +4 lines]"
        );
        paste(&mut composer, &p, start);
        let expanded = "ab [Pasted text #1 +4 lines][Pasted text #2 +4 lines]pasted one\n\
                        pasted two\npasted three\npasted four\npasted five";
        assert_eq!(composer.draft().text(), expanded);
        assert_eq!(composer.footer(), None);
        // Q equals #2's text, but the last placeholder pasted, #3, is gone.
        paste(&mut composer, &q, start);
        assert_eq!(
            composer.draft().text(),
            format!("{expanded}[Pasted text #4 +4 lines]")
        );

        // ph2-late: the repeat expands after the hint has ended, in place, not at the cursor.
        let mut composer = fresh();
        typed(&mut composer, "ab ", start);
        paste(&mut composer, &p, start);
        let late = start + Duration::from_secs(9);
        composer.expire(late);
        assert_eq!(composer.footer(), None);
        paste(&mut composer, &p, late);
        let expanded = "ab pasted one\npasted two\npasted three\npasted four\npasted five";
        assert_eq!(composer.draft().text(), expanded);
        typed(&mut composer, " x", late);
        paste(&mut composer, &q, late);
        typed(&mut composer, " y", late);
        assert_eq!(composer.footer(), Some("  paste again to expand"));
        paste(&mut composer, &q, late);
        let expanded =
            format!("{expanded} xother one\nother two\nother three\nother four\nother five");
        assert_eq!(composer.draft().text(), format!("{expanded} y"));
        assert_eq!(composer.draft().cursor(), expanded.chars().count());
        assert_eq!(composer.footer(), None);
    }

    #[test]
    fn meta_keys_delete_words_and_insert_a_newline() {
        // fixtures/terminal/esc-key-pairs-120x40.json, one key.
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "hello world", start);
        feed(&mut composer, "\x1b\x7f", start);
        assert_eq!(composer.draft().text(), "hello ");
        assert_eq!(composer.draft().cursor(), 6);
        typed(&mut composer, "world", start);
        for meta in ["\x1bf", "\x1bd"] {
            feed(&mut composer, meta, start);
            assert_eq!(composer.draft().text(), "hello world");
            assert_eq!(composer.notice(), None);
        }
        feed(&mut composer, "\x1bb", start);
        feed(&mut composer, "\x1bd", start);
        assert_eq!(composer.draft().text(), "hello ");
        typed(&mut composer, "world", start);
        assert!(feed(&mut composer, "\x1b\r", start).is_empty());
        assert_eq!(composer.draft().text(), "hello world\n");
        // The editor's name follows this process's VISUAL and EDITOR; the names themselves are
        // the_editor_is_named_by_the_table_or_its_base_name's.
        assert_eq!(
            composer.notice(),
            Some(format!("ctrl+g to edit in {}", editor_name()))
        );
    }

    #[test]
    fn an_esc_on_a_new_draft_in_the_esc_window_clears_it_after_ctrl_c() {
        // fixtures/terminal/esc-window-ctrlc-120x40.json, escwin-new.
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut composer = fresh();
        typed(&mut composer, "draft one", start);
        press(&mut composer, Key::Esc, start);
        press(&mut composer, Key::CtrlC, at(214));
        typed(&mut composer, "two", at(351));
        assert_eq!(composer.notice().as_deref(), Some("esc again to clear"));
        let effects = press(&mut composer, Key::Esc, at(460));
        assert_eq!(effects, [Effect::History("two".into())]);
        assert!(composer.draft().is_empty());
        assert_eq!(composer.notice(), None);
        assert_eq!(composer.footer(), Some("  Press Ctrl-C again to exit"));
        // A third Esc on the empty draft draws nothing.
        composer.expire(at(1566));
        assert!(press(&mut composer, Key::Esc, at(1566)).is_empty());
        assert_eq!(composer.notice(), None);
    }

    #[test]
    fn up_on_the_first_row_recalls_the_history_and_down_restores_the_draft() {
        // fixtures/terminal/composer-keys-queued-120x40.json, keys-first-row.
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "earlier entry", start);
        press(&mut composer, Key::Esc, start);
        press(&mut composer, Key::Esc, start);
        typed(&mut composer, "line one", start);
        press(&mut composer, Key::Newline, start);
        typed(&mut composer, "line two", start);
        press(&mut composer, Key::Up, start);
        assert_eq!(composer.draft().cursor(), 8);
        press(&mut composer, Key::Up, start);
        assert_eq!(composer.draft().text(), "earlier entry");
        assert_eq!(composer.draft().cursor(), 13);
        press(&mut composer, Key::Up, start);
        assert_eq!(composer.draft().text(), "earlier entry");
        press(&mut composer, Key::Down, start);
        assert_eq!(composer.draft().text(), "line one\nline two");
        assert_eq!(composer.draft().cursor(), 0);
        press(&mut composer, Key::Down, start);
        press(&mut composer, Key::Down, start);
        assert_eq!(composer.draft().cursor(), 9);
        press(&mut composer, Key::CtrlHome, start);
        press(&mut composer, Key::CtrlEnd, start);
        assert_eq!(composer.draft().cursor(), 9);
    }

    fn argument_fixture() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/discovery/argument-rows-and-hidden-commands-120x40.json"
        ))
        .unwrap()
    }

    fn recorded_steps(fixture: &serde_json::Value, labels: &[&str]) -> Vec<serde_json::Value> {
        let launch = fixture["launches"]
            .as_array()
            .unwrap()
            .iter()
            .find(|launch| launch["name"].as_str() == Some("launch 2: argument rows after Tab"))
            .unwrap();
        let steps = launch["steps"].as_array().unwrap();
        labels
            .iter()
            .map(|label| {
                steps
                    .iter()
                    .find(|step| step["label"].as_str() == Some(*label))
                    .unwrap_or_else(|| panic!("no step {label}"))
                    .clone()
            })
            .collect()
    }

    /// Rows 31 to 35 of the fullscreen frame the view draws at 120x40.
    fn menu_window(composer: &Composer) -> Vec<String> {
        use super::super::view::{DraftView, Frame};
        use ratatui::buffer::Buffer;
        use ratatui::layout::Rect;
        use ratatui::widgets::Widget;
        let area = Rect::new(0, 0, 120, 40);
        let mut buffer = Buffer::empty(area);
        let frame = Frame {
            workspace: "w",
            draft: DraftView::new(composer.draft(), 120)
                .with_hint(composer.hint())
                .with_history(composer.history_label()),
            menu: composer.menu(),
            notice: composer.notice(),
            footer: composer.footer().map(str::to_owned),
            ..Default::default()
        };
        (&frame).render(area, &mut buffer);
        (31..=35u16)
            .map(|y| {
                (0..120u16)
                    .map(|x| buffer[(x, y)].symbol().to_owned())
                    .collect::<String>()
                    .trim_end_matches(' ')
                    .to_owned()
            })
            .collect()
    }

    /// The draft's typed cells from a recording, before the bracketed hint it draws after them.
    fn recorded_draft(step: &serde_json::Value) -> String {
        let column = step["drawnCursor"]["column"].as_u64().unwrap() as usize;
        step["draft"]
            .as_str()
            .unwrap()
            .chars()
            // The recording has a bracketed hint after `/effort `; Ryuzi draws none there, by
            // decision.
            .take(column - 2)
            .collect()
    }

    fn replay_recording(steps: &[serde_json::Value]) {
        replay_recording_for(steps, &[]);
    }

    fn replay_recording_for(steps: &[serde_json::Value], effort_levels: &[&str]) {
        let start = Instant::now();
        let mut composer = fresh();
        composer.set_effort_levels(effort_levels.iter().map(|level| (*level).into()).collect());
        let mut rows = vec![String::new(); 5];
        for step in steps {
            let label = step["label"].as_str().unwrap();
            let input = &step["input"];
            if let Some(text) = input["text"].as_str() {
                written(&mut composer, text, start);
            }
            for key in input["keys"].as_array().into_iter().flatten() {
                let key = match key.as_str().unwrap() {
                    "Tab" => Key::Tab,
                    "Down" => Key::Down,
                    "Up" => Key::Up,
                    other => panic!("unexpected key {other} in {label}"),
                };
                press(&mut composer, key, start);
            }
            if let Some(changed) = step["rowsChanged"].as_object() {
                for (row, text) in changed {
                    if let Ok(row) = row.parse::<usize>() {
                        if (31..=35).contains(&row) {
                            rows[row - 31] = text.as_str().unwrap().to_owned();
                        }
                    }
                }
            }
            assert_eq!(
                composer.draft().text(),
                recorded_draft(step),
                "{label}: draft"
            );
            if let Some(cursor) = step.get("drawnCursor").filter(|cursor| !cursor.is_null()) {
                let row = cursor["row"].as_u64().unwrap() as usize;
                let column = cursor["column"].as_u64().unwrap() as usize;
                let drawn = super::super::view::DraftView::new(composer.draft(), 120);
                assert_eq!(
                    (37 + drawn.cursor.0, drawn.cursor.1),
                    (row, column),
                    "{label}: cursor"
                );
            }
            if label == "aeff1" {
                // aeff1 has no frame to compare: the recording's command menu for '/eff' holds
                // bundled skills Ryuzi does not ship and its own description column, so only
                // draft and selection are compared.
                assert_eq!(
                    selected(&composer).as_deref(),
                    step["selected"].as_str(),
                    "{label}: selected"
                );
            } else {
                assert_eq!(menu_window(&composer), rows, "{label}: rows");
            }
        }
    }

    #[test]
    fn effort_argument_rows_replay_the_recording() {
        // fixtures/discovery/argument-rows-and-hidden-commands-120x40.json, steps 36 to 41.
        let fixture = argument_fixture();
        replay_recording_for(
            &recorded_steps(
                &fixture,
                &["aeff1", "aeff2", "aeff3", "aeff4", "aeff5", "aeff6"],
            ),
            &["low", "medium", "high", "xhigh"],
        );
    }

    #[test]
    fn color_argument_rows_narrow_to_the_typed_prefix() {
        // fixtures/discovery/argument-rows-and-hidden-commands-120x40.json, steps 76 and 77.
        let fixture = argument_fixture();
        replay_recording(&recorded_steps(&fixture, &["cq1", "cq2"]));
    }

    #[test]
    fn a_partial_color_argument_ignores_tab() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "/color p", start);
        assert!(press(&mut composer, Key::Tab, start).is_empty());
        assert_eq!(composer.draft().text(), "/color p");
        assert_eq!(selected(&composer), None);
        assert_eq!(
            composer.menu(),
            Some(Menu::Choices {
                choices: vec!["purple".into(), "pink".into()],
                selected: None,
            })
        );
    }

    #[test]
    fn a_partial_color_argument_keeps_history_navigation() {
        let start = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "hello", start);
        press(&mut composer, Key::Enter, start);
        assert_eq!(composer.draft().text(), "");
        typed(&mut composer, "/color p", start);
        assert_eq!(composer.draft().text(), "/color p");
        assert_eq!(
            menu_window(&composer),
            ["", "", "", "    purple", "    pink"].map(String::from)
        );
        press(&mut composer, Key::Up, start);
        assert_eq!(composer.draft().text(), "hello");
        assert_eq!(composer.menu(), None);
        press(&mut composer, Key::Down, start);
        assert_eq!(composer.draft().text(), "/color p");
    }

    #[test]
    fn effort_level_changes_leave_other_lists_untouched() {
        let start = Instant::now();
        let paths = Listed(vec!["README.md"]);
        let catalog = Catalog::new(Vec::new(), Vec::new(), false);
        let mut composer = Composer::new(catalog, Some(Box::new(paths)));
        composer.restore("@", None);
        assert_eq!(composer.draft().text(), "@");
        assert_eq!(composer.menu(), None);
        let before = format!("{:?}", composer.list);
        composer.set_effort_levels(vec!["low".into(), "high".into()]);
        assert_eq!(format!("{:?}", composer.list), before);
        assert_eq!(composer.menu(), None);
        // The general refresh this draft would have had from a level change gives a mention list.
        composer.refresh(false, start);
        assert!(matches!(composer.menu(), Some(Menu::Mentions { .. })));
    }

    #[test]
    fn paste_normalizes_tabs_ansi_and_controls() {
        let start = Instant::now();
        let mut composer = fresh();
        composer.handle(
            Input::Paste("a\tb\x1b[31mc\x1bd\x07e\x03f\0g\r\nh\ri".into()),
            start,
            WIDTH,
            ROWS,
        );
        assert_eq!(composer.draft().text(), "a    bcdefg\nh\ni");
    }

    #[test]
    fn the_prefill_notice_counts_the_characters_past_a_thousand() {
        // fixtures/terminal/prefill-at-launch-120x40.json, pf-short and pf-long; the comparator
        // compares the length with 1000 and groups the count by thousands.
        let short = "⚠ Pre-filled prompt · review before pressing Enter";
        let long = |count: &str| {
            format!(
                "⚠ Pre-filled prompt ({count} chars) · scroll to review it all before pressing Enter"
            )
        };
        assert_eq!(hints_paste::prefilled("hello"), short);
        assert_eq!(hints_paste::prefilled(&"x".repeat(1000)), short);
        assert_eq!(hints_paste::prefilled(&"x".repeat(1001)), long("1,001"));
        let words: Vec<String> = (0..240).map(|n| format!("w{n:03}")).collect();
        assert_eq!(hints_paste::prefilled(&words.join(" ")), long("1,199"));
        assert_eq!(hints_paste::prefilled(&"x".repeat(12345)), long("12,345"));
    }

    #[test]
    fn a_prefilled_draft_keeps_its_notice_until_it_is_empty() {
        // fixtures/terminal/prefill-at-launch-120x40.json, pf-type and pf-erase.
        let start = Instant::now();
        let mut composer = fresh();
        composer.prefill("hello", start);
        assert_eq!(composer.draft().text(), "hello");
        assert_eq!(composer.draft().cursor(), 5);
        let notice = Some("⚠ Pre-filled prompt · review before pressing Enter");
        assert_eq!(composer.prefill_notice(), notice);
        assert_eq!(composer.notice(), None);
        typed(&mut composer, " x", start);
        press(&mut composer, Key::Left, start);
        assert_eq!(composer.draft().cursor(), 6);
        assert_eq!(composer.prefill_notice(), notice);
        press(&mut composer, Key::End, start);
        for _ in 0..7 {
            press(&mut composer, Key::Backspace, start);
        }
        assert!(composer.draft().is_empty());
        assert_eq!(composer.prefill_notice(), None);
        typed(&mut composer, "y", start);
        assert_eq!(composer.prefill_notice(), None);
    }

    #[test]
    fn a_prefilled_draft_is_cleared_with_its_notice_by_ctrl_c() {
        // pf-short, clear.
        let start = Instant::now();
        let mut composer = fresh();
        composer.prefill("hello", start);
        press(&mut composer, Key::CtrlC, start);
        assert!(composer.draft().is_empty());
        assert_eq!(composer.prefill_notice(), None);
    }

    #[test]
    fn a_prefilled_second_line_shows_the_editor_hint() {
        // pf-two-lines: the hint at start, the effort notice back after it.
        let start = Instant::now();
        let mut composer = fresh();
        composer.prefill("first line\nsecond line", start);
        assert_eq!(composer.draft().text(), "first line\nsecond line");
        assert_eq!(composer.draft().cursor(), 22);
        assert_eq!(
            composer.notice(),
            Some(format!("ctrl+g to edit in {}", editor_name()))
        );
        composer.expire(start + EDITOR_HINT);
        assert_eq!(composer.notice(), None);
        assert!(composer.prefill_notice().is_some());
    }

    /// Sends `lines` joined by Ctrl+J, so that they are kept in the history.
    fn sent(composer: &mut Composer, lines: &[&str], at: Instant) {
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                press(composer, Key::Newline, at);
            }
            typed(composer, line, at);
        }
        press(composer, Key::Enter, at);
    }

    /// The history of multiline-history-keys-120x40.json and its three-line draft, with the
    /// cursor at the end of the middle line.
    fn seeded_with_a_middle_cursor(at: Instant) -> Composer {
        let mut composer = fresh();
        sent(&mut composer, &["alpha one"], at);
        sent(&mut composer, &["bravo top", "bravo bottom row"], at);
        sent(&mut composer, &["charlie three"], at);
        for (index, line) in ["first", "the middle line", "third row"].iter().enumerate() {
            if index > 0 {
                press(&mut composer, Key::Newline, at);
            }
            typed(&mut composer, line, at);
        }
        for _ in 0.."third row".len() + 1 {
            press(&mut composer, Key::Left, at);
        }
        assert_eq!(composer.draft().cursor(), 21);
        composer
    }

    /// multiline-history-keys-120x40.json, ctrl-up and arrow-up: Ctrl+P and Up move up before
    /// the top row and recall there; a two-line entry is walked row by row; Ctrl+N and Down
    /// bring back the newer entries with the cursor at their start, then the kept draft.
    #[test]
    fn ctrl_p_and_ctrl_n_move_in_the_draft_before_they_recall_as_up_and_down_do() {
        const DRAFT: &str = "first
the middle line
third row";
        const BRAVO: &str = "bravo top
bravo bottom row";
        let now = Instant::now();
        for (up, down) in [(Key::CtrlP, Key::CtrlN), (Key::Up, Key::Down)] {
            let mut composer = seeded_with_a_middle_cursor(now);
            let mut walk = |key: Key, text: &str, cursor: usize| {
                let effects = press(&mut composer, key, now);
                assert!(effects.is_empty(), "{key:?}: {effects:?}");
                let draft = composer.draft();
                assert_eq!(
                    (draft.text().as_str(), draft.cursor()),
                    (text, cursor),
                    "{key:?}"
                );
            };
            walk(up, DRAFT, 5);
            walk(up, "charlie three", 13);
            walk(up, BRAVO, 26);
            walk(up, BRAVO, 9);
            walk(up, "alpha one", 9);
            walk(up, "alpha one", 9);
            walk(down, BRAVO, 0);
            walk(down, BRAVO, 10);
            walk(down, "charlie three", 0);
            walk(down, DRAFT, 0);
            walk(down, DRAFT, 6);
            walk(down, DRAFT, 22);
            walk(down, DRAFT, 22);
        }
    }

    /// multiline-history-keys-120x40.json, ctrl-down and ctrl-wrap: a vertical move right after
    /// one that landed keeps the column the first started from; any other key in between, also a
    /// Ctrl+N on the last row that recalls nothing, drops it.
    #[test]
    fn a_vertical_move_keeps_the_column_of_the_one_before_it() {
        let now = Instant::now();
        for (up, down) in [(Key::Up, Key::Down), (Key::CtrlP, Key::CtrlN)] {
            let mut composer = seeded_with_a_middle_cursor(now);
            press(&mut composer, down, now);
            assert_eq!(composer.draft().cursor(), 31, "{down:?}");
            press(&mut composer, up, now);
            assert_eq!(composer.draft().cursor(), 21, "{up:?} after {down:?}");
            press(&mut composer, down, now);
            press(&mut composer, down, now);
            assert_eq!(composer.draft().cursor(), 31, "{down:?} on the last row");
            press(&mut composer, up, now);
            assert_eq!(composer.draft().cursor(), 15, "{up:?} after the edge");
        }
    }

    /// The draft and the rule's label after the step `after` of the case `name` of
    /// fixtures/background/draft-interrupt-120x40.json.
    fn after_clearing(name: &str, after: &str) -> (String, Option<String>) {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../tests/fixtures/background/draft-interrupt-120x40.json"
        ))
        .unwrap();
        let mut cases = fixture["cases"].as_array().unwrap().iter();
        let case = cases.find(|case| case["name"] == name).unwrap();
        let mut rows = &serde_json::Value::Null;
        for step in case["steps"].as_array().unwrap() {
            if step["sameRows"] != true {
                rows = &step["rows"];
            }
            if step["after"] == after {
                break;
            }
        }
        let rule = rows["36"].as_str().unwrap();
        let label = rule.strip_prefix("─── ").map(|rule| {
            let end = rule.find(" ─").unwrap();
            rule[..end].to_owned()
        });
        let draft = rows["37"].as_str().unwrap();
        let draft = draft.replace('\u{a0}', " ");
        (draft.trim_start_matches(['❯', '!', ' ']).to_owned(), label)
    }

    /// draft-interrupt-120x40.json, idle-one-up, idle-one-upedit, idle-one-uptwice,
    /// idle-one-upsent and idle-bang-up: Up on the empty draft brings back what Ctrl+C cleared,
    /// before the history, until another clearing or a sent prompt puts it there.
    #[test]
    fn up_brings_a_cleared_draft_back() {
        let run = |name: &str, sent: Option<&str>, first: &str, presses: &[(&str, Key)]| {
            let now = Instant::now();
            let mut at = now;
            let mut composer = fresh();
            if let Some(sent) = sent {
                typed(&mut composer, sent, at);
                press(&mut composer, Key::Enter, at);
            }
            typed(&mut composer, first, at);
            for (after, key) in presses {
                at += Duration::from_secs(2);
                composer.idle_until(at);
                match *after {
                    "again" => typed(&mut composer, first, at),
                    "second" => typed(&mut composer, "draft two", at),
                    "other" => typed(&mut composer, "Other.", at),
                    // The history file has the sent lines alone, in the recorded ones too.
                    _ => {
                        let line = composer.draft().clone();
                        let effects = press(&mut composer, *key, at);
                        let kept = effects.iter().filter(|it| matches!(it, Effect::History(_)));
                        let sent = (*key == Key::Enter).then_some(Effect::History(line));
                        assert!(kept.eq(&sent), "{name} {after}: {effects:?}");
                    }
                }
                let shown = (composer.draft().text(), composer.history_label());
                assert_eq!(shown, after_clearing(name, after), "{name} {after}");
                let end = composer.draft().text().chars().count();
                if after.starts_with("up") {
                    assert_eq!(composer.draft().cursor(), end, "{name} {after}");
                }
            }
        };
        let (c, up) = (Key::CtrlC, Key::Up);
        let sent = Some("Run it.");
        run(
            "idle-one-up",
            sent,
            "draft one",
            &[("press-1", c), ("up", up)],
        );
        run(
            "idle-bang-up",
            sent,
            "!echo hi",
            &[("press-1", c), ("up", up)],
        );
        run(
            "idle-one-upedit",
            sent,
            "draft one",
            &[
                ("press-1", c),
                ("x", Key::Char('x')),
                ("delete", Key::Backspace),
                ("up-1", up),
                ("up-2", up),
                ("down-1", Key::Down),
                ("press-2", c),
                ("up-3", up),
            ],
        );
        run(
            "idle-one-uptwice",
            sent,
            "draft one",
            &[
                ("press-1", c),
                ("second", c),
                ("press-2", c),
                ("up-1", up),
                ("up-2", up),
                ("up-3", up),
                ("up-4", up),
            ],
        );
        run(
            "idle-one-upsent",
            sent,
            "draft one",
            &[
                ("press-1", c),
                ("other", c),
                ("send", Key::Enter),
                ("up-1", up),
                ("up-2", up),
                ("up-3", up),
            ],
        );
        run(
            "idle-one-same",
            sent,
            "draft one",
            &[
                ("press-1", c),
                ("again", c),
                ("send", Key::Enter),
                ("up-1", up),
                ("up-2", up),
            ],
        );
        run(
            "idle-one-ctrlp",
            sent,
            "draft one",
            &[("press-1", c), ("ctrl-p", Key::CtrlP)],
        );
    }

    /// draft-interrupt-120x40.json, idle-one-search: Ctrl+R has the sent lines alone, and so has
    /// Tab in shell mode (chunk-7efwbsvy.js, `tit`).
    #[test]
    fn the_search_and_a_shell_draft_have_no_cleared_draft() {
        let mut at = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "Run it.", at);
        press(&mut composer, Key::Enter, at);
        for text in ["draft one", "!echo hi", "draft two"] {
            typed(&mut composer, text, at);
            at += Duration::from_secs(2);
            press(&mut composer, Key::CtrlC, at);
        }
        composer.open_search();
        let (rows, _) = composer.search_rows(WIDTH, at).unwrap();
        let found = |text: &str| rows.iter().any(|row| row.contains(text));
        assert!(
            found("Run it.") && !found("draft") && !found("echo"),
            "{rows:#?}"
        );
        composer.search_cancel();
        typed(&mut composer, "!ec", at);
        assert_eq!(composer.shell_suggestion(), None);
    }

    /// draft-interrupt-120x40.json, idle-paste-up: pasted text comes back as its placeholder,
    /// whole. One that holds a secret comes back once, and no later Up, Ctrl+R or file has it.
    #[test]
    fn up_brings_cleared_pasted_text_back() {
        let secret = format!("key sk-ant-api03-{}\n", "A1b2C3d4".repeat(12)).repeat(12);
        for (text, recalled) in [("PASTED\n".repeat(12), true), (secret, false)] {
            let mut at = Instant::now();
            let mut composer = fresh();
            typed(&mut composer, "see ", at);
            composer.handle(Input::Paste(text), at, WIDTH, ROWS);
            let pasted = composer.draft().clone();
            assert_eq!(pasted.text().lines().count(), 1, "{}", pasted.text());
            assert!(press(&mut composer, Key::CtrlC, at).is_empty());
            press(&mut composer, Key::Up, at);
            assert_eq!(composer.draft(), &pasted);
            at += Duration::from_secs(2);
            assert!(press(&mut composer, Key::CtrlC, at).is_empty());
            typed(&mut composer, "Other.", at);
            press(&mut composer, Key::Enter, at);
            press(&mut composer, Key::Up, at);
            assert_eq!(composer.draft().text(), "Other.");
            press(&mut composer, Key::Up, at);
            assert_eq!(composer.draft() == &pasted, recalled);
        }
    }

    /// draft-interrupt-120x40.json, agent-vimnormal-late: `k` in Vim's normal mode brings it back.
    #[test]
    fn k_brings_a_cleared_draft_back_in_normal_mode() {
        let now = Instant::now();
        let mut composer = fresh();
        composer.set_vim(&serde_json::Map::new());
        typed(&mut composer, "draft one", now);
        press(&mut composer, Key::Esc, now);
        press(&mut composer, Key::CtrlC, now);
        assert!(composer.draft().is_empty());
        press(&mut composer, Key::Char('k'), now + Duration::from_secs(2));
        assert_eq!(composer.draft().text(), "draft one");
        assert_eq!(composer.vim_mode(), Some("NORMAL"));
    }

    /// draft-interrupt-120x40.json, agent-blank-up: a cleared draft of blanks does not come back.
    #[test]
    fn up_brings_no_cleared_blanks_back() {
        let now = Instant::now();
        let mut composer = fresh();
        typed(&mut composer, "Run it.", now);
        press(&mut composer, Key::Enter, now);
        typed(&mut composer, "   ", now);
        press(&mut composer, Key::CtrlC, now);
        press(&mut composer, Key::Up, now);
        assert_eq!(composer.draft().text(), "Run it.");
        assert_eq!(composer.history_label().as_deref(), Some("History 1/1"));
    }
}
