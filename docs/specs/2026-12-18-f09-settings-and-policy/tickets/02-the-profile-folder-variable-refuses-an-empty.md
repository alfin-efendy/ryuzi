---
id: f09-settings-and-policy/02
type: story
title: "The profile folder variable refuses an empty value"
status: ready-for-agent
blocked_by: []
covers: [R2]
areas: [settings/profile]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: The profile folder variable refuses an empty value

## Outcome

An empty `RYUZI_CONFIG_DIR` is refused as the reference refuses an empty `CLAUDE_CONFIG_DIR`, and a set value names the profile folder. Demo path: start a print run with the variable empty and with it set, and compare stderr, the exit status and the files with the recording.

## Why

Nothing records the refusal of an empty profile variable, and no test compares Ryuzi's handling of it. Spec: f09-settings-and-policy R2.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's handling of an empty profile variable are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an empty `RYUZI_CONFIG_DIR`, when a print run starts, then it ends as the recording says and no file is written. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given a set `RYUZI_CONFIG_DIR`, when a print run starts, then the user settings file and the state file are read from that folder. Verify: a test at the print seam observes the files read.
- [ ] AC4 The ledger row of R2 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs with pipes and a fresh profile, observed through stderr, the exit status, the request bodies and the files left on disk.

## Scope

Owns: settings/profile.
Touches shared: none.
Out of scope: The `--settings` source (03).

## Open questions

None.
