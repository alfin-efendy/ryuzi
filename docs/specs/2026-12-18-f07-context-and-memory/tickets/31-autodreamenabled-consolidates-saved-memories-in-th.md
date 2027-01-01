---
id: f07-context-and-memory/31
type: story
title: "autoDreamEnabled consolidates saved memories in the background"
status: ready-for-agent
blocked_by: [30]
covers: [R44]
areas: [memory/consolidation]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 31: autoDreamEnabled consolidates saved memories in the background

## Outcome

`autoDreamEnabled` turns the background consolidation of saved memories on or off, with the comparator's thresholds, lock and tool limits. The Memory panel shows the `Auto-dream` row. Ryuzi behaves as the comparator does when its vendor flag marks auto-dream available and not enabled (spec D15). Demo path: set `autoDreamEnabled` to true, seed five other Sessions of the project and a saved memory, start a Session against the mock Provider, and read the consolidation request; then open `/memory` and read the `Auto-dream` row.

## Why

Nothing records the consolidation, and Ryuzi has none. ADR 0077 has it built as the comparator builds it. Spec: f07-context-and-memory R44, D15.

## Interfaces

Consumes (exists at this ticket's base):
- One answer to whether auto memory is on, from `RYUZI_DISABLE_AUTO_MEMORY` (also from a settings file's `env` block), `--bare`, `--safe-mode` and `autoMemoryEnabled`, default on. (from 30)
- The auto-memory folder: `autoMemoryDirectory` when set, else `projects/<project-key>/memory/` in Ryuzi's profile, keyed by the git root or else the project root. (from 30)
- The saved Sessions of a project with their modification times, `journal::list` in `crates/ryuzi-engine/src/adapters/output/journal.rs` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned comparator build run under the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, with the vendor flag `tengu_onyx_plover` seeded as `{"available": true}` in the profile's saved flags (spec D15), when `autoDreamEnabled` is true, false and unset, with auto memory off, with fewer than 5 and with 5 other Sessions since the last run, within 24 hours of the last run, with a `.consolidate-lock` under one hour old whose PID is alive, one under one hour old whose PID is dead, and one over one hour old, with a permission rule that refuses writes in the memory folder, in print mode and interactive at 120x40, then the observations are recorded in a new fixture. Verify: the new fixture tests/fixtures/context/auto-dream-print.json exists and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then a consolidation starts where the recording starts one, and none starts where the recording starts none, such as with `autoDreamEnabled` false or unset, with auto memory off, or with a permission rule that refuses writes in the memory folder (the reference then skips with the reason `permission_rule`). Its request to the mock Provider has the recorded shape with the prose of its prompt Ryuzi's own (ADR 0025), its tools are limited as recorded, and the lock file is written and released as recorded. Verify: a test at the executable seam compares the fixture, and its positive cases fail before the work.
- [ ] AC3 Given the interactive cases of that fixture, when `/memory` opens, then the `Auto-dream` row shows `never`, `last ran ...` or `running` as recorded, and toggling it writes `autoDreamEnabled` to the user settings as recorded. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 The panel tests of 22 and 30, whose recordings were made without the vendor flag, insert the `Auto-dream` row of the new fixture at the place that fixture records, and the rows above it move up by the number of rows it takes, because the frame keeps its bottom at row 39. Verify: those tests pass with the row present.
- [ ] AC5 The ledger row of R44 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile with seeded Session files and memories, observed through the requests that the mock Provider records, compared with the fixture after the file name substitutions of ADR 0026 and with the prose of each block left out (ADR 0025). The panel is observed at AS2 on conhost at 120x40 (ADR 0001). The existing tests of the area stay as guards.

## Edge cases to pin

- A lock blocks a consolidation only when it is under one hour old and its PID belongs to a live process. A lock over one hour old, or one whose PID is dead, is taken over, as recorded.
- Within one interactive process, a second check less than 10 minutes after the last scan starts no second scan. The throttle is kept per process, so another Session's process is not throttled by it.
- The consolidation request carries Session content, so the history dispatch rule of the root spec applies: it goes to the Session's Active Model, or is not sent.

## Scope

Owns: memory/consolidation.
Touches shared: the Memory panel (one row) and the user settings writer.
Out of scope: the flag service itself and the flag's overrides of the thresholds (Ryuzi keeps the defaults, spec D15); the background task list that shows the consolidation (F12).

## Hints (may be stale)

The comparator's gate, thresholds, scan throttle and prompt are in chunk-68srw76b.js, its lock in chunk-2y1am3hx.js, and the panel row in chunk-tbb2gk8r.js. The lock is the file `.consolidate-lock` in the auto-memory folder: its content is the holder's PID, and its modification time is the time of the last consolidation, which the 24-hour check reads. The reference checks the 24 hours first, then the 10-minute scan throttle, then the count of other Sessions touched since the last run, then the permission rule. The saved flags it reads are the `cachedFeatureFlags` member of the profile's `.claude.json` (chunk-48dbct1s.js). The comparator reads saved flags with telemetry off only when `CLAUDE_CODE_GB_DISK_CACHE_WHEN_TELEMETRY_OFF` is set (chunk-48dbct1s.js); set it for the recording if the seeded flag has no effect, and name it in the fixture's conditions. If the seeded flag still has no effect offline, stop and report before AC2, because every later criterion compares against that recording.

## Open questions

None.
