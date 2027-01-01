---
id: f05-turns-and-streaming/05
type: story
title: "CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING sets how tool input streams"
status: ready-for-agent
blocked_by: []
covers: [R6]
areas: [turn/tool-input-streaming]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING sets how tool input streams

## Outcome

`RYUZI_ENABLE_FINE_GRAINED_TOOL_STREAMING` (the reference's `CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING`, renamed by ADR 0004) sets how a reply's tool-use input streams on the Anthropic adapter, as the reference does. Demo path: run a print Turn with a tool-use reply, with and without the variable, and read the requests the mock Provider received.

## Why

Ryuzi does not read the variable, and nothing records its effect. A second fault of a tool's input is checked here: the reference failed every later message after a call with very deeply nested input, until 2.1.353 (changelog 2.1.353). Ryuzi's JSON reader stops at 128 levels and then takes the call as cut, so a request is probably safe. But a call a little below that limit stands deeper in the Session's journal and in a request, and no test reads one back. Spec: f05-turns-and-streaming R6.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a tool-use reply with `CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING` set to `1`, to `0`, to an invalid value and unset, with the request that each sends and the records that each writes, is recorded as a fixture beside the existing ones. In the reference, false turns the feature off and true turns it on for any route, and unset follows a hosted flag and the route (`chunk-apeq4vjx.js`, function `AHo`); the harness reaches no hosted flag, so the unset case is what the recording shows. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used. The recording is made only through the harness whose rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` (print mode or a terminal, on loopback, no sign-in, nothing read from the user's home).
- [ ] AC2 Given each recorded value, when a print Turn replies with a tool-use block, then the request the Anthropic adapter sends and the stream-json records equal the recording in the fields the fixture records, leaving out the system prompt and the tool descriptions, which are Ryuzi's own wording (ADR 0025). The test sets the variable as `RYUZI_ENABLE_FINE_GRAINED_TOOL_STREAMING`, and Ryuzi never reads `CLAUDE_CODE_ENABLE_FINE_GRAINED_TOOL_STREAMING` (ADR 0004). Verify: a test at the executable seam compares the fixtures.
- [ ] AC3 Given a call whose input is nested 100, 120, 127 and 300 levels deep, when the Model makes it, then the call gets one result, the next request is sent and is read by the mock Provider, and the next prompt gets its reply. Given the Session is resumed, then its whole history is there and the next request equals the one before the restart. Verify: a test at the executable seam for each depth, with `-c` as the second run.
- [ ] AC4 The ledger row of R6 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received.

## Scope

Owns: turn/tool-input-streaming.
Touches shared: the request builder (the field or header that the recording shows) and the reading of a call's input from the stream and from the journal.
Out of scope: running the tool and its permission prompt (F08), and a Provider other than Anthropic.

## Hints (may be stale)

The reference lists the variable in `chunk-gw03y702.js`.

## Open questions

None.
