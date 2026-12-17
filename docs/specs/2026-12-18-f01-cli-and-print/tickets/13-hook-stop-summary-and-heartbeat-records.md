---
id: f01-cli-and-print/13
type: story
title: "Print writes the Stop hook summary and compares the tool heartbeat"
status: ready-for-agent
blocked_by: []
covers: [R26, R40]
areas: [stream/hook-records]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: Print writes the Stop hook summary and compares the tool heartbeat

## Outcome

A Stop hook's summary is written to the stream as a `system/stop_hook_summary` record, and a tool's heartbeat `tool_progress` record is compared with its recording. Demo path: run a Stop hook with `--include-hook-events` and read the summary record.

## Why

Ryuzi writes no Stop hook summary record, and no test compares the heartbeat. Spec: f01-cli-and-print R26, R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a Stop hook run with `--include-hook-events`, in stream-json is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when the same Stop hook runs in Ryuzi, then a `system/stop_hook_summary` record equal to the recorded one in keys and order is written. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/extensions/pretooluse-hook-bounds-and-json-print.json`, when its recorded run executes, then the `tool_progress` record of the hook's heartbeat equals the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger rows of R26 and R40 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`. The existing hook-marker test is a guard.

## Scope

Owns: stream/hook-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: how a hook runs, which belongs to F10.

## Hints (may be stale)

The existing hook tests are under `apps/cli/tests/print/`.

## Open questions

None.
