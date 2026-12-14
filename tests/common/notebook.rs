//! The two-cell notebook and queued calls of authorization/notebook-edit-{print,120x40}.json.

use std::path::Path;

use crate::common::mock::tool_use_script;
use serde_json::{json, Value};

pub const ORIGINAL: &str = r##"{
 "cells": [
  {
   "cell_type": "code",
   "execution_count": null,
   "id": "c1",
   "metadata": {},
   "outputs": [],
   "source": [
    "print('one')"
   ]
  },
  {
   "cell_type": "markdown",
   "id": "c2",
   "metadata": {},
   "source": [
    "# Two"
   ]
  }
 ],
 "metadata": {
  "kernelspec": {
   "display_name": "Python 3",
   "language": "python",
   "name": "python3"
  },
  "language_info": {
   "name": "python"
  }
 },
 "nbformat": 4,
 "nbformat_minor": 5
}
"##;

pub fn script(number: usize, tool: &str, input: Value) -> String {
    let id = format!("toolu_c08_0904{number:02}");
    tool_use_script(&format!("msg_{id}"), &id, tool, &input.to_string())
}

pub fn calls(ws: &Path, interactive: bool) -> Vec<String> {
    let nb = ws.join("nb.ipynb");
    let bad = ws.join("bad.ipynb");
    let replace = json!({"notebook_path": nb, "cell_id": "c1", "new_source": "print('replaced')"});
    let insert = json!({"notebook_path": nb, "cell_id": "c1", "new_source": "print('inserted')",
                        "cell_type": "code", "edit_mode": "insert"});
    let delete =
        json!({"notebook_path": nb, "cell_id": "c2", "new_source": "", "edit_mode": "delete"});
    let mut calls = vec![
        ("Read", json!({"file_path": nb})),
        ("NotebookEdit", replace.clone()),
    ];
    if interactive {
        calls.push(("NotebookEdit", replace));
    }
    calls.push(("NotebookEdit", insert));
    calls.push(("NotebookEdit", delete));
    let edit = |path, id| {
        (
            "NotebookEdit",
            json!({"notebook_path": path, "cell_id": id, "new_source": "x = 1"}),
        )
    };
    calls.push(edit(nb, "nope"));
    if !interactive {
        calls.push(("Read", json!({"file_path": bad})));
    }
    calls.push(edit(bad, "c1"));
    if !interactive {
        calls.push(edit(ws.join("missing.ipynb"), "c1"));
    }
    let first = if interactive { 51 } else { 1 };
    calls
        .into_iter()
        .enumerate()
        .map(|(i, (tool, input))| script(first + i, tool, input))
        .collect()
}

pub fn check_written(path: &Path) -> String {
    let written = std::fs::read_to_string(path).unwrap();
    let document: Value = serde_json::from_str(&written).unwrap();
    let id = document["cells"][1]["id"].as_str().unwrap();
    assert!(
        id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit()),
        "{id}"
    );
    let fixture = crate::common::fixture("authorization/notebook-edit-print.json");
    let expected = &fixture["cases"][1]["expect"]["filesAfterExit"]["nb.ipynb"];
    assert_eq!(written, expected.str().replace("{cellId8}", id));
    id.to_owned()
}
