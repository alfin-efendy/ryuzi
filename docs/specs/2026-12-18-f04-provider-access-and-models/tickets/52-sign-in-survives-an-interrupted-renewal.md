---
id: f04-provider-access-and-models/52
type: story
title: "A sign-in survives a process that ends while it is renewed"
status: ready-for-agent
blocked_by: []
covers: [R47]
areas: [subscriptions/renewal-at-exit]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 52: A sign-in survives a process that ends while it is renewed

## Outcome

Pressing Ctrl+C at the start, leaving the shell or stopping a run from outside while Ryuzi renews a subscription's sign-in does not sign the user out. Demo path: hold the reply of a loopback sign-in service, press Ctrl+C, release the reply, and start Ryuzi again with the same account.

## Why

A renewal gives a new refresh token and ends the old one. When the process ends after the service answered and before the new pair is saved, the saved token is dead and the account is signed out. The reference fixed this three times: Ctrl+C at the start (changelog 2.1.353), a program that starts it and stops it right after the first answer (changelog 2.1.352), and a renewal of an idle Session while a sleeping laptop was awake for a moment (changelog 2.1.354). Spec: f04-provider-access-and-models R47.

Ryuzi saves a complete rotation even when Esc arrives during it, and its lock is one the operating system drops with the process (`oauth_key_if` in `crates/ryuzi-engine/src/adapters/output/credentials.rs`). But an interrupt cuts the exchange of a ChatGPT renewal (`refresh_for` in `crates/ryuzi-engine/src/adapters/output/enrollment.rs`), and the end of the process cuts that of every Provider. No test holds a reply that comes after the cut. So the fault is possible. R65 already asks OpenCode Go to save the pair before it is used.

## Interfaces

Consumes (exists at this ticket's base):
- The renewal under lock of the three subscription Providers and of OpenCode Go (existing).
- The ends of a run: Ctrl+C and Ctrl+Break in print mode, the exit of the shell, and the end of a background Session (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a renewal whose request has reached the sign-in service, when Esc arrives in the shell, then the Turn is interrupted at once, the exchange goes on beside it, and the new pair is saved when the reply comes. Verify: a test with a loopback sign-in service that holds its reply, for Claude, ChatGPT, Antigravity and OpenCode Go. The test `codex_interrupt_stops_stalled_refresh_on_both_paths` keeps its first half, that the request which waits ends at once.
- [ ] AC2 Given the same renewal, when Ctrl+C ends a print run or the start of the shell, when the shell is left, when stdin of a stream-json run closes, when a print run ends because its Turn is done, or when a background Session stops, then the process waits for the reply, for at most ten seconds, and saves the pair. Verify: a test at the executable seam starts the process, ends it in each way and reads the store in a second process.
- [ ] AC3 Given the service does not answer within that time, then the process ends, the old pair stays saved, and the next run tries it again. The user is asked to sign in only when the service refuses that token. Verify: a test with a service that never answers, and one that refuses at the next run.
- [ ] AC4 Given a Session that waits for a prompt and does nothing else, then no renewal is started. Verify: a test with an expired synthetic token and a clock the test sets counts the requests over an hour.
- [ ] AC5 Given a process that is ended by force during the exchange, then no lock stays behind and the next run reads the saved account. Verify: a test ends the process by its handle and starts a second one.
- [ ] AC6 The ledger row of R47 names the new tests as proof, and its gap keeps only what 27 proves live. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS3 of the root spec with a loopback sign-in service and synthetic tokens, and the protected store in an isolated profile (AS6, offline). No real account is used.

## Edge cases to pin

- A second process that waits for the lock takes the new pair and sends no renewal of its own, as today.
- The wait at the end shows nothing for its first second, and then one line that says what is waited for.

## Scope

Owns: subscriptions/renewal-at-exit.
Touches shared: the ends of a run in `crates/ryuzi-engine/src/adapters/output/process.rs`, and the HTTP exchange of a renewal, which no interrupt cuts from now on.
Out of scope: the live proof of a renewal (27), the token from the environment (05), and macOS's keychain prompts (ADR 0102).

## Open questions

None.
