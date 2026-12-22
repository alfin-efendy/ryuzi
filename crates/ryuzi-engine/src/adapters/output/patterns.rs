//! A schema's `pattern` and `patternProperties` read as ECMAScript regular expressions by the
//! QuickJS that runs workflow scripts (ADR 0088), with the words the comparator's engine has for
//! one that is none (tests/fixtures/background/workflow-schema-print.json, schemas).

use rquickjs::{qjs, Context, Function, Runtime};

thread_local! {
    static ENGINE: Option<(Runtime, Context)> = Runtime::new().ok().and_then(|runtime| {
        let context = Context::full(&runtime).ok()?;
        Some((runtime, context))
    });
}

/// Whether `pattern`, read with `flags`, matches somewhere in `text`. Err: why it is no regular
/// expression.
pub fn test(pattern: &str, flags: &str, text: &str) -> Result<bool, String> {
    ENGINE.with(|engine| {
        let Some((_, context)) = engine else {
            return Err("there is no engine to read it".to_owned());
        };
        context.with(|ctx| {
            // The engine bounds its stack from where it was made, and a schema is read far below
            // that: count from here.
            // SAFETY: the context and its runtime live, and are used, on this thread alone.
            unsafe { qjs::JS_UpdateStackTop(qjs::JS_GetRuntime(ctx.as_raw().as_ptr())) };
            let found = ctx
                .eval::<Function, _>(
                    "(pattern, flags, text) => new RegExp(pattern, flags).test(text)",
                )
                .and_then(|matches| matches.call::<_, bool>((pattern, flags, text)));
            found.map_err(|error| {
                let thrown = ctx.catch();
                let message = thrown
                    .as_exception()
                    .and_then(|exception| exception.message());
                match message {
                    Some(message) => words(&message, pattern),
                    None => error.to_string(),
                }
            })
        })
    })
}

/// The comparator's words for what QuickJS says of `pattern`, where several of the comparator's
/// failures share one of QuickJS's messages, told apart by the pattern.
fn words(message: &str, pattern: &str) -> String {
    let trailing = pattern.chars().rev().take_while(|&c| c == '\\').count();
    let words = match message {
        "expecting ')'" => "missing )",
        "extraneous characters at the end" => "unmatched parentheses",
        "nothing to repeat" => "nothing to repeat",
        "invalid repetition count" if out_of_order(pattern) => {
            "numbers out of order in {} quantifier"
        }
        "invalid repetition count" => "incomplete {} quantifier for Unicode pattern",
        "invalid group name" | "expecting group name" => "invalid group specifier name",
        "duplicate group name" => "duplicate group specifier name",
        "group name not defined" => r"invalid \k<> named backreference",
        "back reference out of range in regular expression" => {
            "invalid backreference for Unicode pattern"
        }
        "invalid group" | "invalid modifiers" | "expecting ':'" => {
            "unrecognized character after (?"
        }
        "unknown unicode property name"
        | "unknown unicode property value"
        | "unknown unicode general category"
        | "unknown unicode script"
        | r"expecting '{' after \p"
        | "expecting '}'" => "invalid property expression",
        "invalid class range" if ranges_a_class(pattern) => {
            "invalid range in character class for Unicode pattern"
        }
        "invalid class range" => "range out of order in character class",
        "invalid escape sequence in regular expression" if pattern.contains(r"\c") => {
            r"invalid \c escape for Unicode pattern"
        }
        "invalid escape sequence in regular expression" if pattern.contains(r"\u{") => {
            r"invalid Unicode code point \u{} escape"
        }
        "invalid escape sequence in regular expression"
        | "invalid decimal escape in regular expression" => {
            "invalid escaped character for Unicode pattern"
        }
        "unexpected end" if trailing % 2 == 1 => r"\ at end of pattern",
        "unexpected end" => "missing terminating ] for character class",
        "syntax error" if pattern.contains('{') => "incomplete {} quantifier for Unicode pattern",
        "syntax error" => "unmatched ] or } bracket for Unicode pattern",
        other => other,
    };
    words.to_owned()
}

/// Whether a `[…]` of `pattern` has a class such as `\d` at an end of a range.
fn ranges_a_class(pattern: &str) -> bool {
    pattern.split('[').skip(1).any(|rest| {
        let inside = rest.split(']').next().unwrap_or_default();
        [r"\d", r"\D", r"\s", r"\S", r"\w", r"\W"]
            .iter()
            .any(|class| {
                inside.contains(&format!("{class}-")) || inside.contains(&format!("-{class}"))
            })
    })
}

/// Whether a `{least,most}` of `pattern` has `least` above `most`.
fn out_of_order(pattern: &str) -> bool {
    pattern.split('{').skip(1).any(|quantifier| {
        let bounds = quantifier.split_once('}').map(|(bounds, _)| bounds);
        let bounds = bounds.and_then(|bounds| bounds.split_once(','));
        let number = |digits: &str| digits.parse::<u64>().ok();
        bounds.is_some_and(|(least, most)| {
            (number(least).zip(number(most))).is_some_and(|(least, most)| least > most)
        })
    })
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::test;
    use crate::domain::json_schema::{check_agent_schema, validate, Fault};

    fn recorded(member: &str) -> Vec<Value> {
        let recorded: Value = serde_json::from_str(include_str!(
            "../../../../../tests/fixtures/background/workflow-schema-print.json"
        ))
        .unwrap();
        recorded[member].as_array().unwrap().clone()
    }

    /// Every schema recorded of the comparator is taken, or refused in its words; the words for a
    /// schema no input can satisfy are Ryuzi's own.
    #[test]
    fn every_recorded_schema_is_taken_or_refused_as_recorded() {
        let mut wrong = Vec::new();
        for entry in recorded("schemas") {
            let judged = check_agent_schema(&entry["schema"], test);
            let same = match (&judged, &entry["invalid"]) {
                (Ok(()), Value::Null) => entry["taken"] == true,
                (Err(Fault::Invalid(detail)), Value::String(words)) => detail == words,
                (Err(Fault::Unusable(_)), Value::Null) => entry["unusable"].is_string(),
                _ => false,
            };
            if !same {
                wrong.push(format!("{entry}\n  {judged:?}"));
            }
        }
        assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
    }

    /// Whether a property's name also matches a pattern is asked without the `u` flag, under which
    /// `\p{L}` is a text (chunk-ketkdk7y.js `patternProperties`; source only, unmeasured).
    #[test]
    fn a_property_matches_a_pattern_as_read_without_the_u_flag() {
        let of = |pattern: &str| {
            serde_json::json!({"type": "object", "properties": {"a-b": {"type": "string"}},
                "patternProperties": {pattern: {"type": "string"}}})
        };
        assert_eq!(check_agent_schema(&of(r"^[\p{Ll}-]+$"), test), Ok(()));
        for (pattern, detail) in [
            (
                r"^a\-b$",
                r"strict mode: property a-b matches pattern ^a\-b$ (use allowMatchingProperties)",
            ),
            (
                r"^c\-d$",
                "Invalid regular expression: invalid escaped character for Unicode pattern",
            ),
        ] {
            assert_eq!(
                check_agent_schema(&of(pattern), test),
                Err(Fault::Invalid(detail.to_owned()))
            );
        }
    }

    /// The engine takes what ECMAScript takes under the `u` flag, and refuses the rest.
    #[test]
    fn a_pattern_is_read_as_ecmascript_reads_it_with_the_u_flag() {
        for (pattern, text) in [
            (r"^[\w.-]+@[\w.-]+\.\w{2,}$", "a.b@c.org"),
            (r"^https?:\/\/\S+$", "https://x.test"),
            (r"^\d{4}-\d{2}-\d{2}$", "2026-01-02"),
            (r"^[\-_]$", "-"),
            (r"^[\w-]+$", "a-b"),
            (r"^[^\]]$", "x"),
            (r"^\$\{x\}$", "${x}"),
            (r"^(?<y>\d)\k<y>\1$", "111"),
            (r"^(?:(?<n>a)|(?<n>b))$", "b"),
            (r"(?<!a)b", "cb"),
            (r"^[\u4e00-\u9fa5]$", "\u{4e2d}"),
            (r"^\u{1F600}$", "\u{1F600}"),
            ("^.$", "\u{1F600}"),
            (r"^\p{Lu}\p{Script=Greek}$", "A\u{3b1}"),
            (r"^\P{L}[\p{L}\d]$", "1a"),
            (r"^\x41\cA\0$", "A\u{1}\u{0}"),
            (r"\bfoo\b", "a foo"),
            ("", "x"),
        ] {
            assert_eq!(test(pattern, "u", text), Ok(true), "{pattern}");
        }
        for pattern in [
            r"\_", r"\@", r"\:", r"\#", r"\ ", r"\'", r"\,", r"\%", r"[\@]", r"[\w-.]", r"[a-\d]",
            r"\8", r"\01", r"\u12", r"\k", r"(?=a)*", "a{1", "(?a)",
        ] {
            assert!(test(pattern, "u", "").is_err(), "{pattern}");
        }
    }

    /// A range out of order is told as such beside a class of its own.
    #[test]
    fn a_range_out_of_order_is_told_apart_from_a_class_in_a_range() {
        let class = "invalid range in character class for Unicode pattern";
        let order = "range out of order in character class";
        for (pattern, detail) in [
            (r"\d[z-a]", order),
            (r"[z-a]\w+", order),
            (r"[\w-.]", class),
            (r"[a-\d]", class),
        ] {
            let judged = test(pattern, "u", "");
            assert_eq!(judged, Err(detail.to_owned()), "{pattern}");
        }
    }

    /// A pattern is read as well far down in a schema or an answer as at its top: the engine counts
    /// its stack from where it is used, not from where it was first used.
    #[test]
    fn a_pattern_is_read_however_deep_it_stands() {
        use serde_json::json;
        let mut defs = serde_json::Map::new();
        for n in 0..900 {
            let next = json!({"$ref": format!("#/$defs/d{}", n + 1)});
            defs.insert(format!("d{n}"), json!({"patternProperties": {"^a$": next}}));
        }
        defs.insert("d900".into(), json!({"type": "string"}));
        let chain =
            json!({"type": "object", "properties": {"a": {"$ref": "#/$defs/d0"}}, "$defs": defs});
        let tree = json!({"patternProperties": {"^a$": {"$ref": "#/$defs/t"}}, "$defs": {
            "t": {"pattern": "^y$", "allOf": [{"$ref": "#/$defs/u"}]},
            "u": {"patternProperties": {"^a$": {"$ref": "#/$defs/t"}}}}});
        let mut answer = json!("x");
        for _ in 0..120 {
            answer = json!({ "a": answer });
        }
        let failure = format!("{}: must match pattern \"^y$\"", "/a".repeat(120));
        assert_eq!(
            (
                check_agent_schema(&chain, test),
                validate(&tree, &answer, test)
            ),
            (Ok(()), Ok(vec![failure]))
        );
    }

    /// Every recorded answer is taken, or refused in the comparator's words and order.
    #[test]
    fn every_recorded_answer_is_judged_as_recorded() {
        let mut wrong = Vec::new();
        for entry in recorded("answers") {
            let judged = match validate(&entry["schema"], &entry["answer"], test) {
                Ok(failures) if failures.is_empty() => None,
                Ok(failures) => Some(format!(
                    "Output does not match required schema: {}",
                    failures.join(", ")
                )),
                Err(words) => Some(words),
            };
            if judged.as_deref() != entry["error"].as_str() {
                wrong.push(format!("{entry}\n  {judged:?}"));
            }
        }
        assert!(wrong.is_empty(), "{}:\n{}", wrong.len(), wrong.join("\n"));
    }
}
