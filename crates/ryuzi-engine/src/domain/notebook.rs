//! Reading a Jupyter notebook as the Read tool returns it, and changing one of its cells.
//!
//! The rules are the comparator's, measured in evidence 552e0f90-847a-4c06-a515-5fa6ca2e245d
//! (fixtures/authorization/notebook-edit-more-print.json) and, where a case did not reach them,
//! read in its bundle (chunk-apeq4vjx.js for the Read, chunk-gdz2eg6a.js for the edit).

use serde_json::{Map, Value};

/// What a Read of a file that is not JSON fails with, before the JSON reader's own detail. The
/// comparator's detail is its reader's ('JSON Parse error: …'); Ryuzi gives serde_json's.
pub const NOT_JSON: &str = "Notebook file is not valid JSON (it may be truncated, corrupted, or \
                            still being written): ";

/// What JSON that is not a notebook fails with: no `cells` list, or a cell that is not an object
/// whose `source` is a string or a list of strings.
const NOT_A_NOTEBOOK: &str = "Notebook file is not a valid Jupyter notebook (top-level \"cells\" \
                              must be an array of cell objects, each with a string or \
                              string-array \"source\").";

/// What a replace that would make a code cell of a cell with attachments fails with.
const ATTACHMENTS: &str = "The notebook was not changed: this cell has attachments (such as \
                           pasted images), and a code cell cannot hold attachments. To add code \
                           after this cell, use edit_mode=insert with cell_type=code and the \
                           same cell_id. To edit this cell's text, leave out cell_type and keep \
                           any `attachment:` links in new_source. Deleting this cell loses the \
                           attachments, so do that only if the user agrees.";

/// How many characters of text and picture data a cell's outputs may hold and still be shown.
const OUTPUT_LIMIT: usize = 10_000;

/// How many bytes the cells of a Read may take, as the compact JSON the comparator measures.
pub const READ_LIMIT: usize = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Replace,
    Insert,
    Delete,
}

/// The edit a NotebookEdit call asks for: `cell_id` is empty when the call names no cell.
#[derive(Clone, Copy, Debug)]
pub struct Edit<'a> {
    pub operation: Operation,
    pub cell_id: &'a str,
    pub cell_type: Option<&'a str>,
    pub new_source: &'a str,
}

/// The cell the change writes or removes. `id` is the cell as the call named it, or an inserted
/// cell's new ID, which is empty in a notebook of a format before 4.5. `old_cell_type` is the
/// type the replaced or deleted cell had before the edit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellChange {
    pub operation: Operation,
    pub id: String,
    pub old_source: String,
    pub new_source: String,
    pub old_cell_type: Option<String>,
}

impl CellChange {
    /// The ID of the inserted cell the [`result`](Self::result) `text` names.
    pub fn inserted(text: &str) -> Option<&str> {
        let (id, _) = text.strip_prefix("Inserted cell ")?.split_once(" with ")?;
        Some(id)
    }

    pub fn result(&self) -> String {
        match self.operation {
            Operation::Replace => format!("Updated cell {} with {}", self.id, self.new_source),
            Operation::Insert if self.id.is_empty() => {
                format!("Inserted a new cell with {}", self.new_source)
            }
            Operation::Insert => format!("Inserted cell {} with {}", self.id, self.new_source),
            Operation::Delete => format!("Deleted cell {}", self.id),
        }
    }
}

/// Why a notebook cannot be read: the text to fail with, or the size in bytes of cells that take
/// more than [`READ_LIMIT`].
#[derive(Debug, PartialEq, Eq)]
pub enum Unreadable {
    Invalid(String),
    TooLarge(usize),
}

/// A notebook file's text as the comparator takes it: UTF-8 with broken bytes replaced, without
/// its byte order mark, CR LF read as LF. `crlf` says that more of the line breaks among its
/// first 4096 characters are CR LF than are not, which is when an edit writes CR LF back.
struct Text {
    content: String,
    bom: bool,
    crlf: bool,
}

fn text(bytes: &[u8]) -> Text {
    let text = String::from_utf8_lossy(bytes);
    let (bom, text) = match text.strip_prefix('\u{feff}') {
        Some(rest) => (true, rest),
        None => (false, &*text),
    };
    let (mut crlf, mut lf, mut previous) = (0, 0, '\0');
    for character in text.chars().take(4096) {
        match (previous, character) {
            ('\r', '\n') => crlf += 1,
            (_, '\n') => lf += 1,
            _ => {}
        }
        previous = character;
    }
    Text {
        content: text.replace("\r\n", "\n"),
        bom,
        crlf: crlf > lf,
    }
}

/// A cell's source: the string, or the list of strings joined. None for any other shape.
fn source(cell: &Map<String, Value>) -> Option<String> {
    match cell.get("source")? {
        Value::String(text) => Some(text.clone()),
        Value::Array(lines) => lines.iter().map(Value::as_str).collect(),
        _ => None,
    }
}

/// The notebook's cells, or none when it is not a notebook ([`NOT_A_NOTEBOOK`]).
fn cells(notebook: &Value) -> Option<Vec<&Map<String, Value>>> {
    let cells = notebook.get("cells")?.as_array()?;
    cells
        .iter()
        .map(|cell| cell.as_object().filter(|cell| source(cell).is_some()))
        .collect()
}

/// Whether JavaScript takes `value` as true, as the comparator's checks do.
fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) | Some(Value::Bool(false)) => false,
        Some(Value::Number(number)) => number.as_f64().is_some_and(|number| number != 0.0),
        Some(Value::String(text)) => !text.is_empty(),
        Some(_) => true,
    }
}

/// A number as JavaScript prints it: the shortest digits that give the number back, as a whole
/// number or a decimal from 1e-6 up to 1e21 and with an exponent outside that
/// (written-form: 2.0 is '2', 1e21 '1e+21', 12345678901234567890 '12345678901234567000').
pub(super) fn js_number(number: f64) -> String {
    if number == 0.0 {
        return "0".to_owned();
    }
    if !number.is_finite() {
        return match number.is_nan() {
            true => "NaN".to_owned(),
            false => format!("{}Infinity", if number < 0.0 { "-" } else { "" }),
        };
    }
    let shortest = format!("{:e}", number.abs());
    let (mantissa, exponent) = shortest.split_once('e').expect("an exponent");
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let point = exponent.parse::<i32>().expect("a whole exponent") + 1;
    let count = digits.len() as i32;
    let body = if (count..=21).contains(&point) {
        format!("{digits}{}", "0".repeat((point - count) as usize))
    } else if (1..=21).contains(&point) {
        let (whole, fraction) = digits.split_at(point as usize);
        format!("{whole}.{fraction}")
    } else if (-5..=0).contains(&point) {
        format!("0.{}{digits}", "0".repeat(-point as usize))
    } else {
        let (first, rest) = digits.split_at(1);
        let sign = if point > 0 { '+' } else { '-' };
        let rest = match rest {
            "" => String::new(),
            rest => format!(".{rest}"),
        };
        format!("{first}{rest}e{sign}{}", (point - 1).abs())
    };
    match number < 0.0 {
        true => format!("-{body}"),
        false => body,
    }
}

/// A value as JavaScript writes it into a text: a missing one is 'undefined' (read-valid: a cell
/// with no cell_type is '<cell_type>undefined</cell_type>', an id 7 is 'cell id="7"').
fn js_text(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(Value::Null) => "null".to_owned(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Number(number)) => js_number(number.as_f64().unwrap_or_default()),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(items)) => {
            let items: Vec<String> = items.iter().map(js_item).collect();
            items.join(",")
        }
        Some(Value::Object(_)) => "[object Object]".to_owned(),
    }
}

/// A list's item as JavaScript joins it: nothing for null.
fn js_item(item: &Value) -> String {
    match item {
        Value::Null => String::new(),
        item => js_text(Some(item)),
    }
}

/// `value` as JavaScript's JSON.stringify writes it, with one space per level when `indent`:
/// numbers as [`js_number`], and an object's keys that are whole numbers first, in numeric order,
/// as JavaScript keeps them (written-form: keys '10' and '2' are written '2', '10', before the
/// others).
fn stringify(value: &Value, indent: bool, depth: usize, out: &mut String) {
    let line = |out: &mut String, depth: usize| {
        if indent {
            out.push('\n');
            out.push_str(&" ".repeat(depth));
        }
    };
    match value {
        Value::Number(number) => out.push_str(&js_number(number.as_f64().unwrap_or_default())),
        Value::Array(items) if !items.is_empty() => {
            out.push('[');
            for (at, item) in items.iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                line(out, depth + 1);
                stringify(item, indent, depth + 1, out);
            }
            line(out, depth);
            out.push(']');
        }
        Value::Object(members) if !members.is_empty() => {
            let index = |key: &str| {
                let canonical = key == "0" || (!key.starts_with('0') && !key.is_empty());
                let digits = key.bytes().all(|byte| byte.is_ascii_digit());
                let number = key.parse::<u32>().ok().filter(|number| *number < u32::MAX);
                number.filter(|_| canonical && digits)
            };
            let mut numbered: Vec<_> = members
                .iter()
                .filter(|(key, _)| index(key).is_some())
                .collect();
            numbered.sort_by_key(|(key, _)| index(key));
            let named = members.iter().filter(|(key, _)| index(key).is_none());
            out.push('{');
            for (at, (key, member)) in numbered.into_iter().chain(named).enumerate() {
                if at > 0 {
                    out.push(',');
                }
                line(out, depth + 1);
                out.push_str(&Value::from(key.as_str()).to_string());
                out.push(':');
                if indent {
                    out.push(' ');
                }
                stringify(member, indent, depth + 1, out);
            }
            line(out, depth);
            out.push('}');
        }
        // serde_json writes null, true, false, a string and an empty list or object as
        // JSON.stringify does.
        other => out.push_str(&other.to_string()),
    }
}

/// One output of a code cell as the Read shows it: its text, and the data and media type of the
/// picture it holds.
struct Output {
    kind: String,
    text: String,
    image: Option<(String, &'static str)>,
}

/// An output's text: a string, or a list joined.
fn output_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::Array(parts)) => parts.iter().map(js_item).collect(),
        value if truthy(value) => js_text(value),
        _ => String::new(),
    }
}

/// The picture among an output's data: the first of image/png and image/jpeg that is a string,
/// without its white space, when it is base64 and starts as a PNG, JPEG, GIF or WebP file does.
fn image(data: &Value) -> Option<(String, &'static str)> {
    let found = ["image/png", "image/jpeg"]
        .into_iter()
        .find_map(|kind| data.get(kind)?.as_str())?;
    let data: String = found.chars().filter(|c| !c.is_whitespace()).collect();
    let unpadded = data.trim_end_matches('=');
    let shaped = match data.len() - unpadded.len() {
        0 => data.len() % 4 != 1,
        1 | 2 => data.len().is_multiple_of(4),
        _ => false,
    };
    let digit = |byte: u8| match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    if !shaped || unpadded.bytes().any(|byte| digit(byte).is_none()) {
        return None;
    }
    let (mut start, mut bits, mut held) = (Vec::new(), 0u32, 0);
    for value in data.bytes().take(16).filter_map(digit) {
        bits = (bits << 6 | u32::from(value)) & 0xfff;
        held += 6;
        if held >= 8 {
            held -= 8;
            start.push((bits >> held) as u8);
        }
    }
    let kind = match start.as_slice() {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, 0xff, _, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => return None,
    };
    Some((data, kind))
}

/// The output `value` of a code cell, or none for a type the Read does not show.
fn output(value: &Value) -> Option<Output> {
    let kind = value.get("output_type")?.as_str()?;
    let (text, image) = match kind {
        "stream" => (output_text(value.get("text")), None),
        "execute_result" | "display_data" => {
            let data = value.get("data");
            let plain = data.and_then(|data| data.get("text/plain"));
            (output_text(plain), data.and_then(image))
        }
        "error" => {
            let mut lines = vec![format!(
                "{}: {}",
                js_text(value.get("ename")),
                js_text(value.get("evalue"))
            )];
            match value.get("traceback") {
                None | Some(Value::Null) => {}
                Some(Value::Array(trace)) => lines.extend(trace.iter().map(js_item)),
                Some(other) => lines.push(js_item(other)),
            }
            (lines.join("\n"), None)
        }
        _ => return None,
    };
    Some(Output {
        kind: kind.to_owned(),
        text,
        image,
    })
}

/// What a Read of the notebook in `bytes` returns: each cell as
/// `<cell id="{id}">{tags}{source}</cell id="{id}">`, a code cell's outputs under it, all joined
/// by line breaks (fixtures/authorization/notebook-edit-more-print.json, expected.read). A cell
/// without an ID is named by its position, 'cell-{n}'. The comparator returns a picture among the
/// outputs as an image block between the texts; Ryuzi's result is one text, so the picture is
/// left out, though it counts towards the outputs' limit as it does there. Nothing for a
/// notebook with no cells.
#[cfg(test)]
pub fn read(bytes: &[u8]) -> Result<String, Unreadable> {
    read_with_cells(bytes).map(|(text, _)| text)
}

pub fn read_with_cells(bytes: &[u8]) -> Result<(String, Value), Unreadable> {
    let text = text(bytes);
    let notebook: Value = serde_json::from_str(&text.content)
        .map_err(|error| Unreadable::Invalid(format!("{NOT_JSON}{error}")))?;
    let cells = cells(&notebook).ok_or_else(|| Unreadable::Invalid(NOT_A_NOTEBOOK.to_owned()))?;
    let language = notebook
        .pointer("/metadata/language_info/name")
        .filter(|name| !name.is_null());
    let mut blocks = Vec::new();
    let mut listed = Vec::new();
    for (at, cell) in cells.into_iter().enumerate() {
        let kind = cell.get("cell_type");
        let code = kind.and_then(Value::as_str) == Some("code");
        let id = match cell.get("id") {
            None | Some(Value::Null) => Value::from(format!("cell-{at}")),
            Some(id) => id.clone(),
        };
        let shown = js_text(Some(&id));
        let tags = match (code, language) {
            (false, _) => format!("<cell_type>{}</cell_type>", js_text(kind)),
            (true, Some(language)) if *language != "python" => {
                format!("<language>{}</language>", js_text(Some(language)))
            }
            (true, _) => String::new(),
        };
        let source = source(cell).expect("a checked cell");
        blocks.push(format!(
            r#"<cell id="{shown}">{tags}{source}</cell id="{shown}">"#
        ));
        // The cell as the comparator lists it before it measures the Read's size.
        let mut entry = Map::new();
        entry.extend(kind.map(|kind| ("cellType".to_owned(), kind.clone())));
        entry.insert("source".to_owned(), Value::from(source));
        let count = cell
            .get("execution_count")
            .filter(|count| code && truthy(Some(count)));
        entry.extend(count.map(|count| ("execution_count".to_owned(), count.clone())));
        entry.insert("cell_id".to_owned(), id);
        let outputs = cell.get("outputs").and_then(Value::as_array);
        if code {
            let language = language.cloned().unwrap_or_else(|| Value::from("python"));
            entry.insert("language".to_owned(), language);
        }
        if let Some(outputs) = outputs.filter(|outputs| code && !outputs.is_empty()) {
            let mut outputs: Vec<Option<Output>> = outputs.iter().map(output).collect();
            let mut held = 0;
            let large = outputs.iter().flatten().any(|output| {
                held += output.text.encode_utf16().count();
                held += output.image.as_ref().map_or(0, |(data, _)| data.len());
                held > OUTPUT_LIMIT
            });
            if large {
                outputs = vec![Some(Output {
                    kind: "stream".to_owned(),
                    text: format!(
                        "Outputs are too large to include. Use Bash with: cat <notebook_path> | \
                         jq '.cells[{at}].outputs'"
                    ),
                    image: None,
                })];
            }
            for output in outputs
                .iter()
                .flatten()
                .filter(|output| !output.text.is_empty())
            {
                blocks.push(format!("\n{}", output.text));
            }
            if outputs.iter().any(Option::is_none) {
                blocks.push("\nOutputs of an unknown type are not shown.".to_owned());
            }
            let outputs = outputs.into_iter().map(|output| {
                let Some(output) = output else {
                    return Value::Null;
                };
                let mut entry = Map::new();
                entry.insert("output_type".to_owned(), Value::from(output.kind));
                entry.insert("text".to_owned(), Value::from(output.text));
                if let Some((data, kind)) = output.image {
                    let mut image = Map::new();
                    image.insert("image_data".to_owned(), Value::from(data));
                    image.insert("media_type".to_owned(), Value::from(kind));
                    entry.insert("image".to_owned(), Value::Object(image));
                }
                Value::Object(entry)
            });
            entry.insert("outputs".to_owned(), outputs.collect());
        }
        listed.push(Value::Object(entry));
    }
    let mut measured = String::new();
    let listed = Value::Array(listed);
    stringify(&listed, false, 0, &mut measured);
    if measured.len() > READ_LIMIT {
        return Err(Unreadable::TooLarge(measured.len()));
    }
    Ok((blocks.join("\n"), listed))
}

/// Where `edit` applies among `cells`: the cell with that ID, else the cell at position n for
/// 'cell-{n}'; an insert goes after it, or first when no cell is named.
fn position(cells: &[Value], id: &str, operation: Operation) -> Result<usize, String> {
    let insert = operation == Operation::Insert;
    if id.is_empty() {
        return match insert {
            true => Ok(0),
            false => Err("Cell ID must be specified when not inserting a new cell.".to_owned()),
        };
    }
    let at = match cells.iter().position(|cell| cell["id"] == id) {
        Some(at) => at,
        None => {
            let digits = id
                .strip_prefix("cell-")
                .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                .ok_or_else(|| format!("Cell with ID \"{id}\" not found in notebook."))?;
            let within = digits.parse().ok().filter(|at| *at < cells.len());
            within.ok_or_else(|| {
                let index = js_number(digits.parse().unwrap_or(f64::INFINITY));
                format!("Cell with index {index} does not exist in notebook.")
            })?
        }
    };
    Ok(if insert { at + 1 } else { at })
}

/// The notebook in `bytes` after `edit`, and the cell it changed
/// (fixtures/authorization/notebook-edit-more-print.json, expected.replace, insert, delete and
/// writtenForm). `new_id` is the ID an inserted cell gets in a notebook of format 4.5 or later;
/// the caller supplies it so that the proposal, preview and write agree. The errors are the
/// comparator's, in its order: JSON that cannot be read, a file that is not a notebook, the cell.
pub fn edit(bytes: &[u8], edit: &Edit, new_id: &str) -> Result<(Vec<u8>, CellChange), String> {
    let text = text(bytes);
    let mut notebook = serde_json::from_str::<Value>(&text.content)
        .ok()
        .filter(|notebook| truthy(Some(notebook)))
        .ok_or("Notebook is not valid JSON.")?;
    if cells(&notebook).is_none() {
        return Err(NOT_A_NOTEBOOK.to_owned());
    }
    let number = |key: &str| {
        notebook
            .get(key)
            .and_then(Value::as_f64)
            .unwrap_or(f64::NAN)
    };
    let (format, minor) = (number("nbformat"), number("nbformat_minor"));
    let with_ids = format > 4.0 || (format == 4.0 && minor >= 5.0);
    let Some(Value::Array(cells)) = notebook.get_mut("cells") else {
        unreachable!("a checked notebook has cells")
    };
    let at = position(cells, edit.cell_id, edit.operation)?;
    let mut change = CellChange {
        operation: edit.operation,
        id: edit.cell_id.to_owned(),
        old_source: String::new(),
        new_source: edit.new_source.to_owned(),
        old_cell_type: None,
    };
    if edit.operation != Operation::Insert {
        change.old_cell_type = cells[at]["cell_type"].as_str().map(str::to_owned);
    }
    let new_source = Value::from(edit.new_source);
    match edit.operation {
        Operation::Delete => {
            change.old_source = cells[at].as_object().and_then(source).unwrap_or_default();
            cells.remove(at);
        }
        Operation::Insert => {
            let markdown = edit.cell_type == Some("markdown");
            let kind = if markdown { "markdown" } else { "code" };
            change.id = if with_ids { new_id } else { "" }.to_owned();
            let mut cell = Map::new();
            cell.insert("cell_type".to_owned(), Value::from(kind));
            if with_ids {
                cell.insert("id".to_owned(), Value::from(new_id));
            }
            cell.insert("source".to_owned(), new_source);
            cell.insert("metadata".to_owned(), Value::Object(Map::new()));
            if !markdown {
                cell.insert("execution_count".to_owned(), Value::Null);
                cell.insert("outputs".to_owned(), Value::Array(Vec::new()));
            }
            cells.insert(at, Value::Object(cell));
        }
        Operation::Replace => {
            let Some(cell) = cells[at].as_object_mut() else {
                unreachable!("a checked cell is an object")
            };
            let attached = cell
                .get("attachments")
                .and_then(Value::as_object)
                .is_some_and(|attachments| !attachments.is_empty());
            let was_code = cell.get("cell_type").and_then(Value::as_str) == Some("code");
            if edit.cell_type == Some("code") && !was_code && attached {
                return Err(ATTACHMENTS.to_owned());
            }
            change.old_source = source(cell).unwrap_or_default();
            cell.insert("source".to_owned(), new_source);
            if let Some(kind) = edit.cell_type {
                cell.insert("cell_type".to_owned(), Value::from(kind));
            }
            match cell.get("cell_type").and_then(Value::as_str) {
                Some("code") => {
                    cell.insert("execution_count".to_owned(), Value::Null);
                    cell.insert("outputs".to_owned(), Value::Array(Vec::new()));
                    if !attached {
                        cell.shift_remove("attachments");
                    }
                }
                Some("markdown" | "raw") => {
                    cell.shift_remove("execution_count");
                    cell.shift_remove("outputs");
                }
                _ => {}
            }
        }
    }
    let mut written = String::new();
    if text.bom {
        written.push('\u{feff}');
    }
    stringify(&notebook, true, 0, &mut written);
    if text.content.ends_with('\n') {
        written.push('\n');
    }
    if text.crlf {
        written = written.replace('\n', "\r\n");
    }
    Ok((written.into_bytes(), change))
}

/// Whether the attachments error is `text`: the one input check that the comparator makes after
/// its permission check, and reports without the input checks' wrapper.
pub fn after_permission(text: &str) -> bool {
    text == ATTACHMENTS
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NB: &[u8] = br##"{"cells":[{"cell_type":"code","id":"c1","metadata":{"z":2,"a":1},"source":["one"]},{"cell_type":"markdown","id":"c2","metadata":{},"source":["# Two"]}],"metadata":{"z":1,"a":0},"nbformat":4,"nbformat_minor":5}"##;

    fn replace<'a>(cell_id: &'a str, new_source: &'a str) -> Edit<'a> {
        Edit {
            operation: Operation::Replace,
            cell_id,
            cell_type: None,
            new_source,
        }
    }

    fn invalid(text: &str) -> Result<String, Unreadable> {
        Err(Unreadable::Invalid(text.to_owned()))
    }

    #[test]
    fn a_result_names_the_cell_it_inserted() {
        let change = |operation, id: &str| CellChange {
            operation,
            id: id.into(),
            old_source: String::new(),
            new_source: "x = 1 with y".into(),
            old_cell_type: None,
        };
        let named = |change: CellChange| CellChange::inserted(&change.result()).map(str::to_owned);
        assert_eq!(
            named(change(Operation::Insert, "a1b2")),
            Some("a1b2".into())
        );
        assert_eq!(named(change(Operation::Insert, "")), None);
        assert_eq!(named(change(Operation::Replace, "a1b2")), None);
        assert_eq!(named(change(Operation::Delete, "a1b2")), None);
    }

    /// fixtures/authorization/notebook-edit-print.json, readResult and invalidNotebook. The
    /// detail after the fixed text was the comparator's reader's 'JSON Parse error: Expected
    /// '}''; it is serde_json's since the decision ticket 37 records on 2026-12-14.
    #[test]
    fn notebook_read_formats_cell_sources_and_rejects_broken_json() {
        assert_eq!(read(NB).unwrap(),
            "<cell id=\"c1\">one</cell id=\"c1\">\n<cell id=\"c2\"><cell_type>markdown</cell_type># Two</cell id=\"c2\">");
        assert_eq!(
            read(b"{ not json\n"),
            invalid(
                "Notebook file is not valid JSON (it may be truncated, corrupted, or still being \
                 written): key must be a string at line 1 column 3"
            )
        );
    }

    /// fixtures/authorization/notebook-edit-more-print.json, read-valid: cells without an ID,
    /// every kind of output, the language tag, a cell with no type and an ID that is a number.
    #[test]
    fn notebook_read_names_cells_by_position_and_shows_outputs() {
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        let notebook = json!({"cells": [
            {"cell_type": "code", "execution_count": 3, "outputs": [
                {"name": "stdout", "output_type": "stream", "text": ["one\n", "two\n"]},
                {"data": {"text/plain": ["42"]}, "output_type": "execute_result"},
                {"ename": "E", "evalue": "bad", "output_type": "error", "traceback": ["t1", "t2"]},
            ], "source": ["a\n", "b"]},
            {"cell_type": "markdown", "outputs": [{"output_type": "stream", "text": "hidden"}],
             "source": "# Two"},
            {"cell_type": "code", "id": 7, "outputs": [
                {"data": {"image/png": png, "text/plain": "<Figure>"}, "output_type": "display_data"},
                {"data": {}, "output_type": "update_display_data"},
                {"output_type": "stream", "text": "after\n"},
            ], "source": []},
            {"source": "x"},
        ], "metadata": {"language_info": {"name": "r"}}});
        assert_eq!(
            read(notebook.to_string().as_bytes()).unwrap(),
            "<cell id=\"cell-0\"><language>r</language>a\nb</cell id=\"cell-0\">\n\none\ntwo\n\n\n42\n\nE: bad\nt1\nt2\n\
             <cell id=\"cell-1\"><cell_type>markdown</cell_type># Two</cell id=\"cell-1\">\n\
             <cell id=\"7\"><language>r</language></cell id=\"7\">\n\n<Figure>\n\nafter\n\n\n\
             Outputs of an unknown type are not shown.\n\
             <cell id=\"cell-3\"><cell_type>undefined</cell_type>x</cell id=\"cell-3\">"
        );
        assert_eq!(read(br#"{"cells": []}"#).unwrap(), "");
    }

    /// fixtures/authorization/notebook-edit-more-print.json, read-valid (bigout.ipynb and
    /// edgeout.ipynb): 10000 characters of outputs are shown, one more is not; a picture's data
    /// counts.
    #[test]
    fn notebook_read_leaves_out_outputs_over_the_limit() {
        let cell = |outputs: Value| {
            let notebook = json!({"cells": [
                {"cell_type": "markdown", "source": "m"},
                {"cell_type": "code", "id": "c", "outputs": outputs, "source": "s"},
            ]});
            read(notebook.to_string().as_bytes()).unwrap()
        };
        let stream = |text: String| json!({"output_type": "stream", "text": [text]});
        let head = "<cell id=\"cell-0\"><cell_type>markdown</cell_type>m</cell id=\"cell-0\">\n\
                    <cell id=\"c\">s</cell id=\"c\">\n\n";
        assert_eq!(
            cell(json!([stream("x".repeat(10_000))])),
            format!("{head}{}", "x".repeat(10_000))
        );
        let large = format!(
            "{head}Outputs are too large to include. Use Bash with: cat <notebook_path> | jq \
             '.cells[1].outputs'"
        );
        let halves = json!([stream("x".repeat(5_000)), stream("y".repeat(5_001))]);
        assert_eq!(cell(halves), large);
        let picture = format!("iVBORw0KGgo{}", "A".repeat(9_989));
        let data = json!([{"data": {"image/png": picture, "text/plain": "p"}, "output_type": "display_data"}]);
        assert_eq!(cell(data), large);
        let broken = format!("iVBORw0KGgo{}*", "A".repeat(9_989));
        let data = json!([{"data": {"image/png": broken, "text/plain": "p"}, "output_type": "display_data"}]);
        assert_eq!(cell(data), format!("{head}p"));
    }

    /// fixtures/authorization/notebook-edit-more-print.json, read-broken and read-large.
    #[test]
    fn notebook_read_rejects_what_is_not_a_notebook_and_cells_over_the_limit() {
        for broken in ["", "  \n", "{\"cells\": [],}"] {
            let Err(Unreadable::Invalid(text)) = read(broken.as_bytes()) else {
                panic!("{broken}")
            };
            assert!(
                text.starts_with(NOT_JSON) && text.len() > NOT_JSON.len(),
                "{text}"
            );
        }
        for shape in [
            "[]",
            "{}",
            "null",
            r#"{"cells": 3}"#,
            r#"{"cells": [null]}"#,
            r#"{"cells": [[]]}"#,
            r#"{"cells": [{"cell_type": "code", "source": 3}]}"#,
            r#"{"cells": [{"cell_type": "code", "source": ["a", 3]}]}"#,
        ] {
            assert_eq!(read(shape.as_bytes()), invalid(NOT_A_NOTEBOOK), "{shape}");
        }
        // The cells are measured as the compact JSON '[{"cellType":"code","source":"…",
        // "cell_id":"c","language":"python"}]', 67 bytes around the source.
        let sized = |length: usize| {
            let cell = json!({"cell_type": "code", "id": "c", "source": "s".repeat(length)});
            read(json!({"cells": [cell]}).to_string().as_bytes())
        };
        assert!(sized(READ_LIMIT - 67).is_ok());
        assert_eq!(
            sized(READ_LIMIT - 66),
            Err(Unreadable::TooLarge(READ_LIMIT + 1))
        );
        // A byte order mark and CR LF are read through.
        let marked = [b"\xef\xbb\xbf".as_slice(), NB].concat();
        assert_eq!(read(&marked), read(NB));
    }

    /// fixtures/authorization/notebook-edit-print.json, expected.replace and fileFormat.
    #[test]
    fn notebook_replace_keeps_other_cells_metadata_and_key_order() {
        let (bytes, cell) = edit(NB, &replace("c1", "new"), "").unwrap();
        assert_eq!(cell.old_source, "one");
        assert_eq!(cell.result(), "Updated cell c1 with new");
        assert_eq!(
            read(&bytes).unwrap(),
            read(NB).unwrap().replace("one", "new")
        );
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.starts_with("{\n \"cells\": [\n  {\n   \"cell_type\": \"code\","));
        // The file had no final line break, so none is written
        // (notebook-edit-more-print.json, written-form, f03.ipynb).
        assert!(text.ends_with("\n \"nbformat_minor\": 5\n}"));
        let original = std::str::from_utf8(NB).unwrap();
        let parsed: Value = serde_json::from_str(&text).unwrap();
        // A code cell gets execution_count null and outputs [] after its last key
        // (notebook-edit-more-print.json, expected.replace).
        assert_eq!(
            parsed.to_string(),
            original.replace(
                "[\"one\"]",
                "\"new\",\"execution_count\":null,\"outputs\":[]"
            )
        );
    }

    /// fixtures/authorization/notebook-edit-more-print.json, edit-types-and-inserts (e01 to
    /// e05, e24) and attachments-and-removed-file.
    #[test]
    fn notebook_replace_sets_the_cell_type_and_what_a_cell_of_that_type_holds() {
        let cells = json!({"cells": [
            {"cell_type": "code", "execution_count": 3, "id": "c1", "metadata": {},
             "outputs": [{"output_type": "stream", "text": "o"}], "source": ["one"]},
            {"attachments": {"a.png": {}}, "cell_type": "markdown", "id": "c2", "source": "two"},
            {"attachments": {}, "cell_type": "raw", "id": "c3", "source": "three"},
        ]});
        let bytes = cells.to_string().into_bytes();
        let typed = |cell_id, cell_type| {
            let typed = Edit {
                cell_type,
                ..replace(cell_id, "new")
            };
            edit(&bytes, &typed, "").map(|(bytes, _)| {
                let notebook: Value = serde_json::from_slice(&bytes).unwrap();
                let at = cell_id.trim_start_matches('c').parse::<usize>().unwrap() - 1;
                notebook["cells"][at].to_string()
            })
        };
        let code = r#"{"cell_type":"code","execution_count":null,"id":"c1","metadata":{},"outputs":[],"source":"new"}"#;
        assert_eq!(typed("c1", None).unwrap(), code);
        assert_eq!(typed("c1", Some("code")).unwrap(), code);
        assert_eq!(
            typed("c1", Some("markdown")).unwrap(),
            r#"{"cell_type":"markdown","id":"c1","metadata":{},"source":"new"}"#
        );
        assert_eq!(
            typed("c2", None).unwrap(),
            r#"{"attachments":{"a.png":{}},"cell_type":"markdown","id":"c2","source":"new"}"#
        );
        assert_eq!(typed("c2", Some("code")).unwrap_err(), ATTACHMENTS);
        assert!(after_permission(ATTACHMENTS));
        assert_eq!(
            typed("c3", Some("code")).unwrap(),
            r#"{"cell_type":"code","id":"c3","source":"new","execution_count":null,"outputs":[]}"#
        );
        assert_eq!(
            typed("c3", None).unwrap(),
            r#"{"attachments":{},"cell_type":"raw","id":"c3","source":"new"}"#
        );
    }

    /// fixtures/authorization/notebook-edit-print.json, expected.insert, delete and rule.
    #[test]
    fn notebook_insert_after_the_named_cell_then_delete_by_id() {
        let insert = Edit {
            operation: Operation::Insert,
            cell_type: Some("code"),
            ..replace("c1", "new")
        };
        let (bytes, cell) = edit(NB, &insert, "abcdef12").unwrap();
        assert_eq!(cell.result(), "Inserted cell abcdef12 with new");
        let inserted: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            inserted["cells"][1].to_string(),
            r#"{"cell_type":"code","id":"abcdef12","source":"new","metadata":{},"execution_count":null,"outputs":[]}"#
        );
        assert_eq!(inserted["cells"][2]["id"], "c2");
        let delete = Edit {
            operation: Operation::Delete,
            ..replace("c2", "")
        };
        let (bytes, cell) = edit(&bytes, &delete, "").unwrap();
        assert_eq!(cell.result(), "Deleted cell c2");
        assert_eq!(cell.old_source, "# Two");
        let deleted: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            deleted["cells"],
            json!([inserted["cells"][0], inserted["cells"][1]])
        );
        assert_eq!(
            edit(&bytes, &delete, "").unwrap_err(),
            "Cell with ID \"c2\" not found in notebook."
        );
    }

    /// fixtures/authorization/notebook-edit-more-print.json, edit-types-and-inserts (e06, e08,
    /// e09), edit-positions and edit-more-inputs (e19, e23): a markdown cell, an insert with no
    /// cell named, a notebook of a format before 4.5, cells named by position.
    #[test]
    fn notebook_insert_at_the_start_without_ids_and_cells_by_position() {
        let old = std::str::from_utf8(NB)
            .unwrap()
            .replace("\"id\":\"c1\",", "")
            .replace("\"id\":\"c2\",", "")
            .replace("\"nbformat_minor\":5", "\"nbformat_minor\":4");
        let cells = |bytes: &[u8]| -> Vec<String> {
            let notebook: Value = serde_json::from_slice(bytes).unwrap();
            let cells = notebook["cells"].as_array().unwrap();
            cells
                .iter()
                .map(|cell| cell["source"].to_string())
                .collect()
        };
        let insert = |cell_id, cell_type| Edit {
            operation: Operation::Insert,
            cell_type: Some(cell_type),
            ..replace(cell_id, "new")
        };
        let (bytes, cell) = edit(NB, &insert("", "markdown"), "abcdef12").unwrap();
        assert_eq!(cell.result(), "Inserted cell abcdef12 with new");
        let notebook: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            notebook["cells"][0].to_string(),
            r#"{"cell_type":"markdown","id":"abcdef12","source":"new","metadata":{}}"#
        );
        let (bytes, cell) = edit(old.as_bytes(), &insert("cell-0", "code"), "abcdef12").unwrap();
        assert_eq!(
            (cell.id.as_str(), cell.result().as_str()),
            ("", "Inserted a new cell with new")
        );
        assert_eq!(cells(&bytes), ["[\"one\"]", "\"new\"", "[\"# Two\"]"]);
        let notebook: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            notebook["cells"][1].to_string(),
            r#"{"cell_type":"code","source":"new","metadata":{},"execution_count":null,"outputs":[]}"#
        );
        // 'cell-{n}' names a position where no cell has that ID, in a notebook with IDs too.
        for notebook in [NB, old.as_bytes()] {
            let (bytes, cell) = edit(notebook, &replace("cell-1", "new"), "").unwrap();
            assert_eq!(cell.result(), "Updated cell cell-1 with new");
            assert_eq!(cells(&bytes), ["[\"one\"]", "\"new\""]);
        }
        let failed = |edit_: Edit| edit(old.as_bytes(), &edit_, "").unwrap_err();
        assert_eq!(
            failed(replace("1", "x")),
            "Cell with ID \"1\" not found in notebook."
        );
        assert_eq!(
            failed(replace("cell-x", "x")),
            "Cell with ID \"cell-x\" not found in notebook."
        );
        let missing = "Cell with index 9 does not exist in notebook.";
        assert_eq!(failed(replace("cell-9", "x")), missing);
        assert_eq!(failed(insert("cell-9", "code")), missing);
        assert_eq!(
            failed(replace("", "x")),
            "Cell ID must be specified when not inserting a new cell."
        );
        for (broken, text) in [
            ("{ not json", "Notebook is not valid JSON."),
            ("null", "Notebook is not valid JSON."),
            ("{}", NOT_A_NOTEBOOK),
        ] {
            assert_eq!(
                edit(broken.as_bytes(), &replace("c1", "x"), "").unwrap_err(),
                text
            );
        }
    }

    /// fixtures/authorization/notebook-edit-more-print.json, written-form: the indentation, the
    /// final line break, CR LF, the byte order mark, characters outside ASCII, numbers and the
    /// order of keys.
    #[test]
    fn notebook_edit_writes_as_the_comparator_does() {
        let cell = r#"{"cell_type": "markdown", "id": "c1", "source": ["old"]}"#;
        let written = |notebook: &str| {
            let (bytes, _) = edit(notebook.as_bytes(), &replace("c1", "é"), "").unwrap();
            String::from_utf8(bytes).unwrap()
        };
        let plain =
            "{\n \"cells\": [\n  {\n   \"cell_type\": \"markdown\",\n   \"id\": \"c1\",\n   \
                     \"source\": \"é\"\n  }\n ]\n}";
        assert_eq!(written(&format!("{{\"cells\":[{cell}]}}")), plain);
        assert_eq!(
            written(&format!("{{\n\t\"cells\": [{cell}]}}\n\n\n")),
            format!("{plain}\n")
        );
        assert_eq!(
            written(&format!("\u{feff}{{\r\n\"cells\": [{cell}]\r\n}}\r\n")),
            format!("\u{feff}{}\r\n", plain.replace('\n', "\r\n"))
        );
        // Two of three line breaks are CR LF: every line break is written as CR LF.
        assert_eq!(
            written(&format!("{{\r\n\"cells\": [{cell}]\r\n}}\n")),
            format!("{}\r\n", plain.replace('\n', "\r\n"))
        );
        let metadata = r#"{"b": "ü \u007f   \u0001 \" \\ </", "10": 1.50, "a": [], "2": {}, "n": [2.0, 1e21, 1e-7, -0.0, 12345678901234567890, 0.000001, -1.5e-10, 1e20]}"#;
        assert_eq!(
            written(&format!("{{\"cells\":[{cell}],\"metadata\":{metadata}}}")),
            format!(
                "{plain},\n \"metadata\": {{\n  \"2\": {{}},\n  \"10\": 1.5,\n  \"b\": \"ü \u{7f} \u{2028} \
                 \\u0001 \\\" \\\\ </\",\n  \"a\": [],\n  \"n\": [\n   2,\n   1e+21,\n   1e-7,\n   0,\n   \
                 12345678901234567000,\n   0.000001,\n   -1.5e-10,\n   100000000000000000000\n  ]\n }}\n}}"
            )
            .replacen("\n ]\n},", "\n ],", 1)
        );
    }
}
