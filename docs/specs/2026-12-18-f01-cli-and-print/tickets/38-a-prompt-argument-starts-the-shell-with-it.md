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

The reference, as recorded from 2.1.358 (tests/fixtures/cli/launch-prompt-120x40.json):

- The first operand is the prompt, and further ones are dropped (`two-operands`; D13).
- The shell sends it once the start is done, without a key press. A leading `!` starts no shell command (`bang`). Zero-width spaces are removed as on Enter (`zero-width`). A prompt that begins with `/` is not kept in the draft: its command runs at once, also `/help`, `/theme`, `/init`, `/exit` and an unknown name, and also behind a leading space (`slash-help`, `slash-init`, `slash-exit`, `slash-nosuch`, `space-slash`). Only a command behind a leading zero-width space waits in the draft with the command list open (`zero-width-slash`).
- A prompt that an option with several values took is named: `"<prompt>" was read as a value of <option>, not as a prompt · put a prompt before <option>, or after -- on its own`. With `--add-dir` the shell opens with this warning and sends nothing (`add-dir`). With `--allowedTools` the start also ends with a second line and exit status 1 (`allowed-tools`). `--allowedTools=Read "say hello"` sends the prompt (`allowed-tools-equals`).

## Interfaces

Consumes (exists at this ticket's base):
- The shell of a background Session, which submits a first prompt by itself (`Hosted` in `apps/cli/src/adapters/input/cli.rs`, ADR 0089), and its hint for a prompt that an option took (`apps/cli/src/adapters/input/cli/background/misread.rs`, existing).
- The submit path of the composer with its questions and its cleaning (existing).

Produces (exact, because 39 builds on it):
- `one reading of the root prompt operand beside every option that a launch of the shell takes`

## Acceptance criteria

- [x] AC1 The behaviour of the reference is recorded: tests/fixtures/cli/launch-prompt-120x40.json holds every launch form of this ticket with its screen, draft, requests, history and exit status, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC2 Given each case, when Ryuzi starts the same way, then the screen, the draft and the number of requests equal the recording, except in `blank` and `blank-escape` (see the edge cases), and no case ends in `ryuzi: unsupported invocation`. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given `--continue` or `--resume <id>` and a prompt, then the conversation is drawn first and the request carries it with the new prompt. Given an ID that no Session has, then the line `No conversation found with session ID: <id>` ends the run with exit status 1 and nothing is sent (`resume-unknown`). `--continue` with nothing to continue and `--session-id` with an ID in use do the same with their lines (`continue-nothing`, `session-id-taken`). Verify: a test at the terminal seam reads the mock's log.
- [ ] AC4 Given a start that asks something first (the folder trust, a broken settings file, the approval of a project tool server), then the prompt is sent after the answer, and a start that the person ends sends nothing. The trust question has `No, exit` selected: No ends with exit status 1 and Escape with 0 (`untrusted-no`, `untrusted-escape`). A settings error has three choices: `Fix with Claude` sends the fix text with the launch prompt after it in one message, `Exit and fix manually` ends with exit status 1, and `Continue without these settings` sends the prompt (`broken-settings`, `broken-settings-exit`, `broken-settings-continue`). Verify: a test for the trust question with each answer.
- [ ] AC5 Given a Session whose history came from another Provider, then the question of ADR 0075 stands before the launch prompt's request, as for a typed prompt, and a No keeps the text in the draft. Given no Provider that is connected, then the prompt is handled as Enter handles one today, and its text is not lost. The reference shows `Not logged in · Please run /login` under the prompt and keeps the text in the history, not in the draft (`no-key`). Verify: a test with two mock Providers, and one without a key.
- [ ] AC6 Given a prompt that begins with a command's name, then the command runs or is refused as recorded, and arguments that hold a key are masked where the shell masks them. The screen shows `<token>` for the key, and the prompt history gets no entry (`slash-key`, `slash-theme-key`). A plain prompt keeps the key (`plain-key`). Verify: a test at the terminal seam searches the screen and the history.
- [ ] AC7 The ledger row of R53 has the state `delivered` with the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. The parse of each form is also a unit test of `cli.rs`. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- A prompt that equals the name of a root command (`ryuzi doctor`) is the command. The reference runs `ryuzi -- doctor` as the command too (`dashes-doctor`), and sends `-- "--help"` as a prompt (`dashes-help`).
- The Session is open in another window: the refusal of that start comes first, and the prompt is not sent.
- Ctrl+C while the shell still starts: nothing is sent. This was not recorded.
- An argument that is not valid Unicode is read as in print mode (`tests/fixtures/print/non-utf8-input.json`).
- An empty prompt and a lone zero-width space send nothing (`empty`, `zero-width-only`). The reference takes a prompt of blanks as sent: it draws a spinner that never ends, sends no request, and neither Escape nor Ctrl+C ends it (`blank`, `blank-escape`). Ryuzi does not follow this: a prompt of blanks opens the shell with an empty composer and sends nothing.
- `--prefill` beside a prompt: the prompt is sent and the draft stays empty (`prefill-beside`).
- The prompt is written to the prompt history even when the start then fails, as after `--resume` with an unknown ID (`resume-unknown`).

## Scope

Owns: cli/launch-prompt.
Touches shared: the start of the shell, which f06-sessions-and-history/25 also changes for `--resume <text>`.
Out of scope: print mode without `-p` (39), a text after `--resume` that names no Session (f06-sessions-and-history/25), and `--bg <prompt>`, which exists (F12).

## Open questions

None.
