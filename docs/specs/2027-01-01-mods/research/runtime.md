# runtime: how does the reference run a hooks module?

> Research note of 2027-01-01 for [the spec of mods](../spec.md), which answers the questions at its end. `T/docs-358` holds the files that Claude Code 2.1.358 unpacks for its `plugin-authoring` skill, and `T/strings-2.1.358.txt` the strings of its executable. They are the vendor's and are not in this repository. The type file has the SHA-256 `f4267a79ac92217a5bd95d326197233728de96e9080a58e3d17052713aa43ed5`.

Short names (2.1.337 code; 2.1.358 may differ): `M`=chunk-m08kkaxf.js (worker side), `H`=chunk-apeq4vjx.js (host), `V`=chunk-t2cfn2f4.js (hardening), `F`=chunk-dqfnsppf.js (files, transpile), `S`=chunk-5j9ffekg.js (scan, prelude). `D`=claude-code.d.ts of 2.1.358, `R`=reference-ec7a1dc1.md.

## Answer
- One Bun (JavaScriptCore) worker thread serves every plugin. `H` `bEa`: "hooks worker spawned (one for every plugin)".
- Inside it each plugin load gets its own `node:vm` context, with `codeGeneration:{strings:false}`, frozen intrinsics and hand-written web APIs. `M` `Vpl(t.pluginRoot)`, `uUe(o,mwt,"mods")`; `S` `lEc`.
- TS/TSX/JSX go through `Bun.Transpiler`; `.js/.mjs/.cjs` are passed through unchanged. `F` `oNt`: `if(t)return o`.
- Imports are the plugin's own files by relative path, plus `claude-code`. No packages, JSON or `import()`. `F` `x8t`: "…and \"claude-code\", nothing else"; `R:14`.
- Time is bounded per hook and a heartbeat kills a wedged worker. No memory limit was found (no `resourceLimits` in any chunk; `D:5444` "Locally nothing caps memory", said of WASM).
- A mod's code runs without a JIT since 2.1.339 (changelog C1128). 2.1.337 shows no such switch.

## Details for the spec

### Life of a module
1. `hooks/hooks.json` `modules`: one path relative to that file (`R:14`).
2. Host reads it and each relative import: realpath inside the plugin folder, regular file, allowed suffix (`F` `f7e`, `dhl`, `chl`).
3. Transpile by suffix; tsx/jsx get a prepended classic pragma `@jsx h`, `@jsxFrag Fragment` (`F` `L`, `oNt`). No type check.
4. Static scan: refuses `import()` (`S` `BCs`), lists hooks and `$` uses.
5. Worker spawned if none (`H` `bEa`); 10 s start allowance (`arn=1e4`).
6. New vm context: harden, delete and add globals (`M` `Vpl`, `Zpl`).
7. Link as `SourceTextModule`s; `claude-code` is a built-in module (`S` `em`: state-library.js, exports `atom`, `derive`, `read`, `update`…). The types say the import is "empty" (`D` header); 337 ships real helpers. `import.meta` has `url`, `dir`, `file` (`M` `TLi`).
8. The module must export `register(on, options)` (`M` `fu`); it is awaited. Registrations unseen by the scan are refused (`M`: "host check").
9. `plugin.register` admission, `engine.create`, then `session.start` or the first event. Relative order of 8 and admission: not verified.

Save → reload builds a fresh environment; old timers stop, module state is lost (`R:130-131`).

### Resolution
Suffixes: `.ts .tsx .jsx .js .mjs .cjs .mts .cts`, all ES modules (`D` header). Tried in order: exact; `.js`→`.ts`,`.tsx`; `.jsx`→`.tsx`; `.mjs`→`.mts`; `.cjs`→`.cts`; each suffix appended; `/index`+suffix (`F` `Uxo`). Language: types declare `lib: es2023` (`D` header). So TS syntax or JSX in `.js` fails.

### Globals
| Name | State |
| -- | -- |
| ECMAScript built-ins incl. `Intl`, `Date`, `Math`, `Promise` | present, prototypes frozen (`V` `uFi`) |
| `globalThis` | writable |
| `h`, `Fragment` | added (`S` `lEc`) |
| `AbortController`, `AbortSignal` (`abort`, `any`) | added; `D` also declares `timeout` |
| `TextEncoder`, `TextDecoder` (UTF-8 only) | added |
| `URL`, `URLSearchParams`, `atob`, `btoa` | added |
| `structuredClone` | added, own walk: plain data, Date, RegExp, Map, Set, buffers, Error |
| `crypto` (`subtle.digest`, `randomUUID`, `getRandomValues`), `performance.now` | added, frozen |
| `setTimeout`, `setInterval`, `clearTimeout`, `clearInterval` | added (`M` `Zpl`), numeric ids, delay ≤ 2147483647; **not declared in `D`** |
| `console.log/info/warn/error/debug` | added, goes to the debug log (`M` `Xic`); **not declared in `D`** |
| `WebAssembly` | only for a module calling `$.wasm.compile` (`R:325`) |
| `eval`, `Function(string)` | throw (code generation off) |
| `ShadowRealm`, `FinalizationRegistry`, `WeakRef`, `Atomics`, `SharedArrayBuffer`, `queueMicrotask`, `Loader`, `gc`, `$vm`, `print`, `readFile` | deleted (`V`) |
| `fetch`, `process`, `require`, `Buffer`, DOM, Node modules | absent (`D` header; use `$.http.fetch` etc.) |
| `Proxy`, `Function.prototype.bind` | replaced; bind/wrap depth capped ("bound or wrapped too much") |

### Boundary
Worker and host exchange `postMessage` frames. `e` and `$` are frozen to every depth (`D:7569-7571`); only plain data crosses, bytes as base64 (`D:7674`). Keys `__proto__`, `constructor`, `prototype` are not plain data (`D:8600`). `next(e)` returns a promise; `turn.step` and `process.spawn` hooks must be async generators (`R:28`).

### Limits
| Limit | Value | Evidence |
| -- | -- | -- |
| Source file / whole module | 1 MiB / 8 MiB | `F` `r5n`, `Sit` |
| WASM file | 64 MiB | `F` `COe` |
| Hook own time | 10 s; 40 s without JIT | `M` `r7e`; `D:7955` |
| `.catch` | 1 s; 15 s without JIT | `M` `qe`; `D:7965` |
| Linger after abort | 5 s | `D:7971` |
| `tool.call`, `tool.check`, `tool.run`… | 20 min | `D:7937` |
| `$` calls held, `tool.list`/`ui.render`; `plugin.register` | 30 s; 10 s | `D:7934` |
| Heartbeat | ping 1 s; wedged after 5 s unanswered with thread time; 60 s regardless | `H` `Cgi`, `mPo`, `_Po` |
| Matcher | depth 8, 256 values, strings 64 KiB | `M` `JCs`, `QCs`, `p8t` |

### Failures
- Throw or overrun: hook skipped (or `.catch` answers), chain continues (`R:136`). An overrun does not preempt running code.
- Endless synchronous loop: the worker stops answering for **all** mods, is terminated and respawned (`H`: "a hook spinning without yielding"). Processor time is read only on Linux/WSL; elsewhere beats count as time (`H` `MAo`, `NPo`).
- Attributed culprit: "it crashed the hooks worker", unloaded; others reload. Third unattributed crash (`uai=3`): mods off for the session (`H`).
- After respawn `session.start` runs again; its earlier `prompt.submit`, `command.run`, `agent.spawn` are not repeated (`R:304`).
- WASM loop: mod unloaded, a core stays busy until exit (`D:5452`).

### Author-visible (match) vs internal
Match: language and resolution rules, globals table, frozen values and built-ins, no eval, isolation between plugins, state lost on reload/respawn, budgets, culprit unloading. Internal: Bun, `node:vm`, one shared worker, frame protocol, heartbeat numbers, hardening of `Proxy`/`bind`.

## Not found
- Memory exhaustion behaviour: no limit or handler found in `M`, `H`; not tried.
- How 2.1.358 disables the JIT, and whether its globals match 337: only `D` and changelog available.
- Syntax beyond ES2023, top-level `await`, decorators: not tried.
- Value handling of functions, class instances, cycles at every boundary: read only in part (`V` `l()`).

## Questions for the user
- Must Ryuzi give `setTimeout`/`console`, which the 337 code provides but the 358 types omit?
- Must Ryuzi reproduce the reference's budgets exactly, including the 40 s/15 s no-JIT values?
