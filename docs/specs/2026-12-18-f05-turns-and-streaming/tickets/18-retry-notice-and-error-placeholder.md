---
id: f05-turns-and-streaming/18
type: story
title: "The print retry notice and the error placeholder match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R26, R28]
areas: [turn/retry-notice]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: The print retry notice and the error placeholder match their fixtures

## Outcome

A print retry wait that ends 5 s or more into the Turn is announced on a terminal stderr as recorded, and an error that ends an interactive Turn shows the placeholder of its class as recorded. Demo path: run the two new tests and see each recorded case pass.

## Why

Two fixtures are compared by no test. Spec: f05-turns-and-streaming R26, R28.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/retry-notice-on-console.json`, when a retry wait runs on a terminal stderr, then stderr equals the recording. Verify: a test on a pseudo console compares the fixture.
- [ ] AC2 Given `tests/fixtures/terminal/error-placeholder-120x40.json`, when a Turn ends on each recorded error class, then the error message and the placeholder equal the recording. Verify: a test at the interactive seam compares the fixture.
- [ ] AC3 The ledger rows of R26 and R28 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/retry-notice.
Touches shared: none.
Out of scope: the countdown row (17) and the 400 messages (19).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/terminal_retry.rs` and `apps/cli/src/adapters/input/print.rs`.

## Open questions

None.
