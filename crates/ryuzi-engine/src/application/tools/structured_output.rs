//! The StructuredOutput tool a print run's `--json-schema` adds: its input schema is the schema
//! given, and the Turn ends as soon as a call's input satisfies it, or once five calls in a row
//! failed it (tests/fixtures/print/json-schema-structured-output.json, facts). The tool name, the
//! short results and the words of a failed check are the comparator's; the description and the
//! reminder are Ryuzi's own (ADR 0025).
//!
//! A workflow script's agent() call with `schema` gives its agent the same tool, offered after
//! the agent's other tools, with a description of its own
//! (tests/fixtures/background/workflow-schema-print.json).
use std::collections::HashSet;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use serde_json::{Map, Number, Value};

use super::specs::ToolSpec;
use crate::domain::action::{ToolResult, ToolUse};
use crate::domain::json_schema::{self, Patterns};
use crate::domain::turn::Usage;

pub const NAME: &str = "StructuredOutput";

const DESCRIPTION: &str = "Gives your final answer in the structured format the user asked for. \
                           Call it once, at the end, with the whole answer as its input.";

const AGENT_DESCRIPTION: &str = "Gives your final answer to the workflow script in the structured \
                                 format it asks for. You must call it exactly once, at the end of \
                                 your work, with the whole answer as its input.";

/// The result of a call whose input satisfies the schema.
pub const ACCEPTED: &str = "Structured output provided successfully";

/// How many calls may fail the schema before the Turn ends (facts.retryLimit).
pub const ATTEMPTS: usize = 5;

/// What the Turn tells the Model, once, when it ends with text before an accepted call.
pub const REMINDER: &str = "Your answer is not complete until it comes through the \
                            StructuredOutput tool. Call StructuredOutput now with your final \
                            answer.";

/// The tool of a Session whose client gave a schema, and the attempts of its running Turn; or
/// the tool of a workflow agent whose call gave one, and the attempts of its run.
#[derive(Clone, Debug)]
pub struct Structured {
    pub(super) spec: ToolSpec,
    schema: Arc<Value>,
    patterns: Patterns,
    attempts: Arc<Mutex<Attempts>>,
    /// Whether it is a workflow agent's, not the main conversation's.
    agent: bool,
}

/// Two Sessions' tools are the same tool when they offer the same schema.
impl PartialEq for Structured {
    fn eq(&self, other: &Self) -> bool {
        self.spec == other.spec && self.schema == other.schema
    }
}

impl Eq for Structured {}

/// What the calls of the running Turn did.
#[derive(Debug, Default)]
struct Attempts {
    failed: usize,
    last_error: String,
    accepted: Option<Value>,
    reminded: bool,
}

/// How the structured output ended a Turn.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// A call's input satisfied the schema: that input, as it was checked.
    Accepted(Value),
    /// `attempts` calls failed it; the last one's result was `error`. The result reports `usage`,
    /// that of the Turn's requests before the last.
    Exhausted {
        attempts: usize,
        error: String,
        usage: Usage,
    },
}

impl Outcome {
    /// This outcome, reporting `usage` when the retries ran out.
    pub(in crate::application) fn reporting(self, usage: Usage) -> Outcome {
        match self {
            Outcome::Exhausted {
                attempts, error, ..
            } => Outcome::Exhausted {
                attempts,
                error,
                usage,
            },
            accepted => accepted,
        }
    }
}

/// The attempts of one Turn, as its driver reads them.
#[derive(Clone, Debug)]
pub struct Turn(Arc<Mutex<Attempts>>);

impl Structured {
    /// The main conversation's tool for `schema`.
    pub fn new(schema: Value, patterns: Patterns) -> Structured {
        Structured::offering(schema, patterns, DESCRIPTION, false)
    }

    /// A workflow agent's tool for `schema`.
    pub fn for_agent(schema: Value, patterns: Patterns) -> Structured {
        Structured::offering(schema, patterns, AGENT_DESCRIPTION, true)
    }

    fn offering(
        schema: Value,
        patterns: Patterns,
        description: &'static str,
        agent: bool,
    ) -> Structured {
        Structured {
            spec: ToolSpec {
                name: NAME,
                description,
                schema: interned(schema.to_string()),
            },
            schema: Arc::new(schema),
            patterns,
            attempts: Arc::default(),
            agent,
        }
    }

    /// Whether it is a workflow agent's tool.
    pub(super) fn is_agents(&self) -> bool {
        self.agent
    }

    /// How the calls so far end the run that offers it, if they do.
    pub(super) fn outcome(&self) -> Option<Outcome> {
        Turn(self.attempts.clone()).outcome()
    }

    /// Starts a Turn with no attempt yet.
    pub(in crate::application) fn begin(&self) -> Turn {
        *lock(&self.attempts) = Attempts::default();
        Turn(self.attempts.clone())
    }

    /// Checks `call`'s input, converted as the comparator converts it, against the schema.
    pub(super) fn run(&self, call: &ToolUse) -> ToolResult {
        let mut input = call.input.clone();
        json_schema::coerce(&self.schema, &mut input);
        let input = js_numbers(Value::Object(input));
        let judged = json_schema::validate(&self.schema, &input, self.patterns);
        let mut attempts = lock(&self.attempts);
        let error = match judged {
            Ok(failures) if failures.is_empty() => {
                attempts.accepted = Some(input);
                return ToolResult::ran(&call.id, ACCEPTED, None);
            }
            Ok(failures) => format!(
                "Output does not match required schema: {}",
                failures.join(", ")
            ),
            Err(error) => error,
        };
        attempts.failed += 1;
        attempts.last_error.clone_from(&error);
        ToolResult::not_run(&call.id, error)
    }

    /// Counts a call that was refused before its input was checked, by a permission rule or a
    /// hook, as a failed one: `error` is its result (chunk-dy1shxyf.js, `J.is_error)Eo++`).
    pub(super) fn refuse(&self, error: &str) {
        let error = error.strip_prefix("<tool_use_error>").unwrap_or(error);
        let error = error.strip_suffix("</tool_use_error>").unwrap_or(error);
        let mut attempts = lock(&self.attempts);
        attempts.failed += 1;
        attempts.last_error = error.to_owned();
    }

    /// How many calls failed so far.
    pub(super) fn failed(&self) -> usize {
        lock(&self.attempts).failed
    }
}

impl Turn {
    /// How the structured output ends the Turn, if it does now.
    pub fn outcome(&self) -> Option<Outcome> {
        let attempts = lock(&self.0);
        if let Some(accepted) = &attempts.accepted {
            return Some(Outcome::Accepted(accepted.clone()));
        }
        (attempts.failed >= ATTEMPTS).then(|| Outcome::Exhausted {
            attempts: attempts.failed,
            error: attempts.last_error.clone(),
            usage: Usage::default(),
        })
    }

    /// Whether the Turn, ending with text before an accepted call, is reminded: only once.
    pub fn remind(&self) -> bool {
        let mut attempts = lock(&self.0);
        let remind = attempts.accepted.is_none() && !attempts.reminded;
        attempts.reminded = true;
        remind
    }
}

/// `text` for the life of the process, as ToolSpec borrows static strings: each distinct schema
/// is kept once, however many agents it is given to.
pub(super) fn interned(text: String) -> &'static str {
    static KEPT: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(Mutex::default);
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(kept) = kept.get(text.as_str()) {
        return kept;
    }
    let text: &'static str = text.leak();
    kept.insert(text);
    text
}

fn lock(attempts: &Mutex<Attempts>) -> std::sync::MutexGuard<'_, Attempts> {
    attempts.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `value` with each whole number written as the comparator's runtime writes it: `1.0` as `1`.
fn js_numbers(value: Value) -> Value {
    match value {
        Value::Number(number) => match number.as_f64() {
            Some(float)
                if number.is_f64()
                    && float.fract() == 0.0
                    && float.abs() < 9_007_199_254_740_992.0 =>
            {
                Value::Number(Number::from(float as i64))
            }
            _ => Value::Number(number),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(js_numbers).collect()),
        Value::Object(members) => Value::Object(
            members
                .into_iter()
                .map(|(key, value)| (key, js_numbers(value)))
                .collect::<Map<_, _>>(),
        ),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(id: &str, input: Value) -> ToolUse {
        ToolUse {
            id: id.into(),
            name: NAME.into(),
            input: input.as_object().unwrap().clone(),
        }
    }

    fn tool() -> Structured {
        Structured::new(
            json!({"type":"object","properties":{"name":{"type":"string"}},"required":["name"]}),
            |_, _, _| Ok(true),
        )
    }

    #[test]
    fn the_schema_is_the_tools_input_schema() {
        let tool = tool();
        assert_eq!(tool.spec.name, "StructuredOutput");
        assert_eq!(
            tool.spec.schema,
            r#"{"type":"object","properties":{"name":{"type":"string"}},"required":["name"]}"#
        );
    }

    #[test]
    fn an_input_that_satisfies_the_schema_ends_the_turn_with_it() {
        let tool = tool();
        let turn = tool.begin();
        let result = tool.run(&call("t1", json!({"name":"Ada"})));
        assert_eq!(result, ToolResult::ran("t1", ACCEPTED, None));
        assert_eq!(
            turn.outcome(),
            Some(Outcome::Accepted(json!({"name":"Ada"})))
        );
        assert!(!turn.remind());
    }

    /// `nullable` lets a member be null, in a workflow agent's input and in the main
    /// conversation's: one validator checks both (chunk-wvbg23tp.js `Jzn`).
    #[test]
    fn a_nullable_member_of_an_input_may_be_null() {
        let schema = json!({"type":"object","properties":{
            "one":{"type":"string","nullable":true},
            "list":{"type":"array","items":{"type":["string"],"nullable":true}},
            "other":{"type":"string","nullable":false},
        }});
        let nulls = json!({"one":null,"list":["a",null]});
        let agents = Structured::for_agent(schema.clone(), |_, _, _| Ok(true));
        let turn = agents.begin();
        agents.run(&call("t", json!({"other":null})));
        assert_eq!(agents.failed(), 1);
        agents.run(&call("t", nulls.clone()));
        assert_eq!(turn.outcome(), Some(Outcome::Accepted(nulls.clone())));
        let main = Structured::new(schema, |_, _, _| Ok(true));
        let turn = main.begin();
        main.run(&call("t", nulls.clone()));
        assert_eq!(turn.outcome(), Some(Outcome::Accepted(nulls)));
    }

    /// A refused call counts with a failed check, told without the tags a refusal may have.
    #[test]
    fn a_refused_call_counts_as_a_failed_one_without_its_tags() {
        let tool =
            Structured::for_agent(json!({"type":"object","required":["name"]}), |_, _, _| {
                Ok(true)
            });
        let turn = tool.begin();
        for _ in 0..3 {
            tool.refuse("Refused.");
        }
        tool.run(&call("t", json!({})));
        assert_eq!(turn.outcome(), None);
        tool.refuse("<tool_use_error>No such tool.</tool_use_error>");
        assert_eq!(tool.failed(), 5);
        assert!(matches!(
            turn.outcome(),
            Some(Outcome::Exhausted { attempts: 5, error, .. }) if error == "No such tool."
        ));
    }

    #[test]
    fn the_fifth_failed_call_ends_the_turn_with_its_error() {
        let tool = tool();
        let turn = tool.begin();
        for n in 1..=4 {
            let result = tool.run(&call("t", json!({ "name": n })));
            assert_eq!(
                result,
                ToolResult::not_run(
                    "t",
                    "Output does not match required schema: /name: must be string"
                )
            );
            assert_eq!(turn.outcome(), None, "after {n}");
        }
        tool.run(&call("t", json!({})));
        assert_eq!(
            turn.outcome(),
            Some(Outcome::Exhausted {
                attempts: 5,
                error: "Output does not match required schema: root: must have required \
                        property 'name'"
                    .into(),
                usage: Usage::default(),
            })
        );
        // A new Turn starts with no attempt.
        assert_eq!(tool.begin().outcome(), None);
    }

    #[test]
    fn a_turn_is_reminded_once() {
        let tool = tool();
        let turn = tool.begin();
        assert!(turn.remind());
        assert!(!turn.remind());
    }

    #[test]
    fn whole_numbers_are_written_without_a_fraction() {
        let tool = Structured::new(json!({"type":"object"}), |_, _, _| Ok(true));
        let turn = tool.begin();
        tool.run(&call("t", json!({"a":1.0,"b":[2.5,3.0]})));
        let Some(Outcome::Accepted(value)) = turn.outcome() else {
            panic!("accepted")
        };
        assert_eq!(value.to_string(), r#"{"a":1,"b":[2.5,3]}"#);
    }
}
