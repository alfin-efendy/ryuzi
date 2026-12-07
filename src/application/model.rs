//! Selecting print mode's Model (ADR 0020): there is no Default Model, so the Model is the first
//! source that names one.

use crate::domain::model::SelectedModel;

/// Where print mode's Model may come from, highest precedence first. An empty value counts as
/// unset.
pub struct ModelSources {
    /// `--model`.
    pub option: Option<String>,
    /// `ANTHROPIC_MODEL`, from the project settings' env or the process environment.
    pub environment: Option<String>,
    /// The `model` setting of the local, project and user settings files, in that order.
    pub settings: [Option<String>; 3],
}

impl ModelSources {
    /// The Model the first non-empty source names. `None` when no Model is configured.
    pub fn select(self) -> Option<SelectedModel> {
        [self.option, self.environment]
            .into_iter()
            .chain(self.settings)
            .flatten()
            .find(|id| !id.is_empty())
            .map(|id| SelectedModel::parse(&id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources(option: &str, environment: &str, settings: [&str; 3]) -> ModelSources {
        let given = |value: &str| (!value.is_empty()).then(|| value.to_owned());
        ModelSources {
            option: given(option),
            environment: given(environment),
            settings: settings.map(given),
        }
    }

    #[test]
    fn the_option_wins_then_the_variable_then_local_project_and_user_settings() {
        let all = ["local", "project", "user"];
        let picks = [
            (sources("flag", "variable", all), "flag"),
            (sources("", "variable", all), "variable"),
            (sources("", "", all), "local"),
            (sources("", "", ["", "project", "user"]), "project"),
            (sources("", "", ["", "", "user"]), "user"),
        ];
        for (sources, id) in picks {
            assert_eq!(sources.select(), Some(SelectedModel::parse(id)));
        }
    }

    #[test]
    fn empty_values_count_as_unset() {
        let empty = ModelSources {
            option: None,
            environment: Some(String::new()),
            settings: [Some(String::new()), None, Some("user".into())],
        };
        assert_eq!(empty.select(), Some(SelectedModel::parse("user")));
        assert_eq!(sources("", "", ["", "", ""]).select(), None);
    }
}
