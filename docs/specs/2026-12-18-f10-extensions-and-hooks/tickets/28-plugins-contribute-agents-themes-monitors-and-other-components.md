---
id: f10-extensions-and-hooks/28
type: story
title: "Plugins contribute agents, themes, monitors and other components"
status: ready-for-agent
blocked_by: []
covers: [R49, R50]
areas: [plugins/components]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Plugins contribute agents, themes, monitors and other components

## Outcome

The `CLAUDE_CODE_SKIP_PLUGIN_*` variables skip the contributions they name, and the manifest's `themes`, `lspServers`, `monitors`, `channels`, `settings` and `types` are read. Demo path: set a skip variable, load a plugin with hooks and read the hook log.

## Why

The skip variables are not read, and nothing records the other components. Spec: f10-extensions-and-hooks R49, R50.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a plugin's `themes`, `lspServers`, `monitors`, `channels`, `settings` and `types` is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each `CLAUDE_CODE_SKIP_PLUGIN_*` variable, then the contribution it names is skipped. Verify: a test per variable at AS5.
- [ ] AC3 Given the six manifest components, then each is read as recorded. Verify: a test per component at AS5 compares the fixture.
- [ ] AC4 The ledger rows of R49, R50 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS5 of the root spec: versioned plugin folders in a temporary profile.

## Scope

Owns: plugins/components.
Touches shared: none.
Out of scope: The tool servers a plugin starts (F11), a plugin's agents (43) and its Stop handlers (02).

## Open questions

None.
