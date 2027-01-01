---
id: f10-extensions-and-hooks/72
type: story
title: "The Marketplaces view of the plugin panel adds, updates and removes a marketplace"
status: ready-for-agent
blocked_by: [70]
covers: [R66]
areas: [plugins/marketplaces-view]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 72: The Marketplaces view of the plugin panel adds, updates and removes a marketplace

## Outcome

The Marketplaces tab adds a marketplace from a typed source, shows what it offers, refreshes it, switches its automatic updates and removes it with its plugins. `/plugin marketplace add <source>` does the first without the screens. Demo path: type `/plugin marketplace add ./market` and read the transcript.

## Why

Ryuzi's Marketplaces tab lists names and takes no key, and the typed form does nothing. The first step of `tests/fixtures/extensions/plugin-marketplace-install-remove-120x40.json` is that typed form. Spec: f10-extensions-and-hooks R66.

Static reading of the reference (chunk-ze0wt04w.js, `CBt`): the forms are `/plugin marketplace` (or `market`) with `add`, `remove` (or `rm`), `update` and `list`.

## Interfaces

Consumes (exists at this ticket's base):
- `the list, details and notice screens of the plugin panel, with search, focus and the keys of a row` (from 70)
- `plugin marketplace add`, `update`, `remove` and `list` with their fetch and their refusals (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in the shell at 120x40, with git as product-parity D38 sets it, then the screens, the files and the transcript rows are recorded for: the tab with none, with two and with one marketplace that cannot be read; an add by the input row and by each typed form; the details of a marketplace, its plugins, its refresh, its automatic updates on and off; its removal with an installed plugin; and a clone that is stopped with Esc. Verify: the new fixture tests/fixtures/extensions/plugin-panel-marketplaces-120x40.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given `/plugin marketplace add <source>`, then the transcript has the recorded rows, with the reload that the program runs itself, and the files equal those of the command line. Verify: a test at AS2 compares this step of `tests/fixtures/extensions/plugin-marketplace-install-remove-120x40.json` and the new fixture.
- [ ] AC3 Given the tab, then each action acts and looks as recorded, and the removal names the plugins that go with it before it runs. Verify: a test at AS2 for each action.
- [ ] AC4 Given automatic updates switched in the details, then the record and the settings change as recorded. Verify: a test at AS2 reads both files.
- [ ] AC5 Given a clone that is running, then the screen shows its progress, a key shows at once, and Esc ends the clone and leaves nothing behind. Verify: a test at AS2 with a source that waits.
- [ ] AC6 The ledger row of R66 cites the new fixture and tests and loses the Marketplaces tab from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 on conhost, as the root spec defines it, with marketplaces on disk.

## Edge cases to pin

- A marketplace that managed settings forbid is refused before anything is fetched (41).
- Options that a removal could not delete are told as in 69.

## Scope

Owns: plugins/marketplaces-view.
Touches shared: the plugin panel.
Out of scope: the Discover tab (70), the Installed tab (71), and the marketplace commands of the command line (31, 32, done).

## Open questions

None.
