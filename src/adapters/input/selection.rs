//! How the command line and the shell word a Model selection that names no Model, and a headless
//! selection refused because it needs consent (ADR 0010 part 3). The wording is Ryuzi's own: the
//! comparator has no Providers to choose between (ADR 0001).

use crate::application::chat::Refused;
use crate::domain::model::Unresolved;

/// Why a selection names no Model.
pub fn unresolved(unresolved: &Unresolved) -> String {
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

/// Why a headless run did not select a Model.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "print mode has no history before sessions (M3)")
)]
pub fn refused(refused: &Refused) -> String {
    match refused {
        Refused::Unresolved(why) => unresolved(why),
        Refused::Consent { model, name } => format!(
            "Sending this conversation to {name} ({}::{}) needs your confirmation, which a \
             non-interactive run cannot give. Nothing was sent.",
            model.provider, model.id
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::ModelRef;

    #[test]
    fn an_ambiguous_selection_lists_the_providers_and_the_qualified_form() {
        let ambiguous = Unresolved::Ambiguous {
            id: "org/model".into(),
            providers: vec!["anthropic".into(), "openai".into()],
        };
        assert_eq!(
            unresolved(&ambiguous),
            "More than one provider offers the model org/model: anthropic, openai. Name one as \
             <provider>::org/model"
        );
        assert_eq!(
            unresolved(&Unresolved::NoProvider("org".into())),
            "Not logged in to provider: org"
        );
        assert_eq!(
            unresolved(&Unresolved::Unknown("m".into())),
            "No provider offers the model m"
        );
    }

    #[test]
    fn a_refused_headless_transfer_names_the_destination() {
        let consent = Refused::Consent {
            model: ModelRef {
                provider: "openai".into(),
                id: "openai-default".into(),
            },
            name: "OpenAI".into(),
        };
        assert_eq!(
            refused(&consent),
            "Sending this conversation to OpenAI (openai::openai-default) needs your \
             confirmation, which a non-interactive run cannot give. Nothing was sent."
        );
        assert_eq!(
            refused(&Refused::Unresolved(Unresolved::Unknown("m".into()))),
            "No provider offers the model m"
        );
    }
}
