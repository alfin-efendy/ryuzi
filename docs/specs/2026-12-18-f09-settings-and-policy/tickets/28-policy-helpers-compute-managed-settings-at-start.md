---
id: f09-settings-and-policy/28
type: story
title: "Policy helpers compute managed settings at start-up"
status: draft
blocked_by: [26]
covers: [R29]
areas: [managed/policy-helpers]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Policy helpers compute managed settings at start-up

## Outcome

`policyHelper` and `policyHelpers` run an executable that computes managed settings at start-up, honoured only from an administrator's source. Demo path: configure a helper in a managed and in a user file and compare which one runs.

## Why

Nothing records a policy helper, and Ryuzi runs none. Spec: f09-settings-and-policy R29. The measurement waits for a disposable machine (product-parity/D35), so this ticket stays `draft`.

## Interfaces

Consumes (exists at this ticket's base):
- The behaviour that ticket 26 builds (from 26).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's policy helper keys, what the helper receives and returns, and the sources that may name one are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a helper named in a managed source, then it runs and its settings apply; named in another source, then it does not run, as the recording says. Verify: a test at the print seam compares the fixture.
- [ ] AC3 The ledger row of R29 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: managed/policy-helpers.
Touches shared: none.
Out of scope: The files themselves (26).

## Open questions

- A disposable machine for the measurement (product-parity/D35).
