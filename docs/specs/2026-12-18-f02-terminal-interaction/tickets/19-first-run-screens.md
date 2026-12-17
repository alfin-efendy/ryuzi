---
id: f02-terminal-interaction/19
type: story
title: "A first launch shows the theme picker and the other first-run screens"
status: ready-for-agent
blocked_by: [17]
covers: [R1, R73]
areas: [terminal/first-run]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: A first launch shows the theme picker and the other first-run screens

## Outcome

A first launch shows the theme picker first, then the other first-run screens; a relaunch in an accepted workspace opens on the composer frame with no first-run screen. Demo path: Start in an empty profile, and then again in the accepted workspace, and compare each frame with its recording.

## Why

R1 is measured: Ryuzi shows no first-run screens (`apps/cli/tests/terminal_shell.rs` pins a profile without onboarding as unsupported), and no test compares the relaunch. The trust dialog is F09's. Spec: f02-terminal-interaction R1, R73.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 17 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R1: A first launch shows the theme picker first, then the other first-run screens; a relaunch in an accepted workspace opens on the composer frame with no first-run screen. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R1 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC3 R73: `/powerup` teaches the product's features in short lessons, and `CLAUDE_CODE_POWERUP_ONBOARDING` (`banner` or `step`) offers them after onboarding. Verify: a test at the family's acceptance seam compares a new recording of the reference, and the ledger row of R73 names that test as its proof.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: terminal/first-run.
Touches shared: none.
Out of scope: The trust dialog and the settings dialogs (F09).

## Open questions

None.
