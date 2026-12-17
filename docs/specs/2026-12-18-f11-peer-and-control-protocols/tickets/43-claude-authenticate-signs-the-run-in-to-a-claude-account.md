---
id: f11-peer-and-control-protocols/43
type: story
title: "claude_authenticate signs the run in to a Claude account"
status: ready-for-agent
blocked_by: [02]
covers: [R52]
areas: [control/authenticate]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: claude_authenticate signs the run in to a Claude account

## Outcome

The client signs the run in to a Claude account through `claude_authenticate` and its callback and completion requests, with Ryuzi's own sign-in (ADR 0014). Demo path: write `claude_authenticate` and follow the callback.

## Why

Nothing records `claude_authenticate` and its callback; Ryuzi's Claude sign-in is its own. Spec: f11-peer-and-control-protocols R52, with ADR 0014.

## Interfaces

Consumes (exists at this ticket's base):
- The control reader and reply writer of ticket 02: one `control_response` per `control_request`, correlated by `request_id`.
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `claude_authenticate`, its callback and completion requests, with a disposable profile and no real sign-in is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the request, then the reply names the sign-in address and the callback and completion requests finish it as recorded, with the substitutions of ADR 0014. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given a cancelled or failed sign-in, then the reply is the recorded error and no credential is stored. Verify: a test at AS1.
- [ ] AC4 The ledger row of R52 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Scope

Owns: control/authenticate.
Touches shared: none.
Out of scope: the sign-in command and the Provider's credentials (F04).

## Open questions

None.
