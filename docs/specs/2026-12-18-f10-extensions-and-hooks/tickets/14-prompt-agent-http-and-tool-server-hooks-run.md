---
id: f10-extensions-and-hooks/14
type: story
title: "Prompt, agent, http and tool server hooks run"
status: ready-for-agent
blocked_by: []
covers: [R24]
areas: [hooks/other-types]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: Prompt, agent, http and tool server hooks run

## Outcome

The `prompt`, `agent`, `http` and `mcp_tool` hook types run, and `allowedHttpHookUrls` and `httpHookAllowedEnvVars` limit what an HTTP hook reaches and sends. Demo path: configure an `http` hook against a local loopback server and read its request.

## Why

`/hooks` shows the four types and nothing runs them. Spec: f10-extensions-and-hooks R24.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the four other hook types is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a `prompt` hook and an `agent` hook, then each runs its verifier and acts on the answer as recorded. Verify: a test at AS1 against the mock Provider.
- [ ] AC3 Given an `http` hook, then it posts the event to its URL, limited by `allowedHttpHookUrls` and by `httpHookAllowedEnvVars`. Verify: a test at AS1 against a loopback server.
- [ ] AC4 Given an `mcp_tool` hook, then it calls the tool server's tool. Verify: a test at AS1 with the mock tool server.
- [ ] AC5 The ledger row of R24 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and a loopback server.

## Scope

Owns: hooks/other-types.
Touches shared: none.
Out of scope: The tool servers themselves (F11). The recording uses only loopback addresses.

## Open questions

None.
