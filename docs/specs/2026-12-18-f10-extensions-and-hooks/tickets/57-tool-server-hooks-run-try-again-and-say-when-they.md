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

An `mcp_tool` hook calls a tool of a configured server with values from the event, calls it again when the server's session has expired, and stops or allows the action as `onFailure` says. Demo path: configure an `mcp_tool` hook on the mock server and read the call it gets.

## Why

`/hooks` shows the type and nothing runs it. Spec: f10-extensions-and-hooks R24. The changelog changed this type four times, and Ryuzi builds the last form:

- 2.1.354: hooks "retry, so they may run twice, instead of blocking when their server restarts or its connection keeps dropping". With `onFailure` `block` they block when the second try fails. The recording saw a second call only after an expired session (pre-expired-once, pre-restart-http). A connection that is lost during a call is not tried again (pre-diefirst-stdio, pre-drop-http, pre-sse-drop-once).
- 2.1.354: they are no longer skipped just after the server's session expired, and no longer stay off after a remote server had refused connections.
- 2.1.353: they "block the action they guard in some cases when their server's connection or session is lost"; `onFailure` `continue` lets the action go ahead. In 2.1.358 a lost connection or session does not block without `block` (pre-drop-stdio, pre-expired-always). Only a tool that needs approval blocks PreToolUse with `continue` (pre-approval-continue).
- 2.1.347: plain text of such a hook on a prompt reaches the Model, as `UserPromptSubmit hook success: <text>` (prompt-plain).

The strings of 2.1.358 hold the notices that say why, such as `its connection dropped` and `its session expired`, and the end `, so this hook gave no verdict.` The recording reached `its session expired` and not `its connection dropped`.

## Interfaces

Consumes (exists at this ticket's base):
- The tool server client, which connects the servers that settings and plugins declare, and its reconnection (existing).
- The reading of a command hook's answer (existing).
- The mock tool server of `apps/cli/tests/common/mcp_peer.rs` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/extensions/mcp-tool-hooks-print.json holds the calls, the notices and the effect of each answer and failure with each value of `onFailure`, the lost and late connections and the `input` replacements, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given an `mcp_tool` hook, then the tool is called once with its `input`, in which `${path}` is replaced from the event's JSON as recorded, and the JSON answer acts as a command hook's does. Verify: a test at AS1 compares the call and the effect.
- [ ] AC3 Given plain text from such a hook on UserPromptSubmit, then the text reaches the Model as `UserPromptSubmit hook success: <text>` in the environment reminder (prompt-plain). Verify: a test at AS1 compares the request.
- [ ] AC4 Given an HTTP server whose session expired, also because it restarted, then the hook is called again, and the second answer counts (pre-expired-once, pre-restart-http). Given a stdio server that exited after a call, then it is started again before the next call (pre-restart-stdio). Verify: a test at AS1 with the mock server counts the calls and compares the effect.
- [ ] AC5 Given a call that still fails, then the action goes on or is stopped as the fixture shows for each failure and each value of `onFailure`, with the recorded notice. Verify: a test at AS1 for each pair compares the fixture.
- [ ] AC6 Given a server that had refused connections, when it accepts them later in the Session, then a later hook calls it (prompt-late-server-20s, pre-late-server-20s). A prompt that follows at once is not yet served (prompt-late-server-0s). Verify: a test at AS1 in one stream-json run with two prompts.
- [ ] AC7 The ledger row of R24 cites the new fixture and tests and loses the `mcp_tool` type from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 and AS5 of the root spec: print runs with the scripted tool server, observed through the calls it logs and the requests to the mock Provider.

## Edge cases to pin

- A tool that answers that it needs a person's approval gives no verdict, because a hook's call cannot ask. It stops a PreToolUse call with every value of `onFailure`: `a PreToolUse mcp_tool hook could not run (...); refusing rather than skipping that gate` (the pre-approval cases). On PostToolUse and UserPromptSubmit it is an ordinary failure.
- With `onFailure` `block`, plain text, an image, `reason` alone and unknown fields count as a failure on PreToolUse and UserPromptSubmit, and not on PostToolUse (pre-plain-block, post-plain-block). PreCompact and WorktreeCreate were not recorded.
- A server of an untrusted workspace is not started for a hook (ADR 0052).
- A hook's call asks no permission, and a deny rule for the tool or for its server does not stop it (pre-denied-tool, pre-denied-server). Ryuzi does the same (D22).
- The tool is called also when the server does not list it (pre-notool).
- In `input`, a string value gets the replacements and a key does not. A missing value or `null` becomes an empty text, a number or a boolean becomes its text, and an object becomes its JSON. A hook without `input` sends no arguments (pre-input, post-input, pre-no-input).
- A blocking notice does not hold the server's text. It says that the details are in the debug log (pre-toolerror-block).
- Any other value of `onFailure` acts as `block` (pre-onfailure-other).
- SessionStart has no tool server hooks. Stop and SessionEnd call them (other-events).
- Two hooks with the same server, tool and `input` call once (pre-duplicate, pre-duplicate-input-differs).

## Scope

Owns: hooks/tool-server.
Touches shared: none.
Out of scope: the tool servers and their sign-in (F11), and the other hook types (14, 56).

## Open questions

None.
