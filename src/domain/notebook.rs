//! Reading and editing the source of one Jupyter notebook cell.

use serde_json::{json, Value};

const INVALID: &str = "Notebook file is not valid JSON (it may be truncated, corrupted, or still being written): JSON Parse error: Expected '}'";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Replace,
    Insert,
    Delete,
}

/// The cell the change writes or removes. An insert's ID belongs to the new cell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellChange {
    pub operation: Operation,
    pub id: String,
    pub old_source: String,
    pub new_source: String,
}

impl CellChange {
    pub fn result(&self) -> String {
        match self.operation {
            Operation::Replace => format!("Updated cell {} with {}", self.id, self.new_source),
            Operation::Insert => format!("Inserted cell {} with {}", self.id, self.new_source),
            Operation::Delete => format!("Deleted cell {}", self.id),
        }
    }
}

/// Read accepts both the original list of lines and the string written by NotebookEdit.
fn source(cell: &Value) -> Result<String, String> {
    match &cell["source"] {
        Value::String(text) => Ok(text.clone()),
        Value::Array(lines) => lines
            .iter()
            .map(Value::as_str)
            .collect::<Option<String>>()
            .ok_or_else(|| INVALID.to_owned()),
        _ => Err(INVALID.into()),
    }
}

pub fn read(bytes: &[u8]) -> Result<String, String> {
    let notebook: Value = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    let mut blocks = Vec::new();
    for cell in notebook["cells"].as_array().ok_or(INVALID)? {
        let id = cell["id"].as_str().ok_or(INVALID)?;
        let kind = match cell["cell_type"].as_str().ok_or(INVALID)? {
            "code" => String::new(),
            kind => format!("<cell_type>{kind}</cell_type>"),
        };
        let text = source(cell)?;
        blocks.push(format!(r#"<cell id="{id}">{kind}{text}</cell id="{id}">"#));
    }
    Ok(blocks.join("\n"))
}

/// The caller supplies the random ID so that the proposal, preview and write agree.
pub fn edit(
    bytes: &[u8],
    target: &str,
    operation: Operation,
    new_source: &str,
    inserted_id: &str,
) -> Result<(Vec<u8>, CellChange), String> {
    let mut notebook: Value = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    let cells = notebook["cells"].as_array_mut().ok_or(INVALID)?;
    let at = cells
        .iter()
        .position(|cell| cell["id"] == target)
        .ok_or_else(|| format!("Cell with ID \"{target}\" not found in notebook."))?;
    let mut change = CellChange {
        operation,
        id: target.to_owned(),
        old_source: String::new(),
        new_source: new_source.to_owned(),
    };
    match operation {
        Operation::Replace => {
            change.old_source = source(&cells[at])?;
            cells[at]["source"] = Value::from(new_source);
        }
        Operation::Insert => {
            change.id = inserted_id.to_owned();
            cells.insert(
                at + 1,
                json!({
                    "cell_type": "code", "id": inserted_id, "source": new_source,
                    "metadata": {}, "execution_count": null, "outputs": []
                }),
            );
        }
        Operation::Delete => {
            change.old_source = source(&cells[at])?;
            cells.remove(at);
        }
    }
    // serde_json preserves object order. Its pretty printer uses two spaces per level;
    // halve only the leading indentation, leaving spaces inside strings untouched.
    let mut written = Vec::new();
    for line in format!("{notebook:#}").lines() {
        let spaces = line.len() - line.trim_start_matches(' ').len();
        written.extend_from_slice(&line.as_bytes()[spaces / 2..]);
        written.push(b'\n');
    }
    Ok((written, change))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NB: &[u8] = br##"{"cells":[{"cell_type":"code","id":"c1","metadata":{"z":2,"a":1},"source":["one"]},{"cell_type":"markdown","id":"c2","metadata":{},"source":["# Two"]}],"metadata":{"z":1,"a":0},"nbformat":4,"nbformat_minor":5}"##;

    /// fixtures/authorization/notebook-edit-print.json, readResult and invalidNotebook.
    #[test]
    fn notebook_read_formats_cell_sources_and_rejects_broken_json() {
        assert_eq!(read(NB).unwrap(),
            "<cell id=\"c1\">one</cell id=\"c1\">\n<cell id=\"c2\"><cell_type>markdown</cell_type># Two</cell id=\"c2\">");
        assert_eq!(read(b"{ not json\n").unwrap_err(),
            "Notebook file is not valid JSON (it may be truncated, corrupted, or still being written): JSON Parse error: Expected '}'");
    }

    /// fixtures/authorization/notebook-edit-print.json, expected.replace and fileFormat.
    #[test]
    fn notebook_replace_keeps_other_cells_metadata_and_key_order() {
        let (bytes, cell) = edit(NB, "c1", Operation::Replace, "new", "").unwrap();
        assert_eq!(cell.old_source, "one");
        assert_eq!(cell.result(), "Updated cell c1 with new");
        assert_eq!(
            read(&bytes).unwrap(),
            read(NB).unwrap().replace("one", "new")
        );
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.starts_with("{\n \"cells\": [\n  {\n   \"cell_type\": \"code\","));
        assert!(text.ends_with("\n}\n"));
        let original = std::str::from_utf8(NB).unwrap();
        let parsed: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.to_string(), original.replace("[\"one\"]", "\"new\""));
    }

    /// fixtures/authorization/notebook-edit-print.json, expected.insert, delete and rule.
    #[test]
    fn notebook_insert_after_the_named_cell_then_delete_by_id() {
        let (bytes, cell) = edit(NB, "c1", Operation::Insert, "new", "abcdef12").unwrap();
        assert_eq!(cell.result(), "Inserted cell abcdef12 with new");
        let inserted: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            inserted["cells"][1].to_string(),
            r#"{"cell_type":"code","id":"abcdef12","source":"new","metadata":{},"execution_count":null,"outputs":[]}"#
        );
        assert_eq!(inserted["cells"][2]["id"], "c2");
        let (bytes, cell) = edit(&bytes, "c2", Operation::Delete, "", "").unwrap();
        assert_eq!(cell.result(), "Deleted cell c2");
        let deleted: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            deleted["cells"],
            json!([inserted["cells"][0], inserted["cells"][1]])
        );
        assert_eq!(
            edit(&bytes, "c2", Operation::Delete, "", "").unwrap_err(),
            "Cell with ID \"c2\" not found in notebook."
        );
    }
}
