---
id: f04-provider-access-and-models/03
type: story
title: "auth status names every key source as recorded"
status: ready-for-agent
blocked_by: [02]
covers: [R1, R10]
areas: [access/auth-status]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: auth status names every key source as recorded

## Outcome

`auth status`, `auth status --json` and `auth status --text` name every credential source of the Anthropic Provider as the recording does, including a key together with an `apiKeyHelper` script, and send no request. Demo path: run `ryuzi auth status --json` and `ryuzi auth status --text` with each credential of the fixture and compare the Anthropic entry and its lines.

## Why

Row R1 is partial: `tests/fixtures/access/auth-token-and-key-helper.json` is compared by no test. 02 compares the JSON entry of a token alone and of a helper alone. This ticket compares the rest of the fixture, and builds the warning that the shell shows at its start when a token and a key are both set, which `tests/fixtures/selection/session-naming-helper-variables-120x40.json` records. Spec: f04-provider-access-and-models R1, R10.

## Interfaces

Consumes (exists at this ticket's base):
- The Anthropic entry of `auth status`: `authMethod` is `oauth_token` with no `apiKeySource` for `ANTHROPIC_AUTH_TOKEN`, and `api_key_helper` with `apiKeySource` `apiKeyHelper` for an `apiKeyHelper` script (from 02)
- The text form of `auth status`, one line `<Provider name> API key: <variable>` for an environment key (existing, `apps/cli/tests/cli_auth.rs::auth_status_as_text`).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `ANTHROPIC_API_KEY` and an `apiKeyHelper` script, when `ryuzi auth status` runs, then the Anthropic entry reads `authMethod` `api_key_helper` and `apiKeySource` `ANTHROPIC_API_KEY`, as the fixture's case `key and helper` records. Verify: a test at the executable seam compares that entry.
- [ ] AC2 Given each credential case of the fixture (`token`, `helper`, `key and helper`), when `ryuzi auth status --text` runs, then the Anthropic lines are the fixture's lines with the Provider's name in front of each label, as `Anthropic API key:` is today: `Anthropic Auth token: ANTHROPIC_AUTH_TOKEN`; `Anthropic Auth token: apiKeyHelper`; and for both, `Anthropic Auth token: apiKeyHelper` followed by `Anthropic API key: ANTHROPIC_API_KEY`. The exit status is 0 and stderr is empty. The fixture's `Proxy:` line is not compared here (06 owns it). Verify: a test at the executable seam compares the lines.
- [ ] AC3 Given each case, when `auth status` runs in either form, then the helper script has not run, no request and no connection attempt is made, and no part of the token, the key or the helper's key is printed. The fixture's two `CONNECT api.anthropic.com:443` attempts for the case `key and helper` are the reference's remote settings and policy fetches, and Ryuzi never makes them (ADR 0016). Verify: a test at the executable seam with a recording proxy and a script that appends a line to a log: the proxy sees no connection and the log stays absent.
- [ ] AC4 Given `ANTHROPIC_AUTH_TOKEN` and `ANTHROPIC_API_KEY` both set, when the shell starts, then it shows the three rows that `startRows` of `tests/fixtures/selection/session-naming-helper-variables-120x40.json` holds under 6, 7 and 8, which start with `⚠ Both ANTHROPIC_AUTH_TOKEN and ANTHROPIC_API_KEY set · auth may not work as expected`, and no value of either. Given only one of them, then no such row is drawn. Verify: a test at the terminal seam compares the rows.
- [ ] AC5 Given each case of the fixture (`token`, `helper`, `key and helper`), when `ryuzi auth logout` runs, then stdout is `Successfully logged out from your Anthropic account.` and LF, the exit status is 0, the helper script has not run, and the settings file holds the helper as before. Verify: a test at the executable seam compares the fixture's `auth logout` cases.
- [ ] AC6 The ledger row of R1 names the new tests as proof and has no gap, and the row of R10 names the test of AC4 and loses the gap about the warning. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr and the exit status, against the mock Provider. The warning of AC4 is observed at AS2, 120x40. Ryuzi reports each Provider (ADR 0014), so a test compares the Anthropic entry and its lines, and the whole output keeps the form of the existing cases.

## Scope

Owns: access/auth-status.
Touches shared: `apps/cli/tests/cli_auth.rs` (new cases), the text form of `auth status` (one label), the shell's start rows (one warning).
Out of scope: reading the credentials themselves (02), the `Proxy:` and `Additional CA cert(s):` lines (06), and the `/config` row that the warning names (F09).

## Open questions

None.
