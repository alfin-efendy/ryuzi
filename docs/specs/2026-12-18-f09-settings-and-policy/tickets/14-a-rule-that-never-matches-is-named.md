---
id: f09-settings-and-policy/14
type: story
title: "A rule that never matches is named at interactive start-up"
status: ready-for-agent
blocked_by: []
covers: [R20]
areas: [permissions/rules-lint]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: A rule that never matches is named at interactive start-up

## Outcome

A rule that can never match is named at start-up with the rule to use instead, and the rule form in the panel matches the recording. Demo path: start the shell with such a rule and compare the warning and the panel frames with the recordings.

## Why

Ryuzi writes no start-up warning for a rule that never matches, and `permissions-panel-rule-forms-120x40.json` is compared by no test. Spec: f09-settings-and-policy R20.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's start-up warnings for rules that never match are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a settings file with a rule that never matches, when the shell starts, then the warning names the rule and the one to use, as the recording says. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given the rule form of `/permissions`, then each refusal frame equals `fixtures/settings/permissions-panel-rule-forms-120x40.json`. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 The ledger row of R20 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out.

## Scope

Owns: permissions/rules-lint.
Touches shared: none.
Out of scope: The panel's other tabs (17, 18).

## Open questions

None.
