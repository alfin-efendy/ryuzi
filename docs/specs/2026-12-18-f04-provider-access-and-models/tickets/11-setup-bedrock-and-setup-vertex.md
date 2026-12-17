---
id: f04-provider-access-and-models/11
type: story
title: "/setup-bedrock and /setup-vertex change the platform's settings"
status: ready-for-agent
blocked_by: [10]
covers: [R18]
areas: [access/platform-setup]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: /setup-bedrock and /setup-vertex change the platform's settings

## Outcome

`/setup-bedrock` and `/setup-vertex` change the platform's authentication, region and pinned Models, and are shown only when that platform is selected. Demo path: select a platform by its variable and open its setup command.

## Why

Row R18 is unmeasured: nothing records the commands, and Ryuzi has neither. Spec: f04-provider-access-and-models R18.

## Interfaces

Consumes (exists at this ticket's base):
- The selection of a cloud platform by its variable and its credentials, region and endpoint, as the recordings hold them (from 10)
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/setup-bedrock` and `/setup-vertex`, in the menu and when run is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each command is shown, chosen and run, then the cells and the saved settings equal the recordings, and neither command is listed when its platform is not selected. Verify: a test per command at the terminal seam compares its fixture.
- [ ] AC3 The ledger row of R18 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent.

## Scope

Owns: access/platform-setup.
Touches shared: none.
Out of scope: the platforms' credentials (10).

## Open questions

None.
