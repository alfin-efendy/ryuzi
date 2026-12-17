---
id: f03-command-and-mention-discovery/12
type: story
title: "An approved tool server's prompts are listed and completed as commands"
status: ready-for-agent
blocked_by: []
covers: [R16]
areas: [discovery/mcp-prompt-commands]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: An approved tool server's prompts are listed and completed as commands

## Outcome

An approved tool server's prompts appear in the menu as `/<server>:<prompt> (MCP)` with their arguments, and Tab completes `/mcp__<server>__<prompt> ` with the argument hint. Demo path: connect the mock tool server and compare the menu with `tests/fixtures/discovery/mcp-prompts-and-resources-120x40.json`.

## Why

Row R16 is measured, and Ryuzi lists no tool server prompt as a command. Spec: f03-command-and-mention-discovery R16.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/discovery/mcp-prompts-and-resources-120x40.json` and a mock tool server with prompts, when the menu opens, then the prompt rows equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/discovery/mcp-prompt-submit-and-resource-name-120x40.json`, when a prompt row is completed with Tab, then the draft and the argument hint equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given a tool server that is not approved, then none of its prompts are listed. Verify: a test at the terminal seam.
- [ ] AC4 The ledger row of R16 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

## Scope

Owns: discovery/mcp-prompt-commands.
Touches shared: the command list (one source).
Out of scope: running a prompt, `prompts/get` (F11).

## Hints (may be stale)

The reference names the command in chunk-bh762e2f.js.

## Open questions

None.
