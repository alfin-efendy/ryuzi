---
id: f09-settings-and-policy/15
type: story
title: "A permission message names the allow rule and honours the hide variable"
status: ready-for-agent
blocked_by: []
covers: [R21]
areas: [permissions/hint]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: A permission message names the allow rule and honours the hide variable

## Outcome

A message that asks for permission names the allow rule to add to the local settings file, unless the hide-settings-hint variable is set. Demo path: trigger a prompt with and without the variable and compare the messages with the recording.

## Why

No fixture records the hint, and Ryuzi writes none and reads no variable to hide it. Spec: f09-settings-and-policy R21.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's allow-rule hints in permission messages, with and without the hide variable are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a call that asks, when the message is written, then it names the rule as the recording says, and with the variable set it names none. Verify: a test at each seam compares the fixture.
- [ ] AC3 The ledger row of R21 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Scope

Owns: permissions/hint.
Touches shared: none.
Out of scope: The prompts themselves (F08).

## Open questions

None.
