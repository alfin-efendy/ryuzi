---
id: f12-background-and-delegated-work/09
type: story
title: "ListAgents and SendMessage reach a named agent"
status: ready-for-agent
blocked_by: [02]
covers: [R18, R19]
areas: [agent-messaging]
size: M
risk: low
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
- `ledger rows R3, R6, R23 of the family are delivered` (from 02)
Produces (exact, because later tickets and the ledger build on it):
- `ListAgents` input properties `channel`, `q` and `cursor`, all strings and none required
- `SendMessage` input properties `to`, `summary`, `message` and `notify_when_idle`, with `to` and `message` required
- The `/list-agents` command
- `RYUZI_DISABLE_SUBAGENT_NAMES` is read from the environment (the reference's `CLAUDE_CODE_DISABLE_SUBAGENT_NAMES`, renamed by ADR 0004)
- `ledger rows R18, R19 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given a main conversation with a sub-agent, then the main request offers `ListAgents` directly with the input properties `channel`, `q` and `cursor` (strings, none required, `additionalProperties` `false`), and the sub-agent's request offers neither `ListAgents` nor `SendMessage`. Today neither tool exists. Verify: an AS2 test on conhost (ADR 0001) that replays the fixture and compares the requests with `expected.definitions.ListAgents`, `expected.requests.tools` and `expected.requests.subagentTools`.
- [ ] AC2 Given the replay, then the `ListAgents` result with no sub-agent is a string that starts `This session is ` with the Session's name and a bracketed short id and holds the sentence `No reachable agents — no other Ryuzi session is running on this machine right now` (the fixture's `Claude`, substituted by ADR 0003). With one finished sub-agent it ends with a blank line, `Subagents (1):` and the line `  <agentId>  ·  general-purpose  ·  completed  ·  started 0s ago`. The two explanatory sentences are Ryuzi's own wording (ADR 0025, ADR 0079), compared by the facts they carry: what the Session's name and the bracketed id mean. Verify: the same AS2 test, comparing `expected.listResults`.
- [ ] AC3 Given the replay with a ToolSearch call `select:ListAgents,SendMessage`, then its result holds the two `tool_reference` blocks, and the next main request offers `SendMessage` with `defer_loading` `true` and the input properties above. Verify: the same AS2 test, comparing `expected.searchResult` and `expected.definitions.SendMessage.input_schema`.
- [ ] AC4 Given a `SendMessage` call whose `to` names no reachable agent, then the result is one text block with the JSON `{"success":false,"message":"No agent named '<to>' is reachable.…"}` and no error mark, and the transcript row reads `Not sent — no agent named '<to>' is reachable.`. The text after the first sentence is guidance prose, compared by the facts it carries. Verify: the same AS2 test, comparing `expected.resultShape` and the rows of the fixture.
- [ ] AC5 Given a `SendMessage` call whose `to` has the `name@team` form, then the result carries the error mark and the message `to must be a bare teammate name — there is only one team per session`. Verify: the same AS2 test.
- [ ] AC6 Given the shell and a sub-agent that has not ended, when `SendMessage` names its agent ID, then the result is a `success` `true` message that starts `Message queued for delivery to <name> at its next tool round.` and the sub-agent's next request carries the message. The harness cannot give a scripted reply a runtime agent ID, so this case is not recorded: the text is read from `chunk-nkgzbsyw.js`, the sentence after it is guidance prose compared by the facts it carries, and the ledger names the case as read from the source and not measured. Verify: an AS2 test on conhost with the mock Provider.
- [ ] AC7 Given the shell, then `/list-agents` prints what the new recording shows, and with `RYUZI_DISABLE_SUBAGENT_NAMES` set the listing and the tool results show what the recording taken with `CLAUDE_CODE_DISABLE_SUBAGENT_NAMES` shows. Verify: an AS2 test on conhost (ADR 0001) against a new recording of the reference under `tests/fixtures/background/` that this ticket adds.
- [ ] AC8 The ledger rows of R18 and R19 name their new proof and carry the state that the root spec's rules give. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS2 test on conhost (ADR 0001), which compares the screen and, in the replay of the fixture, the requests.

## Edge cases to pin

- A `to` that is `*` is refused as the reference refuses a broadcast, as the new recording shows.

## Scope

Owns: agent-messaging, and the state and proof of the ledger rows of R18 and R19.
Touches shared: the tool offer and tool search in the engine, after 02.
Out of scope: other Sessions in the listing and messages to them (10), teammates (27), a message to an ended sub-agent, which the reference resumes with the message, and a delivery in print mode, where ADR 0072 runs a background sub-agent only after its launching Turn. Both wait for the family spec to say how Ryuzi maps them.

## Hints (may be stale)

- Fixtures of these rows: `tests/fixtures/background/list-agents-and-send-message-120x40.json` (three runs; the test compares run 2).
- The reference's SendMessage: `chunk-nkgzbsyw.js`; its slash command: `chunk-p24nzdnr.js` (`list-agents`, alias `peers`, which is F03's).
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
