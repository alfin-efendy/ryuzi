---
id: f12-background-and-delegated-work/06
type: story
title: "Print mode reports background sub-agent progress"
status: ready-for-agent
blocked_by: [02, 39]
covers: [R22]
areas: [agent-progress]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: Print mode reports background sub-agent progress

## Outcome

A long-running sub-agent can supply a short label for its Task. Demo path: enable summaries and watch a held print run past the first tick.

## Why

A user can see the current activity before the final result arrives. Spec: f12-background-and-delegated-work R22.

## Interfaces

Consumes (exists at this ticket's base):
- `nested launches with parent metadata, depth and concurrency checks and explicit stall timeout` (from 02)
- `print mode runs background agents during the launching Turn and delivers each completion once` (from 39)
Produces (exact, because later tickets and the ledger build on it):
- `background Agent progress labels on the running Task`

## Acceptance criteria

- [ ] AC1 Record print stream-json with both switches unset, with `CLAUDE_CODE_AGENT_PROGRESS_SUMMARIES=1` and with `CLAUDE_CODE_DISABLE_AGENT_PROGRESS_SUMMARIES=1` added. Opt in with `RYUZI_AGENT_PROGRESS_SUMMARIES` and give `RYUZI_DISABLE_AGENT_PROGRESS_SUMMARIES` precedence at setup and each tick. Verify: AS3 compare the presence and timing of the extra request and the absence of labels by default and when disabled (`chunk-sk23fbq3.js` `pvr` and `chunk-4zpg8dzx.js` `Sa`).
- [ ] AC2 Every 30 seconds check for at least three messages and changed transcript or notes. Match any full-mode wait for an outstanding response, rechecking every two seconds up to five minutes. Stop on cancellation or completion. Verify: controlled clock tests for two messages, three, unchanged input, new activity, the response hold and both end states (`Sa`, `Pd`, `ir`, `ma`).
- [ ] AC3 Build the mode observed on loopback. Full uses a one-Turn fork on the child's Model with tools denied and stops on tool use. Short sends notes to the summary Model at low effort without caching, with 2108 output tokens and a 20-second timeout. Verify: AS3 compare Model, tool availability, context, limits and request count with the capture. Check guidance asks for a short current activity label, respects previous progress and treats transcript text as data (`chunk-4zpg8dzx.js`, `agent_summary`, `Ta`, `$d`, `Ud`).
- [ ] AC4 Put the returned label on the running Task's `progress.summary` and supply it to the existing event path. Verify: compare the Task row and any `task_progress.summary` to the enabled recording and confirm it disappears from the disabled case. Use `chunk-60gqakxs.js` `j3l` and `chunk-hh90ry20.js` `qSe` for the handoff to F01.
- [ ] AC5 Leave R22 partial with 06, the tests, the other summary mode, unmeasured interactive fork and coordinator gates and any missing f01/R32 record support. If neither mode appears, report it and name both modes in the gap without guessing. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079).

Use a mock Provider and a child that completes a tool round before the first tick. Hold a subsequent reply with `b2.held` beyond 30 seconds. Set `timeout` above 30 seconds plus the hold and any response wait. Every target Model request to `/v1/messages` takes a shared queue entry, even before the mock checks streaming. Make the main follow-up and first child replies interchangeable. Verify request roles and order in the mock log. For a full summary on the child’s target Model (`chunk-4zpg8dzx.js`, `Sa`), put a short label reply at the summary position after the held entry. A different Model gets the fixed `ok` label. Account for any intervening target requests. Capture mock requests, the label and stream output. If holding the reply suppresses a full-mode request, record a slow tool round after three messages instead. Flag a shell command for the outside-sandbox run. Include a short run with insufficient messages. The shell gate in `chunk-g998fret.js` (`enableSummarization`) remains unmeasured.

## Scope

Owns: agent-progress.
Touches shared: launcher lifetime, Task progress and Session usage.
Out of scope: SubagentHandback (37), Workflow agents, shell activation and F01 record shapes.

## Open questions

None.
