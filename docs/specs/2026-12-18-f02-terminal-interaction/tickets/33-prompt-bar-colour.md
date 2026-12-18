---
id: f02-terminal-interaction/33
type: story
title: "/color sets the prompt bar colour"
status: ready-for-agent
blocked_by: []
covers: [R31]
areas: [screen/prompt-bar-colour]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: /color sets the prompt bar colour

## Outcome

`/color` sets the prompt bar colour for the Session. Demo path: Run `/color blue` and see the prompt bar change, then run `/color default` and see it return.

## Why

R31 is partial: the argument rows and the answer to an unknown colour are delivered, but Enter on a colour name sets no prompt bar colour. Spec: f02-terminal-interaction R31.

## Interfaces

Consumes (exists at this ticket's base):
- The `/color` argument rows, compared by `color_argument_rows_narrow_to_the_typed_prefix` in `apps/cli/src/adapters/input/tui/composer.rs` (existing).
- The answer to an unknown colour, `"<name>" isn't an available color. Options: red, blue, green, yellow, purple, orange, pink, cyan, default`, recorded in `tests/fixtures/discovery/argument-commands.json` (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `/color` is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. The cases are: each colour name, `default`, no argument, and a colour name followed by a second Turn and a relaunch with `--continue`. The case sets `NO_COLOR` itself, because the harness sets `NO_COLOR=1` in every run, and the fixture states the colour variables of the run. Each case records the prompt bar rows with their styles, the notice row, and the Session file in the profile. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `/color <name>` for a name of the list, then the notice row and the prompt bar's style equal AC1's recording for that name. Given `/color default`, then the colour is reset as the recording shows. Given `/color` with no argument, then the notice names one colour of the list and the bar carries that colour. Verify: a test at the AS2 seam compares the rows and styles of AC1's recordings at 120x40, and at 80x24 for a bar that depends on the width.
- [ ] AC3 Given a Session whose colour was set, when it is relaunched with `--continue`, then the colour is back or not, as AC1's recording shows, and the Session file carries the record the recording shows. Verify: a test at the AS2 seam and at AS4 compares the relaunch and the Session file after exit.
- [ ] AC4 The ledger row of R31 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit. The harness fixes the screen at 120x40, so a width case is recorded by a resize step inside the launch.

## Scope

Owns: screen/prompt-bar-colour.
Touches shared: none.
Out of scope: the rows of other tickets of this set; a colour set for a sub-agent or a team member (F12); the colour saved to a cloud Session, which needs the vendor's service (ADR 0076).

## Hints (may be stale)

By static reading of `chunk-50tekxnh.js` (function `W4s`), the reference answers `Session color set to: <name>` and `Session color reset to default`, picks a colour at random when there is no argument, and saves the colour to the Session file as a record of type `agent-color`. AC1's recording decides each of these.

## Open questions

None.
