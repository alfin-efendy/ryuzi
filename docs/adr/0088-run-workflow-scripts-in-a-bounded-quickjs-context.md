# 0088. Run workflow scripts in a bounded QuickJS context

- Status: accepted
- Date: 2026-12-21
- Decided by: the orchestrator under the owner's delegation (the engine, [decision D15](../specs/2026-12-18-f12-background-and-delegated-work/spec.md#decision-log)); the bounds by ticket f12-background-and-delegated-work/30
- Kind: architecture, script execution
- Deviates from reference: yes: a run ends when its engine holds 256 MiB, a recursion past the 4 MiB stack bound throws sooner than in the reference, a script cannot catch the end of its stretch, and the messages of the closed calls are Ryuzi's own
- Spec: f12-background-and-delegated-work/R66
- Amends: none
- Amended by: none
- Superseded by: none

## Context

The Workflow tool runs a JavaScript script that orchestrates sub-agents. The reference (Claude Code 2.1.337) runs the script in its own process, in a fresh `node:vm` context of Bun. It wraps the body after the `meta` statement as `async () => {'use strict'; <body>}`, so the body may `await` and `return` at its top level (chunk-dy1shxyf.js `vBt`). Its arguments become the global `args`, copied through `JSON.parse`. Scripts must run unchanged in Ryuzi.

[Decision D15](../specs/2026-12-18-f12-background-and-delegated-work/spec.md#decision-log) chose QuickJS, which the shell already embeds for highlight.js ([ADR 0085](0085-run-highlight-js-in-quickjs.md)). It asked for a separate bounded context behind an application port. The highlighter's wrapper is specific to highlight.js and keeps one engine per thread. It runs no promise jobs, and no script can call into Rust.

## Decision

Ryuzi runs a workflow script's body in QuickJS through `rquickjs` 0.15.0 with its default features, the version and features of `apps/cli/Cargo.toml`. The engine is the quickjs-ng 0.18.0 source that `rquickjs-sys` 0.15.0 carries. The engine crate depends on `rquickjs` itself. `Cargo.lock` changes only by that line.

- The port is `crates/ryuzi-engine/src/application/workflow.rs`. `Runner` runs a `Script` (a body and its JSON arguments) with a `Host` and a `Stop` and returns an `Outcome`. It names no engine type.
- The output adapter is `crates/ryuzi-engine/src/adapters/output/workflow.rs` (`QuickJs`). No file of the application or the domain names `rquickjs`; the test `only_the_adapter_names_the_engine` keeps it so.
- The highlighter keeps its wrapper in `apps/cli/src/adapters/input/tui/highlight/runtime.rs`. The two share no code, runtime or context. The executable links one build of the crate.

Each run gets a runtime and a context of its own and drops them when it ends. The body is compiled twice: as the body of `async function _check() {'use strict'; …}` and as the body of `(async () => {'use strict'; …})`. The second runs. The reference checks a body the same two ways (chunk-d3v31s2z.js `Y1o` and `q1o`). A body that closes one of the functions early leaves code that only one of the two places accepts, so it is refused. Errors name `workflow.js`, and line N of the body is line N + 2 of the file, as in the reference.

A host function is a global the host names. Its arguments reach the host as JSON. Its answer comes back as a copy made from JSON, as a value or a promise. The host may answer during the call, or later from any thread. Nothing of the context reaches the host, and nothing of the host reaches the context.

A run uses its own thread with twice the stack bound, and the caller waits for it. QuickJS counts its stack bound from where the runtime starts. The extra stack is for the host functions that the deepest call reaches.

### Bounds

| Bound | Value | Source |
|---|---|---|
| A stretch without waiting for the host | 30 s | the reference: chunk-dy1shxyf.js `co=30000` |
| The engine's memory | 256 MiB | Ryuzi's own; the reference has none |
| The stack | 4 MiB, on a thread of 8 MiB | Ryuzi's own |
| The body | 524,288 bytes | the reference: chunk-xs8qwraz.js `qP=524288` |

The interrupt handler ends a run when a stretch has run 30 s, the allocator refused an allocation, or the caller set `Stop`. QuickJS calls the handler every 10,000 polls of its interpreter and its regular expression matcher. The runner also checks these conditions when the job queue is empty and immediately before handing each call to the host. A synchronous host call already in progress must return on its own.

A stretch starts when the runner starts running the script and after each delayed host answer. It ends when the job queue is empty and the body waits for the host. Awaiting a promise that has already settled stays in the stretch. The reference resets its clock only when Bun's event loop turns, which a microtask does not do.

The reference's loop guard throws an error the script can catch. A handler that then yields to the host can resume on the next turn. QuickJS makes the interrupt uncatchable, so that same run ends with `Exhausted(Time)` in Ryuzi.

A caught allocation failure still ends the run. A recursion past the stack bound throws a `RangeError` that the script may catch, as in the reference. The runner refuses a body over 524,288 bytes before it starts anything.

The reference limits each run to 1,000 calls to `agent()` (chunk-8srvyna2.js `$oa=1000`). For sizing we allowed two copies of each result at 64,000 UTF-16 code units. The measured peak below fits in 256 MiB. The limit covers allocations in QuickJS. The host owns its own data and work.

### How the context matches the reference's

| The reference | Ryuzi |
|---|---|
| A fresh `vm` context per run (chunk-t2cfn2f4.js `pFi`) | A runtime and a context per run |
| `codeGeneration: {strings: false}` (chunk-dy1shxyf.js) | `eval`, `Function` and the async, generator and async generator function constructors throw an `EvalError`, however the script reaches them |
| `codeGeneration: {wasm: false}` | QuickJS has no WebAssembly |
| `Math.random()`, `Date.now()`, `Date()` and `new Date()` without arguments throw (chunk-dy1shxyf.js `nr`) | The same calls throw an `Error` in Ryuzi's words; `Date.parse`, `Date.UTC` and a date of an explicit value work |
| `delete Error.captureStackTrace` (chunk-t2cfn2f4.js `i5n`) | The same |
| No `require`, `process`, `fetch` or `fs` in a fresh context | No module loader, so `import()` rejects, and none of QuickJS's `std` or `os` modules |
| A catchable loop guard and a `vm` timeout after 30 s without yielding (chunk-dy1shxyf.js `sr`) | The interrupt ends the run even inside a `try` block |
| Unhandled rejections are swallowed (chunk-dy1shxyf.js `Ei`) | QuickJS has no rejection tracker, so it ignores them too |
| Refused when the tool validates the script: `import()`, `with`, `await using`, more than 1,000 parameters, the `__wRg$` prefix, writes to `super` members, an ambiguous `/` | Ticket f12-background-and-delegated-work/41. Until then `with` is a strict-mode `SyntaxError` and `import()` rejects |
| Stand-ins for `Proxy` and `bind`, and sealed host values (chunk-t2cfn2f4.js `uUe`, `mFi`) | Not copied. They guard a context that shares Bun's heap with the host. Ryuzi's context shares no object with the host |

## Options not chosen

- **The highlighter's engine.** One engine per thread would carry state between the shell's blocks and a workflow. Its wrapper exposes only highlight.js calls. ADR 0085 keeps it in the terminal adapter.
- **Boa.** ADR 0085 measured it larger, slower and less accurate than QuickJS.
- **A Node.js or Bun process per run.** It needs a JavaScript runtime on the user's machine and a second program. [ADR 0074](0074-keep-one-executable-in-layers-with-dependencies-pointing-inward.md) keeps one executable.
- **The caller's thread.** The highlighter's 512 KiB allows 107 levels of a simple recursion here. A deeper bound would depend on the stack of whichever thread calls.
- **One runtime for many runs.** A fresh runtime per run costs about half a millisecond, and a run cannot leave anything behind in it.

## Consequences

- The engine crate compiles QuickJS's C sources. The workspace already needs a C compiler for them (ADR 0085).
- Nothing calls the runner yet. The release executable gains its code when the Workflow tool calls it (ticket f12-background-and-delegated-work/43). QuickJS is already in the executable for the highlighter.
- A host function that answers later gets an `Answer` that it may move to another thread. A caller stops a run with `Stop`. A promise whose answer never comes stays pending until `Stop`, as a script that waits forever does in the reference.
- The messages of the closed calls are Ryuzi's own (ADR 0025 as amended by [ADR 0079](0079-word-the-prose-sent-to-the-provider-for-each-provider.md)). The tests compare them by the facts they carry. Ticket f12-background-and-delegated-work/43 records the public refusals.

### Measured costs

These are dev test builds on the shared Windows host of 2026-12-21, with QuickJS optimised as in release (root `Cargo.toml`). The ignored test `costs` prints them.

| Measurement | Result |
|---|---|
| A run of an empty body, with its thread, runtime, context, closing script and both compiles | 1.41 ms the first time; 0.53 ms median of 21 |
| The engine's peak for an empty body | 205,448 bytes |
| 1,000 host calls answered during the call | 6.9 ms median of 11 |
| A body of 524,288 bytes | 3.2 ms median of 11; peak 1,252,432 bytes |
| Two sets of 1,000 distinct strings of 64,000 UTF-16 code units each, two bytes per unit | Engine peak 256,336,472 bytes |
| Recursion depth at a stack bound of 512 KiB, 1 MiB, 4 MiB and 16 MiB | 107, 216, 872 and 3,493 levels |
| The engine crate's unit test binary | 57,135,616 to 58,741,760 bytes (+1,606,144) |

The engine's `workflow` tests take 3.5 s in the unit lane.

## Evidence

- `crates/ryuzi-engine/src/adapters/output/workflow/tests.rs`: the bounds, the closed calls, a stop, the runner after each failure, and `costs`. Run `costs` with `-- --ignored --nocapture --test-threads=1 adapters::output::workflow::tests::costs` on the engine crate's unit tests.
- In the reference build 2.1.337:
  - chunk-dy1shxyf.js: `"var co=30000"`, `"codeGeneration:{strings:!1,wasm:!1}"` and the date and random guards of `nr`.
  - chunk-xs8qwraz.js: `"var qP=524288"`.
  - chunk-d3v31s2z.js: `"q1o=\`(async () => {'use strict';"` and `Y1o`.
  - chunk-t2cfn2f4.js: `"delete Error.captureStackTrace"`.
