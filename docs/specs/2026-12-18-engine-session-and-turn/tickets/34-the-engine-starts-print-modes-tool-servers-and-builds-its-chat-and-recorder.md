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

The assembly function also starts print mode's tool servers before it returns, builds the Chat from print mode's Provider access, and binds the journal recorder to the journal print mode opened. Print mode's code no longer calls `mcp::Client::start`, and `headless_chat` is gone. Print mode behaves as before. After this ticket, R9's case for print mode holds in full.

## Why

The second migrate step of R9 for print mode. Spec: engine-session-and-turn R9, SC1, SC3, SC4, R21; Design, "Session assembly" and "What the client and the owner thread share"; D33, D34, D44.

## Interfaces

Consumes (exists at this ticket's base):
- A Session assembly function in `crates/ryuzi-engine/src/application/` (from 33)
- Print mode's opened journal, from `print::Launch::new` for `-c` and `--resume` and from `session::open` otherwise (existing).
Produces (exact, because 35, 49, 36 and 41 build on it):
- More launch inputs:
  - the tool servers given on the command line, and the project servers the client has already approved
  - how tool servers start, blocking before the function returns or in the background
  - whether the tool servers of installed plugins start
  - Provider access, that is the credential store and the chosen Model or Combo
  - the journal the client has already opened, or none
- Two launch inputs stored on the Session for the Turn driver: whether saved tool-server results are counted, and whether the prompt record carries the permission mode. Print mode sets the first on and the second off. Until 41 nothing in the engine reads them; print mode's own loop keeps counting and keeps the mode out of its prompt records, as today.
- With a blocking start, the function returns the withheld and failed tool-server notices among its notices, as values in the form 33 gives notices, in today's order.
- The opened Session owns the Chat and the journal recorder. The recorder stays behind its own lock, and the Chat stays on the client's thread (D33).

## Acceptance criteria

- [ ] AC1 Given print mode with a tool server given by `--mcp-config`, when the Session opens, then the assembly started the server before it returned, and the server's tools are offered in the first request. A search of the production code of `apps/cli/src` finds no `mcp::Client::start`. Verify: the search; `apps/cli/tests/mcp_http.rs` and the print tests pass unchanged.
- [ ] AC2 Given print mode with `-p hello`, when the Session opens, then its Chat and its journal recorder come from the assembly, and `headless_chat` no longer exists in `apps/cli/src/main.rs`. Verify: the search and a review of the print arm; `apps/cli/tests/print.rs` and `apps/cli/tests/sessions.rs` pass unchanged.
- [ ] AC3 Given an untrusted Workspace with project servers, when print mode opens its Session, then the assembly returns the withheld-server notice as a value with the number of servers, and print mode words it and writes it with the same text and at the same position as before. Verify: a new unit test of the returned notice values; the existing print test of withheld project servers passes unchanged.
- [ ] AC4 Given print mode's launch inputs, when the Session opens, then it holds the counting of saved tool-server results on and the prompt's mode record off. Verify: a new unit test at the assembly function.

## Test seam

The assembly function as a unit for the returned notices. Print mode's integration tests and `apps/cli/tests/mcp_http.rs` guard the behaviour, names and assertions unchanged (SC1). The refusals print mode makes today while it chooses the Model (an unknown Combo, `--betas` without an Anthropic Model, `--account` with a Combo, an effort the Model lacks) keep their messages and exit codes; their existing tests guard them.

## Edge cases to pin

- A recorded route that is no longer available makes print mode take the launch default, as today.
- A failed journal opening stays the client's error path, with the same message and exit code (D44).

## Scope

Owns: engine/session-assembly, print/launch.
Touches shared: `apps/cli/src/main.rs` and `apps/cli/src/adapters/input/print.rs`, which 35 does not change and 40 to 42 change later.
Out of scope: the shell (35, 36); the drift of plugin tool servers in the shell (43); the Turn (38 onward).

## Hints (may be stale)

- `docs/specs/2026-12-18-engine-session-and-turn/research/print.md`: the print arm's order of settings, plugins, hooks, tool servers, Chat and `Configured`.
- `mcp::Client::start` and `mcp::Startup::begin` are in `crates/ryuzi-engine/src/adapters/output/mcp.rs`; the port that starts tool servers wraps them.
- Credentials stay in adapters: the assembly takes the credential store through the existing `CredentialStore` port of `crates/ryuzi-engine/src/application/chat.rs`.

## Open questions

None.
