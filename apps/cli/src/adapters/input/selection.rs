//! How print mode and the shell word a Model selection that names no Model, a headless selection
//! refused because it needs consent (ADR 0010 part 3), a prompt the dispatch check refuses, and
//! what a logout did, as the shell and `auth logout` both say it (ADR 0035). The wording is
//! Ryuzi's own where the comparator has no Providers to choose between (ADR 0001, ADR 0036).

use crate::application::chat::Refused;
use crate::domain::model::{Unconnected, Unresolved};
use crate::domain::session::Denied;

/// The comparator's refusal of a request without a credential, kept for the single Provider it
/// measured (ADR 0036): compared on both targets in the shell (evidence
/// b3e62910-7893-4e11-94e4-2ef709f620f0 and cf36ea9b-91af-4e49-8525-f345a1740034, x-no-key-prompt,
/// rows 6 and 7), and print mode's turn result in that case
/// (fixtures/print/input-and-value-errors.json).
pub const NOT_LOGGED_IN: &str = "Not logged in · Please run /login";

pub const FALLBACK_ROUTE: &str = "Cannot apply --fallback-model or --effort to this route.";

/// Why a selection names no Model.
pub fn unresolved(unresolved: &Unresolved) -> String {
    match unresolved {
        Unresolved::Empty => "A model is named as <provider>::<model> or <model>".into(),
        Unresolved::NoProvider(provider) => format!("Not logged in to provider: {provider}"),
        Unresolved::Unknown(id) => format!("No provider offers the model {id}"),
        Unresolved::Ambiguous { id, providers } => {
            let qualified: Vec<String> = providers
                .iter()
                .map(|provider| format!("{provider}::{id}"))
                .collect();
            format!(
                "More than one provider offers the model {id} · Name one: {}",
                either(&qualified)
            )
        }
        Unresolved::NotConnected(model) => not_connected(model),
    }
}

/// A Model that only Providers without access list: they are named by how to connect each. A
/// Model no Provider lists any longer is unknown.
fn not_connected(model: &Unconnected) -> String {
    let id = &model.id;
    if model.providers.is_empty() {
        return format!("No provider offers the model {id}");
    }
    let logins: Vec<String> = model
        .providers
        .iter()
        .map(|provider| format!("/login {provider}"))
        .collect();
    format!(
        "No connected provider offers the model {id} · Run {}",
        either(&logins)
    )
}

/// `items` joined as alternatives: 'a', 'a or b', 'a, b or c'.
fn either(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// Why a headless run did not select a Model.
pub fn refused(refused: &Refused) -> String {
    unselected(refused, "a non-interactive run cannot give")
}

/// Why the shell started no sub-agent on the Model its call, its type or the environment names.
pub fn sub_agent_refused(refused: &Refused) -> String {
    unselected(refused, "a sub-agent cannot ask for")
}

/// Why no Model was selected, where consent is what `lacking` says.
fn unselected(refused: &Refused, lacking: &str) -> String {
    match refused {
        Refused::Unresolved(why) => unresolved(why),
        Refused::Consent { model, name } => format!(
            "Sending this conversation to {name} ({}::{}) needs your confirmation, which \
             {lacking}. Nothing was sent.",
            model.provider, model.id
        ),
    }
}

/// Why a submitted prompt was not sent. A Model that one Provider without access lists is refused
/// in the comparator's measured words.
pub fn denied(denied: &Denied) -> String {
    match denied {
        Denied::NoModel => "No model selected · Run /model to choose one".to_owned(),
        Denied::NotLoggedIn(model) if model.providers.len() == 1 => NOT_LOGGED_IN.to_owned(),
        Denied::NotLoggedIn(model) => not_connected(model),
        Denied::OtherProvider { recipient, .. } => format!("Not sent to {recipient}"),
        Denied::AwaitingPrompt | Denied::TurnRunning => "Not sent".to_owned(),
    }
}

/// The line of a logout, naming the Provider it disconnected in the comparator's words, with the
/// Provider's name in place of its account's (ADR 0035;
/// fixtures/access/auth-logout-no-credential.json).
pub fn logged_out(name: &str) -> String {
    format!("Successfully logged out from your {name} account.")
}

/// A logout that named no Provider while several are connected and none is active (ADR 0035's
/// owner edit): nothing was disconnected. The first line says so, one line follows per connected
/// Provider, given as its ID and name, and the last names the forms that log out of one.
pub fn no_active_provider(providers: &[(String, String)]) -> Vec<String> {
    let mut lines = vec![
        "Several providers are connected and none is active, so none was logged out:".to_owned(),
    ];
    lines.extend(providers.iter().map(|(id, name)| format!("{name} ({id})")));
    lines.push(
        "Use ryuzi auth logout <provider-id> or /logout <provider-id> to log out of one."
            .to_owned(),
    );
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::ModelRef;

    fn unconnected(id: &str, providers: &[&str]) -> Unconnected {
        Unconnected {
            id: id.into(),
            providers: providers
                .iter()
                .map(|provider| provider.to_string())
                .collect(),
        }
    }

    /// ADR 0036: an ambiguous ID asks for the qualified form and lists the candidates' qualified
    /// IDs; an ID only Providers without access list names them and how to connect each.
    #[test]
    fn an_ambiguous_selection_lists_the_qualified_ids_and_one_without_access_names_its_providers() {
        let ambiguous = |providers: &[&str]| Unresolved::Ambiguous {
            id: "org/model".into(),
            providers: providers
                .iter()
                .map(|provider| provider.to_string())
                .collect(),
        };
        assert_eq!(
            unresolved(&ambiguous(&["anthropic", "openai"])),
            "More than one provider offers the model org/model · Name one: anthropic::org/model or \
             openai::org/model"
        );
        assert_eq!(
            unresolved(&ambiguous(&["a", "b", "c"])),
            "More than one provider offers the model org/model · Name one: a::org/model, \
             b::org/model or c::org/model"
        );
        assert_eq!(
            unresolved(&Unresolved::NotConnected(unconnected(
                "claude-haiku-4-5",
                &["anthropic"]
            ))),
            "No connected provider offers the model claude-haiku-4-5 · Run /login anthropic"
        );
        assert_eq!(
            unresolved(&Unresolved::NotConnected(unconnected(
                "claude-haiku-4-5",
                &["anthropic", "openai"]
            ))),
            "No connected provider offers the model claude-haiku-4-5 · Run /login anthropic or \
             /login openai"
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
    fn a_refused_prompt_keeps_the_measured_words_for_one_provider_and_names_several() {
        assert_eq!(
            denied(&Denied::NotLoggedIn(unconnected("m", &["anthropic"]))),
            "Not logged in · Please run /login"
        );
        assert_eq!(
            denied(&Denied::NotLoggedIn(unconnected(
                "m",
                &["anthropic", "openai"]
            ))),
            "No connected provider offers the model m · Run /login anthropic or /login openai"
        );
        assert_eq!(
            denied(&Denied::NoModel),
            "No model selected · Run /model to choose one"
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

    /// ADR 0035: the comparator's line with the Provider's name; and its owner edit: several
    /// connected Providers with none active are listed, each with its ID, with the two forms
    /// that name one.
    #[test]
    fn a_logout_that_names_no_provider_lists_the_connected_ones_with_the_forms_that_name_one() {
        assert_eq!(
            logged_out("Anthropic"),
            "Successfully logged out from your Anthropic account."
        );
        assert_eq!(
            logged_out("OpenAI"),
            "Successfully logged out from your OpenAI account."
        );
        let providers = [("anthropic", "Anthropic"), ("openai", "OpenAI")]
            .map(|(id, name)| (id.to_owned(), name.to_owned()));
        assert_eq!(
            no_active_provider(&providers),
            [
                "Several providers are connected and none is active, so none was logged out:",
                "Anthropic (anthropic)",
                "OpenAI (openai)",
                "Use ryuzi auth logout <provider-id> or /logout <provider-id> to log out of one.",
            ]
        );
    }
}
