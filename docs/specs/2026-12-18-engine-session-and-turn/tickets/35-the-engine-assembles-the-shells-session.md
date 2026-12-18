---
id: engine-session-and-turn/35
type: task
title: "The engine assembles the shell's policy, tools, hooks and agents"
status: ready-for-agent
blocked_by: [34]
covers: [R9, R10, SC1, SC3, SC4, R21]
areas: [engine/session-assembly, shell/launch]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: The engine assembles the shell's policy, tools, hooks and agents

## Outcome

The shell's Session building calls the same assembly function as print mode, with the shell entrypoint and all four client capabilities. Its Places, Policy, Actions, hooks and agents come from the assembly. A Session reopened from the `/resume` picker gets its Policy and Places from the same engine rules, through one Session call. The shell's production code no longer calls `Actions::new`, `Policy::new`, `Places::of_launch`, `enable_agents` or `Actions::interactive()`. The shell still builds its Chat and binds its journal recorder as today, until 49, and its tool servers still start in the background as today, until 36. The shell behaves as before.

## Why

The shell's first migrate step of R9, and its side of R10. Spec: engine-session-and-turn R9, R10, SC1, SC3, SC4, R21; Design, "Session assembly" and "What the client and the owner thread share"; D33, D34, D44.

## Interfaces

Consumes (exists at this ticket's base):
- A Session assembly function in `crates/ryuzi-engine/src/application/` (from 33)
- The launch inputs for tool servers, Provider access and the opened journal, and the opened Session that owns the Chat and the journal recorder (from 34)
- The client capabilities and the one call that sets them with the Session's entrypoint on `Actions` (from 32)
- The shell's trust question, project-server question and Transfer dialog, and its journal opening through `session::try_open_in` with `Opener::Shell` (existing).
- The engine's `Opener`, `Reopen`, `SavedMode` and `is_uuid` (existing, in `crates/ryuzi-engine/src/application/session.rs` and `crates/ryuzi-engine/src/domain/journal.rs`).
- The shell's saved-mode and bypass rules in `shell_permissions`, `shell_policy` and `resumed_mode`, and the picker path `resume_selected`, which calls `shell_permissions` with `ModeOpening::Picker` and then `Conversation::resume_session` (existing).
Produces (exact, because 49, 36, 37 and 41 build on it):
- The shell opens its Session through the assembly with the shell entrypoint and all four client capabilities.
- The shell sets the two launch inputs of 34 for the Turn driver: the counting of saved tool-server results off, the prompt's mode record on.
- Through the Session, the shell reaches the same locked Actions it shares today as `SharedActions`, for every call it makes outside a Turn; where it uses `try_lock` today, it still does (D33).
- One engine function builds a Session's Policy and Places. Its inputs are the launch inputs, the settings sources, the saved mode of a reopened journal, and how the Session opens: at launch, with the entrypoint and the kind of reopen, or from the `/resume` picker. It takes the engine's own `Opener` and `Reopen` of `crates/ryuzi-engine/src/application/session.rs`, which `apps/cli` re-exports, and the engine's `SavedMode` and `is_uuid`. It holds the saved-mode and bypass rules that `resumed_mode` and `shell_policy` hold today. The assembly calls it for both clients; for print mode it gives what 33 gives.
- With the Session, the assembly hands the shell the instruction context and the instruction sources. The shell passes them to `chat.set_context` and `memory::Memory::new` where it does today.
- A Session call for a Session reopened from the `/resume` picker. It re-reads the settings, builds the Policy and Places through the same function with the picker opening and the reopened journal's saved mode, and sets them on the shared Actions, as `Conversation::resume_session` does today through `restore_permissions` and `set_shell_mode`. It is a Session call, not a free function, because it changes the Session's shared Actions.
- Until 49 the shell passes no Provider access and no journal to the assembly. It keeps the Chat it builds in the shell arm of `apps/cli/src/main.rs` and binds its recorder as today.

## Acceptance criteria

- [ ] AC1 Given a launch of the shell, when the Session opens, then the assembly built its Places, Policy, Actions, hooks and agents. A search of the production code of `apps/cli/src` finds none of `Actions::new`, `Policy::new`, `Places::of_launch`, `enable_agents` and `.interactive()` on `Actions`. Verify: the search, with its output in the pull request.
- [ ] AC2 Given the assembly with the shell's inputs and all four capabilities, when the offered tools are listed and a Bash call's policy verdict asks, then AskUserQuestion, EnterPlanMode and ExitPlanMode are offered and the call becomes a permission question. The Session holds the counting of saved tool-server results off and the prompt's mode record on. Verify: a new unit test at the assembly function.
- [ ] AC3 Given a Session saved in each case the shell's tests cover today (among them a mode set by a question switch, a saved bypass mode, and a bypass that the settings now disable), when the user reopens it from the `/resume` picker, then the Session call leaves the shared Actions with the mode, the bypass availability and the Places that `shell_permissions` with `ModeOpening::Picker` gave for the same Session before this ticket. Verify: a new unit test of the Session call, with the expected values taken from `shell_permissions` at this ticket's base.
- [ ] AC4 Given the shell's picker path after this ticket, then `resume_selected` reaches the Policy and Places through the Session call, and no shell code builds them itself. Verify: the search of AC1, and a review of the diff of `resume_selected` and `resume_session`.

## Test seam

The assembly function and the picker's Session call as units with the shell's inputs. The shell's in-crate tests and the terminal tests of the ticket command guard the behaviour (SC1). Tests whose setup builds an `Arc<Mutex<Actions>>` for `Conversation::with_actions` may build it through the Session API instead (D31); the pull request names each one.

The tests that call `shell_permissions` and `shell_policy` today (in `apps/cli/src/adapters/input/tui/tests.rs` and `apps/cli/src/adapters/input/tui/tests/default_footer.rs`) are not among the setups SC1 lets step 3 change. They keep their setup and pass unchanged: `shell_permissions`, `shell_policy` and `resumed_mode` stay in the shell as its mapping from `ModeOpening` onto the engine function, without calling `Policy::new` or `Places::of_launch`. After this ticket their only callers are tests, because `shell_actions` and `resume_selected` call the engine instead. Under `cargo clippy --all-targets -- -D warnings` an unused item of the non-test build fails the lane, so each of them that has no production caller carries `#[cfg_attr(not(test), allow(dead_code))]`, the pattern at crates/ryuzi-engine/src/adapters/output/mcp.rs:108. `shell_actions` may stay the same way as a shim over the assembly, or be replaced in its test callers by the Session API (D31).

Guards: the existing shell tests of the Transfer dialog pass unchanged, and the dialog is asked at the same point as at this ticket's base: after the Actions are assembled and before the transcript opens. This ticket does not move it. Whether it can come before the assembly builds the Chat is settled in 49. Run `terminal_sessions` and `terminal_access` once before review (they reopen Sessions and set modes); the pull request says so.

## Edge cases to pin

- The trust question and the project-server question are still asked before the assembly, and declining them ends the launch as today.
- The shell's hooks are read with `Commands::for_shell`, derived from the shell entrypoint, and give no withheld-hook counts (D43).
- A picker selection whose Transfer dialog the user declines leaves the Session's mode and Places as they were.
- A launch with `--dangerously-skip-permissions` keeps its mode when a Session is reopened from the picker, as `resumed_mode` returns it today.
- If `shell_permissions` or `shell_policy` cannot stay as a mapping without a change to the setup of their test callers, stop and report: SC1 does not list that setup, so it is a question for the spec's owner.

## Scope

Owns: engine/session-assembly, shell/launch.
Touches shared: the shell's dialogs and Shell implementation modules from the split of `tui.rs` (27, 28), for `resume_selected`; the module from the split of `conversation.rs` that holds `resume_session`.
Out of scope: the shell's Chat, Provider access and journal recorder (49); the background start of tool servers (36); removing the flag and moving its test callers (37); the drifts of plugin tool servers and plugin agents (43, 44).

## Hints (may be stale)

- `docs/specs/2026-12-18-engine-session-and-turn/research/shell.md`, section 1, compares the two assemblies.
- `shell_permissions`, `shell_policy`, `resumed_mode` and `ModeOpening` are in the shell's Session building, which moved out of `apps/cli/src/adapters/input/tui.rs` in 26. `ModeOpening::Launch` carries `Opener` and `cli::Reopen`. Both are engine types: `Opener` and `Reopen` are in `crates/ryuzi-engine/src/application/session.rs`, and `cli::Reopen` is a re-export of the second. The shell's `ModeOpening` maps onto the engine function's opening.
- The shell reads the instruction context, the attachments and the instruction sources from `instructions::session("interactive", ..)`, and enables the agents with that context, after it builds its Actions.
- `resume_selected` is a method of the Shell implementation (28). `Conversation::resume_session` calls `Actions::restore_permissions` and `set_shell_mode`.
- The saved mode of a reopened journal is `opened.reopened.saved_mode`.

## Open questions

None.
