---
id: f04-provider-access-and-models/07
type: story
title: "The shell without a credential matches its recordings"
status: ready-for-agent
blocked_by: []
covers: [R14]
areas: [access/no-credential]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: The shell without a credential matches its recordings

## Outcome

Without a credential the shell opens, keeps a configured Model, and refuses a submitted prompt at once, sending nothing, as the recordings show. Demo path: launch with a configured Model and no credential, submit a prompt, and compare the cells with the fixtures.

## Why

Row R14 is partial: `tests/fixtures/access/no-key-prompt-refusal-120x40.json` and `tests/fixtures/access/no-key-configured-model-launch-120x40.json` are compared by no test. Spec: f04-provider-access-and-models R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `tests/fixtures/access/no-key-prompt-refusal-120x40.json`, when replayed, then the cells equal the recording and no request is sent. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given `tests/fixtures/access/no-key-configured-model-launch-120x40.json`, when replayed, then the cells equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 The ledger row of R14 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent.

## Scope

Owns: access/no-credential.
Touches shared: `apps/cli/tests/terminal_model.rs` (new cases).
Out of scope: the Login panel itself (delivered, R6).

## Open questions

None.
