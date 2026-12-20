---
id: f02-terminal-interaction/77
type: story
title: "Highlight Cedar policy blocks with an original grammar"
status: ready-for-agent
blocked_by: [67]
covers: [R4]
areas: [highlight/registry]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 77: Highlight Cedar policy blocks with an original grammar

## Outcome

Demo path: Ask the mock Provider for the same policy in `cedar` and `cedarpolicy` fences. Compare the coloured cells and turn highlighting off.

## Why

Both names resolve but the text stays plain and an automatic language guess cannot try Cedar. Spec: f02-terminal-interaction R4.

## Interfaces

Consumes (exists at this ticket's base):
- `bounded(canonical, text) → {tree or plain(text, reason), spent}` (from 63)
- `reply_block(fence, text, label, theme, level) → styled rows and spent work` (from 64)
- The message limits and cached work checks (from 67).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `cedar-highlighting-120x40.json` through the stock harness. Send identical fenced policies labelled `cedar` and `cedarpolicy` in dark, light and disabled launches using the case (f) settings of `custom-themes-and-highlighting-120x40.json`. Include permit and forbid statements, a condition, built-ins, booleans, an annotation, a qualified type, a quoted string, a number, a line comment and an ordinary identifier. Verify: inspect source text, labels, settled rows and style spans including spaces.
- [ ] AC2 Write an original grammar from the behaviour of `chunk-48dbct1s.js` `sM` and `gol`. Match the keyword, built-in, literal, meta and type boundaries, quoted strings, numbers and line comments. Keep the upstream 186 unchanged (ADR 0085). Verify: compare scope paths for each class, near misses and plain punctuation. Review provenance and confirm no reference code or assets ship.
- [ ] AC3 Register Cedar once when the lazy core starts (`chunk-zy0nrb0r.js` `xe.core`). Both names use that grammar. Count it exactly once in the tree allowance and include it in guesses across loaded languages. Verify: replace the plain-only assertions with first-use and alias tests. Check the `http` guess, charged work and allowance before and after loading another language. Use a genuinely unavailable grammar for the skipped-call control.
- [ ] AC4 Draw the enabled fences and preserve plain output with highlighting off. Verify: compare AC1 cells and attributes at AS2. Exercise a redraw under the message budget and the existing error and bounds fallbacks.
- [ ] AC5 Replace the Cedar gap in R4 with the new proof. Retain `lsl` and unrelated gaps. Verify: review source-only coverage, regenerate the index and run `make docs-check`.

## Test seam

Use the registry, work counter and bounded tokenizer tests alongside `terminal_theme`. Preserve the case (f) baseline. A Session that draws no code must still start no engine.

Use the stock harness for AS2 on conhost at 120x40 (ADR 0001). Save build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. Build unreachable cases from source and name the reason and symbols in `coverage`. If the recording contradicts this ticket, follow it and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: highlight/registry.
Touches shared: the terminal highlighter registry and its work tests after the limits in 67.
Out of scope: changing highlight.js, shipping the reference bundle, new runtime privileges and fixing `lsl`.

## Hints (may be stale)

See `highlight/registry/tests.rs`, `registry/limits.rs`, `registry/checks.js` and `registry/work.js` under the terminal adapter. The allowance currently adds a place for the missing Cedar grammar.

## Open questions

None.
