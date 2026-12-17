---
id: f13-host-handoff/06
type: story
title: "The handle-uri option opens a terminal in the link's folder"
status: ready-for-agent
blocked_by: []
covers: [R6]
areas: [deep-link/launch]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The handle-uri option opens a terminal in the link's folder

## Outcome

`--handle-uri <uri>` parses a deep link and opens a terminal program in the link's folder, running a Session with the link's prompt filled in and not sent. Demo path: run `ryuzi --handle-uri <link>` with a stub terminal program on `PATH` and read what the stub received.

## Why

Nothing records a deep link launch, its Windows terminal choice or its errors, and Ryuzi has no `--handle-uri`. Spec: f13-host-handoff R6.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 07 builds on it):
- `launch_from_link(link) -> Result<(), LinkError>`, which opens the terminal program with the arguments of the launched Session.

## Acceptance criteria

- [ ] AC1 The reference's launch from a link, its Windows terminal choice (Windows Terminal, else PowerShell 7, else Windows PowerShell, else the Command Prompt) and its errors are recorded as fixtures with a stub terminal program, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a link with a folder and a prompt, when `--handle-uri` runs, then the terminal program is started in that folder with a Session whose prompt is filled in and not sent. Verify: a test at AS1 reads the stub's arguments and folder.
- [ ] AC3 Given each of the four terminal programs found in turn, when `--handle-uri` runs, then the first one in the recorded order is used. Verify: a test at AS1 with stubs on `PATH`.
- [ ] AC4 Given a link that cannot be parsed, or one that puts a git address into `/plugin install`, when `--handle-uri` runs, then stderr holds the recorded error and the status is 1. Verify: a test at AS1 compares stderr and the status with the fixtures.
- [ ] AC5 Given a terminal program that fails to start, when `--handle-uri` runs, then stderr holds the recorded "Couldn't open a terminal" message, the status is 1 and no Session is created. Verify: a test at AS1.
- [ ] AC6 The ledger row of R6 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes, an isolated profile and a stub terminal program on `PATH`, observed through the stub's arguments, stderr and the exit status.

## Scope

Owns: deep-link/launch.
Touches shared: the root parser (the option is found in argv before the parser runs, as the reference does).
Out of scope: the registration (05), the four launch options of the launched Session (07), the plugin install a link asks for (F10) and the draft the link fills (F02, f02/R51).

## Open questions

None.
