---
id: f09-settings-and-policy/10
type: story
title: "The first submission lists the local settings file in the git excludes file"
status: ready-for-agent
blocked_by: []
covers: [R14]
areas: [settings/git-ignore]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: The first submission lists the local settings file in the git excludes file

## Outcome

The first submission in a trusted repository with a valid, untracked local settings file appends the rule to the git excludes file and draws what the recording shows. Demo path: submit a first prompt in such a repository and compare the frame and the excludes file with the recording.

## Why

`tests/fixtures/settings/local-settings-git-ignore-first-submission-120x40.json` is compared by no test. Spec: f09-settings-and-policy R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a valid, untracked local file in a trusted repository, when the first prompt is submitted, then each frame and the excludes file equal the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC2 The ledger row of R14 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out.

## Scope

Owns: settings/git-ignore.
Touches shared: none.
Out of scope: The print-mode case, which the existing test holds.

## Open questions

None.
