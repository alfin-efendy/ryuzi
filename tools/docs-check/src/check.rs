//! Checks 2 (ledger), 3 (surface) and 7 (index); 4 to 6 run from their own modules.

use crate::parse::{self, Req, Scope};
use crate::repo::{self, Family};
use std::path::Path;

pub struct Failure {
    pub path: String,
    pub line: usize,
    pub check: u8,
    pub message: String,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}: {}: {}",
            self.path, self.line, self.check, self.message
        )
    }
}

pub fn fail(path: &str, line: usize, check: u8, message: String) -> Failure {
    Failure {
        path: path.to_string(),
        line,
        check,
        message,
    }
}

const STATES: [&str; 4] = ["delivered", "partial", "measured", "unmeasured"];

pub fn run(root: &Path) -> Vec<Failure> {
    let mut out = Vec::new();
    for fam in repo::families(root) {
        out.extend(family(root, &fam));
    }
    out.extend(index(root));
    let tree = crate::files::tree(root);
    out.extend(crate::paths::run(root, &tree));
    out.extend(crate::adr::run(root, &tree));
    out.extend(crate::oldids::run(root, &tree));
    out
}

fn family(root: &Path, fam: &Family) -> Vec<Failure> {
    let mut out = Vec::new();
    let spec_rel = format!("{}/spec.md", fam.rel);
    let ledger_rel = format!("{}/ledger.md", fam.rel);
    let surface_rel = format!("{}/research/surface.md", fam.rel);
    let Some(spec) = repo::read(&fam.dir.join("spec.md")) else {
        return vec![fail(
            &spec_rel,
            1,
            2,
            "spec.md is missing or unreadable".into(),
        )];
    };
    let reqs = parse::requirements(&spec);

    for r in &reqs {
        if r.scope == Scope::Unknown {
            out.push(fail(
                &spec_rel,
                r.line,
                2,
                format!(
                    "{} has a scope that is none of the four values: {}",
                    r.id, r.scope_text
                ),
            ));
        }
        for n in parse::adr_numbers(&r.scope_text) {
            if !repo::adr_exists(root, &n) {
                out.push(fail(
                    &spec_rel,
                    r.line,
                    2,
                    format!("{} cites ADR {n}, which does not exist", r.id),
                ));
            }
        }
    }

    // Check 2: the ledger.
    let ledger = repo::read(&fam.dir.join("ledger.md"));
    let rows = ledger
        .as_deref()
        .map(parse::ledger_rows)
        .unwrap_or_default();
    for r in reqs
        .iter()
        .filter(|r| matches!(r.scope, Scope::In | Scope::Own))
    {
        let n = rows.iter().filter(|row| row.id == r.id).count();
        if n == 0 {
            out.push(fail(
                &spec_rel,
                r.line,
                2,
                format!("{} has scope {} and no ledger row", r.id, short(r)),
            ));
        } else if n > 1 {
            out.push(fail(
                &spec_rel,
                r.line,
                2,
                format!("{} has {n} ledger rows", r.id),
            ));
        }
    }
    for row in &rows {
        out.extend(ledger_row(root, fam, &reqs, row, &ledger_rel));
    }

    // Check 3: the surface list.
    if let Some(surface) = repo::read(&fam.dir.join("research/surface.md")) {
        for s in parse::surface_rows(&surface) {
            if !parse::is_req_id(&s.requirement) || !reqs.iter().any(|r| r.id == s.requirement) {
                out.push(fail(
                    &surface_rel,
                    s.line,
                    3,
                    format!(
                        "{} names `{}`, which is no requirement of {}",
                        s.item, s.requirement, spec_rel
                    ),
                ));
            }
        }
    }
    out
}

fn short(r: &Req) -> &'static str {
    if r.scope == Scope::Own {
        "own"
    } else {
        "in"
    }
}

fn ledger_row(
    root: &Path,
    fam: &Family,
    reqs: &[Req],
    row: &parse::LedgerRow,
    rel: &str,
) -> Vec<Failure> {
    let mut out = Vec::new();
    let Some(req) = reqs.iter().find(|r| r.id == row.id) else {
        return vec![fail(
            rel,
            row.line,
            2,
            format!("{} is no requirement of the spec", row.id),
        )];
    };
    if !matches!(req.scope, Scope::In | Scope::Own) {
        out.push(fail(
            rel,
            row.line,
            2,
            format!("{} is not `in` or `own` and has no ledger row", row.id),
        ));
    }
    if !STATES.contains(&row.state.as_str()) {
        out.push(fail(
            rel,
            row.line,
            2,
            format!(
                "{} has state `{}`, which is none of the four states",
                row.id, row.state
            ),
        ));
    }
    for n in parse::adr_numbers(&row.proof_cell) {
        if !repo::adr_exists(root, &n) {
            out.push(fail(
                rel,
                row.line,
                2,
                format!("{} cites ADR {n}, which does not exist", row.id),
            ));
        }
    }
    for p in parse::proofs(&row.proof_cell) {
        if let Some(m) = bad_proof(root, &p.text) {
            out.push(fail(rel, row.line, 2, format!("{}: {m}", row.id)));
        }
    }
    if matches!(row.state.as_str(), "partial" | "measured" | "unmeasured") {
        if let Some(m) = bad_ticket(fam, &row.ticket, &row.id) {
            out.push(fail(rel, row.line, 2, format!("{}: {m}", row.id)));
        }
    }
    out
}

/// Why a proof does not hold, or `None`. `evidence <id>` is not looked up.
fn bad_proof(root: &Path, proof: &str) -> Option<String> {
    if proof.starts_with("evidence ") {
        return None;
    }
    if let Some((file, rest)) = proof.split_once("::") {
        let name = rest.rsplit("::").next().unwrap_or(rest).trim();
        let Some(text) = repo::read(&root.join(file.trim())) else {
            return Some(format!("test file `{}` does not exist", file.trim()));
        };
        let found = if file.ends_with(".rs") {
            has_fn(&text, name)
        } else {
            text.contains(name)
        };
        return if found {
            None
        } else {
            Some(format!(
                "test function `{name}` is not in `{}`",
                file.trim()
            ))
        };
    }
    if root.join(proof).exists() {
        None
    } else {
        Some(format!("fixture path `{proof}` does not exist"))
    }
}

fn has_fn(text: &str, name: &str) -> bool {
    let needle = format!("fn {name}");
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(&needle).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + needle.len()..].chars().next();
        !before.is_some_and(ident) && !after.is_some_and(ident)
    })
}

fn bad_ticket(fam: &Family, cell: &str, req: &str) -> Option<String> {
    let cell = cell.trim();
    let Some((id, nn)) = cell.rsplit_once('/') else {
        return Some(format!("ticket cell `{cell}` is not `<spec_id>/<NN>`"));
    };
    if id != fam.spec_id {
        return Some(format!(
            "ticket `{cell}` is not in this family's set `{}`",
            fam.spec_id
        ));
    }
    let Some(file) = repo::ticket_file(fam, nn) else {
        return Some(format!("ticket `{cell}` does not exist"));
    };
    let text = repo::read(&file).unwrap_or_default();
    if parse::ticket(&text).covers.iter().any(|c| c == req) {
        None
    } else {
        Some(format!("ticket `{cell}` does not cover {req}"))
    }
}

fn index(root: &Path) -> Vec<Failure> {
    let Some(folder) = repo::root_folder(root) else {
        return vec![fail(
            "docs/specs",
            1,
            7,
            "no product-parity folder holds index.md".into(),
        )];
    };
    let rel = format!("{}/index.md", folder.rel);
    let want = crate::index::render(root);
    match repo::read(&folder.dir.join("index.md")) {
        None => vec![fail(
            &rel,
            1,
            7,
            "index.md is missing; run make docs-index".into(),
        )],
        Some(have) if have != want => {
            vec![fail(
                &rel,
                1,
                7,
                "index.md differs from what make docs-index writes".into(),
            )]
        }
        Some(_) => Vec::new(),
    }
}
