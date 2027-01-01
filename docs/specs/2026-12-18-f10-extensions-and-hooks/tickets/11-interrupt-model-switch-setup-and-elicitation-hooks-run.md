---
id: f10-extensions-and-hooks/11
type: story
title: "Interrupt, model switch, setup and elicitation hooks run"
status: ready-for-agent
blocked_by: []
covers: [R15, R16, R17, R18]
areas: [hooks/lifecycle-events]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 11: Interrupt, model switch, setup and elicitation hooks run

## Outcome

Interrupt runs when a turn is interrupted, PreModelSwitch and PostModelSwitch run around a model change, Setup runs the repository's setup hooks, and Elicitation and ElicitationResult run around a tool server's question. Demo path: switch the Model with `/model` and read the hook log.

## Why

Nothing records the six events and Ryuzi runs none of them. Spec: f10-extensions-and-hooks R15, R16, R17, R18.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
- The hidden options `--init`, `--init-only` and `--maintenance`, which the parser accepts and nothing acts on (existing).

Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the pinned reference build run through the probe harness (see Hints), when a hook is configured for each of Interrupt, PreModelSwitch, PostModelSwitch, Setup, Elicitation and ElicitationResult, then each event's stdin, its exit-code and JSON effects and the notices it causes are recorded as a fixture beside the existing ones in `tests/fixtures/extensions/`. The cases hold `permissionDecision` `ask` of PreModelSwitch, `additionalContext` of Setup and of PostModelSwitch, a matcher on the server's name for both elicitation events, and a Setup hook in a profile folder that cannot be written. A case whose hook command starts a shell runs outside the command sandbox, as the harness rules say. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given an interrupted turn, then Interrupt runs with the stdin the recording shows: `source` (`user`, `session` or `system`), `reason` (`stop`, `permission_denied`, `rewind` or `other`) and, where known, `via` (`terminal` or `client`). A matcher selects the hook by `source`, and the hook's output and exit code change nothing. Verify: a test at AS2 per recorded `reason` compares the fixture.
- [ ] AC3 Given a Model switch by `/model` or by the picker, then PreModelSwitch runs before the Session's Model changes and PostModelSwitch after it, each with the stdin the recording shows (`from_model`, `to_model`, `requested_model`, `source`, `context_tokens` and the estimated re-cache cost). Exit code 2, or a JSON `permissionDecision` of `deny`, stops the switch and shows stderr to the user, `ask` puts the recorded question, and PostModelSwitch's stdout reaches the next request, as recorded. Verify: a test per cause compares the fixture. The `set_model` cause is checked by the same test once `f11-peer-and-control-protocols/36` has built it (see Scope).
- [ ] AC4 Given `--init`, `--init-only` or `--maintenance` and a Setup hook, then Setup runs with `trigger` `init` or `maintenance` as recorded, a matcher selects it by that value, its `additionalContext` reaches the first request, it also runs when the profile folder cannot be written (2.1.354), and `--init-only` also runs the SessionStart hooks of source `startup` and then exits (the reference's help for the three options, `research/surface.md`). Verify: a test at AS1 per option compares the fixture.
- [ ] AC5 Given a tool server that asks for input, then Elicitation runs with `mcp_server_name`, `message` and `requested_schema`, and its JSON answer (`action` of `accept`, `decline` or `cancel`, and optional `content`) or its exit code 2 decides the question. ElicitationResult runs after the answer with `mcp_server_name`, `action`, `content`, `mode` and `elicitation_id`, and its JSON can override the action and the content, as recorded. A matcher selects both by the server's name. Verify: a test at AS1 with the mock tool server of `apps/cli/tests/common/mcp_peer.rs` compares the fixture. The ticket waits for `f11-peer-and-control-protocols/13` (see Scope).
- [ ] AC6 The ledger rows of R15, R16, R17, R18 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 for print runs and AS2 on conhost for the shell causes, as the root spec defines them. A hook comes from the user's settings file or from a trusted workspace (ADR 0052). Where a request carries a hook's output (PostModelSwitch's stdout), the test compares the short functional text verbatim, with identity spans substituted, and a longer paragraph by the facts it carries (ADR 0025, ADR 0046).

## Scope

Owns: hooks/lifecycle-events.
Touches shared: none.
Out of scope: The Model switch, the interrupt and the tool server themselves (F04, F02, F11).
Starts after, for the two criteria named, because the ticket set cannot hold an edge to another spec: `f11-peer-and-control-protocols/13` for AC5 (Ryuzi answers `elicitation/create` with -32601 until it is done) and `f11-peer-and-control-protocols/36` for the `set_model` cause of AC3 (Ryuzi has no `set_model` control request until it is done). The other criteria do not wait.

## Hints (may be stale)

The reference's description of each event, with its stdin keys, exit codes and matcher values, is under the event's name in `chunk-j0xdkw92.js` of the reference modules (search that one file). The harness rules are in `D:\ryuzi-probes\orchestrator\stock\TASK-HEADER.md`. Ryuzi's list of event names is in `crates/ryuzi-engine/src/adapters/output/settings/hooks.rs`.

## Open questions

None.
