---
id: f12-background-and-delegated-work/09
type: story
title: "ListAgents and SendMessage reach a named agent"
status: ready-for-agent
blocked_by: [02]
covers: [R18, R19]
areas: [agent-messaging]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: ListAgents and SendMessage reach a named agent

## Outcome

The main conversation can list its sub-agents with ListAgents and `/list-agents`, and can address one with SendMessage. An unreachable or malformed recipient gets the recorded result. Demo path: replay `tests/fixtures/background/list-agents-and-send-message-120x40.json` in the shell, then run `/list-agents`.

## Why

The open work of R18 and R19. Spec: f12-background-and-delegated-work R18, R19.

## Interfaces

Consumes (exists at this ticket's base):
- Tool search that loads a deferred tool for the next request (ADR 0058, existing).
- The background sub-agent with its agent ID in the launch result (existing).
- `nested launches with parent metadata, depth and concurrency checks and explicit stall timeout` (from 02)
Produces (exact, because later tickets and the ledger build on it):
- `ListAgents` input properties `channel`, `q` and `cursor`, all strings and none required
- `SendMessage` input properties `to`, `summary`, `message` (strings) and `notify_when_idle` (boolean), with `to` and `message` required
- The `/list-agents` command
- `RYUZI_DISABLE_SUBAGENT_NAMES` is read from the environment (the reference's `CLAUDE_CODE_DISABLE_SUBAGENT_NAMES`, renamed by ADR 0004)
- The legacy dependency label `ledger rows R18, R19 of the family are delivered` applies only to the measured local cases. Both rows stay partial.

## Acceptance criteria

- [ ] AC1 Given a main conversation with a sub-agent, then the main request offers `ListAgents` directly with the input properties `channel`, `q` and `cursor` (strings, none required, `additionalProperties` `false`), and the sub-agent's request offers neither `ListAgents` nor `SendMessage`. Today neither tool exists. Verify: an AS2 test on conhost (ADR 0001) that replays the fixture and compares the requests with `expected.definitions.ListAgents`, `expected.requests.tools` and `expected.requests.subagentTools`.
- [ ] AC2 The empty listing identifies the Session, explains the bracketed short id and reports that no local peer is reachable. With a completed agent, match the count, id, type, state and age in the recorded list. Verify: compare the guidance facts and the structured lines at `expected.listResults[0].content` and `expected.listResults[1].content.textEnd` in the AS2 replay.
- [ ] AC3 For `select:ListAgents,SendMessage`, match the two hits of `expected.searchResult` and the schema in `expected.definitions.SendMessage.input_schema`. Apply ADR 0058 to their transport. Return text definitions and offer SendMessage as an ordinary tool from the next request. Verify: the same AS2 replay compares both names, the string fields and boolean `notify_when_idle`.
- [ ] AC4 Given a `SendMessage` call whose `to` names no reachable agent, then the result is one text block with the JSON `{"success":false,"message":"No agent named '<to>' is reachable.…"}` and no error mark, and the transcript row reads `Not sent — no agent named '<to>' is reachable.`. The text after the first sentence is guidance prose, compared by the facts it carries. Verify: the same AS2 test, comparing `expected.resultShape`, `launches[1].toolResults[1]` and the `after-tools` screen.
- [ ] AC5 Given a `SendMessage` call whose `to` has the `name@team` form, then the result carries the error mark and the message `to must be a bare teammate name — there is only one team per session`. Verify: compare `launches[2].toolResults[2]` and `launches[2].steps[0].rows` at AS2.
- [ ] AC6 In both print mode and the shell, send to a running agent id while its reply is held. Queue the message for its next tool round. Return success and the source-defined delivery status, explaining the recipient, timing and what happens if it finishes first. Verify: AS3 print and AS2 shell tests read the runtime id, send a marker and find it once on the child's next request. Use `chunk-nkgzbsyw.js`, `deliver` case `agent-live` and `jDe`, including the conditional `queuedForAgent` member and the functional prefix `Message queued for delivery to <name> at its next tool round.`. The harness cannot interpolate a runtime agent id. Mark both cases as read from source and unmeasured.
- [ ] AC7 Given the shell, then `/list-agents` prints what the new recording shows, including the listing with a running agent and after completion. Repeat with `RYUZI_DISABLE_SUBAGENT_NAMES` set. Compare search and send outcomes for a fixed candidate name and a missing recipient. Match what the recording taken with `CLAUDE_CODE_DISABLE_SUBAGENT_NAMES` shows. Verify: an AS2 test on conhost (ADR 0001) against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC8 Keep R18 and R19 partial with 09's proof, naming the unmeasured sends, ended agents, other Sessions and teammates where applicable. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Include the broadcast case in AC7. Compare guidance on how to find a reachable recipient and when to wait for a reply.

The family spec's Testing decisions: an AS2 test on conhost (ADR 0001), which compares the screen and, in the replay of the fixture, the requests.

## Edge cases to pin

- A `to` that is `*` is refused as the reference refuses a broadcast, as the new recording shows.

## Scope

Owns: agent-messaging, and the state and proof of the ledger rows of R18 and R19.
Touches shared: the tool offer and tool search in the engine, after 02.
Out of scope: other Sessions (10), teammates (27), resuming an ended sub-agent and the F03 alias.

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/list-agents-and-send-message-120x40.json` (use run 2 for the unreachable name and run 3 for the malformed address).
- The reference's SendMessage: `chunk-nkgzbsyw.js`; its slash command: `chunk-p24nzdnr.js` (`list-agents`, alias `peers`, which is F03's).
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
