//! The check of a StructuredOutput call's input against the JSON Schema `--json-schema` gave, as
//! the comparator words each failure (tests/fixtures/print/json-schema-structured-output.json,
//! the cases words-a, words-b, words-c, coerce and schema-string): the failing value's JSON
//! pointer, `root` for the input itself, then the keyword's words, in the order the comparator
//! checks the keywords.

use serde_json::{Map, Number, Value};

mod agent;
pub use agent::{check_agent_schema, Fault};

/// Each way `data` fails `schema`, as `<path>: <words>`, in the comparator's order; none when it
/// satisfies it.
pub fn validate(schema: &Value, data: &Value) -> Vec<String> {
    failures(schema, data, false)
}

/// [`validate`] for a workflow agent's schema, whose `nullable` lets a value be null
/// (fixtures/background/workflow-schema-print.json, nullable). The comparator reads `nullable`
/// for `--json-schema` with the same validator; Ryuzi does not yet.
pub fn validate_nullable(schema: &Value, data: &Value) -> Vec<String> {
    failures(schema, data, true)
}

fn failures(schema: &Value, data: &Value, nulls: bool) -> Vec<String> {
    let mut failures = Vec::new();
    check(schema, data, "", nulls, &mut failures);
    failures
        .into_iter()
        .map(|(path, words)| match path.as_str() {
            "" => format!("root: {words}"),
            path => format!("{path}: {words}"),
        })
        .collect()
}

/// `input` as the comparator converts it before the check: a member whose property schema has
/// the type number or integer and whose value is a string that reads as a number becomes that
/// number, and one whose type is boolean and whose value is `true` or `false` becomes the boolean
/// (fixtures/print/json-schema-structured-output.json, facts.coercion).
pub fn coerce(schema: &Value, input: &mut Map<String, Value>) {
    let Some(Value::Object(properties)) = schema.get("properties") else {
        return;
    };
    for (name, value) in input.iter_mut() {
        let Value::String(text) = value else {
            continue;
        };
        let kind = properties
            .get(name)
            .and_then(|property| property.get("type"))
            .and_then(Value::as_str);
        let converted = match kind {
            Some("number" | "integer") => number(text.trim()),
            Some("boolean") => match text.as_str() {
                "true" => Some(Value::Bool(true)),
                "false" => Some(Value::Bool(false)),
                _ => None,
            },
            _ => None,
        };
        if let Some(converted) = converted {
            *value = converted;
        }
    }
}

/// `text` as a JSON number when it reads as a finite one, a whole number without a fraction.
fn number(text: &str) -> Option<Value> {
    let float = text.parse::<f64>().ok().filter(|float| float.is_finite())?;
    if float.fract() == 0.0 && float.abs() < 9_007_199_254_740_992.0 {
        return Some(Value::from(float as i64));
    }
    Number::from_f64(float).map(Value::Number)
}

/// The keywords of each type's own checks. A single `type` whose own keywords the schema uses
/// reports a value of another type after the checks that hold for every type; any other `type`
/// reports it before them.
const NUMBER: &[&str] = &[
    "maximum",
    "minimum",
    "exclusiveMaximum",
    "exclusiveMinimum",
    "multipleOf",
];
const STRING: &[&str] = &["maxLength", "minLength", "pattern", "format"];
const ARRAY: &[&str] = &[
    "maxItems",
    "minItems",
    "uniqueItems",
    "items",
    "additionalItems",
    "contains",
];
const OBJECT: &[&str] = &[
    "maxProperties",
    "minProperties",
    "required",
    "propertyNames",
    "additionalProperties",
    "dependencies",
    "properties",
    "patternProperties",
];

/// Each failure's path and words, in order.
type Failures = Vec<(String, String)>;

/// Check type declarations before the first request. Missing types on numeric constraints
/// produce warnings, while invalid declarations prevent the run (schema-bad-type-json and
/// words-c-json in the structured output fixture).
pub fn check_types(schema: &Value) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    inspect(schema, "", false, &mut warnings)?;
    Ok(warnings)
}

fn inspect(
    schema: &Value,
    path: &str,
    numeric: bool,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let Some(schema) = schema.as_object() else {
        return Ok(());
    };
    let declared = types(schema.get("type"));
    if let Some(kind) = schema.get("type") {
        let allowed = |name: &str| {
            matches!(
                name,
                "object" | "array" | "number" | "integer" | "boolean" | "string" | "null"
            )
        };
        let at = format!("data{path}/type");
        match kind {
            Value::Array(names) => {
                if names.is_empty() {
                    return Err(format!("{at} must NOT have fewer than 1 items"));
                }
                for (i, name) in names.iter().enumerate() {
                    if !name.as_str().is_some_and(allowed) {
                        return Err(format!(
                            "{at}/{i} must be equal to one of the allowed values"
                        ));
                    }
                }
            }
            Value::String(name) if allowed(name) => {}
            _ => {
                return Err(format!(
                    "{at} must be equal to one of the allowed values, {at} must be array, \
                     {at} must match a schema in anyOf"
                ))
            }
        }
    }
    let numeric = numeric || declared.contains(&"number") || declared.contains(&"integer");
    if !numeric {
        for &keyword in NUMBER {
            if schema.contains_key(keyword) {
                warnings.push(format!(
                    r##"strict mode: missing type "number" for keyword "{keyword}" at "#{path}" (strictTypes)"##
                ));
            }
        }
    }
    // Alternatives constrain the same value. Property and item schemas start a new value.
    // Never interpret "type" inside a literal (for example, an enum member) as a declaration.
    for (key, child) in schema {
        match (key.as_str(), child) {
            (
                "properties" | "patternProperties" | "definitions" | "$defs",
                Value::Object(properties),
            ) => {
                for (name, sub) in properties {
                    inspect(
                        sub,
                        &pointer(&format!("{path}/{key}"), name),
                        false,
                        warnings,
                    )?;
                }
            }
            ("allOf" | "anyOf" | "oneOf" | "items", Value::Array(branches)) => {
                for (i, sub) in branches.iter().enumerate() {
                    inspect(
                        sub,
                        &format!("{path}/{key}/{i}"),
                        key != "items" && numeric,
                        warnings,
                    )?;
                }
            }
            (
                "items" | "additionalProperties" | "additionalItems" | "contains" | "propertyNames",
                _,
            ) => {
                inspect(child, &format!("{path}/{key}"), false, warnings)?;
            }
            ("not" | "if" | "then" | "else", _) => {
                inspect(child, &format!("{path}/{key}"), numeric, warnings)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn check(schema: &Value, data: &Value, path: &str, nulls: bool, out: &mut Failures) {
    let schema = match schema {
        Value::Object(schema) => schema,
        Value::Bool(false) => return out.push((path.into(), "boolean schema is false".into())),
        _ => return,
    };
    let types = types(schema.get("type"));
    let null = nulls && data.is_null() && schema.get("nullable") == Some(&Value::Bool(true));
    let wrong = !types.is_empty() && !null && !types.iter().any(|kind| is(data, kind));
    let deferred = match types.as_slice() {
        [one] => {
            own_keywords(one).is_some_and(|keys| keys.iter().any(|key| schema.contains_key(*key)))
        }
        _ => false,
    };
    let type_error = || (path.to_owned(), format!("must be {}", types.join(",")));
    if wrong && !deferred {
        out.push(type_error());
    }
    any_type(schema, data, path, nulls, out);
    if wrong && deferred {
        out.push(type_error());
    }
    match data {
        Value::Number(number) => numbers(schema, number, path, out),
        Value::String(text) => strings(schema, text, path, out),
        Value::Array(items) => arrays(schema, items, path, nulls, out),
        Value::Object(members) => objects(schema, members, path, nulls, out),
        _ => {}
    }
}

/// The type names `kind` gives: one, or a list.
fn types(kind: Option<&Value>) -> Vec<&str> {
    match kind {
        Some(Value::String(one)) => vec![one.as_str()],
        Some(Value::Array(many)) => many.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

fn own_keywords(kind: &str) -> Option<&'static [&'static str]> {
    match kind {
        "number" => Some(NUMBER),
        "string" => Some(STRING),
        "array" => Some(ARRAY),
        "object" => Some(OBJECT),
        _ => None,
    }
}

fn is(data: &Value, kind: &str) -> bool {
    match kind {
        "string" => data.is_string(),
        "number" => data.is_number(),
        "integer" => data.as_f64().is_some_and(|number| number.fract() == 0.0),
        "boolean" => data.is_boolean(),
        "null" => data.is_null(),
        "array" => data.is_array(),
        "object" => data.is_object(),
        _ => false,
    }
}

/// The checks that hold for every type: const, enum, anyOf, oneOf and allOf. A failed anyOf or
/// oneOf reports its branches' failures before its own.
fn any_type(
    schema: &Map<String, Value>,
    data: &Value,
    path: &str,
    nulls: bool,
    out: &mut Failures,
) {
    if let Some(constant) = schema.get("const") {
        if !equal(constant, data) {
            out.push((
                path.into(),
                format!("must be equal to constant: {constant}"),
            ));
        }
    }
    if let Some(Value::Array(allowed)) = schema.get("enum") {
        if !allowed.iter().any(|value| equal(value, data)) {
            let allowed = Value::Array(allowed.clone());
            let words = format!("must be equal to one of the allowed values: {allowed}");
            out.push((path.into(), words));
        }
    }
    let passes = |branch: &Value, failed: &mut Failures| {
        let before = failed.len();
        check(branch, data, path, nulls, failed);
        failed.len() == before
    };
    if let Some(Value::Array(branches)) = schema.get("anyOf") {
        let mut failed = Vec::new();
        if !branches.iter().any(|branch| passes(branch, &mut failed)) {
            out.append(&mut failed);
            out.push((path.into(), "must match a schema in anyOf".into()));
        }
    }
    if let Some(Value::Array(branches)) = schema.get("oneOf") {
        let mut failed = Vec::new();
        let passed = branches
            .iter()
            .filter(|branch| passes(branch, &mut failed))
            .count();
        if passed != 1 {
            out.append(&mut failed);
            out.push((path.into(), "must match exactly one schema in oneOf".into()));
        }
    }
    if let Some(Value::Array(branches)) = schema.get("allOf") {
        for branch in branches {
            check(branch, data, path, nulls, out);
        }
    }
}

/// A bound's keyword, its sign in the words, and whether a value holds against the limit.
type Bound = (&'static str, &'static str, fn(f64, f64) -> bool);

fn numbers(schema: &Map<String, Value>, number: &Number, path: &str, out: &mut Failures) {
    let Some(value) = number.as_f64() else {
        return;
    };
    let bounds: [Bound; 4] = [
        ("maximum", "<=", |value, limit| value <= limit),
        ("minimum", ">=", |value, limit| value >= limit),
        ("exclusiveMaximum", "<", |value, limit| value < limit),
        ("exclusiveMinimum", ">", |value, limit| value > limit),
    ];
    for (key, sign, holds) in bounds {
        if let Some(limit) = schema.get(key).and_then(Value::as_f64) {
            if !holds(value, limit) {
                out.push((path.into(), format!("must be {sign} {}", js(limit))));
            }
        }
    }
    if let Some(step) = schema.get("multipleOf").and_then(Value::as_f64) {
        if (value / step).fract() != 0.0 {
            out.push((path.into(), format!("must be multiple of {}", js(step))));
        }
    }
}

fn strings(schema: &Map<String, Value>, text: &str, path: &str, out: &mut Failures) {
    let length = text.chars().count();
    limit(schema, ("maxLength", "characters"), length, path, out);
    limit(schema, ("minLength", "characters"), length, path, out);
    if let Some(pattern) = schema.get("pattern").and_then(Value::as_str) {
        if regex::Regex::new(pattern).is_ok_and(|regex| !regex.is_match(text)) {
            out.push((path.into(), format!("must match pattern \"{pattern}\"")));
        }
    }
}

/// A limit on a count of `unit`s: a `max…` keyword fails above it, a `min…` keyword below it.
fn limit(
    schema: &Map<String, Value>,
    (key, unit): (&str, &str),
    count: usize,
    path: &str,
    out: &mut Failures,
) {
    let Some(limit) = schema.get(key).and_then(Value::as_f64) else {
        return;
    };
    let count = count as f64;
    let (fails, than) = match key.starts_with("max") {
        true => (count > limit, "more"),
        false => (count < limit, "fewer"),
    };
    if fails {
        let words = format!(
            "must NOT have {than} than {} {unit} (got {})",
            js(limit),
            js(count)
        );
        out.push((path.into(), words));
    }
}

fn arrays(
    schema: &Map<String, Value>,
    items: &[Value],
    path: &str,
    nulls: bool,
    out: &mut Failures,
) {
    limit(schema, ("maxItems", "items"), items.len(), path, out);
    limit(schema, ("minItems", "items"), items.len(), path, out);
    if schema.get("uniqueItems") == Some(&Value::Bool(true)) {
        if let Some((first, second)) = duplicate(schema, items) {
            let words = format!(
                "must NOT have duplicate items (items ## {first} and {second} are identical)"
            );
            out.push((path.into(), words));
        }
    }
    match schema.get("items") {
        Some(Value::Array(tuple)) => {
            for (index, (item, sub)) in items.iter().zip(tuple).enumerate() {
                check(sub, item, &format!("{path}/{index}"), nulls, out);
            }
        }
        Some(sub) => {
            for (index, item) in items.iter().enumerate() {
                check(sub, item, &format!("{path}/{index}"), nulls, out);
            }
        }
        None => {}
    }
}

/// The two indexes of the equal items the comparator's check names, in its order. Items of simple
/// declared types are looked up from the end, the later index first; others are compared in
/// pairs from the end, the earlier index first.
fn duplicate(schema: &Map<String, Value>, items: &[Value]) -> Option<(usize, usize)> {
    let declared = types(schema.get("items").and_then(|items| items.get("type")));
    let simple = !declared.is_empty()
        && !declared
            .iter()
            .any(|kind| matches!(*kind, "object" | "array"));
    if simple {
        let typed = |item: &Value| declared.iter().any(|kind| is(item, kind));
        return (0..items.len())
            .rev()
            .filter(|&i| typed(&items[i]))
            .find_map(|i| {
                (i + 1..items.len())
                    .find(|&j| typed(&items[j]) && equal(&items[i], &items[j]))
                    .map(|j| (j, i))
            });
    }
    (1..items.len()).rev().find_map(|i| {
        (0..i)
            .rev()
            .find(|&j| equal(&items[i], &items[j]))
            .map(|j| (j, i))
    })
}

fn objects(
    schema: &Map<String, Value>,
    members: &Map<String, Value>,
    path: &str,
    nulls: bool,
    out: &mut Failures,
) {
    limit(
        schema,
        ("maxProperties", "properties"),
        members.len(),
        path,
        out,
    );
    limit(
        schema,
        ("minProperties", "properties"),
        members.len(),
        path,
        out,
    );
    if let Some(Value::Array(required)) = schema.get("required") {
        for name in required.iter().filter_map(Value::as_str) {
            if !members.contains_key(name) {
                out.push((path.into(), format!("must have required property '{name}'")));
            }
        }
    }
    let properties = match schema.get("properties") {
        Some(Value::Object(properties)) => Some(properties),
        _ => None,
    };
    let declared = |name: &str| properties.is_some_and(|properties| properties.contains_key(name));
    match schema.get("additionalProperties") {
        Some(Value::Bool(false)) => {
            for name in members.keys().filter(|name| !declared(name)) {
                let words =
                    format!("must NOT have additional properties ('{name}' is not allowed)");
                out.push((path.into(), words));
            }
        }
        Some(extra @ Value::Object(_)) => {
            for (name, value) in members.iter().filter(|(name, _)| !declared(name)) {
                check(extra, value, &pointer(path, name), nulls, out);
            }
        }
        _ => {}
    }
    for (name, sub) in properties.into_iter().flatten() {
        if let Some(value) = members.get(name) {
            check(sub, value, &pointer(path, name), nulls, out);
        }
    }
}

/// `path` followed by the member `name`, escaped as a JSON pointer escapes it.
fn pointer(path: &str, name: &str) -> String {
    format!("{path}/{}", name.replace('~', "~0").replace('/', "~1"))
}

/// Whether two values are equal as the comparator compares them: numbers by their value.
fn equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| equal(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(key, a)| b.get(key).is_some_and(|b| equal(a, b)))
        }
        _ => left == right,
    }
}

/// A number as the comparator's runtime writes it: a whole one without a fraction.
fn js(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e21 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn words(schema: Value, data: Value) -> String {
        validate(&schema, &data).join(", ")
    }

    fn wide() -> Value {
        json!({"type":"object","properties":{"name":{"type":"string"},
            "age":{"type":"integer","minimum":0},"tags":{"type":"array","items":{"type":"string"}}},
            "required":["name","age"],"additionalProperties":false})
    }

    fn keywords() -> Value {
        json!({"type":"object","properties":{
            "s":{"type":"string","minLength":2,"maxLength":3,"pattern":"^a"},
            "n":{"type":"number","maximum":10,"exclusiveMinimum":0,"multipleOf":2},
            "e":{"enum":["x","y"]},
            "c":{"const":"k"},
            "a":{"type":"array","minItems":1,"maxItems":2,"uniqueItems":true},
            "u":{"type":["string","null"]},
            "o":{"type":"object","additionalProperties":{"type":"integer"},"minProperties":1},
            "any":{"anyOf":[{"type":"string"},{"type":"integer"}]},
            "one":{"oneOf":[{"type":"integer"},{"minimum":0}]},
            "b":{"type":"boolean"}}})
    }

    #[test]
    fn a_satisfied_schema_has_no_failure() {
        let schema =
            json!({"type":"object","properties":{"name":{"type":"string"}},"required":["name"]});
        assert_eq!(
            validate(&schema, &json!({"name":"Ada"})),
            Vec::<String>::new()
        );
        assert_eq!(
            validate(&wide(), &json!({"name":"Ada","age":36})),
            Vec::<String>::new()
        );
        assert_eq!(validate(&keywords(), &json!({})), Vec::<String>::new());
    }

    #[test]
    fn types_required_and_additional_members_name_their_place() {
        let schema =
            json!({"type":"object","properties":{"name":{"type":"string"}},"required":["name"]});
        assert_eq!(words(schema, json!({"name":5})), "/name: must be string");
        assert_eq!(
            words(wide(), json!({})),
            "root: must have required property 'name', root: must have required property 'age'"
        );
        assert_eq!(
            words(wide(), json!({"name":1,"age":-1})),
            "/name: must be string, /age: must be >= 0"
        );
        assert_eq!(
            words(wide(), json!({"name":"a","age":1.5})),
            "/age: must be integer"
        );
        assert_eq!(
            words(wide(), json!({"name":"a","age":1,"x":1})),
            "root: must NOT have additional properties ('x' is not allowed)"
        );
        assert_eq!(
            words(wide(), json!({"name":"a","age":1,"tags":[1,"b",2]})),
            "/tags/0: must be string, /tags/2: must be string"
        );
        assert_eq!(
            words(wide(), json!({"name":"a"})),
            "root: must have required property 'age'"
        );
        assert_eq!(
            words(json!({"type":"string"}), json!({"x":1})),
            "root: must be string"
        );
    }

    #[test]
    fn each_keyword_has_the_recorded_words_in_the_recorded_order() {
        assert_eq!(
            words(keywords(), json!({"s":"b","n":11,"e":"z","c":"q"})),
            "/s: must NOT have fewer than 2 characters (got 1), /s: must match pattern \"^a\", \
             /n: must be <= 10, /n: must be multiple of 2, /e: must be equal to one of the \
             allowed values: [\"x\",\"y\"], /c: must be equal to constant: \"k\""
        );
        assert_eq!(
            words(keywords(), json!({"s":"abcd","n":0,"a":[],"u":1})),
            "/s: must NOT have more than 3 characters (got 4), /n: must be > 0, /a: must NOT \
             have fewer than 1 items (got 0), /u: must be string,null"
        );
        assert_eq!(
            words(keywords(), json!({"a":[1,1,1],"o":{},"any":true,"one":1})),
            "/a: must NOT have more than 2 items (got 3), /a: must NOT have duplicate items \
             (items ## 1 and 2 are identical), /o: must NOT have fewer than 1 properties (got \
             0), /any: must be string, /any: must be integer, /any: must match a schema in \
             anyOf, /one: must match exactly one schema in oneOf"
        );
        assert_eq!(
            words(keywords(), json!({"o":{"k":"v"},"b":"t","n":1})),
            "/n: must be multiple of 2, /o/k: must be integer, /b: must be boolean"
        );
    }

    #[test]
    fn numeric_and_boolean_strings_become_numbers_and_booleans_only() {
        let schema = json!({"type":"object","properties":{"n":{"type":"number"},
            "i":{"type":"integer"},"b":{"type":"boolean"},"s":{"type":"string"},
            "z":{"type":"null"},"arr":{"type":"array"}}});
        let mut input = json!({"n":"4","i":"7","b":"true"})
            .as_object()
            .unwrap()
            .clone();
        coerce(&schema, &mut input);
        assert_eq!(
            Value::Object(input.clone()).to_string(),
            r#"{"n":4,"i":7,"b":true}"#
        );
        assert_eq!(
            validate(&schema, &Value::Object(input)),
            Vec::<String>::new()
        );
        let mut input = json!({"n":"x1","i":"2.5","b":"t","s":true,"z":"null","arr":"a"})
            .as_object()
            .unwrap()
            .clone();
        coerce(&schema, &mut input);
        assert_eq!(
            words(schema.clone(), Value::Object(input)),
            "/n: must be number, /i: must be integer, /b: must be boolean, /s: must be string, \
             /z: must be null, /arr: must be array"
        );
        let mut input = json!({"s":5,"b":1,"z":0}).as_object().unwrap().clone();
        coerce(&schema, &mut input);
        assert_eq!(
            words(schema, Value::Object(input)),
            "/b: must be boolean, /s: must be string, /z: must be null"
        );
    }
}
