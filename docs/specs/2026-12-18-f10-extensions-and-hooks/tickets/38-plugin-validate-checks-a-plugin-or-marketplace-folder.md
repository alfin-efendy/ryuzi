---
id: f10-extensions-and-hooks/38
type: story
title: "plugin validate checks a plugin or marketplace folder"
status: ready-for-agent
blocked_by: []
covers: [R63]
areas: [plugins/validate]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: plugin validate checks a plugin or marketplace folder

## Outcome

`plugin validate <path>` checks a plugin folder, a marketplace folder, or a folder of skills, agents and commands, and reports errors and warnings. `--json` prints the report as JSON, `--strict` makes a warning fail, and `--profile directory` adds the checks of the plugin catalog. Demo path: run `plugin validate --json` on a folder with a broken manifest.

## Why

Nothing records `plugin validate`, and Ryuzi answers it as unsupported. Spec: f10-extensions-and-hooks R63.

## Interfaces

Consumes (exists at this ticket's base):
- The `plugin` parser answers a form it does not know, `validate` among them, with `ryuzi: unsupported invocation` on stderr, nothing on stdout, and exit status 1 (existing).
- The plugin manifest and the marketplace file are read from `.ryuzi-plugin/` first, and from `.claude-plugin/` when the first is missing (existing, ADR 0046 amendment of 2026-12-16).

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `plugin validate` is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, through the probe harness (print mode on loopback, a fresh home and profile). The cases are: a valid plugin folder, a plugin folder with a broken manifest, a valid marketplace folder, a marketplace folder with an invalid `marketplace.json`, a folder of skills, agents and commands, a path that does not exist, and each of `--json`, `--strict` and `--profile directory` on a case that differs with it. Three cases are new since 2.1.337: a `plugin.json` whose `commands`, `outputStyles` or `workflows` names a file with an extension that never loads, a marketplace entry whose `hooks` is a path or a list, and a plugin with files in `bin/`. One more runs `/plugin validate <path>` in the shell. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recorded folders, then Ryuzi's messages, exit status and `--json` output equal the recordings, where `.claude-plugin/` reads `.ryuzi-plugin/` and a product name reads Ryuzi's name (ADR 0046, ADR 0003). Verify: a test at AS1 compares the fixtures.
- [ ] AC3 Given `--strict`, then a warning ends with exit status 1 where the same folder without the option ends with 0, as recorded. Given `--profile directory`, then a failed catalog check ends with exit status 1 as recorded. Verify: a test per option at AS1 compares the fixture.
- [ ] AC4 Given a component file with a wrong extension, then `--strict` fails on it (2.1.353). Given a marketplace entry whose `hooks` is a path or a list, then a warning says that it never loads (2.1.349). Given files in `bin/`, then the report has a note and no warning, so `--strict` passes (2.1.346). Verify: a test at AS1 for each case compares the fixture.
- [ ] AC5 Given `/plugin validate <path>` in the shell, then the same report stands in the transcript, and without a path the recorded usage. Verify: a test at AS2 compares the fixture.
- [ ] AC6 The ledger row of R63 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: read the row, run `make docs-index`, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through stdout, stderr and the exit status.

## Scope

Owns: plugins/validate.
Touches shared: none.
Out of scope: The manifest checks at load (27), and what the command reads of a hooks module (73). The hidden `--cowork` option of `plugin validate` (R71, deferred).

## Hints (may be stale)

`apps/cli/src/adapters/input/cli/plugin.rs` holds the `plugin` parser, and `unsupported()` in `apps/cli/src/adapters/input/cli.rs` ends the unsupported forms.

## Open questions

None.
