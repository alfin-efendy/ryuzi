---
id: f02-terminal-interaction/153
type: story
title: "Every dialog names its keys in lower case"
status: ready-for-agent
blocked_by: []
covers: [R87]
areas: [dialogs/key-hints]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 153: Every dialog names its keys in lower case

## Outcome

The hint rows of all dialogs read `enter to confirm · esc to cancel`, as in 2.1.358. Demo path: open `/model`, `/theme`, `/permissions` and a permission prompt and read their last rows.

## Why

The changelog of 2.1.341 says "Changed key hints in dialogs to lower case, such as `enter to confirm`; update any scripts that look for the old text". Ryuzi has the capital form in dozens of texts over the dialogs of F02, F04 and F06 to F12, and in the fixtures of 2.1.337 that its tests compare. One ticket changes them all, so that no dialog is left behind. Spec: f02-terminal-interaction R87.

## Interfaces

Consumes (exists at this ticket's base):
- The hints of the dialogs, and the key names that the bindings profile gives (`keybindings.rs`, existing).

Produces (exact, because later dialogs of every family use it):
- `one function that writes a hint from a key and an action, in the letter case of 2.1.358`

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when each dialog, picker and panel that Ryuzi has is opened, with the default keys and with a rebound key, then its hint rows are recorded, with the rows that kept a capital letter. Verify: the new fixture tests/fixtures/terminal/key-hints-2.1.358-120x40.json exists, names the reference build and each dialog it could not reach, and `make docs-check` accepts it.
- [ ] AC2 Given each of these dialogs, then Ryuzi's hint rows equal the recording. Verify: a test at the terminal seam goes through the fixture.
- [ ] AC3 Given a dialog that only Ryuzi has (`/connect`, accounts, Combos, the consent before a transfer), then its hints have the same form. Verify: a test searches the drawn rows of each for a capital key name before ` to `.
- [ ] AC4 Given a test that compares a fixture of 2.1.337, then it takes the hint row from the new fixture through one shared function, and the old fixture stays as it is (ADR 0103). Verify: the tests pass, and no file under `tests/fixtures/` but the new one is changed.
- [ ] AC5 The source holds no hint in the old form. Verify: a test searches the texts of the crate for `Enter to `, `Esc to ` and `Tab to ` and names the exceptions that the recording shows.
- [ ] AC6 The ledger row of R87 has the state `delivered` with the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: dialogs/key-hints.
Touches shared: the hint texts of every dialog. Other tickets that change a dialog merge behind this one or take the new function.
Out of scope: key names inside a sentence of a reply, a notice or the help panel, which the recording does not show as changed.

## Open questions

None.
