---
id: f09-settings-and-policy/24
type: story
title: "/config opens the settings list and sets a setting by key"
status: ready-for-agent
blocked_by: []
covers: [R47]
areas: [settings/config-command]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: /config opens the settings list and sets a setting by key

## Outcome

`/config` opens the settings list with its search and toggles, and `/config key=value` (alias `/settings`) sets a setting by key, also in print mode. Demo path: run `/config` and `/config key=value` and compare each frame and file with the recording.

## Why

Ryuzi lists `/config` but does not run it: its Settings panel shows the Config tab as unavailable, and it has no `/config key=value`. The recordings cover the list's first rows and its Esc handling only, not the toggles, the search results or the key form. Spec: f09-settings-and-policy R47.

## Interfaces

Consumes (exists at this ticket's base):
- The Settings panel with its tabs `Status`, `Config`, `Usage` and `Stats`, whose Config tab is unavailable today (existing).
- The print mode's recognition of a slash command, which answers `/add-dir isn't available in this environment.` for a command it refuses (existing).
- The settings writer of the three file sources (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record what the existing ones do not: Space on a row of the Config tab (the value shown afterwards and the file that changes), `/` search with a text that matches and one that does not, the 13 rows below `↓ 13 more`, and `/config key=value` in print mode and in the shell. The print cases cover a boolean key, a key with options, an unknown key, a value that is not allowed, several `key=value` pairs, no argument (the usage text), text without `=`, and a settings file that cannot be written, which the shell records too. They are taken through the stock harness (print mode and a terminal, against the scripted mock Provider on loopback, with a dummy key, no sign-in and nothing read under the user's home). Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `/config` typed in the shell, when the panel opens, keys move the focus and Esc closes it, then the frames equal the screens `config`, `down1` to `down4` and `closed` of `tests/fixtures/settings/status-config-and-cost-120x40.json` and the `panel`, `listFocused`, `searchFocused` and `withSearchText` cases of `expected.config` in `tests/fixtures/terminal/esc-in-pickers-120x40.json`, with the product name substituted (ADR 0003). A row of those recordings that belongs to a feature an accepted ADR removes (`Use auto mode during plan`: auto mode, ADR 0025) is not shown. Verify: a test at the shell seam compares the fixtures.
- [ ] AC3 Given Space on a row and `/` search in the list, then each frame and each file change equals the new fixtures of AC1. A row toggles its settings key as recorded. What the key does belongs to the family that owns the key (spec Non-goals). Verify: a test at the shell seam compares the fixtures.
- [ ] AC4 Given `/config key=value` and `/settings key=value`, in the shell and in print mode, then the stdout or the screen, the exit status and the settings written equal the new fixtures of AC1, and in print mode no request is sent. Verify: a test at each seam compares the fixture.
- [ ] AC5 Given a settings file that cannot be written, then neither the panel nor `/config key=value` says that the change was made, and the warning is the recorded one (2.1.348). Verify: a test at each seam with the refusing settings port.
- [ ] AC6 The ledger row of R47 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs with pipes and a fresh profile, and the shell in a pseudo-console at 120x40 on conhost with keys in and the cell grid out.

## Edge cases to pin

- A key that the user's managed settings own: the reference answers that a trusted policy owns it (chunk-agpb377x.js and chunk-ysk8xgv5.js: "Couldn't save this setting: a trusted policy owns it"). Ryuzi has no managed source until 26 lands, so the case is recorded here and compared only when managed settings exist.
- The reference has no `sandbox` key in the list or in the key form (`chunk-agpb377x.js` names none), so nothing here turns a sandbox on or off.
- The row `Dynamic workflow size` of the recording sets `workflowSizeGuideline`, which Ryuzi has (f12-background-and-delegated-work R68 waits for the row). What an open Session does with the new value is f12-background-and-delegated-work/138's.
- The rows of 2.1.358 that other tickets build are listed once their key exists, among them `Show previews in local notifications` (`showNotificationPreviews`, f02-terminal-interaction/160), `Show PR status footer` (`prStatusFooterEnabled`, f02-terminal-interaction/171), and `Open agents view by default` and `← opens agents` (`defaultToAgentsView` and `leftArrowOpensAgents`, f12-background-and-delegated-work/113).

## Scope

Owns: settings/config-command.
Touches shared: the Settings panel of `/status` (the Config tab only).
Out of scope: `/status` and `/cost` (F04). The behaviour behind each setting key (the family of the key).

## Hints (may be stale)

The reference's print-mode command is in chunk-agpb377x.js and its interactive command in chunk-apeq4vjx.js (`name:"config"`, `aliases:["settings"]`, `argumentHint:"[key=value]"`). The panel's tabs are in `apps/cli/src/adapters/input/tui/status.rs`.

## Open questions

None.
