//! A Session's routing state (ADR 0001, ADR 0007, the original product design "Routing, access
//! and consent"): its Conversation History with the Turn being answered, the Active Model that
//! history may be sent to, or the launch's configured Model while no Provider with access serves
//! it (ADR 0036), a selection waiting for consent, and the wait for an explicitly submitted
//! prompt that only such a prompt releases. A submitted prompt is Session content from its
//! submission: its Turn pins its destination, and a transfer of the history waits until the Turn
//! ends, so that consent always covers everything the next prompt sends.

use super::action::Content;
use super::context::{Attachment, RestoredSkills};
use super::model::{ModelRef, SelectedModel, Unconnected};

/// One message of the Conversation History.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Context retained at a compaction boundary. It is not a submitted prompt.
    Summary(String),
    User(String),
    /// A contribution's invocation as shown to the user, and its provider-facing text blocks.
    ExpandedPrompt {
        line: String,
        metadata: String,
        body: String,
    },
    Assistant(String),
    /// A reply's content blocks as streamed: thinking, text and tool uses.
    AssistantBlocks(Vec<Content>),
    /// A user message of content blocks: the results that answer tool uses, then any text.
    UserBlocks(Vec<Content>),
    /// A system message in the history, such as the one that announces working directories added
    /// during the Session.
    System(String),
    /// The files a prompt's mentions attached, just before the prompt, as if the Model had read
    /// them (fixtures/context/file-mentions-print.json).
    Attached(Vec<Attachment>),
}

/// The last reply with reported input. Count back by replies because prompt
/// attachments and tool results can be grouped differently during replay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContextAnchor {
    tokens: u64,
    later_replies: usize,
}

impl ContextAnchor {
    pub fn observe(&mut self, usage: super::turn::ContextUsage) {
        if let Some(tokens) = usage.tokens() {
            self.tokens = tokens;
            self.later_replies = 0;
        } else if self.tokens != 0 {
            self.later_replies += 1;
        }
    }

    pub fn split(self, messages: &[Message]) -> (u64, &[Message]) {
        if self.tokens != 0 {
            let mut replies =
                messages.iter().enumerate().rev().filter(|(_, m)| {
                    matches!(m, Message::Assistant(_) | Message::AssistantBlocks(_))
                });
            if let Some((i, _)) = replies.nth(self.later_replies) {
                return (self.tokens, &messages[i + 1..]);
            }
        }
        (0, messages)
    }
}

/// A replacement is one prompt record with separate text blocks, as a command's
/// is. Only its immediately preceding plain prompt needs the separator (q-escape,
/// s-esc-two and s-send-now; background/batch-command-120x40.json, busy-send).
/// Use the same rule on dispatch and replay.
pub fn push_prompt(history: &mut Vec<Message>, prompt: Message) {
    if let Message::UserBlocks(_) | Message::ExpandedPrompt { .. } = prompt {
        if let Some(Message::User(line)) = history.last_mut() {
            line.push('\n');
        }
    }
    history.push(prompt);
}

/// Why a request carrying Session content may not be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Denied {
    /// There is no usable Active Model.
    NoModel,
    /// The Session's Model has no Provider with access: the launch's configured Model, which only
    /// these Providers list, or an Active Model whose Provider lost its credential.
    NotLoggedIn(Unconnected),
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
    /// The usable Active Model stays, or the launch's configured Model, which the Provider serves,
    /// became its Active Model.
    Kept,
    /// The empty Session took the Provider's Default Model.
    Adopted(ModelRef),
    /// The launch's configured Model with this ID, which the Provider does not serve, gave way to
    /// the Provider's Default Model (ADR 0036).
    Replaced { configured: String, model: ModelRef },
    /// Access only: the selection is as it was, with no usable Active Model.
    AccessOnly,
}

/// A selection that sends the history to a new destination, waiting for the user's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consent {
    pub target: ModelRef,
    /// How many messages of history the target would receive with the next prompt.
    pub messages: usize,
    /// Whether it would receive what earlier work of the Session still reports too.
    pub reports: bool,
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

/// The launch's configured Model without access: its ID with the Providers that list it, and
/// whether its selector named its Provider, which alone may then serve it.
#[derive(Debug, Clone)]
struct Configured {
    model: Unconnected,
    pinned: bool,
}

/// Explicit context commands are allowed at launch, but never across a new transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PromptGate {
    Launch,
    Transfer,
    Open,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub(crate) context_anchor: ContextAnchor,
    history: Vec<Message>,
    pub summarized_prefix: bool,
    pub restored_skills: RestoredSkills,
    /// The prompt of the Turn being answered, with the files its mentions attached, which join
    /// the history before it with its reply.
    running: Option<(Vec<Attachment>, Message)>,
    active: Option<ModelRef>,
    /// The launch's configured Model while only Providers without access list it, in place of an
    /// Active Model.
    configured: Option<Configured>,
    /// A selection waiting for consent, and the revision of the Session content it was asked
    /// for.
    pending: Option<(ModelRef, u64)>,
    gate: PromptGate,
    /// Counts the changes to the Session content: a prompt submitted, and its Turn ending.
    revision: u64,
    /// System messages that follow the next prompt, and those that followed the running Turn's.
    notes: Vec<Message>,
    carried: Vec<Message>,
}

impl Default for Session {
    fn default() -> Session {
        Session {
            context_anchor: ContextAnchor::default(),
            history: Vec::new(),
            summarized_prefix: false,
            restored_skills: RestoredSkills::default(),
            running: None,
            active: None,
            configured: None,
            pending: None,
            gate: PromptGate::Launch,
            revision: 0,
            notes: Vec::new(),
            carried: Vec::new(),
        }
    }
}

impl Session {
    pub fn history(&self) -> &[Message] {
        &self.history
    }

    /// Keeps `message` in the history at once, sent with the next request: a command the user ran
    /// in the composer's shell mode that no request answered.
    pub fn append(&mut self, message: Message) {
        self.history.push(message);
        self.revision += 1;
    }

    /// Sends `message` after the next submitted prompt, and keeps it there in the history.
    pub fn note(&mut self, message: Message) {
        self.notes.push(message);
    }

    /// Takes back `message`, noted for the next submitted prompt and not sent yet; whether it
    /// was.
    pub fn withdraw(&mut self, message: &Message) -> bool {
        let noted = self.notes.len();
        self.notes.retain(|note| note != message);
        self.notes.len() < noted
    }

    /// Forgets the messages noted for the next submitted prompt and not sent yet.
    pub fn forget_notes(&mut self) {
        self.notes.clear();
    }

    /// The messages that follow the running Turn's prompt.
    pub fn carried(&self) -> &[Message] {
        &self.carried
    }

    pub fn active(&self) -> Option<&ModelRef> {
        self.active.as_ref()
    }

    /// Record the destination that actually received the completed Turn. The
    /// Combo already checked the recipient before sending the first message.
    pub(crate) fn record_responder(&mut self, model: ModelRef) {
        self.active = Some(model);
    }

    /// The ID of the Session's Model: the Active Model's, or the launch's configured one's.
    pub fn model_id(&self) -> Option<&str> {
        match (&self.active, &self.configured) {
            (Some(active), _) => Some(&active.id),
            (None, Some(configured)) => Some(&configured.model.id),
            (None, None) => None,
        }
    }

    #[cfg(test)]
    pub fn pending(&self) -> Option<&ModelRef> {
        self.pending.as_ref().map(|(model, _)| model)
    }

    /// Retained prompts count as content even when the Provider gave no reply.
    fn has_content(&self) -> bool {
        !self.history.is_empty() || self.running.is_some()
    }

    /// What waits to be told with the next prompt.
    pub(crate) fn notes(&self) -> &[Message] {
        &self.notes
    }

    /// Whether the Session holds no content.
    pub fn is_empty(&self) -> bool {
        !self.has_content()
    }

    /// The launch's configured Model, which only Providers without access list, `pinned` when its
    /// selector named its Provider: it is the Session's Model in place of an Active Model until a
    /// login gives access (ADR 0036). Only an empty Session takes it.
    pub fn configure(&mut self, model: Unconnected, pinned: bool) {
        if self.has_content() {
            return;
        }
        self.active = None;
        self.pending = None;
        self.configured = Some(Configured { model, pinned });
    }

    /// Access to `provider`, whose catalog lists `models` (`None`: every ID) and names `default`,
    /// was added. An Active Model stays; only an empty Session without one takes the Default Model.
    /// The launch's configured Model stays when the catalog serves it, unless its selector named
    /// another Provider; otherwise the Default Model replaces it, and with none it stays without
    /// access (ADR 0036).
    pub fn login(
        &mut self,
        provider: &str,
        models: Option<&[String]>,
        default: Option<&str>,
    ) -> Login {
        let on = |id: &str| ModelRef {
            provider: provider.to_owned(),
            id: id.to_owned(),
        };
        if let Some(mut configured) = self.configured.take() {
            let model = &mut configured.model;
            let named = !configured.pinned || model.providers.iter().any(|other| other == provider);
            if named && models.is_none_or(|models| models.contains(&model.id)) {
                self.active = Some(on(&model.id));
                return Login::Kept;
            }
            if let Some(id) = default {
                let default = on(id);
                self.active = Some(default.clone());
                return Login::Replaced {
                    configured: model.id.clone(),
                    model: default,
                };
            }
            // The Provider does not serve it, so it no longer counts among those that list it.
            model.providers.retain(|other| other != provider);
            self.configured = Some(configured);
            return Login::AccessOnly;
        }
        if self.active.is_some() {
            return Login::Kept;
        }
        match default {
            Some(id) if !self.has_content() => {
                let model = on(id);
                self.active = Some(model.clone());
                Login::Adopted(model)
            }
            _ => Login::AccessOnly,
        }
    }

    /// Access to `provider` was lost: an Active Model there is unset and any pending selection is
    /// discarded. The history stays. The launch's configured Model no longer counts `provider`
    /// among those that list it, and goes once none is left.
    pub fn lose(&mut self, provider: &str) {
        if self.active.as_ref().is_some_and(|m| m.provider == provider) {
            self.active = None;
        }
        if let Some(configured) = &mut self.configured {
            configured.model.providers.retain(|other| other != provider);
            if configured.model.providers.is_empty() {
                self.configured = None;
            }
        }
        self.pending = None;
    }

    /// `model` is no longer available: it is unset if active, and any pending selection is
    /// discarded.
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
        self.choose_recipient(model, false, false)
    }

    /// Leaving a Combo can change accounts even when both Models have the same Provider. With
    /// `reports`, earlier work of the Session has something to report yet, which goes where the
    /// conversation goes: that counts as content also in an empty Session.
    pub fn choose_recipient(
        &mut self,
        model: ModelRef,
        leaving_combo: bool,
        reports: bool,
    ) -> Choice {
        let same_provider = self
            .active
            .as_ref()
            .is_some_and(|active| active.provider == model.provider);
        if !(self.has_content() || reports) || (same_provider && !leaving_combo) {
            self.pending = None;
            self.configured = None;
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
            reports,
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
        self.configured = None;
        self.active = Some(model.clone());
        self.protect_transfer();
        Some(model)
    }

    /// Consent was refused: the pending Model is discarded and the selection stays.
    pub fn cancel(&mut self) -> Option<ModelRef> {
        self.pending.take().map(|(model, _)| model)
    }

    /// [`Session::submit_with`] with nothing attached.
    #[cfg(test)]
    pub fn submit(&mut self, prompt: &str, recipient: &str) -> Result<ModelRef, Denied> {
        self.submit_with(prompt, Vec::new(), recipient)
    }

    /// [`Session::submit_message`] of a typed `prompt`.
    #[cfg(test)]
    pub fn submit_with(
        &mut self,
        prompt: &str,
        attached: Vec<Attachment>,
        recipient: &str,
    ) -> Result<ModelRef, Denied> {
        self.submit_message(Message::User(prompt.to_owned()), attached, recipient)
    }

    /// Checks a submitted `prompt` to `recipient` immediately before it is sent, and returns the
    /// Model it may name. Its Turn starts, and it releases the wait for a prompt. A prompt waits
    /// for a running Turn to end. The files its mentions `attached` join the history just before
    /// it when its Turn completes.
    pub fn submit_message(
        &mut self,
        prompt: Message,
        attached: Vec<Attachment>,
        recipient: &str,
    ) -> Result<ModelRef, Denied> {
        if self.running.is_some() {
            return Err(Denied::TurnRunning);
        }
        let active = self.route(recipient)?;
        self.gate = PromptGate::Open;
        self.running = Some((attached, prompt));
        self.carried = std::mem::take(&mut self.notes);
        self.revision += 1;
        Ok(active)
    }

    /// Checks a helper's request to `recipient` immediately before it is sent, and returns the
    /// Model it may name. Every helper is checked alike, whatever it is for: only
    /// [`Session::submit_message`] releases the wait for a prompt.
    pub fn dispatch(&self, recipient: &str) -> Result<ModelRef, Denied> {
        let active = self.route(recipient)?;
        if self.gate != PromptGate::Open {
            return Err(Denied::AwaitingPrompt);
        }
        Ok(active)
    }

    /// An explicit context command can precede a prompt (ADR 0026). It never
    /// releases the gate for a helper or the first dispatch after a transfer.
    pub fn context_model(&self) -> Result<ModelRef, Denied> {
        let active = self.usable()?;
        if self.gate == PromptGate::Launch {
            return Ok(active.clone());
        }
        self.dispatch(&active.provider)
    }

    /// The Provider a request goes to: the Active Model's, or why there is none.
    pub fn recipient(&self) -> Result<String, Denied> {
        self.usable().map(|active| active.provider.clone())
    }

    /// The Active Model, or why there is none: no Model, or the launch's configured one without
    /// access.
    fn usable(&self) -> Result<&ModelRef, Denied> {
        match (&self.active, &self.configured) {
            (Some(active), _) => Ok(active),
            (None, Some(configured)) => Err(Denied::NotLoggedIn(configured.model.clone())),
            (None, None) => Err(Denied::NoModel),
        }
    }

    /// The Active Model, when `recipient` is its Provider.
    fn route(&self, recipient: &str) -> Result<ModelRef, Denied> {
        let active = self.usable()?.clone();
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
        self.complete_with(vec![Message::Assistant(reply.to_owned())]);
    }

    /// The running Turn completed, adding `messages` after its prompt: its replies' content
    /// blocks and the results that answered their tool uses.
    pub fn complete_with(&mut self, messages: Vec<Message>) {
        if let Some((attached, prompt)) = self.running.take() {
            if !attached.is_empty() {
                self.history.push(Message::Attached(attached));
            }
            push_prompt(&mut self.history, prompt);
            self.history.append(&mut self.carried);
            for message in messages {
                if let Message::Summary(summary) = message {
                    self.compact(summary);
                } else {
                    super::journal::push_message(&mut self.history, message);
                }
            }
            self.revision += 1;
        }
    }

    /// Keep the prompt and any completed tool exchanges after a failed request.
    pub fn retain_failed_turn(&mut self, saved: Vec<Message>) {
        super::journal::expand_replies(&mut self.history);
        self.complete_with(saved);
    }

    /// Drop an unsent or withdrawn prompt and its attachments.
    pub fn fail(&mut self) {
        if self.running.take().is_some() {
            // Its notes go with the next prompt instead.
            let mut notes = std::mem::take(&mut self.carried);
            notes.append(&mut self.notes);
            self.notes = notes;
            self.revision += 1;
        }
    }

    /// Compaction changes the context covered by any pending consent. It never
    /// changes the destination or releases the wait for a submitted prompt.
    pub fn compact(&mut self, summary: String) {
        self.context_anchor = ContextAnchor::default();
        self.restored_skills.collect_loads(&self.history);
        super::journal::compact(&mut self.history, summary);
        self.summarized_prefix = false;
        self.pending = None;
        self.revision += 1;
    }

    /// A transfer approved while opening a journal is protected like a Model switch.
    pub fn protect_transfer(&mut self) {
        self.gate = PromptGate::Transfer;
    }

    /// The Session is reopened with `history`, read back from its journal: no Turn runs, and the
    /// wait for a submitted prompt stays. The Active Model is the launch's. The shell's launch
    /// keeps its own selection whatever route the journal recorded, as choosing the Model at
    /// launch is the owner's (ADR 0036); a run that cannot ask for consent reopens with
    /// [`Session::reopen`].
    pub fn restore(&mut self, history: Vec<Message>) {
        if history.is_empty() {
            self.gate = PromptGate::Launch;
            self.restored_skills = RestoredSkills::default();
        }
        self.context_anchor = ContextAnchor::default();
        self.history = history;
        self.summarized_prefix = false;
        self.running = None;
        self.pending = None;
        self.revision += 1;
    }

    /// The Session is reopened with `history`, as [`Session::restore`] does, for a run that cannot
    /// ask for consent. The journal last sent the history to `route`, a Provider-qualified Model
    /// (ADR 0008, ADR 0036): sending it to an Active Model of another Provider is a transfer that
    /// needs consent (ADR 0010, part 3), which is returned, and nothing changes. Without an Active
    /// Model there is no destination to judge: the history is restored, and the dispatch check
    /// refuses each prompt as it does without one.
    pub fn reopen(&mut self, history: Vec<Message>, route: Option<&str>) -> Result<(), Consent> {
        let route = route.map(SelectedModel::parse);
        let recorded = route.as_ref().and_then(SelectedModel::provider);
        if let (Some(active), Some(recorded)) = (&self.active, recorded) {
            if !history.is_empty() && active.provider != recorded {
                return Err(Consent {
                    target: active.clone(),
                    messages: history.len(),
                    reports: false,
                });
            }
        }
        self.restore(history);
        Ok(())
    }
}

/// Who opened a Session: print mode or the shell, the comparator mode a client reproduces. The
/// journal records them as the entrypoints `sdk-cli` and `cli`, and every decision of a Session
/// that is not about an answer follows it. Actions start as print mode's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Entrypoint {
    /// `--continue` takes the project's newest Session of either kind or starts a new one.
    #[default]
    Print,
    /// `--continue` takes the project's newest shell Session or is refused.
    Shell,
}

#[cfg(test)]
mod tests;
