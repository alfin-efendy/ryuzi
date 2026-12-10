//! A Session's routing state (ADR 0001, ADR 0007, plans/001-product-design.md "Routing, access
//! and consent"): its Conversation History with the Turn being answered, the Active Model that
//! history may be sent to, a selection waiting for consent, and the wait for an explicitly
//! submitted prompt that only such a prompt releases. A submitted prompt is Session content from
//! its submission: its Turn pins its destination, and a transfer of the history waits until the
//! Turn ends, so that consent always covers everything the next prompt sends.

use super::action::Content;
use super::model::ModelRef;

/// One message of the Conversation History.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    User(String),
    Assistant(String),
    /// A reply's content blocks as streamed: thinking, text and tool uses.
    AssistantBlocks(Vec<Content>),
    /// A user message of content blocks: the results that answer tool uses, then any text.
    UserBlocks(Vec<Content>),
    /// A system message in the history, such as the one that announces working directories added
    /// during the Session.
    System(String),
}

/// Why a request would be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the helpers that send these (compaction, suggestions, fallback, delegated requests, titles) are later tickets'; the check is in place before them"
    )
)]
pub enum Intent {
    /// A prompt the user submitted.
    Prompt,
    Compaction,
    Suggestion,
    Fallback,
    Delegated,
    Title,
}

/// Why a request carrying Session content may not be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Denied {
    /// There is no usable Active Model.
    NoModel,
    /// The Active Model's Provider, with this ID, gives no access yet: the Model came from the
    /// launch's configuration before any login.
    NotLoggedIn(String),
    /// The recipient is not the Active Model's Provider.
    OtherProvider { recipient: String, active: String },
    /// Only a submitted prompt may be sent until one is: at the Session's start and after a
    /// confirmed transfer.
    AwaitingPrompt,
    /// A prompt waits for the running Turn to end.
    TurnRunning,
}

/// What a login did to the selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Login {
    /// The usable Active Model stays.
    Kept,
    /// The empty Session took the Provider's Default Model.
    Adopted(ModelRef),
    /// Access only: no Active Model.
    AccessOnly,
}

/// A selection that sends the history to a new destination, waiting for the user's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consent {
    pub target: ModelRef,
    /// How many messages of history the target would receive with the next prompt.
    pub messages: usize,
}

/// What an explicit selection did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// The Model is the Active Model.
    Selected(ModelRef),
    /// The Model waits for consent; the selection is unchanged until then.
    Confirm(Consent),
    /// The selection would send a running Turn's conversation to a new destination: it can be
    /// made once the Turn ends, and nothing changed.
    Wait(ModelRef),
}

#[derive(Debug, Clone)]
pub struct Session {
    history: Vec<Message>,
    /// The prompt of the Turn being answered, which joins the history with its reply.
    running: Option<String>,
    active: Option<ModelRef>,
    /// A selection waiting for consent, and the revision of the Session content it was asked
    /// for.
    pending: Option<(ModelRef, u64)>,
    awaiting_prompt: bool,
    /// Counts the changes to the Session content: a prompt submitted, and its Turn ending.
    revision: u64,
}

impl Default for Session {
    fn default() -> Session {
        Session {
            history: Vec::new(),
            running: None,
            active: None,
            pending: None,
            awaiting_prompt: true,
            revision: 0,
        }
    }
}

impl Session {
    pub fn history(&self) -> &[Message] {
        &self.history
    }

    pub fn active(&self) -> Option<&ModelRef> {
        self.active.as_ref()
    }

    #[cfg(test)]
    pub fn pending(&self) -> Option<&ModelRef> {
        self.pending.as_ref().map(|(model, _)| model)
    }

    /// Whether the Session holds content: an exchange, or a submitted prompt being answered.
    fn has_content(&self) -> bool {
        !self.history.is_empty() || self.running.is_some()
    }

    /// Access to `provider`, whose catalog has `default`, was added. An Active Model stays, the
    /// launch's configured one whose Provider had no access included; only an empty Session
    /// without one takes the Default Model.
    pub fn login(&mut self, provider: &str, default: Option<&str>) -> Login {
        if self.active.is_some() {
            return Login::Kept;
        }
        match default {
            Some(id) if !self.has_content() => {
                let model = ModelRef {
                    provider: provider.to_owned(),
                    id: id.to_owned(),
                };
                self.active = Some(model.clone());
                Login::Adopted(model)
            }
            _ => Login::AccessOnly,
        }
    }

    /// Access to `provider` was lost: an Active Model there is unset and any pending selection is
    /// discarded. The history stays.
    pub fn lose(&mut self, provider: &str) {
        if self.active.as_ref().is_some_and(|m| m.provider == provider) {
            self.active = None;
        }
        self.pending = None;
    }

    /// `model` is no longer available: it is unset if active, and any pending selection is
    /// discarded.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "no catalog refresh reports a removed Model yet (M3's resume)"
        )
    )]
    pub fn remove_model(&mut self, model: &ModelRef) {
        if self.active.as_ref() == Some(model) {
            self.active = None;
        }
        self.pending = None;
    }

    /// An explicit selection of `model`. In an empty Session, or between Models of the Active
    /// Model's Provider, it applies at once and leaves the wait for a prompt as it is (a running
    /// Turn keeps its destination). Otherwise it waits for consent, which is asked only once no
    /// Turn is running.
    pub fn choose(&mut self, model: ModelRef) -> Choice {
        let same_provider = self
            .active
            .as_ref()
            .is_some_and(|active| active.provider == model.provider);
        if !self.has_content() || same_provider {
            self.pending = None;
            self.active = Some(model.clone());
            return Choice::Selected(model);
        }
        if self.running.is_some() {
            return Choice::Wait(model);
        }
        self.pending = Some((model.clone(), self.revision));
        Choice::Confirm(Consent {
            target: model,
            messages: self.history.len(),
        })
    }

    /// Consent was given: the pending Model becomes the Active Model, which receives nothing until
    /// the next submitted prompt. A consent asked for content that has changed since selects
    /// nothing.
    pub fn confirm(&mut self) -> Option<ModelRef> {
        let (model, revision) = self.pending.take()?;
        if revision != self.revision {
            return None;
        }
        self.active = Some(model.clone());
        self.awaiting_prompt = true;
        Some(model)
    }

    /// Consent was refused: the pending Model is discarded and the selection stays.
    pub fn cancel(&mut self) -> Option<ModelRef> {
        self.pending.take().map(|(model, _)| model)
    }

    /// Checks a submitted `prompt` to `recipient` immediately before it is sent, and returns the
    /// Model it may name. Its Turn starts, and it releases the wait for a prompt. A prompt waits
    /// for a running Turn to end.
    pub fn submit(&mut self, prompt: &str, recipient: &str) -> Result<ModelRef, Denied> {
        if self.running.is_some() {
            return Err(Denied::TurnRunning);
        }
        let active = self.route(recipient)?;
        self.awaiting_prompt = false;
        self.running = Some(prompt.to_owned());
        self.revision += 1;
        Ok(active)
    }

    /// Checks a helper request for `_intent` to `recipient` immediately before it is sent, and
    /// returns the Model it may name. Every intent is checked alike: only [`Session::submit`]
    /// releases the wait for a prompt.
    pub fn dispatch(&self, _intent: Intent, recipient: &str) -> Result<ModelRef, Denied> {
        let active = self.route(recipient)?;
        if self.awaiting_prompt {
            return Err(Denied::AwaitingPrompt);
        }
        Ok(active)
    }

    /// The Active Model, when `recipient` is its Provider.
    fn route(&self, recipient: &str) -> Result<ModelRef, Denied> {
        let active = self.active.clone().ok_or(Denied::NoModel)?;
        if active.provider != recipient {
            return Err(Denied::OtherProvider {
                recipient: recipient.to_owned(),
                active: active.provider,
            });
        }
        Ok(active)
    }

    /// The running Turn completed with `reply`: its prompt and the reply join the history.
    pub fn complete(&mut self, reply: &str) {
        if let Some(prompt) = self.running.take() {
            self.history.push(Message::User(prompt));
            self.history.push(Message::Assistant(reply.to_owned()));
            self.revision += 1;
        }
    }

    /// The running Turn completed, adding `messages` after its prompt: its replies' content
    /// blocks and the results that answered their tool uses.
    pub fn complete_with(&mut self, messages: Vec<Message>) {
        if let Some(prompt) = self.running.take() {
            self.history.push(Message::User(prompt));
            self.history.extend(messages);
            self.revision += 1;
        }
    }

    /// The running Turn ended without a reply: its prompt is dropped (a failed Turn's record is
    /// M3's).
    pub fn fail(&mut self) {
        if self.running.take().is_some() {
            self.revision += 1;
        }
    }

    /// The Session is reopened with `history`, read back from its journal: no Turn runs, and the
    /// wait for a submitted prompt stays. The Active Model is the launch's; every Session this
    /// build reopens was answered by the same Provider, the only one it reaches (ADR 0008), and
    /// keeping a reopened Session's route is P14's.
    pub fn restore(&mut self, history: Vec<Message>) {
        self.history = history;
        self.running = None;
        self.pending = None;
        self.revision += 1;
    }
}

#[cfg(test)]
mod tests;
