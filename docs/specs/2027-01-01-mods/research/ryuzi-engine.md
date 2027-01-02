# ryuzi-engine: Where would a mod's runtime and its events land in Ryuzi's engine?

> Research note of 2027-01-01 for [the spec of mods](../spec.md), which answers the questions at its end.

Paths: `E/` = `crates/ryuzi-engine/src/`, `T/` = `apps/cli/src/adapters/input/tui/`.

## Answer

- Pattern to copy: port in the application, QuickJS only in an output adapter (ADR 0074; ADR 0088). Port `E/application/workflow.rs:329` (`Runner`, `Host`), adapter `E/adapters/output/workflow.rs:105`. A test keeps `rquickjs` out of `application/` and `domain/` (`workflow/tests.rs:895`).
- The port does not fit a mod as it stands. A run evaluates one body, drives its promise to settlement and drops runtime and context (`workflow.rs:145-175, 547`). Rust cannot keep JS hooks and call them later. A mod needs a long-lived thread with a request queue.
- Only hook seam: `PromptHooks::run(&mut self, &Input, &Interrupt, report) -> Result<Responses, Blocked>` (`E/application/hooks.rs:336-355`). It is synchronous and has SessionStart/Resume/Clear, UserPromptSubmit, PreToolUse (which arms PostToolUse) and Stop only (`:176-206`).
- One `Arc<Mutex<dyn PromptHooks>>` is held for a whole hook run (`E/application/driver.rs:570, 919-923`). A mod hook whose `$` call raises a hook on that path would deadlock.
- UI has no seam. The engine talks to a client only through a Turn's `Event` channel (`driver.rs:63-178`); panes, bands, status line and themes live in `apps/cli`.
- `modules` in `hooks/hooks.json` is ignored today (`E/adapters/output/plugins.rs:95` `hook_files`; f10/73).
- `apps/cli` depends on `rquickjs` (`Cargo.toml:13`) only for highlight.js (ADR 0085), a separate engine per shell thread (`T/highlight/runtime.rs:183`).

## Details for the spec

### QuickJS today (workflow adapter)

- Thread: one per run, stack 2×4 MiB (`:114-117`). `run` blocks the caller; `start` returns a `JoinHandle` and an `ended` callback.
- Async: own loop of `drain_jobs` plus an mpsc of answers, polled every 20 ms (`:552-619`). No tokio, no timers.
- Host call: a global taking JSON arguments; `Host::call(name, args, Answer)` runs on the script thread. Returns `Value`, `Promise` or `Deferred`; `Answer` may settle from any thread (`:473-542`). No object or function crosses.
- Limits: 30 s per stretch, 256 MiB, 4 MiB stack, 4 MiB per value, 64 MiB held (ADR 0088; `:693-717`).
- Cancel: `Stop` (atomic) through the interrupt handler.
- Context: no module loader (`:4-6`), so no `import`; `LOCKDOWN` closes `eval`, clock and random. I saw no TypeScript stripper in the manifests or adapter.
- Reusable: `Metered` allocator, `Clock`, `json_text`, `settle`. All are private to the module.

### Where each event would be raised

| Group | Function today | Note |
|---|---|---|
| session start | `SessionHooks::session_start_with` `driver.rs:694`; callers `apps/cli/.../print.rs:299`, `T/conversation.rs:2207`, `T/shell.rs:2135, 2181` | Shell runs it on the UI thread |
| session end | none found | Nearest: `launcher::shutdown` `driver/launcher.rs:1484` |
| turn | `driver.rs:1325`, `:1959` | `Environment` holds bare `fn` pointers (`print.rs:94`, `T/conversation/submit.rs:1357`) |
| prompt submit | `TurnHooks::submit` `driver.rs:786` (called `:1098`); `prompt_submit` `:718` | Returns context only; no rewrite |
| prompt compose | `E/adapters/output/instructions.rs:124` (`system_blocks`, `domain/context.rs:314`); `Chat::submit_message` `chat.rs:3119`; `request_context` `:2330` | Built in `Chat`, out of hooks' reach |
| tool offer/describe | `offered_for` `chat.rs:730, 2309` | Built-ins are the static `TOOLS` |
| tool call/check | `turn_loop.rs:573` `before`; `hooks::decide` `application/hooks.rs:78`; `check_hooked` `permission_check.rs:763` | Verdicts: Pass, Block, Ask, Allow(input) |
| tool run/result | `turn_loop.rs:920-965`; `Actions::run` `E/application/tools/run.rs:113` | `AfterTool` returns added messages, cannot replace the result |
| model | `driver.rs:1261` closure → `dispatch` `:2025` → `Outgoing::continue_with` `chat.rs:1855`; helpers `Outgoing::send` `:2160` | `&self`/`&mut Outgoing` only on the Turn worker |
| command | `T/composer/enter_run_menu.rs:300-380` → `Effect` → `T/shell.rs:1890, 1974`; print `print.rs:718` | Commands are handled in the client, twice |
| compaction | `chat.rs:1762` (mid-Turn, `driver.rs:1545`), `:3237` manual (`T/conversation.rs:1403`), `T/conversation/submit.rs:106`, `chat.rs:3378` apply | Three entry paths |
| stop | `TurnHooks::stop` `driver.rs:815` (in `tool_rounds` `:2204`) | |
| ui | `T/shell.rs:4211` draw, `:3635` frame, input `:2810`; `T/status_line.rs`, `T/theme.rs:52` | Synchronous draw loop |

Reference names include `session.*`, `turn.*`, `prompt.*`, `tool.*`, `command.*`, `ui.*`, `agent.*`, `config.*`, `model.complete`, `plugin.register` (d.ts 49630be7, ~5877-7040). Compaction is `session.compact`.

### In the way

- Hooks are notified and answer; no `next(e)` that wraps the operation. Each site above needs a wrap.
- Sub-agents run the same hooks on other threads (`driver.rs:776`).
- Outside a Turn, nothing pushes to the client (`for_sub_agents` sets `events: None`).
- Mod state in the journal needs a new `Record` variant (`domain/journal.rs:170`; port `session.rs:151`).
- Handlers keep only `command` hooks; interactive shell drops plugin Stop and shell-form hooks (`hooks.rs:389-395`).

### Tests and seams

Root spec AS1–AS5 (`product-parity/spec.md:648-655`); `apps/cli/tests/plugins.rs`; unit fakes of `PromptHooks` (`application/hooks.rs:631`); `testing` pause steps (`turn_loop.rs:535, 918`).

### Open tickets on the same places (f10, `ready-for-agent`)

04, 05, 06, 49, 51 (hook outputs, tool path); 07 (prompt); 08, 45, 54 (session); 10, 46 (compaction, permission); 11 (model switch); 12 (display); 16 (shell hooks); 28 (themes, components); 40 (reload); 50 (background); 73 (`modules` notice). 02 is `draft`.

## Not found

- SessionEnd, a model-request hook, any UI extension port: searched `application/hooks.rs`, `driver.rs`, hook adapter.
- Timing on the Turn path and QuickJS cost of a persistent context: not tried.
- Daemon/background-session and print `command()` internals: not read.

## Questions for the user

- May a mod's hook delay a Turn or a frame, and for how long before it is skipped?
- One runtime per mod, or one shared by all mods of a Session (isolation against memory)?
