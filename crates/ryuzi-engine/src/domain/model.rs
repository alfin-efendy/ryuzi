//! Model identity (ADR 0001): an ID is used as the user gives it, with no built-in list or alias,
//! and `<provider-id>::<model-id>` names the Provider it belongs to. Only the first `::` separates
//! the Provider. One resolver serves every caller (ADR 0036): a bare ID goes to the active
//! Provider when it serves the ID, else to the one connected Provider that serves it; an ID
//! several connected Providers serve names no destination and fails without dispatch. The one
//! exception is a Model family that the Agent tool's call or an agent definition names, for a
//! sub-agent or for the main conversation: it names a Model of the Provider in use as the
//! comparator's alias table does ([`ModelRef::family_member`]).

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

/// The Model families the Agent tool offers a sub-agent, each with its newest Model on Anthropic's
/// own API (ADR 0099). The comparator's alias table still names the 5.5 Models for sonnet and opus
/// (fixtures/background/subagent-model-print.json, summary; chunk-gx03qqms.js,
/// `provider_alias_targets`). A new Model goes in here once its limits, thinking, effort levels and
/// name are known to the adapters.
const FAMILIES: [(&str, &str); 4] = [
    ("sonnet", "claude-sonnet-5-6"),
    ("opus", "claude-opus-5-6"),
    ("haiku", "claude-haiku-5-5"),
    ("fable", "claude-fable-5-2"),
];

/// Whether `selected` is one of the Model families the Agent tool offers, a bare word as
/// [`ModelRef::family_member`] reads it, and no Model ID.
pub fn is_family(selected: &str) -> bool {
    family(selected).is_some()
}

/// The comparator's Model ID of the family `selected` names.
pub fn family_id(selected: &str) -> Option<&'static str> {
    family(selected).map(|(_, id)| *id)
}

fn family(selected: &str) -> Option<&'static (&'static str, &'static str)> {
    let selected = selected.trim().to_ascii_lowercase();
    FAMILIES.iter().find(|(word, _)| *word == selected)
}

/// Whether the Model ID `id` holds the family's `word`, whatever case it is written in.
fn holds(id: &str, word: &str) -> bool {
    id.to_ascii_lowercase().contains(word)
}

impl ModelRef {
    /// The selector that names this Model with its Provider, `<provider-id>::<model-id>`, as
    /// [`SelectedModel::parse`] reads it back.
    pub fn qualified(&self) -> String {
        format!("{}::{}", self.provider, self.id)
    }

    /// The Model a sub-agent's chosen `family` names while its conversation runs on this Model,
    /// whose Provider lists `models` (`None`: every ID, as the Anthropic Provider), as the
    /// comparator chooses it (chunk-apeq4vjx.js, `sHo`): this Model when its ID holds the
    /// family's word (`awa`), else the family's ID in the table ([`FAMILIES`]) where the Provider
    /// lists it, else the newest of the Provider's Models whose ID holds the word. None when
    /// `family` is not one of the four or the Provider lists no Model of it.
    pub fn family_member(&self, family: &str, models: Option<&[String]>) -> Option<ModelRef> {
        let (word, table) = self::family(family)?;
        if holds(&self.id, word) {
            return Some(self.clone());
        }
        let offer = Offer {
            provider: &self.provider,
            models,
            connected: true,
        };
        let id = match offer.lists(table) {
            true => table.to_string(),
            // The first in the catalog's order of those that are newest.
            false => (models?.iter().filter(|id| holds(id, word)).rev())
                .max_by_key(|id| version(id))?
                .clone(),
        };
        Some(ModelRef {
            provider: self.provider.clone(),
            id,
        })
    }

    /// Whether this Model is one `selected` names: a Model of that family, or the Model of that ID.
    /// A sub-agent whose Provider has no Model of the family its call names runs on another.
    pub fn is_named_by(&self, selected: &str) -> bool {
        match family(selected) {
            Some((word, _)) => holds(&self.id, word),
            None => SelectedModel::parse(selected).id == self.id,
        }
    }
}

/// How new the Model an ID names is: its numbers in order, then those of a date (eight digits or
/// more), so that `claude-opus-4-1-20250805` is newer than `claude-opus-4-20250514`.
fn version(id: &str) -> (Vec<u64>, Vec<u64>) {
    let numbers = id
        .split(|c: char| !c.is_ascii_digit())
        .filter(|n| !n.is_empty());
    let (dates, parts): (Vec<&str>, Vec<&str>) = numbers.partition(|n| n.len() >= 8);
    let parse = |numbers: Vec<&str>| -> Vec<u64> {
        numbers.iter().filter_map(|n| n.parse().ok()).collect()
    };
    (parse(parts), parse(dates))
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

    fn member(main: (&str, &str), family: &str, models: Option<&[&str]>) -> Option<ModelRef> {
        let models: Option<Vec<String>> =
            models.map(|ids| ids.iter().map(|id| id.to_string()).collect());
        let main = on(main.0, main.1).unwrap();
        main.family_member(family, models.as_deref())
    }

    /// Spec f12 R12, on the Anthropic Provider, which takes any ID: each family the Agent tool
    /// offers names its newest Model (ADR 0099), whatever case it is written in.
    #[test]
    fn a_family_names_its_newest_model_on_a_provider_that_takes_any_id() {
        let main = ("anthropic", "claude-haiku-5-5");
        for (family, id) in [
            ("sonnet", "claude-sonnet-5-6"),
            ("opus", "claude-opus-5-6"),
            (" Fable ", "claude-fable-5-2"),
        ] {
            assert_eq!(
                member(main, family, None),
                on("anthropic", id).ok(),
                "{family}"
            );
        }
        assert_eq!(member(main, "claude-sonnet-5-5", None), None);
        assert_eq!(member(main, "inherit", None), None);
        assert_eq!(member(main, "anthropic::sonnet", None), None);
        for word in ["sonnet", " Opus ", "haiku", "fable"] {
            assert!(is_family(word), "{word}");
        }
        for selected in ["claude-sonnet-5-5", "inherit", "anthropic::sonnet", ""] {
            assert!(!is_family(selected), "{selected}");
        }
    }

    /// The main conversation's Model, when its ID holds the family's word, before the table
    /// (chunk-apeq4vjx.js, `awa`).
    #[test]
    fn a_family_of_the_main_model_names_the_main_model() {
        let main = ("anthropic", "claude-sonnet-4-6");
        assert_eq!(
            member(main, "sonnet", None),
            on("anthropic", "claude-sonnet-4-6").ok()
        );
        let listed = ["claude-opus-4-8", "claude-opus-5-5"];
        let main = ("antigravity", "claude-opus-4-8");
        assert_eq!(
            member(main, "opus", Some(&listed)),
            on("antigravity", "claude-opus-4-8").ok()
        );
    }

    /// A Provider with a catalog: the table's ID where it lists it among the family's
    /// members, else the newest member, the first in the catalog's order among equals; none where
    /// it lists no member.
    #[test]
    fn a_family_names_the_tables_id_or_else_the_newest_member_a_catalog_lists() {
        let main = ("antigravity", "gemini-3-pro");
        let listed = ["claude-sonnet-5-6", "claude-sonnet-5-5", "gemini-3-pro"];
        let pick = |family, listed: &[&str]| member(main, family, Some(listed));
        assert_eq!(
            pick("sonnet", &listed),
            on("antigravity", "claude-sonnet-5-6").ok()
        );
        assert_eq!(
            pick("sonnet", &["claude-sonnet-4-6", "claude-sonnet-5-5"]),
            on("antigravity", "claude-sonnet-5-5").ok()
        );
        let listed = [
            "claude-3-7-sonnet-20250219",
            "claude-sonnet-4-5-thinking",
            "claude-sonnet-4-5",
            "claude-sonnet-4-20250514",
        ];
        assert_eq!(
            pick("sonnet", &listed),
            on("antigravity", "claude-sonnet-4-5-thinking").ok()
        );
        let listed = ["claude-opus-4-20250514", "claude-opus-4-1-20250805"];
        assert_eq!(
            pick("opus", &listed),
            on("antigravity", "claude-opus-4-1-20250805").ok()
        );
        assert_eq!(pick("haiku", &listed), None);
        assert_eq!(pick("haiku", &[]), None);
    }

    /// A Model is named by its family and by its ID, qualified or not, and by no other name.
    #[test]
    fn a_model_is_named_by_its_family_and_its_id() {
        let opus = on("anthropic", "claude-opus-4-8").unwrap();
        for (selected, named) in [
            (" Opus ", true),
            ("claude-opus-4-8", true),
            ("anthropic::claude-opus-4-8", true),
            ("sonnet", false),
            ("claude-opus-5-6", false),
        ] {
            assert_eq!(opus.is_named_by(selected), named, "{selected}");
        }
        assert!(!on("openai", "gpt-mock").unwrap().is_named_by("opus"));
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
