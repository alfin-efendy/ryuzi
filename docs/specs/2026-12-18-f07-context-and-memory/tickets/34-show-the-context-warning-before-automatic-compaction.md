---
id: f07-context-and-memory/34
type: story
title: "The shell shows how much context remains before automatic compaction"
status: draft
blocked_by: [24]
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

## Interfaces

Consumes (exists at this ticket's base):
- The automatic window and enabled state (from 24).
- The Session's last usage reading and the shell's effort row (existing).
Produces:
- One right-aligned warning at the current composer position.

## Acceptance criteria

- [ ] AC1 At 120x40 the wrapped draft shows `100% until auto-compact` on row 27 in `auto-compact-prompt-120x40.json`. With the smaller window in `ac2-tagged-tty-120x40.json` it shows `99% until auto-compact`. Verify: compare the draft and submitted snapshots, including the move to row 35.
- [ ] AC2 During the Read round the percentage replaces the effort notice on row 35. No second percentage appears above it. Verify: compare `ac2-midturn-tty-120x40.json` with the same tool and reply sequence.
- [ ] AC3 The percentage stays visible while the tagged summary runs, disappears at `s3` and `type-s4` and returns at `submit-s4`. Manual compaction also clears the settled warning until the following prompt. Verify: compare the tagged case and `ac2-manual-tty-120x40.json` step by step.
- [ ] AC4 The shell hides the warning with automatic compaction disabled, before a usage reading or outside the warning range. Verify: compare `auto-compact-off-setting-120x40.json`, `auto-compact-off-env-120x40.json`, `ac2-window-floor-120x40.json` and `ac2-pct-high-120x40.json`. Test both sides of the newly recorded boundary.
- [ ] AC5 R37 cites the screen comparisons separately from the request tests. Verify: inspect the ledger and run `make docs-index` and `make docs-check`.

## Test seam

Use AS2 with a scripted Provider. Bring the missing `auto-compact-` cases from `092bb5b4` and `ac2-` cases from `8d758d63` into `tests/fixtures/context/`. Reuse the disabled case if already present. A new recording must vary reported usage around the first visible warning and around zero remaining.

## Scope

Owns: compaction/warning.
Touches shared: the engine's context reading and the shell's composer layout.
Out of scope: changing when a summary runs, HTTP refusal messages, print output and the `/context` grid.

## Hints (may be stale)

The worker in `79b87bca` used the last reported usage, a margin of 20,000 tokens and the rounded percentage of the threshold still available. It rendered `auto-compact next` at zero. Check those assumptions against the comparator before encoding them. Keep the calculation in the engine and the text in the shell.

## Open questions

At what remaining token count does the warning first appear, how does it round, and what replaces the percentage at zero? The 99% and 100% captures do not settle these boundaries.
