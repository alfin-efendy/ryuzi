//! A schema's `pattern` and `patternProperties` read as ECMAScript regular expressions with the
//! `u` flag, by the QuickJS that runs workflow scripts (ADR 0088), with the words the
//! comparator's engine has for one that is none
//! (tests/fixtures/background/workflow-schema-print.json, schemas).

use rquickjs::{Context, Function, Runtime};

thread_local! {
    static ENGINE: Option<(Runtime, Context)> = Runtime::new().ok().and_then(|runtime| {
        let context = Context::full(&runtime).ok()?;
        Some((runtime, context))
    });
}

/// Whether `pattern` matches somewhere in `text`. Err: why it is no regular expression.
pub fn test(pattern: &str, text: &str) -> Result<bool, String> {
    ENGINE.with(|engine| {
        let Some((_, context)) = engine else {
            return Err("there is no engine to read it".to_owned());
        };
        context.with(|ctx| {
            let found = ctx
                .eval::<Function, _>("(pattern, text) => new RegExp(pattern, 'u').test(text)")
                .and_then(|matches| matches.call::<_, bool>((pattern, text)));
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
        "invalid class range"
            if [r"\d", r"\D", r"\s", r"\S", r"\w", r"\W"]
                .iter()
                .any(|class| pattern.contains(class)) =>
        {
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
