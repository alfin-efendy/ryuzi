---
id: f12-background-and-delegated-work/27
type: story
title: "Run in-process teammates alongside the lead"
status: ready-for-agent
blocked_by: [01, 09]
covers: [R62]
areas: [agent-teams]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: Run in-process teammates alongside the lead

## Outcome

Demo path: Enable teams in process, start a named teammate and send it work after it becomes idle.

## Why

Idle members remain reachable between Turns under D13. Spec: f12-background-and-delegated-work R62.

## Interfaces

Consumes (exists at this ticket's base):
- `the engine launcher accepts a child request, permission channel and cancellation handle and returns the child id and a completion with usage and outcome` (from 38)
- `local sub-agent lookup and SendMessage validation in both Clients` (from 09)
- `Agent` input properties in the order `description`, `prompt`, `subagent_type`, `model`, `effort`, `run_in_background`, `isolation`, with `description` and `prompt` required (from 01)
Produces (exact, because later tickets and the ledger build on it):
- `a Session team roster with running and idle members, inbox delivery and cancellation through the engine launcher`

## Acceptance criteria

- [ ] AC1 Write the team ADR on the shared launcher of 38 and 39. Specify Session ownership of a flat roster, Task identity across Turns, one active Turn per member, parent permissions, inbox order, idle notification and wake, cancellation and release. Distinguish a waiting member from the bounded print shutdown wait of 69. Verify: review against D13, `chunk-8w67w3pp.js` handleSpawnInProcess, `chunk-azkw7jhh.js` dt and `chunk-jweyq8hm.js` JE. Run docs-check.
- [ ] AC2 Compare the team-enabled Agent schema before calling it. Match the recorded treatment of `name` and ignored `team_name` (`chunk-g998fret.js` team_name). Record `team-in-process-print.json` with CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS unset and enabled (RYUZI_EXPERIMENTAL_AGENT_TEAMS=1 for replay), teammateMode in-process and an Agent call with name. Match the launch result, ListAgents roster and state. Prove the lead continues while a child request is held. Verify: AS3 mock timestamps and a Ryuzi release barrier. Pin roster identity and parent permission refusal. Use `chunk-g998fret.js` spawnTeammate and `chunk-8w67w3pp.js` aZi call.
- [ ] AC3 After work, keep the Task running with isIdle true. Notify the lead once per transition. A pending user message or inbox message starts the next Turn on the same identity with history and clears idle. A busy member finishes its Turn before reading the inbox. Verify: AS3 record busy and idle sends separately. Check queue and wake against `chunk-nkgzbsyw.js` retryWake and `chunk-azkw7jhh.js` dt, pendingUserMessages, mailbox poll (Ne = 500 ms), new_message and new_messages. Exercise abort while idle and the gated idle_timeout exit locally. Remove the expired member and reject duplicate delivery.
- [ ] AC4 From a teammate attempt a named Agent call and a separate explicit background Agent call. Refuse each without creating a Task. Verify: AS3 compare both functional results against the same recording and `chunk-g998fret.js` subagent_teammate_background_denied and flat roster guard. Check the unnamed synchronous control.
- [ ] AC5 Keep R62 partial for 69, 70, pane hosts, F10 TeammateIdle, absent F01 records and any missing F05 or F08 scheduling support. Add teammate proof to R18 and R19 while retaining other gaps. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Compare each participant’s requests, Task transitions, tool results and notification facts. Use held replies to prove overlap and causal order. Avoid a fixed order between independent requests. Use a controlled Ryuzi Provider for races the mock queue cannot target and mark these source cases not measured.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: agent-teams.
Touches shared: Agent launch, ListAgents and SendMessage.
Out of scope: general concurrent tool execution (F05 and F08), hooks and pane hosts.

## Open questions

None.
