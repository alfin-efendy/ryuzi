---
id: f06-sessions-and-history/16
type: story
title: "/recap and /insights, and the away recap"
status: ready-for-agent
blocked_by: []
covers: [R30, R38]
areas: [sessions/recap-insights]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: /recap and /insights, and the away recap

## Outcome

`/recap` writes a one-line recap, the away recap follows `awaySummaryEnabled` and `CLAUDE_CODE_ENABLE_AWAY_SUMMARY` after 5 or more minutes away, and `/insights` generates its report. Demo path: run each and compare with the recordings.

## Why

Nothing records `/recap`, the away recap or `/insights`, and Ryuzi lists both commands and does nothing on Enter. Spec: f06-sessions-and-history R30, R38.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/recap`, the away recap with each setting and `/insights` are recorded as fixtures. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a Session, when `/recap` runs or the user returns after 5 minutes, then the helper request, the line shown and the settings' effect equal the recordings. Verify: a test at the shell seam compares the fixtures.
- [ ] AC3 Given Sessions in the project, when `/insights` runs, then the request and the report equal the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 The ledger rows of R30, R38 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/recap-insights.
Touches shared: the helper request path (F05).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
