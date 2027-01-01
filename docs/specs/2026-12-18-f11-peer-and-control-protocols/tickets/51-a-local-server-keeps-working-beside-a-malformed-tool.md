---
id: f11-peer-and-control-protocols/51
type: bug
title: "A local server keeps working beside a malformed tool and a program it starts"
status: ready-for-agent
blocked_by: []
covers: [R6]
areas: [mcp/stdio-robustness]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 51: A local server keeps working beside a malformed tool and a program it starts

## Outcome

One broken tool definition no longer costs a server its other tools or the Turn its request, a tool that starts another program answers on Windows, and the debug log holds what a local server writes to stderr. Demo path: connect a peer that lists one good tool and one without an input schema, and call the good one.

## Why

The reference mended these faults: 2.1.349 "Fixed an MCP server losing all its tools when one tool is malformed, on Bedrock, Vertex and Foundry, with API keys, and with servers on the newest MCP protocol"; 2.1.340 "Windows: Fixed tools of local Python MCP servers hanging when they start another program, such as Git"; 2.1.353 "Fixed the debug log missing stderr from connected local (stdio) MCP servers". Spec: f11-peer-and-control-protocols R6.

## Current behaviour

Read in `crates/ryuzi-engine/src/adapters/output/mcp.rs` and `crates/ryuzi-engine/src/adapters/output/mcp/stdio.rs`:

- `list_tools` takes `inputSchema` as it comes. A tool without one, or with one that is no object, goes to the Provider as it is, and the Provider refuses the whole request. Only a tool without a name is left out.
- The process starts with a hidden console of its own and a pipe as stdin. A program that the server starts inherits that pipe while the server reads from it. No test shows that such a call is answered on Windows.
- A server's stderr is kept as a tail for the message of a failed start. No line of it reaches the debug log of `--debug`.

To reproduce the first: let a test peer answer `"tools/list"` with `[{"name":"good","inputSchema":{"type":"object"}},{"name":"bad"}]` and read the tools of the next request.

## Interfaces

Consumes (exists at this ticket's base):
- The stdio client and its start of a process (existing).
- The debug log of `--debug`, `--debug-file` and `--debug-to-stderr` (existing, `apps/cli/src/adapters/input/debug.rs`).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-stdio-robustness-print.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with an API key. The cases are (a) a server that lists a good tool beside one without `inputSchema`, one whose `inputSchema` is a string, one whose `inputSchema.type` is not `object`, one whose `name` is a number and one whose `description` is a number, with the tools offered and stderr; (b) `--debug-file` with a server that writes to stderr at its start, during a call and before it ends, with the lines of the log that hold the text. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the server of (a), then its good tool is offered and can be called, each other tool is offered or left out as recorded, and the request holds no tool whose input schema is not an object of type `object`. Verify: a test at AS5 compares the fixture and reads the request.
- [ ] AC3 Given the server of (b) and `--debug-file`, then the log holds its stderr as recorded, with the values masked that ADR 0037 masks in every message. Without a debug option nothing changes. Verify: a test at AS1 compares the fixture and looks for a configured secret in the log.
- [ ] AC4 Given Windows and a stdio server that reads its stdin on one thread while a tool call starts `git --version` with the server's own handles, then the call is answered within 10 seconds. The harness cannot show that the reference hangs no longer, because its peer is no Python program, so the changelog is the source. Verify: a test at AS5 on Windows with a test-local peer. It fails before the change if Ryuzi has the fault, and stays as a guard if it has not.
- [ ] AC5 The ledger row of R6 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: a controlled peer, observed through the requests it receives and the requests of the mock Provider. AS1 for the debug log.

## Scope

Owns: mcp/stdio-robustness.
Touches shared: the debug log (one more source of lines), and the check of a listed tool, which the HTTP client uses too.
Out of scope: two tools with the same full name (15), and a malformed tool definition of a server that the client hosts (38).

## Open questions

None.
