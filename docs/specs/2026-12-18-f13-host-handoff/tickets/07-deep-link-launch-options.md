---
id: f13-host-handoff/07
type: story
title: "A Session launched from a deep link takes the four launch options"
status: ready-for-agent
blocked_by: [06]
covers: [R7]
areas: [deep-link/launch-options]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: A Session launched from a deep link takes the four launch options

## Outcome

`--deep-link-origin`, `--deep-link-repo`, `--deep-link-last-fetch` and `--deep-link-cwd-b64` change the launched Session as the reference's do. Demo path: start a Session with each option and compare what it shows and records with the recording.

## Why

Nothing records what the four options change in the launched Session, and Ryuzi lists them as hidden options without an effect. Spec: f13-host-handoff R7.

## Interfaces

Consumes (exists at this ticket's base):
- `launch_from_link(link) -> Result<(), LinkError>` (from 06)
Produces (exact, because no ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's Session with each of the four options is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--deep-link-origin`, `--deep-link-repo` and `--deep-link-last-fetch`, when a Session starts with them, then it marks its origin, the repository named and the time of the last fetch as recorded. Verify: a test at AS1 compares the Session's observable output with the fixtures.
- [ ] AC3 Given `--deep-link-cwd-b64` holding a base64 folder, when a Session starts, then its working folder is that folder, and an invalid value gives the recorded result. Verify: a test at AS1.
- [ ] AC4 The launch of 06 passes the options the link needs to the Session it opens. Verify: a test at AS1 reads the stub terminal program's arguments.
- [ ] AC5 The ledger row of R7 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes, an isolated profile and a stub terminal program on `PATH`.

## Scope

Owns: deep-link/launch-options.
Touches shared: the hidden options of the root parser (four entries, parsed by f01/R9).
Out of scope: the launch itself (06) and the registration (05).

## Open questions

None.
