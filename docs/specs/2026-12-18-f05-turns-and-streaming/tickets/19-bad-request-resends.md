---
id: f05-turns-and-streaming/19
type: story
title: "A 400 is sent again as the reference resends it"
status: ready-for-agent
blocked_by: []
covers: [R29]
areas: [turn/bad-request]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: A 400 is sent again as the reference resends it

## Outcome

A 400 on the main request is sent again without beta features, and without earlier thinking where the reference drops it, before the Turn ends with the 400 message. `CLAUDE_CODE_DISABLE_REPLAYED_THINKING_PROBE` turns the resend without thinking off. Demo path: run the new tests and see each recorded request sequence pass.

## Why

Two fixtures are compared by no test, and Ryuzi does not read the variable. Spec: f05-turns-and-streaming R29.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/bad-request-output.json`, when the Provider answers 400, then the resends and the output equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/terminal/error-400-120x40.json`, when a 400 is answered and recovered, then the resends without beta features and the frames equal the recording. Verify: a test at the interactive seam compares the fixture.
- [ ] AC3 The reference's behaviour for `CLAUDE_CODE_DISABLE_REPLAYED_THINKING_PROBE` set, with the requests that follow a 400 over a conversation with thinking is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given each recorded setting of the variable, then the requests sent equal the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC5 The ledger row of R29 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/bad-request.
Touches shared: the request builder (the beta list and the thinking blocks).
Out of scope: the retry waits (R22, delivered).

## Hints (may be stale)

The existing test is `apps/cli/src/adapters/input/tui/tests.rs::a_request_answered_with_400_shows_the_api_error`.

## Open questions

None.
