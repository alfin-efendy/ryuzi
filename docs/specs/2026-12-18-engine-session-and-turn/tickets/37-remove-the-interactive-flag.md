---
id: engine-session-and-turn/37
type: task
title: "Remove the interactive flag"
status: ready-for-agent
blocked_by: [36]
covers: [R10, SC1, SC2, SC4, R21, R22]
areas: [engine/tools, engine/client-capabilities, shell/tests]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: Remove the interactive flag

## Outcome

`Actions::interactive()` and the flag behind it no longer exist. The client capabilities and the entrypoint decide every use the flag decided. Each test that built its `Actions` with `.interactive()` builds the same piece through the Session API or through a test-only helper that declares all four capabilities with the shell entrypoint (D31). Test names and assertions stay unchanged. This ticket ends step 3, and its landing follows the gate queue.

## Why

The contract step of R10: the declaration replaces the flag. Spec: engine-session-and-turn R10, SC1, SC2, SC4, R21, R22; D31.

## Interfaces

Consumes (exists at this ticket's base):
- The one call that sets the client capabilities and the Session's entrypoint on `Actions` (from 32)
- The shell opens its Session through the assembly with the shell entrypoint and all four client capabilities (from 35)
Produces (exact, because 38 builds on it):
- `Actions` without the interactive flag: the client capabilities and the Session's entrypoint are its only inputs for these decisions.

## Acceptance criteria

- [ ] AC1 Given the code after this ticket, when it is searched, then no method `interactive` exists on `Actions`, no field holds the flag, and no call of `.interactive()` on `Actions` remains in `crates/` or `apps/`. Verify: the search, and the workspace builds.
- [ ] AC2 Given each test whose setup called `.interactive()`, then it keeps its name and its assertions, and the pull request names it with the piece its setup now builds. Verify: a review of the diff of the test files against that list.

## Test seam

The existing tests guard the behaviour (SC1); the ticket test command passes after the merge. This ticket ends the chain of step 3, and its landing follows the gate queue. After its merge, the run keeps building on the integration branch. The gate's five lanes and `make docs-check` pass on a candidate that holds this ticket before main fast-forwards to it (SC2, R22). Earlier tickets of step 3 may already have landed, because each keeps every test green.

## Scope

Owns: engine/tools, engine/client-capabilities, shell/tests.
Touches shared: the test files Hints lists.
Out of scope: the Turn driver (38 onward); any change of behaviour.

## Hints (may be stale)

- Test callers of `.interactive()` at local main: about 24 in the inline tests of `crates/ryuzi-engine/src/application/tools.rs` (split by 01 to 05), 12 in `crates/ryuzi-engine/src/application/tools/plan.rs`, 2 in `crates/ryuzi-engine/src/application/tools/tests/bash_outside/measured.rs`, 9 in `apps/cli/src/adapters/input/tui/tests.rs`, and one each in `authorization.rs`, `combo_carry.rs`, `mcp_recordings.rs`, `permission_recordings.rs` and `subagent_recordings.rs` under `apps/cli/src/adapters/input/tui/tests/`.
- Other functions named `interactive` are unrelated and stay: `catalog::interactive` and `enrollment::interactive_login`.

## Open questions

None.
