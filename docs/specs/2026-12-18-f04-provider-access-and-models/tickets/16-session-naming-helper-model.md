---
id: f04-provider-access-and-models/16
type: story
title: "The helper Model that names the Session matches its recordings"
status: ready-for-agent
blocked_by: [15]
covers: [R27]
areas: [selection/helper-model]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: The helper Model that names the Session matches its recordings

## Outcome

A helper Model, chosen by the key form and the helper variable, names the Session and is not the Model of the conversation. Demo path: set the helper variable and compare the naming request with the fixtures.

## Why

Row R27 is measured: no test compares the session-naming request with `tests/fixtures/selection/session-naming-key-form-120x40.json` and `tests/fixtures/selection/session-naming-helper-variables-120x40.json`. Spec: f04-provider-access-and-models R27.

## Interfaces

Consumes (exists at this ticket's base):
- The reading of the default-Model variables as aliases and picker rows, as the recordings hold them (from 15)
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the two fixtures, when the naming request is made, then its destination, Model and body equal the recordings. Verify: a test at the recording endpoint compares both fixtures.
- [ ] AC2 Given a helper Model, then the conversation's requests keep the active Model. Verify: a test at the recording endpoint.
- [ ] AC3 The ledger row of R27 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The recording Provider endpoints at AS3 of the root spec: the destination, the headers and the exact bytes of each request are observed on the endpoint.

## Scope

Owns: selection/helper-model.
Touches shared: none.
Out of scope: the naming prompt itself (F06).

## Open questions

None.
