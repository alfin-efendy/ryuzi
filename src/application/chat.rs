//! Chatting with Models of several Providers (ADR 0001): logging in to a Provider, selecting a
//! Model, the consent a transfer of history needs, and the check before every request. The shell,
//! print mode and tests drive the same use cases; only the Provider adapters and the credential
//! store differ.

use std::fmt;
use std::sync::Arc;

use crate::domain::model::{ModelRef, Offer, SelectedModel, Unresolved};
use crate::domain::session::{Choice, Denied, Intent, Login, Message, Session};
use crate::domain::turn::TurnError;

/// A Provider's API. Connecting reads its catalog and carries no Session content.
pub trait Provider: Send + Sync {
    /// The ID that `<provider-id>::<model-id>` names.
    fn id(&self) -> &str;
    /// The name the shell shows.
    fn name(&self) -> &str;
    /// Logs in with `credential` and reads the Provider's catalog.
    fn connect(&self, credential: &Credential) -> Result<Catalog, String>;
    /// Sends `request` and reports each part of the streamed reply as it arrives.
    fn stream(
        &self,
        request: &Request,
        credential: &Credential,
        delta: &mut dyn FnMut(Delta),
    ) -> Result<(), TurnError>;
}

/// What a Provider offers: its Model IDs, `None` when it does not list them, and its Default
/// Model.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    pub models: Option<Vec<String>>,
    pub default: Option<String>,
}

/// One request: the Model ID, unchanged, and the messages it carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub model: String,
    pub messages: Vec<Message>,
}

/// A part of a streamed reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delta {
    /// Text of the reply's text block.
    Text(String),
    /// The text block is complete.
    BlockEnd,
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

/// Where credentials are kept.
pub trait CredentialStore: Send {
    fn load(&self, provider: &str) -> Option<Credential>;
    fn remove(&mut self, provider: &str);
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
    pub intent: Intent,
    pub request: Request,
}

impl Outgoing {
    pub fn recipient(&self) -> &str {
        self.provider.id()
    }

    /// Sends the request and reports the reply's parts as they arrive.
    pub fn run(&self, delta: &mut dyn FnMut(Delta)) -> Result<(), TurnError> {
        self.provider.stream(&self.request, &self.credential, delta)
    }
}

impl fmt::Debug for Outgoing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Outgoing")
            .field("recipient", &self.recipient())
            .field("intent", &self.intent)
            .field("request", &self.request)
            .finish()
    }
}

/// The chat's Providers, its credentials, the Providers the user has access to with their
/// catalogs, and the Session.
pub struct Chat {
    providers: Vec<Arc<dyn Provider>>,
    store: Box<dyn CredentialStore>,
    access: Vec<(String, Catalog)>,
    session: Session,
}

impl Chat {
    pub fn new(providers: Vec<Arc<dyn Provider>>, store: Box<dyn CredentialStore>) -> Chat {
        Chat {
            providers,
            store,
            access: Vec::new(),
            session: Session::default(),
        }
    }

    fn provider(&self, id: &str) -> Option<&Arc<dyn Provider>> {
        self.providers.iter().find(|provider| provider.id() == id)
    }

    /// The name of the Provider with this ID.
    pub fn name(&self, id: &str) -> Option<&str> {
        self.provider(id).map(|provider| provider.name())
    }

    /// Logs in to `provider` with its stored credential and reads its catalog; no Session content
    /// is sent.
    pub fn login(&mut self, provider: &str) -> Result<LoggedIn, LoginError> {
        let found = self
            .provider(provider)
            .cloned()
            .ok_or_else(|| LoginError::UnknownProvider(provider.to_owned()))?;
        let name = found.name().to_owned();
        let credential = self
            .store
            .load(provider)
            .ok_or_else(|| LoginError::NoCredential(name.clone()))?;
        let catalog = found
            .connect(&credential)
            .map_err(|reason| LoginError::Failed {
                name: name.clone(),
                reason,
            })?;
        let default = catalog.default.clone();
        self.access.retain(|(id, _)| id != provider);
        self.access.push((provider.to_owned(), catalog));
        let login = self.session.login(provider, default.as_deref());
        Ok(LoggedIn { name, login })
    }

    /// Logs out of `provider`: its credential and access go, and so does an Active Model there.
    pub fn logout(&mut self, provider: &str) {
        self.store.remove(provider);
        self.access.retain(|(id, _)| id != provider);
        self.session.lose(provider);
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

    /// The Providers the user has access to, with their catalogs, as a selection is resolved.
    fn offers(&self) -> Vec<Offer<'_>> {
        self.access
            .iter()
            .map(|(provider, catalog)| Offer {
                provider,
                models: catalog.models.as_deref(),
            })
            .collect()
    }

    fn has_access(&self, provider: &str) -> bool {
        self.access.iter().any(|(id, _)| id == provider)
    }

    /// The Model `selected` names among the Providers the user has access to.
    pub fn resolve(&self, selected: &str) -> Result<ModelRef, Unresolved> {
        SelectedModel::parse(selected).resolve(&self.offers())
    }

    /// The Model a launch's configuration names (`--model`, `ANTHROPIC_MODEL` or a settings
    /// file): among the Providers the user has access to, and otherwise among the chat's other
    /// Providers, as the comparator shows the model its configuration names before any login
    /// (evidence 9ee8894d-0f40-4e93-ae0e-7eb65adb07fa, x-model-no-key).
    pub fn resolve_configured(&self, selected: &str) -> Result<ModelRef, Unresolved> {
        let unread: Vec<&str> = self
            .providers
            .iter()
            .map(|provider| provider.id())
            .filter(|id| !self.has_access(id))
            .collect();
        SelectedModel::parse(selected).resolve_configured(&self.offers(), &unread)
    }

    /// The launch's configured Model, selected in the empty Session, where it needs no consent.
    /// Until a login gives access to its Provider, nothing is sent to it.
    pub fn configure(&mut self, selected: &str) -> Result<Choice, Unresolved> {
        let model = self.resolve_configured(selected)?;
        Ok(self.session.choose(model))
    }

    /// An explicit selection from the shell, which can ask for consent.
    pub fn choose(&mut self, selected: &str) -> Result<Choice, Unresolved> {
        let model = self.resolve(selected)?;
        Ok(self.session.choose(model))
    }

    /// A selection in a run that cannot ask for consent: one that would need it is refused and
    /// changes nothing.
    pub fn choose_headless(&mut self, selected: &str) -> Result<ModelRef, Refused> {
        let model = self.resolve(selected).map_err(Refused::Unresolved)?;
        let target = match self.session.choose(model) {
            Choice::Selected(model) => return Ok(model),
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
        let recipient = self
            .session
            .active()
            .map(|model| model.provider.clone())
            .ok_or(Denied::NoModel)?;
        let (provider, credential) = self.route(&recipient)?;
        let mut messages = self.session.history().to_vec();
        let model = self.session.submit(prompt, &recipient)?;
        messages.push(Message::User(prompt.to_owned()));
        Ok(Outgoing {
            provider,
            credential,
            intent: Intent::Prompt,
            request: Request {
                model: model.id,
                messages,
            },
        })
    }

    /// The request for a helper with `intent` to `recipient`, carrying the history.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the helpers that send history are later tickets'")
    )]
    pub fn helper(&self, intent: Intent, recipient: &str) -> Result<Outgoing, Denied> {
        let (provider, credential) = self.route(recipient)?;
        let model = self.session.dispatch(intent, recipient)?;
        Ok(Outgoing {
            provider,
            credential,
            intent,
            request: Request {
                model: model.id,
                messages: self.session.history().to_vec(),
            },
        })
    }

    /// The adapter and the credential for a request to `recipient`, which needs access to it.
    fn route(&self, recipient: &str) -> Result<(Arc<dyn Provider>, Credential), Denied> {
        let provider = self.provider(recipient).cloned();
        let credential = self.store.load(recipient);
        match (provider, credential) {
            (Some(provider), Some(credential)) if self.has_access(recipient) => {
                Ok((provider, credential))
            }
            _ => Err(match self.session.active() {
                Some(active) if active.provider != recipient => Denied::OtherProvider {
                    recipient: recipient.to_owned(),
                    active: active.provider.clone(),
                },
                Some(_) => Denied::NotLoggedIn(recipient.to_owned()),
                None => Denied::NoModel,
            }),
        }
    }

    /// The running Turn's reply completed as `reply`.
    pub fn finish(&mut self, reply: &str) {
        self.session.complete(reply);
    }

    /// The running Turn ended without a reply.
    pub fn fail(&mut self) {
        self.session.fail();
    }

    pub fn active(&self) -> Option<&ModelRef> {
        self.session.active()
    }

    #[cfg(test)]
    pub fn pending(&self) -> Option<&ModelRef> {
        self.session.pending()
    }

    #[cfg(test)]
    pub fn history(&self) -> &[Message] {
        self.session.history()
    }

    /// How requests to the Active Model are billed: as its credential is, or by API usage while
    /// it has none, as the comparator labels its model without a key (evidence
    /// 9ee8894d-0f40-4e93-ae0e-7eb65adb07fa, x-model-no-key).
    pub fn billing(&self) -> Option<Billing> {
        let active = self.session.active()?;
        Some(
            self.store
                .load(&active.provider)
                .map_or(Billing::ApiUsage, |credential| credential.billing()),
        )
    }
}

#[cfg(test)]
mod tests;
