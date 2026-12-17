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

`autoContinueAtUsageLimit` waits for a subscription usage limit to reset and continues the task, and without it the limit dialog offers the wait as a choice. Demo path: refuse a prompt with a usage limit at the recording endpoint and watch the Session.

## Why

Row R54 is unmeasured: nothing records waiting at a usage limit, and Ryuzi accepts the key as a known key only. Spec: f04-provider-access-and-models R54.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the usage-limit dialog, the wait and the continuation, with and without the setting is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when the endpoint reports a usage limit, then the cells, the wait and the next request equal the recording, with and without the setting. Verify: a test at the terminal seam against the recording endpoint compares the fixture.
- [ ] AC3 The ledger row of R54 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The refusal and the next request are observed at AS3.

## Scope

Owns: subscriptions/auto-continue.
Touches shared: the settings reader (one key read).
Out of scope: retries and rate limits (F05).

## Open questions

None.
