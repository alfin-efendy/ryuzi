---
id: f02-terminal-interaction/184
type: story
title: "Ctrl+B at a tool server's call acts as recorded, and a waiting attach takes Ctrl+C and Ctrl+B d"
status: ready-for-agent
blocked_by: []
covers: [R57]
areas: [keys/background-and-attach]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 184: Ctrl+B at a tool server's call acts as recorded, and a waiting attach takes Ctrl+C and Ctrl+B d

## Outcome

While `ryuzi attach` waits for the screen of a Session, Ctrl+C and Ctrl+B d give the terminal back as Ctrl+Z does, and Ctrl+B never does a thing that the screen does not offer. Demo path: attach to a Session that is waking up, press Ctrl+B and then `d`, and see the prompt of the shell again.

## Why

F12 leaves two bindings to F02 (the gaps of f12/R36 and f12/R44, and the scope of f12-background-and-delegated-work/116), and no ticket held them. The waiting client of the reference takes Ctrl+Z, Ctrl+C and the prefix Ctrl+B followed by `d`, each in its control form and in the two longer key encodings (chunk-yw9syv6a.js `Fr`). Ryuzi takes Ctrl+Z alone (`DETACH` in `crates/ryuzi-engine/src/adapters/output/daemon/client.rs`). For a call of a tool server that is waited for, static reading says that Ctrl+B moves nothing: the key moves commands and sub-agents (`c0e` and `C3o` in chunk-apeq4vjx.js), and such a call moves by time. Spec: f02-terminal-interaction R57.

## Interfaces

Consumes (exists at this ticket's base):
- The attach client with its waiting line, and the action `task:background` (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a Session that is stopped, one that starts and one that draws nothing are attached, and Ctrl+C, Ctrl+B and then `d`, Ctrl+B and then another key, and Ctrl+Z are pressed before its screen stands and, in a second part, after it, then the client's output, its exit status, what reaches the Session and whether the Session goes on are recorded. Verify: the new fixture tests/fixtures/terminal/attach-leave-keys-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a call of a tool server is waited for, alone and beside a running command, and Ctrl+B and Ctrl+X Ctrl+B are pressed, then the hint under the call, the rows and the next request are recorded. Verify: the new fixture tests/fixtures/terminal/ctrl-b-tool-server-call-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC3 Given a client that waits, then each recorded key leaves with the recorded output and exit status, in all three encodings of a key, and the Session goes on. Given the prefix and another key, then nothing leaves, and what the recording shows reaches the Session. Verify: a test at the terminal seam compares the fixture, and a unit test splits each key between two reads.
- [ ] AC4 Given a client whose Session draws, then Ctrl+C and Ctrl+B go to the Session as today, unless the second part of the fixture shows otherwise. Verify: the existing tests of `attach` pass, and a test compares that part.
- [ ] AC5 Given a waiting call of a tool server, then Ctrl+B does what the recording shows, and no hint offers the key where it does nothing. Verify: a test at the terminal seam compares the fixture.
- [ ] AC6 The ledger row of R57 loses the two items from its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), with a background Session in a temporary profile, a mock tool server and the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- A rebound `task:background`: the hint names the key that is bound.
- Ctrl+C pressed twice while the client waits: the second one reaches neither the Session nor the program that the terminal shows next.

## Scope

Owns: keys/background-and-attach.
Touches shared: the attach client of F12.
Out of scope: a prompt that is sent at once while a call runs (186), Ctrl+B for a sub-agent (f12-background-and-delegated-work/109), the waiting line itself (f12-background-and-delegated-work/116), and the move of a call by time (F12).

## Open questions

None.
