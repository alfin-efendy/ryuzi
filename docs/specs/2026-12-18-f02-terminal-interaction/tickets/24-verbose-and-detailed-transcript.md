---
id: f02-terminal-interaction/24
type: story
title: "The verbose setting and the detailed transcript show everything"
status: draft               # waits for the answer to the open question on R74
blocked_by: [04]
covers: [R16, R17, R23, R74]
areas: [screen/detailed-transcript]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: The verbose setting and the detailed transcript show everything

## Outcome

The `verbose` setting shows full tool output instead of truncated summaries, and `viewMode` chooses the transcript view a Session starts in. Ctrl+O opens the detailed transcript, which shows everything (Ctrl+E) and closes on Esc, q or Ctrl+C while keeping the draft. On a wide screen a diff sidebar opens beside the transcript, and `diffSidebarOpen` keeps whether the user left it open or closed. Demo path: Set `verbose`, press Ctrl+O and Ctrl+E, and leave with Esc, q and Ctrl+C.

## Why

R16 is unmeasured: nothing records `verbose` or `viewMode` on the screen, and Ryuzi reads neither. R17 is partial: Ctrl+E (show all) and the Transcript context's other keys are not built or measured. R74 is unmeasured: nothing records the sidebar. Spec: f02-terminal-interaction R16, R17, R74.

## Interfaces

Consumes (exists at this ticket's base):
- `app:toggleTranscript` bound to `ctrl+o` in the Global context (from 03, through 04)
- `transcript:toggleShowAll` bound to `ctrl+e`, and `transcript:exit` bound to `ctrl+c`, `escape` and `q`, in the Transcript context (from 04)
- The detailed view and its tests `ctrl_c_leaves_the_detailed_view_and_keeps_the_draft` and `ctrl_d_and_a_paste_leave_the_detailed_view_unchanged` in `apps/cli/src/adapters/input/tui/tests/panel.rs` (existing)
Produces (exact, because other tickets build on it):
- The `viewMode` setting, read as `default`, `verbose` or `focus` (any other value is ignored), with the Session's starting view set from it. The view named `focus` is drawn by ticket 25, which reads this value (from 24).

## Acceptance criteria

- [ ] AC1 The reference's `verbose` setting (true and false) and `viewMode` (`default`, `verbose`, `focus`) are recorded as a new fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures of that folder, with a Turn whose `Read` result is longer than the summary. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id of the run.
- [ ] AC2 R16: Given each recorded value of `verbose` and `viewMode` in Ryuzi's own settings file, then the tool output is a truncated summary or the full output, and the Session starts in the view, as the AC1 fixture records (the `focus` value is only read here and its view is ticket 25's). Verify: a test at the AS2 seam compares the AC1 fixture at 120x40.
- [ ] AC3 The reference's detailed transcript is recorded as a new fixture under `tests/fixtures/terminal/`: Ctrl+O, Ctrl+E twice, then each of Esc, q and Ctrl+C with a draft present, in the form of the existing fixtures. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id.
- [ ] AC4 R17: Given a draft and the detailed transcript open, then Ctrl+E shows and hides everything, and Esc, q and Ctrl+C each close the transcript and keep the draft, as the AC3 fixture and `tests/fixtures/settings/settings-key-order-and-detailed-view-120x40.json` record. Verify: a test at the AS2 seam compares both fixtures at 120x40.
- [ ] AC5 R74: Given a fullscreen screen in a workspace that is a git repository, then the diff sidebar opens beside the transcript when the width is at least 144 columns and `diffSidebarOpen` is unset, at least 110 columns when it is `true`, and never when it is `false`. Opening the sidebar saves `true`, and closing it saves `false`, in the profile's global state file. Verify: a test at the AS2 seam observes the sidebar at 109, 110, 143 and 144 columns for each of the three values of `diffSidebarOpen`, and reads the saved value through the profile after exit (AS4).
- [ ] AC6 The ledger rows of R16, R17 and R74 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, `make docs-index` was run and `index.md` is committed. Verify: read the rows, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Edge cases to pin

- `verbose` defaults to false. It is read from the settings files first (highest source first), then from the profile's global state file when its value there differs from the default, then the default (chunk-7vx50zq4.js `kd`, chunk-48dbct1s.js). `viewMode` is read from the settings files only. Ryuzi's files are `~/.ryuzi/settings.json`, `.ryuzi/settings.json` and `~/.ryuzi.json` (ADR 0004, ADR 0005). The harness writes the reference's counterpart through `user_settings`.
- An unknown `viewMode` value is ignored, as the reference's `.catch(void 0)` ignores it (chunk-w5hzhzjk.js).
- The sidebar's thresholds are the reference's constants 110 and 144 (chunk-f2ctjz0k.js `zwe`, `bNn`). It opens only on the alternate screen, with the main conversation focused, and not in a classic renderer (chunk-knvn4k26.js).
- `diffSidebarOpen` is a key of the profile's global state file, `~/.ryuzi.json` (ADR 0004), not of the settings schema (f13-host-handoff spec, "Ownership").

## Scope

Owns: screen/detailed-transcript.
Touches shared: none.
Out of scope: the rows of other tickets of this set, the focus view (25), the content of the sidebar, which is `/diff`'s panel (f08-actions-and-tools R44), and 80x24 comparisons that have no recording at that size.

## Hints (may be stale)

- The probe harness: `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` states its rules. Its sandbox cannot run a shell, so the Turn of AC1 uses tools that start none (`Read`, `Grep`, `Glob`). The harness launches the reference at 120x40; `tools/conpty-capture/README.md` lists the step actions.
- The constants and the opening rule are in chunk-knvn4k26.js (`s4i`, `WPr`) of the reference.

## Open questions

- R74 needs two things that do not exist at this ticket's base. The sidebar's content is the diff panel of `/diff` (f08-actions-and-tools R44, ticket 04 of that spec), which Ryuzi lacks. A recording of the sidebar needs a git repository in the workspace, and the harness has no `git` on the reference's PATH, so AC5 takes its values from the reference's source and not from a recording. Waiting for the answer of the orchestrator on whether R74 waits for that panel.
