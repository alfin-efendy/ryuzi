---
id: engine-session-and-turn/31
type: spike
title: "Measure what the comparator's shell tells the Model about tool servers that need a sign-in"
status: needs-decision
blocked_by: []
covers: [R20]
areas: []
size: S
risk: low
human_gate: decision
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: Measure what the comparator's shell tells the Model about tool servers that need a sign-in

## Question

What text, if any, does the comparator's interactive Session add to a request for a tool server that needs a sign-in, and from which request on? Spec: engine-session-and-turn Q1.

## Why it matters

Ticket 48 (R20) waits for this answer. If the comparator's shell adds a text, 48 makes Ryuzi's shell send that text from the first request after its tool servers have started. If it adds none, R20 is withdrawn and 48 is cancelled. Built without the answer, 48 would either invent a text the comparator never sends or keep a drift that the comparator does not have.

The only recorded text today is print mode's, in `tests/fixtures/protocols/mcp-http-auth-discovery-print.json`. The shell recording `tests/fixtures/protocols/mcp-panel-authenticate-120x40.json` sends no prompt, so it cannot answer the question.

## Options

1. The comparator's shell adds a text. The fixture records the text and the first request that carries it. R20 stands with that text, and 48 is restated against the fixture and becomes ready.
2. The comparator's shell adds no text. R20 is withdrawn with that reason, and 48 is cancelled.
3. No evidence can be recorded. R20 stays open and 48 stays draft. The report says what blocked the measurement.

Recommendation: measure before choosing. The decision follows the fixture, and none of the options is preferred ahead of it.

## Decider

The spec's owner, alfin-efendy, who delegated the approvals of this work to the orchestrator on 2026-12-17. The agent that measures records the evidence and does not decide.

## Done when

- The measurement follows the spec's Constraints. The reference build 2.1.337 runs outside the repository. Its shell is driven with `tools/conpty-capture`, and `tools/mock-provider` answers on a loopback address with a dummy key. The scenario configures one HTTP tool server that answers as the server of `tests/fixtures/protocols/mcp-http-auth-discovery-print.json` does, waits for the startup, and sends at least two prompts, one before and one after the startup completes.
- The result is a project-owned fixture under `tests/fixtures/protocols/<name>.json`, in the root spec's proof forms. Raw captures stay outside the repository and are redacted as ADR 0011 says.
- The answer is a new row in the spec's Decision log, Q1 is marked answered, and the spec is approved again with `spec.mjs approve`.
- 48 is then restated against the fixture and set `ready-for-agent`, or set `cancelled` with the reason.
