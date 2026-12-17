---
id: docs-restructure-parity-audit/40
type: task
title: "Replace old ticket ids and old paths in documents and fixture prose"
status: ready-for-agent
blocked_by: [04, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21]
covers: [R17, R19]
areas: [old-ids-docs]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: Replace old ticket ids and old paths in documents and fixture prose

## Outcome

No document and no prose field of a fixture holds an old ticket id or an old path, outside the allowlist. Demo path: `make docs-check` prints no failure of check 4 or check 6 outside `docs/adr/`, `AGENTS.md`, `CONTRIBUTING.md` and `.rs` files.

## Why

The documents and fixtures part of the cleanup. Spec: docs-restructure-parity-audit R17, R19.

## Interfaces

Consumes (exists at this ticket's base):
- `make docs-check` (from 04)
- The approved family specs and their requirement ids, from tickets 07 to 21.
Produces: nothing another ticket builds against; 42 and 43 wait for the cleanup.

## Acceptance criteria

- [ ] AC1 `make docs-check` prints no failure of check 6 for a file outside `docs/adr/`, `docs/plans/`, `docs/agents/`, `AGENTS.md`, `CONTRIBUTING.md` and `.rs` files. Verify: the command's output.
- [ ] AC2 `make docs-check` prints no failure of check 4 for the register and contract parts of 06. Verify: the command's output, filtered by those files.
- [ ] AC3 Each replaced id names a requirement or a ticket in the citation forms, or reads as plain words when it was only history. Verify: review of the diff.
- [ ] AC4 No fixture value that a test reads changed: `make test` passes with as many tests as before the change. Verify: the test counts before and after.

## Test seam

The full test suite guards the fixtures, and `make docs-check` checks the documents.

## Scope

Owns: old-ids-docs.
Touches shared: fixture files, which the owner's architecture refactor may move. Rebase first.
Out of scope: the ADRs (22 to 24), comments in `.rs` files (41), `AGENTS.md` and `CONTRIBUTING.md` (42), string literals and allowlisted fixture values.

## Hints (may be stale)

- At `27278b0d`, about 58 document files and 142 fixture files held old ids. The fixture fields seen were `coverage`, `rule`, `note`, `value`, `summary`, `pinned` and `decisions`.
- A field is read by a test when its name appears in `tests/` or in the code that loads fixtures. Search before editing a field.

## Open questions

None.
