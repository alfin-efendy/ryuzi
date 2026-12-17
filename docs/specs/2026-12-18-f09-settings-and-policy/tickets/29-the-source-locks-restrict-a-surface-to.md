---
id: f09-settings-and-policy/29
type: story
title: "The source locks restrict a surface to managed sources"
status: draft
blocked_by: [26]
covers: [R30]
areas: [managed/source-locks]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: The source locks restrict a surface to managed sources

## Outcome

The four source locks in managed settings lock permission rules, hooks, tool servers and customization to managed sources. Demo path: set each lock and compare which sources apply with the recording.

## Why

Nothing records the source locks, and Ryuzi reads none of them. Spec: f09-settings-and-policy R30. The measurement waits for a disposable machine (product-parity/D35), so this ticket stays `draft`.

## Interfaces

Consumes (exists at this ticket's base):
- The behaviour that ticket 26 builds (from 26).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's four source locks are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each lock in a managed file, then the surface it names reads managed sources only, as the recording says. Verify: a test at the print seam compares the fixture.
- [ ] AC3 The ledger row of R30 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: managed/source-locks.
Touches shared: none.
Out of scope: The files themselves (26).

## Open questions

- A disposable machine for the measurement (product-parity/D35).
