---
id: f15-distribution-and-support/11
type: story
title: "doctor warns when the shell is slow to start"
status: ready-for-agent
blocked_by: [02]
covers: [R27]
areas: [doctor/shell-start]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: doctor warns when the shell is slow to start

## Outcome

`ryuzi doctor` measures how long the Bash shell takes to start without its startup files, and warns when that is long. Demo path: point `RYUZI_GIT_BASH_PATH` at a stand-in that waits a second, run `ryuzi doctor` and read the warning with its `Fix:` line.

## Why

2.1.352: "Added warnings to `/doctor` and `claude doctor` when macOS's file-watching service uses too much memory or your shell is slow to start even without its startup files". The first half concerns macOS (R28). The strings of 2.1.358 hold the second: "Shell start, without startup files:", "ms (fastest of", "That command normally takes under 150 ms. Slow starts delay the commands and hooks that Claude Code runs.", and "Check again when this machine is idle. If the command is still slow, show this to your IT team. A common cause is security software that scans every new process." This is the first warning that Ryuzi's report can have. Spec: f15-distribution-and-support R27.

## Interfaces

Consumes (exists at this ticket's base):
- `report()` in `apps/cli/src/adapters/input/cli/doctor.rs` builds the report from an ordered list of sections, and a section with nothing to say is left out. (from 02)
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` (a print case with argv `doctor`), when its shell is the usual one and a stand-in that waits 50 ms, 400 ms and 2 s before it answers, then stdout is recorded, with the time at which the warning starts. Verify: the new fixture tests/fixtures/cli/doctor-slow-shell.json exists and names 2.1.358, and `make docs-check` accepts it. The cases that need a shell are marked as the header asks.
- [ ] AC2 Given a shell whose fastest start is over the recorded limit, then the report counts `1 warning found` and lists the recorded line with the measured time, and under it `Fix:` and the recorded advice, and `No installation issues found.` is gone. The exit status stays 0. Verify: a test with a stand-in shell in `apps/cli/tests/cli_doctor.rs`.
- [ ] AC3 Given a shell that starts within the limit, or none that is found, then there is no warning and the closing line stays. Verify: a test per case.
- [ ] AC4 Given a shell that does not answer, then `doctor` ends the try after the recorded time, or after 10 s when nothing is recorded, with the warning, and no process is left. Verify: a test with a stand-in that hangs looks for the process.
- [ ] AC5 The measurement runs no startup file of the person and passes no command of a project to the shell. Verify: a test with a startup file that writes a line finds none.
- [ ] AC6 The ledger row of R27 names the new fixtures and tests as proof, and what this ticket builds leaves the gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS1 of the root spec: argv, environment, pipes and a fresh profile, with a stand-in for the shell.

## Edge cases to pin

- In a folder that nobody trusted the shell is not started, as the strings of 2.1.358 say: "run claude doctor in a project folder you've trusted" to time it.
- The variable names a file that is no program.
- The times of several tries differ: the fastest counts, as the text says.

## Scope

Owns: doctor/shell-start.
Touches shared: `apps/cli/src/adapters/input/cli/doctor.rs`, which 02 and 03 change.
Out of scope: `/doctor` in the shell (R11); the warnings for macOS and for the sandbox (09).

## Open questions

None.
