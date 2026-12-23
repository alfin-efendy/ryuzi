//! The review dialog's rows against the recorded screens
//! (fixtures/background/workflow-shell-120x40.json, the r- cases).

use super::super::permission_rows::permission_rows_from;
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

/// The reviewed script and arguments of a prompt for the case `r-args`, replaced.
fn replaced(script: &str, args: Value, name: Option<&str>) -> Prompt {
    let mut prompt = prompt(&recorded("r-args"), r"C:\ws");
    let rule = name.map(|name| Rule {
        tool: "Workflow".into(),
        content: Some(name.into()),
    });
    prompt.question.offer = rule.map_or(Offer::Nothing, Offer::Rule);
    prompt.question.workflow = Some(Box::new(crate::application::tools::workflow::Review {
        script: script.into(),
        args: Some(args),
    }));
    prompt.workflow = Review::of(&prompt.question, None);
    prompt
}

/// A script of more than 200,000 UTF-16 units is not shown, so it cannot be approved, whatever
/// its phases (source only, chunk-9sxvdk0x.js `kn`, `de`).
#[test]
fn a_script_too_long_to_show_cannot_be_approved() {
    let script = |units: usize| {
        let head = "export const meta = { name: 'a', description: 'Too long' };
await agent('x');
//";
        format!("{head}{}", "x".repeat(units - head.len()))
    };
    let shown = replaced(&script(200_000), Value::from("a"), Some("marker53"));
    assert_eq!(shown.choices().len(), 4);

    let mut hidden = replaced(&script(200_001), Value::from("a"), Some("marker53"));
    assert_eq!(hidden.choices(), ["No"]);
    let rows = permission_rows(&hidden, 120, 40);
    let why = "  (script of 200,001 characters cannot be shown in full — approval is unavailable; \
               deny or send feedback)";
    assert!(rows.iter().any(|row| row == why), "{rows:?}");
    assert!(!rows.iter().any(|row| row.contains("Too long")), "{rows:?}");
    // The editor can still make it one that can be shown.
    hidden.workflow.as_mut().unwrap().edit(&script(200_000));
    assert_eq!(hidden.choices().len(), 4);
}

/// Arguments of more than 200,000 UTF-16 units are not shown, so no rule is offered (source
/// only, chunk-3ng23a62.js `sb` and `pD`; chunk-9sxvdk0x.js `kn`).
#[test]
fn arguments_too_long_to_show_take_the_rule_away() {
    let script = "export const meta = { name: 'a', description: 'b' };
await agent('x');
";
    let shown = replaced(script, "a".repeat(200_000).into(), Some("marker53"));
    assert_eq!(shown.choices().len(), 4);
    let hidden = replaced(script, "a".repeat(200_001).into(), Some("marker53"));
    assert_eq!(hidden.choices(), ["Yes, run it", "View raw script", "No"]);
    let rows = permission_rows(&hidden, 120, 40);
    let why = "  args: (value cannot be shown in full — approval withheld; one-time options only)";
    assert!(rows.iter().any(|row| row == why), "{rows:?}");
}

/// A description or arguments of more than one line or 80 cells stand behind a gutter (source
/// only below the screen's width, chunk-3ng23a62.js `eO`).
#[test]
fn more_than_a_line_or_80_cells_stand_behind_a_gutter() {
    let script = |description: &str| {
        format!(
            "export const meta = {{ name: 'a', description: '{description}' }};
return 1;
"
        )
    };
    let rows = |cells: usize, args: Value| {
        permission_rows(&replaced(&script(&"d".repeat(cells)), args, None), 120, 40)
    };
    let has = |rows: &[String], row: String| assert!(rows.contains(&row), "{row}: {rows:?}");
    has(&rows(80, "a".into()), format!("  {}", "d".repeat(80)));
    has(&rows(81, "a".into()), format!("  │ {}", "d".repeat(81)));

    has(
        &rows(1, "a".repeat(80).into()),
        format!("  args: {}", "a".repeat(80)),
    );
    has(
        &rows(1, "a".repeat(81).into()),
        format!("  │ args: {}", "a".repeat(81)),
    );
    let lines = rows(
        1,
        "one
two"
        .into(),
    );
    has(&lines, "  │ args: one".into());
    has(&lines, "  │ two".into());
}

/// Characters that draw nothing are shown by their code in all the review shows, so that the user
/// approves no text they cannot see: a Hangul filler is a name JavaScript accepts (source only,
/// chunk-sgwgm3b0.js `Iae`, which writes each as `<U+3164>`).
#[test]
fn characters_that_draw_nothing_are_shown_by_their_code() {
    let script = "export const meta = { name: 'a', description: 'd\u{3164}d' };\n\
                  const \u{3164} = 1;\nawait agent('p\u{2800}p\u{fe0f}');\n";
    let mut prompt = replaced(script, "a\u{115f}a".into(), None);
    let has = |prompt: &Prompt, text: &str| {
        let rows = permission_rows(prompt, 120, 40);
        assert!(
            rows.iter().any(|row| row.contains(text)),
            "{text}: {rows:?}"
        );
    };
    has(&prompt, r"d\u{3164}d");
    has(&prompt, r"p\u{2800}p\u{fe0f}");
    has(&prompt, r"args: a\u{115f}a");
    prompt.workflow.as_mut().unwrap().toggle();
    has(&prompt, r"const \u{3164} = 1;");
    has(&prompt, r"agent('p\u{2800}p\u{fe0f}')");
}

/// An emoji sequence is drawn whole: its selector, joiners and tags hide nothing (source only,
/// chunk-sgwgm3b0.js `pf`, which leaves the registered sequences as they are).
#[test]
fn an_emoji_sequence_is_shown_whole() {
    for emoji in [
        "\u{26a0}\u{fe0f}",
        "1\u{fe0f}\u{20e3}",
        "\u{1f44d}\u{1f3fd}",
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
        "\u{1f3f3}\u{fe0f}\u{200d}\u{1f308}",
        "\u{1f3f4}\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
    ] {
        let text = format!("a{emoji} {emoji}b");
        assert_eq!(visible(&text, false), text);
        assert_eq!(one_line(&text), text);
    }
}

/// What no emoji sequence holds is shown by its code, beside an emoji too, as are the characters
/// that draw nothing and are no default ignorables (chunk-9w54w8k8.js `uBi`, chunk-sgwgm3b0.js
/// `sf`).
#[test]
fn a_hidden_character_beside_an_emoji_is_shown() {
    for (before, hidden, code) in [
        // Tags spell text after any emoji but the flags of three nations.
        ("\u{1f600}", "\u{e0041}", r"\u{e0041}"),
        ("\u{1f3f4}", "\u{e0041}\u{e007f}", r"\u{e0041}\u{e007f}"),
        ("\u{26a0}\u{fe0f}", "\u{fe0f}", r"\u{fe0f}"),
        ("\u{1f600}", "\u{200d}", r"\u{200d}"),
        ("1", "\u{fe0f}", r"\u{fe0f}"),
        ("a", "\u{200d}", r"\u{200d}"),
        ("a", "\u{1107f}", r"\u{1107f}"),
        ("a", "\u{16fe4}", r"\u{16fe4}"),
        ("a", "\u{10eeee}", r"\u{10eeee}"),
        ("a", "\u{378}", r"\u{378}"),
    ] {
        let shown = visible(&format!("{before}{hidden}b"), false);
        assert_eq!(shown, format!("{before}{code}b"));
    }
}

/// A click's cells follow each choice of a review, whole or cut at its top
/// (f02-terminal-interaction R65).
#[test]
fn the_choices_of_a_whole_or_cut_review_take_clicks() {
    let prompt = prompt(&recorded("r-inline-yes"), r"C:\ws");
    let whole = permission_rows(&prompt, 120, 40);
    for height in [40, 8] {
        let mut options = Options::default();
        let rows = permission_rows_from(&prompt, 120, height, None, &mut options);
        assert_eq!(rows.len() < whole.len(), height == 8, "{rows:?}");
        for index in 0..prompt.choices().len() {
            let number = format!("{}. ", index + 1);
            // The review numbers its phases too, above the choices.
            let at = rows
                .iter()
                .rposition(|row| row.trim_start_matches([' ', '❯']).starts_with(&number))
                .unwrap_or_else(|| panic!("no choice {number}: {rows:?}"));
            assert_eq!(options.at((at, 1)), Some(index), "{height}");
            assert_eq!(options.at((at, 118)), Some(index), "{height}");
            for edge in [0, 119] {
                assert_eq!(options.at((at, edge)), None, "{height} {edge}");
            }
        }
    }
}
