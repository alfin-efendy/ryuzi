//! Chatting with Models of several Providers (ADR 0001): logging in to a Provider, selecting a
//! Model, the consent a transfer of history needs, and the check before every request. The shell,
//! print mode and tests drive the same use cases; only the Provider adapters and the credential
//! store differ.

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use super::retry::{Interrupt, Retrying};
use super::tools::{self, ToolSpec};
use crate::domain::action::ToolUse;
use crate::domain::context::{self, Context};
use crate::domain::model::{ModelRef, Offer, SelectedModel, Unconnected, Unresolved};
use crate::domain::session::{Choice, Denied, Login, Message, Session};
use crate::domain::turn::{Event, Reply, TurnError};

/// A Provider's API. Connecting reads its catalog and carries no Session content.
pub trait Provider: Send + Sync {
    /// The ID that `<provider-id>::<model-id>` names.
    fn id(&self) -> &str;
    /// The name the shell shows.
    fn name(&self) -> &str;
    /// Logs in with `credential` and reads the Provider's catalog.
    fn connect(&self, credential: &Credential) -> Result<Catalog, String>;
    /// The Model IDs the Provider lists before a login reads its catalog, `None` when it does not
    /// list them: by default any Model ID, as a Provider that takes any ID it is given does.
    fn unread(&self) -> Option<&[String]> {
        None
    }
    /// Sends `request`, with the retries ADR 0009 allows before response content, reports each
    /// part of the streamed reply, and each wait before a retry, to `delta` and the stream's
    /// events to `event` as they arrive, and returns the complete reply; `interrupt` ends it.
    fn stream(
        &self,
        request: &Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError>;
}

/// What a Provider offers: its Model IDs, `None` when it does not list them, and its Default
/// Model.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    pub models: Option<Vec<String>>,
    pub default: Option<String>,
}

/// One request: the Model ID, unchanged, the messages it carries, the tools it offers and the
/// Session's context around the messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub model: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolSpec>,
    pub context: Arc<Context>,
}

/// A part of a streamed reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delta {
    /// A text or thinking block started.
    BlockStart { thinking: bool },
    /// Text of the reply's text block.
    Text(String),
    /// Text of a thinking block.
    Thinking(String),
    /// The text or thinking block is complete.
    BlockEnd,
    /// The request failed before any response content and is sent again after this wait.
    Retry(Retrying),
    /// The wait is over and the request is being sent again.
    Resent,
    /// A tool use block of the named tool started.
    ToolStart(String),
    /// A part of the tool use's input JSON.
    ToolInput(String),
    /// The tool use block is complete.
    ToolUse(ToolUse),
}

/// A secret that gives access to a Provider. Only API keys exist so far.
#[derive(Clone, PartialEq, Eq)]
pub struct Credential {
    secret: String,
}

/// How the use of a credential is billed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Billing {
    /// By API usage, as an API key is.
    ApiUsage,
}

impl Credential {
    pub fn api_key(secret: impl Into<String>) -> Credential {
        Credential {
            secret: secret.into(),
        }
    }

    pub fn secret(&self) -> &str {
        &self.secret
    }

    pub fn billing(&self) -> Billing {
        Billing::ApiUsage
    }
}

impl fmt::Debug for Credential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Credential(..)")
    }
}

/// Where saved credentials are kept, one per Provider (ADR 0002). A credential that cannot be
/// protected, read or removed is an error, never a fallback.
pub trait CredentialStore: Send {
    /// The credential saved for `provider`, if there is one.
    fn load(&self, provider: &str) -> Result<Option<Credential>, StoreError>;
    /// Saves `credential` for `provider` in place of any it had; the others stay.
    fn save(&mut self, provider: &str, credential: &Credential) -> Result<(), StoreError>;
    /// Removes the credential saved for `provider`, and says whether there was one; the others
    /// stay.
    fn remove(&mut self, provider: &str) -> Result<bool, StoreError>;
}

/// Why a credential store failed, in words the user can act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError(pub String);

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where a Provider's credential comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// This environment variable, for this process only (ADR 0002, ADR 0010).
    Environment(String),
    /// The credential store.
    Saved,
}

/// A Provider's access as `auth status` reports it: its credential's source, if it has one, or
/// why its saved credential cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    pub id: String,
    pub name: String,
    pub source: Result<Option<Source>, StoreError>,
}

/// Why a login failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginError {
    UnknownProvider(String),
    /// No credential for the Provider of this name.
    NoCredential(String),
    /// The Provider of this name refused the login for this reason.
    Failed {
        name: String,
        reason: String,
    },
    /// The credential saved for the Provider of this name cannot be read.
    Unreadable {
        name: String,
        reason: String,
    },
    /// The credential entered for the Provider of this name was not saved, so nothing changed.
    NotSaved {
        name: String,
        reason: String,
    },
}

/// Why a logout failed: the credential saved for the Provider of this name stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogoutError {
    UnknownProvider(String),
    NotRemoved { name: String, reason: String },
}

/// What a logout that names no Provider did (ADR 0035).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BareLogout {
    /// It logged out of the active Provider, which has this name.
    LoggedOut(String),
    /// Several Providers are connected and none is active, so it logged out of none; holds each
    /// connected Provider's ID and name, in the chat's order.
    Unnamed(Vec<(String, String)>),
}

/// A login: the Provider's name and what it did to the selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedIn {
    pub name: String,
    pub login: Login,
}

/// Why a headless run cannot select a Model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    Unresolved(Unresolved),
    /// The selection would send the history to this Model of the Provider with this name, which
    /// needs consent that a headless run cannot give (ADR 0010).
    Consent {
        model: ModelRef,
        name: String,
    },
}

/// A request that passed the check, ready to be sent on any thread: a submitted prompt's, or a
/// helper's.
pub struct Outgoing {
    provider: Arc<dyn Provider>,
    credential: Credential,
    pub request: Request,
}

impl Outgoing {
    pub fn recipient(&self) -> &str {
        self.provider.id()
    }

    /// The messages the request carries: the history and the prompt.
    pub fn messages(&self) -> &[Message] {
        &self.request.messages
    }

    /// Sends the request, reports the reply's parts as they arrive, as the shell draws them, and
    /// returns the reply; `interrupt` ends it.
    pub fn run(
        &self,
        delta: &mut dyn FnMut(Delta),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        self.provider.stream(
            &self.request,
            &self.credential,
            delta,
            &mut |_| {},
            interrupt,
        )
    }

    /// Sends `messages` in place of the request's, to the same recipient and Model with the same
    /// tools: a request of the same Turn, such as one carrying tool results, which the Turn's
    /// dispatch check already covers. Reports the reply's parts to `delta` and the stream's events
    /// to `event` as they arrive, and returns the reply; `interrupt` ends it.
    pub fn continue_with(
        &self,
        messages: &[Message],
        delta: &mut dyn FnMut(Delta),
        event: &mut dyn FnMut(Event),
        interrupt: &Interrupt,
    ) -> Result<Reply, TurnError> {
        let request = Request {
            messages: messages.to_vec(),
            ..self.request.clone()
        };
        self.provider
            .stream(&request, &self.credential, delta, event, interrupt)
    }
}

impl fmt::Debug for Outgoing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Outgoing")
            .field("recipient", &self.recipient())
            .field("request", &self.request)
            .finish()
    }
}

/// The chat's Providers, its credentials, the Providers the user has access to with their
/// catalogs, and the Session.
pub struct Chat {
    providers: Vec<Arc<dyn Provider>>,
    store: Box<dyn CredentialStore>,
    /// Credentials from the environment, for this process only, each with its variable: they
    /// take precedence over saved ones and are never saved (ADR 0002, ADR 0010).
    environment: Vec<(String, String, Credential)>,
    access: Vec<(String, Catalog)>,
    session: Session,
    /// The tools a submitted prompt's request offers.
    tools: Vec<ToolSpec>,
    /// The context a submitted prompt's request carries.
    context: Arc<Context>,
}

impl Chat {
    pub fn new(providers: Vec<Arc<dyn Provider>>, store: Box<dyn CredentialStore>) -> Chat {
        Chat {
            providers,
            store,
            environment: Vec::new(),
            access: Vec::new(),
            session: Session::default(),
            tools: Vec::new(),
            context: Arc::default(),
        }
    }

    /// Offers `tools` with every submitted prompt from now on.
    pub fn offer(&mut self, tools: Vec<ToolSpec>) {
        self.tools = tools;
    }

    /// Sends `context` with every submitted prompt from now on.
    pub fn set_context(&mut self, context: Context) {
        self.context = Arc::new(context);
    }

    /// `dir` became a working directory of the Session (/add-dir). Before the Session's first
    /// request the environment message lists it; after one, that message stays as it was sent
    /// and the next prompt's request carries the comparator's environment update after the
    /// prompt, which the history keeps there (ADR 0048; evidence
    /// 1584c57c-c06a-4cd3-a62a-4ed1bdb9b278).
    pub fn add_directory(&mut self, dir: &Path) {
        if !self.session.is_empty() {
            let update = tools::directories_added(&[dir.to_path_buf()]);
            self.session.note(Message::System(update));
            return;
        }
        let mut context = (*self.context).clone();
        if let Some(environment) = &mut context.environment {
            *environment = context::with_directory(environment, dir);
        }
        self.context = Arc::new(context);
    }

    /// `dir` is no longer a working directory of the Session (the /permissions panel's Workspace
    /// tab): what [`Chat::add_directory`] would have told the Model and has not sent yet is taken
    /// back. What the comparator tells the Model of a folder removed is not measured.
    pub fn remove_directory(&mut self, dir: &Path) {
        let update = tools::directories_added(&[dir.to_path_buf()]);
        if self.session.withdraw(&Message::System(update)) || !self.session.is_empty() {
            return;
        }
        let mut context = (*self.context).clone();
        if let Some(environment) = &mut context.environment {
            *environment = context::without_directory(environment, dir);
        }
        self.context = Arc::new(context);
    }

    /// Uses `credential`, from the environment variable `variable`, for `provider` in this
    /// process: before a saved one, and never saved.
    pub fn use_environment(&mut self, provider: &str, variable: &str, credential: Credential) {
        self.environment.retain(|(id, _, _)| id != provider);
        self.environment
            .push((provider.to_owned(), variable.to_owned(), credential));
    }

    fn provider(&self, id: &str) -> Option<&Arc<dyn Provider>> {
        self.providers.iter().find(|provider| provider.id() == id)
    }

    /// The name of the Provider with this ID.
    pub fn name(&self, id: &str) -> Option<&str> {
        self.provider(id).map(|provider| provider.name())
    }

    /// The chat's Providers: each one's ID and name, in the order they were given.
    pub fn providers(&self) -> Vec<(String, String)> {
        self.providers
            .iter()
            .map(|provider| (provider.id().to_owned(), provider.name().to_owned()))
            .collect()
    }

    /// The credential `provider` uses and where it comes from: the environment's before a saved
    /// one (ADR 0010).
    fn credential(&self, provider: &str) -> Result<Option<(Credential, Source)>, StoreError> {
        let environment = self.environment.iter().find(|(id, _, _)| id == provider);
        if let Some((_, variable, credential)) = environment {
            return Ok(Some((
                credential.clone(),
                Source::Environment(variable.clone()),
            )));
        }
        Ok(self
            .store
            .load(provider)?
            .map(|credential| (credential, Source::Saved)))
    }

    /// Whether `provider` has a credential to log in with, from the environment or saved.
    pub fn has_credential(&self, provider: &str) -> bool {
        matches!(self.credential(provider), Ok(Some(_)))
    }

    /// Each Provider's access as `auth status` reports it.
    pub fn access(&self) -> Vec<Access> {
        self.providers
            .iter()
            .map(|provider| Access {
                id: provider.id().to_owned(),
                name: provider.name().to_owned(),
                source: self
                    .credential(provider.id())
                    .map(|found| found.map(|(_, source)| source)),
            })
            .collect()
    }

    /// Logs in to `provider` with its credential and reads its catalog; no Session content is
    /// sent.
    pub fn login(&mut self, provider: &str) -> Result<LoggedIn, LoginError> {
        let found = self
            .provider(provider)
            .cloned()
            .ok_or_else(|| LoginError::UnknownProvider(provider.to_owned()))?;
        let name = found.name().to_owned();
        let (credential, _) = self
            .credential(provider)
            .map_err(|error| LoginError::Unreadable {
                name: name.clone(),
                reason: error.0,
            })?
            .ok_or_else(|| LoginError::NoCredential(name.clone()))?;
        let catalog = found
            .connect(&credential)
            .map_err(|reason| LoginError::Failed {
                name: name.clone(),
                reason,
            })?;
        let login = self.session.login(
            provider,
            catalog.models.as_deref(),
            catalog.default.as_deref(),
        );
        self.access.retain(|(id, _)| id != provider);
        self.access.push((provider.to_owned(), catalog));
        Ok(LoggedIn { name, login })
    }

    /// Logs in to every Provider that has a credential, as a launch does, and returns the logins
    /// that failed for another reason than a missing credential.
    pub fn login_all(&mut self) -> Vec<LoginError> {
        let ids: Vec<String> = self
            .providers
            .iter()
            .map(|provider| provider.id().to_owned())
            .collect();
        ids.iter()
            .filter_map(|id| match self.login(id) {
                Ok(_) | Err(LoginError::NoCredential(_)) => None,
                Err(error) => Some(error),
            })
            .collect()
    }

    /// Saves `credential` for `provider`, entered at `/login`, then logs in with it. A credential
    /// that cannot be saved changes nothing: no plaintext fallback, and no login (ADR 0002).
    pub fn save_login(
        &mut self,
        provider: &str,
        credential: &Credential,
    ) -> Result<LoggedIn, LoginError> {
        let name = self
            .name(provider)
            .ok_or_else(|| LoginError::UnknownProvider(provider.to_owned()))?
            .to_owned();
        self.store
            .save(provider, credential)
            .map_err(|error| LoginError::NotSaved {
                name,
                reason: error.0,
            })?;
        self.login(provider)
    }

    /// Logs out of `provider`: its saved credential is removed, its environment credential is
    /// no longer used in this process, and its access goes, with an Active Model there; the
    /// history stays. A saved credential that cannot be removed changes nothing.
    pub fn logout(&mut self, provider: &str) -> Result<(), LogoutError> {
        let name = self
            .name(provider)
            .ok_or_else(|| LogoutError::UnknownProvider(provider.to_owned()))?
            .to_owned();
        self.store
            .remove(provider)
            .map_err(|error| LogoutError::NotRemoved {
                name,
                reason: error.0,
            })?;
        self.environment.retain(|(id, _, _)| id != provider);
        self.access.retain(|(id, _)| id != provider);
        self.session.lose(provider);
        Ok(())
    }

    /// A logout that names no Provider (ADR 0035): of the active Provider, the Active Model's, as
    /// naming it would, or with no Active Model the Provider of the launch's configured Model
    /// when it alone lists that Model, with or without access. With neither, several connected
    /// Providers are listed and nothing is logged out (ADR 0035's owner edit); one connected
    /// Provider counts as active, and with none connected the first Provider does, as the single
    /// Provider of a one-Provider build does, so that the measured logout keeps its line (both
    /// proposed for Decide).
    pub fn logout_active(&mut self) -> Result<BareLogout, LogoutError> {
        let provider = match self.session.recipient() {
            Ok(provider) => provider,
            Err(Denied::NotLoggedIn(model)) if model.providers.len() == 1 => {
                model.providers[0].clone()
            }
            Err(_) => {
                let named = |provider: &Arc<dyn Provider>| {
                    (provider.id().to_owned(), provider.name().to_owned())
                };
                let mut connected: Vec<(String, String)> = self
                    .providers
                    .iter()
                    .filter(|provider| self.has_access(provider.id()))
                    .map(named)
                    .collect();
                if connected.is_empty() {
                    connected.extend(self.providers.first().map(named));
                }
                match connected.len() {
                    1 => connected.remove(0).0,
                    _ => return Ok(BareLogout::Unnamed(connected)),
                }
            }
        };
        self.logout(&provider)?;
        let name = self.name(&provider).unwrap_or_default().to_owned();
        Ok(BareLogout::LoggedOut(name))
    }

    /// `model` is no longer offered.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "no catalog refresh reports a removed Model yet (M3's resume)"
        )
    )]
    pub fn forget_model(&mut self, model: &ModelRef) {
        for (provider, catalog) in &mut self.access {
            if *provider == model.provider {
                if let Some(models) = &mut catalog.models {
                    models.retain(|id| *id != model.id);
                }
                if catalog.default.as_ref() == Some(&model.id) {
                    catalog.default = None;
                }
            }
        }
        self.session.remove_model(model);
    }

    /// Every Provider of the chat as a selection is resolved against it, in the chat's order: with
    /// access, the IDs its catalog lists; without, none read yet, so what it lists before its
    /// catalog is read: every ID, or for a Provider that lists only its catalog's, none.
    fn offers(&self) -> Vec<Offer<'_>> {
        self.providers
            .iter()
            .map(|provider| {
                let catalog = self.access.iter().find(|(id, _)| id == provider.id());
                Offer {
                    provider: provider.id(),
                    models: match catalog {
                        Some((_, catalog)) => catalog.models.as_deref(),
                        None => provider.unread(),
                    },
                    connected: catalog.is_some(),
                }
            })
            .collect()
    }

    fn has_access(&self, provider: &str) -> bool {
        self.access.iter().any(|(id, _)| id == provider)
    }

    /// The Model `selected` names, by the one resolver every caller uses (ADR 0036).
    pub fn resolve(&self, selected: &str) -> Result<ModelRef, Unresolved> {
        let active = self.session.active().map(|model| model.provider.as_str());
        SelectedModel::parse(selected).resolve(active, &self.offers())
    }

    /// An explicit selection from the shell, which can ask for consent.
    pub fn choose(&mut self, selected: &str) -> Result<Choice, Unresolved> {
        let model = self.resolve(selected)?;
        Ok(self.session.choose(model))
    }

    /// A selection that cannot ask for consent: the launch's configured Model, in the shell or in
    /// print mode, resolved by the one resolver with no Provider active yet (ADR 0036). One that
    /// would need consent is refused and changes nothing. In an empty Session, a Model that only
    /// Providers without access list is kept as the launch's configured Model until a login gives
    /// access. Returns the ID of the Model selected.
    pub fn choose_headless(&mut self, selected: &str) -> Result<String, Refused> {
        let selection = SelectedModel::parse(selected);
        let model = match selection.resolve(None, &self.offers()) {
            Ok(model) => model,
            Err(Unresolved::NotConnected(model)) if self.session.is_empty() => {
                let id = model.id.clone();
                self.session.configure(model, selection.is_qualified());
                return Ok(id);
            }
            Err(unresolved) => return Err(Refused::Unresolved(unresolved)),
        };
        let target = match self.session.choose(model) {
            Choice::Selected(model) => return Ok(model.id),
            Choice::Confirm(consent) => {
                self.session.cancel();
                consent.target
            }
            Choice::Wait(target) => target,
        };
        let name = self.name(&target.provider).unwrap_or_default();
        Err(Refused::Consent {
            name: name.to_owned(),
            model: target,
        })
    }

    pub fn confirm(&mut self) -> Option<ModelRef> {
        self.session.confirm()
    }

    pub fn cancel(&mut self) -> Option<ModelRef> {
        self.session.cancel()
    }

    /// The request for a submitted `prompt`, which starts its Turn: the history and the prompt,
    /// to the Active Model.
    pub fn submit(&mut self, prompt: &str) -> Result<Outgoing, Denied> {
        let recipient = self.session.recipient()?;
        let (provider, credential) = self.route(&recipient)?;
        let mut messages = self.session.history().to_vec();
        let model = self.session.submit(prompt, &recipient)?;
        messages.push(Message::User(prompt.to_owned()));
        messages.extend(self.session.carried().iter().cloned());
        Ok(Outgoing {
            provider,
            credential,
            request: Request {
                model: model.id,
                messages,
                tools: self.tools.clone(),
                context: self.context.clone(),
            },
        })
    }

    /// The request of a helper (compaction, a suggestion, a fallback, a delegated task) to
    /// `recipient`, carrying the history. Every helper passes the same check.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the helpers that send history are later tickets'; each adds its request here"
        )
    )]
    pub fn helper(&self, recipient: &str) -> Result<Outgoing, Denied> {
        let (provider, credential) = self.route(recipient)?;
        let model = self.session.dispatch(recipient)?;
        Ok(Outgoing {
            provider,
            credential,
            request: Request {
                model: model.id,
                messages: self.session.history().to_vec(),
                tools: Vec::new(),
                context: Arc::default(),
            },
        })
    }

    /// The adapter and the credential for a request to `recipient`, which needs access to it.
    fn route(&self, recipient: &str) -> Result<(Arc<dyn Provider>, Credential), Denied> {
        let provider = self.provider(recipient).cloned();
        let credential = self.credential(recipient).ok().flatten();
        match (provider, credential.map(|(credential, _)| credential)) {
            (Some(provider), Some(credential)) if self.has_access(recipient) => {
                Ok((provider, credential))
            }
            _ => Err(match self.session.active() {
                None => match self.session.recipient() {
                    Err(denied) => denied,
                    Ok(_) => Denied::NoModel,
                },
                Some(active) if active.provider != recipient => Denied::OtherProvider {
                    recipient: recipient.to_owned(),
                    active: active.provider.clone(),
                },
                Some(active) => Denied::NotLoggedIn(Unconnected {
                    id: active.id.clone(),
                    providers: vec![recipient.to_owned()],
                }),
            }),
        }
    }

    /// The running Turn's reply completed as `reply`.
    pub fn finish(&mut self, reply: &str) {
        self.session.complete(reply);
    }

    /// The running Turn completed, adding `messages` after its prompt: its replies' blocks and
    /// the results that answered their tool uses.
    pub fn finish_with(&mut self, messages: Vec<Message>) {
        self.session.complete_with(messages);
    }

    /// The running Turn ended without a reply.
    pub fn fail(&mut self) {
        self.session.fail();
    }

    /// The Session reopened from its journal holds `history`, which the next prompt's request
    /// carries before it.
    pub fn restore(&mut self, history: Vec<Message>) {
        self.session.restore(history);
    }

    pub fn active(&self) -> Option<&ModelRef> {
        self.session.active()
    }

    /// The ID of the Session's Model: the Active Model's, or the launch's configured one's.
    pub fn model_id(&self) -> Option<&str> {
        self.session.model_id()
    }

    #[cfg(test)]
    pub fn pending(&self) -> Option<&ModelRef> {
        self.session.pending()
    }

    #[cfg(test)]
    pub fn history(&self) -> &[Message] {
        self.session.history()
    }

    /// How requests to the Session's Model are billed: as its credential is, or by API usage while
    /// it has none, as the comparator labels its model without a key (evidence
    /// 9ee8894d-0f40-4e93-ae0e-7eb65adb07fa, x-model-no-key).
    pub fn billing(&self) -> Option<Billing> {
        self.session.model_id()?;
        let credential = match self.session.active() {
            Some(active) => self.credential(&active.provider).ok().flatten(),
            None => None,
        };
        Some(credential.map_or(Billing::ApiUsage, |(credential, _)| credential.billing()))
    }
}

#[cfg(test)]
mod tests;
