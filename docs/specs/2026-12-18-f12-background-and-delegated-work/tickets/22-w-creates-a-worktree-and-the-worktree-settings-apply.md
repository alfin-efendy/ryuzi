---
id: f12-background-and-delegated-work/22
type: story
title: "-w creates a worktree and the worktree settings apply"
status: ready-for-agent
blocked_by: []
covers: [R56, R59]
areas: [worktree-cli]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: -w creates a worktree and the worktree settings apply

## Outcome

R56, R59 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: run print mode with -w in a temporary repository and read the new worktree and branch.

## Why

The open work of R56, R59. Spec: f12-background-and-delegated-work R56, R59.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R56, R59 name (existing).
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R56, R59 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R56 holds in Ryuzi: `-w, --worktree [name]` creates a git worktree on a new branch for the Session and runs there; a permission prompt in such a background Session waits for an attached client. Verify: a test of the command line, which compares the output and the exit status, against `tests/fixtures/background/bg-worktree-permission.json`.
- [ ] AC2 R59 holds in Ryuzi: The `worktree` settings choose the directories linked into a new worktree (`symlinkDirectories`), the sparse checkout (`sparsePaths`) and the ref a new worktree branches from (`baseRef`). Verify: a test of the command line, which compares the output and the exit status, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 The ledger rows of R56, R59 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: a test of the command line, which compares the output and the exit status.

## Scope

Owns: worktree-cli, and the state and proof of the ledger rows of R56, R59.
Touches shared: none.
Out of scope: worktree.location (deferred), tmux (24) and the worktree tools (25).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/bg-worktree-permission.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.
- Where Ryuzi puts worktrees and how its background service names processes, pipes and profile files is left to the builder: record the choice in an ADR (spec, "Left to the builder").

## Open questions

None.
