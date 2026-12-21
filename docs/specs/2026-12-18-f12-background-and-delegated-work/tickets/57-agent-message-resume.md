---
id: f12-background-and-delegated-work/57
type: story
title: "Resume a completed sub-agent with a message"
status: ready-for-agent
blocked_by: [56]
covers: [R19]
areas: [agent-message-resume]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 57: Resume a completed sub-agent with a message

## Outcome

A message can continue an ended child in the same Session. Demo path: send a second instruction after the child reports and see its next report.

## Why

A child can finish before its next tool round. Spec: f12-background-and-delegated-work R19.

## Interfaces

Consumes (exists at this ticket's base):
- `SendMessage queues a message by local child name or id until the next tool round` (from 56)
Produces (exact, because later tickets and the ledger build on it):
- `a completed local child continues with its prior history and notifies again`

## Acceptance criteria

- [ ] AC1 After normal completion, send by name in the same Session. Restore the child history and append the message once as its next prompt. Follow `chunk-nkgzbsyw.js`, `agent-stopped`, `tno` and the result mapper for success, hand-back and id fields. Keep a user stop distinct (`agent-stopped-by-user`). Verify: record AS3 print and AS2 shell with a unique first report. Compare the send result, prior messages, next prompt and second notification. Check the user-stop refusal by child id in Ryuzi.
- [ ] AC2 If a live child finishes with a queued message still pending, resume once and notify again. Complete 56’s live guidance with the facts that finishing first resumes the child with the message and the sender waits for the next notification before resending (`agent-live`). Verify: record the held final reply in both Clients. Compare guidance facts and count one continuation, one marker and one new completion. Test the competing delivery and completion orders with a controlled launcher.
- [ ] AC3 Use the shell recorder’s `subagents/agent-<id>.jsonl` and associated metadata when persisted. Print mode currently discards child records. Retain the same Session’s child messages through the shared launcher for continuation in memory. Use F06’s journal if available and respect disabled persistence. Verify: compare the restored request with the first run in both Clients, including a prior tool result. No prior Action runs again.
- [ ] AC4 Keep R19 partial with proof, any unmeasured race, teammate delivery and missing print transcript persistence (F06). Verify: regenerate the index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079).

Use the fixed name and preloaded tool of 56. Send from the response to the first notification for the completed case. For the race use timed holds and verify arrival order as in 56. Test runtime ids, user stop and any order the harness cannot force from source and label them unmeasured. See `application/tools/agent.rs` and `turn_loop.rs` for print’s no-op recorders and `tui/conversation/background.rs` for the shell writer.

## Scope

Owns: agent-message-resume.
Touches shared: child completion, message queue and Session history.
Out of scope: F06 journal formats and persistence across process restarts, other Sessions, teammates and new F10 hooks.

## Open questions

None.
