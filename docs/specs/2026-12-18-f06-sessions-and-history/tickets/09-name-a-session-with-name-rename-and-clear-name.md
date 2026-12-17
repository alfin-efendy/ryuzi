---
id: f06-sessions-and-history/09
type: story
title: "Name a Session with --name, /rename and /clear <name>"
status: ready-for-agent
blocked_by: []
covers: [R17, R18]
areas: [sessions/names]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: Name a Session with --name, /rename and /clear <name>

## Outcome

The shell names a Session by `--name`, `/rename` (alias `/name`) and `/clear <name>`, shows the name in the prompt box, the picker and the terminal title, and honours `terminalTitleFromRename`. Demo path: launch with `-n x`, run `/rename y` and `/clear z`, and compare with the recordings.

## Why

`--name` in the shell, `/rename`, the terminal title and `terminalTitleFromRename` are not built, `/rename` does nothing on Enter, and `/clear <name>` is ignored. R18 deviates by ADR 0027. Spec: f06-sessions-and-history R17, R18.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `--name`, `/rename`, `/name`, the terminal title with `terminalTitleFromRename` true and false, and `/clear <name>` are recorded as fixtures. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--name <name>` or `/rename <name>`, when the Session is named, then the prompt box, the picker, the terminal title and the line `Session renamed to: <name>` equal the recordings. Verify: a test at the shell seam compares the fixtures.
- [ ] AC3 Given `terminalTitleFromRename` false, when `/rename` runs, then the terminal title is unchanged as recorded. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 Given `/clear <name>`, when it runs, then the new Session has the name, the old Session stays for `/resume`, and the grid equals the recording (ADR 0027 allowed). Verify: a test at the shell seam compares the fixture.
- [ ] AC5 The ledger rows of R17, R18 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/names.
Touches shared: the terminal title writer (F02).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
