---
id: f10-extensions-and-hooks/40
type: story
title: "The plugin panel flows and /reload-plugins match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R66, R67]
areas: [plugins/panel-and-reload]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: The plugin panel flows and /reload-plugins match their recordings

## Outcome

The `/plugin` panel's install, enable, disable and remove flows match `tests/fixtures/extensions/plugin-marketplace-install-remove-120x40.json` on screen, and `/reload-plugins [--force]` activates pending plugin changes in the running session and reports what it reloaded. Demo path: install a plugin in the panel and run `/reload-plugins`.

## Why

The flows are compared only for the files they write, and `/reload-plugins` is a row of the command table only. Spec: f10-extensions-and-hooks R66, R67.

## Interfaces

Consumes (exists at this ticket's base):
- The panel's install, enable, disable and remove flows write the recorded files (existing, `apps/cli/tests/terminal_plugin_panel.rs`).
- The `/reload-plugins` row of the command table, with the argument hint `[--force]` (existing).
- `/reload-skills` and the live discovery of skills and commands (existing).
- The directory marketplace and the plugin loader that read `.ryuzi-plugin/` first and `.claude-plugin/` when it is missing (existing, ADR 0046).

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/reload-plugins` and `/reload-plugins --force`, and for the two variables `CLAUDE_CODE_PLUGIN_DIR_WATCH` and `CLAUDE_CODE_ENABLE_BACKGROUND_PLUGIN_REFRESH`, each set and unset, is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, through the probe harness (a terminal at 120x40 and a print run with `-p "/reload-plugins"`, loopback only, a directory marketplace on disk). The recording holds the line that reports the reload (`Reloaded:` with its counts of plugins, skills, agents, hooks and plugin servers), the warning that a reload prints when it changes a plugin server's tools or the LSP tool, so that the next message re-reads the whole conversation and `--force` applies it anyway, and the pending change before and after the reload. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `tests/fixtures/extensions/plugin-marketplace-install-remove-120x40.json`, then the screens of each flow equal the recording, except the rows about the vendor's official directory that ADR 0046 gives no counterpart, and with the product name read as Ryuzi's name (ADR 0003). Verify: a test at AS2 compares the screens.
- [ ] AC3 Given a pending plugin change, when `/reload-plugins` runs, then the session's plugins, skills, commands, agents and hooks follow it, and the report line and the warning equal the recording with the product name read as Ryuzi's name. Verify: a test at AS2 compares the fixture, and a test at AS1 compares the print run.
- [ ] AC4 Given `RYUZI_PLUGIN_DIR_WATCH` and `RYUZI_ENABLE_BACKGROUND_PLUGIN_REFRESH` (ADR 0004: the comparator's names without the `CLAUDE_CODE_` prefix, Ryuzi never reads the comparator's), then a change on disk is picked up as the recording shows for each variable set and unset. Verify: a test per variable at AS2 compares the fixture.
- [ ] AC5 The ledger rows of R66 and R67 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: read the rows, run `make docs-index`, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 on conhost, as the root spec defines it, and AS1 for the print run of `/reload-plugins`.

## Scope

Owns: plugins/panel-and-reload.
Touches shared: none.
Out of scope: The command-line `plugin` forms (31 to 39). The remote form of `/reload-plugins` over a remote connection, which serves the vendor's hosted sessions (deferred, R70). The panel's rows for the vendor's official directory (ADR 0046).

## Hints (may be stale)

The panel's tests are `apps/cli/tests/terminal_plugin_panel.rs` and `apps/cli/src/adapters/input/tui/tests/panel.rs`. The `/reload-plugins` row is in `crates/ryuzi-engine/src/domain/command.rs`.

## Open questions

None.
