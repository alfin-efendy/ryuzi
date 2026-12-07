//! Selecting print mode's Model (ADR 0020): there is no Default Model, so the Model is the first
//! source that names one.

use crate::domain::model::SelectedModel;

/// Where print mode's Model may come from, highest precedence first.
pub struct ModelSources {
    /// `--model`.
    pub option: Option<String>,
    /// `ANTHROPIC_MODEL`, from the project settings' env or the process environment.
    pub environment: Option<String>,
    /// The `model` setting of the local, project and user settings files, in that order.
    pub settings: [Option<String>; 3],
}

impl ModelSources {
    /// The Model the first non-empty source names. `None` when no Model is configured. The
    /// settings files merge first, as on the comparator: the first file that sets a model decides,
    /// so an empty one hides the lower files' models and configures nothing.
    pub fn select(self) -> Option<SelectedModel> {
        let setting = self.settings.into_iter().flatten().next();
        [self.option, self.environment, setting]
            .into_iter()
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
    fn an_empty_variable_counts_as_unset() {
        let empty = ModelSources {
            option: None,
            environment: Some(String::new()),
            settings: [None, None, Some("user".into())],
        };
        assert_eq!(empty.select(), Some(SelectedModel::parse("user")));
        assert_eq!(sources("", "", ["", "", ""]).select(), None);
    }

    #[test]
    fn an_empty_setting_hides_the_lower_files_and_configures_nothing() {
        let with = |environment: Option<&str>, settings: [Option<&str>; 3]| ModelSources {
            option: None,
            environment: environment.map(str::to_owned),
            settings: settings.map(|value| value.map(str::to_owned)),
        };
        assert_eq!(with(None, [Some(""), Some("project"), None]).select(), None);
        assert_eq!(with(None, [None, Some(""), Some("user")]).select(), None);
        assert_eq!(
            with(Some("variable"), [Some(""), Some("project"), Some("user")]).select(),
            Some(SelectedModel::parse("variable"))
        );
    }
}
