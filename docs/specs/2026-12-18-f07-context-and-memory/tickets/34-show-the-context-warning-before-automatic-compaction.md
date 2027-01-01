---
id: f07-context-and-memory/34
type: story
title: "The shell shows how much context remains before automatic compaction"
status: ready-for-agent
blocked_by: [24, 39]
covers: [R37]
areas: [compaction/warning]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: The shell shows how much context remains before automatic compaction

## Outcome

The shell reports how close the conversation is to automatic compaction. Demo path: lower the automatic window, finish two short Turns and type a long draft.

## Why

The engine already detects a full window. The composer still shows effort where the reference shows the remaining percentage. Spec: [f07-context-and-memory R37](../spec.md#requirements).

Static reading of the reference, which the recordings confirm or correct (chunk-apeq4vjx.js, `pDt`, `eUs=20000`; chunk-7efwbsvy.js, `Rte`):

- L is the compaction threshold of 39 when automatic compaction is on, and the window less the output reserve when it is off.
- The row appears once the used tokens reach L less 20,000.
- The percentage that remains is `round((L - used) / L * 100)` and never below 0.
- With automatic compaction on, the row is `<n>% until auto-compact`, and `auto-compact next` at 0. For a Model whose window nobody set and that the reference does not hold to a threshold, it is `<n>% context used`, counted against the whole window.
- With automatic compaction off, the row is `Context low (<n>% remaining) · /compact to free up space` in the error colour, and `Context low (<n>% remaining)` when `DISABLE_COMPACT` is set.

## Interfaces

Consumes (exists at this ticket's base):
- The automatic window and enabled state (from 24).
- `the compaction threshold in tokens that the engine reports for the running Model and its settings` (from 39)
- The Session's last usage reading and the shell's effort row (existing).
Produces:
- One right-aligned warning at the current composer position.

## Acceptance criteria

- [ ] AC1 At 120x40 the wrapped draft shows `100% until auto-compact` on row 27 in `auto-compact-prompt-120x40.json`. With the smaller window in `ac2-tagged-tty-120x40.json` it shows `99% until auto-compact`. Verify: compare the draft and submitted snapshots, including the move to row 35.
- [ ] AC2 During the Read round the percentage replaces the effort notice on row 35. No second percentage appears above it. Verify: compare `ac2-midturn-tty-120x40.json` with the same tool and reply sequence.
- [ ] AC3 The percentage stays visible while the tagged summary runs, disappears at `s3` and `type-s4` and returns at `submit-s4`. Manual compaction also clears the settled warning until the following prompt. Verify: compare the tagged case and `ac2-manual-tty-120x40.json` step by step.
- [ ] AC4 The reference is recorded with the reported usage one step below and at the first visible warning, just above 0, and at 0, with automatic compaction on, with `autoCompactEnabled` false, and with `DISABLE_COMPACT` set, as tests/fixtures/context/context-warning-120x40.json, by the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`. Verify: the fixture exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC5 Given that fixture, when Ryuzi runs its cases, then the row, its text, its percentage and its colour equal the recording on both sides of each boundary. Before a usage reading, and below the boundary, no row is drawn: `auto-compact-off-setting-120x40.json`, `auto-compact-off-env-120x40.json`, `ac2-window-floor-120x40.json` and `ac2-pct-high-120x40.json` all stay below it. Verify: a test at the shell seam compares the five fixtures.
- [ ] AC6 R37 cites the screen comparisons separately from the request tests. Verify: inspect the ledger and run `make docs-index` and `make docs-check`.

## Test seam

Use AS2 with a scripted Provider. The `auto-compact-` recordings are in the commit `092bb5b4` and the `ac2-` recordings in the commit `8d758d63` of the bare repository `D:/ryuzi-probes/orchestrator/review-clones.git`, under `fixtures/context/`. This repository holds neither commit. Copy the files that are missing into `tests/fixtures/context/`.

## Scope

Owns: compaction/warning.
Touches shared: the engine's context reading and the shell's composer layout.
Out of scope: changing when a summary runs (39), HTTP refusal messages, print output and the `/context` grid.

## Hints (may be stale)

The commit `79b87bca` of the same bare repository holds an earlier worker's version: the last reported usage, a margin of 20,000 tokens, the rounded percentage and `auto-compact next` at zero. It shows nothing with compaction off, which the static reading above corrects. Keep the calculation in the engine and the text in the shell.

## Open questions

None.
