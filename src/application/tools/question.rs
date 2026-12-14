//! AskUserQuestion is an interactive exchange scoped to one tool use.
use super::{Answer, Grant, Report, Source, ToolResult, ToolSpec, ToolUse, DECLINED, REJECTED};
use serde_json::{json, Value};

pub const SPEC: ToolSpec = ToolSpec {
    name: "AskUserQuestion",
    description: "Ask the user for a decision needed to continue. Give one question with two to four distinct choices. The user can also type their own answer.",
    schema: r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"questions":{"minItems":1,"maxItems":4,"type":"array","items":{"type":"object","properties":{"question":{"type":"string","description":"Ask a complete question that the user can answer without seeing earlier messages."},"header":{"type":"string","description":"A short heading of up to 12 characters."},"options":{"minItems":2,"maxItems":4,"type":"array","items":{"type":"object","properties":{"label":{"type":"string","description":"A short name for this choice."},"description":{"type":"string","description":"Explain the effect of choosing this option."},"preview":{"type":"string","description":"Content to show when this option has focus."}},"required":["label","description"],"additionalProperties":false},"description":"Provide two to four distinct choices. The dialog adds Other."},"multiSelect":{"default":false,"type":"boolean","description":"Allow more than one choice."}},"required":["question","header","options","multiSelect"],"additionalProperties":false},"description":"One to four questions for the user."},"answers":{"type":"object","propertyNames":{"type":"string"},"additionalProperties":{"type":"string"},"description":"Answers from the user, indexed by question."},"annotations":{"type":"object","propertyNames":{"type":"string"},"additionalProperties":{"type":"object","properties":{"preview":{"type":"string","description":"The selected option's preview."},"notes":{"type":"string","description":"Notes entered with the answer."}},"additionalProperties":false},"description":"Extra information for each answer, indexed by question."},"metadata":{"type":"object","properties":{"source":{"type":"string","description":"Where the question originated."}},"additionalProperties":false,"description":"Information about the request, hidden from the user."}},"required":["questions"],"additionalProperties":false}"#,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub header: String,
    pub question: String,
    pub options: Vec<(String, String)>,
}

fn minimum(count: usize, path: Value) -> String {
    let issues = json!([{
        "origin":"array", "code":"too_small", "minimum":count, "inclusive":true, "path":path,
        "message":format!("Too small: expected array to have >={count} items")
    }]);
    serde_json::to_string_pretty(&issues).unwrap()
}

const TOO_FEW: &str = "This call included a question with fewer than 2 options, so it was rejected \
    and the person never saw it. A question with a single option has no decision in it. Do not retry \
    this call and do not invent a filler second option. Instead, state the one path you were going \
    to offer as the approach you are taking, then continue with the task. If this call also contained \
    questions with 2 to 4 options (each with distinct labels), you may re-ask those questions alone \
    in a new call. Ask a question only when the person has at least two genuinely distinct choices.";

const UNSUPPORTED: &str = "AskUserQuestion in this build takes one question with single-choice options and no preview. Ask again in that form.";

// chunk-8a0csnnw.js, validateInput. ECMAScript \s includes the BOM and excludes NEL.
fn reserved(label: &str) -> bool {
    label
        .split(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
        .filter(|word| !word.is_empty())
        .eq(["[No", "preference]"])
}

pub(super) fn parse(call: &ToolUse) -> Result<Item, Option<String>> {
    let questions = call
        .input
        .get("questions")
        .and_then(Value::as_array)
        .ok_or(None)?;
    let invalid = |issue: String| Some(format!("InputValidationError: {issue}"));
    let item = match questions.as_slice() {
        [] => return Err(invalid(minimum(1, json!(["questions"])))),
        [item] => item,
        _ => return Err(Some(UNSUPPORTED.into())),
    };
    let choices = item["options"].as_array().ok_or(None)?;
    if item["multiSelect"] == true || choices.iter().any(|option| option.get("preview").is_some()) {
        return Err(Some(UNSUPPORTED.into()));
    }
    if choices.len() < 2 {
        let issue = minimum(2, json!(["questions", 0, "options"]));
        return Err(invalid(format!("{TOO_FEW}\n\n{issue}")));
    }
    if choices.len() > 4 || !matches!(item["multiSelect"], Value::Null | Value::Bool(false)) {
        return Err(None);
    }
    let mut options = Vec::new();
    for choice in choices {
        let label = choice["label"].as_str().ok_or(None)?;
        if reserved(label) {
            return Err(invalid(r#"The label "[No preference]" is reserved for a skipped question. Reword that option and ask again."#.into()));
        }
        if options.iter().any(|(name, _)| name == label) {
            let issue = json!([{"code":"custom","path":[],
                "message":"Question texts must be unique, option labels must be unique within each question"}]);
            return Err(invalid(serde_json::to_string_pretty(&issue).unwrap()));
        }
        options.push((
            label.to_owned(),
            choice["description"].as_str().ok_or(None)?.to_owned(),
        ));
    }
    Ok(Item {
        header: item["header"].as_str().ok_or(None)?.to_owned(),
        question: item["question"].as_str().ok_or(None)?.to_owned(),
        options,
    })
}

pub(super) fn result(id: &str, item: &Item, answer: Answer) -> (ToolResult, Report) {
    match answer {
        Answer::Selected(value) => {
            let pair = format!(r#""{}"="{value}""#, item.question);
            let text = if item.options.iter().any(|(label, _)| label == &value) {
                format!("Your questions have been answered: {pair}. You can now continue with these answers in mind.")
            } else {
                format!("The user answered: {pair}. Read the answers carefully — they may request clarification, changes, or that you not proceed — and follow what they actually say.")
            };
            (
                ToolResult::ran(id, text, None),
                Report::Ran {
                    grant: Grant::Rule(Source::Session),
                    shell: None,
                    change: None,
                },
            )
        }
        Answer::Chat => {
            let text = format!(
                r#"{DECLINED}The user wants to clarify these questions.
    This means they may have additional information, context or questions for you.
    Take their response into account and then reformulate the questions if appropriate.
    Start by asking them what they would like to clarify.

    Questions asked:
- "{}"
  (No answer provided)"#,
                item.question
            );
            (ToolResult::not_run(id, text), Report::Declined)
        }
        _ => (ToolResult::not_run(id, REJECTED), Report::Rejected),
    }
}
