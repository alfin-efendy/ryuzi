---
id: f02-terminal-interaction/17
type: story
title: "The theme picker previews, saves and restores a theme"
status: ready-for-agent
blocked_by: []
covers: [R2]
areas: [theme/picker]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: The theme picker previews, saves and restores a theme

## Outcome

`/theme` and the `theme` setting choose one of the built-in themes (auto, dark, light, their colorblind-friendly and ANSI forms) in a picker that previews the choice, saves it on Enter and restores the prior theme on Esc. Demo path: Run `/theme`, move over a theme, press Enter and then run it again and press Esc.

## Why

R2 is measured: Ryuzi has no theme, lists `/theme` and does nothing on Enter, and does not read the `theme` setting. This ticket builds the built-in themes and the `theme` setting. Spec: f02-terminal-interaction R2.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- What tickets 18, 19 build on, as this ticket's acceptance criteria state it.

## Acceptance criteria

- [ ] AC1 R2: `/theme` and the `theme` setting choose one of the built-in themes (auto, dark, light, their colorblind-friendly and ANSI forms) in a picker that previews the choice, saves it on Enter and restores the prior theme on Esc. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R2 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: theme/picker.
Touches shared: none.
Out of scope: Custom themes and highlighting (18).

## Open questions

None.
