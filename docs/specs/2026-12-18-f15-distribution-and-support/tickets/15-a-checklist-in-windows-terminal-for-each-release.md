---
id: f15-distribution-and-support/15
type: story
title: "A person checks a release in Windows Terminal with a short list"
status: ready-for-agent
blocked_by: []
covers: [R23]
areas: [certification/checklist]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: A person checks a release in Windows Terminal with a short list

## Outcome

`CONTRIBUTING.md` holds a list of at most fifteen steps that a person goes through in Windows Terminal before a release, in about a quarter of an hour, with the result of the last time. Demo path: open Windows Terminal, go through the list with the release executable and fill in the results.

## Why

The console host that Windows Terminal brings proves the keys and the cells (10, 13, 14, 08). The window itself draws the font and the colours, and it takes some keys before the console host sees them. No program drives it, because a visible window takes the focus of the desktop (product-parity/D51, ADR 0001 as amended on 2027-01-01). Spec: f15-distribution-and-support R23.

## Interfaces

Consumes (exists at this ticket's base):
- The release executable that `make release` builds (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given `CONTRIBUTING.md`, then a section on a release has the list. Each step says what to do, what to see, and which family to tell when it is not so. The steps cover what only the window shows: the glyphs of the prompt, the bullets, the boxes and the spinner in the default font; the light and the dark theme beside the window's own colours; Shift+Enter, Ctrl+V with text and with a picture, Ctrl+C with and without a selection; a selection with the mouse, a right click and a Ctrl+click on a link; the wheel and a smaller and a larger font; a window that is made narrow and wide again during a reply; the tab's title, its progress mark and a notification while another window has the focus; the scrollback after the exit; closing the tab while a Turn runs, and a resume after it. Verify: read the list, and count at most fifteen steps.
- [ ] AC2 Given a step whose expected sight a fixture or an ADR fixes, then it names it. Given one that nothing fixes, then it is compared with the reference in a second tab, started by the person, and the list says so. Verify: read each step.
- [ ] AC3 The list says that it uses a fresh profile, a Workspace made for it and the mock Provider of `tools/mock-provider`, so that it costs nothing and sends nothing. Verify: a person follows the first step from the text alone.
- [ ] AC4 Given the release executable of the day, when a person goes through the list once, then the section holds the date, the commit, the versions of Windows and of Windows Terminal, and the result of each step. A step that fails has a ticket in the family that owns it. Verify: manual: the owner fills the list before the merge.
- [ ] AC5 The gap of R23 in `ledger.md` no longer names the window, and the row names the list. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

No test: a person looks at the window. Everything that a test can see belongs to 08, 13 and 14.

## Edge cases to pin

- Windows Terminal has settings of its own that take keys, such as Ctrl+V. The list assumes its defaults and says which ones matter.
- A PC with two versions of Windows Terminal: the list names the one that was used.

## Scope

Owns: certification/checklist.
Touches shared: `CONTRIBUTING.md`.
Out of scope: other terminals (the screens of VS Code and others are F02's), and further platforms (R24).

## Hints (may be stale)

- The agent writes the list and the section. The steps of AC4 are the owner's, so the pull request waits for him.

## Open questions

None.
