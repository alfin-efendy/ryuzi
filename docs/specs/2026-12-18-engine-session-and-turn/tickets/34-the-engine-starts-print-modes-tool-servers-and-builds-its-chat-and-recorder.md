---
id: engine-session-and-turn/34
type: task
title: "The engine starts print mode's tool servers and builds its Chat and recorder"
status: ready-for-agent
blocked_by: [33]
covers: [R9, SC1, SC3, SC4, R21]
areas: [engine/session-assembly, print/launch]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: The engine starts print mode's tool servers and builds its Chat and recorder

## Outcome

The assembly function also starts print mode's tool servers before it returns and builds the Chat from the Provider objects and the credential store that print mode supplies. The Session binds its journal recorder to print mode's journal through one Session step. Print mode opens the journal of a new Session only after it holds the Chat, because the journal's recipient comes from the Chat, so the journal cannot be an input of the assembly in that case. Print mode's code no longer calls `mcp::Client::start` and no longer builds a `Chat`. Print mode behaves as before. After this ticket, R9's case for print mode holds in full.

## Why

The second migrate step of R9 for print mode. Spec: engine-session-and-turn R9, SC1, SC3, SC4, R21; Design, "Session assembly" and "What the client and the owner thread share"; D33, D34, D44.

## Interfaces

Consumes (exists at this ticket's base):
- A Session assembly function in `crates/ryuzi-engine/src/application/` (from 33)
- Print mode's journal opening (existing). `print::Launch::new` opens the journal before the Chat exists for `-c` and `--resume` only. Otherwise `print::run` opens it with `session::open` after the Chat exists, with the recipient that `session::recipient` takes from the Chat. It then runs `protect`, `bind_recipient`, `keep_tool_results_in` and `set_session` on the opened journal.
- The Provider objects, the credential store and the environment keys that `headless_chat` in `apps/cli/src/main.rs` builds with `Protected`, `Memory` and the `Revoking` store (existing).
Produces (exact, because 35, 49, 36 and 41 build on it):
- More launch inputs:
  - the tool servers: the user, project and local scopes, the servers given on the command line, the servers of installed plugins, `--strict-mcp-config`, the names the settings disable, and the Workspace's trust. The assembly withholds the project servers of an untrusted Workspace and returns the notice. The shell passes only the project servers it has approved, with trust.
  - how tool servers start, blocking before the function returns or in the background
  - whether the tool servers of installed plugins start
  - Provider access, built by the client as the composition root (ADR 0074): the Provider objects, the credential store and the environment keys that `headless_chat` builds for the requested Provider and the `--account` label, without the `Chat`. The assembly builds the `Chat` from them, as `headless_chat` does today: `Chat::new`, the Anthropic fetch Model, `use_environment` for each key, and `login_all` unless the route is a Combo.
  - the journal the client has already opened, or none. Print mode passes the journal of `-c` or `--resume` and none otherwise.
- Two launch inputs stored on the Session for the Turn driver: whether saved tool-server results are counted, and whether the prompt record carries the permission mode. Print mode sets the first on and the second off. Until 41 nothing in the engine reads them; print mode's own loop keeps counting and keeps the mode out of its prompt records, as today.
- With a blocking start, the function returns the withheld and failed tool-server notices among its notices, as values in the form 33 gives notices, in today's order.
- The opened Session owns the Chat and the journal recorder. The recorder stays behind its own lock, and the Chat stays on the client's thread (D33). With no journal given, the Session has no recorder until the step below binds one.
- One Session step that binds the recorder, which print mode calls once after it holds its opened journal. It runs what `print::run` runs today after the opening: `protect` with the Chat's credential mask, `bind_recipient` when the launch persists, `keep_tool_results_in` and `set_session`. For `-c` and `--resume` the assembly already holds the journal. For a new Session the step takes the journal the client opened after it held the Chat.
- One Session step that replaces the Session's Chat with one built from other Provider access. Print mode calls it at most once, for a recorded route that is no longer available. It starts no tool server again.
- What stays in print mode, on the Session's Chat on the client's thread: the choice of the requested Provider from the route, the stale-route retry, `select_combo`, `choose_headless`, the effort and `--betas` refusals, `key_source` and `session::recipient`.

## Acceptance criteria

- [ ] AC1 Given print mode with a tool server given by `--mcp-config`, when the Session opens, then the assembly started the server before it returned, and the server's tools are offered in the first request. A search of the production code of `apps/cli/src` finds no `mcp::Client::start`. Verify: the search; `apps/cli/tests/mcp_http.rs` and the print tests pass unchanged.
- [ ] AC2 Given print mode with `-p hello`, when the Session opens, then its Chat comes from the assembly and its journal recorder from the binding step. A search of the production code of `apps/cli/src/adapters/input/print.rs` and of the function in `apps/cli/src/main.rs` that gives print mode its Provider access finds no `Chat::new`, and no function named `headless_chat` builds a `Chat`. Verify: the search and a review of the print arm; `apps/cli/tests/print.rs` and `apps/cli/tests/sessions.rs` pass unchanged.
- [ ] AC3 Given an untrusted Workspace with project servers, when print mode opens its Session, then the assembly returns the withheld-server notice as a value with the number of servers, and print mode words it and writes it with the same text and at the same position as before. Verify: a new unit test of the returned notice values; the existing print test of withheld project servers passes unchanged.
- [ ] AC4 Given print mode's launch inputs, when the Session opens, then it holds the counting of saved tool-server results on and the prompt's mode record off. Verify: a new unit test at the assembly function.
- [ ] AC5 Given a Session assembled with no journal and a journal that the client then opens with the Chat's recipient, when the binding step runs with `persist` on, then the recorder masks the Chat's credentials, binds that recipient, and the Actions keep their tool results in the Session's folder. With `persist` off no recipient is bound. Verify: a new unit test of the step with a recording journal.
- [ ] AC6 Given a Session whose Chat lacks the recorded route, when print mode calls the replacing step with other Provider access, then the Session's Chat is the one built from it and no tool server is started again. Verify: a new unit test of the step with a counting tool-server port.

## Test seam

The assembly function as a unit for the returned notices, and the binding step and the replacing step as units with fake ports. Print mode's integration tests and `apps/cli/tests/mcp_http.rs` guard the behaviour, names and assertions unchanged (SC1). The refusals print mode makes today while it chooses the Model (an unknown Combo, `--betas` without an Anthropic Model, `--account` with a Combo, an effort the Model lacks) keep their messages and exit codes; their existing tests guard them.

## Edge cases to pin

- A recorded route that is no longer available makes print mode take the launch default, as today: print mode builds the Provider access again for the new request and calls the replacing step once.
- A failed journal opening stays the client's error path, with the same message and exit code (D44).

## Scope

Owns: engine/session-assembly, print/launch.
Touches shared: `apps/cli/src/main.rs` and `apps/cli/src/adapters/input/print.rs`, which 35 does not change and 40 to 42 change later.
Out of scope: the shell (35, 36); the drift of plugin tool servers in the shell (43); the Turn (38 onward).

## Hints (may be stale)

- `docs/specs/2026-12-18-engine-session-and-turn/research/print.md`: the print arm's order of settings, plugins, hooks, tool servers, Chat and `Configured`.
- `mcp::Client::start` and `mcp::Startup::begin` are in `crates/ryuzi-engine/src/adapters/output/mcp.rs`; the port that starts tool servers wraps them.
- Credentials stay in adapters: the assembly takes the credential store through the existing `CredentialStore` port of `crates/ryuzi-engine/src/application/chat.rs`. `Protected` and `Memory` stay in `apps/cli`, because `crates/ryuzi-engine/src/application/` imports no adapter (ADR 0074).
- The order in `apps/cli/src/main.rs` is: tool servers, then the loop that builds the Chat for the requested Provider and checks `recorded_available`, then the refusals, then `chat.offer(&actions)`.

## Open questions

None.
