---
id: engine-session-and-turn/43
type: story
title: "The shell starts the tool servers of installed plugins"
status: ready-for-agent
blocked_by: [42]
covers: [R14, SC1, SC2, SC4, R21, R22]
areas: [engine/session-assembly, shell/launch]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: The shell starts the tool servers of installed plugins

## Outcome

When an installed plugin declares a tool server, the shell starts it in the background with its other tool servers, as print mode does, provided the comparator's shell does the same. The launch input that kept plugin tool servers out of the shell is gone. Demo path: in a scratch profile, install a plugin that declares a stdio tool server, launch the shell, wait for the startup, and send a prompt; the request offers the server's tools, and the `/mcp` panel lists the server.

## Why

The first drift of the spec's table: print mode starts plugin tool servers and the shell never does. Spec: engine-session-and-turn R14, SC1, SC2, SC4, R21, R22; D9, D14, D36.

## Interfaces

Consumes (exists at this ticket's base):
- With a background start, the Session gives the client a startup to poll, and one Session step for the client to call when the startup completes (from 36)
- Both clients open their Session through the assembly and drive every Turn through the Session handle (from 42)
Produces (exact, because 44 and 48 build on it):
- The assembly starts the tool servers of installed plugins for both clients; the launch input for plugin tool servers no longer exists.

## Acceptance criteria

- [ ] AC1 Given the comparator, when this ticket starts, then its behaviour is recorded before any code changes, by the procedure of the epic's Binding constraints: the reference build's shell, driven with `tools/conpty-capture`, with one installed plugin that declares a stdio tool server and `tools/mock-provider` as the Provider. The record is a fixture under `tests/fixtures/extensions/<name>.json`. Verify: the fixture is in the first commit of the pull request, before any code change.
- [ ] AC2 Given a trusted Workspace and an installed plugin that declares a tool server, when the shell's startup completes, then the server is started and its tools are offered in the next request, as the fixture records. Verify: a new shell test that replays the fixture.
- [ ] AC3 Given the assembly after this ticket, then it has no input that turns plugin tool servers off, and both clients start them. Verify: a review of the assembly's inputs; print mode's plugin tests pass unchanged.

## Test seam

A shell test at the highest seam that shows the behaviour: an in-crate shell test, or a pseudo-console test in a `terminal_*` target, replaying the fixture. The existing tests guard the rest (SC1). This drift fix is a chain of its own, which this ticket ends, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds this ticket before main fast-forwards to it (SC2, R22).

## Edge cases to pin

- An untrusted Workspace does not start the servers of a plugin that only its own settings enable (ADR 0052), as print mode does today.
- If the fixture shows that the comparator's shell does not start plugin tool servers, stop after AC1: keep the fixture, change no code, and report. The spec's owner then withdraws R14 with that reason.
- If no evidence can be recorded, stop before any code change and report what blocked the measurement; R14 stays open.

## Scope

Owns: engine/session-assembly, shell/launch.
Touches shared: the assembly's launch inputs, which 44 changes next.
Out of scope: plugin agents in print mode (44); what the Model is told about servers that need a sign-in (48).

## Hints (may be stale)

- Print mode reads plugin servers with `plugins::mcp_servers` from `crates/ryuzi-engine/src/adapters/output/plugins.rs`.
- The shell's pseudo-console helpers are in `apps/cli/tests/common/shell.rs`; the plugin terminal tests are `apps/cli/tests/terminal_plugins.rs` and `apps/cli/tests/terminal_plugin_panel.rs`, both in the ticket test command.

## Open questions

None.
