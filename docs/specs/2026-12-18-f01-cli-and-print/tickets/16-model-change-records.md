---
id: f01-cli-and-print/16
type: story
title: "Print writes the model change records"
status: ready-for-agent
blocked_by: []
covers: [R34]
areas: [stream/model-records]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: Print writes the model change records

## Outcome

A model change during a run writes `system/model_fallback`, `model_consent_fallback`, `model_refusal_fallback`, `model_refusal_no_fallback` and `per_turn_effort_changed` records. Demo path: run a Turn in which the model changes and read the record.

## Why

No fixture records these records, and Ryuzi writes none. Spec: f01-cli-and-print R34.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of the five situations, in stream-json is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each situation occurs in Ryuzi, then a record of the recorded subtype equal in keys and order is written, for each of `model_fallback`, `model_consent_fallback`, `model_refusal_fallback`, `model_refusal_no_fallback`, `per_turn_effort_changed`. Verify: a test per subtype at the executable seam compares its fixture.
- [ ] AC3 The ledger row of R34 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`.

## Scope

Owns: stream/model-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: when and why a model falls back, which belongs to F04.

## Open questions

None.
