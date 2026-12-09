//! Where a launch's Model comes from (ADR 0020): there is no Default Model, so the Model is the
//! first source that names one. Print mode and the shell read the same sources.

/// Where a launch's Model may come from, highest precedence first.
pub struct ModelSources {
    /// `--model`.
    pub option: Option<String>,
    /// `ANTHROPIC_MODEL`, from the project settings' env or the process environment.
    pub environment: Option<String>,
    /// The `model` setting of the local, project and user settings files, in that order.
    pub settings: [Option<String>; 3],
}

/// The source that named the Model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Option,
    Environment,
    LocalSettings,
    ProjectSettings,
    UserSettings,
}

impl ModelSources {
    /// The selection the first non-empty source names, as written, and that source. `None` when
    /// no Model is configured. The settings files merge first, as on the comparator: the first
    /// file that sets a model decides, so an empty one hides the lower files' models and
    /// configures nothing.
    pub fn pick(self) -> Option<(String, Origin)> {
        let files = [
            Origin::LocalSettings,
            Origin::ProjectSettings,
            Origin::UserSettings,
        ];
        let setting = files
            .into_iter()
            .zip(self.settings)
            .find_map(|(origin, value)| Some((value?, origin)));
        [
            self.option.map(|id| (id, Origin::Option)),
            self.environment.map(|id| (id, Origin::Environment)),
            setting,
        ]
        .into_iter()
        .flatten()
        .find(|(id, _)| !id.is_empty())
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

    fn picked(id: &str, origin: Origin) -> Option<(String, Origin)> {
        Some((id.to_owned(), origin))
    }

    #[test]
    fn the_option_wins_then_the_variable_then_local_project_and_user_settings() {
        let all = ["local", "project", "user"];
        let picks = [
            (
                sources("flag", "variable", all),
                picked("flag", Origin::Option),
            ),
            (
                sources("", "variable", all),
                picked("variable", Origin::Environment),
            ),
            (sources("", "", all), picked("local", Origin::LocalSettings)),
            (
                sources("", "", ["", "project", "user"]),
                picked("project", Origin::ProjectSettings),
            ),
            (
                sources("", "", ["", "", "user"]),
                picked("user", Origin::UserSettings),
            ),
        ];
        for (sources, pick) in picks {
            assert_eq!(sources.pick(), pick);
        }
    }

    #[test]
    fn an_empty_variable_counts_as_unset() {
        let empty = ModelSources {
            option: None,
            environment: Some(String::new()),
            settings: [None, None, Some("user".into())],
        };
        assert_eq!(empty.pick(), picked("user", Origin::UserSettings));
        assert_eq!(sources("", "", ["", "", ""]).pick(), None);
    }

    #[test]
    fn an_empty_setting_hides_the_lower_files_and_configures_nothing() {
        let with = |environment: Option<&str>, settings: [Option<&str>; 3]| ModelSources {
            option: None,
            environment: environment.map(str::to_owned),
            settings: settings.map(|value| value.map(str::to_owned)),
        };
        assert_eq!(with(None, [Some(""), Some("project"), None]).pick(), None);
        assert_eq!(with(None, [None, Some(""), Some("user")]).pick(), None);
        assert_eq!(
            with(Some("variable"), [Some(""), Some("project"), Some("user")]).pick(),
            picked("variable", Origin::Environment)
        );
    }
}
