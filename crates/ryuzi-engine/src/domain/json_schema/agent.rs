//! The check of the `schema` of a workflow script's agent() call, before the agent starts
//! (fixtures/background/workflow-schema-print.json, malformed): it must be a valid JSON Schema
//! (the keywords' shapes, in the words of the comparator's validator), and some tool input must
//! be able to satisfy it. The second check looks at the root's type and, along its properties and
//! items, at a required member no object may hold, at an enum or a const of another type and at
//! bounds that cross (chunk-wvbg23tp.js `z`, `T`, `ce` and `de`). A `$ref` is not followed.

use serde_json::{Map, Value};

use super::check_types;

/// Why a workflow agent's schema is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// It is not a valid JSON Schema: the validator's words.
    Invalid(String),
    /// No tool input can satisfy it: what conflicts and where.
    Unusable(String),
}

/// How deep the search for a sub-schema that admits no value goes (chunk-wvbg23tp.js `ue`).
const DEPTH: usize = 32;

/// Why `schema` cannot be the input schema of an agent's StructuredOutput tool, if it cannot.
pub fn check_agent_schema(schema: &Value) -> Result<(), Fault> {
    let Value::Object(root) = schema else {
        return Err(Fault::Invalid("data must be object,boolean".into()));
    };
    // Its warnings are the validator's log, not a refusal.
    check_types(schema).map_err(Fault::Invalid)?;
    shapes(schema, "data").map_err(Fault::Invalid)?;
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
            "properties" | "patternProperties" | "definitions" | "$defs" => {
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
            }
            "enum" if !value.is_array() => return Err(format!("{at} must be array")),
            "pattern" | "format" if !value.is_string() => {
                return Err(format!("{at} must be string"))
            }
            "minimum" | "maximum" | "exclusiveMinimum" | "exclusiveMaximum" | "multipleOf"
                if !value.is_number() =>
            {
                return Err(format!("{at} must be number"))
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
