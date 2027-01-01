---
id: f05-turns-and-streaming/24
type: story
title: "The max-turns stream and CLAUDE_CODE_MAX_TURNS match the reference"
status: ready-for-agent
blocked_by: []
covers: [R38]
areas: [turn/max-turns]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: The max-turns stream and CLAUDE_CODE_MAX_TURNS match the reference

## Outcome

A print run that reaches the turn limit writes the recorded stream-json, and the variable sets the limit as the reference does: `CLAUDE_CODE_MAX_TURNS` in the reference, `RYUZI_MAX_TURNS` in Ryuzi (ADR 0004). Demo path: run the new tests and see the recorded stream and the variable pass.

## Why

One fixture is compared by no test, and Ryuzi does not read the variable. Spec: f05-turns-and-streaming R38.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the three variants of `tests/fixtures/print/turn-limit-stream.json`, when `-p TURN_PROMPT --output-format stream-json --verbose --model claude-opus-5-5` runs with `--max-turns -1`, `--max-turns 1` and `--max-turns 2` against a reply that asks for `Read`, then stdout holds `system/init`, the `assistant` tool use, the `user` tool result and, for `2`, a second pair, then `result/error_max_turns` with `is_error` true, `stop_reason` `tool_use`, `terminal_reason` `max_turns`, `num_turns` 2, 2 and 3, and `errors` `["Reached maximum number of turns (-1)"]`, the same text with `(1)`, and the same text with `(2)`. The runs make 1, 1 and 2 requests, stderr is empty and the exit status is 1. `--max-turns -1` is accepted, where Ryuzi refuses it today as `must be a number`. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 The reference's behaviour for `CLAUDE_CODE_MAX_TURNS` set to a value, to zero and to an invalid value, beside `--max-turns` and without it, is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The fixture records the limit that applies, the final text in text mode, the result in stream-json and the exit status. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 Given each recorded setting, when Ryuzi runs it with `RYUZI_MAX_TURNS` in place of `CLAUDE_CODE_MAX_TURNS`, then the limit that applies, the message, the number of requests and the exit status equal the recording. Verify: a test at the executable seam compares the fixtures, and none of the tests sets a `CLAUDE_CODE_` name.
- [ ] AC4 The ledger row of R38 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The recorded `proseCharacters` of the requests count the comparator's own system text and are not compared (ADR 0025). The recording sets `CLAUDE_CODE_DISABLE_CLAUDE_MDS`, which Ryuzi's tests set as `RYUZI_DISABLE_AGENTS_MDS` (ADR 0004, ADR 0026). The existing `print_max_turns_*` tests guard the limits `1`, `2` and `0` and are not edited.

## Scope

Owns: turn/max-turns.
Touches shared: the root parser (`--max-turns` takes a negative value).
Out of scope: `--max-budget-usd` (delivered) and the result subtype's shape (f01/R19).

## Hints (may be stale)

The existing tests are the `print_max_turns_*` tests in `apps/cli/tests/print.rs`. The parser keeps the limit as an unsigned number (`apps/cli/src/adapters/input/cli.rs`). The reference declares `--max-turns` as a hidden option in chunk-ht86dyvc.js. The recording harness has no system ripgrep, so a new recording uses `Read` calls, not `Glob`.

## Open questions

None.
