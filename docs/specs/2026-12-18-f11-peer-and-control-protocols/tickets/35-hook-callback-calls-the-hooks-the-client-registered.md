---
id: f11-peer-and-control-protocols/35
type: story
title: "hook_callback calls the hooks the client registered"
status: ready-for-agent
blocked_by: [32]
covers: [R44]
areas: [control/hook-callback]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: hook_callback calls the hooks the client registered

## Outcome

A hook that the client registered at `initialize` is called back with `hook_callback`, and the answer is used as the hook's output. Demo path: register a PreToolUse callback and let the Model call a tool.

## Why

Nothing records `hook_callback`. Spec: f11-peer-and-control-protocols R44.

## Interfaces

Consumes (exists at this ticket's base):
- The client state registered by `initialize` in ticket 32 (hooks, SDK servers, agents, output schema).
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `hook_callback` for a registered hook, with an answer, an error and no answer is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a registered hook, then the client gets `hook_callback` with the recorded input and its answer is used as the hook's output. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given an error or no answer, then the Turn goes on as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R44 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Scope

Owns: control/hook-callback.
Touches shared: none.
Out of scope: the hook events themselves (F10).

## Open questions

None.
