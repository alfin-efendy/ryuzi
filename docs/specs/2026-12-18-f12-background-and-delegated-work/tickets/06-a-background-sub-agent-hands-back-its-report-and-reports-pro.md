---
id: f12-background-and-delegated-work/06
type: story
title: "A background sub-agent hands back its report and reports progress"
status: draft
blocked_by: [02]
covers: [R17, R22]
areas: [agent-handback]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 06: A background sub-agent hands back its report and reports progress

## Outcome

A sub-agent delivers its final report through the SubagentHandback tool, and a background sub-agent reports progress summaries. Demo path: run a background sub-agent and read its SubagentHandback result and a progress summary.

## Why

The open work of R17 and R22. Spec: f12-background-and-delegated-work R17, R22.

## Interfaces

Consumes (exists at this ticket's base):
- The background sub-agent, its notification Turn and the foreground hand-back text `[Subagent hand-back]` (existing; the tests of ledger rows R2 and R3 name them).
- `ledger rows R3, R6, R23 of the family are delivered` (from 02)
Produces (exact, because later tickets and the ledger build on it):
- `RYUZI_DISABLE_SUBAGENT_HANDBACK`, `RYUZI_AGENT_PROGRESS_SUMMARIES` and `RYUZI_DISABLE_AGENT_PROGRESS_SUMMARIES` are read from the environment (the reference's `CLAUDE_CODE_` names, renamed by ADR 0004)
- `ledger rows R17, R22 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given a sub-agent and `RYUZI_DISABLE_SUBAGENT_HANDBACK` unset, then the sub-agent delivers its final report through the SubagentHandback tool, and with the variable set it does not. Verify: an AS3 test with the mock Provider that compares the requests, the tool results and the stream records, against a new recording of the reference under `tests/fixtures/background/` that this ticket adds, taken with `CLAUDE_CODE_DISABLE_SUBAGENT_HANDBACK` unset and set (ADR 0004: the recording sets the reference's name, Ryuzi's test sets Ryuzi's). This criterion waits for the open question below.
- [ ] AC2 Given `RYUZI_AGENT_PROGRESS_SUMMARIES` set and a background sub-agent that runs on, then the main conversation and the stream records carry the progress summary that the new recording shows, and with `RYUZI_DISABLE_AGENT_PROGRESS_SUMMARIES` set they carry none. Verify: an AS3 test with the mock Provider against a new recording of the reference that this ticket adds, taken with `CLAUDE_CODE_AGENT_PROGRESS_SUMMARIES` and `CLAUDE_CODE_DISABLE_AGENT_PROGRESS_SUMMARIES`.
- [ ] AC3 The ledger rows of R17 and R22 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Scope

Owns: agent-handback, and the state and proof of the ledger rows of R17 and R22.
Touches shared: the Agent tool's code in the engine, after 02.
Out of scope: the record shapes (F01).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first. `tests/fixtures/background/subagent-run-print.json` records the foreground hand-back text, which is R2's.
- The reference's hand-back tool: `chunk-dy1shxyf.js` (`searchHint:"deliver your final report to the agent that spawned you"`); its offer rule: `chunk-hqqbswma.js` (`H3a`) and `chunk-4zpg8dzx.js` (the reason `spawner_mode`).
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

- AC1 cannot be recorded or built as written. The reference offers SubagentHandback only to a sub-agent whose parent runs in auto permission mode (`chunk-hqqbswma.js`: `H3a(e)` is `e.mode==="auto"` and the variable is off, and the offer's refusal reason for any other mode is `spawner_mode` in `chunk-4zpg8dzx.js`). No recording of a default-mode sub-agent lists the tool. Ryuzi offers no auto mode (ADR 0025) and the harness cannot reach the reference's hosted check for it. The family spec's R17 needs the owner's decision (for example deferred like R69, to the phase that starts with auto mode). Until then the ticket stays a draft.
