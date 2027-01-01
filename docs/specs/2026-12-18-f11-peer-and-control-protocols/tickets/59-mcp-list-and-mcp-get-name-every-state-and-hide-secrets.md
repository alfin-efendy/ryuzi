---
id: f11-peer-and-control-protocols/59
type: story
title: "mcp list and mcp get name every state of a server and hide its secrets"
status: ready-for-agent
blocked_by: [26, 55]
covers: [R27]
areas: [cli/mcp-states]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 59: mcp list and mcp get name every state of a server and hide its secrets

## Outcome

`mcp list` and `mcp get` say why a server is not connected, `mcp list` names a server that is defined twice, and neither prints a secret. Demo path: add an HTTP server with an `Authorization` header and run `mcp get`: the value reads `[REDACTED]`.

## Why

Ticket 26 builds both commands for the states that two recordings hold. These are left:

- The states of chunk-ra28q5dq.js: `Disabled for this project (re-enable via /mcp)`, `Rejected (see disabledMcpjsonServers in settings)`, ``Not checked (folder not trusted; run `claude` here)`` and a server whose tools could not be listed, and the `OAuth:` and `Timeout:` lines of `mcp get`.
- The section `MCP config diagnostics` with `[Conflicting scopes]`, which `tests/fixtures/protocols/mcp-cli-add-json-shadow.json` records (step `list`).
- 2.1.346: "Changed `claude mcp get` to hide secret header and environment values, such as `Authorization` tokens; scripts that read them now get `[REDACTED]`". Which names count as secret stands in no text.
- 2.1.354: both commands no longer show raw HTML of a server's error page.
- An option of `mcp list` that the changelog does not name: the strings of 2.1.358 hold the description `Write one line of JSON per server` among those of the `mcp` commands, and 2.1.337 does not.

Spec: f11-peer-and-control-protocols R27.

## Interfaces

Consumes (exists at this ticket's base):
- `mcp list` and `mcp get`, with their status lines (from 26).
- `the one-line reason of a failed sign-in, which never holds the server's page` (from 55)
- The disabled servers of a project and the answers of the `.mcp.json` question (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as tests/fixtures/protocols/mcp-cli-states.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, one print-mode run for each step. The steps are (a) `mcp list` and `mcp get` for a disabled server, a rejected and a waiting `.mcp.json` server, a stdio server in a folder that is not trusted, and a server that connects and then fails `"tools/list"`; (b) `mcp get` for entries whose `env` and `headers` hold `Authorization`, `Proxy-Authorization`, `Cookie`, `X-Api-Key`, `X-Test`, `API_KEY`, `GITHUB_TOKEN`, `DB_PASSWORD`, `LANG` and a `${VAR}`, and the output of `mcp add` for the same headers; (c) `mcp get` for an entry with `oauth` and with `timeout`; (d) `mcp list --help`, and `mcp list` with the option that writes JSON, for every state of (a) and for an empty profile; (e) both commands for a server whose registration answers with an HTML page. Verify: manual: the fixture exists, `make docs-check` accepts it, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each state of (a), then the two commands print the recorded line, `claude` read as `ryuzi` (ADR 0003), and a server that is disabled, rejected, waiting or not checked is not contacted. Verify: a test at AS1 compares the fixture and reads the peer's log.
- [ ] AC3 Given one name in three scopes with different endpoints, then `mcp list` ends with the section of `mcp-cli-add-json-shadow.json` and uses the local entry. Verify: a test at AS1 compares the step `list` of that fixture.
- [ ] AC4 Given the values of (b), then each that the reference hides reads `[REDACTED]`, and no other output of the two commands, stderr included, holds it. Ryuzi also hides a value that its own secret patterns match (ADR 0037, masking), where the reference shows it. Verify: a test at AS1 compares the fixture and looks for each secret.
- [ ] AC5 Given the JSON option of (d), then stdout holds one JSON object for each server with the recorded keys, and the same secrets are hidden. Verify: a test at AS1 compares the fixture.
- [ ] AC6 Given (c) and (e), then the lines are as recorded, and no part of the page is printed. Verify: a test at AS1 compares the fixture.
- [ ] AC7 The ledger row of R27 in `ledger.md` has the state `delivered` with the tests of 26 and of this ticket as proof and no gap. `research/surface.md` has a row for the JSON option with its flag. Verify: `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr, the exit status and the requests that `tools/mcp-peer` logs (AS5).

## Scope

Owns: cli/mcp-states.
Touches shared: the `mcp` parser (`Command` and `parse` in `apps/cli/src/adapters/input/cli/mcp.rs`), which the other `mcp` tickets change too.
Out of scope: a server that managed policy withholds (29) and a `ws` server (09). When (b) shows that `mcp add` hides a header too, this ticket changes that line of `mcp add`.

## Open questions

None.
