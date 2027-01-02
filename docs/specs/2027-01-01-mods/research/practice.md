# practice: how can a Rust program run third parties' TypeScript and JSX modules inside itself, and how do the real ways compare for Ryuzi?

> Research note of 2027-01-01 for [the spec of mods](../spec.md), which answers the questions at its end.

## Answer

- The work is two separate parts: a transpiler (TS/JSX to ES modules) and an engine. The reference's contract is classic-runtime JSX with `h`/`Fragment`, ES modules whatever the suffix, ES2023 types, and no `import()` (T/docs-358/claude-code.d.ts-49630be7.txt:23-27, 73-81, 24283-24293).
- Ryuzi already embeds QuickJS-NG 0.18.0 through `rquickjs` 0.15.0, in the shell and in the engine, with memory, stack and interrupt bounds for workflows (docs/adr/0088:21, 35-48). It uses no module loader there (0088:61).
- Realistic engines: QuickJS, V8 (`deno_core`), Boa, Wasmtime with a JS component (table 1). In-process transpilers that are Rust crates: Oxc and SWC (table 2).
- The mod globals are a short closed list with no timers (d.ts:24270-24405). QuickJS supplies only a few of them; the host must supply the rest.
- `$.wasm.compile` gives mods the `WebAssembly` API (d.ts:24273-24275, 24408-24470). QuickJS has none (ADR 0088:58).
- Of the programs checked, Figma runs third-party JS in QuickJS (itself compiled to Wasm). Zed, Lapce and Zellij run compiled Wasm, not JS.

## Table 1: engines

Keys in brackets are in "Sources" with their dates.

| | QuickJS-NG via `rquickjs` | V8 via `deno_core` | Boa | Wasmtime + JS component |
|---|---|---|---|---|
| Language level | README: "ES2020" [R1]; project: "latest" [Q2]; test262.fyi `qjs_ng` 83.40%, `qjs` 98.97% [T1] | test262.fyi `v8` 97.65% [T1] | >90% [B1]; 95.41% [T1] | SpiderMonkey [C1]; `sm` 98.46% [T1] |
| Async | Promises ↔ Rust futures, `AsyncRuntime` [R1][R2] | Event loop the host polls [D2] | Promise and native async jobs; built-in executor blocks [B3] | Exports become sync; imports only sync [C1] |
| Memory limit | Per runtime; no-op with custom allocator [R2], so Ryuzi meters in its allocator [A88] | Near-heap-limit callback [D2] | None listed in `RuntimeLimits` [B2] | Per linear memory, `StoreLimits` [W3] |
| Time limit | None built in; host's interrupt handler checks a clock [A88] | None found; host watchdog plus terminate [V2] | None listed [B2] | Epochs (wall time) or fuel [W2] |
| Endless loop | Interrupt, uncatchable [A88] | `terminate_execution` from any thread, uncatchable [V2] | Loop-iteration limit [B2] | Epoch or fuel trap [W2] |
| Isolate per plugin | Runtime + Context each [A88] | One `JsRuntime` each; `!Send` [D2] | One Context each; isolation not verified [B1] | One Store and component each; engine embedded per component [C1] |
| Added to executable (Windows) | 2,385,408 bytes, measured; already paid [A85] | Linked size not found; `.lib.gz` alone 41.5 MB [V1] | 15,303,168 bytes, measured [A85] | Linux: 2.1 MB runtime-only, 19 MB default C API [W4]; plus ~8 MB engine per component [C1] |
| Build on Windows | Already builds, needs C compiler [A85]; VS 2022+ supported [Q3]; `rquickjs` README still says MSVC "experimental" [R1] | Prebuilt MSVC library [V1]; source build takes 30+ min [V3] | Pure Rust (inferred); measured on Windows [A85] | MSVC is Tier 1 [W1]; ComponentizeJS on Windows not stated [C1] |
| Licence (allowed by `deny.toml`:22-34) | MIT [A85]; yes | crates MIT [D1][V3]; V8's own not checked | Unlicense OR MIT [B4]; yes | Apache-2.0 WITH LLVM-exception [W5][C1]; yes |
| Maturity | `rquickjs` "mostly stable" [R1]; NG 0.19.0, 2026-12-23 [Q1] | `deno_core` 0.415.0, 2026-12-22, still 0.x [D1] | "experimental" [B1]; 0.22.0, 2026-08-28 [B4] | Wasmtime 52.0.1 Tier 1 [W5][W1]; ComponentizeJS "experimental" [C1] |

## Table 2: TypeScript/JSX to JavaScript

| | Oxc | SWC | esbuild | Hermes |
|---|---|---|---|---|
| Covers | TS strip (isolated modules), classic/automatic JSX, legacy decorators, lowering to ES2015 [O1][O2] | TS and JSX parse and transform crates [S1][S2][S3] | TS incl. enums and namespaces, JSX; no type check [E1] | Erasable TS only: enums, value namespaces, parameter properties fail [H1]; TSX not documented [H1] |
| Use from Rust | Crate [O1] | Crates; also under `deno_ast` [S2][N1] | Go program and JS/Go API, so a child process (inferred) [E2] | C++ engine, no Rust crate found [H2] |
| Size | npm binary 1.95 MB, macOS arm64 [O3] | 37.5 MB, same basis [O3] | Windows x64 package 11.7 MB [E3] | Not found |
| Speed | 3–6× faster than SWC (Oxc's own benchmark) [O3] | baseline [O3] | README claim only, against other bundlers [E2] | Not found |
| Licence | MIT [O4] | Apache-2.0 [S2][S3] | MIT [E2] | MIT [H2] |
| Maturity | 0.165.1, 2026-12-28; MSRV 1.99.0, Ryuzi has 1.101.0 [O4] | 59.x, 2026-12 [S2][S3] | 0.28.2, 2026-08-08 [E4] | React Native's default; TS "a priority", unfinished [H2] |

## What QuickJS lacks for a mod's globals

| Global (d.ts:24282-24470) | QuickJS-NG 0.18.0 | Who can provide it |
|---|---|---|
| `h`, `Fragment` | no | the host |
| `URL`, `URLSearchParams` | no | host over the `url` crate (already a dependency); `llrt_url` |
| `TextEncoder`, `TextDecoder` | no | host; `llrt_util` |
| `AbortController`, `AbortSignal` | no | host; `llrt_abort` |
| `structuredClone` | no | host |
| `crypto.subtle.digest`, `randomUUID`, `getRandomValues` | no | host (`ring` is in the lock file); `llrt_crypto` |
| `atob`, `btoa`, `performance.now` | yes in `Context::full`; Ryuzi's workflow intrinsic list omits them | engine |
| `WebAssembly` | no | host bridge to a Wasm runtime |
| `console` (Client modules only) | not found in the core | host |
| `setTimeout`, `fetch`, `Intl` | no | not in the mod list: waits go through `$.clock`, HTTP through `$.http.fetch` |

Evidence: a search of `rquickjs-sys-0.15.0/quickjs/quickjs.c` finds `atob`/`btoa` (64738), `queueMicrotask` (57825), `performance` (2989), `DOMException`, and none of the "no" names; `setTimeout` is only in `quickjs-libc.c:4469`, which Ryuzi does not expose (ADR 0088:61). `Intl` is unlikely ever [Q4].

`llrt_modules` (AWS, Apache-2.0): partial support [L1]; the published 0.8.1-beta (2026-07-28) needs `rquickjs` ^0.11 [L2], main uses 0.15 [L3]; LLRT calls itself experimental and does not state Windows support [L4]. V8's counterpart is `deno_web`/`deno_fetch`/`deno_crypto` [N2]. Boa's `boa_runtime` has URL, timers, fetch, `structuredClone`; no crypto listed [B5]. StarlingMonkey has nearly all of them [C1].

## Programs with third-party plugins

| Program | How | Source (read 2027-01-01) |
|---|---|---|
| Figma | QuickJS compiled to Wasm, replacing a same-VM Realms shim after vulnerabilities | figma.com/blog/an-update-on-plugin-security (2019-10-02) |
| Zed | Rust to Wasm components in Wasmtime; epoch interruption so a guest yields | zed.dev/docs/extensions/developing-extensions; `wasm_host.rs` of its crate `extension_host` |
| Zellij | Wasm; moved from Wasmtime to the `wasmi` interpreter in 0.44.0 (2026-03-23) | github.com/zellij-org/zellij/releases |
| Lapce | WASI on Wasmtime | `lapce-proxy/src/plugin/wasi.rs` |
| Helix | none merged; Steel (Scheme) PR still a draft | github.com/helix-editor/helix/pull/8675 |

## Details for the spec

- Beyond transpiling, the reference needs source analysis: refuse `import()` (d.ts:27) and read `<Client>` surface modules off the source (d.ts:24290-24292). A transpiler with an AST can serve both.
- Also required by d.ts:24273-24280: `eval`/`new Function` on strings throw (ADR 0088:57 already does this), and assigning `__proto__` on non-functions writes an own key. No engine option for the latter was looked for.
- The existing bounds are per stretch and per run. A mod lives for a session, so time and memory bounds need their own definition. The interrupt cannot stop a host call in progress (ADR 0088:42).
- A JS-component route needs ComponentizeJS (an npm tool) to turn each mod into a component on the user's machine (inferred from [C1]).

## Sources

All web pages read 2027-01-01; release dates are shown where the page gave one.

- A85, A88: docs/adr/0085 (2026-12-20), 0088 (2026-12-21)
- R1 raw.githubusercontent.com/DelSkayn/rquickjs/master/README.md; R2 Context7 `/delskayn/rquickjs`
- Q1 github.com/quickjs-ng/quickjs/releases; Q2 quickjs-ng.github.io/quickjs/; Q3 …/supported_platforms; Q4 …/es_features
- T1 data.test262.fyi/index.json (run date not shown)
- D1 crates.io/api/v1/crates/deno_core; D2 docs.rs/deno_core JsRuntime
- V1 api.github.com/repos/denoland/rusty_v8/releases/latest (v158.1.0, 2026-12-08); V2 docs.rs/v8 IsolateHandle; V3 github.com/denoland/rusty_v8
- B1 github.com/boa-dev/boa; B2 docs.rs/boa_engine RuntimeLimits; B3 docs.rs/boa_engine job; B4 crates.io boa_engine; B5 docs.rs/boa_runtime
- C1 github.com/bytecodealliance/ComponentizeJS
- W1 docs.wasmtime.dev/stability-tiers.html; W2 …/examples-interrupting-wasm.html; W3 docs.rs StoreLimitsBuilder; W4 …/examples-minimal.html (figures of 2024-12-12); W5 crates.io wasmtime (2026-12-22)
- O1 oxc.rs/docs/guide/usage/transformer; O2 Context7 `/websites/oxc_rs`; O3 github.com/oxc-project/bench-transformer (undated); O4 crates.io oxc_transformer
- S1 swc.rs/docs/usage/core; S2 crates.io swc_ecma_transforms_typescript (2026-12-30); S3 …_react (2026-12-20)
- N1 crates.io deno_ast 0.54.0 (2026-12-10); N2 github.com/denoland/deno Cargo.toml
- E1 esbuild.github.io/content-types; E2 github.com/evanw/esbuild; E3 registry.npmjs.org/@esbuild/win32-x64; E4 GitHub releases API
- H1 facebook/hermes `doc/typescript-stripping.md`; H2 github.com/facebook/hermes
- L1 awslabs/llrt `llrt_modules/README.md`; L2 crates.io llrt_modules; L3 `llrt_core/Cargo.toml`; L4 awslabs/llrt README

## Not found

- Executable growth on Windows for V8, Wasmtime, Oxc or SWC crates: not tried (needs a build).
- Transpile time on mod-sized files, engine start time and memory per mod: not tried.
- Licences of transitive dependencies under `cargo deny`: not tried.
- Why test262.fyi scores `qjs_ng` far below `qjs`: the data gives counts only.
- Which transpiler the reference uses: not looked at.

## Questions for the user

- Must a mod that runs in the reference run unchanged, including `$.wasm.compile`? That decides whether a Wasm runtime is needed beside the engine.
- Is a child-process transpiler (esbuild) acceptable, or must everything be in the one executable (ADR 0074)?
- How much may the executable grow?
