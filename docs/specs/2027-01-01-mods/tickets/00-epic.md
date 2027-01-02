---
id: mods/00
type: epic
title: "Existing mods of Claude Code run in Ryuzi"
status: approved
approved: "2027-01-02 by alfin-efendy"
approved_digest: "sha256:a78fc2480cf0b9356390344b671646b6a92f463be4ec5a6f4c258272962cf364"
spec: docs/specs/2027-01-01-mods/spec.md
spec_digest: "sha256:62878d4f5680b2e3c6a03a29334e43cf04f614d0d0acb4fdb6c4dc8a7d9c7637"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Existing mods of Claude Code run in Ryuzi

## Outcome

A user installs a plugin whose mod was written for Claude Code 2.1.358. The mod runs in Ryuzi as it does there, with its panes, its band and its commands. Where the mod uses a part that Ryuzi does not have, the install says so. Demo path: install `claude-security` from its public marketplace, start a scan on a wide screen, and watch its map beside the transcript.

## Why

Ryuzi loads plugins today and ignores their mods without a word. This is the first of three specs on mods. Spec: mods Summary, Intent and success, Rollout.

## Success criteria

- SC1: the live map of `claude-security` is shown at 160 by 40 and at 100 by 40 (ticket 44).
- SC2: the pane and the commands of `code-modernization` work (ticket 45).
- SC3: every part of the contract has a test that sees its effect (ticket 43, fed by every ticket before it).
- SC4: a Session without a mod starts no JavaScript engine and no thread for mods (ticket 01).
- SC5: a typed letter appears within 100 ms while a mod loops, and the loop ends after 5 seconds (ticket 43, built by 14 and 24).

## Binding constraints

The limits:

| Limit | Value |
|---|---|
| One file of a mod; a mod with all its imports | 1 MiB; 8 MiB |
| Loading of all mods before the first prompt goes | 10 s |
| Own time of a hook; of its `.catch` | 40 s; 15 s |
| Time to stop after `next.signal` aborts | 5 s |
| One stretch without giving way | 5 s |
| Memory of one mod | 128 MiB |
| Waiting for calls on `$` within one `ui.render` hook; within one `tool.call` hook | 30 s; 20 minutes |
| `turn.start` of an agent holds its first request | 3 s |
| `session.end`, all mods together | 1.5 s |
| Matcher | 8 levels, 256 values, 64 KiB for one text |
| Tree of one place | 100,000 characters of text, and another 100,000 in the values of Inputs |
| Tree of one place, count and depth | 20,000 elements, 64 levels |
| A key, a path or another name in a tree | 10,000 characters |
| Raster | 1 to 512 columns, 1 to 256 rows |
| Pane id; title | 1 to 64 characters of `A-Z a-z 0-9 _ -`; 4,096 characters |
| The `value` of a pane that closes | 100,000 characters |
| `$.fs`, one read or write | 4 MiB |
| `$.store`, one plugin | 4 MiB of JSON |
| `$.state` | 100,000 characters a value, 256 values and 400,000 characters a plugin |
| `$.ui.log` | 2,000 characters drawn, 10,000 in the debug log |
| `$.ui.toast`, `$.ui.status` | 2,000 characters |
| Toasts | 50 on the screen, 50 waiting |
| Panes that Ryuzi remembers as opened by the user | 64 |
| Shortest time of `$.clock.every` | 1 ms |

A hook's own time does not count while it waits for `next` or for a call on `$`. Waiting for `$.clock.sleep` does count.

- Names, fields and answers are those of Claude Code 2.1.358
- Every text that Ryuzi shows is its own (ADR 0025, ADR 0079).
- Mods come from Ryuzi's own folders and from `--plugin-dir`, never from another installation's profile.
- No file of the two published mods enters this repository. `claude-security` has a licence that does not allow it.
- JavaScript engines stay in output adapters
- The test `only_the_adapter_names_the_engine` covers the new adapter too.
- New dependencies are Oxc 0.165.1 (parser, semantic, transformer, codegen) and taffy 0.17.0 (flexbox only), or later versions. `cargo deny` must pass with them.

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 A mod in one JavaScript file runs in a print run | story | none | M | medium | review |
| 1 | 23 The right column takes more than the changes of `/diff` | task | none | M | medium | review |
| 2 | 02 A mod that uses what Ryuzi lacks still runs | story | 01 | S | low | review |
| 2 | 03 A mod in TypeScript loads with the files it imports | story | 01 | M | medium | review |
| 3 | 04 A mod that cannot load says why, and the switches keep mods off | story | 02, 03 | M | medium | review |
| 3 | 07 A mod finds the globals of the contract and no others | story | 02 | M | low | review |
| 3 | 18 A mod works with files | story | 02 | M | medium | review |
| 3 | 19 A mod keeps values between Sessions | story | 02 | S | medium | review |
| 3 | 20 A mod keeps state while the program runs | story | 02, 03 | M | low | review |
| 4 | 05 The shell loads mods behind its first screen | story | 04 | M | medium | review |
| 4 | 06 Installing a plugin names its mod and what Ryuzi lacks | story | 04 | M | low | review |
| 4 | 21 State that lasts with the conversation | story | 20 | M | medium | review |
| 5 | 08 A mod changes or drops a prompt before it becomes a Turn | story | 05 | M | high | review |
| 5 | 17 A mod reads its options, the settings and the release | story | 06 | M | low | review |
| 5 | 42 An update and the panel of `/plugin` warn about a mod | story | 06 | S | low | review |
| 6 | 09 A hook that fails or takes too long is skipped | story | 07, 08 | M | high | review |
| 7 | 10 A mod stands around a tool call | story | 09 | M | high | review |
| 7 | 11 A mod hears Turns begin and end and adds a line to an answer | story | 09 | M | medium | review |
| 7 | 13 A mod hears the end of a Session | story | 09 | S | low | review |
| 7 | 14 A mod that hangs or fills the memory is switched off | story | 09 | S | medium | review |
| 7 | 15 A mod adds slash commands and hears those that run | story | 09 | M | medium | review |
| 7 | 16 A mod waits and repeats with timers | story | 07, 09 | S | low | review |
| 8 | 12 Mods hear sub-agents and a workflow's agents | story | 10, 11 | M | medium | review |
| 8 | 22 A mod sends a prompt, fills the prompt box and stops a Turn | story | 11, 15 | M | medium | review |
| 8 | 24 A mod opens a pane beside the transcript | story | 05, 08, 14, 23 | M | high | review |
| 9 | 25 Boxes are laid out as the contract says | story | 24 | M | medium | review |
| 9 | 26 Texts wrap and take the colours of the theme | story | 24 | S | low | review |
| 9 | 29 Code in a pane looks as code in the transcript | story | 24 | S | low | review |
| 9 | 30 A mod paints a picture of cells | story | 24 | M | medium | review |
| 9 | 31 A pane follows its state and its width | story | 16, 20, 24 | M | medium | review |
| 9 | 39 A mod shows a toast, a status and a line in the transcript | story | 24 | M | low | review |
| 10 | 27 The user presses buttons in a pane | story | 26 | M | medium | review |
| 11 | 28 The user types into a field of a pane | story | 27 | S | low | review |
| 11 | 32 Several panes and the changes of `/diff` share one column | story | 27 | M | medium | review |
| 11 | 35 A mod hears that its pane closes and can keep it open | story | 27 | S | low | review |
| 11 | 36 A pane scrolls and answers the pointer | story | 25, 27 | M | low | review |
| 11 | 38 A mod writes into the hint line under the prompt | story | 27, 31 | S | low | review |
| 12 | 33 A pane stands above the prompt on a narrow or classic screen | story | 32 | M | medium | review |
| 12 | 41 A reload starts a mod anew, and a switched-off plugin takes its mod along | story | 13, 16, 21, 32, 35 | M | medium | review |
| 13 | 34 A pane that the user asked for opens at any width | story | 15, 33 | S | low | review |
| 13 | 37 A mod has rows of its own above the prompt | story | 28, 31, 33, 36 | M | medium | review |
| 14 | 40 The screen reader hears what mods draw | story | 35, 37, 38, 39 | S | medium | review |
| 15 | 43 Every part of the contract has its test, and the bounds hold | task | 12, 17, 18, 19, 21, 22, 25, 29, 30, 34, 40 | M | medium | review |
| 16 | 44 `claude-security` shows its live map | task | 43 | S | medium | review |
| 16 | 45 `code-modernization` opens its pane and its commands work | task | 43 | S | medium | review |

16 waves; at most 6 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 01, 05, 12 |
| R2 | 03 |
| R3 | 01, 17 |
| R4 | 01 |
| R5 | 05 |
| R6 | 06, 42 |
| R7 | 04 |
| R8 | 04 |
| R9 | 41 |
| R10 | 13 |
| R11 | 02, 06 |
| R12 | 08 |
| R13 | 09, 10 |
| R14 | 01, 10, 16 |
| R15 | 14, 41 |
| R16 | 07, 16 |
| R17 | 08, 10, 11, 12, 13, 15, 24, 35, 37, 38 |
| R18 | 12 |
| R19 | 10 |
| R20 | 15, 16, 17, 18, 19, 20, 22, 43 |
| R21 | 18, 22 |
| R22 | 17 |
| R23 | 15 |
| R24 | 22 |
| R25 | 20, 21 |
| R26 | 24, 33, 34 |
| R27 | 23, 32 |
| R28 | 37 |
| R29 | 38 |
| R30 | 24 |
| R31 | 24, 25, 26, 27, 28, 29, 30, 36 |
| R32 | 27, 28, 36, 37 |
| R33 | 31 |
| R34 | 39 |
| R35 | 40 |
| R36 | 43 |
| R37 | 30 |
| R38 | 30 |
| SC1 | 44 |
| SC2 | 45 |
| SC3 | 43 |
| SC4 | 01 |
| SC5 | 43 |
| S1 | 24, 27, 32, 36 |
| S2 | 32 |
| S3 | 33 |
| S4 | 37 |
| S5 | 39 |
| S6 | 06, 42 |

## Risks and gates

High risk, so a person reads the change before it is merged:

- 08, 09 and 10: a mod may change or stop a prompt and a tool call. A mistake here lets a call pass the permission rules, or loses a prompt.
- 24: the shell draws what other code gives it. A mistake here holds the screen or writes control characters to the terminal.

Tickets that run alone in the main checkout, because they need a real Provider or the installed plugins: 44 and 45. Each run costs tokens and needs the owner's yes before it starts.

Tickets that wait for another spec, and stay `draft` until then:

- 41 waits for f10-extensions-and-hooks/40, 35 and 71.
- 42 waits for f10-extensions-and-hooks/36, 70 and 71.

What an implementer should know before the first ticket:

- The conhost tests of the seam AS2 are marked `#[ignore]`, and CI does not run them. The implementer runs them with `--ignored`, with `RYUZI_TEST_ROOT`, `TEMP` and `TMP` outside the repository, and puts the result into the pull request.
- CI fails on code that nothing uses. A ticket adds a part of the port only with the event or the call that uses it.
- Recordings of the reference build use its executable with a fresh profile and loopback addresses only. The vendor's files stay outside the repository.
- Every ticket from 03 on marks the names that it builds in the table of 02 and adds them to the coverage list. Each noun, event group and element has its own block of lines, so that two tickets at once do not meet.

The agent's calls:

- One epic with 45 tickets. The spec is the first of three already, and its parts share the port, the chain and the painter.
- Ticket 01 withdraws f10-extensions-and-hooks/73, as the Rollout of the spec says. The ticket set of F10 then needs the owner's approval again.
- Where the spec leaves a drawing or an output of a print run open, the ticket that builds it records the reference first and follows the recording.
- 23 is a refactor without an effect of its own. It is apart from 24 so that a reviewer can see that `/diff` did not change.

## Out of scope

- The second spec, in which the Model writes mods. It holds the question before such a mod runs, `plugin test`, the checks of `plugin validate` and the skill `plugin-authoring`. The elements Select, Link, Markdown and Progress belong to it too.
- The third spec: the other nouns and members of `$`, the other events, `classic.*`, patterns, hooks on other mods, the other places on the screen, and Client, Image and WebAssembly.
- Elements and nouns that only a desktop or a phone draws.
- The commands of settings hooks that the two published plugins also bring. Tickets of F10 build them.
- `/config` as a menu.
