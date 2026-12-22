# 0088. Run workflow scripts in a bounded QuickJS context

- Status: accepted
- Date: 2026-12-21
- Decided by: the orchestrator under the owner's delegation (the engine, [decision D15](../specs/2026-12-18-f12-background-and-delegated-work/spec.md#decision-log); the checks before a run, decision D20); the bounds by ticket f12-background-and-delegated-work/30; the amendment of 2026-12-21 by ticket f12-background-and-delegated-work/41; the note of 2026-12-21 on the globals, the children and the host's copies by ticket f12-background-and-delegated-work/43, under the orchestrator's rulings on tickets 42 and 43; the note of 2026-12-22 on the chain of replay keys by ticket f12-background-and-delegated-work/47
- Kind: architecture, script execution
- Deviates from reference: yes: a run ends when its engine holds 256 MiB, a recursion past the 4 MiB stack bound throws sooner than in the reference, a script cannot catch the end of its stretch, and the messages of the closed calls are Ryuzi's own; since the amendment of 2026-12-21, `meta` forms only a parser reads are refused, the three refusals the reference takes from its parser alone are left to the engine, and module syntax fails at validation; since the note of ticket 43, child workflows run 16 at once and 1,000 outstanding, each in a run of its own bounds, and the host copies at most 4 MiB of JSON text for one value and 64 MiB in sum for a run's waiting calls; since the note of ticket 47, `Promise.prototype.constructor` is an accessor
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
| The body | 524,288 UTF-16 code units | chunk-xs8qwraz.js `qP=524288` and chunk-619fhr2y.js `UP`, as amended below |

The interrupt handler ends a run when a stretch has run 30 s, the allocator refused an allocation, or the caller set `Stop`. QuickJS calls the handler every 10,000 polls of its interpreter and its regular expression matcher. The runner also checks these conditions when the job queue is empty and immediately before handing each call to the host. A synchronous host call already in progress must return on its own.

A stretch starts when the runner starts running the script and after each delayed host answer. It ends when the job queue is empty and the body waits for the host. Awaiting a promise that has already settled stays in the stretch. The reference resets its clock only when Bun's event loop turns, which a microtask does not do.

The reference's loop guard throws an error the script can catch. A handler that then yields to the host can resume on the next turn. QuickJS makes the interrupt uncatchable, so that same run ends with `Exhausted(Time)` in Ryuzi.

A caught allocation failure still ends the run. A recursion past the stack bound throws a `RangeError` that the script may catch, as in the reference. The runner checks the length of the body before starting its thread.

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
| Checks at validation and compilation for `import()`, `with`, `await using`, more than 1,000 parameters, the `__wRg$` prefix, writes to `super` members and an ambiguous `/` | The amendment of 2026-12-21 below |
| Stand-ins for `Proxy` and `bind`, and sealed host values (chunk-t2cfn2f4.js `uUe`, `mFi`) | Not copied. They guard a context that shares Bun's heap with the host. Ryuzi's context shares no object with the host |

### Amendment of 2026-12-21 (ticket f12-background-and-delegated-work/41: checking a script before it runs)

[Decision D20](../specs/2026-12-18-f12-background-and-delegated-work/spec.md#decision-log) chose a local reader and the engine already in use over a vendored JavaScript parser. QuickJS checks syntax, but it gives no syntax tree from which to read `meta`. Its interrupt already ends a long loop, so nothing in a script is rewritten. Before a run, the application reads a script's `meta` and checks the script in the reference's two stages (chunk-8d7sd4x9.js `validateInput` and `call`). The code is in `crates/ryuzi-engine/src/application/workflow/validation.rs`, behind the same port ([ADR 0074](0074-keep-one-executable-in-layers-with-dependencies-pointing-inward.md)). It names no engine type.

- **The literal reader** (`validation/meta.rs`) follows the reference's own reader (chunk-619fhr2y.js `z`, `T`, `W`, `L`, `v` and `_`). It accepts the forms that reader accepts, splits off the body and keeps the fields of `M` and `X`. It never runs the `meta` statement. It names the rule and the place a script breaks, with the reasons of the reference's parser (`I`, `G` and `K`): a late or computed `meta`, a call, `${…}`, a method or accessor, a spread, a hole, a computed key, or one of the keys `__proto__`, `constructor` and `prototype`. Discovery reads only `meta`, so its body does not need to be valid.
- **The bounds.** Validation counts the inline script and the runner counts its body in UTF-16 code units. Both accept up to 524,288 units (`UP`). A script file may hold 524,288 bytes (chunk-b9n4x7ks.js `oen`).
- **The compile-only step.** `Runner::check` compiles a body in both functions used by a run, and runs none of it. Top-level `await` and `return` stay valid. Validation reports the line and column in the script, the engine's message, the line itself and a caret. The report begins with the reference's `Invalid workflow script: `; the rest is in Ryuzi's words ([ADR 0079](0079-word-the-prose-sent-to-the-provider-for-each-provider.md)).
- **The token scan** (`validation/scan.rs`) reads names, strings, templates, regular expressions and comments, including `<!--`. Validation refuses an inline script that directly reads `Date.now` or `Math.random`, or uses `new Date` without arguments (chunk-gwsjqgy4.js `ZUr`). Computed reads such as `Date['now']`, and a bare `Date()`, pass validation and meet the runtime guards in the table above. Compilation refuses `import()`, `await using`, and names beginning with `__wRg$` (chunk-dy1shxyf.js `Ti`). The engine's strict mode refuses `with` at validation, where the reference's module parse refuses it.
- **Two stages.** Each failure tells whether it came from validation or compilation. Ticket f12-background-and-delegated-work/43 compares both at the tool's boundary.

Matching tokens instead of a syntax tree has limits:

- The previous token decides whether `/` divides or starts a regular expression. A `}` counts as the end of a block. Where the engine reads otherwise, the scan misreads up to the end of that line. It may miss a match, or find one in text that the engine treats as a literal. The engine's reading still decides what runs.
- `meta` cannot use forms that only the reference's parser accepts: a key in other letters or digits, a number not in decimal, a value in parentheses.
- Module syntax, such as `import … from`, fails at validation. The reference refuses it at compilation.
- An `import(…)` followed by a block counts as a method named `import`.
- The scan follows QuickJS for HTML-style line comments. The reference's module parser reads the markers as operators (chunk-p47dhze5.js `readToken`), so it can report a syntax error where QuickJS accepts a comment.

Its parser lets the reference also refuse a function of more than 1,000 parameters (chunk-w22kd6jb.js `a5n`), a write to a `super` member (`Ti`, behind a flag), and a `/` that its parser and its engine read differently (chunk-5j9ffekg.js `ZAo` and `exo`, behind a flag). Ryuzi leaves each of these to QuickJS. QuickJS compiles and runs 1,001 parameters (its limit is 65,534), a write to a `super` member, and each `/` as it reads it. These reference cases were read from source and not measured.

### Note of 2026-12-21 (ticket f12-background-and-delegated-work/43: the globals, the children and the host's copies)

Ticket 42 built the workflow globals; this note records what it added to the port, under the orchestrator's ruling on ticket 42's child capacity, and the bound on the host's copies, under its ruling on ticket 43.

- **The globals.** `Host::prelude()` optionally supplies the application's script after compilation and before the workflow body runs. The application supplies the workflow globals (`application/workflow/globals.rs` and `globals.js`) through this prelude and private host bindings. A delayed answer starts a new stretch.
- **The children.** Each child has a separate bounded run. At most 16 children execute at once per parent. Further ready children wait in call order without spending a stretch while the parent waits. At most 1,000 child calls may be resolving, waiting or running. The next rejects with a catchable Error naming workflow() and the limit. On return, stop, time or memory exhaustion the parent drops waiting scripts and arguments, stops running children and joins their workers. Dropped calls never start. The host JSON reader has a nesting limit of 128. A child's script bound counts UTF-16 code units, as a run's does, and `Refusal::TooLarge` reports the length in them.
- **The host's copies.** A value crosses to the host as JSON text: a host call's arguments and a run's result. The reference runs its scripts in its own process and bounds none of these, so the bounds are Ryuzi's own. The text of one host call's arguments, and that of a run's result, is at most 4 MiB (`VALUE_BYTES`), measured before the host parses it. A call over it is refused with an `Error` the script can catch, naming the limit; a result over it ends the run as failed, with a message naming the limit. The calls of one top-level run and its children that wait for an answer hold at most 64 MiB of JSON text in sum (`HELD_BYTES`), counted by `Copies`, which the host offers through `Host::copies()`. A call that would pass the sum is refused the same way, and each call gives its bytes back once, as soon as the host sends or drops its answer or the run ends. Clearing a timer drops its answer.
- **The callbacks.** A host callback must return: one that never does holds the parent's join. For the Workflow tool (ticket 43), `Runner::start` gives the Session the script thread to join. The tool answers every callback at once. agent() and workflow() fail with an error the script can catch until tickets 44 to 46 build them. On Session exit the tool signals each run through its `Stop`, joins its thread, clears the list and discards its undelivered end.

### Note of 2026-12-22 (ticket f12-background-and-delegated-work/47: the chain of replay keys follows a script's awaits)

The reference keeps the chain of replay keys that an `agent()` call extends in an `AsyncLocalStorage` (chunk-dy1shxyf.js `eo`, `go` and `ho`). It follows every `await` and `then()` of a `parallel()` or `pipeline()` slot, whatever the slot waits on (recorded: workflow-journal-print.json, awaits), so a slot's calls extend the slot's own chain in whatever order its siblings end. QuickJS has no such storage: quickjs-ng 0.18.0 calls its promise hook as a promise is made and around the job that runs a thenable's `then()`, not around the job that goes on after an `await`.

The prelude (`globals.js`) therefore puts a job of its own right before each job that goes on with a script's code; that job enters the chain the code waited in. It subscribes the job to the promise in the moment the engine is about to subscribe the code:

- An `await` or a `then()` of a promise reads the promise's `constructor`. `Promise.prototype.constructor` is an accessor that subscribes the prelude's job and gives `Promise`.
- An `await` of anything else makes a promise of its own, and a `then()` one for its result. The runner tells the prelude of each promise the context makes, through the engine's promise hook and the function the prelude evaluates to (`Host::prelude`).
- The same hook enters the chain before a thenable's own `then()` runs: the chain that made the promise the thenable resolves. The engine tells no one which chain resolved it. The two differ only where a script resolves a promise of one slot from another with an object that has a `then()` of its own; calls made in that `then()` extend the first slot's chain here and the second's in the reference.

No script is rewritten ([decision D20](../specs/2026-12-18-f12-background-and-delegated-work/spec.md#decision-log)), the engine is not patched, an `await` takes as many jobs as the language gives it, and following a chain runs no code of the script. What a script sees of it is the accessor in place of a data property. The reference freezes `Promise` and its prototype. Here `constructor` cannot be changed either, and the other members can, as other built-ins can: a script that replaces `then` changes its own `then()` calls and neither its `await`s nor the chain. `queueMicrotask` and `FinalizationRegistry`, whose jobs would belong to no chain, are taken from the context, as the reference takes them (chunk-t2cfn2f4.js `uFi`).

A child workflow's calls extend the chain its `workflow()` was called in (recorded: workflow-journal-print.json, child). Its run has a context and a thread of its own, so the host keeps a chain's last key while children extend it, and their calls and the caller's take turns on it. Children that run at once in one chain, outside `parallel()` and `pipeline()`, take their turns in the order their threads reach the host, where the reference's take them on one thread: a resumed run may then run such calls again.

## Options not chosen

- **The highlighter's engine.** One engine per thread would carry state between the shell's blocks and a workflow. Its wrapper exposes only highlight.js calls. ADR 0085 keeps it in the terminal adapter.
- **Boa.** ADR 0085 measured it larger, slower and less accurate than QuickJS.
- **A Node.js or Bun process per run.** It needs a JavaScript runtime on the user's machine and a second program. [ADR 0074](0074-keep-one-executable-in-layers-with-dependencies-pointing-inward.md) keeps one executable.
- **The caller's thread.** The highlighter's 512 KiB allows 107 levels of a simple recursion here. A deeper bound would depend on the stack of whichever thread calls.
- **One runtime for many runs.** A fresh runtime per run costs about half a millisecond, and a run cannot leave anything behind in it.

## Consequences

- The engine crate compiles QuickJS's C sources. The workspace already needs a C compiler for them (ADR 0085).
- The Workflow tool calls the runner since ticket f12-background-and-delegated-work/43. QuickJS was already in the executable for the highlighter.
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
- For the amendment of 2026-12-21:
  - `crates/ryuzi-engine/src/application/workflow/validation/tests.rs`: the `meta` reader, the bounds, the places of syntax errors, the clock and random reads, the refused constructs and the two stages.
  - `crates/ryuzi-engine/src/adapters/output/workflow/check/tests.rs`: the compile-only step beside a run, and the engine running 1,000 and 1,001 parameters, a `super` member write and both readings of a `/`.
  - In the reference build: chunk-619fhr2y.js `UP` and its reader; chunk-b9n4x7ks.js `oen`, `"exceeds ${qP} bytes"`; chunk-gwsjqgy4.js `ZUr`; chunk-dy1shxyf.js `Ti` and `vBt`; chunk-w22kd6jb.js `"a5n=1000"`; chunk-5j9ffekg.js `ZAo` and `exo`.
- For the note of 2026-12-21 (ticket 43):
  - `crates/ryuzi-engine/src/application/workflow/globals/tests.rs`: the globals, the children's capacity, and the tests of the host's copies and of a child's bound in UTF-16 code units (`a_call_crosses_with_at_most_four_mib_of_json_text`, `a_childs_arguments_cross_with_at_most_four_mib_of_json_text`, `a_runs_result_crosses_with_at_most_four_mib_of_json_text`, `waiting_calls_hold_at_most_sixty_four_mib_of_json_text_in_sum`, `a_childs_script_bound_counts_utf16_code_units_and_says_so`).
  - `crates/ryuzi-engine/src/application/tools/workflow/tests.rs`: a run launched by the Workflow tool and the callbacks that answer at once.
