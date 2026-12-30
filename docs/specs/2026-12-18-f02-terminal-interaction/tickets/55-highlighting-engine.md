---
id: f02-terminal-interaction/55
type: spike
title: "Choose how to carry the syntax highlighter and its grammars"
status: done
blocked_by: [18]
covers: [R4]
areas: []
size: M
risk: medium
human_gate: decision
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 55: Choose how to carry the syntax highlighter and its grammars

## Question

Which engine and grammars should Ryuzi ship to reproduce highlighted reply blocks and Edit diffs? Spec: f02-terminal-interaction R4.

## Why it matters

The implementation tickets for enabled highlighting need a tokenizer before they can compare scope colours. The picker and disabling controls stay in 18. A similar palette over syntect does not establish the same token boundaries.

## Options

- Port the engine with grammars as data. Measure the work needed to reproduce highlight.js matching and any missing regular expression features.
- Embed a script engine to run the bundled highlighter. Measure runtime and packaging costs and check redistribution terms. Keep reference assets outside the repository.

Compare both on the same Windows build, hardware and grammar set. Prefer the smaller option that reproduces the recorded scopes and cells when cold startup costs are comparable. Report the measured trade-off and recommend one option by name.

## Decider

The owner or delegated orchestrator decides after reviewing the measurements.

## Done when

- Inventory registered grammars and aliases from chunk-3w7d04eb.js `registerLanguage`. Map case (f) of `custom-themes-and-highlighting-120x40.json` under `tests/fixtures/terminal/` from 18 to the actual grammars, including fallback. If missing, reproduce 18 AC1(f) with the stock harness on 2.1.337. Check the twelve fences and `.rs`, `.ts` and `.py` Edit diffs under dark, light, dark-ansi, custom and disabled highlighting.
- Separate the reply’s 16-colour map from chunk-h3v5g6aa.js `Le` and its ansi, Monokai Extended and GitHub scope maps. Include word-change backgrounds and removed lines without syntax colour.
- Give examples from the grammars of look-ahead and back-references. Test the required constructs and match results with named Rust libraries and versions. State which can run them faithfully.
- Using isolated measurements without product code, compare package bytes, cold start and time to first highlighted block against the same baseline. Report method, repetitions, spread, scope mismatches and licensing constraints for both options.
- Record the recommendation, evidence, alternatives and decision in the next free ADR in `docs/adr/` when written. Link the decision from the spec log. Write the implementation tickets the decision calls for, each at most M, with blockers and case (f) comparisons. Point R4’s gap at the next open ticket and regenerate the plan and index. This spike writes no product code.

## Answer

On 2026-12-20 the orchestrator ruled under the owner's delegation that Ryuzi will embed QuickJS through `rquickjs` and run upstream highlight.js 11.11.2, minified as published. Ship the 186 shared grammars. Keep `cedar` plain pending an original grammar and use the plain error fallback for `lsl`.

[ADR 0085](../../../adr/0085-run-highlight-js-in-quickjs.md) records the decision in [D19](../spec.md#decision-log). The [reference inventory](../research/highlighting-engine.md) and [measurements](../research/highlighting-measurements.md) give the evidence and the limits of the comparison.
