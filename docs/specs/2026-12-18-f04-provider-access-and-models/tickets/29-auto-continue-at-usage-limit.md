---
id: f04-provider-access-and-models/29
type: story
title: "autoContinueAtUsageLimit waits for a usage limit and continues"
status: draft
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

- [ ] AC1 The reference's behaviour for the usage-limit dialog, the wait and the continuation, with and without `autoContinueAtUsageLimit`, is recorded as a fixture beside the existing ones. The reference acts only for a user signed in to a claude.ai subscription whose organization does not bill by usage (chunk-dy1shxyf.js, `#m()`), so the recording needs the reference's signed-in state, which the probe harness cannot make (no sign-in, loopback only; product-parity D35). The fixture and the evidence ID are written when that state can be measured. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when the endpoint answers with a usage limit of a Claude subscription, then the cells and the wait equal the recording with and without the setting, and the next request equals the recording in its functional part: the Model, the roles and number of messages, and the carried history. Any text the reference adds to that request is Ryuzi's own wording to the same behaviour (ADR 0025, ADR 0079), compared by the facts it carries. Verify: a test at the terminal seam against the recording endpoint compares the fixture.
- [ ] AC3 The ledger row of R54 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The refusal and the next request are observed at AS3. Product names in the dialog's texts are substituted as ADR 0003 does.

## Scope

Owns: subscriptions/auto-continue.
Touches shared: the settings reader (one key read).
Out of scope: retries and rate limits (F05), the `Continue automatically at usage limit` row of `/config` (F09), the plan usage windows (R52), and the passing over of a refused account in a Combo (ADR 0062).

## Open questions

- AC1 needs the reference in a claude.ai signed-in state with an account that is not billed by usage. The probe harness allows no sign-in, and product-parity D35 leaves the signed-in states unmeasured until the end-of-parity pass. No ticket owns that pass. The ticket waits until the owner says how the state is measured, or that the row is built from the reference's source with the ledger row left `unmeasured`.
