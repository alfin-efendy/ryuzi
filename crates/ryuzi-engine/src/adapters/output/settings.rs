//! A Workspace's project settings file, `.ryuzi/settings.json` (ADR 0005), read only as far as
//! opening the Workspace needs: whether it parses and whether it sets environment variables, and
//! in print mode its environment values and the number of its allow rules. Also the user settings
//! file, `settings.json` in the global data directory (ADR 0004), as far as its `tui`, `theme` and
//! `model` settings, and the `model` setting of the local, project and user settings files. The plugin
//! settings of all three: `enabledPlugins`, and the marketplaces the user declares.

pub mod hooks;
pub mod transcript;

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde_json::{Map, Value};

use super::{profile, safe_mode};
use crate::application::tools::web_search::Service;
use crate::domain::cross_session::Setting;
use crate::domain::permission::{Kind, Mode, Rule, Source, SourceSettings};
use crate::domain::plugin::Scope;
use crate::domain::renderer::Renderer;
use crate::domain::teammate;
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

/// Check for an explicit choice in the very object being edited. Only a successful write
/// completes the offer (chunk-y7wnvg18.js, wOl).
pub fn save_renderer_trial(fullscreen: bool) -> io::Result<bool> {
    let Some(file) = user_settings_file() else {
        return Ok(false);
    };
    let mut saved = false;
    change(&file, |settings| {
        saved =
            crate::domain::renderer::keeps_trial(true, fullscreen, settings.contains_key("tui"));
        if saved {
            set_tui(settings, Renderer::Fullscreen);
        }
        Ok(saved)
    })?;
    Ok(saved)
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

/// The `theme` setting of the user settings file, when it is a string: a built-in theme's name
/// or a custom theme's `custom:<slug>`, which Ryuzi keeps as it is.
pub fn user_theme() -> Option<String> {
    theme_in(&user_settings_file()?)
}

fn theme_in(file: &Path) -> Option<String> {
    let settings: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    Some(settings.get("theme")?.as_str()?.to_owned())
}

/// Sets `theme` in the user settings file, as the theme picker's Enter does.
pub fn set_user_theme(value: &str) -> io::Result<()> {
    match user_settings_file() {
        Some(file) => set_theme_in(&file, value),
        None => Ok(()),
    }
}

/// As `set_user_theme`, in the settings file `file`. The file is written even when it already
/// names the theme, its keys in the settings schema's order as the comparator writes it after
/// reading it through the schema (fixtures/terminal/theme-picker-120x40.json, settingsOrder).
fn set_theme_in(file: &Path, value: &str) -> io::Result<()> {
    change(file, |settings| {
        settings.insert("theme".into(), value.into());
        if read_through_schema(settings) {
            *settings = in_schema_order(std::mem::take(settings));
        }
        Ok(true)
    })
}

/// Whether the user settings file turns syntax highlighting off: `syntaxHighlightingDisabled`
/// true.
pub fn user_syntax_highlighting_disabled() -> bool {
    user_settings_file().is_some_and(|file| syntax_highlighting_disabled_in(&file))
}

fn syntax_highlighting_disabled_in(file: &Path) -> bool {
    let read = || -> Option<bool> {
        let settings: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        settings.get("syntaxHighlightingDisabled")?.as_bool()
    };
    read().unwrap_or(false)
}

/// Sets `syntaxHighlightingDisabled` in the user settings file, as Ctrl+T in the theme picker does.
pub fn set_user_syntax_highlighting_disabled(disabled: bool) -> io::Result<()> {
    match user_settings_file() {
        Some(file) => set_syntax_highlighting_disabled_in(&file, disabled),
        None => Ok(()),
    }
}

/// As `set_user_syntax_highlighting_disabled`, in the settings file `file`. A file the comparator
/// reads through its schema is put in the schema's order first, so that a key it did not hold
/// comes last (fixtures/terminal/custom-themes-and-highlighting-120x40.json, syntaxToggle).
fn set_syntax_highlighting_disabled_in(file: &Path, disabled: bool) -> io::Result<()> {
    change(file, |settings| {
        if read_through_schema(settings) {
            *settings = in_schema_order(std::mem::take(settings));
        }
        settings.insert("syntaxHighlightingDisabled".into(), disabled.into());
        Ok(true)
    })
}

/// The value of the variable `name` in the `env` object of the local, project or user settings
/// file of `workspace`, the first that sets it as a string. The reference applies these values over
/// its own environment, so one of them wins over the shell's
/// (fixtures/terminal/wheel-scroll-120x40.json, persisted).
pub fn settings_variable(workspace: &Path, name: &str) -> Option<String> {
    [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ]
    .into_iter()
    .flatten()
    .find_map(|file| variable_in(&file, name))
}

/// Defaults for Agent calls and workflow agents. Safe mode skips settings-file customization.
pub fn subagent_defaults(workspace: &Path) -> crate::application::tools::agent::Defaults {
    use crate::application::tools::agent::Defaults;

    if safe_mode::on() {
        return Defaults::from_env(|name| std::env::var(name).ok());
    }
    let files = [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ];
    let env: Vec<_> = files
        .into_iter()
        .filter_map(|file| read_settings(file.as_deref()))
        .filter(|settings| {
            read_through_schema(settings.as_object().expect("settings object"))
                && permissions(settings).is_some()
                && settings
                    .pointer("/permissions/allow")
                    .is_none_or(Value::is_array)
        })
        .flat_map(|settings| values(&settings).env)
        .collect();
    Defaults::from_env(|name| {
        env.iter()
            .find(|(key, _)| {
                if cfg!(windows) {
                    key.eq_ignore_ascii_case(name)
                } else {
                    key == name
                }
            })
            .map(|(_, value)| value.clone())
            .or_else(|| std::env::var(name).ok())
    })
}

fn variable_in(file: &Path, name: &str) -> Option<String> {
    let settings: Value = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    Some(settings.get("env")?.get(name)?.as_str()?.to_owned())
}

/// Sets the variable `name` to `value` in the `env` object of the user settings file, or removes
/// it, as /scroll-speed's Enter does.
pub fn set_user_variable(name: &str, value: Option<&str>) -> io::Result<()> {
    match user_settings_file() {
        Some(file) => set_variable_in(&file, name, value),
        None => Ok(()),
    }
}

/// As `set_user_variable`, in the settings file `file`. A file the reference reads through its
/// schema is put in the schema's order first, so that an `env` it did not hold comes last, and
/// removing the variable leaves the `env` object (fixtures/terminal/wheel-scroll-120x40.json,
/// save, reset and series).
fn set_variable_in(file: &Path, name: &str, value: Option<&str>) -> io::Result<()> {
    change(file, |settings| {
        if read_through_schema(settings) {
            *settings = in_schema_order(std::mem::take(settings));
        }
        let env = settings
            .entry("env")
            .or_insert_with(|| Value::Object(Map::new()));
        if !env.is_object() {
            *env = Value::Object(Map::new());
        }
        let env = env.as_object_mut().expect("an object");
        match value {
            Some(value) => {
                env.insert(name.into(), value.into());
            }
            None => {
                env.remove(name);
            }
        }
        Ok(true)
    })
}

/// The member of the user's settings file that lets a limit move requests between the saved
/// accounts of each Provider it holds `true` for (ADR 0101).
const SWITCH_ACCOUNTS: &str = "switchAccountAtLimit";

/// Whether the user's settings file in the data directory `dir` turns that on for `provider`, or
/// `None` when the file cannot be read or is no settings: a person may be in the middle of an edit.
pub(super) fn switches_accounts_in(dir: &Path, provider: &str) -> Option<bool> {
    let bytes = match fs::read(user_settings_file_in(dir)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Some(false),
        read => read.ok()?,
    };
    let settings: Map<String, Value> = serde_json::from_slice(&bytes).ok()?;
    let on = (settings.get(SWITCH_ACCOUNTS)).and_then(|providers| providers.get(provider));
    Some(on == Some(&Value::Bool(true)))
}

/// Turns it on for `provider`, or takes the Provider out again.
pub(super) fn switch_accounts_in(dir: &Path, provider: &str, on: bool) -> io::Result<()> {
    change(&user_settings_file_in(dir), |settings| {
        if read_through_schema(settings) {
            *settings = in_schema_order(std::mem::take(settings));
        }
        let mut providers = match settings.remove(SWITCH_ACCOUNTS) {
            Some(Value::Object(providers)) => providers,
            _ => Map::new(),
        };
        match on {
            true => providers.insert(provider.to_owned(), Value::Bool(true)),
            false => providers.remove(provider),
        };
        if !providers.is_empty() {
            settings.insert(SWITCH_ACCOUNTS.into(), Value::Object(providers));
        }
        Ok(true)
    })
}

/// A single user settings edit. An empty selector restores the catalog default.
/// The effort key is independent of the selector (which may be an alias).
#[derive(Default)]
pub struct ModelEdit<'a> {
    pub model: Option<&'a str>,
    pub effort: Option<(&'a str, &'a str)>,
}

impl ModelEdit<'_> {
    pub fn save(&self, file: &Path) -> io::Result<()> {
        change(file, |settings| {
            let mut changed = false;
            match self.model {
                Some("") => changed = settings.remove("model").is_some(),
                Some(id) => {
                    settings.insert("model".into(), id.into());
                    changed = true;
                }
                None => {}
            }
            if let Some((id, level)) = self.effort {
                let invalid =
                    || io::Error::new(io::ErrorKind::InvalidData, "Invalid model settings");
                if level == "auto" && !settings.contains_key("modelSettings") {
                    return Ok(changed);
                }
                let models = settings
                    .entry("modelSettings")
                    .or_insert_with(|| Value::Object(Map::new()))
                    .as_object_mut()
                    .ok_or_else(invalid)?;
                // A single-Provider profile can later become multi-Provider
                // and vice versa. Remove the old spelling's override only.
                let other = if id.starts_with("claude-") && !id.contains("::") {
                    Some(format!("anthropic::{id}"))
                } else {
                    id.strip_prefix("anthropic::")
                        .filter(|s| s.starts_with("claude-") && !s.contains("::"))
                        .map(str::to_owned)
                };
                if let Some(other) = other {
                    if let Some(row) = models.get_mut(&other).and_then(Value::as_object_mut) {
                        changed |= row.remove("effortLevel").is_some();
                        if row.is_empty() {
                            models.remove(&other);
                        }
                    }
                }
                if level == "auto" && !models.contains_key(id) {
                    return Ok(changed);
                }
                let row = models
                    .entry(id)
                    .or_insert_with(|| Value::Object(Map::new()))
                    .as_object_mut()
                    .ok_or_else(invalid)?;
                if level == "auto" {
                    changed |= row.remove("effortLevel").is_some();
                    if row.is_empty() {
                        models.remove(id);
                    }
                    if models.is_empty() {
                        settings.remove("modelSettings");
                    }
                } else {
                    row.insert("effortLevel".into(), level.into());
                    changed = true;
                }
            }
            Ok(changed)
        })
    }
}

#[cfg(test)]
fn set_model_in(file: &Path, model: &str) -> io::Result<()> {
    ModelEdit {
        model: Some(model),
        effort: None,
    }
    .save(file)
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

/// The keys of `permissions` in the comparator's order (measured for seven of them in
/// fixtures/extensions/plugin-marketplace-add-forms-print.json, add-permissions; the rest from its
/// settings schema, static reading).
const PERMISSION_ORDER: [&str; 14] = [
    "allow",
    "deny",
    "ask",
    "defaultMode",
    "disableBypassPermissionsMode",
    "blockReadsOutsideWorkingDirectories",
    "blockFileToolReadsOutsideWorkingDirectories",
    "blockWritesOutsideWorkingDirectories",
    "blockReadsExemptPaths",
    "workingDirectoriesAsGiven",
    "workingDirectoriesExclude",
    "disableAutoMode",
    "denyInsteadOfPrompting",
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
        Source::CliArg | Source::Session | Source::Command => None,
    }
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
pub fn enabled_plugins(
    workspace: &Path,
    data_dir: Option<&Path>,
) -> Vec<(Scope, Vec<(String, bool)>)> {
    [
        (Scope::User, data_dir.map(user_settings_file_in)),
        (Scope::Project, scope_file(Scope::Project, workspace)),
        (Scope::Local, scope_file(Scope::Local, workspace)),
    ]
    .into_iter()
    .map(|(scope, file)| {
        let entries = file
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

/// Why a settings file a `plugin` form changed does not load, as its warning says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unloadable {
    /// It is JSON but not an object.
    NotObject,
    /// Its `model`, its `enabledPlugins` or a value in that is not valid: the first one's path
    /// (such as `enabledPlugins.0`), and how many others are not.
    Invalid { first: String, others: usize },
}

/// Declares the marketplace `name` from `source` in the settings file `file`'s
/// `extraKnownMarketplaces`, keeping every other key in its place
/// (fixtures/extensions/enabled-plugins-and-disable-all-hooks-print.json, afterPrep). A declaration
/// from the same source stays as it is, with what else it holds. An `extraKnownMarketplaces` that is
/// not an object starts anew (evidence 658ce079-33e2-4c9d-bda6-35eca8539af4: c47, d13, d14). See
/// `change_plugins` for the file's other forms.
pub fn add_marketplace(file: &Path, name: &str, source: &Value) -> io::Result<Option<Unloadable>> {
    change_plugins(file, |settings| {
        let known = settings
            .entry("extraKnownMarketplaces")
            .or_insert_with(|| Value::Object(Map::new()));
        if !known.is_object() {
            *known = Value::Object(Map::new());
        }
        if let Value::Object(known) = known {
            let before = known.get(name).and_then(|entry| entry.get("source"));
            if before != Some(source) {
                known.insert(name.to_owned(), serde_json::json!({"source": source}));
            }
        }
    })
}

/// Sets `enabledPlugins.{key}` to true in the settings file `file`, keeping every other key in its
/// place, as the comparator's install does with an `enabledPlugins` of another type (evidence
/// 658ce079-33e2-4c9d-bda6-35eca8539af4: c44, c45, c46, d15, d16, d18): a string becomes an
/// object of its characters by index, an array stays as it is, and any other value is replaced.
/// See `change_plugins` for the file's other forms.
pub fn enable_plugin(file: &Path, key: &str) -> io::Result<Option<Unloadable>> {
    change_plugins(file, |settings| {
        let enabled = settings
            .entry("enabledPlugins")
            .or_insert_with(|| Value::Object(Map::new()));
        match enabled {
            Value::Object(enabled) => {
                enabled.insert(key.to_owned(), Value::Bool(true));
            }
            Value::Array(_) => {}
            other => {
                let mut object = Map::new();
                if let Value::String(text) = other {
                    for (index, c) in text.chars().enumerate() {
                        object.insert(index.to_string(), Value::String(c.to_string()));
                    }
                }
                object.insert(key.to_owned(), Value::Bool(true));
                *other = Value::Object(object);
            }
        }
    })
}

/// Checks that a `plugin` form can change the settings file `file`: an error of the kind
/// `InvalidData` when it is there and not JSON.
pub fn changeable(file: &Path) -> io::Result<()> {
    plugin_settings(file).map(drop)
}

/// The JSON of the settings file `file` as the comparator's `plugin` forms read it: a missing file
/// and one that holds only white space are an empty object, a byte order mark is left out, and a
/// file that begins with UTF-16LE's is UTF-16
/// (fixtures/extensions/plugin-marketplace-add-forms-print.json, add-empty, add-blank, add-bom and
/// project-utf16). Any other text that is not JSON is an error of the kind `InvalidData`.
fn plugin_settings(file: &Path) -> io::Result<Value> {
    let bytes = match fs::read(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        read => read?,
    };
    let invalid = |error| io::Error::new(io::ErrorKind::InvalidData, error);
    let utf8 = match bytes.strip_prefix(b"\xff\xfe") {
        Some(wide) => {
            let units = wide.chunks(2).map(|unit| match *unit {
                [low, high] => u16::from_le_bytes([low, high]),
                // Half a character: a lone surrogate, which is refused.
                _ => 0xd800,
            });
            let text: Result<String, _> = char::decode_utf16(units).collect();
            text.map_err(|error| invalid(error.to_string()))?
                .into_bytes()
        }
        None => bytes,
    };
    let text = utf8.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&utf8);
    if text.trim_ascii().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_slice(text).map_err(|error| invalid(error.to_string()))
}

/// The object `member` of the settings file `file`, empty when the file or the member is not there.
/// A file or a member that is no object is an error of the kind `InvalidData`.
pub fn member(file: &Path, member: &str) -> io::Result<Map<String, Value>> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    match plugin_settings(file)? {
        Value::Object(mut settings) => match settings.remove(member) {
            None => Ok(Map::new()),
            Some(Value::Object(entries)) => Ok(entries),
            Some(_) => Err(invalid()),
        },
        _ => Err(invalid()),
    }
}

/// Applies `edit` to the object `member` of the settings file `file`, an empty one when the file
/// has none, and writes the file as a `plugin` form changes it (`change_plugins`) when `edit`
/// returns true. A file that is not JSON is an error of the kind `InvalidData`, and nothing is
/// written.
pub fn change_member(
    file: &Path,
    member: &str,
    edit: impl FnOnce(&mut Map<String, Value>) -> bool,
) -> io::Result<()> {
    let settings = plugin_settings(file)?;
    let found = settings.get(member).and_then(Value::as_object);
    let mut entries = found.cloned().unwrap_or_default();
    if edit(&mut entries) {
        change_plugins(file, |settings| {
            settings.insert(member.to_owned(), Value::Object(entries));
        })?;
    }
    Ok(())
}

/// Applies `edit` to the settings file `file` as the comparator's `plugin` forms change it, and
/// says why the file does not load afterwards, if it does not. A missing file, or one that holds
/// JSON that is neither an object nor an array, is an empty object (d19). One that holds an array
/// is written back with its value and does not load (batch B: b11; c48, c50). One that is not
/// JSON is an error of the kind `InvalidData`. An object the comparator reads through its schema
/// first has its keys in the schema's order (`in_schema_order`); the keys `edit` adds come last.
/// The file is written with two-space indents and a final line feed ([`replace`]).
fn change_plugins(
    file: &Path,
    edit: impl FnOnce(&mut Map<String, Value>),
) -> io::Result<Option<Unloadable>> {
    let _edits = EDITS.lock().unwrap_or_else(PoisonError::into_inner);
    let (value, unloadable) = match plugin_settings(file)? {
        Value::Array(items) => (Value::Array(items), Some(Unloadable::NotObject)),
        found => {
            let mut settings = match found {
                Value::Object(settings) => settings,
                _ => Map::new(),
            };
            if read_through_schema(&settings) {
                settings = in_schema_order(settings);
            }
            edit(&mut settings);
            let unloadable = invalid_values(&settings);
            (Value::Object(settings), unloadable)
        }
    };
    let mut text = serde_json::to_string_pretty(&value)?;
    text.push('\n');
    replace(file, &text)?;
    Ok(unloadable)
}

/// One edit of a settings file at a time in this process, so that none loses that of another.
static EDITS: Mutex<()> = Mutex::new(());

/// Writes `text` as the settings file `file`; a missing directory is made. The new file takes the
/// old one's place whole, so that whoever reads it meanwhile, as each request that waits at a limit
/// does (ADR 0101), finds one of the two.
fn replace(file: &Path, text: &str) -> io::Result<()> {
    if let Some(directory) = file.parent() {
        fs::create_dir_all(directory)?;
    }
    // A file kept elsewhere behind a link stays there.
    let kept = fs::canonicalize(file).unwrap_or_else(|_| file.to_owned());
    profile::replace(&kept, |new| new.write_all(text.as_bytes()))
}

/// Whether the comparator reads `settings` through its schema, as far as Ryuzi checks them: an
/// `extraKnownMarketplaces` that is an object, and a `model` and an `enabledPlugins` that load
/// (`invalid_values`), where they are there. The comparator rewrites
/// a file it reads so from what it read, and any other as it is (evidence
/// 23f61f70-2f68-4074-b55f-cbc682e4957f: f01, e38; evidence 1f29efce-6959-4b90-8109-ce8517823f23:
/// g15, g17, g18, g22).
fn read_through_schema(settings: &Map<String, Value>) -> bool {
    settings
        .get("extraKnownMarketplaces")
        .is_none_or(Value::is_object)
        && invalid_values(settings).is_none()
}

/// `settings` with the keys the comparator's settings schema knows first, in its order, then the
/// others in their own order (a static reading of the schema; measured in evidence
/// 1f29efce-6959-4b90-8109-ce8517823f23: g15, g17, g22). Below the top level, the keys of
/// `permissions`, of each declared marketplace and of its source are ordered so too
/// (fixtures/extensions/plugin-settings-key-order-print.json, plugin-marketplace-add-forms-print.json;
/// fixtures/settings/settings-nested-key-order-120x40.json). The comparator drops a key of a
/// marketplace that its schema does not know; here it stays, after the known ones.
fn in_schema_order(settings: Map<String, Value>) -> Map<String, Value> {
    let place = |key: &str| {
        SCHEMA_ORDER
            .split_whitespace()
            .position(|known| known == key)
            .unwrap_or(usize::MAX)
    };
    let mut entries: Vec<(String, Value)> = settings.into_iter().collect();
    entries.sort_by_cached_key(|(key, _)| place(key));
    let mut settings: Map<String, Value> = entries.into_iter().collect();
    if let Some(Value::Object(permissions)) = settings.get_mut("permissions") {
        ordered(permissions, &PERMISSION_ORDER);
    }
    if let Some(Value::Object(marketplaces)) = settings.get_mut("extraKnownMarketplaces") {
        for marketplace in marketplaces.values_mut().filter_map(Value::as_object_mut) {
            ordered(marketplace, &["source", "installLocation", "autoUpdate"]);
            if let Some(Value::Object(source)) = marketplace.get_mut("source") {
                ordered(source, &SOURCE_ORDER);
            }
        }
    }
    settings
}

/// The keys of a marketplace's source in the comparator's order (measured for the first five in
/// fixtures/extensions/plugin-marketplace-add-forms-print.json, add-marketplaces; the rest is a
/// static reading of the schema).
const SOURCE_ORDER: [&str; 7] = [
    "source",
    "repo",
    "url",
    "ref",
    "path",
    "sparsePaths",
    "skipLfs",
];

/// The top-level keys of the comparator's settings schema, in its order. Its keys behind a feature
/// or an environment variable are left out, so they come after these, as other keys do.
const SCHEMA_ORDER: &str = "$schema apiKeyHelper proxyAuthHelper awsCredentialExport \
    awsAuthRefresh gcpAuthRefresh processWrapper policyHelper policyHelpers fileSuggestion \
    respectGitignore breakReminder quietHours cleanupPeriodDays desktopSessionCleanupPeriodDays \
    syncClaudeAiSkills syncClaudeAiPlugins skillListingMaxDescChars skillListingBudgetFraction \
    wslInheritsWindowsSettings env attribution attributionProject attributionProjectPolicy \
    includeCoAuthoredBy includeGitInstructions permissions additionalDirectoryConfigRoots model \
    fallbackModel availableModels enforceAvailableModels availableModelsMatch deniedModels \
    modelOverrides modelPicker modelPricing modelCatalogUrl modelCatalogPublicKey \
    enableAllProjectMcpServers enabledMcpjsonServers disabledMcpjsonServers \
    disableClaudeAiConnectors skillOverrides disableBundledSkills disableDirectMcpSkills \
    managedMcpServers allowedMcpServers deniedMcpServers hooks worktree disableAllHooks \
    disableReplyCheck disableAgentView disableRemoteControl disableWorkflows disableArtifact \
    enableArtifact enableWorkflows workflowSizeGuideline workflowKeywordTriggerEnabled \
    disableSkillShellExecution disableWindowsBashCommandSplit defaultShell bashEditDiffEnabled \
    bashOutputMaxChars taskOutputMaxChars respondToBashCommands allowManagedHooksOnly \
    allowedHttpHookUrls httpHookAllowedEnvVars allowManagedPermissionRulesOnly \
    allowManagedMcpServersOnly disableLocalMcpServers desktopMcpServersListScope \
    allowAllClaudeAiMcps allowClaudeInChromeWithManagedMcp strictPluginOnlyCustomization \
    statusLine prUrlTemplate footerLinksRegexes subagentStatusLine enabledPlugins prependPlugins \
    appendPlugins extraKnownMarketplaces additionalMarketplaces strictKnownMarketplaces \
    allowedMarketplaces blockedMarketplaces disableCommandPluginSources disableSideloadFlags \
    pluginSuggestionMarketplaces forceLoginMethod forceLoginGatewayUrl gatewayInternalNetworks \
    parentSettingsBehavior managedSourcesBehavior forceLoginOrgUUID \
    allowNestedModelAccessUnderForceLogin allowedProviders allowedAdminConsoleOrgUUIDs \
    forceRemoteSettingsRefresh otelHeadersHelper outputStyle viewMode language \
    skipWebFetchPreflight sandbox feedbackSurveyRate feedbackDrafts spinnerTipsEnabled \
    clawdFileProgressEnabled spinnerVerbs spinnerTipsOverride syntaxHighlightingDisabled \
    maxProseWidth spellcheck terminalTitleFromRename promptCacheTtl subagentPromptCacheTtl \
    alwaysThinkingEnabled effortLevel maxEffortLevel modelSettings ultracode autoCompactWindow \
    advisorModel fastMode fastModePerSessionOptIn promptSuggestionEnabled emojiCompletionEnabled \
    awaySummaryEnabled responseComparisonEnabled showClearContextOnPlanAccept \
    askUserQuestionTimeout dialogExpiry agent modelProposedGoals companyAnnouncements \
    pluginConfigs remote autoUpdatesChannel minimumVersion requiredMinimumVersion \
    requiredMaximumVersion downloadsMirrorUrl plansDirectory tui voice channelsEnabled \
    allowedChannelPlugins prefersReducedMotion timeFormat timeZone doneMeansMerged \
    totalTokensReminder totalTokensReminderBudget totalTokensReminderAfterUserTurn \
    autoMemoryEnabled autoMemoryDirectory autoDreamEnabled showThinkingSummaries \
    skipDangerousModePermissionPrompt skipWorkflowUsageWarning disableAutoMode remoteTools \
    sshConfigs sshHostCommands claudeMd claudeMdExcludes pluginTrustMessage theme editorMode \
    keybindingFlavor vimInsertModeRemaps verbose preferredNotifChannel autoCompactEnabled \
    precomputeCompactionEnabled precomputeArmTokens autoCompactRaisedForLoad \
    autoCompactOfferAnswer idleCompaction switchModelsOnFlag autoContinueAtUsageLimit \
    autoScrollEnabled wheelScrollAccelerationEnabled fileCheckpointingEnabled showTurnDuration \
    showMessageTimestamps terminalProgressBarEnabled todoFeatureEnabled teammateMode \
    remoteControlAtStartup remoteControl isolatePeerMachines daemonColdStart crossSessionInbound \
    remoteMessageReceipts autoUploadSessions inputNeededNotifEnabled agentPushNotifEnabled";

/// Why `settings` does not load, for the values Ryuzi checks: a `model` that is not a string
/// (fixtures/extensions/plugin-settings-key-order-print.json), and an `enabledPlugins` that is an
/// array or holds values that are neither true or false nor a list (c44, c45, d12, d17, d18).
fn invalid_values(settings: &Map<String, Value>) -> Option<Unloadable> {
    let model = settings
        .get("model")
        .filter(|model| !model.is_string())
        .map(|_| "model".to_owned());
    let plugins: Vec<String> = match settings.get("enabledPlugins") {
        None => Vec::new(),
        Some(Value::Object(enabled)) => enabled
            .iter()
            .filter(|(_, on)| !matches!(on, Value::Bool(_) | Value::Array(_)))
            .map(|(key, _)| format!("enabledPlugins.{key}"))
            .collect(),
        Some(_) => vec!["enabledPlugins".to_owned()],
    };
    let invalid: Vec<String> = model.into_iter().chain(plugins).collect();
    let first = invalid.first()?.clone();
    Some(Unloadable::Invalid {
        first,
        others: invalid.len() - 1,
    })
}

/// Applies `edit` to the JSON object in the settings file `file`, or to an empty one when there
/// is no file, and writes the result when `edit` returns true. A file that is not a JSON object,
/// or that `edit` refuses, is left as it is, and the error is of the kind `InvalidData`. See
/// [`replace`] for how it is written.
pub fn change(
    file: &Path,
    edit: impl FnOnce(&mut Map<String, Value>) -> io::Result<bool>,
) -> io::Result<()> {
    let _edits = EDITS.lock().unwrap_or_else(PoisonError::into_inner);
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
    replace(file, &text)
}

fn set_tui(settings: &mut Map<String, Value>, renderer: Renderer) {
    let value = match renderer {
        Renderer::Classic => "default",
        Renderer::Fullscreen => "fullscreen",
    };
    settings.insert("tui".into(), value.into());
}

/// The shell currently supports only the bypass disable in an explicit
/// settings argument. Leave other settings invocations unsupported.
pub fn explicit_bypass_disable(input: &str) -> bool {
    let file;
    let text = if input.trim_start().starts_with('{') {
        input
    } else {
        let Ok(contents) = fs::read_to_string(input) else {
            return false;
        };
        file = contents;
        &file
    };
    // Value collapses duplicate keys. The only accepted strings contain no
    // colons, so exactly two member separators must be present in the input.
    text.matches(':').count() == 2
        && serde_json::from_str::<Value>(text).is_ok_and(|value| {
            value == serde_json::json!({"permissions":{"disableBypassPermissionsMode":"disable"}})
        })
}

const BYPASS_CONSENT: &str = "skipDangerousModePermissionPrompt";

pub fn bypass_consent(file: &Path) -> bool {
    fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .is_some_and(|settings| settings[BYPASS_CONSENT] == true)
}

pub fn record_bypass_consent(file: &Path) -> io::Result<()> {
    change(file, |settings| {
        let previous = settings.insert(BYPASS_CONSENT.into(), true.into());
        Ok(previous != Some(true.into()))
    })
}

/// The user settings file, `settings.json` in the global data directory.
pub fn user_settings_file() -> Option<PathBuf> {
    profile::data_dir().as_deref().map(user_settings_file_in)
}

/// The user's `modelPricing` table, from the user settings file only (ADRs 0001, 0020, 0034):
/// null when the file or the table is missing or unreadable.
pub fn model_pricing() -> Value {
    user_settings_file()
        .and_then(|file| fs::read(file).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|mut user| user.get_mut("modelPricing").map(Value::take))
        .unwrap_or_default()
}

/// Hour-long prompt caching for the main conversation and for other requests,
/// each resolved independently in Model selection order.
pub(super) fn prompt_cache_hours(workspace: &Path) -> (Option<bool>, Option<bool>) {
    let files = [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ];
    let values: Vec<Value> = files
        .into_iter()
        .flatten()
        .filter_map(|file| serde_json::from_slice(&fs::read(file).ok()?).ok())
        .collect();
    let hour = |key: &str| {
        values
            .iter()
            .find_map(|settings| match settings[key].as_str()? {
                "1h" => Some(true),
                "5m" => Some(false),
                _ => None,
            })
    };
    (hour("promptCacheTtl"), hour("subagentPromptCacheTtl"))
}

/// Automatic compaction uses the same settings precedence as Model selection.
pub fn auto_compact(workspace: Option<&Path>) -> crate::application::chat::AutoCompact {
    let files = [
        workspace.map(|root| root.join(LOCAL_FILE)),
        workspace.map(|root| root.join(PROJECT_FILE)),
        user_settings_file(),
    ];
    let values: Vec<Value> = files
        .into_iter()
        .flatten()
        .filter_map(|file| serde_json::from_slice(&fs::read(file).ok()?).ok())
        .collect();
    let enabled = values
        .iter()
        .find_map(|value| value["autoCompactEnabled"].as_bool());
    let truthy = |key| {
        std::env::var(key).ok().is_some_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
    };
    let tokens = |key| {
        std::env::var(key)
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value > 0)
    };
    let never = truthy("DISABLE_COMPACT");
    crate::application::chat::AutoCompact {
        disabled: enabled == Some(false) || truthy("DISABLE_AUTO_COMPACT") || never,
        never,
        window: tokens("RYUZI_AUTO_COMPACT_WINDOW"),
        setting_window: values
            .iter()
            .find_map(|value| value["autoCompactWindow"].as_u64()),
        max_context: tokens("RYUZI_MAX_CONTEXT_TOKENS"),
        percent: std::env::var("RYUZI_AUTOCOMPACT_PCT_OVERRIDE")
            .ok()
            .and_then(|value| value.parse::<f64>().ok())
            .filter(|value| *value > 0.0 && *value <= 100.0),
    }
}

/// The spinner's settings `spinnerVerbs` and `spinnerTipsEnabled`, each from the first of the
/// `--settings` source, the project settings file of `workspace` and the user settings file that
/// sets it (ADR 0004, ADR 0005). A missing, unreadable or invalid file sets nothing.
pub fn spinner_settings(workspace: Option<&Path>) -> Map<String, Value> {
    let mut sources = vec![flag_settings().cloned()];
    sources.extend(
        [
            workspace.map(|root| root.join(PROJECT_FILE)),
            user_settings_file(),
        ]
        .iter()
        .map(|file| read_settings(file.as_deref())),
    );
    spinner_settings_in(&sources)
}

fn spinner_settings_in(sources: &[Option<Value>]) -> Map<String, Value> {
    let mut found = Map::new();
    for settings in sources.iter().flatten() {
        for key in ["spinnerVerbs", "spinnerTipsEnabled"] {
            if let Some(value) = settings.get(key) {
                found.entry(key).or_insert_with(|| value.clone());
            }
        }
    }
    found
}

fn read_settings(file: Option<&Path>) -> Option<Value> {
    serde_json::from_slice::<Value>(&fs::read(file?).ok()?)
        .ok()
        .filter(Value::is_object)
}

/// The `crossSessionInbound` setting in force for `workspace` (chunk-cktbc012.js `aKs`): the
/// `--settings` source, else the user settings file, tightened by the Workspace's local and
/// project settings files. Managed settings have no source yet.
pub fn cross_session_inbound(workspace: &Path) -> Setting {
    let user = read_settings(user_settings_file().as_deref());
    let local = read_settings(Some(&workspace.join(LOCAL_FILE)));
    let project = read_settings(Some(&workspace.join(PROJECT_FILE)));
    let member = |settings: Option<&Value>| settings?.get("crossSessionInbound").cloned();
    Setting::read(
        &[member(flag_settings()), member(user.as_ref())],
        &[member(local.as_ref()), member(project.as_ref())],
    )
}

/// Footer links are trusted settings. Never merge in the workspace or local files.
/// As with spinner tips, managed settings have no source yet.
pub fn footer_links() -> Vec<Value> {
    let user = read_settings(user_settings_file().as_deref());
    [flag_settings(), user.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(|source| source["footerLinksRegexes"].as_array())
        .flatten()
        .cloned()
        .collect()
}

/// The settings of the `--settings` option, for the keys the shell reads from it.
static FLAG_SETTINGS: std::sync::OnceLock<Value> = std::sync::OnceLock::new();

/// Keeps the settings the shell was launched with in `--settings`, a file or an inline JSON
/// object, as the `--settings` source of the spinner's and spellcheck settings. The first call
/// wins.
pub fn set_flag_settings(input: &str) {
    if let Some(value) = flag_settings_value(input) {
        let _ = FLAG_SETTINGS.set(value);
    }
}

fn flag_settings() -> Option<&'static Value> {
    FLAG_SETTINGS.get()
}

fn flag_settings_value(input: &str) -> Option<Value> {
    let text = match input.trim_start().starts_with('{') {
        true => input.to_owned(),
        false => fs::read_to_string(input).ok()?,
    };
    serde_json::from_str::<Value>(&text)
        .ok()
        .filter(Value::is_object)
}

/// Whether `input`, the value of `--settings`, a file or an inline JSON object, sets only the
/// spinner, footer, `spellcheck`, `crossSessionInbound` and `teammateMode` settings, which the
/// shell reads from it.
pub fn shell_only_settings(input: &str) -> bool {
    flag_settings_value(input).is_some_and(|value| {
        value.as_object().is_some_and(|members| {
            !members.is_empty()
                && members.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "spinnerVerbs"
                            | "spinnerTipsEnabled"
                            | "spinnerTipsOverride"
                            | "footerLinksRegexes"
                            | "spellcheck"
                            | "crossSessionInbound"
                            | "teammateMode"
                    )
                })
        })
    })
}

/// Where a `spinnerTipsOverride` comes from. Managed settings, `--settings` and the user
/// settings file are trusted: their tips may be objects, name a `tipsFile`, set the label and
/// exclude the default tips. A project gives plain string tips only (chunk-mqqrx2q5.js).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipSource {
    Managed,
    Flag,
    User,
    Project,
}

impl TipSource {
    fn trusted(self) -> bool {
        self != TipSource::Project
    }
}

/// A custom spinner tip of `spinnerTipsOverride`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomTip {
    /// `custom-tip-<n>` for a string tip, `org-tip:<id>` for an object, `org-tip:file:<n>` for
    /// a string of the tips file.
    pub id: String,
    pub text: String,
    pub label: String,
    pub cooldown: u64,
    pub priority: i64,
}

/// The custom spinner tips of every source, trusted ones first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpinnerTips {
    pub tips: Vec<CustomTip>,
    /// How many of `tips` come from trusted sources.
    pub trusted: usize,
    /// A trusted source sets `excludeDefault` true and some trusted source names tips or a tips
    /// file: only the custom tips are picked, and the tip row shows the picked tip only.
    pub exclusive: bool,
}

const TIP_LABEL: &str = "Tip";
const TIP_LABEL_MAX: usize = 40;
const TIP_TEXT_MAX: usize = 500;
const TIPS_MAX: usize = 200;
const TIPS_FILE_MAX: u64 = 262_144;

/// The custom spinner tips of the settings: managed settings (none are read yet: f09-settings-
/// and-policy builds that source), `--settings`, the user settings file and the project
/// settings file of `workspace`.
pub fn spinner_tips(workspace: Option<&Path>) -> SpinnerTips {
    let sources = [
        (TipSource::Managed, None),
        (TipSource::Flag, flag_settings().cloned()),
        (
            TipSource::User,
            read_settings(user_settings_file().as_deref()),
        ),
        (
            TipSource::Project,
            read_settings(workspace.map(|root| root.join(PROJECT_FILE)).as_deref()),
        ),
    ];
    spinner_tips_in(&sources, profile::home_dir().as_deref())
}

/// The custom tips of `sources`, each the whole settings of one source, in the order managed,
/// `--settings`, user, project; `~/` in a `tipsFile` is under `home`. The label, `tipsFile` and
/// `excludeDefault` come from the first trusted source that sets them; the tips file's tips
/// follow the inline tips of the source that names it (chunk-mqqrx2q5.js, `ie`, `EEt`).
pub fn spinner_tips_in(sources: &[(TipSource, Option<Value>)], home: Option<&Path>) -> SpinnerTips {
    let overrides: Vec<(TipSource, &Value)> = sources
        .iter()
        .filter_map(|(source, settings)| {
            let tips = settings.as_ref()?.get("spinnerTipsOverride")?;
            tips.is_object().then_some((*source, tips))
        })
        .collect();
    let trusted = || overrides.iter().filter(|(source, _)| source.trusted());
    let first = |key: &str| trusted().find_map(|(_, tips)| tips.get(key));
    let label = first("label").map_or_else(|| TIP_LABEL.to_owned(), tip_label);
    let named = trusted().find(|(_, tips)| tips.get("tipsFile").is_some_and(truthy));
    let file_tips = named
        .and_then(|(_, tips)| tips["tipsFile"].as_str())
        .and_then(|path| tips_file_path(path, home))
        .map(|path| read_tips_file(&path))
        .unwrap_or_default();
    let mut found = SpinnerTips {
        exclusive: first("excludeDefault") == Some(&Value::Bool(true))
            && trusted().any(|(_, tips)| {
                tips.get("tipsFile").is_some_and(truthy)
                    || tips["tips"].as_array().is_some_and(|tips| !tips.is_empty())
            }),
        ..SpinnerTips::default()
    };
    let mut counter = 0;
    for (source, tips) in trusted() {
        for tip in tips["tips"].as_array().into_iter().flatten() {
            let fallback = format!("custom-tip-{counter}");
            counter += 1;
            custom_tip(tip, fallback, &label, &mut found.tips);
        }
        if named.is_some_and(|(named, _)| named == source) {
            for (index, tip) in file_tips.iter().enumerate() {
                custom_tip(
                    tip,
                    format!("org-tip:file:{index}"),
                    &label,
                    &mut found.tips,
                );
            }
        }
    }
    found.trusted = found.tips.len();
    for (source, tips) in &overrides {
        if source.trusted() {
            continue;
        }
        for tip in tips["tips"].as_array().into_iter().flatten() {
            let id = format!("custom-tip-{counter}");
            counter += 1;
            if let Some(text) = tip.as_str() {
                add_tip(&mut found.tips, id, text, (0, 0), TIP_LABEL);
            }
        }
    }
    found
}

/// Adds a tip unless its text is empty once sanitized or too long, its id is taken or the list
/// is full; `rank` is its cool-down and priority.
fn add_tip(tips: &mut Vec<CustomTip>, id: String, text: &str, rank: (u64, i64), label: &str) {
    let text = sanitized(text);
    if tips.len() >= TIPS_MAX
        || text.is_empty()
        || text.chars().count() > TIP_TEXT_MAX
        || tips.iter().any(|tip| tip.id == id)
    {
        return;
    }
    tips.push(CustomTip {
        id,
        text,
        label: label.to_owned(),
        cooldown: rank.0,
        priority: rank.1,
    });
}

fn truthy(value: &Value) -> bool {
    !matches!(value, Value::Null | Value::Bool(false))
        && value.as_str() != Some("")
        && value.as_f64() != Some(0.0)
}

/// One entry of a tip list: a string, or an object with `id`, `text`, `cooldownSessions` and
/// `priority` (chunk-mqqrx2q5.js, `y`).
fn custom_tip(tip: &Value, fallback: String, label: &str, tips: &mut Vec<CustomTip>) {
    if let Some(text) = tip.as_str() {
        return add_tip(tips, fallback, text, (0, 0), label);
    }
    let (Some(text), Some(id)) = (tip["text"].as_str(), tip["id"].as_str()) else {
        return;
    };
    if !(1..=64).contains(&id.len())
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return;
    }
    let cooldown = tip["cooldownSessions"]
        .as_f64()
        .filter(|n| *n >= 0.0 && n.fract() == 0.0)
        .map_or(0, |n| n.min(1000.0) as u64);
    let priority = tip["priority"]
        .as_f64()
        .map_or(0, |n| n.trunc().clamp(-10.0, 10.0) as i64);
    add_tip(
        tips,
        format!("org-tip:{id}"),
        text,
        (cooldown, priority),
        label,
    );
}

/// A tip's text on one line: line breaks and tabs as one space, control and format characters
/// removed, runs of spaces as one, trimmed.
fn sanitized(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let c = match c {
            '\t' | '\n' | '\r' | '\u{2028}' | '\u{2029}' => ' ',
            c if c.is_control()
                || matches!(c, '\u{ad}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{feff}' | '\u{fe00}'..='\u{fe0f}') =>
            {
                continue
            }
            c => c,
        };
        if c == ' ' && out.ends_with(' ') {
            continue;
        }
        out.push(c);
    }
    out.trim().to_owned()
}

/// The label of the tip row: the setting sanitized and cut to 40 characters, or `Tip`.
fn tip_label(value: &Value) -> String {
    let label: String = value
        .as_str()
        .map(sanitized)
        .unwrap_or_default()
        .chars()
        .take(TIP_LABEL_MAX)
        .collect();
    match label.is_empty() {
        true => TIP_LABEL.to_owned(),
        false => label,
    }
}

/// A `tipsFile` path: absolute, `~` or under `~/`, and not a network path.
fn tips_file_path(path: &str, home: Option<&Path>) -> Option<PathBuf> {
    if path.starts_with(r"\\") || path.starts_with("//") {
        return None;
    }
    let path = match path {
        "~" => home?.to_owned(),
        _ => match path.strip_prefix("~/") {
            Some(rest) => home?.join(rest),
            None => PathBuf::from(path),
        },
    };
    let name = path.to_string_lossy();
    (path.is_absolute() && !name.starts_with(r"\\") && !name.starts_with("//")).then_some(path)
}

/// The tips of a tips file, a JSON array of tips or an object whose `tips` is one; read once per
/// process for each path. A file that is missing, not a regular file, larger than 256 KiB or of
/// another shape gives none.
fn read_tips_file(path: &Path) -> Vec<Value> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    static READ: OnceLock<Mutex<HashMap<PathBuf, Vec<Value>>>> = OnceLock::new();
    let mut read = READ
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    read.entry(path.to_owned())
        .or_insert_with(|| {
            let file = || -> Option<Vec<Value>> {
                let metadata = fs::metadata(path).ok()?;
                if !metadata.is_file() || metadata.len() > TIPS_FILE_MAX {
                    return None;
                }
                let data: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
                let tips = match &data {
                    Value::Array(_) => &data,
                    Value::Object(members) => members.get("tips")?,
                    _ => return None,
                };
                let tips = tips.as_array()?;
                tips.iter()
                    .all(|tip| tip.is_string() || tip.is_object())
                    .then(|| tips.clone())
            };
            file().unwrap_or_default()
        })
        .clone()
}

/// `maxProseWidth`, the cells a reply's prose wraps in at most, with the settings precedence of
/// Model selection: the first file that sets it to an integer of at least 40. Any other value is
/// ignored, as the comparator parses it with `.int().min(40).optional().catch(void 0)`
/// (chunk-w5hzhzjk.js; fixtures/terminal/reply-max-prose-width-120x40.json, 39 and 60.5).
pub fn max_prose_width(workspace: &Path) -> Option<usize> {
    [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ]
    .into_iter()
    .flatten()
    .filter_map(|file| serde_json::from_slice::<Value>(&fs::read(file).ok()?).ok())
    .find_map(|settings| prose_width(&settings["maxProseWidth"]))
}

/// Whether a background Session of `workspace` keeps its file tools off the shared checkout until
/// it works in a worktree (F12 R54): `worktree.bgIsolation` of the `--settings` source, else of
/// the local, project and user files, the first that says `"worktree"` or `"none"`. Unset is
/// `"worktree"`. Managed settings have no source yet.
pub fn bg_isolation(workspace: &Path) -> bool {
    let files = [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ];
    let files = files.into_iter().map(|file| read_settings(file.as_deref()));
    let said = |settings: &Value| match settings["worktree"]["bgIsolation"].as_str()? {
        "worktree" => Some(true),
        "none" => Some(false),
        _ => None,
    };
    flag_settings()
        .and_then(said)
        .or_else(|| files.flatten().find_map(|settings| said(&settings)))
        .unwrap_or(true)
}

/// Whether a command's result shows what it changed in the files of its repository, as
/// `bashEditDiffEnabled` says; none leaves it to the permission mode. The first of the
/// `--settings` source and the local, project and user files that sets it switches it off, but
/// only the `--settings` source and the user's own file switch it on: a repository does not
/// (fixtures/extensions/bash-file-diff-print.json, local-setting and local-false). Managed
/// settings have no source yet.
pub fn command_diffs(workspace: &Path) -> Option<bool> {
    let said = |settings: &Value| settings["bashEditDiffEnabled"].as_bool();
    let file = |file: Option<PathBuf>| said(&read_settings(file.as_deref())?);
    let flag = flag_settings().and_then(said);
    let user = file(user_settings_file());
    let shared = || {
        file(Some(workspace.join(LOCAL_FILE))).or_else(|| file(Some(workspace.join(PROJECT_FILE))))
    };
    match flag.or_else(shared).or(user)? {
        false => Some(false),
        true => (flag == Some(true) || user == Some(true)).then_some(true),
    }
}

/// The `worktree` settings `symlinkDirectories`, `sparsePaths` and `baseRef`, each from the
/// first of the local, project and user settings files that sets it as the comparator's schema
/// allows: a list of strings, or `fresh` or `head` (chunk-w5hzhzjk.js, `worktree`;
/// fixtures/background/worktree-settings-print.json).
pub fn worktree_settings(workspace: &Path) -> crate::domain::worktree::Settings {
    let files = [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ];
    let values: Vec<Value> = files
        .into_iter()
        .filter_map(|file| read_settings(file.as_deref()))
        .collect();
    let strings = |key: &str| {
        values
            .iter()
            .find_map(|settings| {
                let list = settings["worktree"][key].as_array()?;
                list.iter()
                    .map(|item| item.as_str().map(str::to_owned))
                    .collect::<Option<Vec<String>>>()
            })
            .unwrap_or_default()
    };
    let base_ref =
        values
            .iter()
            .find_map(|settings| match settings["worktree"]["baseRef"].as_str()? {
                value @ ("fresh" | "head") => Some(value.to_owned()),
                _ => None,
            });
    crate::domain::worktree::Settings {
        symlink_directories: strings("symlinkDirectories"),
        sparse_paths: strings("sparsePaths"),
        base_ref_head: base_ref.as_deref() == Some("head"),
    }
}

/// How old what Ryuzi keeps may get, for a cleanup that asks nobody: `cleanupPeriodDays` of the
/// `--settings` source, else of the local, project and user files, the first that has it, and 30
/// days when none does. While a file cannot be read, or one of them has another value than a whole
/// number of days from 1, nothing is old and there is none: the reference then leaves everything
/// (chunk-zfd91rnv.js `atn`, by static reading; fixtures/background/worktree-cleanup-print.json,
/// period-10 and period-0).
pub fn cleanup_period(workspace: &Path) -> Option<Duration> {
    const DAY: u64 = 24 * 60 * 60;
    let mut sources: Vec<Value> = flag_settings().cloned().into_iter().collect();
    let files = [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ];
    for file in files.into_iter().flatten() {
        match fs::read(file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return None,
            Ok(bytes) => {
                let settings = serde_json::from_slice::<Value>(&bytes).ok();
                sources.push(settings.filter(Value::is_object)?);
            }
        }
    }
    let mut days = None;
    for said in sources.iter().map(|source| source.get("cleanupPeriodDays")) {
        let said = match said {
            None => continue,
            Some(said) => said.as_u64().filter(|said| *said >= 1)?,
        };
        days = days.or(Some(said));
    }
    Some(Duration::from_secs(days.unwrap_or(30).checked_mul(DAY)?))
}

/// The `teammateMode` setting in force for `workspace`: from the first of the `--settings`
/// source and the local, project and user settings files that sets one of its values. A source
/// with any other value is passed over (fixtures/background/teammate-mode-120x40.json,
/// t-bogus).
pub fn teammate_mode(workspace: &Path) -> Option<teammate::Mode> {
    let files = [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ];
    let files = files
        .into_iter()
        .filter_map(|file| read_settings(file.as_deref()));
    (flag_settings().cloned().into_iter().chain(files))
        .find_map(|settings| teammate::Mode::parse(settings["teammateMode"].as_str()?))
}

/// The workflow settings in force for `workspace`, each from the first of the local, project and
/// user settings files that sets it as its type: `disableWorkflows`, `enableWorkflows`,
/// `workflowSizeGuideline`, `workflowKeywordTriggerEnabled` and `ultracode`
/// (fixtures/background/workflow-switches-print.json). Managed settings have no source yet.
pub fn workflow_settings(workspace: &Path) -> crate::domain::orchestration::Settings {
    use crate::domain::orchestration::{Settings, Size};

    let files = [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ];
    let values: Vec<Value> = files
        .into_iter()
        .filter_map(|file| read_settings(file.as_deref()))
        .collect();
    let flag = |key: &str| values.iter().find_map(|settings| settings[key].as_bool());
    Settings {
        disable_workflows: flag("disableWorkflows"),
        enable_workflows: flag("enableWorkflows"),
        size_guideline: values
            .iter()
            .find_map(|settings| Size::parse(settings["workflowSizeGuideline"].as_str()?)),
        keyword_trigger: flag("workflowKeywordTriggerEnabled"),
        ultracode: flag("ultracode"),
    }
}

/// Whether `disableAgentView` turns the agent view off for `workspace`, as the first of `flag`,
/// the value of `--settings`, and the local, project and user settings files that sets it to a
/// boolean says, whether or not the Workspace is trusted
/// (fixtures/background/bg-disabled-piped.json). Managed settings have no source yet.
pub fn agent_view_disabled(workspace: &Path, flag: Option<&str>) -> bool {
    let files = [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ];
    let files = files
        .into_iter()
        .filter_map(|file| read_settings(file.as_deref()));
    (flag.and_then(flag_settings_value).into_iter().chain(files))
        .find_map(|settings| settings["disableAgentView"].as_bool())
        .unwrap_or(false)
}

/// The `daemonColdStart` setting, from the first of the local, project and user settings files
/// that sets it to a string (chunk-5kmbjrwz.js `Psi`).
pub fn daemon_cold_start(workspace: &Path) -> Option<String> {
    [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ]
    .into_iter()
    .filter_map(|file| read_settings(file.as_deref()))
    .find_map(|settings| settings["daemonColdStart"].as_str().map(str::to_owned))
}

/// A `maxProseWidth` value as cells: an integer of at least 40, however it is written.
fn prose_width(value: &Value) -> Option<usize> {
    let number = value.as_f64()?;
    (number.fract() == 0.0 && number >= 40.0 && number <= usize::MAX as f64)
        .then_some(number as usize)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusLine {
    pub command: String,
    pub padding: usize,
    pub refresh: Option<std::time::Duration>,
    pub hide_vim: bool,
}

impl StatusLine {
    fn read(value: &Value) -> Option<Self> {
        if value["type"] != "command" {
            return None;
        }
        Some(Self {
            command: value["command"].as_str()?.to_owned(),
            padding: value["padding"].as_f64().unwrap_or_default() as usize,
            refresh: value["refreshInterval"]
                .as_f64()
                .filter(|seconds| *seconds >= 1.)
                .and_then(|seconds| std::time::Duration::try_from_secs_f64(seconds).ok()),
            hide_vim: value["hideVimModeIndicator"] == true,
        })
    }
}

/// The terminal settings, with the precedence of Model selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalSettings {
    pub status_line: Option<StatusLine>,
    /// `subagentStatusLine.command` when its `type` is `command`; like `status_line`, none while
    /// all hooks are off and in safe mode.
    pub subagent_status_line: Option<String>,
    /// `terminalTitleFromRename`: whether `/rename` sets the terminal title; true unless false.
    pub title_from_rename: bool,
    /// `terminalProgressBarEnabled`: whether progress sequences are written; true unless false.
    pub progress_bar: bool,
    /// `respondToBashCommands`: whether a command run in the composer's shell mode is sent to the
    /// Model at once; true unless false.
    pub respond_to_bash: bool,
    /// `wheelScrollAccelerationEnabled`: whether the mouse wheel ramps during fast scrolls; true
    /// unless false.
    pub wheel_acceleration: bool,
}

pub fn terminal_settings(workspace: &Path) -> TerminalSettings {
    let values: Vec<Value> = [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ]
    .into_iter()
    .flatten()
    .filter_map(|file| serde_json::from_slice(&fs::read(file).ok()?).ok())
    .collect();
    let flag = |key: &str| {
        values
            .iter()
            .find_map(|value| value[key].as_bool())
            .unwrap_or(true)
    };
    let hooks_off = values.iter().find_map(|v| v["disableAllHooks"].as_bool()) == Some(true);
    let lines_off = hooks_off || safe_mode::on();
    TerminalSettings {
        status_line: if lines_off {
            None
        } else {
            values
                .iter()
                .find_map(|v| StatusLine::read(&v["statusLine"]))
        },
        subagent_status_line: values
            .iter()
            .filter(|_| !lines_off)
            .map(|v| &v["subagentStatusLine"])
            .find(|line| line["type"] == "command")
            .and_then(|line| Some(line["command"].as_str()?.to_owned())),
        title_from_rename: flag("terminalTitleFromRename"),
        progress_bar: flag("terminalProgressBarEnabled"),
        respond_to_bash: flag("respondToBashCommands"),
        wheel_acceleration: flag("wheelScrollAccelerationEnabled"),
    }
}

/// The `spellcheck` block that applies to the draft.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spellcheck {
    /// `enabled` is true. Any other value, or no block, leaves spell checking off.
    pub enabled: bool,
    /// `checker`, trimmed, when it is a string with more than spaces.
    pub checker: Option<String>,
    /// `language`, trimmed, when it is a string with more than spaces.
    pub language: Option<String>,
    /// `color` as written, when it is a string.
    pub color: Option<String>,
}

/// The `spellcheck` block of managed settings (none are read yet: f09-settings-and-policy builds
/// that source), `--settings` and the user settings file, as [`spellcheck_in`] picks it. A block
/// in a project or local settings file is never read
/// (fixtures/terminal/draft-spelling-120x40.json, project and local).
pub fn spellcheck() -> Spellcheck {
    spellcheck_in(&[
        None,
        flag_settings().cloned(),
        read_settings(user_settings_file().as_deref()),
    ])
}

/// The block of the first of `sources`, each the whole settings of one source in the order
/// managed, `--settings`, user, whose `spellcheck` is an object. It applies as a whole, over any
/// lower tier: a block without `enabled: true` turns spell checking off. A value that is not an
/// object is skipped (chunk-3ttvc3vm.js `xoe`, chunk-w5hzhzjk.js `spellcheck`).
pub fn spellcheck_in(sources: &[Option<Value>]) -> Spellcheck {
    let Some(block) = sources
        .iter()
        .flatten()
        .find_map(|settings| settings.get("spellcheck").filter(|block| block.is_object()))
    else {
        return Spellcheck::default();
    };
    let text = |key: &str| {
        block[key]
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
    };
    Spellcheck {
        enabled: block["enabled"] == true,
        checker: text("checker"),
        language: text("language"),
        color: block["color"].as_str().map(str::to_owned),
    }
}

/// The draft's editor settings, with the precedence of Model selection.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditorSettings {
    /// Only an explicit false disables shortcode suggestions and replacement.
    pub emoji_disabled: bool,
    /// `editorMode` is `vim` in the first file that sets it to a string: Vim modes are on. Any
    /// other string, `normal` or not, leaves them off (fixtures/terminal/vim-modes-120x40.json,
    /// literal-normal and literal-invalid).
    pub vim: bool,
    /// `vimInsertModeRemaps` of the first file that sets it to an object, as written.
    pub insert_remaps: Map<String, Value>,
}

pub fn editor_settings(workspace: &Path) -> EditorSettings {
    let values: Vec<Value> = [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ]
    .into_iter()
    .flatten()
    .filter_map(|file| serde_json::from_slice(&fs::read(file).ok()?).ok())
    .collect();
    EditorSettings {
        emoji_disabled: values
            .iter()
            .find_map(|value| value["emojiCompletionEnabled"].as_bool())
            == Some(false),
        vim: values
            .iter()
            .find_map(|value| value["editorMode"].as_str())
            .is_some_and(|mode| mode == "vim"),
        insert_remaps: values
            .iter()
            .find_map(|value| value["vimInsertModeRemaps"].as_object())
            .cloned()
            .unwrap_or_default(),
    }
}

/// The settings files that the notification and announcement settings are read from, with the
/// precedence of Model selection.
fn terminal_values(workspace: &Path) -> Vec<Value> {
    [
        Some(workspace.join(LOCAL_FILE)),
        Some(workspace.join(PROJECT_FILE)),
        user_settings_file(),
    ]
    .into_iter()
    .flatten()
    .filter_map(|file| serde_json::from_slice(&fs::read(file).ok()?).ok())
    .collect()
}

/// `preferredNotifChannel` as written, from the first file that sets it to a string
/// (fixtures/terminal/notifications-120x40.json).
pub fn notification_channel(workspace: &Path) -> Option<String> {
    terminal_values(workspace)
        .iter()
        .find_map(|value| value["preferredNotifChannel"].as_str().map(str::to_owned))
}

/// `companyAnnouncements`, from the first file that sets it to a list: its strings, in order.
pub fn company_announcements(workspace: &Path) -> Vec<String> {
    terminal_values(workspace)
        .iter()
        .find_map(|value| value["companyAnnouncements"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|entry| entry.as_str().map(str::to_owned))
        .collect()
}

fn user_settings_file_in(data_dir: &Path) -> PathBuf {
    data_dir.join("settings.json")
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

/// Whether `prefersReducedMotion` is true in the local, project or user settings file, the first
/// file that sets it as true or false deciding. Unset, it is false
/// (fixtures/terminal/reduced-motion-120x40.json).
pub fn reduced_motion(workspace: &Path) -> bool {
    let project = workspace.join(".ryuzi");
    [
        Some(project.join("settings.local.json")),
        Some(project.join("settings.json")),
        user_settings_file(),
    ]
    .into_iter()
    .flatten()
    .filter_map(|file| serde_json::from_slice::<Value>(&fs::read(file).ok()?).ok())
    .find_map(|settings| settings["prefersReducedMotion"].as_bool())
    .unwrap_or(false)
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

/// The `agent` setting: the agent the main conversation runs as, from the first of the local,
/// the project and the user settings file of `workspace` that sets it as a string
/// (fixtures/background/agent-options-print.json, set-user and set-project). None in safe mode,
/// where the agent it names is off (fixtures/settings/safe-mode-print.json, agent-setting).
pub fn agent_setting(workspace: &Path) -> Option<String> {
    if safe_mode::on() {
        return None;
    }
    let project = workspace.join(".ryuzi");
    [
        Some(project.join("settings.local.json")),
        Some(project.join("settings.json")),
        user_settings_file(),
    ]
    .into_iter()
    .flatten()
    .filter_map(|file| serde_json::from_slice::<Value>(&fs::read(file).ok()?).ok())
    .find_map(|settings| Some(settings.get("agent")?.as_str()?.to_owned()))
}

fn model(settings: &Value) -> Option<String> {
    Some(settings.get("model")?.as_str()?.to_owned())
}

/// The search service and permission settings of the user, project and local files of `workspace`, in that order,
/// each with its source (ADR 0004, ADR 0005). A missing or unreadable file, or one that is not a
/// JSON object, sets nothing. A file whose `permissions.defaultMode` or
/// `permissions.disableBypassPermissionsMode` is invalid is skipped, as the comparator skips a
/// file with a schema error (fixtures/settings/permission-default-mode-print.json and
/// disable-bypass-permissions-mode-print.json).
pub fn tool_settings<'a>(
    workspace: &Path,
    user_file: Option<&'a Path>,
) -> (ToolSettings, BypassConsent<'a>) {
    let consent = match user_file {
        None => BypassConsent::Missing,
        Some(file) if outside_workspace(workspace, file).unwrap_or(false) => {
            BypassConsent::File(file)
        }
        Some(_) => BypassConsent::SessionOnly,
    };
    let mut settings = read_tool_settings_in(workspace, false, user_file);
    if !matches!(consent, BypassConsent::File(_)) {
        for (source, rules) in &mut settings.sources {
            if *source == Source::User && rules.default_mode == Some(Some(Mode::BypassPermissions))
            {
                rules.default_mode = None;
            }
        }
    }
    (settings, consent)
}

pub enum BypassConsent<'a> {
    File(&'a Path),
    SessionOnly,
    Missing,
}

// A fresh profile can have missing directories. Stop at the first existing
// entry, even for a dangling link, so a failed resolution cannot grant consent.
fn profile_directory(folder: &Path) -> io::Result<PathBuf> {
    // Windows can normalize missing/.. away before even checking for missing.
    for path in folder.ancestors().filter(|path| path.ends_with("..")) {
        if let Some(base) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            base.metadata()?;
        }
    }
    for ancestor in folder.ancestors() {
        match ancestor.symlink_metadata() {
            Err(error) => {
                // Only ordinary folder names can be appended to the resolved path.
                if error.kind() != io::ErrorKind::NotFound || ancestor.file_name().is_none() {
                    return Err(error);
                }
            }
            Ok(_) => {
                let remaining = folder.strip_prefix(ancestor).unwrap();
                return Ok(ancestor.canonicalize()?.join(remaining));
            }
        }
    }
    Err(io::ErrorKind::NotFound.into())
}

fn within(path: &Path, directory: &Path) -> bool {
    #[cfg(windows)]
    {
        let folded = |p: &Path| PathBuf::from(p.to_string_lossy().to_lowercase());
        folded(path).starts_with(folded(directory))
    }
    #[cfg(not(windows))]
    path.starts_with(directory)
}

// A link can put the launch path and its target in different repositories.
// Neither repository can supply the profile directory or the settings file.
fn outside_workspace(workspace: &Path, file: &Path) -> io::Result<bool> {
    let canonical = workspace.canonicalize()?;
    let root = |path: &Path| {
        super::repository::root(path)
            .map(fs::canonicalize)
            .transpose()
    };
    let roots = [root(workspace)?, root(&canonical)?];
    let outside = |path: &Path| {
        !within(path, &canonical) && !roots.iter().flatten().any(|dir| within(path, dir))
    };
    let Some(parent) = file.parent() else {
        return Ok(false);
    };
    if !outside(&profile_directory(parent)?) {
        return Ok(false);
    }
    match file.symlink_metadata() {
        Ok(_) => Ok(outside(&file.canonicalize()?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error),
    }
}

pub struct ToolSettings {
    pub web_search: Service,
    pub sources: Vec<(Source, SourceSettings)>,
    pub disabled_mcp_servers: BTreeSet<String>,
}

/// Collect disabled project server names only for trusted, non-strict print runs.
pub fn read_tool_settings(workspace: &Path, read_disabled: bool) -> ToolSettings {
    read_tool_settings_in(workspace, read_disabled, user_settings_file().as_deref())
}

fn read_tool_settings_in(
    workspace: &Path,
    read_disabled: bool,
    user_file: Option<&Path>,
) -> ToolSettings {
    let mut service = Service::default();
    let mut disabled_mcp_servers = BTreeSet::new();
    let files = [
        (Source::User, user_file.map(Path::to_path_buf)),
        (Source::Project, source_file(workspace, Source::Project)),
        (Source::Local, source_file(workspace, Source::Local)),
    ];
    let sources = files
        .into_iter()
        .filter_map(|(source, file)| {
            let file = file?;
            let settings = serde_json::from_slice::<Value>(&fs::read(file).ok()?).ok()?;
            if !settings.is_object() {
                return None;
            }
            // A disabled name is read from every settings file that is a JSON object, even
            // when its `permissions` part is invalid and its permission settings are left out.
            if read_disabled {
                if let Some(names) = settings["disabledMcpjsonServers"].as_array() {
                    disabled_mcp_servers
                        .extend(names.iter().filter_map(Value::as_str).map(str::to_owned));
                }
            }
            let permissions = permissions(&settings)?;
            // Either workspace file may disable search. Only the user may enable it.
            match settings.get("webSearch").and_then(Value::as_str) {
                Some("off") => service = Service::Off,
                Some("exa") if source == Source::User => service = Service::Exa,
                _ => {}
            }
            Some((source, permissions))
        })
        .collect();
    ToolSettings {
        web_search: service,
        sources,
        disabled_mcp_servers,
    }
}

/// How a project `.mcp.json` server stands before a launch asks about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectMcpState {
    /// Listed under `enabledMcpjsonServers`, or covered by `enableAllProjectMcpServers`.
    Enabled,
    /// Listed under `disabledMcpjsonServers`, in any source `read_tool_settings` reads.
    Disabled,
    /// Neither approved nor rejected yet: the shell asks about it.
    Ask,
}

/// The project-server answers in the user and local settings files of a launch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectMcpSettings {
    enabled: BTreeSet<String>,
    disabled: BTreeSet<String>,
    enable_all: bool,
}

impl ProjectMcpSettings {
    pub fn state(&self, name: &str) -> ProjectMcpState {
        if self.disabled.contains(name) {
            ProjectMcpState::Disabled
        } else if self.enable_all || self.enabled.contains(name) {
            ProjectMcpState::Enabled
        } else {
            ProjectMcpState::Ask
        }
    }
}

/// The saved answers for project `.mcp.json` servers of `workspace`.
pub fn project_mcp_settings(workspace: &Path) -> ProjectMcpSettings {
    project_mcp_settings_in(workspace, user_settings_file().as_deref())
}

fn project_mcp_settings_in(workspace: &Path, user_file: Option<&Path>) -> ProjectMcpSettings {
    let disabled = read_tool_settings_in(workspace, true, user_file).disabled_mcp_servers;
    let mut enabled = BTreeSet::new();
    let mut enable_all = false;
    let files = [
        source_file(workspace, Source::Local),
        user_file.map(Path::to_path_buf),
    ];
    // Ryuzi's own bound: enabledMcpjsonServers and enableAllProjectMcpServers are read ONLY from
    // the Workspace's local settings file and the user's settings file, never from the shared
    // project .ryuzi/settings.json: a repository must not approve its own servers.
    for file in files.into_iter().flatten() {
        let Some(settings) = fs::read(file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        else {
            continue;
        };
        if let Some(names) = settings["enabledMcpjsonServers"].as_array() {
            enabled.extend(names.iter().filter_map(Value::as_str).map(str::to_owned));
        }
        enable_all |= settings["enableAllProjectMcpServers"].as_bool() == Some(true);
    }
    ProjectMcpSettings {
        enabled,
        disabled,
        enable_all,
    }
}

/// One answer to the shell's project `.mcp.json` server dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpChoice {
    /// "Use this MCP server".
    Use,
    /// "Use this and all future MCP servers in this project".
    UseAll,
    /// "Continue without using this MCP server", or Esc.
    Continue,
}

/// Writes `choice` about `name` to the local settings `file`, keeping every other key in its
/// place (fixtures/settings/hooks-and-mcp-before-trust-120x40-and-print.json, writes.local).
pub fn record_mcp_choice(file: &Path, name: &str, choice: McpChoice) -> io::Result<()> {
    match choice {
        McpChoice::Continue => change(file, |settings| {
            add_name(settings, "disabledMcpjsonServers", name)
        }),
        McpChoice::Use => change(file, |settings| {
            add_name(settings, "enabledMcpjsonServers", name)
        }),
        McpChoice::UseAll => {
            change(file, |settings| {
                add_name(settings, "enabledMcpjsonServers", name)
            })?;
            change(file, |settings| {
                let already =
                    settings.get("enableAllProjectMcpServers") == Some(&Value::Bool(true));
                settings.insert("enableAllProjectMcpServers".into(), Value::Bool(true));
                Ok(!already)
            })
        }
    }
}

fn add_name(settings: &mut Map<String, Value>, key: &str, name: &str) -> io::Result<bool> {
    let entries = settings
        .entry(key)
        .or_insert_with(|| Value::Array(Vec::new()));
    let Some(entries) = entries.as_array_mut() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("\"{key}\" is not a JSON array"),
        ));
    };
    if entries.iter().any(|entry| entry.as_str() == Some(name)) {
        return Ok(false);
    }
    entries.push(Value::String(name.to_owned()));
    Ok(true)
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
pub fn parse(file: PathBuf, bytes: &[u8]) -> ProjectSettings {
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

    /// The Workspace's local and project files are read for `crossSessionInbound`, and either
    /// can tighten it (chunk-cktbc012.js `aKs`).
    #[test]
    fn a_workspace_file_tightens_the_inbound_setting() {
        use crate::domain::cross_session::{Cause, Class, Verdict};
        for (file, value) in [(LOCAL_FILE, "refuse"), (PROJECT_FILE, "hold")] {
            let scratch = profile::tests::Scratch::new("inbound-setting");
            let admit = || cross_session_inbound(&scratch.0).admit(Class::Prompting, None, false);
            assert_eq!(admit(), Verdict::Accept);
            let path = scratch.0.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, format!(r#"{{"crossSessionInbound":"{value}"}}"#)).unwrap();
            let expected = match value {
                "refuse" => Verdict::Refuse,
                _ => Verdict::Hold(Cause::RepoSetting),
            };
            assert_eq!(admit(), expected, "{file}");
        }
    }

    /// The local file's period goes before the project's, and a value that is no whole number of
    /// days in either of them, or a file that cannot be read, stops the cleanup.
    #[test]
    fn a_cleanup_needs_a_valid_period_in_every_file() {
        let scratch = profile::tests::Scratch::new("cleanup-period");
        let days = |local: &str, project: &str| {
            for (file, text) in [(LOCAL_FILE, local), (PROJECT_FILE, project)] {
                let path = scratch.0.join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, text).unwrap();
            }
            cleanup_period(&scratch.0).map(|period| period.as_secs() / (24 * 60 * 60))
        };
        let period = |days: &str| format!(r#"{{"cleanupPeriodDays":{days}}}"#);
        assert_eq!(days("{}", "{}"), Some(30));
        assert_eq!(days("{}", &period("10")), Some(10));
        assert_eq!(days(&period("1"), &period("10")), Some(1));
        for value in ["0", "-1", "1.5", "\"10\"", "null"] {
            assert_eq!(days(&period("10"), &period(value)), None, "{value}");
            assert_eq!(days(&period(value), "{}"), None, "{value}");
        }
        for broken in ["", "{", "[]"] {
            assert_eq!(days(&period("10"), broken), None, "{broken}");
        }
        fs::remove_dir_all(scratch.0.join(".ryuzi")).unwrap();
        assert_eq!(
            cleanup_period(&scratch.0),
            Some(Duration::from_secs(30 * 24 * 60 * 60))
        );
    }

    fn file() -> PathBuf {
        PathBuf::from(r"D:\w\.ryuzi\settings.json")
    }

    #[cfg(windows)]
    #[test]
    fn consent_paths_ignore_case_but_respect_directory_boundaries() {
        let scratch = profile::tests::Scratch::new("consent-case");
        let root = scratch.0.join("Workspace");
        let alias = scratch.0.join("WORKSPACE");
        assert!(within(&alias, &root));
        assert!(within(&root.join("settings.json"), &alias));
        assert!(!within(&scratch.0.join("Workspace2"), &root));
    }

    #[test]
    fn unresolved_profile_paths_cannot_grant_consent() {
        let scratch = profile::tests::Scratch::new("unresolved-consent");
        let workspace = scratch.0.join("workspace");
        fs::create_dir(&workspace).unwrap();
        for file in [
            scratch.0.join("missing/../new/settings.json"),
            PathBuf::from("missing-consent-folder/settings.json"),
        ] {
            let (_, consent) = tool_settings(&workspace, Some(&file));
            assert!(matches!(consent, BypassConsent::SessionOnly), "{file:?}");
        }
    }

    #[test]
    fn a_blank_file_is_absent() {
        assert_eq!(parse(file(), b""), ProjectSettings::Absent);
        assert_eq!(parse(file(), b" \r\n"), ProjectSettings::Absent);
    }

    #[test]
    fn the_spinner_settings_come_from_the_project_file_before_the_user_file() {
        let scratch = profile::tests::Scratch::new("spinner-settings");
        let project = scratch.0.join("project.json");
        let user = scratch.0.join("user.json");
        fs::write(
            &project,
            r#"{"spinnerVerbs": {"mode": "replace", "verbs": ["Zonking"]}, "model": "x"}"#,
        )
        .unwrap();
        fs::write(
            &user,
            r#"{"spinnerVerbs": {"mode": "append", "verbs": []}, "spinnerTipsEnabled": false,
                "spinnerTipsOverride": {"excludeDefault": true}}"#,
        )
        .unwrap();
        let missing = scratch.0.join("missing.json");
        let read = |file: &Path| read_settings(Some(file));
        let found = spinner_settings_in(&[read(&missing), read(&project), None, read(&user)]);
        assert_eq!(
            Value::Object(found),
            serde_json::json!({
                "spinnerVerbs": {"mode": "replace", "verbs": ["Zonking"]},
                "spinnerTipsEnabled": false,
            })
        );
    }

    fn tips(id: &str, text: &str, label: &str, cooldown: u64, priority: i64) -> CustomTip {
        CustomTip {
            id: id.into(),
            text: text.into(),
            label: label.into(),
            cooldown,
            priority,
        }
    }

    /// chunk-mqqrx2q5.js, `ie` and `y`: string tips are `custom-tip-<n>`, counted over every
    /// inline entry; objects are `org-tip:<id>` with their cool-down and priority; the label of
    /// the first trusted source that sets one; a project gives string tips with the label `Tip`.
    #[test]
    fn spinner_tips_are_strings_and_objects_with_the_trusted_label() {
        let user = serde_json::json!({"spinnerTipsOverride": {
            "label": "  Hint\n", "excludeDefault": true,
            "tips": ["A  string\ttip", {"id": "obj", "text": "An object", "cooldownSessions": 2,
                     "priority": 12.7}, {"id": "bad id", "text": "dropped"}, "  ", "A  string\ttip",
                     {"id": "x", "text": "y", "cooldownSessions": 1.5, "priority": -3.2}]}});
        let project = serde_json::json!({"spinnerTipsOverride": {
            "label": "Project", "excludeDefault": false,
            "tips": ["From the project", {"id": "proj", "text": "dropped"}]}});
        let found = spinner_tips_in(
            &[
                (TipSource::Managed, None),
                (TipSource::User, Some(user)),
                (TipSource::Project, Some(project)),
            ],
            None,
        );
        assert_eq!(
            found,
            SpinnerTips {
                tips: vec![
                    tips("custom-tip-0", "A string tip", "Hint", 0, 0),
                    tips("org-tip:obj", "An object", "Hint", 2, 10),
                    tips("custom-tip-4", "A string tip", "Hint", 0, 0),
                    tips("org-tip:x", "y", "Hint", 0, -3),
                    tips("custom-tip-6", "From the project", "Tip", 0, 0),
                ],
                trusted: 4,
                exclusive: true,
            }
        );
    }

    /// `excludeDefault` counts only from a trusted source that also names tips or a tips file
    /// (chunk-mqqrx2q5.js, `EEt`).
    #[test]
    fn excluding_the_default_tips_needs_custom_tips_of_a_trusted_source() {
        for (user, project, exclusive) in [
            (r#"{"excludeDefault": true}"#, r#"{"tips": ["p"]}"#, false),
            (r#"{"excludeDefault": true, "tips": []}"#, "{}", false),
            (r#"{"excludeDefault": true, "tips": ["u"]}"#, "{}", true),
            (
                r#"{"excludeDefault": true, "tipsFile": "/none.json"}"#,
                "{}",
                true,
            ),
            (r#"{"tips": ["u"]}"#, r#"{"excludeDefault": true}"#, false),
        ] {
            let source = |text: &str| {
                Some(
                    serde_json::json!({"spinnerTipsOverride": serde_json::from_str::<Value>(text).unwrap()}),
                )
            };
            let found = spinner_tips_in(
                &[
                    (TipSource::User, source(user)),
                    (TipSource::Project, source(project)),
                ],
                None,
            );
            assert_eq!(found.exclusive, exclusive, "{user} {project}");
        }
    }

    /// A `tipsFile` is an absolute path or one under `~/`; its tips follow the inline tips of the
    /// source that names it, a string as `org-tip:file:<n>`. A relative path, a network path, a
    /// missing file and a file of another shape give none (chunk-mqqrx2q5.js, `te`, `Q`). Built
    /// from the source: the recordings name the file under `~/` only.
    #[test]
    fn a_tips_file_is_read_from_an_absolute_path_or_under_home() {
        let scratch = profile::tests::Scratch::new("spinner-tips-file");
        let file = scratch.0.join("tips.json");
        fs::write(
            &file,
            r#"{"tips": ["File string", {"id": "file-tip", "text": "File object", "priority": 3}]}"#,
        )
        .unwrap();
        let array = scratch.0.join("array.json");
        fs::write(&array, r#"["Array string"]"#).unwrap();
        let shape = scratch.0.join("shape.json");
        fs::write(&shape, r#"{"tips": "not a list"}"#).unwrap();
        let with = |path: &str| {
            let user =
                serde_json::json!({"spinnerTipsOverride": {"tips": ["Inline"], "tipsFile": path}});
            let found = spinner_tips_in(&[(TipSource::User, Some(user))], Some(&scratch.0));
            found
                .tips
                .into_iter()
                .map(|tip| (tip.id, tip.text, tip.priority))
                .collect::<Vec<_>>()
        };
        let inline = ("custom-tip-0".to_owned(), "Inline".to_owned(), 0);
        let from_file = vec![
            inline.clone(),
            ("org-tip:file:0".into(), "File string".into(), 0),
            ("org-tip:file-tip".into(), "File object".into(), 3),
        ];
        assert_eq!(with(file.to_str().unwrap()), from_file);
        assert_eq!(with("~/tips.json"), from_file);
        assert_eq!(
            with(array.to_str().unwrap()),
            vec![
                inline.clone(),
                ("org-tip:file:0".into(), "Array string".into(), 0)
            ]
        );
        for path in [
            "tips.json",
            "./tips.json",
            r"\\server\share\tips.json",
            scratch.0.join("missing.json").to_str().unwrap(),
            shape.to_str().unwrap(),
        ] {
            assert_eq!(with(path), vec![inline.clone()], "{path}");
        }
    }

    /// The tips file and the label come from managed settings before `--settings` and the user
    /// file, and never from a project (chunk-mqqrx2q5.js: the trusted sources are
    /// `policySettings`, `flagSettings` and `userSettings`). Managed settings are not recorded:
    /// the harness writes no machine-wide file.
    #[test]
    fn a_tips_file_of_managed_or_flag_settings_is_read_and_one_of_a_project_is_not() {
        let scratch = profile::tests::Scratch::new("spinner-tips-sources");
        let write = |name: &str, text: &str| {
            let file = scratch.0.join(name);
            fs::write(&file, format!(r#"[{text:?}]"#)).unwrap();
            file.to_str().unwrap().to_owned()
        };
        let managed = write("managed.json", "Managed file tip");
        let flag = write("flag.json", "Flag file tip");
        let project = write("project.json", "Project file tip");
        let source = |file: &str, label: &str| {
            Some(serde_json::json!({"spinnerTipsOverride": {"tipsFile": file, "label": label}}))
        };
        let read = |sources: &[(TipSource, Option<Value>)]| {
            spinner_tips_in(sources, None)
                .tips
                .into_iter()
                .map(|tip| (tip.text, tip.label))
                .collect::<Vec<_>>()
        };
        let pair = |text: &str, label: &str| (text.to_owned(), label.to_owned());
        assert_eq!(
            read(&[
                (TipSource::Managed, source(&managed, "Managed")),
                (TipSource::Flag, source(&flag, "Flag")),
                (TipSource::Project, source(&project, "Project")),
            ]),
            [pair("Managed file tip", "Managed")]
        );
        assert_eq!(
            read(&[
                (TipSource::Flag, source(&flag, "Flag")),
                (TipSource::User, None),
                (TipSource::Project, source(&project, "Project")),
            ]),
            [pair("Flag file tip", "Flag")]
        );
        assert_eq!(
            read(&[(TipSource::Project, source(&project, "Project"))]),
            []
        );
    }

    /// The first of managed settings, `--settings` and the user file whose `spellcheck` is an
    /// object applies as a whole, over any lower tier; any other value is skipped
    /// (chunk-3ttvc3vm.js `xoe`; fixtures/terminal/draft-spelling-120x40.json, flag,
    /// flag-over-user, flag-precedence and flag-invalid). Managed settings are not recorded: the
    /// harness writes no machine-wide file.
    #[test]
    fn the_first_spellcheck_block_of_managed_flag_and_user_settings_applies_whole() {
        let block = |text: &str| Some(serde_json::from_str::<Value>(text).unwrap());
        let on = block(
            r#"{"spellcheck":{"enabled":true,"checker":" hunspell ","language":"en_GB","color":" red"}}"#,
        );
        assert_eq!(
            spellcheck_in(&[None, None, on.clone()]),
            Spellcheck {
                enabled: true,
                checker: Some("hunspell".into()),
                language: Some("en_GB".into()),
                color: Some(" red".into()),
            }
        );
        let without_enabled = block(r#"{"spellcheck":{"checker":"ispell"}}"#);
        assert_eq!(
            spellcheck_in(&[None, without_enabled.clone(), on.clone()]),
            Spellcheck {
                enabled: false,
                checker: Some("ispell".into()),
                ..Spellcheck::default()
            }
        );
        assert!(spellcheck_in(&[on.clone(), without_enabled, None]).enabled);
        let invalid = block(r#"{"spellcheck":true}"#);
        assert!(spellcheck_in(&[None, invalid, on]).enabled);
        for text in [
            r#"{"spellcheck":{"enabled":"true"}}"#,
            r#"{"spellcheck":{"enabled":false}}"#,
            r#"{"theme":"dark"}"#,
        ] {
            assert!(!spellcheck_in(&[None, None, block(text)]).enabled, "{text}");
        }
        let blank = block(r#"{"spellcheck":{"enabled":true,"checker":"  ","language":7}}"#);
        assert_eq!(
            spellcheck_in(&[None, None, blank]),
            Spellcheck {
                enabled: true,
                ..Spellcheck::default()
            }
        );
    }

    /// A `--settings` value with a spellcheck block is one the shell reads (flag).
    #[test]
    fn a_settings_option_with_a_spellcheck_block_is_read() {
        assert!(shell_only_settings(
            r#"{"spellcheck":{"enabled":true},"spinnerVerbs":{"verbs":["Go"]}}"#
        ));
        assert!(!shell_only_settings(
            r#"{"spellcheck":{"enabled":true},"theme":"dark"}"#
        ));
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
            "../../../../../tests/fixtures/settings/settings-key-order-and-detailed-view-120x40.json"
        ))
        .unwrap();
        let flows: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/settings/permissions-panel-flows-120x40.json"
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
    fn max_prose_width_is_an_integer_of_at_least_40() {
        // fixtures/terminal/reply-max-prose-width-120x40.json: 60 is read, 39 and 60.5 are not.
        let width = |text: &str| prose_width(&serde_json::from_str::<Value>(text).unwrap());
        assert_eq!(width("60"), Some(60));
        assert_eq!(width("40"), Some(40));
        assert_eq!(width("60.0"), Some(60));
        assert_eq!(width("39"), None);
        assert_eq!(width("60.5"), None);
        assert_eq!(width("-60"), None);
        assert_eq!(width(r#""60""#), None);
        assert_eq!(width("null"), None);
    }

    #[test]
    fn editor_settings_take_each_key_from_the_first_file_that_sets_it() {
        // fixtures/terminal/vim-modes-120x40.json: only the string vim turns Vim modes on.
        let scratch = profile::tests::Scratch::new("editor-settings");
        let workspace = scratch.0.join("ws");
        fs::create_dir_all(workspace.join(".ryuzi")).unwrap();
        assert_eq!(editor_settings(&workspace), EditorSettings::default());
        fs::write(
            workspace.join(PROJECT_FILE),
            r#"{"editorMode": "vim", "vimInsertModeRemaps": {"jj": "<Esc>"}}"#,
        )
        .unwrap();
        let project = editor_settings(&workspace);
        assert!(project.vim);
        assert_eq!(project.insert_remaps["jj"], "<Esc>");
        fs::write(
            workspace.join(LOCAL_FILE),
            r#"{"editorMode": "normal", "vimInsertModeRemaps": "jj"}"#,
        )
        .unwrap();
        let local = editor_settings(&workspace);
        assert!(!local.vim);
        assert_eq!(local.insert_remaps, project.insert_remaps);
        for mode in [r#""emacs""#, r#""Vim""#] {
            fs::write(
                workspace.join(LOCAL_FILE),
                format!(r#"{{"editorMode": {mode}}}"#),
            )
            .unwrap();
            assert!(!editor_settings(&workspace).vim, "{mode}");
        }
        fs::write(workspace.join(LOCAL_FILE), r#"{"editorMode": 1}"#).unwrap();
        assert!(editor_settings(&workspace).vim);
    }

    /// chunk-5kmbjrwz.js `Psi` reads `daemonColdStart` from the merged settings: here the first
    /// of the local and project files that sets it to a string.
    #[test]
    fn the_cold_start_setting_comes_from_the_first_file_that_sets_it() {
        let scratch = profile::tests::Scratch::new("daemon-cold-start");
        let workspace = scratch.0.join("ws");
        fs::create_dir_all(workspace.join(".ryuzi")).unwrap();
        assert_eq!(daemon_cold_start(&workspace), None);
        fs::write(
            workspace.join(PROJECT_FILE),
            r#"{"daemonColdStart": "ask"}"#,
        )
        .unwrap();
        assert_eq!(daemon_cold_start(&workspace).as_deref(), Some("ask"));
        fs::write(workspace.join(LOCAL_FILE), r#"{"daemonColdStart": 1}"#).unwrap();
        assert_eq!(daemon_cold_start(&workspace).as_deref(), Some("ask"));
        fs::write(
            workspace.join(LOCAL_FILE),
            r#"{"daemonColdStart": "transient"}"#,
        )
        .unwrap();
        assert_eq!(daemon_cold_start(&workspace).as_deref(), Some("transient"));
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

    /// The theme picker's Enter writes the file in the settings schema's key order, known keys
    /// first and the others after them in the file's order, with a final line feed
    /// (fixtures/terminal/theme-picker-120x40.json, settingsOrder and themes[].settingsAfter).
    #[test]
    fn setting_the_theme_writes_the_schema_order() {
        let fixture: Value = serde_json::from_str(
            &fs::read_to_string(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../tests/fixtures/terminal/theme-picker-120x40.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let scratch = profile::tests::Scratch::new("theme-order");
        let file = scratch.0.join("settings.json");
        let order = &fixture["settingsOrder"];
        fs::write(&file, order["userSettings"].to_string()).unwrap();
        set_theme_in(&file, "dark").unwrap();
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            order["settingsAfter"].as_str().unwrap()
        );
        assert_eq!(theme_in(&file).as_deref(), Some("dark"));
        let seed = "{\n  \"theme\": \"auto\",\n  \"disableAutoMode\": \"disable\"\n}";
        for case in fixture["themes"].as_array().unwrap() {
            fs::write(&file, seed).unwrap();
            set_theme_in(&file, case["theme"].as_str().unwrap()).unwrap();
            assert_eq!(
                fs::read_to_string(&file).unwrap(),
                case["settingsAfter"].as_str().unwrap()
            );
        }
        fs::write(&file, r#"{"theme": 7}"#).unwrap();
        assert_eq!(theme_in(&file), None);
    }

    /// Ctrl+T in the theme picker writes `syntaxHighlightingDisabled` at once: the file read
    /// through the schema keeps the schema's order and a new key comes last
    /// (fixtures/terminal/custom-themes-and-highlighting-120x40.json, syntaxToggle).
    #[test]
    fn toggling_syntax_highlighting_writes_the_recorded_files() {
        let fixture: Value =
            serde_json::from_str(
                &fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(
                    "../../tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json",
                ))
                .unwrap(),
            )
            .unwrap();
        let scratch = profile::tests::Scratch::new("syntax-toggle");
        let file = scratch.0.join("settings.json");
        let cases = fixture["syntaxToggle"].as_array().unwrap();
        // ctrl-t: once from false; ctrl-t-twice: true, then false; setting-true: from true.
        for (case, writes) in cases.iter().zip([&[true][..], &[true, false], &[false]]) {
            fs::write(&file, case["userSettings"].to_string()).unwrap();
            assert_eq!(
                syntax_highlighting_disabled_in(&file),
                case["userSettings"]["syntaxHighlightingDisabled"] == true
            );
            for &disabled in writes {
                set_syntax_highlighting_disabled_in(&file, disabled).unwrap();
                assert_eq!(syntax_highlighting_disabled_in(&file), disabled);
            }
            assert_eq!(
                fs::read_to_string(&file).unwrap(),
                case["settingsAfter"].as_str().unwrap(),
                "{}",
                case["case"]
            );
        }
    }

    /// /scroll-speed's Enter writes the variable into `env`, and Enter on auto removes it and keeps
    /// `env`: a first write appends `env`, a later one finds the file in the schema's order
    /// (fixtures/terminal/wheel-scroll-120x40.json: save, reset, series absent and envabc).
    #[test]
    fn the_scroll_speed_is_saved_and_removed_as_recorded() {
        let fixture: Value = serde_json::from_str(
            &fs::read_to_string(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../tests/fixtures/terminal/wheel-scroll-120x40.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let recorded = |text: &Value| text.as_str().unwrap().replace("{prefix}", "RYUZI_");
        let variant = |name: &str| {
            fixture["series"]["variants"]
                .as_array()
                .unwrap()
                .iter()
                .find(|v| v["name"] == name)
                .unwrap()["settingsFile"]
                .clone()
        };
        let scratch = profile::tests::Scratch::new("scroll-speed");
        let file = scratch.0.join("settings.json");
        let name = "RYUZI_SCROLL_SPEED";
        let seeded = "{\n  \"theme\": \"auto\"\n}\n";
        for (writes, expected) in [
            (&[Some("5")][..], recorded(&fixture["save"]["settingsFile"])),
            (
                &[Some("4"), None],
                recorded(&fixture["reset"]["settingsFile"]),
            ),
            (&[None], recorded(&variant("absent"))),
            (&[Some("3")], recorded(&variant("envabc"))),
        ] {
            fs::write(&file, seeded).unwrap();
            for value in writes {
                set_variable_in(&file, name, *value).unwrap();
                assert_eq!(variable_in(&file, name).as_deref(), *value);
            }
            assert_eq!(fs::read_to_string(&file).unwrap(), expected, "{writes:?}");
        }
    }

    /// A removal reads the file as an add does: a byte order mark does not keep a plugin on.
    #[test]
    fn a_removal_reads_the_files_an_add_reads() {
        let scratch = profile::tests::Scratch::new("removal-reads");
        let file = scratch.0.join("settings.json");
        fs::write(&file, "\u{feff}{\"enabledPlugins\": {\"p@m\": true}}").unwrap();
        assert!(member(&file, "enabledPlugins").unwrap().contains_key("p@m"));
        change_member(&file, "enabledPlugins", |on| on.remove("p@m").is_some()).unwrap();
        assert!(member(&file, "enabledPlugins").unwrap().is_empty());
        fs::write(&file, " \n").unwrap();
        assert!(member(&file, "enabledPlugins").unwrap().is_empty());
    }

    /// /theme, Ctrl+T in the theme picker and /scroll-speed also write the keys of `permissions`
    /// and of a declared marketplace's source in the schema's order
    /// (fixtures/settings/settings-nested-key-order-120x40.json).
    #[test]
    fn the_shells_writes_order_the_keys_below_the_top_level() {
        let fixture: Value = serde_json::from_str(
            &fs::read_to_string(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../tests/fixtures/settings/settings-nested-key-order-120x40.json"),
            )
            .unwrap(),
        )
        .unwrap();
        let scratch = profile::tests::Scratch::new("nested-order");
        let file = scratch.0.join("settings.json");
        let cases = fixture["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 3);
        for case in cases {
            fs::write(&file, case["userSettings"].as_str().unwrap()).unwrap();
            match case["name"].as_str().unwrap() {
                "shell-theme" => set_theme_in(&file, "dark"),
                "shell-ctrl-t" => set_syntax_highlighting_disabled_in(&file, true),
                "shell-scroll-speed" => set_variable_in(&file, "RYUZI_SCROLL_SPEED", Some("4")),
                other => panic!("{other}"),
            }
            .unwrap();
            let after = case["settingsAfter"].as_str().unwrap();
            assert_eq!(
                fs::read_to_string(&file).unwrap(),
                after.replace("{prefix}", "RYUZI_"),
                "{}",
                case["name"]
            );
        }
    }

    /// A declared marketplace's own keys come in the schema's order too. A key the schema does not
    /// know stays, after them, where the comparator drops it
    /// (fixtures/extensions/plugin-marketplace-add-forms-print.json, add-marketplaces).
    #[test]
    fn an_add_keeps_the_unknown_keys_of_another_declared_marketplace() {
        let scratch = profile::tests::Scratch::new("declared-marketplaces");
        let file = scratch.0.join("settings.json");
        fs::write(
            &file,
            r#"{"extraKnownMarketplaces": {"kit": {"zOwn": 1, "autoUpdate": true, "source": {"zIn": 2,
                "sparsePaths": ["a"], "path": "p.json", "ref": "v1", "url": "u", "source": "git"}}}}"#,
        )
        .unwrap();
        let folder = serde_json::json!({"source": "directory", "path": r"D:\m"});
        add_marketplace(&file, "m", &folder).unwrap();
        let written: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(
            written["extraKnownMarketplaces"]["kit"].to_string(),
            concat!(
                r#"{"source":{"source":"git","url":"u","ref":"v1","path":"p.json","#,
                r#""sparsePaths":["a"],"zIn":2},"autoUpdate":true,"zOwn":1}"#
            )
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

    /// Whoever has the settings file open while Ryuzi edits it reads the old one to its end: each edit
    /// puts a new file in its place, and none writes over it (ADR 0101).
    #[test]
    fn an_edit_replaces_the_settings_file_whole() {
        let scratch = profile::tests::Scratch::new("settings-whole");
        let file = scratch.0.join("settings.json");
        let before = "{\n  \"theme\": \"dark\"\n}\n";
        let edits: [fn(&Path); 3] = [
            |file| set_model_in(file, "m").unwrap(),
            |file| drop(enable_plugin(file, "p@m").unwrap()),
            |file| {
                let folder = serde_json::json!({"source": "directory", "path": "D:/m"});
                drop(add_marketplace(file, "m", &folder).unwrap());
            },
        ];
        for (at, edit) in edits.into_iter().enumerate() {
            fs::write(&file, before).unwrap();
            let open = fs::File::open(&file).unwrap();
            edit(&file);
            assert_eq!(io::read_to_string(open).unwrap(), before, "{at}");
            assert_ne!(fs::read_to_string(&file).unwrap(), before, "{at}");
        }
    }

    /// Evidence 658ce079-33e2-4c9d-bda6-35eca8539af4, groups c and d.
    #[test]
    fn a_plugin_form_changes_a_settings_file_as_the_comparator_does() {
        let scratch = profile::tests::Scratch::new("plugin-settings");
        let file = scratch.0.join("settings.json");
        let enable = |text: &str| {
            fs::write(&file, text).unwrap();
            let why = enable_plugin(&file, "p@m").unwrap();
            (fs::read_to_string(&file).unwrap(), why)
        };
        let invalid = |first: &str, others| {
            Some(Unloadable::Invalid {
                first: first.into(),
                others,
            })
        };
        let enabled = "{\n  \"enabledPlugins\": {\n    \"p@m\": true\n  }\n}\n".to_owned();
        assert_eq!(
            enable(r#"{"enabledPlugins": "ab"}"#),
            (
                "{\n  \"enabledPlugins\": {\n    \"0\": \"a\",\n    \"1\": \"b\",\n    \
                 \"p@m\": true\n  }\n}\n"
                    .to_owned(),
                invalid("enabledPlugins.0", 1)
            )
        );
        assert_eq!(
            enable(r#"{"enabledPlugins": []}"#),
            (
                "{\n  \"enabledPlugins\": []\n}\n".to_owned(),
                invalid("enabledPlugins", 0)
            )
        );
        assert_eq!(
            enable(r#"{"enabledPlugins": {"a@b": "yes"}}"#).1,
            invalid("enabledPlugins.a@b", 0)
        );
        assert_eq!(enable(r#"{"enabledPlugins": {"a@b": ["x"]}}"#).1, None);
        assert_eq!(enable(r#"{"enabledPlugins": 5}"#), (enabled.clone(), None));
        assert_eq!(enable(r#"{"enabledPlugins": ""}"#), (enabled.clone(), None));
        assert_eq!(
            enable(r#"{"enabledPlugins": null}"#),
            (enabled.clone(), None)
        );
        assert_eq!(enable("5"), (enabled, None));
        assert_eq!(
            enable("[]"),
            ("[]\n".to_owned(), Some(Unloadable::NotObject))
        );
        fs::write(&file, "{").unwrap();
        let error = enable_plugin(&file, "p@m").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(fs::read_to_string(&file).unwrap(), "{");
        let folder = serde_json::json!({"source": "directory", "path": r"D:\m"});
        for known in ["[1]", "\"ab\"", "{}"] {
            fs::write(&file, format!("{{\"extraKnownMarketplaces\": {known}}}")).unwrap();
            assert_eq!(add_marketplace(&file, "m", &folder).unwrap(), None);
            assert_eq!(
                fs::read_to_string(&file).unwrap(),
                "{\n  \"extraKnownMarketplaces\": {\n    \"m\": {\n      \"source\": {\n        \
                 \"source\": \"directory\",\n        \"path\": \"D:\\\\m\"\n      }\n    }\n  }\n}\n",
                "{known}"
            );
        }
    }

    /// Evidence 23f61f70-2f68-4074-b55f-cbc682e4957f (f01, e38) and
    /// 1f29efce-6959-4b90-8109-ce8517823f23 (g15, g17, g18, g22).
    #[test]
    fn a_plugin_form_writes_a_file_that_loads_in_the_schemas_order() {
        let keys: Vec<&str> = SCHEMA_ORDER.split_whitespace().collect();
        assert_eq!(keys.len(), 203);
        assert_eq!((keys[0], keys[202]), ("$schema", "agentPushNotifEnabled"));
        let scratch = profile::tests::Scratch::new("plugin-settings-order");
        let file = scratch.0.join("settings.json");
        let folder = serde_json::json!({"source": "directory", "path": r"D:\m"});
        let add = |text: &str| {
            fs::write(&file, text).unwrap();
            add_marketplace(&file, "m", &folder).unwrap();
            let written: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
            let keys: Vec<String> = written.as_object().unwrap().keys().cloned().collect();
            keys
        };
        // f01, e38: the plugin's key comes before the marketplaces once the file is read back.
        assert_eq!(
            add(r#"{"extraKnownMarketplaces": {}, "enabledPlugins": {"p@m": true}}"#),
            ["enabledPlugins", "extraKnownMarketplaces"]
        );
        // g15: known keys in the schema's order, then the others.
        assert_eq!(
            add(
                r#"{"zz": 1, "theme": "dark", "extraKnownMarketplaces": {}, "model": "m",
                    "enabledPlugins": {}, "$schema": "x"}"#
            ),
            [
                "$schema",
                "model",
                "enabledPlugins",
                "extraKnownMarketplaces",
                "theme",
                "zz"
            ]
        );
        // g17: a key the form adds comes last.
        assert_eq!(
            add(r#"{"theme": "dark", "model": "m"}"#),
            ["model", "theme", "extraKnownMarketplaces"]
        );
        fs::write(
            &file,
            r#"{"theme": "dark", "extraKnownMarketplaces": {}, "model": "m"}"#,
        )
        .unwrap();
        enable_plugin(&file, "p@m").unwrap();
        let written: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        let keys: Vec<&String> = written.as_object().unwrap().keys().collect();
        assert_eq!(
            keys,
            ["model", "extraKnownMarketplaces", "theme", "enabledPlugins"]
        );
        // g22: other keys after the known ones.
        assert_eq!(
            add(r#"{"zz": 1, "extraKnownMarketplaces": {}}"#),
            ["extraKnownMarketplaces", "zz"]
        );
        // A file the comparator does not read through its schema keeps its order (c47, d13, g18).
        assert_eq!(
            add(r#"{"theme": "dark", "model": 5, "enabledPlugins": {}}"#),
            ["theme", "model", "enabledPlugins", "extraKnownMarketplaces"]
        );
        assert_eq!(
            add(r#"{"theme": "dark", "extraKnownMarketplaces": 5, "model": "m"}"#),
            ["theme", "extraKnownMarketplaces", "model"]
        );
        assert_eq!(
            add(r#"{"theme": "dark", "enabledPlugins": [], "model": "m"}"#),
            ["theme", "enabledPlugins", "model", "extraKnownMarketplaces"]
        );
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

    #[test]
    fn project_mcp_approvals_read_the_three_keys_from_their_sources() {
        use ProjectMcpState::{Ask, Disabled, Enabled};
        let scratch = profile::tests::Scratch::new("project-mcp-sources");
        let ws = scratch.0.join("ws");
        fs::create_dir_all(ws.join(".ryuzi")).unwrap();
        let local = ws.join(".ryuzi").join("settings.local.json");
        let project = ws.join(".ryuzi").join("settings.json");
        let user = scratch.0.join("profile").join("settings.json");
        fs::create_dir_all(user.parent().unwrap()).unwrap();
        let state = |name: &str| project_mcp_settings_in(&ws, Some(&user)).state(name);

        assert_eq!(state("proj"), Ask);
        for (text, want) in [
            (r#"{"enabledMcpjsonServers": ["proj"]}"#, Enabled),
            (r#"{"disabledMcpjsonServers": ["proj"]}"#, Disabled),
            (r#"{"enableAllProjectMcpServers": true}"#, Enabled),
        ] {
            fs::write(&local, text).unwrap();
            assert_eq!(state("proj"), want, "local {text}");
            fs::remove_file(&local).unwrap();
        }
        for (text, want) in [
            (r#"{"enabledMcpjsonServers": ["proj"]}"#, Enabled),
            (r#"{"disabledMcpjsonServers": ["proj"]}"#, Disabled),
            (r#"{"enableAllProjectMcpServers": true}"#, Enabled),
        ] {
            fs::write(&user, text).unwrap();
            assert_eq!(state("proj"), want, "user {text}");
            fs::remove_file(&user).unwrap();
        }
        // The shared project file may disable a server, as read_tool_settings reads today, but
        // it must never approve the repository's own servers.
        fs::write(&project, r#"{"disabledMcpjsonServers": ["proj"]}"#).unwrap();
        assert_eq!(state("proj"), Disabled);
        for text in [
            r#"{"enabledMcpjsonServers": ["proj"]}"#,
            r#"{"enableAllProjectMcpServers": true}"#,
        ] {
            fs::write(&project, text).unwrap();
            assert_eq!(state("proj"), Ask, "project {text}");
        }
        // A disabled entry wins over an enabled or enable-all approval.
        fs::write(&project, r#"{"disabledMcpjsonServers": ["proj"]}"#).unwrap();
        fs::write(&local, r#"{"enableAllProjectMcpServers": true}"#).unwrap();
        assert_eq!(state("proj"), Disabled);
    }

    /// A disabled name in any settings source survives an invalid `permissions` part, and beats
    /// an approval beside it. The file's permission settings stay left out as before.
    #[test]
    fn a_disabled_name_is_kept_when_permissions_are_invalid_in_every_source() {
        use ProjectMcpState::Disabled;
        let scratch = profile::tests::Scratch::new("project-mcp-invalid-permissions");
        let ws = scratch.0.join("ws");
        fs::create_dir_all(ws.join(".ryuzi")).unwrap();
        let local = ws.join(".ryuzi").join("settings.local.json");
        let project = ws.join(".ryuzi").join("settings.json");
        let user = scratch.0.join("profile").join("settings.json");
        fs::create_dir_all(user.parent().unwrap()).unwrap();
        let state = |name: &str| project_mcp_settings_in(&ws, Some(&user)).state(name);
        let text = r#"{
            "permissions": {"defaultMode": "yolo"},
            "disabledMcpjsonServers": ["proj"],
            "enabledMcpjsonServers": ["proj"],
            "enableAllProjectMcpServers": true
        }"#;
        for file in [&user, &project, &local] {
            fs::write(file, text).unwrap();
            assert_eq!(state("proj"), Disabled, "{}", file.display());
            let settings = read_tool_settings_in(&ws, true, Some(&user));
            assert!(settings.disabled_mcp_servers.contains("proj"));
            assert!(settings.sources.is_empty(), "{}", file.display());
            fs::remove_file(file).unwrap();
        }
    }

    #[test]
    fn a_project_mcp_answer_writes_the_recorded_text_and_keeps_other_keys() {
        let scratch = profile::tests::Scratch::new("project-mcp-write");
        let file = scratch.0.join(".ryuzi").join("settings.local.json");
        let write = |seed: Option<&str>, choice| {
            match seed {
                Some(text) => fs::write(&file, text).unwrap(),
                None => {
                    let _ = fs::remove_file(&file);
                }
            }
            record_mcp_choice(&file, "proj", choice).unwrap();
            fs::read_to_string(&file).unwrap()
        };
        assert_eq!(
            write(None, McpChoice::Continue),
            "{\n  \"disabledMcpjsonServers\": [\n    \"proj\"\n  ]\n}\n"
        );
        assert_eq!(
            write(None, McpChoice::Use),
            "{\n  \"enabledMcpjsonServers\": [\n    \"proj\"\n  ]\n}\n"
        );
        assert_eq!(
            write(None, McpChoice::UseAll),
            "{\n  \"enabledMcpjsonServers\": [\n    \"proj\"\n  ],\n  \
             \"enableAllProjectMcpServers\": true\n}\n"
        );
        let seed = r#"{"theme": "dark", "permissions": {"allow": ["Bash(ls)"]}}"#;
        assert_eq!(
            write(Some(seed), McpChoice::Continue),
            "{\n  \"theme\": \"dark\",\n  \"permissions\": {\n    \"allow\": [\n      \
             \"Bash(ls)\"\n    ]\n  },\n  \"disabledMcpjsonServers\": [\n    \"proj\"\n  ]\n}\n"
        );
        assert_eq!(
            write(Some(seed), McpChoice::Use),
            "{\n  \"theme\": \"dark\",\n  \"permissions\": {\n    \"allow\": [\n      \
             \"Bash(ls)\"\n    ]\n  },\n  \"enabledMcpjsonServers\": [\n    \"proj\"\n  ]\n}\n"
        );
        assert_eq!(
            write(Some(seed), McpChoice::UseAll),
            "{\n  \"theme\": \"dark\",\n  \"permissions\": {\n    \"allow\": [\n      \
             \"Bash(ls)\"\n    ]\n  },\n  \"enabledMcpjsonServers\": [\n    \"proj\"\n  ],\n  \
             \"enableAllProjectMcpServers\": true\n}\n"
        );
        // A file that is not a JSON object is left as it is.
        for seed in ["[]", "{"] {
            fs::write(&file, seed).unwrap();
            let error = record_mcp_choice(&file, "proj", McpChoice::Use).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{seed}");
            assert_eq!(fs::read_to_string(&file).unwrap(), seed);
        }
    }
}
