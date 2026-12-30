---
id: f02-terminal-interaction/48
type: story
title: "The fullscreen transcript remembers the diff sidebar"
status: done
blocked_by: [24]
covers: [R74]
areas: [screen/diff-sidebar]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 48: The fullscreen transcript remembers the diff sidebar

## Outcome

Demo path: Open a repository in fullscreen, resize across both thresholds, close the sidebar and relaunch.

## Why

The width and saved preference determine whether the diff panel shares the screen. Spec: f02-terminal-interaction R74.

## Interfaces

Consumes (exists at this ticket's base):
- The main and detailed views (from 24).
- The `/diff` panel supplied by f08-actions-and-tools/04.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [x] AC1 Record `diff-sidebar-120x40.json` through the stock harness. Capture a non-repository and, where available, a repository with a modified file. Try 109, 110, 143 and 144 columns with `diffSidebarOpen` unset, true and false, open and close, then relaunch. Include classic and loss of main focus. If stock PATH lacks git, identify the repository cases as source-only in `coverage`. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [x] AC2 Follow the recording: chunk-knvn4k26.js `WPr` and `s4i` belong to an older panel that does not run in this build, and the bundled Diff plugin's pane does (`coverage` of the fixture). Require fullscreen and a local repository. With `diffSidebarOpen` absent use 144 columns, with true use 110 and with false stay closed (chunk-f2ctjz0k.js `bNn` and `zwe`). Verify: AS2 plus a width matrix with a temporary repository and the F08 panel.
- [x] AC3 Opening saves true and closing saves false in global state (chunk-knvn4k26.js `X` and `i4i`). Verify: inspect the profile at AS4 and replay the next launch.
- [x] AC4 Update the proof and state of R74 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: screen/diff-sidebar.
Touches shared: the shell frame and its input adapter.
Out of scope: producing the diff itself.

## Open questions

None. The `/diff` panel of f08-actions-and-tools/04 is in the base.
