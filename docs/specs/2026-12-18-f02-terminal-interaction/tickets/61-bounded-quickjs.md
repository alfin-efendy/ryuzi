---
id: f02-terminal-interaction/61
type: task
title: "Run the published highlighter on demand within time and memory bounds"
status: ready-for-agent
blocked_by: [55]
covers: [R4]
areas: [highlight/runtime]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 61: Run the published highlighter on demand within time and memory bounds

## Outcome

The terminal adapter can request a Rust scope tree without starting a script engine for a Session that shows no code. Exercise the first request and a forced failure in an adapter test.

## Why

Ticket 62 needs a bounded tokenizer that can execute upstream scripts without host access. Spec: f02-terminal-interaction R4.

## Interfaces

Consumes (exists at this ticket's base):
- The engine choice and distribution terms of ADR 0085 (from 55).
- The terminal adapter and Session lifecycle (existing).

Produces (exact, because other tickets build on it):
- `tokenize(text, canonical, registrations) → scope tree or plain(text, reason)`. Registrations are the ordered canonical grammar names to load on demand. Preserve child boundaries and unmerged text leaves with their outer-to-inner scopes. Distinguish errors and exhausted bounds.

## Acceptance criteria

- [ ] AC1 Vendor the unchanged minified core and only the 186 selected minified scripts together with `LICENSE` in a dedicated directory. Pin `@highlightjs/cdn-assets` 11.11.2 and its package integrity from ADR 0085. Verify: check the archive against the pin, then compare bytes and inventory with the published package and ADR exclusions.
- [ ] AC2 Include the notices for highlight.js (BSD-3-Clause), QuickJS and `rquickjs` (MIT) in the existing notice format. Keep wrappers separate and ship no reference assets. Verify: compare with each licence in ADR 0085’s evidence and inspect the build inputs.
- [ ] AC3 Build QuickJS through `rquickjs` with the C compiler already needed for `ring` in `Cargo.lock`. Only the terminal adapter loads the engine and scripts, on the first highlight. Verify: build offline with the staged dependencies and count initialisations across a code-free Session, a first Rust request and a repeat.
- [ ] AC4 Pass input as a value to `highlight` with `ignoreIllegals` true. Expose no filesystem, process or network bindings. Verify: inspect bindings and test that script-like input round-trips unchanged without executing or mutating a runtime sentinel.
- [ ] AC5 Enforce finite per-call time and memory bounds, including lazy loading and matching. Document the chosen bounds and how the ordinary grammar and block tests fit. Errors or either bound return the original text plain. Verify: force each bound separately, including during pattern matching, and an exception. Check the shell stays responsive and the next Rust call succeeds.
- [ ] AC6 Update R4 with the tests, remaining gaps and next open ticket. Keep `cedar` explicit. Verify: regenerate the index and run `make docs-check`.

## Test seam

Unit tests at the private tokenizer boundary and a terminal adapter test for Session startup. Use controlled limits and a timeout on the test harness. No new terminal recording is needed.

## Scope

Owns: highlight/runtime.
Touches shared: CLI dependency declarations, the workspace lockfile and `THIRD_PARTY_NOTICES.md`.
Out of scope: Resolution, dependency selection, reference work accounting, styles and a public engine port.

## Hints (may be stale)

Read [highlighting-engine.md](../research/highlighting-engine.md) and [highlighting-measurements.md](../research/highlighting-measurements.md) with [ADR 0085](../../../adr/0085-run-highlight-js-in-quickjs.md). Use the package and registry paths in ADR 0085. The core is `es/core.min.js` and the language files are under `es/languages/`. See measurements sections 3 and 8.

## Open questions

None.
