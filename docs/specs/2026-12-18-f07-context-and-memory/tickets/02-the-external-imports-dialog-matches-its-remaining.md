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

The external-imports dialog behaves as recorded in four cases that no test compares: the order of the start-up dialogs when a project tool server is also new, an imported symbolic link, a failed save of the answer, and the dialog again at the next start. Demo path: open a project whose `AGENTS.md` imports a file outside the working directory, with the profile file locked against writes, answer Yes, and read the screen, the request and the next start.

## Why

Four cases of `tests/fixtures/context/external-imports-dialog-more-120x40.json` (evidence `46208805-0490-465d-be27-6681e5a5f667`) are compared by no test, and no test names that fixture. Spec: f07-context-and-memory R4; ADR 0043.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): the dialog `Dialog::ExternalImports`, the project tool server dialog, the API key dialog and `ImportsCase` with `run_imports_case` in `apps/cli/tests/terminal_context.rs`.
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

The fixture's names map to Ryuzi's by ADR 0026 and ADR 0043: `CLAUDE.md` to `AGENTS.md`, `.claude.json` to `.ryuzi.json`, `.claude/settings.local.json` to `.ryuzi/settings.local.json`, `hasClaudeMdExternalIncludesApproved` to `hasAgentsMdExternalIncludesApproved` and `hasClaudeMdExternalIncludesWarningShown` to `hasAgentsMdExternalIncludesWarningShown`.

- [ ] AC1 Given the cases `imports-dialog-order` (two runs) and `imports-dialog-order-preapproved` (two runs), when the project holds a `.mcp.json` tool server `orderprobe` and an `AGENTS.md` that imports `../outside.md`, then the dialogs come in the recorded order (the tool server dialog with `New MCP server found in this project: orderprobe`, then the imports dialog listing the path of `outside.md`, then the API key dialog unless the key response is seeded as approved), each key of the case moves the pointer as recorded, no request is sent, the exit status is 0, and the project entry and the files after the run equal the case's `projectEntryAfter` and `filesAfterExit`. Verify: a test at the shell seam compares the cases of the fixture.
- [ ] AC2 Given the case `imports-dialog-link-symlink`, when `AGENTS.md` imports `linked.md` and `linked.md` is a file symbolic link to `../real.md` outside the workspace, then no imports dialog shows, the request's only instruction source is the workspace `AGENTS.md`, neither `linked.md` nor the text of `real.md` is sent, and the project entry holds only `hasTrustDialogAccepted`. Verify: a test at the shell seam compares the case.
- [ ] AC3 Given the case `imports-dialog-write-failure`, when the profile file `.ryuzi.json` is held open for reading with `FILE_SHARE_READ` only (so that a write is refused) and the user answers Yes, then the screen after the answer is the composer with no error notice, the first request's instruction sources are the workspace `AGENTS.md` and the imported file, and the project entry holds only `hasTrustDialogAccepted`, without either approval member. Verify: a test at the shell seam compares the case's first launch.
- [ ] AC4 Given the same case after the lock is released, when Ryuzi starts again in the same workspace, then the same imports dialog shows, the first Ctrl+C shows `Press Ctrl-C again to exit` as recorded, the second exits with status 1, and no request is sent. Verify: a test at the shell seam compares the case's `relaunch`.
- [ ] AC5 The ledger row of R4 in `ledger.md` has the state `delivered` with the new test as proof and a gap that names only the line in place of the security link. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent. The existing tests of the area stay as guards. A screen is compared with the fixture's rows after the identity substitution of ADR 0003 and ADR 0043 and with the row that replaces the security link left out.

## Scope

Owns: context/imports-dialog.
Touches shared: none.
Out of scope: the line that the dialog shows in place of the reference's security link, which stays as ADR 0043 decides until the owner rules; the test leaves that line out. The other cases of the same fixture (`imports-dialog-keys-early`, `-keys-late`, `-keys-ctrlc`, `-count-7`, `-count-8`, `-link-agents`, `-link-approved` and `-git`) are not part of this ticket; see the ledger gap of R4.

## Hints (may be stale)

The existing tests are in `apps/cli/tests/terminal_context.rs`. A file symbolic link is made on Windows as in `apps/cli/tests/tool_loop.rs` with `std::os::windows::fs::symlink_file`. The recording held the profile file with `CreateFileW`, `GENERIC_READ` and `FILE_SHARE_READ`, from the moment the dialog was ready until the first launch ended. The code that keeps the answer is `instructions::record_imports_answer`, and the shell loop that asks is in `apps/cli/src/adapters/input/tui/dialogs.rs`; today an answer that cannot be kept leaves the imports out of that launch, where the recording sends them.

## Open questions

None.
