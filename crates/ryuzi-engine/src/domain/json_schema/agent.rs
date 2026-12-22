//! The check of the `schema` of a workflow script's agent() call, before the agent starts
//! (fixtures/background/workflow-schema-print.json, malformed and schemas): it must be a valid
//! JSON Schema (the keywords' shapes and what the validator's strict mode refuses, in the words
//! of the comparator's validator), and some tool input must be able to satisfy it. The second
//! check looks at the root's type and, along its properties and items, at a required member no
//! object may hold, at an enum or a const of another type and at bounds that cross
//! (chunk-wvbg23tp.js `z`, `T`, `ce` and `de`). It does not follow a `$ref`.

use std::collections::HashSet;

use serde_json::{json, Map, Value};

/// Why a workflow agent's schema is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// It is not a valid JSON Schema: the validator's words.
    Invalid(String),
    /// No tool input can satisfy it: what conflicts and where.
    Unusable(String),
}

/// The keywords the comparator's validator knows and does not act on (chunk-ketkdk7y.js `Tn`).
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

const SCHEMA: &[&str] = &["object", "boolean"];

/// The keywords it acts on, in the order it prepares them, each with the JSON types its value
/// may have, any when none is named (chunk-ketkdk7y.js `vn`, `rn`, `un`, `cn` and `le`).
const RULES: &[(&str, &[&str])] = &[
    ("$comment", &[]),
    ("id", &[]),
    ("$ref", &["string"]),
    ("type", &["string", "array"]),
    ("nullable", &["boolean"]),
    ("const", &[]),
    ("enum", &["array"]),
    ("not", SCHEMA),
    ("anyOf", &["array"]),
    ("oneOf", &["array"]),
    ("allOf", &["array"]),
    ("if", SCHEMA),
    ("then", SCHEMA),
    ("else", SCHEMA),
    ("maximum", &["number"]),
    ("minimum", &["number"]),
    ("exclusiveMaximum", &["number"]),
    ("exclusiveMinimum", &["number"]),
    ("multipleOf", &["number"]),
    ("format", &["string"]),
    ("maxLength", &["number"]),
    ("minLength", &["number"]),
    ("pattern", &["string"]),
    ("maxItems", &["number"]),
    ("minItems", &["number"]),
    ("additionalItems", &["boolean", "object"]),
    ("items", &["object", "array", "boolean"]),
    ("uniqueItems", &["boolean"]),
    ("contains", SCHEMA),
    ("maxProperties", &["number"]),
    ("minProperties", &["number"]),
    ("required", &["array"]),
    ("propertyNames", SCHEMA),
    ("additionalProperties", &["boolean", "object"]),
    ("dependencies", &["object"]),
    ("properties", &["object"]),
    ("patternProperties", &["object"]),
];

/// The keywords draft 7 gives a shape, in its order (chunk-ketkdk7y.js `kn`).
const SHAPED: &[&str] = &[
    "$id",
    "$schema",
    "$ref",
    "$comment",
    "title",
    "description",
    "readOnly",
    "examples",
    "multipleOf",
    "maximum",
    "exclusiveMaximum",
    "minimum",
    "exclusiveMinimum",
    "maxLength",
    "minLength",
    "pattern",
    "additionalItems",
    "items",
    "maxItems",
    "minItems",
    "uniqueItems",
    "contains",
    "maxProperties",
    "minProperties",
    "required",
    "additionalProperties",
    "definitions",
    "properties",
    "patternProperties",
    "dependencies",
    "propertyNames",
    "enum",
    "type",
    "format",
    "contentMediaType",
    "contentEncoding",
    "if",
    "then",
    "else",
    "allOf",
    "anyOf",
    "oneOf",
    "not",
];

/// The names every JavaScript object has: the lint passes over them in `required`
/// (chunk-wvbg23tp.js `E`).
const INHERITED: [&str; 12] = [
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
    "__proto__",
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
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
    if root.get("$async").is_some_and(|marked| !falsy(marked)) {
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
    let mut wrong = Vec::new();
    shapes(schema, "data", &mut wrong);
    if !wrong.is_empty() {
        return Err(Fault::Invalid(wrong.join(", ")));
    }
    let mut strict = Strict {
        root: schema,
        rebased: rebased(schema),
        seen: HashSet::new(),
    };
    strict.check(schema).map_err(Fault::Invalid)?;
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

/// Whether JavaScript reads `value` as false.
fn falsy(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(set) => !set,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty(),
        _ => false,
    }
}

/// The failures of a schema's keywords, in the validator's words.
type Wrong = Vec<String>;

/// Adds every keyword at or below `schema` whose value has another shape than draft 7 gives it,
/// in the validator's order, the keyword named by its path `at`. Draft 7 has no `$defs`: what it
/// holds is not looked at.
fn shapes(schema: &Value, at: &str, wrong: &mut Wrong) {
    let members = match schema {
        Value::Object(members) => members,
        Value::Bool(_) => return,
        _ => return wrong.push(format!("{at} must be object,boolean")),
    };
    for &keyword in SHAPED {
        let Some(value) = members.get(keyword) else {
            continue;
        };
        let at = &format!("{at}/{keyword}");
        let fits = |fits: bool, shape: &str, wrong: &mut Wrong| {
            if !fits {
                wrong.push(format!("{at} must be {shape}"));
            }
        };
        match keyword {
            "properties" | "patternProperties" | "definitions" | "dependencies" => {
                fits(value.is_object(), "object", wrong);
                for (name, sub) in value.as_object().into_iter().flatten() {
                    let at = &super::pointer(at, name);
                    match keyword {
                        "dependencies" => either(sub, at, wrong, shapes, strings),
                        _ => shapes(sub, at, wrong),
                    }
                }
            }
            "additionalProperties"
            | "additionalItems"
            | "contains"
            | "propertyNames"
            | "not"
            | "if"
            | "then"
            | "else" => shapes(value, at, wrong),
            "items" => either(value, at, wrong, shapes, schemas),
            "allOf" | "anyOf" | "oneOf" => schemas(value, at, wrong),
            "required" => strings(value, at, wrong),
            "type" => either(value, at, wrong, type_name, type_names),
            "enum" => {
                if let Some(values) = list(value, at, 1, wrong) {
                    distinct(values, json!({}), at, wrong);
                }
            }
            "examples" => fits(value.is_array(), "array", wrong),
            "uniqueItems" | "readOnly" => fits(value.is_boolean(), "boolean", wrong),
            "minimum" | "maximum" | "exclusiveMinimum" | "exclusiveMaximum" | "multipleOf" => {
                fits(value.is_number(), "number", wrong);
                let step = value.as_f64().filter(|_| keyword == "multipleOf");
                fits(step.is_none_or(|step| step > 0.0), "> 0", wrong);
            }
            "minLength" | "maxLength" | "minItems" | "maxItems" | "minProperties"
            | "maxProperties" => {
                fits(super::is(value, "integer"), "integer", wrong);
                fits(value.as_f64().is_none_or(|n| n >= 0.0), ">= 0", wrong);
            }
            _ => fits(value.is_string(), "string", wrong),
        }
    }
}

type Shape = fn(&Value, &str, &mut Wrong);

/// Adds the failures of both shapes when `value` has neither.
fn either(value: &Value, at: &str, wrong: &mut Wrong, one: Shape, other: Shape) {
    let (mut first, mut second) = (Vec::new(), Vec::new());
    one(value, at, &mut first);
    other(value, at, &mut second);
    if !first.is_empty() && !second.is_empty() {
        wrong.append(&mut first);
        wrong.append(&mut second);
        wrong.push(format!("{at} must match a schema in anyOf"));
    }
}

/// `value` as a list of at least `least` items; what is wrong otherwise is added.
fn list<'a>(value: &'a Value, at: &str, least: usize, wrong: &mut Wrong) -> Option<&'a [Value]> {
    let Value::Array(items) = value else {
        wrong.push(format!("{at} must be array"));
        return None;
    };
    if items.len() < least {
        wrong.push(format!("{at} must NOT have fewer than {least} items"));
    }
    Some(items)
}

fn schemas(value: &Value, at: &str, wrong: &mut Wrong) {
    let items = list(value, at, 1, wrong).unwrap_or_default();
    for (i, sub) in items.iter().enumerate() {
        shapes(sub, &format!("{at}/{i}"), wrong);
    }
}

fn strings(value: &Value, at: &str, wrong: &mut Wrong) {
    let items = list(value, at, 0, wrong).unwrap_or_default();
    for (i, _) in items
        .iter()
        .enumerate()
        .filter(|(_, item)| !item.is_string())
    {
        wrong.push(format!("{at}/{i} must be string"));
    }
    distinct(items, json!({"items": {"type": "string"}}), at, wrong);
}

fn type_name(value: &Value, at: &str, wrong: &mut Wrong) {
    if !names_type(value) {
        wrong.push(format!("{at} must be equal to one of the allowed values"));
    }
}

fn type_names(value: &Value, at: &str, wrong: &mut Wrong) {
    let items = list(value, at, 1, wrong).unwrap_or_default();
    for (i, item) in items.iter().enumerate() {
        type_name(item, &format!("{at}/{i}"), wrong);
    }
    distinct(items, json!({}), at, wrong);
}

fn names_type(value: &Value) -> bool {
    matches!(
        value.as_str(),
        Some("array" | "boolean" | "integer" | "null" | "number" | "object" | "string")
    )
}

/// Adds the first equal items of the list at `at`, which the metaschema describes as `list`.
fn distinct(items: &[Value], list: Value, at: &str, wrong: &mut Wrong) {
    let list = list.as_object().cloned().unwrap_or_default();
    if let Some((first, second)) = super::duplicate(&list, items) {
        wrong.push(format!(
            "{at} must NOT have duplicate items (items ## {first} and {second} are identical)"
        ));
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

/// Whether the validator acts on `schema`: one of annotations alone admits every value and is
/// passed over. A keyword it does not know is refused (chunk-ketkdk7y.js `S` and `Se`).
fn acts(schema: &Value) -> Result<bool, String> {
    let members = match schema {
        Value::Object(members) => members,
        other => return Ok(*other == Value::Bool(false)),
    };
    let rule = |keyword: &str| RULES.iter().any(|(name, _)| *name == keyword);
    let known = |keyword: &str| rule(keyword) || ANNOTATIONS.contains(&keyword);
    match members.keys().find(|keyword| !known(keyword)) {
        Some(keyword) => Err(format!(r#"strict mode: unknown keyword: "{keyword}""#)),
        None => Ok(members.keys().any(|keyword| rule(keyword))),
    }
}

/// What the comparator's validator refuses in its strict mode as it prepares a schema of the
/// right shape (chunk-ketkdk7y.js `le`, `Te`, `Xe` and each rule's `build`). A definition is
/// looked at when a `$ref` leads to it, once.
struct Strict<'a> {
    root: &'a Value,
    /// Whether an `$id` below the root moves where references are read from: none is followed.
    rebased: bool,
    seen: HashSet<&'a str>,
}

impl<'a> Strict<'a> {
    fn check(&mut self, schema: &'a Value) -> Result<(), String> {
        let (true, Value::Object(members)) = (acts(schema)?, schema) else {
            return Ok(());
        };
        if members.get("$async").is_some_and(|marked| !falsy(marked)) {
            return Err("async schema in sync schema".into());
        }
        types(members)?;
        for (keyword, kinds) in RULES {
            let Some(value) = members.get(*keyword) else {
                continue;
            };
            if !kinds.is_empty() && !kinds.iter().any(|kind| super::is(value, kind)) {
                let kinds = kinds.join(r#"",""#);
                return Err(format!(r#"{keyword} value must be ["{kinds}"]"#));
            }
            self.rule(keyword, value, members)?;
        }
        Ok(())
    }

    fn each(&mut self, schemas: impl IntoIterator<Item = &'a Value>) -> Result<(), String> {
        schemas.into_iter().try_for_each(|sub| self.check(sub))
    }

    fn rule(
        &mut self,
        keyword: &str,
        value: &'a Value,
        members: &'a Map<String, Value>,
    ) -> Result<(), String> {
        let subs = value.as_array().into_iter().flatten();
        let named = value.as_object().into_iter().flatten();
        match keyword {
            "id" => Err(r#"NOT SUPPORTED: keyword "id", use "$id" for schema ID"#.into()),
            "$ref" => self.follow(value.as_str().unwrap_or_default()),
            "enum" if value.as_array().is_some_and(Vec::is_empty) => {
                Err("enum must have non-empty array".into())
            }
            // One branch that admits every value leaves the others unread.
            "anyOf" => {
                for sub in subs.clone() {
                    if !acts(sub)? {
                        return Ok(());
                    }
                }
                self.each(subs)
            }
            "oneOf" | "allOf" => self.each(subs),
            "items" if value.is_array() => self.each(subs),
            "additionalItems" if !members.get("items").is_some_and(Value::is_array) => Err(
                r#"strict mode: "additionalItems" is ignored when "items" is not an array of schemas"#
                    .into(),
            ),
            "not" | "propertyNames" | "additionalProperties" | "contains" | "items"
            | "additionalItems" => self.check(value),
            "if" => {
                let branches = [members.get("then"), members.get("else")];
                let branches = branches.into_iter().flatten();
                if branches.clone().next().is_none() {
                    return Err(r#"strict mode: "if" without "then" and "else" is ignored"#.into());
                }
                // Without a branch to act on, the condition is not read either.
                match any_acts(branches.clone())? {
                    true => self.each(std::iter::once(value).chain(branches)),
                    false => Ok(()),
                }
            }
            "then" | "else" if !members.contains_key("if") => Err(format!(
                r#"strict mode: "{keyword}" without "if" is ignored"#
            )),
            "dependencies" => self.each(named.map(|(_, sub)| sub)),
            "properties" => {
                any_acts(named.clone().map(|(_, sub)| sub))?;
                self.each(named.map(|(_, sub)| sub))
            }
            "patternProperties" => {
                if !any_acts(named.clone().map(|(_, sub)| sub))? {
                    return Ok(());
                }
                let properties = members.get("properties").and_then(Value::as_object);
                for (pattern, sub) in named {
                    let regex = regex::Regex::new(pattern);
                    let matched = |name: &&String| regex.as_ref().is_ok_and(|r| r.is_match(name));
                    let mut names = properties.into_iter().flat_map(Map::keys);
                    if let Some(name) = names.find(matched) {
                        return Err(format!(
                            "strict mode: property {name} matches pattern {pattern} (use \
                             allowMatchingProperties)"
                        ));
                    }
                    self.check(sub)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Checks the schema that `reference` names. One that may name another document, or a place
    /// under an `$id`, is taken as it is.
    fn follow(&mut self, reference: &'a str) -> Result<(), String> {
        let id = self.root.get("$id").and_then(Value::as_str);
        let id = id.map(|id| id.strip_suffix('#').unwrap_or(id));
        let id = id.filter(|id| !id.is_empty());
        let target = match reference.strip_prefix('#') {
            _ if self.rebased || reference.is_empty() => return Ok(()),
            Some("" | "/") => return Ok(()),
            Some(pointer) if pointer.starts_with('/') => match decoded(pointer) {
                Some(pointer) => self.root.pointer(&pointer),
                None => return Ok(()),
            },
            None if id.is_some() || reference.starts_with("http://json-schema.org/") => {
                return Ok(())
            }
            _ => None,
        };
        let Some(target) = target else {
            let id = id.unwrap_or("#");
            return Err(format!("can't resolve reference {reference} from id {id}"));
        };
        match self.seen.insert(reference) {
            true => self.check(target),
            false => Ok(()),
        }
    }
}

/// Whether the validator acts on one of `schemas`, each of which it looks at.
fn any_acts<'a>(schemas: impl Iterator<Item = &'a Value>) -> Result<bool, String> {
    let mut any = false;
    for sub in schemas {
        any |= acts(sub)?;
    }
    Ok(any)
}

/// Refuses type names that are none, which only a definition can still hold, and a `nullable`
/// that does not go with them.
fn types(members: &Map<String, Value>) -> Result<(), String> {
    let declared = match members.get("type") {
        Some(Value::Array(names)) => names.as_slice(),
        Some(one) if !falsy(one) => std::slice::from_ref(one),
        _ => &[],
    };
    if !declared.iter().all(names_type) {
        let text = |name: &Value| name.as_str().map_or(name.to_string(), str::to_owned);
        let names: Vec<String> = declared.iter().map(text).collect();
        let names = names.join(",");
        return Err(format!("type must be JSONType or JSONType[]: {names}"));
    }
    let null = declared.iter().any(|name| name == "null");
    match members.get("nullable") {
        Some(Value::Bool(false)) if null => Err("type: null contradicts nullable: false".into()),
        Some(_) if declared.is_empty() => Err(r#""nullable" cannot be used without "type""#.into()),
        _ => Ok(()),
    }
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

/// The members the schema requires, but those every JavaScript object has.
fn names(members: &Map<String, Value>) -> Vec<&str> {
    let required = members.get("required").and_then(Value::as_array);
    required
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|name| !INHERITED.contains(name))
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

    /// The schemas of the recording that Ryuzi judges in another way, by what they hold:
    /// a `pattern` that is no regular expression, which it does not read, and a `$ref` that names
    /// another document, which it does not follow.
    const NOT_JUDGED: [&str; 4] = [
        r#""pattern":"(""#,
        r#""pattern":"[""#,
        r#""$ref":"other.json""#,
        r##""$ref":"http://json-schema.org/draft-07/schema#/definitions/none""##,
    ];

    /// Every schema recorded of the comparator is taken, or refused in its words
    /// (workflow-schema-print.json, schemas). The words for a schema no input can satisfy are
    /// Ryuzi's own.
    #[test]
    fn every_recorded_schema_is_taken_or_refused_as_recorded() {
        let recorded: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/background/workflow-schema-print.json"
        ))
        .unwrap();
        let mut wrong = Vec::new();
        let mut skipped = 0;
        for entry in recorded["schemas"].as_array().unwrap() {
            let schema = &entry["schema"];
            let text = schema.to_string();
            let same = match (check_agent_schema(schema), &entry["invalid"]) {
                (Ok(()), Value::Null) => entry["taken"] == true,
                (Err(Fault::Invalid(detail)), Value::String(words)) => detail == *words,
                (Err(Fault::Unusable(_)), Value::Null) => entry["unusable"].is_string(),
                _ => false,
            };
            if NOT_JUDGED.iter().any(|held| text.contains(held)) {
                assert_eq!(check_agent_schema(schema), Ok(()), "{text}");
                skipped += 1;
            } else if !same {
                wrong.push(format!("{entry}\n  {:?}", check_agent_schema(schema)));
            }
        }
        assert_eq!(skipped, NOT_JUDGED.len());
        assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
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
