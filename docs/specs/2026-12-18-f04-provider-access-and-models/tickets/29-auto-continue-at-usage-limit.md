---
id: f04-provider-access-and-models/29
type: story
title: "autoContinueAtUsageLimit waits for a usage limit and continues"
status: ready-for-agent
blocked_by: []
covers: [R54]
areas: [subscriptions/auto-continue]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: autoContinueAtUsageLimit waits for a usage limit and continues

## Outcome

`autoContinueAtUsageLimit` waits for a subscription usage limit to reset and continues the task, and without it the limit dialog offers the wait as a choice. Demo path: with a synthetic Claude account, refuse a prompt with a usage limit at the recording endpoint and watch the Session go on after the reset.

## Why

Row R54 is unmeasured: nothing records waiting at a usage limit, and Ryuzi accepts the key as a known key only. Spec: f04-provider-access-and-models R54.

Static reading of the reference, which the recording confirms or corrects (`chunk-rrbxpjbx.js`, `hPn`; `chunk-apeq4vjx.js`, `Tld` and `oao`; `chunk-48dbct1s.js`, `cm`): it acts for a user with a token of the scope `user:inference` whose organization does not bill by usage, when a 429 carries a reset. `CLAUDE_CODE_OAUTH_TOKEN` gives a token with that scope by default. So a token that is not real reaches the state against the loopback mock, with no sign-in.

Two changes since 2.1.337: the limit message is shown once, and not again each time a background command, a scheduled task, a teammate or another notice wakes the Session at the limit (changelog 2.1.348). With automatic continuing turned off, a goal's check-in does not start the Session again after the reset (changelog 2.1.354).

## Interfaces

Consumes (exists at this ticket's base):
- The wait for an account's reset with its row, its clock and its Esc, which the switch of ADR 0101 uses (existing, R68).
- A synthetic Claude subscription account at a loopback Provider in the tests (existing, `apps/cli/tests/terminal_account_switch.rs`).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour at a usage limit is recorded by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in the shell at 120x40, with `CLAUDE_CODE_OAUTH_TOKEN` set to a token that is not real, no API key, and a 429 with `anthropic-ratelimit-unified-status: rejected`, the claim `five_hour` and a reset two minutes ahead. The cases are: the setting true, false and absent; the wait chosen in the dialog; Esc during the wait; a reset more than 24 hours ahead; and a background sub-agent that reports during the wait. Verify: manual: the new fixture tests/fixtures/access/usage-limit-wait-120x40.json exists, names the reference build, and `make docs-check` accepts it. When the dialog does not appear with that token, the fixture says so and holds what does appear.
- [ ] AC2 Given the setting true and a Claude subscription, when the endpoint answers with a usage limit, then the cells and the wait equal the recording, the task goes on by itself after the reset, and the next request equals the recording in its functional part: the Model, the roles and number of messages, and the carried history. Given the setting false or absent, then the dialog offers the wait as a choice, and without that choice nothing is sent after the reset. Any text the reference adds to the request is Ryuzi's own wording to the same behaviour (ADR 0025, ADR 0079), compared by the facts it carries. Verify: a test at the terminal seam against the recording endpoint, with a clock the test sets, compares the fixture.
- [ ] AC3 Given the Session waits at the limit, when a background command, a scheduled task or a background sub-agent reports, then the limit message stands on the screen once. Verify: a test at the terminal seam counts the rows after two reports.
- [ ] AC4 Given the switch of R68 on for the Provider, then its pause and its row take the place of this dialog and this wait, as ADR 0101 says. Verify: the tests of `apps/cli/tests/terminal_account_switch.rs` stay green with the setting true.
- [ ] AC5 Given an API key, a print run, or a subscription of another Provider than Anthropic, then the setting changes nothing. Verify: a test at the executable seam and one at the terminal seam compare the screens and the requests with and without it.
- [ ] AC6 The ledger row of R54 names the new tests as proof. When AC1 could not reach the dialog, AC2 takes its texts from the strings of 2.1.358 and its rule from the reading above, and the gap of the row says so. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), 120x40, observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The refusal and the next request are observed at AS3. Product names in the dialog's texts are substituted as ADR 0003 does.

## Scope

Owns: subscriptions/auto-continue.
Touches shared: the settings reader (one key read) and the wait of R68.
Out of scope: retries and rate limits (F05), the `Continue automatically at usage limit` row of `/config` (F09), the plan usage windows (R52), a goal's own check-in (f05-turns-and-streaming/28), and the passing over of a refused account in a Combo (ADR 0062).

## Hints (may be stale)

The strings of 2.1.358 hold `continues automatically when it resets`, `Your usage limit has reset`, `Automatic continue cancelled` and `the usage limit now resets more than 24 hours out, so this task will not resume on its own`. The choice `/rate-limit-options` in that last text is a withdrawn command (R43), so Ryuzi's text leaves it out.

## Open questions

None.
