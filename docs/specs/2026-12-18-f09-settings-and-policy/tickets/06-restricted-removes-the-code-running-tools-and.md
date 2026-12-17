---
id: f09-settings-and-policy/06
type: story
title: "--restricted removes the code-running tools and the file sources"
status: ready-for-agent
blocked_by: [03]
covers: [R8]
areas: [settings/restricted]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: --restricted removes the code-running tools and the file sources

## Outcome

`--restricted` and the restricted-mode variable remove the code-running tools unless `--tools` names them and ignore the user, project and local files, while `--settings` still applies. Demo path: run `ryuzi -p --restricted` and compare the tools offered and the settings applied with the recording.

## Why

Nothing records restricted mode; Ryuzi shows `--restricted` in help only and reads no restricted-mode variable. Spec: f09-settings-and-policy R8.

## Interfaces

Consumes (exists at this ticket's base):
- The behaviour that ticket 03 builds (from 03).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's restricted mode cases (the option, the variable, the tools removed, `--tools` naming one, and `--settings` with it on) are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--restricted`, when a print run starts, then the code-running tools are not offered and the three files do not apply, as the recording says. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given `--restricted` and `--tools` naming a code-running tool, then the tool is offered. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given `--restricted` and `--settings`, then the `--settings` values apply. Verify: a test at the print seam compares the fixture.
- [ ] AC5 The ledger row of R8 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: settings/restricted.
Touches shared: none.
Out of scope: Managed settings with restricted mode (26).

## Open questions

None.
