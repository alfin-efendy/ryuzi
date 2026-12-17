---
id: f09-settings-and-policy/05
type: story
title: "--safe-mode turns every customization source off"
status: ready-for-agent
blocked_by: []
covers: [R7]
areas: [settings/safe-mode]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: --safe-mode turns every customization source off

## Outcome

`--safe-mode` and the safe-mode variable start a Session with every customization source turned off, while managed settings still apply. Demo path: run `ryuzi -p --safe-mode` in a workspace with project instructions, skills and hooks, and compare the request with the recording.

## Why

Nothing records safe mode; Ryuzi shows `--safe-mode` in help only and reads no safe-mode variable. Spec: f09-settings-and-policy R7.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's safe mode cases (the option, the variable, and what each customization source contributes with it on) are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--safe-mode`, when a print run starts in a workspace with customizations, then the request holds none of them, as the recording says. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given the safe-mode variable, then the run behaves as with the option. Verify: a test at the print seam compares the fixture.
- [ ] AC4 The ledger row of R7 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Scope

Owns: settings/safe-mode.
Touches shared: none.
Out of scope: The sources themselves (F07, F10), and the effect on managed settings, which is measured with 26.

## Open questions

None.
