---
id: f05-turns-and-streaming/15
type: story
title: "/btw asks a side question while a Turn runs"
status: ready-for-agent
blocked_by: []
covers: [R21]
areas: [turn/btw]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: /btw asks a side question while a Turn runs

## Outcome

`/btw [question]` asks a side question without interrupting the running Turn, as the reference does. Demo path: type `/btw` while a Turn streams and read the recorded answer panel.

## Why

Nothing records the command, and Ryuzi lists it with no effect. Spec: f05-turns-and-streaming R21.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `/btw` with a question during a streaming Turn, with no question and when no Turn runs, at 120x40 is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each recorded case, then the frames and the requests the mock Provider received (the side request and the unchanged main Turn) equal the recording. Verify: a test at the interactive seam compares the fixtures.
- [ ] AC3 Given a `/btw` question, then the main Turn's stream is neither interrupted nor changed, and the side exchange joins the conversation only where the recording shows it. Verify: the same test asserts the next main request.
- [ ] AC4 The ledger row of R21 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The interactive shell at AS2 of the root spec, on conhost (ADR 0001), observed through the screen frames and compared with the fixtures under `tests/fixtures/terminal/`.

## Scope

Owns: turn/btw.
Touches shared: the command list (one entry loses its no-effect mark).
Out of scope: how the command list shows it (F03).

## Hints (may be stale)

The reference registers it in chunk-apeq4vjx.js as a `local-jsx` command.

## Open questions

None.
