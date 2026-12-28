//! The shell's Provider access (D52): the engine's Chat step, which a client runs before its
//! launch dialogs, and the selection of the launch's Model or Combo on that Chat, which the
//! assembly makes once the client has applied the keys it approved and signed in.

use std::sync::Arc;

use super::{Access, Failure};
use crate::application::chat::{Chat, Credential, CredentialStore, Provider, Refused};
use crate::application::combo::Combo;
use crate::application::model::{ModelSources, Origin};

/// The Chat over `providers` and `store`, with `anthropic_fetch_model`, the Model Anthropic
/// fetches with. It applies no environment key and signs in to no Provider: a client that asks
/// about the environment's keys applies the approved ones with [`Chat::use_environment`] and
/// signs in with [`Chat::login_all`].
pub fn chat(
    providers: Vec<Arc<dyn Provider>>,
    store: Box<dyn CredentialStore>,
    anthropic_fetch_model: Option<String>,
) -> Chat {
    Chat::new(providers, store).with_anthropic_fetch_model(anthropic_fetch_model)
}

/// How a launch reads the Combo it names: the Combo and the keys of its targets, or why not.
pub type Combos<'a> = &'a dyn Fn(&str) -> Result<(Combo, Vec<Credential>), String>;

/// A client's Provider access when the assembly selects the launch's Model, as the shell's: the
/// Chat from [`chat`] after the client applied the keys it approved and signed in, the Model
/// options, the route the reopened journal recorded last, how a Combo is read, and the public
/// Provider available without sign-in.
pub struct Selecting<'a> {
    pub chat: Chat,
    pub sources: ModelSources,
    /// The Model family the definition of the main conversation's agent names, unless `--model`
    /// names a Model ([`Chat::main_family`]).
    pub family: Option<String>,
    pub route: Option<String>,
    pub combos: Combos<'a>,
    pub public: Arc<dyn Provider>,
}

impl Access for Selecting<'_> {
    fn chat(self) -> Result<(Chat, Option<Selection>), Failure> {
        let Selecting {
            mut chat,
            sources,
            family,
            route,
            combos,
            public,
        } = self;
        let family = family.as_deref();
        let selection = select(
            &mut chat,
            sources,
            family,
            route.as_deref(),
            combos,
            &public,
        );
        Ok((chat, Some(selection)))
    }
}

/// What the launch's selection made of its Model options.
pub struct Selection {
    /// The Model options, which the Model picker reads later.
    pub sources: ModelSources,
    /// The option that named the Model or Combo selected; `None` when nothing was selected.
    pub origin: Option<Origin>,
    /// Why the Model or Combo the options named was not selected.
    pub refusal: Option<Refusal>,
}

/// Why a launch's Model or Combo was not selected.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The Combo could not be read or selected, in the words of its reading or its selection.
    Combo(String),
    /// The resolver refused the Model.
    Model(Refused),
}

/// Selects in the empty Session of `chat` the Model or Combo `sources` name, with `route` the
/// route the reopened journal recorded last, by the one resolver (ADR 0036). A recorded route
/// that is no longer available gives way to the other options. The Model `family` the main
/// agent's definition names then takes a Model of the Provider those options choose
/// ([`Chat::main_family`]), but for a Combo, which names its own Models. A Combo is read with `combos`.
/// Register `public` for the picker even when no Model is configured. Options that name no Model leave
/// the Session without one, and a refused Model or Combo comes back as the refusal.
pub fn select(
    chat: &mut Chat,
    mut sources: ModelSources,
    family: Option<&str>,
    route: Option<&str>,
    combos: Combos<'_>,
    public: &Arc<dyn Provider>,
) -> Selection {
    chat.register_public(public.clone());
    let mut picked = sources.pick_beside(family, route);
    if let Some((id, Origin::Session)) = &picked {
        if !chat.recorded_available(id) {
            picked = sources.pick_beside(family, None);
        }
    }
    if let (Some(family), Some((selected, origin))) = (family, &mut picked) {
        let member = chat.main_family(family, selected);
        if member != *selected {
            (*selected, *origin) = (member, Origin::Option);
        }
        if *origin == Origin::Option {
            sources.option = Some(selected.clone());
        }
    }
    let (origin, refusal) = match picked {
        None => (None, None),
        Some((selected, origin)) if selected.starts_with("combo::") => {
            let route =
                combos(&selected[7..]).and_then(|(combo, keys)| chat.select_combo(combo, keys));
            match route {
                Ok(_) => (Some(origin), None),
                Err(message) => (None, Some(Refusal::Combo(message))),
            }
        }
        Some((selected, origin)) => match chat.choose_headless(&selected) {
            Ok(_) => (Some(origin), None),
            Err(refused) => (None, Some(Refusal::Model(refused))),
        },
    };
    Selection {
        sources,
        origin,
        refusal,
    }
}
