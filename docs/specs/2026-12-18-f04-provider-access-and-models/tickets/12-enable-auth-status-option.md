---
id: f04-provider-access-and-models/12
type: story
title: "--enable-auth-status reports the sign-in progress of a programmatic run"
status: ready-for-agent
blocked_by: []
covers: [R20]
areas: [access/auth-status-option]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: --enable-auth-status reports the sign-in progress of a programmatic run

## Outcome

`--enable-auth-status` makes a print run write its sign-in progress as the reference does. Demo path: run `ryuzi -p --output-format stream-json --enable-auth-status` and read the records.

## Why

Row R20 is unmeasured: nothing records the option, and Ryuzi refuses an invocation that uses it. Spec: f04-provider-access-and-models R20 (the record shape is F01's).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `--enable-auth-status` in a print run is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when Ryuzi runs with the option, then the `auth_status` records and the exit status equal the recording, and the option no longer ends in `ryuzi: unsupported invocation`. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 The ledger row of R20 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider.

## Scope

Owns: access/auth-status-option.
Touches shared: the option parser (one option).
Out of scope: the shape of the `auth_status` record (f01/R34).

## Open questions

None.
