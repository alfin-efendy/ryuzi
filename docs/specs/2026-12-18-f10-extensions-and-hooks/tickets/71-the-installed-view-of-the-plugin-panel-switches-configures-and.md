---
id: f10-extensions-and-hooks/71
type: story
title: "The Installed view of the plugin panel switches, configures and removes a plugin"
status: ready-for-agent
blocked_by: [29, 35, 36, 70]
covers: [R66]
areas: [plugins/installed-view]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 71: The Installed view of the plugin panel switches, configures and removes a plugin

## Outcome

The Installed tab lists the plugins by scope and turns one on or off, sets its options, updates it or removes it, by keys and by typed commands such as `/plugin disable <id>`. Demo path: run `/plugin disable <id>`, close the panel and see that its hook no longer runs.

## Why

Ryuzi's Installed tab lists names and takes no key. The flows of `tests/fixtures/extensions/plugin-marketplace-install-remove-120x40.json` are typed commands that open this tab, and Ryuzi runs none of them. Spec: f10-extensions-and-hooks R66.

The changelog changed two things since that recording: a held Enter must not turn "the wrong one on or off" (2.1.353), and `/plugin` warns "when a plugin's saved options or secrets may not have been deleted, with what to do next" (2.1.346).

## Interfaces

Consumes (exists at this ticket's base):
- `the list, details and notice screens of the plugin panel, with search, focus and the keys of a row` (from 70)
- The stored options of a plugin (from 29), the switch of a plugin at a scope (from 35) and its update (from 36).
- `plugin uninstall` with its data and options (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in the shell at 120x40, then the screens, the files and the transcript rows are recorded for: the Installed tab with plugins of the three scopes, one that is off and one that failed to load; the details of a plugin with each of its actions; the options screen with a plain, a sensitive and a wrong value; an update; the question before a removal with and without saved data; the typed forms `enable`, `disable`, `uninstall`, `configure`, `manage` and `list` with `--enabled` and `--disabled`; the Errors tab; a user settings file that cannot be written; and Enter held after `/plugin disable <id>` and on `Uninstall`. Verify: the new fixture tests/fixtures/extensions/plugin-panel-installed-120x40.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the recorded disable, enable and uninstall of `tests/fixtures/extensions/plugin-marketplace-install-remove-120x40.json`, then the screens, the files and the rows after the panel closes equal it, except what AC1's recording shows changed. Verify: a test at AS2 names both fixtures.
- [ ] AC3 Given a project plugin, then `Disable for me` writes `.ryuzi/settings.local.json`, and `Uninstall for everyone` changes the project's file. Verify: a test at AS2 for each choice reads both files.
- [ ] AC4 Given `Configure`, then the options are shown and saved as `plugin configure` saves them, and a sensitive value is never on the screen. Verify: a test at AS2 reads the store and the cells.
- [ ] AC5 Given each typed form, then it opens the tab or answers as recorded. Verify: a test at AS2 for each form.
- [ ] AC6 Given options or secrets that could not be deleted, then the recorded warning with its advice is shown after the removal. Verify: a test at AS2 with a settings file that cannot be written.
- [ ] AC7 Given Enter held after a typed form or on a row, then one action at most runs, and it is the one that was shown. Verify: a test at AS2 sends the repeated key for each case.
- [ ] AC8 The ledger row of R66 cites the new fixture and tests and loses the Installed and Errors tabs from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 on conhost, as the root spec defines it, observed through the screen, the settings files, the records and the hook log of the next Turn.

## Edge cases to pin

- A change applies when the panel closes, and the reload row comes after the typed command, as recorded.
- A plugin that a managed setting turned on cannot be turned off here, and the row says who manages it.

## Scope

Owns: plugins/installed-view.
Touches shared: the plugin panel.
Out of scope: the Discover tab (70), the Marketplaces tab (72), the built-in plugins of the reference (ADR 0046), and the `plugin` commands of the command line (35 to 37).

## Open questions

None.
