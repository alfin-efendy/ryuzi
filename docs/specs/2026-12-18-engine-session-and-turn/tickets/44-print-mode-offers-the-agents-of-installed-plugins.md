---
id: engine-session-and-turn/44
type: story
title: "Print mode offers the agents of installed plugins"
status: ready-for-agent
blocked_by: [43]
covers: [R15, SC1, SC2, SC4, R21, R22]
areas: [engine/session-assembly, print/launch]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 44: Print mode offers the agents of installed plugins

## Outcome

When an installed plugin declares an agent, print mode offers it to the Model with the user's and the project's agents, as the shell does, provided the comparator's print mode does the same. The launch input that kept plugin agents out of print mode is gone. Demo path: in a scratch profile, install a plugin that declares an agent, run `ryuzi -p hello` against the mock Provider, and read the Agent tool's description in the recorded request; it names the plugin's agent.

## Why

The second drift of the spec's table: the shell adds plugin agents and print mode does not. Spec: engine-session-and-turn R15, SC1, SC2, SC4, R21, R22; D9, D15, D36.

## Interfaces

Consumes (exists at this ticket's base):
- The assembly starts the tool servers of installed plugins for both clients; the launch input for plugin tool servers no longer exists (from 43)
Produces (exact, because 50 builds on it):
- The assembly offers the agents of installed plugins for both clients; the launch input for plugin agents no longer exists.

## Acceptance criteria

- [ ] AC1 Given the comparator, when this ticket starts, then its behaviour is recorded before any code changes, by the procedure of the epic's Binding constraints: the reference build's print mode, run directly, with one installed plugin that declares an agent and `tools/mock-provider` as the Provider. The record is a fixture under `tests/fixtures/extensions/<name>.json`. Verify: the fixture is in the first commit of the pull request, before any code change.
- [ ] AC2 Given an installed plugin that declares an agent, when print mode sends its first request, then the Agent tool lists the plugin's agent as the fixture records. Verify: a new integration test in `apps/cli/tests/plugins.rs` that replays the fixture.
- [ ] AC3 Given the assembly after this ticket, then it has no input that turns plugin agents off, and both clients offer them. Verify: a review of the assembly's inputs; the shell's plugin tests pass unchanged.

## Test seam

An integration test of print mode in `apps/cli/tests/`, replaying the fixture. The existing tests guard the rest (SC1). This drift fix is a chain of its own, which this ticket ends, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds this ticket before main fast-forwards to it (SC2, R22).

## Edge cases to pin

- If the fixture shows that the comparator's print mode does not offer plugin agents, stop after AC1: keep the fixture, change no code, and report. The spec's owner then withdraws R15 with that reason.
- If no evidence can be recorded, stop before any code change and report what blocked the measurement; R15 stays open.

## Scope

Owns: engine/session-assembly, print/launch.
Touches shared: the assembly's launch inputs, which 50 changes next.
Out of scope: plugin tool servers (43); sub-agent turn limits (D19).

## Hints (may be stale)

- The shell adds plugin agents with the loaded plugins' `agents()`; print mode merges only `agents::user()` and `agents::project()`.

## Open questions

None.
