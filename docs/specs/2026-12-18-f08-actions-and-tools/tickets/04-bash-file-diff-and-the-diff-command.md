---
id: f08-actions-and-tools/04
type: story
title: "The Bash file diff and /diff show what the reference shows"
status: ready-for-agent
blocked_by: []
covers: [R6, R44]
areas: [diffs]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: The Bash file diff and /diff show what the reference shows

## Outcome

With `bashEditDiffEnabled` or `CLAUDE_CODE_BASH_EDIT_DIFF` the Bash tool shows a diff of the files a command changed, and `/diff` shows the uncommitted changes and the diff of each Turn. Demo path: run a command that edits a file with the setting on, then run `/diff`, and compare each screen with its recording.

## Why

Nothing records either diff, and Ryuzi shows none and has no `/diff` command. Spec: f08-actions-and-tools R6, R44.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's Bash file diff, `/diff` inline and in a panel, and `CLAUDE_CODE_DIFF_COPY_ROOT` is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the setting or the variable and a command that changes a file, then the diff the Bash tool shows equals the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given uncommitted changes and two Turns that edited files, when `/diff` runs inline and in the panel, then the grid equals the recordings. Verify: a test at the shell seam compares the fixtures.
- [ ] AC4 Given `CLAUDE_CODE_DIFF_COPY_ROOT`, then the copy a diff is computed in is made under it. Verify: a test at the shell seam observes the files left on disk.
- [ ] AC5 The ledger rows of R6, R44 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: diffs.
Touches shared: the command registry (one entry).
Out of scope: the keybinding actions of the diff panel (F02) and `/rewind` (F06).

## Open questions

None.
