---
id: f05-turns-and-streaming/18
type: story
title: "The print retry notice and the error placeholder match their fixtures"
status: ready-for-agent
blocked_by: []
covers: [R26, R28]
areas: [turn/retry-notice]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: The print retry notice and the error placeholder match their fixtures

## Outcome

A print retry wait that ends 5 s or more into the Turn is announced on a terminal stderr as recorded, and an error that ends an interactive Turn shows the placeholder of its class as recorded. Demo path: run the two new tests and see each recorded case pass.

## Why

Two fixtures are compared by no test. Two things changed since they were recorded:

- The strings of 2.1.358 hold `Once fixed, send a message` where 2.1.337 has `Once fixed, resend your message`, and `Resend your message to try again` is gone, with no successor that can be read. Ryuzi holds both old texts (`FIX_KEY` and `RESEND` in `apps/cli/src/adapters/input/tui/conversation.rs`).
- A 403 from a firewall, a proxy or a policy, and a refusal for another reason such as a blocked IP address, no longer tell the user to run `/login` or sign in (changelog 2.1.347 and 2.1.346). Ryuzi answers a 403 without a body with `Failed to authenticate. API Error: 403 status code (no body)` (`status_text` in `crates/ryuzi-engine/src/domain/turn/failure.rs`), which misleads in the same way.

Spec: f05-turns-and-streaming R26, R28.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the three runs of `tests/fixtures/print/retry-notice-on-console.json`, when a retry wait runs on a terminal stderr, then stderr holds one notice per run: `Rate limited · retrying in 5s · attempt 4 of 10` after four 429s, `Authentication failed · retrying in 5s · attempt 4 of 10` after four 401s, and `API error · retrying in 9s · attempt 1 of 10` for a 500 with `retry-after: 7`. Each run ends with `NOTICE_DONE` and exit status 0. Verify: a test on a pseudo console compares the three runs.
- [ ] AC2 Given the variants of `tests/fixtures/terminal/error-placeholder-120x40.json`, when a Turn ends on an error status, then the error rows replace the spinner row, no completion row is drawn, the empty composer shows the recorded placeholder with the drawn cursor on its first cell, and the number of main requests equals the recording for the variants `status-404` (a streaming request, then a non-streaming one), `status-408` and `status-409` (11 requests each), `status-413` (one), `rate-limit-overage-disabled` (one), `rate-limit-enforced-spend-limit`, `rate-limit-contract-spend-limit` and `rate-limit-persistent` (11 each) and `overloaded-three-times` (three, on `claude-opus-5-5`). For the variants `status-403` and `status-422` the error rows and the placeholder equal the recording, and the request sequence is not compared (see Scope). The placeholders of the fixture are replaced by those that AC3 records. The fixture's classes stay: `Once fixed, resend your message` (403, 404), `Run /rewind to go back` (413), `Resend your message to try again` (408, 409, 422, 429 on every attempt, the three 529s) and none (both spend-limit 429s and the overage-disabled 429, which end with `∷ API Error: Request rejected (429) · mock-provider: rate limited`). Verify: a test at the interactive seam compares the variants.
- [ ] AC3 The error rows and placeholders of 2.1.358 are recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, at 120x40 and in print mode, for a 401, 404, 413, 429 and 529 on every attempt, and for a 403 in five forms: no body, an HTML page, `permission_error` with a message about the organization, `forbidden` with a message about the IP address, and `authentication_error`. Verify: manual: the new fixture tests/fixtures/terminal/error-rows-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC4 Given each of these answers, then the error row, the placeholder, stdout and the exit status equal the recording. A 403 that is not about the sign-in names neither `/login` nor `/connect` and does not begin with `Failed to authenticate`, for every Provider. Verify: a test at the interactive seam and one at the executable seam compare the fixture, and a unit test of `status_text` holds the five forms.
- [ ] AC5 The ledger rows of R26 and R28 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the bytes of stdout and stderr, the exit status and the requests the mock Provider received. The interactive rows are observed as follows. The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

Rows are compared as the fixture's `normalizations` say. The footer's mode label is not compared (the reference starts in auto mode and Ryuzi in `default`, ADR 0025). Waits are compared by the backoff rule's ranges. Requests are compared by model, stream flag and functional text. The system prompt and the tool descriptions are Ryuzi's own wording (ADR 0025) and are not compared by characters. Title requests are F06's and are not compared.

## Scope

Owns: turn/retry-notice.
Touches shared: the placeholder text that f04-provider-access-and-models/07 also shows, and the texts of OpenCode Go's refusals (f04 R61), which stay as they are.
Out of scope: the countdown row (17) and the 400 messages (19). The request sequences of the `status-403` variant (two requests, the second without one beta feature) and the `status-422` variant (eight requests at once, as for a 400) are resends that drop request features. They belong to 19, and R29 names them.

## Hints (may be stale)

The existing tests are in `apps/cli/tests/terminal_retry.rs` and `apps/cli/src/adapters/input/print.rs`.

## Open questions

None.
