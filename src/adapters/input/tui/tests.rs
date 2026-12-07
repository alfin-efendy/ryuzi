//! The shell's conversation driven through its own input step and drawn on a Ratatui test
//! backend at 120x40, with two recording Providers and an in-memory credential store (seams S2
//! and S3).

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ratatui::backend::TestBackend;
use ratatui::Terminal;

use super::*;
use crate::adapters::output::credentials::Memory;
use crate::adapters::output::recording::Recording;
use crate::application::chat::{Credential, Provider, Request};
use crate::domain::session::Message;

const WIDTH: usize = 120;
const HEIGHT: usize = 40;
const ANTHROPIC_KEY: &str = "test-anthropic-key-p06";
const OPENAI_KEY: &str = "test-openai-key-p06";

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

/// The selections saved as the `model` user setting.
type Saved = Arc<Mutex<Vec<String>>>;

/// A save that records each selection, and fails with `failure` when there is one.
fn saving(failure: Option<&'static str>) -> (Save, Saved) {
    let saved = Saved::default();
    let record = saved.clone();
    let save: Save = Box::new(move |model: &str| {
        record.lock().unwrap().push(model.to_owned());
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
    Shell {
        workspace: PathBuf::from("workspace"),
        shown: "~\\workspace".into(),
        session: "session".into(),
        composer: Composer::new(Catalog::new(Vec::new(), Vec::new(), false), None),
        conversation,
        transcript: Vec::new(),
        boot,
    }
}

impl Shell<'_> {
    fn key(&mut self, key: Key) -> Vec<Effect> {
        self.input(
            Input::Key(key),
            Instant::now(),
            view::text_width(WIDTH),
            HEIGHT,
        )
    }

    /// Types `text` and Enter, and returns the effects.
    fn enter(&mut self, text: &str) -> Vec<Effect> {
        let mut effects = Vec::new();
        for c in text.chars() {
            effects.extend(self.key(Key::Char(c)));
        }
        effects.extend(self.key(Key::Enter));
        effects
    }

    /// Polls the running Turn until `done` holds.
    fn wait(&mut self, done: impl Fn(&Shell) -> bool) {
        let until = Instant::now() + Duration::from_secs(10);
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
    fn screen(&self) -> Vec<String> {
        let (_, frame) = self.frame(None, WIDTH, HEIGHT);
        let backend = TestBackend::new(WIDTH as u16, HEIGHT as u16);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|area| area.render_widget(&frame, area.area()))
            .unwrap();
        let buffer = terminal.backend().buffer();
        (0..HEIGHT as u16)
            .map(|y| {
                (0..WIDTH as u16)
                    .map(|x| buffer[(x, y)].symbol().to_owned())
                    .collect::<String>()
                    .trim_end_matches(' ')
                    .to_owned()
            })
            .collect()
    }

    fn rows(&self, from: usize, to: usize) -> Vec<String> {
        self.screen()[from..=to].to_vec()
    }
}

fn user(text: &str) -> Message {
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
    format!("  █▀█      {label}")
}

#[test]
fn the_scenario_routes_three_prompts_through_the_terminal() {
    let anthropic = anthropic().shared();
    let openai = openai().shared();
    let mut boot = Boot::default();
    let (conversation, settings) = talk(chat(&[anthropic.clone(), openai.clone()]));
    let mut shell = shell(&mut boot, conversation);
    assert_eq!(shell.screen()[2], "  █▀█");

    shell.enter("/login anthropic");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/login anthropic",
            "Logged in to Anthropic · Using anthropic-default"
        ))
    );
    assert_eq!(
        shell.screen()[2],
        model_row("anthropic-default · API Usage Billing")
    );
    assert_eq!(
        shell.rows(5, 7),
        [
            "",
            "❯ /login anthropic",
            "  ⎿ \u{a0}Logged in to Anthropic · Using anthropic-default"
        ]
    );
    assert_eq!(anthropic.logins(), [ANTHROPIC_KEY]);
    assert_eq!(anthropic.requests(), []);

    shell.prompt("First prompt.");
    shell.enter("/login openai");
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/login openai", "Logged in to OpenAI"))
    );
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
                messages: vec![user("First prompt.")],
            },
            Request {
                model: "anthropic-default".into(),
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
    shell.enter("/login anthropic");
    shell.prompt("First prompt.");
    shell.enter("/logout anthropic");
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/logout anthropic", "Logged out of Anthropic"))
    );
    assert_eq!(shell.screen()[2], "  █▀█");
    // A Provider with a Default Model logs in: it gets no history and no Model.
    shell.enter("/login openai");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/login openai",
            "Logged in to OpenAI · Run /model to choose a model"
        ))
    );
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
    assert_eq!(shell.screen()[2], "  █▀█");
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
    shell.enter("/login anthropic");
    shell.enter("/login openai");
    shell.enter("/model org/model");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/model org/model",
            "More than one provider offers the model org/model: anthropic, openai. Name one as \
             <provider>::org/model"
        ))
    );
    assert_eq!(shell.screen()[2], "  █▀█");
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
    shell.enter("/login anthropic");
    shell.transcript.clear();
    shell.enter("Say hello.");
    assert!(shell.conversation.busy());
    let screen = shell.screen();
    assert_eq!(screen[6], "❯ Say hello.");
    assert!(screen[34].ends_with(" Working…"), "{:?}", screen[34]);
    assert_eq!(screen[37], "❯\u{a0}");
    // Enter keeps a prompt in the draft while the Turn runs.
    shell.enter("Next.");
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
    assert!(
        screen[10].starts_with("✻ Worked for 0s · done "),
        "{:?}",
        screen[10]
    );
    let clock = screen[10].rsplit(" · done ").next().unwrap();
    assert!(
        clock.ends_with(" AM") || clock.ends_with(" PM"),
        "{clock:?}"
    );
    assert_eq!(screen[34], "");
    let replies = shell
        .transcript
        .iter()
        .filter(|entry| matches!(entry, Entry::Reply(_)))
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
    shell.enter("/login anthropic");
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
            "  ▀  ▀     ~\\workspace".to_owned(),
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
