//! The conversation in the shell (ADR 0001, plans/001-product-design.md "Routing, access and
//! consent"): `/login <provider>` and `/model <selector>` with their results, the consent panel a
//! transfer of history waits on, and submitted prompts, each sent on its own thread while the
//! spinner runs, with the reply drawn once its text block ends
//! (fixtures/terminal/stream-two-chunks-120x40.json). Wording without a comparator equivalent is
//! Ryuzi's own.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use super::composer::Effect;
use super::keys::Key;
use super::view::{self, Entry};
use super::wrap;
use crate::adapters::output::process;
use crate::application::chat::{self, Chat, Delta, LoginError, Turn};
use crate::domain::model::ModelRef;
use crate::domain::session::{Choice, Consent, Denied, Login};
use crate::domain::turn::TurnError;

/// The spinner's frames, one every [`SPIN`].
const SPINNER: [char; 6] = ['·', '✢', '✳', '✶', '✻', '✽'];
const SPIN: Duration = Duration::from_millis(120);
/// How often the shell looks for a running Turn's events.
const POLL: Duration = Duration::from_millis(40);

/// The settings file whose `model` setting decides the default for new sessions, when it is the
/// local or the project file, and that setting: /model names it when it pins another Model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub file: String,
    pub model: String,
}

pub struct Conversation {
    chat: Chat,
    running: Option<Running>,
    panel: Option<Panel>,
    /// The notice under the header naming the file the Active Model came from, while that Model
    /// is active.
    origin: Option<(ModelRef, String)>,
    pin: Option<Pin>,
    detailed: bool,
}

/// A Turn whose thread is sending its request and reading the reply.
struct Running {
    prompt: String,
    events: Receiver<Event>,
    started: Instant,
    /// Characters of reply text received.
    received: usize,
    /// The text of the block being received, and of the whole reply.
    block: String,
    reply: String,
}

enum Event {
    Delta(Delta),
    End(Result<(), TurnError>),
}

/// The consent panel: the selection waiting for an answer, the command line that made it, the
/// target Provider's name, and the focused choice.
struct Panel {
    consent: Consent,
    line: String,
    selector: String,
    name: String,
    focus: usize,
}

impl Conversation {
    pub fn new(chat: Chat, pin: Option<Pin>) -> Conversation {
        Conversation {
            chat,
            running: None,
            panel: None,
            origin: None,
            pin,
            detailed: false,
        }
    }

    /// Adds the notice under the header that the Active Model came from `file`.
    pub fn with_origin(mut self, file: &str) -> Conversation {
        self.origin = self.chat.active().map(|model| {
            let text = format!("Using {} (from {file}) · /model", model.id);
            (model.clone(), text)
        });
        self
    }

    /// Whether a Turn is running.
    pub fn busy(&self) -> bool {
        self.running.is_some()
    }

    /// The keys the conversation takes before the composer: every key while the consent panel
    /// is open or the detailed transcript is shown, and Ctrl+O, which toggles that transcript.
    /// `None` leaves the key to the composer.
    pub fn key(&mut self, key: Key, transcript: &mut Vec<Entry>) -> Option<Vec<Effect>> {
        if let Some(panel) = &mut self.panel {
            return Some(match key {
                Key::Up | Key::Down => {
                    panel.focus = 1 - panel.focus;
                    Vec::new()
                }
                Key::Enter if panel.focus == 0 => self.accept(transcript),
                Key::Enter | Key::Esc => {
                    self.refuse(transcript);
                    Vec::new()
                }
                _ => Vec::new(),
            });
        }
        match key {
            Key::CtrlO => {
                self.detailed = !self.detailed;
                Some(Vec::new())
            }
            _ if self.detailed => Some(Vec::new()),
            _ => None,
        }
    }

    /// Consent given: the target becomes the Active Model and is saved as the default.
    fn accept(&mut self, transcript: &mut Vec<Entry>) -> Vec<Effect> {
        let Some(panel) = self.panel.take() else {
            return Vec::new();
        };
        let Some(model) = self.chat.confirm() else {
            return Vec::new();
        };
        let result = self.set(&model, &panel.selector);
        transcript.push(Entry::Submitted {
            line: panel.line,
            result,
        });
        vec![Effect::SaveModel(panel.selector)]
    }

    /// Consent refused: the selection stays.
    fn refuse(&mut self, transcript: &mut Vec<Entry>) {
        let Some(panel) = self.panel.take() else {
            return;
        };
        self.chat.cancel();
        let kept = match self.chat.active() {
            Some(model) => format!("Kept model as {}", model.id),
            None => "Kept no model selected".to_owned(),
        };
        transcript.push(Entry::Submitted {
            line: panel.line,
            result: vec![kept],
        });
    }

    /// `/login <provider>`, typed as `line`.
    pub fn login(&mut self, provider: &str, line: String, transcript: &mut Vec<Entry>) {
        let result = match self.chat.login(provider) {
            Ok(logged) => match logged.login {
                Login::Adopted(model) => {
                    format!("Logged in to {} · Using {}", logged.name, model.id)
                }
                Login::Kept => format!("Logged in to {}", logged.name),
                Login::AccessOnly => {
                    format!(
                        "Logged in to {} · Run /model to choose a model",
                        logged.name
                    )
                }
            },
            Err(LoginError::UnknownProvider(id)) => format!("Unknown provider: {id}"),
            Err(LoginError::NoCredential(name)) => format!("No credential for {name}"),
            Err(LoginError::Failed { name, reason }) => format!("Login to {name} failed: {reason}"),
        };
        transcript.push(Entry::Submitted {
            line,
            result: vec![result],
        });
    }

    /// `/logout <provider>`, typed as `line`: the Provider's credential and access go, and so
    /// does an Active Model there; the history stays.
    pub fn logout(&mut self, provider: &str, line: String, transcript: &mut Vec<Entry>) {
        let result = match self.chat.name(provider).map(str::to_owned) {
            Some(name) => {
                self.chat.logout(provider);
                if self.chat.active().is_none() {
                    self.origin = None;
                }
                format!("Logged out of {name}")
            }
            None => format!("Unknown provider: {provider}"),
        };
        transcript.push(Entry::Submitted {
            line,
            result: vec![result],
        });
    }

    /// `/model <selector>`, typed as `line`: sets the Model, or opens the consent panel when the
    /// history would go to a new destination.
    pub fn model(
        &mut self,
        selector: &str,
        line: String,
        transcript: &mut Vec<Entry>,
    ) -> Vec<Effect> {
        match self.chat.choose(selector) {
            Ok(Choice::Selected(model)) => {
                let result = self.set(&model, selector);
                transcript.push(Entry::Submitted { line, result });
                vec![Effect::SaveModel(selector.to_owned())]
            }
            Ok(Choice::Confirm(consent)) => {
                let name = self.chat.name(&consent.target.provider).unwrap_or_default();
                self.panel = Some(Panel {
                    name: name.to_owned(),
                    consent,
                    line,
                    selector: selector.to_owned(),
                    focus: 0,
                });
                Vec::new()
            }
            Err(unresolved) => {
                transcript.push(Entry::Submitted {
                    line,
                    result: vec![chat::describe(&unresolved)],
                });
                Vec::new()
            }
        }
    }

    /// The result rows of /model setting `model`, selected as `selector`, worded as the
    /// comparator's (evidence 9073b279-a8ab-44a8-8a15-b92411b8c6d4): the setting the local or
    /// project file pins is named when it differs. The notice under the header goes with the
    /// Model it named.
    fn set(&mut self, model: &ModelRef, selector: &str) -> Vec<String> {
        if self
            .origin
            .as_ref()
            .is_some_and(|(named, _)| named != model)
        {
            self.origin = None;
        }
        let mut rows = vec![format!(
            "Set model to {} and saved as your default for new sessions",
            model.id
        )];
        if let Some(pin) = self.pin.as_ref().filter(|pin| pin.model != selector) {
            rows.push(format!(
                "     {} pins {} — that applies on restart",
                pin.file, pin.model
            ));
        }
        rows
    }

    /// A submitted prompt: echoed, and sent on its own thread when the Session may send it.
    pub fn submit(&mut self, prompt: String, now: Instant, transcript: &mut Vec<Entry>) {
        match self.chat.submit(&prompt) {
            Ok(turn) => {
                transcript.push(Entry::Submitted {
                    line: prompt.clone(),
                    result: Vec::new(),
                });
                self.running = Some(start(turn, prompt, now));
            }
            Err(denied) => transcript.push(Entry::Submitted {
                line: prompt,
                result: vec![refusal(&denied)],
            }),
        }
    }

    /// Takes the events the running Turn's thread sent: a text block's end adds the reply, and
    /// the Turn's end adds the completion row. Whether anything changed.
    pub fn poll(&mut self, now: Instant, transcript: &mut Vec<Entry>) -> bool {
        let mut changed = false;
        while let Some(running) = &mut self.running {
            let event = match running.events.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => return changed,
                Err(TryRecvError::Disconnected) => Event::End(Err(TurnError::Failed(
                    "the request ended unexpectedly".into(),
                ))),
            };
            changed = true;
            match event {
                Event::Delta(Delta::Text(text)) => {
                    running.received += text.chars().count();
                    running.block.push_str(&text);
                    running.reply.push_str(&text);
                }
                Event::Delta(Delta::BlockEnd) => {
                    transcript.push(Entry::Reply(std::mem::take(&mut running.block)));
                }
                Event::End(result) => {
                    let Some(running) = self.running.take() else {
                        break;
                    };
                    match result {
                        Ok(()) => {
                            if !running.block.is_empty() {
                                transcript.push(Entry::Reply(running.block));
                            }
                            self.chat.finish(&running.prompt, &running.reply);
                            let seconds = now.saturating_duration_since(running.started).as_secs();
                            transcript.push(Entry::Row(format!(
                                "✻ Worked for {seconds}s · done {}",
                                process::clock()
                            )));
                        }
                        Err(error) => {
                            transcript.push(Entry::Row(format!("  ⎿ \u{a0}{}", failure(&error))))
                        }
                    }
                }
            }
        }
        changed
    }

    /// When the shell next looks for a running Turn's events.
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        self.running.as_ref().map(|_| now + POLL)
    }

    /// Header row 2's label for the Active Model.
    pub fn model_label(&self) -> Option<String> {
        let model = self.chat.active()?;
        Some(view::model_label(
            &model.id,
            self.chat.billing().unwrap_or_default(),
        ))
    }

    /// The notice under the header.
    pub fn startup(&self) -> Option<String> {
        self.origin.as_ref().map(|(_, text)| text.clone())
    }

    pub fn detailed(&self) -> bool {
        self.detailed
    }

    /// The spinner row of a running Turn at `now`: the frame and verb, and from the first reply
    /// text on the elapsed seconds and the received text's length divided by four and rounded.
    pub fn spinner(&self, now: Instant) -> Option<String> {
        let running = self.running.as_ref()?;
        let elapsed = now.saturating_duration_since(running.started);
        let frame = (elapsed.as_millis() / SPIN.as_millis()) as usize % SPINNER.len();
        let mut row = format!("{} Working…", SPINNER[frame]);
        if running.received > 0 {
            let tokens = (running.received + 2) / 4;
            row.push_str(&format!(" ({}s · ↓ {tokens} tokens)", elapsed.as_secs()));
        }
        Some(row)
    }

    /// The consent panel's rows on a screen `width` columns wide, in the pattern of the
    /// comparator's model switch confirmation (fixtures/selection/model-picker-populated-120x40.json).
    pub fn panel(&self, width: usize) -> Option<Vec<String>> {
        let panel = self.panel.as_ref()?;
        let target = &panel.consent.target;
        let explanation = format!(
            "Switching to {} on {} sends it the {} messages of this conversation with your next \
             prompt. Nothing is sent until then.",
            target.id, panel.name, panel.consent.messages
        );
        let marker = |index| if panel.focus == index { '❯' } else { ' ' };
        let mut rows = vec![
            "▔".repeat(width),
            "  Switch model?".to_owned(),
            format!(
                "  {} receives this conversation with your next prompt",
                panel.name
            ),
            String::new(),
        ];
        rows.extend(
            wrap::words(&explanation, width.saturating_sub(4).max(1))
                .into_iter()
                .map(|row| format!("  {row}")),
        );
        rows.push(String::new());
        rows.push(format!("  {} 1. Yes, switch to {}", marker(0), target.id));
        rows.push(format!("  {} 2. No, go back", marker(1)));
        rows.push(String::new());
        rows.push("  Enter to confirm · Esc to cancel".to_owned());
        Some(rows)
    }
}

/// Sends `turn` on its own thread, whose events the shell polls.
fn start(turn: Turn, prompt: String, now: Instant) -> Running {
    let (send, events) = mpsc::channel();
    thread::spawn(move || {
        let parts = send.clone();
        let result = turn.run(&mut |delta| {
            let _ = parts.send(Event::Delta(delta));
        });
        let _ = send.send(Event::End(result));
    });
    Running {
        prompt,
        events,
        started: now,
        received: 0,
        block: String::new(),
        reply: String::new(),
    }
}

/// Why a submitted prompt was not sent.
fn refusal(denied: &Denied) -> String {
    match denied {
        Denied::NoModel => "No model selected · Run /model to choose one".to_owned(),
        Denied::OtherProvider { recipient, .. } => format!("Not sent to {recipient}"),
        Denied::AwaitingPrompt => "Not sent".to_owned(),
    }
}

fn failure(error: &TurnError) -> String {
    match error {
        TurnError::Failed(reason) | TurnError::Invalid(reason) => reason.clone(),
    }
}
