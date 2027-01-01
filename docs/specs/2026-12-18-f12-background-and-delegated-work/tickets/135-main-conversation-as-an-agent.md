---
id: f12-background-and-delegated-work/135
type: story
title: "The main conversation runs in full as the agent it names"
status: ready-for-agent
blocked_by: []
covers: [R15, R63]
areas: [agents/main-conversation]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 135: The main conversation runs in full as the agent it names

## Outcome

`ryuzi --agent reviewer` takes everything from the agent file `reviewer.md` that the reference takes from it: the Model, the effort and what else the recording shows. Demo path: put `model: haiku` into an agent file, run `ryuzi --agent <name> -p "hi"` and read the Model of the request.

## Why

Ryuzi runs the main conversation as an agent with its instructions and its tools. The rest is open. Spec: f12-background-and-delegated-work R15, R63.

- Only a definition of `--agents` chooses the Model. The `model` of an agent file does not, though it chooses that of a sub-agent of the type (ADR 0096).
- `tests/fixtures/background/agent-options-print.json` says what it leaves out: "a definition's color on the screen, a definition's maxTurns, initialPrompt", "--agent with --model, an agent setting in the local settings file" and "--agent naming a built-in type or a file agent".
- Whether the reference applies `permissionMode`, `hooks` and `mcpServers` of the definition to the main conversation is not known. Ryuzi applies none.
- The init record of a print run keeps an empty `agents` list (`apps/cli/src/adapters/input/print/records.rs`), where the recording lists the types. With no tool left the reference sends an empty tools list, and Ryuzi leaves the member out.
- The name on the composer's border of a Session that has a name of its own, the header with a hidden folder, and the order of `--system-prompt` and the agent's instructions are read from the source.
- Two cases of a print run that is launched as a teammate (R63) were never recorded: an unknown `--agent-type` beside an `agent` setting that names a definition with a Model, and a message that a sub-agent of this teammate sends.
- The preview of the `--resume` list names a Session's Model without the family that its agent's definition names, and no test covers `--append-system-prompt` in a resumed Session.

## Interfaces

Consumes (exists at this ticket's base):
- The main conversation as an agent (`run_as` in `crates/ryuzi-engine/src/application/tools/agent.rs`), agent files, and the Model of a family on a Provider (existing, ADR 0001, ADR 0096, ADR 0099).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when `--agent` and the `agent` setting of the local settings file name an agent file of the project and of the profile with one of `model` (a family and an ID), `effort`, `permissionMode`, `hooks`, `mcpServers`, `skills`, `maxTurns`, `initialPrompt` and `color`, and when they name a built-in type, a name with `--model` beside it, and a definition that leaves no tool, then the requests, the init record, the calls that ran or were refused and the exit status are recorded in print mode, and the header, the composer's border and the first request in the shell. One launch each has `--system-prompt`, and in the shell a name of the Session and a hidden folder. Each Session is resumed once without `--agent` and once with `--append-system-prompt`. With agent teams on, a print run is launched as a teammate for the two cases above. Verify: the new fixtures tests/fixtures/background/main-agent-print.json and tests/fixtures/background/main-agent-120x40.json exist and name 2.1.358.
- [ ] AC2 Given an agent file with a `model` or an `effort`, then the main conversation runs on it as recorded. A family means the Model of that family on the Provider that the launch chooses, and stays out where the Provider has none (ADR 0001). `--model` and `--effort` go before it where the recording says so. Verify: a test per case reads the first request in print mode and in the shell.
- [ ] AC3 Given each other member, then it has the recorded effect on the main conversation, or none. A `permissionMode` of a definition never turns on a mode that the launch may not use (ADR 0025), and a project's file has no effect before the Workspace is trusted. Verify: tests compare the fixture, with one for `bypassPermissions` in a project's file.
- [ ] AC4 Given a built-in type, or a name in the local settings file, then the main conversation runs as it, or is refused, as recorded. Verify: a test per case.
- [ ] AC5 Given a print run, then `agents` of the init record lists the types in the recorded order, and a definition that leaves no tool sends what the recording shows. Verify: tests compare the fixture and the cases `main-zero` and `main-agent` of `tests/fixtures/background/agent-options-print.json`.
- [ ] AC6 Given such a Session that is resumed, then it runs as the agent or not, on the recorded Model, with an appended prompt after the instructions, and the `--resume` list names the Model that ran. Verify: a test reads the request and the row.
- [ ] AC7 Given the two cases of a lone teammate, then the Model of the run and the sender that stands in the team's file are the recorded ones. Verify: tests beside those of `apps/cli/tests/print/teammates.rs` compare the fixture.
- [ ] AC8 The ledger rows of R15 and R63 name the new fixtures and tests as proof, and what this ticket builds or measures leaves the gap. The lead's side of R63 is R88's and waits for further platforms. Verify: `make docs-index` and `make docs-check` pass, and the rows are read.

## Test seam

AS3 of the root spec for print mode: argv in, the requests to the mock Provider out. The shell at AS2.

## Edge cases to pin

- An agent file whose `model` names a Model that the Provider refuses: the step down is f04-provider-access-and-models/19's (ADR 0105), for `--agent` too (2.1.352).
- A Combo is chosen: the family has no effect, as today.

## Scope

Owns: agents/main-conversation.
Touches shared: the init record, whose agents of plugins f10-extensions-and-hooks/43 compares, and the choice of the launch's Model (F04).
Out of scope: which members an agent file may have and what a wrong one says (f10-extensions-and-hooks/43), sub-agents of the type, and the hooks of an agent file while a sub-agent runs (F10).

## Open questions

None.
