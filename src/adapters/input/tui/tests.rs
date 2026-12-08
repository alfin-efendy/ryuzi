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
use crate::adapters::output::credentials::tests::{Refusing, Scrambling};
use crate::adapters::output::credentials::{self, Memory, Protected};
use crate::adapters::output::profile::tests::Scratch;
use crate::adapters::output::recording::Recording;
use crate::application::chat::{Credential, CredentialStore, Provider, Request};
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

#[test]
fn a_switch_while_the_first_reply_streams_waits_for_its_end_and_then_asks_for_consent() {
    let (anthropic, release) = anthropic().gated(&["Hi."]);
    let anthropic = anthropic.shared();
    let openai = openai().shared();
    let mut boot = Boot::default();
    let (conversation, settings) = talk(chat(&[anthropic.clone(), openai.clone()]));
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/login anthropic");
    shell.enter("/login openai");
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
    shell.enter("/login anthropic");
    shell.enter("/login openai");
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
fn a_login_while_the_first_reply_streams_adopts_no_default_model() {
    let (anthropic, release) = anthropic().gated(&["Hi."]);
    let anthropic = anthropic.shared();
    let openai = openai().shared();
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[anthropic.clone(), openai.clone()]));
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/login anthropic");
    shell.enter("First prompt.");
    shell.enter("/logout anthropic");
    shell.enter("/login openai");
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/login openai",
            "Logged in to OpenAI · Run /model to choose a model"
        ))
    );
    assert_eq!(shell.screen()[2], "  █▀█");
    for _ in 0..3 {
        release.send(()).unwrap();
    }
    shell.wait(|shell| !shell.conversation.busy());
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
fn a_paste_behind_the_consent_panel_or_the_detailed_transcript_leaves_the_draft() {
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat(&[anthropic().shared(), openai().shared()]));
    let mut shell = shell(&mut boot, conversation);
    shell.enter("/login anthropic");
    shell.enter("/login openai");
    shell.prompt("First prompt.");
    let paste = |shell: &mut Shell| {
        shell.input(
            Input::Paste("pasted".into()),
            Instant::now(),
            view::text_width(WIDTH),
            HEIGHT,
        )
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
    shell.enter("/login anthropic");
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
            .any(|entry| matches!(entry, Entry::Reply(_))),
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
    shell.enter("/login anthropic");
    shell.key(Key::Char('H'));
    let start = Instant::now();
    shell.input(
        Input::Key(Key::Enter),
        start,
        view::text_width(WIDTH),
        HEIGHT,
    );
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
    shell.enter("/login anthropic");
    shell.key(Key::Char('H'));
    let start = Instant::now();
    shell.input(
        Input::Key(Key::Enter),
        start,
        view::text_width(WIDTH),
        HEIGHT,
    );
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
    shell.enter("/login anthropic");
    shell.key(Key::Char('H'));
    let start = Instant::now();
    shell.input(
        Input::Key(Key::Enter),
        start,
        view::text_width(WIDTH),
        HEIGHT,
    );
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
/// and x-origin-project-no-key, header row 2 and row 5). A prompt to it is refused, in the words of
/// the comparator's message for a request without a credential (static reading), and nothing is
/// sent.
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
        launched(chat, sources, None, saving(None).0)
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
        // Without a credential, /login asks for a key (P07); Esc leaves everything as it was.
        shell.enter("/login anthropic");
        assert_eq!(shell.screen()[39], "  Enter to save · Esc to cancel");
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

/// The login menu: bare /login lists the build's Providers in the pattern of the comparator's
/// login-method menu (fixtures/access/login-menu-cancel-120x40.json), with Ryuzi's own options
/// and wording (ADR 0001, ADR 0014). It replaces the composer and its footer from the bottom; the
/// first option is focused; Up and Down wrap; Esc closes it with 'Login interrupted' after the
/// command's echo, and nothing is logged in, saved or sent.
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
        matches!(&effects[..], [Effect::History(line)] if line == "/login"),
        "{effects:?}"
    );
    let menu = |first: char, second: char| {
        vec![
            "▔".repeat(WIDTH),
            "  Login".to_owned(),
            String::new(),
            "  Ryuzi adds access to one provider at a time. A key you enter is saved for this \
             Windows account only."
                .to_owned(),
            String::new(),
            "  Select a provider:".to_owned(),
            String::new(),
            format!("  {first} 1. Anthropic · API key"),
            format!("  {second} 2. OpenAI · API key"),
            String::new(),
            "  Esc to cancel".to_owned(),
        ]
        .into_iter()
        .map(|row| row.trim_end().to_owned())
        .collect::<Vec<_>>()
    };
    assert_eq!(shell.rows(29, 39), menu('❯', ' '));
    shell.key(Key::Down);
    assert_eq!(shell.rows(29, 39), menu(' ', '❯'));
    shell.key(Key::Down);
    assert_eq!(shell.rows(29, 39), menu('❯', ' '), "Down wraps");
    shell.key(Key::Up);
    assert_eq!(shell.rows(29, 39), menu(' ', '❯'), "Up wraps");
    shell.key(Key::Up);
    // A paste does not reach the hidden draft.
    shell.input(
        Input::Paste("text".into()),
        Instant::now(),
        view::text_width(WIDTH),
        HEIGHT,
    );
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

/// /login for a Provider without a credential asks for its key with the input masked. Enter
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
    let (conversation, _) = talk(chat_over(&[anthropic.clone(), openai.clone()], store));
    let mut shell = shell(&mut boot, conversation);
    let mut effects = shell.enter("/login openai");
    let panel = |dots: &str| {
        vec![
            "▔".repeat(WIDTH),
            "  Log in to OpenAI".to_owned(),
            String::new(),
            "  Paste your OpenAI API key and press Enter. It is saved for this Windows account \
             only."
                .to_owned(),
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
        view::text_width(WIDTH),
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
            line: "/login openai".into(),
            result: vec![
                "Logged in to OpenAI · Using openai-default".into(),
                "Your OpenAI key is saved for this Windows account".into(),
            ],
        })
    );
    assert_no_key(&shell, &effects, KEY);
    assert_eq!(openai.logins(), [KEY]);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains(KEY) && !text.contains(&KEY[KEY.len() - 20..]));
    shell.prompt("Hello.");
    assert_eq!(openai.keys(), [KEY]);

    // The menu's choice of a Provider without a credential asks for its key too; Esc there
    // interrupts the login, and the saved key stays.
    shell.enter("/login");
    shell.key(Key::Char('1'));
    assert_eq!(shell.screen()[33], "  Log in to Anthropic");
    shell.key(Key::Esc);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/login", "Login interrupted"))
    );
    assert_eq!(anthropic.logins(), Vec::<String>::new());
    assert_eq!(shell.conversation.access_sources(), [false, true]);
    // A Provider with a credential logs in with it at once.
    shell.enter("/login");
    shell.key(Key::Down);
    shell.key(Key::Enter);
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/login", "Logged in to OpenAI"))
    );
}

/// A key that cannot be protected is reported, with no word of saving it, and changes nothing.
#[test]
fn a_key_that_cannot_be_saved_is_reported_and_nothing_changes() {
    const KEY: &str = "sk-test-p07-refused-key-NOT-REAL-0123456789abcdefghij";
    let openai = openai().shared();
    let scratch = Scratch::new("tui-login-refused");
    let file = scratch.0.join(credentials::FILE);
    let store = Box::new(Protected::at(Some(file.clone()), Refusing));
    let mut boot = Boot::default();
    let (conversation, _) = talk(chat_over(std::slice::from_ref(&openai), store));
    let mut shell = shell(&mut boot, conversation);
    let mut effects = shell.enter("/login openai");
    effects.extend(shell.input(
        Input::Paste(KEY.into()),
        Instant::now(),
        view::text_width(WIDTH),
        HEIGHT,
    ));
    effects.extend(shell.key(Key::Enter));
    assert_eq!(
        shell.transcript.last(),
        Some(&result(
            "/login openai",
            "Couldn't save your OpenAI key: the protector refused · Not logged in"
        ))
    );
    assert_no_key(&shell, &effects, KEY);
    assert!(!file.exists());
    assert_eq!(openai.logins(), Vec::<String>::new());
    assert_eq!(shell.screen()[2], "  █▀█");
    shell.enter("Hello.");
    assert_eq!(openai.requests(), []);
}

/// A save that fails on the file, here a folder in its place, names the file in a result row
/// longer than the screen: it wraps five cells in, as the comparator wraps a long result, so the
/// reason and 'Not logged in' are shown whole. The folder is left as it was.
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
    let (conversation, _) = talk(chat_over(std::slice::from_ref(&openai), store));
    let mut shell = shell(&mut boot, conversation);
    let mut effects = shell.enter("/login openai");
    effects.extend(shell.input(
        Input::Paste(KEY.into()),
        Instant::now(),
        view::text_width(WIDTH),
        HEIGHT,
    ));
    effects.extend(shell.key(Key::Enter));
    let text = format!(
        "Couldn't save your OpenAI key: {}: {why} · Not logged in",
        file.display()
    );
    assert!(text.chars().count() > WIDTH, "{text}");
    assert_eq!(
        shell.transcript.last(),
        Some(&result("/login openai", &text))
    );

    let screen = shell.screen();
    let echo = screen
        .iter()
        .position(|row| row == "❯ /login openai")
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
    assert_eq!(shell.screen()[2], "  █▀█");
    shell.enter("Hello.");
    assert_eq!(openai.requests(), []);
}

/// /logout removes one Provider's saved key and keeps the other's; a model there is unset and the
/// history stays (P06's path).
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
        Some(&result("/logout anthropic", "Logged out of Anthropic"))
    );
    assert_eq!(shell.screen()[2], "  █▀█");
    assert_eq!(shell.conversation.access_sources(), [false, true]);
    let reopened = Protected::at(Some(file), Scrambling);
    assert_eq!(reopened.load("anthropic"), Ok(None));
    assert_eq!(
        reopened.load("openai"),
        Ok(Some(Credential::api_key(OPENAI_KEY)))
    );
    assert_eq!(anthropic.keys(), [ANTHROPIC_KEY]);
}
