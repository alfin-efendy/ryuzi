//! Sends the gestures of a case of fixtures/terminal/option-hover-120x40.json
//! (f02-terminal-interaction R22 and R65) to an open prompt or dialog of the packaged binary whose
//! options are on the recorded rows, and compares the cells marked after each.

use std::collections::{BTreeMap, BTreeSet};

use crate::common;
use crate::common::json::Json;
use crate::common::shell::{keys, raw, Capture, Step};
use crate::common::waits::{background, cell_waits, push_waited, Wait};

/// What marks an option: the cells on a mark's background, with its colour, and those in inverse
/// video.
#[derive(Clone, Default)]
struct Marks {
    marked: BTreeMap<(usize, usize), String>,
    inverse: BTreeSet<(usize, usize)>,
}

impl Marks {
    /// The marks of `runs`, each a row, a first column, the column after the last and a style.
    fn of<'a>(runs: impl Iterator<Item = (usize, i64, i64, &'a str)>) -> Marks {
        let mut marks = Marks::default();
        for (row, from, to, style) in runs {
            let run = (from as usize..to as usize).map(|column| (row, column));
            // The userMessageBackground of the dark and of the light theme.
            for colour in ["#373737", "#f0f0f0"] {
                if style.contains(&format!("bg={colour}")) {
                    marks
                        .marked
                        .extend(run.clone().map(|cell| (cell, colour.to_owned())));
                }
            }
            if style.contains("inverse") {
                marks.inverse.extend(run);
            }
        }
        marks
    }
}

/// The steps of case `name`, each with a label of its own and the marks after it.
fn recorded(name: &str) -> Vec<(String, Json, Marks)> {
    let fixture = common::fixture("terminal/option-hover-120x40.json");
    let case = (fixture["cases"].array().iter())
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    // A step records the styles of the rows it changed.
    let mut styles: BTreeMap<usize, Json> = BTreeMap::new();
    (case["steps"].array().iter().enumerate())
        .map(|(i, step)| {
            if let Some(Json::Object(rows)) = step.get("styles") {
                for (row, runs) in rows {
                    styles.insert(row.parse().unwrap(), runs.clone());
                }
            }
            let marks = Marks::of(styles.iter().flat_map(|(&row, runs)| {
                (runs.array().iter())
                    .map(move |run| (row, run[0].integer(), run[1].integer(), run[2].str()))
            }));
            let label = format!("{name} {i} {}", step["label"].str());
            (label, step.clone(), marks)
        })
        .collect()
}

/// The waits for the far cell of the marks that a gesture of case `name` draws and of those it
/// takes away; the inverse cells too when the case has no colours. None when no mark changes.
fn changes(name: &str, before: &Marks, after: &Marks) -> Vec<Wait> {
    let drawn = (after.marked.iter())
        .filter(|(cell, colour)| before.marked.get(cell) != Some(colour))
        .next_back();
    let gone = (before.marked.keys())
        .filter(|cell| !after.marked.contains_key(cell))
        .next_back();
    let mut waits = Vec::new();
    waits.extend(drawn.map(|(&cell, colour)| background(cell, colour)));
    waits.extend(gone.map(|&cell| background(cell, "")));
    if name.ends_with("-mono") {
        let runs = |marks: &Marks| -> Vec<(usize, usize, usize)> {
            (marks.inverse.iter())
                .map(|&(row, column)| (row, column, column + 1))
                .collect()
        };
        waits.extend(cell_waits(&runs(before), &runs(after)));
    }
    waits
}

/// The gestures of case `name`, the snapshot of each taken once the marks it changes are drawn.
pub fn gestures(name: &str) -> Vec<Step> {
    let mut steps = Vec::new();
    let mut before = Marks::default();
    for (label, step, after) in recorded(name) {
        let action = match (step.get("raw"), step.get("keys")) {
            (Some(bytes), _) => Some(raw(&label, bytes.str())),
            (_, Some(names)) => {
                let names = names.strings();
                let names: Vec<_> = names.iter().map(String::as_str).collect();
                Some(keys(&label, &names))
            }
            _ => None,
        };
        if let Some(action) = action {
            push_waited(&mut steps, &label, action, changes(name, &before, &after));
        }
        before = after;
    }
    steps
}

/// Compares the marks after each gesture of case `name`, and the inverse cells too when the case
/// has no colours.
pub fn check(name: &str, capture: &Capture) {
    let mut top = 0;
    let mut compared = 0;
    for (label, step, want) in recorded(name) {
        if step["label"].str() == "before" {
            let Json::Object(rows) = &step["rows"] else {
                panic!("{label}: rows")
            };
            top = (rows.iter().map(|(row, _)| row.parse().unwrap()))
                .min()
                .unwrap();
        }
        if step.get("raw").is_none() && step.get("keys").is_none() {
            continue;
        }
        let screen = capture.screen(&label);
        let got = Marks::of(
            (screen["styles"].array().iter())
                .map(|run| {
                    let row = run[0].integer() as usize;
                    (row, run[1].integer(), run[2].integer(), run[3].str())
                })
                .filter(|&(row, ..)| row >= top),
        );
        assert_eq!(got.marked, want.marked, "{label}: the marked cells");
        if name.ends_with("-mono") {
            assert_eq!(got.inverse, want.inverse, "{label}: the inverse cells");
        }
        compared += 1;
    }
    assert!(compared > 1, "{name}");
}
