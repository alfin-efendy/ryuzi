---
id: f10-extensions-and-hooks/07
type: story
title: "UserPromptExpansion runs and prompt hook outputs match"
status: ready-for-agent
blocked_by: []
covers: [R8]
areas: [hooks/user-prompt]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: UserPromptExpansion runs and prompt hook outputs match

## Outcome

UserPromptExpansion runs when a typed slash command expands into a prompt, and UserPromptSubmit reads the outputs its fixture records. Demo path: print `-p "/name"` with a UserPromptExpansion hook and read the hook log.

## Why

UserPromptExpansion is not run, and the fixture of the submit outputs is named by no test. Spec: f10-extensions-and-hooks R8.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for UserPromptExpansion is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a slash command that expands into a prompt, when it is submitted, then UserPromptExpansion runs with the recorded stdin before UserPromptSubmit. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `tests/fixtures/extensions/user-prompt-submit-json-outputs-print.json`, then a test names it and compares each case. Verify: `cargo test` names the fixture in the test.
- [ ] AC4 The ledger row of R8 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the hook's stdin and the requests.

## Scope

Owns: hooks/user-prompt.
Touches shared: none.
Out of scope: Running a slash command in `-p` (20).

## Open questions

None.
