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
- The `/output-style` row of the command table, with the argument hint `[style]` (existing).
- The system field of every request has three blocks, with the main prompt in the third, whose text is Ryuzi's own (existing, ADR 0044).
- The local settings file `.ryuzi/settings.local.json` and its writer (existing, ADR 0005).
- The plugin loader reads a plugin folder given by `--plugin-dir` (existing). It does not read a plugin's `outputStyles` yet, and this ticket adds it.

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/output-style`, `outputStyle` and the style files is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, through the probe harness (a print run with `-p "/output-style"`, which the command supports, and a terminal at 120x40, loopback only). The print cases are run with text, json and stream-json output, and record stdout, the exit status, the records and the number of requests. The cases are: the list, a switch to each built-in style, a switch to the style already set, an unknown style, a custom style file with and without `keep-coding-instructions`, a plugin style with and without `keep-coding-instructions` and with `force-for-plugin`, and a custom style with `force-for-plugin`. Each case records the request's system field. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `/output-style`, then the list (`Output style: <name>`, `Available styles:` with each style's name, description and `(current)` mark, and the usage line) and the answers of a switch, of a style that is already set and of an unknown style equal the recordings. A built-in style's name and description are short messages shown to the user and keep the recorded text with the substitutions of ADR 0003. Given `-p "/output-style"` with and without a style, then print mode answers as recorded in each of the three output formats, sends no request, and a switch is saved. Verify: a test at AS1 for each format and a test at AS2 compare the fixture.
- [ ] AC3 Given a built-in, a custom and a plugin style, then the next request's system field has the three blocks of ADR 0044, with the cache control as recorded, and the style changes only the main prompt. The text of a custom or plugin style is the user's own and appears verbatim at the recorded place. The text of a built-in style, and the main prompt with or without its software-engineering part, are Ryuzi's own wording (ADR 0025, ADR 0044) and are compared by the facts they carry: the style's name appears once at the recorded place, the part about software-engineering work stays when `keep-coding-instructions` is true and is left out otherwise, and `force-for-plugin` decides which style applies as recorded. The pull request names, for each part of the comparator's main prompt that the recording shows dropped, the part of Ryuzi's own main prompt that stands for it. Verify: a test at AS1 per style kind compares the structure of the fixture and the verbatim user text.
- [ ] AC4 Given a switch, then `outputStyle` is written to the local settings file `.ryuzi/settings.local.json`, and a style set in another settings source is read as recorded. Verify: a test reads the settings file after the run.
- [ ] AC5 Given a custom style file in the profile's or the project's `output-styles` folder (the reference's `.claude/output-styles`, ADR 0005, ADR 0004) and a plugin's `outputStyles`, then each is listed with the name from its front matter `name` or its file name, and its `description` or the text the recording shows for a missing one. Verify: a test at AS1 and a test at AS5 compare the fixture.
- [ ] AC6 The ledger row of R72 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: read the row, run `make docs-index`, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs for the system prompt and the command, and conhost for the command's screens. AS5 for the plugin style.

## Scope

Owns: output-styles, including the read of a plugin's `outputStyles` folder and manifest paths.
Touches shared: the main prompt text in `crates/ryuzi-engine/src/domain/context.rs` (split into the parts AC3 names), and the entry of `/output-style` in the table of f01-cli-and-print/28 that says how print mode answers a built-in command. Whichever of the two tickets lands second changes the entry.
Out of scope: The other plugin components (28). The hidden-by-flag move of `/output-style` to `/config`, which the reference switches with a vendor-controlled flag that is off.

## Hints (may be stale)

The main prompt is `MAIN_PROMPT` in `crates/ryuzi-engine/src/domain/context.rs`, and the system blocks come from `system_blocks` in the same file.

## Open questions

None.
