---
id: f09-settings-and-policy/12
type: story
title: "Bash rule forms match compound commands, pipes, $( ) and wildcards as recorded"
status: ready-for-agent
blocked_by: []
covers: [R16]
areas: [permissions/rules-bash]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: Bash rule forms match compound commands, pipes, $( ) and wildcards as recorded

## Outcome

Bash rules match compound commands (every part must be allowed), pipes, `$( )` (never allowed by a rule) and wildcards as the recording shows. Demo path: run each case of the fixture in print mode and compare the decision.

## Why

The compound, pipe, `$( )` and wildcard cases of `permission-rule-forms-more-print.json` are compared by no test. Spec: f09-settings-and-policy R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given each Bash case of `tests/fixtures/settings/permission-rule-forms-more-print.json`, when a print run calls Bash, then the decision and the result equal the recording. Verify: a test at the print seam compares the fixture.
- [ ] AC2 The ledger row of R16 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: permissions/rules-bash.
Touches shared: none.
Out of scope: The prompt that asks (F08).

## Open questions

None.
