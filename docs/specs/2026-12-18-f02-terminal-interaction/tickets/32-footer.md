---
id: f02-terminal-interaction/32
type: story
title: "The footer shows the mode row, the badges and its items"
status: ready-for-agent
blocked_by: [04]
covers: [R30]
areas: [screen/footer]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: The footer shows the mode row, the badges and its items

## Outcome

The footer shows the mode row and `? for shortcuts`, opens the shortcuts panel on `?` in an empty draft, shows the badges that `footerLinksRegexes` match, and lets the user move to and open its items. Demo path: Press `?` in an empty draft, set `footerLinksRegexes`, and move to and open a footer item.

## Why

R30 is partial: the footer badges, the Footer context's keys and the footer variables are not built. Spec: f02-terminal-interaction R30.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 04 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R30: The footer shows the mode row and `? for shortcuts`, opens the shortcuts panel on `?` in an empty draft, shows the badges that `footerLinksRegexes` match, and lets the user move to and open its items. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R30 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: screen/footer.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
