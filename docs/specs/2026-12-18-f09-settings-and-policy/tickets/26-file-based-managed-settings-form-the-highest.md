---
id: f09-settings-and-policy/26
type: story
title: "File-based managed settings form the highest-priority source"
status: draft
blocked_by: [03]
covers: [R3, R27]
areas: [managed/files]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: File-based managed settings form the highest-priority source

## Outcome

The managed settings file, its drop-in folder and the folder the managed-path variable names form the highest-priority source, at Ryuzi's own locations. Demo path: place a managed file and a user file that set the same key and compare the value applied with the recording.

## Why

Managed settings stay unmeasured until a disposable machine exists, and Ryuzi reads no managed settings file, folder or policy key; this also completes the last tier of the precedence of R3. Spec: f09-settings-and-policy R3, R27. The measurement waits for a disposable machine (product-parity/D35), so this ticket stays `draft`.

## Interfaces

Consumes (exists at this ticket's base):
- The behaviour that ticket 03 builds (from 03).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's managed settings file, drop-in folder, policy keys and path variable, taken on a disposable machine are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a managed file that sets a key also set in the other sources, when a print run starts, then the managed value wins, as the recording says. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given `--safe-mode` or `--restricted` and a managed file, then the managed settings still apply. Verify: a test at the print seam compares the fixture.
- [ ] AC4 The ledger rows of R3, R27 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: managed/files.
Touches shared: none.
Out of scope: Remote managed settings (R31 is withdrawn, ADR 0016).

## Open questions

- A disposable machine for the measurement (product-parity/D35).
