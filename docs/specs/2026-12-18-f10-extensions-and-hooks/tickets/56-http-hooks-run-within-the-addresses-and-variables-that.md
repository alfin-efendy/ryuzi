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

Static reading of the reference (chunk-w5hzhzjk.js near `x("http")`; chunk-apeq4vjx.js, `qdo`). The fixture of AC1 confirms the first two points. The third is not recorded:

- An empty body counts as `{}`. A body that is no JSON object is a failure: `HTTP hook must return JSON, but got non-JSON response body: ...` (pre-text, pre-array), and `HTTP hook must return valid JSON, but parsing failed: ...` (pre-badjson). So is a status outside 200 to 299: `HTTP <status> from <url>` (pre-s500).
- `onFailure` `block` stops the action when the hook fails, where the default goes on. `if` and `statusMessage` act as on a command hook. `once` in a settings file removes neither an `http` hook nor a command hook (once, once-command).
- A URL list of a file that is not managed does not bind the hooks of managed settings.

The changelog says for 2.1.340: "Fixed HTTP hooks at `localhost` being refused on some computers".

## Interfaces

Consumes (exists at this ticket's base):
- The hook events that Ryuzi runs, and the reading of a command hook's answer (existing).
- The HTTP client and its proxy rules (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/extensions/http-hooks-print.json holds the request, each answer and failure with and without `onFailure`, the headers and variables, the URL lists, the addresses and the proxy, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given an `http` hook, then it posts the event's JSON to its `url` with its `headers`, and the answer acts as the same JSON of a command hook does. Product names in the request's own headers are Ryuzi's (ADR 0037). Verify: a test at AS1 against a loopback server compares the fixture.
- [ ] AC3 Given `$VAR` or `${VAR}` in a header, then it is replaced only for a name that the hook's `allowedEnvVars` holds and, when `httpHookAllowedEnvVars` is set, that list too. Any other name becomes an empty text. Verify: a test at AS1 for each case reads the header.
- [ ] AC4 Given `allowedHttpHookUrls`, then a hook whose `url` fits none of its patterns (`*` is a wildcard) is not sent, an empty list stops every `http` hook, an unset key stops none, and the lists of several settings files add up. Verify: a test at AS1 for each case counts the requests at the server.
- [ ] AC5 Given each failure of the fixture, then the action goes on with the recorded records and notice, and with `onFailure` `block` it is stopped. In print, only a PreToolUse failure puts a notice line in the stream (pre-s500, post-s500, prompt-s500). Given an empty body, then nothing is stopped. Verify: a test at AS1 for each case compares the fixture.
- [ ] AC6 Given a hook at `localhost`, then it is sent whether the name leads to `127.0.0.1` or to `::1`. Verify: a test at AS1 with a server that listens on one of the two.
- [ ] AC7 The ledger row of R24 cites the new fixture and tests and loses the `http` type and the two lists from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with a loopback server, observed through its log, the requests to the mock Provider and the exit status.

## Edge cases to pin

- CR, LF and NUL are removed from a header value, and the header is sent (headers-break-literal, headers-break-variable). A header name that is no HTTP token fails the hook (headers-bad-name).
- A redirect (301, 302, 303, 307, 308) is never followed. It is a failure of the hook (pre-r301 to pre-r308, urls-redirect-not-listed).
- With a proxy and the sandbox of Bash commands on, the reference sends the hook under the sandbox's rules (2.1.339: "list each hook's host in `sandbox.network.allowedDomains`"). Ryuzi has no sandbox before the first release (product-parity/D52), so this case comes with the sandbox, whose rows f08-actions-and-tools/25 holds.
- A name in small letters, as `$hook_a`, and `${ HOOK_A }` with spaces stay as text (headers-hook-list). The Provider's API key is never put into a header, also when `allowedEnvVars` holds it (headers-hook-list).
- A URL pattern that ends at the port fits every path of that address. A pattern with a path, also `/`, must fit the whole path and query. A pattern without the port or the scheme does not fit (the urls- cases).
- A URL that the list does not hold is a failure of the hook, so `onFailure` `block` stops the action (urls-no-fit-block, urls-empty-block).
- `127.0.0.1`, `localhost` and `[::1]` do not use the proxy, also when `NO_PROXY` does not name them. Another host uses it with `CONNECT` (the proxy- cases).
- A hook's `Content-Type` and `User-Agent` replace the ordinary ones. Its `Content-Length` and `Transfer-Encoding` are ignored (headers-own).
- Two `http` hooks of one group with the same `url` send one request, with the headers of the second (duplicate-headers-differ).
- An `onFailure` value other than `continue` or `block` on an `http` hook stops every hook of that settings file (onfailure-invalid-other-event).
- `http` hooks do not run on SessionStart. They run on Stop and SessionEnd (other-events).
- In the interactive shell the spinner shows `statusMessage`, a failure shows `<event>:Bash hook failed` with its reason, and a PreToolUse timeout shows no row (the tty- cases).

## Scope

Owns: hooks/http.
Touches shared: none.
Out of scope: the hooks that ask a Model (14) and those that call a tool server (57).

## Open questions

None.
