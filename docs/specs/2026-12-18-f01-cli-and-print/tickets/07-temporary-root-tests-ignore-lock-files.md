---
id: f01-cli-and-print/07
type: task
title: "The temporary-root tests pass beside a Session lock file"
status: ready-for-agent
blocked_by: []
covers: [R17]
areas: [print/temporary-root]
size: XS
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: The temporary-root tests pass beside a Session lock file

## Outcome

The test of the temporary root under `SystemRoot` and `windir` passes while a Session's lock file sits beside its journal in the temporary root, so the suite no longer fails under load.

## Why

The second test fails under load when it finds a lock file. Spec: f01-cli-and-print R17.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a Session's lock file planted beside its journal in the temporary root, when the `SystemRoot` and `windir` test runs, then it passes. Verify: the test, run with such a lock file in place, fails before the change and passes after it.
- [ ] AC2 Given the print tests run three times in a row in parallel with the rest of the print suite, then the test passes each time. Verify: `cargo test --test print` three times, under the quiet-run rules of `AGENTS.md`.
- [ ] AC3 The ledger row of R17 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The temporary-root tests of the print integration suite. The test of the variable order stays unchanged as a guard.

## Scope

Owns: print/temporary-root.
Touches shared: none.
Out of scope: the order of the temporary-directory variables, which is delivered.

## Hints (may be stale)

Both tests are in `apps/cli/tests/print.rs`; ADR 0033 covers the missing-variable case.

## Open questions

None.
