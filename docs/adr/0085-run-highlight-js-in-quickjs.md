# 0085. Run highlight.js in QuickJS

- Status: accepted
- Date: 2026-12-20
- Decided by: the orchestrator under the owner's delegation
- Kind: architecture, terminal rendering
- Deviates from reference: no
- Spec: f02-terminal-interaction/R4
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The reference highlights whole Markdown blocks and individual Edit lines. Each renderer maps the same kinds of scopes to different styles. [Spike 55](../specs/2026-12-18-f02-terminal-interaction/tickets/55-highlighting-engine.md) asked how Ryuzi could reproduce those boundaries and colours without distributing the reference bundle.

The isolated probes compared QuickJS and Boa on Windows while other workers and the test gate shared the host. With minified highlight.js 11.13.0, QuickJS added 2,385,408 bytes to the release baseline and Boa added 15,303,168. Median core setup took 4.308 ms and 17.273 ms respectively. The first Rust call took 3.953 ms and 21.657 ms at the median. The engines disagreed on the Bash and HTML span lists. QuickJS matched 2,258/2,300 reply foregrounds and Boa matched 2,146/2,300. Both matched 374/394 Edit foregrounds.

## Decision

Ryuzi embeds QuickJS through `rquickjs` in the terminal adapter and runs upstream highlight.js 11.11.2, minified as published.

In case (f), QuickJS with 11.10.0, 11.11.1, 11.11.2 and 11.12.0 tied at 34 differing reply cells and 20 differing Edit cells across dark and light. Releases 11.9.0 and 11.13.0 each differed on 42 reply cells and 20 Edit cells.

The releases tested from 11.9.0 through 11.11.2 have 192 languages. The reference omits `1c`, `gml`, `isbl`, `mathematica`, `maxima` and `sqf` and adds its own `cedar`, giving 187. Release 11.12.0 adds `freedesktop` and 11.13.0 adds `odin`, both absent from the reference. Release 11.11.2 is the newest with the matching upstream list and the best recorded agreement. Ship the 186 shared grammars.

## Options not chosen

- **`boa_engine`.** The measured executables were larger, the calls slower and the reply foregrounds less accurate.
- **A Rust engine reading upstream grammars as data.** The port is feasible. After four mechanical rewrites, `fancy-regex` compiled all 6,659 pattern occurrences. The 9,060 match and capture comparisons for the twelve recorded grammars found no differences. A port would still have to implement combined matchers, sublanguage detection, relevance and callbacks, then track upstream changes. The probe found 70 callback properties in 21 grammars, with 63 distinct functions when counted within each language. Both approaches carry grammar data. No Rust engine was written, so its size is unknown. Keep this costlier implementation as the fallback if embedding fails a requirement below.
- **Run the reference bundle.** Its headers reserve the vendor’s rights. Ship none of its code or exported assets. Upstream highlight.js permits redistribution with its BSD-3-Clause notice.
- **V8.** Building V8 from the Node.js sources is disproportionate for a terminal highlighter.
- **A different Rust highlighter.** A Sublime grammar in syntect can use similar colours but gives different token boundaries. R4 needs the recorded cells.

**Amended 2026-12-20 (owner ruling: the fallback is syntect with two-face).** The owner had the two Rust terminal programs he keeps as references checked. Both highlight natively: codex with `syntect` 5 and `two-face` 0.5 (`D:/Documents/repo/reference/codex/codex-rs/tui/src/render/highlight.rs`), grok-build with `syntect` 5.3 and `two-face` 0.4 (`D:/Documents/repo/reference/grok-build/crates/codegen/xai-grok-markdown/src/syntax.rs`), each with Sublime grammars and the Oniguruma regex library. Neither runs a script engine for highlighting; codex's V8 serves another feature. The owner then ruled: the build goes on with QuickJS, and the result decides. If the orchestrator judges the built highlighter unfit or its performance poor, `syntect` with `two-face` is the fallback. This supersedes the sentence above that keeps the Rust port as the fallback.

The orchestrator judges on what tickets 61, 64 and 66 report: the engine's bounds hold in their tests, the recorded cells of case (f) are reached but for the residuals R4 names, a first block and a block drawn again cost about what the measurements show, a streamed reply does not stall the shell, and the executable grows by about the measured size. Taking the fallback gives up the recorded token boundaries, so it needs a record of its own then, with `Deviates from reference: yes` for the highlighted cells of R4.

## Consequences

### Build and distribution

Keep the engine, scripts and drawing code in the terminal adapter under [ADR 0074](0074-keep-one-executable-in-layers-with-dependencies-pointing-inward.md). QuickJS needs a C compiler. The workspace already needs one for `ring`, which depends on `cc`.

Vendor the minified core and selected language scripts unchanged in their own directory with the upstream `LICENSE`. Pin `@highlightjs/cdn-assets` 11.11.2 with package integrity `sha512-0EbO6W7VFmYujj6XIqW0Lp3Hngkm6KSJufX4M+sN8qmuqGayWtLo3TY7yJxR23FLzDSBeTgWHIN0rHD49BUF+w==`. Carry the notices for highlight.js (BSD-3-Clause), QuickJS (MIT) and `rquickjs` (MIT) in `THIRD_PARTY_NOTICES.md`.

### Runtime and rendering

- Create the engine and load scripts only on the first highlighted block or diff. A Session without code creates no engine. Register each grammar with its dependencies on first use.
- Expose no files, processes or network to scripts. Pass code as a value and never evaluate it. Bound time and memory per call. On error or either bound, draw plain text so a runaway pattern cannot freeze the shell.
- Follow the reference names, aliases and separate Markdown and Edit resolution rules, including missing and unknown languages. Rebuild Registry pattern substitutions and limits in Ryuzi’s own code. Enforce the grammar length ceilings, work budgets and diff truncation. Where Message `mr` shows its notice, show it once per message. “Syntax highlighting stops here. This message has more code than is highlighted at once.”
- Keep `cedar` plain until a ticket supplies an original grammar. Keep this gap in R4. QuickJS registers `lsl` but fails on first highlight in every tested release with “too many captures”. Use the plain error fallback.
- Compare against case (f). Six cells per theme return to default after nested string spans. The differing spaces take the colour to their left. Trace Reply `m`, `r`, `d` and Edit `fe`, `Ae` before attributing either effect to a rule. Document each rule and its source location, implement it independently and name any remaining differing cells in R4. A blanket space rule would break matching cells.

### Open points

The smoke test covers one short line per grammar. The recorded blocks cover twelve top-level grammars and ASCII. Individual regex matches leave combined matchers, ordered modes, callbacks, sticky restarts, relevance, sublanguages, Unicode folding and surrogate pairs unproven. The probes used only the dependencies and aliases needed for case (f). They omitted the full reference loader, registry replacements and work limits.

The recording has no scope trace. Foregrounds alone leave scopes, attributes, backgrounds, word bands and disabled behaviour unverified. Memory use, worst-case runtime, distribution overhead, in-product performance and idle-host timings remain unmeasured. The runtime bounds need testing in the adapter.

## Evidence

- [Reference inventory, callers, colours, limits and alternatives](../specs/2026-12-18-f02-terminal-interaction/research/highlighting-engine.md) and [measurements, sections 3 to 8](../specs/2026-12-18-f02-terminal-interaction/research/highlighting-measurements.md) support [decision D19](../specs/2026-12-18-f02-terminal-interaction/spec.md#decision-log). [Case (f)](../../tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json) records the cells.
- Under `D:/ryuzi-probes/orchestrator/tmp/f02-highlight/`, compare the published `es/languages/` lists with the inventory. See `versions/v11.11.2/package/LICENSE` and `versions/all.json` at `versions["11.11.2"].dist.integrity`.
- [Cargo.lock](../../Cargo.lock) lists `ring` and `cc`. The Cargo registry paths in `D:/ryuzi-probes/orchestrator/build/yhl-meta.log` locate `rquickjs-0.15.0/LICENSE`, `rquickjs-sys-0.15.0/quickjs/LICENSE` and the latter crate’s `build.rs`.
