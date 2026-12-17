---
id: f09-settings-and-policy/09
type: story
title: "A settings writer orders every nested object and warns about each unloaded member"
status: ready-for-agent
blocked_by: []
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

A rewritten settings file keeps the schema's order in nested objects such as `permissions` as well as at the top level, and the writer warns about every member that does not load. Demo path: add a rule and a marketplace to a file with out-of-order members and compare the file and the warnings with the recordings.

## Why

Ryuzi orders the top level only, and warns about `enabledPlugins` only. Spec: f09-settings-and-policy R13.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a settings file with nested objects in another order, when a writer rewrites it, then the file is two-space JSON with a final LF and every nested object in the schema's order, as the recording says. Verify: a test at the file seam compares the fixture.
- [ ] AC2 Given a member that does not load, when a writer rewrites the file, then it warns about that member, whatever its key. Verify: a test at the file seam compares the fixture.
- [ ] AC3 The ledger row of R13 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS4 of the root spec: a temporary profile and workspace, observed through the files written.

## Scope

Owns: settings/writer.
Touches shared: none.
Out of scope: Adding writers that do not exist yet.

## Open questions

None.
