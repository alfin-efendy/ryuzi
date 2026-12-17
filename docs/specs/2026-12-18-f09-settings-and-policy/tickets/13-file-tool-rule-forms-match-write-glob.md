---
id: f09-settings-and-policy/13
type: story
title: "File-tool rule forms match Write, Glob and Grep as recorded"
status: ready-for-agent
blocked_by: []
covers: [R17]
areas: [permissions/rules-files]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 13: File-tool rule forms match Write, Glob and Grep as recorded

## Outcome

Edit rules decide Write, Read rules decide Glob and Grep, and a read-denied folder is left out of search results as the recording shows. Demo path: run each case of the fixture in print mode and compare the decision and the results.

## Why

The Write, Glob and Grep cases of `permission-rule-forms-more-print.json` are compared by no test. Spec: f09-settings-and-policy R17.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given each Write, Glob and Grep case of `tests/fixtures/settings/permission-rule-forms-more-print.json`, when a print run calls the tool, then the decision and the result equal the recording. Verify: a test at the print seam compares the fixture.
- [ ] AC2 The ledger row of R17 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: permissions/rules-files.
Touches shared: none.
Out of scope: The Bash cases (12).

## Open questions

None.
