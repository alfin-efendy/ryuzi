---
id: f12-background-and-delegated-work/28
type: story
title: "Observer agents watch the Session"
status: ready-for-agent
blocked_by: [05, 09]
covers: [R64]
areas: [agent-observers]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Observer agents watch the Session

## Outcome

R64 of the family spec holds in Ryuzi, as the ledger row describes the gap today. Demo path: set `RYUZI_EXPERIMENTAL_OBSERVER_AGENTS=1`, run print mode with an agent file whose `observer` member names a second agent type, and read the digest that the observer's request carries.

## Why

The open work of R64. Spec: f12-background-and-delegated-work R64. The comparator's variable `CLAUDE_CODE_EXPERIMENTAL_OBSERVER_AGENTS` becomes `RYUZI_EXPERIMENTAL_OBSERVER_AGENTS` (ADR 0004). The observer's instructions and the text after each digest are prose that Ryuzi words itself (ADR 0025, ADR 0079). The digest's tags and the refusal texts below are functional and are kept.

## Interfaces

Consumes (exists at this ticket's base):
- The code, tests and fixtures that the ledger rows of R64 name (existing).
- The agent files that print mode reads and offers as Agent types (ADR 0066, existing).
- `ledger rows R14, R15 of the family are delivered` (from 05)
- `ledger rows R18, R19 of the family are delivered` (from 09)
Produces (exact, because later tickets and the ledger build on it):
- `ledger rows R64 of the family are delivered`

## Acceptance criteria

- [ ] AC1 Given an agent file whose `observer` member names another agent type, and `RYUZI_EXPERIMENTAL_OBSERVER_AGENTS` unset, then the agent runs with no observer. Given the variable set to `1`, then a background sub-agent of the named type is started for it as its observer, and an observed agent may name up to four observers (a fifth is ignored). Given the observer's type is not an available agent type, then the agent runs unobserved. The test pins the members that the recording shows an agent file may carry (the comparator's definition holds `observer`, `observerMessage`, `observeSubagents` and `observeToolResults`) and how each changes the pairing. Verify: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records, against a new recording of the reference that this ticket adds under `tests/fixtures/background/`. The recording runs the reference in print mode through the harness, with agent files in the comparator's own folder for them. The observer's request is compared as ADR 0025 and ADR 0079 say: its tool names, input keys and the digest's tags word for word, and its instructions by the facts they carry.
- [ ] AC2 Given an observed agent that ends a turn, then the observer's next request carries one read-only digest of that turn inside tags named after the observed agent, with a nonce, and the digest holds the items the recording shows (the comparator's kinds are `tool-call`, `tool-result`, `user-message`, `non-user-message`, `turn-ended`, `guidance-loaded` and `skills-discovered`). An item longer than 2000 characters is cut and ends `… [+<n> chars truncated]`. A digest longer than 64000 characters loses its earliest items and carries the line `[<n> earlier item(s) of this digest omitted: over the 64000-character delivery cap]` before the items that remain. Given `observeToolResults` false on the observed agent, then the digest leaves the tool results out. Given `observeSubagents` false, or an observed agent that is itself an observer, then no further observer is started (no chaining), and fan-out to sub-agents stops at depth 2. Verify: an AS3 test with the mock Provider against the same new recording, comparing the digest's tags, nonce form, item kinds and the two markers word for word.
- [ ] AC3 Given an observer, when it reports, then the report reaches the observed agent's reporting target (the main conversation by default) as the recording shows, through the report tool that the recording names (the observer's instructions call it ObserverReport). Given SendMessage to an observer, then the result is `That agent cannot receive messages (it is a background observer, or its status could not be verified).` Given SendMessage called by an observer, then the result is `Observers report via ObserverReport, not SendMessage. SendMessage is not available from an observer.` Verify: an AS3 test with the mock Provider against the same new recording, comparing the two refusal texts word for word.
- [ ] AC4 Given an observer for the main conversation (the agent that `--agent` runs, ticket 05), then the main conversation's turns are observed in the same way as a sub-agent's. Verify: an AS3 test with the mock Provider against the same new recording, which adds a case with `--agent`.
- [ ] AC5 The ledger row of R64 in `ledger.md` reads `delivered` with the tests of AC1 to AC4 as its proof and `—` as its ticket, or `partial` with a `gap:` that names what no recording shows (root spec, ledger states and D37). `make docs-index` was run and the changed `index.md` is committed. Verify: read the row, then `make docs-check` prints no failure for the family's `ledger.md`.

## Test seam

The family spec's Testing decisions: an AS3 test with the mock Provider, which compares the requests, the tool results and the stream records.

## Edge cases to pin

- An observer type that is the built-in web-fetch agent cannot observe: the agent runs unobserved.
- An observer that is started runs as a background sub-agent. Ryuzi runs one conversation at a time (ADR 0072), so the observer's turn follows the observed turn, and the test compares what the observer receives and reports, not when.

## Scope

Owns: agent-observers, and the state and proof of the ledger row of R64.
Touches shared: the agent definition (the four observer members read), the Agent tool's launch path, SendMessage's refusals (from 09).
Out of scope: coordinator mode (29), the hook events of sub-agents (F10), and agent files as contributions beyond these four members (F10).

## Hints (may be stale)

- Fixtures of these rows: none yet; the ticket records the reference first.
- The pairing, the digest and the observer's instructions are in chunk-1rt1r4f8.js. The gate is `zen` in chunk-j4jjhkhc.js: the variable must be set and two vendor flags, which default on, must be on. The SendMessage refusals are in chunk-nkgzbsyw.js.
- The items of these rows are listed in `research/surface.md` of the family folder.

## Open questions

None.
