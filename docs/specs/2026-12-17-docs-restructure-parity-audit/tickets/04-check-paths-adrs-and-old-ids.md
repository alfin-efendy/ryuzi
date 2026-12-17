---
id: docs-restructure-parity-audit/04
type: task
title: "Check paths, ADR structure and old ids with make docs-check"
status: ready-for-agent
blocked_by: [01, 03]
covers: [R13, R14, R17, R18, R19]
areas: [docs-check/rules]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Check paths, ADR structure and old ids with make docs-check

## Outcome

`make docs-check` also fails on a cited repository path that does not exist, on an ADR without a required line or section, on ADR 0020 without its quoted line, and on an old ticket id or old path outside the allowlist. Demo path: run it on a test tree where an ADR mentions `docs/plans/README.md` and `P12`. The check prints both lines with their file and exits non-zero.

## Why

The second half of the check command: checks 4, 5 and 6 of the spec's Design. The test-function half of R19 is check 2, from 03. Spec: docs-restructure-parity-audit R13, R14, R17, R18, R19.

## Interfaces

Consumes (exists at this ticket's base):
- `make docs-check` (from 03)
- `| <path> | <text or —> | <reason> |` (from 01)
- The repository path definition and the old-id pattern of the epic's Binding constraints (existing, in the spec).
Produces (exact, because 05, 07 to 21, 22 to 24 and 40 to 43 build on it):
- `make docs-check` runs checks 2 to 7 of the spec's Design.

## Acceptance criteria

- [ ] AC1 Given a document that cites `src/nowhere.rs` in backticks, or a relative link whose target does not exist, then the check fails on that line. A text holding `<`, `*` or `...`, an absolute path and an anchor after `#` are not checked. Verify: test at the command-line seam.
- [ ] AC2 Given files in this spec's folder that cite `docs/plans/README.md` and `.scratch/`, then neither the path check nor the old-id check fails on them. Verify: test at the command-line seam.
- [ ] AC3 Given an ADR without its `Spec` line, or without its `## Options not chosen` section, then the check fails on that ADR. Given ADRs 0001, 0002 and 0004, it fails on the missing number. Given `Superseded by: 0099` with no ADR 0099, it fails on that line. Verify: test at the command-line seam.
- [ ] AC4 Given ADR 0020 without the sentence that starts with "The line is `", then the check fails on ADR 0020. Verify: test at the command-line seam.
- [ ] AC5 Given `P12` in a Markdown file and `C07` in a `.rs` comment, then the check fails on both lines. Given `P12` in a text that an allowlist row names, the check passes. The word "plans" alone never fails. Verify: test at the command-line seam.
- [ ] AC6 Given a test tree that passes all six checks, then the check exits 0 and changes no file. Verify: test at the command-line seam.
- [ ] AC7 `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and the package's tests pass for `tools/docs-check`. Verify: the three commands.

## Test seam

The command line of `tools/docs-check`, on small document trees kept with the package's tests.

## Scope

Owns: docs-check/rules.
Touches shared: none.
Out of scope: the ADR comparison (05), the real allowlist entries (01), the cleanup of old ids (22 to 24, 40, 41).

## Open questions

None.
