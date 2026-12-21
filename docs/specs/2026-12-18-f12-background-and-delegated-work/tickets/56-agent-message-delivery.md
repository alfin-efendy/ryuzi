---
id: f12-background-and-delegated-work/56
type: story
title: "Send a message to a running sub-agent"
status: ready-for-agent
blocked_by: [01, 09]
covers: [R19]
areas: [agent-message-delivery]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 56: Send a message to a running sub-agent

## Outcome

The main conversation reaches a running child in either Client. Demo path: launch a named agent, send a marker during a held reply and inspect the next child request.

## Why

The next tool round can take new instructions before the child finishes. Spec: f12-background-and-delegated-work R19.

## Interfaces

Consumes (exists at this ticket's base):
- `local sub-agent lookup and SendMessage validation in both Clients` (from 09)
- The `Agent` call and name recording of 01 AC3 (from 01)
Produces (exact, because later tickets and the ledger build on it):
- `SendMessage queues a message by local child name or id until the next tool round`

## Acceptance criteria

- [ ] AC1 Register a supplied name against the child id as `chunk-g998fret.js` does at `registerName`. Resolve it with names enabled. Load SendMessage through ToolSearch and send to that name while the background child runs. Verify: record separate AS3 print and AS2 shell cases. Compare the recipient, success, visible result members and shell row. Repeat with names disabled as in 09 and match the recorded lookup and delivery outcome. Repeat with two distinct children to check that the marker reaches only the addressee.
- [ ] AC2 Queue the message once for the next tool round (`chunk-nkgzbsyw.js`, `agent-live` and `jDe`). Set the internal `queuedForAgent` flag only for a running recipient without the extra notice. Respect the result mapper that extracts this flag. Match the recorded functional prefix `Message queued for delivery to <name> at its next tool round.` where parsed. Guidance names the recipient and timing. Leave any promise of resume to 57. Verify: in both replays release a held child reply containing a Read call and find the marker once in the next request. Test the flag with and without the notice and repeat by runtime id in Ryuzi.
- [ ] AC3 Keep R19 partial with proof for both Clients and gaps for 57, teammates and any unmeasured delivery. Verify: regenerate the index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079).

Use a fixed valid `Agent.name` and matching `to`. Load SendMessage before launch. Allow Read on a prepared file. The mock shares one queue. Try both orders of the held Read reply and the main send, and retain captures showing the intended overlap by request markers and timestamps. If the recorded validation strips or rejects the supplied name, follow 01 and record the actual outcome. The harness cannot interpolate a generated agent id. Test any unreachable success path from source in Ryuzi and mark it read from source and unmeasured.

## Scope

Owns: agent-message-delivery.
Touches shared: child registry and launch channel of 38 and 39.
Out of scope: promising or performing a resume (57), other Sessions and teammates.

## Open questions

None.
