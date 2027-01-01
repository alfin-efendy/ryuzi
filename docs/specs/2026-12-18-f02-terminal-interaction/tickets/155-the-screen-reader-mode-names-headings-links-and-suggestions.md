---
id: f02-terminal-interaction/155
type: story
title: "The screen-reader mode says what a heading, a quote, a link and a suggestion list are"
status: ready-for-agent
blocked_by: []
covers: [R40]
areas: [screen-reader/reply-and-suggestions]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 155: The screen-reader mode says what a heading, a quote, a link and a suggestion list are

## Outcome

With a screen reader a reply's headings and quotes say what they are, a link reads its address, and `/` and `@` say how many suggestions there are. Demo path: start `ryuzi --ax-screen-reader`, ask for a reply with a heading and a link, then type `/`.

## Why

Four entries of the changelog change what the mode reads. 2.1.347: "headings and quotes say what they are, `/` and `@` say how many suggestions there are". 2.1.348: "Fixed links in Claude's replies not showing their address in screen reader mode" and "Fixed the timers on shell and agent pages in `/tasks` redrawing every second in screen reader mode". 2.1.345: "Up and Down move through the `/` and `@` suggestions, and Enter runs a command only if you arrow to it or type its full name". Ryuzi reads a reply as its Markdown rows, without an address, and takes the first suggestion on Enter as the decorated menu does. `INK_SCREEN_READER` turns the mode of the drawing library on by itself (chunk-jejvrp4j.js). It stands in the surface list under R40, its name is settled by ADR 0004, and Ryuzi does not read it. Spec: f02-terminal-interaction R40.

## Interfaces

Consumes (exists at this ticket's base):
- The reading of a reply's rows (`reader.rs`), the command menu and the @ list (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, started with `--ax-screen-reader`, when a reply holds headings of three levels, a quote, a nested quote, a named link, a bare address and a link whose label is its address, when `/`, `/he`, `/help` and `@sr` are typed with Down, Up, Enter and Esc after each, and when `/tasks` shows a running command and a running sub-agent for 5 seconds, then the lines and the bytes of each step are recorded. Verify: the new fixture tests/fixtures/terminal/screen-reader-replies-2.1.358-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the reply, then its lines equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given `/` and `@`, then the count and the selected suggestion are read as recorded, and Enter on a part of a name runs nothing unless an arrow chose a command. Verify: the same test.
- [ ] AC4 Given the pages of `/tasks`, then no line is written because only a time changed. Verify: a test with a controlled clock counts the writes over 5 seconds.
- [ ] AC5 The decorated renderers stay the same. Verify: their existing tests pass.
- [ ] AC6 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` with `INK_SCREEN_READER` set to `1`, to `0` and to nothing, without the option and without another variable of the mode, when a reply, `/theme` and a Bash prompt are shown, then the lines and bytes are recorded, and Ryuzi writes the same with the variable under its own name, which it keeps (ADR 0004). Verify: the new fixture tests/fixtures/terminal/screen-reader-by-ink-variable-120x40.json exists, names the reference build, and `make docs-check` accepts it, and a test at the terminal seam compares it.
- [ ] AC7 The ledger row of R40 cites the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: screen-reader/reply-and-suggestions.
Touches shared: `reader.rs`.
Out of scope: lists and questions (154), text fields (156), and the pace at which VoiceOver gets a reply (macOS).

## Open questions

None.
