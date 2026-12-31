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

/// A well-formed ADR.
fn adr(n: usize) -> String {
    format!(
        "# {n:04}. title\n\n- Status: accepted\n- Date: 2026-12-07\n- Decided by: not recorded\n\
- Kind: parity\n- Deviates from reference: no\n- Spec: none\n- Amends: none\n- Amended by: none\n\
- Superseded by: none\n\n## Context\n\nc\n\n## Decision\n\nd\n\n## Options not chosen\n\nNone recorded\n\n\
## Consequences\n\nc\n\n## Evidence\n\ne\n"
    )
}

/// The root spec with an allowlist table holding the given rows.
fn root_spec(rows: &str) -> String {
    format!(
        "# root\n\n### Allowlist\n\n| Path | Text | Reason |\n|---|---|---|\n\
| `docs/specs/2026-12-17-docs-restructure-parity-audit/` | — | the old layout |\n{rows}\n## Next\n"
    )
}

// The old ids and paths are built here so that this file holds none of them.
const OLD_P: &str = concat!("P", "12");
const OLD_C: &str = concat!("C", "07");
const PLANS: &str = concat!("docs/", "plans/");
const SCRATCH: &str = concat!(".scratch", "/");

fn ticket(id: &str, status: &str, covers: &str) -> String {
    format!("---\nid: {id}\nstatus: {status}\ncovers: [{covers}]\n---\n\n# t\n")
}

/// A tree that passes: two families with every scope and state, a deviation,
/// a missing-evidence proof and one open ticket besides the epics.
fn tree() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("t{}", N.fetch_add(1, Ordering::SeqCst)));
    let _ = fs::remove_dir_all(&root);
    for n in 1..=7 {
        put(&root, &format!("docs/adr/{n:04}-adr.md"), &adr(n));
    }
    put(&root, &format!("{ROOT}/spec.md"), &root_spec(""));
    put(
        &root,
        &format!("{AUDIT}/spec.md"),
        "# audit
",
    );
    put(
        &root,
        "tests/a.rs",
        "#[test]\nfn works() {}\n#[test]\nfn also_works() {}\n",
    );
    put(&root, "fixtures/x.json", "{}\n");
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
fn ac5_a_deviation_row_lists_every_adr_it_cites_once_in_its_order() {
    let root = tree();
    edit(
        &root,
        &format!("{F01}/spec.md"),
        "in; Deviates: ADR 0007 |",
        "in; Deviates: ADR 0007, ADR 0003, ADR 0007 |",
    );
    assert!(run(&root, "index").status.success());
    let text = fs::read_to_string(root.join(ROOT).join("index.md")).unwrap();
    assert!(
        text.contains("| f01-alpha | R2 | ADR 0007, ADR 0003 |\n"),
        "{text}"
    );
    assert_eq!(text.matches("| f01-alpha | R2 | ADR").count(), 1, "{text}");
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
    fs::remove_file(root.join("docs/adr/0007-adr.md")).unwrap();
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

const AUDIT: &str = "docs/specs/2026-12-17-docs-restructure-parity-audit";

fn has(l: &[String], path_line: &str, check: u8) -> bool {
    l.iter()
        .any(|x| x.starts_with(path_line) && x.contains(&format!(": {check}: ")))
}

#[test]
fn ac1_a_missing_repository_path_in_backticks_or_a_link_fails_on_its_line() {
    let root = tree();
    put(
        &root,
        "docs/notes.md",
        "# n\n\nSee `src/nowhere.rs` and `tests/a.rs`.\n\n[ok](../tests/a.rs) [bad](missing.md)\n",
    );
    put(&root, "src/real.rs", "");
    let o = run(&root, "check");
    assert_eq!(o.status.code(), Some(1));
    let l = lines(&o);
    assert!(has(&l, "docs/notes.md:3: ", 4), "{l:?}");
    assert!(l.iter().any(|x| x.contains("src/nowhere.rs")), "{l:?}");
    assert!(has(&l, "docs/notes.md:5: ", 4), "{l:?}");
    assert_eq!(l.len(), 2, "{l:?}");
}

#[test]
fn ac1_patterns_absolute_paths_urls_and_anchors_are_not_checked() {
    let root = tree();
    put(
        &root,
        "docs/notes.md",
        "`src/<x>.rs` `src/*.rs` `src/...` `/etc/passwd` `src/two words` \n\
[a](#top) [b](https://example.com/x) [c](/abs/path) [d](../tests/a.rs#L3) [e](<odd target>)\n\
```\n`src/in_fence.rs`\n```\nA word `plans` and `lib` stay.\n",
    );
    let o = run(&root, "check");
    assert!(o.status.success(), "{}", out(&o));
}

#[test]
fn ac1_a_proof_with_a_test_function_checks_only_its_file_part() {
    let root = tree();
    put(
        &root,
        "docs/notes.md",
        "`tests/a.rs::works` `tests/gone.rs::works`\n",
    );
    let l = lines(&run(&root, "check"));
    assert_eq!(l.len(), 1, "{l:?}");
    assert!(l[0].contains("tests/gone.rs"), "{l:?}");
}

#[test]
fn ac1_a_github_citation_in_backticks_is_not_checked_and_a_link_is() {
    let root = tree();
    put(&root, ".github/dependabot.yml", "");
    // The control: only `.github` is left out, not every folder whose name starts with a dot.
    put(&root, ".cargo/config.toml", "");
    put(
        &root,
        "docs/notes.md",
        "`.github/workflows/later.yml` `.github/workflows`\n\n[bad](../.github/missing.md)\n\
`.cargo/gone.toml`\n",
    );
    let l = lines(&run(&root, "check"));
    assert_eq!(l.len(), 2, "{l:?}");
    assert!(has(&l, "docs/notes.md:3: ", 4), "{l:?}");
    assert!(has(&l, "docs/notes.md:4: ", 4), "{l:?}");
}

#[test]
fn ac2_this_specs_folder_may_cite_old_paths_and_missing_files() {
    let root = tree();
    put(
        &root,
        &format!("{AUDIT}/research/old.md"),
        &format!("`{PLANS}README.md` and `{SCRATCH}` and {OLD_P}\n"),
    );
    let o = run(&root, "check");
    assert!(o.status.success(), "{}", out(&o));
}

#[test]
fn ac3_an_adr_without_a_required_line_or_section_fails() {
    let root = tree();
    edit(&root, "docs/adr/0003-adr.md", "- Spec: none\n", "");
    edit(
        &root,
        "docs/adr/0004-adr.md",
        "## Options not chosen",
        "## Alternatives",
    );
    let l = lines(&run(&root, "check"));
    assert!(has(&l, "docs/adr/0003-adr.md:", 5), "{l:?}");
    assert!(l.iter().any(|x| x.contains("`Spec`")), "{l:?}");
    assert!(has(&l, "docs/adr/0004-adr.md:", 5), "{l:?}");
    assert!(l.iter().any(|x| x.contains("Options not chosen")), "{l:?}");
    assert_eq!(l.len(), 2, "{l:?}");
}

#[test]
fn ac3_a_gap_in_the_adr_numbers_fails_on_the_missing_number() {
    let root = tree();
    fs::remove_file(root.join("docs/adr/0003-adr.md")).unwrap();
    let l = lines(&run(&root, "check"));
    assert!(
        l.iter().any(|x| x.contains(": 5: ") && x.contains("0003")),
        "{l:?}"
    );
}

#[test]
fn ac3_superseded_by_must_name_an_existing_adr() {
    let root = tree();
    edit(
        &root,
        "docs/adr/0002-adr.md",
        "- Superseded by: none",
        "- Superseded by: 0099",
    );
    let l = lines(&run(&root, "check"));
    assert_eq!(l.len(), 1, "{l:?}");
    assert!(l[0].starts_with("docs/adr/0002-adr.md:11: 5: "), "{l:?}");

    let root = tree();
    edit(
        &root,
        "docs/adr/0002-adr.md",
        "- Superseded by: none",
        "- Superseded by: 0005",
    );
    assert!(run(&root, "check").status.success());
}

#[test]
fn ac4_adr_0020_keeps_the_sentence_that_starts_with_the_line_is() {
    let root = tree();
    for n in 8..=20 {
        put(&root, &format!("docs/adr/{n:04}-adr.md"), &adr(n));
    }
    let l = lines(&run(&root, "check"));
    assert!(has(&l, "docs/adr/0020-adr.md:", 5), "{l:?}");
    assert_eq!(l.len(), 1, "{l:?}");

    edit(
        &root,
        "docs/adr/0020-adr.md",
        "## Decision\n\nd",
        "## Decision\n\nThe line is `x`.",
    );
    let o = run(&root, "check");
    assert!(o.status.success(), "{}", out(&o));
}

#[test]
fn ac5_old_ids_fail_in_markdown_and_rust_and_the_allowlist_permits_a_text() {
    let root = tree();
    put(
        &root,
        "docs/h.md",
        &format!("history\n\nsee {OLD_P} here\n"),
    );
    put(
        &root,
        "src/x.rs",
        &format!("// {OLD_C} note\nlet s = \"{OLD_C}\";\n"),
    );
    put(&root, "docs/words.md", "plans, plan mode and docs-plans\n");
    let l = lines(&run(&root, "check"));
    assert!(has(&l, "docs/h.md:3: ", 6), "{l:?}");
    assert!(has(&l, "src/x.rs:1: ", 6), "{l:?}");
    assert!(has(&l, "src/x.rs:2: ", 6), "{l:?}");
    assert_eq!(l.len(), 3, "{l:?}");

    let rows = format!(
        "| `docs/h.md` | `{OLD_P}` | a literal |\n| `src/x.rs` | `let s = \"{OLD_C}\"` | a literal |\n"
    );
    put(&root, &format!("{ROOT}/spec.md"), &root_spec(&rows));
    let l = lines(&run(&root, "check"));
    assert_eq!(l.len(), 1, "{l:?}");
    assert!(l[0].starts_with("src/x.rs:1: 6: "), "{l:?}");
}

#[test]
fn ac5_ids_need_word_boundaries_and_the_listed_range() {
    let root = tree();
    put(
        &root,
        "docs/ok.md",
        "P00 P61 C16 C00 XP12 P123 P1 PC07 a_C07\nspeP12x\n",
    );
    let o = run(&root, "check");
    assert!(o.status.success(), "{}", out(&o));
    let bad = format!(
        "({}) {}, X-{}-y and {}\n",
        concat!("C", "01"),
        concat!("P", "60"),
        concat!("C", "09"),
        concat!("P", "01")
    );
    put(&root, "docs/bad.md", &bad);
    let l = lines(&run(&root, "check"));
    assert_eq!(l.len(), 4, "{l:?}");
}

#[test]
fn ac5_old_paths_fail_unless_a_folder_row_covers_the_file() {
    let root = tree();
    put(&root, "docs/h.md", &format!("old: {PLANS} and {SCRATCH}\n"));
    put(&root, "notes/x.md", &format!("{SCRATCH}\n"));
    let l = lines(&run(&root, "check"));
    assert!(has(&l, "docs/h.md:1: ", 6), "{l:?}");
    assert!(has(&l, "notes/x.md:1: ", 6), "{l:?}");

    let rows = "| `notes/` | — | a folder |\n| `docs/h.md` | — | a file |\n";
    put(&root, &format!("{ROOT}/spec.md"), &root_spec(rows));
    let o = run(&root, "check");
    assert!(o.status.success(), "{}", out(&o));
}

#[test]
fn ac5_the_allowlist_table_itself_is_not_scanned() {
    let root = tree();
    let rows = format!("| `src/a.rs` | `{OLD_P}` | the {OLD_P} literal |\n");
    put(&root, &format!("{ROOT}/spec.md"), &root_spec(&rows));
    put(&root, "src/a.rs", &format!("let s = \"{OLD_P}\";\n"));
    let o = run(&root, "check");
    assert!(o.status.success(), "{}", out(&o));
}

#[test]
fn ac6_a_passing_tree_with_every_new_check_exits_zero_and_changes_nothing() {
    let root = tree();
    put(
        &root,
        "docs/notes.md",
        "[ok](../tests/a.rs) `src/real.rs`\n",
    );
    put(&root, "src/real.rs", "// plans only\n");
    let before = snapshot(&root);
    let o = run(&root, "check");
    assert!(o.status.success(), "{}", out(&o));
    assert_eq!(before, snapshot(&root));
}

// ---- compare-adrs (R12) ----

fn git(root: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

/// A git repository whose base commit holds ADR 0042 with `old`; the tree is then
/// changed to hold `new`. Returns the repository and the base commit.
fn adr_repo(old: &str, new: &str) -> (PathBuf, String) {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("g{}", N.fetch_add(1, Ordering::SeqCst)));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "-q"]);
    put(&root, "docs/adr/0042-x.md", old);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "base"]);
    let base = git(&root, &["rev-parse", "HEAD"]);
    put(&root, "docs/adr/0042-x.md", new);
    (root, base)
}

fn compare(root: &Path, base: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_docs-check"))
        .args(["compare-adrs", "--base", base, "--root"])
        .arg(root)
        .output()
        .unwrap()
}

#[test]
fn compare_lists_the_number_the_new_text_lacks() {
    let old = "# 0042. t\n\nUse `--print` with 42 retries, see [x](0009-x.md).\n";
    let (root, base) = adr_repo(old, "# 0042. t\n\nUse `--print`, see [x](0009-x.md).\n");
    let o = compare(&root, &base);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(1), "{s}");
    assert!(s.contains("docs/adr/0042-x.md"), "{s}");
    assert!(s.contains("number: 42"), "{s}");
    assert!(!s.contains("--print") && !s.contains("0009"), "{s}");
}

#[test]
fn compare_lists_replaced_ids_and_paths_apart_and_exits_zero() {
    let old =
        format!("# 0042. t\n\nDone in {OLD_P}, see [r]({SCRATCH}a/r.md) and `{PLANS}p.md`.\n");
    let (root, base) = adr_repo(
        &old,
        "# 0042. t\n\nDone in spec f01/R1, see [r](../x.md).\n",
    );
    let o = compare(&root, &base);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(0), "{s}");
    assert!(s.contains("expected replacements"), "{s}");
    assert!(
        s.contains(OLD_P) && s.contains(SCRATCH) && s.contains(PLANS),
        "{s}"
    );
    assert!(!s.contains("missing"), "{s}");
}

#[test]
fn compare_ignores_sentences_that_moved_between_sections() {
    let old = "# 0042. t\n\n## Decision\n\nUse `--print` for 42 runs, see [x](0009-x.md), evidence ev-2026-1.\n\n## Notes\n\nOther.\n";
    let new = "# 0042. t\n\n## Context\n\nOther.\n\n## Evidence\n\nSee [x](0009-x.md), evidence ev-2026-1.\n\nUse `--print` for 42 runs.\n";
    let (root, base) = adr_repo(old, new);
    let o = compare(&root, &base);
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(out(&o).trim(), "", "{}", out(&o));
}

#[test]
fn compare_reports_each_kind_of_value() {
    let old = "# 0042. t\n\n42 here, `tok`, [x](0009-x.md), evidence ev-77.\n";
    let (root, base) = adr_repo(old, "# 0042. t\n\nnothing\n");
    let o = compare(&root, &base);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(1), "{s}");
    for want in [
        "number: 42",
        "backtick: tok",
        "link: 0009-x.md",
        "evidence: ev-77",
    ] {
        assert!(s.contains(want), "{want} in {s}");
    }
}

#[test]
fn compare_without_a_base_is_a_usage_error() {
    let (root, _) = adr_repo("# a\n", "# a\n");
    let o = Command::new(env!("CARGO_BIN_EXE_docs-check"))
        .args(["compare-adrs", "--root"])
        .arg(&root)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn compare_lists_a_line_lost_from_a_fenced_block() {
    let old = "# 0042. t\n\n```\nretries = 42\nmode = fast\n```\n";
    let (root, base) = adr_repo(old, "# 0042. t\n\n```\nmode = fast\n```\n");
    let o = compare(&root, &base);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(1), "{s}");
    assert!(s.contains("fenced: retries = 42"), "{s}");
    assert!(!s.contains("mode = fast"), "{s}");
}

#[test]
fn compare_without_adrs_at_the_base_is_an_error() {
    let (root, _) = adr_repo("# a\n", "# a\n");
    put(&root, "other.md", "x\n");
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "second"]);
    let first = git(&root, &["rev-list", "--max-parents=0", "HEAD"]);
    git(&root, &["rm", "-q", "-r", "docs"]);
    git(&root, &["commit", "-q", "-m", "no adrs"]);
    let empty = git(&root, &["rev-parse", "HEAD"]);
    let _ = first;
    let o = compare(&root, &empty);
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
}
