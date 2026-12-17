---
id: docs-restructure-parity-audit/03
type: task
title: "Check ledgers, surface lists and the index with make docs-check"
status: ready-for-agent
blocked_by: [01]
covers: [R9, R18, SC5]
areas: [docs-check/core, build-targets]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: Check ledgers, surface lists and the index with make docs-check

## Outcome

`make docs-check` checks each family's ledger and surface list against its spec and checks that `index.md` is current. `make docs-index` writes the root folder's `index.md`. Demo path: run both on a test document tree where one `in` requirement has no ledger row. The check prints that spec's path and line and exits non-zero.

## Why

The first half of the check command: checks 2, 3 and 7 of the spec's Design, and the index writer. 04 adds checks 4, 5 and 6 to the same command. Spec: docs-restructure-parity-audit R9, R18, SC5.

## Interfaces

Consumes (exists at this ticket's base):
- `| <item> | <kind> | <reference evidence> | <requirement> |` (from 01)
- The ledger row, the scope values, the proof forms and the citation forms of the epic's Binding constraints (existing, in the spec).
- The layout and the gates of the dev-only packages under `tools/`, under ADR 0011 (existing).
Produces (exact, because 04, 07 to 21 and 43 build on it):
- `make docs-check`: runs offline, changes no file, exits 0 when every check passes, and otherwise exits non-zero with one failure per line, each line starting with `<repository path>:<line>: `.
- `make docs-index`: writes `index.md` in the root spec's folder from the specs, ledgers and tickets, and reads nothing outside the repository.

## Acceptance criteria

- [ ] AC1 Given a test tree where one requirement with scope `in` has no ledger row, when the check runs on it, then it exits non-zero and prints a line that starts with that spec's path and the requirement's line. Verify: test at the command-line seam.
- [ ] AC2 Given a ledger row in state `partial` whose ticket does not exist, or exists and does not cover the row's requirement, then the check fails on that row. Verify: test at the command-line seam.
- [ ] AC3 Given a `delivered` row whose proof names a test function that is not in the named test file, or a fixture path that does not exist, then the check fails on that row. A proof `evidence <id>` is not looked up. Verify: test at the command-line seam.
- [ ] AC4 Given a surface item that names a requirement missing from its spec, then the check fails on that item. An item that names a withdrawn requirement passes. Verify: test at the command-line seam.
- [ ] AC5 Given a test tree of two families with withdrawn, `deferred`, `in` and `own` rows, one `in; Deviates: ADR 0007` row, one proof marked `(evidence missing)` and one open ticket, when `make docs-index` runs, then `index.md` shows for each family: the counts per scope adding up to its requirements, the counts per state adding up to its `in` and `own` requirements, the number of open tickets, the deviation row and the missing-evidence row. Verify: test that reads the written file.
- [ ] AC6 Given a committed `index.md` that differs from what `make docs-index` would write, then the check fails and names `index.md`. Verify: test at the command-line seam.
- [ ] AC7 Given a test tree that passes, then the check exits 0 and every file of the tree is unchanged, byte for byte. Verify: test at the command-line seam.
- [ ] AC8 `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and the package's tests pass for `tools/docs-check`. Verify: the three commands.

## Test seam

The command line of the new `tools/docs-check` package, run on small document trees kept with the package's tests. Ryuzi's own tests are not touched.

## Scope

Owns: docs-check/core, and the `docs-check` and `docs-index` targets of the Makefile.
Touches shared: the Makefile (two targets and their lines in `make help`).
Out of scope: checks 4, 5 and 6 (04), the ADR comparison (05), the repository's real `index.md` (43), the spec and ticket format checks, which run with the skills' own scripts.

## Hints (may be stale)

- Other dev-only packages: `tools/mock-provider`, `tools/mcp-peer`. They stay outside the root crate's checks.
- On Windows the Makefile runs cargo through `$(CARGO)`, which enters the Visual Studio developer shell first.
- The skills' format checkers: `C:\Users\alfin\agent-plugins-main\plugins\dev\skills\brainstorming\scripts\spec.mjs` and `C:\Users\alfin\agent-plugins-main\plugins\dev\skills\to-ticket\scripts\tickets.mjs`.

## Open questions

None.
