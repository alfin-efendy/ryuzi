---
id: f05-turns-and-streaming/06
type: story
title: "The no-visible-output and output-limit follow-ups match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R7, R8]
areas: [turn/follow-up]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: The no-visible-output and output-limit follow-ups match their fixtures

## Outcome

A first reply with a whitespace-only block, or a Turn reopened after a tool, gets the one follow-up that the recordings show. A reply stopped at the output limit gets the recorded reminder, and `CLAUDE_CODE_MAX_OUTPUT_TOKENS` sets the output limit and its message. Demo path: run the new tests of the fixtures and see each recorded request pass.

## Why

Four fixtures are compared by no test, and Ryuzi sends a fixed output limit. Spec: f05-turns-and-streaming R7, R8.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/whitespace-block-beside-text.json`, when the recorded reply runs, then the requests and the output equal the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/terminal/whitespace-block-beside-text-120x40.json` and `tests/fixtures/terminal/empty-after-tool-reopen-120x40.json`, when each recorded Turn runs, then the frames equal the recordings. Verify: a test at the interactive seam compares both fixtures.
- [ ] AC3 Given `tests/fixtures/print/max-tokens-follow-up-lf.json`, when a reply stops at the output limit, then the follow-up request carries the recorded reminder and the output equals the recording. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 The reference's behaviour for `CLAUDE_CODE_MAX_OUTPUT_TOKENS` set to a value, to a value above the Model's limit and to an invalid value, with the output limit of the request and the message that names it is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC5 Given each recorded value of `CLAUDE_CODE_MAX_OUTPUT_TOKENS`, then the request's output limit and the message equal the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC6 The ledger rows of R7 and R8 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/follow-up.
Touches shared: the request builder (the output limit).
Out of scope: the stop reasons that need no follow-up, and the shape of the records (F01).

## Hints (may be stale)

The existing tests are `crates/ryuzi-engine/src/domain/turn.rs::a_first_reply_without_visible_text_is_followed_up_by_its_stop_reason` and `apps/cli/tests/stream_json.rs::a_reply_with_no_visible_output_is_followed_up_once`.

## Open questions

None.
