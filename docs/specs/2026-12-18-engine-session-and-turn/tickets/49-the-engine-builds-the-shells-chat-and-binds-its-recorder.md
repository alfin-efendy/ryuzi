---
id: engine-session-and-turn/49
type: task
title: "The engine builds the shell's Chat and binds its recorder"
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

# 49: The engine builds the shell's Chat and binds its recorder

## Outcome

The assembly builds the shell's Chat from the shell's Provider access and binds its journal recorder to the journal the shell opened, as 34 does for print mode. The shell arm of `apps/cli/src/main.rs` no longer builds the Chat. The Model picker, effort, `login_all`, `/connect`, the approval of an environment key, Combos and accounts work on the Session's Chat, on the client's thread, as before. The shell behaves as before. After this ticket, R9's case for the shell holds except for the background start of tool servers (36).

## Why

The shell's second migrate step of R9. It is split from 35 because the shell's Provider access has inputs print mode does not have. Spec: engine-session-and-turn R9, SC1, SC4, R21; Design, "Session assembly" and "What the client and the owner thread share"; D33, D44.

## Interfaces

Consumes (exists at this ticket's base):
- More launch inputs, among them Provider access, that is the credential store and the chosen Model or Combo, and the journal the client has already opened, or none (from 34)
- The opened Session owns the Chat and the journal recorder. The recorder stays behind its own lock, and the Chat stays on the client's thread (D33). (from 34)
- The shell opens its Session through the assembly with the shell entrypoint and all four client capabilities (from 35)
- The shell's Chat building in the shell arm of `apps/cli/src/main.rs`, and its journal opening through `session::try_open_in` with `Opener::Shell` (existing).
Produces (exact, because 36 builds on it):
- Launch inputs for the shell's Provider access, beside those of 34. The client builds the adapter objects, as the composition root, and the assembly builds the Chat from them:
  - the Provider set, each Provider with the user's effort
  - the credential store that revokes a sign-in at logout, over the protected store
  - the environment keys that wait for the user's approval before the Chat uses them
  - the Model options the shell's pickers read today: the effort, the `--model` option and the `ANTHROPIC_MODEL` value
- The shell's Session owns its Chat and its journal recorder, as print mode's does.

## Acceptance criteria

- [ ] AC1 Given the shell's Transfer dialog, at launch and from `/resume`, when this ticket starts, then before any code changes the builder records in the pull request where the dialog reads the Chat (`transfer_target`, `protect_transfer`, `restore_journal`) and whether it can still run before the assembly builds the Chat. Verify: the note is in the pull request, ahead of the first code commit.
- [ ] AC2 Given a shell launch, when the Session opens, then its Chat and its journal recorder come from the assembly. A search of the production code of `apps/cli/src` finds no `Chat::new`. Verify: the search, with its output in the pull request.
- [ ] AC3 Given `ANTHROPIC_API_KEY` set and no saved sign-in, when the shell's Session opens, then the assembly's Chat holds the key as one that waits for the user's approval and sends nothing with it before the approval. Verify: a new unit test at the assembly function with a recording credential store.
- [ ] AC4 Given a launch with `--model` naming a Combo, and separately one naming a Model with an account, when the Session opens, then the assembly's Chat selects the same Combo, Model and account that the shell selected at this ticket's base. Verify: a new unit test at the assembly function, with the expected values taken from the shell at this ticket's base.

## Test seam

The assembly function as a unit with the shell's Provider access. The shell's in-crate tests guard the Model picker, effort, `/connect`, the key approval and the Combos, names and assertions unchanged (SC1). Run `terminal_model` and `terminal_openai` once before review, because they drive the Model choice and the sign-in screens; the pull request says so.

## Edge cases to pin

- If AC1 finds that the Transfer dialog cannot run without a Chat before the assembly builds it, stop after AC1 and change no code. The spec settles a reopen before the assembly (D44), so this is a question for the spec's owner, not a choice for this ticket.
- The Chat stays on the client's thread (D33); `login_all` and `/connect` use the Session's Chat there.
- A failed journal opening stays the client's error path, with the same message and exit code (D44).

## Scope

Owns: engine/session-assembly, shell/launch.
Touches shared: the shell arm of `apps/cli/src/main.rs`.
Out of scope: the background start of tool servers (36); removing the flag (37); a reopen on another Provider, which the shell still settles before the assembly (spec, Out of scope).

## Hints (may be stale)

- The shell arm of `apps/cli/src/main.rs` builds the Providers with `catalog::Effort::user()`, the store with `enrollment::Revoking::new(Protected::open())`, the environment keys with `environment_key`, the `Chat` with `with_anthropic_fetch_model`, and `tui::Models`, then hands them to `tui::run` in `tui::Launched`.
- The Transfer dialog reads the Chat through `Conversation::transfer_target`; `open_journal` calls `protect_transfer` and `restore_journal`.

## Open questions

None.
