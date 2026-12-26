# 0096. Run a sub-agent on what was chosen for it and record what it ran on

- Status: accepted
- Date: 2026-12-26
- Decided by: under owner delegation (dogfood finding: the shell's agents ran on the Session's Model and effort whatever their calls named, and nothing told which)
- Kind: parity and deliberate difference, given per part below (agent's call)
- Deviates from reference: yes: a sub-agent's metadata names the effort its requests carry also when nothing asked for one, the `/tasks` rows name the effort beside the Model, and a resumed sub-agent keeps the effort level it started on
- Spec: f12-background-and-delegated-work/R12; f12-background-and-delegated-work/R13; f12-background-and-delegated-work/R61
- Amends: 0066
- Amended by: 0100
- Superseded by: none

## Context

Print mode applied an Agent call's `model`, `effort` and `isolation`. In the shell:

- The tool's description said that the three do not work, and `isolation` was refused in a git repository. The Model and the effort a call named did go out to the Anthropic adapter.
- The metadata of every agent said that it ran on the Session's Model and that its call named nothing, and the rows that name an agent's Model named the Session's.

In both modes:

- The OpenAI and OpenCode Go adapters took a level of its own from a short helper's request alone, so a sub-agent's chosen effort was dropped there.
- An agent file's `model`, `effort` and `isolation` were ignored (ADR 0066), where a `--agents` definition's applied.
- Nothing recorded the effort a sub-agent's requests carried. A sub-agent that named none followed the Session's Model and effort of the moment, also in the middle of its run and when a message resumed it.

The shell read the agent files once, at its launch. Print mode kept nothing of an Agent tool's sub-agent on disk.

## Decision

**What a sub-agent runs on (parity).** The call's `model`, `effort` and `isolation`, else its type's, else the sub-agent variables, in the recorded order (`subagent-model-print.json`), hold in the shell as in print mode. An agent file's `model`, `effort` and `isolation` are its type's, a plugin's file's too. This amends ADR 0066, which ignored them; `background`, `permissionMode`, `skills`, `hooks`, `mcpServers` and `color` of a file stay ignored. An isolation other than `worktree` and `remote` in a file is none. A Model of another Provider needs the consent it needed before (ADR 0010, ADR 0075).

**The effort on the wire.** A chosen level goes out on every Provider that sends levels, where the Model has it; otherwise the level in force does. Each adapter tells which level a request carries (`Provider::effort_sent`, ADR 0097) by the rule it sends by, and one function, `Outgoing::agent_route`, decides a sub-agent's Model and level both for its requests and for whoever tells of it, so what is told and what is sent cannot differ.

**A sub-agent keeps what it started on.** The Model and the level it starts on, or that it has none, stay its own for its whole run and for the runs a message resumes, whatever the Session changes to. They are settled when it is first told of, at its launch, so its row and its metadata say what its first request carries, although the Session can change while its worktree is made. On another Provider, whose Models are others, it takes the Model of the Turn that resumes it (replaced by [ADR 0100](0100-let-a-person-send-sub-agents-to-another-provider.md): it goes back to the Provider it ran on, except in a Combo). A workflow's agent keeps both from its start on, when its metadata is written (ADR 0097).

**The metadata.** `agent-<id>.meta.json` holds:

| Member | Value |
|---|---|
| `model` | The Model as the call named it, else the Model ID the requests name (`subagent-scope-print.json`; the same as for a workflow's agent) |
| `modelNotNamed` | `true` when the call named no Model |
| `effort` | The level the requests carry; left out when they carry none |
| `launchedWithDefaults` | `true` for a background sub-agent for which nothing chose a Model, an effort or an isolation |
| `worktreePath` | The folder of its own worktree while it has one |
| `pickedEffortModel` | The Session's Model, as recorded |

The reference writes `effort` only when the call named one (`subagent-scope-print.json` has it, `subagent-error-print.json`, whose requests carried `medium`, has not). Ryuzi writes it always, because the level in force changes with the Session's settings and is told nowhere else. That `launchedWithDefaults` goes when something was chosen is read from its name; the recordings have only launches with nothing chosen, which carry it in the background and not in the foreground.

**In the shell's rows.** The agents' rows in `/tasks` and the detail of one name the effort after the Model, `Opus 5.5 · medium effort`.

**Print mode keeps its sub-agents.** With a persistent Session, print mode writes each Agent tool's sub-agent, foreground or background, to `subagents/agent-<id>.jsonl` and `.meta.json` beside the Session's transcript, as the shell does and as recorded (`subagent-error-print.json`, entriesAfterExit).

**Agent files while the shell runs.** Each prompt reads the user's and the project's agent files again, through the function the launch reads them with and for the Workspace that was trusted at the launch, so nothing is read that a restart would not read. The Agent tool's list of types, its calls, a workflow's agent types and the `@` list take the change up. Sub-agents that run keep their types. A plugin's agents and `--agents` definitions stay as launched.

## Options not chosen

- Write only the effort that was asked for, as the reference does. It leaves the question the finding asked open: whether an effort was applied.
- Watch the agent folders, as the skills are. Reading a few small files at a prompt needs no thread and no cache that can be stale.
- Let a resumed sub-agent follow the Session. Its metadata would then tell a Model and a level that only its first run had.

## Consequences

An agent file with a `model` that cannot be resolved, or that names another Provider's Model, now refuses the call of its type, as such a definition does. In an untrusted Workspace a project agent file can now choose among the Models of the Session's Provider, the effort and a worktree for its sub-agent; it could already choose the instructions, and it still widens no permission.

A row recorded for `/tasks` differs from Ryuzi's by the effort where a request carries one.

## Evidence

- Recordings: `tests/fixtures/background/subagent-model-print.json`, `tests/fixtures/background/subagent-scope-print.json`, `tests/fixtures/background/subagent-error-print.json`, `tests/fixtures/background/subagent-worktree-print.json`, `tests/fixtures/background/subagent-tasks-120x40.json`.
- Requests and metadata: `apps/cli/tests/terminal_agent_choices.rs`, `apps/cli/src/adapters/input/tui/tests/subagent_recordings/choices.rs`, `print_mode_keeps_what_a_sub_agent_ran_on` in `apps/cli/tests/tool_loop/agent_model.rs`, and, for each adapter, `a_sub_agents_request_carries_the_level_it_asks_for` (ADR 0097).
- What a sub-agent keeps: `a_sub_agent_keeps_the_model_and_effort_it_started_on` and `a_sub_agents_requests_carry_the_level_told_as_it_starts` in `crates/ryuzi-engine/src/application/chat/tests.rs`, and `an_agent_runs_at_the_effort_told_when_it_started` in `apps/cli/src/adapters/input/tui/tests/subagent_recordings/choices.rs`.
- Not recorded: isolation in the reference's shell, and an agent file's `model`, `effort` and `isolation` there.
