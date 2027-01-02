---
id: mods/43
type: task
title: "Every part of the contract has its test, and the bounds hold"
status: ready-for-agent
blocked_by: [12, 17, 18, 19, 21, 22, 25, 29, 30, 34, 40]
covers: [SC3, SC5, R20, R36]
areas: [mods/contract-check]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: Every part of the contract has its test, and the bounds hold

## Outcome

No name of the contract is left without a test that sees its effect, and the two promises on speed and size are measured. Demo path: none for a user. A reviewer runs the test that compares the contract with the coverage list, and reads the measured figures in the pull request.

## Why

It closes the contract before the published mods are tried, and finds what the single tickets left open. Spec: mods SC3, SC5, R36, R20, Testing decisions.

## Interfaces

Consumes (exists at this ticket's base):
- the coverage list in the test folder (from 02)
- the table of names, with its blocks of lines (from 02)
- the text form of a tree (from 40)
Produces (exact, because 44 and 45 build on it):
- a table of names without an entry that is not yet built

## Acceptance criteria

- [ ] AC1 Given the contract, then each member, event field, answer and element prop has an entry in the coverage list whose test observes its effect. Where the contract says that a part has no effect, the test observes that the mod runs on. Verify: the test of 02, which now fails for any name that is not built or has no entry.
- [ ] AC2 Given a mod that loops without end and another mod with a pane that counts seconds, then a typed letter appears within 100 ms, the count goes on, and after 5 seconds the dim line says that the looping mod was switched off. Verify: a test at AS2 with the real bounds, run by hand, with its output in the pull request.
- [ ] AC3 Given the release executable for Windows of this ticket and that of the commit before 01, both built on one PC in the same way, then the difference is at most 5 MB. Verify: both sizes and the commands in the pull request.
- [ ] AC4 Given the list of missing parts for a mod that names every part of the contract, then it is empty. Verify: a test at the scan's interface.
- [ ] AC5 Given the exact types of 2.1.358 and Ryuzi's own test mods, then the mods pass a type check against both those types and the contract. Verify: run by hand with the types outside the repository, with the command in the pull request.

## Test seam

The comparison of the contract, the table and the list as a unit. AS2 of the root spec for AC2.

## Edge cases to pin

- A name that stands in the contract only as a field of an answer, such as `isReadOnly`.
- A part that only 41 brings, such as the reason `unload`. Its entry names that ticket until it is done, and the test allows no other such entry.

## Scope

Owns: mods/contract-check.
Touches shared: the table of names and the coverage list.
Out of scope: a new member of `$`.

## Open questions

None.
