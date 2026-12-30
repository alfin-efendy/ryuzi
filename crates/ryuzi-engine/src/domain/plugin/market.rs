//! A marketplace manifest, `.ryuzi-plugin/marketplace.json` (ADR 0046), as the comparator's schema
//! reads it: the issues that refuse it at add, in the schema's words and order, and the plugin
//! entries it offers (evidence 658ce079-33e2-4c9d-bda6-35eca8539af4, groups c and d; what no case
//! measured is a static reading of the schema). Only what Ryuzi installs is read of an entry: its
//! name, a source that is a path or a command, and its version.

use serde_json::{Map, Value};

use super::command_source::CommandSource;
use super::name;

/// The schema's issues with `manifest`, each `{path}: {message}`, in the schema's order; empty
/// when it accepts it. Every member is checked, so one manifest can have several issues.
pub fn issues(manifest: &Value) -> Vec<String> {
    let Value::Object(members) = manifest else {
        return vec![format!(": {}", expected("object", manifest))];
    };
    let mut issues = Vec::new();
    optional_string(members, "$schema", "", &mut issues);
    match members.get("name") {
        Some(Value::String(market)) => issues.extend(
            name::market_issues(market)
                .into_iter()
                .map(|issue| format!("name: {issue}")),
        ),
        found => issues.push(format!("name: {}", expected_found("string", found))),
    }
    optional_string(members, "version", "", &mut issues);
    optional_string(members, "description", "", &mut issues);
    match members.get("owner") {
        Some(Value::Object(owner)) => {
            match owner.get("name") {
                Some(Value::String(owner)) if owner.is_empty() => {
                    issues.push("owner.name: Author name cannot be empty".to_owned())
                }
                Some(Value::String(_)) => {}
                found => issues.push(format!("owner.name: {}", expected_found("string", found))),
            }
            optional_string(owner, "email", "owner.", &mut issues);
            optional_string(owner, "url", "owner.", &mut issues);
        }
        found => issues.push(format!("owner: {}", expected_found("object", found))),
    }
    match members.get("plugins") {
        Some(Value::Array(_)) => {}
        found => issues.push(format!("plugins: {}", expected_found("array", found))),
    }
    match members.get("forceRemoveDeletedPlugins") {
        None | Some(Value::Bool(_)) => {}
        Some(found) => issues.push(format!(
            "forceRemoveDeletedPlugins: {}",
            expected("boolean", found)
        )),
    }
    match members.get("metadata") {
        None => {}
        Some(Value::Object(metadata)) => {
            for key in ["pluginRoot", "version", "description"] {
                optional_string(metadata, key, "metadata.", &mut issues);
            }
        }
        Some(found) => issues.push(format!("metadata: {}", expected("object", found))),
    }
    let allowed = "allowCrossMarketplaceDependenciesOn";
    match members.get(allowed) {
        None => {}
        Some(Value::Array(names)) => {
            for (index, found) in names.iter().enumerate() {
                if !found.is_string() {
                    issues.push(format!("{allowed}.{index}: {}", expected("string", found)));
                }
            }
        }
        Some(found) => issues.push(format!("{allowed}: {}", expected("array", found))),
    }
    issues
}

fn optional_string(members: &Map<String, Value>, key: &str, at: &str, issues: &mut Vec<String>) {
    match members.get(key) {
        None | Some(Value::String(_)) => {}
        Some(found) => issues.push(format!("{at}{key}: {}", expected("string", found))),
    }
}

fn expected_found(kind: &str, found: Option<&Value>) -> String {
    let received = found.map_or("undefined", received);
    format!("Invalid input: expected {kind}, received {received}")
}

fn expected(kind: &str, found: &Value) -> String {
    expected_found(kind, Some(found))
}

/// The type the schema's messages name for a JSON value.
pub fn received(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// A plugin a marketplace offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub source: EntrySource,
    /// The entry's own `version`, when it is a string that is not empty: the version of a plugin
    /// whose manifest names none (evidence 1f29efce-6959-4b90-8109-ce8517823f23, g10).
    pub version: Option<String>,
}

/// Where an entry's plugin is, as its `source` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntrySource {
    /// A folder of the marketplace: the path's parts after `./`, split at '/' and '\' (none for
    /// the marketplace's own folder), and whether the path ends with a separator, which the
    /// folder's name keeps (evidence 1f29efce-6959-4b90-8109-ce8517823f23: g01, g19).
    Path { parts: Vec<String>, trailing: bool },
    /// A `./` path the comparator does not let stay inside the marketplace's folder: one with a
    /// drive or, on Windows, with a ':', or with a part of only dots and spaces that starts with a dot, even where it would
    /// stay inside (evidence 23f61f70-2f68-4074-b55f-cbc682e4957f: e28, f04;
    /// 1f29efce-6959-4b90-8109-ce8517823f23: g03, g04, g05).
    Outside,
    /// A command that makes the plugin's folder and prints its path.
    Command(CommandSource),
    /// A source Ryuzi does not fetch (ADR 0046): a package or a repository.
    Elsewhere,
    /// An entry the schema refuses, with its words.
    Invalid(String),
}

/// Why the comparator refuses a bare source name.
const BARE: &str = "Bare source names resolve under metadata.pluginRoot, which this marketplace \
                    does not set (or sets to a path outside the marketplace root). Use a \
                    \"./relative/path\" source, or set metadata.pluginRoot to allow bare names.";

/// The plugin entries of `manifest`: an entry without a name the schema accepts is left out
/// (c34, c37); a bare source name is looked up under `metadata.pluginRoot` (d01, d04).
pub fn entries(manifest: &Value) -> Vec<Entry> {
    let root = manifest
        .get("metadata")
        .and_then(|metadata| plugin_root(metadata.get("pluginRoot")?.as_str()?));
    let Some(plugins) = manifest.get("plugins").and_then(Value::as_array) else {
        return Vec::new();
    };
    plugins
        .iter()
        .filter_map(|entry| {
            let name = entry.get("name")?.as_str()?;
            let version = entry.get("version").and_then(Value::as_str);
            name::is_plugin_name(name).then(|| Entry {
                name: name.to_owned(),
                source: entry_source(entry.get("source"), root.as_deref()),
                version: version
                    .filter(|version| !version.is_empty())
                    .map(str::to_owned),
            })
        })
        .collect()
}

/// `metadata.pluginRoot` as a relative folder of the marketplace: `.` for the marketplace's own;
/// `None` for one that is not a plain relative path.
fn plugin_root(root: &str) -> Option<String> {
    if root.is_empty() || root.starts_with('/') || root.contains(['\\', ':']) {
        return None;
    }
    let trimmed = root
        .strip_prefix("./")
        .unwrap_or(root)
        .trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "." {
        return Some(".".to_owned());
    }
    let plain = trimmed
        .split('/')
        .all(|part| !matches!(part, "" | "." | ".."));
    plain.then(|| trimmed.to_owned())
}

/// A source that is a bare name: an ASCII letter or digit, then letters, digits, '-', '.' and '_',
/// without "..".
fn is_bare(source: &str) -> bool {
    name::is_id_part(source) && !source.contains("..")
}

fn entry_source(source: Option<&Value>, root: Option<&str>) -> EntrySource {
    let path = match source {
        None => return EntrySource::Invalid("source: Invalid input".to_owned()),
        Some(Value::String(path)) => path.as_str(),
        Some(Value::Object(source)) if source.get("source") == Some(&"command".into()) => {
            return match CommandSource::read(source) {
                Ok(source) => EntrySource::Command(source),
                Err(issues) => EntrySource::Invalid(issues),
            };
        }
        Some(_) => return EntrySource::Elsewhere,
    };
    let path = match (is_bare(path), root) {
        (true, Some(".")) => format!("./{path}"),
        (true, Some(root)) => format!("./{root}/{path}"),
        (true, None) => return EntrySource::Invalid(BARE.to_owned()),
        (false, _) if path == "." => "./".to_owned(),
        (false, _) => path.to_owned(),
    };
    let Some(relative) = path.strip_prefix("./") else {
        return EntrySource::Invalid("source: Invalid string: must start with \"./\"".to_owned());
    };
    // The comparator drops every separator after the leading dot, then refuses a path with a
    // drive and any part of dots, and keeps '\' as a separator (evidence
    // 23f61f70-2f68-4074-b55f-cbc682e4957f: e28, e30, f04, f05;
    // 1f29efce-6959-4b90-8109-ce8517823f23: g02 to g09).
    let relative = relative.trim_start_matches(SEPARATORS);
    let mut drive = relative.chars();
    let drive = drive.next().is_some_and(|c| c.is_ascii_alphabetic())
        && drive.next() == Some(':')
        && drive.next().is_some_and(|c| SEPARATORS.contains(&c));
    let dots = |part: &str| part.starts_with('.') && part.chars().all(|c| matches!(c, '.' | ' '));
    // On Windows a ':' names no folder, and no path with one is looked for
    // (fixtures/extensions/plugin-marketplace-entry-paths-print.json, sf-colon and dj-drive-colon).
    let stream = cfg!(windows) && relative.contains(':');
    if drive || stream || relative.split(SEPARATORS).any(dots) {
        return EntrySource::Outside;
    }
    let parts: Vec<String> = relative
        .split(SEPARATORS)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
    let trailing = !parts.is_empty() && relative.ends_with(SEPARATORS);
    EntrySource::Path { parts, trailing }
}

/// The characters that separate the parts of an entry's path.
const SEPARATORS: [char; 2] = ['/', '\\'];

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn manifest(name: Value) -> Value {
        json!({"name": name, "owner": {"name": "o"}, "plugins": []})
    }

    /// Groups c and d: the schema's issues as the comparator's add reported them.
    #[test]
    fn the_schema_names_each_issue_by_its_path() {
        assert_eq!(issues(&manifest(json!("c10-market"))), Vec::<String>::new());
        assert_eq!(
            issues(&manifest(json!(5))),
            ["name: Invalid input: expected string, received number"]
        );
        assert_eq!(
            issues(&json!({"owner": {"name": "o"}, "plugins": []})),
            ["name: Invalid input: expected string, received undefined"]
        );
        assert_eq!(
            issues(&json!({"name": "m", "plugins": []})),
            ["owner: Invalid input: expected object, received undefined"]
        );
        assert_eq!(
            issues(&json!({"name": "m", "owner": {}, "plugins": []})),
            ["owner.name: Invalid input: expected string, received undefined"]
        );
        assert_eq!(
            issues(&json!({"name": "m", "owner": {"name": "o"}})),
            ["plugins: Invalid input: expected array, received undefined"]
        );
        assert_eq!(
            issues(&json!({"name": "m", "owner": {"name": "o"}, "plugins": {}})),
            ["plugins: Invalid input: expected array, received object"]
        );
        assert_eq!(
            issues(&manifest(json!("claude official"))),
            [
                "name: Marketplace name cannot contain spaces. Use kebab-case (e.g., \
                 \"my-marketplace\")",
                "name: Marketplace name impersonates an official Anthropic/Claude marketplace",
            ]
        );
        assert_eq!(
            issues(&json!([])),
            [": Invalid input: expected object, received array"]
        );
    }

    /// A static reading of the schema's other members.
    #[test]
    fn the_optional_members_have_their_types() {
        let found = issues(&json!({
            "$schema": 1, "name": "m", "version": null, "owner": {"name": "", "email": 2},
            "plugins": [], "forceRemoveDeletedPlugins": "yes", "metadata": {"pluginRoot": 3},
            "allowCrossMarketplaceDependenciesOn": ["a", 4]
        }));
        assert_eq!(
            found,
            [
                "$schema: Invalid input: expected string, received number",
                "version: Invalid input: expected string, received null",
                "owner.name: Author name cannot be empty",
                "owner.email: Invalid input: expected string, received number",
                "forceRemoveDeletedPlugins: Invalid input: expected boolean, received string",
                "metadata.pluginRoot: Invalid input: expected string, received number",
                "allowCrossMarketplaceDependenciesOn.1: Invalid input: expected string, received \
                 number",
            ]
        );
    }

    #[test]
    fn entries_without_a_valid_name_are_left_out() {
        let manifest = json!({"plugins": [
            {"name": "c10 plugin", "source": "./a"},
            {"name": "", "source": "./b"},
            {"source": "./c"},
            "d",
            {"name": "c10-plugin", "source": "./plugins/c10-plugin"},
        ]});
        assert_eq!(
            entries(&manifest),
            [Entry {
                name: "c10-plugin".into(),
                source: EntrySource::Path {
                    parts: vec!["plugins".into(), "c10-plugin".into()],
                    trailing: false,
                },
                version: None,
            }]
        );
    }

    /// Evidence 1f29efce-6959-4b90-8109-ce8517823f23, g10 and g11: an entry's version that is a
    /// string other than "".
    #[test]
    fn an_entry_may_name_its_version() {
        let manifest = json!({"plugins": [
            {"name": "a", "source": "./a", "version": "0.0.3"},
            {"name": "b", "source": "./b", "version": ""},
            {"name": "c", "source": "./c", "version": 3},
        ]});
        let versions: Vec<_> = entries(&manifest)
            .into_iter()
            .map(|entry| entry.version)
            .collect();
        assert_eq!(versions, [Some("0.0.3".to_owned()), None, None]);
    }

    /// Group d: d01 to d04, and c36; evidence 23f61f70-2f68-4074-b55f-cbc682e4957f: e27 to e31,
    /// f04, f05; evidence 1f29efce-6959-4b90-8109-ce8517823f23: g01 to g09.
    #[test]
    fn an_entry_source_is_a_path_inside_the_marketplace() {
        let source = |source: Value, root: Option<&str>| {
            let manifest = json!({
                "metadata": {"pluginRoot": root},
                "plugins": [{"name": "p", "source": source}],
            });
            entries(&manifest).remove(0).source
        };
        let path = |parts: &[&str], trailing: bool| EntrySource::Path {
            parts: parts.iter().map(|p| p.to_string()).collect(),
            trailing,
        };
        assert_eq!(source(json!("./a/b"), None), path(&["a", "b"], false));
        assert_eq!(source(json!("."), None), path(&[], false));
        assert_eq!(source(json!("./"), None), path(&[], false));
        assert_eq!(source(json!("./a/b/"), None), path(&["a", "b"], true));
        assert_eq!(source(json!("./a\\b"), None), path(&["a", "b"], false));
        assert_eq!(source(json!("./\\a\\b"), None), path(&["a", "b"], false));
        assert_eq!(source(json!(".//a//b"), None), path(&["a", "b"], false));
        assert_eq!(source(json!("./a..b"), None), path(&["a..b"], false));
        assert_eq!(source(json!("./a/.b"), None), path(&["a", ".b"], false));
        for colon in ["a:b", "C:"] {
            let expected = match cfg!(windows) {
                true => EntrySource::Outside,
                false => path(&[colon], false),
            };
            assert_eq!(source(json!(format!("./{colon}")), None), expected);
        }
        for outside in [
            "./a/../b",
            "./a/./b",
            "./a/.",
            "./a/...",
            "./a/. ./b",
            "./..",
            "./../outside",
            "./C:/x",
            "./C:\\x",
        ] {
            assert_eq!(
                source(json!(outside), None),
                EntrySource::Outside,
                "{outside}"
            );
        }
        assert_eq!(
            source(json!(".\\a"), None),
            EntrySource::Invalid("source: Invalid string: must start with \"./\"".into())
        );
        assert_eq!(
            source(json!("p"), Some("./plugins")),
            path(&["plugins", "p"], false)
        );
        assert_eq!(source(json!("p"), Some("./")), path(&["p"], false));
        assert_eq!(source(json!("p"), None), EntrySource::Invalid(BARE.into()));
        assert_eq!(
            source(json!("p"), Some("../x")),
            EntrySource::Invalid(BARE.into())
        );
        assert_eq!(
            source(json!("../outside"), None),
            EntrySource::Invalid("source: Invalid string: must start with \"./\"".into())
        );
        assert_eq!(
            source(json!({"source": "github", "repo": "o/r"}), None),
            EntrySource::Elsewhere
        );
        let manifest = json!({"plugins": [{"name": "p"}]});
        assert_eq!(
            entries(&manifest)[0].source,
            EntrySource::Invalid("source: Invalid input".into())
        );
    }
}
