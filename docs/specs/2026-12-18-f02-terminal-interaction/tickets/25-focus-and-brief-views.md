---
id: f02-terminal-interaction/25
type: story
title: "/focus and /brief toggle their views"
status: draft               # waits for the answers to the open questions on R19
blocked_by: [03, 24]
covers: [R18, R19]
areas: [screen/focus-and-brief]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: /focus and /brief toggle their views

## Outcome

`/focus` toggles the focus view, which shows only the prompt, a summary and the reply. When brief mode is on (the `--brief` root option or `RYUZI_BRIEF`), `/brief` and Ctrl+Shift+B toggle the brief-only view. Demo path: Run `/focus` twice in the fullscreen renderer, then start with `--brief` and press Ctrl+Shift+B.

## Why

R18 is unmeasured: nothing records `/focus`; Ryuzi lists it and does nothing on Enter. R19 is unmeasured: nothing records `/brief` or Ctrl+Shift+B, and Ryuzi has neither. Spec: f02-terminal-interaction R18, R19 and decision D13, which makes the `--brief` option an item of R19.

## Interfaces

Consumes (exists at this ticket's base):
- `app:toggleBrief` bound to `ctrl+shift+b` in the Global context (from 03)
- The `viewMode` setting, read as `default`, `verbose` or `focus` (from 24)
- `/tui` and the renderer choice, with `/tui fullscreen` and `/tui classic` (existing)
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/focus` is recorded as a new fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures of that folder: in the fullscreen renderer twice (on, then off) with a Turn before and after, in the classic renderer once, and with `viewMode` set to `focus` in the settings file in both renderers. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id of the run.
- [ ] AC2 R18: Given each case of the AC1 fixture, then `/focus` draws the same rows: the view that shows the prompt, a summary and the reply, the system rows `Focus view enabled` and `Focus view disabled`, and in the classic renderer the row that names `/tui fullscreen`, with Ryuzi's name and `RYUZI_NO_FLICKER` in place of the reference's (ADR 0003, ADR 0004). The state is saved as `briefTranscript` in the profile's global state file. Verify: a test at the AS2 seam compares the AC1 fixture at 120x40, and reads the saved state through the profile after exit (AS4).
- [ ] AC3 The reference's brief mode is recorded as a new fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures: with brief mode on through the reference's `CLAUDE_CODE_BRIEF` variable, a Turn in which the Model calls the `SendUserMessage` tool, Ctrl+Shift+B pressed twice, and `/brief` typed. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id.
- [ ] AC4 R19: Given brief mode on and the AC3 fixture, then Ctrl+Shift+B and, where the AC3 fixture shows it listed, `/brief` toggle the brief-only view with the rows and the system rows the fixture records, and Ctrl+Shift+B does nothing when brief mode is off. Verify: a test at the AS2 seam compares the AC3 fixture at 120x40.
- [ ] AC5 The ledger rows of R18 and R19 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, `make docs-index` was run and `index.md` is committed. Verify: read the rows, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Edge cases to pin

- In the classic renderer `/focus` does not turn the view on. With `viewMode` set to `focus` it says that the setting holds it, and otherwise it names `/tui fullscreen` (chunk-apeq4vjx.js, the `focus` command).
- Ctrl+Shift+B turns the brief-only view off when it is on, also when brief mode is no longer enabled (chunk-7efwbsvy.js).
- `/brief` is enabled in the reference only through `tengu_kairos_brief_config.enable_slash_command`, a flag of the vendor's service that is false unless set (chunk-q16xncwp.js).

## Scope

Owns: screen/focus-and-brief.
Touches shared: the `--brief` row of root help (existing, `apps/cli/src/adapters/input/cli/help.rs`).
Out of scope: the rows of other tickets of this set, the `SendUserMessage` tool (f08-actions-and-tools R52), and 80x24 comparisons that have no recording at that size.

## Hints (may be stale)

- The probe harness: `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` states its rules. The harness launches the reference at 120x40; `tools/conpty-capture/README.md` lists the step actions.
- The reference decides brief mode in chunk-dtmdgz2w.js (`cns`: the variable `CLAUDE_CODE_BRIEF` or the vendor flag `tengu_kairos_brief`).

## Open questions

- R19 and the `--brief` option. The spec's decision D13 gives `--brief` to R19 (this family), while f08-actions-and-tools ticket 22 lists it as F01's and its row R52 names F01. Who delivers the option's parsing and the variable `RYUZI_BRIEF` that turn brief mode on? Waiting for the answer of the orchestrator.
- R19 and the `SendUserMessage` tool. The brief-only view shows what that tool sends, and Ryuzi has no such tool at this ticket's base (f08-actions-and-tools ticket 22 delivers it). Waiting for the answer on whether this ticket waits for it.
- R19 and `/brief`. The reference enables `/brief` only through a flag of the vendor's service, which the harness cannot set, so the recording may show it unlisted. Waiting for the answer on whether `/brief` stays in R19 (spec change).
