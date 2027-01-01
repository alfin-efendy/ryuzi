---
id: f10-extensions-and-hooks/62
type: story
title: "Settings declare marketplaces by both names, and the shell updates their plugins"
status: ready-for-agent
blocked_by: []
covers: [R55, R57]
areas: [plugins/declared-marketplaces]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 62: Settings declare marketplaces by both names, and the shell updates their plugins

## Outcome

`additionalMarketplaces` counts as `extraKnownMarketplaces`, `autoUpdate` of a declaration is honoured, and a running shell updates plugins by itself as a print run does. Demo path: declare a marketplace with `autoUpdate` in the user settings, raise a plugin's version and leave the shell open.

## Why

Tickets 31 and 32 are done, and their ledger rows keep these gaps without an open ticket. Spec: f10-extensions-and-hooks R55, R57.

- `additionalMarketplaces` is an alias: "if both appear, this key is ignored with a warning" (chunk-w5hzhzjk.js). Ryuzi does not read it.
- A `permissions` value of the wrong type in the file that `plugin marketplace add` changes is neither checked nor warned about. These are two of the six cases of `tests/fixtures/extensions/plugin-marketplace-add-forms-print.json` that differ.
- The pass that updates plugins by itself runs in print mode only, and it reads `autoUpdate` from the marketplace's record and not from the settings.

## Interfaces

Consumes (exists at this ticket's base):
- `plugin marketplace add`, `list`, `update` and `remove` with their settings writer (existing).
- The automatic pass of print mode, with its random wait of up to ten minutes (existing, `tests/fixtures/extensions/plugin-autoupdate-print.json`).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, then these cases are recorded: a marketplace declared by `additionalMarketplaces` alone and beside `extraKnownMarketplaces`, with `plugin marketplace list`, an add that changes the file, and a start; `autoUpdate` true and false in a declaration, against the record; and a shell that stays open while a plugin of such a marketplace gets a newer version, with its rows and the records. Verify: the new fixtures tests/fixtures/extensions/plugin-declared-marketplaces-print.json and tests/fixtures/extensions/plugin-autoupdate-shell-120x40.json exist and name the reference build, and `make docs-check` accepts them.
- [ ] AC2 Given `additionalMarketplaces` alone, then it is read and changed as the fixture shows. Given both keys in one file, then the alias is ignored with the recorded warning. Verify: a test at AS1 for each case, and the alias cases of `tests/fixtures/extensions/plugin-marketplace-add-forms-print.json` leave the list of differences that `the_forms_recording_matches_but_for_the_named_cases` keeps.
- [ ] AC3 Given a settings file whose `permissions` has the wrong type, when `plugin marketplace add` changes it, then the file and the warning equal the recorded case. Verify: the same test compares it.
- [ ] AC4 Given `autoUpdate` in a declaration, then the automatic pass follows it as recorded. Verify: a test at AS1 with the shortened wait compares the records.
- [ ] AC5 Given a shell that stays open, then the pass runs there too, a plugin with a newer version is updated, and the row of the fixture tells it. Given the program ends, then the pass ends with it and leaves nothing behind. Verify: a test at AS2 compares the rows and the records.
- [ ] AC6 The ledger rows of R55 and R57 cite the new fixtures and tests and lose these gaps. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec with marketplaces on disk, and AS2 on conhost for the running shell.

## Edge cases to pin

- `DISABLE_AUTOUPDATER` and `FORCE_AUTOUPDATE_PLUGINS` act in the shell as in print mode.
- An update that the pass makes while a Turn runs does not change the plugins of that Turn.

## Scope

Owns: plugins/declared-marketplaces.
Touches shared: none.
Out of scope: setting up a declared marketplace at start (61), what an update does to the running Session's commands and hooks (40), and the members of a marketplace's own file (63).

## Hints (may be stale)

`update_in_background` and `update_automatically` are in `crates/ryuzi-engine/src/adapters/output/plugins/marketplaces.rs`. `RYUZI_TEST_PLUGIN_UPDATE_DELAY_MS` shortens the wait in tests.

## Open questions

None.
