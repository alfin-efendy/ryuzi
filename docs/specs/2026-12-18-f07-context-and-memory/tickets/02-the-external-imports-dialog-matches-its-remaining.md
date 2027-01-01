---
id: f07-context-and-memory/02
type: story
title: "The external-imports dialog matches its remaining recorded cases"
status: ready-for-agent
blocked_by: []
covers: [R4]
areas: [context/imports-dialog]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 02: The external-imports dialog matches its remaining recorded cases

## Outcome

The external-imports dialog behaves as recorded in the cases that no test compares: the order of the start-up dialogs when a project tool server is also new, a failed save of the answer, the dialog again at the next start, and eight more. An import that goes through a link to a file outside the project asks too. Demo path: open a project whose `AGENTS.md` imports a file outside the working directory, with the profile file locked against writes, answer Yes, and read the screen, the request and the next start.

## Why

No test names `tests/fixtures/context/external-imports-dialog-more-120x40.json` (evidence `46208805-0490-465d-be27-6681e5a5f667`). Spec: f07-context-and-memory R4; ADR 0043.

One of its cases is out of date. In 2.1.337 an import through a link to a file outside the project was left out without a question. 2.1.354 repaired that: the dialog asks. Ryuzi does neither. It compares the name of the link with the Workspace and not its target (`inside` in `crates/ryuzi-engine/src/adapters/output/instructions.rs`), so it sends the outside file without asking.

The row in which the reference links its vendor's security documentation stays blank (spec D19, ADR 0023 as amended 2027-01-01).

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): the dialog `Dialog::ExternalImports`, the project tool server dialog, the API key dialog and `ImportsCase` with `run_imports_case` in `apps/cli/tests/terminal_context.rs`.
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

The fixture's names map to Ryuzi's by ADR 0026 and ADR 0043: `CLAUDE.md` to `AGENTS.md`, `.claude.json` to `.ryuzi.json`, `.claude/settings.local.json` to `.ryuzi/settings.local.json`, `hasClaudeMdExternalIncludesApproved` to `hasAgentsMdExternalIncludesApproved` and `hasClaudeMdExternalIncludesWarningShown` to `hasAgentsMdExternalIncludesWarningShown`.

- [ ] AC1 Given the cases `imports-dialog-order` (two runs) and `imports-dialog-order-preapproved` (two runs), when the project holds a `.mcp.json` tool server `orderprobe` and an `AGENTS.md` that imports `../outside.md`, then the dialogs come in the recorded order (the tool server dialog with `New MCP server found in this project: orderprobe`, then the imports dialog listing the path of `outside.md`, then the API key dialog unless the key response is seeded as approved), each key of the case moves the pointer as recorded, no request is sent, the exit status is 0, and the project entry and the files after the run equal the case's `projectEntryAfter` and `filesAfterExit`. Verify: a test at the shell seam compares the cases of the fixture.
- [ ] AC2 Given the reference build 2.1.358 and the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when `CLAUDE.md` imports `linked.md`, a file link to `../real.md` outside the workspace, and when it imports a file in a folder link that leads outside, each answered with No and with Yes, and once in print mode, then the dialog, the requests and the project entry are recorded as tests/fixtures/context/external-imports-link-120x40.json. Given that fixture, when Ryuzi runs the cases, then the dialog shows with the recorded path, only Yes sends the file, and print mode without the approval sends nothing of it. The case `imports-dialog-link-symlink` of the older fixture is not compared. Verify: a test at the shell seam and one at the executable seam compare the new fixture.
- [ ] AC3 Given the case `imports-dialog-write-failure`, when the profile file `.ryuzi.json` is held open for reading with `FILE_SHARE_READ` only (so that a write is refused) and the user answers Yes, then the screen after the answer is the composer with no error notice, the first request's instruction sources are the workspace `AGENTS.md` and the imported file, and the project entry holds only `hasTrustDialogAccepted`, without either approval member. Verify: a test at the shell seam compares the case's first launch.
- [ ] AC4 Given the same case after the lock is released, when Ryuzi starts again in the same workspace, then the same imports dialog shows, the first Ctrl+C shows `Press Ctrl-C again to exit` as recorded, the second exits with status 1, and no request is sent. Verify: a test at the shell seam compares the case's `relaunch`.
- [ ] AC5 Given the cases `imports-dialog-keys-early`, `imports-dialog-keys-late`, `imports-dialog-keys-ctrlc`, `imports-dialog-count-7`, `imports-dialog-count-8`, `imports-dialog-link-agents`, `imports-dialog-link-approved` and `imports-dialog-git` of the older fixture, when Ryuzi runs them, then each dialog, its keys, the requests and the project entry equal the recording. Verify: a test at the shell seam compares the eight cases.
- [ ] AC6 The ledger row of R4 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent. The existing tests of the area stay as guards. A screen is compared with the fixture's rows after the identity substitution of ADR 0003 and ADR 0043 and with the row that replaces the security link left out.

## Scope

Owns: context/imports-dialog.
Touches shared: none.
Out of scope: the blank row in place of the reference's security link, which the test leaves out, and an import path before a comma or a period (40).

## Hints (may be stale)

The existing tests are in `apps/cli/tests/terminal_context.rs`. A file symbolic link is made on Windows as in `apps/cli/tests/tool_loop.rs` with `std::os::windows::fs::symlink_file`. The recording held the profile file with `CreateFileW`, `GENERIC_READ` and `FILE_SHARE_READ`, from the moment the dialog was ready until the first launch ended. The code that keeps the answer is `instructions::record_imports_answer`, and the shell loop that asks is in `apps/cli/src/adapters/input/tui/dialogs.rs`; today an answer that cannot be kept leaves the imports out of that launch, where the recording sends them.

## Open questions

None.
