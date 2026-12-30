//! The check of a StructuredOutput call's input against the JSON Schema `--json-schema` or a
//! workflow script's agent() call gave, with one validator for both, as the comparator words each
//! failure (tests/fixtures/print/json-schema-structured-output.json, the cases words-a, words-b,
//! words-c, coerce and schema-string; tests/fixtures/background/workflow-schema-print.json,
//! answers): the failing value's JSON pointer, `root` for the input itself, then the keyword's
//! words, in the order the comparator checks the keywords.

use std::sync::LazyLock;
use std::thread;

use serde_json::{Map, Number, Value};

use super::notebook::js_number as js;

mod agent;
mod refs;
pub use agent::{check_agent_schema, Fault};
use refs::{Lost, Refs};

/// ECMAScript regular expressions, as the validator reads `pattern` and `patternProperties`:
/// whether `pattern`, read with `flags`, matches somewhere in `text`. Err: why it is no regular
/// expression, in the comparator's words.
pub type Patterns = fn(pattern: &str, flags: &str, text: &str) -> Result<bool, String>;

/// What stands for the whole result when a schema's references lead around one value
/// (workflow-schema-print.json, answers) or on through too many schemas.
const ENDLESS: &str = "Maximum call stack size exceeded.";

/// How many schemas are read one within another, references followed, and the stack that holds
/// them. The comparator goes on until its engine's stack ends; this is far more than an answer
/// as deep as JSON can be asks of a schema.
const LEVELS: usize = 2_000;
const STACK: usize = 64 * 1024 * 1024;

/// Runs `walk`, which reads up to [`LEVELS`] schemas one within another, on a stack that holds
/// them.
fn deep<T: Send>(walk: impl FnOnce() -> Result<T, String> + Send) -> Result<T, String> {
    thread::scope(|scope| {
        let walking = thread::Builder::new()
            .name("schema".into())
            .stack_size(STACK)
            .spawn_scoped(scope, walk);
        walking.map_or(Err(ENDLESS.to_owned()), |walking| {
            walking
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        })
    })
}

/// The names every JavaScript object has: the comparator finds such a member in any object
/// (chunk-wvbg23tp.js `E`; answers, a required `constructor`).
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

/// Stands for what the comparator reads of an object for an inherited member it does not hold:
/// a function, a value of no JSON type. It is told by its address.
static FUNCTION: LazyLock<Value> = LazyLock::new(|| Value::String("\0function".into()));

/// Whether the validator acts on `keyword`.
fn ruled(keyword: &str) -> bool {
    agent::RULES.iter().any(|(name, _)| *name == keyword)
}

/// Whether the validator passes over `schema`, which admits every value.
fn idle(schema: &Value) -> bool {
    match schema {
        Value::Object(members) => !members.keys().any(|keyword| ruled(keyword)),
        other => *other == Value::Bool(true),
    }
}

/// Each way `data` fails `schema`, as `<path>: <words>`, in the comparator's order; none when it
/// satisfies it. Err: the words that stand for the whole check.
pub fn validate(schema: &Value, data: &Value, patterns: Patterns) -> Result<Vec<String>, String> {
    let failures = deep(|| {
        // A schema the comparator refuses for its `$id`s is checked with those read before.
        let (refs, _) = Refs::of(schema);
        let base = refs.base().to_owned();
        let mut check = Check {
            refs,
            patterns,
            level: 0,
        };
        let mut failures = Vec::new();
        check
            .at(schema, &base, data, "", &mut failures)
            .map_err(|Endless| ENDLESS.to_owned())?;
        Ok(failures)
    })?;
    Ok(failures
        .into_iter()
        .map(|(path, words)| match path.as_str() {
            "" => format!("root: {words}"),
            path => format!("{path}: {words}"),
        })
        .collect())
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

/// More than [`LEVELS`] schemas one within another: references that lead back to the value they
/// were checking, or on and on.
struct Endless;

type Walked = Result<(), Endless>;

/// One check of one value.
struct Check<'a> {
    refs: Refs<'a>,
    patterns: Patterns,
    /// How many schemas are being checked now, one within another.
    level: usize,
}

impl<'a> Check<'a> {
    /// Adds each way `data`, at `path`, fails `schema`, which stands in one whose references are
    /// read from `base`.
    fn value(
        &mut self,
        schema: &'a Value,
        base: &str,
        data: &Value,
        path: &str,
        out: &mut Failures,
    ) -> Walked {
        self.at(schema, &refs::within(schema, base), data, path, out)
    }

    /// Adds each way `data`, at `path`, fails `schema`, whose references are read from `base`:
    /// the checks of every type first, then those of numbers, strings, arrays and objects. A
    /// wrong type is told first, but where the schema has keywords of its one type, in their
    /// place.
    fn at(
        &mut self,
        schema: &'a Value,
        base: &str,
        data: &Value,
        path: &str,
        out: &mut Failures,
    ) -> Walked {
        let members = match schema {
            Value::Object(members) => members,
            Value::Bool(false) => {
                out.push((path.into(), "boolean schema is false".into()));
                return Ok(());
            }
            _ => return Ok(()),
        };
        if idle(schema) {
            return Ok(());
        }
        if self.level == LEVELS {
            return Err(Endless);
        }
        self.level += 1;
        let walked = self.keywords(members, base, data, path, out);
        self.level -= 1;
        walked
    }

    /// Adds each way `data`, at `path`, fails the keywords `members` of a schema.
    fn keywords(
        &mut self,
        members: &'a Map<String, Value>,
        base: &str,
        data: &Value,
        path: &str,
        out: &mut Failures,
    ) -> Walked {
        let alone = !members
            .keys()
            .any(|keyword| keyword != "$ref" && ruled(keyword));
        if alone {
            return self.follow(members, base, data, path, out);
        }
        let admitted = admitted(members);
        let wrong = !admitted.is_empty() && !admitted.iter().any(|kind| is(data, kind));
        let has = |keys: &[&str]| keys.iter().any(|key| members.contains_key(*key));
        // `format` is a keyword of numbers as of strings.
        let formatted = |kind: &str| kind == "number" && members.contains_key("format");
        let deferred = match admitted.as_slice() {
            [one] if own_keywords(one).is_some_and(has) || formatted(one) => Some(*one),
            _ => None,
        };
        // The comparator adds a nullable schema's null to a list of types, not to one name.
        let told = match members.get("type") {
            Some(Value::String(one)) => one.clone(),
            _ => admitted.join(","),
        };
        let type_error = || (path.to_owned(), format!("must be {told}"));
        if wrong && deferred.is_none() {
            out.push(type_error());
        }
        self.any_type(members, base, data, path, out)?;
        for kind in ["number", "string", "array", "object"] {
            if !is(data, kind) {
                if wrong && deferred == Some(kind) {
                    out.push(type_error());
                }
                continue;
            }
            match data {
                Value::Number(number) => numbers(members, number, path, out),
                Value::String(text) => self.string(members, text, path, out),
                Value::Array(items) => self.array(members, base, items, path, out)?,
                Value::Object(object) => self.object(members, base, data, object, path, out)?,
                _ => {}
            }
        }
        Ok(())
    }

    /// Checks `data` against what the `$ref` of `members` names; nothing where it names nothing.
    fn follow(
        &mut self,
        members: &'a Map<String, Value>,
        base: &str,
        data: &Value,
        path: &str,
        out: &mut Failures,
    ) -> Walked {
        let Some(reference) = members.get("$ref").and_then(Value::as_str) else {
            return Ok(());
        };
        let (target, base) = match self.refs.find(reference, base) {
            Ok(found) => found,
            Err(Lost::Unknown) => return Ok(()),
            Err(Lost::Endless) => return Err(Endless),
        };
        self.at(target, &base, data, path, out)
    }

    /// The failures of `data` against `schema`, apart from those of the schema around it; none
    /// when it satisfies it.
    fn apart(
        &mut self,
        schema: &'a Value,
        base: &str,
        data: &Value,
        path: &str,
    ) -> Result<Failures, Endless> {
        let mut failed = Vec::new();
        self.value(schema, base, data, path, &mut failed)?;
        Ok(failed)
    }

    /// The checks that hold for every type: `$ref`, const, enum, not, anyOf, oneOf, allOf and if.
    /// A failed anyOf or oneOf reports its branches' failures before its own.
    fn any_type(
        &mut self,
        schema: &'a Map<String, Value>,
        base: &str,
        data: &Value,
        path: &str,
        out: &mut Failures,
    ) -> Walked {
        self.follow(schema, base, data, path, out)?;
        if let Some(constant) = schema.get("const") {
            if !equal(constant, data) {
                let constant = shortened(&constant.to_string(), VALUE_UNITS);
                let words = format!("must be equal to constant: {constant}");
                out.push((path.into(), words));
            }
        }
        if let Some(Value::Array(allowed)) = schema.get("enum") {
            if !allowed.iter().any(|value| equal(value, data)) {
                let allowed = Value::Array(allowed.clone()).to_string();
                let allowed = shortened(&allowed, VALUE_UNITS);
                let words = format!("must be equal to one of the allowed values: {allowed}");
                out.push((path.into(), words));
            }
        }
        if let Some(not) = schema.get("not") {
            if idle(not) || self.apart(not, base, data, path)?.is_empty() {
                out.push((path.into(), "must NOT be valid".into()));
            }
        }
        // A branch that admits every value leaves the others unread.
        if let Some(Value::Array(branches)) = schema.get("anyOf") {
            if !branches.iter().any(idle) {
                let mut failed = Vec::new();
                let mut passed = false;
                for branch in branches {
                    let mut own = self.apart(branch, base, data, path)?;
                    passed = own.is_empty();
                    if passed {
                        break;
                    }
                    failed.append(&mut own);
                }
                if !passed {
                    out.append(&mut failed);
                    out.push((path.into(), "must match a schema in anyOf".into()));
                }
            }
        }
        if let Some(Value::Array(branches)) = schema.get("oneOf") {
            let mut failed = Vec::new();
            let mut passed = 0;
            for branch in branches {
                let mut own = self.apart(branch, base, data, path)?;
                passed += usize::from(own.is_empty());
                if passed == 2 {
                    break;
                }
                failed.append(&mut own);
            }
            if passed != 1 {
                out.append(&mut failed);
                out.push((path.into(), "must match exactly one schema in oneOf".into()));
            }
        }
        if let Some(Value::Array(branches)) = schema.get("allOf") {
            for branch in branches {
                self.value(branch, base, data, path, out)?;
            }
        }
        let branch = |name: &str| schema.get(name).filter(|sub| !idle(sub));
        if let Some(condition) = schema.get("if") {
            if branch("then").or(branch("else")).is_some() {
                let met = self.apart(condition, base, data, path)?.is_empty();
                let name = if met { "then" } else { "else" };
                if let Some(sub) = branch(name) {
                    let before = out.len();
                    self.value(sub, base, data, path, out)?;
                    if out.len() > before {
                        out.push((path.into(), format!("must match \"{name}\" schema")));
                    }
                }
            }
        }
        Ok(())
    }

    fn string(&self, schema: &Map<String, Value>, text: &str, path: &str, out: &mut Failures) {
        let length = text.chars().count();
        limit(schema, ("maxLength", "characters"), length, path, out);
        limit(schema, ("minLength", "characters"), length, path, out);
        if let Some(pattern) = schema.get("pattern").and_then(Value::as_str) {
            if (self.patterns)(pattern, "u", text) == Ok(false) {
                out.push((path.into(), format!("must match pattern \"{pattern}\"")));
            }
        }
    }

    fn array(
        &mut self,
        schema: &'a Map<String, Value>,
        base: &str,
        items: &[Value],
        path: &str,
        out: &mut Failures,
    ) -> Walked {
        limit(schema, ("maxItems", "items"), items.len(), path, out);
        limit(schema, ("minItems", "items"), items.len(), path, out);
        let at = |index: usize| format!("{path}/{index}");
        match schema.get("items") {
            Some(Value::Array(tuple)) => {
                match schema.get("additionalItems") {
                    Some(Value::Bool(false)) if items.len() > tuple.len() => {
                        let words = format!("must NOT have more than {} items", tuple.len());
                        out.push((path.into(), words));
                    }
                    Some(more) if *more != Value::Bool(false) => {
                        for (index, item) in items.iter().enumerate().skip(tuple.len()) {
                            self.value(more, base, item, &at(index), out)?;
                        }
                    }
                    _ => {}
                }
                for (index, (item, sub)) in items.iter().zip(tuple).enumerate() {
                    self.value(sub, base, item, &at(index), out)?;
                }
            }
            Some(sub) => {
                for (index, item) in items.iter().enumerate() {
                    self.value(sub, base, item, &at(index), out)?;
                }
            }
            None => {}
        }
        if let Some(contains) = schema.get("contains") {
            let before = out.len();
            let mut found = false;
            for (index, item) in items.iter().enumerate() {
                let mut own = self.apart(contains, base, item, &at(index))?;
                found = own.is_empty();
                if found {
                    break;
                }
                out.append(&mut own);
            }
            match found {
                true => out.truncate(before),
                false => out.push((path.into(), "must contain at least 1 valid item(s)".into())),
            }
        }
        if schema.get("uniqueItems") == Some(&Value::Bool(true)) {
            if let Some((first, second)) = duplicate(schema, items) {
                let words = format!(
                    "must NOT have duplicate items (items ## {first} and {second} are identical)"
                );
                out.push((path.into(), words));
            }
        }
        Ok(())
    }

    /// The checks of the object `data`, whose members are `members`.
    fn object(
        &mut self,
        schema: &'a Map<String, Value>,
        base: &str,
        data: &Value,
        members: &Map<String, Value>,
        path: &str,
        out: &mut Failures,
    ) -> Walked {
        let count = members.len();
        limit(schema, ("maxProperties", "properties"), count, path, out);
        limit(schema, ("minProperties", "properties"), count, path, out);
        let required = schema.get("required").and_then(Value::as_array);
        for name in required.into_iter().flatten().filter_map(Value::as_str) {
            if !present(members, name) {
                out.push((path.into(), format!("must have required property '{name}'")));
            }
        }
        if let Some(names) = schema.get("propertyNames") {
            for name in members.keys() {
                let mut failed = self.apart(names, base, &Value::String(name.clone()), path)?;
                if !failed.is_empty() {
                    // The path names the object, so the comparator counts no characters there.
                    for (_, words) in &mut failed {
                        let got = words.rfind(" (got ");
                        if let Some(at) = got.filter(|_| words.starts_with("must NOT have ")) {
                            words.truncate(at);
                        }
                    }
                    out.append(&mut failed);
                    out.push((path.into(), "property name must be valid".into()));
                }
            }
        }
        let properties = schema.get("properties").and_then(Value::as_object);
        let patterns = schema.get("patternProperties").and_then(Value::as_object);
        let test = self.patterns;
        let matches = |pattern: &str, name: &str| test(pattern, "u", name) == Ok(true);
        if let Some(extra) = schema.get("additionalProperties").filter(|sub| !idle(sub)) {
            for (name, value) in members {
                let declared = properties.is_some_and(|named| named.contains_key(name))
                    || (patterns.into_iter().flatten()).any(|(pattern, _)| matches(pattern, name));
                if declared {
                    continue;
                }
                if *extra == Value::Bool(false) {
                    let name = shortened(name, NAME_UNITS);
                    let words =
                        format!("must NOT have additional properties ('{name}' is not allowed)");
                    out.push((path.into(), words));
                } else {
                    self.value(extra, base, value, &pointer(path, name), out)?;
                }
            }
        }
        self.dependencies(schema, base, data, members, path, out)?;
        for (name, sub) in properties.into_iter().flatten() {
            let value = match members.get(name) {
                None if name != "__proto__" && present(members, name) => &*FUNCTION,
                Some(value) => value,
                None => continue,
            };
            self.value(sub, base, value, &pointer(path, name), out)?;
        }
        for (pattern, sub) in patterns.into_iter().flatten() {
            for (name, value) in members.iter().filter(|(name, _)| matches(pattern, name)) {
                self.value(sub, base, value, &pointer(path, name), out)?;
            }
        }
        Ok(())
    }

    /// The members each present member asks for, then the schemas each one applies.
    fn dependencies(
        &mut self,
        schema: &'a Map<String, Value>,
        base: &str,
        data: &Value,
        members: &Map<String, Value>,
        path: &str,
        out: &mut Failures,
    ) -> Walked {
        let Some(Value::Object(dependencies)) = schema.get("dependencies") else {
            return Ok(());
        };
        let asked = dependencies
            .iter()
            .filter(|(property, _)| present(members, property));
        for (property, names) in asked.clone() {
            let Value::Array(names) = names else {
                continue;
            };
            let names: Vec<&str> = names.iter().filter_map(Value::as_str).collect();
            let noun = if names.len() == 1 {
                "property"
            } else {
                "properties"
            };
            let all = names.join(", ");
            for _ in names.iter().filter(|name| !present(members, name)) {
                let words = format!("must have {noun} {all} when property {property} is present");
                out.push((path.into(), words));
            }
        }
        for (_, sub) in asked.filter(|(_, sub)| !sub.is_array()) {
            self.value(sub, base, data, path, out)?;
        }
        Ok(())
    }
}

/// The most UTF-16 code units a failure's words give of a member's name and of the values a
/// keyword allows (chunk-wvbg23tp.js `ke`, `Z`).
const NAME_UNITS: usize = 80;
const VALUE_UNITS: usize = 300;

/// `text`, or its first `most` UTF-16 code units, a surrogate pair cut in two dropped, and `…`.
fn shortened(text: &str, most: usize) -> String {
    let mut units = 0;
    let fits = text.char_indices().find(|(_, c)| {
        units += c.len_utf16();
        units > most
    });
    match fits {
        Some((end, _)) => format!("{}\u{2026}", &text[..end]),
        None => text.to_owned(),
    }
}

/// Whether the comparator finds a member `name` in the object of `members`.
fn present(members: &Map<String, Value>, name: &str) -> bool {
    members.contains_key(name) || INHERITED.contains(&name)
}

/// The type names `kind` gives: one, or a list.
fn types(kind: Option<&Value>) -> Vec<&str> {
    match kind {
        Some(Value::String(one)) => vec![one.as_str()],
        Some(Value::Array(many)) => many.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// The types `schema` admits: those it declares, and null when it is nullable.
fn admitted(schema: &Map<String, Value>) -> Vec<&str> {
    let mut kinds = types(schema.get("type"));
    let nullable = schema.get("nullable") == Some(&Value::Bool(true));
    if nullable && !kinds.is_empty() && !kinds.contains(&"null") {
        kinds.push("null");
    }
    kinds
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
    if std::ptr::eq(data, &*FUNCTION) {
        return false;
    }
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
        // The comparator allows a quotient this far from a whole number, and none by 0.
        let times = value / step;
        if step == 0.0 || (times - times.round()).abs() > 1e-6 {
            out.push((path.into(), format!("must be multiple of {}", js(step))));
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

/// The two indexes of the equal items the comparator's check names, in its order. Items of simple
/// declared types are looked up from the end, the later index first; others are compared in
/// pairs from the end, the earlier index first.
fn duplicate(schema: &Map<String, Value>, items: &[Value]) -> Option<(usize, usize)> {
    let items_of = schema.get("items").and_then(Value::as_object);
    let declared = items_of.map(admitted).unwrap_or_default();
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Stands for the ECMAScript engine, which the adapter's tests use.
    fn plain(pattern: &str, _: &str, text: &str) -> Result<bool, String> {
        regex::Regex::new(pattern)
            .map(|regex| regex.is_match(text))
            .map_err(|error| error.to_string())
    }

    fn failures(schema: &Value, data: &Value) -> Vec<String> {
        validate(schema, data, plain).unwrap()
    }

    fn words(schema: Value, data: Value) -> String {
        failures(&schema, &data).join(", ")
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
            failures(&schema, &json!({"name":"Ada"})),
            Vec::<String>::new()
        );
        assert_eq!(
            failures(&wide(), &json!({"name":"Ada","age":36})),
            Vec::<String>::new()
        );
        assert_eq!(failures(&keywords(), &json!({})), Vec::<String>::new());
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

    /// What the validator reads of a schema beside its words (chunk-ketkdk7y.js `Te`, `uniqueItems`
    /// and `multipleOf`; source only, unmeasured): a nullable list of types takes null into the
    /// list, nullable items may be equal nulls and nothing is a multiple of 0.
    #[test]
    fn nullable_counts_as_a_type_and_nothing_is_a_multiple_of_zero() {
        let of = |member: Value| json!({"type":"object","properties":{"a":{"$ref":"#/$defs/a"}},"$defs":{"a":member}});
        for (member, answer, failure) in [
            (
                json!({"type":["string"],"nullable":true,"minLength":2}),
                json!(5),
                "/a: must be string,null",
            ),
            (
                json!({"items":{"type":"string","nullable":true},"uniqueItems":true}),
                json!([null, "x", null]),
                "/a: must NOT have duplicate items (items ## 2 and 0 are identical)",
            ),
            (
                json!({"type":"number","multipleOf":0}),
                json!(5),
                "/a: must be multiple of 0",
            ),
        ] {
            assert_eq!(words(of(member), json!({ "a": answer })), failure);
        }
    }

    /// The references of a schema that has an `$id` are read from it, once: a folder in it does
    /// not count twice (chunk-ketkdk7y.js `X`; source only, unmeasured).
    #[test]
    fn an_answer_is_checked_through_a_reference_in_a_schema_with_a_relative_id() {
        let schema = json!({"$id":"http://x.test/s.json","properties":{"a":{"$ref":"sub/z.json"}},
            "definitions":{"z":{"$id":"sub/z.json","properties":{"b":{"$ref":"#/definitions/t"}},
                "definitions":{"t":{"type":"string"}}}}});
        assert_eq!(
            words(schema.clone(), json!({"a":{"b":5}})),
            "/a/b: must be string"
        );
        assert_eq!(words(schema, json!({"a":{"b":"x"}})), "");
    }

    /// A schema of `links` definitions, each of which refers to the next.
    fn chain(links: usize) -> Value {
        let mut defs = Map::new();
        for n in 0..links {
            let next = json!({"allOf":[{"$ref":format!("#/$defs/d{}", n + 1)}]});
            defs.insert(format!("d{n}"), next);
        }
        defs.insert(format!("d{links}"), json!({"type":"integer"}));
        json!({"type":"object","properties":{"a":{"$ref":"#/$defs/d0"}},"$defs":defs})
    }

    /// References that lead on without end give the comparator's words, not the end of the
    /// process; a chain that a schema can sensibly have, and a tree as deep as JSON can be, are
    /// followed to their end.
    #[test]
    fn a_long_chain_of_references_ends_in_words() {
        let judged = std::thread::spawn(|| {
            let long = chain(20_000);
            let tree = json!({"type":"object","properties":{"a":{"$ref":"#/$defs/t"}},
                "$defs":{"t":{"allOf":[{"$ref":"#/$defs/u"}]},
                    "u":{"properties":{"n":{"$ref":"#/$defs/t"},"v":{"type":"integer"}}}}});
            let mut deep = json!({"v":"x"});
            for _ in 0..120 {
                deep = json!({ "n": deep });
            }
            (
                check_agent_schema(&long, plain),
                validate(&long, &json!({"a":"x"}), plain),
                check_agent_schema(&chain(100), plain),
                failures(&chain(100), &json!({"a":"x"})),
                failures(&tree, &json!({ "a": deep })).len(),
            )
        })
        .join()
        .unwrap();
        assert_eq!(judged.0, Err(Fault::Invalid(ENDLESS.into())));
        assert_eq!(judged.1, Err(ENDLESS.into()));
        assert_eq!(judged.2, Ok(()));
        assert_eq!(judged.3, ["/a: must be integer"]);
        assert_eq!(judged.4, 1);
    }

    /// A bound is written as JavaScript writes a number.
    #[test]
    fn a_bound_is_written_as_javascript_writes_it() {
        for (bound, written) in [
            (1e-7, "1e-7"),
            (1e20, "100000000000000000000"),
            (1e21, "1e+21"),
        ] {
            assert_eq!(
                words(json!({ "exclusiveMinimum": bound }), json!(-1)),
                format!("root: must be > {written}")
            );
        }
    }

    /// The comparator finds a function where an object lacks a member every JavaScript object
    /// inherits, and checks it against the member's schema (chunk-ketkdk7y.js `properties`;
    /// source only, unmeasured).
    #[test]
    fn a_missing_member_of_an_inherited_name_is_checked() {
        let schema = json!({"properties":{"constructor":{"type":"string","minLength":1},
            "toString":{"description":"d"},"valueOf":{"enum":["x"]},"__proto__":{"type":"string"}}});
        assert_eq!(
            words(schema.clone(), json!({})),
            "/constructor: must be string, /valueOf: must be equal to one of the allowed values: \
             [\"x\"]"
        );
        assert_eq!(words(schema, json!({"constructor":"a","valueOf":"x"})), "");
    }

    /// A member name is cut at 80 UTF-16 code units and the allowed values at 300, a surrogate
    /// pair cut in two dropped (chunk-wvbg23tp.js `ke`, `Z`; source only, unmeasured).
    #[test]
    fn a_long_name_and_long_allowed_values_are_cut() {
        let closed = json!({"type":"object","additionalProperties":false});
        let name = format!("{}\u{1F600}tail", "n".repeat(79));
        assert_eq!(
            words(closed, json!({ name: 1 })),
            format!(
                "root: must NOT have additional properties ('{}\u{2026}' is not allowed)",
                "n".repeat(79)
            )
        );
        let long = "v".repeat(400);
        let cut = format!("\"{}\u{2026}", "v".repeat(299));
        assert_eq!(
            words(json!({"const": long.clone()}), json!(1)),
            format!("root: must be equal to constant: {cut}")
        );
        assert_eq!(
            words(json!({"enum": [long]}), json!(1)),
            format!(
                "root: must be equal to one of the allowed values: [\"{}\u{2026}",
                "v".repeat(298)
            )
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
            failures(&schema, &Value::Object(input)),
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
