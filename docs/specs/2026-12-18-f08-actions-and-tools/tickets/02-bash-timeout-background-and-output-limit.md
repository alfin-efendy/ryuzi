---
id: f08-actions-and-tools/02
type: story
title: "Bash timeouts, background moves and the output limit follow the reference"
status: ready-for-agent
blocked_by: []
covers: [R2, R3, R4]
areas: [bash/process-control]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Bash timeouts, background moves and the output limit follow the reference

## Outcome

A Bash command that reaches its timeout is ended or moved to the background where the reference moves it, output over the limit is saved and previewed with the limit the reference reads, and a command moved to the background gets the background timeout. Demo path: run a slow command, a command with long output and a backgrounded command in a print run and compare each with its recording.

## Why

The moment of the move to the background, `BASH_MAX_OUTPUT_LENGTH`, `bashOutputMaxChars` and `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` are neither read nor measured. Spec: f08-actions-and-tools R2, R3, R4.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's Bash timeout move to the background, its output limit variables and its background timeout variable is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a command that reaches its timeout under the conditions where the reference moves it to the background, when the print run decides it, then the result and the process state equal the recording. Verify: a test at the print seam compares the fixture.
- [ ] AC3 Given `BASH_MAX_OUTPUT_LENGTH` or `bashOutputMaxChars` and a successful command whose output is over the limit, then the limit is clamped to 4000 to 128000 and the preview and the saved file equal the recording. Verify: a test at the print seam compares the fixture.
- [ ] AC4 Given `BASH_DEFAULT_BACKGROUND_TIMEOUT_MS` and a command moved to the background, then it ends at that limit as recorded. Verify: a test at the print seam compares the fixture.
- [ ] AC5 The ledger rows of R2, R3, R4 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: bash/process-control.
Touches shared: none.
Out of scope: the shell variables (03), the diff of a command's files (04) and sandboxing (19).

## Open questions

None.
