---
id: f04-provider-access-and-models/30
type: story
title: "switchModelsOnFlag switches the Model when safeguards flag a message"
status: ready-for-agent
blocked_by: []
covers: [R55]
areas: [subscriptions/switch-on-flag]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: switchModelsOnFlag switches the Model when safeguards flag a message

## Outcome

`switchModelsOnFlag` switches to a different Model when safeguards flag a message, and without it the Session pauses. Demo path: flag a message at the recording endpoint and watch the Session.

## Why

Row R55 is unmeasured: nothing records the switch, and Ryuzi accepts the key as a known key only. Spec: f04-provider-access-and-models R55.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a flagged message, with and without the setting is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when the endpoint flags a message, then the cells and the next request equal the recording, with and without the setting. Verify: a test at the terminal seam against the recording endpoint compares the fixture.
- [ ] AC3 The ledger row of R55 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The flag and the next request are observed at AS3.

## Scope

Owns: subscriptions/switch-on-flag.
Touches shared: the settings reader (one key read).
Out of scope: the history-transfer consent (delivered, R50).

## Open questions

None.
