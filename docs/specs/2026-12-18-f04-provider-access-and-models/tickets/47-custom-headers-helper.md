---
id: f04-provider-access-and-models/47
type: story
title: "customHeadersHelper adds the headers a command prints to the model requests"
status: ready-for-agent
blocked_by: []
covers: [R69]
areas: [access/headers-helper]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 47: customHeadersHelper adds the headers a command prints to the model requests

## Outcome

`customHeadersHelper` names a command whose printed headers go with each model request, for a gateway that needs a short-lived token. Demo path: set it in the user's settings to a script that prints `{"X-Gateway-Token":"abc"}`, run `ryuzi -p` at a recording endpoint, and read the header.

## Why

The setting is new in 2.1.341 (changelog: "a setting for a command that adds HTTP headers to model requests, for gateways that need a short-lived token"). Ryuzi has `ANTHROPIC_CUSTOM_HEADERS` for fixed values only. Spec: f04-provider-access-and-models R69.

The setting's own text in the strings of 2.1.358 fixes most of the behaviour:

- The command prints a JSON object of header names and values.
- It runs again in the background after 5 minutes, or after `CLAUDE_CODE_CUSTOM_HEADERS_HELPER_TTL_MS`. Requests wait for a new run shortly before a JWT it printed expires, and after a 401 or 403.
- Its headers override those of `ANTHROPIC_CUSTOM_HEADERS`. A run that prints `Authorization`, `Host`, `x-api-key`, `If-*` or `anthropic-*` fails.
- A failed background run keeps the previous headers. After any other failed run the requests go without its headers.
- Requests that carry its headers follow no redirect.
- It is read from managed and user settings only. An empty string in `--settings` turns off the one of the user's settings. When managed settings set `ANTHROPIC_CUSTOM_HEADERS`, only a managed helper runs.

## Interfaces

Consumes (exists at this ticket's base):
- The request head of the Anthropic Provider with the headers of `ANTHROPIC_CUSTOM_HEADERS` (existing).
- The settings reader with its sources, and the print-mode notice for settings that are not applied (existing, ADR 0006).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` in print mode, with a script that appends a line to a log and prints: one header; a header that `ANTHROPIC_CUSTOM_HEADERS` also sets; `Authorization`; text that is no JSON object; a value with a line break; nothing, with exit status 1. Two more cases have a second prompt after a short `CLAUDE_CODE_CUSTOM_HEADERS_HELPER_TTL_MS`, once with a script that fails the second time, and two have a mock Provider that answers 401 once and one that answers a redirect. The fixture holds the headers of each request, the runs of the script, stderr and the exit status. The script runs through the system shell, so the cases may have to run outside the sandbox. Verify: manual: the new fixture tests/fixtures/access/custom-headers-helper-print.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the helper in the user's settings, when `ryuzi -p` sends a prompt, then the request carries the printed headers, over those of `ANTHROPIC_CUSTOM_HEADERS`, and the helper requests of the same Provider carry them too. Verify: a test at the recording endpoint compares the fixture.
- [ ] AC3 Given output that the reference refuses, then the request goes without the helper's headers, and stderr holds the recorded line that starts with `customHeadersHelper failed:` and shows no value. Verify: a test at the executable seam compares each refused case.
- [ ] AC4 Given `RYUZI_CUSTOM_HEADERS_HELPER_TTL_MS` (ADR 0004) at a short value, a JWT that is about to expire, or a 401 or 403 answer, then the command runs again as recorded, and a failed background run keeps the previous headers. Verify: a test at the recording endpoint counts the runs and compares the headers.
- [ ] AC5 Given a redirect as the answer, then no second request is sent. Verify: a test with a mock Provider that redirects to a second port and counts its connections.
- [ ] AC6 Given the key in a project or local settings file, trusted or not, then the command does not run and one stderr line names the key and the file (ADR 0006). Given `--settings '{"customHeadersHelper":""}'` beside a helper in the user's settings, then no command runs and the requests carry none of its headers. Given a request to another Provider than Anthropic, then it carries none of the headers. Verify: print-mode tests with a log beside the script, and one with a mock OpenAI Provider.
- [ ] AC7 No header value that the command printed appears on a screen, in a log, in the Session record or in an export. The ledger row of R69 names the new tests as proof and has no gap but the managed source, which waits for f09-settings-and-policy/26. Verify: a test searches the output and the profile for the value, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination and the headers of each request are observed on the endpoint. Stderr and the exit status are observed at AS1.

## Edge cases to pin

- A name that differs from a refused one only in its case is refused.
- The command needs more than one second: the first request waits for it, and a later background run delays no request.

## Scope

Owns: access/headers-helper.
Touches shared: the request head of the Anthropic Provider, and the runner that `apiKeyHelper` (02) also needs. Whichever ticket lands second uses the first one's.
Out of scope: `ANTHROPIC_CUSTOM_HEADERS` (delivered, R40), `proxyAuthHelper` (06), the headers of a tool server (F11), and the organization gateway's sign-in and settings requests, which the same text names (R21).

## Hints (may be stale)

The headers belong to the gateway in front of Anthropic's API, so they go to no other Provider. The name of the product variable follows ADR 0004.

## Open questions

None.
