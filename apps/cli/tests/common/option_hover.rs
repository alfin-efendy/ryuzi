//! Sends the gestures of a case of fixtures/terminal/option-hover-120x40.json
//! (f02-terminal-interaction R22 and R65) to an open prompt or dialog of the packaged binary whose
//! options are on the recorded rows, and compares the cells marked after each.

use std::collections::{BTreeMap, BTreeSet};

use crate::common;
use crate::common::json::Json;
use crate::common::shell::{keys, raw, Capture, Step};

type Cells = BTreeSet<(usize, usize)>;

/// The steps of case `name`, each with a label of its own.
fn recorded(name: &str) -> Vec<(String, Json)> {
    let fixture = common::fixture("terminal/option-hover-120x40.json");
    let case = (fixture["cases"].array().iter())
        .find(|case| case["name"].str() == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    (case["steps"].array().iter().enumerate())
        .map(|(i, step)| {
            let label = format!("{name} {i} {}", step["label"].str());
            (label, step.clone())
        })
        .collect()
}

/// The gestures of case `name`.
pub fn gestures(name: &str) -> Vec<Step> {
    (recorded(name).iter())
        .filter_map(|(label, step)| match (step.get("raw"), step.get("keys")) {
            (Some(bytes), _) => Some(raw(label, bytes.str())),
            (_, Some(names)) => {
                let names = names.strings();
                let names: Vec<_> = names.iter().map(String::as_str).collect();
                Some(keys(label, &names))
            }
            _ => None,
        })
        .collect()
}

/// The cells of `runs`, each a row, a first column, the column after the last and a kind, that
/// are drawn on a mark's background, and those in inverse video.
fn cells<'a>(runs: impl Iterator<Item = (usize, i64, i64, &'a str)>) -> (Cells, Cells) {
    let (mut marked, mut inverse) = (Cells::new(), Cells::new());
    for (row, from, to, kind) in runs {
        let run = (from as usize..to as usize).map(|column| (row, column));
        // The userMessageBackground of the dark and of the light theme.
        if kind.contains("bg=#373737") || kind.contains("bg=#f0f0f0") {
            marked.extend(run.clone());
        }
        if kind.contains("inverse") {
            inverse.extend(run);
        }
    }
    (marked, inverse)
}

/// Compares the marks after each gesture of case `name`, and the inverse cells too when the case
/// has no colours.
pub fn check(name: &str, capture: &Capture) {
    let mut styles: BTreeMap<usize, Json> = BTreeMap::new();
    let mut top = 0;
    let mut compared = 0;
    for (label, step) in recorded(name) {
        if let Some(Json::Object(rows)) = step.get("styles") {
            for (row, runs) in rows {
                styles.insert(row.parse().unwrap(), runs.clone());
            }
        }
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
        let want = cells(styles.iter().flat_map(|(&row, runs)| {
            (runs.array().iter())
                .map(move |run| (row, run[0].integer(), run[1].integer(), run[2].str()))
        }));
        let screen = capture.screen(&label);
        let got = cells(
            (screen["styles"].array().iter())
                .map(|run| {
                    let row = run[0].integer() as usize;
                    (row, run[1].integer(), run[2].integer(), run[3].str())
                })
                .filter(|&(row, ..)| row >= top),
        );
        assert_eq!(got.0, want.0, "{label}: the marked cells");
        if name.ends_with("-mono") {
            assert_eq!(got.1, want.1, "{label}: the inverse cells");
        }
        compared += 1;
    }
    assert!(compared > 1, "{name}");
}
