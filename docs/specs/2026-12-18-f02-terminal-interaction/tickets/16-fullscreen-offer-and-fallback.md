---
id: f02-terminal-interaction/16
type: story
title: "The classic renderer offers fullscreen and a failed start turns it off"
status: ready-for-agent
blocked_by: [15]
covers: [R8, R9]
areas: [terminal/fullscreen-offer]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: The classic renderer offers fullscreen and a failed start turns it off

## Outcome

The classic renderer offers a trial of the fullscreen renderer, and remembers the answer across the relaunch it starts. A fullscreen start that dies before it is healthy is recorded, and a second such start turns the fullscreen renderer off for that version, so later launches draw in the classic renderer. Demo path: Start in the classic renderer with `RYUZI_FORCE_FULLSCREEN_UPSELL` set and see the offer, answer it, and kill a fullscreen start twice and see the next launch draw in the classic renderer with its notice.

## Why

R8 is unmeasured: nothing records the fullscreen offer, and Ryuzi has none. R9 is partial: `tests/fixtures/terminal/forced-kill-mid-frame.json` and `tests/fixtures/terminal/reused-pid-old-pending.json` are compared by no test. The terminal members of the forced-kill fixture are ticket 14's, and this ticket compares its relaunch launches and its pending entry. The comparator's variables of R8 are `CLAUDE_CODE_FORCE_FULLSCREEN_UPSELL`, `CLAUDE_CODE_TUI_TRIAL` and `CLAUDE_CODE_TUI_ASKED`. Ryuzi reads them as `RYUZI_FORCE_FULLSCREEN_UPSELL`, `RYUZI_TUI_TRIAL` and `RYUZI_TUI_ASKED` and never reads the `CLAUDE_CODE_` names (ADR 0004). Spec: f02-terminal-interaction R8, R9.

## Interfaces

Consumes (exists at this ticket's base):
- `RYUZI_DISABLE_ALTERNATE_SCREEN` set to a true value, or `RYUZI_NO_FLICKER` set to a false value, chooses the classic renderer, and this is checked first. (from 15)
- `RYUZI_NO_FLICKER` set to a true value chooses the fullscreen renderer, also after a failed fullscreen start. (from 15)
- `/tui fullscreen` and `/tui classic` save the choice in the `tui` setting and relaunch the Session at the same terminal size. (from 15)
- The boot check, its pending entries, its strike counts and its notices (existing, `crates/ryuzi-engine/src/domain/renderer.rs`, `apps/cli/tests/terminal_exit.rs`).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's offer is recorded as a fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures, with the classic renderer selected by `{"tui": "default"}` and `CLAUDE_CODE_FORCE_FULLSCREEN_UPSELL=1`. The launches: (a) the offer's rows and drawn cursor at the first frame, and the value of `fullscreenUpsellSeenCount` in the global state file after exit; (b) the answer `Yes, try it`: the relaunched frame, its notice, its buffer, and `settings.json` and the global state file after exit; (c) the answer `Not now`: the frame after it, and the same two files; (d) a launch with `fullscreenUpsellSeenCount` already 3, to show whether the forced offer still appears; (e) a launch with `CLAUDE_CODE_NO_FLICKER=0` and the forced offer, to show whether it appears. Verify: manual: the fixture exists at 120x40, which is the only size the measuring harness gives; its `conditions` name the pinned build and the steps; the pull request names the recording steps and the build.
- [ ] AC2 Given each launch of AC1's fixture, when Ryuzi is driven with the same keys, settings and files, and `RYUZI_FORCE_FULLSCREEN_UPSELL=1`, then its frame rows, drawn cursor, buffer, `tui` setting and global state file members equal the fixture's, and the relaunch that an answer starts carries the answer in `RYUZI_TUI_TRIAL` or `RYUZI_TUI_ASKED` as the fixture's relaunched frame shows. Verify: a test at the AS2 seam at 120x40 and a test of the files at AS4 through the profile after exit.
- [ ] AC3 Given a fullscreen start killed before the boot check turns healthy, when the next launch starts, then the rows, the buffer, the notice `{productName}'s fullscreen renderer didn't finish starting last time on this machine, so this launch is using the classic renderer.` with its second sentence, and the pending entry kept in the global state file equal the relaunch launches and the member `leftoversObserved` of `forced-kill-mid-frame.json`, with the product name substituted by Ryuzi's (ADR 0003). Given a fullscreen start killed after the boot check turned healthy, then the next launch is fullscreen with no notice. Verify: a test at the AS2 seam at 120x40 and a test of the global state file at AS4.
- [ ] AC4 Given a pending entry of an old launch whose process id a live process now has, then the launch's rows, the buffer and the global state file equal `reused-pid-old-pending.json`, `expected`. Verify: a test at the AS2 seam at 120x40 and a test of the global state file at AS4.
- [ ] AC5 The ledger rows of R8 and R9 in `ledger.md` have the state `delivered` with the tests of AC2 to AC4 as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The settings file and the global state file are also observed at AS4, through the profile after exit. The new recording is at 120x40, so Ryuzi's tests for AC2 run at 120x40.

## Edge cases to pin

- A classic start with a `tui` key in `settings.json` shows no offer unless the forced variable is set (the comparator's order in `chunk-7efwbsvy.js`, `function c8e`, puts the forced variable before the `tui` check).
- A strike is counted for the launch's own version only, and two strikes turn fullscreen off for that version only (`crates/ryuzi-engine/src/domain/renderer.rs`, `STICKY_STRIKES`).

## Scope

Owns: terminal/fullscreen-offer.
Touches shared: none.
Out of scope: the renderer choice and `/tui` (15), the terminal members of the forced-kill fixture (14), and the comparator's hosted flag that makes it offer the trial without the forced variable. Ryuzi has no hosted flag, so its offer appears only when `RYUZI_FORCE_FULLSCREEN_UPSELL` is set.

## Hints (may be stale)

The comparator's offer is `function twe` and its conditions are `function c8e`, both in `chunk-7efwbsvy.js`. The trial and the answer are handed over in `chunk-2h7h8xbz.js` and `chunk-y7wnvg18.js`.

## Open questions

None.
