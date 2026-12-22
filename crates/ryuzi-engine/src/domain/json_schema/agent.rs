//! The check of the `schema` of a workflow script's agent() call, before the agent starts
//! (fixtures/background/workflow-schema-print.json, malformed): it must be a valid JSON Schema
//! (the keywords' shapes and what the validator's strict mode refuses, in the words of the
//! comparator's validator; the first failure is named, where the comparator lists every wrong
//! shape), and some tool input must be able to satisfy it. The second check looks at the root's
//! type and, along its properties and items, at a required member no object may hold, at an enum
//! or a const of another type and at bounds that cross (chunk-wvbg23tp.js `z`, `T`, `ce` and
//! `de`). It does not follow a `$ref`.

use std::collections::HashSet;

use serde_json::{json, Map, Value};

use super::{check_types, ARRAY, NUMBER, OBJECT, STRING};

/// Why a workflow agent's schema is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// It is not a valid JSON Schema: the validator's words.
    Invalid(String),
    /// No tool input can satisfy it: what conflicts and where.
    Unusable(String),
}

/// The keywords the comparator's validator knows beside those of one type (chunk-ketkdk7y.js `Tn`,
/// `vn`, `rn` and `un`).
const KEYWORDS: &[&str] = &[
    "$async",
    "$comment",
    "$defs",
    "$id",
    "$ref",
    "$schema",
    "$vocabulary",
    "allOf",
    "anyOf",
    "const",
    "contentEncoding",
    "contentMediaType",
    "contentSchema",
    "default",
    "definitions",
    "deprecated",
    "description",
    "else",
    "enum",
    "examples",
    "if",
    "not",
    "nullable",
    "oneOf",
    "readOnly",
    "then",
    "title",
    "type",
    "writeOnly",
];

/// Those of them it does not act on: a schema of these alone admits every value (`Tn`).
const ANNOTATIONS: &[&str] = &[
    "$async",
    "$defs",
    "$id",
    "$schema",
    "$vocabulary",
    "contentEncoding",
    "contentMediaType",
    "contentSchema",
    "default",
    "definitions",
    "deprecated",
    "description",
    "examples",
    "readOnly",
    "title",
    "writeOnly",
];

/// The `$schema` values it knows, without a closing `#`: draft 7, or none.
const DRAFTS: [&str; 3] = [
    "",
    "http://json-schema.org/draft-07/schema",
    "http://json-schema.org/schema",
];

/// The most values a schema holds, itself among them (chunk-wvbg23tp.js `q8a`).
const VALUES: usize = 100_000;

/// How deep the search for a sub-schema that admits no value goes (chunk-wvbg23tp.js `ue`).
const DEPTH: usize = 32;

/// Why `schema` cannot be the input schema of an agent's StructuredOutput tool, if it cannot.
pub fn check_agent_schema(schema: &Value) -> Result<(), Fault> {
    let Value::Object(root) = schema else {
        return Err(Fault::Invalid("data must be object,boolean".into()));
    };
    if count(schema) > VALUES {
        return Err(Fault::Invalid("schema too large".into()));
    }
    let falsy = [json!(null), json!(false), json!(0), json!("")];
    if (root.get("$async")).is_some_and(|marked| !falsy.contains(marked)) {
        return Err(Fault::Invalid("$async schemas are not supported".into()));
    }
    if let Some(draft) = root.get("$schema") {
        let Some(name) = draft.as_str() else {
            return Err(Fault::Invalid("$schema must be a string".into()));
        };
        if !DRAFTS.contains(&name.strip_suffix('#').unwrap_or(name)) {
            let detail = format!(r#"no schema with key or ref "{name}""#);
            return Err(Fault::Invalid(detail));
        }
    }
    // Its warnings are the validator's log, not a refusal.
    // Draft 7 has no `$defs`: a definition there is looked at when a `$ref` leads to it.
    let mut plain = root.clone();
    plain.remove("$defs");
    check_types(&Value::Object(plain)).map_err(Fault::Invalid)?;
    shapes(schema, "data").map_err(Fault::Invalid)?;
    strict(schema, schema, &mut HashSet::new()).map_err(Fault::Invalid)?;
    if root.get("type").and_then(Value::as_str) != Some("object") {
        return Err(Fault::Unusable(
            r#"the root schema must declare type "object": a tool's input is an object, so wrap an array or a primitive in an object property"#
                .into(),
        ));
    }
    admits(schema, "", true, DEPTH).map_err(|(whole, conflict)| {
        let scope = match whole {
            true => "no output can satisfy this schema",
            false => "one property or item sub-schema admits no value",
        };
        Fault::Unusable(format!("{scope}: {conflict}"))
    })
}

/// How many values `value` holds, itself among them.
fn count(value: &Value) -> usize {
    1 + match value {
        Value::Array(items) => items.iter().map(count).sum::<usize>(),
        Value::Object(members) => members.values().map(count).sum(),
        _ => 0,
    }
}

/// Refuses a keyword whose value has another shape than JSON Schema gives it, in the validator's
/// words, the keyword named by its path `at`.
fn shapes(schema: &Value, at: &str) -> Result<(), String> {
    let members = match schema {
        Value::Object(members) => members,
        Value::Bool(_) => return Ok(()),
        _ => return Err(format!("{at} must be object,boolean")),
    };
    for (keyword, value) in members {
        let at = format!("{at}/{keyword}");
        match keyword.as_str() {
            "properties" | "patternProperties" | "definitions" => {
                let Value::Object(named) = value else {
                    return Err(format!("{at} must be object"));
                };
                for (name, sub) in named {
                    shapes(sub, &format!("{at}/{name}"))?;
                }
            }
            "additionalProperties"
            | "additionalItems"
            | "contains"
            | "propertyNames"
            | "not"
            | "if"
            | "then"
            | "else" => shapes(value, &at)?,
            "items" => match value {
                Value::Array(items) => each(items, &at)?,
                _ => shapes(value, &at)?,
            },
            "allOf" | "anyOf" | "oneOf" => match value {
                Value::Array(branches) if !branches.is_empty() => each(branches, &at)?,
                Value::Array(_) => return Err(format!("{at} must NOT have fewer than 1 items")),
                _ => return Err(format!("{at} must be array")),
            },
            "required" => {
                let Value::Array(names) = value else {
                    return Err(format!("{at} must be array"));
                };
                if let Some(other) = names.iter().position(|name| !name.is_string()) {
                    return Err(format!("{at}/{other} must be string"));
                }
                distinct(names, json!({"items": {"type": "string"}}), &at)?;
            }
            "type" => {
                // A type is one name or a list of them: the check tells why it is neither.
                if let Value::Array(names) = value {
                    distinct(names, json!({}), &at).map_err(|twice| {
                        format!(
                            "{at} must be equal to one of the allowed values, {twice}, \
                             {at} must match a schema in anyOf"
                        )
                    })?;
                }
            }
            "enum" => match value {
                Value::Array(values) if values.is_empty() => {
                    return Err(format!("{at} must NOT have fewer than 1 items"))
                }
                Value::Array(values) => distinct(values, json!({}), &at)?,
                _ => return Err(format!("{at} must be array")),
            },
            "dependencies" => {
                let Value::Object(named) = value else {
                    return Err(format!("{at} must be object"));
                };
                for (name, sub) in named.iter().filter(|(_, sub)| !sub.is_array()) {
                    shapes(sub, &format!("{at}/{name}"))?;
                }
            }
            "examples" if !value.is_array() => return Err(format!("{at} must be array")),
            "uniqueItems" | "readOnly" if !value.is_boolean() => {
                return Err(format!("{at} must be boolean"))
            }
            "pattern" | "format" | "title" | "description" | "$id" | "$ref" | "$comment"
            | "contentMediaType" | "contentEncoding"
                if !value.is_string() =>
            {
                return Err(format!("{at} must be string"))
            }
            "minimum" | "maximum" | "exclusiveMinimum" | "exclusiveMaximum" | "multipleOf"
                if !value.is_number() =>
            {
                return Err(format!("{at} must be number"))
            }
            "multipleOf" if value.as_f64().is_some_and(|step| step <= 0.0) => {
                return Err(format!("{at} must be > 0"))
            }
            "minLength" | "maxLength" | "minItems" | "maxItems" | "minProperties"
            | "maxProperties" => {
                let number = value.as_f64().filter(|number| number.fract() == 0.0);
                let Some(number) = number else {
                    return Err(format!("{at} must be integer"));
                };
                if number < 0.0 {
                    return Err(format!("{at} must be >= 0"));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn each(schemas: &[Value], at: &str) -> Result<(), String> {
    for (i, sub) in schemas.iter().enumerate() {
        shapes(sub, &format!("{at}/{i}"))?;
    }
    Ok(())
}

/// Refuses equal items of the list at `at`, which the metaschema describes as `list`.
fn distinct(items: &[Value], list: Value, at: &str) -> Result<(), String> {
    let list = list.as_object().cloned().unwrap_or_default();
    match super::duplicate(&list, items) {
        Some((first, second)) => Err(format!(
            "{at} must NOT have duplicate items (items ## {first} and {second} are identical)"
        )),
        None => Ok(()),
    }
}

/// Whether the validator passes over `schema`, which admits every value (chunk-ketkdk7y.js `S`).
fn idle(schema: &Value) -> bool {
    match schema {
        Value::Object(members) => members
            .keys()
            .all(|key| ANNOTATIONS.contains(&key.as_str())),
        other => *other == Value::Bool(true),
    }
}

/// Whether an object inside `value` has an `$id`, from which the references in it are read.
fn rebased(value: &Value) -> bool {
    let inside = |sub: &Value| sub.get("$id").is_some_and(Value::is_string) || rebased(sub);
    match value {
        Value::Array(items) => items.iter().any(inside),
        Value::Object(members) => members.values().any(inside),
        _ => false,
    }
}

/// Refuses a keyword the comparator's validator does not know.
fn known(schema: &Value) -> Result<(), String> {
    let known = |keyword: &str| {
        let mut known = [KEYWORDS, NUMBER, STRING, ARRAY, OBJECT].into_iter();
        known.any(|keywords| keywords.contains(&keyword))
    };
    let mut keywords = schema.as_object().into_iter().flat_map(Map::keys);
    match keywords.find(|keyword| !known(keyword)) {
        Some(keyword) => Err(format!(r#"strict mode: unknown keyword: "{keyword}""#)),
        None => Ok(()),
    }
}

/// Refuses what the comparator's validator refuses in its strict mode as it prepares `schema`, a
/// schema applied somewhere in `root`: a keyword it does not know, a keyword without the one it
/// needs, and a `$ref` to nothing (chunk-ketkdk7y.js `Se`, `N`, `Te` and `$ref`). A definition is
/// looked at when a `$ref` leads to it, once (`seen`).
fn strict<'a>(
    schema: &'a Value,
    root: &'a Value,
    seen: &mut HashSet<&'a str>,
) -> Result<(), String> {
    let Value::Object(members) = schema else {
        return Ok(());
    };
    let has = |keyword: &str| members.contains_key(keyword);
    if has("id") {
        return Err(r#"NOT SUPPORTED: keyword "id", use "$id" for schema ID"#.into());
    }
    known(schema)?;
    let types = super::types(members.get("type"));
    match members.get("nullable") {
        Some(Value::Bool(false)) if types.contains(&"null") => {
            return Err("type: null contradicts nullable: false".into())
        }
        Some(_) if types.is_empty() => {
            return Err(r#""nullable" cannot be used without "type""#.into())
        }
        _ => {}
    }
    if has("if") && !has("then") && !has("else") {
        return Err(r#"strict mode: "if" without "then" and "else" is ignored"#.into());
    }
    if let Some(branch) = (["then", "else"].iter()).find(|branch| has(branch) && !has("if")) {
        return Err(format!(
            r#"strict mode: "{branch}" without "if" is ignored"#
        ));
    }
    if has("additionalItems") && !members.get("items").is_some_and(Value::is_array) {
        return Err(
            r#"strict mode: "additionalItems" is ignored when "items" is not an array of schemas"#
                .into(),
        );
    }
    if let Some(Value::String(reference)) = members.get("$ref") {
        // Only a plain pointer into the schema is followed.
        let pointer = reference.strip_prefix('#').filter(|pointer| {
            pointer.starts_with('/') && *pointer != "/" && !pointer.contains('%')
        });
        let pointer = pointer.filter(|_| !rebased(root) && seen.insert(reference));
        if let Some(pointer) = pointer {
            let Some(target) = root.pointer(pointer) else {
                let base = root.get("$id").and_then(Value::as_str).unwrap_or_default();
                return Err(format!(
                    "can't resolve reference {reference} from id {}#",
                    base.trim_end_matches('#')
                ));
            };
            if pointer.starts_with("/$defs/") {
                check_types(target)?;
                shapes(target, &format!("data{pointer}"))?;
            }
            strict(target, root, seen)?;
        }
    }
    let mut branches = ["then", "else"]
        .into_iter()
        .filter_map(|key| members.get(key));
    let unread = branches.all(idle);
    for (keyword, value) in members {
        match (keyword.as_str(), value) {
            ("properties" | "patternProperties" | "dependencies", Value::Object(named)) => {
                for sub in named.values() {
                    strict(sub, root, seen)?;
                }
            }
            // One branch that admits every value leaves the others unread.
            ("anyOf", Value::Array(subs)) if subs.iter().any(idle) => {
                for sub in subs.iter().take_while(|sub| !idle(sub)) {
                    known(sub)?;
                }
            }
            ("if", _) if unread => {}
            ("allOf" | "anyOf" | "oneOf" | "items", Value::Array(subs)) => {
                for sub in subs {
                    strict(sub, root, seen)?;
                }
            }
            (
                "additionalProperties"
                | "additionalItems"
                | "items"
                | "contains"
                | "propertyNames"
                | "not"
                | "if"
                | "then"
                | "else",
                sub,
            ) => strict(sub, root, seen)?,
            _ => {}
        }
    }
    Ok(())
}

/// Refuses the first sub-schema at or below `schema`, at the JSON pointer `path`, that no value
/// satisfies: whether every output fails on it (`whole`: it is the root or a chain of required
/// properties), and what conflicts.
fn admits(schema: &Value, path: &str, whole: bool, depth: usize) -> Result<(), (bool, String)> {
    let Value::Object(members) = schema else {
        return Ok(());
    };
    if depth == 0 || members.contains_key("$ref") {
        return Ok(());
    }
    let types = declared(members);
    let types = types.as_deref();
    if let Some(conflict) = conflict(members, types) {
        let place = match path {
            "" => "the root object".to_owned(),
            path => format!("the sub-schema at {path}"),
        };
        return Err((whole, format!("{place} {conflict}")));
    }
    let may_be = |kind: &str| types.is_none_or(|types| types.contains(&kind));
    if let (true, Some(Value::Object(properties))) = (may_be("object"), members.get("properties")) {
        let required = names(members);
        let object = only(types, "object");
        for (name, sub) in properties {
            let pointer = super::pointer(&format!("{path}/properties"), name);
            let whole = whole && object && required.contains(&name.as_str());
            admits(sub, &pointer, whole, depth - 1)?;
        }
    }
    match members.get("items") {
        Some(items) if may_be("array") => admits(items, &format!("{path}/items"), false, depth - 1),
        _ => Ok(()),
    }
}

/// The types the schema declares, `null` among them when it is nullable.
fn declared(members: &Map<String, Value>) -> Option<Vec<&str>> {
    let mut types = super::types(members.get("type"));
    if types.is_empty() {
        return None;
    }
    if members.get("nullable") == Some(&Value::Bool(true)) && !types.contains(&"null") {
        types.push("null");
    }
    Some(types)
}

/// Whether `kind` is the one type declared.
fn only(types: Option<&[&str]>, kind: &str) -> bool {
    types.is_some_and(|types| types.len() == 1 && types[0] == kind)
}

fn names(members: &Map<String, Value>) -> Vec<&str> {
    let required = members.get("required").and_then(Value::as_array);
    required
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// What of the schema's own keywords no value can satisfy at once, if anything.
fn conflict(members: &Map<String, Value>, types: Option<&[&str]>) -> Option<String> {
    if only(types, "object")
        && members.get("additionalProperties") == Some(&Value::Bool(false))
        && !members.contains_key("patternProperties")
    {
        let properties = members.get("properties").and_then(Value::as_object);
        let undeclared = names(members)
            .into_iter()
            .find(|name| !properties.is_some_and(|properties| properties.contains_key(*name)));
        if let Some(name) = undeclared {
            return Some(format!(
                r#"requires "{name}", which its properties do not declare while additionalProperties is false: declare the property or take it out of required"#
            ));
        }
    }
    let typed =
        |value: &Value| types.is_none_or(|types| types.iter().any(|kind| super::is(value, kind)));
    let admitted = members.get("enum").and_then(Value::as_array);
    let admitted = admitted.filter(|values| !values.is_empty());
    if admitted.is_some_and(|values| !values.iter().any(typed)) {
        return Some("has an enum none of whose values has its type".into());
    }
    if let Some(constant) = members.get("const") {
        if !typed(constant) {
            return Some("has a const that does not have its type".into());
        }
        let plain = !constant.is_array() && !constant.is_object();
        let listed = |values: &Vec<Value>| values.iter().any(|v| super::equal(v, constant));
        if plain && admitted.is_some_and(|values| !listed(values)) {
            return Some("has a const that is not one of its enum values".into());
        }
    }
    crossed(members, types).map(|bounds| format!("has {bounds}"))
}

/// The bounds of the schema's one type that admit nothing.
fn crossed(members: &Map<String, Value>, types: Option<&[&str]>) -> Option<String> {
    let number = |name: &str| members.get(name).and_then(Value::as_f64);
    let pair = |min: &str, max: &str| {
        let (low, high) = (number(min)?, number(max)?);
        (low > high).then(|| {
            let (low, high) = (super::js(low), super::js(high));
            format!("{min} {low} greater than {max} {high}")
        })
    };
    let numeric = match types {
        Some([one]) => matches!(*one, "number" | "integer"),
        Some([a, b]) => matches!((*a, *b), ("number", "integer") | ("integer", "number")),
        _ => false,
    };
    if numeric {
        // The tighter of the two lower bounds and of the two upper ones, with whether it
        // excludes its value.
        let bound = |plain: &'static str,
                     exclusive: &'static str,
                     tighter: fn(f64, f64) -> bool| {
            match (number(plain), number(exclusive)) {
                (at, Some(x)) if at.is_none_or(|p| tighter(x, p)) => Some((x, true, exclusive)),
                (Some(p), _) => Some((p, false, plain)),
                _ => None,
            }
        };
        let (low, low_open, min) = bound("minimum", "exclusiveMinimum", |x, p| x >= p)?;
        let (high, high_open, max) = bound("maximum", "exclusiveMaximum", |x, p| x <= p)?;
        let empty = low > high || (low == high && (low_open || high_open));
        return empty.then(|| {
            let (low, high) = (super::js(low), super::js(high));
            format!("{min} {low} and {max} {high}, which admit no number")
        });
    }
    if only(types, "string") {
        return pair("minLength", "maxLength");
    }
    if only(types, "array") {
        return pair("minItems", "maxItems");
    }
    if only(types, "object") {
        if let Some(crossed) = pair("minProperties", "maxProperties") {
            return Some(crossed);
        }
        let most = number("maxProperties")?;
        let required = names(members).len();
        return (required as f64 > most).then(|| {
            let most = super::js(most);
            format!("{required} required properties but maxProperties {most}")
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn invalid(schema: Value) -> String {
        match check_agent_schema(&schema) {
            Err(Fault::Invalid(detail)) => detail,
            other => panic!("{schema}: {other:?}"),
        }
    }

    fn unusable(schema: Value) -> String {
        match check_agent_schema(&schema) {
            Err(Fault::Unusable(detail)) => detail,
            other => panic!("{schema}: {other:?}"),
        }
    }

    fn assert_facts(detail: &str, facts: &[&str]) {
        for fact in facts {
            assert!(detail.contains(fact), "{fact}: {detail}");
        }
    }

    /// What the recorded schemas hold that Ryuzi takes and the comparator refuses. A `$ref` to
    /// a name that is no definition stands for two schemas.
    const TAKEN: &[&str] = &[
        r##""pattern":"(""##,
        r##""pattern":"[""##,
        r##""$ref":"other.json""##,
        r##"draft-07/schema#/definitions/none""##,
        r##""nullable":"x""##,
        r##""$ref":"Person""##,
        r##"{"$ref":"#foo"}}}"##,
        r##"{"$ref":"#/$defs/a%20b"}}}"##,
        r##""$async":true,"type":"string""##,
        r##""$async":true,"$comment""##,
        r##""$schema":5,"type""##,
        r##"{"a":[5]}"##,
        r##"{"a":["x","x"]}"##,
        r##""patternProperties":{"^a""##,
        r##""items":[]}"##,
    ];

    /// What those hold that Ryuzi refuses and the comparator takes: a member every JavaScript
    /// object has, and a broken definition a `$ref` leads to.
    const REFUSED: &[&str] = &[
        r##""required":["constructor"]"##,
        r##"["toString","valueOf"]"##,
        r##""w":{"type":"string","minLength":-1}"##,
        r##""w":{"type":[]}"##,
        r##""w":{"properties":{"b":5}}"##,
        r##""w":{"type":"string","description":5}"##,
    ];

    /// Every schema recorded of the comparator is taken or refused as recorded, but those listed
    /// (workflow-schema-print.json, schemas).
    #[test]
    fn every_recorded_schema_is_taken_or_refused_but_the_listed_ones() {
        let recorded: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/background/workflow-schema-print.json"
        ))
        .unwrap();
        let schemas = recorded["schemas"].as_array().unwrap();
        let holds = |text: &str, list: &[&str]| list.iter().any(|held| text.contains(held));
        for entry in schemas {
            let text = entry["schema"].to_string();
            let judged = check_agent_schema(&entry["schema"]);
            let as_recorded = match &judged {
                Ok(()) => entry["taken"] == true,
                Err(Fault::Invalid(_)) => entry["invalid"].is_string(),
                Err(Fault::Unusable(_)) => entry["unusable"].is_string(),
            };
            let listed = match judged.is_ok() {
                true => holds(&text, TAKEN),
                false => holds(&text, REFUSED),
            };
            assert_eq!(as_recorded, !listed, "{entry}: {judged:?}");
        }
    }

    #[test]
    fn a_schema_that_is_no_object_is_invalid() {
        for schema in [json!("text"), json!(5), json!(true), json!([])] {
            assert_eq!(invalid(schema), "data must be object,boolean");
        }
    }

    #[test]
    fn a_wrong_type_declaration_is_invalid_in_the_validators_words() {
        assert_eq!(
            invalid(json!({"type": "nonsense"})),
            "data/type must be equal to one of the allowed values, data/type must be array, \
             data/type must match a schema in anyOf"
        );
    }

    #[test]
    fn a_keyword_of_the_wrong_shape_is_invalid() {
        for (schema, detail) in [
            (
                json!({"type": "object", "properties": 5}),
                "data/properties must be object",
            ),
            (
                json!({"type": "object", "required": "color"}),
                "data/required must be array",
            ),
            (
                json!({"type": "object", "required": [5]}),
                "data/required/0 must be string",
            ),
            (
                json!({"type": "object", "properties": {"a": {"minLength": "5"}}}),
                "data/properties/a/minLength must be integer",
            ),
            (
                json!({"type": "object", "properties": {"a": {"enum": "x"}}}),
                "data/properties/a/enum must be array",
            ),
            (
                json!({"type": "object", "properties": {"a": 5}}),
                "data/properties/a must be object,boolean",
            ),
        ] {
            assert_eq!(invalid(schema), detail);
        }
    }

    /// The refusals of the comparator's metaschema for keywords of the right shape
    /// (chunk-ketkdk7y.js `kn`).
    #[test]
    fn a_keyword_of_a_wrong_value_is_invalid() {
        for (member, detail) in [
            (json!({"enum": []}), "enum must NOT have fewer than 1 items"),
            (
                json!({"enum": ["x", "x"]}),
                "enum must NOT have duplicate items (items ## 0 and 1 are identical)",
            ),
            (
                json!({"required": ["b", "b"]}),
                "required must NOT have duplicate items (items ## 1 and 0 are identical)",
            ),
            (json!({"multipleOf": 0}), "multipleOf must be > 0"),
            (json!({"uniqueItems": 1}), "uniqueItems must be boolean"),
            (json!({"description": 5}), "description must be string"),
            (json!({"examples": "x"}), "examples must be array"),
            (json!({"dependencies": 5}), "dependencies must be object"),
        ] {
            let schema = json!({"type": "object", "properties": {"a": member}});
            assert_eq!(invalid(schema), format!("data/properties/a/{detail}"));
        }
        assert_eq!(
            invalid(json!({"type": ["object", "object"]})),
            "data/type must be equal to one of the allowed values, data/type must NOT have \
             duplicate items (items ## 0 and 1 are identical), data/type must match a schema in \
             anyOf"
        );
    }

    /// The refusals of the comparator's strict mode, wherever the schema applies a sub-schema
    /// (chunk-ketkdk7y.js `Se`, `N`, `Te` and `ke`).
    #[test]
    fn a_keyword_that_strict_mode_refuses_is_invalid() {
        let unknown = r#"strict mode: unknown keyword: "example""#;
        let wrong = json!({"type": "string", "example": "x"});
        for schema in [
            json!({"type": "object", "example": {}}),
            json!({"type": "object", "properties": {"a": wrong}}),
            json!({"type": "object", "patternProperties": {"^a": wrong}}),
            json!({"type": "object", "additionalProperties": wrong}),
            json!({"type": "object", "properties": {"a": {"type": "array", "items": wrong}}}),
            json!({"type": "object", "properties": {"a": {"type": "array", "items": [wrong]}}}),
            json!({"type": "object", "properties": {"a": {"anyOf": [{"type": "null"}, wrong]}}}),
            json!({"type": "object", "dependencies": {"a": wrong}}),
            json!({"type": "object", "properties": {"a": {"$ref": "#/$defs/w"}},
                "$defs": {"w": wrong}}),
        ] {
            assert_eq!(invalid(schema.clone()), unknown, "{schema}");
        }
        for (member, detail) in [
            (
                json!({"prefixItems": [{}]}),
                r#"strict mode: unknown keyword: "prefixItems""#,
            ),
            (
                json!({"if": {}}),
                r#"strict mode: "if" without "then" and "else" is ignored"#,
            ),
            (
                json!({"then": {}}),
                r#"strict mode: "then" without "if" is ignored"#,
            ),
            (
                json!({"else": {}}),
                r#"strict mode: "else" without "if" is ignored"#,
            ),
            (
                json!({"additionalItems": false}),
                r#"strict mode: "additionalItems" is ignored when "items" is not an array of schemas"#,
            ),
            (
                json!({"nullable": true}),
                r#""nullable" cannot be used without "type""#,
            ),
            (
                json!({"type": "null", "nullable": false}),
                r#"type: null contradicts nullable: false"#,
            ),
            (
                json!({"id": "a"}),
                r#"NOT SUPPORTED: keyword "id", use "$id" for schema ID"#,
            ),
            (
                json!({"$ref": "#/$defs/none"}),
                "can't resolve reference #/$defs/none from id #",
            ),
        ] {
            let schema = json!({"type": "object", "properties": {"a": member}});
            assert_eq!(invalid(schema), detail);
        }
    }

    /// The comparator's validator knows draft 7 alone (chunk-ketkdk7y.js, `validateSchema`).
    #[test]
    fn a_schema_of_another_draft_is_invalid() {
        let of = |draft: &str| json!({"$schema": draft, "type": "object"});
        let draft = "https://json-schema.org/draft/2020-12/schema";
        assert_eq!(
            invalid(of(draft)),
            format!(r#"no schema with key or ref "{draft}""#)
        );
        for known in [
            "http://json-schema.org/draft-07/schema#",
            "http://json-schema.org/draft-07/schema",
            "http://json-schema.org/schema",
            "",
        ] {
            assert_eq!(check_agent_schema(&of(known)), Ok(()), "{known}");
        }
    }

    /// The comparator refuses both before its validator reads the schema (chunk-wvbg23tp.js
    /// `Y8a`): one marked asynchronous, and one of more than 100,000 values.
    #[test]
    fn an_asynchronous_or_oversized_schema_is_invalid() {
        assert_eq!(
            invalid(json!({"$async": true, "type": 5})),
            "$async schemas are not supported"
        );
        let unmarked = json!({"$async": false, "type": "object"});
        assert_eq!(check_agent_schema(&unmarked), Ok(()));
        // The root, its type, `examples` and the list's members.
        let sized = |members: usize| json!({"type": "object", "examples": vec![1; members - 3]});
        assert_eq!(check_agent_schema(&sized(100_000)), Ok(()));
        assert_eq!(invalid(sized(100_001)), "schema too large");
    }

    /// What the comparator's validator takes: annotations, a definition nothing refers to, a
    /// recursive one, a member named as an unknown keyword and values that only look like
    /// schemas.
    #[test]
    fn known_keywords_and_literals_are_no_strict_failure() {
        let schema = json!({
            "$schema": "http://json-schema.org/draft-07/schema#",
            "$comment": "c",
            "title": "t",
            "type": "object",
            "properties": {
                "example": {"type": "string", "format": "date", "examples": ["x"], "default": 1},
                "id": {"type": "string", "description": "d", "deprecated": true},
                "kept": {"const": {"example": 1}},
                "tree": {"$ref": "#/$defs/tree"},
                "pair": {"type": "array", "items": [{"type": "null"}], "additionalItems": false},
                "when": {"if": {"type": "string"}, "then": {"minLength": 1}},
            },
            "dependencies": {"id": ["kept"]},
            "$defs": {
                "tree": {"type": "object", "properties": {"next": {"$ref": "#/$defs/tree"}}},
                "unused": {"example": 1},
            },
        });
        assert_eq!(check_agent_schema(&schema), Ok(()));
    }

    #[test]
    fn a_root_that_is_not_of_type_object_is_unusable() {
        for schema in [
            json!({}),
            json!({"type": "string"}),
            json!({"type": "array", "items": {"type": "string"}}),
            json!({"properties": {"a": {"type": "string"}}}),
            json!({"type": ["object"]}),
        ] {
            assert_facts(
                &unusable(schema),
                &["the root schema must declare type \"object\""],
            );
        }
    }

    #[test]
    fn a_required_member_that_no_object_may_hold_is_unusable() {
        let detail = unusable(json!({
            "type": "object",
            "properties": {"a": {"type": "string"}},
            "required": ["b"],
            "additionalProperties": false,
        }));
        assert_facts(
            &detail,
            &[
                "no output can satisfy this schema",
                "the root object requires \"b\"",
                "additionalProperties is false",
            ],
        );
        // A pattern may still admit it, and an open object does.
        for open in [
            json!({"type": "object", "required": ["b"]}),
            json!({"type": "object", "required": ["b"], "additionalProperties": false,
                   "patternProperties": {"b": {"type": "string"}}}),
        ] {
            assert_eq!(check_agent_schema(&open), Ok(()), "{open}");
        }
    }

    #[test]
    fn bounds_that_cross_are_unusable() {
        for (member, facts) in [
            (
                json!({"type": "string", "minLength": 5, "maxLength": 2}),
                "minLength 5 greater than maxLength 2",
            ),
            (
                json!({"type": "array", "minItems": 3, "maxItems": 1}),
                "minItems 3 greater than maxItems 1",
            ),
            (
                json!({"type": "object", "minProperties": 2, "maxProperties": 1}),
                "minProperties 2 greater than maxProperties 1",
            ),
            (
                json!({"type": "object", "required": ["x", "y"], "maxProperties": 1}),
                "2 required properties but maxProperties 1",
            ),
            (
                json!({"type": "integer", "minimum": 3, "maximum": 2}),
                "minimum 3 and maximum 2",
            ),
            (
                json!({"type": "number", "exclusiveMinimum": 2, "maximum": 2}),
                "exclusiveMinimum 2 and maximum 2",
            ),
        ] {
            let detail = unusable(json!({
                "type": "object", "properties": {"a": member}, "required": ["a"],
            }));
            assert_facts(
                &detail,
                &[
                    "no output can satisfy this schema",
                    "the sub-schema at /properties/a",
                    facts,
                ],
            );
        }
        // Equal bounds admit a value.
        let equal = json!({"type": "object", "properties": {
            "a": {"type": "string", "minLength": 2, "maxLength": 2},
            "b": {"type": "integer", "minimum": 2, "maximum": 2},
        }});
        assert_eq!(check_agent_schema(&equal), Ok(()));
    }

    #[test]
    fn an_enum_or_const_of_another_type_is_unusable() {
        for (member, fact) in [
            (json!({"type": "integer", "enum": ["a"]}), "enum"),
            (json!({"type": "string", "const": 5}), "const"),
            (json!({"enum": ["a"], "const": "b"}), "const"),
        ] {
            let detail = unusable(json!({"type": "object", "properties": {"a": member}}));
            // Nothing requires the member: only an output that fills it in fails.
            assert_facts(
                &detail,
                &["one property or item sub-schema admits no value", fact],
            );
        }
        for admitted in [
            json!({"type": "integer", "enum": [1.0, "a"]}),
            json!({"type": "string", "nullable": true, "enum": [null]}),
        ] {
            let schema = json!({"type": "object", "properties": {"a": admitted}});
            assert_eq!(check_agent_schema(&schema), Ok(()), "{schema}");
        }
    }

    #[test]
    fn a_usable_schema_passes() {
        let schema = json!({
            "type": "object",
            "properties": {
                "color": {"type": "string"},
                "tags": {"type": "array", "items": {"type": "string"}},
                "other": {"$ref": "#/$defs/other"},
            },
            "required": ["color"],
            "$defs": {"other": {"type": "number", "minimum": 1}},
        });
        assert_eq!(check_agent_schema(&schema), Ok(()));
    }
}
