---
id: f11-peer-and-control-protocols/34
type: story
title: "The client answers permission questions and sets the permission mode"
status: ready-for-agent
blocked_by: [02]
covers: [R43]
areas: [control/permissions]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: The client answers permission questions and sets the permission mode

## Outcome

The client answers `can_use_tool`, sets the permission mode, lists the live rules and overrides a server's tool permissions; a reply with an unknown `request_id` is ignored. Demo path: run with `--permission-prompt-tool stdio`, let the Model call `Bash` with `mkdir marker`, and answer the `can_use_tool` request.

## Why

Ryuzi parses `--permission-prompt-tool` and refuses it (`ryuzi: unsupported invocation`), and it has no `set_permission_mode`. `can_use_tool` and `set_permission_mode` are recorded in `tests/fixtures/protocols/stream-json-control-requests.json`; `list_permission_rules`, `set_mcp_permission_mode_override` and the mode refusals of the bypass options are not. Spec: f11-peer-and-control-protocols R43.

## Interfaces

Consumes (exists at this ticket's base):
- The reader of `control_request` lines and the writer of `control_response` (from 02). It also writes a `control_request` of its own with a new `request_id`, hands the client's `control_response` with that `request_id` to the caller that waits, ignores one with another `request_id`, and ends every waiting caller when stdin closes.
- The permission modes `default`, `acceptEdits`, `plan`, `dontAsk` and `bypassPermissions`, with `manual` as another name of `default` (existing).
- The permission question of a call and its answers `Yes`, `YesWith`, `No` and `NoWith`; print mode answers it `Unanswerable` today (existing).
- Tool servers started from `--mcp-config` and their tools named `mcp__<server>__<tool>` (existing).
Produces:
- `the wait of one can_use_tool request for its reply, with the plain allow and the plain deny`

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the requests below is recorded as the fixture tests/fixtures/protocols/stream-json-control-permissions.json, through the comparator probe harness of `stock/TASK-HEADER.md`: a scripted stream-json client on piped stdin and stdout, the scripted mock Provider on loopback (`tools/mock-provider/README.md`), no sign-in and nothing read from the user's home. The cases are (a) `set_permission_mode` with each of `default`, `manual`, `acceptEdits`, `plan`, `dontAsk`, `bypassPermissions` and `auto`, with and without `--dangerously-skip-permissions`, and with `permissions.disableBypassPermissionsMode` set to `disable` in the user settings; (b) `list_permission_rules` with one `--allowedTools` rule, one rule in the local settings file and one session approval; (c) `set_mcp_permission_mode_override` for a stdio server of `tools/mcp-peer` with `default`, `auto`, `null` and a mode the reference refuses; (d) `can_use_tool` for a tool of that server (the `mcp_server` member). A case that runs a shell command is written and, if the harness's command sandbox cannot run it, listed under "To be run outside the sandbox". The raw capture stays outside the repository; the fixture names its evidence ID and lists in `coverage` what it does not cover. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `--permission-prompt-tool stdio` and a call of `Bash` with `{"command":"mkdir marker","description":"Create a marker directory"}` that needs approval, when the Model makes it, then the client receives one `control_request` with `request_id` a new UUID and `request.subtype` `can_use_tool`, whose members are `tool_name` `Bash`, `display_name` `Bash`, `input`, `description`, `permission_suggestions`, `blocked_path` and `tool_use_id`, in the shape of the case "can_use_tool with --permission-prompt-tool stdio: allow" of the fixture, and the call does not run before the answer. The members keep the reference's names (ADR 0037); the suggestions are the offers of Ryuzi's own permission prompt in the reference's `addRules`, `addDirectories` and `setMode` forms. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given the request of AC2, when the client replies `{"type":"control_response","response":{"subtype":"success","request_id":"<that id>","response":{"behavior":"allow","updatedInput":{...}}}}`, then the call runs, its result is `(Bash completed with no output)` with `is_error` false, `marker/` exists in the workspace and the process exits 0. Given the reply `{"behavior":"deny","message":"Denied by the c11 client."}`, then the result is `Denied by the c11 client.` with `is_error` true, the final `result` is `success` with the call in `permission_denials`, and no folder is made. Verify: a test at AS1 compares the cases "allow" and "deny".
- [ ] AC4 Given a reply with the unknown `request_id` `c11-wrong-request-id`, then nothing is written to stdout or stderr and the request stays pending; a right reply 1.5 seconds later runs the call as in AC3. Given stdin closed while the request is pending, then the call's result is `Tool permission request failed: AbortError: Tool permission stream closed before response received` with `is_error` true, the Turn completes with a `success` result that lists the call in `permission_denials`, and the process exits 0. Verify: a test at AS1 compares the two cases of the fixture.
- [ ] AC5 Given `set_permission_mode` with `acceptEdits`, then the reply is `{"mode":"acceptEdits"}` with `request_id` of the request and the next `Write` runs without a question; sent before the first user record, it makes the first `system/init` carry `permissionMode` `acceptEdits`, and the `system/status` record with a null status and the new `permissionMode` stands between the reply and `system/init`, as the fixture holds it (the gap of f01/R31). Given the mode `nope` or `auto`, then the reply is an `error` with `error_code` `invalid_mode` and the `error` text `Cannot set permission mode: must be one of acceptEdits, bypassPermissions, default, dontAsk, plan`, which is the reference's text without `auto` because Ryuzi offers no auto mode (ADR 0025). `manual` sets `default`. Verify: a test at AS1 compares the fixture.
- [ ] AC6 Given `set_permission_mode` with `bypassPermissions` in a run that was not started with `--dangerously-skip-permissions`, then the reply is an `error` with `error_code` `bypass_not_launched` and the text `Cannot set permission mode to bypassPermissions because the session was not launched with --dangerously-skip-permissions`, and the mode does not change. With `permissions.disableBypassPermissionsMode` set to `disable`, the error code is `bypass_disabled` and the text is `Cannot set permission mode to bypassPermissions because it is disabled by settings or configuration`. A run that was started with `--dangerously-skip-permissions` accepts the mode. Verify: a test at AS1 compares the fixture and checks that no call is allowed after a refused request.
- [ ] AC7 Given `list_permission_rules` and `set_mcp_permission_mode_override`, then each reply equals the new recording by its keys, with the rules and their sources of Ryuzi's own settings files (ADR 0005), an override of `auto` is refused as an unoffered mode is (ADR 0025), and no request grants a permission that a rule or the mode does not. Verify: a test at AS1 and AS5 compares the new fixture.
- [ ] AC8 The ledger row of R43 in `ledger.md` names the new tests as proof, and its gap names only the replies that ticket 54 builds, `make docs-index` was run and its `index.md` is committed. Verify: read the row, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it. The override and the tool-server case use a stdio server of `tools/mcp-peer` (AS5).

## Edge cases to pin

- A `can_use_tool` request carries the reference's UUID `request_id`; the fixture writes it as `{uuid}`, and the client echoes it.
- A mode set between two Turns applies from the next tool call (the register's row of the control requests).

## Scope

Owns: control/permissions.
Touches shared: the dispatch of `--permission-prompt-tool`. This ticket makes the value `stdio` act; the values that name a tool of a tool server are built by f08-actions-and-tools/15, which changes the same option, so each ticket keeps the other's value working.
Out of scope: a reply with `updatedPermissions`, with another `updatedInput`, with `interrupt` or of subtype `error` (54), the parse of the option (F01), the prompts and the named-tool values of `--permission-prompt-tool` (F08), the permission rules themselves (F09), and the `ultraplan` member of `set_permission_mode` (hosted; not recorded).

## Hints (may be stale)

The mode refusals are in the reference's `chunk-cw4tx8gp.js` (`$Se`). The permission question and its answers are `Answer` in `crates/ryuzi-engine/src/application/tools.rs`; the modes are `Mode` in `crates/ryuzi-engine/src/domain/permission.rs`.

## Open questions

None.
