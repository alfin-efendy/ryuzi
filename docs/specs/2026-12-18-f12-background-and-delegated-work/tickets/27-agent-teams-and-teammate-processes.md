---
id: f12-background-and-delegated-work/27
type: story
title: "Agent teams and teammate processes"
status: ready-for-agent
blocked_by: [09]
covers: [R62, R63]
areas: [agent-teams]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: Agent teams and teammate processes

## Outcome

R62, R63 of the family spec hold in Ryuzi, as the ledger rows describe the gap today. Demo path: turn on CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS, spawn a teammate in process, and tear the team down.

## Why

The open work of R62, R63. Spec: f12-background-and-delegated-work R62, R63.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R62, R63 name (existing).
- `ledger rows R18, R19 of the family are delivered` (from 09)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R62, R63 of the family are delivered`

## Acceptance criteria

- [ ] AC1 R62 holds in Ryuzi: Agent teams, turned on by `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS`, spawn teammates in tmux, iTerm2 or in process as `teammateMode` and `--teammate-mode` choose, and tear the team down within `CLAUDE_CODE_TEAM_TEARDOWN_PARK_TIMEOUT_MS`. Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC2 R63 holds in Ryuzi: A teammate process is started with the hidden teammate options (`--agent-id`, `--agent-name`, `--team-name`, `--agent-color`, `--agent-type`, `--lead-verify-key`) and acts as that teammate; `--plan-mode-required` is F08's (f08/R28). Verify: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC3 The ledger rows of R62, R63 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS4 or AS5 test in a temporary profile and repository, which compares the visible results and checks that only owned resources change.

## Scope

Owns: agent-teams, and the state and proof of the ledger rows of R62, R63.
Touches shared: none.
Out of scope: --plan-mode-required (f08/R28).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
