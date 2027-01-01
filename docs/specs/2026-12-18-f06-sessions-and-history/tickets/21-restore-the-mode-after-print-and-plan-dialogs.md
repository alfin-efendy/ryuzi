---
id: f06-sessions-and-history/21
type: story
title: "The shell restores the recorded mode after a print Turn or plan dialog"
status: ready-for-agent
blocked_by: []
covers: [R16, R39]
areas: [sessions/reopen-mode]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: The shell restores the recorded mode after a print Turn or plan dialog

## Outcome

The shell opens a saved Session with the recorded permission mode and transcript. Demo path: finish a print Turn in `plan`, then run `--resume <uuid>` and read the footer before typing.

## Why

The journal records the print prompt's mode. The decoder accepts only shell prompts as a source of the restored mode. This ticket holds all four mode comparisons, and ticket 19 holds the task list alone. Spec: [f06-sessions-and-history R39 and R16](../spec.md#requirements).

## Interfaces

Consumes (exists at this ticket's base):
- `assembly::open`, the active journal chain, the launch policy and the picker for saved titles (existing).
Produces:
- The recorded mode on reopen and the replay of a refused plan without a plan file.

## Acceptance criteria

- [ ] AC1 After one completed print Turn in `plan`, a direct shell `--resume <uuid>` with default settings and no explicit mode opens in `plan`. After `acceptEdits` it opens in `default`. Verify: compare both launches in `resume-mode-after-print-120x40.json` against journals written by today's print client.
- [ ] AC2 A plan dialog approval with choice 1 reopens in `default`, even from `acceptEdits`. Choice 2 keeps `plan`. With no plan file, the rejected plan replays the call's fallback inline with the interruption, without an extra blank row. The fallback cannot grant approval. Verify: compare `resume-mode-after-plan-dialog-120x40.json` and test the review decision without a file.
- [ ] AC3 The four mode comparisons check the footer, the mode of the next prompt and zero Provider requests on reopen. After Write choice 2, direct resume, continue and both recorded forks restore `acceptEdits`. The picker keeps `default`, an explicit `plan` wins and cycling back to `default` persists. Picking a saved plan replaces all three recorded starting modes. Verify: exercise AC1 and AC2 together with `resume-mode-after-write-120x40.json` and `resume-permission-modes-120x40.json` at 120x40.
- [ ] AC4 The same replay suite checks a saved `ai-title` of `Alpha JSON title`. The picker shows it, the transcript omits it, the exit hint uses the UUID and Escape leaves the journal byte-for-byte unchanged. Verify: compare the picker and exit observations in `title-reply-json-120x40.json` with a seeded journal.
- [ ] AC5 R39 cites the four comparisons. R16 cites only the title observations proved here and leaves title generation to 05 and 27. Verify: inspect the ledger proof, run `make docs-index` and `make docs-check`.

## Test seam

Use the shell recording tests with a fresh Workspace, journal and mock Provider. All five recordings exist under `tests/fixtures/sessions/`. Keep `print-prompt-permission-mode.json` as a guard. A prompt's `permissionMode` field differs from a separate mode record.

## Edge cases to pin

- Restrict the print case to a complete local Turn in the same Session and Workspace. An earlier plan reminder cannot override a later prompt, plan exit or damaged chain.
- Preserve explicit launch modes, bypass safeguards (ADR 0025), picker and fork policy. The print recording measures only direct UUID resume.

## Scope

Owns: sessions/reopen-mode.
Touches shared: the Session decoder, permission policy and shell recording suite. A wrong mode can authorize an Action.
Out of scope: task lists (19), the title helper and persistence (05, ADR 0007), and SessionStart (f10/R9).

## Hints (may be stale)

Port the cases from the commit `9a31db29` of the bare repository `D:/ryuzi-probes/orchestrator/review-clones.git` (this repository does not hold it) to `apps/cli/src/adapters/input/tui/tests/session_recordings.rs`. Use `crates/ryuzi-engine/src/application/assembly/permissions.rs` and `crates/ryuzi-engine/src/adapters/output/journal/decode.rs`. The old worker's missing-field test predates `1e65c81e` and would skip today's print prompts.

## Open questions

None.
