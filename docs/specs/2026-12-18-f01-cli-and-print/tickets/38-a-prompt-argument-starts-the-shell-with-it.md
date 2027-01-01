---
id: f01-cli-and-print/38
type: story
title: "A prompt argument starts the shell with that prompt"
status: ready-for-agent
blocked_by: []
covers: [R53]
areas: [cli/launch-prompt]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: A prompt argument starts the shell with that prompt

## Outcome

`ryuzi "fix the failing test"` opens the shell and sends the prompt at once, in a new Session or after `--continue` and `--resume <id>`. Demo path: run `ryuzi --continue "and now the docs"` in a terminal. The shell shows the old conversation, and the new prompt's Turn runs without a key press.

## Why

This is the first form that the help names: `Usage: ryuzi [options] [command] [prompt]`. Ryuzi answers it with `ryuzi: unsupported invocation` and exit status 1, alone and beside `--continue`, `--resume <id>` or `--model`: `interactive_session` and `interactive_launch` in `apps/cli/src/adapters/input/cli.rs` take options only. No row and no ticket named it. The risk is medium, because a prompt that is sent without a key press must pass the same questions as one that is typed. Spec: f01-cli-and-print R53.

Static reading of the reference, which the recording confirms or corrects:

- The first operand is the prompt, and further ones are dropped (`.argument("[prompt]",...)` in chunk-ht86dyvc.js; D13).
- The shell takes it as its first message (`initialMessage` in chunk-sk23fbq3.js) and submits it once the screen stands, in prompt mode, so that a leading `!` starts no shell command. Invisible characters are cleaned as on Enter. When the cleaned text begins with `/`, it waits in the draft for the person (chunk-7efwbsvy.js).
- A prompt that an option with several values took is named on the screen: `"<prompt>" was read as a value of <option>, not as a prompt`.

## Interfaces

Consumes (exists at this ticket's base):
- The shell of a background Session, which submits a first prompt by itself (`Hosted` in `apps/cli/src/adapters/input/cli.rs`, ADR 0089), and its hint for a prompt that an option took (`apps/cli/src/adapters/input/cli/background/misread.rs`, existing).
- The submit path of the composer with its questions and its cleaning (existing).

Produces (exact, because 39 builds on it):
- `one reading of the root prompt operand beside every option that a launch of the shell takes`

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in a terminal at 120x40, when a launch has each of these, then the screen after the start, the draft, the requests, the prompt history and the exit status are recorded: one prompt alone, with `--model`, with `--permission-mode plan`, after `--continue`, after `--resume <id>` and after `--session-id <id>`; two operands; an empty and a whitespace-only prompt; `--prefill` beside a prompt; `-- "--help"`; prompts that begin with `/help`, `/nosuch`, `!echo hi` and `@README.md`; a prompt with U+200B, and one that begins with `/` once it is cleaned; `--allowedTools Read "say hello"`; and a launch in a folder that is not trusted yet. Verify: the new fixture tests/fixtures/cli/launch-prompt-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each case, when Ryuzi starts the same way, then the screen, the draft and the number of requests equal the recording, and no case ends in `ryuzi: unsupported invocation`. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given `--continue` or `--resume <id>` and a prompt, then the conversation is drawn first and the request carries it with the new prompt. Given an ID that no Session has, then the recorded line ends the run and nothing is sent. Verify: a test at the terminal seam reads the mock's log.
- [ ] AC4 Given a start that asks something first (the folder trust, a broken settings file, the approval of a project tool server), then the prompt is sent after the answer, and a start that the person ends sends nothing. Verify: a test for the trust question with each answer.
- [ ] AC5 Given a Session whose history came from another Provider, then the question of ADR 0075 stands before the launch prompt's request, as for a typed prompt, and a No keeps the text in the draft. Given no Provider that is connected, then the prompt is handled as Enter handles one today, and its text is not lost. Verify: a test with two mock Providers, and one without a key.
- [ ] AC6 Given a prompt that begins with a command's name, then the command runs or is refused as recorded, and arguments that hold a key are masked where the shell masks them. Verify: a test at the terminal seam searches the screen and the history.
- [ ] AC7 The ledger row of R53 has the state `delivered` with the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. The parse of each form is also a unit test of `cli.rs`. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- A prompt that equals the name of a root command (`ryuzi doctor`) is the command, and `ryuzi -- doctor` is what the recording shows.
- The Session is open in another window: the refusal of that start comes first, and the prompt is not sent.
- Ctrl+C while the shell still starts: nothing is sent.
- An argument that is not valid Unicode is read as in print mode (`tests/fixtures/print/non-utf8-input.json`).

## Scope

Owns: cli/launch-prompt.
Touches shared: the start of the shell, which f06-sessions-and-history/25 also changes for `--resume <text>`.
Out of scope: print mode without `-p` (39), a text after `--resume` that names no Session (f06-sessions-and-history/25), and `--bg <prompt>`, which exists (F12).

## Open questions

None.
