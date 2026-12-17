---
id: f01-cli-and-print/23
type: story
title: "Print writes the prompt suggestion, summary and host records"
status: ready-for-agent
blocked_by: []
covers: [R43, R44]
areas: [stream/top-level-records]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: Print writes the prompt suggestion, summary and host records

## Outcome

A Turn writes `prompt_suggestion` and `tool_use_summary` records when their features are on, and a programmatic host receives `auth_status`, `transcript_mirror` and `update_environment_variables` records when it asks for them. Demo path: run a Turn with the suggestion feature on and read the record.

## Why

No fixture records these records, and Ryuzi writes none. Spec: f01-cli-and-print R43, R44.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of the five records, with the feature or the host request that causes it, in stream-json is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each situation occurs in Ryuzi, then a record of the recorded type equal in keys and order is written, for each of `prompt_suggestion`, `tool_use_summary`, `auth_status`, `transcript_mirror` and `update_environment_variables`. Verify: a test per type at the executable seam compares its fixture.
- [ ] AC3 Given the same runs with the feature off or the host not asking, then none of these records is written, as recorded. Verify: the same tests, second cases.
- [ ] AC4 The ledger rows of R43 and R44 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: stream/top-level-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: the control protocol (F11) and the features that cause the records.

## Open questions

None.
