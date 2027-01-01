---
id: f10-extensions-and-hooks/43
type: story
title: "Agent files register agent types in the shell and from plugins"
status: ready-for-agent
blocked_by: []
covers: [R73]
areas: [agents/contribution]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: Agent files register agent types in the shell and from plugins

## Outcome

The shell's agent types and the order of print mode's list are compared with a recording, and the front matter keys of an agent file are read and checked as the reference reads them. Demo path: put an agent file with a wrong key in a plugin, and read what the shell offers and says.

## Why

Print mode offers a plugin's agents and runs them (commit dddfa419c). No test compares the order of the whole list, the shell's agent types or the checks on an agent file's keys with a recording. Spec: f10-extensions-and-hooks R73.

## Interfaces

Consumes (exists at this ticket's base):
- The agent files of the user's and the project's `agents` folders are offered to the Agent tool in print mode, with the reference's list text and Ryuzi's own heading (existing, ADR 0066).
- The plugin loader reads a plugin's `agents` folder and names each agent `{plugin}:{name}`, and the shell lists those agents with the user's and the project's (existing).
- The recording `tests/fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json`, where a `--plugin-dir` plugin's agent is named `{plugin}:{agent}` and listed first in `init.agents` and in the request's agent types (existing).

Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the keys and the errors of an agent file is recorded as a fixture beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder, through the probe harness (print runs and a terminal at 120x40, loopback only). The cases are: an agent file with each key of the reference's schema (`name`, `description`, `model`, `tools`, `disallowedTools`, `color`, `effort`, `permissionMode`, `mcpServers`, `hooks`, `maxTurns`, `autoCompactWindow`, `skills`, `initialPrompt`, `memory`, `background`, `omitClaudeMd`, `isolation`, `observer`, `observerMessage`, `observeToolResults`, `observeSubagents` and `experimental`); a file with no `name`, a file with no `description`, a value of the wrong type, an unknown key, and a file with no front matter; each placed in the user's, the project's and a plugin's `agents` folder; and the shell's `@` list and the Agent tool's offer of those files. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a plugin with an agent file, then in print mode its type `{plugin}:{agent}` stands first among the agent types, in `init.agents` and in the request, as `tests/fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json` records. `apps/cli/tests/tool_loop/agent.rs::plugin_agents_are_no_types`, which already asserts that the type runs, gets a name that says so. Verify: a test at AS5 compares the fixture.
- [ ] AC3 Given the shell, then its `@` list and the Agent tool's offer carry the agent types of the user, the project and the plugins as recorded. Each entry line (`- <type>: <description> (Tools: <tools>)`) equals the recording. The list's heading and the `general-purpose` line are Ryuzi's own prose (ADR 0066, ADR 0025) and are not compared. Verify: a test at AS2 compares the fixture.
- [ ] AC4 Given each key and each error case of an agent file, then it is read and reported as recorded: which keys are accepted, which file is refused or skipped, and the message that says so. `model`, `effort` and `isolation` are the type's own, as for a type of `--agents` (ADR 0096). The keys that ADR 0066 gives no effect to (`background`, `permissionMode`, `skills`, `hooks`, `mcpServers` and `color`) are read and checked as recorded and have no effect on the sub-agent. Verify: a test at AS1 compares the fixture.
- [ ] AC5 The ledger row of R73 in `ledger.md` cites the new tests and keeps only what 59 holds in its gap: the agents of added folders and the limit of a front matter. Verify: read the row, run `make docs-index`, and `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1, AS2 and AS5 of the root spec.

## Edge cases to pin

- A plugin that the files of an untrusted workspace enable offers no agent type in print mode (ADR 0052, owned by `f09/R38`).
- A project agent file hides a user agent of the same name, and a plugin's `<plugin>:<agent>` hides neither.

## Scope

Owns: agents/contribution.
Touches shared: none.
Out of scope: What an agent type does once the Agent tool runs it, and `/agents` (F12). The `hooks` front matter of an agent file, which applies only while the agent is active (15).

## Hints (may be stale)

The reading of agent files is in `crates/ryuzi-engine/src/adapters/output/agents.rs`, the plugin's agents in `crates/ryuzi-engine/src/adapters/output/plugins.rs`, and the offer to the Agent tool in `crates/ryuzi-engine/src/application/tools/agent.rs`.

## Open questions

None.
