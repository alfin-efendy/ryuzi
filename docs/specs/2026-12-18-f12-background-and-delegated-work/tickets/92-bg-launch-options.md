---
id: f12-background-and-delegated-work/92
type: story
title: "Take launch options with --bg, and answer --help"
status: ready-for-agent
blocked_by: [16, 68]
covers: [R39, R43]
areas: [background-launch-options]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 92: Take launch options with --bg, and answer --help

## Outcome

`ryuzi --bg --model <model> "<prompt>"` starts a Session with that Model, and each background command explains itself with `--help`. Demo path: run `ryuzi --bg --model claude-sonnet-4-6 "Say hi."`, then `ryuzi logs --help`.

## Why

Ryuzi refuses `--bg` with nearly every option, although the agent view already gives the same options to its Sessions. `--help` of the background commands is refused too. Spec: f12-background-and-delegated-work R39 and R43.

## Interfaces

Consumes (exists at this ticket's base):
- The launch request (from 16).
- The options a Session of the agent view gets and its job keeps (from 68).
Produces (exact, because later tickets and the ledger build on it):
- `--bg takes the options a dispatched Session takes`

## Acceptance criteria

- [ ] AC1 The reference is recorded on a pipe: `--bg` with each option the agent view forwards and with `--name`, `--append-system-prompt`, `--allowedTools` and `--print`, before and after `--bg`; and `--help` of `agents`, `attach`, `logs`, `stop`, `respawn` and `rm`. Verify: a new recording `bg-launch-options-piped.json` in `tests/fixtures/background/`.
- [ ] AC2 `--bg` takes the options that a Session dispatched by the agent view takes, with the same checks, and the first request shows them. Verify: tests in `apps/cli/tests/background.rs` that read the request at the offline Provider.
- [ ] AC3 The options are kept in the job, so a wake, a `respawn` and a restart use them again. Verify: a test in `apps/cli/tests/background/respawn.rs`.
- [ ] AC4 Bypassing permissions needs the recorded consent as in the shell. An option that Ryuzi does not take ends the launch with its name and starts no Session. Verify: a test for each.
- [ ] AC5 `--help` of each background command prints a usage in Ryuzi's words with the recorded options that Ryuzi has, and exits 0 without a service. Verify: a test that runs all six.
- [ ] AC6 The ledger rows of R39 and R43 name the new proof, and what this ticket builds leaves the gap. Verify: `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The published CLI on a pipe with a service of its own profile.

Record first through the measurement harness for 2.1.337. Use loopback only, no sign-in and one launch at a time. Where a recording and this ticket differ, build the recorded behaviour and report the difference. Stop and report a conflict with the source, two remaining interpretations or a needed change to an ADR beyond the work assigned here.

## Scope

Owns: background-launch-options.
Touches shared: the parser of the agent view's options.
Out of scope: options the shell itself does not take (F09, F10 and F11 own them); auto mode (ADR 0025); the colours of the launch block.

## Hints (may be stale)

- The function to change most is `parse` in `apps/cli/src/adapters/input/cli/background.rs`, which answers `Unsupported`.
- The agent view's options are read by `shell_options` and forwarded by `carried_flags`.
- `remove-dirty-sibling-120x40.json` holds two recorded launches with `--model` before `--bg` and `-w` after it.

## Open questions

None.
