---
id: f06-sessions-and-history/02
type: story
title: "Print journal layouts and torn records match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R1, R9]
areas: [sessions/print-journal]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Print journal layouts and torn records match their fixtures

## Outcome

The print journal of a long workspace path, its create record layouts and the five torn-record variants equal the recordings. Demo path: run print in a workspace whose path is over 200 characters, then reopen five cut journals, and compare each with its fixture.

## Why

The cut project key of a long workspace path, the record layouts and retries, and four of the five torn-record variants are compared by no test. Spec: f06-sessions-and-history R1, R9.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference creates a Session in a workspace path over 200 characters and its create-record layouts are recorded as `tests/fixtures/sessions/print-long-project-key.json` and `tests/fixtures/sessions/print-create-record-layouts.json`, and the five torn-record variants as `tests/fixtures/sessions/print-torn-record-variants.json`, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the long-path recording, when print creates a Session there, then the project folder name and the record layouts equal it. Verify: a test at the executable seam compares the fixtures.
- [ ] AC3 Given a journal cut as each of the five variants, when `-c -p` reopens it, then stdout, stderr, exit status and the journal equal the recording for that variant. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The ledger rows of R1, R9 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the Session journal, against the mock Provider.

## Scope

Owns: sessions/print-journal.
Touches shared: the journal writer and reader.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
