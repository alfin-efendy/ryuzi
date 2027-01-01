---
id: f05-turns-and-streaming/20
type: story
title: "The retry variables and the retry watchdog set the retries and the waits"
status: ready-for-agent
blocked_by: [16]
covers: [R30, R31]
areas: [turn/retry-variables]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: The retry variables and the retry watchdog set the retries and the waits

## Outcome

`RYUZI_MAX_RETRIES`, the overload retry variables and the retry watchdog variables set the number of retries and the waits as the reference clamps and applies them, and an unattended Turn waits through usage and model limits up to the maximum. Demo path: run the new tests and see each recorded wait sequence pass.

## Why

One fixture records the header cap and Ryuzi reads none of the variables, and nothing records the watchdog. Spec: f05-turns-and-streaming R30, R31. ADR 0004 renames the reference's `CLAUDE_CODE_<X>` variables to `RYUZI_<X>`: a recording sets the reference's name, and Ryuzi's test sets the Ryuzi name.

## Interfaces

Consumes (exists at this ticket's base):
- `the consecutive-overload rule` (from 16)
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/print/retry-header-cap.json`, when a 529 carries `retry-after: 61`, then with `RYUZI_OVERLOADED_RETRY_MAX_DELAY_MS` unset the Turn ends after one request with exit status 1, an empty stderr and a result that begins `API Error: 529 RETRY_CAP_ERROR.`, and with `RYUZI_OVERLOADED_RETRY_MAX_DELAY_MS=50000` the second request follows after the header's wait (between 61 and 76.25 s), three `system/api_retry` records of `attempt` 1 announce the remaining wait (the first between 61000 and 76250 ms, each later one 30000 ms less), the reply is `RETRY_CAP_REPLY` and the exit status is 0. Verify: a test at the executable seam compares the fixture.
- [ ] AC2 The reference's behaviour for each of `CLAUDE_CODE_MAX_RETRIES`, `CLAUDE_CODE_OVERLOADED_RETRY_BASE_DELAY_MS`, `CLAUDE_CODE_OVERLOADED_RETRY_MAX_DELAY_MS` and `CLAUDE_CODE_OVERLOADED_RETRY_MAX_WAIT_MS`, set to a value, to zero, to a value above the largest the reference accepts and to an invalid value, with the number of retries, the clamp and the waits, is recorded as a fixture beside the existing ones, through the measuring harness (the pinned reference build 2.1.358 in print mode against the loopback mock Provider, by the rules in `stock/TASK-HEADER.md` of the owner's probe folder). Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC3 The reference's behaviour for `CLAUDE_CODE_RETRY_WATCHDOG`, `CLAUDE_CODE_RETRY_WATCHDOG_SCOPE`, `CLAUDE_CODE_RETRY_WATCHDOG_MAX_WAIT_MS`, `CLAUDE_CODE_RETRY_WATCHDOG_MAX_USAGE_LIMIT_WAIT_MS`, `CLAUDE_CODE_RETRY_WATCHDOG_MAX_SUBAGENT_MODEL_LIMIT_WAIT_MS` and `CLAUDE_CODE_RETRY_WATCHDOG_END_AT_ADMIN_LIMIT`, in an unattended print Turn with an API key that meets a usage limit (a 429 with `anthropic-ratelimit-unified-status: rejected`) and a model limit, is recorded as a fixture beside the existing ones, through the same harness. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC4 Given each recorded variable, with Ryuzi's test setting `RYUZI_<X>` where the recording sets `CLAUDE_CODE_<X>`, then the number of requests, the waits and the exit status equal the recording, within the backoff rule's ranges. Verify: a test at the executable seam compares the fixtures.
- [ ] AC5 The ledger rows of R30 and R31 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. Waits are compared by ranges. Requests are compared by model, stream flag and functional text, and a retried request byte for byte with the first. The system prompt and the tool descriptions are Ryuzi's own wording (ADR 0025) and are not compared by characters.

## Scope

Owns: turn/retry-variables.
Touches shared: `crates/ryuzi-engine/src/domain/retry.rs` (the limits).
Out of scope: the headers (16), the fallback Model (23, 31), and the retries with waits that the reference makes since 2.1.339 after a server error cut off a reply, in print mode and for sub-agents on two cloud platforms: ADR 0009 sends nothing again after content has streamed. `CLAUDE_CODE_RETRY_WATCHDOG_USAGE_LIMIT_RECHECK_MS` is read but not recorded: by the reference's source the recheck sends a probe request only for a claude.ai subscription sign-in, and the harness uses no sign-in, so an API key never reaches it (chunk-apeq4vjx.js, `n$o`, result `skipped_account`).

## Hints (may be stale)

The reference's variable names are in chunk-apeq4vjx.js (`m5r` for the clamp of `CLAUDE_CODE_MAX_RETRIES`, `FR` for the watchdog, `DYe` for the overload wait cap) and are listed in `research/surface.md` of this family.

## Open questions

None.
