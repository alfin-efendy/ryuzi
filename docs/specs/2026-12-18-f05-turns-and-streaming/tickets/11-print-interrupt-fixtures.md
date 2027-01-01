---
id: f05-turns-and-streaming/11
type: story
title: "Print interrupts before the first event, in a retry wait and in a tool call match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R16]
areas: [turn/print-interrupt]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: Print interrupts before the first event, in a retry wait and in a tool call match their fixtures

## Outcome

Ctrl+C in print mode before the first delta, during a retry wait and during a tool call ends the Turn as the recordings show, in text and in json. Demo path: run the new test of `tests/fixtures/print/ctrl-c-on-console.json` and see each recorded case pass.

## Why

The console recording and one variant are compared by no test. And a later call of the interrupted reply, whose rejection the reference writes in a `user` record of its own and counts in `num_turns`, is only journalled in Ryuzi. Spec: f05-turns-and-streaming R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/ctrl-c-on-console.json`, when Ctrl+C arrives in each of its eight variants (`print-ctrlc-retry`, `print-ctrlc-hold`, `print-ctrlc-msgstart` and `print-ctrlc-blkstart`, each in text and in json), that is during a retry wait, before the first event, after `message_start` and after the first `content_block_start`, then the output, the requests sent and the exit status equal the recording: one main request, exit status 0, the single notice `API overloaded · retrying in 8s · attempt 1 of 10` in the retry text variant and none in the others, and in the json variants the recorded `result` keys (`type`, `subtype`, `terminal_reason`, `is_error`, `num_turns`, `total_cost_usd`). Verify: a test on a pseudo console compares the fixture.
- [ ] AC2 Given the `during-tool-call` variant of `tests/fixtures/print/interrupt-text-output.json`, when Ctrl+C arrives while a Bash `ping` tool runs, then stdout is `Execution error` with no LF, stderr is empty, one request is sent, the tool result is not sent, and the exit status is 0. Verify: a test on a pseudo console compares the fixture.
- [ ] AC3 Given the cases `http-two` and `stdio-two` of `tests/fixtures/print/interrupt-during-mcp-call.json`, when Ctrl+C arrives while the first of two calls runs, then stream-json writes a `user` record for each of the two calls, the second with the rejection of a call that did not start, `num_turns` counts as recorded, and the next run with `-c` sends one result for each call. The text of the first call is the one that 13 records for a call that had started. Verify: a test at the executable seam compares both cases.
- [ ] AC4 The ledger row of R16 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The Ctrl+C is sent on a pseudo console.

## Scope

Owns: turn/print-interrupt.
Touches shared: none.
Out of scope: the partial-messages record (f01/R24, delivered, which `apps/cli/tests/stream_json.rs::partial_messages_close_an_interrupted_stream_as_recorded` compares) and the interactive Esc (12, 13).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/print_interrupt.rs`.

## Open questions

None.
