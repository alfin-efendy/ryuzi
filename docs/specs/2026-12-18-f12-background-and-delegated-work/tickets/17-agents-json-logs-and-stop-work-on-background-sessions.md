---
id: f12-background-and-delegated-work/17
type: story
title: "agents --json, logs and stop work on background Sessions"
status: ready-for-agent
blocked_by: [16]
covers: [R41, R43, R45]
areas: [background-commands]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: agents --json, logs and stop work on background Sessions

## Outcome

R41, R43, R45 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: run agents --json, logs and stop against a background Session.

## Why

The open work of R41, R43, R45. Spec: f12-background-and-delegated-work R41, R43, R45.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R41, R43, R45 name (existing).
- `ledger rows R39, R40 of the family are delivered` (from 16)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R41, R43, R45 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R41 holds in Ryuzi: `agents` on a pipe refuses with a pointer to `--json`; `agents --json` prints the active Sessions as a JSON array with their state, `--all` adds the stopped ones, and `--cwd` filters by directory. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against `tests/fixtures/background/agents-list-piped.json`.
- [ ] AC2 R43 holds in Ryuzi: `logs <id or name>` replays a background Session's screen, and fails with its own message after `stop`, after the service exited and after `rm`. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against `tests/fixtures/background/logs-piped.json`.
- [ ] AC3 R45 holds in Ryuzi: `stop <id>` (alias `kill`) stops a background Session and keeps its conversation; an unknown id gives `No session matching '<id>'`, exit 1. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against `tests/fixtures/background/stop-and-kill.json`.
- [ ] AC4 The ledger rows of R41, R43, R45 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change.

## Scope

Owns: background-commands, and the state and proof of the ledger rows of R41, R43, R45.
Touches shared: none.
Out of scope: the agent view on a terminal (19).

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/agents-list-piped.json`, `tests/fixtures/background/logs-piped.json`, `tests/fixtures/background/stop-and-kill.json`.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
