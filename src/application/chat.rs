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

impl Credential {
    pub fn api_key(secret: impl Into<String>) -> Credential {
        Credential {
            secret: secret.into(),
        }
    }

    pub fn secret(&self) -> &str {
        &self.secret
    }

    /// How the header names the access this credential gives.
    pub fn billing(&self) -> &'static str {
        "API Usage Billing"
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

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Unresolved(unresolved) => write!(f, "{}", describe(unresolved)),
            Refused::Consent { model, name } => write!(
                f,
                "Sending this conversation to {name} ({}::{}) needs your confirmation, which a \
                 non-interactive run cannot give. Nothing was sent.",
                model.provider, model.id
            ),
        }
    }
}

/// How the shell and the command line describe a selection that names no Model.
pub fn describe(unresolved: &Unresolved) -> String {
    match unresolved {
        Unresolved::Empty => "A model is named as <provider>::<model> or <model>".into(),
        Unresolved::NoProvider(provider) => format!("Not logged in to provider: {provider}"),
        Unresolved::Unknown(id) => format!("No provider offers the model {id}"),
        Unresolved::Ambiguous { id, providers } => format!(
            "More than one provider offers the model {id}: {}. Name one as <provider>::{id}",
            providers.join(", ")
        ),
    }
}

/// A request that passed the check, ready to be sent on any thread.
pub struct Turn {
    provider: Arc<dyn Provider>,
    credential: Credential,
    pub intent: Intent,
    pub request: Request,
}

impl Turn {
    pub fn recipient(&self) -> &str {
        self.provider.id()
    }

    /// Sends the request and reports the reply's parts as they arrive.
    pub fn run(&self, delta: &mut dyn FnMut(Delta)) -> Result<(), TurnError> {
        self.provider.stream(&self.request, &self.credential, delta)
    }
}

impl fmt::Debug for Turn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Turn")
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

    /// The Model `selected` names among the Providers the user has access to.
    pub fn resolve(&self, selected: &str) -> Result<ModelRef, Unresolved> {
        let offers: Vec<Offer> = self
            .access
            .iter()
            .map(|(provider, catalog)| Offer {
                provider,
                models: catalog.models.as_deref(),
            })
            .collect();
        SelectedModel::parse(selected).resolve(&offers)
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
        match self.session.choose(model) {
            Choice::Selected(model) => Ok(model),
            Choice::Confirm(consent) => {
                self.session.cancel();
                let name = self.name(&consent.target.provider).unwrap_or_default();
                Err(Refused::Consent {
                    name: name.to_owned(),
                    model: consent.target,
                })
            }
        }
    }

    pub fn confirm(&mut self) -> Option<ModelRef> {
        self.session.confirm()
    }

    pub fn cancel(&mut self) -> Option<ModelRef> {
        self.session.cancel()
    }

    /// The Turn for a submitted `prompt`: the history and the prompt, to the Active Model.
    pub fn submit(&mut self, prompt: &str) -> Result<Turn, Denied> {
        let recipient = self
            .session
            .active()
            .map(|model| model.provider.clone())
            .ok_or(Denied::NoModel)?;
        let mut turn = self.turn(Intent::Prompt, &recipient)?;
        turn.request.messages.push(Message::User(prompt.to_owned()));
        Ok(turn)
    }

    /// The Turn for a helper request with `intent` to `recipient`, carrying the history.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the helpers that send history are later tickets'")
    )]
    pub fn helper(&mut self, intent: Intent, recipient: &str) -> Result<Turn, Denied> {
        self.turn(intent, recipient)
    }

    fn turn(&mut self, intent: Intent, recipient: &str) -> Result<Turn, Denied> {
        let provider = self.provider(recipient).cloned();
        let credential = self.store.load(recipient);
        let (Some(provider), Some(credential)) = (provider, credential) else {
            return Err(match self.session.active() {
                Some(active) if active.provider != recipient => Denied::OtherProvider {
                    recipient: recipient.to_owned(),
                    active: active.provider.clone(),
                },
                _ => Denied::NoModel,
            });
        };
        let model = self.session.dispatch(intent, recipient)?;
        Ok(Turn {
            provider,
            credential,
            intent,
            request: Request {
                model: model.id,
                messages: self.session.history().to_vec(),
            },
        })
    }

    /// The reply to `prompt` completed.
    pub fn finish(&mut self, prompt: &str, reply: &str) {
        self.session.record(prompt, reply);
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

    /// The billing label of the Active Model's credential.
    pub fn billing(&self) -> Option<&'static str> {
        let active = self.session.active()?;
        self.store
            .load(&active.provider)
            .map(|credential| credential.billing())
    }
}

#[cfg(test)]
pub mod recording;
#[cfg(test)]
mod tests;
