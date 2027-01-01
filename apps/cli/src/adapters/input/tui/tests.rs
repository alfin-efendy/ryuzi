//! The shell's conversation driven through its own input step and drawn on a Ratatui test
//! backend at 120x40, with two recording Providers and an in-memory credential store (seams S2
//! and S3).

use std::io;
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ratatui::Terminal;

use self::session_setup::{shell_actions, shell_permissions, shell_policy};
pub(super) use self::test_backend::TestBackend;
#[cfg(windows)]
use super::building::unsaved;
use super::building::{
    confirm_bypass, launched, requested_folders, save_rule, SettingsFiles, WorkspaceFiles,
};
use super::composer::{Paths, Resume};
use super::conversation::{Conversation, Pin, Save, SaveRule};
use super::dialogs::{ask_with, dialog_key, fix_prompt, history_fits, Dialog};
use super::menu::Menu;
use super::shell::{
    resume_hint, waiting_prompts, Drawing, Queue, Screen, Shell, WAIT_FOR_OPERATION,
};
use super::skills::Skills;
use super::tool_hooks::ToolHooks;
use super::view::Entries;
use super::*;
use crate::adapters::input::session::Opened;
use crate::adapters::output::credentials::tests::Scrambling;
use crate::adapters::output::credentials::{self, Memory, Protected};
use crate::adapters::output::journal::{Entrypoint, Writer};
use crate::adapters::output::profile::tests::Scratch;
use crate::adapters::output::recording::{Piece, Recording};
use crate::adapters::output::{agents, mcp, plugins, tools};
use crate::application::assembly::{resumed_mode, Opening as ModeOpening};
use crate::application::chat::{Credential, CredentialStore, Delta, Provider, Request};
use crate::application::client::ClientCapabilities;
use crate::application::retry::Retrying;
use crate::application::session::Recorder;
use crate::application::tools::ToolStep;
use crate::application::tools::{web_fetch, web_search, Actions, Effects};
use crate::application::workflow;
use crate::domain::action::{Content, ToolResult, ToolUse};
use crate::domain::journal::SavedMode;
use crate::domain::journal::{self, PlanFileId, Record, Reopened, NO_RESPONSE};
use crate::domain::mention;
use crate::domain::permission::{self, Mode, Places, Policy, Rule, Source};
use crate::domain::renderer::Renderer;
use crate::domain::session::{Login, Message};
use crate::domain::turn::{self, Answer, Connection, Limit, TurnError};
use crate::domain::workspace::{SettingsError, TrustRoot};
use crate::domain::worktree as worktree_rules;

mod account_switch;
mod argument_rows;
mod attached_files;
#[cfg(windows)]
mod authorization;
mod background_footer;
mod classic_entries;
mod combo_carry;
mod compact_detail;
#[path = "tests/connect.rs"]
mod connect_tests;
mod default_footer;
mod description_recordings;
mod dialog_clicks;
mod dialog_digits;
mod diff_sidebar;
mod effort_notice;
mod effort_panel;
mod enter_plan;
mod escape;
mod exit_kinds;
mod focus_calls;
mod help;
mod help_recordings;
mod highlighting;
mod hooks;
mod leaving;
mod lifecycle_hooks;
mod list_continuation;
mod mcp_move;
mod mcp_recordings;
mod mcp_task_check;
mod mention_recordings;
mod menu_recordings;
mod mermaid;
mod model_pages;
mod model_picker;
mod one_transcript;
mod option_clicks;
mod option_hover;
mod orchestration;
mod own_colours;
mod own_rows;
mod panel;
mod peer_messages;
mod permission_recordings;
mod permissions_answers;
mod pointer;
mod powerup;
mod project_mcp;
mod question_recordings;
mod question_while_typing;
mod reader_agents;
mod replayed_results;
mod replies;
mod reply_links;
mod scheduled;
mod session_recordings;
mod session_setup;
mod shell_hooks;
mod shortcuts;
mod skill_panel;
mod skill_tool;
mod slash_recordings;
mod status;
mod statusline_command;
mod subagent_recordings;
mod table_wraps;
mod test_backend;
mod thinking_count;
mod thinking_with_calls;
mod unfinished_reply;
mod vim_turn_keys;
mod window_activation;
mod workflow_rows;
#[cfg(windows)]
mod worktree;
mod yes_no;

const WIDTH: usize = 120;
const HEIGHT: usize = 40;
const ANTHROPIC_KEY: &str = "test-anthropic-key-p06";
const OPENAI_KEY: &str = "test-openai-key-p06";

const FIX_INTRO: &str = "A settings file could not be read, so this session started without the settings in it. Open the file, find what makes it invalid and correct that, keeping every setting it holds. Then say what you changed.\n\n";

/// Expand the recording's path fields before serializing the tool input. Other
/// strings, including shell commands and file contents, keep their backslashes.
fn recorded_input(input: &serde_json::Value, marker: &str, root: &str) -> serde_json::Value {
    let mut input = input.clone();
    for (key, value) in input.as_object_mut().unwrap() {
        if let serde_json::Value::String(text) = value {
            if matches!(key.as_str(), "file_path" | "path" | "notebook_path") {
                if let Some(rest) = text.strip_prefix(marker) {
                    *text = format!(
                        "{root}{}",
                        rest.replace('\\', std::path::MAIN_SEPARATOR_STR)
                    );
                }
            } else {
                *text = text.replace(marker, root);
            }
        }
    }
    input
}

fn malformed(path: &str, line: usize, column: usize) -> SettingsError {
    SettingsError {
        file: path.into(),
        line,
        column,
    }
}

#[test]
fn settings_fix_one_file() {
    let errors = [malformed("project settings.json", 2, 1)];
    assert_eq!(fix_prompt(&errors), format!("{FIX_INTRO}- Settings (project settings.json): Invalid or malformed JSON (line 2, column 1)"));
}

#[test]
fn settings_fix_two_files_in_dialog_order() {
    let errors = [malformed("z.json", 2, 1), malformed("a.json", 4, 15)];
    let rows = Dialog::Settings(&errors).rows(WIDTH, 0, false);
    assert_eq!(rows[4], "  z.json");
    assert_eq!(rows[5], "  └ Invalid or malformed JSON (line 2, column 1)");
    assert_eq!(rows[7], "  a.json");
    assert_eq!(rows[8], "  └ Invalid or malformed JSON (line 4, column 15)");
    assert_eq!(fix_prompt(&errors), format!("{FIX_INTRO}- Settings (z.json): Invalid or malformed JSON (line 2, column 1)\n- Settings (a.json): Invalid or malformed JSON (line 4, column 15)"));
}

#[test]
fn settings_fix_enter_submits_one_turn() {
    let error = malformed(&"x".repeat(136), 2, 1);
    let dialog = Dialog::Settings(std::slice::from_ref(&error));
    assert_eq!(dialog.rows(WIDTH, 0, false)[10], "  ❯ 1. Fix with Ryuzi");
    assert!(matches!(
        dialog_key(&dialog, Key::Enter, &mut 0, &mut terminal::scripted("")),
        Some(super::Answer::Approve(true))
    ));
    let provider = anthropic().replying(&["Mock reply."]).shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    chat.login("anthropic").unwrap();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat).0);
    let prompt = fix_prompt(&[error]);
    shell.composer.restore_prompt(&prompt);
    assert_eq!(
        shell.key(Key::Enter),
        [Effect::History(prompt.as_str().into())]
    );
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(provider.requests().len(), 1);
    assert_eq!(provider.requests()[0].messages, [user(&prompt)]);
    let rows = shell.screen();
    assert!(rows[6].starts_with("❯ A settings file"));
    assert_eq!(rows[9], format!("  - Settings ({}", "x".repeat(105)));
    assert_eq!(
        rows[10],
        format!(
            "  {}): Invalid or malformed JSON (line 2, column 1)",
            "x".repeat(31)
        )
    );
    assert_eq!(rows[12], "● Mock reply.");
    assert!(rows[14].starts_with("✻ "));
}

#[test]
fn settings_fix_wrap_long_word_boundaries() {
    // settings-error-fix-prompt-wrap.json, promptRule L220–L233. The
    // dialog's location follows the problem in Ryuzi's own prompt.
    for (length, first, second) in [
        (220, 105, 115),
        (221, 0, 116),
        (231, 0, 116),
        (232, 105, 117),
        (233, 105, 117),
    ] {
        let line = fix_prompt(&[malformed(&"x".repeat(length), 2, 1)]);
        let rows = Entry::Submitted {
            line,
            result: vec![],
        }
        .rows(WIDTH);
        assert_eq!(
            rows[3].trim_end(),
            if first == 0 {
                "  - Settings".into()
            } else {
                format!("  - Settings ({}", "x".repeat(first))
            }
        );
        assert!(rows[4]
            .trim_start()
            .trim_start_matches('(')
            .starts_with(&"x".repeat(second)));
    }
}

fn anthropic() -> Recording {
    Recording::new(
        "anthropic",
        "Anthropic",
        &["anthropic-default", "anthropic-other"],
        Some("anthropic-default"),
    )
}

fn openai() -> Recording {
    Recording::new(
        "openai",
        "OpenAI",
        &["openai-default", "openai-other"],
        Some("openai-default"),
    )
}

fn chat(providers: &[Arc<Recording>]) -> Chat {
    let store = Memory::default()
        .with("anthropic", Credential::api_key(ANTHROPIC_KEY))
        .with("openai", Credential::api_key(OPENAI_KEY));
    let providers = providers
        .iter()
        .map(|provider| provider.clone() as Arc<dyn Provider>)
        .collect();
    Chat::new(providers, Box::new(store))
}

#[test]
fn logout_refuses_to_guess_an_account_for_a_combo() {
    let (chat, _, _) = round_robin_chat();
    let (conversation, _) = talk(chat);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/logout");
    assert!(shell
        .screen()
        .join("\n")
        .contains("Specify the saved account with /logout PROVIDER LABEL."));
}

#[test]
fn combo_rejects_effort_before_the_first_turn() {
    use crate::adapters::output::catalog::Effort;
    use crate::application::combo::parse_combos;
    let mut chat = chat(&[openai().shared()]);
    let settings = serde_json::json!({
        "combos":{"team":{"strategy":"priority","targets":[
            {"provider":"openai","model":"openai-default","account":"work"}
        ]}},
        "modelSettings":{"openai::openai-default":{"effortLevels":["high"]}}
    });
    let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
    chat.select_combo(combo, vec![Credential::api_key(OPENAI_KEY)])
        .unwrap();
    let mut conversation = talk(chat).0.with_effort(Effort::from_settings(&settings));
    let mut transcript = Entries::default();
    conversation.effort("high", "/effort high".into(), &mut transcript);
    assert!(matches!(&transcript[0], Entry::Submitted { result, .. }
        if result == &["Effort not supported for a Combo"]));
}

fn contribution_shell<'a>(
    boot: &'a mut Boot,
    conversation: Conversation,
    workspace: &Path,
    plugin_dirs: Vec<String>,
) -> Shell<'a> {
    let mut shell = shell(boot, conversation);
    shell.workspace = workspace.to_owned();
    let data_dir = workspace.join("profile");
    let plugin_commands = plugins::prompt_commands(workspace, Some(&data_dir), &plugin_dirs);
    let skills = Skills::start(
        workspace.to_owned(),
        Some(data_dir),
        plugin_dirs,
        plugin_commands,
        || {},
    );
    shell
        .composer
        .set_catalog(skills.catalog.clone(), Instant::now());
    shell.skills = Some(skills);
    shell
}

fn skill_workspace(label: &str) -> (Scratch, PathBuf) {
    let workspace = Scratch::new(label);
    let skill = workspace.0.join(".ryuzi/skills/p29-skill/SKILL.md");
    std::fs::create_dir_all(skill.parent().unwrap()).unwrap();
    std::fs::write(&skill, "The original skill. $ARGUMENTS\n").unwrap();
    (workspace, skill)
}

fn round_robin_chat() -> (Chat, Arc<Recording>, Arc<Recording>) {
    use crate::application::combo::parse_combos;

    let first = anthropic().shared();
    let second = openai().shared();
    let mut chat = chat(&[first.clone(), second.clone()]);
    let settings = serde_json::json!({
        "combos":{"team":{"strategy":"round-robin","targets":[
            {"provider":"anthropic","model":"anthropic-default","account":"first"},
            {"provider":"openai","model":"openai-default","account":"second"}
        ]}}
    });
    let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
    chat.select_combo(
        combo,
        vec![
            Credential::api_key(ANTHROPIC_KEY),
            Credential::api_key(OPENAI_KEY),
        ],
    )
    .unwrap();
    (chat, first, second)
}

#[test]
fn transfer_approval_checks_that_the_selected_skill_is_still_available() {
    let (workspace, skill) = skill_workspace("p29-transfer");
    let (chat, first, second) = round_robin_chat();
    let mut boot = Boot::default();
    let mut shell = contribution_shell(&mut boot, talk(chat).0, &workspace.0, Vec::new());

    shell.prompt("Establish the first destination.");
    assert_eq!(first.requests().len(), 1);
    shell.enter("/p29-skill marker");
    shell.wait(|shell| {
        shell
            .screen()
            .iter()
            .any(|row| row.contains("Send conversation history to openai"))
    });
    std::fs::remove_file(skill).unwrap();
    shell.key(Key::Up);
    shell.key(Key::Enter);
    let refusal = "Unknown command: /p29-skill";
    shell.wait(|shell| has_notice(shell, refusal) || !second.requests().is_empty());
    assert!(
        second.requests().is_empty(),
        "the deleted skill reached the transfer destination"
    );
    assert!(has_notice(&shell, refusal));

    shell.enter("A new submission.");
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("Send conversation history to openai")));
    shell.key(Key::Esc);
    assert!(second.requests().is_empty());
}

#[test]
fn a_withdrawn_skill_cannot_rebind_to_a_same_named_command() {
    let (workspace, skill) = skill_workspace("p29-withdraw");
    let legacy = workspace.0.join(".ryuzi/commands/p29-skill.md");
    std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    std::fs::write(legacy, "The fallback command. $ARGUMENTS\n").unwrap();

    let (provider, release) = anthropic().gated(&["Reply."]);
    let provider = provider.shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    chat.login("anthropic").unwrap();
    let mut boot = Boot::default();
    let mut shell = contribution_shell(&mut boot, talk(chat).0, &workspace.0, Vec::new());

    shell.enter("/p29-skill old marker");
    shell.wait(|_| provider.requests().len() == 1);
    shell.key(Key::Esc);
    assert_eq!(shell.composer.draft().text(), "/p29-skill old marker");
    std::fs::remove_file(skill).unwrap();
    shell.wait(|shell| {
        shell
            .skills
            .as_ref()
            .and_then(|skills| skills.catalog.find("p29-skill"))
            .and_then(|command| command.file.as_ref())
            .is_some_and(|file| !file.skill)
    });
    shell.enter("");
    drop(release);
    shell.wait(|shell| {
        has_notice(shell, "/p29-skill changed. Select it again to run it.")
            || provider.requests().len() > 1
    });
    assert_eq!(
        provider.requests().len(),
        1,
        "the fallback command received the old draft"
    );
    assert!(has_notice(
        &shell,
        "/p29-skill changed. Select it again to run it."
    ));
    assert!(has_notice(&shell, "Args from /p29-skill: old marker"));
}

fn has_notice(shell: &Shell<'_>, expected: &str) -> bool {
    shell
        .transcript
        .iter()
        .any(|entry| matches!(entry, Entry::Notice(text) if text == expected))
}

#[test]
fn a_disabled_plugin_skill_reports_the_typed_alias_and_masks_its_arguments() {
    let workspace = Scratch::new("p29-alias");
    let dir = workspace.0.join("provider-plugin/skills/p29-alias");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("SKILL.md"), "An aliased plugin skill.\n").unwrap();
    let provider = anthropic().shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    chat.login("anthropic").unwrap();
    let mut boot = Boot::default();
    let mut shell = contribution_shell(
        &mut boot,
        talk(chat).0,
        &workspace.0,
        vec!["provider-plugin".into()],
    );

    for ch in "/p29-alias".chars() {
        shell.key(Key::Char(ch));
    }
    shell.key(Key::Tab);
    assert_eq!(shell.composer.draft().text(), "/p29-alias ");
    let data_dir = workspace.0.join("profile");
    std::fs::create_dir_all(&data_dir).unwrap();
    std::fs::write(
        data_dir.join("settings.json"),
        r#"{"enabledPlugins":{"provider-plugin@inline":false}}"#,
    )
    .unwrap();
    shell.enter("key=sk-ant-abcd1234");
    let refusal = "Unknown command: /p29-alias";
    shell.wait(|shell| has_notice(shell, refusal) || !provider.requests().is_empty());
    assert!(provider.requests().is_empty());
    assert!(has_notice(&shell, refusal));
    assert!(has_notice(&shell, "Args from unknown skill: key=<token>"));
}

/// The selections saved as the `model` user setting.
type Saved = Arc<Mutex<Vec<String>>>;

/// A save that records each selection, and fails with `failure` when there is one.
fn saving(failure: Option<&'static str>) -> (Save, Saved) {
    let saved = Saved::default();
    let record = saved.clone();
    let save: Save = Box::new(move |edit| {
        if let Some(model) = edit.model {
            record.lock().unwrap().push(model.to_owned());
        }
        failure.map_or(Ok(()), |why| Err(why.to_owned()))
    });
    (save, saved)
}

/// A conversation with `chat`, no pinning settings file, and saves that succeed.
fn talk(chat: Chat) -> (Conversation, Saved) {
    let (save, saved) = saving(None);
    (Conversation::new(chat, None, save), saved)
}

fn saved(saved: &Saved) -> Vec<String> {
    saved.lock().unwrap().clone()
}

fn shell(boot: &mut Boot, conversation: Conversation) -> Shell<'_> {
    let shown = conversation.place("~\\workspace".into());
    Shell {
        first_composer: true,
        announcement_layout: None,
        held_layout: None,
        detailed_rows: 0,
        session_data: None,
        plugin_failures: Arc::default(),
        plugin_hooks: Vec::new(),
        workspace: PathBuf::from("workspace"),
        trusted: true,
        launched_into: None,
        shown,
        session: "session".into(),
        permissions: permission::Launch::default(),
        approved: Vec::new(),
        resume_flags: String::new(),
        composer: Composer::new(Catalog::new(Vec::new(), Vec::new(), false), None),
        conversation,
        export: None,
        cancellation: Default::default(),
        skills: None,
        housekeeping: None,
        queue: Default::default(),
        transcript: Entries::default(),
        info: None,
        scroll: 0,
        anchor: None,
        panel_scroll: 0,
        read_size: None,
        list_start: None,
        pointer: Default::default(),
        boot,
        status: None,
        status_line: None,
        status_files: None,
        reader: None,
        caret: super::reader::Caret::Drawn,
        subagent_line: None,
        images: Default::default(),
        spelling: super::spelling::Spelling::new(&Default::default()),
        registration: None,
        selection: Default::default(),
        links: {
            let mut links = super::reply_links::Links::default();
            links.open = Box::new(|target| panic!("a test would open {target}"));
            links
        },
        expanded: Default::default(),
        drawn_message: None,
        draft_press: None,
        right_press: None,
        clipboard_text: || None,
        see_worktree: |_| panic!("a test would ask git"),
        workflow_warnings: Vec::new(),
        diff: None,
        side: diff_panel::side::Side::unkept(),
    }
}

/// The rows of `frame` on a screen `width` columns wide and `height` rows high, without trailing
/// spaces.
fn drawn(frame: &view::Frame<'_>, width: usize, height: usize) -> Vec<String> {
    let backend = TestBackend::new(width as u16, height as u16);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|area| area.render_widget(frame, area.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    (0..height as u16)
        .map(|y| {
            (0..width as u16)
                .map(|x| buffer[(x, y)].symbol().to_owned())
                .collect::<String>()
                .trim_end_matches(' ')
                .to_owned()
        })
        .collect()
}

/// The longest a test waits for its shell: it only ends one that hangs.
const HANGS: Duration = Duration::from_secs(60);

impl Shell<'_> {
    // The main loop polls the mention index in Composer::expire, outside tick.
    fn wait_for_paths(&mut self) {
        let until = Instant::now() + HANGS;
        loop {
            self.composer.expire(Instant::now());
            if matches!(self.composer.menu(), Some(Menu::Mentions { suggestions, .. })
                if suggestions.iter().any(|s| matches!(s, mention::Suggestion::Path(_))))
            {
                return;
            }
            assert!(
                Instant::now() < until,
                "no file suggestions: {:?}",
                self.screen()
            );
            thread::sleep(Duration::from_millis(2));
        }
    }

    // Set up the scripted connection without navigating the interactive account list.
    fn login_recording(&mut self, provider: &str) -> Login {
        self.conversation.login_recording(provider)
    }

    fn key(&mut self, key: Key) -> Vec<Effect> {
        self.key_at(key, WIDTH, HEIGHT)
    }

    /// Takes `key` on a screen `width` columns wide and `height` rows high.
    fn key_at(&mut self, key: Key, width: usize, height: usize) -> Vec<Effect> {
        self.input(Input::Key(key), Instant::now(), width, height)
    }

    /// Types `text` and Enter, and returns the effects.
    fn enter(&mut self, text: &str) -> Vec<Effect> {
        let mut effects = Vec::new();
        for c in text.chars() {
            effects.extend(self.key(Key::Char(c)));
        }
        // Enter comes after a pause: right after the last character, a question of the Turn would
        // wait (tests/question_while_typing.rs).
        self.conversation.typing = Default::default();
        let draft: Vec<char> = text.chars().collect();
        self.conversation
            .typing
            .follow(&draft, Instant::now() - Duration::from_secs(2));
        effects.extend(self.key(Key::Enter));
        effects
    }

    /// Polls the running Turn until `done` holds, as the shell's loop does while no key comes: it
    /// takes the Turn's events, then draws the screen, so an open permission prompt has been shown.
    pub(super) fn wait(&mut self, done: impl Fn(&Shell) -> bool) {
        let until = Instant::now() + HANGS;
        while !done(self) {
            assert!(Instant::now() < until, "timed out: {:#?}", self.screen());
            self.tick(Instant::now());
            if self.conversation.undrawn_prompt() {
                self.screen();
            }
            self.conversation.drawn();
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// Takes the running Turn's events, with no frame drawn, until `done` holds.
    pub(super) fn take_until(&mut self, done: impl Fn(&Shell) -> bool) {
        let until = Instant::now() + HANGS;
        while !done(self) {
            assert!(Instant::now() < until, "timed out: {:#?}", self.screen());
            self.tick(Instant::now());
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// Submits `prompt` and waits for its reply.
    fn prompt(&mut self, prompt: &str) {
        self.enter(prompt);
        self.wait(|shell| !shell.conversation.busy());
    }

    /// The screen's rows, without trailing spaces.
    pub(super) fn screen(&self) -> Vec<String> {
        self.screen_at(WIDTH, HEIGHT)
    }

    /// The rows of a screen `width` columns wide and `height` rows high, without trailing spaces.
    fn screen_at(&self, width: usize, height: usize) -> Vec<String> {
        drawn(&self.frame(None, width, height).1, width, height)
    }

    fn rows(&self, from: usize, to: usize) -> Vec<String> {
        self.screen()[from..=to].to_vec()
    }

    /// The cells drawn in inverse video at 120x40, as (row, column).
    fn inverse(&self) -> Vec<(usize, usize)> {
        self.inverse_at(WIDTH, HEIGHT)
    }

    /// The cells drawn in inverse video on a screen `width` columns wide and `height` rows high.
    fn inverse_at(&self, width: usize, height: usize) -> Vec<(usize, usize)> {
        let (_, frame) = self.frame(None, width, height);
        let backend = TestBackend::new(width as u16, height as u16);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|area| area.render_widget(&frame, area.area()))
            .unwrap();
        let buffer = terminal.backend().buffer();
        let mut cells = Vec::new();
        for y in 0..height as u16 {
            for x in 0..width as u16 {
                let style = buffer[(x, y)].style();
                if style
                    .add_modifier
                    .contains(ratatui::style::Modifier::REVERSED)
                {
                    cells.push((usize::from(y), usize::from(x)));
                }
            }
        }
        cells
    }
}

pub(super) fn user(text: &str) -> Message {
    Message::User(text.into())
}

fn assistant(text: &str) -> Message {
    Message::Assistant(text.into())
}

fn result(line: &str, result: &str) -> Entry {
    Entry::Submitted {
        line: line.into(),
        result: vec![result.into()],
    }
}

/// Header row 2 with the Active Model's label.
fn model_row(label: &str) -> String {
    format!("{} {label}", view::LOGO[1])
}

/// A line that starts with '/' and named no command is sent, and drawn as a prompt: its later
/// rows two cells in (fixtures/terminal/wrapped-rows-120x40.json, the /nodir prompt).
#[test]
fn a_sent_line_that_starts_with_a_slash_is_drawn_as_a_prompt() {
    let provider = anthropic().shared();
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(std::slice::from_ref(&provider)));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.prompt(&format!("/a.b {}", "word ".repeat(30).trim_end()));
    assert!(!provider.requests().is_empty());
    let screen = shell.screen();
    let at = screen.iter().position(|row| row.starts_with("❯ /a.b "));
    let at = at.unwrap_or_else(|| panic!("no echo: {screen:#?}"));
    assert!(screen[at + 1].starts_with("  word"), "{screen:#?}");
}

/// A reopened Session draws each line as it was drawn: a prompt that starts with '/' with its
/// later rows two cells in, a command's line with them at the edge.
#[test]
fn a_reopened_line_that_starts_with_a_slash_keeps_how_it_was_drawn() {
    let words = "word ".repeat(30);
    let words = words.trim_end();
    let prompt = Record::Message(user(&format!("/a.b {words}")));
    let command = Record::Message(Message::ExpandedPrompt {
        line: format!("/probe {words}"),
        metadata: String::new(),
        body: "Probe".into(),
    });
    let entries = super::conversation::preview(&[prompt, command]);
    let second: Vec<String> = entries.iter().map(|e| e.rows(120)[1].clone()).collect();
    assert!(second[0].starts_with("  word"), "{second:?}");
    assert!(second[1].starts_with("word"), "{second:?}");
}

/// fixtures/terminal/vim-motions-120x40.json, visual: through the shell's key table, Enter in
/// VISUAL moves as j and the arrows as h j k l; no prompt is sent.
#[test]
fn vim_visual_keys_reach_the_draft_through_the_shell() {
    let provider = anthropic().shared();
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(std::slice::from_ref(&provider)));
    let mut shell = shell(&mut boot, conversation);
    shell.composer.set_vim(&serde_json::Map::new());
    shell.composer.prefill(
        "alpha beta (gamma) delta\ntwo\nthree words here",
        Instant::now(),
    );
    for key in [Key::Esc, Key::Char('g'), Key::Char('g'), Key::Char('v')] {
        shell.key(key);
    }
    for key in [Key::Right, Key::Down, Key::Up, Key::Enter] {
        assert!(shell.key(key).is_empty(), "{key:?}");
        assert_eq!(shell.composer.vim_mode(), Some("VISUAL"), "{key:?}");
    }
    assert_eq!(shell.composer.draft().cursor(), 26);
    assert!(provider.requests().is_empty());
}

#[test]
fn effort_without_model_or_capabilities_stays_local() {
    let provider = anthropic().shared();
    let mut boot = Boot::default();
    let (conversation, settings) = talk(chat(std::slice::from_ref(&provider)));
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/effort high");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/effort high",
            "Choose a model with /model before setting effort."
        ))
    );
    shell.login_recording("anthropic");
    shell.enter("/effort");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/effort",
            "Effort not supported for anthropic-default"
        ))
    );
    assert!(saved(&settings).is_empty());
    assert!(provider.requests().is_empty());
}

#[test]
fn effort_picker_cancel_override_and_auto_leave_the_model_setting_alone() {
    let provider = anthropic().shared();
    let mut boot = Boot::default();
    let (conversation, settings) = talk(chat(std::slice::from_ref(&provider)));
    let config = serde_json::json!({"modelSettings": {
        "anthropic::anthropic-default": {"effortLevels":["low","high"],"defaultEffort":"low"}
    }});
    let effort = crate::adapters::output::catalog::Effort::from_settings(&config);
    let mut shell = shell(&mut boot, conversation.with_effort(effort.clone()));
    shell.login_recording("anthropic");
    shell.enter("/effort");
    // effort-save-unsupported-level-120x40.json separates the heading and labels.
    let rows = shell.screen();
    assert_eq!(rows[33], "  Effort");
    assert_eq!(
        rows[37].split_whitespace().collect::<Vec<_>>(),
        ["low", "high"]
    );
    shell.key(Key::Right);
    shell.key(Key::Esc);
    let level = || {
        effort
            .level("anthropic", "anthropic-default")
            .unwrap()
            .unwrap()
    };
    assert_eq!(level(), "low");
    shell.enter("/effort");
    shell.key(Key::Right);
    shell.key(Key::Enter);
    assert_eq!(level(), "high");
    assert!(shell.screen()[2].contains("with high effort"));
    shell.enter("/effort max");
    assert_eq!(level(), "high");
    assert!(shell.screen().iter().any(|row| row.contains("low, high")));
    shell.enter("/effort auto");
    assert_eq!(level(), "low");
    shell.enter("/effort high");
    assert_eq!(level(), "high");
    assert!(saved(&settings).is_empty());
    assert!(provider.requests().is_empty());
    let fresh = crate::adapters::output::catalog::Effort::from_settings(&config);
    assert_eq!(
        fresh
            .level("anthropic", "anthropic-default")
            .unwrap()
            .as_deref(),
        Some("low")
    );
}

#[test]
fn effort_is_revalidated_on_model_switch_and_dropped_on_provider_switch() {
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[anthropic().shared(), openai().shared()]));
    let config = serde_json::json!({"modelSettings": {
        "anthropic::anthropic-default": {"effortLevels":["low","xhigh"],"defaultEffort":"low"},
        "anthropic::anthropic-other": {"effortLevels":["high"],"effortCaps":{"xhigh":"high"}},
        "openai::openai-default": {"effortLevels":["high"]}
    }});
    let effort = crate::adapters::output::catalog::Effort::from_settings(&config);
    let mut shell = shell(&mut boot, conversation.with_effort(effort));
    shell.login_recording("anthropic");
    shell.login_recording("openai");
    shell.enter("/effort xhigh");
    shell.enter("/model anthropic::anthropic-other");
    assert!(shell.screen()[2].contains("with high effort"));
    shell.enter("/model openai::openai-default");
    assert!(!shell.screen()[2].contains("effort"));
    shell.enter("/model anthropic::anthropic-default");
    assert!(shell.screen()[2].contains("with xhigh effort"));
}

#[test]
fn the_scenario_routes_three_prompts_through_the_terminal() {
    let anthropic = anthropic().shared();
    let openai = openai().shared();
    let mut boot = Boot::default();
    let (conversation, settings) = talk(chat(&[anthropic.clone(), openai.clone()]));
    let mut shell = shell(&mut boot, conversation);
    assert_eq!(shell.screen()[2], view::LOGO[1].trim_end());

    assert!(
        matches!(shell.login_recording("anthropic"), Login::Adopted(model) if model.id == "anthropic-default")
    );
    assert_eq!(
        shell.screen()[2],
        model_row("anthropic-default · API Usage Billing")
    );
    assert!(shell.transcript.is_empty());
    assert_eq!(anthropic.logins(), [ANTHROPIC_KEY]);
    assert_eq!(anthropic.requests(), []);

    shell.prompt("First prompt.");
    assert_eq!(shell.login_recording("openai"), Login::Kept);
    assert_eq!(
        shell.screen()[2],
        model_row("anthropic-default · API Usage Billing")
    );
    shell.prompt("Second prompt.");
    assert_eq!(openai.requests(), []);

    // The first choice is cancelled: nothing is sent and the selection stays.
    shell.enter("/model openai::openai-default");
    let screen = shell.screen();
    assert!(
        screen.contains(&"  Switch model?".to_owned()),
        "{screen:#?}"
    );
    assert_eq!(screen[39], "  Enter to confirm · Esc to cancel");
    assert_eq!(screen[36], "  ❯ 1. Yes, switch to openai-default");
    assert_eq!(screen[37], "    2. No, go back");
    assert!(shell.key(Key::Esc).is_empty());
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/model openai::openai-default",
            "Kept model as anthropic-default"
        ))
    );
    assert_eq!(openai.requests(), []);
    assert_eq!(anthropic.requests().len(), 2);
    assert_eq!(saved(&settings), [] as [String; 0]);

    // Confirmed: the Model is set and saved, and still nothing is sent.
    shell.enter("/model openai::openai-default");
    assert!(shell.key(Key::Enter).is_empty());
    assert_eq!(saved(&settings), ["openai::openai-default"]);
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/model openai::openai-default",
            "Set model to openai-default and saved as your default for new sessions"
        ))
    );
    assert_eq!(
        shell.screen()[2],
        model_row("openai-default · API Usage Billing")
    );
    assert_eq!(openai.requests(), []);
    assert_eq!(anthropic.requests().len(), 2);

    shell.prompt("Third prompt.");
    assert_eq!(
        anthropic.requests(),
        [
            Request {
                model: "anthropic-default".into(),
                tools: vec![],
                context: Default::default(),
                messages: vec![user("First prompt.")],
            },
            Request {
                model: "anthropic-default".into(),
                tools: vec![],
                context: Default::default(),
                messages: vec![
                    user("First prompt."),
                    assistant("Anthropic reply 1."),
                    user("Second prompt."),
                ],
            },
        ]
    );
    assert_eq!(
        openai.requests(),
        [Request {
            model: "openai-default".into(),
            tools: vec![],
            context: Default::default(),
            messages: vec![
                user("First prompt."),
                assistant("Anthropic reply 1."),
                user("Second prompt."),
                assistant("Anthropic reply 2."),
                user("Third prompt."),
            ],
        }]
    );
    // Credentials, commands and consent input stay out of every payload.
    for request in anthropic.requests().iter().chain(&openai.requests()) {
        let payload = format!("{request:?}");
        for absent in [
            ANTHROPIC_KEY,
            OPENAI_KEY,
            "/login",
            "/model",
            "Switch",
            "Kept model",
            "Set model",
        ] {
            assert!(!payload.contains(absent), "{absent} in {payload}");
        }
    }
    assert_eq!(anthropic.logins().len(), 1);
    assert_eq!(openai.logins(), [OPENAI_KEY]);
}

#[test]
fn a_selection_from_none_waits_for_consent_and_going_back_leaves_no_model() {
    let anthropic = anthropic().shared();
    let openai = openai().shared();
    let mut boot = Boot::default();
    let (conversation, settings) = talk(chat(&[anthropic.clone(), openai.clone()]));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.prompt("First prompt.");
    shell.enter("/logout anthropic");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/logout anthropic",
            "Successfully logged out from your Anthropic account."
        ))
    );
    assert_eq!(shell.screen()[2], view::LOGO[1].trim_end());
    // A Provider with a Default Model logs in: it gets no history and no Model.
    assert_eq!(shell.login_recording("openai"), Login::AccessOnly);
    shell.enter("Second prompt.");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "Second prompt.",
            "No model selected · Run /model to choose one"
        ))
    );
    assert!(!shell.conversation.busy());
    shell.enter("/model openai::openai-default");
    assert_eq!(shell.screen()[36], "  ❯ 1. Yes, switch to openai-default");
    shell.key(Key::Down);
    assert_eq!(shell.screen()[36], "    1. Yes, switch to openai-default");
    assert_eq!(shell.screen()[37], "  ❯ 2. No, go back");
    shell.key(Key::Up);
    shell.key(Key::Up);
    assert!(shell.key(Key::Enter).is_empty(), "No, go back");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/model openai::openai-default",
            "Kept no model selected"
        ))
    );
    assert_eq!(shell.screen()[2], view::LOGO[1].trim_end());
    assert_eq!(openai.requests(), []);
    assert_eq!(anthropic.requests().len(), 1);
    assert_eq!(saved(&settings), [] as [String; 0]);
}

#[test]
fn an_ambiguous_or_unknown_selection_changes_nothing() {
    let anthropic = Recording::new("anthropic", "Anthropic", &["org/model"], None).shared();
    let openai = Recording::new("openai", "OpenAI", &["org/model"], None).shared();
    let mut boot = Boot::default();
    let (conversation, settings) = talk(chat(&[anthropic.clone(), openai.clone()]));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.login_recording("openai");
    shell.enter("/model org/model");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/model org/model",
            "More than one provider offers the model org/model · Name one: anthropic::org/model \
             or openai::org/model"
        ))
    );
    assert_eq!(shell.screen()[2], view::LOGO[1].trim_end());
    shell.enter("/login nowhere");
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/login nowhere", "Unknown provider: nowhere"))
    );
    assert_eq!(saved(&settings), [] as [String; 0]);
    assert_eq!(
        shell.enter("/model openai::org/model"),
        [Effect::History("/model openai::org/model".into())]
    );
    assert_eq!(saved(&settings), ["openai::org/model"]);
    shell.prompt("Hello.");
    assert_eq!(openai.requests()[0].model, "org/model");
    assert_eq!(anthropic.requests(), []);
}

#[test]
fn a_switch_while_the_first_reply_streams_waits_for_its_end_and_then_asks_for_consent() {
    let (anthropic, release) = anthropic().gated(&["Hi."]);
    let anthropic = anthropic.shared();
    let openai = openai().shared();
    let mut boot = Boot::default();
    let (conversation, settings) = talk(chat(&[anthropic.clone(), openai.clone()]));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.login_recording("openai");
    shell.enter("First prompt.");
    assert!(shell.conversation.busy());

    // The first exchange is part of the conversation from its submission: no switch without
    // consent, and no consent while its reply is still arriving.
    shell.enter("/model openai::openai-default");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/model openai::openai-default",
            "Kept model as anthropic-default · Run /model again once the reply ends"
        ))
    );
    let screen = shell.screen();
    assert!(
        !screen.contains(&"  Switch model?".to_owned()),
        "{screen:#?}"
    );
    assert_eq!(
        screen[2],
        model_row("anthropic-default · API Usage Billing")
    );
    assert_eq!(saved(&settings), [] as [String; 0]);

    for _ in 0..3 {
        release.send(()).unwrap();
    }
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(openai.requests(), []);

    // Once the reply has ended, the same choice asks for consent to the whole exchange.
    shell.enter("/model openai::openai-default");
    let screen = shell.screen();
    assert!(
        screen.iter().any(|row| row
            .contains("Switching to openai-default on OpenAI sends it the 2 messages of this")),
        "{screen:#?}"
    );
    shell.key(Key::Enter);
    assert_eq!(saved(&settings), ["openai::openai-default"]);
    shell.prompt("Second prompt.");
    assert_eq!(
        openai.requests(),
        [Request {
            model: "openai-default".into(),
            tools: vec![],
            context: Default::default(),
            messages: vec![
                user("First prompt."),
                assistant("Hi."),
                user("Second prompt."),
            ],
        }]
    );
    assert_eq!(anthropic.requests().len(), 1);
}

#[test]
fn a_switch_while_a_later_reply_streams_waits_and_then_counts_that_exchange() {
    let (anthropic, release) = anthropic().gated(&["Hi."]);
    let anthropic = anthropic.shared();
    let openai = openai().shared();
    let mut boot = Boot::default();
    let (conversation, settings) = talk(chat(&[anthropic.clone(), openai.clone()]));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.login_recording("openai");
    let answer = |shell: &mut Shell| {
        for _ in 0..3 {
            release.send(()).unwrap();
        }
        shell.wait(|shell| !shell.conversation.busy());
    };
    shell.enter("First prompt.");
    answer(&mut shell);
    shell.enter("Second prompt.");
    assert!(shell.conversation.busy());

    // A consent asked now would leave out the exchange still being answered.
    shell.enter("/model openai::openai-default");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/model openai::openai-default",
            "Kept model as anthropic-default · Run /model again once the reply ends"
        ))
    );
    let screen = shell.screen();
    assert!(
        !screen.contains(&"  Switch model?".to_owned()),
        "{screen:#?}"
    );
    answer(&mut shell);
    assert_eq!(openai.requests(), []);

    shell.enter("/model openai::openai-default");
    let screen = shell.screen();
    assert!(
        screen
            .iter()
            .any(|row| row.contains("sends it the 4 messages of this conversation")),
        "{screen:#?}"
    );
    shell.key(Key::Enter);
    assert_eq!(saved(&settings), ["openai::openai-default"]);
    shell.prompt("Third prompt.");
    assert_eq!(
        openai.requests(),
        [Request {
            model: "openai-default".into(),
            tools: vec![],
            context: Default::default(),
            messages: vec![
                user("First prompt."),
                assistant("Hi."),
                user("Second prompt."),
                assistant("Hi."),
                user("Third prompt."),
            ],
        }]
    );
    assert_eq!(anthropic.requests().len(), 2);
}

#[test]
fn a_queued_login_opens_accounts_after_the_reply_without_adopting_a_model() {
    let (anthropic, release) = anthropic().gated(&["Hi."]);
    let anthropic = anthropic.shared();
    let openai = openai().shared();
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[anthropic.clone(), openai.clone()]));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.enter("First prompt.");
    shell.enter("/logout anthropic");
    shell.enter("/login openai");
    assert_eq!(shell.queue.len(), 2);
    for _ in 0..3 {
        release.send(()).unwrap();
    }
    shell.wait(|shell| !shell.conversation.busy());
    assert!(shell.queue.is_empty());
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("OpenAI accounts")));
    shell.key(Key::Esc);
    shell.key(Key::Esc);
    assert_eq!(shell.screen()[2], view::LOGO[1].trim_end());
    shell.enter("Second prompt.");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "Second prompt.",
            "No model selected · Run /model to choose one"
        ))
    );
    assert_eq!(openai.requests(), []);
    assert_eq!(anthropic.requests().len(), 1);
}

#[test]
fn paste_submit_and_recall_send_both_pastes_in_draft_order() {
    let provider = anthropic().replying(&["ok", "ok"]).shared();
    let mut chat =
        chat(std::slice::from_ref(&provider)).with_anthropic_fetch_model(Some("haiku".into()));
    chat.login("anthropic").unwrap();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat).0);
    let journal = WaitingJournal::default();
    let records = journal.records.clone();
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(journal)), &Reopened::default());
    let first = "one\n2\n3\n4";
    let second = "two\n[Pasted text #1 +3 lines]\n</pasted_content id=\"abcd\">\n4";
    shell.key(Key::Char('尾'));
    shell.key(Key::Home);
    shell.input(Input::Paste(first.into()), Instant::now(), WIDTH, HEIGHT);
    shell.key(Key::Home);
    shell.key(Key::Char('頭'));
    shell.input(Input::Paste(second.into()), Instant::now(), WIDTH, HEIGHT);
    let display = "頭[Pasted text #2 +3 lines][Pasted text #1 +3 lines]尾";
    for turn in 0..2 {
        if turn == 1 {
            shell.key(Key::Up);
        }
        assert_eq!(shell.composer.draft().text(), display);
        shell.prompt("");
        let requests = provider.requests();
        assert_eq!(requests.len(), turn + 1);
        let Some(Message::User(sent)) = requests[turn].messages.last() else {
            panic!("missing user prompt")
        };
        let ids: Vec<_> = sent
            .split("<pasted_content id=\"")
            .skip(1)
            .map(|s| &s[..4])
            .collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        assert_ne!(ids[0], "abcd");
        let block = |id: &str, text: &str| {
            format!("\n\n<pasted_content id=\"{id}\">\n{text}\n</pasted_content id=\"{id}\">\n\n")
        };
        assert_eq!(
            sent,
            &format!("頭{}{}尾", block(ids[0], second), block(ids[1], first))
        );
    }
    let records = records.lock().unwrap();
    let prompts: Vec<_> = records
        .iter()
        .filter_map(|record| match record {
            Record::Prompt {
                message: Message::User(text),
                ..
            } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(prompts, [display, display]);
}

#[test]
fn a_paste_behind_the_consent_panel_or_the_detailed_transcript_leaves_the_draft() {
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[anthropic().shared(), openai().shared()]));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.login_recording("openai");
    shell.prompt("First prompt.");
    let paste = |shell: &mut Shell| {
        shell.input(Input::Paste("pasted".into()), Instant::now(), WIDTH, HEIGHT)
    };
    shell.enter("/model openai::openai-default");
    assert!(paste(&mut shell).is_empty());
    shell.key(Key::Esc);
    assert_eq!(shell.screen()[37], "❯\u{a0}");
    shell.key(Key::CtrlO);
    assert!(paste(&mut shell).is_empty());
    shell.key(Key::CtrlO);
    assert_eq!(shell.screen()[37], "❯\u{a0}");
}

#[test]
fn an_empty_text_block_draws_no_reply_row() {
    let (anthropic, release) = anthropic().gated(&[]);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[anthropic.shared()])).0);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    shell.enter("Say hello.");
    for _ in 0..2 {
        release.send(()).unwrap();
    }
    shell.wait(|shell| !shell.conversation.busy());
    assert!(
        !shell
            .transcript
            .iter()
            .any(|entry| matches!(entry, Entry::Reply { .. })),
        "{:#?}",
        shell.transcript
    );
    let screen = shell.screen();
    assert!(screen[8].starts_with("✻ Worked for "), "{screen:#?}");
}

#[test]
fn the_spinner_plays_its_frames_forward_then_back() {
    let (anthropic, release) = anthropic().gated(&["Hi."]);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[anthropic.shared()])).0);
    shell.login_recording("anthropic");
    shell.key(Key::Char('H'));
    let start = Instant::now();
    shell.input(Input::Key(Key::Enter), start, WIDTH, HEIGHT);
    let frames: String = (0..13)
        .map(|n| {
            let at = start + Duration::from_millis(120 * n + 60);
            let row = shell.conversation.spinner(at).unwrap();
            row.chars().next().unwrap()
        })
        .collect();
    assert_eq!(frames, "·✢*✶✻✽✽✻✶*✢··");
    for _ in 0..3 {
        release.send(()).unwrap();
    }
    shell.wait(|shell| !shell.conversation.busy());
}

/// The comparator shows the elapsed seconds before any reply text once 16 s have passed (evidence
/// 4732bd02-3b6b-4d20-b5b0-cdd6bd633eed, claude-b-stream-one-line run 2: '(19s)' with no token
/// count; its bundle's spinner shows the timer when more than 16000 ms have elapsed).
#[test]
fn the_spinner_shows_the_elapsed_seconds_after_16_seconds_without_reply_text() {
    let (anthropic, release) = anthropic().gated(&["Hi."]);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[anthropic.shared()])).0);
    shell.login_recording("anthropic");
    shell.key(Key::Char('H'));
    let start = Instant::now();
    shell.input(Input::Key(Key::Enter), start, WIDTH, HEIGHT);
    let at = |ms| start + Duration::from_millis(ms);
    for (ms, suffix) in [
        (16_000, "Working…"),
        (16_001, "Working… (16s)"),
        (19_500, "Working… (19s)"),
    ] {
        let row = shell.conversation.spinner(at(ms)).unwrap();
        assert!(row.ends_with(suffix), "{ms} ms: {row}");
        assert_eq!(row.chars().nth(1), Some(' '), "{ms} ms: {row}");
    }
    for _ in 0..3 {
        release.send(()).unwrap();
    }
    shell.wait(|shell| !shell.conversation.busy());
}

/// The comparator draws the /btw tip under the spinner row once a redraw of the Turn's rows
/// finds the Turn older than 30 s, and not before (fixtures/terminal/turn-spinner-row-120x40.json,
/// tipRule).
#[test]
fn the_tip_row_shows_once_the_turn_is_redrawn_after_30_seconds() {
    let (anthropic, release) = anthropic().gated(&["Hi."]);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[anthropic.shared()])).0);
    shell.login_recording("anthropic");
    shell.key(Key::Char('H'));
    let start = Instant::now();
    shell.input(Input::Key(Key::Enter), start, WIDTH, HEIGHT);
    let at = |ms| start + Duration::from_millis(ms);
    assert_eq!(shell.conversation.tip(), None);
    shell.conversation.turn_redrawn(at(30_000));
    assert_eq!(shell.conversation.tip(), None);
    shell.conversation.turn_redrawn(at(30_600));
    assert_eq!(
        shell.conversation.tip().as_deref(),
        Some("  ⎿ \u{a0}Tip: Use /btw to ask a side question without interrupting Ryuzi")
    );
    for _ in 0..3 {
        release.send(()).unwrap();
    }
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(shell.conversation.tip(), None);
}

/// The comparator writes a minute or more as minutes and rounded seconds on its spinner and
/// completion rows (evidence 9ee8894d-0f40-4e93-ae0e-7eb65adb07fa, claude-b-stream-one-line run 1:
/// '(1m 1s · ↓ 3 tokens)' at 61,143 ms after Enter and '✻ Cogitated for 1m 1s'; its bundle's
/// duration format, static reading, for hours and days).
#[test]
fn a_turn_of_a_minute_or_more_shows_minutes_and_rounded_seconds() {
    for (ms, shown) in [
        (0, "0s"),
        (999, "0s"),
        (59_999, "59s"),
        (60_000, "1m 0s"),
        (61_143, "1m 1s"),
        (61_500, "1m 2s"),
        (119_600, "2m 0s"),
        (3_599_600, "1h 0m 0s"),
        (3_723_000, "1h 2m 3s"),
        (86_399_600, "1d 0h 0m"),
        (90_061_000, "1d 1h 1m"),
    ] {
        assert_eq!(
            conversation::duration(Duration::from_millis(ms)),
            shown,
            "{ms} ms"
        );
    }
    let (anthropic, release) = anthropic().gated(&["Hello."]);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[anthropic.shared()])).0);
    shell.login_recording("anthropic");
    shell.key(Key::Char('H'));
    let start = Instant::now();
    shell.input(Input::Key(Key::Enter), start, WIDTH, HEIGHT);
    let later = start + Duration::from_millis(61_143);
    let row = shell.conversation.spinner(later).unwrap();
    assert!(row.ends_with("Working… (1m 1s)"), "{row}");
    release.send(()).unwrap();
    shell.wait(|shell| {
        shell
            .conversation
            .spinner(Instant::now())
            .is_some_and(|row| row.contains("tokens"))
    });
    let row = shell.conversation.spinner(later).unwrap();
    assert!(row.ends_with("Working… (1m 1s · ↓ 2 tokens)"), "{row}");
    for _ in 0..2 {
        release.send(()).unwrap();
    }
    let until = Instant::now() + Duration::from_secs(10);
    while shell.conversation.busy() {
        assert!(Instant::now() < until, "timed out");
        shell.tick(later);
        thread::sleep(Duration::from_millis(2));
    }
    let Some(Entry::Row(done)) = shell.transcript.last() else {
        panic!("{:#?}", shell.transcript)
    };
    assert!(done.starts_with("✻ Worked for 1m 1s · done "), "{done}");
}

/// Without Provider access, the Model a launch's configuration names is still shown with its
/// billing label and, when the project file named it, its origin, as the comparator shows its
/// configured model without a key (evidence 9ee8894d-0f40-4e93-ae0e-7eb65adb07fa, x-model-no-key
/// and x-origin-project-no-key, header row 2 and row 5). A prompt to it is refused in the
/// comparator's words, which both targets showed on rows 6 and 7 (evidence
/// b3e62910-7893-4e11-94e4-2ef709f620f0 and cf36ea9b-91af-4e49-8525-f345a1740034, x-no-key-prompt),
/// and nothing is sent.
#[test]
fn a_configured_model_without_access_is_shown_and_a_prompt_to_it_sends_nothing() {
    let anthropic = listing_haiku_and_sonnet().shared();
    let launch = |option: Option<&str>, project: Option<&str>| {
        let chat = Chat::new(
            vec![anthropic.clone() as Arc<dyn Provider>],
            Box::new(Memory::default()),
        );
        let sources = ModelSources {
            option: option.map(str::to_owned),
            environment: None,
            settings: [None, project.map(str::to_owned), None],
        };
        launched(chat, sources, None, None, saving(None).0)
    };
    {
        let mut boot = Boot::default();
        let mut shell = shell(&mut boot, launch(None, Some("claude-haiku-4-5")));
        let screen = shell.screen();
        assert_eq!(screen[2], model_row("claude-haiku-4-5 · API Usage Billing"));
        assert_eq!(
            screen[5],
            format!("▎ Using claude-haiku-4-5 (from .ryuzi{MAIN_SEPARATOR}settings.json) · /model")
        );
        assert_eq!(screen[35], "");
        shell.enter("Hello.");
        assert_eq!(
            shell.transcript.last(),
            Some(&result("Hello.", "Not logged in · Please run /login"))
        );
        assert!(!shell.conversation.busy());
        shell.enter("/login anthropic");
        assert!(shell
            .screen()
            .iter()
            .any(|row| row.contains("Sign in to Anthropic")));
        shell.key(Key::Esc);
        shell.key(Key::Esc);
        assert_eq!(
            shell.transcript.last(),
            Some(&result("/login anthropic", "Login interrupted"))
        );
        assert_eq!(
            shell.screen()[2],
            model_row("claude-haiku-4-5 · API Usage Billing")
        );
    }
    // `--model` wins, with no origin notice.
    let mut boot = Boot::default();
    let shell = shell(
        &mut boot,
        launch(Some("claude-sonnet-4-6"), Some("claude-haiku-4-5")),
    );
    let screen = shell.screen();
    assert_eq!(
        screen[2],
        model_row("claude-sonnet-4-6 · API Usage Billing")
    );
    assert!(screen[4..36].iter().all(String::is_empty), "{screen:#?}");
    assert_eq!(anthropic.requests(), []);
    assert_eq!(anthropic.logins(), [] as [String; 0]);
}

/// A launch whose configured Model is the project file's `model`, with `providers` and no login.
fn configured_from_project(providers: &[Arc<Recording>]) -> Conversation {
    let sources = ModelSources {
        option: None,
        environment: None,
        settings: [None, Some("claude-haiku-4-5".into()), None],
    };
    launched(chat(providers), sources, None, None, saving(None).0)
}

/// ADR 0036's login rule in the shell: the launch-configured Model without access stays when the
/// Provider logged in to serves it, with its origin notice; otherwise that Provider's Default
/// Model replaces it. With no Default Model the selection stays.
#[test]
fn a_connection_keeps_a_configured_model_it_serves_and_otherwise_uses_its_default() {
    let notice =
        format!("▎ Using claude-haiku-4-5 (from .ryuzi{MAIN_SEPARATOR}settings.json) · /model");
    let configured = model_row("claude-haiku-4-5 · API Usage Billing");
    // OpenAI does not list it, so its Default Model replaces it.
    let (first, second) = (anthropic().shared(), openai().shared());
    let mut boot = Boot::default();
    let mut screen = shell(
        &mut boot,
        configured_from_project(&[first.clone(), second.clone()]),
    );
    assert_eq!(screen.screen()[2], configured);
    assert_eq!(screen.screen()[5], notice);
    assert!(
        matches!(screen.login_recording("openai"), Login::Replaced { configured, model }
        if configured == "claude-haiku-4-5" && model.id == "openai-default")
    );
    assert_eq!(
        screen.screen()[2],
        model_row("openai-default · API Usage Billing")
    );
    assert_eq!(screen.conversation.startup(), None);
    screen.prompt("Hello.");
    assert_eq!(second.requests()[0].model, "openai-default");
    assert_eq!(first.requests(), []);

    // Anthropic lists it: it stays, with its origin notice, and the prompt goes to it.
    let (first, second) = (listing_haiku_and_sonnet().shared(), openai().shared());
    let mut boot = Boot::default();
    let mut screen = shell(
        &mut boot,
        configured_from_project(&[first.clone(), second.clone()]),
    );
    assert_eq!(screen.login_recording("anthropic"), Login::Kept);
    assert_eq!(screen.screen()[2], configured);
    assert_eq!(screen.screen()[5], notice);
    screen.prompt("Hello.");
    assert_eq!(first.requests()[0].model, "claude-haiku-4-5");
    assert_eq!(second.requests(), []);

    // OpenAI neither lists it nor has a Default Model: the selection stays, still refused.
    let quiet = Recording::new("openai", "OpenAI", &["openai-default"], None).shared();
    let first = listing_haiku_and_sonnet().shared();
    let mut boot = Boot::default();
    let mut screen = shell(
        &mut boot,
        configured_from_project(&[first.clone(), quiet.clone()]),
    );
    assert_eq!(screen.login_recording("openai"), Login::AccessOnly);
    assert_eq!(screen.screen()[2], configured);
    screen.enter("Hello.");
    assert_eq!(
        screen.transcript.last(),
        Some(&result("Hello.", "Not logged in · Please run /login"))
    );
    assert_eq!(quiet.requests(), []);
    assert_eq!(first.requests(), []);
}

/// ADR 0036: a launch whose configured Model names no Model still opens the shell, and a prompt is
/// refused in the resolver's words, naming the Providers, until a Model is selected.
#[test]
fn a_launch_selector_that_names_no_model_opens_the_shell_and_refuses_a_prompt() {
    let launch = |chat: Chat, option: &str| {
        let sources = ModelSources {
            option: Some(option.to_owned()),
            environment: None,
            settings: [None, None, None],
        };
        launched(chat, sources, None, None, saving(None).0)
    };
    // Two connected Providers serve it and none is active yet.
    let first = Recording::new("anthropic", "Anthropic", &["org/model"], None).shared();
    let second = Recording::new("openai", "OpenAI", &["org/model"], None).shared();
    let mut both = chat(&[first.clone(), second.clone()]);
    assert_eq!(both.login_all(), []);
    let mut boot = Boot::default();
    let mut screen = shell(&mut boot, launch(both, "org/model"));
    assert_eq!(screen.screen()[2], view::LOGO[1].trim_end());
    screen.enter("Hello.");
    assert_eq!(
        screen.transcript.last(),
        Some(&result(
            "Hello.",
            "More than one provider offers the model org/model · Name one: anthropic::org/model \
             or openai::org/model"
        ))
    );
    screen.enter("/model openai::org/model");
    screen.prompt("Hello.");
    assert_eq!(second.requests()[0].model, "org/model");
    assert_eq!(first.requests(), []);

    // A Provider that is not one of the chat's.
    let lone = Recording::new("anthropic", "Anthropic", &[], None).shared();
    let mut boot = Boot::default();
    let mut screen = shell(
        &mut boot,
        launch(chat(std::slice::from_ref(&lone)), "nowhere::some-model"),
    );
    assert_eq!(screen.screen()[2], view::LOGO[1].trim_end());
    screen.enter("Hello.");
    assert_eq!(
        screen.transcript.last(),
        Some(&result("Hello.", "Not logged in to provider: nowhere"))
    );
    assert_eq!(lone.requests(), []);

    // Only Providers without access list it: it is shown, and the refusal names them.
    let unread = Chat::new(
        vec![anthropic().shared() as Arc<dyn Provider>, openai().shared()],
        Box::new(Memory::default()),
    );
    let mut boot = Boot::default();
    let mut screen = shell(&mut boot, launch(unread, "claude-haiku-4-5"));
    assert_eq!(
        screen.screen()[2],
        model_row("claude-haiku-4-5 · API Usage Billing")
    );
    screen.enter("Hello.");
    assert_eq!(
        screen.transcript.last(),
        Some(&result(
            "Hello.",
            "No connected provider offers the model claude-haiku-4-5 · Run /login anthropic or \
             /login openai"
        ))
    );
}

#[test]
fn a_model_that_cannot_be_saved_is_set_for_this_session_only() {
    let mut boot = Boot::default();
    let why = "~\\.ryuzi\\settings.json isn't valid JSON";
    let (mut shell, settings) = from_project(&mut boot, Some(why));
    shell.enter("/model claude-sonnet-4-6");
    assert_eq!(saved(&settings), ["claude-sonnet-4-6"]);
    assert_eq!(
        shell.transcript.last(),
        Some(&Entry::Submitted {
            line: "/model claude-sonnet-4-6".into(),
            result: vec![
                format!(
                    "Set model to claude-sonnet-4-6 for this session only · couldn't save it as \
                     your default: {why}"
                ),
                "     .ryuzi\\settings.json pins claude-haiku-4-5 — that applies on restart".into(),
            ],
        })
    );
    assert_eq!(
        shell.screen()[2],
        model_row("claude-sonnet-4-6 · API Usage Billing")
    );
}

#[test]
#[cfg(windows)]
fn an_unsaved_model_names_the_file_and_why() {
    let home = PathBuf::from(r"D:\h");
    let file = home.join(".ryuzi").join("settings.json");
    let invalid = io::Error::new(io::ErrorKind::InvalidData, "not a JSON object");
    assert_eq!(
        unsaved(&invalid, Some(&file), Some(&home)),
        "~\\.ryuzi\\settings.json isn't valid JSON"
    );
    let denied = io::Error::new(io::ErrorKind::PermissionDenied, "access denied");
    assert_eq!(
        unsaved(&denied, Some(&file), None),
        "D:\\h\\.ryuzi\\settings.json can't be written (access denied)"
    );
    assert_eq!(
        unsaved(&invalid, None, None),
        "settings.json isn't valid JSON"
    );
}

/// Waits until the spinner row shows `text`.
fn spinner_shows(shell: &mut Shell, text: &str) {
    shell.wait(|shell| shell.screen()[34].ends_with(text));
}

#[test]
fn a_reply_streams_into_the_spinner_and_is_drawn_once_its_block_ends() {
    let (anthropic, release): (Recording, Sender<()>) = anthropic().gated(&["Hello ", "world."]);
    let anthropic = anthropic.shared();
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(std::slice::from_ref(&anthropic)));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    shell.enter("Say hello.");
    assert!(shell.conversation.busy());
    shell.conversation.freeze_turn_clock();
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Say hello.");
    assert!(screen[34].ends_with(" Working…"), "{:?}", screen[34]);
    assert_eq!(screen[37], "❯\u{a0}");
    // An unsubmitted draft remains editable while the Turn runs.
    for c in "Next.".chars() {
        shell.key(Key::Char(c));
    }
    assert_eq!(shell.screen()[37], "❯\u{a0}Next.");
    for _ in 0..5 {
        shell.key(Key::Backspace);
    }

    // The first part arrives before the last: it shows in the spinner, not as text.
    release.send(()).unwrap();
    spinner_shows(&mut shell, "Working… (0s · ↓ 2 tokens)");
    assert!(!shell.screen().iter().any(|row| row.contains("Hello")));
    release.send(()).unwrap();
    spinner_shows(&mut shell, "Working… (0s · ↓ 3 tokens)");
    assert!(!shell.screen().iter().any(|row| row.contains("Hello")));

    // The block's end draws the reply, while the Turn still runs.
    release.send(()).unwrap();
    shell.wait(|shell| shell.screen()[8] == "● Hello world.");
    assert!(shell.conversation.busy());
    assert_eq!(shell.screen()[7], "");

    // The message's end replaces the spinner with the completion row.
    release.send(()).unwrap();
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Say hello.");
    assert_eq!(screen[8], "● Hello world.");
    assert_eq!(screen[9], "");
    assert_eq!(screen[10], "✻ Worked for 0s · done 1:05 PM");
    assert_eq!(screen[34], "");
    let replies = shell
        .transcript
        .iter()
        .filter(|entry| matches!(entry, Entry::Reply { .. }))
        .count();
    assert_eq!(replies, 1);
    assert_eq!(anthropic.requests().len(), 1);
}

#[test]
fn a_reply_of_two_lines_takes_two_rows() {
    let (anthropic, release) = anthropic().gated(&["Hello\n", "world."]);
    let anthropic = anthropic.shared();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[anthropic])).0);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    shell.enter("Say hello.");
    for _ in 0..4 {
        release.send(()).unwrap();
    }
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[8..=10], ["● Hello", "  world.", ""]);
    assert!(screen[11].starts_with("✻ Worked for "), "{:?}", screen[11]);
}

/// Read in chunk-rh5zq3bb.js (bQt, u$t, X, f$t), not measured. A Model missing
/// from the Provider's catalog cannot replace the launch default.
#[test]
fn reopened_launch_shows_the_option_then_the_last_available_prompt_model_then_settings() {
    let reopened = journal::reopen(vec![
        routed("First."),
        Record::Prompt {
            message: user("Last."),
            model: "anthropic::last".into(),
        },
    ]);
    let route = reopened.route.as_deref();
    for (option, saved, recorded, expected) in [
        (
            Some("anthropic::flag"),
            Some("anthropic::saved"),
            route,
            Some("flag"),
        ),
        (None, Some("anthropic::saved"), route, Some("last")),
        (
            None,
            Some("anthropic::saved"),
            Some("anthropic::removed"),
            Some("saved"),
        ),
        (None, None, route, Some("last")),
        (None, None, Some("anthropic::removed"), None),
        (None, None, Some("missing::last"), None),
        (None, None, Some("opencode-free::last"), None),
    ] {
        let provider = Recording::new("anthropic", "Anthropic", &["flag", "saved", "last"], None);
        let mut chat = chat(&[provider.shared()]);
        assert!(chat.login_all().is_empty());
        let sources = ModelSources {
            option: option.map(str::to_owned),
            environment: None,
            settings: [None, None, saved.map(str::to_owned)],
        };
        let conversation = launched(chat, sources, None, recorded, saving(None).0);
        let mut boot = Boot::default();
        let shell = shell(&mut boot, conversation);
        let header = match expected {
            Some(id) => model_row(&format!("{id} · API Usage Billing")),
            None => view::LOGO[1].trim_end().to_owned(),
        };
        assert_eq!(shell.screen()[2], header);
    }
}

/// A Provider without a Default Model whose catalog lists two Models.
fn listing_haiku_and_sonnet() -> Recording {
    Recording::new(
        "anthropic",
        "Anthropic",
        &["claude-haiku-4-5", "claude-sonnet-4-6"],
        None,
    )
}

/// A shell whose Active Model came from the project settings file, which pins it, and whose saves
/// fail with `failure` when there is one.
fn from_project<'a>(boot: &'a mut Boot, failure: Option<&'static str>) -> (Shell<'a>, Saved) {
    let anthropic = listing_haiku_and_sonnet();
    let mut chat = chat(&[anthropic.shared()]);
    chat.login("anthropic").unwrap();
    chat.choose("claude-haiku-4-5").unwrap();
    let pin = Pin {
        file: ".ryuzi\\settings.json".into(),
        model: "claude-haiku-4-5".into(),
    };
    let (save, saved) = saving(failure);
    let conversation =
        Conversation::new(chat, Some(pin), save).with_origin(".ryuzi\\settings.json");
    (shell(boot, conversation), saved)
}

#[test]
fn unbound_inherited_history_requires_consent_even_on_the_same_provider() {
    let mut boot = Boot::default();
    let (shell, _) = from_project(&mut boot, None);
    let reopened = journal::reopen(vec![routed("Inherited prompt.")]);
    assert_eq!(
        shell.conversation.transfer_target(&reopened),
        Some("anthropic")
    );
    assert_eq!(
        shell.conversation.transfer_target(&Reopened::default()),
        None
    );
}

#[test]
fn classic_shows_a_compacted_summary_only_in_detail_view() {
    let mut boot = Boot::default();
    let (mut shell, _) = from_project(&mut boot, None);
    shell.transcript.push(Entry::Summary("Prior work.".into()));
    for show in [false, true, false] {
        let (_, frame) = shell.frame(None, WIDTH, 40);
        let rows = view::classic_frame(WIDTH, 40, &frame);
        assert_eq!(rows.iter().any(|row| row.contains("Prior work.")), show);
        let label = rows.iter().position(|row| row == "● Compact summary");
        assert_eq!(label.is_some(), show, "{rows:#?}");
        if let Some(at) = label {
            assert_eq!(rows[at + 1], "  ⎿ \u{a0}Prior work.");
        }
        shell.key(Key::CtrlO);
    }
}

/// The summary of a /rewind has the label of its own entry above it and no other.
#[test]
fn a_rewind_summary_keeps_its_rows_in_the_detailed_transcript() {
    let mut boot = Boot::default();
    let (mut shell, _) = from_project(&mut boot, None);
    let title = "● Summarized conversation";
    shell.transcript.push(Entry::Rows(vec![title.into()]));
    shell
        .transcript
        .push(Entry::Summarized("Prior work.".into()));
    shell.key(Key::CtrlO);
    let (_, frame) = shell.frame(None, WIDTH, 40);
    for rows in [view::classic_frame(WIDTH, 40, &frame), shell.screen()] {
        let at = rows.iter().position(|row| row == title).unwrap();
        assert_eq!(rows[at + 1..at + 3], ["", "Prior work."], "{rows:#?}");
    }
}

#[test]
fn only_an_explicit_export_choice_requests_the_clipboard() {
    let mut dialog = export::Dialog::new("/export".into(), &[], &Default::default());
    assert!(matches!(
        dialog.input(Input::Key(Key::Enter), Path::new(".")),
        Some(export::Choice::Clipboard)
    ));
    let mut cancelled = export::Dialog::new("/export".into(), &[], &Default::default());
    assert!(matches!(
        cancelled.input(Input::Key(Key::Esc), Path::new(".")),
        Some(export::Choice::Result(result)) if result == "Export cancelled"
    ));
}

#[test]
fn clipboard_and_file_share_the_same_redacted_transcript() {
    let scratch = Scratch::new("export-paths");
    let target = scratch.0.join("subdirectory").join("notes.md");
    let mut boot = Boot::default();
    let (mut shell, _) = from_project(&mut boot, None);
    let token = format!("xoxb-{}", "a".repeat(24));
    shell
        .transcript
        .push(Entry::reply(format!("Before\t{token} after.")));
    shell.export_to(&target, false).unwrap();
    let mut clipboard = String::new();
    shell.export_clipboard("/export".into(), |text| {
        clipboard = text.to_owned();
        Ok(())
    });
    // As drawn (fixtures/sessions/clear-and-export-120x40.json, exportFiles.rendering; a tab
    // moves to the next multiple of 8 cells, fixtures/terminal/reply-wrap-and-markdown.json):
    // "Before" takes two blanks, and the token is masked.
    assert!(clipboard.contains("Before  <token> after."));
    assert!(!clipboard.contains(&token));
    assert_eq!(clipboard, std::fs::read_to_string(&target).unwrap());
    let again = shell.export_to(&target, false).unwrap_err();
    assert_eq!(again.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(clipboard, std::fs::read_to_string(&target).unwrap());
}

#[test]
fn export_masks_additional_service_tokens() {
    for marker in [
        "xoxb-",
        "https://hooks.slack.com/services/",
        "sq0atp-",
        "EAA",
    ] {
        let token = format!("{marker}{}", "a".repeat(50));
        assert_eq!(
            view::export_text(&format!("Before {token}. After."), &Default::default()),
            "Before <token>. After."
        );
    }
    assert_eq!(
        view::export_text("Slack bot tokens start with xoxb-.", &Default::default()),
        "Slack bot tokens start with xoxb-."
    );
    assert_eq!(
        view::export_text("/export notes-xoxb-.txt", &Default::default()),
        "/export notes-xoxb-.txt"
    );
}

#[test]
fn export_keeps_dotted_identifiers_and_masks_web_tokens() {
    let mask = Default::default();
    for text in [
        "key_management_service.encryption_keys.rotation_policy",
        "money_transfer_service.process_payment.validate_amount",
        "library.eyewitness_reports.editorial_reviews.process_records",
        "service.eyecare_team.encryption_keys.rotation_policy",
        "eyecare_team.encryption_keys.rotation_policy",
        "service.eyJSONParser.encryption_keys.rotation_policy",
        "library.eyJournal_reports.editorial_reviews.process_records",
    ] {
        assert_eq!(view::export_text(text, &mask), text);
    }
    let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJmaXh0dXJlIn0.fixtureSignature";
    assert_eq!(
        view::export_text(&format!("Before {jwt}. After."), &mask),
        "Before <jwt>. After."
    );
    assert_eq!(view::export_text(&format!("id-{jwt}"), &mask), "id-<jwt>");
    let spaced = "eyAiYWxnIjogIkhTMjU2IiB9.eyJzdWIiOiJmaXh0dXJlIn0.fixtureSignature";
    assert_eq!(view::export_text(spaced, &mask), "<jwt>");
    let two_parts = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJmaXh0dXJlIn0";
    assert_eq!(
        view::export_text(&format!("Before {two_parts}. After."), &mask),
        "Before <token>. After."
    );
}

#[test]
fn export_keeps_prose_about_bearer_and_basic() {
    let mask = Default::default();
    for text in [
        "Bonds are bearer instruments.",
        "Mode: basic settings",
        "Mode: Basic configuration2026",
        "Authorization: the gateway checks each request.",
        "- Authorization: none",
        "Authorization: Digest is weaker than Bearer over TLS.",
        "Authorization: see section 2 of the guide.",
    ] {
        assert_eq!(view::export_text(text, &mask), text);
    }
}

#[test]
fn empty_authorization_values_do_not_consume_the_following_line() {
    let mask = Default::default();
    for text in [
        "Authorization: Bearer\nThe response is empty.",
        "Proxy-Authorization: Basic\nThe response is empty.",
    ] {
        assert_eq!(view::export_text(text, &mask), text);
    }
}

#[test]
fn export_masks_header_values_with_or_without_json_whitespace() {
    let mask = Default::default();
    for (text, expected) in [
        (
            r#"curl -H "Authorization: Bearer abcdefgh""#,
            r#"curl -H "Authorization: Bearer <token>""#,
        ),
        (
            r#"{"authorization":"bearer abcdefgh"}"#,
            r#"{"authorization":"bearer <token>"}"#,
        ),
        (
            r#"{"Authorization": "Bearer abcdefgh"}"#,
            r#"{"Authorization": "Bearer <token>"}"#,
        ),
        (
            r#"{"Proxy-Authorization" : "Basic dXNlcjpwYXNz"}"#,
            r#"{"Proxy-Authorization" : "Basic <token>"}"#,
        ),
        (
            "Authorization: Token example1234",
            "Authorization: Token <token>",
        ),
        ("Authorization: example1234", "Authorization: <token>"),
        (
            "Authorization: Digest username=\"fixture\", response=\"example\"\nNext line.",
            "Authorization: Digest <token>\nNext line.",
        ),
        (
            r#"curl -H 'Authorization: Digest username="fixture", response="example"' path"#,
            r#"curl -H 'Authorization: Digest <token>' path"#,
        ),
        (
            r#"{"Authorization": "Digest username=\"fixture\", response=\"example\"", "ok":true}"#,
            r#"{"Authorization": "Digest <token>", "ok":true}"#,
        ),
        (
            "Proxy-Authorization: Basic dXNlcjpwYXNz",
            "Proxy-Authorization: Basic <token>",
        ),
        (
            "Before Bearer PROBE0FAKE0TOKEN00, after.",
            "Before Bearer <token>, after.",
        ),
        // Outside an authorization field, the value's own shape is the evidence.
        (
            r#"curl -H "X-Upstream-Authorization: Basic Zml4dHVyZTpwcm9iZQ==" path"#,
            r#"curl -H "X-Upstream-Authorization: Basic <token>" path"#,
        ),
        (
            r#"export UPSTREAM="basic dXNlcjpwYXNz""#,
            r#"export UPSTREAM="basic <token>""#,
        ),
        (
            "X-Api-Auth: Bearer PROBE0FAKE00",
            "X-Api-Auth: Bearer <token>",
        ),
        (
            "Authorization: ApiKey fixture1234",
            "Authorization: ApiKey <token>",
        ),
    ] {
        assert_eq!(view::export_text(text, &mask), expected);
    }
}

/// The export is the transcript as drawn (fixtures/sessions/clear-and-export-120x40.json,
/// exportFiles.rendering). A tab inside a line takes the width the screen gives it: it moves to
/// the next multiple of 8 cells from the text's first column
/// (fixtures/terminal/reply-wrap-and-markdown.json). Terminal controls are not drawn.
#[test]
fn export_draws_a_tab_as_the_screen_does_and_drops_terminal_controls() {
    let entries = [Entry::reply("Name\tValue\x07\nBefore\x1bAfter".into())];
    let exported = view::export("workspace", None, &entries, &Default::default());
    assert!(exported.contains("● Name    Value"), "{exported:?}");
    assert!(exported.contains("  BeforeAfter"), "{exported:?}");
    assert!(!exported.contains(['\x07', '\x1b']));
}

#[test]
fn export_result_wraps_at_eighty_columns() {
    for width in 40..=45 {
        let workspace = format!(r"D:\{}", "w".repeat(width - 3));
        let file = format!(r"{workspace}\conv.txt");
        let row = format!("Conversation exported to {file}");
        let steps = [Entry::Submitted {
            line: "/export conv".into(),
            result: vec![row],
        }];
        let exported = view::export(&workspace, None, &steps, &Default::default());
        let actual = exported.split_once("❯ /export conv\n").unwrap().1;
        let expected = if width <= 41 {
            format!("  ⎿ \u{a0}Conversation exported to {file}")
        } else {
            format!("  ⎿ \u{a0}Conversation exported to\n     {file}")
        };
        assert_eq!(actual, expected, "workspace length {width}");
    }
}

#[test]
fn the_model_origin_shows_under_the_header_and_in_the_detailed_transcript() {
    let mut boot = Boot::default();
    let (mut shell, _) = from_project(&mut boot, None);
    let notice = "▎ Using claude-haiku-4-5 (from .ryuzi\\settings.json) · /model";
    let screen = shell.screen();
    assert_eq!(screen[2], model_row("claude-haiku-4-5 · API Usage Billing"));
    assert_eq!(screen[4], "");
    assert_eq!(screen[5], notice);
    assert_eq!(screen[36], "─".repeat(WIDTH));
    assert_eq!(screen[37], "❯\u{a0}");
    // Ctrl+O shows the detailed transcript in the composer's place, and toggles back.
    assert!(shell.key(Key::CtrlO).is_empty());
    let detailed = shell.screen();
    assert_eq!(detailed[5], notice);
    assert_eq!(detailed[36], "");
    assert_eq!(detailed[37], "");
    assert_eq!(detailed[38], "─".repeat(WIDTH));
    assert_eq!(detailed[39], view::DETAILED_FOOTER);
    shell.key(Key::Char('x'));
    assert_eq!(shell.screen(), detailed);
    shell.key(Key::CtrlO);
    assert_eq!(shell.screen(), screen);
}

#[test]
fn a_model_set_over_a_pinned_one_names_the_pin_and_ends_the_origin_notice() {
    let mut boot = Boot::default();
    let (mut shell, settings) = from_project(&mut boot, None);
    assert_eq!(
        shell.enter("/model claude-sonnet-4-6"),
        [Effect::History("/model claude-sonnet-4-6".into())]
    );
    assert_eq!(saved(&settings), ["claude-sonnet-4-6"]);
    assert_eq!(
        shell.rows(2, 8),
        [
            model_row("claude-sonnet-4-6 · API Usage Billing"),
            format!("{} ~\\workspace", view::LOGO[2]),
            String::new(),
            String::new(),
            "❯ /model claude-sonnet-4-6".to_owned(),
            "  ⎿ \u{a0}Set model to claude-sonnet-4-6 and saved as your default for new sessions"
                .to_owned(),
            "          .ryuzi\\settings.json pins claude-haiku-4-5 — that applies on restart"
                .to_owned(),
        ]
    );
    // The pinned Model again names no pin.
    shell.enter("/model claude-haiku-4-5");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/model claude-haiku-4-5",
            "Set model to claude-haiku-4-5 and saved as your default for new sessions"
        ))
    );
}

#[test]
fn without_an_origin_there_is_no_notice_under_the_header() {
    let anthropic = listing_haiku_and_sonnet();
    let mut chat = chat(&[anthropic.shared()]);
    chat.login("anthropic").unwrap();
    chat.choose("claude-haiku-4-5").unwrap();
    let mut boot = Boot::default();
    let shell = shell(&mut boot, talk(chat).0);
    let screen = shell.screen();
    assert_eq!(screen[2], model_row("claude-haiku-4-5 · API Usage Billing"));
    assert!(screen[4..36].iter().all(String::is_empty), "{screen:#?}");
}

/// A chat with `providers` over `store`.
fn chat_over(providers: &[Arc<Recording>], store: Box<dyn CredentialStore>) -> Chat {
    let providers = providers
        .iter()
        .map(|provider| provider.clone() as Arc<dyn Provider>)
        .collect();
    Chat::new(providers, store)
}

/// What a test may never find on screen, in the transcript or in the composer's history: the
/// key, its first or last 20 characters, or its last 8.
fn assert_no_key(shell: &Shell, effects: &[Effect], key: &str) {
    let n = key.len();
    let parts = [key, &key[..20], &key[n - 20..], &key[n - 8..]];
    let screen = shell.screen().join("\n");
    let transcript = format!("{:?}", shell.transcript);
    let history = format!("{effects:?}");
    for part in parts {
        assert!(!screen.contains(part), "{part} on screen:\n{screen}");
        assert!(!transcript.contains(part), "{part} in {transcript}");
        assert!(!history.contains(part), "{part} in {history}");
    }
}

/// The Provider panel's first screen: bare /login lists the build's Providers in the pattern of
/// the comparator's login-method menu (fixtures/access/login-menu-cancel-120x40.json) with
/// Ryuzi's own Provider rows and states (DECISIONS.md section 1). It replaces the composer and
/// its footer from the bottom; the first Provider is focused; Up and Down wrap; Esc closes it
/// with 'Login interrupted' after the command's echo, and nothing is logged in, saved or sent.
#[test]
fn bare_login_lists_the_providers_and_esc_interrupts_it() {
    let anthropic = anthropic().shared();
    let openai = openai().shared();
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat_over(
        &[anthropic.clone(), openai.clone()],
        Box::new(Memory::default()),
    ));
    let mut shell = shell(&mut boot, conversation);
    let effects = shell.enter("/login");
    assert!(
        matches!(&effects[..], [Effect::History(line)] if line.text() == "/login"),
        "{effects:?}"
    );
    let menu = |first: char, second: char, third: char| {
        vec![
            "▔".repeat(WIDTH),
            "  Login".to_owned(),
            String::new(),
            if cfg!(target_os = "macos") {
                "  Ryuzi adds access to one provider at a time. Your macOS Keychain protects saved keys."
            } else {
                "  Ryuzi adds access to one provider at a time. A key you enter is saved for this \
                 Windows account only."
            }.to_owned(),
            String::new(),
            "  Select a provider:".to_owned(),
            String::new(),
            format!("  {first} 1. Anthropic · Not signed in · 0 saved"),
            format!("  {second} 2. OpenAI · Not signed in · 0 saved"),
            format!("  {third} 3. OpenCode Free · Public catalog · 0 saved"),
            String::new(),
            "  Esc to cancel".to_owned(),
        ]
        .into_iter()
        .map(|row| row.trim_end().to_owned())
        .collect::<Vec<_>>()
    };
    assert_eq!(shell.rows(28, 39), menu('❯', ' ', ' '));
    shell.key(Key::Down);
    assert_eq!(shell.rows(28, 39), menu(' ', '❯', ' '));
    shell.key(Key::Down);
    assert_eq!(shell.rows(28, 39), menu(' ', ' ', '❯'));
    shell.key(Key::Down);
    assert_eq!(shell.rows(28, 39), menu('❯', ' ', ' '), "Down wraps");
    shell.key(Key::Up);
    assert_eq!(shell.rows(28, 39), menu(' ', ' ', '❯'), "Up wraps");
    shell.key(Key::Up);
    // A paste does not reach the hidden draft.
    shell.input(Input::Paste("text".into()), Instant::now(), WIDTH, HEIGHT);
    assert!(shell.key(Key::Esc).is_empty());
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/login", "Login interrupted"))
    );
    assert_eq!(
        shell.rows(5, 7),
        ["", "❯ /login", "  ⎿ \u{a0}Login interrupted"]
    );
    assert_eq!(shell.screen()[37], "❯\u{a0}");
    assert_eq!(anthropic.logins(), Vec::<String>::new());
    assert_eq!(openai.logins(), Vec::<String>::new());
    assert_eq!(shell.conversation.access_sources(), [false, false]);
}

/// /login with a Provider and label asks for its key with the input masked. Enter
/// saves it, then logs in; the key never reaches the screen, the transcript or the prompt
/// history. Choosing a Provider in the menu does the same.
#[test]
fn a_key_entered_at_login_is_masked_saved_and_used() {
    const KEY: &str = "sk-test-p07-entered-key-NOT-REAL-0123456789abcdefghij";
    let anthropic = anthropic().shared();
    let openai = openai().shared();
    let scratch = Scratch::new("tui-login-key");
    let file = scratch.0.join(credentials::FILE);
    let store = Box::new(Protected::at(Some(file.clone()), Scrambling));
    let mut boot = Boot::default();
    let (mut conversation, _) = talk(chat_over(&[anthropic.clone(), openai.clone()], store));
    conversation.use_sign_in_file(file.clone());
    let mut shell = shell(&mut boot, conversation);
    let mut effects = shell.enter("/login openai default");
    let panel = |dots: &str| {
        vec![
            "▔".repeat(WIDTH),
            "  Log in to OpenAI (default)".to_owned(),
            String::new(),
            if cfg!(target_os = "macos") {
                "  Paste your OpenAI (default) API key and press Enter. Your macOS Keychain protects saved keys."
            } else {
                "  Paste your OpenAI (default) API key and press Enter. It is saved for this Windows account \
                 only."
            }.to_owned(),
            String::new(),
            format!("  ❯ {dots}").trim_end().to_owned(),
            String::new(),
            "  Enter to save · Esc to cancel".to_owned(),
        ]
    };
    assert_eq!(shell.rows(32, 39), panel(""));
    effects.extend(shell.input(
        Input::Paste(format!("  {}", &KEY[..30])),
        Instant::now(),
        WIDTH,
        HEIGHT,
    ));
    for c in KEY[30..].chars() {
        effects.extend(shell.key(Key::Char(c)));
    }
    effects.extend(shell.key(Key::Char('x')));
    effects.extend(shell.key(Key::Backspace));
    assert_eq!(shell.rows(32, 39), panel(&"•".repeat(KEY.len() + 2)));
    assert_no_key(&shell, &effects, KEY);
    effects.extend(shell.key(Key::Enter));
    assert_eq!(
        shell.transcript.last(),
        Some(&Entry::Submitted {
            line: "/login openai default".into(),
            result: vec!["Saved openai account default. Using it for this Session.".into(),],
        })
    );
    assert_no_key(&shell, &effects, KEY);
    assert_eq!(openai.logins(), [KEY]);
    shell.key(Key::Esc);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains(KEY) && !text.contains(&KEY[KEY.len() - 20..]));
    shell.prompt("Hello.");
    assert_eq!(openai.keys(), [KEY]);

    // The panel's choice of a Provider without saved access opens its methods, then its label
    // and key screens; Esc goes back one screen at a time (DECISIONS.md section 1). The saved
    // key stays.
    shell.enter("/login");
    shell.key(Key::Char('1'));
    assert!(shell
        .screen()
        .iter()
        .any(|row| row == "  Sign in to Anthropic"));
    shell.key(Key::Down);
    shell.key(Key::Enter);
    for c in "trial".chars() {
        shell.key(Key::Char(c));
    }
    shell.key(Key::Enter);
    let rows = shell.conversation.panel(WIDTH).unwrap();
    assert!(
        rows.iter().any(|row| row == "  Anthropic key for trial"),
        "{rows:#?}"
    );
    shell.key(Key::Esc);
    assert!(shell
        .screen()
        .iter()
        .any(|row| row == "  Name this account"));
    shell.key(Key::Esc);
    assert!(shell
        .screen()
        .iter()
        .any(|row| row == "  Sign in to Anthropic"));
    shell.key(Key::Esc);
    assert!(shell
        .screen()
        .iter()
        .any(|row| row == "  Select a provider:"));
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/login", "Login interrupted"))
    );
    assert_eq!(anthropic.logins(), Vec::<String>::new());
    assert_eq!(shell.conversation.access_sources(), [false, true]);
    // A Provider with saved access opens its saved accounts.
    shell.enter("/login");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    let rows = shell.conversation.panel(WIDTH).unwrap();
    assert!(rows.iter().any(|row| row == "  OpenAI accounts"));
    assert!(rows
        .iter()
        .any(|row| row.contains("default") && row.contains("API key")));
    assert!(rows.last().unwrap().ends_with("Esc to go back"));
    shell.key(Key::Esc);
    assert!(shell
        .screen()
        .iter()
        .any(|row| row == "  Select a provider:"));
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/login", "Login interrupted"))
    );
}

/// The missing profile is reported before any connection. Protection failures
/// are covered by the credential store and Chat tests.
#[test]
fn a_key_that_cannot_be_saved_is_reported_and_nothing_changes() {
    const KEY: &str = "synthetic-unsaved-account-01234567890123456789";
    let openai = openai().shared();
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat_over(
        std::slice::from_ref(&openai),
        Box::new(Memory::default()),
    ));
    let mut shell = shell(&mut boot, conversation);
    let mut effects = shell.enter("/login openai default");
    effects.extend(shell.input(Input::Paste(KEY.into()), Instant::now(), WIDTH, HEIGHT));
    effects.extend(shell.key(Key::Enter));
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/login openai default",
            "no profile folder to save it in"
        ))
    );
    assert_no_key(&shell, &effects, KEY);
    assert_eq!(openai.logins(), Vec::<String>::new());
    assert_eq!(shell.screen()[2], view::LOGO[1].trim_end());
    shell.enter("Hello.");
    assert_eq!(openai.requests(), []);
}

/// A save that fails on the file, here a folder in its place, names the file in a result row
/// longer than the screen: it wraps five cells in, as the comparator wraps a long result, so the
/// reason is shown whole. The folder is left as it was.
#[test]
fn a_save_failure_naming_a_long_path_is_shown_whole() {
    const KEY: &str = "sk-test-p07-unsaved-key-NOT-REAL-0123456789abcdefghij";
    let openai = openai().shared();
    let scratch = Scratch::new("tui-login-unsaved");
    let data = scratch
        .0
        .join("a-data-directory-whose-path-runs-past-the-right-edge");
    let file = data.join(credentials::FILE);
    std::fs::create_dir_all(&file).unwrap();
    let why = std::fs::read(&file).unwrap_err();
    let store = Box::new(Protected::at(Some(file.clone()), Scrambling));
    let mut boot = Boot::default();
    let (mut conversation, _) = talk(chat_over(std::slice::from_ref(&openai), store));
    conversation.use_sign_in_file(file.clone());
    let mut shell = shell(&mut boot, conversation);
    let mut effects = shell.enter("/login openai default");
    effects.extend(shell.input(Input::Paste(KEY.into()), Instant::now(), WIDTH, HEIGHT));
    effects.extend(shell.key(Key::Enter));
    let text = format!("{}: {why}", file.display());
    assert!(text.chars().count() > WIDTH, "{text}");
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/login openai default", &text))
    );

    let screen = shell.screen();
    let echo = screen
        .iter()
        .position(|row| row == "❯ /login openai default")
        .unwrap();
    let rows: Vec<&String> = screen[echo + 1..]
        .iter()
        .take_while(|row| !row.is_empty())
        .collect();
    assert!(rows.len() > 1, "{screen:#?}");
    let mut shown = String::new();
    for (index, row) in rows.iter().enumerate() {
        let prefix = if index == 0 { "  ⎿ \u{a0}" } else { "     " };
        let body = row.strip_prefix(prefix).expect(row);
        assert!(!body.starts_with(' '), "{row:?}");
        shown.push_str(body);
    }
    // Every character is on screen; where the rows break depends on the scratch path (the
    // breaks themselves are view.rs's tests).
    let unspaced = |text: &str| text.split_whitespace().collect::<String>();
    assert_eq!(unspaced(&shown), unspaced(&text));

    assert_no_key(&shell, &effects, KEY);
    assert!(file.is_dir());
    assert_eq!(std::fs::read_dir(&file).unwrap().count(), 0);
    assert_eq!(std::fs::read_dir(&data).unwrap().count(), 1);
    assert_eq!(openai.logins(), Vec::<String>::new());
    assert_eq!(shell.screen()[2], view::LOGO[1].trim_end());
    shell.enter("Hello.");
    assert_eq!(openai.requests(), []);
}

/// /logout removes one Provider's saved key and keeps the other's; a model there is unset and the
/// history stays (path).
#[test]
fn logout_removes_one_saved_key_and_keeps_the_other() {
    let anthropic = anthropic().shared();
    let openai = openai().shared();
    let scratch = Scratch::new("tui-logout");
    let file = scratch.0.join(credentials::FILE);
    let mut store = Protected::at(Some(file.clone()), Scrambling);
    store
        .save("anthropic", &Credential::api_key(ANTHROPIC_KEY))
        .unwrap();
    store
        .save("openai", &Credential::api_key(OPENAI_KEY))
        .unwrap();
    let mut chat = chat_over(&[anthropic.clone(), openai.clone()], Box::new(store));
    assert_eq!(chat.login_all(), []);
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat);
    let mut shell = shell(&mut boot, conversation);
    shell.prompt("First prompt.");
    shell.enter("/logout anthropic");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/logout anthropic",
            "Successfully logged out from your Anthropic account."
        ))
    );
    assert_eq!(shell.screen()[2], view::LOGO[1].trim_end());
    assert_eq!(shell.conversation.access_sources(), [false, true]);
    let reopened = Protected::at(Some(file), Scrambling);
    assert_eq!(reopened.load("anthropic"), Ok(None));
    let credential = reopened.load("openai").unwrap().unwrap();
    assert_eq!(credential.secret(), OPENAI_KEY);
    assert!(credential.revision.is_some());
    assert_eq!(anthropic.keys(), [ANTHROPIC_KEY]);
}

/// ADR 0035: bare /logout disconnects the Provider of the Active Model and says which; the other
/// Provider keeps its access, the transcript stays, and the next prompt has no Model to go to.
#[test]
fn a_bare_logout_disconnects_the_active_provider_and_keeps_the_history() {
    let anthropic = anthropic().shared();
    let openai = openai().shared();
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[anthropic.clone(), openai.clone()]));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.login_recording("openai");
    shell.prompt("First prompt.");
    assert!(shell
        .enter("/logout")
        .contains(&Effect::History("/logout".into())));
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/logout",
            "Successfully logged out from your Anthropic account."
        ))
    );
    assert_eq!(shell.screen()[2], view::LOGO[1].trim_end());
    assert_eq!(shell.conversation.access_sources(), [false, true]);
    assert!(shell.screen().iter().any(|row| row == "❯ First prompt."));
    shell.enter("Second prompt.");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "Second prompt.",
            "No model selected · Run /model to choose one"
        ))
    );
    assert_eq!(anthropic.requests().len(), 1);
    assert_eq!(openai.requests(), []);
}

/// ADR 0035's owner edit: with several Providers connected and none active, bare /logout
/// disconnects nothing and lists them, each with its ID, with the forms that name one. The
/// proposed rules follow: one connected Provider counts as active, and with none connected the
/// first Provider does, as the single Provider of a one-Provider build does.
#[test]
fn a_bare_logout_with_no_active_provider_lists_the_connected_ones() {
    let quiet = |id: &'static str, name| Recording::new(id, name, &["shared"], None).shared();
    let mut boot = Boot::default();
    let providers = [quiet("anthropic", "Anthropic"), quiet("openai", "OpenAI")];
    let (conversation, _) = talk(chat(&providers));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.login_recording("openai");
    shell.enter("/logout");
    let rows = [
        "Several providers are connected and none is active, so none was logged out:",
        "Anthropic (anthropic)",
        "OpenAI (openai)",
        "Use ryuzi auth logout <provider-id> or /logout <provider-id> to log out of one.",
    ];
    assert_eq!(
        shell.transcript.last(),
        Some(&Entry::Submitted {
            line: "/logout".into(),
            result: rows.map(String::from).to_vec(),
        })
    );
    assert_eq!(shell.conversation.access_sources(), [true, true]);
    let screen = shell.screen();
    let echo = screen.iter().rposition(|row| row == "❯ /logout").unwrap();
    assert_eq!(
        screen[echo + 1..echo + 5],
        [
            format!("  ⎿ \u{a0}{}", rows[0]),
            format!("     {}", rows[1]),
            format!("     {}", rows[2]),
            format!("     {}", rows[3]),
        ]
    );

    shell.enter("/logout openai");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/logout openai",
            "Successfully logged out from your OpenAI account."
        ))
    );
    assert_eq!(shell.conversation.access_sources(), [true, false]);
    shell.enter("/logout");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/logout",
            "Successfully logged out from your Anthropic account."
        ))
    );
    shell.enter("/logout");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/logout",
            "Successfully logged out from your Anthropic account."
        ))
    );
    assert_eq!(shell.conversation.access_sources(), [false, false]);
}

/// A shell logged in to a Provider that answers the n-th prompt with `replies[n - 1]`.
fn answering<'a>(boot: &'a mut Boot, replies: &[&str]) -> Shell<'a> {
    let anthropic = anthropic().replying(replies).shared();
    let mut shell = shell(boot, talk(chat(&[anthropic])).0);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    shell
}

/// The reply of fixtures/terminal/reply-rendering-120x40.json's markdown variant (evidence
/// ee1ce2ba-7464-47d5-aa8a-35a88bf3bb91, sse/markdown.sse).
const MARKDOWN: &str = "# Release notes\n\nHere is **bold text**, *italic text* and `inline \
                        code` in one line.\n\n## Lists\n\n- First bullet\n- Second bullet with \
                        **bold**\n  - Nested bullet\n\n1. First step\n2. Second step\n3. Third \
                        step\n\n```python\ndef greet(name):\n    return f\"Hello, {name}!\"\n```\n\n\
                        | Name | Value |\n| --- | --- |\n| alpha | 1 |\n| beta | 22 |\n\nSee [the \
                        docs](https://example.com/docs) for more.";

/// The markdown reply's rows as the comparator draws them without colors.
const MARKDOWN_ROWS: [&str; 26] = [
    "● Release notes",
    "",
    "  Here is bold text, italic text and inline code in one line.",
    "",
    "  Lists",
    "",
    "  - First bullet",
    "  - Second bullet with bold",
    "    - Nested bullet",
    "",
    "  1. First step",
    "  2. Second step",
    "  3. Third step",
    "",
    "  def greet(name):",
    "      return f\"Hello, {name}!\"",
    "",
    "  ┌───────┬───────┐",
    "  │ Name  │ Value │",
    "  ├───────┼───────┤",
    "  │ alpha │ 1     │",
    "  ├───────┼───────┤",
    "  │ beta  │ 22    │",
    "  └───────┴───────┘",
    "",
    "  See the docs for more.",
];

/// `row` with the scroll pill over it, its text from column `(width - 27) / 2 + 1`.
fn with_pill(row: &str, width: usize) -> String {
    let column = (width - 27) / 2 + 1;
    format!("{row:<column$}Jump to bottom (ctrl+End) ↓")
}

// transcript-keys-120x40.json. The detailed viewport has 37 rows above the footer gap.
#[test]
fn transcript_keys_detailed_ranges() {
    let mut boot = Boot::default();
    let reply = (1..=120)
        .map(|n| format!("Line{n:03}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut shell = answering(&mut boot, &[&reply]);
    shell.prompt("Number the lines.");
    shell.key(Key::CtrlO);
    for (key, first, last) in [
        (Key::Up, 85, ""),
        (Key::Char('k'), 84, "  Line120"),
        (Key::CtrlP, 83, "  Line119"),
        (Key::Down, 84, "  Line120"),
        (Key::Char('j'), 85, ""),
        (Key::CtrlN, 86, "✻ "),
        (Key::CtrlU, 68, "  Line104"),
        (Key::CtrlB, 32, "  Line068"),
        (Key::CtrlD, 50, "  Line086"),
        (Key::Char(' '), 86, "✻ "),
        (Key::Char('b'), 50, "  Line086"),
        (Key::Home, 0, "  Line028"),
        (Key::Up, 0, "  Line028"),
        (Key::Char('G'), 86, "✻ "),
        (Key::Char('g'), 0, "  Line028"),
        (Key::End, 86, "✻ "),
        (Key::Down, 86, "✻ "),
    ] {
        shell.key(key);
        let rows = shell.screen();
        if first == 0 {
            assert_eq!(rows[0], "");
            assert_eq!(rows[9], "● Line001");
        } else {
            assert_eq!(rows[0], format!("  Line{first:03}"), "{key:?}");
        }
        if last == "✻ " {
            assert!(rows[36].starts_with(last));
        } else {
            assert_eq!(rows[36], last, "{key:?}");
        }
        assert_eq!(rows[37], "");
    }
}

#[test]
fn transcript_keys_scroll_to_header() {
    let mut boot = Boot::default();
    let mut shell = answering(&mut boot, &[MARKDOWN]);
    let header = shell.screen()[1].clone();
    shell.prompt("Show the release notes.");
    shell.key(Key::CtrlHome);
    assert_eq!(shell.screen()[1], header);
    assert!(shell.screen()[34].contains("Jump to bottom"));
}

/// The rows of the transcript a fullscreen frame of `width` x `height` shows above the notice
/// row, as fixtures/terminal/reply-rendering-120x40.json lays them out: a blank row, the header,
/// a blank row, then each entry after a blank row.
fn content(shell: &Shell, width: usize, height: usize) -> Vec<String> {
    let screen = shell.screen_at(width, height);
    screen[..height - 5].to_vec()
}

/// fixtures/terminal/reply-rendering-120x40.json, markdown: the reply is drawn with its markdown
/// rendered once its block stops; PageUp shows the rows above by half the transcript area, at
/// most up to its top, with the pill on the area's last row; PageDown goes back down by as much
/// and Ctrl+End to the bottom.
#[test]
fn a_markdown_reply_is_drawn_rendered_and_pages_up_at_120x40() {
    let mut boot = Boot::default();
    let mut shell = answering(&mut boot, &[MARKDOWN]);
    let header = shell.screen()[1..=3].to_vec();
    shell.prompt("Show the release notes.");
    let bottom = shell.screen();
    assert_eq!(bottom[..3], header[..]);
    assert_eq!(bottom[3..=6], ["", "", "❯ Show the release notes.", ""]);
    assert_eq!(bottom[7..=32], MARKDOWN_ROWS);
    assert_eq!(bottom[33], "");
    assert!(bottom[34].starts_with("✻ Worked for "), "{:?}", bottom[34]);
    assert_eq!(bottom[35], "");

    shell.key(Key::PageUp);
    let top = shell.screen();
    assert_eq!(top[0], "");
    assert_eq!(top[1..=3], header[..]);
    assert_eq!(top[4..=7], ["", "", "❯ Show the release notes.", ""]);
    assert_eq!(top[8..=33], MARKDOWN_ROWS);
    assert_eq!(top[34], with_pill("", WIDTH));
    assert_eq!(top[35..], bottom[35..]);

    shell.key(Key::PageDown);
    assert_eq!(shell.screen(), bottom);
    shell.key(Key::PageUp);
    shell.key(Key::CtrlEnd);
    assert_eq!(shell.screen(), bottom);
}

/// fixtures/terminal/reply-rendering-80x24.json, markdown: on 24 rows the transcript area has 19
/// rows, so PageUp moves nine; above the view the last prompt's row stays on its first row; a
/// second PageUp stops at the top, and PageDown then moves nine rows down from there.
#[test]
fn a_markdown_reply_pages_by_nine_rows_at_80x24() {
    let (width, height) = (80, 24);
    let mut boot = Boot::default();
    let mut shell = answering(&mut boot, &[MARKDOWN]);
    let header = shell.screen_at(width, height)[1..=3].to_vec();
    shell.prompt("Show the release notes.");
    let mut rows = vec![String::new()];
    rows.extend(header.iter().cloned());
    rows.extend(["", "", "❯ Show the release notes.", ""].map(String::from));
    rows.extend(MARKDOWN_ROWS.map(String::from));
    rows.push(String::new());
    let bottom = content(&shell, width, height);
    assert_eq!(bottom[..18], rows[17..]);
    assert!(bottom[18].starts_with("✻ Worked for "), "{:?}", bottom[18]);

    shell.key_at(Key::PageUp, width, height);
    let view = content(&shell, width, height);
    assert_eq!(view[0], "❯ Show the release notes.");
    assert_eq!(view[1..18], rows[9..26]);
    assert_eq!(view[18], with_pill(&rows[26], width));
    assert_eq!(
        view[18],
        "  │ Name  │ Value │        Jump to bottom (ctrl+End) ↓"
    );

    shell.key_at(Key::PageUp, width, height);
    let view = content(&shell, width, height);
    assert_eq!(view[..18], rows[..18]);
    assert_eq!(
        view[18],
        "  1. First step            Jump to bottom (ctrl+End) ↓"
    );

    shell.key_at(Key::PageDown, width, height);
    let view = content(&shell, width, height);
    assert_eq!(view[0], "❯ Show the release notes.");
    assert_eq!(view[1..18], rows[10..27]);
    assert_eq!(view[18], with_pill(&rows[27], width));

    shell.key_at(Key::CtrlEnd, width, height);
    assert_eq!(content(&shell, width, height), bottom);
}

/// The long reply of fixtures/terminal/reply-rendering-120x40.json (sse/long.sse): forty
/// paragraphs, every fifth one long enough to wrap.
fn long_reply() -> String {
    let long = "This long paragraph keeps going so that it wraps at both terminal widths,";
    let paragraphs: Vec<String> = (1..=40)
        .map(|n| match n % 5 {
            0 => format!("Paragraph {n:02}. {long} {long} {long} end."),
            _ => format!("Paragraph {n:02}. Short paragraph."),
        })
        .collect();
    paragraphs.join("\n\n")
}

/// fixtures/terminal/reply-rendering-120x40.json, long-reply: a reply taller than the screen
/// shows its end; a long paragraph wraps at words two cells in; PageUp twice moves 17 rows each
/// time with the prompt's row on the first row; PageDown and Ctrl+End come back.
#[test]
fn a_reply_taller_than_the_screen_wraps_and_pages_at_120x40() {
    let mut boot = Boot::default();
    let reply = long_reply();
    let mut shell = answering(&mut boot, &[&reply]);
    shell.prompt("Show the release notes.");
    let bottom = shell.screen();
    assert_eq!(bottom[0], "  Paragraph 27. Short paragraph.");
    assert_eq!(
        bottom[6..=8],
        [
            "  Paragraph 30. This long paragraph keeps going so that it wraps at both terminal \
             widths, This long paragraph keeps",
            "  going so that it wraps at both terminal widths, This long paragraph keeps going so \
             that it wraps at both terminal",
            "  widths, end.",
        ]
    );
    assert_eq!(bottom[32..=33], ["  widths, end.", ""]);
    assert!(bottom[34].starts_with("✻ Worked for "), "{:?}", bottom[34]);

    shell.key(Key::PageUp);
    let once = shell.screen();
    assert_eq!(once[0], "❯ Show the release notes.");
    assert_eq!(once[1], "  widths, end.");
    assert_eq!(once[3], "  Paragraph 21. Short paragraph.");
    assert_eq!(once[17..=33], bottom[..=16]);
    assert_eq!(once[34], with_pill("", WIDTH));

    shell.key(Key::PageUp);
    let twice = shell.screen();
    assert_eq!(twice[0], "❯ Show the release notes.");
    assert_eq!(twice[2], "  Paragraph 14. Short paragraph.");
    assert_eq!(twice[18..=33], once[1..=16]);
    assert_eq!(
        twice[34],
        "  Paragraph 27. Short paragraph.               Jump to bottom (ctrl+End) ↓"
    );

    shell.key(Key::PageDown);
    assert_eq!(shell.screen(), once);
    shell.key(Key::CtrlEnd);
    assert_eq!(shell.screen(), bottom);
}

/// fixtures/terminal/reply-rendering-80x24.json, long-reply: at 80 columns the long paragraphs
/// wrap at words two cells in; PageUp moves nine rows and the hint, drawn over the last row's text,
/// leaves a blank cell on each side of it (also evidence 84d6d299-1239-40a5-8921-59d29076ec92,
/// long80).
#[test]
fn a_long_reply_pages_at_80x24_and_its_hint_clears_a_cell_on_each_side() {
    let (width, height) = (80, 24);
    let mut boot = Boot::default();
    let reply = long_reply();
    let mut shell = answering(&mut boot, &[&reply]);
    shell.prompt("Show the release notes.");
    let long = |n: u32| {
        [
            format!("  Paragraph {n}. This long paragraph keeps going so that it wraps at both"),
            "  terminal widths, This long paragraph keeps going so that it wraps at both".into(),
            "  terminal widths, This long paragraph keeps going so that it wraps at both".into(),
            "  terminal widths, end.".into(),
        ]
    };
    let short = |n: u32| format!("  Paragraph {n}. Short paragraph.");
    let bottom = content(&shell, width, height);
    assert_eq!(bottom[..4], long(35));
    assert_eq!(bottom[5], short(36));
    assert_eq!(bottom[11], short(39));
    assert_eq!(bottom[13..17], long(40));
    assert!(bottom[18].starts_with("✻ Worked for "), "{:?}", bottom[18]);

    shell.key_at(Key::PageUp, width, height);
    let once = content(&shell, width, height);
    assert_eq!(once[0], "❯ Show the release notes.");
    assert_eq!(once[1], short(31));
    assert_eq!(once[9..13], long(35));
    assert_eq!(once[16], short(37));
    assert_eq!(
        once[18],
        "  Paragraph 38. Short para Jump to bottom (ctrl+End) ↓"
    );

    shell.key_at(Key::PageUp, width, height);
    let twice = content(&shell, width, height);
    assert_eq!(twice[0], "❯ Show the release notes.");
    assert_eq!(twice[1], short(28));
    assert_eq!(twice[5..9], long(30));
    assert_eq!(twice[16], short(34));
    assert_eq!(
        twice[18],
        "  Paragraph 35. This long  Jump to bottom (ctrl+End) ↓  it wraps at both"
    );

    shell.key_at(Key::PageDown, width, height);
    assert_eq!(content(&shell, width, height), once);
    shell.key_at(Key::CtrlEnd, width, height);
    assert_eq!(content(&shell, width, height), bottom);
}

/// The replies of fixtures/terminal/three-prompts-120x40.json (sse/reply_one.sse and the
/// others): eight short paragraphs each.
fn paragraphs(name: &str) -> String {
    let paragraphs: Vec<String> = (1..=8)
        .map(|n| format!("Reply {name}, paragraph {n}."))
        .collect();
    paragraphs.join("\n\n")
}

/// fixtures/terminal/three-prompts-120x40.json: each Turn adds its prompt, its reply and its
/// completion row; once they no longer fit, the view keeps the newest rows at the bottom. PageUp
/// shows the last prompt above the view on its first row, until the view reaches the header.
#[test]
fn three_prompts_keep_the_newest_rows_in_view_and_page_up_through_them() {
    let mut boot = Boot::default();
    let replies = ["one", "two", "three"].map(paragraphs);
    let mut shell = answering(&mut boot, &replies.each_ref().map(String::as_str));
    shell.prompt("First prompt.");
    let screen = shell.screen();
    assert_eq!(
        screen[4..=8],
        ["", "", "❯ First prompt.", "", "● Reply one, paragraph 1."]
    );
    assert_eq!(screen[22], "  Reply one, paragraph 8.");
    assert!(screen[24].starts_with("✻ Worked for "), "{:?}", screen[24]);

    shell.prompt("Second prompt.");
    let screen = shell.screen();
    assert_eq!(screen[0], "  Reply one, paragraph 2.");
    assert!(screen[14].starts_with("✻ Worked for "), "{:?}", screen[14]);
    assert_eq!(
        screen[15..=18],
        ["", "❯ Second prompt.", "", "● Reply two, paragraph 1."]
    );

    shell.prompt("Third prompt.");
    for detailed in [false, true] {
        if detailed {
            shell.key(Key::CtrlO);
        }
        let bottom = shell.screen();
        let wheel = |shell: &mut Shell, text| {
            for input in keys::Parser::default().push(text) {
                shell.input(input, Instant::now(), WIDTH, HEIGHT);
            }
        };
        wheel(&mut shell, "\x1b[<64;12;8M\x1b[<0;12;8M");
        assert_eq!(shell.scroll, 3);
        let up = shell.screen();
        if detailed {
            // Row zero moves from a paragraph gap to the gap before the reply's stamp row
            // (R23, ticket 24), which ends one cell before the right edge.
            assert_eq!(bottom[0..2], ["", "  Reply two, paragraph 2."]);
            assert_eq!(up[0], "");
            let stamp = up[1].trim_start();
            assert!(stamp.ends_with(" anthropic-default"), "{:?}", up[1]);
            assert_eq!(up[1].chars().count(), WIDTH - 1, "{:?}", up[1]);
            assert_eq!(up[2], "● Reply two, paragraph 1.");
            assert_eq!(up[3..37], bottom[..34]);
        } else {
            assert_ne!(up[0], bottom[0]);
        }
        shell.transcript.push(Entry::Row("New output".into()));
        assert_eq!(shell.scroll, 3);
        assert!(!shell.screen().iter().any(|row| row == "New output"));
        shell.transcript.pop();
        shell.key(Key::PageUp);
        assert!(shell.scroll > 3);
        shell.key(Key::PageDown);
        wheel(&mut shell, "\x1b[<65;12;8M");
        assert_eq!(shell.scroll, 0);
        assert_eq!(shell.screen(), bottom);
        if detailed {
            shell.key(Key::CtrlO);
        }
    }
    let bottom = shell.screen();
    assert_eq!(bottom[0], "  Reply two, paragraph 2.");
    assert_eq!(
        bottom[16..=18],
        ["❯ Third prompt.", "", "● Reply three, paragraph 1."]
    );
    assert_eq!(bottom[32], "  Reply three, paragraph 8.");
    assert!(bottom[34].starts_with("✻ Worked for "), "{:?}", bottom[34]);

    shell.key(Key::PageUp);
    let once = shell.screen();
    assert_eq!(once[0], "❯ First prompt.");
    assert_eq!(once[1], "  Reply one, paragraph 4.");
    assert_eq!(once[13], "❯ Second prompt.");
    assert_eq!(once[33], "❯ Third prompt.");
    assert_eq!(once[34], with_pill("", WIDTH));

    shell.key(Key::PageUp);
    let twice = shell.screen();
    assert_eq!(twice[0], "");
    assert_eq!(
        twice[4..=8],
        ["", "", "❯ First prompt.", "", "● Reply one, paragraph 1."]
    );
    assert_eq!(twice[26], "❯ Second prompt.");
    assert_eq!(
        twice[34],
        "  Reply two, paragraph 4.                      Jump to bottom (ctrl+End) ↓"
    );

    shell.key(Key::CtrlEnd);
    assert_eq!(shell.screen(), bottom);
}

/// The Scroll block of fixtures/terminal/scroll-bindings-120x40.json, `bound`.
const PAGE_BINDINGS: &str =
    r#"{"ctrl+u":"selection:clear","ctrl+p":"scroll:pageUp","ctrl+n":"scroll:pageDown"}"#;

fn line_numbers(first: usize, last: usize) -> String {
    let lines: Vec<String> = (first..=last).map(|n| format!("Line{n:03}")).collect();
    lines.join("\n")
}

/// A shell whose keybindings file holds one Scroll block of `bindings`, after the tall reply of
/// fixtures/terminal/scroll-bindings-120x40.json (Line001 to Line120); its next prompt is answered
/// with Line121 to Line130.
fn paged<'a>(boot: &'a mut Boot, label: &str, bindings: &str) -> (Shell<'a>, Scratch) {
    let (tall, more) = (line_numbers(1, 120), line_numbers(121, 130));
    let mut shell = answering(boot, &[&tall, &more]);
    let scratch = Scratch::new(label);
    let path = scratch.0.join("keybindings.json");
    let file = format!(r#"{{"bindings":[{{"context":"Scroll","bindings":{bindings}}}]}}"#);
    std::fs::write(&path, file).unwrap();
    shell.composer.keybindings = Some(keybindings::file::Profile::open(path));
    shell.prompt("Number the lines.");
    (shell, scratch)
}

/// fixtures/terminal/scroll-bindings-120x40.json, bound-fs: Ctrl+P bound to `scroll:pageUp` and
/// Ctrl+N to `scroll:pageDown` move the fullscreen transcript as PageUp and PageDown do, half its
/// 35 rows rounded down (chunk-7efwbsvy.js `IB`), and stop at its top and bottom.
#[test]
fn rebound_page_actions_move_as_far_as_the_page_keys() {
    let mut boot = Boot::default();
    let (mut shell, _scratch) = paged(&mut boot, "f80-rebound", PAGE_BINDINGS);
    let bottom = shell.screen();
    assert_eq!(
        (bottom[0].as_str(), bottom[32].as_str()),
        ("  Line088", "  Line120")
    );
    shell.key(Key::PageUp);
    let up = shell.screen();
    assert_eq!(shell.scroll, 17);
    shell.key(Key::PageUp);
    let twice = shell.screen();
    shell.key(Key::CtrlEnd);
    assert_eq!(shell.screen(), bottom);

    shell.key(Key::CtrlP);
    assert_eq!(shell.screen(), up);
    assert_eq!(up[..2], ["❯ Number the lines.", "  Line072"]);
    shell.key(Key::CtrlP);
    assert_eq!(shell.screen(), twice);
    assert_eq!(twice[1], "  Line055");
    shell.key(Key::CtrlN);
    assert_eq!(shell.screen(), up);
    shell.key(Key::CtrlN);
    assert_eq!(shell.screen(), bottom);
    shell.key(Key::CtrlN);
    assert_eq!((shell.scroll, shell.screen()), (0, bottom));

    shell.key(Key::CtrlHome);
    let top = shell.screen();
    assert_eq!(top[8], "● Line001");
    shell.key(Key::CtrlP);
    assert_eq!(shell.screen(), top);
    shell.key(Key::PageDown);
    let down = shell.screen();
    shell.key(Key::CtrlHome);
    shell.key(Key::CtrlN);
    assert_eq!(shell.screen(), down);
    assert_eq!(down[1], "  Line011");
}

/// The rebound page actions move half the transcript's rows, rounded down and at least one: one
/// row on a screen whose transcript has a single row. Output arriving below the view leaves it
/// where the action left it, and the next action moves from there, as the page keys do.
#[test]
fn rebound_page_actions_on_one_row_and_with_arriving_output() {
    let mut boot = Boot::default();
    let (mut shell, _scratch) = paged(&mut boot, "f80-one-row", PAGE_BINDINGS);
    let short = 6;
    shell.key_at(Key::CtrlP, WIDTH, short);
    assert_eq!(shell.scroll, 1);
    shell.key_at(Key::PageUp, WIDTH, short);
    assert_eq!(shell.scroll, 2);
    shell.key_at(Key::CtrlN, WIDTH, short);
    shell.key_at(Key::CtrlN, WIDTH, short);
    shell.key_at(Key::CtrlN, WIDTH, short);
    assert_eq!(shell.scroll, 0);

    shell.key(Key::CtrlP);
    let held = shell.screen();
    shell.transcript.push(Entry::Row("New output".into()));
    assert_eq!(shell.scroll, 17);
    assert!(shell.anchor.is_some());
    assert_eq!(shell.screen()[..34], held[..34]);
    // Half a page down from the held view leaves the two new rows below it, as PageDown does.
    shell.key(Key::CtrlN);
    let rebound = (shell.scroll, shell.screen());
    assert_eq!(rebound.0, 2);
    shell.transcript.pop();
    shell.key(Key::CtrlEnd);
    shell.key(Key::PageUp);
    shell.transcript.push(Entry::Row("New output".into()));
    shell.key(Key::PageDown);
    assert_eq!((shell.scroll, shell.screen()), rebound);
}

#[test]
fn paging_a_tall_panel_keeps_the_scrolled_reply_anchored() {
    let mut boot = Boot::default();
    let (mut shell, _scratch) = paged(&mut boot, "f80-panel", PAGE_BINDINGS);
    shell.key(Key::CtrlP);
    let anchor = shell.anchor.expect("scrolled reply");
    shell.enter("/help");
    shell.key_at(Key::PageUp, WIDTH, 6);
    assert_eq!(shell.panel_scroll, 3);
    assert_eq!((shell.scroll, shell.anchor), (17, Some(anchor)));
    shell.key_at(Key::PageDown, WIDTH, 6);
    assert_eq!(shell.panel_scroll, 0);
    assert_eq!((shell.scroll, shell.anchor), (17, Some(anchor)));
}

/// fixtures/terminal/scroll-bindings-120x40.json, switch and bound-cl: the classic renderer has no
/// transcript view to page, so PageUp, PageDown and Ctrl+End there leave the fullscreen offset
/// alone, also before new output; /tui to the other renderer starts it at the bottom, as the
/// reference's relaunch does, and /tui naming the running one brings the view to its bottom with
/// its result.
#[test]
fn page_keys_stay_with_the_fullscreen_transcript_across_renderer_switches() {
    let mut boot = Boot::default();
    let (mut shell, _scratch) = paged(&mut boot, "f80-switch", "{}");
    shell.key(Key::PageUp);
    shell.enter("/tui fullscreen");
    assert_eq!(shell.scroll, 0);
    assert!(shell.anchor.is_none());

    shell.key(Key::PageUp);
    shell.key(Key::PageUp);
    assert!(shell.scroll > 0 && shell.anchor.is_some());
    let effects = shell.enter("/tui classic");
    assert!(effects.contains(&Effect::Switch(Renderer::Classic, "/tui classic".into())));
    assert!(shell.composer.classic);
    assert_eq!(shell.scroll, 0);
    assert!(shell.anchor.is_none());

    for key in [
        Key::PageUp,
        Key::PageUp,
        Key::PageDown,
        Key::CtrlEnd,
        Key::PageUp,
    ] {
        shell.key(key);
        assert_eq!(shell.scroll, 0, "{key:?}");
        assert!(shell.anchor.is_none(), "{key:?}");
    }
    shell.prompt("More lines.");
    shell.key(Key::PageUp);
    assert_eq!(shell.scroll, 0);
    shell.enter("/tui fullscreen");
    assert!(!shell.composer.classic);
    assert_eq!(shell.scroll, 0);
    let screen = shell.screen();
    assert!(
        screen[..35].iter().any(|row| row == "  Line130"),
        "{screen:#?}"
    );
}

/// fixtures/terminal/stream-and-esc-80x24.json, the first prompt: on 24 rows the spinner takes
/// row 18 and the reply is drawn once its block stops.
#[test]
fn a_reply_streams_at_80x24() {
    let (width, height) = (80, 24);
    let (anthropic, release) = anthropic().gated(&["Hello ", "world."]);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[anthropic.shared()])).0);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    shell.enter("Say hello.");
    shell.conversation.freeze_turn_clock();
    let screen = shell.screen_at(width, height);
    assert_eq!(screen[6], "❯ Say hello.");
    assert!(screen[18].ends_with(" Working…"), "{:?}", screen[18]);
    release.send(()).unwrap();
    shell.wait(|shell| shell.screen_at(width, height)[18].ends_with("(0s · ↓ 2 tokens)"));
    release.send(()).unwrap();
    shell.wait(|shell| shell.screen_at(width, height)[18].ends_with("(0s · ↓ 3 tokens)"));
    assert!(!shell
        .screen_at(width, height)
        .iter()
        .any(|row| row.contains("Hello")));
    release.send(()).unwrap();
    shell.wait(|shell| shell.screen_at(width, height)[8] == "● Hello world.");
    release.send(()).unwrap();
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen_at(width, height);
    assert!(screen[10].starts_with("✻ Worked for "), "{:?}", screen[10]);
    assert_eq!(screen[18], "");
}

/// A shell logged in to a Provider that streams `deltas` and ends with `failure`, if any, each
/// part released through the sender.
fn scripted(
    boot: &mut Boot,
    deltas: Vec<Delta>,
    failure: Option<TurnError>,
) -> (Shell<'_>, Sender<()>) {
    let (anthropic, release) = anthropic().scripted(deltas, failure);
    let mut shell = shell(boot, talk(chat(&[anthropic.shared()])).0);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    (shell, release)
}

/// A reply that thinks and greets, its thinking delta reported in two parts: to the Client and
/// as the stream's event, which counts it.
fn greeting_script() -> Vec<Piece> {
    let thought = "The user wants a short greeting.";
    vec![
        Piece::Delta(Delta::BlockStart { thinking: true }),
        Piece::Delta(Delta::Thinking(thought.into())),
        Piece::Event(turn::Event::Thinking {
            text: thought.into(),
            estimated_tokens: None,
        }),
        Piece::Delta(Delta::BlockEnd),
        Piece::Delta(Delta::BlockStart { thinking: false }),
        Piece::Delta(Delta::Text("Hello world.".into())),
        Piece::Delta(Delta::BlockEnd),
    ]
}

/// fixtures/terminal/thinking-and-tool-blocks-120x40.json, the thinking prompt: the spinner
/// says it is thinking from the thinking block's start and counts the thinking text; the block's
/// stop draws the running group, its first two cells blinking, with the thinking text under it;
/// the text block's start says how long the thinking took for a moment; the text block's stop
/// collapses the group to one row and draws the reply.
#[test]
fn a_thinking_block_shows_in_the_spinner_and_as_a_group_that_collapses() {
    let mut boot = Boot::default();
    // Each part is taken at the time given here, so that no time depends on the computer's speed.
    let mut turn = thinking_count::Paced::new(&mut boot, greeting_script());
    let spinner =
        |turn: &thinking_count::Paced, ms| turn.shell.conversation.spinner(turn.at(ms)).unwrap();
    let ends = |turn: &thinking_count::Paced, ms, text: &str| {
        let row = spinner(turn, ms);
        assert!(row.ends_with(text), "{row:?}");
    };
    turn.take(50, 1);
    ends(&turn, 50, "Working… (0s · thinking)");
    turn.take(100, 2);
    // The token count runs up to its number in less than a second.
    ends(&turn, 900, "Working… (0s · ↓ 8 tokens · thinking)");
    assert!(!turn
        .shell
        .screen()
        .iter()
        .any(|row| row.contains("greeting")));

    turn.take(450, 1);
    let group = turn.group(450);
    assert!(
        group[0] == "● Thinking for 1s…" || group[0] == "  Thinking for 1s…",
        "{group:?}"
    );
    assert_eq!(group[1], "  ⎿  The user wants a short greeting.");
    assert_eq!(turn.shell.screen()[9], group[1]);
    ends(&turn, 900, "(0s · ↓ 8 tokens · thinking)");

    // A thinking shorter than two seconds shows for two, and then how long it took for two.
    turn.take(500, 1);
    ends(&turn, 900, "Working… (0s · ↓ 8 tokens · thinking)");
    ends(&turn, 3_000, " · ↓ 8 tokens · thought for 1s)");
    ends(&turn, 5_500, "(5s · ↓ 8 tokens)");
    turn.take(550, 1);
    ends(&turn, 900, " · ↓ 11 tokens · thinking)");

    turn.take(900, 1);
    assert_eq!(turn.shell.screen()[10], "● Hello world.");
    assert_eq!(turn.shell.screen()[8..=9], ["  Thought for 1s", ""]);
    let shell = turn.end(950);
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Look at the note.");
    assert_eq!(screen[8..=10], ["  Thought for 1s", "", "● Hello world."]);
    assert!(screen[12].starts_with("✻ Worked for "), "{:?}", screen[12]);
}

/// The tokens the Provider counts for its thinking come through the engine to the spinner.
#[test]
fn the_counted_thinking_tokens_reach_the_spinner() {
    let (anthropic, release) = anthropic().streaming(greeting_script(), None);
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[anthropic.shared()])).0);
    shell.login_recording("anthropic");
    shell.enter("Think, then say hello.");
    // The words on the thinking and the count do not then depend on the computer's speed.
    shell.conversation.freeze_turn_clock();
    // The block's start, its text and the count the Provider reports for it.
    for _ in 0..3 {
        release.send(()).unwrap();
    }
    shell.wait(|shell| {
        let row = shell.conversation.spinner(Instant::now());
        row.is_some_and(|row| row.ends_with("↓ 8 tokens · thinking)"))
    });
}

/// The thinking display's times, as the interactive differential measured them with events
/// 0.6 s apart (evidence 84d6d299-1239-40a5-8921-59d29076ec92, think120) and the fixture's timing
/// runs describe them (fixtures/terminal/thinking-and-tool-blocks-120x40.json, evidence
/// 133a55e3-7f2b-4e4f-b50d-34051c932a2f): 'Thinking for' and 'Thought for' give the time from the
/// prompt to the thinking block's stop, the first only once the next block started and
/// until then the time that goes on (spinner-token-count-120x40.json, other-thinking); the
/// spinner's 'thought for' gives the time from the thinking block's start to the next block's
/// start, rounded, and stays about two seconds from that start, after the text block stops too.
#[test]
fn the_thinking_times_follow_the_turn_and_the_blocks() {
    let mut boot = Boot::default();
    let mut turn = thinking_count::Paced::new(&mut boot, greeting_script());
    turn.take(3_000, 1);
    turn.take(3_500, 2);
    turn.take(5_200, 1);
    assert!(turn.group(5_400)[0].ends_with("Thinking for 5s…"));
    assert!(turn.group(9_900)[0].ends_with("Thinking for 9s…"));

    turn.take(6_600, 1);
    assert!(turn.group(9_900)[0].ends_with("Thinking for 5s…"));
    // The Turn started just after its prompt, so its seventh second ends just after 7 s.
    assert_eq!(turn.note(7_100), "↓ 8 tokens · thought for 4s");
    turn.take(7_000, 1);
    turn.take(7_500, 1);
    assert_eq!(turn.shell.screen()[8], "  Thought for 5s");
    assert_eq!(turn.note(8_500), "↓ 11 tokens · thought for 4s");
    assert_eq!(turn.note(8_700), "↓ 11 tokens");
    turn.end(9_000);
}

/// fixtures/terminal/error-400-120x40.json: a request the Provider answers with 400 ends the
/// Turn with the API error under the prompt, as a notice, and no completion row.
#[test]
fn a_request_answered_with_400_shows_the_api_error() {
    let failure = TurnError::Answered(Box::new(Answer {
        status: 400,
        message: "mock-provider: invalid request".into(),
        ..Answer::default()
    }));
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, Vec::new(), Some(failure));
    shell.enter("Say hello.");
    release.send(()).unwrap();
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(
        screen[6..=9],
        [
            "❯ Say hello.",
            "",
            "∷ API Error: 400 mock-provider: invalid request",
            ""
        ]
    );
    assert!(screen[10..=35].iter().all(String::is_empty), "{screen:#?}");
}

/// A request the Provider refused for a picture over the many-image limit goes again without it,
/// and the shell then shows the reference's notice under the reply, where the reopened transcript
/// has it too (chunk-apeq4vjx.js, `lue` and `Vxe`; from the source, not recorded).
#[test]
fn a_request_sent_again_without_a_picture_shows_the_notice() {
    use crate::domain::action::Image;
    let refusal = TurnError::Answered(Box::new(Answer {
        status: 400,
        message: "messages.2.content.0.image.source.base64.data: At least one of the image \
                  dimensions exceed max allowed size for many-image requests: 3000 pixels"
            .into(),
        ..Answer::default()
    }));
    let mut provider = anthropic();
    provider.fail_prompt("Look again.", refusal);
    let mut chat = chat(&[provider.shared()]);
    chat.login("anthropic").unwrap();
    let pictured = [
        user("Look."),
        Message::AssistantBlocks(text("Looking.")),
        Message::UserBlocks(vec![Content::Image(Image {
            media_type: "image/png".into(),
            data: "cGljdHVyZQ==".into(),
        })]),
        Message::AssistantBlocks(text("Seen.")),
    ];
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat).0);
    let journal = WaitingJournal::default();
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &journal::reopen(pictured.into_iter().map(Record::Message).collect()),
    );
    shell.transcript.clear();
    shell.prompt("Look again.");
    let screen = shell.screen();
    let at = |wanted: &str| {
        let row = screen.iter().position(|row| row.contains(wanted));
        row.unwrap_or_else(|| panic!("{wanted:?} in {screen:#?}"))
    };
    let notice = at("∷ API Error: an image in the conversation could not be processed");
    assert!(at("● Anthropic reply") < notice);
    let drawn = screen[notice..]
        .iter()
        .map(|row| row.trim())
        .collect::<Vec<_>>();
    assert!(
        drawn.join(" ").starts_with(
            "∷ API Error: an image in the conversation could not be processed and was removed. \
             Double press esc to edit your message, or re-read the file if you still need it."
        ),
        "{screen:#?}"
    );
    let records = journal.records.lock().unwrap();
    assert_eq!(conversation::preview(&records), shell.transcript);
}

/// fixtures/terminal/no-content-block-120x40.json: a text block of whitespace only, as a reply
/// with no visible output may have before its follow-up, draws nothing; the follow-up's reply is
/// drawn as the Turn's reply.
#[test]
fn a_blank_text_block_draws_nothing() {
    let deltas = vec![
        Delta::Text(" \n\t".into()),
        Delta::BlockEnd,
        Delta::Text("Follow-up reply.".into()),
        Delta::BlockEnd,
    ];
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, deltas, None);
    shell.enter("Say hello.");
    for _ in 0..2 {
        release.send(()).unwrap();
    }
    thread::sleep(Duration::from_millis(50));
    shell.tick(Instant::now());
    assert_eq!(shell.screen()[8], "");
    for _ in 0..3 {
        release.send(()).unwrap();
    }
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(
        screen[6..=9],
        ["❯ Say hello.", "", "● Follow-up reply.", ""]
    );
    assert!(screen[10].starts_with("✻ Worked for "), "{:?}", screen[10]);
}

// The retry engine in the shell (ADR 0040): the retry row during each wait, the display
// after the last attempt, and Esc during a wait or before the first event.

/// A wait the engine announces: retry `attempt` after `ms` milliseconds, following `error`.
fn retrying(attempt: u32, ms: u64, error: TurnError) -> Delta {
    Delta::Retry(Retrying {
        attempt,
        max_retries: 10,
        delay: Duration::from_millis(ms),
        error,
    })
}

/// An answer with `status` and the mock's message for it, from a server other than the
/// Provider's own.
fn answered(status: u16, message: &str) -> TurnError {
    TurnError::Answered(Box::new(Answer {
        status,
        message: message.into(),
        gateway: Some("127.0.0.1:9".into()),
        ..Answer::default()
    }))
}

/// Releases one scripted part and takes it. Polls until the conversation has
/// taken an event, so a slow machine cannot leave the part untaken behind a
/// fixed sleep (the flake this replaces).
fn deliver(shell: &mut Shell, release: &Sender<()>) {
    release.send(()).unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    while !shell.tick(Instant::now()) {
        assert!(
            Instant::now() < until,
            "released part was not taken: {:#?}",
            shell.screen()
        );
        thread::sleep(Duration::from_millis(2));
    }
}

/// The composer's row: the one that starts with '❯' and a no-break space.
fn composer_row(shell: &Shell) -> String {
    shell
        .screen()
        .into_iter()
        .find(|row| row.starts_with("❯\u{a0}"))
        .unwrap_or_else(|| panic!("no composer row: {:#?}", shell.screen()))
}

/// fixtures/terminal/error-401-120x40.json (evidence b2536fc3-7e97-44eb-a910-b74caab29f98): each
/// wait replaces the spinner row with the retry row, '✻ API error · retrying in 1s · attempt
/// 1/10', counting down in whole seconds and reading 'retrying…' once the wait is up; from the
/// third attempt the label is the status and the Provider's message. After the last 401 the
/// prompt gets the result row 'Invalid API key · Fix external API key' and the composer the
/// placeholder 'Once fixed, resend your message', with no completion row.
#[test]
fn a_persistent_401_counts_down_each_wait_and_ends_with_the_invalid_key_row() {
    let key = || answered(401, "invalid x-api-key");
    let deltas = vec![
        retrying(1, 600, key()),
        retrying(2, 1_200, key()),
        retrying(3, 2_400, key()),
        retrying(10, 36_000, key()),
    ];
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, deltas, Some(key()));
    shell.enter("Say hello.");
    let next_retry = |shell: &mut Shell, attempt: u8| {
        let marker = format!("attempt {attempt}/10");
        release.send(()).unwrap();
        shell.wait(|shell| {
            shell
                .conversation
                .spinner(Instant::now())
                .is_some_and(|row| row.ends_with(&marker))
        });
    };
    next_retry(&mut shell, 1);
    let row = |shell: &Shell, after: u64| {
        shell
            .conversation
            .spinner(Instant::now() + Duration::from_millis(after))
            .unwrap()
    };
    assert_eq!(
        row(&shell, 0),
        "✻ API error · retrying in 1s · attempt 1/10"
    );
    assert_eq!(row(&shell, 700), "✻ API error · retrying… · attempt 1/10");
    next_retry(&mut shell, 2);
    assert_eq!(
        row(&shell, 0),
        "✻ API error · retrying in 2s · attempt 2/10"
    );
    assert_eq!(
        row(&shell, 300),
        "✻ API error · retrying in 1s · attempt 2/10"
    );
    next_retry(&mut shell, 3);
    assert_eq!(
        row(&shell, 0),
        "✻ 401 invalid x-api-key · retrying in 3s · attempt 3/10"
    );
    next_retry(&mut shell, 10);
    assert_eq!(
        row(&shell, 0),
        "✻ 401 invalid x-api-key · retrying in 36s · attempt 10/10"
    );
    assert_eq!(shell.screen()[34], row(&shell, 0));
    release.send(()).unwrap();
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(
        screen[6..=8],
        [
            "❯ Say hello.",
            "  ⎿ \u{a0}Invalid API key · Fix external API key",
            ""
        ]
    );
    assert!(screen[8..=35].iter().all(String::is_empty), "{screen:#?}");
    assert_eq!(
        composer_row(&shell),
        "❯\u{a0}Once fixed, resend your message"
    );
    // The placeholder goes with the next prompt.
    shell.enter("Again.");
    assert_eq!(composer_row(&shell), "❯\u{a0}");
}

/// The request going out again ends the retry row: the spinner row is back
/// (fixtures/terminal/retry-before-stream-120x40.json).
#[test]
fn the_spinner_row_comes_back_when_the_request_is_sent_again() {
    let deltas = vec![
        retrying(1, 600, answered(529, "Overloaded")),
        Delta::Resent,
        Delta::Text("Hello world.".into()),
        Delta::BlockEnd,
    ];
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, deltas, None);
    shell.enter("Say hello.");
    deliver(&mut shell, &release);
    let spinner = |shell: &Shell| shell.conversation.spinner(Instant::now()).unwrap();
    assert!(spinner(&shell).starts_with("✻ API error · retrying in 1s"));
    deliver(&mut shell, &release);
    assert!(spinner(&shell).ends_with("Working…"), "{}", spinner(&shell));
    for _ in 0..3 {
        release.send(()).unwrap();
    }
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(shell.screen()[8], "● Hello world.");
}

/// The label names a refused connection from the first attempt, a connection dropped before
/// the status line from the third, as 'Connection dropped (ECONNRESET)', and a rate limit the
/// Provider names from the first, with its local reset time after the countdown; a wait of a
/// minute or more counts in minutes and seconds (fixtures/terminal/connection-error-120x40.json,
/// connection-reset-120x40.json, rate-limit-unified-429-120x40.json and
/// retry-after-http-date-and-sixty-120x40.json).
#[test]
fn the_retry_row_names_what_failed_as_the_comparator_does() {
    let refused = TurnError::Unreachable(Connection::Refused);
    let dropped = TurnError::Unreachable(Connection::Dropped);
    let limited = TurnError::Answered(Box::new(Answer {
        status: 429,
        message: "mock-provider: rate limited".into(),
        limit: Some(Limit {
            claim: "five_hour".into(),
            reset: Some(3_600 * 7),
        }),
        ..Answer::default()
    }));
    let deltas = vec![
        retrying(1, 900, refused),
        retrying(2, 900, dropped.clone()),
        retrying(3, 900, dropped),
        retrying(3, 900, TurnError::Cut),
        retrying(1, 900, limited),
        retrying(1, 65_000, answered(429, "mock-provider: rate limited")),
        retrying(4, 4_400, answered(500, "Internal server error")),
        Delta::Retry(Retrying {
            attempt: 3,
            max_retries: 5,
            delay: Duration::from_millis(900),
            error: TurnError::StreamStopped {
                idle: None,
                partial: None,
            },
        }),
    ];
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, deltas, None);
    shell.enter("Say hello.");
    let mut rows = Vec::new();
    for _ in 0..8 {
        deliver(&mut shell, &release);
        rows.push(shell.conversation.spinner(Instant::now()).unwrap());
    }
    let reset = rows[4]
        .split('(')
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .unwrap()
        .to_owned();
    assert!(
        reset.ends_with("am") || reset.ends_with("pm"),
        "{reset:?} in {:?}",
        rows[4]
    );
    assert_eq!(
        rows,
        [
            "✻ Connection refused — a firewall or proxy may be blocking it (ECONNREFUSED) · \
             retrying in 1s · attempt 1/10"
                .to_owned(),
            "✻ API error · retrying in 1s · attempt 2/10".to_owned(),
            "✻ Connection dropped (ECONNRESET) · retrying in 1s · attempt 3/10".to_owned(),
            "✻ Connection dropped (ECONNRESET) · retrying in 1s · attempt 3/10".to_owned(),
            format!("✻ 5-hour limit reached · retrying in 1s ({reset}) · attempt 1/10"),
            "✻ API error · retrying in 1m 5s · attempt 1/10".to_owned(),
            "✻ 500 Internal server error · retrying in 5s · attempt 4/10".to_owned(),
            "✻ Connection dropped (ECONNRESET) · retrying in 1s · attempt 3/5".to_owned(),
        ]
    );
    drop(release);
}

#[test]
fn stopped_streams_offer_resend_only_before_output_and_keep_the_same_journal_row() {
    for partial in [false, true] {
        let mut boot = Boot::default();
        let scratch = Scratch::new("stream-error");
        let path = scratch.0.join("session.jsonl");
        let writer = Writer::create(path.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
        let error = TurnError::StreamStopped {
            idle: None,
            partial: partial.then(Default::default),
        };
        let (mut shell, release) = scripted(&mut boot, vec![], Some(error));
        shell
            .conversation
            .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
        shell.enter("First.");
        release.send(()).unwrap();
        shell.wait(|s| !s.conversation.busy());
        let reason = "API Error: The stream stopped before the reply was complete.";
        let text = if partial {
            assert_eq!(composer_row(&shell), "❯\u{a0}");
            let row = format!("  ⎿ \u{a0}{reason}");
            assert_eq!(shell.transcript.last(), Some(&Entry::Row(row.clone())));
            row
        } else {
            assert_eq!(
                composer_row(&shell),
                "❯\u{a0}Resend your message to try again"
            );
            assert_eq!(shell.transcript.last(), Some(&Entry::Notice(reason.into())));
            reason.to_owned()
        };
        drop(shell);
        assert_eq!(
            kept(&path).last(),
            Some(&Record::TurnError {
                text,
                status: None,
                kind: None,
            })
        );
    }
}

/// After the last attempt, a server error, a rate limit or a connection that failed is the
/// comparator's API error notice under the prompt, wrapped as notices wrap, and the composer's
/// placeholder says to send the prompt again; a 429 the Provider marked `x-should-retry: false`
/// leaves the composer empty (fixtures/terminal/x-should-retry-120x40.json,
/// rate-limit-unified-429-120x40.json, persistent-429, and connection-error-120x40.json).
#[test]
fn a_failure_after_the_last_attempt_shows_the_api_error_notice() {
    let gateway = "If it persists, check your inference gateway (127.0.0.1:9).";
    let rate_limited =
        vec!["∷ API Error: Request rejected (429) · mock-provider: rate limited".to_owned()];
    let not_to_retry = |status, message: &str| {
        let TurnError::Answered(mut answer) = answered(status, message) else {
            unreachable!()
        };
        answer.should_retry = Some("false".into());
        TurnError::Answered(answer)
    };
    let cases = [
        (
            answered(500, "Internal server error"),
            vec![
                "∷ API Error: 500 Internal server error. This is a server-side issue, usually \
                 temporary — try again in a moment."
                    .to_owned(),
                format!("  {gateway}"),
            ],
            "❯\u{a0}Resend your message to try again",
        ),
        (
            not_to_retry(500, "Internal server error"),
            vec![
                "∷ API Error: 500 Internal server error. This is a server-side issue, usually \
                 temporary — try again in a moment."
                    .to_owned(),
                format!("  {gateway}"),
            ],
            "❯\u{a0}Resend your message to try again",
        ),
        (
            answered(429, "mock-provider: rate limited"),
            rate_limited.clone(),
            "❯\u{a0}Resend your message to try again",
        ),
        (
            not_to_retry(429, "mock-provider: rate limited"),
            rate_limited,
            "❯\u{a0}",
        ),
        (
            not_to_retry(429, "You’ve hit your usage limit. Try again later."),
            vec![
                "∷ API Error: Request rejected (429) · You’ve hit your usage limit. Try again \
                 later."
                    .to_owned(),
            ],
            "❯\u{a0}",
        ),
        (
            TurnError::Answered(Box::new(Answer {
                status: 429,
                gateway: Some("opencode.ai".into()),
                retry_after: Some("61".into()),
                message: "Slow down.".into(),
                ..Answer::default()
            })),
            vec!["∷ API Error: Request rejected (429) · Slow down. Retry after 61 seconds.".into()],
            "❯\u{a0}",
        ),
        (
            TurnError::Unreachable(Connection::Refused),
            vec![
                "∷ API Error: Connection refused — a firewall or proxy may be blocking it \
                 (ECONNREFUSED)"
                    .to_owned(),
            ],
            "❯\u{a0}Resend your message to try again",
        ),
        (
            TurnError::Unreachable(Connection::Dropped),
            vec![
                "∷ API Error: Connection dropped (ECONNRESET). Check the gateway set in \
                 ANTHROPIC_BASE_URL, then try again."
                    .to_owned(),
            ],
            "❯\u{a0}Resend your message to try again",
        ),
    ];
    for (failure, notice, composer) in cases {
        let mut boot = Boot::default();
        let (mut shell, release) = scripted(&mut boot, Vec::new(), Some(failure));
        shell.enter("Say hello.");
        release.send(()).unwrap();
        shell.wait(|shell| !shell.conversation.busy());
        let screen = shell.screen();
        assert_eq!(screen[6..=7], ["❯ Say hello.", ""]);
        assert_eq!(screen[8..8 + notice.len()], notice[..], "{screen:#?}");
        assert_eq!(screen[8 + notice.len()], "");
        assert_eq!(composer_row(&shell), composer);
    }

    // A typed denial of the ChatGPT subscription is longer than a row and offers no resend.
    let text = "This Codex subscription account needs a stronger sign-in. Sign in again with a \
                passkey or SSO, then retry.";
    let denial = TurnError::Answered(Box::new(Answer {
        status: 403,
        kind: Some("strong_session_required".into()),
        message: text.into(),
        should_retry: Some("false".into()),
        ..Answer::default()
    }));
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, Vec::new(), Some(denial));
    shell.enter("Say hello.");
    release.send(()).unwrap();
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    let rows: Vec<&str> = screen[8..]
        .iter()
        .take_while(|row| !row.is_empty())
        .map(|row| row.trim())
        .collect();
    assert!(
        rows[0].starts_with(
            "∷ API Error: 403 This Codex subscription account needs a stronger sign-in."
        ),
        "{screen:#?}"
    );
    assert_eq!(rows.join(" "), format!("∷ API Error: 403 {text}"));
    assert_eq!(composer_row(&shell), "❯\u{a0}");
}

/// fixtures/terminal/esc-during-retry-wait-120x40.json (evidence
/// d6407e41-aa8f-49d6-a3cf-2fe6d7abc973), esc-during-401-retry-120x40.json and
/// esc-during-first-and-second-401-wait-120x40.json: Esc during a wait withdraws the Turn. The
/// retry row and the prompt row go, the prompt comes back to the composer as its draft, no
/// interruption row is drawn and nothing more is sent; Enter sends the prompt again, the same
/// request as before.
#[test]
fn esc_during_a_retry_wait_withdraws_the_turn_and_gives_back_the_prompt() {
    let deltas = vec![
        retrying(1, 30_000, answered(401, "invalid x-api-key")),
        Delta::Text("never".into()),
    ];
    let (anthropic, release) = anthropic().scripted(deltas, None);
    let anthropic = anthropic.shared();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(std::slice::from_ref(&anthropic))).0);
    shell.login_recording("anthropic");
    shell.transcript.clear();
    shell.enter("Say hello.");
    deliver(&mut shell, &release);
    assert!(shell.screen()[34].starts_with("✻ API error · retrying in"));
    shell.key(Key::Esc);
    assert!(!shell.conversation.busy());
    let screen = shell.screen();
    assert!(screen[6..=35].iter().all(String::is_empty), "{screen:#?}");
    assert_eq!(composer_row(&shell), "❯\u{a0}Say hello.");
    assert!(shell.transcript.is_empty(), "{:?}", shell.transcript);
    // Withdrawn, the prompt is not in the history: sent again, the request is the same.
    shell.key(Key::Enter);
    assert!(shell.conversation.busy());
    let until = Instant::now() + Duration::from_secs(10);
    while anthropic.requests().len() < 2 {
        assert!(Instant::now() < until, "the prompt was not sent again");
        thread::sleep(Duration::from_millis(2));
    }
    let requests = anthropic.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1], requests[0]);
    assert_eq!(requests[1].messages, [user("Say hello.")]);
    drop(release);
}

#[test]
fn connect_can_back_out_before_opening_a_browser() {
    let mut boot = Boot::default();
    let mut shell = shell(
        &mut boot,
        talk(chat_over(
            &[anthropic().shared()],
            Box::new(Memory::default()),
        ))
        .0,
    );
    shell.enter("/connect");
    shell.key(Key::Enter);
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("❯ Claude subscription")));
    shell.key(Key::Esc);
    assert!(shell.conversation.modal());
    shell.key(Key::Esc);
    assert!(!shell.conversation.modal());
    assert!(!shell.conversation.busy());
}

#[test]
fn bare_antigravity_login_skips_the_single_method_without_starting_sign_in() {
    let mut boot = Boot::default();
    let provider = Recording::new("antigravity", "Antigravity", &[], None).shared();
    let mut shell = shell(&mut boot, talk(chat(&[provider])).0);
    shell.enter("/login antigravity");
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("Name this account") || row.contains("unavailable")));
    shell.key(Key::Esc);
    assert!(shell.conversation.modal());
    shell.key(Key::Esc);
    assert!(!shell.conversation.modal());
    assert!(!shell.conversation.busy());
}

#[test]
fn antigravity_rejects_key_entry_without_opening_a_prompt() {
    let mut boot = Boot::default();
    let mut shell = shell(
        &mut boot,
        talk(chat(&[anthropic().shared(), openai().shared()])).0,
    );
    shell.enter("/login antigravity trial");
    assert!(!shell.conversation.modal());
    assert!(!shell.conversation.busy());
    assert!(shell
        .screen()
        .iter()
        .any(|line| line.contains("does not accept API keys")));
}

#[test]
fn unavailable_subscription_login_never_opens_a_key_prompt() {
    let mut boot = Boot::default();
    let mut shell = shell(
        &mut boot,
        talk(chat(&[anthropic().shared(), openai().shared()])).0,
    );
    for provider in ["anthropic", "antigravity"] {
        if crate::adapters::output::enrollment::available(provider) {
            continue;
        }
        shell.enter(&format!("/login {provider} trial oauth"));
        assert!(!shell.conversation.modal());
        assert!(!shell.conversation.busy());
        assert!(shell
            .screen()
            .iter()
            .any(|line| line.contains("unavailable")));
    }
}

#[test]
fn esc_closes_the_picker_and_discards_a_pending_catalog() {
    let mut boot = Boot::default();
    let mut chat = chat(&[anthropic().shared()]);
    chat.login("anthropic").unwrap();
    let (mut conversation, _) = talk(chat);
    conversation.script_catalogs(|_, stop| {
        while !stop.is_set() {
            thread::sleep(Duration::from_millis(1));
        }
        Some(vec!["anthropic::late".into()])
    });
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/model");
    assert!(shell.screen().iter().any(|r| r.contains("Reloading")));
    shell.key(Key::Esc);
    assert!(!shell.conversation.modal());
    shell
        .conversation
        .script_catalogs(|_, _| Some(vec!["anthropic::fresh".into()]));
    shell.enter("/model");
    assert!(shell.screen().iter().any(|r| r.contains("Reloading")));
    shell.wait(|s| s.screen().iter().any(|r| r.contains(". fresh")));
    assert!(!shell.screen().iter().any(|r| r.contains(". late")));
}

#[test]
fn login_and_prompt_wait_for_the_first_turn() {
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, vec![Delta::Text("first".into())], None);
    shell.enter("One");
    shell.enter("/login");
    shell.enter("Two");
    assert_eq!(shell.queue.len(), 2);
    assert!(!shell.conversation.modal());
    release.send(()).unwrap();
    release.send(()).unwrap();
    shell.wait(|s| s.conversation.modal());
    assert_eq!(shell.queue.len(), 1);
    assert!(!shell.conversation.busy());
}

#[test]
fn resume_text_in_other_answer() {
    let mut boot = Boot::default();
    let mut shell = question_shell(&mut boot);
    shell.conversation.drawn();
    shell.key(Key::Down);
    shell.key(Key::Down);
    for c in "/resume".chars() {
        shell.key(Key::Char(c));
    }
    assert_eq!(shell.screen()[35], "❯ 3. /resume");
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert!(shell.composer.draft().is_empty());
    assert!(shell
        .screen()
        .iter()
        .any(|r| r.contains("Which color? → /resume")));
}

#[test]
fn resume_keeps_approved_paths() {
    let scratch = Scratch::new("resume-folders");
    let root = scratch.0.join("ws");
    std::fs::create_dir_all(root.join(".ryuzi")).unwrap();
    let settings = scratch.0.join("settings");
    let a = scratch.0.join("a");
    let b = scratch.0.join("b");
    for path in [&settings, &a, &b] {
        std::fs::create_dir(path).unwrap();
    }
    std::fs::write(
        root.join(".ryuzi/settings.json"),
        r#"{"permissions":{"additionalDirectories":["../settings"]}}"#,
    )
    .unwrap();
    let launch = permission::Launch {
        directories: vec!["../b".into(), "../a".into()],
        ..Default::default()
    };
    let added = requested_folders(&root, None, &launch);
    assert_eq!(added, [b.clone(), a.clone()]);
    std::fs::remove_dir(&b).unwrap();
    std::fs::write(&b, "").unwrap();
    let permissions = permission::Launch {
        directories: Vec::new(),
        ..launch
    };
    let actions = shell_actions(&root, &permissions, &added, &cli::Reopen::New, None, None);
    let expected = [settings, b, a];
    assert_eq!(actions.lock().unwrap().places().additional(), expected);
    let (_, places, _) = shell_permissions(&root, &permissions, &added, None, ModeOpening::Picker);
    assert_eq!(places.additional(), expected);
}

#[test]
fn resume_asks_combo_account() {
    use crate::application::combo::parse_combos;
    let scratch = Scratch::new("resume-combo");
    let provider = anthropic().shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    let settings = serde_json::json!({
        "combos":{"team":{"strategy":"priority","targets":[
            {"provider":"anthropic","model":"anthropic-default","account":"work"}
        ]}}
    });
    let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
    chat.select_combo(combo, vec![Credential::api_key(ANTHROPIC_KEY)])
        .unwrap();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat).0);
    shell.prompt("Original.");
    assert_eq!(provider.requests().len(), 1);
    shell
        .conversation
        .resume_session(Policy::default(), read_places(), Default::default());
    let saved = Reopened {
        history: vec![Message::User("Chosen.".into())],
        ..Default::default()
    };
    shell
        .conversation
        .open_journal(cleared_journal(&scratch), &saved);
    shell.enter("Follow up.");
    assert!(shell
        .screen()
        .iter()
        .any(|r| r.contains("anthropic::anthropic-default (work)")));
    assert_eq!(provider.requests().len(), 1);
    shell.key(Key::Up);
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(
        provider.requests()[1].messages,
        [user("Chosen."), user("Follow up.")]
    );
}

#[test]
fn resume_names_initial_combo_provider() {
    let (chat, _, second) = round_robin_chat();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat).0);
    shell.prompt("One.");
    shell.enter("Two.");
    shell.key(Key::Up);
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(second.requests().len(), 1);
    let saved = Reopened {
        history: vec![user("Chosen.")],
        ..Default::default()
    };
    assert_eq!(
        shell.conversation.transfer_target(&saved),
        Some("anthropic")
    );
}

#[test]
fn resume_refreshes_bash_reminder() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![text("One."), text("Two.")],
        Policy::default(),
        None,
    );
    let reminder = crate::domain::context::attribution_reminder();
    for (index, offered) in [true, false].into_iter().enumerate() {
        let launch = permission::Launch {
            deny: if offered {
                vec![]
            } else {
                vec![Rule::parse("Bash").unwrap()]
            },
            ..Default::default()
        };
        shell.conversation.resume_session(
            Policy::new(&launch, &[], true),
            read_places(),
            Default::default(),
        );
        shell.prompt("After.");
        let request = &record.provider.requests()[index];
        assert_eq!(
            request.tools.iter().any(|tool| tool.name == "Bash"),
            offered
        );
        assert_eq!(request.context.reminders.contains(&reminder), offered);
    }
}

#[test]
fn slash_resume_waits_for_the_interrupted_worker() {
    let scratch = Scratch::new("resume-interrupt");
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, vec![Delta::Text("Partial".into())], None);
    shell.conversation.clear(cleared_journal(&scratch));
    shell.enter("One");
    deliver(&mut shell, &release);
    shell.key(Key::Esc);
    assert!(!shell.conversation.busy());
    // The worker is still held, but the empty composer is idle again
    // (fixtures/authorization/turn-keys-120x40.json, k-early-enter, cancel).
    assert_eq!(shell.screen()[39], DEFAULT_FOOTER);
    assert_resume_refused(&mut shell);
    release.send(()).unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    while !matches!(shell.enter("/resume").last(), Some(Effect::Resume(_))) {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(2));
    }
}

fn assert_resume_refused(shell: &mut Shell<'_>) {
    let effects = shell.enter("/resume");
    assert!(!effects.iter().any(|e| matches!(e, Effect::Resume(_))));
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/resume",
            "Wait for the current operation to finish."
        ))
    );
    assert!(shell.queue.is_empty());
}

#[test]
fn plain_escape_detailed_reply_continues() {
    let mut boot = Boot::default();
    let (mut shell, gate) = scripted(
        &mut boot,
        vec![Delta::Text("first ".into()), Delta::Text("last".into())],
        None,
    );
    shell.enter("A");
    deliver(&mut shell, &gate);
    shell.key(Key::CtrlO);
    shell.key(Key::Esc);
    assert!(shell.conversation.busy());
    drop(gate);
    shell.wait(|s| !s.conversation.busy());
    assert!(shell
        .transcript
        .iter()
        .any(|e| matches!(e, Entry::Reply{text,..} if text=="first last")));
}

#[test]
fn plain_escape_before_running_event() {
    escape_before_running_event(false);
}

#[test]
fn plain_escape_detailed_before_running_event() {
    escape_before_running_event(true);
}

fn escape_before_running_event(detailed: bool) {
    let mut boot = Boot::default();
    let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let call = bash_call("held", "echo held", "Print held");
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![vec![call], text("Done.")],
        allow_bash(),
        Some(("echo held", release.clone())),
    );
    // Hold the assistant message after ToolUse, before dispatch.
    let (entered, writing) = std::sync::mpsc::channel();
    let (resume, held) = std::sync::mpsc::channel();
    let journal = HeldJournal {
        hold_at: 1,
        entered,
        release: Some(held),
        records: Arc::default(),
        gave_up: Arc::default(),
    };
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(journal)), &Reopened::default());
    shell.enter("A");
    writing.recv_timeout(Duration::from_secs(10)).unwrap();
    shell.wait(|s| s.screen().iter().any(|r| r.contains("$ echo held")));
    if detailed {
        shell.key(Key::CtrlO);
    }
    // Bash starts between read_effects' last tick and the Escape handler.
    shell.tick(Instant::now());
    resume.send(()).unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    while record.ran().is_empty() {
        assert!(Instant::now() < until);
        thread::yield_now();
    }
    escape_from(&mut shell, detailed);
    release.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(shell.conversation.busy());
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(record.provider.requests().len(), 1);
    assert!(!shell.conversation.detailed());
    assert_eq!(shell.screen()[8..=10], no_result_rows("echo held"));
}

/// Esc as the composer takes it. In the detailed transcript with no panel open the first Esc is
/// the Transcript context's `transcript:exit`: it leaves the view and stops nothing; the next is
/// the composer's.
fn escape_from(shell: &mut Shell, detailed: bool) {
    if detailed && !shell.conversation.panel_open() {
        let (cancel, _) = shell.conversation.turn_control();
        let stopped = cancel.stopped();
        shell.key(Key::Esc);
        assert!(!shell.conversation.detailed());
        assert_eq!(cancel.stopped(), stopped);
    }
    shell.key(Key::Esc);
}

type Steps = std::sync::mpsc::Receiver<(ToolStep, Sender<()>)>;

fn at_step(steps: &Steps, expected: ToolStep) -> Sender<()> {
    loop {
        let (step, resume) = steps.recv_timeout(Duration::from_secs(10)).unwrap();
        if step == expected {
            return resume;
        }
        assert!(
            matches!(step, ToolStep::Ready | ToolStep::Bash | ToolStep::Returned),
            "{step:?} before {expected:?}"
        );
        resume.send(()).unwrap();
    }
}

fn finish_turn(shell: &mut Shell<'_>) {
    let until = Instant::now() + Duration::from_secs(10);
    while shell.conversation.busy() {
        assert!(Instant::now() < until, "{:?}", shell.screen());
        shell.conversation.poll(
            Instant::now(),
            &mut shell.transcript,
            &mut shell.queue,
            false,
        );
        assert!(
            !shell.conversation.undrawn_prompt(),
            "unexpected permission question"
        );
        thread::yield_now();
    }
}

fn held_turn<'a>(
    boot: &'a mut Boot,
    calls: Vec<Content>,
    detailed: bool,
) -> (Shell<'a>, ToolRecord, Steps) {
    let launch = permission::Launch {
        mode: Some(permission::Mode::AcceptEdits),
        allow: ["Bash", "WebSearch", "WebFetch"]
            .map(|tool| Rule::parse(tool).unwrap())
            .into(),
        ..Default::default()
    };
    let (mut shell, record) = tool_shell_with(
        boot,
        anthropic().turns(vec![calls, text("Done.")]).shared(),
        Policy::new(&launch, &[], true),
        None,
        read_places(),
        vec![
            (fixture_path!("ws", "a.txt").into(), b"before".to_vec()),
            (
                fixture_path!("ws", "a.ipynb").into(),
                br#"{"cells":[{"cell_type":"code","id":"a","source":"before"}]}"#.to_vec(),
            ),
        ],
        true,
    );
    let steps = shell.conversation.hold_steps();
    shell.enter("A");
    if detailed {
        shell.key(Key::CtrlO);
    }
    (shell, record, steps)
}

#[test]
fn worker_escape_batch() {
    for detailed in [true, false] {
        for web_second in [false, true] {
            let mut boot = Boot::default();
            let mut calls = vec![bash_call("a", "echo a", "Print a"), bird_search()];
            if !web_second {
                calls.reverse();
            }
            let (mut shell, record, steps) = held_turn(&mut boot, calls, detailed);
            let first = at_step(&steps, ToolStep::Running);
            shell.tick(Instant::now());
            first.send(()).unwrap();
            at_step(&steps, ToolStep::Recorded).send(()).unwrap();
            at_step(&steps, ToolStep::Answered).send(()).unwrap();
            // The shell still shows the first call. Only the second can be interrupted.
            let second = at_step(&steps, ToolStep::Running);
            drop(steps);
            let (_, interrupt) = shell.conversation.turn_control();
            escape_from(&mut shell, detailed);
            second.send(()).unwrap();
            finish_turn(&mut shell);
            assert_eq!(interrupt.is_set(), web_second);
            assert_eq!(record.provider.requests().len(), 1);
        }
    }
}

#[test]
fn worker_escape_other_tools() {
    let path = fixture_path!("ws", "a.txt");
    for detailed in [false, true] {
        for call in [
            bird_search(),
            tool_call(
                "fetch",
                "WebFetch",
                serde_json::json!({
                    "url":"https://example.invalid/page.html","prompt":"Summarize the page."
                }),
            ),
            tool_call(
                "find",
                "ToolSearch",
                serde_json::json!({"query":"select:WebFetch"}),
            ),
            read_call("read", path),
            tool_call("glob", "Glob", serde_json::json!({"pattern":"*.txt"})),
            tool_call("grep", "Grep", serde_json::json!({"pattern":"before"})),
            write_call("write", fixture_path!("ws", "b.txt"), "after"),
            edit_call("edit", path, "before", "after", None),
            tool_call(
                "cell",
                "NotebookEdit",
                serde_json::json!({
                    "notebook_path":fixture_path!("ws", "a.ipynb"),"cell_id":"a","new_source":"after"
                }),
            ),
        ] {
            let Content::ToolUse(tool) = &call else {
                unreachable!()
            };
            let name = tool.name.clone();
            let mut boot = Boot::default();
            let mut calls = vec![call];
            if name == "NotebookEdit" {
                calls.insert(0, read_call("first", fixture_path!("ws", "a.ipynb")));
            }
            let (mut shell, record, steps) = held_turn(&mut boot, calls, detailed);
            if name == "NotebookEdit" {
                for step in [ToolStep::Running, ToolStep::Recorded, ToolStep::Answered] {
                    at_step(&steps, step).send(()).unwrap();
                }
            }
            let resume = at_step(&steps, ToolStep::Running);
            drop(steps);
            let (_, interrupt) = shell.conversation.turn_control();
            escape_from(&mut shell, detailed);
            let busy = shell.conversation.busy();
            resume.send(()).unwrap();
            assert!(busy, "{name}");
            assert_eq!(
                interrupt.is_set(),
                crate::application::tools::is_web_tool(&name)
            );
            finish_turn(&mut shell);
            assert_eq!(record.provider.requests().len(), 1, "{name}");
        }
    }
}

#[test]
fn worker_ctrl_b_stale_hint() {
    use crate::application::tools::bash::AfterMove;
    let mut boot = Boot::default();
    let calls = vec![
        bash_call("a", "echo a", "Print a"),
        bash_call("b", "echo b", "Print b"),
    ];
    let (mut shell, _, steps) = held_turn(&mut boot, calls, false);
    let first = at_step(&steps, ToolStep::Running);
    shell.tick(Instant::now());
    assert!(shell.conversation.move_drawn());
    first.send(()).unwrap();
    at_step(&steps, ToolStep::Recorded).send(()).unwrap();
    at_step(&steps, ToolStep::Answered).send(()).unwrap();
    at_step(&steps, ToolStep::Running).send(()).unwrap();
    let resume = at_step(&steps, ToolStep::Bash);
    drop(steps);
    let (cancel, _) = shell.conversation.turn_control();
    assert_eq!(cancel.foreground().as_ref().unwrap().call, "b");
    shell.key(Key::CtrlB);
    // A's painted hint cannot arm a move for either command. Only B's own hint can.
    assert!(!shell.conversation.finish_move(AfterMove::Continue));
    shell.tick(Instant::now());
    assert!(shell.conversation.move_drawn());
    shell.key(Key::CtrlB);
    assert!(shell.conversation.finish_move(AfterMove::Continue));
    let moved = cancel.foreground().as_ref().unwrap().requested;
    resume.send(()).unwrap();
    finish_turn(&mut shell);
    assert!(moved == Some(AfterMove::Continue));
}

#[test]
fn plain_escape_detailed_tool_cancels() {
    let mut boot = Boot::default();
    let call = bash_call("held", "echo held", "Print held");
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![vec![call], text("Done.")],
        allow_bash(),
        None,
    );
    let steps = shell.conversation.hold_steps();
    shell.enter("A");
    at_step(&steps, ToolStep::Running).send(()).unwrap();
    let release = at_step(&steps, ToolStep::Bash);
    drop(steps);
    shell.tick(Instant::now());
    assert_eq!(record.ran(), ["echo held"]);
    assert!(shell.screen().iter().any(|r| r.ends_with("Printing held")));
    shell.key(Key::CtrlO);
    escape_from(&mut shell, true);
    release.send(()).unwrap();
    finish_turn(&mut shell);
    assert!(!shell.conversation.detailed());
    assert_eq!(record.provider.requests().len(), 1);
    assert_eq!(shell.screen()[8..=10], no_result_rows("echo held"));
}

#[test]
fn plain_escape_detailed_permission_answers_no() {
    let mut boot = Boot::default();
    let call = bash_call("ask", "mkdir marker", "Create marker");
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![vec![call], text("Done.")],
        Policy::default(),
        None,
    );
    shell.enter("A");
    shell.key(Key::CtrlO);
    shell.wait(|s| s.conversation.panel(WIDTH).is_some());
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
    assert!(shell.conversation.detailed());
    assert!(record.ran().is_empty());
    assert_eq!(record.provider.requests().len(), 1);
}

/// fixtures/sessions/esc-interrupt-resume-120x40.json keeps the tool marker without
/// the LF in the live request (fixtures/terminal/esc-during-tool-call-120x40.json).
fn saved_tool_interruption(live: &[Message]) -> Vec<Message> {
    let mut saved = live.to_vec();
    let [.., Message::UserBlocks(blocks), Message::User(_)] = saved.as_mut_slice() else {
        panic!("{live:?}");
    };
    let marker = blocks.last_mut().unwrap();
    assert_eq!(
        *marker,
        Content::Text("[Request interrupted by user for tool use]\n".into())
    );
    *marker = Content::Text("[Request interrupted by user for tool use]".into());
    saved
}

#[test]
fn plain_escape_keeps_amendment() {
    let mut boot = Boot::default();
    let call = bash_call("held", "mkdir marker", "Create marker");
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![vec![call], text("Done.")],
        Policy::default(),
        Some(("mkdir marker", Arc::default())),
    );
    let journal = WaitingJournal::default();
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    shell.enter("A");
    shell.wait(|s| s.conversation.modal());
    shell.key(Key::Tab);
    type_text(&mut shell, "Then report.");
    shell.key(Key::Enter);
    shell.wait(|_| !record.ran().is_empty());
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
    shell.prompt("next");
    let requests = record.provider.requests();
    let messages = &requests[1].messages;
    assert_eq!(
        messages[2],
        Message::UserBlocks(vec![
            Content::ToolResult(ToolResult::not_run("held", REJECTION)),
            Content::Text("Then report.".into()),
            Content::Text("[Request interrupted by user for tool use]\n".into()),
        ])
    );
    assert_eq!(
        journal::history(&journal.records.lock().unwrap())[..messages.len()],
        saved_tool_interruption(messages)
    );
}

#[test]
fn plain_escape_counts_usage() {
    let mut boot = Boot::default();
    let (mut shell, provider) =
        bash_before_continuation(&mut boot, Some(("echo ok", Arc::default())));
    shell.enter("A");
    shell.wait(|s| s.screen().iter().any(|r| r.ends_with("Printing ok")));
    assert!(shell.screen().iter().any(|r| r.contains("$ echo ok")));
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(provider.requests().len(), 1);
    shell.enter("/cost");
    assert!(shell
        .screen()
        .iter()
        .any(|r| r.contains("anthropic-default:") && r.contains("12 input, 5 output")));
}

#[test]
fn esc_keeps_only_received_text_and_marks_interruption() {
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(
        &mut boot,
        vec![Delta::Text("Alpha\n".into()), Delta::Text("late".into())],
        None,
    );
    shell.enter("One");
    deliver(&mut shell, &release);
    shell.key(Key::Esc);
    assert!(!shell.conversation.busy());
    assert!(shell
        .transcript
        .iter()
        .any(|e| matches!(e, Entry::Reply{text,..} if text=="Alpha\n")));
    assert!(matches!(shell.transcript.last(),Some(Entry::Row(row)) if row.contains("Interrupted")));
    drop(release);
}

#[test]
fn escape_before_request_failure_withdraws_only_that_turn() {
    let mut boot = Boot::default();
    let (provider, release) = anthropic().scripted(vec![], Some(answered(400, "late failure")));
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        read_places(),
        vec![],
        true,
    );
    shell.enter("A");
    shell.wait(|_| !record.provider.requests().is_empty());
    let (first, _) = shell.conversation.turn_control();
    shell.key(Key::Char('?'));
    shell.key(Key::Esc);
    assert!(!shell.composer.shortcuts);
    assert!(!first.stopped());
    shell.key(Key::Esc);
    assert!(first.stopped());
    assert_eq!(shell.composer.draft().text(), "A");
    drop(release);
    shell.wait(|s| s.conversation.can_resume());
    assert!(shell.transcript.is_empty());

    shell.key(Key::CtrlU);
    shell.enter("B");
    assert!(!shell.conversation.turn_control().0.stopped());
    finish_turn(&mut shell);
    assert_eq!(record.provider.requests()[1].messages, [user("B")]);
}

#[test]
fn esc_before_the_first_event_withdraws_the_turn() {
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, vec![Delta::Text("late".into())], None);
    shell.enter("Say hello.");
    shell.key(Key::Esc);
    assert!(!shell.conversation.busy());
    assert!(shell.transcript.is_empty());
    assert_eq!(composer_row(&shell), "❯\u{a0}Say hello.");
    release.send(()).unwrap();
    thread::sleep(Duration::from_millis(30));
    shell.tick(Instant::now());
    assert!(shell.screen()[6..=35].iter().all(String::is_empty));
}

/// fixtures/terminal/draft-during-retry-wait-120x40.json (evidence
/// 36de7fbc-56ff-44aa-9bb8-747f13438027): text typed during a wait goes to the composer while the
/// countdown goes on; the footer shows 'esc to interrupt' only while the draft is empty; after
/// the reply the draft stays, neither sent nor cleared. Default-mode rows follow
/// fixtures/authorization/turn-keys-120x40.json (k-early-enter and k-early-1).
#[test]
fn a_draft_typed_during_a_retry_wait_stays_in_the_composer() {
    let deltas = vec![
        retrying(4, 4_400, answered(500, "Internal server error")),
        Delta::Resent,
        Delta::Text("Hello world.".into()),
        Delta::BlockEnd,
    ];
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, deltas, None);
    shell.enter("Say hello.");
    deliver(&mut shell, &release);
    assert_eq!(shell.screen()[39], "  ⏸ manual mode on · esc to interrupt");
    for c in "Draft text".chars() {
        shell.key(Key::Char(c));
    }
    assert_eq!(composer_row(&shell), "❯\u{a0}Draft text");
    assert!(shell.screen()[34].starts_with("✻ 500 Internal server error · retrying in"));
    assert_eq!(shell.screen()[39], "  ⏸ manual mode on");
    for _ in 0..4 {
        release.send(()).unwrap();
    }
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(shell.screen()[8], "● Hello world.");
    assert_eq!(composer_row(&shell), "❯\u{a0}Draft text");
}

/// The files of a tool shell's effects, which a test may change while a prompt is open.
type Files = Arc<Mutex<Vec<(PathBuf, Vec<u8>)>>>;

/// Commands end at once unless held until cancelled or released. Only `cat rejection.txt`
/// produces output, and `cat missing.txt` an error. The exit code is 3 for commands ending in
/// 'exit 3', 1 for `cat missing.txt` and 0 otherwise.
/// A background command is task [`TASK`], which ends when the test says so. Only a search for
/// QUERY_X and the page https://example.test/ are answered.
struct MemoryEffects {
    ran: Arc<Mutex<Vec<String>>>,
    held: Option<(&'static str, Arc<std::sync::atomic::AtomicBool>)>,
    /// The files a Read finds, and a Write or an Edit changes.
    files: Files,
    /// The background commands that ended, with their exit codes, not yet looked at.
    ended: Arc<Mutex<Vec<(String, i32)>>>,
}

/// Notes the start of a script among the commands that ran, and runs none.
struct RecordedScripts(Arc<Mutex<Vec<String>>>);

impl workflow::Runner for RecordedScripts {
    fn start(
        &self,
        _script: workflow::Script,
        _host: Box<dyn workflow::Host>,
        _stop: workflow::Stop,
        _ended: Box<dyn FnOnce(workflow::Outcome) + Send>,
    ) -> io::Result<thread::JoinHandle<()>> {
        self.0.lock().unwrap().push("a workflow".into());
        Err(io::Error::other("no script runs here"))
    }

    fn run(
        &self,
        _script: &workflow::Script,
        _host: Box<dyn workflow::Host>,
        _stop: &workflow::Stop,
    ) -> workflow::Outcome {
        unreachable!("the shell's workflows run in the background")
    }

    fn check(&self, _body: &str) -> Result<(), workflow::Diagnostic> {
        Ok(())
    }
}

/// The ID of a background command the in-memory effects start, and its output file.
const TASK: &str = "b1a2b3c4d";
const TASK_FILE: &str = r"D:\t\ryuzi\0123456789abcdef\S1\tasks\b1a2b3c4d.output";

impl Effects for MemoryEffects {
    fn has_shell(&self) -> bool {
        true
    }

    /// Only a test that stores a file under the tool's name is offered Workflow.
    fn workflow_runner(&self) -> Option<Arc<dyn workflow::Runner + Send + Sync>> {
        file(&self.files, Path::new("Workflow"))?;
        Some(Arc::new(RecordedScripts(self.ran.clone())))
    }

    fn agent_output(&mut self, id: &str, _cwd: &Path, _session: &str) -> Result<PathBuf, String> {
        file(&self.files, Path::new("Workflow")).ok_or("There is no folder for its output")?;
        Ok(Path::new(r"D:\p\output").join(id))
    }

    fn bash(
        &mut self,
        shell: &crate::application::tools::ShellCommand<'_>,
        cancel: &crate::application::tools::Cancel,
    ) -> Result<crate::application::tools::ShellRun, String> {
        let command = shell.command;
        self.ran.lock().unwrap().push(command.to_owned());
        if cancel.steps.is_some() {
            if let Some((id, _)) = shell.interactive {
                *cancel.foreground() = Some(crate::application::tools::bash::Foreground {
                    call: id.into(),
                    started: Instant::now() - Duration::from_secs(3),
                    lines: 1,
                    requested: None,
                });
            }
            cancel.pause_step(ToolStep::Bash);
        }
        if let Some((held, release)) = &self.held {
            if command == *held {
                while !cancel.is_cancelled() && !release.load(std::sync::atomic::Ordering::SeqCst) {
                    thread::sleep(Duration::from_millis(2));
                }
            }
        }
        Ok(crate::application::tools::ShellRun {
            output: match command {
                "cat rejection.txt" => REJECTION.into(),
                "cat missing.txt" => "cat: missing.txt: No such file or directory\n".into(),
                "pwd" => format!("{}\n", shell.cwd.display()),
                // What a test stored under the command's own text is what it prints.
                _ => file(&self.files, Path::new(command))
                    .map(|bytes| String::from_utf8(bytes).unwrap())
                    .unwrap_or_default(),
            },
            code: Some(match command {
                "cat missing.txt" => 1,
                _ if command.ends_with("exit 3") => 3,
                _ => 0,
            }),
            interrupted: cancel.is_cancelled(),
            ..Default::default()
        })
    }

    fn web_search(
        &mut self,
        search: &web_search::Search<'_>,
        _interrupt: &crate::application::retry::Interrupt,
    ) -> Result<Vec<web_search::Hit>, String> {
        match search.query {
            "QUERY_X" => Ok(Vec::new()),
            _ => Err("WebSearch is unavailable.".into()),
        }
    }

    fn fetch(
        &mut self,
        fetch: &web_fetch::Fetch<'_>,
        _results: Option<&Path>,
        _cancel: &crate::application::tools::Cancel,
    ) -> web_fetch::Fetched {
        match fetch.original {
            "https://example.test/" => web_fetch::Fetched::Page(web_fetch::Page {
                text: "A page.".into(),
                saved: String::new(),
                receipt: web_fetch::Receipt {
                    bytes: 7,
                    status: "200 OK".into(),
                },
            }),
            _ => web_fetch::Fetched::Error("WebFetch is unavailable.".into()),
        }
    }

    /// A worktree of the checkout `working`, which holds the files written under it. Its removal
    /// is recorded among the commands run.
    fn make_worktree(
        &mut self,
        working: &Path,
        name: Option<&str>,
    ) -> Result<worktree_rules::Made, worktree_rules::Unmade> {
        let name = name.unwrap_or("made-up-name");
        Ok(worktree_rules::Made {
            path: working.join(".ryuzi").join("worktrees").join(name),
            branch: worktree_rules::branch(name),
            repository: working.to_path_buf(),
            base: "base".into(),
            lock: "lock".into(),
        })
    }

    /// Every folder in `.ryuzi/worktrees` is a worktree, and `far` is one outside it.
    fn find_worktree(&self, working: &Path, path: &Path) -> Option<worktree_rules::Found> {
        let managed = (path.parent()).is_some_and(|dir| dir.ends_with(".ryuzi/worktrees"));
        let own = working.ancestors().find(|dir| dir.ends_with(".ryuzi"));
        (managed || path.ends_with("far")).then(|| worktree_rules::Found {
            path: path.to_path_buf(),
            branch: Some("far".into()),
            repository: own.and_then(Path::parent).unwrap_or(working).to_path_buf(),
            managed,
            current: path == working,
            held: None,
        })
    }

    fn unlock_worktree(&mut self, _session: &worktree_rules::Session) -> Result<(), String> {
        Ok(())
    }

    fn worktree_changes(&self, path: &Path, _base: &str) -> Option<worktree_rules::Changes> {
        let files = self.files.lock().unwrap();
        Some(worktree_rules::Changes {
            files: files
                .iter()
                .filter(|(file, _)| file.starts_with(path))
                .count(),
            commits: 0,
        })
    }

    fn remove_worktree(
        &mut self,
        session: &worktree_rules::Session,
        _discard: bool,
    ) -> Result<(), worktree_rules::RemovalError> {
        let removed = format!("git worktree remove {}", session.path.display());
        self.ran.lock().unwrap().push(removed);
        Ok(())
    }

    fn start_task(
        &mut self,
        shell: &crate::application::tools::ShellCommand<'_>,
        _session: &str,
    ) -> Result<crate::application::tools::Task, String> {
        let mut ran = self.ran.lock().unwrap();
        ran.push(shell.command.to_owned());
        let id = match ran.len() {
            1 => TASK.to_owned(),
            n => format!("{TASK}{n}"),
        };
        Ok(crate::application::tools::Task {
            file: PathBuf::from(TASK_FILE.replace(TASK, &id)),
            id,
        })
    }

    fn start_monitor(
        &mut self,
        shell: &crate::application::tools::ShellCommand<'_>,
        session: &str,
        _watch: &crate::application::tools::monitor::Shared,
    ) -> Result<crate::application::tools::Task, String> {
        self.start_task(shell, session)
    }

    fn ended_task(&mut self, _wait: Option<Duration>) -> Option<(String, i32)> {
        let mut ended = self.ended.lock().unwrap();
        (!ended.is_empty()).then(|| ended.remove(0))
    }

    fn task_over(&self, id: &str) -> Option<crate::application::tools::board::Over> {
        let (ended, id) = (self.ended.clone(), id.to_owned());
        let over = move || ended.lock().unwrap().iter().any(|(task, _)| *task == id);
        Some(crate::application::tools::board::Over(Arc::new(over)))
    }

    fn stop_task(&mut self, id: &str) -> bool {
        self.ended.lock().unwrap().push((id.to_owned(), 1));
        true
    }

    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        file(&self.files, path).ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
        let bytes = self.read(path)?;
        Ok((bytes.len() as u64, Box::new(io::Cursor::new(bytes))))
    }

    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        put_file(&self.files, path, content);
        Ok(())
    }

    fn write_plan(
        &mut self,
        path: &Path,
        content: &[u8],
        replace: Option<PlanFileId>,
    ) -> io::Result<PlanFileId> {
        if replace.is_none() && self.exists(path) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        self.write(path, content)?;
        Ok((0, [1; 16]))
    }

    fn plan_entry(&self, path: &Path) -> Option<crate::application::tools::PlanEntry> {
        use crate::application::tools::PlanEntry;
        Some(match file(&self.files, path) {
            Some(bytes) => PlanEntry::File {
                id: (0, [1; 16]),
                empty: bytes.is_empty(),
            },
            None => PlanEntry::Missing,
        })
    }

    fn exists(&self, path: &Path) -> bool {
        self.is_dir(path) || file(&self.files, path).is_some()
    }

    fn missing_or_regular_file(&self, path: &Path) -> bool {
        !self.is_dir(path)
    }

    /// A folder a command made: `mkdir -p {name}` makes `D:\p\ws\{name}`; and the folder of a
    /// file a Read finds.
    fn is_dir(&self, path: &Path) -> bool {
        let holds_file = self
            .files
            .lock()
            .unwrap()
            .iter()
            .any(|(file, _)| file.parent() == Some(path));
        holds_file
            || self.ran.lock().unwrap().iter().any(|command| {
                command
                    .strip_prefix("mkdir -p ")
                    .is_some_and(|name| path == Path::new(fixture_path!("ws")).join(name))
            })
    }

    fn resolved(&self, _path: &Path) -> Option<PathBuf> {
        None
    }

    fn bash_path(&self, path: &Path, _: bool) -> Option<PathBuf> {
        Some(path.to_owned())
    }

    fn find_files(
        &mut self,
        _query: &crate::application::tools::search::FileQuery,
    ) -> Result<
        crate::application::tools::search::SearchResult<crate::application::tools::search::Found>,
        String,
    > {
        Ok(crate::application::tools::search::SearchResult::complete(
            Vec::new(),
        ))
    }

    fn search(
        &mut self,
        _query: &crate::application::tools::search::LineQuery,
    ) -> Result<
        crate::application::tools::search::SearchResult<
            crate::application::tools::search::FileHits,
        >,
        String,
    > {
        Ok(crate::application::tools::search::SearchResult::complete(
            Vec::new(),
        ))
    }
}

/// The bytes of the file at `path` in `files`, if there is one.
fn file(files: &Files, path: &Path) -> Option<Vec<u8>> {
    files
        .lock()
        .unwrap()
        .iter()
        .find(|(file, _)| file == path)
        .map(|(_, bytes)| bytes.clone())
}

/// Puts `content` in the file at `path` in `files`, making it if it is missing.
fn put_file(files: &Files, path: &Path, content: &[u8]) {
    let mut files = files.lock().unwrap();
    match files.iter_mut().find(|(file, _)| file == path) {
        Some((_, bytes)) => *bytes = content.to_vec(),
        None => files.push((path.to_path_buf(), content.to_vec())),
    }
}

/// What a tool shell recorded: the requests, the commands run, the rules saved and its files;
/// and where the test ends its background commands.
pub(super) struct ToolRecord {
    provider: Arc<Recording>,
    judgement: crate::application::tools::SharedJudgement,
    ran: Arc<Mutex<Vec<String>>>,
    rules: Arc<Mutex<Vec<String>>>,
    files: Files,
    ended: Arc<Mutex<Vec<(String, i32)>>>,
}

impl ToolRecord {
    pub(super) fn ran(&self) -> Vec<String> {
        self.ran.lock().unwrap().clone()
    }

    /// The text of the file at `path`, if there is one.
    fn file(&self, path: &str) -> Option<String> {
        file(&self.files, Path::new(path)).map(|bytes| String::from_utf8(bytes).unwrap())
    }

    /// Ends background command `task` with exit code `code`.
    fn end_task(&self, task: &str, code: i32) {
        self.ended.lock().unwrap().push((task.to_owned(), code));
    }

    pub(super) fn rules(&self) -> Vec<String> {
        self.rules.lock().unwrap().clone()
    }
}

/// A shell logged in to a Provider that answers each request with the next of `turns`, running
/// calls under `policy` in the workspace D:\p\ws with in-memory effects, `held` running until
/// released.
fn tool_shell<'a>(
    boot: &'a mut Boot,
    turns: Vec<Vec<Content>>,
    policy: Policy,
    held: Option<(&'static str, Arc<std::sync::atomic::AtomicBool>)>,
) -> (Shell<'a>, ToolRecord) {
    let places = Places {
        working: vec![PathBuf::from(fixture_path!("ws"))],
        home: None,
    };
    tool_shell_in(boot, turns, policy, held, places, Vec::new())
}

/// After /clear the Session's read state is gone. An Edit of a file outside the working
/// directories is then refused as unread, because reading it needs asking: where reading
/// needs no ask the file is changed unread instead (fixtures/authorization/
/// write-over-and-edit-failures-print.json, unread.txt in acceptEdits;
/// fixtures/settings/add-dir-120x40-and-print.json, the outside Edit in acceptEdits).
#[test]
#[cfg(windows)]
fn clear_requires_the_model_to_read_again_before_editing() {
    let scratch = Scratch::new("clear-read-before-edit");
    let mut boot = Boot::default();
    let file = fixture_path!("extraA", "a.txt");
    let edit = Content::ToolUse(ToolUse {
        id: "edit_after_clear".into(),
        name: "Edit".into(),
        input: serde_json::json!({"file_path": file, "old_string":"before","new_string":"after"})
            .as_object()
            .unwrap()
            .clone(),
    });
    let turns = vec![
        vec![read_call("read_before_clear", file)],
        text("Read it."),
        vec![edit],
        text("Done."),
    ];
    let places = Places {
        working: vec![PathBuf::from(fixture_path!("ws"))],
        home: None,
    };
    let mut policy = Policy::default();
    policy.mode = permission::Mode::AcceptEdits;
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        turns,
        policy,
        None,
        places,
        vec![(file.into(), b"before".to_vec())],
    );
    // Reading the outside file asks; Yes reads it at once.
    shell.enter("Read the file.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(matches!(
        record.provider.requests()[1].messages.last(),
        Some(Message::UserBlocks(blocks)) if matches!(
            &blocks[0], Content::ToolResult(result) if result.content.contains("before")
        )
    ));
    shell.conversation.clear(cleared_journal(&scratch));
    shell.prompt("Edit the file.");
    let requests = record.provider.requests();
    assert!(
        matches!(
            requests[3].messages.last(),
            Some(Message::UserBlocks(blocks)) if matches!(
                &blocks[0], Content::ToolResult(result) if result.content.contains("has not been read")
            )
        ),
        "{:?}",
        requests[3].messages
    );
}

/// A fresh journal for [`Conversation::clear`], as /clear opens one.
fn cleared_journal(scratch: &Scratch) -> Recorder {
    Recorder::new(Box::new(Writer::create(
        scratch.0.join("new.jsonl"),
        Path::new(r"D:\p\ws"),
        Entrypoint::Shell,
    )))
}

/// The comparator keeps a Session's grants through /clear (measured on the pinned 2.1.337 on
/// 2026-12-14; ticket 34's comment of that day holds the runs). The read rule the Read prompt's
/// choice 2 added still runs a Read of that folder unasked, and the folder the Bash prompt's
/// choice 2 granted is still a working directory, which the new Session's environment message
/// names.
#[test]
#[cfg(windows)]
fn clear_keeps_the_folder_and_the_read_rule_the_prompts_granted() {
    let scratch = Scratch::new("clear-keeps-grants");
    let mut boot = Boot::default();
    let (outside, beside) = (r"D:\q\outside\notes.txt", r"D:\p\beside.txt");
    let turns = vec![
        vec![read_call("read_before_clear", outside)],
        text("Done 1."),
        vec![bash_call("bash_before_clear", "mkdir -p ../x", "Create x")],
        text("Done 2."),
        vec![read_call("read_after_clear", outside)],
        vec![read_call("read_beside_after_clear", beside)],
        text("All done."),
    ];
    let files = vec![
        (outside.into(), b"outside line\n".to_vec()),
        (beside.into(), b"beside line\n".to_vec()),
    ];
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        turns,
        Policy::default(),
        None,
        read_places(),
        files,
    );
    for prompt in ["First.", "Second."] {
        shell.enter(prompt);
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
        shell.key(Key::Char('2'));
        shell.wait(|shell| !shell.conversation.busy());
    }
    assert_eq!(record.ran(), ["mkdir -p ../x"]);

    shell.conversation.clear(cleared_journal(&scratch));
    shell.enter("Third.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some() || !shell.conversation.busy());
    assert!(
        shell.conversation.panel(WIDTH).is_none(),
        "a Read asked again: {:#?}",
        shell.screen()
    );
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 7);
    let environment = requests[4].context.environment.as_deref().unwrap();
    assert!(
        environment.contains(" - Additional working directories:\n  - D:\\p\n"),
        "{environment}"
    );
    for (request, line) in [(5, "outside line"), (6, "beside line")] {
        assert!(
            matches!(
                requests[request].messages.last(),
                Some(Message::UserBlocks(blocks)) if matches!(
                    &blocks[0], Content::ToolResult(result) if result.content.contains(line)
                )
            ),
            "{:?}",
            requests[request].messages
        );
    }
}

/// The comparator keeps the mode and the folder of the Write prompt's choice 2 through /clear
/// (the same measurement): the footer still shows accept edits, the new Session's environment
/// message names the folder, and Writes there and in the workspace run unasked.
#[test]
#[cfg(windows)]
fn clear_keeps_accept_edits_and_the_folder_its_choice_granted() {
    let scratch = Scratch::new("clear-keeps-accept-edits");
    let mut boot = Boot::default();
    let turns = vec![
        vec![write_call(
            "write_before_clear",
            r"D:\p\outside\new.txt",
            "one\n",
        )],
        text("Done 1."),
        vec![write_call(
            "write_after_clear",
            r"D:\p\outside\new2.txt",
            "two\n",
        )],
        vec![write_call(
            "write_inside_after_clear",
            r"D:\p\ws\in.txt",
            "three\n",
        )],
        text("All done."),
    ];
    let (mut shell, record) = edit_shell(&mut boot, turns);
    shell.enter("First.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Char('2'));
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(shell.screen()[39], ACCEPT_EDITS_FOOTER);

    shell.conversation.clear(cleared_journal(&scratch));
    assert_eq!(shell.screen()[39], ACCEPT_EDITS_FOOTER);
    shell.enter("Second.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some() || !shell.conversation.busy());
    assert!(
        shell.conversation.panel(WIDTH).is_none(),
        "a Write asked again: {:#?}",
        shell.screen()
    );
    assert_eq!(
        record.file(r"D:\p\outside\new2.txt").as_deref(),
        Some("two\n")
    );
    assert_eq!(record.file(r"D:\p\ws\in.txt").as_deref(), Some("three\n"));
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 5);
    let environment = requests[2].context.environment.as_deref().unwrap();
    assert!(
        environment.contains(" - Additional working directories:\n  - D:\\p\\outside\n"),
        "{environment}"
    );
}

/// As [`tool_shell`], judged against `places`, with `files` for a Read to find.
fn tool_shell_in<'a>(
    boot: &'a mut Boot,
    turns: Vec<Vec<Content>>,
    policy: Policy,
    held: Option<(&'static str, Arc<std::sync::atomic::AtomicBool>)>,
    places: Places,
    files: Vec<(PathBuf, Vec<u8>)>,
) -> (Shell<'a>, ToolRecord) {
    let provider = anthropic().turns(turns).shared();
    tool_shell_with(boot, provider, policy, held, places, files, false)
}

/// Drive the permission dialog with print mode's tool inventory.
fn with_permission_questions<E: Effects>(actions: Actions<E>) -> Actions<E> {
    actions.for_client(
        ClientCapabilities {
            permission_question: true,
            ..ClientCapabilities::none()
        },
        Entrypoint::Print,
    )
}

fn tool_shell_with<'a>(
    boot: &'a mut Boot,
    provider: Arc<Recording>,
    policy: Policy,
    held: Option<(&'static str, Arc<std::sync::atomic::AtomicBool>)>,
    places: Places,
    files: Vec<(PathBuf, Vec<u8>)>,
    interactive: bool,
) -> (Shell<'a>, ToolRecord) {
    tool_shell_prepared(
        boot,
        provider,
        policy,
        held,
        places,
        files,
        interactive,
        |_| {},
    )
}

/// [`tool_shell_with`], its tools once `prepare` had them.
#[allow(clippy::too_many_arguments)]
fn tool_shell_prepared<'a>(
    boot: &'a mut Boot,
    provider: Arc<Recording>,
    policy: Policy,
    held: Option<(&'static str, Arc<std::sync::atomic::AtomicBool>)>,
    places: Places,
    files: Vec<(PathBuf, Vec<u8>)>,
    interactive: bool,
    prepare: impl FnOnce(&mut Actions<Box<dyn Effects + Send>>),
) -> (Shell<'a>, ToolRecord) {
    let (conversation, _) = talk(chat(std::slice::from_ref(&provider)));
    let ran = Arc::new(Mutex::new(Vec::new()));
    let files = Arc::new(Mutex::new(files));
    let ended = Arc::new(Mutex::new(Vec::new()));
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: ran.clone(),
        held,
        files: files.clone(),
        ended: ended.clone(),
    });
    let actions = Actions::new(policy, places, effects);
    let judgement = actions.judgement();
    let mut actions = if interactive {
        actions.for_client(ClientCapabilities::all(), Entrypoint::Shell)
    } else {
        with_permission_questions(actions)
    };
    prepare(&mut actions);
    let actions = Arc::new(Mutex::new(actions));
    let rules = Arc::new(Mutex::new(Vec::new()));
    let saved = rules.clone();
    let save_rule: SaveRule = Box::new(move |rule: &Rule| saved.lock().unwrap().push(rule.text()));
    let mut shell = shell(boot, conversation.with_actions(actions, save_rule));
    shell.login_recording(provider.id());
    shell.transcript.clear();
    (
        shell,
        ToolRecord {
            provider,
            judgement,
            ran,
            rules,
            files,
            ended,
        },
    )
}

fn bash_call(id: &str, command: &str, description: &str) -> Content {
    let input = serde_json::json!({"command": command, "description": description});
    let serde_json::Value::Object(input) = input else {
        unreachable!()
    };
    Content::ToolUse(ToolUse {
        id: id.into(),
        name: "Bash".into(),
        input,
    })
}

#[test]
fn auto_compact_uses_the_shell_workspace() {
    let scratch = Scratch::new("auto-compact-workspace");
    let project = scratch.0.join(".ryuzi");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("settings.json"),
        r#"{"autoCompactWindow":100000}"#,
    )
    .unwrap();
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        vec![
            text("One."),
            text("Two."),
            text("<summary>Short.</summary>"),
            text("Done."),
        ],
        Policy::default(),
        None,
        Places {
            working: vec![scratch.0.clone()],
            home: None,
        },
        Vec::new(),
    );
    for prompt in [
        "First.".to_owned(),
        "Second.".to_owned(),
        "x".repeat(400_000),
    ] {
        shell.conversation.submit(
            prompt.as_str().into(),
            Instant::now(),
            &mut shell.transcript,
        );
        finish_turn(&mut shell);
    }
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4);
    assert!(requests[2].context.compacting);
}

/// The comparator writes `trigger:_?"auto":"manual"` on the boundary.
#[test]
fn auto_compact_marks_the_shell_boundary_automatic() {
    let scratch = Scratch::new("auto-compact-trigger");
    let project = scratch.0.join(".ryuzi");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("settings.json"),
        r#"{"autoCompactWindow":100000}"#,
    )
    .unwrap();
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        vec![
            text("One."),
            text("Two."),
            text("<summary>Short.</summary>"),
            text("Done."),
        ],
        Policy::default(),
        None,
        Places {
            working: vec![scratch.0.clone()],
            home: None,
        },
        Vec::new(),
    );
    let writer = Writer::create(path.clone(), &scratch.0, Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    for prompt in [
        "First.".to_owned(),
        "Second.".to_owned(),
        "x".repeat(400_000),
    ] {
        shell.conversation.submit(
            prompt.as_str().into(),
            Instant::now(),
            &mut shell.transcript,
        );
        finish_turn(&mut shell);
    }
    assert!(record.provider.requests()[2].context.compacting);
    drop(shell);
    let triggers: Vec<_> = std::fs::read_to_string(&path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|record| record["subtype"] == "compact_boundary")
        .map(|record| {
            assert_eq!(record["compactMetadata"]["trigger"], "auto");
            assert!(record.get("trigger").is_none());
            // The waiting prompt counts on both sides, as the comparator records it before the
            // compaction (f07-24-auto/print-pct): 400000 bytes at four a token.
            for key in ["preTokens", "postTokens"] {
                assert!(record["compactMetadata"][key].as_u64().unwrap() >= 100_000);
            }
            record["compactMetadata"]["trigger"].clone()
        })
        .collect();
    assert_eq!(triggers, ["auto"]);
}

#[test]
fn auto_compact_counts_the_last_shell_reply_and_the_pending_prompt() {
    let scratch = Scratch::new("auto-compact-live");
    let project = scratch.0.join(".ryuzi");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("settings.json"),
        r#"{"autoCompactWindow":100000}"#,
    )
    .unwrap();
    let mut boot = Boot::default();
    let mut provider = anthropic().replying(&[
        "One.",
        "Two.",
        "Three.",
        "<summary>Short.</summary>",
        "Done.",
    ]);
    provider.input_tokens = 99_990;
    provider.output_tokens = 5;
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        Places {
            working: vec![scratch.0.clone()],
            home: None,
        },
        Vec::new(),
        false,
    );
    for prompt in [
        "First.",
        "Second.",
        "Third.",
        "This prompt crosses the window.",
    ] {
        shell.enter(prompt);
        finish_turn(&mut shell);
    }
    let requests = record.provider.requests();
    assert_eq!(
        requests
            .iter()
            .map(|r| r.context.compacting)
            .collect::<Vec<_>>(),
        [false, false, false, true, false]
    );
}

/// A failed automatic compaction leaves no notice and sends the prompt with the conversation
/// unchanged. The comparator reports a failed summary only for `/compact`: its
/// "Error during compaction" line is that command's output (exhaustion-v2/shell-400), and its
/// failure notification is skipped for an automatic compaction (chunk-apeq4vjx.js, Dyo).
#[test]
fn a_failed_automatic_compaction_shows_no_notice() {
    for renderer in [Renderer::Fullscreen, Renderer::Classic] {
        failed_automatic_compaction(renderer);
    }
}

fn failed_automatic_compaction(renderer: Renderer) {
    let scratch = Scratch::new("auto-compact-failed");
    let project = scratch.0.join(".ryuzi");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("settings.json"),
        r#"{"autoCompactWindow":100000}"#,
    )
    .unwrap();
    let mut boot = Boot::default();
    let (mut provider, gate) = anthropic()
        .turns(vec![text("One."), text("Two."), text("Three.")])
        .scripted(Vec::new(), Some(answered(400, "SUMMARY-FAIL-MARKER")));
    drop(gate);
    provider.input_tokens = 99_990;
    provider.output_tokens = 5;
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        Places {
            working: vec![scratch.0.clone()],
            home: None,
        },
        Vec::new(),
        false,
    );
    shell.composer.set_renderer(renderer);
    for prompt in [
        "First.",
        "Second.",
        "Third.",
        "This prompt crosses the window.",
    ] {
        shell.enter(prompt);
        finish_turn(&mut shell);
    }
    let requests = record.provider.requests();
    assert_eq!(
        requests
            .iter()
            .map(|r| r.context.compacting)
            .collect::<Vec<_>>(),
        [false, false, false, true, false]
    );
    assert_eq!(requests[4].messages.len(), requests[3].messages.len());
    assert!(
        !shell
            .transcript
            .iter()
            .any(|entry| matches!(entry, Entry::Notice(text) if text.contains("compaction"))),
        "{:?}",
        shell.transcript
    );
    // Every Turn stays and no banner is drawn (auto-compact-screen-120x40.json, the failed
    // launches).
    let mut lines = Vec::new();
    for entry in shell.transcript.iter() {
        match entry {
            Entry::Submitted { line, .. } => lines.push(line.as_str()),
            Entry::Compacted { .. } | Entry::Summary(_) => panic!("{:?}", shell.transcript),
            _ => {}
        }
    }
    let sent = [
        "First.",
        "Second.",
        "Third.",
        "This prompt crosses the window.",
    ];
    assert_eq!(lines, sent);
}

#[test]
fn auto_compact_after_rewind_recovers_the_shell_reply_anchor() {
    let scratch = Scratch::new("auto-compact-rewind");
    let project = scratch.0.join(".ryuzi");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("settings.json"),
        r#"{"autoCompactWindow":100000}"#,
    )
    .unwrap();
    let mut boot = Boot::default();
    let mut provider = anthropic().replying(&[
        "One.",
        "Two.",
        "Three.",
        "<summary>Short.</summary>",
        "Done.",
    ]);
    provider.input_tokens = 99_990;
    provider.output_tokens = 5;
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        Policy::default(),
        None,
        Places {
            working: vec![scratch.0.clone()],
            home: None,
        },
        Vec::new(),
        false,
    );
    let writer = Writer::create(
        scratch.0.join("session.jsonl"),
        &scratch.0,
        Entrypoint::Shell,
    );
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    for prompt in ["First.", "Second.", "Third."] {
        shell.enter(prompt);
        finish_turn(&mut shell);
    }
    shell.enter("/rewind");
    for key in [Key::Up, Key::Enter, Key::Enter, Key::Esc, Key::Esc] {
        shell.key(key);
    }
    shell.enter("This prompt crosses the window.");
    finish_turn(&mut shell);
    let requests = record.provider.requests();
    assert_eq!(
        requests
            .iter()
            .map(|r| r.context.compacting)
            .collect::<Vec<_>>(),
        [false, false, false, true, false]
    );
}

fn text(reply: &str) -> Vec<Content> {
    vec![Content::Text(reply.into())]
}

#[track_caller]
fn rows(shell: &Shell, expected: &serde_json::Value) {
    let screen = shell.screen();
    for (index, row) in expected.as_object().unwrap() {
        let i = index.parse::<usize>().unwrap();
        let want = row
            .as_str()
            .unwrap()
            .replace(" · ← for agents", "")
            .replace("Claude", "Ryuzi");
        if want.ends_with("ctrl+g to edit in Notepad") {
            let hint = format!("ctrl+g to edit in {}", composer::editor_name());
            assert_eq!(screen[i], format!("{hint:>118}"));
        } else if shell.conversation.busy() && want.starts_with("● ") {
            assert_blinking(&screen[i], want.strip_prefix("● ").unwrap());
        } else {
            assert_eq!(screen[i], want, "row {i}");
        }
    }
}

/// A group row's first two cells blink between '● ' and two spaces.
fn assert_blinking(row: &str, text: &str) {
    assert!(
        row == format!("● {text}") || row == format!("  {text}"),
        "{row:?} is not the blinking row {text:?}"
    );
}

/// The Bash prompt's rows from its rule to its hint for `mkdir marker` in D:\p\ws, with `focus`
/// on a choice from 0: the comparator's layout without its auto-mode choice (ADR 0025). The hint
/// offers Tab to amend while Yes or No has focus
/// (fixtures/authorization/bash-prompt-amend-120x40.json).
fn mkdir_prompt(focus: usize) -> Vec<String> {
    let marker = |index| if index == focus { '❯' } else { ' ' };
    let mut rows = vec![
        "─".repeat(WIDTH),
        " Bash command".to_owned(),
        " Create a marker directory".to_owned(),
        String::new(),
        "╌".repeat(WIDTH),
        " mkdir marker".to_owned(),
        "╌".repeat(WIDTH),
        String::new(),
        " Do you want to proceed?".to_owned(),
    ];
    let choices = [
        "Yes",
        &format!(
            "Yes, and always allow access to {} from this project",
            fixture_path!("ws")
        ),
        "No",
    ];
    for (index, label) in choices.iter().enumerate() {
        rows.push(format!(" {} {}. {label}", marker(index), index + 1));
    }
    let hint = match focus {
        1 => " Esc to cancel",
        _ => " Esc to cancel · Tab to amend",
    };
    rows.extend([String::new(), hint.to_owned()]);
    rows
}

/// Types `text` key by key.
fn type_text(shell: &mut Shell<'_>, text: &str) {
    for c in text.chars() {
        shell.key(Key::Char(c));
    }
}

/// fixtures/authorization/bash-prompt-amend-120x40.json, the steps: Tab on No turns its row into
/// an input whose placeholder asks what to do differently, with the cursor cell on its first
/// character and the hint without Tab. Enter with words refuses the call with them as the reason
/// and sends the request at once, with no interruption; the next call's group counts the refused
/// one, and an Esc on its prompt leaves both calls not run.
#[test]
fn no_with_words_refuses_the_call_and_the_turn_goes_on() {
    let mut boot = Boot::default();
    let first = bash_call(
        "toolu_c08_080901",
        "mkdir marker",
        "Create a marker directory",
    );
    let second = bash_call(
        "toolu_c08_080902",
        "mkdir marker2",
        "Create the second marker directory",
    );
    let turns = vec![vec![first.clone()], vec![second], text("Second answer.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Create the marker directory.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    assert_eq!(shell.screen()[26..], mkdir_prompt(0));
    shell.key(Key::Down);
    shell.key(Key::Down);
    assert_eq!(shell.screen()[26..], mkdir_prompt(2));
    shell.key(Key::Tab);
    let screen = shell.screen();
    assert_eq!(
        screen[37],
        " ❯ 3. No, and tell Ryuzi what to do differently"
    );
    assert_eq!(screen[39], " Esc to cancel");
    assert_eq!(shell.inverse(), [(37, 10)]);
    type_text(&mut shell, "Use marker2 instead.");
    assert_eq!(shell.screen()[37], " ❯ 3. No, Use marker2 instead.");
    assert_eq!(shell.inverse(), [(37, 30)]);
    shell.key(Key::Enter);
    shell.wait(|shell| {
        shell
            .conversation
            .panel(WIDTH)
            .is_some_and(|rows| rows.iter().any(|row| row == " mkdir marker2"))
    });
    let screen = shell.screen();
    assert_blinking(&screen[8], "Creating the second marker directory");
    // The comparator draws a no-break space before the count, here as after the Turn
    // (differential of wave 10; the fixture writes it as a space).
    assert_eq!(screen[9], "  ⎿ \u{a0}1 action not run · rejected");
    assert_eq!(screen[10], "  ⎿  $ mkdir marker2");
    assert_eq!(screen[35], " ❯ 1. Yes");
    assert_eq!(screen[39], " Esc to cancel · Tab to amend");
    let said =
        "The user doesn't want to proceed with this tool use. The tool use was rejected (eg. \
                if it was a file edit, the new_string was NOT written to the file). To tell you \
                how to proceed, the user said:\nUse marker2 instead.";
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[1].messages[1..],
        [
            Message::AssistantBlocks(vec![first]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
                "toolu_c08_080901",
                said
            ))]),
        ]
    );
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(
        screen[8..=11],
        [
            "  Did not run 2 calls",
            "  ⎿ \u{a0}$ mkdir marker",
            "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?",
            "  ⎿ \u{a0}1 action not run · rejected",
        ]
    );
    assert!(record.ran().is_empty(), "nothing runs");
    assert_eq!(record.provider.requests().len(), 2);
}

/// The same fixture's Yes case: Tab on Yes opens its input and a second Tab closes it; Enter with
/// words runs the call, sends the words after its result in the same message, and draws them as a
/// prompt row under the call's row.
#[test]
fn yes_with_words_runs_the_call_and_sends_them_after_its_result() {
    let mut boot = Boot::default();
    let call = bash_call(
        "toolu_c08_080901",
        "mkdir marker",
        "Create a marker directory",
    );
    let turns = vec![vec![call.clone()], text("Amend done.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Create the marker directory.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Tab);
    let screen = shell.screen();
    assert_eq!(screen[35], " ❯ 1. Yes, and tell Ryuzi what to do next");
    assert_eq!(screen[39], " Esc to cancel");
    assert_eq!(shell.inverse(), [(35, 11)]);
    shell.key(Key::Tab);
    assert_eq!(shell.screen()[26..], mkdir_prompt(0));
    assert_eq!(shell.inverse(), []);
    shell.key(Key::Tab);
    // The cursor cell follows a typed space too: after 'Then ' it is the cell after the space
    // (parity check, evidence c4a9bb08-d078-443d-b1be-6eef96efc524, amend-yes).
    type_text(&mut shell, "Then ");
    assert_eq!(shell.screen()[35], " ❯ 1. Yes, Then");
    assert_eq!(shell.inverse(), [(35, 16)]);
    type_text(&mut shell, "report the path.");
    assert_eq!(shell.screen()[35], " ❯ 1. Yes, Then report the path.");
    assert_eq!(shell.inverse(), [(35, 32)]);
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), ["mkdir marker"]);
    let screen = shell.screen();
    assert_eq!(screen[8], "  Ran 1 shell command");
    assert_eq!(screen[10], "❯ Then report the path.");
    assert_eq!(screen[12], "● Amend done.");
    assert!(screen[14].starts_with("✻ Worked for "), "{:?}", screen[14]);
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    let result = ToolResult::ran(
        "toolu_c08_080901",
        "(Bash completed with no output)",
        Some(false),
    );
    assert_eq!(
        requests[1].messages[1..],
        [
            Message::AssistantBlocks(vec![call]),
            Message::UserBlocks(vec![
                Content::ToolResult(result),
                Content::Text("Then report the path.".into()),
            ]),
        ]
    );
}

/// The same fixture's toggle case: Enter on an empty No input is a plain No.
#[test]
fn an_empty_amend_on_no_is_a_plain_no() {
    let mut boot = Boot::default();
    let call = bash_call(
        "toolu_c08_080901",
        "mkdir marker",
        "Create a marker directory",
    );
    let turns = vec![vec![call], text("Second answer.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Create the marker directory.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Tab);
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(
        screen[8..=10],
        [
            "  Did not run 1 call",
            "  ⎿ \u{a0}$ mkdir marker",
            "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?",
        ]
    );
    assert!(record.ran().is_empty());
    assert_eq!(record.provider.requests().len(), 1);
}

/// A shell whose Turn asks about `mkdir marker`, with the prompt drawn, and the Turn's record;
/// the reply after the call is 'Amend done.'.
fn mkdir_asked(boot: &mut Boot) -> (Shell<'_>, ToolRecord, Content) {
    let call = bash_call(
        "toolu_c08_080901",
        "mkdir marker",
        "Create a marker directory",
    );
    let turns = vec![vec![call.clone()], text("Amend done.")];
    let (mut shell, record) = tool_shell(boot, turns, Policy::default(), None);
    shell.enter("Create the marker directory.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    assert_eq!(shell.screen()[26..], mkdir_prompt(0));
    (shell, record, call)
}

/// Up and Down while Yes is an input that holds words (the comparator measured on the Bash
/// prompt, 2026-12-14; ticket 34's comment of that day lists the cases): the focus moves and the
/// input stays open, its row keeping the words without the marker or a cursor cell, and the hint
/// offers no Tab on choice 2. Back on Yes the cursor cell is after the words, where typing and
/// Backspace go on, and Enter answers with them.
#[test]
fn an_input_with_words_stays_open_when_the_focus_moves() {
    let mut boot = Boot::default();
    let (mut shell, record, call) = mkdir_asked(&mut boot);
    shell.key(Key::Tab);
    type_text(&mut shell, "Then report");
    assert_eq!(shell.inverse(), [(35, 22)]);
    shell.key(Key::Down);
    let screen = shell.screen();
    assert_eq!(screen[35], "   1. Yes, Then report");
    assert!(screen[36].starts_with(" ❯ 2. Yes, and always allow"));
    assert_eq!(screen[39], " Esc to cancel");
    assert_eq!(shell.inverse(), []);
    shell.key(Key::Up);
    let screen = shell.screen();
    assert_eq!(screen[35], " ❯ 1. Yes, Then report");
    assert!(screen[36].starts_with("   2. Yes, and always allow"));
    assert_eq!(screen[39], " Esc to cancel");
    assert_eq!(shell.inverse(), [(35, 22)]);
    shell.key(Key::Char('X'));
    assert_eq!(shell.screen()[35], " ❯ 1. Yes, Then reportX");
    assert_eq!(shell.inverse(), [(35, 23)]);
    shell.key(Key::Backspace);
    shell.key(Key::Backspace);
    assert_eq!(shell.screen()[35], " ❯ 1. Yes, Then repor");
    assert_eq!(shell.inverse(), [(35, 21)]);
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), ["mkdir marker"]);
    assert_eq!(shell.screen()[10], "❯ Then repor");
    let result = ToolResult::ran(
        "toolu_c08_080901",
        "(Bash completed with no output)",
        Some(false),
    );
    assert_eq!(
        record.provider.requests()[1].messages[1..],
        [
            Message::AssistantBlocks(vec![call]),
            Message::UserBlocks(vec![
                Content::ToolResult(result),
                Content::Text("Then repor".into()),
            ]),
        ]
    );
}

/// An input with nothing typed closes when the focus leaves it, and its choice is a plain one
/// again when the focus comes back, with Tab offered (the same measurement, on Yes and on No).
#[test]
fn an_empty_input_closes_when_the_focus_leaves_it() {
    let mut boot = Boot::default();
    let (mut shell, record, _) = mkdir_asked(&mut boot);
    shell.key(Key::Tab);
    shell.key(Key::Down);
    assert_eq!(shell.screen()[26..], mkdir_prompt(1));
    assert_eq!(shell.inverse(), []);
    shell.key(Key::Up);
    assert_eq!(shell.screen()[26..], mkdir_prompt(0));
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Tab);
    assert_eq!(shell.inverse(), [(37, 10)]);
    shell.key(Key::Up);
    assert_eq!(shell.screen()[26..], mkdir_prompt(1));
    shell.key(Key::Down);
    assert_eq!(shell.screen()[26..], mkdir_prompt(2));
    assert_eq!(shell.inverse(), []);
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(record.ran().is_empty());
    assert_eq!(record.provider.requests().len(), 1);
}

/// Up and Down inside the No input (the same measurement). Up puts the cursor cell on the words'
/// first character and Down after their last, whether or not the focus moves as well: a Down on
/// the last choice moves only the cursor, the Up that undoes it likewise, and the next Up leaves
/// for choice 2 with the cursor at the start, where it still is when the focus comes back, by
/// Down or by Up around from Yes. A character typed there goes before the words, and Backspace
/// at the start removes nothing. Yes offers Tab while No's input is open.
#[test]
fn up_and_down_move_the_cursor_of_an_open_input() {
    let mut boot = Boot::default();
    let (mut shell, record, call) = mkdir_asked(&mut boot);
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Tab);
    type_text(&mut shell, "Use marker2");
    assert_eq!(shell.inverse(), [(37, 21)]);
    shell.key(Key::Down);
    assert_eq!(shell.screen()[37], " ❯ 3. No, Use marker2");
    assert_eq!(shell.inverse(), [(37, 21)]);
    shell.key(Key::Up);
    assert_eq!(shell.screen()[37], " ❯ 3. No, Use marker2");
    assert_eq!(shell.inverse(), [(37, 10)]);
    shell.key(Key::Up);
    let screen = shell.screen();
    assert!(screen[36].starts_with(" ❯ 2. Yes, and always allow"));
    assert_eq!(screen[37], "   3. No, Use marker2");
    assert_eq!(screen[39], " Esc to cancel");
    assert_eq!(shell.inverse(), []);
    shell.key(Key::Down);
    assert_eq!(shell.screen()[37], " ❯ 3. No, Use marker2");
    assert_eq!(shell.inverse(), [(37, 10)]);
    shell.key(Key::Down);
    assert_eq!(shell.inverse(), [(37, 21)]);
    shell.key(Key::Up);
    shell.key(Key::Up);
    shell.key(Key::Up);
    let screen = shell.screen();
    assert_eq!(screen[35], " ❯ 1. Yes");
    assert_eq!(screen[37], "   3. No, Use marker2");
    assert_eq!(screen[39], " Esc to cancel · Tab to amend");
    shell.key(Key::Up);
    assert_eq!(shell.screen()[37], " ❯ 3. No, Use marker2");
    assert_eq!(shell.inverse(), [(37, 10)]);
    shell.key(Key::Backspace);
    assert_eq!(shell.screen()[37], " ❯ 3. No, Use marker2");
    shell.key(Key::Char('X'));
    assert_eq!(shell.screen()[37], " ❯ 3. No, XUse marker2");
    assert_eq!(shell.inverse(), [(37, 11)]);
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(record.ran().is_empty());
    let said =
        "The user doesn't want to proceed with this tool use. The tool use was rejected (eg. \
                if it was a file edit, the new_string was NOT written to the file). To tell you \
                how to proceed, the user said:\nXUse marker2";
    assert_eq!(
        record.provider.requests()[1].messages[1..],
        [
            Message::AssistantBlocks(vec![call]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
                "toolu_c08_080901",
                said
            ))]),
        ]
    );
}

/// Words stay with their own choice (the same measurement): while Yes holds words, No offers Tab
/// and Enter on it is a plain No.
#[test]
fn enter_on_no_leaves_out_the_words_yes_holds() {
    let mut boot = Boot::default();
    let (mut shell, record, _) = mkdir_asked(&mut boot);
    shell.key(Key::Tab);
    type_text(&mut shell, "Then report");
    shell.key(Key::Down);
    shell.key(Key::Down);
    let screen = shell.screen();
    assert_eq!(screen[35], "   1. Yes, Then report");
    assert_eq!(screen[37], " ❯ 3. No");
    assert_eq!(screen[39], " Esc to cancel · Tab to amend");
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(
        shell.screen()[8..=10],
        [
            "  Did not run 1 call",
            "  ⎿ \u{a0}$ mkdir marker",
            "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?",
        ]
    );
    assert!(record.ran().is_empty());
    assert_eq!(record.provider.requests().len(), 1);
}

/// Yes and No can both be inputs, each with its own words (the same measurement), and a
/// choice's digit pressed from another choice answers with the words that choice holds.
#[test]
fn a_digit_answers_with_the_words_its_choice_holds() {
    let mut boot = Boot::default();
    let (mut shell, record, call) = mkdir_asked(&mut boot);
    shell.key(Key::Tab);
    type_text(&mut shell, "Then report");
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Tab);
    type_text(&mut shell, "Use marker2");
    let screen = shell.screen();
    assert_eq!(screen[35], "   1. Yes, Then report");
    assert_eq!(screen[37], " ❯ 3. No, Use marker2");
    assert_eq!(shell.inverse(), [(37, 21)]);
    shell.key(Key::Up);
    let screen = shell.screen();
    assert_eq!(screen[35], "   1. Yes, Then report");
    assert_eq!(screen[37], "   3. No, Use marker2");
    assert_eq!(shell.inverse(), []);
    shell.key(Key::Char('1'));
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), ["mkdir marker"]);
    assert_eq!(shell.screen()[10], "❯ Then report");
    let result = ToolResult::ran(
        "toolu_c08_080901",
        "(Bash completed with no output)",
        Some(false),
    );
    assert_eq!(
        record.provider.requests()[1].messages[1..],
        [
            Message::AssistantBlocks(vec![call]),
            Message::UserBlocks(vec![
                Content::ToolResult(result),
                Content::Text("Then report".into()),
            ]),
        ]
    );
}

/// Esc inside an open input, on Yes or on No, with words or without, is the prompt's Esc (the
/// same measurement): a plain No, the words dropped, no request, and the composer back and
/// empty, so that an Enter after it sends nothing.
#[test]
fn esc_inside_an_input_is_a_plain_no() {
    for (downs, words) in [(0, "Then report"), (2, "Use marker2"), (0, "")] {
        let mut boot = Boot::default();
        let (mut shell, record, _) = mkdir_asked(&mut boot);
        for _ in 0..downs {
            shell.key(Key::Down);
        }
        shell.key(Key::Tab);
        type_text(&mut shell, words);
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
        let rows = [
            "  Did not run 1 call",
            "  ⎿ \u{a0}$ mkdir marker",
            "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?",
        ];
        let screen = shell.screen();
        assert_eq!(screen[8..=10], rows);
        assert_eq!(screen[37].trim_end_matches('\u{a0}'), "❯");
        shell.key(Key::Enter);
        assert!(!shell.conversation.busy());
        assert_eq!(shell.screen()[8..=10], rows);
        assert!(record.ran().is_empty());
        assert_eq!(record.provider.requests().len(), 1);
    }
}

const DEFAULT_FOOTER: &str = "  ⏸ manual mode on · ? for shortcuts";
const ACCEPT_EDITS_FOOTER: &str = "  ⏵⏵ accept edits on (shift+tab to cycle)";
const PLAN_FOOTER: &str = "  ⏸ plan mode on (shift+tab to cycle)";

fn mode_from_other_workspace(id: &str) -> Option<SavedMode> {
    use crate::adapters::output::journal::Projects;
    use crate::application::session::Store;
    let scratch = Scratch::new("other-workspace");
    let mut store = Projects {
        data: scratch.0.clone(),
        workspace: scratch.0.clone(),
        entrypoint: Entrypoint::Shell,
        recipient: None,
    };
    store
        .create(id)
        .append_prompt(&routed("First."), Some(Mode::AcceptEdits))
        .unwrap();
    let saved = store.find(id).unwrap();
    assert_eq!(
        store.read(&saved).saved_mode,
        Some(SavedMode::PromptOrKey(Mode::AcceptEdits))
    );
    store.workspace = scratch.0.join("other");
    let found = store.find(id).unwrap();
    assert_eq!(found.location, saved.location);
    store.open(&found).unwrap().1.saved_mode
}

#[test]
fn resume_mode_measurements() {
    use crate::adapters::output::journal::Projects;
    use crate::application::session::Store;
    use Mode::{AcceptEdits as A, BypassPermissions as B, Default as D, DontAsk as N, Plan as P};
    use ModeOpening::{Launch, Picker};
    let uuid = "11111111-1111-4111-8111-111111111111";
    let id = cli::Reopen::Resume(uuid.into());
    let resume = Launch(Entrypoint::Shell, &id);
    let continue_session = Launch(Entrypoint::Shell, &cli::Reopen::Continue);
    let fork_id = cli::Reopen::Fork {
        source: Box::new(id.clone()),
        id: None,
    };
    let fork = Launch(Entrypoint::Shell, &fork_id);
    let continue_fork = cli::Reopen::Fork {
        source: Box::new(cli::Reopen::Continue),
        id: None,
    };
    let named_fork = cli::Reopen::Fork {
        source: Box::new(id.clone()),
        id: Some("22222222-2222-4222-8222-222222222222".into()),
    };
    let print = Launch(Entrypoint::Print, &id);
    let fork_latest = Launch(Entrypoint::Shell, &continue_fork);
    let named_continue = cli::Reopen::Fork {
        source: Box::new(cli::Reopen::Continue),
        id: Some(uuid.into()),
    };
    #[rustfmt::skip]
    let cases = [
        // MEASURED-1 through MEASURED-4. Saved, settings default, option, opening, expected.
        ("rm-accept", Some(A), None, None, resume, A),
        ("rm-key-accept", Some(A), None, None, resume, A),
        ("rm-key-plan", Some(P), None, None, resume, P),
        ("rm-plan-left", Some(D), None, None, resume, D),
        ("rm-option-wins", Some(P), None, Some(D), resume, D),
        ("rm-continue", Some(P), None, None, continue_session, P),
        ("rs-set-plan-left", Some(D), Some(P), None, resume, P),
        ("rs-set-accept-saved-plan", Some(P), Some(A), None, resume, P),
        ("rs-set-default-saved-accept", Some(A), Some(D), None, resume, A),
        ("rs-picker-plan", Some(P), None, None, Picker, P),
        ("rs-picker-default", Some(D), None, Some(A), Picker, A),
        ("rs-fork", Some(P), None, None, fork, D),
        ("rp-accept", Some(A), None, None, Picker, D),
        ("rp-plan-saved-accept", Some(A), None, Some(P), Picker, P),
        ("rp-default-saved-plan", Some(P), None, Some(D), Picker, P),
        ("rp-accept-saved-plan", Some(P), None, Some(A), Picker, P),
        ("rc-continue-accept", Some(A), None, None, continue_session, A),
        ("rf-fork-accept", Some(A), None, None, fork, A),
        ("rs-set-plan-saved-accept", Some(A), Some(P), None, resume, A),
        ("rk-accept-then-plan", Some(P), None, None, resume, P),
        ("rk-default-then-accept", Some(A), None, None, resume, A),
        ("rk-accept-then-default", Some(D), None, None, resume, D),
        ("rc-set-plan-saved-accept", Some(A), Some(P), None, continue_session, A),
        ("rc-set-accept-saved-plan", Some(P), Some(A), None, continue_session, P),
        ("rf-continue-fork-accept", Some(A), None, None, fork_latest, A),
        ("rf-set-plan-saved-accept", Some(A), Some(P), None, fork, A),
        ("rs-set-dontask-saved-accept", Some(A), Some(N), None, resume, A),
        ("rp-dontask-saved-plan", Some(P), None, Some(N), Picker, P),
        // Unmeasured changes keep the launch mode.
        ("resume-dontAsk-plan", Some(P), Some(N), None, resume, N),
        ("resume-bypass-accept", Some(A), Some(B), None, resume, B),
        ("resume-bypass", Some(P), Some(B), None, resume, B),
        ("picker-dontAsk-accept", Some(A), Some(N), None, Picker, N),
        ("picker-bypass", Some(P), Some(B), None, Picker, B),
        ("continue-dontAsk-plan", Some(P), Some(N), None, continue_session, N),
        ("continue-dontAsk", Some(A), Some(N), None, continue_session, N),
        ("continue-bypass", Some(A), Some(B), None, continue_session, B),
        ("continue-fork-plan", Some(A), Some(P), None, fork_latest, P),
        ("continue-fork-saved-plan", Some(P), None, None, fork_latest, D),
        ("continue-fork-dontAsk", Some(A), Some(N), None, fork_latest, N),
        ("continue-fork-bypass", Some(A), Some(B), None, fork_latest, B),
        ("continue-fork-option", Some(A), None, Some(D), fork_latest, D),
        ("named-continue-fork", Some(A), None, None, Launch(Entrypoint::Shell, &named_continue), D),
        ("named-fork", Some(A), None, None, Launch(Entrypoint::Shell, &named_fork), D),
        ("fork-accept", Some(P), Some(A), None, fork, A),
        ("fork-dontAsk", Some(A), Some(N), None, fork, N),
        ("fork-bypass", Some(A), Some(B), None, fork, B),
        ("dontAsk", Some(N), None, None, resume, D),
        ("bypass", Some(B), Some(P), None, resume, P),
        ("unknown", Mode::parse("future"), Some(P), None, resume, P),
        ("unreadable", None, None, None, resume, D),
        ("print-accept", Some(A), None, None, print, D),
        ("print-plan", Some(P), Some(A), None, print, A),
        ("bare-resume", Some(A), None, None, Launch(Entrypoint::Shell, &cli::Reopen::Pick), D),
        ("fork-option", Some(A), None, Some(D), fork, D),
        ("continue-option", Some(A), None, Some(N), continue_session, N),
    ];
    let cases = cases.map(|(name, mode, setting, option, opening, expected)| {
        (
            name,
            mode.map(SavedMode::PromptOrKey),
            setting,
            option,
            opening,
            expected,
        )
    });
    let scratch = Scratch::new("question-switch");
    let mut store = Projects {
        workspace: scratch.0.clone(),
        data: scratch.0.clone(),
        entrypoint: Entrypoint::Shell,
        recipient: None,
    };
    let mut boot = Boot::default();
    let mut shell = switch_to_accept_edits(&mut boot, Recorder::new(store.create(uuid)));
    let saved = store.find(uuid).unwrap();
    let switch = store.read(&saved).saved_mode;
    store.workspace = scratch.0.join("other");
    let foreign = store.read(&saved).saved_mode;
    store.workspace = scratch.0.clone();
    let bytes = std::fs::read(&saved.location).unwrap();
    shell.key(Key::BackTab);
    shell.key(Key::BackTab);
    drop(shell);
    let after_keys = store.open(&saved).unwrap().1.saved_mode;
    assert_eq!(after_keys, Some(SavedMode::PromptOrKey(D)));
    let mut prefix = b"{\n".to_vec();
    prefix.extend_from_slice(&bytes);
    std::fs::write(&saved.location, prefix).unwrap();
    let broken_prefix = store.read(&saved).saved_mode;
    let mut broken = bytes;
    broken.extend_from_slice(b"\n{");
    std::fs::write(&saved.location, broken).unwrap();
    let damaged = store.read(&saved).saved_mode;
    let title = cli::Reopen::Resume("title".into());
    #[rustfmt::skip]
    let questions = [
        ("other-workspace", mode_from_other_workspace(uuid), None, None, resume, D),
        // MEASURED-5.md and MEASURED-6.md, in measurement order.
        ("r5-question-switch", switch, None, None, resume, A),
        ("r6-q-dontask", switch, Some(N), None, resume, A),
        ("r6-q-continue", switch, None, None, continue_session, A),
        ("r6-q-fork", switch, None, None, fork, A),
        ("r6-q-cfork", switch, None, None, fork_latest, A),
        ("r6-q-picker", switch, None, None, Picker, D),
        ("r6-q-flag-plan", switch, None, Some(P), resume, P),
        ("r6-q-then-key", after_keys, None, None, resume, D),
        ("q-resume-plan", switch, Some(P), None, resume, P),
        ("q-continue-plan", switch, Some(P), None, continue_session, P),
        ("q-fork-plan", switch, Some(P), None, fork, P),
        ("q-cfork-plan", switch, Some(P), None, fork_latest, P),
        ("q-continue-dontAsk", switch, Some(N), None, continue_session, N),
        ("q-fork-dontAsk", switch, Some(N), None, fork, N),
        ("q-cfork-dontAsk", switch, Some(N), None, fork_latest, N),
        ("q-resume-bypass", switch, Some(B), None, resume, B),
        ("q-continue-bypass", switch, Some(B), None, continue_session, B),
        ("q-fork-bypass", switch, Some(B), None, fork, B),
        ("q-cfork-bypass", switch, Some(B), None, fork_latest, B),
        ("q-option-default", switch, None, Some(D), resume, D),
        ("q-option-dontAsk", switch, None, Some(N), resume, N),
        ("q-continue-option", switch, None, Some(D), continue_session, D),
        ("q-fork-option", switch, None, Some(D), fork, D),
        ("q-cfork-option", switch, None, Some(D), fork_latest, D),
        ("q-named-fork", switch, None, None, Launch(Entrypoint::Shell, &named_fork), D),
        ("q-named-cfork", switch, None, None, Launch(Entrypoint::Shell, &named_continue), D),
        ("q-title", switch, None, None, Launch(Entrypoint::Shell, &title), D),
        ("q-bare", switch, None, None, Launch(Entrypoint::Shell, &cli::Reopen::Pick), D),
        ("q-print", switch, None, None, print, D),
        ("q-foreign", foreign, None, None, resume, D),
        ("q-damaged", damaged, None, None, resume, D),
        ("q-damaged-prefix", broken_prefix, None, None, resume, D),
    ];
    let mut failures = Vec::new();
    for (case, saved, setting, option, opening, expected) in cases.into_iter().chain(questions) {
        let settings = permission::SourceSettings {
            default_mode: setting.map(Some),
            ..Default::default()
        };
        let launch = permission::Launch {
            mode: option,
            ..Default::default()
        };
        let start = Policy::new(&launch, &[(Source::User, &settings)], true).mode;
        let actual = resumed_mode(start, saved, &launch, opening);
        if actual != expected {
            failures.push((case, actual, expected));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn resume_mode_picker_footer_and_first_request() {
    for (case, saved, option, footer) in [
        ("rp-accept", Mode::AcceptEdits, None, DEFAULT_FOOTER),
        ("rs-picker-plan", Mode::Plan, None, PLAN_FOOTER),
        (
            "rp-accept-saved-plan",
            Mode::Plan,
            Some(Mode::AcceptEdits),
            PLAN_FOOTER,
        ),
    ] {
        let scratch = Scratch::new("picker-mode");
        let mut boot = Boot::default();
        let mut policy = Policy::default();
        policy.mode = option.unwrap_or_default();
        let (mut shell, record) = tool_shell(&mut boot, vec![text("Done.")], policy, None);
        shell.workspace = scratch.0.clone();
        shell.permissions.mode = option;
        let reopened = Reopened {
            saved_mode: Some(SavedMode::PromptOrKey(saved)),
            ..Default::default()
        };
        let opened = Opened {
            id: "picked".into(),
            recorder: cleared_journal(&scratch),
            reopened,
        };
        assert!(shell
            .resume_selected(Resume::Picker("/resume".into()), Some(opened), |_, _| {
                panic!("empty history needs no transfer")
            })
            .unwrap());
        assert_eq!(shell.screen()[39], footer, "{case}");
        shell.prompt("Next.");
        let requests = record.provider.requests();
        let messages = &requests[0].messages;
        assert_eq!(
            messages
                .iter()
                .any(crate::application::tools::plan::is_reminder),
            saved == Mode::Plan,
            "{case}"
        );
        assert!(!messages
            .iter()
            .any(crate::application::tools::plan::is_exit));
    }
}

#[test]
fn resume_mode_picker_waits_for_consent() {
    use crate::adapters::output::journal::Projects;
    use crate::application::session::Store;

    let scratch = Scratch::new("mode-consent");
    let store = Projects {
        workspace: scratch.0.clone(),
        data: scratch.0.join("data"),
        entrypoint: Entrypoint::Shell,
        recipient: None,
    };
    let id = "11111111-1111-4111-8111-111111111111";
    let mut writer = store.create(id);
    writer
        .append_prompt(&routed("Original."), Some(Mode::Plan))
        .unwrap();
    writer.append(&Record::Message(assistant("Done."))).unwrap();
    drop(writer);
    let picked = store.find(id).unwrap();

    let mut boot = Boot::default();
    let target = openai().shared();
    let launch = permission::Launch {
        mode: Some(Mode::AcceptEdits),
        ..Default::default()
    };
    let actions = shell_actions(
        &store.workspace,
        &launch,
        &[],
        &cli::Reopen::New,
        None,
        None,
    );
    let judgement = actions.lock().unwrap().judgement();
    let conversation = talk(chat(std::slice::from_ref(&target)))
        .0
        .with_actions(actions, Box::new(|_| {}));
    let mut shell = shell(&mut boot, conversation);
    shell.permissions = launch;
    shell.workspace = store.workspace.clone();
    shell.session_data = Some(store.data.clone());
    shell.login_recording("openai");
    assert!(shell.clear("/clear".into()));
    let current = store.find(&shell.session).unwrap();
    let before = judgement.lock().unwrap().clone();
    let unchanged = |shell: &Shell| {
        assert_eq!(shell.session, current.id);
        assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
        assert_eq!(*judgement.lock().unwrap(), before);
        assert!(target.requests().is_empty());
        for saved in [&current, &picked] {
            assert!(!std::fs::read_to_string(&saved.location)
                .unwrap()
                .contains("permission-mode"));
        }
    };
    for (answer, proceed) in [("\r", false), ("\x1b[A\r", true)] {
        let opened = sessions::open_selected(&store, picked.clone()).unwrap();
        assert_eq!(
            opened.reopened.saved_mode,
            Some(SavedMode::PromptOrKey(Mode::Plan))
        );
        let mut asked = false;
        let source = Resume::Picker("/resume".into());
        let switched = shell
            .resume_selected(source, Some(opened), |shell, dialog| {
                asked = true;
                unchanged(shell);
                assert!(matches!(dialog, Dialog::Transfer("openai")));
                ask_with(&mut terminal::scripted(answer), shell.boot, dialog, |_| {
                    Ok(())
                })
            })
            .unwrap();
        assert!(asked);
        assert_eq!(switched, proceed);
        if !proceed {
            unchanged(&shell);
        }
    }
    assert_eq!(shell.session, id);
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    assert!(target.requests().is_empty());
}

fn mode_rows(path: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .filter(|row: &serde_json::Value| {
            row["type"] == "permission-mode"
                || row["type"] == "user" && row["permissionMode"].is_string()
        })
        .collect()
}

#[test]
fn resume_mode_previous_keeps_current_mode() {
    for (saved, current) in [
        (Mode::AcceptEdits, Mode::Default),
        (Mode::Plan, Mode::AcceptEdits),
    ] {
        let scratch = Scratch::new("mode-previous");
        let data = scratch.0.join("data");
        let mut boot = Boot::default();
        let mut policy = Policy::default();
        policy.mode = saved;
        let (mut shell, _) =
            tool_shell(&mut boot, vec![text("First."), text("Next.")], policy, None);
        shell.workspace = scratch.0.clone();
        shell.session_data = Some(data.clone());
        assert!(shell.clear("/clear".into()));
        let previous = shell.session.clone();
        let path = crate::adapters::output::journal::path(&data, &scratch.0, &previous);
        shell.prompt("Original.");
        assert!(shell.clear("/clear".into()));
        shell.key(Key::BackTab);
        shell.key(Key::BackTab);
        assert_eq!(shell.conversation.mode(), current);
        shell.enter("/rewind");
        shell.key(Key::Home);
        approve_previous(&mut shell);
        assert_eq!(shell.session, previous);
        assert_eq!(shell.conversation.mode(), current);
        shell.prompt("Follow up.");
        let rows = mode_rows(&path);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["permissionMode"], saved.name());
        assert_eq!(rows[1]["type"], "user");
        assert_eq!(rows[1]["permissionMode"], current.name());
    }
}

fn assert_one_mode_key(path: &Path) {
    let rows = mode_rows(path);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0]["type"], "user");
    assert_eq!(rows[0]["permissionMode"], "default");
    assert_eq!(rows[1]["type"], "permission-mode");
    assert_eq!(rows[1]["modeKey"], true);
    assert_eq!(rows[1]["permissionMode"], "acceptEdits");
}

#[test]
fn resume_mode_key_before_withdrawal() {
    let scratch = Scratch::new("mode-withdraw");
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let (mut shell, provider, release) = gated_plan_turn(&mut boot, Mode::Default, vec![]);
    let writer = Writer::create(path.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.enter("A");
    shell.key(Key::BackTab);
    assert_one_mode_key(&path);
    shell.wait(|_| !provider.requests().is_empty());
    let (control, _) = shell.conversation.turn_control();
    shell.key(Key::Esc);
    assert!(control.stopped());
    assert_eq!(shell.composer.draft().text(), "A");
    assert!(shell.transcript.is_empty());
    drop(release);
    shell.wait(|s| s.conversation.can_resume());
    assert_one_mode_key(&path);
    shell.key(Key::CtrlU);
    shell.prompt("B");
    assert_eq!(provider.requests()[1].messages, [user("B")]);
}

#[test]
fn resume_mode_key_while_stopping() {
    let scratch = Scratch::new("mode-stopping");
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let call = bash_call("held", "echo held", "Print held");
    let (mut shell, record) = journal_shell(&mut boot, vec![vec![call]], allow_bash(), None, &path);
    let steps = shell.conversation.hold_steps();
    shell.enter("A");
    at_step(&steps, ToolStep::Running).send(()).unwrap();
    let resume = at_step(&steps, ToolStep::Bash);
    drop(steps);
    let (control, _) = shell.conversation.turn_control();
    shell.input_step(Instant::now(), |shell| shell.key(Key::Esc));
    assert!(control.stopped());
    shell.input_step(Instant::now(), |shell| shell.key(Key::BackTab));
    assert!(shell.conversation.turn_running());
    assert!(control.stopped());
    assert_one_mode_key(&path);
    resume.send(()).unwrap();
    finish_turn(&mut shell);
    assert_eq!(record.ran(), ["echo held"]);
    assert_eq!(record.provider.requests().len(), 1);
    assert_eq!(shell.screen()[8..=10], no_result_rows("echo held"));
    assert_one_mode_key(&path);
}

#[test]
fn resume_mode_records_the_prompt_before_a_later_key_change() {
    let scratch = Scratch::new("mode-key");
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let (mut shell, _) = journal_shell(
        &mut boot,
        vec![text("Done.")],
        Policy::default(),
        None,
        &path,
    );
    shell.key(Key::BackTab);
    assert!(!path.exists());
    shell.prompt("First.");
    let before = std::fs::read_to_string(&path).unwrap();
    assert!(!before.contains("\"permissionMode\":\"plan\""));
    shell.key(Key::BackTab);
    assert_eq!(shell.screen()[39], PLAN_FOOTER);
    drop(shell);
    let raw = std::fs::read_to_string(path).unwrap();
    let rows: Vec<serde_json::Value> = raw
        .lines()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect();
    let prompt = rows.iter().find(|r| r["type"] == "user").unwrap();
    assert_eq!(prompt["permissionMode"], "acceptEdits");
    // MEASURED-4.md, rk-accept-then-plan. The key records a separate transition.
    assert_eq!(rows.last().unwrap()["type"], "permission-mode");
    assert_eq!(rows.last().unwrap()["permissionMode"], "plan");
    assert_eq!(rows.last().unwrap()["modeKey"], true);
}

#[test]
fn resume_mode_failed_turn() {
    let mut boot = Boot::default();
    let scratch = Scratch::new("mode-error");
    let path = scratch.0.join("session.jsonl");
    let writer = Writer::create(path.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
    let (mut shell, release) = scripted(
        &mut boot,
        vec![],
        Some(TurnError::Answered(Box::new(Answer {
            status: 400,
            message: "bad request".into(),
            ..Answer::default()
        }))),
    );
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.enter("First.");
    release.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy());
    shell.key(Key::BackTab);
    drop(shell);
    let after = journal::reopen(kept(&path));
    assert_eq!(
        after.records.last(),
        Some(&Record::PermissionMode {
            mode: Mode::AcceptEdits,
            origin: journal::ModeOrigin::Key
        })
    );
    let before = journal::reopen(after.records[..after.records.len() - 1].to_vec());
    assert!(matches!(
        before.records.last(),
        Some(Record::TurnError { .. })
    ));
    assert!(after.repairs.is_empty());
    assert_eq!(after.history, before.history);
    assert_eq!(
        conversation::preview(&after.records),
        conversation::preview(&before.records)
    );
    let (shell, _) = journal_shell(&mut boot, vec![], Policy::default(), None, &path);
    assert!(shell.screen().iter().any(|row| row.contains("bad request")));
}

#[test]
fn resume_mode_during_call() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let run = |cycle| {
        let scratch = Scratch::new("mode-call");
        let path = scratch.0.join("session.jsonl");
        let mut boot = Boot::default();
        let release = Arc::new(AtomicBool::new(false));
        let call = bash_call("held", "echo held", "Print held");
        let (mut shell, record) = journal_shell(
            &mut boot,
            vec![vec![call], text("Done.")],
            allow_bash(),
            Some(("echo held", release.clone())),
            &path,
        );
        shell.enter("First.");
        shell.wait(|_| !record.ran().is_empty());
        shell.enter("Waiting.");
        if cycle {
            shell.key(Key::BackTab);
        }
        release.store(true, Ordering::SeqCst);
        shell.wait(|s| !s.conversation.busy());
        assert!(shell.queue.is_empty());
        drop(shell);
        assert_eq!(
            kept(&path).contains(&Record::PermissionMode {
                mode: Mode::AcceptEdits,
                origin: journal::ModeOrigin::Key
            }),
            cycle
        );
        let mut policy = allow_bash();
        if cycle {
            policy.mode = Mode::AcceptEdits;
        }
        let (mut resumed, record) =
            journal_shell(&mut boot, vec![text("OK.")], policy, None, &path);
        let rows = resumed.transcript.clone();
        resumed.prompt("Next.");
        (rows, record.provider.requests()[0].messages.clone())
    };
    assert_eq!(run(false), run(true));
}

#[test]
fn resume_mode_no_new_prompt() {
    let scratch = Scratch::new("mode-no-prompt");
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let (mut first, _) = journal_shell(
        &mut boot,
        vec![text("Done.")],
        Policy::default(),
        None,
        &path,
    );
    first.key(Key::BackTab);
    first.prompt("First.");
    drop(first);
    let before = std::fs::read(&path).unwrap();
    drop(journal_shell(
        &mut boot,
        vec![],
        Policy::default(),
        None,
        &path,
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
    // A key after a prompt records its own origin even at the same value.
    let (mut resumed, _) = journal_shell(&mut boot, vec![], Policy::default(), None, &path);
    resumed.key(Key::BackTab);
    drop(resumed);
    assert_eq!(
        kept(&path).last(),
        Some(&Record::PermissionMode {
            mode: Mode::AcceptEdits,
            origin: journal::ModeOrigin::Key
        })
    );
    // Repeating that key without a new prompt still leaves the file alone.
    let before = std::fs::read(&path).unwrap();
    let (mut resumed, _) = journal_shell(&mut boot, vec![], Policy::default(), None, &path);
    resumed.key(Key::BackTab);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    resumed.key(Key::BackTab);
    drop(resumed);
    assert_eq!(
        kept(&path).last(),
        Some(&Record::PermissionMode {
            mode: Mode::Plan,
            origin: journal::ModeOrigin::Key
        })
    );
}

fn switch_to_accept_edits(boot: &mut Boot, recorder: Recorder) -> Shell<'_> {
    let call = write_call("w", fixture_path!("ws", "note.txt"), "note");
    let (mut shell, _) = tool_shell(
        boot,
        vec![vec![call], text("Done.")],
        Policy::default(),
        None,
    );
    shell
        .conversation
        .open_journal(recorder, &Reopened::default());
    shell.enter("Write.");
    shell.wait(|s| s.conversation.panel(WIDTH).is_some());
    shell.key(Key::Char('2'));
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
    shell
}

#[test]
fn resume_mode_permission_choice() {
    let scratch = Scratch::new("mode-choice");
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let writer = Writer::create(
        path.clone(),
        Path::new(fixture_path!("ws")),
        Entrypoint::Shell,
    );
    drop(switch_to_accept_edits(
        &mut boot,
        Recorder::new(Box::new(writer)),
    ));
    // MEASURED-5.md, r5-question-switch. Earlier unmarked rows remain ambiguous.
    let rows = std::fs::read_to_string(path).unwrap();
    let modes: Vec<_> = rows
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|row| row["type"] == "permission-mode")
        .collect();
    assert_eq!(modes.len(), 1);
    assert_eq!(modes[0]["permissionMode"], "acceptEdits");
    assert_eq!(modes[0]["questionSwitch"], true);
    assert!(modes[0].get("modeKey").is_none());
}

#[test]
fn resume_mode_question_switch_origins() {
    use journal::ModeOrigin::{QuestionSwitch, Unmarked};

    let file = fixture_path!("ws", "src", "a.txt");
    let notebook = fixture_path!("ws", "a.ipynb");
    let settings = permission::SourceSettings {
        ask: vec![Rule::parse("Read(src/**)").unwrap()],
        ..Default::default()
    };
    let read_policy = Policy::new(
        &permission::Launch::default(),
        &[(permission::Source::User, &settings)],
        true,
    );
    let mut plan = Policy::default();
    plan.mode = Mode::Plan;
    let write = || write_call("w", fixture_path!("ws", "note.txt"), "note");
    let cell = tool_call(
        "cell",
        "NotebookEdit",
        serde_json::json!({"notebook_path":notebook,"cell_id":"a","new_source":"new"}),
    );
    for (name, calls, policy, origin) in [
        (
            "edit",
            vec![edit_call("e", file, "old", "new", None)],
            Policy::default(),
            QuestionSwitch,
        ),
        ("plan", vec![write()], plan, Unmarked),
        (
            "outside",
            vec![write_call("w", OUTSIDE, "note")],
            Policy::default(),
            Unmarked,
        ),
        ("read", vec![read_call("r", file)], read_policy, Unmarked),
        (
            "notebook",
            vec![read_call("r", notebook), cell],
            Policy::default(),
            Unmarked,
        ),
    ] {
        let scratch = Scratch::new(name);
        let path = scratch.0.join("session.jsonl");
        let mut boot = Boot::default();
        let (mut shell, record) =
            journal_shell(&mut boot, vec![calls, text("Done.")], policy, None, &path);
        put_file(&record.files, Path::new(file), b"old");
        put_file(
            &record.files,
            Path::new(notebook),
            br#"{"cells":[{"cell_type":"code","id":"a","source":"old"}]}"#,
        );
        shell.enter("Change.");
        shell.wait(|s| s.conversation.panel(WIDTH).is_some());
        shell.key(Key::Char('2'));
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(shell.conversation.mode(), Mode::AcceptEdits, "{name}");
        drop(shell);
        let origins: Vec<_> = kept(&path)
            .into_iter()
            .filter_map(|row| match row {
                Record::PermissionMode { origin, .. } => Some(origin),
                _ => None,
            })
            .collect();
        assert_eq!(origins, [origin], "{name}");
    }
}

#[test]
fn turn_keys_undrawn_write() {
    let mut boot = Boot::default();
    let path = fixture_path!("ws", "a.txt");
    let turns = vec![vec![write_call("w", path, "new")], text("Done.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Write.");
    shell.take_until(|s| s.conversation.undrawn_prompt());
    shell.key(Key::BackTab);
    shell.wait(|s| !s.conversation.busy() || s.conversation.panel(WIDTH).is_some());
    assert_eq!(record.file(path).as_deref(), Some("new"));
    assert_eq!(shell.screen()[39], ACCEPT_EDITS_FOOTER);
}

/// fixtures/authorization/prompt-digits-and-mode-cycle-120x40.json, editPrompt,
/// and turn-keys-120x40.json, s-bash-during.
#[test]
fn turn_keys_file_shortcut() {
    let path = fixture_path!("ws", "a.txt");
    for edit in [false, true] {
        let mut boot = Boot::default();
        let call = if edit {
            edit_call("e", path, "old", "new", None)
        } else {
            write_call("w", path, "new")
        };
        let (mut shell, record) = tool_shell(
            &mut boot,
            vec![vec![call], text("Done.")],
            Policy::default(),
            None,
        );
        if edit {
            put_file(&record.files, Path::new(path), b"old");
        }
        shell.enter("Change.");
        shell.wait(|s| s.conversation.panel(WIDTH).is_some());
        assert!(shell.screen()[36].ends_with("(shift+tab)"));
        shell.key(Key::Tab);
        shell.key(Key::BackTab);
        assert!(shell.conversation.panel(WIDTH).is_some());
        shell.key(Key::BackTab);
        assert!(shell.conversation.panel(WIDTH).is_none());
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(record.file(path).as_deref(), Some("new"));
        assert_eq!(shell.screen()[39], ACCEPT_EDITS_FOOTER);
    }
}

#[test]
fn turn_keys_close_amend() {
    let path = fixture_path!("ws", "a.txt");
    for call in [
        write_call("w", path, "new"),
        edit_call("e", path, "old", "new", None),
    ] {
        let mut boot = Boot::default();
        let (mut shell, record) = tool_shell(
            &mut boot,
            vec![vec![call], text("Done.")],
            Policy::default(),
            None,
        );
        put_file(&record.files, Path::new(path), b"old");
        shell.enter("Change.");
        shell.wait(|s| s.conversation.panel(WIDTH).is_some());
        for _ in 0..2 {
            let before = shell.conversation.panel(WIDTH).unwrap();
            shell.key(Key::Tab);
            assert_ne!(shell.conversation.panel(WIDTH).as_ref(), Some(&before));
            shell.key(Key::BackTab);
            assert_eq!(shell.conversation.panel(WIDTH), Some(before));
            assert_eq!(record.file(path).as_deref(), Some("old"));
            shell.key(Key::Up);
        }
        shell.key(Key::BackTab);
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(record.file(path).as_deref(), Some("new"));
    }
}

#[test]
fn turn_keys_plan_row_after_cycle() {
    let mut boot = Boot::default();
    let files = Files::default();
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Default::default(),
        held: None,
        files: files.clone(),
        ended: Default::default(),
    });
    let mut policy = Policy::default();
    policy.mode = Mode::Plan;
    let actions = Actions::new(policy, read_places(), effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let path = actions.plan_for_replay(Path::new(fixture_path!("profile")), false);
    let provider = anthropic()
        .turns(vec![
            vec![write_call("w", path.to_str().unwrap(), "plan")],
            text("Done."),
        ])
        .shared();
    let conversation = talk(chat(&[provider]))
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.enter("Plan it.");
    // Let the worker write, then cycle before polling its result.
    let until = Instant::now() + Duration::from_secs(5);
    while file(&files, &path).is_none() {
        assert!(Instant::now() < until);
        thread::sleep(Duration::from_millis(2));
    }
    shell.key(Key::BackTab);
    shell.wait(|s| !s.conversation.busy());
    assert!(shell
        .screen()
        .iter()
        .any(|row| row.contains("Updated plan")));
}

#[test]
fn turn_keys_enter_plan() {
    plan_switch_during_bash(true);
}

#[test]
fn turn_keys_leave_plan() {
    plan_switch_during_bash(false);
}

fn plan_switch_during_bash(entering: bool) {
    use std::sync::atomic::{AtomicBool, Ordering};
    let mut boot = Boot::default();
    let release = Arc::new(AtomicBool::new(false));
    let ran = Arc::new(Mutex::new(Vec::new()));
    let files = Files::default();
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: ran.clone(),
        held: Some(("ping test", release.clone())),
        files: files.clone(),
        ended: Default::default(),
    });
    let mut policy = Policy::default();
    policy.mode = if entering {
        Mode::AcceptEdits
    } else {
        Mode::Plan
    };
    let actions = Actions::new(policy, read_places(), effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let path = actions.plan_for_replay(Path::new(fixture_path!("profile")), false);
    let provider = anthropic()
        .turns(vec![
            vec![bash_call("b", "ping test", "Wait")],
            vec![write_call("w", path.to_str().unwrap(), "plan")],
            text("Done."),
        ])
        .shared();
    let conversation = talk(chat(std::slice::from_ref(&provider)))
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.enter("Plan it.");
    shell.wait(|s| s.conversation.panel(WIDTH).is_some() || !ran.lock().unwrap().is_empty());
    if shell.conversation.panel(WIDTH).is_some() {
        shell.key(Key::Enter);
    }
    shell.wait(|_| !ran.lock().unwrap().is_empty());
    shell.key(Key::BackTab);
    release.store(true, Ordering::SeqCst);
    shell.wait(|s| !s.conversation.busy() || s.conversation.panel(WIDTH).is_some());
    assert_eq!(shell.conversation.panel(WIDTH).is_none(), entering);
    assert_eq!(file(&files, &path).is_some(), entering);
    if !entering {
        shell.key(Key::Esc);
        shell.wait(|s| !s.conversation.busy());
    }
    let requests = provider.requests();
    assert!(!requests[1]
        .context
        .environment
        .as_deref()
        .unwrap_or_default()
        .contains("Plan mode is active"));
    assert_eq!(
        matches!(requests[1].messages.last(), Some(Message::System(text)) if text.contains("Create the plan at")),
        entering
    );
    if !entering {
        assert!(matches!(requests[1].messages.last(),
            Some(Message::System(text)) if text.starts_with("## Exited Plan Mode\n")));
    }
}

#[test]
#[cfg(windows)]
fn plan_reminder_write_accept_edits_exits_once() {
    use crate::application::tools::plan::{is_exit, is_reminder};

    let mut boot = Boot::default();
    let path = fixture_path!("ws", "note.txt");
    let mut policy = Policy::default();
    policy.mode = Mode::Plan;
    let turns = vec![
        vec![write_call("w", path, "note")],
        text("Done."),
        text("OK."),
    ];
    let (mut shell, record) = tool_shell(&mut boot, turns, policy, None);
    shell.enter("Write the note.");
    shell.wait(|s| s.conversation.panel(WIDTH).is_some());
    shell.key(Key::Char('2'));
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
    assert_eq!(record.file(path).as_deref(), Some("note"));
    shell.prompt("Next.");
    let requests = record.provider.requests();
    assert!(requests[1].messages.last().is_some_and(is_exit));
    for request in &requests[1..] {
        assert_eq!(
            request.messages.iter().filter(|m| is_reminder(m)).count(),
            1
        );
        assert_eq!(request.messages.iter().filter(|m| is_exit(m)).count(), 1);
    }
}

/// fixtures/authorization/prompt-digits-and-mode-cycle-120x40.json, editPrompt,
/// and the two launch prompts in plan-mode-questions-120x40.json.
#[test]
#[cfg(windows)]
fn plan_shift_tab_selects_accept_edits() {
    for edit in [false, true] {
        let mut boot = Boot::default();
        let path = fixture_path!("ws", "note.txt");
        let call = if edit {
            edit_call("e", path, "one", "two", None)
        } else {
            write_call("w", path, "two")
        };
        let mut policy = Policy::default();
        policy.mode = Mode::Plan;
        let (mut shell, record) =
            tool_shell(&mut boot, vec![vec![call], text("Done.")], policy, None);
        if edit {
            put_file(&record.files, Path::new(path), b"one");
        }
        shell.enter("Do it.");
        shell.wait(|s| s.conversation.panel(WIDTH).is_some());
        assert!(shell.screen()[36].ends_with("(shift+tab)"));
        shell.key(Key::BackTab);
        assert!(shell.conversation.panel(WIDTH).is_none());
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(record.file(path).as_deref(), Some("two"));
        assert_eq!(shell.screen()[39], ACCEPT_EDITS_FOOTER);
        // Choice 2 still sends the tool result before the mode exit.
        let requests = record.provider.requests();
        let (exit, before) = requests[1].messages.split_last().unwrap();
        assert!(matches!(before.last(), Some(Message::UserBlocks(_))));
        assert!(crate::application::tools::plan::is_exit(exit));
    }
}

#[test]
fn plan_rejected_prompt_does_not_name_the_file() {
    let mut boot = Boot::default();
    let mut policy = Policy::default();
    policy.mode = Mode::Plan;
    let provider = anthropic().shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    chat.set_context(crate::domain::context::Context {
        environment: Some("Workspace".into()),
        ..Default::default()
    });
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Default::default(),
        held: None,
        files: Default::default(),
        ended: Default::default(),
    });
    let actions = Arc::new(Mutex::new(Actions::new(policy, read_places(), effects)));
    let conversation = talk(chat).0.with_actions(actions, Box::new(|_| {}));
    let mut shell = shell(&mut boot, conversation);
    shell.enter("Rejected.");
    assert!(provider.requests().is_empty());
    shell.login_recording("anthropic");
    shell.prompt("Accepted.");
    let requests = provider.requests();
    // As in turn-keys-120x40.json, plan text travels as a request message.
    assert!(
        matches!(requests[0].messages.last(), Some(Message::System(text)) if text.contains("accepted-"))
    );
}

/// plan-ctrlg-and-names-120x40.json, w9-e2-taken. Exercise the shell, including
/// the boxed Local effects, without relying on a socket or predicting random words.
#[test]
fn plan_disk_replay_across_two_turns() {
    for taken in [false, true] {
        let scratch = Scratch::new("plan-replay");
        let mut boot = Boot::default();
        let mut policy = Policy::default();
        policy.mode = Mode::Plan;
        let places = Places {
            working: vec![scratch.0.join("ws")],
            home: Some(scratch.0.clone()),
        };
        let effects: Box<dyn Effects + Send> = Box::new(tools::Local::new(|_| None, false));
        let actions = Actions::new(policy, places, effects)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell);
        std::fs::create_dir(scratch.0.join("profile")).unwrap();
        let file = actions.plan_for_replay(&scratch.0.join("profile"), taken);
        assert_eq!(file.exists(), taken);
        let path = file.to_str().unwrap();
        let provider = anthropic()
            .turns(vec![
                vec![write_call("w", path, "draft")],
                text("Written."),
                vec![read_call("r", path)],
                vec![edit_call("e", path, "draft", "revised", None)],
                text("Edited."),
            ])
            .shared();
        let conversation = talk(chat(std::slice::from_ref(&provider)))
            .0
            .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
        let mut shell = shell(&mut boot, conversation);
        shell.login_recording("anthropic");
        for (prompt, bytes) in [("Plan the marker.", "draft"), ("Revise.", "revised")] {
            shell.enter(prompt);
            shell.wait(|s| !s.conversation.busy() || s.conversation.panel(WIDTH).is_some());
            assert!(
                shell.conversation.panel(WIDTH).is_none(),
                "{:?}",
                shell.screen()
            );
            assert_eq!(std::fs::read_to_string(&file).unwrap(), bytes);
            assert_eq!(shell.screen()[39], PLAN_FOOTER);
        }
        let requests = provider.requests();
        assert_eq!(requests.len(), 5);
        for (i, request) in requests.iter().enumerate() {
            // plan-dialog-no-auto-outcomes-120x40.json fixes the position.
            // MEASURED-plan-mode.md, pm-file: Write leaves this block intact.
            let Some(Message::System(text)) = request.messages.get(1) else {
                panic!("missing reminder on request {i}");
            };
            assert_eq!(
                request
                    .messages
                    .iter()
                    .filter(|m| crate::application::tools::plan::is_reminder(m))
                    .count(),
                1
            );
            assert_eq!(request.messages[1], requests[0].messages[1], "request {i}");
            let instruction = if !taken {
                format!("Create the plan at {path} with Write.")
            } else {
                format!("Read the existing plan at {path} and revise it with Edit.")
            };
            assert!(text.contains(&instruction), "request {i}: {text}");
            assert_eq!(text.matches("Plan mode is active").count(), 1);
        }
        for (i, id, expected) in [
            (1, "w", "File created successfully at:"),
            (3, "r", "draft"),
            (4, "e", "updated successfully"),
        ] {
            let Some(Message::UserBlocks(blocks)) = requests[i].messages.last() else {
                panic!("missing result for {id}");
            };
            assert!(
                matches!(&blocks[..], [Content::ToolResult(result)]
                if result.tool_use_id == id && result.content.contains(expected)),
                "{blocks:?}"
            );
        }
    }
}

/// MEASURED-plan-mode.md, pm-file: keep prompt one's instructions after Write.
#[test]
fn plan_reminder_after_write_matches_reopened_history() {
    use crate::application::tools::plan::is_reminder;

    let scratch = Scratch::new("plan-reminder");
    let journal = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let launch = || {
        let mut policy = Policy::default();
        policy.mode = Mode::Plan;
        let effects: Box<dyn Effects + Send> = Box::new(tools::Local::new(|_| None, false));
        Actions::new(policy, read_places(), effects)
            .for_client(ClientCapabilities::all(), Entrypoint::Shell)
    };
    let actions = launch();
    let path = actions.plan_for_replay(&scratch.0, false);
    let provider = anthropic()
        .turns(vec![
            text("Ready."),
            vec![write_call("w", path.to_str().unwrap(), "draft")],
            text("Written."),
            text("Ready."),
            text("Done."),
        ])
        .shared();
    let conversation = |actions| {
        let mut chat = chat(std::slice::from_ref(&provider));
        chat.set_context(crate::domain::context::Context {
            environment: Some("Workspace".into()),
            ..Default::default()
        });
        let shared = Arc::new(Mutex::new(actions));
        let conversation = talk(chat).0.with_actions(shared.clone(), Box::new(|_| {}));
        shared
            .lock()
            .unwrap()
            .set_plan_profile(Some(scratch.0.clone()));
        conversation
    };
    let mut first = shell(&mut boot, conversation(actions));
    first.login_recording("anthropic");
    let writer = Writer::create(journal.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
    first
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    first.prompt("Plan the marker.");
    first.prompt("Write it.");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "draft");
    drop(first);

    let (writer, records) =
        Writer::open(journal.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell).unwrap();
    let saved = journal::reopen(records);
    let actions = launch();
    let judgement = actions.judgement();
    let mut shell = shell(&mut boot, conversation(actions));
    shell.login_recording("anthropic");
    let recorder = Recorder::reopened(Box::new(writer), &saved);
    shell.transcript = shell.conversation.open_journal(recorder, &saved);
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    assert_eq!(judgement.lock().unwrap().plan_path(), Some(path.as_path()));
    shell.prompt("Continue.");
    shell.key(Key::BackTab);
    shell.prompt("Status?");
    drop(shell);
    let requests = provider.requests();
    let saved = journal::reopen(kept(&journal));
    let reminders = |messages: &[Message]| {
        messages
            .iter()
            .filter(|m| is_reminder(m))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(
        requests[3].messages.last(),
        Some(&Message::User("Continue.".into()))
    );
    assert_eq!(
        reminders(&requests[4].messages),
        reminders(&requests[0].messages)
    );
    assert_eq!(reminders(&saved.history), [saved.history[1].clone()]);
    let Message::System(initial) = &saved.history[1] else {
        panic!("missing saved reminder");
    };
    assert!(matches!(&requests[0].messages[1], Message::System(s)
        if s.starts_with(&format!("{initial}\n\nWorkspace"))));
    assert!(saved.history.contains(requests[4].messages.last().unwrap()));
    assert!(
        matches!(&requests[0].messages[1], Message::System(s) if s.contains("Create the plan at"))
    );
    for request in &requests[1..] {
        assert_eq!(request.messages[1], requests[0].messages[1]);
    }
    assert!(
        matches!(requests[4].messages.last(), Some(Message::System(s))
        if s.ends_with(&format!("The plan file is located at {} if you need to reference it.", path.display())))
    );
}

#[test]
fn plan_reminder_reopen_before_write() {
    use crate::application::tools::plan::is_reminder;

    let scratch = Scratch::new("plan-before-write");
    let journal = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let mut policy = Policy::default();
    policy.mode = Mode::Plan;
    let (mut first, record) = journal_shell(
        &mut boot,
        vec![text("Ready.")],
        policy.clone(),
        None,
        &journal,
    );
    first.prompt("Plan the marker.");
    let old = record
        .judgement
        .lock()
        .unwrap()
        .plan_path()
        .unwrap()
        .to_owned();
    drop(first);

    let (mut resumed, record) =
        journal_shell(&mut boot, vec![text("Done."); 2], policy, None, &journal);
    resumed.prompt("Continue planning.");
    resumed.prompt("Anything else?");
    let requests = record.provider.requests();
    let judged = record.judgement.lock().unwrap();
    let path = judged.plan_path().unwrap();
    assert_ne!(path, old);
    let messages = &requests[0].messages;
    assert!(matches!(&messages[1], Message::System(s) if s.contains(old.to_str().unwrap())));
    assert!(
        matches!(messages.last(), Some(Message::System(s))
        if s.starts_with("Plan mode is active.") && s.contains(&format!("Create the plan at {} with Write.", path.display()))),
        "{messages:?}"
    );
    assert!(requests[1].messages.starts_with(messages));
    assert_eq!(
        requests[1]
            .messages
            .iter()
            .filter(|m| is_reminder(m))
            .count(),
        2
    );
}

/// MEASURED-resume-mode.md, rm-option-wins. Ryuzi uses the launch mode.
#[test]
fn plan_reminder_reopen_outside_plan() {
    let scratch = Scratch::new("plan-resume-exit");
    let journal = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let mut policy = Policy::default();
    policy.mode = Mode::Plan;
    let (mut first, _) = journal_shell(&mut boot, vec![text("Ready.")], policy, None, &journal);
    first.prompt("Plan this.");
    drop(first);

    let (mut resumed, record) = journal_shell(
        &mut boot,
        vec![text("Done."); 2],
        Policy::default(),
        None,
        &journal,
    );
    assert_eq!(resumed.conversation.mode(), Mode::Default);
    resumed.prompt("Status?");
    resumed.prompt("Next.");
    drop(resumed);
    let exit = Message::System(
        "## Exited Plan Mode\n\nYou have exited plan mode. You can now make edits, run tools, \
         and take actions."
            .into(),
    );
    let requests = record.provider.requests();
    assert!(requests[0]
        .messages
        .ends_with(&[Message::User("Status?".into()), exit.clone()]));
    assert_eq!(
        requests[1].messages.iter().filter(|m| **m == exit).count(),
        1
    );
    let saved = kept(&journal);
    assert!(saved.iter().any(|r| matches!(r,
        Record::PlanExit { message, path: None } if message == &exit)));
    // MEASURED-1.md, rm-option-wins. The resumed prompt records default.
    // Sending the pending exit reminder is not another change of mode.
    let raw = std::fs::read_to_string(&journal).unwrap();
    let status = raw
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .find(|row| row["message"]["content"] == "Status?")
        .unwrap();
    assert_eq!(status["permissionMode"], Mode::Default.name());
    assert!(!saved
        .iter()
        .any(|r| matches!(r, Record::PermissionMode { .. })));
}

#[test]
fn plan_reminder_reopen_after_key_exit_or_approval() {
    for approved in [false, true] {
        let scratch = Scratch::new("plan-ended");
        let journal = scratch.0.join("session.jsonl");
        let mut boot = Boot::default();
        let mut first = planning(&mut boot, PLAN);
        let writer = Writer::create(journal.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
        first
            .conversation
            .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
        first.enter("Plan this.");
        first.wait(|s| s.conversation.modal());
        first.key(if approved { Key::Enter } else { Key::Esc });
        first.wait(|s| !s.conversation.busy());
        if !approved {
            first.key(Key::BackTab);
            first.prompt("Status?");
        }
        drop(first);
        let (mut resumed, record) = journal_shell(
            &mut boot,
            vec![text("Done.")],
            Policy::default(),
            None,
            &journal,
        );
        resumed.prompt("Next.");
        let messages = &record.provider.requests()[0].messages;
        assert_eq!(messages.last(), Some(&Message::User("Next.".into())));
        assert_eq!(
            messages
                .iter()
                .filter(|m| matches!(m, Message::System(s)
                if s.starts_with("## Exited Plan Mode\n")))
                .count(),
            1
        );
    }
}

fn gated_plan_turn(
    boot: &mut Boot,
    mode: Mode,
    replies: Vec<Vec<Content>>,
) -> (Shell<'_>, Arc<Recording>, Sender<()>) {
    let mut policy = Policy::default();
    policy.mode = mode;
    let (provider, release) = anthropic().turns(replies).gated(&["Done."]);
    let (shell, record) = tool_shell_with(
        boot,
        provider.shared(),
        policy,
        None,
        read_places(),
        vec![],
        true,
    );
    (shell, record.provider, release)
}

/// Esc before any reply event returns the same draft in both launch modes.
/// The next request shows exactly what survived in live history.
#[test]
fn plan_reminder_early_escape() {
    use crate::application::tools::plan::is_reminder;

    for mode in [Mode::Default, Mode::Plan] {
        let mut boot = Boot::default();
        let (mut shell, provider, release) = gated_plan_turn(&mut boot, mode, vec![]);
        let journal = WaitingJournal::default();
        shell.conversation.open_journal(
            Recorder::new(Box::new(journal.clone())),
            &Reopened::default(),
        );
        shell.enter("Plan this.");
        shell.wait(|_| !provider.requests().is_empty());
        shell.key(Key::Esc);
        drop(release);
        assert!(!shell.conversation.busy());
        assert!(shell.transcript.is_empty(), "{:?}", shell.transcript);
        assert_eq!(composer_row(&shell), "❯\u{a0}Plan this.");
        let first = &provider.requests()[0].messages;
        assert_eq!(first.len(), 1 + usize::from(mode == Mode::Plan));
        assert_eq!(first.last().is_some_and(is_reminder), mode == Mode::Plan);
        let reopened = journal::reopen(journal.records.lock().unwrap().clone());
        assert_eq!(
            reopened.history.split_last(),
            Some((
                &Message::AssistantBlocks(text(NO_RESPONSE)),
                first.as_slice()
            ))
        );
        shell.key(Key::Enter);
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(provider.requests()[1].messages, *first);
    }
}

#[test]
fn plan_reminder_join_withdrawn_prompt() {
    use crate::application::tools::plan::is_reminder;

    let scratch = Scratch::new("plan-withdraw");
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let (mut shell, provider, release) = gated_plan_turn(&mut boot, Mode::Plan, vec![]);
    let writer = Writer::create(path.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.enter("A");
    shell.wait(|_| !provider.requests().is_empty());
    let first = &provider.requests()[0].messages;
    assert_eq!(first[0], user("A"));
    assert!(is_reminder(&first[1]));
    let before = std::fs::read(&path).unwrap();
    shell.key(Key::Esc);
    drop(release);
    assert_eq!(shell.composer.draft().text(), "A");
    assert!(shell.transcript.is_empty());
    assert_eq!(std::fs::read(&path).unwrap(), before);

    shell.key(Key::CtrlU);
    shell.prompt("B");
    let next = &provider.requests()[1].messages;
    assert_eq!(*next, [user("B"), first[1].clone()]);
    drop(shell);
    let reopened = journal::reopen(kept(&path));
    assert!(reopened.history.starts_with(next));
    assert_eq!(
        reopened.history.iter().filter(|m| is_reminder(m)).count(),
        1
    );
}

// Before the first plan Write, reopening chooses a new path. As required by
// plan_reminder_reopen_before_write, it needs instructions for that path too.
#[test]
#[ignore = "one reminder on reopen conflicts with the new plan path before Write"]
fn plan_reminder_join_failed_turn() {
    use crate::application::tools::plan::is_reminder;

    let scratch = Scratch::new("plan-failed");
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let mut policy = Policy::default();
    policy.mode = Mode::Plan;
    let (provider, release) = anthropic().scripted(vec![], Some(answered(400, "failed")));
    drop(release);
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        provider.shared(),
        policy.clone(),
        None,
        read_places(),
        vec![],
        true,
    );
    let writer = Writer::create(path.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.prompt("A");
    let failed = std::fs::read(&path).unwrap();
    shell.prompt("B");
    let requests = record.provider.requests();
    let first = &requests[0].messages;
    assert_eq!(first.len(), 2);
    assert_eq!(first[0], user("A"));
    assert!(is_reminder(&first[1]));
    let live = &requests[1].messages;
    assert_eq!(*live, [user("A"), first[1].clone(), user("B")]);
    drop(shell);

    std::fs::write(&path, failed).unwrap();
    let saved = journal::reopen(kept(&path));
    assert!(matches!(
        saved.records.last(),
        Some(Record::TurnError { .. })
    ));
    assert_eq!(saved.history, *first);
    let (mut resumed, record) = journal_shell(&mut boot, vec![text("Done.")], policy, None, &path);
    resumed.prompt("B");
    let next = &record.provider.requests()[0].messages;
    assert!(next.starts_with(live));
    assert_eq!(next.iter().filter(|m| is_reminder(m)).count(), 1);
}

#[test]
fn plan_reminder_early_escape_on_exit() {
    let mut boot = Boot::default();
    let (mut shell, provider, release) =
        gated_plan_turn(&mut boot, Mode::Plan, vec![text("Ready.")]);
    shell.prompt("Plan this.");
    shell.key(Key::BackTab);
    let before = shell.transcript.clone();
    shell.enter("Status?");
    shell.wait(|_| provider.requests().len() == 2);
    shell.key(Key::Esc);
    drop(release);
    assert_eq!(shell.transcript, before);
    assert_eq!(composer_row(&shell), "❯\u{a0}Status?");
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    let requests = provider.requests();
    assert!(
        matches!(requests[1].messages.last(), Some(Message::System(s))
        if s.starts_with("## Exited Plan Mode\n"))
    );
    assert_eq!(requests[2].messages, requests[1].messages);
}

#[test]
fn plan_reminder_replacement_keeps_first_prompt_slug() {
    let mut boot = Boot::default();
    let (mut shell, provider, release) = gated_plan_turn(&mut boot, Mode::Default, vec![]);
    shell.enter("Plan the marker.");
    shell.wait(|_| !provider.requests().is_empty());
    shell.key(Key::BackTab);
    shell.key(Key::BackTab);
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    shell.enter("Instead.");
    shell.key(Key::SendNow);
    drop(release);
    shell.wait(|s| !s.conversation.busy());
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    let messages = &requests[1].messages;
    assert_eq!(messages[1], Message::UserBlocks(text("Instead.")));
    assert!(
        matches!(&messages[2], Message::System(text) if text.contains("plan-the-marker-")),
        "{messages:?}"
    );
}

#[test]
fn plan_reminder_replacement_during_first_turn() {
    use crate::application::tools::plan::is_reminder;

    let mut boot = Boot::default();
    let (mut shell, provider, release) = gated_plan_turn(&mut boot, Mode::Plan, vec![]);
    shell.enter("Plan this.");
    shell.wait(|_| !provider.requests().is_empty());
    shell.enter("Instead.");
    shell.key(Key::SendNow);
    drop(release);
    shell.wait(|s| !s.conversation.busy());
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    assert!(is_reminder(&requests[0].messages[1]));
    let mut expected = requests[0].messages.clone();
    expected.push(Message::UserBlocks(text("Instead.")));
    assert_eq!(requests[1].messages, expected);
}

/// MEASURED-plan-mode.md, pm-six: only prompts one and seven add a reminder.
#[test]
fn plan_reminder_after_five_text_prompts() {
    let mut boot = Boot::default();
    let mut policy = Policy::default();
    policy.mode = Mode::Plan;
    let (mut shell, record) = tool_shell(&mut boot, vec![text("Done."); 7], policy, None);
    for i in 1..=7 {
        shell.prompt(&format!("Prompt {i}"));
    }
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 7);
    let judged = record.judgement.lock().unwrap();
    let path = judged.plan_path().unwrap().display();
    let first = &requests[0].messages[1];
    assert!(matches!(first, Message::System(text)
        if text.contains(&format!("Create the plan at {path} with Write."))));
    for (i, request) in requests.iter().enumerate() {
        assert_eq!(request.messages.len(), 2 * i + 2 + usize::from(i == 6));
        assert_eq!(&request.messages[1], first);
        let at = if i == 0 { 0 } else { 2 * i + 1 };
        assert_eq!(
            request.messages[at],
            Message::User(format!("Prompt {}", i + 1))
        );
    }
    assert_eq!(
        requests[6].messages[14],
        Message::System(format!(
            "Plan mode is still active (the instructions are earlier in the conversation). \
             The plan file {path} is the only file you may change. Wait for approval before \
             implementing the plan."
        ))
    );
}

/// MEASURED-plan-mode.md, pm-cycle: plain full reminder without a file.
#[test]
fn plan_reminder_after_mode_key_exit_and_reentry() {
    plan_cycle_without_file(|_, _| {});
}

#[test]
fn plan_reminder_after_directory_at_plan_path() {
    // MemoryEffects treats the parent of a file as a directory.
    plan_cycle_without_file(|files, path| put_file(files, &path.join("child"), b""));
}

#[test]
fn plan_reminder_after_foreign_file_at_plan_path() {
    plan_cycle_without_file(|files, path| put_file(files, path, b"another Session's draft"));
}

fn plan_cycle_without_file(prepare: impl FnOnce(&Files, &Path)) {
    use crate::application::tools::plan::is_reminder;

    let mut boot = Boot::default();
    let mut policy = Policy::default();
    policy.mode = Mode::Plan;
    let (mut shell, record) = tool_shell(&mut boot, vec![text("Done."); 4], policy, None);
    shell.prompt("Plan the marker.");
    prepare(
        &record.files,
        record.judgement.lock().unwrap().plan_path().unwrap(),
    );
    shell.key(Key::BackTab);
    shell.prompt("Status?");
    shell.prompt("Anything else?");
    shell.key(Key::BackTab);
    shell.key(Key::BackTab);
    shell.prompt("Revise it.");

    let requests = record.provider.requests();
    let exit = Message::System(
        "## Exited Plan Mode\n\nYou have exited plan mode. You can now make edits, run tools, \
         and take actions."
            .into(),
    );
    assert!(requests[1]
        .messages
        .ends_with(&[Message::User("Status?".into()), exit.clone()]));
    for request in &requests[1..] {
        assert_eq!(request.messages.iter().filter(|m| **m == exit).count(), 1);
    }
    let reentry = &requests[3].messages;
    assert_eq!(reentry.len(), 10);
    assert_eq!(reentry[8], Message::User("Revise it.".into()));
    assert!(reentry.last().is_some_and(is_reminder));
    assert_eq!(reentry.iter().filter(|m| is_reminder(m)).count(), 2);
    assert_eq!(reentry.last(), requests[0].messages.last());
}

/// MEASURED-plan-mode.md, pm-file: one combined system block on re-entry.
#[test]
fn plan_reminder_after_reentry_with_file() {
    use crate::application::tools::plan::is_reminder;

    let mut boot = Boot::default();
    let mut policy = Policy::default();
    policy.mode = Mode::Plan;
    let (mut shell, record) = tool_shell(&mut boot, vec![text("Done."); 4], policy, None);
    shell.prompt("Plan the marker.");
    let path = record
        .judgement
        .lock()
        .unwrap()
        .plan_path()
        .unwrap()
        .to_owned();
    // An empty file at the chosen path qualifies for the plan-file grant.
    put_file(&record.files, &path, b"");
    shell.key(Key::BackTab);
    shell.prompt("Status?");
    shell.key(Key::BackTab);
    shell.key(Key::BackTab);
    shell.prompt("Revise it.");
    shell.prompt("Continue.");

    let requests = record.provider.requests();
    let messages = &requests[2].messages;
    assert_eq!(messages.len(), 8);
    assert_eq!(messages[6], Message::User("Revise it.".into()));
    let Message::System(text) = &messages[7] else {
        panic!("missing re-entry block");
    };
    let path = path.display();
    assert_eq!(
        text,
        &format!(
            "Plan mode is active again. An earlier plan of this Session is at {path}. \
             Read it before planning. If the current request is a different task, replace \
             the plan. If it continues the same task, revise the plan with Edit and remove \
             what no longer applies. This is the only file you may change. Include the \
             relevant files, steps and verification. Wait for approval before implementing \
             the plan."
        )
    );
    assert!(is_reminder(&messages[7]));
    assert_eq!(requests[3].messages[7], messages[7]);
    assert_eq!(requests[3].messages.len(), 10);
}

/// fixtures/authorization/mode-cycle-no-auto-120x40.json: without auto mode, Shift+Tab in the
/// composer cycles the default mode, acceptEdits and plan mode, each with its footer, and nothing
/// is drawn on row 35 on the way back to the default mode (ADR 0041's owner edit, D53).
/// The mode the cycle reaches decides the next prompt's calls. In acceptEdits a mkdir in
/// the workspace runs without asking.
#[test]
fn shift_tab_cycles_the_modes_without_auto_mode() {
    let mut boot = Boot::default();
    let call = bash_call("t1", "mkdir marker", "Create a marker directory");
    let turns = vec![vec![call], text("Done.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    assert_eq!(shell.screen()[39], DEFAULT_FOOTER);
    for footer in [
        ACCEPT_EDITS_FOOTER,
        PLAN_FOOTER,
        DEFAULT_FOOTER,
        ACCEPT_EDITS_FOOTER,
    ] {
        shell.key(Key::BackTab);
        let screen = shell.screen();
        assert_eq!(screen[39], footer);
        assert_eq!(screen[35], "");
    }
    shell.prompt("Create the marker directory.");
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert_eq!(record.ran(), ["mkdir marker"]);
    assert_eq!(shell.screen()[39], ACCEPT_EDITS_FOOTER);
}

/// fixtures/settings/permission-default-mode-and-bypass-120x40.json: the shell starts in the mode
/// its settings give, with that mode's footer; from dontAsk the first Shift+Tab goes to the
/// default mode, and the cycle does not offer dontAsk again.
#[test]
fn the_shell_starts_in_its_settings_mode_and_the_cycle_leaves_dont_ask() {
    for (mode, footer) in [
        (Mode::AcceptEdits, ACCEPT_EDITS_FOOTER),
        (Mode::Plan, PLAN_FOOTER),
        (Mode::DontAsk, "  ⏵⏵ don't ask on (shift+tab to cycle)"),
    ] {
        let mut boot = Boot::default();
        let mut policy = Policy::default();
        policy.mode = mode;
        let (mut shell, _) = tool_shell(&mut boot, Vec::new(), policy, None);
        assert_eq!(shell.screen()[39], footer, "{mode:?}");
        if mode == Mode::DontAsk {
            for footer in [
                DEFAULT_FOOTER,
                ACCEPT_EDITS_FOOTER,
                PLAN_FOOTER,
                DEFAULT_FOOTER,
            ] {
                shell.key(Key::BackTab);
                assert_eq!(shell.screen()[39], footer);
            }
        }
    }
}

/// fixtures/authorization/plan-dialog-no-auto-outcomes-120x40.json, w10-e4-ask: with auto mode
/// disabled, which is always Ryuzi's case, the comparator asks for a Write in plan mode with the
/// default mode's prompt, and Esc refuses it before it runs (also the parity check, evidence
/// c4a9bb08-d078-443d-b1be-6eef96efc524, plan-start-write). The shell's plan mode, from its
/// settings or from the cycle, asks and keeps its footer. Only cycling in removes
/// the middle choice (fixtures/authorization/turn-keys-120x40.json, s-write-plan).
#[test]
fn the_shell_asks_for_a_write_in_plan_mode() {
    for start in [Mode::Plan, Mode::Default] {
        let mut boot = Boot::default();
        let input = serde_json::json!({"file_path": r"D:\p\ws\note.txt", "content": "p20 note\n"});
        let serde_json::Value::Object(input) = input else {
            unreachable!()
        };
        let write = Content::ToolUse(ToolUse {
            id: "toolu_p20_000301".into(),
            name: "Write".into(),
            input,
        });
        let turns = vec![vec![write], text("Second answer.")];
        let mut policy = Policy::default();
        policy.mode = start;
        let (mut shell, record) = tool_shell(&mut boot, turns, policy, None);
        if start == Mode::Default {
            shell.key(Key::BackTab);
            shell.key(Key::BackTab);
        }
        assert_eq!(shell.screen()[39], PLAN_FOOTER, "{start:?}");
        shell.enter("Write the note.");
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some() || !shell.conversation.busy());
        let screen = shell.screen();
        assert!(
            shell.conversation.panel(WIDTH).is_some(),
            "{start:?}: {screen:#?}"
        );
        assert!(
            screen.iter().any(|row| row == " Create file"),
            "{screen:#?}"
        );
        assert!(screen.iter().any(|row| row == " ❯ 1. Yes"), "{screen:#?}");
        assert_eq!(
            screen[37],
            if start == Mode::Plan {
                "   3. No"
            } else {
                "   2. No"
            }
        );
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
        assert_eq!(shell.screen()[39], PLAN_FOOTER, "{start:?}");
        assert_eq!(record.provider.requests().len(), 1, "{start:?}");
    }
}

/// fixtures/authorization/grant-outside-and-repeat-120x40.json, w10-e2-outside: a command whose
/// target lies outside the working directories offers the folder that holds it, written in full;
/// choice 2 runs the command and the next request announces that folder after the result.
#[test]
#[cfg(windows)]
fn choice_two_for_a_path_outside_offers_its_folder() {
    let mut boot = Boot::default();
    let call = bash_call(
        "toolu_c08_100201",
        "mkdir -p ../x",
        "Create the x directory beside the workspace",
    );
    let turns = vec![vec![call], text("Done 1.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("First.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some() || !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[31], " mkdir -p ../x");
    assert_eq!(
        screen[35..],
        [
            " ❯ 1. Yes",
            r"   2. Yes, and always allow access to D:\p from this project",
            "   3. No",
            "",
            " Esc to cancel · Tab to amend",
        ]
    );
    shell.key(Key::Char('2'));
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), ["mkdir -p ../x"]);
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    let update = "# Environment update\n - Additional working directories added:\n  - D:\\p";
    assert_eq!(
        requests[1].messages.last(),
        Some(&Message::System(update.into()))
    );
}

const REJECTION: &str = "The user doesn't want to proceed with this tool use. The tool use was \
                         rejected (eg. if it was a file edit, the new_string was NOT written to \
                         the file). STOP what you are doing and wait for the user to tell you how \
                         to proceed.";

/// fixtures/authorization/bash-prompt-deny-120x40.json: a Bash call that needs approval draws its
/// running row and the prompt in the composer's place, bottom-anchored, with nothing run. Up on
/// the first choice wraps to the last; Down on the last stays. Esc, or Enter on No after an extra
/// Down undone by an Up, denies it: 'Did not run 1 call', the command and the interruption, no
/// request. The next prompt's request carries the rejection, the interruption with its LF and the
/// prompt, in that order.
#[test]
fn a_bash_call_that_needs_approval_asks_and_esc_or_no_denies_it() {
    for by_enter in [false, true] {
        let mut boot = Boot::default();
        let call = bash_call(
            "toolu_c08_000011",
            "mkdir marker",
            "Create a marker directory",
        );
        let turns = vec![vec![call.clone()], text("Second answer.")];
        let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
        shell.enter("Create the marker directory.");
        shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
        let screen = shell.screen();
        assert_eq!(screen[6], "❯ Create the marker directory.");
        assert_blinking(&screen[8], "Creating a marker directory");
        assert_eq!(screen[9], "  ⎿  $ mkdir marker");
        assert!(screen[10..26].iter().all(String::is_empty), "{screen:#?}");
        assert_eq!(screen[26..], mkdir_prompt(0));

        match by_enter {
            false => {
                shell.key(Key::Up);
                assert_eq!(shell.screen()[26..], mkdir_prompt(2));
                shell.key(Key::Down);
                assert_eq!(shell.screen()[26..], mkdir_prompt(2));
                shell.key(Key::Esc);
            }
            true => {
                shell.key(Key::Down);
                assert_eq!(shell.screen()[26..], mkdir_prompt(1));
                shell.key(Key::Down);
                shell.key(Key::Down);
                shell.key(Key::Up);
                assert_eq!(shell.screen()[26..], mkdir_prompt(2));
                shell.key(Key::Enter);
            }
        }
        shell.wait(|shell| !shell.conversation.busy());
        let screen = shell.screen();
        assert_eq!(
            screen[8..=10],
            [
                "  Did not run 1 call",
                "  ⎿ \u{a0}$ mkdir marker",
                "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?",
            ]
        );
        assert!(screen[11].is_empty());
        assert!(record.ran().is_empty(), "nothing runs");
        assert_eq!(
            record.provider.requests().len(),
            1,
            "no request after a denial"
        );

        shell.prompt("Second prompt.");
        let screen = shell.screen();
        assert_eq!(screen[12], "❯ Second prompt.");
        assert_eq!(screen[14], "● Second answer.");
        assert!(screen[16].starts_with("✻ Worked for "), "{:?}", screen[16]);
        let requests = record.provider.requests();
        assert_eq!(
            requests[1].messages,
            [
                user("Create the marker directory."),
                Message::AssistantBlocks(vec![call]),
                Message::UserBlocks(vec![
                    Content::ToolResult(ToolResult::not_run("toolu_c08_000011", REJECTION)),
                    Content::Text("[Request interrupted by user for tool use]\n".into()),
                ]),
                user("Second prompt."),
            ]
        );
        assert_eq!(
            requests[0]
                .tools
                .iter()
                .map(|tool| tool.name)
                .collect::<Vec<_>>(),
            // fixtures/context/tool-search-select-print.json, before discovery.
            [
                "Bash",
                "Edit",
                "Glob",
                "Grep",
                "ListAgents",
                "Read",
                "ScheduleWakeup",
                "ToolSearch",
                "Write"
            ]
        );
    }
}

/// A digit picks its choice at once, and 1 runs the call once: the group stays until the reply
/// after the call ends, then collapses to 'Ran 1 shell command' above it, and the call's empty
/// result goes back in the next request (fixtures/authorization/bash-repeat-approval-120x40.json,
/// prompt-digits-and-mode-cycle-120x40.json).
#[test]
fn yes_runs_the_call_once_and_its_group_collapses_after_the_reply() {
    let mut boot = Boot::default();
    let call = bash_call("toolu_c08_081002", "mkdir m1", "Create directory m1");
    let turns = vec![vec![call.clone()], text("Done 1.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Second.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    assert_blinking(&shell.screen()[8], "Creating directory m1");
    shell.key(Key::Char('1'));
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), ["mkdir m1"]);
    let screen = shell.screen();
    assert_eq!(screen[8], "  Ran 1 shell command");
    assert_eq!(screen[10], "● Done 1.");
    assert!(screen[12].starts_with("✻ Worked for "), "{:?}", screen[12]);
    let requests = record.provider.requests();
    let result = ToolResult::ran(
        "toolu_c08_081002",
        "(Bash completed with no output)",
        Some(false),
    );
    assert_eq!(
        requests[1].messages[1..],
        [
            Message::AssistantBlocks(vec![call]),
            Message::UserBlocks(vec![Content::ToolResult(result)]),
        ]
    );
}

/// The housekeeping runs when the first prompt is submitted, before its request, and never again;
/// a draft being typed does not run it (fixtures/settings/local-settings-git-ignore-write.json,
/// interactive.writeTiming: the excludes file is never written while the composer waits).
#[test]
fn the_first_prompt_runs_the_housekeeping_once() {
    let mut boot = Boot::default();
    let turns = vec![text("First done."), text("Second done.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    let runs = Arc::new(Mutex::new(Vec::new()));
    let seen = runs.clone();
    let provider = record.provider.clone();
    shell.housekeeping = Some(Box::new(move || {
        seen.lock().unwrap().push(provider.requests().len());
    }));
    for c in "First.".chars() {
        shell.key(Key::Char(c));
    }
    assert!(runs.lock().unwrap().is_empty(), "nothing runs while typing");
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    shell.prompt("Second.");
    assert_eq!(*runs.lock().unwrap(), [0], "once, before the first request");
    assert_eq!(record.provider.requests().len(), 2);
}

/// fixtures/authorization/bash-repeat-approval-120x40.json: for a command without a path target,
/// choice 2 is "don’t ask again" for its first word; 1 grants that call only, 2 saves
/// `Bash(ping *)` and the third call runs without a prompt. The hint names Esc alone while
/// choice 2 has focus.
#[test]
fn choice_two_saves_a_rule_for_the_commands_first_word() {
    let mut boot = Boot::default();
    let ping = |id: &str| bash_call(id, "ping -n 1 127.0.0.1", "Ping the loopback address once");
    let turns = vec![
        vec![ping("t1")],
        text("First done."),
        vec![ping("t2")],
        text("Second done."),
        vec![ping("t3")],
        text("Third done."),
    ];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Create the marker directory.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    let screen = shell.screen();
    assert_blinking(&screen[8], "Pinging the loopback address once");
    assert_eq!(
        screen[36],
        "   2. Yes, and don\u{2019}t ask again for: ping *"
    );
    assert_eq!(screen[37], "   3. No");
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(record.rules().is_empty());

    shell.enter("Again.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    assert_eq!(shell.inverse(), [], "no cursor cell while Yes has focus");
    shell.key(Key::Down);
    let screen = shell.screen();
    assert_eq!(screen[35], "   1. Yes");
    assert_eq!(
        screen[36],
        " ❯ 2. Yes, and don\u{2019}t ask again for: ping *"
    );
    assert_eq!(screen[39], " Esc to cancel");
    // The rule's words are an input whose cursor cell follows them while it has focus (the
    // differential, evidence 61488211-c61f-4abc-af5f-506be06e21b6: inverse at column 42).
    assert_eq!(shell.inverse(), [(36, 42)]);
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.rules(), ["Bash(ping *)"]);

    shell.prompt("Once more.");
    assert!(shell.conversation.panel_at(WIDTH, HEIGHT).is_none());
    assert_eq!(record.ran().len(), 3);
    let screen = shell.screen();
    assert_eq!(screen[22], "❯ Once more.");
    assert_eq!(screen[24], "  Ran 1 shell command");
    assert_eq!(screen[26], "● Third done.");
}

/// fixtures/authorization/prompt-choice-wrap-120x40-80x24.json: for `{w1} {w2} --probe`, choice 2
/// offers and saves `Bash({w1} {w2} *)` with the measured rows and cursor cell. After saving it,
/// the same two-word command runs unasked, while a different second word and the same two words
/// inside a compound command still prompt.
#[test]
fn choice_two_saves_the_measured_two_word_bash_prefix() {
    let w1 = format!("c08wrap-{}", "a".repeat(32));
    let w2 = format!("sub-{}", "b".repeat(36));
    let probe = format!("{w1} {w2} --probe");
    let different_second = format!("{w1} other --probe");
    let compound = format!("{w1} {w2} --probe && other-cmd");
    let expected_rule = format!("Bash({w1} {w2} *)");

    let mut boot = Boot::default();
    let turns = vec![
        vec![bash_call("t1", &probe, "Run the long probe command")],
        text("First done."),
        vec![bash_call("t2", &probe, "Run the long probe command")],
        text("Second done."),
        vec![bash_call(
            "t3",
            &different_second,
            "Run with another subcommand",
        )],
        vec![bash_call("t4", &compound, "Run a compound probe command")],
    ];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);

    // First call: rule83 at 120x40 offers `{w1} {w2} *`, focused cursor at column 119.
    shell.enter("Run the probe.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    let screen = shell.screen();
    assert_eq!(
        screen[36],
        format!("   2. Yes, and don\u{2019}t ask again for: {w1} {w2} *")
    );
    shell.key(Key::Down);
    let screen = shell.screen();
    assert_eq!(
        screen[36],
        format!(" ❯ 2. Yes, and don\u{2019}t ask again for: {w1} {w2} *")
    );
    assert_eq!(shell.inverse(), [(36, 119)]);
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.rules(), [expected_rule.as_str()]);
    assert_eq!(record.ran(), [probe.as_str()]);

    // Repeat with the same two words: runs without a prompt.
    shell.prompt("Again.");
    assert!(shell.conversation.panel_at(WIDTH, HEIGHT).is_none());
    assert_eq!(record.ran(), [probe.as_str(), probe.as_str()]);

    // Different second word: must still ask and must not run.
    shell.enter("Different second word.");
    shell.wait(|shell| {
        shell.conversation.panel_at(WIDTH, HEIGHT).is_some() || !shell.conversation.busy()
    });
    assert!(
        shell.conversation.panel_at(WIDTH, HEIGHT).is_some(),
        "saved two-word rule must not cover {different_second:?}"
    );
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), [probe.as_str(), probe.as_str()]);

    // Same two words inside a compound command: must still ask and must not run.
    shell.enter("Compound command.");
    shell.wait(|shell| {
        shell.conversation.panel_at(WIDTH, HEIGHT).is_some() || !shell.conversation.busy()
    });
    assert!(
        shell.conversation.panel_at(WIDTH, HEIGHT).is_some(),
        "saved two-word rule must not cover {compound:?}"
    );
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), [probe.as_str(), probe.as_str()]);
    assert_eq!(record.rules(), [expected_rule.as_str()]);
}

/// fixtures/authorization/prompt-choice-wrap-120x40-80x24.json: the wrap cases (rule84, rule85,
/// rule100 at 120x40; rule44-80 and rule100-80 at 80x24) end to end through the shell, driven by
/// the rule `Actions` derives from `{w1} {w2} --probe`.
#[test]
fn prompt_choice_wrap_cases_derive_the_two_word_rule_in_the_shell() {
    let label = "2. Yes, and don\u{2019}t ask again for:";
    let pad = " ".repeat(36);
    for (w1_len, w2_len, width, height, unfocused, focused, cursor) in [
        (
            40,
            41,
            120,
            40,
            vec![
                format!(
                    "   {label} c08wrap-{} sub-{}",
                    "a".repeat(32),
                    "b".repeat(37)
                ),
                "      *".to_owned(),
            ],
            vec![format!(
                " ❯ {label} c08wrap-{} sub-{} …",
                "a".repeat(32),
                "b".repeat(37)
            )],
            Some(vec![]),
        ),
        (
            41,
            41,
            120,
            40,
            vec![
                format!(
                    "   {label} c08wrap-{} sub-{}",
                    "a".repeat(33),
                    "b".repeat(37)
                ),
                "      *".to_owned(),
            ],
            vec![
                format!(
                    " ❯ {label} c08wrap-{} sub-{}",
                    "a".repeat(33),
                    "b".repeat(37)
                ),
                format!("{pad}*"),
            ],
            Some(vec![(36, 37)]),
        ),
        (
            48,
            49,
            120,
            40,
            vec![
                format!("   {label} c08wrap-{}", "a".repeat(40)),
                format!("      sub-{} *", "b".repeat(45)),
            ],
            vec![
                format!(" ❯ {label} c08wrap-{}", "a".repeat(40)),
                format!("{pad}sub-{} *", "b".repeat(45)),
            ],
            Some(vec![(36, 87)]),
        ),
        (
            20,
            21,
            80,
            24,
            vec![
                format!(
                    "   {label} c08wrap-{} sub-{}",
                    "a".repeat(12),
                    "b".repeat(17)
                ),
                "      *".to_owned(),
            ],
            vec![format!(
                " ❯ {label} c08wrap-{} sub-{} …",
                "a".repeat(12),
                "b".repeat(17)
            )],
            None,
        ),
        (
            48,
            49,
            80,
            24,
            vec![
                format!("   {label}"),
                format!("      c08wrap-{}", "a".repeat(40)),
                format!("      sub-{} *", "b".repeat(45)),
            ],
            vec![
                format!(" ❯ {label} c08wrap-{}", "a".repeat(36)),
                format!("{pad}{} sub-{}", "a".repeat(4), "b".repeat(35)),
                format!("{pad}{} *", "b".repeat(10)),
            ],
            None,
        ),
    ] {
        let w1 = format!("c08wrap-{}", "a".repeat(w1_len - 8));
        let w2 = format!("sub-{}", "b".repeat(w2_len - 4));
        let cmd = format!("{w1} {w2} --probe");
        let mut boot = Boot::default();
        let turns = vec![vec![bash_call("t1", &cmd, "Run the long probe command")]];
        let (mut shell, _) = tool_shell(&mut boot, turns, Policy::default(), None);
        shell.enter("Run the probe.");
        shell.wait(|shell| shell.conversation.panel_at(width, height).is_some());

        let choice2 = |rows: &[String]| {
            let start = rows
                .iter()
                .position(|row| row.starts_with("   2. ") || row.starts_with(" ❯ 2. "))
                .unwrap();
            let end = rows.iter().position(|row| row.contains("3. No")).unwrap();
            rows[start..end].to_vec()
        };
        assert_eq!(choice2(&shell.screen_at(width, height)), unfocused);
        shell.key_at(Key::Down, width, height);
        assert_eq!(choice2(&shell.screen_at(width, height)), focused);
        if let Some(expected_cursor) = cursor {
            assert_eq!(shell.inverse(), expected_cursor);
        }
        shell.key_at(Key::Esc, width, height);
        shell.wait(|shell| !shell.conversation.busy());
    }
}

/// fixtures/authorization/grant-outside-and-repeat-120x40.json, first prompt,
/// with the hosted auto-mode choice omitted per ADR 0025.
#[test]
#[cfg(windows)]
fn bash_outside_reads_wait_for_the_shell_answer() {
    for mode in [Mode::Default, Mode::AcceptEdits] {
        let mut boot = Boot::default();
        let launch = permission::Launch {
            mode: Some(mode),
            allow: Rule::list("Bash(cat *)"),
            ..permission::Launch::default()
        };
        let turns = vec![
            vec![bash_call("t1", "cat ../note.txt", "Read a note")],
            text("Done."),
        ];
        let (mut shell, record) =
            tool_shell(&mut boot, turns, Policy::new(&launch, &[], true), None);
        shell.enter("Read.");
        shell.wait(|shell| {
            shell.conversation.panel_at(WIDTH, HEIGHT).is_some() || !shell.conversation.busy()
        });
        assert!(record.ran().is_empty());
        let screen = shell.screen();
        for row in [
            " cat ../note.txt",
            " Do you want to proceed?",
            " ❯ 1. Yes",
            r"   2. Yes, and always allow access to D:\p from this project",
            "   3. No",
        ] {
            assert!(screen.iter().any(|s| s == row), "{row}: {screen:?}");
        }
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
        assert!(record.ran().is_empty());
    }
}

/// A folder outside the working directories and longer than 160 characters: choice 2 is the rule
/// for the command's first word, and the saved rule does not cover that folder. The same command
/// asks again with the same choices, and a mkdir in the workspace then runs without a prompt.
/// Comparator runs of 2026-12-14 (ticket 34's comment of that date), interactive at 120x40, two
/// runs with an outside folder of 169 characters: Down and Enter on "2. Yes, and don’t ask again
/// for: mkdir *" ran the command and wrote `Bash(mkdir *)` to the workspace's local settings; the
/// next mkdir in that folder drew the same choices and Esc left it not run; `mkdir in3` then ran
/// unasked.
#[test]
#[cfg(windows)]
fn a_saved_first_word_rule_still_asks_for_a_long_folder_outside() {
    let mut boot = Boot::default();
    let folder = "o".repeat(160);
    let outside = |id: &str, name: &str| {
        bash_call(
            id,
            &format!("mkdir -p ../{folder}/{name}"),
            "Create a folder in the long folder",
        )
    };
    let turns = vec![
        vec![outside("t1", "m1")],
        text("Done 1."),
        vec![outside("t2", "m2")],
        text("Done 2."),
        vec![bash_call("t3", "mkdir in3", "Create in3 in the workspace")],
        text("Done 3."),
    ];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    let offers_rule = |shell: &Shell| {
        let choice = "2. Yes, and don\u{2019}t ask again for: mkdir *";
        shell.screen().iter().any(|row| row.ends_with(choice))
    };
    shell.enter("First.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    assert!(offers_rule(&shell), "{:#?}", shell.screen());
    shell.key(Key::Down);
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.rules(), ["Bash(mkdir *)"]);
    let first = format!("mkdir -p ../{folder}/m1");
    assert_eq!(record.ran(), [first.as_str()]);

    shell.enter("Second.");
    shell.wait(|shell| {
        shell.conversation.panel_at(WIDTH, HEIGHT).is_some() || !shell.conversation.busy()
    });
    assert!(
        shell.conversation.panel_at(WIDTH, HEIGHT).is_some(),
        "the saved rule must not run {:?}",
        record.ran().last()
    );
    assert!(offers_rule(&shell), "{:#?}", shell.screen());
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), [first.as_str()]);

    shell.prompt("Third.");
    shell.prompt("Fourth.");
    assert!(shell.conversation.panel_at(WIDTH, HEIGHT).is_none());
    assert_eq!(record.ran(), [first.as_str(), "mkdir in3"]);
    assert_eq!(record.rules(), ["Bash(mkdir *)"]);
}

/// A Provider's turns: bash-repeat-approval-120x40's ping call, then the reply `after` it.
fn ping_turns(after: &str) -> Vec<Vec<Content>> {
    let ping = bash_call(
        "t1",
        "ping -n 1 127.0.0.1",
        "Ping the loopback address once",
    );
    vec![vec![ping], text(after)]
}

#[cfg(windows)]
pub(super) fn summary_shell<'a>(
    boot: &'a mut Boot,
    path: &Path,
) -> (Shell<'a>, Arc<Recording>, Sender<()>) {
    let (provider, release) = anthropic()
        .turns(vec![text("Reply.")])
        .gated(&["<summary>Condensed.</summary>"]);
    let provider = provider.shared();
    let mut chat = chat(std::slice::from_ref(&provider));
    chat.login("anthropic").unwrap();
    let mut shell = shell(boot, talk(chat).0);
    let writer = Writer::create(path.to_owned(), path.parent().unwrap(), Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.prompt("Alpha");
    (shell, provider, release)
}

pub(super) fn history_shell(boot: &mut Boot, combo: bool) -> (Shell<'_>, Arc<Recording>) {
    let recipient = openai().shared();
    let mut chat = chat(&[anthropic().shared(), recipient.clone()]);
    if combo {
        let settings = serde_json::json!({
            "combos":{"team":{"strategy":"priority","targets":[
                {"provider":"openai","model":"openai-default","account":"work"}
            ]}}
        });
        let combo = crate::application::combo::parse_combos(&settings)
            .unwrap()
            .remove("team")
            .unwrap();
        chat.select_combo(combo, vec![Credential::api_key(OPENAI_KEY)])
            .unwrap();
    } else {
        chat.login("anthropic").unwrap();
        chat.login("openai").unwrap();
    }
    chat.restore(vec![user("previous")]);
    (shell(boot, talk(chat).0), recipient)
}

#[test]
fn turn_keys_frame_classic() {
    for command in ["send", "/model openai::openai-default", ""] {
        let mut boot = Boot::default();
        let (mut shell, _) = history_shell(&mut boot, command == "send");
        if command.is_empty() {
            shell.conversation.ask_about_saved_account();
        } else {
            shell.enter(command);
        }
        for width in [8, WIDTH] {
            let (shown, frame) = shell.frame(None, width, HEIGHT);
            let rows = view::classic_frame(width, HEIGHT, &frame);
            assert_eq!(rows, shown.panel.unwrap());
            // With the cursor below the choices, only the rule may scroll off.
            assert_eq!(history_fits(&rows, width, HEIGHT - 1), width == WIDTH);
            assert!(!history_fits(&rows, width, rows.len() - 2));
            if width == WIDTH {
                assert!(history_fits(&rows, width, rows.len() - 1));
            }
        }
    }
}

pub(super) fn permission_shell(boot: &mut Boot) -> Shell<'_> {
    recorded_permission(boot).0
}

pub(super) fn recorded_permission(boot: &mut Boot) -> (Shell<'_>, ToolRecord) {
    let (mut shell, record) = tool_shell(boot, ping_turns("Done."), Policy::default(), None);
    shell.enter("Ping it.");
    shell.take_until(|s| s.conversation.undrawn_prompt());
    (shell, record)
}

/// The review of a Workflow call, whose choices are Yes, View raw script and No.
#[cfg(windows)]
pub(super) fn workflow_review(boot: &mut Boot) -> (Shell<'_>, ToolRecord) {
    let script = "export const meta = {\n  name: 'one',\n  description: 'Ask one agent',\n  \
                  phases: [{ title: 'Ask' }],\n}\nphase('Ask')\nreturn await agent('Hi')\n";
    let call = tool_call("w1", "Workflow", serde_json::json!({ "script": script }));
    let provider = anthropic().turns(vec![vec![call], text("Done.")]).shared();
    let (policy, places) = (Policy::default(), read_places());
    let files = vec![("Workflow".into(), Vec::new())];
    let (mut shell, record) = tool_shell_with(boot, provider, policy, None, places, files, true);
    shell.enter("Run it.");
    shell.take_until(|s| s.conversation.undrawn_prompt());
    (shell, record)
}

/// The permission prompt of a background sub-agent, which no Turn holds.
pub(super) fn agent_permission(boot: &mut Boot) -> (Shell<'_>, ToolRecord) {
    let (mut shell, record, agent) = subagent_recordings::held_kill_agent(boot);
    let call = bash_call("c1", "mkdir marker", "Create a marker directory");
    agent.send(vec![call]).unwrap();
    shell.take_until(|s| s.conversation.undrawn_prompt());
    (shell, record)
}

/// The question of a sub-agent that is to go to another Provider, which is returned too.
#[cfg(windows)]
pub(super) fn agent_elsewhere(boot: &mut Boot) -> (Shell<'_>, Arc<Recording>) {
    subagent_recordings::elsewhere::undrawn(boot)
}

pub(super) fn question_shell(boot: &mut Boot) -> Shell<'_> {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/authorization/ask-user-question-single-and-other-120x40.json"
    ))
    .unwrap();
    question_shell_with(
        boot,
        fixture["cases"][0]["scriptedReplies"][0]["toolUse"]["input"].clone(),
    )
}

fn question_shell_with(boot: &mut Boot, input: serde_json::Value) -> Shell<'_> {
    let call = tool_call("q", "AskUserQuestion", input);
    let provider = anthropic().turns(vec![vec![call], text("Done.")]).shared();
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Default::default(),
        held: None,
        files: Default::default(),
        ended: Default::default(),
    });
    let actions = Actions::new(Policy::default(), read_places(), effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let conversation = talk(chat(&[provider]))
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(boot, conversation);
    shell.login_recording("anthropic");
    shell.enter("Ask me.");
    shell.take_until(|s| s.conversation.modal());
    shell
}

pub(super) fn three_question_shell(boot: &mut Boot) -> Shell<'_> {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/authorization/ask-user-question-three-questions-120x40.json"
    ))
    .unwrap();
    question_shell_with(
        boot,
        fixture["cases"][0]["scriptedReplies"][0]["toolUse"]["input"].clone(),
    )
}

#[test]
fn question_page_change_drops_keys_before_drawn() {
    let mut boot = Boot::default();
    let mut shell = three_question_shell(&mut boot);
    assert!(shell.conversation.undrawn_prompt());
    shell.conversation.drawn();

    // Two Enters in one read on Q1: first selects Red and advances to Q2, second is dropped
    // before Q2's frame is published (neither toggles A nor reaches the composer).
    shell.key(Key::Enter);
    assert!(shell.conversation.undrawn_prompt());
    shell.key(Key::Enter);
    shell.key(Key::Char('x'));
    shell.input(Input::Paste("early".into()), Instant::now(), WIDTH, HEIGHT);
    assert!(shell.conversation.modal());
    assert!(shell.composer.draft().text().is_empty());
    let q2 = shell.conversation.panel_at(WIDTH, HEIGHT).unwrap();
    assert!(q2.iter().any(|r| r == "❯ 1. [ ] A"), "{q2:?}");
    assert!(!q2.iter().any(|r| r.contains("early")), "{q2:?}");

    // After Q2's frame is published and a pause, a single Enter acts on Q2 (toggles A).
    shell.conversation.drawn();
    shell.conversation.typing_paused();
    shell.key(Key::Enter);
    let q2 = shell.conversation.panel_at(WIDTH, HEIGHT).unwrap();
    assert!(q2.iter().any(|r| r == "❯ 1. [✔] A"), "{q2:?}");

    // Move to Q3 and publish it.
    shell.key(Key::Right);
    assert!(shell.conversation.undrawn_prompt());
    shell.conversation.drawn();

    // Two Enters in one read on Q3 (the last question): first selects Small and advances to
    // Review, second is dropped so Review is shown and NOT submitted.
    shell.key(Key::Enter);
    assert!(shell.conversation.undrawn_prompt());
    shell.key(Key::Enter);
    assert!(shell.conversation.modal());
    assert!(shell.composer.draft().text().is_empty());
    let review = shell.conversation.panel_at(WIDTH, HEIGHT).unwrap();
    assert!(
        review.iter().any(|r| r == "Review your answers"),
        "{review:?}"
    );
    assert!(
        review.iter().any(|r| r == "❯ 1. Submit answers"),
        "{review:?}"
    );

    // After Review's frame is published and a pause, a single Enter submits.
    shell.conversation.drawn();
    shell.conversation.typing_paused();
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert!(shell.screen().iter().any(|r| r.contains("Done.")));
    assert!(shell.composer.draft().text().is_empty());
}

#[test]
fn question_page_change_drops_before_prompt_after_draw() {
    let mut boot = Boot::default();
    let mut shell = three_question_shell(&mut boot);
    shell.conversation.drawn();
    // Advance Q1 -> Q2 and mark Q2 drawn, then deliver a key whose console read predated
    // Q2's frame. The page change keeps `defer_prompt` from giving it to the composer.
    shell.key(Key::Enter);
    assert!(shell.conversation.undrawn_prompt());
    shell.conversation.drawn();
    shell.take_console_input(
        Some(0),
        false,
        Input::Key(Key::Char('x')),
        Instant::now(),
        WIDTH,
        HEIGHT,
    );
    assert!(shell.conversation.modal());
    assert!(shell.composer.draft().text().is_empty());
    let q2 = shell.conversation.panel_at(WIDTH, HEIGHT).unwrap();
    assert!(q2.iter().any(|r| r == "❯ 1. [ ] A"), "{q2:?}");
}

const PLAN: &str = "## Plan\n\n1. Create the marker directory.\n2. Report back.\n";

fn planning<'a>(boot: &'a mut Boot, plan: &str) -> Shell<'a> {
    let mut policy = Policy::default();
    policy.mode = Mode::Plan;
    planning_with(boot, plan, policy)
}

fn planning_with<'a>(boot: &'a mut Boot, plan: &str, policy: Policy) -> Shell<'a> {
    let files = Files::default();
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Default::default(),
        held: None,
        files: files.clone(),
        ended: Default::default(),
    });
    let actions = Actions::new(policy, read_places(), effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let path = actions.plan_for_replay(Path::new(fixture_path!("profile")), false);
    let provider = anthropic()
        .turns(vec![
            vec![write_call("w1", path.to_str().unwrap(), plan)],
            vec![tool_call(
                "e1",
                "ExitPlanMode",
                serde_json::json!({ "plan": plan }),
            )],
            text("Coding done."),
        ])
        .shared();
    let conversation = talk(chat(&[provider]))
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(boot, conversation);
    shell.login_recording("anthropic");
    shell
}

/// The question whether to switch the Model of a conversation that the Provider has cached.
#[cfg(windows)]
pub(super) fn model_switch(boot: &mut Boot) -> Shell<'_> {
    dialog_clicks::switching(boot).0
}

/// The choices of /rewind for the last of two prompts, before a frame showed them.
#[cfg(windows)]
pub(super) fn rewind_choices<'a>(boot: &'a mut Boot, scratch: &Scratch) -> Shell<'a> {
    dialog_clicks::rewinding(boot, scratch, 1)
}

pub(super) fn plan_dialog_shell(boot: &mut Boot) -> Shell<'_> {
    let mut shell = planning(boot, &PLAN.repeat(30));
    shell.enter("Plan the marker.");
    shell.take_until(|s| s.conversation.undrawn_prompt());
    shell
}

fn publish_plan(shell: &mut Shell, height: usize) -> Vec<String> {
    publish_plan_at(shell, height, 1)
}

fn publish_plan_at(shell: &mut Shell, height: usize, frame: u64) -> Vec<String> {
    shell.conversation.reopen_prompt();
    assert!(shell.conversation.undrawn_prompt());
    let mut rows = Vec::new();
    shell
        .publish_prompt(|shell| {
            rows = shell.screen_at(WIDTH, height);
            // The person has had the time to read the plan.
            (shell.conversation).drawn_at(frame, Instant::now() - Duration::from_secs(1));
            Ok(Some(frame))
        })
        .unwrap();
    rows
}

#[test]
fn plan_dialog_changed_area() {
    for classic in [false, true] {
        for (width, height) in [(80, 10), (120, 14), (80, 12), (80, HEIGHT)] {
            let mut boot = Boot::default();
            let mut shell = plan_dialog_shell(&mut boot);
            if classic {
                let mut drawing: Drawing = Drawing {
                    screen: Screen::Classic(0),
                    message: None,
                    shown: None,
                };
                let size = std::cell::Cell::new((WIDTH, HEIGHT));
                shell
                    .draw_with(
                        &mut drawing,
                        || Ok(size.get()),
                        |_, _, rows| {
                            assert!(rows.iter().any(|row| row.contains("Report back.")));
                            size.set((width, height));
                            Ok(())
                        },
                    )
                    .unwrap();
                assert!(drawing.shown.is_none());
            } else {
                let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
                let backend = TestBackend::new(width as u16, height as u16);
                Terminal::new(backend)
                    .unwrap()
                    .draw(|area| area.render_widget(&frame, area.area()))
                    .unwrap();
            }
            shell.conversation.drawn();
            shell.key_at(Key::Enter, width, height);
            assert!(shell.conversation.modal(), "{classic} {width}x{height}");
            shell.screen();
            shell.conversation.typing_paused();
            shell.key(Key::Enter);
            assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
        }
    }
}

#[test]
fn plan_dialog_resize_before_escape() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    publish_plan(&mut shell, HEIGHT);
    shell.conversation.resized();
    shell.read_input(Some(0), Input::Key(Key::Esc), Instant::now(), WIDTH, HEIGHT);
    assert!(!shell.conversation.modal());
    assert_eq!(shell.conversation.mode(), Mode::Plan);
}

/// A background agent's prompt that waited while /tui changed the renderer takes no key before a
/// frame there shows it.
#[test]
fn a_waiting_agents_prompt_needs_a_frame_of_the_new_renderer() {
    let mut boot = Boot::default();
    let (mut shell, _) = agent_permission(&mut boot);
    shell.conversation.drawn();
    shell.conversation.defer_prompt();
    shell.conversation.renderer_changed();
    shell.conversation.reopen_prompt();
    assert!(shell.conversation.undrawn_prompt());
}

#[test]
fn plan_dialog_long_feedback() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    let before = publish_plan(&mut shell, HEIGHT);
    shell.key(Key::Char('3'));
    let prefix = "x".repeat(3200) + &"界".repeat(80);
    let text = prefix.clone() + "tail!";
    shell.input(Input::Paste(text), Instant::now(), WIDTH, HEIGHT);
    let rows = shell.screen();
    // The same 28 viewport rows, including the last plan line and its arrow.
    assert_eq!(&rows[1..29], &before[3..31]);
    assert!(rows[28].ends_with('↓'));
    assert!(rows[34].starts_with("   ❯ 3. "));
    assert!(rows[36].ends_with("tail!"));
    assert!(shell.inverse().contains(&(36, 45)));
    assert!(shell
        .conversation
        .route_input(&Input::Key(Key::BackTab), None, Instant::now()));
    shell.key(Key::Backspace);
    assert!(shell.screen().iter().any(|row| row.ends_with("tail")));
    shell.conversation.renderer_changed();
    publish_plan(&mut shell, 4);
    shell.key_at(Key::Backspace, WIDTH, 4);
    shell.key_at(Key::Char('1'), WIDTH, 4);
    shell.input(Input::Paste("z".into()), Instant::now(), WIDTH, 4);
    shell.key_at(Key::BackTab, WIDTH, 4);
    assert!(shell.conversation.modal());
    shell.conversation.renderer_changed();
    publish_plan(&mut shell, HEIGHT);
    shell.conversation.typing_paused();
    shell.key(Key::BackTab);
    assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
    assert!(
        matches!(shell.transcript.last(), Some(Entry::Submitted { line, .. })
        if line == &(prefix + "tai1z"))
    );
}

#[test]
fn plan_dialog_classic_last_plan_row() {
    let mut boot = Boot::default();
    let mut shell = planning(&mut boot, &"Check the marker.\n".repeat(40));
    shell.enter("Plan the marker.");
    shell.take_until(|s| s.conversation.undrawn_prompt());
    publish_plan(&mut shell, HEIGHT);
    shell.key(Key::Char('3'));
    shell.input(
        Input::Paste("x".repeat(3200)),
        Instant::now(),
        WIDTH,
        HEIGHT,
    );
    shell.key(Key::PageDown);
    // Classic needs one line below the panel for the terminal cursor.
    for height in [12, 11] {
        let (_, frame) = shell.frame(None, WIDTH, height);
        let rows = view::classic_frame(WIDTH, height, &frame);
        assert!(rows[0].contains("Check the marker."));
        assert!(rows.iter().any(|row| row.contains("\x1b[7m ")));
    }
    shell.conversation.drawn();
    shell.key_at(Key::BackTab, WIDTH, 11);
    assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
}

#[test]
fn plan_dialog_arrow_alone_cannot_approve() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    let rows = publish_plan(&mut shell, 12);
    assert!(rows.iter().any(|row| row.trim() == "↓"));
    assert!(rows.iter().any(|row| row.contains("auto-accept")));
    shell.key_at(Key::BackTab, WIDTH, 12);
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    assert!(shell.conversation.modal());
}

#[test]
fn plan_dialog_clipped_body() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    let rows = publish_plan(&mut shell, 6);
    assert!(rows.iter().any(|row| row.contains("auto-accept")));
    assert!(!rows.iter().any(|row| row.ends_with('↓')));
    shell.key_at(Key::Enter, WIDTH, 6);
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    assert!(shell.conversation.modal());
}

#[test]
fn plan_dialog_escape_read_before_publication() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    let early_escape = |shell: &mut Shell, frame| {
        shell.read_input(
            Some(frame),
            Input::Key(Key::Esc),
            Instant::now(),
            WIDTH,
            HEIGHT,
        );
    };
    // Console::before_prompt also covers OS input pending at publication.
    publish_plan(&mut shell, HEIGHT);
    early_escape(&mut shell, 0);
    assert!(!shell.conversation.modal());
    assert_eq!(shell.conversation.mode(), Mode::Plan);
}

#[test]
fn plan_dialog_scroll_escape() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    publish_plan(&mut shell, HEIGHT);
    shell.key(Key::PageDown);
    shell.key(Key::Esc);
    assert!(!shell.conversation.modal());
    assert_eq!(shell.conversation.mode(), Mode::Plan);
}

#[test]
fn plan_dialog_scroll_batch() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    publish_plan(&mut shell, HEIGHT);
    for input in keys::Parser::default().push("\x1b[6~\r") {
        shell.input(input, Instant::now(), WIDTH, HEIGHT);
    }
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    assert!(shell.conversation.undrawn_prompt());
    assert!(publish_plan(&mut shell, HEIGHT)
        .iter()
        .any(|row| row.ends_with('↑')));
    shell.conversation.typing_paused();
    shell.key(Key::Enter);
    assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
}

#[test]
fn plan_dialog_hidden_choices() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    assert!(!publish_plan(&mut shell, 4)
        .iter()
        .any(|row| row.contains("auto-accept")));
    shell.key_at(Key::Enter, WIDTH, 4);
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    assert!(shell.conversation.modal());
    shell.key_at(Key::Esc, WIDTH, 4);
    assert!(!shell.conversation.modal());
}

#[test]
fn plan_dialog_resize_boundary() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    publish_plan(&mut shell, HEIGHT);
    shell.conversation.resized();
    publish_plan(&mut shell, 4);
    shell.key_at(Key::Enter, WIDTH, 4);
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    shell.conversation.resized();
    shell.key(Key::Char('1'));
    assert_eq!(shell.composer.draft().text(), "");
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    publish_plan(&mut shell, HEIGHT);
    shell.conversation.typing_paused();
    shell.key(Key::Enter);
    assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
}

#[test]
fn plan_dialog_digest_precedes_masking() {
    let scratch = Scratch::new("plan-mask");
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let plan = format!("{PLAN}Dummy example: {ANTHROPIC_KEY}");
    let mut shell = planning(&mut boot, &plan);
    let writer = Writer::create(path.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    shell.enter("Plan the marker.");
    shell.take_until(|s| s.conversation.undrawn_prompt());
    publish_plan(&mut shell, HEIGHT);
    shell.key(Key::BackTab);
    shell.take_until(|s| !s.conversation.busy());
    drop(shell);
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(!saved.contains(ANTHROPIC_KEY));
    let digest = ring::digest::digest(&ring::digest::SHA256, plan.as_bytes());
    let expected: String = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    assert!(saved.contains(&expected));
}

#[test]
fn plan_dialog_short_journal() {
    use crate::adapters::output::journal::Projects;
    use crate::application::session::Store;
    // plan-mode-120x40.json, e12-empty-yes. No digest or saved plan path.
    let scratch = Scratch::new("plan-short");
    let store = Projects {
        workspace: PathBuf::from(r"D:\p\ws"),
        data: scratch.0.clone(),
        entrypoint: Entrypoint::Shell,
        recipient: None,
    };
    let id = "11111111-1111-4111-8111-111111111111";
    let mut boot = Boot::default();
    let mut shell = planning(&mut boot, "");
    shell
        .conversation
        .open_journal(Recorder::new(store.create(id)), &Reopened::default());
    shell.enter("Plan the marker.");
    shell.take_until(|s| s.conversation.undrawn_prompt());
    assert!(publish_plan(&mut shell, HEIGHT)
        .iter()
        .any(|r| r.contains("Exit plan mode?")));
    shell.key(Key::Enter);
    shell.take_until(|s| !s.conversation.busy());
    assert_eq!(shell.conversation.mode(), Mode::Default);
    drop(shell);
    // MEASURED-6.md, r6-plan-choices. Approval clears the prompt's plan mode.
    let session = store.find(id).unwrap();
    let mode = store.open(&session).unwrap().1.saved_mode;
    assert_eq!(mode, None);
    assert_eq!(
        resumed_mode(
            Mode::Default,
            mode,
            &permission::Launch::default(),
            ModeOpening::Launch(Entrypoint::Shell, &cli::Reopen::Resume(id.into())),
        ),
        Mode::Default
    );
    let path = session.location;
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains(r#""permissionMode":"default""#));
    assert!(!saved.contains("questionSwitch"));
    assert!(!saved.contains("modeKey"));
    assert!(!saved.contains("shownPlanDigest"));
    assert!(saved.contains("\"planExists\":false"));
    let (shell, _) = journal_shell(&mut boot, vec![], Policy::default(), None, &path);
    assert!(shell.screen().iter().any(|row| row == "● Exited plan mode"));
}

#[test]
fn plan_dialog_reopen_and_fork_keep_launch_mode() {
    let scratch = Scratch::new("plan-launch");
    let path = scratch.0.join("parent.jsonl");
    let mut boot = Boot::default();
    let mut parent = planning(&mut boot, PLAN);
    let writer = Writer::create(path.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
    parent
        .conversation
        .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
    parent.enter("Plan the marker.");
    parent.wait(|s| s.conversation.modal());
    parent.key(Key::Enter);
    parent.wait(|s| !s.conversation.busy());
    assert_eq!(parent.conversation.mode(), Mode::AcceptEdits);
    drop(parent);
    let reopened = journal::reopen(kept(&path));
    for launch in [
        Mode::Default,
        Mode::Plan,
        Mode::DontAsk,
        Mode::AcceptEdits,
        Mode::BypassPermissions,
    ] {
        let mut policy = Policy::default();
        policy.mode = launch;
        let (mut child, _) = tool_shell(&mut boot, vec![], policy.clone(), None);
        let recorder = Recorder::forked(Box::new(crate::application::session::Unsaved), &reopened);
        child.conversation.open_journal(recorder, &reopened);
        let fork_mode = child.conversation.mode();
        drop(child);
        let (resumed, _) = journal_shell(&mut boot, vec![], policy, None, &path);
        assert_eq!([resumed.conversation.mode(), fork_mode], [launch; 2]);
    }
}

#[test]
fn plan_dialog_journal() {
    // plan-dialog-no-auto-outcomes-120x40.json, expected.transcript
    for (i, keys) in [
        vec![Key::Enter],
        vec![Key::Down, Key::Enter],
        vec![Key::BackTab],
        vec![Key::Down, Key::Down, Key::Char('x'), Key::Enter],
        vec![Key::Esc],
    ]
    .into_iter()
    .enumerate()
    {
        let scratch = Scratch::new("plan-journal");
        let path = scratch.0.join("session.jsonl");
        let mut boot = Boot::default();
        let mut shell = planning(&mut boot, PLAN);
        let writer = Writer::create(path.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
        shell
            .conversation
            .open_journal(Recorder::new(Box::new(writer)), &Reopened::default());
        shell.enter("Plan the marker.");
        shell.wait(|s| s.conversation.modal());
        for key in keys {
            shell.key(key);
        }
        shell.wait(|s| !s.conversation.busy());
        drop(shell);
        let saved = std::fs::read_to_string(&path).unwrap();
        let records: Vec<serde_json::Value> = saved
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let result = records
            .iter()
            .find(|r| r["message"]["content"][0]["tool_use_id"] == "e1")
            .unwrap();
        let written = records
            .iter()
            .find(|r| r["message"]["content"][0]["tool_use_id"] == "w1")
            .unwrap();
        assert_eq!(
            written["permissionDecision"],
            serde_json::json!({"decision":"accept","source":"config","reasonType":"other"})
        );
        let decision = &result["permissionDecision"];
        if i < 3 {
            assert_eq!(decision["source"], "user_temporary");
            assert_eq!(decision["decision"], "accept");
            assert_eq!(decision["grantScope"], "session");
            if i == 1 {
                assert!(decision.get("shownPlanDigest").is_none());
            } else {
                assert_eq!(
                    decision["shownPlanDigest"],
                    "155e493ae853b3c0a9ea4bec18d79279e2ee93c7ade7c0709084e0d51cd4302f"
                );
            }
            assert_eq!(result["toolUseResult"]["plan"], PLAN);
            assert!(records
                .iter()
                .any(|r| r["attachment"]["type"] == "plan_mode_exit"
                    && r["attachment"]["planExists"] == true));
            assert!(records.iter().any(|r| r["type"] == "permission-mode"
                && r.get("questionSwitch").is_none()
                && r.get("modeKey").is_none()
                && r["permissionMode"] == if i == 1 { "default" } else { "acceptEdits" }));
        } else {
            assert_eq!(result["toolDenialKind"], "user-rejected");
            if i == 3 {
                assert_eq!(decision["source"], "user_reject");
                assert_eq!(result["userFeedback"], "x");
                assert_eq!(result["holdsPersonsWords"], true);
            } else {
                assert_eq!(result["toolDenialBeforeRun"], true);
                assert!(records.iter().any(|r| r["rowSource"] == "harness"
                    && r["message"]["content"][0]["text"]
                        == "[Request interrupted by user for tool use]"));
                assert!(result.get("permissionDecision").is_none());
            }
            assert!(!saved.contains("plan_mode_exit"));
        }
        let mut policy = Policy::default();
        policy.mode = Mode::Plan;
        let (shell, _) = journal_shell(&mut boot, vec![], policy, None, &path);
        // ADR 0041 records the approval. No fixture grants it again at launch.
        assert_eq!(shell.conversation.mode(), Mode::Plan);
        let rows = shell.screen().join("\n");
        assert!(
            rows.contains(if i < 3 {
                "Approved Ryuzi's plan"
            } else {
                "Rejected Ryuzi's plan"
            }),
            "{rows}"
        );
        assert!(rows.contains("Create the marker directory."));
        assert!(rows.contains("● Updated plan"), "{rows}");
        drop(shell);
        let reopened = journal::reopen(kept(&path));
        // Approval already supplied the boundary before the next request.
        assert_eq!(
            reopened
                .history
                .iter()
                .filter(|message| matches!(message,
                    Message::System(text) if text.starts_with("## Exited Plan Mode\n")
                ))
                .count(),
            usize::from(i < 3)
        );
        let exit = reopened
            .history
            .iter()
            .find_map(|m| match m {
                Message::AssistantBlocks(blocks) => blocks.iter().find_map(|b| match b {
                    Content::ToolUse(call) if call.name == "ExitPlanMode" => Some(call),
                    _ => None,
                }),
                _ => None,
            })
            .unwrap();
        assert_eq!(exit.text("plan"), Some(PLAN));
        assert!(exit.text("planFilePath").is_some());
    }
}

#[test]
fn plan_dialog_digit_before_frame_goes_to_composer_and_does_not_approve() {
    let mut boot = Boot::default();
    let mut shell = planning(&mut boot, PLAN);
    for input in keys::Parser::default().push("Plan the marker.\r1") {
        if matches!(input, Input::Key(Key::Char('1'))) {
            // The Turn opens its dialog between two inputs from one read.
            shell.take_until(|s| s.conversation.undrawn_prompt());
            shell.publish_prompt(|_| Ok(None)).unwrap();
        }
        shell.input(input, Instant::now(), WIDTH, HEIGHT);
    }
    assert_eq!(shell.composer.draft().text(), "1");
    assert_eq!(shell.conversation.mode(), Mode::Plan);
    assert!(shell.conversation.busy());
    assert!(publish_plan(&mut shell, HEIGHT)
        .iter()
        .any(|r| r.contains("Ready to code?")));
    shell.conversation.typing_paused();
    shell.key(Key::Char('1'));
    shell.take_until(|s| !s.conversation.busy());
    assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
}

#[test]
fn question_hidden_focus() {
    let mut boot = Boot::default();
    let mut shell = question_shell(&mut boot);
    assert!(!shell.screen_at(WIDTH, 4).iter().any(|r| r.contains("Red")));
    shell.conversation.drawn();
    shell.key_at(Key::Enter, WIDTH, 4);
    assert!(shell.conversation.modal());
    assert!(shell.screen()[31].contains("Red"));
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
}

// Reference: chunk-7efwbsvy.js Hde, chunk-mj5w9p1s.js HNo/bt (takesPasteFromOtherRows).
// Pasting from any row on a question page focuses Other and appends to it.
#[test]
fn question_other_paste() {
    let mut boot = Boot::default();
    let mut shell = question_shell(&mut boot);
    shell.conversation.drawn();
    shell.input(Input::Paste("Gr".into()), Instant::now(), WIDTH, HEIGHT);
    assert_eq!(shell.screen()[35], "❯ 3. Gr");
    shell.input(Input::Paste("een".into()), Instant::now(), WIDTH, HEIGHT);
    assert_eq!(shell.screen()[35], "❯ 3. Green");
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert!(shell
        .screen()
        .iter()
        .any(|r| r.contains("Which color? → Green")));
    assert!(shell.composer.draft().text().is_empty());
}

#[test]
fn question_other_paste_normalizes_controls_and_keeps_long_text() {
    let mut boot = Boot::default();
    let mut shell = question_shell(&mut boot);
    shell.conversation.drawn();
    shell.input(
        Input::Paste("a\tb\x1b[31mc\x1bd\x07e\x03f\0g\r\nh".into()),
        Instant::now(),
        WIDTH,
        HEIGHT,
    );
    assert_eq!(shell.screen()[35], "❯ 3. a    bcdefgh");
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert!(shell
        .screen()
        .iter()
        .any(|r| r.contains("Which color? → a    bcdefgh")));
    assert!(shell.composer.draft().text().is_empty());
}

#[test]
fn question_ctrl_c() {
    for focus in 0..4 {
        let mut boot = Boot::default();
        let mut shell = question_shell(&mut boot);
        shell.conversation.drawn();
        for _ in 0..focus {
            shell.key(Key::Down);
        }
        let before = shell.screen();
        for _ in 0..2 {
            assert!(shell.key(Key::CtrlC).is_empty());
            assert_eq!(shell.screen(), before);
            assert!(shell.conversation.turn_running());
        }
        shell.key(Key::Esc);
        assert!(!shell.conversation.modal());
        assert!(shell.key(Key::CtrlC).is_empty());
    }
}

#[test]
fn cancel_before_question_or_plan_publication() {
    for make in [question_shell, permission_shell, plan_dialog_shell] {
        for (key, delay) in [(Key::Esc, 0), (Key::CtrlC, 799), (Key::CtrlC, 801)] {
            let mut boot = Boot::default();
            let mut shell = make(&mut boot);
            assert!(shell.conversation.undrawn_prompt());
            let at = Instant::now();
            shell.read_input(Some(0), Input::Key(key), at, WIDTH, HEIGHT);
            assert!(!shell.conversation.modal());
            if key == Key::CtrlC {
                let again = at + Duration::from_millis(delay);
                let effects = shell.input(Input::Key(key), again, WIDTH, HEIGHT);
                assert_eq!(effects == [Effect::Exit], delay < 800);
            }
        }
    }
    for key in [Key::Esc, Key::CtrlC] {
        let mut boot = Boot::default();
        let mut shell = three_question_shell(&mut boot);
        shell.conversation.drawn();
        shell.key(Key::Enter);
        assert!(shell.conversation.undrawn_prompt());
        shell.key(key);
        assert!(!shell.conversation.modal());
    }
}

#[test]
fn wheel_scrolls_a_tall_panel_and_leaves_the_transcript_alone() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.enter("/help");
    let bottom = shell.screen_at(WIDTH, 6);
    let wheel = |shell: &mut Shell, report| {
        for input in keys::Parser::default().push(report) {
            shell.input(input, Instant::now(), WIDTH, 6);
        }
    };
    wheel(&mut shell, "\x1b[<64;1;1M");
    assert_eq!(shell.panel_scroll, 3);
    assert_ne!(shell.screen_at(WIDTH, 6), bottom);
    shell.key_at(Key::PageUp, WIDTH, 6);
    assert_eq!(shell.panel_scroll, 6);
    shell.key_at(Key::PageDown, WIDTH, 6);
    wheel(&mut shell, "\x1b[<65;1;1M");
    assert_eq!(shell.screen_at(WIDTH, 6), bottom);
    assert_eq!(shell.scroll, 0);
    shell.key(Key::Esc);
    shell.composer.set_renderer(Renderer::Classic);
    shell.transcript = vec![Entry::Row("row".into()); 50].into();
    wheel(&mut shell, "\x1b[<64;1;1M");
    assert_eq!(shell.scroll, 0);
}

#[test]
fn accounts_interrupt_goes_back_and_arms_exit() {
    for delay in [799, 801] {
        let mut boot = Boot::default();
        let (mut shell, _) = history_shell(&mut boot, false);
        shell.conversation.open_accounts("openai");
        let before = shell.screen();
        let at = Instant::now();
        let key = Input::Key(Key::CtrlC);
        assert!(shell.input(key.clone(), at, WIDTH, HEIGHT).is_empty());
        assert!(shell.conversation.modal());
        assert_ne!(shell.screen(), before);
        assert_eq!(shell.screen()[39], "  Press Ctrl-C again to exit");
        let again = at + Duration::from_millis(delay);
        let effects = shell.input(key, again, WIDTH, HEIGHT);
        assert_eq!(effects == [Effect::Exit], delay < 800);
    }
}

#[test]
fn dialog_cancellation_restores_the_guide_or_dismisses_only_the_panel() {
    for (command, hint) in [
        ("/cost", "close"),
        ("/status", "close"),
        ("/model", "close"),
        ("/help", "close"),
        ("/plugins", "close"),
        ("/rewind", "cancel"),
        ("/permissions", "close"),
        ("/export", "cancel"),
    ] {
        let mut boot = Boot::default();
        let (conversation, _) = talk(chat(&[anthropic().shared(), openai().shared()]));
        let mut shell = shell(&mut boot, conversation);
        shell.enter(command);
        let before = shell.screen();
        let at = Instant::now();
        let press = |shell: &mut Shell, gap| {
            let read = at + Duration::from_millis(gap);
            assert!(shell
                .input(Input::Key(Key::CtrlC), read, WIDTH, HEIGHT)
                .is_empty());
        };
        press(&mut shell, 0);
        let armed = format!("  Press Ctrl-C again to {hint}");
        assert!(shell.screen().contains(&armed), "{command}");
        assert!(!shell.composer.exit_armed(at));
        shell.tick(at + Duration::from_millis(800));
        assert_eq!(shell.screen(), before, "{command}");
        press(&mut shell, 801);
        assert!(shell.screen().contains(&armed), "{command}");
        press(&mut shell, 1600);
        assert!(
            !shell.conversation.modal() && shell.export.is_none(),
            "{command}"
        );
        assert!(shell.key(Key::CtrlC).is_empty(), "{command}");
    }
}

#[test]
fn interrupt_panels_and_expire_the_exit_window() {
    for command in ["/login", "/login openai default"] {
        for delay in [799, 801] {
            let mut boot = Boot::default();
            let (conversation, _) = talk(chat(&[anthropic().shared(), openai().shared()]));
            let mut shell = shell(&mut boot, conversation);
            shell.enter(command);
            assert!(
                shell.conversation.modal() || shell.export.is_some(),
                "{command}"
            );
            let at = Instant::now();
            assert!(shell
                .input(Input::Key(Key::CtrlC), at, WIDTH, HEIGHT)
                .is_empty());
            assert!(
                !shell.conversation.modal() && shell.export.is_none(),
                "{command}"
            );
            assert_eq!(
                shell.composer.footer(),
                Some("  Press Ctrl-C again to exit")
            );
            let again = at + Duration::from_millis(delay);
            let effects = shell.input(Input::Key(Key::CtrlC), again, WIDTH, HEIGHT);
            assert_eq!(effects == [Effect::Exit], delay < 800, "{command}");
        }
    }
}

/// As in turn-keys-120x40.json, digits read before a permission prompt belong to the draft.
#[test]
fn screen_reader_keeps_early_digits_out_of_the_answer() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, ping_turns("Done."), Policy::default(), None);
    shell.reader = Some(shell::Reader::new(
        reader::Settings::read(true, |_| None).unwrap(),
    ));
    shell.enter("Ping it.");
    shell.take_until(|s| s.conversation.undrawn_prompt());
    shell.key(Key::Char('1'));
    assert_eq!(shell.composer.draft().text(), "1");
    shell.conversation.reopen_prompt();
    shell.conversation.drawn();
    shell.key(Key::Enter);
    assert!(shell.conversation.asking());
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
    assert!(record.ran().is_empty());
}

/// The answer line's number and Enter follow the rule of the other keys: they allow nothing in
/// one go with a key that went to the composer.
#[test]
fn screen_reader_answer_in_one_go_with_an_early_key_allows_nothing() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, ping_turns("Done."), Policy::default(), None);
    shell.reader = Some(shell::Reader::new(
        reader::Settings::read(true, |_| None).unwrap(),
    ));
    shell.enter("Ping it.");
    shell.take_until(|s| s.conversation.undrawn_prompt());
    shell.conversation.drawn_at(2, Instant::now());
    let start = Instant::now();
    let early = Input::Key(Key::Char('x'));
    shell.read_input(Some(0), early, start, WIDTH, HEIGHT);
    assert_eq!(shell.composer.draft().text(), "x");
    shell.conversation.reopen_prompt();
    for (after, asking) in [(600, true), (2200, false)] {
        for key in [Key::Char('1'), Key::Enter] {
            let at = start + Duration::from_millis(after);
            shell.input(Input::Key(key), at, WIDTH, HEIGHT);
        }
        assert_eq!(shell.conversation.asking(), asking, "{after} ms");
    }
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(record.ran(), ["ping -n 1 127.0.0.1"]);
}

/// In the screen-reader mode a text field that has the focus takes a typed digit, a full-width
/// one as typed; the answer line takes none (chunk-yvcsrpsf.js, `if(F)` above `Nq`). The words
/// of the rule, then the words of a No.
#[test]
fn screen_reader_permission_words_keep_a_typed_digit() {
    for (keys, words) in [
        (&[Key::Down][..], " 1１"),
        (&[Key::Up, Key::Tab][..], "no 1１"),
    ] {
        let mut boot = Boot::default();
        let (mut shell, record) =
            tool_shell(&mut boot, ping_turns("Done."), Policy::default(), None);
        shell.reader = Some(shell::Reader::new(
            reader::Settings::read(true, |_| None).unwrap(),
        ));
        shell.enter("Ping it.");
        shell.take_until(|s| s.conversation.undrawn_prompt());
        shell.conversation.reopen_prompt();
        shell.conversation.drawn();
        for &key in keys {
            shell.key(key);
        }
        for c in words.chars() {
            shell.key(Key::Char(c));
        }
        let screen = shell.screen();
        shell.key(Key::Esc);
        shell.wait(|s| !s.conversation.busy());
        assert!(record.ran().is_empty());
        assert!(
            screen.iter().any(|row| row.contains(words)),
            "{words:?}: {screen:#?}"
        );
    }
}

/// In the screen-reader mode Backspace takes a character from the text field that has the focus
/// and Enter sends its words; Enter on an empty field answers nothing (chunk-yvcsrpsf.js, `L$e`).
/// The words of a No, then the plan's feedback.
#[test]
fn screen_reader_permission_words_take_backspace_and_enter() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, ping_turns("Done."), Policy::default(), None);
    shell.reader = Some(shell::Reader::new(
        reader::Settings::read(true, |_| None).unwrap(),
    ));
    shell.enter("Ping it.");
    shell.take_until(|s| s.conversation.undrawn_prompt());
    shell.conversation.reopen_prompt();
    shell.conversation.drawn();
    shell.key(Key::Up);
    shell.key(Key::Tab);
    shell.key(Key::Enter);
    assert!(
        shell.conversation.numbered_panel().is_some(),
        "an empty field sends nothing"
    );
    for c in "nox".chars() {
        shell.key(Key::Char(c));
    }
    shell.key(Key::Backspace);
    let screen = shell.screen();
    assert!(
        screen.iter().any(|row| row.trim_end().ends_with("No, no")),
        "{screen:#?}"
    );
    shell.key(Key::Enter);
    assert!(shell.conversation.numbered_panel().is_none());
    shell.wait(|s| !s.conversation.busy());
    assert!(record.ran().is_empty());
}

#[test]
fn screen_reader_plan_feedback_takes_backspace_and_enter() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    shell.reader = Some(shell::Reader::new(
        reader::Settings::read(true, |_| None).unwrap(),
    ));
    publish_plan(&mut shell, HEIGHT);
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert!(
        shell.conversation.numbered_panel().is_some(),
        "an empty field sends nothing"
    );
    for c in "add testsx".chars() {
        shell.key(Key::Char(c));
    }
    shell.key(Key::Backspace);
    let screen = shell.screen();
    assert!(
        screen
            .iter()
            .any(|row| row.trim_end().ends_with("add tests")),
        "{screen:#?}"
    );
    shell.key(Key::Enter);
    assert!(shell.conversation.numbered_panel().is_none());
    shell.wait(|s| !s.conversation.busy());
}

/// The same source: the plan's feedback field takes a typed digit in the screen-reader mode.
#[test]
fn screen_reader_plan_feedback_keeps_a_typed_digit() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    shell.reader = Some(shell::Reader::new(
        reader::Settings::read(true, |_| None).unwrap(),
    ));
    publish_plan(&mut shell, HEIGHT);
    shell.key(Key::Down);
    shell.key(Key::Down);
    for c in "add 1１".chars() {
        shell.key(Key::Char(c));
    }
    let screen = shell.screen();
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
    assert!(
        screen.iter().any(|row| row.contains("add 1１")),
        "{screen:#?}"
    );
}

#[test]
fn screen_reader_waits_for_the_flat_prompt_before_taking_answers() {
    let mut boot = Boot::default();
    let mut shell = plan_dialog_shell(&mut boot);
    let settings = reader::Settings::read(true, |_| Some("600000".into())).unwrap();
    shell.reader = Some(shell::Reader::new(settings));
    let writer = reader::Writer::new(settings, Instant::now(), (WIDTH, HEIGHT));
    let mut drawing: Drawing = Drawing {
        screen: Screen::Reader(Box::new(writer)),
        message: None,
        shown: None,
    };
    shell
        .publish_prompt(|shell| {
            shell.draw_with(
                &mut drawing,
                || Ok((WIDTH, HEIGHT)),
                |_, _, _| unreachable!(),
            )?;
            Ok(Some(1))
        })
        .unwrap();
    assert!(
        shell.conversation.undrawn_prompt(),
        "the first frame is still held"
    );
}

/// fixtures/authorization/turn-keys-120x40.json, k-early-1 and k-early-paste. Polling
/// can open a question between reading a batch and handling it. The composer keeps that
/// batch in order. Only a key after the first frame can grant permission.
#[test]
fn keys_before_the_prompt_is_drawn_do_not_answer_it() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, ping_turns("Done."), Policy::default(), None);
    shell.enter("Ping it.");
    shell.take_until(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    shell.key(Key::Enter);
    shell.key(Key::Char('2'));
    shell.input(Input::Paste("3".into()), Instant::now(), WIDTH, HEIGHT);
    shell.key(Key::Char('1'));
    thread::sleep(Duration::from_millis(50));
    shell.tick(Instant::now());
    assert!(record.ran().is_empty(), "nothing runs");
    assert!(record.rules().is_empty(), "nothing is saved");
    assert!(shell.conversation.busy());
    assert_eq!(shell.composer.draft().text(), "231");
    // It waits for the draft, and shows once that is left alone.
    assert_eq!(shell.screen()[35], "  Waiting for permission…");
    shell.conversation.reopen_prompt();
    let screen = shell.screen();
    assert_eq!(
        screen[35..=37],
        [
            " ❯ 1. Yes",
            "   2. Yes, and don\u{2019}t ask again for: ping *",
            "   3. No",
        ]
    );

    shell.conversation.drawn();
    shell.key(Key::BackTab);
    assert_eq!(shell.screen()[39], " Esc to cancel");
    shell.key(Key::BackTab);
    assert_eq!(shell.screen()[39], " Esc to cancel · Tab to amend");
    shell.key(Key::Char('2'));
    assert!(shell.conversation.modal(), "typed in one go with the draft");
    shell.conversation.typing_paused();
    shell.key(Key::Char('2'));
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), ["ping -n 1 127.0.0.1"]);
    assert_eq!(record.rules(), ["Bash(ping *)"]);
}

/// The k-panel command in turn-keys-120x40.json can also be waiting in a batch
/// when the Turn asks. Opening the panel must preserve the pending question.
#[test]
fn turn_keys_pending_permissions_command_keeps_the_question() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, ping_turns("Done."), Policy::default(), None);
    shell.enter("Ping it.");
    shell.take_until(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.enter("/permissions");
    shell.key(Key::Char('1'));
    assert_eq!(shell.screen()[37], "  No rules match \"1\"");
    for _ in 0..3 {
        shell.key(Key::Esc);
    }
    shell.tick(Instant::now());
    assert_eq!(shell.screen()[35], " ❯ 1. Yes");
    shell.conversation.drawn();
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(record.ran().is_empty());
}

/// A call that asks while a panel the user opened during the Turn is open, here bare /login's
/// menu, waits for it: the call's row shows it asking, the menu stays and takes the keys meant
/// for it, and the prompt opens once the menu closes, taking keys once drawn.
#[test]
fn queued_login_does_not_cover_a_tool_permission_prompt() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, ping_turns("Done."), Policy::default(), None);
    shell.enter("Ping it.");
    shell.enter("/login");
    let open = |shell: &Shell, row: &str| {
        let rows = shell
            .conversation
            .panel_at(WIDTH, HEIGHT)
            .unwrap_or_default();
        rows.iter().any(|shown| shown == row)
    };
    assert!(!open(&shell, "  Select a provider:"));
    shell.wait(|shell| open(shell, " Bash command"));
    assert!(record.ran().is_empty() && record.rules().is_empty());
    shell.key(Key::Char('1'));
    shell.wait(|shell| !shell.conversation.busy());
    assert!(
        open(&shell, "  Select a provider:"),
        "{:#?}",
        shell.screen()
    );
    // One scripted Provider and public access. The third slot is empty.
    shell.key(Key::Char('3'));
    assert!(open(&shell, "  Select a provider:"));
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/login", "Login interrupted"))
    );
    assert_eq!(record.ran(), ["ping -n 1 127.0.0.1"]);
    assert!(record.rules().is_empty());
}

/// fixtures/authorization/bash-repeat-approval-120x40.json, the path case (`mkdir -p marker`):
/// the first prompt's choice 2 names the workspace, which holds the path not made yet; once the
/// first call made it, the second and third name `{ws}\marker`. Choice 2 runs the second call and
/// adds that folder to the Session's working directories: the next request carries the
/// environment update after the result, and later requests keep it, and nothing is saved. The
/// third call prompts again. While it is open the transcript is scrolled up two rows, its rows the
/// comparator's (first prompt on row 4, tool row on row 22), with the comparator's blank row above
/// the prompt and the row of the auto-mode choice Ryuzi leaves out (ADR 0025) blank under it; after
/// Esc it returns to its place, and nothing is sent.
#[test]
#[cfg(windows)]
fn choice_two_for_a_path_adds_the_folder_for_the_session() {
    let mut boot = Boot::default();
    let mkdir = |id: &str| bash_call(id, "mkdir -p marker", "Create a marker directory");
    let turns = vec![
        vec![mkdir("toolu_c08_000021")],
        text("First done."),
        vec![mkdir("toolu_c08_000022")],
        text("Second done."),
        vec![mkdir("toolu_c08_000023")],
        text("Third done."),
    ];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    let choice =
        |dir: &str| format!("   2. Yes, and always allow access to {dir} from this project");
    shell.enter("Create the marker directory.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    assert_eq!(shell.screen()[36], choice(r"D:\p\ws"));
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());

    shell.enter("Again.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    assert_eq!(shell.screen()[36], choice(r"D:\p\ws\marker"));
    shell.key(Key::Down);
    assert_eq!(shell.inverse(), [], "no cursor cell for a folder");
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(record.rules().is_empty(), "nothing is saved");

    shell.enter("Once more.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    let screen = shell.screen();
    assert_eq!(screen[4], "❯ Create the marker directory.");
    assert_eq!(screen[20], "❯ Once more.");
    assert_blinking(&screen[22], "Creating a marker directory");
    assert_eq!(screen[23], "  ⎿  $ mkdir -p marker");
    assert_eq!(screen[24..=25], ["", ""]);
    assert_eq!(screen[26], "─".repeat(WIDTH));
    assert_eq!(screen[36], choice(r"D:\p\ws\marker"));
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Create the marker directory.");
    assert_eq!(screen[22], "❯ Once more.");
    assert_eq!(
        screen[24..=26],
        [
            "  Did not run 1 call",
            "  ⎿ \u{a0}$ mkdir -p marker",
            "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?",
        ]
    );
    assert!(screen[27..=35].iter().all(String::is_empty), "{screen:#?}");
    assert_eq!(record.ran(), ["mkdir -p marker", "mkdir -p marker"]);

    let requests = record.provider.requests();
    assert_eq!(requests.len(), 5, "no request after Esc");
    let update = Message::System(
        "# Environment update\n - Additional working directories added:\n  - D:\\p\\ws\\marker"
            .into(),
    );
    assert_eq!(requests[3].messages.last(), Some(&update));
    assert!(matches!(
        requests[3].messages[requests[3].messages.len() - 2],
        Message::UserBlocks(_)
    ));
    let later = &requests[4].messages;
    let at = later.iter().position(|message| *message == update).unwrap();
    assert_eq!(
        later[at + 1..],
        [
            Message::AssistantBlocks(text("Second done.")),
            user("Once more.")
        ]
    );
}

/// fixtures/terminal/esc-during-tool-call-120x40.json: Esc while an allowed command runs ends it
/// at once: 'No result recorded for 1 call', the command and the interruption; the next prompt's
/// request carries the rejection and the interruption before it.
#[test]
fn esc_during_a_running_call_ends_it_and_records_no_result() {
    let mut boot = Boot::default();
    let command = "ping -n 30 127.0.0.1";
    let call = bash_call(
        "toolu_c05w3_000001",
        command,
        "Ping the loopback address for thirty seconds",
    );
    let launch = permission::Launch {
        allow: vec![Rule::parse("Bash(ping -n 30 127.0.0.1)").unwrap()],
        ..permission::Launch::default()
    };
    let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let turns = vec![vec![call.clone()], text("Second answer.")];
    let policy = Policy::new(&launch, &[], true);
    let (mut shell, record) = tool_shell(&mut boot, turns, policy, Some((command, release)));
    shell.enter("Ping the loopback address.");
    shell.wait(|_| !record.ran().is_empty());
    shell.wait(|shell| {
        shell.screen()[8].ends_with("Pinging the loopback address for thirty seconds")
    });
    assert_eq!(shell.screen()[9], "  ⎿  $ ping -n 30 127.0.0.1");
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(
        screen[8..=10],
        [
            "  No result recorded for 1 call",
            "  ⎿ \u{a0}$ ping -n 30 127.0.0.1",
            "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?",
        ]
    );
    assert_eq!(record.provider.requests().len(), 1);
    shell.prompt("Second prompt.");
    let screen = shell.screen();
    assert_eq!(screen[12], "❯ Second prompt.");
    assert_eq!(screen[14], "● Second answer.");
    let requests = record.provider.requests();
    assert_eq!(
        requests[1].messages[2],
        Message::UserBlocks(vec![
            Content::ToolResult(ToolResult::not_run("toolu_c05w3_000001", REJECTION)),
            Content::Text("[Request interrupted by user for tool use]\n".into()),
        ])
    );
}

/// A shell over the Session journal at `journal`, otherwise as `tool_shell`: a new Session's
/// while the file does not exist, or the reopened one's, with its transcript drawn from it. The
/// journal is attached after the login that selects the Model, as a launch selects its Model
/// before it restores a reopened Session.
fn journal_shell<'a>(
    boot: &'a mut Boot,
    turns: Vec<Vec<Content>>,
    policy: Policy,
    held: Option<(&'static str, Arc<std::sync::atomic::AtomicBool>)>,
    journal: &Path,
) -> (Shell<'a>, ToolRecord) {
    let (mut shell, record) = tool_shell(boot, turns, policy, held);
    open_in(&mut shell, journal, Renderer::Fullscreen);
    (shell, record)
}

/// Opens or reopens `journal` in `shell`, which `renderer` draws, as a launch does.
fn open_in(shell: &mut Shell, journal: &Path, renderer: Renderer) {
    shell.composer.set_renderer(renderer);
    shell
        .conversation
        .set_classic(renderer == Renderer::Classic);
    let workspace = Path::new(fixture_path!("ws"));
    let (recorder, reopened) = match journal.exists() {
        false => {
            let writer = Writer::create(journal.to_path_buf(), workspace, Entrypoint::Shell);
            (Recorder::new(Box::new(writer)), Reopened::default())
        }
        true => {
            let (writer, kept) =
                Writer::open(journal.to_path_buf(), workspace, Entrypoint::Shell).unwrap();
            let reopened = journal::reopen(kept);
            (Recorder::reopened(Box::new(writer), &reopened), reopened)
        }
    };
    shell.transcript = shell.conversation.open_journal(recorder, &reopened);
}

#[test]
fn resume_skips_only_the_record_with_a_bad_checksum() {
    use std::fs;
    let scratch = Scratch::new("resume-checksum");
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let (mut shell, _) = journal_shell(
        &mut boot,
        vec![text("Alpha reply."), text("Delta reply.")],
        allow_bash(),
        None,
        &path,
    );
    shell.prompt("Alpha topic.");
    let prefix = fs::read_to_string(&path).unwrap();
    shell.prompt("Delta topic.");
    drop(shell);

    let mut expected = kept(&path);
    let reply = Record::Message(Message::AssistantBlocks(text("Delta reply.")));
    let index = expected.iter().position(|r| *r == reply).unwrap();
    expected.remove(index);
    assert!(matches!(expected[index], Record::TurnEnded { .. }));

    // Change one byte of the appended reply, keeping valid JSON and the original CRC.
    let mut damaged = fs::read_to_string(&path).unwrap();
    let appended = damaged.strip_prefix(&prefix).unwrap();
    let at = prefix.len() + appended.find("Delta reply.").unwrap();
    damaged.replace_range(at..at + 1, "d");
    fs::write(&path, &damaged).unwrap();
    assert_eq!(kept(&path), expected);
    assert_eq!(fs::read_to_string(path).unwrap(), damaged);
}

#[test]
fn cancelling_context_and_compact_keeps_the_local_result_across_restart() {
    let scratch = Scratch::new("cancel-context");
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let (mut shell, _) = journal_shell(
        &mut boot,
        vec![text("Done."), text("Unused.")],
        allow_bash(),
        None,
        &path,
    );
    shell.enter("Hello.");
    shell.wait(|shell| !shell.conversation.busy());
    for line in ["/context all", "/compact notes"] {
        shell.enter(line);
        assert!(shell.conversation.busy(), "{line}");
        shell.key(Key::Esc);
        assert!(!shell.conversation.busy());
    }
    drop(shell);
    let saved = kept(&path);
    let reopened = journal::reopen(saved);
    assert_eq!(reopened.history.len(), 2);
    for line in ["/context all", "/compact notes"] {
        assert!(
            reopened.records.contains(&Record::Command {
                line: line.into(),
                result: vec!["Operation cancelled.".into()]
            }),
            "{line}"
        );
    }
}

/// A prompt record, with the Provider-qualified Model the shell sent it to.
fn routed(text: &str) -> Record {
    Record::Prompt {
        message: Message::User(text.into()),
        model: "anthropic::anthropic-default".into(),
    }
}

/// The records the journal at `path` keeps, read without changing it.
fn kept(path: &Path) -> Vec<Record> {
    let (_, kept) = Writer::open(
        path.to_path_buf(),
        Path::new(fixture_path!("ws")),
        Entrypoint::Shell,
    )
    .expect("the journal opens");
    kept
}

fn allow_bash() -> Policy {
    let launch = permission::Launch {
        allow: vec![Rule::parse("Bash").unwrap()],
        ..permission::Launch::default()
    };
    Policy::new(&launch, &[], true)
}

/// The rows an interrupted call, or one without a recorded result, leaves.
fn no_result_rows(command: &str) -> [String; 3] {
    [
        "  No result recorded for 1 call".to_owned(),
        format!("  ⎿ \u{a0}$ {command}"),
        "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?".to_owned(),
    ]
}

/// fixtures/terminal/exit-paths.json and sessions/interactive-forks-and-ids-120x40.json: a shell
/// whose Session kept nothing exits with no hint; once its journal keeps the Session, the exit
/// prints how to resume it with Ryuzi's command, one line per row below what the shell left.
#[test]
fn the_exit_names_how_to_resume_a_kept_session() {
    let scratch = Scratch::new("tui-exit-hint");
    let path = scratch.0.join("S1.jsonl");
    let mut boot = Boot::default();
    let (mut shell, _) = journal_shell(&mut boot, vec![text("Reply.")], allow_bash(), None, &path);
    let ending = shell.exit(WIDTH);
    assert_eq!((ending.code, ending.message.len()), (0, 0));
    shell.enter("Hello.");
    shell.wait(|shell| !shell.conversation.busy());
    let ending = shell.exit(WIDTH);
    assert_eq!(ending.code, 0);
    assert_eq!(
        ending.message,
        ["Resume this session with:", "ryuzi --resume session"]
    );
    assert!(!ending.spare_row);
}

#[test]
fn reopened_launch_accepts_the_exit_hint_and_either_order_of_model_and_session_options() {
    use crate::application::session::Reopen;
    let id = "3b9c2f4e-5619-4000-8000-123456789abc";
    let model = "anthropic::some-model";
    let flags = cli::resume_flags(&["--model".into(), model.into()]);
    let hint = resume_hint(id, &flags, None, WIDTH).remove(1);
    let resume = || Reopen::Resume(id.into());
    for (args, expected) in [
        (
            hint.split_whitespace().skip(1).collect::<Vec<_>>(),
            resume(),
        ),
        (vec!["--resume", id, "--model", model], resume()),
        (vec!["--model", model, "--continue"], Reopen::Continue),
        (vec!["--continue", "--model", model], Reopen::Continue),
    ] {
        let args = args.into_iter().map(Into::into).collect::<Vec<_>>();
        assert!(
            matches!(cli::parse(&args), Ok(cli::Invocation::Interactive {
            model: Some(selected), reopen, ..
        }) if selected == model && reopen == expected),
            "{args:?}"
        );
    }
}

/// The exit's resume command repeats the launch's options before `--resume`, however wide the
/// command gets; options with a path only while the whole command fits the screen (evidence
/// 4f6d4244-58bb-4f89-8879-73d36f3bbe7c, batch r, the comparator at 120 columns with Ryuzi's
/// command for its own).
#[test]
fn the_resume_command_repeats_the_launch_options() {
    let command = |flags: &str, columns| resume_hint("session", flags, None, columns).remove(1);
    assert_eq!(command("", 120), "ryuzi --resume session");
    assert_eq!(
        command("--permission-mode acceptEdits", 120),
        "ryuzi --permission-mode acceptEdits --resume session"
    );
    assert_eq!(
        command("--permission-mode default --allowedTools Bash", 20),
        "ryuzi --permission-mode default --allowedTools Bash --resume session"
    );
    let path = "ryuzi --plugin-dir ./pd --resume session";
    assert_eq!(command("--plugin-dir ./pd", path.len()), path);
    assert_eq!(
        command("--plugin-dir ./pd", path.len() - 1),
        "ryuzi --resume session"
    );
    assert_eq!(command("--model a.b", 20), "ryuzi --resume session");
}

/// The worktree that was the Session's own is named (fixtures/background/
/// worktree-resume-120x40.json, kept), with the short options or not at all when the command is
/// wider than the screen (chunk-w5hzhzjk.js, static reading).
#[test]
fn the_resume_command_names_the_worktree_while_it_fits() {
    let command = |columns| resume_hint("session", "--model m", Some("a b"), columns).remove(1);
    let long = r#"ryuzi --model m --worktree "a b" --resume session"#;
    let short = r#"ryuzi --model m -w "a b" -r session"#;
    assert_eq!(command(long.len()), long);
    assert_eq!(command(long.len() - 1), short);
    assert_eq!(command(short.len()), short);
    assert_eq!(command(short.len() - 1), "ryuzi --model m --resume session");
}

/// fixtures/sessions/killed-action-continue-120x40.json: the shell records the reply that asks
/// for the Action before the Action runs. Reopened from the journal a kill leaves at that moment,
/// `--continue` draws the call with 'No result recorded for 1 call' and sends nothing; the next
/// prompt sends the call's unknown outcome and 'No response requested.' before it, written once,
/// and the Action does not run again. A later reopen draws the finished Turn too and owes nothing.
#[test]
fn continue_shows_a_killed_call_and_sends_its_unknown_outcome_once() {
    let scratch = Scratch::new("tui-killed-action");
    let path = scratch.0.join("S1.jsonl");
    let command = "echo started >> counter.txt && ping -n 30 127.0.0.1";
    let call = bash_call("toolu_c06w8_000001", command, "Count and wait");
    let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let killed = {
        let mut boot = Boot::default();
        let turns = vec![vec![call.clone()], text("Done.")];
        let held = Some((command, release.clone()));
        let (mut shell, record) = journal_shell(&mut boot, turns, allow_bash(), held, &path);
        shell.enter("Count and wait.");
        shell.wait(|_| !record.ran().is_empty());
        // The journal as a kill during the Action leaves it.
        let killed = std::fs::read(&path).unwrap();
        release.store(true, std::sync::atomic::Ordering::SeqCst);
        shell.wait(|shell| !shell.conversation.busy());
        killed
    };
    std::fs::write(&path, &killed).unwrap();
    let prompt = routed("Count and wait.");
    let asked = Record::Message(Message::AssistantBlocks(vec![call.clone()]));
    assert_eq!(kept(&path), [prompt.clone(), asked.clone()]);

    let mut boot = Boot::default();
    let (mut shell, record) = journal_shell(
        &mut boot,
        vec![text("Next reply.")],
        allow_bash(),
        None,
        &path,
    );
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Count and wait.");
    assert_eq!(screen[7], "");
    assert_eq!(screen[8..=10], no_result_rows(command));
    assert!(
        record.provider.requests().is_empty(),
        "nothing before a prompt"
    );
    shell.prompt("Next prompt.");
    let screen = shell.screen();
    assert_eq!(screen[12], "❯ Next prompt.");
    assert_eq!(screen[14], "● Next reply.");
    assert!(screen[16].starts_with("✻ Worked for "), "{:?}", screen[16]);
    let completed = screen[16].clone();
    let unknown = Message::UserBlocks(vec![Content::ToolResult(ToolResult::unknown(
        "toolu_c06w8_000001",
    ))]);
    let closed = Message::AssistantBlocks(text(NO_RESPONSE));
    let history = vec![
        user("Count and wait."),
        Message::AssistantBlocks(vec![call.clone()]),
        unknown.clone(),
        closed.clone(),
    ];
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].messages,
        [history.clone(), vec![user("Next prompt.")]].concat()
    );
    assert!(record.ran().is_empty(), "the Action did not run again");
    drop(shell);
    let records = kept(&path);
    assert_eq!(
        records[..6],
        [
            prompt,
            asked,
            Record::Message(unknown),
            Record::NoResponse,
            routed("Next prompt."),
            Record::Message(Message::AssistantBlocks(text("Next reply."))),
        ]
    );
    assert!(matches!(records[6..], [Record::TurnEnded { .. }]));

    let mut boot = Boot::default();
    let (mut shell, record) = journal_shell(
        &mut boot,
        vec![text("Third reply.")],
        allow_bash(),
        None,
        &path,
    );
    let screen = shell.screen();
    assert_eq!(screen[8..=10], no_result_rows(command));
    assert_eq!(screen[12], "❯ Next prompt.");
    assert_eq!(screen[14], "● Next reply.");
    assert_eq!(screen[16], completed, "the row as it was drawn live");
    shell.prompt("Third prompt.");
    let requests = record.provider.requests();
    assert_eq!(
        requests[0].messages,
        [
            history,
            vec![
                user("Next prompt."),
                Message::AssistantBlocks(text("Next reply.")),
                user("Third prompt."),
            ],
        ]
        .concat(),
        "no new synthetic record"
    );
}

/// Both ways of stopping a call use the separate, LF-free marker from
/// fixtures/sessions/esc-interrupt-resume-120x40.json. Only live history carries the LF.
fn check_reopened_interruption(
    records: Vec<Record>,
    request: &[Message],
    prompt: &str,
    call: Content,
    id: &str,
) {
    let rejected = Content::ToolResult(ToolResult::not_run(id, REJECTION));
    let marker = Content::Text("[Request interrupted by user for tool use]".into());
    let assistant = Message::AssistantBlocks(vec![call]);
    let expected = vec![
        routed(prompt),
        Record::Message(assistant.clone()),
        Record::Message(Message::UserBlocks(vec![rejected.clone()])),
        Record::Message(Message::UserBlocks(vec![marker.clone()])),
    ];
    let history = vec![
        user(prompt),
        assistant,
        Message::UserBlocks(vec![rejected, marker]),
        Message::AssistantBlocks(text(NO_RESPONSE)),
        user("After continue."),
    ];
    assert_eq!((records, request), (expected, history.as_slice()));
}

#[test]
fn a_reopened_esc_at_a_permission_question_sends_the_saved_marker() {
    let scratch = Scratch::new("tui-esc-question");
    let path = scratch.0.join("S1.jsonl");
    let call = bash_call("ask", "mkdir marker", "Create a marker directory");
    {
        let mut boot = Boot::default();
        let turns = vec![vec![call.clone()]];
        let (mut shell, record) = journal_shell(&mut boot, turns, Policy::default(), None, &path);
        shell.enter("Create it.");
        shell.wait(|s| s.conversation.modal());
        shell.key(Key::Esc);
        shell.wait(|s| !s.conversation.busy());
        assert!(record.ran().is_empty());
    }
    let records = kept(&path);
    let mut boot = Boot::default();
    let (mut shell, record) = journal_shell(
        &mut boot,
        vec![text("Later reply.")],
        Policy::default(),
        None,
        &path,
    );
    shell.prompt("After continue.");
    check_reopened_interruption(
        records,
        &record.provider.requests()[0].messages,
        "Create it.",
        call,
        "ask",
    );
}

/// fixtures/sessions/esc-interrupt-resume-120x40.json, its tool-call half: Esc during an allowed
/// command records the rejection and the interruption and no completion. `--continue` draws the
/// call as it was shown live and sends nothing; the first reopened prompt sends the rejection
/// and the interruption in one message, then one 'No response requested.', stored once; a later
/// `--resume` draws the finished Turn too and sends no new synthetic record.
#[test]
fn a_reopened_esc_interrupted_call_is_shown_as_live_and_closed_once() {
    let scratch = Scratch::new("tui-esc-reopen");
    let path = scratch.0.join("S1.jsonl");
    let command = "ping -n 30 127.0.0.1";
    let call = bash_call(
        "toolu_c06w8_000002",
        command,
        "Ping the loopback address for thirty seconds",
    );
    {
        let mut boot = Boot::default();
        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let held = Some((command, release));
        let turns = vec![vec![call.clone()]];
        let (mut shell, record) = journal_shell(&mut boot, turns, allow_bash(), held, &path);
        shell.enter("Ping the loopback address.");
        shell.wait(|_| !record.ran().is_empty());
        // Check the running title and target before interrupting the call.
        shell.wait(|shell| {
            shell.screen()[8].ends_with("Pinging the loopback address for thirty seconds")
        });
        assert_eq!(shell.screen()[9], format!("  ⎿  $ {command}"));
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
        assert_eq!(shell.screen()[8..=10], no_result_rows(command));
    }
    let records = kept(&path);

    let mut boot = Boot::default();
    let (mut shell, record) = journal_shell(
        &mut boot,
        vec![text("Later reply.")],
        allow_bash(),
        None,
        &path,
    );
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Ping the loopback address.");
    assert_eq!(screen[8..=10], no_result_rows(command));
    assert!(record.provider.requests().is_empty());
    shell.prompt("After continue.");
    let screen = shell.screen();
    assert_eq!(screen[12], "❯ After continue.");
    assert_eq!(screen[14], "● Later reply.");
    assert!(screen[16].starts_with("✻ Worked for "), "{:?}", screen[16]);
    let completed = screen[16].clone();
    let history = record.provider.requests()[0].messages.clone();
    check_reopened_interruption(
        records,
        &history,
        "Ping the loopback address.",
        call,
        "toolu_c06w8_000002",
    );
    drop(shell);

    let mut boot = Boot::default();
    let (mut shell, record) = journal_shell(
        &mut boot,
        vec![text("Later reply.")],
        allow_bash(),
        None,
        &path,
    );
    let screen = shell.screen();
    assert_eq!(screen[8..=10], no_result_rows(command));
    assert_eq!(screen[12], "❯ After continue.");
    assert_eq!(screen[14], "● Later reply.");
    assert_eq!(screen[16], completed, "the row as it was drawn live");
    shell.prompt("After resume.");
    let screen = shell.screen();
    assert_eq!(screen[18], "❯ After resume.");
    assert_eq!(screen[20], "● Later reply.");
    assert_eq!(
        record.provider.requests()[0].messages,
        [
            history,
            vec![
                Message::AssistantBlocks(text("Later reply.")),
                user("After resume.")
            ]
        ]
        .concat()
    );
}

#[test]
fn reopening_after_a_prompt_submitted_once_interrupted_bash_stopped() {
    let scratch = Scratch::new("tui-esc-then-prompt");
    let path = scratch.0.join("S1.jsonl");
    let command = "echo held";
    let call = bash_call("held", command, "Print held");
    let live = {
        let mut boot = Boot::default();
        let (mut shell, record) = journal_shell(
            &mut boot,
            vec![vec![call.clone()], text("Done.")],
            allow_bash(),
            Some((command, Arc::default())),
            &path,
        );
        shell.enter("A");
        shell.wait(|_| !record.ran().is_empty());
        shell.tick(Instant::now());
        shell.key(Key::Esc);
        // B arrives after the Turn stops, with nothing queued at Escape.
        shell.wait(|s| !s.conversation.busy());
        shell.prompt("B");
        let screen = shell.screen();
        assert_eq!(screen[8..=10], no_result_rows(command));
        assert_eq!(screen[12], "❯ B");
        assert_eq!(screen[14], "● Done.");
        screen
    };

    let mut boot = Boot::default();
    let (mut shell, record) = journal_shell(&mut boot, vec![text("OK")], allow_bash(), None, &path);
    let reopened = shell.screen();
    shell.prompt("C");
    assert_eq!(
        record.provider.requests()[0].messages,
        [
            user("A"),
            Message::AssistantBlocks(vec![call]),
            Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::not_run("held", REJECTION)),
                Content::Text("[Request interrupted by user for tool use]".into()),
            ]),
            user("B"),
            Message::AssistantBlocks(text("Done.")),
            user("C"),
        ]
    );
    assert_eq!(reopened[6..=16], live[6..=16]);
}

/// A Session whose Turns finished is reopened as drawn live: the prompt, the call that ran
/// collapsed to its row, the reply and the completion row; it owes nothing, and the next prompt
/// sends the history as it was kept.
#[test]
fn resume_by_id_shows_the_finished_turns_and_owes_nothing() {
    let scratch = Scratch::new("tui-finished-reopen");
    let path = scratch.0.join("S1.jsonl");
    let call = bash_call("toolu_p13_000001", "echo marker", "Print a marker");
    let live = {
        let mut boot = Boot::default();
        let turns = vec![vec![call.clone()], text("Printed.")];
        let (mut shell, _) = journal_shell(&mut boot, turns, allow_bash(), None, &path);
        shell.prompt("Print a marker.");
        shell.screen()
    };
    assert_eq!(live[8], "  Ran 1 shell command");
    let mut boot = Boot::default();
    let (mut shell, record) =
        journal_shell(&mut boot, vec![text("Again.")], allow_bash(), None, &path);
    let screen = shell.screen();
    assert_eq!(screen[6..=10], live[6..=10]);
    assert!(screen[12].starts_with("✻ Worked for "), "{:?}", screen[12]);
    shell.prompt("Once more.");
    let sent = &record.provider.requests()[0].messages;
    assert_eq!(sent[0], user("Print a marker."));
    assert_eq!(sent[1], Message::AssistantBlocks(vec![call]));
    assert!(matches!(&sent[2], Message::UserBlocks(results) if results.len() == 1));
    assert_eq!(
        sent[3..],
        [
            Message::AssistantBlocks(text("Printed.")),
            user("Once more.")
        ]
    );
}

/// fixtures/terminal/thinking-and-tool-blocks-120x40.json, the tool prompt: an allowed command
/// shows its description in the -ing form while it runs, with the command under it; the group
/// collapses to 'Ran 1 shell command' when the follow-up's block stops.
#[test]
fn a_running_call_shows_its_description_and_collapses_after_the_follow_up() {
    let mut boot = Boot::default();
    let command = "echo c05w3-marker";
    let launch = permission::Launch {
        allow: vec![Rule::parse("Bash(echo c05w3-marker)").unwrap()],
        ..permission::Launch::default()
    };
    let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let turns = vec![
        vec![bash_call("toolu_c05w3_000002", command, "Print a marker")],
        text("Done."),
    ];
    let policy = Policy::new(&launch, &[], true);
    let held = Some((command, release.clone()));
    let (mut shell, record) = tool_shell(&mut boot, turns, policy, held);
    shell.enter("Run the marker command.");
    shell.wait(|_| !record.ran().is_empty());
    shell.wait(|shell| shell.screen()[8].ends_with("Printing a marker"));
    assert_blinking(&shell.screen()[8], "Printing a marker");
    assert_eq!(shell.screen()[9], "  ⎿  $ echo c05w3-marker");
    release.store(true, std::sync::atomic::Ordering::SeqCst);
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Run the marker command.");
    assert_eq!(screen[8..=10], ["  Ran 1 shell command", "", "● Done."]);
    assert!(screen[12].starts_with("✻ Worked for "), "{:?}", screen[12]);
}

/// fixtures/authorization/bash-failures-120x40.json, step 1: with `--allowedTools Bash` the call
/// runs without a prompt, and once the reply after it ends it collapses to 'Ran 1 shell command ·
/// 1 failed', counting the error result and showing neither output stream.
#[test]
fn a_failed_shell_command_is_counted_in_its_collapsed_row() {
    let mut boot = Boot::default();
    let command = "echo c08-out; echo c08-err >&2; exit 3";
    let launch = permission::Launch {
        allow: vec![Rule::parse("Bash").unwrap()],
        ..permission::Launch::default()
    };
    let turns = vec![
        vec![bash_call("toolu_c08_081501", command, "Fail on purpose")],
        text("Step 1 done."),
    ];
    let policy = Policy::new(&launch, &[], true);
    let (mut shell, record) = tool_shell(&mut boot, turns, policy, None);
    shell.enter("Run the failing command.");
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.ran(), [command]);
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Run the failing command.");
    assert_eq!(
        screen[8..=10],
        ["  Ran 1 shell command · 1 failed", "", "● Step 1 done."]
    );
}

/// fixtures/authorization/bash-process-control-120x40.json, the checks prompt: four replies that
/// are each one call. The comparator folds them into 'Read 1 file, ran 3 shell commands · 1
/// failed'. The three calls that ran fold into one row, `head … | tr …` counted as a read
/// (fixtures/terminal/grouped-bash-120x40.json); the blocked sleep, which runs nothing, still
/// leaves its 'Did not run 1 call' rows instead of joining the group as a failed shell command
/// (not built: narrowed.foldedSummaryRow in the F08 register).
#[test]
fn calls_in_replies_of_their_own_fold_into_one_row() {
    let mut boot = Boot::default();
    let launch = permission::Launch {
        allow: vec![Rule::parse("Bash").unwrap()],
        ..permission::Launch::default()
    };
    let head = "head -c 30001 /dev/zero | tr '\\0' x";
    let turns = vec![
        vec![bash_call(
            "toolu_c08_090552",
            "echo c08-max",
            "Print a marker",
        )],
        vec![bash_call(
            "toolu_c08_090553",
            "echo c08-err-only >&2",
            "Print to stderr",
        )],
        vec![bash_call("toolu_c08_090554", head, "Print many x")],
        vec![bash_call("toolu_c08_090555", "sleep 25", "Wait")],
        text("Checks done."),
    ];
    let policy = Policy::new(&launch, &[], true);
    let (mut shell, record) = tool_shell(&mut boot, turns, policy, None);
    shell.enter("Run the checks.");
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(
        record.ran(),
        ["echo c08-max", "echo c08-err-only >&2", head]
    );
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Run the checks.");
    assert_eq!(
        screen[8..=12],
        [
            "  Read 1 file, ran 2 shell commands",
            "",
            "  Did not run 1 call",
            "  ⎿ \u{a0}$ sleep 25",
            "",
        ]
    );
    assert_eq!(screen[13], "● Checks done.");
}

/// fixtures/terminal/grouped-bash-120x40.json, singles and mixed m1 to m3: a Bash call that ran
/// collapses to what its command does, a read piped to a search counts as a search, a read
/// followed by an unrelated command as a shell command, and a failed read as a read that failed;
/// the detailed transcript keeps the command and its result.
#[test]
fn a_bash_call_is_counted_by_what_its_command_does() {
    let launch = permission::Launch {
        allow: vec![Rule::parse("Bash").unwrap()],
        ..permission::Launch::default()
    };
    for (command, row) in [
        ("cat sample.txt", "  Read 1 file"),
        ("grep needle sample.txt", "  Searched for 1 pattern"),
        ("ls", "  Listed 1 directory"),
        ("printf hello", "  Ran 1 shell command"),
        ("cat sample.txt | grep needle", "  Searched for 1 pattern"),
        ("cat sample.txt && mkdir made", "  Ran 1 shell command"),
        ("cat missing.txt", "  Read 1 file · 1 failed"),
    ] {
        let mut boot = Boot::default();
        let turns = vec![
            vec![bash_call("toolu_f0276_s1", command, "Show it")],
            text("Done."),
        ];
        let policy = Policy::new(&launch, &[], true);
        let (mut shell, record) = tool_shell(&mut boot, turns, policy, None);
        shell.prompt("Step one.");
        assert_eq!(record.ran(), [command]);
        assert_eq!(shell.screen()[8..=10], [row, "", "● Done."], "{command}");
    }
}

/// fixtures/terminal/grouped-bash-120x40.json, mixed m4 and boundaries g1 and g2: calls that ran
/// one after another, each in a reply of its own, fold into one row, a native Read naming the
/// file the reads count; the detailed transcript shows each call with its result.
#[test]
fn consecutive_bash_and_native_calls_fold_into_one_row() {
    let launch = permission::Launch {
        allow: vec![Rule::parse("Bash").unwrap()],
        ..permission::Launch::default()
    };
    let sample = fixture_path!("ws", "sample.txt");
    let cases = [
        (
            vec![
                vec![bash_call("m4", "cat sample.txt", "Show the sample")],
                vec![read_call("m5", sample)],
                vec![search_call("m6", "Grep", "needle", None)],
                vec![bash_call("m7", "grep needle sample.txt", "Find the needle")],
                vec![bash_call("m8", "ls", "List the folder")],
            ],
            "  Searched for 2 patterns, read 1 file, listed 1 directory",
        ),
        (
            vec![
                vec![bash_call("b1", "cat sample.txt", "Show the sample")],
                vec![bash_call("b2", "printf hello", "Print a word")],
                vec![bash_call("b3", "head -1 sample.txt", "Show the first line")],
            ],
            "  Read 2 files, ran 1 shell command",
        ),
        (
            vec![
                vec![bash_call("b4", "cat missing.txt", "Show a missing file")],
                vec![read_call("b5", sample)],
                vec![bash_call("b6", "grep needle sample.txt", "Find the needle")],
            ],
            "  Searched for 1 pattern, read 1 file · 1 failed",
        ),
    ];
    for (calls, row) in cases {
        let mut boot = Boot::default();
        let mut turns = calls;
        turns.push(text("Done."));
        let policy = Policy::new(&launch, &[], true);
        let (mut shell, _) = tool_shell_in(
            &mut boot,
            turns,
            policy,
            None,
            Places {
                working: vec![PathBuf::from(fixture_path!("ws"))],
                home: None,
            },
            vec![(sample.into(), b"alpha\nneedle one\nbeta\n".to_vec())],
        );
        shell.prompt("Mix four.");
        assert_eq!(shell.screen()[8..=10], [row, "", "● Done."]);
    }
}

/// fixtures/terminal/grouped-bash-120x40.json, p2-active and g2-active: while a group's last call
/// runs, the calls folded before it are not drawn, and a Bash search names no command of its own:
/// alone it has no row under its title, after a Read it shows the Read's file.
#[test]
fn an_active_group_is_drawn_as_its_running_call() {
    let launch = permission::Launch {
        allow: vec![Rule::parse("Bash").unwrap()],
        ..permission::Launch::default()
    };
    let sample = fixture_path!("ws", "sample.txt");
    let search = "grep needle sample.txt";
    for (calls, hint) in [
        (vec![], ""),
        (
            vec![
                vec![bash_call("b4", "cat missing.txt", "Show a missing file")],
                vec![read_call("b5", sample)],
            ],
            "  ⎿  sample.txt",
        ),
    ] {
        let mut boot = Boot::default();
        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut turns = calls;
        turns.push(vec![bash_call("b6", search, "Find the needle")]);
        turns.push(text("Done."));
        let (mut shell, _) = tool_shell_in(
            &mut boot,
            turns,
            Policy::new(&launch, &[], true),
            Some((search, release.clone())),
            Places {
                working: vec![PathBuf::from(fixture_path!("ws"))],
                home: None,
            },
            vec![(sample.into(), b"alpha\nneedle one\nbeta\n".to_vec())],
        );
        shell.enter("Group two.");
        shell.wait(|shell| shell.screen()[8].ends_with("Finding the needle"));
        let screen = shell.screen();
        assert_eq!(screen[6], "❯ Group two.");
        assert_blinking(&screen[8], "Finding the needle");
        assert_eq!(screen[9], hint);
        release.store(true, std::sync::atomic::Ordering::SeqCst);
        shell.wait(|shell| !shell.conversation.busy());
        assert_eq!(shell.screen()[10], "● Done.");
    }
}

fn background_calls(count: usize) -> Vec<Content> {
    (1..=count)
        .map(|i| {
            let mut call = bash_call(&format!("task{i}"), "echo ready", "Echo");
            if let Content::ToolUse(tool) = &mut call {
                tool.input.insert("run_in_background".into(), true.into());
            }
            call
        })
        .collect()
}

#[test]
fn ctrl_b_footer_counts_shells() {
    let mut boot = Boot::default();
    let turns = vec![
        background_calls(3),
        text("Started."),
        text("One done."),
        text("Two done."),
    ];
    let (mut shell, record) = tool_shell(&mut boot, turns, allow_bash(), None);
    shell.prompt("Start three.");
    for count in [3, 2, 1] {
        let noun = if count == 1 { "shell" } else { "shells" };
        // background/two-shells-120x40.json, without the timed agents hint.
        assert_eq!(
            shell.screen()[39],
            format!("  ⏸ manual mode on · {count} {noun} · ↓ to manage")
        );
        if count > 1 {
            let task = format!("{TASK}{count}");
            record.end_task(&task, 0);
            shell.tick(Instant::now());
            assert!(shell.conversation.busy(), "no completion for {task}");
            shell.wait(|s| !s.conversation.busy());
            let requests = record.provider.requests();
            let Some(Message::User(prompt)) = requests.last().unwrap().messages.last() else {
                panic!("expected a task notification");
            };
            assert!(prompt.contains(&format!(
                "<task-id>{task}</task-id>\n<tool-use-id>task{count}</tool-use-id>"
            )));
        }
    }
}

#[cfg(windows)]
pub(super) fn foreground_shell<'a>(boot: &'a mut Boot, cwd: &Path) -> (Shell<'a>, PathBuf) {
    std::fs::write(
        cwd.join("wait.sh"),
        "echo ready; until test -f release; do sleep .1; done; echo done > finished",
    )
    .unwrap();
    let call = bash_call("move", ". wait.sh", "Wait");
    let (mut shell, folder) = local_shell(boot, cwd, vec![call], None);
    shell.enter("Run it.");
    shell.take_until(|s| s.screen().iter().any(|row| row.contains("ctrl+b")));
    (shell, folder)
}

fn background_shell<'a>(boot: &'a mut Boot, cwd: &Path, runs: usize) -> (Shell<'a>, PathBuf) {
    let calls = (0..runs)
        .map(|i| {
            let mut call = bash_call(&format!("task-{i}"), "echo finished", "Echo");
            if let Content::ToolUse(tool) = &mut call {
                tool.input.insert("run_in_background".into(), true.into());
            }
            call
        })
        .collect();
    local_shell(boot, cwd, calls, None)
}

#[cfg(windows)]
pub(super) fn held_shell<'a>(
    boot: &'a mut Boot,
    cwd: &Path,
    exited: bool,
) -> (Shell<'a>, PathBuf, Sender<()>) {
    let (ready, held) = std::sync::mpsc::channel();
    let (release, resume) = std::sync::mpsc::channel();
    let hold = Box::new(move |child: &mut std::process::Child| {
        if exited {
            assert!(child.wait().unwrap().success());
        }
        ready.send(()).unwrap();
        resume.recv_timeout(Duration::from_secs(10)).unwrap();
    });
    let command = if exited {
        "echo ready"
    } else {
        "echo ready; until test -f release; do sleep .1; done; echo done > finished"
    };
    let call = bash_call("move", command, "Wait");
    // For the exit case, wait for the child before the first poll. Its output
    // might otherwise arrive only in the final drain, after polling has ended.
    let prefix = if exited { 0 } else { 1 };
    let (mut shell, folder) = local_shell(boot, cwd, vec![call], Some((prefix, hold)));
    shell.enter("Run it.");
    held.recv_timeout(Duration::from_secs(10)).unwrap();
    shell.take_until(|s| s.screen().iter().any(|row| row.contains("ctrl+b")));
    (shell, folder, release)
}

fn local_shell<'a>(
    boot: &'a mut Boot,
    cwd: &Path,
    calls: Vec<Content>,
    after_output: Option<(usize, tools::AfterOutput)>,
) -> (Shell<'a>, PathBuf) {
    let turns = calls
        .into_iter()
        .flat_map(|call| [vec![call], text("Started."), text("Notified.")])
        .collect();
    let (conversation, _) = talk(chat(&[anthropic().turns(turns).shared()]));
    let (mut local, folder) = tools::Local::for_task_test(cwd);
    local.after_output = after_output;
    let effects: Box<dyn Effects + Send> = Box::new(local);
    let places = Places {
        working: vec![cwd.to_owned()],
        home: None,
    };
    let actions = Actions::new(allow_bash(), places, effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let conversation = conversation.with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    let mut shell = shell(boot, conversation);
    shell.login_recording("anthropic");
    shell.workspace = cwd.to_owned();
    shell.session_data = Some(cwd.to_owned());
    (shell, folder)
}

fn finished_background_tasks<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
    runs: usize,
) -> (Shell<'a>, PathBuf, String) {
    let (mut shell, folder) = background_shell(boot, &scratch.0, runs);
    assert!(shell.clear("/clear".into()));
    let target = shell.session.clone();
    assert!(shell.clear("/clear".into()));
    let old = shell.session.clone();
    for _ in 0..runs {
        shell.prompt("Run it.");
        shell.wait(|s| s.can_resume());
    }
    (shell, folder.join(old), target)
}

fn finished_background_task<'a>(
    boot: &'a mut Boot,
    scratch: &Scratch,
) -> (Shell<'a>, PathBuf, String) {
    finished_background_tasks(boot, scratch, 1)
}

fn leave_background_session(shell: &mut Shell<'_>, target: &str) {
    assert!(shell.can_resume());
    shell.enter("/rewind");
    shell.key(Key::Home);
    assert!(resume_previous(shell, ""));
    assert_eq!(shell.session, target);
}

#[test]
fn resume_removes_the_empty_session_folder() {
    let scratch = Scratch::new("resume-empty");
    let mut boot = Boot::default();
    let (mut shell, old, target) = finished_background_task(&mut boot, &scratch);
    assert!(old.is_dir() && tools::listed(&old));
    leave_background_session(&mut shell, &target);
    assert!(!old.exists());
}

#[test]
fn resume_releases_background_output() {
    use std::fs;
    let scratch = Scratch::new("resume-output");
    let mut boot = Boot::default();
    let (mut shell, old, target) = finished_background_task(&mut boot, &scratch);
    let tasks = old.join("tasks");
    let output = fs::read_dir(&tasks)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert!(old.is_dir() && tools::listed(&old));
    let peer = old.join("peer.output");
    fs::write(&peer, "second writer").unwrap();
    leave_background_session(&mut shell, &target);
    assert!(!output.exists());
    assert!(!tasks.exists());
    assert!(!tools::listed(&old));
    assert!(old.is_dir());
    assert_eq!(fs::read_to_string(&peer).unwrap(), "second writer");
    drop(shell);
    assert!(old.is_dir());
    assert_eq!(fs::read_to_string(peer).unwrap(), "second writer");
}

#[test]
fn resume_preserves_peer_background_output() {
    use std::fs;
    let scratch = Scratch::new("resume-peer");
    let mut boot = Boot::default();
    let (mut shell, old, target) = finished_background_task(&mut boot, &scratch);
    let tasks = old.join("tasks");
    let output = fs::read_dir(&tasks)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let peer = tasks.join("peer.output");
    fs::write(&peer, "second writer").unwrap();
    leave_background_session(&mut shell, &target);
    assert!(!output.exists());
    assert!(tasks.is_dir() && old.is_dir());
    assert_eq!(fs::read_to_string(&peer).unwrap(), "second writer");
    drop(shell);
    assert!(tasks.is_dir() && old.is_dir());
    assert_eq!(fs::read_to_string(peer).unwrap(), "second writer");
}

#[cfg(windows)]
#[test]
fn exit_retries_background_output_held_at_resume() {
    use std::fs;
    use std::os::windows::fs::OpenOptionsExt;
    let scratch = Scratch::new("resume-retry");
    let mut boot = Boot::default();
    let (mut shell, old, target) = finished_background_tasks(&mut boot, &scratch, 2);
    let mut outputs: Vec<_> = fs::read_dir(old.join("tasks"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    outputs.sort();
    let [output, free] = outputs.as_slice() else {
        panic!("expected two background outputs: {outputs:?}");
    };
    let held = fs::File::options()
        .read(true)
        .share_mode(0)
        .open(output)
        .unwrap();
    leave_background_session(&mut shell, &target);
    assert!(!free.exists());
    assert!(output.exists());
    let registered = tools::listed(&old);
    drop(held);
    drop(shell);
    assert!(!output.exists());
    assert!(!old.exists());
    assert!(registered && !tools::listed(&old));
}

#[test]
fn slash_resume_waits_for_background_work_and_delivery() {
    let scratch = Scratch::new("resume-background");
    let mut boot = Boot::default();
    let mut call = bash_call("task", "sleep 20", "Wait");
    if let Content::ToolUse(tool) = &mut call {
        tool.input.insert("run_in_background".into(), true.into());
    }
    let turns = vec![vec![call], text("Started."), text("Notified.")];
    let (mut shell, record) = journal_shell(
        &mut boot,
        turns,
        allow_bash(),
        None,
        &scratch.0.join("original.jsonl"),
    );
    shell.prompt("Start it.");
    assert_eq!(record.ran(), ["sleep 20"]);
    assert_resume_refused(&mut shell);
    record.end_task(TASK, 0);
    assert_resume_refused(&mut shell);
    shell.tick(Instant::now());
    assert!(shell.conversation.busy());
    assert_resume_refused(&mut shell);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(record.provider.requests().len(), 3);
    assert!(matches!(
        shell.enter("/resume").last(),
        Some(Effect::Resume(_))
    ));
}

/// fixtures/authorization/bash-failures-120x40.json and bash-process-control-120x40.json, the
/// wait for a background command's end: with no key, the end draws '● Background command
/// "{description}" completed (exit code 0)' and sends the task notification as the next prompt,
/// whose reply and completion row follow. A reopened Session shows the row in the prompt's place.
#[test]
fn a_background_commands_end_starts_a_turn_of_its_own() {
    let scratch = Scratch::new("tui-notification-turn");
    let path = scratch.0.join("S1.jsonl");
    let input = serde_json::json!({
        "command": "sleep 20; echo c08-bg-done",
        "description": "Wait in the background",
        "run_in_background": true,
    });
    let serde_json::Value::Object(input) = input else {
        unreachable!()
    };
    let call = Content::ToolUse(ToolUse {
        id: "toolu_c08_081504".into(),
        name: "Bash".into(),
        input,
    });
    let row = "● Background command \"Wait in the background\" completed (exit code 0)";
    let live = {
        let mut boot = Boot::default();
        let turns = vec![vec![call], text("Step 5 done."), text("Notified.")];
        let (mut shell, record) = journal_shell(&mut boot, turns, allow_bash(), None, &path);
        shell.prompt("Run the background command.");
        assert_eq!(record.ran(), ["sleep 20; echo c08-bg-done"]);
        let screen = shell.screen();
        assert_eq!(screen[6], "❯ Run the background command.");
        assert_eq!(
            screen[8..=10],
            ["  Ran 1 shell command", "", "● Step 5 done."]
        );
        assert!(screen[12].starts_with("✻ Worked for "), "{:?}", screen[12]);
        assert!(shell.conversation.deadline(Instant::now()).is_some());
        assert_eq!(record.provider.requests().len(), 2);
        record.end_task(TASK, 0);
        shell.take_until(|shell| shell.conversation.busy());
        shell.wait(|shell| !shell.conversation.busy());
        let screen = shell.screen();
        assert_eq!(screen[14], row);
        assert_eq!(screen[16], "● Notified.");
        assert!(screen[18].starts_with("✻ Worked for "), "{:?}", screen[18]);
        assert_eq!(shell.conversation.deadline(Instant::now()), None);
        let requests = record.provider.requests();
        assert_eq!(requests.len(), 3);
        let Some(Message::User(prompt)) = requests[2].messages.last() else {
            panic!("{:?}", requests[2].messages.last());
        };
        assert!(prompt.starts_with("<system-reminder>\n"));
        assert!(prompt.contains(&format!(
            "<task-id>{TASK}</task-id>\n<tool-use-id>toolu_c08_081504</tool-use-id>\n\
             <output-file>{TASK_FILE}</output-file>\n<status>completed</status>\n<summary>\
             Background command \"Wait in the background\" completed (exit code 0)</summary>"
        )));
        screen
    };
    let mut boot = Boot::default();
    let (shell, _) = journal_shell(&mut boot, Vec::new(), allow_bash(), None, &path);
    let screen = shell.screen();
    assert_eq!(screen[6..=10], live[6..=10]);
    assert_eq!(screen[14..=16], live[14..=16]);
}

#[test]
fn a_description_is_shown_in_its_ing_form() {
    use super::conversation::gerund;
    for (description, shown) in [
        ("Create a marker directory", "Creating a marker directory"),
        ("Print a marker", "Printing a marker"),
        (
            "Ping the loopback address once",
            "Pinging the loopback address once",
        ),
        ("Run the tests", "Running the tests"),
        ("Stop", "Stopping"),
        ("Edit the file", "Editing the file"),
        ("List files", "Listing files"),
        ("Tie the knot", "Tying the knot"),
        ("See it", "Seeing it"),
    ] {
        assert_eq!(gerund(description), shown);
    }
}

fn search_call(id: &str, tool: &str, pattern: &str, path: Option<&str>) -> Content {
    let mut input = serde_json::json!({"pattern": pattern});
    if let Some(path) = path {
        input["path"] = path.into();
    }
    tool_call(id, tool, input)
}

#[test]
fn grep_glob_count_both_blocks_in_one_reply() {
    let mut boot = Boot::default();
    let calls = vec![
        search_call("g", "Grep", "needle", None),
        search_call("f", "Glob", "**/*.txt", None),
    ];
    let turns = vec![calls, text("Done.")];
    let (mut shell, _) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.prompt("Search inside.");
    assert_eq!(
        shell.screen()[8..=10],
        ["  Searched for 2 patterns", "", "● Done."]
    );
}

#[test]
fn grep_glob_failure_keeps_the_first_blocks_pattern() {
    let mut boot = Boot::default();
    let calls = vec![
        search_call("g", "Grep", "needle", Some("missing")),
        search_call("f", "Glob", "**/*.txt", None),
    ];
    let turns = vec![calls, text("Done.")];
    let (mut shell, _) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.prompt("Search inside.");
    assert_eq!(
        shell.screen()[8..=13],
        [
            "  Did not run 1 call",
            "  ⎿ \u{a0}\"needle\"",
            "",
            "  Searched for 1 pattern",
            "",
            "● Done."
        ]
    );
}

#[test]
#[cfg(windows)]
fn grep_glob_amended_no_then_escape_keeps_both_refusals() {
    let mut boot = Boot::default();
    let turns = vec![
        vec![search_call("g", "Grep", "needle", Some(r"D:\p\outside"))],
        vec![search_call("f", "Glob", "*.txt", Some(r"D:\p\outside"))],
    ];
    let (mut shell, _) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Search outside.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Up);
    shell.key(Key::Tab);
    type_text(&mut shell, "Find files instead.");
    shell.key(Key::Enter);
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    assert_blinking(&shell.screen()[8], "Finding *.txt");
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(
        shell.screen()[8..=11],
        [
            "  Did not run 2 calls",
            "  ⎿ \u{a0}\"needle\"",
            "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?",
            "  ⎿ \u{a0}1 action not run · rejected",
        ]
    );
}

/// fixtures/authorization/grep-glob-default-mode-120x40.json, inside and escape.
#[test]
#[cfg(windows)]
fn grep_glob_reopen_restores_searches_and_interruptions() {
    let scratch = Scratch::new("search-rows");
    let path = scratch.0.join("session.jsonl");
    let mut boot = Boot::default();
    let turns = vec![
        vec![search_call("g", "Grep", "needle", None)],
        vec![search_call("f", "Glob", "**/*.txt", None)],
        text("INSIDE-DONE"),
        vec![search_call("e", "Grep", "needle", Some(r"D:\p\outside"))],
        text("AFTER-DONE"),
    ];
    let (mut shell, _) = journal_shell(&mut boot, turns, Policy::default(), None, &path);
    shell.prompt("Search inside.");
    shell.enter("Run outside grep.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    shell.prompt("Say after.");
    let live = shell.screen();
    assert_eq!(live[8], "  Searched for 2 patterns");
    assert_eq!(live[16], "  Searched for 1 pattern");
    assert_eq!(
        live[17],
        "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?"
    );
    drop(shell);
    let (shell, _) = journal_shell(&mut boot, Vec::new(), Policy::default(), None, &path);
    assert_eq!(shell.screen()[6..=21], live[6..=21]);
}

#[test]
#[cfg(windows)]
fn grep_glob_activity_caps_only_the_title_at_fifty_cells() {
    for (tool, pattern, title) in [
        (
            "Grep",
            "a".repeat(60),
            format!("Searching for {}…", "a".repeat(49)),
        ),
        (
            "Glob",
            "界".repeat(26),
            format!("Finding {}…", "界".repeat(24)),
        ),
        (
            "Grep",
            "x".repeat(50),
            format!("Searching for {}", "x".repeat(50)),
        ),
        ("Grep", String::new(), "Searching".into()),
        ("Glob", String::new(), "Finding files".into()),
    ] {
        let mut boot = Boot::default();
        let call = search_call("s", tool, &pattern, Some(r"D:\p\outside"));
        let (mut shell, _) = tool_shell(&mut boot, vec![vec![call]], Policy::default(), None);
        shell.enter("Search outside.");
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
        let panel = shell.conversation.panel(WIDTH).unwrap();
        let question = format!("Search(pattern: \"{pattern}\"");
        assert!(panel.iter().any(|row| row.contains(&question)));
        // The test backend's screen string includes a spacer after each wide cell.
        let rows = shell
            .conversation
            .group(Instant::now(), WIDTH, shell.transcript.last())
            .unwrap();
        assert_blinking(&rows[0], &title);
        if pattern.is_ascii() {
            assert_blinking(&shell.screen()[8], &title);
        }
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
    }
}

/// A Read call of `path`.
fn read_call(id: &str, path: &str) -> Content {
    let serde_json::Value::Object(input) = serde_json::json!({"file_path": path}) else {
        unreachable!()
    };
    Content::ToolUse(ToolUse {
        id: id.into(),
        name: "Read".into(),
        input,
    })
}

/// The places of the Read prompt tests: the workspace D:\p\ws in the home directory D:\p, as the
/// fixtures' run root holds their workspace.
fn read_places() -> Places {
    Places {
        working: vec![PathBuf::from(fixture_path!("ws"))],
        home: Some(PathBuf::from(fixture_path!())),
    }
}

/// The outside notes of fixtures/authorization/read-outside-prompt-120x40.json.
const OUTSIDE: &str = fixture_path!("outside", "notes.txt");

#[cfg(windows)]
fn outside_files() -> Vec<(PathBuf, Vec<u8>)> {
    vec![(
        PathBuf::from(OUTSIDE),
        b"outside line 1\noutside line 2\n".to_vec(),
    )]
}

/// The Read prompt's rows from its rule to its hint for `path`, with `choices` and the focus on a
/// choice from 0, in the comparator's layout (fixtures/authorization/read-outside-prompt-120x40.json,
/// settings/webfetch-read-ask-prompt-120x40.json): no description row and no row between the
/// question and the choices. The hint leaves out ' · Tab to amend', which waits for the amend
/// input.
#[cfg(windows)]
fn read_prompt(path: &str, choices: &[&str], focus: usize) -> Vec<String> {
    let marker = |index| if index == focus { '❯' } else { ' ' };
    let choices: Vec<String> = choices
        .iter()
        .enumerate()
        .map(|(index, label)| format!(" {} {}. {label}", marker(index), index + 1))
        .collect();
    read_prompt_rows(path, &choices, true)
}

/// The outside Read's three choices: choice 2 names the file's folder in POSIX form.
#[cfg(windows)]
const OUTSIDE_CHOICES: [&str; 3] = [
    "Yes",
    "Yes, allow reading from /d/p/outside during this session",
    "No",
];

#[test]
#[cfg(windows)]
fn read_outside_binary_never_asks() {
    let mut boot = Boot::default();
    let path = r"D:\p\outside\archive.zip";
    let turns = vec![vec![read_call("binary", path)], text("Done.")];
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        turns,
        Policy::default(),
        None,
        read_places(),
        vec![(PathBuf::from(path), b"text".to_vec())],
    );
    let before = record.judgement.lock().unwrap().clone();
    shell.enter("Read the archive.");
    shell.wait(|shell| {
        assert!(shell.conversation.panel_at(WIDTH, HEIGHT).is_none());
        !shell.conversation.busy()
    });
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    let Message::UserBlocks(blocks) = &requests[1].messages[2] else {
        panic!()
    };
    assert!(matches!(&blocks[0], Content::ToolResult(result)
        if result.content.contains("a binary .zip file")));
    let after = record.judgement.lock().unwrap();
    assert_eq!(after.policy, before.policy);
    assert_eq!(after.places, before.places);
    assert!(record.rules().is_empty());
}

/// fixtures/authorization/read-outside-prompt-120x40.json, its steps: a Read outside the working
/// directories asks. The running rows name the file under '~', the prompt names the full path and
/// choice 2 the folder; Down stops on the last choice and the next Up only undoes the extra Down.
/// Yes reads the file at once: the group collapses to 'Read 1 file' above the reply, and the
/// result request carries the numbered lines.
#[test]
#[cfg(windows)]
fn a_read_outside_the_workspace_asks_with_the_folder_choice() {
    let mut boot = Boot::default();
    let call = read_call("toolu_c08_081301", OUTSIDE);
    let turns = vec![vec![call.clone()], text("Read done.")];
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        turns,
        Policy::default(),
        None,
        read_places(),
        outside_files(),
    );
    shell.enter("Read the outside notes.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Read the outside notes.");
    assert_blinking(&screen[8], r"Reading ~\outside\notes.txt");
    assert_eq!(screen[9], r"  ⎿  ~\outside\notes.txt");
    assert!(screen[10..27].iter().all(String::is_empty), "{screen:#?}");
    assert_eq!(screen[27..], read_prompt(OUTSIDE, &OUTSIDE_CHOICES, 0));

    shell.key(Key::Down);
    assert_eq!(
        shell.screen()[27..],
        read_prompt(OUTSIDE, &OUTSIDE_CHOICES, 1)
    );
    shell.key(Key::Down);
    assert_eq!(
        shell.screen()[27..],
        read_prompt(OUTSIDE, &OUTSIDE_CHOICES, 2)
    );
    shell.key(Key::Down);
    shell.key(Key::Up);
    assert_eq!(
        shell.screen()[27..],
        read_prompt(OUTSIDE, &OUTSIDE_CHOICES, 2)
    );
    shell.key(Key::Up);
    shell.key(Key::Up);
    assert_eq!(
        shell.screen()[27..],
        read_prompt(OUTSIDE, &OUTSIDE_CHOICES, 0)
    );
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());

    let screen = shell.screen();
    assert_eq!(screen[8], "  Read 1 file");
    assert_eq!(screen[9], "");
    assert_eq!(screen[10], "● Read done.");
    assert!(screen[12].starts_with("✻ Worked for "), "{:?}", screen[12]);
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    let result = ToolResult::ran(
        "toolu_c08_081301",
        "1\toutside line 1\n2\toutside line 2\n3\t",
        None,
    );
    assert_eq!(
        requests[1].messages[1..],
        [
            Message::AssistantBlocks(vec![call]),
            Message::UserBlocks(vec![Content::ToolResult(result)]),
        ]
    );
}

/// fixtures/authorization/read-outside-prompt-120x40.json, cases[0] (e13-deny): Esc at the Read
/// prompt reads nothing and sends nothing: the group leaves 'Read 1 file' and the interruption.
/// The next prompt's request carries the rejection, the interruption with its LF and the prompt.
#[test]
#[cfg(windows)]
fn esc_at_the_read_prompt_denies_the_read() {
    let mut boot = Boot::default();
    let call = read_call("toolu_c08_081301", OUTSIDE);
    let turns = vec![vec![call.clone()], text("Second answer.")];
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        turns,
        Policy::default(),
        None,
        read_places(),
        outside_files(),
    );
    shell.enter("Read the outside notes.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Read the outside notes.");
    assert_eq!(screen[8], "  Read 1 file");
    assert_eq!(
        screen[9],
        "  ⎿ \u{a0}Interrupted · What should Ryuzi do instead?"
    );
    assert_eq!(
        record.provider.requests().len(),
        1,
        "nothing is sent at Esc"
    );

    shell.prompt("Second prompt.");
    let screen = shell.screen();
    assert_eq!(screen[11], "❯ Second prompt.");
    assert_eq!(screen[13], "● Second answer.");
    let requests = record.provider.requests();
    assert_eq!(
        requests[1].messages,
        [
            user("Read the outside notes."),
            Message::AssistantBlocks(vec![call]),
            Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::not_run("toolu_c08_081301", REJECTION)),
                Content::Text("[Request interrupted by user for tool use]\n".into()),
            ]),
            user("Second prompt."),
        ]
    );
}

/// settings/webfetch-read-ask-prompt-120x40.json, read-outside-session: choice 2 reads the file
/// and allows reading its folder for the rest of the Session, so the next Read of it runs without
/// a prompt; nothing is saved.
#[test]
#[cfg(windows)]
fn choice_two_allows_reading_the_folder_for_the_session() {
    let mut boot = Boot::default();
    let turns = vec![
        vec![read_call("toolu_c09_000001", OUTSIDE)],
        text("Done."),
        vec![read_call("toolu_c09_000003", OUTSIDE)],
        text("Done again."),
    ];
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        turns,
        Policy::default(),
        None,
        read_places(),
        outside_files(),
    );
    shell.enter("Read the outside notes.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    shell.key(Key::Down);
    assert_eq!(shell.screen()[39], " Esc to cancel");
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(shell.screen()[10], "● Done.");

    shell.prompt("Read it again.");
    assert!(
        shell.conversation.panel_at(WIDTH, HEIGHT).is_none(),
        "no prompt"
    );
    assert!(record.rules().is_empty(), "nothing is saved");
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 4);
    let Some(Message::UserBlocks(results)) = requests[3].messages.last() else {
        panic!("{:?}", requests[3].messages)
    };
    assert!(
        matches!(&results[0], Content::ToolResult(result) if result.content.starts_with("1\toutside line 1")),
        "{results:?}"
    );
}

/// settings/webfetch-read-ask-prompt-120x40.json, read-user-ask-accept-edits: a Read an ask rule
/// matches asks, with choice 2 switching the Session to acceptEdits; it reads the file. The same
/// Read asks again in acceptEdits with Yes and No only, one row lower, and Esc ends the Turn.
#[test]
#[cfg(windows)]
fn a_read_ask_rule_offers_accept_edits_then_asks_yes_or_no() {
    let mut boot = Boot::default();
    let source = r"D:\p\ws\src\a.txt";
    let turns = vec![
        vec![read_call("toolu_c09_000001", source)],
        text("Done."),
        vec![read_call("toolu_c09_000003", source)],
        text("Done again."),
    ];
    let settings = permission::SourceSettings {
        ask: vec![Rule::parse("Read(src/**)").unwrap()],
        ..Default::default()
    };
    let policy = Policy::new(
        &permission::Launch::default(),
        &[(permission::Source::User, &settings)],
        true,
    );
    let files = vec![(PathBuf::from(source), b"alpha\n".to_vec())];
    let (mut shell, record) = tool_shell_in(&mut boot, turns, policy, None, read_places(), files);
    shell.enter("Read the source.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    let screen = shell.screen();
    assert_blinking(&screen[8], r"Reading src\a.txt");
    assert_eq!(screen[9], r"  ⎿  src\a.txt");
    let accept = "Yes, and switch to accept edits (auto-approve file edits and common file \
                  commands) for this session";
    assert_eq!(screen[27..], read_prompt(source, &["Yes", accept, "No"], 0));
    shell.key(Key::Char('2'));
    shell.wait(|shell| !shell.conversation.busy());
    let requests = record.provider.requests();
    let Some(Message::UserBlocks(results)) = requests[1].messages.last() else {
        panic!("{:?}", requests[1].messages)
    };
    assert!(
        matches!(&results[0], Content::ToolResult(result) if result.content == "1\talpha\n2\t"),
        "{results:?}"
    );

    shell.enter("Read it again.");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    assert_eq!(shell.screen()[28..], read_prompt(source, &["Yes", "No"], 0));
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(
        record.provider.requests().len(),
        3,
        "nothing is sent at Esc"
    );
}

/// fixtures/background/bg-worktree-permission.json (choice2Wrap) and lane TIP-tools' repeat-path
/// (evidence a6693316-76c5-4293-ba6b-86a1114ec59f): a choice wider than its column breaks at
/// words, as many as keep its row within 119 columns at 120x40 starting after '   2. ', and each
/// further row is six spaces in. The prompt grows upwards by those rows.
#[test]
fn a_choice_wider_than_the_row_wraps_its_words_six_cells_in() {
    for (length, first, rest) in [
        (65, "from this", "project"),
        (68, "from this", "project"),
        (71, "from this", "project"),
        (72, "from", "this project"),
    ] {
        let ws = format!(r"D:\{}\ws", "p".repeat(length - 6));
        let mut boot = Boot::default();
        let call = bash_call(
            "toolu_c08_000021",
            "mkdir -p marker",
            "Create a marker directory",
        );
        let places = Places {
            working: vec![PathBuf::from(&ws)],
            home: None,
        };
        let turns = vec![vec![call], text("Done.")];
        let (mut shell, _) = tool_shell_in(
            &mut boot,
            turns,
            Policy::default(),
            None,
            places,
            Vec::new(),
        );
        shell.enter("Create the marker directory.");
        shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
        let choice = |marker| format!(" {marker} 2. Yes, and always allow access to {ws} {first}");
        let screen = shell.screen();
        assert_eq!(screen[24], "", "{length}");
        assert_eq!(screen[25], "─".repeat(WIDTH), "{length}");
        assert_eq!(
            screen[33..],
            [
                " Do you want to proceed?".to_owned(),
                " ❯ 1. Yes".to_owned(),
                choice(' '),
                format!("      {rest}"),
                "   3. No".to_owned(),
                String::new(),
                " Esc to cancel · Tab to amend".to_owned(),
            ],
            "{length}"
        );
        shell.key(Key::Down);
        let screen = shell.screen();
        assert_eq!(screen[35..=36], [choice('❯'), format!("      {rest}")]);
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
    }
}

/// The Read prompt's rows from its rule to its hint for `path`, its choices drawn as `choices`,
/// with the blank rows around the dashed rules when `margins`
/// (settings/webfetch-read-ask-prompt-120x40.json, readOutsidePrompt.rootLength).
#[cfg(windows)]
fn read_prompt_rows(path: &str, choices: &[String], margins: bool) -> Vec<String> {
    let mut rows = vec!["─".repeat(WIDTH), " Read file".to_owned()];
    rows.extend(margins.then(String::new));
    rows.extend([
        "╌".repeat(WIDTH),
        format!(" Read({path})"),
        "╌".repeat(WIDTH),
    ]);
    rows.extend(margins.then(String::new));
    rows.push(" Do you want to proceed?".to_owned());
    rows.extend(choices.iter().cloned());
    // Tab to amend is offered while Yes or No has focus (bash-prompt-amend-120x40.json).
    let hint = match choices.iter().any(|choice| choice.starts_with(" ❯ 2. ")) {
        true => " Esc to cancel",
        false => " Esc to cancel · Tab to amend",
    };
    rows.extend([String::new(), hint.to_owned()]);
    rows
}

/// A probe root of `length` characters, as the fixtures' {home}, and its POSIX form.
#[cfg(windows)]
fn root_of(length: usize) -> (String, String) {
    let name = "p".repeat(length - 3);
    (format!(r"D:\{name}"), format!("/d/{name}"))
}

/// settings/webfetch-read-ask-prompt-120x40.json, readOutsidePrompt.rootLength: the outside
/// Read's prompt at the probe-root lengths on both sides of each change its two rules measure,
/// and at both ends of the measured range. (1) Choice 2's label is word-wrapped to 113 columns
/// starting at column 6, each further row six spaces in, and each added row moves the rows above
/// it up by one. (2) From 69 characters, where the call's summary reaches 100 characters, the
/// blank rows around the dashed rules are left out. One blank row stays above the prompt.
#[test]
#[cfg(windows)]
fn the_outside_read_prompt_follows_the_root_length_layouts() {
    for length in [48, 61, 62, 68, 69, 70, 74, 75, 81, 82, 85, 86, 93] {
        let (home, posix) = root_of(length);
        let folder = format!("{posix}/outside");
        let second = match length {
            ..=61 => vec![format!(
                "   2. Yes, allow reading from {folder} during this session"
            )],
            62..=69 => vec![
                format!("   2. Yes, allow reading from {folder} during this"),
                "      session".to_owned(),
            ],
            70..=74 => vec![
                format!("   2. Yes, allow reading from {folder} during"),
                "      this session".to_owned(),
            ],
            75..=81 => vec![
                format!("   2. Yes, allow reading from {folder}"),
                "      during this session".to_owned(),
            ],
            82..=85 => vec![
                "   2. Yes, allow reading from".to_owned(),
                format!("      {folder} during this session"),
            ],
            _ => vec![
                "   2. Yes, allow reading from".to_owned(),
                format!("      {folder} during this"),
                "      session".to_owned(),
            ],
        };
        let mut choices = vec![" ❯ 1. Yes".to_owned()];
        choices.extend(second);
        choices.push("   3. No".to_owned());
        let outside = format!(r"{home}\outside\notes.txt");
        let mut boot = Boot::default();
        let turns = vec![vec![read_call("toolu_c09_000001", &outside)], text("Done.")];
        let places = Places {
            working: vec![PathBuf::from(format!(r"{home}\ws"))],
            home: Some(PathBuf::from(&home)),
        };
        let files = vec![(PathBuf::from(&outside), b"outside line 1\n".to_vec())];
        let (mut shell, _) =
            tool_shell_in(&mut boot, turns, Policy::default(), None, places, files);
        shell.enter("Read the note.");
        shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
        let expected = read_prompt_rows(&outside, &choices, length <= 68);
        let screen = shell.screen();
        let top = screen.len() - expected.len();
        assert_eq!(screen[top..], expected, "{length}");
        assert_eq!(screen[top - 1], "", "{length}");
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
    }
}

/// settings/webfetch-read-ask-prompt-120x40.json, readAskRulePrompt.rootLength and
/// afterAcceptEdits.rootLength: a Read an ask rule matches keeps the blank rows around the call up
/// to a probe root of 73 characters and leaves them out from 74, where the summary of
/// '{workspace}\src\a.txt' reaches 100 characters, both before and after the switch to accept
/// edits. Choice 2's label (99 characters) does not wrap.
#[test]
#[cfg(windows)]
fn the_ask_rule_read_prompt_leaves_out_its_blank_rows_for_a_long_path() {
    let accept = "   2. Yes, and switch to accept edits (auto-approve file edits and common file \
                  commands) for this session";
    for length in [73, 74] {
        let (home, _) = root_of(length);
        let source = format!(r"{home}\ws\src\a.txt");
        let turns = vec![
            vec![read_call("toolu_c09_000001", &source)],
            text("Done."),
            vec![read_call("toolu_c09_000003", &source)],
            text("Done again."),
        ];
        let settings = permission::SourceSettings {
            ask: vec![Rule::parse("Read(src/**)").unwrap()],
            ..Default::default()
        };
        let policy = Policy::new(
            &permission::Launch::default(),
            &[(permission::Source::User, &settings)],
            true,
        );
        let places = Places {
            working: vec![PathBuf::from(format!(r"{home}\ws"))],
            home: Some(PathBuf::from(&home)),
        };
        let files = vec![(PathBuf::from(&source), b"alpha\n".to_vec())];
        let mut boot = Boot::default();
        let (mut shell, _) = tool_shell_in(&mut boot, turns, policy, None, places, files);
        let margins = length <= 73;
        shell.enter("Read the source.");
        shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
        let choices = [
            " ❯ 1. Yes".to_owned(),
            accept.to_owned(),
            "   3. No".to_owned(),
        ];
        let expected = read_prompt_rows(&source, &choices, margins);
        let screen = shell.screen();
        assert_eq!(
            screen[screen.len() - expected.len()..],
            expected,
            "{length}"
        );
        shell.key(Key::Char('2'));
        shell.wait(|shell| !shell.conversation.busy());

        shell.enter("Read it again.");
        shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
        let choices = [" ❯ 1. Yes".to_owned(), "   2. No".to_owned()];
        let expected = read_prompt_rows(&source, &choices, margins);
        let screen = shell.screen();
        assert_eq!(
            screen[screen.len() - expected.len()..],
            expected,
            "{length}"
        );
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
    }
}

/// A Read call with `input`: its file_path and any of offset, limit and pages.
#[cfg(windows)]
fn read_call_with(id: &str, input: serde_json::Value) -> Content {
    let serde_json::Value::Object(input) = input else {
        unreachable!()
    };
    Content::ToolUse(ToolUse {
        id: id.into(),
        name: "Read".into(),
        input,
    })
}

/// A call of `name` with `input`.
fn tool_call(id: &str, name: &str, input: serde_json::Value) -> Content {
    let serde_json::Value::Object(input) = input else {
        panic!("an input object")
    };
    Content::ToolUse(ToolUse {
        id: id.into(),
        name: name.into(),
        input,
    })
}

/// The Read prompt's rows from its rule to its hint on a screen `width` columns wide: the call's
/// rows `call` between the dashed rules, the choices as drawn, and the blank rows around the call
/// when `margins`. Yes has focus, so the hint offers ' · Tab to amend' (amend.json).
#[cfg(windows)]
fn read_prompt_layout(
    width: usize,
    call: &[String],
    choices: &[String],
    margins: bool,
) -> Vec<String> {
    let mut rows = vec!["─".repeat(width), " Read file".to_owned()];
    rows.extend(margins.then(String::new));
    rows.push("╌".repeat(width));
    rows.extend(call.iter().cloned());
    rows.push("╌".repeat(width));
    rows.extend(margins.then(String::new));
    rows.push(" Do you want to proceed?".to_owned());
    rows.extend(choices.iter().cloned());
    rows.extend([String::new(), " Esc to cancel · Tab to amend".to_owned()]);
    rows
}

/// A Write call of `content` to `path`.
fn write_call(id: &str, path: &str, content: &str) -> Content {
    tool_call(
        id,
        "Write",
        serde_json::json!({"file_path": path, "content": content}),
    )
}

/// An Edit call of `path` from `old` to `new`, with `replace_all` when it is given.
fn edit_call(id: &str, path: &str, old: &str, new: &str, all: Option<bool>) -> Content {
    let mut input = serde_json::json!({"file_path": path, "old_string": old, "new_string": new});
    if let Some(all) = all {
        input["replace_all"] = all.into();
    }
    tool_call(id, "Edit", input)
}

/// The workspace files of fixtures/authorization/edit-write-remaining-120x40.json and
/// write-over-and-edit-failures-120x40.json, LF line ends.
fn edit_files() -> Vec<(PathBuf, Vec<u8>)> {
    [
        ("existing.txt", "old line\n"),
        ("unread.txt", "unread line\n"),
        ("same.txt", "same line\n"),
        ("multi.txt", "x = 1\nx = 1\n"),
    ]
    .into_iter()
    .map(|(name, text)| {
        (
            Path::new(fixture_path!("ws")).join(name),
            text.as_bytes().to_vec(),
        )
    })
    .collect()
}

/// A shell with the files of [`edit_files`], in the default mode, in the workspace D:\p\ws in
/// the home directory D:\p, as the fixtures' run directory holds their workspace.
#[cfg(windows)]
fn edit_shell(boot: &mut Boot, turns: Vec<Vec<Content>>) -> (Shell<'_>, ToolRecord) {
    tool_shell_in(
        boot,
        turns,
        Policy::default(),
        None,
        read_places(),
        edit_files(),
    )
}

/// Choice 2 of a file prompt (fixtures/authorization/write-over-and-edit-failures-120x40.json
/// and edit-write-remaining-120x40.json).
#[cfg(windows)]
const ACCEPT_EDITS: &str = "Yes, and switch to accept edits (auto-approve file edits and common \
                            file commands) for this session";

/// A file prompt's rows from its rule to its hint, in the comparator's layout
/// (fixtures/authorization/write-over-and-edit-failures-120x40.json, edit-write-remaining-120x40.json):
/// the title, the file named from the workspace, a blank row, the `preview` between dashed rules,
/// a blank row, the question and the choices, each further row of a choice six cells in, with
/// `focus` on a choice from 0. Choice 2 shows its Shift+Tab shortcut. The
/// hint offers ' · Tab to amend' while Yes or No has focus (amend.json).
#[cfg(windows)]
fn file_prompt(
    title: &str,
    file: &str,
    preview: &[&str],
    question: &str,
    choices: &[&str],
    focus: usize,
) -> Vec<String> {
    let mut rows = vec![
        "─".repeat(WIDTH),
        format!(" {title}"),
        format!(" {file}"),
        String::new(),
        "╌".repeat(WIDTH),
    ];
    rows.extend(preview.iter().map(|row| (*row).to_owned()));
    rows.extend(["╌".repeat(WIDTH), String::new(), format!(" {question}")]);
    for (index, label) in choices.iter().enumerate() {
        let marker = if index == focus { '❯' } else { ' ' };
        for (at, row) in label.split('\n').enumerate() {
            rows.push(match at {
                0 => format!(" {marker} {}. {row}", index + 1),
                _ => format!("      {row}"),
            });
        }
    }
    let hint = match focus == 0 || focus + 1 == choices.len() {
        true => " Esc to cancel · Tab to amend",
        false => " Esc to cancel",
    };
    rows.extend([String::new(), hint.to_owned()]);
    rows
}

/// fixtures/authorization/read-prompt-root-lengths-120x40-80x24.json (evidence
/// 4baf93ad-aa94-4e0c-9e9d-d6ec84a93fda), past webfetch-read-ask-prompt-120x40.json's lengths:
/// - the Read row ' Read({path})' is broken after column 118 and goes on in column 1, mid-word
///   (readRow), and ends ' · lines {a}-{b}' with offset and limit, ' · from line {a}' with offset
///   alone;
/// - the blank rows around the call are left out once the input's summary reaches the width less
///   20, offset and limit counted ('file_path: "{path}", offset: 1, limit: 2'), and on a screen of
///   fewer than 28 rows whatever its length (blankRows);
/// - a folder longer than choice 2's column starts after 'from ' and is broken at the column's
///   end, so choice 2 takes two rows again (choice2).
///
/// Each added row moves the rows above it up by one, and one blank row stays above the rule.
#[test]
#[cfg(windows)]
fn the_read_prompt_follows_the_long_root_offset_and_short_screen_layouts() {
    #[derive(Clone, Copy)]
    enum Case {
        Outside,
        OffsetLimit,
        Offset,
        AskRule,
    }
    use Case::{AskRule, Offset, OffsetLimit, Outside};
    let cases = [
        (Outside, 93, 120),
        (Outside, 94, 120),
        (Outside, 95, 120),
        (Outside, 98, 120),
        (Outside, 99, 120),
        (Outside, 105, 120),
        (Outside, 106, 120),
        (Outside, 120, 120),
        (AskRule, 99, 120),
        (AskRule, 100, 120),
        (OffsetLimit, 47, 120),
        (OffsetLimit, 48, 120),
        (Offset, 57, 120),
        (Offset, 58, 120),
        (Outside, 28, 80),
        (Outside, 29, 80),
        (Outside, 41, 80),
        (Outside, 42, 80),
        (AskRule, 33, 80),
        (AskRule, 34, 80),
    ];
    let accept = "Yes, and switch to accept edits (auto-approve file edits and common file \
                  commands) for this session";
    for (kind, length, width) in cases {
        let height = if width == 120 { 40 } else { 24 };
        let (home, posix) = root_of(length);
        let outside = format!(r"{home}\outside\notes.txt");
        let source = format!(r"{home}\ws\src\a.txt");
        let folder = format!("{posix}/outside");
        let (call, policy, files) = match kind {
            AskRule => {
                let settings = permission::SourceSettings {
                    ask: vec![Rule::parse("Read(src/**)").unwrap()],
                    ..Default::default()
                };
                let policy = Policy::new(
                    &permission::Launch::default(),
                    &[(permission::Source::User, &settings)],
                    true,
                );
                let call = read_call("toolu_c08_100611", &source);
                (
                    call,
                    policy,
                    vec![(PathBuf::from(&source), b"alpha\n".to_vec())],
                )
            }
            _ => {
                let input = match kind {
                    OffsetLimit => {
                        serde_json::json!({"file_path": outside, "offset": 1, "limit": 2})
                    }
                    Offset => serde_json::json!({"file_path": outside, "offset": 1}),
                    _ => serde_json::json!({"file_path": outside}),
                };
                let call = read_call_with("toolu_c08_100601", input);
                let files = vec![(PathBuf::from(&outside), b"outside line 1\n".to_vec())];
                (call, Policy::default(), files)
            }
        };
        // The Read rows: the call drawn whole, or broken after its 113th character of path.
        let call_rows = match (kind, length, width) {
            (AskRule, 100, 120) => vec![format!(" Read({source}"), " )".to_owned()],
            (AskRule, ..) => vec![format!(" Read({source})")],
            (OffsetLimit, ..) => vec![format!(" Read({outside} · lines 1-2)")],
            (Offset, ..) => vec![format!(" Read({outside} · from line 1)")],
            (Outside, 95.., 120) => vec![
                format!(" Read({}", &outside[..113]),
                format!(" {})", &outside[113..]),
            ],
            (Outside, ..) => vec![format!(" Read({outside})")],
        };
        let second: Vec<String> = match (kind, length, width) {
            (AskRule, _, 120) => vec![format!("   2. {accept}")],
            (AskRule, ..) => vec![
                "   2. Yes, and switch to accept edits (auto-approve file edits and common file"
                    .to_owned(),
                "      commands) for this session".to_owned(),
            ],
            (OffsetLimit | Offset, ..) => vec![format!(
                "   2. Yes, allow reading from {folder} during this session"
            )],
            (Outside, 93, 120) => vec![
                "   2. Yes, allow reading from".to_owned(),
                format!("      {folder} during this"),
                "      session".to_owned(),
            ],
            (Outside, 94..=98, 120) => vec![
                "   2. Yes, allow reading from".to_owned(),
                format!("      {folder} during"),
                "      this session".to_owned(),
            ],
            (Outside, 99..=105, 120) => vec![
                "   2. Yes, allow reading from".to_owned(),
                format!("      {folder}"),
                "      during this session".to_owned(),
            ],
            (Outside, _, 120) => vec![
                format!("   2. Yes, allow reading from {}", &posix[..89]),
                format!("      {}/outside during this session", &posix[89..]),
            ],
            (Outside, 28 | 29, _) => vec![
                format!("   2. Yes, allow reading from {folder} during this"),
                "      session".to_owned(),
            ],
            (Outside, 41, _) => vec![
                format!("   2. Yes, allow reading from {folder}"),
                "      during this session".to_owned(),
            ],
            (Outside, ..) => vec![
                "   2. Yes, allow reading from".to_owned(),
                format!("      {folder} during this session"),
            ],
        };
        let mut choices = vec![" ❯ 1. Yes".to_owned()];
        choices.extend(second);
        choices.push("   3. No".to_owned());
        let margins = matches!((kind, length), (OffsetLimit, 47) | (Offset, 57));
        let expected = read_prompt_layout(width, &call_rows, &choices, margins);

        let places = Places {
            working: vec![PathBuf::from(format!(r"{home}\ws"))],
            home: Some(PathBuf::from(&home)),
        };
        let turns = vec![vec![call], text("Done.")];
        let mut boot = Boot::default();
        let (mut shell, record) = tool_shell_in(&mut boot, turns, policy, None, places, files);
        shell.enter("Read the note.");
        shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
        let screen = shell.screen_at(width, height);
        let top = screen.len() - expected.len();
        assert_eq!(screen[top..], expected, "{length} at {width}x{height}");
        assert_eq!(screen[top - 1], "", "{length} at {width}x{height}");
        // Esc: nothing is read and nothing more is sent.
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
        assert_eq!(record.provider.requests().len(), 1, "{length}");
    }
}

/// The Read row beyond the measured offset cases, by static reading of the comparator's Read
/// renderer (chunk-jy8ws8ad.js) and of its dialog's input summary (chunk-7efwbsvy.js): a limit
/// alone reads from line 1, an offset of 0 names no line, pages are named, and an input with a
/// key the renderer does not draw is shown as its summary.
#[test]
#[cfg(windows)]
fn a_read_row_names_its_lines_and_breaks_at_the_width() {
    let cases = [
        (
            serde_json::json!({"file_path": OUTSIDE, "limit": 5}),
            r" Read(D:\p\outside\notes.txt · lines 1-5)",
        ),
        (
            serde_json::json!({"file_path": OUTSIDE, "offset": 3, "limit": 2}),
            r" Read(D:\p\outside\notes.txt · lines 3-4)",
        ),
        (
            serde_json::json!({"file_path": OUTSIDE, "offset": 0}),
            r" Read(D:\p\outside\notes.txt)",
        ),
        (
            serde_json::json!({"file_path": OUTSIDE, "pages": "1-3"}),
            r" Read(D:\p\outside\notes.txt · pages 1-3)",
        ),
        (
            serde_json::json!({"file_path": OUTSIDE, "allow_large": true}),
            r#" Read(file_path: "D:\p\outside\notes.txt", allow_large: true)"#,
        ),
    ];
    for (input, row) in cases {
        let mut boot = Boot::default();
        let call = read_call_with("toolu_c08_100601", input);
        let turns = vec![vec![call], text("Done.")];
        let (mut shell, _) = tool_shell_in(
            &mut boot,
            turns,
            Policy::default(),
            None,
            read_places(),
            outside_files(),
        );
        shell.enter("Read the note.");
        shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
        let screen = shell.screen();
        let at = screen
            .iter()
            .position(|line| line == " Read file")
            .expect("the prompt is drawn");
        assert_eq!(screen[at + 3], row);
        shell.key(Key::Esc);
        shell.wait(|shell| !shell.conversation.busy());
    }
}

#[derive(Clone, Default)]
struct WaitingJournal {
    checkpoints: Vec<usize>,
    records: Arc<Mutex<Vec<Record>>>,
    changes: Arc<Mutex<Vec<crate::application::tools::Change>>>,
    refuse: Option<usize>,
}

impl crate::application::session::Journal for WaitingJournal {
    fn checkpoints(&self) -> &[usize] {
        &self.checkpoints
    }

    fn file_before(&self, _: usize, path: &Path) -> Option<(PathBuf, Option<Vec<u8>>)> {
        self.changes
            .lock()
            .unwrap()
            .iter()
            .find(|c| c.path == path)
            .map(|c| (c.path.clone(), c.before.clone()))
    }

    fn track(
        &mut self,
        change: &crate::application::tools::Change,
        _: &crate::application::chat::CredentialMask,
    ) -> Result<(), String> {
        self.changes.lock().unwrap().push(change.clone());
        Ok(())
    }

    fn append(&mut self, record: &Record) -> Result<(), String> {
        let mut records = self.records.lock().unwrap();
        if self.refuse == Some(records.len()) {
            self.refuse = None;
            return Err("disk full".into());
        }
        records.push(record.clone());
        Ok(())
    }
}

fn waiting_read<'a>(
    boot: &'a mut Boot,
    journal: &WaitingJournal,
    failure: Option<TurnError>,
) -> (Shell<'a>, Arc<Recording>, Sender<()>) {
    let path = fixture_path!("ws", "notes.txt");
    let (provider, release) = anthropic()
        .turns(vec![vec![read_call("read", path)]])
        .scripted(vec![Delta::Text("late".into())], failure);
    let (mut shell, record) = tool_shell_with(
        boot,
        provider.shared(),
        allow_bash(),
        None,
        read_places(),
        vec![(path.into(), b"unique read content".to_vec())],
        true,
    );
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    shell.enter("A");
    (shell, record.provider, release)
}

#[test]
fn waiting_refused_delivery_stays_queued() {
    let mut boot = Boot::default();
    let journal = WaitingJournal {
        refuse: Some(3),
        ..Default::default()
    };
    let (mut shell, provider, gate) = waiting_read(&mut boot, &journal, None);
    shell.enter("B");
    shell.enter("C");
    drop(gate);
    shell.wait(|s| !s.conversation.busy());
    shell.tick(Instant::now());
    assert_eq!(provider.requests().len(), 1);
    assert_eq!(shell.queue.len(), 2);
    let rows = shell.screen();
    assert!(rows.iter().any(|r| r.contains("disk full")));
    assert!(rows.iter().any(|r| r.contains("Queued")));
    assert_eq!(rows.iter().filter(|r| *r == "❯ B").count(), 1);
    shell.key(Key::Up);
    assert_eq!(shell.composer.draft().text(), "B\nC");
}

#[test]
fn waiting_failed_continuation_keeps_history() {
    for queued in [false, true] {
        let mut boot = Boot::default();
        let journal = WaitingJournal::default();
        let (mut shell, provider, gate) = waiting_read(
            &mut boot,
            &journal,
            Some(TurnError::Failed("stopped".into())),
        );
        if queued {
            shell.enter("B");
        }
        drop(gate);
        shell.wait(|s| !s.conversation.busy());
        let records = journal.records.lock().unwrap().clone();
        let mut history = journal::history(&records);
        assert_eq!(history, provider.requests()[1].messages);
        let reopened = journal::reopen(records);
        // MEASURED-failed.md, t-resume. The failed continuation ends the Turn.
        assert!(reopened.repairs.is_empty());
        assert_eq!(reopened.history[..history.len()], history);
        shell.prompt("next");
        history.push(user("next"));
        assert_eq!(provider.requests()[2].messages, history);
    }
}

/// Exercise the retry engine before any continuation content, through
/// exhaustion on the third 529. The ordinary Recording streams only once.
struct OverloadedContinuation(Arc<Recording>);

impl Provider for OverloadedContinuation {
    fn id(&self) -> &str {
        self.0.id()
    }

    fn name(&self) -> &str {
        self.0.name()
    }

    fn connect(&self, key: &Credential) -> Result<crate::application::chat::Catalog, String> {
        self.0.connect(key)
    }

    fn stream(
        &self,
        request: &Request,
        key: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(crate::domain::turn::Event),
        stop: &crate::application::retry::Interrupt,
    ) -> Result<crate::domain::turn::Reply, TurnError> {
        if self.0.requests().len() != 1 {
            let mut reply = self.0.stream(request, key, delta, event, stop)?;
            reply.usage.input_tokens = 12;
            reply.usage.output_tokens = 5;
            return Ok(reply);
        }
        crate::application::retry::send(
            stop,
            &mut |_| {
                self.0.stream(request, key, &mut |_| {}, event, stop)?;
                Err(answered(529, "overloaded"))
            },
            &mut |retry| delta(Delta::Retry(retry.clone())),
        )
    }
}

fn bash_before_continuation<'a>(
    boot: &'a mut Boot,
    held: Option<(&'static str, Arc<std::sync::atomic::AtomicBool>)>,
) -> (Shell<'a>, Arc<Recording>) {
    let provider = anthropic()
        .turns(vec![vec![bash_call("a", "echo ok", "Print ok")]])
        .shared();
    let store = Memory::default().with("anthropic", Credential::api_key(ANTHROPIC_KEY));
    let mut chat = Chat::new(
        vec![Arc::new(OverloadedContinuation(provider.clone()))],
        Box::new(store),
    );
    chat.login("anthropic").unwrap();
    let effects: Box<dyn Effects + Send> = Box::new(MemoryEffects {
        ran: Arc::default(),
        held,
        files: Arc::default(),
        ended: Arc::default(),
    });
    let actions = Actions::new(allow_bash(), read_places(), effects)
        .for_client(ClientCapabilities::all(), Entrypoint::Shell);
    let conversation = talk(chat)
        .0
        .with_actions(Arc::new(Mutex::new(actions)), Box::new(|_| {}));
    (shell(boot, conversation), provider)
}

#[test]
fn waiting_retried_continuation_reopens() {
    let mut boot = Boot::default();
    let (mut live, provider) = bash_before_continuation(&mut boot, None);
    let journal = WaitingJournal::default();
    live.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    live.enter("A");
    live.enter("B");
    live.wait(|s| !s.conversation.busy());
    let attempts = provider.requests();
    assert_eq!(attempts.len(), 4);
    let mut expected = attempts[1].messages.clone();
    assert!(matches!(&expected[2], Message::UserBlocks(b)
        if matches!(&b[..], [Content::ToolResult(_), Content::Text(line)]
            if crate::application::tools::delivered_prompt(line) == Some("B"))));
    assert_eq!(attempts[2].messages, expected);
    assert_eq!(attempts[3].messages, expected);
    let reopened = journal::reopen(journal.records.lock().unwrap().clone());
    assert_eq!(journal::history(&reopened.records), expected);
    let rows = live.transcript.clone();
    live.prompt("next");
    expected.push(user("next"));
    assert_eq!(provider.requests()[4].messages, expected);

    // MEASURED-failed.md, t-resume. Replay keeps the failed Turn's rows and request.
    let mut boot = Boot::default();
    let (mut resumed, record) = tool_shell(&mut boot, vec![text("Done.")], allow_bash(), None);
    let recorder = Recorder::reopened(Box::new(WaitingJournal::default()), &reopened);
    resumed.transcript = resumed.conversation.open_journal(recorder, &reopened);
    assert_eq!(resumed.screen().iter().filter(|r| *r == "❯ B").count(), 1);
    assert_eq!(resumed.transcript, rows);
    resumed.prompt("next");
    assert_eq!(
        record.provider.requests()[0].messages,
        provider.requests()[4].messages
    );
}

#[test]
fn waiting_batch_results_lead_reminders() {
    use crate::application::tools::Attachments;
    struct Nested;
    impl Attachments for Nested {
        fn clear_session(&mut self) {}

        fn for_sub_agent(&self) -> Box<dyn Attachments + Send> {
            Box::new(Nested)
        }

        fn after_read(&mut self, path: &Path) -> Vec<(PathBuf, String)> {
            vec![(
                path.with_file_name("AGENTS.md"),
                "child instructions".into(),
            )]
        }
    }
    for key in [Some(Key::SendNow), Some(Key::Esc), None] {
        let mut boot = Boot::default();
        let journal = WaitingJournal::default();
        let path = fixture_path!("ws", "child", "notes.txt");
        let calls = vec![
            read_call("read", path),
            bash_call("held", "echo held", "Print held"),
        ];
        let release = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (mut shell, record) = tool_shell_with(
            &mut boot,
            anthropic().turns(vec![calls, text("Done.")]).shared(),
            allow_bash(),
            Some(("echo held", release.clone())),
            read_places(),
            vec![(path.into(), b"child note".to_vec())],
            true,
        );
        shell.conversation.attach_reads(Box::new(Nested));
        shell.conversation.open_journal(
            Recorder::new(Box::new(journal.clone())),
            &Reopened::default(),
        );
        shell.enter("A");
        shell.enter("B");
        shell.wait(|_| !record.ran().is_empty());
        if let Some(key) = key {
            shell.key(key);
        } else {
            release.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        shell.wait(|s| !s.conversation.busy());
        let requests = record.provider.requests();
        let messages = &requests[1].messages;
        let Message::UserBlocks(blocks) = &messages[2] else {
            panic!("{messages:?}");
        };
        assert!(
            matches!(&blocks[0], Content::ToolResult(r) if r.tool_use_id == "read" && r.content.contains("child note"))
        );
        assert!(
            matches!(&blocks[1], Content::ToolResult(r) if r.tool_use_id == "held" && (r.content == REJECTION) == key.is_some())
        );
        assert!(matches!(&blocks[2], Content::Text(t) if t.contains("child instructions")));
        if let Some(key) = key {
            assert_eq!(blocks.len(), 3);
            assert_eq!(
                messages[3],
                crate::application::chat::replacement(&["B".into()], key == Key::Esc)
            );
        } else {
            assert_eq!(
                blocks[3..],
                crate::application::tools::waiting_blocks(&["B".into()])
            );
        }
        let records = journal.records.lock().unwrap();
        let batch: Vec<_> = records
            .iter()
            .filter_map(|record| match record {
                Record::Message(Message::UserBlocks(blocks)) => Some(blocks.as_slice()),
                _ => None,
            })
            .flatten()
            .cloned()
            .collect();
        assert_eq!(&batch, blocks);
        assert_eq!(journal::history(&records)[..messages.len()], *messages);
        assert_eq!(
            journal::reopen(records.clone()).history[..messages.len()],
            *messages
        );
    }
}

#[test]
fn waiting_refused_synthetic_pauses_before_resume() {
    let mut boot = Boot::default();
    let journal = WaitingJournal {
        refuse: Some(3),
        ..Default::default()
    };
    let first = bash_call("first", "echo ok", "Print ok");
    let call = bash_call("held", "echo held", "Print held");
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![vec![first.clone(), call], text("Done.")],
        allow_bash(),
        Some(("echo held", Arc::default())),
    );
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    shell.enter("A");
    shell.enter("B");
    shell.wait(|_| record.ran().len() == 2);
    shell.key(Key::SendNow);
    shell.tick(Instant::now());
    assert!(shell.screen().iter().any(|r| r.contains("disk full")));
    assert_eq!(record.provider.requests().len(), 1);
    assert_eq!(journal.records.lock().unwrap().len(), 3);
    shell.key(Key::Up);
    assert_eq!(shell.composer.draft().text(), "B");
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    let requests = record.provider.requests();
    let messages = &requests[1].messages;
    assert!(journal::unanswered(messages).is_empty());
    assert_eq!(messages[1], Message::AssistantBlocks(vec![first]));
    assert!(matches!(&messages[2], Message::UserBlocks(b)
        if matches!(&b[..], [Content::ToolResult(r)]
            if r.tool_use_id == "first" && r.content == "(Bash completed with no output)")));
    assert_eq!(messages.last(), Some(&user("B")));
    let records = journal.records.lock().unwrap();
    assert_eq!(journal::history(&records)[..messages.len()], *messages);
}

#[test]
fn waiting_escape_continuation_tool_finishes() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let turns = vec![
        vec![bash_call("first", "echo ok", "Print ok")],
        vec![bash_call("held", "echo held", "Print held")],
        text("Done."),
    ];
    let (mut shell, record) = tool_shell_with(
        &mut boot,
        anthropic().turns(turns).shared(),
        allow_bash(),
        Some(("echo held", Arc::default())),
        read_places(),
        Vec::new(),
        true,
    );
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    shell.enter("A");
    shell.enter("B");
    shell.wait(|s| s.screen().iter().any(|r| r.ends_with("Printing held")));
    assert!(shell.screen().iter().any(|r| r.contains("$ echo held")));
    assert!(shell.queue.is_empty());
    shell.key(Key::Esc);
    assert!(shell.conversation.busy());
    shell.wait(|s| !s.conversation.busy());
    shell.prompt("next");
    let requests = record.provider.requests();
    let messages = &requests[2].messages;
    assert!(messages.starts_with(&requests[1].messages));
    assert_eq!(
        messages[4],
        Message::UserBlocks(vec![
            Content::ToolResult(ToolResult::not_run("held", REJECTION)),
            Content::Text("[Request interrupted by user for tool use]\n".into()),
        ])
    );
    let records = journal.records.lock().unwrap();
    let saved = saved_tool_interruption(messages);
    assert_eq!(journal::history(&records)[..messages.len()], saved);
    assert_eq!(
        journal::reopen(records.clone()).history[..messages.len()],
        saved
    );
}

fn real_result() -> Message {
    Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
        "held", "real", None,
    ))])
}

#[test]
fn waiting_fence_before_close_keeps_one_result() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let (mut shell, provider, gate) = waiting_read(&mut boot, &journal, None);
    // The worker has appended the Read and the shell has seen Answered.
    // Hold the next reply so this is the last append before close.
    shell.wait(|_| provider.requests().len() == 2);
    let result = provider.requests()[1].messages[2].clone();
    assert!(matches!(&result, Message::UserBlocks(b) if matches!(&b[..],
        [Content::ToolResult(r)] if r.content.contains("unique read content"))));
    shell.enter("B");
    shell.key(Key::SendNow);
    drop(gate);
    shell.wait(|s| !s.conversation.busy());
    let requests = provider.requests();
    assert_eq!(requests[2].messages[2], result);
    assert_eq!(requests[2].messages.len(), 4);
    let records = journal.records.lock().unwrap();
    assert_eq!(journal::history(&records)[..4], requests[2].messages);
    assert_eq!(
        shell
            .screen()
            .iter()
            .filter(|r| r.trim() == "Read 1 file")
            .count(),
        1
    );
    assert_eq!(conversation::preview(&records), shell.transcript);
}

#[test]
fn waiting_file_close_first() {
    waiting_file_order(false);
}

#[test]
fn waiting_file_change_first() {
    waiting_file_order(true);
}

fn waiting_file_order(inside: bool) {
    let path = fixture_path!("ws", "notes.txt");
    let notebook = fixture_path!("ws", "notes.ipynb");
    let cells = r#"{"cells":[{"cell_type":"code","id":"c1","source":"before"}]}"#;
    for key in [Key::SendNow, Key::Esc] {
        for (path, before, call) in [
            (path, "before", write_call("change", path, "after")),
            (
                path,
                "before",
                edit_call("change", path, "before", "after", None),
            ),
            (
                notebook,
                cells,
                tool_call(
                    "change",
                    "NotebookEdit",
                    serde_json::json!({
                        "notebook_path": notebook, "cell_id": "c1", "new_source": "after"
                    }),
                ),
            ),
        ] {
            let mut boot = Boot::default();
            let journal = WaitingJournal::default();
            let (mut shell, record) = tool_shell_with(
                &mut boot,
                anthropic()
                    .turns(vec![vec![read_call("read", path), call], text("Done.")])
                    .shared(),
                Policy::default(),
                None,
                read_places(),
                vec![(path.into(), before.as_bytes().to_vec())],
                true,
            );
            shell.conversation.open_journal(
                Recorder::new(Box::new(journal.clone())),
                &Reopened::default(),
            );
            shell.enter("A");
            shell.enter("B");
            shell.wait(|s| s.conversation.modal());
            let (entered, paused) = std::sync::mpsc::channel();
            let (release, resume) = std::sync::mpsc::channel();
            shell.conversation.pause_file(
                release.clone(),
                crate::application::tools::FilePause {
                    inside,
                    entered,
                    resume,
                },
            );
            shell.key(Key::Enter);
            paused.recv_timeout(Duration::from_secs(10)).unwrap();
            shell.key(key);
            let _ = release.send(());
            shell.wait(|s| !s.conversation.busy());
            let requests = record.provider.requests();
            assert_eq!(requests.len(), 2);
            let messages = &requests[1].messages;
            assert_eq!(
                journal::history(&journal.records.lock().unwrap())[..4],
                *messages
            );
            let Message::UserBlocks(blocks) = &messages[2] else {
                panic!("{messages:?}")
            };
            let [Content::ToolResult(read), Content::ToolResult(result)] = &blocks[..] else {
                panic!("{blocks:?}")
            };
            assert_eq!(read.tool_use_id, "read");
            assert_eq!(result.tool_use_id, "change");
            assert_eq!(
                messages[3],
                crate::application::chat::replacement(&["B".into()], key == Key::Esc)
            );
            let backups = journal.changes.lock().unwrap();
            let file = record.file(path).unwrap();
            if inside {
                assert!(file.contains("after"));
                let success = if path == notebook {
                    "Updated cell c1"
                } else {
                    "updated successfully"
                };
                assert!(result.content.contains(success), "{result:?}");
                assert_eq!(backups.len(), 1);
                assert_eq!(backups[0].path, Path::new(path));
                assert_eq!(backups[0].before.as_deref(), Some(before.as_bytes()));
                assert_eq!(backups[0].after, file.as_bytes());
            } else {
                assert_eq!(result.content, REJECTION);
                assert!(backups.is_empty());
                assert_eq!(file, before);
            }
        }
    }
}

#[test]
fn waiting_fence_pending_answer() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let (mut shell, provider, gate) = waiting_read(&mut boot, &journal, None);
    shell.enter("B");
    // Do not tick the shell. The worker commits the Read before asking
    // the shell for prompts, so Answered cannot have been processed.
    let until = Instant::now() + Duration::from_secs(10);
    while journal.records.lock().unwrap().len() < 3 {
        assert!(Instant::now() < until);
        thread::yield_now();
    }
    shell.key(Key::SendNow);
    drop(gate);
    shell.wait(|s| !s.conversation.busy());
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    let messages = &requests[1].messages;
    assert_eq!(messages.len(), 4);
    assert!(
        matches!(&messages[2], Message::UserBlocks(b) if matches!(&b[..],
        [Content::ToolResult(r)] if r.tool_use_id == "read" && r.content.contains("unique read content")))
    );
    let records = journal.records.lock().unwrap();
    assert_eq!(journal::history(&records)[..4], *messages);
    assert_eq!(
        shell
            .screen()
            .iter()
            .filter(|r| r.trim() == "Read 1 file")
            .count(),
        1
    );
    assert_eq!(conversation::preview(&records), shell.transcript);
}

#[test]
fn waiting_fence_after_close_refuses_real_result() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let call = bash_call("held", "echo held", "Print held");
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![vec![call], text("Done.")],
        allow_bash(),
        Some(("echo held", Arc::default())),
    );
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    shell.enter("A");
    shell.enter("B");
    shell.wait(|_| !record.ran().is_empty());
    let append = shell.conversation.worker_append();
    shell.key(Key::SendNow);
    assert!(append(&real_result()).is_err());
    shell.wait(|s| !s.conversation.busy());
    let requests = record.provider.requests();
    assert_eq!(
        requests[1].messages[2],
        Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
            "held", REJECTION
        )),])
    );
    let records = journal.records.lock().unwrap();
    assert_eq!(journal::history(&records)[..4], requests[1].messages);
    assert!(!records.contains(&Record::Message(real_result())));
}

#[test]
fn waiting_inflight_call_has_result() {
    for key in [Key::SendNow, Key::Esc] {
        let mut boot = Boot::default();
        let journal = WaitingJournal::default();
        let calls = vec![
            bash_call("first", "echo ok", "Print ok"),
            bash_call("held", "echo held", "Print held"),
            bash_call("last", "echo last", "Print last"),
        ];
        let (mut shell, record) = tool_shell(
            &mut boot,
            vec![calls, text("Done.")],
            allow_bash(),
            Some(("echo held", Arc::default())),
        );
        shell.conversation.open_journal(
            Recorder::new(Box::new(journal.clone())),
            &Reopened::default(),
        );
        shell.enter("A");
        shell.enter("B");
        shell.wait(|_| record.ran().len() == 2);
        shell.tick(Instant::now());
        shell.key(key);
        shell.wait(|s| !s.conversation.busy());
        let requests = record.provider.requests();
        assert_eq!(requests.len(), 2);
        let messages = &requests[1].messages;
        let Message::UserBlocks(results) = &messages[2] else {
            panic!("{messages:?}");
        };
        assert_eq!(results.len(), 3, "{messages:?}");
        assert!(
            matches!(&results[0], Content::ToolResult(r) if r.tool_use_id == "first" && r.content != REJECTION)
        );
        assert_eq!(
            results[1],
            Content::ToolResult(ToolResult::not_run("held", REJECTION))
        );
        assert_eq!(
            results[2],
            Content::ToolResult(ToolResult::not_run(
                "last",
                crate::application::tools::CANCELLED
            ))
        );
        assert_eq!(
            messages[3],
            crate::application::chat::replacement(&["B".into()], key == Key::Esc)
        );
        let reopened = journal::reopen(journal.records.lock().unwrap().clone());
        assert!(reopened.repairs.is_empty());
        assert_eq!(reopened.history[..messages.len()], messages[..]);
        assert_eq!(conversation::preview(&reopened.records), shell.transcript);
        if key == Key::SendNow {
            // fixtures/sessions/waiting-prompts-120x40.json, s-send-now:
            // the chord sends the replacement without an interruption marker.
            assert_eq!(messages[3], Message::UserBlocks(text("B")));
            let mut boot = Boot::default();
            let (mut resumed, record) = tool_shell(&mut boot, vec![text("OK")], allow_bash(), None);
            let recorder = Recorder::reopened(Box::new(WaitingJournal::default()), &reopened);
            resumed.transcript = resumed.conversation.open_journal(recorder, &reopened);
            resumed.prompt("C");
            let mut expected = messages.clone();
            expected.extend([Message::AssistantBlocks(text("Done.")), user("C")]);
            assert_eq!(record.provider.requests()[0].messages, expected);
        }
    }
}

/// The stopped call can end between the two steps of Esc, its stop and the close of its results.
/// It leaves the rows it leaves otherwise, which are those of the reopened Session.
#[test]
fn waiting_call_that_ends_before_the_replacement_did_not_run() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let calls = vec![
        bash_call("held", "echo held", "Print held"),
        bash_call("last", "echo last", "Print last"),
    ];
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![calls, text("Done.")],
        allow_bash(),
        Some(("echo held", Arc::default())),
    );
    shell.conversation.open_journal(
        Recorder::new(Box::new(journal.clone())),
        &Reopened::default(),
    );
    shell.enter("A");
    shell.enter("B");
    shell.wait(|_| !record.ran().is_empty());
    shell.conversation.stop_call_before_replacement();
    let shell = &mut shell;
    shell.conversation.send_now(
        &mut shell.queue,
        true,
        Instant::now(),
        &mut shell.transcript,
    );
    shell.wait(|s| !s.conversation.busy());
    let not_run = |command: &str| {
        Entry::Rows(vec![
            "  Did not run 1 call".into(),
            format!("  ⎿ \u{a0}$ {command}"),
        ])
    };
    assert_eq!(
        shell.transcript[1..3],
        [not_run("echo held"), not_run("echo last")]
    );
    let records = journal.records.lock().unwrap();
    assert_eq!(conversation::preview(&records), shell.transcript);
}

#[test]
fn waiting_escape_after_delivery() {
    for partial in [false, true] {
        let mut boot = Boot::default();
        let journal = WaitingJournal::default();
        let (mut shell, provider, gate) = waiting_read(&mut boot, &journal, None);
        shell.enter("B");
        shell.wait(|_| provider.requests().len() == 2);
        if partial {
            deliver(&mut shell, &gate);
        }
        shell.key(Key::Esc);
        drop(gate);
        assert!(shell.composer.draft().is_empty());
        assert!(shell.screen().iter().any(|row| row == "❯ B"));
        let mut expected = provider.requests()[1].messages.clone();
        if partial {
            expected.push(Message::AssistantBlocks(text("late")));
        }
        let marker = Content::Text("[Request interrupted by user]\n".into());
        match expected.last_mut() {
            Some(Message::UserBlocks(blocks)) => blocks.push(marker),
            _ => expected.push(Message::UserBlocks(vec![marker])),
        }
        shell.prompt("next");
        expected.push(user("next"));
        assert_eq!(provider.requests()[2].messages, expected);
        expected.push(Message::AssistantBlocks(text("late")));
        assert_eq!(
            journal::reopen(journal.records.lock().unwrap().clone()).history,
            expected
        );
    }
}

#[test]
fn waiting_escape_after_replacement() {
    let mut boot = Boot::default();
    let journal = WaitingJournal::default();
    let (mut shell, provider, gate) = waiting_read(&mut boot, &journal, None);
    shell.enter("B");
    shell.wait(|_| provider.requests().len() == 2);
    shell.enter("C");
    shell.key(Key::SendNow);
    gate.send(()).unwrap();
    gate.send(()).unwrap();
    shell.wait(|_| provider.requests().len() == 3);
    shell.key(Key::Esc);
    drop(gate);
    assert!(shell.composer.draft().is_empty());
    assert!(shell.screen().iter().any(|row| row == "❯ C"));
    shell.prompt("next");
    let records = journal.records.lock().unwrap();
    let history = journal::history(&records);
    assert_eq!(
        provider.requests()[3].messages,
        history[..history.len() - 1]
    );
    assert_eq!(conversation::preview(&records), shell.transcript);
}

#[test]
fn waiting_replacement_keeps_results_and_fences_late_writes() {
    for key in [Key::Esc, Key::SendNow] {
        let mut boot = Boot::default();
        let journal = WaitingJournal::default();
        let (mut shell, provider, gate) = waiting_read(&mut boot, &journal, None);
        shell.enter("B");
        shell.wait(|_| provider.requests().len() == 2);
        let earlier = provider.requests()[1].messages.clone();
        shell.enter("C");
        shell.key(key);
        drop(gate);
        shell.wait(|s| !s.conversation.busy());
        let requests = provider.requests();
        assert_eq!(requests.len(), 3);
        assert!(requests[2].messages.starts_with(&earlier), "{requests:#?}");
        let records = journal.records.lock().unwrap();
        let history = journal::history(&records);
        assert_eq!(&history[..history.len() - 1], requests[2].messages);
        assert_eq!(
            history.last(),
            Some(&Message::AssistantBlocks(text("late")))
        );
    }
}

#[test]
fn waiting_refused_replacement_sends_nothing() {
    let mut boot = Boot::default();
    let journal = WaitingJournal {
        refuse: Some(4),
        ..Default::default()
    };
    let (mut shell, provider, gate) = waiting_read(&mut boot, &journal, None);
    shell.enter("B");
    shell.wait(|_| provider.requests().len() == 2);
    shell.enter("C");
    shell.enter("D");
    shell.key(Key::Esc);
    drop(gate);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(provider.requests().len(), 2);
    assert!(shell.screen().iter().any(|r| r.contains("disk full")));
    shell.key(Key::Up);
    assert_eq!(shell.composer.draft().text(), "C\nD");
}

#[test]
fn waiting_refused_question_marker_stops_delivery() {
    let mut boot = Boot::default();
    let call = bash_call("q", "mkdir marker", "Create a marker directory");
    let (mut shell, record) = tool_shell(&mut boot, vec![vec![call]], Policy::default(), None);
    let journal = WaitingJournal {
        refuse: Some(3),
        ..Default::default()
    };
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(journal)), &Reopened::default());
    shell.enter("A");
    shell.enter("B");
    shell.wait(|s| s.conversation.panel_at(WIDTH, HEIGHT).is_some());
    shell.key(Key::Esc);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(record.provider.requests().len(), 1);
    assert!(shell.screen().iter().any(|r| r.contains("disk full")));
    shell.key(Key::Up);
    assert_eq!(shell.composer.draft().text(), "B");
}

#[test]
fn waiting_deferred_rejection_keeps_its_marker_in_the_same_record() {
    let scratch = Scratch::new("tui-esc-deferred");
    let path = scratch.0.join("S1.jsonl");
    let call = bash_call("held", "echo held", "Print held");
    let rejected = Content::ToolResult(ToolResult::not_run("held", REJECTION));
    let marker = "[Request interrupted by user for tool use]";
    {
        let mut boot = Boot::default();
        let (mut shell, record) = journal_shell(
            &mut boot,
            vec![vec![call.clone()], text("Done.")],
            allow_bash(),
            Some(("echo held", Arc::default())),
            &path,
        );
        shell.enter("A");
        // The command can be visible before the worker reports Running.
        shell.wait(|_| !record.ran().is_empty());
        shell.tick(Instant::now());
        shell.key(Key::Esc);
        // Queue B before poll receives the stopped Turn.
        shell.enter("B");
        assert_eq!(waiting_prompts(&shell.queue), [draft::Draft::from("B")]);
        shell.wait(|s| !s.conversation.busy());
        assert_eq!(
            record.provider.requests()[1].messages[2],
            Message::UserBlocks(vec![rejected.clone(), Content::Text(format!("{marker}\n"))])
        );
    }
    let saved = Message::UserBlocks(vec![rejected, Content::Text(marker.into())]);
    let records = kept(&path);
    let mut boot = Boot::default();
    let (mut shell, record) = journal_shell(&mut boot, vec![text("OK")], allow_bash(), None, &path);
    shell.prompt("C");
    assert_eq!(
        &records[2..4],
        &[Record::Message(saved.clone()), routed("B")]
    );
    assert_eq!(
        record.provider.requests()[0].messages,
        [
            user("A"),
            Message::AssistantBlocks(vec![call]),
            saved,
            user("B"),
            Message::AssistantBlocks(text("Done.")),
            user("C"),
        ]
    );
}

#[test]
fn waiting_rejected_batch_reopens_as_shown() {
    for command in [true, false] {
        let mut boot = Boot::default();
        let journal = WaitingJournal::default();
        let calls = vec![
            bash_call("first", "mkdir one", "Make one"),
            bash_call("last", "mkdir two", "Make two"),
        ];
        let (mut shell, record) = tool_shell(
            &mut boot,
            vec![calls, text("Done.")],
            Policy::default(),
            None,
        );
        shell.conversation.open_journal(
            Recorder::new(Box::new(journal.clone())),
            &Reopened::default(),
        );
        shell.enter("A");
        if command {
            shell.enter("/effort");
        }
        shell.enter("B");
        shell.wait(|s| s.conversation.modal());
        shell.key(Key::Esc);
        shell.wait(|s| !s.conversation.busy());
        assert!(record.ran().is_empty());
        let records = journal.records.lock().unwrap();
        let history = journal::reopen(records.clone()).history;
        let requests = record.provider.requests();
        assert_eq!(
            history[..requests[1].messages.len()],
            saved_tool_interruption(&requests[1].messages)
        );
        let replay = conversation::preview(&records);
        // /effort is local to this run and has no journal record.
        let mut live = shell.transcript.to_vec();
        live.retain(|row| !matches!(row, Entry::Submitted { line, .. } if line == "/effort"));
        assert!(
            matches!(&replay[1], Entry::Rows(rows) if rows[0] == "  Did not run 1 call" && rows[1].ends_with("mkdir one"))
        );
        assert!(matches!(&replay[2], Entry::Rows(rows) if rows[1].ends_with("mkdir two")));
        assert_eq!(replay, live);
    }
}

#[test]
fn waiting_immediate_command_separates_prompts() {
    let mut boot = Boot::default();
    let (mut shell, provider, gate) = waiting_read(&mut boot, &WaitingJournal::default(), None);
    shell.enter("before");
    shell.enter("/cost");
    assert!(shell.conversation.modal());
    shell.conversation.drawn();
    shell.key(Key::Esc);
    shell.enter("after");
    drop(gate);
    shell.wait(|s| !s.conversation.busy());
    let requests = provider.requests();
    assert_eq!(requests.len(), 3);
    assert!(matches!(&requests[1].messages[2], Message::UserBlocks(b)
        if matches!(&b[..], [Content::ToolResult(_), Content::Text(line)]
            if crate::application::tools::delivered_prompt(line) == Some("before"))));
    assert_eq!(requests[2].messages.last(), Some(&user("after")));
}

#[test]
fn waiting_command_precedes_prompt() {
    let mut boot = Boot::default();
    let (mut shell, provider, gate) = waiting_read(&mut boot, &WaitingJournal::default(), None);
    shell.enter("/model anthropic-other");
    shell.enter("B");
    drop(gate);
    shell.wait(|s| !s.conversation.busy());
    let requests = provider.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[2].model, "anthropic-other");
    assert_eq!(requests[2].messages.last(), Some(&user("B")));
}

#[test]
fn waiting_transfer_delivers_once_after_consent() {
    use crate::application::combo::parse_combos;
    let first = anthropic().shared();
    let second = openai().shared();
    let mut chat = chat(&[first, second.clone()]);
    let settings = serde_json::json!({
        "combos":{"team":{"strategy":"round-robin","targets":[
            {"provider":"anthropic","model":"anthropic-default","account":"first"},
            {"provider":"openai","model":"openai-default","account":"second"}
        ]}}
    });
    let combo = parse_combos(&settings).unwrap().remove("team").unwrap();
    chat.select_combo(
        combo,
        vec![
            Credential::api_key(ANTHROPIC_KEY),
            Credential::api_key(OPENAI_KEY),
        ],
    )
    .unwrap();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat).0);
    shell.enter("A");
    shell.enter("B");
    shell.wait(|s| s.conversation.modal());
    assert!(second.requests().is_empty());
    assert_eq!(shell.queue.len(), 1);
    assert_eq!(shell.screen()[39], " Enter to select · Esc to cancel");
    shell.key(Key::Up);
    shell.key(Key::Enter);
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(second.requests().len(), 1);
    assert_eq!(second.requests()[0].messages.last(), Some(&user("B")));
    assert!(shell.queue.is_empty());
}

#[test]
fn previous_session_transfer_account() {
    check_previous_transfer(true, false);
}

#[test]
fn previous_session_transfer_resume_control() {
    for same_provider in [false, true] {
        check_previous_transfer(same_provider, true);
    }
}

fn saved_account(name: &str, secret: &str) -> Credential {
    let mut key = Credential::api_key(secret);
    key.account_id = Some(name.into());
    key.revision = Some("1".into());
    key
}

#[test]
fn clear_and_resume_read_the_new_sessions_prose_width() {
    let scratch = Scratch::new("session-prose-width");
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, vec![text("Done.")], allow_bash(), None);
    shell.workspace = scratch.0.clone();
    shell.session_data = Some(scratch.0.join("data"));
    let dir = scratch.0.join(".ryuzi");
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("settings.json");
    let reply = Entry::reply("word ".repeat(11));
    std::fs::write(&file, r#"{"maxProseWidth":40}"#).unwrap();
    assert!(shell.clear("/clear".into()));
    assert_eq!(reply.rows(120).len(), 2);
    shell.prompt("Original.");
    std::fs::write(&file, r#"{"maxProseWidth":60}"#).unwrap();
    assert!(shell.clear("/clear".into()));
    assert_eq!(reply.rows(120).len(), 1);
    std::fs::write(&file, r#"{"maxProseWidth":40}"#).unwrap();
    shell.enter("/rewind");
    shell.key(Key::Home);
    approve_previous(&mut shell);
    assert_eq!(reply.rows(120).len(), 2);
}

// Saved-account bindings use credentials::fingerprint, whose non-Windows HMAC returns None.
#[cfg(windows)]
#[test]
fn previous_session_matching_binding_needs_no_question() {
    let scratch = Scratch::new("previous-matching");
    let mut boot = Boot::default();
    let provider = anthropic().shared();
    let store = Memory::default().with("anthropic", saved_account("home", ANTHROPIC_KEY));
    let mut chat = chat_over(std::slice::from_ref(&provider), Box::new(store));
    chat.login("anthropic").unwrap();
    let mut shell = shell(&mut boot, talk(chat).0);
    shell.workspace = scratch.0.clone();
    shell.session_data = Some(scratch.0.join("data"));
    assert!(shell.clear("/clear".into()));
    let original = shell.session.clone();
    shell.prompt("Original.");
    assert!(shell.clear("/clear".into()));
    shell.enter("/rewind");
    shell.key(Key::Home);
    assert!(resume_previous(&mut shell, ""));
    assert_eq!(shell.session, original);
    assert_eq!(provider.requests().len(), 1);
}

fn check_previous_transfer(same_provider: bool, picker: bool) {
    use crate::adapters::output::journal::Projects;
    use crate::application::session::Store;

    let scratch = Scratch::new(&format!("previous-transfer-{same_provider}-{picker}"));
    let mut boot = Boot::default();
    let first = anthropic().shared();
    let second = openai().shared();
    let store = Memory::default()
        .with("anthropic", saved_account("home", ANTHROPIC_KEY))
        .with("openai", saved_account("other", OPENAI_KEY));
    let mut chat = chat_over(&[first.clone(), second.clone()], Box::new(store));
    chat.login("anthropic").unwrap();
    let mut shell = shell(&mut boot, talk(chat).0);
    shell.workspace = scratch.0.clone();
    shell.session_data = Some(scratch.0.join("data"));
    assert!(shell.clear("/clear".into()));
    let original = shell.session.clone();
    #[cfg(windows)]
    let binding = shell.conversation.recipient(false).unwrap();
    shell.prompt("Original.");
    assert_eq!(first.keys(), [ANTHROPIC_KEY]);
    assert!(shell.clear("/clear".into()));
    let current = shell.session.clone();
    let (destination, provider, key) = if same_provider {
        let key = "synthetic-work-key";
        shell
            .conversation
            .use_saved_account(saved_account("work", key));
        (&first, "anthropic", key)
    } else {
        shell.login_recording("openai");
        shell.enter("/model openai::openai-default");
        (&second, "openai", OPENAI_KEY)
    };
    #[cfg(windows)]
    assert_ne!(binding, shell.conversation.recipient(false).unwrap());
    let before = destination.requests().len();
    assert_eq!(before, usize::from(same_provider));
    for (answer, proceed) in [("\r", false), ("\x1b", false), ("\x1b[A\r", true)] {
        let switched = if picker {
            let Some(Effect::Resume(source @ Resume::Picker(_))) = shell.enter("/resume").pop()
            else {
                panic!("expected Session picker");
            };
            let store = Projects {
                data: shell.session_data.clone().unwrap(),
                workspace: shell.workspace.clone(),
                entrypoint: Entrypoint::Shell,
                recipient: None,
            };
            let opened = sessions::open_selected(&store, store.find(&original).unwrap()).unwrap();
            let mut asked = false;
            let switched = shell
                .resume_selected(source, Some(opened), |shell, dialog| {
                    asked = true;
                    assert_eq!(shell.session, current);
                    assert_eq!(destination.requests().len(), before);
                    let rows = dialog.rows(WIDTH, dialog.first_focus(), false);
                    assert_eq!(
                        rows[1],
                        format!(" Send conversation history to {provider}?")
                    );
                    assert_eq!(rows[3], " ❯ No");
                    ask_with(&mut terminal::scripted(answer), shell.boot, dialog, |_| {
                        Ok(())
                    })
                })
                .unwrap();
            assert!(asked);
            switched
        } else {
            shell.enter("/rewind");
            shell.key(Key::Home);
            resume_previous(&mut shell, answer)
        };
        assert_eq!(destination.requests().len(), before);
        assert_eq!(switched, proceed);
        assert_eq!(&shell.session, if switched { &original } else { &current });
    }
    shell.prompt("Follow up.");
    let requests = destination.requests();
    let sent = &requests[before..];
    assert_eq!(sent.len(), 1);
    assert_eq!(destination.keys()[before], key);
    assert_eq!(
        sent[0].messages,
        [
            user("Original."),
            Message::AssistantBlocks(text("Anthropic reply 1.")),
            user("Follow up.")
        ]
    );
}

fn resume_previous(shell: &mut Shell<'_>, answer: &str) -> bool {
    let effects = shell.key(Key::Enter);
    let [Effect::Resume(source @ Resume::Previous(_))] = effects.as_slice() else {
        panic!("expected previous Session, got {effects:?}");
    };
    let mut console = terminal::scripted(answer);
    let mut drawing = Drawing {
        screen: Screen::Classic(0),
        message: None,
        shown: None,
    };
    let redraw = shell
        .resume(source.clone(), &mut console, &mut drawing)
        .unwrap();
    assert_eq!(console.input_frame, if answer.is_empty() { 0 } else { 2 });
    if answer == "\x1b" {
        assert!(console.read_complete());
        assert!(!console.holding_escape());
    }
    assert_eq!(
        matches!(drawing.screen, Screen::Classic(0)),
        answer.is_empty()
    );
    redraw
}

fn approve_previous(shell: &mut Shell<'_>) {
    assert!(resume_previous(shell, "\x1b[A\r"));
}

#[test]
fn previous_session_decline_escape_and_open_error_keep_current_state() {
    let scratch = Scratch::new("previous-declined");
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(
        &mut boot,
        vec![text("Original reply."), text("Current reply.")],
        allow_bash(),
        None,
    );
    shell.workspace = scratch.0.clone();
    shell.session_data = Some(scratch.0.join("data"));
    assert!(shell.clear("/clear".into()));
    let previous = shell.session.clone();
    shell.prompt("Original.");
    assert!(shell.clear("/clear".into()));
    let work = "synthetic-work-key";
    shell
        .conversation
        .use_saved_account(saved_account("work", work));
    shell.prompt("Current.");
    shell.key(Key::BackTab);
    let current = shell.session.clone();
    let history = shell.conversation.history().to_vec();
    assert!(!history.is_empty());
    let permissions = record.judgement.lock().unwrap().clone();
    let transcript = shell.transcript.clone();
    let queue = Queue::from([Effect::Submit("B".into()), Effect::Submit("C".into())]);
    let busy = |id: &str| {
        sessions::refused(&crate::application::session::Refusal::Busy {
            id: id.into(),
            pid: std::process::id(),
        })
    };
    let open = |id: &str| {
        sessions::open_in(
            Some(scratch.0.join("data")),
            &cli::Reopen::Resume(id.into()),
            Entrypoint::Shell,
            true,
            &scratch.0,
            None,
        )
    };
    for answer in ["\r", "\x1b", ""] {
        shell.enter("/rewind");
        shell.key(Key::Home);
        shell.queue = queue.clone();
        let locked = answer.is_empty().then(|| open(&previous).unwrap());
        assert_eq!(record.provider.keys(), [ANTHROPIC_KEY, work]);
        assert_eq!(resume_previous(&mut shell, answer), locked.is_some());
        let mut expected = transcript.clone();
        if locked.is_some() {
            expected.push(Entry::Notice(busy(&previous)));
        } else {
            assert_eq!(open(&previous).unwrap().id, previous);
        }
        assert_eq!(shell.session, current);
        assert_eq!(shell.conversation.previous.as_ref(), Some(&previous));
        assert_eq!(shell.conversation.history(), history);
        assert_eq!(shell.queue, queue);
        assert_eq!(shell.transcript, expected);
        assert_eq!(*record.judgement.lock().unwrap(), permissions);
        assert_eq!(shell.conversation.mode(), Mode::AcceptEdits);
        assert_eq!(record.provider.keys(), [ANTHROPIC_KEY, work]);
        assert!(shell.composer.draft().is_empty());
        assert_eq!(open(&current).err(), Some(busy(&current)));
        shell.queue.clear();
    }
}

#[test]
fn previous_session_history_waits_for_consent_and_a_new_prompt() {
    for (answer, proceed) in [("\r", false), ("\x1b[A\r", true)] {
        let scratch = Scratch::new("previous-waiting-transfer");
        let mut boot = Boot::default();
        let source = anthropic().shared();
        let (mut target, release) = openai().gated(&["Reply to B."]);
        // B is long enough to name its Session (title-cadence-120x40.json, short-alone). Its
        // title request stays open, so C sends none.
        let b = "Bravo topic.";
        let _title = target.hold_prompt(&format!(
            "Name this conversation in a few words in the user's language. \
             Return only a JSON object with a single string field called \"title\".\n\n\
             User prompt:\n{b}"
        ));
        let target = target.shared();
        let mut shell = shell(&mut boot, talk(chat(&[source, target.clone()])).0);
        shell.workspace = scratch.0.clone();
        shell.session_data = Some(scratch.0.join("data"));
        shell.login_recording("anthropic");
        assert!(shell.clear("/clear".into()));
        let previous = shell.session.clone();
        shell.prompt("Original.");
        assert!(shell.clear("/clear".into()));
        let current = shell.session.clone();
        shell.login_recording("openai");
        shell.enter("/model openai::openai-default");
        shell.enter("/rewind");
        shell.key(Key::Home);
        shell.conversation.drawn();
        shell.queue = Queue::from([Effect::Submit(b.into()), Effect::Submit("C".into())]);
        assert!(!shell.conversation.turn_running());
        assert!(target.requests().is_empty());

        // Enter ends a console read. A direct shell.key would skip the end-of-read tick.
        let mut enter = terminal::scripted("\r");
        let mut drawing = Drawing {
            screen: Screen::Classic(0),
            message: None,
            shown: None,
        };
        let (_, effects) = shell
            .read_effects(&mut enter, &mut drawing, &mut false)
            .unwrap()
            .unwrap();
        assert!(enter.read_complete());
        let [Effect::Resume(source @ Resume::Previous(_))] = effects.as_slice() else {
            panic!("expected previous Session, got {effects:?}");
        };
        // Queued prompts run in order (fixtures/sessions/waiting-prompts-120x40.json,
        // q-text-only). The tick starts B in the current Session before the question.
        assert!(shell.conversation.turn_running());
        // B and its title belong to the fresh Session after /clear. Neither
        // request may carry the previous Session's history before consent.
        shell.wait(|_| target.requests().len() >= 2);
        let before = target.requests();
        assert_eq!(before.len(), 2);
        assert!(before.iter().any(|r| r.messages == [user(b)]));
        let is_title = |messages: &[Message], prompt: &str| matches!(messages, [Message::User(text)] if text.contains("title") && text.contains(prompt) && !text.contains("Original."));
        assert!(before.iter().any(|r| is_title(&r.messages, b)));

        let mut console = terminal::scripted(answer);
        let switched = shell
            .resume(source.clone(), &mut console, &mut drawing)
            .unwrap();
        assert_eq!(console.input_frame, 2);
        assert_eq!(switched, proceed);
        assert_eq!(target.requests(), before);
        if !proceed {
            assert_eq!(shell.session, current);
            assert_eq!(waiting_prompts(&shell.queue), [draft::Draft::from("C")]);
            assert!(shell.composer.draft().is_empty());
            drop(release);
            shell.wait(|s| s.queue.is_empty() && !s.conversation.turn_running());
            shell.wait(|_| target.requests().len() >= 3);
            let requests = target.requests();
            assert_eq!(requests.len(), 3);
            assert_eq!(
                requests[2].messages,
                [user(b), assistant("Reply to B."), user("C")]
            );
            continue;
        }

        assert_eq!(shell.session, previous);
        assert!(shell.queue.is_empty());
        assert_eq!(shell.composer.draft().text(), "C");
        drop(release);
        shell.wait(|s| !s.conversation.turn_running());
        assert_eq!(target.requests(), before);

        shell.key(Key::Enter);
        shell.wait(|s| !s.conversation.turn_running());
        let requests = target.requests();
        // C in a reopened Session has no title request.
        assert_eq!(requests.len(), 3);
        assert_eq!(
            requests[2].messages,
            [
                user("Original."),
                Message::AssistantBlocks(text("Anthropic reply 1.")),
                user("C")
            ]
        );
    }
}

#[test]
fn waiting_previous_session_restores_draft() {
    let scratch = Scratch::new("waiting-previous");
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, vec![text("Done.")], allow_bash(), None);
    shell.workspace = scratch.0.clone();
    shell.session_data = Some(scratch.0.join("data"));
    assert!(shell.clear("/clear".into()));
    shell.prompt("Original");
    let original = shell.session.clone();
    assert!(shell.clear("/clear".into()));
    shell.enter("/rewind");
    shell
        .queue
        .extend([Effect::Submit("B".into()), Effect::Submit("C".into())]);
    shell.key(Key::Home);
    approve_previous(&mut shell);
    assert_eq!(shell.session, original);
    assert_eq!(shell.composer.draft().text(), "B\nC");
    assert!(shell.queue.is_empty());
}

#[test]
fn waiting_older_prompts_keep_their_text() {
    let provider = anthropic().shared();
    let mut chat = chat(&[provider]);
    chat.login("anthropic").unwrap();
    chat.restore(vec![user("old"), user("also old")]);
    assert_eq!(
        chat.submit("new").unwrap().messages(),
        [user("old"), user("also old"), user("new")]
    );
    chat.finish_with(Vec::new());
    let batch = crate::application::chat::replacement(&["B".to_owned()], true);
    assert_eq!(
        chat.submit_message(batch.clone(), &Default::default())
            .unwrap()
            .messages(),
        [user("old"), user("also old"), user("new\n"), batch]
    );
}

#[test]
fn waiting_classic_shows_queue() {
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, vec![], allow_bash(), None);
    shell.queue.push_back(Effect::Submit("B".into()));
    let classic = |s: &Shell| view::classic_frame(WIDTH, HEIGHT, &s.frame(None, WIDTH, HEIGHT).1);
    let rows = classic(&shell);
    assert!(rows.iter().any(|r| r == "❯ B"));
    assert!(rows.iter().any(|r| r.contains("Queued")));
    let mut boot = Boot::default();
    let mut shell = permission_shell(&mut boot);
    shell.queue.push_back(Effect::Submit("B".into()));
    assert!(classic(&shell).iter().any(|r| r == "❯ B"));
}

#[test]
fn waiting_usage_needs_a_frame() {
    for key in [Key::Esc, Key::CtrlC] {
        let mut boot = Boot::default();
        let (mut shell, _) = tool_shell(&mut boot, vec![], allow_bash(), None);
        shell.enter("/cost");
        shell.key(Key::Enter);
        shell.key(Key::Char('1'));
        assert!(shell.conversation.undrawn_prompt());
        let rows = shell.screen();
        assert!(rows.iter().any(|r| r == "  ←/→ to switch · Esc to close"));
        if key == Key::CtrlC {
            shell.key(key);
            assert!(shell
                .screen()
                .contains(&"  Press Ctrl-C again to close".into()));
        }
        shell.key(key);
        assert!(!shell.conversation.modal());
    }
}

#[test]
fn waiting_usage_is_a_snapshot() {
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(&mut boot, vec![text("Done.")], allow_bash(), None);
    shell.prompt("A");
    shell.enter("/cost");
    let rows = shell.screen();
    shell.conversation.drawn();
    shell.key(Key::Right);
    assert_ne!(shell.screen(), rows);
    shell.key(Key::Left);
    assert_eq!(shell.screen(), rows);
    assert!(rows.iter().any(
        |row| row.starts_with("  anthropic-default:     ") && row.contains("0 input, 0 output")
    ));
}

/// A journal that holds a chosen record until the test lets it go, as a slow disk holds the
/// first record's lock file and its sync. It gives up after a while, so that a shell that waits for
/// it on its input step fails the test rather than hanging it.
struct HeldJournal {
    hold_at: usize,
    entered: Sender<()>,
    release: Option<std::sync::mpsc::Receiver<()>>,
    records: Arc<Mutex<Vec<Record>>>,
    gave_up: Arc<std::sync::atomic::AtomicBool>,
}

impl crate::application::session::Journal for HeldJournal {
    fn append(&mut self, record: &Record) -> Result<(), String> {
        if let Some(release) = self
            .release
            .take_if(|_| self.records.lock().unwrap().len() == self.hold_at)
        {
            let _ = self.entered.send(());
            if release.recv_timeout(Duration::from_secs(5)).is_err() {
                self.gave_up
                    .store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }
        self.records.lock().unwrap().push(record.clone());
        Ok(())
    }
}

/// Wave 9 report, finding 1c (lane TIP-tools, evidence d516ab80-a258-475f-9de5-64206e1b7912,
/// read-outside-digit-3, step p1-enter): Ryuzi drew nothing for 400 ms after a Session's first
/// Enter while its journal took the lock and synced it. The comparator draws the prompt and its
/// spinner at once (fixtures/settings/webfetch-read-ask-prompt-120x40.json and
/// authorization/read-outside-prompt-120x40.json, step p1-enter), so Enter draws them before the
/// journal records the prompt, and the request waits for the record: a prompt the journal has not
/// recorded is not sent (ADR 0010, part 4).
#[test]
fn the_first_enter_draws_the_prompt_before_the_journal_records_it() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, vec![text("Done.")], allow_bash(), None);
    let (entered, writing) = std::sync::mpsc::channel();
    let (release, held) = std::sync::mpsc::channel();
    let journal = HeldJournal {
        hold_at: 0,
        entered,
        release: Some(held),
        records: Arc::default(),
        gave_up: Arc::default(),
    };
    let (records, gave_up) = (journal.records.clone(), journal.gave_up.clone());
    shell.transcript = shell
        .conversation
        .open_journal(Recorder::new(Box::new(journal)), &Reopened::default());
    shell.enter("Say done.");
    assert!(
        !gave_up.load(std::sync::atomic::Ordering::SeqCst),
        "Enter waited for the journal before the frame"
    );
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Say done.");
    assert!(screen[34].ends_with(" Working…"), "{:?}", screen[34]);
    // The request waits for the prompt's record, which the journal is writing now.
    writing
        .recv_timeout(Duration::from_secs(10))
        .expect("the journal records the prompt");
    assert!(
        record.provider.requests().is_empty(),
        "nothing is sent before the prompt is recorded"
    );
    release.send(()).unwrap();
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(shell.screen()[8], "● Done.");
    assert_eq!(record.provider.requests().len(), 1);
    // The prompt's record names the Model the shell sent it to.
    assert_eq!(records.lock().unwrap()[0], routed("Say done."));
    assert!(!gave_up.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn withdrawal_keeps_reading_while_the_first_record_is_held() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, vec![text("Done.")], allow_bash(), None);
    let (entered, writing) = std::sync::mpsc::channel();
    let (release, held) = std::sync::mpsc::channel();
    let journal = HeldJournal {
        hold_at: 0,
        entered,
        release: Some(held),
        records: Arc::default(),
        gave_up: Arc::default(),
    };
    let gave_up = journal.gave_up.clone();
    shell
        .conversation
        .open_journal(Recorder::new(Box::new(journal)), &Reopened::default());
    shell.enter("Held");
    writing.recv_timeout(Duration::from_secs(10)).unwrap();
    shell.key(Key::Esc);
    shell.tick(Instant::now());
    shell.key(Key::Char('x'));
    assert_eq!(shell.composer.draft().text(), "x");
    assert!(shell.conversation.busy());
    assert!(!gave_up.load(std::sync::atomic::Ordering::SeqCst));
    release.send(()).unwrap();
    shell.wait(|s| !s.conversation.busy());
    assert_eq!(shell.composer.draft().text(), "x");
    assert!(shell.transcript.is_empty());
    assert!(record.provider.requests().is_empty());
}

/// A journal whose first record fails, as on a full disk, and whose later records are kept.
#[derive(Default)]
struct FullOnce {
    failed: bool,
}

impl crate::application::session::Journal for FullOnce {
    fn append(&mut self, _: &Record) -> Result<(), String> {
        match std::mem::replace(&mut self.failed, true) {
            false => Err("the disk is full".into()),
            true => Ok(()),
        }
    }
}

/// A prompt the journal cannot record is not sent: the row under it says why, the Session drops
/// it, and the composer takes the next prompt (ADR 0010, part 4).
#[test]
fn a_prompt_the_journal_cannot_record_is_not_sent() {
    let mut boot = Boot::default();
    let (mut shell, record) = tool_shell(&mut boot, vec![text("Done.")], allow_bash(), None);
    shell.transcript = shell.conversation.open_journal(
        Recorder::new(Box::<FullOnce>::default()),
        &Reopened::default(),
    );
    shell.enter("Say done.");
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Say done.");
    assert_eq!(
        screen[7],
        "  ⎿ \u{a0}The Session could not be recorded: the disk is full"
    );
    assert!(record.provider.requests().is_empty(), "nothing is sent");
    shell.prompt("Say again.");
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].messages, [user("Say again.")]);
}

/// The Overwrite prompt of existing.txt: its preview a line diff against the file on disk.
#[cfg(windows)]
fn overwrite_prompt() -> Vec<String> {
    file_prompt(
        "Overwrite file",
        "existing.txt",
        &["  1 -old line", "  1 +new line"],
        "Do you want to overwrite existing.txt?",
        &["Yes", &format!("{ACCEPT_EDITS} (shift+tab)"), "No"],
        0,
    )
}

/// The rows a rejected Write of existing.txt leaves: its call, the rejection and the content it
/// would have written, numbered.
#[cfg(windows)]
const REJECTED_WRITE: [&str; 3] = [
    "● Write(existing.txt)",
    "  ⎿ \u{a0}Rejected write to existing.txt",
    "      1 new line",
];

/// fixtures/authorization/edit-write-remaining-120x40.json, steps 0 to 2: the Read runs and
/// collapses to 'Read 1 file' above the Write's row; a Write over an existing file asks with its
/// title, the file, the line diff against the file on disk and the question naming the file. Esc,
/// and No on the same prompt, reject the write alike: the call's row, 'Rejected write to …' and
/// the content it would have written, the file unchanged, nothing sent until the next prompt,
/// which carries the rejection, the interruption and the prompt.
#[test]
#[cfg(windows)]
fn an_overwrite_asks_with_its_diff_and_esc_or_no_reject_it() {
    let mut boot = Boot::default();
    let path = r"D:\p\ws\existing.txt";
    let first = write_call("toolu_c08_090352", path, "new line\n");
    let turns = vec![
        vec![read_call("toolu_c08_090351", path)],
        vec![first.clone()],
        vec![write_call("toolu_c08_090353", path, "new line\n")],
    ];
    let (mut shell, record) = edit_shell(&mut boot, turns);
    shell.enter("Replace the old line.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Replace the old line.");
    assert_eq!(screen[8], "  Read 1 file");
    assert_blinking(&screen[10], "Write(existing.txt)");
    assert!(screen[11..25].iter().all(String::is_empty), "{screen:#?}");
    assert_eq!(screen[25..], overwrite_prompt());

    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[10..=12], REJECTED_WRITE);
    assert!(screen[13].is_empty());
    assert_eq!(record.file(path).as_deref(), Some("old line\n"));
    assert_eq!(record.provider.requests().len(), 2, "nothing is sent");

    shell.enter("Try again.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    for key in [Key::Down, Key::Down, Key::Enter] {
        shell.key(key);
    }
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[14], "❯ Try again.");
    assert_eq!(screen[16..=18], REJECTED_WRITE);
    assert_eq!(record.file(path).as_deref(), Some("old line\n"));
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(
        requests[2].messages[3..],
        [
            Message::AssistantBlocks(vec![first]),
            Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::not_run("toolu_c08_090352", REJECTION)),
                Content::Text("[Request interrupted by user for tool use]\n".into()),
            ]),
            user("Try again."),
        ]
    );
}

/// fixtures/authorization/edit-write-remaining-120x40.json, steps 3 to 5: a Write of a new file
/// outside the workspace asks. Its row names the file under '~', the prompt's header from the
/// workspace; the preview numbers the content; choice 2 adds a session grant for the file's
/// folder to the switch to acceptEdits, its label breaking after 'Yes, and' with its second row
/// six cells in. Esc rejects it and nothing is made.
#[test]
#[cfg(windows)]
fn a_write_outside_asks_to_create_it_with_a_grant_for_its_folder() {
    let mut boot = Boot::default();
    let path = r"D:\p\outside\new.txt";
    let turns = vec![vec![write_call("toolu_c08_090354", path, "outside note\n")]];
    let (mut shell, record) = edit_shell(&mut boot, turns);
    let grant =
        format!("{ACCEPT_EDITS}; Yes, and\nalways allow access to D:\\p\\outside for this session (shift+tab)");
    let prompt = |focus| {
        file_prompt(
            "Create file",
            r"..\outside\new.txt",
            &["  1 outside note"],
            "Do you want to create new.txt?",
            &["Yes", &grant, "No"],
            focus,
        )
    };
    shell.enter("Write outside.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let screen = shell.screen();
    assert_blinking(&screen[8], r"Write(~\outside\new.txt)");
    assert_eq!(screen[25..], prompt(0));
    for (key, focus) in [(Key::Down, 1), (Key::Down, 2), (Key::Up, 1), (Key::Up, 0)] {
        shell.key(key);
        assert_eq!(shell.screen()[25..], prompt(focus));
    }

    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(
        shell.screen()[8..=10],
        [
            r"● Write(~\outside\new.txt)",
            "  ⎿ \u{a0}Rejected write to ~\\outside\\new.txt",
            "      1 outside note",
        ]
    );
    assert_eq!(record.file(path), None, "nothing is made");
}

/// fixtures/settings/add-dir-120x40-and-print.json, writeOutsideAddedDir: in acceptEdits, a Write
/// outside the working directories asks with choice 2 the session grant for its folder alone,
/// with the Shift+Tab shortcut.
#[test]
#[cfg(windows)]
fn a_write_outside_in_accept_edits_offers_its_folder_for_the_session() {
    let mut boot = Boot::default();
    let path = r"D:\p\extraB\note.txt";
    let turns = vec![vec![write_call("toolu_c09_000005", path, "c09 note\n")]];
    let launch = permission::Launch {
        mode: Some(permission::Mode::AcceptEdits),
        ..permission::Launch::default()
    };
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        turns,
        Policy::new(&launch, &[], true),
        None,
        read_places(),
        edit_files(),
    );
    shell.enter("Write note B.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let expected = file_prompt(
        "Create file",
        r"..\extraB\note.txt",
        &["  1 c09 note"],
        "Do you want to create note.txt?",
        &[
            "Yes",
            r"Yes, and always allow access to D:\p\extraB for this session (shift+tab)",
            "No",
        ],
        0,
    );
    let screen = shell.screen();
    assert_blinking(&screen[8], r"Write(~\extraB\note.txt)");
    assert_eq!(screen[screen.len() - expected.len()..], expected);
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(
        shell.screen()[9],
        "  ⎿ \u{a0}Rejected write to ~\\extraB\\note.txt"
    );
    assert_eq!(record.file(path), None, "nothing is made");
}

/// fixtures/authorization/edit-write-remaining-120x40.json, steps 6 and 7: an Edit of a file the
/// Session never read asks as any edit, with no read-first error: 'Edit file', the file, the line
/// diff and the question. Esc leaves 'Rejected update to …' and the diff, the file unchanged.
#[test]
#[cfg(windows)]
fn an_edit_of_an_unread_file_asks_with_its_diff() {
    let mut boot = Boot::default();
    let path = r"D:\p\ws\unread.txt";
    let edit = edit_call("toolu_c08_090355", path, "unread line", "edited line", None);
    let (mut shell, record) = edit_shell(&mut boot, vec![vec![edit]]);
    shell.enter("Edit the unread file.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let screen = shell.screen();
    assert_blinking(&screen[8], "Update(unread.txt)");
    assert_eq!(
        screen[25..],
        file_prompt(
            "Edit file",
            "unread.txt",
            &[" 1 -unread line", " 1 +edited line"],
            "Do you want to make this edit to unread.txt?",
            &["Yes", &format!("{ACCEPT_EDITS} (shift+tab)"), "No"],
            0,
        )
    );

    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(
        shell.screen()[8..=11],
        [
            "● Update(unread.txt)",
            "  ⎿ \u{a0}Rejected update to unread.txt",
            "      1 -unread line",
            "      1 +edited line",
        ]
    );
    assert_eq!(record.file(path).as_deref(), Some("unread line\n"));
}

/// An Edit result's rows draw a line past 2,000 UTF-16 units as the comparator's Edit renderer
/// cuts it (chunk-8330a729.js `dEt` and `G$t`): its first 2,000 units and ' … [+N chars]', under
/// a rejected update and under a made one.
#[test]
#[cfg(windows)]
fn an_edit_results_long_line_is_cut_with_its_marker() {
    let mut boot = Boot::default();
    let path = r"D:\p\ws\existing.txt";
    let long = "x".repeat(2003);
    let turns = vec![
        vec![edit_call("toolu_f02_067001", path, "old line", &long, None)],
        vec![edit_call("toolu_f02_067002", path, "old line", &long, None)],
        text("Edited."),
    ];
    let (mut shell, record) = edit_shell(&mut boot, turns);
    shell.enter("Edit it.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    shell.enter("Edit it again.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    let rows = |result: &str| {
        vec![
            "● Update(existing.txt)".to_owned(),
            format!("  ⎿ \u{a0}{result}"),
            "      1 -old line".to_owned(),
            format!("      1 +{} … [+3 chars]", "x".repeat(2000)),
        ]
    };
    let drawn: Vec<Vec<String>> = shell
        .transcript
        .iter()
        .filter_map(|entry| match entry {
            Entry::Rows(rows) | Entry::SuccessfulCall(rows) | Entry::FileChange { rows, .. }
                if rows
                    .first()
                    .is_some_and(|first| first == "● Update(existing.txt)") =>
            {
                Some(rows.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        drawn,
        [
            rows("Rejected update to existing.txt"),
            rows("Added 1 line, removed 1 line")
        ]
    );
    assert_eq!(record.file(path), Some(format!("{long}\n")));
}

/// The error is measured in authorization/notebook-edit-write-tools-print.json, call 1.
/// The comparator's interactive row was not measured.
#[test]
#[cfg(windows)]
fn edit_notebook_fails_without_a_permission_prompt() {
    let mut boot = Boot::default();
    let path = r"D:\p\ws\nb.ipynb";
    let original = r#"{"cells":[{"cell_type":"code","id":"c1","source":"alpha"}]}"#;
    let turns = vec![
        vec![edit_call("e", path, "alpha", "beta", None)],
        text("Edit failed."),
    ];
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        turns,
        Policy::default(),
        None,
        read_places(),
        vec![(path.into(), original.as_bytes().to_vec())],
    );
    shell.enter("Edit cell c1.");
    shell.wait(|shell| !shell.conversation.busy() || shell.conversation.panel(WIDTH).is_some());
    assert!(shell.conversation.panel(WIDTH).is_none());
    assert_eq!(record.file(path).as_deref(), Some(original));
    assert_eq!(
        record.provider.requests()[1].messages.last().unwrap(),
        &Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
            "e",
            "<tool_use_error>File is a Jupyter Notebook. Use the NotebookEdit to edit this \
             file.</tool_use_error>",
        ))])
    );
}

/// fixtures/authorization/edit-write-remaining-120x40.json, step 8: an Edit whose old_string
/// equals its new_string fails its input check before the permission check, and MultiEdit is no
/// tool of this build: neither asks. The Edit draws its row and "Couldn't edit file"; the
/// MultiEdit error follows with no row of its own and no blank row before it.
#[test]
#[cfg(windows)]
fn an_edit_that_changes_nothing_and_multi_edit_fail_without_a_prompt() {
    let mut boot = Boot::default();
    let path = r"D:\p\ws\same.txt";
    let multi = tool_call(
        "toolu_c08_090358",
        "MultiEdit",
        serde_json::json!({"file_path": path, "edits": [{"old_string": "same line", "new_string": "multi line"}]}),
    );
    let turns = vec![
        vec![read_call("toolu_c08_090356", path)],
        vec![edit_call(
            "toolu_c08_090357",
            path,
            "same line",
            "same line",
            None,
        )],
        vec![multi],
        text("Edits done."),
    ];
    let (mut shell, record) = edit_shell(&mut boot, turns);
    shell.prompt("Edit the same file.");
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Edit the same file.");
    assert_eq!(
        screen[8..=14],
        [
            "  Read 1 file",
            "",
            "● Update(same.txt)",
            "  ⎿ \u{a0}Couldn't edit file",
            "  ⎿ \u{a0}Error: No such tool available: MultiEdit",
            "",
            "● Edits done.",
        ]
    );
    let requests = record.provider.requests();
    let last = |index: usize| requests[index].messages.last().unwrap().clone();
    assert_eq!(
        last(2),
        Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
            "toolu_c08_090357",
            "<tool_use_error>No changes to make: old_string and new_string are exactly the \
             same.</tool_use_error>",
        ))])
    );
    assert_eq!(
        last(3),
        Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
            "toolu_c08_090358",
            "<tool_use_error>Error: No such tool available: MultiEdit</tool_use_error>",
        ))])
    );
    assert_eq!(record.file(path).as_deref(), Some("same line\n"));
}

/// The error of a tool this build lacks joins the rows of a successful Write before it, as it
/// joins a failed Edit's above, with no blank row between them.
#[test]
#[cfg(windows)]
fn multi_edit_after_a_write_joins_its_rows() {
    let mut boot = Boot::default();
    let path = r"D:\p\ws\new.txt";
    let multi = tool_call(
        "multi",
        "MultiEdit",
        serde_json::json!({"file_path": path, "edits": [{"old_string": "new line", "new_string": "multi line"}]}),
    );
    let turns = vec![
        vec![write_call("write", path, "new line\n")],
        vec![multi],
        text("Edits done."),
    ];
    let mut policy = Policy::default();
    policy.mode = permission::Mode::AcceptEdits;
    let (mut shell, _) = tool_shell_in(&mut boot, turns, policy, None, read_places(), Vec::new());
    shell.prompt("Write a new file.");
    let screen = shell.screen();
    assert_eq!(
        screen[8..=13],
        [
            "● Write(new.txt)",
            "  ⎿ \u{a0}Wrote 1 line to new.txt",
            "      1 new line",
            "  ⎿ \u{a0}Error: No such tool available: MultiEdit",
            "",
            "● Edits done.",
        ],
        "{screen:#?}"
    );
}

/// An Edit of a file that does not exist fails before any prompt and draws 'File not found'
/// under its row (static reading of the comparator's bundle, chunk-2b7sfn90.js; no fixture
/// measures the row).
#[test]
#[cfg(windows)]
fn an_edit_of_a_missing_file_draws_file_not_found() {
    let mut boot = Boot::default();
    let path = r"D:\p\ws\missing.txt";
    let turns = vec![
        vec![edit_call("toolu_p22_000001", path, "x", "y", None)],
        text("Edit failed."),
    ];
    let (mut shell, record) = edit_shell(&mut boot, turns);
    shell.prompt("Edit a missing file.");
    let screen = shell.screen();
    assert_eq!(
        screen[8..=11],
        [
            "● Update(missing.txt)",
            "  ⎿ \u{a0}File not found",
            "",
            "● Edit failed.",
        ]
    );
    let requests = record.provider.requests();
    assert_eq!(
        requests[1].messages.last().unwrap().clone(),
        Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
            "toolu_p22_000001",
            "<tool_use_error>File does not exist. Note: your current working directory is \
             D:\\p\\ws.</tool_use_error>",
        ))])
    );
    assert_eq!(record.file(path), None);
}

/// The rows of input checks that fail before any prompt, as the comparator drew them in the
/// default mode outside any fixture (evidence 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc, case
/// refusal-rows, two runs per side): an Edit of a missing file draws 'File not found'; a Write and
/// an Edit of a file outside the working directories that the Session never read are refused, the
/// Write drawing "Couldn't write file" and the Edit 'File must be read first'.
#[test]
#[cfg(windows)]
fn an_unread_file_outside_draws_its_refusal_rows() {
    let mut boot = Boot::default();
    let (missing, outside) = (r"D:\p\ws\zz-missing.txt", r"D:\p\outside\old.txt");
    let turns = vec![
        vec![edit_call("toolu_p22f_000021", missing, "x", "y", None)],
        vec![write_call("toolu_p22f_000022", outside, "new line\n")],
        vec![edit_call(
            "toolu_p22f_000023",
            outside,
            "old line",
            "new line",
            None,
        )],
        text("Stopped."),
    ];
    let mut files = edit_files();
    files.push((PathBuf::from(outside), b"old line\n".to_vec()));
    let (mut shell, record) = tool_shell_in(
        &mut boot,
        turns,
        Policy::default(),
        None,
        read_places(),
        files,
    );
    shell.prompt("Change it.");
    let screen = shell.screen();
    assert_eq!(
        screen[8..=17],
        [
            "● Update(zz-missing.txt)",
            "  ⎿ \u{a0}File not found",
            "",
            r"● Write(~\outside\old.txt)",
            "  ⎿ \u{a0}Couldn't write file",
            "",
            r"● Update(~\outside\old.txt)",
            "  ⎿ \u{a0}File must be read first",
            "",
            "● Stopped.",
        ]
    );
    let requests = record.provider.requests();
    let not_read = "<tool_use_error>File has not been read yet. Read it first before writing to \
                    it.</tool_use_error>";
    for (index, id) in [(2, "toolu_p22f_000022"), (3, "toolu_p22f_000023")] {
        assert_eq!(
            requests[index].messages.last().unwrap().clone(),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(id, not_read))])
        );
    }
    assert_eq!(record.file(outside).as_deref(), Some("old line\n"));
}

/// A Write over a workspace file the Session never read asks with the Overwrite prompt and its
/// diff, and Yes writes it, drawing the Edit-style summary, as the comparator does in the default
/// mode (evidence 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc, case unread-overwrite, two runs per side).
#[test]
#[cfg(windows)]
fn yes_on_an_overwrite_of_an_unread_file_writes_it() {
    let mut boot = Boot::default();
    let path = r"D:\p\ws\unread.txt";
    let turns = vec![
        vec![write_call("toolu_p22f_000024", path, "unread replaced\n")],
        text("Write done."),
    ];
    let (mut shell, record) = edit_shell(&mut boot, turns);
    shell.enter("Change it.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let screen = shell.screen();
    assert_blinking(&screen[8], "Write(unread.txt)");
    assert_eq!(
        screen[25..],
        file_prompt(
            "Overwrite file",
            "unread.txt",
            &["  1 -unread line", "  1 +unread replaced"],
            "Do you want to overwrite unread.txt?",
            &["Yes", &format!("{ACCEPT_EDITS} (shift+tab)"), "No"],
            0,
        )
    );
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(
        shell.screen()[8..=13],
        [
            "● Write(unread.txt)",
            "  ⎿ \u{a0}Added 1 line, removed 1 line",
            "      1 -unread line",
            "      1 +unread replaced",
            "",
            "● Write done.",
        ]
    );
    let requests = record.provider.requests();
    assert_eq!(
        requests[1].messages.last().unwrap().clone(),
        Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
            "toolu_p22f_000024",
            "The file D:\\p\\ws\\unread.txt has been updated successfully. (file state is current \
             in your context — no need to Read it back)",
            None,
        ))])
    );
    assert_eq!(record.file(path).as_deref(), Some("unread replaced\n"));
}

/// Lines `first` to `last` of a long file, '{prefix} {n}' each, LF line ends.
#[cfg(windows)]
fn numbered_lines(prefix: &str, first: usize, last: usize) -> String {
    (first..=last).map(|n| format!("{prefix} {n}\n")).collect()
}

/// The long files of evidence a703ae8a-1015-41a4-8a0f-2d7f964fc76e, beside [`edit_files`]:
/// edit.txt and over.txt of 60 lines each.
#[cfg(windows)]
fn long_shell(boot: &mut Boot, turns: Vec<Vec<Content>>) -> (Shell<'_>, ToolRecord) {
    let mut files = edit_files();
    for (name, prefix) in [("edit.txt", "edit line"), ("over.txt", "old line")] {
        let text = numbered_lines(prefix, 1, 60);
        files.push((Path::new(r"D:\p\ws").join(name), text.into_bytes()));
    }
    tool_shell_in(boot, turns, Policy::default(), None, read_places(), files)
}

/// The Edit of edit.txt that replaces its lines 5 to 44 'edit line {n}' with 'edited line {n}'.
#[cfg(windows)]
fn long_edit(id: &str) -> Content {
    let block = |prefix: &str| {
        (5..=44)
            .map(|n| format!("{prefix} {n}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    edit_call(
        id,
        r"D:\p\ws\edit.txt",
        &block("edit line"),
        &block("edited line"),
        None,
    )
}

/// The screen of a file prompt taller than the screen, as the comparator draws it at 120x40: the
/// `preview` rows that fit, then the dashed rule, the question and the choices, and ' ↑ {more}
/// more lines' in place of the blank row above the hint (evidence
/// a703ae8a-1015-41a4-8a0f-2d7f964fc76e, cases long-yes and long-no). The new Write's
/// choice 2 includes '(shift+tab)' (fixtures/authorization/turn-keys-120x40.json,
/// s-bash-during). Yes has focus, so the hint offers ' · Tab to amend' (amend.json).
#[cfg(windows)]
fn long_prompt(preview: Vec<String>, question: &str, more: usize) -> Vec<String> {
    let mut rows = preview;
    rows.extend([
        "╌".repeat(WIDTH),
        String::new(),
        format!(" {question}"),
        " ❯ 1. Yes".to_owned(),
        format!("   2. {ACCEPT_EDITS} (shift+tab)"),
        "   3. No".to_owned(),
        format!(" ↑ {more} more lines"),
        " Esc to cancel · Tab to amend".to_owned(),
    ]);
    rows
}

/// The rows of the transcript entry that starts with `row`.
#[cfg(windows)]
fn entry_rows(shell: &Shell, row: &str) -> Vec<String> {
    shell
        .transcript
        .iter()
        .find_map(|entry| match entry {
            Entry::Rows(rows) | Entry::SuccessfulCall(rows) | Entry::FileChange { rows, .. }
                if rows.first().is_some_and(|first| first == row) =>
            {
                Some(rows.clone())
            }
            _ => None,
        })
        .unwrap_or_default()
}

/// The rows of the Edit of [`long_edit`] under its row: three lines of context, the 40 removed
/// lines, the 40 added ones and three more lines of context, five cells in.
#[cfg(windows)]
fn long_edit_rows() -> Vec<String> {
    let mut rows: Vec<String> = (2..=4)
        .map(|n| format!("     {n:>3}  edit line {n}"))
        .collect();
    rows.extend((5..=44).map(|n| format!("     {n:>3} -edit line {n}")));
    rows.extend((5..=44).map(|n| format!("     {n:>3} +edited line {n}")));
    rows.extend((45..=47).map(|n| format!("     {n:>3}  edit line {n}")));
    rows
}

/// The rows of a 60-line Write under its row: the first ten lines and '… +50 lines'.
#[cfg(windows)]
fn long_write_rows() -> Vec<String> {
    let mut rows: Vec<String> = (1..=10)
        .map(|n| format!("     {n:>3} create line {n}"))
        .collect();
    rows.push("     … +50 lines".to_owned());
    rows
}

/// A prompt taller than the screen keeps its question, choices and hint on the screen: it shows
/// its end, with ' ↑ {n} more lines' counting the rows above the screen, for the Create prompt of a
/// new 60-line file, the Edit prompt of a 40-line edit and the Overwrite prompt of a 60-line file
/// (evidence a703ae8a-1015-41a4-8a0f-2d7f964fc76e, case long-yes, two runs). After Yes, the
/// Write of the new file draws its first ten lines and '… +50 lines'; the Edit and the Overwrite
/// draw every row of their hunks.
#[test]
#[cfg(windows)]
fn a_long_prompt_shows_its_end_and_yes_draws_the_comparators_rows() {
    let mut boot = Boot::default();
    let long = r"D:\p\ws\long.txt";
    let over = r"D:\p\ws\over.txt";
    let turns = vec![
        vec![write_call(
            "toolu_p22g_000001",
            long,
            &numbered_lines("create line", 1, 60),
        )],
        text("Stopped one."),
        vec![long_edit("toolu_p22g_000002")],
        text("Stopped two."),
        vec![write_call(
            "toolu_p22g_000003",
            over,
            &numbered_lines("new line", 1, 60),
        )],
        text("Stopped three."),
    ];
    let (mut shell, record) = long_shell(&mut boot, turns);

    shell.enter("Create it.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let preview = (29..=60)
        .map(|n| format!("  {n} create line {n}"))
        .collect();
    assert_eq!(
        shell.screen(),
        long_prompt(preview, "Do you want to create long.txt?", 33)
    );
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    let mut rows = vec![
        "● Write(long.txt)".to_owned(),
        "  ⎿ \u{a0}Wrote 60 lines to long.txt".to_owned(),
    ];
    rows.extend(long_write_rows());
    rows.extend([String::new(), "● Stopped one.".to_owned()]);
    assert_eq!(shell.screen()[8..=22], rows);
    assert_eq!(
        record.file(long),
        Some(numbered_lines("create line", 1, 60))
    );

    shell.enter("Edit it.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let mut preview: Vec<String> = (16..=44)
        .map(|n| format!(" {n} +edited line {n}"))
        .collect();
    preview.extend((45..=47).map(|n| format!(" {n}  edit line {n}")));
    assert_eq!(
        shell.screen(),
        long_prompt(preview, "Do you want to make this edit to edit.txt?", 59)
    );
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    let mut rows = vec![
        "● Update(edit.txt)".to_owned(),
        "  ⎿ \u{a0}Added 40 lines, removed 40 lines".to_owned(),
    ];
    rows.extend(long_edit_rows());
    assert_eq!(entry_rows(&shell, "● Update(edit.txt)"), rows);

    shell.enter("Overwrite it.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let preview = (29..=60).map(|n| format!("  {n} +new line {n}")).collect();
    assert_eq!(
        shell.screen(),
        long_prompt(preview, "Do you want to overwrite over.txt?", 93)
    );
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    let mut rows = vec![
        "● Write(over.txt)".to_owned(),
        "  ⎿ \u{a0}Added 60 lines, removed 60 lines".to_owned(),
    ];
    rows.extend((1..=60).map(|n| format!("     {n:>3} -old line {n}")));
    rows.extend((1..=60).map(|n| format!("     {n:>3} +new line {n}")));
    assert_eq!(entry_rows(&shell, "● Write(over.txt)"), rows);
    assert_eq!(record.file(over), Some(numbered_lines("new line", 1, 60)));
}

/// Esc on the Create prompt of a new 60-line file draws 'Rejected write to long.txt', its first
/// ten lines and '… +50 lines'; Esc on the Edit prompt of a 40-line edit draws every row of its
/// hunks (evidence a703ae8a-1015-41a4-8a0f-2d7f964fc76e, case long-no, two runs).
#[test]
#[cfg(windows)]
fn a_rejected_long_write_draws_its_first_ten_lines_and_an_edit_every_row() {
    let mut boot = Boot::default();
    let long = r"D:\p\ws\long.txt";
    let turns = vec![
        vec![write_call(
            "toolu_p22g_000011",
            long,
            &numbered_lines("create line", 1, 60),
        )],
        vec![long_edit("toolu_p22g_000012")],
    ];
    let (mut shell, record) = long_shell(&mut boot, turns);
    shell.enter("Create it.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    let mut rows = vec![
        "● Write(long.txt)".to_owned(),
        "  ⎿ \u{a0}Rejected write to long.txt".to_owned(),
    ];
    rows.extend(long_write_rows());
    assert_eq!(shell.screen()[8..=20], rows);
    assert!(shell.screen()[21].is_empty());
    assert_eq!(record.file(long), None, "nothing is made");

    shell.enter("Edit it.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    let mut rows = vec![
        "● Update(edit.txt)".to_owned(),
        "  ⎿ \u{a0}Rejected update to edit.txt".to_owned(),
    ];
    rows.extend(long_edit_rows());
    assert_eq!(entry_rows(&shell, "● Update(edit.txt)"), rows);
    assert_eq!(
        record.file(r"D:\p\ws\edit.txt"),
        Some(numbered_lines("edit line", 1, 60))
    );
}

/// The Edit prompt of the replace_all call of multi.txt: every replaced line in the preview, the
/// removed ones first.
#[cfg(windows)]
fn multi_prompt() -> Vec<String> {
    file_prompt(
        "Edit file",
        "multi.txt",
        &[" 1 -x = 1", " 2 -x = 1", " 1 +x = 2", " 2 +x = 2"],
        "Do you want to make this edit to multi.txt?",
        &["Yes", &format!("{ACCEPT_EDITS} (shift+tab)"), "No"],
        0,
    )
}

/// fixtures/authorization/write-over-and-edit-failures-120x40.json: Yes on the Overwrite prompt
/// writes the file and draws the Edit-style summary with the diff. A missing old_string and a
/// non-unique one without replace_all fail before any prompt, each drawing "Couldn't edit file";
/// the replace_all Edit asks with both removed lines, then both added lines, and Yes draws its
/// summary. The results reach the next requests with the comparator's texts.
#[test]
#[cfg(windows)]
fn yes_on_an_overwrite_and_a_replace_all_edit_draws_their_diffs() {
    let mut boot = Boot::default();
    let (existing, multi) = (r"D:\p\ws\existing.txt", r"D:\p\ws\multi.txt");
    let turns = vec![
        vec![read_call("toolu_c08_081401", existing)],
        vec![write_call("toolu_c08_081402", existing, "new line\n")],
        text("Write done."),
        vec![read_call("toolu_c08_081403", multi)],
        vec![edit_call(
            "toolu_c08_081404",
            multi,
            "absent text",
            "y = 2",
            None,
        )],
        vec![edit_call("toolu_c08_081405", multi, "x = 1", "x = 2", None)],
        vec![edit_call(
            "toolu_c08_081406",
            multi,
            "x = 1",
            "x = 2",
            Some(true),
        )],
        text("Edits done."),
    ];
    let (mut shell, record) = edit_shell(&mut boot, turns);
    shell.enter("Replace the old line.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let screen = shell.screen();
    assert_blinking(&screen[10], "Write(existing.txt)");
    assert_eq!(screen[25..], overwrite_prompt());
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    let written = [
        "● Write(existing.txt)",
        "  ⎿ \u{a0}Added 1 line, removed 1 line",
        "      1 -old line",
        "      1 +new line",
        "",
        "● Write done.",
    ];
    let screen = shell.screen();
    assert_eq!(screen[10..=15], written);
    assert!(screen[17].starts_with("✻ Worked for "), "{:?}", screen[17]);
    assert_eq!(record.file(existing).as_deref(), Some("new line\n"));

    shell.enter("Fix the x lines.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let failed = [
        "● Update(multi.txt)",
        "  ⎿ \u{a0}Couldn't edit file",
        "",
        "● Update(multi.txt)",
        "  ⎿ \u{a0}Couldn't edit file",
    ];
    let screen = shell.screen();
    assert_eq!(screen[2..=7], written);
    assert_eq!(screen[11], "❯ Fix the x lines.");
    assert_eq!(screen[13], "  Read 1 file");
    assert_eq!(screen[15..=19], failed);
    assert_blinking(&screen[21], "Update(multi.txt)");
    assert_eq!(screen[23..], multi_prompt());
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[15], "❯ Fix the x lines.");
    assert_eq!(screen[19..=23], failed);
    assert_eq!(
        screen[25..=32],
        [
            "● Update(multi.txt)",
            "  ⎿ \u{a0}Added 2 lines, removed 2 lines",
            "      1 -x = 1",
            "      2 -x = 1",
            "      1 +x = 2",
            "      2 +x = 2",
            "",
            "● Edits done.",
        ]
    );
    assert_eq!(record.file(multi).as_deref(), Some("x = 2\nx = 2\n"));

    // The fixture's expected.toolResults.
    let current = " (file state is current in your context — no need to Read it back)";
    let sent: Vec<ToolResult> = record
        .provider
        .requests()
        .iter()
        .filter_map(|request| match request.messages.last() {
            Some(Message::UserBlocks(blocks)) => match blocks.first() {
                Some(Content::ToolResult(result)) => Some(result.clone()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    let content = |id: &str| {
        let result = sent.iter().find(|result| result.tool_use_id == id);
        result.map(|result| result.content.clone()).unwrap()
    };
    assert_eq!(
        content("toolu_c08_081402"),
        format!(r"The file D:\p\ws\existing.txt has been updated successfully.{current}")
    );
    assert_eq!(
        content("toolu_c08_081404"),
        "<tool_use_error>String to replace not found in file.\nString: absent \
         text</tool_use_error>"
    );
    assert_eq!(
        content("toolu_c08_081405"),
        "<tool_use_error>Found 2 matches of the string to replace, but replace_all is false. To \
         replace all occurrences, set replace_all to true. To replace only one occurrence, please \
         provide more context to uniquely identify the instance.\nString: x = 1</tool_use_error>"
    );
    assert_eq!(
        content("toolu_c08_081406"),
        format!(
            r"The file D:\p\ws\multi.txt has been updated. All occurrences were successfully replaced.{current}"
        )
    );
}

/// Delivery of the stale-preview rule: a preview that went stale while its prompt was open, measured on the
/// comparator at 120x40 (evidence ff0687ae-07e4-4d0a-95fc-ca48abef8fc2). The file changed on
/// disk after the Overwrite or Edit prompt showed its diff, then Yes. A Write of a file the
/// Session read writes nothing and the model is told to read the file again; a file made while
/// a Create prompt was open, never read, is written over, its rows the diff against what it held
/// (evidence d9f504d6-edd5-4b44-b7e2-e21ae4159e55, and 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc
/// in three runs per side, case stale-write-new). An Edit is made again
/// on what the file holds now: with its old_string gone it writes nothing either, and with it
/// still there the edit is made on the changed file, noting the other changes when the Session
/// had read the file.
#[test]
#[cfg(windows)]
fn a_stale_preview_is_applied_only_where_it_still_applies() {
    let stale = "File content has changed since it was last read. This commonly happens when a \
                 linter or formatter run via Bash rewrites the file. Call Read on this file to \
                 refresh, then retry the edit.";
    let stale_rows = [
        "  ⎿ \u{a0}Error: File content has changed since it was last read. This commonly happens \
         when a linter or formatter run via",
        "     Bash rewrites the file. Call Read on this file to refresh, then retry the edit.",
    ];
    let modified = r"The file D:\p\ws\unread.txt has been updated successfully. (note: the file had been modified on disk since you last read it — the edit applied cleanly, but the file contains other changes not in your context. Read it before edits that depend on surrounding content.)";
    let kept_rows = [
        "  ⎿ \u{a0}Added 1 line, removed 1 line",
        "      1 -unread line",
        "      1 +edited line",
        "      2  added meanwhile",
    ];
    let written_over = r"The file D:\p\ws\fresh.txt has been updated successfully. (file state is current in your context — no need to Read it back)";
    let written_over_rows = [
        "  ⎿ \u{a0}Added 1 line, removed 1 line",
        "      1 -made meanwhile",
        "      1 +new line",
    ];
    let existing = r"D:\p\ws\existing.txt";
    let fresh = r"D:\p\ws\fresh.txt";
    let unread = r"D:\p\ws\unread.txt";
    let read = |path| read_call("toolu_p22_000000", path);
    let edit = || {
        edit_call(
            "toolu_p22_000001",
            unread,
            "unread line",
            "edited line",
            None,
        )
    };
    let gone = "changed meanwhile\n";
    let kept = "unread line\nadded meanwhile\n";
    let cases = [
        (
            "stale-write",
            vec![
                read(existing),
                write_call("toolu_p22_000001", existing, "new line\n"),
            ],
            existing,
            gone,
            gone,
            (false, stale.to_owned()),
            &stale_rows[..],
        ),
        (
            "stale-write-new",
            vec![write_call("toolu_p22_000001", fresh, "new line\n")],
            fresh,
            "made meanwhile\n",
            "new line\n",
            (true, written_over.to_owned()),
            &written_over_rows[..],
        ),
        (
            "stale-edit",
            vec![edit()],
            unread,
            gone,
            gone,
            (
                false,
                "String not found in file. Failed to apply edit.".to_owned(),
            ),
            &["  ⎿ \u{a0}Error: String not found in file. Failed to apply edit."][..],
        ),
        (
            "stale-edit-kept",
            vec![edit()],
            unread,
            kept,
            "edited line\nadded meanwhile\n",
            (
                true,
                r"The file D:\p\ws\unread.txt has been updated successfully.".to_owned(),
            ),
            &kept_rows[..],
        ),
        (
            "stale-edit-read",
            vec![read(unread), edit()],
            unread,
            gone,
            gone,
            (false, stale.to_owned()),
            &stale_rows[..],
        ),
        (
            "stale-edit-read-kept",
            vec![read(unread), edit()],
            unread,
            kept,
            "edited line\nadded meanwhile\n",
            (true, modified.to_owned()),
            &kept_rows[..],
        ),
    ];
    for (name, calls, path, changed, after, (made, result), rows) in cases {
        let mut boot = Boot::default();
        let mut turns: Vec<Vec<Content>> = calls.into_iter().map(|call| vec![call]).collect();
        turns.push(text("Stopped."));
        let (mut shell, record) = edit_shell(&mut boot, turns);
        shell.enter("Change it.");
        shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
        put_file(&record.files, Path::new(path), changed.as_bytes());
        shell.key(Key::Enter);
        shell.wait(|shell| !shell.conversation.busy());
        assert_eq!(record.file(path).as_deref(), Some(after), "{name}");
        let expected = match made {
            true => ToolResult::ran("toolu_p22_000001", result, None),
            false => ToolResult::not_run("toolu_p22_000001", result),
        };
        let requests = record.provider.requests();
        assert_eq!(
            requests.last().unwrap().messages.last(),
            Some(&Message::UserBlocks(vec![Content::ToolResult(expected)])),
            "{name}"
        );
        let screen = shell.screen();
        let header = if path == existing {
            "● Write(existing.txt)"
        } else if path == fresh {
            "● Write(fresh.txt)"
        } else {
            "● Update(unread.txt)"
        };
        let at = screen.iter().position(|row| row == header).expect(name);
        assert_eq!(screen[at + 1..=at + rows.len()], *rows, "{name}");
    }
}

/// Delivery of the stale-preview rule with the journal: an Edit whose reply was recorded but whose result never
/// was is reopened with its outcome unknown and never applied again: the next prompt sends the
/// unknown outcome, and the file stays as it was.
#[test]
fn a_reopened_edit_with_its_outcome_unknown_is_not_applied_again() {
    use crate::application::session::Journal;

    let scratch = Scratch::new("tui-unknown-edit");
    let path = scratch.0.join("S1.jsonl");
    let file = r"D:\p\ws\unread.txt";
    let edit = edit_call("toolu_p22_000002", file, "unread line", "edited line", None);
    {
        let mut writer = Writer::create(path.clone(), Path::new(r"D:\p\ws"), Entrypoint::Shell);
        for record in [
            Record::Message(user("Edit it.")),
            Record::Message(Message::AssistantBlocks(vec![edit.clone()])),
        ] {
            writer.append(&record).unwrap();
        }
    }
    let mut boot = Boot::default();
    let (mut shell, record) = journal_shell(
        &mut boot,
        vec![text("Next reply.")],
        Policy::default(),
        None,
        &path,
    );
    put_file(&record.files, Path::new(file), b"unread line\n");
    shell.prompt("Next prompt.");
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].messages[2],
        Message::UserBlocks(vec![Content::ToolResult(ToolResult::unknown(
            "toolu_p22_000002"
        ))])
    );
    assert_eq!(record.file(file).as_deref(), Some("unread line\n"));
}

#[test]
fn export_after_switch_and_logout_masks_previous_credentials() {
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[anthropic().shared(), openai().shared()]));
    let mut shell = shell(&mut boot, conversation);
    shell.login_recording("anthropic");
    shell.prompt(&format!("Old token {ANTHROPIC_KEY}"));
    shell.login_recording("openai");
    shell.enter("/model openai::openai-default");
    shell.key(Key::Enter);
    shell.prompt(&format!("New token {OPENAI_KEY}"));
    for _ in 0..2 {
        let export = shell.export_content();
        assert!(
            export.contains("Old token <token>") && export.contains("New token <token>"),
            "{export}"
        );
        assert!(!export.contains(ANTHROPIC_KEY) && !export.contains(OPENAI_KEY));
        shell.enter("/logout anthropic");
    }
}

fn search_action() -> Content {
    Content::ToolUse(ToolUse {
        id: "toolu_lookup".into(),
        name: "WebSearch".into(),
        input: serde_json::json!({"query":"garden birds","blocked_domains":["example.net"]})
            .as_object()
            .unwrap()
            .clone(),
    })
}

#[test]
fn websearch_shows_the_filter_before_consent() {
    let mut boot = Boot::default();
    let (mut shell, _) = tool_shell(
        &mut boot,
        vec![vec![search_action()]],
        Policy::default(),
        None,
    );
    shell.enter("Birds");
    shell.wait(|shell| shell.conversation.panel_at(WIDTH, HEIGHT).is_some());
    let screen = shell.screen().join("\n");
    shell.key(Key::Esc);
    assert!(screen.contains("Blocked domains: example.net"), "{screen}");
}

fn bird_search() -> Content {
    Content::ToolUse(ToolUse {
        id: "toolu_search".into(),
        name: "WebSearch".into(),
        input: serde_json::json!({"query":"garden birds"})
            .as_object()
            .unwrap()
            .clone(),
    })
}

/// The WebSearch prompt's rows from its rule to its hint in D:\p\ws, with `focus` on a choice
/// from 0: the comparator's generic tool prompt, whose hint offers Tab to amend while Yes or No
/// has focus (fixtures/authorization/web-tools-120x40.json, the WebSearch steps).
fn bird_search_prompt(focus: usize) -> Vec<String> {
    let marker = |index| if index == focus { '❯' } else { ' ' };
    let mut rows = vec![
        "─".repeat(WIDTH),
        " Tool use".to_owned(),
        " │ Ryuzi wants to search the web for: garden birds".to_owned(),
        "╌".repeat(WIDTH),
        " Web Search(\"garden birds\")".to_owned(),
        " Send query to Exa (mcp.exa.ai)".to_owned(),
        "╌".repeat(WIDTH),
        " Do you want to proceed?".to_owned(),
    ];
    let choices = [
        "Yes",
        &format!(
            "Yes, and don't ask again for Web Search commands in {}",
            fixture_path!("ws")
        ),
        "No",
    ];
    for (index, label) in choices.iter().enumerate() {
        rows.push(format!(" {} {}. {label}", marker(index), index + 1));
    }
    let hint = match focus {
        1 => " Esc to cancel",
        _ => " Esc to cancel · Tab to amend",
    };
    rows.extend([String::new(), hint.to_owned()]);
    rows
}

/// fixtures/authorization/web-tools-120x40.json, the WebSearch steps: the hint offers Tab to amend
/// on Yes and on No and not on choice 2. Tab turns Yes or No into an input as on the Bash prompt
/// (bash-prompt-amend-120x40.json), with the generic tool prompt's placeholders, which have no
/// 'and' (the comparator's bundle: chunk-kjvk014p.js gives its Yes and No a feedback input whose
/// placeholders are 'tell Claude what to do next' and 'tell Claude what to do differently').
#[test]
fn the_websearch_prompt_offers_tab_to_amend_on_yes_and_no() {
    // Owner decision 2026-12-14 adds the destination to web-tools-120x40.json.
    let mut boot = Boot::default();
    let turns = vec![vec![bird_search()]];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Find a bird.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    assert_eq!(shell.screen()[27..], bird_search_prompt(0));
    shell.key(Key::Tab);
    let screen = shell.screen();
    assert_eq!(screen[35], " ❯ 1. Yes, tell Ryuzi what to do next");
    assert_eq!(screen[39], " Esc to cancel");
    assert_eq!(shell.inverse(), [(35, 11)]);
    shell.key(Key::Tab);
    assert_eq!(shell.screen()[27..], bird_search_prompt(0));
    assert_eq!(shell.inverse(), []);
    shell.key(Key::Down);
    assert_eq!(shell.screen()[27..], bird_search_prompt(1));
    shell.key(Key::Tab);
    assert_eq!(shell.screen()[27..], bird_search_prompt(1));
    shell.key(Key::Down);
    assert_eq!(shell.screen()[27..], bird_search_prompt(2));
    shell.key(Key::Tab);
    let screen = shell.screen();
    assert_eq!(screen[37], " ❯ 3. No, tell Ryuzi what to do differently");
    assert_eq!(screen[39], " Esc to cancel");
    assert_eq!(shell.inverse(), [(37, 10)]);
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
    assert_eq!(record.provider.requests().len(), 1);
}

/// An amended Yes on the WebSearch prompt runs the search and sends the words after its result in
/// the same message, as an amended Yes does for any tool (the comparator's bundle passes an
/// allow's feedback on as a text block whatever the tool; bash-prompt-amend-120x40.json, the Yes
/// case, measured it on Bash). The words are drawn as a prompt row under the call's row. This
/// shell has no search service. The pseudo-console test websearch_amended_answers_send_the_users_words
/// covers a successful search.
#[test]
fn a_websearch_yes_with_words_runs_the_search_and_sends_them_after_its_result() {
    // Owner decision 2026-12-14 replaces the hosted search with a service.
    let mut boot = Boot::default();
    let call = bird_search();
    let turns = vec![vec![call.clone()], text("Search done.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Find a bird.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Tab);
    type_text(&mut shell, "Then cite the pages.");
    assert_eq!(shell.screen()[35], " ❯ 1. Yes, Then cite the pages.");
    assert_eq!(shell.inverse(), [(35, 31)]);
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[10], "❯ Then cite the pages.");
    assert_eq!(screen[12], "● Search done.");
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    let last = requests.last().unwrap();
    let Some(Message::UserBlocks(blocks)) = last.messages.last() else {
        panic!("{:?}", last.messages);
    };
    assert!(
        matches!(
            &blocks[..],
            [Content::ToolResult(result), Content::Text(words)]
                if result.tool_use_id == "toolu_search"
                    && result.content == "WebSearch is unavailable."
                    && words == "Then cite the pages."
        ),
        "{blocks:?}"
    );
    assert_eq!(
        last.messages[last.messages.len() - 2],
        Message::AssistantBlocks(vec![call])
    );
}

/// An amended No on the WebSearch prompt refuses the search with the words as the reason and the
/// Turn goes on, as on the Bash prompt (bash-prompt-amend-120x40.json, the steps; the
/// comparator's bundle passes a deny's feedback on whatever the tool). No search is sent.
#[test]
fn a_websearch_no_with_words_refuses_the_search_and_the_turn_goes_on() {
    let mut boot = Boot::default();
    let call = bird_search();
    let turns = vec![vec![call.clone()], text("Second answer.")];
    let (mut shell, record) = tool_shell(&mut boot, turns, Policy::default(), None);
    shell.enter("Find a bird.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Down);
    shell.key(Key::Down);
    shell.key(Key::Tab);
    type_text(&mut shell, "Use the notes instead.");
    assert_eq!(shell.screen()[37], " ❯ 3. No, Use the notes instead.");
    shell.key(Key::Enter);
    shell.wait(|shell| !shell.conversation.busy());
    assert!(shell.screen().iter().any(|row| row == "● Second answer."));
    let said =
        "The user doesn't want to proceed with this tool use. The tool use was rejected (eg. \
                if it was a file edit, the new_string was NOT written to the file). To tell you \
                how to proceed, the user said:\nUse the notes instead.";
    let requests = record.provider.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[1].messages[1..],
        [
            Message::AssistantBlocks(vec![call]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
                "toolu_search",
                said
            ))]),
        ]
    );
}

/// The WebFetch prompt has its own choices and no hint row, and Tab opens nothing on it
/// (fixtures/authorization/web-tools-120x40.json, the WebFetch steps: 'No hint row is drawn';
/// the comparator's bundle, chunk-7efwbsvy.js, gives the Fetch dialog plain choices and
/// hasNoHintLine).
#[test]
fn the_webfetch_prompt_offers_no_amend() {
    let mut boot = Boot::default();
    let fetch = Content::ToolUse(ToolUse {
        id: "toolu_fetch".into(),
        name: "WebFetch".into(),
        input: serde_json::json!({"url":"https://example.invalid/page.html","prompt":"Summarize the page."})
            .as_object()
            .unwrap()
            .clone(),
    });
    let (mut shell, _) = tool_shell(&mut boot, vec![vec![fetch]], Policy::default(), None);
    // The mark of the asking call would blink by the computer's clock between two screens.
    shell.conversation = shell.conversation.with_reduced_motion(true);
    shell.enter("Fetch the page.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    let before = shell.screen();
    assert_eq!(
        before[37..],
        [
            " ❯ 1. Yes",
            "   2. Yes, and don't ask again for example.invalid",
            "   3. No, and tell Ryuzi what to do differently (esc)",
        ]
    );
    for focus in 0..3 {
        let shown = shell.screen();
        shell.key(Key::Tab);
        assert_eq!(shell.screen(), shown, "Tab on choice {}", focus + 1);
        assert_eq!(shell.inverse(), []);
        shell.key(Key::Down);
    }
    shell.key(Key::Esc);
    shell.wait(|shell| !shell.conversation.busy());
}

/// fixtures/terminal/result-clicks-120x40.json, scroll and seq: scrolled up past a reply whose
/// one line wraps, a click on the grouped row's text opens that group in place: its call and
/// twelve result rows from the screen row it had, a blank row under them, and the rows below moved
/// down while the first row stays. A click inside the opened rows closes it once 250 ms passed.
#[test]
fn a_click_after_scrolling_past_a_wrapped_row_opens_the_group_under_it() {
    let provider = anthropic().shared();
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(std::slice::from_ref(&provider)));
    let mut shell = shell(&mut boot, conversation);
    let long = "Lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor \
                incididunt ut labore et dolore magna aliqua ut enim ad minim veniam quis nostrud \
                exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat duis aute \
                irure dolor in reprehenderit in voluptate velit esse cillum dolore.";
    let tall: Vec<String> = (1..=40)
        .map(|n| format!("Row{n:02} sierra tango"))
        .collect();
    let numbers: Vec<String> = (1..=12).map(|n| n.to_string()).collect();
    let submitted = |line: &str| Entry::Submitted {
        line: line.into(),
        result: Vec::new(),
    };
    shell.transcript = vec![
        submitted("Say a long line."),
        Entry::reply(long.into()),
        submitted("Read sample.txt."),
        Entry::Group(vec![grouped::Folded {
            id: String::new(),
            kind: grouped::Kind::Command,
            path: None,
            failed: false,
            detail: Some(("● Bash(seq 1 12)".into(), numbers)),
        }]),
        Entry::reply("TS-ONE-DONE".into()),
        submitted("Say the rows."),
        Entry::reply(tall.join("\n")),
    ]
    .into();
    // Scroll until the group's row is the third row of the screen: the long line's three rows,
    // the row of the reply that wraps, are all above it.
    let (rows, skipped, shown) = {
        let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
        frame.transcript_view(WIDTH, HEIGHT).unwrap()
    };
    let rows = &rows.rows;
    assert_eq!(skipped + shown, rows.len());
    let group = rows
        .iter()
        .position(|row| row == "  Ran 1 shell command")
        .unwrap();
    let wrapped = rows
        .iter()
        .position(|row| row.ends_with("dolore."))
        .unwrap();
    assert!(rows[wrapped - 2].starts_with("● Lorem"), "{rows:?}");
    shell.scroll = skipped - (group - 2);
    let before = shell.screen();
    assert_eq!(before[2], "  Ran 1 shell command");
    assert_eq!(before[0], "❯ Read sample.txt.");
    let click = |shell: &mut Shell, text: &str, now: Instant| {
        for input in keys::Parser::default().push(text) {
            shell.input(input, now, WIDTH, HEIGHT);
        }
    };
    let start = Instant::now();
    // One-based column 5, row 3: the 'n' of 'Ran'.
    click(&mut shell, "\x1b[<0;5;3M\x1b[<0;5;3m", start);
    let opened = shell.screen();
    assert_eq!(opened[0..2], before[0..2]);
    assert_eq!(opened[2], "● Bash(seq 1 12)");
    assert_eq!(opened[3], "  ⎿ \u{a0}1");
    assert_eq!(opened[4], "     2");
    assert_eq!(opened[14], "     12");
    assert_eq!(opened[15..17], ["", ""]);
    assert_eq!(opened[17], "● TS-ONE-DONE");
    // Row 34 holds the jump hint of a scrolled transcript.
    assert_eq!(opened[17..34], before[4..21]);
    // A blank cell after a result row's text opens and closes nothing.
    click(&mut shell, "\x1b[<0;40;5M\x1b[<0;40;5m", start);
    shell.expire_results(start + Duration::from_secs(1));
    assert_eq!(shell.screen(), opened);
    // The '2' of the second result row closes it 250 ms later.
    click(&mut shell, "\x1b[<0;6;5M\x1b[<0;6;5m", start);
    shell.expire_results(start + Duration::from_millis(249));
    assert_eq!(shell.screen(), opened);
    shell.expire_results(start + Duration::from_millis(250));
    assert_eq!(shell.screen(), before);

    // The pinned prompt covers the group when its summary scrolls to the first row.
    shell.scroll = skipped - group;
    let pinned = shell.screen();
    assert_eq!(pinned[0], "❯ Read sample.txt.");
    click(
        &mut shell,
        "\x1b[<0;5;1M\x1b[<0;5;1m",
        start + Duration::from_secs(2),
    );
    assert_eq!(shell.screen(), pinned);
}

/// fixtures/terminal/draft-clicks-120x40.json, single and drag: a press and a release on one cell
/// of the draft's text put its cursor there; a press moved off its cell, or released on another,
/// moves nothing, nor does a click on the pointer's cells.
#[test]
fn a_click_on_the_draft_moves_its_cursor_and_a_drag_does_not() {
    let provider = anthropic().shared();
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(std::slice::from_ref(&provider)));
    let mut shell = shell(&mut boot, conversation);
    let start = Instant::now();
    shell.composer.prefill("alpha bravo charlie", start);
    let row = shell
        .screen()
        .iter()
        .position(|row| row == "❯\u{a0}alpha bravo charlie")
        .expect("the draft's row");
    // Each report at the one-based column of the screen and the draft's one-based row.
    let mouse = |shell: &mut Shell, reports: &[(u8, usize, char)]| {
        let text: String = reports
            .iter()
            .map(|(button, column, end)| format!("\x1b[<{button};{column};{}{end}", row + 1))
            .collect();
        for input in keys::Parser::default().push(&text) {
            shell.input(input, start, WIDTH, HEIGHT);
            // The draft now selects too. Keep writes in the conhost replays.
            shell.selection.copy_on_select = Some(false);
        }
    };
    // Column 11: the 'a' of "bravo".
    mouse(&mut shell, &[(0, 11, 'M'), (0, 11, 'm')]);
    assert_eq!(shell.composer.draft().cursor(), 8);
    mouse(&mut shell, &[(0, 5, 'M'), (32, 13, 'M'), (0, 13, 'm')]);
    mouse(&mut shell, &[(0, 5, 'M'), (0, 13, 'm')]);
    assert_eq!(shell.composer.draft().cursor(), 8);
    // A motion report inside the pressed cell leaves it a click.
    mouse(&mut shell, &[(0, 17, 'M'), (32, 17, 'M'), (0, 17, 'm')]);
    assert_eq!(shell.composer.draft().cursor(), 14);
    mouse(&mut shell, &[(0, 1, 'M'), (0, 1, 'm')]);
    assert_eq!(shell.composer.draft().cursor(), 14);
}

/// A covered input box has no click handler (chunk-7efwbsvy.js, ZRt returns null when
/// hidden). The detailed transcript also replaces the draft (draft-clicks, ctrlo).
#[test]
fn a_draft_click_behind_help_a_dialog_or_the_detailed_transcript_moves_nothing() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    type_text(&mut shell, "alpha bravo charlie");
    assert_eq!(shell.screen()[37], "❯\u{a0}alpha bravo charlie");
    let mut at = Instant::now();
    let mut click = |shell: &mut Shell| {
        assert!(shell.conversation.modal());
        for input in keys::Parser::default().push("\x1b[<0;11;38M\x1b[<0;11;38m") {
            shell.input(input, at, WIDTH, HEIGHT);
        }
        at += Duration::from_millis(500);
        assert!(!shell.selection.shown());
        assert!(shell.conversation.modal());
        assert_eq!(shell.composer.draft().cursor(), 19);
    };
    shell
        .conversation
        .show_help(super::help::Panel::new(Vec::new(), view::SHORTCUTS, false));
    click(&mut shell);
    shell.key(Key::Esc);
    shell.conversation.show_theme();
    click(&mut shell);
    shell.key(Key::Esc);
    shell.key(Key::CtrlO);
    assert!(shell.conversation.detailed());
    click(&mut shell);
    shell.key(Key::CtrlO);
    shell.key(Key::Char('X'));
    assert_eq!(shell.composer.draft().text(), "alpha bravo charlieX");
}

/// draft-clicks, scrolled: dispatch first-shown, top-row and batch with no intervening draw.
/// Even if all the reports queue together, only the transcript layout stays fixed.
#[test]
fn a_draft_click_uses_the_previous_clicks_view_even_before_a_draw() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    let rows: Vec<_> = (1..=22)
        .map(|i| format!("row{i:02} {}", "ab".repeat(i % 4)))
        .collect();
    for (i, line) in rows.iter().enumerate() {
        if i > 0 {
            shell.key(Key::Newline);
        }
        type_text(&mut shell, line);
    }
    assert_eq!(shell.screen()[23], "  row08");
    let mut start = Instant::now();
    shell.expanded.batch = Some((Vec::new(), shell.scroll, 0));
    for (reports, marker, expected) in [
        ("\x1b[<0;5;24M\x1b[<0;5;24m", 'A', "roAw08"),
        ("\x1b[<0;4;24M\x1b[<0;4;24m", 'B', "rBow01"),
        (
            "\x1b[<0;5;38M\x1b[<0;5;38m\x1b[<0;6;26M\x1b[<0;6;26m",
            'C',
            "rowC10",
        ),
    ] {
        for input in keys::Parser::default().push(reports) {
            shell.input(input, start, WIDTH, HEIGHT);
        }
        assert!(!shell.selection.shown());
        shell.input(Input::Key(Key::Char(marker)), start, WIDTH, HEIGHT);
        assert!(
            shell.composer.draft().text().contains(expected),
            "{expected}"
        );
        shell.input(Input::Key(Key::Backspace), start, WIDTH, HEIGHT);
        // Separate recorded gestures, keeping the two clicks of batch together.
        start += Duration::from_millis(500);
    }
    assert_eq!(shell.composer.draft().text(), rows.join("\n"));
}

/// A single read can open a group and then place the cursor in the draft. The transcript
/// keeps the layout from the start of that read (result-clicks), even as the draft moves.
#[test]
fn a_draft_click_in_the_same_read_as_a_result_click() {
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    type_text(&mut shell, "alpha bravo charlie");
    assert_eq!(shell.screen()[37], "❯\u{a0}alpha bravo charlie");
    let start = Instant::now();
    shell.transcript = vec![Entry::Group(vec![grouped::Folded {
        id: String::new(),
        kind: grouped::Kind::Command,
        path: None,
        failed: false,
        detail: Some(("● Bash(seq 1 2)".into(), vec!["1".into(), "2".into()])),
    }])]
    .into();
    let row = shell
        .screen()
        .iter()
        .position(|line| line == "  Ran 1 shell command")
        .unwrap()
        + 1;
    shell.expanded.batch = Some((Vec::new(), shell.scroll, 0));
    let read = format!("\x1b[<0;5;{row}M\x1b[<0;5;{row}m\x1b[<0;11;38M\x1b[<0;11;38m");
    for input in keys::Parser::default().push(&read) {
        shell.input(input, start, WIDTH, HEIGHT);
    }
    shell.expanded.batch = None;
    assert_eq!(shell.screen()[row - 1], "● Bash(seq 1 2)");
    shell.key(Key::Char('X'));
    assert_eq!(shell.composer.draft().text(), "alpha brXavo charlie");
}

/// grouped-bash-120x40.json, classic c4-active-2: the read before printf appears once, even
/// when classic draws a frame while the next Bash call is still streaming.
#[test]
fn classic_keeps_a_group_in_the_frame_between_calls() {
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, vec![Delta::ToolStart("Bash".into())], None);
    shell.composer.classic = true;
    shell.enter("Step four.");
    shell.transcript.push(Entry::Group(vec![grouped::Folded {
        id: String::new(),
        kind: grouped::Kind::Read,
        path: None,
        failed: false,
        detail: Some(("● Bash(cat sample.txt)".into(), vec!["alpha".into()])),
    }]));
    release.send(()).unwrap();
    shell.wait(|shell| {
        shell
            .conversation
            .group(Instant::now(), WIDTH, shell.transcript.last())
            .is_some()
    });
    let mut drawing: Drawing = Drawing {
        screen: Screen::Classic(0),
        message: None,
        shown: None,
    };
    let mut fixed = Vec::new();
    let mut frame = Vec::new();
    shell
        .draw_with(
            &mut drawing,
            || Ok((WIDTH, HEIGHT)),
            |_, printed, rows| {
                fixed.extend_from_slice(printed);
                frame.extend_from_slice(rows);
                Ok(())
            },
        )
        .unwrap();
    release.send(()).unwrap();
    shell.wait(|shell| !shell.conversation.busy());
    let read = "  Read 1 file (ctrl+o to expand)";
    assert!(!fixed.iter().any(|row| row == read), "{fixed:?}");
    assert_eq!(frame[0], read);
}

/// missing-tool-after-change-120x40.json, write-classic: a missing tool's error that joins a
/// printed change is printed once, over the blank row under the change, and not again when an
/// entry printed below the change is taken back.
#[test]
fn classic_prints_a_joined_error_once() {
    let mut boot = Boot::default();
    let (mut shell, _) = history_shell(&mut boot, false);
    shell.composer.classic = true;
    shell.transcript = vec![Entry::FileChange {
        rows: vec![
            "● Write(a.txt)".into(),
            "  ⎿ \u{a0}Wrote 1 line to a.txt".into(),
            "      1 one".into(),
        ],
        full: None,
        path: "a.txt".into(),
        added: 1,
        removed: 0,
        edited: Default::default(),
    }]
    .into();
    let mut drawing: Drawing = Drawing {
        screen: Screen::Classic(0),
        message: None,
        shown: None,
    };
    // The rows printed above the frame, and how many rows over the last frame they start.
    let mut draw = |shell: &mut Shell| {
        let mut above = Vec::new();
        let mut over = 0;
        let Screen::Classic(frame) = drawing.screen else {
            unreachable!("the classic renderer")
        };
        drawing.shown = None;
        shell
            .draw_with(
                &mut drawing,
                || Ok((WIDTH, HEIGHT)),
                |drawn, printed, rows| {
                    above.extend_from_slice(printed);
                    over = *drawn - frame;
                    *drawn = rows.len();
                    Ok(())
                },
            )
            .unwrap();
        (above, over)
    };
    let error = |tool: &str| format!("  ⎿ \u{a0}Error: No such tool available: {tool}");
    let join = |shell: &mut Shell, tool: &str| {
        let Entry::FileChange { rows, .. } = &mut shell.transcript[0] else {
            unreachable!("the change")
        };
        rows.push(error(tool));
    };
    let (change, _) = draw(&mut shell);
    assert_eq!(change[2..], ["      1 one", ""]);
    for tool in ["MultiEdit", "NotebookRead"] {
        join(&mut shell, tool);
        assert_eq!(draw(&mut shell), (vec![error(tool), String::new()], 1));
        assert_eq!(draw(&mut shell), (Vec::new(), 0));
    }
    shell.transcript.push(Entry::Row("below".into()));
    assert_eq!(draw(&mut shell), (vec!["below".into(), String::new()], 0));
    shell.transcript.pop();
    assert_eq!(draw(&mut shell), (Vec::new(), 0));
}

/// Not recorded: classic cannot redraw rows that scrolled off the screen, so a group that does
/// not fit above the frame is printed between calls, as before the group was kept in the frame,
/// and stays printed once the screen grows. With verbose on, a group's rows hold each call's
/// whole result.
#[test]
fn classic_prints_a_group_too_tall_for_the_screen_once() {
    use crate::adapters::output::settings::transcript::ViewMode;
    let mut boot = Boot::default();
    let (mut shell, release) = scripted(&mut boot, vec![Delta::ToolStart("Bash".into())], None);
    shell.composer.classic = true;
    shell.conversation.preferences.mode = ViewMode::Verbose;
    shell.enter("Step four.");
    let numbers: Vec<String> = (1..=60).map(|n| n.to_string()).collect();
    shell.transcript.push(Entry::Group(vec![grouped::Folded {
        id: String::new(),
        kind: grouped::Kind::Command,
        path: None,
        failed: false,
        detail: Some(("● Bash(seq 1 60)".into(), numbers)),
    }]));
    release.send(()).unwrap();
    shell.wait(|shell| {
        shell
            .conversation
            .group(Instant::now(), 80, shell.transcript.last())
            .is_some()
    });
    let mut drawing: Drawing = Drawing {
        screen: Screen::Classic(0),
        message: None,
        shown: None,
    };
    let mut fixed = Vec::new();
    let mut draw = |shell: &mut Shell, size: (usize, usize)| {
        let mut frame = Vec::new();
        shell
            .draw_with(
                &mut drawing,
                || Ok(size),
                |_, printed, rows| {
                    fixed.extend_from_slice(printed);
                    frame.extend_from_slice(rows);
                    Ok(())
                },
            )
            .unwrap();
        frame
    };
    let short = draw(&mut shell, (80, 24));
    let tall = draw(&mut shell, (80, 200));
    release.send(()).unwrap();
    shell.wait(|shell| !shell.conversation.busy());
    draw(&mut shell, (80, 200));
    assert!(short.len() < 24, "{short:?}");
    assert!(!tall.iter().any(|row| row == "     60"), "{tall:?}");
    let last = fixed.iter().filter(|row| *row == "     60").count();
    assert_eq!(last, 1, "{fixed:?}");
}

/// The lines of the recording's ctl.txt, one for each control character
/// (fixtures/terminal/control-characters-120x40.json).
const CONTROLS: &str =
    include_str!("../../../../../../tests/fixtures/terminal/control-characters-120x40.json");

/// Whether a row of the recording's lines is one of `ctl.txt`'s, or one a permission prompt
/// breaks off.
#[cfg(windows)]
fn control_row(row: &str) -> bool {
    row.contains(" k0") || row.contains(" k1") || row.contains("[line break]")
}

/// The recording's rows of `ctl.txt`'s lines in `case` at `step`.
#[cfg(windows)]
fn recorded_controls(case: &str, step: &str) -> Vec<String> {
    let fixture: serde_json::Value = serde_json::from_str(CONTROLS).unwrap();
    let steps = fixture["cases"][case]["steps"].as_array().unwrap();
    let step = steps.iter().find(|s| s["label"] == step).unwrap();
    let mut rows: Vec<(usize, String)> = step["rows"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(row, text)| (row.parse().unwrap(), text.as_str().unwrap().to_owned()))
        .collect();
    rows.sort_unstable();
    rows.into_iter()
        .map(|(_, row)| row)
        .filter(|row| control_row(row))
        .collect()
}

/// Asserts that `drawn` holds the recording's rows of `case` at `step` one after the other, and
/// no control character or direction mark in any row, past the styles the shell adds itself.
#[cfg(windows)]
fn assert_controls_drawn(drawn: &[String], case: &str, step: &str) {
    let style = regex::Regex::new(r"\x1b\[[0-9;]*m").unwrap();
    let drawn: Vec<String> = (drawn.iter())
        .map(|row| {
            assert!(!row.contains("\x1b[31m"), "{case} {step}: {row:?}");
            style.replace_all(row, "").into_owned()
        })
        .collect();
    for row in &drawn {
        let found = row.chars().find(|c| {
            c.is_control()
                || matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}'
                | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        });
        assert_eq!(found, None, "{case} {step}: {row:?}");
    }
    let drawn: Vec<String> = drawn
        .iter()
        .map(|row| row.trim_end().replace('\u{a0}', " "))
        .filter(|row| control_row(row))
        .collect();
    let recorded = recorded_controls(case, step);
    assert!(!recorded.is_empty(), "{case} {step}");
    assert!(
        drawn.windows(recorded.len()).any(|rows| rows == recorded),
        "{case} {step}: drawn {drawn:#?}\nrecorded {recorded:#?}"
    );
}

/// Every row the classic renderer prints and keeps in its frame now.
fn classic_rows_now(shell: &mut Shell) -> Vec<String> {
    shell.composer.classic = true;
    shell.transcript.print_to(0);
    let mut drawing: Drawing = Drawing {
        screen: Screen::Classic(0),
        message: None,
        shown: None,
    };
    let mut drawn = Vec::new();
    shell
        .draw_with(
            &mut drawing,
            || Ok((WIDTH, HEIGHT)),
            |_, printed, rows| {
                drawn.extend(printed.iter().chain(rows).cloned());
                Ok(())
            },
        )
        .unwrap();
    shell.composer.classic = false;
    drawn
}

/// Control characters in what the tools read and write reach neither renderer, and a copy of the
/// fullscreen screen holds none (fixtures/terminal/control-characters-120x40.json).
#[test]
#[cfg(windows)]
fn tool_and_file_text_is_drawn_without_control_characters() {
    let fixture: serde_json::Value = serde_json::from_str(CONTROLS).unwrap();
    let text_of_file = fixture["inputs"]["ctl.txt"].as_str().unwrap().to_owned();
    let osc = "\x1b]52;c;cnl1emktb3NjNTItcHJvYmU=\x07";
    let path = r"D:\p\ws\new.txt";
    let added = format!("k16 end {osc}\x1b[31mRED\x1b[0m \u{202e}abc EDITED");
    let gone = format!("gone {osc} \x1b \x07 \u{9b} \u{202e} here");
    let turns = vec![
        vec![write_call("toolu_113_f1", path, &text_of_file)],
        text("WRITE-DONE"),
        vec![edit_call("toolu_113_f2", path, "k16 end", &added, None)],
        text("EDIT-DONE"),
        vec![edit_call("toolu_113_f3", path, &gone, "other", None)],
        text("ERROR-DONE"),
        text(&format!("REPLY-TOP\n\n{text_of_file}\nREPLY-BOTTOM")),
    ];
    let mut boot = Boot::default();
    let (mut shell, record) = edit_shell(&mut boot, turns);

    shell.enter("Write it.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    assert_controls_drawn(&classic_rows_now(&mut shell), "files-classic", "write");
    assert_controls_drawn(&shell.screen(), "files-full", "write");
    shell.key(Key::Char('1'));
    shell.wait(|shell| !shell.conversation.busy());
    shell.enter("Edit it.");
    shell.wait(|shell| shell.conversation.panel(WIDTH).is_some());
    shell.key(Key::Char('1'));
    shell.wait(|shell| !shell.conversation.busy());
    shell.prompt("Break it.");
    shell.prompt("Reply.");
    // The file itself keeps its characters.
    let file = record.file(path).unwrap();
    assert!(
        file.contains(&added) && file.contains("k07 cr[left\rRIGHT]cr"),
        "{file:?}"
    );
    let result = text_of_file.trim_end().split('\n');
    shell.transcript.push(view::Entry::Shell {
        line: "cat ctl.txt".into(),
        result: result
            .map(|line| line.trim_end_matches('\r').to_owned())
            .collect(),
    });

    let classic = classic_rows_now(&mut shell);
    assert_controls_drawn(&classic, "files-classic", "written");
    assert_controls_drawn(&classic, "files-classic", "edited");
    assert_controls_drawn(&classic, "reply-classic", "reply");
    assert_controls_drawn(&classic, "bang-classic", "exit0");
    let error = "     String: gone   ere";
    let detailed: Vec<String> = (shell.transcript.iter())
        .flat_map(|entry| entry.transcript_rows(WIDTH, true, true))
        .collect();
    assert!(detailed.iter().any(|row| row == error), "{detailed:#?}");

    let full = shell.screen_at(WIDTH, 200);
    assert_controls_drawn(&full, "files-full", "written");
    assert_controls_drawn(&full, "files-full", "edited");
    assert_controls_drawn(&full, "reply-full", "reply");
    assert_controls_drawn(&full, "bang-full", "exit0");
}

/// A drag over the whole screen copies what the renderer draws, not the text it had.
#[test]
fn a_copy_holds_no_control_character() {
    let fixture: serde_json::Value = serde_json::from_str(CONTROLS).unwrap();
    let text = fixture["inputs"]["ctl.txt"].as_str().unwrap();
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    shell.transcript.push(view::Entry::Shell {
        line: "cat ctl.txt".into(),
        result: text.lines().map(str::to_owned).collect(),
    });
    shell.screen();
    for input in keys::Parser::default().push("\x1b[<0;1;1M") {
        shell.input(input, Instant::now(), WIDTH, HEIGHT);
    }
    shell.selection.copy_on_select = Some(false);
    for input in keys::Parser::default().push("\x1b[<32;120;40M\x1b[<0;120;40m") {
        shell.input(input, Instant::now(), WIDTH, HEIGHT);
    }
    let copied = shell.selected_text();
    assert!(copied.contains("k01 osc[]"), "{copied:?}");
    let found = copied
        .chars()
        .find(|c| (c.is_control() && *c != '\n') || *c == '\u{202e}');
    assert_eq!(found, None, "{copied:?}");
}

/// Every kind of transcript entry is drawn by both renderers and read by the screen reader
/// without the control characters of its text (fixtures/terminal/control-characters-120x40.json).
#[test]
fn every_kind_of_entry_loses_its_control_characters() {
    use super::grouped::{Folded, Kind};
    use super::reader;
    use crate::application::tools::team::Part;
    let p = || "A\x1b[31mB\x1b]52;c;x\x07C\u{9d}D\u{9c}\u{202e}E\x1b".to_owned();
    let v = || vec![p()];
    let agent = |managed| view::Entry::Agent {
        managed,
        row: p(),
        done: None,
        result: Some(p()),
        prompt: p(),
        calls: v(),
        label: p(),
    };
    let entries = [
        view::Entry::Summary(p()),
        view::Entry::Summarized(p()),
        view::Entry::Compacted {
            path: Some(p()),
            command: Some(0),
        },
        view::Entry::ToolError(v()),
        view::Entry::Folded(Box::new(view::Entry::Notice(p()))),
        view::Entry::Refusal(p()),
        view::Entry::CallError {
            shown: p(),
            detail: v(),
        },
        view::Entry::Pasted(p()),
        view::Entry::Notice(p()),
        view::Entry::Row(p()),
        view::Entry::Wrapped(p()),
        view::Entry::Framed {
            title: p(),
            parts: vec![Part::Text(p()), Part::Ruled(p()), Part::Gap],
        },
        view::Entry::Event {
            row: p(),
            whole: p(),
        },
        view::Entry::PeerMessage {
            name: p(),
            summary: Some(p()),
            body: p(),
        },
        view::Entry::PeerMessage {
            name: p(),
            summary: None,
            body: p(),
        },
        view::Entry::AgentMessage {
            name: p(),
            body: p(),
        },
        view::Entry::AgentPrompt {
            from_main: true,
            prompt: p(),
        },
        view::Entry::Group(vec![Folded {
            id: String::new(),
            kind: Kind::Command,
            path: None,
            failed: true,
            detail: Some((p(), v())),
        }]),
        view::Entry::Rows(v()),
        view::Entry::SuccessfulCall(v()),
        view::Entry::FileError {
            rows: vec![p(), p()],
            path: p(),
            error: p(),
            lines: None,
        },
        view::Entry::FileChange {
            rows: vec![p(), p()],
            path: p(),
            full: None,
            added: 1,
            removed: 0,
            edited: Default::default(),
        },
        view::Entry::Tool {
            summary: p(),
            title: p(),
            result: v(),
        },
        view::Entry::Workflow {
            title: p(),
            detail: p(),
            task: None,
            result: v(),
        },
        view::Entry::Waiting {
            row: p(),
            worked: p(),
            settled: true,
        },
        agent(false),
        agent(true),
        view::Entry::ApprovedPlan {
            text: p(),
            path: Some(p()),
        },
        view::Entry::RejectedPlan {
            preceding: v(),
            text: p(),
        },
        view::Entry::Submitted {
            line: p(),
            result: v(),
        },
        view::Entry::Shell {
            line: p(),
            result: v(),
        },
        view::Entry::Answered {
            row: p(),
            result: v(),
        },
        view::Entry::Reply {
            text: p(),
            label: Some(p()),
        },
    ];
    let style = regex::Regex::new(r"\x1b\[[0-9;]*m").unwrap();
    let clean = |context: &str, rows: &[String]| {
        for row in rows {
            assert!(!row.contains("[31m"), "{context}: {row:?}");
            let row = style.replace_all(row, "");
            let found = row.chars().find(|c| c.is_control() || *c == '\u{202e}');
            assert_eq!(found, None, "{context}: {row:?}");
        }
    };
    let mut boot = Boot::default();
    let mut shell = shell(&mut boot, talk(chat(&[])).0);
    for detailed in [false, true] {
        if shell.conversation.detailed() != detailed {
            shell.key(Key::CtrlO);
        }
        for entry in &entries {
            shell.transcript = vec![entry.clone()].into();
            let context = format!("detailed {detailed}, {entry:?}");
            // What the classic renderer's rewrite_inline is given.
            clean(&context, &classic_rows_now(&mut shell));
            clean(&context, &shell.screen_at(WIDTH, 100));
            let (_, frame) = shell.frame(None, WIDTH, HEIGHT);
            let (lines, caret) = reader::lines(&frame, &reader::Extra::default(), WIDTH);
            clean(&context, &lines);
            let now = Instant::now();
            let settings = reader::Settings::read(true, |_| None).unwrap();
            let mut writer = reader::Writer::new(settings, now, (WIDTH, HEIGHT));
            writer.end_quiet();
            let written = writer.render(lines, caret, (WIDTH, HEIGHT), now).text;
            assert!(!written.contains("\x1b]"), "{context}: {written:?}");
        }
    }
}

/// The reference draws a queued command's line through its prompt (chunk-7efwbsvy.js `D4`,
/// chunk-mkqsfv3s.js `ULo`): its later rows are two cells in, unlike a submitted command's.
#[test]
fn a_queued_commands_wrapped_rows_keep_the_prompts_indent() {
    let mut boot = Boot::default();
    let (mut shell, _) = history_shell(&mut boot, false);
    shell.queue.push_back(Effect::Background {
        line: format!("/background {}", "word ".repeat(30).trim_end()),
        prompt: String::new(),
    });
    let screen = shell.screen();
    let first = (screen.iter())
        .position(|row| row.starts_with("❯ /background word"))
        .unwrap();
    assert!(screen[first + 1].starts_with("  word"), "{screen:#?}");
}
