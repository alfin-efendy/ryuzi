---
id: f02-terminal-interaction/22
type: story
title: "Replies and wide characters take the reference's cells"
status: ready-for-agent
blocked_by: []
covers: [R13, R14]
areas: [screen/reply-cells]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: Replies and wide characters take the reference's cells

## Outcome

Replies are drawn as rendered Markdown (headings, lists, quotes, tables, code) with the reference's wrapping by cells, and their prose wraps at `maxProseWidth`. Wide characters, emoji sequences and combining marks take the reference's cells in the draft, the transcript and the header. Demo path: Draw a reply of headings, lists, quotes, tables and code with `maxProseWidth` set to 60 and a draft of wide characters at 120x40, and compare each screen with its recording.

## Why

R13 is partial: `tests/fixtures/terminal/reply-wrap-and-markdown-more-120x40.json` and `tests/fixtures/terminal/reply-quote-depth-and-cells-120x40.json` are compared by no test, and `maxProseWidth` is not read. R14 is partial: `tests/fixtures/terminal/editor-hint-graphemes-120x40.json` is compared by no test. Spec: f02-terminal-interaction R13, R14.

## Interfaces

Consumes (exists at this ticket's base):
- The Markdown drawing of replies in `apps/cli/src/adapters/input/tui/markdown.rs` and `apps/cli/src/adapters/input/tui/view.rs`, and the settings reader of `crates/ryuzi-engine/src/adapters/output/settings.rs`, which knows `maxProseWidth` by name only (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's reply with `maxProseWidth` set is recorded as a new fixture under `tests/fixtures/terminal/`, in the form of the existing fixtures of that folder, for the values 60 (valid), 39 (below the minimum of 40) and 60.5 (not an integer). The reply holds a paragraph, a heading, a list, a quote, a table and a code block, each wider than 60 cells. Verify: the file exists, its `comparator` field names build 2.1.337, its `size` is 120x40, and the pull request names the case file and the evidence id of the run.
- [ ] AC2 Given `maxProseWidth` 60 at 120x40, then paragraphs, headings, lists and quotes wrap at 60 cells while tables and code blocks keep the full width, and given 39 or 60.5 the full width is used, as the AC1 fixture records. Verify: a test at the AS2 seam compares the AC1 fixture, with the setting written to Ryuzi's own settings file.
- [ ] AC3 R13: Given the reply recordings `tests/fixtures/terminal/reply-wrap-and-markdown-more-120x40.json` and `tests/fixtures/terminal/reply-quote-depth-and-cells-120x40.json`, then Ryuzi draws the same Markdown rows and the same wrapping by cells. Verify: a test at the AS2 seam compares both fixtures at 120x40.
- [ ] AC4 R14: Given the recording `tests/fixtures/terminal/editor-hint-graphemes-120x40.json`, then wide characters, emoji sequences and combining marks take the same cells in the draft, the editor hint and the header. Verify: a test at the AS2 seam compares that fixture at 120x40.
- [ ] AC5 The ledger rows of R13 and R14 in `ledger.md` have the state `delivered` with the new tests as proof and no gap, `make docs-index` was run and `index.md` is committed. Verify: read both rows, and `make docs-check` prints no failure for the family folder.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Edge cases to pin

- `maxProseWidth` is an integer of at least 40. Any other value is ignored and the prose uses the full terminal width (the reference parses it with `.int().min(40).optional().catch(void 0)`, chunk-w5hzhzjk.js).
- On a terminal narrower than the setting, the terminal width wins: the width used is the smaller of the two (chunk-jqy333nh.js: `Math.min(n-we, r.maxProseWidth??Infinity)`).
- Only the display wraps. The reply text that is sent back to the Provider or stored in the Session gains no line break.
- Ryuzi reads the setting from its own settings files, `~/.ryuzi/settings.json` and `.ryuzi/settings.json` (ADR 0004, ADR 0005). The recording sets the reference's counterpart through the harness's `user_settings`.

## Scope

Owns: screen/reply-cells.
Touches shared: the settings reader (one key read).
Out of scope: the rows of other tickets of this set, and 80x24 comparisons that have no recording at that size.

## Hints (may be stale)

- The probe harness: `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` states its rules (the reference starts only through the harness driver, on loopback, with a scripted mock Provider and nothing under the user's home). The harness launches the reference at 120x40, so the new recording is at that size. `tools/conpty-capture/README.md` lists the step actions.
- Existing tests of these rows: `apps/cli/tests/terminal_default_renderer.rs` and the unit tests in `apps/cli/src/adapters/input/tui/view.rs` and `markdown.rs`.

## Open questions

None.
