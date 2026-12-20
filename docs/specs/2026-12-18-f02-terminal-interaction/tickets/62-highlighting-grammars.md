---
id: f02-terminal-interaction/62
type: task
title: "Resolve reference aliases and register grammars on first use"
status: ready-for-agent
blocked_by: [61]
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

# 62: Resolve reference aliases and register grammars on first use

## Outcome

A caller can request a grammar by reference name or alias and obtain the upstream scope tree. A first TypeScript request demonstrates dependency loading.

## Why

The renderers need the same grammar selection regardless of previous requests. The upstream spans give ticket 63 a baseline before reference substitutions. Spec: f02-terminal-interaction R4.

## Interfaces

Consumes (exists at this ticket's base):
- `tokenize(text, canonical, registrations) → scope tree or plain(text, reason)` (from 61)
- The case (f) blocks from ticket 18 (existing).

Produces (exact, because other tickets build on it):
- `resolve(name) → canonical or unknown`. Recognise `cedar` and `cedarpolicy` but leave their text plain.
- `highlight(canonical, text) → scope tree or plain(text, reason)`. Retain the unmerged leaf paths and tree boundaries.

## Acceptance criteria

- [ ] AC1 Resolve the full inventory in “The grammars”. Lowercase input, prefer canonical names to aliases and follow `kVn` for collisions. Verify: table-test the inventory including `ls` for `livescript`, `ml` for `sml`, `toml` for `ini`, `html` for `xml`, Cedar, excluded and unknown names.
- [ ] AC2 Register only the requested canonical name and its transitive `VXd` dependencies, once each, including cycles. Verify: trace a first TypeScript call and a repeat through an alias. The measurement record in `results.md`, section 2, lists typescript, css, graphql, xml, handlebars and javascript for that request.
- [ ] AC3 Every shipped grammar registers. Highlight its canonical stem with a newline as in measurements section 3. Only `lsl` falls back to plain text on “too many captures”. Verify: run the sorted smoke test and check that a later valid call succeeds.
- [ ] AC4 Regenerate and commit the unmerged `[text, outer-to-inner scope path]` lists from the pinned upstream scripts for the twelve case (f) blocks. Use an independent upstream walk as in the measurement method. Verify: compare those lists with the corresponding 11.11.2 batch entries from section 8 and test the adapter against the committed data, including text reconstruction.
- [ ] AC5 Update R4 with the tests, remaining gaps and next open ticket. Keep `cedar` explicit. Verify: regenerate the index and run `make docs-check`.

## Test seam

Registry unit tests and an adapter test over `codeHighlighting.blocks` in `tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json`. The committed upstream data must let tests run without the probe directory. No new recording is needed.

## Scope

Owns: highlight/registry.
Touches shared: The private tokenizer’s registration path.
Out of scope: Theme and file selection, drawing, reference pattern changes and writing a Cedar grammar.

## Hints (may be stale)

Read [highlighting-engine.md](../research/highlighting-engine.md) and [highlighting-measurements.md](../research/highlighting-measurements.md) with [ADR 0084](../../../adr/0084-run-highlight-js-in-quickjs.md). Use Names `q5t`, `kVn`, `VXd` and Registry `ept`, `ensureLanguage` in the inventory. Under `D:/ryuzi-probes/orchestrator/tmp/f02-highlight/measure/out/versions/11.11.2/`, join `inputs.json` to `batch-quickjs.jsonl` in input order. The batch also contains Edit lines.

## Open questions

None.
