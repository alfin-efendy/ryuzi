---
id: f02-terminal-interaction/41
type: task
title: "Give 16 environment variables one owner each in the surface lists"
status: ready-for-agent
blocked_by: []
covers: [R30, R63, R64]
areas: [research/environment-ownership]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: Give 16 environment variables one owner each in the surface lists

## Outcome

An agent looking up any of the 16 names finds one owning requirement and the reference call site that changes the behaviour.

## Why

The root table excludes all 16 names. F02 owns nine and comes first in family order, so one documentation task here reconciles the four lists together. It changes no executable behaviour. Spec: [f02-terminal-interaction R30, R63 and R64](../spec.md#requirements) and [product-parity R6, R9, R12, D24 and D47](../../2026-12-17-product-parity/spec.md).

## Interfaces

Consumes (exists at this ticket's base):
- The root exclusion table and the four families' requirement and surface tables (existing).
Produces:
- One `env-var` row per name, with cross-references for later readers of the same variable.

## Acceptance criteria

- [ ] AC1 F02 lists `GH_TOKEN`, `GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN`, `GITHUB_ENTERPRISE_TOKEN`, `GH_HOST`, `GH_REPO` and `GH_CONFIG_DIR` under R30 for the footer's pull request lookup. `APPDATA` belongs to R63 for the Alacritty settings path on Windows. `WSL_DISTRO_NAME` belongs to R64 for terminal identification. Verify: compare the nine rows with `chunk-19h2agpx.js`, `chunk-vd2jpngb.js` and `chunk-gw03y702.js` respectively.
- [ ] AC2 [f08/R32](../../2026-12-18-f08-actions-and-tools/spec.md#requirements) lists `HISTFILE` and `XDG_DATA_HOME` for shell history discovery by `/auto-mode-setup`. It cites f02/R63 for `APPDATA` and keeps the current deferred scope. Verify: compare the two rows and ownership note with `chunk-y4p7wvys.js`.
- [ ] AC3 [f10/R65](../../2026-12-18-f10-extensions-and-hooks/spec.md#requirements) links `SUDO_UID`, `SUDO_GID` and `SUDO_USER` to verification of the invoking user's ownership of the plugin manifest during `plugin eval`. Verify: compare the three rows with `chunk-hhgjddxt.js`.
- [ ] AC4 [f12/R40](../../2026-12-18-f12-background-and-delegated-work/spec.md#requirements) lists `TERMUX_VERSION` and `PREFIX`. With both set, the service and Session sockets use `$PREFIX/tmp` in place of `/tmp`. Verify: compare the two rows with `chunk-he6aan4z.js` and `chunk-nve6b5rm.js`.
- [ ] AC5 The root table drops these 16 exclusions. On the current baseline that leaves 129 names, including 126 environment variables. The family completeness notes explain shared uses and cite the owning rows. Verify: count each name once across all 15 surface tables and zero times in the exclusions. Recount the reason totals and run `make docs-check`.

## Test seam

Use the static reference searches of product-parity R12. No comparator recording is needed for classification. Check the requirement wording against the cited call sites and submit any spec amendments for owner approval.

## Scope

Owns: research/environment-ownership.
Touches shared: the four family surface lists, their requirement descriptions and the root exclusion counts.
Out of scope: implementing the features, changing release scope, reading variable values or adding token filtering to shell commands.

## Hints (may be stale)

Compare each family's `research/surface.md` with `docs/specs/2026-12-17-product-parity/research/not-product-items.md`. Count table entries separately from mentions in the notes.

## Open questions

None.
