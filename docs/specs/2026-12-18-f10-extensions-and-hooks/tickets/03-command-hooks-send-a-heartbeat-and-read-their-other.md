---
id: f10-extensions-and-hooks/03
type: story
title: "Command hooks send a heartbeat and read their other keys"
status: ready-for-agent
blocked_by: []
covers: [R2, R25]
areas: [hooks/command-runner]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 03: Command hooks send a heartbeat and read their other keys

## Outcome

A command hook sends the heartbeat while it runs, keeps the ten-minute default timeout under a test, and reads the keys `async`, `asyncRewake`, `once`, `if`, `shell`, `statusMessage` and `onFailure`. Demo path: run a hook with `once` true twice in one Session and read the hook log.

## Why

`CLAUDE_CODE_HOOK_HEARTBEAT_INTERVAL_MS` has no counterpart, the default timeout is pinned only by an ignored test, and the command keys beyond `command`, `args` and `timeout` are not read. Spec: f10-extensions-and-hooks R2, R25.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for a command hook's heartbeat and its `async`, `asyncRewake`, `once`, `if`, `shell`, `statusMessage` and `onFailure` keys is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a hook that sleeps past the heartbeat interval, when `CLAUDE_CODE_HOOK_HEARTBEAT_INTERVAL_MS` is set, then the heartbeat is sent at that interval as recorded. Verify: a test at AS1 compares the recorded heartbeat.
- [ ] AC3 Given a hook without a `timeout`, then its default is 600 seconds. Verify: the ignored test `apps/cli/tests/print/hooks.rs::print_hook_default_timeout` runs without `#[ignore]`, or an equivalent test with a controllable clock.
- [ ] AC4 Given a hook with `async`, `asyncRewake`, `once`, `if`, `shell`, `statusMessage` or `onFailure`, then it behaves as each recording shows. Verify: a test at AS1 per key compares the fixtures.
- [ ] AC5 The ledger rows of R2, R25 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the hook log, its stdin and the requests.

## Scope

Owns: hooks/command-runner.
Touches shared: none.
Out of scope: The JSON a hook prints (04), and the interactive shell (16).

## Open questions

None.
