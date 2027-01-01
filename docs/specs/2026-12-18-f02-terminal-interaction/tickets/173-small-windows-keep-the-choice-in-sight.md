---
id: f02-terminal-interaction/173
type: story
title: "A small window hides no choice, name or letter"
status: ready-for-agent
blocked_by: []
covers: [R12, R14, R65]
areas: [screen/small-windows]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 173: A small window hides no choice, name or letter

## Outcome

In a narrow or low window the selected option of a dialog, the whole names in a list and every letter of a wide script stay visible. Demo path: open a question with four options in a window of 40 by 15 cells and walk to the last one.

## Why

Five entries of the changelog name what small windows lost. 2.1.345: "small or narrow windows hiding the selected option in questions and `/model`, \"don't ask again\" in prompts for MCP tools, and long setting names in `/config`". 2.1.347: "narrow windows cutting off file names in `/memory` and the default model in `/model`, and hiding \"don't ask again\" for Web Search". 2.1.341: "Hindi, Bengali and similar text being cut at the right edge of the window". 2.1.340: "a freeze when a long file or notebook cell is shown in a very narrow window" and "descriptions of running commands not showing in Hindi, Thai and some other languages". Ryuzi compares its frame at small sizes, and no test opens these dialogs there. The risk is medium: a hidden option can be one that saves a rule. Spec: f02-terminal-interaction R12, R14, R65.

## Interfaces

Consumes (exists at this ticket's base):
- The layout of the dialogs and the cells of a grapheme (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in windows of 60x20, 40x15 and 30x12, when a question with four described options, a Bash prompt with a long command, a prompt for a tool of a tool server, a WebSearch prompt, `/model` with a long Model name, `/memory` with a long path and `/permissions` with a long rule are open and the focus walks to the last option, then the screens are recorded. Verify: the new fixture tests/fixtures/terminal/dialogs-in-small-windows.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each dialog and size, then the option with the focus is on the screen after every key, and its words equal the recording where the texts are the same. Verify: a test at the terminal seam compares the fixture, and a test at the adapter seam walks every dialog at every size from 30x12 to 120x40 and looks for the focused row.
- [ ] AC3 Given a prompt whose last option saves a rule, then that option is visible or reachable before it can be chosen, and a digit never chooses an option that the screen does not show, unless the recording does so. Verify: the same test.
- [ ] AC4 Given Hindi, Bengali, Thai, Arabic and mixed text in a reply, in a question and as the description of a running command, then every letter stands in a row and none is cut at the edge. Verify: a test at the terminal seam at 40 and 120 columns.
- [ ] AC5 Given a file of 20,000 lines and a notebook cell of 200,000 characters shown in a window of 10 columns, then the next frame is drawn within 5 seconds, and a key pressed meanwhile is read and takes effect in the frame after it. Verify: a test that measures the frame and fails at 5 seconds. The pull request names the time of a release build.
- [ ] AC6 The ledger rows of R12, R14 and R65 cite the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at the sizes of AC1 (ADR 0001), against the mock Provider on loopback.

## Scope

Owns: screen/small-windows.
Touches shared: the layout of every dialog.
Out of scope: `/config`, whose list f09-settings-and-policy/24 builds.

## Open questions

None.
