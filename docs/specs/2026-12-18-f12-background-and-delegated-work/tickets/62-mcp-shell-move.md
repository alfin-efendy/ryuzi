---
id: f12-background-and-delegated-work/62
type: story
title: "Move a slow MCP call in the shell"
status: ready-for-agent
blocked_by: [15]
covers: [R36]
areas: [mcp-shell-move]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 62: Move a slow MCP call in the shell

## Outcome

Demo path: Keep a tool call open past the shell timer and inspect its completion.

## Why

The interactive timer also applies without the print switch. Spec: f12-background-and-delegated-work R36.

## Interfaces

Consumes (exists at this ticket's base):
- `MCP Task lookup by local id with server id, polling status, result and cancellation` (from 15)
- The shell Task display (existing).
Produces (exact, because later tickets and the ledger build on it):
- Shell display of the pending call and its result

## Acceptance criteria

- [ ] AC1 Given a slow stdio call with no switches, hold the result past the 120000 ms default in `chunk-t1jddts1.js` (ke, he). Record a control completed before expiry, a slow ordinary call and a task-capable peer in `bg-mcp-task-tty-120x40.json`. Match the move, visible state and eventual result or continued foreground wait for each. Verify: AS2 conhost replay plus AS3 request order and one result per call. Set both case timeout and step waits above the hold.
- [ ] AC2 Add 62 proof and close R36 only with all sibling proof and no remaining gaps including F01 and F02. Name the delivering ticket on closure. Keep prior proof, regenerate and commit the index. Verify: run `make docs-index` and `make docs-check` and inspect the ledger diff.

## Test seam

Use an absolute py314 python.exe with a script argument via `--mcp-config` and no shell prefix. `chunk-bh762e2f.js` uses shell false in StdioClientTransport.start and cm exempts resolved .exe files. Script the stdio peer locally. Save its methods, ids, parameters and replies with the mock Provider trace under tests/fixtures/background/. Check Task identity, status and completion facts.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Keep print and terminal cases separate. Build the recorded behaviour and report any difference from this ticket. Stop and report a conflict with source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

Compare names, schemas, parsed text and visible output exactly with ADRs 0001 and 0003. Map CLAUDE_CODE_* and CLAUDE_* to RYUZI_* and .claude/ to .ryuzi/ (ADRs 0004 and 0005). Write Model guidance in Ryuzi’s words and test its facts (ADRs 0025 and 0079).

## Scope

Owns: mcp-shell-move.
Touches shared: shell Task display.
Out of scope: F02 keybindings.

## Open questions

None.
