---
id: f12-background-and-delegated-work/28
type: story
title: "Observer agents watch the Session"
status: ready-for-agent
blocked_by: [05, 09]
covers: [R64]
areas: [agent-observers]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Observer agents watch the Session

## Outcome

R64 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: set `RYUZI_EXPERIMENTAL_OBSERVER_AGENTS=1`, run print mode with an agent file whose `observer` member names a second agent type, and read the digest that the observer's request carries.

## Why

The open work of R64. Spec: f12-background-and-delegated-work R64. The comparator's variable `CLAUDE_CODE_EXPERIMENTAL_OBSERVER_AGENTS` becomes `RYUZI_EXPERIMENTAL_OBSERVER_AGENTS` (ADR 0004). The observer's instructions and the text after each digest are prose that Ryuzi words itself (ADR 0025, ADR 0079). Keep the digest tags and short functional refusals exact.

## Interfaces

Consumes (exists at this ticket's base):
- The agent files that print mode reads and offers as Agent types (ADR 0066, existing).
- `Session agent definitions with prompt and narrowed tools` (from 05)
- `local sub-agent lookup and SendMessage validation in both Clients` (from 09)
- `the engine launcher accepts a child request, permission channel and cancellation handle and returns the child id and a completion with usage and outcome` (from 38)
Produces (exact, because later tickets and the ledger build on it):
- Evidence and gaps for R64

## Acceptance criteria

- [ ] AC1 Seed agent files and record a control without the switch, one observer, five distinct valid observers and one missing type. With RYUZI_EXPERIMENTAL_OBSERVER_AGENTS=1 start at most the first four and skip unknown types. Compare `observer` and `observerMessage` effects. Verify: AS3 replay observer-print.json against `chunk-1rt1r4f8.js` rWr and S. Count actual observer identities and compare tools and instruction facts.
- [ ] AC2 After the observed Turn send a read-only digest with the recorded tags, nonce and item kinds. Check tool-call truncation at 2000 characters, trigger truncation at 16000 and oldest-item removal at the 64000-character cap. Match both markers. With observeToolResults false on the observer definition, omit tool results, guidance loads and discovered skills. Suppress chaining, respect observeSubagents on both definitions and stop inherited observation at depth two. Verify: AS3 replay and local boundary tests against `chunk-1rt1r4f8.js` observerDefinition.observeToolResults, rWr, l7l, FSe and sWr.
- [ ] AC3 Record the observer’s report offer, its schema and report routing for the main conversation and an observed worker. Match the target and report content. Refuse SendMessage both to and from an observer. Verify: AS3 compare short refusals against `chunk-nkgzbsyw.js` background observer and ObserverReport guards. Compare report guidance by intended recipient and action. Add the observed input keys to the surface list.
- [ ] AC4 Given an observer for the main conversation (the agent that `--agent` runs, ticket 05), then the main conversation's turns are observed in the same way as a sub-agent's. Verify: an AS3 test with the mock Provider against the same new recording, which adds a case with `--agent`.
- [ ] AC5 Name 28 on R64. Keep it partial for unavailable reporting, missing F01 records or F10 agent contributions and hooks. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

Use observer-print.json. Script separate print cases for AC1–4, including ToolSearch or the eager observer offer for ObserverReport. Check read-only status, whom to watch, when to stay silent and who receives a report. Pin the trigger limit of 16000 and digest bounds locally against `chunk-1rt1r4f8.js` FSe, Tct, sWr, Nzo and pe. Label synthetic overflows and any unreachable refusal as read from source and not measured.

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Edge cases to pin

- An observer type that is the built-in web-fetch agent cannot observe: the agent runs unobserved.
- Use the concurrent launcher under D13. Compare each participant’s requests, Task transitions, tool results and notification facts. Use held replies to prove overlap and causal order. Avoid a fixed order between independent requests. Use a controlled Ryuzi Provider for races the mock queue cannot target and mark these source cases not measured.

## Scope

Owns: agent-observers, and the state and proof of the ledger row of R64.
Touches shared: the agent definition (the four observer members read), the Agent tool's launch path, SendMessage's refusals (from 09).
Out of scope: coordinator mode (29), the hook events of sub-agents (F10), and agent files as contributions beyond these four members (F10).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The pairing, the digest and the observer's instructions are in chunk-1rt1r4f8.js. The gate is `zen` in chunk-j4jjhkhc.js: check the variable and observer gate there, then the separate fan-out gate in h7l. The SendMessage refusals are in chunk-nkgzbsyw.js.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
