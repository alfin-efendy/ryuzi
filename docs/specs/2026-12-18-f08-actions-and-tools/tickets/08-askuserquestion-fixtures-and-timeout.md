---
id: f08-actions-and-tools/08
type: story
title: "AskUserQuestion matches its recordings and its timeout"
status: ready-for-agent
blocked_by: []
covers: [R20]
areas: [tools/ask-user-question]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: AskUserQuestion matches its recordings and its timeout

## Outcome

The question dialog matches the four recordings that no test compares yet, and `askUserQuestionTimeout` and the question variables act as recorded. Demo path: answer a question with digits, with Other, with the editor and by stopping it, and compare each grid with its recording.

## Why

`fixtures/authorization/ask-user-question-digits-120x40.json`, `fixtures/authorization/ask-user-question-edit-ctrlg-120x40.json`, `fixtures/authorization/ask-user-question-other-navigation-120x40.json` and `fixtures/authorization/ask-user-question-stopped-120x40.json` are compared by no test. Spec: f08-actions-and-tools R20.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given each of the four fixtures, when its keys are sent, then the cell grid and the returned answers equal the recording. Verify: a test at the shell seam compares each fixture.
- [ ] AC2 The reference's `askUserQuestionTimeout` and the question variables is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC3 Given the timeout or a question variable, then the dialog and the result equal the recording. Verify: a test at the shell seam compares the fixtures.
- [ ] AC4 The ledger row of R20 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: tools/ask-user-question.
Touches shared: none.
Out of scope: the keys that drive the dialog (F02).

## Open questions

None.
