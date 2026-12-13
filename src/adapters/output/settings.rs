//! A Workspace's project settings file, `.ryuzi/settings.json` (ADR 0005), read only as far as
//! opening the Workspace needs: whether it parses and whether it sets environment variables, and
//! in print mode its environment values and the number of its allow rules. Also the user settings
//! file, `settings.json` in the global data directory (ADR 0004), as far as its `tui` and `model`
//! settings, and the `model` setting of the local, project and user settings files.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::profile;
use crate::domain::permission::{Kind, Mode, Rule, Source, SourceSettings};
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
        Ok(settings.get("tui") != before.as_ref())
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
        Ok(true)
    })
}

/// Adds `rule` to the allow rules of `workspace`'s local settings file,
/// `.ryuzi/settings.local.json` (ADR 0005), keeping every other key in its place, as a prompt's
/// "don't ask again" choice saves it (fixtures/authorization/bash-repeat-approval-120x40.json:
/// `{"permissions": {"allow": ["Bash(ping *)"]}}`, two-space indents and a final LF). A rule
/// already there is not added again. A file whose `permissions` or allow list has another shape
/// is refused, as the /permissions panel's change refuses it.
pub fn add_local_allow_rule(workspace: &Path, rule: &Rule) -> io::Result<()> {
    let file = workspace.join(".ryuzi").join("settings.local.json");
    let text = rule.text();
    change_permissions(&file, Kind::Allow.name(), Order::Kept, |rules| {
        add_once(rules, text)
    })
}

/// Adds `entry` to `entries` unless it is there; whether it was added.
fn add_once(entries: &mut Vec<Value>, entry: String) -> bool {
    if entries.iter().any(|known| known.as_str() == Some(&entry)) {
        return false;
    }
    entries.push(entry.into());
    true
}

/// The key order of a settings file a permission change rewrites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Order {
    /// The comparator's, as the /permissions panel and /add-dir rewrite a file.
    Comparators,
    /// The file's own, as a permission prompt's save keeps it, which no fixture orders.
    Kept,
}

/// The top-level keys whose place in a rewritten file the comparator decides, in its order: those
/// fixtures/settings/settings-key-order-and-detailed-view-120x40.json measures. Its other known
/// keys are not measured; they stay with the unknown ones, after these, in the file's order.
const KEY_ORDER: [&str; 4] = ["env", "permissions", "model", "theme"];

/// The keys of `permissions` that Ryuzi reads, in the comparator's order (allow before ask is
/// measured, order-perm-add-mixed; the rest from its settings schema, static reading).
const PERMISSION_ORDER: [&str; 6] = [
    "allow",
    "deny",
    "ask",
    "defaultMode",
    "disableBypassPermissionsMode",
    "additionalDirectories",
];

/// The keys of `object` in the comparator's order: those of `order` first, in that order, then
/// the others in the object's.
fn ordered(object: &mut Map<String, Value>, order: &[&str]) {
    let mut entries: Vec<(String, Value)> = std::mem::take(object).into_iter().collect();
    entries.sort_by_key(|(key, _)| {
        order
            .iter()
            .position(|known| known == key)
            .unwrap_or(order.len())
    });
    object.extend(entries);
}

/// Changes the list `list` of `permissions` in the settings file `file` with `edit`, which says
/// whether it changed anything, as the comparator rewrites a file it saves a permission change
/// in: with `order` the comparator's, the file's keys in its order, and a key the change adds
/// last in its object (ADR 0005; fixtures/settings/settings-key-order-and-detailed-view-120x40.json,
/// order-perm-add-mixed and order-perm-add-ask-only). An emptied list stays
/// (permissions-panel-flows-120x40.json, delete-project-ask). A `permissions` that is not an
/// object, or a list that is not an array, is left as it is, and the error is of the kind
/// `InvalidData`.
fn change_permissions(
    file: &Path,
    list: &str,
    order: Order,
    edit: impl FnOnce(&mut Vec<Value>) -> bool,
) -> io::Result<()> {
    let invalid = |what: String| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: {what}", file.display()),
        )
    };
    let reorder = order == Order::Comparators;
    change(file, |settings| {
        if reorder {
            ordered(settings, &KEY_ORDER);
        }
        let permissions = settings
            .entry("permissions")
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(permissions) = permissions.as_object_mut() else {
            return Err(invalid("\"permissions\" is not a JSON object".to_owned()));
        };
        if reorder {
            ordered(permissions, &PERMISSION_ORDER);
        }
        let entries = permissions
            .entry(list)
            .or_insert_with(|| Value::Array(Vec::new()));
        match entries.as_array_mut() {
            Some(entries) => Ok(edit(entries)),
            None => Err(invalid(format!(
                "\"permissions.{list}\" is not a JSON array"
            ))),
        }
    })
}

/// Adds `rule` to the `kind` rules of the settings file `file`, as the /permissions panel saves
/// it. A rule already there is not added again.
pub fn add_rule(file: &Path, kind: Kind, rule: &Rule) -> io::Result<()> {
    let text = rule.text();
    change_permissions(file, kind.name(), Order::Comparators, |rules| {
        add_once(rules, text)
    })
}

/// Removes every entry that is `rule` from the `kind` rules of the settings file `file`, as the
/// /permissions panel deletes it.
pub fn delete_rule(file: &Path, kind: Kind, rule: &Rule) -> io::Result<()> {
    change_permissions(file, kind.name(), Order::Comparators, |rules| {
        let before = rules.len();
        rules.retain(|known| known.as_str().and_then(Rule::parse).as_ref() != Some(rule));
        rules.len() != before
    })
}

/// Adds `folder` to the additional directories of the settings file `file`, as /add-dir's second
/// choice remembers it: the path as given, a Windows path with backslashes
/// (fixtures/settings/add-dir-120x40-and-print.json, remember-accept-edits).
pub fn add_directory(file: &Path, folder: &Path) -> io::Result<()> {
    let folder = folder.to_string_lossy().into_owned();
    change_permissions(
        file,
        "additionalDirectories",
        Order::Comparators,
        |folders| add_once(folders, folder),
    )
}

/// The settings file of `source` for `workspace`: the user file, or the project or local file
/// (ADR 0004, ADR 0005). Other sources have none.
pub fn source_file(workspace: &Path, source: Source) -> Option<PathBuf> {
    let project = workspace.join(".ryuzi");
    match source {
        Source::User => user_settings_file(),
        Source::Project => Some(project.join("settings.json")),
        Source::Local => Some(project.join("settings.local.json")),
        Source::CliArg | Source::Session => None,
    }
}

/// Applies `edit` to the JSON object in the settings file `file`, or to an empty one when there
/// is no file, and writes the result when `edit` returns true. A file that is not a JSON object,
/// or that `edit` refuses, is left as it is, and the error is of the kind `InvalidData`. A
/// missing directory is made.
fn change(
    file: &Path,
    edit: impl FnOnce(&mut Map<String, Value>) -> io::Result<bool>,
) -> io::Result<()> {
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
    if !edit(&mut settings)? {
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

/// The proxy endpoints the OpenCode Free lane may rotate through, from the user
/// settings file's `zenProxies` list: each entry as written, with `http://`
/// supplied when it names no scheme, blanks and non-strings skipped, repeats
/// dropped. An absent, unreadable or invalid file, and any other shape of the
/// setting, configure no proxies.
pub fn zen_proxies() -> Vec<String> {
    let settings = user_settings_file()
        .and_then(|file| fs::read(file).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    settings.as_ref().map_or_else(Vec::new, zen_proxies_in)
}

fn zen_proxies_in(settings: &Value) -> Vec<String> {
    let Some(entries) = settings.get("zenProxies").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut proxies: Vec<String> = Vec::new();
    for entry in entries {
        let Some(entry) = entry.as_str() else {
            continue;
        };
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let entry = if entry.contains("://") {
            entry.to_owned()
        } else {
            format!("http://{entry}")
        };
        if !proxies.contains(&entry) {
            proxies.push(entry);
        }
    }
    proxies
}

/// The project settings file of `workspace`, relative to it.
pub const PROJECT_FILE: &str = ".ryuzi/settings.json";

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
    fn zen_proxies_reads_the_user_settings_list() {
        let settings: Value = serde_json::from_str(
            r#"{"zenProxies": [" 127.0.0.1:18090 ", "https://user:pass@proxy.example.com:3128", "", 7, "127.0.0.1:18090", "http://127.0.0.1:18090"]}"#,
        )
        .unwrap();
        assert_eq!(
            zen_proxies_in(&settings),
            [
                "http://127.0.0.1:18090",
                "https://user:pass@proxy.example.com:3128"
            ]
        );
        assert!(zen_proxies_in(&serde_json::json!({"model": "m"})).is_empty());
        assert!(
            zen_proxies_in(&serde_json::json!({"zenProxies": "http://127.0.0.1:18090"})).is_empty()
        );
        assert!(zen_proxies_in(&Value::Null).is_empty());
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

    /// A prompt's saved rule joins the local allow rules once, the file's keys kept in their
    /// order; a local file whose `permissions` or allow list has another shape is left as it is
    /// and refused, as the panel's save refuses it, so the prompt's save reports nothing saved.
    #[test]
    fn a_saved_rule_joins_the_local_allow_rules_once() {
        let scratch = profile::tests::Scratch::new("local-rule");
        let file = scratch.0.join(".ryuzi").join("settings.local.json");
        let ping = Rule::parse("Bash(ping *)").unwrap();
        add_local_allow_rule(&scratch.0, &ping).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"permissions\": {\n    \"allow\": [\n      \"Bash(ping *)\"\n    ]\n  }\n}\n"
        );
        add_local_allow_rule(&scratch.0, &ping).unwrap();
        add_local_allow_rule(&scratch.0, &Rule::parse("Bash(git *)").unwrap()).unwrap();
        let settings: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(
            settings["permissions"]["allow"],
            serde_json::json!(["Bash(ping *)", "Bash(git *)"])
        );
        fs::write(
            &file,
            r#"{"model": "m", "permissions": {"ask": ["Bash(x)"]}, "env": {}}"#,
        )
        .unwrap();
        add_local_allow_rule(&scratch.0, &ping).unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"model\": \"m\",\n  \"permissions\": {\n    \"ask\": [\n      \"Bash(x)\"\n    \
             ],\n    \"allow\": [\n      \"Bash(ping *)\"\n    ]\n  },\n  \"env\": {}\n}\n"
        );
        for seed in [
            r#"{"permissions": []}"#,
            r#"{"permissions": {"allow": "x"}}"#,
        ] {
            fs::write(&file, seed).unwrap();
            let error = add_local_allow_rule(&scratch.0, &ping).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{seed}");
            assert_eq!(fs::read_to_string(&file).unwrap(), seed);
        }
    }

    /// fixtures/settings/settings-key-order-and-detailed-view-120x40.json (order-perm-add-mixed,
    /// order-perm-add-ask-only) and permissions-panel-flows-120x40.json (add-ask-user,
    /// delete-project-ask): a rule the panel adds or deletes rewrites the file with the known keys
    /// in the comparator's order, the others after them, and a new key last in its object.
    #[test]
    fn a_rewritten_settings_file_takes_the_comparators_key_order() {
        let order: Value = serde_json::from_str(include_str!(
            "../../../fixtures/settings/settings-key-order-and-detailed-view-120x40.json"
        ))
        .unwrap();
        let flows: Value = serde_json::from_str(include_str!(
            "../../../fixtures/settings/permissions-panel-flows-120x40.json"
        ))
        .unwrap();
        let case = |fixture: &Value, name: &str| -> Value {
            let cases = fixture["cases"].as_array().unwrap();
            cases
                .iter()
                .find(|case| case["name"] == name)
                .unwrap()
                .clone()
        };
        // Its own name: profile's key-order test runs in the same process.
        let scratch = profile::tests::Scratch::new("settings-key-order");
        let file = scratch.0.join("settings.json");
        let read = || fs::read_to_string(&file).unwrap();
        let rule = |text: &str| Rule::parse(text).unwrap();

        let mixed = case(&order, "order-model-mixed");
        fs::write(&file, mixed["seed"]["user"].as_str().unwrap()).unwrap();
        add_rule(&file, Kind::Allow, &rule("Bash(echo c09)")).unwrap();
        let expected = case(&order, "order-perm-add-mixed");
        assert_eq!(read(), expected["writes"]["user"].as_str().unwrap());

        let ask_only = case(&order, "order-perm-add-ask-only");
        fs::write(&file, ask_only["seed"]["user"].as_str().unwrap()).unwrap();
        add_rule(&file, Kind::Allow, &rule("Bash(echo c09)")).unwrap();
        assert_eq!(read(), ask_only["writes"]["user"].as_str().unwrap());

        fs::write(&file, r#"{"theme": "auto"}"#).unwrap();
        add_rule(&file, Kind::Ask, &rule("Bash(echo c09-ask)")).unwrap();
        let add_ask = case(&flows, "add-ask-user");
        assert_eq!(read(), add_ask["writes"]["user"].as_str().unwrap());

        let seeded = flows["seed"]["seeded"]["project"].as_str().unwrap();
        fs::write(&file, seeded).unwrap();
        delete_rule(&file, Kind::Ask, &rule("Bash(echo project-ask)")).unwrap();
        let deleted = case(&flows, "delete-project-ask");
        assert_eq!(read(), deleted["writes"]["project"].as_str().unwrap());

        // remember-accept-edits: the folder as a Windows path, in a new local file.
        let local = scratch.0.join(".ryuzi").join("settings.local.json");
        add_directory(&local, Path::new(r"D:\p\extraA")).unwrap();
        assert_eq!(
            fs::read_to_string(&local).unwrap(),
            "{\n  \"permissions\": {\n    \"additionalDirectories\": [\n      \"D:\\\\p\\\\extraA\"\n    ]\n  }\n}\n"
        );
    }

    /// A settings file whose `permissions` is not an object, or whose list is not an array, takes
    /// no change and says so, so that the panel can warn that the change was not saved.
    #[test]
    fn a_permission_change_to_a_file_of_another_shape_fails_and_writes_nothing() {
        let scratch = profile::tests::Scratch::new("permission-shape");
        let file = scratch.0.join("settings.json");
        let rule = Rule::parse("Bash(echo c09)").unwrap();
        for seed in [
            r#"{"permissions": []}"#,
            r#"{"permissions": {"allow": "Bash"}}"#,
            "[]",
        ] {
            fs::write(&file, seed).unwrap();
            let error = add_rule(&file, Kind::Allow, &rule).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{seed}");
            assert_eq!(fs::read_to_string(&file).unwrap(), seed);
        }
        fs::write(&file, r#"{"permissions": {"additionalDirectories": {}}}"#).unwrap();
        let error = add_directory(&file, Path::new(r"D:\p\extraA")).unwrap_err();
        assert!(error
            .to_string()
            .ends_with("\"permissions.additionalDirectories\" is not a JSON array"));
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
