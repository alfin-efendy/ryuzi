---
id: f02-terminal-interaction/64
type: story
title: "Draw fenced reply blocks in the recorded colours"
status: ready-for-agent
blocked_by: [63]
covers: [R4]
areas: [highlight/replies]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 64: Draw fenced reply blocks in the recorded colours

## Outcome

A reader sees the recorded syntax colours in each reply block. Demo path: Replay the Rust fence in dark and light, then repeat with highlighting off.

## Why

The enabled reply renderer needs the 16-colour map and the recorded behaviour at nested scope boundaries. Spec: f02-terminal-interaction R4.

## Interfaces

Consumes (exists at this ticket's base):
- `resolve(name) → canonical or unknown` (from 62)
- `bounded(canonical, text) → {tree or plain(text, reason), spent}` (from 63)
- The existing Markdown renderer, theme, colour level and highlighting controls.

Produces (exact, because other tickets build on it):
- `reply_block(fence, text, label, theme, level) → styled rows and spent work`. Preserve fence identity for message accounting.

## Acceptance criteria

- [ ] AC1 Use Markdown `Pt` and Reply `H`, `b` for the complete label, then its leading language token. Show a failed full label dimly even if the prefix resolves. Use `plaintext` on failure. Verify: adapter tests cover a suffix, an unknown label, unlabelled fences with `permission` styling and unlabelled indented code. Check the disabled and colour level zero branches against `Pt` and `b`.
- [ ] AC2 Highlight a whole block and apply Reply `S`, `m`, `d`, `r` and map `h` from “The colours”. Use `f` for themes starting with `light`. Verify: table-test the map, dotted fallback, attributes and resets. Compare Rust row 8’s `use` at `fg=12` in dark and `fg=4` in light.
- [ ] AC3 Read `m`, `r`, `d` and follow the styles through to the cells. State the reset and space rules with file and symbol and reproduce them in Ryuzi code. Verify: test the six default-colour cells after nested spans per theme in JavaScript, Python and Bash from section 8. Compare all listed reply spaces and the matching space after YAML `version:`. Preserve spaces that already match.
- [ ] AC4 Match every recorded reply block under `dark`, `light`, `dark-ansi` and `custom`. Preserve `off`, including the dim language label, and bypass the engine when disabled. Verify: compare all twelve blocks in each variant at AS2, including Go tabs, and count calls in the disabled adapter test.
- [ ] AC5 Update R4 with the tests, remaining gaps and next open ticket. Keep `cedar` explicit. Verify: regenerate the index and run `make docs-check`.

## Test seam

Compare case (f) of `tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json` at AS2 on conhost at 120x40. Follow `codeHighlighting` inputs and variant settings. Expand each step’s `styles` over `rows`, including spaces, padding and attributes. The recording wins. Name any residual by variant, step, row, column and expected and actual style in R4. Never adjust the fixture or special-case a cell to hide a difference. Use `variants[].steps` for the latest reply, including its bullet. Keep source-only cases identified separately for the coverage update in 67.

## Scope

Owns: highlight/replies.
Touches shared: Markdown code blocks and the reply style path in the terminal adapter.
Out of scope: Edit colours, general Markdown wrapping (R13), message exhaustion and its notice.

## Hints (may be stale)

Read [highlighting-engine.md](../research/highlighting-engine.md) and [highlighting-measurements.md](../research/highlighting-measurements.md) with [ADR 0085](../../../adr/0085-run-highlight-js-in-quickjs.md). See `chunk-8ztk2q1k.js` and `chunk-gkny85dr.js` in the inventory, and measurements sections 4 and 8. Start at `apps/cli/src/adapters/input/tui/markdown.rs`.

## Open questions

None.
