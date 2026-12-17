---
id: f06-sessions-and-history/03
type: story
title: "The shell continues and resumes as the reference does"
status: ready-for-agent
blocked_by: []
covers: [R2, R3, R10]
areas: [sessions/shell-continue-resume]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: The shell continues and resumes as the reference does

## Outcome

`ryuzi --continue --model <m>` opens the newest Session on that Model, an unknown `--resume` ID is refused as recorded, and the second-writer refusal of the shell follows the recording in its order against the trust dialog. Demo path: run each launch in a pseudo-console and compare with its fixture.

## Why

The shell ends `--continue` with other launch options in `ryuzi: unsupported invocation`, compares no unknown `--resume` ID, and reads its refusal of a second writer from code only. Spec: f06-sessions-and-history R2, R3, R10.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's shell behaviour for `--continue` with `--model`, for `--resume` of an unknown ID (`tests/fixtures/sessions/tty-resume-unknown-id-120x40.json`) and for a second writer of a Session, with the trust dialog before and after, is recorded, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a Session in the working directory, when the shell launches with `--continue` and other launch options, then the newest Session opens on the named Model and the grid equals the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given an unknown ID, when the shell launches with `--resume <id>`, then the grid, the exit status and the absence of any request equal the recording. Verify: a test at the shell seam compares `tests/fixtures/sessions/tty-resume-unknown-id-120x40.json`.
- [ ] AC4 Given a Session another live process owns, when the shell launches with `--continue` or `--resume`, then the refusal and its order against the trust dialog equal the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC5 The ledger rows of R2, R3, R10 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/shell-continue-resume.
Touches shared: the launch parser (F01) and the trust dialog (F09).
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
