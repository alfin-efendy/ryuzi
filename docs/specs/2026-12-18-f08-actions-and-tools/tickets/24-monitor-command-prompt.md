---
id: f08-actions-and-tools/24
type: story
title: "The Monitor command prompt matches its recording"
status: draft
blocked_by: []
covers: [R54]
areas: [permission/monitor-prompt]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: The Monitor command prompt matches its recording

## Outcome

The Monitor tool's permission prompt shows the command to watch as a "Monitor command" and runs, refuses or saves as chosen. Demo path: none until the Monitor tool exists; then call it and compare the prompt with the recording.

## Why

`fixtures/background/bg-monitor-tty-120x40.json` records the Monitor tool without its prompt, and nothing records the prompt. Ryuzi has no Monitor tool, which is F12's. Spec: f08-actions-and-tools R54.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's "Monitor command" prompt and its choices is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the Monitor tool exists and a call needs approval, then the prompt, the run, the refusal and the saved rule equal the recording. Verify: a test at the shell seam compares the fixtures.
- [ ] AC3 The ledger row of R54 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: permission/monitor-prompt.
Touches shared: none.
Out of scope: the Monitor tool itself (F12).

## Open questions

- The Monitor tool, which F12 builds. This ticket becomes `ready-for-agent` when F12's ticket for it is done.
