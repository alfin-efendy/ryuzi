---
id: f10-extensions-and-hooks/42
type: story
title: "/output-style switches output styles and changes the system prompt"
status: ready-for-agent
blocked_by: []
covers: [R72]
areas: [output-styles]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 42: /output-style switches output styles and changes the system prompt

## Outcome

`/output-style` lists the output styles or switches to one, `outputStyle` keeps the choice, and the built-in styles, the custom style files and a plugin's `outputStyles` change the system prompt as `keep-coding-instructions` and `force-for-plugin` say. Demo path: switch to a built-in style and read the next request's system prompt.

## Why

`/output-style` is a row of the command table only, and the key and the style files are not read. Spec: f10-extensions-and-hooks R72.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/output-style`, `outputStyle` and the style files is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `/output-style`, then the list and the switch screens equal the recordings. Verify: a test at AS2 compares the fixture.
- [ ] AC3 Given a built-in, a custom and a plugin style, then the system prompt of the next request equals the recording, with `keep-coding-instructions` and `force-for-plugin` as recorded. Verify: a test at AS1 per style.
- [ ] AC4 Given `outputStyle`, then the choice persists. Verify: a test reads the settings file.
- [ ] AC5 The ledger row of R72 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs for the system prompt and conhost for the command.

## Scope

Owns: output-styles.
Touches shared: none.
Out of scope: The plugin that supplies a style (28).

## Open questions

None.
