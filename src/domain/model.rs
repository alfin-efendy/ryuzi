//! Model identity (ADR 0001): an ID is used as the user gives it, with no built-in list or alias,
//! and `<provider-id>::<model-id>` names the Provider it belongs to. Only the first `::` separates
//! the Provider.

/// A Model as selected: the Provider it names, if any, and its ID unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedModel {
    provider: Option<String>,
    id: String,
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

    /// The ID to send when `provider` is the only Provider: a bare ID, or the model part of an ID
    /// that names `provider`. `None` when it names another Provider or either part is empty.
    pub fn id_for(&self, provider: &str) -> Option<&str> {
        let named = self
            .provider
            .as_deref()
            .is_none_or(|named| named == provider);
        (named && !self.id.is_empty()).then_some(self.id.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_id_belongs_to_the_only_provider_unchanged() {
        let model = SelectedModel::parse("claude-sonnet-4-6");
        assert_eq!(model.id_for("anthropic"), Some("claude-sonnet-4-6"));
        let alias = SelectedModel::parse("sonnet[1m]");
        assert_eq!(alias.id_for("anthropic"), Some("sonnet[1m]"));
    }

    #[test]
    fn only_the_first_separator_names_the_provider() {
        let model = SelectedModel::parse("anthropic::claude-sonnet-4-6");
        assert_eq!(model.id_for("anthropic"), Some("claude-sonnet-4-6"));
        let nested = SelectedModel::parse("anthropic::vendor::model");
        assert_eq!(nested.id_for("anthropic"), Some("vendor::model"));
    }

    #[test]
    fn another_provider_or_an_empty_part_is_not_sent() {
        assert_eq!(
            SelectedModel::parse("openai::gpt-5").id_for("anthropic"),
            None
        );
        assert_eq!(
            SelectedModel::parse("::claude-sonnet-4-6").id_for("anthropic"),
            None
        );
        assert_eq!(
            SelectedModel::parse("anthropic::").id_for("anthropic"),
            None
        );
        assert_eq!(SelectedModel::parse("").id_for("anthropic"), None);
    }
}
