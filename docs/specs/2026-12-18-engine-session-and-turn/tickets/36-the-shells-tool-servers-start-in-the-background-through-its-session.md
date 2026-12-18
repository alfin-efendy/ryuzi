---
id: engine-session-and-turn/36
type: task
title: "The shell's tool servers start in the background through its Session"
status: ready-for-agent
blocked_by: [49]
covers: [R9, SC1, SC3, SC4, R21]
areas: [engine/session-assembly, shell/conversation]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: The shell's tool servers start in the background through its Session

## Outcome

The shell asks the assembly for a background start of its tool servers. The Session gives the shell a startup to poll. When the startup completes, the shell calls one Session step, which sets the tool servers on the Actions and restores the tools of reopened records. The shell's production code no longer calls `mcp::Startup::begin`. The shell draws the withheld and failed server notices as transcript rows, as before, and behaves as before.

## Why

The last migrate step of R9: after it, both clients start their tool servers through the engine, each in the mode it asks for (D34). Spec: engine-session-and-turn R9, SC1, SC3, SC4, R21; Design, "Session assembly".

## Interfaces

Consumes (exists at this ticket's base):
- The launch input for how tool servers start, blocking before the function returns or in the background (from 34)
- The shell opens its Session through the assembly with the shell entrypoint and all four client capabilities (from 35)
- The shell's Session owns its Chat; the client binds the journal recorder after the Transfer dialog (from 49, D52)
Produces (exact, because 43 and 48 build on it):
- With a background start, the Session gives the client the startup that `mcp::Startup::begin` returns today, to poll, and the guard that stops the servers when it drops. The shell keeps the pending startup in `Conversation::mcp_startup` beside the reopened records, `Option<(mcp::Startup, Vec<Record>)>` today, so that `/resume`, `/clear` and rewind still replace those records while the startup is pending. The four tests in `apps/cli/src/adapters/input/tui/tests/mcp_recordings.rs` that assign `mcp_startup` keep their setup, so the field still accepts the `mcp::Startup` value they assign. How the Session API names that type without an `adapters::` path in `crates/ryuzi-engine/src/application/` (ADR 0074) is the builder's choice.
- One Session step for the client to call when the startup completes. It takes the polled client, its notices and the reopened records. It sets the client on the Actions, calls `restore_tools` with the records when there are any, and returns the notices the client shows. The shell reads `started_servers` from the client before the call, and builds its `/mcp` inventory from the Session's servers and places after it, as `Conversation::poll` does today.
- 48 extends the same step to refresh what the Model is told about servers that need a sign-in (R20).

## Acceptance criteria

- [ ] AC1 Given the production code of `apps/cli/src` after this ticket, when it is searched, then it holds no `mcp::Startup::begin`, and the shell's poll reaches the started tool servers only through the Session step. Verify: the search, with its output in the pull request, and a review of the poll's diff.
- [ ] AC2 Given a Session with one approved project tool server, when its background startup completes and the Session step is called, then the step sets the started server on the Actions, and the Actions offer its tools. Verify: a new unit test of the Session step.
- [ ] AC3 Given records of a tool server's calls passed to the Session step, when the startup completes, then the step restores those tools, as `restore_tools` does today. Given no records, it calls no restore. Verify: a new unit test of the Session step.
- [ ] AC4 Given a tool server that fails to start, when the startup completes, then the Session step returns the failure notice to the client. Verify: a new unit test of the Session step.

## Test seam

The Session step as a unit. Guards, which hold before and after this ticket: the shell's in-crate tool-server tests pass unchanged, among them the test of a failed server drawn as a transcript row with today's text, and the server's tools are offered in the next request (SC1). Run `apps/cli/tests/terminal_mcp.rs` once before review, because this ticket reroutes the shell's tool-server startup; the pull request says so. It runs again in the gate at the landing.

## Edge cases to pin

- A prompt submitted before the startup completes is sent at once, as today.
- Declining the project-server question leaves those servers out, as today; the question stays before the assembly (D34).
- A launch that declines the Transfer dialog starts no tool server, as today. Since D52 the assembly returns before the Transfer dialog, so the background start is a Session step the client calls after the dialog, where `mcp::Startup::begin` is called today.
- Resume from the picker, `/clear` and rewind while the startup is pending still replace the pending records (`reset_session`, the rewind branch and `resume_selected` write them today).
- The guard that stops the servers drops after the Actions, as `_shutdown` does today, so that the servers see an orderly end of input.

## Scope

Owns: engine/session-assembly, shell/conversation.
Touches shared: the shell's poll module from the split of `conversation.rs` (09).
Out of scope: plugin tool servers in the shell (43); what the Model is told about servers that need a sign-in (48).

## Hints (may be stale)

- The shell begins the startup in its Session building, after the screen opens, and polls the result in `Conversation::poll`, then calls `set_mcp` and `restore_tools` on the UI thread. The records the shell holds beside the startup are written in `Conversation::reset_session`, in the rewind branch of `Conversation` and in `resume_selected`.
- The shell's tool-server tests are in `apps/cli/src/adapters/input/tui/tests/mcp_recordings.rs` and `apps/cli/src/adapters/input/tui/tests/project_mcp.rs`.

## Open questions

None.
