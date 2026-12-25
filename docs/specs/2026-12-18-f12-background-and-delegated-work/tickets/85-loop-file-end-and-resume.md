---
id: f12-background-and-delegated-work/85
type: story
title: "Let a loop follow loop.md, end by itself and survive a resume"
status: ready-for-agent
blocked_by: [34, 84]
covers: [R74]
areas: [loop-lifetime]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 85: Let a loop follow loop.md, end by itself and survive a resume

## Outcome

`/loop` without a task follows the Workspace's `loop.md`, a loop ends at its longest age, and a waiting loop goes on after a resume. Demo path: write a task into `.ryuzi/loop.md`, type `/loop`, and see that task done at each wake-up.

## Why

Ryuzi ignores the file, lets a loop run without an end, and drops the pending wake-up when the Session is resumed. Spec: f12-background-and-delegated-work R74.

## Interfaces

Consumes (exists at this ticket's base):
- The wake-ups and the loop command in both Clients (from 34).
- The due jobs of a Session: `a durable job runs in one shell of its Workspace at a time` (from 84).
Produces (exact, because later tickets and the ledger build on it):
- `a loop follows loop.md, ends at its longest age and is restored on resume`

## Acceptance criteria

- [ ] AC1 What no recording shows is recorded: `loop.md` in the profile folder and in both places at once, a file that changes between two wake-ups, the end of a loop whose age is seeded, and a shell resumed with a wake-up pending and with one already due. Verify: new recordings `loop-lifetime-print.json` and `loop-lifetime-120x40.json` in `tests/fixtures/background/`. A case the harness cannot reach is named in `coverage` with the source line.
- [ ] AC2 `/loop` with no input puts the tasks of `.ryuzi/loop.md` in place of the autonomous check, as case `bare-loop-md` of `loop-print.json` records it. Verify: a test in `apps/cli/tests/print/wakeup.rs` that replays the case.
- [ ] AC3 A loop past its longest age schedules nothing more. The call's result says that the loop has ended and how the person starts it again, in Ryuzi's words (ADR 0079). Verify: a unit test of ScheduleWakeup on a controlled clock.
- [ ] AC4 A resumed shell has the pending wake-up of its Session again and runs it as AC1 recorded. Verify: a test in `apps/cli/tests/terminal_wakeup.rs`.
- [ ] AC5 The ledger row of R74 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The engine's unit seam on a controlled clock, the print Client and a conhost test (ADR 0001).

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: loop-lifetime.
Touches shared: the Session's scheduled jobs.
Out of scope: the `/proactive` alias and the menu text (F03); sending the preamble of the autonomous check only once; the rows of folded wake-ups; auto mode (ADR 0025).

## Hints (may be stale)

- The functions to change most are `expansion` and `tick` in `crates/ryuzi-engine/src/domain/looping.rs` and `wake` in `application/tools/wakeup.rs`.
- Source: chunk-706v46py.js holds the text for a loop at its maximum duration. The recorded prompt of a file loop is `<<loop.md-dynamic>>`.

## Open questions

None.
