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

The test of the temporary root under `SystemRoot` and `windir` passes while a Session's lock file sits beside its journal, so the suite no longer fails under load.

## Why

The second test fails under load when it finds a Session's lock file: the helper that sets the run's journal aside accepts the project folder and one `.jsonl` file only. The lock file `{sessionId}.lock` is created beside the journal in the project folder of the profile (`projects/<key>/`), not in the temporary root. Spec: f01-cli-and-print R17.

## Interfaces

Consumes (exists at this ticket's base):
- The test helper `without_journal` and its callers `entries_but_journal` and `assert_untouched_but_journal` in `apps/cli/tests/common/mod.rs` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the entries of a profile after one print run, which hold the project folder, one `{sessionId}.jsonl` and its `{sessionId}.lock` beside it, when the helper that sets the journal aside is applied, then the lock file is set aside with the journal and no entry is left over. Verify: a test of the helper with those entries, which fails before the change on the helper's assertion `not the journal of one Session` and passes after it.
- [ ] AC2 Given `print_temporary_root_without_temp_or_tmp_is_temp_in_systemroot_then_windir` run three times in a row with the rest of the print suite, then it passes each time. Verify: `./tools/test/test.ps1 --test print` run three times, as `CONTRIBUTING.md` says tests are run.
- [ ] AC3 The ledger row of R17 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The test helpers of the print integration suite and the temporary-root tests that use them. The test of the variable order (`print_temporary_root_follows_ryuzi_tmpdir_then_temp_then_tmp`) stays unchanged as a guard. Any other directory the helper observes must still be empty: only the journal and its lock file are set aside.

## Scope

Owns: print/temporary-root.
Touches shared: the test helpers in `apps/cli/tests/common/mod.rs`, which other suites use.
Out of scope: the order of the temporary-directory variables, which is delivered.

## Hints (may be stale)

Both tests are in `apps/cli/tests/print.rs`; ADR 0033 covers the missing-variable case. The journal's lock file is described at the top of `crates/ryuzi-engine/src/adapters/output/journal.rs`.

## Open questions

None.
