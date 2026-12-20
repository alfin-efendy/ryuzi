---
id: f02-terminal-interaction/66
type: story
title: "Colour context and additions in Edit results by theme and colour level"
status: ready-for-agent
blocked_by: [63, 65]
covers: [R4]
areas: [highlight/edit]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 66: Colour context and additions in Edit results by theme and colour level

## Outcome

A reader sees highlighted context and additions beside a removal without syntax colours. Demo path: Replay the Rust, TypeScript and Python Updates under each recorded theme.

## Why

Edit uses a different palette and scope lookup from replies. The recorded spaces include indentation next to the addition marker. Spec: f02-terminal-interaction R4.

## Interfaces

Consumes (exists at this ticket's base):
- `resolve(name) → canonical or unknown` (from 62)
- `bounded(canonical, text) → {tree or plain(text, reason), spent}` (from 63)
- `edit_base(hunk, theme, level, dimmed, highlighting) → rows with gutters, markers, base styles and word ranges` (from 65)
- The terminal’s existing colour level and highlighting controls.

Produces (exact, because other tickets build on it):
- `edit_rows(hunk, file, first line, theme, level, dimmed) → styled rows`. Keep line order and the per-hunk language state.

## Acceptance criteria

- [ ] AC1 Select the language as Edit `de` does. Try the basename and first component, extension, then first-line hints after an optional byte order mark. Leave unresolved code plain. Verify: table-test the named files, shebangs, PHP, XML, precedence and unknown cases in “Edit diffs”.
- [ ] AC2 Apply the existing controls through the gates in `zTe`, `ANo` and `xNo` from “Edit diffs”. Follow `Q.buildRows`, `ge` and `Ie` for each eligible context or added line with an appended newline. Verify: trace calls for separate lines without parser carryover, skipped addition continuations, removals and backslash notes. A thrown error clears the language for the remaining lines.
- [ ] AC3 Choose `ansi` first, then Monokai Extended for dark and GitHub otherwise. Apply `ce` for truecolor at level 3 or above outside ANSI themes and `color256` below, including `Re` on dark additions. Verify: table-test `Le`, `ae`, `G`, `we`, `ke` and every map entry against the inventory’s Edit tables, including storage keywords and default context foreground.
- [ ] AC4 Trace `fe` and `Ae` through cell rendering. State the rule for enclosing scopes, full then first-component lookup and spaces with its file and symbol. Implement it independently. Verify: test all Edit spaces in measurements section 8, including Rust row 28 columns 9–12 next to `+`, and guard already matching spaces.
- [ ] AC5 Match complete Edit result cells for `edit-rs`, `edit-ts` and `edit-py` in `dark`, `light`, `dark-ansi`, `custom` and `off`. Preserve 65’s backgrounds and unhighlighted removals. Verify: compare at AS2 including the Rust `dark` row 28 comment at `fg=#75715e,bg=#044700`. Check `off` bypasses tokenization.
- [ ] AC6 Update R4 with the tests, remaining gaps and next open ticket. Keep `cedar` explicit. Verify: regenerate the index and run `make docs-check`.

## Test seam

Compare case (f) of `tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json` at AS2 on conhost at 120x40. Follow `codeHighlighting` inputs and variant settings. Expand each step’s `styles` over `rows`, including spaces, padding and attributes. The recording wins. Name any residual by variant, step, row, column and expected and actual style in R4. Never adjust the fixture or special-case a cell to hide a difference. Test palette branches absent from the recording in the adapter and identify them for 67.

## Scope

Owns: highlight/edit.
Touches shared: The Edit result rows from 65.
Out of scope: Colour detection and Edit permission prompt levels (R5), F08 file prompts and tool execution, the sidebar and cumulative hunk limits.

## Hints (may be stale)

Read [highlighting-engine.md](../research/highlighting-engine.md) and [highlighting-measurements.md](../research/highlighting-measurements.md) with [ADR 0085](../../../adr/0085-run-highlight-js-in-quickjs.md). See `chunk-h3v5g6aa.js` and `chunk-nvn26ctv.js` in the inventory and measurements sections 4 and 8. Use `RYUZI_SYNTAX_HIGHLIGHT` as in ticket 18.

## Open questions

None.
