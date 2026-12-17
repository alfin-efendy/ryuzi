---
id: f09-settings-and-policy/11
type: story
title: "A settings deny and an ask rule decide a call as recorded"
status: ready-for-agent
blocked_by: []
covers: [R15, R19]
areas: [permissions/rules-decision]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: A settings deny and an ask rule decide a call as recorded

## Outcome

Rules of every source decide a call in both directions, and a settings deny beats a command-line allow. Demo path: run the cases of the two fixtures in print mode and in the shell, and compare the results.

## Why

`permission-ask-rules-modes-120x40-and-print.json` and the deny-against-`--allowedTools` case of `permission-rule-forms-more-print.json` are compared by no test. Spec: f09-settings-and-policy R15, R19.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given allow, ask and deny rules in several sources and modes, when a call runs in print mode and in the shell, then each decision equals `tests/fixtures/settings/permission-ask-rules-modes-120x40-and-print.json`. Verify: a test at each seam compares the fixture.
- [ ] AC2 Given a settings deny and a `--allowedTools` allow of the same call, then the call is denied as `tests/fixtures/settings/permission-rule-forms-more-print.json` records. Verify: a test at the print seam compares the fixture.
- [ ] AC3 The ledger rows of R15, R19 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Scope

Owns: permissions/rules-decision.
Touches shared: none.
Out of scope: The rule forms (12, 13).

## Open questions

None.
