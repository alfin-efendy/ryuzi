---
id: engine-session-and-turn/54
type: story
title: "A failed sub-agent request ends as the comparator's does, in both clients"
status: ready-for-agent
blocked_by: [46]
covers: [R23, SC1, SC2, SC4, R21, R22]
areas: [engine/turn-driver/sub-agent-failure, print/turn/sub-agent-failure, shell/turn/sub-agent-failure]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 54: A failed sub-agent request ends as the comparator's does, in both clients

## Outcome

A failed sub-agent request ends as the comparator's does in each client. The Session input that preserves the different outcomes of print mode and the shell is gone. Demo path: run a Turn in each client against the mock Provider. Have an Agent call make a request that fails. Observe whether the Agent call alone fails or the Turn ends, as recorded for that comparator mode.

## Why

The drift found while moving print mode onto the Turn driver. Print mode maps a failed sub-agent request other than an interrupt to the sub-agent's failure and continues the Turn. The shell passes the error through and ends the Turn. Spec: engine-session-and-turn R23, SC1, SC2, SC4, R21, R22; D13, D55, D56.

## Interfaces

Consumes (exists at this ticket's base):
- Both clients open their Session through the assembly and drive every Turn through the Session handle (from 42)
- A Session input that chooses whether a failed sub-agent request other than an interrupt ends as the sub-agent's failure or as the Turn's error (D55). (from 53)
- The driver records the Session's permission mode with every prompt, for both clients. The prompt-mode input no longer exists (from 46)
Produces (exact):
- Both clients follow the comparator's recorded outcome for a failed sub-agent request. The driver has no Session input for choosing how that request ends.

## Acceptance criteria

- [ ] AC1 Given the comparator and Ryuzi, when this ticket starts, then it records the failed sub-agent request outcome in both modes of both programs before any code change. Use reference build 2.1.337 as the epic's Binding constraints and tickets 43 to 45 prescribe. Drive both shells with `tools/conpty-capture` and the same scenario. Run both print modes directly. Use `tools/mock-provider` on loopback with a dummy key. Record the Agent call result, the next main request or the Turn's end, and the visible messages and records as project-owned fixtures under `tests/fixtures/`. Keep the raw captures outside the repository and redact them as ADR 0011 says. Verify: the fixture and the comparison of all four runs are in the first commit of the pull request, before any code change.
- [ ] AC2 Given a failed sub-agent request in each Ryuzi client, when the Turn runs, then the Agent call and Turn end as the comparator fixture records for that mode. Verify: a new shell test and a new print integration test that replay the recorded scenarios. Name any changed test assertion and its comparator evidence (SC1).
- [ ] AC3 Given both clients following the recorded outcomes, when the driver's Session inputs and the clients' Session setup are reviewed, then D55's failed-sub-agent-request input is gone and both clients still pass the tests of AC2. Verify: a review of the diff and the same tests after the removal.

## Test seam

A shell test at the highest seam that shows the outcome (in-crate or pseudo-console) and a print integration test, against a recording Provider and replaying the comparator fixtures. The existing tests guard the rest (SC1). This drift fix is a chain of its own, which this ticket ends, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds this ticket before main fast-forwards to it (SC2, R22).

## Edge cases to pin

- Interrupts still interrupt the Turn in both clients.
- A client whose outcome already matches the comparator keeps that outcome.
- If either mode cannot be recorded, stop before any code change and report what blocked the measurement. R23 stays open.

## Scope

Owns: engine/turn-driver/sub-agent-failure, print/turn/sub-agent-failure, shell/turn/sub-agent-failure.
Touches shared: the driver's Session inputs, after 45 and 46 in turn.
Out of scope: changing retry rules, the prompt-hook order (D54), or the wording of the Provider's own errors.

## Hints (may be stale)

- Before 42, print mode maps failed sub-agent requests in `Configured::send` in `apps/cli/src/adapters/input/print.rs`. The sub-agent's `Ended::Failed` comes from the engine's Agent tool.
- The driver's request routing preserves both outcomes through D55 until this ticket.

## Open questions

None.
