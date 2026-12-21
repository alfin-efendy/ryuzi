---
id: f12-background-and-delegated-work/29
type: story
title: "Coordinator mode hands work to workers"
status: ready-for-agent
blocked_by: [04, 09]
covers: [R65]
areas: [agent-coordinator]
size: M
risk: high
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
- `sub-agent Model and effort resolution from call, definition and environment` (from 04)
- `local sub-agent lookup and SendMessage validation in both Clients` (from 09)
- `the engine launcher accepts a child request, permission channel and cancellation handle and returns the child id and a completion with usage and outcome` (from 38)
Produces (exact, because later tickets and the ledger build on it):
- Evidence and gaps for R65

## Acceptance criteria

- [ ] AC1 Compare the baseline with RYUZI_COORDINATOR_MODE=1 in print and in a separate terminal run. Check tool names, order, schemas and guidance on launching workers, receiving results and acting directly. Expect ordinary local interactive mode under `chunk-pm44h3fg.js` qd and `chunk-1fxgzmkf.js` nl and Wn. Verify: AS3 first requests, plus AS2 terminal control. Stop and report if the offline gate keeps print mode off.
- [ ] AC2 Given coordinator mode and an Agent call that launches a worker, then the worker runs as a background sub-agent, its result reaches the coordinator as a task notification, and the coordinator's later request carries it, as the recording shows. Given `RYUZI_COORDINATOR_FORCE_WORKER_INHERIT_MODEL=1`, then the worker runs on the coordinator's Model whatever its Agent call or its agent type names, and without it the worker's Model follows the order of R12 that ticket 04 delivers. Verify: an AS3 test with the mock Provider against the same new recording, comparing the `model` of the worker's request in both cases.
- [ ] AC3 Given `RYUZI_COORDINATOR_EXTRA_TOOLS` set to a comma-separated list of tool names, then the main request offers those tools in addition, as the recording shows. Given `RYUZI_COORDINATOR_SKILL_GUIDANCE` set, then the system prompt carries the facts of that guidance that the recording shows, compared as AC1 compares the prompt. Verify: an AS3 test with the mock Provider against the same new recording.
- [ ] AC4 Given each of `RYUZI_BASE_REF`, `RYUZI_BASE_REFS`, `RYUZI_REPO_CHECKOUTS` and `RYUZI_STAGE_FILE_ROOT` set, then Ryuzi shows the effect that the recording shows for that variable in coordinator mode, and none where the recording shows none. Verify: an AS3 test with the mock Provider against the same new recording, one case per variable.
- [ ] AC5 Name 29 on R65. Keep it partial for unseen variables, missing F01 records, F04 Model mapping or F10 contributions. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

Record coordinator-print.json and coordinator-120x40.json separately. Compare unset and enabled first. If the offline gate keeps coordinator mode off, stop after AC1 and report the gate without simulating access. Use synthetic local paths for AC4. Compare requests, tools and file effects.

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Edge cases to pin

- Use the concurrent launcher under D13. Compare each participant’s requests, Task transitions, tool results and notification facts. Use held replies to prove overlap and causal order. Avoid a fixed order between independent requests. Use a controlled Ryuzi Provider for races the mock queue cannot target and mark these source cases not measured.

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
