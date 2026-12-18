---
id: engine-session-and-turn/49
type: task
title: "The engine builds the shell's Chat and selects its Model"
status: ready-for-agent
blocked_by: [35]
covers: [R9, SC1, SC4, R21]
areas: [engine/session-assembly, shell/launch]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 49: The engine builds the shell's Chat and selects its Model

## Outcome

An engine step builds the shell's Chat from the shell's Provider access before the launch dialogs, with no environment key applied and no sign-in run. The client applies an approved key, runs `login_all` and the launch picker on that Chat, as today. The assembly then takes the Chat with the launch's Model options and the reopened journal, makes the selection `launched` makes today, and the Session holds the Chat (D52). The shell arm of `apps/cli/src/main.rs` no longer builds the Chat. The Model picker, effort, `login_all`, `/connect`, the approval of an environment key, Combos and accounts work on the Session's Chat, on the client's thread, as before. The shell behaves as before, and the order of its launch does not change. After this ticket, R9's case for the shell holds except for the background start of tool servers (36).

The Transfer dialog reads the Chat's selected Model or Combo (`transfer_target` calls `Chat::initial_combo_provider` and `Chat::active`), so it is asked after the assembly returns the Session's Chat, as it is asked today after `conversation(...)` builds the Chat. The client binds the journal recorder after the dialog, as `open_launch` does today: the history is restored into the Chat (`restore_journal`, `protect_transfer`), `install_recorder` binds the recorder, and the first prompt is sent only then.

## Why

The shell's second migrate step of R9. It is split from 35 because the shell's Provider access has inputs print mode does not have. Spec: engine-session-and-turn R9, SC1, SC4, R21; Design, "Session assembly" and "What the client and the owner thread share"; D33, D44.

## Interfaces

Consumes (exists at this ticket's base):
- More launch inputs, among them Provider access, that is the credential store and the chosen Model or Combo, and the journal the client has already opened, or none (from 34)
- The opened Session owns the Chat and the journal recorder. The recorder stays behind its own lock, and the Chat stays on the client's thread (D33). (from 34)
- The shell opens its Session through the assembly with the shell entrypoint and all four client capabilities (from 35)
- The shell's Chat building in the shell arm of `apps/cli/src/main.rs`, and its journal opening through `session::try_open_in` with `Opener::Shell` (existing).
Produces (exact, because 36 builds on it):
- An engine step that builds the shell's Chat from the adapter objects the client builds, as the composition root, before the launch dialogs:
  - the Provider set, each Provider with the user's effort
  - the credential store that revokes a sign-in at logout, over the protected store
  - It applies no environment key and runs no sign-in. The client applies an approved key with `Chat::use_environment`, as `use_key` in `apps/cli/src/adapters/input/tui/building.rs` does today, and runs `login_all` and the launch picker on that Chat, as `session` there does today.
- Launch inputs for the selection, beside those of 34: the Chat from that step, after the keys and the sign-in, and the Model options the shell's pickers read today: the effort, the `--model` option and the `ANTHROPIC_MODEL` value. The assembly makes the selection that `launched` in `apps/cli/src/adapters/input/tui/building.rs` makes today, with the one resolver (ADR 0036), on the reopened journal's recorded route.
- The shell's Session owns its Chat. The client binds the journal recorder after the Transfer dialog, as `open_launch` does today (D52).

## Acceptance criteria

- [ ] AC1 Given a launch that reopens a Session whose history was last sent to another Provider than the one the launch selects, when the assembly returns, then the Session's Chat has the launch's Model or Combo selected and holds no history, no request was sent, and nothing appended a record to the journal. The Transfer dialog is then asked on that Chat. After the answer `Proceed`, `open_launch` restores the history. After `End` or `Erase`, the Session is dropped with nothing sent and nothing recorded. Verify: a new unit test at the assembly function with a reopened journal of another Provider; the existing Transfer dialog tests in `apps/cli/src/adapters/input/tui/tests.rs` pass unchanged.
- [ ] AC2 Given a shell launch, when the Session opens, then its Chat and its journal recorder come from the assembly. A search of the production code of `apps/cli/src` finds `Chat::new` only in `access_chat` in `apps/cli/src/main.rs`, the chat that `auth status` and `auth logout` read, and in no code of the shell's launch. Verify: the search, with its output in the pull request. Production code leaves out files named `tests.rs`, folders named `tests`, and `#[cfg(test)]` items, as SC3 says.
- [ ] AC3 Given `ANTHROPIC_API_KEY` set and no saved sign-in, when the engine's Chat step returns, then the Chat holds no credential for Anthropic. After the client applies the key with `Chat::use_environment`, the Chat holds it, and a `--model` or recorded route that needs that Provider is selected by the assembly as at this ticket's base. Verify: a new unit test at the Chat step and the assembly function with a recording credential store.
- [ ] AC4 Given a launch with `--model` naming a Combo, and separately one naming a Model with an account, when the Session opens, then the assembly's Chat selects the same Combo, Model and account that the shell selected at this ticket's base. Verify: a new unit test at the assembly function, with the expected values taken from the shell at this ticket's base before the code changes.
- [ ] AC5 Given a `--model` option that names no Model, or that the resolver refuses, when the Session opens, then the assembly returns the Session with no Model selected and the refusal as a value, and the shell still opens and shows the refusal as `launched` shows it today (`with_launch_error`). Verify: a new unit test at the assembly function; the existing shell tests of a refused launch Model pass unchanged.

## Test seam

The assembly function as a unit with the shell's Provider access. The shell's in-crate tests guard the Model picker, effort, `/connect`, the key approval and the Combos, names and assertions unchanged (SC1). Run `terminal_model` and `terminal_openai` once before review, because they drive the Model choice and the sign-in screens; the pull request says so.

## Edge cases to pin

- The assembly restores no history, appends no record and sends no request before the Transfer dialog is answered (AC1). The client binds the recorder after the dialog, as `open_launch` does today (D52).
- A bare `--resume`: the launch picker gets the Chat from the engine's Chat step, after `login_all`, as today; the assembly runs after the pick.
- The Chat stays on the client's thread (D33); `login_all` and `/connect` use the Session's Chat there.
- A failed journal opening stays the client's error path, with the same message and exit code (D44).

## Scope

Owns: engine/session-assembly, shell/launch.
Touches shared: the shell arm of `apps/cli/src/main.rs`.
Out of scope: the background start of tool servers (36); removing the flag (37); a reopen on another Provider, which the shell still settles through the Transfer dialog before it restores the history (spec, Out of scope).

## Hints (may be stale)

- The shell arm of `apps/cli/src/main.rs` builds the Providers with `catalog::Effort::user()`, the store with `enrollment::Revoking::new(Protected::open())`, the environment keys with `environment_key`, the `Chat` with `with_anthropic_fetch_model`, and `tui::Models`, then hands them to `tui::run` in `tui::Launched`.
- `launched` in `apps/cli/src/adapters/input/tui/building.rs` makes the selection today. It reads a Combo through `crate::adapters::input::combos::resolve` and registers the public OpenCode Provider, both in `apps/cli`, which the engine cannot import. The client passes what the assembly needs of them as inputs.
- The Transfer dialog reads the Chat through `Conversation::transfer_target`; `open_journal` calls `protect_transfer`, `restore_journal` and then `install_recorder`, which binds the recorder to the Chat's recipient.

## Open questions

None.
