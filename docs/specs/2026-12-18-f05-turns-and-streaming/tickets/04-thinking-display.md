---
id: f05-turns-and-streaming/04
type: story
title: "Thinking display options choose how thinking content appears"
status: ready-for-agent
blocked_by: []
covers: [R5]
areas: [turn/thinking-display]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 04: Thinking display options choose how thinking content appears

## Outcome

`--thinking-display`, the `showThinkingSummaries` setting and `RYUZI_THINKING_DISPLAY_UPDATES` (the reference's `CLAUDE_CODE_THINKING_DISPLAY_UPDATES`, renamed by ADR 0004) choose how thinking content appears in the response and in the transcript. Demo path: run a print Turn with `--thinking-display` and read the recorded difference in the reply.

## Why

No fixture records these, and Ryuzi lists the option as hidden only. Spec: f05-turns-and-streaming R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as a fixture beside the existing ones, in print and in interactive mode, for `--thinking-display` with each of `summarized`, `omitted` and `highlights` (the choices at `chunk-ct0ywn12.js` line 5) and with an invalid value, for the `showThinkingSummaries` setting set to true, to false and unset, and for `CLAUDE_CODE_THINKING_DISPLAY_UPDATES` set to `0`, to `1` and unset (the reference reads unset as true: `chunk-apeq4vjx.js`, function `V4s`). Every case uses the reference's default thinking mode, with no `--thinking` and no `--max-thinking-tokens`, which f04-provider-access-and-models/22 owns. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used. The recording is made only through the harness whose rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md` (print mode or a terminal, on loopback, no sign-in, nothing read from the user's home).
- [ ] AC2 Given each recorded display, when a print Turn replies with a thinking block, then the display field of the request the Anthropic adapter sends and the output equal the recording, the invalid value ends as recorded, and the option no longer ends in `ryuzi: unsupported invocation`. Verify: a test at the executable seam compares the fixtures.
- [ ] AC3 Given each recorded setting and variable, when an interactive Turn replies with a thinking block, then the screen equals the recording. The test sets the variable as `RYUZI_THINKING_DISPLAY_UPDATES`, and Ryuzi never reads `CLAUDE_CODE_THINKING_DISPLAY_UPDATES` (ADR 0004). Verify: a test at the interactive seam compares the fixtures.
- [ ] AC4 The ledger row of R5 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/thinking-display.
Touches shared: the root parser (one hidden option becomes real) and the Anthropic request builder (one thinking field, beside the one that f04-provider-access-and-models/22 adds).
Out of scope: whether a request asks for thinking (f04-provider-access-and-models/22), and the display on a Provider whose request has no thinking display field.

## Hints (may be stale)

The reference declares the option in `chunk-ht86dyvc.js`.

## Open questions

None.
