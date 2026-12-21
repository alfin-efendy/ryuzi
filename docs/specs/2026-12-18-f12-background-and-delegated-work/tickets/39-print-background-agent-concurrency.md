---
id: f12-background-and-delegated-work/39
type: story
title: "Print mode starts background sub-agents at launch"
status: ready-for-agent
blocked_by: [38]
covers: [R3]
areas: [print-agent-launch]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: Print mode starts background sub-agents at launch

## Outcome

Print mode keeps talking to the Model while its sub-agents run. Demo path: hold two child replies and inspect the main requests, notifications and stream-json results.

## Why

The launch order and the end of a Turn must follow the reference. Spec: f12-background-and-delegated-work R3.

## Interfaces

Consumes (exists at this ticket's base):
- `the engine launcher accepts a child request, permission channel and cancellation handle and returns the child id and a completion with usage and outcome` (from 38)
Produces (exact, because later tickets and the ledger build on it):
- `print mode runs background agents during the launching Turn and delivers each completion once`

## Acceptance criteria

- [ ] AC1 Start each background child at launch. Hold the main follow-up long enough for a child to finish, then repeat with the child finishing after the Turn. Match which request takes the notification, whether a new Turn starts, and the count under `started_in_background`. Deliver each end once. Verify: AS3 print stream-json replays of both orders, comparing request markers, output and Turn boundaries.
- [ ] AC2 Launch two distinct children in one reply. The second request must arrive before the first child reply is released. Verify: record overlapping request intervals with a long timed hold on the first reply. In the AS3 replay make arrival of the second release the first, with a bounded failure on serialization. Compare concurrent requests as a set and keep each conversation's order.
- [ ] AC3 Match the launching result's `duration_ms` relative to a held child and the order of Stop, the child end and any request after a blocking Stop. Verify: record a short and a long hold, then separate Stop cases with a timestamp marker and with a one-time block. Compare elapsed intervals and event order at AS3, including whether a child was still running at Stop.
- [ ] AC4 With two user records piped together on stream-json input and a background launch in the first Turn, match the order of queued user work, notifications and results. Verify: record with the child held and released early in separate cases. Replay at AS1 and AS3 and update `apps/cli/tests/tool_loop/agent.rs::two_launches` and the `SEQUENCE` assertions in `apps/cli/tests/print/agents.rs` to the measured ordering constraints.
- [ ] AC5 Write an accepted ADR superseding 0072 with `Deviates from reference: no`, the shared launcher, accounting, these five observations and their evidence. Link it from 0072 and add an Amended by line and dated note to 0066 about the shell's Agent offer. Preserve decided text. Change R3's scope from `in; Deviates: ADR 0072` to `in` at landing. Verify: inspect both links, the note, scope and recording references and run `make docs-check`.
- [ ] AC6 Refresh R3 proof and name 39 for the concurrency change. Leave a partial gap for any unmeasured order or missing F01 record or F10 hook support. Verify: regenerate and commit the index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079).

Record AC1–AC4 as separate print cases. Use distinguishable prompts and the shared mock queue. Check timestamps to prove overlap. Use timed holds on the harness and require evidence that the second request arrived before release. Mark any order the mock could not force as unmeasured. Mark the Stop command cases for the harness's outside-sandbox run. Compare launch and notice facts including child id, background state, result and whether to wait.

## Scope

Owns: print-agent-launch.
Touches shared: engine launch dispatch, print notification loop and Session totals.
Out of scope: record shapes (F01), new hook events (F10), general scheduling of foreground calls and nesting.

## Open questions

None.
