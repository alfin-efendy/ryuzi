---
id: f12-background-and-delegated-work/29
type: story
title: "Coordinator mode hands work to workers"
status: ready-for-agent
blocked_by: [04, 09]
covers: [R65]
areas: [agent-coordinator]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: Coordinator mode hands work to workers

## Outcome

R65 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: run print mode with `RYUZI_COORDINATOR_MODE=1` and read the tools and the system prompt of the main request, then let the Model launch a worker and read the result that comes back.

## Why

The open work of R65. Spec: f12-background-and-delegated-work R65. The comparator's eight variables of this row, `CLAUDE_CODE_COORDINATOR_MODE`, `CLAUDE_CODE_COORDINATOR_EXTRA_TOOLS`, `CLAUDE_CODE_COORDINATOR_FORCE_WORKER_INHERIT_MODEL`, `CLAUDE_CODE_COORDINATOR_SKILL_GUIDANCE`, `CLAUDE_CODE_BASE_REF`, `CLAUDE_CODE_BASE_REFS`, `CLAUDE_CODE_REPO_CHECKOUTS` and `CLAUDE_STAGE_FILE_ROOT`, become `RYUZI_COORDINATOR_MODE`, `RYUZI_COORDINATOR_EXTRA_TOOLS`, `RYUZI_COORDINATOR_FORCE_WORKER_INHERIT_MODEL`, `RYUZI_COORDINATOR_SKILL_GUIDANCE`, `RYUZI_BASE_REF`, `RYUZI_BASE_REFS`, `RYUZI_REPO_CHECKOUTS` and `RYUZI_STAGE_FILE_ROOT` (ADR 0004). The coordinator's system prompt and its skill guidance are prose that Ryuzi words itself (ADR 0025, ADR 0079).

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R65 name (existing).
- `ledger rows R12, R24 of the family are delivered` (from 04)
- `ledger rows R18, R19 of the family are delivered` (from 09)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R65 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given print mode and `RYUZI_COORDINATOR_MODE=1`, then the main request offers the tools that the new recording shows for coordinator mode, with the recorded names, input keys and key types, and its system prompt carries the facts the recording's prompt carries. The test names those facts beside it (which tools the prompt tells the Model to use, how a worker is launched, how a worker's result comes back, when the coordinator itself acts) and checks each one. It does not compare any sentence (ADR 0025, ADR 0079). Given the variable unset, then the main request is the ordinary one. Given an interactive Session started with the variable set, then the Session is not in coordinator mode, because the comparator switches the mode on only for a non-interactive Session or a remote one (chunk-pm44h3fg.js). Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference that this ticket adds under `tests/fixtures/background/`. The recording runs the reference through the harness in print mode and in an interactive terminal, with the comparator's variable set in the case's `env`.
- [ ] AC2 Given coordinator mode and an Agent call that launches a worker, then the worker runs as a background sub-agent, its result reaches the coordinator as a task notification, and the coordinator's later request carries it, as the recording shows. Given `RYUZI_COORDINATOR_FORCE_WORKER_INHERIT_MODEL=1`, then the worker runs on the coordinator's Model whatever its Agent call or its agent type names, and without it the worker's Model follows the order of R12 that ticket 04 delivers. Verify: an AS3 test with the mock Provider against the same new recording, comparing the `model` of the worker's request in both cases.
- [ ] AC3 Given `RYUZI_COORDINATOR_EXTRA_TOOLS` set to a comma-separated list of tool names, then the main request offers those tools in addition, as the recording shows. Given `RYUZI_COORDINATOR_SKILL_GUIDANCE` set, then the system prompt carries the facts of that guidance that the recording shows, compared as AC1 compares the prompt. Verify: an AS3 test with the mock Provider against the same new recording.
- [ ] AC4 Given each of `RYUZI_BASE_REF`, `RYUZI_BASE_REFS`, `RYUZI_REPO_CHECKOUTS` and `RYUZI_STAGE_FILE_ROOT` set, then Ryuzi shows the effect that the recording shows for that variable in coordinator mode, and none where the recording shows none. Verify: an AS3 test with the mock Provider against the same new recording, one case per variable.
- [ ] AC5 The ledger row of R65 in `ledger.md` reads `delivered` with the tests of AC1 to AC4 as its proof and `—` as its ticket, or `partial` with a `gap:` that names each variable whose effect no recording shows (root spec, ledger states and D37). `make docs-index` was run and the changed `index.md` is committed. Verify: read the row, then `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Edge cases to pin

- A worker runs as a background sub-agent. Ryuzi runs one conversation at a time (ADR 0072), so the test compares the requests of each conversation and the results, not their interleaving.

## Scope

Owns: agent-coordinator, and the state and proof of the ledger row of R65.
Touches shared: the main request's tool list and system prompt, the Agent tool's choice of Model (from 04).
Out of scope: observer agents (28), agent teams (27), and the `/batch` command (26).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The switch is `qd` in chunk-pm44h3fg.js and the extra tools are read in chunk-cny1t91e.js. The surface list of the family names the eight variables.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
