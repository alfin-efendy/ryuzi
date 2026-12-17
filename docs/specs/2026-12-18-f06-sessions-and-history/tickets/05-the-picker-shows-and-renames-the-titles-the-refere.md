---
id: f06-sessions-and-history/05
type: story
title: "The picker shows and renames the titles the reference shows"
status: ready-for-agent
blocked_by: []
covers: [R4, R16]
areas: [sessions/picker-titles]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: The picker shows and renames the titles the reference shows

## Outcome

The picker shows explicit and AI titles as recorded, renames a Session in place, and Ryuzi stores the AI title of a valid JSON reply from its helper request. Demo path: submit a prompt, open `/resume` and compare with `tests/fixtures/sessions/picker-title-sources-120x40.json`.

## Why

Renaming in the picker and the titles it shows are compared by no test, and nothing shows that Ryuzi stores an AI title from a valid JSON reply. R16 deviates by ADR 0007. Spec: f06-sessions-and-history R4, R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's title sources in the picker (`tests/fixtures/sessions/picker-title-sources-120x40.json`) and the valid JSON title reply (`tests/fixtures/sessions/title-reply-json-120x40.json`, `tests/fixtures/sessions/print-title-and-persistence.json`) exist. Verify: manual: the fixtures exist and name the reference build.
- [ ] AC2 Given a Session with an explicit title and one with an AI title, when the picker opens and one row is renamed, then the grid equals the recording. Verify: a test at the shell seam compares `tests/fixtures/sessions/picker-title-sources-120x40.json`.
- [ ] AC3 Given a helper reply that is valid JSON with a title, when the first prompt is submitted, then the title is stored in the journal and shown in the picker, as ADR 0007 allows. Verify: a test at the shell seam compares `tests/fixtures/sessions/title-reply-json-120x40.json` after the substitutions of ADR 0007.
- [ ] AC4 The ledger rows of R4, R16 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/picker-titles.
Touches shared: the helper request path (F05).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
