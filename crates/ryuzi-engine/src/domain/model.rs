//! Model identity (ADR 0001): an ID is used as the user gives it, with no built-in list or alias,
//! and `<provider-id>::<model-id>` names the Provider it belongs to. Only the first `::` separates
//! the Provider. One resolver serves every caller (ADR 0036): a bare ID goes to the active
//! Provider when it serves the ID, else to the one connected Provider that serves it; an ID
//! several connected Providers serve names no destination and fails without dispatch.

/// A Model as selected: the Provider it names, if any, and its ID unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedModel {
    provider: Option<String>,
    id: String,
}

/// A Model on a Provider: the request's destination and the ID it sends unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRef {
    pub provider: String,
    pub id: String,
}

/// A Provider as a selection is resolved against it: its ID, the Model IDs its catalog lists,
/// `None` when the Provider does not list them or its catalog is unread, and whether the user has
/// access to it.
#[derive(Debug, Clone, Copy)]
pub struct Offer<'a> {
    pub provider: &'a str,
    pub models: Option<&'a [String]>,
    pub connected: bool,
}

impl Offer<'_> {
    /// Whether this Provider lists `id`: its catalog names it, or it lists no IDs.
    pub fn lists(&self, id: &str) -> bool {
        self.models
            .is_none_or(|models| models.iter().any(|model| model == id))
    }
}

/// A Model that only Providers without access list: its ID and those Providers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unconnected {
    pub id: String,
    pub providers: Vec<String>,
}

/// Why a selection names no Model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unresolved {
    /// The Provider part or the Model part is empty.
    Empty,
    /// The selection names a Provider that is not one of the chat's.
    NoProvider(String),
    /// No Provider lists the bare ID.
    Unknown(String),
    /// More than one connected Provider serves the bare ID, and the active one does not; holds the
    /// ID and those Providers.
    Ambiguous { id: String, providers: Vec<String> },
    /// Only Providers the user has no access to list the ID, or the qualified Provider has none.
    NotConnected(Unconnected),
}

impl ModelRef {
    /// The selector that names this Model with its Provider, `<provider-id>::<model-id>`, as
    /// [`SelectedModel::parse`] reads it back.
    pub fn qualified(&self) -> String {
        format!("{}::{}", self.provider, self.id)
    }
}

impl SelectedModel {
    /// Reads `selected`, splitting it at its first `::`.
    pub fn parse(selected: &str) -> SelectedModel {
        match selected.split_once("::") {
            Some((provider, id)) => SelectedModel {
                provider: Some(provider.to_owned()),
                id: id.to_owned(),
            },
            None => SelectedModel {
                provider: None,
                id: selected.to_owned(),
            },
        }
    }

    /// Whether the selection names its Provider.
    pub fn is_qualified(&self) -> bool {
        self.provider.is_some()
    }

    /// The Provider a qualified selection names.
    pub fn provider(&self) -> Option<&str> {
        self.provider.as_deref()
    }

    /// The Model this selection names among the chat's Providers, `offers`, with `active` the
    /// Provider of the Active Model, if any (ADR 0036). A qualified ID needs its Provider among
    /// them, with access, and is sent as given; OpenCode Go's also needs its catalog to list it
    /// (ADR 0084). A bare ID goes to the active Provider when it serves the ID, else to the one
    /// connected Provider that serves it; several are ambiguous.
    /// With none, the Providers without access that list it are named, and with none of those
    /// either, the ID is unknown.
    pub fn resolve(&self, active: Option<&str>, offers: &[Offer]) -> Result<ModelRef, Unresolved> {
        if self.id.is_empty() || self.provider.as_deref() == Some("") {
            return Err(Unresolved::Empty);
        }
        let model = |provider: &str| ModelRef {
            provider: provider.to_owned(),
            id: self.id.clone(),
        };
        let unconnected = |providers: Vec<&str>| {
            Unresolved::NotConnected(Unconnected {
                id: self.id.clone(),
                providers: providers.into_iter().map(str::to_owned).collect(),
            })
        };
        if let Some(named) = &self.provider {
            return match offers.iter().find(|offer| offer.provider == named) {
                // Go accepts only the exact IDs from its public catalog (ADR 0084).
                Some(offer)
                    if offer.connected && named == "opencode-go" && !offer.lists(&self.id) =>
                {
                    Err(Unresolved::Unknown(model(named).qualified()))
                }
                Some(offer) if offer.connected => Ok(model(named)),
                Some(_) => Err(unconnected(vec![named])),
                None => Err(Unresolved::NoProvider(named.clone())),
            };
        }
        let listing = |connected: bool| -> Vec<&str> {
            offers
                .iter()
                .filter(|offer| offer.connected == connected && offer.lists(&self.id))
                .map(|offer| offer.provider)
                .collect()
        };
        let serving = listing(true);
        if let Some(active) = active.filter(|active| serving.contains(active)) {
            return Ok(model(active));
        }
        match serving.as_slice() {
            [one] => Ok(model(one)),
            [] => match listing(false) {
                without if without.is_empty() => Err(Unresolved::Unknown(self.id.clone())),
                without => Err(unconnected(without)),
            },
            many => Err(Unresolved::Ambiguous {
                id: self.id.clone(),
                providers: many.iter().map(|provider| provider.to_string()).collect(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(selected: &str, offers: &[Offer]) -> Result<ModelRef, Unresolved> {
        SelectedModel::parse(selected).resolve(None, offers)
    }

    fn on(provider: &str, id: &str) -> Result<ModelRef, Unresolved> {
        Ok(ModelRef {
            provider: provider.to_owned(),
            id: id.to_owned(),
        })
    }

    fn not_connected(id: &str, providers: &[&str]) -> Result<ModelRef, Unresolved> {
        Err(Unresolved::NotConnected(Unconnected {
            id: id.to_owned(),
            providers: providers
                .iter()
                .map(|provider| provider.to_string())
                .collect(),
        }))
    }

    /// The environment's Anthropic adapter with access: its catalog lists no IDs.
    const ANTHROPIC: Offer = Offer {
        provider: "anthropic",
        models: None,
        connected: true,
    };

    #[test]
    fn a_bare_id_belongs_to_the_only_provider_unchanged() {
        assert_eq!(
            resolve("claude-sonnet-4-6", &[ANTHROPIC]),
            on("anthropic", "claude-sonnet-4-6")
        );
        assert_eq!(
            resolve("sonnet[1m]", &[ANTHROPIC]),
            on("anthropic", "sonnet[1m]")
        );
    }

    #[test]
    fn only_the_first_separator_names_the_provider() {
        assert_eq!(
            resolve("anthropic::claude-sonnet-4-6", &[ANTHROPIC]),
            on("anthropic", "claude-sonnet-4-6")
        );
        assert_eq!(
            resolve("anthropic::vendor::model", &[ANTHROPIC]),
            on("anthropic", "vendor::model")
        );
    }

    /// A Model's qualified form names its Provider and reads back as the same Model, an ID with
    /// its own `::` included.
    #[test]
    fn a_qualified_model_reads_back_as_itself() {
        for (provider, id) in [
            ("anthropic", "claude-sonnet-4-6"),
            ("openai", "vendor::model"),
        ] {
            let model = on(provider, id).unwrap();
            let qualified = model.qualified();
            assert_eq!(qualified, format!("{provider}::{id}"));
            assert_eq!(SelectedModel::parse(&qualified).provider(), Some(provider));
            let offer = Offer {
                provider,
                ..ANTHROPIC
            };
            assert_eq!(resolve(&qualified, &[offer]), Ok(model));
        }
    }

    #[test]
    fn another_provider_or_an_empty_part_is_not_sent() {
        assert_eq!(
            resolve("openai::gpt-5", &[ANTHROPIC]),
            Err(Unresolved::NoProvider("openai".into()))
        );
        assert_eq!(
            resolve("::claude-sonnet-4-6", &[ANTHROPIC]),
            Err(Unresolved::Empty)
        );
        assert_eq!(resolve("anthropic::", &[ANTHROPIC]), Err(Unresolved::Empty));
        assert_eq!(resolve("", &[ANTHROPIC]), Err(Unresolved::Empty));
        assert_eq!(
            resolve("claude-sonnet-4-6", &[]),
            Err(Unresolved::Unknown("claude-sonnet-4-6".into()))
        );
    }

    #[test]
    fn a_bare_id_in_two_catalogs_is_ambiguous_and_a_qualified_one_is_not() {
        let both = ["org/model".to_owned(), "a-only".to_owned()];
        let b = ["org/model".to_owned(), "org::model".to_owned()];
        let offers = [
            Offer {
                provider: "provider-a",
                models: Some(&both),
                connected: true,
            },
            Offer {
                provider: "provider-b",
                models: Some(&b),
                connected: true,
            },
        ];
        assert_eq!(
            resolve("org/model", &offers),
            Err(Unresolved::Ambiguous {
                id: "org/model".into(),
                providers: vec!["provider-a".into(), "provider-b".into()],
            })
        );
        assert_eq!(
            resolve("provider-b::org/model", &offers),
            on("provider-b", "org/model")
        );
        assert_eq!(resolve("a-only", &offers), on("provider-a", "a-only"));
        assert_eq!(
            resolve("provider-b::org::model", &offers),
            on("provider-b", "org::model")
        );
        // A bare ID that holds '::' names its first part as the Provider.
        assert_eq!(
            resolve("org::model", &offers),
            Err(Unresolved::NoProvider("org".into()))
        );
        assert_eq!(
            resolve("nowhere", &offers),
            Err(Unresolved::Unknown("nowhere".into()))
        );
    }

    #[test]
    fn a_provider_that_does_not_list_its_models_offers_any_bare_id() {
        let listed = ["listed".to_owned()];
        let offers = [
            Offer {
                provider: "listing",
                models: Some(&listed),
                connected: true,
            },
            ANTHROPIC,
        ];
        assert_eq!(resolve("other", &offers), on("anthropic", "other"));
        assert_eq!(
            resolve("listed", &offers),
            Err(Unresolved::Ambiguous {
                id: "listed".into(),
                providers: vec!["listing".into(), "anthropic".into()],
            })
        );
    }

    /// ADR 0036, rules 1 to 3: the active Provider first, then the one connected Provider that
    /// serves the ID; with several and no active one serving it, ambiguous, as at launch, where no
    /// Provider is active yet.
    #[test]
    fn a_bare_id_goes_to_the_active_provider_then_to_the_one_connected_provider_that_serves_it() {
        let a = ["org/model".to_owned(), "a-only".to_owned()];
        let b = ["org/model".to_owned(), "b-only".to_owned()];
        let c = ["c-only".to_owned()];
        let offers = [
            Offer {
                provider: "provider-a",
                models: Some(&a),
                connected: true,
            },
            Offer {
                provider: "provider-b",
                models: Some(&b),
                connected: true,
            },
            Offer {
                provider: "provider-c",
                models: Some(&c),
                connected: true,
            },
        ];
        let from = |active: Option<&str>, selected: &str| {
            SelectedModel::parse(selected).resolve(active, &offers)
        };
        assert_eq!(
            from(Some("provider-b"), "org/model"),
            on("provider-b", "org/model")
        );
        assert_eq!(
            from(Some("provider-a"), "org/model"),
            on("provider-a", "org/model")
        );
        // The active Provider does not serve it: the one connected Provider that does.
        assert_eq!(
            from(Some("provider-c"), "b-only"),
            on("provider-b", "b-only")
        );
        assert_eq!(
            from(Some("provider-c"), "org/model"),
            Err(Unresolved::Ambiguous {
                id: "org/model".into(),
                providers: vec!["provider-a".into(), "provider-b".into()],
            })
        );
        assert_eq!(
            from(None, "org/model"),
            Err(Unresolved::Ambiguous {
                id: "org/model".into(),
                providers: vec!["provider-a".into(), "provider-b".into()],
            })
        );
        // A qualified ID names its Provider whatever the active one.
        assert_eq!(
            from(Some("provider-a"), "provider-b::org/model"),
            on("provider-b", "org/model")
        );
    }

    /// ADR 0036, rules 4 and 5: an ID that only Providers without access list names them, a
    /// qualified ID whose Provider has no access names that one, and an ID no Provider lists is
    /// unknown. A Provider without access lists every ID while its catalog is unread.
    #[test]
    fn a_bare_id_only_providers_without_access_list_names_them() {
        let listed = ["listed".to_owned()];
        let unread = |provider| Offer {
            provider,
            models: None,
            connected: false,
        };
        let offers = [
            Offer {
                provider: "listing",
                models: Some(&listed),
                connected: true,
            },
            unread("anthropic"),
            unread("openai"),
        ];
        assert_eq!(resolve("listed", &offers), on("listing", "listed"));
        assert_eq!(
            resolve("claude-haiku-4-5", &offers),
            not_connected("claude-haiku-4-5", &["anthropic", "openai"])
        );
        assert_eq!(
            resolve("anthropic::vendor::model", &offers),
            not_connected("vendor::model", &["anthropic"])
        );
        assert_eq!(
            resolve("nowhere::m", &offers),
            Err(Unresolved::NoProvider("nowhere".into()))
        );
        // The comparator's single Provider without a key (evidence
        // 9ee8894d-0f40-4e93-ae0e-7eb65adb07fa, x-model-no-key).
        assert_eq!(
            resolve("claude-haiku-4-5", &[unread("anthropic")]),
            not_connected("claude-haiku-4-5", &["anthropic"])
        );
        // A connected Provider whose catalog does not list it serves it no more than none.
        let quiet = Offer {
            provider: "listing",
            models: Some(&listed),
            connected: true,
        };
        assert_eq!(
            resolve("other", &[quiet]),
            Err(Unresolved::Unknown("other".into()))
        );
        assert_eq!(
            resolve("other", &[quiet, unread("openai")]),
            not_connected("other", &["openai"])
        );
    }

    /// A Provider that offers only what its catalog lists offers no bare ID before that catalog
    /// is read, so a bare launch ID goes to the Provider that takes any ID, unambiguously, and the
    /// other is named by the qualified form (ADR 0036; the OpenAI Provider).
    #[test]
    fn an_unlisted_provider_offers_no_bare_id_before_its_catalog_is_read() {
        let none: [String; 0] = [];
        let openai = |connected| Offer {
            provider: "openai",
            models: Some(&none),
            connected,
        };
        let unread = [
            Offer {
                connected: false,
                ..ANTHROPIC
            },
            openai(false),
        ];
        assert_eq!(
            resolve("claude-haiku-4-5", &unread),
            not_connected("claude-haiku-4-5", &["anthropic"])
        );
        assert_eq!(
            resolve("openai::gpt-mock", &unread),
            not_connected("gpt-mock", &["openai"])
        );
        for connected in [false, true] {
            assert_eq!(
                resolve("gpt-mock", &[openai(connected)]),
                Err(Unresolved::Unknown("gpt-mock".into()))
            );
        }
        assert_eq!(
            resolve("openai::gpt-mock", &[openai(true)]),
            on("openai", "gpt-mock")
        );
    }
}
