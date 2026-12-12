//! A Workspace's project settings file, `.ryuzi/settings.json` (ADR 0005), read only as far as
//! opening the Workspace needs: whether it parses and whether it sets environment variables, and
//! in print mode its environment values and the number of its allow rules. Also the user settings
//! file, `settings.json` in the global data directory (ADR 0004), as far as its `tui` and `model`
//! settings, and the `model` setting of the local, project and user settings files. The plugin
//! settings of all three: `enabledPlugins`, and the marketplaces the user declares.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::profile;
use crate::domain::permission::{Mode, Rule, Source, SourceSettings};
use crate::domain::plugin::Scope;
use crate::domain::renderer::Renderer;
use crate::domain::workspace::{ProjectSettings, ProjectValues, SettingsError};

/// The renderer the user settings file asks for. `"tui": "default"` is the classic renderer, as
/// /tui classic writes it; anything else, and a missing or invalid file, is the fullscreen one.
pub fn user_renderer() -> Renderer {
    let tui = user_settings_file()
        .and_then(|file| fs::read(file).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|settings| Some(settings.get("tui")?.as_str()?.to_owned()));
    renderer(tui.as_deref())
}

fn renderer(tui: Option<&str>) -> Renderer {
    match tui {
        Some("default") => Renderer::Classic,
        _ => Renderer::Fullscreen,
    }
}

/// Sets `tui` in the user settings file and keeps every other key in its place. A file that is
/// not a JSON object is left as it is.
pub fn set_user_renderer(renderer: Renderer) -> io::Result<()> {
    match user_settings_file() {
        Some(file) => set_renderer_in(&file, renderer),
        None => Ok(()),
    }
}

/// As `set_user_renderer`, in the settings file `file`. A missing directory for it is made.
fn set_renderer_in(file: &Path, renderer: Renderer) -> io::Result<()> {
    change(file, |settings| {
        // A file whose tui already names the renderer is not written
        // (fixtures/terminal/tui-noops-120x40.json).
        let before = settings.get("tui").cloned();
        set_tui(settings, renderer);
        settings.get("tui") != before.as_ref()
    })
}

/// Sets `model` in the user settings file, as /model saves the default for new sessions, and
/// keeps every other key in its place.
pub fn set_user_model(model: &str) -> io::Result<()> {
    match user_settings_file() {
        Some(file) => set_model_in(&file, model),
        None => Ok(()),
    }
}

/// As `set_user_model`, in the settings file `file`.
fn set_model_in(file: &Path, model: &str) -> io::Result<()> {
    change(file, |settings| {
        settings.insert("model".into(), model.into());
        true
    })
}

/// Adds `rule` to the allow rules of `workspace`'s local settings file,
/// `.ryuzi/settings.local.json` (ADR 0005), keeping every other key in its place, as a prompt's
/// "don't ask again" choice saves it (fixtures/authorization/bash-repeat-approval-120x40.json:
/// `{"permissions": {"allow": ["Bash(ping *)"]}}`, two-space indents and a final LF). A rule
/// already there is not added again.
pub fn add_local_allow_rule(workspace: &Path, rule: &str) -> io::Result<()> {
    let file = workspace.join(".ryuzi").join("settings.local.json");
    change(&file, |settings| {
        let permissions = settings
            .entry("permissions")
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(permissions) = permissions.as_object_mut() else {
            return false;
        };
        let allow = permissions
            .entry("allow")
            .or_insert_with(|| Value::Array(Vec::new()));
        let Some(allow) = allow.as_array_mut() else {
            return false;
        };
        if allow.iter().any(|known| known.as_str() == Some(rule)) {
            return false;
        }
        allow.push(rule.into());
        true
    })
}

/// The settings file of `scope` for `workspace`: the user settings file, or its project or local
/// settings file (ADR 0004, ADR 0005).
pub fn scope_file(scope: Scope, workspace: &Path) -> Option<PathBuf> {
    let project = workspace.join(".ryuzi");
    match scope {
        Scope::User => user_settings_file(),
        Scope::Project => Some(project.join("settings.json")),
        Scope::Local => Some(project.join("settings.local.json")),
    }
}

/// The `enabledPlugins` entries of the user, project and local settings files of `workspace`,
/// each with its file's scope. A missing, unreadable or invalid file, and a value that is not a
/// boolean, set nothing.
pub fn enabled_plugins(workspace: &Path) -> Vec<(Scope, Vec<(String, bool)>)> {
    [Scope::User, Scope::Project, Scope::Local]
        .into_iter()
        .map(|scope| {
            let entries = scope_file(scope, workspace)
                .and_then(|file| fs::read(file).ok())
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                .and_then(|settings| {
                    let enabled = settings.get("enabledPlugins")?.as_object()?;
                    Some(
                        enabled
                            .iter()
                            .filter_map(|(key, on)| Some((key.clone(), on.as_bool()?)))
                            .collect(),
                    )
                })
                .unwrap_or_default();
            (scope, entries)
        })
        .collect()
}

/// Declares the directory marketplace `name` at `path` in the user settings file's
/// `extraKnownMarketplaces`, keeping every other key in its place
/// (fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json, afterPrep).
pub fn add_marketplace(name: &str, path: &str) -> io::Result<()> {
    let file = user_settings_file().ok_or_else(|| io::Error::other("no profile"))?;
    change(&file, |settings| {
        let known = settings
            .entry("extraKnownMarketplaces")
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(known) = known.as_object_mut() else {
            return false;
        };
        let source = serde_json::json!({"source": {"source": "directory", "path": path}});
        known.insert(name.to_owned(), source);
        true
    })
}

/// Sets `enabledPlugins.{key}` to true in the settings file `file`, keeping every other key in its
/// place.
pub fn enable_plugin(file: &Path, key: &str) -> io::Result<()> {
    change(file, |settings| {
        let enabled = settings
            .entry("enabledPlugins")
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(enabled) = enabled.as_object_mut() else {
            return false;
        };
        enabled.insert(key.to_owned(), Value::Bool(true));
        true
    })
}

/// Whether a change can be written to the settings file `file`: true when it is missing or a JSON
/// object, false when it is JSON but not an object, and an error of the kind `InvalidData` when
/// it is not JSON.
pub fn changeable(file: &Path) -> io::Result<bool> {
    match fs::read(file) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(Value::Object(_)) => Ok(true),
            Ok(_) => Ok(false),
            Err(error) => Err(io::Error::new(io::ErrorKind::InvalidData, error)),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error),
    }
}

/// Writes the settings file `file`, JSON but not an object, back with the value it holds, with
/// two-space indents and a final line feed, as the comparator's install does when such a file
/// should enable a plugin (evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B: b11, `[]`).
pub fn write_back(file: &Path) -> io::Result<()> {
    let value: Value = serde_json::from_slice(&fs::read(file)?)?;
    let mut text = serde_json::to_string_pretty(&value)?;
    text.push('\n');
    fs::write(file, text)
}

/// Applies `edit` to the JSON object in the settings file `file`, or to an empty one when there
/// is no file, and writes the result when `edit` returns true. A file that is not a JSON object
/// is left as it is, and the error is of the kind `InvalidData`. A missing directory is made.
fn change(file: &Path, edit: impl FnOnce(&mut Map<String, Value>) -> bool) -> io::Result<()> {
    let mut settings = match fs::read(file) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(Value::Object(settings)) => settings,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{}: not a JSON object", file.display()),
                ))
            }
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Map::new(),
        Err(error) => return Err(error),
    };
    if !edit(&mut settings) {
        return Ok(());
    }
    let mut text = serde_json::to_string_pretty(&settings)?;
    text.push('\n');
    if let Some(directory) = file.parent() {
        fs::create_dir_all(directory)?;
    }
    fs::write(file, text)
}

fn set_tui(settings: &mut Map<String, Value>, renderer: Renderer) {
    let value = match renderer {
        Renderer::Classic => "default",
        Renderer::Fullscreen => "fullscreen",
    };
    settings.insert("tui".into(), value.into());
}

/// The user settings file, `settings.json` in the global data directory.
pub fn user_settings_file() -> Option<PathBuf> {
    Some(profile::data_dir()?.join("settings.json"))
}

/// The project settings file of `workspace`, relative to it.
pub const PROJECT_FILE: &str = ".ryuzi/settings.json";

/// The local settings file of `workspace`, relative to it (ADR 0005).
pub const LOCAL_FILE: &str = ".ryuzi/settings.local.json";

/// Reads the project settings file of `workspace`. A missing or unreadable file counts as absent.
pub fn project_settings(workspace: &Path) -> ProjectSettings {
    let file = workspace.join(".ryuzi").join("settings.json");
    match fs::read(&file) {
        Ok(bytes) => parse(file, &bytes),
        Err(_) => ProjectSettings::Absent,
    }
}

/// The values print mode uses from the project settings file of `workspace`. A missing,
/// unreadable or invalid file sets nothing.
pub fn project_values(workspace: &Path) -> ProjectValues {
    let file = workspace.join(".ryuzi").join("settings.json");
    fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .map(|settings| values(&settings))
        .unwrap_or_default()
}

/// The `model` setting of the local settings file of `workspace`, `.ryuzi/settings.local.json`,
/// of its project settings file and of the user settings file, in that order. A missing,
/// unreadable or invalid file, and a value that is not a string, set nothing.
pub fn model_settings(workspace: &Path) -> [Option<String>; 3] {
    let project = workspace.join(".ryuzi");
    let files = [
        Some(project.join("settings.local.json")),
        Some(project.join("settings.json")),
        user_settings_file(),
    ];
    files.map(|file| {
        let settings = serde_json::from_slice::<Value>(&fs::read(file?).ok()?).ok()?;
        model(&settings)
    })
}

fn model(settings: &Value) -> Option<String> {
    Some(settings.get("model")?.as_str()?.to_owned())
}

/// The permission settings of the user, project and local files of `workspace`, in that order,
/// each with its source (ADR 0004, ADR 0005). A missing or unreadable file, or one that is not a
/// JSON object, sets nothing. A file whose `permissions.defaultMode` or
/// `permissions.disableBypassPermissionsMode` is invalid is skipped, as the comparator skips a
/// file with a schema error (fixtures/settings/permission-default-mode-print.json and
/// disable-bypass-permissions-mode-print.json).
pub fn permission_settings(workspace: &Path) -> Vec<(Source, SourceSettings)> {
    let project = workspace.join(".ryuzi");
    let files = [
        (Source::User, user_settings_file()),
        (Source::Project, Some(project.join("settings.json"))),
        (Source::Local, Some(project.join("settings.local.json"))),
    ];
    files
        .into_iter()
        .filter_map(|(source, file)| {
            let settings = serde_json::from_slice::<Value>(&fs::read(file?).ok()?).ok()?;
            Some((source, permissions(&settings)?))
        })
        .collect()
}

/// A settings object's permission settings; `None` when one of them is invalid.
fn permissions(settings: &Value) -> Option<SourceSettings> {
    let Some(permissions) = settings.get("permissions") else {
        return Some(SourceSettings::default());
    };
    let rules = |list: &str| -> Vec<Rule> {
        permissions
            .get(list)
            .and_then(Value::as_array)
            .map(|rules| {
                rules
                    .iter()
                    .filter_map(Value::as_str)
                    .filter_map(Rule::parse)
                    .collect()
            })
            .unwrap_or_default()
    };
    let default_mode = match permissions.get("defaultMode") {
        None => None,
        Some(Value::String(mode)) if mode == "auto" => Some(None),
        Some(Value::String(mode)) => Some(Some(Mode::parse(mode)?)),
        Some(_) => return None,
    };
    let disable_bypass = match permissions.get("disableBypassPermissionsMode") {
        None => false,
        Some(Value::String(value)) if value == "disable" => true,
        Some(_) => return None,
    };
    let directories = permissions
        .get("additionalDirectories")
        .and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    Some(SourceSettings {
        allow: rules("allow"),
        deny: rules("deny"),
        ask: rules("ask"),
        default_mode,
        disable_bypass,
        directories,
    })
}

/// Whether the local settings file of `workspace` loads: it parses as a JSON object whose
/// `model`, if it has one, is a string. Other keys are not checked.
pub fn local_settings_load(workspace: &Path) -> bool {
    let file = workspace.join(".ryuzi").join("settings.local.json");
    fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .is_some_and(|settings| loads(&settings))
}

fn loads(settings: &Value) -> bool {
    settings.is_object() && settings.get("model").is_none_or(Value::is_string)
}

/// The `env` object's string values, in the file's order, and the number of allow rules. A value
/// that holds a NUL, which no environment variable can, is left out.
fn values(settings: &Value) -> ProjectValues {
    let env = settings
        .get("env")
        .and_then(Value::as_object)
        .map(|env| {
            env.iter()
                .filter_map(|(name, value)| {
                    let value = value.as_str().filter(|value| !value.contains('\0'))?;
                    Some((name.clone(), value.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default();
    let count = |pointer: &str| {
        settings
            .pointer(pointer)
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    };
    ProjectValues {
        env,
        allow_rules: count("/permissions/allow"),
        additional_directories: count("/permissions/additionalDirectories"),
    }
}

/// Classifies a settings file's contents. An empty or blank file counts as absent.
fn parse(file: PathBuf, bytes: &[u8]) -> ProjectSettings {
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return ProjectSettings::Absent;
    }
    match serde_json::from_slice::<Value>(bytes) {
        Ok(settings) => ProjectSettings::Valid {
            sets_environment: settings
                .get("env")
                .and_then(Value::as_object)
                .is_some_and(|env| !env.is_empty()),
        },
        Err(error) => ProjectSettings::Invalid(SettingsError {
            file,
            line: error.line(),
            // The end of input right after a line break is column 1, not 0.
            column: error.column().max(1),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> PathBuf {
        PathBuf::from(r"D:\w\.ryuzi\settings.json")
    }

    #[test]
    fn a_blank_file_is_absent() {
        assert_eq!(parse(file(), b""), ProjectSettings::Absent);
        assert_eq!(parse(file(), b" \r\n"), ProjectSettings::Absent);
    }

    #[test]
    fn a_non_empty_env_object_sets_environment_variables() {
        assert_eq!(
            parse(file(), br#"{"env": {"A": "1"}, "model": "m"}"#),
            ProjectSettings::Valid {
                sets_environment: true
            }
        );
        assert_eq!(
            parse(file(), br#"{"env": {}, "model": "m"}"#),
            ProjectSettings::Valid {
                sets_environment: false
            }
        );
    }

    #[test]
    fn print_mode_reads_string_env_values_in_order_and_counts_allow_rules() {
        let settings = serde_json::from_str(
            r#"{"env": {"Z": "1", "A": "2", "N": 3}, "permissions": {"allow": ["a", "b"]}}"#,
        )
        .unwrap();
        assert_eq!(
            values(&settings),
            ProjectValues {
                env: vec![("Z".into(), "1".into()), ("A".into(), "2".into())],
                allow_rules: 2,
                additional_directories: 0,
            }
        );
        let empty = serde_json::from_str(r#"{"permissions": {"deny": ["a"]}}"#).unwrap();
        assert_eq!(values(&empty), ProjectValues::default());
    }

    #[test]
    fn print_mode_reads_a_string_model_setting_only() {
        let read = |text: &str| model(&serde_json::from_str(text).unwrap());
        assert_eq!(
            read(r#"{"model": "claude-opus-4-6"}"#),
            Some("claude-opus-4-6".into())
        );
        assert_eq!(read(r#"{"model": ""}"#), Some(String::new()));
        assert_eq!(read(r#"{"model": 4}"#), None);
        assert_eq!(read(r#"{"env": {"ANTHROPIC_MODEL": "m"}}"#), None);
        assert_eq!(read(r#"["model"]"#), None);
    }

    #[test]
    fn a_local_file_loads_as_an_object_with_a_string_model_if_any() {
        let read = |text: &str| loads(&serde_json::from_str(text).unwrap());
        assert!(read(r#"{"model": "claude-haiku-4-5"}"#));
        assert!(read(r#"{"permissions": {"allow": ["Bash(ls)"]}}"#));
        assert!(read("{}"));
        assert!(!read(r#"{"model": 4}"#));
        assert!(!read(r#"["model"]"#));
    }

    #[test]
    fn permission_settings_read_rules_modes_and_skip_an_invalid_file() {
        let read = |text: &str| permissions(&serde_json::from_str(text).unwrap());
        let settings = read(
            r#"{"permissions": {"allow": ["Bash(mkdir *)", 4], "deny": ["Edit"], "ask": ["Read(x)"], "defaultMode": "manual", "disableBypassPermissionsMode": "disable", "additionalDirectories": ["~/extra", 5]}}"#,
        )
        .unwrap();
        assert_eq!(settings.directories, ["~/extra"]);
        assert_eq!(settings.allow, [Rule::parse("Bash(mkdir *)").unwrap()]);
        assert_eq!(settings.deny, [Rule::parse("Edit").unwrap()]);
        assert_eq!(settings.ask, [Rule::parse("Read(x)").unwrap()]);
        assert_eq!(settings.default_mode, Some(Some(Mode::Default)));
        assert!(settings.disable_bypass);
        assert_eq!(
            read(r#"{"permissions": {"defaultMode": "auto"}}"#)
                .unwrap()
                .default_mode,
            Some(None)
        );
        assert_eq!(read(r#"{"permissions": {"defaultMode": "yolo"}}"#), None);
        assert_eq!(
            read(r#"{"permissions": {"disableBypassPermissionsMode": true}}"#),
            None
        );
        assert_eq!(read(r#"{"model": "m"}"#), Some(SourceSettings::default()));
    }

    #[test]
    fn a_saved_rule_joins_the_local_allow_rules_once() {
        let scratch = profile::tests::Scratch::new("local-rule");
        let file = scratch.0.join(".ryuzi").join("settings.local.json");
        add_local_allow_rule(&scratch.0, "Bash(ping *)").unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"permissions\": {\n    \"allow\": [\n      \"Bash(ping *)\"\n    ]\n  }\n}\n"
        );
        add_local_allow_rule(&scratch.0, "Bash(ping *)").unwrap();
        add_local_allow_rule(&scratch.0, "Bash(git *)").unwrap();
        let settings: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(
            settings["permissions"]["allow"],
            serde_json::json!(["Bash(ping *)", "Bash(git *)"])
        );
    }

    #[test]
    fn only_default_chooses_the_classic_renderer() {
        assert_eq!(renderer(Some("default")), Renderer::Classic);
        assert_eq!(renderer(Some("fullscreen")), Renderer::Fullscreen);
        assert_eq!(renderer(Some("classic")), Renderer::Fullscreen);
        assert_eq!(renderer(None), Renderer::Fullscreen);
    }

    #[test]
    fn setting_the_renderer_keeps_the_other_keys_in_place() {
        let Value::Object(mut settings) =
            serde_json::from_str(r#"{"tui": "default", "theme": "auto"}"#).unwrap()
        else {
            panic!("not an object")
        };
        set_tui(&mut settings, Renderer::Fullscreen);
        assert_eq!(
            serde_json::to_string_pretty(&settings).unwrap(),
            "{\n  \"tui\": \"fullscreen\",\n  \"theme\": \"auto\"\n}"
        );
    }

    #[test]
    fn setting_the_renderer_makes_the_settings_files_directory() {
        let scratch = profile::tests::Scratch::new("renderer-directory");
        let file = scratch.0.join(".ryuzi").join("settings.json");
        set_renderer_in(&file, Renderer::Classic).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"tui\": \"default\"\n}\n"
        );
    }

    #[test]
    fn setting_the_model_makes_the_file_replaces_the_value_in_place_or_appends_it() {
        let scratch = profile::tests::Scratch::new("model-setting");
        let file = scratch.0.join(".ryuzi").join("settings.json");
        let read = || fs::read_to_string(&file).unwrap();
        set_model_in(&file, "claude-sonnet-4-6").unwrap();
        assert_eq!(read(), "{\n  \"model\": \"claude-sonnet-4-6\"\n}\n");
        fs::write(
            &file,
            r#"{"theme": "auto", "model": "a", "cleanupPeriodDays": 30}"#,
        )
        .unwrap();
        set_model_in(&file, "openai::org/model").unwrap();
        assert_eq!(
            read(),
            "{\n  \"theme\": \"auto\",\n  \"model\": \"openai::org/model\",\n  \
             \"cleanupPeriodDays\": 30\n}\n"
        );
        fs::write(&file, r#"{"theme": "auto"}"#).unwrap();
        set_model_in(&file, "b").unwrap();
        assert_eq!(read(), "{\n  \"theme\": \"auto\",\n  \"model\": \"b\"\n}\n");
        // A file that is not a JSON object is left as it is.
        for text in ["[\"model\"]", "{\"model\": "] {
            fs::write(&file, text).unwrap();
            let error = set_model_in(&file, "c").unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{text}");
            assert_eq!(read(), text);
        }
    }

    #[test]
    fn a_truncated_object_fails_at_line_2_column_1() {
        assert_eq!(
            parse(file(), b"{\"model\": \"claude-opus-4-6\",\n"),
            ProjectSettings::Invalid(SettingsError {
                file: file(),
                line: 2,
                column: 1
            })
        );
    }
}
