---
id: f11-peer-and-control-protocols/26
type: story
title: "mcp list and mcp get check and print servers"
status: ready-for-agent
blocked_by: []
covers: [R27]
areas: [cli/mcp-list]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: mcp list and mcp get check and print servers

## Outcome

`mcp list` checks and lists every configured server with its state, and `mcp get <name>` prints one server's details, with servers waiting for approval shown as pending and not connected. Demo path: add a stdio server and run `mcp list` and `mcp get`.

## Why

Ryuzi does not run `mcp list` or `mcp get`; `apps/cli/tests/cli_mcp.rs::unsupported_forms_leave_the_peer_for_plain_removal` pins their refusal. Two fixtures record both commands, and no test replays their `list` and `get` steps. Spec: f11-peer-and-control-protocols R27.

## Interfaces

Consumes (exists at this ticket's base):
- The MCP client of stdio, Streamable HTTP and legacy SSE servers, and the project approval state that the shell's `.mcp.json` question records (existing).
- `tools/mcp-peer` with `--listen` (existing).
- The code and tests of the executable as they stand (existing).
Produces:
- `mcp list` and `mcp get`, with their status lines. Ticket 29 adds the refusal text of a server that policy withholds.

## Acceptance criteria

- [ ] AC1 Given servers of each scope and transport, then `mcp list` prints each as `tests/fixtures/protocols/mcp-cli-add-list-get-remove.json` records it (the steps `list` and `list-empty`) and `tests/fixtures/protocols/mcp-cli-stdio-add-list-get-remove.json` records it, in the order user, project, local. The text is compared with `claude` in command hints replaced by `ryuzi` (ADR 0003), and the requests each peer receives equal `peerRequests` of the step, with Ryuzi's client identity (ADR 0037) and `User-Agent: ryuzi/<version>` (ADR 0050, part 1). Verify: a test at AS1 with `tools/mcp-peer` as the servers compares both fixtures.
- [ ] AC2 Given each server of those fixtures, then `mcp get <name>` prints its details as the steps `get-http`, `get-user`, `get-sse-user`, `get-down` and `get-stdio` record, and the missing name as `get-missing` records, with the same substitution. Verify: a test at AS1 compares the fixtures.
- [ ] AC3 Given a `.mcp.json` server that no answer approves, then `mcp list` prints its status as ``⏸ Pending approval (run `ryuzi` here and approve when asked)``, which is the text of 2.1.358 (its strings); the fixtures hold the shorter one of 2.1.337. `mcp get` prints the same text after `Status: `, and the server is not contacted, as the steps `list` and `get-sse-project` record. Given the name is missing and a project server is pending, then stderr carries the awaiting-approval note of `get-missing`. Verify: a test at AS1 compares the fixtures except for that text, which the recording of AC4 holds, and checks that the peer's log holds no request of that server.
- [ ] AC4 The reference's behaviour for the states the two fixtures do not record is recorded as a new fixture beside them, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: a `.mcp.json` server that no answer approves, a server that answers 401 (`tools/mcp-peer --auth`), a stdio server whose process exits at once, a name that is close to a configured one (the reference suggests it with `Did you mean`, `chunk-8k2pt2v3.js`), and more than eight configured names (the reference cuts the list and counts the rest). Given those cases, then stdout, stderr and exit status equal the recording. Verify: manual: the fixture exists and the pull request names the recording steps and the reference build used. A test at AS1 compares the fixture.
- [ ] AC5 The entries `["mcp", "list"]` and `["mcp", "get", "p"]` are removed from `unsupported_forms_leave_the_peer_for_plain_removal` in `apps/cli/tests/cli_mcp.rs`, and the other entries of that test still pass. Verify: `cargo test --test cli_mcp` passes.
- [ ] AC6 The ledger row of R27 in `ledger.md` names the new tests as proof, and its gap names only what ticket 59 builds. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr, the exit status and the requests that `tools/mcp-peer` logs (AS5).

## Scope

Owns: cli/mcp-list.
Touches shared: the `mcp` parser (`Command` and `parse` in `apps/cli/src/adapters/input/cli/mcp.rs`) and `apps/cli/tests/cli_mcp.rs` (its own entries of the refusal test only).
Out of scope: `mcp add` and `mcp remove` (the tickets of R25 and R28), the states disabled, rejected and not checked, the diagnostics section, the hidden secrets and the JSON option (59), what the lines print for a server that managed policy withholds (ticket 29), and a `ws` server (ticket 9).

## Open questions

None.
