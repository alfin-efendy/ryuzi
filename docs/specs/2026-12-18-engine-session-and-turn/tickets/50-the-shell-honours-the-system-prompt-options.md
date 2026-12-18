---
id: engine-session-and-turn/50
type: story
title: "The shell honours the system prompt options"
status: ready-for-agent
blocked_by: [44, 46, 47]
covers: [R18, SC1, SC4, R21]
areas: [engine/session-assembly, shell/launch, cli/arguments]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 50: The shell honours the system prompt options

## Outcome

The shell honours `--system-prompt`, `--system-prompt-file`, `--append-system-prompt` and `--append-system-prompt-file`, as `tests/fixtures/context/system-prompt-options-shell.json` records for the comparator's shell. The identity block follows ADR 0081: in the shell it is the shell's own one-line identity text in every case, and an append option does not switch it. A missing system prompt file makes the shell do what the comparator's interactive mode does. Demo path: launch the shell against the mock Provider with `--append-system-prompt "Answer in French."`, send a prompt, and read the end of the main prompt block in the request's system field.

## Why

The first part of the fifth drift of the spec's table: print mode honours these launch options and the shell uses defaults. Spec: engine-session-and-turn R18, SC1, SC4, R21; D18, D36, D51; ADR 0081.

## Interfaces

Consumes (exists at this ticket's base):
- The R18 fixtures under `tests/fixtures/context/` (from 47)
- The assembly offers the agents of installed plugins for both clients; the launch input for plugin agents no longer exists (from 44)
- The driver records the Session's permission mode with every prompt, for both clients; the driver has no Session input left that differs between the clients (from 46)
- The system prompt options among the assembly's launch inputs, which print mode passes today (from 33).
Produces (exact, because 51 builds on it):
- The interactive invocation carries the four system prompt options from parsing, as `PrintOptions` does, and the shell passes them to the assembly as print mode does.

## Acceptance criteria

- [ ] AC1 Given the arguments of an interactive launch with each of the four options, when they are parsed, then the interactive invocation carries each value. Verify: a new unit test of the argument parsing in `apps/cli/src/adapters/input/cli.rs`.
- [ ] AC2 Given the shell launched with each of the four options, when the first request goes out, then its system field has the blocks, the `cache_control` placement and the joins that 47's fixture for that option records, and the option's text where the fixture puts it. The test compares the structure and the user's own text verbatim. It does not compare the identity block's text or the main prompt's text, which are Ryuzi's own (ADR 0025, ADR 0044, ADR 0079), only their presence. Verify: a new shell test per option that replays the fixture.
- [ ] AC3 Given a missing system prompt file, when the shell launches, then it does what 47's fixture records for the comparator's interactive mode: it starts or ends as the fixture shows, and it shows or prints what the fixture shows. A message the fixture records is user-visible text and not Provider prose, so it is compared as recorded, with product identity substituted (ADR 0003). Verify: a new shell test that replays the fixture.
- [ ] AC4 Given the shell launched with no option and with each of the four options, when each first request goes out, then the identity block is the shell's own identity text, the same in all five cases, and not print mode's default or second identity text (ADR 0081). Verify: the shell test of AC2 compares the identity block across the cases.
- [ ] AC5 Given print mode with an append option, then its identity block still switches to the second identity text (ADR 0044, ADR 0081). Verify: print mode's existing tests of `tests/fixtures/context/system-prompt-options-print.json`, unchanged.

## Test seam

Shell tests at the highest seam that shows each behaviour, replaying 47's fixtures, and a unit test of the argument parsing. The existing tests guard the rest (SC1). This story passes the ticket command. It belongs to the chain of R18, which 52 ends, and the chain's landing follows the gate queue.

## Edge cases to pin

- If 47's note says the comparator's shell ignores an option, as Ryuzi's shell does today, change no code for that option and report. The spec's owner then narrows R18 with that reason.
- If 47 could not record a case, stop before any code change for that case and report; that part of R18 stays open.
- The identity block follows ADR 0081, which amends ADR 0044: the switch to the second identity text on an append option applies to print mode only. In the shell the identity block is the shell's own one-line identity text in every case. The Session's entrypoint chooses the rule. The shell's identity text is Ryuzi's own wording and copies no comparator text (ADR 0079).
- Print mode keeps checking the system prompt files before it builds anything, with the same message and exit code.

## Scope

Owns: engine/session-assembly, shell/launch, cli/arguments.
Touches shared: `apps/cli/src/adapters/input/cli.rs`, which 51 changes next.
Out of scope: `--betas` and `--fallback-model` (51); the instruction files of `--add-dir` folders (52); `--max-budget-usd` and `--max-turns`, which stay print-only (D19).

## Hints (may be stale)

- `PrintOptions` and the interactive invocation are in `apps/cli/src/adapters/input/cli.rs`; the interactive parser is `interactive_launch`, which returns `None` for a word it does not know.
- The shell passes `SystemOptions::default()` to `instructions::session` in `apps/cli/src/adapters/input/tui.rs`; `system_blocks` in `crates/ryuzi-engine/src/domain/context.rs` builds the field, and today it applies the identity switch to every mode.
- Print mode reads the system prompt files first, before anything else is built; see the print arm of `apps/cli/src/main.rs`.

## Open questions

None.
