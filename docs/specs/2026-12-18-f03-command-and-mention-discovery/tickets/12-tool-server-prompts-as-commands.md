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

An approved tool server's prompts appear in the menu as `/<server>:<prompt> (MCP)` with their arguments, and Tab completes `/mcp__<server>__<prompt> ` with the argument hint. Demo path: approve the mock tool server in the shell and compare the menu with `tests/fixtures/discovery/mcp-prompts-and-resources-120x40.json`.

## Why

Row R16 is measured, and Ryuzi lists no tool server prompt as a command. Spec: f03-command-and-mention-discovery R16.

## Interfaces

Consumes (exists at this ticket's base):
- The MCP client's discovery, which asks `prompts/list` and `resources/list` of each server a shell session starts and drops the answers (existing).
- The approval dialog for a project tool server and the files that record its answer (existing, ADR 0052 and ADR 0065).
- The mock tool server `tools/mcp-peer`, which offers tools only and answers every other request with -32601 (existing).
Produces (exact, because 14 builds on it):
- The mock tool server `tools/mcp-peer` that answers `prompts/list` from the prompts it is given at start (name, description, arguments with `required`), declares the prompts capability, and logs every request it receives.

## Acceptance criteria

- [ ] AC1 Given the server of `tests/fixtures/discovery/mcp-prompts-and-resources-120x40.json` (prompts `summarize-notes` with arguments `topic` and `length`, and `greet` with none), declared in `.mcp.json` as `probe` and approved in the dialog, when `/probe` is typed, then rows 34 and 35 and the composer row equal step 5 of the launch `approved: launch 2`: `/probe:greet (MCP)` with `Greet the probe user`, and `/probe:summarize-notes (MCP)` with `Summarize the probe notes on a topic (arguments: topic, length)`. Verify: a test at the terminal seam compares the fixture. The footer row is not compared.
- [ ] AC2 Given the same server, when `/summ` is typed and Tab is pressed, then the draft and the argument hints equal step 7 of that launch (`/mcp__probe__summarize-notes` and the hints `[topic] [length]`). Given the server of `tests/fixtures/discovery/mcp-prompt-submit-and-resource-name-120x40.json` (prompt `hello` with the argument `name`), when `/hello` is typed and Tab is pressed, then the draft and the hint equal steps 1 and 2 of its launch `mc-tty-prompt` (`/mcp__probe__hello` and `[name]`). Verify: a test at the terminal seam compares both fixtures.
- [ ] AC3 Given the project server was answered with the third choice, `Continue without using this MCP server`, then the server is not started, `/probe` lists no `/probe:` row, and the server's log holds no request, as the launches `rejected: launch 1` and `rejected: launch 2` of the first fixture record. Verify: a test at the terminal seam compares the fixture and reads the server's log.
- [ ] AC4 The ledger row of R16 has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording that no request is sent.

What a replay cannot compare, by decision:
- The descriptions of the bundled prompt commands that stand beside the tool server's prompts in the recording (`{bundledSkillDescription '/loop'}` and the like), which are Ryuzi's own (ADR 0025), and the rows of those that Ryuzi does not ship (ADR 0109; f10-extensions-and-hooks/25 and the tickets after it build all but `/claude-api`).
- The footer row, because Ryuzi has no auto mode (`tests/fixtures/authorization/mode-cycle-no-auto-120x40.json`).

## Edge cases to pin

- `<server>` is the name under `mcpServers` in `.mcp.json` (`probe`), not the server's own `serverInfo.name` (`probe-mcp` in the first fixture).
- A prompt without arguments shows no `(arguments: ...)` suffix.

## Scope

Owns: discovery/mcp-prompt-commands.
Touches shared: the command list (one source), the MCP client's discovery step, `tools/mcp-peer` (prompts only).
Out of scope: running a prompt, `prompts/get` (F11), resources (14).

## Hints (may be stale)

The reference names the command in `chunk-bh762e2f.js`. The discovery step that drops the lists is `discover` in `crates/ryuzi-engine/src/adapters/output/mcp.rs`. The terminal tests that start a project server are in `apps/cli/tests/terminal_mcp.rs`. The fixture's own server is `contributions.runDir["mcp/server.js"]` in the first fixture, which is a model for the prompts' names, descriptions and arguments.

## Open questions

None.
