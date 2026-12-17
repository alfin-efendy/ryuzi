---
id: f10-extensions-and-hooks/09
type: story
title: "Stop failure and sub-agent hooks run"
status: ready-for-agent
blocked_by: []
covers: [R11, R12]
areas: [hooks/stop]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: Stop failure and sub-agent hooks run

## Outcome

StopFailure runs when a turn ends on an API error, and SubagentStart and SubagentStop run around a sub-agent, where SubagentStop can block as Stop does. Demo path: print a turn that ends on a Provider error with a StopFailure hook and read the hook log.

## Why

StopFailure and the two sub-agent events are not run. Spec: f10-extensions-and-hooks R11, R12.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for StopFailure and SubagentStart is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a turn that ends on an API error, then StopFailure runs with the recorded stdin. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given a sub-agent, then SubagentStart runs when it starts and SubagentStop before it concludes, as `tests/fixtures/extensions/subagent-stop-and-stop-print.json` records. Verify: a test at AS1 compares that fixture.
- [ ] AC4 Given a SubagentStop hook that blocks, then the sub-agent runs on with the block text, as Stop does. Verify: a test at AS1.
- [ ] AC5 The ledger rows of R11, R12 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the hook log and the requests.

## Scope

Owns: hooks/stop.
Touches shared: none.
Out of scope: What a sub-agent does once it runs (F12), and a plugin's Stop handlers (02).

## Open questions

None.
