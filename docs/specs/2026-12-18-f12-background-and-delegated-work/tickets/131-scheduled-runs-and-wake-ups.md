---
id: f12-background-and-delegated-work/131
type: story
title: "A scheduled job runs once for each match, and only a loop is shown as a loop"
status: ready-for-agent
blocked_by: []
covers: [R73, R74]
areas: [scheduling/runs]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 131: A scheduled job runs once for each match, and only a loop is shown as a loop

## Outcome

A recurring job runs at each time that its schedule names and no other, and a wake-up that the Model set for itself is not shown as a `/loop` that nobody started. Demo path: let the Model schedule a job with `*/11 * * * *` and read its next runs in CronList.

## Why

Spec: f12-background-and-delegated-work R73, R74.

- 2.1.339: "Fixed recurring scheduled tasks skipping a run after a resume or restart, and firing extra times on `*/11` and `*/55` minute schedules". Ryuzi has the second fault. `runs_at` in `crates/ryuzi-engine/src/domain/cron.rs` runs a job with a period of five minutes at 15 seconds before that period has passed since the last run, and takes the gap after the next match for the period. A job of `*/11` has a gap of five minutes between :55 and :00, so one that ran at :44 runs next at 48:45 and not at :55.
- 2.1.352: "Fixed wake-ups that Claude schedules for itself often running as a `/loop` that nobody started". The result of ScheduleWakeup has the member `outsideLoop` in the types of 2.1.358, "True when the wakeup that this call set or cancelled belongs to no loop, judged by its prompt". Ryuzi draws `∷ Ryuzi resuming /loop wakeup (…)` for each.
- Small recorded or read differences of R73: the settings `timeFormat` and `timeZone` in the rows' next run, CronList while `RYUZI_DISABLE_CRON` is set and the file holds jobs, the composer that the classic renderer keeps under the exit question (`tests/fixtures/background/exit-dialog-kinds-120x40.json`, classic-busy), and the entry that the reference adds to `.git/info/exclude` for its lock file.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when jobs of `*/5`, `*/11`, `*/55` and `*/30` are listed and run over an hour's change, when a Session with a due job is resumed, and when a reply calls ScheduleWakeup with a prompt that is no `/loop` and then with one that is, then the next runs, the rows, the results and the journal are recorded. Verify: the new fixture tests/fixtures/background/cron-and-wakeups-358-120x40.json exists and names 2.1.358.
- [ ] AC2 Given a recurring job, then it runs once for each match of its schedule, at most its own recorded offset late, also where the last gap of the hour or the day is shorter than the step. A job of `*/5` keeps its 15 seconds of lead. Verify: a test lists the runs of six hours for `*/5`, `*/7`, `*/11`, `*/30`, `*/55` and `0 */5 * * *` on a controlled clock.
- [ ] AC3 Given a Session that is resumed or restarted after a job's last run, then the job's next run is its next match, and none is skipped or doubled. Verify: a test resumes at a time before, at and after a match.
- [ ] AC4 Given a wake-up whose prompt is no `/loop` and no autonomous check, when it is due, then its row does not name a `/loop`, its prompt is sent as recorded, and it folds no loop tick. Its result has `outsideLoop`. Escape cancels it as today. Verify: a test compares the fixture.
- [ ] AC5 Given `timeFormat` and `timeZone`, then the rows and CronList show the next run by them. Verify: a test per setting. f02-terminal-interaction and f09-settings-and-policy own the keys.
- [ ] AC6 Given the three other small differences, then Ryuzi does what the recording or the source shows, and the lock file does not appear in `git status`. Verify: a test per point.
- [ ] AC7 The ledger rows of R73 and R74 name the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS2 of the root spec: the shell at 120x40 on conhost, keys in, the cell grid and the requests to the mock Provider out. The clock is given to the engine in its tests.

## Edge cases to pin

- A change of the local offset between two runs.
- Two shells on one `.ryuzi/scheduled_tasks.json`: one runs the jobs, as today.
- A Session that is open in a second window: Ryuzi refuses the second one, so no job runs twice there (ADR 0010).

## Scope

Owns: scheduling/runs.
Touches shared: `crates/ryuzi-engine/src/domain/cron.rs` and the rows of `apps/cli/src/adapters/input/tui/conversation/loops.rs`.
Out of scope: jobs of a Session that moves to the background or is restarted there (118); the Stop hook's `session_crons` (F10); the modes that hold a file's jobs back (f09-settings-and-policy/05 and 06).

## Open questions

None.
