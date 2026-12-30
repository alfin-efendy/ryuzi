//! Readers for the Markdown files of a family folder.

/// Lines of a text outside code fences, with 1-based line numbers.
pub fn lines(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut fenced = false;
    for (i, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced {
            out.push((i + 1, line));
        }
    }
    out
}

/// The cells of a table row, trimmed, or `None` when the line is not a row.
pub fn cells(line: &str) -> Option<Vec<String>> {
    let t = line.trim();
    if !t.starts_with('|') {
        return None;
    }
    let inner = t.strip_prefix('|')?;
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    Some(inner.split('|').map(|c| c.trim().to_string()).collect())
}

pub fn is_separator(cells: &[String]) -> bool {
    cells
        .iter()
        .all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':' | ' ')))
}

/// `R<digits>` with nothing around it.
pub fn is_req_id(s: &str) -> bool {
    s.len() > 1 && s.starts_with('R') && s[1..].chars().all(|c| c.is_ascii_digit())
}

#[derive(Debug, Clone, PartialEq)]
pub enum Scope {
    In,
    Own,
    Deferred,
    NotCopied,
    Withdrawn,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct Req {
    pub id: String,
    pub line: usize,
    pub scope: Scope,
    /// Each `ADR NNNN` of an `in; Deviates: ADR NNNN, ADR MMMM` row, once and
    /// in the row's order.
    pub deviates: Vec<String>,
    pub scope_text: String,
}

fn classify(scope: &str) -> (Scope, Vec<String>) {
    if scope.starts_with("Withdrawn (") {
        return if scope.contains("not-copied:") {
            (Scope::NotCopied, Vec::new())
        } else {
            (Scope::Withdrawn, Vec::new())
        };
    }
    if scope == "in" || scope.starts_with("in;") {
        let mut dev: Vec<String> = Vec::new();
        if let Some(p) = scope.find("Deviates:") {
            for n in adr_numbers(&scope[p..]) {
                let adr = format!("ADR {n}");
                if !dev.contains(&adr) {
                    dev.push(adr);
                }
            }
        }
        return (Scope::In, dev);
    }
    if scope == "own" || scope.starts_with("own:") {
        return (Scope::Own, Vec::new());
    }
    if scope.starts_with("deferred") {
        return (Scope::Deferred, Vec::new());
    }
    (Scope::Unknown, Vec::new())
}

/// The rows `| **R<n>** | ... | <scope> |` under `## Requirements`.
pub fn requirements(text: &str) -> Vec<Req> {
    let mut out = Vec::new();
    let mut inside = false;
    for (n, line) in lines(text) {
        if line.starts_with("## ") {
            inside = line.trim() == "## Requirements";
            continue;
        }
        if !inside {
            continue;
        }
        let Some(c) = cells(line) else { continue };
        if c.len() < 4 {
            continue;
        }
        let id = c[0].trim_matches('*').to_string();
        if !is_req_id(&id) {
            continue;
        }
        let scope_text = c[3].clone();
        let (scope, deviates) = classify(&scope_text);
        out.push(Req {
            id,
            line: n,
            scope,
            deviates,
            scope_text,
        });
    }
    out
}

#[derive(Debug, Clone)]
pub struct LedgerRow {
    pub id: String,
    pub line: usize,
    pub state: String,
    pub proof_cell: String,
    pub ticket: String,
}

pub fn ledger_rows(text: &str) -> Vec<LedgerRow> {
    let mut out = Vec::new();
    for (n, line) in lines(text) {
        let Some(c) = cells(line) else { continue };
        if c.len() < 4 || !is_req_id(&c[0]) {
            continue;
        }
        out.push(LedgerRow {
            id: c[0].clone(),
            line: n,
            state: c[1].clone(),
            proof_cell: c[2].clone(),
            ticket: c[3].clone(),
        });
    }
    out
}

#[derive(Debug, Clone)]
pub struct SurfaceRow {
    pub item: String,
    pub line: usize,
    pub requirement: String,
}

pub fn surface_rows(text: &str) -> Vec<SurfaceRow> {
    let mut out = Vec::new();
    for (n, line) in lines(text) {
        let Some(c) = cells(line) else { continue };
        if c.len() < 4 || is_separator(&c) || c[0] == "Item" {
            continue;
        }
        out.push(SurfaceRow {
            item: c[0].clone(),
            line: n,
            requirement: c[3].clone(),
        });
    }
    out
}

/// A proof of a ledger cell: the text of one backtick span, and whether
/// the evidence marker follows it.
#[derive(Debug, Clone)]
pub struct Proof {
    pub text: String,
    pub evidence_missing: bool,
}

const MARKER: &str = "(evidence missing)";

/// The proofs of a ledger cell: the backtick spans before `gap:`.
pub fn proofs(cell: &str) -> Vec<Proof> {
    let head = cell.split("gap:").next().unwrap_or("");
    let mut out = Vec::new();
    let mut rest = head;
    while let Some(a) = rest.find('`') {
        let after = &rest[a + 1..];
        let Some(b) = after.find('`') else { break };
        let span = &after[..b];
        let tail = &after[b + 1..];
        let missing = tail.trim_start().starts_with(MARKER);
        for part in span.split("; ") {
            let part = part.trim();
            if !part.is_empty() {
                out.push(Proof {
                    text: part.to_string(),
                    evidence_missing: missing,
                });
            }
        }
        rest = tail;
    }
    out
}

/// Every `ADR NNNN` of a text, as the four digits.
pub fn adr_numbers(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(p) = rest.find("ADR ") {
        let after = &rest[p + 4..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.len() == 4 {
            out.push(digits);
        }
        rest = after;
    }
    out
}

pub struct Ticket {
    pub status: String,
    pub covers: Vec<String>,
}

/// Status and covered requirement ids from a ticket's front matter.
pub fn ticket(text: &str) -> Ticket {
    let mut status = String::new();
    let mut covers = Vec::new();
    let mut in_front = false;
    let mut in_covers = false;
    for (i, line) in text.lines().enumerate() {
        if line.trim() == "---" {
            if i == 0 {
                in_front = true;
                continue;
            }
            break;
        }
        if !in_front {
            break;
        }
        let key = line.split(':').next().unwrap_or("");
        let is_key = !line.starts_with(' ')
            && !line.starts_with('-')
            && line.contains(':')
            && !key.is_empty();
        if is_key {
            in_covers = key == "covers";
            if key == "status" {
                status = line[key.len() + 1..].trim().trim_matches('"').to_string();
            }
        }
        if in_covers {
            for tok in line.split(|c: char| !c.is_ascii_alphanumeric()) {
                if is_req_id(tok) {
                    covers.push(tok.to_string());
                }
            }
        }
    }
    Ticket { status, covers }
}
