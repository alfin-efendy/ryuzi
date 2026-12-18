---
id: f02-terminal-interaction/15
type: story
title: "The renderer variables and /tui follow their recordings"
status: ready-for-agent
blocked_by: []
covers: [R6, R7]
areas: [terminal/renderer-choice]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: The renderer variables and /tui follow their recordings

## Outcome

The interactive screen has two renderers: fullscreen (the alternate screen with virtual scrollback, the default) and classic (the main screen), chosen by the `tui` setting and the renderer environment variables. `/tui` names the running renderer; `/tui classic` or `/tui fullscreen` does nothing when that renderer runs, and otherwise saves the choice and relaunches the Session in it at the same terminal size. Demo path: Start with each renderer variable set and see which screen the first frame uses, then run `/tui`, `/tui classic` and `/tui fullscreen` and compare the frames with the recordings.

## Why

R6 is partial: the renderer variables are not read, and the classic cases of `tests/fixtures/terminal/console-mode-classic-80x24.json`, `tests/fixtures/terminal/lone-esc-hold-classic-120x40.json` and `tests/fixtures/terminal/esc-key-pairs-classic-120x40.json` are compared by no test. R7 is partial: `tests/fixtures/terminal/kept-classic-frame-after-tui.json` and `tests/fixtures/terminal/first-key-mode-rewrite-120x40.json` are compared by no test. No fixture records what the variables do, so this ticket records them first. The renderer variables of R6 are the comparator's `CLAUDE_CODE_NO_FLICKER`, `CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN`, `CLAUDE_CODE_NEW_RENDERER`, `CLAUDE_CODE_DISABLE_VIRTUAL_SCROLL` and `CLAUDE_CODE_ALT_SCREEN_FULL_REPAINT`. Ryuzi reads them as `RYUZI_NO_FLICKER`, `RYUZI_DISABLE_ALTERNATE_SCREEN`, `RYUZI_NEW_RENDERER`, `RYUZI_DISABLE_VIRTUAL_SCROLL` and `RYUZI_ALT_SCREEN_FULL_REPAINT` and never reads the `CLAUDE_CODE_` names (ADR 0004). A recording sets the comparator's name, and Ryuzi's test sets Ryuzi's name. Spec: f02-terminal-interaction R6, R7.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): the `tui` setting reader and writer (`crates/ryuzi-engine/src/adapters/output/settings.rs`, `user_renderer` and `set_user_renderer`), the boot check and its verdicts (`crates/ryuzi-engine/src/domain/renderer.rs`), and the renderer start and the `/tui` effect (`apps/cli/src/adapters/input/tui/boot.rs`, `start_renderer`, `apps/cli/src/adapters/input/tui/shell.rs`).
Produces (exact, because ticket 16 builds on it):
- `RYUZI_DISABLE_ALTERNATE_SCREEN` set to a true value, or `RYUZI_NO_FLICKER` set to a false value, chooses the classic renderer, and this is checked first.
- `RYUZI_NO_FLICKER` set to a true value chooses the fullscreen renderer, also after a failed fullscreen start.
- Otherwise the verdict of the boot check, then the `tui` setting, then the default fullscreen renderer (ADR 0030) decide.
- `/tui fullscreen` and `/tui classic` save the choice in the `tui` setting and relaunch the Session at the same terminal size.

## Acceptance criteria

- [ ] AC1 The reference's choice of renderer is recorded as a fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures. Each launch records the buffer (main or alternate) and the rows of the first frame, the drawn cursor and the modes left set at exit. The launches: (a) `CLAUDE_CODE_NO_FLICKER=1` with `{"tui": "default"}`; (b) `CLAUDE_CODE_NO_FLICKER=0` with no `tui` key, and with `{"tui": "fullscreen"}`; (c) `CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN=1` with no `tui` key, and together with `CLAUDE_CODE_NO_FLICKER=1`; (d) `CLAUDE_CODE_NO_FLICKER=1` after one failed fullscreen start, which a pending entry of a dead process in the global state file stands for; (e) `CLAUDE_CODE_NEW_RENDERER=1` and `0`, `CLAUDE_CODE_DISABLE_VIRTUAL_SCROLL=1` with a reply of 60 lines, and `CLAUDE_CODE_ALT_SCREEN_FULL_REPAINT=1`, each with no `tui` key. Verify: manual: the fixture exists at 120x40, which is the only size the measuring harness gives; its `conditions` name the pinned build and the steps; the pull request names the recording steps and the build.
- [ ] AC2 Given each launch of AC1's fixture, when Ryuzi is started with the same setting and the same variable under its Ryuzi name, then its first-frame buffer, rows, drawn cursor and modes left set equal the fixture's. A variable whose launches differ from the unset launch in none of these members is read and changes nothing, and the test states it. Verify: a test at the AS2 seam at 120x40 and a test of the setting at AS4 through the profile after exit.
- [ ] AC3 Given the classic renderer, then its frame rows, drawn cursor, console modes and exit status equal `console-mode-classic-80x24.json` at 80x24, and its rows and cursor equal `lone-esc-hold-classic-120x40.json` and `esc-key-pairs-classic-120x40.json` at 120x40, in the members each fixture's `expected` holds. Verify: a test at the AS2 seam at each size.
- [ ] AC4 Given `/tui fullscreen` run in the classic composer, then the frame rows, the buffer and the modes written equal the members `switch` and `fullscreen` of `kept-classic-frame-after-tui.json`, and `settings.json` holds `"tui": "fullscreen"`. Given a key read more than 5 seconds after the previous read, then the input modes are written again before the key's echo: in the fullscreen renderer `?2004h`, `<u`, `>5u`, `>4;2m`, `?1000h`, `?1002h`, `?1003h` and `?1006h`, in the classic renderer the first four, and nothing when the key is read within 5 seconds of start-up, as `first-key-mode-rewrite-120x40.json`, `expected.cases` records. Verify: a test at the AS2 seam at 120x40 that reads the output bytes.
- [ ] AC5 The ledger rows of R6 and R7 in `ledger.md` have the state `delivered` with the tests of AC2 to AC4 as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The `tui` setting and the global state file are also observed at AS4, through the profile after exit. The new recording is at 120x40, so Ryuzi's tests for AC1 run at 120x40.

## Edge cases to pin

- `/tui classic` writes `"tui": "default"` and `/tui fullscreen` writes `"tui": "fullscreen"` (ADR 0030; `tests/fixtures/terminal/tui-noops-120x40.json`; the ledger row of R7 names `editor_name_paste_threshold_and_tui_noops` in `apps/cli/tests/terminal_default_renderer.rs` as its proof).
- The relaunched Session starts at the terminal size of the Session that relaunched it. The comparator hands the size over as `CLAUDE_CODE_RELAUNCH_TERMINAL_SIZE`, written `<columns>x<rows>` with each number from 1 to 9999, and it hands the new renderer over as `CLAUDE_CODE_TUI_JUST_SWITCHED`, set to `fullscreen` or `default` (`chunk-8r6n9rta.js`, `chunk-7efwbsvy.js`). Ryuzi uses `RYUZI_RELAUNCH_TERMINAL_SIZE` and `RYUZI_TUI_JUST_SWITCHED` if it hands them over by environment, and the test observes only the relaunched frame.

## Scope

Owns: terminal/renderer-choice.
Touches shared: none.
Out of scope: the fullscreen offer and the failed-start fallback (16), the `tmux -CC` and Windows-over-SSH choices of the comparator's renderer (R6 names only the `tui` setting and the renderer variables), and the effect of the screen-reader mode on the renderer (R40).

## Hints (may be stale)

The comparator's renderer choice is `function gm` in `chunk-2h7h8xbz.js`. Its hosted flag `tengu_pewter_brook` has no counterpart in Ryuzi: the default is fullscreen (ADR 0030).

## Open questions

None.
