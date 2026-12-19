---
id: f01-cli-and-print/18
type: story
title: "Print reports a denial without an interactive retry notice"
status: ready-for-agent
blocked_by: []
covers: [R33]
areas: [stream/permission-records]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: Print reports a denial without an interactive retry notice

## Outcome

A script can read the refusal of an Action in `system/permission_denied`. Retry from `/permissions` belongs to the interactive Session (R33). Demo path: compare the recorded denial with the transcript after a retry.

## Why

The existing `mcp_hook_ask_matches_bash` test covers a denial. It does not compare the two destinations. The stream converter in D14 has no retry branch.

## Interfaces

Consumes the existing refusal result and the writer in `apps/cli/src/adapters/input/print/records.rs`. No permission decision or new interface passes to another ticket.

## Acceptance criteria

- [ ] AC1 Record first in tests/fixtures/print/stream-json-permission-decision.json. Replay the default-mode Bash refusal from `tests/fixtures/authorization/bash-default-deny-print.json`. Keep the full stdout sequence, denial fields, tool-use id, stderr and exit status. Use `tests/fixtures/authorization/bash-allowed-tools-print.json` for the allowed control in the scratch Workspace. Verify: check both cases in the fixture.
- [ ] AC2 In the same fixture record a terminal denial followed by the retry action in `/permissions` (AS2). Check the screen notice and the Session file after exit (ADR 0015) separately. Keep the retry entry's keys if saved. If the panel offers no retry for that denial, record the observed panel and the absent entry in `coverage`. Never infer a stdout event from a screen or file entry. Verify: read the AS2 case and `coverage` in the AC1 fixture.
- [ ] AC3 Compare both print runs in `apps/cli/tests/print/pre_tool.rs`. Match the recorded permission records, order, linkage to the call, stderr and exit status. Expect no `system/permission_retry` on stdout. If AC1 captures one there, match its fields and position only in that recorded case. Verify: run `./tools/test/test.ps1 --test print`.
- [ ] AC4 In `../ledger.md` give R33 the fixture and executable test as proof. Mark it `delivered` for matching print cases or `partial` with any missing print case named. Verify: run `make docs-index` and `make docs-check`.

## Test seam

Use the executable at AS1 with a fresh profile, piped stdin, separate stdout and stderr, and the loopback mock Provider. This ticket records the comparator. Follow the stock probe harness in `TASK-HEADER.md` for Claude Code 2.1.337. Use a dummy key and no sign-in. Keep raw captures outside the repository.

Use the fixture fields of `tests/fixtures/extensions/stop-hook-print.json`. Keep the build, evidence ID, conditions, argv, normalizations and coverage. Record stream-json with `-p --output-format stream-json --verbose`. Preserve record order, key order, types, values and omissions. Mask changing paths, identifiers and times consistently across records. Report the case file, command and build pin.

## Scope

Owns print output only.
Out of scope: changes to the permission rules, terminal panel and Session writer. D15–D17 assign `permission_check_status`, `late_allow_not_run` and `inherited_asks_settled` to R39. ADR 0025 omits the vendor classifier. ADR 0079 changes Provider prose only.

## Hints (may be stale)

In chunk-apeq4vjx.js:3603 `Mmd` builds `subtype:"permission_retry"`. The panel appends it in `onRetryDenials` (chunk-tghfrfc6.js:27). The Session writer accepts `case"permission_retry":return QQ(e,"commands","required")` (chunk-apeq4vjx.js:290).

## Open questions

None.
