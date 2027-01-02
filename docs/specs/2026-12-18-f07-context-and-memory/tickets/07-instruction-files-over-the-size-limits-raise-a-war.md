---
id: f07-context-and-memory/07
type: story
title: "Instruction files over the size limits raise a warning"
status: ready-for-agent
blocked_by: []
covers: [R10]
areas: [context/size-warning]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: Instruction files over the size limits raise a warning

## Outcome

An instruction file over the per-file character limit, or instruction files over the total limit, raise the warning that the reference raises at start, and a line in `/status`. Demo path: start in a folder with an oversized `AGENTS.md`, read the warning and then `/status`.

## Why

No test compares the warning with its recording, and Ryuzi writes none. Spec: f07-context-and-memory R10. The reference compares `content.length` of each file with a per-file limit and the sum with a total limit (chunk-apeq4vjx.js: `filesOverLimit` and `totalOverLimit`), but `f01-cli-and-print/19` found that its `instruction_size_warning` record on stdout is written only when the vendor flag `tengu_jolly_aurora` (off by default) is on (chunk-hmb9b88s.js offset 45916). The recording below shows what a user can see.

Static reading of the reference, which the recording confirms or corrects:

- The start-up warnings are `<n> instruction files add up to <x> chars, over the <y>-char total limit · largest: <files>` and `<file> is over the <y>-char limit (<x> chars)`, each with the hint `/memory to free up context` (chunk-95501bc6.js, `large-memory-files`).
- `/status` has the lines `Instruction files will impact performance: <n> files, <x> chars in total > <y>` and `Large <file> will impact performance (<x> chars > <y>)` (chunk-qpykgg62.js).
- Both limits grow with the Model's window (chunk-apeq4vjx.js, `HKr=40000`, `BKr=120000`, `FKr=0.05`). The recording shows the values. The limit of one file is 5% of the window in tokens, times 4 characters for each token on Claude 4.6 Models and 3 on the 5.5 Models, and at least 40,000. The total limit is the larger of 120,000 and the limit of one file. So a 200,000 window gives 40,000 and 120,000, `claude-sonnet-4-6[1m]` gives 200,000 for both, and `claude-opus-5-5` gives 150,000 for both.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): the walk that loads the instruction files, and the shell's start-up screen.
Produces (exact, because 42 builds on it):
- The start-up warning and the `/status` line of an instruction file over its limit

## Acceptance criteria

The comparator's names map to Ryuzi's by ADR 0026 and ADR 0003: `CLAUDE.md` to `AGENTS.md`, and the product name to Ryuzi. A character is counted as the reference counts it, by the length of the JavaScript string (UTF-16 code units).

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/context/instruction-size-warning-120x40.json holds both limits at their boundaries on 200,000 and 1,000,000 windows, `/status`, what is counted, and print mode, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given that fixture shows a warning in a mode, when Ryuzi starts in the same folders in that mode, then the warning, its `/status` line, its place on the screen or in the output, and the character counts and limits that it names equal the recording for both windows, with `AGENTS.md` for `CLAUDE.md` and Ryuzi for the product name (ADR 0003). Prose that the recording shows in a request sent to the Provider is Ryuzi's own, so it is compared by its place and the facts it carries (ADR 0025). Verify: a test at the shell seam compares the interactive cases, and a test at the executable seam compares the print cases.
- [ ] AC3 The ledger row of R10 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

If the recording shows no warning in any mode, this ticket stops after AC1, commits the fixture, and goes back to the orchestrator: R10 then needs a spec change (a withdrawn row, as `f06-sessions-and-history` D13 did for a vendor flag), and AC2 and AC3 do not apply.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent, and the executable at AS1 for print mode. The existing tests of the area stay as guards. A further guard: a case under both limits, and a mode in which the fixture shows no warning, show none.

## Edge cases to pin

- A length at a limit raises nothing, and one character more raises the warning (cases `w200k-file-at`, `w200k-file-over`, `w200k-total-at`, `w200k-total-over`).
- The count leaves out HTML comments, frontmatter and the CR of CRLF, and counts line ends at the end of a file (cases `count-comment`, `count-frontmatter`, `count-crlf`, `count-line-ends`, `count-astral`).
- A file over the limit of one file does not take part in the test of the total limit. The total warning still counts it in its figures and lists it (cases `one-over-total-under`, `one-over-total-over`).
- The total warning comes first and names the three largest files. The rows for single files follow in load order. A path outside the working folder is full at start and starts with `~` in `/status` (cases `largest-three`, `two-over`).
- A figure is written as `40.0k`, so a file of 40,001 characters reads `40.0k chars > 40.0k`.
- An imported file and a rules file are files of their own (cases `import-over`, `rule-over`).
- A child folder's file that loads during a Turn raises nothing, at start or in `/status` (case `child-loaded-later`).
- Print mode shows no warning in any of its three formats (the `print-` cases).
- The reference reads an `AGENTS.md` where no `CLAUDE.md` exists, and that file raises nothing and does not count (cases `agents-md-over`, `agents-md-with-user`). Ryuzi's `AGENTS.md` stands for `CLAUDE.md`, so by the mapping of the criteria it warns.

## Scope

Owns: context/size-warning.
Touches shared: none.
Out of scope: the limits of anything but instruction files, and the shape of the `instruction_size_warning` stream record, which is F01's (f01/R35, ticket `f01-cli-and-print/19`).

## Hints (may be stale)

The measuring harness is described in `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`: print mode and a terminal, on loopback, with no sign-in, and nothing read under the user's home. Write the fixture in the form of `tests/fixtures/context/interactive-instruction-layouts-120x40.json`. The existing tests are in `apps/cli/tests/context.rs` and `apps/cli/tests/terminal_context.rs`.

## Open questions

None.
