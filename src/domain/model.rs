//! Model identity (ADR 0001): an ID is used as the user gives it, with no built-in list or alias,
//! and `<provider-id>::<model-id>` names the Provider it belongs to. Only the first `::` separates
//! the Provider. A bare ID belongs to the one Provider that offers it; an ID several Providers
//! offer names no destination and fails without dispatch. A launch's configured ID may name a
//! Provider the user has no access to yet.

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

/// A Provider as a selection is resolved against it: its ID and its catalog's Model IDs, `None`
/// when the Provider does not list them or its catalog is unread.
#[derive(Debug, Clone, Copy)]
pub struct Offer<'a> {
    pub provider: &'a str,
    pub models: Option<&'a [String]>,
}

/// Why a selection names no Model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unresolved {
    /// The Provider part or the Model part is empty.
    Empty,
    /// The selection names a Provider the user has no access to.
    NoProvider(String),
    /// No Provider the user has access to offers the bare ID.
    Unknown(String),
    /// More than one Provider offers the bare ID; holds the ID and those Providers.
    Ambiguous { id: String, providers: Vec<String> },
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

    /// The Model this selection names among the Providers of `offers`. A qualified ID needs its
    /// Provider among them and is sent as given. A bare ID belongs to the one Provider whose
    /// catalog lists it or does not list its Models.
    pub fn resolve(&self, offers: &[Offer]) -> Result<ModelRef, Unresolved> {
        if self.id.is_empty() || self.provider.as_deref() == Some("") {
            return Err(Unresolved::Empty);
        }
        let model = |provider: &str| ModelRef {
            provider: provider.to_owned(),
            id: self.id.clone(),
        };
        if let Some(named) = &self.provider {
            return match offers.iter().any(|offer| offer.provider == named) {
                true => Ok(model(named)),
                false => Err(Unresolved::NoProvider(named.clone())),
            };
        }
        let offering: Vec<&str> = offers
            .iter()
            .filter(|offer| offer.models.is_none_or(|models| models.contains(&self.id)))
            .map(|offer| offer.provider)
            .collect();
        match offering.as_slice() {
            [one] => Ok(model(one)),
            [] => Err(Unresolved::Unknown(self.id.clone())),
            many => Err(Unresolved::Ambiguous {
                id: self.id.clone(),
                providers: many.iter().map(|provider| provider.to_string()).collect(),
            }),
        }
    }

    /// The Model a launch's configuration names (`--model`, `ANTHROPIC_MODEL` or a settings
    /// file), which is user configuration (ADR 0001): resolved among the Providers of `offers`,
    /// and when none of them offers it, among `unread`, the known Providers the user has no access
    /// to yet, each with what it offers before its catalog is read: any ID when it takes any, so
    /// that an ID two of them take is ambiguous.
    pub fn resolve_configured(
        &self,
        offers: &[Offer],
        unread: &[Offer],
    ) -> Result<ModelRef, Unresolved> {
        match self.resolve(offers) {
            Err(Unresolved::Unknown(_) | Unresolved::NoProvider(_)) => self.resolve(unread),
            resolved => resolved,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(selected: &str, offers: &[Offer]) -> Result<ModelRef, Unresolved> {
        SelectedModel::parse(selected).resolve(offers)
    }

    fn on(provider: &str, id: &str) -> Result<ModelRef, Unresolved> {
        Ok(ModelRef {
            provider: provider.to_owned(),
            id: id.to_owned(),
        })
    }

    const ANTHROPIC: Offer = Offer {
        provider: "anthropic",
        models: None,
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
            },
            Offer {
                provider: "provider-b",
                models: Some(&b),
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

    /// The comparator shows the model its configuration names before any login (evidence
    /// 9ee8894d-0f40-4e93-ae0e-7eb65adb07fa, x-model-no-key and x-origin-project-no-key).
    #[test]
    fn a_configured_id_no_provider_with_access_offers_belongs_to_the_one_without_access() {
        let listed = ["listed".to_owned()];
        let both = ["org/model".to_owned()];
        let offers = [
            Offer {
                provider: "listing",
                models: Some(&listed),
            },
            Offer {
                provider: "other",
                models: Some(&both),
            },
            Offer {
                provider: "third",
                models: Some(&both),
            },
        ];
        let configured = |selected: &str, unread: &[&str]| {
            let unread: Vec<Offer> = unread
                .iter()
                .map(|provider| Offer {
                    provider,
                    models: None,
                })
                .collect();
            SelectedModel::parse(selected).resolve_configured(&offers, &unread)
        };
        // A Provider with access decides first, an ambiguous ID included.
        assert_eq!(
            configured("listed", &["anthropic"]),
            on("listing", "listed")
        );
        assert_eq!(
            configured("org/model", &["anthropic"]),
            Err(Unresolved::Ambiguous {
                id: "org/model".into(),
                providers: vec!["other".into(), "third".into()],
            })
        );
        // Otherwise the one Provider without access, whose catalog is unread, takes the ID as given.
        assert_eq!(
            configured("claude-haiku-4-5", &["anthropic"]),
            on("anthropic", "claude-haiku-4-5")
        );
        assert_eq!(
            configured("anthropic::vendor::model", &["anthropic"]),
            on("anthropic", "vendor::model")
        );
        assert_eq!(
            configured("m", &["a", "b"]),
            Err(Unresolved::Ambiguous {
                id: "m".into(),
                providers: vec!["a".into(), "b".into()],
            })
        );
        assert_eq!(configured("m", &[]), Err(Unresolved::Unknown("m".into())));
        assert_eq!(
            configured("nowhere::m", &["anthropic"]),
            Err(Unresolved::NoProvider("nowhere".into()))
        );
        assert_eq!(configured("", &["anthropic"]), Err(Unresolved::Empty));
    }

    /// A Provider that offers only what its catalog lists offers no bare ID before that catalog
    /// is read, so a bare launch ID goes to the Provider that takes any ID, unambiguously, and the
    /// other is named by the qualified form (ADR 0036; the OpenAI Provider, P09).
    #[test]
    fn an_unlisted_provider_offers_no_bare_id_before_its_catalog_is_read() {
        let none: [String; 0] = [];
        let unread = [
            ANTHROPIC,
            Offer {
                provider: "openai",
                models: Some(&none),
            },
        ];
        let configured =
            |selected: &str| SelectedModel::parse(selected).resolve_configured(&[], &unread);
        assert_eq!(
            configured("claude-haiku-4-5"),
            on("anthropic", "claude-haiku-4-5")
        );
        assert_eq!(configured("openai::gpt-mock"), on("openai", "gpt-mock"));
        let alone = [unread[1]];
        assert_eq!(
            SelectedModel::parse("gpt-mock").resolve_configured(&[], &alone),
            Err(Unresolved::Unknown("gpt-mock".into()))
        );
        assert_eq!(
            SelectedModel::parse("openai::gpt-mock").resolve(&alone),
            on("openai", "gpt-mock")
        );
    }
}
