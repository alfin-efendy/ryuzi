---
id: f09-settings-and-policy/16
type: story
title: "A lasting choice at a prompt saves its rule as recorded"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [permissions/save-rule]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: A lasting choice at a prompt saves its rule as recorded

## Outcome

A lasting choice saves its rule to the local settings file in the recorded words, including a folder over 160 characters and a local file of another shape. Demo path: choose a lasting answer at each kind of prompt and compare the file with the recording.

## Why

The reference's rule for an outside folder over 160 characters is unmeasured, a local file whose `permissions` or `allow` has another shape is refused where the reference's behaviour is unmeasured, and so is its key order after a save. Spec: f09-settings-and-policy R22.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's the folder rule over 160 characters, a local file whose `permissions` or `allow` has another shape, and the key order after a save are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each case, when a lasting choice is made, then the file written equals the recording. Verify: a test at the file seam compares the fixture.
- [ ] AC3 The ledger row of R22 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Scope

Owns: permissions/save-rule.
Touches shared: none.
Out of scope: The panel's adds (18).

## Open questions

None.
