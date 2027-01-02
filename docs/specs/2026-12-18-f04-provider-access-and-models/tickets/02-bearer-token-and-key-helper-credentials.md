---
id: f04-provider-access-and-models/02
type: story
title: "A bearer token and an apiKeyHelper script authenticate requests"
status: ready-for-agent
blocked_by: []
covers: [R10]
areas: [access/token-and-helper]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: A bearer token and an apiKeyHelper script authenticate requests

## Outcome

A bearer token from the environment and a key from an `apiKeyHelper` script authenticate the Provider requests, and `auth status` names their source, never the credential. Demo path: set `ANTHROPIC_AUTH_TOKEN`, run `ryuzi -p` against the recording endpoint and `ryuzi auth status`, and compare both with the fixtures named below.

## Why

Row R10 is measured: `tests/fixtures/access/auth-token-and-key-helper.json` records `auth status` with each credential, and Ryuzi reads neither. That fixture records no request, and the helper never ran in it. The token's request headers are in the print section of `tests/fixtures/selection/session-naming-helper-variables-120x40.json`. The fixture of AC1 records the helper's request. Spec: f04-provider-access-and-models R10.

Static reading of the reference (`chunk-48dbct1s.js`, `mR` and `Ckc`), which the fixture of AC1 confirms except for the ten minutes: a printed key is kept for five minutes and the script then runs again beside the next request, and `CLAUDE_CODE_API_KEY_HELPER_TTL_MS` changes that time. A run of more than ten minutes is ended. Output of more than one line is refused ("returned output that cannot be used as an API key"). A failure prints a stderr line that starts with `apiKeyHelper failed:`, and the last good key stays in use after a failed renewal. Without the renewal a Session on keys that live a few minutes fails in the middle.

## Interfaces

Consumes (exists at this ticket's base):
- The Anthropic Provider's environment key `ANTHROPIC_API_KEY`, sent as `x-api-key` (existing).
- `auth status` with one entry for each Provider, as JSON and as text (existing).
- The print-mode notice for settings that an untrusted Workspace does not apply (existing, ADR 0006).
Produces (exact, because 03 builds on it):
- The Anthropic entry of `auth status`: `authMethod` is `oauth_token` with no `apiKeySource` for `ANTHROPIC_AUTH_TOKEN`, and `api_key_helper` with `apiKeySource` `apiKeyHelper` for an `apiKeyHelper` script.

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/access/bearer-token-and-key-helper-print.json holds the token, the helper with and without a key or a token, its failures, the 401 answers and the renewal, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given `ANTHROPIC_AUTH_TOKEN` alone, when `ryuzi -p` sends a prompt to the recording endpoint, then the one request carries `Authorization: Bearer` with the token and no `x-api-key`, also at a base URL of the user's own, where only `ANTHROPIC_API_KEY`, an `apiKeyHelper` key or a custom header sets it (changelog 2.1.353). Given `ANTHROPIC_API_KEY` as well, then it carries both, as the print section of `tests/fixtures/selection/session-naming-helper-variables-120x40.json` records. No part of the token appears on stdout, stderr, in the Session record or in a file of the profile (ADR 0054). Verify: a test at the recording endpoint compares the headers the fixture names and searches the output and the profile for the token.
- [ ] AC3 Given an `apiKeyHelper` script in the user's settings file that prints a known key, when `ryuzi -p` sends a prompt, then the script has run once through the system shell, and the request carries the key as the fixture of AC1 records. Given a script that prints nothing or exits with a failure, then the outcome is the one AC1 records. No part of the key appears on stdout, stderr, in the Session record or in a file of the profile. Verify: a test at the recording endpoint, with a script that appends a line to a log beside it, counts the runs and compares the request with the fixture.
- [ ] AC4 Given an untrusted Workspace whose project or local settings file holds `apiKeyHelper`, when `ryuzi -p` runs, then the script does not run, the request carries no key from it, and one stderr line names `apiKeyHelper` and the file that holds it (ADR 0006). The same key in the user's settings file runs the script. Verify: a test in print mode with a log beside the script.
- [ ] AC5 Given `ANTHROPIC_AUTH_TOKEN` alone, when `ryuzi auth status` runs, then the Anthropic entry reads `loggedIn` true, `authMethod` `oauth_token` and no `apiKeySource`, and the exit status is 0. Given an `apiKeyHelper` script alone, then the entry reads `authMethod` `api_key_helper` and `apiKeySource` `apiKeyHelper`, and the script has not run (the fixture records zero runs). The output holds no part of the credential. Verify: a test at the executable seam compares the `auth status` rows of `tests/fixtures/access/auth-token-and-key-helper.json`, cases `token` and `helper`, entry by entry (03 compares the whole output and the text form).
- [ ] AC6 Given `RYUZI_API_KEY_HELPER_TTL_MS` (the reference's `CLAUDE_CODE_API_KEY_HELPER_TTL_MS`, ADR 0004) at a short value, when a request is sent after that time, then it carries the key that is already held and the script starts again beside it, and the next request carries the new key. Given a script that fails from the second run on, then the requests carry the last good key and `-p` prints the recorded line on stderr, which shows no part of a key. Verify: a test at the recording endpoint with three requests compares the cases `helper-ttl-three` and `helper-ttl-fail-three` and counts the runs of the script.
- [ ] AC7 The ledger row of R10 names the new tests as proof, and its only gaps are the start-up warning that 03 builds and the key from a file descriptor that 05 reads. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint. A request's body holds prose that is Ryuzi's own wording (ADR 0025, ADR 0079), so a test compares the headers the fixtures name and the functional part of the body, and never the prose. The comparison of the headers leaves out `Content-Length` and the values that name the product (ADR 0003, ADR 0025). The `auth status` output is observed at AS1.

## Edge cases to pin

- An empty `ANTHROPIC_AUTH_TOKEN` counts as unset, as an empty `ANTHROPIC_API_KEY` does today.
- `CLAUDE_*` variables are never read (ADR 0004), and `ANTHROPIC_AUTH_TOKEN` keeps its name because a Provider owns it.
- A helper's key goes out twice, as `Authorization: Bearer` and as `x-api-key`. With `ANTHROPIC_AUTH_TOKEN` too, the token takes `Authorization` and the helper's key `x-api-key` (cases `helper`, `helper-and-token`).
- The helper wins over `ANTHROPIC_API_KEY`, also when it fails (cases `helper-and-key`, `helper-fail-and-key`).
- A run that fails, prints nothing or prints more than a key does not stop the request. It goes out with `Authorization: Bearer` and an empty `x-api-key`, and stderr reads `apiKeyHelper failed: …` with `exited N: <its stderr>`, `did not return a value` or `returned output that cannot be used as an API key: …`. Spaces and empty lines around the key are cut off (cases `helper-fail`, `helper-nothing`, `helper-two-lines`, `helper-inner-space`, `helper-blank-lines`).
- A 401 or 403 runs the helper again, and the retry carries the new key (cases `helper-401-once`, `helper-403`). With no key, the third 401 ends the run with status 1 and `Your apiKeyHelper script is failing · This usually means you need to re-authenticate with your provider · Run /status to see the script's error output`. The shell shows the same, and `/status` holds an `apiKeyHelper:` row (cases `helper-fail-401`, `tty-helper-fail`). A key that is refused every time ends with `Invalid API key · Fix external API key` after 13 requests (case `helper-401-always`).
- The helper starts when the Session starts, through `cmd.exe` on Windows, in the working folder, and the first request waits for it. After 10 s the footer reads `apiKeyHelper is taking a while (18s)` (cases `helper-shell-form`, `tty-helper-slow`).
- In the reference `-p` runs a helper from project or local settings in an untrusted workspace too. AC4 differs on purpose (ADR 0006). The shell asks for trust first and runs no helper before Yes (cases `helper-in-project-untrusted`, `tty-helper-trust-yes`).

## Scope

Owns: access/token-and-helper.
Touches shared: the Anthropic Provider's credential lane (one new source), the settings reader (one key read), the print-mode notice for withheld settings.
Out of scope: the OAuth token variables and federation (05), the key from a file descriptor (05), the cloud platforms (deferred, R17), the text form of `auth status` and the case of a key with a helper (03), and the start-up warning that the shell shows when a token and a key are both set (03).

## Hints (may be stale)

The environment key is read in `crates/ryuzi-engine/src/adapters/output/anthropic.rs` (`Anthropic::new`) and in `apps/cli/src/main.rs`. The request lanes are chosen in the same adapter. `auth status` is `auth_status` in `apps/cli/src/adapters/input/cli.rs`. The withheld-settings notices are in `apps/cli/src/adapters/input/print.rs` (`untrusted_notices`).

## Open questions

None.
