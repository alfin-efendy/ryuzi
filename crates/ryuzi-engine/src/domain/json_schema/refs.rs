//! Where a `$ref` of a schema leads, as the comparator's validator resolves it (chunk-ketkdk7y.js
//! `Ie`, `re` and `$ref`): the `$id`s of the schema name its parts, a reference is read from the
//! `$id` around it and draft 7's metaschema is known without being given
//! (fixtures/background/workflow-schema-print.json, schemas and answers).

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use serde_json::{json, Value};

use super::ruled;

const DRAFT_ID: &str = "http://json-schema.org/draft-07/schema";

/// The comparator's draft 7 metaschema (chunk-ketkdk7y.js `kn`).
static DRAFT: LazyLock<Value> = LazyLock::new(draft);

/// The keys of a pointer after which a `$id` does not move where references are read from.
const NAMES: [&str; 5] = [
    "properties",
    "patternProperties",
    "enum",
    "dependencies",
    "definitions",
];

/// Why a reference leads nowhere.
#[derive(Debug, PartialEq)]
pub(super) enum Lost {
    /// Nothing is there.
    Unknown,
    /// It leads to references that lead back to it.
    Endless,
}

/// The parts of one schema that a reference can name.
pub(super) struct Refs<'a> {
    root: &'a Value,
    /// The root's `$id`, empty without one.
    base: String,
    /// The sub-schemas that have an `$id`, by it.
    ids: HashMap<String, &'a Value>,
}

impl<'a> Refs<'a> {
    /// Reads the `$id`s of `root`. The second value is the validator's words for one `$id` of
    /// two schemas, which leaves the parts read before it.
    pub(super) fn of(root: &'a Value) -> (Refs<'a>, Result<(), String>) {
        let id = root.get("$id").and_then(Value::as_str).unwrap_or_default();
        let mut refs = Refs {
            root,
            base: trimmed(id).to_owned(),
            ids: HashMap::new(),
        };
        let base = refs.base.clone();
        let read = refs.read(root, &base);
        (refs, read)
    }

    /// Where references of the root are read from, empty without an `$id`.
    pub(super) fn base(&self) -> &str {
        &self.base
    }

    fn read(&mut self, schema: &'a Value, base: &str) -> Result<(), String> {
        let Value::Object(members) = schema else {
            return Ok(());
        };
        let subs = members
            .iter()
            .flat_map(|(key, value)| match (key.as_str(), value) {
                ("items" | "allOf" | "anyOf" | "oneOf", Value::Array(subs)) => {
                    subs.iter().collect()
                }
                (
                    "$defs" | "definitions" | "dependencies" | "properties" | "patternProperties",
                    Value::Object(named),
                ) => named.values().collect(),
                ("const" | "default" | "enum" | "required", _) => Vec::new(),
                _ => vec![value],
            });
        for sub in subs {
            let Some(id) = sub.get("$id").and_then(Value::as_str) else {
                self.read(sub, base)?;
                continue;
            };
            let id = join(base, id);
            if self
                .ids
                .insert(id.clone(), sub)
                .is_some_and(|old| old != sub)
            {
                return Err(format!(
                    r#"reference "{id}" resolves to more than one schema"#
                ));
            }
            self.read(sub, &id)?;
        }
        Ok(())
    }

    /// The schema `reference` names when it is read from `base`, and where that schema's own
    /// references are read from. A schema that is a reference alone is followed on.
    pub(super) fn find(&self, reference: &str, base: &str) -> Result<(&'a Value, String), Lost> {
        let mut uri = join(base, reference);
        let mut seen = HashSet::new();
        // Where nothing is past a reference, the reference itself is what was found.
        let mut found = None;
        loop {
            if !seen.insert(uri.clone()) {
                return Err(Lost::Endless);
            }
            let Some((schema, base)) = self.named(&uri) else {
                return found.ok_or(Lost::Unknown);
            };
            let alone = schema.as_object().filter(|members| {
                !members
                    .keys()
                    .any(|keyword| keyword != "$ref" && ruled(keyword))
            });
            match alone.and_then(|members| members.get("$ref")?.as_str()) {
                Some(next) => uri = join(&base, next),
                None => return Ok((schema, base)),
            }
            found = Some((schema, base));
        }
    }

    fn named(&self, uri: &str) -> Option<(&'a Value, String)> {
        if uri == self.base {
            return Some((self.root, self.base.clone()));
        }
        if let Some(schema) = self.ids.get(uri) {
            return Some((schema, uri.to_owned()));
        }
        let (resource, fragment) = uri.split_once('#').unwrap_or((uri, ""));
        let (mut schema, mut base): (&'a Value, String) = if resource == self.base {
            (self.root, self.base.clone())
        } else if let Some(schema) = self.ids.get(resource) {
            (schema, resource.to_owned())
        } else if resource == DRAFT_ID || resource == "http://json-schema.org/schema" {
            (LazyLock::force(&DRAFT), DRAFT_ID.to_owned())
        } else {
            return None;
        };
        if fragment.is_empty() {
            return Some((schema, base));
        }
        for segment in fragment.strip_prefix('/')?.split('/') {
            let name = decoded(segment)?.replace("~1", "/").replace("~0", "~");
            schema = match schema {
                Value::Object(members) => members.get(&name)?,
                Value::Array(items) => items.get(name.parse::<usize>().ok()?)?,
                _ => return None,
            };
            if let Some(id) = schema.get("$id").and_then(Value::as_str) {
                if !NAMES.contains(&segment) {
                    base = join(&base, id);
                }
            }
        }
        Some((schema, base))
    }
}

/// `uri` without an empty fragment.
fn trimmed(uri: &str) -> &str {
    let uri = uri.strip_suffix("#/").unwrap_or(uri);
    uri.strip_suffix('#').unwrap_or(uri)
}

/// `reference` as it is read from `base`, without an empty fragment.
pub(super) fn join(base: &str, reference: &str) -> String {
    let resource = base.split_once('#').map_or(base, |(resource, _)| resource);
    let scheme = reference.split_once(':').is_some_and(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c))
    });
    let joined = match resource.find("://") {
        _ if scheme => reference.to_owned(),
        _ if reference.is_empty() => resource.to_owned(),
        _ if reference.starts_with('#') => format!("{resource}{reference}"),
        Some(colon) if reference.starts_with("//") => {
            format!("{}{reference}", &resource[..=colon])
        }
        Some(colon) => {
            let host = colon + "://".len();
            let path = resource[host..]
                .find('/')
                .map_or(resource.len(), |at| host + at);
            let (host, path) = resource.split_at(path);
            let folder = &path[..path.rfind('/').map_or(0, |at| at + 1)];
            let folder = if folder.is_empty() { "/" } else { folder };
            match reference.starts_with('/') {
                true => format!("{host}{reference}"),
                false => format!("{host}{}", dotless(&format!("{folder}{reference}"))),
            }
        }
        None => reference.to_owned(),
    };
    trimmed(&joined).to_owned()
}

/// The absolute path `path` with its `.` and `..` segments applied.
fn dotless(path: &str) -> String {
    let (path, fragment) = match path.find('#') {
        Some(at) => path.split_at(at),
        None => (path, ""),
    };
    let mut kept: Vec<&str> = Vec::new();
    for segment in path.split('/').skip(1) {
        match segment {
            "." => {}
            ".." => drop(kept.pop()),
            segment => kept.push(segment),
        }
    }
    format!("/{}{fragment}", kept.join("/"))
}

/// `text` with its percent escapes read, if they are all well formed.
fn decoded(text: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        rest = after;
        if *first != b'%' {
            bytes.push(*first);
            continue;
        }
        let hex = std::str::from_utf8(after.get(..2)?).ok()?;
        bytes.push(u8::from_str_radix(hex, 16).ok()?);
        rest = &after[2..];
    }
    String::from_utf8(bytes).ok()
}

fn draft() -> Value {
    let of = |name: &str| json!({ "$ref": format!("#/definitions/{name}") });
    let (itself, list) = (json!({"$ref": "#"}), of("schemaArray"));
    let (count, from_zero) = (of("nonNegativeInteger"), of("nonNegativeIntegerDefault0"));
    let (strings, kinds) = (of("stringArray"), of("simpleTypes"));
    let text = json!({"type": "string"});
    let number = json!({"type": "number"});
    let flag = json!({"type": "boolean", "default": false});
    let named = json!({"type": "object", "additionalProperties": itself, "default": {}});
    let several = |items: &Value| json!({"type": "array", "items": items, "uniqueItems": true});
    let mut enumerated = several(&json!(true));
    enumerated["minItems"] = json!(1);
    let mut listed = several(&kinds);
    listed["minItems"] = json!(1);
    let mut patterns = named.clone();
    patterns["propertyNames"] = json!({"format": "regex"});
    let mut defaulted = several(&text);
    defaulted["default"] = json!([]);
    let definitions = json!({
        "schemaArray": {"type": "array", "minItems": 1, "items": itself},
        "nonNegativeInteger": {"type": "integer", "minimum": 0},
        "nonNegativeIntegerDefault0": {"allOf": [count, {"default": 0}]},
        "simpleTypes": {"enum": ["array", "boolean", "integer", "null", "number", "object",
            "string"]},
        "stringArray": defaulted,
    });
    let annotations = json!({
        "$id": {"type": "string", "format": "uri-reference"},
        "$schema": {"type": "string", "format": "uri"},
        "$ref": {"type": "string", "format": "uri-reference"},
        "$comment": text,
        "title": text,
        "description": text,
        "default": true,
        "readOnly": flag,
        "examples": {"type": "array", "items": true},
    });
    let limits = json!({
        "multipleOf": {"type": "number", "exclusiveMinimum": 0},
        "maximum": number,
        "exclusiveMaximum": number,
        "minimum": number,
        "exclusiveMinimum": number,
        "maxLength": count,
        "minLength": from_zero,
        "pattern": {"type": "string", "format": "regex"},
    });
    let containers = json!({
        "additionalItems": itself,
        "items": {"anyOf": [itself, list], "default": true},
        "maxItems": count,
        "minItems": from_zero,
        "uniqueItems": flag,
        "contains": itself,
        "maxProperties": count,
        "minProperties": from_zero,
        "required": strings,
        "additionalProperties": itself,
        "definitions": named,
        "properties": named,
        "patternProperties": patterns,
        "dependencies": {"type": "object",
            "additionalProperties": {"anyOf": [itself, strings]}},
        "propertyNames": itself,
    });
    let applied = json!({
        "const": true,
        "enum": enumerated,
        "type": {"anyOf": [kinds, listed]},
        "format": text,
        "contentMediaType": text,
        "contentEncoding": text,
        "if": itself,
        "then": itself,
        "else": itself,
        "allOf": list,
        "anyOf": list,
        "oneOf": list,
        "not": itself,
    });
    let mut properties = serde_json::Map::new();
    for group in [annotations, limits, containers, applied] {
        if let Value::Object(group) = group {
            properties.extend(group);
        }
    }
    json!({
        "$schema": format!("{DRAFT_ID}#"),
        "$id": format!("{DRAFT_ID}#"),
        "definitions": definitions,
        "type": ["object", "boolean"],
        "properties": properties,
        "default": true,
    })
}
