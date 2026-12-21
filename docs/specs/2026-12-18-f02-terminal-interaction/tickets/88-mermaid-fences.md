---
id: f02-terminal-interaction/88
type: spike
title: "Determine how Ryuzi draws Mermaid fences in replies"
status: done
blocked_by: []
covers: [R82]
areas: []
size: M
risk: medium
human_gate: decision
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 88: Determine how Ryuzi draws Mermaid fences in replies

## Question

Which diagrams, activation path and layout rules should Ryuzi reproduce, and how should the work be split? Spec: f02-terminal-interaction R82, D27.

## Why it matters

The owner requested diagram drawing on 2026-12-21. The reference supplies a conditional terminal plugin. A false default alone cannot tell us whether users can reach it. The drawing tickets need the activation rule and the exact cases that keep the original fence.

## Options

- Implement the supported layouts in the terminal adapter. Measure how much parsing, cell measurement and layout code Ryuzi would own.
- Adapt an existing layout library. Identify its version, dependencies and licence. Show where it needs changes to reproduce the same cells and fallbacks.

Prefer the smaller implementation that reproduces the supported cases within the reference limits. Compare both against the same examples. Recommend how to build the feature without adding diagram kinds or controls.

## Decider

The owner or delegated orchestrator decides the extent and implementation after reviewing the evidence. D27 records the request to plan the feature.

## Done when

- Trace `chunk-916hpqcv.js` in build 2.1.337. `Vt` registers `cc-plugin-mermaid` with availability `ae`. That requires `zA()`, disabled screen-reader mode (`!Vm()`) and `Gt("tengu_mermaid_mod",le)`, with `le` false. Check `Vm` in `chunk-74vjqhew.js` and the pinned value in `chunk-48dbct1s.js` `Gt`. Explain `zA`, registration, availability and actual activation separately. Establish whether a setting, installation or remote switch is needed. Map the observable path to Ryuzi under ADRs 0003 and 0004. If no user or script can reach it, flag product-parity/D23 and product-parity/D46 for the decider before proposing a change to scope.
- Inventory the module's bytes, drawing code, imports and runtime dependencies. Distinguish `Q`'s hook exports from the outer plugin exports. Follow `qt` and `Ke` through `ui.render` for terminal `AssistantMessage` text. Trace `xe` (`renderMermaid`), `Ge` and `Ie` for sequence diagrams and flowcharts. List accepted forms, unsupported kinds, parsing failures and what remains on screen.
- Give boundary examples for `Xe` (20,000 source units), `je` (300 rows) and the growth check against `qe` (60,000). Identify the units and compare just below, at and above each limit. Trace `Ke`'s column fallback `Ut` (80) and `Fe`'s deduction of `Xt` (2) and indentation. Explain narrow widths, multiple fences, the unchanged fallback and successful re-fencing as `mermaid · <kind>` in `Fe` (`withDiagrams`).
- Record the default path and, if the stock harness can enable drawing, the enabled path in `mermaid-fences-120x40.json`. Use conhost at 120x40 with a mock Provider (ADRs 0001 and 0083). Submit a prompt with Enter for each supported kind, an unsupported kind, malformed input and an over-wide diagram. Compare fullscreen, classic and `--ax-screen-reader`. Capture settings, inputs, original fences, resulting labels, cells and fallback text. Save build, cases and evidence id under `tests/fixtures/terminal/`. Explain each unreachable case in `coverage` with file and symbol. Never infer enabled output from a disabled run.
- Follow recordings over findings and flag differences for regression tests. Refer disagreements with source, unresolved alternatives and any required ADR change to the decider. Propose AS2 checks and the `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough` controls for every change to transcript output.
- Put the evidence and recommendation in the family's `research` folder. Propose exact requirement rows and build tickets, each at most M, with dependencies, examples and proof targets. Revisit draft 89 against the fallback cases. Record the ruling in the spec's decision log after review and identify the R82 ledger and ticket changes it requires. This spike builds nothing.

## Answer

On 2026-12-21 the orchestrator ruled under the owner's delegation that Ryuzi follows the enabled reference in fullscreen and classic ([D28](../spec.md#decision-log), following D27). A new Session draws supported flowcharts and sequence diagrams where the reference's fresh profile keeps source. Keep source in screen-reader mode and whenever parsing, limits or fit prevent drawing. Add no command, setting, variable or remote switch.

[Mermaid fences](../research/mermaid-fences.md) explains how a script reached the drawing and why the change affects only display. The [recording](../../../../tests/fixtures/terminal/mermaid-fences-120x40.json) preserves both conditions. Sections 3–6 give the rules and cost of an independent Rust implementation in the terminal adapter. Tickets 89–96 cover the baseline, drawing and final comparison for R82–R86.
