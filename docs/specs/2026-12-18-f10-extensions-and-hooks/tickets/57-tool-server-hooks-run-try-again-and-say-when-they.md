---
id: f10-extensions-and-hooks/57
type: story
title: "Tool server hooks run, try again and say when they got no answer"
status: ready-for-agent
blocked_by: []
covers: [R24]
areas: [hooks/tool-server]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 57: Tool server hooks run, try again and say when they got no answer

## Outcome

An `mcp_tool` hook calls a tool of a configured server with values from the event, tries again when the server restarts, and stops or allows the action as `onFailure` says. Demo path: configure an `mcp_tool` hook on the mock server and read the call it gets.

## Why

`/hooks` shows the type and nothing runs it. Spec: f10-extensions-and-hooks R24. The changelog changed this type four times, and Ryuzi builds the last form:

- 2.1.354: hooks "retry, so they may run twice, instead of blocking when their server restarts or its connection keeps dropping". With `onFailure` `block` they block when the second try fails.
- 2.1.354: they are no longer skipped just after the server's session expired, and no longer stay off after a remote server had refused connections.
- 2.1.353: they "block the action they guard in some cases when their server's connection or session is lost"; `onFailure` `continue` lets the action go ahead. The recording shows which cases are left after 2.1.354.
- 2.1.347: plain text of such a hook on a prompt reaches the Model.

The strings of 2.1.358 hold the notices that say why, such as `its connection dropped` and `its session expired`, and the end `, so this hook gave no verdict.`

## Interfaces

Consumes (exists at this ticket's base):
- The tool server client, which connects the servers that settings and plugins declare, and its reconnection (existing).
- The reading of a command hook's answer (existing).
- The mock tool server of `apps/cli/tests/common/mcp_peer.rs` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode, when an `mcp_tool` hook of PreToolUse, PostToolUse and UserPromptSubmit names a tool of a scripted server, then the calls that the server gets, the notices and the effect are recorded for: a JSON deny, a JSON allow, `{}`, plain text, a tool error, an answer after the `timeout`, a server that is not configured, one that never connects, one that restarts between two calls, one that drops the connection at each call, and an HTTP server that answers that the session expired; each failure without `onFailure`, with `continue` and with `block`; and `input` with `${tool_input.command}` and with a path that the event does not have. Verify: the new fixture tests/fixtures/extensions/mcp-tool-hooks-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given an `mcp_tool` hook, then the tool is called once with its `input`, in which `${path}` is replaced from the event's JSON as recorded, and the JSON answer acts as a command hook's does. Verify: a test at AS1 compares the call and the effect.
- [ ] AC3 Given plain text from such a hook on UserPromptSubmit, then the text reaches the Model in the recorded place. Verify: a test at AS1 compares the request.
- [ ] AC4 Given a server that restarts or whose session expired, then the hook is called again, and the second answer counts. Verify: a test at AS1 with the mock server counts two calls and compares the effect.
- [ ] AC5 Given a call that still fails, then the action goes on or is stopped as the fixture shows for each failure and each value of `onFailure`, with the recorded notice. Verify: a test at AS1 for each pair compares the fixture.
- [ ] AC6 Given a server that had refused connections, when it accepts them later in the Session, then the hook is called again. Verify: a test at AS1 in one stream-json run with two prompts.
- [ ] AC7 The ledger row of R24 cites the new fixture and tests and loses the `mcp_tool` type from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 and AS5 of the root spec: print runs with the scripted tool server, observed through the calls it logs and the requests to the mock Provider.

## Edge cases to pin

- A tool that needs a person's approval gives no verdict, because a hook's call cannot ask (the strings of 2.1.358). Ryuzi acts as recorded.
- With `onFailure` `block`, plain text also counts as a failure, but not on PreCompact and WorktreeCreate (the key's schema text, chunk-w5hzhzjk.js).
- A server of an untrusted workspace is not started for a hook (ADR 0052).

## Scope

Owns: hooks/tool-server.
Touches shared: none.
Out of scope: the tool servers and their sign-in (F11), and the other hook types (14, 56).

## Open questions

None.
