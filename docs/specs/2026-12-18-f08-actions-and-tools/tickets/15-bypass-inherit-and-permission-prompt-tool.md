---
id: f08-actions-and-tools/15
type: story
title: "Bypass variables, --inherit-permission-mode and --permission-prompt-tool act as recorded"
status: ready-for-agent
blocked_by: []
covers: [R30, R33, R34]
areas: [permission/modes]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: Bypass variables, --inherit-permission-mode and --permission-prompt-tool act as recorded

## Outcome

The bypass variables, `--inherit-permission-mode`, `--permission-prompt-tool` and `--permission-prompts` change the mode and the decisions as the reference does. Demo path: start print runs with each option and compare the decisions with the recordings.

## Why

The bypass variables are neither measured nor read, and Ryuzi only parses the other options. Spec: f08-actions-and-tools R30, R33, R34.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's bypass variables, `--inherit-permission-mode`, `--permission-prompt-tool` and `--permission-prompts` is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each bypass variable, then the bypass dialog and the mode equal the recordings. Verify: a test at the executable seam compares the fixtures.
- [ ] AC3 Given `--inherit-permission-mode` and a parent mode, with and without another setting of the mode, then the mode of the Session equals the recording. Verify: a test at the executable seam compares the fixtures.
- [ ] AC4 Given `--permission-prompt-tool` naming a tool, and `--permission-prompts none`, when a call would prompt, then it is answered by the tool or denied as recorded. Verify: a test at the print seam compares the fixtures.
- [ ] AC5 The ledger rows of R30, R33, R34 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk.

## Scope

Owns: permission/modes.
Touches shared: the root option parser (three options).
Out of scope: the permission rules and added directories (F09) and the control request that carries a permission prompt (F11).

## Open questions

None.
