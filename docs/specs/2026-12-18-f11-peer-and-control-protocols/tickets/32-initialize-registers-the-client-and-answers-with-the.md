---
id: f11-peer-and-control-protocols/32
type: story
title: "initialize registers the client and answers with the Session's facts"
status: ready-for-agent
blocked_by: [02, 03]
covers: [R41]
areas: [control/initialize]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: initialize registers the client and answers with the Session's facts

## Outcome

`initialize` registers the client's hooks, SDK servers, agents and output schema and answers with the commands, Models and account; `--await-initialize` and `--initialize-fields` read it at start-up. Demo path: write an `initialize` request and read the reply.

## Why

There is no `initialize`. `tests/fixtures/protocols/stream-json-control-requests.json` records only the key sets of the reply (`initializeResponse`) and the plain request, and records neither `--await-initialize` nor `--initialize-fields`. The reference's launch reader takes `plugins`, `mcpServers`, `managedSettings`, `settings`, `disallowedTools` and `additionalDirectories` from the first stdin line (`chunk-gaks3nmw.js`), and `--initialize-fields` accepts `settings`, `disallowedTools` and `additionalDirectories` (`chunk-ht86dyvc.js`). Spec: f11-peer-and-control-protocols R41.

## Interfaces

Consumes (exists at this ticket's base):
- The control reader and reply writer of ticket 02: one `control_response` per `control_request`, correlated by `request_id` (from 02).
- `--mcp-config` (from 03): the parsed and validated server entry, which the mcpServers field of the first initialize request is read as.
- The `slash_commands`, `agents` and `claude_code_version` of `system/init`, and the facts `auth status --json` reports, as Ryuzi writes them today (existing).
- The code and tests of the executable as they stand, with `--plugin-dir` (existing).
Produces:
- The registered client state of `initialize`: its hooks (event name to matchers with `hookCallbackIds` and an optional `timeout`), SDK servers (the names in `sdkMcpServers` and the settings in `sdkMcpServerConfigs`), agents, output schema, `proactivity` and `agentProgressSummaries`, readable by later control tickets.

## Acceptance criteria

- [ ] AC1 The reference's behaviour is recorded as fixtures beside the existing ones, by the measuring rules of `stock/TASK-HEADER.md` in the owner's probe folder. The harness writes the whole stdin at once and closes it, so each case is one stdin text. The cases are: (a) `initialize` with each field of the request schema alone and with all of them (`chunk-9p64a4yc.js`, `subtype:x("initialize")`: among them `hooks`, `sdkMcpServers`, `sdkMcpServerConfigs`, `sdkMcpServerManifests`, `agentProgressSummaries`, `proactivity`, the agents and the output schema), each followed by a user record, and `agentProgressSummaries` also by a sub-agent that runs for 40 seconds in the foreground; (b) `initialize` sent twice with different fields, and with a field of the wrong type; (c) `--await-initialize` with the `initialize` as the first line and `plugins` and `mcpServers` in it, with another record as the first line, with an empty stdin, and without `--input-format stream-json`; (d) `--initialize-fields` with each of `settings`, `disallowedTools` and `additionalDirectories`, with two of them, with an unknown name, with the matching flag given too (`--settings`, `--disallowedTools`, `--add-dir`), and without `--await-initialize`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an `initialize` request, then the reply is one `success` response whose object has the keys of `initializeResponse.keys` in `tests/fixtures/protocols/stream-json-control-requests.json`, in that order and with the recorded types. `commands` has the recorded key sets per entry, and its names equal the `slash_commands` of `system/init` in the same order; the descriptions are Ryuzi's own words, because the recording keeps no bundled text (ADR 0025). `agents` names the agents of `system/init`, each with `name` and `description`, and with `model` where the recording has it. `models` has one entry for each Model the Session may select, with the recorded keys; the `value` of an entry, given to the `--model` resolver (ADR 0036), selects that Model, `resolvedModel` is the ID sent to the Provider, and a flag that Ryuzi cannot know takes the type's zero value (ADR 0037). `account` has `tokenSource`, `apiKeySource` and `apiProvider`, the last two as `auth status --json` reports them for the same run. `claude_code_version` holds Ryuzi's version, `pid` is Ryuzi's process ID, `user_output_styles_dir` is under Ryuzi's profile (ADR 0004), and `capabilities` lists only the capabilities that Ryuzi has built (ADR 0037, the rule for a feature Ryuzi lacks). The other members equal the recording. Verify: a test at AS1 compares the fixture's key lists and fixed values with the reply, and unit tests check the members above that are not fixed.
- [ ] AC3 Given the `initialize` of case (a) and case (b), then the hooks, SDK servers, agents and output schema are kept as the recording says (what a second `initialize` adds or replaces), and later control tickets read them from the registered state. Verify: a test at AS1 compares the replies, and a unit test of the registered state compares the fixture.
- [ ] AC4 Given `--await-initialize`, then the run reads the first stdin line as `initialize` before the first Turn, applies `plugins` as `--plugin-dir` does and `mcpServers` as `--mcp-config` does (the servers appear in `system/init`), and answers the request, as case (c) records. Given the other first lines, the empty stdin and the missing `--input-format`, then stderr and exit status equal the recording; texts that name the product, such as `This Claude Code does not take`, say `Ryuzi` (ADR 0003). Verify: a test at AS1 compares the fixtures.
- [ ] AC5 Given `--initialize-fields`, then each named field is read from the first `initialize` in place of its flag, and the refusals of case (d) end as recorded. Verify: a test at AS1 compares the fixtures.
- [ ] AC6 The ledger row of R41 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC7 Given `agentProgressSummaries` `true`, then the `task_progress` records of a sub-agent, in the foreground too, carry a `summary` as the recording shows, from the same summary request that `RYUZI_AGENT_PROGRESS_SUMMARIES` turns on (f12/R22). Given `false` or no member, then no summary is asked for, and `RYUZI_DISABLE_AGENT_PROGRESS_SUMMARIES` wins over the member. Verify: a test at AS1 compares the fixture and counts the requests of the mock Provider.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it. A unit test of the registered state.

## Scope

Owns: control/initialize.
Touches shared: none.
Out of scope: what a registered hook does when called (the ticket of R44) and the servers a client hosts (R47), `--managed-settings-in-initialize` and `managedSettings` (f09/R28), the effect of the output schema on a result (F01), and how a progress summary is made (f12/R22, built).

## Open questions

None.
