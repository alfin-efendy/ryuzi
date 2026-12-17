---
id: f12-background-and-delegated-work/23
type: story
title: "rm removes a background Session and bgIsolation chooses its folder"
status: ready-for-agent
blocked_by: [16, 22]
covers: [R46, R54]
areas: [background-rm]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: rm removes a background Session and bgIsolation chooses its folder

## Outcome

R46, R54 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: start a Session with --bg -w and run rm with and without uncommitted changes.

## Why

The open work of R46, R54. Spec: f12-background-and-delegated-work R46, R54.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R46, R54 name (existing).
- `ledger rows R39, R40 of the family are delivered` (from 16)
- `ledger rows R56, R59 of the family are delivered` (from 22)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R46, R54 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R46 holds in Ryuzi: `rm <id>` removes a background Session from every list and deletes its worktree and branch, keeps its conversation, and refuses a worktree with uncommitted changes unless `--discard-unpushed` or `--force-remove-worktree` names it. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against `tests/fixtures/background/rm-piped.json; tests/fixtures/background/bg-worktree-permission.json`.
- [ ] AC2 R54 holds in Ryuzi: `worktree.bgIsolation` chooses whether a background Session in the repository works in its own worktree (the default) or in the main checkout. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 The ledger rows of R46, R54 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change.

## Scope

Owns: background-rm, and the state and proof of the ledger rows of R46, R54.
Touches shared: none.
Out of scope: stop and the conversation (17).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/rm-piped.json; tests/fixtures/background/bg-worktree-permission.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.
- Where Ryuzi puts worktrees and how its background service names processes, pipes and profile files is left to the builder: record the choice in an ADR (spec, "Left to the builder").

## Open questions

None.
