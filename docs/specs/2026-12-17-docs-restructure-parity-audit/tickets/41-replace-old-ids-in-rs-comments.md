---
id: docs-restructure-parity-audit/41
type: task
title: "Replace old ticket ids and old paths in .rs comments"
status: ready-for-agent
blocked_by: [04, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21]
covers: [R17]
areas: [old-ids-code-comments]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: Replace old ticket ids and old paths in .rs comments

## Outcome

No comment in a `.rs` file holds an old ticket id or an old path. String literals keep theirs, on the allowlist. Demo path: `make docs-check` prints no failure of check 6 for a `.rs` file.

## Why

The code-comment part of the cleanup. Spec: docs-restructure-parity-audit R17, Out of scope (comments only).

## Interfaces

Consumes (exists at this ticket's base):
- `make docs-check` (from 04)
- The approved family specs and their requirement ids, from tickets 07 to 21.
Produces: nothing another ticket builds against; 42 and 43 wait for the cleanup.

## Acceptance criteria

- [ ] AC1 `make docs-check` prints no failure of check 6 for a `.rs` file. Verify: the command's output, filtered by `.rs` files.
- [ ] AC2 The diff changes only comment text: line comments, doc comments and block comments. Verify: a filter over `git diff` that reports any other changed line.
- [ ] AC3 `cargo fmt --check` and `make lint` report nothing new, and `make test` passes with as many tests as before the change. Verify: the commands and the test counts.

## Test seam

The full test suite and the lint guard the code. The comments themselves have no test.

## Scope

Owns: old-ids-code-comments.
Touches shared: `.rs` files under `src/`, `tests/` and `tools/`, which the owner's architecture refactor may move. Rebase first.
Out of scope: string literals, any change of behaviour.

## Hints (may be stale)

- At `27278b0d`, about 21 files under `src/` and 32 under `tests/` held old ids.

## Open questions

None.
