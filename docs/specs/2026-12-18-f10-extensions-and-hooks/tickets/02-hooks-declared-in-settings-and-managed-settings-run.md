---
id: f10-extensions-and-hooks/02
type: story
title: "Hooks declared in --settings and managed settings run"
status: ready-for-agent
blocked_by: []
covers: [R1]
areas: [hooks/sources]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: Hooks declared in --settings and managed settings run

## Outcome

A print run runs the hooks declared in the `--settings` source, in managed settings and in a plugin's Stop handlers, beside those of the user, project and local files. Demo path: run a print turn with a `--settings` file that declares a PreToolUse hook and read the hook log.

## Why

Hooks from `--settings` and managed settings do not run today, and a plugin's Stop handlers are not read. Spec: f10-extensions-and-hooks R1.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given a `--settings` file that declares a hook for an event Ryuzi runs, when a print run reaches that event, then the hook runs, as the reference runs it. Verify: a test at AS1 compares the hook's stdin and the request that follows.
- [ ] AC2 Given a hook in managed settings, when a print run reaches its event, then the hook runs. Verify: a test at AS1 with a managed settings file in a temporary profile.
- [ ] AC3 Given a plugin whose `hooks/hooks.json` declares Stop handlers, when a print turn ends a reply, then they run in order after the settings hooks. Verify: a test at AS5 with a versioned plugin folder.
- [ ] AC4 The test that pins the refusal of `--settings` hooks (`apps/cli/tests/print/hooks.rs::settings_option_is_unsupported_and_starts_no_hook`) is replaced by the cases above. Verify: the test is gone and `cargo test --test print` passes.
- [ ] AC5 The ledger row of R1 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS5 of the root spec: print runs with pipes, a fresh profile and a temporary plugin folder, observed through the hook's stdin and the next request.

## Scope

Owns: hooks/sources.
Touches shared: none.
Out of scope: Hooks that run in the interactive shell (16), and the trust gate for a workspace's own hooks (`f09/R38`).

## Open questions

None.
