---
id: f08-actions-and-tools/17
type: story
title: "Pending prompts, sub-agent calls and the waiting notice match the reference"
status: ready-for-agent
blocked_by: []
covers: [R38, R41, R42]
areas: [permission/pending]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: Pending prompts, sub-agent calls and the waiting notice match the reference

## Outcome

Several pending calls are answered one prompt at a time, a sub-agent's calls are decided by the launching Session's mode and prompts, and a waiting prompt shows "Waiting for permission…", the reminder and the dialog timeout. Demo path: queue several calls and a sub-agent's Bash and Write calls and compare each grid with its recording.

## Why

`tests/fixtures/authorization/batch-no-escape-120x40.json`, `tests/fixtures/authorization/batch-running-interrupt-120x40.json`, `tests/fixtures/authorization/keys-before-question-120x40.json`, `tests/fixtures/authorization/question-with-dialog-120x40.json`, `tests/fixtures/authorization/max-tokens-tool-120x40.json`, `tests/fixtures/authorization/subagent-bash-prompt-120x40.json` and `tests/fixtures/authorization/subagent-write-modes-120x40.json` are compared by no test, and nothing records the waiting frame. Spec: f08-actions-and-tools R38, R41, R42.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given each of the five recordings of pending calls, when its keys are sent, then the cell grid and the journal equal the recording. Verify: a test at the shell seam compares each fixture.
- [ ] AC2 Given `tests/fixtures/authorization/subagent-bash-prompt-120x40.json` and `tests/fixtures/authorization/subagent-write-modes-120x40.json`, then the sub-agent's calls are decided and prompted as recorded. Verify: a test at the shell seam compares each fixture.
- [ ] AC3 The reference's waiting frame, the reminder to the Model and `CLAUDE_CODE_USER_DIALOG_TIMEOUT_MS` are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given a prompt that waits, then the screen shows "Waiting for permission…", the Model is told when the user has not heard from it in a while, and the dialog ends at the timeout, as recorded. Verify: a test at the shell seam compares the fixtures.
- [ ] AC5 The ledger rows of R38, R41, R42 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: permission/pending.
Touches shared: the sub-agent rules of F12.
Out of scope: launching a sub-agent (F12) and a prompt forwarded to a remote client (25).

## Open questions

None.
