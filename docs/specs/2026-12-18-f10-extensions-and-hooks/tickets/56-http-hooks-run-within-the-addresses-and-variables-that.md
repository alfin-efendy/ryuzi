---
id: f10-extensions-and-hooks/56
type: story
title: "HTTP hooks run within the addresses and variables that settings allow"
status: ready-for-agent
blocked_by: []
covers: [R24]
areas: [hooks/http]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 56: HTTP hooks run within the addresses and variables that settings allow

## Outcome

An `http` hook posts the event's JSON to its address and its answer acts like a command hook's, while `allowedHttpHookUrls` and `httpHookAllowedEnvVars` limit what it reaches and sends. Demo path: configure an `http` hook on a loopback server and read its request.

## Why

`/hooks` shows the type and nothing runs it. Spec: f10-extensions-and-hooks R24. The two hook types that ask a Model stand in 14, the one that calls a tool server in 57.

Static reading of the reference, which the recording confirms or corrects (chunk-w5hzhzjk.js near `x("http")`; chunk-apeq4vjx.js, `qdo`):

- An empty body counts as `{}`. A body that is no JSON is a failure: `HTTP hook must return JSON, but got non-JSON response body: ...`. So is a status outside 200 to 299.
- `onFailure` `block` stops the action when the hook fails, where the default goes on. `if`, `timeout`, `once` and `statusMessage` act as on a command hook.
- A URL list of a file that is not managed does not bind the hooks of managed settings.

The changelog says for 2.1.340: "Fixed HTTP hooks at `localhost` being refused on some computers".

## Interfaces

Consumes (exists at this ticket's base):
- The hook events that Ryuzi runs, and the reading of a command hook's answer (existing).
- The HTTP client and its proxy rules (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode, when an `http` hook of PreToolUse, PostToolUse and UserPromptSubmit points at a loopback server, then its request (method, headers, body) and its effect are recorded for: a deny, an allow, `additionalContext`, an empty body, plain text, status 500, a refused connection and an answer after the `timeout`; the three failures with `onFailure` `block`; `headers` with `$VAR` and `${VAR}` for a name in `allowedEnvVars`, one outside it and one outside `httpHookAllowedEnvVars`; `allowedHttpHookUrls` that fits, that does not fit and that is empty; the addresses `127.0.0.1`, `localhost` and `[::1]`; and `if`, `once` and `statusMessage`. Verify: the new fixture tests/fixtures/extensions/http-hooks-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given an `http` hook, then it posts the event's JSON to its `url` with its `headers`, and the answer acts as the same JSON of a command hook does. Product names in the request's own headers are Ryuzi's (ADR 0037). Verify: a test at AS1 against a loopback server compares the fixture.
- [ ] AC3 Given `$VAR` or `${VAR}` in a header, then it is replaced only for a name that the hook's `allowedEnvVars` holds and, when `httpHookAllowedEnvVars` is set, that list too. Any other name becomes an empty text. Verify: a test at AS1 for each case reads the header.
- [ ] AC4 Given `allowedHttpHookUrls`, then a hook whose `url` fits none of its patterns (`*` is a wildcard) is not sent, an empty list stops every `http` hook, an unset key stops none, and the lists of several settings files add up. Verify: a test at AS1 for each case counts the requests at the server.
- [ ] AC5 Given each failure of the fixture, then the action goes on with the recorded notice, and with `onFailure` `block` it is stopped. Given an empty body, then nothing is stopped. Verify: a test at AS1 for each case compares the fixture.
- [ ] AC6 Given a hook at `localhost`, then it is sent whether the name leads to `127.0.0.1` or to `::1`. Verify: a test at AS1 with a server that listens on one of the two.
- [ ] AC7 The ledger row of R24 cites the new fixture and tests and loses the `http` type and the two lists from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with a loopback server, observed through its log, the requests to the mock Provider and the exit status.

## Edge cases to pin

- A header value with a line break is refused and never sent.
- A redirect is followed or refused as recorded, and it never leads from an allowed address to one that the list does not hold.
- With a proxy and the sandbox of Bash commands on, the reference sends the hook under the sandbox's rules (2.1.339: "list each hook's host in `sandbox.network.allowedDomains`"). Ryuzi has no sandbox before the first release (product-parity/D52), so this case comes with the sandbox, whose rows f08-actions-and-tools/25 holds.

## Scope

Owns: hooks/http.
Touches shared: none.
Out of scope: the hooks that ask a Model (14) and those that call a tool server (57).

## Open questions

None.
