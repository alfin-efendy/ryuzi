---
id: f09-settings-and-policy/27
type: story
title: "Managed sources and the parent tier compose as recorded"
status: draft
blocked_by: [26]
covers: [R28]
areas: [managed/composition]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: Managed sources and the parent tier compose as recorded

## Outcome

The managed composition keys decide how managed sources and the parent tier of `--managed-settings` and `--managed-settings-in-initialize` compose. Demo path: run each combination and compare the settings applied with the recording.

## Why

Nothing records how managed sources compose; Ryuzi accepts `--managed-settings` only to turn bypass mode off and has no managed tier. Spec: f09-settings-and-policy R28. The measurement waits for a disposable machine (product-parity/D35), so this ticket stays `draft`.

## Interfaces

Consumes (exists at this ticket's base):
- The behaviour that ticket 26 builds (from 26).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's composition keys and the admin-tier union variable are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each composition value and both options, then the settings applied equal the recording. Verify: a test at the print seam compares the fixture.
- [ ] AC3 The ledger row of R28 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: managed/composition.
Touches shared: none.
Out of scope: The files themselves (26).

## Open questions

- A disposable machine for the measurement (product-parity/D35).
