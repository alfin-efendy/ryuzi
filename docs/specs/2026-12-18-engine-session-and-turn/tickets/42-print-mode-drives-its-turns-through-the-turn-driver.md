---
id: engine-session-and-turn/42
type: task
title: "Print mode drives its Turns through the Turn driver"
status: ready-for-agent
blocked_by: [41]
covers: [R12, R13, SC1, SC2, SC3, SC4, R21, R22]
areas: [engine/turn-driver, print/turn]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 42: Print mode drives its Turns through the Turn driver

## Outcome

Print mode submits its prompts and its notification Turns through the Session handle, reads the events on its main thread, and turns them into its output formats and records as before. Its console interrupt reaches the handle's interrupt. `Configured::send`, print mode's own Stop-hook loop and its call of `run_with_hooks` are gone. After this ticket, the Stop-hook loop, the routing of sub-agent and WebFetch requests, the budget, the turn limit and the fallback Model each exist once, in the engine. This ticket ends step 4, and its landing follows the gate queue.

## Why

The migrate and contract step of R12, and print mode's side of R13. It completes SC3. Spec: engine-session-and-turn R12, R13, SC1, SC2, SC3, SC4, R21, R22; Design, "Turn driver" and "Interrupt"; D11, D12.

## Interfaces

Consumes (exists at this ticket's base):
- The Session handle: submit a prompt with the Turn's pinned `Outgoing`; read the events from one channel (from 39)
- An interrupt token taken from the handle: a value that is `Clone` and `Send`, with the same effect as the handle's interrupt, usable while the client's thread waits on the event channel (from 39)
- Turn options given at submit: a budget in US dollars and a turn limit (from 40)
- The Session's running cost total and the cost of a usage as read-only engine accessors, and the engine function that checks the pricing before dispatch (from 40)
- Turn options gain a fallback Model, and events gain the fallback notice, the Stop-hook block and the hook events print mode writes in `stream-json` (from 41)
- Two Session inputs the driver follows: whether saved tool-server results are counted, and whether the prompt record carries the permission mode. (from 41)
- A Session call that runs the Session's SessionStart hooks for a source (startup, resume or clear), on the client's thread. (from 38)
Produces (exact, because 43 to 46 and 50 to 52 build on it):
- Both clients open their Session through the assembly and drive every Turn through the Session handle. The production code of `apps/cli/src` builds no engine piece and runs no tool loop of its own.

## Acceptance criteria

- [ ] AC1 Given the production code of `apps/cli/src`, leaving out files named `tests.rs`, folders named `tests` and `#[cfg(test)]` items, when it is searched for `run_with_hooks`, `Actions::new`, `Policy::new`, `Places::of_launch`, `enable_agents`, `mcp::Client::start` and `mcp::Startup::begin`, then the search finds none (SC3). Verify: the search command, with its output in the pull request.
- [ ] AC2 Given print mode's code after this ticket, then `Configured::send` and print mode's own Stop-hook loop no longer exist, and print mode's notification Turns are submitted through the handle. Verify: a search and a review of the diff.
- [ ] AC3 Given print mode's console interrupt after this ticket, then print mode takes the interrupt token from the handle after the Session opens and installs the console hook with it where `prepare` runs today, and print mode holds no interrupt path of its own into a request or a tool. The `Interrupt` that `apps/cli/src/main.rs` makes before any Session exists is gone. Print mode ignores the three answers of the token and ends the Turn from the end event, so that `Execution error` and the interrupted record are what they were. Verify: a review of the diff of the console interrupt's wiring in the print arm of `apps/cli/src/main.rs` and in print mode; `apps/cli/tests/print_interrupt.rs` passes unchanged.
- [ ] AC4 Given print mode's production code in `apps/cli/src/adapters/input/print.rs` and `apps/cli/src/adapters/input/print/`, when it is searched, then it holds no match on `TurnRequest`, no budget or turn-limit check, no call of `.charge(`, no call of `dispatch(` and no fallback of its own. The routing, the budget, the turn limit and the fallback exist only in the engine's driver (R12); print mode passes the limits and the fallback Model as Turn options and reads the results. Print mode's `Records` may read the Session's running total and the cost of a usage through the engine's read-only accessors (40) for `total_cost_usd` and `modelUsage`, and print mode calls the engine's pricing check where it calls `Spending::load` today. Verify: the search for `TurnRequest`, `dispatch(` and `.charge(`, with its output in the pull request, and a review of each remaining hit.
- [ ] AC5 Given print mode's first prompt in a new Session, when it is submitted, then print mode has run the SessionStart hooks once, before it, through the Session call, with the inputs and the records it gives them today; with `-c` or `--resume` of an existing Session it runs none, as today. Verify: a review of the call; the existing print tests of SessionStart hooks pass unchanged.
- [ ] AC6 Given print mode on the driver, when a Turn saves a tool-server result and records its prompt, then the driver counts the result and the prompt record carries no `permissionMode`, as print mode's own loop did. Verify: the existing print tests that read the count requests and the prompt record's keys pass unchanged, and a review shows print mode's launch inputs set counting on and the mode record off.

## Test seam

Print mode's integration tests guard its output, names and assertions unchanged (SC1), among them `apps/cli/tests/print_interrupt.rs`, which shows that the interrupt still reports `Execution error`. Because this ticket rewrites print mode's Turn, also run the integration lane's `stream_json` and `tool_loop` targets once before review (about 10 minutes on a warm build). This ticket ends the chain of step 4, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds this ticket before main fast-forwards to it (SC2, R22). Earlier tickets of step 4 may already have landed, because each keeps every test green.

## Edge cases to pin

- Print mode keeps its own prompt order across several prompts.
- The Stop hooks of the launching Turn run after its queued sub-agents (ADR 0072), as in print mode today. Print mode's Actions leave `background_agents` unset, so the tool loop runs the queued sub-agents before it returns and the Stop hooks follow. The existing print tests of sub-agents and Stop hooks (`apps/cli/tests/print/agents.rs`, `apps/cli/tests/print/stop.rs`, `apps/cli/tests/tool_loop/agent.rs`) guard it.
- A Turn that fails to record its prompt ends with the same message and exit code as before.
- A SessionStart hook that blocks ends print mode's run with the same message and exit code as today.
- Size: `Configured::send` is about 390 lines and print mode's `run` about 290, so the diff is mostly deletions plus the mapping of events to records. Switching print mode to the handle and deleting its loop cannot land apart: the loop left unused fails `cargo clippy -- -D warnings`. If the added code alone is more than one sitting of review, stop and report before review, so that the epic can split the mapping of events to records off.

## Scope

Owns: engine/turn-driver, print/turn.
Touches shared: `apps/cli/src/adapters/input/print.rs` and `apps/cli/src/adapters/input/print/records.rs`.
Out of scope: the drift fixes (43 to 48, 50 to 52); print mode's output formats and `Records`, which stay in `apps/cli`.

## Hints (may be stale)

- `docs/specs/2026-12-18-engine-session-and-turn/research/print.md`, "Call path of one Turn".
- Print mode's console interrupt is made in the print arm of `apps/cli/src/main.rs` and hooked to console events in its `prepare` step.

## Open questions

None.
