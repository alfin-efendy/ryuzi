//! The review dialog's rows against the recorded screens
//! (fixtures/background/workflow-shell-120x40.json, the r- cases).

use super::*;
use crate::application::tools::{Offer, Question};
use crate::domain::permission::{Ask, Rule};
use serde_json::Value;
use std::sync::mpsc;

const FIXTURE: &str =
    include_str!("../../../../../../../../tests/fixtures/background/workflow-shell-120x40.json");

fn recorded(name: &str) -> Value {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    cases
        .iter()
        .find(|case| case["case"] == name)
        .unwrap()
        .clone()
}

/// The recorded screen `label` of `case`, 40 rows, with `workspace` for its `{ws}`.
fn screen(case: &Value, label: &str, workspace: &str) -> Vec<String> {
    let screens = case["screens"].as_array().unwrap();
    let screen = screens
        .iter()
        .find(|screen| screen["label"] == label)
        .unwrap();
    (0..40)
        .map(|n| {
            let row = screen["rows"][n.to_string()].as_str().unwrap_or_default();
            row.replace("{ws}", workspace).replace("Claude", "Ryuzi")
        })
        .collect()
}

/// The dialog the case's first call opens, its script the call's own, the file it names or the
/// file of the name, as the engine reviews it.
fn prompt(case: &Value, workspace: &str) -> Prompt {
    let call = &case["queue"][0];
    let input = call["input"].as_object().unwrap().clone();
    let file = |suffix: &str| {
        let files = case["files"].as_array().unwrap();
        let found = files
            .iter()
            .find(|file| file["path"].as_str().unwrap().ends_with(suffix));
        found.unwrap()["text"].as_str().unwrap().to_owned()
    };
    let name = input.get("name").and_then(Value::as_str);
    let script = match (input.get("scriptPath"), name) {
        (Some(_), _) => file("path53.js"),
        (None, Some(name)) => file(&format!("{name}.js")),
        (None, None) => input["script"].as_str().unwrap().to_owned(),
    };
    let args = input.get("args").map(Value::to_string);
    let rule = name.map(|name| Rule {
        tool: "Workflow".into(),
        content: Some(name.into()),
    });
    let question = Question {
        mode_revision: 0,
        ask: Ask::Workflow,
        offer: rule.clone().map_or(Offer::Nothing, Offer::Rule),
        change: None,
        workflow: None,
    };
    Prompt {
        mcp: None,
        call: ToolUse {
            id: call["id"].as_str().unwrap().into(),
            name: "Workflow".into(),
            input,
        },
        search: None,
        question,
        file: String::new(),
        hunks: Vec::new(),
        focus: 0,
        past: 0,
        drawn: true,
        description_expanded: false,
        amend: [None, None],
        workflow: Some(Box::new(Review::new(script, args, rule, workspace.into()))),
        reply: mpsc::channel().0,
    }
}

/// The dialog's rows and the recorded rows they stand for: from the recorded rule down, or the
/// whole screen where the dialog is taller than it.
fn compared(prompt: &Prompt, want: Vec<String>) -> (Vec<String>, Vec<String>) {
    let rows = permission_rows(prompt, 120, 40);
    let from = want
        .iter()
        .position(|row| row.starts_with('─'))
        .unwrap_or(0);
    let want: Vec<String> = want[from..].to_vec();
    let got = rows[rows.len().saturating_sub(want.len())..]
        .iter()
        .map(|row| row.trim_end().to_owned())
        .collect();
    (got, want)
}

/// Each recorded review whose dialog opens as it shows first.
#[test]
fn the_reviews_show_the_recorded_rows() {
    for name in [
        "r-inline-yes",
        "r-path-yes",
        "r-rich",
        "r-inferred",
        "r-plain",
        "r-args",
        "r-long",
        "r-wrap-one",
        "r-wrap-three",
        "r-wide",
        "r-desc",
    ] {
        let case = recorded(name);
        let prompt = prompt(&case, r"C:\ws");
        let (got, want) = compared(&prompt, screen(&case, "dialog", r"C:\ws"));
        assert_eq!(got, want, "{name}");
    }
}

/// A call by name offers the rule for its name, under its folder where the row is too narrow;
/// an ask rule for the name takes nothing from the choices (r-named-askrule).
#[test]
fn a_named_review_offers_its_rule() {
    // Folders as long as the recorded ones, so the choice wraps where the recording's did.
    for (name, length) in [
        ("r-named-yes", 69),
        ("r-named-saved", 71),
        ("r-named-askrule", 71),
    ] {
        let case = recorded(name);
        let workspace = "w".repeat(length);
        let prompt = prompt(&case, &workspace);
        let (got, want) = compared(&prompt, screen(&case, "dialog", &workspace));
        assert_eq!(got, want, "{name}");
    }
}

/// The third choice shows the script and names the way back (r-rich, r-inline-raw).
#[test]
fn the_toggle_shows_the_script() {
    let case = recorded("r-rich");
    let mut prompt = prompt(&case, r"C:\ws");
    prompt.focus = 1;
    prompt.workflow.as_mut().unwrap().toggle();
    let (got, want) = compared(&prompt, screen(&case, "raw", r"C:\ws"));
    assert_eq!(got, want);
}

/// The toggle is no answer, and takes no words; Yes and No do (r-inline-amend-yes and -no).
#[test]
fn tab_opens_yes_and_no_alone() {
    let case = recorded("r-inline-yes");
    let mut prompt = prompt(&case, r"C:\ws");
    assert!(prompt.amendable(0) && !prompt.amendable(1) && prompt.amendable(2));
    prompt.amend[0] = Some(Amend::default());
    let amended = recorded("r-inline-amend-yes");
    let (got, want) = compared(&prompt, screen(&amended, "tab", r"C:\ws"));
    assert_eq!(got, want);
}

/// An edit that empties the script leaves no Yes, and the dialog says why (source only,
/// chunk-9sxvdk0x.js `kn`).
#[test]
fn an_emptied_script_cannot_be_approved() {
    let case = recorded("r-named-yes");
    let mut prompt = prompt(&case, r"C:\ws");
    prompt.workflow.as_mut().unwrap().edit("");
    assert_eq!(prompt.choices(), ["No"]);
    let rows = permission_rows(&prompt, 120, 40);
    let why =
        "  (the edited script is empty — approval is unavailable; edit it again, deny or send";
    assert!(rows.iter().any(|row| row.starts_with(why)), "{rows:?}");
    let edited = prompt.workflow.as_ref().unwrap().edited_script();
    assert_eq!(edited.as_deref(), Some(""));
}
