---
id: f05-turns-and-streaming/17
type: story
title: "The interactive retry row and the limit labels match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R25, R27]
areas: [turn/retry-row]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: The interactive retry row and the limit labels match their fixtures

## Outcome

While an interactive Turn waits to retry, the spinner row counts down and its label follows the recorded error, the `5-hour limit reached` and `Weekly limit reached` labels with their reset time included. Demo path: run the new terminal tests and see each recorded frame pass.

## Why

Five fixtures are compared by no test, and the first test of R25 fails under load. Spec: f05-turns-and-streaming R25, R27.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given both variants of `tests/fixtures/terminal/reset-then-retry-120x40.json`, when the connection is reset after `message_start`, then the spinner row reads `✻ API error · retrying in 1s · attempt 1/10` and then `✻ API error · retrying… · attempt 1/10`, the retry is sent after the first backoff wait with an identical history, and `● Hello world.` with the completion row follows. When the connection is reset on every attempt, the fourth wait reads `✻ Connection dropped (ECONNRESET) · retrying in 5s · attempt 4/10`, and Esc there ends the Turn at once with no interruption row and no further request, clears the prompt and retry rows and puts `Say hello.` back in the composer. Given the three variants of `tests/fixtures/terminal/rate-limit-429-120x40.json`, when a 429 is answered, then the row reads `✻ API error · retrying in 1s · attempt 1/10` and counts down for each attempt, the composer keeps focus, with `retry-after: 2` the countdown starts at 3s (2s when less than 2 s remain at the first redraw), and from attempt 3 the label is the formatted error `✻ 429 mock-provider: rate limited · retrying in {n}s · attempt 3/10`. Verify: a test at the interactive seam compares both fixtures.
- [ ] AC2 Given both variants of `tests/fixtures/terminal/retry-after-http-date-529-500-120x40.json` and the variants `529-x-should-retry-true-then-reply` and `529-x-should-retry-false` of `tests/fixtures/terminal/x-should-retry-529-and-true-120x40.json`, when the headers change the wait, then an HTTP-date `retry-after` and `x-should-retry: true` leave the first wait at `✻ API error · retrying in {n}s · attempt 1/10` (`{n}` counts down as the fixture records) and the retry follows after the first backoff wait, and `x-should-retry: false` ends the Turn after one request with the row `∷ API Error: 529 Overloaded. This is a server-side issue, usually temporary — try again in a moment. If it persists, check your inference gateway (127.0.0.1:{mockPort}).` and the placeholder `Resend your message to try again`. Verify: a test at the interactive seam compares the three fixtures' named variants.
- [ ] AC3 Given the variant `retry-labels-429` of `tests/fixtures/terminal/retry-labels-and-reset-120x40.json`, when a 429 carries `anthropic-ratelimit-unified-status: rejected`, the representative claim `seven_day` and a reset 31 hours ahead, then the row reads `✻ Weekly limit reached · retrying in 2s ({resetTime}) · attempt 1/10` and the reply `● RETRY_LABEL_DONE` follows on the second request. The reset time is compared by its form: abbreviated month, day, comma, then 12-hour time ending in `am` or `pm` with no space before it. Verify: a test at the interactive seam compares the variant.
- [ ] AC4 Given a machine under load, then `a_persistent_401_counts_down_each_wait_and_ends_with_the_invalid_key_row` passes without a timing flake. Verify: the test passes ten runs in a row while the full test suite (`./tools/test/test.ps1`) runs in another process.
- [ ] AC5 The ledger rows of R25 and R27 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

Rows are compared as the fixture's `normalizations` say. Three differences are not compared here: the footer's mode label (the reference starts in auto mode and Ryuzi in `default`, ADR 0025), the spinner verb, tip row, banner and timings (F02), and the product name, which reads `Ryuzi` where the fixture reads `Claude` (ADR 0003). Waits are compared by the backoff rule's ranges. Requests are compared by model, stream flag and functional text, and a retried request byte for byte with the first. Title requests are F06's and are not compared.

## Edge cases to pin

- The reset time of AC3 depends on the local time zone, so the test builds the expected text from the reset epoch the mock sends.

## Scope

Owns: turn/retry-row.
Touches shared: none.
Out of scope: the print notice (18), the retry waits (R22, delivered), the variant `400-x-should-retry-true-eight-times-then-reply` of `x-should-retry-529-and-true-120x40.json` (the resends of a 400, 19), and the variants `retry-labels-529` and `retry-labels-503`, which no ledger gap names.

## Hints (may be stale)

The existing tests are in `apps/cli/src/adapters/input/tui/tests.rs` and `apps/cli/tests/terminal_retry.rs`.

## Open questions

None.
