---
id: f02-terminal-interaction/00
type: epic
title: "Cut the open work of F02 terminal interaction into tickets"
status: approved
approved: "2027-01-01 by alfin-efendy"
approved_digest: "sha256:aafde12d312c9427d16007288e39e996236247f4b8066a8bc19aede39ab06511"
spec: docs/specs/2026-12-18-f02-terminal-interaction/spec.md
spec_digest: "sha256:229836340ad5d72d8b96c7e5be6a33cae534a956e2423e56aeea6d6e85c7e702"
method: flow
tracker: local
tracker_container: ""
tracker_key: ""
tracker_url: ""
---

# 00: Cut the open work of F02 terminal interaction into tickets

## Outcome

A terminal user's reviewer finds, for each open requirement of F02, the tickets that build it, and for each delivered requirement the record that it is done. Demo path: `tickets.mjs plan --list` on this folder shows every requirement that is not withdrawn covered.

## Why

The open work of the family, cut from its approved spec. Spec: f02-terminal-interaction Summary, Requirements. Plan: docs-restructure-parity-audit R15.

## Success criteria

- SC1: an agent picks any row of `research/surface.md` and finds its requirement, and for an `in` requirement its state, proof or gap, and ticket (ticket 01 for work delivered before the plan, otherwise the ticket in the ledger).
- SC2: `spec.mjs check` and `make docs-check` pass for this folder (ticket 01).

## Binding constraints

- The scope values, the ledger states, the proof forms, the reference evidence form, the surface item kinds and forms, and the citation forms are those of the root spec [product-parity](../../2026-12-17-product-parity/spec.md), unchanged.
- The reference is the reference build 2.1.337, outside the repository. Its binary is never run to write this spec.
- The verification sample of this family is at least 20 rows (product-parity Constraints).
- The comparison terminal is conhost under `tools/conpty-capture/` until the Windows Terminal certification (ADR 0001, product-parity/D33). No AS2 result before it is a Windows Terminal result.
- The reference's default renderer is fullscreen (ADR 0030).

## Plan

| Wave | Ticket | Type | Blocked by | Size | Risk | Gate |
|---|---|---|---|---|---|---|
| 1 | 01 Delivered before this plan | task | none | XS | low | review |
| 1 | 02 Keys are decoded as the reference decodes them | story | none | M | medium | review |
| 1 | 08 The draft is edited in the external editor and prefilled at launch | story | none | S | low | review |
| 1 | 10 The draft completes emoji shortcodes | story | none | M | low | review |
| 1 | 14 The exit and kill recordings are compared | story | none | S | low | review |
| 1 | 15 The renderer variables and /tui follow their recordings | story | none | M | medium | review |
| 1 | 17 The theme picker previews, saves and restores a theme | story | none | M | medium | review |
| 1 | 21 The header path matches its recordings | story | none | S | low | review |
| 1 | 22 Replies and wide characters take the reference's cells | story | none | S | low | review |
| 1 | 23 A tool call row wider than the screen wraps as the reference wraps it | story | none | S | low | review |
| 1 | 28 Messages are stamped and animations can be reduced | story | none | S | low | review |
| 1 | 29 The spinner row and the completion row match their recordings | story | none | M | low | review |
| 1 | 33 /color sets the prompt bar colour | story | none | S | low | review |
| 1 | 34 The terminal title follows the Session and a progress bar is written | story | none | S | low | review |
| 1 | 36 The screen-reader mode draws flat output | story | none | M | medium | review |
| 1 | 37 /terminal-setup installs the newline binding and the terminal is identified | story | none | M | medium | review |
| 1 | 38 The question dialog pages through its questions | story | none | S | low | review |
| 1 | 39 The screen diagnostic variables log frame timing and record the terminal | story | none | S | low | review |
| 1 | 40 Mobile push, the feedback survey, push-to-talk and cloud artifacts | story | none | M | low | review |
| 1 | 41 Give 16 environment variables one owner each in the surface lists | task | none | S | low | review |
| 1 | 42 The draft marks misspelled words | story | none | M | medium | review |
| 1 | 43 The draft and transcript reveal hidden characters | story | none | S | low | review |
| 1 | 53 Terminal glyphs fall back when Unicode support is unmarked | story | none | S | low | review |
| 1 | 54 Windows Terminal reports native Shift+Enter support after the kitty query | story | none | S | medium | review |
| 1 | 56 Submitted command backgrounds end at the recorded cell | story | none | S | low | review |
| 1 | 72 Wait for the compared terminal rows under load | task | none | M | low | review |
| 1 | 78 Give Vim first use of Esc and distinguish Ctrl+Y from a put | story | none | M | medium | review |
| 1 | 79 Route Ctrl+P and Ctrl+N through suggestions and queued prompts | story | none | M | medium | review |
| 1 | 80 Keep paging and selection keys with the active renderer | story | none | M | medium | review |
| 1 | 81 Use the bindings profile in the tour and resume lists | story | none | M | medium | review |
| 1 | 82 Use the bindings profile for question answers and paste hints | story | none | M | medium | review |
| 1 | 83 Read questions and grouped calls in screen-reader mode | story | none | M | medium | review |
| 1 | 84 Review cleaned prompts before queuing and respect shell mode | story | none | M | medium | review |
| 1 | 85 Share the detailed clock and check terminal integration after the merges | task | none | M | low | review |
| 1 | 86 Open and close a result in the transcript with a click | story | none | M | medium | review |
| 1 | 87 Move the draft cursor with a click | story | none | M | medium | review |
| 1 | 88 Determine how Ryuzi draws Mermaid fences in replies | spike | none | M | medium | decision |
| 1 | 97 Ask for a Session title until one titled reply arrives | story | none | M | medium | review |
| 1 | 98 Keep a selection below the transcript in place while the transcript scrolls | story | none | M | medium | review |
| 1 | 99 Open a reopened Session's file results as they open live | story | none | M | medium | review |
| 1 | 103 Read detailed rows, file results and older shell output in screen-reader mode | story | none | M | medium | review |
| 1 | 104 Move the link opener beside the engine's browser opener | task | none | S | medium | review |
| 1 | 109 Share the terminal helpers that are written twice | task | none | M | low | review |
| 1 | 110 Wait for the compared change in the selection, exit and menu replays | task | none | M | low | review |
| 1 | 111 A click that brings the window to the front chooses nothing | story | none | M | high | review |
| 1 | 113 Tool and file text reaches the terminal without control characters | story | none | M | high | review |
| 1 | 114 The Workflow call row and the teammate view keep their wraps | story | none | S | low | review |
| 1 | 116 A missing tool's error stays in the detailed transcript | story | none | S | low | review |
| 1 | 118 Long table cells wrap inside their column | story | none | M | medium | review |
| 1 | 119 A group names calls of other tools as recorded | story | none | M | medium | review |
| 1 | 120 A digit toggles an option of a several-choice question | story | none | S | low | review |
| 1 | 121 Digits choose in the fullscreen offer and the exit dialog | story | none | S | medium | review |
| 1 | 124 Composer and renderer tests wait for the frame they compare | task | none | M | low | review |
| 1 | 126 The text of a dropped prompt asks for no title | bug | none | S | medium | review |
| 1 | 127 TaskStop and the worktree tools have their own rows | story | none | S | low | review |
| 1 | 129 A long Model list shows and pages its hidden rows | story | none | S | low | review |
| 1 | 130 The Yes and No answers of /permissions take a click | story | none | S | high | review |
| 1 | 132 A plan's tables fit the screen | story | none | S | low | review |
| 1 | 133 A line after a list item stays in the item | bug | none | S | low | review |
| 1 | 134 The screen-reader mode reads tables and Agent calls as the reference does | story | none | M | medium | review |
| 1 | 137 MCP and web fetch sends stop at a timeout | task | none | S | medium | review |
| 1 | 138 Tests in five terminal targets wait for their frame | task | none | M | low | review |
| 1 | 140 Bold and italic text in a reply is drawn bold and italic | story | none | S | low | review |
| 1 | 141 Every theme draws the greys, code and diffs of 2.1.358 | story | none | M | low | review |
| 1 | 142 A table inside a list is a table, and a link ends before wide text | story | none | M | low | review |
| 1 | 143 The classic renderer prints every line of a reply once | story | none | S | medium | review |
| 1 | 144 A pasted picture reaches the OpenAI-shaped Providers | story | none | M | medium | review |
| 1 | 145 A recalled prompt and a resumed Session keep their pictures | story | none | M | low | review |
| 1 | 146 Undo, the stash and Up keep every draft | story | none | M | low | review |
| 1 | 147 A copy holds the selected text, once and in order | story | none | M | medium | review |
| 1 | 148 Shift+Left and a Shift-click select text without a drag | story | none | M | low | review |
| 1 | 149 The lists of /permissions, /memory, /hooks and /mcp take a click | story | none | M | medium | review |
| 1 | 150 The lists of /plugin, /skills, /rewind, /resume and /export take a click | story | none | M | medium | review |
| 1 | 151 Ctrl+C or Ctrl+D pressed twice leaves every prompt and form | story | none | S | medium | review |
| 1 | 152 A new menu takes keys and clicks as soon as the reference's does | story | none | M | high | review |
| 1 | 153 Every dialog names its keys in lower case | story | none | M | low | review |
| 1 | 154 The screen-reader mode answers every list by number | story | none | M | medium | review |
| 1 | 155 The screen-reader mode says what a heading, a quote, a link and a suggestion list are | story | none | M | low | review |
| 1 | 156 The screen-reader mode takes a note at a permission prompt and edits its text fields | story | none | M | medium | review |
| 1 | 157 An open dialog dims the transcript, and a link shows its address under the pointer | story | none | M | low | review |
| 1 | 158 A wide table or code block scrolls sideways | story | none | M | medium | review |
| 1 | 159 Invisible characters show as U+ codes unless turned off | story | none | S | low | review |
| 1 | 160 A desktop notification names the Session and the start of the reply | story | none | S | low | review |
| 1 | 161 Shift+Up and Shift+Down raise and lower the effort | story | none | S | low | review |
| 1 | 162 The task list stands under the spinner, and Ctrl+T hides it | story | none | M | low | review |
| 1 | 163 Thumbnails, the hand pointer and the system's reduce motion on macOS and Linux | story | none | M | low | review |
| 1 | 164 Meta+T turns thinking over and Meta+O turns fast mode over | story | none | S | low | review |
| 1 | 165 The keybindings file reaches the agents view and the footer, and its faults are logged | story | none | M | low | review |
| 1 | 166 The answer field of a question takes lines and editing keys | story | none | S | low | review |
| 1 | 167 The focus view shows one summary for a whole Turn | story | none | S | low | review |
| 1 | 168 Refused calls join their group, and agents of one reply are one tree | story | none | M | low | review |
| 1 | 169 A diff marks a file without a last line end and wraps its long lines | story | none | S | low | review |
| 1 | 170 The status line's input names the worktree and the agent | story | none | S | low | review |
| 1 | 171 The footer shows the pull request of the branch | story | none | M | medium | review |
| 1 | 172 The diff sidebar keeps its width and its base for the next launch | story | none | S | low | review |
| 1 | 173 A small window hides no choice, name or letter | story | none | M | medium | review |
| 1 | 174 A split mouse report types nothing, Vim parts two scripts, and Ctrl+B works at once | story | none | S | low | review |
| 1 | 175 Six small differences of the screen are gone | story | none | S | low | review |
| 1 | 176 Every tool's rows are compared in the verbose, detailed and wrapped views | story | none | M | low | review |
| 1 | 177 The stamp of a reply is right in a zone with summer time and after a resume | story | none | S | low | review |
| 1 | 178 The spinner takes its tips from every place and names the effort | story | none | M | low | review |
| 1 | 179 Deleted text comes back, and a click moves the cursor, in every state of the composer | story | none | M | low | review |
| 1 | 180 A slow or broken spell checker holds nothing up | story | none | S | low | review |
| 1 | 181 Every list and panel draws plain glyphs in a terminal that is not known to show Unicode | story | none | M | low | review |
| 1 | 182 Mermaid flowcharts and sequence diagrams of every form are compared | story | none | M | low | review |
| 1 | 183 A Mermaid fence at a limit, while it streams in and after a resize is compared | story | none | M | medium | review |
| 1 | 184 Ctrl+B at a tool server's call acts as recorded, and a waiting attach takes Ctrl+C and Ctrl+B d | story | none | S | low | review |
| 1 | 185 The screen-reader mode asks every question of two answers by letter | story | none | S | high | review |
| 1 | 186 A prompt that is sent at once leaves the running call going in the background | story | none | M | medium | review |
| 2 | 03 A key runs the action its context binds it to | story | 02 | M | medium | review |
| 2 | 16 The classic renderer offers fullscreen and a failed start turns it off | story | 15 | M | medium | review |
| 2 | 18 Custom themes and the highlighting toggle work | story | 17 | M | low | review |
| 2 | 19 A first launch shows the theme picker and the other first-run screens | story | 17 | M | medium | review |
| 2 | 20 Colours follow the terminal's support and the colour variables | story | 17 | S | low | review |
| 2 | 35 Notifications, announcements and break nudges are shown | story | 37 | M | low | review |
| 2 | 52 The question dialog shows option previews and takes notes | story | 38 | M | medium | review |
| 2 | 74 Clean invisible characters on Enter and hold prompts for review | story | 43 | M | medium | review |
| 2 | 89 Keep the original fence when Mermaid drawing falls back | story | 88 | S | medium | review |
| 2 | 100 Ask the Combo target that answered for the Session title | story | 97 | S | medium | review |
| 2 | 101 Copy every wrapped text without the line breaks of the screen | story | 98 | M | medium | review |
| 2 | 105 Paste the clipboard or clear a selection with a right click | story | 98 | S | medium | review |
| 2 | 112 A click on an option with a URL in its label chooses it | story | 111 | S | medium | review |
| 2 | 115 Screen-reader mode reads the background entries | story | 113 | M | medium | review |
| 2 | 117 Wrapped call rows and command echoes start where recorded | story | 114 | S | low | review |
| 2 | 122 Dialogs record their option cells while they draw | task | 121 | M | medium | review |
| 2 | 128 The focus view counts calls of other tools | story | 127 | S | low | review |
| 2 | 131 The option under the pointer is marked | story | 129, 130 | M | medium | review |
| 2 | 135 The screen-reader mode asks yes or no | story | 130 | M | high | review |
| 2 | 139 More tests no longer depend on the computer's load | task | 138 | M | low | review |
| 3 | 04 Every other context has the reference's default keys | story | 03 | M | low | review |
| 3 | 06 The composer matches its editing, paste and clearing recordings | story | 03 | M | low | review |
| 3 | 07 The composer searches the history, stashes the draft and undoes edits | story | 03 | M | low | review |
| 3 | 09 Images are pasted into the draft and drawn inline | story | 03 | M | medium | review |
| 3 | 11 The draft enters Vim modes and shows the current mode | story | 03 | M | medium | review |
| 3 | 12 Enter queues a draft while a Turn runs and Ctrl+X Enter sends it at once | story | 03 | S | low | review |
| 3 | 13 The composer enters shell mode on a leading ! | story | 03 | M | medium | review |
| 3 | 55 Choose how to carry the syntax highlighter and its grammars | spike | 18 | M | medium | decision |
| 3 | 57 The effort indicator returns after a key notice expires | story | 03 | S | medium | review |
| 3 | 60 Repeating the stop chord stops running background work | story | 03 | S | medium | review |
| 3 | 65 Draw Edit result lines and changed words even with highlighting off | story | 18 | M | medium | review |
| 3 | 90 Prepare Mermaid drawings for the reply renderer | task | 89 | M | high | review |
| 3 | 102 Select a whole URL with a double click | story | 101 | S | low | review |
| 3 | 123 Share the click helpers of the tests | task | 112, 122 | M | low | review |
| 3 | 136 A command's own colours are drawn | story | 128, 133 | M | high | review |
| 4 | 05 The keybindings file rebinds, unbinds and chords actions | story | 03, 04 | M | medium | review |
| 4 | 24 Verbose output and the detailed transcript show full results and reply times | story | 04 | M | low | review |
| 4 | 26 Keys scroll the fullscreen transcript and preserve partial rows | story | 04 | M | medium | review |
| 4 | 30 The status line runs its command and draws its output | story | 11 | M | medium | review |
| 4 | 32 The footer shows the mode row, the badges and its items | story | 04 | M | low | review |
| 4 | 44 Vim motions and finds move through the draft | story | 11 | M | medium | review |
| 4 | 61 Run the published highlighter on demand within time and memory bounds | task | 55 | M | high | review |
| 4 | 68 Ctrl+C asks before cancelling a dialog and Esc cancels at once | story | 04 | M | medium | review |
| 4 | 69 Ctrl+Y puts deleted text back in the draft | story | 06, 07 | M | medium | review |
| 4 | 91 Draw Mermaid participants and messages between them | story | 90 | M | medium | review |
| 4 | 93 Draw simple Mermaid flowcharts in the available columns | story | 90 | M | medium | review |
| 4 | 106 Open a URL anywhere on the screen with Ctrl or Alt and a click | story | 102, 104, 105 | S | medium | review |
| 4 | 125 Scrolling, selection and tool row tests wait for their frame | task | 123 | M | low | review |
| 5 | 25 The /focus command toggles focus view | story | 03, 24 | S | low | review |
| 5 | 27 The mouse selects and copies text in the fullscreen renderer | story | 03, 26 | M | medium | review |
| 5 | 31 subagentStatusLine draws a line for each background agent | story | 30 | M | medium | review |
| 5 | 45 Vim operators edit motions and visual selections | story | 44 | M | medium | review |
| 5 | 48 The fullscreen transcript remembers the diff sidebar | story | 24 | S | medium | review |
| 5 | 49 Brief mode shows messages sent through SendUserMessage | story | 03, 24 | M | low | review |
| 5 | 50 The mouse wheel follows the selected speed and acceleration | story | 26 | M | medium | review |
| 5 | 51 The /statusline command delegates setup from the shell prompt | story | 30 | S | medium | review |
| 5 | 58 The /powerup list teaches available features and remembers progress | story | 24 | M | medium | review |
| 5 | 62 Resolve reference aliases and register grammars on first use | task | 61 | M | medium | review |
| 5 | 70 Record the stop chord during a Turn and the background exit hint | task | 60, 68 | M | medium | review |
| 5 | 71 Compare Ctrl+P and Ctrl+N with the arrows inside a multiline draft | task | 32, 69 | S | low | review |
| 5 | 73 Show reply and completion times in the configured IANA zone | story | 24 | M | medium | review |
| 5 | 75 Browse and remove images in a question’s text option | story | 09, 52, 68 | M | medium | review |
| 5 | 76 Count Bash reads and searches in the grouped tool row | story | 23, 24 | M | medium | review |
| 5 | 92 Draw Mermaid self messages, notes and numbered exchanges | story | 91 | M | medium | review |
| 5 | 94 Route Mermaid branches and retry crowded layouts | story | 93 | M | medium | review |
| 5 | 107 Choose an option of a question, permission or plan prompt with a click | story | 106 | M | high | review |
| 6 | 46 Vim operators select inner and surrounding text objects | story | 45 | M | medium | review |
| 6 | 59 Banner and step offers open the lesson tour after onboarding | story | 24, 58 | S | medium | review |
| 6 | 63 Apply the reference grammar rules and measure work per call | task | 62 | M | medium | review |
| 6 | 95 Draw Mermaid return paths and subgraph summaries | story | 94 | M | medium | review |
| 6 | 108 Choose an option of a command's dialog with a click | story | 107 | M | medium | review |
| 7 | 47 Vim puts saved text back and repeats or undoes a change | story | 07, 46 | M | medium | review |
| 7 | 64 Draw fenced reply blocks in the recorded colours | story | 63 | M | medium | review |
| 7 | 66 Colour context and additions in Edit results by theme and colour level | story | 63, 65 | M | medium | review |
| 7 | 96 Verify Mermaid replies with both diagram kinds active | task | 92, 95 | S | medium | review |
| 8 | 67 Stop highlighting at the message and diff limits | story | 64, 66 | M | medium | review |
| 9 | 77 Highlight Cedar policy blocks with an original grammar | story | 67 | M | medium | review |

9 waves; at most 108 tickets to build at the same time.

## Coverage

| Spec item | Covered by |
|---|---|
| R1 | 19 |
| R2 | 17, 141 |
| R3 | 18 |
| R4 | 18, 55 (spike), 61, 62, 63, 64, 65, 66, 67, 77, 169 |
| R5 | 20, 141 |
| R6 | 15, 113, 136, 141, 143, 175 |
| R7 | 15, 80 |
| R8 | 16, 121, 152 |
| R9 | 16 |
| R10 | 21 |
| R11 | 21 |
| R12 | 01, 173 |
| R13 | 22, 118, 132, 133, 136, 140, 142, 143 |
| R14 | 22, 173 |
| R15 | 23, 117, 176 |
| R16 | 24, 176 |
| R17 | 24, 99, 116, 169 |
| R18 | 25, 128, 167 |
| R19 | 49 |
| R20 | 26, 50, 80 |
| R21 | 50, 103, 175 |
| R22 | 27, 80, 85, 98, 101, 102, 105, 106, 107, 108, 111, 112, 114, 117, 118, 129, 130, 131, 147, 148, 149, 150, 152 |
| R23 | 24, 73, 85, 177 |
| R24 | 29, 178 |
| R25 | 28 |
| R27 | 30, 170 |
| R28 | 51 |
| R29 | 31, 170 |
| R30 | 32, 41, 171 |
| R31 | 33 |
| R32 | 34, 97, 100, 126 |
| R33 | 34 |
| R34 | 09 |
| R35 | 35, 160 |
| R36 | 40 |
| R37 | 35 |
| R38 | 35 |
| R39 | 40 |
| R40 | 36, 83, 103, 113, 115, 133, 134, 135, 154, 155, 156, 185 |
| R41 | 06, 69, 71, 78, 179 |
| R42 | 06 |
| R43 | 09, 75, 144, 145 |
| R44 | 01, 71, 145, 146 |
| R45 | 07 |
| R46 | 07, 146 |
| R47 | 07, 146 |
| R48 | 06 |
| R49 | 08 |
| R50 | 11, 44, 45, 46, 47, 78, 174 |
| R51 | 08 |
| R52 | 10 |
| R53 | 42, 84, 180 |
| R54 | 43, 84, 159 |
| R55 | 12, 79, 146, 186 |
| R56 | 02, 174 |
| R57 | 03, 04, 60, 68, 70, 79, 85, 161, 162, 164, 165, 184 |
| R58 | 05, 80, 81, 82, 165, 166 |
| R59 | 14, 70, 151 |
| R60 | 01, 121 |
| R61 | 14 |
| R62 | 01 |
| R63 | 37, 41, 54 |
| R64 | 37, 41 |
| R65 | 38, 52, 75, 107, 111, 112, 120, 131, 151, 152, 166, 173 |
| R66 | 39 |
| R67 | 13, 174 |
| R68 | 40 |
| R69 | 40 |
| R73 | 58, 59 |
| R74 | 48, 172 |
| R75 | 53, 181 |
| R76 | 56 |
| R77 | 57 |
| R78 | 74, 84, 175 |
| R79 | 76, 119, 127, 168 |
| R80 | 86, 99, 175 |
| R81 | 87, 179 |
| R82 | 88 (spike), 89, 90, 96 |
| R83 | 89, 90, 91, 92, 93, 95, 96, 183 |
| R84 | 93, 94, 95, 96, 182 |
| R85 | 91, 92, 96, 182 |
| R86 | 90, 91, 93, 94, 95, 96, 183 |
| R87 | 153 |
| R88 | 157 |
| R89 | 157 |
| R90 | 158 |
| R91 | 162 |
| R92 | 163 |
| R93 | 163 |
| R94 | 163 |
| SC1 | 01 |
| SC2 | 01 |

## Risks and gates

- Tickets 140 to 175 build the gaps that the ledger names without a ticket and the changes of the reference from 2.1.339 to 2.1.358. Each but 144 and 163 starts with a recording of 2.1.358 or with one that exists. Agent's call for the order: 144, 140 and 174 first, because every user meets the lost picture, the plain words and the typed mouse report.
- 153 changes the hint row of every dialog of every family. Build it while few tickets that change a dialog are open. Later dialogs take its function.
- 152 and 185 have a high risk. In 152 a settle time that is too short lets a key that was meant for the draft approve an Action, and in 185 a letter trusts a folder or bypasses permissions. A person reviews the times and the letters.
- 157 to 161 show on every Provider what the reference shows on some, by the owner's ruling (D34, ADR 0106). Where the reference shows such a feature in no case against the mock, 157, 158 and 160 say what is built in its place.
- 147 and 148 change `selection.rs`, 149 and 150 `option_clicks.rs`, 154 to 156 and 185 `reader.rs`, 140, 142 and 158 `markdown.rs`. None needs what another makes. Merge them by function and rerun the replays of the file.
- 171 starts the user's `gh` in the background, on by default by the owner's ruling (D34). A person reviews the calls that the stand-in records.
- Tickets 176 to 183 take the rows of the ledger that named only a finished ticket, and 184 two bindings that F12 leaves to this family. 186 keeps a running call alive when a prompt is sent at once. Each starts with a recording of 2.1.358, and 180 first teaches the stand-in checker its faults. They repair little that a person meets every day, so they come after 140 to 175 and 185. Agent's call: 186, 184, 178, 179 and 181 first, because they add what Ryuzi lacks. The others mostly compare. 182 and 183 may run on 2.1.337, where the newer build draws nothing. Merge 179 with 148, 178 with f05-turns-and-streaming/10 and 181 with 153 by function.
- 164 is a draft until f04-provider-access-and-models/22 and f04-provider-access-and-models/23 are done. 163 is a draft until the further platforms phase begins.
- Tickets 126 to 139 come from the open items that the third final review and the work on 111 to 125 left. They were sorted on 2026-12-25. 126 to 136 repair differences that a person can see or that send text a person took back. 137 repairs a possible loss of data in the engine. 138 and 139 repair tests that fail only under load.
- 130, 135 and 136 have a high risk. In 130 a click can delete a rule or trust a directory, and in 135 the letter `y` trusts one. 136 lets colours through the filter of 113. A person reviews the cells that answer in 130, the keys typed before the dialog in 135 and the list of accepted attributes in 136.
- 127, 130 to 136 start with a recording of build 2.1.337. 128 and 129 replay recordings that exist. 126, 137, 138 and 139 record nothing.
- `Frame::above_with` changes in the order 128, 136, and the entries of an ended call come first in 127. The clicks of the dialogs change in the order 129 and 130, then 131. 135 follows 130, because both change the questions of `/permissions`. 136 follows 133 in `markdown.rs`. 139 follows 138 in the shared test helpers.
- 132, 133 and 134 change different functions of the Markdown drawing, and none needs another. 134 and 135 change different functions of `reader.rs`.
- Agent's calls for 126 to 139: 137 is a ticket of this set although its connections serve f08 and f11, because the finding came from this family's review. It covers no requirement. 135 takes every dialog that the reference builds as a yes-or-no question, not only the offer of the fullscreen renderer that the review names.
- Tickets 111 to 125 come from the third final review of 2026-12-23 and the orchestrator's rulings on it. 111 and 113 repair its two breaks and can start at once.
- 111 and 113 have a high risk. 111 decides which click may approve an Action. 113 decides which characters of a file, a command or the model reach the terminal. A person reviews the 400 ms rule of 111 and the list of filtered texts of 113.
- `Shell::mouse` changes in the order 111, 112. `Entry::laid` changes in the order 114, 117. The dialogs change in the order 121, 122, and the shared click helpers of 123 follow both 112 and 122. 125 follows 123, because both change the selection and scrolling tests.
- 114 and 119 change different functions of `conversation/running.rs`, and neither needs the other. 118 stands alone in `markdown.rs`.
- Agent's calls for 111 to 125: rulings 7 to 10 are split by the function that changes, and the dialogs' option cells are a ticket of their own. R8, R13, R15, R60 and R79 keep their ledger rows as they are, because the review names no gap in them. The tickets that cover them add the proofs.
- Tickets 97 to 110 come from the second final review of 2026-12-22 and the orchestrator's rulings on it. 97, 98 and 99 repair its three breaks and can start at once.
- Tickets 100 to 110 are the set's first three-digit numbers. The ticket scripts and `make docs-check` read two- or three-digit ticket files since 2026-12-22.
- `Shell::mouse` changes in the order 98, 105, 106, 107. The copied text and the URL lookup follow 98 in the order 101, 102. 106 needs both, and the opener of 104. 108 follows 107, and 100 follows 97.
- 107 lets a click approve an Action. Its risk is high, and a person reviews the settle time and the cells that approve nothing.
- Tickets 86 and 87 record result clicks and draft clicks separately. Merge the transcript and composer branches of `Shell::mouse` together and rerun both replays with selection. Neither needs the other's behaviour.
- [D28](../spec.md#decision-log) answers spike 88. Ticket 89 replays the source baseline. Review the reply path and shared limits in 90 before sequence work (91–92) and flowcharts (93–95) proceed separately. Merge their ledger proofs together. Ticket 96 checks both against the same recording. Keep the fresh-profile difference open until its ADR is reviewed.
- Tickets 78 to 84 settle the final review against build 2.1.337 before changing behaviour. Task 85 uses existing evidence. The five earlier drafts keep their gates.
- Merge the key changes by function. Tickets 78 and 79 share `Shell::dispatch` with paging in 80 and the reader in 83. Tickets 80 and 82 touch different branches of `Shell::bind`. Recheck the combined dispatch order with 85.

- The tickets whose first criterion records the reference (every ticket with an `unmeasured` row) need the pinned reference build and the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. They run in a worktree, because the reference lies outside the repository. A live run that uses a sign-in needs the owner's go-ahead.
- The Plan names risk and gate per ticket. The orchestrator answered spike 55 in [ADR 0085](../../../adr/0085-run-highlight-js-in-quickjs.md) after 18 recorded the styles. Review the host isolation and per-call bounds in 61 before building on the runtime.
- 03 and 04 split R57: 03 builds the action table with the default keys of the Global, Chat, Autocomplete, HistorySearch, Attachments and Task contexts, and 04 adds the other contexts. 05, 06, 07, 11, 12, 13 and 25 wait for 03, because each binds a key through the table. 24, 26 and 32 wait for 04, because the Transcript and Footer contexts hold their keys.
- The tickets of the screen and the composer all change the one frame and the one key handler. The Vim edits share a command state and run in order. The keyboard work in 26 can land before either mouse recording.
- 03 states the effect of an action whose subject is another family's as a call to that family's code. Where that code does not exist yet, the action does nothing and the ledger row of R57 keeps the gap.
- Read wave numbers with ticket status. External dependencies cannot appear in `blocked_by`. Ticket 48 waits for f08-actions-and-tools/04, 49 for f08-actions-and-tools/22 (ready, not built), 51 for f12-background-and-delegated-work/03, 54 for the second console host (f15-distribution-and-support/10) and 164 for f04-provider-access-and-models/22 and 23.
- Tickets 09, 27 and 50 start with a transport recording. Stop for a decision if input or output fails to cross the pseudo console.
- 40 stays draft: R36, R39, R68 and R69 are deferred to the server and web-app phase, and the hosts spec does not exist yet.
- Agent's calls: 01 also covers SC1 and SC2, which hold before the plan. R70 and R71 are withdrawn and covered by no ticket.

## Out of scope

- The effect of a keybinding action whose subject is another family's.
- The command menu, the help panel and @ mentions: F03.
- The stream-json records the screen also draws: F01.
- The trust dialog, the settings dialogs and their errors: F09.
- Ryuzi-only commands and keys (`/connect`, Combos in `/model`, `--yolo`): their families own them.
