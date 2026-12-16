# P35: Delegate a bounded subtask

ID: P35

Status: ready-for-agent

Milestone: M6

Families: F05, F08, F12

Seams: S2, S3, S4, S5

Requires gates: D0, M3

Predecessors: P20

Clearance: pending

Integrated: pending

Blocked by: [Milestone entry](../../../plans/README.md); [P20: Approve or deny a particular Action](34-approve-or-deny-a-particular-action.md); accepted M0 contracts for this entry. Milestone entry is satisfied by [ADR 0029](../../../docs/adr/0029-clear-a-ticket-on-its-own-prerequisites.md).

## Delivery

- [ ] Assign a child its scope and stop it. No wider tool grant or different Provider can receive inherited context; Task output is not automatically inserted into history.
- [ ] Compare this entry and its negative path at the listed [acceptance seams](../spec.md#testing-decisions-acceptance-seams); keep untested conditions unverified.

Contract tracks: [C05](05-characterize-turn-streaming-and-interruption.md), [C08](08-characterize-action-authorization.md), [C12](12-characterize-background-task-ownership.md). A track being open or partially measured is not clearance for this slice.

Additional prerequisites: M3, [P20](34-approve-or-deny-a-particular-action.md).

See the [acceptance specification](../spec.md) and [compatibility register](../../../plans/compatibility-register.md).

## Comments

- 2026-12-16, An agent definition keeps the body as instructions (CRLF normalized to LF and both ends trimmed, internal whitespace kept), the tools key as `None` when absent or a list when present (a present value that cannot be read becomes an empty list), and its source as User, Project or Plugin; mentions and listings still show only the name and description as before. The shared front-matter reader accepts a single name, comma-separated names, a bracketed list, or a YAML list under the key, including at the key's own indentation. It unquotes tool names, rejects mappings, booleans, null and numbers in the list, and treats any malformed list as empty. A skill's `allowed-tools` uses the same reader, keeps patterns such as `Bash(mkdir *)` and counts the declaration by key presence alone. A project agent hides a user agent of the same name and supplies the winning instructions, tools and source. Agent files do not supply runnable agent types. The keys `model`, `effort`, `permissionMode`, `color`, `metadata` and other front-matter keys are ignored. The mentions fixture records a project agent hiding the user copy and files without descriptions being skipped (`fixtures/discovery/agent-mentions-120x40.json`, `17180a8e-1c4a-4563-89ec-f5dec817ec99`). The comparator's acting agent examples are project files with a name, description, body and `tools: Read` (`fixtures/background/subagent-custom-print.json`, `3b241a70-b0c0-4a9e-8e62-ef61c31d66df`, and `fixtures/background/subagent-tools-print.json`, `ff3a3250-4b3e-45f0-8ada-4c0028423b8e`). User and plugin execution, other front-matter keys, a tool restriction in action and agent failure remain unmeasured in those recordings.

- 2026-12-16, Print mode offers `Agent` directly, first in name order, with `description`, `prompt`, `subagent_type` and `run_in_background` in that order, required `description` and `prompt`, `additionalProperties: false`, and Ryuzi's own text; the recorded `model`, `effort` and `isolation` keys are not offered. The interactive shell neither offers nor runs `Agent`; a deny rule removes it, and a valid `Agent` call with absent `subagent_type` or `general-purpose` runs without an approval rule, while another type is refused with `Agent type '<name>' is not available. Available agent types: general-purpose` and `run_in_background: true` with `Background sub-agents are not available. Call Agent without run_in_background.`. The environment message of every main print request carries Ryuzi's agent-types paragraph (one `general-purpose` line) after the skill listing and before the deferred-tools announcement, and it disappears when `Agent` is unavailable. A sub-agent runs in the same process as a separate conversation pinned to the responding Provider, account and Model; its system field has Ryuzi's client line, identity line and its own instructions in place of the main instructions, and its first message has the reminders and the delegated prompt followed by the environment without the agent-types paragraph. It is offered the run's built-in tools without `Agent` and without server tools, nothing of the parent's history, attachments or hook context, and its calls are decided by the same check with a copy of the parent's rules, mode and places, restricted to the tool names offered for that request; a question is unanswerable as in print mode and an unoffered name is refused. A sub-agent's denied calls join the run's `permission_denials` under their own IDs, its requests charge `--max-budget-usd` and its usage contributes to the run totals. A budget failure ends the run. `--max-turns` bounds its rounds separately, an interrupt propagates, and the parent's rules, read state and plan profile are restored before the call returns. A child's reads authorize no later writes by the parent, and the child's conversation keeps the Provider's retry and interrupt handling. The call result is the indented final message with `[Subagent hand-back]`, `agentId` (`a` plus 16 lowercase hex digits) and `<usage>` carrying `subagent_tokens` (the last metered reply's input, cache reads, cache writes and output, 17 in the recorded mock), `tool_uses` and `duration_ms`; a sub-agent ending without a final message gets an error result `The sub-agent ended without a final message: <reason>`. The result reports `num_turns` and `subagent_stats` as in run-2 of `fixtures/background/subagent-run-print.json` (evidence `3b241a70-b0c0-4a9e-8e62-ef61c31d66df`), counting failures under `failed`. Only the parent's call and result reach the journal and stream-json shows nothing of the sub-agent's rounds. Rests on `fixtures/background/subagent-offer-print.json` expected.toolDefinitions.Agent and expected.requests[0].toolsOffered, `fixtures/background/subagent-run-print.json` run-2 expect.requests and stdoutJson, and `fixtures/background/subagent-custom-print.json` expected.requests (evidence `3b241a70-b0c0-4a9e-8e62-ef61c31d66df`), and `fixtures/authorization/subagent-bash-permissions-print.json` expected.rule and pm-agent-print stdoutJson.permission_denials and `fixtures/background/subagent-tools-print.json` summary and expected.subagentTools (evidence `ff3a3250-4b3e-45f0-8ada-4c0028423b8e`). Declared differences: Ryuzi's tool description and prose are its own shorter text under ADR 0025, the schema omits the recorded `model`, `effort` and `isolation`, the agent-types list has only `general-purpose` instead of the five recorded types, the child offer keeps Ryuzi's built-ins without `Agent` or server tools, the Anthropic adapter sends the hand-back as a string instead of the recorded one-element text array, and the hand-back omits the comparator's SendMessage guidance. `--system-prompt` and `--append-system-prompt` text does not reach a sub-agent (the sub-agent's instructions replace the third system block), a sub-agent starts with the parent's file states marked as not in its context, a background shell it starts outlives it and is announced to the main conversation. Unmeasured: the fixtures leave out agent failure, nested delegation, model, effort and isolation overrides, user and plugin agents, child journal contents, approval prompts from a sub-agent and interactive mode. Delegation to an agent defined in a user, project or plugin file, nested delegation and a separate child journal are outside the tool's scope.

- 2026-12-16, Measured on the comparator, `fixtures/authorization/subagent-write-modes-120x40.json` cases (evidence `ff3a3250-4b3e-45f0-8ada-4c0028423b8e`) record sub-agent write modes; Ryuzi's replay reaches different behavior there.
