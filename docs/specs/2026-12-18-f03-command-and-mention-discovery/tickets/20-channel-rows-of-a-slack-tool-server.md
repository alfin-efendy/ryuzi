---
id: f03-command-and-mention-discovery/20
type: story
title: "A # lists the channels of a connected Slack tool server"
status: ready-for-agent
blocked_by: [12]
covers: [R33]
areas: [discovery/channel-mentions]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: A # lists the channels of a connected Slack tool server

## Outcome

With a connected tool server whose name contains `slack`, `#` and a query in a prompt list its channels, and one can be inserted. Demo path: connect the mock tool server under the name `slack-probe`, type `post it to #rel` and see `#release-notes`.

## Why

No row names this. The reference calls the tool `slack_search_channels` of the first connected server whose name contains `slack`, with the query, a limit of 20 and the types `public_channel,private_channel`, and waits 5 seconds at most (chunk-7efwbsvy.js, `KRe`, `lTo`). It needs no hosted service: a local tool server is enough. Spec: f03-command-and-mention-discovery R33.

## Interfaces

Consumes (exists at this ticket's base):
- The mock tool server `tools/mcp-peer` that answers `prompts/list` from the prompts it is given at start (name, description, arguments with `required`), declares the prompts capability, and logs every request it receives (from 12).
- The MCP client's tool call (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with a tool server named `slack-probe` that offers `slack_search_channels`, when `#`, `#re`, `#rel`, a query without a match and `a#re` are typed, a row is taken with Tab and with Enter, and the tool answers late, with an error and with text of another shape, then the rows, the draft and the calls that the server received are recorded. Verify: the new fixture tests/fixtures/discovery/channel-mentions-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each step, then the rows, the inserted text and the number and arguments of the calls equal the recording. Verify: a test at the terminal seam compares the fixture and reads the server's log.
- [ ] AC3 Given the call is late or fails, then no key waits and the list stays closed. Verify: a test with a server that answers after 6 seconds on a controlled clock.
- [ ] AC4 Given no such server, or one that is not connected or not approved, then `#` is text and no server is asked. Verify: a test reads the server's log.
- [ ] AC5 Given a deny rule for the tool, then it is not called. Verify: a test with `mcp__slack-probe__slack_search_channels` in `permissions.deny`.
- [ ] AC6 The ledger row of R33 has the state `delivered` with the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: discovery/channel-mentions.
Touches shared: `tools/mcp-peer` (one tool).
Out of scope: a claude.ai connector (F14).

## Open questions

None.
