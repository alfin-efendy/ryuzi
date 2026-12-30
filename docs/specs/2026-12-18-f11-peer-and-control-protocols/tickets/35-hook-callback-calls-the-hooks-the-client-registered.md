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

A hook that the client registered at `initialize` is called back with `hook_callback` when its event runs, and the client's answer is used as the hook's output. Demo path: register a `PreToolUse` callback at `initialize`, let the Model call a tool, and answer the `hook_callback` request.

## Why

Nothing records `hook_callback`, and Ryuzi runs only the command hooks of its settings files. Spec: f11-peer-and-control-protocols R44.

## Interfaces

Consumes (exists at this ticket's base):
- The client state registered by `initialize`: its `hooks` (event name to matchers with `hookCallbackIds` and an optional `timeout`), SDK servers, agents and output schema (from 32).
- The writer of a `control_request` of Ryuzi's own, with a new `request_id`, that waits for the client's `control_response` with that `request_id` and ends the wait when stdin closes (from 02, through 32).
- The hook runner and its events `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure` and `Stop`, and the reader of a command hook's JSON output (existing). Events that f10-extensions-and-hooks adds later reach a callback through the same runner.
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `hook_callback` is recorded as the fixture tests/fixtures/protocols/stream-json-control-hook-callback.json, through the comparator probe harness of `stock/TASK-HEADER.md`: a scripted stream-json client on piped stdin and stdout, the scripted mock Provider on loopback (`tools/mock-provider/README.md`), no sign-in and nothing read from the user's home. The cases are one registered callback for each event Ryuzi runs (`SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `Stop`), each with (a) an answer that allows, (b) an answer that blocks, (c) an `error` `control_response`, (d) no answer within the registered `timeout` of 1 second, and (e) stdin closed while the request waits. The tool call of the `PreToolUse` and `PostToolUse` cases is a `Write`, so that no shell command runs. The raw capture stays outside the repository; the fixture names its evidence ID and lists in `coverage` what it does not cover. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a registered hook, when its event runs, then the client receives one `control_request` with `request_id` a new UUID and `request.subtype` `hook_callback`, whose `callback_id` is the registered id and whose `input` and `tool_use_id` are those of the recording, and the Turn does not go on before the answer. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given the client's `success` answer, then it is used as the hook's output: the keys of a command hook's JSON output decide the call as the recording shows for (a) and (b). Verify: a test at AS1 compares the fixture and reads the workspace after the run.
- [ ] AC4 Given an `error` answer, no answer within the `timeout`, or stdin closed while the request waits, then the Turn goes on as the recording shows for (c), (d) and (e), and no uncorrelated line is written. Verify: a test at AS1 compares the fixture.
- [ ] AC5 The ledger row of R44 in `ledger.md` has the state `delivered`, names the new tests as proof and has no gap, `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Edge cases to pin

- The `issued_at` and `deadline_ms` members, if the reference sends them, are timestamps and are not compared.
- An event that Ryuzi does not run yet is not recorded here. It reaches a callback through the same runner once F10 builds it.

## Scope

Owns: control/hook-callback.
Touches shared: the hook runner (one new kind of handler beside the command handler).
Out of scope: the hook events themselves and the keys of a hook's JSON output (F10).

## Open questions

None.
