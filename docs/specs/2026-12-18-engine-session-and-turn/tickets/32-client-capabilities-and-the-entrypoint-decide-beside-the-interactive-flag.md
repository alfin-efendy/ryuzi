---
id: engine-session-and-turn/32
type: task
title: "Client capabilities and the entrypoint decide beside the interactive flag"
status: ready-for-agent
blocked_by: [05, 10, 14, 17, 21, 25, 28, 30]
covers: [R10, SC1, SC4, R21]
areas: [engine/tools, engine/client-capabilities, engine/journal]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: Client capabilities and the entrypoint decide beside the interactive flag

## Outcome

`Actions` carries the client capabilities and the Session's entrypoint beside the interactive flag. Every engine decision that reads the flag today reads instead the capability or the entrypoint that the spec's table "What the interactive flag becomes" names. `Actions::interactive()` still exists and declares all four capabilities with the shell entrypoint, so both clients behave as before. The assembly (33, 35) and the removal of the flag (37) build on this.

## Why

The expand step of R10: the new value lands beside the old flag, and no caller has to move yet. Spec: engine-session-and-turn R10, SC1, SC4, R21; Design, "Modules and interfaces" and "What the interactive flag becomes"; D2, D10, D24, D26, D39.

## Interfaces

Consumes (exists at this ticket's base):
- `tools.rs` with every seam of R1 in a module file of its own beside it (from 05)
- The journal's `Entrypoint`, which names the shell and print entrypoints. It exists in the journal adapter, `crates/ryuzi-engine/src/adapters/output/journal.rs` or the module 22 to 25 moved it to, and moves to the domain in this ticket.
Produces (exact, because 33, 35 and 37 build on it):
- The Session's entrypoint type lives in `crates/ryuzi-engine/src/domain/`, with its two values, shell and print. The journal adapter imports it and keeps the names it writes for them, `cli` and `sdk-cli`. The journal may re-export it, so that its callers keep their paths.
- The client capabilities: a value with four yes-or-no fields, permission question, user question, plan approval and sign-in step, with one constructor that declares none and one that declares all four. The builder names the type; the pull request records the name.
- One call that sets the client capabilities and the Session's entrypoint on `Actions`. `Actions::interactive()` stays until 37 and makes the same call with all four capabilities and the shell entrypoint.
- Each use of the flag follows the table "What the interactive flag becomes":
  - The user-question capability decides the offer of AskUserQuestion.
  - The plan-approval capability decides the offer of EnterPlanMode and ExitPlanMode, and their "No such tool" text.
  - The permission-question capability decides whether an asking verdict becomes a question, whether an asking Bash or Write check is refused, and whether a sub-agent asks.
  - The entrypoint decides every other use.

## Acceptance criteria

- [ ] AC1 Given `Actions` with the user-question capability and no other, when the offered tools are listed, then AskUserQuestion is offered and EnterPlanMode and ExitPlanMode are not. Verify: a new unit test in the engine.
- [ ] AC2 Given `Actions` with the plan-approval capability and no other, when the offered tools are listed, then EnterPlanMode and ExitPlanMode are offered and AskUserQuestion is not. Verify: a new unit test in the engine.
- [ ] AC3 Given `Actions` with the permission-question capability and no other, when the policy's verdict for a Bash call asks, then the call becomes a permission question. Given no capability, the same call is refused with the unanswered text. Verify: a new unit test in the engine.
- [ ] AC4 Given `Actions` with all four capabilities and the print entrypoint, then every use that the table assigns to the entrypoint behaves as for print mode today. That covers the offer of Monitor and Agent and the wording of a background start. Verify: a new unit test that compares those outputs with `Actions` built as print mode builds them.
- [ ] AC5 Given `Actions::interactive()`, then the value it returns declares all four capabilities and the shell entrypoint. Verify: a new unit test.
- [ ] AC6 Given the code after this ticket, then the entrypoint type is defined in `crates/ryuzi-engine/src/domain/` and not in the journal adapter, and `Actions` takes it from the domain. The production code of `crates/ryuzi-engine/src/application/` and `crates/ryuzi-engine/src/domain/`, leaving out test files, test folders and `#[cfg(test)]` items, holds no `adapters::` path, because ADR 0074 lets dependencies point only inward. Verify: a search for the type's definition, and a search of those two folders for `adapters::`, with both outputs in the pull request. The journal tests that read the `entrypoint` field (`cli`, `sdk-cli`) guard the names and pass unchanged.
- [ ] AC7 `GLOSSARY.md` has an entry for "Client" and one for "Client capabilities", in the form of its other entries, and uses no term the glossary defines differently. Verify: review of the entries, and `make docs-check` passes.

## Test seam

New unit tests at `Actions` in the engine. The existing tests guard the rest: names and assertions unchanged (SC1), and the ticket test command of the epic's Binding constraints passes after the merge.

## Edge cases to pin

- The sign-in capability is declared and carried, and no Turn asks for a sign-in step (D24).
- A capability set no client declares today, such as the user question alone, follows each capability on its own.

## Scope

Owns: engine/tools, engine/client-capabilities, and in engine/journal only the move of the entrypoint type out of it. 32 comes after the journal split through 25, so the journal's modules are settled at its base.
Touches shared: `GLOSSARY.md` (two new entries).
Out of scope: the Session assembly (33 to 36); removing the flag and moving the tests that call it (37); any route for a sign-in step inside a Turn.

## Hints (may be stale)

- The flag's readers at local main: the split modules of `crates/ryuzi-engine/src/application/tools.rs`, the hook decision in `crates/ryuzi-engine/src/application/hooks.rs` (its `interactive` parameter), the sub-agent asks and inventory in `crates/ryuzi-engine/src/application/tools/agent.rs`, and the background-start wording in `crates/ryuzi-engine/src/application/tools/bash.rs`.
- `docs/specs/2026-12-18-engine-session-and-turn/research/shell.md`, section 4, lists what the flag controls.
- The only production caller of `Actions::interactive()` is the shell's Session building, which moved out of `apps/cli/src/adapters/input/tui.rs` in 26.

## Open questions

None.
