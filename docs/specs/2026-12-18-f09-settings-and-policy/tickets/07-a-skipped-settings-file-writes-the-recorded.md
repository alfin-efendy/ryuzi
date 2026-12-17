---
id: f09-settings-and-policy/07
type: story
title: "A skipped settings file writes the recorded notice in print mode"
status: ready-for-agent
blocked_by: []
covers: [R9, R10, R11]
areas: [settings/errors]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: A skipped settings file writes the recorded notice in print mode

## Outcome

In print mode a settings file with a syntax error or a refused value is skipped whole, writes the recorded three-line notice on stderr with the schema's messages, and the run ends with exit 0. Demo path: run `ryuzi -p` with an invalid user, project and local file and compare stderr, the exit status and the files applied with the recordings.

## Why

Print mode writes no notice for a skipped file, and the four fixtures of the skipped files and the schema messages are compared by no test. Spec: f09-settings-and-policy R9, R10, R11.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the files of `tests/fixtures/settings/settings-schema-errors-print.json`, `invalid-user-settings-print.json`, `invalid-project-settings-print.json` and `invalid-local-settings-print.json`, when a print run starts, then the file is skipped whole with its `env`, the other sources apply, and stderr equals the recording. Verify: a test at the print seam compares each fixture.
- [ ] AC2 Given `--output-format json`, then stderr stays empty and the exit status is 0. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given a value the schema refuses, then each problem line names the key path and the schema's message, such as `Expected string, but received number`. Verify: a test at the print seam compares the fixture.
- [ ] AC4 The ledger rows of R9, R10, R11 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: settings/errors.
Touches shared: none.
Out of scope: The interactive dialog (08).

## Open questions

None.
