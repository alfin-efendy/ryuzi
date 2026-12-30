---
id: f09-settings-and-policy/09
type: story
title: "A settings writer orders every nested object and warns about each unloaded member"
status: ready-for-agent
blocked_by: [07]
covers: [R13]
areas: [settings/writer]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 09: A settings writer orders every nested object and warns about each unloaded member

## Outcome

A rewritten settings file keeps the reference's key order in nested objects such as `permissions` as well as at the top level, and the writer warns about every member that does not load. Demo path: add a rule and a marketplace to a file with out-of-order members and compare the file and the warnings with the recordings.

## Why

Ryuzi orders the top level only, and warns about `enabledPlugins` only. The recorded order is observed, not read from the code: `tests/fixtures/settings/settings-key-order-and-detailed-view-120x40.json` shows the top level (`env`, `permissions`, `model`, `theme`, then unknown keys) and, inside `permissions`, an existing `allow` before `ask` and an `allow` added after a lone `ask` placed last. Nested objects other than that, the project and local files, the other writers and the warning for members other than `enabledPlugins` are not recorded. Spec: f09-settings-and-policy R13.

## Interfaces

Consumes (exists at this ticket's base):
- The problem list of a settings file: one entry for each problem, holding the key path and the schema's message (from 07).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Fixtures record the reference's rewrite of a settings file, through the stock harness (a terminal and print mode against the scripted mock Provider on loopback, with a dummy key, no sign-in and nothing read under the user's home). The cases are files whose `permissions` holds `allow`, `ask`, `deny` and `additionalDirectories` in other orders, a nested object that holds an unknown key, a project file and a local file rewritten by a `/permissions` add, a user file rewritten by `plugin marketplace add`, and a file that holds a member that does not load (a value the schema refuses under a key other than `enabledPlugins`) before each writer runs. Each case records the bytes of the file and the text the writer prints. Verify: manual: the fixtures exist in `tests/fixtures/settings/`, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a settings file with nested objects in another order, when a writer rewrites it, then the file is two-space JSON with a final line feed and its keys and nested objects are in the order that the recordings of AC1 and `settings-key-order-and-detailed-view-120x40.json` show. Verify: a test at the file seam compares the fixtures.
- [ ] AC3 Given a file that holds a member the settings reader refuses, when a writer rewrites the file, then the writer warns about that member as the recording of AC1 shows, whatever its key. The warning for `enabledPlugins` keeps the text that `tests/fixtures/extensions/enabled-plugins-inline-errors-print.json` records. Verify: a test at the file seam compares the fixtures.
- [ ] AC4 The ledger row of R13 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS4 of the root spec: a temporary profile and workspace, observed through the files written and the text the writer prints.

## Scope

Owns: settings/writer.
Touches shared: none.
Out of scope: Adding writers that do not exist yet. Which members the reader refuses (07 builds the problem list that this ticket reads).

## Hints (may be stale)

The writers of Ryuzi are in `crates/ryuzi-engine/src/adapters/output/settings.rs` (`change_plugins`, `in_schema_order`, `invalid_plugins`) and the warning text is in `apps/cli/src/adapters/input/cli/plugin.rs` (`settings_ignored`).

## Open questions

None.
