---
id: f12-background-and-delegated-work/13
type: story
title: "Print mode waits within its ceiling and the background switches apply"
status: ready-for-agent
blocked_by: []
covers: [R28, R33, R34]
areas: [background-switches]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: Print mode waits within its ceiling and the background switches apply

## Outcome

R28, R33, R34 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: run print mode with CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS set and read the wait and the notification Turns.

## Why

The open work of R28, R33, R34. Spec: f12-background-and-delegated-work R28, R33, R34.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R28, R33, R34 name (existing).
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R28, R33, R34 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R28 holds in Ryuzi: A background task's output file is read with the Read tool, while it runs and after it ended. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against the recorded fixtures of the row.
- [ ] AC2 R33 holds in Ryuzi: Print mode waits for running background work after its last Turn, up to `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS`, and runs a notification Turn for each end that arrives. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 R34 holds in Ryuzi: The background task switches (`CLAUDE_CODE_DISABLE_BACKGROUND_TASKS`, `CLAUDE_AUTO_BACKGROUND_TASKS`, `CLAUDE_CODE_BG_TASKS_REPORT_RUNNING`, `CLAUDE_CODE_DISABLE_QUIET_BACKGROUND_WAIT`, `CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP`, `CLAUDE_CODE_DISABLE_BG_EXIT_HANDOFF`) change whether and how work moves to the background, as recorded. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC4 The ledger rows of R28, R33, R34 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: background-switches, and the state and proof of the ledger rows of R28, R33, R34.
Touches shared: none.
Out of scope: the PostToolUse hook itself (F10), except the call for a background start.

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
