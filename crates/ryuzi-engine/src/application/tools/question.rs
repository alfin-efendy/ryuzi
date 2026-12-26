//! AskUserQuestion is an interactive exchange scoped to one tool use.
use super::{Answer, Grant, Report, Source, ToolResult, ToolSpec, ToolUse, DECLINED, REJECTED};
use serde_json::{json, Value};

/// What the description says first, in both formats.
macro_rules! asking {
    () => {
        "Ask the user for decisions needed to continue. Ask only when a decision that is the \
         user's to make blocks you; prefer an obvious default or a fact you can check. Give one \
         to four questions with two to four distinct choices each. The user can also type their \
         own answer. Set multiSelect to allow several answers. Put a recommended option first \
         and end its label with (Recommended). To plan, use EnterPlanMode, not this tool; while \
         planning, settle choices before the plan is final, and ExitPlanMode asks for its \
         approval. Make each question stand alone: give its context and name the items it asks \
         about. An option may \
         carry a preview, shown while the option has the focus, to compare concrete artifacts \
         such as layouts, code, diagrams or configuration. Give previews on single-choice \
         questions only, and not for a simple preference that the labels and descriptions \
         settle. "
    };
}

/// The tool as offered when previews are Markdown (chunk-mp15sz7b.js, `Q4d.markdown`).
pub const SPEC: ToolSpec = ToolSpec {
    name: "AskUserQuestion",
    description: concat!(
        asking!(),
        "Write a preview as Markdown, several lines if needed: it is drawn in a monospace box, \
         with the options listed on the left and the focused option's preview on the right."
    ),
    schema: SCHEMA,
};

/// The tool as offered when previews are HTML (chunk-mp15sz7b.js, `Q4d.html`).
pub const HTML: ToolSpec = ToolSpec {
    name: SPEC.name,
    description: concat!(
        asking!(),
        "Write a preview as a self-contained HTML fragment: no html or body wrapper and no \
         script or style tags; style it with inline style attributes."
    ),
    schema: SCHEMA,
};

/// What an option's preview holds (chunk-sk23fbq3.js, `CLAUDE_CODE_QUESTION_PREVIEW_FORMAT`, read
/// as RYUZI_QUESTION_PREVIEW_FORMAT by ADR 0004): HTML when the variable says `html`, else
/// Markdown, as for the interactive client, the only one the tool is offered to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Markdown,
    Html,
}

impl Format {
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Format {
        match var("RYUZI_QUESTION_PREVIEW_FORMAT").as_deref() {
            Some("html") => Format::Html,
            _ => Format::Markdown,
        }
    }

    /// The tool as a request offers it in this format.
    pub fn spec(self) -> ToolSpec {
        match self {
            Format::Markdown => SPEC,
            Format::Html => HTML,
        }
    }
}

const SCHEMA: &str = r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"questions":{"minItems":1,"maxItems":4,"type":"array","items":{"type":"object","properties":{"question":{"type":"string","description":"Ask a complete question that the user can answer without seeing earlier messages."},"header":{"type":"string","description":"A short heading of up to 12 characters."},"options":{"minItems":2,"maxItems":4,"type":"array","items":{"type":"object","properties":{"label":{"type":"string","description":"A short name for this choice."},"description":{"type":"string","description":"Explain the effect of choosing this option."},"preview":{"type":"string","description":"Content to show when this option has focus."}},"required":["label","description"],"additionalProperties":false},"description":"Provide two to four distinct choices. The dialog adds Other."},"multiSelect":{"default":false,"type":"boolean","description":"Allow more than one choice."}},"required":["question","header","options","multiSelect"],"additionalProperties":false},"description":"One to four questions for the user."},"answers":{"type":"object","propertyNames":{"type":"string"},"additionalProperties":{"type":"string"},"description":"Answers from the user, indexed by question."},"annotations":{"type":"object","propertyNames":{"type":"string"},"additionalProperties":{"type":"object","properties":{"preview":{"type":"string","description":"The selected option's preview."},"notes":{"type":"string","description":"Notes entered with the answer."}},"additionalProperties":false},"description":"Extra information for each answer, indexed by question."},"metadata":{"type":"object","properties":{"source":{"type":"string","description":"Where the question originated."}},"additionalProperties":false,"description":"Information about the request, hidden from the user."}},"required":["questions"],"additionalProperties":false}"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub header: String,
    pub question: String,
    pub options: Vec<(String, String)>,
    /// Each option's preview, in the options' order.
    pub previews: Vec<Option<String>>,
    pub multi_select: bool,
}

/// What the dialog adds to a question's answer (the input's `annotations`): the preview of the
/// chosen option and the notes the user typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Note {
    pub preview: Option<String>,
    pub notes: Option<String>,
}

/// The answer of a question answered from its notes field with no option chosen
/// (chunk-8a0csnnw.js, `Btn`).
pub const NOTES_ONLY: &str = "(notes only)";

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

const NO_PREFERENCE: &str = "[No preference]";

// chunk-8a0csnnw.js, validateInput. ECMAScript \s includes the BOM and excludes NEL.
fn reserved(label: &str) -> bool {
    label
        .split(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
        .filter(|word| !word.is_empty())
        .eq(["[No", "preference]"])
}

// chunk-8a0csnnw.js, xro.
pub(crate) fn join_answers(values: &[String]) -> String {
    values
        .iter()
        .map(|value| {
            if value.contains(", ") || value.contains('"') {
                serde_json::to_string(value).unwrap()
            } else {
                value.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn format_answer(item: &Item, values: &[String]) -> String {
    if item.multi_select {
        join_answers(values)
    } else {
        values.first().cloned().unwrap_or_default()
    }
}

/// What makes `preview` no HTML fragment (chunk-8a0csnnw.js, `Re`).
fn not_html(preview: &str) -> Option<&'static str> {
    use regex::Regex;
    use std::sync::LazyLock;

    // Re uses ASCII case folding and word boundaries. Its whitespace includes
    // the BOM and excludes NEL, as in reserved.
    static DOCUMENT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"<[\s\u{feff}--\u{85}]*(?i-u:(html|body|!doctype)\b)").unwrap()
    });
    static SCRIPT_OR_STYLE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<[\s\u{feff}--\u{85}]*(?i-u:(script|style)\b)").unwrap());
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[a-zA-Z][^>]*>").unwrap());
    if DOCUMENT.is_match(preview) {
        Some(
            "preview must be an HTML fragment, not a full document (no <html>, <body>, or \
             <!DOCTYPE>)",
        )
    } else if SCRIPT_OR_STYLE.is_match(preview) {
        Some(
            "preview must not contain <script> or <style> tags. Use inline styles via the style \
             attribute if needed.",
        )
    } else if !TAG.is_match(preview) {
        Some(
            r#"preview must contain HTML (previewFormat is set to "html"). Wrap content in a tag like <div> or <pre>."#,
        )
    } else {
        None
    }
}

pub(super) fn parse(call: &ToolUse, format: Format) -> Result<Vec<Item>, Option<String>> {
    let questions = call
        .input
        .get("questions")
        .and_then(Value::as_array)
        .ok_or(None)?;
    let invalid = |issue: String| Some(format!("InputValidationError: {issue}"));
    if questions.is_empty() {
        return Err(invalid(minimum(1, json!(["questions"]))));
    }
    if questions.len() > 4 {
        return Err(None);
    }
    let duplicate = || {
        let issue = json!([{"code":"custom","path":[],
            "message":"Question texts must be unique, option labels must be unique within each question"}]);
        invalid(serde_json::to_string_pretty(&issue).unwrap())
    };
    let mut items = Vec::with_capacity(questions.len());
    for (qi, item) in questions.iter().enumerate() {
        let choices = item["options"].as_array().ok_or(None)?;
        if choices.len() < 2 {
            let issue = minimum(2, json!(["questions", qi, "options"]));
            return Err(invalid(format!("{TOO_FEW}\n\n{issue}")));
        }
        if choices.len() > 4 {
            return Err(None);
        }
        let multi_select = match item.get("multiSelect") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(multi)) => *multi,
            _ => return Err(None),
        };
        let header = item["header"].as_str().ok_or(None)?.to_owned();
        let question = item["question"].as_str().ok_or(None)?.to_owned();
        if items.iter().any(|seen: &Item| seen.question == question) {
            return Err(duplicate());
        }
        let mut options = Vec::with_capacity(choices.len());
        let mut previews = Vec::with_capacity(choices.len());
        for choice in choices {
            let label = choice["label"].as_str().ok_or(None)?;
            if options.iter().any(|(name, _)| name == label) {
                return Err(duplicate());
            }
            options.push((
                label.to_owned(),
                choice["description"].as_str().ok_or(None)?.to_owned(),
            ));
            previews.push(match choice.get("preview") {
                None => None,
                Some(preview) => Some(preview.as_str().ok_or(None)?.to_owned()),
            });
        }
        items.push(Item {
            header,
            question,
            options,
            previews,
            multi_select,
        });
    }
    if items
        .iter()
        .any(|item| item.options.iter().any(|(label, _)| reserved(label)))
    {
        return Err(invalid(
            r#"The label "[No preference]" is reserved for a skipped question. Reword that option and ask again."#
                .into(),
        ));
    }
    // chunk-8a0csnnw.js, validateInput: with HTML previews each preview must be a fragment.
    if format == Format::Html {
        for item in &items {
            for ((label, _), preview) in item.options.iter().zip(&item.previews) {
                if let Some(issue) = preview.as_deref().and_then(not_html) {
                    return Err(Some(format!(
                        r#"Option "{label}" in question "{}": {issue}"#,
                        item.question
                    )));
                }
            }
        }
    }
    Ok(items)
}

/// The answers of `answer` as the journal keeps them, by their questions; none for a No.
pub(super) fn answers(items: &[Item], answer: &Answer) -> Option<Value> {
    let (Answer::Selected(answers) | Answer::Annotated(answers, _)) = answer else {
        return None;
    };
    let given = items.iter().filter_map(|item| {
        let (_, values) = (answers.iter())
            .find(|(question, values)| *question == item.question && !values.is_empty())?;
        Some((item.question.clone(), json!(format_answer(item, values))))
    });
    Some(json!({"answers": given.collect::<serde_json::Map<_, _>>()}))
}

/// The questions of an AskUserQuestion call that asked them.
pub fn asked(call: &ToolUse) -> Vec<Item> {
    parse(call, Format::default()).unwrap_or_default()
}

pub(super) fn result(id: &str, items: &[Item], answer: Answer) -> (ToolResult, Report) {
    let answer = match answer {
        Answer::Selected(answers) => Answer::Annotated(answers, Vec::new()),
        answer => answer,
    };
    match answer {
        Answer::Annotated(answers, notes) => {
            // chunk-8a0csnnw.js, mapToolResultToToolResultBlockParam and xro.
            // Every value in the result is quoted via xro so typed text cannot read as an answer
            // to another question; literal "[No preference]" omits the pair and notes the skip.
            // The chosen option's preview and the notes follow the answer, and notes without an
            // answer still make a pair; any notes ask for the careful reading.
            let mut pairs = Vec::new();
            let mut skipped = Vec::new();
            let mut all_from_options = true;
            for (index, item) in items.iter().enumerate() {
                let note = notes
                    .iter()
                    .find(|(question, _)| question == &item.question)
                    .map(|(_, note)| note);
                let written = note.and_then(|note| note.notes.as_deref());
                let values = answers
                    .iter()
                    .find(|(question, values)| question == &item.question && !values.is_empty())
                    .map(|(_, values)| values);
                let formatted = values.map(|values| join_answers(values));
                let skip = formatted.as_deref() == Some(NO_PREFERENCE);
                if skip {
                    skipped.push(format!("question {}", index + 1));
                }
                let chosen = values.filter(|_| !skip && formatted.as_deref() != Some(NOTES_ONLY));
                if chosen.is_none() && written.is_none() {
                    continue;
                }
                if written.is_some()
                    || chosen.is_some_and(|values| {
                        !values
                            .iter()
                            .all(|value| item.options.iter().any(|(label, _)| label == value))
                    })
                {
                    all_from_options = false;
                }
                let mut pair = match (chosen, &formatted) {
                    (Some(_), Some(formatted)) => format!(r#""{}"="{formatted}""#, item.question),
                    _ => format!(r#""{}"=(no option selected)"#, item.question),
                };
                if let Some(preview) = note
                    .and_then(|note| note.preview.as_deref())
                    .filter(|_| !skip)
                {
                    pair.push_str(&format!(" selected preview:\n{preview}"));
                }
                if let Some(written) = written {
                    pair.push_str(&format!(" notes: {written}"));
                }
                pairs.push(pair);
            }
            let skip_note = if skipped.is_empty() {
                String::new()
            } else {
                format!(
                    " The user skipped {}; a skip is not a yes.",
                    skipped.join(", ")
                )
            };
            let text = if pairs.is_empty() {
                "The user did not answer the questions.".into()
            } else if all_from_options && skipped.is_empty() {
                format!(
                    "Your questions have been answered: {}. You can now continue with these answers in mind.",
                    pairs.join(", ")
                )
            } else {
                format!(
                    "The user answered: {}. Read the answers carefully — they may request clarification, changes, or that you not proceed — and follow what they actually say.{skip_note}",
                    pairs.join(", ")
                )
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
        Answer::Chat(answers) => {
            // chunk-7efwbsvy.js, h$t / fSn / Bg / Mqe (onAnswer): single-select values are stored
            // raw (not passed through xro), multi-select values are formatted via xro, literal
            // "[No preference]" is listed verbatim rather than skipped, and an empty value renders
            // as "(No answer provided)".
            let asked = items
                .iter()
                .map(|item| {
                    let answer = answers
                        .iter()
                        .find(|(question, _)| question == &item.question)
                        .map(|(_, values)| format_answer(item, values))
                        .filter(|text| !text.is_empty());
                    let line = match answer {
                        Some(text) => format!("  Answer: {text}"),
                        None => "  (No answer provided)".into(),
                    };
                    format!("- \"{}\"\n{line}", item.question)
                })
                .collect::<Vec<_>>()
                .join("\n");
            let text = format!(
                "{DECLINED}The user wants to clarify these questions.\n    \
                 This means they may have additional information, context or questions for you.\n    \
                 Take their response into account and then reformulate the questions if appropriate.\n    \
                 Start by asking them what they would like to clarify.\n\n    \
                 Questions asked:\n{asked}"
            );
            (ToolResult::not_run(id, text), Report::Declined)
        }
        _ => (ToolResult::not_run(id, REJECTED), Report::Rejected),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(questions: Value) -> ToolUse {
        ToolUse {
            id: "q1".into(),
            name: SPEC.name.into(),
            input: json!({ "questions": questions })
                .as_object()
                .unwrap()
                .clone(),
        }
    }

    fn q(question: &str, header: &str, multi: bool, options: &[(&str, &str)]) -> Value {
        json!({
            "question": question,
            "header": header,
            "multiSelect": multi,
            "options": options
                .iter()
                .map(|(label, description)| json!({ "label": label, "description": description }))
                .collect::<Vec<_>>(),
        })
    }

    #[test]
    fn parse_validates_multi_question_rules() {
        let one = q(
            "Which color?",
            "Color",
            false,
            &[("Red", "R"), ("Blue", "B")],
        );
        let two = q(
            "Which parts?",
            "Parts",
            true,
            &[("A", "a"), ("B", "b"), ("C", "c")],
        );
        let parsed = parse(&call(json!([one, two])), Format::Markdown).unwrap();
        assert_eq!(parsed.len(), 2);
        assert!(!parsed[0].multi_select);
        assert!(parsed[1].multi_select);

        // Duplicate question text across questions is rejected with the comparator's custom issue.
        let dup = parse(&call(json!([one, one])), Format::Markdown)
            .unwrap_err()
            .unwrap();
        assert!(dup.contains("Question texts must be unique"));

        // Duplicate option label within one question is also rejected with that custom issue.
        let dup_opt = q(
            "Which color?",
            "Color",
            false,
            &[("Red", "First"), ("Red", "Second")],
        );
        let dup_opt_err = parse(&call(json!([dup_opt])), Format::Markdown)
            .unwrap_err()
            .unwrap();
        assert!(dup_opt_err.contains("InputValidationError:"));
        assert!(dup_opt_err.contains("option labels must be unique within each question"));

        // More than 4 questions is rejected as invalid parameters.
        let five = (0..5)
            .map(|i| {
                q(
                    &format!("Q{i}?"),
                    &format!("H{i}"),
                    false,
                    &[("A", "a"), ("B", "b")],
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            parse(&call(Value::Array(five)), Format::Markdown),
            Err(None)
        );

        // Too few options on question index 1 names path ["questions", 1, "options"].
        let short = q("Which size?", "Size", false, &[("Small", "S")]);
        let err = parse(&call(json!([one, short])), Format::Markdown)
            .unwrap_err()
            .unwrap();
        assert!(err.contains("fewer than 2 options"));
        assert!(err.contains("1,"));
        assert!(err.contains("\"options\""));
    }

    #[test]
    fn result_formats_multi_select_escaping_other_empty_and_chat() {
        let items = vec![
            Item {
                header: "Color".into(),
                question: "Which color?".into(),
                options: vec![
                    ("Red, warm".into(), "R".into()),
                    ("Blue".into(), "B".into()),
                ],
                previews: Vec::new(),
                multi_select: false,
            },
            Item {
                header: "Parts".into(),
                question: "Which parts?".into(),
                options: vec![
                    ("A, 1".into(), "a".into()),
                    ("B".into(), "b".into()),
                    ("C".into(), "c".into()),
                ],
                previews: Vec::new(),
                multi_select: true,
            },
            Item {
                header: "Size".into(),
                question: "Which size?".into(),
                options: vec![("Small".into(), "s".into()), ("Large".into(), "l".into())],
                previews: Vec::new(),
                multi_select: false,
            },
        ];

        // Every value in the result is quoted via xro when it contains ", " or '"'; unanswered is omitted.
        let (res, _) = result(
            "q1",
            &items,
            Answer::Selected(vec![
                ("Which parts?".into(), vec!["A, 1".into(), "C".into()]),
                ("Which color?".into(), vec!["Red, warm".into()]),
            ]),
        );
        assert_eq!(
            res.content,
            r#"Your questions have been answered: "Which color?"=""Red, warm"", "Which parts?"=""A, 1", C". You can now continue with these answers in mind."#
        );

        // Any custom "Other" answer uses the careful-reading wording.
        let (res, _) = result(
            "q1",
            &items,
            Answer::Selected(vec![
                ("Which color?".into(), vec!["Red, warm".into()]),
                ("Which parts?".into(), vec!["B".into(), "Custom".into()]),
            ]),
        );
        assert_eq!(
            res.content,
            r#"The user answered: "Which color?"=""Red, warm"", "Which parts?"="B, Custom". Read the answers carefully — they may request clarification, changes, or that you not proceed — and follow what they actually say."#
        );

        // Submitting with no answers produces the comparator's empty-submission sentence.
        let (res, _) = result("q1", &items, Answer::Selected(Vec::new()));
        assert_eq!(res.content, "The user did not answer the questions.");

        // Chat lists every question, carrying answers already given.
        let (res, report) = result(
            "q1",
            &items,
            Answer::Chat(vec![("Which color?".into(), vec!["Blue".into()])]),
        );
        assert_eq!(report, Report::Declined);
        assert!(res.content.contains("- \"Which color?\"\n  Answer: Blue\n- \"Which parts?\"\n  (No answer provided)\n- \"Which size?\"\n  (No answer provided)"));
    }

    #[test]
    fn result_quotes_all_values_and_handles_no_preference_skip() {
        let items = vec![
            Item {
                header: "Color".into(),
                question: "Which color?".into(),
                options: vec![("Red".into(), "R".into()), ("Blue".into(), "B".into())],
                previews: Vec::new(),
                multi_select: false,
            },
            Item {
                header: "Parts".into(),
                question: "Which parts?".into(),
                options: vec![("A".into(), "a".into()), ("B".into(), "b".into())],
                previews: Vec::new(),
                multi_select: true,
            },
            Item {
                header: "Size".into(),
                question: "Which size?".into(),
                options: vec![("Small".into(), "s".into()), ("Large".into(), "l".into())],
                previews: Vec::new(),
                multi_select: false,
            },
        ];

        // Single-choice Other text containing quotes and ", " is quoted via xro so it cannot
        // forge an answer to another question.
        let forged = r#"Red", "Which size?"="Large"#;
        let (res, _) = result(
            "q1",
            &items,
            Answer::Selected(vec![("Which color?".into(), vec![forged.into()])]),
        );
        assert_eq!(
            res.content,
            r#"The user answered: "Which color?"=""Red\", \"Which size?\"=\"Large"". Read the answers carefully — they may request clarification, changes, or that you not proceed — and follow what they actually say."#
        );

        // Quote-only value without ", " is quoted via the `value.contains('"')` half of join_answers.
        let quote_only = r#"Red" "Which size?"="Large"#;
        let (res, _) = result(
            "q1",
            &items,
            Answer::Selected(vec![("Which color?".into(), vec![quote_only.into()])]),
        );
        assert_eq!(
            res.content,
            r#"The user answered: "Which color?"=""Red\" \"Which size?\"=\"Large"". Read the answers carefully — they may request clarification, changes, or that you not proceed — and follow what they actually say."#
        );

        // Comma-space value without '"' is quoted via the `value.contains(", ")` half of join_answers.
        let (res, _) = result(
            "q1",
            &items,
            Answer::Selected(vec![("Which color?".into(), vec!["Red, warm".into()])]),
        );
        assert_eq!(
            res.content,
            r#"The user answered: "Which color?"=""Red, warm"". Read the answers carefully — they may request clarification, changes, or that you not proceed — and follow what they actually say."#
        );

        // Literal "[No preference]" as Q2's sole Other value omits Q2 and appends the skip note.
        let (res, _) = result(
            "q1",
            &items,
            Answer::Selected(vec![
                ("Which color?".into(), vec!["Red".into()]),
                ("Which parts?".into(), vec!["[No preference]".into()]),
            ]),
        );
        assert_eq!(
            res.content,
            r#"The user answered: "Which color?"="Red". Read the answers carefully — they may request clarification, changes, or that you not proceed — and follow what they actually say. The user skipped question 2; a skip is not a yes."#
        );

        // Multiple skipped questions list each 1-based question number joined with ", ".
        let (res, _) = result(
            "q1",
            &items,
            Answer::Selected(vec![
                ("Which color?".into(), vec!["[No preference]".into()]),
                ("Which parts?".into(), vec!["A".into()]),
                ("Which size?".into(), vec!["[No preference]".into()]),
            ]),
        );
        assert_eq!(
            res.content,
            r#"The user answered: "Which parts?"="A". Read the answers carefully — they may request clarification, changes, or that you not proceed — and follow what they actually say. The user skipped question 1, question 3; a skip is not a yes."#
        );

        // When the only answered question is "[No preference]", the empty-submission sentence runs.
        let (res, _) = result(
            "q1",
            &items,
            Answer::Selected(vec![(
                "Which parts?".into(),
                vec!["[No preference]".into()],
            )]),
        );
        assert_eq!(res.content, "The user did not answer the questions.");
    }

    #[test]
    fn chat_matches_reference_formatting() {
        // Reference: chunk-7efwbsvy.js Mqe (onAnswer), h$t, fSn, Bg.
        // Single-select answers are stored raw (not quoted via xro), multi-select answers are
        // formatted via xro, "[No preference]" is listed verbatim, and an empty answer renders
        // as "(No answer provided)".
        let items = vec![
            Item {
                header: "Color".into(),
                question: "Which color?".into(),
                options: vec![("Red".into(), "R".into()), ("Blue".into(), "B".into())],
                previews: Vec::new(),
                multi_select: false,
            },
            Item {
                header: "Parts".into(),
                question: "Which parts?".into(),
                options: vec![("A".into(), "a".into()), ("B".into(), "b".into())],
                previews: Vec::new(),
                multi_select: true,
            },
            Item {
                header: "Size".into(),
                question: "Which size?".into(),
                options: vec![("Small".into(), "s".into()), ("Large".into(), "l".into())],
                previews: Vec::new(),
                multi_select: false,
            },
            Item {
                header: "Notes".into(),
                question: "Any notes?".into(),
                options: vec![("Yes".into(), "y".into()), ("No".into(), "n".into())],
                previews: Vec::new(),
                multi_select: false,
            },
        ];
        let (res, report) = result(
            "q1",
            &items,
            Answer::Chat(vec![
                (
                    "Which color?".into(),
                    vec![r#"Red", "Which size?"="Large"#.into()],
                ),
                ("Which parts?".into(), vec![r#"A", "B"#.into(), "C".into()]),
                ("Which size?".into(), vec!["[No preference]".into()]),
                ("Any notes?".into(), vec![String::new()]),
            ]),
        );
        assert_eq!(report, Report::Declined);
        assert!(
            res.content.ends_with(
                "Questions asked:\n\
                 - \"Which color?\"\n  Answer: Red\", \"Which size?\"=\"Large\n\
                 - \"Which parts?\"\n  Answer: \"A\\\", \\\"B\", C\n\
                 - \"Which size?\"\n  Answer: [No preference]\n\
                 - \"Any notes?\"\n  (No answer provided)"
            ),
            "{}",
            res.content
        );
    }

    fn layout(rows: &str, grid: &str) -> Value {
        json!([{
            "question": "Which layout?", "header": "Layout", "multiSelect": false,
            "options": [
                {"label": "Rows", "description": "Stacked rows", "preview": rows},
                {"label": "Grid", "description": "A grid", "preview": grid},
                {"label": "Plain", "description": "Without a preview"},
            ],
        }])
    }

    /// tests/fixtures/terminal/question-preview-format-120x40.json: previews reach the dialog in
    /// every format; with html each must be an HTML fragment (chunk-8a0csnnw.js, `Re`).
    #[test]
    fn previews_are_kept_and_html_previews_must_be_fragments() {
        let markdown = layout("## Rows\n\n- one\n- two", "## Grid");
        let items = parse(&call(markdown.clone()), Format::Markdown).unwrap();
        assert_eq!(
            items[0].previews,
            [
                Some("## Rows\n\n- one\n- two".into()),
                Some("## Grid".into()),
                None
            ]
        );
        assert_eq!(
            parse(&call(markdown), Format::Html),
            Err(Some(
                r#"Option "Rows" in question "Which layout?": preview must contain HTML (previewFormat is set to "html"). Wrap content in a tag like <div> or <pre>."#
                    .into()
            ))
        );
        assert!(parse(&call(layout("<b>Rows</b>", "<b>Grid</b>")), Format::Html).is_ok());
        let document = parse(&call(layout("<b>Rows</b>", "< BODY>x")), Format::Html);
        assert_eq!(
            document,
            Err(Some(
                r#"Option "Grid" in question "Which layout?": preview must be an HTML fragment, not a full document (no <html>, <body>, or <!DOCTYPE>)"#
                    .into()
            ))
        );
        let script = parse(
            &call(layout("<Script>x</script>", "<b>Grid</b>")),
            Format::Html,
        );
        assert!(script
            .unwrap_err()
            .unwrap()
            .ends_with("preview must not contain <script> or <style> tags. Use inline styles via the style attribute if needed."));
        let wrong = json!([{"question": "Q?", "header": "H", "multiSelect": false,
            "options": [{"label": "A", "description": "a", "preview": 1},
                {"label": "B", "description": "b"}]}]);
        assert_eq!(parse(&call(wrong), Format::Markdown), Err(None));
    }

    // Source-only, chunk-8a0csnnw.js Re uses JavaScript's non-Unicode /i
    // for tag names, word boundaries and whitespace.
    #[test]
    fn preview_html_tag_checks_follow_javascript_character_classes() {
        for (preview, reason) in [
            ("<K>", "preview must contain HTML"),
            ("<bodyé>", "preview must be an HTML fragment"),
            (
                "<\u{feff}STYLE>",
                "preview must not contain <script> or <style>",
            ),
        ] {
            let input = call(layout(preview, "<b>Grid</b>"));
            let issue = parse(&input, Format::Html).unwrap_err().unwrap();
            assert!(issue.contains(reason), "{issue}");
        }
    }

    #[test]
    fn the_format_comes_from_the_environment_and_names_its_previews() {
        let from = |value: Option<&str>| {
            Format::from_env(|name| {
                assert_eq!(name, "RYUZI_QUESTION_PREVIEW_FORMAT");
                value.map(str::to_owned)
            })
        };
        assert_eq!(from(None), Format::Markdown);
        assert_eq!(from(Some("markdown")), Format::Markdown);
        assert_eq!(from(Some("invalid")), Format::Markdown);
        assert_eq!(from(Some("html")), Format::Html);
        // The facts of the recording's description (descriptionFacts) in each format.
        for spec in [SPEC, HTML] {
            assert_eq!(spec.schema, SPEC.schema);
            for fact in [
                "blocks you",
                "obvious default",
                "type their own answer",
                "multiSelect",
                "(Recommended)",
                "EnterPlanMode",
                "ExitPlanMode",
                "stand alone",
                "preview",
                "single-choice",
                "simple preference",
                "focus",
            ] {
                assert!(spec.description.contains(fact), "{fact}");
            }
        }
        for fact in ["Markdown", "monospace box", "left", "right"] {
            assert!(SPEC.description.contains(fact), "{fact}");
            assert!(!HTML.description.contains(fact), "{fact}");
        }
        for fact in [
            "HTML fragment",
            "html or body",
            "script or style",
            "inline style",
        ] {
            assert!(HTML.description.contains(fact), "{fact}");
        }
    }

    /// question-preview-format-120x40.json, the results of unset and revisit; chunk-8a0csnnw.js,
    /// mapToolResultToToolResultBlockParam for notes without an option and for a skip.
    #[test]
    fn a_result_carries_the_chosen_preview_and_the_notes() {
        let items = parse(
            &call(layout("## Rows", "## Grid\n\n| a | b |")),
            Format::Markdown,
        )
        .unwrap();
        let note = |preview: Option<&str>, notes: Option<&str>| {
            vec![(
                "Which layout?".to_owned(),
                Note {
                    preview: preview.map(str::to_owned),
                    notes: notes.map(str::to_owned),
                },
            )]
        };
        let answer = |value: &str| vec![("Which layout?".to_owned(), vec![value.to_owned()])];
        let content = |answer: Answer| result("q1", &items, answer).0.content;
        let careful = "Read the answers carefully — they may request clarification, changes, or that you not proceed — and follow what they actually say.";
        assert_eq!(
            content(Answer::Annotated(
                answer("Grid"),
                note(Some("## Grid\n\n| a | b |"), Some("note one"))
            )),
            format!("The user answered: \"Which layout?\"=\"Grid\" selected preview:\n## Grid\n\n| a | b | notes: note one. {careful}")
        );
        assert_eq!(
            content(Answer::Annotated(
                answer("Plain"),
                note(None, Some("first plus"))
            )),
            format!("The user answered: \"Which layout?\"=\"Plain\" notes: first plus. {careful}")
        );
        assert_eq!(
            content(Answer::Annotated(answer("Grid"), note(Some("## Grid"), None))),
            "Your questions have been answered: \"Which layout?\"=\"Grid\" selected preview:\n## Grid. You can now continue with these answers in mind."
        );
        assert_eq!(
            content(Answer::Annotated(
                answer(NOTES_ONLY),
                note(None, Some("first"))
            )),
            format!(
                "The user answered: \"Which layout?\"=(no option selected) notes: first. {careful}"
            )
        );
        assert_eq!(
            content(Answer::Annotated(
                answer(NO_PREFERENCE),
                note(Some("## Rows"), Some("later"))
            )),
            format!("The user answered: \"Which layout?\"=(no option selected) notes: later. {careful} The user skipped question 1; a skip is not a yes.")
        );
    }
}
