---
id: f01-cli-and-print/17
type: story
title: "Print writes the remaining task records"
status: ready-for-agent
blocked_by: []
covers: [R32]
areas: [stream/task-records]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: Print writes the remaining task records

## Outcome

Background and delegated work writes `task_progress`, `task_summary`, `agents_killed` and `subagent_file_changes` records, beside the four task records Ryuzi already writes. Demo path: run a background task and read its progress and summary records.

## Why

Ryuzi writes no `task_progress`, `task_summary`, `agents_killed` or `subagent_file_changes` record. Spec: f01-cli-and-print R32.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of the four situations, in stream-json is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each situation occurs in Ryuzi, then a record of the recorded subtype equal in keys and order is written as a `system` record, for each of `task_progress`, `task_summary`, `agents_killed`, `subagent_file_changes`. Verify: a test per subtype at the executable seam compares its fixture.
- [ ] AC3 Given a run that uses a background command, then the records already written (`task_started`, `task_updated`, `task_notification`, `background_tasks_changed`) keep their keys and order. Verify: the existing tests of the tool loop still pass, and one test compares a recorded run that holds all eight subtypes.
- [ ] AC4 The ledger row of R32 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: stream/task-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: how background and delegated work runs, which belongs to F12.

## Hints (may be stale)

The existing tests are in `apps/cli/tests/tool_loop.rs`.

## Open questions

None.
