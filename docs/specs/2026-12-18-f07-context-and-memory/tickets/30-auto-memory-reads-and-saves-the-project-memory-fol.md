---
id: f07-context-and-memory/30
type: story
title: "Auto memory reads and saves the project memory folder"
status: ready-for-agent
blocked_by: [29]
covers: [R32, R42]
areas: [memory/auto]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 30: Auto memory reads and saves the project memory folder

## Outcome

The model reads the `MEMORY.md` index of the project's auto-memory folder into the context and saves memories in that folder, as `autoMemoryEnabled`, `autoMemoryDirectory`, `RYUZI_DISABLE_AUTO_MEMORY`, `--bare` and `--safe-mode` decide. The Memory panel shows the `Auto-memory` switch and the `Open auto-memory folder` row. Demo path: seed a `MEMORY.md` in the folder, run `ryuzi -p` against the mock Provider and read the index in the request; then open `/memory` and toggle `Auto-memory`.

## Why

Ryuzi has no auto memory, and ADR 0077 has it built as the comparator builds it. The fixtures record only where the folder is made. Spec: f07-context-and-memory R42, R32.

The recordings are made on 2.1.358, because two entries changed what ticket text and code of 2.1.337 say. Since 2.1.348 `MEMORY.md` is "no longer presented to Claude as instructions it must follow exactly". Since 2.1.352 `--safe-mode` and the variable also hold for a resumed Session. Ticket 41 builds what a save must not overwrite.

## Interfaces

Consumes (exists at this ticket's base):
- The Memory panel lists a `User instructions` row and a `Project instructions` row even when neither file exists (from 22)
- Enter on a Memory panel row closes the panel and prints the row's result as system lines under the `/memory` command, as `Opened <path>` is printed (from 29)
- The instruction loader and the system prompt builder (existing).
Produces (exact, because 31 builds on it):
- One answer to whether auto memory is on, from `RYUZI_DISABLE_AUTO_MEMORY` (also from a settings file's `env` block), `--bare`, `--safe-mode` and `autoMemoryEnabled`, default on.
- The auto-memory folder: `autoMemoryDirectory` when set, else `projects/<project-key>/memory/` in Ryuzi's profile, keyed by the git root or else the project root.

## Acceptance criteria

- [ ] AC1 Given the pinned comparator build run under the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, when a print-mode Session runs with a seeded `MEMORY.md` that is short, over 200 lines, over 25000 characters or empty, with `autoMemoryEnabled` false, with `autoMemoryDirectory` set in each settings source, with `CLAUDE_CODE_DISABLE_AUTO_MEMORY` truthy, falsy and in a settings file's `env` block, with `CLAUDE_CODE_MEMORY_SUBAGENT_APPEND` set, with `CLAUDE_CODE_KEEP_AGENT_MEMORY` set, with `--bare`, with `--safe-mode`, and with a mock reply that writes a memory file into the folder, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/auto-memory-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given the pinned comparator build run under the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, when `/memory` opens with auto memory on and off and the `Auto-memory` row is toggled, interactive at 120x40, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/auto-memory-panel-120x40.json exists and `make docs-check` accepts it.
- [ ] AC3 Given the fixture of AC1, when Ryuzi runs the same cases, then the index reaches the request as its own source in the recorded place, label and truncation, apart from the instruction files and with a label that does not call it instructions to follow, the system prompt carries the auto-memory section in the recorded place with Ryuzi's own prose (ADR 0025), the folder is made at launch where recorded, and each switch and setting turns it on or off as recorded. `RYUZI_MEMORY_SUBAGENT_APPEND` and `RYUZI_KEEP_AGENT_MEMORY` change the request as their comparator counterparts change it in the recording, or leave it unchanged where the recording shows no effect. Verify: a test at the executable seam compares the fixture.
- [ ] AC4 Given the save case of that fixture, when the mock replies with the recorded write into the folder, then the memory file is written with the recorded permission behaviour, and the next request carries the updated index as recorded. Verify: the same test.
- [ ] AC5 Given the fixture of AC2 and the `Auto-memory  on` and `Open auto-memory folder` rows of `tests/fixtures/context/memory-and-context-120x40.json`, when `/memory` opens, then both rows show as recorded, and toggling the switch writes `autoMemoryEnabled` to the user settings as recorded. Verify: a test at the shell seam compares both fixtures, and the panel test of 22 now expects the two rows at their recorded places, so its frame starts two rows higher.
- [ ] AC6 Given Enter on `Open auto-memory folder`, then Ryuzi creates the folder and builds the comparator's file manager launch, `explorer` with the folder's path (chunk-hzjkm5a6.js), without starting it in the test. Verify: a unit test that starts no process.
- [ ] AC7 The ledger row of R32 in `ledger.md` has the state `delivered` with the new tests as proof, no gap, and ticket 30 in the ticket cell, because a row delivered after the plan names the ticket that delivered it. The row of R42 is `partial` with the new tests as proof, a gap that names what ticket 41 builds, and 41 in its ticket cell. The omitted documentation link is carried by `Deviates: ADR 0055` on R32 in the spec (D14), not by a ledger gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The panel is observed at AS2 on conhost at 120x40 (ADR 0001). Enter on the folder row is neither recorded nor run in a test, because it opens a file-manager window. The existing tests of the area stay as guards.

## Edge cases to pin

- A defined falsy `RYUZI_DISABLE_AUTO_MEMORY` forces auto memory on, as the comparator's variable does.
- Variable names follow ADR 0004: `CLAUDE_CODE_DISABLE_AUTO_MEMORY` becomes `RYUZI_DISABLE_AUTO_MEMORY`, and `CLAUDE_CODE_MEMORY_SUBAGENT_APPEND` and `CLAUDE_CODE_KEEP_AGENT_MEMORY` become `RYUZI_MEMORY_SUBAGENT_APPEND` and `RYUZI_KEEP_AGENT_MEMORY`. A variable that shows no effect in an offline recording is named in the fixture's coverage, and AC3 checks that its Ryuzi name has no effect either.

- The reference gives the panel's folder rows only while auto memory is on, or in safe mode (chunk-11k9jjvb.js, `folders`), and it lists the Open team memory folder row only for team memory (R45, deferred). The recording of AC2 decides whether the `Open auto-memory folder` row is drawn with auto memory off, and Ryuzi follows it.
- The reference reads `autoMemoryDirectory` from the policy, flag, local, project and user settings, in that order, and the local and project sources only for a trusted workspace (chunk-48dbct1s.js, `gA`). The recorded cases of AC1 say which sources the folder follows.

## Scope

Owns: memory/auto.
Touches shared: the instruction loader (one source), the system prompt builder (one section), the Memory panel (two rows), the user settings writer, and the parsing of `--bare`, which is shown in help only today and is wired to auto memory here (the option is F01's, spec D2).
Out of scope: auto-dream (31); what a save must not overwrite, turning memory off in an open Session and the rows of a Turn (41); the warning about a long index (42); account, organization and team memory, `CLAUDE_COWORK_MEMORY_PATH_OVERRIDE` and `CLAUDE_CODE_REMOTE_MEMORY_DIR` (R45, deferred, 32); the agent memory folder rows of sub-agents (F12); the memory store tools (F08).

## Hints (may be stale)

The comparator's switch, folder and loader are in chunk-48dbct1s.js, chunk-jr8btpsj.js, chunk-apeq4vjx.js and chunk-w5hzhzjk.js. The folder row's label is in chunk-ee91mc9h.js, its handler in chunk-tbb2gk8r.js, and the file manager launch, `explorer` with the path, in chunk-hzjkm5a6.js (function `Adr`). The fixtures `workspace-isolation-print.json` and `system-prompt-options-print.json` under `tests/fixtures/context/` record where the folder is made. The system prompt builder is also changed by 09 to 12; rebase on whichever of them lands first. Ryuzi's user settings writer is the `change` helper in `crates/ryuzi-engine/src/adapters/output/settings.rs`, used by `set_user_renderer`, and the journal's project key is `journal::project_key` in `crates/ryuzi-engine/src/adapters/output/journal.rs`. The switch and the folder key can reuse both.

## Open questions

None.
