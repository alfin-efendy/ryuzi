---
id: f01-cli-and-print/18
type: story
title: "Print writes the permission decision records"
status: ready-for-agent
blocked_by: []
covers: [R33]
areas: [stream/permission-records]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: Print writes the permission decision records

## Outcome

Permission decisions write `system/permission_retry`, `permission_check_status`, `late_allow_not_run` and `inherited_asks_settled` records, beside the `permission_denied` record Ryuzi already writes. Demo path: run a Turn that asks a permission and read the records.

## Why

Ryuzi writes no `permission_retry`, `permission_check_status`, `late_allow_not_run` or `inherited_asks_settled` record. Spec: f01-cli-and-print R33.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each of the four situations, in stream-json is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each situation occurs in Ryuzi, then a record of the recorded subtype equal in keys and order is written as a `system` record, for each of `permission_retry`, `permission_check_status`, `late_allow_not_run`, `inherited_asks_settled`. Verify: a test per subtype at the executable seam compares its fixture.
- [ ] AC3 The ledger row of R33 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. Record shapes are compared with the stream-json fixtures under `tests/fixtures/print/`. The existing permission tests are guards.

## Scope

Owns: stream/permission-records.
Touches shared: the stream-json record writer (one new record kind, added beside the existing ones).
Out of scope: how a permission is decided, which belongs to F08 and F09.

## Hints (may be stale)

The existing test is in `apps/cli/tests/print/pre_tool.rs`.

## Open questions

None.
