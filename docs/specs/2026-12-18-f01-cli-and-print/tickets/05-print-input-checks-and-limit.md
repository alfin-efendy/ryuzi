---
id: f01-cli-and-print/05
type: story
title: "Print input checks and the stdin limit match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R13, R14]
areas: [print/input-checks]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: Print input checks and the stdin limit match their fixtures

## Outcome

A print run refuses empty, whitespace-only and oversized input as the reference does, before any Provider setting is read. Demo path: pipe a no-break space and then stdin beyond the limit into `ryuzi -p` and read each refusal.

## Why

Two fixtures of R13 and the refusal of R14 are compared by no test. Spec: f01-cli-and-print R13, R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/unicode-whitespace.json`, when each recorded input runs with `-p`, then stderr, the exit status and the absence of a request equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/print/input-checks-before-provider-settings.json`, when each recorded invocation runs with no key and no model, then the input error comes before any Provider setting is read, as recorded. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/print/large-stdin.json`, when stdin beyond the recorded limit is piped to `-p`, then stderr and the exit status equal the recording and no request is sent. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger rows of R13 and R14 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. The tests for input up to the limit stay as guards.

## Scope

Owns: print/input-checks.
Touches shared: none.
Out of scope: input that is not valid UTF-8 and held pipes (06).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/print.rs`.

## Open questions

None.
