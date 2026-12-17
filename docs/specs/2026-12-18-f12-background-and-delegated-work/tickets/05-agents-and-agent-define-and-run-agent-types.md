---
id: f12-background-and-delegated-work/05
type: story
title: "--agents and --agent define and run agent types"
status: ready-for-agent
blocked_by: [03]
covers: [R14, R15]
areas: [agent-options]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: --agents and --agent define and run agent types

## Outcome

R14, R15 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: run print mode with --agents and --agent and read the main request.

## Why

The open work of R14, R15. Spec: f12-background-and-delegated-work R14, R15.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R14, R15 name (existing).
- `ledger rows R10, R11 of the family are delivered` (from 03)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R14, R15 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R14 holds in Ryuzi: `--agents <json-or-file>` defines custom agent types for the Session from JSON or, in print mode, from a file. Verify: a test of the command line, which compares the output and the exit status, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 R15 holds in Ryuzi: `--agent <agent>` and the `agent` setting run the main conversation as the named agent, with its system prompt, tool restrictions and Model. Verify: a test of the command line, which compares the output and the exit status, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 The ledger rows of R14, R15 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: a test of the command line, which compares the output and the exit status.

## Scope

Owns: agent-options, and the state and proof of the ledger rows of R14, R15.
Touches shared: none.
Out of scope: agent files and plugin agents (F10).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
