---
id: f10-extensions-and-hooks/45
type: story
title: "SessionStart runs on shell --resume and --continue"
status: ready-for-agent
blocked_by: [08]
covers: [R9]
areas: [hooks/shell-reopen]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 45: SessionStart runs on shell --resume and --continue

## Outcome

A command-line reopen runs SessionStart once with source `resume`. Demo path: log the hook's stdin, finish a shell Turn and reopen the Session with `--continue`.

## Why

The shell runs SessionStart after an in-shell selection. A command-line reopen skips it. Spec: [f10-extensions-and-hooks R9](../spec.md#requirements) and [f06/R39](../../2026-12-18-f06-sessions-and-history/spec.md#requirements).

## Interfaces

Consumes (exists at this ticket's base):
- The resume hook's stdin and matcher for a command-line reopen (from 08).
- A Session opened by `assembly::open` and the engine's `SessionHooks` (existing).
Produces:
- One resume event before the first prompt of the reopened shell.

## Acceptance criteria

- [ ] AC1 A new 120x40 recording covers shell `--continue` with the same hook and prompts as the UUID recording. Verify: compare the hook log, first replayed Turn and next main request across both shell launches.
- [ ] AC2 After trust and any history transfer consent, a successful `--resume <uuid>` or `--continue` runs SessionStart once with source `resume` before input. The Session ID, transcript path, cwd and event name match startup. Verify: compare both hook logs, including `seconds_since_last_response` and `context_tokens` from 08, with variable values normalized.
- [ ] AC3 With the hook printing `START_FIVE` each time, the first resumed request carries the original reply and the startup line once. It adds no duplicate resume line. After `/clear` the third event has source `clear` and a new Session ID. Only the clear context opens that request. Verify: replace the two-event expectation in `session_start_resume_and_clear` and compare the mock requests for both launch paths.
- [ ] AC4 R9 cites both shell paths and retains any remaining gaps from 08. Verify: inspect the ledger, run `make docs-index` and `make docs-check`.

## Test seam

Compare `tests/fixtures/extensions/session-start-resume-and-clear-120x40.json` with the shell at AS2. The existing `tests/fixtures/extensions/session-start-resume-and-continue-print.json` proves print mode only. Record the missing shell case beside them.

## Edge cases to pin

A failed reopen or refused transfer runs no resume hook. Limit duplicate suppression to identical startup output already in Conversation History. Keep other hook context intact.

## Scope

Owns: hooks/shell-reopen.
Touches shared: SessionStart dispatch and the shell recording suite.
Out of scope: print mode (08), new Sessions, forks, the in-shell picker, mode selection and cache cost estimates.

## Hints (may be stale)

Commit `9a31db29` is not in this repository: read it with `git --git-dir` in the bare repository `D:/ryuzi-probes/orchestrator/review-clones.git`. Port it at the shell launch in `apps/cli/src/adapters/input/tui/building.rs` and the Session call in `crates/ryuzi-engine/src/application/driver.rs`. Exercise the launch path in `apps/cli/src/adapters/input/tui/tests/session_recordings.rs`. Keep hook I/O in the adapter (ADRs 0046 and 0063).

## Open questions

None.
