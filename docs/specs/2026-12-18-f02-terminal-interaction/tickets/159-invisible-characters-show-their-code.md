---
id: f02-terminal-interaction/159
type: story
title: "Invisible characters show as U+ codes unless turned off"
status: ready-for-agent
blocked_by: []
covers: [R54]
areas: [screen/hidden-characters-default]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 159: Invisible characters show as U+ codes unless turned off

## Outcome

A zero-width space in a reply or a tool's result shows as its code without any setting, and a copy holds the code. Demo path: let a command print `a\u200bb`, and read `U+200B` between the letters.

## Why

The changelog of 2.1.353 says "Changed invisible characters to show as `U+` codes, which copied text includes, except on third-party providers; set `CLAUDE_CODE_SHOW_HIDDEN_CHARACTERS=0` to turn this off". Ryuzi shows them only when the variable is set, and only in replies in fullscreen, as 2.1.337 was recorded. Ryuzi shows them for every Provider (ADR 0106, D34): the codes protect the reader from text that hides something, whichever Model wrote it. Spec: f02-terminal-interaction R54.

## Interfaces

Consumes (exists at this ticket's base):
- The markers of hidden characters (`apps/cli/src/adapters/input/tui/hidden.rs`) and the filter for control characters (`printable.rs`, existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with the variable unset, `1` and `0`, in fullscreen and classic, when U+200B, U+200D in and outside an emoji, U+202E, U+00AD, U+FEFF, a tag character and an unassigned code stand in a reply, in code, in a file that Read and Edit show, in a command's output, in a permission prompt, in a file name and in the draft, and when such a row is copied, then the cells, the styles and the copied text are recorded. Verify: the new fixture tests/fixtures/terminal/hidden-characters-2.1.358-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the variable unset or `1`, then each place shows the form that the recording shows with `1`, because the reference may take the mock for a third-party Provider and show nothing while the variable is unset, and emoji sequences and the joiners that a script needs stay as they are. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given `RYUZI_SHOW_HIDDEN_CHARACTERS=0`, then no code is shown, and direction marks and control characters are still taken out of the terminal's output. Verify: the same test, and the tests of `tests/fixtures/terminal/control-characters-120x40.json` pass.
- [ ] AC4 Given a selection over a code, then the copy holds the code as recorded. The next request and the files hold the character itself. Verify: the same test reads the clipboard and the mock's log.
- [ ] AC5 Given a Provider other than Anthropic, then the codes show too. Verify: a test on an OpenAI Model.
- [ ] AC6 The ledger row of R54 cites the fixture and tests and loses the variable as the only switch from its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: screen/hidden-characters-default.
Touches shared: `printable.rs`.
Out of scope: cleaning the prompt on Enter (R78).

## Open questions

None.
