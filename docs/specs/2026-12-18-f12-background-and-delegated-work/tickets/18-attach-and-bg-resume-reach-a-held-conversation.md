---
id: f12-background-and-delegated-work/18
type: story
title: "attach and --bg --resume reach a held conversation"
status: ready-for-agent
blocked_by: [16]
covers: [R44, R47]
areas: [background-attach]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: attach and --bg --resume reach a held conversation

## Outcome

R44, R47 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: attach to a background Session, detach with Ctrl+Z, and resume a conversation with --bg --resume.

## Why

The open work of R44, R47. Spec: f12-background-and-delegated-work R44, R47.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R44, R47 name (existing).
- `ledger rows R39, R40 of the family are delivered` (from 16)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R44, R47 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R44 holds in Ryuzi: `attach <id or name>` shows the Session's own screen at the client's size, passes keys through, detaches with Ctrl+Z while the Session keeps running, and wakes a stopped Session with its conversation and no request. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against `tests/fixtures/background/attach-120x40.json`.
- [ ] AC2 R47 holds in Ryuzi: `--bg --resume <session-id> [prompt]` continues a conversation no process holds under its own id, and starts a copy with a note when the Session already runs in the background or the id is partial. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against `tests/fixtures/background/bg-resume.json`.
- [ ] AC3 The ledger rows of R44, R47 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change.

## Scope

Owns: background-attach, and the state and proof of the ledger rows of R44, R47.
Touches shared: none.
Out of scope: respawn (19).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/attach-120x40.json`, `tests/fixtures/background/bg-resume.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.
- Where Ryuzi puts worktrees and how its background service names processes, pipes and profile files is left to the builder: record the choice in an ADR (spec, "Left to the builder").

## Open questions

None.
