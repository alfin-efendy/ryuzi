---
id: engine-session-and-turn/00
type: epic
title: "Engine Session and Turn: one engine opens a Session and drives a Turn for print mode and the shell"
status: in-progress
approved: "2026-12-19 by alfin-efendy (delegated to the orchestrator: D57, print mode keeps its run-wide console Interrupt, after the chain 53-42 needs-decision report)"
approved_digest: "sha256:890bd3f3c31629eb700d205cde248e982bc90210d6d4d924224c27bf489f5ab0"
spec: docs/specs/2026-12-18-engine-session-and-turn/spec.md
spec_digest: "sha256:07847856b212b76138bdd09a25413799e0299f3f10b9814ff35bfc9b49f3e329"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Engine Session and Turn: one engine opens a Session and drives a Turn for print mode and the shell

## Outcome

Print mode and the shell open their Sessions through one assembly function in `crates/ryuzi-engine` and drive every Turn through one Turn driver there, on one owner thread per Session. The eight largest production files are split along the seams the spec names. Each drift between the two clients is then removed, with the comparator's behaviour recorded first, or withdrawn with a reason. A later desktop, web or server client opens a Session and drives a Turn through the same engine API.

## Why

ADR 0063 decided one engine for both clients; the two copies of Session assembly and of the Turn have drifted apart. Spec: engine-session-and-turn Summary, Intent and success, Rollout.

## Success criteria

- SC1: every test that exists at local main `53dd4a4c` keeps its name and its assertions. Only the setups the spec allows change, and each ticket names them. Tickets 01 to 30, 32 to 42, 49 and 53 prove it; 43 to 46, 48, 50 to 52 and 54 name any test that pinned a drift.
- SC2: the gate's five lanes pass at each landing. The last ticket of each chain proves it, when a candidate that holds it passes the gate: 05, 10, 14, 17, 21, 25, 28, 30, 37, 42, 43, 44, 45, 46, 52, 48 and 54.
- SC3: the search of the production code of `apps/cli/src` for the seven named functions finds none. Ticket 42 proves it; 33 to 36 remove six of the seven.
- SC4: `make docs-check` passes at each landing. Every ticket that changes code proves it.

## Binding constraints

- No behaviour change in steps 2, 3 and 4. Step 5 changes behaviour only as R14 to R20 and R23 say.
- A drift fix (R14 to R20 and R23) starts from the comparator's behaviour in that mode. R17 cites a fixture that already records it. Every other drift fix records it first, in its own ticket, before any code changes:
  1. The reference build 2.1.337 runs outside the repository, as the root spec places it.
  2. The shell is driven with `tools/conpty-capture`, which runs the comparator and a Ryuzi binary with the same scenario file. Print mode is run directly.
  3. The Provider is `tools/mock-provider` on a loopback address with a dummy key, so no account and no live Provider are used.
  4. The record is a project-owned fixture under `tests/fixtures/`, in the root spec's proof forms, with raw captures kept outside the repository and redacted as [ADR 0011](../../../adr/0011-tools-clearances-records-and-raw-captures.md) says.
- The root spec's rule that the reference binary is never run applies to its extraction method for surface lists. It does not forbid this measurement, which the root spec's M0 characterization did the same way.
- When the evidence shows the comparator behaves as the Ryuzi client already does, the requirement is withdrawn with that reason and nothing changes, except for R23. R23 compares both clients. A client that already matches keeps its behaviour, and the temporary Session input still goes away after both clients follow the recording. When no evidence can be recorded, the ticket stops before any code change, reports what blocked the measurement, and the requirement stays open.
- No wire protocol of Ryuzi's own. A later desktop, web or server client uses the comparator's `stream-json` control messages (ADR 0063, [ADR 0001](../../../adr/0001-parity-contract.md)).
- No asynchronous runtime in the Session or Turn API. No public function of the Session or the Turn driver is `async`. The HTTP adapter's internal current-thread runtime in `crates/ryuzi-engine/src/adapters/output/http.rs` stays where it is.
- Two crates only: `apps/cli` and `crates/ryuzi-engine`. No new crate.
- Terminal drawing and Provider I/O stay in adapters. `crates/ryuzi-engine/src/domain/` and `crates/ryuzi-engine/src/application/` hold no screen, HTTP or credential code. `apps/cli/src/main.rs` makes no domain decision.
- A Provider's wire identity stays in that Provider's identity module ([ADR 0071](../../../adr/0071-keep-each-providers-wire-identity-in-one-module.md)). The split of `crates/ryuzi-engine/src/adapters/output/anthropic.rs` runs that adapter's offline loopback tests and `cargo test` on it before and after, as `AGENTS.md` requires for subscription adapter work.
- The Turn destination is pinned at submit, and the history dispatch rule of the root spec holds for every request the driver sends.
- Stop hooks of the launching Turn run after its queued sub-agents ([ADR 0072](../../../adr/0072-run-a-background-sub-agent-after-its-launching-turn.md)).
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

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Move the tool spec table and the Effects ports out of tools.rs | task | none | M | medium | review |
| 1 | 06 Move the sign-in tests and the usage credits out of conversation.rs | task | none | M | low | review |
| 1 | 11 Move the permission types and Places out of permission.rs | task | none | S | medium | review |
| 1 | 15 Move the client and exchange and the plan headers out of anthropic.rs | task | none | M | medium | review |
| 1 | 18 Move the composer types and setup out of composer.rs | task | none | S | low | review |
| 1 | 22 Move paths, the Projects store and the owner lock out of journal.rs | task | none | S | medium | review |
| 1 | 26 Move run and boot and Session building out of tui.rs | task | none | M | low | review |
| 1 | 29 Move console reading and the reader thread out of terminal.rs | task | none | M | low | review |
| 1 | 31 Measure what the comparator's shell tells the Model about tool servers that need a sign-in | spike | none | S | low | decision |
| 1 | 47 Measure what the comparator's shell does with the system prompt, betas, fallback and added-folder options | task | none | S | low | review |
| 2 | 02 Move Judgement and Reads and shell control out of tools.rs | task | 01 | M | medium | review |
| 2 | 07 Move the Running and Call rows out of conversation.rs | task | 06 | M | low | review |
| 2 | 12 Move the Policy decision out of permission.rs | task | 11 | M | medium | review |
| 2 | 16 Move thinking memory and the request and wire messages out of anthropic.rs | task | 15 | M | medium | review |
| 2 | 19 Move keys and history and list and mention completion out of composer.rs | task | 18 | M | low | review |
| 2 | 23 Move the Writer out of journal.rs | task | 22 | M | medium | review |
| 2 | 27 Move dialogs and questions out of tui.rs | task | 26 | S | low | review |
| 2 | 30 Move the console input mode and its tests out of terminal.rs | task | 29 | M | low | review |
| 3 | 03 Move the permission check and proposals out of tools.rs | task | 02 | M | medium | review |
| 3 | 08 Move key handling and login, effort and Model out of conversation.rs | task | 07 | M | low | review |
| 3 | 13 Move shell lexing and the operand checks out of permission.rs | task | 12 | M | medium | review |
| 3 | 17 Move subscription signing and stream parsing out of anthropic.rs | task | 16 | M | medium | review |
| 3 | 20 Move enter, run and menu and hints and paste out of composer.rs | task | 19 | S | low | review |
| 3 | 24 Move the Journal implementation and decoding out of journal.rs | task | 23 | S | medium | review |
| 3 | 28 Move the Shell implementation out of tui.rs | task | 27 | M | low | review |
| 4 | 04 Move the per-tool run out of tools.rs | task | 03 | M | medium | review |
| 4 | 09 Move submit and interruption and poll out of conversation.rs | task | 08 | M | low | review |
| 4 | 14 Move hook paths and globs out of permission.rs | task | 13 | M | medium | review |
| 4 | 21 Move the editor helpers out of composer.rs | task | 20 | XS | low | review |
| 4 | 25 Move encoding and record building out of journal.rs | task | 24 | M | medium | review |
| 5 | 05 Move the run_with_hooks loop out of tools.rs | task | 04 | M | medium | review |
| 5 | 10 Move panels and status and the permission rows out of conversation.rs | task | 09 | M | low | review |
| 6 | 32 Client capabilities and the entrypoint decide beside the interactive flag | task | 05, 10, 14, 17, 21, 25, 28, 30 | M | high | review |
| 7 | 33 The engine assembles print mode's policy, tools, hooks and agents | task | 32 | M | high | review |
| 8 | 34 The engine starts print mode's tool servers and builds its Chat and recorder | task | 33 | M | high | review |
| 9 | 35 The engine assembles the shell's policy, tools, hooks and agents | task | 34 | M | high | review |
| 10 | 49 The engine builds the shell's Chat and selects its Model | task | 35 | M | high | review |
| 11 | 36 The shell's tool servers start in the background through its Session | task | 49 | M | high | review |
| 12 | 37 Remove the interactive flag | task | 36 | M | high | review |
| 13 | 38 The shell's Turn runs in the engine's Turn driver | task | 37 | M | high | review |
| 14 | 39 One owner thread per Session runs the shell's Turns | task | 38 | M | high | review |
| 15 | 40 The Turn driver enforces the budget and the turn limit | task | 39 | M | high | review |
| 16 | 41 The Turn driver applies the fallback Model and sends print mode's events | task | 40 | M | high | review |
| 17 | 53 The Turn driver gains what print mode's Turns need | task | 41 | M | high | review |
| 18 | 42 Print mode drives its Turns through the Turn driver | task | 53 | M | high | review |
| 19 | 43 The shell starts the tool servers of installed plugins | story | 42 | S | medium | review |
| 19 | 45 The shell counts the tokens of saved tool-server results | story | 42 | S | medium | review |
| 20 | 44 Print mode offers the agents of installed plugins | story | 43 | S | medium | review |
| 20 | 46 Print mode records the permission mode with each prompt | story | 45 | S | medium | review |
| 21 | 50 The shell honours the system prompt options | story | 44, 46, 47 | S | medium | review |
| 21 | 54 A failed sub-agent request ends as the comparator's does, in both clients | story | 46 | S | medium | review |
| 22 | 51 The shell ignores --betas and honours --fallback-model | story | 50 | S | medium | review |
| 23 | 52 The shell reads the instruction files of added folders | story | 51 | S | medium | review |
| 24 | 48 The shell offers the sign-in tools of tool servers that need a sign-in | story | 52 | M | medium | review |

24 waves; at most 9 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 01, 02, 03, 04, 05 |
| R2 | 06, 07, 08, 09, 10 |
| R3 | 11, 12, 13, 14 |
| R4 | 15, 16, 17 |
| R5 | 18, 19, 20, 21 |
| R6 | 22, 23, 24, 25 |
| R7 | 26, 27, 28 |
| R8 | 29, 30 |
| R9 | 33, 34, 35, 36, 49 |
| R10 | 32, 33, 35, 37 |
| R11 | 38, 39, 42, 53 |
| R12 | 40, 41, 42, 53 |
| R13 | 39, 42 |
| R14 | 43 |
| R15 | 44 |
| R16 | 45 |
| R17 | 46 |
| R18 | 47, 50, 51, 52 |
| R20 | 31 (spike), 48 |
| R21 | 01, 02, 03, 04, 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 48, 49, 50, 51, 52, 53, 54 |
| R22 | 05, 10, 14, 17, 21, 25, 28, 30, 37, 42, 43, 44, 45, 46, 48, 52, 54 |
| R23 | 54 |
| SC1 | 01, 02, 03, 04, 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 48, 49, 50, 51, 52, 53, 54 |
| SC2 | 05, 10, 14, 17, 21, 25, 28, 30, 37, 42, 43, 44, 45, 46, 48, 52, 54 |
| SC3 | 33, 34, 35, 36, 42 |
| SC4 | 01, 02, 03, 04, 05, 06, 07, 08, 09, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 48, 49, 50, 51, 52, 53, 54 |

## Risks and gates

- Landings (R22, D46 to D49). Tickets merge into the run's integration branch, and the run keeps building there. The gate checks a candidate commit of that branch in its own lane, and a landing fast-forwards main to a candidate the gate passed. A landing may carry several finished tickets and several file splits. It never carries a state in which a test the spec keeps unchanged is red.
  - Each file split is one chain, and its last ticket ends it: 01 to 05 (R1), 06 to 10 (R2), 11 to 14 (R3), 15 to 17 (R4), 18 to 21 (R5), 22 to 25 (R6), 26 to 28 (R7), 29 and 30 (R8). A file split lands whole, alone or with other finished splits.
  - Step 3 is the chain 32 to 37 with 49, ended by 37. Each of its tickets keeps every test green, so a candidate may hold part of the step, and the step may land in more than one landing.
  - Step 4 is the chain 38 to 42 with 53, ended by 42, and may land in more than one landing for the same reason.
  - Each drift fix is one chain that lands whole: 43 (R14), 44 (R15), 45 (R16), 46 (R17), 47 with 50 to 52, ended by 52 (R18), 48 (R20), and 54 (R23).
  - The ticket that ends a chain does not wait for the gate. Its landing follows the gate queue, and the next tickets keep building on the integration branch.
- The steps follow the spec's Rollout (D4, R22). So 32 waits for the last ticket of every split, step 4 waits for step 3 through 37, and every drift fix waits for 42. The measurements 31 and 47 change no code and can run from the first wave; each lands on main with its drift fix.
- High risk, reviewed by a person: 32 to 42, 49 and 53. A wrong assembly or Turn driver breaks print mode and the shell at once.
- Medium risk: the splits of the engine files that both clients use (01 to 05, 11 to 17, 22 to 25), and the drift fixes 43 to 46, 48, 50 to 52 and 54. Tickets 15 to 17 also run the Anthropic adapter's offline loopback tests and `cargo test` on it before and after, as `AGENTS.md` requires.
- Spike 31 (Q1) was decided on 2026-12-18 by the orchestrator, under the owner's delegation of 2026-12-17, from its fixture (spec D50). 48 is restated against that fixture: the shell offers the two sign-in tools.
- The drift tickets 43, 44, 45 and 54, the measurement 47 and the spike 31 run the reference build 2.1.337 from its place outside the repository. A worktree reaches it by its path, and nothing of it is copied into the repository.
- Stop rules that end a ticket before any code change: 49 stops if the shell's Transfer dialog cannot run before the assembly builds the Chat; 35 stops if `shell_permissions` or `shell_policy` cannot stay without a change to the setup of their test callers; each drift ticket stops for a case the comparator does not show or that could not be measured. Each such stop is a question for the spec's owner.
- Shared files are serialised by edges:
  - The tickets of one split change the same file in turn.
  - 32 and 37 change the split modules of `tools.rs`; 32 also moves the entrypoint type out of the journal adapter, after the journal split ends with 25.
  - 33 and 34 change `apps/cli/src/main.rs` and `apps/cli/src/adapters/input/print.rs`, and 40 to 42 change `print.rs` again. The driver work runs in the chain 38, 39, 40, 41, 53 and 42.
  - 35, 49, 36, 38 and 39 change the shell's modules from the splits of `tui.rs` and `conversation.rs`, and 35 and 49 the shell arm of `apps/cli/src/main.rs`.
  - The drift fixes change the assembly's launch inputs (43, 44, 50, 51, 52, 48) or the driver's Session inputs (45, 46, 54). So 43 and 44 run in turn, 45, 46 and 54 run in turn, 50 waits for 44 and 46, and 50 to 52 run in turn because they change `apps/cli/src/adapters/input/cli.rs` and the assembly's module.
  - 48 waits for 52 only because it changes the Session step and the assembly's module after the R18 stories; it needs no code of 52.
- R21 applies inside every ticket: the documents that cite a moved or split file change in the same ticket. A path-only change to an approved spec or ticket set of another family is approved again in the same change.
- Waves 1 to 4 hold up to 8 split tickets at once. They are independent files; how many run at once is the orchestrator's cap.
- Before review, the tickets that reroute shell paths run the terminal targets those paths drive, besides the ticket command: 35 (`terminal_sessions`, `terminal_access`), 49 (`terminal_model`, `terminal_openai`), 36 (`terminal_mcp`), 38 (`terminal_questions`, `terminal_plan`, `terminal_access`, `terminal_turn_keys`), 39 (`terminal_turn_keys`), and 42 runs the integration targets `stream_json` and `tool_loop`. Each pull request says which it ran.
- Agent's call: the step 2 splits are cut at one or two seams per ticket, about 1,500 production lines at most, plus the inline tests that move with them. A moved item takes the narrowest visibility that compiles, and none becomes `pub` beyond the crate.
- Agent's call: 33 puts the assembly's reach into settings, hooks, agent files and tool servers behind ports declared in `crates/ryuzi-engine/src/application/`. The spec places the Session API there, and ADR 0074 lets dependencies point only inward.
- Agent's call: 32 moves the journal's `Entrypoint` into `crates/ryuzi-engine/src/domain/`, so that `Actions` can read it without an adapter import (ADR 0074). The journal keeps the names `cli` and `sdk-cli`.
- Agent's call: the assembly returns its notices as values, and each client words them in `apps/cli` (33), so no terminal wording enters the engine and print mode's notice test and its ledger proof stay where they are.
- Agent's call: the two inputs that the driver follows from 41 (counting saved tool-server results, the prompt's mode record) are launch inputs stored on the Session, set by print mode at 34 and by the shell at 35, read by the driver from 41, as the spec lists them among the launch inputs.
- Agent's call: the shell's saved-mode and bypass rules move into one engine function, which the assembly calls at launch; the `/resume` picker reaches it through one Session call, because the picker changes the Session's shared Actions (35).
- Agent's call: the SessionStart hooks run through one Session call, produced in 38 with the shell's Turn, and print mode calls it in 42.
- Agent's call: the shell's assembly is cut in two, 35 (policy, tools, hooks, agents and the picker) and 49 (Chat, Provider access and recorder), as print mode's is cut in 33 and 34. 49 has the next free number and comes before 36.
- Agent's call: R18 is cut into the measurement 47 and three stories, 50 (system prompt options), 51 (`--betas` and `--fallback-model`) and 52 (instruction files of added folders), each with its own criteria and its own stop rule. They land together as the one change of R18. After 47, 50 follows ADR 0081 for the identity block and 51 leaves `--betas` ignored in the shell (spec D51).
- D56 splits 42. Ticket 53 adds the driver interfaces, with a unit test at the handle for each. Ticket 42 moves print mode onto the handle and deletes its own loop in the same change, because the unused loop would fail `cargo clippy -- -D warnings`. Ticket 54 measures the failed sub-agent request drift and removes D55's input after both clients follow the comparator.
- Agent's call: the drift fixes are stories and the structural tickets are tasks. No walking skeleton applies to a refactor that keeps behaviour.

## Out of scope

- A server, protocol or desktop client, and a crate for any of them. They come when a second kind of client is built (ADR 0063).
- An asynchronous engine.
- Splitting test-only files: `apps/cli/src/adapters/input/tui/tests.rs`, `crates/ryuzi-engine/src/application/chat/tests.rs` and the OpenAI responses tests.
- Reopening a Session on another Provider. Print mode refuses and the shell asks through the Transfer dialog. The client settles the reopen before the assembly, which takes the opened journal (D44).
- Discarding saved outputs on exit in the shell. The assembly takes it as an input.
- `--max-budget-usd` in the shell.
- The turn limit (`--max-turns`) in the shell, for the main Turn and for sub-agents, until F01 measures it (D19).
- Drawing hook progress in the shell. It belongs to F10 once measured (R19 withdrawn).
- A sign-in step inside a Turn. `/connect` stays a shell command.
