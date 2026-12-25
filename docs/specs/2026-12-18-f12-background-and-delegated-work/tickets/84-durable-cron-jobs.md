---
id: f12-background-and-delegated-work/84
type: story
title: "Run durable scheduled jobs in a later Session"
status: ready-for-agent
blocked_by: [33]
covers: [R73]
areas: [cron-durable]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 84: Run durable scheduled jobs in a later Session

## Outcome

A job saved with `durable` runs in the next shell opened in that Workspace, and a one-shot job that was missed is brought to the person. Demo path: let the Model make a durable job for every minute, exit, open the shell again, and see the job run.

## Why

Ryuzi writes durable jobs to the Workspace and lists them in a later Session, but never runs them. A person who asked for a daily check loses it at the next start. Spec: f12-background-and-delegated-work R73.

## Interfaces

Consumes (exists at this ticket's base):
- The Cron tools, the jobs file and the shell's clock (from 33).
Produces (exact, because later tickets and the ledger build on it):
- `a durable job runs in one shell of its Workspace at a time`

## Acceptance criteria

- [ ] AC1 The interactive reference is recorded with a seeded jobs file: a recurring durable job, a one-shot job whose time has passed, two shells open on the Workspace at once, and a recurring job past its longest age. Verify: a new recording `cron-durable-120x40.json` in `tests/fixtures/background/`. A case the harness cannot run is named in its `coverage`.
- [ ] AC2 A recurring durable job of an earlier Session runs in a new shell at its next match, after the same row as a job of this Session. Verify: a test in `apps/cli/tests/terminal_cron.rs`.
- [ ] AC3 With two shells open on one Workspace, each run of a durable job happens in one of them. When that one ends or is killed, the other takes over. Verify: a unit test with two processes, or two owners of the lock, on a controlled clock.
- [ ] AC4 A missed one-shot job is shown as AC1 recorded and does not run before the person or the Model agrees as the recording has it. Verify: a unit test in `apps/cli/src/adapters/input/tui/tests/scheduled.rs`.
- [ ] AC5 The last run of a recurring job says that the job ends, as AC1 recorded. Verify: a unit test in `apps/cli/src/adapters/input/tui/tests/scheduled.rs`.
- [ ] AC6 A jobs file that cannot be read stays as it is and stops no other work. An entry another program wrote stays in it. Verify: the present tests of both stay green with a durable job of an earlier Session in the file.
- [ ] AC7 The ledger row of R73 names the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The engine's unit seam of the Cron tools on a controlled clock, and one conhost test (ADR 0001).

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: cron-durable.
Touches shared: the shell's scheduler.
Out of scope: jobs in print mode, where a run has no idle time; the `timeFormat` and `timeZone` settings; the Stop hook's `session_crons` (F10); the record of a fired job (F01).

## Hints (may be stale)

- The function to change most is `take_due` in `crates/ryuzi-engine/src/application/tools/cron.rs`; `due_scheduled` calls it and the shell asks it in `conversation/submit.rs`.
- Source: chunk-9rh1ezv6.js holds the lock file `scheduled_tasks.lock`, the wait for its owner and the missed one-shot jobs; chunk-5dyagwaj.js holds the text on durable jobs.
- A prompt in a file of the repository may come from someone else. Look at what the source asks before the first run in a Workspace.

## Open questions

None.
