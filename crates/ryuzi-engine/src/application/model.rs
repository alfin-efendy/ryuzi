//! Where a launch's Model comes from (ADR 0020): there is no Default Model, so the Model is the
//! first source that names one. Print mode and the shell read the same sources.

use crate::domain::model::family_id;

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
    Session,
    LocalSettings,
    ProjectSettings,
    UserSettings,
}

impl ModelSources {
    pub fn pick(&self) -> Option<(String, Origin)> {
        self.pick_for(None)
    }

    /// [`ModelSources::pick_for`] for a launch whose main agent's definition names the Model
    /// `family`: where no source names a Model, the comparator's of that family.
    pub fn pick_beside(
        &self,
        family: Option<&str>,
        route: Option<&str>,
    ) -> Option<(String, Origin)> {
        self.pick_for(route)
            .or_else(|| Some((family_id(family?)?.to_owned(), Origin::Option)))
    }

    /// The selection the first non-empty source names, as written, and that source. `None` when
    /// no Model is configured. The settings files merge first, as on the comparator: the first
    /// file that sets a model decides, so an empty one hides the lower files' models and
    /// configures nothing. A reopened Session's route outranks ordinary settings but
    /// must still be available from its Provider (chunk-rh5zq3bb.js, bQt and X).
    pub fn pick_for(&self, route: Option<&str>) -> Option<(String, Origin)> {
        let files = [
            Origin::LocalSettings,
            Origin::ProjectSettings,
            Origin::UserSettings,
        ];
        let setting = files
            .into_iter()
            .zip(&self.settings)
            .find_map(|(origin, value)| Some((value.as_deref()?, origin)));
        [
            self.option.as_deref().map(|id| (id, Origin::Option)),
            self.environment
                .as_deref()
                .map(|id| (id, Origin::Environment)),
            route.map(|id| (id, Origin::Session)),
            setting,
        ]
        .into_iter()
        .flatten()
        .find(|(id, _)| !id.is_empty())
        .map(|(id, origin)| (id.to_owned(), origin))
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

    /// Read in chunk-7n4mfxe1.js (gEi, Ce) and chunk-rh5zq3bb.js (bQt, u$t,
    /// X, f$t), not measured. Only available routes take part in restoration.
    #[test]
    fn reopening_puts_the_session_after_the_option_and_environment_before_all_settings() {
        let route = Some("anthropic::last");
        let all = ["local", "shared", "user"];
        assert_eq!(
            sources("flag", "env", all).pick_for(route),
            picked("flag", Origin::Option)
        );
        assert_eq!(
            sources("", "env", all).pick_for(route),
            picked("env", Origin::Environment)
        );
        for settings in [all, ["", "shared", "user"], ["", "", "user"], ["", "", ""]] {
            assert_eq!(
                sources("", "", settings).pick_for(route),
                picked("anthropic::last", Origin::Session)
            );
        }
        assert_eq!(
            sources("", "", all).pick_for(None),
            picked("local", Origin::LocalSettings)
        );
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
