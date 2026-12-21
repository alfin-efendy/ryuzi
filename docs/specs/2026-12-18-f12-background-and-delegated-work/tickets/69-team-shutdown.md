---
id: f12-background-and-delegated-work/69
type: story
title: "Bound the print shutdown wait for a team"
status: ready-for-agent
blocked_by: [27]
covers: [R62]
areas: [team-shutdown]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 69: Bound the print shutdown wait for a team

## Outcome

Demo path: Close input with a running team and compare graceful shutdown with an unresponsive teammate.

## Why

Print shutdown must eventually release all members. Spec: f12-background-and-delegated-work R62.

## Interfaces

Consumes (exists at this ticket's base):
- `a Session team roster with running and idle members, inbox delivery and cancellation through the engine launcher` (from 27)
Produces (exact, because later tickets and the ledger build on it):
- Bounded shutdown and removal of the Session’s own team resources

## Acceptance criteria

- [ ] AC1 With no active team finish normally. With active members at input close, enqueue shutdown guidance for the lead once and hand off to that work. Test the facts that the lead requests shutdown, awaits replies, cleans up and only then finishes. Verify: AS3 compare `team-shutdown-print.json` requests, completion and final profile for no team, responsive and held members against `chunk-jweyq8hm.js` VE, GE and JE.
- [ ] AC2 Deliver a shutdown_request to the member Model. Correlate approval or refusal by request_id. On approval finish the member, on refusal report back to the lead. Verify: AS5 controlled Ryuzi peer for generated ids against `chunk-nkgzbsyw.js` shutdown_response and `chunk-azkw7jhh.js` shutdown_request. Mark the correlated replies read from source and not measured.
- [ ] AC3 When teardown tries again with active members, bound that wait by RYUZI_TEAM_TEARDOWN_PARK_TIMEOUT_MS (default 10000 ms). Recheck activity at 500 ms intervals and tear down on inactivity, abort or expiry. Cancel and join remaining workers. Verify: AS5 compare the default and CLAUDE_CODE_TEAM_TEARDOWN_PARK_TIMEOUT_MS=1000 (`chunk-gw03y702.js` el accepts 1000 to 60000) in separate print cases. Allow a poll interval and cleanup time. Pin deadline races locally against `chunk-jweyq8hm.js` RK and JE. Assert no late writes or worker survives.
- [ ] AC4 Append 69 proof to R62. Retain missing pane, F10 hook and F01 record gaps. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Compare each participant’s requests, Task transitions, tool results and notification facts. Use held replies to prove overlap and causal order. Avoid a fixed order between independent requests. Use a controlled Ryuzi Provider for races the mock queue cannot target and mark these source cases not measured. The deadline applies to the parked shutdown path, excluding the initial lead prompt and final cleanup.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: team-shutdown.
Touches shared: print exit and teammate messages.
Out of scope: F10 idle hooks and general Turn scheduling.

## Open questions

None.
