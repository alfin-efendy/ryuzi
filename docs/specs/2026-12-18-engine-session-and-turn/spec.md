---
title: "Engine Session and Turn: one engine opens a Session and drives a Turn for print mode and the shell"
spec_id: engine-session-and-turn
status: implemented
size: standard
created: 2026-12-18
approved: "2026-12-19 by alfin-efendy (delegated to the orchestrator: final review, the owner's identity ruling of 2026-12-19)"
approved_digest: "sha256:5ea4d8e43290525a25f69f42d8dcd887fccf79ca574fbd60c7c22ce4ab2a6553"
language: id
published: []
tickets: "docs/specs/2026-12-18-engine-session-and-turn/tickets/"
tracker: local
tracker_epic: ""
---

# Engine Session and Turn: one engine opens a Session and drives a Turn for print mode and the shell

## Summary

Print mode and the interactive shell each assemble a Session and drive a Turn with their own code in `apps/cli`, and the two copies have drifted apart. This spec finishes the refactor that [ADR 0063](../../adr/0063-open-a-session-and-drive-a-turn-in-one-engine.md) decided: the largest files are split, the engine assembles every Session, and the engine's Turn driver serves both clients. The steps land in order and change no behaviour, so the existing tests keep their names and assertions. Afterwards, each drift between the two paths is either removed, by giving a client the behaviour the comparator has, or kept for a stated reason. The work serves the next clients (desktop, web, server) and every later shell feature, which then has one place to change.

## Intent and success

On 2026-12-18 the owner asked for the spec and the tickets of the remaining steps: "ok lo buat saja spec maupun tiket nya" (go ahead and write the spec and the tickets). The owner had delegated every approval of this work to the orchestrator on 2026-12-17. Ryuzi stays a one-to-one rewrite of the comparator, so this refactor adds no behaviour of its own.

Who it serves:

- The next clients. A desktop, web or server client opens a Session and drives a Turn through the engine instead of copying the shell's code.
- Every later shell feature. A change common to both clients is written and reviewed once.

Success:

- **SC1** At each landing, every test that exists at local main `53dd4a4c` passes with its name and its assertions unchanged. In step 2 only `use` lines and module paths change. In steps 3 and 4 a test may also change its setup where it builds a piece those steps replace. Those pieces are an `Actions` made with `.interactive()`, an `Arc<Mutex<Actions>>` handed to `Conversation::with_actions`, and a reach into the Turn thread such as `Conversation::hold_steps`. The setup then builds the same piece through the engine's Session API or the client capabilities. The ticket names every test whose setup it changes. A drift fix (R14 to R20 and R23) may also change the expectation of a test that pinned the drift. Its ticket then names that test and the comparator evidence.
- **SC2** At each landing, the gate's five lanes pass (fmt, clippy, unit, integration, terminal; the commands are under Constraints).
- **SC3** After step 4, print mode and the shell reach Session assembly and the Turn driver through one engine API. A search of the production code of `apps/cli/src` finds no call to `run_with_hooks`, `Actions::new`, `Policy::new`, `Places::of_launch`, `enable_agents`, `mcp::Client::start` or `mcp::Startup::begin`. Production code here leaves out files named `tests.rs`, folders named `tests`, and `#[cfg(test)]` items.
- **SC4** At each landing, `make docs-check` passes.

## Goals, non-goals, anti-goals

- Goal: one Session assembly and one Turn driver in `crates/ryuzi-engine`, used by print mode and the shell.
- Goal: production files small enough that the assembly and the driver can move without a review of ten thousand lines at once.
- Non-goal: a server crate, a protocol crate or a wire protocol of Ryuzi's own (ADR 0063).
- Non-goal: new behaviour. The drift fixes only bring a client to the comparator's behaviour.
- Anti-goal: an asynchronous Session or Turn API. It would require rewriting working synchronous code and make the tests non-deterministic (ADR 0063).
- Anti-goal: terminal drawing or Provider I/O inside the domain or application layers.

## Requirements

Step 2: split the largest production files along named seams. Each seam becomes its own module file beside the file it leaves, unless an existing submodule already holds it. The seams, and where the test-only code of each file goes, are listed under Design, in the table "Split seams".

- **R1** `crates/ryuzi-engine/src/application/tools.rs` is split along its seams: the tool spec table and refusal texts, the Effects ports, Judgement and Reads, shell control, the permission check and proposals, the per-tool run, and the `run_with_hooks` loop. The existing `tools/` submodules stay. The test-only `run_turn` goes with the `run_with_hooks` loop.
- **R2** `apps/cli/src/adapters/input/tui/conversation.rs` is split along its seams: usage and plan credits, Running and Call rows, key handling, login, effort and Model, submit and interruption, poll, panels and status, and permission and diff rows. The test-only `mod sign_in` moves to a test module file of its own beside the new files, with its test names unchanged.
- **R3** `crates/ryuzi-engine/src/domain/permission.rs` is split along its seams: types, Places, the Policy decision, shell lexing, hook paths and globs. The existing submodules `certain`, `operands`, `outside` and `wrappers` stay. The operand checks still in `permission.rs` join the existing `operands` module.
- **R4** `crates/ryuzi-engine/src/adapters/output/anthropic.rs` is split along its seams: client and exchange, plan headers, thinking memory, request and wire messages, subscription signing and body rewrite, and stream parsing.
- **R5** `apps/cli/src/adapters/input/tui/composer.rs` is split along its seams: types, setup, keys and history, list and mention completion, enter, run and menu, hints and paste, and editor helpers.
- **R6** `crates/ryuzi-engine/src/adapters/output/journal.rs` is split along its seams: paths, listing and the Projects store as one seam, the Writer, the Journal implementation and rewind, the owner lock, decoding, encoding, and record building with checksums and blocks.
- **R7** `apps/cli/src/adapters/input/tui.rs` is split along its seams: run and boot, Session building, dialogs and questions, and the Shell implementation.
- **R8** `apps/cli/src/adapters/input/tui/terminal.rs` is split along its seams: console reading, the console input mode, and the thread that reads the console. The Windows and the other platforms' versions of the mode and of the reader stay behind their `#[cfg]` attributes in those files. The Windows mode's test module (about 2,060 lines) moves to a test module file of its own beside the mode, with its test names unchanged.

Step 3: bring Session assembly into the engine.

- **R9** One engine function assembles a Session from settings, permission policy, tools, tool servers, hooks, Provider access and an opened journal. Print mode and the shell both call it. Neither client builds these pieces itself any more. Each client still opens the journal, runs its own dialogs and reports its own errors, as under Design, "Session assembly" says. Tool servers start either before the function returns (print mode) or in the background (the shell), as the client asks.
  - Given a launch of print mode with `-p hello`, when the Session opens, then the engine's assembly function built its Actions, Policy, tool servers, hooks, Chat and journal recorder, and the print integration tests pass unchanged.
  - Given a launch of the shell, when the Session opens, then the same function built its Actions, Policy, tool servers and hooks and selected its Model or Combo on a Chat that an engine step built before the shell's launch dialogs, and the shell's tests pass unchanged. The shell binds the journal recorder after the Transfer dialog, as today (D52).
- **R10** A client declares separately whether it can answer a permission question, put a question to the user, ask for plan approval and take a sign-in step. This declaration replaces `Actions::interactive()`. The engine asks a client only for answers it declared. For any other request it takes the recorded non-interactive outcome. Print mode declares none of the four, and the shell declares all four. Every current use of the interactive flag maps as the table "What the interactive flag becomes" under Design says.

Step 4: move the Turn driver into the engine.

- **R11** The shell's Turn thread moves into the engine. Each Session has one owner thread. The engine starts every Turn of that Session on it. A Turn the client interrupts finishes on a thread of its own, so the next Turn starts at once, as the shell's does today (D53). Within a Turn the driver runs the shell's UserPromptSubmit hooks and records either client's prompt. Print mode runs its UserPromptSubmit hooks through a Session call before the Turn (D54). The driver then sends the request, runs the tool rounds, asks permission, runs the tool hooks and the Stop hooks, and ends the Turn. Calls block. The events go to the client on one channel. Each question carries its own reply channel for the client's answer, as the shell's questions do today. The steps before and after a Turn are placed as under Design, "Turn driver" says.
- **R12** Print mode drives its Turns through the same Turn driver. The Stop-hook loop, the routing of sub-agent and WebFetch requests, the budget, the turn limit and the fallback Model each exist once, in the engine.
- **R13** Interrupting a Turn keeps working in both clients. The shell's stop (`stop_turn`) reaches the engine's interrupt handle, which closes the tool results, signals the request and cancels tool work, as `stop_turn` does today. Print mode's console interrupt stays print mode's one run-wide `Interrupt`, which print mode passes into each Turn it submits; the driver signals the request and cancels tool work through it and does not close the tool results, so a Ctrl+C during a tool still ends as `Execution error` with the interrupted records (D57). It returns what `stop_turn` returns today, as under Design, "Turn driver" says. `apps/cli/tests/print_interrupt.rs` and `apps/cli/tests/terminal_turn_keys.rs` pass unchanged.

Step 5: remove each drift that the scouting of local main and the Turn driver work found, one change per drift. Each fix gives a client the behaviour the comparator has in that mode. The ticket records the comparator evidence before the change (see Constraints).

- **R14** The shell starts the tool servers that installed plugins declare, as print mode does.
- **R15** Print mode offers the agents that installed plugins declare, as the shell does.
- **R16** The shell counts the tokens of saved tool-server results, as print mode does.
- **R17** Print mode records the Session's permission mode in the `permissionMode` field of each prompt record, as the shell already does. The comparator's print mode writes that field on its prompt records (`tests/fixtures/sessions/print-torn-record-variants.json`, `recordKeys.nextUser`). Today print mode passes no mode, so its prompt records lack the field.
  - Given print mode with `-p hello` and no mode option, when the prompt is recorded, then its record carries the `permissionMode` key at the place the fixture's key order gives it. Its value is the Session's mode name, `default` here, as the shell writes it (D17).
- **R18** The shell handles the launch options of R18 as the comparator's shell does, as ticket 47's fixtures under `tests/fixtures/context/` record. The interactive invocation carries these options from parsing, as `PrintOptions` does today. Print mode is unchanged.
  - The shell honours `--system-prompt`, `--system-prompt-file`, `--append-system-prompt` and `--append-system-prompt-file` as `tests/fixtures/context/system-prompt-options-shell.json` records. The system field has print mode's blocks, joins and `cache_control` placement. A missing system prompt file ends the launch before the composer. In every case, the shell's identity block uses the Provider's identity text, the same text print mode sends without an append option. An append option does not switch the shell's identity block ([ADR 0081](../../adr/0081-switch-the-identity-block-on-an-append-option-in-print-mode-only.md)).
  - The shell honours `--fallback-model` as `tests/fixtures/context/fallback-model-shell.json` records.
  - The shell ignores `--betas`, as `tests/fixtures/context/betas-shell.json` records: it sends no beta header for it, shows no warning and refuses nothing. This holds also with a Model that is not Anthropic's, which the comparator cannot record, because the option has no effect in the shell.
  - For `--add-dir` the shell already puts the folders into its permission Places and names them in the environment message. It lacks only the instruction files of those folders, which print mode reads when `RYUZI_ADDITIONAL_DIRECTORIES_AGENTS_MD` is set. The shell reads them the same way.
- **R19** The Turn driver produces the PostToolUse hook progress for both clients. The shell draws nothing new from it. Withdrawn (2026-12-18: the shell has no observable behaviour to change. The hook progress is one of the Turn driver's events in step 4 (R11, R12), which print mode turns into its records as today. Drawing it in the shell belongs to F10.)
- **R20** In the shell, a tool server that needs a sign-in offers two sign-in tools, `mcp__<server>__authenticate` and `mcp__<server>__complete_authentication`, as deferred tools. Today the shell takes its snapshot of these servers once, before they start, so the Model is never told. The shell never sends print mode's text about such servers. Print mode is unchanged. The behaviour follows `tests/fixtures/protocols/mcp-http-auth-discovery-120x40.json` (Q1, answered by ticket 31):
  - The Model learns of the two tools the way it learns of any deferred tool. When the startup completed before a request, the tools are in the deferred-tool list of that request's context message. Otherwise the request says that the server is still connecting, and the first request after the startup completes adds a system message that announces the two tools.
  - The first prompt does not wait for the tool servers, as today.
  - The system blocks and the tools array stay the same in every main request of a Session.
  - `authenticate` starts the server's sign-in and answers with the address to open. `complete_authentication` takes the callback address and finishes the sign-in, after which the server's own tools become available.
  - The tool names and input schemas are protocol and are kept ([ADR 0037](../../adr/0037-keep-protocol-keys-and-substitute-product-values.md)). Their descriptions, the texts they return and the announcing texts are prose sent to the Model and are Ryuzi's own wording ([ADR 0079](../../adr/0079-word-the-prose-sent-to-the-provider-for-each-provider.md)). The fixture records their meaning and order, not text to copy.

- **R23** A failed sub-agent request other than an interrupt ends as the comparator's does in each client (D55). Record the comparator, the shell and print mode before changing behaviour. Make both clients follow the recorded outcomes, then remove the Session input that preserves their different outcomes in step 4.

Across all steps:

- **R21** The documents that cite a moved or split file are updated in the same change, so `make docs-check` passes. This covers ADRs, `CONTRIBUTING.md` ("Where things live"), the root spec, the family specs, ticket sets, research notes and ledgers. A test function that moves keeps its name, and its ledger rows move with it in the same change. Only the path text changes in those documents. An approved spec or ticket set whose path text changes is approved again with `spec.mjs approve` in the same change. Ledgers and research notes carry no approval and need none. `GLOSSARY.md` gains an entry for "Client" and "Client capabilities" in the change that lands R10.
- **R22** Main changes only through a landing. A landing fast-forwards main to a candidate commit of the run's integration branch that the gate passed. The steps land in the order of Rollout. A landing may carry several finished tickets and several file splits. It never carries a state in which a test the spec keeps unchanged is red. Steps 3 and 4 may land in more than one landing, because each of their tickets keeps every test green (expand, migrate, contract). A file split or a drift fix that cannot land green is not split across main.

## Current state

The crate split with the folder move landed in `2b4e1a28`: the terminal program is in `apps/cli` and the engine library is in `crates/ryuzi-engine`. The tool loop `run_with_hooks`, `Chat`, `Actions`, `Policy` and `Places`, hooks, the journal recorder, retries and `Interrupt` are already in the engine. Sources: [research/print.md](research/print.md), [research/shell.md](research/shell.md), [research/files.md](research/files.md) and [research/rules.md](research/rules.md).

Session assembly exists twice:

- Print mode assembles inline in `apps/cli/src/main.rs`, in the print arm of the invocation, about 330 lines. It builds the Actions (`print_actions`), loads saved credentials (`headless_chat`), starts tool servers, reads hooks with `Commands::for_print`, and hands the pieces to `print::run` in `apps/cli/src/adapters/input/print.rs`.
- The shell assembles in `apps/cli/src/adapters/input/tui.rs` (its `session` function) and in `apps/cli/src/main.rs`. It builds the same engine pieces a second time and reads hooks with `Commands::for_shell`.

The Turn exists twice:

- Print mode's loop is `Configured::send` in `apps/cli/src/adapters/input/print.rs`. It wraps `run_with_hooks` in a Stop-hook loop and routes conversation, sub-agent and WebFetch requests. It also enforces budget and turn limit and applies the fallback Model. Permission questions get `Answer::Unanswerable`.
- The shell's `start` in `apps/cli/src/adapters/input/tui/conversation/submit.rs` spawns one thread per Turn. That thread locks the shared Actions for the whole Turn and calls `run_turn` in `apps/cli/src/adapters/input/tui/tool_hooks.rs`, a copy of print mode's loop. Its `ask` callback sends an event to the UI thread and blocks on the answer.

The flag `Actions::interactive()` is set only by the shell. In the engine it decides:

- which tools are offered;
- whether a permission verdict becomes a question;
- how a background start is worded;
- whether background ends are taken up within the Turn;
- whether a Turn pulls queued prompts;
- which inventory a sub-agent gets.

The two clients also start tool servers differently. Print mode calls the blocking `mcp::Client::start` in `apps/cli/src/main.rs` before its prompt, and writes the withheld-server notices to its error output. The shell asks its project-server trust question first. It then calls `mcp::Startup::begin` after the screen is open and polls the result in `Conversation::poll`. On the UI thread it hands the started client to the shared Actions (`set_mcp`, `restore_tools`) and draws the notices as transcript rows.

The behaviour differences found at local main `53dd4a4c` and during the Turn driver work:

| Drift | Print mode | Shell | Handled by |
|---|---|---|---|
| Plugin tool servers | starts them | never starts them | R14 |
| Plugin agents | user and project agent files only | adds plugin agents | R15 |
| Token count of saved tool-server results | counted | dropped | R16 |
| Permission mode recorded with the prompt | none | the mode | R17 |
| Launch options for system prompt, betas, fallback, and the instruction files of `--add-dir` folders | honoured | defaults; `--add-dir` folders reach the permission Places and the environment message only | R18: the shell honours the system prompt options (identity block per ADR 0081), the fallback and the instruction files, and ignores `--betas` as the comparator's shell does (`--max-budget-usd` and `--max-turns` stay print-only, D19) |
| PostToolUse hook progress | built | not built | R19, withdrawn: carried as an event in step 4 |
| Tool servers that need a sign-in | told to the Model after the servers start | snapshot taken before the servers start, never told | R20: the shell offers the two sign-in tools as deferred tools, as the comparator's shell does |
| Failed sub-agent request other than an interrupt (found during step 4) | fails the Agent call, and the Turn goes on | fails the Turn | R23, kept as a Session input until measured and fixed (D55) |
| Reopening a Session on another Provider | refused | Transfer dialog | Out of scope |
| Discarding saved outputs on exit (`Local::new(.., true)` against `false`) | can discard | cannot | Out of scope |
| Tool-server start | blocking, before the prompt | in the background, after the trust question | kept: an assembly input (D34) |

The table is not exhaustive for the assembly. The two assemblies also differ in ways that follow the entrypoint and stay as they are:

- the context label given to the instruction context: `print` against `interactive`;
- the hook reading: `Commands::for_print` returns withheld-hook counts, and `Commands::for_shell` returns none;
- the entrypoint handed to the tool servers;
- where notices go.

Step 3 keeps each as an assembly input or a value derived from the entrypoint (D9, D43). Step 4 adds the Session input for failed sub-agent requests (D55).

ADR 0063 names two drifts that the code no longer has. The shell's `run_turn` passes PreToolUse hooks to `run_with_hooks` and runs Stop hooks. The shell also sends a sub-agent's isolated request. This spec relies on the drifts measured above, not on the ADR's list.

## Constraints

- No behaviour change in steps 2, 3 and 4. Step 5 changes behaviour only as R14 to R20 and R23 say.
- A drift fix (R14 to R20 and R23) starts from the comparator's behaviour in that mode. R17 cites a fixture that already records it. Every other drift fix records it first, in its own ticket, before any code changes:
  1. The reference build 2.1.337 runs outside the repository, as the root spec places it.
  2. The shell is driven with `tools/conpty-capture`, which runs the comparator and a Ryuzi binary with the same scenario file. Print mode is run directly.
  3. The Provider is `tools/mock-provider` on a loopback address with a dummy key, so no account and no live Provider are used.
  4. The record is a project-owned fixture under `tests/fixtures/`, in the root spec's proof forms, with raw captures kept outside the repository and redacted as [ADR 0011](../../adr/0011-tools-clearances-records-and-raw-captures.md) says.
- The root spec's rule that the reference binary is never run applies to its extraction method for surface lists. It does not forbid this measurement, which the root spec's M0 characterization did the same way.
- When the evidence shows the comparator behaves as the Ryuzi client already does, the requirement is withdrawn with that reason and nothing changes, except for R23. R23 compares both clients. A client that already matches keeps its behaviour, and the temporary Session input still goes away after both clients follow the recording. When no evidence can be recorded, the ticket stops before any code change, reports what blocked the measurement, and the requirement stays open.
- No wire protocol of Ryuzi's own. A later desktop, web or server client uses the comparator's `stream-json` control messages (ADR 0063, [ADR 0001](../../adr/0001-parity-contract.md)).
- No asynchronous runtime in the Session or Turn API. No public function of the Session or the Turn driver is `async`. The HTTP adapter's internal current-thread runtime in `crates/ryuzi-engine/src/adapters/output/http.rs` stays where it is.
- Two crates only: `apps/cli` and `crates/ryuzi-engine`. No new crate.
- Terminal drawing and Provider I/O stay in adapters. `crates/ryuzi-engine/src/domain/` and `crates/ryuzi-engine/src/application/` hold no screen, HTTP or credential code. `apps/cli/src/main.rs` makes no domain decision.
- A Provider's wire identity stays in that Provider's identity module ([ADR 0071](../../adr/0071-keep-each-providers-wire-identity-in-one-module.md)). The split of `crates/ryuzi-engine/src/adapters/output/anthropic.rs` runs that adapter's offline loopback tests and `cargo test` on it before and after, as `AGENTS.md` requires for subscription adapter work.
- The Turn destination is pinned at submit, and the history dispatch rule of the root spec holds for every request the driver sends.
- Stop hooks of the launching Turn run after its queued sub-agents ([ADR 0072](../../adr/0072-run-a-background-sub-agent-after-its-launching-turn.md)).
- Test function names do not change. A test that moves to another file keeps its name, and its ledger proof `<file>::<function>` moves in the same change.
- Documents are updated in the same change as the code they cite, and `make docs-check` passes (R21).
- How each command runs on Windows:
  - `cargo fmt` builds nothing and runs in any shell.
  - `cargo clippy` runs in a Visual Studio developer shell with `CMAKE_TOOLCHAIN_FILE` set to `tools/cmake/no-asm-toolchain.cmake`, as the Makefile's `CARGO` variable sets it up. `make lint` is not used, because it lacks `-D warnings`.
  - Every test command runs through `./tools/test/test.ps1`, which enters the developer shell itself. On Linux the same commands run through `./tools/test/test.sh`, and clippy runs directly.
  - `make docs-check` enters the developer shell itself.
- Test command of a ticket run, under 7 minutes on a warm build:
  1. `cargo fmt --all --check`
  2. `cargo clippy --locked --all-targets -- -D warnings`
  3. `./tools/test/test.ps1 --workspace --lib --bins`
  4. `./tools/test/test.ps1 --test print --test print_interrupt --test sessions --test context --test cli_auth --test cli_doctor --test cli_mcp --test cli_version --test mcp_http --test openai --test plugins --test provider_accounts`
  5. `./tools/test/test.ps1 --test terminal_help --test terminal_hooks --test terminal_plugins --test terminal_plugin_panel --test terminal_walkthrough -- --include-ignored --test-threads=1`
- The gate before main, five lanes, each of which must pass:
  1. fmt: `cargo fmt --all --check`
  2. clippy: `cargo clippy --locked --all-targets -- -D warnings`
  3. unit: `./tools/test/test.ps1 --workspace --lib --bins`
  4. integration: `./tools/test/test.ps1 --test cli_auth --test cli_doctor --test cli_mcp --test cli_root --test cli_version --test context --test mcp_http --test openai --test plugins --test print --test print_interrupt --test provider_accounts --test sessions --test stream_json --test tool_loop`. The folders `common`, `print` and `tool_loop` in `apps/cli/tests/` are modules of these targets, not targets.
  5. terminal: `./tools/test/test.ps1` with `--test <name>` for each of the 26 `terminal_*.rs` files in `apps/cli/tests/`, followed by `-- --include-ignored --test-threads=1`
- The gate's five lanes are unchanged in content. The gate may run the integration lane and shards of the terminal lane side by side.
- A ticket inside a landing passes the ticket command. The run keeps building on its integration branch while the gate checks a candidate commit of that branch in its own lane. The candidates that wait for the gate form the gate queue.
- A landing fast-forwards main to a candidate the gate passed. A landing may carry several finished tickets and several file splits. It never carries a state in which a test the spec keeps unchanged is red.
- Each file split and each drift fix lands whole, in one landing. Steps 3 and 4 may land in more than one landing, because each of their tickets keeps every test green (expand, migrate, contract). The order of Rollout still holds.
- On the machine measured at `53dd4a4c` the gate took about 2 hours, of which the terminal lane took about 107 minutes and the integration lane about 16.
- `make docs-check` runs before every landing, in addition to the gate.

## Approaches considered

1. **Split first, then move assembly, then move the driver, then remove drift (chosen).** Each step is small enough to review, and each structural step can be checked against unchanged tests. Drift is removed only once one code path exists, so each fix is one change with its own test. This is the order ADR 0063 set, with the drift fixes added at the end.
2. Remove the drift while unifying. Rejected: a step that moves code and changes behaviour at once cannot be checked against unchanged tests, and a failing test would not say which of the two broke it.
3. Move the driver before the assembly. Rejected: the driver needs the assembled Actions, Policy and Chat as its inputs. Moving it first would leave it taking pieces from two different assemblies, which is the duplication this spec removes.

## Design

No user interface change. No data change: the journal format stays as it is, except where R17 records the comparator's value.

### Split seams

Each seam becomes a module file beside the file it leaves. A seam that an existing submodule already holds joins that submodule. The module names are left to the builder. Inline tests move with the code they test. The line ranges in [research/files.md](research/files.md) are approximate and overlap in places; where two ranges overlap, the table below names one seam.

"Production lines" counts the lines before the file's `mod tests`, less the test-only code named in the last column.

| Requirement | File | Production lines | Seams | Test-only code and where it goes |
|---|---|---|---|---|
| R1 | `crates/ryuzi-engine/src/application/tools.rs` | about 5,650 | tool spec table and refusal texts; Effects ports; Judgement and Reads; shell control; permission check and proposals; per-tool run; `run_with_hooks` loop | `run_turn` goes with the `run_with_hooks` loop; the existing `tools/` submodules stay |
| R2 | `apps/cli/src/adapters/input/tui/conversation.rs` | about 8,580 | usage and plan credits; Running and Call rows; key handling; login, effort and Model; submit and interruption; poll; panels and status; permission and diff rows | `mod sign_in` (about 880 lines) becomes a test module file of its own; the test-only `impl Conversation` with `hold_steps` (about 65 lines) goes with submit and interruption |
| R3 | `crates/ryuzi-engine/src/domain/permission.rs` | 3,529 | types; Places; Policy decision; shell lexing; hook paths; globs; the remaining operand checks join the existing `operands` module | the existing `certain`, `operands`, `outside` and `wrappers` modules stay |
| R4 | `crates/ryuzi-engine/src/adapters/output/anthropic.rs` | 2,557 | client and exchange; plan headers; thinking memory; request and wire messages; subscription signing and body rewrite; stream parsing | none |
| R5 | `apps/cli/src/adapters/input/tui/composer.rs` | 1,841 | types; setup; keys and history; list and mention completion; enter, run and menu; hints and paste; editor helpers | none |
| R6 | `crates/ryuzi-engine/src/adapters/output/journal.rs` | 2,302 | paths, listing and the Projects store; Writer; Journal implementation and rewind; owner lock; decode; encode; record building, checksum and blocks | none |
| R7 | `apps/cli/src/adapters/input/tui.rs` | 3,222 | run and boot; Session building; dialogs and questions; Shell implementation | none; its tests are already in `tui/tests.rs` |
| R8 | `apps/cli/src/adapters/input/tui/terminal.rs` | about 1,065 | console reading; console input mode; the reader thread; each with its Windows and other-platform versions | the Windows mode's `mod tests` (about 2,060 lines) becomes a test module file beside the mode; the test helpers (about 55 lines) go with console reading |

### Modules and interfaces

The engine gains one Session API in `crates/ryuzi-engine/src/application/`. Names are left to the builder; the shapes below are what neighbouring tickets consume and produce.

- **Client capabilities.** A value with four yes-or-no fields: permission question, user question, plan approval, sign-in step. The client passes it to the assembly function.
- **Session assembly.** A function that takes the launch inputs and the client capabilities and returns an opened Session or an error. The launch inputs are:
  - the Session's entrypoint (shell or print), as the journal's `Entrypoint` names it today. The context label (`print` or `interactive`), the hook reading (`Commands::for_print` or `Commands::for_shell`) and the entrypoint handed to the tool servers follow from it;
  - the working folder and added folders, settings sources and trust;
  - the permission mode and the rules given on the command line;
  - the tool servers given on the command line, and the project servers the client has already approved;
  - how tool servers start: blocking, before the function returns, or in the background;
  - Provider access: the credential store and the chosen Model or Combo;
  - the journal the client has already opened, or none;
  - the system prompt options;
  - the inputs that differ between the two clients today: plugin tool servers, plugin agents, saved-output discard, MCP result counting and the prompt's mode record. They keep step 3 free of behaviour change. Step 5 removes them where R14 to R17 say.
  - from step 4, how a failed sub-agent request ends: as the sub-agent's failure in print mode, or as the Turn's error in the shell (D55). R23 removes this input after the comparator's behaviour is recorded in both modes.

  The client keeps what comes before the assembly. Print mode opens the journal in `print::Launch::new` for `-c` and `--resume`, and the shell opens it through `session::try_open_in` with `Opener::Shell`. A reopen on another Provider is settled there: print mode refuses it and the shell asks through the Transfer dialog. The shell also asks its trust and project-server questions before the assembly. The checks that print mode runs before it builds anything (the system prompt files, `--mcp-config`) stay first in print mode. An error of the assembly itself comes back as a message and an exit code, which the client reports as it does today.

  The assembly returns the notices it produced (withheld hooks, withheld or failed tool servers). The client shows them where it shows them today: print mode on its error output, the shell as transcript rows. With a background start, the Session gives the client a startup to poll. When it completes, the client calls one Session step. That step sets the tool servers on the Actions and restores the tools of reopened records. It also announces the sign-in tools of the servers that need a sign-in (R20).
- **What the client and the owner thread share.** The opened Session keeps the sharing the shell has today, so step 4 changes no locking behaviour:
  - The Actions stay behind one lock, shared between the client's thread and the owner thread. The owner thread holds it for a whole Turn, as the shell's Turn thread does. Through the Session the client reaches the same locked Actions for every call the shell makes outside a Turn, among them `set_mcp`, `restore_tools`, `set_shell_mode`, `set_task_tools`, `judgement`, `places`, `servers`, `plan_for_replay` and `notification_batch`. Where the shell uses `try_lock` today, it still does.
  - `Chat` stays on the client's thread, owned by the Session handle. The Model picker, effort, catalogs, `login_all` and `/connect` use it there. Submitting a prompt pins the destination there and hands the owner thread the `Outgoing` of that Turn.
  - The client and driver share the journal as a `Recorder` behind its own lock. Whichever thread records takes the lock for that one record, as today. During a Turn that is the owner thread.
- **Turn driver.** Opening a Session starts its owner thread and gives the client a handle. Through the handle the client submits a prompt, reads events from one channel, answers each question on the reply channel it carries, and interrupts the running Turn.
  - Before a Turn, on the client's thread: submitting pins the destination with `Chat`. A denial comes back at once, so the shell can open its Transfer dialog. The SessionStart hooks run where each client runs them today, through a Session call. Print mode runs UserPromptSubmit through another Session call, before automatic compaction and the dispatch check (D54). Its hook records and block result stay as today. The Session can charge a request made by the client itself, such as that compaction. Print mode then submits a Turn with a flag saying its prompt hooks already ran.
  - Within a Turn, on the owner thread: the UserPromptSubmit hooks for a prompt whose hooks have yet to run, the prompt record, the requests, the tool rounds, the tool hooks, the Stop hooks and the end. The driver skips UserPromptSubmit when the Turn's flag says the hooks already ran. A prompt that a shell hook blocks or that cannot be recorded ends the Turn with an event, as the shell's `PromptFailure` does today.
  - After a Turn: the client decides when the end of a background command becomes a notification Turn, print mode after each Turn (`notification_turns`) and the shell when idle (`notify`). It submits that Turn through the handle. The driver runs it with tool hooks and without UserPromptSubmit or Stop hooks, as the shell does today.
- **Events.** The events are the union of the shell's `Event` and what print mode needs. From the shell:
  - text and stream deltas, which also carry retries;
  - sub-agent replies;
  - permission questions, user questions and plan approvals, each with its reply channel;
  - a running tool, and an answered tool call;
  - notices and loaded files;
  - stopped background shells;
  - the handoff of queued prompts;
  - an unrecorded prompt;
  - the end of a Turn, with its result, its `Outgoing` and whether the request failed.

  For print mode, also the fallback notice, the Stop-hook block, the background task ends and starts, and the hook events print mode writes in `stream-json`. These include the PostToolUse and PostToolUseFailure progress. Usage per round, the stop reason and the final Model after a Combo or a fallback come with the Turn's result. A debug request hook in the Environment reports each dispatch before the request, so print mode can write its `[API REQUEST] dispatching to` line (D56).

  Print mode reads the events on its main thread and turns them into its output formats and records. The shell reads them in its poll and draws them.
- **Interrupt.** The handle's interrupt does what `stop_turn` does today: it closes the tool results, takes the Turn's saved messages and worker log, signals the request and cancels tool work. If the prompt's record is not yet confirmed, it reports that the Turn is still stopping, and the client asks again on its next poll. If recording failed, it reports the failure. Otherwise it returns the saved messages, which the client records as the interruption.
- **What stays in `apps/cli`.** Argument parsing, the shell's screens, panels and dialogs, journal opening, print mode's output formats and `Records`, console interrupt wiring, and `/connect` with its sign-in flow.

### What the interactive flag becomes

| Use of `interactive` today | Decided after R10 by |
|---|---|
| Offering AskUserQuestion | user question capability |
| Offering EnterPlanMode and ExitPlanMode, and the "No such tool" text for them | plan approval capability |
| A permission verdict that asks, from the policy or a hook, becomes a question | permission question capability |
| A Bash or Write call whose check asks (an edit, a command, a path outside the Workspace) is refused instead of asked | permission question capability |
| A sub-agent asks for permission | permission question capability |
| Offering Monitor and Agent, and the "No such tool" and undeclared-tool texts for them | the Session's entrypoint |
| Every other use: the wording of a background start, taking up background ends within the Turn, pulling queued prompts, moving a foreground Bash call, the sub-agent inventory, max-tokens handling, the journal record of a Bash call granted by a command-line rule, and when nested instruction-file reminders are journaled | the Session's entrypoint |

A later client declares the entrypoint of the comparator mode it reproduces. A desktop, web or server client speaks the comparator's `stream-json` control messages (ADR 0063), which belong to print mode's entrypoint (`sdk-cli`), and declares its own capabilities. ADR 0063 needs no amendment: it replaces the flag where the flag decides an answer, and the other uses never were about an answer.

## Behaviour, edge cases and errors

- A request for an answer the client did not declare gets the recorded non-interactive outcome. A permission question is refused with the unanswered text, and the question tool is not offered.
- An interrupt while the owner thread waits for an answer ends the wait, cancels tool work and ends the Turn as `stop_turn` does today.
- An interrupt while a request streams signals the request, as print mode's console interrupt does today.
- An interrupted Turn finishes its remaining work on a thread of its own, with its late writes fenced as today. The next prompt starts at once on the owner thread and does not wait for the interrupted Turn to end (D53).
- A client that drops its handle ends the owner thread after the running Turn stops. No Turn runs without a client.
- A failed sub-agent request other than an interrupt fails the Agent call in print mode, and the Turn goes on. In the shell it ends the Turn with the error. The driver follows the Session input until R23 removes it (D55).
- A second prompt submitted during a Turn is queued and taken by the Turn as the shell does today. Print mode keeps its own prompt order.
- A failed journal opening (a missing journal for `--resume`, an unknown Session ID) stays the client's error path, with the same message and exit code as today.
- A failed Session assembly (an unreadable settings file, a tool server configuration the engine rejects) returns a message and an exit code. Each client reports them as it does today.
- A prompt submitted before background tool servers have started is sent at once, as today. The Model learns of the sign-in tools of the servers that need a sign-in from the first request after the startup completes (R20).
- Several Sessions in one process each get their own owner thread. No current client opens more than one; this spec adds no test for it.

## Testing decisions

- Steps 2, 3 and 4: the proof is the existing suites with their names and assertions unchanged (SC1). In steps 3 and 4 a test's setup may change where it builds a replaced piece, and the ticket lists each such test. No new test is required unless the ticket calls for one. A ticket may add a test that pins behaviour before it moves code, at the engine's Session API. Ticket 53 adds a unit test at the handle for each of the driver interfaces it produces (D56).
- SC3 is checked by a search of the production code of `apps/cli/src` for the functions it names, leaving out test files, test folders and `#[cfg(test)]` items.
- Step 5: each drift fix adds one test at the highest seam that shows the behaviour. That is an integration test in `apps/cli/tests/` for print mode and a shell test (in-crate or pseudo-console) for the shell, replaying the comparator fixture recorded first. R17's test checks the prompt record of a print run against the key order of `tests/fixtures/sessions/print-torn-record-variants.json`. R20's test replays `tests/fixtures/protocols/mcp-http-auth-discovery-120x40.json`. R23 records both modes and adds a test in each client.
- Not tested: the cost of one thread per Session with many Sessions open (ADR 0063 leaves it to a later server).

## Rollout

The steps land in this order, with the gate green (R22). Each can be backed out with `git revert` of its commits. The run keeps building on its integration branch while the gate checks a candidate commit of that branch. A landing fast-forwards main to a candidate the gate passed, and it may carry several finished tickets and several file splits:

1. The crate split with the folder move. Landed in `2b4e1a28`.
2. Split the largest files (R1 to R8). The eight splits are independent and land in any order, one or several to a landing.
3. Bring Session assembly into the engine (R9, R10). This step may land in more than one landing, because each of its tickets keeps every test green (expand, migrate, contract).
4. Move the Turn driver into the engine (R11 to R13). This step may land in more than one landing, for the same reason.
5. Remove the drift (R14 to R18, R20 and R23), one change per drift. The fixes that change the driver's Session inputs run in turn: 45, 46 and 54.

R21 applies to every change. No feature flag is used: the steps change no behaviour, and the drift fixes are small enough to revert alone.

## Decision log

| # | Decision | Options | Recommended | Decided by |
|---|---|---|---|---|
| D1 | One engine assembles every Session and drives every Turn | one engine; two paths | one engine | user (ADR 0063) |
| D2 | A client declares four answer capabilities instead of one interactive flag | four capabilities; one flag | four | user (ADR 0063) |
| D3 | One owner thread per Session, synchronous, with channels | owner thread; async runtime | owner thread | user (ADR 0063) |
| D4 | Order: crate split, file splits, Session assembly, Turn driver | ADR order; another order | ADR order | user (ADR 0063) |
| D5 | The refactor changes no behaviour; Ryuzi stays a one-to-one rewrite | no change; change allowed | no change | user |
| D6 | Split the eight largest production files; leave the test-only files (`tests.rs` files) whole | eight production files; all large files; only files the later steps touch | eight production files | agent's call |
| D7 | The seams of each file are those in the table "Split seams" | those seams; builder's choice | those seams | agent's call |
| D8 | Inline tests move with the code they test, names unchanged, ledger rows moved in the same change | move with code; stay in the old file | move with code | agent's call |
| D9 | Step 3 keeps today's client differences as explicit assembly inputs, and step 5 removes them. D55 adds a Session input in step 4 | explicit inputs; unify while moving | explicit inputs | agent's call |
| D10 | The uses of `interactive` that are not about an answer follow the Session's entrypoint | entrypoint; a fifth capability; the permission capability | entrypoint | agent's call |
| D11 | Both clients use the channel API; print mode reads events on its main thread | channels for both; a blocking call for print | channels for both | agent's call |
| D12 | The Stop-hook loop, sub-agent and WebFetch routing, budget, turn limit, fallback and pricing move with the driver; output formats and `Records` stay in `apps/cli` | move with driver; stay in print mode | move with driver | agent's call |
| D13 | Drift is removed after step 4, one change per drift, each with comparator evidence recorded first | after step 4; during steps 3 and 4 | after step 4 | agent's call |
| D14 | The shell starts plugin tool servers (R14) | fix; keep | fix | agent's call |
| D15 | Print mode offers plugin agents (R15) | fix; keep | fix | agent's call |
| D16 | The shell counts saved tool-server results (R16) | fix; keep | fix | agent's call |
| D17 | Print mode records the Session's mode name in `permissionMode` on each prompt record, as the shell does; the comparator's print records carry the key (R17) | write the mode as the shell does; measure the value first; keep | write the mode as the shell does | agent's call |
| D18 | The shell honours the system prompt options, `--betas`, `--fallback-model` and the instruction files of `--add-dir` folders, carried through the interactive invocation from parsing (R18) | fix; keep | fix | agent's call |
| D19 | `--max-budget-usd` stays print-only, as the comparator's help says. The turn limit stays print-only until F01 measures it in the shell, and the shell's sub-agents keep no turn limit until then | print-only; both clients | print-only | agent's call |
| D20 | R19 is withdrawn: the hook progress becomes a Turn driver event in step 4, print mode writes it as today, and the shell ignores it | withdraw, carry as an event; keep as a drift fix | withdraw, carry as an event | agent's call |
| D21 | Tool servers that need a sign-in are told to the Model after they start, in both clients (R20) | fix; keep | fix | agent's call |
| D22 | Reopening on another Provider keeps its two behaviours | keep; unify | keep | agent's call |
| D23 | Discarding saved outputs on exit stays print-only | keep; both | keep | agent's call |
| D24 | The sign-in capability is declared and carried, but no Turn asks for a sign-in step in this spec | carry only; route `/connect` through the driver | carry only | agent's call |
| D25 | ADR 0063's outdated drift claims are corrected in this spec's Current state, not by rewriting the ADR; ADR paths are still updated | note here; amend the ADR | note here | agent's call |
| D26 | `GLOSSARY.md` gains "Client" and "Client capabilities" with R10 | add; leave | add | agent's call |
| D27 | The ticket test command is the five commands under Constraints | those five; the full gate | those five | agent's call |
| D28 | The gate's five lanes are fmt, clippy, unit, integration and terminal, as written under Constraints | as written; another split | as written | agent's call |
| D29 | SC3 is checked by a search for seven named functions in the production code of `apps/cli/src` | search; review only | search | agent's call |
| D30 | The research notes are copied into `research/` with line numbers moved outside the backticks, so `make docs-check` accepts their paths | copy adjusted; copy as is; leave in `.agent-work/` | copy adjusted | agent's call |
| D31 | In steps 3 and 4 a test may change its setup where it builds a replaced piece; names and assertions stay, and the ticket lists the tests (SC1) | setup changes allowed; keep `interactive()` and `with_actions` as test-only shims; bodies frozen | setup changes allowed, a shim is the builder's choice | agent's call |
| D32 | SC3's search leaves out test files, test folders and `#[cfg(test)]` items, and names `mcp::Startup::begin` too | production code only; all code | production code only | agent's call |
| D33 | The Session keeps today's sharing: Actions behind one lock held by the owner thread for a Turn, `Chat` on the client's thread, the journal recorder locked per record | today's locks; a command channel for every setter | today's locks | agent's call |
| D34 | Tool servers start blocking or in the background, as the client asks; the shell's trust and project-server questions stay before the assembly | assembly input; one start mode for both | assembly input | agent's call |
| D35 | The Model learns of servers that need a sign-in from the first request after the startup completes; the first prompt does not wait (R20) | first request after startup; wait for startup | first request after startup | agent's call |
| D36 | A drift measurement runs the reference build under `tools/conpty-capture` with `tools/mock-provider` and records a fixture; with no evidence, the ticket stops and the requirement stays open | this procedure; live Provider runs | this procedure | agent's call |
| D37 | The events are the union of the shell's `Event` and print mode's needs; the interrupt returns what `stop_turn` returns | union; a new event set | union | agent's call |
| D38 | Destination pinning stays at submit on the client's thread; the shell's UserPromptSubmit hooks and both clients' prompt records move into the driver (amended for print mode by D54); SessionStart stays where each client runs it; the client decides when a notification Turn runs | as listed; everything into the driver | as listed | agent's call |
| D39 | Every use of `interactive` that is not about an answer follows the entrypoint; a later client declares the entrypoint of the comparator mode it reproduces; no ADR amendment | entrypoint; amend ADR 0063 | entrypoint | agent's call |
| D40 | `mod sign_in` and the Windows mode's tests become test module files of their own; `run_turn` and `hold_steps` go with the code they drive | as listed; leave them in the old file | as listed | agent's call |
| D41 | Existing submodules stay, a seam an existing submodule holds joins it, and overlapping research ranges count as one seam | reuse; a second file per seam | reuse | agent's call |
| D42 | Clippy runs in the developer shell the Makefile's `CARGO` sets up; the integration lane lists its 15 targets; the gate checks the candidate of a landing, not each ticket, and a ticket relies on the ticket command | as written; gate per ticket | as written | agent's call |
| D43 | The assembly differences that follow the entrypoint (context label, hook reading, tool-server entrypoint, where notices go) stay, derived from the entrypoint | derive from the entrypoint; a drift fix each | derive from the entrypoint | agent's call |
| D44 | Each client keeps opening the journal and settling a reopen; the assembly takes the opened journal and returns its own errors as a message and an exit code | client opens; assembly opens | client opens | agent's call |
| D45 | Path-only edits to approved specs and ticket sets of other families are approved again in the same change; ledgers and research notes need no approval (R21) | re-approve in the same change; leave old paths | re-approve in the same change | agent's call |
| D46 | The run keeps building on its integration branch while the gate checks a candidate commit of that branch in its own lane; a landing fast-forwards main to a candidate the gate passed (R22) | gate on a candidate in its own lane; the run waits for the gate at each landing | gate on a candidate in its own lane | agent's call (the orchestrator, under the owner's delegation, 2026-12-18) |
| D47 | A landing may carry several finished tickets and several file splits, and never a state in which a test the spec keeps unchanged is red (R22) | several per landing; one file split, step or drift fix per landing | several per landing | agent's call (the orchestrator, under the owner's delegation, 2026-12-18) |
| D48 | Steps 3 and 4 may land in more than one landing, because each of their tickets keeps every test green (expand, migrate, contract); the order of Rollout still holds (R22) | more than one landing; one landing per step | more than one landing | agent's call (the orchestrator, under the owner's delegation, 2026-12-18) |
| D49 | The gate's lanes stay unchanged in content; the gate may run the integration lane and shards of the terminal lane side by side | side by side; one lane after another | side by side | agent's call (the orchestrator, under the owner's delegation, 2026-12-18) |
| D50 | Q1 answered: the shell offers the comparator's two sign-in tools, `mcp__<server>__authenticate` and `mcp__<server>__complete_authentication`, as deferred tools, announced as `tests/fixtures/protocols/mcp-http-auth-discovery-120x40.json` records, with descriptions and texts in Ryuzi's own wording (R20) | offer the two sign-in tools; withdraw R20; keep R20 open | offer the two sign-in tools | the orchestrator, under the owner's delegation, 2026-12-18, from the fixture of ticket 31 |
| D51 | The shell honours the system prompt options and `--fallback-model` and ignores `--betas`, as the comparator's shell does; the identity block switches on an append option in print mode only (ADR 0081, amending ADR 0044); this replaces D18's `--betas` part (R18) | follow the shell's recording; keep D18 as written | follow the shell's recording | the orchestrator, under the owner's delegation, 2026-12-18, from the fixtures of ticket 47. The owner ruled on 2026-12-19 that the shell uses the Provider's identity text. |
| D52 | The shell's Chat is built by an engine step before the launch dialogs, because the launch picker of a bare `--resume` needs a signed-in Chat before the journal it picks exists; the client applies approved keys, runs `login_all` and the picker on it, as today; the assembly then takes that Chat and makes the selection `launched` makes today, after the keys and the sign-in; the client binds the journal recorder after the Transfer dialog, as `open_launch` does today (R9, ticket 49) | an engine Chat step before the dialogs; the assembly applies keys and signs in; the shell keeps building its Chat | an engine Chat step before the dialogs | the orchestrator, under the owner's delegation, 2026-12-19, from the needs-decision report of the chain 35-37 implementer |
| D53 | The owner thread starts every Turn of its Session; a Turn the client interrupts (replaced, withdrawn, Esc during a retry wait) finishes on a thread of its own, so the next Turn starts at once, because the shell today records and sends the next prompt while the old Turn ends, and 13 of the shell's tests pin that; ADR 0063's owner thread per Session holds | one strict thread, the next Turn waits; an interrupted Turn finishes off the owner thread; the prompt recorded on the client's thread | an interrupted Turn finishes off the owner thread | the orchestrator, under the owner's delegation, 2026-12-19, from the needs-decision report of the chain 38-42 implementer (ticket 39) |
| D54 | Print mode runs UserPromptSubmit through a Session call on its own thread before automatic compaction and the dispatch check, then submits a Turn with a flag saying the hooks already ran. The driver skips them for that Turn. The shell keeps D38's placement. Print mode keeps its order and records (D5) | Session call and Turn flag; adopt D38's order for print mode; move compaction and dispatch check into the driver | Session call and Turn flag | the orchestrator, under the owner's delegation, 2026-12-19, from the needs-decision report of the chain 39-42 implementer |
| D55 | The Session input beside D9's two driver inputs decides how a failed sub-agent request other than an interrupt ends. Print mode fails the sub-agent and continues the Turn. The shell fails the Turn. Ticket 54 records the comparator in both modes, makes both clients follow it and removes the input (R23) | explicit input until drift fix; map as print mode does for both; pass the error through for both | explicit input until drift fix | the orchestrator, under the owner's delegation, 2026-12-19, from the needs-decision report of the chain 39-42 implementer |
| D56 | Split 42: 53 adds the driver interfaces print mode needs, each with a unit test at the handle. 42 moves print mode onto the handle and deletes its loop. 54 is the drift fix for D55 and follows 46 | split 42; keep 42 whole | split 42 | the orchestrator, under the owner's delegation, 2026-12-19, from the needs-decision report of the chain 39-42 implementer |
| D57 | Print mode passes its one run-wide console `Interrupt` into each Turn it submits, and the driver uses it for that Turn's request and tool work. Print mode does not use the handle's interrupt token, because the token closes the tool results and the Turn's log as the shell's `stop_turn` does, so a Ctrl+C during a tool would end as `Turn replaced` with exit 1 instead of today's `Execution error` with the interrupted records and exit 0 (D5) | the run-wide Interrupt into each Turn; a second token call that keeps the results open; accept the change after measuring the comparator | the run-wide Interrupt into each Turn | the orchestrator, under the owner's delegation, 2026-12-19, from the needs-decision report of the chain 53-42 implementer |

## Left to the builder

- The names of the new modules, of the Session API, of its handle and of its event type.
- Whether the split of one file lands as one commit or several, as long as each landing passes the gate.
- Which existing tests move with each split, as long as their names stay.
- The internal structure of the owner thread, as long as R11 to R13 hold.
- Whether tests reach the replaced pieces through a test-only helper (for example one that declares all four capabilities with the shell's entrypoint) or through the Session API, as long as SC1 holds (D31).

## Out of scope

- A server, protocol or desktop client, and a crate for any of them. They come when a second kind of client is built (ADR 0063).
- An asynchronous engine.
- Splitting test-only files: `apps/cli/src/adapters/input/tui/tests.rs`, `crates/ryuzi-engine/src/application/chat/tests.rs` and the OpenAI responses tests.
- Reopening a Session on another Provider. Print mode refuses and the shell asks through the Transfer dialog. Both follow the consent rules of [ADR 0075](../../adr/0075-release-history-to-another-provider-only-after-explicit-consent.md) and [ADR 0010](../../adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md): a client that cannot ask gets the refusal. The client settles the reopen before the assembly, which takes the opened journal (D44).
- Discarding saved outputs on exit in the shell. Print mode ends the process after its Turns and the shell keeps outputs for the Session's life, so the choice follows the client's lifecycle. The assembly takes it as an input.
- `--max-budget-usd` in the shell. The comparator's help says it "only works with --print" (`tests/fixtures/cli/root-help.json`).
- The turn limit (`--max-turns`) in the shell, for the main Turn and for sub-agents. The comparator's help has no row for it, so F01 measures it first (D19).
- Drawing hook progress in the shell. It belongs to F10 once measured (R19 withdrawn).
- A Provider sign-in step inside a Turn. `/connect` stays a shell command. The sign-in tools of a tool server (R20) are tools the Model calls and are in scope.

## Open questions

None.

## Links

- [ADR 0063](../../adr/0063-open-a-session-and-drive-a-turn-in-one-engine.md): the decision this spec carries out.
- [ADR 0001](../../adr/0001-parity-contract.md), [ADR 0011](../../adr/0011-tools-clearances-records-and-raw-captures.md), [ADR 0010](../../adr/0010-credentials-rejected-prompts-headless-consent-and-journal.md), [ADR 0071](../../adr/0071-keep-each-providers-wire-identity-in-one-module.md), [ADR 0072](../../adr/0072-run-a-background-sub-agent-after-its-launching-turn.md), [ADR 0075](../../adr/0075-release-history-to-another-provider-only-after-explicit-consent.md), [ADR 0081](../../adr/0081-switch-the-identity-block-on-an-append-option-in-print-mode-only.md).
- Root spec: [product-parity](../2026-12-17-product-parity/spec.md).
- Research notes: [research/print.md](research/print.md), [research/shell.md](research/shell.md), [research/files.md](research/files.md), [research/rules.md](research/rules.md).
