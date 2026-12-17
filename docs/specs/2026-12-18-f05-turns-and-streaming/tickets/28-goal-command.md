---
id: f05-turns-and-streaming/28
type: story
title: "/goal sets a goal that is checked before a Turn stops"
status: ready-for-agent
blocked_by: []
covers: [R43]
areas: [turn/goal]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: /goal sets a goal that is checked before a Turn stops

## Outcome

`/goal` with a condition sets a goal, `/goal clear` removes it, and the goal is checked before a Turn stops. `modelProposedGoals` and `CLAUDE_CODE_GOAL_CHECKIN_MINUTES` govern the goals the Model proposes and the check-ins, as the reference does. Demo path: set a goal in the interactive shell and read the recorded check.

## Why

Nothing records the command, and Ryuzi lists it with no effect. Spec: f05-turns-and-streaming R43.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/goal` with a condition, `/goal clear`, `/goal` with no argument, a Turn that meets the goal and one that does not, `modelProposedGoals` and `CLAUDE_CODE_GOAL_CHECKIN_MINUTES`, at 120x40 is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded case, then the frames, the check request and whether the Turn stops equal the recording. Verify: a test at the interactive seam compares the fixtures.
- [ ] AC3 Given a goal and a resumed Session, then the goal is kept or dropped as recorded. Verify: a test at the interactive seam compares the fixture.
- [ ] AC4 The ledger row of R43 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/goal.
Touches shared: the command list (one entry loses its no-effect mark).
Out of scope: how the command list shows it (F03) and the Session store's format (F06).

## Hints (may be stale)

The reference registers it in chunk-j4tysghb.js as a `local-jsx` command.

## Open questions

None.
