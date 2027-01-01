---
id: f07-context-and-memory/47
type: story
title: "RYUZI_NEW_INIT starts a guided /init"
status: ready-for-agent
blocked_by: [28]
covers: [R53]
areas: [memory/guided-init]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 47: RYUZI_NEW_INIT starts a guided /init

## Outcome

With `RYUZI_NEW_INIT` set, `/init` first asks what to set up, then looks at the codebase, proposes and writes the instruction files, skills and hooks that the user chose. Demo path: run `RYUZI_NEW_INIT=1 ryuzi`, `/init`, and answer the first question.

## Why

The reference has a second, longer `/init` prompt, which a user turns on with `CLAUDE_CODE_NEW_INIT` (chunk-apeq4vjx.js, `Bps` and `Ups`; the name is in the strings of 2.1.358). Nothing records it, and ticket 28 builds the default prompt only. By ADR 0004 Ryuzi names the variable `RYUZI_NEW_INIT`. Spec: f07-context-and-memory R53.

## Interfaces

Consumes (exists at this ticket's base):
- `/init` starts a Turn with the prompt that analyses the codebase (from 28)
- The tools the flow uses: `AskUserQuestion`, `Agent`, `Read`, `Write` and `Edit` (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build 2.1.358, the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md` and `CLAUDE_CODE_NEW_INIT=1`, when `/init` runs in a folder without an instruction file and in one that holds one, with a mock that answers with an `AskUserQuestion` call, an `Agent` call, a `Write` call and a text, then the screen after each step, the request that carries the prompt and the files are recorded as tests/fixtures/context/guided-init-120x40.json. The prompt's prose is reduced to the facts that AC2 lists. Verify: manual: the fixture exists, names the build, and `make docs-check` accepts it.
- [ ] AC2 Given the variable set, when `/init` runs, then the request carries a prompt with these facts in Ryuzi's own wording (ADR 0025, ADR 0079). It looks for a project instruction file first. With one, it asks whether to improve it, to leave it and set up other things, or to start fresh. Without one, it asks which files to set up: the project's `AGENTS.md`, the personal `AGENTS.local.md`, both, or Ryuzi's own choice, and in a second question whether skills and hooks are wanted. It sends a sub-agent to look at the codebase. It asks only what the code cannot answer. It proposes hooks, skills and notes before anything is written, and writes only what the user approved. Verify: a test lists the facts, and the place of the prompt in the request equals the recording.
- [ ] AC3 Given the recorded replies, when the mock sends them, then the question dialog, the sub-agent, the written file and the end of the Turn equal the recording, with the file names of ADR 0026. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 Given the variable unset, empty or `0`, when `/init` runs, then the prompt of 28 goes out. Verify: a test at the shell seam reads the request.
- [ ] AC5 Given the new tests, when the ledger is updated, then the row of R53 in `ledger.md` has the state `delivered` with them as proof and no gap. Verify: `make docs-index` and `make docs-check` pass.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40, observed through the screen, the files and the requests that the mock Provider records.

## Edge cases to pin

- The reference adds a step for Codex and Gemini CLI settings only behind the vendor flag `tengu_import`, which is off by default. It is not built, as in 28.
- The prompt names `.ryuzi/skills/`, `.ryuzi/rules/` and `.ryuzi/settings.json` where the reference names its own folders (ADR 0005, ADR 0026).

## Scope

Owns: memory/guided-init.
Touches shared: the `/init` command (28).
Out of scope: the tools themselves (F08, F12), and making skills and hooks work (F10).

## Open questions

None.
