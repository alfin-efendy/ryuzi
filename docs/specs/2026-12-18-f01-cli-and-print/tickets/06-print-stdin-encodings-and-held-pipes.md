---
id: f01-cli-and-print/06
type: story
title: "Print reads odd and held stdin as recorded"
status: ready-for-agent
blocked_by: []
covers: [R15, R16]
areas: [print/stdin]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: Print reads odd and held stdin as recorded

## Outcome

Input that is not valid UTF-8, unreadable or terminal stdin, and a stdin pipe held open with no data reach the Provider, or end the run, as the reference does. Demo path: run `ryuzi -p` with a held-open pipe and read the warning after 3 seconds.

## Why

Four fixtures are compared by no test, and Ryuzi writes no warning for a held pipe. Spec: f01-cli-and-print R15, R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 25 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/non-utf8-input.json`, when each recorded input (cut sequences, Latin-1, a byte order mark, UTF-16LE, lone surrogates) is piped to `-p`, then the prompt block the Provider receives equals the recording. Verify: a test at the executable seam compares the fixture against the mock Provider.
- [ ] AC2 Given `tests/fixtures/print/unreadable-or-terminal-stdin.json`, when each recorded stdin runs, then stdout, stderr and the exit status equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given `tests/fixtures/cli/prompt-argument-with-held-stdin.json` and `tests/fixtures/print/argv-refusals-with-held-stdin.json`, when each recorded invocation runs with stdin held open, then stdout, stderr and the exit status equal the recording, and the argv refusals come before stdin is read. Verify: a test at the executable seam compares both fixtures.
- [ ] AC4 Given a stdin pipe held open with no data, when `-p` runs without a prompt argument, then stderr carries the warning the recordings hold after 3 seconds and the run proceeds without stdin as recorded. Verify: a test at the executable seam with a held pipe.
- [ ] AC5 The ledger rows of R15 and R16 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider.

## Scope

Owns: print/stdin.
Touches shared: none.
Out of scope: empty, whitespace-only and oversized input (05).

## Hints (may be stale)

The reference writes the warning as "no stdin data received in 3s, proceeding without it" in chunk-gaks3nmw.js.

## Open questions

None.
