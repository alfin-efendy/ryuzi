---
id: f07-context-and-memory/11
type: story
title: "--append-subagent-system-prompt appends text to every sub-agent's prompt"
status: ready-for-agent
blocked_by: [10]
covers: [R18]
areas: [context/subagent-prompt]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: --append-subagent-system-prompt appends text to every sub-agent's prompt

## Outcome

`--append-subagent-system-prompt <prompt>` and `--append-subagent-system-prompt-file <file>` append their text to the system prompt of every sub-agent in print mode, nested sub-agents included. Giving both, or a file that cannot be read, ends the run with a message and exit status 1 before any request. Demo path: run a print Turn that starts a sub-agent with the option, and read the sub-agent's request.

## Why

Nothing records the options, and Ryuzi parses the hidden options and appends nothing. The comparator's help says the options work only with `--print`, and the option implies its environment switch (`CLAUDE_CODE_ENABLE_APPEND_SUBAGENT_PROMPT=1`, which Ryuzi names `RYUZI_ENABLE_APPEND_SUBAGENT_PROMPT` under ADR 0004). Spec: f07-context-and-memory R18.

## Interfaces

Consumes (exists at this ticket's base):
- The hidden-option table that parses `--append-subagent-system-prompt` and `--append-subagent-system-prompt-file` (existing).
- The sub-agent runner of the `Agent` tool, which builds each sub-agent's system field (existing).
Produces (exact, because no other ticket builds on it):
- Nothing.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build 2.1.337 run offline in print mode, when the cases below run, then the observations are recorded in the new fixture tests/fixtures/context/subagent-system-prompt-print.json. The cases are (a) the option with a sub-agent that starts a nested sub-agent; (b) the file form, with a file that ends in a LF; (c) both options; (d) a missing file; (e) a folder named as the file; (f) `CLAUDE_CODE_ENABLE_APPEND_SUBAGENT_PROMPT=1` without either option; (g) neither option and no variable. Verify: the file exists with the members of `tests/fixtures/context/file-mentions-more-print.json`, each case names its argv, environment and the sub-agent requests it made, and `make docs-check` exits 0.
- [ ] AC2 Given cases (a) and (b), when Ryuzi runs them, then the system field of the sub-agent's request and of the nested one holds the appended text, verbatim and in the block and place that the recording shows, and the main request's system field does not hold it. Verify: a test at the executable seam compares the fixture.
- [ ] AC3 Given cases (f) and (g), when Ryuzi runs them, then no sub-agent request holds any appended text. Verify: the same test.
- [ ] AC4 Given cases (c), (d) and (e), when Ryuzi runs them, then stderr, the exit status and the count of requests (none) equal the recording. Ryuzi's messages keep the comparator's words and the form of its paths: `Error: Cannot use both --append-subagent-system-prompt and --append-subagent-system-prompt-file. Please use only one.`, `Error: Append subagent system prompt file not found: <the absolute path>` and `Error reading append subagent system prompt file: <the read error>`. Verify: the same test.
- [ ] AC5 The ledger row of R18 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec: argv, pipes and a fresh profile, observed through the request that the mock Provider records. The appended text is the user's own and is compared verbatim. Ryuzi's own prose in the sub-agent's blocks is not compared (ADR 0025). The read error after its fixed prefix is the operating system's text and is compared by its prefix. The recording is made through the harness's print cases with scripted `Agent` calls, the loopback mock Provider, a dummy key and no sign-in. The existing tests of the area stay as guards.

## Scope

Owns: context/subagent-prompt.
Touches shared: none.
Out of scope: running sub-agents (F12). The recording of a sub-agent that the harness cannot start offline is left out, and the pull request names it.

## Hints (may be stale)

It waits for 10 because both tickets change the one sub-agent system prompt builder. The existing tests of the area are in `apps/cli/tests/print/agents.rs`. The missing-file message of `--append-system-prompt-file` in `tests/fixtures/cli/hidden-options.json` shows the path form.

## Open questions

None.
