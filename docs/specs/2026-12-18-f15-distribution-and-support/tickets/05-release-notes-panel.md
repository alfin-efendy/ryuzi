---
id: f15-distribution-and-support/05
type: story
title: "/release-notes shows Ryuzi's release notes"
status: ready-for-agent
blocked_by: []
covers: [R19]
areas: [terminal/release-notes]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: /release-notes shows Ryuzi's release notes

## Outcome

`/release-notes` opens a panel with the release notes of Ryuzi's versions in the reference's layout, in place of the menu entry that has no panel. Demo path: type `/release-notes` in the shell.

## Why

R19 is `unmeasured`: Ryuzi lists the command and has no panel. Spec: f15-distribution-and-support R19. The text of the notes is Ryuzi's own (spec, Left to the builder).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build, when `/release-notes` runs in the shell, then the panel's frame, heading and keys are recorded as a fixture. Verify: the fixture exists and the ledger row of R19 names it.
- [ ] AC2 Given Ryuzi's shell, when `/release-notes` runs, then the panel shows Ryuzi's notes in the recorded layout and closes with the recorded key. Verify: a test in the terminal tests at AS2.
- [ ] AC3 The ledger row of R19 has the state `delivered` with the new test as proof. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: the interactive terminal driven by the test harness.

## Edge cases to pin

- A version without notes.
- Offline: the panel makes no request.

## Scope

Owns: terminal/release-notes.
Touches shared: `crates/ryuzi-engine/src/domain/command.rs`.
Out of scope: the notes' automatic display after an update (R16).

## Hints (may be stale)

The reference evidence is `chunk-apeq4vjx.js`.

## Open questions

None.
