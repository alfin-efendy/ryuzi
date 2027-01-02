---
id: f07-context-and-memory/28
type: story
title: "/init writes an instruction file after analysing the codebase"
status: ready-for-agent
blocked_by: []
covers: [R46]
areas: [memory/init]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: /init writes an instruction file after analysing the codebase

## Outcome

`/init` starts a prompt that analyses the codebase and writes a new instruction file. Demo path: run `/init` in a folder without one against the mock Provider, read the request that carries the prompt, and let the mock reply with a `Write` call to `AGENTS.md`.

## Why

No test compares `/init` with its recording; Ryuzi lists it, and its run does nothing. Spec: f07-context-and-memory R46.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing). The command is listed as `("init", "Initialize a new AGENTS.md file with codebase documentation", ..., Origin::Prompt)` in `crates/ryuzi-engine/src/domain/command.rs`, and the slash menu shows it.
Produces (exact, because 47 builds on it):
- `/init` starts a Turn with the prompt that analyses the codebase

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/context/init-command-120x40.json holds `/init` with and without a `CLAUDE.md`, in print mode, the Skill listing and a Skill call of `init`, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given that fixture, when Ryuzi runs the same cases, then the Turn starts as recorded: the prompt reaches the request in the recorded place and form, and the prompt carries these facts, in Ryuzi's own wording (ADR 0025) and with the file named `AGENTS.md` and the product named Ryuzi (ADR 0003, ADR 0026). The facts are the commands to build, lint and run tests including one test, the high-level architecture that needs several files to understand, suggesting improvements when an instruction file already exists, leaving out obvious or generic advice, taking over the important parts of the rules in `.cursor/rules/`, `.cursorrules` and `.github/copilot-instructions.md` and of `README.md`, not inventing information, and starting the file with the heading `# AGENTS.md` and one sentence of guidance that names Ryuzi. Verify: a test at the shell seam compares the fixture, and the prompt's facts are checked by a test that lists them.
- [ ] AC3 Given the mock's `Write` call to `AGENTS.md`, then the file is created under that name in the working directory and the Turn ends as recorded. Verify: the same test.
- [ ] AC4 Given the Skill tool's listing, then it holds `init` at the recorded place, and a Skill call of `init` is answered as recorded, with the prompt of AC2 where the recording loads it. The listing ends with the built-in commands `init` and `security-review`, as f10-extensions-and-hooks/25 says (case `print-listing`). Verify: a test at the executable seam reads the listing and the request after the call.
- [ ] AC5 The ledger row of R46 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec on conhost at 120x40 (ADR 0001), observed through the screen, with the mock Provider recording what is sent. The existing tests of the area stay as guards.

## Edge cases to pin

- The reference has a second `/init` prompt, a longer multi-phase flow, which it selects when `CLAUDE_CODE_NEW_INIT` is set or the vendor flag `tengu_slate_harbor_experiment` is on (chunk-apeq4vjx.js, `Bps()`). This ticket builds the default prompt only. The second flow is R53, and ticket 47 builds it.
- The reference adds one more rule about Codex and Gemini CLI configuration only behind the vendor flag `tengu_import`, which defaults off. It is not built.
- The progress text `analyzing your codebase` is shown nowhere: not on the screen, not in the terminal output and not in `stream-json`. The spinner shows its usual verb (cases `spinner`, `print-command-stream`). Ryuzi adds no such text.
- The request's last user message ends with two text blocks: `<command-message>init</command-message>`, then `<command-name>/init</command-name>`, and then the prompt in its own block. Words after `/init` add `<command-args>` and do not change the prompt (cases `print-command`, `print-command-args`).
- The prompt is the same with and without an instruction file. Besides the facts of AC2, it says to not repeat itself and to not list files that are easy to find.
- The reference writes an existing `CLAUDE.md` without a `Read` call first, and asks `Do you want to overwrite CLAUDE.md?` (case `existing`).
- A Skill call of `init` asks nothing. Its result is `Launching skill: init`, and the prompt follows as a user text block (case `print-skill-call`).

## Scope

Owns: memory/init.
Touches shared: the Skill tool's listing (F10), one row.
Out of scope: the tools the Turn uses (F08), and the second `/init` flow (47).

## Hints (may be stale)

The reference's command is `jps` in chunk-apeq4vjx.js, with the default prompt `$ps` and the second prompt `Ups`. Ryuzi's slash command table is `crates/ryuzi-engine/src/domain/command.rs` and the menu is `apps/cli/src/adapters/input/tui/menu.rs`.

## Open questions

None.
