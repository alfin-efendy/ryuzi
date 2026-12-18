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
- The tool server client, which connects the servers that settings and plugins declare (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run through the probe harness (see Hints), when a hook of each of the types `prompt`, `agent`, `http` and `mcp_tool` is configured, then each type's request or call, its answer handling, its failures and the notices they cause are recorded as a fixture beside the existing ones in `tests/fixtures/extensions/`, and so are the cases of `allowedHttpHookUrls` and `httpHookAllowedEnvVars`. Every address of the recording is a loopback address. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a `prompt` hook and an `agent` hook, then each runs its verifier through the Provider, with the hook's `prompt` carrying the event's JSON in place of `$ARGUMENTS`, and acts on the answer as recorded: a verdict `ok` false blocks, with the reason fed back, and the turn ends unless the `prompt` hook's `continueOnBlock` is true. The verifier's Model is the hook's `model`, and without one the helper Model, else the Active Model (ADR 0042). The `timeout` of an `agent` hook is 60 seconds by default. Verify: a test at AS1 against the mock Provider compares the verifier's request in its functional part (the Model, the hook's prompt text with the event JSON in place of `$ARGUMENTS`, the answer keys) and the effect of the answer. The instruction text around the hook's prompt is Ryuzi's own wording (ADR 0025), so the test does not compare it.
- [ ] AC3 Given an `http` hook, then it posts the event's JSON to its `url`, with the `headers` of the hook, in which `$VAR` and `${VAR}` are replaced only for the names in the hook's `allowedEnvVars` (and, when `httpHookAllowedEnvVars` is set, only for the names in both lists) and are left as an empty string for every other name. Given `allowedHttpHookUrls` set, then a hook whose `url` matches none of its patterns (`*` is a wildcard) is blocked, an empty list blocks every `http` hook, and an unset key blocks none; the lists of several settings sources are merged. Verify: a test at AS1 against a loopback server compares the request and the blocked cases with the fixture.
- [ ] AC4 Given an `mcp_tool` hook, then it calls the `tool` of the already configured `server` with its `input`, whose string values take `${path}` from the hook's input JSON, and an `onFailure` of `block` stops the action it guards where the default `continue` goes on, as recorded. Verify: a test at AS1 with the mock tool server of `apps/cli/tests/common/mcp_peer.rs` compares the call and the outcome with the fixture.
- [ ] AC5 The ledger row of R24 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests and a loopback server. A hook comes from the user's settings file or from a trusted workspace (ADR 0052).

## Scope

Owns: hooks/other-types.
Touches shared: none.
Out of scope: The tool servers themselves (F11). The recording uses only loopback addresses.

## Hints (may be stale)

The schemas of the four types (their keys `prompt`, `model`, `timeout`, `continueOnBlock`, `url`, `headers`, `allowedEnvVars`, `server`, `tool`, `input` and `onFailure`) are in `chunk-w5hzhzjk.js` of the reference modules, near `x("prompt")`, `x("agent")`, `x("http")` and `x("mcp_tool")`, and the descriptions of the two settings keys sit beside `allowedHttpHookUrls`. The harness answers a request that is not the main Model's with a fixed `ok`; give the hook's `model` the main Model's ID so that the scripted queue answers the verifier, and if that does not work, record what is there and say so. The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`.

## Open questions

None.
