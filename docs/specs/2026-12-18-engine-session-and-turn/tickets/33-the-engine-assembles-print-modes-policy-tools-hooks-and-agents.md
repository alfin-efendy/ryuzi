---
id: engine-session-and-turn/33
type: task
title: "The engine assembles print mode's policy, tools, hooks and agents"
status: ready-for-agent
blocked_by: [32]
covers: [R9, R10, SC1, SC3, SC4, R21]
areas: [engine/session-assembly, print/launch]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: The engine assembles print mode's policy, tools, hooks and agents

## Outcome

The engine gains the Session assembly function. For print mode it builds the Places, the Policy, the Actions, the hooks, the agents and the instruction context. It builds them from the launch inputs and from print mode's client capabilities, which declare none. Print mode's code calls it, and `print_actions` is gone. Print mode behaves as before: same requests, same records, same notices in the same order.

## Why

The first migrate step of R9, and print mode's side of R10. Print mode comes first because it has no dialogs before the assembly. Spec: engine-session-and-turn R9, R10, SC1, SC3, SC4, R21; Design, "Session assembly"; D9, D43, D44.

## Interfaces

Consumes (exists at this ticket's base):
- The client capabilities and the one call that sets them with the Session's entrypoint on `Actions` (from 32)
- Print mode's journal opening in `print::Launch::new` and in `print::run`, and the checks it runs first for the system prompt files and `--mcp-config` (existing).
Produces (exact, because 34 and 35 build on it):
- A Session assembly function in `crates/ryuzi-engine/src/application/`. It takes the launch inputs and the client capabilities. It returns an opened Session, or an error as a message and an exit code. With the Session it returns the notices it produced, in the order print mode writes them today.
- At this ticket the opened Session holds the Actions behind one lock, with the Policy, the Places, the agents and the instruction context set on them, and the Session's hooks. 34, 35, 49 and 36 add to it; none of them removes what it holds.
- The notices come back as values, not as text. Each names what the client needs to word it: the settings file and the number of withheld hooks, the number of withheld project servers, the withheld plugins, and what an untrusted Workspace's settings set that is ignored. The wording stays in `apps/cli`: print mode words them with its functions of today (`withheld_hooks`, `withheld_project_servers`, `withheld_plugin_notices`, `untrusted_notices` and `remedy`), and their test `untrusted_notices_name_what_is_ignored_and_the_record_that_trusts` stays in print mode's module, so its ledger proof does not change.
- The launch inputs of this ticket. The context label and the hook reading follow from the entrypoint (D43).
  - the Session's entrypoint, shell or print
  - the working folder and the added folders
  - the settings sources and trust
  - the permission mode and the rules given on the command line
  - the system prompt options
  - whether plugin agents are offered
  - whether saved outputs are discarded on exit
- The function reaches settings, hooks, agent files and instruction files through ports declared in `crates/ryuzi-engine/src/application/` and implemented by engine adapters, because ADR 0074 lets dependencies point only inward.

## Acceptance criteria

- [ ] AC1 Given print mode with `-p hello`, when the Session opens, then the engine's assembly function built its Places, Policy, Actions, hooks and agents. The print path in `apps/cli/src/main.rs` and `apps/cli/src/adapters/input/print.rs` calls none of `Actions::new`, `Policy::new`, `Places::of_launch` and `enable_agents`, and `print_actions` no longer exists. Verify: a search of the two files outside test code; the print integration tests pass unchanged.
- [ ] AC2 Given the assembly with print mode's inputs and no capability, when the offered tools are listed and a Bash call's policy verdict asks, then AskUserQuestion, EnterPlanMode and ExitPlanMode are absent and the call is refused with the unanswered text. Verify: a new unit test at the assembly function.
- [ ] AC3 Given an untrusted Workspace whose settings hold hooks, when print mode opens its Session, then the assembly returns each withheld-hook notice as a value with the settings file and the number of hooks, and print mode words it in `apps/cli` and writes it to its error output with the same text and in the same order as before. Verify: a new unit test of the returned notice values; the existing print tests of withheld hooks pass unchanged.

## Test seam

The assembly function as a unit, with fake ports. Print mode's integration tests (`apps/cli/tests/print.rs`, `apps/cli/tests/context.rs`, `apps/cli/tests/plugins.rs`, `apps/cli/tests/sessions.rs`) guard the behaviour with names and assertions unchanged (SC1). The pull request names every test whose setup changed.

## Edge cases to pin

- The system prompt files and `--mcp-config` are still checked before anything is built, and a failure ends the run with the same message and exit code.
- With `-c` or `--resume`, print mode still opens the journal before the assembly (D44).

## Scope

Owns: engine/session-assembly, print/launch.
Touches shared: `apps/cli/src/main.rs` and `apps/cli/src/adapters/input/print.rs`, which 34 changes next; `CONTRIBUTING.md` if its "Where things live" needs the new module named (R21).
Out of scope: tool servers, Provider access and the journal recorder (34); the shell (35, 36); the Turn (38 onward); any drift fix.

## Hints (may be stale)

- `docs/specs/2026-12-18-engine-session-and-turn/research/print.md` maps print mode's assembly in the print arm of `apps/cli/src/main.rs` and in `print::run`.
- Engine adapters that the ports wrap: settings reading in `crates/ryuzi-engine/src/adapters/output/settings.rs`, `Commands::for_print` in `crates/ryuzi-engine/src/adapters/output/hooks.rs`, agent files in `crates/ryuzi-engine/src/adapters/output/agents.rs`, instruction files in `crates/ryuzi-engine/src/adapters/output/instructions.rs`.
- Print mode builds its `Local` effects with output discard on. That stays an input (Out of scope of the spec, D23).

## Open questions

None.
