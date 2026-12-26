//! Waits for the cells an input redraws, so that a step's snapshot is not taken before the redraw
//! on a loaded machine, however late it comes.

use std::collections::BTreeSet;

use super::shell::{
    acting, quick, wait_for_background, wait_for_inverse, wait_for_not_inverse, Step,
};

/// A wait, still to be given its step label.
pub type Wait = Box<dyn Fn(&str) -> Step>;

/// The cells of inverse runs given as (row, first column, column after the last).
pub fn cells(runs: &[(usize, usize, usize)]) -> BTreeSet<(usize, usize)> {
    runs.iter()
        .flat_map(|&(row, from, to)| (from..to).map(move |column| (row, column)))
        .collect()
}

pub fn inverse((row, column): (usize, usize)) -> Wait {
    Box::new(move |label| wait_for_inverse(label, row, column))
}

pub fn plain((row, column): (usize, usize)) -> Wait {
    Box::new(move |label| wait_for_not_inverse(label, row, column))
}

/// The wait for the cell's background to be `colour`, or the default one when that is empty.
pub fn background((row, column): (usize, usize), colour: &str) -> Wait {
    let colour = colour.to_owned();
    Box::new(move |label| wait_for_background(label, row, column, &colour))
}

/// The waits for the far cell of what appears in inverse video and of what disappears, from the
/// recorded runs `before` an input to those `after` it.
pub fn cell_waits(before: &[(usize, usize, usize)], after: &[(usize, usize, usize)]) -> Vec<Wait> {
    let (was, is) = (cells(before), cells(after));
    let mut waits: Vec<Wait> = Vec::new();
    waits.extend(is.difference(&was).last().map(|&cell| inverse(cell)));
    waits.extend(was.difference(&is).last().map(|&cell| plain(cell)));
    waits
}

/// Adds `action`, a step labelled `label`, its snapshot taken once `waits` have seen what it
/// changes; with none, once the screen is quiet. Returns the label of the input's write.
pub fn push_waited(steps: &mut Vec<Step>, label: &str, action: Step, waits: Vec<Wait>) -> String {
    if waits.is_empty() {
        steps.push(action);
        return label.to_owned();
    }
    steps.push(acting(action));
    push_waits(steps, label, waits);
    format!("{label} input")
}

/// Adds `waits`, the last under `label`: its snapshot is taken once every one has passed.
pub fn push_waits(steps: &mut Vec<Step>, label: &str, waits: Vec<Wait>) {
    let last = waits.len() - 1;
    for (n, wait) in waits.iter().enumerate() {
        steps.push(if n == last {
            wait(label)
        } else {
            quick(wait(&format!("{label} {n}")))
        });
    }
}
