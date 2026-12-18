---
id: engine-session-and-turn/38
type: task
title: "The shell's Turn runs in the engine's Turn driver"
status: ready-for-agent
blocked_by: [37]
covers: [R11, SC1, SC4, R21]
areas: [engine/turn-driver, shell/conversation]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: The shell's Turn runs in the engine's Turn driver

## Outcome

The body of the shell's Turn thread moves into the engine. The engine's Turn runs the UserPromptSubmit hooks and records the prompt. It then sends the requests, runs the tool rounds, asks permission, runs the tool hooks and the Stop hooks, and ends the Turn. It sends its events to the client on one channel, and each question carries its own reply channel. The engine's Turn routes the conversation, sub-agent (`Isolated`) and WebFetch requests as the shell routes them today, without a budget. It counts no saved tool-server result and records the permission mode with the prompt, as the shell does today; 41 makes both follow the Session's inputs. The SessionStart hooks run through one Session call, which the shell calls where it calls them today. The shell still starts one thread per Turn until 39, and maps the engine's events to its own drawing. `tool_hooks::run_turn` and the shell's call of `run_with_hooks` are gone. The shell behaves as before.

## Why

The expand step of R11: the Turn's work moves first, the owner thread follows in 39. Spec: engine-session-and-turn R11, SC1, SC4, R21; Design, "Turn driver" and "Events"; D11, D37, D38.

## Interfaces

Consumes (exists at this ticket's base):
- `Actions` without the interactive flag: the client capabilities and the Session's entrypoint are its only inputs for these decisions (from 37)
- The shell's `Outgoing` for the Turn, pinned at submit on the client's thread with `Chat` (existing).
Produces (exact, because 39, 40, 41 and 42 build on it):
- An engine Turn in `crates/ryuzi-engine/src/application/` that runs one Turn and sends its events on one channel. It takes the Session's locked Actions, or none, the Turn's `Outgoing`, the prompt, the Session's hooks, its journal recorder and the Turn's worker log. It holds the Actions lock for the whole Turn, as the shell's Turn thread does today. With no Actions it sends the request with no tools and records the reply, as the `None` arm of the shell's `start` does today, so the shell's tests that build a `Conversation` with no Actions keep their setup.
- The Turn's worker log, as an engine type that the Turn and the client share: the usage of each completed reply, the deferred call, the directories granted during the Turn, the records the worker appended, and the reminders. It is what the shell's `TurnLog` and `ReplyUsage` hold today. The Turn writes it under the same fence as today (`closed`), and the client reads it in its poll and when it finishes an interruption.
- The engine Turn routes conversation, sub-agent (`Isolated`) and WebFetch requests, as the shell routes them today. 40 adds the budget to that routing.
- A Session call that runs the Session's SessionStart hooks for a source (startup, resume or clear), on the client's thread. It returns their notices and keeps their additional context for the next accepted prompt, as the shell's `Turn::session_start` does today. A hook that blocks comes back to the caller as the reason it gives.
- The engine's event type, with the shell's part of the union in the spec's Design, "Events":
  - text and stream deltas, which also carry retries
  - sub-agent replies
  - permission questions, user questions and plan approvals, each with its reply channel
  - a running tool, and an answered tool call
  - notices and loaded files
  - stopped background shells
  - the handoff of queued prompts
  - an unrecorded prompt
  - the end of a Turn, with its result, its `Outgoing` and whether the request failed

## Acceptance criteria

- [ ] AC1 Given a prompt whose reply holds one tool call that needs approval, when the engine runs the Turn, then it sends a permission-question event with a reply channel, waits for the answer, runs the call after a yes, and ends with an end event that carries the result. Verify: a new unit test at the engine's Turn with a recording Provider.
- [ ] AC2 Given a prompt that a UserPromptSubmit hook blocks, when the engine runs the Turn, then it sends the unrecorded-prompt event and sends no request, as the shell's `PromptFailure` path does today. Verify: a new unit test at the engine's Turn.
- [ ] AC3 Given the production code of the shell under `apps/cli/src/adapters/input/tui`, when it is searched, then it holds no call of `run_with_hooks` and no `run_turn`. Verify: the search.
- [ ] AC4 Given a SessionStart hook that prints a notice and gives additional context, when the client calls the Session call for a new Session and then submits two prompts, then the hook runs once, before the first Turn, with the inputs the shell gives it today (Session ID, transcript path, working folder, source). Its notice comes back from the call, and its context goes with the first accepted prompt only. Verify: a new unit test at the Session call and the engine's Turn, with a recording Provider.
- [ ] AC5 Given a sub-agent call and a WebFetch call in one Turn, when the engine's Turn runs it, then the sub-agent's request goes out as an isolated request and the WebFetch prompt goes to the helper Model, as the shell sends them today. Verify: a new unit test at the engine's Turn with a recording Provider.
- [ ] AC6 Given a Turn with no Actions, when the engine runs it, then the request carries no tools, the reply is recorded, and the end event carries the result. Verify: a new unit test at the engine's Turn with a recording Provider.

## Test seam

The engine's Turn and the SessionStart Session call as units with a recording Provider. The shell's in-crate tests guard the behaviour, names and assertions unchanged (SC1). A test whose setup reaches into the Turn thread, such as through `Conversation::hold_steps`, may reach the same steps through the engine; the pull request names each one.

This ticket reroutes the shell's permission questions, user questions, plan approvals and Stop hooks. Run these terminal targets once before review, besides the ticket command, and say so in the pull request: `./tools/test/test.ps1 --test terminal_questions --test terminal_plan --test terminal_access --test terminal_turn_keys -- --include-ignored --test-threads=1`. They run again in the gate at the landing.

## Edge cases to pin

- The order of the Stop hooks and the queued sub-agents stays each client's own. In print mode the Stop hooks of the launching Turn run after its queued sub-agents (ADR 0072), and that moves with print mode in 42. In the shell `Actions` sets `background_agents`, so `run_with_hooks` runs no queued sub-agent (`crates/ryuzi-engine/src/application/tools.rs`, the `launches` test on `judged.background_agents`). The shell's Stop hooks run when `run_with_hooks` returns, and its queued sub-agents run after the Turn ends, through the end event (`End { launch }`). The engine Turn keeps that order and reads `background_agents` from the Actions. This ticket changes neither order.
- The Turn destination stays pinned at submit, and every request the Turn sends follows the root spec's history dispatch rule.
- An interrupt still goes through the shell's `stop_turn` until 39.

## Scope

Owns: engine/turn-driver, shell/conversation.
Touches shared: the shell's submit and interruption module from the split of `conversation.rs` (09), and `apps/cli/src/adapters/input/tui/tool_hooks.rs`.
Out of scope: the owner thread and the handle (39); print mode's Turn (40 to 42); drawing hook progress in the shell (R19, withdrawn).

## Hints (may be stale)

- The shell's Turn thread is the `start` function of `conversation.rs`, now in its submit and interruption module; it calls `tool_hooks::run_turn` in `apps/cli/src/adapters/input/tui/tool_hooks.rs`.
- The shell's own event type keeps UI types such as `Dialog`; the engine's event carries the question item and its reply channel, and the shell builds the `Dialog` from it.
- `docs/specs/2026-12-18-engine-session-and-turn/research/shell.md`, sections 2 and 3.

## Open questions

None.
