---
id: f10-extensions-and-hooks/10
type: story
title: "Compaction, notification and permission hooks run"
status: ready-for-agent
blocked_by: []
covers: [R13, R14]
areas: [hooks/compaction-and-permission]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: Compaction, notification and permission hooks run

## Outcome

PreCompact and PostCompact run around a compaction, Notification runs when a notification is sent, and PermissionRequest and PermissionDenied run with the permission dialog and auto mode. Demo path: run `/compact` with a PreCompact hook and read the hook log.

## Why

None of the five events is run, and PostCompact, PermissionRequest and PermissionDenied are not recorded. Spec: f10-extensions-and-hooks R13, R14.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for PostCompact, PermissionRequest and PermissionDenied is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a manual and an automatic compaction, then PreCompact and PostCompact run with the recorded stdin, as `tests/fixtures/extensions/precompact-hook-120x40.json` records for PreCompact. Verify: a test at AS2 compares that fixture and the new recordings.
- [ ] AC3 Given a notification, then Notification runs unless `CLAUDE_CODE_DISABLE_PERMISSION_PROMPT_NOTIFY_HOOKS` stops it for a permission prompt. Verify: a test at AS2 compares `tests/fixtures/extensions/session-end-and-notification-print.json` and the new recordings.
- [ ] AC4 Given a permission dialog, then PermissionRequest runs; given an auto mode denial, then PermissionDenied runs. Verify: a test per event at AS2.
- [ ] AC5 The ledger rows of R13, R14 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 on conhost, with AS1 for the print cases, as the root spec defines them.

## Scope

Owns: hooks/compaction-and-permission.
Touches shared: none.
Out of scope: The compaction itself (F07) and the permission prompts (F08).

## Open questions

None.
