//! The command line of docs-check, run on small document trees.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static N: AtomicUsize = AtomicUsize::new(0);

const F01: &str = "docs/specs/2026-12-17-f01-alpha";
const F02: &str = "docs/specs/2026-12-17-f02-beta";
const ROOT: &str = "docs/specs/2026-12-17-product-parity";

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn run(root: &Path, cmd: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_docs-check"))
        .args([cmd, "--root"])
        .arg(root)
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

fn ticket(id: &str, status: &str, covers: &str) -> String {
    format!("---\nid: {id}\nstatus: {status}\ncovers: [{covers}]\n---\n\n# t\n")
}

/// A tree that passes: two families with every scope and state, a deviation,
/// a missing-evidence proof and one open ticket besides the epics.
fn tree() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("t{}", N.fetch_add(1, Ordering::SeqCst)));
    let _ = fs::remove_dir_all(&root);
    put(&root, "docs/adr/0007-seven.md", "# 0007\n");
    put(
        &root,
        "tests/a.rs",
        "#[test]\nfn works() {}\n#[test]\nfn also_works() {}\n",
    );
    put(&root, "fixtures/x.json", "{}\n");
    put(&root, &format!("{ROOT}/spec.md"), "# root\n");
    put(
        &root,
        &format!("{F01}/spec.md"),
        "# f01\n\n## Requirements\n\n| Id | Capability | Reference evidence | Scope |\n|---|---|---|---|\n\
| **R1** | a | c.js: \"q\" | in |\n\
| **R2** | b | c.js: \"q\" | in; Deviates: ADR 0007 |\n\
| **R3** | c | c.js: \"q\" | own: ADR 0007 |\n\
| **R4** | d | c.js: \"q\" | deferred: server and web-app phase |\n\
| **R5** | e | c.js: \"q\" | Withdrawn (2026-12-17: not-copied: identity, ADR 0007) |\n\
| **R6** | f | c.js: \"q\" | Withdrawn (2026-12-17: superseded) |\n\
| **R7** | g | c.js: \"q\" | in |\n\n## Design\n\n| **R9** | not a row | x | in |\n",
    );
    put(
        &root,
        &format!("{F01}/ledger.md"),
        "# Ledger\n\n| Requirement | State | Proof or gap | Ticket |\n|---|---|---|---|\n\
| R1 | delivered | `tests/a.rs::works`; `fixtures/x.json` | — |\n\
| R2 | delivered | `evidence abc123` (evidence missing) | — |\n\
| R3 | measured | `fixtures/x.json`, gap: not built | f01-alpha/01 |\n\
| R7 | partial | `tests/a.rs::also_works`, gap: half | f01-alpha/01 |\n",
    );
    put(
        &root,
        &format!("{F01}/research/surface.md"),
        "# Surface\n\n| Item | Kind | Reference evidence | Requirement |\n|---|---|---|---|\n\
| `--a` | option | c.js: \"q\" | R1 |\n| `--e` | option | c.js: \"q\" | R5 |\n\n## Completeness\n\nSearched: all.\n",
    );
    put(
        &root,
        &format!("{F01}/tickets/00-epic.md"),
        &ticket("f01-alpha/00", "in-progress", "R1"),
    );
    put(
        &root,
        &format!("{F01}/tickets/01-work.md"),
        &ticket("f01-alpha/01", "ready-for-agent", "R3, R7"),
    );
    put(
        &root,
        &format!("{F01}/tickets/02-done.md"),
        &ticket("f01-alpha/02", "done", "R1, R2"),
    );
    put(
        &root,
        &format!("{F02}/spec.md"),
        "# f02\n\n## Requirements\n\n| Id | Capability | Reference evidence | Scope |\n|---|---|---|---|\n\
| **R1** | a | c.js: \"q\" | in |\n| **R2** | b | c.js: \"q\" | deferred: server and web-app phase |\n",
    );
    put(
        &root,
        &format!("{F02}/ledger.md"),
        "# Ledger\n\n| Requirement | State | Proof or gap | Ticket |\n|---|---|---|---|\n| R1 | unmeasured | gap: nothing | f02-beta/01 |\n",
    );
    put(
        &root,
        &format!("{F02}/tickets/00-epic.md"),
        &ticket("f02-beta/00", "done", "R1"),
    );
    put(
        &root,
        &format!("{F02}/tickets/01-work.md"),
        &ticket("f02-beta/01", "cancelled", "R1"),
    );
    assert!(run(&root, "index").status.success());
    root
}

fn edit(root: &Path, rel: &str, from: &str, to: &str) {
    let p = root.join(rel);
    let s = fs::read_to_string(&p).unwrap();
    assert!(s.contains(from), "{from} not in {rel}");
    fs::write(p, s.replace(from, to)).unwrap();
}

fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut v = Vec::new();
    for e in fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            v.extend(snapshot(&p));
        } else {
            v.push((p.clone(), fs::read(&p).unwrap()));
        }
    }
    v.sort();
    v
}

/// Every failure line is `<path>:<line>: <check>: <message>`.
fn lines(o: &Output) -> Vec<String> {
    let l: Vec<String> = out(o).lines().map(String::from).collect();
    for x in &l {
        let mut p = x.splitn(4, ':');
        p.next().unwrap();
        assert!(p.next().unwrap().parse::<usize>().is_ok(), "{x}");
    }
    l
}

#[test]
fn ac7_a_passing_tree_exits_zero_and_changes_nothing() {
    let root = tree();
    let before = snapshot(&root);
    let o = run(&root, "check");
    assert!(o.status.success(), "{}", out(&o));
    assert_eq!(out(&o), "");
    assert_eq!(before, snapshot(&root));
}

#[test]
fn ac1_an_in_requirement_without_a_ledger_row_fails_at_its_line() {
    let root = tree();
    edit(
        &root,
        &format!("{F01}/ledger.md"),
        "| R1 | delivered | `tests/a.rs::works`; `fixtures/x.json` | — |\n",
        "",
    );
    let o = run(&root, "check");
    assert_eq!(o.status.code(), Some(1));
    let l = lines(&o);
    assert!(
        l.iter()
            .any(|x| x.starts_with(&format!("{F01}/spec.md:7: "))),
        "{l:?}"
    );
}

#[test]
fn ac2_a_partial_row_needs_an_existing_ticket_that_covers_it() {
    let root = tree();
    edit(
        &root,
        &format!("{F01}/ledger.md"),
        "half | f01-alpha/01",
        "half | f01-alpha/09",
    );
    let l = lines(&run(&root, "check"));
    assert!(
        l.iter()
            .any(|x| x.starts_with(&format!("{F01}/ledger.md:")) && x.contains("does not exist")),
        "{l:?}"
    );

    let root = tree();
    edit(&root, &format!("{F01}/tickets/01-work.md"), "R3, R7", "R3");
    let l = lines(&run(&root, "check"));
    assert!(
        l.iter()
            .any(|x| x.contains("R7") && x.contains("does not cover")),
        "{l:?}"
    );
}

#[test]
fn ac3_a_delivered_proof_must_exist_and_evidence_is_not_looked_up() {
    let root = tree();
    edit(
        &root,
        &format!("{F01}/ledger.md"),
        "tests/a.rs::works",
        "tests/a.rs::gone",
    );
    let l = lines(&run(&root, "check"));
    assert!(
        l.iter()
            .any(|x| x.contains("`gone`") && x.contains("is not in")),
        "{l:?}"
    );

    let root = tree();
    edit(
        &root,
        &format!("{F01}/ledger.md"),
        "`fixtures/x.json` | —",
        "`fixtures/none.json` | —",
    );
    let l = lines(&run(&root, "check"));
    assert!(
        l.iter()
            .any(|x| x.contains("fixtures/none.json") && x.contains("does not exist")),
        "{l:?}"
    );

    // The tree's R2 proof is `evidence abc123`: it passes without a lookup.
    assert!(run(&tree(), "check").status.success());
}

#[test]
fn ac4_a_surface_item_needs_its_requirement_and_a_withdrawn_one_passes() {
    let root = tree();
    edit(
        &root,
        &format!("{F01}/research/surface.md"),
        "| R1 |",
        "| R42 |",
    );
    let l = lines(&run(&root, "check"));
    assert!(
        l.iter()
            .any(|x| x.starts_with(&format!("{F01}/research/surface.md:5: 3: "))),
        "{l:?}"
    );
    // R5 is withdrawn and passes: only the R42 row failed.
    assert_eq!(l.len(), 1, "{l:?}");
}

#[test]
fn ac5_the_index_counts_scopes_states_tickets_deviations_and_missing_evidence() {
    let root = tree();
    edit(
        &root,
        &format!("{F01}/ledger.md"),
        "(evidence missing)",
        "(evidence missing)",
    );
    let text = fs::read_to_string(root.join(ROOT).join("index.md")).unwrap();
    let rows: Vec<&str> = text.lines().filter(|l| l.starts_with("| f0")).collect();
    // family, requirements, in, own, deferred, not-copied, withdrawn, 4 states, open tickets
    assert!(
        rows.contains(&"| f01-alpha | 7 | 3 | 1 | 1 | 1 | 1 | 2 | 1 | 1 | 0 | 2 |"),
        "{text}"
    );
    assert!(
        rows.contains(&"| f02-beta | 2 | 1 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 |"),
        "{text}"
    );
    assert!(text.contains("| f01-alpha | R2 | ADR 0007 |"), "{text}");
    assert!(
        text.contains("| f01-alpha | R2 | `evidence abc123` |"),
        "{text}"
    );
}

#[test]
fn ac5_an_empty_table_is_followed_by_none() {
    let root = tree();
    fs::remove_dir_all(root.join(F01)).unwrap();
    assert!(run(&root, "index").status.success());
    let text = fs::read_to_string(root.join(ROOT).join("index.md")).unwrap();
    assert_eq!(text.matches("None.").count(), 2, "{text}");
}

#[test]
fn ac6_a_stale_index_fails_and_names_index_md() {
    let root = tree();
    edit(
        &root,
        &format!("{ROOT}/index.md"),
        "Do not edit it by hand.",
        "Edited.",
    );
    let o = run(&root, "check");
    assert_eq!(o.status.code(), Some(1));
    let l = lines(&o);
    assert_eq!(l.len(), 1, "{l:?}");
    assert!(l[0].starts_with(&format!("{ROOT}/index.md:")), "{l:?}");
}

#[test]
fn a_cited_adr_that_does_not_exist_fails() {
    let root = tree();
    fs::remove_file(root.join("docs/adr/0007-seven.md")).unwrap();
    let l = lines(&run(&root, "check"));
    assert!(l.iter().any(|x| x.contains("ADR 0007")), "{l:?}");
}

#[test]
fn a_bad_command_line_exits_two() {
    let o = Command::new(env!("CARGO_BIN_EXE_docs-check"))
        .arg("nope")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}
