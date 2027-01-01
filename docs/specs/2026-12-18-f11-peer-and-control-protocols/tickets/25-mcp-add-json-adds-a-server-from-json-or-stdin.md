---
id: f11-peer-and-control-protocols/25
type: story
title: "mcp add-json adds a server from JSON or stdin"
status: ready-for-agent
blocked_by: [03, 21, 29]
covers: [R26]
areas: [cli/mcp-add-json]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: mcp add-json adds a server from JSON or stdin

## Outcome

`mcp add-json <name> <json>` adds a server from a JSON string, or from stdin with `-`, to a scope named by `-s` (`local` by default), and `--client-secret` saves the server's sign-in client secret. Demo path: pipe a server entry to `mcp add-json name -` and read the settings file.

## Why

`tests/fixtures/protocols/mcp-cli-add-json-shadow.json` records `mcp add-json` for a stdio server in the three scopes, and nothing records its other forms. Ryuzi only knows the name (`apps/cli/src/adapters/input/cli/hidden.rs`), and `apps/cli/tests/cli_mcp.rs::unsupported_forms_leave_the_peer_for_plain_removal` pins its refusal. The reference checks the entry with the schema of `--mcp-config` and with the managed policy before it writes (`chunk-apeq4vjx.js`, the function that both `mcp add` and `mcp add-json` call). Spec: f11-peer-and-control-protocols R26.

## Interfaces

Consumes (exists at this ticket's base):
- `--mcp-config` (from 03): the parsed and validated server entry, with the fields per `type`.
- `per-server sign-in state in the protected store of ADR 0050` (from 21): where `--client-secret` keeps the secret.
- The check that managed policy runs before `mcp add` writes an entry, which ticket 29 adds to the write path of `mcp add` (from 29).
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `mcp add-json` is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. Each step is one print-mode run of the harness whose `stdin` is the JSON text. The cases are: (a) a string argument for an `http`, an `sse` and a `ws` entry, with `-s` for each scope (the stdio entry is recorded); (b) `-` with the JSON on stdin, with an empty stdin, with a stdin of more than 1 MiB, and with `CLAUDE_CODE_CHILD_SESSION` set; (c) JSON that is invalid, `null`, not an object, an object with a `url` and no `type`, an object wrapped in `mcpServers`, an object with an unknown `type`, and an entry that fails its schema; (d) a name outside letters, digits, `-` and `_`, a reserved name, and a name that exists in the scope; (e) `--client-secret` with `MCP_CLIENT_SECRET` set, for an entry with and without `oauth.clientId`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a valid JSON string or stdin, then stdout, stderr, exit status and the entry written to the scope equal case (a), case (b) and the three `add-json` steps of `mcp-cli-add-json-shadow.json`, including the line `Added <type> MCP server <name> to <scope> config`. An entry of type `ws` is written as recorded although Ryuzi has no WebSocket client until ticket 9. Verify: a test at AS1 compares the fixtures.
- [ ] AC3 Given the invalid input of cases (b) to (d), then stderr and exit status equal the recording and no file changes. The texts name the product only in `Claude Code session`, which becomes `Ryuzi session` (ADR 0003); the other texts are kept (ADR 0025, short functional texts). Verify: a test at AS1 compares the fixtures.
- [ ] AC4 Given `RYUZI_CHILD_SESSION` set where the recording sets `CLAUDE_CODE_CHILD_SESSION` (ADR 0004), then `-` is refused as case (b) records and a string argument is still accepted. Verify: a test at AS1 compares the fixture.
- [ ] AC5 Given `--client-secret` with an entry that has `oauth.clientId`, then the secret is saved in the protected store under the server's scope and appears in no file under the profile or the workspace (ADR 0050, part 3). Verify: a test at AS1 reads every file of the profile and the workspace after the run, and a unit test reads the store.
- [ ] AC6 Given a name or entry that managed policy refuses, then `mcp add-json` ends as `mcp add` does for it in the recording of ticket 29. Verify: a test at AS1 compares that fixture.
- [ ] AC7 The entry `["mcp", "add-json", "p", "{}"]` is removed from `unsupported_forms_leave_the_peer_for_plain_removal` in `apps/cli/tests/cli_mcp.rs`, and the other entries of that test still pass. Verify: `cargo test --test cli_mcp` passes.
- [ ] AC8 The ledger row of R26 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr, the exit status and the settings files. A unit test of the store for AC5.

## Scope

Owns: cli/mcp-add-json.
Touches shared: the `mcp` parser (`Command` and `parse` in `apps/cli/src/adapters/input/cli/mcp.rs`) and `apps/cli/tests/cli_mcp.rs` (its own entry of the refusal test only).
Out of scope: `mcp add` (the ticket of R25) and the managed policy itself (ticket 29).

## Open questions

None.
