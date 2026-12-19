---
id: f01-cli-and-print/20
type: story
title: "Local print keeps Turn duration and away recaps off stdout"
status: cancelled
blocked_by: []
covers: [R36]
areas: [stream/turn-records]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: Local print keeps Turn duration and away recaps off stdout

## Outcome

Cancelled on 2026-12-19: there is no new local print record to implement. The reading of the comparator below finds no writer of these records that a local print run reaches, so R36 keeps the existing local output rule, which the complete-stream comparison named under Why already proves. The other records follow the decisions D22 to D29 and D38 of `../spec.md`. The number 20 stays with this file.

## Why

The complete record comparison in `apps/cli/tests/stream_json.rs::stream_json_writes_init_one_assistant_record_per_block_and_the_result` already checks `tests/fixtures/print/stream-json-two-deltas.json`. It compares the number and contents of all records. Neither interactive entry appears. The decision log separates the other writers (D22–D29 and D38).

| Subtype | Writer and condition in 2.1.337 | Owner |
|---|---|---|
| `turn_duration` | chunk-7efwbsvy.js:255 appends `messages:[vco(` to the screen transcript. `tests/fixtures/sessions/resume-hint-reopen-120x40.json` records the saved entry. | R36 keeps it off print stdout. |
| `away_summary` | chunk-7efwbsvy.js:305 uses `awaySummaryEnabled` and `transcript.apply({type:"append",messages:[Fmd(Ze)]})` on return to the screen. | R36 keeps it off print stdout. |
| `turn_starting` | chunk-2nx44caz.js:15 calls `this.teeActivity` for `this.teeStdout&&!this.isBridge` on the remote transport. | R39 |
| `turn_began_before_init` | chunk-2nx44caz.js:16 checks the same runner tee in `onTurnBeganBeforeInit`. | R39 |
| `ready_idle` | chunk-jweyq8hm.js:143 requires `CLAUDE_RUNNER_REPORT_READY_IDLE` and `o.tellsRunner()` before `o.writeReadyIdle()` (chunk-2nx44caz.js:20). | R39 |
| `turn_preempted` | chunk-ht17d8cf.js:5 emits `reason:"rapid_followup"` behind the SDK capability and `tengu_zippy_spindle`. Chunk-1fxgzmkf.js:17 checks `sdkRapidFollowupPreempt()===!0`. In chunk-jweyq8hm.js:49 `watchTurn` requires `tengu_structured_snowglobe` before `reason:"restart"`. Both flags default off (D28). | R51 |
| `turn_handoff_available` | chunk-2nx44caz.js:5 builds `worker_epoch:o.worker_epoch` only with managed worker admission (D25). | R39 |
| `post_turn_summary` | chunk-7pst6nva.js:45 calls `We(bo)` for the summary sink. In chunk-zq5ajjkk.js:5 `function qhc(){return!1}` disables the CLI surface. | R39 |
| `worker_shutting_down` | chunk-zkbxjb42.js:7 builds `S5i(e,s)`. The bridge sends it at shutdown (D27). | R39 |
| `thinking` | chunk-ct0ywn12.js:6 describes `content:n()`. The recorded Turn carries the text in an assistant block and `thinking_tokens` separately (D29). | R30 |

## Interfaces

No new interface.

## Acceptance criteria

- [ ] AC1 Review the assignments above against `../spec.md` and the existing complete-stream comparisons cited by R30 and R36 in `../ledger.md`. Preserve the ticket number when retiring this draft.

## Test seam

The existing AS1 fixtures cover the local output. This ticket does not record the comparator.

## Scope

No runtime change. The transcript and return behaviour stay with the Session and terminal families. The hosts phase owns the deferred writers.
