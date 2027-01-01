---
id: f10-extensions-and-hooks/14
type: story
title: "Prompt and agent hooks run"
status: ready-for-agent
blocked_by: []
covers: [R24]
areas: [hooks/verifiers]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: Prompt and agent hooks run

## Outcome

A `prompt` hook asks a Model for a verdict and an `agent` hook lets a verifier look for itself, and the verdict stops the action or lets it go on. Demo path: configure a `prompt` hook on Stop that answers `ok` false and read the next request.

## Why

`/hooks` shows the four types that run no command, and nothing runs them. Spec: f10-extensions-and-hooks R24. This ticket holds the two that ask a Model. `http` stands in 56 and `mcp_tool` in 57.

The changelog says for 2.1.354: "Fixed prompt hooks giving no verdict behind a gateway that doesn't serve the default model yet: they now also try the older model that the conversation falls back to". Ryuzi has no built-in Model, so its form of this rule is the order of AC3.

## Interfaces

Consumes (exists at this ticket's base):
- The hook events that Ryuzi runs, and the reading of a command hook's answer (existing).
- The helper Model's resolver and the fallback Models of a Turn (existing, ADR 0042, ADR 0034).
- The sub-agent runner (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in print mode, when a `prompt` and an `agent` hook of PreToolUse, PostToolUse, UserPromptSubmit and Stop ask the mock Provider, then the verifier's requests, its tools, the notices and the effect are recorded for: a verdict `ok` true, one `ok` false with a reason, `continueOnBlock` true, an answer that is no verdict, an error of the Provider, an answer after the `timeout`, and a hook with `model`, `if`, `once` and `statusMessage`. Verify: the new fixture tests/fixtures/extensions/prompt-and-agent-hooks-print.json exists and names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given a `prompt` or an `agent` hook, then its verifier's request holds the hook's `prompt` with the event's JSON in place of `$ARGUMENTS`, and a verdict `ok` false blocks with the reason fed back. The Turn ends then, unless the `prompt` hook's `continueOnBlock` is true. Verify: a test at AS1 for each event compares the Model, the hook's prompt text, the answer keys and the effect. The instruction text around the hook's prompt is Ryuzi's own wording and is not compared (ADR 0025).
- [ ] AC3 Given a hook without `model`, then the verifier is the helper Model, and the Active Model when none is configured (ADR 0042). When that Model is not served, the verifier asks the fallback Model that the conversation uses, and never a Model of another Provider. Verify: a test at AS1 in which the mock refuses the first Model reads the second request.
- [ ] AC4 Given an `agent` hook, then the verifier can use the recorded tools, its calls are judged by the Session's own permission rules, and it ends after 60 seconds or at its `timeout`. Verify: a test at AS1 with a controllable clock.
- [ ] AC5 Given each failure of the fixture, then the action goes on with the recorded notice. Verify: a test at AS1 for each case compares the fixture.
- [ ] AC6 Given `if`, `once` and `statusMessage` on either type, then they act as on a command hook. Verify: a test at AS1 for the first two and one at AS2 for the third.
- [ ] AC7 The ledger row of R24 cites the new fixture and tests and loses the `prompt` and `agent` types from its gap. `index.md` is regenerated with `make docs-index`. Verify: read the row, and `make docs-check` prints no failure for the family folder.

## Test seam

AS1 of the root spec: print runs with pipes and a fresh profile, observed through the requests to the mock Provider. AS2 on conhost for the spinner's text.

## Edge cases to pin

- A verifier's request carries the event's JSON and not the conversation, unless the recording shows more. It goes to the Active Model's Provider only (ADR 0075).
- A hook of the verifier's own tool calls does not start another verifier without end, as recorded.
- A hook comes from the user's settings file or from a trusted workspace (ADR 0052).

## Scope

Owns: hooks/verifiers.
Touches shared: none.
Out of scope: `http` hooks (56) and tool server hooks (57).

## Hints (may be stale)

The schemas are in `chunk-w5hzhzjk.js` near `x("prompt")` and `x("agent")`. The harness answers a request that is not the main Model's with a fixed `ok`. Give the hook's `model` the main Model's ID so that the scripted queue answers the verifier, and if that does not work, record what is there and say so.

## Open questions

None.
