---
id: f10-extensions-and-hooks/12
type: story
title: "Configuration, instruction, directory and display hooks run"
status: ready-for-agent
blocked_by: []
covers: [R19, R20]
areas: [hooks/environment-events]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: Configuration, instruction, directory and display hooks run

## Outcome

ConfigChange, InstructionsLoaded, CwdChanged, FileChanged and DirectoryAdded run on their changes, and MessageDisplay runs while an assistant message is shown. Demo path: edit a settings file in a running shell and read the ConfigChange hook log.

## Why

Nothing records the six events and Ryuzi runs none of them. Spec: f10-extensions-and-hooks R19, R20.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for ConfigChange, InstructionsLoaded, CwdChanged, FileChanged, DirectoryAdded and MessageDisplay is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a change to a settings file, an instruction file, the working directory, a watched file and an added directory, then each of the five events runs with the recorded stdin. Verify: a test per event compares its fixture.
- [ ] AC3 Given an assistant message, then MessageDisplay runs while its text is displayed as recorded. Verify: a test at AS2 compares the fixture.
- [ ] AC4 The ledger rows of R19, R20 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec, with a temporary profile and workspace for the file changes.

## Scope

Owns: hooks/environment-events.
Touches shared: none.
Out of scope: The watching and loading of those files (F09, F07).

## Open questions

None.
