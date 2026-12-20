---
id: f02-terminal-interaction/32
type: story
title: "The footer shows the mode row, the badges and its items"
status: done
blocked_by: [04]
covers: [R30]
areas: [screen/footer]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: The footer shows the mode row, the badges and its items

## Outcome

The footer shows the mode row and `? for shortcuts`, opens the shortcuts panel on `?` in an empty draft, shows the badges that `footerLinksRegexes` match, and lets the user move to and open its items. Demo path: Press `?` in an empty draft, put `footerLinksRegexes` in the user settings, let a reply match it, then move to the badge with the Footer keys and open it.

## Why

R30 is partial: the footer badges, the behaviour of the Footer context's actions and the two footer variables are not built. The mode row, `? for shortcuts` and the shortcuts panel are delivered. Spec: f02-terminal-interaction R30.

## Interfaces

Consumes (exists at this ticket's base):
- The mode row, the `? for shortcuts` hint and the shortcuts panel, compared by `apps/cli/src/adapters/input/tui/tests/shortcuts.rs` against `tests/fixtures/terminal/shortcuts-panel-120x40.json` (existing).
- The Footer context of the key action table, with its default keys (from 04).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's footer badges and footer variables are recorded as fixtures under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. The cases are: a reply that matches one entry of `footerLinksRegexes` in the user settings; six matching replies in a row; a setting with one invalid pattern and one valid pattern; `/clear` after a badge; the same setting written only in the project's settings file; each key of the Footer context (`footer:up`, `footer:down`, `footer:previous`, `footer:next`, `footer:openSelected`, `footer:clearSelection`, `footer:close`, `footer:dismiss`) on a selected badge; and a launch with each of `CLAUDE_CODE_FOOTER_INDICATOR` and `CLAUDE_CODE_HIDE_SETTINGS_HINT` set. Where opening a badge would start another program, the recording stops before that step and says so. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the user settings hold `footerLinksRegexes` and a reply or tool result matches an entry, then the footer shows the badge as AC1's recording shows it. Given six matches, then at most five badges show and the oldest is displaced. Given `/clear`, then the badges go. Given the same setting only in `.ryuzi/settings.json` or `.ryuzi/settings.local.json` (ADR 0005), then no badge shows. Verify: a test at the AS2 seam compares the rows and styles of AC1's recordings at 120x40, and at 80x24 for the rows that depend on the width.
- [ ] AC3 With a `footerLinksRegexes` badge visible, Down, Right, Down, x and the separate sequence Ctrl+N, Ctrl+P, Ctrl+N, x leave the badge unselected. Match the recorded footer, draft and cursor after each key. A `?` enters a non-empty draft and opens shortcuts in an empty one. Verify: compare `footer_arrows` and `footer_history` at AS2 with `footer-badges-120x40.json` (`cases.select`, `cases.alt` and the navigation control `cases.nav`) and `shortcuts-panel-120x40.json`.
- [ ] AC4 Given `RYUZI_FOOTER_INDICATOR` or `RYUZI_HIDE_SETTINGS_HINT` is set (ADR 0004 names the comparator's `CLAUDE_CODE_FOOTER_INDICATOR` and `CLAUDE_CODE_HIDE_SETTINGS_HINT` so; Ryuzi never reads the `CLAUDE_CODE_` names), then the footer equals AC1's recording for that variable. A variable whose recording shows no change leaves the footer as it is. Verify: a test at the AS2 seam sets each Ryuzi variable and compares the recording.
- [ ] AC5 The ledger row of R30 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. While the owner's answer on the PR badge and `prUrlTemplate` is open, the gap names only those two. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit. The harness fixes the screen at 120x40, so a width case is recorded by a resize step inside the launch, as `tests/fixtures/terminal/shortcuts-panel-120x40.json` records its `sh-narrow` launches.

## Edge cases to pin

- `footerLinksRegexes` holds an entry that is not a valid pattern: the reference's schema drops that entry (`chunk-w5hzhzjk.js`), so the other entries still match. AC1's recording confirms it.

## Scope

Owns: screen/footer.
Touches shared: none.
Out of scope: the footer items another family owns (the task pill, the agents hint and the artifacts item: F12, F14); the rows of other tickets of this set; the PR badge and `prUrlTemplate`, which wait for the owner's answer given with this ticket's report.

## Hints (may be stale)

The setting's text in `chunk-w5hzhzjk.js` says the badges are read from user, flag and managed settings only, that at most five render, and that `/clear` removes them. `prUrlTemplate` is the template of the PR badge, the first badge, with the placeholders `{host}`, `{owner}`, `{repo}`, `{number}` and `{url}`. The matching code is in `chunk-7efwbsvy.js` (`footerLinksRegexes`).

## Open questions

None.
