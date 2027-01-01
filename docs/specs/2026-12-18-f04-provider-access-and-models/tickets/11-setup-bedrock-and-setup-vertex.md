---
id: f04-provider-access-and-models/11
type: story
title: "/setup-bedrock and /setup-vertex change the platform's settings"
status: cancelled
blocked_by: [10]
covers: []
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

Cancelled on 2027-01-01: the owner moved the cloud platforms to the time after the first release (product-parity/D52, spec D29), and these two commands show themselves only while a platform is selected. R18 is `deferred: after the first release`, and 31 holds the row. The number 11 stays with this file. The rest of this file is the text before the cancellation.

`/setup-bedrock` and `/setup-vertex` change the platform's authentication, region and pinned Models, and are listed only when that platform is selected. Demo path: select a platform by its variable and open its setup command.

## Why

Row R18 is unmeasured: nothing records the commands, and Ryuzi has neither. The register of f03-command-and-mention-discovery lists both among the commands that are not visible in the shell in the mode it measured, so ADR 0038 (hidden built-ins stay hidden as the reference hides them) applies to when they are listed. Spec: f04-provider-access-and-models R18.

## Interfaces

Consumes (exists at this ticket's base):
- The selection of a cloud platform by its variable and its credentials, region and endpoint, as the recordings hold them (from 10)
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/setup-bedrock` and `/setup-vertex` is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder: whether each is listed with its platform selected and not selected (in the menu and on an exact query), each step of its panel, and the settings it writes. The recording of a step stops where the reference would reach a host other than loopback or open a window, and the fixture names that step. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recordings, when each command is shown, chosen and run, then the cells equal the recordings after the substitution of the product's name and commands (ADR 0003), and the saved settings equal the recording with the variables of the platform named as 10 names them in Ryuzi (`RYUZI_USE_BEDROCK` for `CLAUDE_CODE_USE_BEDROCK`, ADR 0004). A command is shown or hidden when its platform is not selected exactly as the recording says (ADR 0038). Verify: a test per command at the terminal seam compares its fixture.
- [ ] AC3 The ledger row of R18 names the new tests as proof, and the gap says only which steps need a live platform account. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent.

## Scope

Owns: access/platform-setup.
Touches shared: the command list of the shell (two entries), the settings writer (the `env` member).
Out of scope: the platforms' credentials (10), and the steps that need a live platform account.

## Open questions

None.
