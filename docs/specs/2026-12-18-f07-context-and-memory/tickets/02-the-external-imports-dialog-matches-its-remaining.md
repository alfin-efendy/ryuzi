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

The external-imports dialog behaves as recorded in the cases that no test compares: a tool server notice before it, a symbolic link target, a failed save and the prompt again at the next start. Demo path: open a project whose instruction file imports a file outside the working directory, with a failing profile write, and read the dialog and the next start.

## Why

Three cases of `tests/fixtures/context/external-imports-dialog-more-120x40.json` are compared by no test. Spec: f07-context-and-memory R4.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the recorded case with a tool server notice, when the project opens at 120x40, then the notice comes before the dialog as recorded. Verify: a test at the shell seam compares the case of the fixture.
- [ ] AC2 Given the recorded case with an imported symbolic link, when the dialog lists the imports, then the target that it shows equals the recording. Verify: a test at the shell seam compares the case.
- [ ] AC3 Given the recorded case with a failed save of the answer, when the user answers, then the screen and the next start equal the recording, the prompt coming again at the next start. Verify: a test at the shell seam compares the case.
- [ ] AC4 The ledger row of R4 in `ledger.md` has the state `delivered` with the new test as proof and a gap that names only the line in place of the security link. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent. The existing tests of the area stay as guards.

## Scope

Owns: context/imports-dialog.
Touches shared: none.
Out of scope: the line that the dialog shows in place of the reference's security link, which stays as ADR 0043 decides until the owner rules; the test leaves that line out.

## Hints (may be stale)

The existing tests are in `apps/cli/tests/terminal_context.rs`.

## Open questions

None.
