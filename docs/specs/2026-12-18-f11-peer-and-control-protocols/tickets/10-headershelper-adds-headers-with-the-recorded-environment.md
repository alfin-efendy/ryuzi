---
id: f11-peer-and-control-protocols/10
type: story
title: "headersHelper adds headers with the recorded environment"
status: ready-for-agent
blocked_by: [03, 08, 09]
covers: [R10]
areas: [mcp/headers-helper]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: headersHelper adds headers with the recorded environment

## Outcome

A remote server's `headersHelper` script runs once before the connection and once more when a call is refused, and its JSON headers are merged over the entry's `headers`, for an `http`, an `sse` and a `ws` entry. Demo path: run a print turn with a `headersHelper` and read the headers the peer received.

## Why

After ticket 03 Ryuzi reads `headersHelper` but never runs it. `tests/fixtures/protocols/mcp-http-headers-and-helper-print.json` records the helper in `cases[2]` to `cases[4]`, and only `cases[0]` and `cases[1]` (expansion and a fixed `Authorization`) are compared by a test. `tests/fixtures/protocols/mcp-http-server-403-print.json` records in `cases[5]` that a 403 to a call makes the reference run the helper again and repeat the call in a new session, which ADR 0037 lists as not followed yet. The first fixture does not cover a helper on an `sse` entry, a helper that prints something that is not an object, or a value that is not a string. Spec: f11-peer-and-control-protocols R10.

## Interfaces

Consumes (exists at this ticket's base):
- The parsed and validated entry fields of ticket 03 (`type`, `url`, `headers`, `headersHelper` and the others) (from 03).
- The `headers` of an `sse` entry, sent on `GET /sse` and on each `POST`, with `${VAR}` and `${VAR:-default}` expanded (from 08).
- The `headers` of a `ws` entry, sent with the handshake (from 09).
- The `http` client with the expansion of `headers` and its tests `expansion` and `fixed_authorization` in `apps/cli/tests/mcp_http.rs` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a `headersHelper` is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, for the cases the existing fixture leaves out: a helper in an `sse` entry and in a `ws` entry (the headers each sends), a helper that prints a JSON array, and a helper that prints an object with a value that is not a string. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an `http` entry with `headersHelper` and `headers`, when the client connects, then the script runs once before the transport starts, in the workspace, and its JSON object is merged over the static headers on every request: a name in both takes the helper's value, and static names it does not give are kept. Verify: a test at AS5 compares `cases[2]` of `mcp-http-headers-and-helper-print.json`.
- [ ] AC3 Given that run, then the script's environment holds `RYUZI_MCP_SERVER_NAME` (the server's name), `RYUZI_MCP_SERVER_URL` (its URL) and `RYUZI_ENTRYPOINT` (`sdk-cli` in print mode, as recorded), and Ryuzi adds no variable that starts with `CLAUDE`; neither `CLAUDECODE` nor `RYUZI` is set, and the messaging socket and token are not set (ADR 0050, part 2; ADR 0004). The test's script reads the Ryuzi names where the recording's script reads `CLAUDE_CODE_MCP_SERVER_NAME` and `CLAUDE_CODE_MCP_SERVER_URL`. `AI_AGENT` is neither required nor forbidden here, because f08-actions-and-tools/03 sets it for every program that Ryuzi starts. `COREPACK_ENABLE_AUTO_PIN`, `NoDefaultCurrentDirectoryInExePath` and `SHELL` are neither required nor forbidden, because ADR 0050 leaves them undecided. Verify: a test at AS5 reads the script's log and the names in its environment dump.
- [ ] AC4 Given a script that exits 1, or prints text that is not JSON, then its output is not used, the static headers are sent and the server connects, as `cases[3]` and `cases[4]` record. Verify: a test at AS5 compares both cases.
- [ ] AC5 Given a script that prints a JSON array, or an object with a value that is not a string, then the headers and the server's state are those of the recording of AC1. Verify: a test at AS5 compares the new fixture.
- [ ] AC6 Given a helper in an `sse` entry and in a `ws` entry, then its headers reach `GET /sse` and each `POST`, and the handshake, as the recording of AC1 shows. Verify: a test at AS5 compares the new fixture.
- [ ] AC7 The ledger row of R10 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC8 Given a server with a `headersHelper` that answers a call with 403, then the helper runs once more, a new session is opened with its headers and the call is sent once more, as `cases[5]` of `mcp-http-server-403-print.json` records. A second 403 fails the call. Verify: a test at AS5 compares the case; it replaces `forbidden_call_helper_prefix` in `apps/cli/tests/mcp_http.rs`.

## Test seam

AS5 of the root spec: the controlled peer `tools/mcp-peer`, observed through the requests it receives and the records Ryuzi writes. The existing tests `expansion` and `fixed_authorization` guard the rest of R10 and are not edited; `cargo test --test mcp_http` still passes.

## Scope

Owns: mcp/headers-helper.
Touches shared: none.
Out of scope: the expansion of `${VAR}` in headers (pinned by `apps/cli/tests/mcp_http.rs::expansion`), the sign-in headers (the tickets of R22), running the helper again after a reconnect that no refusal caused, and a helper in a `.mcp.json` entry beyond this rule: it runs only when its server may start (ADR 0052).

## Open questions

None.
